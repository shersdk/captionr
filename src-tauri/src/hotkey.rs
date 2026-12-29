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

/// Register (or re-register) the configured toggle shortcut. On Wayland this
/// uses the GlobalShortcuts portal and may show the compositor's dialog.
pub fn register(app: &AppHandle, shared: &Arc<SharedState>, shortcut: &str) {
    if is_wayland() {
        register_portal(app, shared, shortcut);
    } else {
        register_x11(app, shared, shortcut);
    }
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
    tauri::async_runtime::spawn(async move {
        let result = caption_platform::portal_shortcuts::register_toggle(
            "captionr-toggle-captions",
            "Start or stop Captionr captions",
            Some(&shortcut),
            move || {
                let _ = control.send(ControllerCommand::Toggle);
            },
        )
        .await;
        match result {
            Ok(handle) => {
                *shared.portal_hotkey.lock().expect("portal lock") = Some(handle);
                log::info!("global shortcut registered through the portal: {shortcut}");
                publish_status(
                    &app,
                    &shared,
                    HotkeyStatus {
                        backend: "portal".into(),
                        ok: true,
                        message: "Configured through the system shortcuts portal".into(),
                        shortcut: Some(shortcut),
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
                            "No global shortcut. Use the tray or bind `captionr --toggle` in system settings. ({error})"
                        ),
                        shortcut: Some(shortcut),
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
                    shortcut: Some(shortcut.to_string()),
                },
            );
        }
    }
}
