use langcaret_core::{render, HaloRadius, LanguageProfile};
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreatePen, CreateSolidBrush,
    DeleteDC, DeleteObject, Ellipse, EndPaint, GetStockObject, IntersectClipRect, InvalidateRect,
    LineTo, MoveToEx, RestoreDC, SaveDC, SelectObject, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT,
    DT_NOPREFIX, DT_RIGHT, DT_SINGLELINE, DT_VCENTER, HDC, HGDIOBJ, NULL_BRUSH, PAINTSTRUCT,
    PS_DOT, PS_SOLID, SRCCOPY,
};
use windows::Win32::UI::WindowsAndMessaging::GetClientRect;

use super::layout::{self, Hit, RowView};
use super::theme::{self, card, fill, raster, rect, scale, text, Fonts, Palette};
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
    let (autostart, title_pill) = {
        let settings = ctx.settings();
        (settings.autostart, settings.title_pill)
    };

    let guard = ui::fonts();
    let Some(fonts) = guard.as_ref() else {
        return;
    };

    let factor = ui::factor();
    let metrics = layout::measure(&profiles, Some(fonts), factor, error.is_some());
    let layout = layout::compute(
        *client,
        metrics,
        factor,
        profiles.len(),
        error.is_some(),
        ui::scroll(),
    );

    let palette = theme::current();
    fill(hdc, client, palette.bg);

    text(
        hdc,
        "© by Andrey Prikupets, 2027",
        layout.copyright,
        fonts.small,
        palette.muted,
        DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX,
    );

    draw_info_icon(
        hdc,
        &layout.info,
        hover == Hit::Info,
        focus == Some(Hit::Info),
        fonts,
        &palette,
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
            palette.muted,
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
            &palette,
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
            palette.danger,
            DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX,
        );
    }

    fill(hdc, &layout.rule, palette.border);

    let box_colour = if autostart {
        palette.accent
    } else {
        palette.card
    };
    card(
        hdc,
        &layout.start_box,
        scale(4, factor),
        box_colour,
        palette.border_strong,
    );
    if autostart {
        check_mark(hdc, &layout.start_box, &palette, factor);
    }
    text(
        hdc,
        "Start with Windows",
        layout.start_label,
        fonts.body,
        palette.body,
        DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX,
    );
    let pill_colour = if title_pill {
        palette.accent
    } else if hover == Hit::TitlePill {
        palette.hover
    } else {
        palette.card
    };
    card(
        hdc,
        &layout.pill_box,
        scale(4, factor),
        pill_colour,
        palette.border_strong,
    );
    if title_pill {
        check_mark(hdc, &layout.pill_box, &palette, factor);
    }
    text(
        hdc,
        "Use window title pill",
        layout.pill_label,
        fonts.body,
        palette.body,
        DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX,
    );

    if focus == Some(Hit::Start) {
        let area = RECT {
            left: layout.start_box.left - scale(5, factor),
            top: layout.start_box.top - scale(5, factor),
            right: layout.start_label.right + scale(2, factor),
            bottom: layout.start_box.bottom + scale(5, factor),
        };
        theme::outline(hdc, &area, scale(6, factor), palette.accent, 2);
    }
    if focus == Some(Hit::TitlePill) {
        let area = RECT {
            left: layout.pill_box.left - scale(5, factor),
            top: layout.pill_box.top - scale(5, factor),
            right: layout.pill_label.right + scale(2, factor),
            bottom: layout.pill_box.bottom + scale(5, factor),
        };
        theme::outline(hdc, &area, scale(6, factor), palette.accent, 2);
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
    palette: &Palette,
    factor: f32,
) {
    let edge = if is_active {
        palette.accent
    } else {
        palette.border
    };
    card(hdc, &row.card, scale(10, factor), palette.card, edge);

    let enable_fill = if profile.enabled {
        palette.accent
    } else if hover == Hit::Enable(row.index) {
        palette.hover
    } else {
        palette.card
    };
    card(
        hdc,
        &row.enable_box,
        scale(4, factor),
        enable_fill,
        palette.border_strong,
    );
    if profile.enabled {
        check_mark(hdc, &row.enable_box, palette, factor);
    }
    if focus == Some(Hit::Enable(row.index)) {
        theme::outline(
            hdc,
            &inset(&row.enable_box, -scale(3, factor)),
            scale(6, factor),
            palette.accent,
            2,
        );
    }

    text(
        hdc,
        &profile.tag.to_uppercase(),
        row.code,
        fonts.mono,
        palette.muted,
        DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX,
    );

    let name_font = if is_active { fonts.strong } else { fonts.body };
    text(
        hdc,
        &profile.native_name,
        row.name,
        name_font,
        palette.ink,
        DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX,
    );

    if is_active {
        let width = theme::measure(hdc, &profile.native_name, name_font);
        let star_x =
            (row.name.left + width + scale(12, factor)).min(row.name.right - scale(10, factor));
        let middle = (row.name.top + row.name.bottom) / 2;
        theme::star(hdc, star_x, middle, scale(6, factor), palette.star);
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
        palette.muted,
        DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX,
    );

    card(
        hdc,
        &row.specimen,
        scale(10, factor),
        palette.specimen,
        palette.border,
    );
    let inset = scale(4, factor);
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
        palette.specimen,
    );

    for (area, target) in [
        (&row.radius, Hit::Radius(row.index)),
        (&row.colour, Hit::Colour(row.index)),
    ] {
        slot(
            hdc,
            area,
            hover == target,
            focus == Some(target),
            palette,
            factor,
        );
    }

    draw_radius_icon(
        hdc,
        &row.radius,
        profile.style.radius,
        theme::color_of(&profile.style),
        palette,
        factor,
    );

    let swatch = centre_square(&row.colour, scale(16, factor));
    card(
        hdc,
        &swatch,
        scale(4, factor),
        theme::color_of(&profile.style),
        palette.border_strong,
    );
}

unsafe fn draw_radius_icon(
    hdc: HDC,
    area: &RECT,
    radius: HaloRadius,
    colour: windows::Win32::Foundation::COLORREF,
    palette: &Palette,
    factor: f32,
) {
    let cx = (area.left + area.right) / 2;
    let cy = (area.top + area.bottom) / 2;
    let max_r = ((area.right - area.left).min(area.bottom - area.top) / 2 - scale(5, factor)).max(5);

    // Outer dashed circle representing the maximum (Large) halo boundary.
    let pen = CreatePen(PS_DOT, 1, palette.muted);
    let old_pen = SelectObject(hdc, HGDIOBJ(pen.0));
    let old_brush = SelectObject(hdc, GetStockObject(NULL_BRUSH));
    let _ = Ellipse(hdc, cx - max_r, cy - max_r, cx + max_r, cy + max_r);
    SelectObject(hdc, old_brush);
    SelectObject(hdc, old_pen);
    let _ = DeleteObject(HGDIOBJ(pen.0));

    // Inner filled circle scaled to the selected HaloRadius relative to Large.
    let inner_r = ((max_r as f32) * (radius.px() as f32 / HaloRadius::Large.px() as f32))
        .round()
        .max(2.0) as i32;
    let fill_brush = CreateSolidBrush(colour);
    let inner_pen = CreatePen(PS_SOLID, 1, colour);
    let old_brush = SelectObject(hdc, HGDIOBJ(fill_brush.0));
    let old_pen = SelectObject(hdc, HGDIOBJ(inner_pen.0));
    let _ = Ellipse(hdc, cx - inner_r, cy - inner_r, cx + inner_r, cy + inner_r);
    SelectObject(hdc, old_pen);
    SelectObject(hdc, old_brush);
    let _ = DeleteObject(HGDIOBJ(inner_pen.0));
    let _ = DeleteObject(HGDIOBJ(fill_brush.0));
}

unsafe fn draw_info_icon(
    hdc: HDC,
    area: &RECT,
    hovered: bool,
    focused: bool,
    fonts: &Fonts,
    palette: &Palette,
    factor: f32,
) {
    let fill_colour = if hovered { palette.hover } else { palette.card };
    let edge = if focused {
        palette.accent
    } else if hovered {
        palette.border_strong
    } else {
        palette.border
    };
    let brush = CreateSolidBrush(fill_colour);
    let pen = CreatePen(PS_SOLID, if focused { 2 } else { 1 }, edge);
    let old_brush = SelectObject(hdc, HGDIOBJ(brush.0));
    let old_pen = SelectObject(hdc, HGDIOBJ(pen.0));
    let _ = Ellipse(hdc, area.left, area.top, area.right, area.bottom);
    SelectObject(hdc, old_pen);
    SelectObject(hdc, old_brush);
    let _ = DeleteObject(HGDIOBJ(pen.0));
    let _ = DeleteObject(HGDIOBJ(brush.0));

    let _ = factor;
    text(
        hdc,
        "i",
        *area,
        fonts.strong,
        if hovered || focused {
            palette.ink
        } else {
            palette.muted
        },
        DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX,
    );
}

unsafe fn slot(
    hdc: HDC,
    area: &RECT,
    hovered: bool,
    focused: bool,
    palette: &Palette,
    factor: f32,
) {
    let fill_colour = if hovered {
        palette.hover
    } else {
        palette.card
    };
    let edge = if hovered {
        palette.border_strong
    } else {
        palette.border
    };
    card(hdc, area, scale(8, factor), fill_colour, edge);
    if focused {
        theme::outline(
            hdc,
            &inset(area, scale(2, factor)),
            scale(6, factor),
            palette.accent,
            2,
        );
    }
}

unsafe fn check_mark(hdc: HDC, area: &RECT, palette: &Palette, factor: f32) {
    let pen = CreatePen(
        windows::Win32::Graphics::Gdi::PS_SOLID,
        (2.0 * factor).round().max(1.0) as i32,
        palette.check,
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
