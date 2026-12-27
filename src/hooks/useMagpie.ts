import { useCallback, useEffect, useRef, useState } from "react";
import { onWindowShown, setPaused, startupError, type ShownView } from "../api";
import { setAnimations } from "../motion";
import { useDeletion } from "./useDeletion";
import { useHistory } from "./useHistory";
import { useKeyboard } from "./useKeyboard";
import type { LargePreviewState } from "./useLargePreview";
import { usePaste } from "./usePaste";
import { useSettings } from "./useSettings";

/**
 * Everything the panel and the list have in common. `onShown` runs each time
 * the backend shows this window. Only the panel has a `largePreview`.
 */
export function useMagpie(
  browsing: boolean,
  onShown?: (view: ShownView) => void,
  largePreview?: LargePreviewState,
) {
  // Paste, pin and pause failures, kept apart from the list's own error,
  // which every refresh clears.
  const [actionError, setActionError] = useState<string | null>(null);
  const [fatal, setFatal] = useState<string | null>(null);
  const [menuOpen, setMenuOpen] = useState(false);
  const searchRef = useRef<HTMLInputElement>(null);
  const history = useHistory(setActionError);
  const paste = usePaste(setActionError);
  const deletion = useDeletion(history, setActionError);
  const settings = useSettings();
  const paused = settings?.paused ?? false;
  const animations = settings?.animations ?? false;
  useEffect(() => setAnimations(animations), [animations]);
  useKeyboard({ history, paste, deletion, largePreview, browsing });

  const togglePaused = useCallback(() => {
    setActionError(null);
    setPaused(!paused).catch((err) => setActionError(String(err)));
  }, [paused]);

  const focusSearch = useCallback(() => searchRef.current?.focus(), []);

  useEffect(() => {
    startupError()
      .then(setFatal)
      .catch((err) => setFatal(String(err)));
  }, []);

  const { applyFilter } = history;
  const { windowShown } = paste;
  const { reset: resetDeletion } = deletion;
  useEffect(() => {
    const listening = onWindowShown((view) => {
      windowShown();
      resetDeletion();
      setActionError(null);
      setMenuOpen(false);
      // A fresh start each time: empty query, All view, first item (AD-17).
      applyFilter("", "all");
      onShown?.(view);
      searchRef.current?.focus();
    });
    return () => void listening.then((off) => off()).catch(() => {});
  }, [applyFilter, windowShown, resetDeletion, onShown]);

  return {
    history,
    paste,
    deletion,
    settings,
    paused,
    togglePaused,
    fatal,
    error: fatal ? null : (actionError ?? history.error),
    menuOpen,
    setMenuOpen,
    searchRef,
    focusSearch,
  };
}

export type Magpie = ReturnType<typeof useMagpie>;
