//! Global shortcut registration for the toggle-captions action.

use std::sync::Arc;

use tauri::{AppHandle, Emitter};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

use crate::state::{ControllerCommand, HotkeyStatus, SharedState};

pub fn is_wayland() -> bool {
    std::env::var("XDG_SESSION_TYPE")
        .map(|value| value.eq_ignore_ascii_case("wayland"))
        .unwrap_or(false)
        || std::env::var_os("WAYLAND_DISPLAY").is_some()
}

fn publish_status(app: &AppHandle, shared: &Arc<SharedState>, status: HotkeyStatus) {
    *shared.hotkey_status.lock().expect("hotkey status lock") = status.clone();
    let _ = app.emit("hotkey-status", status);
}

fn is_kde() -> bool {
    ["XDG_CURRENT_DESKTOP", "XDG_SESSION_DESKTOP"]
        .iter()
        .filter_map(|key| std::env::var(key).ok())
        .any(|value| value.to_ascii_lowercase().contains("kde"))
}

/// Register (or re-register) the configured toggle shortcut. On KDE Wayland
/// this uses KDE's global shortcut service directly so the default binding is
/// installed without a portal confirmation step. Other Wayland desktops use
/// the GlobalShortcuts portal.
pub fn register(app: &AppHandle, shared: &Arc<SharedState>, shortcut: &str) {
    if is_wayland() {
        let _ = shared.portal_hotkey.lock().expect("portal lock").take();
        let _ = shared.kde_hotkey.lock().expect("kde lock").take();
        if is_kde() {
            register_kde(app, shared, shortcut);
        } else {
            register_portal(app, shared, shortcut);
        }
    } else {
        register_x11(app, shared, shortcut);
    }
}

fn register_kde(app: &AppHandle, shared: &Arc<SharedState>, shortcut: &str) {
    publish_status(
        app,
        shared,
        HotkeyStatus {
            backend: "kde".into(),
            ok: false,
            message: "Connecting to KDE's global shortcut service…".into(),
            shortcut: Some(shortcut.into()),
        },
    );

    let app = app.clone();
    let shared = Arc::clone(shared);
    let control = shared.control.clone();
    let shortcut = shortcut.to_string();
    tauri::async_runtime::spawn(async move {
        let component = app.config().identifier.clone();
        let result = caption_platform::kde_shortcuts::register_toggle(
            &component,
            "captionr-toggle-captions",
            "Start or stop Captionr captions",
            &shortcut,
            move || {
                let _ = control.send(ControllerCommand::Toggle);
            },
        )
        .await;
        match result {
            Ok(handle) => {
                let actual = handle.trigger().to_string();
                *shared.kde_hotkey.lock().expect("kde lock") = Some(handle);
                log::info!("global shortcut registered through KDE global shortcuts: {actual}");
                publish_status(
                    &app,
                    &shared,
                    HotkeyStatus {
                        backend: "kde".into(),
                        ok: true,
                        message: "Configured with KDE global shortcuts".into(),
                        shortcut: Some(actual),
                    },
                );
            }
            Err(error) => {
                log::warn!(
                    "KDE global shortcut service unavailable: {error}; falling back to the portal"
                );
                register_portal(&app, &shared, &shortcut);
            }
        }
    });
}

fn register_portal(app: &AppHandle, shared: &Arc<SharedState>, shortcut: &str) {
    // Drop the previous portal session before creating another.
    let _ = shared.portal_hotkey.lock().expect("portal lock").take();
    publish_status(
        app,
        shared,
        HotkeyStatus {
            backend: "portal".into(),
            ok: false,
            message: "Waiting for the system shortcut confirmation…".into(),
            shortcut: Some(shortcut.into()),
        },
    );

    let app = app.clone();
    let shared = Arc::clone(shared);
    let control = shared.control.clone();
    let shortcut = shortcut.to_string();
    let app_changed = app.clone();
    let shared_changed = Arc::clone(&shared);
    let on_changed = move |trigger: String| {
        let bound = !trigger.trim().is_empty();
        publish_status(
            &app_changed,
            &shared_changed,
            HotkeyStatus {
                backend: "portal".into(),
                ok: bound,
                message: if bound {
                    "Configured through the system shortcuts portal".into()
                } else {
                    "The shortcut is not assigned. Open Settings → Shortcut to assign one.".into()
                },
                shortcut: if bound { Some(trigger) } else { None },
            },
        );
    };
    tauri::async_runtime::spawn(async move {
        let result = caption_platform::portal_shortcuts::register_toggle(
            "captionr-toggle-captions",
            "Start or stop Captionr captions",
            Some(&shortcut),
            move || {
                let _ = control.send(ControllerCommand::Toggle);
            },
            on_changed,
        )
        .await;
        match result {
            Ok(handle) => {
                let actual = handle.trigger().to_string();
                let bound = !actual.trim().is_empty();
                *shared.portal_hotkey.lock().expect("portal lock") = Some(handle);
                if bound {
                    log::info!("global shortcut registered through the portal: {actual}");
                } else {
                    log::warn!("the desktop has not assigned a key to the Captionr shortcut yet");
                }
                publish_status(
                    &app,
                    &shared,
                    HotkeyStatus {
                        backend: "portal".into(),
                        ok: bound,
                        message: if bound {
                            "Configured through the system shortcuts portal".into()
                        } else {
                            "The shortcut is not assigned. Open Settings → Shortcut to assign one."
                                .into()
                        },
                        shortcut: if bound { Some(actual) } else { None },
                    },
                );
            }
            Err(error) => {
                log::warn!("global shortcut portal unavailable: {error}");
                publish_status(
                    &app,
                    &shared,
                    HotkeyStatus {
                        backend: "portal".into(),
                        ok: false,
                        message: format!(
                            "The desktop did not bind a shortcut. Use the tray, or assign one in Settings → Shortcut. ({error})"
                        ),
                        shortcut: None,
                    },
                );
            }
        }
    });
}

fn register_x11(app: &AppHandle, shared: &Arc<SharedState>, shortcut: &str) {
    let old = shared.x11_shortcut.lock().expect("x11 lock").take();
    if let Some(old) = old {
        let _ = app.global_shortcut().unregister(old.as_str());
    }
    let control = shared.control.clone();
    let result = app
        .global_shortcut()
        .on_shortcut(shortcut, move |_app, _shortcut, event| {
            if event.state == ShortcutState::Pressed {
                let _ = control.send(ControllerCommand::Toggle);
            }
        });
    match result {
        Ok(()) => {
            *shared.x11_shortcut.lock().expect("x11 lock") = Some(shortcut.to_string());
            log::info!("global shortcut registered through X11: {shortcut}");
            publish_status(
                app,
                shared,
                HotkeyStatus {
                    backend: "x11".into(),
                    ok: true,
                    message: "Global shortcut registered with X11".into(),
                    shortcut: Some(shortcut.to_string()),
                },
            );
        }
        Err(error) => {
            log::warn!("could not register global shortcut {shortcut}: {error}");
            publish_status(
                app,
                shared,
                HotkeyStatus {
                    backend: "x11".into(),
                    ok: false,
                    message: format!(
                        "Could not register {shortcut}. Choose another shortcut in Settings. ({error})"
                    ),
                    shortcut: None,
                },
            );
        }
    }
}
