# gmeet

[Português (Brasil)](README.pt-BR.md) | English

gmeet sits in the Windows system tray, watches your Google Calendar and opens each Google Meet call in Chrome five minutes before it starts. The call opens in the Chrome profile where the calendar account is signed in, so you land in the meeting already logged in as the right user.

![gmeet tray menu](docs/menu-en.png)

## How it works

1. You sign in with Google once. gmeet asks for read-only access to your calendar events and your email address.
2. Every two minutes it reads the events of the next 24 hours from your primary calendar.
3. Five minutes before an event with a Meet link starts, it opens the link in Chrome and shows a notification.

Declined invitations, cancelled events and all-day events are skipped. If gmeet starts late (the computer was asleep, for example), it still opens a meeting up to 10 minutes after its start time. Each meeting opens once; a rescheduled meeting opens again at its new time.

### Which Chrome profile is used

gmeet reads the profile list in Chrome's `Local State` file, finds the profile whose account matches the calendar email and starts Chrome with `--profile-directory`. The page then loads with the session that profile already has. gmeet does not read, copy or decrypt cookies.

The link also gets an `authuser=<email>` parameter, which tells Google which account to use when a profile has several signed in.

If no profile matches, Chrome opens the link in its last active profile. If Chrome is not installed, the link opens in the default browser.

## Google OAuth client

The installer's gmeet carries the project's own OAuth client, so signing in takes one click: "Sign in with Google" opens the consent page in your browser, you approve read-only access to your calendar, and gmeet picks up the token by itself.

While Google has not verified the app, the consent page warns that "Google hasn't verified this app". To go on, click **Advanced** and then **Go to gmeet (unsafe)**. gmeet only reads your calendar events and your email address; [PRIVACY.md](../PRIVACY.md) lists what it sends and stores.

### Your own OAuth client (optional)

You can use your own client instead, for example in a build without the embedded one (the client is set at build time through the `GMEET_OAUTH_CLIENT_ID` and `GMEET_OAUTH_CLIENT_SECRET` environment variables; the maintainer setup is in [docs/google-oauth.md](../docs/google-oauth.md)). A `credentials.json` in the gmeet folder takes precedence over the embedded client. Without either, the first sign-in opens a dialog that explains how to add `credentials.json`. Create it once:

1. Open the [Google Cloud console](https://console.cloud.google.com/) and create a project.
2. Enable the Google Calendar API for the project.
3. Configure the OAuth consent screen. Add the scopes `calendar.events.readonly` and `userinfo.email`, and add your account as a test user.
4. Create credentials of type "OAuth client ID", application type "Desktop app".
5. Download the JSON and save it as `credentials.json` in the gmeet folder (the menu item "Open configuration folder" opens it).

## Usage

Start gmeet and click its tray icon. Hovering the icon shows the next meeting.

| Menu item | What it does |
| --- | --- |
| Status line | Shows the next meeting and its start time |
| Open next meeting now | Opens the next meeting without waiting |
| Sign in with Google | Opens the consent page in your browser. While it waits, clicking it again cancels. After sign-in it becomes "Sign out" |
| Start with Windows | Starts gmeet when you log in |
| Pause automatic opening | Keeps the calendar in sync but opens nothing |
| Open configuration folder | Opens the folder with `gmeet.config.json`, `credentials.json` and the log |
| Language | Portuguese (default) or English |
| Quit gmeet | Closes gmeet |

## Configuration

Settings live in `gmeet.config.json`, next to `gmeet.exe`. If that folder is read-only, the files go to `%APPDATA%\my-tools\gmeet`. Edit the file while gmeet is closed.

| Key | Default | Meaning |
| --- | --- | --- |
| `language` | `"pt-BR"` | `"pt-BR"` or `"en"` |
| `lead_minutes` | `5` | Minutes before the start at which the meeting opens |
| `paused` | `false` | Same as "Pause automatic opening" |
| `email` | empty | The signed-in account. gmeet fills this in |
| `chrome_path` | empty | Path of `chrome.exe`, when auto-detection fails |

The log is `gmeet.log` in the same folder.

## Privacy

- The OAuth token is stored in the Windows Credential Manager (entry `my-tools/gmeet/oauth-token`), never in a file.
- gmeet talks only to Google: the OAuth endpoints, the userinfo endpoint and the Calendar API.
- The access is read-only. gmeet cannot create or change events.
- There is no telemetry.

## Build

You need Rust (https://rustup.rs). From the repository root:

```powershell
cargo run --release -p gmeet
```

```powershell
cargo test -p gmeet
```

To embed an OAuth client in the binary, set `GMEET_OAUTH_CLIENT_ID` and `GMEET_OAUTH_CLIENT_SECRET` before building.

## Source layout

- `src/main.rs`: tray icon, menu, sync thread and notifications.
- `src/auth.rs`: sign-in (loopback redirect with PKCE), token refresh, userinfo.
- `src/store.rs`: token storage in the Credential Manager.
- `src/calendar.rs`: Calendar API and Meet link detection.
- `src/scheduler.rs`: when each meeting is due.
- `src/browser.rs`: Chrome detection, profile matching and launch.
- `src/config.rs`: settings file.

## Limitations

- One Google account, primary calendar only.
- Only Google Meet links are opened.
- Profile matching works with Google Chrome. Other browsers get the link through the default-browser fallback.
- Windows only.

## Trademarks

gmeet is an independent tool, not made, endorsed or supported by Google. Google, Google Calendar, Google Meet and Chrome are trademarks of Google LLC.
