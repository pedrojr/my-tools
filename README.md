# my-tools

[Português (Brasil)](README.pt-BR.md) | English

[![CI](https://github.com/pedrojr/my-tools/actions/workflows/ci.yml/badge.svg)](https://github.com/pedrojr/my-tools/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

Small Windows desktop tools, written in Rust and shipped in a single installer. Every app has a Portuguese (default) and an English interface, and keeps its settings in its own `<app>.config.json` next to the executable.

## The apps

| | App | What it does |
| --- | --- | --- |
| <img src="json/assets/json.png" width="40" alt=""> | [JSON Formatter](json/README.md) | Formats, validates and compacts JSON side by side, with syntax highlighting and error position. |
| <img src="qrcode/assets/qrcode.png" width="40" alt=""> | [QR Code Reader](qrcode/README.md) | Reads QR codes from images, the clipboard or the camera, and generates new ones from text. |
| <img src="prtscn/assets/prtscn.png" width="40" alt=""> | [prtscn](prtscn/README.md) | Print Screen replacement with annotations and system design objects (servers, databases, queues and more). |
| <img src="claude-use/assets/claude-use.png" width="40" alt=""> | [claude-use](claude-use/README.md) | Round widget with your Claude usage: session on the outer ring, week on the inner ring. |
| <img src="wclear/assets/wclear.png" width="40" alt=""> | [wclear](wclear/README.md) | Frees disk space: Windows Disk Cleanup, temporary files, browser and app caches, old AI sessions and leftovers of uninstalled programs. |
| <img src="gmeet/assets/gmeet.png" width="40" alt=""> | [gmeet](gmeet/README.md) | Opens each Google Meet call from Google Calendar in the right Chrome profile, five minutes before it starts. |

### JSON Formatter

![JSON Formatter](json/docs/screenshot-en.png)

### QR Code Reader

![QR Code Reader](qrcode/docs/screenshot-en.png)

### prtscn

![prtscn](prtscn/docs/demo-en.png)

### claude-use

![claude-use](claude-use/docs/widget.png)

### wclear

![wclear](wclear/docs/screenshot-en.png)

### gmeet

![gmeet](gmeet/docs/menu-en.png)

## Install

Download `my-tools-setup-<version>.exe` from the [releases page](https://github.com/pedrojr/my-tools/releases) and run it. The installer:

- installs for the current user only, without administrator rights, in `%LOCALAPPDATA%\Programs\my-tools`. JSON Formatter, QR Code Reader, claude-use and wclear go in that folder, which is added to your `PATH` so you can run `jsonf`, `qrcode`, `claude-use` and `wclear` from any terminal; prtscn and gmeet get their own subfolders;
- lets you pick which apps to install;
- can start prtscn, claude-use and gmeet with Windows;
- uses the language you pick in the installer as the starting language of the apps.

### If Windows blocks the installer

The installer and the apps are not code signed. Windows and some antivirus programs treat unsigned files from the internet with suspicion, so you may see one of these:

1. "Windows protected your PC" (SmartScreen): click **More info**, then **Run anyway**.
2. The browser blocks the download: keep the file from the downloads list (in Edge and Chrome, the "..." menu next to the file, then **Keep**).
3. The file will not open or the apps fail to start after install: right-click the installer, open **Properties**, tick **Unblock** and click **OK**. In PowerShell you can do the same with:

   ```powershell
   Unblock-File .\my-tools-setup-<version>.exe
   ```

4. The antivirus quarantines a file: restore it from the antivirus and add an exception for `%LOCALAPPDATA%\Programs\my-tools`.

If you prefer not to trust a prebuilt binary, build the apps from source (below). The release page lists the commit each installer was built from.

To uninstall, use "Installed apps" in Windows Settings. The uninstaller closes the running apps, removes their startup entries and takes the folder off the `PATH`.

## Language and settings

Each app starts in Brazilian Portuguese. Switch to English from the app itself: the language picker in the toolbar (JSON Formatter, QR Code Reader, wclear) or the "Idioma / Language" submenu of the tray icon (prtscn, claude-use, gmeet).

Settings are saved in `<app>.config.json` next to each executable, for example `%LOCALAPPDATA%\Programs\my-tools\wclear.config.json` or `%LOCALAPPDATA%\Programs\my-tools\prtscn\prtscn.config.json`. Since several apps share the root folder, each file is named after its app. When you upgrade from 1.0.0, the installer renames the old `config.json` files. If an app runs from a read-only folder, its settings go to `%APPDATA%\my-tools\<app>` instead. Each app's README lists its keys.

## Build from source

You need Windows and Rust 1.95 or newer (https://rustup.rs). Either the MSVC or the GNU toolchain works.

```powershell
git clone https://github.com/pedrojr/my-tools.git
cd my-tools
cargo build --release --workspace
```

The executables are written to `target\release`. To build the installer, install [Inno Setup 6](https://jrsoftware.org/isinfo.php) and run:

```powershell
& "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe" /DAppVersion=1.3.0 installer\my-tools.iss
```

The installer is written to `dist\`.

## Repository layout

| Path | Contents |
| --- | --- |
| `crates/common` | Code shared by the apps: language, config location, start with Windows, single instance, tray icon |
| `json`, `qrcode`, `prtscn`, `claude-use`, `gmeet`, `wclear` | One crate per app, each with its own README |
| `installer/my-tools.iss` | Inno Setup script |
| `.github/workflows/ci.yml` | Format, lint, test, release build and installer on every push; GitHub release on `v*` tags |
| `docs` | Maintainer guide for the gmeet Google OAuth client |

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Security reports go through [SECURITY.md](SECURITY.md).

## Privacy

The apps collect no telemetry. Only claude-use (to Anthropic) and gmeet (to Google) connect to the network, and only to show you your own data. Details in [PRIVACY.md](PRIVACY.md).

## License

[MIT](LICENSE)

## Trademarks

my-tools is an independent project. It is not affiliated with, endorsed by or sponsored by Anthropic, Google or Microsoft. Claude and Claude Code are trademarks of Anthropic, PBC. Google, Google Calendar, Google Meet and Chrome are trademarks of Google LLC. Windows is a trademark of Microsoft Corporation. QR Code is a registered trademark of DENSO WAVE INCORPORATED. Other names belong to their owners and appear here only to say which product an app works with.
