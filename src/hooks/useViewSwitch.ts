import { useEffect, useRef } from "react";
import { moves } from "../motion";
import type { History, View } from "./useHistory";

/**
 * Slides the items in when All or Pinned has been chosen, once its items are
 * there. Searching does not animate: it would flicker with every key.
 */
export function useViewSwitch({ view, resets }: History) {
  const ref = useRef<HTMLDivElement>(null);
  const shown = useRef<View>(view);
  const viewRef = useRef(view);
  viewRef.current = view;
  // `resets` changes when a new filter's items arrive, not when it is chosen.
  useEffect(() => {
    if (shown.current === viewRef.current) return;
    shown.current = viewRef.current;
    if (!moves()) return;
    const from = viewRef.current === "pinned" ? 24 : -24;
    ref.current?.animate(
      [
        { opacity: 0, transform: `translateX(${from}px)` },
        { opacity: 1, transform: "none" },
      ],
      { duration: 180, easing: "ease-out" },
    );
  }, [resets]);
  return ref;
}
