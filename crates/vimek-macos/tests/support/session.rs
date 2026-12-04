use std::sync::{Arc, Mutex};
use vimek_core::suggest::SuggestRun;
use vimek_core::InputMethod;
use vimek_desktop::settings::Settings;
use vimek_ime_proto::{ImeRequest, ImeResponse, KeyAction, ScreenRect, TestAction};
use vimek_macos::ime::session::{ImeSession, SuggestHost};

const BACKSPACE: u16 = 0x08;
const ENTER: u16 = 0x0d;
const SPACE: u16 = 0x20;
const PAGE_UP: u16 = 0x21;
const PAGE_DOWN: u16 = 0x22;

#[derive(Default)]
struct HostState {
    visible: bool,
    pages: Vec<Vec<String>>,
    page: usize,
    selected: Vec<String>,
    changes: Vec<(String, bool, Option<ScreenRect>)>,
    committed: Vec<(String, bool)>,
    hidden: usize,
}

#[derive(Clone, Default)]
struct Host(Arc<Mutex<HostState>>);

impl Host {
    fn candidates() -> Self {
        Self(Arc::new(Mutex::new(HostState {
            pages: vec![
                ["một", "hai", "ba", "bốn", "năm"].map(str::to_owned).to_vec(),
                ["sáu", "bảy", "tám", "chín", "mười"].map(str::to_owned).to_vec(),
            ],
            ..HostState::default()
        })))
    }
}

impl SuggestHost for Host {
    fn is_visible(&self) -> bool {
        self.0.lock().unwrap().visible
    }

    fn shown_for(&self, _run: &SuggestRun) -> Vec<String> {
        let state = self.0.lock().unwrap();
        if state.visible {
            state.pages.get(state.page).cloned().unwrap_or_default()
        } else {
            Vec::new()
        }
    }

    fn has_pages(&self, _run: &SuggestRun) -> bool {
        self.0.lock().unwrap().pages.len() > 1
    }

    fn turn_page(&self, _run: &SuggestRun, forward: bool) -> bool {
        let mut state = self.0.lock().unwrap();
        if !state.visible || state.pages.len() < 2 {
            return false;
        }
        let count = state.pages.len();
        state.page = (state.page + if forward { 1 } else { count - 1 }) % count;
        true
    }

    fn selected_choice(&self, _run: &SuggestRun, candidate: &str, _rejected: Option<String>) {
        self.0.lock().unwrap().selected.push(candidate.to_owned());
    }

    fn committed(&self, text: &str, game: bool) {
        self.0.lock().unwrap().committed.push((text.to_owned(), game));
    }

    fn changed(&self, run: &SuggestRun, game: bool, caret: Option<ScreenRect>) {
        let mut state = self.0.lock().unwrap();
        state.changes.push((run.screen(), game, caret));
        state.visible = !state.pages.is_empty() && !run.is_empty();
    }

    fn hide(&self) {
        let mut state = self.0.lock().unwrap();
        state.visible = false;
        state.hidden += 1;
    }
}

fn settings() -> Settings {
    Settings {
        vietnamese: true,
        ime_enabled: true,
        method: InputMethod::Telex,
        ai_suggest: false,
        ai_only: false,
        spell_check: false,
        restore_invalid: false,
        auto_capitalize: false,
        macros_enabled: false,
        per_app: false,
        known_games: false,
        english_apps: Vec::new(),
        game_apps: Vec::new(),
        ..Settings::default()
    }
}

fn session(settings: Settings, host: Host) -> ImeSession<Host> {
    ImeSession::with_host(settings, "contract.text.editor".to_owned(), host)
}

fn down(session: &mut ImeSession<Host>, vk: u16) -> KeyAction {
    session.key_down(42, vk, 0, false, true, false, None)
}

fn probe(session: &mut ImeSession<Host>, vk: u16) -> TestAction {
    session.test_key(42, vk, 0, false, true, false, None)
}

fn assert_composition(action: KeyAction, expected: &str, underline: bool) {
    assert_eq!(
        action,
        KeyAction::UpdateComposition {
            text: expected.to_owned(),
            cursor_utf16: expected.encode_utf16().count() as u32,
            underline,
        }
    );
}

// Simulate only the documented client-facing actions, including native pass-through.
#[derive(Default)]
struct Client {
    committed: Vec<u16>,
    marked: String,
}

impl Client {
    fn apply(&mut self, action: KeyAction) {
        match action {
            KeyAction::Pass | KeyAction::Swallow => {}
            KeyAction::UpdateComposition { text, .. } => self.marked = text,
            KeyAction::Commit { text } => {
                self.marked.clear();
                self.committed.extend(text.encode_utf16());
            }
            KeyAction::ReplaceAndCommit { delete_before_comp_utf16, text } => {
                assert!(delete_before_comp_utf16 as usize <= self.committed.len());
                self.committed.truncate(self.committed.len() - delete_before_comp_utf16 as usize);
                self.marked.clear();
                self.committed.extend(text.encode_utf16());
            }
            KeyAction::CancelComposition => self.marked.clear(),
        }
    }

    fn native(&mut self, vk: u16) {
        match vk {
            BACKSPACE => {
                if let Some(unit) = self.committed.pop() {
                    if (0xdc00..=0xdfff).contains(&unit) {
                        self.committed.pop();
                    }
                }
            }
            SPACE => self.committed.push(b' ' as u16),
            0x41..=0x5a => self.committed.push(vk + 32),
            _ => {}
        }
    }

    fn key(&mut self, session: &mut ImeSession<Host>, vk: u16) {
        match probe(session, vk) {
            TestAction::Pass => self.native(vk),
            TestAction::Eat => {
                let action = down(session, vk);
                let pass = action == KeyAction::Pass;
                self.apply(action);
                if pass {
                    self.native(vk);
                }
            }
            TestAction::CommitAndPass { text } => {
                self.apply(KeyAction::Commit { text });
                self.native(vk);
            }
        }
    }

    fn text(&self) -> String {
        format!("{}{}", String::from_utf16(&self.committed).unwrap(), self.marked)
    }
}

#[test]
fn session_in_place_telex_composition_respects_both_underline_settings() {
    for underline in [false, true] {
        let mut config = settings();
        config.ime_underline = underline;
        let mut ime = session(config, Host::default());
        assert_eq!(probe(&mut ime, b'A' as u16), TestAction::Eat);
        assert_composition(down(&mut ime, b'A' as u16), "a", underline);
        assert_composition(down(&mut ime, b'S' as u16), "á", underline);
        assert!(ime.is_composing());
        assert_eq!(ime.composition_text(), "á");
    }
}

#[test]
fn session_space_enter_and_navigation_commit_preedit() {
    for boundary in [SPACE, ENTER, 0x25] {
        let mut ime = session(settings(), Host::default());
        let mut client = Client::default();
        client.key(&mut ime, b'A' as u16);
        client.key(&mut ime, b'S' as u16);
        client.key(&mut ime, boundary);
        assert_eq!(client.text(), if boundary == SPACE { "á " } else { "á" });
        assert!(!ime.is_composing(), "boundary {boundary:#x}");
    }
}

#[test]
fn session_backspace_to_empty_cancels_marked_text() {
    let mut ime = session(settings(), Host::default());
    down(&mut ime, b'A' as u16);
    assert_eq!(probe(&mut ime, BACKSPACE), TestAction::Eat);
    assert_eq!(down(&mut ime, BACKSPACE), KeyAction::CancelComposition);
    assert!(!ime.is_composing());
    assert_eq!(ime.composition_text(), "");
    assert_eq!(probe(&mut ime, BACKSPACE), TestAction::Pass);
}

#[test]
fn session_backspace_across_committed_word_preserves_client_text() {
    let mut ime = session(settings(), Host::default());
    let mut client = Client::default();
    for vk in [b'A' as u16, b'S' as u16, SPACE, b'B' as u16] {
        client.key(&mut ime, vk);
    }
    assert_eq!(client.text(), "á b");
    client.key(&mut ime, BACKSPACE);
    assert_eq!(client.text(), "á ");
    client.key(&mut ime, BACKSPACE);
    assert_eq!(client.text(), "á");
    client.key(&mut ime, BACKSPACE);
    assert_eq!(client.text(), "");
}

#[test]
fn session_macro_emoji_commits_and_backspace_uses_utf16_units() {
    let mut config = settings();
    config.macros_enabled = true;
    config.macros = vec![
        ("zz".to_owned(), "😀".to_owned()),
        ("/z".to_owned(), "😀".to_owned()),
    ];
    let mut ime = session(config.clone(), Host::default());
    let mut client = Client::default();
    for vk in [b'Z' as u16, b'Z' as u16, SPACE] {
        client.key(&mut ime, vk);
    }
    assert_eq!(client.text(), "😀 ");
    assert_eq!(probe(&mut ime, BACKSPACE), TestAction::Pass);
    client.native(BACKSPACE);
    assert_eq!(client.text(), "😀");
    assert_eq!(probe(&mut ime, BACKSPACE), TestAction::Pass);
    client.native(BACKSPACE);
    assert_eq!(client.text(), "");

    // Symbol-prefixed macro expanding to a supplementary-plane emoji emits ReplaceAndCommit.
    let mut ime = session(config.clone(), Host::default());
    let mut client = Client::default();
    for vk in [0xBF, b'Z' as u16] {
        client.key(&mut ime, vk);
    }
    assert_eq!(probe(&mut ime, SPACE), TestAction::Eat);
    assert_eq!(
        down(&mut ime, SPACE),
        KeyAction::ReplaceAndCommit { delete_before_comp_utf16: 1, text: "😀 ".to_owned() }
    );

    // Preedit containing a supplementary-plane emoji reports UTF-16 cursor units and backspaces cleanly.
    config.ai_suggest = true;
    let mut ime = session(config, Host::default());
    let _ = down(&mut ime, b'Z' as u16);
    let _ = down(&mut ime, b'Z' as u16);
    assert_composition(down(&mut ime, 0xBC), "😀,", true);
    assert_composition(down(&mut ime, BACKSPACE), "😀", true);
    assert_eq!(down(&mut ime, BACKSPACE), KeyAction::CancelComposition);
    assert!(!ime.is_composing());
}

#[test]
fn session_telex_numbers_and_vni_function_keys_select_five_candidates() {
    for (method, first_key) in [(InputMethod::Telex, 0x31), (InputMethod::Vni, 0x70)] {
        for index in 0..5 {
            let host = Host::candidates();
            let mut config = settings();
            config.method = method;
            config.ai_suggest = true;
            let mut ime = session(config, host.clone());
            let mut client = Client::default();
            client.key(&mut ime, b'A' as u16);
            let expected = host.shown_for(&SuggestRun::new())[index].clone();
            client.key(&mut ime, first_key + index as u16);
            assert_eq!(client.text(), format!("{expected} "), "method {method:?}, index {index}");
            assert_eq!(host.0.lock().unwrap().selected, [expected]);
        }
    }
}

#[test]
fn session_suggestion_pagination_changes_selection_and_preserves_preedit() {
    for method in [InputMethod::Telex, InputMethod::Vni] {
        let host = Host::candidates();
        let mut config = settings();
        config.method = method;
        config.ai_suggest = true;
        let mut ime = session(config, host.clone());
        let mut client = Client::default();
        client.key(&mut ime, b'A' as u16);
        client.key(&mut ime, PAGE_DOWN);
        assert_eq!(host.0.lock().unwrap().page, 1);
        assert_eq!(client.text(), "a");
        client.key(&mut ime, PAGE_UP);
        assert_eq!(host.0.lock().unwrap().page, 0);
        client.key(&mut ime, PAGE_DOWN);
        client.key(&mut ime, if method == InputMethod::Vni { 0x70 } else { 0x31 });
        assert_eq!(client.text(), "sáu ");
        assert_eq!(host.0.lock().unwrap().selected, ["sáu"]);
    }
}

#[test]
fn session_password_and_noneditable_keys_never_reach_suggestion_host() {
    for (editable, password) in [(false, false), (false, true)] {
        let host = Host::candidates();
        let mut config = settings();
        config.ai_suggest = true;
        let mut ime = session(config, host.clone());
        assert_eq!(ime.test_key(42, b'A' as u16, 0, false, editable, password, None), TestAction::Pass);
        assert_eq!(ime.key_down(42, b'A' as u16, 0, false, editable, password, None), KeyAction::Pass);
        assert!(!ime.is_composing());
        let state = host.0.lock().unwrap();
        assert!(state.changes.is_empty());
        assert!(state.selected.is_empty());
        assert!(state.committed.is_empty());
    }

    // Editable password fields may still accept keystrokes (matching Windows TSF),
    // but must never request suggestions, select candidates, or commit text for learning.
    let host = Host::candidates();
    let mut config = settings();
    config.ai_suggest = true;
    let mut ime = session(config, host.clone());
    for vk in [b'A' as u16, b'S' as u16, ENTER] {
        let _ = ime.test_key(42, vk, 0, false, true, true, None);
        let _ = ime.key_down(42, vk, 0, false, true, true, None);
    }
    let state = host.0.lock().unwrap();
    assert!(!state.visible);
    assert!(state.changes.is_empty());
    assert!(state.selected.is_empty());
    assert!(state.committed.is_empty());
}

#[test]
fn session_game_repeat_passes_native_movement_keys() {
    let host = Host::candidates();
    let mut config = settings();
    config.ai_suggest = true;
    config.game_apps = vec!["contract.text.editor".to_owned()];
    let mut ime = session(config, host.clone());
    for vk in [b'W', b'A', b'S', b'D'] {
        assert_eq!(ime.test_key(42, vk as u16, 0, true, true, false, None), TestAction::Pass);
        assert_eq!(ime.key_down(42, vk as u16, 0, true, true, false, None), KeyAction::Pass);
    }
    assert!(host.0.lock().unwrap().changes.is_empty());
}

#[test]
fn session_focus_reset_and_termination_clear_composition_and_caret() {
    let host = Host::default();
    let mut ime = session(settings(), host.clone());
    let caret = ScreenRect { left: 10, top: 20, right: 11, bottom: 40 };
    ime.focus_changed(42, true, Some(caret));
    assert_eq!(ime.caret_rect(), Some(caret));
    down(&mut ime, b'A' as u16);
    ime.composition_terminated();
    assert!(!ime.is_composing());
    assert_eq!(ime.composition_text(), "");
    down(&mut ime, b'A' as u16);
    ime.reset();
    assert!(!ime.is_composing());
    down(&mut ime, b'A' as u16);
    ime.focus_changed(42, false, None);
    assert!(!ime.is_composing());
    assert_eq!(ime.caret_rect(), None);
    assert!(host.0.lock().unwrap().hidden > 0);
}

// This is the only test in this module that touches the server registry. It never changes
// process settings or starts the socket server, popup, worker, or native event hook.
#[test]
fn session_server_dispatch_tracks_connection_caret_and_idempotent_cleanup() {
    use vimek_macos::ime::server::{cleanup_session, connected_count, dispatch_request, latest_caret};
    static LOCK: Mutex<()> = Mutex::new(());
    let _lock = LOCK.lock().unwrap();
    struct Cleanup(u64);
    impl Drop for Cleanup {
        fn drop(&mut self) { cleanup_session(self.0); }
    }
    let baseline = connected_count();
    let mut sid = 0;
    let mut ime = None;
    let response = dispatch_request(
        ImeRequest::Hello { pid: 0x7fff_ff01, tid: 1, exe_name: "contract.lifecycle".to_owned(), arch_bits: 64 },
        &mut sid,
        &mut ime,
    );
    let _cleanup = Cleanup(sid);
    assert!(matches!(response, ImeResponse::HelloAck { session_id, .. } if session_id == sid && sid != 0));
    assert!(ime.is_some());
    assert_eq!(connected_count(), baseline + 1);
    let caret = ScreenRect { left: 120, top: 80, right: 122, bottom: 102 };
    assert_eq!(dispatch_request(ImeRequest::Focus {
        session_id: sid, pid: 0x7fff_ff01, tid: 1, hwnd: 77,
        focused: true, editable: true, password: false, caret: Some(caret),
    }, &mut sid, &mut ime), ImeResponse::Ack);
    assert_eq!(latest_caret(), Some(caret));
    let moved = ScreenRect { left: 140, right: 142, ..caret };
    assert_eq!(dispatch_request(ImeRequest::Caret {
        session_id: sid, pid: 0x7fff_ff01, tid: 1, caret: Some(moved),
    }, &mut sid, &mut ime), ImeResponse::Ack);
    assert_eq!(latest_caret(), Some(moved));
    assert_eq!(ime.as_ref().unwrap().caret_rect(), Some(moved));
    assert_eq!(dispatch_request(ImeRequest::Reset { session_id: sid }, &mut sid, &mut ime), ImeResponse::Ack);
    assert_eq!(dispatch_request(ImeRequest::CompositionTerminated { session_id: sid }, &mut sid, &mut ime), ImeResponse::Ack);
    cleanup_session(sid);
    assert_eq!(connected_count(), baseline);
    cleanup_session(sid);
    assert_eq!(connected_count(), baseline);
    assert_ne!(latest_caret(), Some(moved));
}
