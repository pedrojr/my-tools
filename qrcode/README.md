# QR Code Reader

[Português (Brasil)](README.pt-BR.md) | English

Desktop app that reads QR codes from an image file, the clipboard or the camera, and generates a new QR code from any text.

![QR Code Reader](docs/screenshot-en.png)

The text read from the code sits on the left, in a box that takes the full height of the window, and the generated QR code on the right.

## Features

The toolbar buttons show only icons; hover over one to see what it does.

- 📂 Load file (Ctrl+O): reads PNG, JPEG, BMP, GIF, WebP and TIFF images. You can also drop the file on the window or pass its path on the command line.
- 📷 Camera: opens the webcam and reads the code as soon as it shows up in the frame.
- 📋 Paste image (Ctrl+Shift+V): reads an image copied to the clipboard, or a file copied in Explorer.
- 🔳 Generate QR code (Ctrl+G): builds a QR code from the text box. The text can be edited before generating.
- 💾 Save QR code (Ctrl+S): saves the generated code as a PNG.
- ☀/🌙 switch between the light and dark themes, and 🌐 picks the language (Portuguese or English).

When an image has more than one QR code, all of them are read, one per line.

## Configuration

Settings are saved in `qrcode.config.json`, in the same folder as the executable, when the window closes.

| Key | Default | Meaning |
|---|---|---|
| `language` | `"pt-BR"` | UI language: `"pt-BR"` or `"en"`. |
| `dark` | `null` | Dark theme. `null` follows the system. |
| `window` | `null` | Last window position and size, and whether it was maximized. If that spot is no longer on any monitor, the window opens centered. |
| `last_dir` | `null` | Last folder used in the open and save dialogs. |

If the folder is read-only, the file goes to `%APPDATA%\my-tools\qrcode\qrcode.config.json`.

## Build

You need Rust (https://rustup.rs). From the repository root:

```powershell
cargo run --release -p qrcode-reader
```

```powershell
cargo test -p qrcode-reader
```

The executable is `target/release/qrcode.exe`.

## Dependencies

| Crate | Use | License |
|---|---|---|
| [eframe / egui](https://github.com/emilk/egui) | GUI | MIT or Apache-2.0 |
| [rqrr](https://github.com/WanzenBug/rqrr) | QR code detection and decoding | MIT or Apache-2.0 |
| [qrcode](https://github.com/kennytm/qrcode-rust) | QR code generation | MIT or Apache-2.0 |
| [nokhwa](https://github.com/l1npengtul/nokhwa) | Camera access | Apache-2.0 |
| [image](https://github.com/image-rs/image) | Image decoding | MIT or Apache-2.0 |
| [arboard](https://github.com/1Password/arboard) | Clipboard | MIT or Apache-2.0 |
| [rfd](https://github.com/PolyMeilleur/rfd) | Native file dialogs | MIT |

## Source layout

- `src/main.rs`: window, toolbar and actions.
- `src/config.rs`: settings file.
- `src/decode.rs`: QR code reading, with a few image preprocessing passes for hard images.
- `src/generate.rs`: QR code generation.
- `src/camera.rs`: camera thread.

## Trademarks

QR Code is a registered trademark of DENSO WAVE INCORPORATED. This app is not affiliated with DENSO WAVE.
