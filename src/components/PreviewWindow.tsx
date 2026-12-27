import { useEffect, useRef } from "react";
import { useAppName } from "../appName";
import { useMagpie, type Magpie } from "../hooks/useMagpie";
import { useViewSwitch } from "../hooks/useViewSwitch";
import { moves } from "../motion";
import { commandKey } from "../platform";
import { BirdMenu } from "./BirdMenu";
import { EmptyState } from "./EmptyState";
import { LISTBOX_ID } from "./items";
import { PermissionPrompt } from "./PermissionPrompt";
import { PreviewCard } from "./PreviewCard";
import { SearchBox } from "./SearchBox";

/** The strip's side padding. */
const EDGE = 16;

/** The right end of the top bar: a problem, a notice, or the keys. */
function Status({ magpie }: { magpie: Magpie }) {
  const { paste, paused, error } = magpie;
  if (!error && !paused && !paste.notice) {
    return (
      <span className="keys">
        <span>← → Move</span>
        <span>↵ Paste</span>
        <span>{commandKey("P")} Pin</span>
        <span>⇥ All or pinned</span>
        <span>esc Close</span>
      </span>
    );
  }
  return (
    <>
      {error && (
        <span className="status-error" role="alert" title={error}>
          {error}
        </span>
      )}
      {paused && (
        <>
          <span className="status" role="status">
            Capture is paused
          </span>
          <button type="button" className="pill small" onClick={magpie.togglePaused}>
            Resume
          </button>
        </>
      )}
      {paste.notice && (
        <>
          <span className="status" role="status">
            {paste.notice.text}
          </span>
          {paste.notice.offerPermission && (
            <button type="button" className="link" onClick={paste.explainPermission}>
              Fix…
            </button>
          )}
        </>
      )}
    </>
  );
}

/** The wide panel the shortcut opens at the bottom of the screen. */
export function PreviewWindow() {
  const name = useAppName();
  const magpie = useMagpie(true);
  const { history, paste, fatal } = magpie;
  const stripRef = useRef<HTMLDivElement>(null);
  const cardsRef = useViewSwitch(history);
  const lastReset = useRef(-1);

  // Keeps one card visible before the selected one. The first card stays next
  // to the permission prompt if both fit.
  const { items, selectedId, resets } = history;
  useEffect(() => {
    const strip = stripRef.current;
    const card = strip?.querySelector<HTMLElement>("[aria-selected=true]");
    if (!strip || !card) return;
    const before = card.previousElementSibling as HTMLElement | null;
    const left = before
      ? before.offsetLeft - EDGE
      : card.offsetLeft + card.offsetWidth - strip.clientWidth;
    // Glides between cards; a new list or a reopened panel starts in place.
    const glide = resets === lastReset.current && moves();
    lastReset.current = resets;
    strip.scrollTo({ left: Math.max(0, left), behavior: glide ? "smooth" : "instant" });
  }, [selectedId, resets]);

  return (
    <main className="preview-window">
      <h1 className="visually-hidden">{name} preview</h1>
      <header className="preview-bar">
        <BirdMenu magpie={magpie} />
        <SearchBox magpie={magpie} />
        {(["all", "pinned"] as const).map((view) => (
          <button
            key={view}
            type="button"
            className="view-button"
            tabIndex={-1}
            aria-pressed={history.view === view}
            onMouseDown={(e) => e.preventDefault()} // keep focus in the search box
            onClick={() => history.showView(view)}
          >
            {view === "all" ? "All" : "Pinned"}
          </button>
        ))}
        <span className="spacer" />
        <Status magpie={magpie} />
      </header>
      <div
        className="strip"
        ref={stripRef}
        // A plain mouse wheel only turns one way; the strip only scrolls the
        // other.
        onWheel={(e) => {
          if (e.deltaX === 0) e.currentTarget.scrollLeft += e.deltaY;
        }}
      >
        {paste.showPermission && !fatal && (
          <PermissionPrompt
            asked={paste.permissionAsked}
            onDone={() => {
              paste.permissionAnswered();
              magpie.focusSearch();
            }}
          />
        )}
        {items.length > 0 && (
          <div
            id={LISTBOX_ID}
            ref={cardsRef}
            className="cards"
            role="listbox"
            aria-label="Clipboard history"
            aria-orientation="horizontal"
          >
            {items.map((item) => (
              <PreviewCard
                key={item.id}
                item={item}
                selected={item.id === selectedId}
                query={history.query}
                now={history.now}
                onPaste={() => {
                  history.select(item.id);
                  void paste.paste(item.id);
                }}
                onPin={() => void history.togglePin(item.id)}
              />
            ))}
          </div>
        )}
        <EmptyState magpie={magpie} />
      </div>
    </main>
  );
}
