import type { Magpie } from "../hooks/useMagpie";
import { commandKey } from "../platform";
import { selectionText } from "./selectionText";

/** The right end of the top bar: a problem, a notice, or the keys. */
export function PreviewStatus({ magpie }: { magpie: Magpie }) {
  const { paste, paused, error } = magpie;
  const selection = selectionText(magpie);
  const several = magpie.history.selectedIds.length > 1;
  if (!error && !paused && !paste.notice && (several || !selection)) {
    if (magpie.filtersOpen) return several ? <b className="status">{selection}</b> : null;
    return (
      <span className="keys">
        {several && <b role="status">{selection}</b>}
        <span>⇧← → Select</span>
        <span>↵ Paste</span>
        <span>space Preview</span>
        <span>⌫ Delete</span>
        <span>{commandKey("P")} Pin</span>
        {!several && <span>⇥ All or pinned</span>}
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
      {selection && (
        <span className="status" role="status">
          {selection}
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
