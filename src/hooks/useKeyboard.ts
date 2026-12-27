import { useEffect } from "react";
import { hideWindow } from "../api";
import { IS_MAC } from "../platform";
import type { History } from "./useHistory";
import type { Paste } from "./usePaste";

interface Options {
  history: History;
  paste: Paste;
  /** False on the settings tab, where only Esc applies. */
  browsing: boolean;
}

/** The window-wide keys: move, paste, pin, switch views and close. */
export function useKeyboard({ history, paste, browsing }: Options) {
  // A window that loses focus hides; a waiting Enter must not paste then.
  const { cancelEnter } = history;
  useEffect(() => {
    window.addEventListener("blur", cancelEnter);
    return () => window.removeEventListener("blur", cancelEnter);
  }, [cancelEnter]);

  useEffect(() => {
    // The permission prompt, or a notice offering it, has buttons Tab must
    // reach.
    const hasButtons = paste.showPermission || !!paste.notice?.offerPermission;
    const { selectedId, query } = history;

    const onKey = (e: KeyboardEvent) => {
      if (e.isComposing) return;
      if (e.key === "Escape") {
        e.preventDefault();
        history.cancelEnter();
        // The notice asks for esc and then a paste by hand, so the other app
        // must be in front.
        if (paste.notice?.offerPermission) {
          paste.returnNow();
          return;
        }
        paste.cancelReturn();
        hideWindow().catch(console.error);
        return;
      }
      if (!browsing) return;
      const onButton = e.target instanceof HTMLButtonElement;
      const plain = !e.shiftKey && !e.metaKey && !e.ctrlKey && !e.altKey;

      // `code`, not `key`: the physical P key, so non-Latin layouts work.
      if (e.code === "KeyP" && (IS_MAC ? e.metaKey : e.ctrlKey)) {
        if (e.shiftKey || e.altKey || (IS_MAC ? e.ctrlKey : e.metaKey)) return;
        // Also keeps the webview's print dialog from opening.
        e.preventDefault();
        if (!e.repeat && selectedId) void history.togglePin(selectedId);
      } else if (e.key === "Tab") {
        // Buttons keep normal focus movement.
        if (onButton || e.metaKey || e.ctrlKey || e.altKey) return;
        if (hasButtons && !e.shiftKey) return;
        e.preventDefault();
        history.toggleView();
      } else if (e.key === "Enter") {
        // Let buttons handle their own Enter.
        if (onButton || !plain) return;
        e.preventDefault();
        void history.enterTarget().then((id) => {
          if (id) return paste.paste(id);
        });
      } else if (plain) {
        // Left and right move the text cursor once there is text.
        const sideways = query === "";
        if (e.key === "ArrowDown" || (sideways && e.key === "ArrowRight")) {
          e.preventDefault();
          history.move(1);
        } else if (e.key === "ArrowUp" || (sideways && e.key === "ArrowLeft")) {
          e.preventDefault();
          history.move(-1);
        }
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [history, paste, browsing]);
}
