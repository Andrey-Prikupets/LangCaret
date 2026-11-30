use serde::{Deserialize, Serialize};

pub const MIN_THICKNESS: u8 = 1;
pub const MAX_THICKNESS: u8 = 12;
/// The three weights the GUI offers, thin to thick.
pub const THICKNESS_STEPS: [u8; 3] = [2, 4, 6];
pub const DEFAULT_COLOR: &str = "#101822";

/// The short horizontal bars that make a stick read as a text cursor. The GUI
/// offers these four forms and nothing else, so the shape is an enum rather
/// than two independent flags.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Caps {
    #[default]
    None,
    Top,
    Bottom,
    Both,
}

impl Caps {
    pub const ALL: [Caps; 4] = [Caps::None, Caps::Top, Caps::Bottom, Caps::Both];

    pub fn top(self) -> bool {
        matches!(self, Caps::Top | Caps::Both)
    }

    pub fn bottom(self) -> bool {
        matches!(self, Caps::Bottom | Caps::Both)
    }

    pub fn label(self) -> &'static str {
        match self {
            Caps::None => "stick",
            Caps::Top => "stick + top cap",
            Caps::Bottom => "stick + bottom cap",
            Caps::Both => "stick + both caps",
        }
    }
}

/// The three knobs the user asked for: stick thickness, stick colour and the
/// caps above and below it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CursorStyle {
    pub thickness: u8,
    pub color: String,
    #[serde(default)]
    pub caps: Caps,
}

impl Default for CursorStyle {
    fn default() -> Self {
        Self {
            thickness: THICKNESS_STEPS[0],
            color: DEFAULT_COLOR.to_string(),
            caps: Caps::None,
        }
    }
}

impl CursorStyle {
    pub fn new(thickness: u8, color: &str, caps: Caps) -> Self {
        Self {
            thickness,
            color: color.to_string(),
            caps,
        }
    }

    /// Clamps thickness and normalises the colour so persisted settings and the
    /// renderer always agree on what will be installed.
    pub fn normalized(&self) -> Self {
        Self {
            thickness: self.thickness.clamp(MIN_THICKNESS, MAX_THICKNESS),
            color: if parse_color(&self.color).is_some() {
                normalise_color(&self.color)
            } else {
                DEFAULT_COLOR.to_string()
            },
            caps: self.caps,
        }
    }

    pub fn is_valid(&self) -> bool {
        (MIN_THICKNESS..=MAX_THICKNESS).contains(&self.thickness)
            && parse_color(&self.color).is_some()
    }

    pub fn rgb(&self) -> (u8, u8, u8) {
        parse_color(&self.color).unwrap_or((16, 24, 34))
    }

    pub fn argb(&self) -> u32 {
        let (r, g, b) = self.rgb();
        0xFF00_0000 | ((r as u32) << 16) | ((g as u32) << 8) | b as u32
    }

    pub fn summary(&self) -> String {
        format!(
            "{} px · {} · {}",
            self.thickness,
            normalise_color(&self.color),
            self.caps.label()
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
    fn thickness_is_clamped_into_range() {
        assert_eq!(
            CursorStyle::new(0, "#000000", Caps::None)
                .normalized()
                .thickness,
            MIN_THICKNESS
        );
        assert_eq!(
            CursorStyle::new(200, "#000000", Caps::None)
                .normalized()
                .thickness,
            MAX_THICKNESS
        );
        assert_eq!(
            CursorStyle::new(4, "#000000", Caps::None)
                .normalized()
                .thickness,
            4
        );
    }

    #[test]
    fn colours_are_normalised_and_invalid_ones_fall_back() {
        assert_eq!(normalise_color("2f6fed"), "#2F6FED");
        assert_eq!(normalise_color("#2f6fed"), "#2F6FED");
        assert_eq!(normalise_color("blue").as_str(), DEFAULT_COLOR);
        assert!(CursorStyle::new(2, "nope", Caps::None)
            .normalized()
            .is_valid());
        assert!(!CursorStyle::new(2, "nope", Caps::None).is_valid());
    }

    #[test]
    fn argb_packs_the_colour_opaque() {
        assert_eq!(
            CursorStyle::new(2, "#2F6FED", Caps::None).argb(),
            0xFF2F_6FED
        );
    }

    #[test]
    fn caps_report_which_edges_they_draw() {
        assert!(!Caps::None.top() && !Caps::None.bottom());
        assert!(Caps::Top.top() && !Caps::Top.bottom());
        assert!(!Caps::Bottom.top() && Caps::Bottom.bottom());
        assert!(Caps::Both.top() && Caps::Both.bottom());
    }

    #[test]
    fn caps_survive_a_json_round_trip() {
        let style = CursorStyle::new(4, "#2F6FED", Caps::Bottom);
        let json = serde_json::to_string(&style).expect("serialises");
        assert_eq!(
            json,
            r##"{"thickness":4,"color":"#2F6FED","caps":"bottom"}"##
        );
        let back: CursorStyle = serde_json::from_str(&json).expect("deserialises");
        assert_eq!(back, style);
    }

    #[test]
    fn summary_reads_like_the_gui() {
        assert_eq!(
            CursorStyle::new(4, "#2F6FED", Caps::Both).summary(),
            "4 px · #2F6FED · stick + both caps"
        );
    }
}
