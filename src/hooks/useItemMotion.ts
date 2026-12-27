import { useLayoutEffect, useRef } from "react";
import { LISTBOX_ID } from "../components/items";
import { moves } from "../motion";
import type { History } from "./useHistory";

const TIMING = { duration: 200, easing: "ease-out" };
const GONE = { opacity: 0, transform: "scale(.85)" };
/** A change that takes longer than this is no longer shown as movement. */
const MAX_WAIT_MS = 1000;

interface Place {
  left: number;
  top: number;
  width: number;
  height: number;
}

interface Snapshot {
  at: number;
  /** The DOM ids of all items, also those far away. */
  all: Set<string>;
  /** The near ones by DOM id, with a copy to fade out if it goes. */
  items: Map<string, { place: Place; copy: HTMLElement }>;
}

let before: Snapshot | null = null;

function shownItems(): HTMLElement[] {
  const list = document.getElementById(LISTBOX_ID);
  if (!list) return [];
  // Far away ones are not worth moving.
  return [...list.querySelectorAll<HTMLElement>("[role=option]")].filter((el) => {
    const r = el.getBoundingClientRect();
    return r.right > -innerWidth && r.left < 2 * innerWidth && r.bottom > -innerHeight && r.top < 2 * innerHeight;
  });
}

/** Where an item is in the list, however far that is scrolled. */
function placeOf(el: HTMLElement): Place {
  return { left: el.offsetLeft, top: el.offsetTop, width: el.offsetWidth, height: el.offsetHeight };
}

/** Call right before deleting items or bringing them back. */
export function rememberItems(): void {
  before = null;
  if (!moves()) return;
  const items = shownItems().map((el) => {
    return [el.id, { place: placeOf(el), copy: el.cloneNode(true) as HTMLElement }] as const;
  });
  const all = document.querySelectorAll(`#${LISTBOX_ID} [role=option]`);
  before = {
    at: performance.now(),
    all: new Set([...all].map((el) => el.id)),
    items: new Map(items),
  };
}

function fadeOut(list: HTMLElement, copy: HTMLElement, place: Place): void {
  // Only a picture: not an item for the keys, a click or a screen reader.
  copy.removeAttribute("id");
  copy.removeAttribute("role");
  copy.setAttribute("aria-hidden", "true");
  copy.classList.add("leaving");
  for (const side of ["left", "top", "width", "height"] as const) copy.style[side] = `${place[side]}px`;
  list.append(copy);
  const remove = () => copy.remove();
  copy.animate([{}, GONE], { ...TIMING, fill: "forwards" }).finished.then(remove, remove);
}

/**
 * After `rememberItems`: deleted items shrink and fade, the others slide to
 * their new places, and items brought back grow in.
 */
export function useItemMotion({ items, resets }: History): void {
  const lastReset = useRef(resets);
  useLayoutEffect(() => {
    const snapshot = before;
    before = null;
    // A new search or view replaces the list; nothing moved.
    const replaced = lastReset.current !== resets;
    lastReset.current = resets;
    const list = document.getElementById(LISTBOX_ID);
    if (!list || !snapshot || replaced || performance.now() - snapshot.at > MAX_WAIT_MS) return;

    for (const el of shownItems()) {
      const old = snapshot.items.get(el.id);
      if (!old) {
        if (!snapshot.all.has(el.id)) el.animate([GONE, {}], TIMING);
        continue;
      }
      const now = placeOf(el);
      const x = old.place.left - now.left;
      const y = old.place.top - now.top;
      if (x || y) el.animate([{ transform: `translate(${x}px, ${y}px)` }, { transform: "none" }], TIMING);
    }
    for (const [id, { place, copy }] of snapshot.items) {
      if (!document.getElementById(id)) fadeOut(list, copy, place);
    }
  }, [items, resets]);
}
