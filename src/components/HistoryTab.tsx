import { useAppName } from "../appName";
import { useItemMotion } from "../hooks/useItemMotion";
import { useNumbersShown } from "../hooks/useNumbersShown";
import { useViewSwitch } from "../hooks/useViewSwitch";
import type { Magpie } from "../hooks/useMagpie";
import { BirdMenu } from "./BirdMenu";
import { EmptyState } from "./EmptyState";
import { FilterBar } from "./FilterBar";
import { LineIcon } from "./icons";
import { itemProps, LISTBOX_ID } from "./items";
import { ListItem } from "./ListItem";
import { ListPicker } from "./ListPicker";
import { PermissionPrompt } from "./PermissionPrompt";
import { selectionText } from "./selectionText";
import { SearchBox } from "./SearchBox";
import { ViewTabs } from "./ViewTabs";

/** The items of the chosen view, with search. */
export function HistoryTab({ magpie }: { magpie: Magpie }) {
  const { history, paste, paused, error, fatal } = magpie;
  const { items } = history;
  const listRef = useViewSwitch(history);
  useItemMotion(history);
  const numbersShown = useNumbersShown();
  return (
    <>
      <h1 className="visually-hidden">{useAppName()} history</h1>
      <header className="list-bar">
        <BirdMenu magpie={magpie} offerPreview />
        <SearchBox magpie={magpie} />
        <button
          type="button"
          className="square-button"
          aria-label="Filter"
          aria-expanded={magpie.filtersOpen}
          onMouseDown={(e) => e.preventDefault()}
          onClick={magpie.toggleFilters}
        >
          <LineIcon name="filter" />
        </button>
        <button
          type="button"
          className="square-button"
          aria-label={paused ? "Resume capture" : "Pause capture"}
          onMouseDown={(e) => e.preventDefault()} // keep focus in the search box
          onClick={magpie.togglePaused}
        >
          <LineIcon name={paused ? "play" : "pause"} />
        </button>
      </header>
      {history.view !== "all" && <ViewTabs magpie={magpie} />}
      {magpie.filtersOpen && <FilterBar magpie={magpie} />}
      {paused && (
        <div className="paused-banner" role="status">
          Capture is paused. Nothing you copy is saved.
        </div>
      )}
      {error && (
        <div className="error-banner" role="alert">
          {error}
        </div>
      )}
      <div className="list-scroll">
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
          <div id={LISTBOX_ID} ref={listRef} role="listbox" aria-label="Clipboard history" aria-multiselectable="true">
            {items.map((item, index) => (
              <ListItem
                key={item.id}
                {...itemProps(magpie, item, index, numbersShown)}
                current={item.id === history.selectedId}
                resets={history.resets}
              />
            ))}
          </div>
        )}
        <EmptyState magpie={magpie} />
      </div>
      {magpie.picking && <ListPicker magpie={magpie} ids={magpie.picking} />}
      {selectionText(magpie) && (
        <div className="notice" role="status">
          {selectionText(magpie)}
        </div>
      )}
      {paste.notice && (
        <div className="notice" role="status">
          <span>{paste.notice.text}</span>
          {paste.notice.offerPermission && (
            <button type="button" className="link" onClick={paste.explainPermission}>
              Fix…
            </button>
          )}
        </div>
      )}
    </>
  );
}
