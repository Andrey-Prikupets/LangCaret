use std::ffi::c_void;
use std::sync::Mutex;

use langcaret_core::{CursorStyle, Raster};
use windows::core::{s, w, PCWSTR};
use windows::Win32::Foundation::{FreeLibrary, COLORREF, HWND, POINT, RECT, SIZE};
use windows::Win32::Graphics::Gdi::{
    CreateFontW, CreatePen, CreateSolidBrush, DeleteObject, DrawTextW, FillRect, GetDC,
    GetStockObject, GetTextExtentPoint32W, Polygon, ReleaseDC, RoundRect, SelectObject, SetBkMode,
    SetStretchBltMode, SetTextColor, StretchDIBits, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    DIB_RGB_COLORS, DRAW_TEXT_FORMAT, HALFTONE, HDC, HFONT, HGDIOBJ, NULL_BRUSH, PS_SOLID, SRCCOPY,
    TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use winreg::enums::{HKEY_CURRENT_USER, KEY_READ};
use winreg::RegKey;

/// The 0.58 bindings omit DT_UNDERLINE; the value is the documented 0x1000.
pub const DT_UNDERLINE: DRAW_TEXT_FORMAT = DRAW_TEXT_FORMAT(0x1000);

pub const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF(r as u32 | (g as u32) << 8 | (b as u32) << 16)
}

#[derive(Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub bg: COLORREF,
    pub card: COLORREF,
    pub border: COLORREF,
    pub border_strong: COLORREF,
    pub ink: COLORREF,
    pub body: COLORREF,
    pub muted: COLORREF,
    pub accent: COLORREF,
    pub accent_soft: COLORREF,
    pub hover: COLORREF,
    pub star: COLORREF,
    pub danger: COLORREF,
    pub specimen: COLORREF,
    pub check: COLORREF,
}

const DEFAULT_ACCENT: COLORREF = rgb(0x2F, 0x6F, 0xED);

impl Palette {
    const fn light(accent: COLORREF) -> Self {
        let card = rgb(0xFF, 0xFF, 0xFF);
        Self {
            dark: false,
            bg: rgb(0xF3, 0xF3, 0xF3),
            card,
            border: rgb(0xE2, 0xE6, 0xED),
            border_strong: rgb(0xC5, 0xCE, 0xDB),
            ink: rgb(0x10, 0x18, 0x22),
            body: rgb(0x1B, 0x24, 0x30),
            muted: rgb(0x5A, 0x66, 0x75),
            accent,
            accent_soft: blend(accent, card, 15),
            hover: rgb(0xF0, 0xF3, 0xF8),
            star: rgb(0xB8, 0x78, 0x00),
            danger: rgb(0xB4, 0x23, 0x18),
            specimen: rgb(0xEE, 0xF1, 0xF6),
            check: contrast_ink(accent),
        }
    }

    const fn dark(accent: COLORREF) -> Self {
        let card = rgb(0x2B, 0x2B, 0x2B);
        Self {
            dark: true,
            bg: rgb(0x20, 0x20, 0x20),
            card,
            border: rgb(0x38, 0x38, 0x38),
            border_strong: rgb(0x4D, 0x4D, 0x4D),
            ink: rgb(0xFF, 0xFF, 0xFF),
            body: rgb(0xE6, 0xE6, 0xE6),
            muted: rgb(0xA6, 0xA6, 0xA6),
            accent,
            accent_soft: blend(accent, card, 25),
            hover: rgb(0x35, 0x35, 0x35),
            star: rgb(0xF5, 0xB8, 0x2E),
            danger: rgb(0xFF, 0x7A, 0x70),
            specimen: rgb(0x1E, 0x1E, 0x1E),
            check: contrast_ink(accent),
        }
    }
}

const fn channel_r(c: COLORREF) -> u8 {
    (c.0 & 0xFF) as u8
}
const fn channel_g(c: COLORREF) -> u8 {
    ((c.0 >> 8) & 0xFF) as u8
}
const fn channel_b(c: COLORREF) -> u8 {
    ((c.0 >> 16) & 0xFF) as u8
}

const fn blend(fg: COLORREF, bg: COLORREF, fg_pct: u32) -> COLORREF {
    let bg_pct = 100 - fg_pct;
    let r = (channel_r(fg) as u32 * fg_pct + channel_r(bg) as u32 * bg_pct) / 100;
    let g = (channel_g(fg) as u32 * fg_pct + channel_g(bg) as u32 * bg_pct) / 100;
    let b = (channel_b(fg) as u32 * fg_pct + channel_b(bg) as u32 * bg_pct) / 100;
    rgb(r as u8, g as u8, b as u8)
}

const fn contrast_ink(bg: COLORREF) -> COLORREF {
    let luma = channel_r(bg) as u32 * 299 + channel_g(bg) as u32 * 587 + channel_b(bg) as u32 * 114;
    if luma >= 150_000 {
        rgb(0x10, 0x18, 0x22)
    } else {
        rgb(0xFF, 0xFF, 0xFF)
    }
}

static PALETTE: Mutex<Palette> = Mutex::new(Palette::light(DEFAULT_ACCENT));

fn read_windows_palette() -> Palette {
    let dark = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(
            r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
            KEY_READ,
        )
        .and_then(|key| key.get_value::<u32, _>("AppsUseLightTheme"))
        .map(|value| value == 0)
        .unwrap_or(false);

    let accent = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(r"Software\Microsoft\Windows\DWM", KEY_READ)
        .and_then(|key| key.get_value::<u32, _>("AccentColor"))
        .map(|abgr| COLORREF(abgr & 0x00FF_FFFF))
        .unwrap_or(DEFAULT_ACCENT);

    if dark {
        Palette::dark(accent)
    } else {
        Palette::light(accent)
    }
}

pub fn refresh() -> Palette {
    let next = read_windows_palette();
    *PALETTE.lock().unwrap_or_else(|e| e.into_inner()) = next;
    next
}

pub fn current() -> Palette {
    *PALETTE.lock().unwrap_or_else(|e| e.into_inner())
}

pub unsafe fn apply_window_theme(hwnd: HWND, dark: bool) {
    type DwmSetWindowAttributeFn =
        unsafe extern "system" fn(HWND, u32, *const c_void, u32) -> i32;

    let Ok(module) = LoadLibraryW(w!("dwmapi.dll")) else {
        return;
    };
    if let Some(proc) = GetProcAddress(module, s!("DwmSetWindowAttribute")) {
        let set_attr: DwmSetWindowAttributeFn = std::mem::transmute(proc);
        let enabled: i32 = if dark { 1 } else { 0 };
        let size = std::mem::size_of::<i32>() as u32;
        let hr = set_attr(hwnd, 20, &enabled as *const i32 as *const c_void, size);
        if hr < 0 {
            let _ = set_attr(hwnd, 19, &enabled as *const i32 as *const c_void, size);
        }
    }
    let _ = FreeLibrary(module);
}

pub fn scale(value: i32, factor: f32) -> i32 {
    (value as f32 * factor).round() as i32
}

pub fn color_of(style: &CursorStyle) -> COLORREF {
    let (r, g, b) = style.rgb();
    rgb(r, g, b)
}

pub fn rect(left: i32, top: i32, width: i32, height: i32) -> RECT {
    RECT {
        left,
        top,
        right: left + width,
        bottom: top + height,
    }
}

pub fn contains(area: &RECT, x: i32, y: i32) -> bool {
    x >= area.left && x < area.right && y >= area.top && y < area.bottom
}

pub unsafe fn fill(hdc: HDC, area: &RECT, colour: COLORREF) {
    let brush = CreateSolidBrush(colour);
    FillRect(hdc, area, brush);
    let _ = DeleteObject(HGDIOBJ(brush.0));
}

pub unsafe fn frame(hdc: HDC, area: &RECT, colour: COLORREF) {
    let pen = CreatePen(PS_SOLID, 1, colour);
    let old_pen = SelectObject(hdc, HGDIOBJ(pen.0));
    let old_brush = SelectObject(hdc, GetStockObject(NULL_BRUSH));
    let _ = RoundRect(hdc, area.left, area.top, area.right, area.bottom, 0, 0);
    SelectObject(hdc, old_brush);
    SelectObject(hdc, old_pen);
    let _ = DeleteObject(HGDIOBJ(pen.0));
}

pub unsafe fn card(hdc: HDC, area: &RECT, radius: i32, fill_colour: COLORREF, edge: COLORREF) {
    let brush = CreateSolidBrush(fill_colour);
    let pen = CreatePen(PS_SOLID, 1, edge);
    let old_brush = SelectObject(hdc, HGDIOBJ(brush.0));
    let old_pen = SelectObject(hdc, HGDIOBJ(pen.0));
    let _ = RoundRect(
        hdc,
        area.left,
        area.top,
        area.right,
        area.bottom,
        radius * 2,
        radius * 2,
    );
    SelectObject(hdc, old_pen);
    SelectObject(hdc, old_brush);
    let _ = DeleteObject(HGDIOBJ(pen.0));
    let _ = DeleteObject(HGDIOBJ(brush.0));
}

pub unsafe fn outline(hdc: HDC, area: &RECT, radius: i32, colour: COLORREF, width: i32) {
    let pen = CreatePen(PS_SOLID, width, colour);
    let brush = GetStockObject(NULL_BRUSH);
    let old_pen = SelectObject(hdc, HGDIOBJ(pen.0));
    let old_brush = SelectObject(hdc, brush);
    let _ = RoundRect(
        hdc,
        area.left,
        area.top,
        area.right,
        area.bottom,
        radius * 2,
        radius * 2,
    );
    SelectObject(hdc, old_brush);
    SelectObject(hdc, old_pen);
    let _ = DeleteObject(HGDIOBJ(pen.0));
}

pub unsafe fn text(
    hdc: HDC,
    value: &str,
    area: RECT,
    font: HFONT,
    colour: COLORREF,
    format: DRAW_TEXT_FORMAT,
) {
    if value.is_empty() {
        return;
    }
    let mut wide: Vec<u16> = value.encode_utf16().collect();
    let mut area = area;
    let previous = SelectObject(hdc, HGDIOBJ(font.0));
    SetTextColor(hdc, colour);
    SetBkMode(hdc, TRANSPARENT);
    DrawTextW(hdc, &mut wide, &mut area, format);
    SelectObject(hdc, previous);
}

pub fn text_scale() -> f32 {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(r"Software\Microsoft\Accessibility", KEY_READ)
        .and_then(|key| key.get_value::<u32, _>("TextScaleFactor"))
        .map(|pct| pct.clamp(100, 250) as f32 / 100.0)
        .unwrap_or(1.0)
}

pub unsafe fn measure_text(value: &str, font: HFONT) -> (i32, i32) {
    let wide: Vec<u16> = value.encode_utf16().collect();
    let hdc = GetDC(None);
    let mut size = SIZE::default();
    let previous = SelectObject(hdc, HGDIOBJ(font.0));
    if wide.is_empty() {
        let sample = ['M' as u16];
        let _ = GetTextExtentPoint32W(hdc, &sample, &mut size);
        size.cx = 0;
    } else {
        let _ = GetTextExtentPoint32W(hdc, &wide, &mut size);
    }
    SelectObject(hdc, previous);
    let _ = ReleaseDC(None, hdc);
    (size.cx, size.cy)
}

pub unsafe fn measure(hdc: HDC, value: &str, font: HFONT) -> i32 {
    let wide: Vec<u16> = value.encode_utf16().collect();
    if wide.is_empty() {
        return 0;
    }
    let mut size = SIZE::default();
    let previous = SelectObject(hdc, HGDIOBJ(font.0));
    let _ = GetTextExtentPoint32W(hdc, &wide, &mut size);
    SelectObject(hdc, previous);
    size.cx
}

pub unsafe fn star(hdc: HDC, centre_x: i32, centre_y: i32, radius: i32, colour: COLORREF) {
    let mut points = [POINT::default(); 10];
    for (index, point) in points.iter_mut().enumerate() {
        let r = if index % 2 == 0 {
            radius as f64
        } else {
            radius as f64 * 0.46
        };
        let angle = -std::f64::consts::FRAC_PI_2 + index as f64 * std::f64::consts::PI / 5.0;
        *point = POINT {
            x: centre_x + (r * angle.cos()).round() as i32,
            y: centre_y + (r * angle.sin()).round() as i32,
        };
    }
    let brush = CreateSolidBrush(colour);
    let pen = CreatePen(PS_SOLID, 1, colour);
    let old_brush = SelectObject(hdc, HGDIOBJ(brush.0));
    let old_pen = SelectObject(hdc, HGDIOBJ(pen.0));
    let _ = Polygon(hdc, &points);
    SelectObject(hdc, old_pen);
    SelectObject(hdc, old_brush);
    let _ = DeleteObject(HGDIOBJ(pen.0));
    let _ = DeleteObject(HGDIOBJ(brush.0));
}

/// Draws the soft-edged halo raster alpha-blended onto `bg_colour`.
pub unsafe fn raster(
    hdc: HDC,
    image: &Raster,
    area: RECT,
    colour: COLORREF,
    bg_colour: COLORREF,
) {
    let width = area.right - area.left;
    let height = area.bottom - area.top;
    if width <= 0 || height <= 0 || image.width == 0 || image.height == 0 {
        return;
    }
    let fr = channel_r(colour) as u32;
    let fg = channel_g(colour) as u32;
    let fb = channel_b(colour) as u32;
    let br = channel_r(bg_colour) as u32;
    let bg = channel_g(bg_colour) as u32;
    let bb = channel_b(bg_colour) as u32;

    let mut bgra = Vec::with_capacity((image.width * image.height) as usize);
    for y in 0..image.height {
        for x in 0..image.width {
            let a = image.alpha(x, y) as u32;
            let inv = 255 - a;
            let r = (fr * a + br * inv) / 255;
            let g = (fg * a + bg * inv) / 255;
            let b = (fb * a + bb * inv) / 255;
            bgra.push((r << 16) | (g << 8) | b);
        }
    }

    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: image.width as i32,
            biHeight: -(image.height as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let _ = SetStretchBltMode(hdc, HALFTONE);
    let _ = StretchDIBits(
        hdc,
        area.left,
        area.top,
        width,
        height,
        0,
        0,
        image.width as i32,
        image.height as i32,
        Some(bgra.as_ptr() as *const c_void),
        &bmi,
        DIB_RGB_COLORS,
        SRCCOPY,
    );
}

pub struct Fonts {
    pub brand: HFONT,
    pub body: HFONT,
    pub strong: HFONT,
    pub small: HFONT,
    pub mono: HFONT,
}

impl Fonts {
    pub fn new(dpi: u32) -> Fonts {
        let factor = (dpi as f32 / 96.0) * text_scale();
        unsafe {
            Fonts {
                brand: face("Segoe UI", 16.0 * factor, 600),
                body: face("Segoe UI", 13.0 * factor, 400),
                strong: face("Segoe UI", 13.0 * factor, 700),
                small: face("Segoe UI", 11.0 * factor, 400),
                mono: face("Consolas", 11.5 * factor, 700),
            }
        }
    }
}

impl Drop for Fonts {
    fn drop(&mut self) {
        for font in [self.brand, self.body, self.strong, self.small, self.mono] {
            if !font.0.is_null() {
                unsafe {
                    let _ = DeleteObject(HGDIOBJ(font.0));
                }
            }
        }
    }
}

unsafe fn face(name: &str, pixels: f32, weight: i32) -> HFONT {
    let wide: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
    CreateFontW(
        -(pixels.round() as i32),
        0,
        0,
        0,
        weight,
        0,
        0,
        0,
        1, // DEFAULT_CHARSET
        0,
        0,
        5, // CLEARTYPE_QUALITY
        0,
        PCWSTR(wide.as_ptr()),
    )
}
