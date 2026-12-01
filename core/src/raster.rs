use serde::{Deserialize, Serialize};

use crate::style::{CursorStyle, HaloRadius};

pub const PREVIEW_SIZE: u32 = 32;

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

    pub fn opaque_count(&self) -> usize {
        self.pixels.iter().filter(|p| (**p >> 24) != 0).count()
    }
}

pub fn render(style: &CursorStyle) -> Raster {
    let style = style.normalized();
    let (r, g, b) = style.rgb();
    let size = PREVIEW_SIZE;
    let center = (size as f32 - 1.0) / 2.0;
    let max_r = match style.radius {
        HaloRadius::Small => size as f32 * 0.24,
        HaloRadius::Medium => size as f32 * 0.36,
        HaloRadius::Large => size as f32 * 0.48,
    };

    let mut pixels = vec![0u32; (size * size) as usize];
    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 - center;
            let dy = y as f32 - center;
            let dist = (dx * dx + dy * dy).sqrt() / max_r;
            if dist < 1.0 {
                let t = 1.0 - dist;
                let smooth = t * t * (3.0 - 2.0 * t);
                let alpha = (smooth * 220.0).round().clamp(0.0, 255.0) as u32;
                pixels[(y * size + x) as usize] =
                    (alpha << 24) | ((r as u32) << 16) | ((g as u32) << 8) | b as u32;
            }
        }
    }

    Raster {
        width: size,
        height: size,
        pixels,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn larger_radius_produces_more_visible_pixels() {
        let small = render(&CursorStyle::new(HaloRadius::Small, "#2F6FED"));
        let medium = render(&CursorStyle::new(HaloRadius::Medium, "#2F6FED"));
        let large = render(&CursorStyle::new(HaloRadius::Large, "#2F6FED"));
        assert!(small.opaque_count() > 0);
        assert!(medium.opaque_count() > small.opaque_count());
        assert!(large.opaque_count() > medium.opaque_count());
    }

    #[test]
    fn center_is_more_opaque_than_edge() {
        let r = render(&CursorStyle::new(HaloRadius::Large, "#2F6FED"));
        assert!(r.alpha(16, 16) > r.alpha(16, 2));
        assert_eq!(r.alpha(0, 0), 0);
    }
}
