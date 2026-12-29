// The settings part of the backend (AD-9). Types mirror the Rust DTOs in
// src-tauri/src/shell/commands.rs.
import { invoke } from "@tauri-apps/api/core";

export type SoundName = "Chirp" | "Tap" | "Pop" | "None";
/** What happens to likely passwords, keys and card numbers. */
export type Secrets = "after1Min" | "after5Min" | "after10Min" | "after30Min" | "never" | "keep";
export type SoundKind = "copy" | "paste";

export interface Settings {
  /** For the backend, e.g. "CmdOrCtrl+Shift+V". */
  shortcut: string;
  /** Opens the Paste Stack; empty if it has no shortcut. */
  stackShortcut: string;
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
  /** Applies to later copies only. */
  secrets: Secrets;
}

/** Mirrors `SettingsDto`: the settings plus how to show the shortcut. */
export interface SettingsView extends Settings {
  shortcutLabel: string;
  shortcutMenuLabel: string;
  /** Why the shortcut does not work, if it does not. */
  shortcutProblem: string | null;
  /** "Off" if there is none. */
  stackShortcutLabel: string;
  stackShortcutMenuLabel: string;
  stackShortcutProblem: string | null;
  /** Whether this system can have a Paste Stack. */
  offersStack: boolean;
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
