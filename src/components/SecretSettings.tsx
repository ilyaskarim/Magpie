import type { Secrets, SettingsView } from "../settingsApi";
import { useSave } from "../hooks/useSettings";
import { ErrorRow, Row } from "./settingsControls";

const CHOICES: [Secrets, string][] = [
  ["after1Min", "Delete after 1 minute"],
  ["after5Min", "Delete after 5 minutes"],
  ["after10Min", "Delete after 10 minutes"],
  ["after30Min", "Delete after 30 minutes"],
  ["never", "Never save"],
  ["keep", "Keep like everything else"],
];

/** What happens to copies that are likely passwords, keys or card numbers. */
export function SecretSettings({ settings }: { settings: SettingsView }) {
  const { error, save } = useSave();
  return (
    <section className="group">
      <Row label="Passwords and keys">
        <select
          aria-label="Passwords and keys"
          value={settings.secrets}
          onChange={(e) => void save({ secrets: e.target.value as Secrets })}
        >
          {CHOICES.map(([value, label]) => (
            <option key={value} value={value}>
              {label}
            </option>
          ))}
        </select>
      </Row>
      <ErrorRow error={error} />
      <div className="group-note">
        For what you copy from now on. Magpie recognises likely passwords, keys and card numbers
        on this computer, but can miss some. Pin an item or add it to a list to keep it.
      </div>
    </section>
  );
}
