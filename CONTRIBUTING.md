# Contributing

[Português (Brasil)](CONTRIBUTING.pt-BR.md) | English

Thanks for helping. Bug reports, ideas and pull requests are welcome.

## Before you start

- For a bug, open an issue with the app name, the version and the steps to reproduce.
- For a larger change, open an issue first so we can agree on the approach.

## Setup

You need Windows and Rust stable (https://rustup.rs), with `clippy` and `rustfmt`:

```powershell
rustup component add clippy rustfmt
```

Run one app in debug mode:

```powershell
cargo run -p prtscn
```

## Checks

CI runs these on every push and pull request. Run them before you push:

```powershell
cargo fmt --all
```

```powershell
cargo clippy --workspace --all-targets -- -D warnings
```

```powershell
cargo test --workspace
```

If you add, remove or update a dependency, regenerate `THIRD-PARTY-NOTICES.txt`. The installer ships it, and CI fails when it does not match `Cargo.lock`:

```powershell
python installer/third_party_notices.py
```

## Guidelines

- Every user-facing text goes through `common::tr("português", "English")`, with both versions side by side.
- New settings go in the app's `<app>.config.json` with a default value, and in the app's two READMEs.
- Keep each app independent. Code shared by two or more apps belongs in `crates/common`.
- Update both READMEs (`README.md` and `README.pt-BR.md`) when behaviour changes.

## Commits

Use [Conventional Commits](https://www.conventionalcommits.org/) with the app as the scope:

```
feat(prtscn): add a hexagon object
fix(gmeet): keep the last events when the sync fails
docs: explain the installer options
```

Mark breaking changes with `!` and a `BREAKING CHANGE:` footer.

## Releases

1. Bump `version` in `[workspace.package]` in the root `Cargo.toml` and update `CHANGELOG.md`.
2. Tag the commit as `vX.Y.Z` and push the tag. CI builds the installer and publishes the GitHub release.
