//! Opens meeting links in Google Chrome, in the profile where the calendar
//! account is signed in.
//!
//! It never reads cookies. It reads the list of profiles Chrome keeps in its
//! "Local State" file, picks the one that belongs to the account and starts
//! Chrome with `--profile-directory`, so the page loads with that profile's
//! existing session.

use std::path::{Path, PathBuf};
use std::process::Command;

/// A Chrome installation.
#[derive(Debug, PartialEq)]
pub struct Install {
    pub binary: PathBuf,
    pub user_data_dir: PathBuf,
}

fn candidates() -> Vec<Install> {
    let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_default();
    let user_data = local.join("Google").join("Chrome").join("User Data");
    ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"]
        .iter()
        .filter_map(std::env::var_os)
        .map(|root| Install {
            binary: PathBuf::from(root).join("Google").join("Chrome").join("Application").join("chrome.exe"),
            user_data_dir: user_data.clone(),
        })
        .collect()
}

/// Locates Chrome. A non-empty `override_path` is used as the executable.
pub fn find(override_path: &str) -> Option<Install> {
    let found = candidates();
    if !override_path.is_empty() {
        let user_data_dir = found.first().map(|i| i.user_data_dir.clone()).unwrap_or_default();
        return Some(Install { binary: override_path.into(), user_data_dir });
    }
    found.into_iter().find(|c| c.binary.is_file())
}

/// Directory name of the Chrome profile signed in as `email`, such as
/// "Default" or "Profile 2".
pub fn profile_for(user_data_dir: &Path, email: &str) -> Option<String> {
    if email.is_empty() {
        return None;
    }
    let data = std::fs::read_to_string(user_data_dir.join("Local State")).ok()?;
    let state: serde_json::Value = serde_json::from_str(&data).ok()?;
    let cache = state.get("profile")?.get("info_cache")?.as_object()?;
    let mut matches: Vec<&String> = cache
        .iter()
        .filter(|(_, info)| {
            info.get("user_name").and_then(|u| u.as_str()).is_some_and(|u| u.eq_ignore_ascii_case(email))
        })
        .map(|(dir, _)| dir)
        .collect();
    matches.sort();
    matches.first().map(|s| s.to_string())
}

fn percent_encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// Adds `authuser=<email>` to a Meet link. It tells Google which signed-in
/// account to use when the profile has more than one.
pub fn meet_url(raw: &str, email: &str) -> String {
    if email.is_empty() {
        return raw.to_string();
    }
    let (base, query) = raw.split_once('?').unwrap_or((raw, ""));
    let mut params: Vec<&str> = query.split('&').filter(|p| !p.is_empty() && !p.starts_with("authuser=")).collect();
    let auth = format!("authuser={}", percent_encode(email));
    params.push(&auth);
    format!("{base}?{}", params.join("&"))
}

/// Starts Chrome on `link`. Without a profile Chrome uses the last active one.
pub fn open(inst: &Install, profile: Option<&str>, link: &str) -> std::io::Result<()> {
    let mut cmd = Command::new(&inst.binary);
    if let Some(p) = profile {
        cmd.arg(format!("--profile-directory={p}"));
    }
    cmd.arg(link);
    // Chrome must outlive gmeet: the child is not waited for.
    cmd.spawn().map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOCAL_STATE: &str = r#"{
      "profile": {
        "info_cache": {
          "Default":   {"name": "Personal", "user_name": "me@gmail.com"},
          "Profile 1": {"name": "Work",     "user_name": "Me@Company.com"},
          "Profile 2": {"name": "Guest",    "user_name": ""}
        }
      }
    }"#;

    #[test]
    fn profile_matching() {
        let dir = std::env::temp_dir().join(format!("gmeet-browser-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("Local State"), LOCAL_STATE).unwrap();
        assert_eq!(profile_for(&dir, "me@gmail.com").as_deref(), Some("Default"));
        assert_eq!(profile_for(&dir, "me@company.com").as_deref(), Some("Profile 1"));
        assert_eq!(profile_for(&dir, "other@example.com"), None);
        assert_eq!(profile_for(&dir, ""), None);
        assert_eq!(profile_for(&dir.join("missing"), "me@gmail.com"), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn authuser_parameter() {
        assert_eq!(
            meet_url("https://meet.google.com/abc-defg-hij", "me@gmail.com"),
            "https://meet.google.com/abc-defg-hij?authuser=me%40gmail.com"
        );
        assert_eq!(
            meet_url("https://meet.google.com/abc-defg-hij?hs=1&authuser=0", "me+x@gmail.com"),
            "https://meet.google.com/abc-defg-hij?hs=1&authuser=me%2Bx%40gmail.com"
        );
        assert_eq!(meet_url("https://meet.google.com/abc-defg-hij", ""), "https://meet.google.com/abc-defg-hij");
    }

    #[test]
    fn override_is_used() {
        assert_eq!(find("C:\\custom\\chrome.exe").unwrap().binary, PathBuf::from("C:\\custom\\chrome.exe"));
    }
}
