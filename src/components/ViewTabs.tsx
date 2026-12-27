import { useCallback, useEffect, useRef, useState } from "react";
import type { Magpie } from "../hooks/useMagpie";
import { createList, renameList } from "../organizeApi";
import { LineIcon } from "./icons";
import { ListMenu } from "./ListMenu";
import { NameInput } from "./NameInput";

/** All (in the panel only), Pinned and the user's lists. */
export function ViewTabs({ magpie, offerAll }: { magpie: Magpie; offerAll?: boolean }) {
  const { history, lists, focusSearch } = magpie;
  const { view, showView } = history;
  /** What is open: a list's menu, a new name for it, or a new list. */
  const [open, setOpen] = useState<"menu" | "rename" | "new" | null>(null);
  const tabsRef = useRef<HTMLDivElement>(null);
  const done = useCallback(() => {
    setOpen(null);
    focusSearch();
  }, [focusSearch]);

  // There can be more lists than fit.
  useEffect(() => {
    tabsRef.current?.querySelector("[aria-pressed=true]")?.scrollIntoView({ inline: "nearest" });
  }, [view]);

  const current = lists.find((l) => l.id === view);
  const views = [
    ...(offerAll ? [{ id: "all", name: "All" }] : []),
    { id: "pinned", name: "Pinned" },
    ...lists,
  ];
  return (
    <div className="view-tabs">
      <div className="view-tabs-scroll" ref={tabsRef}>
        {views.map((v) =>
          open === "rename" && v === current ? (
            <NameInput
              key={v.id}
              label="List name"
              initial={v.name}
              onSave={(name) => renameList(v.id, name)}
              onDone={done}
            />
          ) : (
            <button
              key={v.id}
              type="button"
              className="view-button"
              tabIndex={-1}
              aria-pressed={view === v.id}
              onMouseDown={(e) => e.preventDefault()} // keep focus in the search box
              onClick={() => showView(v.id)}
              onDoubleClick={() => v === current && setOpen("rename")}
            >
              {v.name}
            </button>
          ),
        )}
        {open === "new" && (
          <NameInput
            label="List name"
            onSave={async (name) => showView((await createList(name, [])).id)}
            onDone={done}
          />
        )}
      </div>
      {current && open !== "rename" && (
        <button
          type="button"
          className="view-button icon-button"
          tabIndex={-1}
          aria-label={`Change ${current.name}`}
          aria-haspopup="menu"
          aria-expanded={open === "menu"}
          onMouseDown={(e) => e.stopPropagation()}
          onClick={() => (open === "menu" ? done() : setOpen("menu"))}
        >
          <LineIcon name="chevron" size={12} />
        </button>
      )}
      <button
        type="button"
        className="view-button icon-button"
        tabIndex={-1}
        aria-label="New list"
        onMouseDown={(e) => e.preventDefault()}
        onClick={() => setOpen("new")}
      >
        <LineIcon name="plus" size={14} />
      </button>
      {current && open === "menu" && (
        <ListMenu
          list={current}
          onClose={done}
          onRename={() => setOpen("rename")}
          onDeleted={() => {
            done();
            showView("all");
          }}
        />
      )}
    </div>
  );
}
