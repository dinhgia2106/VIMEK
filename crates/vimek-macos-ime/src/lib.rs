//! Thin macOS InputMethodKit (`VIMEK-IME.app`) client talking to the resident `VIMEK.app`
//! process over a per-user Unix domain socket using `vimek-ime-proto`.

pub mod keymap;

use std::ffi::{CStr, CString};
use std::io;
use std::os::raw::{c_char, c_int};
use std::path::PathBuf;
use vimek_ime_proto::{
    macos_ime_socket_filename, ImeRequest, ImeResponse, KeyAction, ScreenRect, TestAction,
};

#[cfg(unix)]
use std::os::unix::net::UnixStream;
#[cfg(unix)]
use std::time::Duration;
#[cfg(unix)]
use vimek_ime_proto::{decode_response, encode_request, read_frame, write_frame};

/// Returns the per-user Unix domain socket path shared by `VIMEK.app` and `VIMEK-IME.app`.
pub fn default_socket_path() -> PathBuf {
    if let Ok(over) = std::env::var("VIMEK_IME_SOCKET") {
        if !over.is_empty() {
            return PathBuf::from(over);
        }
    }
    #[cfg(unix)]
    let uid = unsafe { libc::geteuid() as u32 };
    #[cfg(not(unix))]
    let uid = 0u32;

    let base = std::env::var_os("HOME")
        .map(|h| {
            PathBuf::from(h)
                .join("Library")
                .join("Application Support")
                .join("VIMEK")
        })
        .unwrap_or_else(std::env::temp_dir);
    base.join(macos_ime_socket_filename(uid))
}

/// Transport abstraction so the client protocol logic is testable on every platform.
pub trait ImkTransport {
    fn connect(&mut self) -> io::Result<()>;
    fn disconnect(&mut self);
    fn is_connected(&self) -> bool;
    fn round_trip(&mut self, req: &ImeRequest) -> io::Result<ImeResponse>;
}

#[cfg(unix)]
pub struct UnixImeTransport {
    path: PathBuf,
    stream: Option<UnixStream>,
}

#[cfg(unix)]
impl UnixImeTransport {
    pub fn new(path: PathBuf) -> Self {
        Self { path, stream: None }
    }
}

#[cfg(unix)]
impl ImkTransport for UnixImeTransport {
    fn connect(&mut self) -> io::Result<()> {
        self.stream = None;
        let stream = UnixStream::connect(&self.path)?;
        stream.set_read_timeout(Some(Duration::from_millis(120)))?;
        stream.set_write_timeout(Some(Duration::from_millis(120)))?;
        #[cfg(target_os = "macos")]
        {
            use std::os::unix::io::AsRawFd;
            let mut peer_uid: libc::uid_t = u32::MAX;
            let mut peer_gid: libc::gid_t = u32::MAX;
            let rc = unsafe { libc::getpeereid(stream.as_raw_fd(), &mut peer_uid, &mut peer_gid) };
            let my_uid = unsafe { libc::geteuid() };
            if rc != 0 || peer_uid != my_uid {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "IME server UID mismatch",
                ));
            }
        }
        self.stream = Some(stream);
        Ok(())
    }

    fn disconnect(&mut self) {
        self.stream = None;
    }

    fn is_connected(&self) -> bool {
        self.stream.is_some()
    }

    fn round_trip(&mut self, req: &ImeRequest) -> io::Result<ImeResponse> {
        let stream = self
            .stream
            .as_mut()
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotConnected, "not connected"))?;
        let payload = encode_request(req)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?;
        write_frame(stream, &payload)?;
        let resp_bytes = read_frame(stream)?;
        decode_response(&resp_bytes)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))
    }
}

#[cfg(not(unix))]
pub struct StubImeTransport;

#[cfg(not(unix))]
impl ImkTransport for StubImeTransport {
    fn connect(&mut self) -> io::Result<()> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "Unix domain sockets require macOS/Unix",
        ))
    }

    fn disconnect(&mut self) {}

    fn is_connected(&self) -> bool {
        false
    }

    fn round_trip(&mut self, _req: &ImeRequest) -> io::Result<ImeResponse> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "Unix domain sockets require macOS/Unix",
        ))
    }
}

/// High-level action returned to `VimekIMKInputController`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImkOutcome {
    Pass,
    Swallow,
    UpdateComposition {
        text: String,
        cursor_utf16: u32,
        underline: bool,
    },
    Commit {
        text: String,
    },
    CommitAndPass {
        text: String,
    },
    ReplaceAndCommit {
        delete_before_comp_utf16: u32,
        text: String,
    },
    CancelComposition,
}

/// Stateful client session held per `VimekIMKInputController` (or shared per client).
pub struct ImkBridgeClient<T: ImkTransport> {
    transport: T,
    session_id: u64,
    bound_bundle_id: String,
    bound_pid: u32,
    ime_enabled: bool,
    underline_preedit: bool,
}

impl<T: ImkTransport> ImkBridgeClient<T> {
    pub fn new(transport: T) -> Self {
        Self {
            transport,
            session_id: 0,
            bound_bundle_id: String::new(),
            bound_pid: 0,
            ime_enabled: false,
            underline_preedit: true,
        }
    }

    pub fn session_id(&self) -> u64 {
        self.session_id
    }

    pub fn ime_enabled(&self) -> bool {
        self.ime_enabled
    }

    pub fn underline_preedit(&self) -> bool {
        self.underline_preedit
    }

    fn reset_connection(&mut self) {
        self.transport.disconnect();
        self.session_id = 0;
        self.bound_bundle_id.clear();
        self.bound_pid = 0;
        self.ime_enabled = false;
    }

    fn ensure_connected(&mut self, pid: u32, bundle_id: &str) -> bool {
        let normalized = bundle_id.trim().to_ascii_lowercase();
        if self.transport.is_connected()
            && self.session_id != 0
            && self.bound_pid == pid
            && self.bound_bundle_id == normalized
        {
            return true;
        }
        self.reset_connection();
        if self.transport.connect().is_err() {
            return false;
        }
        let req = ImeRequest::Hello {
            pid,
            tid: 0,
            exe_name: normalized.clone(),
            arch_bits: (std::mem::size_of::<usize>() * 8) as u8,
        };
        match self.transport.round_trip(&req) {
            Ok(ImeResponse::HelloAck {
                session_id,
                ime_enabled,
                underline_preedit,
            }) => {
                self.session_id = session_id;
                self.bound_pid = pid;
                self.bound_bundle_id = normalized;
                self.ime_enabled = ime_enabled;
                self.underline_preedit = underline_preedit;
                true
            }
            _ => {
                self.reset_connection();
                false
            }
        }
    }

    pub fn focus(
        &mut self,
        pid: u32,
        bundle_id: &str,
        client_id: i64,
        focused: bool,
        editable: bool,
        password: bool,
        caret: Option<ScreenRect>,
    ) -> bool {
        if !focused && !self.transport.is_connected() {
            return false;
        }
        if !self.ensure_connected(pid, bundle_id) {
            return false;
        }
        let req = ImeRequest::Focus {
            session_id: self.session_id,
            pid,
            tid: 0,
            hwnd: client_id,
            focused,
            editable,
            password,
            caret,
        };
        if self.transport.round_trip(&req).is_err() {
            self.reset_connection();
            return false;
        }
        true
    }

    pub fn caret(
        &mut self,
        pid: u32,
        bundle_id: &str,
        caret: Option<ScreenRect>,
    ) -> bool {
        if !self.ensure_connected(pid, bundle_id) {
            return false;
        }
        let req = ImeRequest::Caret {
            session_id: self.session_id,
            pid,
            tid: 0,
            caret,
        };
        if self.transport.round_trip(&req).is_err() {
            self.reset_connection();
            return false;
        }
        true
    }

    #[allow(clippy::too_many_arguments)]
    pub fn handle_key(
        &mut self,
        pid: u32,
        bundle_id: &str,
        client_id: i64,
        mac_keycode: u16,
        flags: u8,
        repeat: bool,
        editable: bool,
        password: bool,
        caret: Option<ScreenRect>,
    ) -> ImkOutcome {
        if !self.ensure_connected(pid, bundle_id) {
            return ImkOutcome::Pass;
        }
        let vk = keymap::mac_keycode_to_canonical_vk(mac_keycode);
        let test_req = ImeRequest::TestKey {
            session_id: self.session_id,
            pid,
            tid: 0,
            hwnd: client_id,
            vk,
            scan: mac_keycode,
            flags,
            repeat,
            editable,
            password,
            caret,
        };
        let test_resp = match self.transport.round_trip(&test_req) {
            Ok(ImeResponse::TestResult(action)) => action,
            _ => {
                self.reset_connection();
                return ImkOutcome::Pass;
            }
        };
        match test_resp {
            TestAction::Pass => return ImkOutcome::Pass,
            TestAction::CommitAndPass { text } => return ImkOutcome::CommitAndPass { text },
            TestAction::Eat => {}
        }

        let down_req = ImeRequest::KeyDown {
            session_id: self.session_id,
            pid,
            tid: 0,
            hwnd: client_id,
            vk,
            scan: mac_keycode,
            flags,
            repeat,
            editable,
            password,
            caret,
        };
        match self.transport.round_trip(&down_req) {
            Ok(ImeResponse::KeyResult(action)) => match action {
                KeyAction::Pass => ImkOutcome::Pass,
                KeyAction::Swallow => ImkOutcome::Swallow,
                KeyAction::UpdateComposition {
                    text,
                    cursor_utf16,
                    underline,
                } => ImkOutcome::UpdateComposition {
                    text,
                    cursor_utf16,
                    underline,
                },
                KeyAction::Commit { text } => ImkOutcome::Commit { text },
                KeyAction::ReplaceAndCommit {
                    delete_before_comp_utf16,
                    text,
                } => ImkOutcome::ReplaceAndCommit {
                    delete_before_comp_utf16,
                    text,
                },
                KeyAction::CancelComposition => ImkOutcome::CancelComposition,
            },
            _ => {
                self.reset_connection();
                ImkOutcome::Pass
            }
        }
    }

    pub fn composition_terminated(&mut self) {
        if self.session_id == 0 || !self.transport.is_connected() {
            return;
        }
        let req = ImeRequest::CompositionTerminated {
            session_id: self.session_id,
        };
        if self.transport.round_trip(&req).is_err() {
            self.reset_connection();
        }
    }

    pub fn reset(&mut self) {
        if self.session_id == 0 || !self.transport.is_connected() {
            return;
        }
        let req = ImeRequest::Reset {
            session_id: self.session_id,
        };
        if self.transport.round_trip(&req).is_err() {
            self.reset_connection();
        }
    }
}

// ---------------------------------------------------------------- C FFI for Objective-C IMKServer

pub const VIMEK_IMK_ACTION_PASS: i32 = 0;
pub const VIMEK_IMK_ACTION_SWALLOW: i32 = 1;
pub const VIMEK_IMK_ACTION_UPDATE_COMPOSITION: i32 = 2;
pub const VIMEK_IMK_ACTION_COMMIT: i32 = 3;
pub const VIMEK_IMK_ACTION_COMMIT_AND_PASS: i32 = 4;
pub const VIMEK_IMK_ACTION_REPLACE_AND_COMMIT: i32 = 5;
pub const VIMEK_IMK_ACTION_CANCEL_COMPOSITION: i32 = 6;

#[repr(C)]
pub struct VimekImkAction {
    pub kind: c_int,
    pub text_utf8: *mut c_char,
    pub cursor_utf16: u32,
    pub delete_before_utf16: u32,
    pub underline: c_int,
}

impl VimekImkAction {
    fn from_outcome(outcome: ImkOutcome) -> Self {
        let to_cstr = |s: String| -> *mut c_char {
            CString::new(s)
                .map(CString::into_raw)
                .unwrap_or(std::ptr::null_mut())
        };
        match outcome {
            ImkOutcome::Pass => Self {
                kind: VIMEK_IMK_ACTION_PASS,
                text_utf8: std::ptr::null_mut(),
                cursor_utf16: 0,
                delete_before_utf16: 0,
                underline: 0,
            },
            ImkOutcome::Swallow => Self {
                kind: VIMEK_IMK_ACTION_SWALLOW,
                text_utf8: std::ptr::null_mut(),
                cursor_utf16: 0,
                delete_before_utf16: 0,
                underline: 0,
            },
            ImkOutcome::UpdateComposition {
                text,
                cursor_utf16,
                underline,
            } => Self {
                kind: VIMEK_IMK_ACTION_UPDATE_COMPOSITION,
                text_utf8: to_cstr(text),
                cursor_utf16,
                delete_before_utf16: 0,
                underline: c_int::from(underline),
            },
            ImkOutcome::Commit { text } => Self {
                kind: VIMEK_IMK_ACTION_COMMIT,
                text_utf8: to_cstr(text),
                cursor_utf16: 0,
                delete_before_utf16: 0,
                underline: 0,
            },
            ImkOutcome::CommitAndPass { text } => Self {
                kind: VIMEK_IMK_ACTION_COMMIT_AND_PASS,
                text_utf8: to_cstr(text),
                cursor_utf16: 0,
                delete_before_utf16: 0,
                underline: 0,
            },
            ImkOutcome::ReplaceAndCommit {
                delete_before_comp_utf16,
                text,
            } => Self {
                kind: VIMEK_IMK_ACTION_REPLACE_AND_COMMIT,
                text_utf8: to_cstr(text),
                cursor_utf16: 0,
                delete_before_utf16: delete_before_comp_utf16,
                underline: 0,
            },
            ImkOutcome::CancelComposition => Self {
                kind: VIMEK_IMK_ACTION_CANCEL_COMPOSITION,
                text_utf8: std::ptr::null_mut(),
                cursor_utf16: 0,
                delete_before_utf16: 0,
                underline: 0,
            },
        }
    }
}

#[cfg(unix)]
type NativeTransport = UnixImeTransport;
#[cfg(not(unix))]
type NativeTransport = StubImeTransport;

pub struct VimekImkClient {
    inner: ImkBridgeClient<NativeTransport>,
}

fn cstr_to_str<'a>(ptr: *const c_char) -> &'a str {
    if ptr.is_null() {
        return "";
    }
    unsafe { CStr::from_ptr(ptr) }.to_str().unwrap_or("")
}

fn opt_caret(has_caret: c_int, left: i32, top: i32, right: i32, bottom: i32) -> Option<ScreenRect> {
    if has_caret == 0 {
        return None;
    }
    let rect = ScreenRect {
        left,
        top,
        right,
        bottom,
    };
    rect.is_valid().then_some(rect)
}

#[no_mangle]
pub extern "C" fn vimek_imk_client_new() -> *mut VimekImkClient {
    #[cfg(unix)]
    let transport = UnixImeTransport::new(default_socket_path());
    #[cfg(not(unix))]
    let transport = StubImeTransport;
    Box::into_raw(Box::new(VimekImkClient {
        inner: ImkBridgeClient::new(transport),
    }))
}

#[no_mangle]
pub extern "C" fn vimek_imk_client_free(client: *mut VimekImkClient) {
    if !client.is_null() {
        unsafe {
            drop(Box::from_raw(client));
        }
    }
}

#[no_mangle]
pub extern "C" fn vimek_imk_focus(
    client: *mut VimekImkClient,
    pid: u32,
    bundle_id: *const c_char,
    client_id: i64,
    focused: c_int,
    editable: c_int,
    password: c_int,
    has_caret: c_int,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
) -> c_int {
    let Some(c) = (unsafe { client.as_mut() }) else {
        return 0;
    };
    let ok = c.inner.focus(
        pid,
        cstr_to_str(bundle_id),
        client_id,
        focused != 0,
        editable != 0,
        password != 0,
        opt_caret(has_caret, left, top, right, bottom),
    );
    c_int::from(ok)
}

#[no_mangle]
pub extern "C" fn vimek_imk_caret(
    client: *mut VimekImkClient,
    pid: u32,
    bundle_id: *const c_char,
    has_caret: c_int,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
) -> c_int {
    let Some(c) = (unsafe { client.as_mut() }) else {
        return 0;
    };
    let ok = c.inner.caret(
        pid,
        cstr_to_str(bundle_id),
        opt_caret(has_caret, left, top, right, bottom),
    );
    c_int::from(ok)
}

#[no_mangle]
pub extern "C" fn vimek_imk_handle_key(
    client: *mut VimekImkClient,
    pid: u32,
    bundle_id: *const c_char,
    client_id: i64,
    mac_keycode: u16,
    flags: u8,
    repeat: c_int,
    editable: c_int,
    password: c_int,
    has_caret: c_int,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
) -> VimekImkAction {
    let Some(c) = (unsafe { client.as_mut() }) else {
        return VimekImkAction::from_outcome(ImkOutcome::Pass);
    };
    let outcome = c.inner.handle_key(
        pid,
        cstr_to_str(bundle_id),
        client_id,
        mac_keycode,
        flags,
        repeat != 0,
        editable != 0,
        password != 0,
        opt_caret(has_caret, left, top, right, bottom),
    );
    VimekImkAction::from_outcome(outcome)
}

#[no_mangle]
pub extern "C" fn vimek_imk_composition_terminated(client: *mut VimekImkClient) {
    if let Some(c) = unsafe { client.as_mut() } {
        c.inner.composition_terminated();
    }
}

#[no_mangle]
pub extern "C" fn vimek_imk_reset(client: *mut VimekImkClient) {
    if let Some(c) = unsafe { client.as_mut() } {
        c.inner.reset();
    }
}

#[no_mangle]
pub extern "C" fn vimek_imk_action_free(action: VimekImkAction) {
    if !action.text_utf8.is_null() {
        unsafe {
            drop(CString::from_raw(action.text_utf8));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    struct MockTransport {
        connected: bool,
        sent: Vec<ImeRequest>,
        replies: VecDeque<io::Result<ImeResponse>>,
    }

    impl MockTransport {
        fn new(replies: Vec<io::Result<ImeResponse>>) -> Self {
            Self {
                connected: false,
                sent: Vec::new(),
                replies: replies.into(),
            }
        }
    }

    impl ImkTransport for MockTransport {
        fn connect(&mut self) -> io::Result<()> {
            self.connected = true;
            Ok(())
        }

        fn disconnect(&mut self) {
            self.connected = false;
        }

        fn is_connected(&self) -> bool {
            self.connected
        }

        fn round_trip(&mut self, req: &ImeRequest) -> io::Result<ImeResponse> {
            self.sent.push(req.clone());
            self.replies
                .pop_front()
                .unwrap_or_else(|| Err(io::Error::new(io::ErrorKind::UnexpectedEof, "no reply")))
        }
    }

    #[test]
    fn key_handling_runs_hello_test_and_keydown() {
        let transport = MockTransport::new(vec![
            Ok(ImeResponse::HelloAck {
                session_id: 7,
                ime_enabled: true,
                underline_preedit: true,
            }),
            Ok(ImeResponse::TestResult(TestAction::Eat)),
            Ok(ImeResponse::KeyResult(KeyAction::UpdateComposition {
                text: "tiến".into(),
                cursor_utf16: 4,
                underline: true,
            })),
        ]);
        let mut client = ImkBridgeClient::new(transport);
        let outcome = client.handle_key(
            123,
            "com.apple.TextEdit",
            99,
            keymap::kvk::ANSI_S,
            0,
            false,
            true,
            false,
            Some(ScreenRect {
                left: 100,
                top: 200,
                right: 101,
                bottom: 220,
            }),
        );
        assert_eq!(
            outcome,
            ImkOutcome::UpdateComposition {
                text: "tiến".into(),
                cursor_utf16: 4,
                underline: true,
            }
        );
        assert_eq!(client.session_id(), 7);
        assert_eq!(client.transport.sent.len(), 3);
    }

    #[test]
    fn disconnect_fails_open_without_blocking() {
        let transport = MockTransport::new(vec![Err(io::Error::new(
            io::ErrorKind::ConnectionRefused,
            "resident down",
        ))]);
        let mut client = ImkBridgeClient::new(transport);
        assert_eq!(
            client.handle_key(1, "com.apple.Safari", 1, keymap::kvk::ANSI_A, 0, false, true, false, None),
            ImkOutcome::Pass
        );
        assert_eq!(client.session_id(), 0);
    }
}
