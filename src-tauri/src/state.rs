//! Shared state and command/event vocabulary for the Captionr runtime.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;

use caption_audio::AudioInventory;
use caption_core::{AppConfig, AppPaths, AudioMode, ModelStore, Store};
use caption_platform::kde_shortcuts::KdeShortcut;
use caption_platform::portal_shortcuts::PortalShortcut;
use caption_platform::screen_lock::LockWatcher;
use crossbeam_channel::Sender;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CaptionPhase {
    #[default]
    Idle,
    Starting,
    Captioning,
    Stopping,
    Error,
}

impl CaptionPhase {
    pub fn is_active(self) -> bool {
        matches!(self, Self::Starting | Self::Captioning | Self::Stopping)
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct HotkeyStatus {
    pub backend: String,
    pub ok: bool,
    pub message: String,
    pub shortcut: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct LiveSnapshot {
    pub phase: CaptionPhase,
    pub session_id: Option<String>,
    pub started_at_ms: Option<i64>,
    pub source: Option<AudioMode>,
    pub language: Option<String>,
    pub model_pack: Option<String>,
    pub display_text: String,
    pub overlay_text: String,
    pub error: Option<String>,
    pub model_ready: bool,
    pub model_languages: Vec<String>,
    pub model_pack_loaded: Option<String>,
}

#[derive(Clone, Debug)]
pub enum ControllerCommand {
    Start,
    Stop,
    Toggle,
    WarmModel {
        pack_id: String,
        asr: PathBuf,
        vad: PathBuf,
        threads: u32,
    },
    AudioError(String),
    Locked(bool),
    Quit,
}

pub struct SharedState {
    pub paths: AppPaths,
    pub config: Mutex<AppConfig>,
    pub store: Mutex<Store>,
    pub models: ModelStore,
    pub live: Mutex<LiveSnapshot>,
    pub control: Sender<ControllerCommand>,
    pub downloads: Mutex<HashSet<String>>,
    pub audio: Mutex<Option<AudioInventory>>,
    pub portal_hotkey: Mutex<Option<PortalShortcut>>,
    pub kde_hotkey: Mutex<Option<KdeShortcut>>,
    pub x11_shortcut: Mutex<Option<String>>,
    pub lock_watcher: Mutex<Option<LockWatcher>>,
    pub hotkey_status: Mutex<HotkeyStatus>,
    pub overlay_editing: AtomicBool,
}

impl SharedState {
    pub fn config_snapshot(&self) -> AppConfig {
        self.config.lock().expect("config lock").clone()
    }

    pub fn live_snapshot(&self) -> LiveSnapshot {
        self.live.lock().expect("live lock").clone()
    }
}
