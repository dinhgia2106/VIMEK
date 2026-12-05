//! Independent anti-bias contract tests for Continual v2 on the client collector.
//!
//! Written only from the public requirements and the exported API of `vimek_insights`
//! (AGENTS.md Anti-Bias Test Rules). Expected values come from the contract, never from
//! running or reading the implementation.

use vimek_insights::*;

const DAY: u64 = 86_400;
/// 2026-11-01T00:00:00Z.
const DAY1: u64 = 1_793_491_200;

fn header() -> Header {
    Header {
        install_id: "7d2a1c4e-9b3f-4e8a-a1c2-5f6e7d8c9b0a".to_string(),
        app_version: "2.0.0".to_string(),
        terms_version: TERMS_VERSION,
        ..Default::default()
    }
}

/// Simulated keyboard: every key is a character that reaches the application as typed.
struct Typist {
    now_ms: u64,
}

impl Typist {
    fn at(seconds: u64) -> Typist {
        Typist { now_ms: seconds * 1000 + 500 }
    }

    fn tick(&mut self) -> u64 {
        self.now_ms += 120;
        self.now_ms
    }

    fn type_str(&mut self, col: &mut Collector, s: &str) {
        for c in s.chars() {
            let t = self.tick();
            col.key(t, Category::Chat, Input::Char { c, passed: true }, 0, "");
        }
    }

    fn backspace(&mut self, col: &mut Collector, times: usize) {
        for _ in 0..times {
            let t = self.tick();
            col.key(t, Category::Chat, Input::Backspace { passed: true }, 0, "");
        }
    }
}

fn unigram_k(batch: &Batch, g: &str) -> Option<u64> {
    batch.ngrams.iter().find(|n| n.n == 1 && n.g == g).map(|n| n.k)
}

// ---------------------------------------------------------------------------
// 1. Constants
// ---------------------------------------------------------------------------

#[test]
fn public_constants_match_contract() {
    assert_eq!(TERMS_VERSION, 2);
    assert_eq!(SCHEMA, 2);
    assert_eq!(MAX_TOKEN_CHARS, 24);
    assert_eq!(MAX_OVERRIDES, 500);
    assert_eq!(UNDO_WINDOW_MS, 10_000);
    assert_eq!(CARRYOVER_DAYS, 7);
    assert_eq!(
        OVERRIDE_REASONS,
        &["telex_override", "dismissed_typed", "empty_miss", "escape_restore", "undo_repair", "rank_override"]
    );
}

#[test]
fn batch_carries_schema_and_terms_version() {
    let col = Collector::new(DAY1);
    let batch = col.batch(&header(), DAY1 + DAY);
    assert_eq!(batch.schema, 2);
    assert_eq!(batch.terms_version, 2);
}

// ---------------------------------------------------------------------------
// 2. clean_token
// ---------------------------------------------------------------------------

#[test]
fn clean_token_admits_long_loanword() {
    let word = "internationalization";
    assert_eq!(word.chars().count(), 20);
    assert_eq!(clean_token(word).token.as_deref(), Some(word));
}

#[test]
fn clean_token_normalizes_nfd_uppercase_to_nfc_lowercase() {
    let cleaned = clean_token("VIE\u{0323}\u{0302}T");
    assert_eq!(cleaned.token.as_deref(), Some("vi\u{1EC7}t"));
    assert_eq!(cleaned.token.as_deref(), Some("việt"));
}

#[test]
fn clean_token_drops_secrets_numbers_and_runs() {
    for raw in ["ghp_x8Kp9", "0912345678", "aaaa"] {
        assert_eq!(clean_token(raw).token, None, "{raw:?} must be dropped");
    }
}

#[test]
fn clean_token_drops_tokens_longer_than_limit() {
    let long = "a".repeat(2) + &"bc".repeat(12); // 26 chars, no run of 4
    assert!(long.chars().count() > MAX_TOKEN_CHARS);
    assert_eq!(clean_token(&long).token, None);
}

// ---------------------------------------------------------------------------
// 3. Undo-repair flow
// ---------------------------------------------------------------------------

#[test]
fn accepted_suggestion_without_undo_is_reported() {
    let mut col = Collector::new(DAY1);
    let mut kb = Typist::at(DAY1 + 60);
    kb.type_str(&mut col, "t conga");
    col.suggestion_accepted("con gà", 1);
    kb.now_ms += UNDO_WINDOW_MS + 5_000;
    kb.type_str(&mut col, "nhé ");
    let batch = col.batch(&header(), DAY1 + DAY);
    assert!(
        batch.suggestions.accepted.iter().any(|a| a.choice == "con gà"),
        "a kept suggestion must be counted: {:?}",
        batch.suggestions.accepted
    );
    assert!(batch.suggestions.overrides.iter().all(|o| o.reason != "undo_repair"));
}

#[test]
fn undo_within_window_becomes_undo_repair_override() {
    let mut col = Collector::new(DAY1);
    let mut kb = Typist::at(DAY1 + 60);
    kb.type_str(&mut col, "t conga");
    col.suggestion_accepted("con gà", 1);

    // Immediately backspace through the inserted "con gà " (7 characters) well inside the window.
    kb.backspace(&mut col, "con gà ".chars().count());
    assert!(kb.now_ms - (DAY1 + 60) * 1000 < UNDO_WINDOW_MS + 2_000);
    kb.type_str(&mut col, "cổng a ");

    let batch = col.batch(&header(), DAY1 + DAY);
    assert!(
        batch.suggestions.accepted.is_empty(),
        "retracted suggestion must not be counted as accepted: {:?}",
        batch.suggestions.accepted
    );
    let repairs: Vec<&Override> =
        batch.suggestions.overrides.iter().filter(|o| o.reason == "undo_repair").collect();
    assert_eq!(repairs.len(), 1, "overrides: {:?}", batch.suggestions.overrides);
    let o = repairs[0];
    assert_eq!(o.committed, "cổng a");
    assert_eq!(o.rejected, "con gà");
    assert!(o.k >= 1 && o.k as usize <= MAX_OVERRIDES);
    assert!(o.input.chars().all(|c| c.is_ascii_lowercase() || c == ' '), "input {:?}", o.input);
    assert!(OVERRIDE_REASONS.contains(&o.reason.as_str()));
}

#[test]
fn undo_after_window_does_not_retract() {
    let mut col = Collector::new(DAY1);
    let mut kb = Typist::at(DAY1 + 60);
    kb.type_str(&mut col, "t conga");
    col.suggestion_accepted("con gà", 1);
    kb.now_ms += UNDO_WINDOW_MS + 5_000;
    assert!(!col.suggestion_retracted(kb.now_ms));
}

// ---------------------------------------------------------------------------
// 4. Seven-day sub-threshold carryover
// ---------------------------------------------------------------------------

fn type_word_times(col: &mut Collector, kb: &mut Typist, word: &str, times: usize) {
    for _ in 0..times {
        kb.type_str(col, word);
        kb.type_str(col, " ");
        col.boundary();
        kb.now_ms += 60_000;
    }
}

#[test]
fn sub_threshold_ngram_carries_over_to_next_day() {
    let mut col = Collector::new(DAY1);
    let mut kb = Typist::at(DAY1 + 60);
    type_word_times(&mut col, &mut kb, "slangmới", 2);
    let day1 = col.batch(&header(), DAY1 + DAY);
    assert_eq!(unigram_k(&day1, "slangmới"), None, "k = 2 is below MIN_LOCAL_COUNT");

    let day2_start = DAY1 + DAY;
    col.restart(day2_start);
    let mut kb = Typist::at(day2_start + 60);
    type_word_times(&mut col, &mut kb, "slangmới", 1);
    let day2 = col.batch(&header(), day2_start + DAY);
    assert_eq!(unigram_k(&day2, "slangmới"), Some(3), "ngrams: {:?}", day2.ngrams);
}

#[test]
fn sub_threshold_ngram_carries_over_within_seven_days_of_daily_restarts() {
    let mut col = Collector::new(DAY1);
    let mut kb = Typist::at(DAY1 + 60);
    type_word_times(&mut col, &mut kb, "slangmới", 2);
    for d in 1..=5 {
        col.restart(DAY1 + d * DAY);
    }
    let start = DAY1 + 5 * DAY;
    let mut kb = Typist::at(start + 60);
    type_word_times(&mut col, &mut kb, "slangmới", 1);
    let batch = col.batch(&header(), start + DAY);
    assert_eq!(unigram_k(&batch, "slangmới"), Some(3), "ngrams: {:?}", batch.ngrams);
}

#[test]
fn sub_threshold_ngram_expires_after_seven_days_of_daily_restarts() {
    let mut col = Collector::new(DAY1);
    let mut kb = Typist::at(DAY1 + 60);
    type_word_times(&mut col, &mut kb, "slangmới", 2);
    for d in 1..=9 {
        col.restart(DAY1 + d * DAY);
    }
    let start = DAY1 + 9 * DAY;
    let mut kb = Typist::at(start + 60);
    type_word_times(&mut col, &mut kb, "slangmới", 1);
    let batch = col.batch(&header(), start + DAY);
    assert_eq!(unigram_k(&batch, "slangmới"), None, "ngrams: {:?}", batch.ngrams);
}

#[test]
fn sub_threshold_ngram_expires_after_long_gap() {
    let mut col = Collector::new(DAY1);
    let mut kb = Typist::at(DAY1 + 60);
    type_word_times(&mut col, &mut kb, "slangmới", 2);
    let start = DAY1 + 9 * DAY;
    col.restart(start);
    let mut kb = Typist::at(start + 60);
    type_word_times(&mut col, &mut kb, "slangmới", 1);
    let batch = col.batch(&header(), start + DAY);
    assert_eq!(unigram_k(&batch, "slangmới"), None, "ngrams: {:?}", batch.ngrams);
}

#[test]
fn reported_counts_respect_schema_2_cap() {
    let mut col = Collector::new(DAY1);
    let mut kb = Typist::at(DAY1 + 60);
    type_word_times(&mut col, &mut kb, "nhé", 3);
    let batch = col.batch(&header(), DAY1 + DAY);
    assert_eq!(unigram_k(&batch, "nhé"), Some(3));
    assert!(batch.ngrams.iter().all(|n| n.k >= 1 && n.k <= 500));
    assert!(batch.corrections.iter().all(|c| c.k >= 1 && c.k <= 500));
}
