use std::ffi::c_void;
use std::sync::Mutex;

use langcaret_core::{caret, CursorStyle, DetectedLanguage};
use windows::Win32::UI::Input::KeyboardAndMouse::GetKeyboardLayout;
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowThreadProcessId, SystemParametersInfoW,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SPI_GETCARETWIDTH, SPI_SETCARETWIDTH, SPIF_SENDCHANGE,
    SPIF_UPDATEINIFILE,
};
use winreg::enums::{HKEY_CURRENT_USER, KEY_READ};
use winreg::types::FromRegValue;
use winreg::RegKey;

const INDICATOR_KEY: &str = r"Software\Microsoft\Accessibility\CursorIndicator";
const INDICATOR_COLOUR: &str = "IndicatorColor";
const ACCESSIBILITY_KEY: &str = r"Software\Microsoft\Windows NT\CurrentVersion\Accessibility";
const CONFIGURATION: &str = "Configuration";
const INDICATOR_AT: &str = "cursorindicator";

/// What Windows carried before LangCaret touched it, so `restore_defaults` can
/// hand the user's own caret settings back.
#[derive(Clone)]
struct Snapshot {
    caret_width: u32,
    indicator_colour: Option<u32>,
    configuration: Option<String>,
}

static ORIGINAL: Mutex<Option<Snapshot>> = Mutex::new(None);

#[allow(dead_code)]
pub fn supported() -> bool {
    true
}

/// HKCU\Keyboard Layout\Preload holds one value per enabled input language,
/// numbered in Windows' own order (1 is the default at sign-in).
fn preload_values() -> Vec<String> {
    let Ok(key) = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(r"Keyboard Layout\Preload", KEY_READ)
    else {
        return Vec::new();
    };
    let mut entries: Vec<(u32, String)> = key
        .enum_values()
        .filter_map(|value| {
            let (name, data) = value.ok()?;
            let index = name.parse::<u32>().ok()?;
            let raw = String::from_reg_value(&data).ok()?;
            Some((index, raw))
        })
        .collect();
    entries.sort_by_key(|entry| entry.0);
    entries.into_iter().map(|(_, raw)| raw).collect()
}

pub fn enabled_languages() -> Result<Vec<DetectedLanguage>, String> {
    let values = preload_values();
    let languages = langcaret_core::detect_from_preload(&values);
    if languages.is_empty() {
        Err("Windows reported no keyboard layouts in HKCU\\Keyboard Layout\\Preload".to_string())
    } else {
        Ok(languages)
    }
}

/// The layout of the window the user is typing into, which is what Windows
/// itself switches on Win+Space.
pub fn active_language() -> Option<String> {
    unsafe {
        let foreground = GetForegroundWindow();
        if foreground.0.is_null() {
            return None;
        }
        let thread = GetWindowThreadProcessId(foreground, None);
        let layout = GetKeyboardLayout(thread);
        let langid = (layout.0 as usize as u32) & 0xFFFF;
        langcaret_core::describe_layout(&format!("{langid:08x}")).map(|language| language.tag)
    }
}

/// Applies a language's style to the blinking text caret. The caret is drawn by
/// each application from the system caret width, so thickness is a system
/// setting (`SPI_SETCARETWIDTH`, delivered to running apps as WM_SETTINGCHANGE).
/// The caret's own stroke colour belongs to the application and cannot be set
/// from outside it; the colour goes to the text cursor indicator, the coloured
/// marks Windows paints at the caret's ends.
pub fn install(style: &CursorStyle) -> Result<(), String> {
    remember_original();
    let style = style.normalized();
    set_caret_width(caret::caret_width(&style))?;
    apply_indicator(&style)
}

/// Puts the caret width, the indicator colour and the accessibility list back
/// the way they were before the first install.
pub fn restore_defaults() -> Result<(), String> {
    let original = ORIGINAL
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .clone();
    let Some(original) = original else {
        return Ok(());
    };

    set_caret_width(original.caret_width)?;

    let key = indicator_key()?;
    match original.indicator_colour {
        Some(colour) => key
            .set_value(INDICATOR_COLOUR, &colour)
            .map_err(|error| format!("could not write {INDICATOR_COLOUR}: {error}"))?,
        None => {
            let _ = key.delete_value(INDICATOR_COLOUR);
        }
    }
    if read_configuration().as_deref() != original.configuration.as_deref() {
        write_configuration(original.configuration.as_deref())?;
    }

    *ORIGINAL.lock().unwrap_or_else(|error| error.into_inner()) = None;
    Ok(())
}

fn remember_original() {
    let mut slot = ORIGINAL.lock().unwrap_or_else(|error| error.into_inner());
    if slot.is_none() {
        *slot = Some(Snapshot {
            caret_width: system_caret_width(),
            indicator_colour: read_indicator_colour(),
            configuration: read_configuration(),
        });
    }
}

fn apply_indicator(style: &CursorStyle) -> Result<(), String> {
    let key = indicator_key()?;
    key.set_value(INDICATOR_COLOUR, &caret::indicator_color(style))
        .map_err(|error| format!("could not write {INDICATOR_COLOUR}: {error}"))?;

    // Windows only paints the indicator when its accessibility list names it.
    // That list is read at sign-in, so the marks appear after the next one.
    let current = read_configuration();
    let wanted = caret::configuration_with(current.as_deref(), INDICATOR_AT, true);
    if current.as_deref() != Some(wanted.as_str()) {
        write_configuration(Some(&wanted))?;
    }
    Ok(())
}

fn system_caret_width() -> u32 {
    let mut width: u32 = 0;
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_GETCARETWIDTH,
            0,
            Some(&mut width as *mut u32 as *mut c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
    }
    width.max(caret::MIN_CARET_WIDTH)
}

fn set_caret_width(width: u32) -> Result<(), String> {
    unsafe {
        SystemParametersInfoW(
            SPI_SETCARETWIDTH,
            0,
            Some(width as usize as *mut c_void),
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        )
        .map_err(|error| format!("SystemParametersInfo(SPI_SETCARETWIDTH) failed: {error}"))
    }
}

fn indicator_key() -> Result<RegKey, String> {
    RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey(INDICATOR_KEY)
        .map(|(key, _)| key)
        .map_err(|error| format!("could not open HKCU\\{INDICATOR_KEY}: {error}"))
}

fn read_indicator_colour() -> Option<u32> {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(INDICATOR_KEY, KEY_READ)
        .ok()?
        .get_value(INDICATOR_COLOUR)
        .ok()
}

fn read_configuration() -> Option<String> {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(ACCESSIBILITY_KEY, KEY_READ)
        .ok()?
        .get_value(CONFIGURATION)
        .ok()
}

fn write_configuration(value: Option<&str>) -> Result<(), String> {
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey(ACCESSIBILITY_KEY)
        .map_err(|error| format!("could not open HKCU\\{ACCESSIBILITY_KEY}: {error}"))?;
    match value {
        Some(text) => key
            .set_value(CONFIGURATION, &text.to_string())
            .map_err(|error| format!("could not write {CONFIGURATION}: {error}")),
        None => {
            let _ = key.delete_value(CONFIGURATION);
            Ok(())
        }
    }
}
