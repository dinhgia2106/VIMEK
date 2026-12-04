//! Per-user Unix domain socket server inside resident `VIMEK.app` serving `VIMEK-IME.app`
//! (`InputMethodKit`) sessions using `vimek-ime-proto`.

use crate::ime::session::ImeSession;
use crate::state;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;
use vimek_ime_proto::{ImeRequest, ImeResponse, ScreenRect};

#[cfg(unix)]
use std::io;
#[cfg(unix)]
use std::os::unix::net::{UnixListener, UnixStream};
#[cfg(unix)]
use std::path::PathBuf;
#[cfg(unix)]
use std::time::Duration;
#[cfg(unix)]
use vimek_ime_proto::{decode_request, encode_response, read_frame, write_frame};

struct ClientInfo {
    pid: u32,
    focused: bool,
    editable: bool,
}

#[derive(Default)]
struct ServerState {
    clients: HashMap<u64, ClientInfo>,
    focused_session: Option<u64>,
    latest_caret: Option<(u64, ScreenRect, Instant)>,
}

static STATE: OnceLock<Mutex<ServerState>> = OnceLock::new();
static RUNNING: AtomicBool = AtomicBool::new(false);
static STOPPING: AtomicBool = AtomicBool::new(false);
static SERVER_GEN: AtomicU64 = AtomicU64::new(0);
static NEXT_SESSION_ID: AtomicU64 = AtomicU64::new(1);
#[cfg(unix)]
static ACCEPT_THREAD: OnceLock<Mutex<Option<std::thread::JoinHandle<()>>>> = OnceLock::new();

fn shared() -> &'static Mutex<ServerState> {
    STATE.get_or_init(Default::default)
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn sync_settings() {
    if state::settings().ime_enabled {
        start();
    } else {
        shutdown();
    }
}

pub fn start() {
    #[cfg(unix)]
    {
        let mut handle_slot = lock(ACCEPT_THREAD.get_or_init(|| Mutex::new(None)));
        if RUNNING.load(Ordering::Acquire) && handle_slot.is_some() {
            return;
        }
        // Wait for any exiting previous accept loop before rebinding the socket.
        if let Some(prev) = handle_slot.take() {
            let _ = prev.join();
        }
        let generation = SERVER_GEN.fetch_add(1, Ordering::AcqRel) + 1;
        STOPPING.store(false, Ordering::Release);
        RUNNING.store(true, Ordering::Release);
        let path = vimek_macos_ime::default_socket_path();
        match std::thread::Builder::new()
            .name("vimek-imk-server".into())
            .spawn(move || accept_loop(path, generation))
        {
            Ok(h) => *handle_slot = Some(h),
            Err(_) => RUNNING.store(false, Ordering::Release),
        }
    }
}

pub fn shutdown() {
    SERVER_GEN.fetch_add(1, Ordering::AcqRel);
    STOPPING.store(true, Ordering::Release);
    RUNNING.store(false, Ordering::Release);
    #[cfg(unix)]
    {
        if let Some(slot) = ACCEPT_THREAD.get() {
            if let Some(handle) = lock(slot).take() {
                let _ = handle.join();
            }
        }
        let _ = std::fs::remove_file(vimek_macos_ime::default_socket_path());
    }
    let mut s = lock(shared());
    s.clients.clear();
    s.focused_session = None;
    s.latest_caret = None;
}

pub fn connected_count() -> usize {
    lock(shared()).clients.len()
}

pub fn is_foreground_claimed(pid: u32) -> bool {
    if !state::settings().ime_enabled || !RUNNING.load(Ordering::Acquire) || pid == 0 {
        return false;
    }
    let s = lock(shared());
    s.clients
        .values()
        .any(|c| c.pid == pid && c.focused && c.editable)
}

pub fn latest_caret() -> Option<ScreenRect> {
    let s = lock(shared());
    s.latest_caret.and_then(|(sid, rc, _)| {
        if s.focused_session.is_none_or(|f| f == sid) {
            Some(rc)
        } else {
            None
        }
    })
}

/// Processes a single decoded `ImeRequest` against an active session (shared by live Unix server
/// and cross-platform unit tests).
pub fn dispatch_request(
    req: ImeRequest,
    session_id: &mut u64,
    session: &mut Option<ImeSession>,
) -> ImeResponse {
    match req {
        ImeRequest::Hello { pid, exe_name, .. } => {
            let sid = NEXT_SESSION_ID.fetch_add(1, Ordering::Relaxed);
            *session_id = sid;
            let settings = state::settings().clone();
            let ime_enabled = settings.ime_enabled;
            let underline_preedit = settings.ime_underline && !settings.ai_only;
            *session = Some(ImeSession::new(settings, exe_name));
            lock(shared()).clients.insert(
                sid,
                ClientInfo {
                    pid,
                    focused: false,
                    editable: false,
                },
            );
            ImeResponse::HelloAck {
                session_id: sid,
                ime_enabled,
                underline_preedit,
            }
        }
        ImeRequest::Focus {
            session_id: req_sid,
            pid,
            hwnd,
            focused,
            editable,
            caret,
            ..
        } => {
            if let Some(sess) = session.as_mut() {
                sess.sync_settings(state::settings().clone());
                sess.focus_changed(hwnd, focused, caret);
            }
            let mut s = lock(shared());
            if let Some(info) = s.clients.get_mut(&req_sid) {
                info.pid = pid;
                info.focused = focused;
                info.editable = editable;
            }
            if focused {
                s.focused_session = Some(req_sid);
                if let Some(r) = caret.filter(|r| r.is_valid()) {
                    s.latest_caret = Some((req_sid, r, Instant::now()));
                }
            } else if s.focused_session == Some(req_sid) {
                s.focused_session = None;
            }
            drop(s);
            if focused {
                crate::suggest::update_live_caret(caret);
            }
            ImeResponse::Ack
        }
        ImeRequest::Caret {
            session_id: req_sid,
            caret,
            ..
        } => {
            if let Some(sess) = session.as_mut() {
                sess.set_caret(caret);
            }
            if let Some(r) = caret.filter(|r| r.is_valid()) {
                let mut s = lock(shared());
                s.latest_caret = Some((req_sid, r, Instant::now()));
                drop(s);
                crate::suggest::update_live_caret(Some(r));
            }
            ImeResponse::Ack
        }
        ImeRequest::TestKey {
            session_id: req_sid,
            pid,
            hwnd,
            vk,
            flags,
            repeat,
            editable,
            password,
            caret,
            ..
        } => {
            let settings = state::settings().clone();
            let action = if let Some(sess) = session.as_mut() {
                sess.sync_settings(settings);
                sess.test_key(hwnd, vk, flags, repeat, editable, password, caret)
            } else {
                vimek_ime_proto::TestAction::Pass
            };
            {
                let mut s = lock(shared());
                if let Some(info) = s.clients.get_mut(&req_sid) {
                    info.pid = pid;
                    info.focused = true;
                    info.editable = editable;
                }
                s.focused_session = Some(req_sid);
                if let Some(r) = caret.filter(|r| r.is_valid()) {
                    s.latest_caret = Some((req_sid, r, Instant::now()));
                }
            }
            ImeResponse::TestResult(action)
        }
        ImeRequest::KeyDown {
            session_id: req_sid,
            hwnd,
            vk,
            flags,
            repeat,
            editable,
            password,
            caret,
            ..
        } => {
            let settings = state::settings().clone();
            let action = if let Some(sess) = session.as_mut() {
                sess.sync_settings(settings);
                sess.key_down(hwnd, vk, flags, repeat, editable, password, caret)
            } else {
                vimek_ime_proto::KeyAction::Pass
            };
            if let Some(r) = caret.filter(|r| r.is_valid()) {
                let mut s = lock(shared());
                s.latest_caret = Some((req_sid, r, Instant::now()));
            }
            ImeResponse::KeyResult(action)
        }
        ImeRequest::CompositionTerminated { .. } => {
            if let Some(sess) = session.as_mut() {
                sess.composition_terminated();
            }
            ImeResponse::Ack
        }
        ImeRequest::Reset { .. } => {
            if let Some(sess) = session.as_mut() {
                sess.reset();
            }
            ImeResponse::Ack
        }
    }
}

pub fn cleanup_session(sid: u64) {
    if sid == 0 {
        return;
    }
    let mut s = lock(shared());
    s.clients.remove(&sid);
    if s.focused_session == Some(sid) {
        s.focused_session = None;
    }
    if s.latest_caret.is_some_and(|(id, _, _)| id == sid) {
        s.latest_caret = None;
    }
}

#[cfg(unix)]
fn accept_loop(path: PathBuf, generation: u64) {
    use std::os::unix::fs::PermissionsExt;
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
        let _ = std::fs::set_permissions(parent, std::fs::Permissions::from_mode(0o700));
    }
    let _ = std::fs::remove_file(&path);
    let Ok(listener) = UnixListener::bind(&path) else {
        if SERVER_GEN.load(Ordering::Acquire) == generation {
            RUNNING.store(false, Ordering::Release);
        }
        return;
    };
    let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    let _ = listener.set_nonblocking(true);

    while !STOPPING.load(Ordering::Acquire) && SERVER_GEN.load(Ordering::Acquire) == generation {
        match listener.accept() {
            Ok((stream, _)) => {
                // macOS/BSD inherits O_NONBLOCK from the listening socket; switch the accepted
                // stream back to blocking mode so read/write timeouts work properly.
                if stream.set_nonblocking(false).is_err() {
                    continue;
                }
                let _ = std::thread::Builder::new()
                    .name("vimek-imk-client".into())
                    .spawn(move || handle_client(stream, generation));
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(_) => {
                std::thread::sleep(Duration::from_millis(50));
            }
        }
    }
    if SERVER_GEN.load(Ordering::Acquire) == generation {
        let _ = std::fs::remove_file(&path);
        RUNNING.store(false, Ordering::Release);
    }
}

#[cfg(unix)]
fn handle_client(mut stream: UnixStream, generation: u64) {
    use std::os::unix::io::AsRawFd;
    #[cfg(target_os = "macos")]
    {
        let mut uid: libc::uid_t = u32::MAX;
        let mut gid: libc::gid_t = u32::MAX;
        let rc = unsafe { libc::getpeereid(stream.as_raw_fd(), &mut uid, &mut gid) };
        let my_uid = unsafe { libc::geteuid() };
        if rc != 0 || uid != my_uid {
            return;
        }
    }
    // Use bounded blocking timeouts once poll() indicates a frame has started arriving.
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));

    let mut session_id = 0u64;
    let mut session: Option<ImeSession> = None;
    let fd = stream.as_raw_fd();

    while !STOPPING.load(Ordering::Acquire) && SERVER_GEN.load(Ordering::Acquire) == generation {
        // Wait for readable data without starting a partial read so shutdown/idle checks
        // never split a frame across timeouts.
        let mut pfd = libc::pollfd {
            fd,
            events: libc::POLLIN,
            revents: 0,
        };
        let ready = unsafe { libc::poll(&mut pfd, 1, 250) };
        if ready == 0 {
            continue;
        }
        if ready < 0 {
            let err = io::Error::last_os_error();
            if err.kind() == io::ErrorKind::Interrupted {
                continue;
            }
            break;
        }
        if (pfd.revents & (libc::POLLERR | libc::POLLNVAL)) != 0 {
            break;
        }
        if (pfd.revents & libc::POLLIN) == 0 && (pfd.revents & libc::POLLHUP) != 0 {
            break;
        }

        let Ok(frame) = read_frame(&mut stream) else {
            break;
        };
        let Ok(req) = decode_request(&frame) else {
            break;
        };
        let resp = dispatch_request(req, &mut session_id, &mut session);
        let Ok(payload) = encode_response(&resp) else {
            break;
        };
        if write_frame(&mut stream, &payload).is_err() {
            break;
        }
    }
    cleanup_session(session_id);
}

