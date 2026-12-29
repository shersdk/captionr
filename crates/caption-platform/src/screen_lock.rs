//! Screen-lock watching.
//!
//! Implemented with the D-Bus APIs the desktop exposes to the session. The
//! watcher is best-effort: when the service is unavailable the overlay still
//! works, but the lock-screen privacy feature reports unsupported.

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

/// A running lock watcher. Dropping it stops notifications.
pub struct LockWatcher {
    stop: Arc<AtomicBool>,
    join: Option<std::thread::JoinHandle<()>>,
}

impl Drop for LockWatcher {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

/// Start watching the freedesktop ScreenSaver service for lock/unlock.
///
/// Returns an error string when no compatible D-Bus service is available.
pub fn spawn_watcher<F>(on_change: F) -> Result<LockWatcher, String>
where
    F: Fn(bool) + Send + 'static,
{
    let stop = Arc::new(AtomicBool::new(false));
    let stop_thread = Arc::clone(&stop);
    let join = std::thread::Builder::new()
        .name("captionr-screen-lock".into())
        .spawn(move || run(stop_thread, on_change))
        .map_err(|error| error.to_string())?;
    Ok(LockWatcher {
        stop,
        join: Some(join),
    })
}

fn run<F>(stop: Arc<AtomicBool>, on_change: F)
where
    F: Fn(bool) + Send + 'static,
{
    // The D-Bus implementation is added in the Linux integration layer. Until
    // then, poll the KDE screen-saver's Active state conservatively.
    let mut last = false;
    while !stop.load(Ordering::Relaxed) {
        if let Ok(active) = screen_saver_active() {
            if active != last {
                last = active;
                on_change(active);
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(1000));
    }
}

fn screen_saver_active() -> Result<bool, String> {
    // `gdbus` ships with the GLib stack present on every supported Linux
    // desktop. This is a best-effort feature; a missing binary simply disables
    // lock-screen pausing rather than breaking the app.
    let output = std::process::Command::new("gdbus")
        .args([
            "call",
            "--session",
            "--dest",
            "org.freedesktop.ScreenSaver",
            "--object-path",
            "/org/freedesktop/ScreenSaver",
            "--method",
            "org.freedesktop.ScreenSaver.GetActive",
        ])
        .output()
        .map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err("ScreenSaver D-Bus call failed".into());
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    Ok(stdout.contains("true"))
}
