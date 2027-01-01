// Your words until a conversation has them, kept in the page's storage through a crash or a quit: what is in the box, what
// waits behind a reply, and what was just sent. Each is under its conversation's key: its id, `new` for one not started,
// `new.<tid>` for one started that has no id yet (its first reply is about to begin).
import { useSyncExternalStore } from "react";
import type { Earlier, SendDraft } from "./tazuna";
import { toast } from "./toast";

export const DRAFT = "tazuna.draft.";
const DRAFT_FILES = "tazuna.draft-files.", DRAFT_FROM = "tazuna.draft-from.";
/** Messages queued behind a reply, by conversation, until the core takes them: after a restart they come back in the box. */
export const QUEUE = "tazuna.queued.";
/** Messages sent that their conversation does not hold yet, by thread (`Flight`). */
const SENDING = "tazuna.sending.";
export const NEW = "new";
/** The key of a started conversation without an id. */
export const startedKey = (tid: string) => `${NEW}.${tid}`;
const noId = (key: string) => key === NEW || key.startsWith(`${NEW}.`);

const read = <T,>(key: string, none: T): T => { try { return JSON.parse(localStorage.getItem(key) ?? "null") ?? none; } catch { return none; } };
/** Kept, or taken out where there is nothing. The page's storage holds about 5 million characters: over that the words stay
 * in the box and are not kept, said once (a paste that did not fit was dropped from the box itself: review 30). */
export function keep(key: string, value: string | null) {
  if (!value) return localStorage.removeItem(key);
  try { localStorage.setItem(key, value); full = false; }
  catch { if (!full) toast("There is too much text to keep a copy of. It stays here, but is lost if tazuna closes.", { kind: "error", key: "storage-full" }); full = true; }
}
let full = false;

// drafts kept per place before desktop 0.1.142 ("new:<folder>", "new:chat"): the first one left becomes the one draft
try {
  if (typeof localStorage !== "undefined" && !localStorage.getItem(DRAFT + NEW)) {
    const old = Object.keys(localStorage).find((k) => k.startsWith(`${DRAFT}${NEW}:`) && localStorage.getItem(k));
    if (old) { localStorage.setItem(DRAFT + NEW, localStorage.getItem(old)!); localStorage.removeItem(old); }
  }
} catch { /* storage unavailable */ }

export const draftFiles = (key: string): string[] => read<string[]>(DRAFT_FILES + key, []);
export const saveDraftFiles = (key: string, files: string[]) => keep(DRAFT_FILES + key, files.length ? JSON.stringify(files) : null);
export const draftFrom = (key: string): Earlier | null => { const v = read<Earlier | null>(DRAFT_FROM + key, null); return v?.id && v?.title ? v : null; };
export const saveDraftFrom = (key: string, from: Earlier | null) => keep(DRAFT_FROM + key, from && JSON.stringify(from));

/** Messages put together as one box's text, in order, a blank line between; one whose paragraphs are all there already, as
 * they are, is not added again (the same words can come back from the queue, the core and the box). */
export const joined = (parts: (string | null | undefined)[]) => parts.reduce<string>((all, part) => {
  const t = part?.trim() ? part.trimEnd() : "";
  return !t || `\n\n${all.trimEnd()}\n\n`.includes(`\n\n${t}\n\n`) ? all : [all.trimEnd(), t].filter(Boolean).join("\n\n");
}, "");

/** Adds to what is kept for a box, after what is there (`first`: before it). */
export function addDraft(key: string, d: SendDraft, first = false) {
  const had = localStorage.getItem(DRAFT + key);
  if (d.text) keep(DRAFT + key, joined(first ? [d.text, had] : [had, d.text]));
  if (d.files?.length) saveDraftFiles(key, [...new Set(first ? [...d.files, ...draftFiles(key)] : [...draftFiles(key), ...d.files])]);
  if (d.earlier) saveDraftFrom(key, d.earlier);
}

/** What is kept for a box. */
export const keptDraft = (key: string): SendDraft => ({ text: localStorage.getItem(DRAFT + key) ?? "", files: draftFiles(key), earlier: draftFrom(key) ?? undefined });
/** The same, taken out. */
const takeDraft = (key: string): SendDraft => {
  const d = keptDraft(key);
  for (const k of [DRAFT, DRAFT_FILES, DRAFT_FROM]) localStorage.removeItem(k + key);
  return d;
};
/** A conversation has a new key (its id came, or its next session's): its draft, and images still being saved for it, go
 * along. */
export function moveDraft(from: string, to: string) {
  if (from === to) return;
  if (from.startsWith(`${NEW}.`)) moved.set(from, to);
  addDraft(to, takeDraft(from));
  for (const j of saving) if (j.key === from) j.key = to;
  tell();
}
/** The box's text as it is typed. The box can give way to a new one in the redraw this very key starts (the start page's to
 * the conversation's, once its first reply begins), which reads what is kept here, maybe under the id that just came. */
const moved = new Map<string, string>();
export const typed = (key: string, text: string) => keep(DRAFT + (moved.get(key) ?? key), text);
/** Files for the box they were chosen for: on screen, or kept with its draft (the system's file window was open while another
 * conversation came up). */
export function attachTo(key: string, paths: string[]) {
  const to = moved.get(key) ?? key;
  if (paths.length) (boxes.get(to) ?? ((p: string[]) => addDraft(to, { text: "", files: p })))(paths);
}
export const hasDraft = (key: string) => !!localStorage.getItem(DRAFT + key) || draftFiles(key).length > 0;

// ---- pasted files: an image is saved to a file first (a moment, longer for a big one), and all are meant for the
// conversation they were pasted in, whichever is on screen by then
type Saving = { key: string; n: number; done: Promise<void> };
const saving = new Set<Saving>(), boxes = new Map<string, (paths: string[]) => void>(), subs = new Set<() => void>();
const tell = () => subs.forEach((f) => f());
const subscribe = (f: () => void) => { subs.add(f); return () => { subs.delete(f); }; };
/** The box on screen for a key, until the returned function runs. */
export function boxFor(key: string, attach: (paths: string[]) => void) {
  boxes.set(key, attach);
  return () => { if (boxes.get(key) === attach) boxes.delete(key); };
}
/** Attaches files once each has its path, in the order they were pasted: in their conversation's box, or kept with its draft
 * where another one is on screen. `failed`: which ones have none, and why. */
export function attachSaved(key: string, files: Promise<string | string[] | null>[], failed: (which: { i: number; why: unknown }[]) => void) {
  const before = [...saving].filter((j) => j.key === key).pop()?.done, all = Promise.allSettled(files);
  const job: Saving = { key, n: files.length, done: Promise.resolve() };
  saving.add(job);
  job.done = (async () => {
    await before;
    const got = await all, paths = got.flatMap((r) => (r.status === "fulfilled" ? r.value ?? [] : []));
    saving.delete(job);
    if (paths.length) (boxes.get(job.key) ?? ((p: string[]) => addDraft(job.key, { text: "", files: p })))(paths);
    const bad = got.flatMap((r, i) => (r.status === "rejected" ? [{ i, why: r.reason as unknown }] : []));
    if (bad.length) failed(bad);
    tell();
  })();
  tell();
}
/** How many pasted files a box still waits for. */
export const useSaving = (key: string) => useSyncExternalStore(subscribe, () => [...saving].reduce((n, j) => n + (j.key === key ? j.n : 0), 0));

// ---- sent, not in its conversation yet
/** A message on its way: `key`, the conversation it was written in; `text`, as sent; `draft`, as the box had it; `prompts`,
 * how many of yours there are before it (null: sent in place of an earlier one, known by its words), and `from`, how many
 * the conversation showed then; `seen`, it stood in sight already, waiting its turn; `ran`, the conversation was at work
 * since. */
export type Flight = { key: string; text: string; draft?: SendDraft; at: number; prompts: number | null; from?: number; seen?: boolean; ran?: boolean };
export const saveFlights = (tid: string, list: Flight[]) => keep(SENDING + tid, list.length ? JSON.stringify(list) : null);

/** At launch, before the first box: what the last window left goes back where it was written, in order (what was sent,
 * what waited, what was being typed). A new conversation's words go to the new conversation's box; the others wait under
 * their id, put in the box when it is opened. Returns the ids that have words waiting. */
export function recover(): string[] {
  const keys = Object.keys(localStorage), under = (p: string) => keys.filter((k) => k.startsWith(p)).map((k) => k.slice(p.length));
  const flights = under(SENDING).flatMap((tid) => { const l = read<Flight[]>(SENDING + tid, []); localStorage.removeItem(SENDING + tid); return Array.isArray(l) ? l : []; })
    .filter((f) => f && typeof f.text === "string" && typeof f.key === "string").sort((a, b) => a.at - b.at);
  const lost: SendDraft[] = flights.filter((f) => noId(f.key)).map((f) => f.draft ?? { text: f.text });
  for (const key of under(QUEUE).filter(noId)) { lost.push(...read<string[]>(QUEUE + key, []).map((text) => ({ text }))); localStorage.removeItem(QUEUE + key); }
  for (const key of new Set([DRAFT, DRAFT_FILES, DRAFT_FROM].flatMap(under))) if (key !== NEW && noId(key)) lost.push(takeDraft(key));
  if (lost.length) for (const d of [...lost, takeDraft(NEW)]) addDraft(NEW, d);
  for (const f of flights.filter((x) => !noId(x.key)).reverse()) {
    const d = f.draft ?? { text: f.text };
    keep(QUEUE + f.key, JSON.stringify([d.text, ...read<string[]>(QUEUE + f.key, [])].filter(Boolean)));
    addDraft(f.key, { ...d, text: "" }, true);
  }
  return Object.keys(localStorage).filter((k) => k.startsWith(QUEUE)).map((k) => k.slice(QUEUE.length));
}
/** A saved conversation opened again: what waited in it goes into its box, before what was being typed there. */
export function takeQueue(id: string) {
  const q = read<string[]>(QUEUE + id, []);
  localStorage.removeItem(QUEUE + id);
  if (Array.isArray(q) && q.length) keep(DRAFT + id, joined([...q, localStorage.getItem(DRAFT + id)]));
}

/** A check of the words kept, on a storage of its own:
 * `npx tsx -e 'import("./src/lib/drafts.ts").then(m => m.demoDrafts())'`. */
export function demoDrafts() {
  const real = Object.getOwnPropertyDescriptor(globalThis, "localStorage"), store = (init: Record<string, string>) => Object.defineProperty(globalThis, "localStorage", { configurable: true, value: Object.defineProperties({ ...init }, {
    getItem: { value(this: Record<string, string>, k: string) { return this[k] ?? null; } }, setItem: { value(this: Record<string, string>, k: string, v: string) { this[k] = v; } }, removeItem: { value(this: Record<string, string>, k: string) { delete this[k]; } } }) });
  const must = (ok: boolean, what: string) => { if (!ok) throw new Error(`${what}: ${JSON.stringify(localStorage)}`); };
  const fl = (key: string, text: string, at: number, draft?: SendDraft): Flight => ({ key, text, at, draft, prompts: 0 });
  try {
    must(joined(["a", "", null, "b\n\nc", "c", "a b", "a"]) === "a\n\nb\n\nc\n\na b", "joined");
    // a new conversation's words: what was sent, what waited, what was typed after it, then the box's own; twice is once
    store({ [`${SENDING}t1`]: JSON.stringify([fl(NEW, "second", 2), fl(NEW, "first /a.png", 1, { text: "first", files: ["/a.png"] })]), [`${QUEUE}new.t1`]: '["third"]', [`${DRAFT}new.t1`]: "half", [`${DRAFT}new`]: "box" });
    must(recover().length === 0 && localStorage.getItem(`${DRAFT}new`) === "first\n\nsecond\n\nthird\n\nhalf\n\nbox" && draftFiles(NEW).join() === "/a.png" && Object.keys(localStorage).length === 2, "recover, new");
    must(recover().length === 0 && localStorage.getItem(`${DRAFT}new`)!.startsWith("first\n\nsecond"), "recover twice");
    // a saved conversation's wait under its id until it is opened, before the words being typed there
    store({ [`${SENDING}t2`]: JSON.stringify([fl("s1", "one", 1), fl("s1", "two", 2)]), [`${QUEUE}s1`]: '["three"]', [`${DRAFT}s1`]: "typing", [`${QUEUE}s2`]: '["x"]' });
    must(recover().sort().join() === "s1,s2", "recover, saved"); takeQueue("s1");
    must(localStorage.getItem(`${DRAFT}s1`) === "one\n\ntwo\n\nthree\n\ntyping" && !localStorage.getItem(`${QUEUE}s1`), "takeQueue");
    moveDraft("s1", "s9"); must(!hasDraft("s1") && hasDraft("s9"), "moveDraft");
    store({ [`${SENDING}t3`]: "broken", [`${QUEUE}new.t3`]: "{", [`${QUEUE}s3`]: "no" }); recover(); takeQueue("s3"); must(!localStorage.getItem(`${DRAFT}new`) && !localStorage.getItem(`${DRAFT}s3`), "a broken entry is dropped");
  } finally { if (real) Object.defineProperty(globalThis, "localStorage", real); else delete (globalThis as { localStorage?: unknown }).localStorage; }
}
