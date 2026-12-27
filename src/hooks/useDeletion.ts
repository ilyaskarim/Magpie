import { useCallback, useEffect, useRef, useState } from "react";
import { deleteItems, undoDelete } from "../api";
import { commandKey } from "../platform";
import type { History } from "./useHistory";
import { rememberItems } from "./useItemMotion";

/** How long "Deleted" stays on screen; undoing works longer. */
const NOTICE_MS = 5000;

/** Deleting the selected items, and undoing that while the window is open. */
export function useDeletion(
  { takeSelected, reselect }: History,
  onActionError: (message: string | null) => void,
) {
  const [notice, setNotice] = useState<string | null>(null);
  // How many deletions can be undone.
  const undoable = useRef(0);

  useEffect(() => {
    if (!notice) return;
    const timer = window.setTimeout(() => setNotice(null), NOTICE_MS);
    return () => window.clearTimeout(timer);
  }, [notice]);

  const deleteSelected = useCallback(async () => {
    rememberItems();
    const ids = takeSelected();
    if (!ids.length) return;
    onActionError(null);
    try {
      // The backend emits `history-changed`; the list refetches (AD-2).
      const count = await deleteItems(ids);
      if (count === 0) return;
      undoable.current += 1;
      const what = count === 1 ? "Deleted" : `Deleted ${count} items`;
      setNotice(`${what}. ${commandKey("Z")} to undo.`);
    } catch (err) {
      onActionError(String(err));
    }
  }, [takeSelected, onActionError]);

  const undo = useCallback(async () => {
    onActionError(null);
    setNotice(null);
    rememberItems();
    try {
      const ids = await undoDelete();
      undoable.current = Math.max(0, undoable.current - 1);
      if (ids.length) await reselect(ids[0]);
    } catch (err) {
      onActionError(String(err));
    }
  }, [reselect, onActionError]);

  const canUndo = useCallback(() => undoable.current > 0, []);

  /** Call each time the window is shown: hiding it ended the undo. */
  const reset = useCallback(() => {
    undoable.current = 0;
    setNotice(null);
  }, []);

  return { notice, deleteSelected, undo, canUndo, reset };
}

export type Deletion = ReturnType<typeof useDeletion>;
