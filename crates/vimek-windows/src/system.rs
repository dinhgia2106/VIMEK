//! Windows services: sending keys, the foreground application, start-up and elevation, the
//! clipboard.

use windows::core::{w, PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND};
use windows::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData};
use windows::Win32::Foundation::GlobalFree;
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_SZ,
};
use windows::Win32::System::Threading::{
    GetCurrentProcess, OpenProcess, OpenProcessToken, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyboardLayout, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_EXTENDEDKEY,
    KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE, KEYEVENTF_UNICODE, VIRTUAL_KEY, VK_BACK, VK_DELETE, VK_LSHIFT, VK_RETURN,
    VK_RSHIFT, VK_TAB,
};
use windows::Win32::UI::Shell::{ShellExecuteExW, SHELLEXECUTEINFOW, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId, SW_SHOWNORMAL};

/// Marks the keys VIMEK sends, so its own hook can tell them apart.
pub const INJECTED_TAG: usize = 0x5649_4D4B;

fn key(vk: u16, scan: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT { wVk: VIRTUAL_KEY(vk), wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: INJECTED_TAG },
        },
    }
}

/// Deletes any active selection (such as browser address-bar autocomplete) using `VK_DELETE`,
/// temporarily releasing any held Shift keys so `Shift+Delete` never cuts to the clipboard or
/// deletes browser history entries.
pub fn delete_selection_inputs(held_shift_left: bool, held_shift_right: bool, out: &mut Vec<INPUT>) {
    if held_shift_left {
        out.push(key(VK_LSHIFT.0, 0, KEYEVENTF_KEYUP));
    }
    if held_shift_right {
        out.push(key(VK_RSHIFT.0, 0, KEYEVENTF_KEYUP));
    }
    const DELETE_SCAN_CODE: u16 = 0x53;
    out.push(key(VK_DELETE.0, DELETE_SCAN_CODE, KEYEVENTF_EXTENDEDKEY));
    out.push(key(VK_DELETE.0, DELETE_SCAN_CODE, KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP));
    if held_shift_left {
        out.push(key(VK_LSHIFT.0, 0, KEYBD_EVENT_FLAGS(0)));
    }
    if held_shift_right {
        out.push(key(VK_RSHIFT.0, 0, KEYBD_EVENT_FLAGS(0)));
    }
}

/// Builds the input for: `backspaces` Backspaces, then `text` as Unicode characters.
pub fn text_inputs(backspaces: usize, text: &str, out: &mut Vec<INPUT>) {
    for _ in 0..backspaces {
        out.push(key(VK_BACK.0, 0, KEYBD_EVENT_FLAGS(0)));
        out.push(key(VK_BACK.0, 0, KEYEVENTF_KEYUP));
    }
    for c in text.chars() {
        // Applications take a line break or a tab from the key, not from the character.
        let vk = match c {
            '\r' => continue,
            '\n' => Some(VK_RETURN.0),
            '\t' => Some(VK_TAB.0),
            _ => None,
        };
        if let Some(vk) = vk {
            out.push(key(vk, 0, KEYBD_EVENT_FLAGS(0)));
            out.push(key(vk, 0, KEYEVENTF_KEYUP));
            continue;
        }
        let mut units = [0u16; 2];
        for &unit in c.encode_utf16(&mut units).iter() {
            out.push(key(0, unit, KEYEVENTF_UNICODE));
            out.push(key(0, unit, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP));
        }
    }
}

/// A key press (down only: the physical release follows) of the original key.
pub fn original_key(vk: u16, scan: u16, extended: bool, out: &mut Vec<INPUT>) {
    let flags = if extended { KEYEVENTF_EXTENDEDKEY } else { KEYBD_EVENT_FLAGS(0) };
    out.push(key(vk, scan, flags));
}

/// The key as pressed, for a game: by scan code when known, which games read instead of the
/// virtual key.
pub fn game_key(vk: u16, scan: u16, extended: bool, out: &mut Vec<INPUT>) {
    let mut flags = if scan != 0 { KEYEVENTF_SCANCODE } else { KEYBD_EVENT_FLAGS(0) };
    if extended {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    out.push(key(vk, scan, flags));
}

#[cfg_attr(test, allow(dead_code))]
pub fn send(inputs: &[INPUT]) {
    if !inputs.is_empty() {
        unsafe {
            SendInput(inputs, std::mem::size_of::<INPUT>() as i32);
        }
    }
}

/// Executable name (lowercase, e.g. `chrome.exe`) of the process owning `window`.
pub fn exe_of(window: HWND) -> Option<String> {
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(window, Some(&mut pid));
        if pid == 0 {
            return None;
        }
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
        let _ = CloseHandle(process);
        if !ok {
            return None;
        }
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        path.rsplit(['\\', '/']).next().map(|s| s.to_lowercase())
    }
}

/// Whether the keyboard layout of the foreground window types English letters.
#[cfg_attr(test, allow(dead_code))]
pub fn foreground_layout_is_english() -> bool {
    unsafe {
        let thread = GetWindowThreadProcessId(GetForegroundWindow(), None);
        let layout = GetKeyboardLayout(thread).0 as usize;
        layout == 0 || (layout & 0x3FF) == 0x09
    }
}

pub fn is_elevated() -> bool {
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            return false;
        }
        let mut elevation = TOKEN_ELEVATION::default();
        let mut size = 0u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            Some(&mut elevation as *mut _ as *mut _),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut size,
        )
        .is_ok();
        let _ = CloseHandle(token);
        ok && elevation.TokenIsElevated != 0
    }
}

pub fn exe_path() -> String {
    std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default()
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Starts this program again elevated, with `args`. False if the person refused or it failed.
pub fn relaunch_elevated(args: &str) -> bool {
    let exe = wide(&exe_path());
    let params = wide(args);
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        lpVerb: w!("runas"),
        lpFile: PCWSTR(exe.as_ptr()),
        lpParameters: PCWSTR(params.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    unsafe {
        let ok = ShellExecuteExW(&mut info).is_ok();
        // Read by value: the struct is packed on 32-bit Windows.
        let process = info.hProcess;
        if ok && !process.is_invalid() {
            let _ = CloseHandle(process);
        }
        ok
    }
}

const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const TASK_NAME: &str = "VIMEK";

fn set_run_value(value: Option<&str>) {
    unsafe {
        let mut key = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, RUN_KEY, None, KEY_SET_VALUE, &mut key).is_err() {
            return;
        }
        match value {
            Some(v) => {
                let data = wide(v);
                let bytes = std::slice::from_raw_parts(data.as_ptr() as *const u8, data.len() * 2);
                let _ = RegSetValueExW(key, w!("VIMEK"), None, REG_SZ, Some(bytes));
            }
            None => {
                let _ = RegDeleteValueW(key, w!("VIMEK"));
            }
        }
        let _ = RegCloseKey(key);
    }
}

fn schtasks(args: &[&str]) -> bool {
    use std::os::windows::process::CommandExt;
    std::process::Command::new("schtasks.exe")
        .args(args)
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// The task definition: at this user's logon, elevated, on battery too, never stopped.
pub fn logon_task_xml(exe: &str, user: &str) -> String {
    let (exe, user) = (xml_escape(exe), xml_escape(user));
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo><Description>VIMEK Vietnamese input method</Description></RegistrationInfo>
  <Triggers><LogonTrigger><Enabled>true</Enabled><UserId>{user}</UserId></LogonTrigger></Triggers>
  <Principals>
    <Principal id="Author"><UserId>{user}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>HighestAvailable</RunLevel></Principal>
  </Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>5</Priority>
  </Settings>
  <Actions Context="Author"><Exec><Command>{exe}</Command><Arguments>--startup</Arguments></Exec></Actions>
</Task>
"#
    )
}

fn create_logon_task() -> bool {
    let user = match (std::env::var("USERDOMAIN"), std::env::var("USERNAME")) {
        (Ok(d), Ok(u)) => format!("{d}\\{u}"),
        (_, Ok(u)) => u,
        _ => return false,
    };
    let xml = logon_task_xml(&exe_path(), &user);
    // schtasks reads the XML as UTF-16 with a byte order mark.
    let mut bytes = vec![0xFF, 0xFE];
    bytes.extend(xml.encode_utf16().flat_map(|u| u.to_le_bytes()));
    let path = std::env::temp_dir().join(format!("vimek-task-{}.xml", std::process::id()));
    if std::fs::write(&path, bytes).is_err() {
        return false;
    }
    let ok = schtasks(&["/Create", "/F", "/TN", TASK_NAME, "/XML", &path.to_string_lossy()]);
    let _ = std::fs::remove_file(&path);
    ok
}

/// Start with Windows: a Run entry normally; with administrator rights, a logon task that runs
/// elevated without a UAC prompt (only an elevated VIMEK can create it).
pub fn set_startup(enabled: bool, admin: bool) {
    let command = format!("\"{}\" --startup", exe_path());
    if enabled && admin && is_elevated() && create_logon_task() {
        set_run_value(None);
        return;
    }
    if is_elevated() {
        schtasks(&["/Delete", "/F", "/TN", TASK_NAME]);
    }
    set_run_value(if enabled { Some(&command) } else { None });
}

// ---------------------------------------------------------------- clipboard

const CF_UNICODETEXT: u32 = 13;

/// Opens the clipboard, retrying briefly while another application holds it.
fn open_clipboard() -> bool {
    for _ in 0..10 {
        if unsafe { OpenClipboard(None) }.is_ok() {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    false
}

pub fn clipboard_text() -> Option<String> {
    unsafe {
        if !open_clipboard() {
            return None;
        }
        let result = (|| {
            let handle = GetClipboardData(CF_UNICODETEXT).ok()?;
            let hglobal = windows::Win32::Foundation::HGLOBAL(handle.0);
            let ptr = GlobalLock(hglobal) as *const u16;
            if ptr.is_null() {
                return None;
            }
            let mut len = 0;
            while *ptr.add(len) != 0 {
                len += 1;
            }
            let text = String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len));
            let _ = GlobalUnlock(hglobal);
            Some(text)
        })();
        let _ = CloseClipboard();
        result
    }
}

pub fn set_clipboard_text(text: &str) -> bool {
    let data = wide(text);
    unsafe {
        if !open_clipboard() {
            return false;
        }
        let ok = (|| {
            EmptyClipboard().ok()?;
            let mem = GlobalAlloc(GMEM_MOVEABLE, data.len() * 2).ok()?;
            let ptr = GlobalLock(mem) as *mut u16;
            if ptr.is_null() {
                return None;
            }
            std::ptr::copy_nonoverlapping(data.as_ptr(), ptr, data.len());
            let _ = GlobalUnlock(mem);
            if SetClipboardData(CF_UNICODETEXT, Some(HANDLE(mem.0))).is_err() {
                // Not taken by the clipboard: still ours to free.
                let _ = GlobalFree(Some(mem));
                return None;
            }
            Some(())
        })()
        .is_some();
        let _ = CloseClipboard();
        ok
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_delete_releases_and_restores_each_held_shift() {
        for (left, right) in [(false, false), (true, false), (false, true), (true, true)] {
            let mut inputs = Vec::new();
            // Verify preceding inputs in the shared buffer stay untouched.
            text_inputs(0, "x", &mut inputs);
            let prefix_len = inputs.len();
            delete_selection_inputs(left, right, &mut inputs);
            assert_eq!(unsafe { inputs[0].Anonymous.ki }.wScan, 'x' as u16);
            let keys: Vec<_> = inputs[prefix_len..].iter().map(|input| {
                assert_eq!(input.r#type, INPUT_KEYBOARD);
                let key = unsafe { input.Anonymous.ki };
                (key.wVk, key.dwFlags)
            }).collect();
            let held_keys: Vec<_> = [(left, VK_LSHIFT.0), (right, VK_RSHIFT.0)]
                .into_iter().filter_map(|(held, vk)| held.then_some(vk)).collect();
            let count = held_keys.len();
            assert_eq!(keys.len(), 2 + 2 * count);
            assert_eq!(keys[count], (VK_DELETE, KEYEVENTF_EXTENDEDKEY));
            assert_eq!(keys[count + 1], (VK_DELETE, KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP));
            for (phase, flags) in [(&keys[..count], KEYEVENTF_KEYUP), (&keys[count + 2..], KEYBD_EVENT_FLAGS(0))] {
                let mut actual_keys = Vec::new();
                for &(vk, actual_flags) in phase {
                    assert_eq!(actual_flags, flags);
                    actual_keys.push(vk.0);
                }
                actual_keys.sort_unstable();
                assert_eq!(actual_keys, held_keys, "left={left}, right={right}");
            }

            let (mut held_left, mut held_right) = (left, right);
            for (vk, flags) in keys {
                let down = flags.0 & KEYEVENTF_KEYUP.0 == 0;
                if vk == VK_LSHIFT { held_left = down; }
                if vk == VK_RSHIFT { held_right = down; }
                if vk == VK_DELETE {
                    assert!(!held_left && !held_right, "Shift+Delete must never reach the browser");
                }
            }
            assert_eq!((held_left, held_right), (left, right));
        }
    }

    #[test]
    fn line_breaks_and_tabs_are_keys() {
        let mut inputs = Vec::new();
        text_inputs(1, "a\r\nb\tô", &mut inputs);
        let keys: Vec<(u16, u16, bool)> = inputs
            .iter()
            .map(|i| unsafe { i.Anonymous.ki })
            .filter(|k| k.dwFlags.0 & KEYEVENTF_KEYUP.0 == 0)
            .map(|k| (k.wVk.0, k.wScan, k.dwFlags.0 & KEYEVENTF_UNICODE.0 != 0))
            .collect();
        assert_eq!(
            keys,
            vec![
                (VK_BACK.0, 0, false),
                (0, 'a' as u16, true),
                (VK_RETURN.0, 0, false),
                (0, 'b' as u16, true),
                (VK_TAB.0, 0, false),
                (0, 'ô' as u16, true),
            ]
        );
    }

    #[test]
    fn logon_task_runs_on_battery_and_forever() {
        let xml = logon_task_xml("C:\\Tools & Co\\VIMEK.exe", "PC\\gia");
        assert!(xml.contains("<DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>"));
        assert!(xml.contains("<StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>"));
        assert!(xml.contains("<ExecutionTimeLimit>PT0S</ExecutionTimeLimit>"));
        assert!(xml.contains("<RunLevel>HighestAvailable</RunLevel>"));
        assert!(xml.contains("<Command>C:\\Tools &amp; Co\\VIMEK.exe</Command>"));
        assert!(xml.contains("<UserId>PC\\gia</UserId>"));
    }
}
