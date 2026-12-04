//! Settings shared by the resident process and the settings window, stored as JSON in
//! `%APPDATA%\VIMEK\settings.json`.

pub use vimek_desktop::settings::*;

#[cfg(test)]
mod tests {
    use super::*;
    use vimek_core::InputMethod;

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
        assert_eq!(
            std::fs::read_to_string(path.with_extension("json.bak")).unwrap(),
            "{ not json"
        );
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
        assert_eq!(
            Hotkey {
                modifiers: 1 | 8,
                key: 0x5A
            }
            .label(),
            "Ctrl + Shift + Z"
        );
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
            for (destination, expected_method, expected_ai_only, expected_ai_suggest) in
                typing_contract_cases()
            {
                let mut settings = Settings::default();
                settings.method = source_method;
                settings.ai_only = source_ai_only;
                settings.ai_suggest = source_ai_suggest;
                assert_eq!(settings.typing(), source);

                settings.set_typing(destination);

                assert_eq!(settings.method, expected_method, "{source:?} -> {destination:?}");
                assert_eq!(settings.ai_only, expected_ai_only, "{source:?} -> {destination:?}");
                assert_eq!(
                    settings.ai_suggest, expected_ai_suggest,
                    "{source:?} -> {destination:?}"
                );
                assert_eq!(settings.typing(), destination, "{source:?} -> {destination:?}");
            }
        }
    }

    #[test]
    fn typing_contract_all_modes_order() {
        assert_eq!(
            Typing::ALL,
            [
                Typing::Ai,
                Typing::TelexAi,
                Typing::VniAi,
                Typing::Telex,
                Typing::Vni
            ]
        );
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
        for (mode, expected_method, expected_ai_only, expected_ai_suggest) in
            typing_contract_cases()
        {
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
    use vimek_core::InputMethod;

    #[test]
    fn telex_variants_map_to_methods_and_labels() {
        assert_eq!(
            TelexVariant::ALL,
            [
                TelexVariant::Standard,
                TelexVariant::Simple1,
                TelexVariant::Simple2
            ]
        );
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
                if typing == Typing::TelexAi {
                    assert!(settings.typing_label().contains("AI"));
                }
            }
        }
    }

    #[test]
    fn typing_families_reset_methods_and_ignore_telex_variant_changes() {
        for typing in [
            Typing::Telex,
            Typing::TelexAi,
            Typing::Vni,
            Typing::VniAi,
            Typing::Ai,
        ] {
            assert_eq!(
                typing.is_telex(),
                matches!(typing, Typing::Telex | Typing::TelexAi)
            );
        }
        for variant in TelexVariant::ALL {
            for (typing, method) in [
                (Typing::Vni, InputMethod::Vni),
                (Typing::VniAi, InputMethod::Vni),
                (Typing::Ai, InputMethod::Telex),
            ] {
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
        for (name, method, variant) in [
            ("SimpleTelex1", InputMethod::SimpleTelex1, TelexVariant::Simple1),
            ("SimpleTelex2", InputMethod::SimpleTelex2, TelexVariant::Simple2),
        ] {
            for ai_suggest in [false, true] {
                let json = format!(r#"{{"method":"{name}","ai_suggest":{ai_suggest}}}"#);
                let settings: Settings = serde_json::from_str(&json).unwrap();
                assert_eq!(settings.method, method);
                assert_eq!(settings.telex_variant(), variant);
                assert_eq!(
                    settings.typing(),
                    if ai_suggest {
                        Typing::TelexAi
                    } else {
                        Typing::Telex
                    }
                );
                let restored: Settings =
                    serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
                assert_eq!(restored, settings);
            }
        }
    }
}
