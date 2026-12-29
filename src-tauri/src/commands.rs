//! Tauri commands exposed to the React UI.

use std::sync::Arc;

use caption_audio::AudioInventory;
use caption_core::DownloadProgress;
use caption_core::settings::OverlaySettings;
use caption_core::{
    AppConfig, CaptionFormat, CueOptions, SessionDetail, SessionSummary, build_cues, export_cues,
    model_manifest, model_pack,
};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

use crate::hotkey;
use crate::state::{ControllerCommand, HotkeyStatus, LiveSnapshot, SharedState};

#[derive(Clone, Debug, Serialize)]
pub struct MonitorInfo {
    pub index: usize,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub is_primary: bool,
}

#[tauri::command]
pub fn get_monitors(app: AppHandle) -> Result<Vec<MonitorInfo>, String> {
    let monitors = app
        .available_monitors()
        .map_err(|error| error.to_string())?;
    let primary = app.primary_monitor().map_err(|error| error.to_string())?;
    Ok(monitors
        .iter()
        .enumerate()
        .map(|(index, monitor)| MonitorInfo {
            index,
            name: monitor
                .name()
                .cloned()
                .unwrap_or_else(|| "Unknown monitor".into()),
            width: monitor.size().width,
            height: monitor.size().height,
            is_primary: primary.as_ref().is_some_and(|primary| {
                primary.position() == monitor.position() && primary.size() == monitor.size()
            }),
        })
        .collect())
}

#[derive(Clone, Debug, Serialize)]
pub struct ModelPackView {
    pub id: String,
    pub languages: Vec<String>,
    pub file_name: String,
    pub compressed_size: u64,
    pub installed: bool,
    pub active: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct ModelsView {
    pub packs: Vec<ModelPackView>,
    pub active_pack: String,
    pub vad_installed: bool,
    pub installed_bytes: u64,
    pub downloading: Vec<String>,
    pub revision: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct DownloadFinished {
    pub pack_id: String,
    pub ok: bool,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct AppInfo {
    pub version: String,
    pub identifier: String,
    pub model_revision: String,
    pub config_file: String,
    pub database_file: String,
    pub models_dir: String,
    pub license: String,
    pub source_url: String,
}

#[tauri::command]
pub fn get_config(state: State<'_, Arc<SharedState>>) -> AppConfig {
    state.config_snapshot()
}

#[tauri::command]
pub fn get_live_state(state: State<'_, Arc<SharedState>>) -> LiveSnapshot {
    state.live_snapshot()
}

#[tauri::command]
pub fn get_hotkey_status(state: State<'_, Arc<SharedState>>) -> HotkeyStatus {
    state
        .hotkey_status
        .lock()
        .expect("hotkey status lock")
        .clone()
}

#[tauri::command]
pub fn get_audio_inventory(state: State<'_, Arc<SharedState>>) -> Result<AudioInventory, String> {
    let inventory = caption_audio::inventory().map_err(|error| error.to_string())?;
    *state.audio.lock().expect("audio lock") = Some(inventory.clone());
    Ok(inventory)
}

#[tauri::command]
pub fn get_models_state(state: State<'_, Arc<SharedState>>) -> ModelsView {
    let config = state.config_snapshot();
    let downloading = state
        .downloads
        .lock()
        .expect("downloads lock")
        .iter()
        .cloned()
        .collect();
    let packs = model_manifest()
        .packs
        .iter()
        .map(|pack| ModelPackView {
            id: pack.id.clone(),
            languages: pack.languages.clone(),
            file_name: pack.file_name.clone(),
            compressed_size: pack.compressed_size,
            installed: state.models.is_installed(&pack.id),
            active: pack.id == config.model_pack,
        })
        .collect();
    ModelsView {
        packs,
        active_pack: config.model_pack,
        vad_installed: state.models.vad_path().is_file(),
        installed_bytes: state.models.installed_bytes(),
        downloading,
        revision: model_manifest().revision.clone(),
    }
}

#[tauri::command]
pub fn download_model(
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
    pack_id: String,
) -> Result<(), String> {
    if model_pack(&pack_id).is_none() {
        return Err(format!("Unknown model pack: {pack_id}"));
    }
    if state.models.is_installed(&pack_id) {
        return Ok(());
    }
    {
        let mut downloads = state.downloads.lock().expect("downloads lock");
        if !downloads.insert(pack_id.clone()) {
            return Err("This model is already downloading.".into());
        }
    }

    let app_for_thread = app.clone();
    let shared = Arc::clone(&state);
    let thread_pack_id = pack_id.clone();
    let spawn_result = std::thread::Builder::new()
        .name(format!("captionr-download-{pack_id}"))
        .spawn(move || {
            let result =
                shared
                    .models
                    .download_pack(&thread_pack_id, |progress: DownloadProgress| {
                        let _ = app_for_thread.emit("model-download-progress", progress);
                    });
            shared
                .downloads
                .lock()
                .expect("downloads lock")
                .remove(&thread_pack_id);
            match result {
                Ok(_) => {
                    let _ = app_for_thread.emit(
                        "model-download-finished",
                        DownloadFinished {
                            pack_id: thread_pack_id.clone(),
                            ok: true,
                            error: None,
                        },
                    );
                    let _ = app_for_thread.emit("models-changed", ());
                    if shared.config_snapshot().model_pack == thread_pack_id {
                        let _ = crate::commands::warm_pack(&shared, &thread_pack_id);
                    }
                }
                Err(error) => {
                    let _ = app_for_thread.emit(
                        "model-download-finished",
                        DownloadFinished {
                            pack_id: thread_pack_id.clone(),
                            ok: false,
                            error: Some(error.to_string()),
                        },
                    );
                    let _ = app_for_thread.emit("models-changed", ());
                }
            }
        });
    if let Err(error) = spawn_result {
        state
            .downloads
            .lock()
            .expect("downloads lock")
            .remove(&pack_id);
        return Err(error.to_string());
    }
    Ok(())
}

#[tauri::command]
pub fn remove_model(
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
    pack_id: String,
) -> Result<(), String> {
    let config = state.config_snapshot();
    if config.model_pack == pack_id {
        return Err("Choose another language pack before removing the active one.".into());
    }
    if state.live_snapshot().phase.is_active() {
        return Err("Stop captions before removing a model.".into());
    }
    if state
        .downloads
        .lock()
        .expect("downloads lock")
        .contains(&pack_id)
    {
        return Err("This model is currently downloading.".into());
    }
    state
        .models
        .remove_pack(&pack_id)
        .map_err(|error| error.to_string())?;
    let _ = app.emit("models-changed", ());
    Ok(())
}

#[tauri::command]
pub fn warm_active_model(state: State<'_, Arc<SharedState>>) -> Result<(), String> {
    if state.live_snapshot().phase.is_active() {
        return Err("Stop captions before loading a different model.".into());
    }
    let pack_id = state.config_snapshot().model_pack;
    warm_pack(&state, &pack_id)
}

fn warm_pack(shared: &SharedState, pack_id: &str) -> Result<(), String> {
    let paths = shared
        .models
        .model_paths(pack_id)
        .ok_or_else(|| "The selected language pack is not installed.".to_string())?;
    shared
        .control
        .send(ControllerCommand::WarmModel {
            pack_id: paths.pack_id,
            asr: paths.asr,
            vad: paths.vad,
            threads: 4,
        })
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn overlay_edit_state(state: State<'_, Arc<SharedState>>) -> bool {
    state
        .overlay_editing
        .load(std::sync::atomic::Ordering::SeqCst)
}

#[tauri::command]
pub fn start_overlay_edit(
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
) -> Result<(), String> {
    crate::overlay::begin_edit(&app, &state);
    Ok(())
}

#[tauri::command]
pub fn finish_overlay_edit(
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
    overlay: OverlaySettings,
) -> Result<AppConfig, String> {
    let old = state.config_snapshot();
    let mut new = old.clone();
    new.overlay = overlay;
    let new = new.normalized();
    new.save(&state.paths.config_file)
        .map_err(|error| error.to_string())?;
    *state.config.lock().expect("config lock") = new.clone();
    crate::overlay::apply_layout(&app, &new.overlay);
    let _ = app.emit("config-changed", &new);
    let active = state.live_snapshot().phase.is_active();
    crate::overlay::end_edit(&app, &state, active);
    Ok(new)
}

#[tauri::command]
pub fn cancel_overlay_edit(
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
) -> Result<(), String> {
    let active = state.live_snapshot().phase.is_active();
    crate::overlay::end_edit(&app, &state, active);
    Ok(())
}

#[tauri::command]
pub fn save_config(
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
    config: AppConfig,
) -> Result<AppConfig, String> {
    let old = state.config_snapshot();
    let new = config.normalized();
    let active = state.live_snapshot().phase.is_active();

    if active
        && (old.audio.source != new.audio.source
            || old.language != new.language
            || old.model_pack != new.model_pack)
    {
        return Err("Stop captions before changing source, language, or model.".into());
    }
    if new.model_pack != old.model_pack && !state.models.is_installed(&new.model_pack) {
        return Err("Download the language pack before selecting it.".into());
    }
    if let Some(pack) = model_pack(&new.model_pack) {
        if !pack
            .languages
            .iter()
            .any(|language| language == &new.language)
        {
            return Err(format!(
                "Language {} is not included in {}. Choose a language from the active pack.",
                new.language, new.model_pack
            ));
        }
    } else {
        return Err("The selected language pack is unknown.".into());
    }

    if old.general.autostart != new.general.autostart {
        let autolaunch = app.autolaunch();
        if new.general.autostart {
            autolaunch.enable().map_err(|error| error.to_string())?;
        } else {
            autolaunch.disable().map_err(|error| error.to_string())?;
        }
    }

    new.save(&state.paths.config_file)
        .map_err(|error| error.to_string())?;
    *state.config.lock().expect("config lock") = new.clone();
    crate::overlay::apply_layout(&app, &new.overlay);
    let _ = app.emit("config-changed", &new);

    if old.model_pack != new.model_pack {
        warm_pack(&state, &new.model_pack)?;
    }
    if new.onboarding_complete
        && (!old.onboarding_complete || old.general.toggle_shortcut != new.general.toggle_shortcut)
    {
        hotkey::register(&app, &state, &new.general.toggle_shortcut);
    }
    Ok(new)
}

#[tauri::command]
pub fn overlay_hide(app: AppHandle, state: State<'_, Arc<SharedState>>) -> Result<(), String> {
    if state
        .overlay_editing
        .load(std::sync::atomic::Ordering::SeqCst)
    {
        return Ok(());
    }
    crate::overlay::hide(&app).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn start_captions(state: State<'_, Arc<SharedState>>) -> Result<(), String> {
    state
        .control
        .send(ControllerCommand::Start)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn stop_captions(state: State<'_, Arc<SharedState>>) -> Result<(), String> {
    state
        .control
        .send(ControllerCommand::Stop)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn toggle_captions(state: State<'_, Arc<SharedState>>) -> Result<(), String> {
    state
        .control
        .send(ControllerCommand::Toggle)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn list_sessions(
    state: State<'_, Arc<SharedState>>,
    search: Option<String>,
) -> Result<Vec<SessionSummary>, String> {
    state
        .store
        .lock()
        .expect("store lock")
        .list_sessions(search.as_deref())
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn get_session(
    state: State<'_, Arc<SharedState>>,
    session_id: String,
) -> Result<SessionDetail, String> {
    state
        .store
        .lock()
        .expect("store lock")
        .get_session(&session_id)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn rename_session(
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
    session_id: String,
    title: String,
) -> Result<(), String> {
    state
        .store
        .lock()
        .expect("store lock")
        .rename_session(&session_id, &title)
        .map_err(|error| error.to_string())?;
    let _ = app.emit("sessions-changed", ());
    Ok(())
}

#[tauri::command]
pub fn delete_session(
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
    session_id: String,
) -> Result<(), String> {
    state
        .store
        .lock()
        .expect("store lock")
        .delete_session(&session_id)
        .map_err(|error| error.to_string())?;
    let _ = app.emit("sessions-changed", ());
    Ok(())
}

#[tauri::command]
pub fn clear_history(app: AppHandle, state: State<'_, Arc<SharedState>>) -> Result<(), String> {
    state
        .store
        .lock()
        .expect("store lock")
        .clear_history()
        .map_err(|error| error.to_string())?;
    let _ = app.emit("sessions-changed", ());
    Ok(())
}

#[tauri::command]
pub async fn export_session(
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
    session_id: String,
    format: CaptionFormat,
    offset_ms: i64,
) -> Result<Option<String>, String> {
    let detail = state
        .store
        .lock()
        .expect("store lock")
        .get_session(&session_id)
        .map_err(|error| error.to_string())?;
    if detail.words.is_empty() {
        return Err("This session has no caption text yet.".into());
    }
    let cues = build_cues(&detail.words, &CueOptions::default());
    let (extension, label) = match format {
        CaptionFormat::Srt => ("srt", "SubRip Subtitle"),
        CaptionFormat::Vtt => ("vtt", "WebVTT"),
        CaptionFormat::Txt => ("txt", "Plain text"),
    };
    let content = export_cues(&cues, format, offset_ms);
    let stem = sanitize_file_stem(&detail.session.title);
    let file_name = format!("{stem}.{extension}");
    let mut dialog = app
        .dialog()
        .file()
        .add_filter(label, &[extension])
        .set_file_name(&file_name);
    if let Ok(directory) = app.path().download_dir()
        && directory.is_dir()
    {
        dialog = dialog.set_directory(directory);
    }
    let Some(path) = dialog.blocking_save_file() else {
        return Ok(None);
    };
    let path = path.into_path().map_err(|error| error.to_string())?;
    let path = if path.extension().is_none() {
        path.with_extension(extension)
    } else {
        path
    };
    std::fs::write(&path, content).map_err(|error| error.to_string())?;
    Ok(Some(path.display().to_string()))
}

#[derive(serde::Serialize)]
pub struct UpdateInfo {
    current_version: String,
    latest_version: String,
    available: bool,
    url: String,
    name: String,
    notes: String,
}

fn check_for_updates_blocking(current: &str) -> Result<UpdateInfo, String> {
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .user_agent(format!("Captionr/{current}"))
        .build()
        .map_err(|error| error.to_string())?;
    let response = client
        .get("https://api.github.com/repos/shersdk/captionr/releases/latest")
        .header("Accept", "application/vnd.github+json")
        .send()
        .map_err(|error| format!("Could not reach GitHub: {error}"))?;
    if !response.status().is_success() {
        return Err(match response.status().as_u16() {
            404 => "No published release was found.".into(),
            403 => "GitHub rate-limited this check. Try again later.".into(),
            status => format!("GitHub returned {status}."),
        });
    }
    let release: serde_json::Value = serde_json::from_str(
        &response
            .text()
            .map_err(|error| format!("Could not read the release details: {error}"))?,
    )
    .map_err(|error| format!("Could not parse the release details: {error}"))?;
    let tag = release["tag_name"]
        .as_str()
        .ok_or_else(|| "The latest release has no version tag.".to_string())?;
    let latest = semver::Version::parse(tag.trim_start_matches('v'))
        .map_err(|error| format!("Unrecognized release tag {tag}: {error}"))?;
    let current_parsed = semver::Version::parse(current)
        .map_err(|error| format!("Unrecognized current version {current}: {error}"))?;
    Ok(UpdateInfo {
        current_version: current.to_string(),
        latest_version: latest.to_string(),
        available: latest > current_parsed,
        url: release["html_url"].as_str().unwrap_or_default().to_string(),
        name: release["name"].as_str().unwrap_or(tag).to_string(),
        notes: release["body"].as_str().unwrap_or_default().to_string(),
    })
}

#[tauri::command]
pub async fn check_for_updates(app: AppHandle) -> Result<UpdateInfo, String> {
    let current = app.package_info().version.to_string();
    tauri::async_runtime::spawn_blocking(move || check_for_updates_blocking(&current))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
pub fn register_hotkey(app: AppHandle, state: State<'_, Arc<SharedState>>) -> Result<(), String> {
    let shortcut = state.config_snapshot().general.toggle_shortcut;
    crate::hotkey::register(&app, &state, &shortcut);
    Ok(())
}

#[tauri::command]
pub async fn open_hotkey_settings() -> Result<(), String> {
    caption_platform::portal_shortcuts::configure_shortcuts()
        .await
        .map_err(|error| error.to_string())
}

#[cfg(target_os = "linux")]
#[tauri::command]
pub fn copy_text(text: String) -> Result<(), String> {
    let display = gtk::gdk::Display::default()
        .ok_or_else(|| "No display is available for the clipboard.".to_string())?;
    let clipboard = gtk::Clipboard::default(&display)
        .ok_or_else(|| "The system clipboard is not available.".to_string())?;
    clipboard.set_text(&text);
    Ok(())
}

#[cfg(not(target_os = "linux"))]
#[tauri::command]
pub fn copy_text(_text: String) -> Result<(), String> {
    Err("Clipboard copy is only available on Linux in this release.".into())
}

#[tauri::command]
pub fn open_url(app: AppHandle, url: String) -> Result<(), String> {
    let parsed = reqwest::Url::parse(&url).map_err(|_| "That link is not valid.".to_string())?;
    if parsed.scheme() != "https" {
        return Err("Only HTTPS links are allowed.".into());
    }
    let host = parsed.host_str().unwrap_or_default();
    let path = parsed.path();
    let allowed = match host {
        "github.com" => {
            path.starts_with("/shersdk/captionr") || path.starts_with("/dkaraush/tinyasr")
        }
        "huggingface.co" => path.starts_with("/TelegramMessenger/TinyASR"),
        _ => false,
    };
    if !allowed {
        return Err("That link is not allowed.".into());
    }
    app.opener()
        .open_url(parsed.as_str(), None::<&str>)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn open_path(
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
    path: String,
) -> Result<(), String> {
    let requested = std::fs::canonicalize(&path)
        .map_err(|error| format!("That folder is not available: {error}"))?;
    let allowed = [
        &state.paths.config_dir,
        &state.paths.data_dir,
        &state.paths.state_dir,
    ]
    .iter()
    .filter_map(|root| std::fs::canonicalize(root).ok())
    .any(|root| requested.starts_with(&root));
    if !allowed {
        return Err("That folder is outside Captionr's data.".into());
    }
    app.opener()
        .open_path(requested.to_string_lossy(), None::<&str>)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn get_app_info(app: AppHandle, state: State<'_, Arc<SharedState>>) -> AppInfo {
    AppInfo {
        version: app.package_info().version.to_string(),
        identifier: app.config().identifier.clone(),
        model_revision: model_manifest().revision.clone(),
        config_file: state.paths.config_file.display().to_string(),
        database_file: state.paths.database_file.display().to_string(),
        models_dir: state.models.data_dir().display().to_string(),
        license: "GPL-3.0-or-later".into(),
        source_url: "https://github.com/shersdk/captionr".into(),
    }
}

fn sanitize_file_stem(title: &str) -> String {
    let mut output = String::new();
    for character in title.chars() {
        if character.is_alphanumeric() || matches!(character, ' ' | '-' | '_') {
            output.push(character);
        } else {
            output.push('-');
        }
    }
    let output = output.trim().trim_matches('-').to_string();
    if output.is_empty() {
        "captionr-captions".into()
    } else if output.chars().count() > 80 {
        output.chars().take(80).collect()
    } else {
        output
    }
}
