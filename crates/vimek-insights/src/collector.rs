//! Turning keys into aggregate counts, and counts into a batch (`docs/data-sharing.md`,
//! "Aggregates" and "Thresholds before sending").
//!
//! The platform calls [`Collector::key`] for every key it handled while collection is allowed,
//! with what the key changed on screen (characters deleted, text typed). The collector mirrors
//! only the token being typed; finished tokens become counts and the text itself is dropped.

use crate::token::{clean_token, is_latin_letter, is_override_input, is_phrase, strip_diacritics};
use crate::{
    rfc3339, Category, ACTIVE_GAP_MS, CARRYOVER_DAYS, CHAIN_PAUSE_SECS, MAX_CARRYOVER,
    MAX_CLIENT_COUNT, MAX_CORRECTIONS, MAX_FIELD_CHARS, MAX_INPUT_CHARS, MAX_NGRAMS, MAX_OVERRIDES,
    MAX_SUGGESTIONS, MIN_LOCAL_COUNT, SCHEMA, UNDO_WINDOW_MS,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use unicode_normalization::UnicodeNormalization;

/// Largest habit counter sent (the server refuses more).
const MAX_SENT_COUNT: u64 = 1_000_000_000;
/// Largest batch body, in bytes (the server refuses more than 256 KiB).
pub const MAX_BATCH_BYTES: usize = 250_000;
/// Key separator in the count maps (tokens never contain it).
const SEP: char = '\t';

/// Allowed `reason` values in [`Override`].
pub const OVERRIDE_REASONS: &[&str] = &[
    "telex_override",
    "dismissed_typed",
    "empty_miss",
    "escape_restore",
    "undo_repair",
    "rank_override",
];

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

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Override {
    pub ctx: String,
    pub input: String,
    pub committed: String,
    pub rejected: String,
    pub reason: String,
    pub k: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Suggestions {
    pub accepted: Vec<Accepted>,
    pub dismissed: Vec<Dismissed>,
    #[serde(default)]
    pub overrides: Vec<Override>,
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

#[derive(Clone, Debug)]
struct PendingAccept {
    accepted_key: String,
    rank_override_key: Option<String>,
    pre_chain: Vec<String>,
    ctx: String,
    raw_input: String,
    choice: String,
    choice_chars: usize,
    pre_ctx_chars: usize,
    at_ms: Option<u64>,
}

#[derive(Clone, Debug)]
struct UndoRepair {
    ctx: String,
    raw_input: String,
    target_plain: String,
    rejected: String,
    choice_chars: usize,
    pre_ctx_chars: usize,
    erased: usize,
    words: Vec<String>,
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
    /// Active 10-second lease on the most recently accepted suggestion.
    pending_accept: Option<PendingAccept>,
    /// Replacement collector armed when Backspace retracts a just-accepted suggestion.
    undo_repair: Option<UndoRepair>,
    /// Key of the most recently auto-emitted `undo_repair` override, to avoid double-counting
    /// if the platform layer also reports the completed repair.
    last_auto_undo: Option<(String, String, String)>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct CarryoverEntry {
    k: u32,
    first_seen: u64,
}

/// Aggregate counts of the current period, plus bounded 7-day sub-threshold carryover and the
/// transient tracker.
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
    /// `ctx \t input \t committed \t rejected \t reason`
    overrides: BTreeMap<String, u64>,
    /// Bounded 7-day sub-threshold carryover (`k < MIN_LOCAL_COUNT`).
    carry_ngrams: BTreeMap<String, CarryoverEntry>,
    carry_corrections: BTreeMap<String, CarryoverEntry>,
    habits: Habits,
    active_ms: u64,
    #[serde(skip)]
    tracker: Tracker,
}

fn nfc_lower(s: &str) -> String {
    s.nfc().collect::<String>().to_lowercase().nfc().collect()
}

fn normalize_override_input(raw_input: &str, committed_norm: &str) -> Option<String> {
    let trimmed = raw_input.trim();
    if trimmed.is_empty() || trimmed.chars().count() > MAX_INPUT_CHARS {
        return None;
    }
    let comm_plain = strip_diacritics(committed_norm);
    let comm_nospace: String = comm_plain.chars().filter(|&c| c != ' ').collect();
    let all_letters = trimmed
        .split(' ')
        .all(|w| !w.is_empty() && w.chars().all(is_latin_letter));
    if !all_letters {
        // VNI mark keys use digits (`1..=9`) to compose accented Vietnamese (`to6i` -> `tôi`).
        let vni_marked = !committed_norm.is_ascii()
            && trimmed.split(' ').all(|w| {
                !w.is_empty()
                    && w.chars()
                        .all(|c| is_latin_letter(c) || c.is_ascii_digit())
                    && w.chars().any(is_latin_letter)
            });
        if vni_marked {
            if is_override_input(&comm_nospace) {
                return Some(comm_nospace);
            }
            return is_override_input(&comm_plain).then_some(comm_plain);
        }
        return None;
    }
    let plain_in = strip_diacritics(&nfc_lower(trimmed));
    if !committed_norm.is_ascii()
        && plain_in.len() > comm_nospace.len()
        && is_override_input(&comm_nospace)
    {
        return Some(comm_nospace);
    }
    if is_override_input(&plain_in) {
        return Some(plain_in);
    }
    is_override_input(&comm_plain).then_some(comm_plain)
}

fn clean_context_tail(raw_ctx: &str) -> String {
    let mut chain: Vec<String> = Vec::new();
    for raw_tok in raw_ctx.split_whitespace() {
        let cleaned = clean_token(raw_tok);
        let Some(tok) = cleaned.token else {
            chain.clear();
            continue;
        };
        if cleaned.breaks_before {
            chain.clear();
        }
        chain.push(tok);
        if cleaned.breaks_after {
            chain.clear();
        } else if chain.len() > 2 {
            chain.remove(0);
        }
    }
    let out = chain.join(" ");
    if out.chars().count() <= MAX_FIELD_CHARS {
        out
    } else {
        String::new()
    }
}

fn dec_entry(map: &mut BTreeMap<String, u64>, key: &str) {
    if let Some(v) = map.get_mut(key) {
        if *v > 1 {
            *v -= 1;
        } else {
            map.remove(key);
        }
    }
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
        self.habits.keystrokes == 0
            && self.habits.suggestions_shown == 0
            && self.accepted.is_empty()
            && self.dismissed == [0; 4]
            && self.overrides.is_empty()
    }

    /// A key handled in `category` at `now_ms` (Unix milliseconds): the key, then the characters
    /// VIMEK deleted and the text it typed in its place.
    pub fn key(&mut self, now_ms: u64, category: Category, input: Input, backspaces: usize, text: &str) {
        self.habits.keystrokes += 1;
        if let Some(last) = self.tracker.last_key_ms {
            let gap = now_ms.saturating_sub(last);
            if gap < ACTIVE_GAP_MS {
                self.active_ms += gap;
            }
            if gap > CHAIN_PAUSE_SECS * 1000 {
                self.tracker.chain.clear();
                self.tracker.pending_accept = None;
                self.tracker.undo_repair = None;
                self.tracker.last_auto_undo = None;
            }
        }
        if let Some(pa) = &self.tracker.pending_accept {
            if pa.at_ms.is_some_and(|t0| now_ms.saturating_sub(t0) > UNDO_WINDOW_MS) {
                self.tracker.pending_accept = None;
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

        if erase > 0 {
            let have = self.tracker.cur.chars().count();
            if erase > have {
                let extra = erase - have;
                if self.retract_pending_accept_inner(now_ms, extra) {
                    // Retracted the accepted suggestion cleanly; ready to mirror replacement words.
                } else if let Some(ur) = self.tracker.undo_repair.as_mut() {
                    if ur.words.is_empty() {
                        ur.erased += extra;
                        self.tracker.cur.clear();
                        self.tracker.before_edit = None;
                        if ur.erased > ur.choice_chars + 1 {
                            self.tracker.chain.clear();
                            ur.ctx.clear();
                            if ur.erased > ur.choice_chars + 1 + ur.pre_ctx_chars + 1 {
                                self.tracker.undo_repair = None;
                                self.tracker.unknown = true;
                            }
                        } else {
                            self.tracker.unknown = false;
                        }
                    } else {
                        self.tracker.undo_repair = None;
                        self.tracker.chain.clear();
                        self.tracker.cur.clear();
                        self.tracker.unknown = true;
                    }
                } else {
                    // Reached into the previous token: the chain breaks and the screen is unknown.
                    let t = &mut self.tracker;
                    t.chain.clear();
                    t.cur.clear();
                    t.unknown = true;
                }
            } else {
                let keep = have - erase;
                self.tracker.cur = self.tracker.cur.chars().take(keep).collect();
            }
        }
        // Keys that change the token itself (not the whitespace ending it) count as edits.
        if erase > 0 || typed.chars().any(|ch| !ch.is_whitespace()) {
            self.tracker.edits += 1;
        }
        for ch in typed.chars() {
            self.habits.chars += 1;
            if ch.is_whitespace() {
                self.finish();
            } else {
                let t = &mut self.tracker;
                t.last_auto_undo = None;
                t.cur.push(ch);
                if t.tone_at.is_none() && has_tone(ch) {
                    t.tone_at = Some(t.edits);
                }
            }
        }
    }

    fn retract_pending_accept_inner(&mut self, now_ms: u64, extra_erased: usize) -> bool {
        let Some(pa) = self.tracker.pending_accept.take() else {
            return false;
        };
        if pa.at_ms.is_some_and(|t0| now_ms.saturating_sub(t0) > UNDO_WINDOW_MS) {
            return false;
        }
        dec_entry(&mut self.accepted, &pa.accepted_key);
        if let Some(rk) = &pa.rank_override_key {
            dec_entry(&mut self.overrides, rk);
        }
        let target_plain: String = strip_diacritics(&pa.raw_input)
            .chars()
            .filter(|c| c.is_ascii_lowercase())
            .collect();
        let mut ctx = pa.ctx;
        let mut chain = pa.pre_chain;
        if extra_erased > pa.choice_chars + 1 {
            ctx.clear();
            chain.clear();
        }
        self.tracker.chain = chain;
        Self::reset_token(&mut self.tracker);
        self.tracker.undo_repair = Some(UndoRepair {
            ctx,
            raw_input: pa.raw_input,
            target_plain,
            rejected: pa.choice,
            choice_chars: pa.choice_chars,
            pre_ctx_chars: pa.pre_ctx_chars,
            erased: extra_erased,
            words: Vec::new(),
        });
        true
    }

    /// Explicitly retracts the active [`PendingAccept`] if still within [`UNDO_WINDOW_MS`].
    pub fn suggestion_retracted(&mut self, now_ms: u64) -> bool {
        self.retract_pending_accept_inner(now_ms, 1)
    }

    /// Enter, Tab, a click, a navigation key: the token being typed ends, and so does the chain.
    pub fn boundary(&mut self) {
        self.finish();
        if let Some(ur) = self.tracker.undo_repair.take() {
            if !ur.words.is_empty() {
                self.emit_undo_repair(ur);
            }
        }
        self.tracker.pending_accept = None;
        self.tracker.chain.clear();
    }

    /// The token being typed is dropped uncounted and the chain breaks: the focus moved to a field
    /// that must not be collected (a password field, an excluded application), or another window.
    pub fn discard(&mut self) {
        let t = &mut self.tracker;
        t.chain.clear();
        t.pending_accept = None;
        t.undo_repair = None;
        t.last_auto_undo = None;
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
        self.suggestion_accepted_with_top(choice, rank, None);
    }

    /// Suggestion `rank` (1-5) was chosen; when `rank > 1` and `top1` is non-empty and differs
    /// from `choice`, also records a `"rank_override"` entry (retracted automatically if undone
    /// within [`UNDO_WINDOW_MS`]).
    pub fn suggestion_accepted_with_top(&mut self, choice: &str, rank: u8, top1: Option<&str>) {
        self.suggestion_accepted_inner(self.tracker.last_key_ms, choice, rank, top1);
    }

    /// Same as [`Self::suggestion_accepted_with_top`], using an explicit acceptance timestamp `now_ms`.
    pub fn suggestion_accepted_at(&mut self, now_ms: u64, choice: &str, rank: u8, top1: Option<&str>) {
        self.tracker.last_key_ms = Some(now_ms);
        self.suggestion_accepted_inner(Some(now_ms), choice, rank, top1);
    }

    fn suggestion_accepted_inner(
        &mut self,
        at_ms: Option<u64>,
        choice: &str,
        rank: u8,
        top1: Option<&str>,
    ) {
        let choice = nfc_lower(choice);
        let input_nfc: String = self.tracker.cur.nfc().collect();
        let chunk_ok = !input_nfc.is_empty()
            && input_nfc.chars().count() <= MAX_INPUT_CHARS
            && input_nfc.chars().all(is_latin_letter)
            && !self.tracker.unknown;
        let choice_ok = is_phrase(&choice) && choice.chars().count() <= MAX_FIELD_CHARS;
        if !(chunk_ok && choice_ok && (1..=5).contains(&rank)) {
            // What is on screen now is not what the collector saw: start afresh.
            self.discard();
            return;
        }
        let pre_chain = self.tracker.chain.clone();
        let ctx = pre_chain.join(" ");
        if ctx.chars().count() > MAX_FIELD_CHARS {
            self.discard();
            return;
        }
        let accepted_key = format!("{ctx}{SEP}{input_nfc}{SEP}{choice}{SEP}{rank}");
        *self.accepted.entry(accepted_key.clone()).or_default() += 1;

        let mut rank_override_key = None;
        if rank > 1 {
            if let Some(t1_raw) = top1 {
                let t1 = nfc_lower(t1_raw);
                if !t1.is_empty()
                    && t1 != choice
                    && is_phrase(&t1)
                    && t1.chars().count() <= MAX_FIELD_CHARS
                {
                    if let Some(ov_in) = normalize_override_input(&input_nfc, &choice) {
                        let rk = format!("{ctx}{SEP}{ov_in}{SEP}{choice}{SEP}{t1}{SEP}rank_override");
                        *self.overrides.entry(rk.clone()).or_default() += 1;
                        rank_override_key = Some(rk);
                    }
                }
            }
        }

        let choice_chars = choice.chars().count();
        let pre_ctx_chars = ctx.chars().count();
        self.tracker.pending_accept = None;
        self.tracker.undo_repair = None;
        self.tracker.last_auto_undo = None;
        Self::reset_token(&mut self.tracker);
        for word in choice.split(' ') {
            self.tracker.cur = word.into();
            self.tracker.edits = 1;
            self.finish();
        }
        self.tracker.pending_accept = Some(PendingAccept {
            accepted_key,
            rank_override_key,
            pre_chain,
            ctx,
            raw_input: input_nfc,
            choice,
            choice_chars,
            pre_ctx_chars,
            at_ms,
        });
    }

    /// Records a manual Telex/VNI override, dismissed/empty miss, escape restore, rank override,
    /// or undo-repair using the current chain context.
    pub fn suggestion_overridden(&mut self, input: &str, committed: &str, rejected: &str, reason: &str) {
        let ctx = if reason == "undo_repair" {
            self.tracker
                .undo_repair
                .take()
                .map(|ur| ur.ctx)
                .unwrap_or_else(|| self.tracker.chain.join(" "))
        } else {
            self.tracker.chain.join(" ")
        };
        self.record_override_entry(&ctx, input, committed, rejected, reason, false);
    }

    /// Records an override with an explicit raw context string (cleaned to the trailing 2 admissible tokens).
    pub fn suggestion_overridden_with_ctx(
        &mut self,
        raw_ctx: &str,
        input: &str,
        committed: &str,
        rejected: &str,
        reason: &str,
    ) {
        if reason == "undo_repair" {
            if self.tracker.unknown
                && self.tracker.undo_repair.is_none()
                && self.tracker.last_auto_undo.is_none()
            {
                return;
            }
            self.tracker.undo_repair = None;
        }
        let ctx = clean_context_tail(raw_ctx);
        self.record_override_entry(&ctx, input, committed, rejected, reason, false);
    }

    fn record_override_entry(
        &mut self,
        ctx: &str,
        input: &str,
        committed: &str,
        rejected: &str,
        reason: &str,
        from_auto_undo: bool,
    ) {
        if !OVERRIDE_REASONS.contains(&reason) {
            return;
        }
        if !ctx.is_empty() && (!is_phrase(ctx) || ctx.chars().count() > MAX_FIELD_CHARS) {
            return;
        }
        let comm_norm = nfc_lower(committed);
        if !is_phrase(&comm_norm) || comm_norm.chars().count() > MAX_FIELD_CHARS {
            return;
        }
        let rej_norm = if rejected.is_empty() {
            String::new()
        } else {
            let r = nfc_lower(rejected);
            if is_phrase(&r) && r.chars().count() <= MAX_FIELD_CHARS {
                r
            } else {
                String::new()
            }
        };
        if matches!(reason, "undo_repair" | "rank_override") && rej_norm.is_empty() {
            return;
        }
        if comm_norm == rej_norm {
            return;
        }
        let Some(ov_in) = normalize_override_input(input, &comm_norm) else {
            return;
        };
        if !from_auto_undo && reason == "undo_repair" {
            if let Some((auto_key, auto_in, auto_rej)) = self.tracker.last_auto_undo.take() {
                if auto_in == ov_in && auto_rej == rej_norm {
                    dec_entry(&mut self.overrides, &auto_key);
                }
            }
        }
        let key = format!("{ctx}{SEP}{ov_in}{SEP}{comm_norm}{SEP}{rej_norm}{SEP}{reason}");
        *self.overrides.entry(key.clone()).or_default() += 1;
        if from_auto_undo {
            self.tracker.last_auto_undo = Some((key, ov_in, rej_norm));
        }
    }

    fn emit_undo_repair(&mut self, ur: UndoRepair) {
        let committed = ur.words.join(" ");
        self.record_override_entry(
            &ur.ctx,
            &ur.raw_input,
            &committed,
            &ur.rejected,
            "undo_repair",
            true,
        );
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
        t.pending_accept = None;
        let raw = std::mem::take(&mut t.cur);
        let unknown = t.unknown;
        let before = t.before_edit.take();
        let tone = t.tone_at.map(|at| at == t.edits);
        Self::reset_token(t);
        let cleaned = clean_token(&raw);
        let Some(token) = cleaned.token.filter(|_| !unknown) else {
            self.tracker.undo_repair = None;
            self.tracker.chain.clear();
            return;
        };
        if cleaned.breaks_before {
            self.tracker.chain.clear();
        }
        let cat = self.tracker.category.unwrap_or(Category::Other).as_str();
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
        if let Some(mut ur) = self.tracker.undo_repair.take() {
            ur.words.push(token.clone());
            let acc_plain: String = ur.words.iter().map(|w| strip_diacritics(w)).collect();
            let more_expected = !cleaned.breaks_after
                && ur.words.len() < 8
                && acc_plain.len() < ur.target_plain.len()
                && ur.target_plain.starts_with(&acc_plain);
            if more_expected {
                self.tracker.undo_repair = Some(ur);
            } else {
                self.emit_undo_repair(ur);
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
        let clamp_item = |k: u64| k.min(MAX_CLIENT_COUNT);
        let clamp_habit = |k: u64| k.min(MAX_SENT_COUNT);
        let max_age = CARRYOVER_DAYS * 86_400;
        let eval_now = now.max(self.period_start);

        let mut ngrams: Vec<Ngram> = self
            .ngrams
            .iter()
            .filter_map(|(key, &k)| {
                let carry = self
                    .carry_ngrams
                    .get(key)
                    .filter(|e| eval_now.saturating_sub(e.first_seen) <= max_age)
                    .map_or(0, |e| u64::from(e.k));
                let total = k.saturating_add(carry);
                if total < u64::from(MIN_LOCAL_COUNT) {
                    return None;
                }
                let mut p = key.splitn(3, SEP);
                let c = Category::parse(p.next()?)?;
                let n: u8 = p.next()?.parse().ok()?;
                let g: String = p.next()?.into();
                if !(1..=3).contains(&n)
                    || !is_phrase(&g)
                    || g.split(' ').count() != usize::from(n)
                {
                    return None;
                }
                Some(Ngram { g, n, c, k: clamp_item(total) })
            })
            .collect();
        ngrams.sort_by(|a, b| b.k.cmp(&a.k).then_with(|| a.g.cmp(&b.g)).then_with(|| a.c.cmp(&b.c)));
        ngrams.truncate(MAX_NGRAMS);

        let mut corrections: Vec<Correction> = self
            .corrections
            .iter()
            .filter_map(|(key, &k)| {
                let carry = self
                    .carry_corrections
                    .get(key)
                    .filter(|e| eval_now.saturating_sub(e.first_seen) <= max_age)
                    .map_or(0, |e| u64::from(e.k));
                let total = k.saturating_add(carry);
                if total < u64::from(MIN_LOCAL_COUNT) {
                    return None;
                }
                let mut p = key.splitn(3, SEP);
                let c = Category::parse(p.next()?)?;
                let from: String = p.next()?.into();
                let to: String = p.next()?.into();
                if !is_phrase(&from)
                    || !is_phrase(&to)
                    || from == to
                    || from.contains(' ')
                    || to.contains(' ')
                {
                    return None;
                }
                Some(Correction {
                    from,
                    to,
                    c,
                    k: clamp_item(total),
                })
            })
            .collect();
        corrections.sort_by(|a, b| {
            b.k.cmp(&a.k)
                .then_with(|| (&a.from, &a.to, a.c).cmp(&(&b.from, &b.to, b.c)))
        });
        corrections.truncate(MAX_CORRECTIONS);

        let mut accepted: Vec<Accepted> = self
            .accepted
            .iter()
            .filter(|(_, &k)| k > 0)
            .filter_map(|(key, &k)| {
                let mut p = key.splitn(4, SEP);
                let ctx: String = p.next()?.into();
                let input: String = p.next()?.into();
                let choice: String = p.next()?.into();
                let rank: u8 = p.next()?.parse().ok()?;
                if !(ctx.is_empty() || is_phrase(&ctx))
                    || input.is_empty()
                    || input.chars().count() > MAX_INPUT_CHARS
                    || !input.chars().all(is_latin_letter)
                    || !is_phrase(&choice)
                    || !(1..=5).contains(&rank)
                {
                    return None;
                }
                Some(Accepted {
                    ctx,
                    input,
                    choice,
                    rank,
                    k: clamp_item(k),
                })
            })
            .collect();
        accepted.sort_by(|a, b| {
            b.k.cmp(&a.k)
                .then_with(|| (&a.ctx, &a.input, &a.choice, a.rank).cmp(&(&b.ctx, &b.input, &b.choice, b.rank)))
        });
        accepted.truncate(MAX_SUGGESTIONS);

        let dismissed = BUCKETS
            .iter()
            .zip(self.dismissed)
            .filter(|(_, k)| *k > 0)
            .map(|(len, k)| Dismissed { len: (*len).into(), k: clamp_item(k) })
            .collect();

        let mut overrides: Vec<Override> = self
            .overrides
            .iter()
            .filter(|(_, &k)| k > 0)
            .filter_map(|(key, &k)| {
                let mut p = key.splitn(5, SEP);
                let ctx: String = p.next()?.into();
                let input: String = p.next()?.into();
                let committed: String = p.next()?.into();
                let rejected: String = p.next()?.into();
                let reason: String = p.next()?.into();
                if !(ctx.is_empty() || is_phrase(&ctx))
                    || !is_override_input(&input)
                    || !is_phrase(&committed)
                    || !(rejected.is_empty() || is_phrase(&rejected))
                    || !OVERRIDE_REASONS.contains(&reason.as_str())
                    || committed == rejected
                    || (matches!(reason.as_str(), "undo_repair" | "rank_override")
                        && rejected.is_empty())
                {
                    return None;
                }
                Some(Override {
                    ctx,
                    input,
                    committed,
                    rejected,
                    reason,
                    k: clamp_item(k),
                })
            })
            .collect();
        overrides.sort_by(|a, b| {
            b.k.cmp(&a.k).then_with(|| {
                (&a.ctx, &a.input, &a.committed, &a.rejected, &a.reason)
                    .cmp(&(&b.ctx, &b.input, &b.committed, &b.rejected, &b.reason))
            })
        });
        overrides.truncate(MAX_OVERRIDES);

        let h = &self.habits;
        let habits = Habits {
            tokens: clamp_habit(h.tokens),
            keystrokes: clamp_habit(h.keystrokes),
            backspaces: clamp_habit(h.backspaces),
            escape_restores: clamp_habit(h.escape_restores),
            tone_mid: clamp_habit(h.tone_mid),
            tone_end: clamp_habit(h.tone_end),
            active_seconds: clamp_habit(self.active_ms / 1000),
            chars: clamp_habit(h.chars),
            suggestions_shown: clamp_habit(h.suggestions_shown),
        };
        let mut batch = Batch {
            schema: SCHEMA,
            install_id: header.install_id.clone(),
            app_version: header.app_version.clone(),
            terms_version: header.terms_version,
            period_start: rfc3339(self.period_start),
            period_end: rfc3339(eval_now),
            settings: header.settings.clone(),
            habits,
            ngrams,
            corrections,
            suggestions: Suggestions { accepted, dismissed, overrides },
        };
        fit(&mut batch);
        batch
    }

    /// Starts a new period at `now`, keeping the token being typed, the chain, and a bounded
    /// 7-day sub-threshold carryover (`<= 4096` entries) for `ngrams` and `corrections`.
    pub fn restart(&mut self, now: u64) {
        let max_age = CARRYOVER_DAYS * 86_400;
        let eval_now = now.max(self.period_start);
        let mut pool: Vec<(bool, String, CarryoverEntry)> = Vec::new();

        for (key, old) in &self.carry_ngrams {
            if eval_now.saturating_sub(old.first_seen) <= max_age && !self.ngrams.contains_key(key) {
                if old.k > 0 && u64::from(old.k) < u64::from(MIN_LOCAL_COUNT) {
                    pool.push((false, key.clone(), *old));
                }
            }
        }
        for (key, &cur_k) in &self.ngrams {
            let old = self
                .carry_ngrams
                .get(key)
                .copied()
                .filter(|e| eval_now.saturating_sub(e.first_seen) <= max_age);
            let total = cur_k.saturating_add(old.map_or(0, |e| u64::from(e.k)));
            let first_seen = old.map_or(self.period_start, |e| e.first_seen);
            if total > 0
                && total < u64::from(MIN_LOCAL_COUNT)
                && eval_now.saturating_sub(first_seen) <= max_age
            {
                pool.push((false, key.clone(), CarryoverEntry { k: total as u32, first_seen }));
            }
        }

        for (key, old) in &self.carry_corrections {
            if eval_now.saturating_sub(old.first_seen) <= max_age && !self.corrections.contains_key(key) {
                if old.k > 0 && u64::from(old.k) < u64::from(MIN_LOCAL_COUNT) {
                    pool.push((true, key.clone(), *old));
                }
            }
        }
        for (key, &cur_k) in &self.corrections {
            let old = self
                .carry_corrections
                .get(key)
                .copied()
                .filter(|e| eval_now.saturating_sub(e.first_seen) <= max_age);
            let total = cur_k.saturating_add(old.map_or(0, |e| u64::from(e.k)));
            let first_seen = old.map_or(self.period_start, |e| e.first_seen);
            if total > 0
                && total < u64::from(MIN_LOCAL_COUNT)
                && eval_now.saturating_sub(first_seen) <= max_age
            {
                pool.push((true, key.clone(), CarryoverEntry { k: total as u32, first_seen }));
            }
        }

        if pool.len() > MAX_CARRYOVER {
            pool.sort_by(|a, b| {
                b.2.k
                    .cmp(&a.2.k)
                    .then_with(|| b.2.first_seen.cmp(&a.2.first_seen))
                    .then_with(|| (a.0, &a.1).cmp(&(b.0, &b.1)))
            });
            pool.truncate(MAX_CARRYOVER);
        }

        let mut next_carry_ngrams = BTreeMap::new();
        let mut next_carry_corrections = BTreeMap::new();
        for (is_corr, key, entry) in pool {
            if is_corr {
                next_carry_corrections.insert(key, entry);
            } else {
                next_carry_ngrams.insert(key, entry);
            }
        }

        let mut tracker = std::mem::take(&mut self.tracker);
        tracker.pending_accept = None;
        tracker.undo_repair = None;
        tracker.last_auto_undo = None;
        *self = Collector::new(now);
        self.carry_ngrams = next_carry_ngrams;
        self.carry_corrections = next_carry_corrections;
        self.tracker = tracker;
    }
}

/// Drops the least frequent entries (n-grams first, then accepted suggestions, then overrides,
/// then corrections) until the JSON body fits in [`MAX_BATCH_BYTES`].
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
        } else if let Some(o) = batch.suggestions.overrides.pop() {
            json_len(&o)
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
    use crate::TERMS_VERSION;

    const T: u64 = 1_796_256_000_000;

    /// Types `s` as plain keys that reach the application unchanged.
    fn type_str(c: &mut Collector, s: &str) {
        for ch in s.chars() {
            c.key(T, Category::Chat, Input::Char { c: ch, passed: true }, 0, "");
        }
    }

    fn header() -> Header {
        Header {
            install_id: "id".into(),
            app_version: "1.2.0".into(),
            terms_version: TERMS_VERSION,
            settings: BatchSettings::default(),
        }
    }

    fn grams(c: &Collector) -> Vec<(String, u8, u64)> {
        let mut c = c.clone();
        for v in c.ngrams.values_mut() {
            *v *= 3;
        }
        c.batch(&header(), 0)
            .ngrams
            .into_iter()
            .map(|g| (g.g, g.n, g.k / 3))
            .collect()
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
        assert_eq!(
            b.corrections,
            vec![Correction { from: "nghỉa".into(), to: "nghĩa".into(), c: Category::Chat, k: 3 }]
        );
        assert_eq!(b.habits.backspaces, 6);
    }

    #[test]
    fn engine_replacements_are_mirrored() {
        let mut c = Collector::new(0);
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
    fn accepted_suggestion_and_rank_override() {
        let mut c = Collector::new(0);
        type_str(&mut c, "đi vào conga");
        c.suggestion_accepted_with_top("cổng a", 2, Some("con gà"));
        let b = c.batch(&header(), 0);
        assert_eq!(
            b.suggestions.accepted,
            vec![Accepted {
                ctx: "đi vào".into(),
                input: "conga".into(),
                choice: "cổng a".into(),
                rank: 2,
                k: 1
            }]
        );
        assert_eq!(
            b.suggestions.overrides,
            vec![Override {
                ctx: "đi vào".into(),
                input: "conga".into(),
                committed: "cổng a".into(),
                rejected: "con gà".into(),
                reason: "rank_override".into(),
                k: 1,
            }]
        );
    }

    #[test]
    fn undo_repair_within_ten_seconds_cancels_accepted_and_records_override() {
        let mut c = Collector::new(0);
        type_str(&mut c, "đi vào conga");
        c.suggestion_accepted_with_top("con gà", 1, Some("con gà"));
        // Backspace into "con gà " within 10s, then type "cổng a ".
        for _ in 0..7 {
            c.key(T + 2_000, Category::Chat, Input::Backspace { passed: true }, 0, "");
        }
        for ch in "cổng a ".chars() {
            c.key(T + 2_500, Category::Chat, Input::Char { c: ch, passed: true }, 0, "");
        }
        let b = c.batch(&header(), 10);
        assert!(b.suggestions.accepted.is_empty());
        assert_eq!(
            b.suggestions.overrides,
            vec![Override {
                ctx: "đi vào".into(),
                input: "conga".into(),
                committed: "cổng a".into(),
                rejected: "con gà".into(),
                reason: "undo_repair".into(),
                k: 1,
            }]
        );
    }

    #[test]
    fn carryover_accumulates_across_days_and_expires_after_seven_days() {
        let day = 86_400;
        let mut c = Collector::new(1000);
        type_str(&mut c, "slay. ");
        type_str(&mut c, "hiếm. ");
        assert!(c.batch(&header(), 1000 + day).ngrams.is_empty());

        c.restart(1000 + day);
        assert!(c.is_empty());
        type_str(&mut c, "slay. ");
        assert!(c.batch(&header(), 1000 + 2 * day).ngrams.is_empty());

        c.restart(1000 + 2 * day);
        type_str(&mut c, "slay. ");
        let b = c.batch(&header(), 1000 + 3 * day);
        assert_eq!(b.ngrams, vec![Ngram { g: "slay".into(), n: 1, c: Category::Chat, k: 3 }]);

        // Once emitted at k >= 3, "slay" is not carried over again; "hiếm" expires after > 7 days.
        c.restart(1000 + 9 * day);
        type_str(&mut c, "slay. ");
        type_str(&mut c, "hiếm. ");
        type_str(&mut c, "hiếm. ");
        assert!(c.batch(&header(), 1000 + 10 * day).ngrams.is_empty());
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
        for k in [
            "schema",
            "install_id",
            "app_version",
            "terms_version",
            "period_start",
            "period_end",
            "settings",
            "habits",
            "ngrams",
            "corrections",
            "suggestions",
        ] {
            assert!(v.get(k).is_some(), "{k}");
        }
        assert!(v["suggestions"].get("overrides").is_some());
        assert_eq!(v["period_end"], "1970-01-02T00:00:00Z");
    }
}
