// The browser of the work panel (its Browser tab, components/Browser.tsx): one page for each conversation, the user's and the
// agent's together. The page itself is the system's own web view, laid over the tab's frame by the shell; here is what the
// window knows of it (`tazuna-browser` events) and what it asks for (`browser` calls), and how a step on a page is said.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useSyncExternalStore } from "react";

export type PageSize = "fit" | "phone" | "tablet" | "desktop";
export const SIZES: Record<PageSize, { name: string; w?: number; h?: number }> = { fit: { name: "As wide as the panel" }, phone: { name: "Phone", w: 390, h: 760 }, tablet: { name: "Tablet", w: 820, h: 1100 }, desktop: { name: "Desktop", w: 1280, h: 860 } };
/** An element picked on the page for the next message: what it is called, its tag, its size, and where it is. */
export type Picked = { id: string; name: string; tag: string; size: [number, number]; url: string };
/** Whose the page is now: yours, the agent's at work, yours after you took it over, yours to sign in, or nobody's until you
 * answered a question. */
export type Holder = "you" | "agent" | "taken" | "login" | "asks";
export type Site = { host: string; may: "ask" | "always"; signedIn: boolean; local?: boolean };
export type Page = {
  /** empty: nothing open */ url: string; title: string; loading: boolean; back: boolean; forward: boolean; holder: Holder;
  /** what the agent does on it right now ("Reading the page") */ doing: string;
  size: PageSize; picking: boolean; picks: Picked[];
  servers: { url: string; what: string }[]; lately: { url: string; title: string }[]; sites: Site[];
};
export const BLANK: Page = { url: "", title: "", loading: false, back: false, forward: false, holder: "you", doing: "", size: "fit", picking: false, picks: [], servers: [], lately: [], sites: [] };

const pages = new Map<string, Page>(), ears = new Set<() => void>(); let shown: string | null = null;
const tell = () => ears.forEach((f) => f());
listen<{ tid: string; page: Page }>("tazuna-browser", (e) => { pages.set(e.payload.tid, e.payload.page); tell(); }).catch(() => {});
const subscribe = (f: () => void) => { ears.add(f); return () => { ears.delete(f); }; };
/** Whether this conversation's page is in sight: a question about a place on it then marks it there, and else shows a picture. */
export const usePageShown = (tid?: string): boolean => useSyncExternalStore(subscribe, () => !!tid && shown === tid);
export const pageShown = (tid: string | null) => { if (shown !== tid) { shown = tid; tell(); } };
export const usePage = (tid: string): Page => useSyncExternalStore(subscribe, () => pages.get(tid) ?? BLANK);

/** Whose the page of the conversation in front is: its running step says so when you took the page over. */
let front: string | null = null;
export const pageInFront = (tid: string) => { if (front !== tid) { front = tid; tell(); } };
export const useTaken = (): string | null => useSyncExternalStore(subscribe, () => (front && pages.get(front)?.holder === "taken" ? front : null));

/** An element picked on the page, as the message carries it to the model: a line of its own after the text. */
export const pickedLine = (p: Picked): string => `[picked on the page: ${p.tag} “${p.name}”, ${p.size[0]} × ${p.size[1]} px, on ${p.url.replace(/^https?:\/\//, "")}]`;
/** A message's text without those lines, and what they name. */
export function pickedOf(text: string): { text: string; picks: { tag: string; name: string; line: string }[] } {
  const picks: { tag: string; name: string; line: string }[] = []; let rest = text;
  for (let m; (m = rest.match(/(?:^|\n+)\[picked on the page: (\S+) “([^\n]*)”, [^\n\]]*\]\s*$/)); rest = rest.slice(0, m.index)) picks.unshift({ tag: m[1], name: m[2], line: m[0].trim().slice(1, -1) });
  return { text: rest, picks };
}

/** The event that opens the Browser tab (a step's Watch, the agent's first page): `window.dispatchEvent(new Event(BROWSE))`. */
export const BROWSE = "tazuna-browse";
const ask = (tid: string, msg: Record<string, unknown>) => invoke("browser", { tid, msg }).catch(() => {});
export const browser = {
  open: (tid: string) => ask(tid, { do: "state" }), go: (tid: string, url: string) => ask(tid, { do: "go", url }), back: (tid: string) => ask(tid, { do: "back" }), forward: (tid: string) => ask(tid, { do: "forward" }),
  reload: (tid: string) => ask(tid, { do: "reload" }), size: (tid: string, size: PageSize) => ask(tid, { do: "size", size }), pick: (tid: string, on: boolean) => ask(tid, { do: "pick", on }), unpick: (tid: string, id: string) => ask(tid, { do: "unpick", id }),
  /** the page taken from the agent, and given back to it */
  take: (tid: string) => ask(tid, { do: "take" }), give: (tid: string) => ask(tid, { do: "give" }),
  site: (tid: string, host: string, may: Site["may"] | "forget") => ask(tid, { do: "site", host, may }), outside: (tid: string) => ask(tid, { do: "outside" }),
  /** where the page lies: the frame's box in the window, null while the tab is not shown */
  place: (tid: string, box: { x: number; y: number; w: number; h: number; r: number; zoom: number } | null) => ask(tid, { do: "place", box }),
};

/** An address in two parts as the field shows it at rest: its host in ink, what follows in grey; no "https://". */
export function addressSaid(url: string): { host: string; rest: string } {
  try { const u = new URL(url); return { host: u.host, rest: `${u.pathname === "/" ? "" : u.pathname}${u.search}${u.hash}` }; } catch { return { host: url, rest: "" }; }
}
/** What was typed as an address: a port alone is this computer's, a word with a dot is a site, all else is looked up. */
export function addressOf(typed: string): string {
  const t = typed.trim();
  if (/^\d{2,5}$/.test(t)) return `http://localhost:${t}/`;
  if (/^(localhost|127\.0\.0\.1|\[::1\])(:\d+)?(\/|$)/.test(t)) return `http://${t}`;
  if (/^[a-z][a-z0-9+.-]*:\/\//i.test(t)) return t;
  if (!/\s/.test(t) && /^[^/]+\.[a-z]{2,}(:\d+)?(\/|$)/i.test(t)) return `https://${t}`;
  return `https://duckduckgo.com/?q=${encodeURIComponent(t)}`;
}

/** What an agent did on a page in one call, each in the order done. */
export type Action = { do: "open" | "read" | "click" | "type" | "scroll" | "look" | "size" | "back" | "login"; on?: string; text?: string };
export const isBrowser = (name: string) => /^(mcp__\w+?__)?browser$/.test(name);
const actions = (input?: Record<string, unknown> | null): Action[] => (Array.isArray(input?.do) ? (input.do as Action[]) : []);
export const actionsOf = actions;
const ONE: Record<Action["do"], string> = { open: "Opened", read: "Read the page", click: "Clicked", type: "Typed", scroll: "Scrolled", look: "Looked at the page", size: "Resized the page", back: "Went back", login: "You signed in on" };
/** A step on a page as its row says it. One thing done says itself; several say what they were for, and how many they were. */
export function browsedSaid(input?: Record<string, unknown> | null): { verb: string; target: string; detail?: string } {
  const all = actions(input), one = all[0], what = typeof input?.for === "string" ? input.for : "";
  if (all.length > 1) return { verb: "On the page:", target: what || all.map((a) => a.on).filter(Boolean).join(", "), detail: `${all.length} actions` };
  if (!one) return { verb: "Used the browser", target: "" };
  return { verb: ONE[one.do] ?? "Used the browser", target: (one.do === "type" ? one.text : one.on) ?? "" };
}
export const BROWSED_NOW: Record<string, string> = { Opened: "Opening", "Read the page": "Reading the page", Clicked: "Clicking", Typed: "Typing", Scrolled: "Scrolling", "Looked at the page": "Looking at the page", "Resized the page": "Resizing the page", "Went back": "Going back", "You signed in on": "Waiting for you to sign in on", "On the page:": "On the page:", "Used the browser": "Using the browser" };
export const BROWSED_WAIT: Record<string, string> = { Opened: "Open", "Read the page": "Read the page", Clicked: "Click", Typed: "Type", Scrolled: "Scroll", "Looked at the page": "Look at the page", "Resized the page": "Resize the page", "Went back": "Go back", "You signed in on": "Sign in on", "On the page:": "On the page:", "Used the browser": "Use the browser" };
