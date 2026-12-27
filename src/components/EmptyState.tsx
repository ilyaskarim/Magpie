import { useAppName } from "../appName";
import { isFiltered } from "../filters";
import type { Magpie } from "../hooks/useMagpie";
import { commandKey } from "../platform";

/** What to show instead of items: nothing found, nothing yet, or no history. */
export function EmptyState({ magpie }: { magpie: Magpie }) {
  const name = useAppName();
  const { history, fatal, error } = magpie;

  if (fatal) {
    return (
      <div className="empty fatal" role="alert">
        <h2>{name} can’t open your history</h2>
        <p>
          The history file is locked or damaged, so new copies aren’t being saved. Quit {name}{" "}
          from the menu bar and open it again.
        </p>
        <p className="fatal-detail">{fatal}</p>
      </div>
    );
  }
  if (history.items.length > 0 || !history.loaded || error) return null;

  let title = "Nothing copied yet";
  let text = "Copy something in any app and it shows up here.";
  if (isFiltered(history.filters)) {
    title = "No matches";
    text = `Nothing fits these filters. Press ${commandKey("F")} to remove them.`;
  } else if (history.query.trim() !== "") {
    title = "No matches";
    text = "Search looks at the start of each word. Try fewer letters.";
  } else if (history.view === "pinned") {
    title = "No pinned items";
    text = `Select an item and press ${commandKey("P")} to keep it here.`;
  }
  if (!isFiltered(history.filters) && !history.query.trim() && magpie.lists.some((l) => l.id === history.view)) {
    title = "This list is empty";
    text = `Select an item and press ${commandKey("L")} to add it.`;
  }
  return (
    <div className="empty">
      <h2>{title}</h2>
      <p>{text}</p>
    </div>
  );
}
