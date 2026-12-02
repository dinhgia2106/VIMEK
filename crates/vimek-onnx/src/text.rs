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
const NOUNS: &[&str] = &[
    "cổng", "nhà", "khu", "tòa", "lớp", "bảng", "hạng", "khối", "phòng", "tầng", "lô", "tổ", "nhóm",
];
pub(crate) fn tokenize(s: &str, designators: bool, previous: Option<&str>) -> Vec<String> {
    let s: Vec<char> = lower(&s.nfc().collect::<String>()).chars().collect();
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
    if designators {
        let original = out.clone();
        for (i, tok) in original.iter().enumerate() {
            let prev = if i > 0 {
                Some(original[i - 1].as_str())
            } else {
                previous
            };
            if tok.len() == 1
                && tok.as_bytes()[0].is_ascii_lowercase()
                && prev.is_some_and(|p| NOUNS.contains(&p))
            {
                out[i] = "<letter>".to_string();
            }
        }
    }
    out
}
