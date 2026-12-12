//! File-based items that Windows Disk Cleanup does not cover: system
//! temporary files and logs, caches of browsers, apps and developer tools,
//! and old AI sessions.
//!
//! Only caches, temporary files, logs and crash dumps are taken. Cookies,
//! history, passwords and documents are never touched.

use std::path::PathBuf;

use common::tr;

use crate::fsrule::{Age, DAY, Name, Spec};
use crate::task::{FileTask, Group, Info, Task};

/// Known folders, read from the environment.
pub struct Places {
    pub home: PathBuf,
    pub local: PathBuf,
    pub roaming: PathBuf,
    pub locallow: PathBuf,
    pub windir: PathBuf,
    pub programdata: PathBuf,
    pub sysdrive: PathBuf,
    pub temp: PathBuf,
}

impl Places {
    pub fn from_env() -> Self {
        let var = |n: &str, d: &str| PathBuf::from(std::env::var_os(n).unwrap_or_else(|| d.into()));
        let home = var("USERPROFILE", "C:\\Users\\Default");
        let sysdrive = var("SystemDrive", "C:");
        Places {
            local: var("LOCALAPPDATA", &home.join("AppData\\Local").to_string_lossy()),
            roaming: var("APPDATA", &home.join("AppData\\Roaming").to_string_lossy()),
            locallow: home.join("AppData").join("LocalLow"),
            windir: var("SystemRoot", "C:\\Windows"),
            programdata: var("ProgramData", "C:\\ProgramData"),
            temp: var("TEMP", &home.join("AppData\\Local\\Temp").to_string_lossy()),
            sysdrive: PathBuf::from(format!("{}\\", sysdrive.to_string_lossy().trim_end_matches('\\'))),
            home,
        }
    }
}

/// Cache folders of Chromium and Electron profiles.
const CHROMIUM_CACHES: &[&str] = &[
    "Cache",
    "Code Cache",
    "GPUCache",
    "DawnCache",
    "DawnGraphiteCache",
    "DawnWebGPUCache",
    "Media Cache",
    "Service Worker\\CacheStorage",
    "Service Worker\\ScriptCache",
];

/// Cache folders that sit next to the profiles.
const CHROMIUM_SHARED: &[&str] = &["ShaderCache", "GrShaderCache", "GraphiteDawnCache", "Crashpad\\reports"];

const PROFILES: &[&str] = &["Default", "Profile *", "Guest Profile", "System Profile"];

fn chromium(user_data: PathBuf) -> Vec<Spec> {
    let mut specs = Vec::new();
    for profile in PROFILES {
        for cache in CHROMIUM_CACHES {
            specs.push(Spec::tree(user_data.join(profile).join(cache)));
        }
    }
    for shared in CHROMIUM_SHARED {
        specs.push(Spec::tree(user_data.join(shared)));
    }
    specs
}

/// An Electron app keeps one profile in its own data folder.
fn electron(root: PathBuf) -> Vec<Spec> {
    let mut specs: Vec<Spec> = CHROMIUM_CACHES.iter().map(|c| Spec::tree(root.join(c))).collect();
    specs.extend(CHROMIUM_SHARED.iter().map(|c| Spec::tree(root.join(c))));
    specs.push(Spec::tree_aged(root.join("logs"), Age::days(7)));
    specs
}

fn item(id: &str, group: Group, label: &str, detail: &str, on: bool, specs: Vec<Spec>) -> FileTask {
    FileTask::new(Info::new(id, group, label, detail, on), specs)
}

/// System items that Windows Disk Cleanup does not cover.
pub fn system(p: &Places) -> Vec<FileTask> {
    let w = &p.windir;
    vec![
        // Takes the place of Disk Cleanup's "Temporary Files" handler, which
        // reports read-only files (Git objects, for example) but never removes them.
        item(
            "system.temp",
            Group::System,
            tr("Arquivos temporários com mais de 1 dia", "Temporary files older than 1 day"),
            "%TEMP%, Windows\\Temp, Windows\\SystemTemp",
            true,
            vec![
                Spec::tree_aged(&p.temp, Age::days(1)),
                Spec::tree_aged(w.join("Temp"), Age::days(1)),
                Spec::tree_aged(w.join("SystemTemp"), Age::days(1)),
            ],
        ),
        item(
            "system.crash-dumps",
            Group::System,
            tr("Despejos de memória de programas", "Program crash dumps"),
            "%LOCALAPPDATA%\\CrashDumps, Windows\\LiveKernelReports",
            true,
            vec![
                Spec::files(p.local.join("CrashDumps"), &["*.dmp"], Age::ANY),
                Spec::files_deep(w.join("LiveKernelReports"), &["*.dmp"], Age::ANY),
                Spec::files_deep(
                    p.local.join("Microsoft\\Windows\\TaskManager\\LiveKernelDumps"),
                    &["*.dmp"],
                    Age::ANY,
                ),
            ],
        ),
        item(
            "system.wer-user",
            Group::System,
            tr("Relatórios de erro do usuário", "User error reports"),
            "%LOCALAPPDATA%\\Microsoft\\Windows\\WER",
            true,
            ["ReportArchive", "ReportQueue", "Temp"]
                .iter()
                .map(|d| Spec::tree(p.local.join("Microsoft\\Windows\\WER").join(d)))
                .collect(),
        ),
        item(
            "system.logs",
            Group::System,
            tr("Logs do Windows com mais de 7 dias", "Windows logs older than 7 days"),
            "Windows\\*.log, Logs, Debug, security\\logs, System32\\LogFiles, wbem\\Logs, SoftwareDistribution\\*.log",
            true,
            vec![
                Spec::files(w, &["*.log"], Age::days(7)),
                // Also cleaned by Disk Cleanup's "Temporary Files" handler, which wclear skips.
                Spec::files_deep(w.join("Logs"), &[], Age::days(7)),
                Spec::files_deep(w.join("System32\\LogFiles"), &[], Age::days(7)),
                Spec::files_deep(p.programdata.join("Microsoft\\WDF"), &[], Age::days(7)),
                Spec::files_deep(p.programdata.join("Microsoft\\Windows\\HiveUpload"), &[], Age::days(7)),
                Spec::files(w.join("Debug"), &["*.log"], Age::days(7)),
                Spec::files(w.join("security\\logs"), &["*.log", "*.old"], Age::days(7)),
                Spec::files(w.join("System32\\wbem\\Logs"), &["*.log", "*.lo_"], Age::days(7)),
                Spec::files(w.join("SoftwareDistribution"), &["*.log"], Age::days(7)),
            ],
        ),
        item(
            "system.chkdsk",
            Group::System,
            tr("Fragmentos do Chkdsk", "Chkdsk file fragments"),
            "C:\\File*.chk",
            true,
            vec![Spec::files(&p.sysdrive, &["File*.chk"], Age::ANY)],
        ),
        item(
            "system.cryptnet",
            Group::System,
            tr("Cache de certificados baixados", "Downloaded certificate cache"),
            "%USERPROFILE%\\AppData\\LocalLow\\Microsoft\\CryptnetUrlCache",
            true,
            vec![Spec::tree(p.locallow.join("Microsoft\\CryptnetUrlCache"))],
        ),
        item(
            "system.shell-temp",
            Group::System,
            tr("Temporários da interface do Windows", "Windows shell temporary files"),
            "%LOCALAPPDATA%\\Packages\\MicrosoftWindows.Client.CBS_cw5n1h2txyewy\\TempState",
            true,
            vec![Spec::tree(p.local.join("Packages\\MicrosoftWindows.Client.CBS_cw5n1h2txyewy\\TempState"))],
        ),
        item(
            "system.store-temp",
            Group::System,
            tr("Temporários de apps da Microsoft Store", "Microsoft Store app temporary files"),
            tr(
                "Packages\\*\\TempState e AC\\Temp, arquivos com mais de 7 dias",
                "Packages\\*\\TempState and AC\\Temp, files older than 7 days",
            ),
            true,
            vec![
                Spec::tree_aged(p.local.join("Packages\\*\\TempState"), Age::days(7)),
                Spec::tree_aged(p.local.join("Packages\\*\\AC\\Temp"), Age::days(7)),
            ],
        ),
        item(
            "system.notifications",
            Group::System,
            tr("Imagens de notificações", "Notification images"),
            "%LOCALAPPDATA%\\Microsoft\\Windows\\Notifications\\wpnidm",
            true,
            vec![Spec::files(p.local.join("Microsoft\\Windows\\Notifications\\wpnidm"), &["*.jpg", "*.png"], Age::ANY)],
        ),
        item(
            "system.driver-installers",
            Group::System,
            tr("Instaladores de driver de vídeo extraídos", "Extracted graphics driver installers"),
            "C:\\NVIDIA, C:\\AMD, ProgramData\\NVIDIA Corporation\\Downloader",
            true,
            vec![
                Spec::tree(p.sysdrive.join("NVIDIA")),
                Spec::tree(p.sysdrive.join("AMD")),
                Spec::tree(p.programdata.join("NVIDIA Corporation\\Downloader")),
            ],
        ),
        item(
            "system.gpu-shaders",
            Group::System,
            tr("Cache de shaders da placa de vídeo", "Graphics card shader cache"),
            tr(
                "NVIDIA, AMD e Intel. Jogos ficam mais lentos na primeira abertura depois de limpar.",
                "NVIDIA, AMD and Intel. Games load slower the first time after cleaning.",
            ),
            false,
            vec![
                Spec::tree(p.local.join("NVIDIA\\DXCache")),
                Spec::tree(p.local.join("NVIDIA\\GLCache")),
                Spec::tree(p.local.join("AMD\\DxCache")),
                Spec::tree(p.local.join("AMD\\DxcCache")),
                Spec::tree(p.local.join("AMD\\GLCache")),
                Spec::tree(p.local.join("AMD\\VkCache")),
                Spec::tree(p.local.join("Intel\\ShaderCache")),
                Spec::tree(p.programdata.join("NVIDIA Corporation\\NV_Cache")),
            ],
        ),
        item(
            "system.prefetch",
            Group::System,
            tr("Prefetch com mais de 14 dias", "Prefetch data older than 14 days"),
            tr(
                "Windows\\Prefetch. Precisa de administrador. Pode deixar a abertura de programas um pouco mais lenta.",
                "Windows\\Prefetch. Needs administrator rights. Programs may start a bit slower.",
            ),
            false,
            vec![Spec::files(w.join("Prefetch"), &["*.pf"], Age::days(14))],
        ),
    ]
}

/// AI assistant sessions untouched for `days` days.
pub fn ai(p: &Places, days: u32) -> Vec<FileTask> {
    let age = Age::days(days as u64);
    let min_age = DAY * days;
    let claude = p.home.join(".claude");
    let copilot = p.home.join(".copilot");
    let detail = |what: &str| {
        format!("{what} ({} {days} {})", tr("sem uso há mais de", "unused for more than"), tr("dias", "days"))
    };
    let label = |name: &str| {
        format!("{name}: {} {days} {}", tr("sessões com mais de", "sessions older than"), tr("dias", "days"))
    };
    vec![
        item(
            "ai.claude-code",
            Group::Ai,
            &label("Claude Code"),
            &detail(tr(
                "~\\.claude: projects\\*\\<sessão>.jsonl e pastas da sessão, file-history, session-env, todos, shell-snapshots, debug. A pasta memory é mantida",
                "~\\.claude: projects\\*\\<session>.jsonl and session folders, file-history, session-env, todos, shell-snapshots, debug. The memory folder is kept",
            )),
            true,
            vec![
                Spec::files(claude.join("projects\\*"), &["*.jsonl"], age),
                Spec::Dirs { parent: claude.join("projects\\*"), name: Name::Uuid, min_age, keep_if: vec![] },
                Spec::Dirs { parent: claude.join("file-history"), name: Name::Uuid, min_age, keep_if: vec![] },
                Spec::Dirs { parent: claude.join("session-env"), name: Name::Uuid, min_age, keep_if: vec![] },
                Spec::tree_aged(claude.join("todos"), age),
                Spec::tree_aged(claude.join("shell-snapshots"), age),
                Spec::tree_aged(claude.join("debug"), age),
                Spec::tree_aged(claude.join("paste-cache"), age),
                Spec::prune_only(claude.join("projects")),
            ],
        ),
        item(
            "ai.codex",
            Group::Ai,
            &label("Codex"),
            &detail("~\\.codex\\sessions, archived_sessions, log"),
            true,
            vec![
                Spec::tree_aged(p.home.join(".codex\\sessions"), age),
                Spec::tree_aged(p.home.join(".codex\\archived_sessions"), age),
                Spec::tree_aged(p.home.join(".codex\\log"), age),
            ],
        ),
        item(
            "ai.gemini",
            Group::Ai,
            &label("Gemini CLI"),
            &detail("~\\.gemini\\tmp"),
            true,
            vec![Spec::tree_aged(p.home.join(".gemini\\tmp"), age)],
        ),
        item(
            "ai.copilot-cli",
            Group::Ai,
            &label("GitHub Copilot CLI"),
            &detail("~\\.copilot\\session-state, logs"),
            true,
            vec![
                Spec::Dirs {
                    parent: copilot.join("session-state"),
                    name: Name::Glob("*".into()),
                    min_age,
                    keep_if: vec!["inuse.*.lock".into()],
                },
                Spec::files(copilot.join("session-state"), &["*.jsonl"], age),
                Spec::tree_aged(copilot.join("logs"), age),
            ],
        ),
        item(
            "ai.vscode-chat",
            Group::Ai,
            &label("VS Code Chat"),
            &detail("%APPDATA%\\Code\\User\\workspaceStorage\\*\\chatSessions, chatEditingSessions"),
            true,
            vec![
                Spec::files(
                    p.roaming.join("Code\\User\\workspaceStorage\\*\\chatSessions"),
                    &["*.json", "*.jsonl"],
                    age,
                ),
                Spec::files(
                    p.roaming.join("Code\\User\\globalStorage\\emptyWindowChatSessions"),
                    &["*.json", "*.jsonl"],
                    age,
                ),
                Spec::Dirs {
                    parent: p.roaming.join("Code\\User\\workspaceStorage\\*\\chatEditingSessions"),
                    name: Name::Glob("*".into()),
                    min_age,
                    keep_if: vec![],
                },
            ],
        ),
    ]
}

/// Browser caches. Cookies, history and passwords stay.
pub fn browsers(p: &Places) -> Vec<FileTask> {
    let l = &p.local;
    let chromium_browsers = [
        ("browser.chrome", "Google Chrome", l.join("Google\\Chrome\\User Data")),
        ("browser.edge", "Microsoft Edge", l.join("Microsoft\\Edge\\User Data")),
        ("browser.brave", "Brave", l.join("BraveSoftware\\Brave-Browser\\User Data")),
        ("browser.vivaldi", "Vivaldi", l.join("Vivaldi\\User Data")),
        ("browser.chromium", "Chromium", l.join("Chromium\\User Data")),
    ];
    let cache = tr("cache", "cache");
    let mut out: Vec<FileTask> = chromium_browsers
        .into_iter()
        .map(|(id, name, dir)| {
            let detail = format!("{} ({})", dir.display(), tr("só cache", "cache only"));
            item(id, Group::Browsers, &format!("{name}: {cache}"), &detail, true, chromium(dir))
        })
        .collect();
    for (id, name, folder) in
        [("browser.opera", "Opera", "Opera Stable"), ("browser.opera-gx", "Opera GX", "Opera GX Stable")]
    {
        let mut specs = electron(p.roaming.join("Opera Software").join(folder));
        specs.extend(electron(l.join("Opera Software").join(folder)));
        out.push(item(
            id,
            Group::Browsers,
            &format!("{name}: {cache}"),
            &format!("Opera Software\\{folder}"),
            true,
            specs,
        ));
    }
    let ff = l.join("Mozilla\\Firefox\\Profiles\\*");
    out.push(item(
        "browser.firefox",
        Group::Browsers,
        &format!("Firefox: {cache}"),
        "%LOCALAPPDATA%\\Mozilla\\Firefox\\Profiles\\*\\cache2, startupCache, thumbnails",
        true,
        ["cache2", "startupCache", "thumbnails", "jumpListCache", "OfflineCache"]
            .iter()
            .map(|d| Spec::tree(ff.join(d)))
            .collect(),
    ));
    out
}

/// Caches of desktop apps.
pub fn apps(p: &Places) -> Vec<FileTask> {
    let r = &p.roaming;
    let l = &p.local;
    let cache = tr("cache e logs", "cache and logs");
    let electron_apps = [
        ("app.claude", "Claude", vec![r.join("Claude"), l.join("Packages\\Claude_*\\LocalCache\\Roaming\\Claude")]),
        ("app.cursor", "Cursor", vec![r.join("Cursor")]),
        ("app.windsurf", "Windsurf", vec![r.join("Windsurf")]),
        ("app.discord", "Discord", vec![r.join("discord")]),
        ("app.slack", "Slack", vec![r.join("Slack")]),
        ("app.teams-classic", "Microsoft Teams (classic)", vec![r.join("Microsoft\\Teams")]),
        ("app.notion", "Notion", vec![r.join("Notion")]),
        ("app.postman", "Postman", vec![r.join("Postman")]),
        ("app.obsidian", "Obsidian", vec![r.join("obsidian")]),
        ("app.whatsapp", "WhatsApp", vec![l.join("Packages\\5319275A.WhatsAppDesktop_*\\LocalCache\\EBWebView")]),
    ];
    let mut out: Vec<FileTask> = electron_apps
        .into_iter()
        .map(|(id, name, roots)| {
            let detail = roots.iter().map(|d| d.display().to_string()).collect::<Vec<_>>().join("; ");
            let specs = roots.into_iter().flat_map(|root| [electron(root.clone()), chromium(root)].concat()).collect();
            item(id, Group::Apps, &format!("{name}: {cache}"), &detail, true, specs)
        })
        .collect();

    let code = r.join("Code");
    let mut vscode = electron(code.clone());
    vscode.push(Spec::tree(code.join("CachedData")));
    vscode.push(Spec::tree(code.join("CachedExtensionVSIXs")));
    vscode.push(Spec::tree(l.join("Microsoft\\vscode-cpptools\\ipch")));
    out.push(item(
        "app.vscode",
        Group::Apps,
        &format!("Visual Studio Code: {cache}"),
        "%APPDATA%\\Code (Cache, CachedData, CachedExtensionVSIXs, logs), vscode-cpptools\\ipch",
        true,
        vscode,
    ));
    if let Some(cursor) = out.iter_mut().find(|t| t.info().id == "app.cursor") {
        cursor.extend([Spec::tree(r.join("Cursor\\CachedData")), Spec::tree(r.join("Cursor\\CachedExtensionVSIXs"))]);
    }
    out.push(item(
        "app.teams",
        Group::Apps,
        &format!("Microsoft Teams: {cache}"),
        "%LOCALAPPDATA%\\Packages\\MSTeams_8wekyb3d8bbwe\\...\\EBWebView",
        true,
        chromium(l.join("Packages\\MSTeams_8wekyb3d8bbwe\\LocalCache\\Microsoft\\MSTeams\\EBWebView")),
    ));
    out.push(item(
        "app.spotify",
        Group::Apps,
        tr("Spotify: cache de músicas", "Spotify: music cache"),
        "%LOCALAPPDATA%\\Spotify\\Data",
        true,
        vec![Spec::tree(l.join("Spotify\\Data"))],
    ));
    out.push(item(
        "app.steam",
        Group::Apps,
        tr("Steam: cache de páginas", "Steam: web page cache"),
        "%LOCALAPPDATA%\\Steam\\htmlcache",
        true,
        vec![Spec::tree(l.join("Steam\\htmlcache"))],
    ));
    out
}

/// Package caches of developer tools. Off by default: they are downloaded
/// again on the next build.
pub fn dev(p: &Places) -> Vec<FileTask> {
    let l = &p.local;
    let h = &p.home;
    let redownload = tr("Baixado de novo no próximo uso.", "Downloaded again on next use.");
    let tools: Vec<(&str, &str, Vec<PathBuf>)> = vec![
        ("dev.npm", "npm", vec![l.join("npm-cache\\_cacache")]),
        ("dev.yarn", "Yarn", vec![l.join("Yarn\\Cache")]),
        ("dev.pnpm", "pnpm", vec![l.join("pnpm-cache")]),
        ("dev.bun", "Bun", vec![h.join(".bun\\install\\cache")]),
        ("dev.pip", "pip", vec![l.join("pip\\cache")]),
        ("dev.uv", "uv", vec![l.join("uv\\cache")]),
        ("dev.nuget", "NuGet", vec![l.join("NuGet\\v3-cache"), l.join("NuGet\\Cache"), l.join("NuGet\\plugins-cache")]),
        ("dev.go", "Go", vec![l.join("go-build")]),
        ("dev.cargo", "Cargo", vec![h.join(".cargo\\registry\\cache")]),
        ("dev.gradle", "Gradle", vec![h.join(".gradle\\caches")]),
        ("dev.typescript", "TypeScript", vec![l.join("Microsoft\\TypeScript")]),
    ];
    let mut out: Vec<FileTask> = tools
        .into_iter()
        .map(|(id, name, dirs)| {
            let detail = format!(
                "{}. {redownload}",
                dirs.iter().map(|d| d.display().to_string()).collect::<Vec<_>>().join("; ")
            );
            let label = format!("{name}: {}", tr("cache de pacotes", "package cache"));
            item(id, Group::Dev, &label, &detail, false, dirs.into_iter().map(Spec::tree).collect())
        })
        .collect();
    out.push(item(
        "dev.jetbrains-logs",
        Group::Dev,
        tr("JetBrains: logs com mais de 7 dias", "JetBrains: logs older than 7 days"),
        "%LOCALAPPDATA%\\JetBrains\\*\\log",
        false,
        vec![Spec::tree_aged(l.join("JetBrains\\*\\log"), Age::days(7))],
    ));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn places() -> Places {
        let base = PathBuf::from("C:\\nowhere-wclear-test");
        Places {
            home: base.join("home"),
            local: base.join("local"),
            roaming: base.join("roaming"),
            locallow: base.join("locallow"),
            windir: base.join("windows"),
            programdata: base.join("programdata"),
            sysdrive: base.join("drive"),
            temp: base.join("temp"),
        }
    }

    #[test]
    fn ids_are_unique() {
        let p = places();
        let mut ids = HashSet::new();
        let all: Vec<FileTask> =
            [system(&p), ai(&p, 15), browsers(&p), apps(&p), dev(&p)].into_iter().flatten().collect();
        for t in &all {
            assert!(ids.insert(t.info().id.clone()), "duplicate id {}", t.info().id);
        }
    }

    #[test]
    fn ai_labels_show_the_days() {
        // The language is process-wide; other tests change it, so check only the number.
        let items = ai(&places(), 15);
        assert!(items[0].info().label.contains(" 15 "));
        assert!(items.iter().all(|t| t.info().default_on));
    }

    #[test]
    fn dev_caches_are_off_by_default() {
        assert!(dev(&places()).iter().all(|t| !t.info().default_on));
    }
}
