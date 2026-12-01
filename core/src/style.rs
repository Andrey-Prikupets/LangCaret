use serde::{Deserialize, Serialize};

pub const DEFAULT_COLOR: &str = "#2F6FED";

/// The three halo sizes offered by the GUI.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HaloRadius {
    Small,
    #[default]
    Medium,
    Large,
}

impl HaloRadius {
    pub const ALL: [HaloRadius; 3] = [HaloRadius::Small, HaloRadius::Medium, HaloRadius::Large];

    pub fn short_label(self) -> &'static str {
        match self {
            HaloRadius::Small => "S",
            HaloRadius::Medium => "M",
            HaloRadius::Large => "L",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            HaloRadius::Small => "Small",
            HaloRadius::Medium => "Medium",
            HaloRadius::Large => "Large",
        }
    }

    /// Logical pixel radius for the caret halo overlay.
    pub fn px(self) -> i32 {
        match self {
            HaloRadius::Small => 14,
            HaloRadius::Medium => 22,
            HaloRadius::Large => 32,
        }
    }
}

/// The two per-language settings: halo radius and colour.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CursorStyle {
    pub radius: HaloRadius,
    pub color: String,
}

impl Default for CursorStyle {
    fn default() -> Self {
        Self {
            radius: HaloRadius::Medium,
            color: DEFAULT_COLOR.to_string(),
        }
    }
}

impl CursorStyle {
    pub fn new(radius: HaloRadius, color: &str) -> Self {
        Self {
            radius,
            color: color.to_string(),
        }
    }

    pub fn normalized(&self) -> Self {
        Self {
            radius: self.radius,
            color: if parse_color(&self.color).is_some() {
                normalise_color(&self.color)
            } else {
                DEFAULT_COLOR.to_string()
            },
        }
    }

    pub fn is_valid(&self) -> bool {
        parse_color(&self.color).is_some()
    }

    pub fn rgb(&self) -> (u8, u8, u8) {
        parse_color(&self.color).unwrap_or((0x2F, 0x6F, 0xED))
    }

    pub fn argb(&self) -> u32 {
        let (r, g, b) = self.rgb();
        0xFF00_0000 | ((r as u32) << 16) | ((g as u32) << 8) | b as u32
    }

    pub fn summary(&self) -> String {
        format!(
            "{} · {}",
            self.radius.label(),
            normalise_color(&self.color),
        )
    }
}

pub fn parse_color(value: &str) -> Option<(u8, u8, u8)> {
    let hex = value.trim().trim_start_matches('#');
    if hex.len() != 6 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some((r, g, b))
}

pub fn normalise_color(value: &str) -> String {
    match parse_color(value) {
        Some((r, g, b)) => format!("#{r:02X}{g:02X}{b:02X}"),
        None => DEFAULT_COLOR.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_are_normalised_and_invalid_ones_fall_back() {
        assert_eq!(normalise_color("2f6fed"), "#2F6FED");
        assert_eq!(normalise_color("#2f6fed"), "#2F6FED");
        assert_eq!(normalise_color("blue").as_str(), DEFAULT_COLOR);
        assert!(CursorStyle::new(HaloRadius::Medium, "nope")
            .normalized()
            .is_valid());
        assert!(!CursorStyle::new(HaloRadius::Medium, "nope").is_valid());
    }

    #[test]
    fn argb_packs_the_colour_opaque() {
        assert_eq!(
            CursorStyle::new(HaloRadius::Small, "#2F6FED").argb(),
            0xFF2F_6FED
        );
    }

    #[test]
    fn radius_survives_a_json_round_trip_and_ignores_legacy_fields() {
        let style = CursorStyle::new(HaloRadius::Large, "#2F6FED");
        let json = serde_json::to_string(&style).expect("serialises");
        assert_eq!(json, r##"{"radius":"large","color":"#2F6FED"}"##);
        let back: CursorStyle = serde_json::from_str(&json).expect("deserialises");
        assert_eq!(back, style);

        let legacy = r##"{"thickness":4,"color":"#B45309","caps":"both"}"##;
        let migrated: CursorStyle = serde_json::from_str(legacy).expect("migrates");
        assert_eq!(
            migrated,
            CursorStyle::new(HaloRadius::Medium, "#B45309")
        );
    }

    #[test]
    fn summary_reads_like_the_gui() {
        assert_eq!(
            CursorStyle::new(HaloRadius::Medium, "#2F6FED").summary(),
            "Medium · #2F6FED"
        );
    }
}
