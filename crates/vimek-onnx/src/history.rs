use crate::text;
use anyhow::{bail, ensure, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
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
const CLAUSE_OPENING: &[char] = &['(', '[', '{', '"', '\'', '«', '„', '“', '‘'];
const CLAUSE_CLOSING: &[char] = &[')', ']', '}', '"', '\'', '”', '’', '»', '…'];

#[derive(Clone, Serialize, Deserialize)]
struct Entry {
    context: String,
    raw: String,
    candidate: String,
    count: f64,
    #[serde(default)]
    neg_count: f64,
    updated: f64,
}

#[derive(Clone, Serialize, Deserialize)]
struct UnigramEntry {
    word: String,
    count: f64,
    #[serde(default)]
    exp_count: f64,
    updated: f64,
}

#[derive(Clone, Serialize, Deserialize)]
struct BigramEntry {
    prev: String,
    word: String,
    count: f64,
    #[serde(default)]
    neg_count: f64,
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

pub(crate) struct UserVocabSnapshot {
    pub syllables: HashMap<String, Vec<(String, f64)>>,
    pub unigrams: HashMap<String, f64>,
    pub plain_bigrams: HashMap<(String, String), f64>,
}

pub(crate) struct History {
    path: PathBuf,
    entries: Vec<Entry>,
    /// `word -> (count, exp_count, updated)`
    unigrams: HashMap<String, (f64, f64, f64)>,
    /// `(prev, word) -> (count, neg_count, updated)`
    bigrams: HashMap<(String, String), (f64, f64, f64)>,
    /// `(w1, w2, w3) -> (count, updated)`
    trigrams: HashMap<(String, String, String), (f64, f64)>,
    revision: u64,
}

fn now() -> Result<f64> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs_f64())
}

fn decay(cnt: f64, updated: f64, t: f64) -> f64 {
    cnt * 2_f64.powf(-((t - updated).max(0.0)) / (30.0 * 86400.0))
}

pub(crate) fn delta_mem(pos: f64, neg: f64) -> f64 {
    4.5 * (pos / (1.0 + 0.5 * neg)).ln_1p() - 3.8 * (neg / (1.0 + 0.5 * pos)).ln_1p()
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

fn clean_clause_words(clause: &str) -> Option<Vec<String>> {
    let mut out = Vec::new();
    for raw_tok in clause.split(text::space).filter(|t| !t.is_empty()) {
        if raw_tok.chars().any(char::is_numeric) {
            return None;
        }
        let trimmed = raw_tok
            .trim_start_matches(CLAUSE_OPENING)
            .trim_end_matches(CLAUSE_CLOSING);
        if trimmed.is_empty() || !trimmed.chars().any(char::is_alphanumeric) {
            continue;
        }
        let w = text::key(trimmed, false);
        if !text::is_admissible_token(&w) {
            return None;
        }
        out.push(w);
    }
    Some(out)
}

fn tail_words(ctx_key: &str, n: usize) -> String {
    let ws = clean_words(ctx_key);
    ws[ws.len().saturating_sub(n)..].join(" ")
}

fn is_learnable_word(w: &str) -> bool {
    text::is_admissible_token(w)
}

pub(crate) fn is_geminate_elision(source: &str, candidate: &str) -> bool {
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

fn validate_negative(context: &str, raw: &str, candidate: &str) -> Result<()> {
    text::supported(context)?;
    text::supported(raw)?;
    text::supported(candidate)?;
    ensure!(
        context.chars().count() <= 4096
            && raw.chars().count() <= 192
            && candidate.chars().count() <= 384,
        "selection is too long"
    );
    let cand_folded = text::key(candidate, false);
    let cand_tokens = text::words(&cand_folded);
    ensure!(
        !text::key(&text::strip(raw), true).is_empty()
            && !cand_tokens.is_empty()
            && candidate.chars().all(|c| c as u32 >= 32),
        "selection must contain visible text"
    );
    ensure!(
        cand_tokens.iter().all(|w| text::is_admissible_token(w)),
        "selected candidate contains non-admissible tokens"
    );
    Ok(())
}

fn validate(context: &str, raw: &str, candidate: &str) -> Result<()> {
    validate_negative(context, raw, candidate)?;
    let source = text::key(&text::strip(raw), true);
    let plain = text::key(&text::strip(candidate), true);
    ensure!(
        source == plain || is_geminate_elision(&source, candidate),
        "selected candidate does not match raw keys"
    );
    Ok(())
}

fn trim_map_2<K: Clone + Eq + std::hash::Hash>(map: &mut HashMap<K, (f64, f64)>, limit: usize) {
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

fn trim_map_3<K: Clone + Eq + std::hash::Hash>(map: &mut HashMap<K, (f64, f64, f64)>, limit: usize) {
    while map.len() > limit {
        if let Some(oldest) = map
            .iter()
            .min_by(|a, b| a.1 .2.total_cmp(&b.1 .2))
            .map(|(k, _)| k.clone())
        {
            map.remove(&oldest);
        } else {
            break;
        }
    }
}

fn empty_history(path: PathBuf) -> History {
    History {
        path,
        entries: Vec::new(),
        unigrams: HashMap::new(),
        bigrams: HashMap::new(),
        trigrams: HashMap::new(),
        revision: 0,
    }
}

impl History {
    pub fn load(path: PathBuf) -> Result<Self> {
        let Ok(body) = fs::read_to_string(&path) else {
            return Ok(empty_history(path));
        };
        let Ok(val) = serde_json::from_str::<Value>(&body) else {
            return Ok(empty_history(path));
        };
        if let Some(ver) = val.get("version").and_then(Value::as_u64) {
            if ver == 0 || ver > 2 {
                bail!("unsupported history version {ver}");
            }
        }
        let Ok(doc) = serde_json::from_value::<Document>(val) else {
            return Ok(empty_history(path));
        };
        if doc.version == 0 || doc.version > 2 {
            bail!("unsupported history version {}", doc.version);
        }
        let is_v1 = doc.version == 1;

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
        let u_skip = doc.unigrams.len().saturating_sub(MAX_UNIGRAMS);
        for u in doc.unigrams.into_iter().skip(u_skip) {
            let w = text::key(&u.word, false);
            if !text::is_admissible_token(&w)
                || u.count <= 0.0
                || u.exp_count < 0.0
                || !u.count.is_finite()
                || !u.exp_count.is_finite()
                || !u.updated.is_finite()
            {
                continue;
            }
            let c = u.count;
            let exp_c = if is_v1 {
                if text::strip(&w) != w {
                    c
                } else {
                    0.0
                }
            } else {
                u.exp_count
            };
            unigrams.insert(w, (c, exp_c, u.updated));
        }
        trim_map_3(&mut unigrams, MAX_UNIGRAMS);

        let mut bigrams = HashMap::new();
        let b_skip = doc.bigrams.len().saturating_sub(MAX_BIGRAMS);
        for b in doc.bigrams.into_iter().skip(b_skip) {
            let p = text::key(&b.prev, false);
            let w = text::key(&b.word, false);
            let neg_c = if is_v1 { 0.0 } else { b.neg_count };
            if !text::is_admissible_token(&p)
                || !text::is_admissible_token(&w)
                || b.count < 0.0
                || neg_c < 0.0
                || (b.count <= 0.0 && neg_c <= 0.0)
                || !b.count.is_finite()
                || !b.neg_count.is_finite()
                || !b.updated.is_finite()
            {
                continue;
            }
            bigrams.insert((p, w), (b.count, neg_c, b.updated));
        }
        trim_map_3(&mut bigrams, MAX_BIGRAMS);

        let mut trigrams = HashMap::new();
        let t_skip = doc.trigrams.len().saturating_sub(MAX_TRIGRAMS);
        for tr in doc.trigrams.into_iter().skip(t_skip) {
            let w1 = text::key(&tr.w1, false);
            let w2 = text::key(&tr.w2, false);
            let w3 = text::key(&tr.w3, false);
            if [&w1, &w2, &w3]
                .iter()
                .all(|x| text::is_admissible_token(x))
                && tr.count > 0.0
                && tr.count.is_finite()
                && tr.updated.is_finite()
            {
                trigrams.insert((w1, w2, w3), (tr.count, tr.updated));
            }
        }
        trim_map_2(&mut trigrams, MAX_TRIGRAMS);

        let mut entries: Vec<Entry> = Vec::new();
        let start = doc.entries.len().saturating_sub(MAX_ENTRIES);
        for mut e in doc.entries.into_iter().skip(start) {
            if !e.count.is_finite() || !e.neg_count.is_finite() || !e.updated.is_finite() {
                continue;
            }
            let neg_c = if is_v1 { 0.0 } else { e.neg_count };
            if e.count < 0.0 || neg_c < 0.0 || (e.count <= 0.0 && neg_c <= 0.0) {
                continue;
            }
            let valid = if e.count > 0.0 {
                validate(&e.context, &e.raw, &e.candidate).is_ok()
            } else {
                validate_negative(&e.context, &e.raw, &e.candidate).is_ok()
            };
            if !valid {
                continue;
            }
            e.neg_count = neg_c;
            e.context = text::key(&e.context, false);
            e.raw = text::key(&text::strip(&e.raw), true);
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

    #[allow(clippy::too_many_arguments)]
    fn update_ngrams(
        unigrams: &mut HashMap<String, (f64, f64, f64)>,
        bigrams: &mut HashMap<(String, String), (f64, f64, f64)>,
        trigrams: &mut HashMap<(String, String, String), (f64, f64)>,
        prev_words: &[String],
        words: &[String],
        weight: f64,
        exp_weight: f64,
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
                let (old_u, old_exp) = unigrams
                    .get(w)
                    .map_or((0.0, 0.0), |&(c, ec, u)| (decay(c, u, t), decay(ec, u, t)));
                unigrams.insert(
                    w.clone(),
                    ((old_u + weight).min(1e6), (old_exp + exp_weight).min(1e6), t),
                );
                if is_learnable_word(&p1) {
                    let key_b = (p1.clone(), w.clone());
                    let (old_b, old_neg) = bigrams
                        .get(&key_b)
                        .map_or((0.0, 0.0), |&(c, nc, u)| (decay(c, u, t), decay(nc, u, t)));
                    bigrams.insert(key_b, ((old_b + weight).min(1e6), old_neg, t));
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
        trim_map_3(unigrams, MAX_UNIGRAMS);
        trim_map_3(bigrams, MAX_BIGRAMS);
        trim_map_2(trigrams, MAX_TRIGRAMS);
    }

    #[allow(clippy::too_many_arguments)]
    fn penalize_rejected(
        entries: &mut Vec<Entry>,
        bigrams: &mut HashMap<(String, String), (f64, f64, f64)>,
        context_k: &str,
        raw_plain: &str,
        extra_raw: &str,
        rej_k: &str,
        prev_words: &[String],
        pos_words: &[String],
        neg_delta: f64,
        count_mul: f64,
        bi_neg_delta: f64,
        t: f64,
    ) {
        let rej_ws = clean_words(rej_k);
        if rej_ws.is_empty() || !rej_ws.iter().all(|w| text::is_admissible_token(w)) {
            return;
        }
        let rej_plain = text::key(&text::strip(rej_k), true);
        let rej_raw = if !raw_plain.is_empty()
            && (raw_plain == rej_plain || is_geminate_elision(raw_plain, rej_k))
        {
            raw_plain.to_string()
        } else {
            rej_plain
        };
        let mut target_raws: Vec<String> = Vec::new();
        if !rej_raw.is_empty() {
            target_raws.push(rej_raw);
        }
        if !extra_raw.is_empty() && !target_raws.iter().any(|r| r == extra_raw) {
            target_raws.push(extra_raw.to_string());
        }
        if target_raws.is_empty() {
            return;
        }
        let tail2 = tail_words(context_k, 2);
        for tgt_raw in &target_raws {
            let mut saw_exact = false;
            entries.retain_mut(|e| {
                if e.raw == *tgt_raw
                    && e.candidate == rej_k
                    && (e.context == context_k
                        || (!tail2.is_empty() && tail_words(&e.context, 2) == tail2))
                {
                    if e.context == context_k {
                        saw_exact = true;
                    }
                    let d_pos = decay(e.count, e.updated, t) * count_mul;
                    let new_pos = if d_pos < 0.05 { 0.0 } else { d_pos };
                    let d_neg = (decay(e.neg_count, e.updated, t) + neg_delta).min(1e6);
                    if new_pos < 0.05 && d_neg < 0.05 {
                        return false;
                    }
                    e.count = new_pos;
                    e.neg_count = d_neg;
                    e.updated = t;
                }
                true
            });
            if !saw_exact && neg_delta > 0.0 && validate_negative(context_k, tgt_raw, rej_k).is_ok() {
                entries.push(Entry {
                    context: context_k.to_string(),
                    raw: tgt_raw.clone(),
                    candidate: rej_k.to_string(),
                    count: 0.0,
                    neg_count: neg_delta.min(1e6),
                    updated: t,
                });
            }
        }

        let mut pos_bi: HashSet<(String, String)> = HashSet::new();
        let mut pp1 = prev_words.last().cloned().unwrap_or_default();
        for w in pos_words {
            if is_learnable_word(&pp1) && is_learnable_word(w) {
                pos_bi.insert((pp1.clone(), w.clone()));
            }
            pp1 = w.clone();
        }
        let mut rp1 = prev_words.last().cloned().unwrap_or_default();
        for w in &rej_ws {
            if is_learnable_word(&rp1) && is_learnable_word(w) {
                let key_b = (rp1.clone(), w.clone());
                if !pos_bi.contains(&key_b) {
                    let (old_b, old_neg) = bigrams
                        .get(&key_b)
                        .map_or((0.0, 0.0), |&(c, nc, u)| (decay(c, u, t), decay(nc, u, t)));
                    bigrams.insert(key_b, (old_b, (old_neg + bi_neg_delta).min(1e6), t));
                }
            }
            rp1 = w.clone();
        }
        trim_map_3(bigrams, MAX_BIGRAMS);
    }

    fn trim_entries(entries: &mut Vec<Entry>) {
        while entries.len() > MAX_ENTRIES {
            if let Some(oldest) = entries
                .iter()
                .enumerate()
                .min_by(|a, b| a.1.updated.total_cmp(&b.1.updated))
                .map(|(i, _)| i)
            {
                entries.remove(oldest);
            } else {
                break;
            }
        }
    }

    fn save_doc(
        path: &PathBuf,
        entries: &[Entry],
        unigrams: &HashMap<String, (f64, f64, f64)>,
        bigrams: &HashMap<(String, String), (f64, f64, f64)>,
        trigrams: &HashMap<(String, String, String), (f64, f64)>,
    ) -> Result<()> {
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| std::path::Path::new("."));
        fs::create_dir_all(parent)?;
        let mut file = tempfile::NamedTempFile::new_in(parent)?;
        let doc = Document {
            version: 2,
            entries: entries.to_vec(),
            unigrams: unigrams
                .iter()
                .map(|(w, &(count, exp_count, updated))| UnigramEntry {
                    word: w.clone(),
                    count,
                    exp_count,
                    updated,
                })
                .collect(),
            bigrams: bigrams
                .iter()
                .map(|((p, w), &(count, neg_count, updated))| BigramEntry {
                    prev: p.clone(),
                    word: w.clone(),
                    count,
                    neg_count,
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
        let context_k = text::key(context, false);
        let raw_k = text::key(&text::strip(raw), true);
        let candidate_k = text::key(candidate, false);
        let rej_k = rejected.map(|r| text::key(r, false)).unwrap_or_default();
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
            e.neg_count = decay(e.neg_count, e.updated, t);
            e.updated = t;
        } else {
            next_entries.push(Entry {
                context: context_k.clone(),
                raw: raw_k.clone(),
                candidate: candidate_k.clone(),
                count: 1.0,
                neg_count: 0.0,
                updated: t,
            });
        }

        let ctx_ws = clean_words(&context_k);
        let prev_slice = &ctx_ws[ctx_ws.len().saturating_sub(2)..];
        let cand_ws = clean_words(&candidate_k);
        Self::update_ngrams(
            &mut next_uni,
            &mut next_bi,
            &mut next_tri,
            prev_slice,
            &cand_ws,
            1.0,
            1.0,
            t,
        );

        if !rej_k.is_empty() && rej_k != candidate_k {
            let rej_plain = text::key(&text::strip(&rej_k), true);
            if raw_k == rej_plain || is_geminate_elision(&raw_k, &rej_k) {
                Self::penalize_rejected(
                    &mut next_entries,
                    &mut next_bi,
                    &context_k,
                    &raw_k,
                    "",
                    &rej_k,
                    prev_slice,
                    &cand_ws,
                    1.0,
                    0.45,
                    0.5,
                    t,
                );
            }
        }
        Self::trim_entries(&mut next_entries);
        trim_map_3(&mut next_uni, MAX_UNIGRAMS);
        trim_map_3(&mut next_bi, MAX_BIGRAMS);
        trim_map_2(&mut next_tri, MAX_TRIGRAMS);

        Self::save_doc(&self.path, &next_entries, &next_uni, &next_bi, &next_tri)?;
        self.entries = next_entries;
        self.unigrams = next_uni;
        self.bigrams = next_bi;
        self.trigrams = next_tri;
        self.revision = self.revision.wrapping_add(1);
        Ok(())
    }

    pub fn record_override(
        &mut self,
        context: &str,
        raw: &str,
        committed: &str,
        rejected: Option<&str>,
        weight: f64,
    ) -> Result<()> {
        text::supported(context)?;
        text::supported(raw)?;
        text::supported(committed)?;
        if let Some(rej) = rejected {
            text::supported(rej)?;
        }
        ensure!(
            context.chars().count() <= 4096
                && raw.chars().count() <= 192
                && committed.chars().count() <= 384
                && weight.is_finite()
                && weight > 0.0,
            "invalid override input"
        );
        let context_k = text::key(context, false);
        let committed_k = text::key(committed, false);
        let comm_words: Vec<String> = text::words(&committed_k)
            .into_iter()
            .map(str::to_string)
            .collect();
        ensure!(
            !comm_words.is_empty() && comm_words.iter().all(|w| text::is_admissible_token(w)),
            "committed override contains inadmissible token"
        );
        let raw_plain = text::key(&text::strip(raw), true);
        let comm_plain = text::key(&text::strip(&committed_k), true);
        let raw_k = if !raw_plain.is_empty()
            && (raw_plain == comm_plain || is_geminate_elision(&raw_plain, &committed_k))
        {
            raw_plain.clone()
        } else {
            comm_plain.clone()
        };
        ensure!(!raw_k.is_empty(), "override plain key is empty");

        let rej_k = rejected.map(|r| text::key(r, false)).unwrap_or_default();
        let t = now()?;
        let mut next_entries = self.entries.clone();
        let mut next_uni = self.unigrams.clone();
        let mut next_bi = self.bigrams.clone();
        let mut next_tri = self.trigrams.clone();

        if let Some(e) = next_entries
            .iter_mut()
            .find(|e| e.context == context_k && e.raw == raw_k && e.candidate == committed_k)
        {
            e.count = (decay(e.count, e.updated, t) + weight).min(1e6);
            let damped_neg = decay(e.neg_count, e.updated, t) * 0.35;
            e.neg_count = if damped_neg < 0.05 { 0.0 } else { damped_neg };
            e.updated = t;
        } else {
            next_entries.push(Entry {
                context: context_k.clone(),
                raw: raw_k.clone(),
                candidate: committed_k.clone(),
                count: weight.min(1e6),
                neg_count: 0.0,
                updated: t,
            });
        }

        let ctx_ws = clean_words(&context_k);
        let prev_slice = &ctx_ws[ctx_ws.len().saturating_sub(2)..];
        Self::update_ngrams(
            &mut next_uni,
            &mut next_bi,
            &mut next_tri,
            prev_slice,
            &comm_words,
            weight,
            weight,
            t,
        );

        if !rej_k.is_empty() && rej_k != committed_k {
            let extra_raw = if raw_plain == comm_plain {
                raw_k.as_str()
            } else {
                ""
            };
            Self::penalize_rejected(
                &mut next_entries,
                &mut next_bi,
                &context_k,
                &raw_plain,
                extra_raw,
                &rej_k,
                prev_slice,
                &comm_words,
                weight,
                0.35,
                0.5 * weight,
                t,
            );
        }
        Self::trim_entries(&mut next_entries);
        trim_map_3(&mut next_uni, MAX_UNIGRAMS);
        trim_map_3(&mut next_bi, MAX_BIGRAMS);
        trim_map_2(&mut next_tri, MAX_TRIGRAMS);

        Self::save_doc(&self.path, &next_entries, &next_uni, &next_bi, &next_tri)?;
        self.entries = next_entries;
        self.unigrams = next_uni;
        self.bigrams = next_bi;
        self.trigrams = next_tri;
        self.revision = self.revision.wrapping_add(1);
        Ok(())
    }

    pub fn retract_choice(&mut self, context: &str, raw: &str, wrong_candidate: &str) -> Result<()> {
        text::supported(context)?;
        text::supported(raw)?;
        text::supported(wrong_candidate)?;
        ensure!(
            context.chars().count() <= 4096
                && raw.chars().count() <= 192
                && wrong_candidate.chars().count() <= 384,
            "retraction fields are too long"
        );
        let context_k = text::key(context, false);
        let cand_k = text::key(wrong_candidate, false);
        let cand_words: Vec<String> = text::words(&cand_k)
            .into_iter()
            .map(str::to_string)
            .collect();
        ensure!(
            !cand_words.is_empty() && cand_words.iter().all(|w| text::is_admissible_token(w)),
            "wrong_candidate contains inadmissible token"
        );
        let raw_plain = text::key(&text::strip(raw), true);
        let cand_plain = text::key(&text::strip(&cand_k), true);
        let raw_k = if !raw_plain.is_empty()
            && (raw_plain == cand_plain || is_geminate_elision(&raw_plain, &cand_k))
        {
            raw_plain
        } else {
            cand_plain
        };
        ensure!(!raw_k.is_empty(), "retraction plain key is empty");
        let t = now()?;

        let mut next_entries = self.entries.clone();
        let mut next_uni = self.unigrams.clone();
        let mut next_bi = self.bigrams.clone();
        let mut next_tri = self.trigrams.clone();

        if let Some(e) = next_entries
            .iter_mut()
            .find(|e| e.context == context_k && e.raw == raw_k && e.candidate == cand_k)
        {
            let dec_c = decay(e.count, e.updated, t);
            let dec_neg = decay(e.neg_count, e.updated, t);
            e.count = (dec_c - dec_c.min(1.0)).max(0.0);
            e.neg_count = (dec_neg + 1.25).min(1e6);
            e.updated = t;
        } else {
            next_entries.push(Entry {
                context: context_k.clone(),
                raw: raw_k.clone(),
                candidate: cand_k.clone(),
                count: 0.0,
                neg_count: 1.25,
                updated: t,
            });
        }

        let ctx_ws = clean_words(&context_k);
        let prev_slice = &ctx_ws[ctx_ws.len().saturating_sub(2)..];
        let cand_ws = clean_words(&cand_k);
        let mut p2 = if prev_slice.len() >= 2 {
            prev_slice[prev_slice.len() - 2].clone()
        } else {
            String::new()
        };
        let mut p1 = prev_slice.last().cloned().unwrap_or_default();
        for w in &cand_ws {
            if let Some(&(c, ec, u)) = next_uni.get(w) {
                let dc = decay(c, u, t);
                let dec_e = decay(ec, u, t);
                let nc = (dc - dc.min(1.0)).max(0.0);
                let ne = (dec_e - dec_e.min(1.0)).max(0.0);
                if nc < 1e-6 && ne < 1e-6 {
                    next_uni.remove(w);
                } else {
                    next_uni.insert(w.clone(), (nc, ne, t));
                }
            }
            if !p1.is_empty() && is_learnable_word(&p1) && is_learnable_word(w) {
                let key_b = (p1.clone(), w.clone());
                let (dc, dneg) = next_bi
                    .get(&key_b)
                    .map_or((0.0, 0.0), |&(c, neg_c, u)| (decay(c, u, t), decay(neg_c, u, t)));
                let nc = {
                    let v = (dc - dc.min(1.0)).max(0.0);
                    if v < 1e-6 { 0.0 } else { v }
                };
                let n_neg = (dneg + 0.5).min(1e6);
                next_bi.insert(key_b, (nc, n_neg, t));
                if !p2.is_empty() && is_learnable_word(&p2) {
                    let key_t = (p2.clone(), p1.clone(), w.clone());
                    if let Some(&(c, u)) = next_tri.get(&key_t) {
                        let dc = decay(c, u, t);
                        let nc = (dc - dc.min(1.0)).max(0.0);
                        if nc < 1e-6 {
                            next_tri.remove(&key_t);
                        } else {
                            next_tri.insert(key_t, (nc, t));
                        }
                    }
                }
            }
            p2 = p1;
            p1 = w.clone();
        }
        Self::trim_entries(&mut next_entries);
        trim_map_3(&mut next_uni, MAX_UNIGRAMS);
        trim_map_3(&mut next_bi, MAX_BIGRAMS);
        trim_map_2(&mut next_tri, MAX_TRIGRAMS);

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
        let low_all = text::lower(committed);
        if NOISE_SUBS.iter().any(|sub| low_all.contains(sub)) {
            return Ok(0);
        }
        let t = now()?;
        let mut clauses = Vec::new();
        for clause in committed.split(|c| matches!(c, '.' | '!' | '?' | ';' | ':' | ',' | '\r' | '\n')) {
            if clause.trim_matches(text::space).is_empty() {
                continue;
            }
            let Some(ws) = clean_clause_words(clause) else {
                continue;
            };
            if ws.is_empty() {
                continue;
            }
            let has_diacritics = text::strip(clause) != clause;
            let attested_cnt = ws
                .iter()
                .filter(|w| {
                    self.unigrams.get(*w).is_some_and(|&(c, ec, u)| {
                        let dc = decay(c, u, t);
                        let dec_e = decay(ec, u, t);
                        if text::strip(w) != **w {
                            dc >= 0.25
                        } else {
                            dec_e >= 0.85 || dc >= 0.60
                        }
                    })
                })
                .count();
            if has_diacritics || attested_cnt >= 2 {
                clauses.push(ws);
            }
        }
        if clauses.is_empty() {
            return Ok(0);
        }
        let mut next_uni = self.unigrams.clone();
        let mut next_bi = self.bigrams.clone();
        let mut next_tri = self.trigrams.clone();
        let mut learned = 0usize;
        for ws in &clauses {
            Self::update_ngrams(
                &mut next_uni,
                &mut next_bi,
                &mut next_tri,
                &[],
                ws,
                0.30,
                0.0,
                t,
            );
            learned += ws.len();
        }
        Self::save_doc(&self.path, &self.entries, &next_uni, &next_bi, &next_tri)?;
        self.unigrams = next_uni;
        self.bigrams = next_bi;
        self.trigrams = next_tri;
        self.revision = self.revision.wrapping_add(1);
        Ok(learned)
    }

    pub fn snapshot(&self) -> Result<UserVocabSnapshot> {
        let t = now()?;
        let mut neighbors: HashMap<&str, HashSet<&str>> = HashMap::new();
        let mut plain_bigrams: HashMap<(String, String), f64> = HashMap::new();
        for ((prev, word), &(cnt, neg_cnt, upd)) in &self.bigrams {
            let c_pos = decay(cnt, upd, t);
            let c_neg = decay(neg_cnt, upd, t);
            let eff = c_pos / (1.0 + 0.5 * c_neg);
            if eff >= 0.25 && prev != word {
                neighbors.entry(prev.as_str()).or_default().insert(word.as_str());
                neighbors.entry(word.as_str()).or_default().insert(prev.as_str());
            }
            if eff > 0.01 {
                let pu = text::strip(prev);
                let pv = text::strip(word);
                if !pu.is_empty() && !pv.is_empty() {
                    *plain_bigrams.entry((pu, pv)).or_default() += eff;
                }
            }
        }

        let mut syllables: HashMap<String, Vec<(String, f64)>> = HashMap::new();
        let mut unigrams: HashMap<String, f64> = HashMap::new();
        for (word, &(cnt, exp_cnt, upd)) in &self.unigrams {
            if !is_learnable_word(word) {
                continue;
            }
            let c = decay(cnt, upd, t);
            let exp_c = decay(exp_cnt, upd, t);
            if c > 0.01 {
                unigrams.insert(word.clone(), c);
            }
            let plain = text::strip(word);
            if plain.chars().count() != word.chars().count()
                || !plain.chars().all(|ch| ch.is_ascii_lowercase())
            {
                continue;
            }
            let admitted = if plain != *word {
                c >= 0.25
            } else {
                let n_nbr = neighbors.get(word.as_str()).map_or(0, HashSet::len);
                exp_c >= 0.85 || c >= 2.0 || (c >= 0.90 && n_nbr >= 2)
            };
            if admitted {
                syllables
                    .entry(plain)
                    .or_default()
                    .push((word.clone(), c));
            }
        }

        Ok(UserVocabSnapshot {
            syllables,
            unigrams,
            plain_bigrams,
        })
    }

    #[allow(dead_code)]
    pub fn user_syllables(&self) -> Result<HashMap<String, Vec<(String, f64)>>> {
        Ok(self.snapshot()?.syllables)
    }

    #[allow(dead_code)]
    pub fn user_syllables_with(&self, allow_toneless: bool) -> Result<HashMap<String, Vec<(String, f64)>>> {
        let mut syms = self.snapshot()?.syllables;
        if !allow_toneless {
            syms.retain(|plain, forms| {
                forms.retain(|(w, _)| w != plain);
                !forms.is_empty()
            });
        }
        Ok(syms)
    }

    pub fn user_bigrams(&self) -> Result<HashMap<(String, String), f64>> {
        let t = now()?;
        let mut out: HashMap<(String, String), f64> = HashMap::new();
        for (pair, &(cnt, neg_cnt, upd)) in &self.bigrams {
            let c_pos = decay(cnt, upd, t);
            let c_neg = decay(neg_cnt, upd, t);
            let eff = c_pos / (1.0 + 0.5 * c_neg);
            if eff >= 0.25 {
                out.insert(pair.clone(), eff);
            }
        }
        Ok(out)
    }

    fn context_masses<'a>(
        &'a self,
        ctx_k: &str,
        raw_k: &str,
        t: f64,
    ) -> HashMap<&'a str, (f64, f64)> {
        let tail2 = tail_words(ctx_k, 2);
        let tail1 = tail_words(ctx_k, 1);
        let mut masses: HashMap<&'a str, (f64, f64)> = HashMap::new();
        for e in &self.entries {
            if e.raw == raw_k {
                let c_pos = decay(e.count, e.updated, t);
                let c_neg = decay(e.neg_count, e.updated, t);
                let w = if e.context == ctx_k {
                    1.0
                } else if !tail2.is_empty() && tail_words(&e.context, 2) == tail2 {
                    0.75
                } else if !tail1.is_empty() && tail_words(&e.context, 1) == tail1 {
                    0.45
                } else {
                    0.12
                };
                let slot = masses.entry(e.candidate.as_str()).or_insert((0.0, 0.0));
                slot.0 += w * c_pos;
                slot.1 += w * c_neg;
            }
        }
        masses
    }

    pub fn pinned_candidates(&self, context: &str, raw: &str) -> Result<Vec<String>> {
        let ctx_k = text::key(context, false);
        let raw_k = text::key(&text::strip(raw), true);
        if raw_k.is_empty() {
            return Ok(Vec::new());
        }
        let t = now()?;
        let masses = self.context_masses(&ctx_k, &raw_k, t);
        let mut scored: Vec<(f64, &str)> = masses
            .into_iter()
            .filter_map(|(cand, (pos, neg))| {
                let dm = delta_mem(pos, neg);
                (dm > 0.25).then_some((dm, cand))
            })
            .collect();
        scored.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cmp(b.1)));
        scored.truncate(4);
        Ok(scored.into_iter().map(|(_, c)| c.to_string()).collect())
    }

    #[allow(dead_code)]
    pub fn plain_bigram_bonus(&self, u_plain: &str, v_plain: &str) -> Result<f64> {
        let up = u_plain.to_ascii_lowercase();
        let vp = v_plain.to_ascii_lowercase();
        if up.is_empty() || vp.is_empty() {
            return Ok(0.0);
        }
        let t = now()?;
        let mut c2 = 0.0;
        for ((prev, word), &(cnt, neg_cnt, upd)) in &self.bigrams {
            if text::strip(prev) == up && text::strip(word) == vp {
                let cp = decay(cnt, upd, t);
                let cn = decay(neg_cnt, upd, t);
                c2 += cp / (1.0 + 0.5 * cn);
            }
        }
        Ok(1.15 * c2.ln_1p())
    }

    pub fn bonuses(&self, context: &str, raw: &str, candidates: &[String]) -> Result<Vec<f64>> {
        let ctx_k = text::key(context, false);
        let raw_k = text::key(&text::strip(raw), true);
        let raw_k_len = raw_k.chars().count();
        let t = now()?;
        let masses = self.context_masses(&ctx_k, &raw_k, t);

        let mut sub_spans: Vec<(&str, &str, f64)> = Vec::new();
        for e in &self.entries {
            let c_pos = decay(e.count, e.updated, t);
            let c_neg = decay(e.neg_count, e.updated, t);
            let eff_c = c_pos / (1.0 + 0.5 * c_neg);
            if eff_c > 0.0
                && e.raw != raw_k
                && e.raw.chars().count() >= 4
                && raw_k_len > e.raw.chars().count()
                && (raw_k.starts_with(&e.raw) || raw_k.ends_with(&e.raw))
            {
                sub_spans.push((&e.raw, &e.candidate, eff_c));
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
                let (pos, neg) = masses.get(cand_k.as_str()).copied().unwrap_or((0.0, 0.0));
                let mem_margin = delta_mem(pos, neg);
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
                        if let Some(&(cnt, _exp, upd)) = self.unigrams.get(w) {
                            uni_bonus += decay(cnt, upd, t).ln_1p();
                        }
                        if !p1.is_empty() {
                            if let Some(&(cnt, neg_cnt, upd)) =
                                self.bigrams.get(&(p1.clone(), w.clone()))
                            {
                                let c2_pos = decay(cnt, upd, t);
                                let c2_neg = decay(neg_cnt, upd, t);
                                bi_bonus += (c2_pos / (1.0 + 0.5 * c2_neg)).ln_1p();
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
                mem_margin + sub_bonus + 2.4 * tri_bonus + 1.45 * bi_bonus + 0.35 * uni_bonus
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn v1_and_v2_compatibility_and_future_version_fallback() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("suggest-history.json");

        // Version 1 loads seamlessly: accented word gets exp_count = count, plain ASCII gets 0.0.
        let t_now = now().unwrap();
        std::fs::write(
            &file,
            serde_json::to_vec(&json!({
                "version": 1,
                "entries": [{ "context": "đi vào", "raw": "conga", "candidate": "cổng a", "count": 1.5, "updated": t_now }],
                "unigrams": [
                    { "word": "cổng", "count": 1.5, "updated": t_now },
                    { "word": "var", "count": 0.6, "updated": t_now }
                ],
                "bigrams": [{ "prev": "cổng", "word": "a", "count": 1.5, "updated": t_now }]
            }))
            .unwrap(),
        )
        .unwrap();
        let h = History::load(file.clone()).unwrap();
        let syms = h.user_syllables().unwrap();
        assert!(syms.contains_key("cong"));
        assert!(!syms.contains_key("var"), "v1 passive ASCII with c=0.6 must not auto-admit");

        // Version > 2 returns Err without overwriting file.
        let v3_bytes = serde_json::to_vec(&json!({ "version": 3, "entries": [] })).unwrap();
        std::fs::write(&file, &v3_bytes).unwrap();
        assert!(History::load(file.clone()).is_err());
        assert_eq!(std::fs::read(&file).unwrap(), v3_bytes);

        // Corrupt JSON resets safely in memory.
        std::fs::write(&file, b"{corrupt").unwrap();
        let recovered = History::load(file).unwrap();
        assert_eq!(recovered.revision(), 0);
    }

    #[test]
    fn one_shot_override_pins_and_admits_plain_vocab_and_retract_undoes_choice() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("suggest-history.json");
        let mut h = History::load(file.clone()).unwrap();

        // 1-shot manual override admits plain ASCII words ("check", "var", "wfh") immediately.
        h.record_override("đi xem", "checkvar", "check var", None, 1.25)
            .unwrap();
        h.record_override("hôm nay", "dianchua", "dì ăn chưa", Some("đi ăn chưa"), 1.25)
            .unwrap();
        let syms = h.user_syllables().unwrap();
        assert!(syms.contains_key("check") && syms.contains_key("var"));
        assert_eq!(h.pinned_candidates("đi xem", "checkvar").unwrap(), vec!["check var"]);
        let b = h
            .bonuses("hôm nay", "dianchua", &["dì ăn chưa".into(), "đi ăn chưa".into()])
            .unwrap();
        assert!(b[0] > 3.5 && b[1] < -1.0, "bonuses={b:?}");
        assert!(h.plain_bigram_bonus("check", "var").unwrap() > 0.8);

        // False-positive accept followed by retract_choice + undo_repair override.
        h.record_choice("đi vào", "conga", "con gà", None).unwrap();
        assert_eq!(h.pinned_candidates("đi vào", "conga").unwrap(), vec!["con gà"]);
        h.retract_choice("đi vào", "conga", "con gà").unwrap();
        assert!(h.pinned_candidates("đi vào", "conga").unwrap().is_empty());
        let after_retract = h.bonuses("đi vào", "conga", &["con gà".into()]).unwrap();
        assert!(after_retract[0] < -2.5, "retracted candidate must carry negative margin: {after_retract:?}");

        h.record_override("đi vào", "conga", "cổng a", Some("con gà"), 1.25)
            .unwrap();
        assert_eq!(h.pinned_candidates("đi vào", "conga").unwrap(), vec!["cổng a"]);

        // Reload Document v2 from disk and verify parity.
        let reloaded = History::load(file).unwrap();
        assert_eq!(reloaded.pinned_candidates("đi vào", "conga").unwrap(), vec!["cổng a"]);
        let b2 = reloaded
            .bonuses("đi vào", "conga", &["cổng a".into(), "con gà".into()])
            .unwrap();
        assert!(b2[0] > 3.5 && b2[1] < -3.5, "reloaded bonuses={b2:?}");
    }

    #[test]
    fn record_commit_filters_noise_and_admits_attested_or_accented_clauses() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("suggest-history.json");
        let mut h = History::load(file).unwrap();

        // Noise / secrets / numbers in clause are dropped completely.
        assert_eq!(h.record_commit("gọi 0912345678 hôm nay, gửi abc@x.com!").unwrap(), 0);
        assert_eq!(h.record_commit("Hôm nay vui, xem tại https://example.com nhé").unwrap(), 0);
        // Valid accented clause with standalone dash separator learns passive counts cleanly.
        assert_eq!(h.record_commit("Hà Nội - Sài Gòn.").unwrap(), 4);
        assert_eq!(h.record_commit("Hôm nay đi làm vui.").unwrap(), 5);
    }

    #[test]
    fn override_rejection_key_matches_python_when_plain_differs() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("suggest-history.json");
        let mut h = History::load(file.clone()).unwrap();
        h.record_choice("đi vào", "conga", "con gà", None).unwrap();
        let before_ga = h.bonuses("đi vào", "conga", &["con gà".into()]).unwrap()[0];
        h.retract_choice("đi vào", "conga", "con gà").unwrap();
        h.record_override("đi vào", "conga", "con gái", Some("con gà"), 1.25)
            .unwrap();
        let reloaded = History::load(file).unwrap();
        assert!(
            reloaded
                .entries
                .iter()
                .any(|e| e.context == "đi vào" && e.raw == "conga" && e.candidate == "con gà")
        );
        assert!(
            !reloaded
                .entries
                .iter()
                .any(|e| e.raw == "congai" && e.candidate == "con gà")
        );
        assert!(reloaded.pinned_candidates("đi vào", "conga").unwrap().is_empty());
        assert!(reloaded.bonuses("đi vào", "conga", &["con gà".into()]).unwrap()[0] < before_ga - 5.0);
        assert!(reloaded.bonuses("đi vào", "congai", &["con gái".into()]).unwrap()[0] > 5.0);
    }
}
