use super::*;

const MASK_CHARS: [char; 7] = ['*', '•', '●', '▪', '·', '◦', '⚫'];

fn focus_info(exe: &str) -> FocusInfo<'_> {
    FocusInfo {
        exe,
        focus_class: "",
        foreground_class: "",
        uia_class: "",
        uia_name: "",
        uia_control_type: "",
    }
}

fn assert_classification(
    before_caret: Option<&str>,
    screen: &str,
    raw: &str,
    expected: TerminalCheck,
) {
    assert_eq!(
        classify_terminal_text(before_caret, screen, raw),
        expected,
        "before_caret={before_caret:?}, screen={screen:?}, raw={raw:?}"
    );
}

// Terminal identification uses each independent source of focus information.

#[test]
fn all_standalone_terminal_executables_are_recognized_by_basename() {
    let executables = [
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

    for exe in executables {
        for path in [
            exe.to_owned(),
            exe.to_ascii_uppercase(),
            format!(r"C:\Program Files\Terminal\{}", exe.to_ascii_uppercase()),
            format!("/opt/terminal/{exe}"),
        ] {
            assert!(is_terminal(&focus_info(&path)), "executable={path:?}");
        }
    }
}

#[test]
fn terminal_window_classes_are_recognized_in_either_window() {
    for class in [
        "ConsoleWindowClass",
        "CASCADIA_HOSTING_WINDOW_CLASS",
        "mintty",
        "PuTTY",
        "VirtualConsoleClass",
        "VirtualConsoleClassGhost",
    ] {
        for variant in [class.to_owned(), class.to_ascii_uppercase(), class.to_ascii_lowercase()] {
            let mut info = focus_info("unknown.exe");
            info.focus_class = &variant;
            assert!(is_terminal(&info), "focus_class={variant:?}");

            info.focus_class = "OrdinaryChildWindow";
            info.foreground_class = &variant;
            assert!(is_terminal(&info), "foreground_class={variant:?}");
        }
    }
}

#[test]
fn embedded_terminal_controls_do_not_require_a_known_executable() {
    for class in ["TermControl", "tErMcOnTrOl", "xterm", "XTERM", "widget-xTeRm-input"] {
        let mut info = focus_info("unknown.exe");
        info.uia_class = class;
        assert!(is_terminal(&info), "uia_class={class:?}");
    }

    for control_type in ["terminal", "TeRmInAl"] {
        let mut info = focus_info("unknown.exe");
        info.uia_control_type = control_type;
        assert!(is_terminal(&info), "uia_control_type={control_type:?}");
    }

    for name in ["Terminal input", "tErMiNaL InPuT"] {
        let mut info = focus_info("unknown.exe");
        info.uia_name = name;
        assert!(is_terminal(&info), "uia_name={name:?}");
    }
}

#[test]
fn every_known_ide_accepts_the_documented_terminal_names() {
    for exe in [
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
    ] {
        for name in [
            "terminal",
            "  TeRmInAl\t",
            "Terminal PowerShell",
            "terminal, bash",
            "terminal,pwsh",
            "Session: TERMINAL INPUT - bash",
        ] {
            for path in [
                exe.to_owned(),
                format!(r"C:\IDE\{}", exe.to_ascii_uppercase()),
                format!("/opt/ide/{exe}"),
            ] {
                let mut info = focus_info(&path);
                info.uia_name = name;
                assert!(is_terminal(&info), "exe={path:?}, uia_name={name:?}");
            }
        }
    }
}

#[test]
fn ordinary_apps_and_ide_editor_names_are_not_terminals() {
    for exe in ["", "chrome.exe", "notepad.exe", "unknown.exe"] {
        for name in ["", "terminal", "terminal bash", "terminal.rs", "Editor - terminal.rs"] {
            let mut info = focus_info(exe);
            info.uia_name = name;
            assert!(!is_terminal(&info), "exe={exe:?}, uia_name={name:?}");
        }
    }

    for exe in ["code.exe", "cursor.exe", "idea64.exe"] {
        for name in [
            "",
            "terminal.rs",
            "Editor - terminal.rs",
            "terminalized",
            "my terminal",
        ] {
            let mut info = focus_info(exe);
            info.uia_name = name;
            assert!(!is_terminal(&info), "exe={exe:?}, uia_name={name:?}");
        }
    }
}

#[test]
fn terminal_identifiers_require_the_documented_boundaries() {
    for exe in [
        "notcmd.exe",
        "cmd.exe.bak",
        "my-pwsh.exe",
        r"C:\cmd.exe\notepad.exe",
        "/opt/pwsh.exe/notepad.exe",
    ] {
        assert!(!is_terminal(&focus_info(exe)), "executable={exe:?}");
    }

    for class in ["ConsoleWindowClassExtra", "NotPuTTY", "TermControl"] {
        let mut info = focus_info("notepad.exe");
        info.focus_class = class;
        info.foreground_class = class;
        assert!(!is_terminal(&info), "window_class={class:?}");
    }

    let mut info = focus_info("notepad.exe");
    info.uia_class = "TermControls";
    info.uia_control_type = "terminal editor";
    info.uia_name = "Terminal inputs";
    assert!(!is_terminal(&info));
}

// Prompt tests cover token boundaries, normalization, and suffix grammar.

#[test]
fn every_single_word_secret_token_is_recognized() {
    for token in [
        "password", "passphrase", "passcode", "passwd", "pin", "secret", "token", "otp",
        "credential", "credentials", "apikey",
    ] {
        for terminator in [':', '›'] {
            for prompt in [
                format!("{token}{terminator}"),
                format!("Please enter your {}{terminator} \t", token.to_ascii_uppercase()),
                format!("[{token}]{terminator} ***"),
            ] {
                assert!(is_password_prompt(&prompt), "prompt={prompt:?}");
            }
        }
    }
}

#[test]
fn every_secret_pair_and_triple_is_recognized() {
    for phrase in [
        "pass phrase",
        "mat khau",
        "api key",
        "private key",
        "access key",
        "secret key",
        "2fa code",
        "verification code",
        "authenticator code",
        "security code",
        "ma xac nhan",
        "ma bao mat",
        "one time password",
    ] {
        for terminator in [':', '›'] {
            let prompt = format!("Enter {}{terminator} ", phrase.to_ascii_uppercase());
            assert!(is_password_prompt(&prompt), "prompt={prompt:?}");
        }
    }
}

#[test]
fn vietnamese_prompt_diacritics_and_case_are_normalized() {
    for prompt in [
        "Mật khẩu: ",
        "MẬT KHẨU› ●●",
        "Nhập mật khẩu: ",
        "Mã xác nhận: ",
        "MÃ XÁC NHẬN› ",
        "Nhập mã bảo mật: ",
        "MÃ BẢO MẬT: ⚫⚫",
    ] {
        assert!(is_password_prompt(prompt), "prompt={prompt:?}");
    }
}

#[test]
fn secret_phrases_use_adjacent_ascii_alphanumeric_tokens() {
    for prompt in [
        "API-key:",
        "private_key:",
        "pass/phrase:",
        "2FA-code:",
        "Mã-xác-nhận:",
        "Mật\t  khẩu:",
        "security (code):",
    ] {
        assert!(is_password_prompt(prompt), "prompt={prompt:?}");
    }

    for prompt in [
        "pass extra phrase:",
        "mat extra khau:",
        "api extra key:",
        "private extra key:",
        "access extra key:",
        "2fa extra code:",
        "verification extra code:",
        "authenticator extra code:",
        "security extra code:",
        "ma extra xac nhan:",
        "ma xac extra nhan:",
        "ma extra bao mat:",
        "ma bao extra mat:",
    ] {
        assert!(!is_password_prompt(prompt), "prompt={prompt:?}");
    }
}

#[test]
fn every_supported_mask_can_follow_either_prompt_terminator() {
    for mask in MASK_CHARS {
        for terminator in [':', '›'] {
            for suffix in [format!("{mask}"), format!(" \t{mask}{mask} \t{mask}  ")] {
                let prompt = format!("Password{terminator}{suffix}");
                assert!(is_password_prompt(&prompt), "prompt={prompt:?}");
            }
        }
    }

    assert!(is_password_prompt("Password: *•●▪·◦⚫ \t"));
}

#[test]
fn secret_tokens_are_not_substrings_of_ordinary_words() {
    for prompt in [
        "ping:",
        "bypass: ",
        "opinion: ",
        "spin: ",
        "passwords:",
        "mypassword:",
        "password123:",
        "tokenizer:",
        "credentialed:",
        "apikeys:",
        "verification codes:",
        "api keyboard:",
        "username: ***",
        "port› ●●",
    ] {
        assert!(!is_password_prompt(prompt), "prompt={prompt:?}");
    }
}

#[test]
fn prompts_require_a_valid_terminator_and_only_masks_or_whitespace_after_it() {
    for line in [
        "",
        " \t",
        ":",
        "› ***",
        "Enter password",
        "Password ***",
        "Password?",
        "Password> ",
        r"PS C:\Users\password>",
        "Password❯ ",
        "Password: visible",
        "Password: ***x",
        "Password: ***?",
        "Password› ***>",
        "Password: ____",
    ] {
        assert!(!is_password_prompt(line), "line={line:?}");
    }
}

// Context checks distinguish an active prompt from earlier scrollback.

#[test]
fn current_line_password_prompts_work_with_lf_and_crlf() {
    for text in [
        "Password:",
        "Password:\r",
        "ordinary output\nMật khẩu: ",
        "ordinary output\r\nMã xác nhận› ●●\r",
        "PS C:\\> command\r\nPassword: \t",
    ] {
        assert!(is_password_prompt_context(text), "context={text:?}");
    }
}

#[test]
fn blank_masked_and_bare_prompt_lines_can_follow_a_password_prompt() {
    for separator in ["\n", "\r\n"] {
        for current in ["", " \t", "> ", "› ", "❯ ", ": ", " > › ❯ : \t"] {
            let text = format!("Enter password:{separator}{current}");
            assert!(is_password_prompt_context(&text), "context={text:?}");
        }

        for mask in MASK_CHARS {
            let text = format!("Mật khẩu:{separator}> {mask}{mask} \t");
            assert!(is_password_prompt_context(&text), "context={text:?}");
        }
    }
}

#[test]
fn context_skips_empty_preceding_lines_but_stops_at_the_last_nonempty_line() {
    for text in ["Password:\n\n> ", "Password:\r\n\r\n❯ "] {
        assert!(is_password_prompt_context(text), "context={text:?}");
    }

    for text in [
        "Password:\nOperation completed\n> ",
        "Password:\r\nOperation completed\r\n",
        "Password:\n****\n> ",
        "Password:\nPS C:\\> git status",
        "Password:\r\nPS C:\\> git status\r",
        "Password:\nvisible",
        "Password:\n***x",
    ] {
        assert!(!is_password_prompt_context(text), "context={text:?}");
    }
}

#[test]
fn empty_and_nonsecret_contexts_do_not_become_password_prompts() {
    for text in [
        "",
        "\n",
        "\r\n",
        "> ",
        "****",
        "output\n> ",
        "Username:\n****",
        "Enter password\n> ",
        "Password?\r\n❯ ",
        "PS C:\\Users\\password>\n",
    ] {
        assert!(!is_password_prompt_context(text), "context={text:?}");
    }
}

// Classification tests assert precedence as well as individual outcomes.

#[test]
fn unsupported_text_pattern_fails_closed_regardless_of_echo_inputs() {
    for (screen, raw) in [("", ""), ("hello", "hello"), ("tiếng", "tieengs")] {
        assert_classification(None, screen, raw, TerminalCheck::Password);
    }
}

#[test]
fn an_empty_text_pattern_is_unverified() {
    for (screen, raw) in [("", ""), ("hello", "hello"), ("•", "a")] {
        assert_classification(Some(""), screen, raw, TerminalCheck::Unverified);
    }
}

#[test]
fn active_password_context_takes_precedence_over_echo_and_empty_screen() {
    for text in [
        "Password:",
        "Enter token› ***",
        "Mật khẩu:\r\n> ",
        "Password:\n****",
        "Mã xác nhận:\r\n❯ ●●",
    ] {
        for (screen, raw) in [("", ""), ("***", "***"), ("●●", "secret"), ("d", "d")] {
            assert_classification(Some(text), screen, raw, TerminalCheck::Password);
        }
    }
}

#[test]
fn current_line_echo_after_a_secret_prompt_fails_closed() {
    for (text, screen, raw) in [
        ("Password: hunter2", "hunter2", "hunter2"),
        ("Mật khẩu: tiếng", "tiếng", "tieengs"),
        ("API key› secret", "secret", "secret"),
        ("Password: hunt", "hunter2", "hunter2"),
        ("Password: tieengs", "tiếng", "tieengs"),
        ("Mật khẩu: tiêng", "tiếng", "tieengs"),
    ] {
        assert_classification(Some(text), screen, raw, TerminalCheck::Password);
    }
}

#[test]
fn the_last_echoed_word_of_a_multiword_passphrase_fails_closed() {
    for (text, screen, raw) in [
        ("Password: correct horse", "horse", "horse"),
        ("Mật khẩu› một hai ba", "ba", "ba"),
    ] {
        assert_classification(Some(text), screen, raw, TerminalCheck::Password);
    }
}

#[test]
fn a_boxed_multiword_passphrase_fails_closed_when_only_its_last_word_is_echoed() {
    assert_classification(
        Some("│ Password: correct horse │\nfooter"),
        "horse",
        "horse",
        TerminalCheck::Password,
    );
}

#[test]
fn multiline_echo_immediately_after_a_secret_prompt_fails_closed() {
    for (text, screen, raw) in [
        ("Enter password:\r\n> hunter2", "hunter2", "hunter2"),
        ("Enter password:\n> hunter2", "hunter2", "hunter2"),
        ("Password:\nvisible", "visible", "visible"),
        ("Mật khẩu:\r\n❯ tiếng", "tiếng", "tieengs"),
        ("Enter password:\r\n> hunt", "hunter2", "hunter2"),
    ] {
        assert_classification(Some(text), screen, raw, TerminalCheck::Password);
    }
}

#[test]
fn parked_cursor_echo_after_a_bare_prompt_checks_the_preceding_secret_prompt() {
    for prompt in ["Enter password:", "Mật khẩu:"] {
        for separator in ["\n", "\r\n"] {
            for glyph in ['>', '›', '❯', ':'] {
                let text = format!("{prompt}{separator}{glyph} hunter2{separator}footer");
                assert_classification(Some(&text), "hunter2", "hunter2", TerminalCheck::Password);
            }
        }
    }
}

#[test]
fn a_shell_drive_colon_does_not_turn_echoed_command_arguments_into_secrets() {
    for text in ["PS C:\\> git status", "Password:\nPS C:\\> git status"] {
        assert_classification(Some(text), "status", "status", TerminalCheck::Echoed);
    }
}

#[test]
fn parked_cursor_box_echo_after_a_secret_prompt_fails_closed() {
    for border in ['│', '┃', '║', '|', '┆', '┇', '┊', '┋'] {
        for separator in ["\n", "\r\n"] {
            let text = format!("{border} Password: hunter2 {border}{separator}footer");
            assert_classification(Some(&text), "hunter2", "hunter2", TerminalCheck::Password);
        }
    }

    for (text, screen, raw) in [
        ("│ Mật khẩu: tiếng │\nfooter", "tiếng", "tieengs"),
        ("│ API key› secret │\r\nfooter", "secret", "secret"),
        ("│ Password: hunter │\nfooter", "hunter2", "hunter2"),
    ] {
        assert_classification(Some(text), screen, raw, TerminalCheck::Password);
    }
}

#[test]
fn echoed_secret_detection_does_not_change_the_prompt_helper_contracts() {
    assert!(!is_password_prompt("Password: visible"));
    assert!(!is_password_prompt_context("Password:\nvisible"));

    for text in ["Password: visible", "Password:\nvisible"] {
        assert_classification(Some(text), "visible", "visible", TerminalCheck::Password);
    }

    for text in ["Username: visible", "Username:\n> visible"] {
        assert_classification(Some(text), "visible", "visible", TerminalCheck::Echoed);
    }
}

#[test]
fn an_empty_screen_cannot_be_verified_using_raw_or_scrollback() {
    for text in ["PS> hello", "PS> hello\nfooter", " "] {
        assert_classification(Some(text), "", "hello", TerminalCheck::Unverified);
    }
}

#[test]
fn current_line_echo_matches_screen_raw_and_unaccented_screen() {
    for (text, screen, raw) in [
        ("hello", "hello", ""),
        ("PS> hello", "hello", "hello"),
        ("PS> tieengs", "tiếng", "tieengs"),
        ("PS> tieng", "tiếng", "unrelated"),
        ("PS> ma xac nhan", "mã xác nhận", "unrelated"),
        ("PS> tiếng Việt", "tiếng Việt", "tieengs Vieetj"),
        ("PS> dd", "đ", "dd"),
    ] {
        assert_classification(Some(text), screen, raw, TerminalCheck::Echoed);
    }
}

#[test]
fn current_line_echo_accepts_nonempty_prefixes_during_render_lag() {
    for (text, screen, raw) in [
        ("PS> hel", "hello", "hello"),
        ("PS> h", "hello", "hello"),
        ("PS> tiee", "tiếng", "tieengs"),
        ("PS> tien", "tiếng", "unrelated"),
        ("PS> tiếng V", "tiếng Việt", "unrelated"),
        ("PS> tiêng", "tiếng", "tieengs"),
        ("PS> đ", "đường", "unrelated"),
        ("PS> ế", "ếch", "unrelated"),
    ] {
        assert_classification(Some(text), screen, raw, TerminalCheck::Echoed);
    }
}

#[test]
fn vietnamese_echo_comparison_handles_multibyte_boundaries_without_panicking() {
    for (text, screen) in [
        ("PS> tiếng", "tiêng"),
        ("PS> tiêng", "tiếng"),
        ("PS> mật khẩu", "mat khau"),
        ("PS> đường", "duong"),
        ("PS> đườ", "đường"),
        ("PS> ắ", "ắng"),
    ] {
        assert_classification(Some(text), screen, "", TerminalCheck::Echoed);
    }

    for (text, screen) in [("PS> khác", "tiếng"), ("PS> ộ", "ắ"), ("PS> 😀", "tiếng")] {
        assert_classification(Some(text), screen, "", TerminalCheck::Unverified);
    }
}

#[test]
fn a_single_echo_character_requires_a_non_alphabetic_left_boundary() {
    for text in ["d", "PS> d", ">d", "7d", "_d", "😀d", "PS> đ"] {
        let screen = if text.ends_with('đ') { "đ" } else { "d" };
        assert_classification(Some(text), screen, "", TerminalCheck::Echoed);
    }

    for (text, screen) in [
        ("Enter password", "d"),
        ("word", "d"),
        ("ad", "d"),
        ("ộd", "d"),
        ("ađ", "đ"),
        ("PS> word", "delta"),
    ] {
        assert_classification(Some(text), screen, "", TerminalCheck::Unverified);
    }
}

#[test]
fn the_single_character_boundary_rule_also_applies_to_raw_prefixes() {
    assert_classification(Some("PS> x"), "é", "xyz", TerminalCheck::Echoed);
    assert_classification(Some("prefix"), "é", "xyz", TerminalCheck::Unverified);
    assert_classification(Some("PS> xe"), "xeon", "", TerminalCheck::Echoed);
}

#[test]
fn echo_must_match_at_the_end_of_the_current_line() {
    for (text, screen, raw) in [
        ("PS> hello world", "hello", "hello"),
        ("PS> ell", "hello", "hello"),
        ("PS> unrelated", "hello", "xyz"),
        ("PS> hello!", "hello", "hello"),
    ] {
        assert_classification(Some(text), screen, raw, TerminalCheck::Unverified);
    }
}

#[test]
fn current_line_selection_and_echo_handle_crlf() {
    for text in ["PS> hello\r", "old output\r\nPS> hello", "old output\r\nPS> hello\r"] {
        assert_classification(Some(text), "hello", "hello", TerminalCheck::Echoed);
    }

    assert_classification(
        Some("PS> hello\r\nStatus:"),
        "hello",
        "hello",
        TerminalCheck::Unverified,
    );
}

#[test]
fn a_trailing_mask_mismatch_blocks_both_echo_and_tui_fallback() {
    for mask in MASK_CHARS {
        let current = format!("PS> visible{mask}");
        let raw = format!("visible{mask}");
        assert_classification(Some(&current), "visible", &raw, TerminalCheck::Unverified);

        let text = format!("PS> visible\nfooter {mask}");
        assert_classification(Some(&text), "visible", &raw, TerminalCheck::Unverified);

        let different_mask = if mask == '*' { '•' } else { '*' };
        let screen = format!("visible{different_mask}");
        assert_classification(Some(&current), &screen, &raw, TerminalCheck::Unverified);
    }
}

#[test]
fn matching_trailing_mask_characters_can_be_verified_as_echo() {
    for mask in MASK_CHARS {
        let screen = format!("visible{mask}");
        let text = format!("PS> {screen}");
        assert_classification(Some(&text), &screen, "", TerminalCheck::Echoed);
    }
}

// A parked cursor may leave the visible input in one of eight earlier lines.

#[test]
fn parked_cursor_fallback_recognizes_input_inside_each_box_border() {
    for border in ['│', '┃', '║', '|', '┆', '┇', '┊', '┋'] {
        for separator in ["\n", "\r\n"] {
            let text = format!("{border} > hello   {border} \t{separator}footer");
            assert_classification(Some(&text), "hello", "hello", TerminalCheck::Echoed);
        }
    }

    assert_classification(
        Some("│ > hello │┃║|┆┇┊┋ \t\nfooter"),
        "hello",
        "hello",
        TerminalCheck::Echoed,
    );
}

#[test]
fn parked_cursor_fallback_verifies_full_or_all_but_one_character_echo() {
    for (line, screen, raw) in [
        ("│ > tieengs │", "tiếng", "tieengs"),
        ("│ > tieng │", "tiếng", "unrelated"),
        ("│ > tiêng │", "tiếng", "tieengs"),
        ("│ > hell │", "hello", "hello"),
        ("│ > tieeng │", "tiếng", "tieengs"),
        ("│ > đườn │", "đường", ""),
        ("│ > tiếng Việt │", "tiếng Việt", ""),
        ("│ > tiếng Việ │", "tiếng Việt", ""),
        ("│ > abc │", "abc", ""),
        ("│ > abc │", "unrelated", "abcd"),
        ("│ > tie │", "tiế", "unrelated"),
    ] {
        let text = format!("{line}\nfooter");
        assert_classification(Some(&text), screen, raw, TerminalCheck::Echoed);
    }
}

#[test]
fn parked_cursor_fallback_checks_prefix_limits_for_each_candidate() {
    for (text, screen, raw) in [
        ("> hell\nfooter", "hello", "hello"),
        ("> đườn\nfooter", "đường", ""),
        ("> tieeng\nfooter", "tiếng", "tieengs"),
        ("> abc\nfooter", "abc", ""),
        ("> tiếng V\nfooter", "tiếng Việt", "tiếng Vi"),
        ("> tiếng Vi\nfooter", "tiếng Việt", "tiếng Vi"),
    ] {
        assert_classification(Some(text), screen, raw, TerminalCheck::Echoed);
    }

    // Without a shorter raw candidate, these prefixes omit more than one character.
    for text in ["> tiếng V\nfooter", "> tiếng Vi\nfooter"] {
        assert_classification(Some(text), "tiếng Việt", "", TerminalCheck::Unverified);
    }
}

#[test]
fn parked_cursor_fallback_reaches_eight_preceding_lines_but_not_nine() {
    for distance in 1..=9 {
        let mut lines = vec!["> hello".to_owned()];
        for _ in 1..distance {
            lines.push("status".to_owned());
        }
        lines.push("footer".to_owned());
        let text = lines.join("\n");
        let expected = if distance <= 8 {
            TerminalCheck::Echoed
        } else {
            TerminalCheck::Unverified
        };
        assert_classification(Some(&text), "hello", "hello", expected);
    }
}

#[test]
fn skipped_empty_lines_still_count_toward_the_eight_line_limit() {
    let within_limit = format!("> hello{}footer", "\n".repeat(8));
    let outside_limit = format!("> hello{}footer", "\n".repeat(9));
    assert_classification(Some(&within_limit), "hello", "hello", TerminalCheck::Echoed);
    assert_classification(Some(&outside_limit), "hello", "hello", TerminalCheck::Unverified);
}

#[test]
fn parked_cursor_fallback_skips_empty_borders_and_password_prompt_lines() {
    assert_classification(
        Some("> hello\nPassword:\n\n│   │\nfooter"),
        "hello",
        "hello",
        TerminalCheck::Echoed,
    );

    for (text, screen) in [
        ("Password:\nfooter", "Password:"),
        ("Password: ***\nfooter", "Password: ***"),
        ("Mật khẩu› ●●\r\nfooter", "Mật khẩu› ●●"),
        ("│ Password: *** │\nfooter", "Password: ***"),
    ] {
        assert_classification(Some(text), screen, screen, TerminalCheck::Unverified);
    }
}

#[test]
fn a_colon_terminated_current_line_disables_only_the_tui_fallback() {
    for footer in ["Status:", "Status: \t", "Status:\r"] {
        let text = format!("> hello\n{footer}");
        assert_classification(Some(&text), "hello", "hello", TerminalCheck::Unverified);
    }

    assert_classification(Some("Status:"), "Status:", "", TerminalCheck::Echoed);
    assert_classification(Some("> hello\nStatus›"), "hello", "hello", TerminalCheck::Echoed);
}

#[test]
fn parked_cursor_fallback_requires_three_screen_candidate_and_prefix_characters() {
    for (text, screen, raw) in [
        ("> h\nfooter", "h", "h"),
        ("> h\nfooter", "hello", "hello"),
        ("> đ\nfooter", "đ", "dd"),
        ("> đ\nfooter", "đường", ""),
        ("> hello\nfooter", "h", "hello"),
        ("> x\nfooter", "hello", "xyz"),
        ("> he\nfooter", "hello", ""),
        ("> đư\nfooter", "đường", ""),
        ("> ab\nfooter", "abc", ""),
        ("> ab\nfooter", "ab", "ab"),
        ("> hello\nfooter", "ab", "hello"),
        ("> ab\nfooter", "hello", "ab"),
        ("> abc\nfooter", "ab", "abc"),
        ("> đư\nfooter", "đư", ""),
    ] {
        assert_classification(Some(text), screen, raw, TerminalCheck::Unverified);
    }
}

#[test]
fn parked_cursor_fallback_rejects_prefixes_missing_more_than_one_character() {
    for (text, screen, raw) in [
        ("> hel\nfooter", "hello", "hello"),
        ("> tiee\nfooter", "tiếng", "tieengs"),
        ("> đườ\nfooter", "đường", ""),
        ("> abc\nfooter", "unrelated", "abcde"),
        ("│ > hel │\nfooter", "hello", "hello"),
        ("│ > tiee │\r\nfooter", "tiếng", "tieengs"),
    ] {
        assert_classification(Some(text), screen, raw, TerminalCheck::Unverified);
    }
}

#[test]
fn a_nonmatching_buffer_remains_unverified() {
    for (text, screen, raw) in [
        ("PS> ", "hello", "hello"),
        ("unrelated\nfooter", "hello", "hello"),
        ("│   │\nfooter", "hello", "hello"),
        ("Enter password", "d", "d"),
        ("Password:\nPS C:\\> git status", "hello", "hello"),
    ] {
        assert_classification(Some(text), screen, raw, TerminalCheck::Unverified);
    }
}
