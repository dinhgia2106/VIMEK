//! Model suggestions next to Telex and VNI: platform-independent state.
//!
//! The user types a chunk (the text since the last space): one word without marks, or several
//! words without spaces (`homnaytroidepqua`). A local model proposes the segmented, marked forms
//! and the user takes one with a digit; Space is an ordinary space. `SuggestRun` mirrors the text
//! the input method has put on screen since the last break, so the platform layer knows exactly
//! which characters to replace, and keeps the keys the user pressed for the chunk: the Telex
//! engine may turn letters of an unspaced chunk into marks (`anhsang` shows as `ánhang`).

/// Longer runs drop their oldest characters; the model was trained on single sentences.
pub const MAX_CHARS: usize = 192;
/// Context sent with a request: the last characters before the chunk.
pub const CONTEXT_CHARS: usize = 64;

fn is_letter(c: char) -> bool {
    // Latin letters and the precomposed Vietnamese range (Latin-1 to Latin Extended Additional).
    let u = c as u32;
    c.is_ascii_alphabetic() || ((0xC0..=0x1EF9).contains(&u) && u != 0xD7 && u != 0xF7)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SuggestRun {
    method: crate::InputMethod,
    screen: Vec<char>,
    raw: Vec<char>,
    locked: usize,
}

/// A replacement: delete `backspaces` characters, then type `insert`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Replacement {
    pub backspaces: usize,
    pub insert: String,
}

impl SuggestRun {
    pub fn new() -> SuggestRun {
        SuggestRun::default()
    }

    /// A different input method starts a new run; its keys have a different meaning.
    pub fn set_method(&mut self, method: crate::InputMethod) {
        if self.method != method {
            self.reset();
            self.method = method;
        }
    }

    pub fn reset(&mut self) {
        self.screen.clear();
        self.raw.clear();
        self.locked = 0;
    }

    /// A character the input method put on screen (typed, or sent by the engine).
    pub fn append(&mut self, c: char) {
        self.screen.push(c);
        if c == ' ' {
            self.raw.clear();
        }
        self.trim();
    }

    pub fn append_str(&mut self, s: &str) {
        for c in s.chars() {
            self.append(c);
        }
    }

    /// Characters removed from the end of the screen text. Removing more than the run holds means
    /// the screen no longer matches, so the run resets.
    pub fn erase(&mut self, count: usize) {
        if count > self.screen.len() {
            self.reset();
            return;
        }
        self.screen.truncate(self.screen.len() - count);
        self.locked = self.locked.min(self.screen.len());
    }

    /// A key the user pressed in the chunk: a character, `'\u{8}'` for Backspace; `' '` ends it.
    pub fn key(&mut self, c: char) {
        match c {
            '\u{8}' => {
                self.raw.pop();
            }
            ' ' => self.raw.clear(),
            _ => self.raw.push(c),
        }
    }

    /// Nothing before the current end may change any more (a choice was made, or Esc).
    pub fn lock_all(&mut self) {
        self.locked = self.screen.len();
        self.raw.clear();
    }

    pub fn screen(&self) -> String {
        self.screen.iter().collect()
    }

    pub fn raw(&self) -> String {
        self.raw.iter().collect()
    }

    /// The letters the model reads for the chunk. When the chunk shows no Vietnamese marks, what
    /// is on screen is what the person meant: Telex keys that undid a mark (`ww` for a plain `w`,
    /// `aaa` for `aa`) must not reach the model twice. When the screen carries marks the engine may
    /// have made from letters of an unspaced chunk (`anhsang` shows as `ánhang`), the keys tell more.
    /// VNI instead reads the screen without marks, since its digit keys are composition commands.
    pub fn model_raw(&self) -> String {
        let window = self.window();
        if self.method == crate::InputMethod::Vni {
            // VNI mark keys are digits, not letters in an unspaced chunk. Read the composed
            // screen so consumed digits disappear and literal digits/undo keys stay literal.
            crate::convert::strip_marks(&window)
        } else if !window.is_empty() && window.is_ascii() {
            window
        } else {
            self.raw()
        }
    }

    pub fn is_empty(&self) -> bool {
        self.screen.is_empty()
    }

    /// True while the last character belongs to a word or trailing clause punctuation on an active word chunk.
    pub fn ends_in_word(&self) -> bool {
        if self.screen.len() <= self.locked {
            return false;
        }
        if self.screen.last().is_some_and(|&c| is_letter(c)) {
            return true;
        }
        let start = self.window_start();
        let win = &self.screen[start..];
        let mut p = win.len();
        while p > 0 && matches!(win[p - 1], '?' | '!' | '.' | ',' | ';' | ':') {
            p -= 1;
        }
        let punct_len = win.len() - p;
        p >= 2
            && (1..=3).contains(&punct_len)
            && is_letter(win[p - 1])
            && win[..p].iter().all(|&c| is_letter(c) || c == ',')
    }

    /// First character a suggestion may change: the start of the chunk (after the last space),
    /// never before the locked part.
    pub fn window_start(&self) -> usize {
        let mut i = self.screen.len();
        while i > self.locked && self.screen[i - 1] != ' ' {
            i -= 1;
        }
        i
    }

    pub fn window(&self) -> String {
        self.screen[self.window_start()..].iter().collect()
    }

    /// Up to `CONTEXT_CHARS` of screen text before the chunk.
    pub fn context(&self) -> String {
        let start = self.window_start();
        self.screen[start.saturating_sub(CONTEXT_CHARS)..start].iter().collect()
    }

    /// Identifies one request: input method, context, chunk on screen and keys.
    pub fn request_key(&self) -> String {
        format!("{}\u{1f}{}\u{1f}{}\u{1f}{}", self.method.name(), self.context(), self.window(), self.raw())
    }

    /// Distinct non-empty candidates, at most `limit`, best first.
    pub fn distinct(candidates: &[String], limit: usize) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for c in candidates {
            if c.is_empty() || out.contains(c) {
                continue;
            }
            out.push(c.clone());
            if out.len() >= limit {
                break;
            }
        }
        out
    }

    /// Shows `text` in place of the chunk; its length may differ (spaces are added). Returns what
    /// to delete and type; the shared prefix is left alone.
    pub fn replace_window(&mut self, text: &str) -> Replacement {
        let start = self.window_start();
        let new: Vec<char> = text.chars().collect();
        let old = &self.screen[start..];
        let same = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
        let r = Replacement { backspaces: old.len() - same, insert: new[same..].iter().collect() };
        self.screen.truncate(start);
        self.screen.extend(new);
        self.raw.clear();
        self.trim();
        r
    }

    fn trim(&mut self) {
        if self.screen.len() <= MAX_CHARS {
            return;
        }
        let n = self.screen.len() - MAX_CHARS;
        self.screen.drain(..n);
        self.locked = self.locked.saturating_sub(n);
    }
}

/// Proper nouns the model writes in lowercase, shown and typed with their capitals.
const PROPER_NOUNS: &[(&str, &str)] = &[("việt nam", "Việt Nam")];

/// `text` with the proper nouns above capitalised where they stand as whole words.
pub fn proper_case(text: &str) -> String {
    let mut out = text.to_string();
    for (lower, proper) in PROPER_NOUNS {
        let mut result = String::with_capacity(out.len());
        let mut rest = out.as_str();
        while let Some(at) = rest.find(lower) {
            let before_ok = rest[..at].chars().next_back().map_or(result.chars().next_back().map_or(true, |c| !c.is_alphanumeric()), |c| !c.is_alphanumeric());
            let after = &rest[at + lower.len()..];
            let after_ok = after.chars().next().map_or(true, |c| !c.is_alphanumeric());
            result.push_str(&rest[..at]);
            result.push_str(if before_ok && after_ok { proper } else { lower });
            rest = after;
        }
        result.push_str(rest);
        out = result;
    }
    out
}

// ---------------------------------------------------------------- JSON

fn put_json_string(out: &mut String, text: &str) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

/// Body of `POST /chunk` for the local suggestion server.
pub fn chunk_json(context: &str, screen: &str, raw: &str, k: usize) -> String {
    let mut out = String::from("{\"context\":");
    put_json_string(&mut out, context);
    out.push_str(",\"screen\":");
    put_json_string(&mut out, screen);
    out.push_str(",\"raw\":");
    put_json_string(&mut out, raw);
    out.push_str(&format!(",\"k\":{k}}}"));
    out
}

/// Body of an elastic `POST /chunk` (`0..k` dynamic candidates with garbage pruning).
pub fn elastic_chunk_json(context: &str, screen: &str, raw: &str, k: usize) -> String {
    let mut out = String::from("{\"context\":");
    put_json_string(&mut out, context);
    out.push_str(",\"screen\":");
    put_json_string(&mut out, screen);
    out.push_str(",\"raw\":");
    put_json_string(&mut out, raw);
    out.push_str(&format!(",\"k\":{k},\"elastic\":true}}"));
    out
}

/// Body of an explicit `POST /select`. Displaying a candidate must not call this endpoint.
pub fn selection_json(context: &str, raw: &str, candidate: &str) -> String {
    selection_choice_json(context, raw, candidate, None)
}

/// Body of an explicit `POST /select` with an optional rejected top candidate.
pub fn selection_choice_json(
    context: &str,
    raw: &str,
    candidate: &str,
    rejected: Option<&str>,
) -> String {
    let mut out = String::from("{\"context\":");
    put_json_string(&mut out, context);
    out.push_str(",\"raw\":");
    put_json_string(&mut out, raw);
    out.push_str(",\"candidate\":");
    put_json_string(&mut out, candidate);
    if let Some(rej) = rejected.filter(|r| !r.is_empty() && *r != candidate) {
        out.push_str(",\"rejected\":");
        put_json_string(&mut out, rej);
    }
    out.push('}');
    out
}

/// Body of `POST /commit` for local continual adaptation on finished accented text.
pub fn commit_json(text: &str) -> String {
    let mut out = String::from("{\"text\":");
    put_json_string(&mut out, text);
    out.push('}');
    out
}

struct Reader<'a> {
    s: &'a [u8],
    i: usize,
}

impl Reader<'_> {
    fn skip_space(&mut self) {
        while self.i < self.s.len() && matches!(self.s[self.i], b' ' | b'\n' | b'\r' | b'\t') {
            self.i += 1;
        }
    }

    fn eat(&mut self, b: u8) -> bool {
        if self.s.get(self.i) == Some(&b) {
            self.i += 1;
            true
        } else {
            false
        }
    }

    fn hex4(&mut self) -> Option<u32> {
        let h = std::str::from_utf8(self.s.get(self.i..self.i + 4)?).ok()?;
        let v = u32::from_str_radix(h, 16).ok()?;
        self.i += 4;
        Some(v)
    }

    fn string(&mut self) -> Option<String> {
        if !self.eat(b'"') {
            return None;
        }
        let mut out = String::new();
        loop {
            let b = *self.s.get(self.i)?;
            match b {
                b'"' => {
                    self.i += 1;
                    return Some(out);
                }
                b'\\' => {
                    self.i += 1;
                    let e = *self.s.get(self.i)?;
                    self.i += 1;
                    match e {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{8}'),
                        b'f' => out.push('\u{c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let mut cp = self.hex4()?;
                            if (0xD800..0xDC00).contains(&cp) && self.s.get(self.i..self.i + 2) == Some(b"\\u") {
                                let save = self.i;
                                self.i += 2;
                                match self.hex4() {
                                    Some(lo) if (0xDC00..0xE000).contains(&lo) => {
                                        cp = 0x10000 + ((cp - 0xD800) << 10) + (lo - 0xDC00);
                                    }
                                    _ => self.i = save,
                                }
                            }
                            out.push(char::from_u32(cp).unwrap_or('\u{FFFD}'));
                        }
                        _ => return None,
                    }
                }
                _ => {
                    // One UTF-8 sequence.
                    let len = match b {
                        0x00..=0x7F => 1,
                        0xC0..=0xDF => 2,
                        0xE0..=0xEF => 3,
                        0xF0..=0xF7 => 4,
                        _ => return None,
                    };
                    let piece = std::str::from_utf8(self.s.get(self.i..self.i + len)?).ok()?;
                    out.push_str(piece);
                    self.i += len;
                }
            }
        }
    }
}

/// The reply's `"candidates"` list; `None` when the reply has none (an error reply).
pub fn parse_candidates(json: &str) -> Option<Vec<String>> {
    let at = json.find("\"candidates\"")? + "\"candidates\"".len();
    let mut r = Reader { s: json.as_bytes(), i: at };
    r.skip_space();
    if !r.eat(b':') {
        return None;
    }
    r.skip_space();
    if !r.eat(b'[') {
        return None;
    }
    r.skip_space();
    let mut out = Vec::new();
    if r.eat(b']') {
        return Some(out);
    }
    loop {
        out.push(r.string()?);
        r.skip_space();
        if r.eat(b',') {
            r.skip_space();
            continue;
        }
        return r.eat(b']').then_some(out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn type_text(run: &mut SuggestRun, text: &str) {
        for c in text.chars() {
            run.key(c);
            run.append(c);
        }
    }

    #[test]
    fn ends_in_word_accepts_trailing_clause_punctuation_on_word_chunk() {
        for text in ["toichua?", "muitoi?!", "toichua", "Hôm nay muitoi?"] {
            let mut run = SuggestRun::new();
            type_text(&mut run, text);
            assert!(run.ends_in_word(), "{text:?} should end in a word chunk");
        }
        for text in [" ", "...", "a?", "", "toichua ", "?!"] {
            let mut run = SuggestRun::new();
            type_text(&mut run, text);
            assert!(!run.ends_in_word(), "{text:?} should not end in a word chunk");
        }
        // A locked chunk never counts as an active word.
        let mut run = SuggestRun::new();
        type_text(&mut run, "toichua?");
        run.lock_all();
        assert!(!run.ends_in_word());
    }

    #[test]
    fn run_behaviour() {
        let mut run = SuggestRun::new();
        type_text(&mut run, "Hôm qua toi ");
        type_text(&mut run, "homnaytroi");
        assert!(run.ends_in_word());
        assert_eq!(run.window(), "homnaytroi");
        assert_eq!(run.context(), "Hôm qua toi ");
        assert_eq!(run.raw(), "homnaytroi");

        let r = run.replace_window("hôm nay trời");
        assert_eq!(r, Replacement { backspaces: 9, insert: "ôm nay trời".into() });
        assert_eq!(run.screen(), "Hôm qua toi hôm nay trời");
        assert!(run.raw().is_empty());
        assert_eq!(run.window(), "trời");

        type_text(&mut run, " ");
        assert!(!run.ends_in_word() && run.raw().is_empty());

        run.reset();
        for c in "anhs".chars() {
            run.key(c);
        }
        run.append_str("ánh");
        run.key('a');
        run.append('a');
        assert_eq!((run.window(), run.raw()), ("ánha".into(), "anhsa".into()));
        run.key('\u{8}');
        run.erase(1);
        assert_eq!((run.window(), run.raw()), ("ánh".into(), "anhs".into()));

        run.lock_all();
        assert!(run.window().is_empty() && !run.ends_in_word() && run.raw().is_empty());
        run.erase(1000);
        assert!(run.is_empty());

        for _ in 0..100 {
            type_text(&mut run, "ab ");
        }
        assert_eq!(run.screen().chars().count(), MAX_CHARS);
        type_text(&mut run, "xyz");
        assert_eq!(run.context().chars().count(), CONTEXT_CHARS);

        let d = SuggestRun::distinct(&["a".into(), "".into(), "a".into(), "b".into(), "c".into()], 2);
        assert_eq!(d, vec!["a".to_string(), "b".to_string()]);
    }

    #[test]
    fn the_model_reads_what_a_plain_chunk_shows() {
        let mut run = SuggestRun::new();
        // Telex: `w` alone is ư, a second `w` gives the letter back.
        for c in "wwa".chars() {
            run.key(c);
        }
        run.append_str("wa");
        assert_eq!((run.raw(), run.model_raw()), ("wwa".into(), "wa".into()));
        // Marks on screen: the keys are the better reading.
        run.reset();
        for c in "anhsa".chars() {
            run.key(c);
        }
        run.append_str("ánha");
        assert_eq!(run.model_raw(), "anhsa");
    }

    #[test]
    fn proper_nouns() {
        assert_eq!(proper_case("yêu việt nam"), "yêu Việt Nam");
        assert_eq!(proper_case("việt nam, việt nam."), "Việt Nam, Việt Nam.");
        assert_eq!(proper_case("người việt namx"), "người việt namx");
        assert_eq!(proper_case("yêu viết nam"), "yêu viết nam");
    }

    #[test]
    fn json() {
        assert_eq!(chunk_json("Hôm ", "n\"ay", "na\\y", 5), "{\"context\":\"Hôm \",\"screen\":\"n\\\"ay\",\"raw\":\"na\\\\y\",\"k\":5}");
        let parsed = parse_candidates("{\"candidates\": [\"hôm nay\", \"h\\u00f4m\\\"\"], \"telex\": false, \"ms\": 3.1}");
        assert_eq!(parsed, Some(vec!["hôm nay".to_string(), "hôm\"".to_string()]));
        assert_eq!(parse_candidates("{\"candidates\":[],\"telex\":true}"), Some(vec![]));
        assert_eq!(parse_candidates("{\"detail\":\"no\"}"), None);
    }
}
