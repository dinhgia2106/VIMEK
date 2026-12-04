//! Named Pipe server inside the resident VIMEK process for TSF IME clients.

use crate::ime::session::ImeSession;
use crate::state;
use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};
use vimek_ime_proto::{
    decode_request, encode_response, pipe_name_for_session, read_frame, write_frame, ImeRequest,
    ImeResponse, KeyAction, ScreenRect, TestAction,
};
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    CloseHandle, ERROR_BROKEN_PIPE, ERROR_IO_PENDING, ERROR_PIPE_CONNECTED, HANDLE, HLOCAL,
    LocalFree, RECT, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows::Win32::Security::Cryptography::{BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG};
use windows::Win32::Security::{
    GetTokenInformation, TokenUser, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_QUERY,
    TOKEN_USER,
};
use windows::Win32::Storage::FileSystem::{
    ReadFile, WriteFile, FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_OVERLAPPED, PIPE_ACCESS_DUPLEX,
};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, GetNamedPipeClientProcessId,
    PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT,
};
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::Threading::{
    CreateEventW, GetCurrentProcess, GetCurrentProcessId, OpenProcessToken, ResetEvent, SetEvent,
    WaitForMultipleObjects, INFINITE,
};
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};

const DISCOVERY_IO_TIMEOUT_MS: u32 = 80;
const CLIENT_CONNECT_TIMEOUT_MS: u32 = 500;
const MAX_ACTIVE_CLIENTS: usize = 256;

#[cfg_attr(test, allow(dead_code))]
struct ClientInfo {
    pid: u32,
    tid: u32,
    focused: bool,
    editable: bool,
}

#[derive(Default)]
struct ServerState {
    clients: HashMap<u64, ClientInfo>,
    focused_session: Option<u64>,
    latest_caret: Option<(u64, RECT, Instant)>,
}

struct StopSignal {
    event: isize,
}

impl StopSignal {
    fn new() -> Option<Self> {
        let ev = unsafe { CreateEventW(None, true, false, None) }.ok()?;
        Some(Self { event: ev.0 as isize })
    }

    fn raw(&self) -> HANDLE {
        HANDLE(self.event as *mut _)
    }

    fn signal(&self) {
        if self.event != 0 {
            unsafe {
                let _ = SetEvent(self.raw());
            }
        }
    }
}

impl Drop for StopSignal {
    fn drop(&mut self) {
        if self.event != 0 {
            unsafe {
                let _ = CloseHandle(self.raw());
            }
        }
    }
}

struct RunningServer {
    handle: Option<std::thread::JoinHandle<()>>,
    stop: Arc<StopSignal>,
}

static STATE: OnceLock<Mutex<ServerState>> = OnceLock::new();
static RUNNING: AtomicBool = AtomicBool::new(false);
static STOPPING: AtomicBool = AtomicBool::new(false);
static NEXT_SESSION_ID: AtomicU64 = AtomicU64::new(1);
static SERVER_SLOT: OnceLock<Mutex<Option<RunningServer>>> = OnceLock::new();
static CLIENT_COUNT: OnceLock<(Mutex<usize>, Condvar)> = OnceLock::new();

fn shared() -> &'static Mutex<ServerState> {
    STATE.get_or_init(Default::default)
}

fn server_slot() -> &'static Mutex<Option<RunningServer>> {
    SERVER_SLOT.get_or_init(|| Mutex::new(None))
}

fn client_counter() -> &'static (Mutex<usize>, Condvar) {
    CLIENT_COUNT.get_or_init(|| (Mutex::new(0), Condvar::new()))
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

struct ClientGuard;

impl ClientGuard {
    fn acquire() -> Self {
        let (mu, _) = client_counter();
        *lock(mu) += 1;
        Self
    }
}

impl Drop for ClientGuard {
    fn drop(&mut self) {
        let (mu, cv) = client_counter();
        let mut count = lock(mu);
        *count = count.saturating_sub(1);
        if *count == 0 {
            cv.notify_all();
        }
    }
}

struct WinEvent(isize);

impl WinEvent {
    fn new_manual_reset() -> io::Result<Self> {
        let ev = unsafe { CreateEventW(None, true, false, None) }
            .map_err(|e| io::Error::from_raw_os_error(e.code().0))?;
        Ok(Self(ev.0 as isize))
    }

    fn raw(&self) -> HANDLE {
        HANDLE(self.0 as *mut _)
    }
}

impl Drop for WinEvent {
    fn drop(&mut self) {
        if self.0 != 0 {
            unsafe {
                let _ = CloseHandle(self.raw());
            }
        }
    }
}

pub fn sync_settings() {
    let enabled = state::settings().ime_enabled;
    if enabled {
        start();
    } else {
        shutdown();
    }
}

pub fn start() {
    let base_name = pipe_name_for_session(current_windows_session_id());
    start_with_pipe_name(base_name);
}

pub(crate) fn start_with_pipe_name(base_name: String) {
    let mut slot = lock(server_slot());
    if slot.is_some() && RUNNING.load(Ordering::Acquire) {
        return;
    }
    if let Some(mut prev) = slot.take() {
        prev.stop.signal();
        if let Some(h) = prev.handle.take() {
            let _ = h.join();
        }
    }
    wait_for_clients_zero();
    let Some(stop_sig) = StopSignal::new() else {
        return;
    };
    let stop = Arc::new(stop_sig);
    let thread_stop = Arc::clone(&stop);
    STOPPING.store(false, Ordering::Release);
    RUNNING.store(true, Ordering::Release);
    if let Ok(h) = std::thread::Builder::new()
        .name("vimek-ime-pipe".into())
        .spawn(move || accept_loop(base_name, thread_stop))
    {
        *slot = Some(RunningServer {
            handle: Some(h),
            stop,
        });
    } else {
        RUNNING.store(false, Ordering::Release);
    }
}

pub fn shutdown() {
    let prev = {
        let mut slot = lock(server_slot());
        STOPPING.store(true, Ordering::Release);
        if let Some(srv) = slot.as_ref() {
            srv.stop.signal();
        }
        slot.take()
    };
    if let Some(mut srv) = prev {
        if let Some(h) = srv.handle.take() {
            let _ = h.join();
        }
    }
    wait_for_clients_zero();
    RUNNING.store(false, Ordering::Release);
    let mut s = lock(shared());
    s.clients.clear();
    s.focused_session = None;
    s.latest_caret = None;
}

fn wait_for_clients_zero() {
    let (mu, cv) = client_counter();
    let mut count = lock(mu);
    while *count > 0 {
        count = cv.wait(count).unwrap_or_else(|e| e.into_inner());
    }
}

pub fn connected_count() -> usize {
    lock(shared()).clients.len()
}

#[cfg_attr(test, allow(dead_code))]
pub fn has_active_session() -> bool {
    let s = lock(shared());
    s.focused_session.is_some() || !s.clients.is_empty()
}

#[cfg_attr(test, allow(dead_code))]
pub fn is_foreground_claimed(pid: u32, tid: u32) -> bool {
    if !state::settings().ime_enabled || !RUNNING.load(Ordering::Acquire) || pid == 0 {
        return false;
    }
    let s = lock(shared());
    s.clients
        .values()
        .any(|c| c.pid == pid && (tid == 0 || c.tid == tid) && c.focused && c.editable)
}

pub fn latest_caret() -> Option<RECT> {
    let s = lock(shared());
    s.latest_caret.and_then(|(sid, rc, _)| {
        if s.focused_session.is_none_or(|f| f == sid) {
            Some(rc)
        } else {
            None
        }
    })
}

fn current_windows_session_id() -> u32 {
    let mut sid = 0u32;
    let pid = unsafe { GetCurrentProcessId() };
    unsafe {
        let _ = ProcessIdToSessionId(pid, &mut sid);
    }
    sid
}

fn random_token_hex() -> Option<String> {
    let mut bytes = [0u8; 16];
    let ok = unsafe { BCryptGenRandom(None, &mut bytes, BCRYPT_USE_SYSTEM_PREFERRED_RNG).is_ok() };
    if !ok {
        return None;
    }
    let mut s = String::with_capacity(32);
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(&mut s, "{b:02x}");
    }
    Some(s)
}

fn wait_overlapped(
    pipe: HANDLE,
    ov: &mut OVERLAPPED,
    io_event: HANDLE,
    stop_event: HANDLE,
    timeout_ms: u32,
) -> io::Result<usize> {
    let handles = [io_event, stop_event];
    let w = unsafe { WaitForMultipleObjects(&handles, false, timeout_ms) };
    if w == WAIT_OBJECT_0 {
        let mut transferred = 0u32;
        unsafe { GetOverlappedResult(pipe, ov, &mut transferred, false) }
            .map_err(|e| io::Error::from_raw_os_error(e.code().0))?;
        return Ok(transferred as usize);
    }
    unsafe {
        let _ = CancelIoEx(pipe, Some(ov));
        let mut transferred = 0u32;
        let _ = GetOverlappedResult(pipe, ov, &mut transferred, true);
    }
    if w == WAIT_TIMEOUT {
        Err(io::Error::new(io::ErrorKind::TimedOut, "pipe timeout"))
    } else {
        Err(io::Error::new(io::ErrorKind::ConnectionAborted, "pipe aborted"))
    }
}

fn overlapped_connect(
    pipe: HANDLE,
    io_event: HANDLE,
    stop_event: HANDLE,
    timeout_ms: u32,
) -> io::Result<()> {
    unsafe {
        let _ = ResetEvent(io_event);
    }
    let mut ov = OVERLAPPED {
        hEvent: io_event,
        ..Default::default()
    };
    let res = unsafe { ConnectNamedPipe(pipe, Some(&mut ov)) };
    match res {
        Ok(()) => Ok(()),
        Err(e) if e.code() == ERROR_PIPE_CONNECTED.to_hresult() => Ok(()),
        Err(e) if e.code() == ERROR_IO_PENDING.to_hresult() => {
            wait_overlapped(pipe, &mut ov, io_event, stop_event, timeout_ms).map(|_| ())
        }
        Err(e) => Err(io::Error::from_raw_os_error(e.code().0)),
    }
}

struct PipeStream {
    handle: HANDLE,
    io_event: WinEvent,
    stop: Arc<StopSignal>,
    timeout_ms: u32,
    disconnect_on_drop: bool,
}

impl PipeStream {
    fn new(handle: HANDLE, stop: Arc<StopSignal>, timeout_ms: u32, disconnect_on_drop: bool) -> io::Result<Self> {
        Ok(Self {
            handle,
            io_event: WinEvent::new_manual_reset()?,
            stop,
            timeout_ms,
            disconnect_on_drop,
        })
    }
}

impl Drop for PipeStream {
    fn drop(&mut self) {
        if !self.handle.is_invalid() {
            unsafe {
                if self.disconnect_on_drop {
                    let _ = DisconnectNamedPipe(self.handle);
                }
                let _ = CloseHandle(self.handle);
            }
        }
    }
}

impl Read for PipeStream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if STOPPING.load(Ordering::Acquire) {
            return Err(io::Error::new(io::ErrorKind::ConnectionAborted, "server stopping"));
        }
        unsafe {
            let _ = ResetEvent(self.io_event.raw());
        }
        let mut ov = OVERLAPPED {
            hEvent: self.io_event.raw(),
            ..Default::default()
        };
        let res = unsafe { ReadFile(self.handle, Some(buf), None, Some(&mut ov)) };
        match res {
            Ok(()) => {
                let mut n = 0u32;
                unsafe { GetOverlappedResult(self.handle, &ov, &mut n, false) }
                    .map_err(|e| io::Error::from_raw_os_error(e.code().0))?;
                Ok(n as usize)
            }
            Err(e) if e.code() == ERROR_IO_PENDING.to_hresult() => {
                wait_overlapped(
                    self.handle,
                    &mut ov,
                    self.io_event.raw(),
                    self.stop.raw(),
                    self.timeout_ms,
                )
            }
            Err(e) if e.code() == ERROR_BROKEN_PIPE.to_hresult() => Ok(0),
            Err(e) => Err(io::Error::from_raw_os_error(e.code().0)),
        }
    }
}

impl Write for PipeStream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if STOPPING.load(Ordering::Acquire) {
            return Err(io::Error::new(io::ErrorKind::ConnectionAborted, "server stopping"));
        }
        unsafe {
            let _ = ResetEvent(self.io_event.raw());
        }
        let mut ov = OVERLAPPED {
            hEvent: self.io_event.raw(),
            ..Default::default()
        };
        let res = unsafe { WriteFile(self.handle, Some(buf), None, Some(&mut ov)) };
        match res {
            Ok(()) => {
                let mut n = 0u32;
                unsafe { GetOverlappedResult(self.handle, &ov, &mut n, false) }
                    .map_err(|e| io::Error::from_raw_os_error(e.code().0))?;
                Ok(n as usize)
            }
            Err(e) if e.code() == ERROR_IO_PENDING.to_hresult() => {
                wait_overlapped(
                    self.handle,
                    &mut ov,
                    self.io_event.raw(),
                    self.stop.raw(),
                    self.timeout_ms,
                )
            }
            Err(e) => Err(io::Error::from_raw_os_error(e.code().0)),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn current_user_sid_string() -> Option<String> {
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            return None;
        }
        let mut len = 0u32;
        let _ = GetTokenInformation(token, TokenUser, None, 0, &mut len);
        if len == 0 {
            let _ = CloseHandle(token);
            return None;
        }
        let mut buf = vec![0u8; len as usize];
        let ok = GetTokenInformation(
            token,
            TokenUser,
            Some(buf.as_mut_ptr() as *mut _),
            len,
            &mut len,
        )
        .is_ok();
        let _ = CloseHandle(token);
        if !ok {
            return None;
        }
        let user = &*(buf.as_ptr() as *const TOKEN_USER);
        let mut sid_w = PWSTR::null();
        if ConvertSidToStringSidW(user.User.Sid, &mut sid_w).is_err() || sid_w.is_null() {
            return None;
        }
        let mut n = 0usize;
        while *sid_w.0.add(n) != 0 {
            n += 1;
        }
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(sid_w.0, n));
        let _ = LocalFree(Some(HLOCAL(sid_w.0 as *mut _)));
        Some(s)
    }
}

/// Grants `FILE_GENERIC_READ | FILE_WRITE_DATA | FILE_WRITE_EA | FILE_WRITE_ATTRIBUTES` (`0x0012019b`)
/// while intentionally omitting `FILE_CREATE_PIPE_INSTANCE` (`0x0004`) so other processes cannot
/// spin up impersonating pipe instances.
fn build_pipe_sddl() -> String {
    match current_user_sid_string() {
        Some(user_sid) => format!(
            "D:(A;;GA;;;SY)(A;;GA;;;BA)(A;;0x0012019b;;;{user_sid})(A;;0x0012019b;;;AC)(A;;0x0012019b;;;S-1-15-2-2)S:(ML;;NW;;;LW)"
        ),
        None => "D:(A;;GA;;;SY)(A;;GA;;;BA)(A;;0x0012019b;;;IU)(A;;0x0012019b;;;AC)(A;;0x0012019b;;;S-1-15-2-2)S:(ML;;NW;;;LW)".to_string(),
    }
}

fn create_exclusive_pipe_instance(name: &str) -> Option<HANDLE> {
    let name_w: Vec<u16> = name.encode_utf16().chain([0]).collect();
    let sddl_w: Vec<u16> = build_pipe_sddl().encode_utf16().chain([0]).collect();
    let mut sd = PSECURITY_DESCRIPTOR::default();
    let has_sd = unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            PCWSTR(sddl_w.as_ptr()),
            SDDL_REVISION_1,
            &mut sd,
            None,
        )
        .is_ok()
    };
    if !has_sd || sd.0.is_null() {
        return None;
    }
    let sa = SECURITY_ATTRIBUTES {
        nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: sd.0,
        bInheritHandle: false.into(),
    };
    let handle = unsafe {
        CreateNamedPipeW(
            PCWSTR(name_w.as_ptr()),
            PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE | FILE_FLAG_OVERLAPPED,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            1,
            64 * 1024,
            64 * 1024,
            0,
            Some(&sa),
        )
    };
    unsafe {
        let _ = LocalFree(Some(HLOCAL(sd.0)));
    }
    if handle.is_invalid() {
        None
    } else {
        Some(handle)
    }
}

fn accept_loop(base_name: String, stop: Arc<StopSignal>) {
    let mut disc: Option<PipeStream> = None;

    while !STOPPING.load(Ordering::Acquire) {
        let stream = match disc.as_mut() {
            Some(s) => s,
            None => {
                let Some(h) = create_exclusive_pipe_instance(&base_name) else {
                    if stop_wait(&stop, Duration::from_millis(200)) {
                        break;
                    }
                    continue;
                };
                match PipeStream::new(h, Arc::clone(&stop), DISCOVERY_IO_TIMEOUT_MS, true) {
                    Ok(s) => {
                        disc = Some(s);
                        disc.as_mut().unwrap()
                    }
                    Err(_) => {
                        unsafe {
                            let _ = CloseHandle(h);
                        }
                        break;
                    }
                }
            }
        };

        if overlapped_connect(stream.handle, stream.io_event.raw(), stop.raw(), INFINITE).is_err() {
            disc = None;
            continue;
        }
        if STOPPING.load(Ordering::Acquire) {
            unsafe {
                let _ = DisconnectNamedPipe(stream.handle);
            }
            break;
        }

        if let Some(tok) = random_token_hex() {
            if *lock(&client_counter().0) < MAX_ACTIVE_CLIENTS {
                let client_pipe_name = format!("{base_name}.{tok}");
                if let Some(client_h) = create_exclusive_pipe_instance(&client_pipe_name) {
                    let raw_handle = client_h.0 as isize;
                    let client_stop = Arc::clone(&stop);
                    let client_guard = ClientGuard::acquire();
                    match std::thread::Builder::new()
                        .name("vimek-ime-client".into())
                        .spawn(move || handle_client(raw_handle, client_stop, client_guard))
                    {
                        Ok(_) => {
                            if stream.write_all(tok.as_bytes()).is_ok() {
                                // Wait briefly for the client to finish reading the token and close its
                                // discovery handle so DisconnectNamedPipe cannot discard unread bytes.
                                let mut drain = [0u8; 1];
                                let _ = stream.read(&mut drain);
                            }
                        }
                        Err(_) => {
                            unsafe {
                                let _ = CloseHandle(client_h);
                            }
                        }
                    }
                }
            }
        }

        unsafe {
            let _ = DisconnectNamedPipe(stream.handle);
        }
    }

    drop(disc);
    RUNNING.store(false, Ordering::Release);
}

fn stop_wait(stop: &StopSignal, dur: Duration) -> bool {
    let h = stop.raw();
    let res = unsafe {
        windows::Win32::System::Threading::WaitForSingleObject(h, dur.as_millis() as u32)
    };
    res == WAIT_OBJECT_0 || STOPPING.load(Ordering::Acquire)
}

fn handle_client(raw_handle: isize, stop: Arc<StopSignal>, _guard: ClientGuard) {
    let handle = HANDLE(raw_handle as *mut _);
    let Ok(mut stream) = PipeStream::new(handle, Arc::clone(&stop), INFINITE, true) else {
        unsafe {
            let _ = CloseHandle(handle);
        }
        return;
    };

    if overlapped_connect(
        stream.handle,
        stream.io_event.raw(),
        stop.raw(),
        CLIENT_CONNECT_TIMEOUT_MS,
    )
    .is_err()
    {
        return;
    }

    let mut real_pid = 0u32;
    if unsafe { GetNamedPipeClientProcessId(stream.handle, &mut real_pid) }.is_err() || real_pid == 0 {
        return;
    }

    let mut session_id = 0u64;
    let mut session: Option<ImeSession> = None;
    let mut settings_ver = 0u64;

    loop {
        if STOPPING.load(Ordering::Acquire) {
            break;
        }
        let Ok(frame) = read_frame(&mut stream) else {
            break;
        };
        if STOPPING.load(Ordering::Acquire) {
            break;
        }
        let Ok(req) = decode_request(&frame) else {
            break;
        };
        let current_ver = state::version();
        if current_ver != settings_ver {
            let s = state::settings().clone();
            if let Some(sess) = session.as_mut() {
                sess.sync_settings(s);
            }
            settings_ver = current_ver;
        }

        let resp = match req {
            ImeRequest::Hello {
                pid: _,
                tid,
                exe_name,
                arch_bits: _,
            } => {
                if session_id == 0 {
                    session_id = NEXT_SESSION_ID.fetch_add(1, Ordering::Relaxed);
                }
                let s = state::settings().clone();
                settings_ver = state::version();
                let ime_enabled = s.ime_enabled;
                let underline_preedit = s.ime_underline;
                session = Some(ImeSession::new(s, exe_name.to_ascii_lowercase()));
                if ime_enabled {
                    let mut st = lock(shared());
                    st.clients.insert(
                        session_id,
                        ClientInfo {
                            pid: real_pid,
                            tid,
                            focused: false,
                            editable: false,
                        },
                    );
                }
                ImeResponse::HelloAck {
                    session_id,
                    ime_enabled,
                    underline_preedit,
                }
            }
            ImeRequest::Focus {
                session_id: req_sid,
                pid: _,
                tid,
                hwnd,
                focused,
                editable,
                password: _,
                caret,
            } => {
                if session_id != 0 && req_sid == session_id {
                    if let Some(sess) = session.as_mut() {
                        sess.focus_changed(hwnd, focused, caret);
                    }
                    update_focus_caret(session_id, tid, focused, editable, caret);
                }
                ImeResponse::Ack
            }
            ImeRequest::Caret {
                session_id: req_sid,
                pid: _,
                tid: _,
                caret,
            } => {
                if session_id != 0 && req_sid == session_id {
                    if let Some(sess) = session.as_mut() {
                        sess.set_caret(caret);
                    }
                    if let Some(r) = caret.filter(|r| r.is_valid()) {
                        let wr = to_win_rect(r);
                        let should_move = {
                            let mut st = lock(shared());
                            let is_focused = st.clients.get(&session_id).is_some_and(|c| c.focused)
                                && st.focused_session.is_none_or(|f| f == session_id);
                            if is_focused {
                                st.latest_caret = Some((session_id, wr, Instant::now()));
                                true
                            } else {
                                false
                            }
                        };
                        if should_move {
                            crate::suggest::update_caret(wr);
                        }
                    }
                }
                ImeResponse::Ack
            }
            ImeRequest::TestKey {
                session_id: req_sid,
                pid: _,
                tid,
                hwnd,
                vk,
                scan: _,
                flags,
                repeat,
                editable,
                password,
                caret,
            } => {
                if session_id == 0 || req_sid != session_id {
                    ImeResponse::TestResult(TestAction::Pass)
                } else {
                    update_caret_cache(session_id, tid, editable, caret);
                    let action = session.as_mut().map_or(TestAction::Pass, |sess| {
                        sess.test_key(hwnd, vk, flags, repeat, editable, password, caret)
                    });
                    ImeResponse::TestResult(action)
                }
            }
            ImeRequest::KeyDown {
                session_id: req_sid,
                pid: _,
                tid,
                hwnd,
                vk,
                scan: _,
                flags,
                repeat,
                editable,
                password,
                caret,
            } => {
                if session_id == 0 || req_sid != session_id {
                    ImeResponse::KeyResult(KeyAction::Pass)
                } else {
                    update_caret_cache(session_id, tid, editable, caret);
                    let action = session.as_mut().map_or(KeyAction::Pass, |sess| {
                        sess.key_down(hwnd, vk, flags, repeat, editable, password, caret)
                    });
                    ImeResponse::KeyResult(action)
                }
            }
            ImeRequest::CompositionTerminated { session_id: req_sid } => {
                if session_id != 0 && req_sid == session_id {
                    if let Some(sess) = session.as_mut() {
                        sess.composition_terminated();
                    }
                }
                ImeResponse::Ack
            }
            ImeRequest::Reset { session_id: req_sid } => {
                if session_id != 0 && req_sid == session_id {
                    if let Some(sess) = session.as_mut() {
                        sess.reset();
                    }
                }
                ImeResponse::Ack
            }
        };

        let Ok(resp_bytes) = encode_response(&resp) else {
            break;
        };
        if write_frame(&mut stream, &resp_bytes).is_err() {
            break;
        }
    }

    if session_id != 0 {
        let was_focused = {
            let mut st = lock(shared());
            st.clients.remove(&session_id);
            let was_focused = st.focused_session == Some(session_id);
            if was_focused {
                st.focused_session = None;
            }
            if st.latest_caret.is_some_and(|(sid, _, _)| sid == session_id) {
                st.latest_caret = None;
            }
            was_focused
        };
        if was_focused {
            crate::suggest::hide();
        }
    }
}

fn update_focus_caret(
    sid: u64,
    tid: u32,
    focused: bool,
    editable: bool,
    caret: Option<ScreenRect>,
) {
    let mut st = lock(shared());
    if let Some(c) = st.clients.get_mut(&sid) {
        if tid != 0 {
            c.tid = tid;
        }
        c.focused = focused;
        c.editable = editable;
    }
    if focused {
        st.focused_session = Some(sid);
        if let Some(r) = caret.filter(|r| r.is_valid()) {
            st.latest_caret = Some((sid, to_win_rect(r), Instant::now()));
        }
    } else if st.focused_session == Some(sid) {
        st.focused_session = None;
        if st.latest_caret.is_some_and(|(csid, _, _)| csid == sid) {
            st.latest_caret = None;
        }
    }
}

fn update_caret_cache(sid: u64, tid: u32, editable: bool, caret: Option<ScreenRect>) {
    let mut st = lock(shared());
    if let Some(c) = st.clients.get_mut(&sid) {
        if tid != 0 {
            c.tid = tid;
        }
        c.focused = true;
        c.editable = editable;
    }
    st.focused_session = Some(sid);
    if let Some(r) = caret.filter(|r| r.is_valid()) {
        st.latest_caret = Some((sid, to_win_rect(r), Instant::now()));
    }
}

fn to_win_rect(r: ScreenRect) -> RECT {
    RECT {
        left: r.left,
        top: r.top,
        right: r.right,
        bottom: r.bottom,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicU32;
    use vimek_ime_proto::{decode_response, encode_request};
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_GENERIC_READ, FILE_SHARE_NONE,
        FILE_WRITE_ATTRIBUTES, FILE_WRITE_DATA, OPEN_EXISTING, SECURITY_IDENTIFICATION,
        SECURITY_SQOS_PRESENT,
    };
    use windows::Win32::System::Pipes::{
        CreateNamedPipeW, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE,
        PIPE_WAIT,
    };

    static TEST_PIPE_COUNTER: AtomicU32 = AtomicU32::new(1);

    struct ServerTestGuard {
        prev_settings: crate::settings::Settings,
    }

    impl ServerTestGuard {
        fn enter(pipe_name: &str) -> Self {
            let prev_settings = state::settings().clone();
            shutdown();
            state::update(|s| s.ime_enabled = true);
            start_with_pipe_name(pipe_name.to_string());
            Self { prev_settings }
        }
    }

    impl Drop for ServerTestGuard {
        fn drop(&mut self) {
            shutdown();
            let prev = self.prev_settings.clone();
            state::update(|s| *s = prev);
        }
    }

    fn connect_test_pipe(name: &str, access: u32) -> HANDLE {
        let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            match unsafe {
                CreateFileW(
                    PCWSTR(wide.as_ptr()),
                    access,
                    FILE_SHARE_NONE,
                    None,
                    OPEN_EXISTING,
                    FILE_ATTRIBUTE_NORMAL | SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION,
                    None,
                )
            } {
                Ok(h) if !h.is_invalid() => return h,
                _ if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(10)),
                Err(e) => panic!("failed to connect test pipe {name}: {e}"),
                Ok(_) => panic!("invalid handle returned for {name}"),
            }
        }
    }

    struct SyncPipe(HANDLE);

    impl Drop for SyncPipe {
        fn drop(&mut self) {
            if !self.0.is_invalid() {
                unsafe {
                    let _ = CloseHandle(self.0);
                }
            }
        }
    }

    impl Read for SyncPipe {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let mut n = 0u32;
            unsafe { ReadFile(self.0, Some(buf), Some(&mut n), None) }
                .map_err(|e| io::Error::from_raw_os_error(e.code().0))?;
            Ok(n as usize)
        }
    }

    impl Write for SyncPipe {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            let mut n = 0u32;
            unsafe { WriteFile(self.0, Some(buf), Some(&mut n), None) }
                .map_err(|e| io::Error::from_raw_os_error(e.code().0))?;
            Ok(n as usize)
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn discovery_pipe_enforces_exclusive_instance_real_pid_bound_session_and_clean_restart() {
        let _lock = lock(&crate::state::TEST_LOCK);
        let id = TEST_PIPE_COUNTER.fetch_add(1, Ordering::Relaxed);
        let pid = unsafe { GetCurrentProcessId() };
        let base = format!(r"\\.\pipe\VIMEK.IME.TEST.{pid}.{id}");
        let guard = ServerTestGuard::enter(&base);

        let exact_access = (FILE_GENERIC_READ | FILE_WRITE_DATA | FILE_WRITE_ATTRIBUTES).0;
        let disc = SyncPipe(connect_test_pipe(&base, exact_access));

        // While the server holds the discovery pipe, a second server instance must be rejected.
        assert!(create_exclusive_pipe_instance(&base).is_none());
        let wide: Vec<u16> = base.encode_utf16().chain([0]).collect();
        let rogue_second = unsafe {
            CreateNamedPipeW(
                PCWSTR(wide.as_ptr()),
                PIPE_ACCESS_DUPLEX,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                1,
                4096,
                4096,
                0,
                None,
            )
        };
        if !rogue_second.is_invalid() {
            let _ = unsafe { CloseHandle(rogue_second) };
            panic!("creating a second instance of discovery pipe must fail");
        }

        let mut tok = [0u8; 32];
        let mut read = 0usize;
        let mut disc = disc;
        while read < tok.len() {
            let n = disc.read(&mut tok[read..]).expect("read discovery token");
            assert!(n > 0);
            read += n;
        }
        assert!(tok.iter().all(|b| b.is_ascii_hexdigit()));
        let tok_str = std::str::from_utf8(&tok).unwrap();
        drop(disc);

        let session_pipe = format!("{base}.{tok_str}");
        let mut client = SyncPipe(connect_test_pipe(&session_pipe, exact_access));

        // Forge pid = 999_999 in Hello; server must record real_pid via GetNamedPipeClientProcessId.
        let hello = encode_request(&ImeRequest::Hello {
            pid: 999_999,
            tid: 4242,
            exe_name: "notepad.exe".into(),
            arch_bits: 64,
        })
        .unwrap();
        write_frame(&mut client, &hello).unwrap();
        let ack_bytes = read_frame(&mut client).unwrap();
        let ImeResponse::HelloAck {
            session_id,
            ime_enabled,
            ..
        } = decode_response(&ack_bytes).unwrap()
        else {
            panic!("expected HelloAck");
        };
        assert_ne!(session_id, 0);
        assert!(ime_enabled);

        assert!(!is_foreground_claimed(999_999, 4242));
        assert!(!is_foreground_claimed(pid, 4242));

        // Spoofing another session_id must NOT claim focus.
        let bad_focus = encode_request(&ImeRequest::Focus {
            session_id: session_id + 123,
            pid,
            tid: 4242,
            hwnd: 100,
            focused: true,
            editable: true,
            password: false,
            caret: None,
        })
        .unwrap();
        write_frame(&mut client, &bad_focus).unwrap();
        assert_eq!(decode_response(&read_frame(&mut client).unwrap()).unwrap(), ImeResponse::Ack);
        assert!(!is_foreground_claimed(pid, 4242));

        // Focused + non-editable context must NOT claim foreground (M3).
        let ro_focus = encode_request(&ImeRequest::Focus {
            session_id,
            pid,
            tid: 4242,
            hwnd: 100,
            focused: true,
            editable: false,
            password: false,
            caret: None,
        })
        .unwrap();
        write_frame(&mut client, &ro_focus).unwrap();
        assert_eq!(decode_response(&read_frame(&mut client).unwrap()).unwrap(), ImeResponse::Ack);
        assert!(!is_foreground_claimed(pid, 4242));

        // Focused + editable context with matching session_id DOES claim foreground.
        let edit_focus = encode_request(&ImeRequest::Focus {
            session_id,
            pid,
            tid: 4242,
            hwnd: 100,
            focused: true,
            editable: true,
            password: false,
            caret: None,
        })
        .unwrap();
        write_frame(&mut client, &edit_focus).unwrap();
        assert_eq!(decode_response(&read_frame(&mut client).unwrap()).unwrap(), ImeResponse::Ack);
        assert!(is_foreground_claimed(pid, 4242));

        // Shutting down while client thread is idle in ReadFile must finish cleanly and quickly.
        let started = Instant::now();
        shutdown();
        assert!(started.elapsed() < Duration::from_secs(2));
        assert_eq!(connected_count(), 0);
        assert!(!is_foreground_claimed(pid, 4242));

        // Restarting after shutdown must leave zero orphan clients.
        let base2 = format!(r"\\.\pipe\VIMEK.IME.TEST.{pid}.{}", id + 1000);
        start_with_pipe_name(base2);
        assert_eq!(connected_count(), 0);
        drop(guard);
    }
}
