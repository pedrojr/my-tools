# Changelog

All notable changes are listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [1.4.0] - 2026-12-12

### Changed

- wclear: the temporary files item now takes every file older than one day in `%TEMP%`, `Windows\Temp` and `Windows\SystemTemp`, read-only ones included. Disk Cleanup's "Temporary Files" handler is left out: it counted read-only files, such as Git objects, and never removed them. Its log folders moved to the Windows logs item.
- The README screenshots are retaken with the dark theme.
- claude-use only reads the Claude Code token and no longer renews it or writes to `.credentials.json`. Anthropic allows these credentials only in its own apps. When the token expires, the widget asks you to open Claude Code, which renews it.
- The READMEs state that the apps are independent of Anthropic, Google and Microsoft, and carry the DENSO WAVE notice for the QR Code trademark.

### Fixed

- Tray menus of gmeet, claude-use and prtscn follow the Windows dark mode instead of staying light.
- wclear: without administrator rights, empty folders and shortcuts the user cannot delete no longer show in the list and fail at clean time.
- claude-use: a failure inside the usage fetch no longer leaves the widget on "Refreshing..." for good.
- JSON Formatter: text that starts with a UTF-8 BOM, as Notepad saves it, is accepted.

## [1.3.0] - 2026-12-06

### Changed

- JSON Formatter is now `jsonf.exe` and QR Code Reader is now `qrcode.exe`, so they are shorter to type in a terminal. The installer removes the old `json-formatter.exe` and `qrcode-reader.exe`; settings files keep their names.
- The README explains what to do when SmartScreen, the browser or an antivirus blocks the installer, which is not code signed.
- wclear: "Select all" is now a checkbox above the list, with a count of the selected items. Each group title also selects or clears its own group, and a dash shows when only part is selected. The icon button in the toolbar is gone.
- wclear: the progress bar follows the real work. The scan moves at the pace each item took in the previous scan (saved in `timings`), and the clean counts files handled instead of bytes, so a folder with thousands of small files no longer looks almost done. The status line shows the item count, for example "(12/40)".
- wclear: items that need administrator rights, such as `C:\Windows\Temp` and the Windows logs, show "Needs administrator rights" instead of a size they could not free.
- wclear: the registry backup saves each key once per clean instead of once per value.

### Fixed

- wclear: files touched by nobody were sometimes left behind. The date Windows keeps in the folder listing can lag behind the file's real date, and the check for "changed since the scan" compared the two exactly. It now compares with the time the scan started.
- wclear: the Disk Cleanup items reported the whole size as freed even when the handler left files behind. wclear now measures again after cleaning and shows what really went.
- wclear: a folder that could only be partly removed reported nothing freed. It now reports the part that went.
- wclear: files skipped because they changed after the scan are shown as "changed after the scan", and files removed by another program are no longer counted as failures. Both cases and "in use or locked" explain themselves on hover.

## [1.2.0] - 2026-11-29

### Added

- gmeet: the installer's build can carry the project's Google OAuth client, so signing in only takes the approval in the browser. The maintainer setup is in `docs/google-oauth.md`; a `credentials.json` still works and takes precedence.
- `PRIVACY.md` lists what claude-use and gmeet send over the network and what they keep on disk.
- wclear: a button right after the progress bar checks or unchecks every item at once. It shows only an icon, with a tooltip.
- JSON Formatter and wclear reopen with the size and position you left them in, maximized included. QR Code Reader already did this and now also remembers when the window was maximized. A position that no longer fits on any monitor is ignored, and the window opens centered.

### Changed

- GitHub release notes now come from this changelog instead of the commit list.
- The README images are now in English in the English READMEs and in Portuguese in the Portuguese ones. They show the current UI, and wclear has a screenshot for the first time.

## [1.1.0] - 2026-11-27

### Added

- wclear: frees disk space on Windows. It runs the Windows Disk Cleanup handlers and also cleans temporary files, browser and app caches, AI sessions older than 15 days (configurable) and leftovers of uninstalled programs, including orphan registry entries (backed up to `.reg` files first).

### Changed

- The installer puts JSON Formatter, QR Code Reader, claude-use and wclear in the root of the install folder and adds that folder to the user's `PATH`. prtscn and gmeet keep their own subfolders.
- Each app's settings file is now `<app>.config.json`, so apps that share a folder do not overwrite each other. The installer and the apps rename the old `config.json`.
- claude-use: both percentages sit in the middle of the widget, large and in the color of their ring (session on top, week below). The "week" label is gone.
- wclear: every control moved to the top bar as an icon with a tooltip. The progress bar is thinner, and the status line under it stops before the controls instead of overlapping the bottom bar.
- QR Code Reader: light and dark themes, following the system by default. The toolbar buttons show only icons, with tooltips.

### Fixed

- The uninstaller icon in "Installed apps" no longer depends on prtscn being installed.
- claude-use: renews the expired Claude Code token with the refresh token. Using only the Claude Desktop app left the token expired, so the widget stayed empty.
- gmeet: signing in without an OAuth client opens a dialog that explains how to add `credentials.json`. Before, only a notification appeared, which Windows can hide.

## [1.0.0]

### Added

- Single Windows installer (Inno Setup) for all apps: per-user install in `%LOCALAPPDATA%\Programs\my-tools`, app selection, optional start with Windows, installer language used as the apps' starting language.
- Portuguese (default) and English interface in every app, with the choice saved in each app's `config.json`.
- `crates/common` with the code shared by the apps.
- CI that checks formatting, runs clippy and the tests, and builds the installer; tags `v*` publish a GitHub release.

### Changed

- claude-use: rewritten in Rust as a round widget. The outer ring is the session, the inner ring is the week, and the details moved to the tray icon tooltip.
- gmeet: rewritten in Rust. Windows only; the token is kept in the Windows Credential Manager.
- prtscn: screenshots go to `Pictures\Screenshots` by default.
- QR Code Reader: text on the left and the generated code on the right, in a larger window.
- Every app keeps its `config.json` next to its executable.

[Unreleased]: https://github.com/pedrojr/my-tools/compare/v1.4.0...HEAD
[1.4.0]: https://github.com/pedrojr/my-tools/compare/v1.3.0...v1.4.0
[1.3.0]: https://github.com/pedrojr/my-tools/compare/v1.2.0...v1.3.0
[1.2.0]: https://github.com/pedrojr/my-tools/compare/v1.1.0...v1.2.0
[1.1.0]: https://github.com/pedrojr/my-tools/compare/v1.0.0...v1.1.0
[1.0.0]: https://github.com/pedrojr/my-tools/releases/tag/v1.0.0
