//! Settings saved in `qrcode.config.json`, next to the executable.

use std::path::PathBuf;

use common::Lang;
use serde::{Deserialize, Serialize};

pub const APP: &str = "qrcode";

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct WindowState {
    /// Outer window position, in logical points.
    pub x: f32,
    pub y: f32,
    /// Inner size, in logical points.
    pub w: f32,
    pub h: f32,
    /// Scale (pixels per point) when it was saved.
    pub ppp: f32,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Config {
    /// UI language.
    pub language: Lang,
    /// Dark theme. `None` follows the system theme.
    pub dark: Option<bool>,
    pub window: Option<WindowState>,
    pub last_dir: Option<PathBuf>,
}

impl Config {
    pub fn load() -> Self {
        common::paths::load_json(&common::paths::config_file(APP))
    }

    pub fn save(&self) {
        let _ = common::paths::save_json(&common::paths::config_file(APP), self);
    }
}

/// Is the saved window still on some monitor? (monitor unplugged, resolution changed...)
#[cfg(windows)]
pub fn is_visible_on_some_monitor(s: &WindowState) -> bool {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONULL, MonitorFromRect};
    // The title bar (a strip at the top) being visible is enough to drag the window back.
    let r = RECT {
        left: (s.x * s.ppp) as i32 + 40,
        top: (s.y * s.ppp) as i32,
        right: ((s.x + s.w) * s.ppp) as i32 - 40,
        bottom: (s.y * s.ppp) as i32 + 30,
    };
    if r.right <= r.left {
        return false;
    }
    !unsafe { MonitorFromRect(&r, MONITOR_DEFAULTTONULL) }.is_null()
}

#[cfg(not(windows))]
pub fn is_visible_on_some_monitor(_: &WindowState) -> bool {
    true
}
