# wclear

[Português (Brasil)](README.pt-BR.md) | English

Frees disk space on Windows. It runs the same handlers as Windows Disk Cleanup (`cleanmgr.exe`) and also cleans browser and app caches, old AI assistant sessions, and leftovers of uninstalled programs, registry included.

![wclear after a scan, with the items grouped by area and the toolbar at the top](docs/screenshot-en.png)

## How to use

wclear scans the computer when it opens. The thin bar at the top left shows the progress, with the percentage, the item count (for example 12/40) and the item being scanned right below it. The bar moves at the pace each item took in the previous scan, so a slow item takes a bigger share of it. On the first run wclear does not know these times yet and guesses them. The list underneath shows each item and the space it will free, updated during the scan. Items with nothing to clean leave the list as soon as they are scanned.

The "Select all" checkbox above the list checks or unchecks every item at once, and shows how many are selected. Each group title is a checkbox too, for that group only. A dash means only some items are checked.

Items that need administrator rights, such as `C:\Windows\Temp` or the Windows logs, show "Needs administrator rights" instead of a size, so the list only promises space wclear can actually free.

The toolbar buttons show only icons; hover over one to see what it does. The delete button (🗑) is enabled only when the scan finishes. It removes the checked items and uses the same bar and line to show its progress. While deleting, the bar counts the files handled, not the bytes, because removing a small file takes about as long as removing a big one. At the end, each item shows how much it really freed. For the Windows Disk Cleanup items, wclear measures again after cleaning, since some of them report success while leaving files behind. Two cases can leave something behind, and both show in orange with an explanation on hover:

- "in use or locked": an open program was using the files. Close it and scan again.
- "changed after the scan": the file was written again after the scan, so wclear kept it to be safe.

Also in the toolbar:

- ⟳ scans again.
- 🕑 N days: minimum age of the AI sessions removed. The default is 15 days. Changing it runs the scan again.
- 🛡 (run as administrator): opens wclear again with administrator rights. Without them, some Disk Cleanup items (Windows Update, previous Windows installations, system memory dumps) and the registry entries under `HKLM` are left out.
- ☀/🌙 switch between the light and dark themes, and 🌐 picks the language.

The bottom bar shows the total selected and, after cleaning, the space freed.

Like the other apps in the installer's root folder, wclear is on the `PATH`. Type `wclear` in any terminal to open it.

## What is cleaned

| Group | Items |
|---|---|
| Windows Disk Cleanup | Every handler registered under `HKLM\...\Explorer\VolumeCaches`, called through the same COM interface (`IEmptyVolumeCache2`) that `cleanmgr.exe` uses. The Downloads folder is left out, and so is "Temporary Files": it counts read-only files (Git objects, for example) without removing them, so wclear cleans those folders itself in the System group. |
| System | Temporary files older than 1 day in `%TEMP%`, `Windows\Temp` and `Windows\SystemTemp` (read-only ones included), program crash dumps, user error reports, Windows logs older than 7 days (`Windows\Logs` and `System32\LogFiles` included), Chkdsk fragments, certificate cache, Store app temporary files, notification images, extracted graphics driver installers. Unchecked by default: graphics shader cache and Prefetch data older than 14 days. |
| AI sessions | Claude Code (`~\.claude`: sessions in `projects`, `file-history`, `session-env`, `todos`, `shell-snapshots`, `debug`; the `memory` folder is kept), Codex, Gemini CLI, GitHub Copilot CLI (open sessions are skipped) and VS Code chats. |
| Browsers | Cache only, for Chrome, Edge, Brave, Vivaldi, Chromium, Opera, Opera GX and Firefox. Cookies, history and passwords stay. |
| Applications | Cache and logs of Claude, Cursor, Windsurf, VS Code, Discord, Slack, Teams, Notion, Postman, Obsidian, WhatsApp, Spotify and Steam. |
| Developer tools | Package caches of npm, Yarn, pnpm, Bun, pip, uv, NuGet, Go, Cargo, Gradle and TypeScript, and old JetBrains logs. Unchecked by default, since they are downloaded again on the next build. |
| Leftovers of uninstalled programs | Empty folders in Program Files, AppData and ProgramData, and Start menu shortcuts to programs that no longer exist. Broken desktop shortcuts are unchecked. |
| Windows Registry | "Installed apps" entries of uninstalled programs, App Paths, startup (`Run`), MuiCache, SharedDLLs and `Classes\Applications` associations that point to files that no longer exist. |

## Safety

- Symbolic links and junctions are never followed or removed.
- Folders such as the drive root, `C:\Windows`, the user profile, Documents and Downloads are never walked as a whole, even if a rule asks for it.
- A file found by two items is counted and removed once.
- A registry entry is removed only when the file it points to is gone and that file's drive is present, so a program on an unplugged USB drive is not taken as removed. Windows Installer (MSI) entries, system components and DLLs inside `C:\Windows` are left out.
- Before deletion, each registry key is exported with `reg.exe export` to `%LOCALAPPDATA%\my-tools\wclear\backups\<date-time>`. If the export fails, the entry stays. To undo, double-click the `.reg` file.
- Removed files do not go to the Recycle Bin.

## Settings

Settings are saved in `wclear.config.json`, in the same folder as the executable, when the window closes.

| Key | Default | Meaning |
|---|---|---|
| `language` | `"pt-BR"` | UI language: `"pt-BR"` or `"en"`. |
| `dark` | `null` | Dark theme. `null` follows the system. |
| `session_days` | `15` | AI sessions unused for more days than this are removed (1 to 365). |
| `selection` | `{}` | Checkboxes you changed, by item id. Items not listed use their default. |
| `window` | `null` | Last window position and size, and whether it was maximized. If that spot is no longer on any monitor, the window opens centered. |
| `timings` | `{}` | How long each item took in the last scan, in milliseconds. The progress bar uses it. |

If the folder is read-only, the file goes to `%APPDATA%\my-tools\wclear\wclear.config.json`.

## Build

You need Rust (https://rustup.rs). From the repository root:

```powershell
cargo run --release -p wclear
```

```powershell
cargo test -p wclear
```

To see what would be cleaned on this computer, without removing anything:

```powershell
cargo test -p wclear -- --ignored --nocapture scan_report
```

The executable is written to `target/release/wclear.exe`.

## Dependencies

| Crate | Use | License |
|---|---|---|
| [eframe / egui](https://github.com/emilk/egui) | User interface (OpenGL) | MIT or Apache-2.0 |
| [windows](https://github.com/microsoft/windows-rs) | Disk Cleanup COM, registry, shortcuts and elevation | MIT or Apache-2.0 |
| [serde_json](https://github.com/serde-rs/json) | Settings file | MIT or Apache-2.0 |

## Layout

- `src/main.rs`: creates the window.
- `src/app.rs`: interface, list and buttons.
- `src/engine.rs`: worker thread that scans and cleans.
- `src/volcache.rs`: Windows Disk Cleanup handlers.
- `src/fsrule.rs`: file rules, age filter and safety checks.
- `src/rules.rs`: system, AI, browser, app and developer tool items.
- `src/leftovers.rs`: empty folders and broken shortcuts.
- `src/registry.rs`: orphan registry entries and backup.
- `src/elevate.rs`: administrator detection and request.
- `src/config.rs`: settings file.
