//! Converting text between character sets, with optional case changes and mark removal.

use crate::charset::{
    cp1252_byte, cp1252_decode, cp1252_encode_lossy, cp1258_byte, cp1258_char, cp1258_decode, cp1258_encode_lossy,
    decode, encode, is_cp1252_char, is_cp1258_char,
};
use crate::letter::{decompose, lower, upper, Mark, Parts, Tone};
use crate::Charset;
use std::fmt::{self, Write as _};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileError {
    InvalidEncoding,
}

impl fmt::Display for FileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FileError::InvalidEncoding => write!(f, "invalid file text encoding"),
        }
    }
}

impl std::error::Error for FileError {}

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
    let mut start = true;
    change_case_with_state(text, case, &mut start)
}

fn change_case_with_state(text: &str, case: Case, start: &mut bool) -> String {
    match case {
        Case::Keep => text.to_string(),
        Case::Upper => text.chars().map(upper).collect(),
        Case::Lower => text.chars().map(lower).collect(),
        Case::Sentence => {
            let mut out = String::with_capacity(text.len());
            for c in text.chars() {
                if c.is_alphabetic() {
                    out.push(if *start { upper(c) } else { lower(c) });
                    *start = false;
                } else {
                    out.push(c);
                    if matches!(c, '.' | '!' | '?' | '\n') {
                        *start = true;
                    }
                }
            }
            out
        }
        Case::Words => {
            let mut out = String::with_capacity(text.len());
            for c in text.chars() {
                if c.is_alphabetic() {
                    out.push(if *start { upper(c) } else { lower(c) });
                    *start = false;
                } else {
                    out.push(c);
                    *start = c.is_whitespace() || matches!(c, '-' | '(' | '"' | '\'' | '/');
                }
            }
            out
        }
    }
}

/// Decodes raw file bytes according to `from`, supporting UTF-8/UTF-16 BOMs and raw single-byte
/// legacy Vietnamese encodings.
pub fn decode_file_bytes(bytes: &[u8], from: Charset) -> Result<String, FileError> {
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return std::str::from_utf8(rest).map(|s| s.to_string()).map_err(|_| FileError::InvalidEncoding);
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        return decode_utf16_pairs(rest, true);
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        return decode_utf16_pairs(rest, false);
    }
    if bytes.contains(&0) {
        if bytes.len() >= 2 && bytes.len() % 2 == 0 {
            let pair_count = bytes.len() / 2;
            let odd_nuls = bytes.iter().skip(1).step_by(2).filter(|&&b| b == 0).count();
            if odd_nuls * 4 >= pair_count {
                return decode_utf16_pairs(bytes, true);
            }
        }
        return Err(FileError::InvalidEncoding);
    }
    match from {
        Charset::Unicode | Charset::UnicodeCombining | Charset::Viqr => {
            std::str::from_utf8(bytes).map(|s| s.to_string()).map_err(|_| FileError::InvalidEncoding)
        }
        Charset::Tcvn3 | Charset::VniWindows => match std::str::from_utf8(bytes) {
            Ok(s) if s.chars().all(is_legacy_utf8_char) => Ok(s.to_string()),
            _ => Ok(cp1252_decode(bytes)),
        },
        Charset::Cp1258 => match std::str::from_utf8(bytes) {
            Ok(s) if s.chars().all(|c| c.is_ascii() || is_cp1258_char(c) || crate::letter::decompose(c).is_some() || (c as u32) >= 0x1E00) => Ok(s.to_string()),
            _ => Ok(cp1258_decode(bytes)),
        },
    }
}

fn is_legacy_utf8_char(c: char) -> bool {
    is_cp1252_char(c)
        || crate::letter::decompose(c).is_some()
        || matches!(c as u32, 0x0300 | 0x0301 | 0x0303 | 0x0309 | 0x0323)
        || (c as u32) >= 0x1E00
}

/// Encodes converted text into raw file bytes for `to`.
pub fn encode_file_bytes(text: &str, to: Charset) -> Vec<u8> {
    match to {
        Charset::Unicode | Charset::UnicodeCombining | Charset::Viqr => text.as_bytes().to_vec(),
        Charset::Tcvn3 | Charset::VniWindows => cp1252_encode_lossy(text),
        Charset::Cp1258 => cp1258_encode_lossy(text),
    }
}

/// Converts raw file bytes from `from` to `to` (supporting both plain text and RTF documents).
pub fn convert_bytes(bytes: &[u8], from: Charset, to: Charset, options: &ConvertOptions) -> Result<Vec<u8>, FileError> {
    if let Some(rtf) = strip_rtf_bom(bytes) {
        return convert_rtf(rtf, from, to, options);
    }
    let decoded = decode_file_bytes(bytes, from)?;
    let converted = convert(&decoded, from, to, options);
    Ok(encode_file_bytes(&converted, to))
}

fn strip_rtf_bom(bytes: &[u8]) -> Option<&[u8]> {
    let trimmed = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    if trimmed.starts_with(b"{\\rtf") {
        Some(trimmed)
    } else {
        None
    }
}

fn decode_utf16_pairs(bytes: &[u8], le: bool) -> Result<String, FileError> {
    if bytes.len() % 2 != 0 {
        return Err(FileError::InvalidEncoding);
    }
    let units: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|c| if le { u16::from_le_bytes([c[0], c[1]]) } else { u16::from_be_bytes([c[0], c[1]]) })
        .collect();
    String::from_utf16(&units).map_err(|_| FileError::InvalidEncoding)
}

#[derive(Clone, Copy)]
struct RtfGroup {
    uc: usize,
    skip: bool,
}

fn rtf_decode_byte(b: u8, from: Charset) -> char {
    if from == Charset::Cp1258 {
        cp1258_char(b)
    } else {
        cp1252_decode(&[b]).chars().next().unwrap_or(b as char)
    }
}

fn rtf_hex(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn rtf_utf8_char(bytes: &[u8]) -> Option<(char, usize)> {
    let len = match bytes.first()? {
        0x00..=0x7F => 1,
        0xC2..=0xDF => 2,
        0xE0..=0xEF => 3,
        0xF0..=0xF4 => 4,
        _ => return None,
    };
    let slice = bytes.get(..len)?;
    let s = std::str::from_utf8(slice).ok()?;
    Some((s.chars().next()?, len))
}

fn rtf_flush_surrogate(pending: &mut Option<u16>, run: &mut String) {
    if pending.take().is_some() {
        run.push('\u{FFFD}');
    }
}

fn rtf_emit_unicode(out: &mut String, ch: char, uc: usize) {
    let mut buf = [0u16; 2];
    for &unit in ch.encode_utf16(&mut buf).iter() {
        let _ = write!(out, "\\u{}", unit as i16);
        if uc == 0 {
            out.push(' ');
        } else {
            for _ in 0..uc {
                out.push('?');
            }
        }
    }
}

fn rtf_flush_run(
    run: &mut String,
    out: &mut Vec<u8>,
    from: Charset,
    to: Charset,
    options: &ConvertOptions,
    uc: usize,
    case_start: &mut bool,
) {
    if run.is_empty() {
        return;
    }
    let mut unicode = decode(run, from);
    run.clear();
    if options.strip_marks {
        unicode = strip_marks(&unicode);
    }
    unicode = change_case_with_state(&unicode, options.case, case_start);
    let converted = encode(&unicode, to);
    let mut encoded = String::with_capacity(converted.len() * 2);
    for c in converted.chars() {
        match c {
            '\\' => encoded.push_str("\\\\"),
            '{' => encoded.push_str("\\{"),
            '}' => encoded.push_str("\\}"),
            '\n' | '\r' | '\t' | ' '..='~' => encoded.push(c),
            _ if matches!(to, Charset::Tcvn3 | Charset::VniWindows) => {
                if let Some(b) = cp1252_byte(c) {
                    let _ = write!(encoded, "\\'{b:02x}");
                } else {
                    rtf_emit_unicode(&mut encoded, c, uc);
                }
            }
            _ if to == Charset::Cp1258 => {
                if let Some(b) = cp1258_byte(c) {
                    let _ = write!(encoded, "\\'{b:02x}");
                } else {
                    rtf_emit_unicode(&mut encoded, c, uc);
                }
            }
            _ => rtf_emit_unicode(&mut encoded, c, uc),
        }
    }
    out.extend_from_slice(encoded.as_bytes());
}

fn is_skip_destination(name: &[u8]) -> bool {
    matches!(
        name,
        b"fonttbl"
            | b"colortbl"
            | b"stylesheet"
            | b"info"
            | b"pict"
            | b"object"
            | b"fldinst"
            | b"listtable"
            | b"listoverridetable"
            | b"revtbl"
            | b"rsidtbl"
            | b"generator"
            | b"themedata"
            | b"colorschememapping"
            | b"latentstyles"
            | b"datastore"
            | b"bkmkstart"
            | b"bkmkend"
    )
}

fn convert_rtf(bytes: &[u8], from: Charset, to: Charset, options: &ConvertOptions) -> Result<Vec<u8>, FileError> {
    let mut out = Vec::with_capacity(bytes.len() + 64);
    let mut stack = vec![RtfGroup { uc: 1, skip: false }];
    let mut run = String::new();
    let mut skip_fallback: usize = 0;
    let mut pending_hi: Option<u16> = None;
    let mut case_start = true;
    let mut i = 0usize;

    while i < bytes.len() {
        let b = bytes[i];
        let top = *stack.last().unwrap_or(&RtfGroup { uc: 1, skip: false });
        match b {
            b'{' => {
                rtf_flush_surrogate(&mut pending_hi, &mut run);
                rtf_flush_run(&mut run, &mut out, from, to, options, top.uc, &mut case_start);
                skip_fallback = 0;
                stack.push(top);
                out.push(b'{');
                i += 1;
            }
            b'}' => {
                rtf_flush_surrogate(&mut pending_hi, &mut run);
                rtf_flush_run(&mut run, &mut out, from, to, options, top.uc, &mut case_start);
                skip_fallback = 0;
                if stack.len() > 1 {
                    stack.pop();
                }
                out.push(b'}');
                i += 1;
            }
            b'\\' => match bytes.get(i + 1).copied() {
                Some(c @ (b'\\' | b'{' | b'}')) => {
                    if top.skip {
                        rtf_flush_surrogate(&mut pending_hi, &mut run);
                        out.push(b'\\');
                        out.push(c);
                    } else if skip_fallback > 0 {
                        skip_fallback -= 1;
                    } else {
                        rtf_flush_surrogate(&mut pending_hi, &mut run);
                        run.push(c as char);
                    }
                    i += 2;
                }
                Some(b'*') => {
                    rtf_flush_surrogate(&mut pending_hi, &mut run);
                    rtf_flush_run(&mut run, &mut out, from, to, options, top.uc, &mut case_start);
                    if let Some(g) = stack.last_mut() {
                        g.skip = true;
                    }
                    out.extend_from_slice(b"\\*");
                    i += 2;
                }
                Some(b'\'') => {
                    if let (Some(h), Some(l)) = (bytes.get(i + 2).and_then(|&x| rtf_hex(x)), bytes.get(i + 3).and_then(|&x| rtf_hex(x))) {
                        let byte = (h << 4) | l;
                        if top.skip {
                            rtf_flush_surrogate(&mut pending_hi, &mut run);
                            out.extend_from_slice(&bytes[i..i + 4]);
                        } else if skip_fallback > 0 {
                            skip_fallback -= 1;
                        } else {
                            rtf_flush_surrogate(&mut pending_hi, &mut run);
                            run.push(rtf_decode_byte(byte, from));
                        }
                        i += 4;
                    } else {
                        rtf_flush_surrogate(&mut pending_hi, &mut run);
                        rtf_flush_run(&mut run, &mut out, from, to, options, top.uc, &mut case_start);
                        out.push(b);
                        i += 1;
                    }
                }
                Some(c) if c.is_ascii_alphabetic() => {
                    let mut j = i + 1;
                    while j < bytes.len() && bytes[j].is_ascii_alphabetic() {
                        j += 1;
                    }
                    let name = &bytes[i + 1..j];
                    let mut k = j;
                    let param = if k < bytes.len() && (bytes[k] == b'-' || bytes[k].is_ascii_digit()) {
                        let start = k;
                        if bytes[k] == b'-' {
                            k += 1;
                        }
                        let dig_start = k;
                        while k < bytes.len() && bytes[k].is_ascii_digit() {
                            k += 1;
                        }
                        if k > dig_start {
                            std::str::from_utf8(&bytes[start..k]).ok().and_then(|s| s.parse::<i32>().ok())
                        } else {
                            k = start;
                            None
                        }
                    } else {
                        None
                    };
                    if k < bytes.len() && bytes[k] == b' ' {
                        k += 1;
                    }
                    let raw_ctrl = &bytes[i..k];
                    if name == b"u" {
                        if let Some(val) = param {
                            if top.skip {
                                out.extend_from_slice(raw_ctrl);
                            } else {
                                let u = val as i16 as u16;
                                if (0xD800..=0xDBFF).contains(&u) {
                                    rtf_flush_surrogate(&mut pending_hi, &mut run);
                                    pending_hi = Some(u);
                                } else if (0xDC00..=0xDFFF).contains(&u) {
                                    if let Some(hi) = pending_hi.take() {
                                        let cp = 0x10000 + (u32::from(hi - 0xD800) << 10) + u32::from(u - 0xDC00);
                                        run.push(char::from_u32(cp).unwrap_or('\u{FFFD}'));
                                    } else {
                                        run.push('\u{FFFD}');
                                    }
                                } else {
                                    rtf_flush_surrogate(&mut pending_hi, &mut run);
                                    if let Some(ch) = char::from_u32(u32::from(u)) {
                                        run.push(ch);
                                    }
                                }
                                skip_fallback = top.uc;
                            }
                            i = k;
                            continue;
                        }
                    }
                    if name == b"uc" {
                        if let Some(n) = param {
                            rtf_flush_surrogate(&mut pending_hi, &mut run);
                            rtf_flush_run(&mut run, &mut out, from, to, options, top.uc, &mut case_start);
                            if let Some(g) = stack.last_mut() {
                                g.uc = n.max(0) as usize;
                            }
                            out.extend_from_slice(raw_ctrl);
                            i = k;
                            continue;
                        }
                    }
                    if name == b"bin" {
                        if let Some(n) = param {
                            rtf_flush_surrogate(&mut pending_hi, &mut run);
                            rtf_flush_run(&mut run, &mut out, from, to, options, top.uc, &mut case_start);
                            let end = (k + n.max(0) as usize).min(bytes.len());
                            out.extend_from_slice(&bytes[i..end]);
                            i = end;
                            continue;
                        }
                    }
                    rtf_flush_surrogate(&mut pending_hi, &mut run);
                    rtf_flush_run(&mut run, &mut out, from, to, options, top.uc, &mut case_start);
                    skip_fallback = 0;
                    if matches!(name, b"par" | b"line" | b"sect" | b"page" | b"cell" | b"row") {
                        case_start = true;
                    } else if name == b"tab" && options.case == Case::Words {
                        case_start = true;
                    }
                    if is_skip_destination(name) {
                        if let Some(g) = stack.last_mut() {
                            g.skip = true;
                        }
                    }
                    out.extend_from_slice(raw_ctrl);
                    i = k;
                }
                Some(c) => {
                    rtf_flush_surrogate(&mut pending_hi, &mut run);
                    rtf_flush_run(&mut run, &mut out, from, to, options, top.uc, &mut case_start);
                    skip_fallback = 0;
                    if matches!(c, b'\r' | b'\n') {
                        case_start = true;
                    }
                    out.push(b'\\');
                    out.push(c);
                    i += 2;
                }
                None => {
                    rtf_flush_surrogate(&mut pending_hi, &mut run);
                    rtf_flush_run(&mut run, &mut out, from, to, options, top.uc, &mut case_start);
                    out.push(b);
                    i += 1;
                }
            },
            b'\r' | b'\n' => {
                if top.skip || run.is_empty() {
                    out.push(b);
                }
                i += 1;
            }
            _ => {
                if top.skip {
                    rtf_flush_surrogate(&mut pending_hi, &mut run);
                    out.push(b);
                    i += 1;
                } else if skip_fallback > 0 {
                    skip_fallback -= 1;
                    i += 1;
                } else if b >= 0x80 && matches!(from, Charset::Unicode | Charset::UnicodeCombining | Charset::Viqr) {
                    rtf_flush_surrogate(&mut pending_hi, &mut run);
                    if let Some((ch, len)) = rtf_utf8_char(&bytes[i..]) {
                        run.push(ch);
                        i += len;
                    } else {
                        run.push(rtf_decode_byte(b, from));
                        i += 1;
                    }
                } else {
                    rtf_flush_surrogate(&mut pending_hi, &mut run);
                    run.push(rtf_decode_byte(b, from));
                    i += 1;
                }
            }
        }
    }
    let top_uc = stack.last().map_or(1, |g| g.uc);
    rtf_flush_surrogate(&mut pending_hi, &mut run);
    rtf_flush_run(&mut run, &mut out, from, to, options, top_uc, &mut case_start);
    Ok(out)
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
