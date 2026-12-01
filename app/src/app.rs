use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use langcaret_core::{self, load, save, AppSettings, CursorStyle, LanguageProfile};

use crate::engine;

/// What the caret currently is, for the language in focus. Restored is a
/// deliberate state: the user handed the cursor back and it stays that way
/// until the language or its style changes.
#[derive(Clone, Debug)]
enum Follow {
    Installed { tag: String, style: CursorStyle },
    Restored { tag: String, style: CursorStyle },
}

impl Follow {
    fn is_current(&self, tag: &str, style: &CursorStyle) -> bool {
        let (known_tag, known_style) = match self {
            Follow::Installed { tag, style } | Follow::Restored { tag, style } => (tag, style),
        };
        known_tag == tag && known_style == style
    }
}

/// Everything the window and the watcher thread share: the saved settings, the
/// style Windows is currently carrying, and the last error worth showing.
pub struct AppCtx {
    config_dir: PathBuf,
    settings: Mutex<AppSettings>,
    follow: Mutex<Option<Follow>>,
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
            follow: Mutex::new(None),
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
        {
            let mut settings = self.settings();
            settings.set_style(tag, style)?;
            save(&self.config_dir, &settings).map_err(|error| error.to_string())?;
        }
        self.refresh_active();
        Ok(())
    }

    pub fn set_autostart(&self, enabled: bool) -> Result<(), String> {
        crate::autostart::set(enabled)?;
        self.settings().autostart = enabled;
        self.persist();
        Ok(())
    }

    /// Reads the layout of the focused window and installs that language's
    /// cursor when either the language or its style changed since last time.
    /// Returns true when the window should repaint (the marked row moved).
    pub fn refresh_active(&self) -> bool {
        let Some(tag) = engine::active_language() else {
            return false;
        };

        let style = {
            let mut settings = self.settings();
            let moved = settings.active_tag.as_deref() != Some(tag.as_str());
            if moved {
                settings.active_tag = Some(tag.clone());
            }
            let style = settings.style_for(&tag);
            if moved {
                let _ = save(&self.config_dir, &settings);
            }
            style
        };

        let Some(style) = style else {
            return false;
        };

        {
            let follow = self.follow.lock().unwrap_or_else(|e| e.into_inner());
            if follow
                .as_ref()
                .is_some_and(|state| state.is_current(&tag, &style))
            {
                return false;
            }
        }

        let state = match engine::install(&style) {
            Ok(()) => {
                self.set_error(None);
                Follow::Installed { tag, style }
            }
            Err(error) => {
                // Remembered either way, so a failure does not retry ten times
                // a second; the next change tries again.
                self.set_error(Some(error));
                Follow::Restored { tag, style }
            }
        };
        *self.follow.lock().unwrap_or_else(|e| e.into_inner()) = Some(state);
        true
    }

    /// Hands the caret width and indicator settings back. The watcher leaves
    /// them alone until the language changes or a style is edited again.
    pub fn restore_defaults(&self) {
        if let Err(error) = engine::restore_defaults() {
            self.set_error(Some(error));
        }
        let current = {
            let settings = self.settings();
            settings
                .active_tag
                .as_ref()
                .and_then(|tag| settings.style_for(tag).map(|style| (tag.clone(), style)))
        };
        let state = current.map(|(tag, style)| Follow::Restored { tag, style });
        *self.follow.lock().unwrap_or_else(|e| e.into_inner()) = state;
    }

    /// Startup pass: list the layouts, then colour the caret of the one in use.
    pub fn start(&self) {
        if let Err(error) = self.sync() {
            self.set_error(Some(error));
        }
        self.refresh_active();
    }
}