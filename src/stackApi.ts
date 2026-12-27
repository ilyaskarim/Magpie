// The Paste Stack (AD-9). Mirrors src-tauri/src/shell/stack.rs.
import { invoke } from "@tauri-apps/api/core";
import type { UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import type { PasteOutcome } from "./api";

export interface StackEntry {
  label: string;
  state: "pasted" | "next" | "waiting";
}

export interface StackView {
  /** In the order they are pasted. */
  entries: StackEntry[];
  lastFirst: boolean;
  /** Without the permission Magpie cannot see that something was pasted. */
  trusted: boolean;
  /** Nothing that is copied is recorded. */
  paused: boolean;
}

export const getStack = (): Promise<StackView> => invoke<StackView>("stack");

/** Opens the stack, or closes it. */
export const toggleStack = (): Promise<void> => invoke("toggle_stack");

export const closeStack = (): Promise<void> => invoke("close_stack");

export const restartStack = (): Promise<void> => invoke("restart_stack");

export function setStackOrder(lastFirst: boolean): Promise<void> {
  return invoke("set_stack_order", { lastFirst });
}

/** Pastes everything that is left at once. */
export function pasteRestOfStack(): Promise<PasteOutcome> {
  return invoke<PasteOutcome>("paste_rest_of_stack");
}

export function onStackChanged(cb: () => void): Promise<UnlistenFn> {
  return getCurrentWebviewWindow().listen("stack-changed", () => cb());
}
