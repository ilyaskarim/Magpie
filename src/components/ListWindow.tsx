import { useCallback, useState } from "react";
import type { ShownView } from "../api";
import { useMagpie } from "../hooks/useMagpie";
import { Editor } from "./Editor";
import { HistoryTab } from "./HistoryTab";
import { LineIcon, PinIcon } from "./icons";
import { SettingsTab } from "./SettingsTab";

/** The window under the tray icon: history, lists and settings. */
export function ListWindow() {
  const [showSettings, setShowSettings] = useState(false);
  const onShown = useCallback((view: ShownView) => setShowSettings(view === "settings"), []);
  const magpie = useMagpie(!showSettings, onShown);
  const { history, editing } = magpie;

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
      label: "Lists",
      icon: <PinIcon />,
      current: !showSettings && history.view !== "all",
      open: () => {
        setShowSettings(false);
        if (history.view === "all") history.showView("pinned");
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
      {showSettings ? (
        <SettingsTab settings={magpie.settings} />
      ) : editing ? (
        <Editor key={editing.id} magpie={magpie} item={editing} />
      ) : (
        <HistoryTab magpie={magpie} />
      )}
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
