//! Settings saved in `qrcode.config.json`, next to the executable.

use std::path::PathBuf;

use common::Lang;
use common::window::WindowState;
use serde::{Deserialize, Serialize};

pub const APP: &str = "qrcode";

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
