//! Turning keys into aggregate counts, and counts into a batch (`docs/data-sharing.md`,
//! "Aggregates" and "Thresholds before sending").
//!
//! The platform calls [`Collector::key`] for every key it handled while collection is allowed,
//! with what the key changed on screen (characters deleted, text typed). The collector mirrors
//! only the token being typed; finished tokens become counts and the text itself is dropped.

use crate::token::{clean_token, is_latin_letter, is_phrase};
use crate::{
    rfc3339, Category, ACTIVE_GAP_MS, CHAIN_PAUSE_SECS, MAX_CORRECTIONS, MAX_FIELD_CHARS, MAX_INPUT_CHARS, MAX_NGRAMS,
    MAX_SUGGESTIONS, MIN_LOCAL_COUNT, SCHEMA,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Largest count sent (the server refuses more).
const MAX_SENT_COUNT: u64 = 1_000_000_000;
/// Largest batch body, in bytes (the server refuses more than 256 KiB).
pub const MAX_BATCH_BYTES: usize = 250_000;
/// Key separator in the count maps (tokens never contain it).
const SEP: char = '\t';

/// A key the platform handled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    /// A character key; `passed` when the key itself also reached the application.
    Char { c: char, passed: bool },
    /// Backspace; `passed` when it reached the application (deleting one character).
    Backspace { passed: bool },
    /// Escape (VIMEK may restore what was typed).
    Escape,
}

/// Habit counters of a batch.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Habits {
    pub tokens: u64,
    pub keystrokes: u64,
    pub backspaces: u64,
    pub escape_restores: u64,
    pub tone_mid: u64,
    pub tone_end: u64,
    pub active_seconds: u64,
    pub chars: u64,
    pub suggestions_shown: u64,
}

/// Typing settings sent with a batch.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BatchSettings {
    pub method: String,
    pub charset: String,
    pub modern_tone: bool,
    pub spell_check: bool,
    pub quick_telex: bool,
    pub ai_suggest: bool,
}

/// What the platform adds to the counts to make a batch.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Header {
    pub install_id: String,
    pub app_version: String,
    pub terms_version: u32,
    pub settings: BatchSettings,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ngram {
    pub g: String,
    pub n: u8,
    pub c: Category,
    pub k: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Correction {
    pub from: String,
    pub to: String,
    pub c: Category,
    pub k: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Accepted {
    pub ctx: String,
    pub input: String,
    pub choice: String,
    pub rank: u8,
    pub k: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dismissed {
    pub len: String,
    pub k: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Suggestions {
    pub accepted: Vec<Accepted>,
    pub dismissed: Vec<Dismissed>,
}

/// One batch, exactly the JSON body of `POST /ingest`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Batch {
    pub schema: u32,
    pub install_id: String,
    pub app_version: String,
    pub terms_version: u32,
    pub period_start: String,
    pub period_end: String,
    pub settings: BatchSettings,
    pub habits: Habits,
    pub ngrams: Vec<Ngram>,
    pub corrections: Vec<Correction>,
    pub suggestions: Suggestions,
}

const BUCKETS: [&str; 4] = ["1-4", "5-8", "9-16", "17+"];

fn bucket(len: usize) -> usize {
    match len {
        0..=4 => 0,
        5..=8 => 1,
        9..=16 => 2,
        _ => 3,
    }
}

/// The token being typed and the n-gram chain: never stored, never sent.
#[derive(Clone, Debug, Default)]
struct Tracker {
    /// The token on screen since the last whitespace, as far as VIMEK saw it.
    cur: String,
    /// The mirror is unreliable (a deletion reached past the token): drop the token.
    unknown: bool,
    /// The token before the first Backspace typed in it.
    before_edit: Option<String>,
    /// Keys that changed the token, and the one that first gave it a tone mark.
    edits: u32,
    tone_at: Option<u32>,
    /// The previous tokens of the chain (at most 2).
    chain: Vec<String>,
    category: Option<Category>,
    last_key_ms: Option<u64>,
}

/// Aggregate counts of the current period, plus the transient tracker.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Collector {
    /// Unix seconds when the period began.
    period_start: u64,
    /// `category \t n \t gram`
    ngrams: BTreeMap<String, u64>,
    /// `category \t from \t to`
    corrections: BTreeMap<String, u64>,
    /// `ctx \t input \t choice \t rank`
    accepted: BTreeMap<String, u64>,
    dismissed: [u64; 4],
    habits: Habits,
    active_ms: u64,
    #[serde(skip)]
    tracker: Tracker,
}

impl Collector {
    /// An empty collector whose period starts at `now` (Unix seconds).
    pub fn new(now: u64) -> Collector {
        Collector { period_start: now, ..Default::default() }
    }

    pub fn period_start(&self) -> u64 {
        self.period_start
    }

    /// Nothing was counted in this period.
    pub fn is_empty(&self) -> bool {
        self.habits.keystrokes == 0 && self.habits.suggestions_shown == 0 && self.accepted.is_empty() && self.dismissed == [0; 4]
    }

    /// A key handled in `category` at `now_ms` (Unix milliseconds): the key, then the characters
    /// VIMEK deleted and the text it typed in its place.
    pub fn key(&mut self, now_ms: u64, category: Category, input: Input, backspaces: usize, text: &str) {
        let h = &mut self.habits;
        h.keystrokes += 1;
        if let Some(last) = self.tracker.last_key_ms {
            let gap = now_ms.saturating_sub(last);
            if gap < ACTIVE_GAP_MS {
                self.active_ms += gap;
            }
            if gap > CHAIN_PAUSE_SECS * 1000 {
                self.tracker.chain.clear();
            }
        }
        self.tracker.last_key_ms = Some(now_ms);
        if self.tracker.category != Some(category) {
            if self.tracker.category.is_some() {
                self.discard();
            }
            self.tracker.category = Some(category);
        }

        let mut erase = backspaces;
        let mut typed: String = text.into();
        match input {
            Input::Char { c, passed } => {
                if passed {
                    typed.push(c);
                }
            }
            Input::Backspace { passed } => {
                self.habits.backspaces += 1;
                if self.tracker.before_edit.is_none() && !self.tracker.cur.is_empty() && !self.tracker.unknown {
                    self.tracker.before_edit = Some(self.tracker.cur.clone());
                }
                erase += usize::from(passed);
            }
            Input::Escape => {
                if backspaces > 0 || !text.is_empty() {
                    self.habits.escape_restores += 1;
                }
            }
        }

        let t = &mut self.tracker;
        if erase > 0 {
            let have = t.cur.chars().count();
            if erase > have {
                // Reached into the previous token: the chain breaks and the screen is unknown.
                t.chain.clear();
                t.cur.clear();
                t.unknown = true;
            } else {
                let keep = have - erase;
                t.cur = t.cur.chars().take(keep).collect();
            }
        }
        // Keys that change the token itself (not the whitespace ending it) count as edits.
        if erase > 0 || typed.chars().any(|ch| !ch.is_whitespace()) {
            t.edits += 1;
        }
        for ch in typed.chars() {
            self.habits.chars += 1;
            if ch.is_whitespace() {
                self.finish();
            } else {
                let t = &mut self.tracker;
                t.cur.push(ch);
                if t.tone_at.is_none() && has_tone(ch) {
                    t.tone_at = Some(t.edits);
                }
            }
        }
    }

    /// Enter, Tab, a click, a navigation key: the token being typed ends, and so does the chain.
    pub fn boundary(&mut self) {
        self.finish();
        self.tracker.chain.clear();
    }

    /// The token being typed is dropped uncounted and the chain breaks: the focus moved to a field
    /// that must not be collected (a password field, an excluded application), or another window.
    pub fn discard(&mut self) {
        let t = &mut self.tracker;
        t.chain.clear();
        Self::reset_token(t);
    }

    /// Whether `text` is exactly the token being typed, as far as the collector saw it.
    pub fn current_is(&self, text: &str) -> bool {
        !self.tracker.unknown && !text.is_empty() && self.tracker.cur == text
    }

    /// The suggestion list was shown.
    pub fn suggestion_shown(&mut self) {
        self.habits.suggestions_shown += 1;
    }

    /// The suggestion list was dismissed for the chunk being typed.
    pub fn suggestion_dismissed(&mut self) {
        let len = self.tracker.cur.chars().count();
        if len > 0 && !self.tracker.unknown {
            self.dismissed[bucket(len)] += 1;
        }
    }

    /// Suggestion `rank` (1-5) was chosen for the chunk being typed (the token on screen, typed
    /// without spaces) and replaced it with `choice` and a space. The chunk is dropped; the chosen
    /// words count as typed tokens.
    pub fn suggestion_accepted(&mut self, choice: &str, rank: u8) {
        let choice = choice.to_lowercase();
        let input = self.tracker.cur.clone();
        let chunk_ok = !input.is_empty()
            && input.chars().count() <= MAX_INPUT_CHARS
            && input.chars().all(is_latin_letter)
            && !self.tracker.unknown;
        let choice_ok = is_phrase(&choice) && choice.chars().count() <= MAX_FIELD_CHARS;
        if !(chunk_ok && choice_ok && (1..=5).contains(&rank)) {
            // What is on screen now is not what the collector saw: start afresh.
            self.discard();
            return;
        }
        let ctx = self.tracker.chain.join(" ");
        *self.accepted.entry(format!("{ctx}{SEP}{input}{SEP}{choice}{SEP}{rank}")).or_default() += 1;
        Self::reset_token(&mut self.tracker);
        for word in choice.split(' ') {
            self.tracker.cur = word.into();
            self.tracker.edits = 1;
            self.finish();
        }
    }

    fn reset_token(t: &mut Tracker) {
        t.cur.clear();
        t.unknown = false;
        t.before_edit = None;
        t.edits = 0;
        t.tone_at = None;
    }

    /// The token on screen is complete.
    fn finish(&mut self) {
        let t = &mut self.tracker;
        if t.cur.is_empty() && !t.unknown {
            Self::reset_token(t);
            return;
        }
        let raw = std::mem::take(&mut t.cur);
        let unknown = t.unknown;
        let before = t.before_edit.take();
        let tone = t.tone_at.map(|at| at == t.edits);
        Self::reset_token(t);
        let cleaned = clean_token(&raw);
        let Some(token) = cleaned.token.filter(|_| !unknown) else {
            t.chain.clear();
            return;
        };
        if cleaned.breaks_before {
            t.chain.clear();
        }
        let cat = t.category.unwrap_or(Category::Other).as_str();
        self.habits.tokens += 1;
        match tone {
            Some(true) => self.habits.tone_end += 1,
            Some(false) => self.habits.tone_mid += 1,
            None => {}
        }
        let mut chain = std::mem::take(&mut self.tracker.chain);
        chain.push(token.clone());
        for n in 1..=chain.len().min(3) {
            let gram = chain[chain.len() - n..].join(" ");
            *self.ngrams.entry(format!("{cat}{SEP}{n}{SEP}{gram}")).or_default() += 1;
        }
        if let Some(from) = before.and_then(|b| clean_token(&b).token) {
            if from != token && from.chars().count() >= 2 {
                *self.corrections.entry(format!("{cat}{SEP}{from}{SEP}{token}")).or_default() += 1;
            }
        }
        if cleaned.breaks_after {
            chain.clear();
        } else if chain.len() > 2 {
            chain.remove(0);
        }
        self.tracker.chain = chain;
    }

    /// The batch for the period ending at `now` (Unix seconds), thresholds applied.
    pub fn batch(&self, header: &Header, now: u64) -> Batch {
        let clamp = |k: u64| k.min(MAX_SENT_COUNT);
        let mut ngrams: Vec<Ngram> = self
            .ngrams
            .iter()
            .filter(|(_, &k)| k >= u64::from(MIN_LOCAL_COUNT))
            .filter_map(|(key, &k)| {
                let mut p = key.splitn(3, SEP);
                let c = Category::parse(p.next()?)?;
                let n = p.next()?.parse().ok()?;
                Some(Ngram { g: p.next()?.into(), n, c, k: clamp(k) })
            })
            .collect();
        ngrams.sort_by(|a, b| b.k.cmp(&a.k).then_with(|| a.g.cmp(&b.g)).then_with(|| a.c.cmp(&b.c)));
        ngrams.truncate(MAX_NGRAMS);

        let mut corrections: Vec<Correction> = self
            .corrections
            .iter()
            .filter(|(_, &k)| k >= u64::from(MIN_LOCAL_COUNT))
            .filter_map(|(key, &k)| {
                let mut p = key.splitn(3, SEP);
                let c = Category::parse(p.next()?)?;
                Some(Correction { from: p.next()?.into(), to: p.next()?.into(), c, k: clamp(k) })
            })
            .collect();
        corrections.sort_by(|a, b| b.k.cmp(&a.k).then_with(|| (&a.from, &a.to, a.c).cmp(&(&b.from, &b.to, b.c))));
        corrections.truncate(MAX_CORRECTIONS);

        let mut accepted: Vec<Accepted> = self
            .accepted
            .iter()
            .filter_map(|(key, &k)| {
                let mut p = key.splitn(4, SEP);
                Some(Accepted {
                    ctx: p.next()?.into(),
                    input: p.next()?.into(),
                    choice: p.next()?.into(),
                    rank: p.next()?.parse().ok()?,
                    k: clamp(k),
                })
            })
            .collect();
        accepted.sort_by(|a, b| b.k.cmp(&a.k).then_with(|| (&a.ctx, &a.input, &a.choice, a.rank).cmp(&(&b.ctx, &b.input, &b.choice, b.rank))));
        accepted.truncate(MAX_SUGGESTIONS);

        let dismissed = BUCKETS
            .iter()
            .zip(self.dismissed)
            .filter(|(_, k)| *k > 0)
            .map(|(len, k)| Dismissed { len: (*len).into(), k: clamp(k) })
            .collect();

        let h = &self.habits;
        let habits = Habits {
            tokens: clamp(h.tokens),
            keystrokes: clamp(h.keystrokes),
            backspaces: clamp(h.backspaces),
            escape_restores: clamp(h.escape_restores),
            tone_mid: clamp(h.tone_mid),
            tone_end: clamp(h.tone_end),
            active_seconds: clamp(self.active_ms / 1000),
            chars: clamp(h.chars),
            suggestions_shown: clamp(h.suggestions_shown),
        };
        let mut batch = Batch {
            schema: SCHEMA,
            install_id: header.install_id.clone(),
            app_version: header.app_version.clone(),
            terms_version: header.terms_version,
            period_start: rfc3339(self.period_start),
            period_end: rfc3339(now.max(self.period_start)),
            settings: header.settings.clone(),
            habits,
            ngrams,
            corrections,
            suggestions: Suggestions { accepted, dismissed },
        };
        fit(&mut batch);
        batch
    }

    /// Starts a new period at `now`, keeping the token being typed and the chain.
    pub fn restart(&mut self, now: u64) {
        let tracker = std::mem::take(&mut self.tracker);
        *self = Collector::new(now);
        self.tracker = tracker;
    }
}

/// Drops the least frequent entries (n-grams first, then suggestions, then corrections) until the
/// JSON body fits in [`MAX_BATCH_BYTES`].
fn fit(batch: &mut Batch) {
    fn json_len<T: Serialize>(v: &T) -> usize {
        serde_json::to_vec(v).map_or(0, |v| v.len())
    }
    let mut total = json_len(batch);
    while total > MAX_BATCH_BYTES {
        let removed = if let Some(g) = batch.ngrams.pop() {
            json_len(&g)
        } else if let Some(a) = batch.suggestions.accepted.pop() {
            json_len(&a)
        } else if let Some(c) = batch.corrections.pop() {
            json_len(&c)
        } else {
            break;
        };
        // The entry and the comma before it.
        total = total.saturating_sub(removed + 1);
    }
}

/// Vowels carrying one of the five tone marks (precomposed, as VIMEK types them in Unicode).
const TONED: &str = "àáảãạằắẳẵặầấẩẫậèéẻẽẹềếểễệìíỉĩịòóỏõọồốổỗộờớởỡợùúủũụừứửữựỳýỷỹỵ\
ÀÁẢÃẠẰẮẲẴẶẦẤẨẪẬÈÉẺẼẸỀẾỂỄỆÌÍỈĨỊÒÓỎÕỌỒỐỔỖỘỜỚỞỠỢÙÚỦŨỤỪỨỬỮỰỲÝỶỸỴ";

fn has_tone(c: char) -> bool {
    TONED.contains(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    const T: u64 = 1_796_256_000_000;

    /// Types `s` as plain keys that reach the application unchanged.
    fn type_str(c: &mut Collector, s: &str) {
        for ch in s.chars() {
            c.key(T, Category::Chat, Input::Char { c: ch, passed: true }, 0, "");
        }
    }

    fn header() -> Header {
        Header { install_id: "id".into(), app_version: "1.2.0".into(), terms_version: 1, settings: BatchSettings::default() }
    }

    fn grams(c: &Collector) -> Vec<(String, u8, u64)> {
        let mut c = c.clone();
        // Count everything once to look at it.
        for v in c.ngrams.values_mut() {
            *v *= 3;
        }
        c.batch(&header(), 0).ngrams.into_iter().map(|g| (g.g, g.n, g.k / 3)).collect()
    }

    #[test]
    fn counts_unigrams_bigrams_trigrams() {
        let mut c = Collector::new(0);
        type_str(&mut c, "t đi ăn ");
        let mut g = grams(&c);
        g.sort();
        assert_eq!(
            g,
            vec![
                ("t".into(), 1, 1),
                ("t đi".into(), 2, 1),
                ("t đi ăn".into(), 3, 1),
                ("ăn".into(), 1, 1),
                ("đi".into(), 1, 1),
                ("đi ăn".into(), 2, 1),
            ]
        );
    }

    #[test]
    fn bad_tokens_and_punctuation_break_the_chain() {
        let mut c = Collector::new(0);
        type_str(&mut c, "gọi 0912 nhé. ok luôn ");
        let g: Vec<String> = grams(&c).into_iter().map(|g| g.0).collect();
        assert!(g.contains(&"nhé".into()) && g.contains(&"ok luôn".into()));
        assert!(!g.iter().any(|g| g.contains("0912") || g == "gọi nhé" || g == "nhé ok"));
    }

    #[test]
    fn threshold_and_limits() {
        let mut c = Collector::new(0);
        for _ in 0..2 {
            type_str(&mut c, "hiếm. ");
        }
        for _ in 0..3 {
            type_str(&mut c, "hay. ");
        }
        let b = c.batch(&header(), 10);
        assert_eq!(b.ngrams.iter().map(|g| g.g.as_str()).collect::<Vec<_>>(), vec!["hay"]);
        assert_eq!(b.period_start, "1970-01-01T00:00:00Z");
    }

    #[test]
    fn corrections_from_backspace() {
        let mut c = Collector::new(0);
        for _ in 0..3 {
            type_str(&mut c, "nghỉa");
            for _ in 0..2 {
                c.key(T, Category::Office, Input::Backspace { passed: true }, 0, "");
            }
            type_str(&mut c, "ĩa ");
        }
        // The category changed to office at the first Backspace: chat counts were discarded.
        let b = c.batch(&header(), 0);
        assert_eq!(b.corrections.len(), 0, "category change drops the token being edited");
        let mut c = Collector::new(0);
        for _ in 0..3 {
            type_str(&mut c, "nghỉa");
            for _ in 0..2 {
                c.key(T, Category::Chat, Input::Backspace { passed: true }, 0, "");
            }
            type_str(&mut c, "ĩa ");
        }
        let b = c.batch(&header(), 0);
        assert_eq!(b.corrections, vec![Correction { from: "nghỉa".into(), to: "nghĩa".into(), c: Category::Chat, k: 3 }]);
        assert_eq!(b.habits.backspaces, 6);
    }

    #[test]
    fn engine_replacements_are_mirrored() {
        let mut c = Collector::new(0);
        // Telex "vieetj ": VIMEK rewrites the word as keys come.
        c.key(T, Category::Chat, Input::Char { c: 'v', passed: true }, 0, "");
        c.key(T, Category::Chat, Input::Char { c: 'i', passed: true }, 0, "");
        c.key(T, Category::Chat, Input::Char { c: 'e', passed: true }, 0, "");
        c.key(T, Category::Chat, Input::Char { c: 'e', passed: false }, 1, "ê");
        c.key(T, Category::Chat, Input::Char { c: 't', passed: true }, 0, "");
        c.key(T, Category::Chat, Input::Char { c: 'j', passed: false }, 2, "ệt");
        c.key(T, Category::Chat, Input::Char { c: ' ', passed: true }, 0, "");
        assert_eq!(grams(&c), vec![("việt".into(), 1, 1)]);
        assert_eq!((c.habits.tone_end, c.habits.tone_mid), (1, 0));
    }

    #[test]
    fn tone_mid() {
        let mut c = Collector::new(0);
        type_str(&mut c, "nghĩa ");
        assert_eq!((c.habits.tone_end, c.habits.tone_mid), (0, 1));
    }

    #[test]
    fn backspace_into_previous_token_drops_and_breaks() {
        let mut c = Collector::new(0);
        type_str(&mut c, "xin ");
        c.key(T, Category::Chat, Input::Backspace { passed: true }, 0, "");
        c.key(T, Category::Chat, Input::Backspace { passed: true }, 0, "");
        type_str(&mut c, "a chào ");
        let g: Vec<String> = grams(&c).into_iter().map(|g| g.0).collect();
        assert_eq!(g.iter().filter(|g| g.contains("chào")).count(), 1, "{g:?}");
        assert!(!g.contains(&"xa".into()));
    }

    #[test]
    fn pause_breaks_chain() {
        let mut c = Collector::new(0);
        c.key(T, Category::Chat, Input::Char { c: 'a', passed: true }, 0, "");
        c.key(T, Category::Chat, Input::Char { c: ' ', passed: true }, 0, "");
        c.key(T + 31_000, Category::Chat, Input::Char { c: 'b', passed: true }, 0, "");
        c.key(T + 31_000, Category::Chat, Input::Char { c: ' ', passed: true }, 0, "");
        let g: Vec<String> = grams(&c).into_iter().map(|g| g.0).collect();
        assert!(!g.contains(&"a b".into()));
        assert_eq!(c.batch(&header(), 0).habits.active_seconds, 0);
    }

    #[test]
    fn accepted_suggestion() {
        let mut c = Collector::new(0);
        type_str(&mut c, "t dianchua");
        c.suggestion_accepted("đi ăn chưa", 1);
        let b = c.batch(&header(), 0);
        assert_eq!(
            b.suggestions.accepted,
            vec![Accepted { ctx: "t".into(), input: "dianchua".into(), choice: "đi ăn chưa".into(), rank: 1, k: 1 }]
        );
        let g: Vec<String> = grams(&c).into_iter().map(|g| g.0).collect();
        assert!(g.contains(&"t đi ăn".into()) && !g.iter().any(|g| g.contains("dianchua")));
        type_str(&mut c, "xinchao");
        c.suggestion_dismissed();
        assert_eq!(c.batch(&header(), 0).suggestions.dismissed, vec![Dismissed { len: "5-8".into(), k: 1 }]);
    }

    #[test]
    fn accepted_suggestion_for_a_chunk_with_symbols_is_dropped() {
        let mut c = Collector::new(0);
        type_str(&mut c, "abc,de");
        c.suggestion_accepted("abc de", 1);
        assert!(c.batch(&header(), 0).suggestions.accepted.is_empty());
    }

    #[test]
    fn discard_drops_token() {
        let mut c = Collector::new(0);
        type_str(&mut c, "matkhau");
        c.discard();
        type_str(&mut c, " ");
        assert!(grams(&c).is_empty());
    }

    #[test]
    fn persists_counts_not_text_being_typed() {
        let mut c = Collector::new(5);
        type_str(&mut c, "xin chao dang");
        let json = serde_json::to_string(&c).unwrap();
        assert!(!json.contains("dang"));
        let back: Collector = serde_json::from_str(&json).unwrap();
        assert_eq!(back.batch(&header(), 9), c.batch(&header(), 9));
    }

    #[test]
    fn batch_json_shape() {
        let c = Collector::new(0);
        let v = serde_json::to_value(c.batch(&header(), 86_400)).unwrap();
        for k in ["schema", "install_id", "app_version", "terms_version", "period_start", "period_end", "settings", "habits", "ngrams", "corrections", "suggestions"] {
            assert!(v.get(k).is_some(), "{k}");
        }
        assert_eq!(v["period_end"], "1970-01-02T00:00:00Z");
    }
}
