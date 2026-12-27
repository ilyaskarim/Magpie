//! Changing settings from commands and the tray: everything goes through
//! `SettingsService::update` (AD-10), then the rest of the app is told.

use tauri::{AppHandle, Emitter, Manager, Runtime};
use tauri_plugin_autostart::ManagerExt;

use super::error::{AppError, AppResult};
use super::state::AppState;
use super::{EVENT_SETTINGS_CHANGED, hotkey, is_isolated_dev_run, run_retention, tray};
use crate::domain::error::CoreResult;
use crate::domain::{CoreError, Settings};
use crate::services::settings::SettingsEffects;

struct ShellEffects<'a, R: Runtime>(&'a AppHandle<R>);

impl<R: Runtime> SettingsEffects for ShellEffects<'_, R> {
    fn apply(&self, old: &Settings, new: &Settings) -> CoreResult<()> {
        let app = self.0;
        if old.shortcut != new.shortcut {
            hotkey::change(app, &old.shortcut, &new.shortcut)?;
        }
        if old.launch_at_login != new.launch_at_login
            && let Err(e) = set_launch_at_login(app, new.launch_at_login)
        {
            if old.shortcut != new.shortcut
                && let Err(undo) = hotkey::change(app, &new.shortcut, &old.shortcut)
            {
                eprintln!("{undo}");
            }
            return Err(e);
        }
        Ok(())
    }
}

fn set_launch_at_login<R: Runtime>(app: &AppHandle<R>, on: bool) -> CoreResult<()> {
    // A test run must not make itself start at login.
    if is_isolated_dev_run() {
        return Ok(());
    }
    let autostart = app.autolaunch();
    let result = if on {
        autostart.enable()
    } else {
        autostart.disable()
    };
    result.map_err(|e| CoreError::Settings(format!("Could not change “Open at login”: {e}")))
}

/// Changes the settings and lets every part of the app follow. Must not run
/// on the main thread.
pub fn update<R: Runtime>(
    app: &AppHandle<R>,
    change: impl FnOnce(&mut Settings),
) -> AppResult<Settings> {
    let state = app.state::<AppState>();
    let store = state
        .store
        .as_ref()
        .map_err(|e| AppError::StoreUnavailable(e.clone()))?;
    let (old, new) = state
        .settings
        .update(&**store, &ShellEffects(app), change)?;
    if old == new {
        return Ok(new);
    }
    if (old.paused, &old.shortcut) != (new.paused, &new.shortcut) {
        tray::refresh(app, &new);
    }
    if (old.max_age_days, old.max_items) != (new.max_age_days, new.max_items) {
        run_retention(app, store);
    }
    if let Err(e) = app.emit(EVENT_SETTINGS_CHANGED, ()) {
        eprintln!("could not emit {EVENT_SETTINGS_CHANGED}: {e}");
    }
    Ok(new)
}

/// Pause or resume from the tray menu, whose events arrive on the main
/// thread.
pub fn toggle_paused_soon<R: Runtime>(app: &AppHandle<R>) {
    let app = app.clone();
    std::thread::spawn(move || {
        if let Err(e) = update(&app, |s| s.paused = !s.paused) {
            eprintln!("could not pause or resume: {e}");
        }
    });
}
