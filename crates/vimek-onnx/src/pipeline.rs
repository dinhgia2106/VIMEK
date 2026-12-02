use crate::{
    history::History,
    model::{self, CharGraph},
    text, Paths,
};
use anyhow::{bail, ensure, Context, Result};
use ort::{session::Session, value::Tensor};
use std::collections::{BTreeMap, HashMap};

#[derive(Clone)]
struct Scored {
    score: f64,
    text: String,
}
fn best(items: &mut Vec<Scored>, n: usize, lexical: bool) {
    items.sort_by(|a, b| {
        b.score.total_cmp(&a.score).then_with(|| {
            if lexical {
                b.text.cmp(&a.text)
            } else {
                std::cmp::Ordering::Equal
            }
        })
    });
    items.truncate(n);
}
#[derive(Clone)]
struct Syllable {
    labels: Vec<usize>,
    prior: f64,
}
#[derive(Clone)]
struct Cuts {
    score: f64,
    positions: Vec<usize>,
}
#[derive(Clone)]
struct Labels {
    score: f64,
    labels: Vec<bool>,
}

/// One worker owns all sessions and the optional local history writer.
pub struct Backend {
    boundary: CharGraph,
    tagger: CharGraph,
    lm: Session,
    lm_vocab: HashMap<String, i64>,
    lm_max_len: usize,
    designators: bool,
    lexicon: HashMap<String, u64>,
    syllables: HashMap<String, Vec<Syllable>>,
    weights: [f64; 4],
    history: Option<History>,
}
impl Backend {
    pub fn load(paths: Paths) -> Result<Self> {
        ensure!(paths.threads > 0, "thread count must be positive");
        ensure!(
            !paths.lm.join("lm.cached.int8.onnx").is_file(),
            "KV cache mode requires the Python suggestion backend"
        );
        // Validate files before loading any runtime API; ordinary builds need no DLL.
        let boundary_cfg = model::json(&paths.boundary.join("config.json"))?;
        let tagger_cfg = model::json(&paths.tagger.join("config.json"))?;
        let lm_cfg = model::json(&paths.lm.join("config.json"))?;
        let lex = model::json(&paths.boundary.join("lexicon.json"))?;
        let table = model::json(&paths.lm.join("syllables.json"))?;
        for path in [
            paths.boundary.join("boundary.int8.onnx"),
            paths.tagger.join("tagger.int8.onnx"),
            paths.lm.join("lm.int8.onnx"),
        ] {
            ensure!(path.is_file(), "missing model file {}", path.display());
        }
        let mut weights = [1.0, 0.50, 0.25, 1.8];
        if let Some(path) = &paths.weights {
            let data = model::json(path)?;
            if let Some(object) = data.as_object() {
                if let Some((field, value)) = object
                    .get("eos_weight")
                    .map(|v| ("eos_weight", v))
                    .or_else(|| object.get("lm_eos_weight").map(|v| ("lm_eos_weight", v)))
                {
                    let eos = value
                        .as_f64()
                        .with_context(|| format!("{field} must be a finite number"))?;
                    ensure!(eos.is_finite(), "{field} must be a finite number");
                    ensure!(
                        eos == 0.0,
                        "nonzero {field} requires the Python suggestion backend"
                    );
                }
            }
            let values = if data.is_object() {
                &data["weights"]
            } else {
                &data
            };
            let values = values.as_array().context("weights must be an array")?;
            ensure!(
                values.len() == 4,
                "weights must contain four finite numbers"
            );
            for (i, w) in values.iter().enumerate() {
                weights[i] = w.as_f64().context("weights must be numeric")?;
                ensure!(weights[i].is_finite(), "weights must be finite");
            }
        }
        let runtime = std::env::current_exe()?.with_file_name(if cfg!(windows) {
            "onnxruntime.dll"
        } else if cfg!(target_os = "macos") {
            "libonnxruntime.dylib"
        } else {
            "libonnxruntime.so"
        });
        ensure!(
            runtime.is_file(),
            "native runtime missing beside executable: {}",
            runtime.display()
        );
        ort::init_from(&runtime)?.with_name("VIMEK").commit();
        let boundary = CharGraph::load(
            &paths.boundary,
            "boundary.int8.onnx",
            paths.threads,
            &boundary_cfg,
        )?;
        let tagger = CharGraph::load(
            &paths.tagger,
            "tagger.int8.onnx",
            paths.threads,
            &tagger_cfg,
        )?;
        let lm = model::session(&paths.lm.join("lm.int8.onnx"), paths.threads)?;
        let mut inputs = lm.inputs().iter().map(|i| i.name()).collect::<Vec<_>>();
        inputs.sort_unstable();
        ensure!(
            inputs == ["ids", "target_ids", "target_positions"],
            "native backend requires a full non-KV language-model graph"
        );
        ensure!(
            lm.outputs().iter().any(|out| out.name() == "token_lp"),
            "native language-model graph requires token_lp output"
        );
        let lm_max_len = lm_cfg["model"]["max_len"]
            .as_u64()
            .context("missing LM max_len")? as usize;
        ensure!(lm_max_len >= 2, "LM max_len must be at least two");
        let mut lm_vocab = HashMap::new();
        for (i, tok) in ["<pad>", "<unk>", "<bos>", "<eos>", "<num>"]
            .into_iter()
            .enumerate()
        {
            lm_vocab.insert(tok.to_string(), i as i64);
        }
        for (i, tok) in lm_cfg["vocab"]
            .as_array()
            .context("LM vocabulary must be an array")?
            .iter()
            .enumerate()
        {
            lm_vocab.insert(
                tok.as_str().context("LM token must be text")?.to_string(),
                i as i64 + 5,
            );
        }
        let designators = lm_cfg["data"]["designators"].as_bool().unwrap_or(false);
        let mut lexicon = HashMap::new();
        for (word, count) in lex
            .as_object()
            .context("boundary lexicon must be an object")?
        {
            lexicon.insert(
                word.clone(),
                count
                    .as_u64()
                    .context("lexicon count must be nonnegative")?,
            );
        }
        let mut syllables = HashMap::new();
        for (plain, rows) in table.as_object().context("syllables must be an object")? {
            let rows = rows
                .as_array()
                .context("syllable readings must be an array")?;
            let mut total = 0.0;
            for row in rows {
                total += row[1].as_f64().context("syllable count must be numeric")?;
            }
            let mut readings = Vec::new();
            for row in rows {
                let form = row[0].as_str().context("syllable form must be text")?;
                if form.chars().count() == plain.chars().count() {
                    readings.push(Syllable {
                        labels: form.chars().map(text::label).collect(),
                        prior: (row[1].as_f64().unwrap().max(1.0) / total.max(1.0)).ln(),
                    });
                }
            }
            if !readings.is_empty() {
                syllables.insert(plain.clone(), readings);
            }
        }
        Ok(Self {
            boundary,
            tagger,
            lm,
            lm_vocab,
            lm_max_len,
            designators,
            lexicon,
            syllables,
            weights,
            history: paths.history.map(History::load).transpose()?,
        })
    }
    fn count(&self, s: &str) -> u64 {
        self.lexicon.get(s).copied().unwrap_or(0)
    }
    fn token_cost(&self, s: &str, last: bool, run_len: usize) -> f64 {
        let len = s.chars().count();
        if run_len == 1 {
            return if text::vowel(s) || self.lexicon.contains_key(s) {
                0.0
            } else {
                -4.0
            };
        }
        if len >= 2 {
            if self.lexicon.contains_key(s) && text::has_vowel(s) {
                return 0.0;
            }
            return if last && len <= 3 && !text::has_vowel(s) {
                -3.0
            } else {
                -4.0
            };
        }
        if text::vowel(s) {
            return if self.count(s) >= 200 { -0.8 } else { -1.8 };
        }
        if last {
            -3.0
        } else {
            -6.0
        }
    }
    fn plausible(&self, s: &str) -> bool {
        let low = text::lower(s);
        let words = text::words(&low);
        for (i, w) in words.iter().enumerate() {
            if !w.chars().all(text::alpha) {
                continue;
            }
            let last = i + 1 == words.len();
            let len = w.chars().count();
            if len == 1 {
                if text::vowel(w) || (last && words.len() >= 2) {
                    continue;
                }
                return false;
            }
            if last && len <= 3 && !text::has_vowel(w) {
                continue;
            }
            if self.count(w) < 50 || !text::has_vowel(w) {
                return false;
            }
        }
        true
    }
    fn segmentations(&mut self, context: &str, raw: &str) -> Result<Vec<Scored>> {
        let raw_chars: Vec<char> = raw.chars().collect();
        let mut prefix = text::strip(context);
        if !self.boundary.vocab.contains_key(&' ') {
            prefix.retain(|c| !text::space(c));
        }
        let room = self
            .boundary
            .max_len
            .saturating_sub(raw_chars.len().min(self.boundary.max_len));
        let prefix_chars: Vec<char> = prefix.chars().collect();
        prefix = prefix_chars[prefix_chars.len().saturating_sub(room)..]
            .iter()
            .collect();
        let prefix_len = prefix.chars().count();
        let logits = self.boundary.run(&(prefix + raw), 2)?;
        let n = logits.len() / 2 - prefix_len;
        if n == 0 {
            return Ok(vec![Scored {
                score: 0.0,
                text: raw.to_string(),
            }]);
        }
        let (mut keep, mut cut, mut pre) = (vec![0.0; n], vec![0.0; n], vec![0.0; n + 1]);
        let mut base = vec![false; n];
        for i in 0..n {
            let j = (prefix_len + i) * 2;
            let p = (1.0 / (1.0 + ((logits[j] as f64) - (logits[j + 1] as f64)).exp()))
                .clamp(1e-9, 1.0 - 1e-9);
            keep[i] = (1.0 - p).ln();
            cut[i] = p.ln();
            pre[i + 1] = pre[i] + keep[i];
            base[i] = p > 0.5;
        }
        base[n - 1] = false;
        let mut beam = vec![Labels {
            score: 0.0,
            labels: base,
        }];
        let mut a = 0;
        while a < n {
            if !text::alpha(raw_chars[a]) {
                a += 1;
                continue;
            }
            let mut b = a + 1;
            while b < n && text::alpha(raw_chars[b]) {
                b += 1;
            }
            let mut dp: Vec<Vec<Cuts>> = vec![Vec::new(); b + 1];
            dp[a].push(Cuts {
                score: 0.0,
                positions: Vec::new(),
            });
            for j in a + 1..=b {
                let mut options = Vec::new();
                for s in a.max(j.saturating_sub(24))..j {
                    let seg = text::lower(&raw_chars[s..j].iter().collect::<String>());
                    let score = pre[j - 1] - pre[s]
                        + if j < b { cut[j - 1] } else { 0.0 }
                        + self.token_cost(&seg, j == b, b - a);
                    for prev in &dp[s] {
                        let mut positions = prev.positions.clone();
                        if j < b {
                            positions.push(j - 1);
                        }
                        options.push(Cuts {
                            score: prev.score + score,
                            positions,
                        });
                    }
                }
                options.sort_by(|a, b| b.score.total_cmp(&a.score));
                options.truncate(64);
                dp[j] = options;
            }
            let mut merged = Vec::new();
            for prev in &beam {
                for run in &dp[b] {
                    let mut labels = prev.labels.clone();
                    labels[a..b - 1].fill(false);
                    for &p in &run.positions {
                        labels[p] = true;
                    }
                    merged.push(Labels {
                        score: prev.score + run.score,
                        labels,
                    });
                }
            }
            merged.sort_by(|a, b| b.score.total_cmp(&a.score));
            merged.truncate(64);
            beam = merged;
            a = b;
        }
        let mut ranked: Vec<Scored> = Vec::new();
        for item in beam {
            let mut seg = String::new();
            for (i, &c) in raw_chars[..n].iter().enumerate() {
                seg.push(c);
                if item.labels[i] && i + 1 < n {
                    seg.push(' ');
                }
            }
            seg.extend(raw_chars[n..].iter());
            if let Some(old) = ranked.iter_mut().find(|x| x.text == seg) {
                old.score = old.score.max(item.score);
            } else {
                ranked.push(Scored {
                    score: item.score,
                    text: seg,
                });
            }
        }
        best(&mut ranked, 16, false);
        let mut out = Vec::new();
        for item in ranked {
            if out.is_empty() || self.plausible(&item.text) {
                out.push(item);
            }
            if out.len() == 4 {
                break;
            }
        }
        Ok(out)
    }
    fn tag_lp(&mut self, s: &str) -> Result<Vec<f32>> {
        let mut lp = self.tagger.run(s, 30)?;
        for (i, c) in s.chars().take(lp.len() / 30).enumerate() {
            let valid = text::valid(c);
            let maximum = valid
                .iter()
                .map(|&l| lp[i * 30 + l])
                .fold(f32::NEG_INFINITY, f32::max);
            let sum: f32 = valid
                .iter()
                .map(|&l| (lp[i * 30 + l] - maximum).exp())
                .sum();
            let denom = sum.ln();
            for l in 0..30 {
                lp[i * 30 + l] = if valid.contains(&l) {
                    (lp[i * 30 + l] - maximum) - denom
                } else {
                    f32::NEG_INFINITY
                };
            }
        }
        Ok(lp)
    }
    fn word_candidates(&self, word: &str, lp: &[f32]) -> Vec<Scored> {
        let chars: Vec<char> = word.chars().collect();
        if let Some(forms) = self.syllables.get(&text::lower(word)) {
            let mut out = Vec::new();
            for form in forms {
                let mut score = 0.0;
                let mut txt = String::new();
                for (i, (&c, &l)) in chars.iter().zip(&form.labels).enumerate() {
                    if text::taggable(c) {
                        score += lp[i * 30 + l] as f64;
                        txt.push_str(&text::apply(c, l));
                    } else {
                        txt.push(c);
                    }
                }
                out.push(Scored {
                    score: score + 0.03 * form.prior,
                    text: txt,
                });
            }
            best(&mut out, 8, false);
            return out;
        }
        let mut beam = vec![Scored {
            score: 0.0,
            text: String::new(),
        }];
        for (i, &c) in chars.iter().enumerate() {
            if !text::taggable(c) {
                for item in &mut beam {
                    item.text.push(c);
                }
                continue;
            }
            let mut valid = text::valid(c);
            valid.sort_by(|&a, &b| lp[i * 30 + b].total_cmp(&lp[i * 30 + a]));
            valid.truncate(4);
            let mut next = Vec::new();
            for prev in &beam {
                for &l in &valid {
                    next.push(Scored {
                        score: prev.score + lp[i * 30 + l] as f64,
                        text: prev.text.clone() + &text::apply(c, l),
                    });
                }
            }
            best(&mut next, 16, true);
            beam = next;
        }
        let clean: Vec<Scored> = beam
            .iter()
            .filter(|x| !text::stacked(&x.text))
            .cloned()
            .collect();
        if !clean.is_empty() {
            beam = clean;
        }
        beam.truncate(8);
        beam
    }
    fn decode(&self, seg: &str, lp: &[f32], start: usize, budget: usize) -> Vec<Scored> {
        let chars: Vec<char> = seg.chars().collect();
        let n = (lp.len() / 30).saturating_sub(start).min(chars.len());
        let mut beam = vec![Scored {
            score: 0.0,
            text: String::new(),
        }];
        let mut pos = 0;
        while pos < n {
            let is_word = chars[pos].is_ascii_alphabetic();
            let mut end = pos + 1;
            while end < n && chars[end].is_ascii_alphabetic() == is_word {
                end += 1;
            }
            let piece: String = chars[pos..end].iter().collect();
            if !text::alpha(chars[pos]) {
                for item in &mut beam {
                    item.text.push_str(&piece);
                }
            } else {
                let options =
                    self.word_candidates(&piece, &lp[(start + pos) * 30..(start + end) * 30]);
                let mut next = Vec::new();
                for prev in &beam {
                    for word in &options {
                        next.push(Scored {
                            score: prev.score + word.score,
                            text: prev.text.clone() + &word.text,
                        });
                    }
                }
                best(&mut next, (2 * budget).max(12), true);
                beam = next;
            }
            pos = end;
        }
        let overflow: String = chars[n..].iter().collect();
        for item in &mut beam {
            item.text.push_str(&overflow);
        }
        beam.truncate(budget);
        beam
    }
    fn lm_id(&self, tok: &str) -> i64 {
        self.lm_vocab.get(tok).copied().unwrap_or(1)
    }
    fn lm_scores(&mut self, context: &str, candidates: &[Scored]) -> Result<Vec<f64>> {
        let mut ctx = text::tokenize(context, self.designators, None);
        if ctx.len() > 12 {
            ctx.drain(..ctx.len() - 12);
        }
        struct Item {
            index: usize,
            full: Vec<i64>,
            unknowns: usize,
        }
        let mut groups: BTreeMap<(usize, usize), Vec<Item>> = BTreeMap::new();
        let mut scores = vec![0.0; candidates.len()];
        for (i, candidate) in candidates.iter().enumerate() {
            let mut toks = text::tokenize(
                &candidate.text,
                self.designators,
                ctx.last().map(String::as_str),
            );
            if let Some(last) = toks.last() {
                let plain = text::strip(last);
                if plain.chars().all(text::alpha)
                    && !text::has_vowel(&plain)
                    && !self.lm_vocab.contains_key(last)
                {
                    toks.pop();
                }
            }
            if toks.is_empty() {
                continue;
            }
            let mut ids: Vec<i64> = toks.iter().map(|t| self.lm_id(t)).collect();
            let mut full = vec![2];
            if ids.len() >= self.lm_max_len {
                ids.drain(..ids.len() - (self.lm_max_len - 1));
            } else {
                let n = ctx.len().min(self.lm_max_len - ids.len() - 1);
                full.extend(ctx[ctx.len() - n..].iter().map(|t| self.lm_id(t)));
            }
            let unknowns = ids.iter().filter(|&&id| id == 1).count();
            let m = ids.len();
            full.extend(ids);
            groups.entry((full.len(), m)).or_default().push(Item {
                index: i,
                full,
                unknowns,
            });
        }
        for ((seq, m), items) in groups {
            let batch = items.len();
            let start = seq - m - 1;
            let ids: Vec<i64> = items.iter().flat_map(|i| i.full.iter().copied()).collect();
            let positions: Vec<i64> = (start..seq - 1).map(|p| p as i64).collect();
            let targets: Vec<i64> = items
                .iter()
                .flat_map(|i| i.full[start + 1..].iter().copied())
                .collect();
            let outputs=self.lm.run(ort::inputs!["ids"=>Tensor::from_array(([batch,seq],ids))?,"target_positions"=>Tensor::from_array(([m],positions))?,"target_ids"=>Tensor::from_array(([batch,m],targets))?])?;
            let (shape, lp) = outputs["token_lp"].try_extract_tensor::<f32>()?;
            ensure!(
                shape.len() == 2 && shape[0] == batch as i64 && shape[1] == m as i64,
                "unexpected LM output shape"
            );
            for (i, item) in items.iter().enumerate() {
                let sum: f32 = lp[i * m..(i + 1) * m].iter().sum();
                scores[item.index] = sum as f64 - 3.5 * item.unknowns as f64;
            }
        }
        Ok(scores)
    }
    pub fn suggest(
        &mut self,
        context: &str,
        screen: &str,
        raw: &str,
        k: usize,
    ) -> Result<Vec<String>> {
        if k == 0 {
            return Ok(Vec::new());
        }
        ensure!(k <= 32, "native candidate budget exceeds 32");
        text::supported(context)?;
        text::supported(screen)?;
        text::supported(raw)?;
        let raw = if raw.is_empty() {
            text::strip(screen)
        } else {
            raw.to_string()
        };
        let raw: String = raw.chars().filter(|c| !text::space(*c)).collect();
        if raw.is_empty() {
            return Ok(Vec::new());
        }
        let plain = text::strip(screen);
        if plain != screen
            && !screen.trim_matches(text::space).contains(' ')
            && text::lower(&plain) != text::lower(&raw)
            && self.lexicon.contains_key(&text::lower(&plain))
        {
            return Ok(Vec::new());
        }
        let words: Vec<&str> = context.split(' ').collect();
        let near = words[words.len().saturating_sub(7)..].join(" ");
        let segs = self.segmentations(&near, &raw)?;
        let tag_context = if self.tagger.accepts_accents {
            near.clone()
        } else {
            text::strip(&near)
        };
        let start = tag_context.chars().count();
        let mut pool: Vec<Scored> = Vec::new();
        let mut components: Vec<(f64, f64)> = Vec::new();
        for (i, seg) in segs.iter().enumerate() {
            let budget = if i == 0 { (k + 3).max(8) } else { k.max(4) };
            let lp = self.tag_lp(&(tag_context.clone() + &seg.text))?;
            for item in self.decode(&seg.text, &lp, start, budget) {
                if let Some(index) = pool.iter().position(|c| c.text == item.text) {
                    if item.score + seg.score > components[index].0 + components[index].1 {
                        components[index] = (item.score, seg.score);
                    }
                } else {
                    components.push((item.score, seg.score));
                    pool.push(item);
                }
            }
        }
        let lm_scores = self.lm_scores(&near, &pool)?;
        let bonuses = if let Some(history) = &self.history {
            history.bonuses(
                context,
                &raw,
                &pool.iter().map(|c| c.text.clone()).collect::<Vec<_>>(),
            )?
        } else {
            vec![0.0; pool.len()]
        };
        for (i, candidate) in pool.iter_mut().enumerate() {
            candidate.score = self.weights[0] * lm_scores[i]
                + self.weights[1] * components[i].0
                + self.weights[2] * components[i].1
                + self.weights[3] * text::words(&candidate.text).len() as f64
                + bonuses[i];
        }
        best(&mut pool, k, false);
        Ok(pool.into_iter().map(|c| c.text).collect())
    }
    pub fn select(&mut self, context: &str, raw: &str, candidate: &str) -> Result<()> {
        match &mut self.history {
            Some(history) => history.record(context, raw, candidate),
            None => bail!("native personal history is disabled"),
        }
    }
}
