use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::languages::DetectedLanguage;
use crate::proposals::propose_for;
use crate::style::CursorStyle;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LanguageProfile {
    pub tag: String,
    pub native_name: String,
    pub english_name: String,
    pub layout_id: String,
    /// What the app installs for this language.
    pub style: CursorStyle,
    /// What the app suggested; kept so "edited" and "reset" have a meaning.
    pub suggested: CursorStyle,
    pub enabled: bool,
}

impl LanguageProfile {
    pub fn is_edited(&self) -> bool {
        self.style != self.suggested
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    pub profiles: Vec<LanguageProfile>,
    /// Start with Windows (the registry Run entry is the source of truth; this
    /// mirrors what the app last asked for).
    pub autostart: bool,
    /// Whether the cursor engine reacts to layout switches.
    pub engine_enabled: bool,
    /// Show a title-bar pill when caret coordinates are not available.
    pub title_pill: bool,
    pub active_tag: Option<String>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            profiles: Vec::new(),
            autostart: true,
            engine_enabled: true,
            title_pill: false,
            active_tag: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct SyncReport {
    pub added: usize,
    pub removed: usize,
}

impl AppSettings {
    /// Reconciles the saved profiles with what Windows currently reports.
    /// Saved styles survive upgrades, new languages arrive with a proposal, and
    /// languages removed from Windows leave the list.
    pub fn sync(&mut self, detected: &[DetectedLanguage]) -> SyncReport {
        let mut report = SyncReport::default();
        let mut next: Vec<LanguageProfile> = Vec::with_capacity(detected.len());
        for (index, language) in detected.iter().enumerate() {
            match self.profiles.iter().find(|p| p.tag == language.tag) {
                Some(existing) => {
                    let mut profile = existing.clone();
                    profile.native_name = language.native_name.clone();
                    profile.english_name = language.english_name.clone();
                    profile.layout_id = language.layout_id.clone();
                    next.push(profile);
                }
                None => {
                    let proposal = propose_for(index);
                    let profile = LanguageProfile {
                        tag: language.tag.clone(),
                        native_name: language.native_name.clone(),
                        english_name: language.english_name.clone(),
                        layout_id: language.layout_id.clone(),
                        style: proposal.clone(),
                        suggested: proposal,
                        enabled: false,
                    };
                    report.added += 1;
                    next.push(profile);
                }
            }
        }
        report.removed = self
            .profiles
            .iter()
            .filter(|p| !detected.iter().any(|d| d.tag == p.tag))
            .count();
        self.profiles = next;
        if let Some(active) = &self.active_tag {
            if !self.profiles.iter().any(|p| &p.tag == active) {
                self.active_tag = None;
            }
        }
        report
    }

    pub fn set_style(&mut self, tag: &str, style: &CursorStyle) -> Result<(), String> {
        let Some(profile) = self.profiles.iter_mut().find(|p| p.tag == tag) else {
            return Err(format!("No language profile for {tag}"));
        };
        profile.style = style.normalized();
        Ok(())
    }

    pub fn reset_style(&mut self, tag: &str) -> Result<(), String> {
        let Some(profile) = self.profiles.iter_mut().find(|p| p.tag == tag) else {
            return Err(format!("No language profile for {tag}"));
        };
        profile.style = profile.suggested.clone();
        Ok(())
    }

    pub fn set_enabled(&mut self, tag: &str, enabled: bool) -> Result<(), String> {
        let Some(profile) = self.profiles.iter_mut().find(|p| p.tag == tag) else {
            return Err(format!("No language profile for {tag}"));
        };
        profile.enabled = enabled;
        Ok(())
    }

    /// Applies every outstanding suggestion in one pass. Returns how many
    /// profiles changed.
    pub fn accept_all(&mut self) -> usize {
        let mut changed = 0;
        for profile in self.profiles.iter_mut() {
            if profile.is_edited() {
                profile.style = profile.suggested.clone();
                changed += 1;
            }
        }
        changed
    }

    pub fn edited_count(&self) -> usize {
        self.profiles.iter().filter(|p| p.is_edited()).count()
    }

    pub fn style_for(&self, tag: &str) -> Option<CursorStyle> {
        self.profiles
            .iter()
            .find(|p| p.tag == tag && p.enabled)
            .map(|p| p.style.clone())
    }
}

pub fn settings_path(config_dir: &Path) -> PathBuf {
    config_dir.join("settings.json")
}

pub fn load(config_dir: &Path) -> AppSettings {
    let path = settings_path(config_dir);
    let Ok(text) = fs::read_to_string(&path) else {
        return AppSettings::default();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

pub fn save(config_dir: &Path, settings: &AppSettings) -> std::io::Result<()> {
    fs::create_dir_all(config_dir)?;
    let path = settings_path(config_dir);
    let temp = path.with_extension("json.tmp");
    let body = serde_json::to_vec_pretty(settings)
        .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error))?;
    {
        let mut file = fs::File::create(&temp)?;
        file.write_all(&body)?;
        file.sync_all()?;
    }
    fs::rename(&temp, &path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::languages::detect_from_preload;
    use crate::style::HaloRadius;
    use tempfile::TempDir;

    fn detected(values: &[&str]) -> Vec<DetectedLanguage> {
        detect_from_preload(&values.iter().map(|v| v.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn sync_creates_profiles_with_proposals() {
        let mut settings = AppSettings::default();
        let report = settings.sync(&detected(&["00000409", "00000c0a"]));
        assert_eq!(report.added, 2);
        assert_eq!(settings.profiles.len(), 2);
        assert_eq!(settings.profiles[0].tag, "en-US");
        assert_eq!(settings.profiles[0].style.radius, HaloRadius::Medium);
        assert_eq!(settings.profiles[1].style.color, "#0E7490");
        assert_eq!(settings.edited_count(), 0);
    }

    #[test]
    fn sync_keeps_user_edits_and_adds_new_languages() {
        let mut settings = AppSettings::default();
        settings.sync(&detected(&["00000409"]));
        let custom = CursorStyle::new(HaloRadius::Large, "#B45309");
        settings.set_style("en-US", &custom).unwrap();
        assert_eq!(settings.edited_count(), 1);

        let report = settings.sync(&detected(&["00000409", "00001809", "00000411"]));
        assert_eq!(report.added, 2, "en-GB and ja-JP are new");
        assert_eq!(settings.profiles[0].style, custom);
        assert!(settings.profiles[0].is_edited());
    }

    #[test]
    fn sync_drops_languages_removed_in_windows_and_clears_active() {
        let mut settings = AppSettings::default();
        settings.sync(&detected(&["00000409", "00000c0a"]));
        settings.active_tag = Some("es-ES".to_string());
        let report = settings.sync(&detected(&["00000409"]));
        assert_eq!(report.removed, 1);
        assert_eq!(settings.profiles.len(), 1);
        assert_eq!(settings.active_tag, None);
    }

    #[test]
    fn accepting_all_applies_every_suggestion() {
        let mut settings = AppSettings::default();
        settings.sync(&detected(&["00000409", "00000c0a"]));
        settings
            .set_style("en-US", &CursorStyle::new(HaloRadius::Large, "#123456"))
            .unwrap();
        settings
            .set_style("es-ES", &CursorStyle::new(HaloRadius::Small, "#654321"))
            .unwrap();
        assert_eq!(settings.edited_count(), 2);
        assert_eq!(settings.accept_all(), 2);
        assert_eq!(settings.edited_count(), 0);
        assert_eq!(settings.accept_all(), 0);
        assert_eq!(settings.profiles[0].style.radius, HaloRadius::Medium);
    }

    #[test]
    fn edits_are_normalised_and_unknown_tags_error() {
        let mut settings = AppSettings::default();
        settings.sync(&detected(&["00000409"]));
        settings
            .set_style("en-US", &CursorStyle::new(HaloRadius::Small, "#0e7490"))
            .unwrap();
        assert_eq!(settings.profiles[0].style.radius, HaloRadius::Small);
        assert_eq!(settings.profiles[0].style.color, "#0E7490");
        assert!(settings
            .set_style("xx-XX", &CursorStyle::default())
            .is_err());
        assert!(settings.reset_style("xx-XX").is_err());
    }

    #[test]
    fn reset_restores_the_suggestion() {
        let mut settings = AppSettings::default();
        settings.sync(&detected(&["00000409", "00000c0a"]));
        settings
            .set_style("es-ES", &CursorStyle::new(HaloRadius::Small, "#000000"))
            .unwrap();
        settings.reset_style("es-ES").unwrap();
        assert!(!settings.profiles[1].is_edited());
        assert_eq!(settings.profiles[1].style, settings.profiles[1].suggested);
    }

    #[test]
    fn style_lookup_skips_disabled_profiles() {
        let mut settings = AppSettings::default();
        settings.sync(&detected(&["00000409", "00000c0a"]));
        assert!(settings.style_for("en-US").is_none());
        assert!(settings.style_for("es-ES").is_none());
        settings.set_enabled("en-US", true).unwrap();
        assert!(settings.style_for("es-ES").is_none());
        assert!(settings.style_for("en-US").is_some());
    }

    #[test]
    fn settings_round_trip_through_disk() {
        let dir = TempDir::new().unwrap();
        let mut settings = AppSettings::default();
        settings.sync(&detected(&["00000409", "00000c0a"]));
        settings
            .set_style("en-US", &CursorStyle::new(HaloRadius::Large, "#9F1239"))
            .unwrap();
        settings.autostart = false;
        save(dir.path(), &settings).unwrap();

        let loaded = load(dir.path());
        assert_eq!(loaded, settings);
        let raw = fs::read_to_string(settings_path(dir.path())).unwrap();
        assert!(raw.contains("\"radius\": \"large\""));
    }

    #[test]
    fn missing_or_corrupt_settings_fall_back_to_defaults() {
        let dir = TempDir::new().unwrap();
        assert_eq!(load(dir.path()), AppSettings::default());
        fs::write(settings_path(dir.path()), "{not json").unwrap();
        let loaded = load(dir.path());
        assert_eq!(loaded, AppSettings::default());
        assert!(loaded.autostart, "autostart defaults to on");
    }
}
