# LangCaret

LangCaret gives each of your Windows keyboard layouts its own text caret, so the
blinking stick itself tells you whether you are typing English or Spanish.

It is a single native Win32 program written in Rust. The whole UI is drawn with GDI.

## What it does

- A tray app that starts with Windows (optional) and watches the keyboard layout
  of the window you are typing in, 250 ms at a time.
- When the layout changes, it installs the caret saved for that language.
- The window lists every enabled keyboard layout, each with a preview of its
  caret, and three buttons per row: **shape**, **thickness** and **colour**.
  - shape: stick, top cap, bottom cap, both caps
  - thickness: 2, 4 or 6 px
  - colour: the standard Windows colour dialog
- New languages get a suggested style automatically and are applied on the spot;
  once you change one, the suggestion is gone.
- The language in focus is marked with a bold name and a yellow star.
- `Restore Windows cursor` in the footer (and in the tray menu) hands the default
  carets back until something changes again.

Settings live in `%APPDATA%\LangCaret\settings.json`. 
The sign-in entry is `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`
under the name `LangCaret`, and the app re-adds itself if Explorer restarts.

## Requirements

- Windows 10 1809+ or Windows 11, x64.
- To build: a Rust toolchain (stable) and either the MSVC build tools or the
  `x86_64-pc-windows-gnu` target with MinGW. Nothing else — there is no Node,
  npm or WebView2 dependency.

## Build

```
cargo build --release
```

The program is `target\release\langcaret.exe`: one file, no DLLs beside it. It
starts visible; pass `--minimized` to start in the tray, which is what the
sign-in entry does.

A ready-built `LangCaret.exe` (401 KB, x86-64, GUI subsystem) sits in the
repository root. It was cross-compiled with MinGW-w64 and imports only Windows
system DLLs, so it needs no runtime installed.

Without an exe resource script, Explorer shows the generic file icon; the running
window and the tray use the caret icon drawn at startup.

## Layout of the source

```
core/   layout detection, settings, caret raster and style proposals (pure Rust,
        no Windows types, unit-tested)
app/    the Win32 program
        engine/   SetSystemCursor, GetKeyboardLayout, the layout store
        ui/       window, layout, GDI painting, popup frame, tray, icon
        app.rs    shared state: settings, the caret currently installed
        watcher.rs  the 250 ms layout poll
        autostart.rs  the Run registry value
```

## Tests

```
cargo test
```

The core crate holds the behaviour tests (layout parsing, style clamping,
proposal order, raster geometry). The Win32 layer needs Windows to run; it is
type-checked and linted for the Windows target:

```
cargo clippy --target x86_64-pc-windows-gnu -- -D warnings
```
