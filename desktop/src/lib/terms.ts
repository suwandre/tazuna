// The work panel's terminal sessions (design review 14, S2-a of mockups/v14.html) by the folder they run in: a chat in the
// same folder shows the same sessions, one in another folder that folder's (and how many are open elsewhere). They are not
// tied to the conversations open (nor to its folder being there): a session ends when closed, on a reload of the page and on
// quit, never because a conversation closed. The shells are src-tauri/src/pty.rs's; the xterm.js
// side is components/Terminal.tsx, loaded with the Terminal tab. This holds what the window shows of them (their ids, what
// runs in front of each shell, the chosen one), small enough for the main bundle: the panel's tab dot and the header's
// branch read it.
import { useSyncExternalStore } from "react";

/** `running`: what runs in front of the shell ("" at its prompt; never set on Windows, whose console does not tell); `n`:
 * its number in the folder, given when it starts and kept (the second one's tab is "api-gateway 2" for good); `ended`: why
 * its shell is gone, where that needs saying (killed, or over as it started): it stays with its output until closed. */
export type TermSession = { id: number; running: string; n: number; ended?: string };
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
/** Session `id`'s shell is gone and `why` is worth saying: kept, with nothing running. */
export const over = (s: Terms, id: number, why: string): Terms =>
  Object.fromEntries(Object.entries(ran(s, id, "")).map(([k, f]) => [k, f.list.some((x) => x.id === id) ? { ...f, list: f.list.map((x) => (x.id === id ? { ...x, ended: why } : x)) } : f]));
export const chose = (s: Terms, key: string, id: number): Terms => (s[key]?.list.some((x) => x.id === id) ? { ...s, [key]: { ...s[key], on: id } } : s);
export const nudged = (s: Terms, key: string): Terms => (s[key] ? { ...s, [key]: { ...s[key], back: s[key].back + 1 } } : s);
/** How many sessions are open in folders other than `key`'s (an ended one is not). */
export const elsewhere = (s: Terms, key: string) => Object.entries(s).filter(([k]) => k !== key).reduce((n, [, f]) => n + f.list.filter((x) => !x.ended).length, 0);
/** The sessions with work in them, in every folder: a command in front of the shell. A console on Windows does not tell
 * (`blind`): there one counts once a command was entered in its folder. */
export const atWork = (s: Terms, blind = false) => Object.entries(s).flatMap(([key, f]) =>
  f.list.filter((x) => !x.ended && (x.running || (blind && f.back > 0))).map((x) => ({ key, id: x.id, running: x.running })));
/** A session's name on its tab: what runs in front of its shell, else the folder's name with its number past the first;
 * `short`: the number alone (one of many: "api-ga…" five times told nothing). */
export const label = (x: TermSession, name: string, short?: boolean) => x.running || (short ? String(x.n) : x.n > 1 ? `${name} ${x.n}` : name);
/** Why a shell's end is said rather than its tab just closing: a signal ended it, or it was over before anything was typed
 * (a startup file that failed). `exit` and ctrl-d close the tab, whatever the code: after a failed command it is that one's. */
export function endSaid(e: { code: number; signal: string | null; why?: string }, typed: boolean): string | null {
  // (one on another computer says it itself: taken away there, or the way to it is gone)
  if (e.why) return e.why;
  if (e.signal) return /^kill/i.test(e.signal) ? "This shell was killed." : `This shell stopped: ${e.signal.replace(/: \d+$/, "").toLowerCase()}.`;
  return typed ? null : `The shell ended as it started${e.code ? ` (exit code ${e.code})` : ""}.`;
}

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
  end: (id: number, why: string) => put(over(state, id, why)),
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
/** Every folder's sessions, kept current (for `atWork`). */
export const useAllTerms = () => useSyncExternalStore(subscribe, () => state);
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
    ["at work: what runs, in any folder, not one that ended", (() => {
      const next = over(ran(ran(added(added(s, "/q", 5), "/r", 6), 5, "vite"), 6, "node"), 6, "This shell was killed.");
      return atWork(next).map((x) => `${x.key}:${x.running}`).join(",");
    })(), "/q:vite"],
    ["at work where the console does not tell: once a command was entered", (() => {
      const next = added(added({}, "/q", 5), "/r", 6);
      return `${atWork(next, true).length} ${atWork(nudged(next, "/r"), true).map((x) => x.key).join(",")}`;
    })(), "0 /r"],
    ["numbers given at the start and kept", ((s = added(added(s, "/n", 8), "/n", 9)), (s = ran(s, 8, "node")),
      s["/n"].list.map((x) => label(x, "api")).join(",")), "node,api 2"],
    ["a new one after a close: past the highest", ((s = added(removed(s, 8), "/n", 10)), s["/n"].list.map((x) => label(x, "api")).join(",")), "api 2,api 3"],
    ["a command entered (Windows) counts as a way back", String(nudged(s, "/n")["/n"].back - s["/n"].back), "1"],
    ["a quick command missed by the foreground sampler still refreshes its folder", (() => {
      const next = nudged(ran(s, 9, ""), "/n");
      return `${next["/n"].back - s["/n"].back} ${next["/p"].back - s["/p"].back}`;
    })(), "1 0"],
    ["killed while it ran something: kept, nothing runs, not counted as open", (() => {
      const next = over(ran(s, 9, "node"), 9, "This shell was killed."), x = next["/n"].list.find((y) => y.id === 9)!;
      return `${x.ended} ${JSON.stringify(x.running)} ${label(x, "api")} ${label(x, "api", true)} ${elsewhere(next, "") - elsewhere(s, "")}`;
    })(), 'This shell was killed. "" api 2 2 -1'],
    ["an end worth saying", [endSaid({ code: 1, signal: "Killed: 9" }, true), endSaid({ code: 1, signal: "Segmentation fault: 11" }, true), endSaid({ code: 3, signal: null }, false),
      endSaid({ code: 0, signal: null }, false), endSaid({ code: 1, signal: null }, true), endSaid({ code: 0, signal: null, why: "PC 1 gives this computer no terminal." }, true)].join("|"),
      "This shell was killed.|This shell stopped: segmentation fault.|The shell ended as it started (exit code 3).|The shell ended as it started.||PC 1 gives this computer no terminal."],
  ];
  const bad = cases.filter(([, got, want]) => got !== want).map(([what, got, want]) => `${what}: ${got} (wanted ${want})`);
  if (bad.length) throw new Error(bad.join("\n"));
  console.log("terms ok");
}
