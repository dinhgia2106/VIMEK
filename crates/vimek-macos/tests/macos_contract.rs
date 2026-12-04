//! Behavioral tests at the macOS platform boundary, without an event tap or GUI.

use std::collections::HashSet;
use vimek_core::{shortcut, suggest::SuggestRun, InputMethod};
use vimek_desktop::settings::{Hotkey, Settings};
use vimek_macos::{
    browser::AddressBarState,
    hook::{HookHost, HookProcessor, EVENT_FLAGS_CHANGED, EVENT_KEY_DOWN, EVENT_KEY_UP, NEUTRAL_APPS},
    keymap::{self, kvk, CG_FLAG_ALTERNATE, CG_FLAG_COMMAND, CG_FLAG_CONTROL, CG_FLAG_SHIFT},
    state::ActiveApp,
    system::InjectStep,
};

#[path = "support/utilities.rs"]
mod utilities;
#[path = "support/session.rs"]
mod session;

/// A tiny document model. Expectations below are literal text, never engine output.
struct Host {
    settings: Settings,
    version: u64,
    app: ActiveApp,
    english_layout: bool,
    imk: bool,
    claimed: bool,
    secure: bool,
    down: HashSet<u16>,
    address: AddressBarState,
    screen: String,
    steps: Vec<InjectStep>,
    notifications: usize,
    converts: usize,
    visible: bool,
    candidates: Vec<String>,
    pages: Vec<bool>,
    selected: Vec<String>,
    changed: Vec<(String, bool)>,
    committed: Vec<String>,
    insights: usize,
}

fn app(id: &str, name: &str) -> ActiveApp {
    ActiveApp { pid: 123, bundle_id: id.into(), name: name.into() }
}

fn settings() -> Settings {
    Settings {
        vietnamese: true,
        method: InputMethod::Telex,
        ai_suggest: false,
        ai_only: false,
        auto_capitalize: false,
        per_app: false,
        known_games: false,
        only_english_layout: false,
        ..Settings::default()
    }
}

impl Host {
    fn new(settings: Settings) -> Self {
        Self {
            settings, version: 1, app: app("org.example.editor", "Editor"),
            english_layout: true, imk: false, claimed: false, secure: false,
            down: HashSet::new(), address: AddressBarState::NotAddressBar,
            screen: String::new(), steps: Vec::new(), notifications: 0, converts: 0,
            visible: false, candidates: Vec::new(), pages: Vec::new(),
            selected: Vec::new(), changed: Vec::new(), committed: Vec::new(), insights: 0,
        }
    }

    fn native_key(&mut self, key: u16, flags: u64) {
        if flags & (CG_FLAG_COMMAND | CG_FLAG_CONTROL | CG_FLAG_ALTERNATE) != 0 { return; }
        if key == kvk::DELETE { self.screen.pop(); }
        else if key == kvk::RETURN { self.screen.push('\n'); }
        else if key == kvk::TAB { self.screen.push('\t'); }
        else if let Some(c) = physical_character(key, flags & CG_FLAG_SHIFT != 0) {
            self.screen.push(c);
        }
    }
}

impl HookHost for Host {
    fn settings_version(&self) -> u64 { self.version }
    fn snapshot_settings(&self) -> (Settings, u64) { (self.settings.clone(), self.version) }
    fn update_vietnamese(&mut self, on: bool, per_app_key: Option<String>) {
        self.settings.vietnamese = on;
        if let Some(key) = per_app_key { self.settings.app_modes.insert(key, on); }
        self.version += 1;
    }
    fn notify_language_changed(&mut self, _: bool) { self.notifications += 1; }
    fn trigger_convert_clipboard(&mut self) { self.converts += 1; }
    fn active_app(&self) -> ActiveApp { self.app.clone() }
    fn is_english_layout(&self) -> bool { self.english_layout }
    fn is_vimek_imk_active(&self) -> bool { self.imk }
    fn is_foreground_claimed_by_ime(&self, _: u32) -> bool { self.claimed }
    fn is_secure_input(&self) -> bool { self.secure }
    fn key_is_down(&self, key: u16) -> bool { self.down.contains(&key) }
    fn browser_state(&self) -> AddressBarState { self.address }
    fn browser_set_foreground(&mut self, _: bool) {}
    fn browser_assume_at_end(&mut self) { self.address = AddressBarState::AddressBarAtEnd; }
    fn browser_mark_at_end(&mut self) {
        if self.address != AddressBarState::NotAddressBar {
            self.address = AddressBarState::AddressBarAtEnd;
        }
    }
    fn browser_mark_mid_text(&mut self) {
        if self.address != AddressBarState::NotAddressBar {
            self.address = AddressBarState::AddressBarMidText;
        }
    }
    fn browser_schedule_probe(&mut self, _: u64) {}
    fn suggest_visible(&self) -> bool { self.visible }
    fn suggest_shown_for(&self, _: &SuggestRun) -> Vec<String> {
        if self.visible { self.candidates.clone() } else { Vec::new() }
    }
    fn suggest_top_for(&self, run: &SuggestRun) -> Option<String> {
        self.suggest_shown_for(run).into_iter().next()
    }
    fn suggest_turn_page(&mut self, _: &SuggestRun, forward: bool) -> bool {
        self.pages.push(forward); self.visible
    }
    fn suggest_selected_choice(&mut self, _: &SuggestRun, choice: &str, _: Option<String>) {
        self.selected.push(choice.into());
    }
    fn suggest_changed(&mut self, run: &SuggestRun, game: bool) {
        self.changed.push((run.screen(), game));
        self.visible = !self.candidates.is_empty() && run.ends_in_word();
    }
    fn suggest_committed(&mut self, text: &str, _: bool) { self.committed.push(text.into()); }
    fn suggest_hide(&mut self) { self.visible = false; }
    fn emit_steps(&mut self, steps: &[InjectStep]) {
        self.steps.extend_from_slice(steps);
        for step in steps {
            match step {
                InjectStep::DeleteSelection => {},
                InjectStep::Backspaces(n) => { for _ in 0..*n { self.screen.pop(); } },
                InjectStep::Unicode(units) => self.screen.push_str(&String::from_utf16(units).expect("valid UTF-16")),
                InjectStep::Return => self.screen.push('\n'),
                InjectStep::Tab => self.screen.push('\t'),
                InjectStep::KeyDown { mac_keycode, flags } => self.native_key(*mac_keycode, *flags),
            }
        }
    }
    fn insights_active(&self) -> bool { true }
    fn insights_focus_safe(&self) -> bool { !self.secure }
    fn insights_discard(&mut self) {}
    fn insights_focus_moved(&mut self) {}
    fn insights_boundary(&mut self) {}
    fn insights_key(&mut self, _: vimek_insights::Category, _: vimek_insights::Input, _: usize, _: &str) {
        self.insights += 1;
    }
    fn insights_current_is(&self, _: &str) -> bool { false }
    fn insights_suggestion_accepted(&mut self, _: &str, _: u8) { self.insights += 1; }
    fn insights_suggestion_dismissed(&mut self) { self.insights += 1; }
}

// US physical keys, specified independently of VIMEK's key classification.
const LETTERS: [(char, u16); 26] = [
    ('a', kvk::ANSI_A), ('b', kvk::ANSI_B), ('c', kvk::ANSI_C), ('d', kvk::ANSI_D),
    ('e', kvk::ANSI_E), ('f', kvk::ANSI_F), ('g', kvk::ANSI_G), ('h', kvk::ANSI_H),
    ('i', kvk::ANSI_I), ('j', kvk::ANSI_J), ('k', kvk::ANSI_K), ('l', kvk::ANSI_L),
    ('m', kvk::ANSI_M), ('n', kvk::ANSI_N), ('o', kvk::ANSI_O), ('p', kvk::ANSI_P),
    ('q', kvk::ANSI_Q), ('r', kvk::ANSI_R), ('s', kvk::ANSI_S), ('t', kvk::ANSI_T),
    ('u', kvk::ANSI_U), ('v', kvk::ANSI_V), ('w', kvk::ANSI_W), ('x', kvk::ANSI_X),
    ('y', kvk::ANSI_Y), ('z', kvk::ANSI_Z),
];
const SYMBOLS: [(char, char, u16); 17] = [
    ('0', ')', kvk::ANSI_0), ('1', '!', kvk::ANSI_1), ('2', '@', kvk::ANSI_2),
    ('3', '#', kvk::ANSI_3), ('4', '$', kvk::ANSI_4), ('5', '%', kvk::ANSI_5),
    ('6', '^', kvk::ANSI_6), ('7', '&', kvk::ANSI_7), ('8', '*', kvk::ANSI_8),
    ('9', '(', kvk::ANSI_9), ('[', '{', kvk::ANSI_LEFT_BRACKET),
    (']', '}', kvk::ANSI_RIGHT_BRACKET), ('/', '?', kvk::ANSI_SLASH),
    (';', ':', kvk::ANSI_SEMICOLON), (',', '<', kvk::ANSI_COMMA),
    ('.', '>', kvk::ANSI_PERIOD), (' ', ' ', kvk::SPACE),
];
fn physical_character(key: u16, shift: bool) -> Option<char> {
    LETTERS.iter().find(|(_, kc)| *kc == key)
        .map(|(c, _)| if shift { c.to_ascii_uppercase() } else { *c })
        .or_else(|| SYMBOLS.iter().find(|(_, _, kc)| *kc == key)
            .map(|(low, high, _)| if shift { *high } else { *low }))
}
fn stroke(c: char) -> (u16, u64) {
    if let Some((_, kc)) = LETTERS.iter().find(|(l, _)| *l == c.to_ascii_lowercase()) {
        return (*kc, if c.is_ascii_uppercase() { CG_FLAG_SHIFT } else { 0 });
    }
    for &(low, high, key) in &SYMBOLS {
        if c == low { return (key, 0); }
        if c == high { return (key, CG_FLAG_SHIFT); }
    }
    panic!("unsupported test character {c}");
}
fn press(p: &mut HookProcessor<Host>, key: u16, flags: u64) -> bool {
    let eaten = p.on_key_event(EVENT_KEY_DOWN, key, flags, false);
    if !eaten { p.host_mut().native_key(key, flags); }
    p.on_key_event(EVENT_KEY_UP, key, flags, false);
    eaten
}
fn type_text(p: &mut HookProcessor<Host>, text: &str) {
    for c in text.chars() { let (key, flags) = stroke(c); press(p, key, flags); }
}
fn processor(s: Settings) -> HookProcessor<Host> { HookProcessor::new(Host::new(s)) }
fn modifier(p: &mut HookProcessor<Host>, key: u16, flags: u64) {
    p.on_key_event(EVENT_FLAGS_CHANGED, key, flags, false);
}
fn toggle(p: &mut HookProcessor<Host>, second: u16, flag: u64) {
    modifier(p, kvk::CONTROL, CG_FLAG_CONTROL);
    modifier(p, second, CG_FLAG_CONTROL | flag);
    modifier(p, second, CG_FLAG_CONTROL);
    modifier(p, kvk::CONTROL, 0);
}
fn switch_app(p: &mut HookProcessor<Host>, next: ActiveApp) {
    p.host_mut().app = next.clone(); p.active_app_changed(next);
}

#[test]
fn typing_methods_use_mac_physical_keys() {
    for (method, raw) in [
        (InputMethod::Telex, "tieengs Vieetj"),
        (InputMethod::SimpleTelex1, "tieengs Vieetj"),
        (InputMethod::SimpleTelex2, "tieengs Vieetj"),
        (InputMethod::Vni, "tie6ng1 Vie6t5"),
    ] {
        let mut s = settings(); s.method = method;
        let mut p = processor(s); type_text(&mut p, raw);
        assert_eq!(p.host().screen, "tiếng Việt", "{method:?}");
    }
}

#[test]
fn ai_only_preserves_literal_keystrokes() {
    let mut s = settings(); s.ai_only = true; s.ai_suggest = true;
    let mut p = processor(s); type_text(&mut p, "tieengs windows");
    assert_eq!(p.host().screen, "tieengs windows");
    assert!(!p.host().changed.is_empty());
}

#[test]
fn english_auto_restore_bracket_escape_and_escape_restore() {
    let mut s = settings(); s.restore_invalid = true; s.escape_restores = true;
    let mut p = processor(s); type_text(&mut p, "windows ");
    assert_eq!(p.host().screen, "windows ");
    type_text(&mut p, "[[ "); assert_eq!(p.host().screen, "windows [ ");
    type_text(&mut p, "tieengs"); assert!(p.host().screen.ends_with("tiếng"));
    assert!(press(&mut p, kvk::ESCAPE, 0));
    assert_eq!(p.host().screen, "windows [ tieengs");
}

#[test]
fn macros_support_symbol_prefix_and_case_adaptation() {
    for (raw, expected) in [("/wb ", "welcome back "), ("Wb ", "Welcome back "), ("WB ", "WELCOME BACK ")] {
        let mut s = settings(); s.macros_enabled = true; s.macro_auto_caps = true;
        s.macros = vec![("/wb".into(), "welcome back".into()), ("wb".into(), "welcome back".into())];
        let mut p = processor(s); type_text(&mut p, raw);
        assert_eq!(p.host().screen, expected, "{raw}");
    }
}

#[test]
fn control_option_and_control_shift_toggle_once_per_chord() {
    for (hotkey, key, flag) in [(Hotkey::CTRL_ALT, kvk::OPTION, CG_FLAG_ALTERNATE),
                                (Hotkey::CTRL_SHIFT, kvk::SHIFT, CG_FLAG_SHIFT)] {
        let mut s = settings(); s.switch_hotkey = hotkey;
        let mut p = processor(s);
        toggle(&mut p, key, flag);
        assert!(!p.host().settings.vietnamese);
        assert_eq!(p.host().notifications, 1);
        toggle(&mut p, key, flag);
        assert!(p.host().settings.vietnamese);
        assert_eq!(p.host().notifications, 2);
    }
}

#[test]
fn releasing_and_repressing_option_while_control_held_toggles_again() {
    let mut s = settings(); s.switch_hotkey = Hotkey::CTRL_ALT;
    let mut p = processor(s);
    modifier(&mut p, kvk::CONTROL, CG_FLAG_CONTROL);
    for expected in [false, true, false] {
        modifier(&mut p, kvk::OPTION, CG_FLAG_CONTROL | CG_FLAG_ALTERNATE);
        modifier(&mut p, kvk::OPTION, CG_FLAG_CONTROL);
        assert_eq!(p.host().settings.vietnamese, expected);
    }
    modifier(&mut p, kvk::CONTROL, 0);
    assert_eq!(p.host().notifications, 3);
}

#[test]
fn custom_command_shift_v_and_clipboard_convert_are_global() {
    let mut s = settings();
    s.switch_hotkey = Hotkey { modifiers: shortcut::WIN | shortcut::SHIFT, key: b'V' as u16 };
    s.convert.hotkey = Hotkey { modifiers: shortcut::CONTROL | shortcut::ALT, key: b'C' as u16 };
    let mut p = processor(s);
    assert!(press(&mut p, kvk::ANSI_V, CG_FLAG_COMMAND | CG_FLAG_SHIFT));
    assert!(!p.host().settings.vietnamese);
    assert!(press(&mut p, kvk::ANSI_C, CG_FLAG_CONTROL | CG_FLAG_ALTERNATE));
    assert_eq!(p.host().converts, 1);
    assert!(p.host().screen.is_empty());
}

#[test]
fn neutral_apps_do_not_create_language_memory_entries() {
    for neutral in NEUTRAL_APPS {
        let mut s = settings(); s.per_app = true; s.switch_hotkey = Hotkey::CTRL_ALT;
        let mut p = processor(s);
        switch_app(&mut p, app(neutral, neutral));
        toggle(&mut p, kvk::OPTION, CG_FLAG_ALTERNATE);
        assert!(!p.host().settings.app_modes.contains_key(*neutral), "{neutral}");
    }
}

#[test]
fn per_app_language_memory_survives_switching_foreground() {
    let mut s = settings(); s.per_app = true; s.switch_hotkey = Hotkey::CTRL_ALT;
    s.app_modes.insert("org.example.editor".into(), true);
    s.app_modes.insert("org.example.mail".into(), false);
    let mut p = processor(s);
    switch_app(&mut p, app("org.example.mail", "Mail"));
    type_text(&mut p, "as "); assert_eq!(p.host().screen, "as ");
    switch_app(&mut p, app("org.example.editor", "Editor"));
    type_text(&mut p, "as "); assert_eq!(p.host().screen, "as á ");
    toggle(&mut p, kvk::OPTION, CG_FLAG_ALTERNATE);
    switch_app(&mut p, app("org.example.mail", "Mail"));
    switch_app(&mut p, app("org.example.editor", "Editor"));
    type_text(&mut p, "as"); assert_eq!(p.host().screen, "as á as");
    assert_eq!(p.host().settings.app_modes.get("org.example.editor"), Some(&false));
}

#[test]
fn always_english_matches_bundle_id_or_app_name_case_insensitively() {
    for entry in ["ORG.EXAMPLE.EDITOR", "EDITOR.APP", "Editor"] {
        let mut s = settings(); s.english_apps = vec![entry.into()];
        let mut p = processor(s); type_text(&mut p, "tieengs");
        assert_eq!(p.host().screen, "tieengs", "{entry}");
        assert!(p.host().steps.is_empty(), "{entry}");
    }
}

#[test]
fn non_english_layout_passes_through_except_unclaimed_imk_fallback() {
    for (ime_enabled, imk, fallback, claimed, expected) in [
        (true, false, false, false, "as"),
        (true, false, true, false, "as"),
        (true, true, false, false, "as"),
        (true, true, true, true, "as"),
        (true, true, true, false, "á"),
        // When IMK is disabled in settings but still selected as input source, hook must keep working.
        (false, true, false, false, "á"),
    ] {
        let mut s = settings(); s.only_english_layout = true; s.ime_enabled = ime_enabled;
        s.ime_fallback_hook = fallback;
        let mut h = Host::new(s); h.english_layout = false; h.imk = imk; h.claimed = claimed;
        let mut p = HookProcessor::new(h); type_text(&mut p, "as");
        assert_eq!(p.host().screen, expected, "ime={ime_enabled} imk={imk} fallback={fallback} claimed={claimed}");
        if expected == "as" { assert!(p.host().steps.is_empty()); }
    }
}

#[test]
fn imk_claim_yields_typing_but_keeps_global_hotkeys() {
    let mut s = settings(); s.ime_enabled = true; s.ime_fallback_hook = true;
    s.switch_hotkey = Hotkey::CTRL_ALT;
    s.convert.hotkey = Hotkey { modifiers: shortcut::WIN | shortcut::SHIFT, key: b'C' as u16 };
    let mut h = Host::new(s); h.imk = true; h.claimed = true;
    let mut p = HookProcessor::new(h);
    type_text(&mut p, "as"); assert_eq!(p.host().screen, "as");
    assert!(p.host().steps.is_empty());
    toggle(&mut p, kvk::OPTION, CG_FLAG_ALTERNATE);
    assert!(!p.host().settings.vietnamese);
    assert!(press(&mut p, kvk::ANSI_C, CG_FLAG_COMMAND | CG_FLAG_SHIFT));
    assert_eq!(p.host().converts, 1);
}

#[test]
fn secure_input_suppresses_composition_suggestions_and_insights() {
    let mut s = settings(); s.ai_suggest = true;
    let mut h = Host::new(s); h.secure = true; h.candidates = vec!["secret".into()];
    let mut p = HookProcessor::new(h); type_text(&mut p, "as secret ");
    assert_eq!(p.host().screen, "as secret ");
    assert!(p.host().steps.is_empty()); assert!(p.host().changed.is_empty());
    assert_eq!(p.host().insights, 0);
}

fn browser_processor(state: AddressBarState, enabled: bool, bundle: &str) -> HookProcessor<Host> {
    let mut s = settings(); s.fix_browser = enabled;
    let mut h = Host::new(s); h.app = app(bundle, bundle); h.address = state;
    HookProcessor::new(h)
}

#[test]
fn autocomplete_selection_is_deleted_only_at_the_end_and_before_backspaces() {
    for bundle in ["com.apple.Safari", "com.google.Chrome", "com.apple.Spotlight", "com.raycast.macos"] {
        for state in [AddressBarState::NotAddressBar, AddressBarState::AddressBarMidText, AddressBarState::AddressBarAtEnd] {
            for enabled in [false, true] {
                let mut p = browser_processor(state, enabled, bundle); type_text(&mut p, "as");
                let selection = p.host().steps.iter().position(|s| matches!(s, InjectStep::DeleteSelection));
                assert_eq!(selection.is_some(), enabled && state == AddressBarState::AddressBarAtEnd,
                           "{bundle} {state:?} enabled={enabled}");
                if let Some(index) = selection {
                    let backspace = p.host().steps.iter().position(|s| matches!(s, InjectStep::Backspaces(_))).unwrap();
                    assert!(index < backspace);
                }
            }
        }
    }
}

#[test]
fn new_tab_and_f6_assume_address_bar_but_selection_shortcuts_do_not() {
    for (key, flags) in [(kvk::ANSI_T, CG_FLAG_COMMAND), (kvk::F6, 0)] {
        let mut p = browser_processor(AddressBarState::NotAddressBar, true, "com.google.Chrome");
        press(&mut p, key, flags); type_text(&mut p, "as");
        assert!(p.host().steps.iter().any(|s| matches!(s, InjectStep::DeleteSelection)), "key={key}");
    }
    for key in [kvk::ANSI_L, kvk::ANSI_K, kvk::ANSI_A] {
        let mut p = browser_processor(AddressBarState::NotAddressBar, true, "com.google.Chrome");
        press(&mut p, key, CG_FLAG_COMMAND); type_text(&mut p, "as");
        assert!(!p.host().steps.iter().any(|s| matches!(s, InjectStep::DeleteSelection)), "key={key}");
    }
}

#[test]
fn navigation_updates_known_address_bar_position() {
    for (key, flags, at_end) in [(kvk::LEFT_ARROW, CG_FLAG_COMMAND, false), (kvk::HOME, 0, false),
                                 (kvk::RIGHT_ARROW, CG_FLAG_COMMAND, true), (kvk::END, 0, true)] {
        let start = if at_end { AddressBarState::AddressBarMidText } else { AddressBarState::AddressBarAtEnd };
        let mut p = browser_processor(start, true, "com.apple.Safari");
        press(&mut p, key, flags); type_text(&mut p, "as");
        assert_eq!(p.host().steps.iter().any(|s| matches!(s, InjectStep::DeleteSelection)), at_end, "key={key}");
    }
}

fn game_processor(ai: bool) -> HookProcessor<Host> {
    let mut s = settings(); s.game_apps = vec!["org.example.editor".into()]; s.ai_suggest = ai;
    processor(s)
}

#[test]
fn game_edits_forward_physical_key_before_replacing_it() {
    let mut p = game_processor(false); type_text(&mut p, "a"); p.host_mut().steps.clear();
    press(&mut p, kvk::ANSI_S, 0);
    assert_eq!(p.host().screen, "á");
    assert!(matches!(p.host().steps.first(), Some(InjectStep::KeyDown { mac_keycode: kvk::ANSI_S, .. })));
    assert!(p.host().steps.iter().any(|s| matches!(s, InjectStep::Backspaces(2))));
}

#[test]
fn game_chat_enter_slash_and_mouse_buttons() {
    let mut p = game_processor(false); assert!(!p.game_chat());
    press(&mut p, kvk::RETURN, 0); assert!(p.game_chat());
    p.on_mouse_event(1, true); assert!(p.game_chat(), "right click retains chat");
    p.on_mouse_event(0, false); assert!(p.game_chat(), "mouse release retains chat");
    p.on_mouse_event(0, true); assert!(!p.game_chat(), "left click closes chat");
    press(&mut p, kvk::ANSI_SLASH, 0); assert!(p.game_chat());
    press(&mut p, kvk::RETURN, 0); assert!(!p.game_chat());
}

#[test]
fn game_held_key_repeat_passes_through_resets_word_and_closes_chat() {
    let mut p = game_processor(false); press(&mut p, kvk::RETURN, 0); type_text(&mut p, "a");
    p.host_mut().steps.clear();
    assert!(!p.on_key_event(EVENT_KEY_DOWN, kvk::ANSI_W, 0, true));
    assert!(p.host().steps.is_empty()); assert!(!p.game_chat());
    p.on_key_event(EVENT_KEY_UP, kvk::ANSI_W, 0, false);
    type_text(&mut p, "s"); assert!(p.host().screen.ends_with("as"), "repeat breaks the preceding word");
}

#[test]
fn game_backspace_repeat_keeps_chat_open() {
    let mut p = game_processor(false); press(&mut p, kvk::RETURN, 0); type_text(&mut p, "ab");
    p.on_key_event(EVENT_KEY_DOWN, kvk::DELETE, 0, true);
    assert!(p.game_chat());
}

#[test]
fn game_suggestions_are_requested_only_inside_chat() {
    let mut p = game_processor(true); type_text(&mut p, "abc");
    assert!(p.host().changed.is_empty());
    press(&mut p, kvk::RETURN, 0); type_text(&mut p, "xin");
    assert!(!p.host().changed.is_empty());
    assert!(p.host().changed.iter().all(|(_, game)| *game));
    p.on_mouse_event(0, true); let count = p.host().changed.len();
    type_text(&mut p, "abc"); assert_eq!(p.host().changed.len(), count);
}

fn suggestions(method: InputMethod, ai_only: bool) -> HookProcessor<Host> {
    let mut s = settings(); s.method = method; s.ai_suggest = true; s.ai_only = ai_only;
    let mut h = Host::new(s);
    h.candidates = ["xin chào", "cảm ơn", "tạm biệt", "việt nam", "hẹn gặp"].map(String::from).to_vec();
    HookProcessor::new(h)
}

#[test]
fn suggestion_selection_keys_accept_each_candidate_with_space_and_proper_case() {
    for (method, ai_only, keys) in [
        (InputMethod::Telex, false, [kvk::ANSI_1, kvk::ANSI_2, kvk::ANSI_3, kvk::ANSI_4, kvk::ANSI_5]),
        (InputMethod::Telex, true, [kvk::ANSI_1, kvk::ANSI_2, kvk::ANSI_3, kvk::ANSI_4, kvk::ANSI_5]),
        (InputMethod::Vni, false, [kvk::F1, kvk::F2, kvk::F3, kvk::F4, kvk::F5]),
    ] {
        for (index, expected) in ["xin chào ", "cảm ơn ", "tạm biệt ", "Việt Nam ", "hẹn gặp "].iter().enumerate() {
            let mut p = suggestions(method, ai_only); type_text(&mut p, "xin");
            assert!(press(&mut p, keys[index], 0));
            assert_eq!(&p.host().screen, expected, "{method:?} ai={ai_only} rank={index}");
            assert_eq!(p.host().selected.len(), 1);
        }
    }
}

#[test]
fn suggestion_auto_space_absorbs_space_and_is_replaced_by_punctuation() {
    for (suffix, expected) in [(" ", "xin chào "), (".", "xin chào."), (",", "xin chào,"),
                               (";", "xin chào;"), (":", "xin chào:"), ("!", "xin chào!"),
                               ("?", "xin chào?"), (")", "xin chào)")] {
        let mut p = suggestions(InputMethod::Telex, true); type_text(&mut p, "xin");
        press(&mut p, kvk::ANSI_1, 0); type_text(&mut p, suffix);
        assert_eq!(p.host().screen, expected, "suffix={suffix:?}");
    }
}

#[test]
fn suggestion_pagination_and_escape_dismissal_lock_the_run() {
    let mut p = suggestions(InputMethod::Telex, true); type_text(&mut p, "xin");
    assert!(press(&mut p, kvk::PAGE_DOWN, 0)); assert!(press(&mut p, kvk::PAGE_UP, 0));
    assert_eq!(p.host().pages, [true, false]);
    press(&mut p, kvk::ESCAPE, 0); assert!(!p.host().visible);
    assert!(!p.pick_suggestion(0), "dismissed candidate cannot be accepted by click");
    type_text(&mut p, "1"); assert_eq!(p.host().screen, "xin1");
}

#[test]
fn popup_selection_matches_keyboard_selection() {
    for index in 0..5 {
        let mut keyboard = suggestions(InputMethod::Telex, true);
        let mut popup = suggestions(InputMethod::Telex, true);
        type_text(&mut keyboard, "xin"); type_text(&mut popup, "xin");
        press(&mut keyboard, [kvk::ANSI_1, kvk::ANSI_2, kvk::ANSI_3, kvk::ANSI_4, kvk::ANSI_5][index], 0);
        assert!(popup.pick_suggestion(index));
        assert_eq!(popup.host().screen, keyboard.host().screen);
        assert_eq!(popup.host().selected, keyboard.host().selected);
    }
    let mut p = suggestions(InputMethod::Telex, true); type_text(&mut p, "xin");
    assert!(!p.pick_suggestion(5)); assert_eq!(p.host().screen, "xin");
}

#[test]
fn mac_key_translation_and_modifier_sides_obey_public_contract() {
    use keymap::*;
    for (c, key) in LETTERS {
        let vk = c.to_ascii_uppercase() as u16;
        assert_eq!(mac_keycode_to_canonical_vk(key), vk);
        assert_eq!(canonical_vk_to_mac_keycode(vk), Some(key));
        assert!(matches!(classify_mac(key, false, false), KeyKind::Char(actual) if actual == c));
        assert!(matches!(classify_mac(key, true, false), KeyKind::Char(actual) if actual == c.to_ascii_uppercase()));
        assert!(matches!(classify_canonical(vk, false, true), KeyKind::Char(actual) if actual == c.to_ascii_uppercase()));
        assert!(matches!(classify_canonical(vk, true, true), KeyKind::Char(actual) if actual == c));
    }
    for (aggregate, left, right, bit) in [
        (CG_FLAG_CONTROL, NX_DEVICE_LCTL, NX_DEVICE_RCTL, shortcut::CONTROL),
        (CG_FLAG_ALTERNATE, NX_DEVICE_LALT, NX_DEVICE_RALT, shortcut::ALT),
        (CG_FLAG_COMMAND, NX_DEVICE_LCMD, NX_DEVICE_RCMD, shortcut::WIN),
        (CG_FLAG_SHIFT, NX_DEVICE_LSHIFT, NX_DEVICE_RSHIFT, shortcut::SHIFT),
    ] {
        assert_eq!(decode_cg_modifiers(aggregate | left).0, [bit, 0]);
        assert_eq!(decode_cg_modifiers(aggregate | right).0, [0, bit]);
        assert_eq!(decode_cg_modifiers(aggregate | left | right).0, [bit, bit]);
        let (held, _) = decode_cg_modifiers(aggregate);
        assert_eq!(held[0] | held[1], bit, "aggregate modifiers remain usable without device bits");
    }
    assert!(decode_cg_modifiers(CG_FLAG_CAPS_LOCK).1);
    assert!(!decode_cg_modifiers(0).1);
    assert!(matches!(classify_mac(kvk::DELETE, false, false), KeyKind::Backspace));
    assert!(matches!(classify_mac(kvk::ESCAPE, false, false), KeyKind::Escape));
    assert!(matches!(classify_mac(kvk::LEFT_ARROW, false, false), KeyKind::Break));
    assert!(matches!(classify_mac(kvk::SHIFT, false, false), KeyKind::Ignore));
}
