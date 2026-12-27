//! Windows take memory while they exist, even hidden, and more after use. So
//! only the panel is always there, since it has to open at once; once it is
//! no longer used, a fresh one takes its place. The other windows are made
//! when they are opened.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter, Manager, Runtime, WebviewWindow, WebviewWindowBuilder};

use super::state::AppState;
use super::window::{self, LIST, PREVIEW, View};
use super::{EVENT_WINDOW_IDLE, stack};
use crate::adapters::{keep_videos_inside, round_corners};
use crate::services::capture::lock;

/// Opening a window again within this time is instant.
const IDLE_AFTER: Duration = Duration::from_secs(if cfg!(debug_assertions) { 10 } else { 120 });
/// How long a window may take to go before a new one with its label is made.
const GONE_WITHIN: Duration = Duration::from_secs(5);
const GONE_POLL: Duration = Duration::from_millis(20);

/// A window that is not listed does not exist, or is about to go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Life {
    /// What to show once its page is there; `None` if it stays hidden.
    Loading(Option<View>),
    Ready {
        used: bool,
    },
}

#[derive(Debug, PartialEq, Eq)]
enum Request {
    ShowNow,
    /// It is shown when its page is ready.
    Wait,
    Build,
}

#[derive(Default)]
struct Lives {
    windows: HashMap<String, Life>,
    /// Grows each time the list or the panel is shown.
    shows: u64,
}

impl Lives {
    /// `view` is what the user wants to see; `None` only loads the window.
    fn request(&mut self, label: &str, view: Option<View>) -> Request {
        // The stack can stay open for long, next to idle windows.
        self.shows += u64::from(view.is_some() && label != stack::STACK);
        match self.windows.get_mut(label) {
            Some(Life::Ready { used }) => {
                *used |= view.is_some();
                Request::ShowNow
            }
            Some(Life::Loading(waiting)) => {
                *waiting = view.or(*waiting);
                Request::Wait
            }
            None => {
                self.windows.insert(label.into(), Life::Loading(view));
                Request::Build
            }
        }
    }

    /// Its page is there. Returns what the user is waiting to see.
    fn ready(&mut self, label: &str) -> Option<View> {
        match self.windows.get(label)? {
            Life::Loading(view) => {
                let view = *view;
                self.windows.insert(
                    label.into(),
                    Life::Ready {
                        used: view.is_some(),
                    },
                );
                view
            }
            Life::Ready { .. } => None,
        }
    }

    /// Whether the window can go now: it is there and was used.
    fn release(&mut self, label: &str) -> bool {
        let used = self.windows.get(label) == Some(&Life::Ready { used: true });
        if used {
            self.windows.remove(label);
        }
        used
    }
}

#[derive(Default)]
pub struct Lifecycle(Mutex<Lives>);

fn lives<R: Runtime, T>(app: &AppHandle<R>, act: impl FnOnce(&mut Lives) -> T) -> T {
    act(&mut lock(&app.state::<AppState>().lifecycle.0))
}

/// Whether the window can be shown right now. If not it is being made, and
/// [`window_ready`] shows it.
pub fn request<R: Runtime>(app: &AppHandle<R>, label: &str, view: Option<View>) -> bool {
    match lives(app, |l| l.request(label, view)) {
        Request::ShowNow => true,
        Request::Wait => false,
        Request::Build => {
            // Not on the main thread, where making a window can block on
            // Windows.
            let (app, label) = (app.clone(), label.to_owned());
            std::thread::spawn(move || {
                if let Err(e) = build(&app, &label) {
                    eprintln!("could not make the {label} window: {e}");
                    // The next request tries again.
                    lives(&app, |l| l.windows.remove(&label));
                }
            });
            false
        }
    }
}

fn build<R: Runtime>(app: &AppHandle<R>, label: &str) -> Result<(), String> {
    let failed = |e: tauri::Error| e.to_string();
    // The one before it may still be on its way out.
    let since = Instant::now();
    while app.get_webview_window(label).is_some() && since.elapsed() < GONE_WITHIN {
        std::thread::sleep(GONE_POLL);
    }
    let config = app.config().app.windows.iter().find(|w| w.label == label);
    let config = config.ok_or("it is not in the configuration")?;
    let made = WebviewWindowBuilder::from_config(app, config)
        .and_then(WebviewWindowBuilder::build)
        .map_err(failed)?;
    keep_videos_inside(&made);
    let corner = window::corner(label);
    app.run_on_main_thread(move || round_corners(&made, corner))
        .map_err(failed)
}

/// Lets a window go that was used, and puts a fresh panel in place of the
/// old one. On the main thread, like everything that shows windows.
pub fn release<R: Runtime>(app: &AppHandle<R>, label: &str) {
    if window::is_visible(app, label) || !lives(app, |l| l.release(label)) {
        return;
    }
    if let Some(w) = app.get_webview_window(label)
        && let Err(e) = w.destroy()
    {
        eprintln!("could not close the {label} window: {e}");
    }
    if label == PREVIEW {
        request(app, PREVIEW, None);
    }
}

/// After a while without any window, asks them whether they can go: one with
/// an unsaved edit stays.
pub fn after_hide<R: Runtime>(app: &AppHandle<R>) {
    let app = app.clone();
    let shows = lives(&app, |l| l.shows);
    std::thread::spawn(move || {
        std::thread::sleep(IDLE_AFTER);
        if lives(&app, |l| l.shows) != shows {
            return;
        }
        for label in [LIST, PREVIEW] {
            if let Err(e) = app.emit_to(label, EVENT_WINDOW_IDLE, ()) {
                eprintln!("could not emit {EVENT_WINDOW_IDLE}: {e}");
            }
        }
    });
}

fn on_main<R: Runtime>(app: &AppHandle<R>, act: impl FnOnce(&AppHandle<R>) + Send + 'static) {
    let handle = app.clone();
    if let Err(e) = app.run_on_main_thread(move || act(&handle)) {
        eprintln!("could not reach the main thread: {e}");
    }
}

/// The window's page has its content and listens to events.
#[tauri::command(async)]
pub fn window_ready(window: WebviewWindow) {
    on_main(&window.app_handle().clone(), move |app| {
        let Some(view) = lives(app, |l| l.ready(window.label())) else {
            return;
        };
        match window.label() {
            PREVIEW => window::show_preview(app),
            LIST => window::show_list(app, view),
            _ => stack::present(app),
        }
    });
}

/// The answer to `window-idle`: nothing in the window would be lost.
#[tauri::command(async)]
pub fn release_window(window: WebviewWindow) {
    on_main(&window.app_handle().clone(), move |app| {
        release(app, window.label());
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_is_made_once_and_shown_when_ready() {
        let mut l = Lives::default();
        assert_eq!(l.request(LIST, Some(View::History)), Request::Build);
        // Asked again while loading: the latest view counts.
        assert_eq!(l.request(LIST, Some(View::Settings)), Request::Wait);
        assert_eq!(l.request(LIST, None), Request::Wait);
        assert_eq!(l.ready(LIST), Some(View::Settings));
        assert_eq!(l.ready(LIST), None, "a reloaded page shows nothing");
        assert_eq!(l.request(LIST, Some(View::History)), Request::ShowNow);
    }

    #[test]
    fn the_stack_does_not_keep_other_windows() {
        let mut l = Lives::default();
        l.request(stack::STACK, Some(View::History));
        assert_eq!(l.shows, 0);
        l.ready(stack::STACK);
        assert!(l.release(stack::STACK));
    }

    #[test]
    fn only_used_windows_go() {
        let mut l = Lives::default();
        l.request(PREVIEW, None);
        assert!(!l.release(PREVIEW), "still loading");
        assert_eq!(l.ready(PREVIEW), None);
        assert!(!l.release(PREVIEW), "as good as new");
        assert_eq!(l.shows, 0);
        l.request(PREVIEW, Some(View::History));
        assert_eq!(l.shows, 1);
        assert!(l.release(PREVIEW));
        assert!(!l.release(PREVIEW));
        assert_eq!(l.request(PREVIEW, None), Request::Build);
    }
}
