use langcaret_core::{render, style::Caps, CursorStyle, LanguageProfile};
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreatePen, DeleteDC,
    DeleteObject, EndPaint, IntersectClipRect, InvalidateRect, LineTo, MoveToEx, RestoreDC, SaveDC,
    SelectObject, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_RIGHT, DT_SINGLELINE,
    DT_VCENTER, HDC, HGDIOBJ, PAINTSTRUCT, SRCCOPY,
};
use windows::Win32::UI::WindowsAndMessaging::GetClientRect;

use super::layout::{self, Hit, RowView};
use super::theme::{self, card, fill, raster, rect, scale, text, Fonts, DT_UNDERLINE};
use crate::app;
use crate::ui;

pub unsafe fn invalidate(hwnd: HWND) {
    let _ = InvalidateRect(hwnd, None, false);
}

pub unsafe fn paint(hwnd: HWND, hover: Hit, focus: Option<Hit>) {
    let mut ps = PAINTSTRUCT::default();
    let hdc = BeginPaint(hwnd, &mut ps);
    let mut client = RECT::default();
    let _ = GetClientRect(hwnd, &mut client);

    if client.right <= 0 || client.bottom <= 0 {
        let _ = EndPaint(hwnd, &ps);
        return;
    }

    let memory = CreateCompatibleDC(hdc);
    let bitmap = CreateCompatibleBitmap(hdc, client.right, client.bottom);
    if memory.is_invalid() || bitmap.is_invalid() {
        draw(hdc, &client, hover, focus);
        let _ = EndPaint(hwnd, &ps);
        return;
    }

    let previous = SelectObject(memory, HGDIOBJ(bitmap.0));
    draw(memory, &client, hover, focus);
    let _ = BitBlt(
        hdc,
        0,
        0,
        client.right,
        client.bottom,
        memory,
        0,
        0,
        SRCCOPY,
    );
    SelectObject(memory, previous);
    let _ = DeleteObject(HGDIOBJ(bitmap.0));
    let _ = DeleteDC(memory);
    let _ = EndPaint(hwnd, &ps);
}

unsafe fn draw(hdc: HDC, client: &RECT, hover: Hit, focus: Option<Hit>) {
    let ctx = app::ctx();
    let profiles = ctx.profiles();
    let active = ctx.active_tag();
    let error = ctx.error();
    let autostart = ctx.settings().autostart;
    let factor = ui::factor();
    let layout = layout::compute(
        *client,
        factor,
        profiles.len(),
        error.is_some(),
        ui::scroll(),
    );

    let guard = ui::fonts();
    let Some(fonts) = guard.as_ref() else {
        return;
    };

    fill(hdc, client, theme::BG);

    let glyph = render(&CursorStyle::new(3, "#2F6FED", Caps::Both));
    raster(hdc, &glyph, layout.brand_glyph, theme::ACCENT);
    text(
        hdc,
        "LangCaret",
        layout.brand,
        fonts.brand,
        theme::INK,
        DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX,
    );
    button(
        hdc,
        "Rescan",
        &layout.rescan,
        hover == Hit::Rescan,
        focus == Some(Hit::Rescan),
        fonts,
        factor,
    );

    if profiles.is_empty() {
        text(
            hdc,
            "No keyboard layouts were found.",
            RECT {
                left: layout.list.left,
                top: layout.list.top,
                right: layout.list.right,
                bottom: layout.list.top + scale(40, factor),
            },
            fonts.body,
            theme::MUTED,
            DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX,
        );
    }

    let saved = SaveDC(hdc);
    let _ = IntersectClipRect(
        hdc,
        layout.list.left,
        layout.list.top,
        layout.list.right,
        layout.list.bottom,
    );
    for row in &layout.rows {
        let Some(profile) = profiles.get(row.index) else {
            continue;
        };
        draw_row(
            hdc,
            row,
            profile,
            active.as_deref() == Some(profile.tag.as_str()),
            hover,
            focus,
            fonts,
            factor,
        );
    }
    let _ = RestoreDC(hdc, saved);

    if let (Some(area), Some(message)) = (layout.error, error.as_deref()) {
        text(
            hdc,
            message,
            area,
            fonts.small,
            theme::DANGER,
            DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX,
        );
    }

    fill(hdc, &layout.rule, theme::BORDER);

    let box_colour = if autostart {
        theme::ACCENT
    } else {
        theme::CARD
    };
    card(
        hdc,
        &layout.start_box,
        scale(4, factor),
        box_colour,
        theme::BORDER_STRONG,
    );
    if autostart {
        check_mark(hdc, &layout.start_box, factor);
    }
    text(
        hdc,
        "Start with Windows",
        layout.start_label,
        fonts.body,
        theme::BODY,
        DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX,
    );

    let restore_format = if hover == Hit::Restore {
        DT_RIGHT | DT_SINGLELINE | DT_VCENTER | DT_UNDERLINE | DT_NOPREFIX
    } else {
        DT_RIGHT | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX
    };
    text(
        hdc,
        "Restore Windows cursor",
        layout.restore,
        fonts.body,
        theme::ACCENT,
        restore_format,
    );

    if focus == Some(Hit::Start) {
        let area = RECT {
            left: layout.start_box.left - scale(5, factor),
            top: layout.start_box.top - scale(5, factor),
            right: layout.start_label.left + scale(160, factor),
            bottom: layout.start_box.bottom + scale(5, factor),
        };
        theme::outline(hdc, &area, scale(6, factor), theme::ACCENT, 2);
    }
    if focus == Some(Hit::Restore) {
        let area = RECT {
            left: layout.restore.left - scale(4, factor),
            top: layout.restore.top + scale(2, factor),
            right: layout.restore.right + scale(2, factor),
            bottom: layout.restore.bottom - scale(2, factor),
        };
        theme::outline(hdc, &area, scale(6, factor), theme::ACCENT, 2);
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_row(
    hdc: HDC,
    row: &RowView,
    profile: &LanguageProfile,
    is_active: bool,
    hover: Hit,
    focus: Option<Hit>,
    fonts: &Fonts,
    factor: f32,
) {
    let edge = if is_active {
        theme::ACCENT
    } else {
        theme::BORDER
    };
    card(hdc, &row.card, scale(10, factor), theme::CARD, edge);

    text(
        hdc,
        &profile.tag.to_uppercase(),
        row.code,
        fonts.mono,
        theme::MUTED,
        DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX,
    );

    let name_font = if is_active { fonts.strong } else { fonts.body };
    text(
        hdc,
        &profile.native_name,
        row.name,
        name_font,
        theme::INK,
        DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX,
    );

    if is_active {
        let width = theme::measure(hdc, &profile.native_name, name_font);
        let star_x =
            (row.name.left + width + scale(12, factor)).min(row.name.right - scale(10, factor));
        let middle = (row.name.top + row.name.bottom) / 2;
        theme::star(hdc, star_x, middle, scale(6, factor), theme::STAR);
    }

    let sub = if profile.english_name == profile.native_name {
        String::new()
    } else {
        profile.english_name.clone()
    };
    text(
        hdc,
        &sub,
        row.sub,
        fonts.small,
        theme::MUTED,
        DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX,
    );

    card(
        hdc,
        &row.specimen,
        scale(10, factor),
        theme::SPECIMEN,
        theme::BORDER,
    );
    let inset = scale(6, factor);
    let image = render(&profile.style);
    raster(
        hdc,
        &image,
        RECT {
            left: row.specimen.left + inset,
            top: row.specimen.top + inset,
            right: row.specimen.right - inset,
            bottom: row.specimen.bottom - inset,
        },
        theme::color_of(&profile.style),
    );

    for (area, target) in [
        (&row.form, Hit::Form(row.index)),
        (&row.thickness, Hit::Thickness(row.index)),
        (&row.colour, Hit::Colour(row.index)),
    ] {
        slot(hdc, area, hover == target, focus == Some(target), factor);
    }

    // The form button previews the caps as a miniature cursor, always thin so
    // the shape stays legible.
    let glyph_box = centre_square(&row.form, scale(18, factor));
    let glyph = render(&CursorStyle::new(
        2,
        &profile.style.color,
        profile.style.caps,
    ));
    raster(hdc, &glyph, glyph_box, theme::color_of(&profile.style));

    text(
        hdc,
        &profile.style.thickness.to_string(),
        row.thickness,
        fonts.strong,
        theme::BODY,
        DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX,
    );

    let swatch = centre_square(&row.colour, scale(16, factor));
    card(
        hdc,
        &swatch,
        scale(4, factor),
        theme::color_of(&profile.style),
        theme::BORDER_STRONG,
    );
}

unsafe fn slot(hdc: HDC, area: &RECT, hovered: bool, focused: bool, factor: f32) {
    let fill_colour = if hovered { theme::HOVER } else { theme::CARD };
    let edge = if hovered {
        theme::BORDER_STRONG
    } else {
        theme::BORDER
    };
    card(hdc, area, scale(8, factor), fill_colour, edge);
    if focused {
        theme::outline(
            hdc,
            &inset(area, scale(2, factor)),
            scale(6, factor),
            theme::ACCENT,
            2,
        );
    }
}

unsafe fn button(
    hdc: HDC,
    label: &str,
    area: &RECT,
    hovered: bool,
    focused: bool,
    fonts: &Fonts,
    factor: f32,
) {
    let fill_colour = if hovered { theme::HOVER } else { theme::CARD };
    card(
        hdc,
        area,
        scale(8, factor),
        fill_colour,
        theme::BORDER_STRONG,
    );
    if focused {
        theme::outline(
            hdc,
            &inset(area, scale(2, factor)),
            scale(6, factor),
            theme::ACCENT,
            2,
        );
    }
    text(
        hdc,
        label,
        *area,
        fonts.body,
        theme::BODY,
        DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX,
    );
}

unsafe fn check_mark(hdc: HDC, area: &RECT, factor: f32) {
    let pen = CreatePen(
        windows::Win32::Graphics::Gdi::PS_SOLID,
        (2.0 * factor).round().max(1.0) as i32,
        theme::CARD,
    );
    let previous = SelectObject(hdc, HGDIOBJ(pen.0));
    let width = area.right - area.left;
    let height = area.bottom - area.top;
    let points = [
        POINT {
            x: area.left + width * 24 / 100,
            y: area.top + height * 52 / 100,
        },
        POINT {
            x: area.left + width * 42 / 100,
            y: area.top + height * 70 / 100,
        },
        POINT {
            x: area.left + width * 76 / 100,
            y: area.top + height * 32 / 100,
        },
    ];
    let _ = MoveToEx(hdc, points[0].x, points[0].y, None);
    for point in &points[1..] {
        let _ = LineTo(hdc, point.x, point.y);
    }
    SelectObject(hdc, previous);
    let _ = DeleteObject(HGDIOBJ(pen.0));
}

fn centre_square(area: &RECT, size: i32) -> RECT {
    let left = area.left + (area.right - area.left - size) / 2;
    let top = area.top + (area.bottom - area.top - size) / 2;
    rect(left, top, size, size)
}

fn inset(area: &RECT, by: i32) -> RECT {
    RECT {
        left: area.left + by,
        top: area.top + by,
        right: area.right - by,
        bottom: area.bottom - by,
    }
}
