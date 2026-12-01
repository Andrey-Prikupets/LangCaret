# LangCaret — Functional Specification

## 1. Purpose
LangCaret is a native Windows desktop utility written in Rust that gives each enabled Windows keyboard layout a distinct text caret appearance, allowing the user to identify the active input language directly from the caret.

---

## 2. Target Environment & OS Compatibility
- **OS:** Windows 10 (1809+ / 2004+ for Text Cursor Indicator) or Windows 11 (x64)
- **Pre-Windows 10 Compatibility:** **Not supported** out of the box:
  - The app statically imports `SetProcessDpiAwarenessContext` (Windows 10 1703+), `GetDpiForSystem`, and `GetDpiForWindow` (Windows 10 1607+) from `user32.dll`.
  - Standard Rust `x86_64-pc-windows-msvc` / `x86_64-pc-windows-gnu` toolchains target Windows 10+.
  - The Windows Text Cursor Indicator (`HKCU\Software\Microsoft\Accessibility\CursorIndicator`) used for caret colour is a Windows 10 2004+ feature (only `SPI_SETCARETWIDTH` for thickness existed on earlier Windows versions).
- **UI Framework:** Native Win32 (`HWND`, GDI double-buffered rendering, no WebView or external runtime)
- **Configuration Storage:** `%APPDATA%\LangCaret\settings.json` (with fallback migration from `%APPDATA%\com.langcaret.windows\settings.json`)

---

## 3. Core Functional Requirements

### 3.1 Keyboard Layout Detection & Synchronization
- **Source of Enabled Layouts:** Reads `HKCU\Keyboard Layout\Preload` (ordered numerically by value name `1`, `2`, …).
- **Initial Sync:** On startup (`AppCtx::start`), detects enabled layouts and reconciles them with saved profiles in `settings.json`:
  - Existing profiles retain their saved `style`, while `native_name`, `english_name`, and `layout_id` are updated.
  - Newly detected layouts are assigned an automatic style proposal (`propose_for(index)`).
  - Layouts no longer present in `Preload` are removed from `profiles`.
- **Automatic Rescan:**
  - While the GUI window is visible and not minimized (`IsWindowVisible && !IsIconic`), the background watcher rescans `HKCU\Keyboard Layout\Preload` every 4 poll ticks (`1000 ms`) via `AppCtx::sync_if_changed`.
  - When the window is hidden in the system tray or minimized, automatic layout-list rescanning is paused.
  - Opening or restoring the window from the tray immediately triggers a rescan and UI refresh.
  - Manual rescan remains available via `F5` and the tray context menu (**Rescan languages**).
- **Disk Optimization:** `settings.json` is written only when the profile list or active tag actually changes.

### 3.2 Active Language Tracking & Caret Application
- **Polling:** A background thread (`watcher::spawn`) polls every `250 ms` (`POLL_INTERVAL`).
- **Foreground Layout Detection:** Reads the foreground window (`GetForegroundWindow`), its thread (`GetWindowThreadProcessId`), and its active keyboard layout (`GetKeyboardLayout`), extracting the low 16-bit language ID.
- **Caret Installation (`engine::install`):** When the active language or its configured `CursorStyle` changes:
  1. Snapshots the user's original Windows caret settings (`ORIGINAL` mutex) if not already captured:
     - System caret width (`SPI_GETCARETWIDTH`)
     - `HKCU\Software\Microsoft\Accessibility\CursorIndicator\IndicatorColor`
     - `HKCU\Software\Microsoft\Windows NT\CurrentVersion\Accessibility\Configuration`
  2. Sets the system caret width via `SystemParametersInfoW(SPI_SETCARETWIDTH, 0, Some(width as usize as *mut c_void), SPIF_UPDATEINIFILE | SPIF_SENDCHANGE)`.
  3. Writes the profile's colour to `HKCU\Software\Microsoft\Accessibility\CursorIndicator\IndicatorColor` and ensures `cursorindicator` is present in `Accessibility\Configuration`.
- **Error Handling:** If applying a caret setting fails, the error message is stored in `AppCtx` and displayed in the window footer (`palette.danger`); `Follow::Restored` is recorded so the watcher does not retry the failing call every `250 ms`.

### 3.3 Restore Windows Caret
- Triggered by clicking **Restore Windows caret** in the footer, selecting **Restore Windows caret** in the tray menu, or quitting the application (`CMD_QUIT`).
- Restores the snapshotted caret width, `IndicatorColor` (or deletes the value if none existed), and `Accessibility\Configuration`, then clears the snapshot.
- Marks the current `(tag, style)` as `Follow::Restored` so the watcher leaves the restored Windows caret alone until the user switches languages or edits a style.

### 3.4 Single Instance
- On startup, LangCaret creates the named mutex `Local\LangCaret_SingleInstance` (`CreateMutexW`).
- If `GetLastError() == ERROR_ALREADY_EXISTS`, it displays `"LangCaret is already running."` (`MessageBoxW`) and exits immediately without launching a second instance.

---

## 4. User Interface

### 4.1 Main Window & Dynamic Accessibility Sizing
- **Font & Accessibility Scaling:** Reads Windows' **Text size** accessibility setting (`HKCU\Software\Microsoft\Accessibility\TextScaleFactor`, clamped `100%–250%`) and combines it with the window's DPI (`GetDpiForWindow / 96.0`) when creating all GDI fonts.
- **Dynamic Minimum-Fit Sizing (`layout::measure` & `fit_window`):**
  - Measures all enabled language codes, native names, secondary English descriptions, active-star allowance, specimen box, action buttons, and footer labels using `GetTextExtentPoint32W`.
  - Computes `row_height`, `button`, `specimen`, `footer_height`, and the minimum client width and height needed to fit all enabled languages without clipping, clamped to the current monitor's work area (`GetMonitorInfoW`).
  - Automatically resizes on startup (centered), when the language count changes, and on `WM_SETTINGCHANGE` / `WM_DPICHANGED`.
- **Minimum Track Size (`WM_GETMINMAXINFO`):** Dynamically set from `min_client_width` (footer controls) and `min_client_height` (one row + footer) so manual resizing cannot clip controls.
- **Header:** No in-window title/subtitle or rescan button; the native title bar displays `LangCaret`.
- **Window Close Behavior:** Clicking the window close button (`WM_CLOSE`) hides the window to the system tray (`SW_HIDE`) rather than exiting.

### 4.2 Language List
- Scrollable via mouse wheel (`WM_MOUSEWHEEL`) and keyboard (`Up` / `Down` arrows).
- Each language card (`60 px` height, `8 px` gap) contains:
  - **Language Code:** Uppercase tag (e.g., `EN-US`) in monospace font, vertically centered.
  - **Language Name:** `native_name`, vertically centered and vertically aligned with the language code. Active layout is rendered in bold (`fonts.strong`) with a star indicator. If `english_name` differs from `native_name`, `english_name` is rendered below in small muted text.
  - **Caret Preview (`specimen`):** `40 × 40` preview box rendering the language's rasterized cursor in its configured colour.
  - **Three Interactive Controls (`30 × 30` buttons):**
    1. **Form:** Opens a 2-column popup picker (`stick`, `stick + top cap`, `stick + bottom cap`, `stick + both caps`).
    2. **Thickness:** Opens a 3-column popup picker (`2 px`, `4 px`, `6 px`).
    3. **Colour:** Opens the native Windows `ChooseColorW` dialog (`CC_FULLOPEN | CC_RGBINIT`).

### 4.3 Footer
- **Start with Windows:** Checkbox toggling `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\LangCaret` (`"<exe_path>" --minimized`).
- **Restore Windows caret:** Action link to restore default Windows caret settings.

### 4.4 Keyboard Navigation
- `Tab`: Cycles focus through each row's Form, Thickness, and Colour buttons, then **Start with Windows**, then **Restore Windows caret**.
- `Up` / `Down`: Moves row focus and scrolls the focused row into view.
- `Enter` / `Space`: Activates the focused control.
- `F5`: Manually rescans keyboard layouts.
- `Escape`: Clears focus (or closes an open popup picker).

### 4.5 System Tray
- Registers a notification icon (`Shell_NotifyIconW`) on startup and re-registers on `TaskbarCreated` if Explorer restarts.
- **Left-click / Double-click:** Restores and focuses the main window, refreshes theme, and rescans layouts.
- **Right-click Menu:**
  - `Show LangCaret`
  - `Rescan languages`
  - `Restore Windows caret`
  - `Quit` (restores Windows caret defaults, removes tray icon, and destroys the window)

---

## 5. Windows Theme & Accent Integration
- **Light / Dark Mode:** Reads `HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize\AppsUseLightTheme` (`0` = Dark, non-zero/missing = Light).
- **Accent Colour:** Reads `HKCU\Software\Microsoft\Windows\DWM\AccentColor` (ABGR `DWORD`, converted to `COLORREF`, falling back to `#2F6FED`).
- **Derived Colours:** Computes `accent_soft` by blending `accent` with `card`, and `check` (light or dark foreground) from `accent` luminance.
- **Native Title Bar:** Sets `DWMWA_USE_IMMERSIVE_DARK_MODE` (attribute `20`, fallback `19`) via `dwmapi.dll` so the title bar matches the active Light/Dark mode.
- **Live Updates:** Handles `WM_SETTINGCHANGE` to re-read the Windows palette, update the title bar attribute, and repaint immediately.
