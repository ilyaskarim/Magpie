//! The global shortcut that toggles the preview panel.
//!
//! The plugin waits for the main thread, so apart from startup these must be
//! called from another thread, never while the main thread waits on them.

use tauri::{AppHandle, Manager, Runtime};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

use super::state::AppState;
use super::window;
use crate::adapters::IS_MACOS;
use crate::domain::error::CoreResult;
use crate::domain::{CoreError, shortcut};
use crate::services::capture::lock;

fn parse(text: &str) -> CoreResult<Shortcut> {
    text.parse().map_err(|_| {
        CoreError::Shortcut(format!(
            "{} cannot be used as a shortcut.",
            shortcut::label(text, IS_MACOS)
        ))
    })
}

/// Registers `text` unless it already is.
pub fn register<R: Runtime>(app: &AppHandle<R>, text: &str) -> CoreResult<()> {
    let parsed = parse(text)?;
    let shortcuts = app.global_shortcut();
    if shortcuts.is_registered(parsed) {
        return Ok(());
    }
    shortcuts
        .on_shortcut(parsed, |app, _shortcut, event| {
            if event.state() == ShortcutState::Pressed {
                window::toggle_preview(app);
            }
        })
        .map_err(|e| {
            let label = shortcut::label(text, IS_MACOS);
            eprintln!("could not register the shortcut {label}: {e}");
            CoreError::Shortcut(format!("{label} is already used by another app."))
        })
}

/// Why the current shortcut does not work, or `None` if it does. Tries again
/// first: the app that had taken the keys may be gone.
pub fn problem<R: Runtime>(app: &AppHandle<R>) -> Option<String> {
    let state = app.state::<AppState>();
    let recording = lock(&state.recording_shortcut);
    if *recording {
        return None;
    }
    let shortcut = state.settings.snapshot().shortcut;
    register(app, &shortcut).err().map(|e| e.to_string())
}

fn unregister<R: Runtime>(app: &AppHandle<R>, text: &str) {
    let Ok(parsed) = parse(text) else { return };
    let shortcuts = app.global_shortcut();
    if shortcuts.is_registered(parsed)
        && let Err(e) = shortcuts.unregister(parsed)
    {
        eprintln!("could not release a shortcut: {e}");
    }
}

/// Registers `new`, and only if that worked releases `old` (AD-10).
pub fn change<R: Runtime>(app: &AppHandle<R>, old: &str, new: &str) -> CoreResult<()> {
    register(app, new)?;
    // The same keys can be written in two ways.
    if parse(old).ok().map(|s| s.id()) != parse(new).ok().map(|s| s.id()) {
        unregister(app, old);
    }
    Ok(())
}

/// While a new shortcut is being recorded the current one is released, so
/// its keys reach the settings screen instead of opening the panel. Ignored
/// if the settings window has just been hidden.
pub fn start_recording<R: Runtime>(app: &AppHandle<R>) {
    let state = app.state::<AppState>();
    let mut recording = lock(&state.recording_shortcut);
    if *recording || !window::is_visible(app, window::LIST) {
        return;
    }
    *recording = true;
    unregister(app, &state.settings.snapshot().shortcut);
}

/// Puts the shortcut back after recording; does nothing otherwise.
pub fn stop_recording<R: Runtime>(app: &AppHandle<R>) -> CoreResult<()> {
    let state = app.state::<AppState>();
    let mut recording = lock(&state.recording_shortcut);
    if !*recording {
        return Ok(());
    }
    *recording = false;
    register(app, &state.settings.snapshot().shortcut)
}

/// [`stop_recording`] for the main thread, which must not wait.
pub fn stop_recording_soon<R: Runtime>(app: &AppHandle<R>) {
    let app = app.clone();
    std::thread::spawn(move || {
        if let Err(e) = stop_recording(&app) {
            eprintln!("{e}");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::shortcut::DEFAULT_SHORTCUT;

    #[test]
    fn default_shortcut_parses() {
        assert!(parse(DEFAULT_SHORTCUT).is_ok());
    }

    #[test]
    fn recorded_shortcuts_parse() {
        for s in ["Ctrl+Alt+Cmd+Shift+KeyV", "Alt+Digit1", "Super+ArrowUp"] {
            assert!(parse(s).is_ok(), "{s}");
        }
    }

    #[test]
    fn garbage_shortcut_is_a_readable_error() {
        let err = parse("Ctrl+Banana").unwrap_err().to_string();
        assert!(err.contains("Banana cannot be used"), "{err}");
    }
}
