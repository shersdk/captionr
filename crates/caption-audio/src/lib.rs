//! Linux audio capture for Captionr.
//!
//! Microphones and system-audio monitor sources are both PulseAudio protocol
//! sources. PipeWire exposes the same protocol through `pipewire-pulse`.

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, Sender, unbounded};
use libpulse_binding::callbacks::ListResult;
use libpulse_binding::context::{Context, FlagSet as ContextFlagSet, State as ContextState};
use libpulse_binding::def::BufferAttr;
use libpulse_binding::mainloop::standard::{IterateResult, Mainloop};
use libpulse_binding::operation;
use libpulse_binding::sample::{Format, Spec};
use libpulse_binding::stream::Direction;
use libpulse_simple_binding::Simple;
use serde::{Deserialize, Serialize};

const SAMPLE_RATE: u32 = 16_000;
const CHANNELS: u8 = 1;
const SAMPLES_PER_CHUNK: usize = 640; // 40 ms at 16 kHz
const BYTES_PER_CHUNK: usize = SAMPLES_PER_CHUNK * 4;

#[derive(Debug, thiserror::Error)]
pub enum AudioError {
    #[error("audio: {0}")]
    Pulse(String),
    #[error("no audio source was selected")]
    NoSource,
    #[error("audio thread: {0}")]
    Thread(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeviceKind {
    Microphone,
    SystemAudio,
}

impl DeviceKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Microphone => "microphone",
            Self::SystemAudio => "system",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioDevice {
    /// PulseAudio source name (stable identifier used for capture).
    pub id: String,
    /// Human-readable label.
    pub label: String,
    pub kind: DeviceKind,
    pub is_default: bool,
    pub sample_rate: u32,
    pub channels: u8,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AudioInventory {
    pub devices: Vec<AudioDevice>,
    pub default_microphone: Option<String>,
    pub default_system: Option<String>,
}

impl AudioInventory {
    pub fn default_for(&self, kind: DeviceKind) -> Option<&AudioDevice> {
        self.devices
            .iter()
            .find(|device| device.kind == kind && device.is_default)
            .or_else(|| self.devices.iter().find(|device| device.kind == kind))
    }

    pub fn find(&self, id: &str) -> Option<&AudioDevice> {
        self.devices.iter().find(|device| device.id == id)
    }
}

#[derive(Clone, Debug, Default)]
pub struct CaptureConfig {
    pub microphone: Option<String>,
    pub system: Option<String>,
}

impl CaptureConfig {
    pub fn sources(&self) -> Vec<String> {
        self.microphone
            .iter()
            .chain(self.system.iter())
            .cloned()
            .collect()
    }
}

#[derive(Clone, Debug)]
pub enum CaptureEvent {
    Samples { samples: Vec<f32>, rms: f32 },
    Error(String),
}

/// Controls a running capture. Dropping it stops the worker threads.
pub struct CaptureHandle {
    stop: Arc<AtomicBool>,
    threads: Vec<JoinHandle<()>>,
}

impl CaptureHandle {
    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        for thread in self.threads.drain(..) {
            let _ = thread.join();
        }
    }
}

impl Drop for CaptureHandle {
    fn drop(&mut self) {
        self.stop();
    }
}

/// A running capture and its event receiver. The receiver can be moved to a
/// consumer thread independently of the handle.
pub struct Capture {
    pub handle: CaptureHandle,
    pub events: Receiver<CaptureEvent>,
}

impl Capture {
    pub fn stop(&mut self) {
        self.handle.stop();
    }
}

pub fn start(config: &CaptureConfig) -> Result<Capture, AudioError> {
    let sources = config.sources();
    if sources.is_empty() {
        return Err(AudioError::NoSource);
    }
    let stop = Arc::new(AtomicBool::new(false));
    let (internal_tx, internal_rx) = unbounded::<SourceMessage>();
    let (event_tx, event_rx) = unbounded::<CaptureEvent>();
    let mut threads = Vec::new();

    for (index, source) in sources.clone().into_iter().enumerate() {
        let thread_stop = Arc::clone(&stop);
        let thread_tx = internal_tx.clone();
        let thread = std::thread::Builder::new()
            .name(format!("captionr-audio-{index}"))
            .spawn(move || capture_source(index, &source, thread_stop, thread_tx))
            .map_err(|error| AudioError::Thread(error.to_string()))?;
        threads.push(thread);
    }
    drop(internal_tx);

    let mixer_stop = Arc::clone(&stop);
    let source_count = sources.len();
    let mixer = std::thread::Builder::new()
        .name("captionr-audio-mixer".into())
        .spawn(move || mix_sources(source_count, internal_rx, event_tx, mixer_stop))
        .map_err(|error| AudioError::Thread(error.to_string()))?;
    threads.push(mixer);

    Ok(Capture {
        handle: CaptureHandle { stop, threads },
        events: event_rx,
    })
}

#[derive(Debug)]
enum SourceMessage {
    Packet {
        source: usize,
        samples: Vec<f32>,
        rms: f32,
    },
    Failed {
        message: String,
    },
    Finished,
}

fn capture_source(index: usize, source: &str, stop: Arc<AtomicBool>, tx: Sender<SourceMessage>) {
    let spec = Spec {
        format: Format::F32le,
        rate: SAMPLE_RATE,
        channels: CHANNELS,
    };
    let attributes = BufferAttr {
        maxlength: u32::MAX,
        tlength: u32::MAX,
        prebuf: u32::MAX,
        minreq: u32::MAX,
        fragsize: BYTES_PER_CHUNK as u32,
    };
    let stream = match Simple::new(
        None,
        "Captionr",
        Direction::Record,
        Some(source),
        "Captionr captions",
        &spec,
        None,
        Some(&attributes),
    ) {
        Ok(stream) => stream,
        Err(error) => {
            let _ = tx.send(SourceMessage::Failed {
                message: format!("could not open audio source {source}: {error}"),
            });
            return;
        }
    };
    let mut bytes = [0u8; BYTES_PER_CHUNK];
    while !stop.load(Ordering::Relaxed) {
        if let Err(error) = stream.read(&mut bytes) {
            let _ = tx.send(SourceMessage::Failed {
                message: format!("audio source {source} stopped: {error}"),
            });
            return;
        }
        let samples: Vec<f32> = bytes
            .chunks_exact(4)
            .map(|chunk| f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]))
            .collect();
        let rms = rms(&samples);
        if tx
            .send(SourceMessage::Packet {
                source: index,
                samples,
                rms,
            })
            .is_err()
        {
            break;
        }
    }
    let _ = tx.send(SourceMessage::Finished);
}

fn mix_sources(
    source_count: usize,
    rx: Receiver<SourceMessage>,
    tx: Sender<CaptureEvent>,
    stop: Arc<AtomicBool>,
) {
    let mut queues: Vec<VecDeque<(Vec<f32>, f32)>> =
        (0..source_count).map(|_| VecDeque::new()).collect();
    let mut finished = 0usize;

    while finished < source_count {
        let message = match rx.recv() {
            Ok(message) => message,
            Err(_) => break,
        };
        match message {
            SourceMessage::Packet {
                source,
                samples,
                rms: packet_rms,
            } => {
                if source_count == 1 {
                    if tx
                        .send(CaptureEvent::Samples {
                            samples,
                            rms: packet_rms,
                        })
                        .is_err()
                    {
                        break;
                    }
                    continue;
                }
                if let Some(queue) = queues.get_mut(source) {
                    queue.push_back((samples, packet_rms));
                }
                while queues.iter().all(|queue| !queue.is_empty()) {
                    let mut mixed: Option<Vec<f32>> = None;
                    for queue in &mut queues {
                        let (samples, _) = queue.pop_front().expect("checked non-empty");
                        if let Some(mixed) = mixed.as_mut() {
                            let length = mixed.len().min(samples.len());
                            for index in 0..length {
                                mixed[index] =
                                    ((mixed[index] + samples[index]) * 0.8).clamp(-1.0, 1.0);
                            }
                            mixed.truncate(length);
                        } else {
                            mixed = Some(samples.into_iter().map(|sample| sample * 0.8).collect());
                        }
                    }
                    if let Some(samples) = mixed {
                        let rms = rms(&samples);
                        if tx.send(CaptureEvent::Samples { samples, rms }).is_err() {
                            return;
                        }
                    }
                }
            }
            SourceMessage::Failed { message } => {
                stop.store(true, Ordering::Relaxed);
                let _ = tx.send(CaptureEvent::Error(message));
                break;
            }
            SourceMessage::Finished => {
                finished += 1;
            }
        }
    }
}

fn rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum: f32 = samples.iter().map(|sample| sample * sample).sum();
    (sum / samples.len() as f32).sqrt().clamp(0.0, 1.0)
}

// ---------------------------------------------------------------------------
// Source discovery
// ---------------------------------------------------------------------------

#[derive(Debug)]
struct SourceSnapshot {
    name: String,
    description: String,
    monitor_of_sink: Option<String>,
    sample_rate: u32,
    channels: u8,
}

#[derive(Debug)]
struct SinkSnapshot {
    name: String,
    description: String,
    monitor_source: Option<String>,
}

#[derive(Debug, Default)]
struct ServerSnapshot {
    default_source: Option<String>,
    default_sink: Option<String>,
}

pub fn inventory() -> Result<AudioInventory, AudioError> {
    let mut mainloop =
        Mainloop::new().ok_or_else(|| AudioError::Pulse("mainloop unavailable".into()))?;
    let mut context = Context::new(&mainloop, "Captionr")
        .ok_or_else(|| AudioError::Pulse("context unavailable".into()))?;
    context
        .connect(None, ContextFlagSet::NOFLAGS, None)
        .map_err(|error| AudioError::Pulse(format!("{error}")))?;
    wait_ready(&mut mainloop, &context)?;
    let introspector = context.introspect();

    let server = Arc::new(Mutex::new(ServerSnapshot::default()));
    let server_callback = Arc::clone(&server);
    let operation = introspector.get_server_info(move |info| {
        if let Ok(mut server) = server_callback.lock() {
            server.default_source = info
                .default_source_name
                .as_ref()
                .map(|name| name.to_string());
            server.default_sink = info.default_sink_name.as_ref().map(|name| name.to_string());
        }
    });
    pump_operation(&mut mainloop, &operation)?;
    drop(operation);

    let sources = Arc::new(Mutex::new(Vec::<SourceSnapshot>::new()));
    let sources_callback = Arc::clone(&sources);
    let operation = introspector.get_source_info_list(move |result| {
        if let ListResult::Item(info) = result {
            if let Some(name) = info.name.as_ref().map(|name| name.to_string()) {
                sources_callback.lock().unwrap().push(SourceSnapshot {
                    name,
                    description: info
                        .description
                        .as_ref()
                        .map(|description| description.to_string())
                        .unwrap_or_default(),
                    monitor_of_sink: info
                        .monitor_of_sink_name
                        .as_ref()
                        .map(|name| name.to_string()),
                    sample_rate: info.sample_spec.rate,
                    channels: info.sample_spec.channels,
                });
            }
        }
    });
    pump_operation(&mut mainloop, &operation)?;
    drop(operation);

    let sinks = Arc::new(Mutex::new(Vec::<SinkSnapshot>::new()));
    let sinks_callback = Arc::clone(&sinks);
    let operation = introspector.get_sink_info_list(move |result| {
        if let ListResult::Item(info) = result {
            if let Some(name) = info.name.as_ref().map(|name| name.to_string()) {
                sinks_callback.lock().unwrap().push(SinkSnapshot {
                    name,
                    description: info
                        .description
                        .as_ref()
                        .map(|description| description.to_string())
                        .unwrap_or_default(),
                    monitor_source: info
                        .monitor_source_name
                        .as_ref()
                        .map(|name| name.to_string()),
                });
            }
        }
    });
    pump_operation(&mut mainloop, &operation)?;
    drop(operation);

    let server = server.lock().unwrap();
    let sources = sources.lock().unwrap();
    let sinks = sinks.lock().unwrap();
    let sink_by_name: HashMap<&str, &SinkSnapshot> = sinks
        .iter()
        .map(|sink| (sink.name.as_str(), sink))
        .collect();

    let default_system = server
        .default_sink
        .as_deref()
        .and_then(|default_sink| {
            sinks
                .iter()
                .find(|sink| sink.name == default_sink)
                .and_then(|sink| sink.monitor_source.clone())
        })
        .or_else(|| {
            sources
                .iter()
                .find(|source| source.monitor_of_sink.as_deref() == server.default_sink.as_deref())
                .map(|source| source.name.clone())
        });

    let mut devices: Vec<AudioDevice> = sources
        .iter()
        .map(|source| {
            let system = source.monitor_of_sink.is_some();
            let sink = source
                .monitor_of_sink
                .as_deref()
                .and_then(|name| sink_by_name.get(name).copied());
            let label = if system {
                sink.map(|sink| sink.description.clone())
                    .filter(|description| !description.is_empty())
                    .unwrap_or_else(|| source.description.clone())
            } else {
                source.description.clone()
            };
            let label = if label.is_empty() {
                source.name.clone()
            } else {
                label
            };
            let is_default = if system {
                source.monitor_of_sink.as_deref() == server.default_sink.as_deref()
            } else {
                server.default_source.as_deref() == Some(source.name.as_str())
            };
            AudioDevice {
                id: source.name.clone(),
                label,
                kind: if system {
                    DeviceKind::SystemAudio
                } else {
                    DeviceKind::Microphone
                },
                is_default,
                sample_rate: source.sample_rate,
                channels: source.channels,
            }
        })
        .collect();
    devices.sort_by(|left, right| {
        (left.kind != DeviceKind::Microphone)
            .cmp(&(right.kind != DeviceKind::Microphone))
            .then_with(|| left.label.to_lowercase().cmp(&right.label.to_lowercase()))
    });

    let default_microphone = devices
        .iter()
        .find(|device| device.kind == DeviceKind::Microphone && device.is_default)
        .map(|device| device.id.clone())
        .or_else(|| server.default_source.clone());

    Ok(AudioInventory {
        devices,
        default_microphone,
        default_system,
    })
}

fn wait_ready(mainloop: &mut Mainloop, context: &Context) -> Result<(), AudioError> {
    let started = Instant::now();
    loop {
        match mainloop.iterate(false) {
            IterateResult::Err(error) => return Err(AudioError::Pulse(format!("{error}"))),
            IterateResult::Quit(_) => return Err(AudioError::Pulse("mainloop quit".into())),
            IterateResult::Success(_) => {}
        }
        match context.get_state() {
            ContextState::Ready => return Ok(()),
            ContextState::Failed | ContextState::Terminated => {
                return Err(AudioError::Pulse(
                    "could not connect to PulseAudio/PipeWire".into(),
                ));
            }
            _ => {}
        }
        if started.elapsed() > Duration::from_secs(5) {
            return Err(AudioError::Pulse(
                "timed out connecting to audio server".into(),
            ));
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn pump_operation<C: ?Sized>(
    mainloop: &mut Mainloop,
    operation: &operation::Operation<C>,
) -> Result<(), AudioError> {
    let started = Instant::now();
    while operation.get_state() == operation::State::Running {
        match mainloop.iterate(false) {
            IterateResult::Err(error) => return Err(AudioError::Pulse(format!("{error}"))),
            IterateResult::Quit(_) => return Err(AudioError::Pulse("mainloop quit".into())),
            IterateResult::Success(_) => {}
        }
        if started.elapsed() > Duration::from_secs(5) {
            return Err(AudioError::Pulse("audio query timed out".into()));
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rms_of_silence_and_full_scale() {
        assert_eq!(rms(&[]), 0.0);
        assert_eq!(rms(&[0.0; 640]), 0.0);
        assert!((rms(&[1.0; 640]) - 1.0).abs() < 0.001);
    }

    #[test]
    fn inventory_lists_the_running_audio_server() {
        // Requires a live PulseAudio/PipeWire session; CI machines often do
        // not have one, so this is a best-effort check rather than a failure.
        let Ok(inventory) = inventory() else {
            eprintln!("skipping: no PulseAudio/PipeWire session is running");
            return;
        };
        assert!(
            !inventory.devices.is_empty(),
            "expected at least one source"
        );
    }
}
