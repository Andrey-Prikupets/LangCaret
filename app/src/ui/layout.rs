use langcaret_core::LanguageProfile;
use windows::Win32::Foundation::RECT;

use super::theme::{self, contains, rect, scale, Fonts};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hit {
    None,
    Info,
    Row(usize),
    Enable(usize),
    Radius(usize),
    Colour(usize),
    Start,
    TitlePill,
}

pub struct RowView {
    pub index: usize,
    pub card: RECT,
    pub enable_box: RECT,
    pub code: RECT,
    pub name: RECT,
    pub sub: RECT,
    pub specimen: RECT,
    pub radius: RECT,
    pub colour: RECT,
}

#[derive(Clone, Copy)]
pub struct Metrics {
    pub row_height: i32,
    pub gap: i32,
    pub footer_height: i32,
    pub error_height: i32,
    pub button: i32,
    pub button_gap: i32,
    pub specimen: i32,
    pub code_width: i32,
    pub code_height: i32,
    pub name_height: i32,
    pub sub_height: i32,
    pub start_label_width: i32,
    pub pill_label_width: i32,
    pub copyright_width: i32,
    pub min_client_width: i32,
    pub min_client_height: i32,
    pub preferred_client_width: i32,
    pub preferred_client_height: i32,
}

pub struct Layout {
    pub metrics: Metrics,
    pub info: RECT,
    pub copyright: RECT,
    pub list: RECT,
    pub rows: Vec<RowView>,
    pub error: Option<RECT>,
    pub rule: RECT,
    pub start_box: RECT,
    pub start_label: RECT,
    pub pill_box: RECT,
    pub pill_label: RECT,
}

const PAD: i32 = 20;
const HEADER: i32 = 36;
const FOOTER: i32 = 54;
const ERROR: i32 = 34;
const ROW: i32 = 60;
const GAP: i32 = 8;
const BUTTON: i32 = 30;
const BUTTON_GAP: i32 = 8;
const SPECIMEN: i32 = 40;

pub fn measure(
    profiles: &[LanguageProfile],
    fonts: Option<&Fonts>,
    factor: f32,
    error: bool,
) -> Metrics {
    let pad = scale(PAD, factor);
    let gap = scale(GAP, factor);
    let button_gap = scale(BUTTON_GAP, factor);
    let list_top = scale(HEADER, factor);

    let (name_h, sub_h, mono_h, code_width, max_text_w, start_label_width, copyright_width) =
        if let Some(fonts) = fonts {
            unsafe {
                let (_, name_h) = theme::measure_text("Ag", fonts.strong);
                let (_, sub_h) = theme::measure_text("Ag", fonts.small);
                let (_, mono_h) = theme::measure_text("EN-US", fonts.mono);
                let code_width = profiles
                    .iter()
                    .map(|p| theme::measure_text(&p.tag.to_uppercase(), fonts.mono).0)
                    .max()
                    .unwrap_or(0)
                    .max(scale(42, factor));
                let max_text_w = if profiles.is_empty() {
                    theme::measure_text("No keyboard layouts were found.", fonts.body).0
                } else {
                    profiles
                        .iter()
                        .map(|p| {
                            let name_w = theme::measure_text(&p.native_name, fonts.strong).0
                                + scale(22, factor);
                            let sub_w = if p.english_name != p.native_name {
                                theme::measure_text(&p.english_name, fonts.small).0
                            } else {
                                0
                            };
                            name_w.max(sub_w)
                        })
                        .max()
                        .unwrap_or(0)
                };
                let start_label_width =
                    theme::measure_text("Start with Windows", fonts.body).0 + scale(8, factor);
                let pill_label_width =
                    theme::measure_text("Use window title pill", fonts.body).0 + scale(8, factor);
                let copyright_width =
                    theme::measure_text("© by Andrey Prikupets, 2027", fonts.small).0
                        + scale(8, factor);
                (
                    name_h.max(scale(18, factor)),
                    sub_h.max(scale(14, factor)),
                    mono_h.max(scale(16, factor)),
                    code_width,
                    max_text_w,
                    start_label_width,
                    pill_label_width,
                    copyright_width,
                )
            }
        } else {
            (
                scale(20, factor),
                scale(15, factor),
                scale(18, factor),
                scale(46, factor),
                scale(160, factor),
                scale(140, factor),
                scale(145, factor),
                scale(165, factor),
            )
        };

    let (
        name_h,
        sub_h,
        mono_h,
        code_width,
        max_text_w,
        start_label_width,
        pill_label_width,
        copyright_width,
    ) = (
        name_h,
        sub_h,
        mono_h,
        code_width,
        max_text_w,
        start_label_width,
        pill_label_width,
        copyright_width,
    );

    let has_sub = profiles.iter().any(|p| p.english_name != p.native_name);
    let row_height = if has_sub {
        (name_h + sub_h + scale(22, factor)).max(scale(ROW, factor))
    } else {
        (name_h + scale(36, factor)).max(scale(ROW, factor))
    };
    let button = (name_h + scale(14, factor)).max(scale(BUTTON, factor));
    let specimen = (button + scale(10, factor))
        .min(row_height - scale(14, factor))
        .max(scale(SPECIMEN, factor));
    let footer_height = (name_h + scale(34, factor)).max(scale(FOOTER, factor));
    let error_height = (sub_h + scale(16, factor)).max(scale(ERROR, factor));

    let check_block_w = scale(14, factor) + scale(16, factor) + scale(10, factor);
    let row_chrome_w = check_block_w
        + code_width
        + scale(10, factor)
        + scale(12, factor)
        + specimen
        + scale(12, factor)
        + (button * 2 + button_gap)
        + scale(14, factor);
    let footer_min_w = pad
        + scale(16, factor)
        + scale(9, factor)
        + start_label_width
        + scale(18, factor)
        + scale(16, factor)
        + scale(9, factor)
        + pill_label_width
        + pad;
    let header_min_w = pad * 2 + scale(22, factor) * 2 + scale(16, factor) + copyright_width;

    let preferred_client_width = (pad * 2 + row_chrome_w + max_text_w)
        .max(footer_min_w)
        .max(header_min_w);
    let rows_h = if profiles.is_empty() {
        scale(44, factor)
    } else {
        profiles.len() as i32 * (row_height + gap) - gap + scale(8, factor)
    };
    let preferred_client_height =
        list_top + rows_h + if error { error_height } else { 0 } + footer_height;

    Metrics {
        row_height,
        gap,
        footer_height,
        error_height,
        button,
        button_gap,
        specimen,
        code_width,
        code_height: mono_h,
        name_height: name_h,
        sub_height: sub_h,
        start_label_width,
        pill_label_width,
        copyright_width,
        min_client_width: (pad * 2 + row_chrome_w + scale(110, factor))
            .max(footer_min_w)
            .max(header_min_w),
        min_client_height: list_top + row_height + scale(8, factor) + footer_height,
        preferred_client_width,
        preferred_client_height,
    }
}

pub fn max_scroll(client: RECT, metrics: &Metrics, factor: f32, count: usize) -> i32 {
    let list_h = list_height(client, metrics, factor, false);
    let total = (count as i32 * (metrics.row_height + metrics.gap) - metrics.gap).max(0);
    (total - list_h).max(0)
}

fn list_height(client: RECT, metrics: &Metrics, factor: f32, error: bool) -> i32 {
    let top = scale(HEADER, factor);
    let footer = metrics.footer_height + if error { metrics.error_height } else { 0 };
    (client.bottom - footer - top).max(0)
}

pub fn compute(
    client: RECT,
    metrics: Metrics,
    factor: f32,
    count: usize,
    error: bool,
    scroll: i32,
) -> Layout {
    let pad = scale(PAD, factor);

    let footer_top = client.bottom - metrics.footer_height;
    let error_top = footer_top - if error { metrics.error_height } else { 0 };
    let list = RECT {
        left: pad,
        top: scale(HEADER, factor),
        right: client.right - pad,
        bottom: error_top,
    };
    let error_area = error.then(|| {
        rect(
            pad,
            error_top + scale(2, factor),
            list.right - list.left,
            metrics.error_height - scale(6, factor),
        )
    });

    let row_height = metrics.row_height;
    let pitch = row_height + metrics.gap;
    let width = (list.right - list.left).max(scale(240, factor));
    let mut rows = Vec::with_capacity(count);
    for index in 0..count {
        let top = list.top + scale(4, factor) + index as i32 * pitch - scroll;
        let card = RECT {
            left: list.left,
            right: list.left + width,
            top,
            bottom: top + row_height,
        };
        let middle = card.top + row_height / 2;

        let button = metrics.button;
        let button_gap = metrics.button_gap;
        let block_right = card.right - scale(14, factor);
        let block_left = block_right - (button * 2 + button_gap);
        let button_top = middle - button / 2;
        let radius = rect(block_left, button_top, button, button);
        let colour = rect(radius.right + button_gap, button_top, button, button);

        let size = metrics.specimen;
        let specimen = rect(
            block_left - scale(12, factor) - size,
            middle - size / 2,
            size,
            size,
        );

        let check_size = scale(16, factor);
        let enable_box = rect(
            card.left + scale(14, factor),
            middle - check_size / 2,
            check_size,
            check_size,
        );
        let code = rect(
            enable_box.right + scale(10, factor),
            middle - metrics.code_height / 2,
            metrics.code_width,
            metrics.code_height,
        );
        let name_left = code.right + scale(10, factor);
        let name = RECT {
            left: name_left,
            top: middle - metrics.name_height / 2,
            right: specimen.left - scale(8, factor),
            bottom: middle + (metrics.name_height + 1) / 2,
        };
        let sub = RECT {
            left: name_left,
            top: name.bottom + scale(1, factor),
            right: specimen.left - scale(8, factor),
            bottom: name.bottom + scale(1, factor) + metrics.sub_height,
        };

        rows.push(RowView {
            index,
            card,
            enable_box,
            code,
            name,
            sub,
            specimen,
            radius,
            colour,
        });
    }

    let box_size = scale(16, factor);
    let footer_mid = footer_top + metrics.footer_height / 2;
    let start_box = rect(pad, footer_mid - box_size / 2, box_size, box_size);
    let start_label = RECT {
        left: start_box.right + scale(9, factor),
        top: footer_top + scale(6, factor),
        right: start_box.right + scale(9, factor) + metrics.start_label_width,
        bottom: client.bottom - scale(6, factor),
    };
    let pill_label = RECT {
        left: client.right - pad - metrics.pill_label_width,
        top: footer_top + scale(6, factor),
        right: client.right - pad,
        bottom: client.bottom - scale(6, factor),
    };
    let pill_box = rect(
        pill_label.left - scale(9, factor) - box_size,
        footer_mid - box_size / 2,
        box_size,
        box_size,
    );

    let info_size = scale(22, factor);
    let info = rect(
        client.right - pad - info_size,
        scale(8, factor),
        info_size,
        info_size,
    );
    let copyright = RECT {
        left: pad + info_size + scale(8, factor),
        top: scale(8, factor),
        right: info.left - scale(8, factor),
        bottom: scale(8, factor) + info_size,
    };

    Layout {
        metrics,
        info,
        copyright,
        list,
        rows,
        error: error_area,
        rule: RECT {
            left: 0,
            top: footer_top,
            right: client.right,
            bottom: footer_top + 1,
        },
        start_box,
        start_label,
        pill_box,
        pill_label,
    }
}

pub fn tab_order(layout: &Layout) -> Vec<Hit> {
    let mut order = vec![Hit::Info];
    for row in &layout.rows {
        order.push(Hit::Enable(row.index));
        order.push(Hit::Radius(row.index));
        order.push(Hit::Colour(row.index));
    }
    order.push(Hit::Start);
    order.push(Hit::TitlePill);
    order
}

pub fn hit(layout: &Layout, x: i32, y: i32) -> Hit {
    if contains(&layout.info, x, y) {
        return Hit::Info;
    }
    if contains(&layout.start_box, x, y) || contains(&layout.start_label, x, y) {
        return Hit::Start;
    }
    if contains(&layout.pill_box, x, y) || contains(&layout.pill_label, x, y) {
        return Hit::TitlePill;
    }
    if !contains(&layout.list, x, y) {
        return Hit::None;
    }
    for row in &layout.rows {
        if contains(&row.enable_box, x, y) {
            return Hit::Enable(row.index);
        }
        if contains(&row.radius, x, y) {
            return Hit::Radius(row.index);
        }
        if contains(&row.colour, x, y) {
            return Hit::Colour(row.index);
        }
        if contains(&row.card, x, y) {
            return Hit::Row(row.index);
        }
    }
    Hit::None
}

pub fn anchor(layout: &Layout, hit: Hit) -> Option<RECT> {
    match hit {
        Hit::Info => Some(layout.info),
        Hit::TitlePill => Some(layout.pill_box),
        Hit::Enable(index) => layout.rows.get(index).map(|row| row.enable_box),
        Hit::Radius(index) => layout.rows.get(index).map(|row| row.radius),
        Hit::Colour(index) => layout.rows.get(index).map(|row| row.colour),
        _ => None,
    }
}
