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

/// The ways of typing offered in the settings and the tray: Telex or VNI, each with or without
/// AI suggestions, or AI alone. Stored as `method`, `ai_suggest` and `ai_only`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Typing {
    Ai,
    TelexAi,
    VniAi,
    Telex,
    Vni,
}

impl Typing {
    pub const ALL: [Typing; 5] = [Typing::Ai, Typing::TelexAi, Typing::VniAi, Typing::Telex, Typing::Vni];

    pub fn name(self) -> &'static str {
        match self {
            Typing::Ai => "AI",
            Typing::TelexAi => "Telex + AI",
            Typing::VniAi => "VNI + AI",
            Typing::Telex => "Telex",
            Typing::Vni => "VNI",
        }
    }

    pub fn has_ai(self) -> bool {
        !matches!(self, Typing::Telex | Typing::Vni)
    }

    pub fn is_telex(self) -> bool {
        matches!(self, Typing::Telex | Typing::TelexAi)
    }
}

/// Telex sub-option: standard Telex, Simple Telex 1, or Simple Telex 2.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TelexVariant {
    Standard,
    Simple1,
    Simple2,
}

impl TelexVariant {
    pub const ALL: [TelexVariant; 3] = [TelexVariant::Standard, TelexVariant::Simple1, TelexVariant::Simple2];

    pub fn name(self) -> &'static str {
        match self {
            TelexVariant::Standard => "Telex",
            TelexVariant::Simple1 => "Telex đơn giản 1",
            TelexVariant::Simple2 => "Telex đơn giản 2",
        }
    }

    pub fn method(self) -> InputMethod {
        match self {
            TelexVariant::Standard => InputMethod::Telex,
            TelexVariant::Simple1 => InputMethod::SimpleTelex1,
            TelexVariant::Simple2 => InputMethod::SimpleTelex2,
        }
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
    /// Typing "AI": keys reach the screen as typed, without Telex or VNI, and AI suggestions add
    /// the marks. `ai_suggest` is on with it.
    pub ai_only: bool,
    pub ai_personalize: bool,
    pub ai_suggest_port: u16,
    // IME (TSF)
    pub ime_enabled: bool,
    pub ime_underline: bool,
    pub ime_fallback_hook: bool,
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
            ai_only: false,
            ai_personalize: true,
            ai_suggest_port: 8765,
            ime_enabled: false,
            ime_underline: true,
            ime_fallback_hook: true,
            check_updates: true,
            sharing: vimek_insights::Sharing::default(),
            convert: ConvertSettings::default(),
        }
    }
}

impl Settings {
    /// The way of typing chosen.
    pub fn typing(&self) -> Typing {
        match (self.ai_only, self.method == InputMethod::Vni, self.ai_suggest) {
            (true, _, _) => Typing::Ai,
            (false, true, true) => Typing::VniAi,
            (false, true, false) => Typing::Vni,
            (false, false, true) => Typing::TelexAi,
            (false, false, false) => Typing::Telex,
        }
    }

    /// AI alone reads the keys as Telex does, so suggestions are chosen with 1-5.
    /// Switching between `Telex` and `Telex + AI` preserves the chosen Telex variant.
    pub fn set_typing(&mut self, typing: Typing) {
        self.ai_only = typing == Typing::Ai;
        self.ai_suggest = typing.has_ai();
        self.method = match typing {
            Typing::VniAi | Typing::Vni => InputMethod::Vni,
            Typing::Ai => InputMethod::Telex,
            Typing::TelexAi | Typing::Telex => match self.method {
                InputMethod::SimpleTelex1 | InputMethod::SimpleTelex2 => self.method,
                _ => InputMethod::Telex,
            },
        };
    }

    pub fn telex_variant(&self) -> TelexVariant {
        match self.method {
            InputMethod::SimpleTelex1 => TelexVariant::Simple1,
            InputMethod::SimpleTelex2 => TelexVariant::Simple2,
            _ => TelexVariant::Standard,
        }
    }

    pub fn set_telex_variant(&mut self, variant: TelexVariant) {
        if self.typing().is_telex() {
            self.method = variant.method();
        }
    }

    pub fn typing_label(&self) -> &'static str {
        match (self.typing(), self.telex_variant()) {
            (Typing::Telex, TelexVariant::Simple1) => "Telex đơn giản 1",
            (Typing::Telex, TelexVariant::Simple2) => "Telex đơn giản 2",
            (Typing::TelexAi, TelexVariant::Simple1) => "Telex đơn giản 1 + AI",
            (Typing::TelexAi, TelexVariant::Simple2) => "Telex đơn giản 2 + AI",
            (typing, _) => typing.name(),
        }
    }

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
            // Typing "AI" turns composition off, as English does; text expansion still belongs
            // to Vietnamese there.
            macro_in_english: self.macro_in_english || (self.ai_only && self.vietnamese),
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
        match serde_json::from_str::<Settings>(&text) {
            Ok(mut s) => {
                // A file edited by hand: "AI" always suggests and reads keys as Telex does.
                if s.ai_only {
                    s.set_typing(Typing::Ai);
                }
                s
            }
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
    fn typing_round_trip() {
        let mut s = Settings::default();
        assert_eq!(s.typing(), Typing::Telex);
        for t in Typing::ALL {
            s.set_typing(t);
            assert_eq!(s.typing(), t);
            assert_eq!(s.ai_suggest, t.has_ai());
        }
        s.method = InputMethod::SimpleTelex1;
        s.ai_only = false;
        s.ai_suggest = true;
        assert_eq!(s.typing(), Typing::TelexAi);
    }

    #[test]
    fn hotkey_labels() {
        assert_eq!(Hotkey::CTRL_ALT.label(), "Ctrl + Alt");
        assert_eq!(Hotkey { modifiers: 1 | 8, key: 0x5A }.label(), "Ctrl + Shift + Z");
    }

    fn typing_contract_cases() -> [(Typing, InputMethod, bool, bool); 5] {
        [
            (Typing::Ai, InputMethod::Telex, true, true),
            (Typing::TelexAi, InputMethod::Telex, false, true),
            (Typing::VniAi, InputMethod::Vni, false, true),
            (Typing::Telex, InputMethod::Telex, false, false),
            (Typing::Vni, InputMethod::Vni, false, false),
        ]
    }

    #[test]
    fn typing_contract_transition_matrix() {
        for (source, source_method, source_ai_only, source_ai_suggest) in typing_contract_cases() {
            for (destination, expected_method, expected_ai_only, expected_ai_suggest) in typing_contract_cases() {
                let mut settings = Settings::default();
                settings.method = source_method;
                settings.ai_only = source_ai_only;
                settings.ai_suggest = source_ai_suggest;
                assert_eq!(settings.typing(), source);

                settings.set_typing(destination);

                assert_eq!(settings.method, expected_method, "{source:?} -> {destination:?}");
                assert_eq!(settings.ai_only, expected_ai_only, "{source:?} -> {destination:?}");
                assert_eq!(settings.ai_suggest, expected_ai_suggest, "{source:?} -> {destination:?}");
                assert_eq!(settings.typing(), destination, "{source:?} -> {destination:?}");
            }
        }
    }

    #[test]
    fn typing_contract_all_modes_order() {
        assert_eq!(Typing::ALL, [Typing::Ai, Typing::TelexAi, Typing::VniAi, Typing::Telex, Typing::Vni]);
    }

    #[test]
    fn typing_contract_names_and_ai_classification() {
        let mut names = std::collections::HashSet::new();
        for (mode, _, _, expected_has_ai) in typing_contract_cases() {
            assert_eq!(mode.has_ai(), expected_has_ai, "{mode:?}");
            assert!(!mode.name().trim().is_empty(), "{mode:?} needs a name");
            assert!(names.insert(mode.name()), "{mode:?} repeats a name");
        }
    }

    #[test]
    fn typing_contract_default_and_missing_ai_only() {
        assert!(!Settings::default().ai_only);
        let settings: Settings = serde_json::from_str("{}").unwrap();
        assert!(!settings.ai_only);
    }

    #[test]
    fn typing_contract_legacy_simple_telex_json() {
        for (json, expected_mode, expected_ai_suggest) in [
            (r#"{"method":"SimpleTelex1","ai_suggest":true}"#, Typing::TelexAi, true),
            (r#"{"method":"SimpleTelex1","ai_suggest":false}"#, Typing::Telex, false),
        ] {
            let settings: Settings = serde_json::from_str(json).unwrap();
            assert_eq!(settings.method, InputMethod::SimpleTelex1);
            assert!(!settings.ai_only);
            assert_eq!(settings.ai_suggest, expected_ai_suggest);
            assert_eq!(settings.typing(), expected_mode);
        }
    }

    #[test]
    fn typing_contract_serde_round_trip_all_modes() {
        for (mode, expected_method, expected_ai_only, expected_ai_suggest) in typing_contract_cases() {
            let mut settings = Settings::default();
            settings.set_typing(mode);
            assert_eq!(settings.method, expected_method, "{mode:?}");
            assert_eq!(settings.ai_only, expected_ai_only, "{mode:?}");
            assert_eq!(settings.ai_suggest, expected_ai_suggest, "{mode:?}");

            let json = serde_json::to_string(&settings).unwrap();
            let restored: Settings = serde_json::from_str(&json).unwrap();
            assert_eq!(restored.method, expected_method, "{mode:?}");
            assert_eq!(restored.ai_only, expected_ai_only, "{mode:?}");
            assert_eq!(restored.ai_suggest, expected_ai_suggest, "{mode:?}");
            assert_eq!(restored.typing(), mode, "{mode:?}");
            assert_eq!(restored, settings, "{mode:?}");
        }
    }
}

#[cfg(test)]
mod independent_contract_tests {
    use super::*;

    #[test]
    fn telex_variants_map_to_methods_and_labels() {
        assert_eq!(TelexVariant::ALL, [TelexVariant::Standard, TelexVariant::Simple1, TelexVariant::Simple2]);
        for (variant, method, label) in [
            (TelexVariant::Standard, InputMethod::Telex, "Telex"),
            (TelexVariant::Simple1, InputMethod::SimpleTelex1, "Telex đơn giản 1"),
            (TelexVariant::Simple2, InputMethod::SimpleTelex2, "Telex đơn giản 2"),
        ] {
            assert_eq!(variant.method(), method);
            assert_eq!(variant.name(), label);
            let mut settings = Settings::default();
            settings.set_typing(Typing::Telex);
            settings.set_telex_variant(variant);
            assert_eq!(settings.method, method);
            assert_eq!(settings.telex_variant(), variant);
            assert_eq!(settings.typing_label(), label);
            for typing in [Typing::TelexAi, Typing::Telex, Typing::TelexAi] {
                settings.set_typing(typing);
                assert_eq!(settings.typing(), typing);
                assert_eq!(settings.method, method);
                assert_eq!(settings.telex_variant(), variant);
                assert!(settings.typing_label().contains(label));
                if typing == Typing::TelexAi { assert!(settings.typing_label().contains("AI")); }
            }
        }
    }

    #[test]
    fn typing_families_reset_methods_and_ignore_telex_variant_changes() {
        for typing in [Typing::Telex, Typing::TelexAi, Typing::Vni, Typing::VniAi, Typing::Ai] {
            assert_eq!(typing.is_telex(), matches!(typing, Typing::Telex | Typing::TelexAi));
        }
        for variant in TelexVariant::ALL {
            for (typing, method) in [(Typing::Vni, InputMethod::Vni),
                (Typing::VniAi, InputMethod::Vni), (Typing::Ai, InputMethod::Telex)] {
                let mut settings = Settings::default();
                settings.set_typing(Typing::Telex);
                settings.set_telex_variant(variant);
                settings.set_typing(typing);
                assert_eq!(settings.typing(), typing);
                assert_eq!(settings.method, method);
                let unchanged = settings.clone();
                for ignored in TelexVariant::ALL {
                    settings.set_telex_variant(ignored);
                    assert_eq!(settings, unchanged);
                }
                settings.set_typing(Typing::Telex);
                assert_eq!(settings.method, InputMethod::Telex);
                assert_eq!(settings.telex_variant(), TelexVariant::Standard);
            }
        }
    }

    #[test]
    fn legacy_simple_telex_json_loads_with_the_correct_variant() {
        for (name, method, variant) in [("SimpleTelex1", InputMethod::SimpleTelex1, TelexVariant::Simple1),
            ("SimpleTelex2", InputMethod::SimpleTelex2, TelexVariant::Simple2)] {
            for ai_suggest in [false, true] {
                let json = format!(r#"{{"method":"{name}","ai_suggest":{ai_suggest}}}"#);
                let settings: Settings = serde_json::from_str(&json).unwrap();
                assert_eq!(settings.method, method);
                assert_eq!(settings.telex_variant(), variant);
                assert_eq!(settings.typing(), if ai_suggest { Typing::TelexAi } else { Typing::Telex });
                let restored: Settings = serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
                assert_eq!(restored, settings);
            }
        }
    }
}
