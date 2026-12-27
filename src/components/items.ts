import type { ItemSummary } from "../api";

export const LISTBOX_ID = "history-list";

/** The DOM id of an item's option, for `aria-activedescendant`. */
export function optionId(itemId: string): string {
  return `item-${itemId}`;
}

/** What the panel's cards and the list's rows are given. */
export interface ItemProps {
  item: ItemSummary;
  selected: boolean;
  query: string;
  now: number;
  onPaste: () => void;
  onPin: () => void;
}
