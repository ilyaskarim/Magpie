import type { Magpie } from "../hooks/useMagpie";
import { useAppName } from "../appName";
import { LISTBOX_ID, optionId } from "./items";

/** Holds the keyboard focus while browsing; the selection follows its keys. */
export function SearchBox({ magpie }: { magpie: Magpie }) {
  const { history, searchRef } = magpie;
  const label = `Search ${useAppName()} history`;
  return (
    <input
      ref={searchRef}
      className="search"
      type="text"
      aria-label={label}
      placeholder={label}
      value={history.query}
      onChange={(e) => history.setSearch(e.target.value)}
      autoFocus
      spellCheck={false}
      autoComplete="off"
      role="combobox"
      aria-expanded={history.items.length > 0}
      aria-controls={LISTBOX_ID}
      aria-activedescendant={history.selectedId ? optionId(history.selectedId) : undefined}
    />
  );
}
