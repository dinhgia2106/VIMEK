//! Platform-independent terminal detection and password-input verification.
//!
//! Terminals do not mark secret prompts as password fields. Instead, they show a prompt such as
//! `Password:` and either suppress echo or print mask characters. This module classifies text
//! captured before the caret against the typed chunk so both Windows (UIA) and macOS (AXUIElement)
//! apply identical protection rules.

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

const MASK_CHARS: &[char] = &[
    '*',
    '\u{2022}', // bullet
    '\u{25CF}', // black circle
    '\u{25AA}', // black small square
    '\u{00B7}', // middle dot
    '\u{25E6}', // white bullet
    '\u{26AB}', // medium black circle
];

const BOX_BORDER_CHARS: &[char] = &[
    '\u{2502}', // box drawings light vertical
    '\u{2503}', // box drawings heavy vertical
    '\u{2551}', // box drawings double vertical
    '|',
    '\u{2506}',
    '\u{2507}',
    '\u{250A}',
    '\u{250B}',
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

/// Returns true if `info` describes a standalone terminal or an embedded terminal control,
/// using platform-specific executable/bundle lists.
pub fn is_terminal_with(
    info: &FocusInfo<'_>,
    terminal_exes: &[&str],
    terminal_classes: &[&str],
    ide_exes: &[&str],
) -> bool {
    let exe = exe_basename(info.exe);
    if !exe.is_empty() && terminal_exes.contains(&exe.as_str()) {
        return true;
    }

    let focus_class = info.focus_class.trim().to_ascii_lowercase();
    let foreground_class = info.foreground_class.trim().to_ascii_lowercase();
    if terminal_classes.contains(&focus_class.as_str())
        || terminal_classes.contains(&foreground_class.as_str())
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

    if ide_exes.contains(&exe.as_str())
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
    let Some(body) = trimmed
        .strip_suffix(':')
        .or_else(|| trimmed.strip_suffix('\u{203A}'))
    else {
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
