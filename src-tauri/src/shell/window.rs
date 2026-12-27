//! The list and the panel are created once at startup and then only shown and
//! hidden, never destroyed, so they appear instantly. Only one is visible at
//! a time.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, Runtime, Window, WindowEvent};

use super::error::AppResult;
use super::state::{AppState, Blur};
use super::{EVENT_WINDOW_SHOWN, hotkey, placement, screens, stack};
use crate::adapters::{IS_MACOS, SystemFrontmost, round_corners};
use crate::domain::TargetApp;
use crate::ports::Frontmost;
use crate::services::capture::lock;

/// The list under the tray icon, which also holds the settings.
pub const LIST: &str = "main";
/// The wide panel at the bottom of the screen.
pub const PREVIEW: &str = "preview";

/// A window opened this soon after one lost focus continues the same visit.
const SAME_VISIT: Duration = Duration::from_secs(1);

const LIST_CORNER: f64 = 12.0;
const PREVIEW_CORNER: f64 = 16.0;
const STACK_CORNER: f64 = 14.0;

/// Which part of the window to show; sent with `window-shown`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum View {
    History,
    Settings,
}

/// One-time setup of the windows, on the main thread.
pub fn prepare<R: Runtime>(app: &AppHandle<R>) {
    for (label, corner) in [
        (LIST, LIST_CORNER),
        (PREVIEW, PREVIEW_CORNER),
        (stack::STACK, STACK_CORNER),
    ] {
        if let Some(w) = app.get_webview_window(label) {
            round_corners(&w, corner);
            let _ = w.hide();
        }
    }
}

/// Opens the preview panel on the monitor with the cursor.
pub fn show_preview<R: Runtime>(app: &AppHandle<R>) {
    let area = screens::with_cursor(app).map(|s| placement::preview_area(&s, false));
    show(app, PREVIEW, LIST, area, View::History);
}

/// Opens the list at the tray icon.
pub fn show_list<R: Runtime>(app: &AppHandle<R>, view: View) {
    let area = match screens::with_tray_icon(app) {
        Some((screen, icon)) => Some(placement::list_area(&screen, Some(icon), IS_MACOS)),
        None => screens::with_cursor(app).map(|s| placement::list_area(&s, None, IS_MACOS)),
    };
    show(app, LIST, PREVIEW, area, view);
}

/// Every path that opens a window goes through here, so the UI always gets
/// `window-shown` (AD-17).
fn show<R: Runtime>(
    app: &AppHandle<R>,
    label: &str,
    other: &str,
    area: Option<placement::Area>,
    view: View,
) {
    remember_frontmost(app);
    let Some(w) = app.get_webview_window(label) else {
        eprintln!("the {label} window is missing");
        return;
    };
    if let Some(area) = area {
        screens::place(&w, area);
    }
    if let Err(e) = w.show().and_then(|()| w.set_focus()) {
        eprintln!("could not show the {label} window: {e}");
    }
    if let Err(e) = app.emit_to(label, EVENT_WINDOW_SHOWN, view) {
        eprintln!("could not emit {EVENT_WINDOW_SHOWN}: {e}");
    }
    // Last, so that one window is visible throughout and the paste-back
    // target is kept.
    if let Some(other) = app.get_webview_window(other) {
        let _ = other.hide();
    }
}

pub fn is_visible<R: Runtime, M: Manager<R>>(app: &M, label: &str) -> bool {
    app.get_webview_window(label)
        .and_then(|w| w.is_visible().ok())
        .unwrap_or(false)
}

/// Saves the paste-back target (AD-12) before Magpie takes focus.
fn remember_frontmost<R: Runtime>(app: &AppHandle<R>) {
    if let Some(state) = app.try_state::<AppState>() {
        remember(&state.target, &SystemFrontmost);
        resume_visit(&state.target, lock(&state.last_blur).as_ref());
    }
}

/// Clicking the tray icon can hide the open window first and leave Magpie
/// itself frontmost; the app being pasted into is then still the earlier one.
fn resume_visit(target: &Mutex<Option<TargetApp>>, blur: Option<&Blur>) {
    let mut target = lock(target);
    if target.is_none()
        && let Some(blur) = blur.filter(|b| b.at.elapsed() < SAME_VISIT)
    {
        *target = blur.target.clone();
    }
}

/// The rule behind [`remember_frontmost`]: a known frontmost app replaces the
/// target; when Magpie itself is frontmost or the app is unknown (`None`),
/// the target saved earlier is kept, also from one window to the other. The
/// target is cleared once neither window is visible, so it never outlives the
/// show it was saved for.
pub fn remember(target: &Mutex<Option<TargetApp>>, front: &dyn Frontmost) {
    if let Some(app) = front.app() {
        *lock(target) = Some(app);
    }
}

/// Cleans up after a window hid: with both hidden there is nothing left to
/// paste into, and a shortcut recording ends with its window.
fn after_hide<R: Runtime>(app: &AppHandle<R>) {
    if !is_visible(app, LIST) {
        hotkey::stop_recording_soon(app);
        if !is_visible(app, PREVIEW)
            && let Some(state) = app.try_state::<AppState>()
        {
            *lock(&state.target) = None;
            lock(&state.deleted).clear();
        }
    }
}

/// Hides whichever window is open.
pub fn hide<R: Runtime>(app: &AppHandle<R>) {
    for label in [LIST, PREVIEW] {
        if let Some(w) = app.get_webview_window(label) {
            let _ = w.hide();
        }
    }
    after_hide(app);
}

/// What the global shortcut does.
pub fn toggle_preview<R: Runtime>(app: &AppHandle<R>) {
    if is_visible(app, PREVIEW) {
        hide(app);
    } else {
        show_preview(app);
    }
}

pub fn on_window_event<R: Runtime>(window: &Window<R>, event: &WindowEvent) {
    // The stack stays while the user works in other apps.
    if window.label() == stack::STACK {
        if let WindowEvent::CloseRequested { api, .. } = event {
            api.prevent_close();
        }
        return;
    }
    match event {
        // Closing just hides; quitting is done from a menu.
        WindowEvent::CloseRequested { api, .. } => api.prevent_close(),
        // Behave like a popover: clicking elsewhere dismisses it.
        WindowEvent::Focused(false) => {
            // Already hidden: Magpie hid it, not a click elsewhere.
            if window.is_visible().unwrap_or(false)
                && let Some(state) = window.try_state::<AppState>()
            {
                let blur = Blur {
                    at: Instant::now(),
                    was_list: window.label() == LIST,
                    target: lock(&state.target).clone(),
                };
                *lock(&state.last_blur) = Some(blur);
            }
        }
        _ => return,
    }
    let _ = window.hide();
    after_hide(window.app_handle());
}

#[tauri::command(async)]
pub fn hide_window(app: AppHandle) {
    hide(&app);
}

/// Makes room above the cards for the large preview, or takes it away.
#[tauri::command(async)]
pub fn set_preview_expanded(app: AppHandle, expanded: bool) -> AppResult<()> {
    let handle = app.clone();
    app.run_on_main_thread(move || {
        if let Some(w) = handle.get_webview_window(PREVIEW)
            && let Some(screen) = screens::of_window(&w)
        {
            screens::place(&w, placement::preview_area(&screen, expanded));
        }
    })?;
    Ok(())
}

/// What the UI can ask to open.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OpenTarget {
    Preview,
    Settings,
}

#[tauri::command(async)]
pub fn open_window(app: AppHandle, target: OpenTarget) -> AppResult<()> {
    // Showing and hiding in one go, without other events in between.
    let handle = app.clone();
    app.run_on_main_thread(move || match target {
        OpenTarget::Preview => show_preview(&handle),
        OpenTarget::Settings => show_list(&handle, View::Settings),
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::frontmost::fakes::FakeFrontmost;

    #[test]
    fn known_frontmost_app_is_stored() {
        let target = Mutex::new(None);
        remember(&target, &FakeFrontmost(Some("TextEdit".into())));
        let saved = lock(&target).clone().unwrap();
        assert_eq!(saved.name.as_deref(), Some("TextEdit"));
        assert_eq!(saved.pid, 42);
    }

    #[test]
    fn magpie_or_unknown_frontmost_keeps_the_saved_target() {
        // `FakeFrontmost(None)` stands for "Magpie itself is frontmost" and
        // "unknown": the adapter returns `None` for both.
        let target = Mutex::new(None);
        remember(&target, &FakeFrontmost(Some("TextEdit".into())));
        remember(&target, &FakeFrontmost(None));
        assert_eq!(
            lock(&target).as_ref().and_then(|t| t.name.as_deref()),
            Some("TextEdit")
        );

        let empty = Mutex::new(None);
        remember(&empty, &FakeFrontmost(None));
        assert!(lock(&empty).is_none());
    }

    #[test]
    fn target_survives_a_tray_click_that_hid_the_window() {
        let saved = FakeFrontmost(Some("TextEdit".into())).app();
        let blur = Blur {
            at: Instant::now(),
            was_list: false,
            target: saved.clone(),
        };
        let target = Mutex::new(None);
        resume_visit(&target, Some(&blur));
        assert_eq!(*lock(&target), saved);

        // An app found in front wins, and an old blur does not count.
        let other = FakeFrontmost(Some("Notes".into())).app();
        let target = Mutex::new(other.clone());
        resume_visit(&target, Some(&blur));
        assert_eq!(*lock(&target), other);
        if let Some(at) = Instant::now().checked_sub(SAME_VISIT * 2) {
            let target = Mutex::new(None);
            resume_visit(&target, Some(&Blur { at, ..blur }));
            assert!(lock(&target).is_none());
        }
    }

    #[test]
    fn names_shared_with_the_ui() {
        let view = |v: View| serde_json::to_value(v).unwrap();
        assert_eq!(view(View::History), "history");
        assert_eq!(view(View::Settings), "settings");
        let target = |s: &str| serde_json::from_str::<OpenTarget>(s);
        assert!(matches!(target("\"preview\""), Ok(OpenTarget::Preview)));
        assert!(matches!(target("\"settings\""), Ok(OpenTarget::Settings)));
    }
}
