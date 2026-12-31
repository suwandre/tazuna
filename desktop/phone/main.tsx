import { useEffect, useMemo } from "react";
import { createRoot } from "react-dom/client";
import { ChatsCtx, OPEN_EARLIER, useAsked, type ChatRef, type OpenEarlier } from "../src/lib/chats";
import "./style.css";
import { app, useApp, type Place } from "./app";
import { Edge, folderOf, when } from "./bits";
import { Home, openTalk, Search } from "./home";
import { In, Stay } from "./move";
import { iPhone, linked, Pair, putsOn } from "./pair";
import { Review } from "./review";
import { Sheets } from "./sheets";
import type { Goes } from "./say";
import { Talk } from "./talk";

/** The chats words can name by their IDs, with their folders: those of the list, and the ones the computer was asked for. */
function useChats() {
  const list = useApp().home?.list, { found } = useAsked();
  const dirs = useMemo(() => new Map<string, string>(), [list, found]);
  const chats = useMemo(() => {
    const all = new Map<string, ChatRef>(), add = (handle: string | null | undefined, id: string, title: string, dir: string, at: number) => { if (!handle || all.has(handle)) return; const f = folderOf(dir); dirs.set(handle, dir); all.set(handle, { handle, id, title, place: f === "Chat" ? "" : f, when: when(at * 1000) }); };
    for (const r of list ?? []) add(r.handle, r.id, r.title, r.dir, r.at);
    for (const r of found.values()) add(r.handle, r.id, r.first.split("\n")[0], r.dir, r.last_at);
    return all;
  }, [list, found]);
  // a tap on one
  useEffect(() => {
    const open = (e: Event) => {
      const { handle } = (e as CustomEvent<OpenEarlier>).detail, c = chats.get(handle);
      if (c) openTalk(c.id, dirs.get(handle)!);
    };
    addEventListener(OPEN_EARLIER, open);
    return () => removeEventListener(OPEN_EARLIER, open);
  }, [chats]);
  return chats;
}

function App() {
  const a = useApp(), p = a.at, chats = useChats();
  if (!a.ready) return null;
  // (a conversation begun here gets the computer's name for it once it has one: the same screen)
  const key = `${a.pc?.id ?? ""}:${p.page}`;
  return (<ChatsCtx.Provider value={chats}>
    <Stay><In key={key} way="page" as="section" className="page" inert={!!a.sheet}>{p.page === "home" ? <Home /> : p.page === "search" ? <Search /> : p.page === "pair" ? <Pair /> : p.page === "talk" ? <Talk c={p.c} dir={p.dir} /> : "c" in p && a.pc && <Review key={p.c} c={p.c} pc={a.pc.id} dir={p.dir} />}</In></Stay>
    <Edge dim={!!a.sheet} />
    <Sheets />
    <div className="toasts" aria-live="polite"><Stay>{a.toast && <In key={a.toast.n} way="rise" className="toast">{a.toast.text}</In>}</Stay></div>
  </ChatsCtx.Provider>);
}

// back: the arrow, a swipe from the edge, Android's button. A swipe has shown the page going already: it does not go twice
let edge = 0;
addEventListener("touchstart", (e) => { if (e.touches[0].clientX < 30 || e.touches[0].clientX > innerWidth - 30) edge = Date.now(); }, { passive: true });
addEventListener("popstate", (e) => {
  if (app.over) { app.over(); history.pushState({ ...app.at, pc: app.pc?.id }, ""); return; }
  if (app.sheet) { app.set({ sheet: null }); history.pushState({ ...app.at, pc: app.pc?.id }, ""); return; }
  const state = e.state as (Place & { pc?: string }) | null;
  const at: Place = state?.page && (!("c" in state) || state.pc === app.pc?.id && !!state.pc) ? state : { page: app.pc ? "home" : "pair" };
  const swiped = Date.now() - edge < 900 && /iPhone|iPad/.test(navigator.userAgent);
  app.go(at, swiped ? "" : "back", false);
});
addEventListener("online", () => app.again());
document.addEventListener("visibilitychange", () => {
  const on = document.visibilityState === "visible";
  if (on) { came = Date.now(); touched = false; if (renewed()) return; look(); }
  app.seen(on);
});
addEventListener("pagehide", () => app.keep());

// the page is as high as what the keyboard leaves of the screen
const root = document.documentElement;
let tall = 0, wide = 0;
const fit = () => {
  const v = window.visualViewport;
  if (!v) return;
  // (some browsers shrink the whole page for the keyboard, not only what is seen of it: held against its height without one)
  if (innerWidth !== wide) [wide, tall] = [innerWidth, 0];
  tall = Math.max(tall, innerHeight);
  root.style.setProperty("--h", `${v.height}px`);
  root.classList.toggle("keys", v.height < tall - 120);
  if (v.offsetTop) scrollTo(0, 0);
};
window.visualViewport?.addEventListener("resize", fit);
window.visualViewport?.addEventListener("scroll", fit);
addEventListener("resize", fit);
fit();

root.classList.toggle("ios", iPhone);

// what puts it on the Home Screen: an iPhone opens the page there as it was, with the code of its link still to be used
document.head.append(Object.assign(document.createElement("link"), { rel: "manifest", href: iPhone ? "/iphone.webmanifest" : "/app.webmanifest" }));

// A newer page: looked for at the start, whenever the user comes back (an app on the Home Screen is not loaded again for
// that, and kept its old page for days), and when the computer is there again, as after an update. It takes over where this
// one was, at once while nothing was touched yet, else when the user comes back; not while a picture is held or a code is being
// used, which it would not know.
let newer = false, came = Date.now(), touched = false, reg: ServiceWorkerRegistration | undefined;
const look = () => void reg?.update().catch(() => {});
const renewed = () => {
  if (putsOn() && newer) { location.reload(); return true; }
  if (!newer || app.at.page === "pair" || app.making || Object.values(app.atts).some((a) => a.length)) return false;
  sessionStorage.setItem("at", JSON.stringify({ ...app.at, pc: app.pc?.id }));
  location.reload();
  return true;
};
for (const e of ["pointerdown", "keydown"]) addEventListener(e, () => { touched = true; }, { capture: true, passive: true });
if ("serviceWorker" in navigator && import.meta.env.PROD) {
  let had = !!navigator.serviceWorker.controller;
  navigator.serviceWorker.register("/sw.js").then((r) => { reg = r; }, () => {});
  navigator.serviceWorker.addEventListener("controllerchange", () => { newer = had; had = true; if (putsOn() || !touched && Date.now() - came < 6000 && document.visibilityState === "visible") renewed(); });
  let was = app.state;
  app.watch(() => { if (app.state !== was) { was = app.state; if (was === "on") look(); } });
  // a notification was tapped (sw.ts), here or before there was a page
  navigator.serviceWorker.addEventListener("message", (e) => { if (e.data?.go) void app.goes(e.data.go as Goes); });
}
const tapped = (): Goes | null => { try { return JSON.parse(new URLSearchParams(location.hash.slice(1)).get("o") ?? "null"); } catch { return null; } };
const was = (): (Place & { pc?: string }) | null => { try { return JSON.parse(sessionStorage.getItem("at") ?? "null"); } catch { return null; } finally { sessionStorage.removeItem("at"); } };

const go = tapped(), at = was();
history.replaceState(null, "", go ? "/" : undefined);
createRoot(document.getElementById("app")!).render(<App />);
void app.start().then(() => {
  if (linked() && app.pcs.length === 0) app.set({ at: { page: "pair" } });
  else if (go) void app.goes(go, "");
  else if (at && "c" in at && app.pc && at.pc === app.pc.id) {
    if (at.page === "review") app.go({ ...at, page: "talk" }, "", true);
    app.go(at, "", true);
  }
});

