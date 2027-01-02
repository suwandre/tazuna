// The message box shows a chat named by its ID as its title, in one piece, where it stands in the sentence. The message keeps
// the ID (that is what is saved, sent and copied): the box's words are made from it, and an edit of them is put back into it.
// (Until 2026-12-29 the ID stood in the words with the title in a chip above them: the same thing twice, and taking out the
// words, which looked like the spare one, took out the chat.)
import { chatsIn, idText, type ChatRef } from "./chats";

/** One chat: where it is in the box's words (`from`, `to`), and where its ID is in the message (`a`, `b`). `label`: as shown. */
export type Piece = { from: number; to: number; a: number; b: number; label: string; chat: ChatRef };
/** The box's words for a message. `missing`: IDs that are no chat's, in the box's words. */
export type Shown = { value: string; text: string; pieces: Piece[]; missing: { from: number; to: number; handle: string }[] };

// spaces that do not break keep a title on one line; the first six leave room for its sign
const NB = "\u00a0", ROOM = NB.repeat(6), MOST = 44;
const cut = (t: string) => { const s = t.trim().replace(/\s+/g, " "); return s.length <= MOST ? s : `${s.slice(0, MOST - 1).replace(/\s+\S{0,12}$/, "").trimEnd()}…`; };
/** A chat's name in the box; two that would read the same have their IDs behind them. */
function labelOf(c: ChatRef, known: ReadonlyMap<string, ChatRef>): string {
  const t = cut(c.title); let twin = false;
  for (const x of known.values()) if (x.handle !== c.handle && cut(x.title) === t) { twin = true; break; }
  return ROOM + (twin ? `${t} ${c.handle}` : t).replaceAll(" ", NB) + NB;
}

/** `none`: the IDs the core was asked for and found no chat of; one not asked for yet just stands there as it was written. */
export function shown(text: string, known: ReadonlyMap<string, ChatRef>, none: ReadonlySet<string>): Shown {
  const v: Shown = { value: "", text, pieces: [], missing: [] };
  let at = 0;
  for (const x of chatsIn(text, known)) {
    v.value += text.slice(at, x.from); at = x.to;
    const from = v.value.length;
    if (!x.chat) { v.value += text.slice(x.from, x.to); if (none.has(x.handle)) v.missing.push({ from, to: v.value.length, handle: x.handle }); continue; }
    const label = labelOf(x.chat, known); v.value += label;
    v.pieces.push({ from, to: v.value.length, a: x.from, b: x.to, label, chat: x.chat });
  }
  v.value += text.slice(at);
  return v;
}

/** A place in the box's words, in the message; inside a chat's name, its beginning or (`end`) its end. */
export function toText(v: Shown, at: number, end = false): number {
  let off = 0;
  for (const p of v.pieces) { if (at < p.to) return at <= p.from ? at + off : end ? p.b : p.a; off = p.b - p.to; }
  return at + off;
}
export function toShown(v: Shown, at: number): number {
  let off = 0;
  for (const p of v.pieces) { if (at < p.b) return at <= p.a ? at + off : p.to; off = p.to - p.b; }
  return at + off;
}

/** The message after an edit in the box: `next` are its words now, the caret at `at`. A chat's name goes as a whole, and words
 * typed right beside one keep a space from it. `names`: the names this box has shown (words dragged within it bring them back);
 * `pasted`: an ID put in at the words' end gets the space the next word needs. */
export function edited(v: Shown, next: string, at: number, names: ReadonlyMap<string, string> = new Map(), pasted = false): { text: string; at: number } {
  const old = v.value;
  let same = next.length - at;
  if (!old.endsWith(next.slice(at))) for (same = 0; same < Math.min(old.length, next.length) && old[old.length - 1 - same] === next[next.length - 1 - same];) same++;
  const most = Math.min(old.length, next.length) - same;
  let head = 0;
  while (head < most && old[head] === next[head]) head++;
  let put = next.slice(head, next.length - same);
  for (const [label, handle] of names) if (put.includes(label)) put = put.replaceAll(label, idText(handle));
  const a = toText(v, head), b = Math.max(a, toText(v, old.length - same, true)), before = v.text.slice(0, a), after = v.text.slice(b);
  // (the space after a name taken out in front of a word: it stays, and the caret goes before it)
  if (!put && v.pieces.some((p) => p.b === a) && /^\w/.test(after)) return { text: `${before} ${after}`, at: a };
  if (v.pieces.some((p) => p.b === a) && /^\w/.test(put)) put = ` ${put}`;
  if (v.pieces.some((p) => p.a === b) && /\w$/.test(before + put)) put += " ";
  if (pasted && /(?:^|\s)(?:chat|conversation) [a-z2-9]{5}$/i.test(put) && !/^[\s.,;:!?)]/.test(after)) put += " ";
  return { text: before + put + after, at: a + put.length };
}

/** Where a selection goes that ends inside a chat's name: past it, the way it was going. Null: it is right as it is. */
export function snapped(v: Shown, s: number, e: number, was: [number, number]): [number, number] | null {
  const at = (x: number) => v.pieces.find((p) => p.from < x && x < p.to), p = at(s), q = at(e);
  if (!p && !q) return null;
  if (s === e) return was[1] >= p!.to ? [p!.from, p!.from] : [p!.to, p!.to];
  return [p ? (was[0] <= p.from && s > was[0] && e === was[1] ? p.to : p.from) : s, q ? (was[1] >= q.to && e < was[1] && s === was[0] ? q.from : q.to) : e];
}

/** A check: `npx tsx -e 'import("./src/lib/chatbox.ts").then(m => m.demo())'`. */
export function demo() {
  const c = (handle: string, title: string): [string, ChatRef] => [handle, { handle, id: handle, title, place: "x", when: "now" }];
  const known = new Map([c("k7m2p", "Fix the retry"), c("9xw3t", "Refund"), c("aa222", "Same"), c("bb333", "Same")]), A = `${ROOM}Fix${NB}the${NB}retry${NB}`, R = `${ROOM}Refund${NB}`;
  const none = new Set(["q8w3z"]);
  const is = (what: string, got: unknown, want: unknown) => { if (JSON.stringify(got) !== JSON.stringify(want)) throw new Error(`${what}: ${JSON.stringify(got)}, wanted ${JSON.stringify(want)}`); };
  const v = shown("as in chat k7m2p, not 9xw3t.", known, none), end = v.pieces[0].to;
  is("words", v.value, `as in ${A}, not ${R}.`);
  is("twins", shown("chat aa222", known, none).value, `${ROOM}Same${NB}aa222${NB}`);
  is("missing", shown("chat q8w3z", known, none).missing, [{ from: 0, to: 10, handle: "q8w3z" }]);
  is("not asked for yet", shown("chat q9w3z", known, none), { value: "chat q9w3z", text: "chat q9w3z", pieces: [], missing: [] });
  for (let i = 0; i <= v.text.length; i++) if (!(i > 6 && i < 16) && !(i > 22 && i < 27)) is(`there and back ${i}`, toText(v, toShown(v, i)), i);
  // an edit as the browser makes it: `n` characters before the caret go, `put` comes
  const edit = (from: Shown, caret: number, n: number, put = "", ...more: [Map<string, string>?, boolean?]) => { const r = edited(from, from.value.slice(0, caret - n) + put + from.value.slice(caret), caret - n + put.length, ...more); return `${r.text.slice(0, r.at)}|${r.text.slice(r.at)}`; };
  is("backspace after a name takes it whole", edit(v, end, 1), "as in |, not 9xw3t.");
  is("delete before a name", (() => { const r = edited(v, v.value.slice(0, 6) + v.value.slice(7), 6); return [r.text, r.at]; })(), ["as in , not 9xw3t.", 6]);
  is("typed after a name", edit(v, end, 0, "s"), "as in chat k7m2p s|, not 9xw3t.");
  is("typed before a name", edit(v, 6, 0, "x"), "as in x |chat k7m2p, not 9xw3t.");
  is("a stop after a name", edit(v, end, 0, "."), "as in chat k7m2p.|, not 9xw3t.");
  is("elsewhere", edit(v, 2, 2, "just as"), "just as| in chat k7m2p, not 9xw3t.");
  is("everything", edit(v, v.value.length, v.value.length, "x"), "x|");
  is("the space after a name", edit(shown("chat k7m2p so", known, none), A.length + 1, 1), "chat k7m2p| so");
  is("pasted", edit(shown("like ", known, none), 5, 0, "chat k7m2p", undefined, true), "like chat k7m2p |");
  is("pasted before a stop", edit(shown("like .", known, none), 5, 0, "chat k7m2p", undefined, true), "like chat k7m2p|.");
  is("pasted after a name", edit(shown("chat k7m2p", known, none), A.length, 0, "chat 9xw3t", undefined, true), "chat k7m2p chat 9xw3t |");
  is("dragged within the box", edit(shown("so ", known, none), 3, 0, A, new Map([[A, "k7m2p"]])), "so chat k7m2p|");
  is("arrow right into a name", snapped(v, 7, 7, [6, 6]), [end, end]);
  is("arrow left into a name", snapped(v, end - 1, end - 1, [end, end]), [6, 6]);
  is("a selection grows", snapped(v, 6, 7, [6, 6]), [6, end]);
  is("a selection shrinks", snapped(v, 0, end - 1, [0, end]), [0, 6]);
  is("a selection shrinks from its start", snapped(v, 7, end + 3, [6, end + 3]), [end, end + 3]);
  is("a selection beside one", snapped(v, 0, 3, [0, 2]), null);
  console.log("chatbox ok");
}
