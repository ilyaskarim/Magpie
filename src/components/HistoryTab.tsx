import { useAppName } from "../appName";
import { useViewSwitch } from "../hooks/useViewSwitch";
import type { Magpie } from "../hooks/useMagpie";
import { BirdMenu } from "./BirdMenu";
import { EmptyState } from "./EmptyState";
import { LineIcon } from "./icons";
import { LISTBOX_ID } from "./items";
import { ListItem } from "./ListItem";
import { PermissionPrompt } from "./PermissionPrompt";
import { SearchBox } from "./SearchBox";

/** The list of all or pinned items, with search. */
export function HistoryTab({ magpie }: { magpie: Magpie }) {
  const { history, paste, paused, error, fatal } = magpie;
  const { items } = history;
  const listRef = useViewSwitch(history);
  return (
    <>
      <h1 className="visually-hidden">{useAppName()} history</h1>
      <header className="list-bar">
        <BirdMenu magpie={magpie} offerPreview />
        <SearchBox magpie={magpie} />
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
          <div id={LISTBOX_ID} ref={listRef} role="listbox" aria-label="Clipboard history">
            {items.map((item) => (
              <ListItem
                key={item.id}
                item={item}
                selected={item.id === history.selectedId}
                resets={history.resets}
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
