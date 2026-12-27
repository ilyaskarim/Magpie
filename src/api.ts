// The only module that talks to the Rust backend (AD-9). Types mirror the
// Rust DTOs in src-tauri/src/shell/commands.rs.
import { getName } from "@tauri-apps/api/app";
import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import type { UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";

export type ItemKind = "text" | "html" | "image" | "files";

export interface ItemSummary {
  id: string;
  kind: ItemKind;
  /** One-line label: text of at most 200 characters, a file name or a size. */
  preview: string;
  /** Asset-protocol address of an image item's picture. */
  imageUrl: string | null;
  /** The first few names of a files item. */
  fileNames: string[];
  /** How many files there are in all. */
  fileCount: number;
  sourceApp: string | null;
  /** Unix milliseconds UTC. */
  createdAt: number;
  /** Unix milliseconds UTC; the list is ordered by this, newest first. */
  lastCopiedAt: number;
  pinned: boolean;
}

export const DEFAULT_LIST_LIMIT = 500;

/**
 * Items matching `query` (each word a prefix, all required), newest first.
 * An empty query lists by recency. `pinnedOnly` serves the Pinned view.
 */
export async function search(
  query: string,
  pinnedOnly: boolean,
  limit = DEFAULT_LIST_LIMIT,
): Promise<ItemSummary[]> {
  type Dto = Omit<ItemSummary, "imageUrl"> & { imagePath: string | null };
  const items = await invoke<Dto[]>("search", { query, pinnedOnly, limit });
  return items.map(({ imagePath, ...item }) => ({
    ...item,
    imageUrl: imagePath && convertFileSrc(imagePath),
  }));
}

/** The start of an item's HTML. Untrusted: never inject it. */
export function itemHtml(id: string): Promise<string | null> {
  return invoke<string | null>("item_html", { id });
}

/** The start of an item's whole text; null if it has none. */
export function itemText(id: string): Promise<string | null> {
  return invoke<string | null>("item_text", { id });
}

/** What a picture has to fill; "full" is the large preview. */
export type ThumbnailSize = "row" | "card" | "full";

export interface Thumbnail {
  url: string;
  /** Only the icon of the file's type, not a picture of its contents. */
  isIcon: boolean;
}

/** A picture of one file of an item; null if there is none. */
export function fileThumbnail(
  id: string,
  index: number,
  size: ThumbnailSize,
): Promise<Thumbnail | null> {
  return invoke<Thumbnail | null>("file_thumbnail", { id, index, size });
}

/** Pins or unpins an item; the backend then emits `history-changed`. */
export function setPinned(id: string, pinned: boolean): Promise<void> {
  return invoke("set_pinned", { id, pinned });
}

/** Deletes items, pinned or not; resolves to how many. */
export function deleteItems(ids: string[]): Promise<number> {
  return invoke<number>("delete_items", { ids });
}

/**
 * Brings back the last deletion, then the one before; resolves to the ids.
 * Only until the window is hidden.
 */
export function undoDelete(): Promise<string[]> {
  return invoke<string[]>("undo_delete");
}

/** Deletes everything that is not pinned, for good; resolves to how many. */
export function clearHistory(): Promise<number> {
  return invoke<number>("clear_history");
}

/** Why history is unavailable, or null if the database opened fine. */
export function startupError(): Promise<string | null> {
  return invoke<string | null>("startup_error");
}

export type CopiedOnlyReason =
  | "notTrusted"
  | "noTarget"
  | "targetUnavailable"
  | "pasteFailed";

/** Mirrors `PasteOutcomeDto`. */
export type PasteOutcome =
  | { outcome: "pasted" }
  | { outcome: "copiedOnly"; reason: CopiedOnlyReason };

/**
 * Copies the items, hides the window and pastes them, in this order, into the
 * app that was frontmost when the window opened; `plain` leaves out the
 * formatting. Rejects with a readable message (and the window stays open) if
 * an item is gone.
 */
export function pasteItems(ids: string[], plain: boolean): Promise<PasteOutcome> {
  return invoke<PasteOutcome>("paste_items", { ids, plain });
}

export interface AccessibilityStatus {
  /** This platform has a paste permission (macOS Accessibility). */
  applies: boolean;
  /** Magpie may send the synthetic paste keystroke. */
  trusted: boolean;
  /** The first-run explainer was already answered. */
  asked: boolean;
}

export function accessibilityStatus(): Promise<AccessibilityStatus> {
  return invoke<AccessibilityStatus>("accessibility_status");
}

/** Shows the system prompt; resolves to whether Magpie is trusted now. */
export function requestAccessibility(): Promise<boolean> {
  return invoke<boolean>("request_accessibility");
}

export function openAccessibilitySettings(): Promise<void> {
  return invoke("open_accessibility_settings");
}

/**
 * After a copy-only paste: hides the window and gives focus back to the app
 * that was frontmost when it opened.
 */
export function returnToPreviousApp(): Promise<void> {
  return invoke("return_to_previous_app");
}

/** "Not now": do not show the explainer again. */
export function dismissAccessibilityPrompt(): Promise<void> {
  return invoke("dismiss_accessibility_prompt");
}

export type SoundName = "Chirp" | "Tap" | "Pop" | "None";
export type SoundKind = "copy" | "paste";

export interface Settings {
  /** For the backend, e.g. "CmdOrCtrl+Shift+V". */
  shortcut: string;
  launchAtLogin: boolean;
  /** Always paste text without its formatting. */
  plainText: boolean;
  animations: boolean;
  paused: boolean;
  copySound: SoundName;
  pasteSound: SoundName;
  /** 0 to 100. */
  volume: number;
  maxAgeDays: number;
  maxItems: number;
  ignoredApps: string[];
}

/** Mirrors `SettingsDto`: the settings plus how to show the shortcut. */
export interface SettingsView extends Settings {
  shortcutLabel: string;
  shortcutMenuLabel: string;
}

export function getSettings(): Promise<SettingsView> {
  return invoke<SettingsView>("get_settings");
}

/**
 * Changes some settings; the backend then emits `settings-changed`. Rejects
 * with a readable message, and changes nothing, if a value is not usable.
 */
export function updateSettings(patch: Partial<Settings>): Promise<SettingsView> {
  return invoke<SettingsView>("update_settings", { patch });
}

export function setPaused(paused: boolean): Promise<void> {
  return invoke("set_paused", { paused });
}

/** While recording, the current shortcut does not open the panel. */
export function setShortcutRecording(recording: boolean): Promise<void> {
  return invoke("set_shortcut_recording", { recording });
}

/** Plays the current copy or paste sound. */
export function playSound(kind: SoundKind): Promise<void> {
  return invoke("play_sound", { kind });
}

export function openWindow(target: "preview" | "settings"): Promise<void> {
  return invoke("open_window", { target });
}

/** Makes room above the panel's cards for the large preview, or removes it. */
export function setPreviewExpanded(expanded: boolean): Promise<void> {
  return invoke("set_preview_expanded", { expanded });
}

export function hideWindow(): Promise<void> {
  return invoke("hide_window");
}

export const quit = (): Promise<void> => invoke("quit");

export const appName = (): Promise<string> => getName();

/** "preview" for the wide panel, "main" for the list. */
export function windowLabel(): string {
  return getCurrentWebviewWindow().label;
}

/** Fires after every change to history; refetch on it (AD-2). */
export function onHistoryChanged(cb: () => void): Promise<UnlistenFn> {
  return getCurrentWebviewWindow().listen("history-changed", () => cb());
}

/** Fires after every change to the settings; refetch on it (AD-2). */
export function onSettingsChanged(cb: () => void): Promise<UnlistenFn> {
  return getCurrentWebviewWindow().listen("settings-changed", () => cb());
}

export type ShownView = "history" | "settings";

/** Fires whenever the backend shows this window (AD-17). */
export function onWindowShown(cb: (view: ShownView) => void): Promise<UnlistenFn> {
  return getCurrentWebviewWindow().listen<ShownView>("window-shown", (e) => cb(e.payload));
}
