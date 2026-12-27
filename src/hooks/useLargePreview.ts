import { useCallback, useEffect, useState } from "react";

/** Whether the large preview is open. */
export function useLargePreview() {
  const [open, setOpen] = useState(false);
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
