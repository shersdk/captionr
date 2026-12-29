//! Developer probe: list audio devices and record a few seconds to a raw file.
//! Usage:
//!   cargo run -p caption-audio --example audio_probe -- list
//!   cargo run -p caption-audio --example audio_probe -- record system 5 /tmp/out.f32
//!   cargo run -p caption-audio --example audio_probe -- record mic 5 /tmp/out.f32
//!   cargo run -p caption-audio --example audio_probe -- record both 5 /tmp/out.f32

use std::io::Write;
use std::time::{Duration, Instant};

use caption_audio::{CaptureConfig, CaptureEvent, DeviceKind, inventory, start};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let inventory = inventory().expect("audio inventory");
    for device in &inventory.devices {
        println!(
            "{:?}\tdefault={}\t{} Hz/{} ch\t{}\t{}",
            device.kind,
            device.is_default,
            device.sample_rate,
            device.channels,
            device.id,
            device.label
        );
    }
    println!("default microphone: {:?}", inventory.default_microphone);
    println!("default system: {:?}", inventory.default_system);

    if args.get(1).map(String::as_str) != Some("record") {
        return;
    }
    let mode = args.get(2).map(String::as_str).unwrap_or("system");
    let seconds: f32 = args
        .get(3)
        .and_then(|value| value.parse().ok())
        .unwrap_or(5.0);
    let path = args
        .get(4)
        .cloned()
        .unwrap_or_else(|| "/tmp/captionr-probe.f32".into());
    let mut config = CaptureConfig::default();
    match mode {
        "mic" => config.microphone = inventory.default_microphone.clone(),
        "both" => {
            config.microphone = inventory.default_microphone.clone();
            config.system = inventory.default_system.clone();
        }
        _ => config.system = inventory.default_system.clone(),
    }
    println!("capture: {:?}", config);
    let mut capture = start(&config).expect("start capture");
    let started = Instant::now();
    let mut file = std::fs::File::create(&path).expect("create output");
    let mut chunks = 0usize;
    let mut peak_rms = 0.0f32;
    while started.elapsed() < Duration::from_secs_f32(seconds) {
        match capture.events.recv_timeout(Duration::from_secs(2)) {
            Ok(CaptureEvent::Samples { samples, rms }) => {
                chunks += 1;
                peak_rms = peak_rms.max(rms);
                for sample in samples {
                    file.write_all(&sample.to_le_bytes()).unwrap();
                }
                if chunks.is_multiple_of(25) {
                    println!("{:.2}s rms={:.4}", started.elapsed().as_secs_f32(), rms);
                }
            }
            Ok(CaptureEvent::Error(message)) => {
                println!("capture error: {message}");
                break;
            }
            Err(error) => {
                println!("capture channel ended: {error}");
                break;
            }
        }
    }
    capture.stop();
    println!(
        "wrote {chunks} chunks (~{:.2}s), peak_rms={peak_rms:.4}, file={path}",
        chunks as f32 * 0.04
    );
    // keep the DeviceKind import used in list mode
    let _ = DeviceKind::SystemAudio;
}
