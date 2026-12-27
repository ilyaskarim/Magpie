import React from "react";
import ReactDOM from "react-dom/client";
import "@fontsource-variable/figtree";
import { appName, windowLabel } from "./api";
import { AppNameContext } from "./appName";
import { ListWindow } from "./components/ListWindow";
import { PreviewWindow } from "./components/PreviewWindow";
import "./styles/base.css";
import "./styles/preview.css";
import "./styles/list.css";
import "./styles/settings.css";

async function start() {
  const name = (await appName().catch(() => "")) || "This app";
  ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
    <React.StrictMode>
      <AppNameContext value={name}>
        {windowLabel() === "preview" ? <PreviewWindow /> : <ListWindow />}
      </AppNameContext>
    </React.StrictMode>,
  );
}

void start();
