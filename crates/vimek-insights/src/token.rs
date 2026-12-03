//! Which typed tokens may be counted (`docs/data-sharing.md`, "Tokens").

use crate::MAX_TOKEN_CHARS;

/// Trailing characters removed before a token is checked. Sentence punctuation also ends the
/// n-gram chain after the token.
const SENTENCE_END: &[char] = &['.', ',', ';', ':', '!', '?', '…'];
const CLOSING: &[char] = &[')', ']', '}', '"', '\'', '”', '’', '»'];
/// Leading characters removed before a token is checked; they end the chain before it.
const OPENING: &[char] = &['(', '[', '{', '"', '\'', '“', '‘', '«'];

/// A token as it appeared on screen, after cleaning.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cleaned {
    /// The lowercased token, or `None` when it must be dropped (and break the chain).
    pub token: Option<String>,
    /// An opening bracket or quote preceded it: the chain breaks before the token.
    pub breaks_before: bool,
    /// Sentence punctuation followed it: the chain breaks after the token.
    pub breaks_after: bool,
}

/// Cleans one whitespace-delimited token: strips opening brackets and quotes, trailing sentence
/// punctuation and closing brackets and quotes, then keeps it only if 1 to 16 letters remain.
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
    let n = end.chars().count();
    let lower = end.to_lowercase();
    let token = (n >= 1 && n <= MAX_TOKEN_CHARS && lower.chars().count() == n && lower.chars().all(is_word_char)).then_some(lower);
    Cleaned { token, breaks_before, breaks_after }
}

/// A Latin letter (Vietnamese included), in any case.
pub fn is_latin_letter(c: char) -> bool {
    c.is_alphabetic() && matches!(c as u32, 0x41..=0x5A | 0x61..=0x7A | 0xC0..=0xD6 | 0xD8..=0xF6 | 0xF8..=0x24F | 0x1E00..=0x1EFF)
}

/// A character a token may hold once lowercased: a lowercase Latin letter. Letters of other scripts
/// (often without case) never reach a batch, whose text fields allow lowercase letters only.
fn is_word_char(c: char) -> bool {
    is_latin_letter(c) && c.is_lowercase()
}

/// True when `text` is one or more valid tokens separated by single spaces, as sent in a batch.
pub fn is_phrase(text: &str) -> bool {
    !text.is_empty() && text.split(' ').all(|w| w.chars().count() <= MAX_TOKEN_CHARS && !w.is_empty() && w.chars().all(is_word_char))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tok(s: &str) -> Option<String> {
        clean_token(s).token
    }

    #[test]
    fn keeps_letters_only() {
        assert_eq!(tok("Việt"), Some("việt".into()));
        assert_eq!(tok("t"), Some("t".into()));
        assert_eq!(tok("đi."), Some("đi".into()));
        assert_eq!(tok("(chưa?)"), Some("chưa".into()));
        assert_eq!(tok("abc@x.com"), None);
        assert_eq!(tok("0912345678"), None);
        assert_eq!(tok("https://a.b"), None);
        assert_eq!(tok("A1b2"), None);
        assert_eq!(tok("..."), None);
        assert_eq!(tok("abcdefghijklmnopq"), None);
        assert_eq!(tok("abcdefghijklmnop"), Some("abcdefghijklmnop".into()));
        assert_eq!(tok("中"), None);
        assert_eq!(tok("Привет"), None);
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
    }
}
