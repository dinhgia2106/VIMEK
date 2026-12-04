//! Independent tests of the optional TSF integration's public contracts.

use super::session::{ImeSession, SuggestHost};
use crate::settings::{Settings, Typing};
use std::sync::{Arc, Mutex};
use vimek_core::suggest::SuggestRun;
use vimek_core::{Charset, InputMethod};
use vimek_ime_proto::{KeyAction, TestAction, FLAG_ALT, FLAG_CTRL, FLAG_SHIFT, FLAG_WIN};
use windows::Win32::Foundation::RECT;

#[derive(Default)]
struct PopupState {
    visible: bool,
    candidates: Vec<String>,
    changes: usize,
    hides: usize,
    selected: Vec<String>,
}

#[derive(Clone, Default)]
struct MockSuggestHost(Arc<Mutex<PopupState>>);

impl MockSuggestHost {
    fn show(&self, candidates: &[&str]) {
        let mut state = self.0.lock().unwrap();
        state.candidates = candidates.iter().map(|s| (*s).into()).collect();
        state.visible = true;
    }
}

impl SuggestHost for MockSuggestHost {
    fn is_visible(&self) -> bool {
        self.0.lock().unwrap().visible
    }

    fn shown_for(&self, _run: &SuggestRun) -> Vec<String> {
        let state = self.0.lock().unwrap();
        if state.visible { state.candidates.clone() } else { Vec::new() }
    }

    fn selected(&self, _run: &SuggestRun, candidate: &str) {
        self.0.lock().unwrap().selected.push(candidate.into());
    }

    fn changed(&self, _run: &SuggestRun, _game: bool, _caret: Option<RECT>) {
        self.0.lock().unwrap().changes += 1;
    }

    fn hide(&self) {
        let mut state = self.0.lock().unwrap();
        state.hides += 1;
        state.visible = false;
    }
}

fn settings() -> Settings {
    Settings {
        ime_enabled: true,
        vietnamese: true,
        method: InputMethod::Telex,
        charset: Charset::Unicode,
        known_games: false,
        auto_capitalize: false,
        ..Settings::default()
    }
}

fn session(settings: Settings) -> (ImeSession<MockSuggestHost>, MockSuggestHost) {
    let host = MockSuggestHost::default();
    (ImeSession::with_host(settings, "contract-editor.exe".into(), host.clone()), host)
}

fn test_key(session: &mut ImeSession<MockSuggestHost>, vk: u16, flags: u8, repeat: bool, editable: bool, password: bool) -> TestAction {
    session.test_key(1, vk, flags, repeat, editable, password, None)
}

fn key_down(session: &mut ImeSession<MockSuggestHost>, vk: u16, flags: u8, repeat: bool, editable: bool, password: bool) -> KeyAction {
    session.key_down(1, vk, flags, repeat, editable, password, None)
}

fn physical_key(c: char) -> (u16, u8) {
    match c {
        'a'..='z' => (c.to_ascii_uppercase() as u16, 0),
        'A'..='Z' => (c as u16, FLAG_SHIFT),
        '0'..='9' => (c as u16, 0),
        ' ' => (0x20, 0),
        '\n' => (0x0D, 0),
        '\t' => (0x09, 0),
        '.' => (0xBE, 0),
        ',' => (0xBC, 0),
        '/' => (0xBF, 0),
        '-' => (0xBD, 0),
        '[' => (0xDB, 0),
        ']' => (0xDD, 0),
        '{' => (0xDB, FLAG_SHIFT),
        '}' => (0xDD, FLAG_SHIFT),
        _ => panic!("No physical key mapped for {c:?}"),
    }
}

fn press(session: &mut ImeSession<MockSuggestHost>, vk: u16, flags: u8) -> KeyAction {
    assert_eq!(test_key(session, vk, flags, false, true, false), TestAction::Eat);
    key_down(session, vk, flags, false, true, false)
}

fn type_composition(session: &mut ImeSession<MockSuggestHost>, text: &str, underline: bool) {
    for c in text.chars() {
        let (vk, flags) = physical_key(c);
        let action = press(session, vk, flags);
        let KeyAction::UpdateComposition { text, cursor_utf16, underline: actual } = action else {
            panic!("Expected composition update for {c:?}, got {action:?}");
        };
        assert!(!text.is_empty());
        assert_eq!(cursor_utf16 as usize, text.encode_utf16().count());
        assert_eq!(actual, underline);
        assert_eq!(session.composition_text(), text);
        assert!(session.is_composing());
    }
}

#[test]
fn telex_updates_preedit_and_commits_space_with_configured_underline() {
    for underline in [false, true] {
        let (mut session, _) = session(Settings { ime_underline: underline, ..settings() });
        let expected = ["v", "vi", "vie", "viê", "viêt", "việt"];
        for (c, text) in "vieetj".chars().zip(expected) {
            let (vk, flags) = physical_key(c);
            assert_eq!(press(&mut session, vk, flags), KeyAction::UpdateComposition {
                text: text.into(), cursor_utf16: text.encode_utf16().count() as u32, underline,
            });
        }
        assert_eq!(press(&mut session, 0x20, 0), KeyAction::Commit { text: "việt ".into() });
        assert!(!session.is_composing());
        assert_eq!(session.composition_text(), "");
    }
}

#[test]
fn vni_enter_commits_and_passes_enter_to_the_application() {
    let (mut session, _) = session(Settings { method: InputMethod::Vni, ..settings() });
    type_composition(&mut session, "tie6ng1", true);
    assert_eq!(session.composition_text(), "tiếng");
    assert_eq!(test_key(&mut session, 0x0D, 0, false, true, false), TestAction::CommitAndPass { text: "tiếng".into() });
    assert!(!session.is_composing());
}

#[test]
fn disabled_or_uneditable_contexts_pass_keys_and_finish_existing_composition() {
    for disabled in [false, true] {
        let (mut idle, _) = session(Settings { ime_enabled: !disabled, ..settings() });
        assert_eq!(test_key(&mut idle, 0x41, 0, false, disabled, false), TestAction::Pass);
        assert_eq!(key_down(&mut idle, 0x41, 0, false, disabled, false), KeyAction::Pass);
        assert!(!idle.is_composing());

        let (mut active, _) = session(settings());
        type_composition(&mut active, "as", true);
        if disabled {
            active.sync_settings(Settings { ime_enabled: false, ..settings() });
        }
        assert_eq!(test_key(&mut active, 0x42, 0, false, disabled, false), TestAction::CommitAndPass { text: "á".into() });
        assert!(!active.is_composing());
    }
}

#[test]
fn password_input_never_reaches_suggestion_host() {
    let (mut session, host) = session(Settings { ai_suggest: true, ..settings() });
    host.show(&["secret"]);
    for c in "password".chars() {
        let (vk, flags) = physical_key(c);
        let tested = test_key(&mut session, vk, flags, false, true, true);
        if tested == TestAction::Eat {
            let _ = key_down(&mut session, vk, flags, false, true, true);
        }
    }
    let state = host.0.lock().unwrap();
    assert_eq!(state.changes, 0, "Password text must never be submitted for suggestions");
    assert!(state.hides > 0);
    assert!(!state.visible);
}

#[test]
fn english_mode_and_english_app_pass_vietnamese_keys_through() {
    for english_app in [false, true] {
        let mut settings = settings();
        if english_app {
            settings.english_apps = vec!["contract-editor.exe".into()];
        } else {
            settings.vietnamese = false;
        }
        let (mut session, _) = session(settings);
        for c in "as".chars() {
            let (vk, flags) = physical_key(c);
            assert_eq!(test_key(&mut session, vk, flags, false, true, false), TestAction::Pass);
            assert_eq!(key_down(&mut session, vk, flags, false, true, false), KeyAction::Pass);
        }
        assert!(!session.is_composing());
    }
}

#[test]
fn english_macros_expand_when_explicitly_enabled() {
    for english_app in [false, true] {
        let mut settings = Settings {
            vietnamese: english_app,
            macros_enabled: true,
            macro_in_english: true,
            macros: vec![("btw".into(), "by the way".into())],
            ..settings()
        };
        if english_app { settings.english_apps = vec!["contract-editor.exe".into()]; }
        let (mut session, _) = session(settings);
        type_composition(&mut session, "btw", true);
        assert_eq!(press(&mut session, 0x20, 0), KeyAction::Commit { text: "by the way ".into() });
        assert!(!session.is_composing());
    }
}

#[test]
fn symbol_macros_commit_the_expansion_through_tsf() {
    for (typed, expected) in [("/- ", "divider "), ("/wb ", "welcome back "), ("/wb\n", "welcome back\n"), ("/-\t", "divider\t")] {
        let (mut session, _) = session(Settings {
            macros_enabled: true,
            macros: vec![("/-".into(), "divider".into()), ("/wb".into(), "welcome back".into())],
            ..settings()
        });
        assert_eq!(tsf_visible_text(&mut session, typed), expected);
        assert!(!session.is_composing());
    }
}

#[test]
fn digit_macro_backspace_edits_preedit_before_tsf_commit() {
    let (mut session, _) = session(Settings {
        macros_enabled: true,
        macros: vec![("/in41".into(), "info one".into()), ("/in42".into(), "info two".into())],
        ..settings()
    });
    assert_eq!(tsf_visible_text(&mut session, "/in41\u{8}2 "), "info two ");
    assert!(!session.is_composing());
}

#[test]
fn simple_telex_brackets_pass_through_tsf_without_transformation() {
    for method in [InputMethod::SimpleTelex1, InputMethod::SimpleTelex2] {
        for c in "[]{}".chars() {
            let (mut session, _) = session(Settings { method, ..settings() });
            let (vk, flags) = physical_key(c);
            assert_eq!(test_key(&mut session, vk, flags, false, true, false), TestAction::Pass);
            assert!(!session.is_composing());
        }
        let (mut session, _) = session(Settings { method, ..settings() });
        assert_eq!(tsf_visible_text(&mut session, "[]{}"), "[]{}");
        type_composition(&mut session, "tieengs", true);
        assert_eq!(session.composition_text(), "tiếng");
        assert_eq!(press(&mut session, 0x20, 0), KeyAction::Commit { text: "tiếng ".into() });
    }
}

// Model the application side of the TSF protocol, including keys passed naturally.
fn tsf_visible_text(session: &mut ImeSession<MockSuggestHost>, keys: &str) -> String {
    let mut committed = String::new();
    let mut composition = String::new();
    for c in keys.chars() {
        let (vk, flags) = if c == '\u{8}' { (0x08, 0) } else { physical_key(c) };
        let natural = match test_key(session, vk, flags, false, true, false) {
            TestAction::Pass => true,
            TestAction::CommitAndPass { text } => {
                committed.push_str(&text); composition.clear(); true
            }
            TestAction::Eat => {
                match key_down(session, vk, flags, false, true, false) {
                    KeyAction::Pass => {
                        if c == '\u{8}' { committed.pop(); } else { committed.push(c); }
                    }
                    KeyAction::Swallow => {}
                    KeyAction::UpdateComposition { text, cursor_utf16, .. } => {
                        assert_eq!(cursor_utf16 as usize, text.encode_utf16().count());
                        composition = text;
                    }
                    KeyAction::Commit { text } => { committed.push_str(&text); composition.clear(); }
                    KeyAction::CancelComposition => composition.clear(),
                    KeyAction::ReplaceAndCommit { delete_before_comp_utf16, text } => {
                        let mut remaining = delete_before_comp_utf16 as usize;
                        while remaining > 0 {
                            let removed = committed.pop().expect("replacement must stay inside the document");
                            remaining = remaining.checked_sub(removed.len_utf16()).expect("replacement must not split a surrogate pair");
                        }
                        committed.push_str(&text); composition.clear();
                    }
                }
                false
            }
        };
        if natural {
            if c == '\u{8}' { committed.pop(); } else { committed.push(c); }
        }
        assert_eq!(session.composition_text(), composition, "key {c:?}");
    }
    committed.push_str(&composition);
    committed
}

#[test]
fn modifier_chords_commit_and_reset_composition() {
    for flags in [FLAG_CTRL, FLAG_ALT, FLAG_WIN, FLAG_CTRL | FLAG_ALT] {
        let (mut session, _) = session(settings());
        type_composition(&mut session, "as", true);
        assert_eq!(test_key(&mut session, 0x43, flags, false, true, false), TestAction::CommitAndPass { text: "á".into() });
        assert!(!session.is_composing());
        type_composition(&mut session, "b", true);
        assert_eq!(session.composition_text(), "b");
    }
}

#[test]
fn left_arrow_commits_and_clears_composition() {
    let (mut session, _) = session(settings());
    type_composition(&mut session, "as", true);
    assert_eq!(test_key(&mut session, 0x25, 0, false, true, false), TestAction::CommitAndPass { text: "á".into() });
    assert_eq!(session.composition_text(), "");
    assert!(!session.is_composing());
    assert_eq!(test_key(&mut session, 0x25, 0, false, true, false), TestAction::Pass);
}

#[test]
fn backspace_edits_preedit_then_cancels_and_passes_when_idle() {
    let (mut session, _) = session(settings());
    assert_eq!(test_key(&mut session, 0x08, 0, false, true, false), TestAction::Pass);
    type_composition(&mut session, "ab", true);
    assert_eq!(press(&mut session, 0x08, 0), KeyAction::UpdateComposition { text: "a".into(), cursor_utf16: 1, underline: true });
    assert_eq!(press(&mut session, 0x08, 0), KeyAction::CancelComposition);
    assert!(!session.is_composing());
    assert_eq!(test_key(&mut session, 0x08, 0, false, true, false), TestAction::Pass);
}

#[test]
fn escape_restores_literal_keys_or_commits_and_passes_by_setting() {
    for restore in [false, true] {
        let (mut session, _) = session(Settings { escape_restores: restore, ..settings() });
        type_composition(&mut session, "as", true);
        if restore {
            assert_eq!(press(&mut session, 0x1B, 0), KeyAction::Commit { text: "as".into() });
        } else {
            assert_eq!(test_key(&mut session, 0x1B, 0, false, true, false), TestAction::CommitAndPass { text: "á".into() });
        }
        assert!(!session.is_composing());
    }
}

fn ai_settings() -> Settings {
    let mut settings = settings();
    settings.set_typing(Typing::Ai);
    settings
}

#[test]
fn ai_candidates_one_through_five_replace_preedit_and_swallow_duplicate_space() {
    for index in 0..5 {
        for typed in ["xin", "Xin", "XIN"] {
            let (mut session, host) = session(ai_settings());
            type_composition(&mut session, typed, false);
            host.show(&["xin chào", "xin chào", "xin chào", "xin chào", "xin chào"]);
            assert_eq!(press(&mut session, 0x31 + index, 0), KeyAction::Commit { text: "xin chào ".into() });
            assert!(!session.is_composing());
            assert_eq!(host.0.lock().unwrap().selected.len(), 1);
            assert_eq!(press(&mut session, 0x20, 0), KeyAction::Swallow);
        }
    }
}

#[test]
fn ai_candidate_insertion_normalizes_and_preserves_proper_nouns() {
    for candidate in ["yêu việt nam", "yêu Việt Nam"] {
        let (mut session, host) = session(ai_settings());
        type_composition(&mut session, "YEU", false);
        host.show(&[candidate]);
        assert_eq!(press(&mut session, 0x31, 0), KeyAction::Commit { text: "yêu Việt Nam ".into() });
    }
}

#[test]
fn ai_only_disables_underline_even_when_requested() {
    for underline in [false, true] {
        let (mut session, _) = session(Settings { ime_underline: underline, ..ai_settings() });
        type_composition(&mut session, "xin", false);
    }
}

#[test]
fn ai_selection_uses_the_requested_candidate_index() {
    for index in 0..5 {
        let candidates = ["xin chào", "xin cảm ơn", "xin lỗi", "xin mời", "xin phép"];
        let (mut session, host) = session(ai_settings());
        type_composition(&mut session, "xin", false);
        host.show(&candidates);
        assert_eq!(press(&mut session, 0x31 + index as u16, 0), KeyAction::Commit { text: format!("{} ", candidates[index]) });
    }
}

#[test]
fn punctuation_immediately_after_ai_selection_replaces_auto_space() {
    for (vk, punctuation) in [(0xBE, "."), (0xBC, ",")] {
        let (mut session, host) = session(ai_settings());
        type_composition(&mut session, "xin", false);
        host.show(&["xin chào"]);
        assert_eq!(press(&mut session, 0x31, 0), KeyAction::Commit { text: "xin chào ".into() });
        assert_eq!(press(&mut session, vk, 0), KeyAction::ReplaceAndCommit { delete_before_comp_utf16: 1, text: punctuation.into() });
        assert!(!session.is_composing());
    }
}

#[test]
fn vni_ai_reserves_digits_for_tones_and_function_keys_for_candidates() {
    for underline in [false, true] {
        for index in 0..5 {
            let mut config = Settings { ime_underline: underline, ..settings() };
            config.set_typing(Typing::VniAi);
            let (mut session, host) = session(config);
            type_composition(&mut session, "tie6ng", underline);
            host.show(&["tiếng Việt", "tiếng nói", "tiếng Anh", "tiếng vang", "tiếng cười"]);
            assert_eq!(press(&mut session, 0x31, 0), KeyAction::UpdateComposition {
                text: "tiếng".into(), cursor_utf16: 5, underline,
            });
            assert_eq!(session.composition_text(), "tiếng");
            assert!(host.0.lock().unwrap().selected.is_empty(), "tone digits must not select candidates");
            let candidates = ["tiếng Việt", "tiếng nói", "tiếng Anh", "tiếng vang", "tiếng cười"];
            host.show(&candidates);
            let vk = 0x70 + index as u16;
            assert_eq!(test_key(&mut session, vk, 0, false, true, false), TestAction::Eat,
                "VNI+AI must reserve F{} for candidate selection (underline={underline})", index + 1);
            assert_eq!(key_down(&mut session, vk, 0, false, true, false), KeyAction::Commit { text: format!("{} ", candidates[index]) });
        }
    }
}

#[test]
fn escape_dismisses_vni_ai_popup_without_destroying_preedit() {
    for underline in [false, true] {
        let mut config = Settings { ime_underline: underline, ..settings() };
        config.set_typing(Typing::VniAi);
        let (mut session, host) = session(config);
        type_composition(&mut session, "tie6ng1", underline);
        host.show(&["tiếng Việt"]);
        assert_eq!(press(&mut session, 0x1B, 0), KeyAction::Swallow);
        assert_eq!(session.composition_text(), "tiếng");
        assert!(session.is_composing());
        assert!(!host.is_visible());
    }
}

#[test]
fn suggestion_chunk_keeps_internal_punctuation_and_commits_atomically() {
    let (mut session, host) = session(ai_settings());
    type_composition(&mut session, "xinchao,toilaGia", false);
    assert!(host.0.lock().unwrap().changes > 0);
    assert_eq!(session.composition_text(), "xinchao,toilaGia");
    host.show(&["xin chào, tôi là Gia"]);
    assert_eq!(press(&mut session, 0x31, 0), KeyAction::Commit { text: "xin chào, tôi là Gia ".into() });
    assert!(!session.is_composing());
}

#[test]
fn game_held_movement_keys_pass_or_commit_existing_preedit() {
    for known in [false, true] {
        let mut settings = settings();
        let exe = if known { "cs2.exe" } else { "contract-game.exe" };
        settings.known_games = known;
        if !known { settings.game_apps = vec![exe.into()]; }
        for vk in [0x57, 0x41, 0x53, 0x44] {
            let host = MockSuggestHost::default();
            let mut session = ImeSession::with_host(settings.clone(), exe.into(), host);
            assert_eq!(test_key(&mut session, vk, 0, true, true, false), TestAction::Pass);
            type_composition(&mut session, "as", true);
            assert_eq!(test_key(&mut session, vk, 0, true, true, false), TestAction::CommitAndPass { text: "á".into() });
            assert!(!session.is_composing());
        }
    }
}

#[test]
fn ime_settings_defaults_keep_tsf_opt_in() {
    let settings = Settings::default();
    assert!(!settings.ime_enabled);
    assert!(settings.ime_underline);
    assert!(settings.ime_fallback_hook);
}

#[test]
fn legacy_settings_without_ime_fields_get_defaults() {
    let settings: Settings = serde_json::from_str(r#"{"vietnamese":false,"macros":[["btw","by the way"]]}"#).unwrap();
    assert!(!settings.vietnamese);
    assert_eq!(settings.macros, vec![("btw".into(), "by the way".into())]);
    assert!(!settings.ime_enabled);
    assert!(settings.ime_underline);
    assert!(settings.ime_fallback_hook);
}

#[test]
fn modified_ime_settings_survive_json_round_trip() {
    for enabled in [false, true] {
        for underline in [false, true] {
            for fallback in [false, true] {
                let original = Settings { ime_enabled: enabled, ime_underline: underline, ime_fallback_hook: fallback, ..Settings::default() };
                let restored: Settings = serde_json::from_str(&serde_json::to_string(&original).unwrap()).unwrap();
                assert_eq!(restored, original);
            }
        }
    }
}

#[test]
fn sync_settings_mid_word_preserves_prefix_on_toggle_and_double_toggle() {
    let base = settings();
    let (mut s, _) = session(base.clone());
    type_composition(&mut s, "vie", true);

    // Switching to English commits preserved pre-edit on next key instead of overwriting it.
    s.sync_settings(Settings { vietnamese: false, ..base.clone() });
    assert_eq!(test_key(&mut s, 0x20, 0, false, true, false), TestAction::CommitAndPass { text: "vie".into() });

    // Toggling off and back on without intervening keys keeps the open DLL composition intact.
    let (mut s2, _) = session(base.clone());
    type_composition(&mut s2, "vie", true);
    s2.sync_settings(Settings { vietnamese: false, ..base.clone() });
    s2.sync_settings(base);
    assert_eq!(
        press(&mut s2, 0x54, 0),
        KeyAction::UpdateComposition {
            text: "viet".into(),
            cursor_utf16: 4,
            underline: true,
        }
    );
    assert_eq!(press(&mut s2, 0x20, 0), KeyAction::Commit { text: "viet ".into() });
}

#[test]
fn idle_space_passes_and_ai_auto_space_punctuation_emits_replace_and_commit() {
    let (mut s, host) = session(ai_settings());
    assert_eq!(test_key(&mut s, 0x20, 0, false, true, false), TestAction::Pass);

    type_composition(&mut s, "toi", false);
    host.show(&["tối"]);
    assert_eq!(press(&mut s, 0x31, 0), KeyAction::Commit { text: "tối ".into() });
    assert_eq!(
        press(&mut s, 0xBE, 0),
        KeyAction::ReplaceAndCommit {
            delete_before_comp_utf16: 1,
            text: ".".into(),
        }
    );
}

// ---------------------------------------------------------------------------
// Independent contracts: multi-page candidate paging, rejection feedback on choice,
// and implicit commit learning (never for passwords or pure ASCII clauses).
// ---------------------------------------------------------------------------

const PAGE_SIZE: usize = 5;

#[derive(Default)]
struct PagingState {
    visible: bool,
    all: Vec<String>,
    page: usize,
    choices: Vec<(String, Option<String>)>,
    committed: Vec<(String, bool)>,
}

/// A popup host that models `SHOWN = 5` pages the same way the live popup does.
#[derive(Clone, Default)]
struct PagingHost(Arc<Mutex<PagingState>>);

impl PagingHost {
    fn show(&self, candidates: &[&str]) {
        let mut state = self.0.lock().unwrap();
        state.all = candidates.iter().map(|s| (*s).into()).collect();
        state.page = 0;
        state.visible = true;
    }

    fn page(&self) -> usize {
        self.0.lock().unwrap().page
    }

    fn choices(&self) -> Vec<(String, Option<String>)> {
        self.0.lock().unwrap().choices.clone()
    }

    fn committed(&self) -> Vec<(String, bool)> {
        self.0.lock().unwrap().committed.clone()
    }
}

impl SuggestHost for PagingHost {
    fn is_visible(&self) -> bool {
        self.0.lock().unwrap().visible
    }

    fn shown_for(&self, _run: &SuggestRun) -> Vec<String> {
        let state = self.0.lock().unwrap();
        if !state.visible {
            return Vec::new();
        }
        state.all.iter().skip(state.page * PAGE_SIZE).take(PAGE_SIZE).cloned().collect()
    }

    fn top_for(&self, _run: &SuggestRun) -> Option<String> {
        let state = self.0.lock().unwrap();
        if state.visible { state.all.first().cloned() } else { None }
    }

    fn has_pages(&self, _run: &SuggestRun) -> bool {
        let state = self.0.lock().unwrap();
        state.visible && state.all.len() > PAGE_SIZE
    }

    fn turn_page(&self, _run: &SuggestRun, forward: bool) -> bool {
        let mut state = self.0.lock().unwrap();
        if !state.visible || state.all.len() <= PAGE_SIZE {
            return false;
        }
        let total = state.all.len().div_ceil(PAGE_SIZE);
        state.page = if forward { (state.page + 1) % total } else { (state.page + total - 1) % total };
        true
    }

    fn selected(&self, _run: &SuggestRun, candidate: &str) {
        self.0.lock().unwrap().choices.push((candidate.into(), None));
    }

    fn selected_choice(&self, _run: &SuggestRun, candidate: &str, rejected: Option<String>) {
        self.0.lock().unwrap().choices.push((candidate.into(), rejected));
    }

    fn committed(&self, text: &str, game: bool) {
        self.0.lock().unwrap().committed.push((text.into(), game));
    }

    fn changed(&self, _run: &SuggestRun, _game: bool, _caret: Option<RECT>) {}

    fn hide(&self) {
        self.0.lock().unwrap().visible = false;
    }
}

const PAGE_CANDIDATES: [&str; 12] = [
    "xin chào", "xin lỗi", "xin mời", "xin phép", "xin cảm ơn", "xin hỏi",
    "xin vâng", "xin thưa", "xin nghỉ", "xin số", "xin tiền", "xin việc",
];

fn paging_session(settings: Settings) -> (ImeSession<PagingHost>, PagingHost) {
    let host = PagingHost::default();
    (ImeSession::with_host(settings, "paging-editor.exe".into(), host.clone()), host)
}

fn paging_type(session: &mut ImeSession<PagingHost>, text: &str, password: bool) {
    for c in text.chars() {
        let (vk, flags) = physical_key(c);
        if session.test_key(1, vk, flags, false, true, password, None) == TestAction::Eat {
            let _ = session.key_down(1, vk, flags, false, true, password, None);
        }
    }
}

fn paging_test(session: &mut ImeSession<PagingHost>, vk: u16, flags: u8) -> TestAction {
    session.test_key(1, vk, flags, false, true, false, None)
}

fn paging_down(session: &mut ImeSession<PagingHost>, vk: u16, flags: u8) -> KeyAction {
    session.key_down(1, vk, flags, false, true, false, None)
}

fn telex_ai_settings() -> Settings {
    let mut settings = settings();
    settings.set_typing(Typing::TelexAi);
    settings
}

#[test]
fn page_down_and_page_up_turn_pages_and_swallow_with_multiple_pages() {
    let (mut session, host) = paging_session(ai_settings());
    paging_type(&mut session, "xin", false);
    host.show(&PAGE_CANDIDATES);

    assert_eq!(paging_test(&mut session, 0x22, 0), TestAction::Eat);
    assert_eq!(paging_down(&mut session, 0x22, 0), KeyAction::Swallow);
    assert_eq!(host.page(), 1);
    assert_eq!(session.composition_text(), "xin", "paging must keep the preedit");

    assert_eq!(paging_test(&mut session, 0x22, 0), TestAction::Eat);
    assert_eq!(paging_down(&mut session, 0x22, 0), KeyAction::Swallow);
    assert_eq!(host.page(), 2);

    assert_eq!(paging_test(&mut session, 0x22, 0), TestAction::Eat);
    assert_eq!(paging_down(&mut session, 0x22, 0), KeyAction::Swallow);
    assert_eq!(host.page(), 0, "PageDown on the last page wraps");

    assert_eq!(paging_test(&mut session, 0x21, 0), TestAction::Eat);
    assert_eq!(paging_down(&mut session, 0x21, 0), KeyAction::Swallow);
    assert_eq!(host.page(), 2, "PageUp on the first page wraps");

    assert_eq!(paging_test(&mut session, 0x21, 0), TestAction::Eat);
    assert_eq!(paging_down(&mut session, 0x21, 0), KeyAction::Swallow);
    assert_eq!(host.page(), 1);
    assert!(session.is_composing());
    assert!(host.choices().is_empty(), "paging must not select a candidate");
}

#[test]
fn page_keys_pass_through_with_a_single_page() {
    for n in [1usize, 5] {
        for vk in [0x21u16, 0x22] {
            let (mut session, host) = paging_session(ai_settings());
            paging_type(&mut session, "xin", false);
            host.show(&PAGE_CANDIDATES[..n]);
            assert_ne!(paging_test(&mut session, vk, 0), TestAction::Eat, "{n} candidates, vk {vk:#x}");
            assert_ne!(paging_down(&mut session, vk, 0), KeyAction::Swallow, "{n} candidates, vk {vk:#x}");
            assert_eq!(host.page(), 0);
            assert!(host.choices().is_empty());
        }
    }
}

#[test]
fn shifted_or_hidden_page_keys_do_not_page() {
    for vk in [0x21u16, 0x22] {
        let (mut session, host) = paging_session(ai_settings());
        paging_type(&mut session, "xin", false);
        host.show(&PAGE_CANDIDATES);
        assert_ne!(paging_test(&mut session, vk, FLAG_SHIFT), TestAction::Eat);
        assert_eq!(host.page(), 0);

        let (mut session, host) = paging_session(ai_settings());
        paging_type(&mut session, "xin", false);
        host.show(&PAGE_CANDIDATES);
        host.hide();
        assert_ne!(paging_test(&mut session, vk, 0), TestAction::Eat);
        assert_eq!(host.page(), 0);
    }
}

#[test]
fn choosing_on_a_later_page_reports_overall_top_as_rejected() {
    for index in 0..5u16 {
        let (mut session, host) = paging_session(ai_settings());
        paging_type(&mut session, "xin", false);
        host.show(&PAGE_CANDIDATES);
        assert_eq!(paging_test(&mut session, 0x22, 0), TestAction::Eat);
        assert_eq!(paging_down(&mut session, 0x22, 0), KeyAction::Swallow);

        let expected = PAGE_CANDIDATES[5 + index as usize];
        assert_eq!(paging_test(&mut session, 0x31 + index, 0), TestAction::Eat);
        assert_eq!(paging_down(&mut session, 0x31 + index, 0), KeyAction::Commit { text: format!("{expected} ") });
        assert_eq!(host.choices(), vec![(expected.to_string(), Some(PAGE_CANDIDATES[0].to_string()))]);
    }
}

#[test]
fn choosing_on_the_first_page_reports_top_for() {
    for index in 0..5u16 {
        let (mut session, host) = paging_session(ai_settings());
        paging_type(&mut session, "xin", false);
        host.show(&PAGE_CANDIDATES);
        let expected = PAGE_CANDIDATES[index as usize];
        assert_eq!(paging_test(&mut session, 0x31 + index, 0), TestAction::Eat);
        assert_eq!(paging_down(&mut session, 0x31 + index, 0), KeyAction::Commit { text: format!("{expected} ") });
        assert_eq!(host.choices(), vec![(expected.to_string(), Some(PAGE_CANDIDATES[0].to_string()))]);
    }
}

#[test]
fn enter_on_an_accented_clause_reports_the_commit() {
    let (mut session, host) = paging_session(telex_ai_settings());
    paging_type(&mut session, "vieetj", false);
    assert_eq!(session.composition_text(), "việt");
    assert!(host.committed().is_empty(), "typing alone must not report a commit");
    assert!(matches!(paging_test(&mut session, 0x0D, 0), TestAction::CommitAndPass { .. }));
    assert_eq!(host.committed(), vec![("việt".to_string(), false)]);
}

#[test]
fn break_on_an_accented_clause_reports_the_commit() {
    let (mut session, host) = paging_session(telex_ai_settings());
    paging_type(&mut session, "tooi ddi hocj", false);
    let _ = paging_test(&mut session, 0x25, 0); // Left arrow is a break key.
    let committed = host.committed();
    assert_eq!(committed.len(), 1, "{committed:?}");
    assert!(!committed[0].0.is_ascii());
    assert!(committed[0].0.contains("học"), "{committed:?}");
    assert!(!committed[0].1);
}

#[test]
fn password_fields_never_report_commits() {
    for vk in [0x0Du16, 0x25] {
        let (mut session, host) = paging_session(telex_ai_settings());
        paging_type(&mut session, "vieetj", true);
        let _ = session.test_key(1, vk, 0, false, true, true, None);
        let _ = session.key_down(1, vk, 0, false, true, true, None);
        assert!(host.committed().is_empty(), "vk {vk:#x}: password text must never be learned");
    }
}

#[test]
fn ascii_clauses_never_report_commits() {
    for vk in [0x0Du16, 0x25] {
        let (mut session, host) = paging_session(telex_ai_settings());
        paging_type(&mut session, "xin chao", false);
        let _ = paging_test(&mut session, vk, 0);
        assert!(host.committed().is_empty(), "vk {vk:#x}: {:?}", host.committed());
    }
}
