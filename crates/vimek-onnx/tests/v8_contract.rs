//! Independent OmniIME v8 contract tests for the native backend.
//!
//! 1. Static audit (AGENTS.md) of `src/pipeline.rs`, `src/text.rs`, `src/history.rs`,
//!    `src/model.rs`: `gi` is never an onset digraph and no hardcoded Vietnamese word lists exist.
//! 2. `VMCL v3` `collocations.bin` layout and fuzz resilience of `Backend::load`.
//! 3. `suggest_elastic` keeps trailing clause punctuation (`toichua?`).
//!
//! The live tests need real model bundles and `onnxruntime` beside the test executable. They
//! look in `VIMEK_MODEL_RUNS` (or `../vi-restore-llm/runs` next to the workspace) and return
//! early with a note when no bundle or runtime is available.

use serde_json::Value;
use std::path::{Path, PathBuf};
use unicode_normalization::UnicodeNormalization;
use vimek_onnx::{Backend, Paths};

// ============================================================================ static audit

const AUDITED: [&str; 4] = ["src/pipeline.rs", "src/text.rs", "src/history.rs", "src/model.rs"];
const ALLOWED_TOKENS: [&str; 7] = ["<pad>", "<unk>", "<bos>", "<eos>", "<num>", "<mid>", "<letter>"];
const STRUCT_HINTS: [&str; 16] = [
    "VOWEL", "INITIAL", "ONSET", "CONSONANT", "RIME", "RHYME", "CODA", "TONE", "NUCLE", "GLIDE",
    "FINAL", "MEDIAL", "DIGRAPH", "LABEL", "MODIFIER", "SPECIAL",
];
const VOWELLESS_DIGRAPHS: [&str; 9] = ["ch", "gh", "kh", "ng", "ngh", "nh", "ph", "th", "tr"];
/// A collection holding at least this many natural-language words is a word list.
const LIST_WORD_LIMIT: usize = 8;

struct Lit {
    text: String,
    start: usize,
}

fn production_source(rel: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(rel);
    let src = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    match src.find("#[cfg(test)]") {
        Some(i) => src[..i].to_string(),
        None => src,
    }
}

/// Minimal Rust lexer: string literals (with char offsets into `code`) and the source with
/// comments removed and literals blanked to `""`.
fn lex(src: &str) -> (Vec<Lit>, String) {
    let b: Vec<char> = src.chars().collect();
    let mut lits = Vec::new();
    let mut code: Vec<char> = Vec::with_capacity(b.len());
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
        let prev_ident = i > 0 && (b[i - 1].is_alphanumeric() || b[i - 1] == '_');
        if !prev_ident && (c == 'r' || (c == 'b' && i + 1 < b.len() && b[i + 1] == 'r')) {
            let mut j = if c == 'b' { i + 2 } else { i + 1 };
            let mut hashes = 0;
            while j < b.len() && b[j] == '#' {
                hashes += 1;
                j += 1;
            }
            if j < b.len() && b[j] == '"' {
                let start = code.len();
                let mut k = j + 1;
                let mut text = String::new();
                while k < b.len() {
                    if b[k] == '"' && (0..hashes).all(|h| k + 1 + h < b.len() && b[k + 1 + h] == '#') {
                        k += 1 + hashes;
                        break;
                    }
                    text.push(b[k]);
                    k += 1;
                }
                lits.push(Lit { text, start });
                code.extend(['"', '"']);
                i = k;
                continue;
            }
        }
        if c == '"' {
            let start = code.len();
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
            code.extend(['"', '"']);
            i = k + 1;
            continue;
        }
        if c == '\'' {
            if i + 2 < b.len() && b[i + 1] == '\\' {
                let mut k = i + 2;
                while k < b.len() && b[k] != '\'' {
                    k += 1;
                }
                code.extend(['\'', ' ', '\'']);
                i = k + 1;
                continue;
            }
            if i + 2 < b.len() && b[i + 2] == '\'' {
                code.extend(['\'', ' ', '\'']);
                i += 3;
                continue;
            }
        }
        code.push(c);
        i += 1;
    }
    (lits, code.into_iter().collect())
}

fn base_letter(c: char) -> String {
    let s: String = c.to_string().nfd().filter(|ch| !('\u{0300}'..='\u{036f}').contains(ch)).collect();
    s.replace('đ', "d").replace('Đ', "D").to_lowercase()
}

fn is_diacritic_table(s: &str) -> bool {
    let mut bases: Vec<String> = s.chars().map(base_letter).collect();
    bases.sort();
    bases.dedup();
    bases.len() == 1
}

/// One natural-language word: alphabetic, >= 2 chars, with both a vowel and a consonant.
fn is_lexical(s: &str) -> bool {
    if s.chars().count() < 2 || !s.chars().all(char::is_alphabetic) {
        return false;
    }
    let bases: Vec<String> = s.chars().map(base_letter).collect();
    let vowel = bases.iter().any(|b| "aeiouy".contains(b.as_str()));
    let consonant = bases.iter().any(|b| !"aeiouy".contains(b.as_str()));
    vowel && consonant
}

fn is_accented_word(s: &str) -> bool {
    is_lexical(s) && !s.is_ascii() && !is_diacritic_table(s)
}

fn line_of(code: &str, char_pos: usize) -> usize {
    code.chars().take(char_pos).filter(|&c| c == '\n').count() + 1
}

/// Index of the bracket matching the opener at `open` (same kind), on blanked code.
fn matching_close(chars: &[char], open: usize) -> Option<usize> {
    let (o, c) = match chars[open] {
        '(' => ('(', ')'),
        '[' => ('[', ']'),
        '{' => ('{', '}'),
        _ => return None,
    };
    let mut depth = 0usize;
    for (i, &ch) in chars.iter().enumerate().skip(open) {
        if ch == o {
            depth += 1;
        } else if ch == c {
            depth -= 1;
            if depth == 0 {
                return Some(i);
            }
        }
    }
    None
}

fn lits_in<'a>(lits: &'a [Lit], s: usize, e: usize) -> Vec<String> {
    lits.iter().filter(|l| l.start > s && l.start < e).map(|l| l.text.nfc().collect()).collect()
}

/// Character spans (start, end) of every onset-digraph table: `const`/`static` items or `fn`
/// bodies whose name mentions an onset digraph, and `matches!` sets over vowelless digraphs.
fn onset_digraph_regions(code: &str, lits: &[Lit]) -> Vec<(usize, usize, String)> {
    let chars: Vec<char> = code.chars().collect();
    let upper = code.to_uppercase();
    let upper_chars: Vec<char> = upper.chars().collect();
    let mut out = Vec::new();
    // Named items.
    let needle: Vec<char> = "ONSET_DIGRAPH".chars().collect();
    let mut i = 0;
    while i + needle.len() <= upper_chars.len() {
        if upper_chars[i..i + needle.len()] == needle[..] {
                let head_start = chars[..i].iter().rposition(|&c| c == '\n').map_or(0, |p| p + 1);
                let head: String = chars[head_start..i].iter().collect();
                let defines = head.contains("fn ") || head.contains("const ") || head.contains("static ");
                if defines {
                    let body_open = if head.contains("fn ") {
                        (i..chars.len()).find(|&k| chars[k] == '{')
                    } else {
                        let line_end = (i..chars.len()).find(|&k| chars[k] == '\n').unwrap_or(chars.len());
                        (i..line_end)
                            .find(|&k| chars[k] == '=')
                            .and_then(|eq| (eq..chars.len()).find(|&k| matches!(chars[k], '[' | '{' | '(')))
                    };
                    if let Some(bo) = body_open {
                        if let Some(e) = matching_close(&chars, bo) {
                            out.push((bo, e, format!("item@{}", line_of(code, i))));
                        }
                    }
                }
            i += needle.len();
        } else {
            i += 1;
        }
    }
    // `matches!(..)` sets that enumerate vowelless onset digraphs (not full initial tables,
    // which legitimately contain `gi` together with single consonants).
    let m: Vec<char> = "matches!(".chars().collect();
    let mut i = 0;
    while i + m.len() <= chars.len() {
        if chars[i..i + m.len()] == m[..] {
            let o = i + m.len() - 1;
            if let Some(e) = matching_close(&chars, o) {
                let set = lits_in(lits, o, e);
                let digraphs = set.iter().filter(|t| VOWELLESS_DIGRAPHS.contains(&t.as_str())).count();
                let singles = set.iter().filter(|t| t.chars().count() == 1).count();
                if digraphs >= 3 && singles == 0 {
                    out.push((o, e, format!("matches@{}", line_of(code, i))));
                }
            }
            i += m.len();
        } else {
            i += 1;
        }
    }
    out
}

#[test]
fn audit_gi_is_not_an_onset_digraph() {
    let mut found_tables = 0;
    let mut hits = Vec::new();
    for rel in AUDITED {
        let (lits, code) = lex(&production_source(rel));
        for (s, e, what) in onset_digraph_regions(&code, &lits) {
            found_tables += 1;
            let set = lits_in(&lits, s, e);
            if set.iter().any(|t| t == "gi") {
                hits.push(format!("{rel}:{what}"));
            }
        }
    }
    assert!(found_tables > 0, "no onset-digraph table found; the audit lost its target");
    assert!(hits.is_empty(), "`gi` listed as a vowelless onset digraph: {hits:?}");
}

#[test]
fn audit_vowelless_digraphs_still_recognised() {
    let mut union: Vec<String> = Vec::new();
    for rel in AUDITED {
        let (lits, code) = lex(&production_source(rel));
        for (s, e, _) in onset_digraph_regions(&code, &lits) {
            union.extend(lits_in(&lits, s, e));
        }
    }
    for g in ["ngh", "nh", "ch", "tr", "gh", "kh", "ph", "th"] {
        assert!(union.iter().any(|t| t == g), "onset digraph {g:?} missing from native tables");
    }
}

#[test]
fn audit_no_accented_word_literals_in_code() {
    let mut hits = Vec::new();
    for rel in AUDITED {
        let (lits, code) = lex(&production_source(rel));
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
fn audit_no_word_list_collections() {
    let mut offenders = Vec::new();
    for rel in AUDITED {
        let (lits, code) = lex(&production_source(rel));
        let chars: Vec<char> = code.chars().collect();
        let mut regions: Vec<(usize, usize)> = Vec::new();
        for (i, &c) in chars.iter().enumerate() {
            if c == '[' {
                if let Some(e) = matching_close(&chars, i) {
                    regions.push((i, e));
                }
            }
            if c == '(' && i >= 8 && chars[i - 8..i].iter().collect::<String>() == "matches!" {
                if let Some(e) = matching_close(&chars, i) {
                    regions.push((i, e));
                }
            }
        }
        for (s, e) in regions {
            let words: Vec<String> = lits_in(&lits, s, e)
                .into_iter()
                .filter(|t| !ALLOWED_TOKENS.contains(&t.as_str()) && is_lexical(t) && !is_diacritic_table(t))
                .collect();
            if words.len() < LIST_WORD_LIMIT {
                continue;
            }
            let stmt_start = chars[..s].iter().rposition(|&c| c == ';' || c == '}' || c == '{').map_or(0, |p| p + 1);
            let head: String = chars[stmt_start..s].iter().collect::<String>().to_uppercase();
            if STRUCT_HINTS.iter().any(|h| head.contains(h)) {
                continue;
            }
            offenders.push(format!("{rel}:{} {} words e.g. {:?}", line_of(&code, s), words.len(), &words[..5]));
        }
    }
    assert!(offenders.is_empty(), "hardcoded word-list collections: {offenders:?}");
}

#[test]
fn audit_self_check() {
    let src = "const ONSET_DIGRAPHS: [&str; 3] = [\"ch\", \"gi\", \"nh\"];\n\
               fn f(s: &str) -> bool { matches!(s, \"ch\" | \"kh\" | \"th\" | \"gi\") }\n\
               fn g(s: &str) -> bool { matches!(s, \"b\" | \"ch\" | \"kh\" | \"th\" | \"gi\") }\n\
               // \"mùi\"\n";
    let (lits, code) = lex(src);
    let regions = onset_digraph_regions(&code, &lits);
    assert_eq!(regions.len(), 2, "named table + digraph-only matches! (initial table excluded)");
    for (s, e, _) in regions {
        assert!(lits_in(&lits, s, e).iter().any(|t| t == "gi"));
    }
    assert!(!lits.iter().any(|l| l.text == "mùi"));
    assert!(is_accented_word("mùi") && is_accented_word("tỏi"));
    assert!(!is_accented_word("ươ") && !is_accented_word("aàáảãạ") && !is_lexical("ngh"));
}

// ============================================================================ live fixtures

fn runs_root() -> PathBuf {
    std::env::var_os("VIMEK_MODEL_RUNS")
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../vi-restore-llm/runs"))
}

fn bundle() -> Option<(PathBuf, PathBuf, PathBuf)> {
    let r = runs_root();
    for (b, t, l) in [
        ("ds-boundary-v5", "ds-tagger-v8-sfcrf", "ds-syllable-lm-v8"),
        ("ds-boundary-v4", "ds-tagger-v8", "ds-syllable-lm-v8"),
        ("ds-boundary-v4", "ds-tagger-v7-sfcrf", "ds-syllable-lm-v7"),
        ("ds-boundary-v3", "ds-tagger-v3-crf", "ds-syllable-lm-v6"),
    ] {
        let (b, t, l) = (r.join(b), r.join(t), r.join(l));
        if b.join("boundary.int8.onnx").is_file() && t.join("tagger.int8.onnx").is_file() && l.join("lm.int8.onnx").is_file() {
            return Some((b, t, l));
        }
    }
    None
}

fn mirror(src: &Path, dst: &Path) {
    std::fs::create_dir_all(dst).unwrap();
    for entry in std::fs::read_dir(src).unwrap() {
        let p = entry.unwrap().path();
        if !p.is_file() || p.extension().is_some_and(|e| e == "pt") {
            continue;
        }
        let q = dst.join(p.file_name().unwrap());
        if std::fs::hard_link(&p, &q).is_err() {
            std::fs::copy(&p, &q).unwrap();
        }
    }
}

/// Rewritten files are removed first so originals are never modified through a hard link.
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
        let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("v8-contract-{tag}-{}-{nonce}", std::process::id()));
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
        let cfg: Value = serde_json::from_slice(&std::fs::read(self.root.join("lm/config.json")).unwrap()).unwrap();
        cfg["vocab"].as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect()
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

/// 32-bit FNV-1a over `plain_u + NUL + plain_v` (shared Python/Rust plain-pair key hash).
fn fnv1a_pair_hash(u: &str, v: &str) -> u32 {
    let mut h: u32 = 0x811C_9DC5;
    for b in u.to_lowercase().bytes().chain([0u8]).chain(v.to_lowercase().bytes()) {
        h ^= u32::from(b);
        h = h.wrapping_mul(0x0100_0193);
    }
    h
}

fn try_load(paths: Paths) -> std::thread::Result<anyhow::Result<Backend>> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| Backend::load(paths)))
}

/// `Backend::load` resolves onnxruntime beside the current executable; mirror one found in the
/// target directory next to this test binary.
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

fn exercise(backend: &mut Backend, what: &str) {
    for (ctx, raw) in [("", "daden"), ("Hôm qua ", "homnay"), ("", "toichua?"), ("", "muitoi?!"), ("", "..."), ("", "x")] {
        let a = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| backend.suggest(ctx, raw, raw, 5)));
        if let Ok(c) = a.unwrap_or_else(|_| panic!("{what}: suggest panicked on {raw:?}")) {
            assert!(c.len() <= 5);
        }
        let a = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| backend.suggest_elastic(ctx, raw, raw, 12)));
        if let Ok(c) = a.unwrap_or_else(|_| panic!("{what}: suggest_elastic panicked on {raw:?}")) {
            assert!(c.len() <= 12);
        }
    }
}

fn assert_load_ok(fx: &Fixture, what: &str) {
    let res = try_load(fx.paths()).unwrap_or_else(|_| panic!("Backend::load panicked for {what}"));
    let mut b = res.unwrap_or_else(|e| panic!("{what}: optional collocations must fall back, got Err({e:#})"));
    exercise(&mut b, what);
}

// ============================================================================ VMCL v3

const V3_HEADER_LEN: usize = 32;

struct V3 {
    n_vocab: u32,
    vhash: u32,
    per_vocab: Vec<[u8; 6]>,
    desig: Vec<(u16, u8, u8)>,
    plain: Vec<(u32, u8, u8, i16)>,
    u_offsets: Vec<u32>,
    pairs: Vec<(u16, i16, u8, u8, u8, u8)>,
}

impl V3 {
    /// A structurally valid table: one designator head, one plain-key pair and one CSR edge.
    fn valid(tokens: &[String]) -> V3 {
        let n_vocab = (tokens.len() + 5) as u32;
        let (u, v) = (5usize, 6usize.min(n_vocab as usize - 1));
        let mut u_offsets = vec![0u32; n_vocab as usize + 1];
        for (i, off) in u_offsets.iter_mut().enumerate() {
            *off = u32::from(i > u);
        }
        let plain_u = tokens.get(u - 5).cloned().unwrap_or_default();
        let plain_v = tokens.get(v - 5).cloned().unwrap_or_default();
        V3 {
            n_vocab,
            vhash: fnv1a_vocab_hash(tokens),
            per_vocab: (0..n_vocab).map(|i| [(i % 7) as u8, 0, 40, 0, 60, 10]).collect(),
            desig: vec![(u as u16, 40, 200)],
            plain: vec![(fnv1a_pair_hash(&plain_u, &plain_v), 80, 200, 64)],
            u_offsets,
            pairs: vec![(v as u16, 300, 30, 10, 80, 0)],
        }
    }

    fn empty(tokens: &[String]) -> V3 {
        let n_vocab = (tokens.len() + 5) as u32;
        V3 {
            n_vocab,
            vhash: fnv1a_vocab_hash(tokens),
            per_vocab: vec![[0; 6]; n_vocab as usize],
            desig: Vec::new(),
            plain: Vec::new(),
            u_offsets: vec![0; n_vocab as usize + 1],
            pairs: Vec::new(),
        }
    }

    fn header(&self, n_pairs: u32, reserved: u32) -> Vec<u8> {
        let mut out = Vec::with_capacity(V3_HEADER_LEN);
        out.extend_from_slice(b"VMCL");
        out.extend_from_slice(&3u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        for x in [self.vhash, self.n_vocab, self.desig.len() as u32, self.plain.len() as u32, n_pairs, reserved] {
            out.extend_from_slice(&x.to_le_bytes());
        }
        out
    }

    fn u_offsets_pos(&self) -> usize {
        V3_HEADER_LEN + 6 * self.n_vocab as usize + 4 * self.desig.len() + 8 * self.plain.len()
    }

    fn bytes(&self) -> Vec<u8> {
        let mut out = self.header(self.pairs.len() as u32, 0);
        for row in &self.per_vocab {
            out.extend_from_slice(row);
        }
        for &(u, p, r) in &self.desig {
            out.extend_from_slice(&u.to_le_bytes());
            out.extend_from_slice(&[p, r]);
        }
        for &(h, c, m, s) in &self.plain {
            out.extend_from_slice(&h.to_le_bytes());
            out.extend_from_slice(&[c, m]);
            out.extend_from_slice(&s.to_le_bytes());
        }
        for off in &self.u_offsets {
            out.extend_from_slice(&off.to_le_bytes());
        }
        for &(v, pmi, a, b, c, d) in &self.pairs {
            out.extend_from_slice(&v.to_le_bytes());
            out.extend_from_slice(&pmi.to_le_bytes());
            out.extend_from_slice(&[a, b, c, d]);
        }
        out
    }
}

fn put_u32(buf: &mut [u8], at: usize, x: u32) {
    buf[at..at + 4].copy_from_slice(&x.to_le_bytes());
}

#[test]
fn vmcl_v3_synthetic_layout_matches_size_contract() {
    let tokens: Vec<String> = ["tôi", "chưa", "mùi", "tỏi"].iter().map(|s| s.to_string()).collect();
    let t = V3::valid(&tokens);
    let raw = t.bytes();
    let nv = t.n_vocab as usize;
    let expected = 32 + 6 * nv + 4 * t.desig.len() + 8 * t.plain.len() + 4 * (nv + 1) + 8 * t.pairs.len();
    assert_eq!(raw.len(), expected);
    assert_eq!(&raw[0..4], b"VMCL");
    assert_eq!(u16::from_le_bytes([raw[4], raw[5]]), 3);
    assert_eq!(u32::from_le_bytes(raw[12..16].try_into().unwrap()) as usize, nv);
    let pos = t.u_offsets_pos();
    let last = u32::from_le_bytes(raw[pos + 4 * nv..pos + 4 * nv + 4].try_into().unwrap());
    assert_eq!(last as usize, t.pairs.len());
    assert_ne!(fnv1a_pair_hash("mui", "toi"), fnv1a_pair_hash("toi", "mui"));
    assert_eq!(fnv1a_pair_hash("MUI", "Toi"), fnv1a_pair_hash("mui", "toi"));
}

#[test]
fn collocations_v3_variants_never_break_load() {
    let Some(fx) = live_fixture("v3") else { return };
    let tokens = fx.lm_tokens();
    let path = fx.root.join("lm/collocations.bin");
    let t = V3::valid(&tokens);
    let valid = t.bytes();
    let nv = t.n_vocab as usize;
    let pos = t.u_offsets_pos();

    let mut wrong_vhash = valid.clone();
    put_u32(&mut wrong_vhash, 8, t.vhash ^ 0xDEAD_BEEF);
    let mut n_vocab_mismatch = valid.clone();
    put_u32(&mut n_vocab_mismatch, 12, t.n_vocab + 3);
    let mut n_vocab_huge = valid.clone();
    put_u32(&mut n_vocab_huge, 12, u32::MAX);
    let mut desig_overcount = valid.clone();
    put_u32(&mut desig_overcount, 16, u32::MAX);
    let mut plain_overcount = valid.clone();
    put_u32(&mut plain_overcount, 20, 1 << 30);
    let mut pairs_overcount = valid.clone();
    put_u32(&mut pairs_overcount, 24, u32::MAX);
    let mut reserved_set = valid.clone();
    put_u32(&mut reserved_set, 28, 7);
    let mut csr_last_mismatch = valid.clone();
    put_u32(&mut csr_last_mismatch, pos + 4 * nv, 9);
    let mut csr_out_of_range = valid.clone();
    put_u32(&mut csr_out_of_range, pos + 4 * (nv / 2), 0xFFFF_FFF0);
    let mut csr_non_monotonic = valid.clone();
    put_u32(&mut csr_non_monotonic, pos + 4 * 3, 1);
    put_u32(&mut csr_non_monotonic, pos + 4 * 4, 0);
    let mut csr_first_nonzero = valid.clone();
    put_u32(&mut csr_first_nonzero, pos, 1);
    let mut bad_edge_target = valid.clone();
    let edge = pos + 4 * (nv + 1);
    bad_edge_target[edge..edge + 2].copy_from_slice(&u16::MAX.to_le_bytes());

    let mut cases: Vec<(&str, Vec<u8>)> = vec![
        ("v3_valid", valid.clone()),
        ("v3_empty", V3::empty(&tokens).bytes()),
        ("v3_header_only", valid[..V3_HEADER_LEN].to_vec()),
        ("v3_truncated_header", valid[..20].to_vec()),
        ("v3_truncated_body_1", valid[..valid.len() - 1].to_vec()),
        ("v3_truncated_body_half", valid[..valid.len() / 2].to_vec()),
        ("v3_truncated_in_offsets", valid[..pos + 6].to_vec()),
        ("v3_trailing_bytes", [valid.clone(), vec![1, 2, 3]].concat()),
        ("v3_wrong_vhash", wrong_vhash),
        ("v3_n_vocab_mismatch", n_vocab_mismatch),
        ("v3_n_vocab_huge", n_vocab_huge),
        ("v3_desig_overcount", desig_overcount),
        ("v3_plain_overcount", plain_overcount),
        ("v3_pairs_overcount", pairs_overcount),
        ("v3_reserved_set", reserved_set),
        ("v3_csr_last_mismatch", csr_last_mismatch),
        ("v3_csr_out_of_range", csr_out_of_range),
        ("v3_csr_non_monotonic", csr_non_monotonic),
        ("v3_csr_first_nonzero", csr_first_nonzero),
        ("v3_bad_edge_target", bad_edge_target),
    ];
    // Deterministic byte-flip fuzzing over the whole v3 body.
    let mut seed: u32 = 0x9E37_79B9;
    for k in 0..24 {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        let mut m = valid.clone();
        let at = (seed as usize) % m.len();
        m[at] ^= (seed >> 24) as u8 | 1;
        cases.push((Box::leak(format!("v3_fuzz_{k}").into_boxed_str()), m));
    }
    for (name, bytes) in cases {
        replace_file(&path, &bytes);
        assert_load_ok(&fx, &format!("collocations.bin {name}"));
    }
}

// ============================================================================ trailing punctuation

#[test]
fn suggest_elastic_keeps_trailing_clause_punctuation() {
    let Some(fx) = live_fixture("punct") else { return };
    let mut backend = try_load(fx.paths()).unwrap().unwrap();
    for (raw, punct) in [("toichua?", "?"), ("muitoi?!", "?!")] {
        let cands = backend
            .suggest_elastic("", raw, raw, 8)
            .unwrap_or_else(|e| panic!("suggest_elastic failed on {raw:?}: {e:#}"));
        assert!(!cands.is_empty(), "{raw:?}: expected candidates");
        for c in &cands {
            assert!(c.ends_with(punct), "{raw:?}: candidate {c:?} lost trailing {punct:?}");
            let body = c.trim_end_matches(punct);
            assert!(body.chars().any(char::is_alphabetic), "{raw:?}: candidate {c:?} has no word body");
            assert!(!body.ends_with(['?', '!']), "{raw:?}: punctuation duplicated in {c:?}");
        }
    }
    // Punctuation-only chunks are not words: no candidate, no panic.
    let r = backend.suggest_elastic("", "...", "...", 8);
    if let Ok(c) = r {
        assert!(c.iter().all(|s| s.chars().any(char::is_alphabetic) || s == "..."));
    }
}
