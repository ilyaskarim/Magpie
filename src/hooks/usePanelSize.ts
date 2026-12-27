import { useEffect, useRef } from "react";
import { onWindowShown, setPreviewExpanded } from "../api";

/** Makes room above the cards while something is shown there. */
export function usePanelSize(expanded: boolean) {
  const wanted = useRef(false);
  useEffect(() => {
    if (expanded === wanted.current) return;
    wanted.current = expanded;
    setPreviewExpanded(expanded).catch(console.error);
  }, [expanded]);

  // The panel always opens small. An edit that was not finished needs its
  // room back.
  useEffect(() => {
    const listening = onWindowShown(() => {
      if (wanted.current) setPreviewExpanded(true).catch(console.error);
    });
    return () => void listening.then((off) => off()).catch(() => {});
  }, []);
}
