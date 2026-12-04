//! Turns the keys typed for one word into letters, marks and a tone.
//!
//! A word is always rebuilt from all of its keys, one key at a time, so its state is a pure
//! function of what was typed. Words are short; this costs nothing and keeps every rule in one
//! place.

use crate::letter::{Letter, Mark, Origin, Tone};
use crate::syllable::{check, split, tone_position};
use crate::InputMethod;

/// The rules a word is composed with: the parts of `Options` that matter here.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Rules {
    pub method: InputMethod,
    pub spell: bool,
    pub restore: bool,
    pub modern: bool,
    pub quick_telex: bool,
    pub quick_initial: bool,
    pub quick_final: bool,
    pub foreign: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Word {
    pub letters: Vec<Letter>,
    pub tone: Tone,
    /// Typed literally from now on (after an undo or a restore).
    pub literal: bool,
    /// A mark, tone, lone ư or shortcut was applied.
    pub transformed: bool,
}

impl Word {
    pub fn literal(keys: &[char]) -> Word {
        Word { letters: keys.iter().map(|&k| Letter::plain(k)).collect(), tone: Tone::None, literal: true, transformed: false }
    }

    pub fn has_vowel(&self) -> bool {
        self.letters.iter().any(|l| l.is_vowel())
    }

    /// The word in Unicode (NFC).
    pub fn render(&self, modern: bool) -> String {
        let at = if self.tone == Tone::None { None } else { tone_position(&self.letters, modern) };
        self.letters
            .iter()
            .enumerate()
            .map(|(i, l)| l.to_char(if Some(i) == at { self.tone } else { Tone::None }))
            .collect()
    }
}

pub(crate) fn compose(keys: &[char], rules: &Rules) -> Word {
    let mut word = Word::default();
    for i in 0..keys.len() {
        push(&mut word, keys[i], rules, &keys[..=i]);
    }
    word
}

fn is_telex(method: InputMethod) -> bool {
    !matches!(method, InputMethod::Vni)
}

fn acceptable(word: &Word, rules: &Rules) -> bool {
    check(&word.letters, word.tone, false, rules.foreign)
}

fn acceptable_with(letters: &[Letter], tone: Tone, rules: &Rules) -> bool {
    check(letters, tone, false, rules.foreign)
}

fn push(word: &mut Word, key: char, rules: &Rules, typed: &[char]) {
    if word.literal {
        word.letters.push(Letter::plain(key));
        return;
    }
    let prev_key = typed.len().checked_sub(2).map(|j| typed[j]);
    let handled = quick_initial(word, key, rules)
        || if is_telex(rules.method) { telex(word, key, prev_key, rules) } else { vni(word, key, rules) }
        || quick_telex(word, key, rules)
        || quick_final(word, key, rules);
    if !handled {
        push_plain(word, key);
    }
    if rules.spell && rules.restore && word.transformed && word.has_vowel() && !word.literal && !acceptable(word, rules) {
        *word = Word::literal(typed);
    }
}

fn push_plain(word: &mut Word, key: char) {
    word.letters.push(Letter::plain(key));
    // ư followed by a plain o, then a final or i/u: the o takes a horn too (dduwongf → đường).
    let n = word.letters.len();
    if n >= 3 {
        let (a, b, c) = (word.letters[n - 3], word.letters[n - 2], word.letters[n - 1]);
        if a.base == 'u'
            && a.mark == Mark::Horn
            && b.base == 'o'
            && b.mark == Mark::None
            && (c.is_consonant() || matches!(c.base, 'i' | 'u'))
        {
            word.letters[n - 2].mark = Mark::Horn;
        }
    }
}

/// Undo: drop what the key had done (already removed by the caller), type the key, and type the
/// rest of the word literally.
fn undo(word: &mut Word, key: char) {
    word.letters.push(Letter::plain(key));
    word.literal = true;
}

fn telex(word: &mut Word, key: char, prev_key: Option<char>, rules: &Rules) -> bool {
    let lower = key.to_ascii_lowercase();
    match lower {
        's' => tone(word, Tone::Acute, key, rules),
        'f' => tone(word, Tone::Grave, key, rules),
        'r' => tone(word, Tone::Hook, key, rules),
        'x' => tone(word, Tone::Tilde, key, rules),
        'j' => tone(word, Tone::Dot, key, rules),
        'z' => remove_tone(word),
        'a' | 'e' | 'o' => circumflex(word, Some(lower), key, rules),
        'w' => horn(word, &[Target::UoPair, Target::U, Target::O, Target::A], key, rules) || lone_u(word, key, rules),
        'd' => stroke(word, key, rules),
        '[' | ']' | '{' | '}' if rules.method == InputMethod::Telex => bracket(word, key, prev_key, rules),
        _ => false,
    }
}

fn vni(word: &mut Word, key: char, rules: &Rules) -> bool {
    match key {
        '1' => tone(word, Tone::Acute, key, rules),
        '2' => tone(word, Tone::Grave, key, rules),
        '3' => tone(word, Tone::Hook, key, rules),
        '4' => tone(word, Tone::Tilde, key, rules),
        '5' => tone(word, Tone::Dot, key, rules),
        '0' => remove_tone(word),
        '6' => circumflex(word, None, key, rules),
        '7' => horn(word, &[Target::UoPair, Target::U, Target::O], key, rules),
        '8' => horn(word, &[Target::A], key, rules),
        '9' => stroke(word, key, rules),
        _ => false,
    }
}

fn tone(word: &mut Word, t: Tone, key: char, rules: &Rules) -> bool {
    if tone_position(&word.letters, rules.modern).is_none() {
        return false;
    }
    if word.tone == t {
        word.tone = Tone::None;
        undo(word, key);
        return true;
    }
    if rules.spell && !acceptable_with(&word.letters, t, rules) {
        return false;
    }
    word.tone = t;
    word.transformed = true;
    true
}

fn remove_tone(word: &mut Word) -> bool {
    if word.tone == Tone::None {
        return false;
    }
    word.tone = Tone::None;
    true
}

/// Vowel positions a mark key may change: the syllable's vowel group, or with spelling unchecked
/// and no single syllable, every vowel.
fn vowel_positions(word: &Word, rules: &Rules) -> Vec<usize> {
    match split(&word.letters) {
        Some(s) => s.vowels.collect(),
        None if !rules.spell => (0..word.letters.len()).filter(|&i| word.letters[i].is_vowel()).collect(),
        None => Vec::new(),
    }
}

fn adjacent_only(rules: &Rules) -> bool {
    rules.method == InputMethod::SimpleTelex2
}

fn circumflex(word: &mut Word, letter: Option<char>, key: char, rules: &Rules) -> bool {
    let last = word.letters.len().wrapping_sub(1);
    let positions: Vec<usize> = vowel_positions(word, rules)
        .into_iter()
        .filter(|&p| match letter {
            Some(c) => word.letters[p].base == c,
            None => matches!(word.letters[p].base, 'a' | 'e' | 'o'),
        })
        .filter(|&p| !adjacent_only(rules) || p == last)
        .rev()
        .collect();
    if let Some(&p) = positions.first() {
        if word.letters[p].mark == Mark::Circumflex {
            word.letters[p].mark = Mark::None;
            undo(word, key);
            return true;
        }
    }
    for p in positions {
        let mut letters = word.letters.clone();
        letters[p].mark = Mark::Circumflex;
        if !rules.spell || acceptable_with(&letters, word.tone, rules) {
            word.letters = letters;
            word.transformed = true;
            return true;
        }
    }
    false
}

#[derive(Clone, Copy)]
enum Target {
    UoPair,
    U,
    O,
    A,
}

fn horn(word: &mut Word, targets: &[Target], key: char, rules: &Rules) -> bool {
    let vowels = vowel_positions(word, rules);
    let last = word.letters.len().wrapping_sub(1);
    let base = |p: usize| word.letters[p].base;
    for target in targets {
        let change: Vec<(usize, Mark)> = match target {
            Target::UoPair => vowels
                .windows(2)
                .find(|w| w[1] == w[0] + 1 && base(w[0]) == 'u' && base(w[1]) == 'o')
                .map(|w| vec![(w[0], Mark::Horn), (w[1], Mark::Horn)])
                .unwrap_or_default(),
            Target::U => vowels.iter().find(|&&p| base(p) == 'u').map(|&p| vec![(p, Mark::Horn)]).unwrap_or_default(),
            Target::O => vowels.iter().rev().find(|&&p| base(p) == 'o').map(|&p| vec![(p, Mark::Horn)]).unwrap_or_default(),
            Target::A => vowels.iter().rev().find(|&&p| base(p) == 'a').map(|&p| vec![(p, Mark::Breve)]).unwrap_or_default(),
        };
        if change.is_empty() || (adjacent_only(rules) && !change.iter().any(|&(p, _)| p == last)) {
            continue;
        }
        if change.iter().all(|&(p, m)| word.letters[p].mark == m) {
            // Undo. A lone ư made by `w` goes back to that `w`.
            if let [(p, _)] = change[..] {
                if word.letters[p].origin == Origin::LoneW {
                    word.letters[p] = Letter::plain(if word.letters[p].upper { 'W' } else { 'w' });
                    word.literal = true;
                    return true;
                }
            }
            for &(p, _) in &change {
                word.letters[p].mark = Mark::None;
            }
            undo(word, key);
            return true;
        }
        let mut letters = word.letters.clone();
        for &(p, m) in &change {
            letters[p].mark = m;
            letters[p].origin = Origin::None;
        }
        if !rules.spell || acceptable_with(&letters, word.tone, rules) {
            word.letters = letters;
            word.transformed = true;
            return true;
        }
    }
    false
}

fn lone_u(word: &mut Word, key: char, rules: &Rules) -> bool {
    if rules.method != InputMethod::Telex {
        return false;
    }
    let mut letters = word.letters.clone();
    letters.push(Letter { base: 'u', mark: Mark::Horn, upper: key.is_uppercase(), origin: Origin::LoneW });
    if rules.spell && !acceptable_with(&letters, word.tone, rules) {
        return false;
    }
    word.letters = letters;
    word.transformed = true;
    true
}

fn stroke(word: &mut Word, key: char, rules: &Rules) -> bool {
    match word.letters.first() {
        Some(first) if first.base == 'd' => {
            if adjacent_only(rules) && word.letters.len() != 1 {
                return false;
            }
            if first.mark == Mark::Stroke {
                word.letters[0].mark = Mark::None;
                undo(word, key);
                return true;
            }
            let mut letters = word.letters.clone();
            letters[0].mark = Mark::Stroke;
            if rules.spell && !acceptable_with(&letters, word.tone, rules) {
                return false;
            }
            word.letters = letters;
            word.transformed = true;
            true
        }
        _ => false,
    }
}

fn bracket(word: &mut Word, key: char, prev_key: Option<char>, rules: &Rules) -> bool {
    if prev_key == Some(key) {
        if let Some(last) = word.letters.last_mut() {
            if last.origin == Origin::Bracket(key) {
                *last = Letter::plain(key);
                if !word.has_vowel() {
                    word.tone = Tone::None;
                }
                word.literal = true;
                return true;
            }
        }
    }
    let (base, upper) = match key {
        '[' => ('o', false),
        '{' => ('o', true),
        ']' => ('u', false),
        _ => ('u', true),
    };
    let mut letters = word.letters.clone();
    letters.push(Letter { base, mark: Mark::Horn, upper, origin: Origin::Bracket(key) });
    if rules.spell && !acceptable_with(&letters, word.tone, rules) {
        return false;
    }
    word.letters = letters;
    word.transformed = true;
    true
}

fn second(c: char, upper: bool) -> Letter {
    Letter::marked(c, Mark::None, upper)
}

fn quick_initial(word: &mut Word, key: char, rules: &Rules) -> bool {
    if !rules.quick_initial || !word.letters.is_empty() {
        return false;
    }
    let (a, b) = match key.to_ascii_lowercase() {
        'f' => ('p', 'h'),
        'j' => ('g', 'i'),
        'w' => ('q', 'u'),
        _ => return false,
    };
    word.letters.push(Letter::marked(a, Mark::None, key.is_uppercase()));
    word.letters.push(second(b, false));
    word.transformed = true;
    true
}

fn all_upper(word: &Word) -> bool {
    word.letters.iter().all(|l| l.upper)
}

fn quick_telex(word: &mut Word, key: char, rules: &Rules) -> bool {
    let lower = key.to_ascii_lowercase();
    if !rules.quick_telex || word.letters.len() != 1 {
        return false;
    }
    let first = word.letters[0];
    if first.mark != Mark::None || first.base != lower {
        return false;
    }
    let b = match lower {
        'c' | 'k' | 'p' | 't' => 'h',
        'g' => 'i',
        'n' => 'g',
        'q' => 'u',
        _ => return false,
    };
    word.letters.push(second(b, key.is_uppercase() && all_upper(word)));
    word.transformed = true;
    true
}

fn quick_final(word: &mut Word, key: char, rules: &Rules) -> bool {
    if !rules.quick_final {
        return false;
    }
    let (a, b) = match key.to_ascii_lowercase() {
        'g' => ('n', 'g'),
        'h' => ('n', 'h'),
        'k' => ('c', 'h'),
        _ => return false,
    };
    if !word.letters.last().is_some_and(|l| l.is_vowel()) {
        return false;
    }
    let upper = key.is_uppercase();
    let mut letters = word.letters.clone();
    letters.push(Letter::marked(a, Mark::None, upper));
    letters.push(second(b, upper && all_upper(word)));
    if rules.spell && !acceptable_with(&letters, word.tone, rules) {
        return false;
    }
    word.letters = letters;
    word.transformed = true;
    true
}

/// Keys that type `word` again from nothing, as close as possible to how a person types it.
pub(crate) fn keys_for(word: &Word, method: InputMethod) -> Vec<char> {
    let mut keys = Vec::new();
    for (i, l) in word.letters.iter().enumerate() {
        if method == InputMethod::Telex {
            match l.origin {
                Origin::LoneW => {
                    keys.push(if l.upper { 'W' } else { 'w' });
                    continue;
                }
                Origin::Bracket(ch) => {
                    keys.push(ch);
                    continue;
                }
                Origin::None => {}
            }
        }
        let base = if l.upper { l.base.to_ascii_uppercase() } else { l.base };
        if !l.is_ascii_letter() {
            keys.push(l.base);
            continue;
        }
        keys.push(base);
        let telex = is_telex(method);
        let mark_key = match l.mark {
            Mark::None => None,
            Mark::Circumflex => Some(if telex { base } else { '6' }),
            Mark::Breve => Some(if telex { 'w' } else { '8' }),
            Mark::Horn => Some(if telex { 'w' } else { '7' }),
            Mark::Stroke => Some(if telex { base } else { '9' }),
        };
        // `ươ`: one horn key after the o marks both letters.
        let next_is_horn_o = l.base == 'u'
            && l.mark == Mark::Horn
            && word.letters.get(i + 1).is_some_and(|n| n.base == 'o' && n.mark == Mark::Horn);
        if next_is_horn_o {
            continue;
        }
        if let Some(k) = mark_key {
            keys.push(k);
        }
    }
    if word.tone != Tone::None {
        let telex = is_telex(method);
        keys.push(match word.tone {
            Tone::Acute => if telex { 's' } else { '1' },
            Tone::Grave => if telex { 'f' } else { '2' },
            Tone::Hook => if telex { 'r' } else { '3' },
            Tone::Tilde => if telex { 'x' } else { '4' },
            Tone::Dot => if telex { 'j' } else { '5' },
            Tone::None => unreachable!(),
        });
    }
    keys
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules(method: InputMethod) -> Rules {
        Rules {
            method,
            spell: true,
            restore: true,
            modern: false,
            quick_telex: false,
            quick_initial: false,
            quick_final: false,
            foreign: false,
        }
    }

    fn typed(keys: &str, method: InputMethod) -> String {
        let keys: Vec<char> = keys.chars().collect();
        compose(&keys, &rules(method)).render(false)
    }

    #[test]
    fn telex_words() {
        for (keys, want) in [
            ("as", "á"),
            ("aa", "â"),
            ("aw", "ă"),
            ("dd", "đ"),
            ("tieengs", "tiếng"),
            ("Vieetj", "Việt"),
            ("dduwowngf", "đường"),
            ("dduwongf", "đường"),
            ("nguoiwf", "người"),
            ("hoaf", "hòa"),
            ("aaa", "aa"),
            ("ass", "as"),
            ("asss", "ass"),
            ("asz", "a"),
            ("ww", "w"),
            ("w", "ư"),
            ("windows", "windows"),
            ("what", "what"),
            ("tienges", "tiếng"),
            ("quys", "quý"),
            ("gif", "gì"),
            ("giaf", "già"),
            ("khuyeen", "khuyên"),
            ("DDUWOWNGF", "ĐƯỜNG"),
        ] {
            assert_eq!(typed(keys, InputMethod::Telex), want, "{keys}");
        }
    }

    #[test]
    fn vni_words() {
        for (keys, want) in [("a1", "á"), ("a61", "ấ"), ("d9u7o7ng2", "đường"), ("tie6ng1", "tiếng"), ("a10", "a"), ("a11", "a1")] {
            assert_eq!(typed(keys, InputMethod::Vni), want, "{keys}");
        }
    }

    #[test]
    fn keys_for_round_trip() {
        for keys in ["tieengs", "dduwowngf", "nguoiwf", "Vieetj", "khuyeen", "aw", "w", "thuowr"] {
            for method in [InputMethod::Telex, InputMethod::Vni] {
                let r = rules(InputMethod::Telex);
                let word = compose(&keys.chars().collect::<Vec<_>>(), &r);
                let again = compose(&keys_for(&word, method), &rules(method));
                assert_eq!(again.render(false), word.render(false), "{keys} via {method:?}");
            }
        }
    }
}
