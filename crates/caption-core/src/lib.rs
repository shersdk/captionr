//! UI-independent caption engine (audio capture is in `caption-audio`).

pub mod captions;
pub mod engine;
pub mod models;
pub mod settings;
pub mod storage;

pub use captions::{
    CaptionCue, CaptionFormat, CaptionWord, CueOptions, LiveCaptionBuffer, build_cues, export_cues,
};
pub use engine::{Engine, EngineCommand, EngineEvent};
pub use models::{
    DEFAULT_PACK, DownloadProgress, ModelError, ModelManifest, ModelPack, ModelPaths, ModelStore,
    manifest as model_manifest, pack as model_pack,
};
pub use settings::{AppConfig, AppPaths, AudioMode, CaptionMode, OverlaySettings};
pub use storage::{NewSession, SessionDetail, SessionSummary, Store, StoreError};
