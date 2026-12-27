import { useState } from "react";
import { useSave } from "../hooks/useSettings";
import { IS_MAC } from "../platform";
import { ErrorRow } from "./settingsControls";

export function IgnoredApps({ apps }: { apps: string[] }) {
  const [name, setName] = useState("");
  const { error, save } = useSave();

  const add = async () => {
    if (!name.trim()) return;
    // The backend trims names and drops repeated ones.
    if (await save({ ignoredApps: [...apps, name] })) setName("");
  };

  return (
    <section className="group ignored-apps">
      <h2>Ignored apps</h2>
      <p>
        {IS_MAC
          ? "Copies from these apps are never saved."
          : "Ignoring apps does not work on Windows yet."}
      </p>
      {apps.map((app) => (
        <div key={app} className="ignored-app">
          <span>{app}</span>
          <button
            type="button"
            aria-label={`Stop ignoring ${app}`}
            onClick={() => void save({ ignoredApps: apps.filter((a) => a !== app) })}
          >
            Remove
          </button>
        </div>
      ))}
      {IS_MAC && (
        <div className="add-app">
          <input
            type="text"
            aria-label="App to ignore"
            placeholder="App name"
            value={name}
            onChange={(e) => setName(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter" && !e.nativeEvent.isComposing) void add();
            }}
          />
          <button type="button" className="pill" onClick={() => void add()}>
            Add
          </button>
        </div>
      )}
      <ErrorRow error={error} />
    </section>
  );
}
