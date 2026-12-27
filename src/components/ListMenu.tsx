import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import { deleteList, type NamedList } from "../organizeApi";

interface Props {
  list: NamedList;
  onRename: () => void;
  onClose: () => void;
  onDeleted: () => void;
}

/** Renames or deletes a list. */
export function ListMenu({ list, onRename, onClose, onDeleted }: Props) {
  const ref = useRef<HTMLDivElement>(null);
  const [asking, setAsking] = useState(false);

  useEffect(() => {
    ref.current?.querySelector("button")?.focus();
    const onMouseDown = (e: MouseEvent) => {
      if (!ref.current?.contains(e.target as Node)) onClose();
    };
    window.addEventListener("mousedown", onMouseDown);
    return () => window.removeEventListener("mousedown", onMouseDown);
  }, [onClose]);

  const onKeyDown = (e: KeyboardEvent) => {
    e.stopPropagation();
    if (e.key === "Escape") {
      e.preventDefault();
      onClose();
    } else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      const buttons = [...(ref.current?.querySelectorAll("button") ?? [])];
      const other = buttons.find((b) => b !== document.activeElement);
      other?.focus();
    }
  };

  const remove = () => {
    if (!asking) {
      setAsking(true);
      return;
    }
    deleteList(list.id).then(onDeleted).catch(console.error);
  };

  return (
    <div className="menu list-menu" role="menu" aria-label={list.name} ref={ref} onKeyDown={onKeyDown}>
      <button type="button" role="menuitem" onClick={onRename}>
        Rename…
      </button>
      <button type="button" role="menuitem" onClick={remove}>
        {asking ? "Delete? Its items stay in history" : "Delete list"}
      </button>
    </div>
  );
}
