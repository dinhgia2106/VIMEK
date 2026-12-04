//! Terminal detection and password-input verification via Windows UI Automation.
//!
//! Pure text classification lives in `vimek_desktop::terminal_core`.

pub use vimek_desktop::terminal_core::{
    classify_terminal_text, is_password_prompt, is_password_prompt_context, FocusInfo,
    TerminalCheck,
};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{
    IUIAutomation, IUIAutomationElement, IUIAutomationTextPattern, IUIAutomationTextPattern2,
    IUIAutomationTextRange, TextPatternRangeEndpoint_Start, TextUnit_Character,
    UIA_TextPattern2Id, UIA_TextPatternId,
};
use windows::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetForegroundWindow};

const TERMINAL_EXES: &[&str] = &[
    "windowsterminal.exe",
    "wt.exe",
    "conhost.exe",
    "openconsole.exe",
    "cmd.exe",
    "powershell.exe",
    "pwsh.exe",
    "wsl.exe",
    "bash.exe",
    "mintty.exe",
    "alacritty.exe",
    "wezterm-gui.exe",
    "kitty.exe",
    "putty.exe",
    "puttyng.exe",
    "mobaxterm.exe",
    "termius.exe",
    "securecrt.exe",
    "xshell.exe",
    "xshellcore.exe",
    "conemu.exe",
    "conemu64.exe",
    "conemuc.exe",
    "conemuc64.exe",
    "cmder.exe",
    "hyper.exe",
    "tabby.exe",
    "warp.exe",
    "rio.exe",
    "ghostty.exe",
    "fluentterminal.exe",
    "fluentterminal.app.exe",
    "terminus.exe",
    "electerm.exe",
    "windterm.exe",
    "finalshell.exe",
    "waveterm.exe",
];

const TERMINAL_CLASSES: &[&str] = &[
    "consolewindowclass",
    "cascadia_hosting_window_class",
    "mintty",
    "putty",
    "virtualconsoleclass",
    "virtualconsoleclassghost",
];

const IDE_EXES: &[&str] = &[
    "code.exe",
    "code - insiders.exe",
    "cursor.exe",
    "antigravity.exe",
    "windsurf.exe",
    "vscodium.exe",
    "trae.exe",
    "zed.exe",
    "devenv.exe",
    "idea64.exe",
    "pycharm64.exe",
    "webstorm64.exe",
    "rider64.exe",
    "clion64.exe",
    "goland64.exe",
    "phpstorm64.exe",
    "rustrover64.exe",
    "datagrip64.exe",
    "studio64.exe",
];

/// Returns true if `info` describes a standalone terminal or an embedded terminal control.
pub fn is_terminal(info: &FocusInfo<'_>) -> bool {
    vimek_desktop::terminal_core::is_terminal_with(info, TERMINAL_EXES, TERMINAL_CLASSES, IDE_EXES)
}

/// Returns the Win32 class name of `hwnd`, or an empty string if invalid.
pub fn window_class(hwnd: HWND) -> String {
    if hwnd.is_invalid() {
        return String::new();
    }
    let mut class = [0u16; 256];
    let n = unsafe { GetClassNameW(hwnd, &mut class) } as usize;
    String::from_utf16_lossy(&class[..n])
}

/// Returns true when the focused control / UIA element belongs to a terminal.
pub unsafe fn is_terminal_element(
    exe: &str,
    focus_class: &str,
    foreground_class: &str,
    element: &IUIAutomationElement,
) -> bool {
    if is_terminal(&FocusInfo {
        exe,
        focus_class,
        foreground_class,
        uia_class: "",
        uia_name: "",
        uia_control_type: "",
    }) {
        return true;
    }
    let uia_class = element
        .CurrentClassName()
        .map(|s| String::from_utf16_lossy(&s))
        .unwrap_or_default();
    let uia_name = element
        .CurrentName()
        .map(|s| String::from_utf16_lossy(&s))
        .unwrap_or_default();
    let uia_control_type = element
        .CurrentLocalizedControlType()
        .map(|s| String::from_utf16_lossy(&s))
        .unwrap_or_default();
    is_terminal(&FocusInfo {
        exe,
        focus_class,
        foreground_class,
        uia_class: &uia_class,
        uia_name: &uia_name,
        uia_control_type: &uia_control_type,
    })
}

/// Reads up to 512 characters immediately preceding the caret in `element`.
/// Returns `None` if `element` does not support UIA TextPattern/TextPattern2 or reading fails.
pub unsafe fn text_before_caret(element: &IUIAutomationElement) -> Option<String> {
    let mut range: Option<IUIAutomationTextRange> = None;
    if let Ok(text2) = element.GetCurrentPatternAs::<IUIAutomationTextPattern2>(UIA_TextPattern2Id)
    {
        let mut active = Default::default();
        range = text2.GetCaretRange(&mut active).ok();
    }
    if range.is_none() {
        if let Ok(text) = element.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId)
        {
            if let Ok(selection) = text.GetSelection() {
                let length = selection.Length().unwrap_or(0);
                if length > 0 {
                    range = selection.GetElement(length - 1).ok();
                }
            }
        }
    }
    let range = range?;
    let before = range.Clone().ok()?;
    let _ = before.MoveEndpointByUnit(TextPatternRangeEndpoint_Start, TextUnit_Character, -512);
    before
        .GetText(512)
        .ok()
        .map(|bstr| String::from_utf16_lossy(&bstr))
}

/// Returns true when the currently focused control is a terminal (or cannot be inspected).
pub unsafe fn focused_is_terminal(uia: &IUIAutomation, focus_class: &str) -> bool {
    let foreground = GetForegroundWindow();
    let exe = crate::system::exe_of(foreground).unwrap_or_default();
    let foreground_class = window_class(foreground);
    let Ok(element) = uia.GetFocusedElement() else {
        return true;
    };
    is_terminal_element(&exe, focus_class, &foreground_class, &element)
}

#[cfg(test)]
#[path = "terminal_spec_tests.rs"]
mod spec_tests;
