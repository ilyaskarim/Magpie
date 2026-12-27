import { useEffect, useRef, type KeyboardEvent } from "react";
import { openWindow, quit } from "../api";
import { useAppName } from "../appName";
import type { Magpie } from "../hooks/useMagpie";
import { toggleStack } from "../stackApi";
import { BirdIcon, LineIcon } from "./icons";

interface Props {
  magpie: Magpie;
  /** The list also offers to open the panel. */
  offerPreview?: boolean;
}

/** The bird button and the menu it opens. */
export function BirdMenu({ magpie, offerPreview }: Props) {
  const name = useAppName();
  const ref = useRef<HTMLDivElement>(null);
  const { menuOpen, setMenuOpen, focusSearch, paused, settings } = magpie;

  useEffect(() => {
    if (!menuOpen) return;
    ref.current?.querySelector<HTMLElement>("[role=menuitem]")?.focus();
    const onMouseDown = (e: MouseEvent) => {
      if (!ref.current?.contains(e.target as Node)) setMenuOpen(false);
    };
    window.addEventListener("mousedown", onMouseDown);
    return () => window.removeEventListener("mousedown", onMouseDown);
  }, [menuOpen, setMenuOpen]);

  const close = () => {
    setMenuOpen(false);
    focusSearch();
  };
  const run = (action: () => unknown) => () => {
    close();
    void action();
  };

  const onKeyDown = (e: KeyboardEvent) => {
    if (!menuOpen) return;
    // The window's own keys (paste, move, close) must not act meanwhile.
    e.stopPropagation();
    if (e.key === "Escape" || e.key === "Tab") {
      e.preventDefault();
      close();
    } else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      const items = [...(ref.current?.querySelectorAll<HTMLElement>("[role=menuitem]") ?? [])];
      const step = e.key === "ArrowDown" ? 1 : -1;
      const next = items.indexOf(document.activeElement as HTMLElement) + step;
      items[(next + items.length) % items.length]?.focus();
    }
  };

  return (
    <div className="bird" ref={ref} onKeyDown={onKeyDown}>
      <button
        type="button"
        className="bird-button"
        aria-label={`${name} menu`}
        aria-haspopup="menu"
        aria-expanded={menuOpen}
        onClick={() => (menuOpen ? close() : setMenuOpen(true))}
      >
        <BirdIcon />
        <LineIcon name="chevron" size={12} />
      </button>
      {menuOpen && (
        <div className="menu" role="menu">
          {offerPreview && (
            <button
              type="button"
              role="menuitem"
              onClick={run(() => openWindow("preview").catch(console.error))}
            >
              <span>Open {name}</span>
              <span className="menu-hint">{settings?.shortcutMenuLabel}</span>
            </button>
          )}
          {settings?.offersStack && (
            <button
              type="button"
              role="menuitem"
              onClick={run(() => toggleStack().catch(console.error))}
            >
              <span>Paste Stack</span>
              <span className="menu-hint">{settings.stackShortcutMenuLabel}</span>
            </button>
          )}
          <button type="button" role="menuitem" onClick={run(magpie.togglePaused)}>
            {paused ? "Resume capture" : "Pause capture"}
          </button>
          <button
            type="button"
            role="menuitem"
            onClick={run(() => openWindow("settings").catch(console.error))}
          >
            Settings…
          </button>
          <hr />
          <button
            type="button"
            role="menuitem"
            onClick={run(() => quit().catch(console.error))}
          >
            Quit {name}
          </button>
        </div>
      )}
    </div>
  );
}
