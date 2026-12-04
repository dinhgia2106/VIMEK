//! macOS system services: bundle paths, LaunchAgent login startup, surrogate-safe key
//! injection chunking, clipboard, and Accessibility helpers.

use crate::ffi;
use crate::keymap::kvk;
use std::path::{Path, PathBuf};

/// Tag attached to synthetic `CGEvent`s via `kCGEventSourceUserData` so our event tap ignores them.
pub const INJECTED_TAG: i64 = 0x5649_4D4B;
/// Maximum UTF-16 code units per `CGEventKeyboardSetUnicodeString` call (macOS limit is 20).
pub const MAX_UNICODE_CHUNK_UTF16: usize = 16;

/// One step in a key injection sequence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InjectStep {
    DeleteSelection,
    Backspaces(u32),
    Return,
    Tab,
    Unicode(Vec<u16>),
    KeyDown { mac_keycode: u16, flags: u64 },
}

/// Splits `text` into surrogate-pair-safe UTF-16 chunks (`<= max_utf16` code units each) and
/// discrete Return/Tab key presses, matching how macOS apps expect synthetic input.
pub fn build_text_steps(backspaces: usize, text: &str, max_utf16: usize) -> Vec<InjectStep> {
    let limit = max_utf16.max(2);
    let mut steps = Vec::new();
    if backspaces > 0 {
        steps.push(InjectStep::Backspaces(backspaces as u32));
    }
    let mut chunk: Vec<u16> = Vec::new();
    let flush = |chunk: &mut Vec<u16>, steps: &mut Vec<InjectStep>| {
        if !chunk.is_empty() {
            steps.push(InjectStep::Unicode(std::mem::take(chunk)));
        }
    };
    for c in text.chars() {
        match c {
            '\r' => continue,
            '\n' => {
                flush(&mut chunk, &mut steps);
                steps.push(InjectStep::Return);
            }
            '\t' => {
                flush(&mut chunk, &mut steps);
                steps.push(InjectStep::Tab);
            }
            _ => {
                let mut units = [0u16; 2];
                let slice = c.encode_utf16(&mut units);
                if chunk.len() + slice.len() > limit {
                    flush(&mut chunk, &mut steps);
                }
                chunk.extend_from_slice(slice);
            }
        }
    }
    flush(&mut chunk, &mut steps);
    steps
}

/// Executes a sequence of synthetic keyboard steps via Quartz `CGEventPost`.
pub fn emit_steps(steps: &[InjectStep]) {
    for step in steps {
        match step {
            InjectStep::DeleteSelection => ffi::send_delete_selection(),
            InjectStep::Backspaces(n) => ffi::send_backspaces(*n),
            InjectStep::Return => ffi::send_key(kvk::RETURN, 0, false),
            InjectStep::Tab => ffi::send_key(kvk::TAB, 0, false),
            InjectStep::Unicode(u16s) => ffi::send_unicode_chunk(u16s),
            InjectStep::KeyDown { mac_keycode, flags } => ffi::send_key(*mac_keycode, *flags, true),
        }
    }
}

pub fn exe_path() -> PathBuf {
    std::env::current_exe().unwrap_or_else(|_| PathBuf::from("VIMEK"))
}

/// Returns `.../VIMEK.app` if `exe` sits at `.../VIMEK.app/Contents/MacOS/<bin>`.
pub fn app_bundle_root(exe: &Path) -> Option<PathBuf> {
    let macos_dir = exe.parent()?;
    if macos_dir.file_name()?.to_str()? != "MacOS" {
        return None;
    }
    let contents_dir = macos_dir.parent()?;
    if contents_dir.file_name()?.to_str()? != "Contents" {
        return None;
    }
    let bundle = contents_dir.parent()?;
    let ext = bundle.extension()?.to_str()?;
    ext.eq_ignore_ascii_case("app").then(|| bundle.to_path_buf())
}

/// Base directory for user data (`~/Library/Application Support/VIMEK`).
pub fn app_support_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("VIMEK_DATA_DIR") {
        return PathBuf::from(d);
    }
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    home.join("Library")
        .join("Application Support")
        .join("VIMEK")
}

/// Directory containing AI suggestion models (`suggest/models`).
/// Checks `VIMEK.app/Contents/Resources/suggest/models` first, then beside the executable.
pub fn suggest_models_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    if let Some(bundle) = app_bundle_root(&exe) {
        let bundled = bundle
            .join("Contents")
            .join("Resources")
            .join("suggest")
            .join("models");
        if bundled.is_dir() {
            return Some(bundled);
        }
    }
    let beside = exe.parent()?.join("suggest").join("models");
    Some(beside)
}

/// Path to `libonnxruntime.dylib`: checks `Contents/Frameworks/` first in a `.app` bundle,
/// then beside the executable.
pub fn onnx_runtime_path() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let beside = exe.with_file_name("libonnxruntime.dylib");
    if beside.is_file() {
        return Some(beside);
    }
    if let Some(bundle) = app_bundle_root(&exe) {
        let fw = bundle
            .join("Contents")
            .join("Frameworks")
            .join("libonnxruntime.dylib");
        return Some(fw);
    }
    Some(beside)
}

/// Path to the bundled `VIMEK-IME.app` inside `VIMEK.app/Contents/Helpers/` (falling back to
/// `Contents/Resources/` or beside the executable).
pub fn bundled_ime_app_path() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    if let Some(bundle) = app_bundle_root(&exe) {
        let helpers = bundle.join("Contents").join("Helpers").join("VIMEK-IME.app");
        if helpers.is_dir() {
            return Some(helpers);
        }
        let legacy = bundle.join("Contents").join("Resources").join("VIMEK-IME.app");
        if legacy.is_dir() {
            return Some(legacy);
        }
    }
    let beside = exe.parent()?.join("VIMEK-IME.app");
    beside.is_dir().then_some(beside)
}

/// Standard user installation path for macOS InputMethodKit bundles:
/// `~/Library/Input Methods/VIMEK-IME.app`.
pub fn installed_ime_app_path() -> PathBuf {
    if let Some(over) = std::env::var_os("VIMEK_IMK_INSTALL_DIR") {
        return PathBuf::from(over).join("VIMEK-IME.app");
    }
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    home.join("Library")
        .join("Input Methods")
        .join("VIMEK-IME.app")
}

// ---------------------------------------------------------------- LaunchAgent (Start at login)

pub const LAUNCH_AGENT_LABEL: &str = "vn.grazt.vimek";

pub fn launch_agent_path() -> PathBuf {
    if let Some(dir) = std::env::var_os("VIMEK_LAUNCH_AGENTS_DIR") {
        return PathBuf::from(dir).join(format!("{LAUNCH_AGENT_LABEL}.plist"));
    }
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    home.join("Library")
        .join("LaunchAgents")
        .join(format!("{LAUNCH_AGENT_LABEL}.plist"))
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// Generates a per-user macOS LaunchAgent property list launching VIMEK at login with `--startup`.
pub fn launch_agent_plist(exe: &str) -> String {
    let exe = xml_escape(exe);
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>{LAUNCH_AGENT_LABEL}</string>
    <key>ProgramArguments</key>
    <array>
        <string>{exe}</string>
        <string>--startup</string>
    </array>
    <key>RunAtLoad</key>
    <true/>
    <key>KeepAlive</key>
    <false/>
    <key>ProcessType</key>
    <string>Interactive</string>
</dict>
</plist>
"#
    )
}

pub fn set_startup(enabled: bool) -> std::io::Result<()> {
    let path = launch_agent_path();
    if enabled {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let exe = exe_path();
        let xml = launch_agent_plist(&exe.to_string_lossy());
        let tmp = path.with_extension("plist.tmp");
        std::fs::write(&tmp, xml)?;
        std::fs::rename(&tmp, &path)?;
    } else if path.exists() {
        let _ = std::fs::remove_file(&path);
    }
    Ok(())
}

// ---------------------------------------------------------------- Clipboard & OS helpers

pub fn clipboard_text() -> Option<String> {
    ffi::clipboard_get()
}

pub fn set_clipboard_text(text: &str) -> bool {
    ffi::clipboard_set(text)
}

pub fn open_url(url: &str) -> bool {
    ffi::open_url(url)
}

pub fn accessibility_trusted(prompt: bool) -> bool {
    let trusted = ffi::accessibility_trusted(prompt);
    crate::state::set_accessibility_trusted(trusted);
    trusted
}

pub fn open_accessibility_settings() -> bool {
    ffi::open_accessibility_settings()
}

pub fn bundle_id_from_app_path(path: &Path) -> Option<String> {
    if let Some(id) = ffi::bundle_id_of_app(&path.to_string_lossy()) {
        if !id.is_empty() {
            return Some(id);
        }
    }
    // Fallback: parse XML Info.plist directly (works in cross-platform unit tests too).
    let plist = path.join("Contents").join("Info.plist");
    let text = std::fs::read_to_string(plist).ok()?;
    parse_plist_string(&text, "CFBundleIdentifier")
}

/// Extracts a `<string>` value immediately following `<key>{key}</key>` in an XML Apple property list.
pub fn parse_plist_string(xml: &str, key: &str) -> Option<String> {
    let needle = format!("<key>{key}</key>");
    let idx = xml.find(&needle)?;
    let rest = xml[idx + needle.len()..].trim_start();
    let after = rest.strip_prefix("<string>")?;
    let end_tag = after.find("</string>")?;
    let val = xml_unescape(after[..end_tag].trim());
    (!val.is_empty()).then_some(val)
}

fn xml_unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(pos) = rest.find('&') {
        out.push_str(&rest[..pos]);
        let after = &rest[pos + 1..];
        if let Some(semi) = after.find(';') {
            match &after[..semi] {
                "amp" => out.push('&'),
                "lt" => out.push('<'),
                "gt" => out.push('>'),
                "quot" => out.push('"'),
                "apos" => out.push('\''),
                _ => {
                    out.push('&');
                    out.push_str(&after[..=semi]);
                }
            }
            rest = &after[semi + 1..];
        } else {
            out.push('&');
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_steps_split_long_text_without_breaking_surrogate_pairs() {
        // Emoji uses 2 UTF-16 code units; with limit 3 we must never split a surrogate pair.
        let steps = build_text_steps(2, "a😀b\nc\td", 3);
        assert_eq!(
            steps,
            vec![
                InjectStep::Backspaces(2),
                InjectStep::Unicode("a😀".encode_utf16().collect()),
                InjectStep::Unicode("b".encode_utf16().collect()),
                InjectStep::Return,
                InjectStep::Unicode("c".encode_utf16().collect()),
                InjectStep::Tab,
                InjectStep::Unicode("d".encode_utf16().collect()),
            ]
        );
    }

    #[test]
    fn launch_agent_escapes_special_characters() {
        let xml = launch_agent_plist("/Applications/VIMEK & Test.app/Contents/MacOS/VIMEK");
        assert!(xml.contains("<string>vn.grazt.vimek</string>"));
        assert!(xml.contains("/Applications/VIMEK &amp; Test.app/Contents/MacOS/VIMEK"));
        assert!(xml.contains("<string>--startup</string>"));
        assert!(xml.contains("<key>RunAtLoad</key>"));
    }

    #[test]
    fn detects_app_bundle_root() {
        let p = Path::new("/Applications/VIMEK.app/Contents/MacOS/VIMEK");
        assert_eq!(app_bundle_root(p), Some(PathBuf::from("/Applications/VIMEK.app")));
        assert_eq!(app_bundle_root(Path::new("/usr/local/bin/VIMEK")), None);
    }

    #[test]
    fn parses_xml_plist_bundle_id() {
        let xml = "<dict><key>CFBundleIdentifier</key>\n<string>com.apple.Safari</string></dict>";
        assert_eq!(
            parse_plist_string(xml, "CFBundleIdentifier"),
            Some("com.apple.Safari".into())
        );
    }
}

