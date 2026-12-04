//! State shared by the resident process's threads: the settings and the main window.

use crate::settings::Settings;
use std::sync::atomic::{AtomicIsize, AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

/// The language changed; `wparam` 1 when the person switched it (play the sound).
pub const WM_VIMEK_STATE: u32 = WM_APP + 1;
/// The convert shortcut was pressed.
pub const WM_VIMEK_CONVERT: u32 = WM_APP + 2;
/// Tray icon callback.
pub const WM_VIMEK_TRAY: u32 = WM_APP + 3;
/// A newer release was found.
pub const WM_VIMEK_UPDATE: u32 = WM_APP + 4;

static SETTINGS: OnceLock<Mutex<Settings>> = OnceLock::new();
static VERSION: AtomicU64 = AtomicU64::new(1);
static MAIN_WINDOW: AtomicIsize = AtomicIsize::new(0);

#[cfg(test)]
pub(crate) static TEST_LOCK: Mutex<()> = Mutex::new(());

pub fn init(settings: Settings) {
    let _ = SETTINGS.set(Mutex::new(settings));
}

pub fn settings() -> MutexGuard<'static, Settings> {
    SETTINGS.get_or_init(|| Mutex::new(Settings::default())).lock().unwrap_or_else(|e| e.into_inner())
}

/// Changes the settings; every thread picks the change up.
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

pub fn set_main_window(window: HWND) {
    MAIN_WINDOW.store(window.0 as isize, Ordering::Release);
}

pub fn main_window() -> HWND {
    HWND(MAIN_WINDOW.load(Ordering::Acquire) as *mut _)
}

pub fn post_main(message: u32, wparam: usize) {
    let window = main_window();
    if !window.is_invalid() {
        unsafe {
            let _ = PostMessageW(Some(window), message, WPARAM(wparam), LPARAM(0));
        }
    }
}
