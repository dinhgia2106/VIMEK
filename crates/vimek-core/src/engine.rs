//! The typing engine: takes keys one at a time and says what to change on screen.

use crate::charset::encode;
use crate::compose::{compose, keys_for, Rules, Word};
use crate::letter::{upper, Mark};
use crate::macros::MacroTable;
use crate::syllable::{check, split};
use crate::{Charset, InputMethod, Key, Options, Output};

#[derive(Clone, Debug)]
struct Saved {
    keys: Vec<char>,
    word: Word,
    shown: Vec<char>,
    escaped: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sentence {
    /// Nothing known about the text before the caret.
    Unknown,
    /// Inside a sentence.
    Middle,
    /// `.`, `!` or `?` just typed.
    AfterEnd,
    /// The next letter starts a sentence.
    Start,
}

#[derive(Clone, Debug)]
struct PrefixSegment {
    raw: Vec<char>,
    unicode: Vec<char>,
    shown_len: usize,
}

enum BreakMacro {
    None,
    Defer,
    Expand {
        backspaces: usize,
        expansion: String,
        word_only: bool,
    },
}

#[derive(Clone, Debug)]
pub struct Engine {
    options: Options,
    macros: MacroTable,
    vietnamese: bool,
    keys: Vec<char>,
    word: Word,
    /// What the engine put on screen for the current word, in charset characters.
    shown: Vec<char>,
    /// The word before a single space, revived by Backspace.
    previous: Option<Saved>,
    /// Esc put the keys back: the word stays literal until it ends.
    escaped: bool,
    sentence: Sentence,
    /// Segments before the current word since the last whitespace, for symbol/digit macros.
    prefix: Vec<PrefixSegment>,
    token_too_long: bool,
    max_macro_len: usize,
}

impl Engine {
    pub fn new(options: Options) -> Engine {
        Engine {
            options,
            macros: MacroTable::new(),
            vietnamese: true,
            keys: Vec::new(),
            word: Word::default(),
            shown: Vec::new(),
            previous: None,
            escaped: false,
            sentence: Sentence::Unknown,
            prefix: Vec::new(),
            token_too_long: false,
            max_macro_len: 0,
        }
    }

    pub fn options(&self) -> &Options {
        &self.options
    }

    /// Changes the options; the current word ends.
    pub fn set_options(&mut self, options: Options) {
        self.options = options;
        self.end_word();
        self.clear_macro_prefix();
    }

    pub fn set_macros(&mut self, macros: MacroTable) {
        self.max_macro_len = macros.max_key_chars();
        self.macros = macros;
        self.clear_macro_prefix();
    }

    pub fn macros(&self) -> &MacroTable {
        &self.macros
    }

    pub fn is_vietnamese(&self) -> bool {
        self.vietnamese
    }

    /// Switches between Vietnamese and English; the current word ends.
    pub fn set_vietnamese(&mut self, on: bool) {
        self.vietnamese = on;
        self.end_word();
        self.clear_macro_prefix();
    }

    /// The caret moved or the focus changed: forget the word and what came before it.
    pub fn reset(&mut self) {
        self.end_word();
        self.clear_macro_prefix();
        self.sentence = Sentence::Unknown;
    }

    /// The current word as shown, in Unicode.
    pub fn word(&self) -> String {
        self.word.render(self.options.modern_tone)
    }

    pub fn key(&mut self, key: Key) -> Output {
        match key {
            Key::Char('\r') => self.break_key('\n'),
            Key::Char(c) if self.is_word_char(c) => self.word_key(c),
            Key::Char(c) => self.break_key(c),
            Key::Backspace => self.backspace(),
            Key::Escape => self.escape(),
            Key::Break => {
                self.reset();
                Output::pass()
            }
        }
    }

    fn end_word(&mut self) {
        self.keys.clear();
        self.word = Word::default();
        self.shown.clear();
        self.previous = None;
        self.escaped = false;
    }

    fn clear_macro_prefix(&mut self) {
        self.prefix.clear();
        self.token_too_long = false;
    }

    fn macros_active(&self) -> bool {
        self.options.macros && (self.vietnamese || self.options.macro_in_english) && !self.macros.is_empty()
    }

    fn prefix_unicode(&self) -> String {
        self.prefix.iter().flat_map(|s| s.unicode.iter()).collect()
    }

    fn prefix_raw(&self) -> String {
        self.prefix.iter().flat_map(|s| s.raw.iter()).collect()
    }

    fn prefix_shown_len(&self) -> usize {
        self.prefix.iter().map(|s| s.shown_len).sum()
    }

    fn prefix_unicode_len(&self) -> usize {
        self.prefix.iter().map(|s| s.unicode.len()).sum()
    }

    pub fn has_macro_prefix(&self) -> bool {
        !self.prefix.is_empty()
    }

    pub fn pop_macro_prefix_char(&mut self) -> bool {
        let updated_text = {
            let Some(last) = self.prefix.last_mut() else {
                return false;
            };
            if last.raw.len() == last.unicode.len() {
                last.raw.pop();
                last.unicode.pop();
            } else {
                last.unicode.pop();
                last.raw = last.unicode.clone();
            }
            if last.unicode.is_empty() {
                None
            } else {
                Some(last.unicode.iter().collect::<String>())
            }
        };
        match updated_text {
            None => {
                self.prefix.pop();
            }
            Some(text) => {
                let len = self.units(&text).len();
                if let Some(last) = self.prefix.last_mut() {
                    last.shown_len = len;
                }
            }
        }
        true
    }

    pub fn would_expand_macro(&self, break_char: char) -> bool {
        if !self.macros_active() {
            return false;
        }
        let (_, _, word_unicode) = if self.keys.is_empty() {
            (Vec::new(), Word::default(), String::new())
        } else {
            self.word_finished()
        };
        matches!(self.classify_break_macro(break_char, &word_unicode), BreakMacro::Expand { .. })
    }

    fn rules(&self) -> Rules {
        let o = &self.options;
        Rules {
            method: o.method,
            spell: o.spell_check,
            restore: o.restore_invalid,
            modern: o.modern_tone,
            quick_telex: o.quick_telex,
            quick_initial: o.quick_initial,
            quick_final: o.quick_final,
            foreign: o.allow_foreign_consonants,
        }
    }

    fn is_word_char(&self, c: char) -> bool {
        if c.is_ascii_alphabetic() {
            return true;
        }
        if !self.vietnamese {
            return c.is_ascii_digit();
        }
        match self.options.method {
            InputMethod::Vni => c.is_ascii_digit(),
            InputMethod::Telex => matches!(c, '[' | ']' | '{' | '}'),
            _ => false,
        }
    }

    fn compose_keys(&self, keys: &[char]) -> Word {
        if self.vietnamese && !self.escaped {
            compose(keys, &self.rules())
        } else {
            Word::literal(keys)
        }
    }

    fn units(&self, text: &str) -> Vec<char> {
        let charset = if self.vietnamese { self.options.charset } else { Charset::Unicode };
        encode(text, charset).chars().collect()
    }

    fn render_units(&self, word: &Word) -> Vec<char> {
        self.units(&word.render(self.options.modern_tone))
    }

    /// Replaces the shown word with `new`, as backspaces and text.
    fn change_to(&mut self, new: Vec<char>) -> (usize, String) {
        let same = self.shown.iter().zip(&new).take_while(|(a, b)| a == b).count();
        let change = (self.shown.len() - same, new[same..].iter().collect());
        self.shown = new;
        change
    }

    fn word_key(&mut self, typed: char) -> Output {
        let mut c = typed;
        let mut forced = false;
        if self.options.auto_capitalize
            && self.sentence == Sentence::Start
            && self.keys.is_empty()
            && c.is_lowercase()
        {
            c = upper(c);
            forced = true;
        }
        self.sentence = Sentence::Middle;
        self.previous = None;
        self.keys.push(c);
        self.word = self.compose_keys(&self.keys);
        let new = self.render_units(&self.word);
        let (backspaces, text) = self.change_to(new);
        if !forced && backspaces == 0 && text.chars().eq(std::iter::once(typed)) {
            return Output::pass();
        }
        Output { backspaces, text, pass_key: false }
    }

    /// The word as it stands when it ends: `ươ` completed and restored if misspelled, without macro
    /// lookup.
    fn word_finished(&self) -> (Vec<char>, Word, String) {
        let mut word = self.word.clone();
        if self.vietnamese && !word.literal {
            if let Some(s) = split(&word.letters) {
                let group = &word.letters[s.vowels.clone()];
                let is_uo = group.len() == 2
                    && group[0].base == 'u'
                    && group[0].mark == Mark::Horn
                    && group[1].base == 'o'
                    && group[1].mark == Mark::Horn;
                if is_uo && s.finals.is_empty() {
                    word.letters[s.vowels.start].mark = Mark::None;
                }
            }
            let o = &self.options;
            if o.spell_check
                && o.restore_invalid
                && word.transformed
                && word.has_vowel()
                && !check(&word.letters, word.tone, true, o.allow_foreign_consonants)
            {
                word = Word::literal(&self.keys);
            }
        }
        let text = word.render(self.options.modern_tone);
        (self.units(&text), word, text)
    }

    fn classify_break_macro(&self, c: char, word_unicode: &str) -> BreakMacro {
        if !self.macros_active() {
            return BreakMacro::None;
        }
        let auto = self.options.macro_auto_caps;
        let word_raw: String = self.keys.iter().collect();
        let mut full_unicode = self.prefix_unicode();
        full_unicode.push_str(word_unicode);
        let mut full_raw = self.prefix_raw();
        full_raw.push_str(&word_raw);

        if !matches!(c, ' ' | '\n' | '\t') && !self.token_too_long {
            let mut next_unicode = full_unicode.clone();
            next_unicode.push(c);
            let mut next_raw = full_raw.clone();
            next_raw.push(c);
            if self.macros.has_prefix(&next_unicode, auto) || self.macros.has_prefix(&next_raw, auto) {
                return BreakMacro::Defer;
            }
        }
        if !self.token_too_long && !self.prefix.is_empty() {
            if let Some(expansion) = self.macros.lookup(&full_unicode, auto).or_else(|| self.macros.lookup(&full_raw, auto)) {
                return BreakMacro::Expand {
                    backspaces: self.prefix_shown_len() + self.shown.len(),
                    expansion,
                    word_only: false,
                };
            }
        }
        if !self.keys.is_empty() {
            if let Some(expansion) = self.macros.lookup(word_unicode, auto).or_else(|| self.macros.lookup(&word_raw, auto)) {
                return BreakMacro::Expand {
                    backspaces: 0,
                    expansion,
                    word_only: true,
                };
            }
        } else if !self.token_too_long && self.prefix.len() >= 2 {
            // If a word macro was deferred because `word + break` started a longer symbol macro
            // that was never completed (e.g. `tp` + `.` before Space when `tp.hcm` exists), fall
            // back to expanding the deferred word macro followed by that break character.
            let pen = &self.prefix[self.prefix.len() - 2];
            let last = &self.prefix[self.prefix.len() - 1];
            if last.unicode.len() == 1 && !pen.unicode.is_empty() {
                let pen_unicode: String = pen.unicode.iter().collect();
                let pen_raw: String = pen.raw.iter().collect();
                if let Some(expansion) = self.macros.lookup(&pen_unicode, auto).or_else(|| self.macros.lookup(&pen_raw, auto)) {
                    return BreakMacro::Expand {
                        backspaces: pen.shown_len + last.shown_len,
                        expansion: format!("{expansion}{}", last.unicode[0]),
                        word_only: false,
                    };
                }
            }
        }
        BreakMacro::None
    }

    fn break_key(&mut self, c: char) -> Output {
        let mut out = Output::pass();
        let mut saved = None;
        let (word_units, word, word_unicode) = if self.keys.is_empty() {
            (Vec::new(), Word::default(), String::new())
        } else {
            self.word_finished()
        };
        match self.classify_break_macro(c, &word_unicode) {
            BreakMacro::Expand { backspaces, expansion, word_only } => {
                let units = self.units(&expansion);
                out = if word_only {
                    let (bs, text) = self.change_to(units);
                    Output { backspaces: bs, text, pass_key: true }
                } else {
                    let text: String = units.into_iter().collect();
                    Output { backspaces, text, pass_key: true }
                };
                self.end_word();
                self.clear_macro_prefix();
            }
            BreakMacro::Defer | BreakMacro::None => {
                let shown_word_len = if !self.keys.is_empty() {
                    let (backspaces, text) = self.change_to(word_units);
                    out = Output { backspaces, text, pass_key: true };
                    if c == ' ' {
                        saved = Some(Saved { keys: self.keys.clone(), word, shown: self.shown.clone(), escaped: self.escaped });
                    }
                    self.shown.len()
                } else {
                    0
                };
                if matches!(c, ' ' | '\n' | '\t') {
                    self.clear_macro_prefix();
                } else if self.macros_active() && !self.token_too_long {
                    if !self.keys.is_empty() {
                        self.prefix.push(PrefixSegment {
                            raw: self.keys.clone(),
                            unicode: word_unicode.chars().collect(),
                            shown_len: shown_word_len,
                        });
                    }
                    let char_len = self.units(&c.to_string()).len();
                    self.prefix.push(PrefixSegment {
                        raw: vec![c],
                        unicode: vec![c],
                        shown_len: char_len,
                    });
                    if self.prefix_unicode_len() > self.max_macro_len {
                        self.token_too_long = true;
                        self.prefix.clear();
                    }
                }
                self.end_word();
                self.previous = saved;
            }
        }
        self.sentence = match c {
            '.' | '!' | '?' => Sentence::AfterEnd,
            ' ' if matches!(self.sentence, Sentence::AfterEnd | Sentence::Start) => Sentence::Start,
            '\n' => Sentence::Start,
            ' ' | '\t' if self.sentence == Sentence::Unknown => Sentence::Unknown,
            _ => Sentence::Middle,
        };
        out
    }

    fn backspace(&mut self) -> Output {
        if self.keys.is_empty() {
            if let Some(saved) = self.previous.take() {
                // The Backspace deletes the space; the word before it is current again.
                self.keys = saved.keys;
                self.word = saved.word;
                self.shown = saved.shown;
                self.escaped = saved.escaped;
            } else {
                if !self.prefix.is_empty() {
                    self.pop_macro_prefix_char();
                }
                // Something before the caret is gone: what the sentence looks like is unknown.
                self.sentence = Sentence::Unknown;
            }
            return Output::pass();
        }
        self.previous = None;
        let mut expected = self.word.clone();
        expected.letters.pop();
        if !expected.has_vowel() {
            expected.tone = crate::letter::Tone::None;
        }
        if expected.letters.is_empty() {
            let shown = self.shown.len();
            self.end_word();
            return if shown == 1 { Output::pass() } else { Output { backspaces: shown, text: String::new(), pass_key: false } };
        }
        let modern = self.options.modern_tone;
        let want = expected.render(modern);
        // Usually the last key typed the last letter: drop it.
        let shorter = &self.keys[..self.keys.len() - 1];
        let candidate = self.compose_keys(shorter);
        let (keys, word) = if candidate.render(modern) == want && candidate.literal == expected.literal {
            (shorter.to_vec(), candidate)
        } else if expected.literal || !self.vietnamese {
            (want.chars().collect(), expected)
        } else {
            let keys = keys_for(&expected, self.options.method);
            let again = self.compose_keys(&keys);
            if again.render(modern) == want {
                (keys, again)
            } else {
                let mut literal = expected;
                literal.literal = true;
                (want.chars().collect(), literal)
            }
        };
        self.keys = keys;
        self.word = word;
        let new = self.render_units(&self.word);
        let (backspaces, text) = self.change_to(new);
        if backspaces == 1 && text.is_empty() {
            return Output::pass();
        }
        Output { backspaces, text, pass_key: false }
    }

    fn escape(&mut self) -> Output {
        if !self.options.escape_restores || !self.vietnamese || self.keys.is_empty() {
            return Output::pass();
        }
        let literal = Word::literal(&self.keys);
        let new = self.render_units(&literal);
        if new == self.shown {
            return Output::pass();
        }
        self.word = literal;
        self.escaped = true;
        let (backspaces, text) = self.change_to(new);
        Output { backspaces, text, pass_key: false }
    }
}
