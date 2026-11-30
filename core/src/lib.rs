pub mod caret;
pub mod languages;
pub mod proposals;
pub mod raster;
pub mod settings;
pub mod style;

pub use languages::{describe_layout, detect_from_preload, DetectedLanguage};
pub use proposals::{headline, propose_all, propose_for};
pub use raster::{render, Raster};
pub use settings::{load, save, AppSettings, LanguageProfile, SyncReport};
pub use style::{Caps, CursorStyle, MAX_THICKNESS, MIN_THICKNESS, THICKNESS_STEPS};
