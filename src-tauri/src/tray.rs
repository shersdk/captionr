//! System tray icon and menu.

use tauri::AppHandle;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

use crate::{overlay, window};

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let start = MenuItem::with_id(app, "captions", "Start captions", true, None::<&str>)?;
    let open = MenuItem::with_id(app, "open", "Open Captionr", true, None::<&str>)?;
    let hide_overlay = MenuItem::with_id(app, "hide-overlay", "Hide overlay", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&start, &open, &hide_overlay, &separator, &quit])?;

    let mut builder = TrayIconBuilder::with_id("captionr")
        .menu(&menu)
        .tooltip("Captionr")
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "captions" => {
                let _ = overlay::show(app);
            }
            "open" => {
                let _ = window::open(app);
            }
            "hide-overlay" => {
                let _ = overlay::hide(app);
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let _ = window::open(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon);
    }
    builder.build(app)?;
    Ok(())
}
