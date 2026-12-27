import { useEffect, useRef, useState } from "react";
import type { Settings, SettingsView } from "../settingsApi";
import { useSave } from "../hooks/useSettings";
import { ErrorRow, Row } from "./settingsControls";

interface LimitProps {
  label: string;
  unit: string;
  setting: "maxAgeDays" | "maxItems";
  value: number;
}

/**
 * A number saved on Enter. Leaving the field saves only a higher one: a lower
 * limit deletes items at once, and the number may be half typed.
 */
function Limit({ label, unit, setting, value }: LimitProps) {
  const [text, setText] = useState(String(value));
  const { error, setError, save } = useSave();
  // The number being saved, until it comes back as `value`.
  const saving = useRef<number | null>(null);
  useEffect(() => {
    saving.current = null;
    setText(String(value));
  }, [value]);

  const commit = async (entered: boolean) => {
    const number = Number(text);
    if (text.trim() === "" || !Number.isSafeInteger(number)) {
      setError("Enter a whole number.");
    } else if (number === value) {
      setError(null);
    } else if (number === saving.current) {
      return;
    } else if (!entered && number < value) {
      setError("Press Enter to save. Items over the limit will be deleted.");
    } else {
      saving.current = number;
      const patch: Partial<Settings> = { [setting]: number };
      if (!(await save(patch))) saving.current = null;
    }
  };

  return (
    <>
      <Row label={label}>
        <label className="limit">
          <input
            type="number"
            min="1"
            aria-label={`${label}, ${unit}`}
            aria-invalid={!!error}
            value={text}
            onChange={(e) => setText(e.target.value)}
            onBlur={() => void commit(false)}
            onKeyDown={(e) => {
              if (e.key === "Enter") void commit(true);
            }}
          />
          {unit}
        </label>
      </Row>
      <ErrorRow error={error} />
    </>
  );
}

export function LimitSettings({ settings }: { settings: SettingsView }) {
  return (
    <section className="group">
      <Limit
        label="Keep items for"
        unit="days"
        setting="maxAgeDays"
        value={settings.maxAgeDays}
      />
      <Limit label="Keep at most" unit="items" setting="maxItems" value={settings.maxItems} />
      <div className="group-note">Pinned items are always kept.</div>
    </section>
  );
}
