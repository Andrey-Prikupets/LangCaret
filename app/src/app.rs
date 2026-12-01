use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use langcaret_core::{self, load, save, AppSettings, CursorStyle, LanguageProfile};

use crate::engine;

/// Everything the window and the watcher thread share: the saved settings and
/// the last error worth showing.
pub struct AppCtx {
    config_dir: PathBuf,
    settings: Mutex<AppSettings>,
    error: Mutex<Option<String>>,
}

static CTX: OnceLock<Arc<AppCtx>> = OnceLock::new();

pub fn ctx() -> &'static Arc<AppCtx> {
    CTX.get().expect("app state used before it was opened")
}

fn app_data() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(PathBuf::from)
}

fn config_dir() -> PathBuf {
    app_data()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("LangCaret")
}

/// The Tauri build kept its settings under the bundle identifier; a rewrite
/// should not make people redo their styles.
fn legacy_dir() -> Option<PathBuf> {
    Some(app_data()?.join("com.langcaret.windows"))
}

fn read_settings(dir: &Path) -> Option<AppSettings> {
    langcaret_core::settings::settings_path(dir)
        .exists()
        .then(|| load(dir))
}

impl AppCtx {
    pub fn open() -> Arc<AppCtx> {
        let dir = config_dir();
        let mut settings = match read_settings(&dir) {
            Some(settings) => settings,
            None => legacy_dir()
                .and_then(|legacy| read_settings(&legacy))
                .unwrap_or_default(),
        };
        settings.engine_enabled = true;
        settings.autostart = crate::autostart::is_enabled();

        let ctx = Arc::new(Self {
            config_dir: dir,
            error: Mutex::new(None),
            settings: Mutex::new(settings),
        });
        ctx.persist();
        CTX.set(ctx.clone()).ok();
        ctx
    }

    fn persist(&self) {
        let settings = self.settings();
        let _ = save(&self.config_dir, &settings);
    }

    pub fn settings(&self) -> std::sync::MutexGuard<'_, AppSettings> {
        self.settings
            .lock()
            .unwrap_or_else(|error| error.into_inner())
    }

    pub fn profiles(&self) -> Vec<LanguageProfile> {
        self.settings().profiles.clone()
    }

    pub fn profile_count(&self) -> usize {
        self.settings().profiles.len()
    }

    pub fn active_tag(&self) -> Option<String> {
        self.settings().active_tag.clone()
    }

    pub fn error(&self) -> Option<String> {
        self.error
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .clone()
    }

    pub fn set_error(&self, error: Option<String>) {
        *self.error.lock().unwrap_or_else(|e| e.into_inner()) = error;
    }

    /// Reconciles the list with Windows' enabled layouts. New languages arrive
    /// with their proposal already applied.
    pub fn sync(&self) -> Result<(), String> {
        self.sync_if_changed().map(|_| ())
    }

    /// Reconciles the list with Windows' enabled layouts and returns `true`
    /// when the profile list changed on disk.
    pub fn sync_if_changed(&self) -> Result<bool, String> {
        let detected = engine::enabled_languages()?;
        let changed = {
            let mut settings = self.settings();
            let before = settings.profiles.clone();
            settings.sync(&detected);
            let changed = settings.profiles != before;
            if changed {
                save(&self.config_dir, &settings).map_err(|error| error.to_string())?;
            }
            changed
        };
        Ok(changed)
    }

    pub fn set_style(&self, tag: &str, style: &CursorStyle) -> Result<(), String> {
        let mut settings = self.settings();
        settings.set_style(tag, style)?;
        save(&self.config_dir, &settings).map_err(|error| error.to_string())?;
        Ok(())
    }

    pub fn set_enabled(&self, tag: &str, enabled: bool) -> Result<(), String> {
        let mut settings = self.settings();
        settings.set_enabled(tag, enabled)?;
        save(&self.config_dir, &settings).map_err(|error| error.to_string())?;
        Ok(())
    }

    pub fn set_autostart(&self, enabled: bool) -> Result<(), String> {
        crate::autostart::set(enabled)?;
        self.settings().autostart = enabled;
        self.persist();
        Ok(())
    }

    pub fn set_title_pill(&self, enabled: bool) -> Result<(), String> {
        let mut settings = self.settings();
        settings.title_pill = enabled;
        save(&self.config_dir, &settings).map_err(|error| error.to_string())?;
        Ok(())
    }

    /// Reads the layout of the focused control/window and returns `(moved, active_profile)`.
    pub fn refresh_active(&self) -> (bool, Option<(String, CursorStyle)>) {
        let Some(tag) = engine::active_language() else {
            return (false, None);
        };

        let (moved, style) = {
            let mut settings = self.settings();
            let moved = settings.active_tag.as_deref() != Some(tag.as_str());
            if moved {
                settings.active_tag = Some(tag.clone());
                let _ = save(&self.config_dir, &settings);
            }
            let style = settings.style_for(&tag);
            (moved, style)
        };

        (moved, style.map(|s| (tag, s)))
    }

    /// Startup pass: list the enabled layouts and detect the active one.
    pub fn start(&self) {
        if let Err(error) = self.sync() {
            self.set_error(Some(error));
        }
        let _ = self.refresh_active();
    }
}
