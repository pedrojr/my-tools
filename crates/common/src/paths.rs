//! Location of each app's files.
//!
//! The installer puts json, qrcode, claude-use and wclear together in the
//! root of `%LOCALAPPDATA%\Programs\my-tools` (the folder that goes on the
//! `PATH`), and prtscn and gmeet in their own subfolders. Since several apps
//! can share a folder, each one names its settings file after itself:
//! `<app>.config.json`, right next to the executable. If that folder is
//! read-only (for example a copy placed in Program Files by hand), the files
//! go to `%APPDATA%\my-tools\<app>` instead.

use std::path::{Path, PathBuf};

use serde::Serialize;
use serde::de::DeserializeOwned;

/// Name the settings file had before apps started sharing a folder.
const LEGACY_CONFIG_FILE: &str = "config.json";

/// Name of `app`'s settings file, for example `json.config.json`.
pub fn config_name(app: &str) -> String {
    format!("{app}.config.json")
}

/// Folder where `app` keeps its config and other data files.
pub fn app_dir(app: &str) -> PathBuf {
    if let Some(dir) = exe_dir()
        && (dir.join(config_name(app)).exists() || writable(&dir))
    {
        return dir;
    }
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    base.join("my-tools").join(app)
}

/// Full path of `app`'s settings file.
///
/// A `config.json` left by an older version in a folder that belongs to
/// this app alone (named after it) is renamed on the way.
pub fn config_file(app: &str) -> PathBuf {
    let dir = app_dir(app);
    let file = dir.join(config_name(app));
    migrate_legacy(&dir, app, &file);
    file
}

fn migrate_legacy(dir: &Path, app: &str, file: &Path) {
    let owns_dir = dir.file_name().is_some_and(|n| n.eq_ignore_ascii_case(app));
    let legacy = dir.join(LEGACY_CONFIG_FILE);
    if owns_dir && !file.exists() && legacy.is_file() {
        let _ = std::fs::rename(&legacy, file);
    }
}

fn exe_dir() -> Option<PathBuf> {
    std::env::current_exe().ok()?.parent().map(Path::to_path_buf)
}

fn writable(dir: &Path) -> bool {
    let probe = dir.join(".my-tools-write-test");
    let ok = std::fs::write(&probe, b"").is_ok();
    let _ = std::fs::remove_file(&probe);
    ok
}

/// Reads a JSON file. A missing or invalid file yields `T::default()`.
pub fn load_json<T: DeserializeOwned + Default>(path: &Path) -> T {
    std::fs::read_to_string(path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

/// Writes a JSON file through a temporary file, so a crash never leaves a
/// truncated config behind.
pub fn save_json<T: Serialize>(path: &Path, value: &T) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut text = serde_json::to_string_pretty(value).map_err(std::io::Error::other)?;
    text.push('\n');
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(serde::Serialize, serde::Deserialize, Default, PartialEq, Debug)]
    struct Sample {
        a: u32,
    }

    fn temp_dir(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("mytools-common-{name}-{}", std::process::id()))
    }

    #[test]
    fn json_round_trip_and_missing_file() {
        let dir = temp_dir("json");
        let file = dir.join("sample.config.json");
        assert_eq!(load_json::<Sample>(&file), Sample::default());
        save_json(&file, &Sample { a: 7 }).unwrap();
        assert_eq!(load_json::<Sample>(&file), Sample { a: 7 });
        std::fs::write(&file, "not json").unwrap();
        assert_eq!(load_json::<Sample>(&file), Sample::default());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn config_name_is_per_app() {
        assert_eq!(config_name("json"), "json.config.json");
        assert_ne!(config_name("json"), config_name("qrcode"));
    }

    #[test]
    fn legacy_config_moves_only_inside_the_app_folder() {
        let root = temp_dir("legacy");
        let own = root.join("gmeet");
        std::fs::create_dir_all(&own).unwrap();
        std::fs::write(own.join(LEGACY_CONFIG_FILE), "{}").unwrap();
        let file = own.join(config_name("gmeet"));
        migrate_legacy(&own, "gmeet", &file);
        assert!(file.exists());
        assert!(!own.join(LEGACY_CONFIG_FILE).exists());

        // A shared folder keeps its config.json: it may belong to another app.
        std::fs::write(root.join(LEGACY_CONFIG_FILE), "{}").unwrap();
        let shared = root.join(config_name("json"));
        migrate_legacy(&root, "json", &shared);
        assert!(!shared.exists());
        assert!(root.join(LEGACY_CONFIG_FILE).exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}
