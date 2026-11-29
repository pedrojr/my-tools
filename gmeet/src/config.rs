//! Settings saved in `gmeet.config.json`, next to the executable.

use common::Lang;
use serde::{Deserialize, Serialize};

pub const APP: &str = "gmeet";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// UI language.
    pub language: Lang,
    /// Minutes before the start at which a meeting opens.
    pub lead_minutes: i64,
    /// Keeps the calendar in sync but opens nothing.
    pub paused: bool,
    /// The signed-in Google account. Filled in by gmeet.
    pub email: String,
    /// Path of the Chrome executable, when auto-detection fails.
    pub chrome_path: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            language: Lang::default(),
            lead_minutes: 5,
            paused: false,
            email: String::new(),
            chrome_path: String::new(),
        }
    }
}

impl Config {
    pub fn load() -> Self {
        let mut c: Config = common::paths::load_json(&common::paths::config_file(APP));
        if c.lead_minutes <= 0 {
            c.lead_minutes = 5;
        }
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
    fn defaults() {
        let c: Config = serde_json::from_str(r#"{"paused":true}"#).unwrap();
        assert!(c.paused);
        assert_eq!(c.lead_minutes, 5);
        assert_eq!(c.language, Lang::PtBr);
    }
}
