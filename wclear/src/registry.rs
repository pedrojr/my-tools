//! Registry entries left behind by uninstalled programs.
//!
//! An entry is only taken when the program file it points to is gone and
//! the drive of that file is present (a disconnected USB drive does not make
//! its programs "missing"). Entries managed by Windows Installer (MSI) and
//! system components are skipped. Before anything is deleted, the key is
//! exported with `reg.exe export` to `%LOCALAPPDATA%\my-tools\wclear\backups`;
//! if the export fails, the entry stays.

use std::path::{Path, PathBuf};

use common::tr;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_ALL_ACCESS, KEY_READ, KEY_SET_VALUE, KEY_WOW64_64KEY,
    REG_EXPAND_SZ, REG_SAM_FLAGS, REG_SZ, REG_VALUE_TYPE, RegCloseKey, RegDeleteTreeW, RegDeleteValueW, RegEnumKeyExW,
    RegEnumValueW, RegOpenKeyExW, RegQueryValueExW,
};
use windows::core::{HSTRING, PWSTR};

use crate::task::{Ctx, Group, Info, Outcome, Task, Unit};

/// An open registry key, closed on drop.
pub struct Key(HKEY);

impl Key {
    pub fn open(root: HKEY, path: &str, access: REG_SAM_FLAGS) -> Option<Key> {
        let mut h = HKEY::default();
        let err = unsafe { RegOpenKeyExW(root, &HSTRING::from(path), Some(0), access | KEY_WOW64_64KEY, &mut h) };
        (err == ERROR_SUCCESS).then_some(Key(h))
    }

    pub fn child(&self, name: &str, access: REG_SAM_FLAGS) -> Option<Key> {
        Key::open(self.0, name, access)
    }

    pub fn subkeys(&self) -> Vec<String> {
        let mut out = Vec::new();
        let mut buf = vec![0u16; 512];
        for i in 0.. {
            let mut len = buf.len() as u32;
            let err =
                unsafe { RegEnumKeyExW(self.0, i, Some(PWSTR(buf.as_mut_ptr())), &mut len, None, None, None, None) };
            if err != ERROR_SUCCESS {
                break;
            }
            out.push(String::from_utf16_lossy(&buf[..len as usize]));
        }
        out
    }

    pub fn value_names(&self) -> Vec<String> {
        let mut out = Vec::new();
        let mut buf = vec![0u16; 16384];
        for i in 0.. {
            let mut len = buf.len() as u32;
            let err =
                unsafe { RegEnumValueW(self.0, i, Some(PWSTR(buf.as_mut_ptr())), &mut len, None, None, None, None) };
            if err != ERROR_SUCCESS {
                break;
            }
            out.push(String::from_utf16_lossy(&buf[..len as usize]));
        }
        out
    }

    fn raw(&self, name: &str) -> Option<(REG_VALUE_TYPE, Vec<u8>)> {
        let name = HSTRING::from(name);
        let mut kind = REG_VALUE_TYPE::default();
        let mut size = 0u32;
        let err = unsafe { RegQueryValueExW(self.0, &name, None, Some(&mut kind), None, Some(&mut size)) };
        if err != ERROR_SUCCESS {
            return None;
        }
        let mut data = vec![0u8; size as usize];
        let err =
            unsafe { RegQueryValueExW(self.0, &name, None, Some(&mut kind), Some(data.as_mut_ptr()), Some(&mut size)) };
        (err == ERROR_SUCCESS).then(|| {
            data.truncate(size as usize);
            (kind, data)
        })
    }

    /// A text value, with `%VARIABLES%` expanded.
    pub fn string(&self, name: &str) -> Option<String> {
        let (kind, data) = self.raw(name)?;
        if kind != REG_SZ && kind != REG_EXPAND_SZ {
            return None;
        }
        let wide: Vec<u16> = data.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
        let end = wide.iter().position(|&c| c == 0).unwrap_or(wide.len());
        Some(expand_env(&String::from_utf16_lossy(&wide[..end])))
    }

    pub fn dword(&self, name: &str) -> Option<u32> {
        let (_, data) = self.raw(name)?;
        (data.len() >= 4).then(|| u32::from_le_bytes([data[0], data[1], data[2], data[3]]))
    }
}

impl Drop for Key {
    fn drop(&mut self) {
        unsafe {
            let _ = RegCloseKey(self.0);
        }
    }
}

/// Resolves `@file.dll,-123` style strings to their text.
pub fn indirect(s: &str) -> String {
    if !s.starts_with('@') {
        return s.to_string();
    }
    let mut buf = vec![0u16; 1024];
    match unsafe { windows::Win32::UI::Shell::SHLoadIndirectString(&HSTRING::from(s), &mut buf, None) } {
        Ok(()) => {
            let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
            String::from_utf16_lossy(&buf[..end])
        }
        Err(_) => s.to_string(),
    }
}

/// Replaces `%NAME%` with the environment variable, when it exists.
pub fn expand_env(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(start) = rest.find('%') {
        let after = &rest[start + 1..];
        match after.find('%') {
            Some(end) if end > 0 => match std::env::var(&after[..end]) {
                Ok(v) => {
                    out.push_str(&rest[..start]);
                    out.push_str(&v);
                    rest = &after[end + 1..];
                }
                Err(_) => {
                    out.push_str(&rest[..start + 1]);
                    rest = after;
                }
            },
            _ => {
                out.push_str(&rest[..start + 1]);
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Program path at the start of a command line, if it is an absolute local
/// path. `"C:\a b\x.exe" /s` and `C:\a b\x.exe /s` both give `C:\a b\x.exe`.
pub fn exe_from_command(cmd: &str) -> Option<PathBuf> {
    let s = expand_env(cmd.trim());
    let path = if let Some(rest) = s.strip_prefix('"') {
        rest.split('"').next()?.to_string()
    } else {
        let lower = s.to_ascii_lowercase();
        match lower.find(".exe") {
            Some(i) => s[..i + 4].to_string(),
            None if !s.contains(' ') => s.clone(),
            None => return None,
        }
    };
    let b = path.as_bytes();
    let absolute = b.len() > 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\';
    absolute.then(|| PathBuf::from(path.trim()))
}

/// True when `path` is gone but its drive is there.
///
/// Only a "not found" answer counts as gone: a path that cannot be read
/// (access denied, for example inside `WindowsApps`) is taken as present.
pub fn is_missing(path: &Path) -> bool {
    // The last ancestor of `C:\x\y.exe` is `C:\`.
    let drive_ok = path.ancestors().last().is_some_and(|r| r.try_exists().unwrap_or(false));
    drive_ok && matches!(path.try_exists(), Ok(false))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Root {
    User,
    Machine,
}

impl Root {
    fn hkey(self) -> HKEY {
        match self {
            Root::User => HKEY_CURRENT_USER,
            Root::Machine => HKEY_LOCAL_MACHINE,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Root::User => "HKCU",
            Root::Machine => "HKLM",
        }
    }
}

/// One entry to delete: a whole key, or one value of a key.
#[derive(Clone, Debug)]
struct Orphan {
    root: Root,
    path: String,
    value: Option<String>,
}

impl Orphan {
    fn show(&self) -> String {
        match &self.value {
            Some(v) => format!("{}\\{} → {v}", self.root.name(), self.path),
            None => format!("{}\\{}", self.root.name(), self.path),
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum Kind {
    Uninstall,
    AppPaths,
    Run,
    MuiCache,
    SharedDlls,
    Applications,
}

const UNINSTALL: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall";
const UNINSTALL_32: &str = r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall";
const APP_PATHS: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths";
const RUN: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run";
const RUN_32: &str = r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Run";
const MUI: &str = r"Software\Classes\Local Settings\Software\Microsoft\Windows\Shell\MuiCache";
const SHARED: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\SharedDLLs";
const SHARED_32: &str = r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\SharedDLLs";
const APPLICATIONS: &str = r"Software\Classes\Applications";

fn scan_kind(kind: Kind) -> Vec<Orphan> {
    let mut out = scan_all(kind);
    // Without administrator rights HKLM can be read but not changed: listing
    // its entries would only make them fail at deletion time.
    if !crate::elevate::is_elevated() {
        out.retain(|o| o.root == Root::User);
    }
    out
}

fn scan_all(kind: Kind) -> Vec<Orphan> {
    let mut out = Vec::new();
    match kind {
        Kind::Uninstall => {
            for (root, base) in [(Root::User, UNINSTALL), (Root::Machine, UNINSTALL), (Root::Machine, UNINSTALL_32)] {
                let Some(k) = Key::open(root.hkey(), base, KEY_READ) else { continue };
                for name in k.subkeys() {
                    let Some(sub) = k.child(&name, KEY_READ) else { continue };
                    if sub.dword("SystemComponent") == Some(1) || sub.dword("WindowsInstaller") == Some(1) {
                        continue;
                    }
                    let (Some(_), Some(cmd)) = (sub.string("DisplayName"), sub.string("UninstallString")) else {
                        continue;
                    };
                    if cmd.to_ascii_lowercase().contains("msiexec") {
                        continue;
                    }
                    let exe_gone = exe_from_command(&cmd).is_some_and(|p| is_missing(&p));
                    let loc = sub.string("InstallLocation").unwrap_or_default();
                    let loc_gone = loc.trim().is_empty() || is_missing(Path::new(loc.trim().trim_matches('"')));
                    if exe_gone && loc_gone {
                        out.push(Orphan { root, path: format!(r"{base}\{name}"), value: None });
                    }
                }
            }
        }
        Kind::AppPaths => {
            for root in [Root::User, Root::Machine] {
                let Some(k) = Key::open(root.hkey(), APP_PATHS, KEY_READ) else { continue };
                for name in k.subkeys() {
                    let Some(sub) = k.child(&name, KEY_READ) else { continue };
                    if sub.string("").and_then(|v| exe_from_command(&v)).is_some_and(|p| is_missing(&p)) {
                        out.push(Orphan { root, path: format!(r"{APP_PATHS}\{name}"), value: None });
                    }
                }
            }
        }
        Kind::Run => {
            for (root, base) in [(Root::User, RUN), (Root::Machine, RUN), (Root::Machine, RUN_32)] {
                let Some(k) = Key::open(root.hkey(), base, KEY_READ) else { continue };
                for name in k.value_names() {
                    if k.string(&name).and_then(|v| exe_from_command(&v)).is_some_and(|p| is_missing(&p)) {
                        out.push(Orphan { root, path: base.into(), value: Some(name) });
                    }
                }
            }
        }
        Kind::MuiCache => {
            if let Some(k) = Key::open(HKEY_CURRENT_USER, MUI, KEY_READ) {
                for name in k.value_names() {
                    if let Some(p) = mui_path(&name)
                        && is_missing(&p)
                    {
                        out.push(Orphan { root: Root::User, path: MUI.into(), value: Some(name) });
                    }
                }
            }
        }
        Kind::SharedDlls => {
            for base in [SHARED, SHARED_32] {
                let Some(k) = Key::open(HKEY_LOCAL_MACHINE, base, KEY_READ) else { continue };
                let windir = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into()).to_lowercase();
                for name in k.value_names() {
                    // Entries inside Windows belong to Windows components: left alone.
                    if name.to_lowercase().starts_with(&windir) {
                        continue;
                    }
                    if exe_from_command(&format!("\"{name}\"")).is_some_and(|p| is_missing(&p)) {
                        out.push(Orphan { root: Root::Machine, path: base.into(), value: Some(name) });
                    }
                }
            }
        }
        Kind::Applications => {
            let Some(k) = Key::open(HKEY_CURRENT_USER, APPLICATIONS, KEY_READ) else { return out };
            for name in k.subkeys() {
                let Some(shell) = k.child(&format!(r"{name}\shell"), KEY_READ) else { continue };
                let commands: Vec<PathBuf> = shell
                    .subkeys()
                    .iter()
                    .filter_map(|verb| shell.child(&format!(r"{verb}\command"), KEY_READ)?.string(""))
                    .filter_map(|c| exe_from_command(&c))
                    .collect();
                if !commands.is_empty() && commands.iter().all(|p| is_missing(p)) {
                    out.push(Orphan { root: Root::User, path: format!(r"{APPLICATIONS}\{name}"), value: None });
                }
            }
        }
    }
    out
}

/// `C:\x\app.exe.FriendlyAppName` → `C:\x\app.exe`.
fn mui_path(name: &str) -> Option<PathBuf> {
    if name.starts_with('@') {
        return None;
    }
    let lower = name.to_ascii_lowercase();
    let end = lower.rfind(".exe").map(|i| i + 4)?;
    exe_from_command(&format!("\"{}\"", &name[..end]))
}

pub struct RegTask {
    info: Info,
    kind: Kind,
    found: Vec<Orphan>,
}

pub fn tasks() -> Vec<RegTask> {
    let make = |id: &str, kind: Kind, label: &str, detail: &str| {
        let mut info = Info::new(id, Group::Registry, label, detail, true);
        info.unit = Unit::Entries;
        RegTask { info, kind, found: vec![] }
    };
    vec![
        make(
            "registry.uninstall",
            Kind::Uninstall,
            tr("Programas desinstalados ainda listados", "Uninstalled programs still listed"),
            tr(
                "Entradas de \"Aplicativos instalados\" cujo desinstalador e pasta não existem mais",
                "\"Installed apps\" entries whose uninstaller and folder no longer exist",
            ),
        ),
        make(
            "registry.app-paths",
            Kind::AppPaths,
            tr("Caminhos de programas inexistentes", "Paths of missing programs"),
            "...\\CurrentVersion\\App Paths",
        ),
        make(
            "registry.run",
            Kind::Run,
            tr("Inicialização de programas removidos", "Startup entries of removed programs"),
            "...\\CurrentVersion\\Run",
        ),
        make(
            "registry.muicache",
            Kind::MuiCache,
            tr("Nomes em cache de programas removidos", "Cached names of removed programs"),
            "HKCU\\...\\Shell\\MuiCache",
        ),
        make(
            "registry.shared-dlls",
            Kind::SharedDlls,
            tr("DLLs compartilhadas ausentes", "Missing shared DLLs"),
            "HKLM\\...\\CurrentVersion\\SharedDLLs",
        ),
        make(
            "registry.applications",
            Kind::Applications,
            tr("Associações de programas removidos", "File associations of removed programs"),
            "HKCU\\Software\\Classes\\Applications",
        ),
    ]
}

impl Task for RegTask {
    fn info(&self) -> &Info {
        &self.info
    }

    fn scan(&mut self, ctx: &mut Ctx) {
        self.found = scan_kind(self.kind);
        let mut detail = self.info.detail.clone();
        for o in self.found.iter().take(15) {
            detail.push_str("\n• ");
            detail.push_str(&o.show());
        }
        if self.found.len() > 15 {
            detail.push_str(&format!("\n… +{}", self.found.len() - 15));
        }
        let label = self.info.label.clone();
        ctx.rename(&label, &detail, None);
        ctx.found(0, self.found.len() as u64);
    }

    fn clean(&mut self, ctx: &mut Ctx) -> Outcome {
        // One sequence for the whole session: a second clean in the same
        // window must not overwrite the backups of the first one.
        static SEQ: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let dir = backup_dir();
        let mut done = Outcome::default();
        // Keys already saved by this clean. A value's backup is its whole
        // key, so a key holding many orphan values is exported only once,
        // before the first of them goes.
        let mut saved: std::collections::HashSet<String> = std::collections::HashSet::new();
        for (i, o) in self.found.iter().enumerate() {
            ctx.freed(i as u64, &o.show());
            let key = format!("{}\\{}", o.root.name(), o.path).to_lowercase();
            if !saved.contains(&key) {
                let n = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let file = dir.join(format!("{}-{n:04}.reg", self.info.id));
                if !backup(o, &file) {
                    done.failed += 1;
                    continue;
                }
                saved.insert(key);
            }
            if delete(o) {
                done.count += 1;
            } else {
                done.failed += 1;
            }
        }
        done
    }
}

/// `%LOCALAPPDATA%\my-tools\wclear\backups\<date-time>`.
pub fn backup_dir() -> PathBuf {
    static DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DIR.get_or_init(|| {
        let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
        base.join("my-tools").join("wclear").join("backups").join(timestamp())
    })
    .clone()
}

fn backup(o: &Orphan, file: &Path) -> bool {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    if std::fs::create_dir_all(file.parent().unwrap_or(Path::new("."))).is_err() {
        return false;
    }
    std::process::Command::new("reg.exe")
        .args(["export", &format!("{}\\{}", o.root.name(), o.path)])
        .arg(file)
        .args(["/y", "/reg:64"])
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .is_ok_and(|s| s.success())
}

fn delete(o: &Orphan) -> bool {
    match &o.value {
        Some(v) => {
            let Some(k) = Key::open(o.root.hkey(), &o.path, KEY_SET_VALUE) else { return false };
            unsafe { RegDeleteValueW(k.0, &HSTRING::from(v.as_str())) == ERROR_SUCCESS }
        }
        None => {
            let Some((parent, name)) = o.path.rsplit_once('\\') else { return false };
            let Some(k) = Key::open(o.root.hkey(), parent, KEY_ALL_ACCESS) else { return false };
            unsafe { RegDeleteTreeW(k.0, &HSTRING::from(name)) == ERROR_SUCCESS }
        }
    }
}

/// Local-free date and time in UTC, `YYYYMMDD-HHMMSS`.
fn timestamp() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let (days, rem) = ((secs / 86_400) as i64, secs % 86_400);
    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}{m:02}{d:02}-{:02}{:02}{:02}", rem / 3600, rem % 3600 / 60, rem % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_lines() {
        assert_eq!(exe_from_command(r#""C:\a b\x.exe" /S"#), Some(PathBuf::from(r"C:\a b\x.exe")));
        assert_eq!(exe_from_command(r"C:\a b\x.EXE --uninstall"), Some(PathBuf::from(r"C:\a b\x.EXE")));
        assert_eq!(exe_from_command(r"C:\tools\app"), Some(PathBuf::from(r"C:\tools\app")));
        assert_eq!(exe_from_command("ctfmon.exe"), None);
        assert_eq!(exe_from_command(r"\\server\share\x.exe"), None);
        assert_eq!(exe_from_command("rundll32 something"), None);
    }

    #[test]
    fn environment_expansion() {
        let windir = std::env::var("SystemRoot").unwrap_or_default();
        assert_eq!(expand_env(r"%SystemRoot%\x.exe"), format!(r"{windir}\x.exe"));
        assert_eq!(expand_env("100% sure"), "100% sure");
        assert_eq!(expand_env("%NO_SUCH_VAR_WCLEAR%"), "%NO_SUCH_VAR_WCLEAR%");
    }

    #[test]
    fn mui_names() {
        assert_eq!(mui_path(r"C:\x\app.exe.FriendlyAppName"), Some(PathBuf::from(r"C:\x\app.exe")));
        assert_eq!(mui_path("@shell32.dll,-1"), None);
    }

    #[test]
    fn missing_needs_the_drive() {
        let windir = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        assert!(is_missing(&Path::new(&windir).join("wclear-no-such-file.exe")));
        assert!(!is_missing(Path::new(&windir)));
    }

    #[test]
    fn timestamp_shape() {
        let t = timestamp();
        assert_eq!(t.len(), 15);
        assert_eq!(&t[8..9], "-");
        assert!(t.starts_with("20"));
    }
}
