import { useEffect, useState } from "react";
import { IS_MAC } from "../platform";

/** Whether to number the items: while ⌘ (Ctrl on Windows) is held. */
export function useNumbersShown(): boolean {
  const [shown, setShown] = useState(false);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => setShown(IS_MAC ? e.metaKey : e.ctrlKey && !e.altKey);
    const hide = () => setShown(false);
    window.addEventListener("keydown", onKey);
    window.addEventListener("keyup", onKey);
    window.addEventListener("blur", hide);
    return () => {
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("keyup", onKey);
      window.removeEventListener("blur", hide);
    };
  }, []);
  return shown;
}
