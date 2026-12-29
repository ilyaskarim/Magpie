const MINUTE = 60_000;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;

export function relativeTime(ms: number, now: number): string {
  const d = Math.max(0, now - ms);
  if (d < MINUTE) return "just now";
  if (d < HOUR) return `${Math.floor(d / MINUTE)} min ago`;
  if (d < DAY) return `${Math.floor(d / HOUR)} h ago`;
  if (d < 7 * DAY) return `${Math.floor(d / DAY)} d ago`;
  return new Date(ms).toLocaleDateString();
}

/** "4 min", rounded down so that it never promises too much. */
export function timeLeft(ms: number): string {
  return ms < MINUTE ? "under 1 min" : `${Math.floor(ms / MINUTE)} min`;
}
