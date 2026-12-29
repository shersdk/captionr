//! The always-on-top caption overlay.

use std::ffi::c_void;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use caption_core::settings::OverlaySettings;
use tauri::{
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder,
};

use crate::state::SharedState;

pub const LABEL: &str = "overlay";

/// Enter layout editing from the settings UI or the tray.
pub fn begin_edit(app: &AppHandle, state: &Arc<SharedState>) {
    if state.overlay_editing.swap(true, Ordering::SeqCst) {
        return;
    }
    let settings = state.config_snapshot().overlay;
    start_edit(app, &settings);
}

/// Leave layout editing and restore the normal click-through overlay.
pub fn end_edit(app: &AppHandle, state: &Arc<SharedState>, keep_visible: bool) {
    state.overlay_editing.store(false, Ordering::SeqCst);
    stop_edit(app, keep_visible);
}

pub fn create(app: &AppHandle, settings: &OverlaySettings) -> tauri::Result<WebviewWindow> {
    let window = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("overlay.html".into()))
        .title("Captionr captions")
        .inner_size(1180.0, 400.0)
        .transparent(true)
        .decorations(false)
        .resizable(true)
        .focused(false)
        .focusable(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .visible(false)
        .build()?;

    configure_linux_overlay(&window, settings, true)?;

    #[cfg(target_os = "linux")]
    {
        use gtk::prelude::*;

        let gtk_window = window.gtk_window()?;
        let state = app
            .try_state::<Arc<SharedState>>()
            .map(|state| state.inner().clone());
        gtk_window.connect_map_event(move |gtk_window, _event| {
            let editing = state
                .as_ref()
                .is_some_and(|state| state.overlay_editing.load(Ordering::SeqCst));
            apply_widget_click_through(gtk_window, !editing);
            gtk::glib::Propagation::Proceed
        });
    }

    Ok(window)
}

pub fn show(app: &AppHandle, settings: &OverlaySettings) {
    let app = app.clone();
    let settings = settings.clone();
    let _ = app.clone().run_on_main_thread(move || {
        if app
            .try_state::<Arc<SharedState>>()
            .is_some_and(|state| state.overlay_editing.load(Ordering::SeqCst))
        {
            return;
        }
        if let Some(window) = app.get_webview_window(LABEL) {
            if let Err(error) = configure_linux_overlay(&window, &settings, false) {
                log::warn!("could not position the caption overlay: {error}");
            }
            if let Err(error) = window.show() {
                log::warn!("could not show the caption overlay: {error}");
            }
            set_click_through(&window, true);
            let _ = window.set_focusable(false);
            set_keyboard_mode(&window, false);
        }
    });
}

/// Show the overlay as an interactive layout editor. The window covers the
/// selected monitor and receives pointer and keyboard input until editing ends.
pub fn start_edit(app: &AppHandle, settings: &OverlaySettings) {
    let app = app.clone();
    let settings = settings.clone();
    let _ = app.clone().run_on_main_thread(move || {
        let Some(window) = app.get_webview_window(LABEL) else {
            return;
        };
        if let Err(error) = configure_linux_overlay(&window, &settings, false) {
            log::warn!("could not prepare the overlay editor: {error}");
        }
        if let Err(error) = window.show() {
            log::warn!("could not show the overlay editor: {error}");
        }
        set_click_through(&window, false);
        if let Err(error) = window.set_focusable(true) {
            log::warn!("could not focus the overlay editor: {error}");
        }
        set_keyboard_mode(&window, true);
        let _ = window.set_focus();
        let _ = app.emit("overlay-edit-mode", true);

        // The surface may not be mapped yet when show() returns. Retry focus
        // once it is on screen, as long as the editor is still active.
        let app_for_focus = app.clone();
        let window_for_focus = window.clone();
        let _ = std::thread::Builder::new()
            .name("captionr-overlay-focus".into())
            .spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(220));
                let app_inner = app_for_focus.clone();
                let _ = app_for_focus.run_on_main_thread(move || {
                    let editing = app_inner
                        .try_state::<Arc<SharedState>>()
                        .is_some_and(|state| state.overlay_editing.load(Ordering::SeqCst));
                    if editing {
                        let _ = window_for_focus.set_focusable(true);
                        set_keyboard_mode(&window_for_focus, true);
                        let _ = window_for_focus.set_focus();
                    }
                });
            });
    });
}

/// Leave layout editing. The overlay stays visible only when captions are
/// still running; otherwise it is hidden again.
pub fn stop_edit(app: &AppHandle, keep_visible: bool) {
    let app = app.clone();
    let _ = app.clone().run_on_main_thread(move || {
        let Some(window) = app.get_webview_window(LABEL) else {
            return;
        };
        set_click_through(&window, true);
        let _ = window.set_focusable(false);
        set_keyboard_mode(&window, false);
        let _ = app.emit("overlay-edit-mode", false);
        if !keep_visible && let Err(error) = window.hide() {
            log::warn!("could not hide the overlay after editing: {error}");
        }
    });
}

#[cfg(target_os = "linux")]
fn set_keyboard_mode(window: &WebviewWindow, editing: bool) {
    use caption_platform::layer_shell;
    use gtk::prelude::*;

    if !layer_shell::is_supported() {
        return;
    }
    let Ok(gtk_window) = window.gtk_window() else {
        return;
    };
    let mode = if editing {
        layer_shell::KEYBOARD_EXCLUSIVE
    } else {
        layer_shell::KEYBOARD_NONE
    };
    unsafe {
        layer_shell::set_keyboard_mode(gtk_window.as_ptr() as *mut c_void, mode);
    }
}

#[cfg(not(target_os = "linux"))]
fn set_keyboard_mode(_window: &WebviewWindow, _editing: bool) {}

fn set_click_through(window: &WebviewWindow, click_through: bool) {
    #[cfg(target_os = "linux")]
    {
        let Ok(gtk_window) = window.gtk_window() else {
            return;
        };
        apply_widget_click_through(&gtk_window, click_through);
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = window.set_ignore_cursor_events(click_through);
    }
}

#[cfg(target_os = "linux")]
fn apply_widget_click_through(window: &gtk::ApplicationWindow, click_through: bool) {
    use gtk::prelude::*;

    if click_through {
        // An empty GTK input region is click-through. Setting it on the
        // widget (rather than only on the GdkWindow) makes GTK re-apply it
        // when the window is mapped again on Wayland.
        let region = gtk::cairo::Region::create();
        window.input_shape_combine_region(Some(&region));
    } else {
        window.input_shape_combine_region(None);
    }
}

pub fn hide(app: &AppHandle) -> tauri::Result<()> {
    if app
        .try_state::<Arc<SharedState>>()
        .is_some_and(|state| state.overlay_editing.load(Ordering::SeqCst))
    {
        return Ok(());
    }
    if let Some(window) = app.get_webview_window(LABEL) {
        window.hide()?;
    }
    Ok(())
}

/// Apply layout-related settings from any thread by dispatching to the GTK
/// main thread.
pub fn apply_layout(app: &AppHandle, settings: &OverlaySettings) {
    if app
        .try_state::<Arc<SharedState>>()
        .is_some_and(|state| state.overlay_editing.load(Ordering::SeqCst))
    {
        return;
    }
    let app = app.clone();
    let settings = settings.clone();
    let _ = app.clone().run_on_main_thread(move || {
        if let Some(window) = app.get_webview_window(LABEL)
            && let Err(error) = configure_linux_overlay(&window, &settings, false)
        {
            log::warn!("could not apply overlay layout: {error}");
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
            if let Some(monitor) = monitor.as_ref() {
                layer_shell::set_monitor(raw, monitor.as_ptr() as *mut c_void);
            }
            // Span the whole selected monitor. The caption panel itself is
            // positioned by CSS, which lets the layout editor move it freely
            // and lets normal mode honour horizontal offsets.
            layer_shell::set_anchor(raw, layer_shell::EDGE_LEFT, true);
            layer_shell::set_anchor(raw, layer_shell::EDGE_RIGHT, true);
            layer_shell::set_anchor(raw, layer_shell::EDGE_TOP, true);
            layer_shell::set_anchor(raw, layer_shell::EDGE_BOTTOM, true);
            layer_shell::set_margin(raw, layer_shell::EDGE_LEFT, 0);
            layer_shell::set_margin(raw, layer_shell::EDGE_RIGHT, 0);
            layer_shell::set_margin(raw, layer_shell::EDGE_TOP, 0);
            layer_shell::set_margin(raw, layer_shell::EDGE_BOTTOM, 0);
            layer_shell::set_exclusive_zone(raw, -1);
            layer_shell::set_keyboard_mode(raw, layer_shell::KEYBOARD_NONE);
        }
        if let Some(monitor) = monitor {
            let geometry = monitor.geometry();
            window.set_size(LogicalSize::new(
                geometry.width() as f64,
                geometry.height() as f64,
            ))?;
        }
        return Ok(());
    }

    // X11 / non-layer-shell fallback: cover the selected monitor and let CSS
    // place the caption panel inside it.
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
        let monitor_x = position.x as f64 / scale;
        let monitor_y = position.y as f64 / scale;
        let monitor_width = size.width as f64 / scale;
        let monitor_height = size.height as f64 / scale;
        window.set_size(LogicalSize::new(monitor_width, monitor_height))?;
        let _ = window.set_position(LogicalPosition::new(monitor_x, monitor_y));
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
