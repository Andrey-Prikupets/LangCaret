mod icon;
mod layout;
mod paint;
mod popup;
mod theme;

use std::ffi::c_void;
use std::mem::size_of;
use std::sync::atomic::{AtomicI32, AtomicIsize, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use langcaret_core::style::Caps;
use langcaret_core::{CursorStyle, THICKNESS_STEPS};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, COLORREF, ERROR_ALREADY_EXISTS, HANDLE, HINSTANCE, HWND, LPARAM,
    LRESULT, POINT, RECT, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    ClientToScreen, GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Controls::Dialogs::{ChooseColorW, CC_FULLOPEN, CC_RGBINIT, CHOOSECOLORW};
use windows::Win32::UI::HiDpi::{
    GetDpiForSystem, GetDpiForWindow, SetProcessDpiAwarenessContext,
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SetFocus, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VIRTUAL_KEY, VK_DOWN, VK_ESCAPE, VK_F5,
    VK_RETURN, VK_SPACE, VK_TAB, VK_UP,
};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::RegisterWindowMessageW;
use windows::Win32::UI::WindowsAndMessaging::{
    AdjustWindowRectEx, AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu,
    DestroyWindow, DispatchMessageW, GetClientRect, GetCursorPos, GetMessageW, GetSystemMetrics,
    IsIconic, IsWindowVisible, LoadCursorW, MessageBoxW, PostMessageW, PostQuitMessage,
    RegisterClassW, SendMessageW, SetCursor, SetForegroundWindow, SetWindowPos, ShowWindow,
    TrackPopupMenu, TranslateMessage, CS_HREDRAW, CS_VREDRAW, HICON, HMENU, HTCLIENT, ICON_BIG,
    ICON_SMALL, IDC_ARROW, IDC_HAND, MB_ICONERROR, MB_ICONINFORMATION, MB_OK, MF_SEPARATOR, MF_STRING, MINMAXINFO, MSG,
    SM_CXSCREEN, SM_CYSCREEN, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOZORDER, SW_HIDE, SW_RESTORE,
    SW_SHOW, TPM_RIGHTBUTTON, WINDOW_EX_STYLE, WM_APP, WM_CLOSE, WM_COMMAND, WM_CREATE, WM_DESTROY,
    WM_DPICHANGED, WM_ERASEBKGND, WM_GETMINMAXINFO, WM_KEYDOWN, WM_LBUTTONDOWN, WM_MOUSEMOVE,
    WM_MOUSEWHEEL, WM_NULL, WM_PAINT, WM_SETCURSOR, WM_SETICON, WM_SETTINGCHANGE, WM_SIZE,
    WNDCLASSW, WS_OVERLAPPEDWINDOW,
};

/// Not exported by the 0.58 bindings; WM_MOUSELEAVE is the documented 0x02A3.
const WM_MOUSELEAVE: u32 = 0x02A3;

use crate::app;
use crate::ui::layout::Hit;

const WM_APP_REFRESH: u32 = WM_APP + 1;
const WM_APP_TRAY: u32 = WM_APP + 2;
const TRAY_ID: u32 = 1;
const CMD_SHOW: usize = 1;
const CMD_RESCAN: usize = 2;
const CMD_RESTORE: usize = 3;
const CMD_QUIT: usize = 4;

struct UiState {
    hover: Hit,
    focus: Option<Hit>,
    tray: bool,
}

static UI_STATE: Mutex<UiState> = Mutex::new(UiState {
    hover: Hit::None,
    focus: None,
    tray: false,
});

/// GDI fonts are only ever touched from the window thread; the wrapper exists
/// so they can live in a static next to the rest of the UI state.
pub struct FontStore(Option<theme::Fonts>);

unsafe impl Send for FontStore {}

impl FontStore {
    pub fn as_ref(&self) -> Option<&theme::Fonts> {
        self.0.as_ref()
    }
}

static FONTS: Mutex<FontStore> = Mutex::new(FontStore(None));
static DPI: AtomicU32 = AtomicU32::new(96);
static SCROLL: AtomicI32 = AtomicI32::new(0);
static LAST_COUNT: AtomicUsize = AtomicUsize::new(usize::MAX);
static WINDOW: OnceLock<Arc<AtomicIsize>> = OnceLock::new();
static TRAY_ICON: AtomicIsize = AtomicIsize::new(0);
static TASKBAR_CREATED: OnceLock<u32> = OnceLock::new();

pub fn factor() -> f32 {
    DPI.load(Ordering::Relaxed) as f32 / 96.0
}

pub fn scroll() -> i32 {
    SCROLL.load(Ordering::Relaxed)
}

pub fn fonts() -> MutexGuard<'static, FontStore> {
    FONTS.lock().unwrap_or_else(|error| error.into_inner())
}

fn state() -> MutexGuard<'static, UiState> {
    UI_STATE.lock().unwrap_or_else(|error| error.into_inner())
}

pub fn is_window_active() -> bool {
    let Some(window) = WINDOW.get() else {
        return false;
    };
    let raw = window.load(Ordering::Relaxed);
    if raw == 0 {
        return false;
    }
    let hwnd = HWND(raw as *mut c_void);
    unsafe { IsWindowVisible(hwnd).as_bool() && !IsIconic(hwnd).as_bool() }
}

pub fn post_refresh(window: isize) {
    if window == 0 {
        return;
    }
    unsafe {
        let _ = PostMessageW(
            HWND(window as *mut c_void),
            WM_APP_REFRESH,
            WPARAM(0),
            LPARAM(0),
        );
    }
}

struct SingleInstance(HANDLE);

impl Drop for SingleInstance {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

pub fn run() {
    let _instance_guard = unsafe {
        match CreateMutexW(None, false, w!("Local\\LangCaret_SingleInstance")) {
            Ok(handle) => {
                if GetLastError() == ERROR_ALREADY_EXISTS {
                    let _ = CloseHandle(handle);
                    MessageBoxW(
                        None,
                        w!("LangCaret is already running."),
                        w!("LangCaret"),
                        MB_OK | MB_ICONINFORMATION,
                    );
                    return;
                }
                Some(SingleInstance(handle))
            }
            Err(_) => None,
        }
    };

    let _ = app::AppCtx::open();

    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let module = GetModuleHandleW(None).unwrap_or_default();
        let instance = HINSTANCE(module.0);

        register(instance);
        popup::register(instance);

        let factor = GetDpiForSystem() as f32 / 96.0;
        let mut frame = RECT {
            left: 0,
            top: 0,
            right: (450.0 * factor) as i32,
            bottom: (270.0 * factor) as i32,
        };
        let _ = AdjustWindowRectEx(&mut frame, WS_OVERLAPPEDWINDOW, false, WINDOW_EX_STYLE(0));
        let width = frame.right - frame.left;
        let height = frame.bottom - frame.top;
        let x = ((GetSystemMetrics(SM_CXSCREEN) - width) / 2).max(0);
        let y = ((GetSystemMetrics(SM_CYSCREEN) - height) / 2).max(0);

        let hwnd = match CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("LangCaretWindow"),
            w!("LangCaret"),
            WS_OVERLAPPEDWINDOW,
            x,
            y,
            width,
            height,
            HWND::default(),
            HMENU::default(),
            instance,
            None,
        ) {
            Ok(hwnd) => hwnd,
            Err(error) => {
                let message = wide(&format!("LangCaret could not open its window: {error}"));
                MessageBoxW(
                    None,
                    PCWSTR(message.as_ptr()),
                    w!("LangCaret"),
                    MB_OK | MB_ICONERROR,
                );
                return;
            }
        };

        let hidden = std::env::args().any(|arg| arg == crate::autostart::LAUNCH_ARG);
        let _ = ShowWindow(hwnd, if hidden { SW_HIDE } else { SW_SHOW });
        let _ = windows::Win32::Graphics::Gdi::UpdateWindow(hwnd);

        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

unsafe fn register(instance: HINSTANCE) {
    let cursor = LoadCursorW(None, IDC_ARROW).unwrap_or_default();
    let class = WNDCLASSW {
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(wndproc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: instance,
        hIcon: HICON::default(),
        hCursor: cursor,
        hbrBackground: Default::default(),
        lpszMenuName: PCWSTR::null(),
        lpszClassName: w!("LangCaretWindow"),
    };
    RegisterClassW(&class);
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(Some(0)).collect()
}

fn point(lp: LPARAM) -> (i32, i32) {
    let x = (lp.0 & 0xFFFF) as u16 as i16 as i32;
    let y = ((lp.0 >> 16) & 0xFFFF) as u16 as i16 as i32;
    (x, y)
}

unsafe fn current_metrics() -> layout::Metrics {
    let ctx = app::ctx();
    let profiles = ctx.profiles();
    let error = ctx.error().is_some();
    let guard = fonts();
    layout::measure(&profiles, guard.as_ref(), factor(), error)
}

unsafe fn frame_dimensions(client_w: i32, client_h: i32) -> (i32, i32) {
    let mut frame = RECT {
        left: 0,
        top: 0,
        right: client_w,
        bottom: client_h,
    };
    let _ = AdjustWindowRectEx(&mut frame, WS_OVERLAPPEDWINDOW, false, WINDOW_EX_STYLE(0));
    (frame.right - frame.left, frame.bottom - frame.top)
}

unsafe fn work_area_for(hwnd: HWND) -> RECT {
    let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if GetMonitorInfoW(monitor, &mut info).as_bool() {
        info.rcWork
    } else {
        RECT {
            left: 0,
            top: 0,
            right: GetSystemMetrics(SM_CXSCREEN),
            bottom: GetSystemMetrics(SM_CYSCREEN),
        }
    }
}

unsafe fn fit_window(hwnd: HWND, center: bool) {
    let metrics = current_metrics();
    let (pref_w, pref_h) = frame_dimensions(
        metrics.preferred_client_width,
        metrics.preferred_client_height,
    );
    let work = work_area_for(hwnd);
    let max_w = (work.right - work.left).max(1);
    let max_h = (work.bottom - work.top).max(1);
    let width = pref_w.min(max_w);
    let height = pref_h.min(max_h);
    if center {
        let x = work.left + ((max_w - width) / 2).max(0);
        let y = work.top + ((max_h - height) / 2).max(0);
        let _ = SetWindowPos(
            hwnd,
            HWND::default(),
            x,
            y,
            width,
            height,
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
    } else {
        let _ = SetWindowPos(
            hwnd,
            HWND::default(),
            0,
            0,
            width,
            height,
            SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
    LAST_COUNT.store(app::ctx().profile_count(), Ordering::Relaxed);
}

unsafe fn current_layout(hwnd: HWND) -> layout::Layout {
    let mut client = RECT::default();
    let _ = GetClientRect(hwnd, &mut client);
    let ctx = app::ctx();
    let metrics = current_metrics();
    layout::compute(
        client,
        metrics,
        factor(),
        ctx.profile_count(),
        ctx.error().is_some(),
        scroll(),
    )
}

unsafe fn hit_at(hwnd: HWND, x: i32, y: i32) -> Hit {
    layout::hit(&current_layout(hwnd), x, y)
}

unsafe fn clamp_scroll(hwnd: HWND) {
    let mut client = RECT::default();
    let _ = GetClientRect(hwnd, &mut client);
    let metrics = current_metrics();
    let limit = layout::max_scroll(client, &metrics, factor(), app::ctx().profile_count());
    SCROLL.store(scroll().clamp(0, limit), Ordering::Relaxed);
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => {
            on_create(hwnd);
            LRESULT(0)
        }
        WM_PAINT => {
            let (hover, focus) = {
                let state = state();
                (state.hover, state.focus)
            };
            paint::paint(hwnd, hover, focus);
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_SIZE => {
            clamp_scroll(hwnd);
            paint::invalidate(hwnd);
            LRESULT(0)
        }
        WM_GETMINMAXINFO => {
            let info = lp.0 as *mut MINMAXINFO;
            if !info.is_null() {
                if WINDOW.get().is_some() {
                    let metrics = current_metrics();
                    let (min_w, min_h) =
                        frame_dimensions(metrics.min_client_width, metrics.min_client_height);
                    (*info).ptMinTrackSize = POINT { x: min_w, y: min_h };
                } else {
                    (*info).ptMinTrackSize = POINT {
                        x: theme::scale(360, factor()),
                        y: theme::scale(220, factor()),
                    };
                }
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let (x, y) = point(lp);
            let hit = hit_at(hwnd, x, y);
            {
                let mut state = state();
                if state.hover != hit {
                    state.hover = hit;
                    paint::invalidate(hwnd);
                }
            }
            let mut track = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: hwnd,
                dwHoverTime: 0,
            };
            let _ = TrackMouseEvent(&mut track);
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            let mut state = state();
            if state.hover != Hit::None {
                state.hover = Hit::None;
                paint::invalidate(hwnd);
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let (x, y) = point(lp);
            let hit = hit_at(hwnd, x, y);
            let _ = SetFocus(hwnd);
            activate(hwnd, hit);
            paint::invalidate(hwnd);
            LRESULT(0)
        }
        WM_SETCURSOR => {
            if (lp.0 & 0xFFFF) as u32 == HTCLIENT {
                let hover = state().hover;
                let pointer = if is_button(hover) {
                    IDC_HAND
                } else {
                    IDC_ARROW
                };
                let cursor = LoadCursorW(None, pointer).unwrap_or_default();
                SetCursor(cursor);
                LRESULT(1)
            } else {
                DefWindowProcW(hwnd, msg, wp, lp)
            }
        }
        WM_MOUSEWHEEL => {
            let delta = ((wp.0 >> 16) & 0xFFFF) as u16 as i16 as i32;
            let step = theme::scale(56, factor()) * delta / 120;
            let mut client = RECT::default();
            let _ = GetClientRect(hwnd, &mut client);
            let metrics = current_metrics();
            let limit = layout::max_scroll(client, &metrics, factor(), app::ctx().profile_count());
            SCROLL.store((scroll() - step).clamp(0, limit), Ordering::Relaxed);
            paint::invalidate(hwnd);
            LRESULT(0)
        }
        WM_KEYDOWN => {
            on_key(hwnd, VIRTUAL_KEY(wp.0 as u16));
            paint::invalidate(hwnd);
            LRESULT(0)
        }
        WM_DPICHANGED => {
            let dpi = (wp.0 & 0xFFFF) as u32;
            DPI.store(dpi.max(96), Ordering::Relaxed);
            fonts().0 = Some(theme::Fonts::new(dpi.max(96)));
            let suggested = lp.0 as *const RECT;
            if !suggested.is_null() {
                let area = *suggested;
                let _ = SetWindowPos(
                    hwnd,
                    HWND::default(),
                    area.left,
                    area.top,
                    area.right - area.left,
                    area.bottom - area.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
            clamp_scroll(hwnd);
            paint::invalidate(hwnd);
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = ShowWindow(hwnd, SW_HIDE);
            LRESULT(0)
        }
        WM_COMMAND => {
            on_command(hwnd, (wp.0 & 0xFFFF) as u16);
            LRESULT(0)
        }
        WM_SETTINGCHANGE => {
            let palette = theme::refresh();
            theme::apply_window_theme(hwnd, palette.dark);
            fonts().0 = Some(theme::Fonts::new(DPI.load(Ordering::Relaxed).max(96)));
            fit_window(hwnd, false);
            clamp_scroll(hwnd);
            paint::invalidate(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            remove_tray(hwnd);
            PostQuitMessage(0);
            LRESULT(0)
        }
        n if n == WM_APP_REFRESH => {
            let count = app::ctx().profile_count();
            if LAST_COUNT.load(Ordering::Relaxed) != count {
                fit_window(hwnd, false);
            }
            clamp_scroll(hwnd);
            paint::invalidate(hwnd);
            LRESULT(0)
        }
        n if n == WM_APP_TRAY => {
            on_tray(hwnd, lp);
            LRESULT(0)
        }
        // Explorer restarts after a crash or an update and forgets every tray
        // icon; this is the documented way to put ours back.
        n if Some(n) == TASKBAR_CREATED.get().copied() => {
            let icon = TRAY_ICON.load(Ordering::Relaxed);
            if icon != 0 {
                state().tray = false;
                add_tray(hwnd, HICON(icon as *mut c_void));
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

unsafe fn on_create(hwnd: HWND) {
    let dpi = GetDpiForWindow(hwnd).max(96);
    DPI.store(dpi, Ordering::Relaxed);
    fonts().0 = Some(theme::Fonts::new(dpi));
    let palette = theme::refresh();
    theme::apply_window_theme(hwnd, palette.dark);

    let window = WINDOW.get_or_init(|| Arc::new(AtomicIsize::new(0)));
    window.store(hwnd.0 as isize, Ordering::Relaxed);

    let registered = RegisterWindowMessageW(w!("TaskbarCreated"));
    let _ = TASKBAR_CREATED.set(registered);

    let icon = icon::app_icon();
    TRAY_ICON.store(icon.0 as isize, Ordering::Relaxed);
    if !icon.is_invalid() {
        SendMessageW(
            hwnd,
            WM_SETICON,
            WPARAM(ICON_BIG as usize),
            LPARAM(icon.0 as isize),
        );
        SendMessageW(
            hwnd,
            WM_SETICON,
            WPARAM(ICON_SMALL as usize),
            LPARAM(icon.0 as isize),
        );
    }
    add_tray(hwnd, icon);

    crate::autostart::refresh_path();
    let ctx = app::ctx();
    ctx.start();
    fit_window(hwnd, true);
    crate::watcher::spawn(ctx.clone(), window.clone());
}

unsafe fn add_tray(hwnd: HWND, icon: HICON) {
    let mut data = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_ID,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: WM_APP_TRAY,
        hIcon: icon,
        ..Default::default()
    };
    let tip = "LangCaret".encode_utf16().collect::<Vec<u16>>();
    data.szTip[..tip.len()].copy_from_slice(&tip);
    let _ = Shell_NotifyIconW(NIM_ADD, &data);
    state().tray = true;
}

unsafe fn remove_tray(hwnd: HWND) {
    let mut state = state();
    if !state.tray {
        return;
    }
    let data = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_ID,
        ..Default::default()
    };
    let _ = Shell_NotifyIconW(NIM_DELETE, &data);
    state.tray = false;
}

fn is_button(hit: Hit) -> bool {
    matches!(
        hit,
        Hit::Form(_) | Hit::Thickness(_) | Hit::Colour(_) | Hit::Start | Hit::Restore
    )
}

unsafe fn activate(hwnd: HWND, hit: Hit) {
    match hit {
        Hit::Form(index) => open_form(hwnd, index),
        Hit::Thickness(index) => open_thickness(hwnd, index),
        Hit::Colour(index) => open_colour(hwnd, index),
        Hit::Start => toggle_autostart(hwnd),
        Hit::Restore => restore(hwnd),
        Hit::Row(_) | Hit::None => {}
    }
}

unsafe fn rescan(hwnd: HWND) {
    let ctx = app::ctx();
    if let Err(error) = ctx.sync() {
        ctx.set_error(Some(error));
    } else {
        ctx.set_error(None);
        ctx.refresh_active();
    }
    if LAST_COUNT.load(Ordering::Relaxed) != ctx.profile_count() {
        fit_window(hwnd, false);
    }
    clamp_scroll(hwnd);
}

unsafe fn restore(hwnd: HWND) {
    app::ctx().restore_defaults();
    paint::invalidate(hwnd);
}

unsafe fn toggle_autostart(hwnd: HWND) {
    let ctx = app::ctx();
    let wanted = !ctx.settings().autostart;
    match ctx.set_autostart(wanted) {
        Ok(()) => ctx.set_error(None),
        Err(error) => ctx.set_error(Some(error)),
    }
    paint::invalidate(hwnd);
}

unsafe fn open_form(hwnd: HWND, index: usize) {
    let ctx = app::ctx();
    let Some(profile) = ctx.profiles().get(index).cloned() else {
        return;
    };
    let Some(anchor) = anchor_of(hwnd, Hit::Form(index)) else {
        return;
    };
    let choices = Caps::ALL
        .iter()
        .map(|caps| {
            let style = CursorStyle::new(profile.style.thickness, &profile.style.color, *caps);
            popup::Choice::cursor(style, caps.label(), profile.style.caps == *caps)
        })
        .collect();
    if let Some(choice) = popup::choose(hwnd, anchor, 2, choices) {
        let mut style = profile.style.clone();
        style.caps = Caps::ALL[choice];
        update_style(&profile.tag, &style);
    }
    let _ = SetFocus(hwnd);
}

unsafe fn open_thickness(hwnd: HWND, index: usize) {
    let ctx = app::ctx();
    let Some(profile) = ctx.profiles().get(index).cloned() else {
        return;
    };
    let Some(anchor) = anchor_of(hwnd, Hit::Thickness(index)) else {
        return;
    };
    let choices = THICKNESS_STEPS
        .iter()
        .map(|step| {
            let style = CursorStyle::new(*step, &profile.style.color, profile.style.caps);
            popup::Choice::cursor(
                style,
                format!("{step} px"),
                profile.style.thickness == *step,
            )
        })
        .collect();
    if let Some(choice) = popup::choose(hwnd, anchor, 3, choices) {
        let mut style = profile.style.clone();
        style.thickness = THICKNESS_STEPS[choice];
        update_style(&profile.tag, &style);
    }
    let _ = SetFocus(hwnd);
}

unsafe fn open_colour(hwnd: HWND, index: usize) {
    let ctx = app::ctx();
    let Some(profile) = ctx.profiles().get(index).cloned() else {
        return;
    };
    let (red, green, blue) = profile.style.rgb();
    let mut custom = [COLORREF(0); 16];
    let mut dialog = CHOOSECOLORW {
        lStructSize: size_of::<CHOOSECOLORW>() as u32,
        hwndOwner: hwnd,
        rgbResult: theme::rgb(red, green, blue),
        lpCustColors: custom.as_mut_ptr(),
        Flags: CC_FULLOPEN | CC_RGBINIT,
        ..Default::default()
    };
    if !ChooseColorW(&mut dialog).as_bool() {
        return;
    }
    let value = dialog.rgbResult.0;
    let style = CursorStyle::new(
        profile.style.thickness,
        &format!(
            "#{:02X}{:02X}{:02X}",
            value & 0xFF,
            (value >> 8) & 0xFF,
            (value >> 16) & 0xFF
        ),
        profile.style.caps,
    );
    update_style(&profile.tag, &style);
}

unsafe fn anchor_of(hwnd: HWND, hit: Hit) -> Option<RECT> {
    let area = layout::anchor(&current_layout(hwnd), hit)?;
    let mut top_left = POINT {
        x: area.left,
        y: area.top,
    };
    let mut bottom_right = POINT {
        x: area.right,
        y: area.bottom,
    };
    let _ = ClientToScreen(hwnd, &mut top_left);
    let _ = ClientToScreen(hwnd, &mut bottom_right);
    Some(RECT {
        left: top_left.x,
        top: top_left.y,
        right: bottom_right.x,
        bottom: bottom_right.y,
    })
}

fn update_style(tag: &str, style: &CursorStyle) {
    let ctx = app::ctx();
    if let Err(error) = ctx.set_style(tag, style) {
        ctx.set_error(Some(error));
    }
}

unsafe fn on_key(hwnd: HWND, key: VIRTUAL_KEY) {
    let layout = current_layout(hwnd);
    let order = layout::tab_order(&layout);
    let current = state().focus;

    match key {
        VK_TAB => {
            let next = match current.and_then(|focus| order.iter().position(|hit| *hit == focus)) {
                Some(position) => order[(position + 1) % order.len()],
                None => order[0],
            };
            set_focus(Some(next));
        }
        VK_DOWN | VK_UP => {
            let count = app::ctx().profile_count();
            if count == 0 {
                return;
            }
            let row = current_row(current).unwrap_or(0);
            let row = if key == VK_DOWN {
                (row + 1).min(count - 1)
            } else {
                row.saturating_sub(1)
            };
            set_focus(Some(Hit::Form(row)));
            reveal_row(hwnd, row);
        }
        VK_RETURN | VK_SPACE => {
            if let Some(focus) = current {
                activate(hwnd, focus);
            }
        }
        VK_F5 => rescan(hwnd),
        VK_ESCAPE => set_focus(None),
        _ => {}
    }
}

fn current_row(hit: Option<Hit>) -> Option<usize> {
    match hit? {
        Hit::Row(index) | Hit::Form(index) | Hit::Thickness(index) | Hit::Colour(index) => {
            Some(index)
        }
        _ => None,
    }
}

fn set_focus(target: Option<Hit>) {
    state().focus = target;
}

unsafe fn reveal_row(hwnd: HWND, row: usize) {
    let layout = current_layout(hwnd);
    let Some(view) = layout.rows.get(row) else {
        return;
    };
    let mut offset = scroll();
    if view.card.top < layout.list.top {
        offset -= layout.list.top - view.card.top;
    } else if view.card.bottom > layout.list.bottom {
        offset += view.card.bottom - layout.list.bottom;
    }
    let metrics = current_metrics();
    let limit = layout::max_scroll(
        {
            let mut client = RECT::default();
            let _ = GetClientRect(hwnd, &mut client);
            client
        },
        &metrics,
        factor(),
        app::ctx().profile_count(),
    );
    SCROLL.store(offset.clamp(0, limit), Ordering::Relaxed);
}

unsafe fn on_tray(hwnd: HWND, lp: LPARAM) {
    let event = (lp.0 & 0xFFFF) as u32;
    match event {
        e if e == windows::Win32::UI::WindowsAndMessaging::WM_LBUTTONUP
            || e == windows::Win32::UI::WindowsAndMessaging::WM_LBUTTONDBLCLK =>
        {
            show_window(hwnd);
        }
        e if e == windows::Win32::UI::WindowsAndMessaging::WM_RBUTTONUP => tray_menu(hwnd),
        _ => {}
    }
}

unsafe fn tray_menu(hwnd: HWND) {
    let Ok(menu) = CreatePopupMenu() else {
        return;
    };
    let _ = AppendMenuW(menu, MF_STRING, CMD_SHOW, w!("Show LangCaret"));
    let _ = AppendMenuW(menu, MF_STRING, CMD_RESCAN, w!("Rescan languages"));
    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
    let _ = AppendMenuW(menu, MF_STRING, CMD_RESTORE, w!("Restore Windows caret"));
    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
    let _ = AppendMenuW(menu, MF_STRING, CMD_QUIT, w!("Quit"));

    let mut position = POINT::default();
    let _ = GetCursorPos(&mut position);
    let _ = SetForegroundWindow(hwnd);
    let _ = TrackPopupMenu(menu, TPM_RIGHTBUTTON, position.x, position.y, 0, hwnd, None);
    let _ = DestroyMenu(menu);
    let _ = PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0));
}

unsafe fn show_window(hwnd: HWND) {
    let palette = theme::refresh();
    theme::apply_window_theme(hwnd, palette.dark);
    rescan(hwnd);
    let _ = ShowWindow(hwnd, SW_RESTORE);
    let _ = SetForegroundWindow(hwnd);
    paint::invalidate(hwnd);
}

unsafe fn on_command(hwnd: HWND, command: u16) {
    match command as usize {
        CMD_SHOW => show_window(hwnd),
        CMD_RESCAN => {
            rescan(hwnd);
            paint::invalidate(hwnd);
        }
        CMD_RESTORE => restore(hwnd),
        CMD_QUIT => quit(hwnd),
        _ => {}
    }
}

unsafe fn quit(hwnd: HWND) {
    app::ctx().restore_defaults();
    remove_tray(hwnd);
    let _ = DestroyWindow(hwnd);
}