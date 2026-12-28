import { useCallback, useEffect, useRef, useState } from "react";
import { onWindowShown, startupError, type ItemSummary, type ShownView } from "../api";
import { setPaused } from "../settingsApi";
import { NO_FILTERS } from "../filters";
import { setAnimations } from "../motion";
import { useDeletion } from "./useDeletion";
import { useHistory } from "./useHistory";
import { useKeyboard } from "./useKeyboard";
import type { LargePreviewState } from "./useLargePreview";
import { useLifecycle } from "./useLifecycle";
import { useLists } from "./useLists";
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
  const [filtersOpen, setFiltersOpen] = useState(false);
  const searchRef = useRef<HTMLInputElement>(null);
  const history = useHistory(setActionError);
  const paste = usePaste(setActionError);
  const deletion = useDeletion(history, setActionError);
  const settings = useSettings();
  const paused = settings?.paused ?? false;
  const animations = settings?.animations ?? false;
  useEffect(() => setAnimations(animations), [animations]);
  const { lists, nextView } = useLists(history);
  // The items whose lists are being chosen, and the item being edited.
  const [picking, setPicking] = useState<string[] | null>(null);
  const [editing, setEditing] = useState<ItemSummary | null>(null);
  // Counts how often the window was shown.
  const [visits, setVisits] = useState(0);

  const togglePaused = useCallback(() => {
    setActionError(null);
    setPaused(!paused).catch((err) => setActionError(String(err)));
  }, [paused]);

  const focusSearch = useCallback(() => searchRef.current?.focus(), []);
  const clearSearch = useCallback(() => {
    searchRef.current?.focus();
    searchRef.current?.select();
    // Unlike setting the value, this can be undone with ⌘Z.
    document.execCommand("delete");
  }, []);

  const { applyFilter, setFilters } = history;
  const toggleFilters = useCallback(() => {
    if (filtersOpen) {
      setFilters(NO_FILTERS);
      focusSearch();
    }
    setFiltersOpen(!filtersOpen);
  }, [filtersOpen, setFilters, focusSearch]);
  const closePicker = useCallback(() => {
    setPicking(null);
    focusSearch();
  }, [focusSearch]);
  // Once the search box can take the focus again.
  const closeEditor = useCallback(() => {
    setEditing(null);
    window.setTimeout(focusSearch);
  }, [focusSearch]);

  useKeyboard({
    history,
    paste,
    deletion,
    largePreview,
    toggleFilters,
    nextView,
    pickLists: () => history.selectedIds.length && setPicking(history.selectedIds),
    editSelected: () => {
      if (history.selectedIds.length > 1) return;
      setEditing(history.items.find((i) => i.id === history.selectedId) ?? null);
    },
    focusSearch,
    clearSearch,
    browsing: browsing && !editing,
  });

  useEffect(() => {
    startupError()
      .then(setFatal)
      .catch((err) => setFatal(String(err)));
  }, []);

  const { windowShown } = paste;
  const { reset: resetDeletion } = deletion;
  useEffect(() => {
    const listening = onWindowShown((view) => {
      windowShown();
      resetDeletion();
      setActionError(null);
      setMenuOpen(false);
      setFiltersOpen(false);
      setPicking(null);
      setVisits((n) => n + 1);
      // A fresh start each time: empty query, All view, first item (AD-17).
      applyFilter("", "all", NO_FILTERS);
      onShown?.(view);
      searchRef.current?.focus();
    });
    return () => void listening.then((off) => off()).catch(() => {});
  }, [applyFilter, windowShown, resetDeletion, onShown]);
  // After the listener above, so that it does not miss being shown.
  useLifecycle(history.loaded, editing !== null);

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
    filtersOpen,
    toggleFilters,
    lists,
    picking,
    setPicking,
    closePicker,
    editing,
    setEditing,
    closeEditor,
    visits,
  };
}

export type Magpie = ReturnType<typeof useMagpie>;
