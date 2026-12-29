//! The always-on-top caption overlay.

use std::ffi::c_void;

use caption_core::settings::OverlaySettings;
use tauri::{AppHandle, LogicalPosition, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

pub const LABEL: &str = "overlay";

pub fn create(app: &AppHandle, settings: &OverlaySettings) -> tauri::Result<WebviewWindow> {
    let window = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("overlay.html".into()))
        .title("Captionr captions")
        .inner_size(1180.0, 400.0)
        .transparent(true)
        .decorations(false)
        .resizable(false)
        .focused(false)
        .focusable(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .visible(false)
        .build()?;

    configure_linux_overlay(&window, settings, true)?;
    Ok(window)
}

pub fn show(app: &AppHandle, settings: &OverlaySettings) {
    let app = app.clone();
    let settings = settings.clone();
    let _ = app.clone().run_on_main_thread(move || {
        if let Some(window) = app.get_webview_window(LABEL) {
            if let Err(error) = configure_linux_overlay(&window, &settings, false) {
                log::warn!("could not position the caption overlay: {error}");
            }
            if let Err(error) = window.show() {
                log::warn!("could not show the caption overlay: {error}");
            }
            let _ = window.set_ignore_cursor_events(true);
        }
    });
}

pub fn hide(app: &AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window(LABEL) {
        window.hide()?;
    }
    Ok(())
}

/// Apply layout-related settings from any thread by dispatching to the GTK
/// main thread.
pub fn apply_layout(app: &AppHandle, settings: &OverlaySettings) {
    let app = app.clone();
    let settings = settings.clone();
    let _ = app.clone().run_on_main_thread(move || {
        if let Some(window) = app.get_webview_window(LABEL) {
            if let Err(error) = configure_linux_overlay(&window, &settings, false) {
                log::warn!("could not apply overlay layout: {error}");
            }
            let _ = window.set_ignore_cursor_events(true);
        }
    });
}

#[cfg(target_os = "linux")]
fn configure_linux_overlay(
    window: &WebviewWindow,
    settings: &OverlaySettings,
    initialize: bool,
) -> tauri::Result<()> {
    use caption_platform::layer_shell;
    use gtk::prelude::*;

    if layer_shell::is_supported() {
        let gtk_window = window.gtk_window()?;
        let raw = gtk_window.as_ptr() as *mut c_void;
        let display = gtk::gdk::Display::default();
        let monitor = display.as_ref().and_then(|display| {
            let selected = settings.monitor.as_deref().and_then(|name| {
                let index = window.available_monitors().ok().and_then(|monitors| {
                    monitors.iter().position(|monitor| {
                        monitor.name().map(|value| value.as_str()) == Some(name)
                    })
                })?;
                display.monitor(index as i32)
            });
            selected.or_else(|| display.primary_monitor())
        });
        unsafe {
            if initialize {
                layer_shell::init_for_window(raw);
                layer_shell::set_layer(raw, layer_shell::LAYER_OVERLAY);
            }
            if let Some(monitor) = monitor {
                layer_shell::set_monitor(raw, monitor.as_ptr() as *mut c_void);
            }
            layer_shell::set_anchor(raw, layer_shell::EDGE_LEFT, true);
            layer_shell::set_anchor(raw, layer_shell::EDGE_RIGHT, true);
            layer_shell::set_anchor(
                raw,
                layer_shell::EDGE_TOP,
                settings.anchor == caption_core::settings::OverlayAnchor::Top,
            );
            layer_shell::set_anchor(
                raw,
                layer_shell::EDGE_BOTTOM,
                settings.anchor == caption_core::settings::OverlayAnchor::Bottom,
            );
            layer_shell::set_margin(raw, layer_shell::EDGE_LEFT, 0);
            layer_shell::set_margin(raw, layer_shell::EDGE_RIGHT, 0);
            layer_shell::set_margin(
                raw,
                layer_shell::EDGE_TOP,
                if settings.anchor == caption_core::settings::OverlayAnchor::Top {
                    settings.margin
                } else {
                    0
                },
            );
            layer_shell::set_margin(
                raw,
                layer_shell::EDGE_BOTTOM,
                if settings.anchor == caption_core::settings::OverlayAnchor::Bottom {
                    settings.margin
                } else {
                    0
                },
            );
            layer_shell::set_exclusive_zone(raw, -1);
            layer_shell::set_keyboard_mode(raw, layer_shell::KEYBOARD_NONE);
        }
        return Ok(());
    }

    // X11 / non-layer-shell fallback: keep the window non-activating and place
    // it roughly where the configured anchor says. The caption panel itself
    // still uses CSS to align its visible content.
    let selected = settings.monitor.as_deref().and_then(|name| {
        window.available_monitors().ok().and_then(|monitors| {
            monitors
                .into_iter()
                .find(|monitor| monitor.name().map(|value| value.as_str()) == Some(name))
        })
    });
    let monitor = match selected {
        Some(monitor) => Some(monitor),
        None => window.primary_monitor()?.or(window.current_monitor()?),
    };
    if let Some(monitor) = monitor {
        let scale = monitor.scale_factor();
        let position = monitor.position();
        let size = monitor.size();
        let width = 1180.0f64;
        let height = 400.0f64;
        let monitor_x = position.x as f64 / scale;
        let monitor_y = position.y as f64 / scale;
        let monitor_width = size.width as f64 / scale;
        let monitor_height = size.height as f64 / scale;
        let x = monitor_x + (monitor_width - width) / 2.0;
        let y = match settings.anchor {
            caption_core::settings::OverlayAnchor::Top => monitor_y + settings.margin as f64,
            caption_core::settings::OverlayAnchor::Bottom => {
                monitor_y + monitor_height - height - settings.margin as f64
            }
        };
        let _ = window.set_position(LogicalPosition::new(x.max(monitor_x), y.max(monitor_y)));
    }
    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn configure_linux_overlay(
    _window: &WebviewWindow,
    _settings: &OverlaySettings,
    _initialize: bool,
) -> tauri::Result<()> {
    Ok(())
}
