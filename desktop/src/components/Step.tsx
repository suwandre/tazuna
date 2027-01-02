import { Brain, Check, ChevronRight, LoaderCircle, Pause, Square, X } from "lucide-react";
import { BROWSE, browser, useTaken } from "../lib/browser";
import { BROWSED_NOW, BROWSED_WAIT, isBrowser } from "../lib/onpage";
import { EARLIER_NOW, EARLIER_WAIT, isEarlier } from "../lib/earlier";
import { HEARD_NOW, HEARD_WAIT, isHear, pageSound } from "../lib/hearing";
import { isMake, MADE_NOW, MADE_WAIT } from "../lib/making";
import { langOf, Markdown } from "../lib/markdown";
import { ask, ChatsCtx } from "../lib/chats";
import { OnCtx } from "../lib/computers";
import { OpenPage } from "../lib/farpages";
import { Fragment, useContext, useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { tenths, type Change, type ToolStep } from "../lib/types";
import { editPiece, numbered, parse, placeEdit, wordMarks, type FileDiff, type Piece } from "../lib/unidiff";
import { asksHelper, editStart, lineCounts, linesOf, projectPath, readRange, resultCode, saysDone, shortPath, stripCd, withNotes, type Row } from "../lib/steps";
import { plain } from "../lib/ansi";
import { Printed } from "./Printed";
import { core } from "../lib/tazuna";
import { CopyMark, useCopy } from "./Copied";
import { CodeRow, MAX_ROWS, More } from "./DiffView";
import { Browsed } from "./Browsed";
import { Looked, openEarlier } from "./Earlier";
import { Heard } from "./Heard";
import { Seen } from "./Seen";
import { isSee, SEEN_NOW, SEEN_WAIT } from "../lib/seeing";
import { PicturesCtx } from "./Pictures";
import { dur } from "./Receipt";
import { Sep } from "./Sep";

const box = "mt-1 max-h-72 overflow-auto whitespace-pre-wrap break-words rounded-md bg-field px-2.5 py-2 font-mono text-[11.5px] leading-[1.5] text-ink-2 select-text";
// code (a diff, a file's text) on the card under a hairline, as an answer's code block: its row tints keep every text level
// at 4.5:1 there, which on `field` they did not; each row draws its own gutter and wrapping (CodeRow)
const codeBox = "mt-1 max-h-72 overflow-auto rounded-md border border-line bg-card py-1 font-mono text-[11.5px] leading-[1.5] select-text";

const bare = (name: string) => name.replace(/^mcp__\w+?__/, "");

/** A path from the conversation's folder (~ outside it): the folder faint and cut from its left when long, the file's name in
 * ink and never cut; the whole path on hover. `wrap`: never cut, broken over lines (the approval's: what is asked about is
 * read whole, "~/" and all). */
export function PathLabel({ path, cwd, className = "", wrap, interactive = true }: { path: string; cwd?: string | null; className?: string; wrap?: boolean; interactive?: boolean }) {
  const { dir, name } = shortPath(path, cwd);
  const canPeek = !useContext(OnCtx) && interactive && !!cwd && !wrap;
  const peek = (e: React.MouseEvent | React.KeyboardEvent) => {
    if (!canPeek || window.getSelection()?.toString()) return;
    e.stopPropagation();
    window.dispatchEvent(new CustomEvent("tazuna-peek", { detail: { path } }));
  };
  if (wrap) return <span title={path} className={`block break-all font-mono ${className}`}><span className="text-faint">{dir}</span><span className="text-ink">{name}</span></span>;
  return (
    <span title={canPeek ? `${path} (click to peek)` : path} onClick={canPeek ? peek : undefined}
      role={canPeek ? "button" : undefined} tabIndex={canPeek ? 0 : undefined}
      onKeyDown={canPeek ? (e) => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); peek(e); } } : undefined}
      className={`flex min-w-0 font-mono ${canPeek ? "cursor-pointer hover:underline hover:decoration-accent" : ""} ${className}`}>
      {dir && <span className="tz-ltrunc min-w-0 text-faint"><bdi dir="ltr">{dir}</bdi></span>}
      <span className="flex-none text-ink">{name}</span>
    </span>
  );
}

/** What one box of code may still draw: rows (MAX_ROWS, then "… N more lines") and coloured characters (past 60k its lines
 * are plain: colouring is a span per token). */
type Budget = { rows: number; chars: number };
const budget = (): Budget => ({ rows: MAX_ROWS, chars: 60_000 });
const tint = (b: Budget, text: string, lang: string) => ((b.chars -= text.length) >= 0 ? lang : "text");

/** An edit's piece as diff rows: + and − rows tinted whole, the changed words marked, coloured by the file's language;
 * each line's old and new number where they are known (`nums`, the review's two columns), never made up. A plain
 * function, not a component: it spends the box's budget once per drawing. */
function diffRows(piece: Piece, lang: string, nums: (number | null)[][] | null, b: Budget, w = digits(nums)): ReactNode {
  const marks = wordMarks(piece);
  const shown = piece.lines.slice(0, Math.max(0, b.rows));
  b.rows -= shown.length;
  return <>{shown.map((l, i) => <CodeRow key={i} text={l.slice(1)} kind={l[0]} mark={marks.get(i)} language={tint(b, l, lang)} nums={nums?.[i]} width={w} className="pl-1.5" />)}
    <More n={piece.lines.length - shown.length} /></>;
}

/** How wide a box's numbers are: its largest's digits. */
const digits = (nums: (number | null)[][] | null) => String(Math.max(0, ...(nums ?? []).flat().map((n) => n ?? 0))).length;

/** An edit's numbers: where its lines are in the turn's diff of its file (exactly, else none; none while it comes), when
 * the step's turn has a card (`card`); only without one where its result says (claude's older Edit's snippet: the file
 * then, so old and new from the same line). None for a piece that may have been rewritten later (`unsure`). */
function editNums(piece: Piece, diff: FileDiff | null, card: boolean, unsure: boolean, start: number | null): (number | null)[][] | null {
  if (unsure) return null;
  if (card) return diff && placeEdit(piece, diff);
  return start == null ? null : numbered({ ...piece, oldStart: start, newStart: start }).map((l) => [l.old, l.new]);
}

// a file's diff in a turn, parsed once per answer (core.turnDiff keeps the answer)
const parsedTurns = new WeakMap<object, FileDiff[]>();

/** The turn's real diff of an edit's file, where it can be had: the step's turn has a card (`card`), not undone, listing
 * the file (none outside the project or git). Its paths are the repository's: a project opened at a subfolder has them
 * under its prefix, which the answer says. Asked when the step unfolds (Given is drawn only then), once per mount (a
 * failed ask is asked again on the next unfold, never on a render), and not for a step none of whose pieces can be
 * numbered (`need`); null while it comes and where none came (a snapshot gone): no numbers, no error. */
function useTurnFile(change: Change | undefined, path: string | null, cwd: string | null | undefined, need: boolean): { card: boolean; diff: FileDiff | null } {
  const rel = path && change && !change.undone && need ? projectPath(path, cwd) : null;
  const listed = rel != null && change!.files.some((f) => f.path === rel || f.path.endsWith(`/${rel}`));
  const key = change?.key ?? String(change?.turn);
  const asked = useMemo(() => (listed ? core.turnDiff(change!.turn, key, rel!) : null), [listed, key, rel]);
  const [, redraw] = useState(0);
  useEffect(() => {
    if (!asked || asked.done !== undefined) return;
    let on = true;
    asked.then(() => on && redraw((n) => n + 1));
    return () => { on = false; };
  }, [asked]);
  const got = asked?.done;
  if (!got) return { card: !!change, diff: null };
  const files = parsedTurns.get(got) ?? parse(got.text);
  parsedTurns.set(got, files);
  return { card: true, diff: files.find((f) => f.path === got.prefix + rel) ?? null };
}

/** A file's lines (a read, a printed file, a search): their numbers in the gutter where the result gave them, a search over
 * several files with each file's name over its lines. */
function rowsBox(rows: Row[], lang: string, cwd?: string | null): ReactNode {
  const b = budget(), shown = rows.slice(0, b.rows);
  const gutter = shown.some((r) => r.n != null), w = String(shown.reduce((m, r) => Math.max(m, r.n ?? 0), 0)).length;
  let file: string | undefined;
  return (
    <div className={codeBox}>
      {shown.map((r, i) => {
        const head = r.path !== undefined && r.path !== file ? <PathLabel path={(file = r.path)} cwd={cwd} className="px-2.5 pt-1 text-[11px]" /> : null;
        return <Fragment key={i}>{head}<CodeRow text={r.code} plain={r.plain} language={tint(b, r.code, r.path ? langOf(r.path) ?? "text" : lang)} nums={gutter ? [r.n] : undefined} width={w} className="pl-1.5" /></Fragment>;
      })}
      <More n={rows.length - shown.length} />
    </div>
  );
}

const boxNote = (t: string) => <div className="px-2.5 pb-0.5 font-sans text-[11px] text-faint select-none">{t}</div>;

/** Copies a command whole (its cd too), on hover or focus at the box's corner. */
function CopyCommand({ text }: { text: string }) {
  const [done, copy] = useCopy("Could not copy the command. Select it and copy manually.");
  return (
    <button onClick={() => copy(text)} title="Copy the command" aria-label="Copy the command"
      className="absolute right-1 top-1 rounded p-1 text-faint opacity-0 hover:text-ink focus-visible:opacity-100 group-hover:opacity-100">
      <CopyMark done={done != null} /></button>
  );
}

/** Whether a tool writes files: its approval shows what would change (`Given`), not only the file's name. */
export const writes = (name: string) => /^(Edit|edit|Write|write|MultiEdit|multi_edit)$/.test(bare(name));

/** Whether a call's change is drawn (an edit's diff, a write's text): its result that only says it worked is then hidden. */
const drawsChange = (name: string, input?: Record<string, unknown> | null) => writes(name) && !!input
  && (typeof (input.old_string ?? input.old) === "string" || Array.isArray(input.edits) || typeof input.content === "string");

/** What a call was given, in its own shape: an edit as a diff (a multi-edit as each of its pieces), a write as its new file,
 * a command as itself (without its cd into the project), else the fields. `cap`: the box's height class (the approval's is
 * lower); `cwd`: the conversation's folder; `result`: the call's, where it tells an edit's line numbers. Drawn once per
 * content: each view of a reply brings new objects with the same text (a 6000-line write cost 170 ms a view). */
export function Given(props: { name: string; input: Record<string, unknown>;
  /** the box's height class where it is lower (the approval's): it takes the focus then, so the keyboard scrolls it */
  cap?: string; cwd?: string | null; result?: string;
  /** the step's turn, once it is over: an edit's lines numbered from its diff (none in an approval: the file's text then is
   * not known to the window) */
  change?: Change;
  /** an edit's pieces that get no numbers (replace_all's, rewritten later in the turn) */
  unsure?: boolean[] }) {
  const { name, input, cap, cwd, result, change, unsure } = props;
  const path = typeof (input.file_path ?? input.path) === "string" ? (input.file_path ?? input.path) as string : null;
  const { card, diff } = useTurnFile(/^(Edit|edit|MultiEdit|multi_edit)$/.test(bare(name)) ? change : undefined, path, cwd, !unsure?.every(Boolean));
  return useMemo(() => given(props, card, diff), [name, cap, cwd, result, JSON.stringify(input), JSON.stringify(unsure), card, diff]);
}

function given({ name, input, cap, cwd, result, unsure }: Parameters<typeof Given>[0], card: boolean, diff: FileDiff | null): ReactNode {
  const str = (k: string) => (typeof input[k] === "string" ? (input[k] as string) : null);
  const n = bare(name), file = str("file_path") ?? str("path"), lang = langOf(file) ?? "text";
  const frame = cap ? codeBox.replace("max-h-72", cap) : codeBox;
  // claude's Edit names them old_string and new_string, the own loop's edit old and new
  const before = str("old_string") ?? str("old"), after = str("new_string") ?? str("new");
  const scroll = cap ? { tabIndex: 0, role: "region", "aria-label": "What would change" } : {};
  if (/^(Edit|edit)$/.test(n) && before != null) {
    const piece = editPiece(before, after ?? "");
    // replace_all changes every place the text is; the diff shows the text once (numbered where there was only one)
    return <div {...scroll} className={frame}>{input.replace_all === true && boxNote("all occurrences")}{diffRows(piece, lang, editNums(piece, diff, card, !!unsure?.[0], editStart(result, after ?? "")), budget())}</div>;
  }
  if (/^(MultiEdit|multi_edit)$/.test(n) && Array.isArray(input.edits)) {
    const edits = input.edits as { old_string?: string; new_string?: string; old?: string; new?: string; replace_all?: boolean }[], b = budget();
    // each piece numbered on its own, in one gutter's width (their code in one column; one without numbers gets an empty
    // gutter where another has them)
    const pieces = edits.map((e) => editPiece(e.old_string ?? e.old ?? "", e.new_string ?? e.new ?? ""));
    const placed = pieces.map((p, i) => editNums(p, diff, card, !!unsure?.[i], null)), any = placed.some(Boolean);
    const nums = placed.map((n, i) => n ?? (any ? pieces[i].lines.map(() => [null, null]) : null)), w = digits(nums.flatMap((n) => n ?? []));
    return <div {...scroll} className={frame}>{edits.map((e, i) => <div key={i} className={i ? "mt-1 border-t border-line-soft pt-1" : ""}>
      {e.replace_all === true && boxNote("all occurrences")}{diffRows(pieces[i], lang, nums[i], b, w)}</div>)}</div>;
  }
  if (/^(Write|write)$/.test(n) && str("content") != null) {
    const lines = linesOf(str("content")!), w = String(lines.length).length, b = budget(), shown = lines.slice(0, b.rows);
    // "new file" only where the result says it made one (claude's); before a result, or the own loop's "ok", it may write
    // over a file: "whole file"
    const made = /^File created successfully at: /.test(result ?? "");
    return (
      <div {...scroll} className={frame}>
        {boxNote(`${made ? "new file" : "whole file"}, ${lines.length} line${lines.length === 1 ? "" : "s"}`)}
        {shown.map((l, i) => <CodeRow key={i} text={l} language={tint(b, l, lang)} nums={[i + 1]} width={w} className="pl-1.5" />)}
        <More n={lines.length - shown.length} />
      </div>
    );
  }
  if (str("command") != null) {
    // without its cd into the project (a folder in it said before it); the whole command on hover and in Copy
    const whole = str("command")!, { cmd, dir } = stripCd(whole, cwd);
    return <div title={dir != null ? whole : undefined} className={`${box} group relative pr-8`}>{dir && <span className="text-faint select-none">in {dir} </span>}$ {cmd}<CopyCommand text={whole} /></div>;
  }
  // a read in words: which file, which lines (its offset as the core reads it: "100,140" is lines 100 to 140)
  if (/^(Read|read)$/.test(n) && file != null) {
    const r = readRange(input.offset, input.limit);
    return <div className={`${readLine} flex`}><PathLabel path={file} cwd={cwd} />{r?.count ? <span className="flex-none">, lines {r.from}–{r.from + r.count - 1}</span> : ""}</div>;
  }
  return <Fields value={input} />;
}

const readLine = "mt-1 px-1 font-mono text-[11.5px] text-ink-2 select-text";

/** `inline code` in a value drawn as code, not with its backticks */
const code = (t: string) => t.split(/(`[^`]+`)/).map((p, i) => (p.startsWith("`") && p.endsWith("`") && p.length > 2 ? <code key={i} className="rounded bg-hover px-1 font-mono text-[11.5px]">{p.slice(1, -1)}</code> : p));

/** "failure_scenario" → "Failure scenario" */
const label = (k: string) => k.replace(/[_-]+/g, " ").replace(/([a-z])([A-Z])/g, "$1 $2").toLowerCase().replace(/^./, (c) => c.toUpperCase());

/** Data as labelled lines (a list of findings as one card each), not JSON: what a call was given, what came back. */
function Fields({ value }: { value: unknown }) {
  if (Array.isArray(value)) return <>{value.map((v, i) => <Fields key={i} value={v} />)}</>;
  if (value && typeof value === "object") {
    return (
      <div className="mt-1 rounded-md bg-field px-2.5 py-2 text-[12px] leading-[1.5] text-ink-2 select-text">
        {Object.entries(value as Record<string, unknown>).map(([k, v]) => (
          <div key={k} className="py-0.5"><span className="text-faint">{label(k)}</span>{" "}
            {v && typeof v === "object" ? <Fields value={v} /> : <span className="whitespace-pre-wrap break-words">{code(String(v))}</span>}</div>
        ))}
      </div>
    );
  }
  return <div className={`${box} font-sans`}>{String(value)}</div>;
}

// what files and commands return is shown as it is; other tools' text (a skill's, a subagent's, a page's) is read as
// prose: its markdown drawn, its JSON as labelled lines (a skill's findings came as ```json in a code box, 2026-11-18)
const RAW = /^(Bash|bash|Read|read|Grep|Glob|search|list|Edit|edit|Write|write|MultiEdit|multi_edit|NotebookEdit|BashOutput|PowerShell)$/;

/** A command and what it printed in one box, as a terminal has them: under a row that names it already, the command in a box
 * of its own over its output's said it three times (review 55). Not one of many lines, nor one that prints a file (its
 * lines are code): those keep a box each. */
function CommandBox({ command, text, ok, cwd }: { command: string; text: string; ok: boolean; cwd?: string | null }) {
  return useMemo(() => {
    const { cmd, dir } = stripCd(command, cwd);
    return <div className={`${box} group relative pr-8`}><div title={dir != null ? command : undefined} className="text-ink">{dir && <span className="text-faint select-none">in {dir} </span>}<span className="text-faint select-none">$ </span>{cmd}</div>
      <div className={`mt-1 ${ok ? "" : "text-bad"}`}><Printed text={withNotes(text)} /></div><CopyCommand text={command} /></div>;
  }, [command, text, ok, cwd]);
}
/** The command a step's details show with its output in one box, or null. */
function oneBox(t: ToolStep): string | null {
  const c = t.input?.command;
  return typeof c === "string" && /^(Bash|bash)$/.test(bare(t.name ?? "")) && !!t.result && c.length < 400 && linesOf(c).length <= 4 && !(t.ok && resultCode(t.name!, t.input, "")) ? c : null;
}

/** A thought's words, its `code` and **bold** drawn (they stood there with their marks, review 55). */
const Words = ({ text }: { text: string }) => <>{text.split(/(`[^`\n]+`|\*\*[^*\n]+\*\*)/).map((p, i) => (i % 2 === 0 ? p : p[0] === "`"
  ? <code key={i} className="rounded bg-hover px-1 font-mono text-[11px]">{p.slice(1, -1)}</code> : <strong key={i} className="font-semibold text-ink">{p.slice(2, -2)}</strong>))}</>;

function Result(props: { name: string; text: string; ok: boolean; input?: Record<string, unknown> | null; cwd?: string | null }) {
  const { name, text, ok, input, cwd } = props;
  // drawn once per content, as Given
  return useMemo(() => result(props), [name, text, ok, cwd, JSON.stringify(input ?? null)]);
}

function result({ name, text, ok, input, cwd }: Parameters<typeof Result>[0]): ReactNode {
  if (RAW.test(bare(name))) {
    // a file's text (a read, a command that prints one file, a numbered search): as code, its numbers in a gutter
    const file = ok ? resultCode(name, input, plain(text)) : null;
    return file ? rowsBox(file.rows, file.lang ?? "text", cwd) : <div className={`${box} ${ok ? "" : "text-bad"}`}><Printed text={withNotes(text)} /></div>;
  }
  try {
    const v = JSON.parse(text);
    if (v && typeof v === "object") return <Fields value={v} />;
  } catch { /* not JSON as a whole: prose with perhaps a block of it */ }
  // a fenced block of JSON becomes labelled lines; the rest is markdown, without claude's wrapper around a skill's answer
  const parts = text.replace(/^Skill "[^"]*" completed[^\n]*\n+(Result:\s*\n)?/, "").split(/```(?:json)?[ \t]*\n([\s\S]*?)```/);
  return (
    // (a page's or a skill's pictures are their words: only the agent's own answer shows pictures)
    <PicturesCtx.Provider value={null}><div className={`mt-1 rounded-md bg-field px-2.5 py-2 text-[12.5px] ${ok ? "text-ink-2" : "text-bad"}`}>
      {parts.map((p, i) => {
        if (i % 2 === 0) return p.trim() ? <div key={i} className="prose-answer !font-sans !text-[12.5px] !leading-[1.55]"><Markdown text={p.trim()} /></div> : null;
        try { return <Fields key={i} value={JSON.parse(p)} />; } catch { return <pre key={i} className="font-mono text-[11.5px]">{p}</pre>; }
      })}
    </div></PicturesCtx.Provider>
  );
}

/** A step's time: to the tenth under a minute, then as the reply's ("40 min 2 s"). */
const took = (secs: number) => (secs < 60 ? tenths(secs) : dur(secs));

/** Seconds since a running step began (`began`, Unix ms), ticking between the core's views (it sends one only when something
 * changes, so a long command's time stood still). Without it (an older core), its last count plus the time since that count
 * came, which starts again when the conversation is left and opened. */
export function Elapsed({ secs, began }: { secs: number; began?: number }) {
  const [since, setSince] = useState(() => ({ secs, at: Date.now() }));
  const [, tick] = useState(0);
  useEffect(() => setSince({ secs, at: Date.now() }), [secs]);
  useEffect(() => { const t = setInterval(() => tick((n) => n + 1), 500); return () => clearInterval(t); }, []);
  const now = began == null ? since.secs + (Date.now() - since.at) / 1000 : (Date.now() - began) / 1000;
  return now < 1 ? null : <>{took(now)}</>;
}

/** What a done step says of itself beside its name: an edit's lines, a write's length, a command's tests. */
function Said({ t }: { t: ToolStep }) {
  const n = useMemo(() => (t.ok && !t.running && !t.stopped && !t.declined ? lineCounts(t) : null), [t.id, t.name, t.ok, t.running, t.stopped, t.declined]);
  const [passed, failed] = t.tests ?? [0, 0];
  if (!n && !(passed || failed)) return null;
  return (
    <span className="flex flex-none items-baseline gap-1.5 whitespace-nowrap text-[12px] tabular-nums">
      {n && ("lines" in n ? <span className="text-faint">{n.lines} line{n.lines === 1 ? "" : "s"}</span> : <>
        {(n.added > 0 || !n.removed) && <span className="text-ok">+{n.added}</span>}{n.removed > 0 && <span className="text-bad">−{n.removed}</span>}{n.every && <span className="text-faint">at every place</span>}</>)}
      {failed > 0 && <span className="text-bad">{failed} failed</span>}{passed > 0 && <span className={failed ? "text-faint" : "text-ok"}>{passed} pass</span>}
    </span>
  );
}

// a step still going says so: "Running npm test", then "Ran npm test"; one that waits for your answer has not started:
// "Waits for you: run npm install"
const WAIT: Record<string, string> = { Read: "Read", Ran: "Run", Edited: "Edit", Wrote: "Write", Searched: "Search", Listed: "List", Fetched: "Fetch", ...EARLIER_WAIT, ...HEARD_WAIT, ...SEEN_WAIT, ...MADE_WAIT, ...BROWSED_WAIT };
const NOW: Record<string, string> = { Read: "Reading", Ran: "Running", Edited: "Editing", Wrote: "Writing", Searched: "Searching", Listed: "Listing", Fetched: "Fetching", ...EARLIER_NOW, ...HEARD_NOW, ...SEEN_NOW, ...MADE_NOW, ...BROWSED_NOW };

// A step before the answer, one line; a click opens what it was given and what came back (or the reasoning, where the
// model shows it). Steps with nothing more to show do not open.
export function Step({ t, solo }: { t: ToolStep;
  /** the reply's only step, a thought: open at once when its fold opens ("Thought 6 s", one click to the reasoning, not two;
   * review 16) */
  solo?: boolean }) {
  // (not while it is still coming: liveState tracks preview -> full -> folded cleanly; review 25, D6)
  const [open, setOpen] = useState(!!solo && t.kind === "thinking" && !!t.text?.trim() && !t.running);
  const [liveState, setLiveState] = useState<"preview" | "full" | "folded">("preview");
  const isLiveThink = t.kind === "thinking" && !!t.running && !!t.text?.trim();
  const tail = isLiveThink && liveState === "preview";
  const shownOpen = isLiveThink ? liveState === "full" : open;
  const expanded = isLiveThink ? liveState !== "folded" : open;
  const tailRef = useRef<HTMLDivElement>(null);
  const [tailOver, setTailOver] = useState(false);
  useLayoutEffect(() => {
    const el = tailRef.current;
    if (!tail || !el) { setTailOver(false); return; }
    setTailOver(el.scrollHeight > el.clientHeight + 2);
  }, [tail, t.text]);
  const toggleStep = () => {
    if (isLiveThink) {
      // Short ≤5-line live thoughts fold immediately on click; overflowing ones cycle preview -> full -> folded (review 25, D6).
      setLiveState((s) => (s === "preview" ? (tailOver ? "full" : "folded") : s === "full" ? "folded" : "preview"));
    } else {
      setOpen((o) => !o);
    }
  };
  const taken = useTaken(), on = useContext(OnCtx), chats = useContext(ChatsCtx);
  // a look at earlier conversations: what it found as conversations to open; its words are in the row already. (Before the
  // returns below: a thought that ends while it is on screen takes one of them, and every hook has to have run)
  const thinking = t.kind === "thinking", past = !thinking && isEarlier(t.name ?? "") && !t.declined;
  const handle = past && typeof t.input?.conversation === "string" ? t.input.conversation.trim().replace(/^(?:chat )?\[?|\]$/gi, "").toLowerCase() : null;
  const chat = handle ? chats.get(handle) : undefined;
  useEffect(() => { if (handle && t.ok && !chat) ask([handle]); }, [handle, t.ok, chat]);
  // (a tool's own name stays as it is)
  const asks = WAIT[t.verb] ? WAIT[t.verb].charAt(0).toLowerCase() + WAIT[t.verb].slice(1) : t.verb;
  // what the model said between its steps: a quiet line in its place, not the answer
  if (t.kind === "said") return <div className="prose-answer py-0.5 !font-sans !text-[12.5px] !leading-[1.55] text-muted [&_p]:!mb-1"><Markdown text={t.text ?? ""} /></div>;
  // the reply's only step, a thought with words: its fold ("Thought 3 s") opens straight to them, not to a second
  // "Thought · ~42 tokens" row with its own chevron (review 20)
  if (solo && thinking && t.text?.trim() && !t.running) return <div className={`${box} font-serif`}><Words text={t.text} /></div>;
  // a step on a page: what it did there, one line each, and what the page said
  const paged = !thinking && isBrowser(t.name ?? "") && !t.declined;
  // (it goes no further while you have the page: said here too, with the way back)
  const held = taken && paged && t.running && !t.waiting ? taken : null;
  // a read's row says which file already: its details are the file's lines alone
  const read = !thinking && /^(Read|read)$/.test(bare(t.name ?? "")), given = !read && !!t.input && Object.keys(t.input).length > 0, whole = thinking ? null : oneBox(t);
  const more = past ? !!t.result : thinking ? !!t.text?.trim() : given || !!t.result || !!t.why;
  const path = (k: string) => (typeof t.input?.[k] === "string" ? (t.input[k] as string) : null);
  const heard = !thinking && isHear(t.name ?? "") && !t.declined && t.ok && !!t.result && !t.running;
  const seen = !thinking && isSee(t.name ?? "") && !t.declined && t.ok && !!t.result && !t.running;
  const file = !thinking && ((isHear(t.name ?? "") && !pageSound(t.input?.path)) || isSee(t.name ?? "") || /^(Read|read|Edit|edit|Write|write|MultiEdit|multi_edit)$/.test(bare(t.name ?? ""))) ? path("file_path") ?? path("path") : null;
  // a subagent: its own conversation opens beside this one (App listens for "tazuna-agent")
  const agent = !thinking && asksHelper(t.name ?? "") && !!t.id && !t.stopped;
  return (
    <div className="text-[12.5px] text-muted">
      <div className="group/step flex items-center gap-2">
      <button disabled={!more} onClick={toggleStep} aria-expanded={more ? expanded : undefined} className="-mx-1.5 flex min-w-0 items-center gap-2 rounded-md px-1.5 py-0.5 text-left disabled:cursor-default">
        {/* still going: the icon moves and the words shimmer (the CLI's spinner, here); one that waits for your answer has
            not started, so nothing turns: the dot its conversation has in the sidebar */}
        {t.waiting || held ? <span aria-hidden="true" className="mx-1 size-1.5 flex-none rounded-full bg-warn" />
          // held until the plan has room again: nothing turns
          : t.paused ? <Pause size={12} strokeWidth={2} className="mx-px flex-none text-warn" aria-label="paused" />
          : thinking ? <Brain size={14} strokeWidth={1.5} className={`flex-none ${t.running ? "animate-pulse text-live" : "text-faint"}`} />
          : t.running ? <LoaderCircle size={14} strokeWidth={1.75} className="flex-none animate-spin text-live" />
          // cut off when its reply was stopped: neither done nor failed
          : t.stopped || t.declined ? <Square size={10} strokeWidth={2} fill="currentColor" className="mx-0.5 flex-none text-faint" aria-label={t.declined ? (t.refused ? "refused" : "declined") : "stopped"} />
          // green is for what is known to have gone well: a pipe hides the exit code of what feeds it
          : t.ok ? <Check size={14} strokeWidth={1.5} className={`flex-none ${t.unclear ? "text-faint" : "text-ok"}`}>{t.unclear && <title>It ran. Its output went through a pipe, which hides whether it failed.</title>}</Check>
          : <X size={14} strokeWidth={1.75} className="flex-none text-bad" aria-label="failed" />}
        {/* one baseline for its words, whatever their font (Transcript.tsx, CheckRow) */}
        <span className="flex min-w-0 items-baseline gap-2 leading-[18px]">
        <span className={`flex-none whitespace-nowrap ${t.running && !t.waiting && !t.paused && !held ? "tz-live" : ""}`}>{t.waiting ? <>Waits for you: <span className="text-ink-2">{asks}</span></> : t.paused && !agent ? <>Next: <span className="text-ink-2">{asks}</span></> : t.running ? (NOW[t.verb] ?? t.verb) : t.declined ? (WAIT[t.verb] ?? t.verb) : t.verb}</span>
        {/* a file from the conversation's folder, its name in ink; anything else as the core named it */}
        {file ? <PathLabel path={file} cwd={t.cwd} interactive={false} className="text-[11.5px]" /> : pageSound(t.input?.path) && isHear(t.name ?? "") ? <span className="truncate text-ink-2">{t.target}</span> : !t.target && chat ? <span className="truncate text-ink-2">“{chat.title}”</span> : t.target && <span title={typeof t.input?.command === "string" ? t.input.command.slice(0, 600) : t.target} className={`truncate text-ink-2 ${handle || paged || isMake(t.name ?? "") ? "" : "font-mono text-[11.5px]"}`}>{t.target}</span>}
        {/* (-ml-2 takes back the row's gap: the hairline has the same room on both sides) */}
        {t.detail && <span className="-ml-2 flex flex-none items-center whitespace-nowrap text-faint"><Sep /><span className="self-baseline">{t.detail}</span></span>}
        {t.stopped && <span className="-ml-2 flex items-center text-faint"><Sep /><span className="self-baseline">stopped</span></span>}
        {t.declined && <span className="-ml-2 flex items-center text-faint"><Sep /><span className="self-baseline">{t.refused ? "refused" : "declined"}</span></span>}
        {!thinking && <Said t={t} />}
        {/* the time beside the step, not at the far right (the eye went 600 px for it), from a second up: under it, it was
            "<0.1 s" on every row (review 55) */}
        {!thinking && !t.waiting && !t.paused && (t.running || t.secs >= 1) && <span className="flex-none whitespace-nowrap text-[12px] tabular-nums text-faint empty:hidden">{t.running ? <Elapsed secs={t.secs} began={t.since} /> : took(t.secs)}</span>}
        </span>
        {more && <ChevronRight size={13} strokeWidth={1.5} className={`flex-none text-faint transition-transform duration-150 ${expanded ? "rotate-90" : ""}`} />}
      </button>
      {file && t.cwd && !on && <button type="button" onClick={() => window.dispatchEvent(new CustomEvent("tazuna-peek", { detail: { path: file } }))}
        title={`Peek ${file}`} className="flex-none rounded px-1.5 py-0.5 text-[11.5px] text-faint opacity-0 transition-opacity hover:bg-hover hover:text-accent-ink focus-visible:opacity-100 group-hover/step:opacity-100">Peek</button>}
      {t.ok && !t.running && <OpenPage path={file} />}
      {agent && <button onClick={() => window.dispatchEvent(new CustomEvent("tazuna-agent", { detail: t.id }))} title="See what this subagent did: its reasoning, steps and answers"
        className="flex-none rounded px-1.5 py-px text-[12px] text-accent-ink">{t.running ? "Watch" : "Open"}</button>}
      {held && <span className="flex flex-none items-center gap-1 whitespace-nowrap text-ink-2">You have the page<button onClick={() => void browser.give(held)} title="tazuna looks at the page again and goes on" className="rounded px-1.5 py-px text-[12px] text-accent-ink hover:bg-hover">Give it back</button></span>}
      {paged && t.running && !t.waiting && !held && <button onClick={() => window.dispatchEvent(new Event(BROWSE))} title="See the page, as it works on it"
        className="flex-none rounded px-1.5 py-px text-[12px] text-accent-ink hover:bg-hover">Watch</button>}
      {handle && t.ok && !t.running && <button onClick={() => openEarlier(handle, Number(t.input?.message) || undefined)} title="Open that conversation"
        className="flex-none rounded px-1.5 py-px text-[12px] text-accent-ink hover:bg-hover">Open</button>}
      </div>
      {/* a thought still coming: its latest lines under the row; top fade activates ONLY once content overflows 5 lines
          so lines 1–5 are crisp full-contrast from token #1 (review 24: unconditional mask erased lines 1–2) */}
      {tail && <div ref={tailRef} aria-live="off" className={`${box} font-serif !max-h-[calc(16px+5lh)] !overflow-hidden flex flex-col justify-end ${tailOver ? "[mask-image:linear-gradient(to_bottom,transparent_4px,#000_28px)]" : ""}`}><div><Words text={t.text!.trimStart()} /></div></div>}
      {shownOpen && t.why && <p className="mt-0.5 whitespace-pre-wrap break-words font-serif text-[12.5px] leading-[1.5] text-ink-2 select-text"><Words text={t.why} /></p>}
      {shownOpen && (thinking ? <div className={`${box} font-serif`}><Words text={t.text!} /></div> : past && t.ok ? <Looked result={t.result ?? ""} query={typeof t.input?.query === "string" ? t.input.query : ""} handle={handle} /> : heard ? <Heard result={t.result!} name={path("path") ?? "the recording"} question={path("question") ?? undefined} /> : seen ? <Seen result={t.result!} path={path("path") ?? ""} cwd={t.cwd} question={path("question") ?? undefined} /> : paged ? <Browsed input={t.input} result={t.result ?? ""} ok={t.ok} /> : <>
        {whole != null && <CommandBox command={whole} text={t.result!} ok={t.ok} cwd={t.cwd} />}
        {given && whole == null && <Given name={t.name ?? ""} input={t.input!} cwd={t.cwd} result={t.result} change={t.change} unsure={t.unsure} />}
        {/* an edit's or a write's "updated successfully" says nothing its diff does not */}
        {t.result && whole == null && !(t.ok && drawsChange(t.name ?? "", t.input) && saysDone(t.result)) && <Result name={t.name ?? ""} text={t.result} ok={t.ok} input={t.input} cwd={t.cwd} />}
      </>)}
    </div>
  );
}

/** A check: `npx tsx -e 'import("./src/components/Step.tsx").then(m => m.demo())'`. */
export async function demo() {
  const { renderToStaticMarkup: html } = await import("react-dom/server");
  const must = (ok: unknown, what: string) => { if (!ok) throw new Error(`step: ${what}`); };
  // "new file" only where the result says it made one; before it, or after the own loop's "ok", it may have written over one
  const write = (result?: string) => html(<Given name="Write" input={{ file_path: "/p/a.ts", content: "a\n\nb\n" }} result={result} />);
  must(write().includes("whole file, 3 lines") && write("ok").includes("whole file") && write("The file /p/a.ts has been updated successfully.").includes("whole file")
    && write("File created successfully at: /p/a.ts").includes("new file, 3 lines"), "new file or whole file");
  // a blank line is a <br> (a blank line in a copy, no space)
  must(/data-n="2"[^>]*><\/span><span class="[^"]*"[^>]*><br\/><\/span>/.test(write()), "a blank line is not a <br>");
  // long lines plain and unmarked, rows capped, all of it quick (a 200 KB line took 12 s in the approval)
  const minified = "var a=1,b=\"x\";".repeat(15_000), t0 = performance.now();
  const one = html(<Given name="Write" input={{ file_path: "/p/a.js", content: minified }} cap="max-h-40" />);
  const edit = html(<Given name="Edit" input={{ file_path: "/p/a.js", old_string: minified, new_string: `${minified}1` }} />);
  const many = html(<Given name="Write" input={{ file_path: "/p/a.ts", content: Array.from({ length: 6000 }, (_, i) => `const a${i} = "${"x".repeat(80)}"; // ${i}`).join("\n") }} />);
  const ms = performance.now() - t0;
  must(!one.includes("tok-") && !edit.includes("<mark") && !edit.includes("tok-"), "a long line is coloured or marked");
  must(many.includes("… 5000 more lines") && (many.match(/data-n="\d+"/g) ?? []).length === 1000, "a long file's rows are not capped");
  // past the box's 60k characters (about 600 of these lines) its lines are plain
  const tail = many.slice(many.lastIndexOf('data-n="999"'));
  must(many.includes("tok-keyword") && !tail.includes("tok-"), "colours past the budget");
  must(ms < 1500, `three huge inputs took ${Math.round(ms)} ms`);
  // replace_all said; the own loop's range offset in the read's line
  must(html(<Given name="Edit" input={{ file_path: "/p/a.ts", old_string: "a", new_string: "b", replace_all: true }} />).includes("all occurrences"), "replace_all");
  must(html(<Given name="read" input={{ path: "/p/a.ts", offset: "100,140" }} cwd="/p" />).includes("lines 100–140"), "a range offset");
  // review of N1: numbers from the turn's diff once it came, none while it comes; the old snippet's only without a card
  const snippet = "The file /p/a.ts has been updated. Here's the result of running `cat -n` on a snippet of the edited file:\n    40→x\n    41→B";
  const ed = { file_path: "/p/a.ts", old_string: "x\nb", new_string: "x\nB" }, d = parse("diff --git a/a.ts b/a.ts\n--- a/a.ts\n+++ b/a.ts\n@@ -1,2 +1,2 @@\n x\n-b\n+B\n")[0];
  const nums = (h: string) => (h.match(/data-n="\d+"/g) ?? []).map((m) => m.slice(8, -1)).join(",");
  const draw = (props: Parameters<typeof Given>[0], card: boolean, diff: FileDiff | null) => html(<>{given(props, card, diff)}</>);
  must(nums(draw({ name: "Edit", input: ed, result: snippet }, true, null)) === "", "numbers while the diff comes");
  must(nums(draw({ name: "Edit", input: ed, result: snippet }, false, null)) === "40,40,41,41", "the snippet's numbers without a card");
  must(nums(draw({ name: "Edit", input: ed, result: snippet }, true, d)) === "1,1,2,2", "the diff's numbers");
  must(nums(draw({ name: "Edit", input: ed, unsure: [true] }, true, d)) === "", "a piece rewritten later numbered");
  // a multi-edit's piece without numbers has an empty gutter beside a numbered one (their code in one column)
  const multi = draw({ name: "MultiEdit", input: { file_path: "/p/a.ts", edits: [{ old_string: "b", new_string: "B" }, { old_string: "zz", new_string: "yy" }] } }, true, d);
  must(nums(multi) === "2,2" && (multi.match(/class="tz-gut/g) ?? []).length === 12, "a multi-edit's gutters do not line up");
  // how it went, as far as it is known: green only for that, and one not allowed by tazuna is not "declined" by you (review 55)
  const ran = (more: Partial<ToolStep>) => html(<Step t={{ kind: "tool", name: "Bash", verb: "Ran", target: "make | tail -5", secs: 0, ok: true, input: { command: "make | tail -5" }, ...more }} />);
  must(ran({}).includes("text-ok") && !ran({ unclear: true }).includes("text-ok") && ran({ unclear: true }).includes("hides whether it failed"), "a pipe's hidden exit code ticked green");
  must(ran({ ok: false, declined: true, refused: true }).includes(">refused<") && ran({ ok: false, declined: true }).includes(">declined<") && !ran({ ok: false, declined: true, refused: true }).includes("text-bad"), "refused and declined");
  // a running one's time is from when it began, not from when it is drawn (40 minutes were 1 s again, the user, 2027-01-01)
  must(ran({ running: true, since: Date.now() - 2_402_000 }).includes(">40 min 2 s<") && ran({ running: true, since: Date.now() - 5_530 }).includes(">5.5 s<"), "a running step's time");
  must(!/>[\d.<]+ s</.test(ran({ running: true, since: Date.now() + 60_000 })), "begun on a computer whose clock is ahead");
  must(ran({ secs: 59.94 }).includes(">59.9 s<") && ran({ secs: 312 }).includes(">5 min 12 s<"), "a done step's time");
  console.log(`step ok (${Math.round(ms)} ms)`);
}
