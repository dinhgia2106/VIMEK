//! Opt-in anonymous typing statistics on Windows (`docs/data-sharing.md`).
//!
//! The hook thread feeds keys to a [`Collector`] behind a mutex (a few string operations per key,
//! never any I/O). A worker thread checks whether the focused field is a password field, saves the
//! counts encrypted with DPAPI, and sends a batch once a day over WinHTTP. The settings window uses
//! the same storage to show the next batch and to ask the server to forget this install.

use crate::settings::Settings;
use crate::state;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use vimek_insights::{BatchSettings, Category, Collector, Header, Input, MAX_PENDING_DAYS, SEND_INTERVAL_HOURS, TERMS_VERSION};

/// The collection server (`VIMEK_INSIGHTS_URL` overrides it for testing).
pub const DEFAULT_URL: &str = "https://msnbmxzqrdvkyjaoadlc.supabase.co/functions/v1";
/// The privacy policy linked from the consent question and the settings.
pub const PRIVACY_URL: &str = "https://dinhgia2106.github.io/VIMEK/privacy.html";

const SAVE_EVERY: Duration = Duration::from_secs(5 * 60);
const RETRY_SECS: u64 = 3600;

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

// ---------------------------------------------------------------- storage

fn dir() -> PathBuf {
    if let Some(d) = std::env::var_os("VIMEK_INSIGHTS_DIR") {
        return PathBuf::from(d);
    }
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    base.join("VIMEK").join("insights")
}

fn pending_path() -> PathBuf {
    dir().join("pending.bin")
}

fn identity_path() -> PathBuf {
    dir().join("identity.bin")
}

/// Encrypts for the current Windows user (DPAPI).
fn protect(data: &[u8]) -> Option<Vec<u8>> {
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Cryptography::{CryptProtectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB};
    unsafe {
        let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
        let mut out = CRYPT_INTEGER_BLOB::default();
        CryptProtectData(&input, windows::core::w!("VIMEK"), None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out).ok()?;
        let bytes = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(Some(HLOCAL(out.pbData as *mut _)));
        Some(bytes)
    }
}

fn unprotect(data: &[u8]) -> Option<Vec<u8>> {
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Cryptography::{CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB};
    unsafe {
        let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
        let mut out = CRYPT_INTEGER_BLOB::default();
        CryptUnprotectData(&input, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out).ok()?;
        let bytes = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(Some(HLOCAL(out.pbData as *mut _)));
        Some(bytes)
    }
}

fn read_protected<T: for<'a> Deserialize<'a>>(path: &PathBuf) -> Option<T> {
    let data = unprotect(&std::fs::read(path).ok()?)?;
    serde_json::from_slice(&data).ok()
}

fn write_protected<T: Serialize>(path: &PathBuf, value: &T) -> bool {
    let Ok(json) = serde_json::to_vec(value) else { return false };
    let Some(data) = protect(&json) else { return false };
    if std::fs::create_dir_all(dir()).is_err() {
        return false;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, data).is_ok() && std::fs::rename(&tmp, path).is_ok()
}

/// The install's random identity. It says nothing about the person.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Identity {
    pub install_id: String,
    pub token: String,
}

impl Identity {
    fn generate() -> Option<Identity> {
        let mut bytes = [0u8; 48];
        random(&mut bytes)?;
        let mut id = [0u8; 16];
        id.copy_from_slice(&bytes[..16]);
        id[6] = (id[6] & 0x0F) | 0x40; // version 4
        id[8] = (id[8] & 0x3F) | 0x80; // RFC 4122 variant
        let hex: String = id.iter().map(|b| format!("{b:02x}")).collect();
        let install_id = format!("{}-{}-{}-{}-{}", &hex[..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..]);
        Some(Identity { install_id, token: base64url(&bytes[16..]) })
    }

    pub fn load() -> Option<Identity> {
        read_protected(&identity_path())
    }

    fn load_or_create() -> Option<Identity> {
        if let Some(i) = Identity::load() {
            return Some(i);
        }
        let i = Identity::generate()?;
        write_protected(&identity_path(), &i).then_some(i)
    }
}

fn random(buf: &mut [u8]) -> Option<()> {
    use windows::Win32::Security::Cryptography::{BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG};
    unsafe { BCryptGenRandom(None, buf, BCRYPT_USE_SYSTEM_PREFERRED_RNG).is_ok().then_some(()) }
}

/// Base64url without padding (32 bytes give the 43 characters the server expects).
fn base64url(bytes: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let n = chunk.iter().enumerate().fold(0u32, |n, (i, b)| n | (u32::from(*b) << (16 - 8 * i)));
        for i in 0..=chunk.len() {
            out.push(A[(n >> (18 - 6 * i) & 63) as usize] as char);
        }
    }
    out
}

/// A batch waiting to be sent.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Outbox {
    /// The JSON body, exactly as it will be sent.
    body: String,
    /// When it was made (Unix seconds): a batch that could not be sent for 7 days is dropped.
    #[serde(default)]
    created: u64,
    /// Not before this time (Unix seconds).
    next_try: u64,
}

/// What `pending.bin` holds.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Pending {
    collector: Collector,
    outbox: Option<Outbox>,
}

fn load_pending() -> Option<Pending> {
    read_protected(&pending_path())
}

/// Deletes the pending counts (sharing turned off).
fn delete_pending() {
    let _ = std::fs::remove_file(pending_path());
}

/// Deletes everything stored for sharing on this computer.
pub fn delete_local() {
    delete_pending();
    let _ = std::fs::remove_file(identity_path());
}

// ---------------------------------------------------------------- collection (hook thread)

struct Inner {
    pending: Pending,
    dirty: bool,
    saved: Instant,
}

/// Held from a save's snapshot until its file is in place, and around every deletion of the file,
/// so an older snapshot never lands after a deletion. Taken before `inner`; never by the hook.
fn save_lock() -> MutexGuard<'static, ()> {
    static SAVE: Mutex<()> = Mutex::new(());
    SAVE.lock().unwrap_or_else(|e| e.into_inner())
}

fn cell() -> &'static Mutex<Option<Inner>> {
    static INNER: OnceLock<Mutex<Option<Inner>>> = OnceLock::new();
    INNER.get_or_init(|| Mutex::new(None))
}

/// The state, for the worker and the settings commands (may wait).
fn inner() -> MutexGuard<'static, Option<Inner>> {
    cell().lock().unwrap_or_else(|e| e.into_inner())
}

/// Collection is on (kept in step with `inner` by the worker), readable without locking.
static ACTIVE: AtomicBool = AtomicBool::new(false);
/// The hook found the state busy and skipped a key: the token on screen is no longer known.
static MISSED: AtomicBool = AtomicBool::new(false);
/// The last key the hook handled was counted (gates counters raised outside the hook).
static COLLECTING: AtomicBool = AtomicBool::new(false);

/// Runs `f` on the collector from the hook thread, never waiting: when the worker holds the state,
/// the key is skipped and the token being typed is dropped at the next key.
fn with(f: impl FnOnce(&mut Collector)) {
    if !ACTIVE.load(Ordering::Acquire) {
        return;
    }
    let mut guard = match cell().try_lock() {
        Ok(g) => g,
        Err(std::sync::TryLockError::Poisoned(e)) => e.into_inner(),
        Err(std::sync::TryLockError::WouldBlock) => {
            MISSED.store(true, Ordering::Release);
            return;
        }
    };
    if let Some(i) = guard.as_mut() {
        if MISSED.swap(false, Ordering::AcqRel) {
            i.pending.collector.discard();
        }
        f(&mut i.pending.collector);
        i.dirty = true;
    }
}

/// Whether nothing may be collected in `exe` (lowercase executable name) with these settings.
pub fn excluded(settings: &Settings, exe: &str) -> bool {
    settings.english_apps.iter().any(|a| a.eq_ignore_ascii_case(exe)) || vimek_insights::is_excluded(exe, &settings.sharing.excluded_apps)
}

pub fn category(exe: &str) -> Category {
    vimek_insights::categorize(exe)
}

/// Counts are being kept (sharing is on and the worker has started).
pub fn active() -> bool {
    ACTIVE.load(Ordering::Acquire)
}

pub fn set_collecting(on: bool) {
    COLLECTING.store(on, Ordering::Release);
}

pub fn key(category: Category, input: Input, backspaces: usize, text: &str) {
    with(|c| c.key(now_ms(), category, input, backspaces, text));
}

pub fn boundary() {
    with(Collector::boundary);
}

pub fn discard() {
    with(Collector::discard);
}

/// Whether `text` is exactly the token being counted.
pub fn current_is(text: &str) -> bool {
    let mut same = false;
    with(|c| same = c.current_is(text));
    same
}

/// The suggestion list appeared: counted only where the keys typed are counted.
pub fn suggestion_shown() {
    if COLLECTING.load(Ordering::Acquire) {
        with(Collector::suggestion_shown);
    }
}

pub fn suggestion_dismissed() {
    with(Collector::suggestion_dismissed);
}

pub fn suggestion_accepted(choice: &str, rank: u8) {
    with(|c| c.suggestion_accepted(choice, rank));
}

// ---------------------------------------------------------------- password fields

static FOCUS_SEQ: AtomicU64 = AtomicU64::new(1);
static CHECKED_SEQ: AtomicU64 = AtomicU64::new(0);
static PASSWORD: AtomicBool = AtomicBool::new(true);
/// Time for the application to finish moving the focus before the new field is checked.
const FOCUS_SETTLE: Duration = Duration::from_millis(150);

/// The focus may have moved (a focus event, a window change, a click, Tab, Enter, another
/// control): until the worker has checked the field, nothing typed is collected.
pub fn focus_moved() {
    FOCUS_SEQ.fetch_add(1, Ordering::AcqRel);
    if ACTIVE.load(Ordering::Acquire) {
        wake();
    }
}

/// The focused field was checked since the focus last moved, and it is not a password field.
pub fn focus_safe() -> bool {
    CHECKED_SEQ.load(Ordering::Acquire) == FOCUS_SEQ.load(Ordering::Acquire) && !PASSWORD.load(Ordering::Acquire)
}

/// Whether the focused field is (or may be) a password field: a classic `ES_PASSWORD` edit box,
/// or UI Automation says so or cannot tell.
unsafe fn focused_is_password(uia: Option<&windows::Win32::UI::Accessibility::IUIAutomation>) -> bool {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{GetWindowLongW, GWL_STYLE};
    let (focus, class) = crate::suggest::focused_control();
    if focus != 0 && crate::suggest::is_edit_class(&class) && GetWindowLongW(HWND(focus as *mut _), GWL_STYLE) & 0x20 != 0 {
        return true;
    }
    match uia {
        Some(u) => u.GetFocusedElement().and_then(|e| e.CurrentIsPassword()).map(|p| p.as_bool()).unwrap_or(true),
        None => true,
    }
}

// ---------------------------------------------------------------- worker

struct Signal {
    woken: bool,
    stop: bool,
    /// A deletion asked by the settings window: its request id.
    forget: Option<String>,
}

fn signal() -> &'static (Mutex<Signal>, Condvar) {
    static SIGNAL: OnceLock<(Mutex<Signal>, Condvar)> = OnceLock::new();
    SIGNAL.get_or_init(|| (Mutex::new(Signal { woken: false, stop: false, forget: None }), Condvar::new()))
}

fn wake() {
    let (m, cv) = signal();
    m.lock().unwrap_or_else(|e| e.into_inner()).woken = true;
    cv.notify_all();
}

/// Settings changed: sharing may have been turned on or off.
pub fn settings_changed() {
    wake();
}

static STARTED: AtomicBool = AtomicBool::new(false);

/// Starts the worker (once, in the resident process).
pub fn start() {
    if STARTED.swap(true, Ordering::AcqRel) {
        return;
    }
    let _ = std::thread::Builder::new().name("vimek-insights".into()).spawn(worker);
}

/// Saves the counts and stops the worker (the resident process is exiting).
pub fn shutdown() {
    {
        let (m, cv) = signal();
        m.lock().unwrap_or_else(|e| e.into_inner()).stop = true;
        cv.notify_all();
    }
    save(true);
}

/// Writes the pending counts now (the settings window wants to show them).
pub fn flush() {
    save(true);
}

/// Writes the pending counts when they changed (`force`) or every [`SAVE_EVERY`]. Only the JSON is
/// made under the lock; encryption and the file write happen after it is released.
fn save(force: bool) {
    let _save = save_lock();
    let json = {
        let mut guard = inner();
        let Some(i) = guard.as_mut() else { return };
        if !i.dirty || !(force || i.saved.elapsed() >= SAVE_EVERY) {
            return;
        }
        let Ok(json) = serde_json::to_vec(&i.pending) else { return };
        i.dirty = false;
        i.saved = Instant::now();
        json
    };
    let written = protect(&json).is_some_and(|data| {
        std::fs::create_dir_all(dir()).is_ok() && {
            let path = pending_path();
            let tmp = path.with_extension("tmp");
            std::fs::write(&tmp, data).is_ok() && std::fs::rename(&tmp, &path).is_ok()
        }
    });
    if !written {
        if let Some(i) = inner().as_mut() {
            i.dirty = true;
        }
    }
}

/// Turns collection on or off to match the settings.
fn sync_with_settings() {
    let effective = state::settings().sharing.effective();
    let _save = save_lock();
    let mut guard = inner();
    match (effective, guard.is_some()) {
        (true, false) => {
            let pending = load_pending().unwrap_or_else(|| Pending { collector: Collector::new(now()), outbox: None });
            *guard = Some(Inner { pending, dirty: false, saved: Instant::now() });
            ACTIVE.store(true, Ordering::Release);
        }
        (false, true) => {
            ACTIVE.store(false, Ordering::Release);
            *guard = None;
            drop(guard);
            delete_pending();
        }
        _ => {}
    }
}

fn header(settings: &Settings, identity: &Identity) -> Header {
    let name = |s: String| -> String { s.to_lowercase().chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').take(24).collect() };
    Header {
        install_id: identity.install_id.clone(),
        app_version: env!("CARGO_PKG_VERSION").into(),
        terms_version: TERMS_VERSION,
        settings: BatchSettings {
            method: name(format!("{:?}", settings.method)),
            charset: name(format!("{:?}", settings.charset)),
            modern_tone: settings.modern_tone,
            spell_check: settings.spell_check,
            quick_telex: settings.quick_telex,
            ai_suggest: settings.ai_suggest,
        },
    }
}

/// The JSON of the next batch: the one waiting to be sent, or the counts so far.
pub fn preview() -> Option<String> {
    let pending = load_pending()?;
    if let Some(o) = pending.outbox {
        return serde_json::from_str::<serde_json::Value>(&o.body).ok().and_then(|v| serde_json::to_string_pretty(&v).ok());
    }
    let settings = Settings::load();
    let identity = Identity::load().unwrap_or(Identity { install_id: "(tạo khi gửi lần đầu)".into(), token: String::new() });
    serde_json::to_string_pretty(&pending.collector.batch(&header(&settings, &identity), now())).ok()
}

/// Moves a due batch to the outbox and sends it. Runs on the worker thread only, so a send and a
/// deletion never overlap.
fn maybe_send() {
    let t = now();
    let due = |p: &Pending| p.outbox.is_none() && t >= p.collector.period_start() + SEND_INTERVAL_HOURS * 3600;
    let (is_due, empty) = match inner().as_ref() {
        Some(i) => (due(&i.pending), i.pending.collector.is_empty()),
        None => return,
    };
    let mut changed = false;
    if is_due {
        // Files and DPAPI before taking the lock the hook needs.
        let identity = if empty { None } else { Identity::load_or_create() };
        let settings = state::settings().clone();
        let mut guard = inner();
        let Some(i) = guard.as_mut() else { return };
        let p = &mut i.pending;
        if due(p) {
            if p.collector.is_empty() {
                p.collector.restart(t);
                changed = true;
            } else if let Some(identity) = &identity {
                let batch = p.collector.batch(&header(&settings, identity), t);
                if let Ok(body) = serde_json::to_string(&batch) {
                    p.outbox = Some(Outbox { body, created: t, next_try: t });
                    p.collector.restart(t);
                    changed = true;
                }
            }
        }
        i.dirty |= changed;
    }
    let to_send = {
        let mut guard = inner();
        let Some(i) = guard.as_mut() else { return };
        match &i.pending.outbox {
            Some(o) if o.created + MAX_PENDING_DAYS * 86_400 < t => {
                i.pending.outbox = None;
                i.dirty = true;
                changed = true;
                None
            }
            Some(o) if o.next_try <= t => Some(o.body.clone()),
            _ => None,
        }
    };
    if let Some(body) = to_send {
        let status = Identity::load().map(|identity| post("/ingest", &identity.token, &body));
        let mut guard = inner();
        if let Some(i) = guard.as_mut() {
            match status {
                // Sent, or refused for good, or the identity is gone (the batch names an install
                // that cannot be proven any more).
                Some(Some(200 | 400 | 413)) | None => i.pending.outbox = None,
                Some(Some(401)) => {
                    i.pending.outbox = None;
                    let _ = std::fs::remove_file(identity_path());
                }
                _ => {
                    if let Some(o) = i.pending.outbox.as_mut() {
                        o.next_try = t + RETRY_SECS;
                    }
                }
            }
            i.dirty = true;
            changed = true;
        }
    }
    save(changed);
}

/// Result of a deletion asked by the settings window, read by it from this file.
fn forget_result_path() -> PathBuf {
    dir().join("forget-result.json")
}

#[derive(Serialize, Deserialize)]
struct ForgetResult {
    id: String,
    error: Option<String>,
}

/// The settings window asks the resident to delete the data sent (request `id`).
pub fn request_forget(id: &str) {
    let (m, cv) = signal();
    let mut s = m.lock().unwrap_or_else(|e| e.into_inner());
    s.forget = Some(id.into());
    s.woken = true;
    cv.notify_all();
}

/// On the worker: drop what is pending here, then ask the server to forget the install.
fn run_forget(id: String) {
    {
        let _save = save_lock();
        if let Some(i) = inner().as_mut() {
            i.pending = Pending { collector: Collector::new(now()), outbox: None };
            i.dirty = false;
        }
        delete_pending();
    }
    let error = forget().err();
    let result = ForgetResult { id, error };
    if let Ok(json) = serde_json::to_vec(&result) {
        let _ = std::fs::create_dir_all(dir());
        let _ = std::fs::write(forget_result_path(), json);
    }
}

/// From the settings window: has the resident delete the data sent and waits for the answer;
/// does it here when no resident VIMEK is running.
pub fn forget_from_settings() -> Result<(), String> {
    let mut bytes = [0u8; 8];
    let id = random(&mut bytes).map(|_| base64url(&bytes)).unwrap_or_else(|| now_ms().to_string());
    let _ = std::fs::remove_file(forget_result_path());
    if !crate::ipc::send(crate::ipc::Command::InsightsForget, &id) {
        return forget();
    }
    let started = Instant::now();
    // The worker may be finishing a send first; each request is bounded by the WinHTTP timeouts.
    while started.elapsed() < Duration::from_secs(120) {
        if let Ok(data) = std::fs::read(forget_result_path()) {
            if let Ok(r) = serde_json::from_slice::<ForgetResult>(&data) {
                if r.id == id {
                    let _ = std::fs::remove_file(forget_result_path());
                    return r.error.map_or(Ok(()), Err);
                }
            }
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    Err("VIMEK không trả lời".into())
}

fn worker() {
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
    use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation};
    // UI Automation is set up only once someone has agreed to share: without consent the worker
    // never looks at the focused field.
    let mut uia: Option<Option<IUIAutomation>> = None;
    let mut last_tick: Option<Instant> = None;
    loop {
        sync_with_settings();
        let forget = signal().0.lock().unwrap_or_else(|e| e.into_inner()).forget.take();
        if let Some(id) = forget {
            run_forget(id);
        }
        if active() && CHECKED_SEQ.load(Ordering::Acquire) != FOCUS_SEQ.load(Ordering::Acquire) {
            std::thread::sleep(FOCUS_SETTLE);
            // The sequence read before the check: if the focus moves again meanwhile, the two
            // differ and the new field is checked on the next pass.
            let seq = FOCUS_SEQ.load(Ordering::Acquire);
            let automation = uia.get_or_insert_with(|| unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()
            });
            let password = unsafe { focused_is_password(automation.as_ref()) };
            PASSWORD.store(password, Ordering::Release);
            CHECKED_SEQ.store(seq, Ordering::Release);
        }
        if last_tick.is_none_or(|t| t.elapsed() >= Duration::from_secs(60)) {
            last_tick = Some(Instant::now());
            maybe_send();
        }
        let (m, cv) = signal();
        let mut s = m.lock().unwrap_or_else(|e| e.into_inner());
        if s.stop {
            return;
        }
        let pending_check = active() && CHECKED_SEQ.load(Ordering::Acquire) != FOCUS_SEQ.load(Ordering::Acquire);
        if !s.woken && !pending_check && s.forget.is_none() {
            s = cv.wait_timeout(s, Duration::from_secs(60)).map(|(g, _)| g).unwrap_or_else(|e| e.into_inner().0);
        }
        s.woken = false;
        if s.stop {
            return;
        }
    }
}

// ---------------------------------------------------------------- network

/// Splits `https://host[:port]/prefix` into (secure, host, port, prefix).
fn parse_base(url: &str) -> Option<(bool, String, u16, String)> {
    let (secure, rest) = if let Some(r) = url.strip_prefix("https://") {
        (true, r)
    } else if let Some(r) = url.strip_prefix("http://") {
        (false, r)
    } else {
        return None;
    };
    let (authority, path) = match rest.split_once('/') {
        Some((a, p)) if !p.trim_end_matches('/').is_empty() => (a, format!("/{}", p.trim_end_matches('/'))),
        Some((a, _)) => (a, String::new()),
        None => (rest, String::new()),
    };
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) => (h, p.parse().ok()?),
        None => (authority, if secure { 443 } else { 80 }),
    };
    if host.is_empty() {
        return None;
    }
    Some((secure, host.into(), port, path))
}

fn base_url() -> String {
    std::env::var("VIMEK_INSIGHTS_URL").ok().filter(|u| !u.is_empty()).unwrap_or_else(|| DEFAULT_URL.into())
}

/// POSTs JSON to `base + path` with the install token; the HTTP status, `None` on a network error.
pub fn post(path: &str, token: &str, body: &str) -> Option<u16> {
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::Networking::WinHttp::*;
    let (secure, host, port, prefix) = parse_base(&base_url())?;
    let wide = |s: &str| -> Vec<u16> { s.encode_utf16().chain([0]).collect() };
    unsafe {
        let session = WinHttpOpen(&HSTRING::from(format!("VIMEK/{}", env!("CARGO_PKG_VERSION"))), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0);
        if session.is_null() {
            return None;
        }
        let _ = WinHttpSetTimeouts(session, 5_000, 5_000, 15_000, 15_000);
        let mut status = None;
        let connect = WinHttpConnect(session, &HSTRING::from(host), port, 0);
        if !connect.is_null() {
            let object = wide(&format!("{prefix}{path}"));
            let flags = if secure { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) };
            let request = WinHttpOpenRequest(connect, windows::core::w!("POST"), PCWSTR(object.as_ptr()), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), flags);
            if !request.is_null() {
                let headers: Vec<u16> = format!("Content-Type: application/json\r\nX-Vimek-Token: {token}\r\n").encode_utf16().collect();
                let sent = WinHttpSendRequest(request, Some(&headers), Some(body.as_ptr() as *const _), body.len() as u32, body.len() as u32, 0).is_ok()
                    && WinHttpReceiveResponse(request, std::ptr::null_mut()).is_ok();
                if sent {
                    let mut code = 0u32;
                    let mut size = std::mem::size_of::<u32>() as u32;
                    let mut index = 0u32;
                    if WinHttpQueryHeaders(request, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(), Some(&mut code as *mut u32 as *mut _), &mut size, &mut index).is_ok() {
                        status = u16::try_from(code).ok();
                    }
                }
                let _ = WinHttpCloseHandle(request);
            }
            let _ = WinHttpCloseHandle(connect);
        }
        let _ = WinHttpCloseHandle(session);
        status
    }
}

/// Asks the server to delete this install and its linked batches, then deletes everything kept
/// on this computer. `Ok` also when nothing was ever sent.
fn forget() -> Result<(), String> {
    let Some(identity) = Identity::load() else {
        delete_local();
        return Ok(());
    };
    let body = serde_json::json!({ "install_id": identity.install_id }).to_string();
    match post("/forget", &identity.token, &body) {
        Some(200) => {
            delete_local();
            Ok(())
        }
        Some(code) => Err(format!("máy chủ trả lời mã {code}")),
        None => Err("không kết nối được máy chủ".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64url_of_32_bytes_is_43_chars() {
        assert_eq!(base64url(&[0xFB, 0xFF]), "-_8");
        assert_eq!(base64url(b"Man"), "TWFu");
        assert_eq!(base64url(&[7u8; 32]).len(), 43);
    }

    #[test]
    fn identity_is_a_v4_uuid_and_a_token() {
        let i = Identity::generate().unwrap();
        let b = i.install_id.as_bytes();
        assert_eq!(i.install_id.len(), 36);
        assert_eq!((b[8], b[13], b[14], b[18], b[23]), (b'-', b'-', b'4', b'-', b'-'));
        assert!(matches!(b[19], b'8' | b'9' | b'a' | b'b'));
        assert!(i.token.len() == 43 && i.token.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_'));
    }

    #[test]
    fn dpapi_round_trip() {
        let data = b"vimek".to_vec();
        let p = protect(&data).unwrap();
        assert_ne!(p, data);
        assert_eq!(unprotect(&p).unwrap(), data);
    }

    #[test]
    fn base_urls() {
        assert_eq!(parse_base(DEFAULT_URL), Some((true, "msnbmxzqrdvkyjaoadlc.supabase.co".into(), 443, "/functions/v1".into())));
        assert_eq!(parse_base("http://127.0.0.1:9000/"), Some((false, "127.0.0.1".into(), 9000, String::new())));
        assert_eq!(parse_base("ftp://x"), None);
    }

    /// Sends a real batch to a test server: `VIMEK_INSIGHTS_URL=http://127.0.0.1:PORT cargo test
    /// -p vimek-windows live_ -- --ignored` (for example the vimek-server handler under Node).
    #[test]
    #[ignore]
    fn live_ingest_then_forget() {
        assert!(std::env::var("VIMEK_INSIGHTS_URL").is_ok(), "VIMEK_INSIGHTS_URL must name a test server");
        let id = Identity::generate().unwrap();
        let mut c = Collector::new(now() - 2 * 86_400);
        for _ in 0..3 {
            for ch in "t đi ăn chưa. Nghĩa là ".chars() {
                c.key(now_ms(), Category::Chat, Input::Char { c: ch, passed: true }, 0, "");
            }
            for ch in "dianchua".chars() {
                c.key(now_ms(), Category::Chat, Input::Char { c: ch, passed: true }, 0, "");
            }
            c.suggestion_shown();
            c.suggestion_accepted("đi ăn chưa", 1);
        }
        let batch = c.batch(&header(&Settings::default(), &id), now());
        assert!(!batch.ngrams.is_empty() && !batch.suggestions.accepted.is_empty());
        let body = serde_json::to_string(&batch).unwrap();
        assert_eq!(post("/ingest", &id.token, &body), Some(200), "{body}");
        assert_eq!(post("/ingest", &id.token, &body), Some(429));
        let other = Identity::generate().unwrap();
        assert_eq!(post("/forget", &other.token, &serde_json::json!({ "install_id": id.install_id }).to_string()), Some(401));
        assert_eq!(post("/forget", &id.token, &serde_json::json!({ "install_id": id.install_id }).to_string()), Some(200));
    }

    #[test]
    fn method_and_charset_names_fit_the_server() {
        let i = Identity { install_id: String::new(), token: String::new() };
        let h = header(&Settings::default(), &i);
        let ok = |s: &str| !s.is_empty() && s.len() <= 24 && s.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_');
        assert!(ok(&h.settings.method) && ok(&h.settings.charset), "{:?}", h.settings);
    }
}
