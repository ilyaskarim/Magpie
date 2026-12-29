//! Magpie: a local-first clipboard manager.
//!
//! Hexagonal layout (see the architecture spine): `domain` (pure), `ports`
//! (traits), `adapters` (OS, clipboard, SQLite), `services` (use cases) and
//! `shell` (Tauri). This file only wires them together.
//!
//! The product name lives in exactly one place: `productName` in
//! `tauri.conf.json`. Rust reads it through [`shell::app_name`] and the
//! frontend through `getName()` from `@tauri-apps/api/app`.

mod adapters;
mod domain;
mod ports;
mod services;
mod shell;

use tauri::Manager;

use shell::state::AppState;
use shell::{commands, hotkey, lifecycle, organize, stack, tray, window};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let mut builder = tauri::Builder::default();
    // A second launch (e.g. from Finder or the Start menu) just opens the
    // preview panel instead of starting a second listener. Debug
    // runs with an isolated MAGPIE_DATA_DIR skip this so they can run next to
    // an installed copy without handing off to it; nor do they touch the
    // launch-at-login entry.
    if !shell::is_isolated_dev_run() {
        builder = builder
            .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
                window::show_preview(app);
            }))
            .plugin(tauri_plugin_autostart::Builder::new().build());
    }
    let builder = builder
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            window::hide_window,
            window::open_window,
            lifecycle::window_ready,
            lifecycle::release_window,
            commands::search,
            commands::source_apps,
            commands::item_html,
            commands::file_thumbnail,
            commands::file_video,
            commands::get_settings,
            commands::update_settings,
            commands::set_paused,
            commands::set_shortcut_recording,
            commands::play_sound,
            commands::quit,
            commands::set_pinned,
            commands::startup_error,
            commands::paste_items,
            commands::item_text,
            commands::delete_items,
            commands::undo_delete,
            organize::lists,
            organize::create_list,
            organize::rename_list,
            organize::delete_list,
            organize::lists_with,
            organize::set_in_list,
            organize::edit_item,
            stack::stack,
            stack::toggle_stack,
            stack::close_stack,
            stack::set_stack_order,
            stack::restart_stack,
            stack::paste_rest_of_stack,
            commands::clear_history,
            window::set_preview_expanded,
            commands::return_to_previous_app,
            commands::accessibility_status,
            commands::request_accessibility,
            commands::open_accessibility_settings,
            commands::dismiss_accessibility_prompt,
        ])
        .on_window_event(window::on_window_event)
        .setup(|app| {
            // Menu-bar-only app on macOS: no Dock icon, no app switcher entry.
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            let handle = app.handle();

            // AD-18 order: open DB → migrate → orphan sweep (all inside
            // open) → load settings, which hold the limits for → retention →
            // register hotkey → start watcher. A database failure is not
            // fatal: the windows still open and show the error.
            shell::manage_state(handle, shell::open_store(handle));
            let state = app.state::<AppState>();
            let settings = state.settings.snapshot();
            if let Ok(store) = &state.store {
                shell::run_retention(handle, store);
            }
            // Loaded ahead, so that it opens at once.
            lifecycle::request(handle, window::PREVIEW, None);
            tray::create(handle, &settings)?;

            if let Err(e) = hotkey::register_all(handle, &settings) {
                // Not fatal: the tray still opens the windows. Most likely
                // another app already owns the shortcut.
                eprintln!("{e}");
            }

            if let Ok(store) = &state.store {
                shell::start_retention_timer(handle, store.clone());
                let reader = shell::start_reader(handle, store.clone());
                let expiry = shell::start_expiry(handle, store.clone());
                // Set only here.
                let _ = state.reader.set(reader.clone());
                let _ = state.expiry.set(expiry.clone());
                shell::start_watcher(handle, store.clone(), [reader, expiry]);
            }
            Ok(())
        });

    match builder.build(tauri::generate_context!()) {
        Ok(app) => app.run(|_, event| {
            // For a moment there can be no window at all. Quitting from a
            // menu comes with a code.
            if let tauri::RunEvent::ExitRequested {
                api, code: None, ..
            } = event
            {
                api.prevent_exit();
            }
        }),
        Err(e) => {
            eprintln!("fatal: could not start the application: {e}");
            std::process::exit(1);
        }
    }
}
