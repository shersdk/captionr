mod overlay;
mod tray;
mod window;

#[tauri::command]
fn overlay_show(app: tauri::AppHandle) -> Result<(), String> {
    overlay::show(&app).map_err(|error| error.to_string())
}

#[tauri::command]
fn overlay_hide(app: tauri::AppHandle) -> Result<(), String> {
    overlay::hide(&app).map_err(|error| error.to_string())
}

#[tauri::command]
fn open_main(app: tauri::AppHandle) -> Result<(), String> {
    window::open(&app).map_err(|error| error.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let handle = app.handle().clone();
            overlay::create(&handle)?;
            tray::create(&handle)?;

            if std::env::var_os("CAPTIONR_DEBUG_OVERLAY").is_some() {
                let _ = overlay::show(&handle);
            }
            if std::env::var_os("CAPTIONR_DEBUG_MAIN").is_some() {
                let _ = window::open(&handle);
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == window::LABEL {
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            overlay_show,
            overlay_hide,
            open_main
        ])
        .run(tauri::generate_context!())
        .expect("error while running Captionr");
}
