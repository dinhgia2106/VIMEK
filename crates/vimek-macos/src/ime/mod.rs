//! Optional macOS InputMethodKit (`VIMEK-IME.app`) integration for VIMEK.

pub mod register;
pub mod server;
pub mod session;

pub use register::ImeStatus;
