use std::ffi::c_void;
use std::mem::size_of;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::Mutex;

use langcaret_core::HaloRadius;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GdiFlush, GetDC, ReleaseDC,
    SelectObject, AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION,
    DIB_RGB_COLORS, DT_CENTER, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, HGDIOBJ,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, RegisterClassW, SetWindowPos, ShowWindow, UpdateLayeredWindow,
    HICON, HMENU, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SW_HIDE,
    ULW_ALPHA, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_EX_TRANSPARENT, WS_POPUP,
};

use super::theme::{self, scale, text};
use crate::engine::IndicatorAnchor;
use crate::ui;

#[derive(Clone, PartialEq, Eq)]
pub enum OverlaySpec {
    Hidden,
    Caret {
        x: i32,
        y: i32,
        radius: HaloRadius,
        color: (u8, u8, u8),
    },
    TitlePill {
        bounds: RECT,
        tag: String,
        color: (u8, u8, u8),
        dark: bool,
    },
}

static OVERLAY_HWND: AtomicIsize = AtomicIsize::new(0);
static WANTED: Mutex<OverlaySpec> = Mutex::new(OverlaySpec::Hidden);

pub fn is_overlay_hwnd(hwnd: isize) -> bool {
    let overlay = OVERLAY_HWND.load(Ordering::Relaxed);
    overlay != 0 && overlay == hwnd
}

pub fn set_spec(spec: OverlaySpec) -> bool {
    let mut guard = WANTED.lock().unwrap_or_else(|e| e.into_inner());
    if *guard == spec {
        return false;
    }
    *guard = spec;
    true
}

pub unsafe fn register(instance: HINSTANCE) {
    let class = WNDCLASSW {
        lpfnWndProc: Some(wndproc),
        hInstance: instance,
        hIcon: HICON::default(),
        lpszMenuName: PCWSTR::null(),
        lpszClassName: w!("LangCaretOverlay"),
        ..Default::default()
    };
    RegisterClassW(&class);
}

pub unsafe fn create(instance: HINSTANCE) {
    let ex_style = WS_EX_LAYERED
        | WS_EX_TRANSPARENT
        | WS_EX_TOPMOST
        | WS_EX_TOOLWINDOW
        | WS_EX_NOACTIVATE;
    if let Ok(hwnd) = CreateWindowExW(
        ex_style,
        w!("LangCaretOverlay"),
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
        OVERLAY_HWND.store(hwnd.0 as isize, Ordering::Relaxed);
    }
}

pub unsafe fn apply() {
    let raw = OVERLAY_HWND.load(Ordering::Relaxed);
    if raw == 0 {
        return;
    }
    let hwnd = HWND(raw as *mut c_void);
    let spec = WANTED.lock().unwrap_or_else(|e| e.into_inner()).clone();
    match spec {
        OverlaySpec::Hidden => {
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
        OverlaySpec::Caret {
            x,
            y,
            radius,
            color,
        } => {
            draw_caret_halo(hwnd, x, y, radius, color);
        }
        OverlaySpec::TitlePill {
            bounds,
            tag,
            color,
            dark,
        } => {
            draw_title_pill(hwnd, bounds, &tag, color, dark);
        }
    }
}

unsafe fn draw_caret_halo(
    hwnd: HWND,
    cx: i32,
    cy: i32,
    radius: HaloRadius,
    (r, g, b): (u8, u8, u8),
) {
    let radius_px = scale(radius.px(), ui::factor()).max(8);
    let diameter = radius_px * 2 + 2;
    let Some((mem_dc, hbm, old_bm, bits)) = create_argb_dib(diameter, diameter) else {
        return;
    };

    let center = (diameter as f32 - 1.0) / 2.0;
    let max_r = radius_px as f32;
    let pixels = std::slice::from_raw_parts_mut(bits as *mut u32, (diameter * diameter) as usize);

    for py in 0..diameter {
        for px in 0..diameter {
            let dx = px as f32 - center;
            let dy = py as f32 - center;
            let dist = (dx * dx + dy * dy).sqrt() / max_r;
            let pixel = if dist < 1.0 {
                let t = 1.0 - dist;
                let smooth = t * t * (3.0 - 2.0 * t);
                let alpha = (smooth * 115.0).round().clamp(0.0, 255.0) as u32;
                let pr = (r as u32 * alpha) / 255;
                let pg = (g as u32 * alpha) / 255;
                let pb = (b as u32 * alpha) / 255;
                (alpha << 24) | (pr << 16) | (pg << 8) | pb
            } else {
                0
            };
            pixels[(py * diameter + px) as usize] = pixel;
        }
    }

    present_layered(hwnd, cx - diameter / 2, cy - diameter / 2, diameter, diameter, mem_dc, 255);
    cleanup_dib(mem_dc, hbm, old_bm);
}

unsafe fn draw_title_pill(
    hwnd: HWND,
    bounds: RECT,
    tag: &str,
    (r, g, b): (u8, u8, u8),
    dark: bool,
) {
    let factor = ui::factor();
    let label = tag.to_ascii_uppercase();
    let guard = ui::fonts();
    let Some(fonts) = guard.as_ref() else {
        return;
    };
    let (text_w, text_h) = theme::measure_text(&label, fonts.mono);
    let dot_r = scale(4, factor).max(3);
    let pad_x = scale(9, factor);
    let gap = scale(6, factor);
    let pill_w = (pad_x * 2 + dot_r * 2 + gap + text_w).max(scale(48, factor));
    let pill_h = (text_h + scale(8, factor)).max(scale(22, factor));

    let win_w = bounds.right - bounds.left;
    if win_w < pill_w + scale(12, factor) {
        let _ = ShowWindow(hwnd, SW_HIDE);
        return;
    }

    let x = bounds.left + (win_w - pill_w) / 2;
    let y = bounds.top + scale(5, factor);

    let Some((mem_dc, hbm, old_bm, bits)) = create_argb_dib(pill_w, pill_h) else {
        return;
    };

    let bg = if dark {
        (0x2B_u8, 0x2B_u8, 0x2B_u8)
    } else {
        (0xFF_u8, 0xFF_u8, 0xFF_u8)
    };
    let border = if dark {
        (0x52_u8, 0x52_u8, 0x52_u8)
    } else {
        (0xC5_u8, 0xCE_u8, 0xDB_u8)
    };
    let ink = if dark {
        theme::rgb(0xFF, 0xFF, 0xFF)
    } else {
        theme::rgb(0x10, 0x18, 0x22)
    };

    let pixels = std::slice::from_raw_parts_mut(bits as *mut u32, (pill_w * pill_h) as usize);
    let radius = (pill_h as f32) / 2.0;
    let dot_cx = (pad_x + dot_r) as f32;
    let dot_cy = (pill_h as f32 - 1.0) / 2.0;

    for py in 0..pill_h {
        for px in 0..pill_w {
            let sdf = rounded_rect_sdf(px as f32 + 0.5, py as f32 + 0.5, pill_w as f32, pill_h as f32, radius);
            if sdf <= 0.0 {
                let is_border = sdf > -1.2;
                let (mut cr, mut cg, mut cb) = if is_border { border } else { bg };
                let dx = px as f32 + 0.5 - dot_cx;
                let dy = py as f32 + 0.5 - dot_cy;
                if (dx * dx + dy * dy).sqrt() <= dot_r as f32 {
                    cr = r;
                    cg = g;
                    cb = b;
                }
                pixels[(py * pill_w + px) as usize] =
                    (0xFF_u32 << 24) | ((cr as u32) << 16) | ((cg as u32) << 8) | cb as u32;
            } else {
                pixels[(py * pill_w + px) as usize] = 0;
            }
        }
    }

    let text_rect = RECT {
        left: pad_x + dot_r * 2 + gap,
        top: 0,
        right: pill_w - pad_x + scale(2, factor),
        bottom: pill_h,
    };
    text(
        mem_dc,
        &label,
        text_rect,
        fonts.mono,
        ink,
        DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX,
    );
    let _ = GdiFlush();

    // Ensure text pixels inside the pill keep alpha = 255 after GDI DrawTextW.
    for py in 0..pill_h {
        for px in text_rect.left.max(0)..text_rect.right.min(pill_w) {
            let p = &mut pixels[(py * pill_w + px) as usize];
            if (*p & 0x00FF_FFFF) != 0 || (*p >> 24) != 0 {
                *p |= 0xFF00_0000;
            }
        }
    }

    present_layered(hwnd, x, y, pill_w, pill_h, mem_dc, 235);
    cleanup_dib(mem_dc, hbm, old_bm);
}

fn rounded_rect_sdf(x: f32, y: f32, w: f32, h: f32, r: f32) -> f32 {
    let cx = w / 2.0;
    let cy = h / 2.0;
    let qx = (x - cx).abs() - (cx - r);
    let qy = (y - cy).abs() - (cy - r);
    let out = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    let inside = qx.max(qy).min(0.0);
    out + inside - r
}

unsafe fn create_argb_dib(
    width: i32,
    height: i32,
) -> Option<(
    windows::Win32::Graphics::Gdi::HDC,
    windows::Win32::Graphics::Gdi::HBITMAP,
    HGDIOBJ,
    *mut c_void,
)> {
    let screen = GetDC(None);
    let mem_dc = CreateCompatibleDC(screen);
    let _ = ReleaseDC(None, screen);
    if mem_dc.is_invalid() {
        return None;
    }

    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height, // top-down
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };

    let mut bits: *mut c_void = null_mut();
    let Ok(hbm) = CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0) else {
        let _ = DeleteDC(mem_dc);
        return None;
    };
    if hbm.is_invalid() || bits.is_null() {
        let _ = DeleteDC(mem_dc);
        return None;
    }
    let old_bm = SelectObject(mem_dc, HGDIOBJ(hbm.0));
    Some((mem_dc, hbm, old_bm, bits))
}

unsafe fn present_layered(
    hwnd: HWND,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    mem_dc: windows::Win32::Graphics::Gdi::HDC,
    const_alpha: u8,
) {
    let dst = POINT { x, y };
    let size = SIZE {
        cx: width,
        cy: height,
    };
    let src = POINT { x: 0, y: 0 };
    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        BlendFlags: 0,
        SourceConstantAlpha: const_alpha,
        AlphaFormat: AC_SRC_ALPHA as u8,
    };
    let _ = UpdateLayeredWindow(
        hwnd,
        None,
        Some(&dst),
        Some(&size),
        mem_dc,
        Some(&src),
        COLORREF(0),
        Some(&blend),
        ULW_ALPHA,
    );
    let _ = SetWindowPos(
        hwnd,
        HWND_TOPMOST,
        0,
        0,
        0,
        0,
        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
    );
}

unsafe fn cleanup_dib(
    mem_dc: windows::Win32::Graphics::Gdi::HDC,
    hbm: windows::Win32::Graphics::Gdi::HBITMAP,
    old_bm: HGDIOBJ,
) {
    SelectObject(mem_dc, old_bm);
    let _ = DeleteObject(HGDIOBJ(hbm.0));
    let _ = DeleteDC(mem_dc);
}

pub fn spec_from(
    anchor: Option<IndicatorAnchor>,
    tag: Option<&str>,
    style: Option<&langcaret_core::CursorStyle>,
    dark: bool,
    title_pill_enabled: bool,
) -> OverlaySpec {
    let (Some(anchor), Some(tag), Some(style)) = (anchor, tag, style) else {
        return OverlaySpec::Hidden;
    };
    let color = style.rgb();
    match anchor {
        IndicatorAnchor::Caret { x, y } => OverlaySpec::Caret {
            x,
            y,
            radius: style.radius,
            color,
        },
        IndicatorAnchor::TitleBar(bounds) => {
            if title_pill_enabled {
                OverlaySpec::TitlePill {
                    bounds,
                    tag: tag.to_string(),
                    color,
                    dark,
                }
            } else {
                OverlaySpec::Hidden
            }
        }
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    DefWindowProcW(hwnd, msg, wp, lp)
}
