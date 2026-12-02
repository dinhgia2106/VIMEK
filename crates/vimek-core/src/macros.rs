//! Text expansion: abbreviations replaced by longer text when a word ends.

use crate::letter::{lower, upper};
use std::collections::BTreeMap;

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
