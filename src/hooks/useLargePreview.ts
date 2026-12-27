import { useCallback, useEffect, useRef, useState } from "react";
import { setPreviewExpanded } from "../api";

/** Whether the large preview is open; the panel's window grows with it. */
export function useLargePreview() {
  const [open, setOpen] = useState(false);
  const wasOpen = useRef(false);
  useEffect(() => {
    if (open === wasOpen.current) return;
    wasOpen.current = open;
    setPreviewExpanded(open).catch(console.error);
  }, [open]);

  const close = useCallback(() => setOpen(false), []);
  const toggle = useCallback(() => setOpen((o) => !o), []);
  // A panel that loses focus hides, and opens small the next time.
  useEffect(() => {
    window.addEventListener("blur", close);
    return () => window.removeEventListener("blur", close);
  }, [close]);

  return { open, close, toggle };
}

export type LargePreviewState = ReturnType<typeof useLargePreview>;
