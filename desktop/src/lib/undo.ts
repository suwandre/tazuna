// The message box's own undo (review 30). The browser's forgets everything at the first change that was not typed (a file
// name completed, a prompt recalled, a message put back), and in WebKit its redo then wrote old words into new ones. One
// step is a run of typing or of deleting, or one change of any other kind; an attachment put in or taken off is one too.
import type { Earlier } from "./tazuna";

/** What the box holds, with the caret where it was. */
export type Snap = { text: string; files: string[]; from: Earlier | null; at: number };
/** Steps kept, and the characters of all of them (a step holds the whole text); a pause ends a run of typing. */
const STEPS = 200, CHARS = 4_000_000, PAUSE = 1000;

export function undoHistory(start: Snap) {
  let now = start, past: Snap[] = [], future: Snap[] = [], run = "", when = 0;
  const alike = (a: Snap, b: Snap) => a.from?.id === b.from?.id && a.files.length === b.files.length && a.files.every((f, i) => f === b.files[i]);
  const go = (from: Snap[], to: Snap[]) => { const s = from.pop(); if (!s) return null; to.push(now); now = s; run = ""; return s; };
  return {
    /** The box as it is now, told after every change. `composing`: an input method is still at the word. */
    seen(next: Snap, composing = false, t = performance.now()) {
      if (next.text === now.text && alike(now, next)) { if (next.at !== now.at) run = ""; now = next; return; }
      const grew = next.text.length - now.text.length;
      const kind = !alike(now, next) ? "" : composing || (grew === 1 && next.at === now.at + 1 && next.text[now.at] !== "\n") ? "typed"
        : grew === -1 && (next.at === now.at || next.at === now.at - 1) ? "erased" : "";
      if (!kind || kind !== run || (t - when > PAUSE && !composing)) {
        past.push(now);
        let all = past.reduce((n, s) => n + s.text.length, 0);
        while (past.length > STEPS || (all > CHARS && past.length > 1)) all -= past.shift()!.text.length;
      }
      future = []; run = kind; when = t; now = next;
    },
    undo: () => go(past, future),
    redo: () => go(future, past),
    /** Sent: the next message starts with nothing behind it. */
    clear() { now = { text: "", files: [], from: null, at: 0 }; past = []; future = []; run = ""; },
  };
}

/** A check of the steps: `npx tsx -e 'import("./src/lib/undo.ts").then(m => m.demoUndo())'`. */
export function demoUndo() {
  let t = 0, s: Snap = { text: "", files: [], from: null, at: 0 };
  const h = undoHistory(s), must = (what: string, got: unknown, want: unknown) => { if (JSON.stringify(got) !== JSON.stringify(want)) throw new Error(`${what}: ${JSON.stringify(got)}, wanted ${JSON.stringify(want)}`); };
  const set = (more: Partial<Snap>, wait = 50) => { s = { ...s, ...more }; h.seen(s, false, (t += wait)); };
  const type = (w: string) => { for (const c of w) set({ text: s.text.slice(0, s.at) + c + s.text.slice(s.at), at: s.at + 1 }); };
  const undo = () => { const b = h.undo(); if (b) h.seen((s = b), false, t); return b && [b.text, b.at, b.files.length]; }, redo = () => { const b = h.redo(); if (b) h.seen((s = b), false, t); return b && [b.text, b.at, b.files.length]; };
  // a name typed, completed, typed on, an image attached: each its own step, both ways
  type("see @re"); set({ text: "see @src/retry.ts ", at: 18 }); type("now"); set({ files: ["/a.png"] });
  must("undo the image", undo(), ["see @src/retry.ts now", 21, 0]); must("undo typing", undo(), ["see @src/retry.ts ", 18, 0]);
  must("undo the completion", undo(), ["see @re", 7, 0]); must("undo the start", undo(), ["", 0, 0]); must("nothing left", undo(), null);
  for (const want of [["see @re", 7, 0], ["see @src/retry.ts ", 18, 0], ["see @src/retry.ts now", 21, 0], ["see @src/retry.ts now", 21, 1], null]) must("redo", redo(), want);
  // typing after an undo drops what was undone; a pause, a new line and a caret put elsewhere each end a run
  undo(); type("!"); must("no redo after typing", redo(), null);
  h.clear(); s = { text: "", files: [], from: null, at: 0 };
  type("one"); t += 2000; type(" two"); type("\n"); type("x"); set({ at: 0 }); type("y");
  must("caret", undo(), ["one two\nx", 0, 0]); must("line", undo(), ["one two\n", 8, 0]); must("new line", undo(), ["one two", 7, 0]); must("pause", undo(), ["one", 3, 0]);
  // a word taken back letter by letter is one step
  h.clear(); s = { text: "", files: [], from: null, at: 0 }; type("word"); for (let i = 0; i < 4; i++) set({ text: s.text.slice(0, -1), at: s.at - 1 });
  must("erased", undo(), ["word", 4, 0]);
  // long texts: the oldest steps go first, the last one stays
  h.clear(); s = { text: "", files: [], from: null, at: 0 }; for (let i = 0; i < 9; i++) set({ text: String(i).repeat(1e6), at: 0 });
  let n = 0; while (undo()) n++; must("long texts", n, 4);
  console.log("undo ok");
}
