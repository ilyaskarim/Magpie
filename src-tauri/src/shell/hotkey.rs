//! The global shortcuts: one toggles the preview panel, one the Paste Stack.
//!
//! The plugin waits for the main thread, so apart from startup these must be
//! called from another thread, never while the main thread waits on them.

use tauri::{AppHandle, Manager, Runtime};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

use super::state::AppState;
use super::{stack, window};
use crate::adapters::{IS_MACOS, WATCHES_PASTE};
use crate::domain::error::CoreResult;
use crate::domain::{CoreError, Settings, shortcut};
use crate::services::capture::lock;

/// What a shortcut opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Preview,
    Stack,
}

impl Action {
    pub const ALL: [Self; 2] = [Self::Preview, Self::Stack];

    /// Its keys; empty if it has none.
    pub fn keys(self, settings: &Settings) -> &str {
        match self {
            Self::Preview => &settings.shortcut,
            Self::Stack if WATCHES_PASTE => &settings.stack_shortcut,
            Self::Stack => "",
        }
    }
}

fn parse(text: &str) -> CoreResult<Shortcut> {
    text.parse().map_err(|_| {
        CoreError::Shortcut(format!(
            "{} cannot be used as a shortcut.",
            shortcut::label(text, IS_MACOS)
        ))
    })
}

/// Registers every shortcut. If one fails the others still work.
pub fn register_all<R: Runtime>(app: &AppHandle<R>, settings: &Settings) -> CoreResult<()> {
    let results = Action::ALL.map(|action| register(app, action.keys(settings), action));
    results.into_iter().collect()
}

/// Registers `text` for `action` unless it already is.
fn register<R: Runtime>(app: &AppHandle<R>, text: &str, action: Action) -> CoreResult<()> {
    if text.is_empty() {
        return Ok(());
    }
    let parsed = parse(text)?;
    let shortcuts = app.global_shortcut();
    if shortcuts.is_registered(parsed) {
        return Ok(());
    }
    shortcuts
        .on_shortcut(parsed, move |app, _shortcut, event| {
            if event.state() == ShortcutState::Pressed {
                match action {
                    Action::Preview => window::toggle_preview(app),
                    Action::Stack => stack::toggle_soon(app),
                }
            }
        })
        .map_err(|e| {
            let label = shortcut::label(text, IS_MACOS);
            eprintln!("could not register the shortcut {label}: {e}");
            CoreError::Shortcut(format!("{label} is already used by another app."))
        })
}

/// Why a shortcut does not work, or `None` if it does. Tries again
/// first: the app that had taken the keys may be gone.
pub fn problem<R: Runtime>(app: &AppHandle<R>, action: Action) -> Option<String> {
    let state = app.state::<AppState>();
    let recording = lock(&state.recording_shortcut);
    if *recording {
        return None;
    }
    let settings = state.settings.snapshot();
    register(app, action.keys(&settings), action)
        .err()
        .map(|e| e.to_string())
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
pub fn change<R: Runtime>(
    app: &AppHandle<R>,
    action: Action,
    old: &str,
    new: &str,
) -> CoreResult<()> {
    register(app, new, action)?;
    // The same keys can be written in two ways.
    if parse(old).ok().map(|s| s.id()) != parse(new).ok().map(|s| s.id()) {
        unregister(app, old);
    }
    Ok(())
}

/// While a new shortcut is being recorded the current ones are released, so
/// their keys reach the settings screen instead of opening the panel. Ignored
/// if the settings window has just been hidden.
pub fn start_recording<R: Runtime>(app: &AppHandle<R>) {
    let state = app.state::<AppState>();
    let mut recording = lock(&state.recording_shortcut);
    if *recording || !window::is_visible(app, window::LIST) {
        return;
    }
    *recording = true;
    let settings = state.settings.snapshot();
    for action in Action::ALL {
        unregister(app, action.keys(&settings));
    }
}

/// Puts the shortcuts back after recording; does nothing otherwise.
pub fn stop_recording<R: Runtime>(app: &AppHandle<R>) -> CoreResult<()> {
    let state = app.state::<AppState>();
    let mut recording = lock(&state.recording_shortcut);
    if !*recording {
        return Ok(());
    }
    *recording = false;
    register_all(app, &state.settings.snapshot())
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
