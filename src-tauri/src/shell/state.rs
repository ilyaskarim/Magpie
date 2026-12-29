use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

use super::lifecycle::Lifecycle;
use super::stack::StackState;
use super::tray::ClickAction;
use crate::adapters::sqlite::SqliteStore;
use crate::domain::{DeletedItem, TargetApp};
use crate::services::paste::OwnWrites;
use crate::services::settings::SettingsService;

/// The store shared by the capture watcher and the commands (AD-11).
pub type SharedStore = Arc<Mutex<SqliteStore>>;

/// Marker file in the data root: the Accessibility explainer was answered.
const PERMISSION_ASKED_MARKER: &str = "accessibility-asked";

/// A window hid because it lost focus.
#[derive(Debug, Clone)]
pub struct Blur {
    pub at: Instant,
    pub was_list: bool,
    /// The paste-back target at that moment, in case the click that took the
    /// focus was on Magpie's own tray icon.
    pub target: Option<TargetApp>,
}

/// Tauri managed state. If the database could not be opened the app still
/// runs, and the UI shows `Err`'s message.
pub struct AppState {
    pub store: Result<SharedStore, String>,
    pub settings: Arc<SettingsService>,
    /// Magpie's latest own clipboard write, shared with the watcher (AD-7).
    pub own_writes: Arc<OwnWrites>,
    /// The app that was frontmost when a window was first shown (AD-12).
    pub target: Mutex<Option<TargetApp>>,
    /// Where history lives (AD-16). `None` if there is no data directory.
    pub data_root: Option<PathBuf>,
    /// What Undo brings back, one entry per deletion; forgotten once the
    /// windows are hidden.
    pub deleted: Mutex<Vec<Vec<DeletedItem>>>,
    /// The last time a window hid because it lost focus.
    pub last_blur: Mutex<Option<Blur>>,
    /// What the tray click in progress will do.
    pub tray_press: Mutex<Option<ClickAction>>,
    /// The global shortcut is released while a new one is recorded.
    pub recording_shortcut: Mutex<bool>,
    /// Has stored items looked at closer; see [`super::start_reader`].
    pub reader: OnceLock<Sender<()>>,
    /// Has the next time limit looked up; see [`super::start_expiry`].
    pub expiry: OnceLock<Sender<()>>,
    pub stack: StackState,
    pub lifecycle: Lifecycle,
}

impl AppState {
    pub fn new(
        store: Result<SharedStore, String>,
        settings: Arc<SettingsService>,
        own_writes: Arc<OwnWrites>,
        data_root: Option<PathBuf>,
    ) -> Self {
        Self {
            store,
            settings,
            own_writes,
            target: Mutex::new(None),
            data_root,
            deleted: Mutex::default(),
            last_blur: Mutex::new(None),
            tray_press: Mutex::new(None),
            recording_shortcut: Mutex::new(false),
            reader: OnceLock::new(),
            expiry: OnceLock::new(),
            stack: StackState::default(),
            lifecycle: Lifecycle::default(),
        }
    }

    /// A file whose existence means the user has answered the Accessibility
    /// explainer once.
    pub fn permission_asked_marker(&self) -> Option<PathBuf> {
        Some(self.data_root.as_ref()?.join(PERMISSION_ASKED_MARKER))
    }
}
