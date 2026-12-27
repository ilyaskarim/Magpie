import { useRef, useState, type KeyboardEvent } from "react";
import { setShortcutRecording } from "../settingsApi";
import { useSave } from "../hooks/useSettings";
import { IS_MAC } from "../platform";
import { ErrorRow, Row } from "./settingsControls";

const MODIFIER_KEYS = ["Meta", "Shift", "Control", "Alt", "AltGraph", "CapsLock", "Fn"];

/** The pressed keys in the form the backend parses, e.g. "Cmd+Shift+KeyV". */
function pressedShortcut(e: KeyboardEvent): string {
  return [
    e.ctrlKey && "Ctrl",
    e.altKey && "Alt",
    e.metaKey && (IS_MAC ? "Cmd" : "Super"),
    e.shiftKey && "Shift",
    e.code,
  ]
    .filter(Boolean)
    .join("+");
}

interface Props {
  name: string;
  setting: "shortcut" | "stackShortcut";
  /** The current keys, e.g. "⌘ ⇧ V". */
  label: string;
  problem: string | null;
  /** Offers to have no shortcut. */
  onTurnOff?: () => void;
}

/** Shows a shortcut; a click records a new one. */
export function ShortcutField({ name, setting, label, problem, onTurnOff }: Props) {
  const [recording, setRecording] = useState(false);
  const { error: saveError, setError, save } = useSave();
  const error = saveError ?? problem;
  // Start and stop reach the backend in the order they happened.
  const queue = useRef<Promise<unknown>>(Promise.resolve());

  const tellBackend = (on: boolean) => {
    queue.current = queue.current
      .then(() => setShortcutRecording(on))
      .catch((err) => setError(String(err)));
    return queue.current;
  };

  const start = () => {
    if (recording) return;
    setError(null);
    setRecording(true);
    void tellBackend(true);
  };

  const stop = async () => {
    if (!recording) return;
    setRecording(false);
    await tellBackend(false);
  };

  const onKeyDown = async (e: KeyboardEvent) => {
    if (!recording || e.key === "Tab") return;
    e.preventDefault();
    e.stopPropagation(); // Esc only ends the recording, not the window
    if (MODIFIER_KEYS.includes(e.key)) return;
    const shortcut = e.key === "Escape" ? null : pressedShortcut(e);
    await stop();
    if (shortcut) await save({ [setting]: shortcut });
  };

  return (
    <>
      <Row label={name}>
        {onTurnOff && (
          <button type="button" className="link" aria-label={`Turn off: ${name}`} onClick={onTurnOff}>
            Turn off
          </button>
        )}
        <button
          type="button"
          className={`shortcut${recording ? " recording" : ""}${error ? " invalid" : ""}`}
          aria-label={`${name}, ${recording ? "press new keys" : label}`}
          onClick={start}
          onBlur={() => void stop()}
          onKeyDown={(e) => void onKeyDown(e)}
        >
          {recording ? "Press new keys" : label}
        </button>
      </Row>
      <ErrorRow error={error} />
    </>
  );
}
