// The page's service worker: tazuna opens at once and without a network (what it shows then is kept in keep.ts), and says
// what the computer told it while nobody looked (src/phone/push.rs). Built with the names of the page's files (vite.config.ts).
import { get } from "./keep";
import { pageAsks, type Asked } from "../src/lib/onpage";
import { asks, isShell, writes, type Goes } from "./say";

declare const FILES: string[];
declare const BUILD: string;
const me = self as unknown as ServiceWorkerGlobalScope, KEPT = `page ${BUILD}`;

me.addEventListener("install", (e) => e.waitUntil(caches.open(KEPT).then((c) => c.addAll(FILES.map((f) => new Request(f, { cache: "reload" })))).then(() => me.skipWaiting())));
me.addEventListener("activate", (e) => e.waitUntil(caches.keys().then((all) => Promise.all(all.filter((k) => k !== KEPT).map((k) => caches.delete(k)))).then(() => me.clients.claim())));
me.addEventListener("fetch", (e) => {
  const u = new URL(e.request.url), path = e.request.mode === "navigate" ? "/" : u.pathname;
  if (e.request.method !== "GET" || u.origin !== location.origin || (!FILES.includes(path) && !path.startsWith("/assets/"))) return;
  e.respondWith(caches.open(KEPT).then(async (c) => {
    const had = await c.match(path), r = had ?? (await fetch(e.request));
    // (a piece of the page that was not needed until now: its name says what is in it, so it is kept)
    if (!had && r.ok && path.startsWith("/assets/")) await c.put(path, r.clone()).catch(() => {});
    return r;
  }));
});

/** What the computer tells: `k` is ask, done or low. `p`: the name this phone has there. */
type Told = { k?: string; p?: string; pc?: string; c?: string; d?: string; n?: number; t?: string; b?: string; ok?: boolean; tool?: string; q?: string | null; plan?: boolean; page?: Asked | null; what?: string; pct?: number | null; left?: number | null; reset?: number | null };

const line = (t = "") => t.replace(/[#*_`>]+/g, "").replace(/[\s⏎]+/g, " ").trim(), file = (p: string) => p.replace(/[\\/]+$/, "").split(/[\\/]/).pop() || p;
const at = (sec: number) => { const d = new Date(sec * 1000), days = (d.getTime() - Date.now()) / 86_400_000; return `${days > 0.9 ? `${d.toLocaleDateString([], { weekday: "long" })} ` : ""}${d.toLocaleTimeString([], { hour: "numeric", minute: "2-digit" })}`; };
/** `pc`: which computer says it, where this phone has several. */
function words(m: Told, pc: string): [title: string, body: string] {
  if (m.k === "ask") {
    const on = m.page && pageAsks(m.page, m.what ?? "", false, true);
    if (on) return [on.title, [m.page!.kind === "site" ? on.sites : on.note, `${m.t || "New conversation"}${pc && `, on ${pc}`}`].filter(Boolean).join("\n")];
    const what = m.q || m.plan ? "" : isShell(m.tool ?? "") ? line(m.what) : writes(m.tool ?? "") ? file(m.what ?? "") : line(m.what);
    return [asks(m.tool ?? "", m.q, m.plan), [what.slice(0, 200), `${m.t || "New conversation"}${pc && `, on ${pc}`}`].filter(Boolean).join("\n")];
  }
  if (m.k === "done") return [m.t || "tazuna is done", [(m.ok === false ? `It ended before it was done. ${line(m.b)}` : line(m.b) || "Done").trim(), pc && `On ${pc}`].filter(Boolean).join("\n")];
  if (m.k === "low" && m.pct != null) return [`${m.t}: ${Math.round(m.pct)}% used`, m.reset ? `It starts again at ${at(m.reset)}.` : m.pct >= 95 ? "Almost used up." : "It is running low."];
  if (m.k === "low" && m.left != null) return [m.left > 0 ? `${m.t}: $${m.left.toFixed(2)} left` : `${m.t}: the balance is used up`, "Requests to it stop when it is used up."];
  return [m.t || "tazuna", line(m.b) || "Something is new on your computer."];
}

// (each push has to show something: a browser that saw one do nothing takes the permission away)
me.addEventListener("push", (e) => e.waitUntil((async () => {
  let m: Told = {};
  try { m = e.data?.json() ?? {}; } catch { /* of a tazuna this page does not know yet */ }
  const pcs = (await get<unknown[]>("pcs").catch(() => null)) ?? [], [title, body] = words(m, pcs.length > 1 ? m.pc ?? "" : "");
  const data: Goes = { p: m.p, c: m.c || undefined, d: m.d, use: m.k === "low" };
  const more = { body, tag: `${m.p} ${m.c || m.t}`, renotify: true, icon: "/icon-192.png", badge: "/badge.png", data };
  await me.registration.showNotification(title, more);
  if (m.n != null) await (m.n ? me.navigator.setAppBadge?.(m.n) : me.navigator.clearAppBadge?.())?.catch(() => {});
})()));

me.addEventListener("notificationclick", (e) => {
  e.notification.close();
  const go = (e.notification.data ?? {}) as Goes;
  e.waitUntil(me.clients.matchAll({ type: "window", includeUncontrolled: true }).then((all) => {
    if (!all[0]) return me.clients.openWindow(`/#o=${encodeURIComponent(JSON.stringify(go))}`);
    all[0].postMessage({ go });
    return all[0].focus();
  }));
});
