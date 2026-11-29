//! Settings saved in `json.config.json`, next to the executable.

use common::Lang;
use common::window::WindowState;
use serde::{Deserialize, Serialize};

use crate::json::Indent;

pub const APP: &str = "json";

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Config {
    /// UI language.
    pub language: Lang,
    /// Dark theme. Empty means "follow the system".
    pub dark: Option<bool>,
    /// Editor font size in points.
    pub font_size: f32,
    /// Indentation of the formatted output.
    pub indent: Indent,
    /// Share of the width taken by the left panel (0.15 to 0.85).
    pub split: f32,
    /// Last window size and position.
    pub window: Option<WindowState>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            language: Lang::default(),
            dark: None,
            font_size: 14.0,
            indent: Indent::default(),
            split: 0.5,
            window: None,
        }
    }
}

impl Config {
    pub fn load() -> Self {
        common::paths::load_json(&common::paths::config_file(APP))
    }

    pub fn save(&self) -> std::io::Result<()> {
        common::paths::save_json(&common::paths::config_file(APP), self)
    }
}
