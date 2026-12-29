//! Screen-lock watching.
//!
//! Implemented with the D-Bus APIs the desktop exposes to the session. The
//! watcher is best-effort: when the service is unavailable the overlay still
//! works, but the lock-screen privacy feature reports unsupported.

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::time::Duration;

use futures_util::StreamExt;

const SCREEN_SAVERS: &[(&str, &str, &str)] = &[
    (
        "org.freedesktop.ScreenSaver",
        "/org/freedesktop/ScreenSaver",
        "org.freedesktop.ScreenSaver",
    ),
    (
        "org.gnome.ScreenSaver",
        "/org/gnome/ScreenSaver",
        "org.gnome.ScreenSaver",
    ),
];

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
/// Returns an error string when the watcher thread cannot be started. The
/// watcher reconnects automatically when the session's screen-saver service is
/// replaced or restarted.
pub fn spawn_watcher<F>(on_change: F) -> Result<LockWatcher, String>
where
    F: Fn(bool) + Send + 'static,
{
    let stop = Arc::new(AtomicBool::new(false));
    let stop_thread = Arc::clone(&stop);
    let join = std::thread::Builder::new()
        .name("captionr-screen-lock".into())
        .spawn(move || {
            let runtime = match tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                Ok(runtime) => runtime,
                Err(error) => {
                    log::warn!("screen lock watcher runtime unavailable: {error}");
                    return;
                }
            };
            runtime.block_on(run(stop_thread, on_change));
        })
        .map_err(|error| error.to_string())?;
    Ok(LockWatcher {
        stop,
        join: Some(join),
    })
}

async fn run<F>(stop: Arc<AtomicBool>, on_change: F)
where
    F: Fn(bool) + Send + 'static,
{
    let mut last_error = String::new();
    while !stop.load(Ordering::Relaxed) {
        match watch_once(&stop, &on_change).await {
            Ok(()) => {}
            Err(error) => {
                if error != last_error {
                    log::warn!("{error}");
                    last_error = error;
                }
            }
        }
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
}

async fn watch_once<F>(stop: &Arc<AtomicBool>, on_change: &F) -> Result<(), String>
where
    F: Fn(bool) + Send + 'static,
{
    let connection = ashpd::zbus::Connection::session()
        .await
        .map_err(|error| format!("screen lock watcher could not connect to D-Bus: {error}"))?;

    for (destination, path, interface) in SCREEN_SAVERS {
        let proxy =
            match ashpd::zbus::Proxy::new(&connection, *destination, *path, *interface).await {
                Ok(proxy) => proxy,
                Err(_) => continue,
            };
        let active: bool = match proxy.call("GetActive", &()).await {
            Ok(active) => active,
            Err(_) => continue,
        };
        on_change(active);
        let mut signals = proxy
            .receive_signal("ActiveChanged")
            .await
            .map_err(|error| {
                format!("screen lock watcher could not subscribe to signals: {error}")
            })?;

        loop {
            tokio::select! {
                _ = tokio::time::sleep(Duration::from_secs(1)) => {
                    if stop.load(Ordering::Relaxed) {
                        return Ok(());
                    }
                }
                signal = signals.next() => {
                    match signal {
                        Some(message) => {
                            if let Ok(changed) = message.body().deserialize::<bool>() {
                                on_change(changed);
                            }
                        }
                        None => {
                            return Err("screen lock watcher lost its D-Bus signal stream".into());
                        }
                    }
                }
            }
        }
    }

    Err("no ScreenSaver D-Bus service was found".into())
}
