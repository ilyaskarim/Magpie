import { useCallback, useEffect, useRef, useState } from "react";
import { onHistoryChanged, search, setPinned, type ItemSummary } from "../api";

export type View = "all" | "pinned";

/** The filtered item list and its selection, refetched whenever Rust says so. */
export function useHistory(onActionError: (message: string | null) => void) {
  const [query, setQuery] = useState("");
  const [view, setView] = useState<View>("all");
  // Null until the first answer, so "Nothing copied yet" never flashes.
  const [items, setItems] = useState<ItemSummary[] | null>(null);
  // Selection is kept by id, not index, so a new capture landing at the top
  // does not move it (AD-17).
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [now, setNow] = useState(() => Date.now());
  const [error, setError] = useState<string | null>(null);
  // Only the latest refresh may apply its result; older ones can resolve
  // later and would overwrite a newer list.
  const refreshSeq = useRef(0);
  // The filter the next refresh uses. Kept in refs so event listeners
  // registered once always read the current query and view.
  const queryRef = useRef("");
  const viewRef = useRef<View>("all");
  // A selection reset requested by a refresh that a newer one superseded;
  // whichever response wins applies it.
  const pendingReset = useRef(false);
  const pinning = useRef(false);
  // The selection as last fetched, which may not be on screen yet.
  const selectedRef = useRef<string | null>(null);
  selectedRef.current = selectedId;
  // An Enter waiting for a new filter's result.
  const waiting = useRef<((id: string | null) => void) | null>(null);
  // Counts the times the selection was reset; the selected item is then
  // scrolled into view, even if it is the same one.
  const [resets, setResets] = useState(0);

  const answerEnter = useCallback((id: string | null) => {
    waiting.current?.(id);
    waiting.current = null;
  }, []);
  /** Drops an Enter that is still waiting. */
  const cancelEnter = useCallback(() => answerEnter(null), [answerEnter]);

  /**
   * The item Enter pastes: the selected one or, while a new filter is being
   * applied, its first result. Null for none, or if the filter changes again.
   */
  const enterTarget = useCallback((): Promise<string | null> => {
    if (!pendingReset.current) return Promise.resolve(selectedRef.current);
    cancelEnter();
    return new Promise((resolve) => {
      waiting.current = resolve;
    });
  }, [cancelEnter]);

  const refresh = useCallback(async (resetSelection: boolean) => {
    const seq = ++refreshSeq.current;
    pendingReset.current ||= resetSelection;
    try {
      // Filtering happens in Rust (AD-8); there is no client-side filter.
      const list = await search(queryRef.current, viewRef.current === "pinned");
      if (seq !== refreshSeq.current) return;
      const reset = pendingReset.current;
      pendingReset.current = false;
      setItems(list);
      if (reset) {
        selectedRef.current = list[0]?.id ?? null;
        setResets((n) => n + 1);
        answerEnter(selectedRef.current);
      }
      setNow(Date.now());
      setSelectedId((prev) =>
        reset || prev === null || !list.some((i) => i.id === prev)
          ? (list[0]?.id ?? null)
          : prev,
      );
      setError(null);
    } catch (err) {
      if (seq !== refreshSeq.current) return;
      pendingReset.current = false;
      // The list on screen belongs to an older query or view; drop it so
      // Enter cannot paste a stale item.
      setItems([]);
      setSelectedId(null);
      selectedRef.current = null;
      answerEnter(null);
      setError(String(err));
    }
  }, [answerEnter]);

  /** Changes the query and/or view and refetches, selecting the first hit. */
  const applyFilter = useCallback(
    (q: string, v: View) => {
      queryRef.current = q;
      viewRef.current = v;
      setQuery(q);
      setView(v);
      cancelEnter();
      void refresh(true);
    },
    [refresh, cancelEnter],
  );

  const setSearch = useCallback(
    (q: string) => applyFilter(q, viewRef.current),
    [applyFilter],
  );
  const showView = useCallback(
    (v: View) => applyFilter(queryRef.current, v),
    [applyFilter],
  );
  const toggleView = useCallback(
    () => showView(viewRef.current === "all" ? "pinned" : "all"),
    [showView],
  );

  const togglePin = useCallback(
    async (id: string) => {
      const item = items?.find((i) => i.id === id);
      if (!item || pinning.current) return;
      pinning.current = true;
      onActionError(null);
      try {
        // The backend emits `history-changed`; the list refetches (AD-2).
        await setPinned(id, !item.pinned);
      } catch (err) {
        onActionError(String(err));
      } finally {
        pinning.current = false;
      }
    },
    [items, onActionError],
  );

  /** Selects the item `by` places along, staying inside the list. */
  const move = useCallback(
    (by: number) => {
      if (!items?.length) return;
      const index = items.findIndex((i) => i.id === selectedId) + by;
      setSelectedId(items[Math.max(0, Math.min(items.length - 1, index))].id);
    },
    [items, selectedId],
  );

  // Keep relative times ("just now") fresh while the window stays open.
  useEffect(() => {
    const timer = window.setInterval(() => setNow(Date.now()), 30_000);
    return () => window.clearInterval(timer);
  }, []);

  useEffect(() => {
    void refresh(true);
    const listening = onHistoryChanged(() => void refresh(false));
    return () => void listening.then((off) => off()).catch(() => {});
  }, [refresh]);

  return {
    query,
    view,
    items: items ?? [],
    loaded: items !== null,
    selectedId,
    resets,
    enterTarget,
    cancelEnter,
    select: setSelectedId,
    now,
    error,
    applyFilter,
    setSearch,
    showView,
    toggleView,
    togglePin,
    move,
  };
}

export type History = ReturnType<typeof useHistory>;
