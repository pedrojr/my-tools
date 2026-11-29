//! Helpers shared by the my-tools apps.
//!
//! - [`lang`]: UI language (Brazilian Portuguese by default, English as an option).
//! - [`paths`]: where each app keeps its `<app>.config.json` (next to its executable).
//! - [`autostart`]: "start with Windows" through the user's `Run` registry key.
//! - [`instance`]: single-instance guard.
//! - [`tray`]: notification-area icon and popup menu (Win32).
//! - [`window`]: last window size and position.

pub mod lang;
pub mod paths;
pub mod window;

#[cfg(windows)]
pub mod autostart;
#[cfg(windows)]
pub mod instance;
#[cfg(windows)]
pub mod tray;

pub use lang::{Lang, tr};

/// Converts a string to a NUL-terminated UTF-16 buffer for Win32 calls.
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}
