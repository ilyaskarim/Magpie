import { useEffect, useState } from "react";
import { onSettingsChanged, openAccessibilitySettings } from "../api";
import { useLifecycle } from "../hooks/useLifecycle";
import { commandKey } from "../platform";
import {
  closeStack,
  getStack,
  onStackChanged,
  pasteRestOfStack,
  restartStack,
  setStackOrder,
  type StackEntry,
  type StackView,
} from "../stackApi";
import { BirdIcon, LineIcon } from "./icons";

function Entry({ entry, number }: { entry: StackEntry; number: number }) {
  return (
    <li className={`stack-entry ${entry.state}`} aria-current={entry.state === "next" || undefined}>
      <span className="stack-number">
        {entry.state === "pasted" ? <LineIcon name="check" size={14} /> : number}
      </span>
      <span className="stack-label">{entry.label}</span>
    </li>
  );
}

function hint({ entries, trusted, paused }: StackView, pasted: number): string {
  if (!trusted) return "Allow Accessibility, so that the next item is ready after each paste.";
  if (paused && pasted === 0) return "Capture is paused. Resume it to add what you copy.";
  if (pasted === 0) return "Everything you copy is added here.";
  if (pasted < entries.length) {
    return `${pasted} of ${entries.length} pasted. ${commandKey("V")} pastes the next.`;
  }
  return "All pasted. They are still in your history.";
}

/** The small window that collects copies and pastes them one by one. */
export function StackWindow() {
  const [stack, setStack] = useState<StackView | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let latest = 0;
    const load = () => {
      const seq = ++latest;
      getStack()
        .then((s) => {
          if (seq !== latest) return;
          setStack(s);
          setError(null);
        })
        .catch((err) => setError(String(err)));
    };
    load();
    const listening = [onStackChanged(load), onSettingsChanged(load)];
    return () => listening.forEach((l) => void l.then((off) => off()).catch(() => {}));
  }, []);

  useLifecycle(stack !== null);

  // Keeps the next entry in view.
  useEffect(() => {
    document.querySelector(".stack-entry.next")?.scrollIntoView({ block: "nearest" });
  }, [stack]);

  if (!stack) return null;
  const run = (action: () => Promise<unknown>) => () => {
    action().catch((err) => setError(String(err)));
  };
  const pasteRest = async () => {
    const result = await pasteRestOfStack();
    if (result.outcome === "copiedOnly") {
      setError(`Copied. Press ${commandKey("V")} to paste.`);
    }
  };

  const { entries } = stack;
  const pasted = entries.filter((e) => e.state === "pasted").length;
  const finished = entries.length > 0 && pasted === entries.length;
  return (
    <main className="stack-window">
      <header data-tauri-drag-region>
        <BirdIcon />
        <h1 data-tauri-drag-region>Paste Stack</h1>
        <button type="button" aria-label="Close the stack" onClick={run(closeStack)}>
          <LineIcon name="close" size={14} />
        </button>
      </header>
      <p role="status">{error ?? hint(stack, pasted)}</p>
      <ol>
        {entries.map((entry, i) => (
          <Entry key={i} entry={entry} number={i + 1} />
        ))}
      </ol>
      <footer>
        {!stack.trusted ? (
          <button type="button" className="pill primary" onClick={run(openAccessibilitySettings)}>
            Open settings
          </button>
        ) : pasted === 0 ? (
          <label>
            Order
            <select
              value={stack.lastFirst ? "last" : "first"}
              onChange={(e) => run(() => setStackOrder(e.target.value === "last"))()}
            >
              <option value="first">First copied first</option>
              <option value="last">Last copied first</option>
            </select>
          </label>
        ) : (
          <button type="button" className="pill" onClick={run(restartStack)}>
            Start again
          </button>
        )}
        {stack.trusted && entries.length > 0 && !finished && (
          <button type="button" className="pill primary" onClick={run(pasteRest)}>
            {pasted === 0 ? "Paste all" : "Paste rest"}
          </button>
        )}
        {finished && <span>Closing…</span>}
      </footer>
    </main>
  );
}
