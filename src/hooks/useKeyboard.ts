import { useEffect, useRef } from "react";
import { hideWindow } from "../api";
import { hasCommand, IS_MAC } from "../platform";
import type { Deletion } from "./useDeletion";
import type { History } from "./useHistory";
import type { LargePreviewState } from "./useLargePreview";
import type { Paste } from "./usePaste";

interface Options {
  history: History;
  paste: Paste;
  deletion: Deletion;
  /** Only the panel has one. */
  largePreview?: LargePreviewState;
  toggleFilters: () => void;
  nextView: () => void;
  /** Opens the choice of lists for the selected items. */
  pickLists: () => void;
  /** Opens the editor for the selected item. */
  editSelected: () => void;
  focusSearch: () => void;
  clearSearch: () => void;
  /** False in the settings and while editing, where only Esc applies. */
  browsing: boolean;
}

/** The arrow's direction, or 0 if the key does not move the selection. */
function step(key: string, sideways: boolean): number {
  if (key === "ArrowDown" || (sideways && key === "ArrowRight")) return 1;
  if (key === "ArrowUp" || (sideways && key === "ArrowLeft")) return -1;
  return 0;
}

/** The window-wide keys: move, select, paste, preview, delete, pin, close. */
export function useKeyboard(options: Options) {
  const { history, paste, deletion, largePreview, browsing } = options;
  // A window that loses focus hides; a waiting Enter must not paste then.
  const { cancelEnter } = history;
  useEffect(() => {
    window.addEventListener("blur", cancelEnter);
    return () => window.removeEventListener("blur", cancelEnter);
  }, [cancelEnter]);

  // The permission prompt, or a notice offering it, has buttons Tab must
  // reach.
  const hasButtons = paste.showPermission || !!paste.notice?.offerPermission;
  // Once there is text, these keys edit it: space, backspace, left, right.
  const typing = history.query !== "";

  /** Keys with ⌘ or Ctrl. Returns whether the key was one of them. */
  const onCommand = (e: KeyboardEvent): boolean => {
    // `code`, not `key`: the physical key, so non-Latin layouts work.
    const digit = /^(?:Digit|Numpad)([1-9])$/.exec(e.code)?.[1];
    if (digit) {
      if (e.repeat) return true;
      const plain = e.shiftKey;
      void history.settled().then((now) => {
        const item = now?.items[Number(digit) - 1];
        if (item) return paste.paste([item.id], plain);
      });
      return true;
    }
    if (e.shiftKey) return false;
    if (e.code === "KeyP") {
      // Also keeps the webview's print dialog from opening.
      if (!e.repeat) void history.togglePin(history.selectedIds);
      return true;
    }
    if (e.code === "KeyF") {
      if (!e.repeat) options.toggleFilters();
      return true;
    }
    if (e.code === "KeyL" || e.code === "KeyE") {
      if (!e.repeat) (e.code === "KeyL" ? options.pickLists : options.editSelected)();
      return true;
    }
    if (e.code === "KeyY" && largePreview) {
      if (!e.repeat) largePreview.toggle();
      return true;
    }
    // By letter: Y and Z trade places on some keyboards. Without a
    // deletion to undo, it undoes typing.
    if (e.key.toLowerCase() === "z" && deletion.canUndo()) {
      if (!e.repeat) void deletion.undo();
      return true;
    }
    if (e.key === "Backspace" && typing) {
      // Elsewhere Ctrl+Backspace removes a word, which the search box does.
      if (IS_MAC) options.clearSearch();
      return IS_MAC;
    }
    if (e.key === "Backspace" || e.key === "Delete") {
      if (!e.repeat) void deletion.deleteSelected();
      return true;
    }
    return false;
  };

  const onKey = (e: KeyboardEvent) => {
    if (e.isComposing) return;
    if (e.key === "Escape") {
      e.preventDefault();
      history.cancelEnter();
      // Leaves the filters first.
      if (e.target instanceof HTMLSelectElement) {
        options.focusSearch();
        return;
      }
      if (largePreview?.open) {
        largePreview.close();
        return;
      }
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
    if (hasCommand(e)) {
      if (onCommand(e)) e.preventDefault();
      return;
    }
    if (e.metaKey || e.ctrlKey || e.altKey) return;
    if (e.target instanceof HTMLSelectElement) return;
    // Buttons keep their own keys and normal focus movement.
    const onButton = e.target instanceof HTMLButtonElement;

    if (e.key === "Tab") {
      if (onButton || (hasButtons && !e.shiftKey)) return;
      e.preventDefault();
      options.nextView();
    } else if (e.key === "Enter") {
      if (onButton) return;
      e.preventDefault();
      const plain = e.shiftKey;
      void history.settled().then((now) => {
        if (now?.selectedIds.length) return paste.paste(now.selectedIds, plain);
      });
    } else if (e.key === " " && largePreview && !typing && !onButton) {
      e.preventDefault();
      if (!e.repeat) largePreview.toggle();
    } else if ((e.key === "Backspace" || e.key === "Delete") && !typing) {
      // Not while held down: that may have been to clear the search.
      e.preventDefault();
      if (!e.repeat) void deletion.deleteSelected();
    } else {
      const by = step(e.key, !typing);
      if (by === 0) return;
      e.preventDefault();
      history.move(by, e.shiftKey);
    }
  };

  // One listener for good: replacing it on a render that another listener of
  // the same key press caused would lose that key.
  const onKeyRef = useRef(onKey);
  onKeyRef.current = onKey;
  useEffect(() => {
    const listener = (e: KeyboardEvent) => onKeyRef.current(e);
    window.addEventListener("keydown", listener);
    return () => window.removeEventListener("keydown", listener);
  }, []);
}
