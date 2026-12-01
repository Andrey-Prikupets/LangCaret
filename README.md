# LangCaret

LangCaret shows a subtle visual indicator for your active Windows keyboard layout right where you are typing — a soft, dissolving coloured halo around the text caret, or a compact title-bar pill when an app does not expose caret coordinates.

It is a single native Win32 program written in Rust. The entire UI is drawn with GDI and follows your current Windows Light/Dark theme, accent colour, and Text size accessibility settings.

## What it does

- Runs as a single-instance system-tray app (with optional **Start with Windows** autostart) and polls the focused control's keyboard layout every 100 ms.
- Draws a click-through, non-activating layered overlay (`UpdateLayeredWindow`):
  - **Around the text caret** (via `GetGUIThreadInfo` for Win32 controls and Windows UI Automation `TextPattern` for Chrome, Edge, UWP, etc.): a soft radial-gradient circle with dissolving edges in the active language's colour.
  - **Title-bar pill fallback**: when caret coordinates are unavailable (e.g., non-text windows or canvas editors), displays a compact rounded pill at the top-center of the active window with the language's colour dot and code.
- Lists your enabled Windows keyboard layouts (`HKCU\Keyboard Layout\Preload`), automatically rescanning while the window is open (and on reopen or `F5`).
- Each language row shows an **Enable** checkbox before the language code (unchecked by default), a live halo preview, and two controls:
  - **Radius**: dashed max-boundary + scaled halo icon (`Small`, `Medium`, or `Large`)
  - **Colour**: standard Windows colour picker (`ChooseColorW`)
- Dynamically sizes the window to fit all enabled languages and respects Windows DPI + **Text size** (`TextScaleFactor`), Light/Dark mode (`AppsUseLightTheme`), and accent colour (`DWM\AccentColor`).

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
          engine/       GetGUIThreadInfo, UI Automation (TextPattern), DWMWA_EXTENDED_FRAME_BOUNDS, GetKeyboardLayout
          ui/           Win32 window, layout, GDI painting, layered caret halo & title pill overlay, tooltips, tray & orange icon
          app.rs        Shared state, settings sync, and active language tracking
          watcher.rs    100 ms layout & caret poll and active-window layout rescan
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

---

© by Andrey Prikupets, 2027
