//! Independent OmniIME v7 contract tests for the native backend.
//!
//! 1. Static zero-hardcode audit (AGENTS.md) of `src/pipeline.rs`, `src/text.rs`, `src/model.rs`.
//! 2. Resilience of `Backend::load` against malformed / v1 / v2 `collocations.bin` files and
//!    invalid `sf_u` / `sf_v` dimensions in `tagger/config.json`.
//!
//! The resilience tests need real model bundles and `onnxruntime` beside the test executable.
//! They look in `VIMEK_MODEL_RUNS` (or `../vi-restore-llm/runs` next to the workspace) and
//! return early with a note when no bundle or runtime is available.

use serde_json::Value;
use std::path::{Path, PathBuf};
use unicode_normalization::UnicodeNormalization;
use vimek_onnx::{Backend, Paths};

// ============================================================================ static audit

const AUDITED: [&str; 3] = ["src/pipeline.rs", "src/text.rs", "src/model.rs"];
const BANNED: [&str; 10] = [
    "cổng", "conga", "divaoconga", "thằng", "l\u{1ed3}n", "củng", "phòng", "tòa", "windows", "camera",
];
const ALLOWED_TOKENS: [&str; 7] = ["<pad>", "<unk>", "<bos>", "<eos>", "<num>", "<mid>", "<letter>"];
const PHONO_HINTS: [&str; 12] = [
    "VOWEL", "INITIAL", "ONSET", "CONSONANT", "RIME", "RHYME", "CODA", "TONE", "NUCLE", "GLIDE",
    "FINAL", "MEDIAL",
];
const LIST_WORD_LIMIT: usize = 8;

struct Lit {
    text: String,
    start: usize,
}

fn production_source(rel: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(rel);
    let src = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    // Inline unit-test modules are not production code.
    match src.find("#[cfg(test)]") {
        Some(i) => src[..i].to_string(),
        None => src,
    }
}

/// Minimal Rust lexer: returns string literals (with byte offsets) and the source with
/// comments and literals blanked out (for structural scans).
fn lex(src: &str) -> (Vec<Lit>, String) {
    let b: Vec<char> = src.chars().collect();
    let mut lits = Vec::new();
    let mut code = String::with_capacity(src.len());
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c == '/' && i + 1 < b.len() && b[i + 1] == '/' {
            while i < b.len() && b[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if c == '/' && i + 1 < b.len() && b[i + 1] == '*' {
            let mut depth = 1;
            i += 2;
            while i < b.len() && depth > 0 {
                if b[i] == '/' && i + 1 < b.len() && b[i + 1] == '*' {
                    depth += 1;
                    i += 2;
                } else if b[i] == '*' && i + 1 < b.len() && b[i + 1] == '/' {
                    depth -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            continue;
        }
        // raw strings r"..." / r#"..."# / br"..."
        let prev_ident = i > 0 && (b[i - 1].is_alphanumeric() || b[i - 1] == '_');
        if !prev_ident && (c == 'r' || (c == 'b' && i + 1 < b.len() && b[i + 1] == 'r')) {
            let mut j = if c == 'b' { i + 2 } else { i + 1 };
            let mut hashes = 0;
            while j < b.len() && b[j] == '#' {
                hashes += 1;
                j += 1;
            }
            if j < b.len() && b[j] == '"' {
                let start = code.chars().count();
                let mut k = j + 1;
                let mut text = String::new();
                loop {
                    if k >= b.len() {
                        break;
                    }
                    if b[k] == '"' && (0..hashes).all(|h| k + 1 + h < b.len() && b[k + 1 + h] == '#') {
                        k += 1 + hashes;
                        break;
                    }
                    text.push(b[k]);
                    k += 1;
                }
                lits.push(Lit { text, start });
                code.push_str("\"\"");
                i = k;
                continue;
            }
        }
        if c == '"' {
            let start = code.chars().count();
            let mut k = i + 1;
            let mut text = String::new();
            while k < b.len() && b[k] != '"' {
                if b[k] == '\\' && k + 1 < b.len() {
                    text.push(b[k]);
                    text.push(b[k + 1]);
                    k += 2;
                } else {
                    text.push(b[k]);
                    k += 1;
                }
            }
            lits.push(Lit { text, start });
            code.push_str("\"\"");
            i = k + 1;
            continue;
        }
        if c == '\'' {
            // char literal vs lifetime
            if i + 2 < b.len() && b[i + 1] == '\\' {
                let mut k = i + 2;
                while k < b.len() && b[k] != '\'' {
                    k += 1;
                }
                code.push_str("' '");
                i = k + 1;
                continue;
            }
            if i + 2 < b.len() && b[i + 2] == '\'' {
                code.push_str("' '");
                i += 3;
                continue;
            }
        }
        code.push(c);
        i += 1;
    }
    (lits, code)
}

fn base_letter(c: char) -> String {
    let s: String = c
        .to_string()
        .nfd()
        .filter(|ch| !('\u{0300}'..='\u{036f}').contains(ch))
        .collect();
    s.replace('đ', "d").replace('Đ', "D").to_lowercase()
}

fn is_diacritic_table(s: &str) -> bool {
    let mut bases: Vec<String> = s.chars().map(base_letter).collect();
    bases.sort();
    bases.dedup();
    bases.len() == 1
}

fn is_word(s: &str) -> bool {
    s.chars().count() >= 2 && s.chars().all(char::is_alphabetic)
}

/// A lexical word needs both a consonant and a vowel; nucleus-only (`ươ`, `uyê`) and
/// onset/consonant-only (`đr`, `bcdđ...`) strings are phonological structure constants.
fn is_lexical(s: &str) -> bool {
    let bases: Vec<String> = s.chars().map(base_letter).collect();
    let vowel = bases.iter().any(|b| "aeiouy".contains(b.as_str()));
    let consonant = bases.iter().any(|b| !"aeiouy".contains(b.as_str()));
    vowel && consonant
}

fn is_accented_word(s: &str) -> bool {
    is_word(s) && !s.is_ascii() && !is_diacritic_table(s) && is_lexical(s)
}

fn line_of(code: &str, char_pos: usize) -> usize {
    code.chars().take(char_pos).filter(|&c| c == '\n').count() + 1
}

#[test]
fn audit_no_banned_word_literals() {
    let mut hits = Vec::new();
    for rel in AUDITED {
        let src = production_source(rel);
        let (lits, code) = lex(&src);
        for lit in &lits {
            let low: String = lit.text.nfc().collect::<String>().trim().to_lowercase();
            if BANNED.iter().any(|w| w.nfc().collect::<String>() == low) {
                hits.push(format!("{rel}:{} {:?}", line_of(&code, lit.start), lit.text));
            }
        }
    }
    assert!(hits.is_empty(), "hardcoded banned word literals: {hits:?}");
}

#[test]
fn audit_no_accented_word_literals_in_code() {
    // A Vietnamese word literal in inference code is a word-specific rule by construction.
    let mut hits = Vec::new();
    for rel in AUDITED {
        let src = production_source(rel);
        let (lits, code) = lex(&src);
        for lit in &lits {
            let t: String = lit.text.nfc().collect();
            if ALLOWED_TOKENS.contains(&t.as_str()) {
                continue;
            }
            if is_accented_word(&t) {
                hits.push(format!("{rel}:{} {:?}", line_of(&code, lit.start), lit.text));
            }
        }
    }
    assert!(hits.is_empty(), "accented word literals in production code: {hits:?}");
}

#[test]
fn audit_no_word_list_arrays() {
    let mut offenders = Vec::new();
    for rel in AUDITED {
        let src = production_source(rel);
        let (lits, code) = lex(&src);
        let chars: Vec<char> = code.chars().collect();
        // Track bracket regions and count alphabetic word literals directly inside each.
        let mut stack: Vec<(usize, char)> = Vec::new();
        let mut regions: Vec<(usize, usize)> = Vec::new();
        for (i, &c) in chars.iter().enumerate() {
            match c {
                '[' | '{' | '(' => stack.push((i, c)),
                ']' | '}' | ')' => {
                    if let Some((s, open)) = stack.pop() {
                        if open == '[' && c == ']' {
                            regions.push((s, i));
                        }
                    }
                }
                _ => {}
            }
        }
        for (s, e) in regions {
            let words: Vec<&Lit> = lits
                .iter()
                .filter(|l| l.start > s && l.start < e)
                .filter(|l| {
                    let t: String = l.text.nfc().collect();
                    !ALLOWED_TOKENS.contains(&t.as_str())
                        && is_word(&t)
                        && !is_diacritic_table(&t)
                })
                .collect();
            if words.len() <= LIST_WORD_LIMIT {
                continue;
            }
            // Name of the binding that owns this array (same statement, before `[`).
            let stmt_start = chars[..s]
                .iter()
                .rposition(|&c| c == ';' || c == '}' || c == '{')
                .map_or(0, |p| p + 1);
            let head: String = chars[stmt_start..s].iter().collect::<String>().to_uppercase();
            if PHONO_HINTS.iter().any(|h| head.contains(h)) {
                continue;
            }
            offenders.push(format!(
                "{rel}:{} {} words e.g. {:?}",
                line_of(&code, s),
                words.len(),
                words.iter().take(5).map(|l| l.text.clone()).collect::<Vec<_>>()
            ));
        }
    }
    assert!(offenders.is_empty(), "hardcoded word-list arrays: {offenders:?}");
}

#[test]
fn audit_lexer_self_check() {
    let (lits, code) = lex("let a = \"x\"; // \"cổng\"\nlet b = r#\"y\"#; /* \"z\" */ let c = 'q';");
    let texts: Vec<&str> = lits.iter().map(|l| l.text.as_str()).collect();
    assert_eq!(texts, vec!["x", "y"]);
    assert!(!code.contains("cổng"));
    assert!(is_accented_word("cổng"));
    assert!(!is_accented_word("aàáảãạ"));
    assert!(!is_accented_word("đĐ"));
    assert!(!is_accented_word("uyê"));
    assert!(!is_accented_word("đr"));
    assert!(is_accented_word("thằng"));
}

// ============================================================================ resilience fixtures

fn runs_root() -> PathBuf {
    std::env::var_os("VIMEK_MODEL_RUNS").map(PathBuf::from).unwrap_or_else(|| {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../vi-restore-llm/runs")
    })
}

fn bundle() -> Option<(PathBuf, PathBuf, PathBuf)> {
    let r = runs_root();
    for (b, t, l) in [
        ("ds-boundary-v4", "ds-tagger-v7-sfcrf", "ds-syllable-lm-v7"),
        ("ds-boundary-v3", "ds-tagger-v3-crf", "ds-syllable-lm-v6"),
    ] {
        let (b, t, l) = (r.join(b), r.join(t), r.join(l));
        if b.join("boundary.int8.onnx").is_file()
            && t.join("tagger.int8.onnx").is_file()
            && l.join("lm.int8.onnx").is_file()
        {
            return Some((b, t, l));
        }
    }
    None
}

/// Link (or copy) every file of `src` into `dst`. Files that a test rewrites are first
/// removed so the originals are never touched through a hard link.
fn mirror(src: &Path, dst: &Path) {
    std::fs::create_dir_all(dst).unwrap();
    for entry in std::fs::read_dir(src).unwrap() {
        let entry = entry.unwrap();
        let p = entry.path();
        if !p.is_file() || p.extension().is_some_and(|e| e == "pt") {
            continue;
        }
        let q = dst.join(entry.file_name());
        if std::fs::hard_link(&p, &q).is_err() {
            std::fs::copy(&p, &q).unwrap();
        }
    }
}

fn replace_file(path: &Path, bytes: &[u8]) {
    let _ = std::fs::remove_file(path);
    std::fs::write(path, bytes).unwrap();
}

struct Fixture {
    root: PathBuf,
}

impl Fixture {
    fn new(tag: &str) -> Option<Self> {
        let (b, t, l) = bundle()?;
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("v7-contract-{tag}-{}-{nonce}", std::process::id()));
        mirror(&b, &root.join("boundary"));
        mirror(&t, &root.join("tagger"));
        mirror(&l, &root.join("lm"));
        Some(Self { root })
    }

    fn paths(&self) -> Paths {
        Paths {
            boundary: self.root.join("boundary"),
            tagger: self.root.join("tagger"),
            lm: self.root.join("lm"),
            history: None,
            weights: None,
            threads: 1,
        }
    }

    fn lm_tokens(&self) -> Vec<String> {
        let cfg: Value =
            serde_json::from_slice(&std::fs::read(self.root.join("lm/config.json")).unwrap()).unwrap();
        cfg["vocab"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_string())
            .collect()
    }

    fn tagger_cfg(&self) -> Value {
        serde_json::from_slice(&std::fs::read(self.root.join("tagger/config.json")).unwrap()).unwrap()
    }

    fn write_tagger_cfg(&self, v: &Value) {
        replace_file(
            &self.root.join("tagger/config.json"),
            serde_json::to_string(v).unwrap().as_bytes(),
        );
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn fnv1a_vocab_hash(tokens: &[String]) -> u32 {
    let mut h: u32 = 0x811C_9DC5;
    for tok in tokens {
        for b in tok.as_bytes() {
            h ^= u32::from(*b);
            h = h.wrapping_mul(0x0100_0193);
        }
        h ^= 0x0A;
        h = h.wrapping_mul(0x0100_0193);
    }
    h
}

fn try_load(paths: Paths) -> std::thread::Result<anyhow::Result<Backend>> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| Backend::load(paths)))
}

/// Returns a fixture whose pristine copy loads, or `None` (test skipped) when models or the
/// ONNX runtime are unavailable in this environment.
/// `Backend::load` resolves onnxruntime beside the current executable. Cargo places this test
/// binary in a build directory, so mirror a runtime found in the target directory next to it.
fn ensure_runtime_beside_exe() {
    let name = if cfg!(windows) {
        "onnxruntime.dll"
    } else if cfg!(target_os = "macos") {
        "libonnxruntime.dylib"
    } else {
        "libonnxruntime.so"
    };
    let Ok(exe) = std::env::current_exe() else { return };
    let beside = exe.with_file_name(name);
    if beside.is_file() {
        return;
    }
    let found = exe.ancestors().skip(1).take(6).flat_map(|d| [d.join(name), d.join("deps").join(name)]).find(|p| p.is_file());
    if let Some(src) = found {
        let _ = std::fs::copy(src, &beside);
    }
}

fn live_fixture(tag: &str) -> Option<Fixture> {
    ensure_runtime_beside_exe();
    let Some(fx) = Fixture::new(tag) else {
        eprintln!("skip: no OmniIME model bundle under {}", runs_root().display());
        return None;
    };
    match try_load(fx.paths()) {
        Ok(Ok(_)) => Some(fx),
        Ok(Err(e)) => {
            eprintln!("skip: pristine bundle does not load here ({e:#})");
            None
        }
        Err(_) => panic!("pristine bundle load panicked"),
    }
}

fn exercise(backend: &mut Backend) {
    for (ctx, raw) in [("", "daden"), ("Hôm qua ", "homnay"), ("", "conga"), ("", "x")] {
        let a = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| backend.suggest(ctx, raw, raw, 5)));
        let res = a.unwrap_or_else(|_| panic!("suggest panicked on {raw:?}"));
        if let Ok(c) = res {
            assert!(c.len() <= 5);
        }
        let a = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            backend.suggest_elastic(ctx, raw, raw, 12)
        }));
        let res = a.unwrap_or_else(|_| panic!("suggest_elastic panicked on {raw:?}"));
        if let Ok(c) = res {
            assert!(c.len() <= 12);
        }
    }
}

fn assert_graceful_load(fx: &Fixture, what: &str) {
    let attempt = try_load(fx.paths());
    let res = attempt.unwrap_or_else(|_| panic!("Backend::load panicked for {what}"));
    match res {
        Ok(mut b) => exercise(&mut b),
        Err(e) => assert!(!e.to_string().trim().is_empty(), "{what}: empty error"),
    }
}

fn assert_load_ok(fx: &Fixture, what: &str) {
    let attempt = try_load(fx.paths());
    let res = attempt.unwrap_or_else(|_| panic!("Backend::load panicked for {what}"));
    let mut b = res.unwrap_or_else(|e| panic!("{what}: optional collocations must fall back, got Err({e:#})"));
    exercise(&mut b);
}

fn assert_load_err(fx: &Fixture, what: &str) {
    let attempt = try_load(fx.paths());
    let res = attempt.unwrap_or_else(|_| panic!("Backend::load panicked for {what}"));
    match res {
        Ok(_) => panic!("{what}: invalid tagger config unexpectedly loaded"),
        Err(e) => assert!(!e.to_string().trim().is_empty(), "{what}: empty error"),
    }
}

// ============================================================================ collocations.bin

fn v1_bytes(tokens: &[String], records: &[(u16, u16, u8, u8)]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"VMCL");
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&fnv1a_vocab_hash(tokens).to_le_bytes());
    for &(u, v, p, c) in records {
        out.extend_from_slice(&u.to_le_bytes());
        out.extend_from_slice(&v.to_le_bytes());
        out.push(p);
        out.push(c);
    }
    out
}

fn v2_bytes(tokens: &[String], desig: &[(u16, u8, u8)], pairs: &[(u16, u16, u8, u8, u8, u8)]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"VMCL");
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&(desig.len() as u16).to_le_bytes());
    out.extend_from_slice(&fnv1a_vocab_hash(tokens).to_le_bytes());
    out.extend_from_slice(&(pairs.len() as u32).to_le_bytes());
    for &(u, p, r) in desig {
        out.extend_from_slice(&u.to_le_bytes());
        out.push(p);
        out.push(r);
    }
    for &(u, v, a, b, c, d) in pairs {
        out.extend_from_slice(&u.to_le_bytes());
        out.extend_from_slice(&v.to_le_bytes());
        out.extend_from_slice(&[a, b, c, d]);
    }
    out
}

fn v4_bytes(
    tokens: &[String],
    ext: &[(&str, u8)],
    desig: &[(u16, u8, u8)],
    pairs: &[(u16, u16, i16, u8, u8, u8, u8)],
) -> Vec<u8> {
    let n_vocab = 5usize + tokens.len();
    let n_all = n_vocab + ext.len();
    let mut sorted = pairs.to_vec();
    sorted.sort_by_key(|p| (p.0, p.1));
    let mut u_offsets = vec![0u32; n_all + 1];
    let mut cur = 0usize;
    for uid in 0..n_all {
        u_offsets[uid] = cur as u32;
        while cur < sorted.len() && sorted[cur].0 as usize == uid {
            cur += 1;
        }
    }
    u_offsets[n_all] = sorted.len() as u32;

    let mut out = Vec::new();
    out.extend_from_slice(b"VMCL");
    out.extend_from_slice(&4u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&fnv1a_vocab_hash(tokens).to_le_bytes());
    out.extend_from_slice(&(n_vocab as u32).to_le_bytes());
    out.extend_from_slice(&(desig.len() as u32).to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&(sorted.len() as u32).to_le_bytes());
    out.extend_from_slice(&(ext.len() as u32).to_le_bytes());
    for &(s, nll_q) in ext {
        let bs = s.as_bytes();
        out.push(bs.len() as u8);
        out.push(nll_q);
        out.extend_from_slice(bs);
    }
    out.resize(out.len() + 6 * n_vocab, 0);
    for &(u, p, r) in desig {
        out.extend_from_slice(&u.to_le_bytes());
        out.push(p);
        out.push(r);
    }
    for off in u_offsets {
        out.extend_from_slice(&off.to_le_bytes());
    }
    for (_, v, pmi_q, cnll_q, kp_nll_q, kcnt_q, fl) in sorted {
        out.extend_from_slice(&v.to_le_bytes());
        out.extend_from_slice(&pmi_q.to_le_bytes());
        out.extend_from_slice(&[cnll_q, kp_nll_q, kcnt_q, fl]);
    }
    out
}

#[test]
fn collocations_variants_never_break_load() {
    let Some(fx) = live_fixture("colloc") else { return };
    let tokens = fx.lm_tokens();
    let n = (tokens.len() + 5) as u16;
    let (u, v) = (5u16, 6u16.min(n - 1));
    let path = fx.root.join("lm/collocations.bin");
    let valid_v2 = v2_bytes(&tokens, &[(u, 200, 100)], &[(u, v, 200, 20, 150, 90)]);
    let mut wrong_magic = valid_v2.clone();
    wrong_magic[..4].copy_from_slice(b"XMCL");
    let mut wrong_version = valid_v2.clone();
    wrong_version[4..6].copy_from_slice(&9u16.to_le_bytes());
    let mut wrong_hash = valid_v2.clone();
    wrong_hash[8..12].copy_from_slice(&(fnv1a_vocab_hash(&tokens) ^ 0xDEAD_BEEF).to_le_bytes());
    let mut v2_overcount = valid_v2.clone();
    v2_overcount[12..16].copy_from_slice(&1_000_000u32.to_le_bytes());
    let mut v2_desig_overcount = valid_v2.clone();
    v2_desig_overcount[6..8].copy_from_slice(&u16::MAX.to_le_bytes());
    let out_of_range_ids = v2_bytes(&tokens, &[(u16::MAX, 255, 255)], &[(u16::MAX, u16::MAX, 255, 255, 255, 255)]);
    let mut v1_ragged = v1_bytes(&tokens, &[(u, v, 200, 10)]);
    v1_ragged.push(0);
    let valid_v4 = v4_bytes(
        &tokens,
        &[("wfh", 60), ("slay", 75)],
        &[(u, 200, 100)],
        &[(u, n, 896, 25, 140, 80, 0), (n, n + 1, 960, 30, 120, 60, 0)],
    );
    let mut v4_ext_overcount = valid_v4.clone();
    v4_ext_overcount[28..32].copy_from_slice(&u32::MAX.to_le_bytes());

    let cases: Vec<(&str, Option<Vec<u8>>)> = vec![
        ("missing", None),
        ("empty", Some(Vec::new())),
        ("truncated_header", Some(valid_v2[..10].to_vec())),
        ("v2_header_only_12", Some(valid_v2[..12].to_vec())),
        ("v2_truncated_body", Some(valid_v2[..valid_v2.len() - 3].to_vec())),
        ("v2_trailing_bytes", Some([valid_v2.clone(), vec![1, 2, 3]].concat())),
        ("v2_pair_overcount", Some(v2_overcount)),
        ("v2_desig_overcount", Some(v2_desig_overcount)),
        ("v4_header_only_28", Some(valid_v4[..28].to_vec())),
        ("v4_truncated_ext", Some(valid_v4[..34].to_vec())),
        ("v4_ext_overcount", Some(v4_ext_overcount)),
        ("wrong_magic", Some(wrong_magic)),
        ("wrong_version", Some(wrong_version)),
        ("wrong_hash", Some(wrong_hash)),
        ("out_of_range_ids", Some(out_of_range_ids)),
        ("random_garbage", Some((0..4096u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8).collect())),
        ("v1_valid", Some(v1_bytes(&tokens, &[(u, v, 200, 10)]))),
        ("v1_empty", Some(v1_bytes(&tokens, &[]))),
        ("v1_ragged", Some(v1_ragged)),
        ("v2_valid", Some(valid_v2.clone())),
        ("v2_empty", Some(v2_bytes(&tokens, &[], &[]))),
        ("v4_valid", Some(valid_v4)),
        ("v4_empty", Some(v4_bytes(&tokens, &[], &[], &[]))),
    ];
    for (name, bytes) in cases {
        match bytes {
            None => {
                let _ = std::fs::remove_file(&path);
            }
            Some(b) => replace_file(&path, &b),
        }
        assert_load_ok(&fx, &format!("collocations.bin {name}"));
    }
}

// ============================================================================ tagger sf_u / sf_v

fn sf_matrix(rows: usize, cols: usize) -> Value {
    Value::Array(
        (0..rows)
            .map(|r| Value::Array((0..cols).map(|c| serde_json::json!(((r * 7 + c) % 5) as f64 * 0.01)).collect()))
            .collect(),
    )
}

fn with_sf(fx: &Fixture, rank: usize, sf_u: Option<Value>, sf_v: Option<Value>) {
    let mut cfg = fx.tagger_cfg();
    cfg["model"]["sf_rank"] = serde_json::json!(rank);
    let obj = cfg.as_object_mut().unwrap();
    obj.remove("sf_u");
    obj.remove("sf_v");
    if let Some(u) = sf_u {
        obj.insert("sf_u".into(), u);
    }
    if let Some(v) = sf_v {
        obj.insert("sf_v".into(), v);
    }
    obj.insert("sf_scale".into(), serde_json::json!(0.5));
    fx.write_tagger_cfg(&cfg);
}

#[test]
fn invalid_sf_dimensions_are_rejected_cleanly() {
    let Some(fx) = live_fixture("sf") else { return };
    let original = fx.tagger_cfg();
    let rank = 16;
    let bad: Vec<(&str, Value, Value)> = vec![
        ("u_29_rows", sf_matrix(29, rank), sf_matrix(30, rank)),
        ("v_31_rows", sf_matrix(30, rank), sf_matrix(31, rank)),
        ("u_short_cols", sf_matrix(30, rank - 1), sf_matrix(30, rank)),
        ("v_long_cols", sf_matrix(30, rank), sf_matrix(30, rank + 1)),
        ("u_not_array", serde_json::json!("oops"), sf_matrix(30, rank)),
        ("v_text_entry", sf_matrix(30, rank), {
            let mut m = sf_matrix(30, rank);
            m[3][2] = serde_json::json!("x");
            m
        }),
        ("u_row_object", {
            let mut m = sf_matrix(30, rank);
            m[0] = serde_json::json!({"a": 1});
            m
        }, sf_matrix(30, rank)),
    ];
    for (name, u, v) in bad {
        with_sf(&fx, rank, Some(u), Some(v));
        // A non-array `sf_u` may be treated as absent (graceful fallback); dimension errors must be Err.
        if name == "u_not_array" {
            assert_graceful_load(&fx, &format!("tagger sf {name}"));
        } else {
            assert_load_err(&fx, &format!("tagger sf {name}"));
        }
    }
    // sf_rank > 0 with both matrices missing: either a clean error or a safe fallback.
    with_sf(&fx, rank, None, None);
    assert_graceful_load(&fx, "tagger sf missing matrices");
    fx.write_tagger_cfg(&original);
}
