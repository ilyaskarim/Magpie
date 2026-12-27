import { useEffect, useRef } from "react";
import { useAppName } from "../appName";
import { useLargePreview } from "../hooks/useLargePreview";
import { useMagpie } from "../hooks/useMagpie";
import { useItemMotion } from "../hooks/useItemMotion";
import { usePanelSize } from "../hooks/usePanelSize";
import { useNumbersShown } from "../hooks/useNumbersShown";
import { useViewSwitch } from "../hooks/useViewSwitch";
import { moves } from "../motion";
import { BirdMenu } from "./BirdMenu";
import { commandKey } from "../platform";
import { Editor } from "./Editor";
import { EmptyState } from "./EmptyState";
import { FilterBar } from "./FilterBar";
import { LineIcon } from "./icons";
import { itemProps, LISTBOX_ID, optionId } from "./items";
import { LargePreview } from "./LargePreview";
import { ListPicker } from "./ListPicker";
import { PermissionPrompt } from "./PermissionPrompt";
import { PreviewCard } from "./PreviewCard";
import { PreviewStatus } from "./PreviewStatus";
import { SearchBox } from "./SearchBox";
import { ViewTabs } from "./ViewTabs";

/** The strip's side padding. */
const EDGE = 16;

/** The wide panel the shortcut opens at the bottom of the screen. */
export function PreviewWindow() {
  const name = useAppName();
  const largePreview = useLargePreview();
  const magpie = useMagpie(true, undefined, largePreview);
  const numbersShown = useNumbersShown();
  const { history, paste, fatal, editing, picking } = magpie;
  const expanded = largePreview.open || editing !== null;
  usePanelSize(expanded);
  const stripRef = useRef<HTMLDivElement>(null);
  const cardsRef = useViewSwitch(history);
  useItemMotion(history);
  const lastReset = useRef(-1);

  // Keeps one card visible before the selected one. The first card stays next
  // to the permission prompt if both fit.
  const { items, selectedId, resets } = history;
  // An item that Undo brings back is selected just before it is listed again.
  const listed = items.some((i) => i.id === selectedId);
  useEffect(() => {
    const strip = stripRef.current;
    const card = selectedId && document.getElementById(optionId(selectedId));
    if (!strip || !card) return;
    const before = card.previousElementSibling as HTMLElement | null;
    const left = before
      ? before.offsetLeft - EDGE
      : card.offsetLeft + card.offsetWidth - strip.clientWidth;
    // Glides between cards; a new list or a reopened panel starts in place.
    const glide = resets === lastReset.current && moves();
    lastReset.current = resets;
    strip.scrollTo({ left: Math.max(0, left), behavior: glide ? "smooth" : "instant" });
  }, [selectedId, listed, resets]);

  const current = items.find((i) => i.id === selectedId);
  return (
    <main className={expanded ? "preview-window expanded" : "preview-window"}>
      <h1 className="visually-hidden">{name} preview</h1>
      {editing ? (
        <Editor key={editing.id} magpie={magpie} item={editing} />
      ) : (
        largePreview.open &&
        current && (
          <LargePreview key={current.id} item={current} now={history.now} visits={magpie.visits} />
        )
      )}
      <header className="preview-bar" inert={editing !== null}>
        <BirdMenu magpie={magpie} />
        <SearchBox magpie={magpie} />
        <ViewTabs magpie={magpie} offerAll />
        <button
          type="button"
          className="view-button filter-button"
          tabIndex={-1}
          aria-expanded={magpie.filtersOpen}
          title={commandKey("F")}
          onMouseDown={(e) => e.preventDefault()}
          onClick={magpie.toggleFilters}
        >
          <LineIcon name="filter" />
          Filter
        </button>
        {magpie.filtersOpen && <FilterBar magpie={magpie} />}
        <span className="spacer" />
        <PreviewStatus magpie={magpie} />
      </header>
      <div
        className="strip"
        inert={editing !== null}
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
            aria-multiselectable="true"
          >
            {items.map((item, index) => (
              <PreviewCard key={item.id} {...itemProps(magpie, item, index, numbersShown)} />
            ))}
          </div>
        )}
        <EmptyState magpie={magpie} />
      </div>
      {picking && <ListPicker magpie={magpie} ids={picking} />}
    </main>
  );
}
