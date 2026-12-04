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
        '.' => (0xBE, 0),
        ',' => (0xBC, 0),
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
