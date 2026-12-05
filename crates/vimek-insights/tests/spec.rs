//! Independent contract tests derived from docs/data-sharing.md and the public API.
//! Fixtures model text visible in the app under Schema 2.

use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use vimek_insights::*;

const START: u64 = 1_796_083_200; // 2026-12-01T00:00:00Z
const DAY: u64 = 86_400;

fn header() -> Header {
    Header {
        install_id: "3f0c8e2a-5b7d-4c1e-9a6f-2d8b7e4c1a90".into(),
        app_version: "1.13.0".into(),
        terms_version: TERMS_VERSION,
        settings: BatchSettings {
            method: "telex".into(),
            charset: "unicode".into(),
            modern_tone: false,
            spell_check: true,
            quick_telex: false,
            ai_suggest: true,
        },
    }
}

struct Typist {
    collector: Collector,
    ms: u64,
    category: Category,
}

impl Typist {
    fn new() -> Self {
        Self { collector: Collector::new(START), ms: START * 1000, category: Category::Chat }
    }

    fn key(&mut self, input: Input, backspaces: usize, text: &str) {
        self.ms += 100;
        self.collector.key(self.ms, self.category, input, backspaces, text);
    }

    fn type_text(&mut self, text: &str) {
        for c in text.chars() {
            self.key(Input::Char { c, passed: true }, 0, "");
        }
    }

    fn backspace(&mut self) {
        self.key(Input::Backspace { passed: true }, 0, "");
    }

    fn replace(&mut self, c: char, deleted: usize, inserted: &str) {
        self.key(Input::Char { c, passed: false }, deleted, inserted);
    }

    fn correction(&mut self, from: &str, to: &str) {
        self.collector.boundary();
        self.type_text(from);
        for _ in from.chars() {
            self.backspace();
        }
        self.type_text(to);
        self.type_text(" ");
    }

    fn batch(&self) -> Batch {
        self.collector.batch(&header(), START + 2 * DAY)
    }
}

fn count(batch: &Batch, text: &str, category: Category) -> u64 {
    batch
        .ngrams
        .iter()
        .filter(|g| g.g == text && g.c.as_str() == category.as_str())
        .map(|g| g.k)
        .sum()
}

fn assert_count(t: &Typist, text: &str, expected: u64) {
    assert_eq!(count(&t.batch(), text, Category::Chat), expected, "ngram {text:?}");
}

/// Generates distinct admissible tokens without >3 identical char runs and with vowels.
fn name(mut i: usize) -> String {
    const CONS: &[u8; 16] = b"bcdfghklmnprstvx";
    const VOWS: &[u8; 6] = b"aeiouy";
    let mut text = String::from("wa");
    for step in 0..5 {
        if step % 2 == 0 {
            text.push(CONS[i % CONS.len()] as char);
            i /= CONS.len();
        } else {
            text.push(VOWS[i % VOWS.len()] as char);
            i /= VOWS.len();
        }
    }
    text
}

#[test]
fn published_constants_match_contract() {
    assert_eq!((TERMS_VERSION, SCHEMA, MIN_LOCAL_COUNT), (2, 2, 3));
    assert_eq!((MAX_PROMPTS, PROMPT_INTERVAL_DAYS), (3, 3));
    assert_eq!((MAX_NGRAMS, MAX_CORRECTIONS, MAX_SUGGESTIONS, MAX_OVERRIDES), (3000, 500, 500, 500));
    assert_eq!((MAX_TOKEN_CHARS, MAX_INPUT_CHARS, MAX_FIELD_CHARS), (24, 48, 96));
    assert_eq!((MAX_CLIENT_COUNT, UNDO_WINDOW_MS), (500, 10_000));
    assert_eq!((CHAIN_PAUSE_SECS, ACTIVE_GAP_MS), (30, 5000));
}

#[test]
fn consent_first_question_and_agree_are_permanent_for_current_terms() {
    let mut s = Sharing::default();
    assert!(!s.effective());
    assert!(s.should_prompt(START));
    s.answer(true, START);
    assert!(s.effective());
    assert_eq!(s.terms_version, TERMS_VERSION);
    assert_eq!(parse_rfc3339(&s.last_prompt), Some(START));
    for now in [START, START + 3 * DAY, START + 365 * DAY] {
        assert!(!s.should_prompt(now), "Agree must suppress all further questions");
    }
}

#[test]
fn no_thanks_has_exact_three_day_cooldown_and_three_question_limit() {
    let mut s = Sharing::default();
    for question in 0..3 {
        let now = START + question * 3 * DAY;
        assert!(s.should_prompt(now));
        s.answer(false, now);
        assert!(!s.effective());
        assert_eq!(s.prompts, (question + 1) as u8);
        assert_eq!(parse_rfc3339(&s.last_prompt), Some(now));
        assert!(!s.should_prompt(now));
        assert!(!s.should_prompt(now + 3 * DAY - 1));
    }
    assert!(!s.should_prompt(START + 365 * DAY));
}

#[test]
fn new_terms_reset_old_agreement_refusals_and_cooldown() {
    for enabled in [true, false] {
        let mut s = Sharing {
            enabled,
            terms_version: TERMS_VERSION - 1,
            prompts: MAX_PROMPTS,
            last_prompt: rfc3339(START),
            ..Sharing::default()
        };
        assert!(!s.effective());
        assert!(s.should_prompt(START), "old terms cannot suppress a new question");
        s.answer(false, START);
        assert_eq!(s.terms_version, TERMS_VERSION);
        assert_eq!(s.prompts, 1);
        assert!(s.should_prompt(START + 3 * DAY));
    }
}

#[test]
fn explicit_settings_switch_off_suppresses_questions_and_on_is_effective() {
    let mut s = Sharing::default();
    s.set(false);
    assert!(!s.effective());
    assert!(!s.should_prompt(START + 365 * DAY));
    s.set(true);
    assert!(s.effective());
    assert!(!s.should_prompt(START));
    s.set(false);
    assert!(!s.effective());
    assert!(!s.should_prompt(START + 365 * DAY));
}

#[test]
fn legacy_settings_without_sharing_and_partial_sharing_deserialize() {
    #[derive(Deserialize)]
    struct Settings {
        #[serde(default)]
        sharing: Sharing,
    }
    let old: Settings = serde_json::from_str(r#"{"method":"telex"}"#).unwrap();
    assert!(!old.sharing.effective());
    assert!(old.sharing.should_prompt(START));
    let partial: Sharing = serde_json::from_value(json!({"excluded_apps":["private.exe"]})).unwrap();
    assert!(!partial.effective());
    assert_eq!(partial.excluded_apps, ["private.exe"]);
    let restored: Sharing = serde_json::from_value(serde_json::to_value(&partial).unwrap()).unwrap();
    assert_eq!(restored.excluded_apps, partial.excluded_apps);
}

#[test]
fn admissible_token_purity_contract() {
    for valid in [
        "a",
        "t",
        "dc",
        "ntn",
        "wfh",
        "jztr",
        "đường",
        "việt",
        "deadline",
        "overthinking",
        "internationalization",
        "abcdefghijklmnopqrstuvwx", // 24 chars with vowels
        "aaab",                     // run of 3 is allowed
    ] {
        assert!(is_admissible_token(valid), "expected admissible: {valid:?}");
    }
    for invalid in [
        "",
        "Vi",                         // uppercase
        "viê\u{0323}t",               // NFD unnormalized
        "a b",                        // whitespace
        "abcdefghijklmnopqrstuvwxy",  // 25 chars > 24
        "aaaa",                       // run of 4
        "zzzz",                       // run of 4
        "àáảã",                       // stripped run of 4 'a's
        "ghpxkpqrstvw",               // > 7 chars with no vowel
        "bcdfghjk",                   // 8 chars with no vowel
        "ñ",                          // non-Vietnamese consonant diacritic
        "î",                          // invalid vowel quality on 'i'
        "ü",                          // invalid diaeresis
        "a-b",
        "ghp_x8kp9",
        "0912345678",
    ] {
        assert!(!is_admissible_token(invalid), "expected inadmissible: {invalid:?}");
    }
}

#[test]
fn tokens_trim_only_trailing_spec_punctuation_keep_single_letters_and_nfc_lowercase() {
    for (raw, expected) in [
        ("T", "t"),
        ("M", "m"),
        ("R", "r"),
        ("J", "j"),
        ("VIỆT", "việt"),
        ("VIE\u{0302}\u{0323}T", "việt"),
        ("internationalization", "internationalization"),
        ("abcdefghijklmnopqrstuvwx", "abcdefghijklmnopqrstuvwx"),
    ] {
        assert_eq!(clean_token(raw).token.as_deref(), Some(expected), "{raw:?}");
    }
    for suffix in [".", ",", ";", ":", "!", "?", "…", ")", "]", "\"", "'", "!)]\"'"] {
        let raw = format!("VIỆT{suffix}");
        assert_eq!(clean_token(&raw).token.as_deref(), Some("việt"), "{raw:?}");
    }
}

#[test]
fn invalid_tokens_are_rejected_by_clean_token() {
    assert!(clean_token("").token.is_none());
    let opened = clean_token("(abc");
    assert_eq!(opened.token.as_deref(), Some("abc"));
    assert!(opened.breaks_before);
    for raw in [
        "0912345678",
        "abc@x.com",
        "https://example.com",
        "A1b2",
        "abcdefghijklmnopqrstuvwxy",
        "aaaa",
        "zzzz",
        "ghpxkpqrstvw",
        "ghp_x8Kp9",
        "a-b",
        "a b",
    ] {
        let cleaned = clean_token(raw);
        assert!(cleaned.token.is_none(), "must drop {raw:?}; observed token={:?}", cleaned.token);
    }
}

#[test]
fn invalid_tokens_break_the_collector_chain_between_both_neighbours() {
    for raw in [
        "0912345678",
        "abc@x.com",
        "https://example.com",
        "A1b2",
        "abcdefghijklmnopqrstuvwxy",
        "a-b",
        "ghp_x8Kp9",
    ] {
        let mut t = Typist::new();
        for _ in 0..3 {
            t.collector.boundary();
            t.type_text(&format!("trước {raw} sau "));
        }
        assert_count(&t, "trước", 3);
        assert_count(&t, "sau", 3);
        assert_count(&t, "trước sau", 0);
        assert!(t.batch().ngrams.iter().all(|g| !g.g.contains(raw)));
    }
}

#[test]
fn phrases_have_lowercase_words_single_spaces_and_per_word_limit() {
    for phrase in [
        "t",
        "đi ăn chưa",
        "abcdefghijklmnopqrstuvwx abcdefghijklmnopqrstuvwx",
    ] {
        assert!(is_phrase(phrase), "{phrase:?}");
    }
    for phrase in [
        "",
        "Xin chào",
        "a  b",
        " a",
        "a ",
        "a\tb",
        "a\nb",
        "a1",
        "a!",
        "aaaa",
        "abcdefghijklmnopqrstuvwxy",
        "a b c d e f g h i",
    ] {
        assert!(!is_phrase(phrase), "{phrase:?}");
    }
}

#[test]
fn ngrams_are_unigrams_bigrams_trigrams_per_category_at_threshold() {
    let mut t = Typist::new();
    for _ in 0..2 {
        t.type_text("T ĐI ĂN CHƯA ");
        t.collector.boundary();
    }
    assert!(t.batch().ngrams.is_empty());
    t.type_text("T ĐI ĂN CHƯA ");
    t.collector.boundary();
    let batch = t.batch();
    let actual: BTreeSet<_> = batch.ngrams.iter().map(|g| g.g.as_str()).collect();
    let expected: BTreeSet<_> = [
        "t",
        "đi",
        "ăn",
        "chưa",
        "t đi",
        "đi ăn",
        "ăn chưa",
        "t đi ăn",
        "đi ăn chưa",
    ]
    .into_iter()
    .collect();
    assert_eq!(actual, expected);
    assert!(batch
        .ngrams
        .iter()
        .all(|g| g.k == 3 && g.n as usize == g.g.split(' ').count() && g.c.as_str() == "chat"));
    t.category = Category::Office;
    t.type_text("t ");
    assert_eq!(count(&t.batch(), "t", Category::Office), 0, "categories have separate thresholds");
}

#[test]
fn sentence_punctuation_breaks_chains_after_the_finished_word() {
    for punctuation in [".", ",", ";", ":", "!", "?", "…"] {
        let mut t = Typist::new();
        for _ in 0..3 {
            t.collector.boundary();
            t.type_text(&format!("xin chào{punctuation} bạn "));
        }
        assert_count(&t, "xin chào", 3);
        assert_count(&t, "bạn", 3);
        assert_count(&t, "chào bạn", 0);
        assert_count(&t, "xin chào bạn", 0);
    }
}

#[test]
fn boundary_finishes_token_then_breaks_chain() {
    let mut t = Typist::new();
    for _ in 0..3 {
        t.type_text("xin");
        t.collector.boundary();
        t.type_text("chào ");
        t.collector.boundary();
    }
    assert_count(&t, "xin", 3);
    assert_count(&t, "chào", 3);
    assert_count(&t, "xin chào", 0);
}

#[test]
fn discard_drops_unfinished_token_and_breaks_chain() {
    let mut t = Typist::new();
    for _ in 0..3 {
        t.type_text("xin secret");
        t.collector.discard();
        t.type_text("chào ");
        t.collector.boundary();
    }
    assert_count(&t, "secret", 0);
    assert_count(&t, "xin chào", 0);
    assert_count(&t, "chào", 3);
}

#[test]
fn backspace_reaching_previous_token_breaks_chain() {
    for deletions in [1, 2] {
        let mut t = Typist::new();
        for _ in 0..3 {
            t.collector.boundary();
            t.type_text("xin ");
            for _ in 0..deletions {
                t.backspace();
            }
            t.type_text(" ");
            t.type_text("chào ");
        }
        assert_count(&t, "xin chào", 0);
        assert_count(&t, "chào", 3);
    }
}

#[test]
fn chain_pause_is_strictly_more_than_thirty_seconds() {
    for (gap, expected) in [(30_000, 3), (30_001, 0)] {
        let mut t = Typist::new();
        for _ in 0..3 {
            t.collector.boundary();
            t.type_text("xin ");
            t.ms += gap - 100;
            t.type_text("chào ");
        }
        assert_count(&t, "xin chào", expected);
    }
}

#[test]
fn category_change_never_joins_foreground_apps() {
    let mut t = Typist::new();
    for _ in 0..3 {
        t.category = Category::Chat;
        t.type_text("xin ");
        t.category = Category::Office;
        t.type_text("chào ");
    }
    let b = t.batch();
    assert_eq!(count(&b, "xin", Category::Chat), 3);
    assert_eq!(count(&b, "chào", Category::Office), 3);
    assert!(b.ngrams.iter().all(|g| g.n == 1), "category changes must break both directions");
}

#[test]
fn telex_replacements_follow_on_screen_text_instead_of_physical_keys() {
    let mut t = Typist::new();
    for _ in 0..3 {
        t.collector.boundary();
        t.type_text("vi");
        t.replace('e', 0, "e");
        t.replace('e', 1, "ê");
        t.type_text("t");
        t.replace('j', 2, "ệt");
        t.type_text(" nam ");
    }
    assert_count(&t, "việt", 3);
    assert_count(&t, "việt nam", 3);
    for forbidden in ["vieetj", "viêt", "vie", "viê"] {
        assert_count(&t, forbidden, 0);
    }
    assert!(t.batch().corrections.is_empty(), "automatic IME replacements are not manual Backspace corrections");
}

#[test]
fn ime_replacement_is_applied_before_a_passed_key_char() {
    let mut t = Typist::new();
    for _ in 0..3 {
        t.collector.boundary();
        t.type_text("x");
        t.key(Input::Char { c: 'b', passed: true }, 1, "a");
        t.type_text(" ");
    }
    assert_count(&t, "ab", 3);
    assert_count(&t, "ba", 0);
}

#[test]
fn passed_backspace_deletes_one_more_character_in_addition_to_ime_deletions() {
    let mut t = Typist::new();
    for _ in 0..3 {
        t.collector.boundary();
        t.type_text("abcd");
        t.key(Input::Backspace { passed: true }, 2, "");
        t.type_text(" ");
    }
    let b = t.batch();
    assert_eq!(count(&b, "a", Category::Chat), 3);
    assert_count(&t, "ab", 0);
}

#[test]
fn corrections_require_three_occurrences_and_preserve_category() {
    let mut t = Typist::new();
    t.category = Category::Office;
    for _ in 0..2 {
        t.correction("nghỉa", "nghĩa");
    }
    assert!(t.batch().corrections.is_empty());
    t.correction("nghỉa", "nghĩa");
    let b = t.batch();
    assert_eq!(b.corrections.len(), 1);
    let c = &b.corrections[0];
    assert_eq!((c.from.as_str(), c.to.as_str(), c.c.as_str(), c.k), ("nghỉa", "nghĩa", "office", 3));
    assert_eq!(count(&b, "nghĩa", Category::Office), 3);
    assert_eq!(count(&b, "nghỉa", Category::Office), 0);
}

#[test]
fn corrections_reject_short_invalid_unchanged_and_unfinished_edits() {
    for (from, to) in [
        ("a", "b"),
        ("ab", "ab"),
        ("a1", "ab"),
        ("ab", "a1"),
        ("abcdefghijklmnopqrstuvwxy", "ab"),
        ("ab", "abcdefghijklmnopqrstuvwxy"),
    ] {
        let mut t = Typist::new();
        for _ in 0..3 {
            t.correction(from, to);
        }
        assert!(t.batch().corrections.is_empty(), "invalid correction {from:?} -> {to:?}");
    }
    let mut t = Typist::new();
    for _ in 0..3 {
        t.type_text("ab");
        t.backspace();
        t.type_text("c");
        t.collector.discard();
    }
    assert!(t.batch().corrections.is_empty());
}

#[test]
fn ordinary_habits_count_handled_keys_characters_backspaces_escape_and_shown() {
    let mut t = Typist::new();
    t.type_text("ab");
    t.backspace();
    t.type_text("c ");
    t.type_text("x");
    t.key(Input::Escape, 1, "x");
    t.type_text(" ");
    t.collector.suggestion_shown();
    t.collector.suggestion_shown();
    let h = t.batch().habits;
    assert_eq!(h.tokens, 2);
    assert_eq!(h.keystrokes, 8);
    assert_eq!(h.backspaces, 1, "manual Backspace count, excluding IME deletion operations");
    assert_eq!(h.escape_restores, 1);
    assert_eq!(h.suggestions_shown, 2);
    assert_eq!((h.tone_mid, h.tone_end), (0, 0));
    let mut plain = Typist::new();
    plain.type_text("xin chào ");
    assert_eq!(plain.batch().habits.chars, 9, "Unicode characters, not UTF-8 bytes");
}

#[test]
fn active_seconds_accumulate_only_gaps_strictly_below_five_seconds() {
    let mut t = Collector::new(START);
    for delta in [0, 2000, 6000, 11000, 17000, 20000] {
        t.key(START * 1000 + delta, Category::Chat, Input::Char { c: 'a', passed: true }, 0, "");
    }
    assert_eq!(t.batch(&header(), START + DAY).habits.active_seconds, 9);
}

#[test]
fn tone_habits_distinguish_mid_token_from_end_of_token() {
    let mut t = Typist::new();
    t.type_text("a");
    t.replace('s', 1, "á");
    t.type_text("n ");
    t.type_text("an");
    t.replace('s', 2, "án");
    t.type_text(" ");
    let h = t.batch().habits;
    assert_eq!((h.tone_mid, h.tone_end), (1, 1));
}

#[test]
fn accepted_suggestions_have_context_rank_lowercase_and_count_chosen_words() {
    let mut t = Typist::new();
    for _ in 0..3 {
        t.collector.boundary();
        t.type_text("hôm nay t dianchua");
        t.collector.suggestion_accepted("ĐI ĂN CHƯA", 2);
        t.type_text("bạn ");
    }
    let b = t.batch();
    assert_eq!(b.suggestions.accepted.len(), 1);
    let a = &b.suggestions.accepted[0];
    assert_eq!(
        (a.ctx.as_str(), a.input.as_str(), a.choice.as_str(), a.rank, a.k),
        ("nay t", "dianchua", "đi ăn chưa", 2, 3)
    );
    for text in ["t đi", "đi ăn chưa", "ăn chưa bạn"] {
        assert_count(&t, text, 3);
    }
    assert_count(&t, "dianchua", 0);
    assert_eq!(b.habits.tokens, 21);
}

#[test]
fn accepted_threshold_is_one_and_empty_context_is_present() {
    let mut t = Typist::new();
    t.type_text("chao");
    t.collector.suggestion_accepted("chào", 5);
    let b = t.batch();
    assert_eq!(b.suggestions.accepted.len(), 1);
    assert_eq!(b.suggestions.accepted[0].k, 1);
    assert!(b.ngrams.is_empty());
    let value = serde_json::to_value(&b).unwrap();
    assert_eq!(value["suggestions"]["accepted"][0]["ctx"], "");
}

#[test]
fn invalid_suggestion_input_choice_and_rank_record_nothing() {
    let over48 = "abcde".repeat(10); // 50 letters > 48
    let cases = [
        ("", "chào", 1),
        ("a1", "chào", 1),
        ("a-b", "chào", 1),
        (over48.as_str(), "chào", 1),
        ("chao", "", 1),
        ("chao", "a1", 1),
        ("chao", "a  b", 1),
        ("chao", "abcdefghijklmnopqrstuvwxy", 1),
        ("chao", "chào", 0),
        ("chao", "chào", 6),
    ];
    for (input, choice, rank) in cases {
        let mut t = Typist::new();
        t.type_text(input);
        t.collector.suggestion_accepted(choice, rank);
        let b = t.batch();
        assert!(b.suggestions.accepted.is_empty(), "{input:?} => {choice:?}, rank {rank}");
        assert_eq!(b.habits.tokens, 0, "invalid acceptance must not commit chosen words");
    }
}

#[test]
fn suggestion_input_accepts_exactly_forty_eight_letters() {
    let mut t = Typist::new();
    let input = "ab".repeat(24); // 48 letters
    t.type_text(&input);
    t.collector.suggestion_accepted("xin chào", 1);
    let b = t.batch();
    assert_eq!(b.suggestions.accepted.len(), 1);
    assert_eq!(b.suggestions.accepted[0].input, input);
}

#[test]
fn dismissed_suggestions_use_current_unicode_character_length_bucket() {
    let mut t = Typist::new();
    for len in [1, 4, 5, 8, 9, 16, 17, 32] {
        t.collector.discard();
        t.type_text(&"ệ".repeat(len));
        t.collector.suggestion_shown();
        t.collector.suggestion_dismissed();
    }
    let b = t.batch();
    assert_eq!(b.suggestions.dismissed.len(), 4);
    for bucket in ["1-4", "5-8", "9-16", "17+"] {
        assert_eq!(
            b.suggestions.dismissed.iter().find(|d| d.len == bucket).map(|d| d.k),
            Some(2),
            "{bucket}"
        );
    }
    assert_eq!(b.habits.suggestions_shown, 8);
}

#[test]
fn overrides_and_undo_repair_enforce_schema_v2_rules() {
    let mut t = Typist::new();
    t.type_text("đi vào ");
    t.collector.suggestion_overridden("conga", "CỔNG A", "con gà", "telex_override");
    t.collector.suggestion_overridden("wfh", "wfh", "", "empty_miss");
    t.collector.suggestion_overridden("vibe", "vibe", "vì bé", "dismissed_typed");

    // Invalid overrides must be dropped silently.
    t.collector.suggestion_overridden("a1", "chào", "", "telex_override");
    t.collector.suggestion_overridden("chao", "chào", "chào", "telex_override"); // committed == rejected
    t.collector.suggestion_overridden("chao", "chào", "", "undo_repair"); // undo_repair requires rejected != ""
    t.collector.suggestion_overridden("chao", "chào", "", "rank_override"); // rank_override requires rejected != ""
    t.collector.suggestion_overridden("chao", "chào", "", "unknown_reason");

    // Undo-repair within 10s retracts both accepted and rank_override, emitting undo_repair.
    t.collector.boundary();
    t.type_text("đi vào conga");
    t.collector.suggestion_accepted_with_top("con gà", 2, Some("còn gà"));
    for _ in 0..7 {
        t.backspace();
    }
    t.type_text("cổng a ");

    // After > 10s, Backspace does NOT retract the earlier accepted entry.
    t.collector.boundary();
    t.type_text("xinchao");
    t.collector.suggestion_accepted("xin chào", 1);
    t.ms += UNDO_WINDOW_MS + 500;
    t.backspace();
    t.type_text(" ");

    let b = t.batch();
    assert_eq!(
        b.suggestions.accepted,
        vec![Accepted {
            ctx: "".into(),
            input: "xinchao".into(),
            choice: "xin chào".into(),
            rank: 1,
            k: 1
        }]
    );
    assert!(b.suggestions.overrides.iter().any(|o| {
        o.ctx == "đi vào"
            && o.input == "conga"
            && o.committed == "cổng a"
            && o.rejected == "con gà"
            && o.reason == "undo_repair"
            && o.k == 1
    }));
    assert!(!b.suggestions.overrides.iter().any(|o| o.reason == "rank_override"));
    assert_server_body(&b);
}

#[test]
fn seven_day_carryover_promotes_recurring_zipf_items_and_bounds_map() {
    let mut c = Collector::new(START);
    for i in 0..4200 {
        let w = name(i);
        for ch in format!("{w}. ").chars() {
            c.key(START * 1000, Category::Chat, Input::Char { c: ch, passed: true }, 0, "");
        }
    }
    c.restart(START + DAY);
    assert!(c.is_empty(), "carryover alone must not trigger empty daily batches");
    // Only MAX_CARRYOVER (4096) sub-threshold items are retained.
    for i in 0..4200 {
        let w = name(i);
        for ch in format!("{w}. ").chars() {
            c.key((START + DAY) * 1000, Category::Chat, Input::Char { c: ch, passed: true }, 0, "");
        }
        for ch in format!("{w}. ").chars() {
            c.key((START + DAY) * 1000, Category::Chat, Input::Char { c: ch, passed: true }, 0, "");
        }
    }
    let b = c.batch(&header(), START + 2 * DAY);
    // Carried items have k = 1 + 2 = 3 -> all 4096 carried items reach k = 3, capped to MAX_NGRAMS = 3000;
    // the 104 evicted items have k = 2 < 3!
    let mut c_check = Collector::new(START);
    for i in 0..4200 {
        let w = name(i);
        for ch in format!("{w}. ").chars() {
            c_check.key(START * 1000, Category::Chat, Input::Char { c: ch, passed: true }, 0, "");
        }
    }
    c_check.restart(START + DAY);
    for i in 0..4200 {
        let w = name(i);
        for ch in format!("{w}. ").chars() {
            c_check.key((START + DAY) * 1000, Category::Chat, Input::Char { c: ch, passed: true }, 0, "");
        }
    }
    c_check.restart(START + 2 * DAY);
    let mut promoted = 0usize;
    for i in 0..4200 {
        let mut probe = c_check.clone();
        let w = name(i);
        for ch in format!("{w}. ").chars() {
            probe.key((START + 2 * DAY) * 1000, Category::Chat, Input::Char { c: ch, passed: true }, 0, "");
        }
        if !probe.batch(&header(), START + 3 * DAY).ngrams.is_empty() {
            promoted += 1;
        }
    }
    assert_eq!(promoted, 4096);
    assert_server_body(&b);
}

#[test]
fn client_counts_clamp_to_max_client_count_v2() {
    let mut t = Typist::new();
    for _ in 0..620 {
        t.type_text("chào ");
        t.collector.boundary();
    }
    let b = t.batch();
    assert_eq!(b.ngrams[0].k, MAX_CLIENT_COUNT);
    assert!(b.habits.tokens > MAX_CLIENT_COUNT);
    assert_server_body(&b);
}

#[test]
fn ngram_cap_keeps_highest_counts_then_lexical_text() {
    let mut t = Typist::new();
    let mut words: Vec<_> = (0..3005).map(name).collect();
    words.sort();
    for word in words.iter().rev() {
        for _ in 0..3 {
            t.type_text(word);
            t.collector.boundary();
        }
    }
    for _ in 0..5 {
        t.type_text("zyxwv");
        t.collector.boundary();
    }
    let b = t.batch();
    assert_eq!(b.ngrams.len(), 3000);
    assert_eq!((b.ngrams[0].g.as_str(), b.ngrams[0].k), ("zyxwv", 5));
    let actual: Vec<_> = b.ngrams[1..].iter().map(|g| g.g.as_str()).collect();
    let expected: Vec<_> = words[..2999].iter().map(String::as_str).collect();
    assert_eq!(actual, expected, "ties must use text, not insertion order");
}

#[test]
fn correction_cap_limits_distinct_entries_and_preserves_counts() {
    let mut t = Typist::new();
    for i in 0..505 {
        for _ in 0..3 {
            t.correction(&name(i), "fixed");
        }
    }
    for _ in 0..5 {
        t.correction("zyxwv", "fixed");
    }
    let b = t.batch();
    assert_eq!(b.corrections.len(), 500);
    let distinct: BTreeSet<_> = b.corrections.iter().map(|c| c.from.as_str()).collect();
    assert_eq!(distinct.len(), 500);
    for c in &b.corrections {
        assert_eq!(c.to, "fixed");
        assert_eq!(c.k, if c.from == "zyxwv" { 5 } else { 3 });
    }
}

#[test]
fn suggestion_cap_limits_distinct_entries_and_preserves_counts() {
    let mut t = Typist::new();
    for i in 0..505 {
        t.collector.boundary();
        t.type_text("a");
        t.collector.suggestion_accepted(&name(i), 1);
    }
    for _ in 0..5 {
        t.collector.boundary();
        t.type_text("a");
        t.collector.suggestion_accepted("zyxwv", 1);
    }
    let b = t.batch();
    assert_eq!(b.suggestions.accepted.len(), 500);
    let distinct: BTreeSet<_> = b.suggestions.accepted.iter().map(|a| a.choice.as_str()).collect();
    assert_eq!(distinct.len(), 500);
    for a in &b.suggestions.accepted {
        assert_eq!((a.ctx.as_str(), a.input.as_str(), a.rank), ("", "a", 1));
        assert_eq!(a.k, if a.choice == "zyxwv" { 5 } else { 1 });
    }
}

fn assert_keys(value: &Value, expected: &[&str]) {
    let actual: BTreeSet<_> = value.as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(actual, expected.iter().copied().collect());
}

fn assert_lowercase_field(value: &Value, empty_ok: bool) {
    let text = value.as_str().unwrap();
    assert!(text.chars().count() <= 96, "field exceeds server v2 limit: {text:?}");
    if text.is_empty() && empty_ok {
        return;
    }
    let words: Vec<&str> = text.split(' ').collect();
    assert!((1..=8).contains(&words.len()), "phrase word count out of bounds: {text:?}");
    assert!(
        words.iter().all(|word| {
            let n = word.chars().count();
            (1..=24).contains(&n) && word.chars().all(|c| c.is_alphabetic() && c.is_lowercase())
        }),
        "server lowercase-letter regex rejects {text:?}"
    );
}

fn assert_server_body(b: &Batch) {
    let v = serde_json::to_value(b).unwrap();
    assert_keys(
        &v,
        &[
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
        ],
    );
    assert_eq!(v["schema"], 2);
    assert!((2..=1000).contains(&v["terms_version"].as_u64().unwrap()));
    assert_eq!(v["install_id"], header().install_id);
    assert_eq!(v["app_version"], header().app_version);
    for time in [&b.period_start, &b.period_end] {
        let secs = parse_rfc3339(time).expect("real RFC3339 calendar date");
        assert_eq!(rfc3339(secs), *time);
        assert!((2020..=2100).contains(&time[..4].parse::<u32>().unwrap()));
    }
    assert_keys(
        &v["settings"],
        &["method", "charset", "modern_tone", "spell_check", "quick_telex", "ai_suggest"],
    );
    assert_eq!(v["settings"], serde_json::to_value(header().settings).unwrap());
    assert_keys(
        &v["habits"],
        &[
            "tokens",
            "keystrokes",
            "backspaces",
            "escape_restores",
            "tone_mid",
            "tone_end",
            "active_seconds",
            "chars",
            "suggestions_shown",
        ],
    );
    for counter in v["habits"].as_object().unwrap().values() {
        assert!(counter.as_u64().is_some_and(|n| n <= 1_000_000_000));
    }
    assert_keys(&v["suggestions"], &["accepted", "dismissed", "overrides"]);
    assert!(
        b.ngrams.len() <= 3000
            && b.corrections.len() <= 500
            && b.suggestions.accepted.len() <= 500
            && b.suggestions.overrides.len() <= 500
    );
    for row in v["ngrams"].as_array().unwrap() {
        assert_keys(row, &["g", "n", "c", "k"]);
        assert_lowercase_field(&row["g"], false);
        let n = row["g"].as_str().unwrap().split(' ').count();
        assert!((1..=3).contains(&n));
        assert_eq!(row["n"], n);
        assert!((3..=500).contains(&row["k"].as_u64().unwrap()));
        assert!(["chat", "browser", "office", "code", "other"].contains(&row["c"].as_str().unwrap()));
    }
    for row in v["corrections"].as_array().unwrap() {
        assert_keys(row, &["from", "to", "c", "k"]);
        assert_lowercase_field(&row["from"], false);
        assert_lowercase_field(&row["to"], false);
        assert!(row["from"].as_str().unwrap().chars().count() >= 2);
        assert!((3..=500).contains(&row["k"].as_u64().unwrap()));
        assert!(["chat", "browser", "office", "code", "other"].contains(&row["c"].as_str().unwrap()));
    }
    for row in v["suggestions"]["accepted"].as_array().unwrap() {
        assert_keys(row, &["ctx", "input", "choice", "rank", "k"]);
        assert_lowercase_field(&row["ctx"], true);
        assert_lowercase_field(&row["choice"], false);
        let input = row["input"].as_str().unwrap();
        assert!((1..=48).contains(&input.chars().count()) && input.chars().all(char::is_alphabetic));
        assert!((1..=5).contains(&row["rank"].as_u64().unwrap()));
        assert!((1..=500).contains(&row["k"].as_u64().unwrap()));
        assert!(row["ctx"].as_str().unwrap().split_whitespace().count() <= 2);
    }
    for row in v["suggestions"]["dismissed"].as_array().unwrap() {
        assert_keys(row, &["len", "k"]);
        assert!(["1-4", "5-8", "9-16", "17+"].contains(&row["len"].as_str().unwrap()));
        assert!((1..=500).contains(&row["k"].as_u64().unwrap()));
    }
    for row in v["suggestions"]["overrides"].as_array().unwrap() {
        assert_keys(row, &["ctx", "input", "committed", "rejected", "reason", "k"]);
        assert_lowercase_field(&row["ctx"], true);
        assert_lowercase_field(&row["committed"], false);
        assert_lowercase_field(&row["rejected"], true);
        let input = row["input"].as_str().unwrap();
        assert!((1..=48).contains(&input.chars().count()));
        let in_words: Vec<&str> = input.split(' ').collect();
        assert!((1..=8).contains(&in_words.len()));
        assert!(in_words
            .iter()
            .all(|w| (1..=24).contains(&w.len()) && w.bytes().all(|b| b.is_ascii_lowercase())));
        let reason = row["reason"].as_str().unwrap();
        assert!(OVERRIDE_REASONS.contains(&reason));
        let committed = row["committed"].as_str().unwrap();
        let rejected = row["rejected"].as_str().unwrap();
        assert_ne!(committed, rejected);
        if matches!(reason, "undo_repair" | "rank_override") {
            assert!(!rejected.is_empty());
        }
        assert!((1..=500).contains(&row["k"].as_u64().unwrap()));
    }
    let bytes = serde_json::to_vec(b).unwrap().len();
    assert!(bytes <= 256 * 1024, "batch is {bytes} bytes; server maximum is 262144 bytes");
}

#[test]
fn batch_json_has_exact_protocol_shape_and_valid_fields() {
    let mut t = Typist::new();
    for _ in 0..3 {
        t.collector.boundary();
        t.type_text("t đi ăn chưa ");
        t.correction("nghỉa", "nghĩa");
    }
    t.collector.boundary();
    t.type_text("t dianchua");
    t.collector.suggestion_shown();
    t.collector.suggestion_dismissed();
    t.collector.suggestion_accepted_with_top("đi ăn chưa", 2, Some("dì ăn chưa"));
    let b = t.batch();
    assert!(!b.ngrams.is_empty() && !b.corrections.is_empty());
    assert!(
        !b.suggestions.accepted.is_empty()
            && !b.suggestions.dismissed.is_empty()
            && !b.suggestions.overrides.is_empty()
    );
    assert_eq!(b.period_start, rfc3339(START));
    assert_eq!(b.period_end, rfc3339(START + 2 * DAY));
    assert_server_body(&b);
}

#[test]
fn uncased_alphabetic_tokens_must_not_violate_server_lowercase_regex() {
    let mut t = Typist::new();
    for _ in 0..3 {
        t.collector.boundary();
        t.type_text("中 ");
        t.correction("中文", "中国");
    }
    t.collector.boundary();
    t.type_text("abc");
    t.collector.suggestion_accepted("中文", 1);
    assert_server_body(&t.batch());
}

#[test]
fn accepted_choice_must_fit_the_ninety_six_character_server_field_limit() {
    let mut t = Typist::new();
    let choice = ["abcdefghijklmnopqrstuvwx"; 5].join(" "); // 124 chars > 96
    t.type_text("a");
    t.collector.suggestion_accepted(&choice, 1);
    assert_server_body(&t.batch());
}

#[test]
fn worst_case_capped_batch_also_respects_256_kib_body_limit() {
    let mut t = Typist::new();
    for i in 0..1100 {
        let word = format!("{}{}", "ệá".repeat(6), name(i)); // 19 letters, multi-byte UTF-8
        for _ in 0..3 {
            t.collector.boundary();
            t.type_text(&format!("{word} {word} {word} "));
        }
    }
    assert_server_body(&t.batch());
}

#[test]
fn persistence_round_trip_excludes_unfinished_token() {
    let mut t = Typist::new();
    for _ in 0..3 {
        t.type_text("public ");
        t.collector.boundary();
    }
    t.type_text("privatesecret");
    let before = serde_json::to_value(t.batch()).unwrap();
    let persisted = serde_json::to_string(&t.collector).unwrap();
    assert!(!persisted.contains("privatesecret"), "unfinished text leaked into persisted aggregates");
    let mut restored: Collector = serde_json::from_str(&persisted).unwrap();
    assert_eq!(serde_json::to_value(restored.batch(&header(), START + 2 * DAY)).unwrap(), before);
    for _ in 0..3 {
        restored.key(t.ms + 100, Category::Chat, Input::Char { c: ' ', passed: true }, 0, "");
        restored.boundary();
    }
    let b = restored.batch(&header(), START + 2 * DAY);
    assert_eq!(count(&b, "public", Category::Chat), 3);
    assert!(b.ngrams.iter().all(|g| !g.g.contains("private")));
    assert_eq!(b.habits.tokens, 3, "restored unfinished text must not be committed even below the sending threshold");
}

#[test]
fn restart_starts_new_period_and_clears_all_aggregates() {
    let mut t = Typist::new();
    assert!(t.collector.is_empty());
    assert_eq!(t.collector.period_start(), START);
    for _ in 0..3 {
        t.correction("ab", "ac");
    }
    t.type_text("a");
    t.collector.suggestion_shown();
    t.collector.suggestion_dismissed();
    t.collector.suggestion_accepted("chào", 1);
    t.type_text("secret");
    assert!(!t.collector.is_empty());
    t.collector.restart(START + DAY);
    assert!(t.collector.is_empty());
    assert_eq!(t.collector.period_start(), START + DAY);
    let b = t.batch();
    assert!(b.ngrams.is_empty() && b.corrections.is_empty());
    assert!(
        b.suggestions.accepted.is_empty()
            && b.suggestions.dismissed.is_empty()
            && b.suggestions.overrides.is_empty()
    );
    assert_eq!(b.period_start, rfc3339(START + DAY));
    for (counter, value) in serde_json::to_value(b.habits).unwrap().as_object().unwrap() {
        assert_eq!(value, 0, "restart must clear habit {counter}");
    }
}

#[test]
fn categories_and_exclusions_use_only_executable_case_insensitively() {
    for (category, text) in [
        (Category::Chat, "chat"),
        (Category::Browser, "browser"),
        (Category::Office, "office"),
        (Category::Code, "code"),
        (Category::Other, "other"),
    ] {
        assert_eq!(category.as_str(), text);
        assert_eq!(Category::parse(text).unwrap().as_str(), text);
        assert_eq!(serde_json::to_value(category).unwrap(), text);
    }
    assert!(Category::parse("unknown").is_none());
    for (exe, expected) in [
        ("chrome.exe", "browser"),
        ("WINWORD.EXE", "office"),
        ("Code.exe", "code"),
        ("unknown.exe", "other"),
    ] {
        assert_eq!(categorize(exe).as_str(), expected, "{exe}");
    }
    assert!(is_excluded("", &[]));
    for extra in [vec!["Private".into()], vec!["PRIVATE.EXE".into()]] {
        assert!(is_excluded("private.exe", &extra));
        assert!(is_excluded("PRIVATE", &extra), "optional .exe suffix must match in either spelling: extra={extra:?}");
        assert!(!is_excluded("privateish.exe", &extra));
    }
    assert!(!BUILTIN_EXCLUDED.is_empty());
    for exe in BUILTIN_EXCLUDED {
        assert!(is_excluded(exe, &[]), "built-in {exe}");
        assert!(is_excluded(&exe.to_uppercase(), &[]));
    }
    for exe in [
        "VIMEK.exe",
        "VIMEK64.exe",
        "VIMEK32.exe",
        "vimek.exe",
        "vimek64.exe",
        "VIMEK32.EXE",
        r"C:\Program Files\VIMEK\VIMEK.exe",
        r"C:\Program Files\VIMEK\VIMEK64.exe",
        r"C:\Program Files\VIMEK\VIMEK32.exe",
        "vimek64",
        "VIMEK32",
    ] {
        assert!(is_excluded(exe, &[]), "VIMEK's own process must be excluded: {exe}");
    }
    for exe in ["vimek640.exe", "notvimek64.exe"] {
        assert!(!is_excluded(exe, &[]), "lookalike must not be excluded: {exe}");
    }
}

#[test]
fn rfc3339_round_trip_and_real_calendar_validation() {
    for (seconds, expected) in [
        (0, "1970-01-01T00:00:00Z"),
        (951_782_400, "2000-02-29T00:00:00Z"),
        (1_796_256_000, "2026-12-03T00:00:00Z"),
    ] {
        assert_eq!(rfc3339(seconds), expected);
        assert_eq!(parse_rfc3339(expected), Some(seconds));
    }
    for invalid in [
        "",
        "2026-02-29T00:00:00Z",
        "2026-02-30T00:00:00Z",
        "2026-04-31T00:00:00Z",
        "2026-00-01T00:00:00Z",
        "2026-12-03T24:00:00Z",
        "2026-12-03T00:60:00Z",
    ] {
        assert!(parse_rfc3339(invalid).is_none(), "not a real calendar time: {invalid}");
    }
}
