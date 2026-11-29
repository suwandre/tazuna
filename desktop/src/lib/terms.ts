// The work panel's terminal sessions (design review 14, S2-a of mockups/v14.html) by the folder they run in: a chat in the
// same folder shows the same sessions, one in another folder that folder's (and how many are open elsewhere). They are not
// tied to the conversations open (nor to its folder being there): a session ends when closed, on a reload of the page and on
// quit, never because a conversation closed. The shells are src-tauri/src/pty.rs's; the xterm.js
// side is components/Terminal.tsx, loaded with the Terminal tab. This holds what the window shows of them (their ids, what
// runs in front of each shell, the chosen one), small enough for the main bundle: the panel's tab dot and the header's
// branch read it.
import { useSyncExternalStore } from "react";

/** `running`: what runs in front of the shell ("" at its prompt; never set on Windows, whose console does not tell); `n`:
 * its number in the folder, given when it starts and kept (the second one's tab is "api-gateway 2" for good). */
export type TermSession = { id: number; running: string; n: number };
/** `back`: branch refreshes requested after a command was entered (`nudge`) or seen to end. */
export type TermFolder = { list: TermSession[]; on: number | null; back: number };
type Terms = Record<string, TermFolder>;

const NONE: TermFolder = { list: [], on: null, back: 0 };
/** A folder's key: its path, "" for a plain chat (its shells start in the home folder). */
export const keyOf = (folder: string | null) => folder ?? "";

/** A new session in `key`'s folder, chosen. */
export const added = (s: Terms, key: string, id: number): Terms => {
  const f = s[key] ?? NONE, n = Math.max(0, ...f.list.map((x) => x.n)) + 1;
  return { ...s, [key]: { ...f, list: [...f.list, { id, running: "", n }], on: id } };
};
/** Session `id` gone (closed, or its shell ended): the one before it chosen in its place where it was chosen, else after. */
export function removed(s: Terms, id: number): Terms {
  const key = Object.keys(s).find((k) => s[k].list.some((x) => x.id === id));
  if (key == null) return s;
  const { list, on } = s[key], i = list.findIndex((x) => x.id === id), rest = list.filter((x) => x.id !== id);
  return { ...s, [key]: { ...s[key], list: rest, on: on !== id ? on : (rest[i - 1] ?? rest[i])?.id ?? null } };
}
export const ran = (s: Terms, id: number, running: string): Terms =>
  Object.fromEntries(Object.entries(s).map(([k, f]) => {
    const was = f.list.find((x) => x.id === id);
    if (!was || was.running === running) return [k, f];
    return [k, { ...f, back: f.back + (was.running && !running ? 1 : 0), list: f.list.map((x) => (x.id === id ? { ...x, running } : x)) }];
  }));
export const chose = (s: Terms, key: string, id: number): Terms => (s[key]?.list.some((x) => x.id === id) ? { ...s, [key]: { ...s[key], on: id } } : s);
export const nudged = (s: Terms, key: string): Terms => (s[key] ? { ...s, [key]: { ...s[key], back: s[key].back + 1 } } : s);
/** How many sessions are open in folders other than `key`'s. */
export const elsewhere = (s: Terms, key: string) => Object.entries(s).filter(([k]) => k !== key).reduce((n, [, f]) => n + f.list.length, 0);
/** A session's name on its tab: what runs in front of its shell, else the folder's name with its number past the first. */
export const label = (x: TermSession, name: string) => x.running || (x.n > 1 ? `${name} ${x.n}` : name);

let state: Terms = {};
// an ask for a terminal (the Terminal tab or "Open terminal here" pressed): the folder's pane starts a session if it has
// none and takes the keyboard. Nothing else starts one or moves the keyboard there
let asked = { key: "", n: 0, taken: 0, focus: true };
const subs = new Set<() => void>();
const put = (next: Terms) => { if (next !== state) { state = next; subs.forEach((f) => f()); } };
const subscribe = (f: () => void) => { subs.add(f); return () => { subs.delete(f); }; };
export const terms = {
  add: (key: string, id: number) => put(added(state, key, id)),
  remove: (id: number) => put(removed(state, id)),
  running: (id: number, name: string) => put(ran(state, id, name)),
  nudge: (key: string) => put(nudged(state, key)),
  choose: (key: string, id: number) => put(chose(state, key, id)),
  /** every session's id, for the pane to drop the terminals of those gone */
  ids: () => new Set(Object.values(state).flatMap((f) => f.list.map((x) => x.id))),
  subscribe,
};
/** A folder's sessions, kept current. */
export const useTerms = (key: string) => useSyncExternalStore(subscribe, () => state[key] ?? NONE);
/** How many sessions run a command in other folders, kept current. */
export const useElsewhere = (key: string) => useSyncExternalStore(subscribe, () => elsewhere(state, key));
/** The user asked for a terminal in `key`'s folder; `focus`: and the keyboard with it (not when the arrows reached its tab). */
export const askTerminal = (key: string, focus = true) => { asked = { key, n: asked.n + 1, taken: asked.taken, focus }; subs.forEach((f) => f()); };
/** The ask's count, to re-render on a new one. */
export const useAsk = () => useSyncExternalStore(subscribe, () => asked.n);
/** Once for each ask for `key`: null when there is none, else whether it wants the keyboard. */
export const takeAsk = (key: string): boolean | null => { if (asked.key !== key || asked.taken === asked.n) return null; asked.taken = asked.n; return asked.focus; };

/** The check: run with `node -e 'import("./src/lib/terms.ts").then((m) => m.demoTerms())'`. */
export function demoTerms() {
  let s: Terms = {};
  s = added(added(added(s, "/p", 1), "/p", 2), "", 3);
  const show = (k: string) => `${s[k]?.list.map((x) => x.id + (x.running ? `:${x.running}` : "")).join(",")} on ${s[k]?.on}`;
  const cases: [string, string, string][] = [
    ["each folder its own, the newest chosen", `${show("/p")} | ${show("")}`, "1,2 on 2 | 3 on 3"],
    ["what runs, on its session alone", ((s = ran(s, 1, "sleep")), show("/p")), "1:sleep,2 on 2"],
    ["back at the prompt counts, once", ((s = ran(ran(ran(s, 1, ""), 1, ""), 3, "")), `${s["/p"].back} ${s[""].back}`), "1 0"],
    ["another folder's id chooses nothing", ((s = chose(s, "", 1)), show("")), "3 on 3"],
    ["the chosen one closed: the one before it", ((s = removed(s, 2)), show("/p")), "1 on 1"],
    ["the first closed: the one after it", ((s = removed(chose(added(s, "/p", 4), "/p", 1), 1)), show("/p")), "4 on 4"],
    ["the last closed: none", ((s = removed(s, 4)), show("/p")), " on null"],
    ["an unknown id changes nothing", String(removed(s, 99) === s), "true"],
    ["open in other folders, running or not", String(elsewhere(ran(added(added(added(s, "/q", 5), "/r", 6), "/r", 7), 6, "vite"), "/q")), "3"],
    ["numbers given at the start and kept", ((s = added(added(s, "/n", 8), "/n", 9)), (s = ran(s, 8, "node")),
      s["/n"].list.map((x) => label(x, "api")).join(",")), "node,api 2"],
    ["a new one after a close: past the highest", ((s = added(removed(s, 8), "/n", 10)), s["/n"].list.map((x) => label(x, "api")).join(",")), "api 2,api 3"],
    ["a command entered (Windows) counts as a way back", String(nudged(s, "/n")["/n"].back - s["/n"].back), "1"],
    ["a quick command missed by the foreground sampler still refreshes its folder", (() => {
      const next = nudged(ran(s, 9, ""), "/n");
      return `${next["/n"].back - s["/n"].back} ${next["/p"].back - s["/p"].back}`;
    })(), "1 0"],
  ];
  const bad = cases.filter(([, got, want]) => got !== want).map(([what, got, want]) => `${what}: ${got} (wanted ${want})`);
  if (bad.length) throw new Error(bad.join("\n"));
  console.log("terms ok");
}
