//! Character sets VIMEK types and converts: Unicode, Unicode combining, CP1258, TCVN3 (VN3),
//! VNI Windows and VIQR.
//!
//! Legacy byte charsets are exchanged as the characters Windows-1252 gives their bytes: that is
//! what an application using a TCVN3 or VNI font receives when it is sent those characters.

use crate::letter::{decompose, lower, upper, Mark, Parts, Tone};
use crate::Charset;
use std::collections::HashMap;
use std::sync::OnceLock;

/// Windows-1252 characters for bytes 0x80-0x9F; other bytes map to the same code point.
const CP1252_HIGH: [char; 32] = [
    '\u{20AC}', '\u{81}', '\u{201A}', '\u{192}', '\u{201E}', '\u{2026}', '\u{2020}', '\u{2021}', '\u{2C6}', '\u{2030}',
    '\u{160}', '\u{2039}', '\u{152}', '\u{8D}', '\u{17D}', '\u{8F}', '\u{90}', '\u{2018}', '\u{2019}', '\u{201C}',
    '\u{201D}', '\u{2022}', '\u{2013}', '\u{2014}', '\u{2DC}', '\u{2122}', '\u{161}', '\u{203A}', '\u{153}', '\u{9D}',
    '\u{17E}', '\u{178}',
];

fn byte_char(b: u8) -> char {
    if (0x80..0xA0).contains(&b) {
        CP1252_HIGH[(b - 0x80) as usize]
    } else {
        b as char
    }
}

pub(crate) fn cp1252_byte(c: char) -> Option<u8> {
    let code = c as u32;
    if code < 0x80 || (0xA0..=0xFF).contains(&code) {
        return Some(c as u8);
    }
    CP1252_HIGH.iter().position(|&x| x == c).map(|i| 0x80 + i as u8)
}

pub(crate) fn is_cp1252_char(c: char) -> bool {
    cp1252_byte(c).is_some()
}

pub(crate) fn cp1252_decode(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| byte_char(b)).collect()
}

pub(crate) fn cp1252_encode_lossy(text: &str) -> Vec<u8> {
    text.chars().map(|c| cp1252_byte(c).unwrap_or(b'?')).collect()
}

pub(crate) fn cp1258_char(b: u8) -> char {
    if (0x80..0xA0).contains(&b) {
        return match b {
            0x81 | 0x8A | 0x8D | 0x8E | 0x8F | 0x90 | 0x9A | 0x9D | 0x9E => '\u{FFFD}',
            _ => CP1252_HIGH[(b - 0x80) as usize],
        };
    }
    match b {
        0xC3 => '\u{0102}', // Ă
        0xCC => '\u{0300}', // combining grave
        0xD0 => '\u{0110}', // Đ
        0xD2 => '\u{0309}', // combining hook above
        0xD5 => '\u{01A0}', // Ơ
        0xDD => '\u{01AF}', // Ư
        0xDE => '\u{0303}', // combining tilde
        0xE3 => '\u{0103}', // ă
        0xEC => '\u{0301}', // combining acute
        0xF0 => '\u{0111}', // đ
        0xF2 => '\u{0323}', // combining dot below
        0xF5 => '\u{01A1}', // ơ
        0xFD => '\u{01B0}', // ư
        0xFE => '\u{20AB}', // ₫
        _ => b as char,
    }
}

pub(crate) fn cp1258_byte(c: char) -> Option<u8> {
    let b = match c {
        '\u{0102}' => 0xC3,
        '\u{0300}' => 0xCC,
        '\u{0110}' => 0xD0,
        '\u{0309}' => 0xD2,
        '\u{01A0}' => 0xD5,
        '\u{01AF}' => 0xDD,
        '\u{0303}' => 0xDE,
        '\u{0103}' => 0xE3,
        '\u{0301}' => 0xEC,
        '\u{0111}' => 0xF0,
        '\u{0323}' => 0xF2,
        '\u{01A1}' => 0xF5,
        '\u{01B0}' => 0xFD,
        '\u{20AB}' => 0xFE,
        _ => {
            if c == '\u{FFFD}' {
                return None;
            }
            let cand = cp1252_byte(c)?;
            if cp1258_char(cand) == c {
                cand
            } else {
                return None;
            }
        }
    };
    Some(b)
}

pub(crate) fn is_cp1258_char(c: char) -> bool {
    cp1258_byte(c).is_some()
}

pub(crate) fn cp1258_decode(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| cp1258_char(b)).collect()
}

pub(crate) fn cp1258_encode_lossy(text: &str) -> Vec<u8> {
    text.chars().map(|c| cp1258_byte(c).unwrap_or(b'?')).collect()
}

/// TCVN3 rows: base letter with mark, then bytes for the tones in `Tone` order (0 = ASCII base).
const TCVN3: [(char, Mark, [u8; 6]); 12] = [
    ('a', Mark::None, [0, 0xB8, 0xB5, 0xB6, 0xB7, 0xB9]),
    ('a', Mark::Breve, [0xA8, 0xBE, 0xBB, 0xBC, 0xBD, 0xC6]),
    ('a', Mark::Circumflex, [0xA9, 0xCA, 0xC7, 0xC8, 0xC9, 0xCB]),
    ('e', Mark::None, [0, 0xD0, 0xCC, 0xCE, 0xCF, 0xD1]),
    ('e', Mark::Circumflex, [0xAA, 0xD5, 0xD2, 0xD3, 0xD4, 0xD6]),
    ('i', Mark::None, [0, 0xDD, 0xD7, 0xD8, 0xDC, 0xDE]),
    ('o', Mark::None, [0, 0xE3, 0xDF, 0xE1, 0xE2, 0xE4]),
    ('o', Mark::Circumflex, [0xAB, 0xE8, 0xE5, 0xE6, 0xE7, 0xE9]),
    ('o', Mark::Horn, [0xAC, 0xED, 0xEA, 0xEB, 0xEC, 0xEE]),
    ('u', Mark::None, [0, 0xF3, 0xEF, 0xF1, 0xF2, 0xF4]),
    ('u', Mark::Horn, [0xAD, 0xF8, 0xF5, 0xF6, 0xF7, 0xF9]),
    ('y', Mark::None, [0, 0xFD, 0xFA, 0xFB, 0xFC, 0xFE]),
];

/// TCVN3 uppercase letters with a mark and no tone; toned capitals use the lowercase bytes.
const TCVN3_UPPER: [(char, Mark, u8); 7] = [
    ('a', Mark::Breve, 0xA1),
    ('a', Mark::Circumflex, 0xA2),
    ('e', Mark::Circumflex, 0xA3),
    ('o', Mark::Circumflex, 0xA4),
    ('o', Mark::Horn, 0xA5),
    ('u', Mark::Horn, 0xA6),
    ('d', Mark::Stroke, 0xA7),
];

fn tone_index(t: Tone) -> usize {
    t as usize
}

fn tcvn3_bytes(p: &Parts) -> Option<Vec<u8>> {
    if p.base == 'd' && p.mark == Mark::Stroke {
        return Some(vec![if p.upper { 0xA7 } else { 0xAE }]);
    }
    if p.upper && p.tone == Tone::None {
        if let Some(&(_, _, b)) = TCVN3_UPPER.iter().find(|(b, m, _)| *b == p.base && *m == p.mark) {
            return Some(vec![b]);
        }
    }
    let (_, _, row) = TCVN3.iter().find(|(b, m, _)| *b == p.base && *m == p.mark)?;
    let b = row[tone_index(p.tone)];
    Some(vec![if b == 0 {
        if p.upper {
            p.base.to_ascii_uppercase() as u8
        } else {
            p.base as u8
        }
    } else {
        b
    }])
}

/// VNI Windows accent bytes (lowercase) for a mark and tone on a, e, o, u, y.
fn vni_accent(mark: Mark, tone: Tone) -> Option<u8> {
    Some(match (mark, tone) {
        (Mark::None, Tone::None) => return None,
        (Mark::None, Tone::Acute) => 0xF9,
        (Mark::None, Tone::Grave) => 0xF8,
        (Mark::None, Tone::Hook) => 0xFB,
        (Mark::None, Tone::Tilde) => 0xF5,
        (Mark::None, Tone::Dot) => 0xEF,
        (Mark::Circumflex, Tone::None) => 0xE2,
        (Mark::Circumflex, Tone::Acute) => 0xE1,
        (Mark::Circumflex, Tone::Grave) => 0xE0,
        (Mark::Circumflex, Tone::Hook) => 0xE5,
        (Mark::Circumflex, Tone::Tilde) => 0xE3,
        (Mark::Circumflex, Tone::Dot) => 0xE4,
        (Mark::Breve, Tone::None) => 0xEA,
        (Mark::Breve, Tone::Acute) => 0xE9,
        (Mark::Breve, Tone::Grave) => 0xE8,
        (Mark::Breve, Tone::Hook) => 0xFA,
        (Mark::Breve, Tone::Tilde) => 0xFC,
        (Mark::Breve, Tone::Dot) => 0xEB,
        _ => return None,
    })
}

/// VNI uppercase bytes are the lowercase ones less 0x20.
fn vni_case(b: u8, upper: bool) -> u8 {
    if upper {
        b - 0x20
    } else {
        b
    }
}

fn vni_bytes(p: &Parts) -> Option<Vec<u8>> {
    let ascii = |c: char| if p.upper { c.to_ascii_uppercase() as u8 } else { c as u8 };
    match (p.base, p.mark) {
        ('d', Mark::Stroke) => Some(vec![vni_case(0xF1, p.upper)]),
        ('i', Mark::None) => Some(match p.tone {
            Tone::None => vec![ascii('i')],
            Tone::Acute => vec![vni_case(0xED, p.upper)],
            Tone::Grave => vec![vni_case(0xEC, p.upper)],
            Tone::Hook => vec![vni_case(0xE6, p.upper)],
            Tone::Tilde => vec![vni_case(0xF3, p.upper)],
            Tone::Dot => vec![vni_case(0xF2, p.upper)],
        }),
        ('o', Mark::Horn) | ('u', Mark::Horn) => {
            let first = vni_case(if p.base == 'o' { 0xF4 } else { 0xF6 }, p.upper);
            let mut out = vec![first];
            out.extend(vni_accent(Mark::None, p.tone).map(|b| vni_case(b, p.upper)));
            Some(out)
        }
        (base, mark) if base.is_ascii_lowercase() => {
            let mut out = vec![ascii(base)];
            out.extend(vni_accent(mark, p.tone).map(|b| vni_case(b, p.upper)));
            Some(out)
        }
        _ => None,
    }
}

fn viqr(p: &Parts) -> String {
    let mut out = String::new();
    let base = if p.upper { p.base.to_ascii_uppercase() } else { p.base };
    out.push(base);
    match p.mark {
        Mark::Circumflex => out.push('^'),
        Mark::Breve => out.push('('),
        Mark::Horn => out.push('+'),
        Mark::Stroke => out.push(if p.upper { 'D' } else { 'd' }),
        Mark::None => {}
    }
    match p.tone {
        Tone::None => {}
        Tone::Acute => out.push('\''),
        Tone::Grave => out.push('`'),
        Tone::Hook => out.push('?'),
        Tone::Tilde => out.push('~'),
        Tone::Dot => out.push('.'),
    }
    out
}

/// Canonical combining class, for ordering decomposed marks.
fn combining_class(c: char) -> u8 {
    match c {
        '\u{31B}' => 216,
        '\u{323}' => 220,
        _ => 230,
    }
}

fn is_vietnamese(p: &Parts, c: char) -> bool {
    !c.is_ascii() || p.mark != Mark::None || p.tone != Tone::None
}

/// Encodes Unicode text (precomposed or not) into `to`.
pub fn encode(text: &str, to: Charset) -> String {
    let text = compose_marks(text);
    let mut out = String::with_capacity(text.len() * 2);
    let mut prev_letter = false;
    for c in text.chars() {
        let parts = decompose(c).filter(|p| is_vietnamese(p, c));
        match (to, parts) {
            (Charset::Unicode, _) | (_, None) => {
                // A plain `dd` would read back as đ; a symbol after a letter as a mark.
                let after_d = matches!(out.chars().last(), Some('d' | 'D')) && matches!(c, 'd' | 'D');
                if to == Charset::Viqr && ((prev_letter && "'`?~.^(+\\".contains(c)) || after_d) {
                    out.push('\\');
                }
                out.push(c);
            }
            (Charset::UnicodeCombining, Some(p)) => {
                if p.base == 'd' && p.mark == Mark::Stroke {
                    out.push(c);
                } else {
                    out.push(if p.upper { p.base.to_ascii_uppercase() } else { p.base });
                    let mut marks: Vec<char> = p.mark.combining().into_iter().chain(p.tone.combining()).collect();
                    marks.sort_by_key(|&m| combining_class(m));
                    out.extend(marks);
                }
            }
            (Charset::Cp1258, Some(p)) => {
                out.push(Parts { tone: Tone::None, ..p }.compose());
                out.extend(p.tone.combining());
            }
            (Charset::Tcvn3, Some(p)) => match tcvn3_bytes(&p) {
                Some(bytes) => out.extend(bytes.into_iter().map(byte_char)),
                None => out.push(c),
            },
            (Charset::VniWindows, Some(p)) => match vni_bytes(&p) {
                Some(bytes) => out.extend(bytes.into_iter().map(byte_char)),
                None => out.push(c),
            },
            (Charset::Viqr, Some(p)) => out.push_str(&viqr(&p)),
        }
        prev_letter = c.is_alphabetic();
    }
    out
}

/// Decodes text in `from` into precomposed Unicode.
pub fn decode(text: &str, from: Charset) -> String {
    match from {
        Charset::Unicode | Charset::UnicodeCombining | Charset::Cp1258 => compose_marks(text),
        Charset::Tcvn3 => decode_table(text, tcvn3_table()),
        Charset::VniWindows => decode_table(text, vni_table()),
        Charset::Viqr => decode_viqr(text),
    }
}

type Table = (HashMap<String, char>, usize);

fn build_table(encode_letter: fn(&Parts) -> Option<Vec<u8>>, extra: &[(&[u8], char)]) -> Table {
    let mut map = HashMap::new();
    // Lowercase first: where TCVN3 writes capitals and small letters alike, decoding gives the
    // small letter.
    let letters: Vec<char> = crate::letter::all_vietnamese_letters().collect();
    for &c in letters.iter().rev() {
        let p = decompose(c).expect("letter");
        if let Some(bytes) = encode_letter(&p) {
            if bytes.len() == 1 && bytes[0] < 0x80 {
                continue; // plain ASCII letter
            }
            let key: String = bytes.into_iter().map(byte_char).collect();
            map.insert(key, c);
        }
    }
    for (bytes, c) in extra {
        let key: String = bytes.iter().map(|&b| byte_char(b)).collect();
        map.entry(key).or_insert(*c);
    }
    let longest = map.keys().map(|k| k.chars().count()).max().unwrap_or(1);
    (map, longest)
}

fn tcvn3_table() -> &'static Table {
    static TABLE: OnceLock<Table> = OnceLock::new();
    TABLE.get_or_init(|| build_table(tcvn3_bytes, &[]))
}

fn vni_table() -> &'static Table {
    static TABLE: OnceLock<Table> = OnceLock::new();
    // Older VNI fonts also write ỵ as a single byte.
    TABLE.get_or_init(|| build_table(vni_bytes, &[(&[0xEE], 'ỵ'), (&[0xCE], 'Ỵ')]))
}

fn decode_table(text: &str, (map, longest): &Table) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    let mut key = String::new();
    'outer: while i < chars.len() {
        for len in (1..=(*longest).min(chars.len() - i)).rev() {
            key.clear();
            key.extend(&chars[i..i + len]);
            if let Some(&c) = map.get(&key) {
                out.push(c);
                i += len;
                continue 'outer;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// Joins a base letter and following combining marks into one precomposed letter when one exists.
pub(crate) fn compose_marks(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        let Some(mut p) = decompose(c) else {
            out.push(c);
            continue;
        };
        while let Some(&next) = chars.peek() {
            let changed = if let Some(t) = Tone::from_combining(next) {
                (p.tone == Tone::None).then(|| Parts { tone: t, ..p })
            } else if let Some(m) = Mark::from_combining(next) {
                (p.mark == Mark::None).then(|| Parts { mark: m, ..p })
            } else {
                None
            };
            match changed {
                Some(q) if decompose(q.compose()) == Some(q) && (q.base != 'd' || q.tone == Tone::None) => {
                    p = q;
                    chars.next();
                }
                _ => break,
            }
        }
        out.push(p.compose());
    }
    out
}

fn decode_viqr(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\\' && i + 1 < chars.len() {
            out.push(chars[i + 1]);
            i += 2;
            continue;
        }
        let l = lower(c);
        if !l.is_ascii_lowercase() {
            out.push(c);
            i += 1;
            continue;
        }
        let mut p = Parts { base: l, mark: Mark::None, tone: Tone::None, upper: c.is_uppercase() };
        i += 1;
        if l == 'd' && i < chars.len() && lower(chars[i]) == 'd' {
            p.mark = Mark::Stroke;
            i += 1;
        } else if i < chars.len() {
            let mark = match chars[i] {
                '^' if matches!(l, 'a' | 'e' | 'o') => Some(Mark::Circumflex),
                '(' if l == 'a' => Some(Mark::Breve),
                '+' if matches!(l, 'o' | 'u') => Some(Mark::Horn),
                _ => None,
            };
            if let Some(m) = mark {
                p.mark = m;
                i += 1;
            }
        }
        if matches!(l, 'a' | 'e' | 'i' | 'o' | 'u' | 'y') && i < chars.len() {
            let tone = match chars[i] {
                '\'' => Some(Tone::Acute),
                '`' => Some(Tone::Grave),
                '?' => Some(Tone::Hook),
                '~' => Some(Tone::Tilde),
                '.' => Some(Tone::Dot),
                _ => None,
            };
            if let Some(t) = tone {
                p.tone = t;
                i += 1;
            }
        }
        let composed = p.compose();
        out.push(if p.upper { upper(composed) } else { composed });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::letter::all_vietnamese_letters;

    #[test]
    fn round_trips() {
        let all: String = all_vietnamese_letters().collect();
        for cs in [Charset::Unicode, Charset::UnicodeCombining, Charset::Cp1258, Charset::VniWindows, Charset::Viqr] {
            assert_eq!(decode(&encode(&all, cs), cs), all, "{cs:?}");
        }
        let lower_only: String = all_vietnamese_letters().filter(|c| !c.is_uppercase()).collect();
        assert_eq!(decode(&encode(&lower_only, Charset::Tcvn3), Charset::Tcvn3), lower_only);
    }

    #[test]
    fn known_bytes() {
        assert_eq!(encode("á", Charset::Tcvn3), "\u{B8}");
        assert_eq!(encode("đĐ", Charset::Tcvn3), "\u{AE}\u{A7}");
        assert_eq!(encode("á", Charset::VniWindows), "a\u{F9}");
        assert_eq!(encode("Ấ", Charset::VniWindows), "A\u{C1}");
        assert_eq!(encode("ơ", Charset::VniWindows), "\u{F4}");
        assert_eq!(encode("ậ", Charset::UnicodeCombining), "a\u{323}\u{302}");
        assert_eq!(encode("ậ", Charset::Cp1258), "â\u{323}");
        assert_eq!(encode("tiếng Việt", Charset::Viqr), "tie^'ng Vie^.t");
        assert_eq!(decode("tie^'ng Vie^.t", Charset::Viqr), "tiếng Việt");
        assert_eq!(encode("a?", Charset::Viqr), "a\\?");
        assert_eq!(decode(&encode("odd đi", Charset::Viqr), Charset::Viqr), "odd đi");
        assert_eq!(decode("y\u{EE}", Charset::VniWindows), "yỵ");
    }
}
