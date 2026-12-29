//! The Paste Stack's window and what keeps it going: copies are added, and
//! each paste in another app puts the next item on the clipboard.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, Runtime, State};

use super::commands::{PasteOutcomeDto, store};
use super::error::AppResult;
use super::state::AppState;
use super::{emit_history_changed, lifecycle, placement, screens, window};
use crate::adapters::clipboard::SystemClipboard;
use crate::adapters::{
    SystemFileLocator, SystemFrontmost, SystemPaster, WATCHES_PASTE, start_paste_watch,
    stop_paste_watch,
};
use crate::domain::error::CoreResult;
use crate::domain::{Recorded, TargetApp};
use crate::ports::{Frontmost, Paster, Store};
use crate::services::capture::lock;
use crate::services::paste::{self, PasteOutcome};
use crate::services::stack::{EntryView, Stack, still_there};
use crate::services::{files, now_ms};

pub const STACK: &str = "stack";
const EVENT_STACK_CHANGED: &str = "stack-changed";

/// The app reads the clipboard only after it was sent Cmd+V, so the next
/// item has to wait.
const AFTER_PASTE: Duration = Duration::from_millis(300);
/// How long the finished stack stays on screen.
const CLOSE_AFTER: Duration = Duration::from_secs(3);
const TRUST_POLL: Duration = Duration::from_secs(1);

#[derive(Default)]
pub struct StackState {
    /// `None` while it is closed.
    stack: Mutex<Option<Stack>>,
    /// Held while the clipboard moves on to the next item.
    step: Mutex<()>,
    /// Magpie itself is pasting: that Cmd+V does not count.
    own_paste: AtomicBool,
    /// Grows with every change, so that a delayed action can tell whether it
    /// is still wanted.
    changes: AtomicU64,
    /// Grows each time the stack is opened.
    opened: AtomicU64,
    /// The app last copied from or pasted into.
    target: Mutex<Option<TargetApp>>,
}

impl StackState {
    fn is_open(&self) -> bool {
        lock(&self.stack).is_some()
    }

    fn remember_front(&self) {
        if let Some(app) = SystemFrontmost.app() {
            *lock(&self.target) = Some(app);
        }
    }

    /// Changes the stack if it is open.
    fn change(&self, change: impl FnOnce(&mut Stack)) {
        if let Some(stack) = lock(&self.stack).as_mut() {
            change(stack);
            self.changes.fetch_add(1, Ordering::SeqCst);
        }
    }
}

fn changed<R: Runtime>(app: &AppHandle<R>) {
    if let Err(e) = app.emit_to(STACK, EVENT_STACK_CHANGED, ()) {
        eprintln!("could not emit {EVENT_STACK_CHANGED}: {e}");
    }
}

/// Runs `action` with the app on a thread of its own: these wait for the
/// main thread and for other apps.
fn soon<R: Runtime>(app: &AppHandle<R>, action: impl FnOnce(&AppHandle<R>) + Send + 'static) {
    let app = app.clone();
    std::thread::spawn(move || action(&app));
}

/// Opens the stack, or closes it. For the shortcut and the menus.
pub fn toggle_soon<R: Runtime>(app: &AppHandle<R>) {
    // Read now: hiding the open window forgets it.
    let previous = lock(&app.state::<AppState>().target).clone();
    soon(app, move |app| {
        if app.state::<AppState>().stack.is_open() {
            close(app);
        } else {
            open(app, previous);
        }
    });
}

fn open<R: Runtime>(app: &AppHandle<R>, previous: Option<TargetApp>) {
    let state = app.state::<AppState>();
    if !WATCHES_PASTE || state.store.is_err() {
        return;
    }
    let own = &state.stack;
    *lock(&own.target) = previous;
    own.remember_front();
    *lock(&own.stack) = Some(Stack::default());
    own.changes.fetch_add(1, Ordering::SeqCst);
    let visit = own.opened.fetch_add(1, Ordering::SeqCst) + 1;
    let was_browsing =
        window::is_visible(app, window::LIST) || window::is_visible(app, window::PREVIEW);

    let handle = app.clone();
    let shown = app.run_on_main_thread(move || {
        window::hide(&handle);
        if lifecycle::request(&handle, STACK, Some(window::View::History)) {
            present(&handle);
        }
    });
    if let Err(e) = shown {
        eprintln!("could not show the Paste Stack: {e}");
    }
    changed(app);
    watch(app);
    if was_browsing {
        give_focus_back(app);
    }
    // The permission may be given while the stack is open; a watch started
    // before that stays silent.
    while !SystemPaster.is_trusted() {
        std::thread::sleep(TRUST_POLL);
        if !own.is_open() || own.opened.load(Ordering::SeqCst) != visit {
            return;
        }
        if SystemPaster.is_trusted() {
            watch(app);
            changed(app);
        }
    }
}

fn watch<R: Runtime>(app: &AppHandle<R>) {
    let app = app.clone();
    start_paste_watch(move || {
        if !app
            .state::<AppState>()
            .stack
            .own_paste
            .load(Ordering::SeqCst)
        {
            soon(&app, pasted);
        }
    });
}

/// Shows the window, now that it is there. On the main thread.
pub fn present<R: Runtime>(app: &AppHandle<R>) {
    let Some(w) = app.get_webview_window(STACK) else {
        return;
    };
    if let Some(screen) = screens::with_cursor(app) {
        screens::place(&w, placement::stack_area(&screen));
    }
    // Not focused: the user goes on in the app they are in.
    if let Err(e) = w.show() {
        eprintln!("could not show the Paste Stack: {e}");
    }
    // Closed again while it was loading.
    if !app.state::<AppState>().stack.is_open() {
        dismiss(app);
    }
}

fn dismiss<R: Runtime>(app: &AppHandle<R>) {
    if let Some(w) = app.get_webview_window(STACK) {
        let _ = w.hide();
    }
    lifecycle::release(app, STACK);
}

pub fn close<R: Runtime>(app: &AppHandle<R>) {
    let own = &app.state::<AppState>().stack;
    *lock(&own.stack) = None;
    own.changes.fetch_add(1, Ordering::SeqCst);
    stop_paste_watch();
    let handle = app.clone();
    if let Err(e) = app.run_on_main_thread(move || {
        // Opened again meanwhile.
        if !handle.state::<AppState>().stack.is_open() {
            dismiss(&handle);
        }
    }) {
        eprintln!("could not close the Paste Stack: {e}");
    }
}

/// Clicking in the stack's window takes the focus from the app that the user
/// pastes into.
fn give_focus_back<R: Runtime>(app: &AppHandle<R>) {
    let target = lock(&app.state::<AppState>().stack.target).clone();
    if let Some(target) = target {
        SystemPaster.activate(&target);
    }
}

/// Something was copied, on the watcher's thread.
pub fn copied<R: Runtime>(app: &AppHandle<R>, recorded: &Recorded) {
    let state = app.state::<AppState>();
    let own = &state.stack;
    let Ok(store) = &state.store else { return };
    if !own.is_open() {
        return;
    }
    own.remember_front();
    let label = match lock(store).summary(&recorded.id) {
        Ok(item) => item.name.unwrap_or(item.preview),
        Err(e) => {
            eprintln!("could not add to the Paste Stack: {e}");
            return;
        }
    };
    own.change(|s| s.push(recorded.id.clone(), label));
    let _step = lock(&own.step);
    load_next(app);
}

/// Items were deleted by their time limit: an open stack must not go on
/// showing their text.
pub fn label_deleted<R: Runtime>(app: &AppHandle<R>) {
    let state = app.state::<AppState>();
    let own = &state.stack;
    let Ok(store) = &state.store else { return };
    // One lock at a time.
    let ids = lock(&own.stack)
        .as_ref()
        .map(Stack::ids)
        .unwrap_or_default();
    let left = still_there(store, ids.clone());
    // Not through `change`, which would keep a finished stack from closing.
    let relabelled = lock(&own.stack)
        .as_mut()
        .is_some_and(|s| s.label_deleted(&ids, &left));
    if relabelled {
        changed(app);
    }
}

/// Cmd+V was pressed in another app.
fn pasted<R: Runtime>(app: &AppHandle<R>) {
    let state = app.state::<AppState>();
    let own = &state.stack;
    // Pressed again before the next item was ready: that pasted the same
    // item twice, and must not skip one.
    let Ok(_step) = own.step.try_lock() else {
        return;
    };
    own.remember_front();
    std::thread::sleep(AFTER_PASTE);
    own.change(Stack::advance);
    load_next(app);
}

/// Puts the next item on the clipboard; items that are gone are passed over.
/// The caller holds `step`.
fn load_next<R: Runtime>(app: &AppHandle<R>) {
    let own = &app.state::<AppState>().stack;
    loop {
        let next = lock(&own.stack)
            .as_ref()
            .and_then(|s| s.next().map(str::to_owned));
        let Some(id) = next else { break };
        match put_on_clipboard(app, &id) {
            Ok(()) => break,
            Err(e) => {
                eprintln!("the Paste Stack passed over an item: {e}");
                own.change(Stack::advance);
            }
        }
    }
    changed(app);
    close_when_finished(app);
}

fn put_on_clipboard<R: Runtime>(app: &AppHandle<R>, id: &str) -> CoreResult<()> {
    let state = app.state::<AppState>();
    let Ok(store) = &state.store else {
        return Ok(());
    };
    files::follow(&**store, &SystemFileLocator, id)?;
    let mut content = lock(store).get_content(id)?;
    if state.settings.snapshot().plain_text {
        content = content.into_plain();
    }
    paste::write_own(&SystemClipboard::new()?, &content, &state.own_writes)
}

fn close_when_finished<R: Runtime>(app: &AppHandle<R>) {
    let own = &app.state::<AppState>().stack;
    if !lock(&own.stack).as_ref().is_some_and(Stack::is_finished) {
        return;
    }
    let then = own.changes.load(Ordering::SeqCst);
    soon(app, move |app| {
        std::thread::sleep(CLOSE_AFTER);
        if app.state::<AppState>().stack.changes.load(Ordering::SeqCst) == then {
            close(app);
        }
    });
}

/// While this exists, Magpie's own Cmd+V does not count. Afterwards the next
/// item is put back on the clipboard.
pub struct OwnPaste<R: Runtime>(Option<AppHandle<R>>);

impl<R: Runtime> OwnPaste<R> {
    pub fn begin(app: &AppHandle<R>) -> Self {
        let own = &app.state::<AppState>().stack;
        Self(own.is_open().then(|| {
            own.own_paste.store(true, Ordering::SeqCst);
            app.clone()
        }))
    }
}

impl<R: Runtime> OwnPaste<R> {
    /// Ends it. What could only be copied has to stay on the clipboard for
    /// the user to paste.
    pub fn end(mut self, pasted: bool) {
        if !pasted && let Some(app) = self.0.take() {
            let own = &app.state::<AppState>().stack;
            own.own_paste.store(false, Ordering::SeqCst);
        }
    }
}

impl<R: Runtime> Drop for OwnPaste<R> {
    fn drop(&mut self) {
        let Some(app) = &self.0 else { return };
        soon(app, |app| {
            let own = &app.state::<AppState>().stack;
            let _step = lock(&own.step);
            std::thread::sleep(AFTER_PASTE);
            own.own_paste.store(false, Ordering::SeqCst);
            load_next(app);
        });
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StackDto {
    entries: Vec<EntryView>,
    last_first: bool,
    /// Without the permission Magpie cannot see that something was pasted.
    trusted: bool,
    /// Nothing that is copied is recorded.
    paused: bool,
}

#[tauri::command(async)]
pub fn stack(state: State<'_, AppState>) -> StackDto {
    let stack = lock(&state.stack.stack).clone().unwrap_or_default();
    StackDto {
        entries: stack.view(),
        last_first: stack.last_first(),
        trusted: SystemPaster.is_trusted(),
        paused: state.settings.snapshot().paused,
    }
}

#[tauri::command(async)]
pub fn toggle_stack(app: AppHandle) {
    toggle_soon(&app);
}

#[tauri::command(async)]
pub fn close_stack(app: AppHandle) {
    close(&app);
    give_focus_back(&app);
}

#[tauri::command(async)]
pub fn set_stack_order(app: AppHandle, state: State<'_, AppState>, last_first: bool) {
    change_order(&app, &state, |s| s.set_last_first(last_first));
}

#[tauri::command(async)]
pub fn restart_stack(app: AppHandle, state: State<'_, AppState>) {
    change_order(&app, &state, Stack::restart);
}

fn change_order(app: &AppHandle, state: &AppState, change: impl FnOnce(&mut Stack)) {
    {
        let _step = lock(&state.stack.step);
        state.stack.change(change);
        load_next(app);
    }
    give_focus_back(app);
}

/// Pastes everything that is left at once.
#[tauri::command(async)]
pub fn paste_rest_of_stack(
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<PasteOutcomeDto> {
    let own = &state.stack;
    let rest = lock(&own.stack)
        .as_ref()
        .map(Stack::rest)
        .unwrap_or_default();
    let store = store(&state)?;
    // A likely secret can have been deleted by itself meanwhile; the others
    // are still pasted.
    let rest = still_there(store, rest);
    for id in &rest {
        files::follow(&**store, &SystemFileLocator, id)?;
    }
    let own_paste = OwnPaste::begin(&app);
    let target = lock(&own.target).clone();
    let outcome = paste::paste(
        &rest,
        state.settings.snapshot().plain_text,
        target.as_ref(),
        &**store,
        &SystemClipboard::new()?,
        &SystemPaster,
        &state.own_writes,
        now_ms(),
        &|| {},
    )?;
    if outcome == PasteOutcome::Pasted {
        own.change(Stack::finish);
    }
    own_paste.end(outcome == PasteOutcome::Pasted);
    emit_history_changed(&app);
    Ok(outcome.into())
}
