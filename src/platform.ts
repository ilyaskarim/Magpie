/** ⌘ shortcuts on macOS, Ctrl elsewhere. */
export const IS_MAC = /Mac/i.test(navigator.userAgent);

/** "⌘P" on macOS, "Ctrl+P" elsewhere. */
export function commandKey(key: string): string {
  return IS_MAC ? `⌘${key}` : `Ctrl+${key}`;
}
