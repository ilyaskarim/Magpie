import { useCallback, useState } from "react";
import type { ShownView } from "../api";
import { useMagpie } from "../hooks/useMagpie";
import { HistoryTab } from "./HistoryTab";
import { LineIcon, PinIcon } from "./icons";
import { SettingsTab } from "./SettingsTab";

/** The window under the tray icon: history, pinned items and settings. */
export function ListWindow() {
  const [showSettings, setShowSettings] = useState(false);
  const onShown = useCallback((view: ShownView) => setShowSettings(view === "settings"), []);
  const magpie = useMagpie(!showSettings, onShown);
  const { history } = magpie;

  const tabs = [
    {
      label: "History",
      icon: <LineIcon name="history" />,
      current: !showSettings && history.view === "all",
      open: () => {
        setShowSettings(false);
        history.showView("all");
      },
    },
    {
      label: "Pinned",
      icon: <PinIcon />,
      current: !showSettings && history.view === "pinned",
      open: () => {
        setShowSettings(false);
        history.showView("pinned");
      },
    },
    {
      label: "Settings",
      icon: <LineIcon name="settings" />,
      current: showSettings,
      open: () => {
        magpie.paste.cancelReturn();
        setShowSettings(true);
      },
    },
  ];

  return (
    <main className="list-window">
      {showSettings ? <SettingsTab settings={magpie.settings} /> : <HistoryTab magpie={magpie} />}
      <nav className="tabs">
        {tabs.map((tab) => (
          <button
            key={tab.label}
            type="button"
            aria-current={tab.current ? "page" : undefined}
            // While browsing, keep focus in the search box. In settings a
            // click must take it, so that a field being edited is saved.
            onMouseDown={(e) => {
              if (!showSettings) e.preventDefault();
            }}
            onClick={tab.open}
          >
            {tab.icon}
            {tab.label}
          </button>
        ))}
      </nav>
    </main>
  );
}
