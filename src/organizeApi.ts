// Named lists, and renaming and editing items (AD-9). Mirrors
// src-tauri/src/shell/organize.rs. Every change emits `history-changed`.
import { invoke } from "@tauri-apps/api/core";

export interface NamedList {
  id: string;
  name: string;
}

export function getLists(): Promise<NamedList[]> {
  return invoke<NamedList[]>("lists");
}

/** Makes a list with these items in it. */
export function createList(name: string, ids: string[]): Promise<NamedList> {
  return invoke<NamedList>("create_list", { name, ids });
}

export function renameList(id: string, name: string): Promise<void> {
  return invoke("rename_list", { id, name });
}

/** Deletes the list, not its items. */
export function deleteList(id: string): Promise<void> {
  return invoke("delete_list", { id });
}

/** The ids of the lists that have all of these items. */
export function listsWith(ids: string[]): Promise<string[]> {
  return invoke<string[]>("lists_with", { ids });
}

export function setInList(list: string, ids: string[], included: boolean): Promise<void> {
  return invoke("set_in_list", { list, ids, included });
}

/**
 * Renames an item; `text` also replaces its text or, with `asNew`, becomes a
 * new item. Resolves to the id of the item to select.
 */
export function editItem(
  id: string,
  name: string,
  text: string | null,
  asNew: boolean,
): Promise<string> {
  return invoke<string>("edit_item", { id, name, text, asNew });
}
