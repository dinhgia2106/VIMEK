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
        }
    }

    pub fn options(&self) -> &Options {
        &self.options
    }

    /// Changes the options; the current word ends.
    pub fn set_options(&mut self, options: Options) {
        self.options = options;
        self.end_word();
    }

    pub fn set_macros(&mut self, macros: MacroTable) {
        self.macros = macros;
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
    }

    /// The caret moved or the focus changed: forget the word and what came before it.
    pub fn reset(&mut self) {
        self.end_word();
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

    /// The word as it stands when it ends: `ươ` completed, restored if misspelled, macro applied.
    /// Also returns whether Backspace may revive it.
    fn finished(&self) -> (Vec<char>, Word, bool) {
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
        if self.options.macros && (self.vietnamese || self.options.macro_in_english) {
            let typed: String = self.keys.iter().collect();
            let auto = self.options.macro_auto_caps;
            if let Some(expansion) = self.macros.lookup(&text, auto).or_else(|| self.macros.lookup(&typed, auto)) {
                return (self.units(&expansion), word, false);
            }
        }
        (self.units(&text), word, true)
    }

    fn break_key(&mut self, c: char) -> Output {
        let mut out = Output::pass();
        let mut saved = None;
        if !self.keys.is_empty() {
            let (units, word, revivable) = self.finished();
            let (backspaces, text) = self.change_to(units);
            out = Output { backspaces, text, pass_key: true };
            if c == ' ' && revivable {
                saved = Some(Saved { keys: self.keys.clone(), word, shown: self.shown.clone(), escaped: self.escaped });
            }
        }
        self.end_word();
        self.previous = saved;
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
