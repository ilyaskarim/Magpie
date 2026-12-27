import { useCallback, useEffect, useState } from "react";
import { onHistoryChanged } from "../api";
import { getLists, type NamedList } from "../organizeApi";
import type { History } from "./useHistory";

/** The user's lists, and moving between them, All and Pinned. */
export function useLists({ view, showView }: History) {
  const [lists, setLists] = useState<NamedList[]>([]);

  useEffect(() => {
    let latest = 0;
    const load = () => {
      const seq = ++latest;
      getLists()
        .then((l) => seq === latest && setLists(l))
        .catch(console.error);
    };
    load();
    const listening = onHistoryChanged(load);
    return () => void listening.then((off) => off()).catch(() => {});
  }, []);

  /** Shows the next view: All, Pinned, then each list. */
  const nextView = useCallback(() => {
    const views = ["all", "pinned", ...lists.map((l) => l.id)];
    showView(views[(views.indexOf(view) + 1) % views.length]);
  }, [lists, view, showView]);

  return { lists, nextView };
}
