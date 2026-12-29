mod commands;
mod controller;
mod desktop;
mod hotkey;
mod overlay;
mod state;
mod tray;
mod window;

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use caption_core::{AppConfig, AppPaths, Engine, ModelStore, Store};
use crossbeam_channel::unbounded;
use tauri::Manager;
use tauri_plugin_autostart::ManagerExt;

use crate::state::{ControllerCommand, HotkeyStatus, LiveSnapshot, SharedState};

fn bundled_model_dirs(app: &tauri::AppHandle) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(path) = std::env::var("CAPTIONR_MODEL_DIR") {
        dirs.push(PathBuf::from(path));
    }
    if let Ok(resource_dir) = app.path().resource_dir() {
        dirs.push(resource_dir.join("models"));
        dirs.push(resource_dir);
    }
    if let Ok(cwd) = std::env::current_dir() {
        dirs.push(cwd.join("models"));
    }
    dirs
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg(target_os = "linux")]
    {
        // GTK derives the Wayland app_id from the program name and the X11
        // WM_CLASS class from the program class. The bundled desktop entry is
        // Captionr.desktop (matched case-sensitively by KDE on Wayland), while
        // its StartupWMClass remains captionr for X11. Keep both IDs aligned.
        gtk::glib::set_prgname(Some("Captionr"));
    }

    let arguments: Vec<String> = std::env::args().collect();
    let launched_with_toggle = arguments.iter().any(|argument| argument == "--toggle");
    let launched_with_edit = arguments
        .iter()
        .any(|argument| argument == "--edit-overlay");
    let from_autostart = arguments
        .iter()
        .any(|argument| argument == "--from-autostart");
    let (control_tx, control_rx) = unbounded::<ControllerCommand>();
    let single_control = control_tx.clone();
    let wayland = hotkey::is_wayland();

    let mut builder = tauri::Builder::default()
        .plugin(
            tauri_plugin_log::Builder::new()
                .level(log::LevelFilter::Info)
                .build(),
        )
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .arg("--from-autostart")
                .build(),
        )
        .plugin(tauri_plugin_single_instance::init(
            move |app, args, _cwd| {
                if args.iter().any(|argument| argument == "--toggle") {
                    let _ = single_control.send(ControllerCommand::Toggle);
                }
                if args.iter().any(|argument| argument == "--edit-overlay")
                    && let Some(state) = app.try_state::<Arc<SharedState>>()
                {
                    let state = state.inner().clone();
                    let app_for_edit = app.clone();
                    let _ = app.run_on_main_thread(move || {
                        overlay::begin_edit(&app_for_edit, &state);
                    });
                }
                if !args.iter().any(|argument| argument == "--toggle")
                    && !args.iter().any(|argument| argument == "--edit-overlay")
                {
                    let app_for_open = app.clone();
                    let _ = app.run_on_main_thread(move || {
                        let _ = window::open(&app_for_open);
                    });
                }
            },
        ))
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_denylist(&["overlay"])
                .build(),
        );

    if !wayland {
        builder = builder.plugin(tauri_plugin_global_shortcut::Builder::new().build());
    }

    builder
        .setup(move |app| {
            #[cfg(target_os = "linux")]
            gtk::gdk::set_program_class("captionr");

            let handle = app.handle().clone();
            let paths = AppPaths::discover()?;
            paths.ensure_directories()?;
            let config = AppConfig::load(&paths.config_file)?;
            let store = Store::open(&paths.database_file)?;
            let models = ModelStore::new(paths.models_dir.clone(), bundled_model_dirs(&handle))?;
            let engine = Engine::spawn()?;

            let backend = if wayland { "portal" } else { "x11" };
            let initial_hotkey = HotkeyStatus {
                backend: backend.into(),
                ok: false,
                message: if config.onboarding_complete {
                    "Registering shortcut…".into()
                } else {
                    "Configure the shortcut during setup.".into()
                },
                shortcut: Some(config.general.toggle_shortcut.clone()),
            };
            let shared = Arc::new(SharedState {
                paths,
                config: Mutex::new(config.clone()),
                store: Mutex::new(store),
                models: models.clone(),
                live: Mutex::new(LiveSnapshot::default()),
                control: control_tx.clone(),
                downloads: Mutex::new(HashSet::new()),
                audio: Mutex::new(None),
                portal_hotkey: Mutex::new(None),
                kde_hotkey: Mutex::new(None),
                x11_shortcut: Mutex::new(None),
                lock_watcher: Mutex::new(None),
                hotkey_status: Mutex::new(initial_hotkey),
                overlay_editing: std::sync::atomic::AtomicBool::new(false),
            });
            app.manage(shared.clone());

            let _controller =
                controller::spawn(handle.clone(), shared.clone(), engine, control_rx)?;

            #[cfg(unix)]
            {
                let signal_control = shared.control.clone();
                let _ = std::thread::Builder::new()
                    .name("captionr-signals".into())
                    .spawn(move || {
                        let Ok(mut signals) = signal_hook::iterator::Signals::new([
                            signal_hook::consts::SIGINT,
                            signal_hook::consts::SIGTERM,
                        ]) else {
                            return;
                        };
                        if signals.forever().next().is_some() {
                            let _ = signal_control.send(ControllerCommand::Quit);
                        }
                    });
            }

            let lock_control = shared.control.clone();
            match caption_platform::screen_lock::spawn_watcher(move |locked| {
                let _ = lock_control.send(ControllerCommand::Locked(locked));
            }) {
                Ok(watcher) => {
                    *shared.lock_watcher.lock().expect("lock watcher lock") = Some(watcher);
                }
                Err(error) => log::warn!("screen lock watcher unavailable: {error}"),
            }

            if let Err(error) = overlay::create(&handle, &config.overlay) {
                log::error!("could not create the caption overlay: {error}");
            }
            tray::create(&handle)?;

            if wayland
                && let Err(error) =
                    desktop::ensure_portal_desktop_entry(&handle.config().identifier)
            {
                log::warn!("portal desktop entry unavailable: {error}");
            }
            if config.onboarding_complete {
                hotkey::register(&handle, &shared, &config.general.toggle_shortcut);
            }
            if config.general.autostart
                && let Err(error) = app.autolaunch().enable()
            {
                log::warn!("could not ensure autostart: {error}");
            }

            let pack_id = config.model_pack.clone();
            let model_installed = models.is_installed(&pack_id);
            if model_installed {
                if let Some(model_paths) = models.model_paths(&pack_id) {
                    let _ = shared.control.send(ControllerCommand::WarmModel {
                        pack_id: model_paths.pack_id,
                        asr: model_paths.asr,
                        vad: model_paths.vad,
                        threads: 4,
                    });
                }
            } else {
                let shared_for_install = shared.clone();
                let app_for_install = handle.clone();
                let pack_for_install = pack_id.clone();
                std::thread::Builder::new()
                    .name("captionr-model-install".into())
                    .spawn(move || {
                        match shared_for_install
                            .models
                            .ensure_installed(&pack_for_install)
                        {
                            Ok(model_paths) => {
                                let _ =
                                    shared_for_install
                                        .control
                                        .send(ControllerCommand::WarmModel {
                                            pack_id: model_paths.pack_id,
                                            asr: model_paths.asr,
                                            vad: model_paths.vad,
                                            threads: 4,
                                        });
                            }
                            Err(error) => {
                                log::warn!("default model is not installed: {error}");
                            }
                        }
                        use tauri::Emitter;
                        let _ = app_for_install.emit("models-changed", ());
                    })?;
            }

            let should_open_main = if launched_with_toggle || from_autostart {
                !config.onboarding_complete || !model_installed
            } else {
                true
            };
            if should_open_main {
                window::open(&handle)?;
            }
            if launched_with_edit {
                overlay::begin_edit(&handle, &shared);
            }
            if launched_with_toggle && config.onboarding_complete && model_installed {
                let _ = shared.control.send(ControllerCommand::Toggle);
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == window::LABEL
                && let tauri::WindowEvent::CloseRequested { api, .. } = event
            {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_config,
            commands::get_live_state,
            commands::get_hotkey_status,
            commands::get_audio_inventory,
            commands::get_models_state,
            commands::download_model,
            commands::remove_model,
            commands::warm_active_model,
            commands::save_config,
            commands::overlay_hide,
            commands::overlay_edit_state,
            commands::start_overlay_edit,
            commands::finish_overlay_edit,
            commands::cancel_overlay_edit,
            commands::start_captions,
            commands::stop_captions,
            commands::toggle_captions,
            commands::list_sessions,
            commands::get_session,
            commands::rename_session,
            commands::delete_session,
            commands::clear_history,
            commands::export_session,
            commands::get_app_info,
            commands::copy_text,
            commands::open_url,
            commands::check_for_updates,
            commands::register_hotkey,
            commands::open_hotkey_settings,
            commands::get_monitors,
            commands::open_path,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Captionr");
}
