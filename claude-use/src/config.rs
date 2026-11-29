//! Settings saved in `claude-use.config.json`, next to the executable.

use common::Lang;
use serde::{Deserialize, Serialize};

pub const APP: &str = "claude-use";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pos {
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// UI language.
    pub language: Lang,
    /// Top-left corner of the widget in screen pixels. Empty = right edge of the primary monitor.
    pub position: Option<Pos>,
    /// Diameter of the widget at 100 % scaling (80 to 300).
    pub size: u32,
    /// Mouse clicks go through the widget to the window below.
    pub click_through: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self { language: Lang::default(), position: None, size: 120, click_through: false }
    }
}

impl Config {
    pub fn load() -> Self {
        let mut c: Config = common::paths::load_json(&common::paths::config_file(APP));
        c.size = c.size.clamp(80, 300);
        c
    }

    pub fn save(&self) {
        let _ = common::paths::save_json(&common::paths::config_file(APP), self);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_partial_files() {
        let c: Config = serde_json::from_str(r#"{"language":"en","position":{"x":10,"y":-5}}"#).unwrap();
        assert_eq!(c.language, Lang::En);
        assert_eq!(c.position, Some(Pos { x: 10, y: -5 }));
        assert_eq!(c.size, 120);
        assert_eq!(Config::default().language, Lang::PtBr);
    }
}
