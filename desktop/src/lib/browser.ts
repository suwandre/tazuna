// The browser of the work panel (its Browser tab, components/Browser.tsx): one page for each conversation, the user's and the
// agent's together. The page itself is the system's own web view, laid over the tab's frame by the shell; here is what the
// window knows of it (`tazuna-browser` events) and what it asks for (`browser` calls). How it is said: lib/onpage.ts.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useSyncExternalStore } from "react";
import type { Picked } from "./onpage";
import { toast } from "./toast";

export type PageSize = "fit" | "phone" | "tablet" | "desktop";
export const SIZES: Record<PageSize, { name: string; w?: number; h?: number }> = { fit: { name: "As wide as the panel" }, phone: { name: "Phone", w: 390, h: 760 }, tablet: { name: "Tablet", w: 820, h: 1100 }, desktop: { name: "Desktop", w: 1280, h: 860 } };
/** Whose the page is now: yours, the agent's at work, yours after you took it over, yours to sign in, or nobody's until you
 * answered a question. */
export type Holder = "you" | "agent" | "taken" | "login" | "asks";
export type Site = { host: string; may: "ask" | "always"; signedIn: boolean; local?: boolean };
export type Page = {
  /** empty: nothing open */ url: string; title: string; loading: boolean; /** why it did not open, in words ("" where it did) */ failed: string; back: boolean; forward: boolean; holder: Holder;
  /** what the agent does on it right now ("Reading the page") */ doing: string;
  size: PageSize; /** whether it plays something that is heard, or the user wants no sound of it */ sound?: "" | "on" | "off"; picking: boolean; picks: Picked[];
  servers: { url: string; what: string }[]; lately: { url: string; title: string }[]; sites: Site[];
  /** the sites opened in this conversation, in the order they came, each on the page it was left on (or why it did not open) */ been: Been[];
};
export type Been = { url: string; title: string; failed: string };
export const BLANK: Page = { url: "", title: "", loading: false, failed: "", back: false, forward: false, holder: "you", doing: "", size: "fit", picking: false, picks: [], servers: [], lately: [], sites: [], been: [] };

const pages = new Map<string, Page>(), ears = new Set<() => void>(); let shown: string | null = null;
const tell = () => ears.forEach((f) => f());
listen<{ tid: string; page: Page }>("tazuna-browser", (e) => { pages.set(e.payload.tid, e.payload.page); tell(); }).catch(() => {});
const subscribe = (f: () => void) => { ears.add(f); return () => { ears.delete(f); }; };
/** Whether this conversation's page is in sight: a question about a place on it then marks it there, and else shows a picture. */
export const usePageShown = (tid?: string): boolean => useSyncExternalStore(subscribe, () => !!tid && shown === tid);
export const pageShown = (tid: string | null) => { if (shown !== tid) { shown = tid; tell(); } };
/** A picture of the page in its frame, while something of the window's lies over it: the page itself is over all the window
 * draws, so it goes for as long. While the agent works there new ones follow (web.rs `renew`), each shown once it can be drawn:
 * the frame is never empty between two. */
const stills = new Map<string, string>(), latest = new Map<string, string | null>();
listen<{ tid: string; src: string | null }>("tazuna-browser-still", ({ payload: { tid, src } }) => {
  latest.set(tid, src);
  const put = () => { if (latest.get(tid) !== src) return; if (src) stills.set(tid, src); else { stills.delete(tid); latest.delete(tid); } tell(); };
  if (!src || !stills.has(tid)) return put();
  const next = new Image(); next.src = src; next.decode().then(put, put);
}).catch(() => {});
export const useStill = (tid: string): string | undefined => useSyncExternalStore(subscribe, () => stills.get(tid));
/** A file a page sent, kept in the downloads folder. */
listen<{ path: string | null; ok: boolean }>("tazuna-browser-saved", ({ payload: { path, ok } }) => { const name = path?.split(/[\\/]/).pop(); toast(ok && name ? `${name} is in your downloads` : "The page's file could not be saved", { kind: ok ? "ok" : "error" }); }).catch(() => {});
/** One of the window's shortcuts, pressed while the keyboard was in the page (Windows, Linux): as if pressed here. */
listen<{ key: string; shift: boolean }>("tazuna-browser-key", ({ payload: { key, shift } }) => document.body.dispatchEvent(new KeyboardEvent("keydown", { key, ctrlKey: true, shiftKey: shift, bubbles: true, cancelable: true }))).catch(() => {});
export const usePage = (tid: string): Page => useSyncExternalStore(subscribe, () => pages.get(tid) ?? BLANK);

/** Whose the page of the conversation in front is: its running step says so when you took the page over. */
let front: string | null = null;
export const pageInFront = (tid: string) => { if (front !== tid) { front = tid; tell(); } };
export const useTaken = (): string | null => useSyncExternalStore(subscribe, () => (front && pages.get(front)?.holder === "taken" ? front : null));

/** The agent opened the first page of a conversation: its Browser tab opens by itself, now or once it comes in front. */
export const onFirstPage = (f: (tid: string) => void) => { const off = listen<string>("tazuna-browser-open", (e) => f(e.payload)); return () => { off.then((g) => g()).catch(() => {}); }; };
/** The event that opens the Browser tab (a step's Watch): `window.dispatchEvent(new Event(BROWSE))`. */
export const BROWSE = "tazuna-browse";
/** What is said of a page's place, by number: a later one may arrive first. (From the clock: a window loaded anew goes on.) */
let places = Date.now();
const ask = (tid: string, msg: Record<string, unknown>) => invoke("browser", { tid, msg }).catch(() => {});
/** What the user asked for and did not get is said (an address that is none, a page that is gone). */
const said = (tid: string, msg: Record<string, unknown>) => invoke("browser", { tid, msg }).then(() => {}, (e) => { toast(String(e), { kind: "error", key: "browser" }); });
export const browser = {
  open: (tid: string) => ask(tid, { do: "state" }),
  /** then the keyboard is the page's, as in any browser, unless something of the window's has it by then */
  go: (tid: string, url: string) => said(tid, { do: "go", url }).then(() => { if (document.hasFocus() && (document.activeElement ?? document.body) === document.body && pages.get(tid)?.url) ask(tid, { do: "keys" }); }), back: (tid: string) => said(tid, { do: "back" }), forward: (tid: string) => said(tid, { do: "forward" }),
  reload: (tid: string) => said(tid, { do: "reload" }), size: (tid: string, size: PageSize) => ask(tid, { do: "size", size }), pick: (tid: string, on: boolean) => said(tid, { do: "pick", on }), unpick: (tid: string, id: string) => ask(tid, { do: "unpick", id }),
  /** its sound off, or on again */
  mute: (tid: string, on: boolean) => ask(tid, { do: "mute", on }),
  /** the page taken from the agent, and given back to it */
  take: (tid: string) => ask(tid, { do: "take" }), give: (tid: string) => ask(tid, { do: "give" }),
  site: (tid: string, host: string, may: Site["may"] | "forget") => said(tid, { do: "site", host, may }), outside: (tid: string) => said(tid, { do: "outside" }),
  /** where the page lies: the frame's box in the window, null while the tab is not shown */ place: (tid: string, box: Box | null) => ask(tid, { do: "place", n: ++places, box }),
};

/** `covered`: something of the window's lies over it. */
type Box = { x: number; y: number; w: number; h: number; r: number; zoom: number; covered: boolean };
/** Small things that may lie between the points looked at. (Snackbars keep beside the page where there is room: Toaster.) */
const FLOATS = "[role=menu], [role=listbox], [role=dialog], [role=alertdialog], [data-over-page]";
export function covered(box: HTMLElement, r: DOMRect): boolean {
  const at = [0.02, 0.26, 0.5, 0.74, 0.98], over = (e: Element) => e !== box && !box.contains(e) && !e.contains(box);
  if (at.some((x) => at.some((y) => { const e = document.elementFromPoint(r.left + x * r.width, r.top + y * r.height); return !!e && over(e); }))) return true;
  return [...document.querySelectorAll(FLOATS)].some((e) => { if (!over(e)) return false; const o = e.getBoundingClientRect(); return o.width > 0 && o.left < r.right && o.right > r.left && o.top < r.bottom && o.bottom > r.top; });
}
/** Keeps the page on its frame, told only when something changes: the frame's size, the window's, a slide or a drag (looked at
 * on every frame for as long as one runs), or something that comes to lie over it. At rest it does nothing. */
export function follow(tid: string, box: HTMLElement, how: () => { r: number; zoom: number }): () => void {
  let last = "", frame = 0, until = 0, wait = 0, looked = 0;
  const look = () => {
    frame = 0; looked = performance.now();
    // (the window's own text size: its points are the system's, times that)
    const z = Number(getComputedStyle(document.documentElement).getPropertyValue("--tz-z")) || 1, b = box.getBoundingClientRect(), { r, zoom } = how();
    if (b.width > 0) { const now: Box = { x: b.left * z, y: b.top * z, w: b.width * z, h: b.height * z, r: r * z, zoom: zoom * z, covered: covered(box, b) }, key = JSON.stringify(now); if (key !== last) { last = key; void browser.place(tid, now); } }
    if (looked < until) frame = requestAnimationFrame(look);
  };
  const soon = () => { frame ||= requestAnimationFrame(look); }, moving = () => { until = performance.now() + 450; soon(); };
  // (a reply streaming in changes the page's tree at every word: looked at 20 times a second at most)
  const changed = () => { const left = 50 - (performance.now() - looked); if (left <= 0) soon(); else wait ||= window.setTimeout(() => { wait = 0; soon(); }, left); };
  const size = new ResizeObserver(soon), tree = new MutationObserver(changed), on: [string, () => void][] = [["transitionrun", moving], ["animationstart", moving], ["resize", soon], ["scroll", soon]];
  size.observe(box); tree.observe(document.body, { subtree: true, childList: true, attributes: true, attributeFilter: ["class", "style", "open"] });
  for (const [e, f] of on) window.addEventListener(e, f, true);
  look();
  return () => { size.disconnect(); tree.disconnect(); cancelAnimationFrame(frame); clearTimeout(wait); for (const [e, f] of on) window.removeEventListener(e, f, true); void browser.place(tid, null); };
}

/** An address in two parts as the field shows it at rest: its host in ink, what follows in grey; no "https://". */
export function addressSaid(url: string): { host: string; rest: string } {
  try { const u = new URL(url); return { host: u.host, rest: `${u.pathname === "/" ? "" : u.pathname}${u.search}${u.hash}` }; } catch { return { host: url, rest: "" }; }
}
/** A site's name, as short as people say it. */
export const siteOf = (url: string): string => addressSaid(url).host.replace(/^www\./, "");
/** What was typed as an address: a port alone is this computer's, a word with a dot is a site, all else is looked up. */
export function addressOf(typed: string): string {
  const t = typed.trim();
  if (/^\d{2,5}$/.test(t)) return `http://localhost:${t}/`;
  if (/^(localhost|127\.0\.0\.1|\[::1\])(:\d+)?(\/|$)/.test(t)) return `http://${t}`;
  if (/^[a-z][a-z0-9+.-]*:\/\//i.test(t)) return t;
  if (!/\s/.test(t) && /^[^/]+\.[a-z]{2,}(:\d+)?(\/|$)/i.test(t)) return `https://${t}`;
  return `https://duckduckgo.com/?q=${encodeURIComponent(t)}`;
}
