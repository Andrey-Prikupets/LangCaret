//! The parts of the Windows caret settings that can be reasoned about without
//! Windows: the colour encoding the registry wants and the accessibility
//! "Configuration" list that has to name the text cursor indicator.

use crate::style::CursorStyle;

/// Windows accepts caret widths from 1 to 20 pixels (the range of
/// Settings > Accessibility > Text cursor > Text cursor thickness).
pub const MIN_CARET_WIDTH: u32 = 1;
pub const MAX_CARET_WIDTH: u32 = 20;

/// The width the text caret gets for a style. The blinking caret is drawn by
/// the system with this width, so it is the system caret width that carries
/// "thickness" - there is no per-application caret bitmap to replace.
pub fn caret_width(style: &CursorStyle) -> u32 {
    (style.normalized().thickness as u32).clamp(MIN_CARET_WIDTH, MAX_CARET_WIDTH)
}

/// Windows stores the text cursor indicator colour as a COLORREF, 0x00BBGGRR.
pub fn colorref(r: u8, g: u8, b: u8) -> u32 {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

/// The registry value for the style's colour. The caret stroke itself is drawn
/// by each application in its own colours; the indicator painted around the
/// caret's ends is the only part of the caret an app may colour.
pub fn indicator_color(style: &CursorStyle) -> u32 {
    let (r, g, b) = style.rgb();
    colorref(r, g, b)
}

/// `HKCU\...\Accessibility\Configuration` is a space separated list of active
/// assistive technologies ("cursorindicator" is the text cursor indicator).
/// Turning the indicator on must keep whatever else the user has running, so
/// this rebuilds the list instead of replacing it.
pub fn configuration_with(current: Option<&str>, token: &str, present: bool) -> String {
    let mut tokens: Vec<&str> = current
        .unwrap_or("")
        .split_whitespace()
        .filter(|existing| *existing != token)
        .collect();
    if present {
        tokens.push(token);
    }
    tokens.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::Caps;

    #[test]
    fn colorref_is_bbggrr() {
        assert_eq!(colorref(0x2F, 0x6F, 0xED), 0x00ED_6F2F);
        assert_eq!(colorref(0xFF, 0x00, 0xBF), 0x00BF_00FF);
        assert_eq!(colorref(0, 0, 0), 0);
    }

    #[test]
    fn indicator_colour_follows_the_style() {
        let style = CursorStyle::new(2, "#2F6FED", Caps::Both);
        assert_eq!(indicator_color(&style), colorref(0x2F, 0x6F, 0xED));
    }

    #[test]
    fn caret_width_tracks_thickness_inside_windows_limits() {
        assert_eq!(caret_width(&CursorStyle::new(1, "#000000", Caps::None)), 1);
        assert_eq!(caret_width(&CursorStyle::new(6, "#000000", Caps::None)), 6);
        assert_eq!(caret_width(&CursorStyle::new(12, "#000000", Caps::None)), 12);
        // out of range styles are clamped before they reach the system
        assert_eq!(caret_width(&CursorStyle::new(0, "#000000", Caps::None)), 1);
        assert_eq!(caret_width(&CursorStyle::new(99, "#000000", Caps::None)), 12);
    }

    #[test]
    fn configuration_keeps_other_assistive_technologies() {
        assert_eq!(configuration_with(None, "cursorindicator", true), "cursorindicator");
        assert_eq!(
            configuration_with(Some("magnifier"), "cursorindicator", true),
            "magnifier cursorindicator"
        );
        assert_eq!(
            configuration_with(Some("cursorindicator"), "cursorindicator", true),
            "cursorindicator"
        );
        assert_eq!(
            configuration_with(Some("magnifier cursorindicator"), "cursorindicator", false),
            "magnifier"
        );
        assert_eq!(configuration_with(Some("cursorindicator"), "cursorindicator", false), "");
        assert_eq!(configuration_with(Some("  "), "cursorindicator", false), "");
    }
}