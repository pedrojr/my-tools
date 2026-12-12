# claude-use

[Português (Brasil)](README.pt-BR.md) | English

Small round widget for Windows that shows how much of your Claude usage limits you have spent, using the same data as the `/usage` screen in Claude Code.

![claude-use widget](docs/widget.png)

- Outer ring: current session (the 5-hour window).
- Inner ring: the week (all models).
- Both percentages are in the middle, each in the color of its ring: session on top, week below.
- A ring and its percentage turn amber from 70 % and red from 90 %.
- A red dot under the percentages means the last refresh failed.

The details (plan, time until each limit resets, Opus and Sonnet weekly limits, last update and errors) are in the tooltip of the tray icon. The tray icon is a small copy of the two rings.

## How it works

claude-use reads the OAuth token that Claude Code keeps in `%USERPROFILE%\.claude\.credentials.json` (or `%CLAUDE_CONFIG_DIR%\.credentials.json`) and calls `https://api.anthropic.com/api/oauth/usage`. The file is read again on every refresh, so a token renewed by Claude Code is picked up. claude-use only reads this file. It never renews the token or writes to the file, because Anthropic allows these credentials only in its own apps. When the token expires, the widget shows the error until Claude Code renews it: open `claude` in a terminal (or use `/login` if it asks). The Claude Desktop app keeps its own login and does not update this file.

It refreshes every 5 minutes, right after a limit resets, and every minute while there is no connection. The countdown in the tooltip updates every 30 seconds.

You need to be logged in to Claude Code with a Claude subscription (Pro, Max, Team or Enterprise).

## Usage

- Drag the widget to move it. The position is saved and kept inside the screen.
- Double-click it to refresh.
- Right-click it, or click the tray icon, to open the menu:

| Menu item | What it does |
| --- | --- |
| Refresh now | Fetches the usage right away |
| Click-through | Clicks go to the window below the widget. Use the tray icon to turn it off |
| Hide / Show | Hides the widget; the tray icon stays |
| Reset position | Moves the widget back to the right edge of the main screen |
| Start with Windows | Starts claude-use when you log in |
| Open configuration file | Opens `claude-use.config.json` |
| Language | Portuguese (default) or English |
| Quit | Closes claude-use |

From a terminal, `claude-use.exe --print` prints the usage and exits. `claude-use.exe --autostart on` (or `off`) changes the startup entry and exits; the installer uses it.

## Configuration

Settings live in `claude-use.config.json`, next to `claude-use.exe`. If that folder is read-only, the file goes to `%APPDATA%\my-tools\claude-use\claude-use.config.json`.

| Key | Default | Meaning |
| --- | --- | --- |
| `language` | `"pt-BR"` | `"pt-BR"` or `"en"` |
| `position` | `null` | Top-left corner in screen pixels. `null` puts the widget on the right edge of the main screen |
| `size` | `120` | Diameter at 100 % scaling, from 80 to 300 |
| `click_through` | `false` | Same as the menu item |

## Build

You need Rust (https://rustup.rs). From the repository root:

```powershell
cargo run --release -p claude-use
```

```powershell
cargo test -p claude-use
```

## Source layout

- `src/main.rs`: layered window, timers, tray icon and menu.
- `src/render.rs`: drawing of the rings and text (tiny-skia and fontdue).
- `src/usage.rs`: credentials, API call and reset countdown.
- `src/config.rs`: settings file.

## Privacy

claude-use only talks to `api.anthropic.com`, to read the usage. It has no telemetry.

## Trademarks

claude-use is an independent tool, not made, endorsed or supported by Anthropic. Claude and Claude Code are trademarks of Anthropic, PBC. The usage endpoint it reads is not a public API and may change or stop working without notice.
