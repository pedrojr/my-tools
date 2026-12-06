//! Settings saved in `wclear.config.json`, next to the executable.

use std::collections::BTreeMap;

use common::Lang;
use common::window::WindowState;
use serde::{Deserialize, Serialize};

pub const APP: &str = "wclear";

/// Default age, in days, for AI sessions to be cleaned.
pub const SESSION_DAYS: u32 = 15;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Config {
    /// UI language.
    pub language: Lang,
    /// Dark theme. Empty means "follow the system".
    pub dark: Option<bool>,
    /// AI sessions untouched for this many days are cleaned.
    pub session_days: u32,
    /// Checkboxes the user changed, by item id. Items not listed use their default.
    pub selection: BTreeMap<String, bool>,
    /// Last window size and position.
    pub window: Option<WindowState>,
    /// How long each item took in the last scan, in ms, by item id. It lets
    /// the progress bar move at the pace of the real work.
    pub timings: BTreeMap<String, u64>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            language: Lang::default(),
            dark: None,
            session_days: SESSION_DAYS,
            selection: BTreeMap::new(),
            window: None,
            timings: BTreeMap::new(),
        }
    }
}

impl Config {
    pub fn load() -> Self {
        let mut c: Config = common::paths::load_json(&common::paths::config_file(APP));
        c.session_days = c.session_days.clamp(1, 365);
        c
    }

    pub fn save(&self) -> std::io::Result<()> {
        common::paths::save_json(&common::paths::config_file(APP), self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults() {
        let c: Config = serde_json::from_str("{}").unwrap();
        assert_eq!(c.session_days, 15);
        assert!(c.selection.is_empty());
    }
}
