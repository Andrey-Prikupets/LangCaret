# LangCaret

LangCaret gives each of your Windows keyboard layouts its own blinking text caret, so the caret itself tells you which language is active as you type.

It is a single native Win32 program written in Rust. The entire UI is drawn with GDI and follows your current Windows Light/Dark theme and accent colour.

## What it does

- Runs as a system-tray app (with optional **Start with Windows** autostart) and polls the focused window's keyboard layout every 250 ms.
- When the active layout changes, it updates Windows' system caret width (`SPI_SETCARETWIDTH`) and text cursor indicator colour to match that language's profile.
- Lists your enabled Windows keyboard layouts (`HKCU\Keyboard Layout\Preload`), automatically rescanning while the window is open (and on reopen, `F5`, or from the tray menu).
- Each language row shows a live caret preview and three controls:
  - **Shape**: `stick`, `stick + top cap`, `stick + bottom cap`, `stick + both caps`
  - **Thickness**: `2`, `4`, or `6` px
  - **Colour**: standard Windows colour picker (`ChooseColorW`)
- Newly detected layouts receive a suggested style automatically; the active layout is highlighted and marked with a star.
- **Restore Windows caret** (in the footer and tray menu) restores the caret settings Windows had before LangCaret modified them.
- Follows Windows Light/Dark mode (`AppsUseLightTheme`), Windows accent colour (`DWM\AccentColor`), and updates the window title bar (`DWMWA_USE_IMMERSIVE_DARK_MODE`) live on `WM_SETTINGCHANGE`.

Settings are stored in `%APPDATA%\LangCaret\settings.json`.  
The optional sign-in entry is written to `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` under `LangCaret` (launching with `--minimized`), and the tray icon automatically re-registers if Explorer restarts.

## Requirements

- Windows 10 1809+ or Windows 11 (x64).
- To build: a stable Rust toolchain with either MSVC build tools or the `x86_64-pc-windows-gnu` target (MinGW). No Node, npm, or WebView2 runtime is required.

## Build & Run

```powershell
cargo build --release
```

The output is a single standalone executable at `target\release\LangCaret.exe`.
Pass `--minimized` to start hidden in the system tray (used by the autostart entry).

## Source Layout

```text
core/   Pure Rust, unit-tested (no Win32 dependencies):
          layout detection, settings persistence, caret rasterizer, style proposals
app/    Native Win32 application:
          engine/       SystemParametersInfoW (SPI_SETCARETWIDTH), CursorIndicator registry, GetKeyboardLayout
          ui/           Win32 window, layout, GDI painting, Windows theme/accent palette, popup picker, tray & icon
          app.rs        Shared state, settings sync, and active caret tracking
          watcher.rs    250 ms layout poll and active-window layout rescan
          autostart.rs  HKCU Run registry entry management
```

## Tests

```powershell
cargo test -p langcaret-core --lib
```

The `langcaret-core` crate contains unit tests for layout parsing, style clamping, proposal ordering, and caret raster geometry. To lint the Windows target:

```powershell
cargo clippy --target x86_64-pc-windows-gnu -- -D warnings
```
