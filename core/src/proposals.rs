use crate::languages::DetectedLanguage;
use crate::style::{CursorStyle, HaloRadius};

/// Distinct colours cycled across detected languages.
pub const PALETTE: &[&str] = &[
    "#2F6FED", "#0E7490", "#B45309", "#9F1239", "#4D7C0F", "#7C3AED", "#BE185D", "#101822",
];

pub fn propose_for(index: usize) -> CursorStyle {
    let color = PALETTE[index % PALETTE.len()];
    CursorStyle::new(HaloRadius::Medium, color)
}

pub fn propose_all(detected: &[DetectedLanguage]) -> Vec<(String, CursorStyle)> {
    detected
        .iter()
        .enumerate()
        .map(|(index, language)| (language.tag.clone(), propose_for(index)))
        .collect()
}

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
    let size = style.radius.label().to_ascii_lowercase();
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
    format!("{size} {colour}")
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
    fn each_language_gets_a_distinct_colour() {
        let langs = detected(&[("en-US", "0409"), ("es-ES", "0c0a"), ("ru-RU", "0419")]);
        let proposed = propose_all(&langs);
        assert_eq!(proposed[0].1.color, PALETTE[0]);
        assert_eq!(proposed[1].1.color, PALETTE[1]);
        assert_eq!(proposed[2].1.color, PALETTE[2]);
        assert!(proposed.iter().all(|(_, s)| s.radius == HaloRadius::Medium));
    }

    #[test]
    fn headline_formats_nicely() {
        let langs = detected(&[("en-US", "0409"), ("es-ES", "0c0a")]);
        let proposed = propose_all(&langs);
        assert_eq!(headline(&proposed), "Medium blue for EN, medium teal for ES.");
    }
}
