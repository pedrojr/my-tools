//! Leftovers of uninstalled programs on disk: empty program folders and
//! shortcuts whose program no longer exists.

use std::path::{Path, PathBuf};

use common::tr;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IPersistFile, STGM_READ};
use windows::Win32::UI::Shell::{IShellLinkW, SLGP_RAWPATH, ShellLink};
use windows::core::{HSTRING, Interface};

use crate::fsrule::{self, Found, Target};
use crate::registry::{expand_env, is_missing};
use crate::rules::Places;
use crate::task::{Ctx, Group, Info, Outcome, Task, Unit, short};

/// Folders that belong to Windows or are shared, even when empty.
const KEEP: &[&str] = &[
    "Application Data",
    "Comms",
    "Common",
    "Common Files",
    "ConnectedDevicesPlatform",
    "D3DSCache",
    "Deployment",
    "Desktop",
    "Documents",
    "dotnet",
    "Favorites",
    "History",
    "Internet Explorer",
    "Microsoft",
    "Microsoft Help",
    "ModifiableWindowsApps",
    "MSBuild",
    "my-tools",
    "Package Cache",
    "PackageManagement",
    "Packages",
    "PeerDistRepub",
    "PlaceholderTileLogoFolder",
    "Programs",
    "Reference Assemblies",
    "regid.1991-06.com.microsoft",
    "ssh",
    "Start Menu",
    "Temp",
    "Templates",
    "Uninstall Information",
    "USOPrivate",
    "USOShared",
    "VirtualStore",
    "Windows",
    "Windows Defender",
    "Windows Defender Advanced Threat Protection",
    "Windows Mail",
    "Windows Media Player",
    "Windows NT",
    "Windows Photo Viewer",
    "Windows Sidebar",
    "WindowsApps",
    "WindowsPowerShell",
];

pub struct EmptyDirs {
    info: Info,
    roots: Vec<PathBuf>,
    found: Found,
}

pub fn empty_dirs(p: &Places) -> EmptyDirs {
    let mut roots = vec![p.local.join("Programs"), p.roaming.clone(), p.local.clone(), p.programdata.clone()];
    for var in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Some(v) = std::env::var_os(var) {
            roots.push(PathBuf::from(v));
        }
    }
    let mut info = Info::new(
        "leftovers.empty-folders",
        Group::Leftovers,
        tr("Pastas vazias de programas removidos", "Empty folders of removed programs"),
        tr(
            "Pastas sem nenhum arquivo em Program Files, AppData e ProgramData",
            "Folders without any file in Program Files, AppData and ProgramData",
        ),
        true,
    );
    info.unit = Unit::Entries;
    EmptyDirs { info, roots, found: Found::default() }
}

impl Task for EmptyDirs {
    fn info(&self) -> &Info {
        &self.info
    }

    fn scan(&mut self, ctx: &mut Ctx) {
        let mut found = Found::default();
        for root in &self.roots {
            let Ok(rd) = std::fs::read_dir(root) else { continue };
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                let Ok(meta) = e.metadata() else { continue };
                if !meta.is_dir() || special(&meta) || KEEP.iter().any(|k| k.eq_ignore_ascii_case(&name)) {
                    continue;
                }
                let path = e.path();
                let old = meta.modified().ok().and_then(|m| m.elapsed().ok()).is_some_and(|a| a > fsrule::DAY);
                if old && has_no_files(&path) && ctx.seen.insert(path.to_string_lossy().to_lowercase()) {
                    ctx.status(&short(&path), false);
                    found.files += 1;
                    found.targets.push(Target::Dir { path, size: 0, files: 0, newest: None, keep_if: vec![] });
                }
            }
        }
        drop_denied(&mut found, ctx);
        ctx.found(0, found.files);
        let mut detail = self.info.detail.clone();
        for t in found.targets.iter().take(15) {
            detail.push_str(&format!("\n• {}", t.path().display()));
        }
        let label = self.info.label.clone();
        ctx.rename(&label, &detail, None);
        self.found = found;
    }

    fn clean(&mut self, ctx: &mut Ctx) -> Outcome {
        let mut done = Outcome::default();
        for (i, t) in self.found.targets.iter().enumerate() {
            ctx.freed(i as u64, &short(t.path()));
            // Removes only empty folders: never a file, even one created since the scan.
            fsrule::prune_empty(t.path());
            if std::fs::remove_dir(t.path()).is_ok() {
                done.count += 1;
            } else {
                done.failed += 1;
            }
        }
        done
    }
}

/// Without administrator rights, takes out what this user may not delete
/// (a folder under ProgramData owned by SYSTEM, a shortcut in the shared
/// Start menu), so the list does not offer what the clean would fail on.
fn drop_denied(found: &mut Found, ctx: &Ctx) {
    if !crate::elevate::is_elevated_cached() && fsrule::drop_denied(found) > 0 && found.targets.is_empty() {
        ctx.note(tr("Precisa de administrador", "Needs administrator rights"));
    }
}

/// Hidden, system and link folders are left alone.
fn special(meta: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const HIDDEN: u32 = 0x2;
    const SYSTEM: u32 = 0x4;
    const REPARSE: u32 = 0x400;
    meta.file_attributes() & (HIDDEN | SYSTEM | REPARSE) != 0
}

/// No files and no links anywhere below `dir`.
fn has_no_files(dir: &Path) -> bool {
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { return false };
        for e in rd.flatten() {
            let Ok(meta) = e.metadata() else { return false };
            if !meta.is_dir() || special(&meta) {
                return false;
            }
            stack.push(e.path());
        }
    }
    true
}

pub struct Shortcuts {
    info: Info,
    roots: Vec<PathBuf>,
    found: Found,
}

pub fn shortcuts(p: &Places) -> Vec<Shortcuts> {
    let public = std::env::var_os("PUBLIC").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Users\Public"));
    let make = |id: &str, label: &str, on: bool, roots: Vec<PathBuf>| {
        let detail = roots.iter().map(|r| r.display().to_string()).collect::<Vec<_>>().join("; ");
        let mut info = Info::new(id, Group::Leftovers, label, &detail, on);
        info.unit = Unit::Entries;
        Shortcuts { info, roots, found: Found::default() }
    };
    vec![
        make(
            "leftovers.start-menu",
            tr("Atalhos quebrados no Menu Iniciar", "Broken Start menu shortcuts"),
            true,
            vec![
                p.roaming.join(r"Microsoft\Windows\Start Menu\Programs"),
                p.programdata.join(r"Microsoft\Windows\Start Menu\Programs"),
            ],
        ),
        make(
            "leftovers.desktop",
            tr("Atalhos quebrados na Área de Trabalho", "Broken desktop shortcuts"),
            false,
            vec![p.home.join("Desktop"), public.join("Desktop")],
        ),
    ]
}

impl Task for Shortcuts {
    fn info(&self) -> &Info {
        &self.info
    }

    fn scan(&mut self, ctx: &mut Ctx) {
        let mut found = Found { since: Some(std::time::SystemTime::now()), ..Found::default() };
        let link: Option<IShellLinkW> = unsafe { CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok() };
        let Some(link) = link else {
            ctx.found(0, 0);
            return;
        };
        for root in &self.roots {
            let mut stack = vec![root.clone()];
            while let Some(dir) = stack.pop() {
                let Ok(rd) = std::fs::read_dir(&dir) else { continue };
                for e in rd.flatten() {
                    let path = e.path();
                    let Ok(meta) = e.metadata() else { continue };
                    if meta.is_dir() {
                        if !special(&meta) {
                            stack.push(path);
                        }
                        continue;
                    }
                    let is_lnk = path.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk"));
                    if is_lnk && target(&link, &path).is_some_and(|t| is_missing(&t)) {
                        ctx.status(&short(&path), false);
                        found.files += 1;
                        found.bytes += meta.len();
                        found.targets.push(Target::File { path, size: meta.len(), modified: meta.modified().ok() });
                    }
                }
            }
        }
        drop_denied(&mut found, ctx);
        ctx.found(0, found.files);
        let mut detail = self.info.detail.clone();
        for t in found.targets.iter().take(15) {
            detail.push_str(&format!("\n• {}", t.path().display()));
        }
        let label = self.info.label.clone();
        ctx.rename(&label, &detail, None);
        self.found = found;
    }

    fn clean(&mut self, ctx: &mut Ctx) -> Outcome {
        let done = fsrule::clean(&self.found, &mut |_, files, path| ctx.freed(files, &short(path)));
        Outcome { bytes: 0, count: done.files, failed: done.failed, skipped: done.skipped }
    }
}

/// Target of a `.lnk` file, as stored (no search for a moved file). Empty
/// targets, such as Windows Installer and Store app shortcuts, give `None`.
fn target(link: &IShellLinkW, lnk: &Path) -> Option<PathBuf> {
    let file: IPersistFile = link.cast().ok()?;
    unsafe { file.Load(&HSTRING::from(lnk), STGM_READ).ok()? };
    let mut buf = vec![0u16; 1024];
    unsafe { link.GetPath(&mut buf, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32).ok()? };
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    let raw = String::from_utf16_lossy(&buf[..end]);
    let path = expand_env(raw.trim());
    let b = path.as_bytes();
    (b.len() > 3 && b[1] == b':' && b[2] == b'\\').then(|| PathBuf::from(path))
}
