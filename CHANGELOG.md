# Changelog

All notable changes are listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses [Semantic Versioning](https://semver.org/).

## [Unreleased]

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

[Unreleased]: https://github.com/pedrojr/my-tools/compare/v1.0.0...HEAD
[1.0.0]: https://github.com/pedrojr/my-tools/releases/tag/v1.0.0
