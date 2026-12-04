//! Terminal detection and password-input verification via UI Automation.
//!
//! Terminals do not set `ES_PASSWORD` or `UIA IsPassword` when prompting for a secret. Instead,
//! they show a prompt such as `Password:` and either suppress echo or print mask characters.
//! This module identifies terminal windows and embedded IDE terminals and verifies whether typed
//! characters actually echoed in the terminal buffer before allowing AI suggestions or data
//! sharing.

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{
    IUIAutomation, IUIAutomationElement, IUIAutomationTextPattern, IUIAutomationTextPattern2,
    IUIAutomationTextRange, TextPatternRangeEndpoint_Start, TextUnit_Character, UIA_TextPattern2Id,
    UIA_TextPatternId,
};
use windows::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetForegroundWindow};

/// Outcome of verifying typed input inside a terminal buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TerminalCheck {
    /// A password prompt or unsupported/unreadable text pattern: suppress immediately.
    Password,
    /// Typed characters were observed echoed in the terminal buffer.
    Echoed,
    /// Could not yet verify echo (e.g. brief render lag or empty/unmatched buffer).
    Unverified,
}

/// Focus metadata used to decide whether the user is typing in a terminal.
pub struct FocusInfo<'a> {
    pub exe: &'a str,
    pub focus_class: &'a str,
    pub foreground_class: &'a str,
    pub uia_class: &'a str,
    pub uia_name: &'a str,
    pub uia_control_type: &'a str,
}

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

const MASK_CHARS: &[char] = &[
    '*',
    '\u{2022}', // •
    '\u{25CF}', // ●
    '\u{25AA}', // ▪
    '\u{00B7}', // ·
    '\u{25E6}', // ◦
    '\u{26AB}', // ⚫
];

const BOX_BORDER_CHARS: &[char] = &[
    '\u{2502}', // │
    '\u{2503}', // ┃
    '\u{2551}', // ║
    '|',
    '\u{2506}', // ┆
    '\u{2507}', // ┇
    '\u{250A}', // ┊
    '\u{250B}', // ┋
];

const SINGLE_SECRET_TOKENS: &[&str] = &[
    "password",
    "passphrase",
    "passcode",
    "passwd",
    "pin",
    "secret",
    "token",
    "otp",
    "credential",
    "credentials",
    "apikey",
];

const PAIR_SECRET_TOKENS: &[(&str, &str)] = &[
    ("pass", "phrase"),
    ("mat", "khau"),
    ("api", "key"),
    ("private", "key"),
    ("access", "key"),
    ("secret", "key"),
    ("2fa", "code"),
    ("verification", "code"),
    ("authenticator", "code"),
    ("security", "code"),
];

const TRIPLE_SECRET_TOKENS: &[(&str, &str, &str)] = &[
    ("ma", "xac", "nhan"),
    ("ma", "bao", "mat"),
    ("one", "time", "password"),
];

fn exe_basename(exe: &str) -> String {
    exe.trim()
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase()
}

fn is_mask_char(c: char) -> bool {
    MASK_CHARS.contains(&c)
}

fn trim_end_masks_and_ws(s: &str) -> &str {
    s.trim_end_matches(|c: char| c.is_whitespace() || is_mask_char(c))
}

/// Returns true if `info` describes a standalone terminal or an embedded terminal control.
pub fn is_terminal(info: &FocusInfo<'_>) -> bool {
    let exe = exe_basename(info.exe);
    if !exe.is_empty() && TERMINAL_EXES.contains(&exe.as_str()) {
        return true;
    }

    let focus_class = info.focus_class.trim().to_ascii_lowercase();
    let foreground_class = info.foreground_class.trim().to_ascii_lowercase();
    if TERMINAL_CLASSES.contains(&focus_class.as_str())
        || TERMINAL_CLASSES.contains(&foreground_class.as_str())
    {
        return true;
    }

    let uia_class = info.uia_class.trim().to_ascii_lowercase();
    if uia_class == "termcontrol" || uia_class.contains("xterm") {
        return true;
    }

    let uia_control_type = info.uia_control_type.trim().to_ascii_lowercase();
    if uia_control_type == "terminal" {
        return true;
    }

    let uia_name = info.uia_name.trim().to_ascii_lowercase();
    if uia_name == "terminal input" {
        return true;
    }

    if IDE_EXES.contains(&exe.as_str())
        && (uia_name == "terminal"
            || uia_name.starts_with("terminal ")
            || uia_name.starts_with("terminal,")
            || uia_name.contains("terminal input"))
    {
        return true;
    }

    false
}

/// Returns true when `line` looks like a terminal secret/password prompt.
pub fn is_password_prompt(line: &str) -> bool {
    let trimmed = trim_end_masks_and_ws(line);
    let Some(body) = trimmed.strip_suffix(':').or_else(|| trimmed.strip_suffix('\u{203A}')) else {
        return false;
    };
    let normalized = vimek_core::convert::strip_marks(body.trim_end()).to_ascii_lowercase();
    let tokens: Vec<&str> = normalized
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|t| !t.is_empty())
        .collect();
    if tokens.is_empty() {
        return false;
    }
    if tokens.iter().any(|t| SINGLE_SECRET_TOKENS.contains(t)) {
        return true;
    }
    if tokens
        .windows(2)
        .any(|w| PAIR_SECRET_TOKENS.contains(&(w[0], w[1])))
    {
        return true;
    }
    tokens
        .windows(3)
        .any(|w| TRIPLE_SECRET_TOKENS.contains(&(w[0], w[1], w[2])))
}

fn preceding_non_empty_is_prompt(preceding: &[&str], current: &str) -> bool {
    let bare = current.trim_matches(|c: char| {
        c.is_whitespace() || is_mask_char(c) || matches!(c, '>' | '\u{203A}' | '\u{276F}' | ':')
    });
    if !bare.is_empty() {
        return false;
    }
    for &prev in preceding.iter().rev() {
        if !prev.trim().is_empty() {
            return is_password_prompt(prev);
        }
    }
    false
}

/// Returns true when the current line (or the preceding non-empty line when the current line has
/// only a bare prompt or mask characters) is a password prompt.
pub fn is_password_prompt_context(before_caret: &str) -> bool {
    let lines: Vec<&str> = before_caret
        .split('\n')
        .map(|l| l.strip_suffix('\r').unwrap_or(l))
        .collect();
    let Some((&current_line, preceding)) = lines.split_last() else {
        return false;
    };
    is_password_prompt(current_line) || preceding_non_empty_is_prompt(preceding, current_line)
}

fn echo_preceded_by_prompt(preceding: &[&str], matched_prefix: &str) -> bool {
    if is_password_prompt(matched_prefix) {
        return true;
    }
    if let Some((idx, ch)) = matched_prefix
        .char_indices()
        .rfind(|&(_, c)| c == ':' || c == '\u{203A}')
    {
        if is_password_prompt(&matched_prefix[..idx + ch.len_utf8()]) {
            return true;
        }
    }
    preceding_non_empty_is_prompt(preceding, matched_prefix)
}

#[derive(Clone, Copy)]
enum EchoMode {
    CurrentLine,
    ParkedCursor,
}

fn line_ends_with_candidate(line: &str, candidate: &str, mode: EchoMode) -> Option<usize> {
    if candidate.is_empty() {
        return None;
    }
    let cand_chars = candidate.chars().count();
    if matches!(mode, EchoMode::ParkedCursor) && cand_chars < 3 {
        return None;
    }
    let mut end_indices: Vec<usize> = candidate.char_indices().skip(1).map(|(i, _)| i).collect();
    end_indices.push(candidate.len());
    for (char_len, end) in end_indices.into_iter().enumerate().rev() {
        let prefix = &candidate[..end];
        let prefix_chars = char_len + 1;
        if matches!(mode, EchoMode::ParkedCursor)
            && (prefix_chars < 3 || prefix_chars + 1 < cand_chars)
        {
            break;
        }
        if let Some(prefix_start) = line.len().checked_sub(prefix.len()) {
            if line.is_char_boundary(prefix_start) && &line[prefix_start..] == prefix {
                if prefix_chars >= 2 {
                    return Some(prefix_start);
                }
                if matches!(mode, EchoMode::CurrentLine) {
                    let preceding = line[..prefix_start].chars().next_back();
                    if preceding.is_none_or(|c| !c.is_alphabetic()) {
                        return Some(prefix_start);
                    }
                }
            }
        }
    }
    None
}

fn echo_match_start(line: &str, screen: &str, raw: &str, mode: EchoMode) -> Option<usize> {
    let screen_stripped = vimek_core::convert::strip_marks(screen);
    let candidates = [screen, screen_stripped.as_str(), raw];
    let line_stripped = vimek_core::convert::strip_marks(line);

    for (idx, candidate) in candidates.iter().enumerate() {
        if candidate.is_empty() || candidates[..idx].contains(candidate) {
            continue;
        }
        if let Some(start) = line_ends_with_candidate(line, candidate, mode) {
            return Some(start);
        }
        let cand_stripped = vimek_core::convert::strip_marks(candidate);
        if !cand_stripped.is_empty() {
            if let Some(stripped_start) =
                line_ends_with_candidate(&line_stripped, &cand_stripped, mode)
            {
                let char_pos = line_stripped[..stripped_start].chars().count();
                let orig_start = line
                    .char_indices()
                    .nth(char_pos)
                    .map(|(i, _)| i)
                    .unwrap_or(line.len());
                return Some(orig_start);
            }
        }
    }
    None
}

fn trim_trailing_box_borders(mut s: &str) -> &str {
    loop {
        let next = s.trim_end_matches(|c: char| c.is_whitespace() || BOX_BORDER_CHARS.contains(&c));
        if next.len() == s.len() {
            return next;
        }
        s = next;
    }
}

/// Classifies terminal text before the caret against the current typed chunk (`screen` / `raw`).
pub fn classify_terminal_text(before_caret: Option<&str>, screen: &str, raw: &str) -> TerminalCheck {
    let Some(text) = before_caret else {
        return TerminalCheck::Password;
    };
    if text.is_empty() {
        return TerminalCheck::Unverified;
    }
    if is_password_prompt_context(text) {
        return TerminalCheck::Password;
    }

    let lines: Vec<&str> = text
        .split('\n')
        .map(|l| l.strip_suffix('\r').unwrap_or(l))
        .collect();
    let Some((&current_line, preceding)) = lines.split_last() else {
        return TerminalCheck::Unverified;
    };
    if screen.is_empty() {
        return TerminalCheck::Unverified;
    }

    if let Some(last_buf_char) = current_line.chars().next_back() {
        if is_mask_char(last_buf_char) && screen.chars().next_back() != Some(last_buf_char) {
            return TerminalCheck::Unverified;
        }
    }

    if let Some(start) = echo_match_start(current_line, screen, raw, EchoMode::CurrentLine) {
        if echo_preceded_by_prompt(preceding, &current_line[..start]) {
            return TerminalCheck::Password;
        }
        return TerminalCheck::Echoed;
    }

    // Parked-cursor TUI fallback (e.g. Ink/Claude Code where the VT cursor sits on a footer line).
    if !current_line.trim_end().ends_with(':') && screen.chars().count() >= 3 {
        let start_idx = preceding.len().saturating_sub(8);
        for idx in (start_idx..preceding.len()).rev() {
            let trimmed = trim_trailing_box_borders(preceding[idx]);
            if trimmed.is_empty() || is_password_prompt(trimmed) {
                continue;
            }
            if let Some(start) = echo_match_start(trimmed, screen, raw, EchoMode::ParkedCursor) {
                if echo_preceded_by_prompt(&preceding[..idx], &trimmed[..start]) {
                    return TerminalCheck::Password;
                }
                return TerminalCheck::Echoed;
            }
        }
    }

    TerminalCheck::Unverified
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
    if let Ok(text2) = element.GetCurrentPatternAs::<IUIAutomationTextPattern2>(UIA_TextPattern2Id) {
        let mut active = Default::default();
        range = text2.GetCaretRange(&mut active).ok();
    }
    if range.is_none() {
        if let Ok(text) = element.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId) {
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
    before.GetText(512).ok().map(|bstr| String::from_utf16_lossy(&bstr))
}

/// Returns true when the currently focused control is a terminal (or cannot be inspected).
/// Data sharing checks focus only once after focus settles, whereas terminal password prompts
/// can appear asynchronously later (e.g. `ssh`, `git push`), so terminals are never collected.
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
