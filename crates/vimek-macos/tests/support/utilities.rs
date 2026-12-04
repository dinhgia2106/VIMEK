//! Independent utility contracts derived from public APIs and the macOS user guide.

use std::io::{self, Cursor};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use vimek_desktop::settings::{Hotkey, ModifierLabels};
use vimek_desktop::sha256::{hex_lower, sha256_bytes, sha256_file, sha256_hex, Sha256};
use vimek_insights::{categorize, is_excluded, Category};
use vimek_macos::{browser, games, ipc, system, terminal, update};

struct TestDirectory(PathBuf);

impl TestDirectory {
    fn new(label: &str) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "vimek-contract-{label}-{}-{nonce}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TestDirectory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn unicode_chunks(steps: &[system::InjectStep]) -> Vec<&[u16]> {
    steps.iter().filter_map(|step| match step {
        system::InjectStep::Unicode(units) => Some(units.as_slice()),
        _ => None,
    }).collect()
}

#[test]
fn text_injection_preserves_utf16_and_never_splits_surrogates() {
    let text = "Tiếng Việt 🦀🇻🇳 a\u{301} 𝄞 終";
    for budget in [2, 3, 4, 7, system::MAX_UNICODE_CHUNK_UTF16, 20] {
        let steps = system::build_text_steps(0, text, budget);
        let chunks = unicode_chunks(&steps);
        assert!(!chunks.is_empty(), "budget {budget}");
        for chunk in &chunks {
            assert!(!chunk.is_empty());
            assert!(chunk.len() <= budget, "UTF-16 budget {budget}");
            assert!(String::from_utf16(chunk).is_ok(), "split surrogate: {chunk:?}");
        }
        let joined: Vec<_> = chunks.into_iter().flatten().copied().collect();
        assert_eq!(joined, text.encode_utf16().collect::<Vec<_>>());
    }
}

#[test]
fn tiny_text_budgets_still_preserve_complete_unicode_scalars() {
    for budget in [0, 1] {
        let steps = system::build_text_steps(0, "A🦀B", budget);
        let chunks = unicode_chunks(&steps);
        assert!(chunks.iter().all(|chunk| String::from_utf16(chunk).is_ok()));
        assert_eq!(
            chunks.into_iter().flatten().copied().collect::<Vec<_>>(),
            "A🦀B".encode_utf16().collect::<Vec<_>>()
        );
    }
}

#[test]
fn text_injection_respects_boundaries_and_explicit_navigation_keys() {
    use system::InjectStep::*;
    assert_eq!(system::build_text_steps(0, "", 16), Vec::<system::InjectStep>::new());
    assert_eq!(system::build_text_steps(3, "", 16), vec![Backspaces(3)]);
    assert_eq!(
        system::build_text_steps(2, "ab\n\tcd", 2),
        vec![Backspaces(2), Unicode(vec![97, 98]), Return, Tab, Unicode(vec![99, 100])]
    );
    assert_eq!(system::build_text_steps(0, "\n\n\t", 16), vec![Return, Return, Tab]);
    let steps = system::build_text_steps(0, "123456789012345🦀", 16);
    assert_eq!(unicode_chunks(&steps).iter().map(|s| s.len()).collect::<Vec<_>>(), vec![15, 2]);
}

#[test]
fn launch_agent_escapes_executable_as_xml_text() {
    let exe = "/Applications/VIMEK & <test> \"quoted\" 'single'.app/Contents/MacOS/VIMEK";
    let xml = system::launch_agent_plist(exe);
    assert!(xml.contains("<plist"));
    assert!(xml.contains("&amp;"));
    assert!(xml.contains("&lt;test&gt;"));
    assert!(!xml.contains(exe));
    assert!(xml.contains("--startup"));
    assert_eq!(system::parse_plist_string(&xml, "Label").as_deref(), Some(system::LAUNCH_AGENT_LABEL));
    assert!(xml.contains("<key>RunAtLoad</key>"));
}

#[test]
fn bundle_root_requires_the_app_contents_macos_layout() {
    assert_eq!(
        system::app_bundle_root(Path::new("/Applications/VIMEK.app/Contents/MacOS/VIMEK")),
        Some(PathBuf::from("/Applications/VIMEK.app"))
    );
    assert_eq!(
        system::app_bundle_root(Path::new("/Users/a/My Apps/VIMEK.app/Contents/MacOS/VIMEK")),
        Some(PathBuf::from("/Users/a/My Apps/VIMEK.app"))
    );
    for bad in ["/usr/local/bin/VIMEK", "/Applications/VIMEK/Contents/MacOS/VIMEK",
        "/Applications/VIMEK.app/MacOS/VIMEK", "/Applications/VIMEK.app/Contents/Resources/VIMEK", ""] {
        assert_eq!(system::app_bundle_root(Path::new(bad)), None, "{bad}");
    }
}

#[test]
fn plist_string_parser_matches_keys_and_decodes_xml_entities() {
    let xml = r#"<?xml version="1.0"?><plist><dict>
        <key>CFBundleName</key><string>Wrong</string>
        <key>CFBundleIdentifier</key>
        <string>vn.test.A&amp;B&lt;C&gt;&quot;D&quot;&apos;E&apos;</string>
        <key>Enabled</key><true/>
        </dict></plist>"#;
    assert_eq!(system::parse_plist_string(xml, "CFBundleIdentifier").as_deref(), Some("vn.test.A&B<C>\"D\"'E'"));
    assert_eq!(system::parse_plist_string(xml, "Missing"), None);
    assert_eq!(system::parse_plist_string(xml, "Enabled"), None);
    assert_eq!(system::parse_plist_string("<key>Id</key><string>unfinished", "Id"), None);
    assert_eq!(system::parse_plist_string("<key>IdExtra</key><string>x</string>", "Id"), None);
}

fn release_json() -> serde_json::Value {
    serde_json::json!({
        "tag_name": "v99.0.0", "draft": false, "prerelease": false,
        "html_url": "https://github.com/dinhgia2106/VIMEK/releases/tag/v99.0.0",
        "assets": [
            {"name":"VIMEK-99.0.0-macOS-x64.zip", "size":100,
             "browser_download_url":"https://github.com/dinhgia2106/VIMEK/releases/download/v99.0.0/VIMEK-99.0.0-macOS-x64.zip"},
            {"name":"VIMEK-99.0.0-macOS-arm64.zip", "size":200,
             "browser_download_url":"https://github.com/dinhgia2106/VIMEK/releases/download/v99.0.0/VIMEK-99.0.0-macOS-arm64.zip"},
            {"name":"SHA256SUMS.txt", "size":300,
             "browser_download_url":"https://github.com/dinhgia2106/VIMEK/releases/download/v99.0.0/SHA256SUMS.txt"}
        ]
    })
}

fn parse_release(value: &serde_json::Value, arch: &str) -> Option<vimek_desktop::ui::ReleaseInfo> {
    update::parse_release_for_platform(&serde_json::to_vec(value).unwrap(), arch)
}

#[test]
fn update_selects_the_exact_requested_macos_architecture() {
    for (arch, size) in [("arm64", 200), ("x64", 100)] {
        let release = parse_release(&release_json(), arch).expect("stable HTTPS release should parse");
        assert_eq!(release.version, "99.0.0");
        assert_eq!(release.zip_name, format!("VIMEK-99.0.0-macOS-{arch}.zip"));
        assert_eq!(release.zip_size, size);
        assert_eq!(
            release.zip_url,
            format!("https://github.com/dinhgia2106/VIMEK/releases/download/v99.0.0/VIMEK-99.0.0-macOS-{arch}.zip")
        );
        assert_eq!(
            release.sums_url,
            "https://github.com/dinhgia2106/VIMEK/releases/download/v99.0.0/SHA256SUMS.txt"
        );
        assert_eq!(release.page_url, "https://github.com/dinhgia2106/VIMEK/releases/tag/v99.0.0");
    }
    assert!(parse_release(&release_json(), "windows").is_none());
}

#[test]
fn update_rejects_drafts_prereleases_and_malformed_metadata() {
    for flag in ["draft", "prerelease"] {
        let mut json = release_json();
        json[flag] = true.into();
        assert!(parse_release(&json, "arm64").is_none(), "{flag}");
    }
    assert!(update::parse_release_for_platform(b"{broken", "arm64").is_none());
    assert!(update::parse_release_for_platform(b"null", "arm64").is_none());
    let mut json = release_json();
    json["tag_name"] = "not-a-version".into();
    assert!(parse_release(&json, "arm64").is_none());
}

#[test]
fn update_requires_both_https_archive_and_https_checksums() {
    for index in [1, 2] {
        for bad in [
            "http://github.com/dinhgia2106/VIMEK/releases/download/v99.0.0/asset",
            "https://example.test/asset",
            "file:///tmp/asset",
            "//example.test/asset",
            "",
        ] {
            let mut json = release_json();
            json["assets"][index]["browser_download_url"] = bad.into();
            assert!(parse_release(&json, "arm64").is_none(), "asset {index}: {bad}");
        }
    }
    let mut json = release_json();
    json["assets"].as_array_mut().unwrap().remove(2);
    assert!(parse_release(&json, "arm64").is_none(), "missing checksums");
}

#[test]
fn update_rejects_wrong_architecture_and_other_platform_archives() {
    for wrong in ["VIMEK-99.0.0-macOS-x64.zip", "VIMEK-99.0.0-Windows-arm64.zip",
        "VIMEK-99.0.0-macOS-arm64.dmg", "VIMEK-99.0.0-macOS-arm64.zip.sig"] {
        let mut json = release_json();
        json["assets"][1]["name"] = wrong.into();
        assert!(parse_release(&json, "arm64").is_none(), "{wrong}");
    }
}

#[test]
fn app_bundle_swap_installs_new_contents() {
    let temp = TestDirectory::new("swap-success");
    let target = temp.path().join("VIMEK.app");
    let staged = temp.path().join("staged.app");
    std::fs::create_dir(&target).unwrap();
    std::fs::create_dir(&staged).unwrap();
    std::fs::write(target.join("version"), "old").unwrap();
    std::fs::write(staged.join("version"), "new").unwrap();
    update::swap_app_bundle(&target, &staged).unwrap();
    assert_eq!(std::fs::read_to_string(target.join("version")).unwrap(), "new");
    assert!(!staged.exists());
}

#[test]
fn app_bundle_swap_error_preserves_the_previous_bundle() {
    let temp = TestDirectory::new("swap-failure");
    let target = temp.path().join("VIMEK.app");
    std::fs::create_dir(&target).unwrap();
    std::fs::write(target.join("version"), "old").unwrap();
    assert!(update::swap_app_bundle(&target, &temp.path().join("missing.app")).is_err());
    assert_eq!(std::fs::read_to_string(target.join("version")).unwrap(), "old");

    // Moving the target aside invalidates this nested source path. Replacement must roll back.
    let nested_stage = target.join("staged.app");
    std::fs::create_dir(&nested_stage).unwrap();
    std::fs::write(nested_stage.join("version"), "new").unwrap();
    assert!(update::swap_app_bundle(&target, &nested_stage).is_err());
    assert_eq!(std::fs::read_to_string(target.join("version")).unwrap(), "old");
    assert_eq!(std::fs::read_to_string(nested_stage.join("version")).unwrap(), "new");
}

#[test]
fn ipc_round_trips_every_command_and_unicode_payload() {
    use ipc::Command::*;
    for command in [Settings, Language, OpenSettings, ConvertClipboard, Quit, ForgetApps, InsightsFlush, InsightsForget] {
        assert_eq!(ipc::Command::from_raw(command as u8), Some(command));
        for payload in ["", "Tiếng Việt 🦀", "{\"page\":\"typing\"}", "embedded\0NUL\nline"] {
            let frame = ipc::encode_message(command, payload).unwrap();
            let mut reader = Cursor::new(&frame);
            assert_eq!(ipc::read_message(&mut reader).unwrap(), (command, payload.to_owned()));
            assert_eq!(reader.position() as usize, frame.len());
        }
    }
    for raw in [0, 9, 127, 255] {
        assert_eq!(ipc::Command::from_raw(raw), None);
    }
}

#[test]
fn ipc_rejects_all_truncated_frames_and_large_payloads() {
    let frame = ipc::encode_message(ipc::Command::Settings, "Tiếng Việt 🦀").unwrap();
    for end in 0..frame.len() {
        assert!(ipc::read_message(&mut Cursor::new(&frame[..end])).is_err(), "truncation at {end}");
    }
    assert!(ipc::encode_message(ipc::Command::Settings, &"x".repeat(1024 * 1024)).is_err());
}

#[test]
fn ipc_reads_exactly_one_frame_and_rejects_invalid_utf8() {
    let first = ipc::encode_message(ipc::Command::Language, "vi").unwrap();
    let second = ipc::encode_message(ipc::Command::OpenSettings, "typing").unwrap();
    let mut combined = first;
    combined.extend(second);
    let mut reader = Cursor::new(combined);
    assert_eq!(ipc::read_message(&mut reader).unwrap(), (ipc::Command::Language, "vi".into()));
    assert_eq!(ipc::read_message(&mut reader).unwrap(), (ipc::Command::OpenSettings, "typing".into()));
    assert_eq!(ipc::read_message(&mut reader).unwrap_err().kind(), io::ErrorKind::UnexpectedEof);
    let mut malformed = ipc::encode_message(ipc::Command::Settings, "a").unwrap();
    *malformed.last_mut().unwrap() = 0xff;
    assert!(ipc::read_message(&mut Cursor::new(malformed)).is_err());
}

#[test]
fn sha256_matches_published_fips_vectors_and_incremental_updates() {
    for (input, expected) in [
        ("", "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"),
        ("abc", "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"),
        ("abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq", "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"),
    ] {
        assert_eq!(sha256_hex(input.as_bytes()), expected);
        assert_eq!(hex_lower(&sha256_bytes(input.as_bytes())), expected);
        for chunk_size in [1, 3, 7, 64] {
            let mut hash = Sha256::new();
            hash.update(&[]);
            for chunk in input.as_bytes().chunks(chunk_size) {
                hash.update(chunk);
                hash.update(&[]);
            }
            assert_eq!(hex_lower(&hash.finalize()), expected, "chunk size {chunk_size}");
        }
    }
    assert_eq!(sha256_hex(&vec![b'a'; 1_000_000]), "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0");
}

#[test]
fn sha256_file_hashes_bytes_and_reports_missing_files() {
    let temp = TestDirectory::new("sha256");
    let file = temp.path().join("bytes");
    std::fs::write(&file, b"abc").unwrap();
    assert_eq!(sha256_file(&file).unwrap(), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    assert_eq!(sha256_file(&temp.path().join("missing")).unwrap_err().kind(), io::ErrorKind::NotFound);
}

#[test]
fn macos_modifier_labels_use_platform_names() {
    assert_eq!(ModifierLabels::MACOS.ctrl, "Control");
    assert_eq!(ModifierLabels::MACOS.alt, "Option");
    assert_eq!(ModifierLabels::MACOS.meta, "Command");
    assert_eq!(ModifierLabels::MACOS.shift, "Shift");
    assert_eq!(Hotkey::CTRL_ALT.label_with(ModifierLabels::MACOS), "Control + Option");
    assert_eq!(Hotkey::CTRL_SHIFT.label_with(ModifierLabels::MACOS), "Control + Shift");
}

#[test]
fn insights_classifies_mac_apps_and_excludes_sensitive_apps() {
    for app in ["com.apple.Safari", "Safari.app", "/Applications/Safari.app"] {
        assert_eq!(categorize(app), Category::Browser, "{app}");
        assert!(!is_excluded(app, &[]));
    }
    for app in ["com.apple.dt.Xcode", "Xcode.app", "/Applications/Xcode.app"] {
        assert_eq!(categorize(app), Category::Code, "{app}");
    }
    assert_eq!(categorize("com.apple.Terminal"), Category::Code);
    for app in ["com.apple.keychainaccess", "Keychain Access.app", "com.agilebits.onepassword7",
        "1Password.app", "com.bitwarden.desktop", "Bitwarden.app", "vn.grazt.vimek", "VIMEK.app", ""] {
        assert!(is_excluded(app, &[]), "sensitive app {app}");
    }
    assert!(is_excluded("Safari.app", &["SAFARI".into()]));
    assert!(!is_excluded("Safari Technology Preview.app", &["Safari".into()]));
}

#[test]
fn browser_identifies_supported_apps_without_matching_arbitrary_names() {
    for (bundle, name) in [("com.apple.Safari", ""), ("com.google.Chrome", ""),
        ("org.mozilla.firefox", ""), ("com.microsoft.edgemac", ""), ("", "Safari"),
        ("com.apple.Spotlight", ""), ("com.raycast.macos", "")] {
        assert!(browser::is_autocomplete_app(bundle, name), "{bundle} / {name}");
    }
    for (bundle, name) in [("", ""), ("com.apple.TextEdit", "TextEdit"),
        ("org.example.safari-helper", "Safari Helper"), ("com.microsoft.VSCode", "Code")] {
        assert!(!browser::is_autocomplete_app(bundle, name), "{bundle} / {name}");
    }
}

#[test]
fn browser_ax_classification_distinguishes_url_bars_from_web_inputs() {
    assert!(browser::is_address_bar_ax("AXTextField", "", "", "Address and Search", ""));
    assert!(browser::is_address_bar_ax("AXTextField", "", "", "", "Address and search bar"));
    assert!(!browser::is_address_bar_ax("AXTextField", "", "email", "Email address", ""));
    assert!(!browser::is_address_bar_ax("AXTextArea", "", "message", "Message", ""));
    let base = vimek_macos::ffi::AxFocusInfo {
        role: "AXTextField".into(), title: "Address and Search".into(),
        sel_location: Some(5), sel_length: Some(0), text_length: Some(5),
        ..Default::default()
    };
    assert_eq!(browser::classify_ax_focus(&base), browser::AddressBarState::AddressBarAtEnd);
    let mut middle = base.clone();
    middle.sel_location = Some(2);
    assert_eq!(browser::classify_ax_focus(&middle), browser::AddressBarState::AddressBarMidText);
    let mut inline_autocomplete = base.clone();
    inline_autocomplete.sel_location = Some(2);
    inline_autocomplete.sel_length = Some(3);
    assert_eq!(browser::classify_ax_focus(&inline_autocomplete), browser::AddressBarState::AddressBarAtEnd);
    let mut mid_selection = base;
    mid_selection.sel_location = Some(1);
    mid_selection.sel_length = Some(2);
    assert_eq!(browser::classify_ax_focus(&mid_selection), browser::AddressBarState::AddressBarMidText);
    assert_eq!(browser::classify_ax_focus(&Default::default()), browser::AddressBarState::NotAddressBar);
}

#[test]
fn terminal_detection_covers_standalone_and_embedded_macos_terminals() {
    for bundle in ["com.apple.Terminal", "com.googlecode.iterm2", "dev.warp.Warp-Stable",
        "net.kovidgoyal.kitty", "org.alacritty", "com.github.wez.wezterm", "com.mitchellh.ghostty"] {
        assert!(terminal::is_terminal_app(bundle, "", "", "", "", ""), "{bundle}");
    }
    assert!(terminal::is_terminal_app("com.microsoft.VSCode", "Code", "AXTextArea", "", "terminal", "Terminal"));
    assert!(!terminal::is_terminal_app("com.apple.TextEdit", "TextEdit", "AXTextArea", "", "", "Document"));
    assert!(!terminal::is_terminal_app("com.microsoft.VSCode", "Code", "AXTextArea", "", "editor", "main.rs"));
}

#[test]
fn terminal_text_classifier_protects_password_prompts_and_verifies_echo() {
    use terminal::TerminalCheck::*;
    for prompt in ["Password:", "[sudo] password for user:", "Enter passphrase for key '/Users/me/.ssh/id_ed25519':"] {
        assert!(terminal::is_password_prompt(prompt), "{prompt}");
        assert_eq!(terminal::classify_terminal_text(Some(prompt), "secret", "secret"), Password);
    }
    assert_eq!(terminal::classify_terminal_text(Some("$ tiếng"), "tiếng", "tieengs"), Echoed);
    assert_eq!(terminal::classify_terminal_text(None, "abc", "abc"), Password);
    assert_eq!(terminal::classify_terminal_text(Some("$ "), "abc", "abc"), Unverified);
    assert!(!terminal::is_password_prompt("$ echo hello"));
}

#[test]
fn games_normalize_names_paths_and_exact_list_matches() {
    assert_eq!(games::normalize_entry("  /Applications/My Game.app  "), "my game");
    assert_eq!(games::normalize_entry(" COM.Example.Game "), "com.example.game");
    let list = vec!["COM.Example.Game".into(), "My Game.app".into()];
    assert!(games::matches_list(&list, "com.example.game", "unrelated"));
    assert!(games::matches_list(&list, "org.other", "My Game"));
    assert!(!games::matches_list(&list, "com.example.game.helper", "My Game Helper"));
    assert!(!games::matches_list(&[], "com.example.game", "My Game"));
    assert!(games::is_known("com.riotgames.leagueoflegends.gameclient", ""));
    assert!(games::is_known("com.valvesoftware.dota2", ""));
    assert!(!games::is_known("com.apple.TextEdit", "TextEdit"));
}
