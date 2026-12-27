import { useEffect, useState } from "react";
import { clearHistory } from "../api";
import { ErrorRow, Row } from "./settingsControls";

/** Deletes everything but pinned items and those in lists, after asking once more. */
export function ClearHistory() {
  const [asking, setAsking] = useState(false);
  const [result, setResult] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  // A window that hides forgets the question.
  useEffect(() => {
    const forget = () => {
      setAsking(false);
      setResult(null);
    };
    window.addEventListener("blur", forget);
    return () => window.removeEventListener("blur", forget);
  }, []);

  const clear = async () => {
    setAsking(false);
    setError(null);
    try {
      const count = await clearHistory();
      setResult(count === 1 ? "Deleted 1 item." : `Deleted ${count} items.`);
    } catch (err) {
      setError(String(err));
    }
  };

  return (
    <section className="group">
      <Row label={asking ? "Delete everything?" : "Clear history"}>
        {asking ? (
          <span className="confirm">
            <button type="button" className="pill small" autoFocus onClick={() => setAsking(false)}>
              Cancel
            </button>
            <button type="button" className="pill small danger" onClick={() => void clear()}>
              Delete
            </button>
          </span>
        ) : (
          <button
            type="button"
            className="pill small"
            onClick={() => {
              setResult(null);
              setAsking(true);
            }}
          >
            Clear…
          </button>
        )}
      </Row>
      <ErrorRow error={error} />
      <div className="group-note" role="status">
        {result ?? "Pinned items and items in lists stay. This cannot be undone."}
      </div>
    </section>
  );
}
