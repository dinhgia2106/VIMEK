//! Opt-in anonymous typing statistics on macOS (`docs/data-sharing.md`).
//!
//! Keys from the hook / IMK session feed `vimek_insights::Collector` behind a mutex (zero I/O).
//! A background worker verifies focus safety via macOS Secure Input + Accessibility (skipping
//! password fields and terminals), persists sealed aggregates protected by a Keychain-backed
//! AES-256-CBC + HMAC-SHA256 key, and uploads daily batches over HTTPS (`NSURLSession`).

use crate::state;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use vimek_desktop::settings::Settings;
use vimek_insights::{
    BatchSettings, Category, Collector, Header, Input, MAX_PENDING_DAYS, SEND_INTERVAL_HOURS,
    TERMS_VERSION,
};

pub const DEFAULT_URL: &str = "https://msnbmxzqrdvkyjaoadlc.supabase.co/functions/v1";
pub const PRIVACY_URL: &str = "https://dinhgia2106.github.io/VIMEK/privacy.html";

const SAVE_EVERY: Duration = Duration::from_secs(5 * 60);
const RETRY_SECS: u64 = 3600;

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

fn dir() -> PathBuf {
    if let Some(d) = std::env::var_os("VIMEK_INSIGHTS_DIR") {
        return PathBuf::from(d);
    }
    crate::system::app_support_dir().join("insights")
}

fn pending_path() -> PathBuf {
    dir().join("pending.bin")
}

fn identity_path() -> PathBuf {
    dir().join("identity.bin")
}

fn protect(data: &[u8]) -> Option<Vec<u8>> {
    #[cfg(target_os = "macos")]
    {
        return crate::ffi::protect_data(data);
    }
    #[cfg(not(target_os = "macos"))]
    {
        // Only used in cross-platform unit tests on non-macOS hosts.
        Some(data.to_vec())
    }
}

fn unprotect(data: &[u8]) -> Option<Vec<u8>> {
    #[cfg(target_os = "macos")]
    {
        return crate::ffi::unprotect_data(data);
    }
    #[cfg(not(target_os = "macos"))]
    {
        Some(data.to_vec())
    }
}

fn read_protected<T: for<'a> Deserialize<'a>>(path: &PathBuf) -> Option<T> {
    let data = unprotect(&std::fs::read(path).ok()?)?;
    serde_json::from_slice(&data).ok()
}

fn write_protected<T: Serialize>(path: &PathBuf, value: &T) -> bool {
    let Ok(json) = serde_json::to_vec(value) else {
        return false;
    };
    let Some(data) = protect(&json) else {
        return false;
    };
    if std::fs::create_dir_all(dir()).is_err() {
        return false;
    }
    let tmp = path.with_extension("tmp");
    if std::fs::write(&tmp, data).is_err() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600));
    }
    std::fs::rename(&tmp, path).is_ok()
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Identity {
    pub install_id: String,
    pub token: String,
}

impl Identity {
    pub fn generate() -> Option<Identity> {
        let mut bytes = [0u8; 48];
        if !crate::ffi::random_bytes(&mut bytes) {
            return None;
        }
        let mut id = [0u8; 16];
        id.copy_from_slice(&bytes[..16]);
        id[6] = (id[6] & 0x0F) | 0x40;
        id[8] = (id[8] & 0x3F) | 0x80;
        let hex: String = id.iter().map(|b| format!("{b:02x}")).collect();
        let install_id = format!(
            "{}-{}-{}-{}-{}",
            &hex[..8],
            &hex[8..12],
            &hex[12..16],
            &hex[16..20],
            &hex[20..]
        );
        Some(Identity {
            install_id,
            token: base64url(&bytes[16..]),
        })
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

fn base64url(bytes: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, b)| n | (u32::from(*b) << (16 - 8 * i)));
        for i in 0..=chunk.len() {
            out.push(A[(n >> (18 - 6 * i) & 63) as usize] as char);
        }
    }
    out
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Outbox {
    body: String,
    #[serde(default)]
    created: u64,
    next_try: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Pending {
    collector: Collector,
    outbox: Option<Outbox>,
}

fn load_pending() -> Option<Pending> {
    read_protected(&pending_path())
}

fn delete_pending() {
    let _ = std::fs::remove_file(pending_path());
}

pub fn delete_local() {
    delete_pending();
    let _ = std::fs::remove_file(identity_path());
}

// ---------------------------------------------------------------- runtime state

struct Inner {
    pending: Pending,
    dirty: bool,
    saved: Instant,
}

fn save_lock() -> MutexGuard<'static, ()> {
    static SAVE: Mutex<()> = Mutex::new(());
    SAVE.lock().unwrap_or_else(|e| e.into_inner())
}

fn cell() -> &'static Mutex<Option<Inner>> {
    static INNER: OnceLock<Mutex<Option<Inner>>> = OnceLock::new();
    INNER.get_or_init(|| Mutex::new(None))
}

fn inner() -> MutexGuard<'static, Option<Inner>> {
    cell().lock().unwrap_or_else(|e| e.into_inner())
}

static ACTIVE: AtomicBool = AtomicBool::new(false);
static FOCUS_SAFE: AtomicBool = AtomicBool::new(false);
static FOCUS_SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(Default)]
struct WorkerControl {
    stop: bool,
    wake: bool,
}

fn worker_ctrl() -> &'static (Mutex<WorkerControl>, Condvar) {
    static CTRL: OnceLock<(Mutex<WorkerControl>, Condvar)> = OnceLock::new();
    CTRL.get_or_init(|| (Mutex::new(WorkerControl::default()), Condvar::new()))
}

pub fn active() -> bool {
    ACTIVE.load(Ordering::Acquire)
}

pub fn focus_safe() -> bool {
    FOCUS_SAFE.load(Ordering::Acquire)
}

pub fn focus_moved() {
    FOCUS_SAFE.store(false, Ordering::Release);
    FOCUS_SEQ.fetch_add(1, Ordering::AcqRel);
    wake_worker();
}

pub fn category(app_id: &str) -> Category {
    vimek_insights::categorize(app_id)
}

pub fn excluded(settings: &Settings, app_id: &str) -> bool {
    vimek_insights::is_excluded(app_id, &settings.sharing.excluded_apps)
        || crate::games::matches_list(&settings.english_apps, app_id, app_id)
}

pub fn sync_settings(settings: &Settings) {
    let want = settings.sharing.effective();
    if want && !active() {
        let _guard = save_lock();
        let pending = load_pending().unwrap_or_else(|| Pending {
            collector: Collector::new(now()),
            outbox: None,
        });
        *inner() = Some(Inner {
            pending,
            dirty: false,
            saved: Instant::now(),
        });
        ACTIVE.store(true, Ordering::Release);
        ensure_worker();
        focus_moved();
    } else if !want && active() {
        ACTIVE.store(false, Ordering::Release);
        FOCUS_SAFE.store(false, Ordering::Release);
        let _guard = save_lock();
        *inner() = None;
        delete_pending();
    }
}

pub fn key(category: Category, input: Input, backspaces: usize, text: &str) {
    if !active() {
        return;
    }
    let Ok(mut guard) = cell().try_lock() else {
        return;
    };
    if let Some(st) = guard.as_mut() {
        st.pending
            .collector
            .key(now_ms(), category, input, backspaces, text);
        st.dirty = true;
    }
}

pub fn boundary() {
    if !active() {
        return;
    }
    if let Ok(mut guard) = cell().try_lock() {
        if let Some(st) = guard.as_mut() {
            st.pending.collector.boundary();
            st.dirty = true;
        }
    }
}

pub fn discard() {
    if !active() {
        return;
    }
    if let Ok(mut guard) = cell().try_lock() {
        if let Some(st) = guard.as_mut() {
            st.pending.collector.discard();
        }
    }
}

pub fn current_is(window: &str) -> bool {
    if !active() {
        return false;
    }
    let Ok(guard) = cell().try_lock() else {
        return false;
    };
    guard
        .as_ref()
        .is_some_and(|st| st.pending.collector.current_is(window))
}

pub fn suggestion_shown() {
    if !active() {
        return;
    }
    if let Ok(mut guard) = cell().try_lock() {
        if let Some(st) = guard.as_mut() {
            st.pending.collector.suggestion_shown();
            st.dirty = true;
        }
    }
}

pub fn suggestion_accepted(choice: &str, rank: u8) {
    if !active() {
        return;
    }
    if let Ok(mut guard) = cell().try_lock() {
        if let Some(st) = guard.as_mut() {
            st.pending.collector.suggestion_accepted(choice, rank);
            st.dirty = true;
        }
    }
}

pub fn suggestion_dismissed() {
    if !active() {
        return;
    }
    if let Ok(mut guard) = cell().try_lock() {
        if let Some(st) = guard.as_mut() {
            st.pending.collector.suggestion_dismissed();
            st.dirty = true;
        }
    }
}

pub fn flush_now() {
    if !active() {
        return;
    }
    let _guard = save_lock();
    let snapshot = {
        let mut guard = inner();
        guard.as_mut().map(|st| {
            st.dirty = false;
            st.saved = Instant::now();
            st.pending.clone()
        })
    };
    if let Some(pending) = snapshot {
        let _ = write_protected(&pending_path(), &pending);
    }
}

pub fn shutdown() {
    flush_now();
    let (mu, cv) = worker_ctrl();
    let mut c = mu.lock().unwrap_or_else(|e| e.into_inner());
    c.stop = true;
    cv.notify_all();
}

fn wake_worker() {
    let (mu, cv) = worker_ctrl();
    let mut c = mu.lock().unwrap_or_else(|e| e.into_inner());
    c.wake = true;
    cv.notify_one();
}

fn ensure_worker() {
    static STARTED: AtomicBool = AtomicBool::new(false);
    if !STARTED.swap(true, Ordering::AcqRel) {
        let _ = std::thread::Builder::new()
            .name("vimek-insights".into())
            .spawn(worker_loop);
    }
}

fn base_url() -> String {
    std::env::var("VIMEK_INSIGHTS_URL")
        .ok()
        .filter(|u| u.starts_with("https://"))
        .unwrap_or_else(|| DEFAULT_URL.to_string())
}

fn header_from(settings: &Settings, install_id: String) -> Header {
    Header {
        install_id,
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        terms_version: TERMS_VERSION,
        settings: BatchSettings {
            method: settings.method.name().to_ascii_lowercase(),
            charset: settings.charset.name().to_ascii_lowercase(),
            modern_tone: settings.modern_tone,
            spell_check: settings.spell_check,
            quick_telex: settings.quick_telex,
            ai_suggest: settings.ai_suggest,
        },
    }
}

/// Checks via macOS Secure Input + Accessibility whether the currently focused control is safe
/// to collect anonymous typing statistics from (never passwords, never terminals, fail-closed).
fn probe_focus_safe() -> bool {
    if crate::ffi::is_secure_input() {
        return false;
    }
    let app = state::active_app();
    let Some(info) = crate::ffi::ax_focused_info() else {
        return false;
    };
    if info.is_password {
        return false;
    }
    let title_or_desc = if !info.title.is_empty() {
        info.title.as_str()
    } else {
        info.description.as_str()
    };
    !crate::terminal::is_terminal_app(
        &app.bundle_id,
        &app.name,
        &info.role,
        &info.subrole,
        &info.identifier,
        title_or_desc,
    )
}

fn worker_loop() {
    let mut checked_seq = u64::MAX;
    loop {
        let seq = FOCUS_SEQ.load(Ordering::Acquire);
        if active() && seq != checked_seq {
            let safe = probe_focus_safe();
            if FOCUS_SEQ.load(Ordering::Acquire) == seq {
                FOCUS_SAFE.store(safe, Ordering::Release);
                checked_seq = seq;
            }
        }
        if active() {
            maybe_save_and_send();
        }
        let (mu, cv) = worker_ctrl();
        let mut c = mu.lock().unwrap_or_else(|e| e.into_inner());
        if c.stop {
            return;
        }
        if !c.wake {
            let (next, _) = cv
                .wait_timeout(c, Duration::from_secs(15))
                .unwrap_or_else(|e| e.into_inner());
            c = next;
        }
        c.wake = false;
        if c.stop {
            return;
        }
    }
}

fn maybe_save_and_send() {
    let ts = now();
    let mut need_save = false;
    let mut outbox_to_send: Option<(String, Identity)> = None;

    {
        let mut guard = inner();
        let Some(st) = guard.as_mut() else { return };
        if st.dirty && st.saved.elapsed() >= SAVE_EVERY {
            need_save = true;
        }
        if let Some(ob) = &st.pending.outbox {
            if ts.saturating_sub(ob.created) > MAX_PENDING_DAYS * 86_400 {
                st.pending.outbox = None;
                need_save = true;
            }
        }
        let age_hours = ts.saturating_sub(st.pending.collector.period_start()) / 3600;
        if st.pending.outbox.is_none() && age_hours >= SEND_INTERVAL_HOURS {
            if let Some(id) = Identity::load_or_create() {
                let settings = state::settings().clone();
                let batch = st
                    .pending
                    .collector
                    .batch(&header_from(&settings, id.install_id.clone()), ts);
                if let Ok(body) = serde_json::to_string(&batch) {
                    st.pending.outbox = Some(Outbox {
                        body,
                        created: ts,
                        next_try: ts,
                    });
                    st.pending.collector = Collector::new(ts);
                    need_save = true;
                }
            }
        }
        if let Some(ob) = &st.pending.outbox {
            if ts >= ob.next_try {
                if let Some(id) = Identity::load_or_create() {
                    outbox_to_send = Some((ob.body.clone(), id));
                }
            }
        }
    }

    if need_save {
        flush_now();
    }

    if let Some((body, id)) = outbox_to_send {
        let url = format!("{}/ingest", base_url().trim_end_matches('/'));
        let headers = [
            ("Content-Type", "application/json"),
            ("X-Vimek-Token", id.token.as_str()),
        ];
        let ok = matches!(
            crate::ffi::http_request("POST", &url, &headers, body.as_bytes(), 64 * 1024, 15_000),
            Some((200..=299, _))
        );
        {
            let mut guard = inner();
            if let Some(st) = guard.as_mut() {
                if ok {
                    st.pending.outbox = None;
                } else if let Some(ob) = st.pending.outbox.as_mut() {
                    ob.next_try = now() + RETRY_SECS;
                }
            }
        }
        flush_now();
    }
}

/// Formats the next batch as pretty JSON for the settings window's "Xem dữ liệu sẽ gửi" dialog.
pub fn preview() -> Option<String> {
    let pending = load_pending()?;
    if let Some(ob) = pending.outbox {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&ob.body) {
            return serde_json::to_string_pretty(&v).ok();
        }
        return Some(ob.body);
    }
    let id = Identity::load()
        .map(|i| i.install_id)
        .unwrap_or_else(|| "00000000-0000-4000-8000-000000000000".into());
    let settings = Settings::load();
    let batch = pending
        .collector
        .batch(&header_from(&settings, id), now());
    serde_json::to_string_pretty(&batch).ok()
}

/// Sends a deletion request to the server and deletes local data.
pub fn forget_now() -> Result<(), String> {
    let _guard = save_lock();
    if let Some(id) = Identity::load() {
        let url = format!("{}/delete", base_url().trim_end_matches('/'));
        let headers = [
            ("Content-Type", "application/json"),
            ("X-Vimek-Token", id.token.as_str()),
        ];
        let body = serde_json::json!({ "install_id": id.install_id }).to_string();
        let resp = crate::ffi::http_request(
            "POST",
            &url,
            &headers,
            body.as_bytes(),
            64 * 1024,
            15_000,
        )
        .ok_or_else(|| "không kết nối được máy chủ".to_string())?;
        if !(200..=299).contains(&resp.0) && resp.0 != 404 {
            return Err(format!("máy chủ trả lời mã {}", resp.0));
        }
    }
    *inner() = None;
    ACTIVE.store(false, Ordering::Release);
    delete_local();
    Ok(())
}

pub fn forget_from_settings() -> Result<(), String> {
    let req_id = format!("forget-{}-{}", std::process::id(), now_ms());
    if crate::ipc::send(crate::ipc::Command::InsightsForget, &req_id) {
        let result_path = dir().join(format!("{req_id}.txt"));
        for _ in 0..80 {
            if let Ok(text) = std::fs::read_to_string(&result_path) {
                let _ = std::fs::remove_file(&result_path);
                return if text.trim() == "OK" {
                    Ok(())
                } else {
                    Err(text.trim().to_string())
                };
            }
            std::thread::sleep(Duration::from_millis(150));
        }
    }
    forget_now()
}

pub fn handle_forget_ipc(req_id: &str) {
    let res = forget_now();
    let _ = std::fs::create_dir_all(dir());
    let text = match res {
        Ok(()) => "OK".to_string(),
        Err(e) => e,
    };
    let safe_id: String = req_id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        .collect();
    if !safe_id.is_empty() {
        let _ = std::fs::write(dir().join(format!("{safe_id}.txt")), text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_identity_matches_server_contract() {
        let id = Identity::generate().unwrap();
        assert_eq!(id.install_id.len(), 36);
        assert_eq!(id.token.len(), 43);
        assert!(id
            .token
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'));
    }

    #[test]
    fn excludes_macos_password_managers_and_english_apps() {
        let mut s = Settings::default();
        s.english_apps.push("com.microsoft.VSCode".into());
        assert!(excluded(&s, "com.apple.KeychainAccess"));
        assert!(excluded(&s, "com.1password.1password"));
        assert!(excluded(&s, "vn.grazt.vimek"));
        assert!(excluded(&s, "com.microsoft.vscode"));
        assert!(!excluded(&s, "com.apple.Notes"));
    }
}
