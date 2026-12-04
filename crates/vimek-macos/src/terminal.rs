//! macOS terminal detection and password-input verification via Accessibility (`AXUIElement`).
//!
//! Pure text classification lives in `vimek_desktop::terminal_core`.

pub use vimek_desktop::terminal_core::{
    classify_terminal_text, is_password_prompt, is_password_prompt_context, FocusInfo,
    TerminalCheck,
};

const MACOS_TERMINAL_APPS: &[&str] = &[
    "com.apple.terminal",
    "terminal",
    "com.googlecode.iterm2",
    "iterm2",
    "iterm",
    "dev.warp.warp-stable",
    "dev.warp.warp-preview",
    "warp",
    "net.kovidgoyal.kitty",
    "kitty",
    "org.alacritty",
    "io.alacritty",
    "alacritty",
    "com.github.wez.wezterm",
    "wezterm",
    "wezterm-gui",
    "com.mitchellh.ghostty",
    "ghostty",
    "co.zeit.hyper",
    "hyper",
    "org.tabby",
    "tabby",
    "com.termius-dmg.mac",
    "termius",
    "com.vandyke.securecrt",
    "securecrt",
    "com.raphaelamorim.rio",
    "rio",
    "org.electerm.electerm",
    "electerm",
    "dev.commandline.waveterm",
    "waveterm",
    "com.panic.prompt",
    "com.royalapplications.royaltsx",
];

const MACOS_TERMINAL_CLASSES: &[&str] = &[
    "axterminal",
    "tty",
    "xterm",
];

const MACOS_IDE_APPS: &[&str] = &[
    "com.microsoft.vscode",
    "com.microsoft.vscodeinsiders",
    "code",
    "visual studio code",
    "com.todesktop.230313mzl4w4u92",
    "cursor",
    "com.exafunction.windsurf",
    "windsurf",
    "com.google.antigravity",
    "antigravity",
    "com.vscodium",
    "vscodium",
    "dev.zed.zed",
    "zed",
    "com.apple.dt.xcode",
    "xcode",
    "com.jetbrains.intellij",
    "com.jetbrains.intellij.ce",
    "com.jetbrains.pycharm",
    "com.jetbrains.pycharm.ce",
    "com.jetbrains.webstorm",
    "com.jetbrains.rider",
    "com.jetbrains.clion",
    "com.jetbrains.goland",
    "com.jetbrains.phpstorm",
    "com.jetbrains.rustrover",
    "com.jetbrains.datagrip",
    "com.google.android.studio",
];

/// Returns true if `info` describes a standalone macOS terminal or an embedded IDE terminal.
pub fn is_terminal(info: &FocusInfo<'_>) -> bool {
    vimek_desktop::terminal_core::is_terminal_with(
        info,
        MACOS_TERMINAL_APPS,
        MACOS_TERMINAL_CLASSES,
        MACOS_IDE_APPS,
    )
}

/// Checks either bundle identifier or app name alongside Accessibility focus attributes.
pub fn is_terminal_app(
    bundle_id: &str,
    app_name: &str,
    ax_role: &str,
    ax_subrole: &str,
    ax_identifier: &str,
    ax_title_or_desc: &str,
) -> bool {
    let check_exe = |exe: &str| {
        is_terminal(&FocusInfo {
            exe,
            focus_class: ax_role,
            foreground_class: ax_subrole,
            uia_class: ax_identifier,
            uia_name: ax_title_or_desc,
            uia_control_type: ax_role,
        })
    };
    check_exe(bundle_id) || (!app_name.is_empty() && check_exe(app_name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_macos_terminals_and_ide_embedded_terminals() {
        assert!(is_terminal_app("com.apple.Terminal", "Terminal", "", "", "", ""));
        assert!(is_terminal_app("com.googlecode.iterm2", "iTerm2", "", "", "", ""));
        assert!(is_terminal_app("com.mitchellh.ghostty", "Ghostty", "", "", "", ""));
        assert!(is_terminal_app(
            "com.microsoft.VSCode",
            "Code",
            "AXTextArea",
            "",
            "",
            "Terminal 1, zsh"
        ));
        assert!(!is_terminal_app(
            "com.microsoft.VSCode",
            "Code",
            "AXTextArea",
            "",
            "",
            "main.rs"
        ));
        assert!(!is_terminal_app("com.apple.Notes", "Notes", "AXTextArea", "", "", ""));
    }
}
