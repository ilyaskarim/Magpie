import { useState } from "react";
import {
  dismissAccessibilityPrompt,
  openAccessibilitySettings,
  requestAccessibility,
} from "../api";
import { useAppName } from "../appName";

interface Props {
  /** The system prompt was already shown once; open the pane instead. */
  asked: boolean;
  /** Called once the user has chosen; the prompt then goes away. */
  onDone: () => void;
}

/**
 * First-run explainer for the macOS Accessibility permission, which Magpie
 * needs to paste into other apps. Without it, items are still copied.
 */
export function PermissionPrompt({ asked, onDone }: Props) {
  const name = useAppName();
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const open = async () => {
    setBusy(true);
    setError(null);
    try {
      // The system prompt (which has its own "Open System Settings" button)
      // the first time; afterwards go straight to the pane.
      if (asked) {
        await openAccessibilitySettings();
      } else {
        await requestAccessibility();
      }
      onDone();
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const later = async () => {
    setError(null);
    try {
      await dismissAccessibilityPrompt();
    } catch (err) {
      // Not being able to remember the choice is not worth blocking on.
      console.error(err);
    }
    onDone();
  };

  return (
    <section className="permission" aria-labelledby="permission-title">
      <div className="permission-text">
        <h2 id="permission-title">Paste with one key</h2>
        <p>
          Allow Accessibility and {name} pastes straight into the app you were using. Without it,{" "}
          {name} copies the item and you press ⌘V yourself.
        </p>
        {asked && (
          <p>
            Already on? Select {name} in the list, remove it with the − button and add it again. It
            may belong to an older version.
          </p>
        )}
        {error && (
          <p className="error-text" role="alert">
            {error}
          </p>
        )}
      </div>
      <div className="permission-actions">
        <button type="button" className="pill primary" onClick={open} disabled={busy}>
          Open settings
        </button>
        <button type="button" className="pill" onClick={later} disabled={busy}>
          Not now
        </button>
      </div>
    </section>
  );
}
