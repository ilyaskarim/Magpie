//! Tauri commands and their DTOs (AD-9).

use std::path::Path;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};

use super::error::{AppError, AppResult};
use super::hotkey::Action;
use super::stack::OwnPaste;
use super::state::{AppState, SharedStore};
use super::{emit_history_changed, hotkey, settings, window};
use crate::adapters::clipboard::SystemClipboard;
use crate::adapters::{
    IS_MACOS, RECOGNIZES_TEXT, SystemFileLocator, SystemPaster, SystemPlayer, SystemThumbnailer,
    WATCHES_PASTE,
};
use crate::domain::file_ref::{FileState, is_video};
use crate::domain::filter::Filter;
use crate::domain::flavor::Flavor;
use crate::domain::item::file_name;
use crate::domain::settings::Secrets;
use crate::domain::sound::{SoundKind, SoundName};
use crate::domain::{ItemSummary, Settings, shortcut};
use crate::ports::{
    ClipboardWriter, FileLocator, FileStore, Paster, SoundPlayer, Store, Thumbnailer,
};
use crate::services::capture::lock;
use crate::services::files;
use crate::services::now_ms;
use crate::services::paste::{self, CopiedOnlyReason, PasteOutcome};
use crate::services::sound;

/// Upper bound on `search`'s `limit`.
pub const MAX_LIST_LIMIT: u32 = 1000;

/// File names sent with a files item; the preview shows no more.
const MAX_FILE_NAMES: usize = 3;

/// HTML sent for a preview; more would never fit.
const MAX_HTML_CHARS: usize = 100_000;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemSummaryDto {
    pub id: String,
    pub kind: &'static str,
    /// "link" or "color", for text that is nothing else.
    pub flavor: Option<&'static str>,
    /// The user's own name for it.
    pub name: Option<String>,
    pub preview: String,
    /// Absolute path of the image file, for the asset protocol.
    pub image_path: Option<String>,
    /// The first few file names of a files item.
    pub file_names: Vec<String>,
    /// How many files there are in all.
    pub file_count: usize,
    pub source_app: Option<String>,
    pub created_at: i64,
    pub last_copied_at: i64,
    pub pinned: bool,
    /// Whether the text in its picture is still to be read.
    pub processing: bool,
    /// When it is deleted by itself, if it is.
    pub expires_at: Option<i64>,
}

impl ItemSummaryDto {
    fn new(i: ItemSummary, data_root: Option<&Path>) -> Self {
        let image_path = i.image.zip(data_root).map(|(image, root)| {
            let path = root.join(image.path);
            path.to_string_lossy().into_owned()
        });
        Self {
            image_path,
            file_count: i.files.len(),
            file_names: i
                .files
                .iter()
                .take(MAX_FILE_NAMES)
                .map(|f| file_name(f).to_string())
                .collect(),
            id: i.id,
            kind: i.kind.as_str(),
            flavor: i.flavor.map(Flavor::as_str),
            name: i.name,
            preview: i.preview,
            source_app: i.source_app,
            created_at: i.created_at,
            last_copied_at: i.last_copied_at,
            pinned: i.pinned,
            processing: RECOGNIZES_TEXT && i.unread_image,
            expires_at: i.expires_at,
        }
    }
}

pub(super) fn store(state: &AppState) -> AppResult<&SharedStore> {
    state
        .store
        .as_ref()
        .map_err(|e| AppError::StoreUnavailable(e.clone()))
}

/// Items matching `query` as the user typed it (each token a prefix, all
/// required, AD-8), newest first; a missing or blank query lists by recency.
/// `filter` narrows them down, also to the Pinned view. Async so typing never blocks the
/// main thread while the watcher holds the store lock.
#[tauri::command(async)]
pub fn search(
    state: State<'_, AppState>,
    query: Option<String>,
    filter: Filter,
    limit: u32,
) -> AppResult<Vec<ItemSummaryDto>> {
    search_impl(&state, query.as_deref(), &filter, limit)
}

/// The names of the apps something was copied from, for the filter.
#[tauri::command(async)]
pub fn source_apps(state: State<'_, AppState>) -> AppResult<Vec<String>> {
    Ok(lock(store(&state)?).source_apps()?)
}

fn search_impl(
    state: &AppState,
    query: Option<&str>,
    filter: &Filter,
    limit: u32,
) -> AppResult<Vec<ItemSummaryDto>> {
    let store = store(state)?;
    let limit = limit.clamp(1, MAX_LIST_LIMIT) as usize;
    let items = lock(store).find(query, filter, limit)?;
    Ok(items
        .into_iter()
        .map(|i| ItemSummaryDto::new(i, state.data_root.as_deref()))
        .collect())
}

/// The start of an item's HTML, for its preview. The UI rebuilds it from an
/// allowlist and never injects it.
#[tauri::command(async)]
pub fn item_html(state: State<'_, AppState>, id: String) -> AppResult<Option<String>> {
    Ok(lock(store(&state)?).get_html(&id, MAX_HTML_CHARS)?)
}

/// The start of an item's whole text, for the large preview.
#[tauri::command(async)]
pub fn item_text(state: State<'_, AppState>, id: String) -> AppResult<Option<String>> {
    let text = lock(store(&state)?).get_content(&id)?.text;
    Ok(text.map(|t| t.chars().take(MAX_HTML_CHARS).collect()))
}

/// Deletes items, pinned or not. They can be brought back with
/// [`undo_delete`] until the windows are hidden.
#[tauri::command(async)]
pub fn delete_items(
    app: AppHandle,
    state: State<'_, AppState>,
    ids: Vec<String>,
) -> AppResult<usize> {
    let result = delete_items_impl(&state, &ids);
    emit_history_changed(&app);
    result
}

fn delete_items_impl(state: &AppState, ids: &[String]) -> AppResult<usize> {
    let deleted = lock(store(state)?).delete(ids)?;
    let count = deleted.len();
    if count > 0 {
        lock(&state.deleted).push(deleted);
    }
    Ok(count)
}

/// Brings back what the last [`delete_items`] deleted, then the one before.
/// Returns the ids. What has become overdue meanwhile stays deleted.
#[tauri::command(async)]
pub fn undo_delete(app: AppHandle, state: State<'_, AppState>) -> AppResult<Vec<String>> {
    let result = undo_delete_impl(&state, now_ms());
    emit_history_changed(&app);
    result
}

fn undo_delete_impl(state: &AppState, now: i64) -> AppResult<Vec<String>> {
    let mut deleted = lock(&state.deleted);
    let Some(items) = deleted.last_mut() else {
        return Ok(Vec::new());
    };
    // Not even written to the disk again.
    items.retain(|i| !i.is_overdue(now));
    lock(store(state)?).restore(items)?;
    // Only now, so that a failed undo can be tried again.
    let items = deleted.pop().unwrap_or_default();
    // A picture may have been deleted before its text was read, and an item
    // can have a time limit.
    for thread in [&state.reader, &state.expiry] {
        if let Some(wake) = thread.get() {
            let _ = wake.send(());
        }
    }
    Ok(items.into_iter().map(|i| i.id).collect())
}

/// Deletes everything that is not pinned, for good.
#[tauri::command(async)]
pub fn clear_history(app: AppHandle, state: State<'_, AppState>) -> AppResult<usize> {
    let result = clear_history_impl(&state);
    emit_history_changed(&app);
    result
}

fn clear_history_impl(state: &AppState) -> AppResult<usize> {
    let removed = lock(store(state)?).prune(i64::MAX, 0, 0)?;
    lock(&state.deleted).clear();
    Ok(removed)
}

/// What a thumbnail has to fill.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ThumbnailSize {
    Row,
    Card,
    /// The large preview.
    Full,
}

impl ThumbnailSize {
    /// In logical pixels.
    const fn points(self) -> u32 {
        match self {
            Self::Row => 64,
            Self::Card => 420,
            Self::Full => 1000,
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ThumbnailDto {
    /// A `data:` address.
    url: Option<String>,
    is_icon: bool,
    /// Why there is only a kept picture: "deleted" or "offline".
    missing: Option<&'static str>,
}

/// A picture of the file at `index` of a files item, or `None`; of a file
/// that is gone, the one kept when it was copied. The UI names
/// an item, never a path, so it can only ask for files that were copied.
#[tauri::command]
pub async fn file_thumbnail(
    app: AppHandle,
    id: String,
    index: usize,
    size: ThumbnailSize,
) -> AppResult<Option<ThumbnailDto>> {
    // On a thread for slow work, so pasting never waits for a thumbnail.
    tauri::async_runtime::spawn_blocking(move || {
        file_thumbnail_impl(
            &app.state::<AppState>(),
            &SystemThumbnailer,
            &SystemFileLocator,
            &id,
            index,
            size,
        )
    })
    .await?
}

fn file_thumbnail_impl<T: Thumbnailer, L: FileLocator>(
    state: &AppState,
    thumbnailer: &T,
    locator: &L,
    id: &str,
    index: usize,
    size: ThumbnailSize,
) -> AppResult<Option<ThumbnailDto>> {
    let store = store(state)?;
    let (picture, missing) = match files::follow(&**store, locator, id)?.get(index) {
        None => return Ok(None),
        Some(FileState::Found(path)) => {
            let made = thumbnailer.thumbnail(Path::new(path), size.points())?;
            (made, None)
        }
        Some(gone) => {
            let kept = lock(store).file_ref(id, index)?.and_then(|f| f.thumbnail);
            let offline = *gone == FileState::Offline;
            (kept, Some(if offline { "offline" } else { "deleted" }))
        }
    };
    if picture.is_none() && missing.is_none() {
        return Ok(None);
    }
    Ok(Some(ThumbnailDto {
        is_icon: picture.as_ref().is_some_and(|t| t.is_icon),
        url: picture.map(|t| format!("data:image/png;base64,{}", STANDARD.encode(t.png))),
        missing,
    }))
}

/// Where the video at `index` of a files item is, for the player in the large
/// preview; `None` if it is not a video or gone. The web view may read this
/// one file from then on, and no others next to it.
#[tauri::command]
pub async fn file_video(app: AppHandle, id: String, index: usize) -> AppResult<Option<String>> {
    tauri::async_runtime::spawn_blocking(move || {
        let video = file_video_impl(&app.state::<AppState>(), &SystemFileLocator, &id, index)?;
        if let Some(path) = &video {
            app.asset_protocol_scope().allow_file(path)?;
        }
        Ok(video)
    })
    .await?
}

fn file_video_impl<L: FileLocator>(
    state: &AppState,
    locator: &L,
    id: &str,
    index: usize,
) -> AppResult<Option<String>> {
    let mut files = files::follow(&**store(state)?, locator, id)?.into_iter();
    Ok(match files.nth(index) {
        Some(FileState::Found(path)) if is_video(&path) => Some(path),
        _ => None,
    })
}

/// Pins or unpins item `id` (CAP-6), then tells the UI to refetch (AD-2).
/// An unknown id is a readable error.
#[tauri::command(async)]
pub fn set_pinned(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    pinned: bool,
) -> AppResult<()> {
    let result = set_pinned_impl(&state, &id, pinned);
    // Emitted on failure too: a missing item means the UI's list is stale.
    emit_history_changed(&app);
    result
}

fn set_pinned_impl(state: &AppState, id: &str, pinned: bool) -> AppResult<()> {
    let store = store(state)?;
    lock(store).set_pinned(id, pinned)?;
    Ok(())
}

/// Why history is unavailable, or `None` if the database opened fine.
#[tauri::command(async)]
pub fn startup_error(state: State<'_, AppState>) -> Option<String> {
    startup_error_impl(&state)
}

fn startup_error_impl(state: &AppState) -> Option<String> {
    state.store.as_ref().err().cloned()
}

/// What happened on paste-back (AD-12). Serialised as
/// `{ "outcome": "pasted" }` or `{ "outcome": "copiedOnly", "reason": … }`.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "outcome", rename_all = "camelCase")]
pub enum PasteOutcomeDto {
    Pasted,
    CopiedOnly { reason: &'static str },
}

impl From<PasteOutcome> for PasteOutcomeDto {
    fn from(o: PasteOutcome) -> Self {
        match o {
            PasteOutcome::Pasted => Self::Pasted,
            PasteOutcome::CopiedOnly(r) => Self::CopiedOnly {
                reason: match r {
                    CopiedOnlyReason::NotTrusted => "notTrusted",
                    CopiedOnlyReason::NoTarget => "noTarget",
                    CopiedOnlyReason::TargetUnavailable => "targetUnavailable",
                    CopiedOnlyReason::PasteFailed => "pasteFailed",
                },
            },
        }
    }
}

/// Copies item `id` and, when allowed, hides the window and pastes it into
/// the app that was frontmost when the window opened (CAP-5). Without the
/// permission or a saved app the window stays open (`notTrusted`,
/// `noTarget`) so the UI can say "copied"; it then calls
/// [`return_to_previous_app`]. A missing item is an error and leaves the
/// window open. Async: it waits for the target app to come to the front,
/// which must not block the main thread.
#[tauri::command(async)]
pub fn paste_items(
    app: AppHandle,
    state: State<'_, AppState>,
    ids: Vec<String>,
    plain: bool,
) -> AppResult<PasteOutcomeDto> {
    let clipboard = SystemClipboard::new()?;
    for id in &ids {
        // Files that moved are pasted from where they are now. An item that
        // is gone is reported below.
        if let Err(e) = files::follow(&**store(&state)?, &SystemFileLocator, id) {
            eprintln!("paste: {e}");
        }
    }
    let own_paste = OwnPaste::begin(&app);
    let result = paste_items_impl(
        &state,
        &ids,
        plain,
        &clipboard,
        &SystemPaster,
        now_ms(),
        &|| window::hide(&app),
        &SystemPlayer,
    );
    own_paste.end(matches!(result, Ok(PasteOutcomeDto::Pasted)));
    // The item moved to the top, or vanished: either way the list changed
    // (AD-2).
    emit_history_changed(&app);
    result
}

#[allow(clippy::too_many_arguments)]
fn paste_items_impl<C, P>(
    state: &AppState,
    ids: &[String],
    plain: bool,
    clipboard: &C,
    paster: &P,
    now: i64,
    hide: &dyn Fn(),
    player: &dyn SoundPlayer,
) -> AppResult<PasteOutcomeDto>
where
    C: ClipboardWriter + ?Sized,
    P: Paster + ?Sized,
{
    let store = store(state)?;
    let target = lock(&state.target).clone();
    let settings = state.settings.snapshot();
    let outcome = paste::paste(
        ids,
        plain || settings.plain_text,
        target.as_ref(),
        &**store,
        clipboard,
        paster,
        &state.own_writes,
        now,
        hide,
    )?;
    sound::play(player, &settings, sound::for_paste(outcome));
    Ok(outcome.into())
}

/// After a copy-only paste: hides the window and gives focus back to the app
/// that was frontmost when it opened, if any.
#[tauri::command(async)]
pub fn return_to_previous_app(app: AppHandle, state: State<'_, AppState>) {
    return_to_previous_app_impl(&state, &SystemPaster, &|| window::hide(&app));
}

fn return_to_previous_app_impl<P: Paster + ?Sized>(state: &AppState, paster: &P, hide: &dyn Fn()) {
    // Read first: hiding clears the saved target.
    let target = lock(&state.target).clone();
    hide();
    if let Some(target) = target {
        // Best effort: if the app is gone there is nothing to return to.
        paster.activate(&target);
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccessibilityStatusDto {
    /// This platform has a paste permission (macOS Accessibility). When
    /// false the UI shows no explainer and names Ctrl+V instead of ⌘V.
    pub applies: bool,
    /// Magpie may send the synthetic paste keystroke.
    pub trusted: bool,
    /// The user has already answered the first-run explainer.
    pub asked: bool,
}

#[tauri::command(async)]
pub fn accessibility_status(state: State<'_, AppState>) -> AccessibilityStatusDto {
    accessibility_status_impl(&state, &SystemPaster)
}

fn accessibility_status_impl<P: Paster + ?Sized>(
    state: &AppState,
    paster: &P,
) -> AccessibilityStatusDto {
    AccessibilityStatusDto {
        applies: paster.trust_applies(),
        trusted: paster.is_trusted(),
        asked: state
            .permission_asked_marker()
            .is_some_and(|marker| marker.exists()),
    }
}

/// Remembers that the explainer was answered, so it is not shown again.
fn mark_asked(state: &AppState) -> AppResult<()> {
    let Some(marker) = state.permission_asked_marker() else {
        return Err(AppError::PermissionChoice(
            "no data directory is available".into(),
        ));
    };
    if let Some(dir) = marker.parent() {
        std::fs::create_dir_all(dir).map_err(|e| AppError::PermissionChoice(e.to_string()))?;
    }
    std::fs::write(&marker, b"").map_err(|e| AppError::PermissionChoice(e.to_string()))
}

fn mark_asked_or_log(state: &AppState) {
    if let Err(e) = mark_asked(state) {
        eprintln!("{e}");
    }
}

/// Shows the system Accessibility prompt (the first time only; afterwards
/// the UI opens the settings pane instead). Returns whether Magpie is
/// trusted right now (granting happens later, in System Settings).
#[tauri::command(async)]
pub fn request_accessibility(state: State<'_, AppState>) -> bool {
    let trusted = SystemPaster.request_trust();
    mark_asked_or_log(&state);
    trusted
}

/// Opens System Settings at Privacy & Security > Accessibility.
#[tauri::command(async)]
pub fn open_accessibility_settings(state: State<'_, AppState>) -> AppResult<()> {
    open_accessibility_settings_impl(&state, &SystemPaster)
}

fn open_accessibility_settings_impl<P: Paster + ?Sized>(
    state: &AppState,
    paster: &P,
) -> AppResult<()> {
    // Puts Magpie in the list if it is not there, so it can be turned on.
    paster.request_trust();
    paster.open_trust_settings()?;
    // Only once the pane actually opened.
    mark_asked_or_log(state);
    Ok(())
}

/// "Not now" on the first-run explainer.
#[tauri::command(async)]
pub fn dismiss_accessibility_prompt(state: State<'_, AppState>) -> AppResult<()> {
    mark_asked(&state)
}

/// The settings plus how to show the shortcut.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsDto {
    #[serde(flatten)]
    settings: Settings,
    shortcut_label: String,
    shortcut_menu_label: String,
    /// Why the shortcut does not work, if it does not.
    shortcut_problem: Option<String>,
    /// "Off" if there is none.
    stack_shortcut_label: String,
    stack_shortcut_menu_label: String,
    stack_shortcut_problem: Option<String>,
    /// Whether this system can have a Paste Stack.
    offers_stack: bool,
}

impl From<Settings> for SettingsDto {
    fn from(settings: Settings) -> Self {
        Self {
            shortcut_label: shortcut::label(&settings.shortcut, IS_MACOS),
            shortcut_menu_label: shortcut::menu_label(&settings.shortcut, IS_MACOS),
            shortcut_problem: None,
            stack_shortcut_label: match settings.stack_shortcut.as_str() {
                "" => "Off".into(),
                keys => shortcut::label(keys, IS_MACOS),
            },
            stack_shortcut_menu_label: match settings.stack_shortcut.as_str() {
                "" => String::new(),
                keys => shortcut::menu_label(keys, IS_MACOS),
            },
            stack_shortcut_problem: None,
            offers_stack: WATCHES_PASTE,
            settings,
        }
    }
}

/// The settings to change; missing ones stay as they are.
#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct SettingsPatch {
    shortcut: Option<String>,
    stack_shortcut: Option<String>,
    launch_at_login: Option<bool>,
    plain_text: Option<bool>,
    animations: Option<bool>,
    paused: Option<bool>,
    copy_sound: Option<SoundName>,
    paste_sound: Option<SoundName>,
    volume: Option<i64>,
    max_age_days: Option<i64>,
    max_items: Option<i64>,
    ignored_apps: Option<Vec<String>>,
    secrets: Option<Secrets>,
}

impl SettingsPatch {
    fn apply(self, s: &mut Settings) {
        fn set<T>(field: &mut T, value: Option<T>) {
            if let Some(value) = value {
                *field = value;
            }
        }
        set(&mut s.shortcut, self.shortcut);
        set(&mut s.stack_shortcut, self.stack_shortcut);
        set(&mut s.launch_at_login, self.launch_at_login);
        set(&mut s.plain_text, self.plain_text);
        set(&mut s.animations, self.animations);
        set(&mut s.paused, self.paused);
        set(&mut s.copy_sound, self.copy_sound);
        set(&mut s.paste_sound, self.paste_sound);
        set(&mut s.volume, self.volume);
        set(&mut s.max_age_days, self.max_age_days);
        set(&mut s.max_items, self.max_items);
        set(&mut s.ignored_apps, self.ignored_apps);
        set(&mut s.secrets, self.secrets);
    }
}

/// The settings as they are now, also outside Magpie. Async: the shortcut
/// may have to wait for the main thread.
#[tauri::command(async)]
pub fn get_settings(app: AppHandle, state: State<'_, AppState>) -> SettingsDto {
    settings::follow_login_item(&app);
    SettingsDto {
        shortcut_problem: hotkey::problem(&app, Action::Preview),
        stack_shortcut_problem: hotkey::problem(&app, Action::Stack),
        ..state.settings.snapshot().into()
    }
}

/// Changes some settings (AD-10). On an error nothing changed, and the
/// message says why.
#[tauri::command(async)]
pub fn update_settings(app: AppHandle, patch: SettingsPatch) -> AppResult<SettingsDto> {
    Ok(settings::update(&app, |s| patch.apply(s))?.into())
}

#[tauri::command(async)]
pub fn set_paused(app: AppHandle, paused: bool) -> AppResult<()> {
    settings::update(&app, |s| s.paused = paused)?;
    Ok(())
}

/// Tells the shell that the settings screen waits for new shortcut keys, or
/// has stopped waiting.
#[tauri::command(async)]
pub fn set_shortcut_recording(app: AppHandle, recording: bool) -> AppResult<()> {
    if recording {
        hotkey::start_recording(&app);
    } else {
        hotkey::stop_recording(&app)?;
    }
    Ok(())
}

/// Plays the current copy or paste sound, for the play buttons in settings.
#[tauri::command(async)]
pub fn play_sound(state: State<'_, AppState>, kind: SoundKind) {
    sound::play(&SystemPlayer, &state.settings.snapshot(), kind);
}

#[tauri::command(async)]
pub fn quit(app: AppHandle) {
    app.exit(0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    use crate::adapters::sqlite::SqliteStore;
    use crate::domain::error::CoreResult;
    use crate::domain::sound::wav;
    use crate::domain::{ClipboardContent, ImageRef, ItemKind, NewCapture, TargetApp, Thumbnail};
    use crate::ports::clipboard::fakes::FakeClipboard;
    use crate::ports::paster::fakes::FakePaster;
    use crate::ports::sound::fakes::FakePlayer;
    use crate::services::settings::SettingsService;

    fn state_with(
        store: Result<SharedStore, String>,
        data_root: Option<std::path::PathBuf>,
    ) -> AppState {
        let settings = SettingsService::new(Settings::default(), true);
        AppState::new(
            store,
            Arc::new(settings),
            Arc::new(Default::default()),
            data_root,
        )
    }

    fn sqlite_state(dir: &tempfile::TempDir) -> (AppState, String) {
        let mut store = SqliteStore::open(&dir.path().join("magpie.db")).unwrap();
        let id = store
            .record(&NewCapture::text("hello".into(), Some("Notes".into()), 1))
            .unwrap()
            .id;
        store
            .record(&NewCapture::text("newer".into(), None, 2))
            .unwrap();
        let state = state_with(Ok(Arc::new(Mutex::new(store))), Some(dir.path().into()));
        (state, id)
    }

    fn pinned_only() -> Filter {
        Filter {
            pinned_only: true,
            ..Filter::default()
        }
    }

    #[test]
    fn unavailable_store_reports_its_error() {
        let state = state_with(Err("disk is read-only".into()), None);
        assert_eq!(
            startup_error_impl(&state).as_deref(),
            Some("disk is read-only")
        );
        let err = search_impl(&state, None, &Filter::default(), 10)
            .unwrap_err()
            .to_string();
        assert!(err.contains("disk is read-only"), "{err}");
    }

    #[test]
    fn available_store_lists_items() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = SqliteStore::open(&dir.path().join("magpie.db")).unwrap();
        store
            .record(&NewCapture::text("hello".into(), None, 1))
            .unwrap();
        let state = state_with(Ok(Arc::new(Mutex::new(store))), None);
        assert_eq!(startup_error_impl(&state), None);
        let items = search_impl(&state, None, &Filter::default(), 10).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].preview, "hello");
    }

    #[test]
    fn delete_can_be_undone_once_and_clearing_cannot() {
        let dir = tempfile::tempdir().unwrap();
        let (state, id) = sqlite_state(&dir);
        let count = || {
            search_impl(&state, None, &Filter::default(), 10)
                .unwrap()
                .len()
        };
        assert_eq!(
            delete_items_impl(&state, std::slice::from_ref(&id)).unwrap(),
            1
        );
        assert_eq!(count(), 1);
        let (wake, woken) = std::sync::mpsc::channel();
        state.reader.set(wake).unwrap();
        undo_delete_impl(&state, 9).unwrap();
        assert!(woken.try_recv().is_ok(), "restored items are looked at");
        undo_delete_impl(&state, 9).unwrap();
        assert_eq!(count(), 2);

        set_pinned_impl(&state, &id, true).unwrap();
        delete_items_impl(&state, &["unknown".into()]).unwrap();
        assert_eq!(clear_history_impl(&state).unwrap(), 1);
        undo_delete_impl(&state, 9).unwrap();
        let left = search_impl(&state, None, &Filter::default(), 10).unwrap();
        assert_eq!(left.len(), 1, "pinned items stay");
        assert_eq!(left[0].id, id);
    }

    #[test]
    fn undo_keeps_the_time_limit_and_drops_what_is_overdue() {
        let dir = tempfile::tempdir().unwrap();
        let (state, _) = sqlite_state(&dir);
        let mut copy = NewCapture::text("Tr0ub4dor&3".into(), None, 3);
        copy.expires_at = Some(100);
        let id = lock(store(&state).unwrap()).record(&copy).unwrap().id;
        let (wake, woken) = std::sync::mpsc::channel();
        state.expiry.set(wake).unwrap();
        let delete = || delete_items_impl(&state, std::slice::from_ref(&id)).unwrap();
        let limit = || {
            let items = search_impl(&state, None, &Filter::default(), 10).unwrap();
            items.iter().find(|i| i.id == id).map(|i| i.expires_at)
        };

        delete();
        assert_eq!(undo_delete_impl(&state, 99).unwrap(), [id.as_str()]);
        assert_eq!(limit(), Some(Some(100)));
        assert!(woken.try_recv().is_ok());
        delete();
        assert!(undo_delete_impl(&state, 100).unwrap().is_empty());
        assert_eq!(limit(), None);
    }

    #[test]
    fn thumbnail_is_made_only_for_a_copied_file() {
        struct Fake;
        impl Thumbnailer for Fake {
            fn thumbnail(&self, file: &Path, points: u32) -> CoreResult<Option<Thumbnail>> {
                assert!(file.ends_with("b.mov"));
                Ok(Some(Thumbnail {
                    png: if points == 420 { "png" } else { "kept" }.into(),
                    is_icon: false,
                }))
            }
        }
        impl FileLocator for Fake {
            fn bookmark(&self, _file: &Path) -> Option<Vec<u8>> {
                None
            }
            fn resolve(&self, _bookmark: &[u8]) -> Option<std::path::PathBuf> {
                None
            }
        }
        let dir = tempfile::tempdir().unwrap();
        let (state, text) = sqlite_state(&dir);
        let movie = dir.path().join("b.mov");
        std::fs::write(&movie, "x").unwrap();
        let content = ClipboardContent {
            files: vec![movie.to_str().unwrap().into()],
            ..ClipboardContent::default()
        };
        let capture = NewCapture::from_clipboard(content, None, 3).unwrap();
        let id = lock(store(&state).unwrap()).record(&capture).unwrap().id;
        let thumbnail = |id: &str, index| {
            file_thumbnail_impl(&state, &Fake, &Fake, id, index, ThumbnailSize::Card)
        };
        let json = |found| serde_json::to_value(found).unwrap();

        let found = json(thumbnail(&id, 0).unwrap());
        assert_eq!(found["url"], "data:image/png;base64,cG5n");
        assert_eq!(found["isIcon"], false);
        assert!(found["missing"].is_null());
        for (id, index) in [(&id, 1), (&text, 0)] {
            assert!(thumbnail(id, index).unwrap().is_none());
        }
        assert!(thumbnail("gone", 0).is_err());

        let video = |id: &str, index| file_video_impl(&state, &Fake, id, index).unwrap();
        assert_eq!(video(&id, 0).as_deref(), movie.to_str());
        assert!(video(&id, 1).is_none() && video(&text, 0).is_none());

        // Once the file is deleted, the picture kept earlier is shown.
        files::keep_once(&**store(&state).unwrap(), &Fake, &Fake).unwrap();
        std::fs::remove_file(&movie).unwrap();
        let found = json(thumbnail(&id, 0).unwrap());
        assert_eq!(found["url"], "data:image/png;base64,a2VwdA==");
        assert_eq!(found["missing"], "deleted");
        assert!(video(&id, 0).is_none());
    }

    #[test]
    fn search_command_filters_and_pins() {
        let dir = tempfile::tempdir().unwrap();
        let (state, id) = sqlite_state(&dir);
        let found = search_impl(&state, Some("hel"), &Filter::default(), 10).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].id, id);
        assert_eq!(
            search_impl(&state, Some(" "), &Filter::default(), 10)
                .unwrap()
                .len(),
            2
        );
        assert!(
            search_impl(&state, None, &pinned_only(), 10)
                .unwrap()
                .is_empty()
        );

        set_pinned_impl(&state, &id, true).unwrap();
        let pinned = search_impl(&state, None, &pinned_only(), 10).unwrap();
        assert_eq!(pinned.len(), 1);
        assert!(pinned[0].pinned);
        assert!(
            search_impl(&state, Some("newer"), &pinned_only(), 10)
                .unwrap()
                .is_empty()
        );

        let err = set_pinned_impl(&state, "gone", true).unwrap_err();
        assert_eq!(err.to_string(), "This item is no longer in history");
        let err = search_impl(
            &state_with(Err("disk".into()), None),
            None,
            &Filter::default(),
            10,
        )
        .unwrap_err()
        .to_string();
        assert!(err.contains("disk"), "{err}");
    }

    #[test]
    fn dto_is_camel_case_with_lowercase_kind() {
        let item = ItemSummary {
            name: None,
            flavor: None,
            id: "x".into(),
            kind: ItemKind::Text,
            preview: "hi".into(),
            image: Some(ImageRef {
                path: "images/x.png".into(),
                width: 1,
                height: 1,
            }),
            files: ["a", "b", "c", "d"].map(|f| format!("/tmp/{f}")).into(),
            source_app: Some("Notes".into()),
            created_at: 1,
            last_copied_at: 2,
            pinned: false,
            unread_image: true,
            expires_at: Some(3),
        };
        let dto = ItemSummaryDto::new(item, Some(Path::new("/root")));
        let json = serde_json::to_value(&dto).unwrap();
        assert_eq!(json["kind"], "text");
        assert_eq!(json["sourceApp"], "Notes");
        assert_eq!(json["lastCopiedAt"], 2);
        assert_eq!(json["createdAt"], 1);
        assert_eq!(json["expiresAt"], 3);
        let picture = Path::new("/root").join("images/x.png");
        assert_eq!(json["imagePath"], picture.to_str().unwrap());
        assert_eq!(json["fileNames"], serde_json::json!(["a", "b", "c"]));
        assert_eq!(json["fileCount"], 4);
        assert_eq!(json["processing"], RECOGNIZES_TEXT);
    }

    #[test]
    fn settings_dto_and_patch_are_camel_case() {
        let json = serde_json::to_value(SettingsDto::from(Settings::default())).unwrap();
        assert_eq!(json["maxAgeDays"], 90);
        assert_eq!(json["copySound"], "Chirp");
        assert_eq!(json["secrets"], "after1Min");
        assert_eq!(
            json["shortcutLabel"],
            shortcut::label(&Settings::default().shortcut, IS_MACOS)
        );

        let patch: SettingsPatch = serde_json::from_str(
            r#"{"maxItems":10,"pasteSound":"None","animations":false,"secrets":"never"}"#,
        )
        .unwrap();
        let mut settings = Settings::default();
        patch.apply(&mut settings);
        assert_eq!(settings.max_items, 10);
        assert!(!settings.animations);
        assert_eq!(settings.secrets, Secrets::Never);
        assert_eq!(settings.paste_sound, SoundName::None);
        assert_eq!(settings.max_age_days, 90, "the rest is untouched");
        assert!(serde_json::from_str::<SettingsPatch>(r#"{"typo":1}"#).is_err());
        let kind: SoundKind = serde_json::from_str("\"paste\"").unwrap();
        assert_eq!(kind, SoundKind::Paste);
    }

    #[test]
    fn paste_item_uses_saved_target_and_moves_item_to_top() {
        let dir = tempfile::tempdir().unwrap();
        let (state, id) = sqlite_state(&dir);
        *lock(&state.target) = Some(TargetApp {
            pid: 7,
            name: Some("TextEdit".into()),
            bundle_id: Some("com.apple.TextEdit".into()),
        });
        let clip = FakeClipboard::default();
        let paster = FakePaster::granted();
        let player = FakePlayer::default();
        let out = paste_items_impl(
            &state,
            std::slice::from_ref(&id),
            false,
            &clip,
            &paster,
            50,
            &|| {},
            &player,
        )
        .unwrap();
        assert_eq!(out, PasteOutcomeDto::Pasted);
        assert_eq!(*paster.activated.borrow(), [7]);
        assert_eq!(clip.written_texts(), ["hello"]);
        let items = search_impl(&state, None, &Filter::default(), 10).unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].id, id);
        assert_eq!(items[0].source_app.as_deref(), Some("Notes"));
        assert!(state.own_writes.is_own(Some(1)));
        let paste_sound = wav(SoundName::Chirp, SoundKind::Paste, 60).unwrap();
        assert_eq!(*player.played.borrow(), [paste_sound]);
    }

    #[test]
    fn not_trusted_with_saved_target_copies_and_keeps_window_open() {
        let dir = tempfile::tempdir().unwrap();
        let (state, id) = sqlite_state(&dir);
        *lock(&state.target) = Some(TargetApp {
            pid: 7,
            name: Some("TextEdit".into()),
            bundle_id: Some("com.apple.TextEdit".into()),
        });
        let clip = FakeClipboard::default();
        let paster = FakePaster {
            activates: true,
            ..FakePaster::default()
        };
        let hidden = std::cell::Cell::new(0);
        let player = FakePlayer::default();
        let out = paste_items_impl(
            &state,
            std::slice::from_ref(&id),
            false,
            &clip,
            &paster,
            50,
            &|| hidden.set(hidden.get() + 1),
            &player,
        )
        .unwrap();
        let copy_sound = wav(SoundName::Chirp, SoundKind::Copy, 60).unwrap();
        assert_eq!(*player.played.borrow(), [copy_sound]);
        assert_eq!(
            out,
            PasteOutcomeDto::CopiedOnly {
                reason: "notTrusted"
            }
        );
        assert_eq!(clip.written_texts(), ["hello"]);
        assert_eq!(hidden.get(), 0, "window stays open for the notice");
        assert!(paster.activated.borrow().is_empty());
        assert_eq!(
            search_impl(&state, None, &Filter::default(), 1).unwrap()[0].id,
            id
        );

        // Then the UI returns focus: hide, and reactivate the saved app.
        return_to_previous_app_impl(&state, &paster, &|| hidden.set(hidden.get() + 1));
        assert_eq!(hidden.get(), 1);
        assert_eq!(*paster.activated.borrow(), [7]);
        assert_eq!(paster.pastes.get(), 0);
    }

    #[test]
    fn return_without_saved_target_only_hides() {
        let state = state_with(Err("x".into()), None);
        let paster = FakePaster::granted();
        let hidden = std::cell::Cell::new(false);
        return_to_previous_app_impl(&state, &paster, &|| hidden.set(true));
        assert!(hidden.get());
        assert!(paster.activated.borrow().is_empty());
    }

    #[test]
    fn paste_item_without_permission_is_copied_only() {
        let dir = tempfile::tempdir().unwrap();
        let (state, id) = sqlite_state(&dir);
        let out = paste_items_impl(
            &state,
            std::slice::from_ref(&id),
            false,
            &FakeClipboard::default(),
            &FakePaster::default(),
            50,
            &|| {},
            &FakePlayer::default(),
        )
        .unwrap();
        // No target was saved either; the missing target is reported first.
        assert_eq!(out, PasteOutcomeDto::CopiedOnly { reason: "noTarget" });
        let json = serde_json::to_value(PasteOutcomeDto::from(PasteOutcome::CopiedOnly(
            CopiedOnlyReason::NotTrusted,
        )))
        .unwrap();
        assert_eq!(json["outcome"], "copiedOnly");
        assert_eq!(json["reason"], "notTrusted");
        assert_eq!(
            serde_json::to_value(PasteOutcomeDto::Pasted).unwrap()["outcome"],
            "pasted"
        );
    }

    #[test]
    fn paste_of_vanished_item_is_a_readable_error() {
        let dir = tempfile::tempdir().unwrap();
        let (state, _) = sqlite_state(&dir);
        let hidden = std::cell::Cell::new(false);
        let player = FakePlayer::default();
        let err = paste_items_impl(
            &state,
            &["gone".into()],
            false,
            &FakeClipboard::default(),
            &FakePaster::granted(),
            50,
            &|| hidden.set(true),
            &player,
        )
        .unwrap_err();
        assert!(player.played.borrow().is_empty());
        assert_eq!(err.to_string(), "This item is no longer in history");
        assert!(!hidden.get());
    }

    #[test]
    fn explainer_is_asked_once() {
        let dir = tempfile::tempdir().unwrap();
        let (state, _) = sqlite_state(&dir);
        let paster = FakePaster {
            applies: true,
            ..FakePaster::default()
        };
        let s = accessibility_status_impl(&state, &paster);
        assert!(s.applies && !s.trusted && !s.asked);

        // A pane that fails to open does not count as answered.
        let failing = FakePaster {
            settings_fail: true,
            ..FakePaster::default()
        };
        let err = open_accessibility_settings_impl(&state, &failing)
            .unwrap_err()
            .to_string();
        assert!(err.contains("Paste-back error"), "{err}");
        assert!(!accessibility_status_impl(&state, &paster).asked);

        let requests = paster.trust_requests.get();
        open_accessibility_settings_impl(&state, &paster).unwrap();
        assert_eq!(paster.trust_requests.get(), requests + 1, "adds Magpie");
        assert!(accessibility_status_impl(&state, &paster).asked);

        let json = serde_json::to_value(accessibility_status_impl(&state, &FakePaster::granted()))
            .unwrap();
        assert_eq!(json["trusted"], true);
        assert_eq!(json["applies"], false);
        assert_eq!(json["asked"], true);
    }

    #[test]
    fn dismiss_without_data_dir_is_a_readable_error() {
        let state = state_with(Err("x".into()), None);
        let err = mark_asked(&state).unwrap_err().to_string();
        assert!(err.contains("Accessibility"), "{err}");
    }
}
