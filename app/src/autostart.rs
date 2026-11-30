use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE};
use winreg::RegKey;

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const VALUE: &str = "LangCaret";
pub const LAUNCH_ARG: &str = "--minimized";

/// The Run entry is the source of truth, so the checkbox reflects what Windows
/// will actually do at sign-in.
pub fn is_enabled() -> bool {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(RUN_KEY, KEY_READ)
        .and_then(|key| key.get_value::<String, _>(VALUE))
        .is_ok()
}

fn command() -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|error| error.to_string())?;
    Ok(format!("\"{}\" {LAUNCH_ARG}", exe.display()))
}

pub fn set(enabled: bool) -> Result<(), String> {
    let key = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(RUN_KEY, KEY_WRITE)
        .map_err(|error| format!("Cannot open the Run registry key: {error}"))?;
    if enabled {
        key.set_value(VALUE, &command()?)
            .map_err(|error| format!("Cannot register the sign-in entry: {error}"))
    } else {
        match key.delete_value(VALUE) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(format!("Cannot remove the sign-in entry: {error}")),
        }
    }
}

/// Rewrites an existing entry after the exe moved, without touching the state.
pub fn refresh_path() {
    if is_enabled() {
        let _ = set(true);
    }
}
