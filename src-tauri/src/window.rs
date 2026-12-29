//! Main application window (created lazily).

use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

pub const LABEL: &str = "main";

pub fn open(app: &AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window(LABEL) {
        window.show()?;
        window.set_focus()?;
        return Ok(());
    }

    let window = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("index.html".into()))
        .title("Captionr")
        .inner_size(1080.0, 760.0)
        .min_inner_size(860.0, 620.0)
        .visible(false)
        .build()?;
    window.show()?;
    window.set_focus()?;
    Ok(())
}
