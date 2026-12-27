import { useCallback, useEffect, useRef, useState, type KeyboardEvent } from "react";
import { itemText, type ItemSummary } from "../api";
import type { Magpie } from "../hooks/useMagpie";
import { editItem } from "../organizeApi";
import { commandKey, hasCommand } from "../platform";

/** The backend sends no more of a text, so a longer one cannot be saved back. */
const MAX_CHARS = 100_000;

/** Line ends as a text field has them. */
const normal = (text: string) => text.replace(/\r\n?/g, "\n");

/** Names an item and edits its text. */
export function Editor({ magpie, item }: { magpie: Magpie; item: ItemSummary }) {
  const { closeEditor, history } = magpie;
  const hasText = item.kind === "text" || item.kind === "html";
  const [name, setName] = useState(item.name ?? "");
  const [original, setOriginal] = useState<string | null>(null);
  const [text, setText] = useState("");
  const [error, setError] = useState<string | null>(null);
  const saving = useRef(false);
  const nameRef = useRef<HTMLInputElement>(null);
  const textRef = useRef<HTMLTextAreaElement>(null);
  const tooLong = (original?.length ?? 0) >= MAX_CHARS;

  useEffect(() => {
    if (!hasText) {
      nameRef.current?.focus();
      return;
    }
    itemText(item.id)
      .then((t) => {
        setOriginal(normal(t ?? ""));
        setText(normal(t ?? ""));
        textRef.current?.focus();
      })
      .catch((err) => setError(String(err)));
  }, [item.id, hasText]);

  const changed = original !== null && text !== original;
  const dirty = changed || name !== (item.name ?? "");
  // The window hides when it loses focus. Work that is not saved stays for
  // the next time.
  useEffect(() => {
    if (dirty) return;
    window.addEventListener("blur", closeEditor);
    return () => window.removeEventListener("blur", closeEditor);
  }, [dirty, closeEditor]);

  const save = useCallback(
    async (asNew: boolean) => {
      if (saving.current) return;
      saving.current = true;
      setError(null);
      try {
        const id = await editItem(item.id, name, changed || asNew ? text : null, asNew);
        closeEditor();
        await history.reselect(id);
      } catch (err) {
        setError(String(err));
      } finally {
        saving.current = false;
      }
    },
    [item.id, name, text, changed, closeEditor, history],
  );

  const onKeyDown = (e: KeyboardEvent) => {
    if (e.nativeEvent.isComposing) return;
    // The window's own keys must not act meanwhile.
    e.stopPropagation();
    if (e.key === "Escape") {
      e.preventDefault();
      closeEditor();
    } else if (e.key === "Enter" && (hasCommand(e.nativeEvent) || e.target === nameRef.current)) {
      e.preventDefault();
      void save(false);
    }
  };

  const source = item.sourceApp ? `The original in ${item.sourceApp}` : "The original";
  let note = "Only the name in Magpie changes.";
  if (tooLong) note = "This text is too long to edit here. You can still name it.";
  else if (item.kind === "html" && changed) note = "Saving the new text removes its formatting.";
  else if (hasText) note = `Changes the saved copy. ${source} stays as it is.`;

  return (
    <section className="editor" aria-label="Edit item" onKeyDown={onKeyDown}>
      <label>
        Name, only in Magpie
        <input
          ref={nameRef}
          type="text"
          value={name}
          maxLength={60}
          onChange={(e) => setName(e.target.value)}
        />
      </label>
      {hasText && (
        <label className="editor-text">
          Text
          <textarea
            ref={textRef}
            value={text}
            readOnly={original === null || tooLong}
            onChange={(e) => setText(e.target.value)}
          />
        </label>
      )}
      <footer>
        {error ? (
          <span className="error-text" role="alert">
            {error}
          </span>
        ) : (
          <span>{note}</span>
        )}
        <button type="button" className="pill" onClick={closeEditor}>
          Cancel
        </button>
        {hasText && !tooLong && (
          <button type="button" className="pill" disabled={!changed} onClick={() => void save(true)}>
            Save as new
          </button>
        )}
        <button type="button" className="pill primary" onClick={() => void save(false)}>
          Save {commandKey("↵")}
        </button>
      </footer>
    </section>
  );
}
