import { createRoot } from "react-dom/client";
import "./style.css";
import { app, useApp, type Place } from "./app";
import { Home, Search } from "./home";
import { In, Stay } from "./move";
import { linked, Pair } from "./pair";
import { Review } from "./review";
import { Sheets } from "./sheets";
import { Talk } from "./talk";

function App() {
  const a = useApp(), p = a.at;
  if (!a.ready) return null;
  // (a conversation begun here gets the computer's name for it once it has one: the same screen)
  const key = p.page === "talk" || p.page === "review" ? `${p.page}` : p.page;
  return (<>
    <Stay><In key={key} way="page" as="section" className="page">{p.page === "home" ? <Home /> : p.page === "search" ? <Search /> : p.page === "pair" ? <Pair /> : p.page === "talk" ? <Talk c={p.c} dir={p.dir} /> : "c" in p && <Review c={p.c} />}</In></Stay>
    <Sheets />
    <div className="toasts" aria-live="polite"><Stay>{a.toast && <In key={a.toast.n} way="rise" className="toast">{a.toast.text}</In>}</Stay></div>
  </>);
}

// back: the arrow, a swipe from the edge, Android's button. A swipe has shown the page going already: it does not go twice
let edge = 0;
addEventListener("touchstart", (e) => { if (e.touches[0].clientX < 30 || e.touches[0].clientX > innerWidth - 30) edge = Date.now(); }, { passive: true });
addEventListener("popstate", (e) => {
  if (app.sheet) { app.set({ sheet: null }); history.pushState(app.at, ""); return; }
  const at = (e.state as Place | null)?.page ? (e.state as Place) : ({ page: app.pc ? "home" : "pair" } as Place), swiped = Date.now() - edge < 900 && /iPhone|iPad/.test(navigator.userAgent);
  app.go(at, swiped ? "" : "back", false);
});
addEventListener("online", () => app.again());
document.addEventListener("visibilitychange", () => app.seen(document.visibilityState === "visible"));
addEventListener("pagehide", () => app.keep());

// the page is as high as what the keyboard leaves of the screen
const fit = () => { const v = window.visualViewport; if (v) { document.documentElement.style.setProperty("--h", `${v.height}px`); document.documentElement.classList.toggle("keys", v.height < innerHeight - 120); if (v.offsetTop) scrollTo(0, 0); } };
window.visualViewport?.addEventListener("resize", fit);
window.visualViewport?.addEventListener("scroll", fit);
fit();

history.replaceState(null, "");
createRoot(document.getElementById("app")!).render(<App />);
void app.start().then(() => { if (linked() && app.pcs.length === 0) app.set({ at: { page: "pair" } }); });
if ("serviceWorker" in navigator && import.meta.env.PROD) void navigator.serviceWorker.register("/sw.js").catch(() => {});

