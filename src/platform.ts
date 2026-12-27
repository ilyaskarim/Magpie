/** ⌘ shortcuts on macOS, Ctrl elsewhere. */
export const IS_MAC = /Mac/i.test(navigator.userAgent);

/** "⌘P" on macOS, "Ctrl+P" elsewhere. */
export function commandKey(key: string): string {
  return IS_MAC ? `⌘${key}` : `Ctrl+${key}`;
}

/** ⌘ on macOS, Ctrl elsewhere, without the other platform's key or alt. */
export function hasCommand(e: KeyboardEvent): boolean {
  return IS_MAC ? e.metaKey && !e.ctrlKey && !e.altKey : e.ctrlKey && !e.metaKey && !e.altKey;
}
