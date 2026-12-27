import { useCallback, useEffect, useState } from "react";
import { onSettingsChanged, onWindowShown } from "../api";
import { getSettings, updateSettings, type Settings, type SettingsView } from "../settingsApi";

/** The current settings, refetched on every change; null until loaded. */
export function useSettings(): SettingsView | null {
  const [settings, setSettings] = useState<SettingsView | null>(null);
  useEffect(() => {
    // Two changes in a row: only the latest answer counts.
    let latest = 0;
    const load = () => {
      const seq = ++latest;
      getSettings()
        .then((s) => {
          if (seq === latest) setSettings(s);
        })
        .catch(console.error);
    };
    load();
    const listening = onSettingsChanged(load);
    // Some can change outside Magpie, such as "Open at login".
    const shown = onWindowShown(load);
    return () => {
      latest = -1;
      for (const l of [listening, shown]) l.then((off) => off()).catch(() => {});
    };
  }, []);
  return settings;
}

/**
 * Saves settings and keeps the error of the last attempt, for the group of
 * controls that shows it. Resolves to whether the change was accepted.
 */
export function useSave() {
  const [error, setError] = useState<string | null>(null);
  const save = useCallback(async (patch: Partial<Settings>) => {
    try {
      await updateSettings(patch);
      setError(null);
      return true;
    } catch (err) {
      setError(String(err));
      return false;
    }
  }, []);
  return { error, setError, save };
}
