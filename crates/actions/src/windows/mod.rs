//! Windows native automation modules.

#[cfg(windows)]
pub mod send_input;

#[cfg(windows)]
pub use send_input::*;
