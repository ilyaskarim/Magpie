import { useEffect, useReducer } from "react";
import { timeLeft } from "../time";

const MINUTE = 60_000;

/** How long an item with a time limit has left; follows the clock. */
export function Expiry({ at }: { at: number | null }) {
  const [, tick] = useReducer((n: number) => n + 1, 0);
  const left = at === null ? 0 : at - Date.now();
  const minutes = Math.floor(left / MINUTE);
  useEffect(() => {
    if (at === null || minutes < 1) return;
    // Right after the full minute, when the label changes.
    const timer = window.setTimeout(tick, at - Date.now() - minutes * MINUTE + 50);
    return () => window.clearTimeout(timer);
  }, [at, minutes]);
  if (at === null) return null;
  return <span className="expiry">Deletes in {timeLeft(left)}</span>;
}
