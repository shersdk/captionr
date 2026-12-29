//! Serializes start/stop, audio capture, ASR event handling, and persistence.

use std::collections::VecDeque;
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use caption_audio::{self, AudioInventory, CaptureConfig, CaptureEvent, CaptureHandle, DeviceKind};
use caption_core::captions::assemble;
use caption_core::{
    AppConfig, AudioMode, CaptionCue, CaptionWord, CueOptions, Engine, EngineCommand, EngineEvent,
    LiveCaptionBuffer, NewSession,
};
use chrono::Local;
use crossbeam_channel::{Receiver, Sender, after, bounded, never, select};
use tauri::{AppHandle, Emitter};

use crate::overlay;
use crate::state::{CaptionPhase, ControllerCommand, LiveSnapshot, SharedState};

const BEAM: u32 = 4;
const MAX_DISPLAY_WORDS: usize = 400;
const TYPE_DELAY_MS: u64 = 1_800;
/// Minimum time a released block stays visible before the next queued block.
const CAPTION_BLOCK_HOLD: Duration = Duration::from_millis(600);

pub fn spawn(
    app: AppHandle,
    shared: Arc<SharedState>,
    engine: Engine,
    control_rx: Receiver<ControllerCommand>,
) -> std::io::Result<JoinHandle<()>> {
    std::thread::Builder::new()
        .name("captionr-controller".into())
        .spawn(move || {
            let mut controller = Controller {
                app,
                shared,
                engine,
                control_rx,
                runtime: None,
                quit_requested: false,
            };
            controller.run();
        })
}

struct Runtime {
    session_id: Option<String>,
    final_words: Vec<CaptionWord>,
    partial_open: Vec<CaptionWord>,
    partial_tail: Vec<CaptionWord>,
    caption_blocks: LiveCaptionBuffer,
    caption_queue: VecDeque<CaptionCue>,
    caption_next_at: Option<Instant>,
    capture: Option<CaptureHandle>,
    forwarder: Option<JoinHandle<()>>,
    gate: Option<Sender<()>>,
    engine_started: bool,
    finish_sent: bool,
    stop_requested: bool,
    interrupted: bool,
    error: Option<String>,
}

impl Runtime {
    fn display_text(&self) -> String {
        let start = self.final_words.len().saturating_sub(MAX_DISPLAY_WORDS);
        let mut words = Vec::with_capacity(
            self.final_words.len().saturating_sub(start)
                + self.partial_open.len()
                + self.partial_tail.len(),
        );
        words.extend_from_slice(&self.final_words[start..]);
        words.extend_from_slice(&self.partial_open);
        words.extend_from_slice(&self.partial_tail);
        assemble(&words)
    }

    fn clear_partial(&mut self) {
        self.partial_open.clear();
        self.partial_tail.clear();
    }

    fn enqueue_caption_cues(&mut self, cues: Vec<CaptionCue>) -> Option<String> {
        self.caption_queue.extend(cues);
        if self.caption_queue.is_empty() {
            return None;
        }
        let now = Instant::now();
        if self.caption_next_at.is_some_and(|next| now < next) {
            return None;
        }
        self.advance_caption_queue()
    }

    fn advance_caption_queue(&mut self) -> Option<String> {
        let cue = self.caption_queue.pop_front()?;
        self.caption_next_at = Some(Instant::now() + CAPTION_BLOCK_HOLD);
        Some(cue.lines.join("\n"))
    }

    fn stop_capture(&mut self) {
        // Drop the gate first: if the session has not accepted audio yet, the
        // forwarder exits without sending anything to the worker.
        drop(self.gate.take());
        if let Some(mut handle) = self.capture.take() {
            handle.stop();
        }
        if let Some(forwarder) = self.forwarder.take() {
            let _ = forwarder.join();
        }
    }
}

struct Controller {
    app: AppHandle,
    shared: Arc<SharedState>,
    engine: Engine,
    control_rx: Receiver<ControllerCommand>,
    runtime: Option<Runtime>,
    quit_requested: bool,
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

fn asr_threads() -> u32 {
    std::thread::available_parallelism()
        .map(|count| count.get().min(4))
        .unwrap_or(2)
        .max(1) as u32
}

fn session_title() -> String {
    format!("Captions · {}", Local::now().format("%b %-d, %H:%M"))
}

fn resolve_capture(
    config: &AppConfig,
    inventory: &AudioInventory,
) -> Result<CaptureConfig, String> {
    let microphone = config
        .audio
        .microphone
        .as_deref()
        .filter(|id| {
            inventory
                .find(id)
                .is_some_and(|device| device.kind == DeviceKind::Microphone)
        })
        .map(str::to_owned)
        .or_else(|| inventory.default_microphone.clone())
        .or_else(|| {
            inventory
                .default_for(DeviceKind::Microphone)
                .map(|device| device.id.clone())
        });
    let system = config
        .audio
        .system_source
        .as_deref()
        .filter(|id| {
            inventory
                .find(id)
                .is_some_and(|device| device.kind == DeviceKind::SystemAudio)
        })
        .map(str::to_owned)
        .or_else(|| inventory.default_system.clone())
        .or_else(|| {
            inventory
                .default_for(DeviceKind::SystemAudio)
                .map(|device| device.id.clone())
        });

    match config.audio.source {
        AudioMode::Microphone => {
            let microphone = microphone.ok_or_else(|| {
                "No microphone was found. Choose another device or use system audio.".to_string()
            })?;
            Ok(CaptureConfig {
                microphone: Some(microphone),
                system: None,
            })
        }
        AudioMode::System => {
            let system = system.ok_or_else(|| {
                "System audio is unavailable. Is PipeWire/PulseAudio running?".to_string()
            })?;
            Ok(CaptureConfig {
                microphone: None,
                system: Some(system),
            })
        }
        AudioMode::Both => {
            let microphone = microphone.ok_or_else(|| {
                "No microphone was found for microphone + system audio.".to_string()
            })?;
            let system = system.ok_or_else(|| {
                "System audio is unavailable for microphone + system audio.".to_string()
            })?;
            Ok(CaptureConfig {
                microphone: Some(microphone),
                system: Some(system),
            })
        }
    }
}

impl Controller {
    fn run(&mut self) {
        let control_rx = self.control_rx.clone();
        let engine_events = self.engine.events.clone();
        loop {
            let caption_timer = self
                .runtime
                .as_ref()
                .filter(|runtime| !runtime.caption_queue.is_empty())
                .map(|runtime| {
                    let due = runtime.caption_next_at.unwrap_or_else(Instant::now);
                    after(due.saturating_duration_since(Instant::now()))
                })
                .unwrap_or_else(never);
            select! {
                recv(control_rx) -> command => {
                    match command {
                        Ok(command) => {
                            if !self.handle_command(command) {
                                break;
                            }
                        }
                        Err(_) => break,
                    }
                }
                recv(engine_events) -> event => {
                    match event {
                        Ok(event) => {
                            if !self.handle_engine_event(event) {
                                break;
                            }
                        }
                        Err(_) => break,
                    }
                }
                recv(caption_timer) -> _ => {
                    let text = self
                        .runtime
                        .as_mut()
                        .and_then(|runtime| runtime.advance_caption_queue());
                    if let Some(text) = text {
                        self.publish(|live| live.overlay_text = text);
                    }
                }
            }
        }
    }

    fn publish(&self, update: impl FnOnce(&mut LiveSnapshot)) {
        let snapshot = {
            let mut live = self.shared.live.lock().expect("live lock");
            update(&mut live);
            live.clone()
        };
        let _ = self.app.emit("caption-state", snapshot);
    }

    fn emit_sessions_changed(&self) {
        let _ = self.app.emit("sessions-changed", ());
    }

    fn handle_command(&mut self, command: ControllerCommand) -> bool {
        match command {
            ControllerCommand::Start => {
                self.start_captions();
                true
            }
            ControllerCommand::Stop => {
                self.begin_stop(false, None, false);
                true
            }
            ControllerCommand::Toggle => {
                if self.runtime.is_some() {
                    self.begin_stop(false, None, false);
                } else {
                    self.start_captions();
                }
                true
            }
            ControllerCommand::WarmModel {
                pack_id,
                asr,
                vad,
                threads,
            } => {
                if self.runtime.is_none() {
                    let _ = self.engine.commands.send(EngineCommand::WarmModel {
                        pack_id,
                        asr,
                        vad,
                        threads,
                    });
                }
                true
            }
            ControllerCommand::AudioError(message) => {
                self.handle_audio_error(message);
                true
            }
            ControllerCommand::Locked(locked) => {
                if locked {
                    let _ = overlay::hide(&self.app);
                    self.begin_stop(true, None, true);
                }
                true
            }
            ControllerCommand::Quit => {
                self.quit_requested = true;
                if self.runtime.is_some() {
                    self.begin_stop(false, None, false);
                    true
                } else {
                    self.app.exit(0);
                    false
                }
            }
        }
    }

    fn start_captions(&mut self) {
        if self.runtime.is_some() {
            return;
        }
        let config = self.shared.config_snapshot();
        let started_at_ms = now_ms();
        let source = config.audio.source;
        self.publish(|live| {
            live.phase = CaptionPhase::Starting;
            live.session_id = None;
            live.started_at_ms = Some(started_at_ms);
            live.source = Some(source);
            live.language = Some(config.language.clone());
            live.model_pack = Some(config.model_pack.clone());
            live.display_text.clear();
            live.overlay_text.clear();
            live.error = None;
            live.model_ready = live.model_ready
                && live.model_pack_loaded.as_deref() == Some(config.model_pack.as_str());
        });
        overlay::show(&self.app, &config.overlay);

        let model_paths = match self.shared.models.ensure_installed(&config.model_pack) {
            Ok(paths) => paths,
            Err(error) => {
                self.fail_without_runtime(format!("Could not load the model: {error}"));
                return;
            }
        };
        let inventory = match caption_audio::inventory() {
            Ok(inventory) => inventory,
            Err(error) => {
                self.fail_without_runtime(format!("Audio server unavailable: {error}"));
                return;
            }
        };
        *self.shared.audio.lock().expect("audio lock") = Some(inventory.clone());
        let capture_config = match resolve_capture(&config, &inventory) {
            Ok(config) => config,
            Err(error) => {
                self.fail_without_runtime(error);
                return;
            }
        };

        let session_id = if config.storage.save_sessions {
            let new_session = NewSession {
                title: session_title(),
                source: config.audio.source.as_str().to_string(),
                language: config.language.clone(),
                model_pack: config.model_pack.clone(),
            };
            let session_result = {
                let mut store = self.shared.store.lock().expect("store lock");
                store.start_session(&new_session)
            };
            match session_result {
                Ok(session) => Some(session.id),
                Err(error) => {
                    self.fail_without_runtime(format!("Could not create the session: {error}"));
                    return;
                }
            }
        } else {
            None
        };

        self.runtime = Some(Runtime {
            session_id: session_id.clone(),
            final_words: Vec::new(),
            partial_open: Vec::new(),
            partial_tail: Vec::new(),
            caption_blocks: LiveCaptionBuffer::default(),
            caption_queue: VecDeque::new(),
            caption_next_at: None,
            capture: None,
            forwarder: None,
            gate: None,
            engine_started: false,
            finish_sent: false,
            stop_requested: false,
            interrupted: false,
            error: None,
        });
        self.publish(|live| {
            live.session_id = session_id.clone();
        });
        if session_id.is_some() {
            self.emit_sessions_changed();
        }

        let capture = match caption_audio::start(&capture_config) {
            Ok(capture) => capture,
            Err(error) => {
                self.abort_runtime(format!("Could not start audio capture: {error}"));
                return;
            }
        };
        let caption_audio::Capture { handle, events } = capture;
        let (gate_tx, gate_rx) = bounded::<()>(1);
        let engine_tx = self.engine.commands.clone();
        let control_tx = self.shared.control.clone();
        let forwarder = std::thread::Builder::new()
            .name("captionr-audio-forwarder".into())
            .spawn(move || {
                if gate_rx.recv().is_err() {
                    return;
                }
                while let Ok(event) = events.recv() {
                    match event {
                        CaptureEvent::Samples { samples, .. } => {
                            if engine_tx.send(EngineCommand::PushAudio(samples)).is_err() {
                                break;
                            }
                        }
                        CaptureEvent::Error(message) => {
                            let _ = control_tx.send(ControllerCommand::AudioError(message));
                            break;
                        }
                    }
                }
            });
        let forwarder = match forwarder {
            Ok(forwarder) => forwarder,
            Err(error) => {
                let mut handle = handle;
                handle.stop();
                self.abort_runtime(format!("Could not start the audio pump: {error}"));
                return;
            }
        };
        if let Some(runtime) = self.runtime.as_mut() {
            runtime.capture = Some(handle);
            runtime.forwarder = Some(forwarder);
            runtime.gate = Some(gate_tx);
        }

        let command = EngineCommand::StartSession {
            pack_id: config.model_pack.clone(),
            asr: model_paths.asr,
            vad: model_paths.vad,
            language: config.language.clone(),
            beam: BEAM,
            threads: asr_threads(),
        };
        if self.engine.commands.send(command).is_err() {
            self.abort_runtime("The speech engine is unavailable.".into());
        }
    }

    fn begin_stop(&mut self, interrupted: bool, error: Option<String>, hide_overlay: bool) {
        let Some(runtime) = self.runtime.as_mut() else {
            return;
        };
        runtime.stop_requested = true;
        runtime.interrupted |= interrupted;
        if let Some(error) = error {
            runtime.error = Some(error);
        }
        runtime.stop_capture();
        let engine_started = runtime.engine_started;
        let mut send_finish = false;
        if engine_started && !runtime.finish_sent {
            runtime.finish_sent = true;
            send_finish = true;
        }
        let phase = CaptionPhase::Stopping;
        if send_finish {
            let _ = self.engine.commands.send(EngineCommand::FinishSession);
        }
        self.publish(|live| {
            live.phase = phase;
        });
        if hide_overlay {
            let _ = overlay::hide(&self.app);
        }
    }

    fn handle_audio_error(&mut self, message: String) {
        if self.runtime.is_none() {
            log::warn!("audio error with no active session: {message}");
            return;
        }
        self.begin_stop(true, Some(message), false);
    }

    fn handle_engine_event(&mut self, event: EngineEvent) -> bool {
        match event {
            EngineEvent::ModelLoaded {
                pack_id, languages, ..
            } => {
                self.publish(|live| {
                    live.model_ready = true;
                    live.model_pack_loaded = Some(pack_id);
                    live.model_languages = languages;
                });
            }
            EngineEvent::ModelLoadFailed { pack_id, error } => {
                self.publish(|live| {
                    live.model_ready = false;
                    if live.model_pack_loaded.as_deref() == Some(pack_id.as_str()) {
                        live.model_pack_loaded = None;
                    }
                });
                if self.runtime.is_some() {
                    self.abort_runtime(format!("Could not load the model: {error}"));
                    if self.quit_requested {
                        self.app.exit(0);
                        return false;
                    }
                } else {
                    log::warn!("model warm-up failed: {error}");
                }
            }
            EngineEvent::SessionStarted { .. } => {
                let Some(runtime) = self.runtime.as_mut() else {
                    let _ = self.engine.commands.send(EngineCommand::FinishSession);
                    return true;
                };
                runtime.engine_started = true;
                if runtime.stop_requested {
                    runtime.stop_capture();
                    if !runtime.finish_sent {
                        runtime.finish_sent = true;
                        let _ = self.engine.commands.send(EngineCommand::FinishSession);
                    }
                    self.publish(|live| live.phase = CaptionPhase::Stopping);
                } else {
                    let gate = runtime.gate.take();
                    let gate_failed = gate.is_none_or(|gate| gate.send(()).is_err());
                    if gate_failed {
                        runtime.interrupted = true;
                        runtime.error = Some("The audio pipeline stopped unexpectedly.".into());
                        runtime.stop_requested = true;
                        runtime.stop_capture();
                        if !runtime.finish_sent {
                            runtime.finish_sent = true;
                            let _ = self.engine.commands.send(EngineCommand::FinishSession);
                        }
                        self.publish(|live| live.phase = CaptionPhase::Stopping);
                    } else {
                        self.publish(|live| live.phase = CaptionPhase::Captioning);
                    }
                }
            }
            EngineEvent::Partial { open, tail } => {
                let Some(runtime) = self.runtime.as_mut() else {
                    return true;
                };
                runtime.partial_open = open;
                runtime.partial_tail = tail;
                let display = runtime.display_text();
                self.publish(|live| live.display_text = display);
            }
            EngineEvent::Commit { words } => {
                let Some(runtime) = self.runtime.as_mut() else {
                    return true;
                };
                runtime.final_words.extend(words.iter().cloned());
                runtime.clear_partial();
                let mut saved = false;
                if let Some(session_id) = runtime.session_id.as_deref() {
                    match self
                        .shared
                        .store
                        .lock()
                        .expect("store lock")
                        .append_words(session_id, &words)
                    {
                        Ok(()) => saved = true,
                        Err(error) => log::error!("could not save caption words: {error}"),
                    }
                }
                let overlay_settings = self.shared.config_snapshot().overlay;
                let cue_options = CueOptions::for_live(
                    overlay_settings.max_width,
                    overlay_settings.font_size,
                    overlay_settings.lines,
                );
                let ready_cues = runtime.caption_blocks.push_final(&words, &cue_options);
                let overlay_text = runtime.enqueue_caption_cues(ready_cues);
                let display = runtime.display_text();
                self.publish(|live| {
                    live.display_text = display;
                    if let Some(text) = overlay_text {
                        live.overlay_text = text;
                    }
                });
                if saved {
                    self.emit_sessions_changed();
                }
            }
            EngineEvent::Replace { words } => {
                let Some(runtime) = self.runtime.as_mut() else {
                    return true;
                };
                runtime.final_words = words.clone();
                runtime.clear_partial();
                let mut saved = false;
                if let Some(session_id) = runtime.session_id.as_deref() {
                    match self
                        .shared
                        .store
                        .lock()
                        .expect("store lock")
                        .replace_words(session_id, &words)
                    {
                        Ok(()) => saved = true,
                        Err(error) => log::error!("could not replace caption words: {error}"),
                    }
                }
                let display = runtime.display_text();
                self.publish(|live| live.display_text = display);
                if saved {
                    self.emit_sessions_changed();
                }
            }
            EngineEvent::Eou { .. } => {
                // Eou can arrive before the final commit for the sentence, so
                // the block buffer releases on the finalized word punctuation.
            }
            EngineEvent::SessionFinished { duration_seconds } => {
                return self.finish_session(duration_seconds);
            }
            EngineEvent::Error { message } => {
                if let Some(runtime) = self.runtime.as_mut() {
                    if runtime.engine_started {
                        self.begin_stop(true, Some(message), false);
                    } else {
                        self.abort_runtime(message);
                    }
                } else {
                    log::warn!("speech engine: {message}");
                }
            }
        }
        true
    }

    fn fail_without_runtime(&mut self, message: String) {
        self.publish(|live| {
            live.phase = CaptionPhase::Error;
            live.error = Some(message);
            live.session_id = None;
            live.started_at_ms = None;
        });
        if self.quit_requested {
            self.app.exit(0);
        }
    }

    fn abort_runtime(&mut self, message: String) {
        let Some(mut runtime) = self.runtime.take() else {
            self.fail_without_runtime(message);
            return;
        };
        runtime.stop_capture();
        self.persist_finished(&mut runtime, 0, true, true);
        self.publish(|live| {
            live.phase = CaptionPhase::Error;
            live.error = Some(message);
            live.session_id = None;
            live.started_at_ms = None;
        });
        if runtime.session_id.is_some() {
            self.emit_sessions_changed();
        }
        if self.quit_requested {
            self.app.exit(0);
        }
    }

    fn finish_session(&mut self, duration_seconds: f32) -> bool {
        let Some(mut runtime) = self.runtime.take() else {
            self.publish(|live| live.phase = CaptionPhase::Idle);
            return true;
        };
        runtime.stop_capture();
        let duration_ms = (duration_seconds * 1000.0).round().max(0.0) as i64;
        let interrupted = runtime.interrupted;
        self.persist_finished(&mut runtime, duration_ms, interrupted, true);
        let overlay_settings = self.shared.config_snapshot().overlay;
        let cue_options = CueOptions::for_live(
            overlay_settings.max_width,
            overlay_settings.font_size,
            overlay_settings.lines,
        );
        let overlay_text = runtime
            .caption_blocks
            .flush(&cue_options)
            .last()
            .map(|cue| cue.lines.join("\n"));
        let display = runtime.display_text();
        let error = runtime.error.clone();
        let phase = if error.is_some() {
            CaptionPhase::Error
        } else {
            CaptionPhase::Idle
        };
        self.publish(|live| {
            live.phase = phase;
            live.error = error;
            live.session_id = None;
            live.started_at_ms = None;
            live.display_text = display;
            if let Some(text) = overlay_text {
                live.overlay_text = text;
            }
        });
        if runtime.session_id.is_some() {
            self.emit_sessions_changed();
        }
        if phase == CaptionPhase::Idle {
            let app = self.app.clone();
            let shared = Arc::clone(&self.shared);
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(TYPE_DELAY_MS));
                if shared.live_snapshot().phase == CaptionPhase::Idle {
                    let _ = overlay::hide(&app);
                }
            });
        }
        if self.quit_requested {
            self.app.exit(0);
            return false;
        }
        true
    }

    fn persist_finished(
        &self,
        runtime: &mut Runtime,
        duration_ms: i64,
        interrupted: bool,
        delete_if_empty: bool,
    ) {
        let Some(session_id) = runtime.session_id.clone() else {
            return;
        };
        let empty = runtime.final_words.is_empty();
        let result = {
            let mut store = self.shared.store.lock().expect("store lock");
            if delete_if_empty && empty {
                store.delete_session(&session_id)
            } else {
                store.finish_session(
                    &session_id,
                    duration_ms,
                    interrupted || runtime.error.is_some(),
                )
            }
        };
        if let Err(error) = result {
            log::error!("could not finalize session {session_id}: {error}");
        }
    }
}
