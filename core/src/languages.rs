use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectedLanguage {
    /// BCP 47 tag, e.g. `en-US`.
    pub tag: String,
    pub native_name: String,
    pub english_name: String,
    /// The Windows layout id as stored in the registry, e.g. `00000409`.
    pub layout_id: String,
}

/// Maps a Windows LANGID to a tag plus the names the GUI shows.
struct Entry {
    langid: u32,
    tag: &'static str,
    english: &'static str,
    native: &'static str,
}

const TABLE: &[Entry] = &[
    Entry {
        langid: 0x0409,
        tag: "en-US",
        english: "English (United States)",
        native: "English (United States)",
    },
    Entry {
        langid: 0x0809,
        tag: "en-GB",
        english: "English (United Kingdom)",
        native: "English (United Kingdom)",
    },
    Entry {
        langid: 0x0C09,
        tag: "en-AU",
        english: "English (Australia)",
        native: "English (Australia)",
    },
    Entry {
        langid: 0x1009,
        tag: "en-CA",
        english: "English (Canada)",
        native: "English (Canada)",
    },
    Entry {
        langid: 0x1809,
        tag: "en-IE",
        english: "English (Ireland)",
        native: "English (Ireland)",
    },
    Entry {
        langid: 0x040A,
        tag: "es-ES",
        english: "Spanish (Spain)",
        native: "Español (España)",
    },
    Entry {
        langid: 0x0C0A,
        tag: "es-ES",
        english: "Spanish (Spain)",
        native: "Español (España)",
    },
    Entry {
        langid: 0x080A,
        tag: "es-MX",
        english: "Spanish (Mexico)",
        native: "Español (México)",
    },
    Entry {
        langid: 0x2C0A,
        tag: "es-AR",
        english: "Spanish (Argentina)",
        native: "Español (Argentina)",
    },
    Entry {
        langid: 0x040C,
        tag: "fr-FR",
        english: "French (France)",
        native: "Français (France)",
    },
    Entry {
        langid: 0x0C0C,
        tag: "fr-CA",
        english: "French (Canada)",
        native: "Français (Canada)",
    },
    Entry {
        langid: 0x0407,
        tag: "de-DE",
        english: "German (Germany)",
        native: "Deutsch (Deutschland)",
    },
    Entry {
        langid: 0x0C07,
        tag: "de-AT",
        english: "German (Austria)",
        native: "Deutsch (Österreich)",
    },
    Entry {
        langid: 0x0410,
        tag: "it-IT",
        english: "Italian (Italy)",
        native: "Italiano (Italia)",
    },
    Entry {
        langid: 0x0416,
        tag: "pt-BR",
        english: "Portuguese (Brazil)",
        native: "Português (Brasil)",
    },
    Entry {
        langid: 0x0816,
        tag: "pt-PT",
        english: "Portuguese (Portugal)",
        native: "Português (Portugal)",
    },
    Entry {
        langid: 0x0413,
        tag: "nl-NL",
        english: "Dutch (Netherlands)",
        native: "Nederlands (Nederland)",
    },
    Entry {
        langid: 0x0415,
        tag: "pl-PL",
        english: "Polish (Poland)",
        native: "Polski (Polska)",
    },
    Entry {
        langid: 0x0419,
        tag: "ru-RU",
        english: "Russian (Russia)",
        native: "Русский (Россия)",
    },
    Entry {
        langid: 0x0422,
        tag: "uk-UA",
        english: "Ukrainian (Ukraine)",
        native: "Українська (Україна)",
    },
    Entry {
        langid: 0x0405,
        tag: "cs-CZ",
        english: "Czech (Czechia)",
        native: "Čeština (Česko)",
    },
    Entry {
        langid: 0x041B,
        tag: "sk-SK",
        english: "Slovak (Slovakia)",
        native: "Slovenčina (Slovensko)",
    },
    Entry {
        langid: 0x0424,
        tag: "sl-SI",
        english: "Slovenian (Slovenia)",
        native: "Slovenščina (Slovenija)",
    },
    Entry {
        langid: 0x041A,
        tag: "hr-HR",
        english: "Croatian (Croatia)",
        native: "Hrvatski (Hrvatska)",
    },
    Entry {
        langid: 0x0418,
        tag: "ro-RO",
        english: "Romanian (Romania)",
        native: "Română (România)",
    },
    Entry {
        langid: 0x040E,
        tag: "hu-HU",
        english: "Hungarian (Hungary)",
        native: "Magyar (Magyarország)",
    },
    Entry {
        langid: 0x0408,
        tag: "el-GR",
        english: "Greek (Greece)",
        native: "Ελληνικά (Ελλάδα)",
    },
    Entry {
        langid: 0x041F,
        tag: "tr-TR",
        english: "Turkish (Türkiye)",
        native: "Türkçe (Türkiye)",
    },
    Entry {
        langid: 0x0411,
        tag: "ja-JP",
        english: "Japanese (Japan)",
        native: "日本語 (日本)",
    },
    Entry {
        langid: 0x0412,
        tag: "ko-KR",
        english: "Korean (Korea)",
        native: "한국어 (대한민국)",
    },
    Entry {
        langid: 0x0804,
        tag: "zh-CN",
        english: "Chinese (Simplified, China)",
        native: "中文 (中国)",
    },
    Entry {
        langid: 0x0404,
        tag: "zh-TW",
        english: "Chinese (Traditional, Taiwan)",
        native: "中文 (台灣)",
    },
    Entry {
        langid: 0x0C04,
        tag: "zh-HK",
        english: "Chinese (Traditional, Hong Kong)",
        native: "中文 (香港)",
    },
    Entry {
        langid: 0x0401,
        tag: "ar-SA",
        english: "Arabic (Saudi Arabia)",
        native: "العربية (السعودية)",
    },
    Entry {
        langid: 0x040D,
        tag: "he-IL",
        english: "Hebrew (Israel)",
        native: "עברית (ישראל)",
    },
    Entry {
        langid: 0x0439,
        tag: "hi-IN",
        english: "Hindi (India)",
        native: "हिन्दी (भारत)",
    },
    Entry {
        langid: 0x041D,
        tag: "sv-SE",
        english: "Swedish (Sweden)",
        native: "Svenska (Sverige)",
    },
    Entry {
        langid: 0x0406,
        tag: "da-DK",
        english: "Danish (Denmark)",
        native: "Dansk (Danmark)",
    },
    Entry {
        langid: 0x040B,
        tag: "fi-FI",
        english: "Finnish (Finland)",
        native: "Suomi (Suomi)",
    },
    Entry {
        langid: 0x0414,
        tag: "nb-NO",
        english: "Norwegian Bokmål (Norway)",
        native: "Norsk bokmål (Norge)",
    },
    Entry {
        langid: 0x041E,
        tag: "th-TH",
        english: "Thai (Thailand)",
        native: "ไทย (ประเทศไทย)",
    },
    Entry {
        langid: 0x042A,
        tag: "vi-VN",
        english: "Vietnamese (Vietnam)",
        native: "Tiếng Việt (Việt Nam)",
    },
    Entry {
        langid: 0x0421,
        tag: "id-ID",
        english: "Indonesian (Indonesia)",
        native: "Bahasa Indonesia (Indonesia)",
    },
    Entry {
        langid: 0x043E,
        tag: "ms-MY",
        english: "Malay (Malaysia)",
        native: "Bahasa Melayu (Malaysia)",
    },
    Entry {
        langid: 0x0402,
        tag: "bg-BG",
        english: "Bulgarian (Bulgaria)",
        native: "Български (България)",
    },
    Entry {
        langid: 0x0423,
        tag: "be-BY",
        english: "Belarusian (Belarus)",
        native: "Беларуская (Беларусь)",
    },
    Entry {
        langid: 0x0425,
        tag: "et-EE",
        english: "Estonian (Estonia)",
        native: "Eesti (Eesti)",
    },
    Entry {
        langid: 0x0426,
        tag: "lv-LV",
        english: "Latvian (Latvia)",
        native: "Latviešu (Latvija)",
    },
    Entry {
        langid: 0x0427,
        tag: "lt-LT",
        english: "Lithuanian (Lithuania)",
        native: "Lietuvių (Lietuva)",
    },
    Entry {
        langid: 0x0436,
        tag: "af-ZA",
        english: "Afrikaans (South Africa)",
        native: "Afrikaans (Suid-Afrika)",
    },
    Entry {
        langid: 0x0450,
        tag: "mn-MN",
        english: "Mongolian (Mongolia)",
        native: "Монгол (Монгол)",
    },
    Entry {
        langid: 0x0441,
        tag: "sw-KE",
        english: "Swahili (Kenya)",
        native: "Kiswahili (Kenya)",
    },
];

const GENERIC: &[(u32, &str, &str, &str)] = &[
    (0x01, "ar", "Arabic", "العربية"),
    (0x02, "bg", "Bulgarian", "Български"),
    (0x05, "cs", "Czech", "Čeština"),
    (0x06, "da", "Danish", "Dansk"),
    (0x07, "de", "German", "Deutsch"),
    (0x08, "el", "Greek", "Ελληνικά"),
    (0x09, "en", "English", "English"),
    (0x0A, "es", "Spanish", "Español"),
    (0x0B, "fi", "Finnish", "Suomi"),
    (0x0C, "fr", "French", "Français"),
    (0x0D, "he", "Hebrew", "עברית"),
    (0x0E, "hu", "Hungarian", "Magyar"),
    (0x10, "it", "Italian", "Italiano"),
    (0x11, "ja", "Japanese", "日本語"),
    (0x12, "ko", "Korean", "한국어"),
    (0x13, "nl", "Dutch", "Nederlands"),
    (0x14, "no", "Norwegian", "Norsk"),
    (0x15, "pl", "Polish", "Polski"),
    (0x16, "pt", "Portuguese", "Português"),
    (0x18, "ro", "Romanian", "Română"),
    (0x19, "ru", "Russian", "Русский"),
    (0x1A, "hr", "Croatian", "Hrvatski"),
    (0x1B, "sk", "Slovak", "Slovenčina"),
    (0x1F, "tr", "Turkish", "Türkçe"),
    (0x21, "id", "Indonesian", "Bahasa Indonesia"),
    (0x22, "uk", "Ukrainian", "Українська"),
    (0x23, "be", "Belarusian", "Беларуская"),
    (0x24, "sl", "Slovenian", "Slovenščina"),
    (0x25, "et", "Estonian", "Eesti"),
    (0x26, "lv", "Latvian", "Latviešu"),
    (0x27, "lt", "Lithuanian", "Lietuvių"),
    (0x2A, "vi", "Vietnamese", "Tiếng Việt"),
    (0x36, "af", "Afrikaans", "Afrikaans"),
    (0x39, "hi", "Hindi", "हिन्दी"),
    (0x3E, "ms", "Malay", "Bahasa Melayu"),
    (0x41, "sw", "Swahili", "Kiswahili"),
    (0x50, "mn", "Mongolian", "Монгол"),
];

/// A registry entry such as `00000409`, `d0010409` (IME) or `00010409`
/// (Dvorak). The low 16 bits are the LANGID.
pub fn parse_layout_value(raw: &str) -> Option<u32> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 8 || !trimmed.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let value = u32::from_str_radix(trimmed, 16).ok()?;
    Some(value & 0xFFFF)
}

pub fn describe_layout(raw: &str) -> Option<DetectedLanguage> {
    let langid = parse_layout_value(raw)?;
    let layout_id = format!("{:08x}", layout_from(raw, langid));
    let entry = TABLE.iter().find(|entry| entry.langid == langid);
    let (tag, english, native) = match entry {
        Some(entry) => (
            entry.tag.to_string(),
            entry.english.to_string(),
            entry.native.to_string(),
        ),
        None => {
            let primary = langid & 0x03FF;
            match GENERIC.iter().find(|entry| entry.0 == primary) {
                Some(entry) => (
                    format!("{}-{:04X}", entry.1, langid),
                    format!("{} (0x{langid:04x})", entry.2),
                    entry.3.to_string(),
                ),
                None => (
                    format!("locale-{langid:04x}"),
                    format!("Locale 0x{langid:04x}"),
                    format!("Locale 0x{langid:04x}"),
                ),
            }
        }
    };
    Some(DetectedLanguage {
        tag,
        native_name: native,
        english_name: english,
        layout_id,
    })
}

fn layout_from(raw: &str, langid: u32) -> u32 {
    let trimmed = raw.trim();
    if trimmed.len() == 8 {
        // keep the high word: distinguishes IME (d0010409) and variant layouts
        u32::from_str_radix(trimmed, 16).unwrap_or(langid << 16)
    } else {
        langid << 16
    }
}

/// Turns the `HKCU\Keyboard Layout\Preload` values into one entry per language,
/// in the order Windows lists them (the first is the default).
pub fn detect_from_preload(values: &[String]) -> Vec<DetectedLanguage> {
    let mut out: Vec<DetectedLanguage> = Vec::new();
    for value in values {
        let Some(language) = describe_layout(value) else {
            continue;
        };
        if !out.iter().any(|existing| existing.tag == language.tag) {
            out.push(language);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_and_spanish_layouts_resolve() {
        let en = describe_layout("00000409").unwrap();
        assert_eq!(en.tag, "en-US");
        assert_eq!(en.english_name, "English (United States)");
        let es = describe_layout("00000c0a").unwrap();
        assert_eq!(es.tag, "es-ES");
        assert_eq!(es.native_name, "Español (España)");
    }

    #[test]
    fn ime_and_variant_high_word_are_preserved_but_langid_drives_the_name() {
        let japanese_ime = describe_layout("d0010411").unwrap();
        assert_eq!(japanese_ime.tag, "ja-JP");
        assert_eq!(japanese_ime.layout_id, "d0010411");
        let dvorak = describe_layout("00010409").unwrap();
        assert_eq!(dvorak.tag, "en-US");
    }

    #[test]
    fn unknown_langids_fall_back_to_a_readable_label() {
        let unknown = describe_layout("0000FF7F").unwrap();
        assert_eq!(unknown.tag, "locale-ff7f");
        assert_eq!(unknown.english_name, "Locale 0xff7f");
        let generic = describe_layout("00001809"); // en-IE is in the table
        assert_eq!(generic.unwrap().tag, "en-IE");
    }

    #[test]
    fn malformed_values_are_rejected() {
        assert!(parse_layout_value("").is_none());
        assert!(parse_layout_value("zzzz").is_none());
        assert!(parse_layout_value("000004091").is_none());
    }

    #[test]
    fn preload_list_keeps_order_and_drops_duplicate_tags() {
        let values = vec![
            "00000409".to_string(),
            "0000040a".to_string(),
            "00000c0a".to_string(),
            "d0010409".to_string(),
            "00000411".to_string(),
        ];
        let detected = detect_from_preload(&values);
        let tags: Vec<&str> = detected.iter().map(|d| d.tag.as_str()).collect();
        assert_eq!(tags, vec!["en-US", "es-ES", "ja-JP"]);
    }
}
