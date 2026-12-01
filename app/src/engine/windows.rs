use std::ffi::c_void;
use std::mem::size_of;
use std::ptr::null_mut;

use langcaret_core::DetectedLanguage;
use windows::core::{s, w};
use windows::Win32::Foundation::{FreeLibrary, HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    ClientToScreen, GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, SAFEARRAY,
};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::System::Ole::{
    SafeArrayAccessData, SafeArrayDestroy, SafeArrayGetDim, SafeArrayGetLBound,
    SafeArrayGetUBound, SafeArrayUnaccessData,
};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationTextPattern, IUIAutomationTextPattern2,
    IUIAutomationTextRange, UIA_TextPattern2Id, UIA_TextPatternId,
};
use windows::Win32::UI::Input::KeyboardAndMouse::GetKeyboardLayout;
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetGUIThreadInfo, GetWindowRect, GetWindowThreadProcessId, IsIconic,
    GUITHREADINFO,
};
use winreg::enums::{HKEY_CURRENT_USER, KEY_READ};
use winreg::types::FromRegValue;
use winreg::RegKey;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IndicatorAnchor {
    Caret { x: i32, y: i32 },
    TitleBar(RECT),
}

/// HKCU\Keyboard Layout\Preload holds one value per enabled input language,
/// numbered in Windows' own order (1 is the default at sign-in).
fn preload_values() -> Vec<String> {
    let Ok(key) = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(r"Keyboard Layout\Preload", KEY_READ)
    else {
        return Vec::new();
    };
    let mut entries: Vec<(u32, String)> = key
        .enum_values()
        .filter_map(|value| {
            let (name, data) = value.ok()?;
            let index = name.parse::<u32>().ok()?;
            let raw = String::from_reg_value(&data).ok()?;
            Some((index, raw))
        })
        .collect();
    entries.sort_by_key(|entry| entry.0);
    entries.into_iter().map(|(_, raw)| raw).collect()
}

pub fn enabled_languages() -> Result<Vec<DetectedLanguage>, String> {
    let values = preload_values();
    let languages = langcaret_core::detect_from_preload(&values);
    if languages.is_empty() {
        Err("Windows reported no keyboard layouts in HKCU\\Keyboard Layout\\Preload".to_string())
    } else {
        Ok(languages)
    }
}

/// The layout of the focused control/window, which is what Windows switches on Win+Space.
pub fn active_language() -> Option<String> {
    unsafe {
        let mut gui = GUITHREADINFO {
            cbSize: size_of::<GUITHREADINFO>() as u32,
            ..Default::default()
        };
        let has_gui = GetGUIThreadInfo(0, &mut gui).is_ok();
        let candidates = [
            if has_gui { gui.hwndCaret } else { HWND::default() },
            if has_gui { gui.hwndFocus } else { HWND::default() },
            GetForegroundWindow(),
        ];
        for target in candidates {
            if target.0.is_null() {
                continue;
            }
            let thread = GetWindowThreadProcessId(target, None);
            let layout = GetKeyboardLayout(thread);
            let langid = (layout.0 as usize as u32) & 0xFFFF;
            if langid != 0 {
                if let Some(language) = langcaret_core::describe_layout(&format!("{langid:08x}")) {
                    return Some(language.tag);
                }
            }
        }
        None
    }
}

pub struct CaretTracker {
    uia: Option<IUIAutomation>,
}

impl CaretTracker {
    pub fn new() -> Self {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let uia = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok();
            Self { uia }
        }
    }

    /// Returns the active caret screen coordinates if available (via Win32
    /// `GetGUIThreadInfo` or UI Automation `TextPattern`), otherwise the
    /// foreground window's title-bar bounds for the fallback pill.
    pub fn locate(&self, own_hwnd: isize) -> Option<IndicatorAnchor> {
        unsafe {
            let foreground = GetForegroundWindow();
            if foreground.0.is_null()
                || foreground.0 as isize == own_hwnd
                || IsIconic(foreground).as_bool()
            {
                return None;
            }
            let mut fg_pid: u32 = 0;
            GetWindowThreadProcessId(foreground, Some(&mut fg_pid));
            if fg_pid == GetCurrentProcessId() {
                return None;
            }

            let bounds = window_bounds(foreground)?;
            if is_fullscreen(foreground, &bounds) {
                return None;
            }

            if let Some((x, y)) = win32_caret() {
                return Some(IndicatorAnchor::Caret { x, y });
            }

            if let Some((x, y)) = self.uia_caret() {
                return Some(IndicatorAnchor::Caret { x, y });
            }

            Some(IndicatorAnchor::TitleBar(bounds))
        }
    }

    unsafe fn uia_caret(&self) -> Option<(i32, i32)> {
        let uia = self.uia.as_ref()?;
        let element = uia.GetFocusedElement().ok()?;

        if let Ok(pattern2) = element.GetCurrentPatternAs::<IUIAutomationTextPattern2>(UIA_TextPattern2Id) {
            let mut active = windows::Win32::Foundation::BOOL(0);
            if let Ok(range) = pattern2.GetCaretRange(&mut active) {
                if let Some([left, top, width, height]) = first_bounding_rect(&range) {
                    if is_caret_rect(left, top, width, height) {
                        return Some((
                            (left + width / 2.0).round() as i32,
                            (top + height / 2.0).round() as i32,
                        ));
                    }
                }
            }
        }

        if let Ok(pattern) = element.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId) {
            if let Ok(selection) = pattern.GetSelection() {
                if selection.Length().unwrap_or(0) > 0 {
                    if let Ok(range) = selection.GetElement(0) {
                        if let Some([left, top, width, height]) = first_bounding_rect(&range) {
                            if is_caret_rect(left, top, width, height) {
                                return Some((
                                    (left + width / 2.0).round() as i32,
                                    (top + height / 2.0).round() as i32,
                                ));
                            }
                        }
                    }
                }
            }
        }

        None
    }
}

fn is_caret_rect(left: f64, top: f64, width: f64, height: f64) -> bool {
    width >= 0.0
        && width <= 8.0
        && height > 0.0
        && height <= 200.0
        && (left != 0.0 || top != 0.0)
}

unsafe fn win32_caret() -> Option<(i32, i32)> {
    let mut gui = GUITHREADINFO {
        cbSize: size_of::<GUITHREADINFO>() as u32,
        ..Default::default()
    };
    if GetGUIThreadInfo(0, &mut gui).is_err() || gui.hwndCaret.0.is_null() {
        return None;
    }
    if gui.rcCaret.right <= gui.rcCaret.left && gui.rcCaret.bottom <= gui.rcCaret.top {
        return None;
    }
    let mut top_left = POINT {
        x: gui.rcCaret.left,
        y: gui.rcCaret.top,
    };
    let mut bottom_right = POINT {
        x: gui.rcCaret.right,
        y: gui.rcCaret.bottom,
    };
    if !ClientToScreen(gui.hwndCaret, &mut top_left).as_bool()
        || !ClientToScreen(gui.hwndCaret, &mut bottom_right).as_bool()
    {
        return None;
    }
    Some((
        (top_left.x + bottom_right.x) / 2,
        (top_left.y + bottom_right.y) / 2,
    ))
}

unsafe fn first_bounding_rect(range: &IUIAutomationTextRange) -> Option<[f64; 4]> {
    let array: *mut SAFEARRAY = range.GetBoundingRectangles().ok()?;
    if array.is_null() {
        return None;
    }

    struct SafeArrayGuard(*mut SAFEARRAY);
    impl Drop for SafeArrayGuard {
        fn drop(&mut self) {
            unsafe {
                let _ = SafeArrayDestroy(self.0);
            }
        }
    }
    let _guard = SafeArrayGuard(array);

    if SafeArrayGetDim(array) != 1 {
        return None;
    }
    let lower = SafeArrayGetLBound(array, 1).ok()?;
    let upper = SafeArrayGetUBound(array, 1).ok()?;
    if upper < lower {
        return None;
    }
    let count = (upper - lower + 1) as usize;
    if count < 4 {
        return None;
    }

    let mut data: *mut c_void = null_mut();
    SafeArrayAccessData(array, &mut data).ok()?;
    let result = if data.is_null() {
        None
    } else {
        let slice = std::slice::from_raw_parts(data as *const f64, count);
        let rect = [slice[0], slice[1], slice[2], slice[3]];
        if rect[2] >= 0.0 && rect[3] > 0.0 {
            Some(rect)
        } else {
            None
        }
    };
    let _ = SafeArrayUnaccessData(array);
    result
}

unsafe fn window_bounds(hwnd: HWND) -> Option<RECT> {
    type DwmGetWindowAttributeFn =
        unsafe extern "system" fn(HWND, u32, *mut c_void, u32) -> i32;

    if let Ok(module) = LoadLibraryW(w!("dwmapi.dll")) {
        let mut rect = RECT::default();
        let ok = if let Some(proc) = GetProcAddress(module, s!("DwmGetWindowAttribute")) {
            let get_attr: DwmGetWindowAttributeFn = std::mem::transmute(proc);
            // DWMWA_EXTENDED_FRAME_BOUNDS = 9
            get_attr(
                hwnd,
                9,
                &mut rect as *mut RECT as *mut c_void,
                size_of::<RECT>() as u32,
            ) >= 0
        } else {
            false
        };
        let _ = FreeLibrary(module);
        if ok && rect.right > rect.left && rect.bottom > rect.top {
            return Some(rect);
        }
    }

    let mut rect = RECT::default();
    if GetWindowRect(hwnd, &mut rect).is_ok() && rect.right > rect.left && rect.bottom > rect.top {
        Some(rect)
    } else {
        None
    }
}

unsafe fn is_fullscreen(hwnd: HWND, rect: &RECT) -> bool {
    let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if !GetMonitorInfoW(monitor, &mut info).as_bool() {
        return false;
    }
    rect.left <= info.rcMonitor.left
        && rect.top <= info.rcMonitor.top
        && rect.right >= info.rcMonitor.right
        && rect.bottom >= info.rcMonitor.bottom
}
