#[cfg(windows)]
mod windows;
#[cfg(windows)]
#[allow(unused_imports)]
pub use windows::{active_language, enabled_languages, install, restore_defaults, supported};

// On other platforms the binary only reports that it is a Windows app, so the
// engine stand-ins exist for parity rather than for use.
#[cfg(not(windows))]
#[allow(dead_code)]
mod unsupported;
#[cfg(not(windows))]
pub use unsupported::NOT_WINDOWS;
