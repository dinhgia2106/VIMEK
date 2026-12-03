//! Messages from the settings window (or a second VIMEK) to the resident process, sent with
//! `WM_COPYDATA` to its hidden window.

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, SendMessageTimeoutW, SMTO_ABORTIFHUNG, WM_COPYDATA};

pub const RESIDENT_CLASS: PCWSTR = w!("VimekResident");
pub const RESIDENT_MUTEX: PCWSTR = w!("Local\\VIMEK.Resident");
pub const SETTINGS_MUTEX: PCWSTR = w!("Local\\VIMEK.Settings");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    /// Payload: the full settings as JSON.
    Settings = 1,
    /// Payload: "1" Vietnamese, "0" English.
    Language = 2,
    /// Payload: the page to open, or empty.
    OpenSettings = 3,
    ConvertClipboard = 4,
    Quit = 5,
    /// Forget the Vietnamese/English mode remembered for each application.
    ForgetApps = 6,
    /// Write the pending data-sharing counts to disk now (the settings window shows them).
    InsightsFlush = 7,
    /// Delete the data sent (payload: a request id; the answer is written to a file).
    InsightsForget = 8,
}

impl Command {
    pub fn from_raw(raw: usize) -> Option<Command> {
        Some(match raw {
            1 => Command::Settings,
            2 => Command::Language,
            3 => Command::OpenSettings,
            4 => Command::ConvertClipboard,
            5 => Command::Quit,
            6 => Command::ForgetApps,
            7 => Command::InsightsFlush,
            8 => Command::InsightsForget,
            _ => return None,
        })
    }
}

pub fn resident() -> Option<HWND> {
    unsafe { FindWindowW(RESIDENT_CLASS, PCWSTR::null()).ok() }
}

/// Sends a command; false when no resident VIMEK is running.
pub fn send(command: Command, payload: &str) -> bool {
    let Some(window) = resident() else { return false };
    let data = COPYDATASTRUCT { dwData: command as usize, cbData: payload.len() as u32, lpData: payload.as_ptr() as *mut _ };
    unsafe {
        SendMessageTimeoutW(window, WM_COPYDATA, WPARAM(0), LPARAM(&data as *const _ as isize), SMTO_ABORTIFHUNG, 3000, None).0 != 0
    }
}
