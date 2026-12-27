import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import type { Magpie } from "../hooks/useMagpie";
import { createList, listsWith, setInList } from "../organizeApi";
import { LineIcon } from "./icons";
import { optionId } from "./items";
import { NameInput } from "./NameInput";

const WIDTH = 220;

/** Puts the selected items in lists, or takes them out. */
export function ListPicker({ magpie, ids }: { magpie: Magpie; ids: string[] }) {
  const { lists, closePicker } = magpie;
  const ref = useRef<HTMLDivElement>(null);
  const [has, setHas] = useState<string[]>([]);
  const [naming, setNaming] = useState(lists.length === 0);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    listsWith(ids).then(setHas).catch((err) => setError(String(err)));
  }, [ids]);

  useEffect(() => {
    ref.current?.querySelector<HTMLElement>("[role=menuitemcheckbox]")?.focus();
    const onMouseDown = (e: MouseEvent) => {
      if (!ref.current?.contains(e.target as Node)) closePicker();
    };
    window.addEventListener("mousedown", onMouseDown);
    return () => window.removeEventListener("mousedown", onMouseDown);
  }, [closePicker]);

  const toggle = async (list: string) => {
    const included = !has.includes(list);
    try {
      await setInList(list, ids, included);
      setHas(included ? [...has, list] : has.filter((id) => id !== list));
    } catch (err) {
      setError(String(err));
    }
  };

  const onKeyDown = (e: KeyboardEvent) => {
    // The window's own keys (paste, move, close) must not act meanwhile.
    e.stopPropagation();
    if (e.key === "Escape" || e.key === "Tab" || (e.code === "KeyL" && (e.metaKey || e.ctrlKey))) {
      e.preventDefault();
      closePicker();
    } else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      const buttons = [...(ref.current?.querySelectorAll("button") ?? [])];
      const step = e.key === "ArrowDown" ? 1 : -1;
      const next = buttons.indexOf(document.activeElement as HTMLButtonElement) + step;
      buttons[(next + buttons.length) % buttons.length]?.focus();
    }
  };

  // In the panel next to the card, in the list below the search.
  const card = document.getElementById(optionId(ids[ids.length - 1]))?.getBoundingClientRect();
  const beside = card && card.width < window.innerWidth / 2 ? card.right + 8 : 12;
  const left = Math.max(12, Math.min(beside, window.innerWidth - WIDTH - 12));

  return (
    <div
      ref={ref}
      className="menu list-picker"
      style={{ left, width: WIDTH }}
      role="menu"
      aria-label="Add to list"
      onKeyDown={onKeyDown}
    >
      {lists.map((list) => (
        <button
          key={list.id}
          type="button"
          role="menuitemcheckbox"
          aria-checked={has.includes(list.id)}
          onClick={() => void toggle(list.id)}
        >
          <span>{list.name}</span>
          {has.includes(list.id) && <LineIcon name="check" size={14} />}
        </button>
      ))}
      {lists.length > 0 && <hr />}
      {naming ? (
        <NameInput
          label="New list name"
          onSave={(name) => createList(name, ids)}
          onDone={closePicker}
        />
      ) : (
        <button type="button" role="menuitem" onClick={() => setNaming(true)}>
          New list…
        </button>
      )}
      {error && <p role="alert">{error}</p>}
    </div>
  );
}
