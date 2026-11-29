//! UI language. Every app starts in Brazilian Portuguese and lets the user
//! switch to English; the choice is saved in the app's own `<app>.config.json`.

use std::sync::atomic::{AtomicU8, Ordering};

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Lang {
    #[default]
    #[serde(rename = "pt-BR")]
    PtBr,
    #[serde(rename = "en")]
    En,
}

static CURRENT: AtomicU8 = AtomicU8::new(0);

impl Lang {
    /// Every supported language, in menu order.
    pub const ALL: [Lang; 2] = [Lang::PtBr, Lang::En];

    /// The language name written in that language, for menus.
    pub fn name(self) -> &'static str {
        match self {
            Lang::PtBr => "Português (Brasil)",
            Lang::En => "English",
        }
    }

    /// The language the UI is showing now.
    pub fn current() -> Lang {
        match CURRENT.load(Ordering::Relaxed) {
            1 => Lang::En,
            _ => Lang::PtBr,
        }
    }

    /// Switches the UI language for the whole process.
    pub fn set(self) {
        CURRENT.store(self as u8, Ordering::Relaxed);
    }
}

/// Picks the text for the current language.
///
/// The two versions sit side by side at the call site, so a string can never
/// be missing from one of the languages.
pub fn tr<'a>(pt: &'a str, en: &'a str) -> &'a str {
    match Lang::current() {
        Lang::PtBr => pt,
        Lang::En => en,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_portuguese() {
        assert_eq!(Lang::default(), Lang::PtBr);
    }

    #[test]
    fn serde_uses_language_tags() {
        assert_eq!(serde_json::to_string(&Lang::PtBr).unwrap(), "\"pt-BR\"");
        assert_eq!(serde_json::from_str::<Lang>("\"en\"").unwrap(), Lang::En);
    }

    #[test]
    fn tr_follows_current_language() {
        Lang::En.set();
        assert_eq!(tr("Sair", "Quit"), "Quit");
        Lang::PtBr.set();
        assert_eq!(tr("Sair", "Quit"), "Sair");
    }
}
