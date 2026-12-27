//! Changing settings from commands and the tray: everything goes through
//! `SettingsService::update` (AD-10), then the rest of the app is told.

use tauri::{AppHandle, Emitter, Manager, Runtime};
use tauri_plugin_autostart::ManagerExt;

use super::error::{AppError, AppResult};
use super::hotkey::Action;
use super::state::AppState;
use super::{EVENT_SETTINGS_CHANGED, app_name, hotkey, is_isolated_dev_run, run_retention, tray};
use crate::adapters::login_item_blocked;
use crate::domain::error::CoreResult;
use crate::domain::{CoreError, Settings};
use crate::services::settings::SettingsEffects;

struct ShellEffects<'a, R: Runtime>(&'a AppHandle<R>);

impl<R: Runtime> SettingsEffects for ShellEffects<'_, R> {
    fn apply(&self, old: &Settings, new: &Settings) -> CoreResult<()> {
        let app = self.0;
        change_shortcuts(app, old, new)?;
        if old.launch_at_login != new.launch_at_login
            && let Err(e) = set_launch_at_login(app, new.launch_at_login)
        {
            if let Err(undo) = change_shortcuts(app, new, old) {
                eprintln!("{undo}");
            }
            return Err(e);
        }
        Ok(())
    }
}

/// All of them or none.
fn change_shortcuts<R: Runtime>(
    app: &AppHandle<R>,
    old: &Settings,
    new: &Settings,
) -> CoreResult<()> {
    let mut done = Vec::new();
    for action in Action::ALL {
        let (from, to) = (action.keys(old), action.keys(new));
        if from == to {
            continue;
        }
        if let Err(e) = hotkey::change(app, action, from, to) {
            for (action, from, to) in done {
                if let Err(undo) = hotkey::change(app, action, to, from) {
                    eprintln!("{undo}");
                }
            }
            return Err(e);
        }
        done.push((action, from, to));
    }
    Ok(())
}

/// Whether macOS or Windows will really open Magpie at login. `None` if that
/// is unknown.
fn opens_at_login<R: Runtime>(app: &AppHandle<R>) -> Option<bool> {
    if is_isolated_dev_run() {
        return None;
    }
    match app.autolaunch().is_enabled() {
        Ok(on) => Some(on && !login_item_blocked(&app.package_info().name)),
        Err(e) => {
            eprintln!("could not check “Open at login”: {e}");
            None
        }
    }
}

/// The user can change “Open at login” in the system's own settings; this
/// makes Magpie's setting follow.
pub fn follow_login_item<R: Runtime>(app: &AppHandle<R>) {
    let state = app.state::<AppState>();
    let (Ok(store), Some(on)) = (&state.store, opens_at_login(app)) else {
        return;
    };
    if let Err(e) = state.settings.adopt(&**store, |s| s.launch_at_login = on) {
        eprintln!("could not update “Open at login”: {e}");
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
    result.map_err(|e| CoreError::Settings(format!("Could not change “Open at login”: {e}")))?;
    if on && login_item_blocked(&app.package_info().name) {
        return Err(CoreError::Settings(format!(
            "macOS keeps {} from opening at login. Turn it on in System Settings > General > \
             Login Items.",
            app_name(app)
        )));
    }
    Ok(())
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
    let in_menu = |s: &Settings| (s.paused, s.shortcut.clone(), s.stack_shortcut.clone());
    if in_menu(&old) != in_menu(&new) {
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
