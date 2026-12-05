use crate::{
    history::History,
    model::{self, CharGraph},
    text, Paths,
};
use anyhow::{bail, ensure, Context, Result};
use ort::{session::Session, value::Tensor};
use std::collections::{BTreeMap, HashMap, HashSet};

const DEFAULT_RERANKER: [f64; 4] = [0.25, 0.15, 0.08, 0.20]; // [lm_min, tag_min, prior, prior_min]
const ASCII_LOWER_BYTES: &[u8; 26] = b"abcdefghijklmnopqrstuvwxyz";

fn fnv1a_vocab_hash(tokens: &[String]) -> u32 {
    let mut h: u32 = 0x811c_9dc5;
    for tok in tokens {
        for &b in tok.as_bytes() {
            h ^= b as u32;
            h = h.wrapping_mul(0x0100_0193);
        }
        h ^= 0x0a;
        h = h.wrapping_mul(0x0100_0193);
    }
    h
}

struct Collocations {
    pairs: HashMap<(String, String), (f64, f64)>,
    cased_pairs: HashMap<(String, String), (f64, f64)>,
    pair_key_stats: HashMap<(String, String), (f64, f64)>,
    plain_key_counts: HashMap<(String, String), f64>,
    desig_heads: HashMap<String, (f64, f64)>,
    desig_plains: HashMap<String, (String, f64)>,
    by_plain: HashMap<(String, String), Vec<(String, String, f64, f64)>>,
}

impl Collocations {
    fn from_file(path: &std::path::Path, vocab_tokens: &[String]) -> Option<Self> {
        let raw = std::fs::read(path).ok()?;
        if raw.len() < 12 || &raw[0..4] != b"VMCL" {
            return None;
        }
        let ver = u16::from_le_bytes([raw[4], raw[5]]);
        let meta_u16 = u16::from_le_bytes([raw[6], raw[7]]) as usize;
        let v_hash = u32::from_le_bytes([raw[8], raw[9], raw[10], raw[11]]);
        if v_hash != fnv1a_vocab_hash(vocab_tokens) {
            return None;
        }
        let specials = ["<pad>", "<unk>", "<bos>", "<eos>", "<num>"];
        let mut id_to_tok: Vec<String> = specials.iter().map(|s| (*s).to_string()).collect();
        id_to_tok.extend(vocab_tokens.iter().cloned());
        let n_vocab = id_to_tok.len();

        let mut cased_pairs: HashMap<(String, String), (f64, f64)> = HashMap::new();
        let mut ordered_cased: Vec<(String, String)> = Vec::new();
        let mut raw_key_stats: Vec<(String, String, f64, f64)> = Vec::new();
        let mut desig_heads: HashMap<String, (f64, f64)> = HashMap::new();

        if ver == 1 {
            let body = &raw[12..];
            if body.len() % 6 != 0 {
                return None;
            }
            cased_pairs.reserve(body.len() / 6);
            ordered_cased.reserve(body.len() / 6);
            for chunk in body.chunks_exact(6) {
                let u_id = u16::from_le_bytes([chunk[0], chunk[1]]) as usize;
                let v_id = u16::from_le_bytes([chunk[2], chunk[3]]) as usize;
                if u_id < n_vocab && v_id < n_vocab {
                    let key = (id_to_tok[u_id].clone(), id_to_tok[v_id].clone());
                    let pmi = chunk[4] as f64 / 20.0;
                    let cnll = chunk[5] as f64 / 20.0;
                    if !cased_pairs.contains_key(&key) {
                        ordered_cased.push(key.clone());
                    }
                    cased_pairs.insert(key, (pmi, cnll));
                }
            }
        } else if ver == 2 {
            if raw.len() < 16 {
                return None;
            }
            let n_desig = meta_u16;
            let n_pairs = u32::from_le_bytes([raw[12], raw[13], raw[14], raw[15]]) as usize;
            let expected = 16usize
                .checked_add(n_desig.checked_mul(4)?)?
                .checked_add(n_pairs.checked_mul(8)?)?;
            if raw.len() != expected {
                return None;
            }
            let mut off = 16usize;
            for _ in 0..n_desig {
                let u_id = u16::from_le_bytes([raw[off], raw[off + 1]]) as usize;
                let d_pmi = raw[off + 2] as f64 / 20.0;
                let d_rate = raw[off + 3] as f64 / 255.0;
                off += 4;
                if u_id < n_vocab {
                    desig_heads.insert(text::lower(&id_to_tok[u_id]), (d_pmi, d_rate));
                }
            }
            cased_pairs.reserve(n_pairs);
            ordered_cased.reserve(n_pairs);
            raw_key_stats.reserve(n_pairs);
            for chunk in raw[off..].chunks_exact(8) {
                let u_id = u16::from_le_bytes([chunk[0], chunk[1]]) as usize;
                let v_id = u16::from_le_bytes([chunk[2], chunk[3]]) as usize;
                if u_id < n_vocab && v_id < n_vocab {
                    let ut = id_to_tok[u_id].clone();
                    let vt = id_to_tok[v_id].clone();
                    let pmi = chunk[4] as f64 / 20.0;
                    let cnll = chunk[5] as f64 / 20.0;
                    let kp_prob = (-(chunk[6] as f64 / 20.0)).exp();
                    let k_cnt = ((chunk[7] as f64 / 20.0).exp() - 1.0).max(0.0);
                    let key = (ut.clone(), vt.clone());
                    if !cased_pairs.contains_key(&key) {
                        ordered_cased.push(key.clone());
                    }
                    cased_pairs.insert(key, (pmi, cnll));
                    raw_key_stats.push((ut, vt, kp_prob, k_cnt));
                }
            }
        } else {
            return None;
        }

        let mut pairs: HashMap<(String, String), (f64, f64)> =
            HashMap::with_capacity(cased_pairs.len());
        let mut ordered_lower: Vec<(String, String)> = Vec::with_capacity(cased_pairs.len());
        for (u, v) in ordered_cased {
            if let Some(&(pmi, cnll)) = cased_pairs.get(&(u.clone(), v.clone())) {
                let ul = text::lower(&u);
                let vl = text::lower(&v);
                let lkey = (ul, vl);
                match pairs.get(&lkey).copied() {
                    None => {
                        ordered_lower.push(lkey.clone());
                        pairs.insert(lkey, (pmi, cnll));
                    }
                    Some((p_old, c_old)) => {
                        if (pmi - 0.5 * cnll) > (p_old - 0.5 * c_old) {
                            pairs.insert(lkey, (pmi, cnll));
                        }
                    }
                }
            }
        }

        let mut pair_key_stats: HashMap<(String, String), (f64, f64)> =
            HashMap::with_capacity(raw_key_stats.len());
        let mut plain_key_counts: HashMap<(String, String), f64> = HashMap::new();
        for (u, v, kp_prob, k_cnt) in raw_key_stats {
            let ul = text::lower(&u);
            let vl = text::lower(&v);
            let lkey = (ul.clone(), vl.clone());
            if pair_key_stats
                .get(&lkey)
                .is_none_or(|&(old_kp, _)| kp_prob > old_kp)
            {
                pair_key_stats.insert(lkey, (kp_prob, k_cnt));
            }
            let pk = (text::strip(&ul), text::strip(&vl));
            if k_cnt > plain_key_counts.get(&pk).copied().unwrap_or(0.0) {
                plain_key_counts.insert(pk, k_cnt);
            }
        }

        let mut desig_plains: HashMap<String, (String, f64)> = HashMap::new();
        let mut best_desig_key: HashMap<String, (f64, f64)> = HashMap::new();
        let mut dh_keys: Vec<&String> = desig_heads.keys().collect();
        dh_keys.sort();
        for w_low in dh_keys {
            let (d_pmi, d_rate) = desig_heads[w_low];
            let pw = text::strip(w_low);
            let better = best_desig_key.get(&pw).is_none_or(|&(old_pmi, old_rate)| {
                d_pmi
                    .total_cmp(&old_pmi)
                    .then_with(|| d_rate.total_cmp(&old_rate))
                    .is_gt()
            });
            if better {
                best_desig_key.insert(pw.clone(), (d_pmi, d_rate));
                desig_plains.insert(pw, (w_low.clone(), d_pmi));
            }
        }

        let mut by_plain: HashMap<(String, String), Vec<(String, String, f64, f64)>> =
            HashMap::new();
        for (u, v) in ordered_lower {
            if let Some(&(pmi, cnll)) = pairs.get(&(u.clone(), v.clone())) {
                let pu = text::strip(&u);
                let pv = text::strip(&v);
                by_plain
                    .entry((pu, pv))
                    .or_default()
                    .push((u, v, pmi, cnll));
            }
        }
        for rows in by_plain.values_mut() {
            rows.sort_by(|a, b| (b.2 - 0.5 * b.3).total_cmp(&(a.2 - 0.5 * a.3)));
            rows.truncate(8);
        }
        Some(Self {
            pairs,
            cased_pairs,
            pair_key_stats,
            plain_key_counts,
            desig_heads,
            desig_plains,
            by_plain,
        })
    }

    fn lookup(&self, u: &str, v: &str) -> Option<(f64, f64)> {
        self.pairs
            .get(&(text::lower(u), text::lower(v)))
            .copied()
    }

    fn lookup_key_stats(&self, u: &str, v: &str) -> Option<(f64, f64)> {
        self.pair_key_stats
            .get(&(text::lower(u), text::lower(v)))
            .copied()
    }

    fn plain_pair_count(&self, pu: &str, pv: &str) -> f64 {
        self.plain_key_counts
            .get(&(pu.to_ascii_lowercase(), pv.to_ascii_lowercase()))
            .copied()
            .unwrap_or(0.0)
    }

    fn has_designator_head(&self, word: &str, min_pmi: f64) -> bool {
        self.desig_heads
            .get(&text::lower(word))
            .is_some_and(|&(d_pmi, _)| d_pmi >= min_pmi)
    }

    fn plain_designator_head(&self, plain_stem: &str, min_pmi: f64) -> Option<(&str, f64)> {
        self.desig_plains
            .get(&plain_stem.to_ascii_lowercase())
            .and_then(|(w, d_pmi)| (*d_pmi >= min_pmi).then_some((w.as_str(), *d_pmi)))
    }

    fn prefers_upper_designator(&self, prev_word: &str, letter_low: &str) -> bool {
        let pl = text::lower(prev_word);
        let up_l = letter_low.to_ascii_uppercase();
        let lo_c = self.cased_pairs.get(&(pl.clone(), letter_low.to_string()));
        let up_c = self.cased_pairs.get(&(pl.clone(), up_l));
        if let Some(&(up_pmi, _)) = up_c {
            if lo_c.is_none_or(|&(lo_pmi, _)| up_pmi >= lo_pmi - 0.5) {
                return true;
            }
        }
        if lo_c.is_some_and(|&(lo_pmi, _)| lo_pmi >= 2.2) {
            return false;
        }
        if self.has_designator_head(&pl, 0.85) {
            return true;
        }
        false
    }

    fn plain_candidates(&self, pu: &str, pv: &str) -> &[(String, String, f64, f64)] {
        self.by_plain
            .get(&(pu.to_ascii_lowercase(), pv.to_ascii_lowercase()))
            .map_or(&[], Vec::as_slice)
    }
}

fn derive_loanword_sets(
    lexicon: &HashMap<String, u64>,
    extra_words: &HashSet<String>,
    accented_plains: &HashSet<String>,
) -> (HashSet<String>, HashSet<String>) {
    let mut loanwords = HashSet::new();
    let mut prefixes = HashSet::new();
    let mut candidates: HashSet<String> = lexicon.keys().cloned().collect();
    for w in extra_words {
        candidates.insert(w.to_ascii_lowercase());
    }
    for raw_w in candidates {
        let w = raw_w.to_ascii_lowercase();
        if !(3..=18).contains(&w.len())
            || !w.bytes().all(|b| b.is_ascii_alphabetic())
            || !text::has_vowel(&w)
        {
            continue;
        }
        if accented_plains.contains(&w) {
            continue;
        }
        let is_exp = extra_words.contains(&w);
        if text::strict_vn_ascii(&w) && !is_exp {
            continue;
        }
        let cnt = lexicon.get(&w).copied().unwrap_or(0);
        let has_vn_split = (1..w.len()).any(|i| {
            let (l, r) = (&w[..i], &w[i..]);
            text::strict_vn_ascii(l)
                && text::strict_vn_ascii(r)
                && lexicon.get(l).copied().unwrap_or(0) >= 500
                && lexicon.get(r).copied().unwrap_or(0) >= 500
        }) || (w.len() >= 3
            && text::strict_vn_ascii(&w[..w.len() - 1])
            && lexicon.get(&w[..w.len() - 1]).copied().unwrap_or(0) >= 1000);
        let min_cnt = if has_vn_split { 180 } else { 5 };
        if !is_exp && cnt < min_cnt {
            continue;
        }
        for plen in 4..=w.len() {
            prefixes.insert(w[..plen].to_string());
        }
        loanwords.insert(w);
    }
    (loanwords, prefixes)
}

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
    lm_init: f64,
    lm_min: f64,
    has_trans: bool,
    tag: f64,
    tag_min: f64,
    prior: f64,
    prior_min: f64,
    epmi_mean: f64,
    parallel_bonus: f64,
    boundary: f64,
    nwords: f64,
    unk: usize,
    history: f64,
    exact_ok: bool,
    bi_stats: Option<Vec<(f64, f64, f64, bool)>>,
    has_desig_pair: bool,
    cohesive_alt: bool,
}

#[derive(Clone)]
struct TagRichRow {
    lp: Vec<f32>,
    g_u: Option<Vec<f32>>,
    g_v: Option<Vec<f32>>,
    p_up: Option<Vec<f32>>,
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
    sf_rank: usize,
    upper_head: bool,
    batch_infer: bool,
    tag_out_dim: usize,
    sf_u: Option<Vec<Vec<f32>>>,
    sf_v: Option<Vec<Vec<f32>>>,
    sf_scale: f64,
    lm: Session,
    lm_vocab: HashMap<String, i64>,
    lm_max_len: usize,
    lm_mid_id: i64,
    lm_preserve_upper_az: bool,
    collocations: Option<Collocations>,
    lexicon: HashMap<String, u64>,
    vn_non_strict: HashSet<String>,
    foreign_lexicon: HashSet<String>,
    foreign_prefixes: HashSet<String>,
    base_syllables: HashMap<String, Vec<Syllable>>,
    syllables: HashMap<String, Vec<Syllable>>,
    base_prior_map: HashMap<String, f64>,
    prior_map: HashMap<String, f64>,
    user_lexicon: HashSet<String>,
    synced_rev: u64,
    synced_at: f64,
    weights: [f64; 4],
    reranker: [f64; 4],
    reranker_epmi: f64,
    reranker_enabled: bool,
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
        let mut reranker = DEFAULT_RERANKER;
        let mut reranker_epmi = 0.35_f64;
        let mut reranker_enabled = true;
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
                    reranker_enabled = !rr_obj.is_empty();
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
                    if let Some(v_epmi) = rr_obj.get("epmi") {
                        let val = v_epmi
                            .as_f64()
                            .context("reranker.epmi must be numeric")?;
                        ensure!(val.is_finite(), "reranker.epmi must be finite");
                        reranker_epmi = val;
                    }
                    reranker = rr;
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
        let exe = std::env::current_exe()?;
        let lib_name = if cfg!(windows) {
            "onnxruntime.dll"
        } else if cfg!(target_os = "macos") {
            "libonnxruntime.dylib"
        } else {
            "libonnxruntime.so"
        };
        let beside_exe = exe.with_file_name(lib_name);
        let runtime = if beside_exe.is_file() {
            beside_exe
        } else if cfg!(target_os = "macos") {
            // Inside VIMEK.app/Contents/MacOS/VIMEK, Frameworks sits at ../Frameworks/.
            exe.parent()
                .and_then(|p| p.parent())
                .map(|contents| contents.join("Frameworks").join(lib_name))
                .filter(|p| p.is_file())
                .unwrap_or(beside_exe)
        } else {
            beside_exe
        };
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
        let tag_m_cfg = &tagger_cfg["model"];
        let sf_rank = tag_m_cfg
            .get("sf_rank")
            .and_then(|v| v.as_u64())
            .unwrap_or(0) as usize;
        let upper_head = tag_m_cfg
            .get("upper_head")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let batch_infer = tag_m_cfg
            .get("batch_infer")
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
            || sf_rank > 0;
        let tag_out_dim = 30 + 2 * sf_rank + usize::from(upper_head);

        let parse_sf_mat = |field: &str| -> Result<Option<Vec<Vec<f32>>>> {
            if sf_rank == 0 {
                return Ok(None);
            }
            let Some(rows) = tagger_cfg.get(field).and_then(|v| v.as_array()) else {
                return Ok(None);
            };
            ensure!(rows.len() == 30, "tagger {field} must have 30 rows");
            let mut mat = Vec::with_capacity(30);
            for row in rows {
                let arr = row
                    .as_array()
                    .with_context(|| format!("{field} row must be an array"))?;
                ensure!(
                    arr.len() == sf_rank,
                    "{field} row must match sf_rank ({sf_rank})"
                );
                let mut vec_r = Vec::with_capacity(sf_rank);
                for v in arr {
                    let val = v
                        .as_f64()
                        .with_context(|| format!("{field} entry must be numeric"))?;
                    let val32 = val as f32;
                    ensure!(
                        val.is_finite() && val32.is_finite(),
                        "{field} entry must be finite f32"
                    );
                    vec_r.push(val32);
                }
                mat.push(vec_r);
            }
            Ok(Some(mat))
        };
        let sf_u = parse_sf_mat("sf_u")?;
        let sf_v = parse_sf_mat("sf_v")?;
        let sf_scale = if sf_rank > 0 {
            let s = tagger_cfg
                .get("sf_scale")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0);
            ensure!(s.is_finite(), "sf_scale must be finite");
            s
        } else {
            0.0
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
        let lm_preserve_upper_az = lm_cfg
            .get("data")
            .and_then(|d| d.get("preserve_upper_az"))
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let mut lm_vocab = HashMap::new();
        for (i, tok) in ["<pad>", "<unk>", "<bos>", "<eos>", "<num>"]
            .into_iter()
            .enumerate()
        {
            lm_vocab.insert(tok.to_string(), i as i64);
        }
        let mut lm_vocab_tokens = Vec::new();
        for (i, tok) in lm_cfg["vocab"]
            .as_array()
            .context("LM vocabulary must be an array")?
            .iter()
            .enumerate()
        {
            let s = tok.as_str().context("LM token must be text")?.to_string();
            lm_vocab.insert(s.clone(), i as i64 + 5);
            lm_vocab_tokens.push(s);
        }
        let lm_mid_id = lm_vocab.get("<mid>").copied().unwrap_or(2);
        let collocations = Collocations::from_file(&paths.lm.join("collocations.bin"), &lm_vocab_tokens);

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

        let mut extra_foreign: HashSet<String> = HashSet::new();
        if let Some(arr) = boundary_cfg.get("foreign_lexicon").and_then(|v| v.as_array()) {
            for item in arr {
                if let Some(s) = item.as_str() {
                    extra_foreign.insert(s.to_ascii_lowercase());
                }
            }
        }

        let mut syllables = HashMap::new();
        let mut prior_map = HashMap::new();
        for (plain, rows) in table.as_object().context("syllables must be an object")? {
            if plain.is_empty() || !plain.bytes().all(|b| b.is_ascii_lowercase()) {
                continue;
            }
            let has_v = text::has_vowel(plain);
            if !has_v && plain.len() > 1 && text::is_onset_digraph(plain) {
                continue;
            }
            let rows = rows
                .as_array()
                .context("syllable readings must be an array")?;
            let mut agg: HashMap<String, f64> = HashMap::new();
            for row in rows {
                let form = row[0].as_str().context("syllable form must be text")?;
                let cnt_f = row[1].as_f64().context("syllable count must be numeric")?;
                ensure!(
                    cnt_f.is_finite() && cnt_f >= 0.0,
                    "syllable count must be finite and nonnegative"
                );
                let cnt_i = cnt_f.trunc();
                let norm = text::lower(&UnicodeNormStr::nfc_str(form));
                if cnt_i < 1.0 || text::strip(&norm) != *plain || !text::valid_syllable(&norm) {
                    continue;
                }
                let entry = agg.entry(norm).or_insert(0.0);
                *entry += cnt_i;
                ensure!(entry.is_finite(), "syllable count sum overflowed");
            }
            if agg.is_empty() {
                continue;
            }
            let mut valid_rows: Vec<(String, f64)> = agg.into_iter().collect();
            valid_rows.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
            let raw_sum: f64 = valid_rows.iter().map(|r| r.1).sum();
            ensure!(raw_sum.is_finite(), "syllable family total overflowed");
            if !has_v && plain.len() > 1 && raw_sum < 50.0 {
                if !valid_rows.iter().any(|(n, _)| lm_vocab.contains_key(n)) {
                    continue;
                }
            }
            let raw_total = raw_sum.max(1.0);
            let valid_len = valid_rows.len();
            let mut kept_rows: Vec<(String, f64)> = Vec::new();
            for (norm, c) in valid_rows {
                if has_v && c < 25.0 {
                    let share = c / raw_total;
                    if norm != *plain {
                        if share < 0.0005 && !lm_vocab.contains_key(&norm) {
                            continue;
                        }
                    } else if valid_len >= 2 && share < 0.05 && !lm_vocab.contains_key(&norm) {
                        continue;
                    }
                }
                kept_rows.push((norm, c));
            }
            if kept_rows.is_empty() {
                continue;
            }
            let kept_total: f64 = kept_rows.iter().map(|r| r.1).sum::<f64>().max(1.0);
            let mut readings = Vec::with_capacity(kept_rows.len());
            for (norm, c) in kept_rows {
                let share = c.max(1.0) / kept_total;
                let prior = share.ln();
                prior_map
                    .entry(norm.clone())
                    .and_modify(|p: &mut f64| *p = p.max(prior))
                    .or_insert(prior);
                readings.push(Syllable {
                    labels: norm.chars().map(text::label).collect(),
                    form: norm,
                    prior,
                    share,
                });
            }
            syllables.insert(plain.clone(), readings);
        }
        let mut vn_non_strict: HashSet<String> = syllables
            .iter()
            .filter(|(p, rows)| rows.iter().any(|s| s.form != **p))
            .map(|(p, _)| p.clone())
            .collect();
        for p in syllables.keys() {
            let plen = p.chars().count();
            if !vn_non_strict.contains(p)
                && (2..=4).contains(&plen)
                && text::has_vowel(p)
                && text::single_vowel_cluster(p)
                && !text::strict_vn_ascii(p)
                && lexicon.get(p).copied().unwrap_or(0) >= 1000
            {
                vn_non_strict.insert(p.clone());
            }
        }
        let (foreign_lexicon, foreign_prefixes) =
            derive_loanword_sets(&lexicon, &extra_foreign, &vn_non_strict);
        let base_syllables = syllables.clone();
        let base_prior_map = prior_map.clone();
        Ok(Self {
            boundary,
            tagger,
            transitions,
            sf_rank,
            upper_head,
            batch_infer,
            tag_out_dim,
            sf_u,
            sf_v,
            sf_scale,
            lm,
            lm_vocab,
            lm_max_len,
            lm_mid_id,
            lm_preserve_upper_az,
            collocations,
            lexicon,
            vn_non_strict,
            foreign_lexicon,
            foreign_prefixes,
            base_syllables,
            syllables,
            base_prior_map,
            prior_map,
            user_lexicon: HashSet::new(),
            synced_rev: 0,
            synced_at: f64::NEG_INFINITY,
            weights,
            reranker,
            reranker_epmi,
            reranker_enabled,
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
                let norm = text::lower(&UnicodeNormStr::nfc_str(&form));
                if norm.chars().count() != plain.chars().count()
                    || text::strip(&norm) != plain
                    || !text::valid_syllable(&norm)
                {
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

    fn token_cost(
        &self,
        seg: &str,
        is_run_end: bool,
        run_len: usize,
        prev_seg: &str,
        next_keep: f64,
    ) -> (f64, f64) {
        let unknown_logp = -4.0_f64;
        if run_len == 1 {
            return (
                if text::vowel(seg) || self.lexicon.contains_key(seg) {
                    0.0
                } else {
                    unknown_logp
                },
                1.0,
            );
        }
        if !self.foreign_lexicon.is_empty()
            && self.foreign_lexicon.contains(seg)
            && !(text::strict_vn_ascii(seg) && self.count(seg) >= 500)
        {
            return (-0.30, 0.20);
        }
        let len = seg.chars().count();
        if len >= 2 {
            if text::is_onset_digraph(seg) {
                if is_run_end && len <= 3 {
                    return ((unknown_logp * 0.75).max(-3.0), 1.0);
                }
                return (unknown_logp.min(-4.50), 1.0);
            }
            let cnt = self.count(seg);
            if !text::has_vowel(seg) {
                if (2..=6).contains(&len) && cnt >= 100 && text::is_vn_consonant_only(seg) {
                    return (-0.55, 1.0);
                }
                if is_run_end && len <= 3 {
                    return ((unknown_logp * 0.75).max(-3.0), 1.0);
                }
                return (unknown_logp.min(-4.50), 1.0);
            }
            let is_single_syl =
                text::strict_vn_ascii(seg) || self.vn_non_strict.contains(seg);
            if is_single_syl {
                if cnt >= 500 {
                    return (0.0, 1.0);
                }
                if cnt >= 50 {
                    return (-0.12 * (500.0 / (cnt as f64)).ln(), 1.0);
                }
                if cnt >= 1 && text::strict_vn_ascii(seg) {
                    return (-0.28 - 0.35 * (50.0 / (cnt as f64)).ln(), 1.0);
                }
                if cnt >= 1 && len <= 3 {
                    return (-0.45, 1.0);
                }
                return (unknown_logp, 1.0);
            }
            if len >= 4 && !self.foreign_lexicon.is_empty() {
                let is_elided_for = (is_run_end && self.foreign_prefixes.contains(seg))
                    || ASCII_LOWER_BYTES
                        .iter()
                        .any(|&b| self.foreign_lexicon.contains(&format!("{seg}{}", b as char)));
                if is_elided_for {
                    return (-1.60, 0.25);
                }
            }
            return (unknown_logp.min(-4.50), 1.0);
        }

        let prev_len = prev_seg.chars().count();
        if prev_len >= 2
            && self.count(prev_seg) >= 200
            && (is_run_end || next_keep <= -0.25)
            && !{
                let joined = format!("{prev_seg}{seg}");
                text::strict_vn_ascii(&joined) && self.count(&joined) >= 500
            }
        {
            return (if text::vowel(seg) { -0.45 } else { -0.65 }, 1.0);
        }
        if text::vowel(seg) {
            if self.count(seg) >= 200 {
                return ((unknown_logp * 0.2).max(-0.8), 1.0);
            }
            return ((unknown_logp * 0.45).max(-1.8), 1.0);
        }
        if is_run_end
            && !(!prev_seg.is_empty() && {
                let joined = format!("{prev_seg}{seg}");
                text::strict_vn_ascii(&joined) && self.count(&joined) >= 50
            })
        {
            return ((unknown_logp * 0.75).max(-3.0), 1.0);
        }
        (unknown_logp * 1.5, 1.0)
    }

    fn plausible(&self, s: &str) -> bool {
        if self.lexicon.is_empty() {
            return true;
        }
        let low = text::lower(s);
        let words = text::words(&low);
        for (i, &w) in words.iter().enumerate() {
            if !w.chars().all(text::alpha) {
                continue;
            }
            let last = i + 1 == words.len();
            let len = w.chars().count();
            if len == 1 {
                let prev_w = if i > 0 { words[i - 1] } else { "" };
                let coda_break_2w = last
                    && words.len() == 2
                    && !text::vowel(w)
                    && !prev_w.is_empty()
                    && {
                        let joined = format!("{prev_w}{w}");
                        text::strict_vn_ascii(&joined) && self.count(&joined) >= 50
                    };
                let valid_desig = self.count(w) >= 50
                    && prev_w.chars().count() >= 2
                    && self.count(prev_w) >= 200
                    && !{
                        let joined = format!("{prev_w}{w}");
                        text::strict_vn_ascii(&joined) && self.count(&joined) >= 500
                    };
                if !coda_break_2w && (text::vowel(w) || (last && words.len() >= 2) || valid_desig) {
                    continue;
                }
                return false;
            }
            if self.foreign_lexicon.contains(w) {
                continue;
            }
            if last && len <= 3 && !text::has_vowel(w) {
                continue;
            }
            if text::is_onset_digraph(w) {
                return false;
            }
            let cnt = self.count(w);
            if cnt < 50 {
                return false;
            }
            if !text::has_vowel(w) && (cnt < 100 || !text::is_vn_consonant_only(w)) {
                return false;
            }
            if text::has_vowel(w) && !(text::strict_vn_ascii(w) || self.vn_non_strict.contains(w)) {
                return false;
            }
        }
        true
    }

    fn is_code_switched_plausible(&self, s: &str) -> bool {
        if self.plausible(s) {
            return true;
        }
        if self.lexicon.is_empty() {
            return false;
        }
        let low = text::lower(s);
        let words: Vec<&str> = text::words(&low)
            .into_iter()
            .filter(|w| w.chars().all(text::alpha))
            .collect();
        for (idx, &w) in words.iter().enumerate() {
            if w.chars().count() == 1 {
                let is_last = idx + 1 == words.len();
                let prev_w = if idx > 0 { words[idx - 1] } else { "" };
                let valid_desig = prev_w.chars().count() >= 2
                    && self.count(prev_w) >= 200
                    && !{
                        let joined = format!("{prev_w}{w}");
                        text::strict_vn_ascii(&joined) && self.count(&joined) >= 500
                    };
                if !text::vowel(w) && !(is_last && words.len() >= 2) && !valid_desig {
                    return false;
                }
            }
        }
        self.passes_elastic_gate(s)
    }

    fn passes_elastic_gate(&self, s: &str) -> bool {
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
        let w_cnt = words.len();
        let mut n_vn = 0usize;
        let mut n_desig = 0usize;
        let mut n_acc = 0usize;
        let mut c_vn = 0usize;
        let c_tot: usize = words.iter().map(|w| w.chars().count()).sum();
        for (idx, &w) in words.iter().enumerate() {
            let is_last = idx + 1 == w_cnt;
            let w_len = w.chars().count();
            if self.user_lexicon.contains(w) {
                n_vn += 1;
                n_acc += 1;
                c_vn += w_len;
                continue;
            }
            if w_len == 1 {
                let prev_w = if idx > 0 { words[idx - 1] } else { "" };
                if text::vowel(w) {
                    n_vn += 1;
                    n_acc += 1;
                    c_vn += 1;
                } else if prev_w.chars().count() >= 2
                    && self.count(prev_w) >= 200
                    && !{
                        let joined = format!("{prev_w}{w}");
                        text::strict_vn_ascii(&joined) && self.count(&joined) >= 500
                    }
                {
                    n_desig += 1;
                    n_acc += 1;
                } else if is_last
                    && w_cnt >= 2
                    && !(w_cnt == 2 && !prev_w.is_empty() && {
                        let joined = format!("{prev_w}{w}");
                        text::strict_vn_ascii(&joined) && self.count(&joined) >= 50
                    })
                {
                    n_acc += 1;
                }
                continue;
            }
            let cnt = self.count(w);
            let is_vn_word = !self.foreign_lexicon.contains(w)
                && !text::is_onset_digraph(w)
                && ((cnt >= 50
                    && text::has_vowel(w)
                    && (text::strict_vn_ascii(w) || self.vn_non_strict.contains(w)))
                    || (cnt >= 100
                        && !text::has_vowel(w)
                        && (2..=6).contains(&w_len)
                        && text::is_vn_consonant_only(w)));
            if is_vn_word {
                n_vn += 1;
                n_acc += 1;
                c_vn += w_len;
            } else if self.foreign_lexicon.contains(w)
                || (is_last
                    && w_cnt >= 2
                    && ((w_len <= 3 && !text::has_vowel(w))
                        || (w_len >= 4 && self.foreign_prefixes.contains(w))))
            {
                n_acc += 1;
            } else if w_len >= 4
                && ASCII_LOWER_BYTES
                    .iter()
                    .any(|&b| self.foreign_lexicon.contains(&format!("{w}{}", b as char)))
            {
                n_acc += 1;
            }
        }
        if n_vn < 1 {
            return false;
        }
        if w_cnt == 1 {
            return n_vn == 1;
        }
        if w_cnt == 2 {
            return n_acc == 2;
        }
        if w_cnt == 3 {
            return n_acc == 3 || (n_vn >= 2 && (c_vn as f64) / (c_tot.max(1) as f64) >= 0.50);
        }
        n_vn >= 2
            && (n_acc as f64) / (w_cnt as f64) >= 0.70
            && ((n_vn + n_desig) as f64) / (w_cnt as f64) >= 0.50
    }

    fn raw_segmentations(&mut self, context: &str, raw: &str, top_k: usize) -> Result<Vec<Scored>> {
        if raw.is_empty() {
            return Ok(vec![Scored {
                score: 0.0,
                text: String::new(),
            }]);
        }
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
        if room == 0 {
            prefix.clear();
        } else {
            let prefix_chars: Vec<char> = prefix.chars().collect();
            if prefix_chars.len() > room {
                prefix = prefix_chars[prefix_chars.len() - room..].iter().collect();
            }
        }
        let prefix_len = prefix.chars().count();
        let logits = self.boundary.run(&(prefix + raw), 2)?;
        let n = (logits.len() / 2).saturating_sub(prefix_len);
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
        let beam_width = (2 * top_k).max(16).min(32);
        let max_tok_span = if !self.foreign_lexicon.is_empty() {
            14
        } else {
            24
        };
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
            let run_len = b - a;
            let mut dp: Vec<Vec<Cuts>> = vec![Vec::new(); b + 1];
            dp[a].push(Cuts {
                score: 0.0,
                positions: Vec::new(),
            });
            for j in a + 1..=b {
                let mut options = Vec::new();
                let lo_s = a.max(j.saturating_sub(max_tok_span));
                let next_k = if j < b { keep[j - 1] } else { -1.0 };
                for s in lo_s..j {
                    if dp[s].is_empty() {
                        continue;
                    }
                    let span_len = j - s;
                    let seg = text::lower(&raw_chars[s..j].iter().collect::<String>());
                    if span_len > 24
                        && !(self.foreign_lexicon.contains(&seg) || !text::strict_vn_ascii(&seg))
                    {
                        continue;
                    }
                    let is_end = j == b;
                    let cut_term = if j < b { cut[j - 1] } else { 0.0 };
                    let raw_keep = pre[j - 1] - pre[s];
                    if span_len >= 2 || s == a {
                        let (cost, keep_scale) =
                            self.token_cost(&seg, is_end, run_len, "", next_k);
                        let span_score = keep_scale * raw_keep + cut_term + cost;
                        for prev in &dp[s] {
                            let mut positions = prev.positions.clone();
                            if j < b {
                                positions.push(j - 1);
                            }
                            options.push(Cuts {
                                score: prev.score + span_score,
                                positions,
                            });
                        }
                    } else {
                        for prev in &dp[s] {
                            let prev_start = if prev.positions.len() >= 2 {
                                prev.positions[prev.positions.len() - 2] + 1
                            } else {
                                a
                            };
                            let prev_seg =
                                text::lower(&raw_chars[prev_start..s].iter().collect::<String>());
                            let (cost, keep_scale) =
                                self.token_cost(&seg, is_end, run_len, &prev_seg, next_k);
                            let score = keep_scale * raw_keep + cut_term + cost;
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
                }
                options.sort_by(|x, y| y.score.total_cmp(&x.score));
                options.truncate(beam_width);
                dp[j] = options;
            }
            if !dp[b].is_empty() {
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
                merged.sort_by(|x, y| y.score.total_cmp(&x.score));
                merged.truncate(beam_width);
                beam = merged;
            }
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
        ranked.sort_by(|x, y| y.score.total_cmp(&x.score));
        ranked.truncate(top_k);
        Ok(ranked)
    }

    fn segment_span_quick(&mut self, span: &str) -> Result<String> {
        if span.is_empty() {
            return Ok(String::new());
        }
        let items = self.raw_segmentations("", span, 1)?;
        Ok(items
            .into_iter()
            .next()
            .map_or_else(|| span.to_string(), |x| x.text))
    }

    fn inject_structural_segmentations(
        &mut self,
        raw: &str,
        base_items: &[Scored],
    ) -> Result<Vec<Scored>> {
        let raw_chars: Vec<char> = raw.chars().collect();
        if self.lexicon.is_empty() || raw_chars.len() < 4 || !raw_chars.iter().all(|&c| text::alpha(c)) {
            return Ok(Vec::new());
        }
        let raw_low = text::lower(raw);
        let raw_low_chars: Vec<char> = raw_low.chars().collect();
        if raw_low_chars.len() != raw_chars.len() {
            return Ok(Vec::new());
        }
        let s0 = base_items.first().map_or(0.0, |x| x.score);
        let mut extra = Vec::new();

        // 1. Loanword Re-Gluing
        for item in base_items.iter().take(3) {
            let ws = text::words(&item.text);
            if ws.len() < 2 {
                continue;
            }
            let mut changed = false;
            let mut merged_ws: Vec<String> = Vec::new();
            let mut i = 0;
            while i < ws.len() {
                if i + 1 < ws.len() {
                    let comb_raw = format!("{}{}", ws[i], ws[i + 1]);
                    let comb = text::lower(&comb_raw);
                    let comb_len = comb.chars().count();
                    let match_for = self.foreign_lexicon.contains(&comb)
                        || (i + 1 == ws.len() - 1
                            && comb_len >= 4
                            && self.foreign_prefixes.contains(&comb))
                        || (comb_len >= 4
                            && ASCII_LOWER_BYTES.iter().any(|&b| {
                                self.foreign_lexicon.contains(&format!("{comb}{}", b as char))
                            }));
                    if match_for {
                        merged_ws.push(comb_raw);
                        changed = true;
                        i += 2;
                        continue;
                    }
                }
                merged_ws.push(ws[i].to_string());
                i += 1;
            }
            if changed {
                extra.push(Scored {
                    score: (item.score + 0.8).max(s0 - 1.5),
                    text: merged_ws.join(" "),
                });
            }
        }

        // 2. Corpus-attested post-nominal designator `<stem> <d>` (standalone 2-token & multi-word tail) and repeated-stem symmetry
        let has_attested_designator = |stem_low: &str, d_low: char| -> bool {
            if stem_low.chars().count() < 2
                || !d_low.is_ascii_lowercase()
                || self.count(stem_low) < 150
            {
                return false;
            }
            let Some(colloc) = &self.collocations else {
                return false;
            };
            if colloc.plain_designator_head(stem_low, 0.85).is_some() {
                return true;
            }
            let ds = d_low.to_string();
            colloc
                .plain_candidates(stem_low, &ds)
                .iter()
                .any(|(_, _, pmi_v, _)| *pmi_v >= 2.5)
        };

        let n_chars = raw_chars.len();
        if n_chars >= 3 {
            let stem_2: String = raw_low_chars[..n_chars - 1].iter().collect();
            let d_ch = raw_low_chars[n_chars - 1];
            if has_attested_designator(&stem_2, d_ch) {
                let left_p: String = raw_chars[..n_chars - 1].iter().collect();
                let right_p: String = raw_chars[n_chars - 1..].iter().collect();
                extra.push(Scored {
                    score: s0 - 1.2,
                    text: format!("{left_p} {right_p}"),
                });
            }

            // Multi-word tail re-splitting (`di vao con ga` -> `di vao cong a`, `vao phongb` -> `vao phong b`)
            for item_b in base_items.iter().take(2) {
                let ws_b = text::words(&item_b.text);
                if ws_b.len() >= 2 {
                    let last_w = ws_b[ws_b.len() - 1];
                    let last_chars: Vec<char> = last_w.chars().collect();
                    let last_low = text::lower(last_w);
                    let last_low_chars: Vec<char> = last_low.chars().collect();
                    if last_low_chars.len() >= 3
                        && last_low_chars.len() == last_chars.len()
                        && last_low_chars.iter().all(|&c| text::alpha(c))
                    {
                        let st_tail: String =
                            last_low_chars[..last_low_chars.len() - 1].iter().collect();
                        let d_tail = last_low_chars[last_low_chars.len() - 1];
                        if has_attested_designator(&st_tail, d_tail) {
                            let h_raw: String =
                                last_chars[..last_chars.len() - 1].iter().collect();
                            let d_raw: String =
                                last_chars[last_chars.len() - 1..].iter().collect();
                            let mut parts: Vec<String> = ws_b[..ws_b.len() - 1]
                                .iter()
                                .map(|s| (*s).to_string())
                                .collect();
                            parts.push(h_raw);
                            parts.push(d_raw);
                            extra.push(Scored {
                                score: (item_b.score - 1.1).max(s0 - 1.5),
                                text: parts.join(" "),
                            });
                        }
                    }
                    if last_chars.len() >= 2 {
                        let comb_raw = format!("{}{}", ws_b[ws_b.len() - 2], last_w);
                        let comb_chars: Vec<char> = comb_raw.chars().collect();
                        let comb_low = text::lower(&comb_raw);
                        let comb_low_chars: Vec<char> = comb_low.chars().collect();
                        if (3..=8).contains(&comb_low_chars.len())
                            && comb_low_chars.len() == comb_chars.len()
                            && comb_low_chars.iter().all(|&c| text::alpha(c))
                        {
                            let st_comb: String =
                                comb_low_chars[..comb_low_chars.len() - 1].iter().collect();
                            let d_comb = comb_low_chars[comb_low_chars.len() - 1];
                            if text::strict_vn_ascii(&st_comb)
                                && has_attested_designator(&st_comb, d_comb)
                            {
                                let h_raw: String =
                                    comb_chars[..comb_chars.len() - 1].iter().collect();
                                let d_raw: String =
                                    comb_chars[comb_chars.len() - 1..].iter().collect();
                                let mut parts: Vec<String> = ws_b[..ws_b.len() - 2]
                                    .iter()
                                    .map(|s| (*s).to_string())
                                    .collect();
                                parts.push(h_raw);
                                parts.push(d_raw);
                                extra.push(Scored {
                                    score: (item_b.score - 1.1).max(s0 - 1.5),
                                    text: parts.join(" "),
                                });
                            }
                        }
                    }
                }
            }

            if (6..=48).contains(&n_chars) {
                let mut occ_map: HashMap<String, Vec<usize>> = HashMap::new();
                for pos in 0..(n_chars - 2) {
                    let max_h = 7.min(n_chars - pos - 1);
                    for hlen in 2..=max_h {
                        if !raw_low_chars[pos + hlen].is_ascii_lowercase() {
                            continue;
                        }
                        let st: String = raw_low_chars[pos..pos + hlen].iter().collect();
                        if text::has_vowel(&st)
                            && text::single_vowel_cluster(&st)
                            && self.count(&st) >= 200
                        {
                            occ_map.entry(st).or_default().push(pos);
                        }
                    }
                }
                let mut repeated_stems: Vec<String> = occ_map
                    .iter()
                    .filter(|(_, positions)| positions.len() >= 2)
                    .map(|(st, _)| st.clone())
                    .collect();
                repeated_stems.sort_by(|a, b| {
                    b.chars()
                        .count()
                        .cmp(&a.chars().count())
                        .then_with(|| a.cmp(b))
                });

                let mut found_parallel = false;
                for st in repeated_stems {
                    let hlen = st.chars().count();
                    let occ = occ_map[&st].clone();
                    for idx1 in 0..occ.len() {
                        for idx2 in (idx1 + 1)..occ.len() {
                            let (i1, i2) = (occ[idx1], occ[idx2]);
                            if i1 + hlen + 1 > i2 {
                                continue;
                            }
                            let d1 = raw_low_chars[i1 + hlen];
                            let d2 = raw_low_chars[i2 + hlen];
                            if d1 == d2 {
                                continue;
                            }
                            let st_d1 = format!("{st}{d1}");
                            let st_d2 = format!("{st}{d2}");
                            if text::strict_vn_ascii(&st_d1)
                                && self.count(&st_d1) >= 500
                                && text::strict_vn_ascii(&st_d2)
                                && self.count(&st_d2) >= 500
                                && (d2 as u32) != (d1 as u32) + 1
                            {
                                continue;
                            }
                            let left_raw: String = raw_chars[..i1].iter().collect();
                            let mid_raw: String =
                                raw_chars[i1 + hlen + 1..i2].iter().collect();
                            let right_raw: String = raw_chars[i2 + hlen + 1..].iter().collect();
                            let left_seg = self.segment_span_quick(&left_raw)?;
                            let mid_seg = self.segment_span_quick(&mid_raw)?;
                            let right_seg = self.segment_span_quick(&right_raw)?;

                            let mid_first = text::words(&mid_seg)
                                .first()
                                .map(|s| text::lower(s))
                                .unwrap_or_default();
                            let right_first = text::words(&right_seg)
                                .first()
                                .map(|s| text::lower(s))
                                .unwrap_or_default();
                            if !mid_first.is_empty() {
                                let joined = format!("{d1}{mid_first}");
                                if text::strict_vn_ascii(&joined) && self.count(&joined) >= 500 {
                                    continue;
                                }
                            }
                            if !right_first.is_empty() {
                                let joined = format!("{d2}{right_first}");
                                if text::strict_vn_ascii(&joined) && self.count(&joined) >= 500 {
                                    continue;
                                }
                            }
                            let h1: String = raw_chars[i1..i1 + hlen].iter().collect();
                            let l1: String =
                                raw_chars[i1 + hlen..i1 + hlen + 1].iter().collect();
                            let h2: String = raw_chars[i2..i2 + hlen].iter().collect();
                            let l2: String =
                                raw_chars[i2 + hlen..i2 + hlen + 1].iter().collect();
                            let parts: Vec<&str> = [
                                left_seg.as_str(),
                                h1.as_str(),
                                l1.as_str(),
                                mid_seg.as_str(),
                                h2.as_str(),
                                l2.as_str(),
                                right_seg.as_str(),
                            ]
                            .into_iter()
                            .filter(|p| !p.is_empty())
                            .collect();
                            let par_seg = parts.join(" ");
                            if self.plausible(&par_seg) {
                                let bonus = if (d2 as u32) == (d1 as u32) + 1 {
                                    0.6
                                } else {
                                    0.0
                                };
                                extra.push(Scored {
                                    score: s0 - 1.4 + bonus,
                                    text: par_seg,
                                });
                                found_parallel = true;
                                break;
                            }
                        }
                        if found_parallel {
                            break;
                        }
                    }
                    if found_parallel {
                        break;
                    }
                }
            }
        }

        // 3. Twin-letter Geminate Boundary Elision
        let mut geminate_injected = 0usize;
        for p in 4..n_chars.min(15) {
            let left_for: String = raw_low_chars[..p].iter().collect();
            let c = raw_low_chars[p - 1];
            let next_ch = raw_low_chars[p];
            if self.foreign_lexicon.contains(&left_for)
                && c.is_ascii_lowercase()
                && !"aeiouy".contains(c)
                && "aeiouy".contains(next_ch)
            {
                let tail_span: String = raw_chars[p - 1..].iter().collect();
                let rest_seg = self.segment_span_quick(&tail_span)?;
                let first_vn = text::words(&rest_seg)
                    .first()
                    .map(|s| text::lower(s))
                    .unwrap_or_default();
                if first_vn.chars().count() >= 2
                    && text::strict_vn_ascii(&first_vn)
                    && self.count(&first_vn) >= 1000
                {
                    let head_raw: String = raw_chars[..p].iter().collect();
                    extra.push(Scored {
                        score: s0 - 0.3,
                        text: format!("{head_raw} {rest_seg}"),
                    });
                    geminate_injected += 1;
                    break;
                }
            }
        }
        let strict_clean = |seg_txt: &str| -> bool {
            let low = text::lower(seg_txt);
            let ws: Vec<&str> = text::words(&low)
                .into_iter()
                .filter(|w| w.chars().all(text::alpha))
                .collect();
            !ws.is_empty()
                && ws.iter().all(|&w| {
                    let wlen = w.chars().count();
                    (ws.len() == 1 && wlen == 1 && text::vowel(w))
                        || self.foreign_lexicon.contains(w)
                        || (!text::is_onset_digraph(w)
                            && !text::has_vowel(w)
                            && (2..=6).contains(&wlen)
                            && text::is_vn_consonant_only(w)
                            && self.count(w) >= 100)
                        || ((wlen >= 2 || ws.len() == 1)
                            && text::has_vowel(w)
                            && (text::strict_vn_ascii(w) || self.vn_non_strict.contains(w))
                            && self.count(w) >= 150)
                })
        };
        let has_clean_exact = base_items
            .first()
            .is_some_and(|item| strict_clean(&item.text));
        if !has_clean_exact && geminate_injected == 0 && (4..=24).contains(&n_chars) {
            for p in 2..(n_chars - 1) {
                let c = raw_low_chars[p];
                if !c.is_ascii_lowercase() || "aeiouy".contains(c) {
                    continue;
                }
                let mut left_w: String = raw_low_chars[..p].iter().collect();
                left_w.push(c);
                if text::strict_vn_ascii(&left_w) && self.count(&left_w) >= 500 {
                    let tail_span: String = raw_chars[p..].iter().collect();
                    let rest_seg = self.segment_span_quick(&tail_span)?;
                    if self.plausible(&rest_seg) {
                        let mut head_raw: String = raw_chars[..p].iter().collect();
                        head_raw.push(raw_chars[p]);
                        extra.push(Scored {
                            score: s0 - 1.2,
                            text: format!("{head_raw} {rest_seg}"),
                        });
                        break;
                    }
                }
            }
        }
        Ok(extra)
    }

    fn propose_segmentations(&mut self, context: &str, raw: &str) -> Result<Vec<Scored>> {
        let items = self.raw_segmentations(context, raw, 16)?;
        if items.is_empty() {
            return Ok(vec![Scored {
                score: 0.0,
                text: raw.to_string(),
            }]);
        }
        let s0 = items[0].score;
        let raw_len = raw.chars().count();
        let prune_gap = (4.2 + 0.08 * (raw_len.saturating_sub(10) as f64)).min(7.0);
        let base_cap = if raw_len >= 28 { 2 } else { 4 };
        let total_seg_cap = if raw_len >= 28 { 4 } else { 6 };
        let mut kept = vec![items[0].clone()];
        let mut seen = HashSet::new();
        seen.insert(items[0].text.clone());
        for item in items.iter().skip(1) {
            if (s0 - item.score) > prune_gap {
                continue;
            }
            if self.is_code_switched_plausible(&item.text) {
                seen.insert(item.text.clone());
                kept.push(item.clone());
                if kept.len() >= base_cap {
                    break;
                }
            }
        }
        for inj in self.inject_structural_segmentations(raw, &items)? {
            if seen.insert(inj.text.clone()) {
                kept.push(inj);
                if kept.len() >= total_seg_cap {
                    break;
                }
            }
        }
        Ok(kept)
    }

    fn tag_rich_batch(&mut self, texts: &[String]) -> Result<Vec<TagRichRow>> {
        let out_dim = self.tag_out_dim;
        let (raw_rows, _) = self.tagger.run_batch(texts, out_dim, self.batch_infer)?;
        let r_dim = self.sf_rank;
        let has_up = self.upper_head;
        let mut out = Vec::with_capacity(texts.len());
        for (idx, raw) in raw_rows.into_iter().enumerate() {
            let l = raw.len() / out_dim;
            let mut lp = vec![f32::NEG_INFINITY; l * 30];
            let mut g_u = (r_dim > 0).then(|| vec![0.0_f32; l * r_dim]);
            let mut g_v = (r_dim > 0).then(|| vec![0.0_f32; l * r_dim]);
            let mut p_up = has_up.then(|| vec![0.0_f32; l]);
            for (i, c) in texts[idx].chars().take(l).enumerate() {
                let row = &raw[i * out_dim..(i + 1) * out_dim];
                let valid = text::valid(c);
                let maximum = valid
                    .iter()
                    .map(|&lab| row[lab])
                    .fold(f32::NEG_INFINITY, f32::max);
                let sum: f32 = valid.iter().map(|&lab| (row[lab] - maximum).exp()).sum();
                let denom = sum.ln();
                let lp_dst = &mut lp[i * 30..(i + 1) * 30];
                for lab in valid {
                    lp_dst[lab] = (row[lab] - maximum) - denom;
                }
                if let (Some(gu_dst), Some(gv_dst)) = (&mut g_u, &mut g_v) {
                    gu_dst[i * r_dim..(i + 1) * r_dim]
                        .copy_from_slice(&row[30..30 + r_dim]);
                    gv_dst[i * r_dim..(i + 1) * r_dim]
                        .copy_from_slice(&row[30 + r_dim..30 + 2 * r_dim]);
                }
                if let Some(pu_dst) = &mut p_up {
                    let z = row[30 + 2 * r_dim].clamp(-30.0, 30.0);
                    pu_dst[i] = 1.0 / (1.0 + (-z).exp());
                }
            }
            out.push(TagRichRow { lp, g_u, g_v, p_up });
        }
        Ok(out)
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

    fn stratify_onset_d(scored: &[Scored], max_cands: usize) -> Vec<Scored> {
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
            return scored[..scored.len().min(max_cands)].to_vec();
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
            return scored[..top_len].to_vec();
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
        forced_forms: &HashSet<String>,
    ) -> Vec<Scored> {
        let chars: Vec<char> = word.chars().collect();
        let low = text::lower(word);
        if let Some(forms) = self.syllables.get(&low) {
            let tag_pos: Vec<usize> = chars
                .iter()
                .enumerate()
                .filter_map(|(i, &c)| text::taggable(c).then_some(i))
                .collect();
            let mut scored = if forms.len() > 1 && tag_pos.len() >= 2 {
                if let Some(tr) = &self.transitions {
                    Self::crf_candidates(&chars, forms, lp, &tag_pos, tr)
                } else {
                    Self::raked_candidates(&chars, forms, lp, &tag_pos)
                }
            } else {
                let prior_w = if chars.len() >= 2 && !text::has_vowel(&low) {
                    0.35
                } else {
                    0.03
                };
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
                        score: score + prior_w * form.prior,
                        text: txt,
                    });
                }
                v
            };
            scored.sort_by(|a, b| b.score.total_cmp(&a.score));
            let mut base_out = if max_cands >= 4
                && chars
                    .first()
                    .is_some_and(|&c| c == 'd' || c == 'D')
            {
                Self::stratify_onset_d(&scored, max_cands)
            } else {
                scored[..scored.len().min(max_cands)].to_vec()
            };
            if !forced_forms.is_empty() && scored.len() > base_out.len() {
                let best_sc = scored[0].score;
                let mut have: HashSet<String> =
                    base_out.iter().map(|s| text::lower(&s.text)).collect();
                let mut added = 0usize;
                for item in &scored {
                    let w_low = text::lower(&item.text);
                    if forced_forms.contains(&w_low)
                        && !have.contains(&w_low)
                        && (best_sc - item.score) <= 14.0
                    {
                        have.insert(w_low);
                        base_out.push(item.clone());
                        added += 1;
                        if added >= 2 {
                            break;
                        }
                    }
                }
            }
            return base_out;
        }

        if low.len() >= 4
            && low.bytes().all(|b| b.is_ascii_alphabetic())
            && !text::strict_vn_ascii(&low)
        {
            return vec![Scored {
                score: -0.15,
                text: word.to_string(),
            }];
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
            best(&mut next, (2 * max_cands).max(8), true);
            beam = next;
        }
        let valid_ortho: Vec<Scored> = beam
            .iter()
            .filter(|x| !text::stacked(&x.text) && text::valid_syllable(&x.text))
            .cloned()
            .collect();
        let mut pool = if !valid_ortho.is_empty() {
            valid_ortho
        } else {
            let clean: Vec<Scored> = beam
                .iter()
                .filter(|x| !text::stacked(&x.text))
                .cloned()
                .collect();
            if !clean.is_empty() {
                clean
            } else {
                beam
            }
        };
        pool.truncate(max_cands);
        pool
    }

    fn is_ascii_locked_token(&self, piece_low: &str) -> bool {
        if self.user_lexicon.contains(piece_low) || piece_low.chars().count() <= 1 {
            return false;
        }
        if self.syllables.contains_key(piece_low) {
            return false;
        }
        if text::strict_vn_ascii(piece_low) {
            return false;
        }
        true
    }

    fn decode(
        &self,
        seg: &str,
        rich: &TagRichRow,
        start: usize,
        budget: usize,
        per_word: usize,
        prev_ctx_word: &str,
    ) -> Vec<Decoded> {
        let chars: Vec<char> = seg.chars().collect();
        let n = (rich.lp.len() / 30).saturating_sub(start).min(chars.len());
        let beam_width = (2 * budget).max(20);

        let mut pieces: Vec<(String, bool, usize, usize)> = Vec::new();
        let mut pos = 0;
        while pos < n {
            let is_ascii_alpha = chars[pos].is_ascii_alphabetic();
            let mut end = pos + 1;
            while end < n && chars[end].is_ascii_alphabetic() == is_ascii_alpha {
                end += 1;
            }
            let piece: String = chars[pos..end].iter().collect();
            let is_alpha = text::alpha(chars[pos]);
            pieces.push((piece, is_alpha, pos, end));
            pos = end;
        }
        let alpha_indices: Vec<usize> = pieces
            .iter()
            .enumerate()
            .filter_map(|(i, p)| p.1.then_some(i))
            .collect();
        let mut alpha_pos_map = HashMap::with_capacity(alpha_indices.len());
        for (a_idx, &p_idx) in alpha_indices.iter().enumerate() {
            alpha_pos_map.insert(p_idx, a_idx);
        }
        let alpha_lows: Vec<String> = alpha_indices
            .iter()
            .map(|&i| text::lower(&pieces[i].0))
            .collect();
        let mut parallel_label_p_indices = HashSet::new();
        let mut parallel_head_p_indices = HashSet::new();
        let mut parallel_first_heads = HashSet::new();
        let mut parallel_second_heads = HashSet::new();
        if alpha_lows.len() >= 4 {
            for ai in 0..(alpha_lows.len() - 3) {
                let wi = &alpha_lows[ai];
                let ci = &alpha_lows[ai + 1];
                if wi.chars().count() < 2
                    || ci.len() != 1
                    || !ci.as_bytes()[0].is_ascii_lowercase()
                {
                    continue;
                }
                for aj in (ai + 2)..(alpha_lows.len() - 1) {
                    if &alpha_lows[aj] == wi {
                        let cj = &alpha_lows[aj + 1];
                        if cj.len() == 1
                            && cj.as_bytes()[0].is_ascii_lowercase()
                            && cj != ci
                        {
                            parallel_head_p_indices.insert(alpha_indices[ai]);
                            parallel_head_p_indices.insert(alpha_indices[aj]);
                            parallel_first_heads.insert(alpha_indices[ai]);
                            parallel_second_heads.insert(alpha_indices[aj]);
                            parallel_label_p_indices.insert(alpha_indices[ai + 1]);
                            parallel_label_p_indices.insert(alpha_indices[aj + 1]);
                        }
                    }
                }
            }
        }

        let r_dim = self.sf_rank;
        let use_sf = r_dim > 0
            && self.sf_u.is_some()
            && self.sf_v.is_some()
            && rich.g_u.is_some()
            && rich.g_v.is_some()
            && self.sf_scale.abs() > 1e-6;
        let inv_r4 = if r_dim > 0 {
            1.0 / (r_dim as f64).powf(0.25)
        } else {
            1.0
        };
        let prev_ctx_plain = text::strip(&text::lower(prev_ctx_word));

        #[derive(Clone)]
        struct RichWordOpt {
            score: f64,
            text: String,
            u_vec: Option<Vec<f32>>,
            v_vec: Option<Vec<f32>>,
        }

        // Pass 1: Build per-piece candidate lists & SF-CRF vectors
        let mut piece_meta: Vec<(bool, bool, String, Vec<RichWordOpt>)> =
            Vec::with_capacity(pieces.len());
        for (p_idx, (piece, is_alpha, p_start, p_end)) in pieces.iter().enumerate() {
            if !*is_alpha {
                piece_meta.push((false, false, piece.clone(), Vec::new()));
                continue;
            }
            let p_low = text::lower(piece);
            let p_low_len = p_low.chars().count();
            let plen = *p_end - *p_start;
            let ascii_locked = self.is_ascii_locked_token(&p_low);
            let a_idx = alpha_pos_map[&p_idx];
            let prev_plain: &str = if a_idx > 0
                && pieces[alpha_indices[a_idx - 1] + 1..p_idx]
                    .iter()
                    .all(|x| x.0.trim_matches(text::space).is_empty())
            {
                &alpha_lows[a_idx - 1]
            } else {
                &prev_ctx_plain
            };
            let next_plain: &str = if a_idx + 1 < alpha_indices.len()
                && pieces[p_idx + 1..alpha_indices[a_idx + 1]]
                    .iter()
                    .all(|x| x.0.trim_matches(text::space).is_empty())
            {
                &alpha_lows[a_idx + 1]
            } else {
                ""
            };

            let word_opts = if ascii_locked {
                vec![Scored {
                    score: -0.15,
                    text: piece.clone(),
                }]
            } else {
                let mut forced = HashSet::new();
                if p_low_len == 1 {
                    forced.insert(p_low.clone());
                }
                if let Some(colloc) = &self.collocations {
                    if !next_plain.is_empty() {
                        for (u_f, v_f, pmi_v, cnll_v) in
                            colloc.plain_candidates(&p_low, next_plain)
                        {
                            let ks = colloc.lookup_key_stats(u_f, v_f);
                            if (*pmi_v >= 2.2 && *cnll_v <= 3.8)
                                || ks.is_some_and(|(kp, kc)| kp >= 0.02 && kc >= 25.0)
                            {
                                forced.insert(u_f.clone());
                            }
                        }
                        if next_plain.len() == 1 && next_plain.as_bytes()[0].is_ascii_lowercase() {
                            if let Some((dh_w, _)) = colloc.plain_designator_head(&p_low, 0.85) {
                                forced.insert(dh_w.to_string());
                            }
                        }
                    }
                    if !prev_plain.is_empty() {
                        for (u_f, v_f, pmi_v, _cnll_v) in
                            colloc.plain_candidates(prev_plain, &p_low)
                        {
                            let ks = colloc.lookup_key_stats(u_f, v_f);
                            if *pmi_v >= 2.2
                                || ks.is_some_and(|(kp, kc)| kp >= 0.02 && kc >= 25.0)
                            {
                                forced.insert(v_f.clone());
                            }
                        }
                    }
                }
                let mut opts = self.word_candidates(
                    piece,
                    &rich.lp[(start + *p_start) * 30..(start + *p_end) * 30],
                    per_word,
                    &forced,
                );
                if parallel_label_p_indices.contains(&p_idx) && !opts.is_empty() {
                    let best_wsc = opts[0].score;
                    let lbl_sc = best_wsc - 0.10;
                    let mut saw_plain = false;
                    for item in &mut opts {
                        if text::lower(&item.text) == p_low {
                            item.score = item.score.max(lbl_sc);
                            saw_plain = true;
                        }
                    }
                    if !saw_plain {
                        opts.push(Scored {
                            score: lbl_sc,
                            text: piece.clone(),
                        });
                    }
                    opts.sort_by(|a, b| b.score.total_cmp(&a.score));
                    let plain_only: Vec<Scored> = opts
                        .iter()
                        .filter(|r| text::lower(&r.text) == p_low)
                        .take(1)
                        .cloned()
                        .collect();
                    opts = if !plain_only.is_empty() {
                        plain_only
                    } else {
                        opts.into_iter().take(1).collect()
                    };
                } else if p_low.len() == 1
                    && p_low.as_bytes()[0].is_ascii_lowercase()
                    && prev_plain.chars().count() >= 2
                {
                    let p_up_val = rich
                        .p_up
                        .as_ref()
                        .and_then(|pu| pu.get(start + *p_start).copied())
                        .unwrap_or(0.0) as f64;
                    let has_desig_prev = self
                        .collocations
                        .as_ref()
                        .is_some_and(|c| c.plain_designator_head(prev_plain, 0.85).is_some());
                    if p_up_val >= 0.22 || has_desig_prev {
                        let best_wsc = opts.first().map_or(0.0, |x| x.score);
                        let desig_floor = best_wsc - 0.30 + 1.4 * p_up_val;
                        let mut saw_plain = false;
                        for item in &mut opts {
                            if text::lower(&item.text) == p_low {
                                item.score = item.score.max(desig_floor);
                                saw_plain = true;
                            }
                        }
                        if !saw_plain {
                            opts.push(Scored {
                                score: desig_floor,
                                text: piece.clone(),
                            });
                        }
                        opts.sort_by(|a, b| b.score.total_cmp(&a.score));
                        opts.truncate(per_word.max(4));
                    }
                }
                opts
            };
            let finite_opts: Vec<Scored> = word_opts
                .iter()
                .filter(|wo| wo.score.is_finite())
                .cloned()
                .collect();
            let word_opts = if !finite_opts.is_empty() {
                finite_opts
            } else if let Some(first) = word_opts.first() {
                vec![Scored {
                    score: -1.0e6,
                    text: first.text.clone(),
                }]
            } else {
                vec![Scored {
                    score: -1.0e6,
                    text: piece.clone(),
                }]
            };

            let p_chars = &chars[*p_start..*p_end];
            let t_offs: Vec<usize> = if use_sf && !ascii_locked {
                p_chars
                    .iter()
                    .enumerate()
                    .filter_map(|(off, &c)| text::taggable(c).then_some(off))
                    .collect()
            } else {
                Vec::new()
            };
            let rich_opts = if !t_offs.is_empty() {
                let sf_u = self.sf_u.as_ref().unwrap();
                let sf_v = self.sf_v.as_ref().unwrap();
                let gu_all = rich.g_u.as_ref().unwrap();
                let gv_all = rich.g_v.as_ref().unwrap();
                let scale_w = (inv_r4 / (t_offs.len() as f64)) as f32;
                let mut gu_tanh = vec![0.0_f32; t_offs.len() * r_dim];
                let mut gv_tanh = vec![0.0_f32; t_offs.len() * r_dim];
                for (ti, &off) in t_offs.iter().enumerate() {
                    let g_idx = (start + *p_start + off) * r_dim;
                    for d in 0..r_dim {
                        gu_tanh[ti * r_dim + d] = gu_all[g_idx + d].tanh();
                        gv_tanh[ti * r_dim + d] = gv_all[g_idx + d].tanh();
                    }
                }
                word_opts
                    .into_iter()
                    .map(|wo| {
                        let w_chars: Vec<char> = wo.text.chars().collect();
                        if w_chars.len() == plen {
                            let mut u_vec = vec![0.0_f32; r_dim];
                            let mut v_vec = vec![0.0_f32; r_dim];
                            for (ti, &off) in t_offs.iter().enumerate() {
                                let lab = text::label(w_chars[off]);
                                let su = &sf_u[lab];
                                let sv = &sf_v[lab];
                                let g_base = ti * r_dim;
                                for d in 0..r_dim {
                                    u_vec[d] += gu_tanh[g_base + d] * su[d];
                                    v_vec[d] += gv_tanh[g_base + d] * sv[d];
                                }
                            }
                            for d in 0..r_dim {
                                u_vec[d] *= scale_w;
                                v_vec[d] *= scale_w;
                            }
                            RichWordOpt {
                                score: wo.score,
                                text: wo.text,
                                u_vec: Some(u_vec),
                                v_vec: Some(v_vec),
                            }
                        } else {
                            RichWordOpt {
                                score: wo.score,
                                text: wo.text,
                                u_vec: None,
                                v_vec: None,
                            }
                        }
                    })
                    .collect()
            } else {
                word_opts
                    .into_iter()
                    .map(|wo| RichWordOpt {
                        score: wo.score,
                        text: wo.text,
                        u_vec: None,
                        v_vec: None,
                    })
                    .collect()
            };
            piece_meta.push((true, ascii_locked, p_low, rich_opts));
        }

        // Pass 2: Exact SF-CRF Forward-Backward across connected alphabetic words
        let lse_1d = |arr: &[f64]| -> f64 {
            let m = arr.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            if !m.is_finite() {
                return m;
            }
            let s: f64 = arr.iter().map(|&v| (v - m).exp()).sum();
            m + s.max(1e-12).ln()
        };
        let mut delta_log_z_sf = 0.0_f64;
        let alpha_p_indices: Vec<usize> = piece_meta
            .iter()
            .enumerate()
            .filter_map(|(pi, pm)| (pm.0 && !pm.3.is_empty()).then_some(pi))
            .collect();
        let mut sf_marginals: HashMap<usize, Vec<f64>> = HashMap::new();
        if use_sf && alpha_p_indices.len() >= 2 {
            let w_n = alpha_p_indices.len();
            let mut trans_mats: Vec<Option<(usize, usize, Vec<f64>)>> = vec![None; w_n];
            for wi in 1..w_n {
                let p_prev = alpha_p_indices[wi - 1];
                let p_cur = alpha_p_indices[wi];
                let between_clean = pieces[p_prev + 1..p_cur]
                    .iter()
                    .all(|x| x.0.trim_matches(text::space).is_empty());
                let prev_opts = &piece_meta[p_prev].3;
                let cur_opts = &piece_meta[p_cur].3;
                if between_clean
                    && prev_opts[0].u_vec.is_some()
                    && cur_opts[0].v_vec.is_some()
                {
                    let rows = prev_opts.len();
                    let cols = cur_opts.len();
                    let mut mat = vec![0.0_f64; rows * cols];
                    for (ri, po) in prev_opts.iter().enumerate() {
                        if let Some(u) = &po.u_vec {
                            for (ci, co) in cur_opts.iter().enumerate() {
                                if let Some(v) = &co.v_vec {
                                    let dot: f32 =
                                        u.iter().zip(v).map(|(&a, &b)| a * b).sum();
                                    mat[ri * cols + ci] = self.sf_scale * (dot as f64);
                                }
                            }
                        }
                    }
                    trans_mats[wi] = Some((rows, cols, mat));
                }
            }
            let unaries: Vec<Vec<f64>> = alpha_p_indices
                .iter()
                .map(|&pi| piece_meta[pi].3.iter().map(|o| o.score).collect())
                .collect();
            let log_z_unary: f64 = unaries.iter().map(|u| lse_1d(u)).sum();
            let mut fwd: Vec<Vec<f64>> = unaries.iter().map(|u| vec![0.0; u.len()]).collect();
            fwd[0].clone_from(&unaries[0]);
            for wi in 1..w_n {
                if let Some((rows, cols, mat)) = &trans_mats[wi] {
                    for ci in 0..*cols {
                        let mut m = f64::NEG_INFINITY;
                        for ri in 0..*rows {
                            m = m.max(fwd[wi - 1][ri] + mat[ri * *cols + ci]);
                        }
                        if !m.is_finite() {
                            fwd[wi][ci] = unaries[wi][ci] + m;
                        } else {
                            let mut s = 0.0_f64;
                            for ri in 0..*rows {
                                s += (fwd[wi - 1][ri] + mat[ri * *cols + ci] - m).exp();
                            }
                            fwd[wi][ci] = unaries[wi][ci] + m + s.max(1e-12).ln();
                        }
                    }
                } else {
                    let z_prev = lse_1d(&fwd[wi - 1]);
                    for (ci, &u_val) in unaries[wi].iter().enumerate() {
                        fwd[wi][ci] = u_val + z_prev;
                    }
                }
            }
            let log_z_sf = lse_1d(&fwd[w_n - 1]);
            delta_log_z_sf = if log_z_sf.is_finite() && log_z_unary.is_finite() {
                log_z_sf - log_z_unary
            } else {
                0.0
            };

            let mut bwd: Vec<Vec<f64>> = unaries.iter().map(|u| vec![0.0; u.len()]).collect();
            for wi in (0..w_n - 1).rev() {
                let nxt_term: Vec<f64> = unaries[wi + 1]
                    .iter()
                    .zip(&bwd[wi + 1])
                    .map(|(&u, &b)| u + b)
                    .collect();
                if let Some((rows, cols, mat)) = &trans_mats[wi + 1] {
                    for ri in 0..*rows {
                        let mut m = f64::NEG_INFINITY;
                        for ci in 0..*cols {
                            m = m.max(mat[ri * *cols + ci] + nxt_term[ci]);
                        }
                        if !m.is_finite() {
                            bwd[wi][ri] = m;
                        } else {
                            let mut s = 0.0_f64;
                            for ci in 0..*cols {
                                s += (mat[ri * *cols + ci] + nxt_term[ci] - m).exp();
                            }
                            bwd[wi][ri] = m + s.max(1e-12).ln();
                        }
                    }
                } else {
                    let z_nxt = lse_1d(&nxt_term);
                    bwd[wi].fill(z_nxt);
                }
            }
            if log_z_sf.is_finite() {
                for (wi, &pi) in alpha_p_indices.iter().enumerate() {
                    let margs: Vec<f64> = fwd[wi]
                        .iter()
                        .zip(&bwd[wi])
                        .enumerate()
                        .map(|(ci, (&f, &b))| {
                            let raw_m = f + b - log_z_sf;
                            if raw_m.is_finite() {
                                raw_m
                            } else {
                                unaries[wi][ci]
                            }
                        })
                        .collect();
                    sf_marginals.insert(pi, margs);
                }
            }
        }

        // Pass 3: Left-to-right beam search with SF-CRF transitions and 2-syllable tail-equivalence capping
        #[derive(Clone)]
        struct BeamHyp {
            pr: f64,
            sc: f64,
            tmin: f64,
            plw: String,
            lw: String,
            u_last: Option<Vec<f32>>,
            ph: String,
            hw: bool,
            txt: String,
        }

        let mut beam = vec![BeamHyp {
            pr: 0.0,
            sc: 0.0,
            tmin: 0.0,
            plw: String::new(),
            lw: String::new(),
            u_last: None,
            ph: String::new(),
            hw: false,
            txt: String::new(),
        }];
        let max_per_uni = (beam_width * 2 / 3).max(10);
        let mut alpha_seen = 0usize;

        for (p_idx, (is_alpha, ascii_locked, p_low, rich_opts)) in piece_meta.iter().enumerate() {
            if !*is_alpha {
                let sep_clean = p_low.trim_matches(text::space).is_empty();
                for item in &mut beam {
                    if !sep_clean {
                        item.plw.clear();
                        item.lw.clear();
                        item.u_last = None;
                    }
                    item.txt.push_str(p_low);
                }
                continue;
            }
            let cur_a_idx = alpha_seen;
            alpha_seen += 1;
            let p_low_len = p_low.chars().count();
            let margs = sf_marginals.get(&p_idx);
            let mut next_beam = Vec::with_capacity(beam.len() * rich_opts.len());
            for prev in &beam {
                for (m_idx, word) in rich_opts.iter().enumerate() {
                    let w_low = text::lower(&word.text);
                    let psi = if use_sf {
                        if let (Some(u), Some(v)) = (&prev.u_last, &word.v_vec) {
                            let dot: f32 = u.iter().zip(v).map(|(&a, &b)| a * b).sum();
                            self.sf_scale * (dot as f64)
                        } else {
                            0.0
                        }
                    } else {
                        0.0
                    };
                    let mut c_bonus = 0.0;
                    if !prev.lw.is_empty()
                        && !*ascii_locked
                        && !parallel_head_p_indices.contains(&p_idx)
                    {
                        if let Some(colloc) = &self.collocations {
                            if let Some((pmi, _)) = colloc.lookup(&prev.lw, &w_low) {
                                c_bonus += 0.30 * pmi.min(6.0);
                            } else if w_low.len() == 1
                                && w_low.as_bytes()[0].is_ascii_lowercase()
                                && colloc.has_designator_head(&prev.lw, 0.85)
                            {
                                c_bonus += 1.4;
                            }
                        }
                    }
                    if parallel_second_heads.contains(&p_idx)
                        && !prev.ph.is_empty()
                        && w_low == prev.ph
                    {
                        c_bonus += 2.5;
                    }
                    let marg_lookahead = if let Some(mg) = margs {
                        let mv = mg[m_idx];
                        if mv.is_finite() && word.score.is_finite() {
                            0.30 * (mv - word.score)
                        } else {
                            0.0
                        }
                    } else {
                        0.0
                    };
                    let new_ph = if parallel_first_heads.contains(&p_idx) && prev.ph.is_empty() {
                        w_low.clone()
                    } else {
                        prev.ph.clone()
                    };
                    let step_sc = word.score + psi;
                    let new_sc = prev.sc + step_sc;
                    let (new_tmin, new_hw) = if *ascii_locked || p_low_len == 1 {
                        (prev.tmin, prev.hw)
                    } else if !prev.hw {
                        (step_sc, true)
                    } else {
                        (prev.tmin.min(step_sc), true)
                    };
                    next_beam.push(BeamHyp {
                        pr: prev.pr + step_sc + c_bonus + marg_lookahead,
                        sc: new_sc,
                        tmin: new_tmin,
                        plw: prev.lw.clone(),
                        lw: w_low,
                        u_last: word.u_vec.clone(),
                        ph: new_ph,
                        hw: new_hw,
                        txt: prev.txt.clone() + &word.text,
                    });
                }
            }
            next_beam.sort_by(|a, b| b.pr.total_cmp(&a.pr));
            if alpha_indices.len() >= 5
                && cur_a_idx >= 3
                && next_beam.len() > beam_width
                && rich_opts.len() >= 2
                && !parallel_head_p_indices.contains(&p_idx)
            {
                let mut bi_cnt: HashMap<(char, String, String), usize> = HashMap::new();
                let mut uni_cnt: HashMap<(char, String), usize> = HashMap::new();
                let mut kept_b = Vec::with_capacity(beam_width);
                let mut deferred_b = Vec::new();
                for item in next_beam {
                    let ch0 = text::lower(&item.txt)
                        .chars()
                        .next()
                        .unwrap_or('\0');
                    let d_branch = if matches!(ch0, 'd' | 'đ') { ch0 } else { '\0' };
                    let bk = (d_branch, item.plw.clone(), item.lw.clone());
                    let uk = (d_branch, item.lw.clone());
                    if !item.plw.is_empty() && bi_cnt.get(&bk).copied().unwrap_or(0) >= 3 {
                        deferred_b.push(item);
                        continue;
                    }
                    if uni_cnt.get(&uk).copied().unwrap_or(0) >= max_per_uni {
                        deferred_b.push(item);
                        continue;
                    }
                    *bi_cnt.entry(bk).or_default() += 1;
                    *uni_cnt.entry(uk).or_default() += 1;
                    kept_b.push(item);
                    if kept_b.len() >= beam_width {
                        break;
                    }
                }
                if kept_b.len() < beam_width && !deferred_b.is_empty() {
                    let need = beam_width - kept_b.len();
                    kept_b.extend(deferred_b.into_iter().take(need));
                }
                beam = kept_b;
            } else {
                next_beam.truncate(beam_width);
                beam = next_beam;
            }
        }

        let overflow: String = chars[n..].iter().collect();
        beam.into_iter()
            .take(budget)
            .map(|b| Decoded {
                tag_sum: b.sc - delta_log_z_sf,
                tag_min: b.tmin,
                text: b.txt + &overflow,
            })
            .collect()
    }

    fn lm_budgets(n_words: usize, k: usize, elastic: bool) -> (usize, usize, usize, usize) {
        if n_words <= 1 {
            if elastic {
                let b = k.max(24).min(32);
                return (b, 8, b, b);
            }
            return ((2 * k).max(12), k.max(4), 12, (3 * k).max(16));
        }
        if n_words == 2 {
            return (20, 6, 10, 28);
        }
        if n_words <= 4 {
            return (18, 5, 9, 24);
        }
        if n_words <= 7 {
            return (16, 4, 8, 22);
        }
        (16, 4, 7, 22)
    }

    fn lm_id(&self, tok: &str) -> i64 {
        self.lm_vocab.get(tok).copied().unwrap_or(1)
    }

    fn lm_scores_v6(
        &mut self,
        context: &str,
        candidates: &[String],
    ) -> Result<Vec<(f64, f64, f64, bool, usize)>> {
        let keep_az = self.lm_preserve_upper_az;
        let all_ctx = text::tokenize_opts(context, keep_az);
        let ctx_count = all_ctx.len();
        let ctx_empty = ctx_count == 0;
        let ctx_truncated = ctx_count > 12;
        let ctx = if ctx_truncated {
            all_ctx[ctx_count - 12..].to_vec()
        } else {
            all_ctx.clone()
        };
        let mid_id = self.lm_mid_id;
        let base_start_id = if ctx_truncated { mid_id } else { 2 };
        let mut ctx_ids = Vec::with_capacity(1 + ctx.len());
        ctx_ids.push(base_start_id);
        ctx_ids.extend(ctx.iter().map(|t| self.lm_id(t)));

        struct V6Item {
            orig_idx: usize,
            full: Vec<i64>,
            cand_ids: Vec<i64>,
            cand_raw_toks: Vec<String>,
            unks: usize,
            stub_pen: f64,
        }

        let mut by_start: BTreeMap<usize, Vec<V6Item>> = BTreeMap::new();
        let mut out = vec![(0.0, 0.0, 0.0, false, 0usize); candidates.len()];

        for (idx, cand) in candidates.iter().enumerate() {
            let raw_toks = if ctx_count > 0 {
                text::tokenize_opts(&format!("{context} {cand}"), keep_az)
            } else {
                text::tokenize_opts(cand, keep_az)
            };
            let mut cand_raw_toks = if ctx_count > 0 && raw_toks.len() >= ctx_count {
                raw_toks[ctx_count..].to_vec()
            } else if ctx_count > 0 {
                Vec::new()
            } else {
                raw_toks
            };
            let mut toks = cand_raw_toks.clone();
            if keep_az && !toks.is_empty() {
                let mut par_let_idx: HashSet<usize> = HashSet::new();
                if toks.len() >= 4 {
                    for pi in 0..(toks.len() - 3) {
                        if toks[pi].chars().count() >= 2
                            && toks[pi].chars().all(text::alpha)
                            && toks[pi + 1].len() == 1
                            && toks[pi + 1].as_bytes()[0].is_ascii_alphabetic()
                        {
                            for pj in (pi + 2)..(toks.len() - 1) {
                                if text::lower(&toks[pj]) == text::lower(&toks[pi])
                                    && toks[pj + 1].len() == 1
                                    && toks[pj + 1].as_bytes()[0].is_ascii_alphabetic()
                                    && !toks[pj + 1].eq_ignore_ascii_case(&toks[pi + 1])
                                {
                                    par_let_idx.insert(pi + 1);
                                    par_let_idx.insert(pj + 1);
                                }
                            }
                        }
                    }
                }
                for ti in 0..toks.len() {
                    if toks[ti].len() == 1 && toks[ti].as_bytes()[0].is_ascii_lowercase() {
                        let prev_tk = if ti > 0 {
                            toks[ti - 1].clone()
                        } else if let Some(c_last) = all_ctx.last() {
                            c_last.clone()
                        } else {
                            String::new()
                        };
                        if prev_tk.chars().count() >= 2 && prev_tk.chars().all(text::alpha) {
                            let up_tk = toks[ti].to_ascii_uppercase();
                            if self.lm_vocab.contains_key(&up_tk) {
                                let promote = par_let_idx.contains(&ti)
                                    || self
                                        .collocations
                                        .as_ref()
                                        .is_some_and(|c| c.prefers_upper_designator(&prev_tk, &toks[ti]));
                                if promote {
                                    toks[ti] = up_tk;
                                }
                            }
                        }
                    }
                }
            }
            let mut stub_pen = 0.0;
            if let Some(last) = toks.last() {
                let p_last = text::strip(&text::lower(last));
                let prev_tok = if cand_raw_toks.len() >= 2 {
                    cand_raw_toks[cand_raw_toks.len() - 2].as_str()
                } else if let Some(c_last) = all_ctx.last() {
                    c_last.as_str()
                } else {
                    ""
                };
                if p_last.chars().all(text::alpha) && !text::has_vowel(&p_last) {
                    let is_orphan_stub = if p_last.chars().count() >= 2 {
                        !self.lm_vocab.contains_key(&text::lower(last))
                            && !self.lm_vocab.contains_key(last)
                    } else {
                        let has_colloc = !prev_tok.is_empty()
                            && self.collocations.as_ref().is_some_and(|c| {
                                c.lookup(prev_tok, last).is_some()
                                    || c.has_designator_head(prev_tok, 0.85)
                            });
                        let prev_low = text::lower(prev_tok);
                        let has_parallel = !prev_tok.is_empty()
                            && cand_raw_toks.len() >= 4
                            && (0..cand_raw_toks.len() - 3).any(|i| {
                                text::lower(&cand_raw_toks[i]) == prev_low
                                    && cand_raw_toks[i + 1].chars().count() == 1
                                    && cand_raw_toks[i + 1].chars().all(text::alpha)
                            });
                        !(has_colloc || has_parallel)
                    };
                    if is_orphan_stub {
                        let was_two = cand_raw_toks.len() == 2;
                        let is_coda_split = p_last.chars().count() == 1
                            && !prev_tok.is_empty()
                            && prev_tok.chars().all(text::alpha)
                            && text::strict_vn_ascii(&format!(
                                "{}{}",
                                text::strip(&text::lower(prev_tok)),
                                p_last
                            ));
                        toks.pop();
                        cand_raw_toks.pop();
                        if !toks.is_empty() {
                            stub_pen = if is_coda_split {
                                -9.5
                            } else if was_two {
                                -5.8
                            } else {
                                -2.8
                            };
                        }
                    }
                }
            }
            if toks.is_empty() {
                continue;
            }
            let mut cand_ids: Vec<i64> = toks.iter().map(|t| self.lm_id(t)).collect();
            let prefix = if cand_ids.len() >= self.lm_max_len {
                let keep_n = self.lm_max_len - 1;
                let drop_n = cand_ids.len() - keep_n;
                cand_ids.drain(..drop_n);
                cand_raw_toks.drain(..drop_n);
                vec![if ctx_count > 0 { mid_id } else { 2 }]
            } else if self.lm_max_len - cand_ids.len() == 1 {
                vec![if ctx_count > 0 { mid_id } else { 2 }]
            } else {
                let room = self.lm_max_len - cand_ids.len();
                let n = (ctx_ids.len() - 1).min(room - 1);
                let start_id = if ctx_truncated || n < ctx_ids.len() - 1 {
                    mid_id
                } else {
                    2
                };
                let mut p = Vec::with_capacity(1 + n);
                p.push(start_id);
                p.extend_from_slice(&ctx_ids[ctx_ids.len() - n..]);
                p
            };
            let unks = cand_ids.iter().filter(|&&id| id == 1).count();
            let start = prefix.len() - 1;
            let mut full = prefix;
            full.extend_from_slice(&cand_ids);
            by_start.entry(start).or_default().push(V6Item {
                orig_idx: idx,
                full,
                cand_ids,
                cand_raw_toks,
                unks,
                stub_pen,
            });
        }

        for (start, items) in by_start {
            let batch = items.len();
            let max_m = items.iter().map(|it| it.cand_ids.len()).max().unwrap_or(1);
            let seq_max = start + 1 + max_m;
            let mut ids = Vec::with_capacity(batch * seq_max);
            let mut targets = Vec::with_capacity(batch * max_m);
            for it in &items {
                ids.extend_from_slice(&it.full);
                ids.resize(ids.len() + (seq_max - it.full.len()), 3_i64);
                targets.extend_from_slice(&it.cand_ids);
                targets.resize(targets.len() + (max_m - it.cand_ids.len()), 3_i64);
            }
            let positions: Vec<i64> = (start..start + max_m).map(|p| p as i64).collect();
            let outputs = self.lm.run(ort::inputs![
                "ids" => Tensor::from_array(([batch, seq_max], ids))?,
                "target_positions" => Tensor::from_array(([max_m], positions))?,
                "target_ids" => Tensor::from_array(([batch, max_m], targets))?
            ])?;
            let (shape, lp) = outputs["token_lp"].try_extract_tensor::<f32>()?;
            ensure!(
                shape.len() == 2 && shape[0] == batch as i64 && shape[1] == max_m as i64,
                "unexpected LM output shape"
            );
            for (row_i, it) in items.iter().enumerate() {
                let m = it.cand_ids.len();
                let row_lps = &lp[row_i * max_m..row_i * max_m + m];
                let mut adj: Vec<f64> = row_lps
                    .iter()
                    .zip(&it.cand_ids)
                    .map(|(&v, &cid)| {
                        if cid == 1 {
                            ((v as f64) - 3.5).min(-13.5)
                        } else {
                            v as f64
                        }
                    })
                    .collect();
                let n_tok = it.cand_raw_toks.len();
                if n_tok >= 4 && adj.len() == n_tok {
                    for i in 0..(n_tok - 3) {
                        let wi = &it.cand_raw_toks[i];
                        let ci = &it.cand_raw_toks[i + 1];
                        if wi.chars().count() < 2
                            || ci.len() != 1
                            || !ci.as_bytes()[0].is_ascii_lowercase()
                        {
                            continue;
                        }
                        for j in (i + 2)..(n_tok - 1) {
                            if &it.cand_raw_toks[j] != wi {
                                continue;
                            }
                            let cj = &it.cand_raw_toks[j + 1];
                            if cj.len() == 1
                                && cj.as_bytes()[0].is_ascii_lowercase()
                                && cj != ci
                            {
                                let lbl_floor = if cj.as_bytes()[0] == ci.as_bytes()[0].wrapping_add(1) {
                                    -3.4
                                } else {
                                    -4.4
                                };
                                if adj[i + 1] < lbl_floor {
                                    adj[i + 1] = lbl_floor;
                                }
                                if adj[j + 1] < lbl_floor {
                                    adj[j + 1] = lbl_floor;
                                }
                            }
                        }
                    }
                }
                let total = adj.iter().sum::<f64>() + it.stub_pen;
                if adj.is_empty() {
                    out[it.orig_idx] = (total, 0.0, 0.0, false, it.unks);
                    continue;
                }
                let mut l_eff = adj.clone();
                for k in 0..adj.len().saturating_sub(1) {
                    if adj[k + 1] > -5.2 && adj[k + 1] > adj[k] + 3.0 {
                        let avg2 = 0.5 * (adj[k] + adj[k + 1]);
                        if avg2 > l_eff[k] {
                            l_eff[k] = avg2;
                        }
                    }
                    if adj[k + 1] <= -2.2 {
                        continue;
                    }
                    let tight = if let Some(colloc) = &self.collocations {
                        if k + 1 < it.cand_raw_toks.len() {
                            colloc
                                .lookup(&it.cand_raw_toks[k], &it.cand_raw_toks[k + 1])
                                .is_some_and(|(pmi, _)| pmi >= 2.8)
                        } else {
                            adj[k + 1] > -1.2
                        }
                    } else {
                        adj[k + 1] > -1.2
                    };
                    if tight {
                        let avg2 = 0.5 * (adj[k] + adj[k + 1]);
                        if avg2 > l_eff[k] {
                            l_eff[k] = avg2;
                        }
                        if avg2 > l_eff[k + 1] {
                            l_eff[k + 1] = avg2;
                        }
                    }
                }
                if ctx_empty {
                    let lm_init = l_eff[0];
                    if l_eff.len() >= 2 {
                        let tmin = l_eff[1..].iter().copied().fold(f64::INFINITY, f64::min);
                        out[it.orig_idx] = (total, lm_init, tmin, true, it.unks);
                    } else {
                        out[it.orig_idx] = (total, lm_init, 0.0, false, it.unks);
                    }
                } else {
                    let tmin = l_eff.iter().copied().fold(f64::INFINITY, f64::min);
                    out[it.orig_idx] = (total, 0.0, tmin, true, it.unks);
                }
            }
        }
        Ok(out)
    }

    fn prior_and_colloc_stats(&self, cand: &str) -> (f64, f64, f64, f64) {
        let mut words: Vec<String> = Vec::new();
        let mut cur = String::new();
        for ch in cand.chars().chain(std::iter::once(' ')) {
            if text::alpha(ch) {
                cur.push(ch);
            } else if !cur.is_empty() {
                words.push(text::lower(&std::mem::take(&mut cur)));
            }
        }
        if words.is_empty() {
            return (0.0, 0.0, 0.0, 0.0);
        }

        let mut par_bonus = 0.0;
        let mut stem_letters: HashMap<&str, HashSet<&str>> = HashMap::new();
        for i in 0..words.len().saturating_sub(1) {
            if words[i].chars().count() >= 2
                && words[i + 1].len() == 1
                && words[i + 1].as_bytes()[0].is_ascii_lowercase()
            {
                stem_letters
                    .entry(words[i].as_str())
                    .or_default()
                    .insert(words[i + 1].as_str());
            }
        }
        let par_stems: HashSet<&str> = stem_letters
            .into_iter()
            .filter_map(|(st, lets)| (lets.len() >= 2).then_some(st))
            .collect();
        if !par_stems.is_empty() {
            par_bonus = 1.6;
        }

        let epmi_mean = if let Some(colloc) = &self.collocations {
            if words.len() >= 2 {
                let sum: f64 = (0..words.len() - 1)
                    .map(|i| {
                        if i + 2 < words.len()
                            && par_stems.contains(words[i + 1].as_str())
                            && words[i + 2].len() == 1
                            && words[i + 2].as_bytes()[0].is_ascii_lowercase()
                        {
                            return 0.0;
                        }
                        colloc
                            .lookup(&words[i], &words[i + 1])
                            .map_or(0.0, |(pmi, _)| (pmi - 2.5).clamp(0.0, 6.0))
                    })
                    .sum();
                sum / ((words.len() - 1) as f64)
            } else {
                0.0
            }
        } else {
            0.0
        };

        let mut raw_priors: Vec<Option<f64>> = Vec::with_capacity(words.len());
        for (idx, w) in words.iter().enumerate() {
            let p_w = text::strip(w);
            let p_w_len = p_w.chars().count();
            let is_last = idx + 1 == words.len();
            if w.chars().count() <= 1
                || self.foreign_lexicon.contains(&p_w)
                || (is_last
                    && words.len() >= 2
                    && ((p_w_len <= 3 && !text::has_vowel(&p_w))
                        || self.foreign_prefixes.contains(&p_w)))
            {
                raw_priors.push(None);
            } else if self.is_ascii_locked_token(&p_w) {
                raw_priors.push(Some(-4.5));
            } else {
                let p = self.prior_map.get(w).copied().unwrap_or(-7.5);
                raw_priors.push(Some(p));
            }
        }

        let mut eff_priors = raw_priors.clone();
        if let Some(colloc) = &self.collocations {
            for i in 0..words.len().saturating_sub(1) {
                if let (Some(p_a), Some(p_b)) = (raw_priors[i], raw_priors[i + 1]) {
                    if let Some((pmi, cnll)) = colloc.lookup(&words[i], &words[i + 1]) {
                        if pmi >= 2.8 && cnll <= 2.2 {
                            let amort = (0.5 * (p_a + p_b) + 0.25 * pmi.min(6.0)).min(-0.5);
                            eff_priors[i] = Some(eff_priors[i].unwrap().max(amort));
                            eff_priors[i + 1] = Some(eff_priors[i + 1].unwrap().max(amort));
                        }
                    }
                }
            }
        }

        let valid_raw: Vec<f64> = raw_priors.into_iter().flatten().collect();
        let valid_eff: Vec<f64> = eff_priors.into_iter().flatten().collect();
        if valid_raw.is_empty() {
            return (0.0, 0.0, epmi_mean, par_bonus);
        }
        let p_sum: f64 = valid_raw.into_iter().sum();
        let p_min: f64 = valid_eff.into_iter().fold(f64::INFINITY, f64::min);
        (p_sum, p_min, epmi_mean, par_bonus)
    }

    fn base_score(&self, c: &RichCand) -> f64 {
        let mut total = self.weights[0] * c.lm
            + self.weights[1] * c.tag
            + self.weights[2] * c.boundary
            + self.weights[3] * c.nwords;
        let epmi_w = if self.reranker_enabled {
            self.reranker_epmi
        } else {
            0.35
        };
        if self.reranker_enabled {
            total += self.reranker[0] * c.lm_min
                + 0.06 * c.lm_init
                + self.reranker[1] * c.tag_min
                + self.reranker[2] * c.prior
                + self.reranker[3] * c.prior_min;
        }
        total += c.parallel_bonus + epmi_w * c.epmi_mean;
        total
    }

    fn row_score(&self, c: &RichCand) -> f64 {
        self.base_score(c) + c.history
    }

    fn diversify(&self, ranked: Vec<RichCand>, k: usize) -> Vec<RichCand> {
        let max_same_tail = 3usize;
        let penalty = 4.5_f64;
        if k <= max_same_tail || ranked.len() <= max_same_tail {
            return ranked;
        }
        let mut chosen: Vec<RichCand> = Vec::with_capacity(ranked.len());
        let mut remaining = ranked;
        let mut onset_tail_counts: HashMap<(char, String), usize> = HashMap::new();
        let mut global_tail_counts: HashMap<String, usize> = HashMap::new();
        let mut onset_counts: HashMap<char, usize> = HashMap::new();
        let mut end2_counts: HashMap<String, usize> = HashMap::new();
        let has_cohesive_alt = remaining.iter().skip(1).any(|r| r.cohesive_alt);

        while !remaining.is_empty() && chosen.len() < k {
            let pick_idx = if chosen.is_empty() {
                0
            } else {
                let mut best_idx = 0;
                let mut best_sc = f64::NEG_INFINITY;
                for (idx, row) in remaining.iter().enumerate() {
                    let mut sc = self.row_score(row);
                    let low = text::lower(&row.text);
                    let words = text::words(&low);
                    if words.len() >= 2 {
                        let tail = words[1..].join(" ");
                        let ch0 = words[0].chars().next().unwrap_or('\0');
                        let onset_cls = if matches!(ch0, 'd' | 'đ') { ch0 } else { '\0' };
                        let ex_otail = onset_tail_counts
                            .get(&(onset_cls, tail.clone()))
                            .copied()
                            .unwrap_or(0)
                            .saturating_sub(max_same_tail - 1);
                        let ex_gtail = global_tail_counts
                            .get(&tail)
                            .copied()
                            .unwrap_or(0)
                            .saturating_sub(max_same_tail - 1);
                        let ex_onset = if onset_cls != '\0' {
                            let other = if onset_cls == 'đ' { 'd' } else { 'đ' };
                            if onset_counts.get(&other).copied().unwrap_or(0) == 0 {
                                onset_counts
                                    .get(&onset_cls)
                                    .copied()
                                    .unwrap_or(0)
                                    .saturating_sub(1)
                            } else {
                                0
                            }
                        } else {
                            0
                        };
                        let ex_end2 = if has_cohesive_alt && words.len() >= 3 && !row.cohesive_alt {
                            let end2 = words[words.len() - 2..].join(" ");
                            end2_counts.get(&end2).copied().unwrap_or(0)
                        } else {
                            0
                        };
                        if ex_otail > 0 || ex_gtail > 0 || ex_onset > 0 || ex_end2 > 0 {
                            sc -= penalty * (ex_gtail.max(ex_otail) as f64)
                                + 2.0 * (ex_onset as f64)
                                + 3.2 * (ex_end2 as f64);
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
                let ch0 = words[0].chars().next().unwrap_or('\0');
                let onset_cls = if matches!(ch0, 'd' | 'đ') { ch0 } else { '\0' };
                *onset_tail_counts.entry((onset_cls, tail.clone())).or_default() += 1;
                *global_tail_counts.entry(tail).or_default() += 1;
                if onset_cls != '\0' {
                    *onset_counts.entry(onset_cls).or_default() += 1;
                }
                if words.len() >= 3 {
                    let end2 = words[words.len() - 2..].join(" ");
                    *end2_counts.entry(end2).or_default() += 1;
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
        max_k: usize,
        raw: &str,
        screen: &str,
    ) -> Vec<RichCand> {
        if ranked.is_empty() || max_k == 0 {
            return Vec::new();
        }
        let top = &ranked[0];
        if !top.exact_ok && top.history <= 0.0 {
            return Vec::new();
        }
        let n_top_words = (top.nwords.round() as usize).max(1);
        if raw.chars().count() >= 4
            && top.unk >= n_top_words
            && top.history <= 0.0
            && top.prior_min < -6.5
        {
            return Vec::new();
        }

        if n_top_words == 1 && !top.text.trim_matches(text::space).contains(' ') {
            let single_base = |r: &RichCand| -> f64 {
                self.weights[0] * r.lm + 0.12 * self.weights[1] * r.tag + 0.65 * r.prior
            };
            let single_sc = |r: &RichCand| -> f64 { single_base(r) + r.history };
            let mut single = ranked;
            single.sort_by(|a, b| single_sc(b).total_cmp(&single_sc(a)));
            let s_base_best = single
                .iter()
                .map(single_base)
                .fold(f64::NEG_INFINITY, f64::max);
            let s_full_best = single
                .iter()
                .map(|r| self.base_score(r))
                .fold(f64::NEG_INFINITY, f64::max);
            let top_unk = single[0].unk;
            let cap_1 = max_k.min(24);
            let mut kept = vec![single[0].clone()];
            for row in single.into_iter().skip(1) {
                if kept.len() >= cap_1 {
                    break;
                }
                if row.history <= 0.0 {
                    if row.text.trim_matches(text::space).contains(' ') {
                        let r_low = text::lower(&row.text);
                        let rw_sp = text::words(&r_low);
                        let last_sp = rw_sp.last().map(|w| text::strip(w)).unwrap_or_default();
                        let split_cap = if row.has_desig_pair {
                            4.2
                        } else if last_sp.chars().count() == 1 && !text::has_vowel(&last_sp) {
                            2.5
                        } else {
                            5.5
                        };
                        if (s_full_best - self.base_score(&row)) > split_cap {
                            continue;
                        }
                    } else if (s_base_best - single_base(&row)) > 11.0 {
                        continue;
                    }
                    if row.unk > top_unk || row.prior_min < -8.8 {
                        continue;
                    }
                }
                kept.push(row);
            }
            if kept.len() == 1
                && !screen.is_empty()
                && kept[0].text.is_ascii()
                && text::lower(&kept[0].text) == text::lower(screen.trim_matches(text::space))
            {
                return Vec::new();
            }
            return kept;
        }

        let base_scores: Vec<f64> = ranked.iter().map(|r| self.base_score(r)).collect();
        let s_best = base_scores
            .iter()
            .copied()
            .fold(f64::NEG_INFINITY, f64::max);
        let l_words = n_top_words;
        let (cap_n, delta_max, tau, min_share): (usize, f64, f64, f64) = if l_words <= 2 {
            (max_k.min(12), 7.2, 1.8, 0.012)
        } else if l_words == 3 {
            (max_k.min(10), 6.2, 1.6, 0.015)
        } else {
            (
                max_k.min(6),
                (5.6 - 0.35 * ((l_words as f64) - 3.0)).max(3.8),
                1.35,
                0.035,
            )
        };

        let top_unk = top.unk;
        let top_pmin = top.prior_min;
        let top_tmin = top.lm_min;
        let top_has_trans = top.has_trans;
        let top_low = text::lower(&top.text);
        let top_words: Vec<String> = text::words(&top_low).into_iter().map(str::to_string).collect();
        let top_plain: Vec<String> = top_words.iter().map(|w| text::strip(w)).collect();
        let mut top_bi_set: HashSet<(String, String)> = HashSet::new();
        for w in top_words.windows(2) {
            top_bi_set.insert((w[0].clone(), w[1].clone()));
        }

        type KeptMeta = (
            Vec<String>,
            Vec<String>,
            f64,
            Option<Vec<(f64, f64, f64, bool)>>,
        );
        let mut kept = vec![top.clone()];
        let mut kept_meta: Vec<KeptMeta> = vec![(
            top_words.clone(),
            top_plain.clone(),
            base_scores[0],
            top.bi_stats.clone(),
        )];
        let mut seen_segs_kept: HashSet<Vec<String>> = HashSet::new();
        seen_segs_kept.insert(top_plain.clone());
        let mut z_kept = ((base_scores[0] - s_best) / tau).max(-60.0).exp();
        let mut kept_diff_sets: Vec<(Vec<usize>, f64)> = Vec::new();

        for (row, &sc_base) in ranked.iter().skip(1).zip(base_scores.iter().skip(1)) {
            if kept.len() >= cap_n {
                break;
            }
            let has_hist = row.history > 0.25;
            let gap = s_best - sc_base;
            let r_low = text::lower(&row.text);
            let r_words: Vec<String> = text::words(&r_low).into_iter().map(str::to_string).collect();
            let r_plain: Vec<String> = r_words.iter().map(|w| text::strip(w)).collect();
            let same_seg = r_plain == top_plain;
            let mut is_cohesive_mode = false;
            let mut cohesive_pmi = 0.0_f64;

            if !has_hist {
                let mut is_chimera = false;
                for (ref_words, ref_plain, ref_sc, ref_bi) in &kept_meta {
                    if r_plain == *ref_plain
                        && r_words.len() == ref_words.len()
                        && r_words.len() >= 2
                    {
                        let d_pos: Vec<usize> = r_words
                            .iter()
                            .zip(ref_words)
                            .enumerate()
                            .filter_map(|(iw, (wa, wb))| (wa != wb).then_some(iw))
                            .collect();
                        if d_pos.len() == 1 && (*ref_sc - sc_base) > 0.75 {
                            if let (Some(r_b), Some(rf_b)) = (&row.bi_stats, ref_bi) {
                                let p_mut = d_pos[0];
                                for b_i_opt in [p_mut.checked_sub(1), Some(p_mut)] {
                                    if let Some(b_i) = b_i_opt {
                                        if b_i < r_b.len() && b_i < rf_b.len() {
                                            let (ref_pmi, ref_kp, ref_kc, has_disjoint_mode) =
                                                rf_b[b_i];
                                            let (r_pmi, r_kp, _, _) = r_b[b_i];
                                            if has_disjoint_mode
                                                && ((ref_kp >= 0.08 && ref_kc >= 50.0)
                                                    || ref_pmi >= 3.0)
                                                && r_kp < 0.006
                                                && r_pmi < 1.6
                                            {
                                                is_chimera = true;
                                                break;
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        if is_chimera {
                            break;
                        }
                    }
                }
                if is_chimera {
                    continue;
                }

                if same_seg && r_words.len() == top_words.len() {
                    if let Some(r_b) = &row.bi_stats {
                        let diff_set: HashSet<usize> = r_words
                            .iter()
                            .zip(&top_words)
                            .enumerate()
                            .filter_map(|(iw, (wa, wb))| (wa != wb).then_some(iw))
                            .collect();
                        if diff_set.len() >= 2 {
                            for (b_i, &(r_pmi, r_kp, r_kc, _)) in r_b.iter().enumerate() {
                                if diff_set.contains(&b_i)
                                    && diff_set.contains(&(b_i + 1))
                                    && ((r_kp >= 0.015 && r_kc >= 20.0) || r_pmi >= 2.3)
                                {
                                    is_cohesive_mode = true;
                                    if r_kc >= 50.0 {
                                        cohesive_pmi = cohesive_pmi.max(r_pmi);
                                    }
                                }
                            }
                        }
                    }
                } else if !same_seg && !seen_segs_kept.contains(&r_plain) {
                    if row.has_desig_pair {
                        is_cohesive_mode = true;
                        cohesive_pmi = cohesive_pmi.max(2.5);
                    } else if row.epmi_mean >= 0.45 {
                        is_cohesive_mode = true;
                        cohesive_pmi = cohesive_pmi.max(row.epmi_mean);
                    }
                    if let Some(r_b) = &row.bi_stats {
                        for (b_i, pair_w) in r_words.windows(2).enumerate() {
                            if !top_bi_set.contains(&(pair_w[0].clone(), pair_w[1].clone()))
                                && b_i < r_b.len()
                            {
                                let (r_pmi, r_kp, r_kc, _) = r_b[b_i];
                                if (r_kp >= 0.02 && r_kc >= 20.0) || r_pmi >= 2.2 {
                                    is_cohesive_mode = true;
                                    if r_kc >= 50.0 {
                                        cohesive_pmi = cohesive_pmi.max(r_pmi);
                                    }
                                }
                            }
                        }
                    }
                }

                let mut eff_max = delta_max;
                let mut eff_share = min_share;
                if is_cohesive_mode {
                    eff_max += 2.6 + (1.35 * (cohesive_pmi - 0.5).max(0.0)).min(5.5);
                    eff_share = min_share.min(0.002);
                } else if !same_seg || row.epmi_mean >= 0.8 {
                    eff_max += 1.0;
                } else if l_words >= 4 {
                    eff_max -= 0.7;
                }
                if gap > eff_max {
                    continue;
                }
                let eff_tau = if is_cohesive_mode {
                    tau.max(2.2 + 0.35 * cohesive_pmi.min(4.0))
                } else {
                    tau
                };
                let w_i = (-gap / eff_tau).max(-60.0).exp();
                if (w_i / (z_kept + w_i)) < eff_share {
                    continue;
                }
                if row.unk > top_unk {
                    continue;
                }
                if row.has_trans && top_has_trans {
                    let (theta_abs, delta_rel) = if is_cohesive_mode {
                        (-10.4, 4.8)
                    } else if l_words <= 3 {
                        (-8.8, 3.5)
                    } else {
                        (-8.2, 2.8)
                    };
                    if (row.lm_min < theta_abs && row.lm_min < top_tmin - delta_rel)
                        || (!is_cohesive_mode && row.lm_min < -10.8 && row.lm_min < top_tmin - 1.5)
                    {
                        continue;
                    }
                }
                if !is_cohesive_mode
                    && row.prior_min < -5.8
                    && row.prior_min < (top_pmin - 3.5)
                    && (!row.has_trans || row.lm_min < top_tmin - 2.5)
                {
                    continue;
                }
                if l_words >= 4 && same_seg && r_words.len() == top_words.len() {
                    let diff_pos: Vec<usize> = r_words
                        .iter()
                        .zip(&top_words)
                        .enumerate()
                        .filter_map(|(i, (a, b))| (a != b).then_some(i))
                        .collect();
                    if diff_pos.len() >= 2 && !is_cohesive_mode {
                        let non_adj = diff_pos.windows(2).all(|w| w[1] - w[0] >= 2);
                        if non_adj && gap > 1.8 {
                            let is_cartesian = (0..kept_diff_sets.len()).any(|ia| {
                                ((ia + 1)..kept_diff_sets.len()).any(|ib| {
                                    let (da, ga) = &kept_diff_sets[ia];
                                    let (db, gb) = &kept_diff_sets[ib];
                                    da.iter().all(|x| !db.contains(x))
                                        && {
                                            let mut union = da.clone();
                                            union.extend_from_slice(db);
                                            union.sort_unstable();
                                            union == diff_pos
                                        }
                                        && gap >= (*ga + *gb - 0.5)
                                })
                            });
                            if is_cartesian || gap > 3.2 {
                                continue;
                            }
                        }
                    }
                    kept_diff_sets.push((diff_pos, gap));
                }
                z_kept += w_i;
            }
            let mut accepted = row.clone();
            accepted.cohesive_alt = !has_hist && is_cohesive_mode;
            kept.push(accepted);
            kept_meta.push((r_words, r_plain.clone(), sc_base, row.bi_stats.clone()));
            seen_segs_kept.insert(r_plain);
        }
        kept.truncate(cap_n);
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
        let search_k = if elastic { k.max(16) } else { k };
        let ctx_words: Vec<&str> = context.split(' ').collect();
        let near = ctx_words[ctx_words.len().saturating_sub(7)..].join(" ");
        let segs = self.propose_segmentations(&near, &raw)?;

        let attested = |seg_txt: &str| -> bool {
            let low = text::lower(seg_txt);
            let ws = text::words(&low);
            !ws.is_empty()
                && ws.iter().all(|&w| {
                    self.user_lexicon.contains(w)
                        || self.foreign_lexicon.contains(w)
                        || self.count(w) >= 50
                        || (w.chars().count() == 1 && text::vowel(w))
                })
        };
        let exact_ok = segs.iter().any(|s| attested(&s.text));
        let plausible_typing =
            exact_ok || segs.iter().any(|s| self.passes_elastic_gate(&s.text));
        if elastic && !plausible_typing {
            return Ok(Vec::new());
        }

        let tag_context = if self.tagger.accepts_accents {
            near.clone()
        } else {
            text::strip(&near)
        };
        let start = tag_context.chars().count();
        let prev_ctx_word = if near.ends_with(' ') {
            let mut last_alpha = String::new();
            let mut cur_alpha = String::new();
            for ch in near.chars().chain(std::iter::once(' ')) {
                if text::alpha(ch) {
                    cur_alpha.push(ch);
                } else if !cur_alpha.is_empty() {
                    last_alpha = std::mem::take(&mut cur_alpha);
                }
            }
            last_alpha
        } else {
            String::new()
        };
        let n_words_est = segs
            .first()
            .map_or(1, |s| text::words(&s.text).len().max(1));
        let single_syl = segs.len() == 1 && n_words_est == 1;
        let (lead_budget, alt_budget, per_word, mut total_cap) = Self::lm_budgets(
            if single_syl { 1 } else { n_words_est.max(2) },
            search_k,
            elastic,
        );

        let has_parallel_labels = |seg_str: &str| -> bool {
            let low = text::lower(seg_str);
            let ws: Vec<&str> = text::words(&low)
                .into_iter()
                .filter(|w| w.chars().all(text::alpha))
                .collect();
            if ws.len() < 4 {
                return false;
            }
            for i in 0..(ws.len() - 3) {
                if ws[i].chars().count() >= 2
                    && ws[i + 1].len() == 1
                    && ws[i + 1].as_bytes()[0].is_ascii_lowercase()
                {
                    for j in (i + 2)..(ws.len() - 1) {
                        if ws[j] == ws[i]
                            && ws[j + 1].len() == 1
                            && ws[j + 1].as_bytes()[0].is_ascii_lowercase()
                            && ws[j + 1] != ws[i + 1]
                        {
                            return true;
                        }
                    }
                }
            }
            false
        };

        let seg_parallel: Vec<bool> = segs.iter().map(|s| has_parallel_labels(&s.text)).collect();
        if seg_parallel.iter().skip(1).any(|&b| b) {
            total_cap = total_cap.max(28);
        }

        let tag_inputs: Vec<String> = segs
            .iter()
            .map(|seg| format!("{tag_context}{}", seg.text))
            .collect();
        let rich_rows = self.tag_rich_batch(&tag_inputs)?;

        let mut seg_decoded: Vec<Vec<(f64, f64, String, f64)>> = Vec::with_capacity(segs.len());
        for ((idx, seg), rich_row) in segs.iter().enumerate().zip(&rich_rows) {
            let budget = if idx == 0 {
                lead_budget
            } else if seg_parallel[idx] {
                alt_budget.max(10)
            } else {
                alt_budget
            };
            let hyps = self.decode(&seg.text, rich_row, start, budget, per_word, &prev_ctx_word);
            seg_decoded.push(
                hyps.into_iter()
                    .map(|h| (h.tag_sum, h.tag_min, h.text, seg.score))
                    .collect(),
            );
        }

        let mut cand_texts: Vec<String> = Vec::with_capacity(total_cap + 8);
        let mut components: Vec<(f64, f64, f64)> = Vec::with_capacity(total_cap + 8);
        let mut cand_idx: HashMap<String, usize> = HashMap::with_capacity(total_cap + 8);

        let upsert = |tag_lp: f64,
                          tag_min: f64,
                          cand: String,
                          bnd_lp: f64,
                          allow_new: bool,
                          cand_texts: &mut Vec<String>,
                          components: &mut Vec<(f64, f64, f64)>,
                          cand_idx: &mut HashMap<String, usize>|
         -> bool {
            if let Some(&i) = cand_idx.get(&cand) {
                if tag_lp + bnd_lp > components[i].0 + components[i].2 {
                    components[i] = (tag_lp, tag_min, bnd_lp);
                }
                false
            } else if allow_new {
                let i = cand_texts.len();
                cand_idx.insert(cand.clone(), i);
                cand_texts.push(cand);
                components.push((tag_lp, tag_min, bnd_lp));
                true
            } else {
                false
            }
        };

        if seg_decoded.len() > 1 {
            let reserved_alt: usize = seg_parallel
                .iter()
                .skip(1)
                .map(|&is_par| if is_par { 8 } else { 4 })
                .sum();
            let lead_first = total_cap.saturating_sub(reserved_alt).max(6);
            for (tag_lp, tag_min, cand, bnd_lp) in
                seg_decoded[0].iter().take(lead_first).cloned()
            {
                upsert(
                    tag_lp,
                    tag_min,
                    cand,
                    bnd_lp,
                    true,
                    &mut cand_texts,
                    &mut components,
                    &mut cand_idx,
                );
            }
            for (alt_list, &is_par) in seg_decoded.iter().skip(1).zip(seg_parallel.iter().skip(1)) {
                let min_keep = if is_par { 8 } else { 3 };
                let mut added_alt = 0usize;
                for (tag_lp, tag_min, cand, bnd_lp) in alt_list.iter().cloned() {
                    let allow = cand_texts.len() < total_cap || added_alt < min_keep;
                    if upsert(
                        tag_lp,
                        tag_min,
                        cand,
                        bnd_lp,
                        allow,
                        &mut cand_texts,
                        &mut components,
                        &mut cand_idx,
                    ) {
                        added_alt += 1;
                    }
                }
            }
            for (tag_lp, tag_min, cand, bnd_lp) in
                seg_decoded[0].iter().skip(lead_first).cloned()
            {
                if cand_texts.len() >= total_cap && !cand_idx.contains_key(&cand) {
                    if cand_texts.len() >= total_cap {
                        break;
                    }
                }
                upsert(
                    tag_lp,
                    tag_min,
                    cand,
                    bnd_lp,
                    cand_texts.len() < total_cap,
                    &mut cand_texts,
                    &mut components,
                    &mut cand_idx,
                );
            }
        } else if let Some(first_list) = seg_decoded.first() {
            for (tag_lp, tag_min, cand, bnd_lp) in first_list.iter().take(total_cap).cloned() {
                upsert(
                    tag_lp,
                    tag_min,
                    cand,
                    bnd_lp,
                    true,
                    &mut cand_texts,
                    &mut components,
                    &mut cand_idx,
                );
            }
        }

        if cand_texts.is_empty() {
            return Ok(Vec::new());
        }
        let v6_details = self.lm_scores_v6(&near, &cand_texts)?;
        let bonuses = if let Some(history) = &self.history {
            history.bonuses(context, &raw, &cand_texts)?
        } else {
            vec![0.0; cand_texts.len()]
        };

        let mut rich: Vec<RichCand> = cand_texts
            .into_iter()
            .enumerate()
            .map(|(i, txt)| {
                let (p_sum, p_min, epmi_mean, par_bonus) = self.prior_and_colloc_stats(&txt);
                let c_words = text::words(&txt);
                let mut eff_nwords = c_words.len();
                if eff_nwords >= 2 {
                    let w_last = text::lower(c_words[eff_nwords - 1]);
                    let p_last = text::strip(&w_last);
                    let w_prev = text::lower(c_words[eff_nwords - 2]);
                    if p_last.chars().all(text::alpha)
                        && !text::has_vowel(&p_last)
                        && !self.user_lexicon.contains(&p_last)
                    {
                        let is_orphan = if p_last.chars().count() >= 2 {
                            !self.lm_vocab.contains_key(&w_last)
                        } else {
                            let has_colloc = self.collocations.as_ref().is_some_and(|c| {
                                c.lookup(&w_prev, &w_last).is_some()
                                    || c.has_designator_head(&w_prev, 0.85)
                            });
                            let has_par = eff_nwords >= 4
                                && (0..eff_nwords - 3).any(|k_i| {
                                    text::lower(c_words[k_i]) == w_prev
                                        && c_words[k_i + 1].chars().count() == 1
                                        && c_words[k_i + 1].chars().all(text::alpha)
                                });
                            !(has_colloc || has_par)
                        };
                        if is_orphan {
                            eff_nwords -= 1;
                        }
                    }
                }
                let mut bi_stats: Option<Vec<(f64, f64, f64, bool)>> = None;
                let mut has_desig_pair = false;
                if let Some(colloc) = &self.collocations {
                    if c_words.len() >= 2 {
                        let low_ws: Vec<String> =
                            c_words.iter().map(|w| text::lower(w)).collect();
                        let mut par_s: HashMap<&str, HashSet<&str>> = HashMap::new();
                        for w_pair in low_ws.windows(2) {
                            if w_pair[0].chars().count() >= 2
                                && w_pair[1].len() == 1
                                && w_pair[1].as_bytes()[0].is_ascii_lowercase()
                            {
                                par_s
                                    .entry(w_pair[0].as_str())
                                    .or_default()
                                    .insert(w_pair[1].as_str());
                            }
                        }
                        let par_heads: HashSet<&str> = par_s
                            .into_iter()
                            .filter_map(|(st, ls)| (ls.len() >= 2).then_some(st))
                            .collect();
                        let mut b_vec = Vec::with_capacity(low_ws.len() - 1);
                        for b_i in 0..(low_ws.len() - 1) {
                            let uw = &low_ws[b_i];
                            let vw = &low_ws[b_i + 1];
                            let pu = text::strip(uw);
                            let pv = text::strip(vw);
                            let crosses_par_np = b_i + 2 < low_ws.len()
                                && par_heads.contains(low_ws[b_i + 1].as_str())
                                && low_ws[b_i + 2].len() == 1
                                && low_ws[b_i + 2].as_bytes()[0].is_ascii_lowercase();
                            if crosses_par_np {
                                b_vec.push((0.0, 0.0, 0.0, false));
                                continue;
                            }
                            let mut pmi_b = colloc.lookup(uw, vw).map_or(0.0, |(p, _)| p);
                            let (mut kp_b, kc_b) =
                                if let Some((kp, kc)) = colloc.lookup_key_stats(uw, vw) {
                                    (kp, kc)
                                } else {
                                    (0.0, colloc.plain_pair_count(&pu, &pv))
                                };
                            let has_disjoint = colloc
                                .plain_candidates(&pu, &pv)
                                .iter()
                                .any(|(u_alt, v_alt, pmi_alt, _)| {
                                    u_alt != uw && v_alt != vw && *pmi_alt >= 2.2
                                });
                            if uw.chars().count() >= 2
                                && vw.len() == 1
                                && vw.as_bytes()[0].is_ascii_lowercase()
                                && colloc.has_designator_head(uw, 0.85)
                            {
                                has_desig_pair = true;
                                pmi_b = pmi_b.max(2.5);
                                kp_b = kp_b.max(0.05);
                            }
                            b_vec.push((pmi_b, kp_b, kc_b, has_disjoint));
                        }
                        bi_stats = Some(b_vec);
                    }
                }
                let nwords = eff_nwords as f64;
                let (lm_lp, lm_init, lm_tmin, has_trans, unk_cnt) = v6_details[i];
                RichCand {
                    text: txt,
                    lm: lm_lp,
                    lm_init,
                    lm_min: lm_tmin,
                    has_trans,
                    tag: components[i].0,
                    tag_min: components[i].1,
                    prior: p_sum,
                    prior_min: p_min,
                    epmi_mean,
                    parallel_bonus: par_bonus,
                    boundary: components[i].2,
                    nwords,
                    unk: unk_cnt,
                    history: bonuses[i],
                    exact_ok: plausible_typing,
                    bi_stats,
                    has_desig_pair,
                    cohesive_alt: false,
                }
            })
            .collect();

        rich.sort_by(|a, b| self.row_score(b).total_cmp(&self.row_score(a)));
        if elastic {
            rich = self.prune_elastic(rich, k, &raw, screen);
            if rich.len() > 3 {
                let n_w = (rich[0].nwords.round() as usize).max(1);
                if n_w >= 2 {
                    rich = self.diversify(rich, k);
                }
            }
            rich.truncate(k);
            return Ok(rich.into_iter().map(|c| c.text).collect());
        }
        if search_k > 3 && rich.len() > 3 {
            rich = self.diversify(rich, search_k);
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

struct UnicodeNormStr;
impl UnicodeNormStr {
    fn nfc_str(s: &str) -> String {
        use unicode_normalization::UnicodeNormalization;
        s.nfc().collect()
    }
}
