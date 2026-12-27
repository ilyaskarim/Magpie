import { useState, type KeyboardEvent } from "react";

interface Props {
  label: string;
  initial?: string;
  /** Rejects with a message for the user. */
  onSave: (name: string) => Promise<unknown>;
  onDone: () => void;
}

/** A small field for a list's name: Enter saves, Esc cancels. */
export function NameInput({ label, initial = "", onSave, onDone }: Props) {
  const [name, setName] = useState(initial);
  const [error, setError] = useState<string | null>(null);

  const onKeyDown = async (e: KeyboardEvent) => {
    if (e.nativeEvent.isComposing) return;
    // The window's own keys must not act meanwhile.
    e.stopPropagation();
    if (e.key === "Escape") {
      e.preventDefault();
      onDone();
    } else if (e.key === "Enter") {
      e.preventDefault();
      try {
        await onSave(name);
        onDone();
      } catch (err) {
        setError(String(err));
      }
    }
  };

  return (
    <span className="name-input">
      <input
        type="text"
        autoFocus
        aria-label={label}
        placeholder={label}
        aria-invalid={error !== null}
        value={name}
        maxLength={60}
        onChange={(e) => {
          setName(e.target.value);
          setError(null);
        }}
        onKeyDown={(e) => void onKeyDown(e)}
        onBlur={onDone}
      />
      {error && <span role="alert">{error}</span>}
    </span>
  );
}
