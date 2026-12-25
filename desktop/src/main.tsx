import { invoke } from "@tauri-apps/api/core";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import App from "./App";
import "./builtins";
import { applyLooks, installExits, installMenus, installTiles, installTooltips } from "./lib/chrome";
import { installCopy } from "./lib/copy";
import { Guard } from "./lib/slots";
import { WindowStopped } from "./components/Stopped";
import { inTauri } from "./lib/tazuna";
import "./styles.css";

// the page says it runs, and any script error, on the app's stderr (a terminal, a CI log): a blank window is otherwise
// silent
if (inTauri) {
  const log = (msg: string) => invoke("ui_log", { msg }).catch(() => {});
  window.addEventListener("error", (e) => log(`error: ${e.message} (${e.filename}:${e.lineno})`));
  window.addEventListener("unhandledrejection", (e) => log(`unhandled: ${String(e.reason)}`));
  log("loaded");
}

applyLooks();
installTooltips();
installExits();
installMenus();
installTiles();
installCopy();
createRoot(document.getElementById("root")!).render(<StrictMode><Guard id="window" source="tazuna" fallback={() => <WindowStopped />}><App /></Guard></StrictMode>);
