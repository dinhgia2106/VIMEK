//! Converting text between character sets, with optional case changes and mark removal.

use crate::charset::{decode, encode};
use crate::letter::{decompose, lower, upper, Mark, Parts, Tone};
use crate::Charset;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Case {
    #[default]
    Keep,
    Upper,
    Lower,
    /// First letter of each sentence uppercase, the rest lowercase.
    Sentence,
    /// First letter of each word uppercase, the rest lowercase.
    Words,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ConvertOptions {
    pub case: Case,
    pub strip_marks: bool,
}

pub fn convert(text: &str, from: Charset, to: Charset, options: &ConvertOptions) -> String {
    let mut unicode = decode(text, from);
    if options.strip_marks {
        unicode = strip_marks(&unicode);
    }
    unicode = change_case(&unicode, options.case);
    encode(&unicode, to)
}

/// Removes tones and marks: `Tiếng Việt` → `Tieng Viet`, `đ` → `d`.
pub fn strip_marks(text: &str) -> String {
    text.chars()
        .map(|c| match decompose(c) {
            Some(p) => Parts { mark: Mark::None, tone: Tone::None, ..p }.compose(),
            None => c,
        })
        .collect()
}

pub fn change_case(text: &str, case: Case) -> String {
    match case {
        Case::Keep => text.to_string(),
        Case::Upper => text.chars().map(upper).collect(),
        Case::Lower => text.chars().map(lower).collect(),
        Case::Sentence => {
            let mut out = String::with_capacity(text.len());
            let mut start = true;
            for c in text.chars() {
                if c.is_alphabetic() {
                    out.push(if start { upper(c) } else { lower(c) });
                    start = false;
                } else {
                    out.push(c);
                    if matches!(c, '.' | '!' | '?' | '\n') {
                        start = true;
                    }
                }
            }
            out
        }
        Case::Words => {
            let mut out = String::with_capacity(text.len());
            let mut start = true;
            for c in text.chars() {
                if c.is_alphabetic() {
                    out.push(if start { upper(c) } else { lower(c) });
                    start = false;
                } else {
                    out.push(c);
                    start = c.is_whitespace() || matches!(c, '-' | '(' | '"' | '\'' | '/');
                }
            }
            out
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conversions() {
        let o = ConvertOptions::default();
        assert_eq!(convert("tiếng Việt", Charset::Unicode, Charset::Tcvn3, &o), "ti\u{D5}ng Vi\u{D6}t");
        assert_eq!(convert("ti\u{D5}ng Vi\u{D6}t", Charset::Tcvn3, Charset::Unicode, &o), "tiếng Việt");
        let strip = ConvertOptions { strip_marks: true, case: Case::Upper };
        assert_eq!(convert("Đường phố", Charset::Unicode, Charset::Unicode, &strip), "DUONG PHO");
        let words = ConvertOptions { case: Case::Words, strip_marks: false };
        assert_eq!(convert("hà NỘI", Charset::Unicode, Charset::Unicode, &words), "Hà Nội");
        let sentence = ConvertOptions { case: Case::Sentence, strip_marks: false };
        assert_eq!(change_case("xin CHÀO. tạm biệt", sentence.case), "Xin chào. Tạm biệt");
    }
}
