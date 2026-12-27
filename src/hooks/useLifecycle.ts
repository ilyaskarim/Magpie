import { useEffect } from "react";
import { onWindowIdle, releaseWindow, windowReady } from "../api";

/**
 * Tells the backend when this window can be shown, and lets it go when it is
 * idle, unless `keep` says that something would be lost.
 */
export function useLifecycle(loaded: boolean, keep = false) {
  useEffect(() => {
    if (!loaded) return;
    windowReady().catch(console.error);
  }, [loaded]);

  useEffect(() => {
    if (keep) return;
    const listening = onWindowIdle(() => void releaseWindow().catch(console.error));
    return () => void listening.then((off) => off()).catch(() => {});
  }, [keep]);
}
