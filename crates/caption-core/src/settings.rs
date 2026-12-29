//! Application settings and platform data paths.

use std::io::Write;
use std::path::{Path, PathBuf};

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};

pub const CONFIG_VERSION: u32 = 1;

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("config directory is unavailable")]
    NoProjectDirs,
    #[error("config: {0}")]
    Io(#[from] std::io::Error),
    #[error("config: {0}")]
    Json(#[from] serde_json::Error),
    #[error("config version {found} is newer than this app supports ({supported})")]
    UnsupportedVersion { found: u32, supported: u32 },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AppPaths {
    pub config_dir: PathBuf,
    pub data_dir: PathBuf,
    pub state_dir: PathBuf,
    pub config_file: PathBuf,
    pub database_file: PathBuf,
    pub models_dir: PathBuf,
}

impl AppPaths {
    pub fn discover() -> Result<Self, ConfigError> {
        if let Ok(home) = std::env::var("CAPTIONR_HOME") {
            let base = PathBuf::from(home);
            let config_dir = base.join("config");
            let data_dir = base.join("data");
            let state_dir = base.join("state");
            return Ok(Self {
                config_file: config_dir.join("config.json"),
                database_file: data_dir.join("captionr.sqlite3"),
                models_dir: data_dir.join("models"),
                config_dir,
                data_dir,
                state_dir,
            });
        }
        let project = ProjectDirs::from("io.github", "shersdk", "captionr")
            .ok_or(ConfigError::NoProjectDirs)?;
        let config_dir = project.config_dir().to_path_buf();
        let data_dir = project.data_local_dir().to_path_buf();
        let state_dir = project
            .state_dir()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| data_dir.join("state"));
        Ok(Self {
            config_file: config_dir.join("config.json"),
            database_file: data_dir.join("captionr.sqlite3"),
            models_dir: data_dir.join("models"),
            config_dir,
            data_dir,
            state_dir,
        })
    }

    pub fn ensure_directories(&self) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.config_dir)?;
        std::fs::create_dir_all(&self.data_dir)?;
        std::fs::create_dir_all(&self.state_dir)?;
        std::fs::create_dir_all(&self.models_dir)?;
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AudioMode {
    Microphone,
    #[default]
    System,
    Both,
}

impl AudioMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Microphone => "microphone",
            Self::System => "system",
            Self::Both => "both",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioSettings {
    pub source: AudioMode,
    /// PulseAudio source name for the microphone.
    pub microphone: Option<String>,
    /// PulseAudio monitor source name for system audio.
    pub system_source: Option<String>,
}

impl Default for AudioSettings {
    fn default() -> Self {
        Self {
            source: AudioMode::System,
            microphone: None,
            system_source: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum OverlayAnchor {
    #[default]
    Bottom,
    Top,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CaptionMode {
    Streaming,
    #[default]
    SentenceBlocks,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OverlaySettings {
    pub font_size: u32,
    pub lines: u32,
    pub max_width: u32,
    pub opacity: f32,
    pub anchor: OverlayAnchor,
    /// Distance in logical pixels from the anchored screen edge.
    pub margin: i32,
    /// Horizontal shift from the monitor centre, in logical pixels.
    pub offset_x: i32,
    /// Streaming updates words immediately; sentence blocks replace the
    /// caption when a sentence is finalized.
    pub caption_mode: CaptionMode,
    pub show_metadata: bool,
    pub collapse_after_secs: u32,
    /// Monitor name to use. `None` means the primary monitor.
    pub monitor: Option<String>,
    pub high_contrast: bool,
    pub reduced_motion: bool,
}

impl Default for OverlaySettings {
    fn default() -> Self {
        Self {
            font_size: 40,
            lines: 2,
            max_width: 1040,
            opacity: 0.88,
            anchor: OverlayAnchor::Bottom,
            margin: 56,
            offset_x: 0,
            caption_mode: CaptionMode::SentenceBlocks,
            show_metadata: true,
            collapse_after_secs: 20,
            monitor: None,
            high_contrast: false,
            reduced_motion: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StorageSettings {
    pub save_sessions: bool,
}

impl Default for StorageSettings {
    fn default() -> Self {
        Self {
            save_sessions: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GeneralSettings {
    pub autostart: bool,
    pub check_updates: bool,
    /// Toggle global shortcut in a conventional accelerator format.
    pub toggle_shortcut: String,
}

impl Default for GeneralSettings {
    fn default() -> Self {
        Self {
            autostart: false,
            check_updates: true,
            toggle_shortcut: "Ctrl+Alt+C".into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub version: u32,
    pub onboarding_complete: bool,
    pub audio: AudioSettings,
    pub language: String,
    pub model_pack: String,
    pub overlay: OverlaySettings,
    pub storage: StorageSettings,
    pub general: GeneralSettings,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            version: CONFIG_VERSION,
            onboarding_complete: false,
            audio: AudioSettings::default(),
            language: "en".into(),
            model_pack: "en-es-it-pt".into(),
            overlay: OverlaySettings::default(),
            storage: StorageSettings::default(),
            general: GeneralSettings::default(),
        }
    }
}

impl AppConfig {
    pub fn normalized(mut self) -> Self {
        self.overlay.font_size = self.overlay.font_size.clamp(20, 72);
        self.overlay.lines = self.overlay.lines.clamp(1, 3);
        self.overlay.max_width = self.overlay.max_width.clamp(360, 2400);
        self.overlay.opacity = self.overlay.opacity.clamp(0.35, 1.0);
        self.overlay.margin = self.overlay.margin.clamp(0, 2400);
        self.overlay.offset_x = self.overlay.offset_x.clamp(-4000, 4000);
        self.overlay.collapse_after_secs = self.overlay.collapse_after_secs.min(300);
        if self.language.trim().is_empty() {
            self.language = "en".into();
        }
        if self.model_pack.trim().is_empty() {
            self.model_pack = "en-es-it-pt".into();
        }
        if self.general.toggle_shortcut.trim().is_empty() {
            self.general.toggle_shortcut = "Ctrl+Alt+C".into();
        }
        self.version = CONFIG_VERSION;
        self
    }

    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        match std::fs::read_to_string(path) {
            Ok(contents) => {
                let config: AppConfig = serde_json::from_str(&contents)?;
                if config.version > CONFIG_VERSION {
                    return Err(ConfigError::UnsupportedVersion {
                        found: config.version,
                        supported: CONFIG_VERSION,
                    });
                }
                Ok(config.normalized())
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(ConfigError::Io(error)),
        }
    }

    pub fn save(&self, path: &Path) -> Result<(), ConfigError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let data = serde_json::to_vec_pretty(&self.clone().normalized())?;
        let temporary = path.with_extension("json.tmp");
        {
            let mut file = std::fs::File::create(&temporary)?;
            file.write_all(&data)?;
            file.sync_all()?;
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&temporary, std::fs::Permissions::from_mode(0o600));
        }
        std::fs::rename(&temporary, path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_normalized() {
        let config = AppConfig::default().normalized();
        assert_eq!(config.version, CONFIG_VERSION);
        assert!(config.overlay.font_size >= 20);
        assert_eq!(config.audio.source, AudioMode::System);
    }

    #[test]
    fn round_trips_config() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        let config = AppConfig {
            language: "fr".into(),
            overlay: OverlaySettings {
                font_size: 500,
                ..Default::default()
            },
            ..Default::default()
        };
        config.save(&path).unwrap();
        let loaded = AppConfig::load(&path).unwrap();
        assert_eq!(loaded.language, "fr");
        assert_eq!(loaded.overlay.font_size, 72);
    }

    #[test]
    fn missing_config_uses_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let loaded = AppConfig::load(&dir.path().join("missing.json")).unwrap();
        assert_eq!(loaded, AppConfig::default());
    }

    #[test]
    fn old_overlay_config_defaults_to_sentence_blocks() {
        let overlay: OverlaySettings = serde_json::from_str("{}").unwrap();
        assert_eq!(overlay.caption_mode, CaptionMode::SentenceBlocks);
    }

    #[test]
    fn rejects_newer_config_versions() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        let config = AppConfig {
            version: CONFIG_VERSION + 1,
            ..Default::default()
        };
        let json = serde_json::to_string(&config).unwrap();
        std::fs::write(&path, json).unwrap();
        assert!(matches!(
            AppConfig::load(&path),
            Err(ConfigError::UnsupportedVersion { .. })
        ));
    }
}
