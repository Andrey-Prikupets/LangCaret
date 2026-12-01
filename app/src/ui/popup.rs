use std::ffi::c_void;
use std::mem::size_of;

use langcaret_core::{render, CursorStyle};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, EndPaint, GetMonitorInfoW, MonitorFromRect, DT_CENTER, DT_END_ELLIPSIS,
    DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, MONITORINFO, MONITOR_DEFAULTTONEAREST, PAINTSTRUCT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, SetFocus, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VIRTUAL_KEY,
    VK_DOWN, VK_ESCAPE, VK_LEFT, VK_RETURN, VK_RIGHT, VK_SPACE, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect, GetMessageW,
    GetWindowLongPtrW, IsWindow, LoadCursorW, RegisterClassW, SetForegroundWindow,
    SetWindowLongPtrW, ShowWindow, TranslateMessage, CREATESTRUCTW, CS_DROPSHADOW, GWLP_USERDATA,
    HMENU, IDC_ARROW, MSG, SW_SHOWNA, WM_ERASEBKGND, WM_KEYDOWN, WM_KILLFOCUS, WM_LBUTTONDOWN,
    WM_MOUSEMOVE, WM_NCCREATE, WM_PAINT, WNDCLASSW, WS_EX_TOOLWINDOW, WS_POPUP,
};

/// Not exported by the 0.58 bindings; WM_MOUSELEAVE is the documented 0x02A3.
const WM_MOUSELEAVE: u32 = 0x02A3;

use super::theme::{self, card, fill, raster, rect, scale, text};
use crate::ui;

pub enum Preview {
    Cursor(CursorStyle),
}

pub struct Choice {
    preview: Preview,
    caption: String,
    selected: bool,
}

impl Choice {
    pub fn cursor(style: CursorStyle, caption: impl Into<String>, selected: bool) -> Choice {
        Choice {
            preview: Preview::Cursor(style),
            caption: caption.into(),
            selected,
        }
    }
}

struct State {
    choices: Vec<Choice>,
    columns: usize,
    cell: (i32, i32),
    pad: i32,
    hover: Option<usize>,
    result: Option<usize>,
    done: bool,
}

/// Clamps without panicking when the frame is wider than the work area.
fn clamp_between(value: i32, low: i32, high: i32) -> i32 {
    if high < low {
        low
    } else {
        value.clamp(low, high)
    }
}

fn cell_rect(state: &State, index: usize) -> RECT {
    let column = (index % state.columns) as i32;
    let row = (index / state.columns) as i32;
    RECT {
        left: state.pad + column * state.cell.0,
        top: state.pad + row * state.cell.1,
        right: state.pad + (column + 1) * state.cell.0,
        bottom: state.pad + (row + 1) * state.cell.1,
    }
}

fn cell_at(state: &State, x: i32, y: i32) -> Option<usize> {
    (0..state.choices.len()).find(|index| theme::contains(&cell_rect(state, *index), x, y))
}

pub unsafe fn register(instance: HINSTANCE) {
    let cursor = LoadCursorW(None, IDC_ARROW).unwrap_or_default();
    let class = WNDCLASSW {
        style: CS_DROPSHADOW,
        lpfnWndProc: Some(wndproc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: instance,
        hIcon: Default::default(),
        hCursor: cursor,
        hbrBackground: Default::default(),
        lpszMenuName: PCWSTR::null(),
        lpszClassName: w!("LangCaretPopup"),
    };
    RegisterClassW(&class);
}

/// Opens a small frame of previews under `anchor` (screen coordinates) and runs
/// it modally. Returns the chosen index, or None when dismissed.
pub unsafe fn choose(
    parent: HWND,
    anchor: RECT,
    columns: usize,
    choices: Vec<Choice>,
) -> Option<usize> {
    if choices.is_empty() {
        return None;
    }
    let factor = ui::factor();
    let pad = scale(8, factor);
    let cell = (scale(104, factor), scale(90, factor));
    let columns = columns.clamp(1, choices.len());
    let rows = choices.len().div_ceil(columns);
    let width = pad * 2 + columns as i32 * cell.0;
    let height = pad * 2 + rows as i32 * cell.1;

    let mut x = anchor.left + ((anchor.right - anchor.left) - width) / 2;
    let mut y = anchor.bottom + scale(4, factor);
    let monitor = MonitorFromRect(&anchor, MONITOR_DEFAULTTONEAREST);
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let work = if GetMonitorInfoW(monitor, &mut info).as_bool() {
        info.rcWork
    } else {
        RECT {
            left: 0,
            top: 0,
            right: scale(1920, factor),
            bottom: scale(1080, factor),
        }
    };
    if y + height > work.bottom {
        y = anchor.top - height - scale(4, factor);
    }
    let margin = scale(4, factor);
    x = clamp_between(x, work.left + margin, work.right - width - margin);
    y = clamp_between(y, work.top + margin, work.bottom - height - margin);

    let state = Box::into_raw(Box::new(State {
        choices,
        columns,
        cell,
        pad,
        hover: None,
        result: None,
        done: false,
    }));

    let module = GetModuleHandleW(None).unwrap_or_default();
    let hwnd = match CreateWindowExW(
        WS_EX_TOOLWINDOW,
        w!("LangCaretPopup"),
        w!(""),
        WS_POPUP,
        x,
        y,
        width,
        height,
        parent,
        HMENU::default(),
        HINSTANCE(module.0),
        Some(state as *const c_void),
    ) {
        Ok(hwnd) => hwnd,
        Err(_) => {
            drop(Box::from_raw(state));
            return None;
        }
    };

    let _ = ShowWindow(hwnd, SW_SHOWNA);
    let _ = SetForegroundWindow(hwnd);
    let _ = SetFocus(hwnd);
    // Capture keeps the frame reachable even when the foreground lock refuses
    // activation: the next click lands here, inside or outside, and closes it.
    SetCapture(hwnd);

    let mut message = MSG::default();
    loop {
        if (*state).done {
            break;
        }
        let got = GetMessageW(&mut message, None, 0, 0);
        if got.0 <= 0 {
            break;
        }
        let _ = TranslateMessage(&message);
        DispatchMessageW(&message);
    }

    let _ = ReleaseCapture();
    if IsWindow(hwnd).as_bool() {
        let _ = DestroyWindow(hwnd);
    }
    let state = Box::from_raw(state);
    state.result
}

unsafe fn finish(hwnd: HWND, state: *mut State) {
    if !state.is_null() && !(*state).done {
        (*state).done = true;
        let _ = DestroyWindow(hwnd);
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let state = || GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut State;

    match msg {
        WM_NCCREATE => {
            let create = lp.0 as *const CREATESTRUCTW;
            if !create.is_null() {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, (*create).lpCreateParams as isize);
            }
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_PAINT => {
            paint(hwnd, state());
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_MOUSEMOVE => {
            let pointer = state();
            if !pointer.is_null() {
                let (x, y) = point(lp);
                let hover = cell_at(&*pointer, x, y);
                if (*pointer).hover != hover {
                    (*pointer).hover = hover;
                    let _ = windows::Win32::Graphics::Gdi::InvalidateRect(hwnd, None, false);
                }
                let mut track = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                let _ = TrackMouseEvent(&mut track);
            }
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            let pointer = state();
            if !pointer.is_null() {
                (*pointer).hover = None;
                let _ = windows::Win32::Graphics::Gdi::InvalidateRect(hwnd, None, false);
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let pointer = state();
            if !pointer.is_null() {
                let (x, y) = point(lp);
                if let Some(index) = cell_at(&*pointer, x, y) {
                    (*pointer).result = Some(index);
                }
                finish(hwnd, pointer);
            }
            LRESULT(0)
        }
        WM_KILLFOCUS => {
            finish(hwnd, state());
            LRESULT(0)
        }
        WM_KEYDOWN => {
            let pointer = state();
            if !pointer.is_null() {
                on_key(hwnd, pointer, VIRTUAL_KEY(wp.0 as u16));
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

unsafe fn on_key(hwnd: HWND, state: *mut State, key: VIRTUAL_KEY) {
    let count = (*state).choices.len();
    if count == 0 {
        return;
    }
    let columns = (*state).columns.max(1);
    let current = (*state).hover.unwrap_or(0);
    let next = match key {
        VK_RIGHT => Some((current + 1) % count),
        VK_LEFT => Some((current + count - 1) % count),
        VK_DOWN => Some((current + columns).min(count - 1)),
        VK_UP => Some(current.saturating_sub(columns)),
        VK_RETURN | VK_SPACE => {
            (*state).result = Some(current);
            finish(hwnd, state);
            return;
        }
        VK_ESCAPE => {
            finish(hwnd, state);
            return;
        }
        _ => None,
    };
    if let Some(next) = next {
        (*state).hover = Some(next);
        let _ = windows::Win32::Graphics::Gdi::InvalidateRect(hwnd, None, false);
    }
}

unsafe fn paint(hwnd: HWND, state: *mut State) {
    let mut ps = PAINTSTRUCT::default();
    let hdc = BeginPaint(hwnd, &mut ps);
    let mut client = RECT::default();
    let _ = GetClientRect(hwnd, &mut client);

    let palette = theme::current();
    fill(hdc, &client, palette.card);
    theme::frame(hdc, &client, palette.border_strong);

    if !state.is_null() {
        let guard = ui::fonts();
        if let Some(fonts) = guard.as_ref() {
            let factor = ui::factor();
            for (index, choice) in (*state).choices.iter().enumerate() {
                let area = cell_rect(&*state, index);
                let inset = rect(
                    area.left + scale(4, factor),
                    area.top + scale(4, factor),
                    area.right - area.left - scale(8, factor),
                    area.bottom - area.top - scale(8, factor),
                );
                let cell_bg = if choice.selected {
                    card(
                        hdc,
                        &inset,
                        scale(8, factor),
                        palette.accent_soft,
                        palette.accent,
                    );
                    palette.accent_soft
                } else if (*state).hover == Some(index) {
                    card(hdc, &inset, scale(8, factor), palette.hover, palette.border);
                    palette.hover
                } else {
                    palette.card
                };

                let preview = rect(
                    inset.left + (inset.right - inset.left - scale(36, factor)) / 2,
                    inset.top + scale(8, factor),
                    scale(36, factor),
                    scale(36, factor),
                );
                match &choice.preview {
                    Preview::Cursor(style) => {
                        raster(hdc, &render(style), preview, theme::color_of(style), cell_bg);
                    }
                }

                let caption = RECT {
                    left: inset.left,
                    top: inset.bottom - scale(24, factor),
                    right: inset.right,
                    bottom: inset.bottom - scale(2, factor),
                };
                text(
                    hdc,
                    &choice.caption,
                    caption,
                    fonts.small,
                    palette.muted,
                    DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS,
                );
            }
        }
    }

    let _ = EndPaint(hwnd, &ps);
}

fn point(lp: LPARAM) -> (i32, i32) {
    let x = (lp.0 & 0xFFFF) as u16 as i16 as i32;
    let y = ((lp.0 >> 16) & 0xFFFF) as u16 as i16 as i32;
    (x, y)
}
