// The review's own reading of a diff (components/ReviewView.tsx draws it): each file with what the core says beside it,
// what a file without lines to show changed, which files start folded, and the comments kept on their lines while the
// lines move.
import { parse, type FileDiff } from "./unidiff";
import type { Review, ReviewFacts } from "./tazuna";

/** `id`: tells this content of the file from any other (Viewed and an answer that comes late are checked against it). */
export type Shown = FileDiff & { id: string; facts: ReviewFacts };

function fingerprint(parts: string[]) {
  let h = 2166136261, n = 0;
  for (const t of parts) { n += t.length; for (let i = 0; i < t.length; i++) h = Math.imul(h ^ t.charCodeAt(i), 16777619); }
  return `${n}:${h}`;
}

/** The review's files, the core's facts laid beside git's text (the same files in the same order; an older core sends none). */
export function shown(r: Review): Shown[] {
  return parse(r.text).map((f, i) => {
    const facts = r.files?.[i] ?? { path: f.path };
    // a file too big to send: its counts, no lines
    return { ...f, path: facts.path, from: facts.from ?? f.from, added: facts.added ?? f.added, removed: facts.removed ?? f.removed, facts, id: fingerprint([...f.head, ...f.pieces.flatMap((p) => [p.header, ...p.lines])]) };
  });
}

/** The `id` a file has while its lines were left out: git's lines before them, the same when it is asked for alone. */
export const headId = (f: Shown) => fingerprint(f.head);

const has = (f: FileDiff, start: string) => f.head.some((h) => h.startsWith(start));
/** A new file, one deleted, renamed, in a merge's conflict, or changed: its letter in the list, and the word for it. */
export const statusOf = (f: Shown): ["A" | "D" | "R" | "C" | "M", string] => f.facts.conflict ? ["C", "in conflict"] : f.from ? ["R", `renamed from ${f.from}`]
  : has(f, "new file") ? ["A", "new"] : has(f, "deleted file") ? ["D", "deleted"] : ["M", "changed"];

export const bytes = (n: number) => n < 1000 ? `${n} byte${n === 1 ? "" : "s"}` : n < 999_500 ? `${(n / 1000).toFixed(n < 9950 ? 1 : 0)} KB` : `${(n / 1e6).toFixed(n < 9.95e6 ? 1 : 0)} MB`;
const words = (n: number) => n.toLocaleString("en-US");

/** What changed about a file beside its lines, in a sentence or two; "" where the lines say it all. */
export function said(f: Shown): string {
  const out: string[] = [], mode = (s: string) => f.head.find((h) => h.startsWith(s))?.slice(s.length);
  const a = mode("old mode "), b = mode("new mode ");
  if (f.from && !f.pieces.length && !f.binary && !f.facts.left_out) out.push("Renamed. What is in it stayed the same.");
  if (a && b) out.push(a === "100644" && b === "100755" ? "Made executable." : a === "100755" && b === "100644" ? "No longer executable." : `Its mode went from ${a} to ${b}.`);
  if (f.binary) {
    const [was, is] = f.facts.sides ?? [undefined, undefined];
    out.push(was === undefined ? "A binary file: no text to review."
      : !was ? `A new binary file${is ? `, ${bytes(is[0])}` : ""}.` : !is ? `A binary file, deleted. It was ${bytes(was[0])}.`
      : was[1] && !is[1] ? `It was text and is a binary file now: ${bytes(was[0])} before, ${bytes(is[0])} now.`
      : !was[1] && is[1] ? `It was a binary file and is text now: ${bytes(was[0])} before, ${bytes(is[0])} now.`
      : was[0] === is[0] ? `A binary file with new content, ${bytes(is[0])} as before.` : `A binary file: ${bytes(was[0])} before, ${bytes(is[0])} now.`);
  } else if (!f.pieces.length && !f.facts.left_out && !out.length) out.push(has(f, "new file") ? "A new file, empty so far." : has(f, "deleted file") ? "An empty file, deleted." : "Nothing in it changed that can be shown.");
  if (f.head.some((h) => /^(new file|deleted file) mode 120000$|^index .* 120000$/.test(h))) out.push("A link: its line is the file it points to.");
  if (f.facts.submodule) out.push("A repository of its own: stage and commit its changes there.");
  if (f.facts.conflict) out.push("In the middle of a merge: settle the conflict in the file, then it can be staged.");
  return out.join(" ");
}

const LOCK = /(^|\/)(package-lock\.json|npm-shrinkwrap\.json|yarn\.lock|pnpm-lock\.yaml|bun\.lockb?|Cargo\.lock|Gemfile\.lock|composer\.lock|poetry\.lock|uv\.lock|Pipfile\.lock|go\.sum|flake\.lock|mix\.lock|Podfile\.lock|pubspec\.lock|packages\.lock\.json|gradle\.lockfile)$/;
/** Why a file starts folded: a lock file no one reads line by line, or thousands of lines; null: it starts open. */
export function folds(f: Shown): string | null {
  const n = f.added + f.removed, lines = `${words(n)} changed line${n === 1 ? "" : "s"}`;
  if (f.facts.left_out) return n ? `${lines}, ${bytes(f.facts.left_out)} of diff.` : `${bytes(f.facts.left_out)} of diff.`;
  return LOCK.test(f.path) && n > 60 ? `A lock file, ${lines}.` : n > 1500 ? `${lines}.` : null;
}

/** How much of a file, or of its piece `k`, the next commit holds: 2 all, 1 a part or an earlier version, 0 nothing. */
export const staged = (f: Shown, k?: number): 0 | 1 | 2 => k === undefined || f.facts.staged !== 1 ? f.facts.staged ?? 0 : f.facts.pieces?.[k] ?? 1;

/** A comment on a line of the diff: `text` as saved ("" for none yet), `draft` an edit not finished (never sent). `line` and
 * `quote` (the row with its sign) say which line, `around` its neighbours, to know it again after the file changed; `lost`:
 * the line is no longer in the diff. */
export type Note = { id: number; scope: string; path: string; line: number; quote: string; around: [string, string]; text: string; draft?: string; lost?: boolean };

/** Each line of a file as the diff numbers it: a comment is kept by the new number, a removed line's by its old one. */
export function rowsOf(f: Shown): { k: number; i: number; line: number; quote: string }[] {
  return f.pieces.flatMap((p, k) => {
    let o = p.oldStart, n = p.newStart;
    return p.lines.flatMap((quote, i) => quote[0] === "\\" ? [] : [{ k, i, quote, line: quote[0] === "-" ? o++ : (quote[0] === " " && o++, n++) }]);
  });
}
export const isOn = (note: Note, path: string, line: number, quote: string) => !note.lost && note.path === path && note.line === line && note.quote === quote;

/** The comments of `scope` after the diff changed: each on its line where that still is, moved with it where the file grew or
 * shrank above, `lost` where the line itself changed or went (it is still sent, and says so). The others as they are. */
export function follow(notes: Note[], files: Shown[], scope: string): Note[] {
  return notes.map((note) => {
    if (note.scope !== scope) return note;
    const f = files.find((f) => f.path === note.path) ?? files.find((f) => f.from === note.path);
    // too big to have been sent: not known, so not lost
    if (f?.facts.left_out && !f.pieces.length) return note;
    const rows = f ? rowsOf(f) : [], plain = !/\w{3}/.test(note.quote);
    let best: { line: number; quote: string; around: [string, string] } | null = null, top = -Infinity;
    rows.forEach((r, at) => {
      // the same text; an added line that is no longer a change (it was staged into the base, or committed) counts less
      const same = r.quote === note.quote ? 0 : r.quote[0] !== "-" && note.quote[0] !== "-" && r.quote.slice(1) === note.quote.slice(1) ? -1 : null;
      if (same === null) return;
      const around: [string, string] = [rows[at - 1]?.quote.slice(1) ?? "", rows[at + 1]?.quote.slice(1) ?? ""], near = +(around[0] === note.around[0]) + +(around[1] === note.around[1]);
      // a brace or a blank line is everywhere: only where it was, or beside the same line
      if (plain && !near && r.line !== note.line) return;
      const score = near * 1e7 + same * 1e6 - Math.abs(r.line - note.line);
      if (score > top) { top = score; best = { line: r.line, quote: r.quote, around }; }
    });
    return best ? { ...note, ...(best as object), path: f!.path, lost: undefined } : { ...note, lost: true };
  });
}

/** The comments as one message: paths from the project's folder (`prefix`, its place in the repository), as the agent's tools
 * take them. */
export function letter(notes: Note[], prefix = ""): string {
  const from = (path: string) => {
    if (!prefix) return path;
    if (path.startsWith(prefix)) return path.slice(prefix.length);
    return "../".repeat(prefix.split("/").length - 1) + path;
  };
  const body = notes.map((c) => `- \`${from(c.path)}\` ${c.quote[0] === "-" ? "removed line" : "line"} ${c.line}${c.lost ? " (the line has changed since)" : ""}: ${c.text}\n  > ${c.quote.slice(1).trim()}`).join("\n");
  return `Review comments on the changes; please address each:\n\n${body}`;
}

/** A check: `npx tsx -e 'import("./src/lib/review.ts").then(m => m.demo())'`. */
export function demo() {
  const eq = (what: string, got: unknown, want: unknown) => { if (JSON.stringify(got) !== JSON.stringify(want)) throw new Error(`review, ${what}: ${JSON.stringify(got)}, wanted ${JSON.stringify(want)}`); };
  const file = (path: string, body = "", head = "", facts: Partial<ReviewFacts> = {}): Shown => shown({ scope: "uncommitted", text: `diff --git a/${path} b/${path}\n${head}${body && `--- a/${path}\n+++ b/${path}\n${body}`}`, files: [{ path, ...facts }] })[0];
  eq("sentences", [file("a.sh", "", "old mode 100644\nnew mode 100755\n"), file("a.txt", "", "new file mode 100644\n"), file("b.txt", "", "similarity index 100%\nrename from a.txt\nrename to b.txt\n"),
    file("p.bin", "", "Binary files a/p.bin and b/p.bin differ\n", { sides: [[12, true], [2400, false]] }), file("p.bin", "", "Binary files a/p.bin and b/p.bin differ\n"), file("x.ts", "@@ -1 +1 @@\n-a\n+b\n")].map(said),
    ["Made executable.", "A new file, empty so far.", "Renamed. What is in it stayed the same.", "It was text and is a binary file now: 12 bytes before, 2.4 KB now.", "A binary file: no text to review.", ""]);
  eq("folds", [folds(file("big.sql", "", "", { left_out: 5_600_000, added: 60_000, removed: 60_000 })), folds(file("web/yarn.lock", `@@ -0,0 +1,90 @@\n${"+x\n".repeat(90)}`)), folds(file("yarn.lock", "@@ -1 +1 @@\n-a\n+b\n"))],
    ["120,000 changed lines, 5.6 MB of diff.", "A lock file, 90 changed lines.", null]);
  eq("staged", [staged(file("a", "", "", { staged: 2 }), 0), staged(file("a", "", "", { staged: 1, pieces: [0, 2] }), 1), staged(file("a", "", "", { staged: 1, pieces: [0, 2] }), 0), staged(file("a"))], [2, 2, 0, 0]);
  // a comment stays with its line
  const before = file("a.ts", "@@ -1,4 +1,5 @@\n one\n-two\n+two();\n+}\n three\n four\n");
  eq("rows", rowsOf(before).map((r) => [r.line, r.quote]), [[1, " one"], [2, "-two"], [2, "+two();"], [3, "+}"], [4, " three"], [5, " four"]]);
  const on = (line: number, quote: string, around: [string, string]): Note => ({ id: 1, scope: "u", path: "a.ts", line, quote, around, text: "why?" });
  const at = (n: Note) => [n.line, n.quote, n.lost ?? false];
  const down = file("a.ts", "@@ -1,4 +1,8 @@\n+zero\n+}\n+}\n one\n-two\n+two();\n+}\n three\n four\n");
  eq("moved down", follow([on(2, "+two();", ["two", "}"]), on(3, "+}", ["two();", "three"]), on(2, "-two", ["one", "two();"])], [down], "u").map(at), [[5, "+two();", false], [6, "+}", false], [2, "-two", false]]);
  const other = file("a.ts", "@@ -1,4 +1,4 @@\n one\n-two\n+two(1);\n three\n four\n");
  eq("the line itself changed", follow([on(2, "+two();", ["two", "}"]), on(3, "+}", ["two();", "three"])], [other], "u").map(at), [[2, "+two();", true], [3, "+}", true]]);
  eq("back as it was", follow(follow([on(2, "+two();", ["two", "}"])], [other], "u"), [before], "u").map(at), [[2, "+two();", false]]);
  eq("the file is out of the diff; another scope's stay", follow([on(2, "+two();", ["", ""]), { ...on(2, "+two();", ["", ""]), scope: "t" }], [], "u").map((n) => !!n.lost), [true, false]);
  eq("the message", letter([on(2, "+two();", ["", ""]), { ...on(2, "-two", ["", ""]), path: "lib/b.ts", lost: true }], "a/pkg/"),
    "Review comments on the changes; please address each:\n\n- `../../a.ts` line 2: why?\n  > two();\n- `../../lib/b.ts` removed line 2 (the line has changed since): why?\n  > two");
  console.log("review ok");
}
