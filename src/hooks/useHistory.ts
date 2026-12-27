import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { onHistoryChanged, search, setPinned, type ItemSummary } from "../api";
import { NO_FILTERS, toFilter, type Filters } from "../filters";

export type View = "all" | "pinned";

/** What a key acts on, once the current filter's items are there. */
export interface Settled {
  items: ItemSummary[];
  selectedIds: string[];
}

const NO_ITEMS: ItemSummary[] = [];

/** The filtered item list and its selection, refetched whenever Rust says so. */
export function useHistory(onActionError: (message: string | null) => void) {
  const [query, setQuery] = useState("");
  const [view, setView] = useState<View>("all");
  // Null until the first answer, so "Nothing copied yet" never flashes.
  const [items, setItems] = useState<ItemSummary[] | null>(null);
  // Selection is kept by id, not index, so a new capture landing at the top
  // does not move it (AD-17).
  const [selectedId, setSelectedId] = useState<string | null>(null);
  // Several items picked with shift: ids, so that a new capture cannot slip
  // in between. `anchor` is where picking started.
  const [picked, setPicked] = useState<string[]>([]);
  const anchor = useRef<string | null>(null);
  const [now, setNow] = useState(() => Date.now());
  const [error, setError] = useState<string | null>(null);
  // Only the latest refresh may apply its result; older ones can resolve
  // later and would overwrite a newer list.
  const refreshSeq = useRef(0);
  // The filter the next refresh uses. Kept in refs so event listeners
  // registered once always read the current query and view.
  const queryRef = useRef("");
  const viewRef = useRef<View>("all");
  const [filters, setFilterState] = useState(NO_FILTERS);
  const filtersRef = useRef(NO_FILTERS);
  // A selection reset requested by a refresh that a newer one superseded;
  // whichever response wins applies it.
  const pendingReset = useRef(false);
  const pinning = useRef(false);
  /** Everything selected, in list order; `selectedId` is one of them. */
  const selectedIds = useMemo(() => {
    const ids = picked.filter((id) => items?.some((i) => i.id === id));
    if (selectedId && ids.includes(selectedId)) return ids;
    return selectedId ? [selectedId] : [];
  }, [picked, selectedId, items]);
  // The list as last fetched, which may not be on screen yet.
  const settledRef = useRef<Settled>({ items: NO_ITEMS, selectedIds: [] });
  settledRef.current = { items: items ?? NO_ITEMS, selectedIds };
  // An Enter waiting for a new filter's result.
  const waiting = useRef<((now: Settled | null) => void) | null>(null);
  // Counts the times the selection was reset; the selected item is then
  // scrolled into view, even if it is the same one.
  const [resets, setResets] = useState(0);

  const answerEnter = useCallback((settled: Settled | null) => {
    waiting.current?.(settled);
    waiting.current = null;
  }, []);
  /** Drops an Enter that is still waiting. */
  const cancelEnter = useCallback(() => answerEnter(null), [answerEnter]);

  /**
   * The items and selection a paste acts on; while a new filter is being
   * applied, its results. Null if the filter changes again.
   */
  const settled = useCallback((): Promise<Settled | null> => {
    if (!pendingReset.current) return Promise.resolve(settledRef.current);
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
      const filter = toFilter(filtersRef.current, viewRef.current === "pinned");
      const list = await search(queryRef.current, filter);
      if (seq !== refreshSeq.current) return;
      const reset = pendingReset.current;
      pendingReset.current = false;
      setItems(list);
      if (reset) {
        settledRef.current = { items: list, selectedIds: list.slice(0, 1).map((i) => i.id) };
        setPicked([]);
        setResets((n) => n + 1);
        answerEnter(settledRef.current);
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
      settledRef.current = { items: NO_ITEMS, selectedIds: [] };
      answerEnter(null);
      setError(String(err));
    }
  }, [answerEnter]);

  /** Changes what is listed and refetches, selecting the first hit. */
  const applyFilter = useCallback(
    (q: string, v: View, f: Filters = filtersRef.current) => {
      queryRef.current = q;
      viewRef.current = v;
      filtersRef.current = f;
      setFilterState(f);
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
  const setFilters = useCallback(
    (f: Filters) => applyFilter(queryRef.current, viewRef.current, f),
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

  /** Pins the items or, if all of them are pinned, unpins them. */
  const togglePin = useCallback(
    async (ids: string[]) => {
      const chosen = items?.filter((i) => ids.includes(i.id)) ?? [];
      if (!chosen.length || pinning.current) return;
      const pin = chosen.some((i) => !i.pinned);
      pinning.current = true;
      onActionError(null);
      try {
        // The backend emits `history-changed`; the list refetches (AD-2).
        for (const i of chosen) if (i.pinned !== pin) await setPinned(i.id, pin);
      } catch (err) {
        onActionError(String(err));
      } finally {
        pinning.current = false;
      }
    },
    [items, onActionError],
  );

  const select = useCallback((id: string | null) => {
    setPicked([]);
    setSelectedId(id);
  }, []);

  /**
   * Selects the item `by` places along, staying inside the list. `extend`
   * selects everything from where that started up to there.
   */
  const move = useCallback(
    (by: number, extend = false) => {
      if (!items?.length) return;
      const from = items.findIndex((i) => i.id === selectedId);
      const to = Math.max(0, Math.min(items.length - 1, from + by));
      select(items[to].id);
      if (!extend) return;
      if (selectedIds.length < 2) anchor.current = selectedId;
      const start = items.findIndex((i) => i.id === anchor.current);
      const [first, last] = start < 0 ? [to, to] : [Math.min(start, to), Math.max(start, to)];
      setPicked(items.slice(first, last + 1).map((i) => i.id));
    },
    [items, selectedId, selectedIds, select],
  );

  /**
   * The selected items, for deleting them, with the selection moved on to a
   * neighbour. Empty while a new filter is being applied.
   */
  const takeSelected = useCallback((): string[] => {
    if (!items || !selectedIds.length || pendingReset.current) return [];
    const last = items.findIndex((i) => i.id === selectedIds[selectedIds.length - 1]);
    const before = items.findIndex((i) => i.id === selectedIds[0]) - 1;
    select((items[last + 1] ?? items[before])?.id ?? null);
    return selectedIds;
  }, [items, selectedIds, select]);

  /** Selects an item that has just come back. */
  const reselect = useCallback(
    async (id: string) => {
      select(id);
      await refresh(false);
    },
    [select, refresh],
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
    items: items ?? NO_ITEMS,
    loaded: items !== null,
    selectedId,
    selectedIds,
    resets,
    settled,
    cancelEnter,
    select,
    takeSelected,
    reselect,
    now,
    error,
    applyFilter,
    setSearch,
    filters,
    setFilters,
    showView,
    toggleView,
    togglePin,
    move,
  };
}

export type History = ReturnType<typeof useHistory>;
