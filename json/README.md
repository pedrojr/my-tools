# JSON Formatter

[Português (Brasil)](README.pt-BR.md) | English

Desktop app that formats JSON. Paste JSON in the left panel and the formatted version shows up on the right as you type.

![JSON Formatter](docs/screenshot-en.png)

## Features

Left panel (input):

- Compact: removes spaces, tabs and line breaks outside strings.
- Open: loads a `.json` file. You can also drop the file on the window or pass its path on the command line.
- Clear, Copy and Save.

Right panel (formatted output): Clear, Copy and Save.

The top bar sets the indentation (2 spaces, 4 spaces or Tab), the editor font size, the light or dark theme and the UI language (Portuguese or English).

Drag the divider between the panels to resize them. Double-click it to go back to 50/50.

When the JSON is invalid, the status bar shows the line, the column and the reason. The previous output stays on screen until the input is valid again.

Key order is kept and large numbers keep their precision (`123456789012345678901234567890` comes out the same).

## Configuration

Settings are saved in `json.config.json`, in the same folder as the executable, when the window closes.

| Key | Default | Meaning |
|---|---|---|
| `language` | `"pt-BR"` | UI language: `"pt-BR"` or `"en"`. |
| `dark` | `null` | Dark theme. `null` follows the system. |
| `font_size` | `14.0` | Editor font size (9 to 28). |
| `indent` | `"spaces2"` | `"spaces2"`, `"spaces4"` or `"tab"`. |
| `split` | `0.5` | Share of the width taken by the left panel. |
| `window` | `null` | Last window position and size, and whether it was maximized. If that spot is no longer on any monitor, the window opens centered. |

If the folder is read-only, the file goes to `%APPDATA%\my-tools\json\json.config.json`.

## Build

You need Rust (https://rustup.rs). From the repository root:

```powershell
cargo run --release -p json-formatter
```

```powershell
cargo test -p json-formatter
```

The executable is `target/release/json-formatter.exe`.

## Dependencies

| Crate | Use | License |
|---|---|---|
| [eframe / egui](https://github.com/emilk/egui) | GUI (OpenGL rendering) | MIT or Apache-2.0 |
| [serde_json](https://github.com/serde-rs/json) | Parsing and formatting | MIT or Apache-2.0 |
| [rfd](https://github.com/PolyMeilleur/rfd) | Native open and save dialogs | MIT |

## Source layout

- `src/main.rs`: creates the window.
- `src/app.rs`: UI, panels, divider and button actions.
- `src/config.rs`: settings file.
- `src/json.rs`: formatting, compacting and translated error messages.
- `src/highlight.rs`: syntax highlighting. It turns off above 2 MB so editing stays smooth.
