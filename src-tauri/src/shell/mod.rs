//! The Tauri shell: wiring, commands, tray, window and hotkey. Nothing below
//! depends on this module.

pub mod commands;
pub mod error;
pub mod hotkey;
pub mod lifecycle;
pub mod organize;
mod placement;
mod screens;
pub mod settings;
pub mod stack;
pub mod state;
pub mod tray;
pub mod window;

use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager, Runtime};

use crate::adapters::clipboard::{SystemClipboard, SystemWatcher};
use crate::adapters::sqlite::SqliteStore;
use crate::adapters::{
    IS_MACOS, KEEPS_FILES, RECOGNIZES_TEXT, SystemFileLocator, SystemFrontmost, SystemPlayer,
    SystemTextRecognizer, SystemThumbnailer,
};
use crate::domain::error::CoreResult;
use crate::domain::sound::SoundKind;
use crate::domain::{Recorded, Settings};
use crate::services;
use crate::services::paste::OwnWrites;
use crate::services::settings::SettingsService;
use error::AppError;
use state::{AppState, SharedStore};

pub const EVENT_HISTORY_CHANGED: &str = "history-changed";
pub const EVENT_SETTINGS_CHANGED: &str = "settings-changed";
pub const EVENT_WINDOW_SHOWN: &str = "window-shown";
pub const EVENT_WINDOW_IDLE: &str = "window-idle";

/// How often old items are removed while the app runs (AD-15).
const RETENTION_INTERVAL: Duration = Duration::from_secs(60 * 60);

/// The user-facing product name, read from `tauri.conf.json` (`productName`).
pub fn app_name<R: Runtime>(app: &AppHandle<R>) -> String {
    app.config()
        .product_name
        .clone()
        .unwrap_or_else(|| app.package_info().name.clone())
}

/// Opens and migrates `<app_local_data_dir>/magpie.db` (AD-16), removes
/// orphaned image files (AD-5) and lets the UI load the others.
pub fn open_store<R: Runtime>(app: &AppHandle<R>) -> Result<SharedStore, AppError> {
    let root = data_root(app)?;
    std::fs::create_dir_all(&root)
        .map_err(|e| AppError::Startup(format!("could not create {}: {e}", root.display())))?;
    // `CoreError` already reads "History database error: …"; pass it through
    // rather than adding a second prefix.
    let store = SqliteStore::open(&root.join("magpie.db")).map_err(AppError::Core)?;
    if let Err(e) = store.sweep_orphans() {
        eprintln!("could not remove unused image files: {e}");
    }
    app.asset_protocol_scope()
        .allow_directory(root.join("images"), false)?;
    Ok(Arc::new(Mutex::new(store)))
}

/// True for a debug build started with `MAGPIE_DATA_DIR`: a test run with its
/// own history. Always false in release builds.
pub fn is_isolated_dev_run() -> bool {
    cfg!(debug_assertions) && std::env::var_os("MAGPIE_DATA_DIR").is_some()
}

/// The storage root (AD-16): `app_local_data_dir()`. Debug builds honour
/// `MAGPIE_DATA_DIR` so development and test runs never touch real history;
/// release builds ignore it.
fn data_root<R: Runtime>(app: &AppHandle<R>) -> Result<std::path::PathBuf, AppError> {
    #[cfg(debug_assertions)]
    if let Some(dir) = std::env::var_os("MAGPIE_DATA_DIR") {
        return Ok(std::path::PathBuf::from(dir));
    }
    app.path()
        .app_local_data_dir()
        .map_err(|e| AppError::Startup(format!("no local data directory: {e}")))
}

/// Tells both windows to refetch history (AD-2).
pub fn emit_history_changed<R: Runtime>(app: &AppHandle<R>) {
    if let Err(e) = app.emit(EVENT_HISTORY_CHANGED, ()) {
        eprintln!("could not emit {EVENT_HISTORY_CHANGED}: {e}");
    }
}

/// Trims history to the limits (AD-15) and tells the UI if anything went.
/// Does nothing while the user's limits are unknown.
pub fn run_retention<R: Runtime>(app: &AppHandle<R>, store: &SharedStore) {
    let Some(settings) = app.state::<AppState>().settings.for_retention() else {
        return;
    };
    match services::retention::run(&**store, &settings, services::now_ms()) {
        Ok(0) => {}
        Ok(_) => emit_history_changed(app),
        Err(e) => eprintln!("could not trim history: {e}"),
    }
}

/// Trims history every hour.
pub fn start_retention_timer<R: Runtime>(app: &AppHandle<R>, store: SharedStore) {
    let app = app.clone();
    let spawned = std::thread::Builder::new()
        .name("retention".into())
        .spawn(move || {
            loop {
                std::thread::sleep(RETENTION_INTERVAL);
                run_retention(&app, &store);
            }
        });
    if let Err(e) = spawned {
        eprintln!("could not start the hourly clean-up: {e}");
    }
}

/// Looks at the next stored item that still needs it: files first, which may
/// soon be moved or deleted, then pictures with text. Returns whether there
/// was one.
fn read_one(store: &SharedStore) -> CoreResult<bool> {
    let store = &**store;
    Ok(
        (KEEPS_FILES && services::files::keep_once(store, &SystemFileLocator, &SystemThumbnailer)?)
            || (RECOGNIZES_TEXT && services::recognition::run_once(store, &SystemTextRecognizer)?),
    )
}

/// Looks closer at stored items on a thread of its own: first those from
/// earlier, then whenever something is sent to the returned channel.
pub fn start_reader<R: Runtime>(app: &AppHandle<R>, store: SharedStore) -> Sender<()> {
    let (wake, woken) = channel();
    if !RECOGNIZES_TEXT && !KEEPS_FILES {
        return wake;
    }
    let app = app.clone();
    let spawned = std::thread::Builder::new()
        .name("item-reader".into())
        .spawn(move || {
            loop {
                loop {
                    match read_one(&store) {
                        // After each one, so that its loader goes.
                        Ok(true) => emit_history_changed(&app),
                        Ok(false) => break,
                        Err(e) => {
                            eprintln!("could not look closer at an item: {e}");
                            break;
                        }
                    }
                }
                if woken.recv().is_err() {
                    return;
                }
            }
        });
    if let Err(e) = spawned {
        eprintln!("could not start looking closer at items: {e}");
    }
    wake
}

/// Deletes likely secrets once their time is up, on a thread of its own:
/// first what became overdue while Magpie was closed. Anything sent to the
/// returned channel makes it look up the next time limit; while there is
/// none, it sleeps.
pub fn start_expiry<R: Runtime>(app: &AppHandle<R>, store: SharedStore) -> Sender<()> {
    let (wake, woken) = channel();
    let app = app.clone();
    let spawned = std::thread::Builder::new()
        .name("expiry".into())
        .spawn(move || {
            services::expiry::watch(&*store, &woken, &services::now_ms, &|| {
                emit_history_changed(&app);
                stack::label_deleted(&app);
            });
        });
    if let Err(e) = spawned {
        eprintln!("could not start deleting items by their time limit: {e}");
    }
    wake
}

/// Starts the supervised capture watcher on its own thread (AD-11, AD-18).
/// Each of `recorded` is told about every copy.
pub fn start_watcher<R: Runtime>(
    app: &AppHandle<R>,
    store: SharedStore,
    recorded: [Sender<()>; 2],
) {
    let app = app.clone();
    let spawned = std::thread::Builder::new()
        .name("capture-watcher".into())
        .spawn(move || {
            let state = app.state::<AppState>();
            let settings = || state.settings.snapshot();
            // Runs once per recorded copy, after the store lock is released.
            let notify = |copy: &Recorded| {
                services::sound::play(&SystemPlayer, &settings(), SoundKind::Copy);
                emit_history_changed(&app);
                run_retention(&app, &store);
                stack::copied(&app, copy);
                services::capture::tell_all(&recorded);
            };
            services::capture::supervise(|| {
                let reader = SystemClipboard::new()?;
                services::capture::watch(
                    &mut SystemWatcher,
                    &reader,
                    &SystemFrontmost,
                    &*store,
                    &state.own_writes,
                    &settings,
                    &services::now_ms,
                    &notify,
                )
            })
        });
    if let Err(e) = spawned {
        eprintln!("could not start the capture watcher: {e}");
    }
}

/// Loads the settings and registers the managed state, given the outcome of
/// opening the store.
pub fn manage_state<R: Runtime>(app: &AppHandle<R>, store: Result<SharedStore, AppError>) {
    let store = store.map_err(|e| {
        eprintln!("{e}");
        e.to_string()
    });
    let settings = match &store {
        Ok(store) => SettingsService::load(&**store, IS_MACOS),
        Err(_) => SettingsService::new(Settings::default(), IS_MACOS),
    };
    app.manage(AppState::new(
        store,
        Arc::new(settings),
        Arc::new(OwnWrites::default()),
        data_root(app).ok(),
    ));
}
