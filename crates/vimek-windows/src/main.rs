//! VIMEK for Windows.
//!
//! One executable, two roles: without arguments it is the resident input method (keyboard hook
//! and tray); with `--settings` it is the settings window, a separate process so the resident one
//! stays small.
#![windows_subsystem = "windows"]

mod games;
mod glyph;
mod hook;
mod icons;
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
    let code = resident::run(resident::Options {
        show_settings: !has("--startup"),
        replace: has("--replace"),
        test_input: has("--test-input"),
    });
    std::process::exit(code);
}
