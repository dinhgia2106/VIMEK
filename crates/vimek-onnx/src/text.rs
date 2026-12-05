use anyhow::{ensure, Result};
use unicode_normalization::UnicodeNormalization;

use crate::unicode::{FOLD, LOWER, PROPERTIES};

pub(crate) fn supported(s: &str) -> Result<()> {
    ensure!(
        s.chars().all(|c| c as u32 <= 0xffff && c != 'Σ'),
        "this Unicode input requires the Python fallback"
    );
    Ok(())
}
fn property(c: char) -> u8 {
    let c = c as u32;
    let i = PROPERTIES.partition_point(|r| r.1 < c);
    PROPERTIES.get(i).filter(|r| r.0 <= c).map_or(0, |r| r.2)
}
pub(crate) fn alpha(c: char) -> bool {
    property(c) & 1 != 0
}
fn decimal(c: char) -> bool {
    property(c) & 2 != 0
}
fn alnum(c: char) -> bool {
    property(c) & 4 != 0
}
fn digit(c: char) -> bool {
    property(c) & 8 != 0
}
pub(crate) fn space(c: char) -> bool {
    matches!(c as u32, 9..=13 | 28..=32 | 0x85 | 0xa0 | 0x1680 | 0x2000..=0x200a | 0x2028 | 0x2029 | 0x202f | 0x205f | 0x3000)
}
fn mapped(s: &str, table: &[(u32, &str)]) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match table.binary_search_by_key(&(c as u32), |r| r.0) {
            Ok(i) => out.push_str(table[i].1),
            Err(_) => out.push(c),
        }
    }
    out
}
pub(crate) fn lower(s: &str) -> String {
    mapped(s, LOWER)
}
pub(crate) fn strip(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'đ' => 'd',
            'Đ' => 'D',
            _ => c,
        })
        .nfd()
        .filter(|c| !('\u{0300}'..='\u{036f}').contains(c))
        .nfc()
        .collect()
}
pub(crate) fn words(s: &str) -> Vec<&str> {
    s.split(space).filter(|s| !s.is_empty()).collect()
}
pub(crate) fn key(s: &str, raw: bool) -> String {
    let normalized: String = s.nfc().collect();
    let folded = mapped(&normalized, FOLD);
    words(&folded).join(if raw { "" } else { " " })
}
pub(crate) fn vowel(s: &str) -> bool {
    s.chars().count() == 1 && has_vowel(s)
}
pub(crate) fn has_vowel(s: &str) -> bool {
    lower(s).chars().any(|c| "aeiouy".contains(c))
}
pub(crate) fn taggable(c: char) -> bool {
    "aeiouydAEIOUYD".contains(c)
}
pub(crate) fn valid(c: char) -> Vec<usize> {
    if !taggable(c) {
        return vec![0];
    }
    let low = c.to_ascii_lowercase();
    if low == 'd' {
        return vec![0, 24];
    }
    let mods: &[usize] = match low {
        'a' => &[0, 1, 2],
        'e' => &[0, 2],
        'o' => &[0, 2, 3],
        'u' => &[0, 3],
        _ => &[0],
    };
    mods.iter()
        .flat_map(|m| (0..6).map(move |t| m * 6 + t))
        .collect()
}
pub(crate) fn label(c: char) -> usize {
    if "đĐ".contains(c) {
        return 24;
    }
    let marks: Vec<char> = c.to_string().nfd().skip(1).collect();
    let modifier = if marks.contains(&'\u{0306}') {
        1
    } else if marks.contains(&'\u{0302}') {
        2
    } else if marks.contains(&'\u{031b}') {
        3
    } else {
        0
    };
    let tones = [
        '\0', '\u{0300}', '\u{0301}', '\u{0309}', '\u{0303}', '\u{0323}',
    ];
    modifier * 6
        + tones
            .iter()
            .enumerate()
            .skip(1)
            .find(|(_, t)| marks.contains(t))
            .map_or(0, |(i, _)| i)
}
pub(crate) fn apply(c: char, lab: usize) -> String {
    if !taggable(c) {
        return c.to_string();
    }
    let (mut modifier, tone) = (lab / 6, lab % 6);
    if c.eq_ignore_ascii_case(&'d') {
        return if modifier == 4 {
            String::from(if c == 'D' { "Đ" } else { "đ" })
        } else {
            c.to_string()
        };
    }
    if !valid(c).contains(&(modifier * 6)) {
        modifier = 0;
    }
    let modifiers = ['\0', '\u{0306}', '\u{0302}', '\u{031b}'];
    let tones = [
        '\0', '\u{0300}', '\u{0301}', '\u{0309}', '\u{0303}', '\u{0323}',
    ];
    let mut out = c.to_string();
    if modifier != 0 {
        out.push(modifiers[modifier]);
    }
    if tone != 0 {
        out.push(tones[tone]);
    }
    out.nfc().collect()
}
pub(crate) fn stacked(s: &str) -> bool {
    let mut tones = 0;
    for c in s.nfc() {
        if vowel(&lower(&strip(&c.to_string()))) {
            if label(c) % 6 != 0 {
                tones += 1;
            }
            if tones > 1 {
                return true;
            }
        } else {
            tones = 0;
        }
    }
    false
}
pub(crate) fn is_onset_digraph(s: &str) -> bool {
    matches!(
        s,
        "ch" | "gh" | "kh" | "ng" | "ngh" | "nh" | "ph" | "th" | "tr"
    )
}

pub(crate) fn phonemic_skeleton(word: &str) -> String {
    lower(word)
        .nfd()
        .filter(|c| !matches!(*c, '\u{0300}' | '\u{0301}' | '\u{0309}' | '\u{0303}' | '\u{0323}'))
        .nfc()
        .collect()
}

pub(crate) fn fnv1a_pair_hash(plain_u: &str, plain_v: &str) -> u32 {
    let mut h = 0x811c_9dc5_u32;
    for &b in lower(plain_u).as_bytes() {
        h ^= b as u32;
        h = h.wrapping_mul(0x0100_0193);
    }
    h ^= 0;
    h = h.wrapping_mul(0x0100_0193);
    for &b in lower(plain_v).as_bytes() {
        h ^= b as u32;
        h = h.wrapping_mul(0x0100_0193);
    }
    h
}

pub(crate) fn is_vn_consonant_only(s: &str) -> bool {
    !s.is_empty()
        && s.chars().count() <= 6
        && s.chars().all(|c| "bcdđghklmnpqrstvx".contains(c))
}

pub(crate) fn single_vowel_cluster(s: &str) -> bool {
    let mut runs = 0usize;
    let mut in_v = false;
    for ch in lower(s).chars() {
        let v = "aeiouy".contains(ch);
        if v && !in_v {
            runs += 1;
            if runs > 1 {
                return false;
            }
        }
        in_v = v;
    }
    runs == 1
}

#[allow(dead_code)]
pub(crate) fn tokenize(s: &str) -> Vec<String> {
    tokenize_opts(s, false)
}

pub(crate) fn tokenize_opts(s: &str, preserve_upper_az: bool) -> Vec<String> {
    let norm: String = s.nfc().collect();
    if !preserve_upper_az {
        let s: Vec<char> = lower(&norm).chars().collect();
        let (mut out, mut i) = (Vec::new(), 0);
        while i < s.len() {
            if decimal(s[i]) {
                while i < s.len() && decimal(s[i]) {
                    i += 1;
                }
                out.push("<num>".to_string());
            } else if alnum(s[i]) {
                let start = i;
                i += 1;
                while i < s.len() && alnum(s[i]) && !decimal(s[i]) {
                    i += 1;
                }
                out.push(if digit(s[start]) {
                    "<num>".to_string()
                } else {
                    s[start..i].iter().collect()
                });
            } else {
                if !space(s[i]) && s[i] != '_' {
                    out.push(s[i].to_string());
                }
                i += 1;
            }
        }
        return out;
    }

    let s: Vec<char> = norm.chars().collect();
    let (mut out, mut i) = (Vec::new(), 0);
    let mut prev_multi_alpha = false;
    while i < s.len() {
        if decimal(s[i]) {
            while i < s.len() && decimal(s[i]) {
                i += 1;
            }
            out.push("<num>".to_string());
            prev_multi_alpha = false;
        } else if alnum(s[i]) {
            let start = i;
            i += 1;
            while i < s.len() && alnum(s[i]) && !decimal(s[i]) {
                i += 1;
            }
            if digit(s[start]) {
                out.push("<num>".to_string());
                prev_multi_alpha = false;
            } else if i - start == 1 && s[start].is_ascii_alphabetic() {
                let ch = s[start];
                if ch.is_ascii_uppercase() && prev_multi_alpha {
                    out.push(ch.to_string());
                } else {
                    out.push(ch.to_ascii_lowercase().to_string());
                }
                prev_multi_alpha = false;
            } else {
                let raw_tok: String = s[start..i].iter().collect();
                let low = lower(&raw_tok);
                prev_multi_alpha = low.chars().count() >= 2 && low.chars().all(alpha);
                out.push(low);
            }
        } else {
            if !space(s[i]) && s[i] != '_' {
                out.push(lower(&s[i].to_string()));
                prev_multi_alpha = false;
            }
            i += 1;
        }
    }
    out
}

const STRICT_INITIALS: &[&str] = &[
    "", "b", "c", "ch", "d", "đ", "g", "gh", "gi", "h", "k", "kh", "l", "m", "n", "ng", "ngh",
    "nh", "p", "ph", "qu", "r", "s", "t", "th", "tr", "v", "x",
];

const EXTENDED_INITIALS: &[&str] = &[
    "", "b", "c", "ch", "d", "đ", "g", "gh", "gi", "h", "k", "kh", "l", "m", "n", "ng", "ngh",
    "nh", "p", "ph", "qu", "r", "s", "t", "th", "tr", "v", "x", "z", "dz", "hm", "mn", "hr",
    "st", "br", "bl", "cr", "cl", "dr", "dl", "đr", "đl", "gr", "gl", "kr", "kl", "pr", "pl",
    "sr", "sl", "tl",
];

fn rhyme_allows(nuc: &str, fin: &str) -> bool {
    let allowed: &[&str] = match nuc {
        "a" | "oa" => &["", "c", "ch", "m", "n", "ng", "nh", "p", "t"],
        "ă" => &["c", "k", "m", "n", "ng", "p", "t"],
        "â" => &["c", "m", "n", "ng", "p", "t"],
        "e" | "o" | "ô" | "u" | "ư" => &["", "c", "m", "n", "ng", "p", "t"],
        "ê" | "i" => &["", "ch", "m", "n", "nh", "p", "t"],
        "ơ" => &["", "m", "n", "p", "t"],
        "y" | "ai" | "ao" | "au" | "ay" | "âu" | "ây" | "eo" | "êu" | "ia" | "iu" | "oi"
        | "ôi" | "ơi" | "ua" | "ui" | "uơ" | "uơi" | "ưa" | "ưi" | "ưu" | "iêu" | "yêu" | "oai"
        | "oao" | "oay" | "oeo" | "uay" | "uây" | "uêu" | "uôi" | "uya" | "uyu" | "ươi"
        | "ươu" => &[""],
        "iê" | "uô" | "ươ" | "oă" => &["c", "m", "n", "ng", "p", "t"],
        "yê" => &["m", "n", "ng", "t"],
        "oe" => &["", "c", "n", "ng", "p", "t"],
        "oo" => &["c", "ng"],
        "uâ" => &["n", "ng", "t"],
        "uê" => &["", "ch", "n", "nh", "p", "t"],
        "uy" => &["", "c", "ch", "m", "n", "nh", "p", "t"],
        "uyê" => &["n", "t"],
        _ => return false,
    };
    allowed.contains(&fin)
}

fn ascii_rhyme_allows(pnuc: &str, fin: &str) -> bool {
    let allowed: &[&str] = match pnuc {
        "a" => &["", "c", "ch", "k", "m", "n", "ng", "nh", "p", "t"],
        "e" => &["", "c", "ch", "m", "n", "ng", "nh", "p", "t"],
        "i" => &["", "ch", "m", "n", "nh", "p", "t"],
        "o" | "u" | "uo" => &["", "c", "m", "n", "ng", "p", "t"],
        "y" | "ai" | "ao" | "au" | "ay" | "eo" | "eu" | "ia" | "iu" | "oi" | "ui" | "uu"
        | "ieu" | "yeu" | "oai" | "oao" | "oay" | "oeo" | "uay" | "ueu" | "uoi" | "uya" | "uyu"
        | "uou" => &[""],
        "ua" => &["", "n", "ng", "t"],
        "ie" => &["c", "m", "n", "ng", "p", "t"],
        "ye" => &["m", "n", "ng", "t"],
        "oa" => &["", "c", "ch", "m", "n", "ng", "nh", "p", "t"],
        "oe" => &["", "c", "n", "ng", "p", "t"],
        "oo" => &["c", "ng"],
        "ue" => &["", "ch", "n", "nh", "p", "t"],
        "uy" => &["", "c", "ch", "m", "n", "nh", "p", "t"],
        "uye" => &["n", "t"],
        _ => return false,
    };
    allowed.contains(&fin)
}

pub(crate) fn strict_vn_ascii(word: &str) -> bool {
    if word.is_empty() || word.len() > 7 || !word.bytes().all(|b| b.is_ascii_alphabetic()) {
        return false;
    }
    let w = word.to_ascii_lowercase();
    let bytes = w.as_bytes();
    let n = bytes.len();
    let is_v = |b: u8| matches!(b, b'a' | b'e' | b'i' | b'o' | b'u' | b'y');
    let mut i = 0;
    while i < n && !is_v(bytes[i]) {
        i += 1;
    }
    if i == n {
        return false;
    }
    let mut initial_end = i;
    if i == 1 {
        if bytes[0] == b'q' && bytes[1] == b'u' {
            initial_end = 2;
        } else if bytes[0] == b'g' && bytes[1] == b'i' && i + 1 < n && is_v(bytes[i + 1]) {
            initial_end = 2;
        }
    }
    let mut initial = &w[..initial_end];
    if !STRICT_INITIALS.contains(&initial) || initial == "đ" {
        return false;
    }
    let mut j = initial_end;
    while j < n && is_v(bytes[j]) {
        j += 1;
    }
    if j == initial_end || bytes[j..].iter().any(|&b| is_v(b)) {
        return false;
    }
    let vowels = &w[initial_end..j];
    let fin = &w[j..];
    let mut readings = vec![vowels.to_string()];
    if initial == "gi" {
        readings.push(format!("i{vowels}"));
    } else if initial == "g" && w.starts_with("gi") && vowels.len() == 1 {
        initial = "gi";
    } else if initial == "qu" && vowels == "y" {
        readings.push("uy".to_string());
    }
    for nuc in &readings {
        if ascii_rhyme_allows(nuc, fin) {
            let first_v = nuc.as_bytes()[0];
            let front = matches!(first_v, b'e' | b'i' | b'y');
            if matches!(initial, "gh" | "ngh") && !matches!(first_v, b'e' | b'i') {
                continue;
            }
            if initial == "k" && !front {
                continue;
            }
            if matches!(initial, "c" | "g" | "ng") && front {
                continue;
            }
            return true;
        }
    }
    false
}

fn initial_fits(initial: &str, nuc: &str) -> bool {
    let Some(first_ch) = nuc.chars().next() else {
        return false;
    };
    let plain_first = strip(&first_ch.to_string());
    let front = matches!(plain_first.as_str(), "e" | "i" | "y");
    if matches!(initial, "gh" | "ngh") {
        return matches!(plain_first.as_str(), "e" | "i");
    }
    if matches!(initial, "c" | "g" | "ng") {
        return !front;
    }
    if nuc.starts_with("iê") && initial.is_empty() {
        return false;
    }
    if nuc.starts_with("yê") && !matches!(initial, "" | "qu") {
        return false;
    }
    true
}

pub(crate) fn valid_syllable(word: &str) -> bool {
    if word.is_empty() {
        return false;
    }
    let w = lower(&word.nfc().collect::<String>());
    if w.chars().count() > 24 {
        return false;
    }
    let plain = strip(&w);
    let w_chars: Vec<char> = w.chars().collect();
    let p_chars: Vec<char> = plain.chars().collect();
    if w_chars.len() != p_chars.len() || !p_chars.iter().all(|c| c.is_ascii_lowercase()) {
        return false;
    }
    for (&wc, &pc) in w_chars.iter().zip(&p_chars) {
        if apply(pc, label(wc)) != wc.to_string() {
            return false;
        }
    }
    if !p_chars.iter().any(|c| "aeiouy".contains(*c)) {
        return is_vn_consonant_only(&w);
    }
    if w == plain {
        if !plain.bytes().any(|b| matches!(b, b'a' | b'e' | b'i' | b'o' | b'u')) {
            if let Some(yi) = plain.find('y') {
                let init = &plain[..yi];
                if init.len() >= 2
                    && !EXTENDED_INITIALS.contains(&init)
                    && !(init.starts_with('s') || init.ends_with(['l', 'r', 'h']))
                {
                    return false;
                }
            }
        }
        return true;
    }
    if w_chars[1..].contains(&'đ') {
        return false;
    }
    let is_v = |c: char| "aeiouy".contains(c);
    let n = w_chars.len();
    let mut i = 0;
    while i < n && !is_v(p_chars[i]) {
        i += 1;
    }
    if i == n {
        return false;
    }
    let mut initial_end = i;
    if i == 1 {
        if w_chars[0] == 'q' && w_chars[1] == 'u' {
            initial_end = 2;
        } else if w_chars[0] == 'g' && w_chars[1] == 'i' && i + 1 < n && is_v(p_chars[i + 1]) {
            initial_end = 2;
        }
    }
    let mut j = initial_end;
    while j < n && is_v(p_chars[j]) {
        j += 1;
    }
    if j == initial_end || p_chars[j..].iter().any(|&c| is_v(c)) {
        return false;
    }
    let mut initial: String = w_chars[..initial_end].iter().collect();
    if !EXTENDED_INITIALS.contains(&initial.as_str()) {
        return false;
    }
    let vowels = &w_chars[initial_end..j];
    let v_plain = &p_chars[initial_end..j];
    let fin_chars = &w_chars[j..];
    let fin_plain: String = p_chars[j..].iter().collect();
    let fin: String = fin_chars.iter().collect();
    if fin != fin_plain {
        return false;
    }
    let tones: Vec<(usize, usize)> = vowels
        .iter()
        .enumerate()
        .filter_map(|(idx, &c)| {
            let t = label(c) % 6;
            (t > 0).then_some((idx, t))
        })
        .collect();
    if tones.len() > 1 {
        return false;
    }
    let (tone_idx, tone) = tones.first().copied().unwrap_or((0, 0));
    if matches!(fin.as_str(), "c" | "ch" | "k" | "p" | "t") && !matches!(tone, 2 | 5) {
        return false;
    }
    let nucleus: String = vowels
        .iter()
        .zip(v_plain)
        .map(|(&vc, &pc)| apply(pc, (label(vc) / 6) * 6))
        .collect();
    if tone > 0 && vowels.len() >= 2 {
        let mod_pos: Vec<usize> = vowels
            .iter()
            .enumerate()
            .filter_map(|(idx, &c)| (1..=3).contains(&(label(c) / 6)).then_some(idx))
            .collect();
        if let Some(&last_mod) = mod_pos.last() {
            if tone_idx != last_mod {
                return false;
            }
        } else if vowels.len() == 3 || !fin.is_empty() {
            if tone_idx != 1 {
                return false;
            }
        } else if matches!(nucleus.as_str(), "oa" | "oe" | "uy") {
            if tone_idx > 1 {
                return false;
            }
        } else if tone_idx != 0 {
            return false;
        }
    }
    let mut readings = vec![nucleus.clone()];
    if initial == "gi" {
        readings.push(format!("i{nucleus}"));
    } else if initial == "g" && plain.starts_with("gi") && vowels.len() == 1 {
        initial = "gi".to_string();
    } else if initial == "qu" && nucleus == "y" {
        readings.push("uy".to_string());
    }
    readings
        .iter()
        .any(|nuc| rhyme_allows(nuc, &fin) && initial_fits(&initial, nuc))
}

pub(crate) fn is_admissible_token(w: &str) -> bool {
    if w.is_empty() || w.chars().any(|c| c.is_whitespace() || space(c)) {
        return false;
    }
    let nfc_w: String = w.nfc().collect();
    if w != nfc_w || lower(&nfc_w) != w {
        return false;
    }
    let w_chars: Vec<char> = w.chars().collect();
    let len = w_chars.len();
    if !(1..=24).contains(&len) {
        return false;
    }
    let plain = strip(w);
    let p_chars: Vec<char> = plain.chars().collect();
    if p_chars.len() != len || !p_chars.iter().all(|c| c.is_ascii_lowercase()) {
        return false;
    }
    for (&wc, &pc) in w_chars.iter().zip(&p_chars) {
        if apply(pc, label(wc)) != wc.to_string() {
            return false;
        }
    }
    let mut prev = '\0';
    let mut run = 0usize;
    let mut has_v = false;
    for &pc in &p_chars {
        if pc == prev {
            run += 1;
            if run > 3 {
                return false;
            }
        } else {
            prev = pc;
            run = 1;
        }
        if matches!(pc, 'a' | 'e' | 'i' | 'o' | 'u' | 'y') {
            has_v = true;
        }
    }
    len <= 7 || has_v
}

#[cfg(test)]
mod continual_text_tests {
    use super::*;

    #[test]
    fn admissible_token_contract_matches_master_spec() {
        for ok in [
            "a",
            "t",
            "dc",
            "ntn",
            "wfh",
            "jztr",
            "check",
            "var",
            "vibe",
            "deadline",
            "overthinking",
            "internationalization",
            "việt",
            "đường",
            "cổng",
            "aaab",
        ] {
            assert!(is_admissible_token(ok), "expected admissible: {ok:?}");
        }
        for bad in [
            "",
            "Vi",
            "viê\u{0323}t",
            "a b",
            "abcdefghijklmnopqrstuvwxy",
            "aaaa",
            "zzzz",
            "ghpxkpqrstvw",
            "ñ",
            "î",
            "ü",
            "a-b",
            "0912345678",
            "abc@x.com",
            "ghp_x8kp9",
        ] {
            assert!(!is_admissible_token(bad), "expected inadmissible: {bad:?}");
        }
    }
}
