use crate::languages::DetectedLanguage;
use crate::style::{Caps, CursorStyle, THICKNESS_STEPS};

/// Ink for the first language, then one colour per additional language so the
/// cursor changes both weight and colour when the user switches.
pub const PALETTE: &[&str] = &[
    "#101822", "#2F6FED", "#0E7490", "#B45309", "#9F1239", "#4D7C0F", "#7C3AED", "#BE185D",
];

/// Later languages cycle through the capped forms so the marks never repeat on
/// the two cursors the user is most likely to compare.
pub const CAPS_CYCLE: [Caps; 3] = [Caps::Both, Caps::Top, Caps::Bottom];

/// The proposal for the language at `index` in the detected list. The three
/// weights the GUI offers are handed out in order (so the second language is
/// twice as thick as the first), then cycled; the colour and the form move on
/// as well so no two neighbouring cursors look alike.
pub fn propose_for(index: usize) -> CursorStyle {
    let thickness = THICKNESS_STEPS[index % THICKNESS_STEPS.len()];
    let color = PALETTE[index % PALETTE.len()];
    let caps = if index == 0 {
        Caps::None
    } else {
        CAPS_CYCLE[(index - 1) % CAPS_CYCLE.len()]
    };
    CursorStyle::new(thickness, color, caps)
}

pub fn propose_all(detected: &[DetectedLanguage]) -> Vec<(String, CursorStyle)> {
    detected
        .iter()
        .enumerate()
        .map(|(index, language)| (language.tag.clone(), propose_for(index)))
        .collect()
}

/// A short natural sentence for the suggestion banner, e.g.
/// "Thin black for EN, bold blue for ES."
pub fn headline(styled: &[(String, CursorStyle)]) -> String {
    if styled.is_empty() {
        return "No languages detected yet.".to_string();
    }
    let parts: Vec<String> = styled
        .iter()
        .map(|(tag, style)| format!("{} for {}", describe(style), short_code(tag)))
        .collect();
    format!("{}.", capitalise(&parts.join(", ")))
}

fn describe(style: &CursorStyle) -> String {
    let weight = match style.thickness {
        0..=2 => "thin",
        3..=4 => "medium",
        _ => "thick",
    };
    let colour = match style.color.to_ascii_uppercase().as_str() {
        "#101822" => "black",
        "#2F6FED" => "blue",
        "#0E7490" => "teal",
        "#B45309" => "amber",
        "#9F1239" => "rose",
        "#4D7C0F" => "olive",
        "#7C3AED" => "violet",
        "#BE185D" => "pink",
        _ => "custom",
    };
    format!("{weight} {colour}")
}

fn short_code(tag: &str) -> String {
    tag.split(['-', '_'])
        .next()
        .unwrap_or(tag)
        .to_ascii_uppercase()
}

fn capitalise(value: &str) -> String {
    let mut chars = value.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn detected(pairs: &[(&str, &str)]) -> Vec<DetectedLanguage> {
        pairs
            .iter()
            .map(|(tag, layout)| DetectedLanguage {
                tag: tag.to_string(),
                native_name: tag.to_string(),
                english_name: tag.to_string(),
                layout_id: layout.to_string(),
            })
            .collect()
    }

    #[test]
    fn first_language_is_a_plain_black_stick() {
        let style = propose_for(0);
        assert_eq!(style.thickness, 2);
        assert_eq!(style.color, "#101822");
        assert_eq!(style.caps, Caps::None);
    }

    #[test]
    fn second_language_is_twice_as_thick_blue_with_both_caps() {
        let first = propose_for(0);
        let second = propose_for(1);
        assert_eq!(second.thickness, first.thickness * 2);
        assert_eq!(second.color, "#2F6FED");
        assert_eq!(second.caps, Caps::Both);
    }

    #[test]
    fn thickness_cycles_through_the_three_gui_steps() {
        let widths: Vec<u8> = (0..9).map(|i| propose_for(i).thickness).collect();
        assert_eq!(widths, [2, 4, 6, 2, 4, 6, 2, 4, 6]);
        assert!(widths.iter().all(|w| THICKNESS_STEPS.contains(w)));
    }

    #[test]
    fn caps_cycle_starts_with_both_and_wraps_after_three_languages() {
        let caps: Vec<Caps> = (1..5).map(|i| propose_for(i).caps).collect();
        assert_eq!(caps, [Caps::Both, Caps::Top, Caps::Bottom, Caps::Both]);
    }

    #[test]
    fn neighbouring_languages_never_look_alike() {
        for i in 1..16 {
            let a = propose_for(i);
            let b = propose_for(i + 1);
            assert!(a != b, "languages {i} and {} must differ", i + 1);
        }
    }

    #[test]
    fn proposals_follow_the_detected_order() {
        let list = detected(&[("en-US", "00000409"), ("es-ES", "00000c0a")]);
        let proposals = propose_all(&list);
        assert_eq!(proposals[0].0, "en-US");
        assert_eq!(proposals[1].1.color, "#2F6FED");
        assert_eq!(
            headline(&proposals),
            "Thin black for EN, medium blue for ES."
        );
    }

    #[test]
    fn headline_of_nothing_is_stated_plainly() {
        assert_eq!(headline(&[]), "No languages detected yet.");
    }
}
