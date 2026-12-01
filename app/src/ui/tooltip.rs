use std::ffi::c_void;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::Mutex;

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, EndPaint, GetMonitorInfoW, MonitorFromRect, DT_CENTER, DT_NOPREFIX, DT_SINGLELINE,
    DT_VCENTER, MONITORINFO, MONITOR_DEFAULTTONEAREST, PAINTSTRUCT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GetClientRect, RegisterClassW, SetWindowPos, ShowWindow,
    HICON, HMENU, HWND_TOPMOST, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE, WNDCLASSW,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

use super::theme::{self, fill, scale, text};
use crate::ui;

static TOOLTIP_HWND: AtomicIsize = AtomicIsize::new(0);
static CAPTION: Mutex<String> = Mutex::new(String::new());

pub unsafe fn register(instance: HINSTANCE) {
    let class = WNDCLASSW {
        lpfnWndProc: Some(wndproc),
        hInstance: instance,
        hIcon: HICON::default(),
        lpszMenuName: PCWSTR::null(),
        lpszClassName: w!("LangCaretTooltip"),
        ..Default::default()
    };
    RegisterClassW(&class);
}

pub unsafe fn create(instance: HINSTANCE) {
    let ex_style = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT;
    if let Ok(hwnd) = CreateWindowExW(
        ex_style,
        w!("LangCaretTooltip"),
        w!(""),
        WS_POPUP,
        0,
        0,
        1,
        1,
        HWND::default(),
        HMENU::default(),
        instance,
        None,
    ) {
        TOOLTIP_HWND.store(hwnd.0 as isize, Ordering::Relaxed);
    }
}

pub unsafe fn show(anchor: RECT, label: &str) {
    let raw = TOOLTIP_HWND.load(Ordering::Relaxed);
    if raw == 0 || label.is_empty() {
        return;
    }
    let hwnd = HWND(raw as *mut c_void);
    let factor = ui::factor();
    let (text_w, text_h) = {
        let guard = ui::fonts();
        let Some(fonts) = guard.as_ref() else {
            return;
        };
        theme::measure_text(label, fonts.small)
    };
    let width = text_w + scale(14, factor);
    let height = text_h + scale(8, factor);
    let mut x = anchor.left + (anchor.right - anchor.left - width) / 2;
    let gap = scale(4, factor);
    let mut y = anchor.top - height - gap;

    let monitor = MonitorFromRect(&anchor, MONITOR_DEFAULTTONEAREST);
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if GetMonitorInfoW(monitor, &mut info).as_bool() {
        let work = info.rcWork;
        if y < work.top {
            y = anchor.bottom + gap;
        }
        x = x.clamp(work.left, (work.right - width).max(work.left));
        y = y.clamp(work.top, (work.bottom - height).max(work.top));
    } else if y < 0 {
        y = anchor.bottom + gap;
    }

    *CAPTION.lock().unwrap_or_else(|e| e.into_inner()) = label.to_string();
    let _ = SetWindowPos(
        hwnd,
        HWND_TOPMOST,
        x,
        y,
        width,
        height,
        SWP_NOACTIVATE | SWP_SHOWWINDOW,
    );
    let _ = windows::Win32::Graphics::Gdi::InvalidateRect(hwnd, None, false);
}

pub unsafe fn hide() {
    let raw = TOOLTIP_HWND.load(Ordering::Relaxed);
    if raw != 0 {
        let _ = ShowWindow(HWND(raw as *mut c_void), SW_HIDE);
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        windows::Win32::UI::WindowsAndMessaging::WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            let mut client = RECT::default();
            let _ = GetClientRect(hwnd, &mut client);
            let palette = theme::current();
            fill(hdc, &client, palette.card);
            theme::frame(hdc, &client, palette.border_strong);
            let label = CAPTION.lock().unwrap_or_else(|e| e.into_inner()).clone();
            let guard = ui::fonts();
            if let Some(fonts) = guard.as_ref() {
                text(
                    hdc,
                    &label,
                    client,
                    fonts.small,
                    palette.body,
                    DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX,
                );
            }
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        windows::Win32::UI::WindowsAndMessaging::WM_ERASEBKGND => LRESULT(1),
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
