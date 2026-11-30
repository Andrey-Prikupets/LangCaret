use serde::{Deserialize, Serialize};

use crate::style::CursorStyle;

/// The cursor bitmap is rendered at 32 px so Windows can scale it down for the
/// 100 % DPI case and keep the bar crisp.
pub const CURSOR_SIZE: u32 = 32;
/// Empty rows above and below the stick.
pub const PADDING: u32 = 3;
pub const EDGE_HEIGHT: u32 = 2;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Raster {
    pub width: u32,
    pub height: u32,
    /// 0xAARRGGBB, row-major from the top-left corner.
    pub pixels: Vec<u32>,
}

impl Raster {
    pub fn alpha(&self, x: u32, y: u32) -> u8 {
        if x >= self.width || y >= self.height {
            return 0;
        }
        (self.pixels[(y * self.width + x) as usize] >> 24) as u8
    }

    pub fn shape_mask(&self) -> Vec<bool> {
        self.pixels.iter().map(|p| (p >> 24) != 0).collect()
    }

    pub fn opaque_count(&self) -> usize {
        self.pixels.iter().filter(|p| (**p >> 24) != 0).count()
    }
}

/// Hotspot: on the stick's centre column, vertically centred, so the stick
/// points exactly where the click lands.
pub fn hotspot(style: &CursorStyle) -> (u32, u32) {
    let thickness = style.normalized().thickness as u32;
    (
        (CURSOR_SIZE - thickness) / 2 + thickness / 2,
        CURSOR_SIZE / 2,
    )
}

pub fn edge_length(thickness: u8) -> u32 {
    (6 + thickness as u32 * 2).min(CURSOR_SIZE - 2 * PADDING)
}

pub fn render(style: &CursorStyle) -> Raster {
    let style = style.normalized();
    let mut raster = Raster {
        width: CURSOR_SIZE,
        height: CURSOR_SIZE,
        pixels: vec![0; (CURSOR_SIZE * CURSOR_SIZE) as usize],
    };
    let colour = style.argb();
    let thickness = style.thickness as u32;
    let top = PADDING;
    let bottom = CURSOR_SIZE - PADDING;
    let stick_left = (CURSOR_SIZE - thickness) / 2;
    let centre = CURSOR_SIZE / 2;
    let edge_len = edge_length(style.thickness);
    let edge_left = centre - edge_len / 2;

    let mut set = |x: u32, y: u32| {
        if x < CURSOR_SIZE && y < CURSOR_SIZE {
            raster.pixels[(y * CURSOR_SIZE + x) as usize] = colour;
        }
    };

    for y in top..bottom {
        for x in stick_left..stick_left + thickness {
            set(x, y);
        }
    }

    for x in edge_left..edge_left + edge_len {
        if style.caps.top() {
            for y in top..top + EDGE_HEIGHT {
                set(x, y);
            }
        }
        if style.caps.bottom() {
            for y in bottom - EDGE_HEIGHT..bottom {
                set(x, y);
            }
        }
    }

    raster
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::Caps;

    fn row_span(raster: &Raster, y: u32) -> Option<(u32, u32)> {
        let xs: Vec<u32> = (0..CURSOR_SIZE)
            .filter(|x| raster.alpha(*x, y) > 0)
            .collect();
        xs.first().copied().zip(xs.last().copied())
    }

    #[test]
    fn stick_is_centred_and_thickness_doubles_the_width() {
        let thin = render(&CursorStyle::new(2, "#000000", Caps::None));
        let thick = render(&CursorStyle::new(4, "#000000", Caps::None));
        let (t0, t1) = row_span(&thin, 16).expect("thin stick has pixels");
        let (k0, k1) = row_span(&thick, 16).expect("thick stick has pixels");
        assert_eq!(t1 - t0 + 1, 2);
        assert_eq!(k1 - k0 + 1, 4);
        assert_eq!((t0 + t1) / 2, CURSOR_SIZE / 2 - 1);
        assert_eq!((k0 + k1) / 2, CURSOR_SIZE / 2 - 1);
    }

    #[test]
    fn a_plain_stick_has_padding_and_no_caps() {
        let raster = render(&CursorStyle::new(2, "#101822", Caps::None));
        for y in [0, 1, 2] {
            assert_eq!(row_span(&raster, y), None, "row {y} must be empty");
        }
        for y in [CURSOR_SIZE - 1, CURSOR_SIZE - 2, CURSOR_SIZE - 3] {
            assert_eq!(row_span(&raster, y), None, "row {y} must be empty");
        }
        // only the stick column is drawn in the middle rows
        assert_eq!(raster.alpha(CURSOR_SIZE / 2 - 6, 16), 0);
    }

    #[test]
    fn a_top_cap_draws_only_above_the_stick() {
        let top = render(&CursorStyle::new(2, "#2F6FED", Caps::Top));
        let (t0, t1) = row_span(&top, PADDING).unwrap();
        assert_eq!(t1 - t0 + 1, edge_length(2));
        let bottom_row = CURSOR_SIZE - PADDING - EDGE_HEIGHT;
        assert_eq!(
            row_span(&top, bottom_row),
            Some((15, 16)),
            "stick only below"
        );
        assert_valid_cursor(&top);
    }

    #[test]
    fn a_bottom_cap_draws_only_below_the_stick() {
        let bottom = render(&CursorStyle::new(2, "#2F6FED", Caps::Bottom));
        assert_eq!(
            row_span(&bottom, PADDING),
            Some((15, 16)),
            "stick only above"
        );
        let (b0, b1) = row_span(&bottom, CURSOR_SIZE - PADDING - EDGE_HEIGHT).unwrap();
        assert_eq!(b1 - b0 + 1, edge_length(2));
        assert_valid_cursor(&bottom);
    }

    #[test]
    fn both_caps_draw_bars_above_and_below() {
        let both = render(&CursorStyle::new(2, "#2F6FED", Caps::Both));
        for y in [PADDING, CURSOR_SIZE - PADDING - EDGE_HEIGHT] {
            let (x0, x1) = row_span(&both, y).unwrap();
            assert_eq!(x1 - x0 + 1, edge_length(2));
        }
        assert_valid_cursor(&both);
    }

    #[test]
    fn every_rendered_cursor_is_a_valid_mask() {
        for thickness in 1..=12u8 {
            for caps in Caps::ALL {
                let style = CursorStyle::new(thickness, "#2F6FED", caps);
                let raster = render(&style);
                assert_valid_cursor(&raster);
                let (hx, hy) = hotspot(&style);
                assert_eq!(raster.alpha(hx, hy), 255, "hotspot must sit on the stick");
            }
        }
    }

    fn assert_valid_cursor(raster: &Raster) {
        assert_eq!(raster.pixels.len(), (CURSOR_SIZE * CURSOR_SIZE) as usize);
        for p in &raster.pixels {
            let alpha = p >> 24;
            assert!(
                alpha == 0 || alpha == 0xFF,
                "pixels are either clear or fully opaque"
            );
        }
        assert!(raster.opaque_count() > 0);
    }

    #[test]
    fn colour_reaches_the_bitmap() {
        let raster = render(&CursorStyle::new(6, "#2f6fed", Caps::Both));
        assert_eq!(raster.pixels[(16 * CURSOR_SIZE + 16) as usize], 0xFF2F_6FED);
    }
}
