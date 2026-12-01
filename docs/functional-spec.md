# LangCaret — Functional Specification

## 1. Purpose
LangCaret is a native Windows desktop utility written in Rust that shows a visual language indicator directly around the active text caret (or on the active window's title bar when caret coordinates are unavailable), allowing the user to identify the active keyboard layout at a glance in any application.

---

## 2. Target Environment & OS Compatibility
- **OS:** Windows 10 (1809+) or Windows 11 (x64)
- **Pre-Windows 10 Compatibility:** **Not supported** out of the box:
  - The app statically imports `SetProcessDpiAwarenessContext` (Windows 10 1703+), `GetDpiForSystem`, and `GetDpiForWindow` (Windows 10 1607+) from `user32.dll`.
  - Standard Rust `x86_64-pc-windows-msvc` / `x86_64-pc-windows-gnu` toolchains target Windows 10+.
- **UI Framework:** Native Win32 (`HWND`, GDI double-buffered rendering, layered ARGB overlay via `UpdateLayeredWindow`, no WebView or external runtime)
- **Configuration Storage:** `%APPDATA%\LangCaret\settings.json` (with fallback migration from `%APPDATA%\com.langcaret.windows\settings.json`)

---

## 3. Core Functional Requirements

### 3.1 Keyboard Layout Detection & Synchronization
- **Source of Enabled Layouts:** Reads `HKCU\Keyboard Layout\Preload` (ordered numerically by value name `1`, `2`, …).
- **Initial Sync:** On startup (`AppCtx::start`), detects enabled layouts and reconciles them with saved profiles in `settings.json`:
  - Existing profiles retain their saved `style` (`radius` and `color`), while `native_name`, `english_name`, and `layout_id` are updated.
  - Newly detected layouts are assigned an automatic colour proposal (`propose_for(index)`) with `Medium` halo radius and `enabled: false` (unchecked by default).
  - Layouts no longer present in `Preload` are removed from `profiles`.
- **Automatic Rescan:**
  - While the GUI window is visible and not minimized (`IsWindowVisible && !IsIconic`), the background watcher rescans `HKCU\Keyboard Layout\Preload` every 10 poll ticks (`1000 ms`) via `AppCtx::sync_if_changed`.
  - When the window is hidden in the system tray or minimized, automatic layout-list rescanning is paused.
  - Opening or restoring the window from the tray immediately triggers a rescan and UI refresh.
  - Manual rescan remains available via `F5`.
- **Disk Optimization:** `settings.json` is written only when the profile list or active tag actually changes.

### 3.2 Active Language Tracking & Visual Indicator Overlay
- **Polling:** A background thread (`watcher::spawn`) polls every `100 ms` (`POLL_INTERVAL`).
- **Foreground Layout Detection:** Reads the focused control (`GetGUIThreadInfo(0)` `hwndFocus`, falling back to `GetForegroundWindow`) and its active keyboard layout (`GetKeyboardLayout`), extracting the low 16-bit language ID.
- **Click-Through Overlay (`overlay.rs`):** Uses a non-activating, click-through, topmost layered window (`WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE`) rendered via `UpdateLayeredWindow`:
  1. **Caret Halo Mode (Primary):** Locates the caret via Win32 `GetGUIThreadInfo` (`hwndCaret` + `rcCaret`), or via Windows UI Automation (`IUIAutomation` → `TextPattern2::GetCaretRange` / `TextPattern::GetSelection`) for modern/Chromium controls that report a narrow caret bounding box (`width <= 8 px`, `height <= 200 px`). Renders a soft, translucent radial-gradient circle with dissolving edges in the active language's colour and configured radius (`Small`: 14 px, `Medium`: 22 px, `Large`: 32 px, DPI-scaled).
  2. **Title-Bar Pill Mode (Optional Fallback):** When enabled via **Use window title pill** (unchecked by default) and caret coordinates are unavailable or a control returns a full-box/wide bounding rect, renders a compact rounded pill at the top-center of the active window's extended frame bounds (`DWMWA_EXTENDED_FRAME_BOUNDS`) showing a coloured dot and the uppercase language tag (e.g., `EN-US`), styled in the current Windows Light/Dark theme. When unchecked, no indicator is shown for controls without caret coordinates.
  3. **Auto-Hide & OS Boundaries:** Hides automatically when there is no foreground window, the foreground window is LangCaret itself, minimized, or fullscreen. Note: Windows system shell flyouts (such as the Windows Search Bar / Start Menu) render in a protected higher Z-order band that non-`uiAccess` desktop overlays cannot draw above.

### 3.3 Single Instance
- On startup, LangCaret creates the named mutex `Local\LangCaret_SingleInstance` (`CreateMutexW`).
- If `GetLastError() == ERROR_ALREADY_EXISTS`, it displays `"LangCaret is already running."` (`MessageBoxW`) and exits immediately without launching a second instance.

---

## 4. User Interface

### 4.1 Main Window & Dynamic Accessibility Sizing
- **Font & Accessibility Scaling:** Reads Windows' **Text size** accessibility setting (`HKCU\Software\Microsoft\Accessibility\TextScaleFactor`, clamped `100%–250%`) and combines it with the window's DPI (`GetDpiForWindow / 96.0`) when creating all GDI fonts.
- **Dynamic Minimum-Fit Sizing (`layout::measure` & `fit_window`):**
  - Measures all enabled language codes, native names, secondary English descriptions, active-star allowance, specimen box, action buttons, and footer label using `GetTextExtentPoint32W`.
  - Computes `row_height`, `button`, `specimen`, `footer_height`, and the minimum client width and height needed to fit all enabled languages without clipping, clamped to the current monitor's work area (`GetMonitorInfoW`).
  - Automatically resizes on startup (centered), when the language count changes, and on `WM_SETTINGCHANGE` / `WM_DPICHANGED`.
- **Minimum Track Size (`WM_GETMINMAXINFO`):** Dynamically set from `min_client_width` and `min_client_height` so manual resizing cannot clip controls.
- **Header:** Centered `© © by Andrey Prikupets, 2027` copyright notice and a circular **`i`** compatibility button in the top-right corner (`"Compatibility note"` hover tooltip) that opens a concise disclaimer explaining that apps without caret coordinates can use the optional title-bar pill, while protected system overlays (such as the Windows Search bar) show neither.
- **Window Close Behavior:** Clicking the window close button (`WM_CLOSE`) hides the window to the system tray (`SW_HIDE`) rather than exiting.

### 4.2 Language List
- Scrollable via mouse wheel (`WM_MOUSEWHEEL`) and keyboard (`Up` / `Down` arrows).
- Each language card contains:
  - **Enable Checkbox:** Positioned before the language code; unchecked by default (`enabled: false`), with an `"Enable"` hover tooltip. Checking it enables the caret halo and title-bar pill indicator for that language.
  - **Language Code:** Uppercase tag (e.g., `EN-US`) in monospace font, vertically centered.
  - **Language Name:** `native_name`, vertically centered and vertically aligned with the language code. Active layout is rendered in bold (`fonts.strong`) with a star indicator. If `english_name` differs from `native_name`, `english_name` is rendered below in small muted text.
  - **Halo Preview (`specimen`):** Preview box rendering the soft-edged halo in the language's configured colour and radius.
  - **Two Action Buttons:**
    1. **Halo Radius:** Draws an outer dashed circle representing the maximum (`Large`) boundary scaled to the row height, with an inner filled circle scaled to the selected radius (`Small`, `Medium`, or `Large` — touching the dashed boundary for `Large`). Shows a `"Small"` / `"Medium"` / `"Large"` hover tooltip and opens a 3-column popup picker on click.
    2. **Colour:** Shows a `"Color"` hover tooltip and opens the native Windows `ChooseColorW` dialog (`CC_FULLOPEN | CC_RGBINIT`) on click.

### 4.3 Footer
- **Start with Windows:** Checkbox toggling `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\LangCaret` (`"<exe_path>" --minimized`).
- **Use window title pill:** Checkbox (unchecked by default; tooltip `"Use window title pill if caret halo is not supported"`) enabling the title-bar pill fallback when caret coordinates are unavailable.

### 4.4 Keyboard Navigation
- `Tab`: Cycles focus through the compatibility `i` button, each row's Enable, Radius, and Colour controls, **Start with Windows**, and **Use window title pill**.
- `Up` / `Down`: Moves row focus and scrolls the focused row into view.
- `Enter` / `Space`: Activates the focused control.
- `F5`: Manually rescans keyboard layouts.
- `Escape`: Clears focus (or closes an open popup picker).

### 4.5 System Tray
- Registers an orange halo notification icon (`#F97316` with a centred white text caret with caps, `Shell_NotifyIconW`) on startup and re-registers on `TaskbarCreated` if Explorer restarts.
- **Left-click / Double-click:** Restores and focuses the main window, refreshes theme, and rescans layouts.
- **Right-click Menu:**
  - `Show LangCaret`
  - `Quit` (removes tray icon and destroys the window)

---

## 5. Windows Theme & Accent Integration
- **Light / Dark Mode:** Reads `HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize\AppsUseLightTheme` (`0` = Dark, non-zero/missing = Light).
- **Accent Colour:** Reads `HKCU\Software\Microsoft\Windows\DWM\AccentColor` (ABGR `DWORD`, converted to `COLORREF`, falling back to `#2F6FED`).
- **Derived Colours:** Computes `accent_soft` by blending `accent` with `card`, and `check` (light or dark foreground) from `accent` luminance.
- **Native Title Bar:** Sets `DWMWA_USE_IMMERSIVE_DARK_MODE` (attribute `20`, fallback `19`) via `dwmapi.dll` so the title bar matches the active Light/Dark mode.
- **Live Updates:** Handles `WM_SETTINGCHANGE` to re-read the Windows palette, rebuild fonts (`TextScaleFactor`), resize the window, update the title bar attribute, and repaint immediately.

---

© by Andrey Prikupets, 2027
