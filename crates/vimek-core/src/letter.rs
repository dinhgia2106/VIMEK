//! Vietnamese letters: a base letter, a mark (circumflex, breve, horn, stroke) and, for vowels,
//! a tone. Conversions between letters and Unicode characters.

/// The tone of a syllable.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub enum Tone {
    #[default]
    None,
    /// sắc: á
    Acute,
    /// huyền: à
    Grave,
    /// hỏi: ả
    Hook,
    /// ngã: ã
    Tilde,
    /// nặng: ạ
    Dot,
}

impl Tone {
    pub(crate) const ALL: [Tone; 6] = [Tone::None, Tone::Acute, Tone::Grave, Tone::Hook, Tone::Tilde, Tone::Dot];

    fn index(self) -> usize {
        self as usize
    }

    /// The combining character Unicode uses for this tone.
    pub(crate) fn combining(self) -> Option<char> {
        match self {
            Tone::None => None,
            Tone::Acute => Some('\u{301}'),
            Tone::Grave => Some('\u{300}'),
            Tone::Hook => Some('\u{309}'),
            Tone::Tilde => Some('\u{303}'),
            Tone::Dot => Some('\u{323}'),
        }
    }

    pub(crate) fn from_combining(c: char) -> Option<Tone> {
        Some(match c {
            '\u{301}' | '\u{341}' => Tone::Acute,
            '\u{300}' | '\u{340}' => Tone::Grave,
            '\u{309}' => Tone::Hook,
            '\u{303}' => Tone::Tilde,
            '\u{323}' => Tone::Dot,
            _ => return None,
        })
    }
}

/// A mark that changes a base letter.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub enum Mark {
    #[default]
    None,
    /// â ê ô
    Circumflex,
    /// ă
    Breve,
    /// ơ ư
    Horn,
    /// đ
    Stroke,
}

impl Mark {
    pub(crate) fn combining(self) -> Option<char> {
        match self {
            Mark::Circumflex => Some('\u{302}'),
            Mark::Breve => Some('\u{306}'),
            Mark::Horn => Some('\u{31B}'),
            Mark::None | Mark::Stroke => None,
        }
    }

    pub(crate) fn from_combining(c: char) -> Option<Mark> {
        Some(match c {
            '\u{302}' => Mark::Circumflex,
            '\u{306}' => Mark::Breve,
            '\u{31B}' => Mark::Horn,
            _ => return None,
        })
    }
}

/// Where a lone vowel came from, so repeating the key that created it can undo it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum Origin {
    #[default]
    None,
    /// Lone `ư`/`Ư` typed with Telex `w`/`W`.
    LoneW,
    /// `ơ`/`Ơ`/`ư`/`Ư` typed with Telex `[`/`{`/`]`/`}`.
    Bracket(char),
}

/// One letter of a word as the engine holds it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Letter {
    /// Lowercase base: an ASCII letter, or for a literal character the character itself.
    pub base: char,
    pub mark: Mark,
    pub upper: bool,
    pub origin: Origin,
}

impl Letter {
    pub fn plain(c: char) -> Letter {
        let upper = c.is_uppercase();
        let base = if c.is_ascii_alphabetic() { c.to_ascii_lowercase() } else { c };
        Letter { base, mark: Mark::None, upper, origin: Origin::None }
    }

    pub fn marked(base: char, mark: Mark, upper: bool) -> Letter {
        Letter { base, mark, upper, origin: Origin::None }
    }

    pub fn is_vowel(&self) -> bool {
        matches!(self.base, 'a' | 'e' | 'i' | 'o' | 'u' | 'y')
    }

    pub fn is_ascii_letter(&self) -> bool {
        self.base.is_ascii_lowercase()
    }

    pub fn is_consonant(&self) -> bool {
        self.is_ascii_letter() && !self.is_vowel()
    }

    /// Whether `mark` exists for this base letter.
    pub fn accepts(&self, mark: Mark) -> bool {
        match mark {
            Mark::None => true,
            Mark::Circumflex => matches!(self.base, 'a' | 'e' | 'o'),
            Mark::Breve => self.base == 'a',
            Mark::Horn => matches!(self.base, 'o' | 'u'),
            Mark::Stroke => self.base == 'd',
        }
    }

    /// The Unicode character for this letter carrying `tone` (ignored on consonants).
    pub fn to_char(&self, tone: Tone) -> char {
        let lower = if self.is_vowel() {
            vowel_char(self.base, self.mark, tone)
        } else if self.base == 'd' && self.mark == Mark::Stroke {
            'đ'
        } else {
            self.base
        };
        if self.upper {
            upper(lower)
        } else {
            lower
        }
    }
}

/// Rows of precomposed vowels: base with mark, then the five tones in `Tone` order.
const VOWELS: [(char, Mark, [char; 6]); 12] = [
    ('a', Mark::None, ['a', 'á', 'à', 'ả', 'ã', 'ạ']),
    ('a', Mark::Breve, ['ă', 'ắ', 'ằ', 'ẳ', 'ẵ', 'ặ']),
    ('a', Mark::Circumflex, ['â', 'ấ', 'ầ', 'ẩ', 'ẫ', 'ậ']),
    ('e', Mark::None, ['e', 'é', 'è', 'ẻ', 'ẽ', 'ẹ']),
    ('e', Mark::Circumflex, ['ê', 'ế', 'ề', 'ể', 'ễ', 'ệ']),
    ('i', Mark::None, ['i', 'í', 'ì', 'ỉ', 'ĩ', 'ị']),
    ('o', Mark::None, ['o', 'ó', 'ò', 'ỏ', 'õ', 'ọ']),
    ('o', Mark::Circumflex, ['ô', 'ố', 'ồ', 'ổ', 'ỗ', 'ộ']),
    ('o', Mark::Horn, ['ơ', 'ớ', 'ờ', 'ở', 'ỡ', 'ợ']),
    ('u', Mark::None, ['u', 'ú', 'ù', 'ủ', 'ũ', 'ụ']),
    ('u', Mark::Horn, ['ư', 'ứ', 'ừ', 'ử', 'ữ', 'ự']),
    ('y', Mark::None, ['y', 'ý', 'ỳ', 'ỷ', 'ỹ', 'ỵ']),
];

fn vowel_char(base: char, mark: Mark, tone: Tone) -> char {
    VOWELS
        .iter()
        .find(|(b, m, _)| *b == base && *m == mark)
        .or_else(|| VOWELS.iter().find(|(b, m, _)| *b == base && *m == Mark::None))
        .map(|(_, _, row)| row[tone.index()])
        .unwrap_or(base)
}

pub(crate) fn upper(c: char) -> char {
    let mut it = c.to_uppercase();
    match (it.next(), it.next()) {
        (Some(u), None) => u,
        _ => c,
    }
}

pub(crate) fn lower(c: char) -> char {
    let mut it = c.to_lowercase();
    match (it.next(), it.next()) {
        (Some(l), None) => l,
        _ => c,
    }
}

/// A Vietnamese character taken apart: lowercase ASCII base, mark, tone, case.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Parts {
    pub base: char,
    pub mark: Mark,
    pub tone: Tone,
    pub upper: bool,
}

impl Parts {
    pub fn compose(&self) -> char {
        let letter = Letter::marked(self.base, self.mark, self.upper);
        letter.to_char(self.tone)
    }
}

/// Takes a precomposed Vietnamese letter (or an ASCII letter) apart.
pub(crate) fn decompose(c: char) -> Option<Parts> {
    let is_upper = c.is_uppercase();
    let l = lower(c);
    if l.is_ascii_lowercase() {
        return Some(Parts { base: l, mark: Mark::None, tone: Tone::None, upper: is_upper });
    }
    if l == 'đ' {
        return Some(Parts { base: 'd', mark: Mark::Stroke, tone: Tone::None, upper: is_upper });
    }
    for (base, mark, row) in VOWELS.iter() {
        if let Some(i) = row.iter().position(|&x| x == l) {
            return Some(Parts { base: *base, mark: *mark, tone: Tone::ALL[i], upper: is_upper });
        }
    }
    None
}

/// Every Vietnamese letter with every tone, lowercase then uppercase, plus đ/Đ.
pub(crate) fn all_vietnamese_letters() -> impl Iterator<Item = char> {
    let lowers: Vec<char> = VOWELS.iter().flat_map(|(_, _, row)| row.iter().copied()).chain(['đ']).collect();
    let uppers: Vec<char> = lowers.iter().map(|&c| upper(c)).collect();
    lowers.into_iter().chain(uppers)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compose_and_decompose_agree() {
        for c in all_vietnamese_letters() {
            let p = decompose(c).unwrap();
            assert_eq!(p.compose(), c);
        }
    }

    #[test]
    fn letters() {
        assert_eq!(Letter::marked('o', Mark::Horn, false).to_char(Tone::Grave), 'ờ');
        assert_eq!(Letter::marked('d', Mark::Stroke, true).to_char(Tone::Acute), 'Đ');
        assert_eq!(Letter::marked('a', Mark::Circumflex, true).to_char(Tone::Dot), 'Ậ');
    }
}
