//! The shape of a Vietnamese syllable: where its initial, vowel group and final are, whether it
//! is spelled correctly, and which vowel carries the tone.

use crate::letter::{decompose, Letter, Mark, Tone};
use std::ops::Range;
use std::sync::OnceLock;

/// Positions of the three parts of a syllable in a word.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Split {
    pub initial: Range<usize>,
    pub vowels: Range<usize>,
    pub finals: Range<usize>,
}

/// Splits a word into initial consonants, vowel group and final consonants. `None` when the word
/// cannot be one syllable: a character that is not a letter, or a vowel after a final consonant.
pub(crate) fn split(letters: &[Letter]) -> Option<Split> {
    if letters.iter().any(|l| !l.is_ascii_letter()) {
        return None;
    }
    let n = letters.len();
    let mut i = 0;
    while i < n && !letters[i].is_vowel() {
        i += 1;
    }
    let mut initial_end = i;
    if i == 1 && i < n {
        let plain = |k: usize, c: char| letters[k].base == c && letters[k].mark == Mark::None;
        // `qu`: the u belongs to the initial. `gi` followed by a vowel: so does the i.
        if plain(0, 'q') && plain(1, 'u') {
            initial_end = 2;
        } else if plain(0, 'g') && plain(1, 'i') && i + 1 < n && letters[i + 1].is_vowel() {
            initial_end = 2;
        }
    }
    let mut j = initial_end;
    while j < n && letters[j].is_vowel() {
        j += 1;
    }
    if letters[j..].iter().any(|l| l.is_vowel()) {
        return None;
    }
    Some(Split { initial: 0..initial_end, vowels: initial_end..j, finals: j..n })
}

/// The vowel that carries the tone, if the word has a vowel.
pub(crate) fn tone_position(letters: &[Letter], modern: bool) -> Option<usize> {
    let (vowels, has_final) = match split(letters) {
        Some(s) => (s.vowels.clone(), !s.finals.is_empty()),
        None => {
            // Not one syllable (spelling not checked): use the last group of vowels.
            let end = letters.iter().rposition(|l| l.is_vowel())? + 1;
            let mut start = end - 1;
            while start > 0 && letters[start - 1].is_vowel() {
                start -= 1;
            }
            (start..end, end < letters.len())
        }
    };
    if vowels.is_empty() {
        return None;
    }
    let group = &letters[vowels.clone()];
    if let Some(last_marked) = group
        .iter()
        .rposition(|l| matches!(l.mark, Mark::Circumflex | Mark::Breve | Mark::Horn))
    {
        return Some(vowels.start + last_marked);
    }
    let k = group.len();
    Some(if k == 1 {
        vowels.start
    } else if has_final {
        vowels.end - 1
    } else if k >= 3 {
        vowels.start + 1
    } else {
        let pair = (group[0].base, group[1].base);
        if modern && matches!(pair, ('o', 'a') | ('o', 'e') | ('u', 'y')) {
            vowels.start + 1
        } else {
            vowels.start
        }
    })
}

const INITIALS: &[&str] = &[
    "b", "c", "ch", "d", "đ", "g", "gh", "gi", "h", "k", "kh", "l", "m", "n", "ng", "ngh", "nh", "p",
    "ph", "qu", "r", "s", "t", "th", "tr", "v", "x",
];
const FOREIGN_INITIALS: &[&str] = &["f", "j", "w", "z"];

/// Vowel groups and the finals each allows; `-` allows no final.
const GROUPS: &[(&str, &str)] = &[
    ("a", "- c ch m n ng nh p t"),
    ("ă", "c m n ng p t"),
    ("â", "c m n ng p t"),
    ("e", "- c m n ng p t"),
    ("ê", "- ch m n nh p t"),
    ("i", "- ch m n nh p t"),
    ("o", "- c m n ng p t"),
    ("ô", "- c m n ng p t"),
    ("ơ", "- m n p t"),
    ("u", "- c m n ng p t"),
    ("ư", "- c m n ng t"),
    ("y", "-"),
    ("ai", "-"),
    ("ao", "-"),
    ("au", "-"),
    ("ay", "-"),
    ("âu", "-"),
    ("ây", "-"),
    ("eo", "-"),
    ("êu", "-"),
    ("ia", "-"),
    ("iu", "-"),
    ("oi", "-"),
    ("ôi", "-"),
    ("ơi", "-"),
    ("ua", "-"),
    ("ui", "-"),
    ("uơ", "-"),
    ("ưa", "-"),
    ("ưi", "-"),
    ("ưu", "-"),
    ("iêu", "-"),
    ("yêu", "-"),
    ("oai", "-"),
    ("oao", "-"),
    ("oay", "-"),
    ("oeo", "-"),
    ("uây", "-"),
    ("uôi", "-"),
    ("uya", "-"),
    ("uyu", "-"),
    ("ươi", "-"),
    ("ươu", "-"),
    ("iê", "c m n ng p t"),
    ("uô", "c m n ng t"),
    ("ươ", "c m n ng p t"),
    ("yê", "m n ng t"),
    ("oa", "- c ch m n ng nh p t"),
    ("oă", "c m n ng t"),
    ("oe", "- n t"),
    ("oo", "c ng"),
    ("uâ", "n ng t"),
    ("uê", "- ch n nh"),
    ("uy", "- ch n nh p t"),
    ("uyê", "n t"),
];

struct Group {
    letters: Vec<(char, Mark)>,
    open: bool,
    finals: Vec<&'static str>,
}

fn groups() -> &'static [Group] {
    static GROUP_TABLE: OnceLock<Vec<Group>> = OnceLock::new();
    GROUP_TABLE.get_or_init(|| {
        GROUPS
            .iter()
            .map(|(vowels, finals)| {
                let letters = vowels
                    .chars()
                    .map(|c| {
                        let p = decompose(c).expect("vowel table");
                        (p.base, p.mark)
                    })
                    .collect();
                let open = finals.split(' ').any(|f| f == "-");
                let finals = finals.split(' ').filter(|f| *f != "-").collect();
                Group { letters, open, finals }
            })
            .collect()
    })
}

fn consonants(letters: &[Letter]) -> String {
    letters
        .iter()
        .map(|l| if l.base == 'd' && l.mark == Mark::Stroke { 'đ' } else { l.base })
        .collect()
}

fn is_stop(final_: &str) -> bool {
    matches!(final_, "c" | "ch" | "p" | "t")
}

/// Whether the word is a correctly spelled syllable (`complete`), or can still become one by
/// typing more letters and marks (`!complete`).
pub(crate) fn check(letters: &[Letter], tone: Tone, complete: bool, foreign: bool) -> bool {
    let Some(s) = split(letters) else { return false };
    if letters.iter().enumerate().any(|(i, l)| l.mark == Mark::Stroke && i != 0) {
        return false;
    }
    if letters.iter().any(|l| l.mark != Mark::None && !l.accepts(l.mark)) {
        return false;
    }
    let initial = consonants(&letters[s.initial.clone()]);
    let known_initial = |x: &str| INITIALS.contains(&x) || (foreign && FOREIGN_INITIALS.contains(&x));
    if s.vowels.is_empty() {
        if complete {
            return false;
        }
        // Only an initial so far: it must begin a valid initial.
        return initial.is_empty()
            || INITIALS.iter().chain(if foreign { FOREIGN_INITIALS } else { &[] }).any(|i| i.starts_with(&initial));
    }
    if !initial.is_empty() && !known_initial(&initial) {
        return false;
    }
    let group: Vec<(char, Mark)> = letters[s.vowels.clone()].iter().map(|l| (l.base, l.mark)).collect();
    let final_ = consonants(&letters[s.finals.clone()]);
    if matches!(tone, Tone::Grave | Tone::Hook | Tone::Tilde) && is_stop(&final_) {
        return false;
    }
    // After `gi`, the group may also be read with that i: `giếng` is gi + iê + ng.
    let mut readings = vec![group.clone()];
    if initial == "gi" {
        readings.push(std::iter::once(('i', Mark::None)).chain(group.iter().copied()).collect());
    }
    groups().iter().any(|g| {
        readings.iter().any(|r| group_matches(g, r, complete, final_.is_empty()))
            && final_fits(g, &final_, complete)
            && initial_fits(&initial, g)
    })
}

fn group_matches(g: &Group, group: &[(char, Mark)], complete: bool, no_final: bool) -> bool {
    let longer_ok = !complete && no_final;
    if g.letters.len() < group.len() || (g.letters.len() > group.len() && !longer_ok) {
        return false;
    }
    group.iter().zip(&g.letters).all(|(&(base, mark), &(gb, gm))| {
        // Marks can still be added to a letter without one while typing.
        base == gb && (mark == gm || (!complete && mark == Mark::None))
    })
}

fn final_fits(g: &Group, final_: &str, complete: bool) -> bool {
    if final_.is_empty() {
        return g.open || !complete;
    }
    g.finals.iter().any(|f| *f == final_ || (!complete && f.starts_with(final_)))
}

fn initial_fits(initial: &str, g: &Group) -> bool {
    let (first, first_mark) = g.letters[0];
    let front = matches!(first, 'i' | 'e' | 'y');
    let ok = match initial {
        "k" | "gh" | "ngh" => front,
        "c" | "ng" => !front,
        "g" => !front || first == 'i',
        _ => true,
    };
    if !ok {
        return false;
    }
    let second = g.letters.get(1).copied();
    if first == 'i' && second == Some(('e', Mark::Circumflex)) && initial.is_empty() {
        return false; // iê needs an initial (yê otherwise)
    }
    if first == 'y' && first_mark == Mark::None && second == Some(('e', Mark::Circumflex)) {
        return initial.is_empty() || initial == "qu";
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(s: &str) -> (Vec<Letter>, Tone) {
        let mut tone = Tone::None;
        let letters = s
            .chars()
            .map(|c| match decompose(c) {
                Some(p) => {
                    if p.tone != Tone::None {
                        tone = p.tone;
                    }
                    Letter::marked(p.base, p.mark, p.upper)
                }
                None => Letter::plain(c),
            })
            .collect();
        (letters, tone)
    }

    fn valid(s: &str) -> bool {
        let (l, t) = word(s);
        check(&l, t, true, false)
    }

    fn acceptable(s: &str) -> bool {
        let (l, t) = word(s);
        check(&l, t, false, false)
    }

    #[test]
    fn valid_words() {
        for w in [
            "tiếng", "việt", "người", "đường", "quốc", "giờ", "gì", "gìn", "già", "khuyên", "khuya", "nghiêng",
            "thuở", "của", "quý", "yêu", "yên", "khuỷu", "ngoài", "hoà", "hòa", "oán", "xoong", "uống", "ếch",
            "huynh", "quyết", "giữa", "a", "ý", "ạch", "boong", "giếng", "giêng", "giềng", "giết", "giệt",
        ] {
            assert!(valid(w), "{w}");
        }
    }

    #[test]
    fn invalid_words() {
        for w in ["â", "ưin", "tồt", "kan", "ce", "ngi", "tyên", "iên", "qa", "đđ", "ưh", "cáe", "bầnna"] {
            assert!(!valid(w), "{w}");
        }
    }

    #[test]
    fn acceptable_prefixes() {
        for w in ["tuong", "ng", "ngh", "q", "qu", "â", "u", "tiê", "ưo", "nghiê", "gi"] {
            assert!(acceptable(w), "{w}");
        }
        for w in ["ưin", "cáe", "kan", "pr"] {
            assert!(!acceptable(w), "{w}");
        }
    }

    #[test]
    fn tone_positions() {
        let pos = |s: &str, modern: bool| {
            let (l, _) = word(s);
            tone_position(&l, modern)
        };
        assert_eq!(pos("hoa", false), Some(1));
        assert_eq!(pos("hoa", true), Some(2));
        assert_eq!(pos("hoan", false), Some(2));
        assert_eq!(pos("nguoi", false), Some(3));
        assert_eq!(pos("ngươi", false), Some(3));
        assert_eq!(pos("tiêng", false), Some(2));
        assert_eq!(pos("quy", false), Some(2));
        assert_eq!(pos("gi", false), Some(1));
        assert_eq!(pos("gia", false), Some(2));
        assert_eq!(pos("khuyu", false), Some(3));
        assert_eq!(pos("thuy", true), Some(3));
        assert_eq!(pos("thuy", false), Some(2));
    }
}
