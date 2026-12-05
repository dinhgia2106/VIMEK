//! Which typed tokens may be counted (`docs/data-sharing.md`, "Tokens").

use crate::{MAX_INPUT_CHARS, MAX_TOKEN_CHARS};
use unicode_normalization::UnicodeNormalization;

/// Trailing characters removed before a token is checked. Sentence punctuation also ends the
/// n-gram chain after the token.
const SENTENCE_END: &[char] = &['.', ',', ';', ':', '!', '?', '…'];
const CLOSING: &[char] = &[')', ']', '}', '"', '\'', '”', '’', '»'];
/// Leading characters removed before a token is checked; they end the chain before it.
const OPENING: &[char] = &['(', '[', '{', '"', '\'', '“', '‘', '«'];

/// Maximum words permitted in a phrase field (`choice`, `committed`, `rejected`, `ctx`).
pub const MAX_PHRASE_WORDS: usize = 8;

/// A token as it appeared on screen, after cleaning.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cleaned {
    /// The lowercased NFC token, or `None` when it must be dropped (and break the chain).
    pub token: Option<String>,
    /// An opening bracket or quote preceded it: the chain breaks before the token.
    pub breaks_before: bool,
    /// Sentence punctuation followed it: the chain breaks after the token.
    pub breaks_after: bool,
}

/// Strips Vietnamese vowel/tone diacritics and maps `đ`/`Đ` to `d`/`D`.
pub fn strip_diacritics(s: &str) -> String {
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

fn label_of(c: char) -> usize {
    if matches!(c, 'đ' | 'Đ') {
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

fn apply_label(base: char, lab: usize) -> Option<char> {
    if !matches!(base, 'a' | 'e' | 'i' | 'o' | 'u' | 'y' | 'd') {
        return (lab == 0).then_some(base);
    }
    let (modifier, tone) = (lab / 6, lab % 6);
    if base == 'd' {
        return match (modifier, tone) {
            (0, 0) => Some('d'),
            (4, 0) => Some('đ'),
            _ => None,
        };
    }
    let allowed_mods: &[usize] = match base {
        'a' => &[0, 1, 2],
        'e' => &[0, 2],
        'o' => &[0, 2, 3],
        'u' => &[0, 3],
        'i' | 'y' => &[0],
        _ => return None,
    };
    if !allowed_mods.contains(&modifier) || tone >= 6 {
        return None;
    }
    let modifiers = ['\0', '\u{0306}', '\u{0302}', '\u{031b}'];
    let tones = [
        '\0', '\u{0300}', '\u{0301}', '\u{0309}', '\u{0303}', '\u{0323}',
    ];
    let mut s = base.to_string();
    if modifier != 0 {
        s.push(modifiers[modifier]);
    }
    if tone != 0 {
        s.push(tones[tone]);
    }
    let mut nfc = s.nfc();
    let ch = nfc.next()?;
    nfc.next().is_none().then_some(ch)
}

/// Shared cross-department token purity predicate (`is_admissible_token`).
///
/// Requires `w` to already be Unicode NFC normalized and lowercased (`w == lower(nfc(w))`),
/// containing no whitespace, `1..=24` characters, lossless under the 30-label Vietnamese
/// orthographic round-trip over ASCII `'a'..='z'`, with at most 3 identical consecutive
/// stripped characters and either `len <= 7` or at least one vowel in `{'a','e','i','o','u','y'}`.
pub fn is_admissible_token(w: &str) -> bool {
    if w.is_empty() || w.chars().any(char::is_whitespace) {
        return false;
    }
    let nfc_w: String = w.nfc().collect();
    if w != nfc_w || nfc_w.to_lowercase() != w {
        return false;
    }
    let w_chars: Vec<char> = w.chars().collect();
    let len = w_chars.len();
    if !(1..=MAX_TOKEN_CHARS).contains(&len) {
        return false;
    }
    let plain = strip_diacritics(w);
    let p_chars: Vec<char> = plain.chars().collect();
    if p_chars.len() != len || !p_chars.iter().all(|c| c.is_ascii_lowercase()) {
        return false;
    }
    for (&wc, &pc) in w_chars.iter().zip(&p_chars) {
        if apply_label(pc, label_of(wc)) != Some(wc) {
            return false;
        }
    }
    let mut prev = '\0';
    let mut run = 0usize;
    let mut has_vowel = false;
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
            has_vowel = true;
        }
    }
    len <= 7 || has_vowel
}

/// Cleans one whitespace-delimited token: strips opening brackets and quotes, trailing sentence
/// punctuation and closing brackets and quotes, normalizes to NFC lowercase, and keeps it only
/// when [`is_admissible_token`] holds.
pub fn clean_token(raw: &str) -> Cleaned {
    let start = raw.trim_start_matches(OPENING);
    let breaks_before = start.len() != raw.len();
    let mut breaks_after = false;
    let mut end = start;
    loop {
        let trimmed = end.trim_end_matches(CLOSING);
        let stripped = trimmed.trim_end_matches(SENTENCE_END);
        if stripped.len() != trimmed.len() {
            breaks_after = true;
        }
        if stripped.len() == end.len() {
            break;
        }
        end = stripped;
    }
    if end.is_empty() || end.chars().any(char::is_whitespace) {
        return Cleaned { token: None, breaks_before, breaks_after };
    }
    let norm: String = end.nfc().collect::<String>().to_lowercase().nfc().collect();
    let token = is_admissible_token(&norm).then_some(norm);
    Cleaned { token, breaks_before, breaks_after }
}

/// A Latin letter (Vietnamese included), in any case.
pub fn is_latin_letter(c: char) -> bool {
    c.is_alphabetic()
        && matches!(
            c as u32,
            0x41..=0x5A | 0x61..=0x7A | 0xC0..=0xD6 | 0xD8..=0xF6 | 0xF8..=0x24F | 0x1E00..=0x1EFF
        )
}

/// True when `text` is 1 to 8 admissible NFC lowercase tokens separated by single spaces.
pub fn is_phrase(text: &str) -> bool {
    if text.is_empty() {
        return false;
    }
    let mut words = 0usize;
    text.split(' ').all(|w| {
        words += 1;
        words <= MAX_PHRASE_WORDS && is_admissible_token(w)
    })
}

/// True when `input` matches Schema 2 `overrides[].input` (`/^[a-z]{1,24}( [a-z]{1,24}){0,7}$/`, `<= 48` chars).
pub fn is_override_input(input: &str) -> bool {
    if input.is_empty() || input.chars().count() > MAX_INPUT_CHARS {
        return false;
    }
    let mut words = 0usize;
    input.split(' ').all(|w| {
        words += 1;
        words <= MAX_PHRASE_WORDS
            && (1..=MAX_TOKEN_CHARS).contains(&w.len())
            && w.bytes().all(|b| b.is_ascii_lowercase())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tok(s: &str) -> Option<String> {
        clean_token(s).token
    }

    #[test]
    fn keeps_admissible_tokens_only() {
        assert_eq!(tok("Việt"), Some("việt".into()));
        assert_eq!(tok("VIE\u{0302}\u{0323}T"), Some("việt".into()));
        assert_eq!(tok("t"), Some("t".into()));
        assert_eq!(tok("đi."), Some("đi".into()));
        assert_eq!(tok("(chưa?)"), Some("chưa".into()));
        assert_eq!(tok("wfh"), Some("wfh".into()));
        assert_eq!(tok("jztr"), Some("jztr".into()));
        assert_eq!(tok("internationalization"), Some("internationalization".into()));
        assert_eq!(tok("abcdefghijklmnopqrstuvwx"), Some("abcdefghijklmnopqrstuvwx".into()));
        assert_eq!(tok("abcdefghijklmnopqrstuvwxy"), None);
        assert_eq!(tok("aaaa"), None);
        assert_eq!(tok("zzzz"), None);
        assert_eq!(tok("ghpxkpqrstvw"), None);
        assert_eq!(tok("abc@x.com"), None);
        assert_eq!(tok("0912345678"), None);
        assert_eq!(tok("https://a.b"), None);
        assert_eq!(tok("ghp_x8Kp9"), None);
        assert_eq!(tok("a-b"), None);
        assert_eq!(tok("A1b2"), None);
        assert_eq!(tok("..."), None);
        assert_eq!(tok("中"), None);
        assert_eq!(tok("Привет"), None);
        assert_eq!(tok("ñ"), None);
        assert_eq!(tok("ĐƯỜNG"), Some("đường".into()));
    }

    #[test]
    fn chain_breaks() {
        let c = clean_token("(xin");
        assert!(c.breaks_before && !c.breaks_after);
        let c = clean_token("chào!");
        assert!(!c.breaks_before && c.breaks_after);
        let c = clean_token("nhé\")");
        assert!(!c.breaks_after);
        let c = clean_token("nhé.\"");
        assert!(c.breaks_after);
    }

    #[test]
    fn phrases() {
        assert!(is_phrase("đi ăn chưa"));
        assert!(!is_phrase("Đi"));
        assert!(!is_phrase("đi  ăn"));
        assert!(!is_phrase(""));
        assert!(!is_phrase("a b c d e f g h i"));
    }
}
