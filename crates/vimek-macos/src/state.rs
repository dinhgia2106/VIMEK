//! Shared thread-safe state of the macOS resident process: settings, active application,
//! keyboard input source cache, theme, and event queue.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock};
use vimek_desktop::settings::Settings;

/// Currently focused macOS application reported by `NSWorkspace`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ActiveApp {
    pub pid: u32,
    pub bundle_id: String,
    pub name: String,
}

impl ActiveApp {
    /// Preferred stable identifier for per-app settings and insights (`bundle_id` if present,
    /// falling back to lowercase app name).
    pub fn key(&self) -> String {
        if !self.bundle_id.is_empty() {
            self.bundle_id.to_ascii_lowercase()
        } else {
            self.name.to_ascii_lowercase()
        }
    }
}

static SETTINGS: OnceLock<Mutex<Settings>> = OnceLock::new();
static VERSION: AtomicU64 = AtomicU64::new(1);
static ACTIVE_APP: OnceLock<Mutex<ActiveApp>> = OnceLock::new();
static ENGLISH_LAYOUT: AtomicBool = AtomicBool::new(true);
static VIMEK_IMK_ACTIVE: AtomicBool = AtomicBool::new(false);
static ACCESSIBILITY_TRUSTED: AtomicBool = AtomicBool::new(false);
static DARK_MODE: AtomicBool = AtomicBool::new(false);
static MENU_BAR_DARK: AtomicBool = AtomicBool::new(true);

pub fn init(settings: Settings) {
    let cell = SETTINGS.get_or_init(|| Mutex::new(Settings::default()));
    *cell.lock().unwrap_or_else(|e| e.into_inner()) = settings;
    VERSION.fetch_add(1, Ordering::AcqRel);
}

pub fn settings() -> MutexGuard<'static, Settings> {
    SETTINGS
        .get_or_init(|| Mutex::new(Settings::default()))
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

pub fn update(f: impl FnOnce(&mut Settings)) -> u64 {
    let mut s = settings();
    f(&mut s);
    VERSION.fetch_add(1, Ordering::AcqRel) + 1
}

pub fn version() -> u64 {
    VERSION.load(Ordering::Acquire)
}

pub fn snapshot() -> (Settings, u64) {
    let s = settings();
    (s.clone(), version())
}

pub fn set_active_app(app: ActiveApp) {
    let cell = ACTIVE_APP.get_or_init(|| Mutex::new(ActiveApp::default()));
    *cell.lock().unwrap_or_else(|e| e.into_inner()) = app;
}

pub fn active_app() -> ActiveApp {
    ACTIVE_APP
        .get_or_init(|| Mutex::new(ActiveApp::default()))
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

pub fn set_input_source(english_layout: bool, vimek_imk_active: bool) {
    ENGLISH_LAYOUT.store(english_layout, Ordering::Release);
    VIMEK_IMK_ACTIVE.store(vimek_imk_active, Ordering::Release);
}

pub fn is_english_layout() -> bool {
    ENGLISH_LAYOUT.load(Ordering::Acquire)
}

pub fn is_vimek_imk_active() -> bool {
    VIMEK_IMK_ACTIVE.load(Ordering::Acquire)
}

pub fn set_accessibility_trusted(trusted: bool) {
    ACCESSIBILITY_TRUSTED.store(trusted, Ordering::Release);
}

pub fn is_accessibility_trusted() -> bool {
    ACCESSIBILITY_TRUSTED.load(Ordering::Acquire)
}

pub fn set_theme(app_dark: bool, menu_bar_dark: bool) {
    DARK_MODE.store(app_dark, Ordering::Release);
    MENU_BAR_DARK.store(menu_bar_dark, Ordering::Release);
}

pub fn is_dark() -> bool {
    if let Some(forced) = std::env::var_os("VIMEK_THEME") {
        return forced == "dark";
    }
    DARK_MODE.load(Ordering::Acquire)
}

pub fn menu_bar_is_dark() -> bool {
    if let Some(forced) = std::env::var_os("VIMEK_THEME") {
        return forced == "dark";
    }
    MENU_BAR_DARK.load(Ordering::Acquire)
}

/// Notifications posted from worker/hook threads to the resident controller.
#[derive(Clone, Debug)]
pub enum ResidentEvent {
    StateChanged { play_sound: bool },
    ConvertClipboard,
    UpdateAvailable,
    OpenSettings(String),
    ApplySettings(Box<Settings>),
    SetLanguage(bool),
    ForgetApps,
    InsightsFlush,
    InsightsForget(String),
    Quit,
}

static EVENTS: OnceLock<Mutex<VecDeque<ResidentEvent>>> = OnceLock::new();

pub fn push_event(ev: ResidentEvent) {
    let q = EVENTS.get_or_init(|| Mutex::new(VecDeque::new()));
    q.lock().unwrap_or_else(|e| e.into_inner()).push_back(ev);
    crate::ffi::wake_main_loop();
}

pub fn pop_event() -> Option<ResidentEvent> {
    let q = EVENTS.get_or_init(|| Mutex::new(VecDeque::new()));
    q.lock().unwrap_or_else(|e| e.into_inner()).pop_front()
}
