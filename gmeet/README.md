# gmeet

[![CI](https://github.com/pedrojr/gmeet/actions/workflows/ci.yml/badge.svg)](https://github.com/pedrojr/gmeet/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

gmeet sits in the system tray, watches your Google Calendar and opens each Google Meet call in Chrome five minutes before it starts. The call opens in the Chrome profile where the calendar account is signed in, so you land in the meeting already logged in as the right user.

It runs on Windows, macOS and Linux. It is written in Go with [Fyne](https://fyne.io).

## How it works

1. You sign in with Google once. gmeet asks for read-only access to your calendar events and your email address.
2. Every two minutes it reads the events of the next 24 hours from your primary calendar.
3. Five minutes before an event with a Meet link starts, it opens the link in Chrome and shows a notification.

Events you declined, cancelled events and all-day events are skipped. If gmeet starts late (the computer was asleep, for example), it still opens a meeting up to 10 minutes after its start time.

### Which Chrome profile is used

gmeet reads the profile list in Chrome's `Local State` file, finds the profile whose account matches the calendar email and starts Chrome with `--profile-directory`. The page then loads with the session that profile already has. gmeet does not read, copy or decrypt cookies.

The link also gets an `authuser=<email>` parameter, which tells Google which account to use when a profile has several signed in.

If no profile matches, Chrome opens the link in its last active profile. If Chrome is not installed, the link opens in the default browser.

## Install

Download the package for your system from the [releases page](https://github.com/pedrojr/gmeet/releases).

| System  | File                    | Notes                                             |
| ------- | ----------------------- | ------------------------------------------------- |
| Windows | `gmeet-windows-amd64.zip` | Unzip and run `gmeet.exe`.                        |
| macOS   | `gmeet-macos-arm64.zip`   | Unzip and move `gmeet.app` to Applications.       |
| Linux   | `gmeet-linux-amd64.tar.xz` | Unpack and run `make user-install` inside it.    |

The binaries are not code signed. Windows SmartScreen and macOS Gatekeeper will ask for confirmation on the first run.

On Linux the tray icon needs a desktop with StatusNotifierItem support. GNOME needs the [AppIndicator extension](https://extensions.gnome.org/extension/615/appindicator-support/).

## Google OAuth client

gmeet needs an OAuth client to talk to Google. If the build you downloaded does not include one, the first sign-in shows a notification asking for `credentials.json`. Create it once:

1. Open the [Google Cloud console](https://console.cloud.google.com/) and create a project.
2. Enable the Google Calendar API for the project.
3. Configure the OAuth consent screen. Add the scopes `calendar.events.readonly` and `userinfo.email`, and add your account as a test user.
4. Create credentials of type "OAuth client ID", application type "Desktop app".
5. Download the JSON and save it as `credentials.json` in the gmeet config directory.

| System  | Config directory                        |
| ------- | --------------------------------------- |
| Windows | `%AppData%\gmeet`                       |
| macOS   | `~/Library/Application Support/gmeet`   |
| Linux   | `~/.config/gmeet`                       |

## Usage

Start gmeet and click its tray icon.

| Menu item                | What it does                                                        |
| ------------------------ | ------------------------------------------------------------------- |
| Status line              | Shows the next meeting and its start time.                          |
| Open next meeting now    | Opens the next meeting without waiting.                             |
| Sign in with Google      | Opens the consent page in your browser. Becomes "Sign out" after.   |
| Start with the system    | Starts gmeet when you log in.                                       |
| Pause automatic opening  | Keeps the calendar in sync but opens nothing.                       |
| Quit                     | Closes gmeet.                                                       |

The menu is in English or Brazilian Portuguese, following the system language.

## Configuration

Settings live in `config.json` in the config directory. Edit the file while gmeet is closed.

| Key            | Default | Meaning                                                       |
| -------------- | ------- | ------------------------------------------------------------- |
| `lead_minutes` | `5`     | Minutes before the start at which the meeting opens.          |
| `paused`       | `false` | Same as the "Pause automatic opening" menu item.              |
| `chrome_path`  | empty   | Path of the Chrome executable, when auto-detection fails.     |
| `email`        | empty   | The signed-in account. gmeet fills this in.                   |

The log is `gmeet.log` in the same directory.

## Privacy

- The OAuth token is stored in the system keyring (Windows Credential Manager, macOS Keychain, Secret Service on Linux). On a Linux session without a keyring it is stored in `token.json`, readable only by your user.
- gmeet talks only to Google: the OAuth endpoints, the userinfo endpoint and the Calendar API.
- The access is read-only. gmeet cannot create or change events.
- There is no telemetry.

## Build from source

You need Go 1.26 or newer and a C compiler, because Fyne uses cgo. Linux also needs the [Fyne system packages](https://docs.fyne.io/started/).

```bash
git clone https://github.com/pedrojr/gmeet.git
cd gmeet
make build
```

The binary is written to `bin/`. On Windows without `make`, run:

```bash
go build -ldflags "-H=windowsgui" -o bin/gmeet.exe ./cmd/gmeet
```

Fyne does not cross-compile without a C toolchain for the target, so each system is built on its own runner in CI. See [CONTRIBUTING.md](CONTRIBUTING.md) for the development workflow.

## Limitations

- One Google account, primary calendar only.
- Only Google Meet links are opened.
- Profile matching works with Chrome and, on Linux, Chromium. Other browsers get the link through the default-browser fallback.

## License

[MIT](LICENSE)
