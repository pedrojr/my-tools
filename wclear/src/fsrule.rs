//! File rules: which files and folders a cleaning item takes, and how they
//! are measured and removed.
//!
//! Safety rules that apply to every item:
//! - symbolic links and junctions are never followed nor removed;
//! - folders such as the drive root, `C:\Windows` or the user profile are
//!   never walked recursively, even if a rule asks for it;
//! - files in use are skipped (the delete fails and the file stays).

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

pub const DAY: Duration = Duration::from_secs(24 * 60 * 60);

/// Age window, measured from the last write time.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Age {
    /// Only files at least this old.
    pub min: Option<Duration>,
    /// Only files younger than this.
    pub max: Option<Duration>,
}

impl Age {
    pub const ANY: Age = Age { min: None, max: None };

    pub fn older_than(d: Duration) -> Age {
        Age { min: Some(d), max: None }
    }

    pub fn days(n: u64) -> Age {
        Age::older_than(DAY * n as u32)
    }

    fn accepts(&self, modified: Option<SystemTime>, now: SystemTime) -> bool {
        if self.min.is_none() && self.max.is_none() {
            return true;
        }
        // Unknown or future dates count as "just changed": kept.
        let age = modified.and_then(|m| now.duration_since(m).ok()).unwrap_or(Duration::ZERO);
        self.min.is_none_or(|min| age >= min) && self.max.is_none_or(|max| age < max)
    }
}

/// How a folder name is matched by [`Spec::Dirs`].
#[derive(Clone, Debug)]
pub enum Name {
    Glob(String),
    /// A session id such as `0b5a2c3e-1f0d-4c8e-9d61-2f1a8e0b7d45`.
    Uuid,
}

impl Name {
    fn matches(&self, name: &str) -> bool {
        match self {
            Name::Glob(p) => glob(p, name),
            Name::Uuid => is_uuid(name),
        }
    }
}

/// One place to look.
#[derive(Clone, Debug)]
pub enum Spec {
    /// Files under `root` whose name matches one of `patterns`. `root` may
    /// have `*` in its folder names, for example `...\User Data\*\Cache`.
    Files { root: PathBuf, patterns: Vec<String>, recurse: bool, age: Age, prune: bool },
    /// Whole folders under `parent` whose name matches `name` and where
    /// nothing changed for `min_age`. A folder holding a file that matches
    /// `keep_if` (a lock of a running session, for example) is left alone.
    Dirs { parent: PathBuf, name: Name, min_age: Duration, keep_if: Vec<String> },
}

impl Spec {
    /// All files of a folder tree, of any age, with empty subfolders removed.
    pub fn tree(root: impl Into<PathBuf>) -> Spec {
        Spec::Files { root: root.into(), patterns: vec![], recurse: true, age: Age::ANY, prune: true }
    }

    /// Files of a folder tree older than `age`, with empty subfolders removed.
    pub fn tree_aged(root: impl Into<PathBuf>, age: Age) -> Spec {
        Spec::Files { root: root.into(), patterns: vec![], recurse: true, age, prune: true }
    }

    /// Takes nothing, but removes the empty subfolders of `root` after the
    /// clean (for example a project folder left empty by its sessions).
    pub fn prune_only(root: impl Into<PathBuf>) -> Spec {
        Spec::Files { root: root.into(), patterns: vec!["\0".into()], recurse: false, age: Age::ANY, prune: true }
    }

    /// Files of one folder (not its subfolders) matching `patterns`.
    pub fn files(root: impl Into<PathBuf>, patterns: &[&str], age: Age) -> Spec {
        let patterns = patterns.iter().map(|s| s.to_string()).collect();
        Spec::Files { root: root.into(), patterns, recurse: false, age, prune: false }
    }

    /// Files matching `patterns` in a folder and all its subfolders.
    pub fn files_deep(root: impl Into<PathBuf>, patterns: &[&str], age: Age) -> Spec {
        let patterns = patterns.iter().map(|s| s.to_string()).collect();
        Spec::Files { root: root.into(), patterns, recurse: true, age, prune: false }
    }
}

/// Something a scan found. Each one keeps what it looked like at scan time,
/// so the clean can leave it alone if it changed since (a session that was
/// opened again, for example).
#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    File {
        path: PathBuf,
        size: u64,
        modified: Option<SystemTime>,
    },
    /// `newest` is the latest change inside the folder; `keep_if` the lock
    /// files that keep it.
    Dir {
        path: PathBuf,
        size: u64,
        files: u64,
        newest: Option<SystemTime>,
        keep_if: Vec<String>,
    },
}

impl Target {
    pub fn size(&self) -> u64 {
        match self {
            Target::File { size, .. } | Target::Dir { size, .. } => *size,
        }
    }

    pub fn path(&self) -> &Path {
        match self {
            Target::File { path, .. } | Target::Dir { path, .. } => path,
        }
    }

    /// Files this target stands for, for the progress bar.
    pub fn files(&self) -> u64 {
        match self {
            Target::File { .. } => 1,
            Target::Dir { files, .. } => (*files).max(1),
        }
    }
}

/// What a scan found.
#[derive(Debug, Default)]
pub struct Found {
    pub targets: Vec<Target>,
    /// Folders whose empty subfolders are removed after the clean.
    pub prune: Vec<PathBuf>,
    pub bytes: u64,
    pub files: u64,
    /// When the scan started. Anything written after it is left alone.
    pub since: Option<SystemTime>,
}

/// What a clean did.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Cleaned {
    pub bytes: u64,
    pub files: u64,
    /// Items that could not be removed (in use, no permission).
    pub failed: u64,
    /// Items left alone because they changed after the scan.
    pub skipped: u64,
}

/// Walks the specs. `seen` holds every path already taken by another item,
/// so the same file is never counted twice. `tick` gets the running totals.
pub fn scan(specs: &[Spec], seen: &mut HashSet<String>, tick: &mut dyn FnMut(u64, u64, &Path)) -> Found {
    let now = SystemTime::now();
    let mut found = Found { since: Some(now), ..Found::default() };
    let mut last = Instant::now();
    for spec in specs {
        match spec {
            Spec::Files { root, patterns, recurse, age, prune } => {
                for root in expand(root) {
                    // A root that is itself a link or junction is not followed.
                    if is_link(&root) || ((*recurse || *prune) && is_protected(&root)) {
                        continue;
                    }
                    if *prune && root.is_dir() {
                        found.prune.push(root.clone());
                    }
                    walk_files(&root, patterns, *recurse, *age, now, seen, &mut found, &mut last, tick);
                }
            }
            Spec::Dirs { parent, name, min_age, keep_if } => {
                for parent in expand(parent) {
                    if is_link(&parent) || is_protected(&parent) {
                        continue;
                    }
                    for dir in list(&parent).into_iter().filter(|e| e.is_dir) {
                        if !name.matches(&dir.name) || !seen.insert(key(&dir.path)) {
                            continue;
                        }
                        let stats = tree_stats(&dir.path, keep_if);
                        let fresh = stats.newest.and_then(|n| now.duration_since(n).ok()).is_none_or(|a| a < *min_age);
                        if stats.locked || fresh {
                            seen.remove(&key(&dir.path));
                            continue;
                        }
                        found.bytes += stats.bytes;
                        found.files += stats.files.max(1);
                        found.targets.push(Target::Dir {
                            path: dir.path.clone(),
                            size: stats.bytes,
                            files: stats.files,
                            newest: stats.newest,
                            keep_if: keep_if.clone(),
                        });
                        tick(found.bytes, found.files, &dir.path);
                    }
                }
            }
        }
    }
    tick(found.bytes, found.files, Path::new(""));
    found
}

#[allow(clippy::too_many_arguments)]
fn walk_files(
    root: &Path,
    patterns: &[String],
    recurse: bool,
    age: Age,
    now: SystemTime,
    seen: &mut HashSet<String>,
    found: &mut Found,
    last: &mut Instant,
    tick: &mut dyn FnMut(u64, u64, &Path),
) {
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in list(&dir) {
            if entry.is_dir {
                if recurse {
                    stack.push(entry.path);
                }
                continue;
            }
            let matches = patterns.is_empty() || patterns.iter().any(|p| glob(p, &entry.name));
            if !matches || !age.accepts(entry.modified, now) || !seen.insert(key(&entry.path)) {
                continue;
            }
            found.bytes += entry.size;
            found.files += 1;
            if last.elapsed() > Duration::from_millis(80) {
                *last = Instant::now();
                tick(found.bytes, found.files, &entry.path);
            }
            found.targets.push(Target::File { path: entry.path, size: entry.size, modified: entry.modified });
        }
    }
}

/// Removes what a scan found. `tick` gets the bytes freed and the files
/// handled so far (removed, failed or skipped), for the progress bar.
pub fn clean(found: &Found, tick: &mut dyn FnMut(u64, u64, &Path)) -> Cleaned {
    let mut done = Cleaned::default();
    let mut handled = 0u64;
    let mut last = Instant::now();
    for target in &found.targets {
        handled += target.files();
        match state(target, found.since) {
            State::Gone => {}
            State::Changed => done.skipped += 1,
            State::Same => {
                let (ok, freed) = match target {
                    Target::File { path, size, .. } => {
                        let ok = remove_file(path);
                        (ok, if ok { *size } else { 0 })
                    }
                    Target::Dir { path, size, .. } => remove_dir(path, *size),
                };
                done.bytes += freed;
                if ok {
                    done.files += target.files();
                } else {
                    done.failed += 1;
                }
            }
        }
        if last.elapsed() > Duration::from_millis(80) {
            last = Instant::now();
            tick(done.bytes, handled, target.path());
        }
    }
    for root in &found.prune {
        prune_empty(root);
    }
    tick(done.bytes, handled, Path::new(""));
    done
}

/// Takes out of `found` what this user may not delete, so the list never
/// shows space that a clean without administrator rights cannot free.
/// Only targets under Windows, ProgramData and Program Files are probed:
/// what lives in the user's profile is the user's. Returns how many went.
pub fn drop_denied(found: &mut Found) -> u64 {
    let roots: Vec<String> = ["SystemRoot", "ProgramData", "ProgramFiles", "ProgramFiles(x86)"]
        .iter()
        .filter_map(|n| std::env::var(n).ok())
        .map(|v| format!("{}\\", v.to_lowercase().trim_end_matches('\\')))
        .collect();
    let before = found.targets.len();
    found.targets.retain(|t| {
        let k = key(t.path());
        !(roots.iter().any(|r| k.starts_with(r)) && denied(t.path()))
    });
    found.bytes = found.targets.iter().map(Target::size).sum();
    found.files = found.targets.iter().map(Target::files).sum();
    (before - found.targets.len()) as u64
}

/// True when opening `path` for deletion is refused for lack of rights. A
/// file in use is not "denied": it may be free by the time of the clean.
#[cfg(windows)]
fn denied(path: &Path) -> bool {
    use std::os::windows::fs::OpenOptionsExt;
    const DELETE: u32 = 0x0001_0000;
    const SHARE_ALL: u32 = 0x7;
    const OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    const BACKUP_SEMANTICS: u32 = 0x0200_0000; // needed to open a folder
    const ERROR_ACCESS_DENIED: i32 = 5;
    match std::fs::OpenOptions::new()
        .access_mode(DELETE)
        .share_mode(SHARE_ALL)
        .custom_flags(OPEN_REPARSE_POINT | BACKUP_SEMANTICS)
        .open(path)
    {
        Ok(_) => false,
        Err(e) => e.raw_os_error() == Some(ERROR_ACCESS_DENIED),
    }
}

#[cfg(not(windows))]
fn denied(_: &Path) -> bool {
    false
}

enum State {
    /// As the scan saw it: can go.
    Same,
    /// Written after the scan started (a session opened again, a cache
    /// entry rewritten): left alone.
    Changed,
    /// Already gone, removed by someone else.
    Gone,
}

/// Compares `target` with what the scan saw. Times are compared with the
/// scan's start, not with the scan's own reading: the date Windows keeps in
/// the folder listing can lag behind the file's real one, and an exact
/// comparison would skip files nobody touched. The scan's start gets some
/// slack: Windows stamps files from a coarse clock (about 15 ms a tick, 2 s on
/// FAT), so a file written right after the scan can carry an earlier time.
fn state(target: &Target, since: Option<SystemTime>) -> State {
    const CLOCK_SLACK: Duration = Duration::from_secs(2);
    let since = since.map(|s| s.checked_sub(CLOCK_SLACK).unwrap_or(s));
    let newer = |t: Option<SystemTime>, seen: Option<SystemTime>| match (t, since) {
        (Some(t), Some(since)) => t > since && Some(t) != seen,
        _ => t != seen,
    };
    match target {
        Target::File { path, modified, .. } => match std::fs::symlink_metadata(path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => State::Gone,
            Err(_) => State::Same, // unreadable now; the delete will tell
            Ok(m) if m.file_type().is_symlink() || is_reparse(&m) => State::Changed,
            Ok(m) if newer(m.modified().ok(), *modified) => State::Changed,
            Ok(_) => State::Same,
        },
        Target::Dir { path, newest, keep_if, .. } => {
            if !path.exists() && !is_link(path) {
                return State::Gone;
            }
            if is_link(path) || !path.is_dir() {
                return State::Changed;
            }
            let stats = tree_stats(path, keep_if);
            if stats.locked || newer(stats.newest, *newest) { State::Changed } else { State::Same }
        }
    }
}

/// A symbolic link or junction (or any other reparse point).
fn is_link(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink() || is_reparse(&m))
}

fn remove_file(path: &Path) -> bool {
    match std::fs::remove_file(path) {
        Ok(()) => true,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => true,
        Err(_) => {
            // Read-only files: clear the flag and try once more.
            let Ok(meta) = std::fs::symlink_metadata(path) else { return false };
            let mut perms = meta.permissions();
            if !perms.readonly() {
                return false;
            }
            #[allow(clippy::permissions_set_readonly_false)]
            perms.set_readonly(false);
            std::fs::set_permissions(path, perms).is_ok() && std::fs::remove_file(path).is_ok()
        }
    }
}

/// Removes a folder tree of `size` bytes. Files that fail (in use) stay,
/// together with the folders that hold them. Returns whether the whole
/// folder went, and the bytes actually freed.
fn remove_dir(path: &Path, size: u64) -> (bool, u64) {
    if std::fs::remove_dir_all(path).is_ok() || !path.exists() {
        return (true, size);
    }
    // Second pass, file by file, so whatever can go does go.
    let mut stack = vec![path.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in list(&dir) {
            if entry.is_dir {
                stack.push(entry.path);
            } else {
                remove_file(&entry.path);
            }
        }
    }
    prune_empty(path);
    let _ = std::fs::remove_dir(path);
    if !path.exists() {
        return (true, size);
    }
    let left = tree_stats(path, &[]).bytes;
    (false, size.saturating_sub(left))
}

/// Removes empty folders below `root` (not `root` itself), bottom-up.
pub fn prune_empty(root: &Path) {
    fn visit(dir: &Path) -> bool {
        let mut empty = true;
        for entry in list(dir) {
            if entry.is_dir && visit(&entry.path) {
                let _ = std::fs::remove_dir(&entry.path);
                empty &= !entry.path.exists();
            } else {
                empty = false;
            }
        }
        empty && raw_entries(dir) == 0
    }
    visit(root);
}

struct Entry {
    path: PathBuf,
    name: String,
    is_dir: bool,
    size: u64,
    modified: Option<SystemTime>,
}

/// Folder contents, without links and junctions.
fn list(dir: &Path) -> Vec<Entry> {
    let Ok(rd) = std::fs::read_dir(dir) else { return vec![] };
    rd.flatten()
        .filter_map(|e| {
            let meta = e.metadata().ok()?; // does not follow links on Windows
            if meta.file_type().is_symlink() || is_reparse(&meta) {
                return None;
            }
            Some(Entry {
                name: e.file_name().to_string_lossy().into_owned(),
                path: e.path(),
                is_dir: meta.is_dir(),
                size: if meta.is_dir() { 0 } else { meta.len() },
                modified: meta.modified().ok(),
            })
        })
        .collect()
}

/// Number of entries, links included (an empty-looking folder that holds a
/// link is not empty).
fn raw_entries(dir: &Path) -> usize {
    std::fs::read_dir(dir).map(|rd| rd.count()).unwrap_or(1)
}

#[cfg(windows)]
fn is_reparse(meta: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    meta.file_attributes() & 0x400 != 0 // FILE_ATTRIBUTE_REPARSE_POINT
}

#[cfg(not(windows))]
fn is_reparse(_: &std::fs::Metadata) -> bool {
    false
}

#[derive(Default)]
struct TreeStats {
    bytes: u64,
    files: u64,
    newest: Option<SystemTime>,
    locked: bool,
}

fn tree_stats(root: &Path, keep_if: &[String]) -> TreeStats {
    let mut s = TreeStats::default();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for e in list(&dir) {
            if e.is_dir {
                stack.push(e.path);
                continue;
            }
            if keep_if.iter().any(|p| glob(p, &e.name)) {
                s.locked = true;
            }
            s.bytes += e.size;
            s.files += 1;
            if e.modified > s.newest {
                s.newest = e.modified;
            }
        }
    }
    if s.files == 0 {
        // An empty folder: its own date tells when it was last used.
        s.newest = std::fs::metadata(root).and_then(|m| m.modified()).ok();
    }
    s
}

/// Expands `*` and `?` in folder names. Paths without wildcards come back
/// as they are, if they exist.
pub fn expand(path: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = vec![PathBuf::new()];
    for comp in path.components() {
        let part = comp.as_os_str().to_string_lossy();
        if part.contains('*') || part.contains('?') {
            let mut next = Vec::new();
            for base in &out {
                for e in list(base).into_iter().filter(|e| e.is_dir) {
                    if glob(&part, &e.name) {
                        next.push(e.path);
                    }
                }
            }
            out = next;
        } else {
            for p in &mut out {
                p.push(comp.as_os_str());
            }
        }
        if out.is_empty() {
            break;
        }
    }
    out.retain(|p| p.exists());
    out
}

/// Folders never walked as a whole.
fn is_protected(path: &Path) -> bool {
    let p = key(path);
    let p = p.trim_end_matches('\\');
    if p.len() <= 3 || path.components().count() <= 1 {
        return true; // a drive root, or a relative name
    }
    let env = |n: &str| std::env::var(n).ok().map(|v| v.to_lowercase().trim_end_matches('\\').to_string());
    let mut roots: Vec<String> = [
        "SystemRoot",
        "windir",
        "USERPROFILE",
        "APPDATA",
        "LOCALAPPDATA",
        "ProgramData",
        "ProgramFiles",
        "ProgramFiles(x86)",
        "PUBLIC",
    ]
    .iter()
    .filter_map(|n| env(n))
    .collect();
    if let Some(w) = env("SystemRoot") {
        roots.push(format!("{w}\\system32"));
        roots.push(format!("{w}\\syswow64"));
    }
    if let Some(u) = env("USERPROFILE") {
        for sub in ["documents", "desktop", "downloads", "pictures", "videos", "music", "onedrive", "appdata"] {
            roots.push(format!("{u}\\{sub}"));
        }
    }
    roots.iter().any(|r| r == p)
}

fn key(path: &Path) -> String {
    path.to_string_lossy().to_lowercase().replace('/', "\\")
}

/// Case-insensitive match with `*` (any run) and `?` (one character).
pub fn glob(pattern: &str, name: &str) -> bool {
    let p: Vec<char> = pattern.to_lowercase().chars().collect();
    let n: Vec<char> = name.to_lowercase().chars().collect();
    let (mut pi, mut ni) = (0, 0);
    let (mut star, mut mark) = (None, 0);
    while ni < n.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == n[ni]) {
            pi += 1;
            ni += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = Some(pi);
            mark = ni;
            pi += 1;
        } else if let Some(s) = star {
            pi = s + 1;
            mark += 1;
            ni = mark;
        } else {
            return false;
        }
    }
    p[pi..].iter().all(|&c| c == '*')
}

pub fn is_uuid(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 36
        && b.iter().enumerate().all(|(i, c)| match i {
            8 | 13 | 18 | 23 => *c == b'-',
            _ => c.is_ascii_hexdigit(),
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("wclear-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn age_file(path: &Path, days: u64) {
        let f = std::fs::File::options().write(true).open(path).unwrap();
        f.set_modified(SystemTime::now() - DAY * days as u32).unwrap();
    }

    #[test]
    fn glob_matches_like_windows() {
        assert!(glob("*.tmp", "A.TMP"));
        assert!(glob("thumbcache_*.db", "thumbcache_256.db"));
        assert!(glob("Profile *", "Profile 2"));
        assert!(glob("file?.chk", "file0.chk"));
        assert!(!glob("*.log", "app.log.txt"));
        assert!(glob("*", ""));
        assert!(!glob("a*b", "acd"));
    }

    #[test]
    fn uuid_detection() {
        assert!(is_uuid("0b5a2c3e-1f0d-4c8e-9d61-2f1a8e0b7d45"));
        assert!(!is_uuid("memory"));
        assert!(!is_uuid("0b5a2c3e-1f0d-4c8e-9d61-2f1a8e0b7d4"));
    }

    #[test]
    fn age_window() {
        let now = SystemTime::now();
        let old = Some(now - DAY * 10);
        let new = Some(now - Duration::from_secs(60));
        assert!(Age::days(7).accepts(old, now));
        assert!(!Age::days(7).accepts(new, now));
        let window = Age { min: Some(DAY), max: Some(DAY * 7) };
        assert!(!window.accepts(old, now));
        assert!(Age::ANY.accepts(None, now));
        assert!(!Age::days(1).accepts(None, now));
    }

    #[test]
    fn scans_and_cleans_old_files_only() {
        let root = temp("files");
        std::fs::create_dir_all(root.join("sub")).unwrap();
        std::fs::write(root.join("old.tmp"), b"12345").unwrap();
        std::fs::write(root.join("sub").join("old.log"), b"123").unwrap();
        std::fs::write(root.join("new.tmp"), b"1").unwrap();
        age_file(&root.join("old.tmp"), 30);
        age_file(&root.join("sub").join("old.log"), 30);

        let specs = [Spec::tree_aged(&root, Age::days(7))];
        let found = scan(&specs, &mut HashSet::new(), &mut |_, _, _| {});
        assert_eq!(found.bytes, 8);
        assert_eq!(found.files, 2);

        let done = clean(&found, &mut |_, _, _| {});
        assert_eq!(done, Cleaned { bytes: 8, files: 2, failed: 0, skipped: 0 });
        assert!(root.join("new.tmp").exists());
        assert!(!root.join("sub").exists(), "empty subfolder is pruned");
        assert!(root.exists(), "the root itself stays");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn same_file_is_counted_once() {
        let root = temp("dupes");
        std::fs::write(root.join("a.tmp"), b"abc").unwrap();
        let mut seen = HashSet::new();
        let first = scan(&[Spec::tree(&root)], &mut seen, &mut |_, _, _| {});
        let second = scan(&[Spec::files(&root, &["*.tmp"], Age::ANY)], &mut seen, &mut |_, _, _| {});
        assert_eq!((first.bytes, second.bytes), (3, 0));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn session_folders_go_whole_unless_recent_or_locked() {
        let root = temp("dirs");
        let old = root.join("0b5a2c3e-1f0d-4c8e-9d61-2f1a8e0b7d45");
        let locked = root.join("1b5a2c3e-1f0d-4c8e-9d61-2f1a8e0b7d45");
        let recent = root.join("2b5a2c3e-1f0d-4c8e-9d61-2f1a8e0b7d45");
        let memory = root.join("memory");
        for d in [&old, &locked, &recent, &memory] {
            std::fs::create_dir_all(d).unwrap();
            std::fs::write(d.join("data.json"), b"1234").unwrap();
        }
        std::fs::write(locked.join("inuse.1.lock"), b"").unwrap();
        for d in [&old, &locked, &memory] {
            for f in std::fs::read_dir(d).unwrap() {
                age_file(&f.unwrap().path(), 40);
            }
        }
        let spec = Spec::Dirs {
            parent: root.clone(),
            name: Name::Uuid,
            min_age: DAY * 15,
            keep_if: vec!["inuse.*.lock".into()],
        };
        let found = scan(&[spec], &mut HashSet::new(), &mut |_, _, _| {});
        let paths: Vec<_> = found.targets.iter().map(|t| (t.path().to_path_buf(), t.size())).collect();
        assert_eq!(paths, vec![(old.clone(), 4)]);
        clean(&found, &mut |_, _, _| {});
        assert!(!old.exists() && locked.exists() && recent.exists() && memory.exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn what_changed_after_the_scan_stays() {
        let root = temp("changed");
        let session = root.join("0b5a2c3e-1f0d-4c8e-9d61-2f1a8e0b7d45");
        std::fs::create_dir_all(&session).unwrap();
        std::fs::write(root.join("old.log"), b"12").unwrap();
        std::fs::write(session.join("data.json"), b"1234").unwrap();
        age_file(&root.join("old.log"), 30);
        age_file(&session.join("data.json"), 30);
        let specs = [
            Spec::files(&root, &["*.log"], Age::days(7)),
            Spec::Dirs { parent: root.clone(), name: Name::Uuid, min_age: DAY * 15, keep_if: vec![] },
        ];
        let found = scan(&specs, &mut HashSet::new(), &mut |_, _, _| {});
        assert_eq!(found.targets.len(), 2);

        // Both are used again before the clean.
        std::fs::write(root.join("old.log"), b"123").unwrap();
        std::fs::write(session.join("data.json"), b"12345").unwrap();
        let done = clean(&found, &mut |_, _, _| {});
        assert_eq!(done, Cleaned { skipped: 2, ..Cleaned::default() });
        assert!(root.join("old.log").exists() && session.join("data.json").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn files_removed_by_someone_else_are_not_failures() {
        let root = temp("gone");
        std::fs::write(root.join("a.tmp"), b"abc").unwrap();
        let found = scan(&[Spec::tree(&root)], &mut HashSet::new(), &mut |_, _, _| {});
        std::fs::remove_file(root.join("a.tmp")).unwrap();
        let mut last = (0, 0);
        let done = clean(&found, &mut |bytes, files, _| last = (bytes, files));
        assert_eq!(done, Cleaned::default());
        assert_eq!(last, (0, 1), "the progress still counts the file as handled");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn read_only_files_go_too() {
        let root = temp("readonly");
        let f = root.join("ro.tmp");
        std::fs::write(&f, b"abcd").unwrap();
        let mut perms = std::fs::metadata(&f).unwrap().permissions();
        perms.set_readonly(true);
        std::fs::set_permissions(&f, perms).unwrap();
        let found = scan(&[Spec::tree(&root)], &mut HashSet::new(), &mut |_, _, _| {});
        let done = clean(&found, &mut |_, _, _| {});
        assert_eq!(done, Cleaned { bytes: 4, files: 1, failed: 0, skipped: 0 });
        assert!(!f.exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(windows)]
    #[test]
    fn a_file_in_use_is_a_failure_and_the_rest_goes() {
        use std::os::windows::fs::OpenOptionsExt;
        let root = temp("inuse");
        let busy = root.join("busy.tmp");
        std::fs::write(&busy, b"12345").unwrap();
        std::fs::write(root.join("free.tmp"), b"12").unwrap();
        let found = scan(&[Spec::tree(&root)], &mut HashSet::new(), &mut |_, _, _| {});
        // No FILE_SHARE_DELETE: the delete fails while this handle is open.
        let handle = std::fs::OpenOptions::new().read(true).share_mode(1).open(&busy).unwrap();
        let done = clean(&found, &mut |_, _, _| {});
        drop(handle);
        assert_eq!(done, Cleaned { bytes: 2, files: 1, failed: 1, skipped: 0 });
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn wildcards_in_folder_names() {
        let root = temp("expand");
        for p in ["Default", "Profile 1", "Other"] {
            std::fs::create_dir_all(root.join(p).join("Cache")).unwrap();
        }
        let mut got = expand(&root.join("Profile *").join("Cache"));
        got.extend(expand(&root.join("Default").join("Cache")));
        assert_eq!(got.len(), 2);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn protected_folders_are_not_walked() {
        assert!(is_protected(Path::new("C:\\")));
        if let Ok(w) = std::env::var("SystemRoot") {
            assert!(is_protected(Path::new(&w)));
            assert!(!is_protected(&Path::new(&w).join("Temp")));
        }
        if let Ok(u) = std::env::var("USERPROFILE") {
            assert!(is_protected(&Path::new(&u).join("Downloads")));
        }
    }
}
