//! Text expansion: abbreviations replaced by longer text when a word ends.

use crate::letter::{lower, upper};
use std::collections::BTreeMap;
use std::fmt;

/// Detected format of an imported macro file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MacroFormat {
    Vimek,
    Evkey,
    Unikey,
    OpenKey,
    GoTiengViet,
    Plain,
}

impl MacroFormat {
    pub fn name(self) -> &'static str {
        match self {
            MacroFormat::Vimek => "VIMEK",
            MacroFormat::Evkey => "EVKey",
            MacroFormat::Unikey => "UniKey",
            MacroFormat::OpenKey => "OpenKey",
            MacroFormat::GoTiengViet => "GoTiengViet",
            MacroFormat::Plain => "Văn bản",
        }
    }
}

/// Result of importing macros from text or raw file bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportedMacros {
    pub format: MacroFormat,
    pub table: MacroTable,
}

/// Error returned when a macro file's bytes cannot be decoded as text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MacroImportError {
    InvalidEncoding,
}

impl fmt::Display for MacroImportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MacroImportError::InvalidEncoding => write!(f, "invalid text encoding"),
        }
    }
}

impl std::error::Error for MacroImportError {}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MacroTable {
    entries: BTreeMap<String, String>,
}

fn fold(s: &str) -> String {
    s.chars().map(lower).collect()
}

impl MacroTable {
    pub fn new() -> MacroTable {
        MacroTable::default()
    }

    /// Adds or replaces an abbreviation. Empty abbreviations are ignored.
    pub fn insert(&mut self, abbreviation: &str, text: &str) {
        let key = abbreviation.trim();
        if !key.is_empty() {
            self.entries.insert(key.to_string(), text.to_string());
        }
    }

    pub fn remove(&mut self, abbreviation: &str) -> bool {
        self.entries.remove(abbreviation.trim()).is_some()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.entries.iter().map(|(k, v)| (k.as_str(), v.as_str()))
    }

    /// The text for what was typed, if it is an abbreviation. With `auto_caps` the match ignores
    /// case and the text follows the case typed: all capitals, or a capital first letter.
    pub fn lookup(&self, typed: &str, auto_caps: bool) -> Option<String> {
        if typed.is_empty() {
            return None;
        }
        if !auto_caps {
            return self.entries.get(typed).cloned();
        }
        let text = match self.entries.get(typed) {
            Some(t) => return Some(t.clone()),
            None => {
                let folded = fold(typed);
                self.entries.iter().find(|(k, _)| fold(k) == folded).map(|(_, v)| v.clone())?
            }
        };
        let letters: Vec<char> = typed.chars().filter(|c| c.is_alphabetic()).collect();
        let all_caps = letters.len() >= 2 && letters.iter().all(|c| c.is_uppercase());
        if all_caps {
            return Some(text.chars().map(upper).collect());
        }
        if letters.first().is_some_and(|c| c.is_uppercase()) {
            let mut chars = text.chars();
            return Some(match chars.next() {
                Some(first) => std::iter::once(upper(first)).chain(chars).collect(),
                None => text,
            });
        }
        Some(text)
    }

    /// One `abbreviation<TAB>text` per line; `\n`, `\t` and `\\` are escaped.
    pub fn to_text(&self) -> String {
        let mut out = String::new();
        for (k, v) in &self.entries {
            out.push_str(&escape(k));
            out.push('\t');
            out.push_str(&escape(v));
            out.push('\n');
        }
        out
    }

    /// Reads `to_text` output. Lines without a tab, and blank lines, are skipped.
    pub fn from_text(text: &str) -> MacroTable {
        let mut table = MacroTable::new();
        for line in text.lines() {
            let line = line.strip_suffix('\r').unwrap_or(line);
            if let Some((k, v)) = line.split_once('\t') {
                table.insert(&unescape(k), &unescape(v));
            }
        }
        table
    }

    /// Imports macros from text in VIMEK, EVKey, UniKey, OpenKey, GoTiengViet, or `key=value` format.
    pub fn import_text(text: &str) -> ImportedMacros {
        let text = text.strip_prefix('\u{FEFF}').unwrap_or(text);
        let lines: Vec<&str> = text.lines().map(|l| l.strip_suffix('\r').unwrap_or(l)).collect();
        let Some(first_idx) = lines.iter().position(|l| !l.trim().is_empty()) else {
            return ImportedMacros { format: MacroFormat::Vimek, table: MacroTable::new() };
        };
        let first = lines[first_idx];
        let lower_first = first.to_lowercase();
        let trimmed_first = first.trim();
        let cleaned_evkey = clean_evkey_header(first);

        let (format, start_idx, delim, skip_semicolon, unescape_vimek, plain_eq) =
            if lower_first.contains("đây là dòng làm dấu unicode")
                || (cleaned_evkey.starts_with("<<")
                    && cleaned_evkey.ends_with(">>")
                    && cleaned_evkey.to_lowercase().contains("dòng làm dấu"))
            {
                (MacroFormat::Evkey, first_idx + 1, "||", false, false, false)
            } else if (trimmed_first.starts_with(';') || trimmed_first.starts_with('#'))
                && lower_first.contains("openkey")
            {
                (MacroFormat::OpenKey, first_idx + 1, ":", true, false, false)
            } else if (trimmed_first.starts_with(';') || trimmed_first.starts_with('#'))
                && trimmed_first.to_ascii_uppercase().contains("DO NOT DELETE THIS LINE")
            {
                (MacroFormat::Unikey, first_idx + 1, ":", true, false, false)
            } else if lower_first.contains("đừng xóa dòng này") || lower_first.contains("đừng xoá dòng này") {
                let body = &lines[first_idx + 1..];
                let d_tab = count_delim(body, "\t", false);
                let d_colon = count_delim(body, ":", false);
                let d_pipe = count_delim(body, "||", false);
                let delim = if d_tab >= d_colon && d_tab >= d_pipe {
                    "\t"
                } else if d_colon >= d_pipe {
                    ":"
                } else {
                    "||"
                };
                (MacroFormat::GoTiengViet, first_idx + 1, delim, false, false, false)
            } else {
                let body = &lines[first_idx..];
                let c_tab = count_delim(body, "\t", false);
                let c_pipe = count_delim(body, "||", false);
                let c_colon = count_delim(body, ":", false);
                let c_eq = count_delim(body, "=", false);
                let best = c_tab.max(c_pipe).max(c_colon).max(c_eq);
                if best == 0 {
                    return ImportedMacros { format: MacroFormat::Vimek, table: MacroTable::new() };
                }
                if c_tab == best {
                    (MacroFormat::Vimek, first_idx, "\t", false, true, false)
                } else if c_pipe == best {
                    (MacroFormat::Evkey, first_idx, "||", false, false, false)
                } else if c_colon == best {
                    (MacroFormat::Unikey, first_idx, ":", false, false, false)
                } else {
                    (MacroFormat::Plain, first_idx, "=", false, false, true)
                }
            };

        let mut table = MacroTable::new();
        for &line in &lines[start_idx..] {
            if line.trim().is_empty() {
                continue;
            }
            if skip_semicolon && line.trim_start().starts_with(';') {
                continue;
            }
            if let Some((k, v)) = line.split_once(delim) {
                if unescape_vimek {
                    table.insert(&unescape(k), &unescape(v));
                } else {
                    let value = if plain_eq && k.ends_with(' ') { v.strip_prefix(' ').unwrap_or(v) } else { v };
                    table.insert(k, value);
                }
            }
        }
        ImportedMacros { format, table }
    }

    /// Decodes raw file bytes (UTF-8 with/without BOM, UTF-16 LE/BE with BOM, or BOM-less UTF-16 LE)
    /// and imports the macro table.
    pub fn import_bytes(bytes: &[u8]) -> Result<ImportedMacros, MacroImportError> {
        let text = decode_macro_bytes(bytes)?;
        Ok(Self::import_text(&text))
    }

    pub(crate) fn has_prefix(&self, prefix: &str, auto_caps: bool) -> bool {
        if prefix.is_empty() {
            return false;
        }
        if !auto_caps {
            return self.entries.range(prefix.to_string()..).next().is_some_and(|(k, _)| k.starts_with(prefix));
        }
        let folded = fold(prefix);
        self.entries.keys().any(|k| fold(k).starts_with(&folded))
    }

    pub(crate) fn max_key_chars(&self) -> usize {
        self.entries.keys().map(|k| k.chars().count()).max().unwrap_or(0)
    }
}

fn clean_evkey_header(line: &str) -> &str {
    let mut s = line.trim();
    loop {
        let prev = s;
        s = s.trim_matches(|c: char| c.is_whitespace() || (c as u32) <= 0x1F || c == '#');
        s = s.strip_prefix("^C").unwrap_or(s);
        s = s.strip_suffix("^C").unwrap_or(s);
        if s == prev {
            return s;
        }
    }
}

fn count_delim(lines: &[&str], delim: &str, skip_semicolon: bool) -> usize {
    lines
        .iter()
        .filter(|&&line| {
            if line.trim().is_empty() {
                return false;
            }
            if skip_semicolon && line.trim_start().starts_with(';') {
                return false;
            }
            line.split_once(delim).is_some_and(|(k, _)| !k.trim().is_empty())
        })
        .count()
}

fn decode_utf16_pairs(bytes: &[u8], le: bool) -> Result<String, MacroImportError> {
    if bytes.len() % 2 != 0 {
        return Err(MacroImportError::InvalidEncoding);
    }
    let units: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|c| if le { u16::from_le_bytes([c[0], c[1]]) } else { u16::from_be_bytes([c[0], c[1]]) })
        .collect();
    String::from_utf16(&units).map_err(|_| MacroImportError::InvalidEncoding)
}

fn decode_macro_bytes(bytes: &[u8]) -> Result<String, MacroImportError> {
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return std::str::from_utf8(rest).map(|s| s.to_string()).map_err(|_| MacroImportError::InvalidEncoding);
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        return decode_utf16_pairs(rest, true);
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        return decode_utf16_pairs(rest, false);
    }
    if bytes.len() >= 2 && bytes.len() % 2 == 0 {
        let pair_count = bytes.len() / 2;
        let odd_nuls = bytes.iter().skip(1).step_by(2).filter(|&&b| b == 0).count();
        if odd_nuls * 4 >= pair_count {
            return decode_utf16_pairs(bytes, true);
        }
    }
    if bytes.contains(&0) {
        return Err(MacroImportError::InvalidEncoding);
    }
    std::str::from_utf8(bytes).map(|s| s.to_string()).map_err(|_| MacroImportError::InvalidEncoding)
}

fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => {}
            _ => out.push(c),
        }
    }
    out
}

fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('\\') => out.push('\\'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lookup_and_caps() {
        let mut t = MacroTable::new();
        t.insert("vn", "Việt Nam");
        t.insert("ko", "không");
        assert_eq!(t.lookup("ko", true).as_deref(), Some("không"));
        assert_eq!(t.lookup("Ko", true).as_deref(), Some("Không"));
        assert_eq!(t.lookup("KO", true).as_deref(), Some("KHÔNG"));
        assert_eq!(t.lookup("Ko", false), None);
        assert_eq!(t.lookup("vn", true).as_deref(), Some("Việt Nam"));
    }

    #[test]
    fn text_round_trip() {
        let mut t = MacroTable::new();
        t.insert("sig", "Trân trọng,\n\tGrazT \\ VIMEK");
        assert_eq!(MacroTable::from_text(&t.to_text()), t);
    }
}
