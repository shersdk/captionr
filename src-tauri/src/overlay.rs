//! The always-on-top caption overlay.

use std::ffi::c_void;

use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

pub const LABEL: &str = "overlay";

pub fn create(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    let window = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("overlay.html".into()))
        .title("Captionr captions")
        .inner_size(920.0, 210.0)
        .transparent(true)
        .decorations(false)
        .resizable(false)
        .focused(false)
        .focusable(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .visible(false)
        .build()?;

    configure_linux_overlay(&window)?;
    Ok(window)
}

pub fn show(app: &AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window(LABEL) {
        window.show()?;
        window.set_ignore_cursor_events(true)?;
    }
    Ok(())
}

pub fn hide(app: &AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window(LABEL) {
        window.hide()?;
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn configure_linux_overlay(window: &WebviewWindow) -> tauri::Result<()> {
    use caption_platform::layer_shell;
    use gtk::prelude::*;

    if !layer_shell::is_supported() {
        eprintln!("captionr: layer-shell is not supported; using a regular overlay window");
        return Ok(());
    }

    let gtk_window = window.gtk_window()?;
    let realized = gtk_window.is_realized();
    let raw = gtk_window.as_ptr() as *mut c_void;
    unsafe {
        layer_shell::init_for_window(raw);
        layer_shell::set_layer(raw, layer_shell::LAYER_OVERLAY);
        layer_shell::set_anchor(raw, layer_shell::EDGE_BOTTOM, true);
        layer_shell::set_anchor(raw, layer_shell::EDGE_LEFT, false);
        layer_shell::set_anchor(raw, layer_shell::EDGE_RIGHT, false);
        layer_shell::set_anchor(raw, layer_shell::EDGE_TOP, false);
        layer_shell::set_margin(raw, layer_shell::EDGE_BOTTOM, 56);
        layer_shell::set_margin(raw, layer_shell::EDGE_LEFT, 16);
        layer_shell::set_margin(raw, layer_shell::EDGE_RIGHT, 16);
        layer_shell::set_exclusive_zone(raw, -1);
        layer_shell::set_keyboard_mode(raw, layer_shell::KEYBOARD_NONE);
    }
    eprintln!("captionr: layer-shell window configured (realized-before-init={realized})");
    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn configure_linux_overlay(_window: &WebviewWindow) -> tauri::Result<()> {
    Ok(())
}
