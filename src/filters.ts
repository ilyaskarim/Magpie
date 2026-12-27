import type { Filter, TypeFilter } from "./api";

export type DateFilter = "today" | "week" | "month";

/** What the user has chosen; null allows everything. */
export interface Filters {
  type: TypeFilter | null;
  app: string | null;
  date: DateFilter | null;
}

export const NO_FILTERS: Filters = { type: null, app: null, date: null };

export const TYPES: [TypeFilter, string][] = [
  ["text", "Text"],
  ["link", "Links"],
  ["color", "Colours"],
  ["image", "Images"],
  ["file", "Files"],
];

export const DATES: [DateFilter, string][] = [
  ["today", "Today"],
  ["week", "Last 7 days"],
  ["month", "Last 30 days"],
];

export function isFiltered(filters: Filters): boolean {
  return Object.values(filters).some((choice) => choice !== null);
}

/** Midnight, 0, 6 or 29 days ago: "last 7 days" includes today. */
function startOf(date: DateFilter): number {
  const day = new Date();
  day.setHours(0, 0, 0, 0);
  day.setDate(day.getDate() - { today: 0, week: 6, month: 29 }[date]);
  return day.getTime();
}

/** `view` is "all", "pinned" or the id of a list. */
export function toFilter(filters: Filters, view: string): Filter {
  return {
    pinnedOnly: view === "pinned",
    list: view === "all" || view === "pinned" ? null : view,
    type: filters.type,
    app: filters.app,
    since: filters.date && startOf(filters.date),
  };
}
