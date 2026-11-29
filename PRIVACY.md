# Privacy

[Português (Brasil)](PRIVACY.pt-BR.md) | English

The my-tools apps have no server of their own and collect no telemetry. Settings stay on your computer, in each app's `<app>.config.json`.

JSON Formatter, QR Code Reader, prtscn and wclear make no network connections.

## claude-use

claude-use reads the Claude Code login from `%USERPROFILE%\.claude\.credentials.json` and sends it only to Anthropic:

- `api.anthropic.com`, to read your usage limits;
- `console.anthropic.com` or `platform.claude.com`, to renew an expired token. The renewed token is saved back to the same file.

## gmeet

gmeet talks only to Google, after you sign in with your Google account:

- `accounts.google.com` and `oauth2.googleapis.com`, to sign in and renew the access token;
- `openidconnect.googleapis.com`, to read your email address, used to pick the Chrome profile of that account;
- `www.googleapis.com/calendar/v3`, to read the events of the next 24 hours from your primary calendar (read only).

The token is kept in the Windows Credential Manager. Calendar events are kept in memory only. On disk, `gmeet.config.json` keeps your email address, and the log next to it records the event ID and start time of each meeting gmeet opens. Nothing is shared with third parties. Signing out from the tray menu deletes the token, and you can revoke access at any time at <https://myaccount.google.com/permissions>.

gmeet's use of information received from Google APIs adheres to the [Google API Services User Data Policy](https://developers.google.com/terms/api-services-user-data-policy), including the Limited Use requirements.
