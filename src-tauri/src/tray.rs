//! System tray icon and menu.

use std::sync::Arc;

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

use crate::state::{ControllerCommand, SharedState};
use crate::{overlay, window};

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let captions = MenuItem::with_id(app, "captions", "Start / stop captions", true, None::<&str>)?;
    let open = MenuItem::with_id(app, "open", "Open Captionr", true, None::<&str>)?;
    let hide_overlay = MenuItem::with_id(app, "hide-overlay", "Hide overlay", true, None::<&str>)?;
    let move_overlay = MenuItem::with_id(
        app,
        "move-overlay",
        "Move / resize overlay",
        true,
        None::<&str>,
    )?;
    let quit = MenuItem::with_id(app, "quit", "Quit Captionr", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(
        app,
        &[
            &captions,
            &open,
            &hide_overlay,
            &move_overlay,
            &separator,
            &quit,
        ],
    )?;

    let mut builder = TrayIconBuilder::with_id("captionr")
        .menu(&menu)
        .tooltip("Captionr")
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "captions" => {
                if let Some(state) = app.try_state::<Arc<SharedState>>() {
                    let _ = state.control.send(ControllerCommand::Toggle);
                }
            }
            "open" => {
                let _ = window::open(app);
            }
            "hide-overlay" => {
                let _ = overlay::hide(app);
            }
            "move-overlay" => {
                if let Some(state) = app.try_state::<Arc<SharedState>>() {
                    overlay::begin_edit(app, &state);
                }
            }
            "quit" => {
                if let Some(state) = app.try_state::<Arc<SharedState>>() {
                    let _ = state.control.send(ControllerCommand::Quit);
                } else {
                    app.exit(0);
                }
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle();
                let _ = window::open(app);
            }
        });

    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon);
    }
    builder.build(app)?;
    Ok(())
}
