//! Commands for named lists, and for renaming and editing items.

use tauri::{AppHandle, State};

use super::commands::store;
use super::emit_history_changed;
use super::error::AppResult;
use super::state::AppState;
use crate::domain::organize::{NamedList, checked_name, checked_text, list_name};
use crate::ports::Organizer;
use crate::services::capture::lock;
use crate::services::now_ms;

fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

#[tauri::command(async)]
pub fn lists(state: State<'_, AppState>) -> AppResult<Vec<NamedList>> {
    Ok(lock(store(&state)?).lists()?)
}

/// Makes a list and puts `ids` in it. Both windows refetch the lists on
/// `history-changed`.
#[tauri::command(async)]
pub fn create_list(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
    ids: Vec<String>,
) -> AppResult<NamedList> {
    let list = create_list_impl(&state, &name, &ids)?;
    emit_history_changed(&app);
    Ok(list)
}

fn create_list_impl(state: &AppState, name: &str, ids: &[String]) -> AppResult<NamedList> {
    let list = NamedList {
        id: new_id(),
        name: list_name(name)?,
    };
    let mut store = lock(store(state)?);
    store.create_list(&list)?;
    store.set_in_list(&list.id, ids, true)?;
    Ok(list)
}

#[tauri::command(async)]
pub fn rename_list(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    name: String,
) -> AppResult<()> {
    lock(store(&state)?).rename_list(&id, &list_name(&name)?)?;
    emit_history_changed(&app);
    Ok(())
}

/// Deletes a list, not its items.
#[tauri::command(async)]
pub fn delete_list(app: AppHandle, state: State<'_, AppState>, id: String) -> AppResult<()> {
    lock(store(&state)?).delete_list(&id)?;
    emit_history_changed(&app);
    Ok(())
}

/// The ids of the lists that have all of these items.
#[tauri::command(async)]
pub fn lists_with(state: State<'_, AppState>, ids: Vec<String>) -> AppResult<Vec<String>> {
    Ok(lock(store(&state)?).lists_with(&ids)?)
}

#[tauri::command(async)]
pub fn set_in_list(
    app: AppHandle,
    state: State<'_, AppState>,
    list: String,
    ids: Vec<String>,
    included: bool,
) -> AppResult<()> {
    lock(store(&state)?).set_in_list(&list, &ids, included)?;
    emit_history_changed(&app);
    Ok(())
}

/// Renames an item and, with `text`, replaces its text; or, with `as_new`,
/// adds that text as a new item. Returns the id of the item to select.
#[tauri::command(async)]
pub fn edit_item(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    name: String,
    text: Option<String>,
    as_new: bool,
) -> AppResult<String> {
    let edited = edit_item_impl(&state, id, &name, text.as_deref(), as_new)?;
    emit_history_changed(&app);
    Ok(edited)
}

fn edit_item_impl(
    state: &AppState,
    id: String,
    name: &str,
    text: Option<&str>,
    as_new: bool,
) -> AppResult<String> {
    let name = checked_name(name)?;
    let name = name.as_deref();
    let text = text.map(checked_text).transpose()?;
    let mut store = lock(store(state)?);
    match text {
        None => store.rename_item(&id, name)?,
        Some(text) if as_new => {
            let new_id = new_id();
            store.add_edited(&id, &new_id, name, text, now_ms())?;
            return Ok(new_id);
        }
        Some(text) => store.edit_item(&id, name, text)?,
    }
    Ok(id)
}
