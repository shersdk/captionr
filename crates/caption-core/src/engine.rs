//! TinyASR worker thread. The worker owns the model and the current live
//! session; callers only exchange commands and events with it.

use std::path::PathBuf;
use std::thread::JoinHandle;

use crossbeam_channel::{Receiver, Sender, unbounded};
use serde::{Deserialize, Serialize};

use crate::captions::CaptionWord;

#[derive(Clone, Debug)]
pub enum EngineCommand {
    WarmModel {
        pack_id: String,
        asr: PathBuf,
        vad: PathBuf,
        threads: u32,
    },
    StartSession {
        pack_id: String,
        asr: PathBuf,
        vad: PathBuf,
        language: String,
        beam: u32,
        threads: u32,
    },
    PushAudio(Vec<f32>),
    FinishSession,
    Shutdown,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum EngineEvent {
    ModelLoaded {
        pack_id: String,
        languages: Vec<String>,
        chunk_ms: u32,
    },
    ModelLoadFailed {
        pack_id: String,
        error: String,
    },
    SessionStarted {
        pack_id: String,
        language: String,
    },
    Partial {
        open: Vec<CaptionWord>,
        tail: Vec<CaptionWord>,
    },
    Commit {
        words: Vec<CaptionWord>,
    },
    Replace {
        words: Vec<CaptionWord>,
    },
    Eou {
        at: f32,
        p: f32,
    },
    SessionFinished {
        duration_seconds: f32,
    },
    Error {
        message: String,
    },
}

struct LoadedModel {
    pack_id: String,
    models: tinyasr::Models,
}

pub struct Engine {
    pub commands: Sender<EngineCommand>,
    pub events: Receiver<EngineEvent>,
    join: Option<JoinHandle<()>>,
}

impl Engine {
    pub fn spawn() -> Result<Self, std::io::Error> {
        let (command_tx, command_rx) = unbounded::<EngineCommand>();
        let (event_tx, event_rx) = unbounded::<EngineEvent>();
        let join = std::thread::Builder::new()
            .name("captionr-asr".into())
            .spawn(move || worker(command_rx, event_tx))?;
        Ok(Self {
            commands: command_tx,
            events: event_rx,
            join: Some(join),
        })
    }

    pub fn shutdown(mut self) {
        let _ = self.commands.send(EngineCommand::Shutdown);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        if self.join.is_some() {
            let _ = self.commands.send(EngineCommand::Shutdown);
            if let Some(join) = self.join.take() {
                let _ = join.join();
            }
        }
    }
}

fn send_event(tx: &Sender<EngineEvent>, event: EngineEvent) {
    let _ = tx.send(event);
}

fn ensure_model(
    current: &mut Option<LoadedModel>,
    pack_id: &str,
    asr: &std::path::Path,
    vad: &std::path::Path,
    threads: u32,
    events: &Sender<EngineEvent>,
) -> bool {
    if current
        .as_ref()
        .is_some_and(|loaded| loaded.pack_id == pack_id)
    {
        return true;
    }
    match tinyasr::Models::load_file(asr, vad) {
        Ok(mut models) => {
            models.set_threads(threads.max(1) as usize);
            let languages = models.langs().into_iter().map(str::to_owned).collect();
            let chunk_ms = models.chunk_ms();
            *current = Some(LoadedModel {
                pack_id: pack_id.to_string(),
                models,
            });
            send_event(
                events,
                EngineEvent::ModelLoaded {
                    pack_id: pack_id.to_string(),
                    languages,
                    chunk_ms,
                },
            );
            true
        }
        Err(error) => {
            send_event(
                events,
                EngineEvent::ModelLoadFailed {
                    pack_id: pack_id.to_string(),
                    error: error.to_string(),
                },
            );
            false
        }
    }
}

fn worker(commands: Receiver<EngineCommand>, events: Sender<EngineEvent>) {
    let mut current: Option<LoadedModel> = None;
    loop {
        let command = match commands.recv() {
            Ok(command) => command,
            Err(_) => break,
        };
        match command {
            EngineCommand::WarmModel {
                pack_id,
                asr,
                vad,
                threads,
            } => {
                let _ = ensure_model(&mut current, &pack_id, &asr, &vad, threads, &events);
            }
            EngineCommand::StartSession {
                pack_id,
                asr,
                vad,
                language,
                beam,
                threads,
            } => {
                if !ensure_model(&mut current, &pack_id, &asr, &vad, threads, &events) {
                    continue;
                }
                let Some(loaded) = current.as_ref() else {
                    continue;
                };
                let start = std::time::Instant::now();
                let options = tinyasr::Options {
                    beam: beam.max(1) as usize,
                    low_cpu: false,
                    clock: Some(Box::new(move || start.elapsed().as_secs_f64())),
                    ..Default::default()
                };
                let mut session = match tinyasr::Session::new(&loaded.models, &language, options) {
                    Ok(session) => session,
                    Err(error) => {
                        send_event(&events, EngineEvent::Error { message: error });
                        continue;
                    }
                };
                send_event(
                    &events,
                    EngineEvent::SessionStarted {
                        pack_id: pack_id.clone(),
                        language: language.clone(),
                    },
                );
                let mut samples_seen: u64 = 0;
                loop {
                    match commands.recv() {
                        Ok(EngineCommand::PushAudio(pcm)) => {
                            samples_seen += pcm.len() as u64;
                            emit_asr_events(&events, session.push(&pcm));
                        }
                        Ok(EngineCommand::FinishSession) => {
                            emit_asr_events(&events, session.finish());
                            send_event(
                                &events,
                                EngineEvent::SessionFinished {
                                    duration_seconds: samples_seen as f32 / 16_000.0,
                                },
                            );
                            break;
                        }
                        Ok(EngineCommand::Shutdown) => {
                            emit_asr_events(&events, session.finish());
                            send_event(
                                &events,
                                EngineEvent::SessionFinished {
                                    duration_seconds: samples_seen as f32 / 16_000.0,
                                },
                            );
                            return;
                        }
                        Ok(EngineCommand::StartSession { .. }) => {
                            send_event(
                                &events,
                                EngineEvent::Error {
                                    message: "a caption session is already running".into(),
                                },
                            );
                        }
                        Ok(EngineCommand::WarmModel { .. }) => {
                            send_event(
                                &events,
                                EngineEvent::Error {
                                    message: "cannot load a model while captions are running"
                                        .into(),
                                },
                            );
                        }
                        Err(_) => return,
                    }
                }
            }
            EngineCommand::PushAudio(_) => {
                send_event(
                    &events,
                    EngineEvent::Error {
                        message: "no caption session is active".into(),
                    },
                );
            }
            EngineCommand::FinishSession => {
                send_event(
                    &events,
                    EngineEvent::Error {
                        message: "no caption session is active".into(),
                    },
                );
            }
            EngineCommand::Shutdown => break,
        }
    }
}

fn emit_asr_events(events: &Sender<EngineEvent>, incoming: Vec<tinyasr::Event>) {
    for event in incoming {
        let converted = match event {
            tinyasr::Event::Partial { open, tail } => EngineEvent::Partial {
                open: open.into_iter().map(CaptionWord::from).collect(),
                tail: tail.into_iter().map(CaptionWord::from).collect(),
            },
            tinyasr::Event::Commit(words) => EngineEvent::Commit {
                words: words.into_iter().map(CaptionWord::from).collect(),
            },
            tinyasr::Event::Replace(words) => EngineEvent::Replace {
                words: words.into_iter().map(CaptionWord::from).collect(),
            },
            tinyasr::Event::Eou { at, p } => EngineEvent::Eou { at, p },
        };
        send_event(events, converted);
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::time::Duration;

    use super::*;

    /// Integration test requiring the real model files and a 16 kHz mono WAV.
    /// Enable with:
    ///   CAPTIONR_TEST_MODELS=models CAPTIONR_TEST_WAV=/path/to/jfk16.wav cargo test ...
    #[test]
    fn streams_a_real_recording() {
        let Ok(models_dir) = std::env::var("CAPTIONR_TEST_MODELS") else {
            return;
        };
        let Ok(wav_path) = std::env::var("CAPTIONR_TEST_WAV") else {
            return;
        };
        let engine = Engine::spawn().unwrap();
        let asr = PathBuf::from(&models_dir).join("en-es-it-pt.tzf");
        let vad = PathBuf::from(&models_dir).join("silero_vad.onnx");
        engine
            .commands
            .send(EngineCommand::WarmModel {
                pack_id: "en-es-it-pt".into(),
                asr: asr.clone(),
                vad: vad.clone(),
                threads: 4,
            })
            .unwrap();

        let started = engine
            .events
            .recv_timeout(Duration::from_secs(30))
            .expect("model load event");
        assert!(matches!(started, EngineEvent::ModelLoaded { .. }));

        engine
            .commands
            .send(EngineCommand::StartSession {
                pack_id: "en-es-it-pt".into(),
                asr,
                vad,
                language: "en".into(),
                beam: 4,
                threads: 4,
            })
            .unwrap();
        assert!(matches!(
            engine.events.recv_timeout(Duration::from_secs(10)).unwrap(),
            EngineEvent::SessionStarted { .. }
        ));

        let mut reader = hound::WavReader::open(wav_path).unwrap();
        let samples: Vec<f32> = reader
            .samples::<i16>()
            .map(|sample| sample.unwrap() as f32 / 32768.0)
            .collect();
        for chunk in samples.chunks(640) {
            engine
                .commands
                .send(EngineCommand::PushAudio(chunk.to_vec()))
                .unwrap();
        }
        engine.commands.send(EngineCommand::FinishSession).unwrap();

        let mut committed_words = Vec::new();
        loop {
            match engine.events.recv_timeout(Duration::from_secs(30)).unwrap() {
                EngineEvent::Commit { words } => committed_words.extend(words),
                EngineEvent::SessionFinished { .. } => break,
                _ => {}
            }
        }
        let text = crate::captions::assemble(&committed_words);
        assert!(text.to_lowercase().contains("country"), "got: {text}");
        engine.shutdown();
    }
}
