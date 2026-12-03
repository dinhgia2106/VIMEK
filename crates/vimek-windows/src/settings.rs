//! Settings shared by the resident process and the settings window, stored as JSON in
//! `%APPDATA%\VIMEK\settings.json`.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use vimek_core::{Charset, InputMethod, MacroTable, Options};

/// A shortcut: modifier bits (`vimek_core::shortcut::CONTROL` ...) and an optional virtual key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hotkey {
    pub modifiers: u8,
    /// 0: modifiers only (fires when they are released).
    pub key: u16,
}

impl Hotkey {
    pub const CTRL_ALT: Hotkey = Hotkey { modifiers: 1 | 2, key: 0 };
    pub const CTRL_SHIFT: Hotkey = Hotkey { modifiers: 1 | 8, key: 0 };
    pub const NONE: Hotkey = Hotkey { modifiers: 0, key: 0 };

    pub fn is_set(&self) -> bool {
        self.modifiers != 0
    }

    pub fn label(&self) -> String {
        if !self.is_set() {
            return "Chưa đặt".into();
        }
        let mut parts: Vec<String> = Vec::new();
        for (bit, name) in [(1, "Ctrl"), (2, "Alt"), (4, "Win"), (8, "Shift")] {
            if self.modifiers & bit != 0 {
                parts.push(name.into());
            }
        }
        if self.key != 0 {
            parts.push(key_name(self.key));
        }
        parts.join(" + ")
    }
}

/// A readable name for a virtual key.
pub fn key_name(vk: u16) -> String {
    match vk {
        0x30..=0x39 | 0x41..=0x5A => char::from(vk as u8).to_string(),
        0x70..=0x87 => format!("F{}", vk - 0x6F),
        0x20 => "Space".into(),
        0xC0 => "`".into(),
        0xBD => "-".into(),
        0xBB => "=".into(),
        0xDB => "[".into(),
        0xDD => "]".into(),
        0xDC => "\\".into(),
        0xBA => ";".into(),
        0xDE => "'".into(),
        0xBC => ",".into(),
        0xBE => ".".into(),
        0xBF => "/".into(),
        _ => format!("0x{vk:02X}"),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum CaseMode {
    #[default]
    Keep,
    Upper,
    Lower,
    Sentence,
    Words,
}

impl CaseMode {
    pub const ALL: [CaseMode; 5] = [CaseMode::Keep, CaseMode::Upper, CaseMode::Lower, CaseMode::Sentence, CaseMode::Words];

    pub fn name(self) -> &'static str {
        match self {
            CaseMode::Keep => "Giữ nguyên",
            CaseMode::Upper => "CHỮ HOA",
            CaseMode::Lower => "chữ thường",
            CaseMode::Sentence => "Hoa đầu câu",
            CaseMode::Words => "Hoa Đầu Từ",
        }
    }

    pub fn core(self) -> vimek_core::convert::Case {
        use vimek_core::convert::Case;
        match self {
            CaseMode::Keep => Case::Keep,
            CaseMode::Upper => Case::Upper,
            CaseMode::Lower => Case::Lower,
            CaseMode::Sentence => Case::Sentence,
            CaseMode::Words => Case::Words,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ConvertSettings {
    pub from: Charset,
    pub to: Charset,
    pub case: CaseMode,
    pub strip_marks: bool,
    pub hotkey: Hotkey,
}

impl Default for ConvertSettings {
    fn default() -> Self {
        ConvertSettings { from: Charset::Tcvn3, to: Charset::Unicode, case: CaseMode::Keep, strip_marks: false, hotkey: Hotkey::NONE }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    // Typing
    pub vietnamese: bool,
    pub method: InputMethod,
    pub charset: Charset,
    pub spell_check: bool,
    pub restore_invalid: bool,
    pub modern_tone: bool,
    pub quick_telex: bool,
    pub quick_initial: bool,
    pub quick_final: bool,
    pub allow_foreign_consonants: bool,
    pub auto_capitalize: bool,
    pub escape_restores: bool,
    // Macros
    pub macros_enabled: bool,
    pub macro_in_english: bool,
    pub macro_auto_caps: bool,
    pub macros: Vec<(String, String)>,
    // Switching
    pub switch_hotkey: Hotkey,
    pub sound: bool,
    /// Remember Vietnamese/English per application.
    pub per_app: bool,
    pub app_modes: BTreeMap<String, bool>,
    /// Executables (lowercase, e.g. `code.exe`) where VIMEK always types English.
    pub english_apps: Vec<String>,
    /// Executables where VIMEK lets every key through as it is and fixes the text right after, so
    /// a game sees W/A/S/D while its chat still gets Vietnamese.
    pub game_apps: Vec<String>,
    /// Popular games (`games::KNOWN`) get game mode without being added to `game_apps`.
    pub known_games: bool,
    /// Let keys through when the active keyboard layout is not English.
    pub only_english_layout: bool,
    /// Work around browser address-bar autocomplete swallowing a Backspace.
    pub fix_browser: bool,
    // System
    pub start_with_windows: bool,
    pub run_as_admin: bool,
    // AI suggestions
    pub ai_suggest: bool,
    pub ai_suggest_port: u16,
    /// Check GitHub once a day for a newer release and offer it.
    pub check_updates: bool,
    /// Opt-in anonymous data sharing (`docs/data-sharing.md`).
    pub sharing: vimek_insights::Sharing,
    pub convert: ConvertSettings,
}

impl Default for Settings {
    fn default() -> Self {
        let o = Options::default();
        Settings {
            vietnamese: true,
            method: o.method,
            charset: o.charset,
            spell_check: o.spell_check,
            restore_invalid: o.restore_invalid,
            modern_tone: o.modern_tone,
            quick_telex: o.quick_telex,
            quick_initial: o.quick_initial,
            quick_final: o.quick_final,
            allow_foreign_consonants: o.allow_foreign_consonants,
            auto_capitalize: o.auto_capitalize,
            escape_restores: o.escape_restores,
            macros_enabled: false,
            macro_in_english: false,
            macro_auto_caps: true,
            macros: Vec::new(),
            switch_hotkey: Hotkey::CTRL_ALT,
            sound: true,
            per_app: false,
            app_modes: BTreeMap::new(),
            english_apps: Vec::new(),
            game_apps: Vec::new(),
            known_games: true,
            only_english_layout: true,
            fix_browser: true,
            start_with_windows: false,
            run_as_admin: false,
            ai_suggest: false,
            ai_suggest_port: 8765,
            check_updates: true,
            sharing: vimek_insights::Sharing::default(),
            convert: ConvertSettings::default(),
        }
    }
}

impl Settings {
    pub fn options(&self) -> Options {
        Options {
            method: self.method,
            charset: self.charset,
            spell_check: self.spell_check,
            restore_invalid: self.restore_invalid,
            modern_tone: self.modern_tone,
            quick_telex: self.quick_telex,
            quick_initial: self.quick_initial,
            quick_final: self.quick_final,
            allow_foreign_consonants: self.allow_foreign_consonants,
            auto_capitalize: self.auto_capitalize,
            escape_restores: self.escape_restores,
            macros: self.macros_enabled,
            macro_in_english: self.macro_in_english,
            macro_auto_caps: self.macro_auto_caps,
        }
    }

    pub fn macro_table(&self) -> MacroTable {
        let mut t = MacroTable::new();
        for (k, v) in &self.macros {
            t.insert(k, v);
        }
        t
    }

    pub fn dir() -> PathBuf {
        let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
        base.join("VIMEK")
    }

    pub fn path() -> PathBuf {
        if let Some(p) = std::env::var_os("VIMEK_SETTINGS") {
            return PathBuf::from(p);
        }
        Settings::dir().join("settings.json")
    }

    /// Reads the settings. A file that cannot be read as settings is kept aside as
    /// `settings.json.bak` (never silently overwritten), and the defaults are used.
    pub fn load() -> Settings {
        let path = Settings::path();
        let Ok(text) = std::fs::read_to_string(&path) else { return Settings::default() };
        match serde_json::from_str(&text) {
            Ok(s) => s,
            Err(_) => {
                let _ = std::fs::copy(&path, path.with_extension("json.bak"));
                Settings::default()
            }
        }
    }

    /// Writes atomically: a temporary file, then a rename.
    pub fn save(&self) -> std::io::Result<()> {
        let path = Settings::path();
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(self).map_err(std::io::Error::other)?)?;
        std::fs::rename(&tmp, &path)
    }

    pub fn modified() -> Option<std::time::SystemTime> {
        std::fs::metadata(Settings::path()).and_then(|m| m.modified()).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_round_trip_and_defaults() {
        let mut s = Settings::default();
        s.macros.push(("vn".into(), "Việt Nam".into()));
        s.method = InputMethod::Vni;
        let json = serde_json::to_string(&s).unwrap();
        assert_eq!(serde_json::from_str::<Settings>(&json).unwrap(), s);
        // Missing fields take defaults; unknown ones are ignored.
        let partial: Settings = serde_json::from_str("{\"sound\":false,\"future\":1}").unwrap();
        assert!(!partial.sound && partial.vietnamese);
    }

    #[test]
    fn a_damaged_file_is_kept_aside() {
        let dir = std::env::temp_dir().join(format!("vimek-settings-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.json");
        std::fs::write(&path, "{ not json").unwrap();
        std::env::set_var("VIMEK_SETTINGS", &path);
        let s = Settings::load();
        std::env::remove_var("VIMEK_SETTINGS");
        assert_eq!(s, Settings::default());
        assert_eq!(std::fs::read_to_string(path.with_extension("json.bak")).unwrap(), "{ not json");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn hotkey_labels() {
        assert_eq!(Hotkey::CTRL_ALT.label(), "Ctrl + Alt");
        assert_eq!(Hotkey { modifiers: 1 | 8, key: 0x5A }.label(), "Ctrl + Shift + Z");
    }
}
