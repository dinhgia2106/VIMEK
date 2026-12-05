use crate::text;
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs,
    io::Write,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

const MAX_ENTRIES: usize = 5000;
const MAX_UNIGRAMS: usize = 8000;
const MAX_BIGRAMS: usize = 12000;
const MAX_TRIGRAMS: usize = 12000;
const NOISE_SUBS: &[&str] = &["://", "@", "\\", "http", "www."];

#[derive(Clone, Serialize, Deserialize)]
struct Entry {
    context: String,
    raw: String,
    candidate: String,
    count: f64,
    updated: f64,
}

#[derive(Clone, Serialize, Deserialize)]
struct UnigramEntry {
    word: String,
    count: f64,
    updated: f64,
}

#[derive(Clone, Serialize, Deserialize)]
struct BigramEntry {
    prev: String,
    word: String,
    count: f64,
    updated: f64,
}

#[derive(Clone, Serialize, Deserialize)]
struct TrigramEntry {
    w1: String,
    w2: String,
    w3: String,
    count: f64,
    updated: f64,
}

#[derive(Serialize, Deserialize)]
struct Document {
    version: u32,
    entries: Vec<Entry>,
    #[serde(default)]
    unigrams: Vec<UnigramEntry>,
    #[serde(default)]
    bigrams: Vec<BigramEntry>,
    #[serde(default)]
    trigrams: Vec<TrigramEntry>,
}

pub(crate) struct History {
    path: PathBuf,
    entries: Vec<Entry>,
    unigrams: HashMap<String, (f64, f64)>,
    bigrams: HashMap<(String, String), (f64, f64)>,
    trigrams: HashMap<(String, String, String), (f64, f64)>,
    revision: u64,
}

fn now() -> Result<f64> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs_f64())
}

fn decay(cnt: f64, updated: f64, t: f64) -> f64 {
    cnt * 2_f64.powf(-((t - updated).max(0.0)) / (30.0 * 86400.0))
}

fn clean_words(s: &str) -> Vec<String> {
    let folded = text::key(s, false);
    let mut out = Vec::new();
    let mut cur = String::new();
    for ch in folded.chars() {
        if text::alpha(ch) {
            cur.push(ch);
        } else if !cur.is_empty() {
            let n = cur.chars().count();
            if (1..=24).contains(&n) {
                out.push(std::mem::take(&mut cur));
            } else {
                cur.clear();
            }
        }
    }
    if !cur.is_empty() {
        let n = cur.chars().count();
        if (1..=24).contains(&n) {
            out.push(cur);
        }
    }
    out
}

fn tail_words(ctx_key: &str, n: usize) -> String {
    let ws = clean_words(ctx_key);
    ws[ws.len().saturating_sub(n)..].join(" ")
}

fn is_learnable_word(w: &str) -> bool {
    !w.is_empty() && w.chars().count() <= 24 && text::valid_syllable(w)
}

fn is_geminate_elision(source: &str, candidate: &str) -> bool {
    let cand_folded = text::key(candidate, false);
    let words: Vec<String> = text::words(&cand_folded)
        .into_iter()
        .map(text::strip)
        .collect();
    let src_len = source.chars().count();
    if words.len() < 2 || !(4..=128).contains(&src_len) {
        return false;
    }
    let plain: String = words.concat();
    let p_chars: Vec<char> = plain.chars().collect();
    if p_chars.len() != src_len + 1 {
        return false;
    }
    let mut pos = 0;
    for w in &words[..words.len() - 1] {
        pos += w.chars().count();
        if pos > 0
            && pos < p_chars.len()
            && p_chars[pos - 1] == p_chars[pos]
            && p_chars[pos].is_ascii_lowercase()
            && !matches!(p_chars[pos], 'a' | 'e' | 'i' | 'o' | 'u' | 'y')
        {
            let elided: String = p_chars[..pos]
                .iter()
                .chain(&p_chars[pos + 1..])
                .collect();
            if elided == source {
                return true;
            }
        }
    }
    false
}

fn validate(context: &str, raw: &str, candidate: &str) -> Result<()> {
    text::supported(context)?;
    text::supported(raw)?;
    text::supported(candidate)?;
    ensure!(
        context.chars().count() <= 4096
            && raw.chars().count() <= 192
            && candidate.chars().count() <= 384,
        "selection is too long"
    );
    ensure!(
        !text::key(raw, true).is_empty()
            && !text::words(candidate).is_empty()
            && candidate.chars().all(|c| c as u32 >= 32),
        "selection must contain visible text"
    );
    let source = text::key(&text::strip(raw), true);
    let plain = text::key(&text::strip(candidate), true);
    ensure!(
        source == plain || is_geminate_elision(&source, candidate),
        "selected candidate does not match raw keys"
    );
    Ok(())
}

fn trim_map<K: Clone + Eq + std::hash::Hash>(map: &mut HashMap<K, (f64, f64)>, limit: usize) {
    while map.len() > limit {
        if let Some(oldest) = map
            .iter()
            .min_by(|a, b| a.1 .1.total_cmp(&b.1 .1))
            .map(|(k, _)| k.clone())
        {
            map.remove(&oldest);
        } else {
            break;
        }
    }
}

impl History {
    pub fn load(path: PathBuf) -> Result<Self> {
        let doc = fs::read_to_string(&path)
            .ok()
            .and_then(|body| serde_json::from_str::<Document>(&body).ok());
        let Some(doc) = doc else {
            return Ok(Self {
                path,
                entries: Vec::new(),
                unigrams: HashMap::new(),
                bigrams: HashMap::new(),
                trigrams: HashMap::new(),
                revision: 0,
            });
        };
        // A valid Python history can contain text unsupported by this backend.
        // Transfer ownership to Python instead of resetting and overwriting it.
        for e in doc
            .entries
            .iter()
            .skip(doc.entries.len().saturating_sub(MAX_ENTRIES))
        {
            text::supported(&e.context)?;
            text::supported(&e.raw)?;
            text::supported(&e.candidate)?;
        }
        for u in doc
            .unigrams
            .iter()
            .skip(doc.unigrams.len().saturating_sub(MAX_UNIGRAMS))
        {
            text::supported(&u.word)?;
        }
        for b in doc
            .bigrams
            .iter()
            .skip(doc.bigrams.len().saturating_sub(MAX_BIGRAMS))
        {
            text::supported(&b.prev)?;
            text::supported(&b.word)?;
        }
        for tr in doc
            .trigrams
            .iter()
            .skip(doc.trigrams.len().saturating_sub(MAX_TRIGRAMS))
        {
            text::supported(&tr.w1)?;
            text::supported(&tr.w2)?;
            text::supported(&tr.w3)?;
        }

        let mut unigrams = HashMap::new();
        for u in doc
            .unigrams
            .into_iter()
            .skip(0)
        {
            let w = text::key(&u.word, false);
            if !w.is_empty()
                && !w.contains(' ')
                && w.chars().count() <= 24
                && u.count > 0.0
                && u.count.is_finite()
                && u.updated.is_finite()
            {
                unigrams.insert(w, (u.count, u.updated));
            }
        }
        trim_map(&mut unigrams, MAX_UNIGRAMS);

        let mut bigrams = HashMap::new();
        for b in doc.bigrams {
            let p = text::key(&b.prev, false);
            let w = text::key(&b.word, false);
            if !p.is_empty()
                && !w.is_empty()
                && !p.contains(' ')
                && !w.contains(' ')
                && p.chars().count() <= 24
                && w.chars().count() <= 24
                && b.count > 0.0
                && b.count.is_finite()
                && b.updated.is_finite()
            {
                bigrams.insert((p, w), (b.count, b.updated));
            }
        }
        trim_map(&mut bigrams, MAX_BIGRAMS);

        let mut trigrams = HashMap::new();
        for tr in doc.trigrams {
            let w1 = text::key(&tr.w1, false);
            let w2 = text::key(&tr.w2, false);
            let w3 = text::key(&tr.w3, false);
            if [&w1, &w2, &w3]
                .iter()
                .all(|x| !x.is_empty() && !x.contains(' ') && x.chars().count() <= 24)
                && tr.count > 0.0
                && tr.count.is_finite()
                && tr.updated.is_finite()
            {
                trigrams.insert((w1, w2, w3), (tr.count, tr.updated));
            }
        }
        trim_map(&mut trigrams, MAX_TRIGRAMS);

        let mut entries: Vec<Entry> = Vec::new();
        let start = doc.entries.len().saturating_sub(MAX_ENTRIES);
        for mut e in doc.entries.into_iter().skip(start) {
            if validate(&e.context, &e.raw, &e.candidate).is_err() {
                continue;
            }
            if e.count <= 0.0 || !e.count.is_finite() || !e.updated.is_finite() {
                continue;
            }
            e.context = text::key(&e.context, false);
            e.raw = text::key(&e.raw, true);
            e.candidate = text::key(&e.candidate, false);
            if let Some(old) = entries.iter_mut().find(|old| {
                old.context == e.context && old.raw == e.raw && old.candidate == e.candidate
            }) {
                *old = e;
            } else {
                entries.push(e);
            }
        }

        Ok(Self {
            path,
            entries,
            unigrams,
            bigrams,
            trigrams,
            revision: 1,
        })
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn clock_secs(&self) -> f64 {
        now().unwrap_or(0.0)
    }

    fn update_ngrams(
        unigrams: &mut HashMap<String, (f64, f64)>,
        bigrams: &mut HashMap<(String, String), (f64, f64)>,
        trigrams: &mut HashMap<(String, String, String), (f64, f64)>,
        prev_words: &[String],
        words: &[String],
        weight: f64,
        t: f64,
    ) {
        let mut p2 = if prev_words.len() >= 2 {
            prev_words[prev_words.len() - 2].clone()
        } else {
            String::new()
        };
        let mut p1 = prev_words.last().cloned().unwrap_or_default();
        for w in words {
            if is_learnable_word(w) {
                let old_u = unigrams.get(w).map_or(0.0, |&(c, u)| decay(c, u, t));
                unigrams.insert(w.clone(), ((old_u + weight).min(1e6), t));
                if is_learnable_word(&p1) {
                    let key_b = (p1.clone(), w.clone());
                    let old_b = bigrams.get(&key_b).map_or(0.0, |&(c, u)| decay(c, u, t));
                    bigrams.insert(key_b, ((old_b + weight).min(1e6), t));
                    if is_learnable_word(&p2) {
                        let key_t = (p2.clone(), p1.clone(), w.clone());
                        let old_t = trigrams.get(&key_t).map_or(0.0, |&(c, u)| decay(c, u, t));
                        trigrams.insert(key_t, ((old_t + weight).min(1e6), t));
                    }
                }
            }
            p2 = p1;
            p1 = w.clone();
        }
        trim_map(unigrams, MAX_UNIGRAMS);
        trim_map(bigrams, MAX_BIGRAMS);
        trim_map(trigrams, MAX_TRIGRAMS);
    }

    fn save_doc(
        path: &PathBuf,
        entries: &[Entry],
        unigrams: &HashMap<String, (f64, f64)>,
        bigrams: &HashMap<(String, String), (f64, f64)>,
        trigrams: &HashMap<(String, String, String), (f64, f64)>,
    ) -> Result<()> {
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| std::path::Path::new("."));
        fs::create_dir_all(parent)?;
        let mut file = tempfile::NamedTempFile::new_in(parent)?;
        let doc = Document {
            version: 1,
            entries: entries.to_vec(),
            unigrams: unigrams
                .iter()
                .map(|(w, &(count, updated))| UnigramEntry {
                    word: w.clone(),
                    count,
                    updated,
                })
                .collect(),
            bigrams: bigrams
                .iter()
                .map(|((p, w), &(count, updated))| BigramEntry {
                    prev: p.clone(),
                    word: w.clone(),
                    count,
                    updated,
                })
                .collect(),
            trigrams: trigrams
                .iter()
                .map(|((w1, w2, w3), &(count, updated))| TrigramEntry {
                    w1: w1.clone(),
                    w2: w2.clone(),
                    w3: w3.clone(),
                    count,
                    updated,
                })
                .collect(),
        };
        serde_json::to_writer(file.as_file_mut(), &doc)?;
        file.flush()?;
        file.as_file().sync_all()?;
        file.persist(path)
            .map_err(|e| e.error)
            .context("save local selection history")?;
        Ok(())
    }

    pub fn record_choice(
        &mut self,
        context: &str,
        raw: &str,
        candidate: &str,
        rejected: Option<&str>,
    ) -> Result<()> {
        validate(context, raw, candidate)?;
        if let Some(rej) = rejected {
            text::supported(rej)?;
        }
        let (context_k, raw_k, candidate_k) = (
            text::key(context, false),
            text::key(raw, true),
            text::key(candidate, false),
        );
        let rej_k = rejected
            .map(|r| text::key(r, false))
            .unwrap_or_default();
        let t = now()?;
        let mut next_entries = self.entries.clone();
        let mut next_uni = self.unigrams.clone();
        let mut next_bi = self.bigrams.clone();
        let mut next_tri = self.trigrams.clone();

        if let Some(e) = next_entries
            .iter_mut()
            .find(|e| e.context == context_k && e.raw == raw_k && e.candidate == candidate_k)
        {
            e.count = (decay(e.count, e.updated, t) + 1.0).min(1e6);
            e.updated = t;
        } else {
            next_entries.push(Entry {
                context: context_k.clone(),
                raw: raw_k.clone(),
                candidate: candidate_k.clone(),
                count: 1.0,
                updated: t,
            });
        }
        if !rej_k.is_empty() && rej_k != candidate_k {
            let tail2 = tail_words(&context_k, 2);
            next_entries.retain_mut(|e| {
                if e.raw == raw_k
                    && e.candidate == rej_k
                    && (e.context == context_k || (!tail2.is_empty() && tail_words(&e.context, 2) == tail2))
                {
                    let d = decay(e.count, e.updated, t) * 0.45;
                    if d < 0.05 {
                        return false;
                    }
                    e.count = d;
                    e.updated = t;
                }
                true
            });
        }
        if next_entries.len() > MAX_ENTRIES {
            let oldest = next_entries
                .iter()
                .enumerate()
                .min_by(|a, b| a.1.updated.total_cmp(&b.1.updated))
                .map(|(i, _)| i)
                .unwrap();
            next_entries.remove(oldest);
        }

        let ctx_ws = clean_words(&context_k);
        let prev_slice = &ctx_ws[ctx_ws.len().saturating_sub(2)..];
        let cand_ws = clean_words(&candidate_k);
        Self::update_ngrams(&mut next_uni, &mut next_bi, &mut next_tri, prev_slice, &cand_ws, 1.0, t);

        Self::save_doc(&self.path, &next_entries, &next_uni, &next_bi, &next_tri)?;
        self.entries = next_entries;
        self.unigrams = next_uni;
        self.bigrams = next_bi;
        self.trigrams = next_tri;
        self.revision = self.revision.wrapping_add(1);
        Ok(())
    }

    pub fn record_commit(&mut self, committed: &str) -> Result<usize> {
        text::supported(committed)?;
        ensure!(
            committed.chars().count() <= 4096
                && committed
                    .chars()
                    .all(|c| c as u32 >= 32 || matches!(c, '\t' | '\r' | '\n')),
            "invalid committed text"
        );
        let low = text::lower(committed);
        if NOISE_SUBS.iter().any(|sub| low.contains(sub)) {
            return Ok(0);
        }
        let mut clauses = Vec::new();
        for clause in committed.split(|c| matches!(c, '.' | '!' | '?' | ';' | ':' | ',' | '\r' | '\n')) {
            if text::strip(clause) == clause {
                continue;
            }
            let ws = clean_words(clause);
            if !ws.is_empty() {
                clauses.push(ws);
            }
        }
        if clauses.is_empty() {
            return Ok(0);
        }
        let t = now()?;
        let mut next_uni = self.unigrams.clone();
        let mut next_bi = self.bigrams.clone();
        let mut next_tri = self.trigrams.clone();
        let mut learned = 0usize;
        for ws in &clauses {
            Self::update_ngrams(&mut next_uni, &mut next_bi, &mut next_tri, &[], ws, 0.30, t);
            learned += ws.len();
        }
        Self::save_doc(&self.path, &self.entries, &next_uni, &next_bi, &next_tri)?;
        self.unigrams = next_uni;
        self.bigrams = next_bi;
        self.trigrams = next_tri;
        self.revision = self.revision.wrapping_add(1);
        Ok(learned)
    }

    pub fn user_syllables(
        &self,
        allow_toneless: bool,
    ) -> Result<HashMap<String, Vec<(String, f64)>>> {
        let t = now()?;
        let mut out: HashMap<String, Vec<(String, f64)>> = HashMap::new();
        for (word, &(cnt, upd)) in &self.unigrams {
            let c = decay(cnt, upd, t);
            let plain = text::strip(word);
            let has_marks = plain != *word;
            let min_c = if has_marks { 0.25 } else { 2.0 };
            if c < min_c || (!allow_toneless && !has_marks) {
                continue;
            }
            if plain.chars().count() != word.chars().count() {
                continue;
            }
            if plain.chars().all(|ch| ch.is_ascii_lowercase()) && is_learnable_word(word) {
                out.entry(plain).or_default().push((word.clone(), c));
            }
        }
        Ok(out)
    }

    pub fn user_bigrams(&self) -> Result<HashMap<(String, String), f64>> {
        let t = now()?;
        let mut out: HashMap<(String, String), f64> = HashMap::new();
        for (pair, &(cnt, upd)) in &self.bigrams {
            let c = decay(cnt, upd, t);
            if c >= 0.25 {
                out.insert(pair.clone(), c);
            }
        }
        Ok(out)
    }

    pub fn bonuses(&self, context: &str, raw: &str, candidates: &[String]) -> Result<Vec<f64>> {
        let (ctx_k, raw_k) = (text::key(context, false), text::key(raw, true));
        let raw_k_len = raw_k.chars().count();
        let t = now()?;
        let tail2 = tail_words(&ctx_k, 2);
        let tail1 = tail_words(&ctx_k, 1);
        let mut totals = HashMap::<&str, f64>::new();
        let mut sub_spans: Vec<(&str, &str, f64)> = Vec::new();
        for e in &self.entries {
            let c = decay(e.count, e.updated, t);
            if c <= 0.0 {
                continue;
            }
            if e.raw == raw_k {
                let w = if e.context == ctx_k {
                    1.0
                } else if !tail2.is_empty() && tail_words(&e.context, 2) == tail2 {
                    0.75
                } else if !tail1.is_empty() && tail_words(&e.context, 1) == tail1 {
                    0.45
                } else {
                    0.12
                };
                *totals.entry(&e.candidate).or_default() += c * w;
            } else {
                let e_len = e.raw.chars().count();
                if e_len >= 4
                    && raw_k_len > e_len
                    && (raw_k.starts_with(&e.raw) || raw_k.ends_with(&e.raw))
                {
                    sub_spans.push((&e.raw, &e.candidate, c));
                }
            }
        }
        let ctx_ws = clean_words(&ctx_k);
        let init_p2 = if ctx_ws.len() >= 2 {
            ctx_ws[ctx_ws.len() - 2].as_str()
        } else {
            ""
        };
        let init_p1 = ctx_ws.last().map_or("", String::as_str);

        Ok(candidates
            .iter()
            .map(|c| {
                let cand_k = text::key(c, false);
                let exact_bonus =
                    4.2 * totals.get(cand_k.as_str()).copied().unwrap_or(0.0).ln_1p();
                let mut sub_bonus = 0.0_f64;
                if !sub_spans.is_empty() {
                    let denom = raw_k_len.max(1) as f64;
                    for &(s_src, s_cand, s_cnt) in &sub_spans {
                        let cov = (s_src.chars().count() as f64) / denom;
                        let matched = (raw_k.starts_with(s_src)
                            && (cand_k == s_cand
                                || cand_k
                                    .strip_prefix(s_cand)
                                    .is_some_and(|rest| rest.starts_with(' '))))
                            || (raw_k.ends_with(s_src)
                                && (cand_k == s_cand
                                    || cand_k
                                        .strip_suffix(s_cand)
                                        .is_some_and(|rest| rest.ends_with(' '))));
                        if matched {
                            sub_bonus = sub_bonus.max(2.2 * cov * s_cnt.ln_1p());
                        }
                    }
                }
                let ws = clean_words(&cand_k);
                let mut tri_bonus = 0.0;
                let mut bi_bonus = 0.0;
                let mut uni_bonus = 0.0;
                if !ws.is_empty()
                    && (!self.trigrams.is_empty()
                        || !self.bigrams.is_empty()
                        || !self.unigrams.is_empty())
                {
                    let mut p2 = init_p2.to_string();
                    let mut p1 = init_p1.to_string();
                    for w in &ws {
                        if let Some(&(cnt, upd)) = self.unigrams.get(w) {
                            uni_bonus += decay(cnt, upd, t).ln_1p();
                        }
                        if !p1.is_empty() {
                            if let Some(&(cnt, upd)) = self.bigrams.get(&(p1.clone(), w.clone())) {
                                bi_bonus += decay(cnt, upd, t).ln_1p();
                            }
                            if !p2.is_empty() {
                                if let Some(&(cnt, upd)) =
                                    self.trigrams.get(&(p2.clone(), p1.clone(), w.clone()))
                                {
                                    tri_bonus += decay(cnt, upd, t).ln_1p();
                                }
                            }
                        }
                        p2 = p1;
                        p1 = w.clone();
                    }
                    uni_bonus /= ws.len() as f64;
                }
                exact_bonus + sub_bonus + 2.4 * tri_bonus + 1.45 * bi_bonus + 0.35 * uni_bonus
            })
            .collect())
    }
}
