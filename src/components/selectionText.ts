import type { Magpie } from "../hooks/useMagpie";

/** "Deleted", or how many items are selected; null if there is nothing to say. */
export function selectionText({ history, deletion }: Magpie): string | null {
  const count = history.selectedIds.length;
  if (count > 1) return `${count} selected`;
  return deletion.notice;
}
