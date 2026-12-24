import { createRoot } from "react-dom/client";
import "./style.css";
import { app, useApp, type Place } from "./app";
import { Edge } from "./bits";
import { Home, Search } from "./home";
import { In, Stay } from "./move";
import { iPhone, linked, Pair } from "./pair";
import { Review } from "./review";
import { Sheets } from "./sheets";
import type { Goes } from "./say";
import { Talk } from "./talk";

function App() {
  const a = useApp(), p = a.at;
  if (!a.ready) return null;
  // (a conversation begun here gets the computer's name for it once it has one: the same screen)
  const key = p.page === "talk" || p.page === "review" ? `${p.page}` : p.page;
  return (<>
    <Stay><In key={key} way="page" as="section" className="page">{p.page === "home" ? <Home /> : p.page === "search" ? <Search /> : p.page === "pair" ? <Pair /> : p.page === "talk" ? <Talk c={p.c} dir={p.dir} /> : "c" in p && <Review c={p.c} />}</In></Stay>
    <Edge />
    <Sheets />
    <div className="toasts" aria-live="polite"><Stay>{a.toast && <In key={a.toast.n} way="rise" className="toast">{a.toast.text}</In>}</Stay></div>
  </>);
}

// back: the arrow, a swipe from the edge, Android's button. A swipe has shown the page going already: it does not go twice
let edge = 0;
addEventListener("touchstart", (e) => { if (e.touches[0].clientX < 30 || e.touches[0].clientX > innerWidth - 30) edge = Date.now(); }, { passive: true });
addEventListener("popstate", (e) => {
  if (app.over) { app.over(); history.pushState(app.at, ""); return; }
  if (app.sheet) { app.set({ sheet: null }); history.pushState(app.at, ""); return; }
  const at = (e.state as Place | null)?.page ? (e.state as Place) : ({ page: app.pc ? "home" : "pair" } as Place), swiped = Date.now() - edge < 900 && /iPhone|iPad/.test(navigator.userAgent);
  app.go(at, swiped ? "" : "back", false);
});
addEventListener("online", () => app.again());
document.addEventListener("visibilitychange", () => {
  const on = document.visibilityState === "visible";
  // (a newer page came meanwhile: it takes over where this one was)
  if (on && newer) { sessionStorage.setItem("at", JSON.stringify(app.at)); return location.reload(); }
  app.seen(on);
});
addEventListener("pagehide", () => app.keep());

// the page is as high as what the keyboard leaves of the screen
const fit = () => { const v = window.visualViewport; if (v) { document.documentElement.style.setProperty("--h", `${v.height}px`); document.documentElement.classList.toggle("keys", v.height < innerHeight - 120); if (v.offsetTop) scrollTo(0, 0); } };
window.visualViewport?.addEventListener("resize", fit);
window.visualViewport?.addEventListener("scroll", fit);
fit();

document.documentElement.classList.toggle("ios", iPhone);

// what puts it on the Home Screen: an iPhone opens the page there as it was, with the code of its link still to be used
document.head.append(Object.assign(document.createElement("link"), { rel: "manifest", href: iPhone ? "/iphone.webmanifest" : "/app.webmanifest" }));

let newer = false;
if ("serviceWorker" in navigator && import.meta.env.PROD) {
  const had = !!navigator.serviceWorker.controller;
  void navigator.serviceWorker.register("/sw.js").catch(() => {});
  navigator.serviceWorker.addEventListener("controllerchange", () => { newer = had; });
  // a notification was tapped (sw.ts), here or before there was a page
  navigator.serviceWorker.addEventListener("message", (e) => { if (e.data?.go) void app.goes(e.data.go as Goes); });
}
const tapped = (): Goes | null => { try { return JSON.parse(new URLSearchParams(location.hash.slice(1)).get("o") ?? "null"); } catch { return null; } };
const was = (): Place | null => { try { return JSON.parse(sessionStorage.getItem("at") ?? "null"); } catch { return null; } finally { sessionStorage.removeItem("at"); } };

const go = tapped(), at = was();
history.replaceState(null, "", go ? "/" : undefined);
createRoot(document.getElementById("app")!).render(<App />);
void app.start().then(() => {
  if (linked() && app.pcs.length === 0) app.set({ at: { page: "pair" } });
  else if (go) void app.goes(go, "");
  else if (at && "c" in at && app.pc) app.go(at, "", true);
});

