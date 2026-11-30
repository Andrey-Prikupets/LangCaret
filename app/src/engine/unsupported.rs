use langcaret_core::{CursorStyle, DetectedLanguage};

pub const NOT_WINDOWS: &str =
    "LangCaret changes the Windows text cursor. This build was compiled for another platform.";

pub fn supported() -> bool {
    false
}

pub fn enabled_languages() -> Result<Vec<DetectedLanguage>, String> {
    Err(NOT_WINDOWS.to_string())
}

pub fn active_language() -> Option<String> {
    None
}

pub fn install(_style: &CursorStyle) -> Result<(), String> {
    Err(NOT_WINDOWS.to_string())
}

pub fn restore_defaults() -> Result<(), String> {
    Ok(())
}
