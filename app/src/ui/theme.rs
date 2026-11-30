use langcaret_core::{CursorStyle, Raster};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{COLORREF, POINT, RECT, SIZE};
use windows::Win32::Graphics::Gdi::{
    CreateFontW, CreatePen, CreateSolidBrush, DeleteObject, DrawTextW, FillRect, GetStockObject,
    GetTextExtentPoint32W, Polygon, RoundRect, SelectObject, SetBkMode, SetTextColor,
    DRAW_TEXT_FORMAT, HDC, HFONT, HGDIOBJ, NULL_BRUSH, PS_SOLID, TRANSPARENT,
};

/// The 0.58 bindings omit DT_UNDERLINE; the value is the documented 0x1000.
pub const DT_UNDERLINE: DRAW_TEXT_FORMAT = DRAW_TEXT_FORMAT(0x1000);

pub const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF(r as u32 | (g as u32) << 8 | (b as u32) << 16)
}

pub const BG: COLORREF = rgb(0xF7, 0xF8, 0xFA);
pub const CARD: COLORREF = rgb(0xFF, 0xFF, 0xFF);
pub const BORDER: COLORREF = rgb(0xE2, 0xE6, 0xED);
pub const BORDER_STRONG: COLORREF = rgb(0xC5, 0xCE, 0xDB);
pub const INK: COLORREF = rgb(0x10, 0x18, 0x22);
pub const BODY: COLORREF = rgb(0x1B, 0x24, 0x30);
pub const MUTED: COLORREF = rgb(0x5A, 0x66, 0x75);
pub const ACCENT: COLORREF = rgb(0x2F, 0x6F, 0xED);
pub const ACCENT_SOFT: COLORREF = rgb(0xEC, 0xF1, 0xFD);
pub const HOVER: COLORREF = rgb(0xF0, 0xF3, 0xF8);
pub const STAR: COLORREF = rgb(0xB8, 0x78, 0x00);
pub const DANGER: COLORREF = rgb(0xB4, 0x23, 0x18);
pub const SPECIMEN: COLORREF = rgb(0xEE, 0xF1, 0xF6);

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

/// Draws the 32 px cursor bitmap at any size, one horizontal run of solid
/// pixels at a time, so the stick keeps its edges instead of going blurry.
pub unsafe fn raster(hdc: HDC, image: &Raster, area: RECT, colour: COLORREF) {
    let width = area.right - area.left;
    let height = area.bottom - area.top;
    if width <= 0 || height <= 0 {
        return;
    }
    let scale_x = width as f64 / image.width as f64;
    let scale_y = height as f64 / image.height as f64;
    for y in 0..image.height {
        let mut x = 0;
        while x < image.width {
            if image.alpha(x, y) == 0 {
                x += 1;
                continue;
            }
            let start = x;
            while x < image.width && image.alpha(x, y) > 0 {
                x += 1;
            }
            let band = RECT {
                left: area.left + (start as f64 * scale_x) as i32,
                right: area.left + (x as f64 * scale_x).ceil() as i32,
                top: area.top + (y as f64 * scale_y) as i32,
                bottom: area.top + ((y + 1) as f64 * scale_y).ceil() as i32,
            };
            fill(hdc, &band, colour);
        }
    }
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
        let factor = dpi as f32 / 96.0;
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
