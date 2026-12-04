use crate::{
    history::History,
    model::{self, CharGraph},
    text, Paths,
};
use anyhow::{bail, ensure, Context, Result};
use ort::{session::Session, value::Tensor};
use std::collections::{BTreeMap, HashMap, HashSet};

const ATTESTED_ABBREVS: &[&str] = &[
    "dc", "dk", "vs", "bt", "mk", "ck", "vk", "nv", "sp", "sz", "fb", "zl", "yt", "ig", "tt",
    "vn", "hn", "hcm", "sg", "nt", "ms", "gd", "cv", "pr", "kg", "km", "cm", "mm", "tp", "tr",
];
const OFFENSIVE: &[&str] = &["đĩ", "đéo", "địt", "lồn", "cặc", "buồi"];
const DEFAULT_RERANKER: [f64; 4] = [0.25, 0.15, 0.08, 0.20]; // [lm_min, tag_min, prior, prior_min]

#[derive(Clone)]
struct Scored {
    score: f64,
    text: String,
}

#[derive(Clone)]
struct Decoded {
    tag_sum: f64,
    tag_min: f64,
    text: String,
}

#[derive(Clone)]
struct RichCand {
    text: String,
    lm: f64,
    lm_min: f64,
    tag: f64,
    tag_min: f64,
    prior: f64,
    prior_min: f64,
    boundary: f64,
    nwords: f64,
    unk: usize,
    history: f64,
    exact_ok: bool,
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
    form: String,
    labels: Vec<usize>,
    prior: f64,
    share: f64,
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
    transitions: Option<[[f32; 30]; 30]>,
    lm: Session,
    lm_vocab: HashMap<String, i64>,
    lm_max_len: usize,
    lm_mid_id: i64,
    lm_has_mid: bool,
    designators: bool,
    lexicon: HashMap<String, u64>,
    base_syllables: HashMap<String, Vec<Syllable>>,
    syllables: HashMap<String, Vec<Syllable>>,
    base_prior_map: HashMap<String, f64>,
    prior_map: HashMap<String, f64>,
    user_lexicon: HashSet<String>,
    synced_rev: u64,
    synced_at: f64,
    weights: [f64; 4],
    reranker: Option<[f64; 4]>,
    history: Option<History>,
}

impl Backend {
    pub fn load(paths: Paths) -> Result<Self> {
        ensure!(paths.threads > 0, "thread count must be positive");
        ensure!(
            !paths.lm.join("lm.cached.int8.onnx").is_file(),
            "KV cache mode requires the Python suggestion backend"
        );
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
        let mut reranker: Option<[f64; 4]> = None;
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
                if let Some(rr_val) = object.get("reranker") {
                    let rr_obj = rr_val
                        .as_object()
                        .context("reranker configuration must be an object")?;
                    let mut rr = [0.0_f64; 4];
                    for (idx, key) in ["lm_min", "tag_min", "prior", "prior_min"]
                        .into_iter()
                        .enumerate()
                    {
                        if let Some(v) = rr_obj.get(key) {
                            let val = v
                                .as_f64()
                                .with_context(|| format!("reranker.{key} must be numeric"))?;
                            ensure!(val.is_finite(), "reranker.{key} must be finite");
                            rr[idx] = val;
                        }
                    }
                    reranker = Some(rr);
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
        let transitions = if let Some(tr_rows) = tagger_cfg.get("transitions").and_then(|v| v.as_array()) {
            ensure!(tr_rows.len() == 30, "tagger transitions must have 30 rows");
            let mut mat = [[0.0_f32; 30]; 30];
            for (r, row) in tr_rows.iter().enumerate() {
                let arr = row.as_array().context("transition row must be an array")?;
                ensure!(arr.len() == 30, "transition row must have 30 columns");
                for (c, v) in arr.iter().enumerate() {
                    let val = v.as_f64().context("transition entry must be numeric")?;
                    ensure!(val.is_finite(), "transition entry must be finite");
                    mat[r][c] = val as f32;
                }
            }
            Some(mat)
        } else {
            None
        };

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
        let lm_mid_id = lm_vocab.get("<mid>").copied().unwrap_or(2);
        let lm_has_mid = lm_vocab.contains_key("<mid>");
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
        let mut prior_map = HashMap::new();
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
                let norm = text::lower(form);
                if norm.chars().count() == plain.chars().count() && !OFFENSIVE.contains(&norm.as_str()) {
                    let share = row[1].as_f64().unwrap().max(1.0) / total.max(1.0);
                    let prior = share.ln();
                    prior_map
                        .entry(norm.clone())
                        .and_modify(|p: &mut f64| *p = p.max(prior))
                        .or_insert(prior);
                    readings.push(Syllable {
                        form: norm,
                        labels: form.chars().map(text::label).collect(),
                        prior,
                        share,
                    });
                }
            }
            if !readings.is_empty() {
                syllables.insert(plain.clone(), readings);
            }
        }
        let base_syllables = syllables.clone();
        let base_prior_map = prior_map.clone();
        Ok(Self {
            boundary,
            tagger,
            transitions,
            lm,
            lm_vocab,
            lm_max_len,
            lm_mid_id,
            lm_has_mid,
            designators,
            lexicon,
            base_syllables,
            syllables,
            base_prior_map,
            prior_map,
            user_lexicon: HashSet::new(),
            synced_rev: 0,
            synced_at: f64::NEG_INFINITY,
            weights,
            reranker,
            history: paths.history.map(History::load).transpose()?,
        })
    }

    fn sync_user_vocab(&mut self) {
        let Some(history) = &self.history else {
            return;
        };
        let rev = history.revision();
        let now_t = history.clock_secs();
        if rev == self.synced_rev
            && now_t.is_finite()
            && self.synced_at.is_finite()
            && (now_t - self.synced_at).abs() < 300.0
        {
            return;
        }
        let Ok(user_map) = history.user_syllables() else {
            return;
        };
        self.user_lexicon = user_map.keys().cloned().collect();
        self.syllables = self.base_syllables.clone();
        self.prior_map = self.base_prior_map.clone();
        for (plain, items) in user_map {
            let entry = self.syllables.entry(plain.clone()).or_default();
            let mut changed = false;
            for (form, cnt) in items {
                let norm = text::lower(&form);
                if norm.chars().count() != plain.chars().count() || OFFENSIVE.contains(&norm.as_str()) {
                    continue;
                }
                let u_share = (0.04 * cnt.max(0.0).ln_1p()).clamp(1e-3, 0.25);
                let u_prior = u_share.ln();
                if let Some(existing) = entry.iter_mut().find(|s| s.form == norm) {
                    if u_prior > existing.prior {
                        existing.prior = u_prior;
                        existing.share = existing.share.max(u_share);
                        changed = true;
                    }
                } else {
                    entry.push(Syllable {
                        labels: norm.chars().map(text::label).collect(),
                        form: norm.clone(),
                        prior: u_prior,
                        share: u_share,
                    });
                    changed = true;
                }
                self.prior_map
                    .entry(norm)
                    .and_modify(|p| *p = p.max(u_prior))
                    .or_insert(u_prior);
            }
            if changed && !entry.is_empty() {
                let z: f64 = entry.iter().map(|s| s.share).sum::<f64>().max(1e-12);
                for s in entry.iter_mut() {
                    s.share /= z;
                    s.prior = s.share.max(1e-6).ln();
                }
            }
        }
        self.synced_rev = rev;
        self.synced_at = if now_t.is_finite() {
            now_t
        } else {
            f64::NEG_INFINITY
        };
    }

    fn count(&self, s: &str) -> u64 {
        self.lexicon.get(s).copied().unwrap_or(0)
    }

    fn attested_abbrev(&self, s: &str) -> bool {
        ATTESTED_ABBREVS.contains(&s) && self.count(s) >= 100
    }

    fn token_cost(&self, s: &str, last: bool, run_len: usize) -> f64 {
        let len = s.chars().count();
        if run_len == 1 {
            return if text::vowel(s) || self.lexicon.contains_key(s) || self.user_lexicon.contains(s) {
                0.0
            } else {
                -4.0
            };
        }
        if len >= 2 {
            if self.user_lexicon.contains(s)
                || (self.lexicon.contains_key(s) && (text::has_vowel(s) || self.attested_abbrev(s)))
            {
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
            if self.user_lexicon.contains(*w) {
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
            let cnt = self.count(w);
            if cnt < 50 || (!text::has_vowel(w) && !(ATTESTED_ABBREVS.contains(w) && cnt >= 100)) {
                return false;
            }
        }
        true
    }

    fn segment_attested_or_prefix(&self, s: &str) -> bool {
        if self.lexicon.is_empty() {
            return true;
        }
        let low = text::lower(s);
        let words: Vec<&str> = text::words(&low)
            .into_iter()
            .filter(|w| w.chars().all(text::alpha))
            .collect();
        if words.is_empty() {
            return true;
        }
        for (i, w) in words.iter().enumerate() {
            if self.user_lexicon.contains(*w) {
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
            if last && words.len() >= 2 && len <= 3 && !text::has_vowel(w) {
                continue;
            }
            let cnt = self.count(w);
            if cnt < 50 || (!text::has_vowel(w) && !(ATTESTED_ABBREVS.contains(w) && cnt >= 100)) {
                return false;
            }
        }
        true
    }

    fn segmentations(&mut self, context: &str, raw: &str, prune_gap: f64) -> Result<Vec<Scored>> {
        let raw_chars: Vec<char> = raw.chars().collect();
        let mut prefix = if self.boundary.accepts_accents {
            context.to_string()
        } else {
            text::strip(context)
        };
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
        let s0 = ranked.first().map_or(0.0, |x| x.score);
        let mut out = Vec::new();
        for item in ranked {
            if out.is_empty() {
                out.push(item);
                continue;
            }
            if prune_gap > 0.0 && (s0 - item.score) > prune_gap {
                continue;
            }
            if self.plausible(&item.text) {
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

    fn crf_candidates(
        chars: &[char],
        forms: &[Syllable],
        lp: &[f32],
        tag_pos: &[usize],
        transitions: &[[f32; 30]; 30],
    ) -> Vec<Scored> {
        let adj_pairs: Vec<usize> = (0..chars.len().saturating_sub(1))
            .filter(|&i| text::taggable(chars[i]) && text::taggable(chars[i + 1]))
            .collect();
        let mut mass_lp = 0.0_f64;
        for &pos in tag_pos {
            let mut seen = [false; 30];
            let mut pos_mass = 0.0_f64;
            for f in forms {
                let lab = f.labels[pos];
                if !seen[lab] {
                    seen[lab] = true;
                    pos_mass += (lp[pos * 30 + lab] as f64).exp().max(1e-12);
                }
            }
            mass_lp += pos_mass.clamp(1e-12, 1.0).ln();
        }
        let mut raw_scores = Vec::with_capacity(forms.len());
        let mut m_max = f64::NEG_INFINITY;
        for f in forms {
            let mut sc: f64 = tag_pos.iter().map(|&i| lp[i * 30 + f.labels[i]] as f64).sum();
            sc += adj_pairs
                .iter()
                .map(|&i| transitions[f.labels[i]][f.labels[i + 1]] as f64)
                .sum::<f64>();
            m_max = m_max.max(sc);
            raw_scores.push(sc);
        }
        let log_z = m_max
            + raw_scores
                .iter()
                .map(|&s| (s - m_max).exp())
                .sum::<f64>()
                .max(1e-12)
                .ln();
        forms
            .iter()
            .zip(raw_scores)
            .map(|(f, raw_sc)| {
                let txt: String = chars
                    .iter()
                    .zip(&f.labels)
                    .map(|(&c, &l)| {
                        if text::taggable(c) {
                            text::apply(c, l)
                        } else {
                            c.to_string()
                        }
                    })
                    .collect();
                Scored {
                    score: (raw_sc - log_z) + mass_lp + 0.03 * f.prior,
                    text: txt,
                }
            })
            .collect()
    }

    fn raked_candidates(
        chars: &[char],
        forms: &[Syllable],
        lp: &[f32],
        tag_pos: &[usize],
    ) -> Vec<Scored> {
        let mut q: Vec<f64> = forms.iter().map(|f| f.share.powf(0.12)).collect();
        let z0 = q.iter().sum::<f64>().max(1e-12);
        for x in &mut q {
            *x /= z0;
        }
        let mut target_m: Vec<[f64; 30]> = Vec::with_capacity(tag_pos.len());
        let mut mass_lp = 0.0_f64;
        for &pos in tag_pos {
            let mut seen = [false; 30];
            let mut probs = [0.0_f64; 30];
            let mut pos_mass = 0.0_f64;
            for f in forms {
                let lab = f.labels[pos];
                if !seen[lab] {
                    seen[lab] = true;
                    let p = (lp[pos * 30 + lab] as f64).exp().max(1e-12);
                    probs[lab] = p;
                    pos_mass += p;
                }
            }
            mass_lp += pos_mass.clamp(1e-12, 1.0).ln();
            let inv = 1.0 / pos_mass.max(1e-12);
            for p in &mut probs {
                *p *= inv;
            }
            target_m.push(probs);
        }
        for _ in 0..3 {
            for (ti, &pos) in tag_pos.iter().enumerate() {
                let mut sums = [0.0_f64; 30];
                for (wi, f) in forms.iter().enumerate() {
                    sums[f.labels[pos]] += q[wi];
                }
                let tm = &target_m[ti];
                for (wi, f) in forms.iter().enumerate() {
                    let lab = f.labels[pos];
                    if sums[lab] > 1e-12 {
                        q[wi] *= tm[lab] / sums[lab];
                    }
                }
            }
            let z = q.iter().sum::<f64>().max(1e-12);
            for x in &mut q {
                *x /= z;
            }
        }
        forms
            .iter()
            .zip(q)
            .map(|(f, prob)| {
                let txt: String = chars
                    .iter()
                    .zip(&f.labels)
                    .map(|(&c, &l)| {
                        if text::taggable(c) {
                            text::apply(c, l)
                        } else {
                            c.to_string()
                        }
                    })
                    .collect();
                Scored {
                    score: prob.max(1e-12).ln() + mass_lp + 0.03 * f.prior,
                    text: txt,
                }
            })
            .collect()
    }

    fn stratify_onset_d(mut scored: Vec<Scored>, max_cands: usize) -> Vec<Scored> {
        scored.sort_by(|a, b| b.score.total_cmp(&a.score));
        let plain_d: Vec<Scored> = scored
            .iter()
            .filter(|x| x.text.starts_with('d') || x.text.starts_with('D'))
            .cloned()
            .collect();
        let stroke_d: Vec<Scored> = scored
            .iter()
            .filter(|x| x.text.starts_with('đ') || x.text.starts_with('Đ'))
            .cloned()
            .collect();
        if plain_d.is_empty() || stroke_d.is_empty() {
            scored.truncate(max_cands);
            return scored;
        }
        let quota = (max_cands / 3)
            .max(2)
            .min(plain_d.len())
            .min(stroke_d.len());
        let top_len = max_cands.min(scored.len());
        let n_plain = scored[..top_len]
            .iter()
            .filter(|x| x.text.starts_with('d') || x.text.starts_with('D'))
            .count();
        let n_stroke = top_len - n_plain;
        if n_plain >= quota && n_stroke >= quota {
            scored.truncate(max_cands);
            return scored;
        }
        let mut picked = if n_stroke < quota {
            let mut v = plain_d[..plain_d.len().min(max_cands.saturating_sub(quota))].to_vec();
            v.extend_from_slice(&stroke_d[..quota]);
            v
        } else {
            let mut v = stroke_d[..stroke_d.len().min(max_cands.saturating_sub(quota))].to_vec();
            v.extend_from_slice(&plain_d[..quota]);
            v
        };
        picked.sort_by(|a, b| b.score.total_cmp(&a.score));
        picked.truncate(max_cands);
        picked
    }

    fn word_candidates(
        &self,
        word: &str,
        lp: &[f32],
        max_cands: usize,
        enhanced: bool,
    ) -> Vec<Scored> {
        let chars: Vec<char> = word.chars().collect();
        if let Some(forms) = self.syllables.get(&text::lower(word)) {
            let tag_pos: Vec<usize> = chars
                .iter()
                .enumerate()
                .filter_map(|(i, &c)| text::taggable(c).then_some(i))
                .collect();
            let mut out = if enhanced && forms.len() > 1 && tag_pos.len() >= 2 {
                if let Some(tr) = &self.transitions {
                    Self::crf_candidates(&chars, forms, lp, &tag_pos, tr)
                } else {
                    Self::raked_candidates(&chars, forms, lp, &tag_pos)
                }
            } else {
                let mut v = Vec::with_capacity(forms.len());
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
                    v.push(Scored {
                        score: score + 0.03 * form.prior,
                        text: txt,
                    });
                }
                v
            };
            if enhanced
                && max_cands >= 4
                && chars
                    .first()
                    .is_some_and(|&c| c == 'd' || c == 'D')
            {
                return Self::stratify_onset_d(out, max_cands);
            }
            best(&mut out, max_cands, false);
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
            best(&mut next, (2 * max_cands).max(16), true);
            beam = next;
        }
        let safe: Vec<Scored> = beam
            .into_iter()
            .filter(|x| !OFFENSIVE.contains(&text::lower(&x.text).as_str()))
            .collect();
        let mut pool = if safe.is_empty() {
            vec![Scored {
                score: 0.0,
                text: word.to_string(),
            }]
        } else {
            safe
        };
        let valid_ortho: Vec<Scored> = pool
            .iter()
            .filter(|x| !text::stacked(&x.text) && text::valid_syllable(&x.text))
            .cloned()
            .collect();
        if !valid_ortho.is_empty() {
            pool = valid_ortho;
        } else {
            let clean: Vec<Scored> = pool
                .iter()
                .filter(|x| !text::stacked(&x.text))
                .cloned()
                .collect();
            if !clean.is_empty() {
                pool = clean;
            }
        }
        pool.truncate(max_cands);
        pool
    }

    fn decode(
        &self,
        seg: &str,
        lp: &[f32],
        start: usize,
        budget: usize,
        per_word: usize,
        enhanced: bool,
    ) -> Vec<Decoded> {
        let chars: Vec<char> = seg.chars().collect();
        let n = (lp.len() / 30).saturating_sub(start).min(chars.len());
        let mut beam = vec![Decoded {
            tag_sum: 0.0,
            tag_min: 0.0,
            text: String::new(),
        }];
        let mut has_word = false;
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
                let options = self.word_candidates(
                    &piece,
                    &lp[(start + pos) * 30..(start + end) * 30],
                    per_word,
                    enhanced,
                );
                let mut next = Vec::new();
                for prev in &beam {
                    for word in &options {
                        next.push(Decoded {
                            tag_sum: prev.tag_sum + word.score,
                            tag_min: if has_word {
                                prev.tag_min.min(word.score)
                            } else {
                                word.score
                            },
                            text: prev.text.clone() + &word.text,
                        });
                    }
                }
                has_word = true;
                next.sort_by(|a, b| {
                    b.tag_sum
                        .total_cmp(&a.tag_sum)
                        .then_with(|| b.text.cmp(&a.text))
                });
                next.truncate((2 * budget).max(if enhanced { 16 } else { 12 }));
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

    fn lm_scores_detailed(
        &mut self,
        context: &str,
        candidates: &[String],
        use_mid: bool,
    ) -> Result<Vec<(f64, f64, usize)>> {
        let all_ctx = text::tokenize(context, self.designators, None);
        let ctx_total = all_ctx.len();
        let ctx_truncated = ctx_total > 12;
        let ctx = if ctx_truncated {
            all_ctx[ctx_total - 12..].to_vec()
        } else {
            all_ctx
        };
        let mid_id = if use_mid { self.lm_mid_id } else { 2 };

        struct Item {
            index: usize,
            full: Vec<i64>,
            unknowns: usize,
        }
        let mut groups: BTreeMap<(usize, usize), Vec<Item>> = BTreeMap::new();
        let mut details = vec![(0.0, 0.0, 0usize); candidates.len()];
        for (i, cand_text) in candidates.iter().enumerate() {
            let mut toks = text::tokenize(
                cand_text,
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
            let mut full = Vec::new();
            if ids.len() >= self.lm_max_len {
                ids.drain(..ids.len() - (self.lm_max_len - 1));
                full.push(if ctx_total > 0 { mid_id } else { 2 });
            } else if self.lm_max_len - ids.len() == 1 {
                full.push(if ctx_total > 0 { mid_id } else { 2 });
            } else {
                let n = ctx.len().min(self.lm_max_len - ids.len() - 1);
                let start_id = if ctx_truncated || n < ctx.len() {
                    mid_id
                } else {
                    2
                };
                full.push(start_id);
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
            let outputs = self.lm.run(ort::inputs![
                "ids" => Tensor::from_array(([batch, seq], ids))?,
                "target_positions" => Tensor::from_array(([m], positions))?,
                "target_ids" => Tensor::from_array(([batch, m], targets))?
            ])?;
            let (shape, lp) = outputs["token_lp"].try_extract_tensor::<f32>()?;
            ensure!(
                shape.len() == 2 && shape[0] == batch as i64 && shape[1] == m as i64,
                "unexpected LM output shape"
            );
            for (i, item) in items.iter().enumerate() {
                let row = &lp[i * m..(i + 1) * m];
                let cand_ids = &item.full[seq - m..];
                let sum: f32 = row.iter().sum();
                let min_tok = row
                    .iter()
                    .zip(cand_ids)
                    .map(|(&v, &cid)| (v as f64) + if cid == 1 { -3.5 } else { 0.0 })
                    .fold(f64::INFINITY, f64::min);
                details[item.index] = (
                    sum as f64 - 3.5 * item.unknowns as f64,
                    if min_tok.is_finite() { min_tok } else { 0.0 },
                    item.unknowns,
                );
            }
        }
        Ok(details)
    }

    fn prior_stats(&self, cand: &str) -> (f64, f64) {
        let mut sum = 0.0_f64;
        let mut min_p = f64::INFINITY;
        let mut cur = String::new();
        let mut any = false;
        for ch in cand.chars().chain(std::iter::once(' ')) {
            if text::alpha(ch) {
                cur.push(ch);
            } else if !cur.is_empty() {
                if cur.chars().count() >= 2 {
                    let p = self
                        .prior_map
                        .get(&text::lower(&cur))
                        .copied()
                        .unwrap_or(-7.5);
                    sum += p;
                    min_p = min_p.min(p);
                    any = true;
                }
                cur.clear();
            }
        }
        if any {
            (sum, min_p)
        } else {
            (0.0, 0.0)
        }
    }

    fn row_score(&self, c: &RichCand, rr: Option<[f64; 4]>) -> f64 {
        let mut total = self.weights[0] * c.lm
            + self.weights[1] * c.tag
            + self.weights[2] * c.boundary
            + self.weights[3] * c.nwords;
        if let Some(r) = rr {
            total += r[0] * c.lm_min + r[1] * c.tag_min + r[2] * c.prior + r[3] * c.prior_min;
        }
        total + c.history
    }

    fn diversify(&self, ranked: Vec<RichCand>, k: usize, rr: Option<[f64; 4]>) -> Vec<RichCand> {
        let max_same_tail = 3usize;
        let penalty = 4.5_f64;
        if k <= max_same_tail || ranked.len() <= max_same_tail {
            return ranked;
        }
        let mut chosen: Vec<RichCand> = Vec::with_capacity(ranked.len());
        let mut remaining = ranked;
        let mut tail_counts: HashMap<String, usize> = HashMap::new();
        let mut onset_counts: HashMap<char, usize> = HashMap::new();

        while !remaining.is_empty() && chosen.len() < k {
            let pick_idx = if chosen.is_empty() {
                0
            } else {
                let mut best_idx = 0;
                let mut best_sc = f64::NEG_INFINITY;
                for (idx, row) in remaining.iter().enumerate() {
                    let mut sc = self.row_score(row, rr);
                    let low = text::lower(&row.text);
                    let words = text::words(&low);
                    if words.len() >= 2 {
                        let tail = words[1..].join(" ");
                        let ex_tail = tail_counts
                            .get(&tail)
                            .copied()
                            .unwrap_or(0)
                            .saturating_sub(max_same_tail - 1);
                        let first_ch = words[0].chars().next().unwrap_or('\0');
                        let ex_onset = if first_ch == 'd' || first_ch == 'đ' {
                            onset_counts
                                .get(&first_ch)
                                .copied()
                                .unwrap_or(0)
                                .saturating_sub(max_same_tail - 1)
                        } else {
                            0
                        };
                        if ex_tail > 0 || ex_onset > 0 {
                            sc -= penalty * (ex_tail as f64 + 0.45 * ex_onset as f64);
                        }
                    }
                    if sc > best_sc {
                        best_sc = sc;
                        best_idx = idx;
                    }
                }
                best_idx
            };
            let picked = remaining.remove(pick_idx);
            let low = text::lower(&picked.text);
            let words = text::words(&low);
            if words.len() >= 2 {
                let tail = words[1..].join(" ");
                *tail_counts.entry(tail).or_default() += 1;
                let first_ch = words[0].chars().next().unwrap_or('\0');
                if first_ch == 'd' || first_ch == 'đ' {
                    *onset_counts.entry(first_ch).or_default() += 1;
                }
            }
            chosen.push(picked);
        }
        chosen.extend(remaining);
        chosen
    }

    fn prune_elastic(
        &self,
        ranked: Vec<RichCand>,
        rr: Option<[f64; 4]>,
        max_k: usize,
        raw: &str,
        screen: &str,
    ) -> Vec<String> {
        if ranked.is_empty() || max_k == 0 {
            return Vec::new();
        }
        let top = &ranked[0];
        if !top.exact_ok && top.history <= 0.0 {
            return Vec::new();
        }
        let n_words = (top.nwords.round() as usize).max(1);
        if raw.chars().count() >= 4
            && top.unk >= n_words
            && top.history <= 0.0
            && top.prior_min < -6.5
        {
            return Vec::new();
        }

        if n_words == 1 && !top.text.trim().contains(' ') {
            let single_sc = |r: &RichCand| -> f64 {
                self.weights[0] * r.lm + 0.12 * self.weights[1] * r.tag + 0.65 * r.prior + r.history
            };
            let mut single = ranked;
            single.sort_by(|a, b| single_sc(b).total_cmp(&single_sc(a)));
            let s_best = single_sc(&single[0]);
            let top_unk = single[0].unk;
            let mut kept = vec![single[0].text.clone()];
            for row in single.iter().skip(1) {
                if kept.len() >= max_k {
                    break;
                }
                if row.history <= 0.0 {
                    if (s_best - single_sc(row)) > 12.0 {
                        continue;
                    }
                    if row.unk > top_unk || row.prior_min < -6.8 {
                        continue;
                    }
                }
                kept.push(row.text.clone());
            }
            if kept.len() == 1
                && !screen.is_empty()
                && kept[0].is_ascii()
                && text::lower(&kept[0]) == text::lower(screen.trim())
            {
                return Vec::new();
            }
            return kept;
        }

        let scores: Vec<f64> = ranked.iter().map(|r| self.row_score(r, rr)).collect();
        let s_best = scores.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let tau = 1.65 + 0.22 * (n_words.min(5) as f64);
        let max_gap = 5.4 + 1.35 * (n_words.min(5) as f64);
        let exps: Vec<f64> = scores
            .iter()
            .map(|&s| ((s - s_best) / tau).max(-60.0).exp())
            .collect();
        let z = exps.iter().sum::<f64>().max(1e-12);
        let probs: Vec<f64> = exps.iter().map(|&e| e / z).collect();

        let top_unk = top.unk;
        let top_pmin = top.prior_min;
        let top_lmin = top.lm_min;

        let mut kept = vec![top.text.clone()];
        let mut cum_p = probs[0];
        for ((row, &sc), &p_i) in ranked.iter().skip(1).zip(scores.iter().skip(1)).zip(probs.iter().skip(1)) {
            if kept.len() >= max_k {
                break;
            }
            if row.history <= 0.25 {
                let gap = s_best - sc;
                if gap > max_gap || cum_p >= 0.995 || row.unk > top_unk {
                    continue;
                }
                if row.prior_min < -5.8
                    && row.prior_min < (top_pmin - 3.5)
                    && row.lm_min < (top_lmin - 2.8)
                {
                    continue;
                }
                if row.lm_min < -9.2 && row.lm_min < (top_lmin - 4.2) {
                    continue;
                }
            }
            kept.push(row.text.clone());
            cum_p += p_i;
        }
        kept
    }

    fn run_pipeline(
        &mut self,
        context: &str,
        screen: &str,
        raw: &str,
        k: usize,
        elastic: bool,
    ) -> Result<Vec<String>> {
        if k == 0 {
            return Ok(Vec::new());
        }
        ensure!(k <= 40, "native candidate budget exceeds 40");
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

        self.sync_user_vocab();
        let modern_bundle =
            elastic || self.transitions.is_some() || self.lm_has_mid || self.reranker.is_some();
        let search_k = if elastic { k.max(16) } else { k };
        let words: Vec<&str> = context.split(' ').collect();
        let near = words[words.len().saturating_sub(7)..].join(" ");
        let seg_prune = if modern_bundle { 4.2 } else { 0.0 };
        let segs = self.segmentations(&near, &raw, seg_prune)?;

        let exact_ok = segs.iter().any(|s| self.segment_attested_or_prefix(&s.text));
        if elastic && !exact_ok {
            return Ok(Vec::new());
        }

        let tag_context = if self.tagger.accepts_accents {
            near.clone()
        } else {
            text::strip(&near)
        };
        let start = tag_context.chars().count();
        let single_syl = segs.len() == 1 && !segs[0].text.trim().contains(' ');
        let per_word = if elastic && single_syl {
            search_k.max(32)
        } else if modern_bundle {
            if elastic || search_k > 8 { 14 } else { 10 }
        } else {
            8
        };

        let mut cand_texts: Vec<String> = Vec::new();
        let mut components: Vec<(f64, f64, f64)> = Vec::new(); // (tag_sum, tag_min, bnd_score)
        for (i, seg) in segs.iter().enumerate() {
            let budget = if elastic && single_syl {
                search_k.max(32)
            } else if modern_bundle {
                if i == 0 {
                    (4 * search_k).max(24)
                } else {
                    (search_k + 2).max(6)
                }
            } else if i == 0 {
                (search_k + 3).max(8)
            } else {
                search_k.max(4)
            };
            let lp = self.tag_lp(&(tag_context.clone() + &seg.text))?;
            for item in self.decode(&seg.text, &lp, start, budget, per_word, modern_bundle) {
                if let Some(index) = cand_texts.iter().position(|t| *t == item.text) {
                    if item.tag_sum + seg.score > components[index].0 + components[index].2 {
                        components[index] = (item.tag_sum, item.tag_min, seg.score);
                    }
                } else {
                    components.push((item.tag_sum, item.tag_min, seg.score));
                    cand_texts.push(item.text);
                }
            }
        }
        if cand_texts.is_empty() {
            return Ok(Vec::new());
        }

        let lm_details = self.lm_scores_detailed(&near, &cand_texts, modern_bundle)?;
        let bonuses = if let Some(history) = &self.history {
            history.bonuses(context, &raw, &cand_texts)?
        } else {
            vec![0.0; cand_texts.len()]
        };

        let active_rr = if modern_bundle {
            Some(self.reranker.unwrap_or(DEFAULT_RERANKER))
        } else {
            None
        };

        let mut rich: Vec<RichCand> = cand_texts
            .into_iter()
            .enumerate()
            .map(|(i, txt)| {
                let (p_sum, p_min) = self.prior_stats(&txt);
                let nwords = text::words(&txt).len() as f64;
                RichCand {
                    text: txt,
                    lm: lm_details[i].0,
                    lm_min: lm_details[i].1,
                    tag: components[i].0,
                    tag_min: components[i].1,
                    prior: p_sum,
                    prior_min: p_min,
                    boundary: components[i].2,
                    nwords,
                    unk: lm_details[i].2,
                    history: bonuses[i],
                    exact_ok,
                }
            })
            .collect();

        rich.sort_by(|a, b| self.row_score(b, active_rr).total_cmp(&self.row_score(a, active_rr)));
        if modern_bundle {
            rich = self.diversify(rich, search_k, active_rr);
        }
        if elastic {
            return Ok(self.prune_elastic(rich, active_rr, k, &raw, screen));
        }
        rich.truncate(k);
        Ok(rich.into_iter().map(|c| c.text).collect())
    }

    pub fn suggest(
        &mut self,
        context: &str,
        screen: &str,
        raw: &str,
        k: usize,
    ) -> Result<Vec<String>> {
        ensure!(k <= 32, "native candidate budget exceeds 32");
        self.run_pipeline(context, screen, raw, k, false)
    }

    pub fn suggest_elastic(
        &mut self,
        context: &str,
        screen: &str,
        raw: &str,
        max_k: usize,
    ) -> Result<Vec<String>> {
        self.run_pipeline(context, screen, raw, max_k.min(40), true)
    }

    pub fn select(&mut self, context: &str, raw: &str, candidate: &str) -> Result<()> {
        self.select_choice(context, raw, candidate, None)
    }

    pub fn select_choice(
        &mut self,
        context: &str,
        raw: &str,
        candidate: &str,
        rejected: Option<&str>,
    ) -> Result<()> {
        match &mut self.history {
            Some(history) => history.record_choice(context, raw, candidate, rejected),
            None => bail!("native personal history is disabled"),
        }
    }

    pub fn commit(&mut self, committed: &str) -> Result<usize> {
        match &mut self.history {
            Some(history) => history.record_commit(committed),
            None => bail!("native personal history is disabled"),
        }
    }
}
