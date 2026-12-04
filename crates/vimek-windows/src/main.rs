//! VIMEK for Windows.
//!
//! One executable, two roles: without arguments it is the resident input method (keyboard hook
//! and tray); with `--settings` it is the settings window, a separate process so the resident one
//! stays small.
#![windows_subsystem = "windows"]

mod browser;
mod games;
mod glyph;
mod hook;
mod icons;
mod ime;
mod insights;
mod ipc;
mod keymap;
mod net;
mod resident;
mod settings;
mod state;
mod suggest;
mod system;
mod terminal;
mod theme;
mod ui;
mod update;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |flag: &str| args.iter().any(|a| a == flag);
    let value = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned();
    if has("--settings") {
        std::process::exit(ui::run(value("--page").unwrap_or_default()));
    }
    if has("--register-ime-system") {
        let code = match ime::register::register_system_with_code() {
            Ok(()) => ime::register::EXIT_OK,
            Err((code, _)) => code,
        };
        std::process::exit(code as i32);
    }
    if has("--unregister-ime-system") {
        let code = match ime::register::unregister_system_with_code() {
            Ok(()) => ime::register::EXIT_OK,
            Err((code, _)) => code,
        };
        std::process::exit(code as i32);
    }
    let code = resident::run(resident::Options {
        show_settings: !has("--startup"),
        replace: has("--replace"),
        test_input: has("--test-input"),
    });
    std::process::exit(code);
}
