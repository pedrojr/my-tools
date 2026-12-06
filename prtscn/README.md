# prtscn

[Português (Brasil)](README.pt-BR.md) | English

Print Screen replacement for Windows. It sits in the system tray, catches the PrtScn key and opens a selection screen with annotation tools and objects for drawing system design flows.

![Selected area with a system design flow and the object list open in the top toolbar](docs/demo-en.png)

## Global shortcuts

| Key | What it does |
| --- | --- |
| `PrtScn` | Freezes the monitor under the mouse, dims the screen and opens the area selection |
| `Ctrl + PrtScn` | Saves the full screen straight to the default folder (and copies it to the clipboard) |

With more than one monitor, the selection opens on the monitor under the mouse. `Alt + PrtScn` and `Win + PrtScn` also open the selection. While the selection is open, `PrtScn` and `Ctrl + PrtScn` do not capture again: they only bring the selection to the front if it went behind another window.

## How to use

1. Press `PrtScn` and drag to mark the area.
2. Draw on the area or pick a tool in the top toolbar.
3. Press `Enter` (or `Ctrl + S`) to save to the default folder. `Ctrl + C` only copies.

Dragging outside the marked area starts a new selection and keeps the annotations where they are. The handles on the edges resize the area.

### Esc

- With no toolbar item active, `Esc` cancels the screenshot.
- With an item active (pencil, arrow, an object and so on), the first `Esc` turns it off and goes back to free drawing. The second one cancels.
- If a popup is open or a text is being edited, `Esc` closes the popup or ends the edit first.

## Toolbar

The toolbar is centered at the top of the monitor. It shows for a moment when the selection opens and then collapses into a handle; move the mouse to the top to open it again. The pin at the end keeps it open. That choice is saved and can also be changed from the tray menu.

Groups, from left to right: selection; drawing tools (pencil to rectangle); line width; text and font size; color; objects; undo and redo; copy and save; background and pin.

| Item | Shortcut | Notes |
| --- | --- | --- |
| Select and move | `V` | Drag to move. `Delete` removes. The mouse wheel grows or shrinks the item |
| Pencil | `P` | Free drawing. It is the default when nothing is active |
| Line | `L` | `Shift` snaps to 0°, 45° and 90° |
| Arrow | `A` | `Shift` snaps to 0°, 45° and 90° |
| Rounded rectangle | `R` | `Shift` draws a square |
| Rectangle | `Q` | Square corners |
| Line width | `[` / `]` | 1 to 10 px (default 2). Applies to new strokes and to the selected one |
| Text | `T` | Click and type. `Enter` ends, `Shift + Enter` adds a line, `Ctrl + V` pastes |
| Text size | `+` / `-` | Applies to new text and to the selected text or object |
| Active color | | Twelve colors, orange by default. Changing it also recolors the selected item |
| Objects | `O` | Opens the list of system design objects |
| Undo / Redo | `Ctrl + Z` / `Ctrl + Y` | |
| Copy | `Ctrl + C` | Copies the area and closes |
| Save | `Enter` or `Ctrl + S` | Default folder |
| Save to another folder | `Ctrl + Shift + S` | Opens the "Save as" dialog |
| Background | `G` | Replaces the screenshot inside the selection with a plain gray background, to draw from scratch. The choice is saved |
| Pin | | Keeps the toolbar open. The choice is saved |

The mouse wheel also changes the line width from 1 to 10 (or the text size with the Text tool). The right button discards the stroke in progress.

## System design objects

User, Browser, Mobile, CDN, Firewall, Load balancer, API Gateway, Server, Service, Function, Container, Cloud, Database, Cache, Storage, Queue, Events and Monitoring.

Pick an object in the list and click the area to place it. The Select tool then becomes active with the new object selected, so you can drag it right away. To place another one, open the list again.

Each object starts with its type name as the label. Double-click the object to change the label; the first character you type replaces the default name. Use arrows and lines to connect the objects.

## System tray

Click the icon to capture. The right button opens the menu:

- Capture area / Capture full screen
- Open screenshots folder
- Choose default folder
- Pinned toolbar
- Gray background in selection
- Open configuration file
- Start with Windows
- Language (Portuguese or English)
- Quit

## Configuration

`prtscn.config.json` sits in the same folder as `prtscn.exe` and is created on the first run. If that folder is read-only (inside `Program Files`, for example), the file goes to `%APPDATA%\my-tools\prtscn\prtscn.config.json`. The keys keep their Portuguese names.

```json
{
  "language": "pt-BR",
  "pasta_padrao": "C:\\Users\\you\\Pictures\\Screenshots",
  "copiar_para_area_de_transferencia": true,
  "notificar_ao_salvar": true,
  "barra_fixa": false,
  "fundo_selecao": "transparente",
  "cor": "#F97316",
  "tamanho_texto": 20.0,
  "espessura": 2.0,
  "tela_inteira": "monitor_ativo",
  "prefixo_arquivo": "prtscn"
}
```

| Key | Meaning |
| --- | --- |
| `language` | `pt-BR` (default) or `en`. Also changes from the tray menu |
| `pasta_padrao` | Default folder. Starts as `Pictures\Screenshots`, the same folder Windows uses for Win + PrtScn. Change it from the tray menu ("Choose default folder") or here |
| `copiar_para_area_de_transferencia` | Also copy the image to the clipboard when saving |
| `notificar_ao_salvar` | Show a notification after saving |
| `barra_fixa` | Toolbar always open |
| `fundo_selecao` | `transparente` (the screenshot) or `cinza` (gray background) |
| `cor` | Active color as `#RRGGBB` |
| `tamanho_texto` | Text size, 8 to 120 |
| `espessura` | Line width, 1 to 10 |
| `tela_inteira` | What `Ctrl + PrtScn` captures: `monitor_ativo` or `todos_monitores` |
| `prefixo_arquivo` | File name prefix. Files are saved as `prtscn_YYYY-MM-DD_HH-MM-SS.png` |

Color, text size, line width, background and pinned toolbar are updated when you change them in the toolbar. Out-of-range values are fixed when the file is read, and characters not allowed in file names become `_` in the prefix.

## Installation

prtscn is part of the my-tools installer (see the [main README](../README.md)). You can also build and run `prtscn.exe` on its own.

Without administrator rights, prtscn registers the startup entry in the user's `Run` key. If the exe is set to run as administrator (so PrtScn works even with an elevated window in front), Windows ignores the `Run` key at logon. In that case prtscn creates a scheduled task named `prtscn` that starts the program elevated at logon without a UAC prompt. To turn the option off later, run prtscn as administrator.

Windows 11 can open the Snipping Tool with PrtScn. prtscn catches the key first, but if the Snipping Tool still opens, turn it off in Settings > Accessibility > Keyboard > "Use the Print screen key to open screen capture".

## Build

You need Rust 1.95 or newer (rustup). It builds with the MSVC or the GNU toolchain (`x86_64-pc-windows-gnu`, which does not need Visual Studio). From the repository root:

```powershell
cargo build --release -p prtscn
```

The executable is `target\release\prtscn.exe` (about 1 MB).

For development:

- `cargo run -p prtscn -- --agora` opens the selection as soon as the program starts.
- `cargo run -p prtscn -- --demo out.png` (debug builds only) renders an image with the toolbar, the object popup and a sample diagram, without opening a window.

### Source layout

| File | Contents |
| --- | --- |
| `src/main.rs` | Hidden window, message loop, tray commands |
| `src/hook.rs` | Low-level keyboard hook that catches PrtScn |
| `src/capture.rs` | Monitors, DPI and GDI capture |
| `src/overlay.rs` | Selection window: events, tools, Esc, save |
| `src/toolbar.rs` | Layout, drawing and clicks of the toolbar and popups |
| `src/annotations.rs` | Annotation types, drawing, hit testing and moving |
| `src/objects.rs` | Vector icons of the system design objects |
| `src/render.rs` / `src/text.rs` | Drawing primitives (tiny-skia) and text (fontdue + Segoe UI) |
| `src/save.rs` | PNG, clipboard and dialogs |
| `src/tray.rs` | Tray icon and menu |
| `src/inicio.rs` | Start with Windows (`Run` key or scheduled task) |
| `src/config.rs` | Reading and writing `prtscn.config.json` |

Pixmaps keep their bytes in BGRA, the GDI order. That is why `Cor::paint` swaps red and blue when passing a color to tiny-skia, and the conversion to RGBA only happens when the PNG is written.

## License

MIT. See [LICENSE](../LICENSE).
