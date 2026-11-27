//! Location of each app's files.
//!
//! The installer puts every app in its own folder under
//! `%LOCALAPPDATA%\Programs\my-tools\<app>`, which the user can write to, so
//! `config.json` lives right next to the executable. If that folder is
//! read-only (for example a copy placed in Program Files by hand), the files
//! go to `%APPDATA%\my-tools\<app>` instead.

use std::path::{Path, PathBuf};

use serde::Serialize;
use serde::de::DeserializeOwned;

pub const CONFIG_FILE: &str = "config.json";

/// Folder where `app` keeps its config and other data files.
pub fn app_dir(app: &str) -> PathBuf {
    if let Some(dir) = exe_dir()
        && (dir.join(CONFIG_FILE).exists() || writable(&dir))
    {
        return dir;
    }
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    base.join("my-tools").join(app)
}

/// Full path of `app`'s `config.json`.
pub fn config_file(app: &str) -> PathBuf {
    app_dir(app).join(CONFIG_FILE)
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
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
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

    #[test]
    fn json_round_trip_and_missing_file() {
        let dir = std::env::temp_dir().join(format!("mytools-common-test-{}", std::process::id()));
        let file = dir.join("config.json");
        assert_eq!(load_json::<Sample>(&file), Sample::default());
        save_json(&file, &Sample { a: 7 }).unwrap();
        assert_eq!(load_json::<Sample>(&file), Sample { a: 7 });
        std::fs::write(&file, "not json").unwrap();
        assert_eq!(load_json::<Sample>(&file), Sample::default());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
