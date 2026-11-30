use windows::Win32::Foundation::RECT;

use super::theme::{contains, rect, scale};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hit {
    None,
    Rescan,
    Row(usize),
    Form(usize),
    Thickness(usize),
    Colour(usize),
    Start,
    Restore,
}

pub struct RowView {
    pub index: usize,
    pub card: RECT,
    pub code: RECT,
    pub name: RECT,
    pub sub: RECT,
    pub specimen: RECT,
    pub form: RECT,
    pub thickness: RECT,
    pub colour: RECT,
}

pub struct Layout {
    pub brand_glyph: RECT,
    pub brand: RECT,
    pub rescan: RECT,
    pub list: RECT,
    pub rows: Vec<RowView>,
    pub error: Option<RECT>,
    pub rule: RECT,
    pub start_box: RECT,
    pub start_label: RECT,
    pub restore: RECT,
}

const PAD: i32 = 20;
const HEADER: i32 = 60;
const FOOTER: i32 = 58;
const ERROR: i32 = 34;
const ROW: i32 = 60;
const GAP: i32 = 8;
const BUTTON: i32 = 30;
const BUTTON_GAP: i32 = 8;
const SPECIMEN: i32 = 40;

fn row_pitch(factor: f32) -> i32 {
    scale(ROW + GAP, factor)
}

pub fn max_scroll(client: RECT, factor: f32, count: usize) -> i32 {
    let list_height = list_height(client, factor, false);
    let total = count as i32 * row_pitch(factor) - scale(GAP, factor);
    (total - list_height).max(0)
}

fn list_height(client: RECT, factor: f32, error: bool) -> i32 {
    let top = scale(HEADER, factor);
    let footer = scale(FOOTER + if error { ERROR } else { 0 }, factor);
    (client.bottom - footer - top).max(0)
}

pub fn compute(client: RECT, factor: f32, count: usize, error: bool, scroll: i32) -> Layout {
    let pad = scale(PAD, factor);
    let brand_glyph = rect(pad, scale(19, factor), scale(22, factor), scale(22, factor));
    let brand = rect(
        brand_glyph.right + scale(10, factor),
        scale(14, factor),
        scale(220, factor),
        scale(32, factor),
    );
    let rescan = rect(
        client.right - pad - scale(88, factor),
        scale(20, factor),
        scale(88, factor),
        scale(30, factor),
    );

    let footer_top = client.bottom - scale(FOOTER, factor);
    let error_top = footer_top - if error { scale(ERROR, factor) } else { 0 };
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
            scale(ERROR, factor) - scale(6, factor),
        )
    });

    let row_height = scale(ROW, factor);
    let pitch = row_pitch(factor);
    let width = (list.right - list.left).max(scale(320, factor));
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

        let button = scale(BUTTON, factor);
        let button_gap = scale(BUTTON_GAP, factor);
        let block_right = card.right - scale(14, factor);
        let block_left = block_right - (button * 3 + button_gap * 2);
        let button_top = middle - button / 2;
        let form = rect(block_left, button_top, button, button);
        let thickness = rect(form.right + button_gap, button_top, button, button);
        let colour = rect(thickness.right + button_gap, button_top, button, button);

        let size = scale(SPECIMEN, factor);
        let specimen = rect(
            block_left - scale(12, factor) - size,
            middle - size / 2,
            size,
            size,
        );

        let text_left = card.left + scale(16, factor);
        let code = rect(
            text_left,
            middle - scale(9, factor),
            scale(46, factor),
            scale(18, factor),
        );
        let name_left = code.right + scale(10, factor);
        let name = RECT {
            left: name_left,
            top: middle - scale(19, factor),
            right: specimen.left - scale(8, factor),
            bottom: middle - scale(1, factor),
        };
        let sub = RECT {
            left: name_left,
            top: middle + scale(1, factor),
            right: specimen.left - scale(8, factor),
            bottom: middle + scale(16, factor),
        };

        rows.push(RowView {
            index,
            card,
            code,
            name,
            sub,
            specimen,
            form,
            thickness,
            colour,
        });
    }

    let start_box = rect(
        pad,
        footer_top + scale(21, factor),
        scale(16, factor),
        scale(16, factor),
    );
    let start_label = RECT {
        left: start_box.right + scale(9, factor),
        top: start_box.top - scale(3, factor),
        right: start_box.right + scale(200, factor),
        bottom: start_box.bottom + scale(3, factor),
    };
    let restore = RECT {
        left: client.right - pad - scale(190, factor),
        top: footer_top + scale(12, factor),
        right: client.right - pad,
        bottom: footer_top + scale(42, factor),
    };

    Layout {
        brand_glyph,
        brand,
        rescan,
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
        restore,
    }
}

pub fn tab_order(layout: &Layout) -> Vec<Hit> {
    let mut order = vec![Hit::Rescan];
    for row in &layout.rows {
        order.push(Hit::Form(row.index));
        order.push(Hit::Thickness(row.index));
        order.push(Hit::Colour(row.index));
    }
    order.push(Hit::Start);
    order.push(Hit::Restore);
    order
}

pub fn hit(layout: &Layout, x: i32, y: i32) -> Hit {
    if contains(&layout.rescan, x, y) {
        return Hit::Rescan;
    }
    if contains(&layout.start_box, x, y) || contains(&layout.start_label, x, y) {
        return Hit::Start;
    }
    if contains(&layout.restore, x, y) {
        return Hit::Restore;
    }
    if !contains(&layout.list, x, y) {
        return Hit::None;
    }
    for row in &layout.rows {
        if contains(&row.form, x, y) {
            return Hit::Form(row.index);
        }
        if contains(&row.thickness, x, y) {
            return Hit::Thickness(row.index);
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
        Hit::Form(index) => layout.rows.get(index).map(|row| row.form),
        Hit::Thickness(index) => layout.rows.get(index).map(|row| row.thickness),
        Hit::Colour(index) => layout.rows.get(index).map(|row| row.colour),
        _ => None,
    }
}
