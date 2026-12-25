import { Check, ChevronDown, ChevronRight, MessageSquare, Plus, X } from "lucide-react";
import { memo, useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { langOf } from "../lib/markdown";
import { folds, isOn, rowsOf, said, staged, statusOf, type Note, type Shown } from "../lib/review";
import { keysOf } from "../lib/types";
import { numbered, sideBySide, wordMarks, type Piece } from "../lib/unidiff";
import { quietButton } from "./Controls";
import { CodeRow } from "./DiffView";
import { Counts, Sep } from "./Sep";

/** What a file's card asks of the review around it. One object for the review's life, so a card is drawn again only when
 * something of its own changed (a letter typed in a comment drew 20,000 lines). */
export type Ops = {
  act: (f: Shown, what: "stage" | "unstage" | "revert", k: number | null) => Promise<void>;
  view: (path: string) => void;
  fold: (path: string, open: boolean) => void;
  /** opens the comment on a line, a new one or the one there */
  comment: (f: Shown, k: number, i: number) => void;
  /** back to a draft; what is typed, kept without drawing anything */
  write: (id: number) => void;
  type: (id: number, text: string) => void;
  /** `save`: keeps the text as the comment; `draft`: closes the editor and keeps what was typed; `drop`: without it */
  close: (id: number, how: "save" | "draft" | "drop", text?: string) => void;
  remove: (id: number) => void;
  /** the drawing of a far part of the diff, by its key, for whoever goes there */
  parts: Map<string, () => void>;
  /** the row gone to while its file was folded: drawn with it */
  wanted: { key: string | null };
  /** about how many letters a row holds before it wraps */
  letters: { n: number };
};

/** Rows drawn at once. A diff past `EAGER` rows draws the parts near the window alone (20,000 lines were 340,000 elements);
 * what was drawn stays, so a selection over it copies whole. */
export const PART = 120, EAGER = 2000;
export const partKey = (path: string, k: number, i: number) => `${path}\0${k}\0${Math.floor(i / PART)}`;

// one observer for each scrolling pane, telling a part that the window came near it
const watchers = new WeakMap<Element, { io: IntersectionObserver; near: Map<Element, () => void> }>();
function watch(el: Element, near: () => void) {
  const root = el.closest("[data-review-find-root]");
  if (!root) return;
  let w = watchers.get(root);
  if (!w) {
    const calls = new Map<Element, () => void>();
    w = { near: calls, io: new IntersectionObserver((es) => es.forEach((e) => { if (e.isIntersecting) calls.get(e.target)?.(); }), { root, rootMargin: "1500px 0px" }) };
    watchers.set(root, w);
  }
  const mine = w;
  mine.near.set(el, near); mine.io.observe(el);
  return () => { mine.near.delete(el); mine.io.unobserve(el); };
}

/** Some rows of a piece, or their height until the window is near. Where they turn out taller or shorter above what is in
 * view, the pane moves by as much, so what is read stays. */
function Part({ id, height, eager, ops, rows }: { id: string; height: number; eager: boolean; ops: Ops; rows: () => ReactNode }) {
  const [on, setOn] = useState(() => eager || ops.wanted.key === id);
  const box = useRef<HTMLDivElement>(null), was = useRef<number | null>(null);
  useEffect(() => {
    if (on || !box.current) return;
    const draw = () => { was.current = box.current?.getBoundingClientRect().height ?? null; setOn(true); };
    ops.parts.set(id, draw);
    const off = watch(box.current, draw);
    return () => { ops.parts.delete(id); off?.(); };
  }, [on, id]);
  useLayoutEffect(() => {
    const el = box.current, root = el?.closest("[data-review-find-root]");
    if (!on || was.current === null || !el || !root) return;
    const r = el.getBoundingClientRect(), more = r.height - was.current;
    was.current = null;
    if (r.top < root.getBoundingClientRect().top && Math.abs(more) >= 1) root.scrollTop += more;
  }, [on]);
  return <div ref={box} style={on ? undefined : { height }}>{on && rows()}</div>;
}

const quiet = "min-h-6 shrink-0 rounded px-2 py-0.5 text-[12px] hover:bg-hover disabled:opacity-50";

/** Stage (or Unstage) and Revert, for a file or one piece. Revert takes a second click within three seconds. */
function Acts({ held, what, busy, act }: { held: 0 | 1 | 2; what: "file" | "piece"; busy: boolean; act: (what: "stage" | "unstage" | "revert") => void }) {
  const [armed, setArmed] = useState(false), t = useRef<ReturnType<typeof setTimeout>>(undefined);
  useEffect(() => () => clearTimeout(t.current), []);
  const it = what === "file" ? " file" : "";
  return <>
    {held > 0 && <span title={held === 2 ? "All of it is in the next commit" : "The next commit has a part of this, or an earlier version"}
      className={`flex shrink-0 items-center gap-1 text-[12px] ${held === 2 ? "text-ok" : "text-muted"}`}>{held === 2 && <Check size={12} strokeWidth={2} aria-hidden="true" />}{held === 2 ? "Staged" : "Partly staged"}</span>}
    {held === 2
      ? <button disabled={busy} onClick={() => act("unstage")} title="Leave it out of the next commit; the file stays as it is" className={`${quiet} text-muted hover:text-ink`}>Unstage{it}</button>
      : <button disabled={busy} onClick={() => act("stage")} title={what === "file" ? "Add the whole file's changes to the next commit" : "Add this piece to the next commit (git add, for this piece)"} className={`${quiet} text-muted hover:text-ink`}>Stage{it}</button>}
    <button disabled={busy} title={what === "file" ? "Take the whole file's changes out of the work tree" : "Take this piece out of the files"}
      onClick={() => { clearTimeout(t.current); if (!armed) { setArmed(true); t.current = setTimeout(() => setArmed(false), 3000); return; } setArmed(false); act("revert"); }}
      className={`${quiet} ${armed ? "bg-bad/15 font-medium text-bad" : "text-bad"}`}>{armed ? "Click again to revert" : `Revert${it}`}</button>
  </>;
}

/** One file of the review: its header (folded by a click on its name), a sentence for what its lines do not say, its pieces. */
export const ReviewFile = memo(function ReviewFile({ f, viewed, open, split, canAct, notes, writing, active, at, eager, loading, ops }: {
  f: Shown; viewed: "yes" | "stale" | null;
  /** unfolded or folded by hand; undefined: as it starts (`folds`, and folded once viewed) */ open: boolean | undefined;
  split: boolean; canAct: boolean; notes: Note[]; writing: number | null; active: number | null;
  /** the number of its first row for Find: its name's, then its lines' */ at: number;
  /** how many of its rows are drawn from the start (all: Infinity) */ eager: number; loading: boolean; ops: Ops;
}) {
  const why = folds(f), shut = !(open ?? (viewed !== "yes" && !why)), about = said(f), can = canAct && !f.facts.submodule && !f.facts.conflict;
  const [busy, setBusy] = useState(false);
  const act = (what: "stage" | "unstage" | "revert", k: number | null) => { setBusy(true); void ops.act(f, what, k).finally(() => setBusy(false)); };
  const starts = useMemo(() => { let n = at + 1; return f.pieces.map((p) => { const s = n; n += p.lines.length; return s; }); }, [f, at]);
  const [letter, word] = statusOf(f), Fold = shut ? ChevronRight : ChevronDown, hollow = !about && !f.pieces.length && !(why && shut);
  const onlyHead = shut && !(why && viewed !== "yes") || hollow;
  return (
    <>
      {/* (a sticky part stops at its scroller's padding: half a line of code ran through the 16 px over the name, review 55) */}
      <div className={`sticky -top-4 z-10 flex flex-wrap items-center gap-x-2.5 gap-y-1 border-b border-line bg-field py-2 pl-2 pr-3 ${onlyHead ? "rounded-lg border-b-0" : "rounded-t-lg"}`}>
        <button type="button" onClick={() => ops.fold(f.path, shut)} aria-expanded={!shut} title={f.from ? `${f.from} → ${f.path}` : f.path}
          className={`flex min-h-6 min-w-0 items-center gap-1.5 rounded pr-1 text-left font-mono text-[12.5px] ${viewed === "yes" ? "text-muted" : "text-ink"}`}>
          <Fold size={13} strokeWidth={1.75} className="flex-none text-faint" aria-hidden="true" />
          {f.from && <><span className="min-w-0 shrink-[3] truncate text-muted">{f.from}</span><span className="flex-none text-muted"><span aria-hidden="true">→</span><span className="sr-only">is now</span></span></>}
          <span data-source-line={at} className="min-w-0 truncate">{f.path}</span></button>
        <Counts added={f.added} removed={f.removed} className="text-[12px]" />
        {letter === "C" && <span title={word} className="shrink-0 text-[12px] font-medium text-bad">In conflict</span>}
        {viewed === "stale" && <span className="shrink-0 text-[12px] text-warn">Changed since you viewed it</span>}
        {/* together, so that a narrow pane puts them all on the next line */}
        <span className="ml-auto flex flex-wrap items-center justify-end gap-x-2.5 gap-y-1">
        <button type="button" role="checkbox" aria-checked={viewed === "yes"} onClick={() => ops.view(f.path)}
          className={`flex items-center gap-1.5 rounded px-2 py-0.5 text-[12px] hover:bg-hover ${viewed === "yes" ? "text-ok" : "text-muted hover:text-ink"}`}>
          <span aria-hidden="true" className={`grid size-3.5 place-items-center rounded-[4px] border-[1.5px] ${viewed === "yes" ? "border-accent bg-accent text-on-accent" : "border-control"}`}>{viewed === "yes" && <Check size={10} strokeWidth={3} />}</span>
          Viewed
        </button>
        {can && <Acts held={staged(f)} what="file" busy={busy} act={(w) => act(w, null)} />}
        </span>
      </div>
      {why && shut && viewed !== "yes" && <div className="flex items-center gap-3 px-3 py-2 text-[12.5px] text-muted">
        <span className="min-w-0 flex-1">{why}{about && ` ${about}`}</span><button type="button" onClick={() => ops.fold(f.path, true)} className={quietButton}>Show</button></div>}
      {!shut && about && <div className={`px-3 py-2 text-[12.5px] text-muted ${f.pieces.length ? "border-b border-line-soft" : ""}`}>{about}</div>}
      {!shut && f.facts.left_out && !f.pieces.length && <div className="px-3 py-2 text-[12.5px] text-muted">{loading ? "Loading its diff…" : `${why} That is too much to show here: open the file in your editor.`}</div>}
      {!shut && f.pieces.map((p, k) => (
        <div key={k} data-piece={`${f.path}\0${k}`} className={`scroll-mt-14 ${k > 0 ? "border-t border-line" : ""} ${active === k ? "shadow-[inset_2.5px_0_0_var(--accent)]" : ""}`}>
          <div className="flex items-center gap-2 border-b border-line-soft bg-accent-soft/40 px-3 py-1">
            <span className="min-w-0 flex-1 truncate font-mono text-[11.5px] text-faint">{p.header}</span>
            {/* one piece that is all there is to the file has the file's buttons, right above it */}
            {can && (f.pieces.length > 1 || f.from || about) && <Acts held={staged(f, k)} what="piece" busy={busy} act={(w) => act(w, k)} />}
          </div>
          <Lines f={f} p={p} k={k} split={split} notes={notes} writing={writing} at={starts[k]} eager={eager - (starts[k] - at)} ops={ops} />
        </div>
      ))}
    </>
  );
});

/** A piece's lines in parts, unified or side by side. */
function Lines({ f, p, k, split, notes, writing, at, eager, ops }: { f: Shown; p: Piece; k: number; split: boolean; notes: Note[]; writing: number | null; at: number; eager: number; ops: Ops }) {
  // the numbers' column as wide as the piece's last number (4.5 digits at the least: the review's 40 px)
  const { nums, marks, rows, width, lang } = useMemo(() => ({ nums: numbered(p), marks: wordMarks(p), rows: split ? sideBySide(p) : null, lang: langOf(f.path),
    width: Math.max(4.5, String(Math.max(p.oldStart, p.newStart) + p.lines.length).length) }), [p, split, f.path]);
  // each line's comment: in the diff's order, so found once a piece, not once a row
  const on = useMemo(() => {
    const m = new Map<number, Note>();
    if (notes.length) for (const r of rowsOf(f)) if (r.k === k) { const n = notes.find((n) => isOn(n, f.path, r.line, r.quote)); if (n) m.set(r.i, n); }
    return m;
  }, [f, k, notes]);
  /** One side of a line: its number, its sign, its code with the changed words marked (the shared CodeRow). Commenting
   * lives on a dedicated 24 px gutter button so double-clicking or drag-selecting code never pops open an editor and
   * keyboard users don't tab through hundreds of individual lines (review 24, D3). */
  const line = (i: number, side: "old" | "new" | "both") => {
    const l = nums[i], n = l.new ?? l.old ?? 0, c = !!on.get(i)?.text, label = `${l.line[0] === "-" ? "removed line" : "line"} ${n}`;
    if (l.line[0] === "\\") return <CodeRow text="No newline at the end of the file" plain kind=" " width={width} nums={side === "both" ? [null, null] : [null]} before={<span aria-hidden="true" className="ml-1 w-6 flex-none" />} className="items-center py-0.5 font-sans text-[11.5px] select-none" />;
    return (
      <CodeRow text={l.line.slice(1)} kind={l.line[0]} mark={marks.get(i)} language={lang} width={width} data-source-line={at + i}
        nums={side === "old" ? [l.old] : side === "new" ? [l.new] : [l.old, l.new]}
        before={<button type="button" onClick={() => ops.comment(f, k, i)} aria-label={c ? `Edit the comment on ${label}` : `Comment on ${label}`} title={c ? "Edit comment" : `Comment on ${label}`}
          className={`ml-1 grid size-6 flex-none place-items-center rounded hover:bg-hover hover:text-accent ${c ? "text-accent" : "text-faint opacity-0 group-hover:opacity-100 focus-visible:opacity-100"}`}>
          {c ? <MessageSquare size={12} strokeWidth={1.75} /> : <Plus size={13} strokeWidth={2} />}</button>}
        className="group items-center hover:bg-hover/60" />
    );
  };
  const thread = (i: number | null) => { const n = i === null ? undefined : on.get(i); return n && <Thread note={n} writing={writing === n.id} ops={ops} />; };
  const count = rows?.length ?? nums.length, parts: ReactNode[] = [], half = rows ? 2 : 1;
  const tall = (text: string) => Math.max(24, Math.ceil((text.length + 2) / Math.max(10, ops.letters.n / half - (rows ? 2 : 0))) * 19.2);
  for (let a = 0; a < count; a += PART) {
    const b = Math.min(count, a + PART), id = `${partKey(f.path, k, a)}`;
    let height = 0;
    if (a >= eager) for (let i = a; i < b; i++) height += rows ? Math.max(...[rows[i].left, rows[i].right].map((x) => (x === null ? 0 : tall(p.lines[x])))) : tall(p.lines[i]);
    parts.push(<Part key={a} id={id} height={height} eager={a < eager} ops={ops} rows={() => Array.from({ length: b - a }, (_, j) => {
      if (!rows) return <div key={j}>{line(a + j, "both")}{thread(a + j)}</div>;
      const r = rows[a + j];
      return <div key={j}><div className="grid grid-cols-2 divide-x divide-line-soft">{r.left !== null ? line(r.left, "old") : <span />}{r.right !== null ? line(r.right, "new") : <span />}</div>
        {thread(r.left)}{r.right !== r.left && thread(r.right)}</div>;
    })} />);
  }
  return <div className="font-mono text-[12px] leading-[1.6] select-text">{parts}</div>;
}

/** The comment kept on a line, its unfinished edit, or the editor while it is written, under that line. */
function Thread({ note, writing, ops }: { note: Note; writing: boolean; ops: Ops }) {
  if (writing) return <Editor note={note} ops={ops} />;
  return <>
    {note.draft && <button type="button" onClick={() => ops.write(note.id)} title={`Resume draft on line ${note.line}`}
      className="flex w-full items-center gap-2 border-y border-line-soft bg-accent-soft px-3 py-2 pl-12 text-left font-sans text-[12.5px] hover:bg-hover">
      <span className="font-medium text-accent-ink">Draft</span><span className="min-w-0 flex-1 truncate text-ink-2">{note.draft}</span>
      <span className="text-[11.5px] text-muted">Resume</span></button>}
    {note.text && <div className="flex items-start gap-2 border-y border-line-soft bg-main px-3 py-2 pl-24 font-sans text-[12.5px]"><Said note={note} ops={ops} /></div>}
  </>;
}
/** A saved comment's words and what takes it away. */
export const Said = ({ note, ops }: { note: Note; ops: Ops }) => <>
  <span className="flex-none pt-px text-[11.5px] text-faint">You</span><span className="min-w-0 max-w-[640px] flex-1 whitespace-pre-wrap text-ink-2 [overflow-wrap:anywhere]">{note.text || note.draft}</span>
  <button type="button" onClick={() => ops.remove(note.id)} title="Remove the comment" aria-label="Remove the comment" className="ml-auto grid size-6 flex-none place-items-center rounded text-faint hover:text-ink"><X size={13} strokeWidth={1.5} /></button>
</>;

/** Its text is its own while it is typed; the review keeps a copy, for a close or a diff that moves under it. */
function Editor({ note, ops }: { note: Note; ops: Ops }) {
  const [text, setText] = useState(note.draft ?? note.text), draft = text.trim() !== "" && text !== note.text;
  return (
    <div className="border-y border-line-soft bg-main px-3 py-2.5 pl-24 font-sans">
      <div className="max-w-[640px] rounded-lg border border-accent bg-card">
        <textarea autoFocus rows={2} value={text} aria-label={`Comment on ${note.path} line ${note.line}`} onChange={(e) => { setText(e.target.value); ops.type(note.id, e.target.value); }}
          onFocus={(e) => e.target.setSelectionRange(e.target.value.length, e.target.value.length)}
          onKeyDown={(e) => {
            if (e.nativeEvent.isComposing || e.keyCode === 229) return;
            if (e.key === "Escape") { e.stopPropagation(); ops.close(note.id, "draft"); }
            if (e.key === "Enter" && (e.metaKey || e.ctrlKey)) { e.preventDefault(); ops.close(note.id, "save", text); }
          }}
          placeholder={`Ask tazuna to change line ${note.line}…`}
          className="block w-full resize-none rounded-t-lg bg-transparent px-3 py-2 text-[13px] text-ink outline-none [field-sizing:content] max-h-60 placeholder:text-faint" />
        <div className="flex items-center gap-2 border-t border-line-soft px-3 py-1.5 text-[11.5px] text-faint">
          <span className="flex flex-1 items-center">Esc keeps a draft<Sep />{keysOf("⌘↵")} saves</span>
          <button onClick={() => ops.close(note.id, "drop")} className={quietButton}>{draft ? "Discard draft" : "Cancel"}</button>
          <button onClick={() => ops.close(note.id, "save", text)} className={quietButton}>{note.text ? "Save" : "Add comment"}</button>
        </div>
      </div>
    </div>
  );
}
