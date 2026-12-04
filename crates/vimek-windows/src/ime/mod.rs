//! Optional Windows Text Services Framework (TSF) IME integration for VIMEK.

pub mod register;
pub mod server;
pub mod session;

pub use register::ImeStatus;

#[cfg(test)]
mod spec_tests;
