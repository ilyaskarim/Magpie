import type { ItemSummary } from "../api";
import type { Magpie } from "../hooks/useMagpie";

export const LISTBOX_ID = "history-list";

/** The DOM id of an item's option, for `aria-activedescendant`. */
export function optionId(itemId: string): string {
  return `item-${itemId}`;
}

/** What the panel's cards and the list's rows are given. */
export interface ItemProps {
  item: ItemSummary;
  selected: boolean;
  /** The one the keys move from: has the buttons, unless several are selected. */
  showActions: boolean;
  /** Its number for ⌘1 to ⌘9, while those are shown. */
  number: number | null;
  query: string;
  now: number;
  onPaste: () => void;
  onPin: () => void;
  onEdit: () => void;
  onLists: () => void;
  /** Changes each time the window is shown. */
  visits: number;
}

/** The props of the item at `index`, the same in the panel and the list. */
export function itemProps(
  { history, paste, setEditing, setPicking, visits }: Magpie,
  item: ItemSummary,
  index: number,
  numbersShown: boolean,
): ItemProps {
  return {
    item,
    selected: history.selectedIds.includes(item.id),
    showActions: item.id === history.selectedId && history.selectedIds.length === 1,
    number: numbersShown && index < 9 ? index + 1 : null,
    query: history.query,
    now: history.now,
    onPaste: () => {
      history.select(item.id);
      void paste.paste([item.id]);
    },
    onPin: () => void history.togglePin([item.id]),
    onEdit: () => setEditing(item),
    onLists: () => setPicking([item.id]),
    visits,
  };
}
