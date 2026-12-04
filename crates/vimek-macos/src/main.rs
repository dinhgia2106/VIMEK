//! VIMEK for macOS.
//!
//! One executable inside `VIMEK.app/Contents/MacOS/VIMEK`, two roles:
//! - Default (no `--settings`): lightweight resident menu bar daemon (`CGEventTap`, `NSStatusItem`,
//!   Unix socket IPC, optional InputMethodKit `VIMEK-IME.app` server, AI suggestions, updates).
//! - `--settings [--page <name>]`: dedicated Control Panel window process (`egui` / `eframe`).

use vimek_macos::{ime, resident, ui};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |flag: &str| args.iter().any(|a| a == flag);
    let value = |flag: &str| {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };

    if has("--settings") {
        std::process::exit(ui::run(value("--page").unwrap_or_default()));
    }
    if has("--install-ime") {
        match ime::register::install_interactive() {
            Ok(()) => std::process::exit(0),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
    }
    if has("--uninstall-ime") {
        match ime::register::uninstall_interactive() {
            Ok(()) => std::process::exit(0),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
    }

    let code = resident::run(resident::Options {
        show_settings: !has("--startup"),
        replace: has("--replace"),
    });
    std::process::exit(code);
}
