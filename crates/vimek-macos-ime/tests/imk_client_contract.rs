//! Contract tests use a scripted transport and the public bridge/protocol APIs only.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::ffi::{CStr, CString};
use std::io;
use std::ptr;
use std::rc::Rc;

use vimek_ime_proto::{
    ImeRequest, ImeResponse, KeyAction, ScreenRect, TestAction, FLAG_CAPS, FLAG_SHIFT,
};
use vimek_macos_ime::keymap::kvk;
use vimek_macos_ime::*;

const PID: u32 = 4242;
const BUNDLE: &str = "org.example.editor";
const CLIENT: i64 = 987;
const SESSION: u64 = 0x1234_5678_9abc_def0;
const CARET: ScreenRect = ScreenRect {
    left: -120,
    top: 240,
    right: -118,
    bottom: 266,
};

#[derive(Default)]
struct Script {
    connected: bool,
    connects: usize,
    disconnects: usize,
    connect_errors: VecDeque<io::ErrorKind>,
    replies: VecDeque<io::Result<ImeResponse>>,
    requests: Vec<ImeRequest>,
}

#[derive(Clone, Default)]
struct MockTransport(Rc<RefCell<Script>>);

impl MockTransport {
    fn replies(&self, replies: impl IntoIterator<Item = ImeResponse>) {
        self.0.borrow_mut().replies.extend(replies.into_iter().map(Ok));
    }

    fn error(&self, kind: io::ErrorKind) {
        self.0.borrow_mut().replies.push_back(Err(kind.into()));
    }

    fn requests(&self) -> Vec<ImeRequest> {
        self.0.borrow().requests.clone()
    }

    fn assert_consumed(&self) {
        assert!(self.0.borrow().replies.is_empty(), "unused scripted response");
    }
}

impl ImkTransport for MockTransport {
    fn connect(&mut self) -> io::Result<()> {
        let mut script = self.0.borrow_mut();
        script.connects += 1;
        if let Some(kind) = script.connect_errors.pop_front() {
            return Err(kind.into());
        }
        script.connected = true;
        Ok(())
    }

    fn disconnect(&mut self) {
        let mut script = self.0.borrow_mut();
        script.connected = false;
        script.disconnects += 1;
    }

    fn is_connected(&self) -> bool {
        self.0.borrow().connected
    }

    fn round_trip(&mut self, request: &ImeRequest) -> io::Result<ImeResponse> {
        let mut script = self.0.borrow_mut();
        assert!(script.connected, "request sent while disconnected");
        script.requests.push(request.clone());
        script.replies.pop_front().expect("unscripted protocol request")
    }
}

fn hello(session_id: u64) -> ImeResponse {
    ImeResponse::HelloAck {
        session_id,
        ime_enabled: true,
        underline_preedit: false,
    }
}

fn client() -> (ImkBridgeClient<MockTransport>, MockTransport) {
    let transport = MockTransport::default();
    (ImkBridgeClient::new(transport.clone()), transport)
}

fn key(client: &mut ImkBridgeClient<MockTransport>) -> ImkOutcome {
    client.handle_key(
        PID,
        BUNDLE,
        CLIENT,
        kvk::ANSI_A,
        FLAG_SHIFT | FLAG_CAPS,
        true,
        true,
        false,
        Some(CARET),
    )
}

fn establish(client: &mut ImkBridgeClient<MockTransport>, mock: &MockTransport) {
    mock.replies([hello(SESSION), ImeResponse::Ack]);
    assert!(client.focus(PID, BUNDLE, CLIENT, true, true, false, Some(CARET)));
    assert_eq!(client.session_id(), SESSION);
    assert!(client.ime_enabled());
    assert!(!client.underline_preedit());
}

fn assert_hello(request: &ImeRequest, pid: u32, bundle: &str) {
    match request {
        ImeRequest::Hello {
            pid: actual_pid,
            exe_name,
            arch_bits,
            ..
        } => {
            assert_eq!(*actual_pid, pid);
            assert_eq!(exe_name, bundle);
            assert_eq!(*arch_bits, usize::BITS as u8);
        }
        other => panic!("expected Hello, got {other:?}"),
    }
}

fn assert_key_request(request: &ImeRequest, key_down: bool) {
    let (session_id, pid, hwnd, vk, scan, flags, repeat, editable, password, caret) =
        match request {
            ImeRequest::TestKey {
                session_id, pid, hwnd, vk, scan, flags, repeat, editable, password, caret, ..
            } if !key_down => (session_id, pid, hwnd, vk, scan, flags, repeat, editable, password, caret),
            ImeRequest::KeyDown {
                session_id, pid, hwnd, vk, scan, flags, repeat, editable, password, caret, ..
            } if key_down => (session_id, pid, hwnd, vk, scan, flags, repeat, editable, password, caret),
            other => panic!("wrong key protocol phase: {other:?}"),
        };
    assert_eq!(*session_id, SESSION);
    assert_eq!(*pid, PID);
    assert_eq!(*hwnd, CLIENT);
    assert_eq!(*vk, 0x41, "Carbon ANSI_A must become canonical VK_A");
    assert_eq!(*scan, kvk::ANSI_A);
    assert_eq!(*flags, FLAG_SHIFT | FLAG_CAPS);
    assert!(*repeat);
    assert!(*editable);
    assert!(!*password);
    assert_eq!(*caret, Some(CARET));
}

#[test]
fn hello_focus_and_caret_preserve_client_context_and_settings() {
    let (mut client, mock) = client();
    establish(&mut client, &mock);
    mock.replies([ImeResponse::Ack, ImeResponse::Ack]);
    assert!(client.caret(PID, BUNDLE, None));
    assert!(client.focus(PID, BUNDLE, -17, false, false, true, None));
    let requests = mock.requests();
    assert_eq!(requests.len(), 4);
    assert_hello(&requests[0], PID, BUNDLE);
    let tid = match requests[0] {
        ImeRequest::Hello { tid, .. } => tid,
        _ => unreachable!(),
    };
    assert_eq!(requests[1], ImeRequest::Focus {
        session_id: SESSION, pid: PID, tid, hwnd: CLIENT,
        focused: true, editable: true, password: false, caret: Some(CARET),
    });
    assert_eq!(requests[2], ImeRequest::Caret { session_id: SESSION, pid: PID, tid, caret: None });
    assert_eq!(requests[3], ImeRequest::Focus {
        session_id: SESSION, pid: PID, tid, hwnd: -17,
        focused: false, editable: false, password: true, caret: None,
    });
    assert_eq!(mock.0.borrow().connects, 1);
    mock.assert_consumed();
}

#[test]
fn every_test_action_obeys_the_two_phase_key_protocol() {
    for (action, expected) in [
        (TestAction::Pass, ImkOutcome::Pass),
        (TestAction::CommitAndPass { text: "Tiếng Việt 🦀".into() },
         ImkOutcome::CommitAndPass { text: "Tiếng Việt 🦀".into() }),
        (TestAction::Eat, ImkOutcome::Swallow),
    ] {
        let (mut client, mock) = client();
        establish(&mut client, &mock);
        let eats = action == TestAction::Eat;
        mock.replies([ImeResponse::TestResult(action)]);
        if eats {
            mock.replies([ImeResponse::KeyResult(KeyAction::Swallow)]);
        }
        assert_eq!(key(&mut client), expected);
        let requests = mock.requests();
        assert_eq!(requests.len(), if eats { 4 } else { 3 });
        assert_key_request(&requests[2], false);
        if eats {
            assert_key_request(&requests[3], true);
        }
        mock.assert_consumed();
    }
}

#[test]
fn every_key_action_preserves_text_and_utf16_coordinates() {
    let text = "a🦀ế";
    for (action, expected) in [
        (KeyAction::Pass, ImkOutcome::Pass),
        (KeyAction::Swallow, ImkOutcome::Swallow),
        (KeyAction::UpdateComposition { text: text.into(), cursor_utf16: 3, underline: true },
         ImkOutcome::UpdateComposition { text: text.into(), cursor_utf16: 3, underline: true }),
        (KeyAction::UpdateComposition { text: String::new(), cursor_utf16: 0, underline: false },
         ImkOutcome::UpdateComposition { text: String::new(), cursor_utf16: 0, underline: false }),
        (KeyAction::Commit { text: text.into() }, ImkOutcome::Commit { text: text.into() }),
        (KeyAction::ReplaceAndCommit { delete_before_comp_utf16: 4, text: text.into() },
         ImkOutcome::ReplaceAndCommit { delete_before_comp_utf16: 4, text: text.into() }),
        (KeyAction::CancelComposition, ImkOutcome::CancelComposition),
    ] {
        let (mut client, mock) = client();
        establish(&mut client, &mock);
        mock.replies([ImeResponse::TestResult(TestAction::Eat), ImeResponse::KeyResult(action)]);
        assert_eq!(key(&mut client), expected);
        let requests = mock.requests();
        assert_eq!(requests.len(), 4);
        assert_key_request(&requests[2], false);
        assert_key_request(&requests[3], true);
        mock.assert_consumed();
    }
}

#[test]
fn changed_pid_or_bundle_id_requires_a_fresh_hello() {
    for (next_pid, next_bundle) in [(PID + 1, BUNDLE), (PID, "org.example.othereditor")] {
        let (mut client, mock) = client();
        establish(&mut client, &mock);
        mock.replies([hello(SESSION + 1), ImeResponse::Ack]);
        assert!(client.focus(next_pid, next_bundle, CLIENT, true, true, false, None));
        let requests = mock.requests();
        assert_eq!(requests.len(), 4);
        assert_hello(&requests[2], next_pid, next_bundle);
        assert!(matches!(&requests[3], ImeRequest::Focus {
            session_id, pid, ..
        } if *session_id == SESSION + 1 && *pid == next_pid));
        assert_eq!(client.session_id(), SESSION + 1);
        mock.assert_consumed();
    }
}

#[test]
fn disconnected_transport_reconnects_and_uses_the_new_session() {
    let (mut client, mock) = client();
    establish(&mut client, &mock);
    mock.0.borrow_mut().connected = false;
    mock.replies([hello(SESSION + 1), ImeResponse::TestResult(TestAction::Pass)]);
    assert_eq!(key(&mut client), ImkOutcome::Pass);
    let requests = mock.requests();
    assert_eq!(requests.len(), 4);
    assert_hello(&requests[2], PID, BUNDLE);
    assert!(matches!(requests[3], ImeRequest::TestKey { session_id, .. } if session_id == SESSION + 1));
    assert_eq!(mock.0.borrow().connects, 2);
    mock.assert_consumed();
}

#[test]
fn connection_and_handshake_failures_pass_the_key_through() {
    let (mut client, mock) = client();
    mock.0.borrow_mut().connect_errors.push_back(io::ErrorKind::ConnectionRefused);
    assert_eq!(key(&mut client), ImkOutcome::Pass);
    assert!(mock.requests().is_empty());
    mock.error(io::ErrorKind::UnexpectedEof);
    assert_eq!(key(&mut client), ImkOutcome::Pass);
    mock.replies([ImeResponse::Ack]);
    assert_eq!(key(&mut client), ImkOutcome::Pass);
    mock.replies([hello(SESSION), ImeResponse::TestResult(TestAction::Pass)]);
    assert_eq!(key(&mut client), ImkOutcome::Pass);
    assert_eq!(client.session_id(), SESSION);
    assert_eq!(mock.0.borrow().connects, 4);
    mock.assert_consumed();
}

#[test]
fn key_transport_errors_fail_open_and_allow_recovery() {
    for fail_key_down in [false, true] {
        let (mut client, mock) = client();
        establish(&mut client, &mock);
        if fail_key_down {
            mock.replies([ImeResponse::TestResult(TestAction::Eat)]);
        }
        mock.error(io::ErrorKind::BrokenPipe);
        assert_eq!(key(&mut client), ImkOutcome::Pass);
        assert!(!mock.0.borrow().connected);
        mock.replies([hello(SESSION + 1), ImeResponse::TestResult(TestAction::Pass)]);
        assert_eq!(key(&mut client), ImkOutcome::Pass);
        assert_eq!(client.session_id(), SESSION + 1);
        mock.assert_consumed();
    }
}

#[test]
fn unexpected_key_response_variants_fail_open() {
    for (test_response, key_response) in [
        (ImeResponse::Ack, None),
        (ImeResponse::KeyResult(KeyAction::Swallow), None),
        (hello(SESSION + 1), None),
        (ImeResponse::TestResult(TestAction::Eat), Some(ImeResponse::Ack)),
        (ImeResponse::TestResult(TestAction::Eat), Some(ImeResponse::TestResult(TestAction::Eat))),
        (ImeResponse::TestResult(TestAction::Eat), Some(hello(SESSION + 1))),
    ] {
        let (mut client, mock) = client();
        establish(&mut client, &mock);
        mock.replies([test_response]);
        mock.replies(key_response);
        assert_eq!(key(&mut client), ImkOutcome::Pass);
        mock.assert_consumed();
    }
}

#[test]
fn focus_and_caret_transport_failures_report_failure() {
    let (mut client, mock) = client();
    establish(&mut client, &mock);
    mock.error(io::ErrorKind::ConnectionReset);
    assert!(!client.focus(PID, BUNDLE, CLIENT, false, true, false, None));
    assert!(!mock.0.borrow().connected);
    mock.replies([hello(SESSION + 1)]);
    mock.error(io::ErrorKind::TimedOut);
    assert!(!client.caret(PID, BUNDLE, Some(CARET)));
    assert!(!mock.0.borrow().connected);
    mock.assert_consumed();
}

#[test]
fn composition_terminated_and_reset_notify_only_an_existing_session() {
    let (mut client, mock) = client();
    client.composition_terminated();
    client.reset();
    assert!(mock.requests().is_empty());
    assert_eq!(mock.0.borrow().connects, 0);
    establish(&mut client, &mock);
    mock.replies([ImeResponse::Ack, ImeResponse::Ack]);
    client.composition_terminated();
    client.reset();
    assert_eq!(&mock.requests()[2..], &[
        ImeRequest::CompositionTerminated { session_id: SESSION },
        ImeRequest::Reset { session_id: SESSION },
    ]);
    mock.assert_consumed();
}

#[test]
fn lifecycle_transport_failure_is_recoverable() {
    for terminate in [false, true] {
        let (mut client, mock) = client();
        establish(&mut client, &mock);
        mock.error(io::ErrorKind::BrokenPipe);
        if terminate { client.composition_terminated(); } else { client.reset(); }
        assert!(!mock.0.borrow().connected);
        mock.replies([hello(SESSION + 1), ImeResponse::TestResult(TestAction::Pass)]);
        assert_eq!(key(&mut client), ImkOutcome::Pass);
        assert_eq!(client.session_id(), SESSION + 1);
        mock.assert_consumed();
    }
}

fn ffi_key(client: *mut VimekImkClient, bundle: *const std::os::raw::c_char) -> VimekImkAction {
    vimek_imk_handle_key(client, PID, bundle, CLIENT, u16::MAX, 0, 0, 0, 1, 0, 0, 0, 0, 0)
}

fn assert_pass_action(action: &VimekImkAction) {
    assert_eq!(action.kind, VIMEK_IMK_ACTION_PASS);
    assert!(action.text_utf8.is_null());
    assert_eq!(action.cursor_utf16, 0);
    assert_eq!(action.delete_before_utf16, 0);
    assert_eq!(action.underline, 0);
}

#[test]
fn ffi_null_handles_fail_open_and_cleanup_is_null_safe() {
    let action = ffi_key(ptr::null_mut(), ptr::null());
    assert_pass_action(&action);
    vimek_imk_action_free(action);
    assert_eq!(vimek_imk_focus(ptr::null_mut(), PID, ptr::null(), CLIENT, 1, 1, 0, 0, 0, 0, 0, 0), 0);
    assert_eq!(vimek_imk_caret(ptr::null_mut(), PID, ptr::null(), 0, 0, 0, 0, 0), 0);
    vimek_imk_composition_terminated(ptr::null_mut());
    vimek_imk_reset(ptr::null_mut());
    vimek_imk_client_free(ptr::null_mut());
}

#[test]
fn ffi_live_handle_accepts_null_or_valid_bundle_and_can_be_freed() {
    let handle = vimek_imk_client_new();
    assert!(!handle.is_null());
    let bundle = CString::new(BUNDLE).unwrap();
    for bundle_ptr in [ptr::null(), bundle.as_ptr()] {
        let action = ffi_key(handle, bundle_ptr);
        assert_pass_action(&action);
        vimek_imk_action_free(action);
    }
    vimek_imk_client_free(handle);
}

#[test]
fn ffi_action_free_accepts_owned_utf8_text_and_empty_actions() {
    for kind in [
        VIMEK_IMK_ACTION_PASS, VIMEK_IMK_ACTION_SWALLOW,
        VIMEK_IMK_ACTION_UPDATE_COMPOSITION, VIMEK_IMK_ACTION_COMMIT,
        VIMEK_IMK_ACTION_COMMIT_AND_PASS, VIMEK_IMK_ACTION_REPLACE_AND_COMMIT,
        VIMEK_IMK_ACTION_CANCEL_COMPOSITION,
    ] {
        let text = CString::new("Tiếng Việt 🦀").unwrap();
        let action = VimekImkAction {
            kind, text_utf8: text.into_raw(), cursor_utf16: 4,
            delete_before_utf16: 2, underline: 1,
        };
        // Reading the allocation before transferring ownership verifies its UTF-8 payload.
        assert_eq!(unsafe { CStr::from_ptr(action.text_utf8) }.to_str().unwrap(), "Tiếng Việt 🦀");
        vimek_imk_action_free(action);
        vimek_imk_action_free(VimekImkAction {
            kind, text_utf8: ptr::null_mut(), cursor_utf16: 0,
            delete_before_utf16: 0, underline: 0,
        });
    }
}
