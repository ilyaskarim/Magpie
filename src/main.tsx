import React from "react";
import ReactDOM from "react-dom/client";
import "@fontsource-variable/figtree";
import { appName, windowLabel } from "./api";
import { AppNameContext } from "./appName";
import { ListWindow } from "./components/ListWindow";
import { PreviewWindow } from "./components/PreviewWindow";
import { StackWindow } from "./components/StackWindow";
import "./styles/base.css";
import "./styles/preview.css";
import "./styles/list.css";
import "./styles/settings.css";
import "./styles/organize.css";
import "./styles/stack.css";

const WINDOWS: Record<string, () => React.ReactNode> = {
  main: ListWindow,
  preview: PreviewWindow,
  stack: StackWindow,
};

async function start() {
  const name = (await appName().catch(() => "")) || "This app";
  const Window = WINDOWS[windowLabel()];
  ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
    <React.StrictMode>
      <AppNameContext value={name}>
        <Window />
      </AppNameContext>
    </React.StrictMode>,
  );
}

void start();
