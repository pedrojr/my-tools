# Contributing to gmeet

Bug reports, fixes and features are welcome. For anything larger than a small fix, open an issue first so we can agree on the approach before you write the code.

## Setup

You need Go 1.26 or newer, a C compiler and, on Linux, the [Fyne system packages](https://docs.fyne.io/started/).

```bash
make test
```

```bash
make lint
```

```bash
make run
```

`make lint` needs [golangci-lint](https://golangci-lint.run/) v2. To sign in during development, put a `credentials.json` in the config directory as described in the README.

## Project layout

| Path                 | Contents                                                  |
| -------------------- | --------------------------------------------------------- |
| `cmd/gmeet`          | Entry point, tray menu, translations and icon.            |
| `internal/auth`      | OAuth sign-in and token storage.                          |
| `internal/calendar`  | Google Calendar API client.                               |
| `internal/scheduler` | Decides when a meeting is due.                            |
| `internal/browser`   | Finds Chrome and the profile of an account.               |
| `internal/autostart` | Start at login, one implementation per system.            |
| `internal/config`    | Settings file.                                            |
| `tools/genicon`      | Draws `cmd/gmeet/Icon.png`.                               |

Code under `internal/` does not import Fyne. That keeps it testable without a display and lets `go vet` check all three systems from one machine:

```bash
GOOS=linux go vet ./internal/...
```

## Pull requests

- Keep each pull request to one change.
- Add or update tests for the behavior you change.
- Run `make test` and `make lint` before pushing.
- Write commit messages in the [Conventional Commits](https://www.conventionalcommits.org/) format, for example `fix(browser): match profile emails case-insensitively`.
- Add a line to the "Unreleased" section of [CHANGELOG.md](CHANGELOG.md) when users will notice the change.

## Translations

Menu texts are in `cmd/gmeet/translations`. To add a language, copy `en.json` to a file named after the locale (`es.json`, `fr.json`) and translate the values. A test checks that every file has the same keys as English.

## Releases

Maintainers release by updating `CHANGELOG.md` and the version in `cmd/gmeet/FyneApp.toml`, then pushing a `vX.Y.Z` tag. The release workflow builds the packages and publishes them.

By contributing you agree that your work is released under the [MIT license](LICENSE).
