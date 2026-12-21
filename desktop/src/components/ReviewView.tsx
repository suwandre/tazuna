import { Check, ChevronDown, ChevronLeft, ChevronUp, MessageSquare, Plus, X } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { core, type Review } from "../lib/tazuna";
import { numbered, parse, patchOf, patchOfFile, sideBySide, wordMarks, type FileDiff } from "../lib/unidiff";
import { langOf } from "../lib/markdown";
import { toast } from "../lib/toast";
import { CodeRow } from "./DiffView";
import { FindBar } from "./FindBar";
import { Counts, Parts, Sep } from "./Sep";
import { generated, keysOf } from "../lib/types";
import { accentButton, menuItem, PopMenu, Segmented, quietButton } from "./Controls";
import { macOverlay } from "./Sidebar";

type Comment = { path: string; line: number; text: string; quote: string };
// Unfinished edits are never included in Send. Like added comments, they survive closing
// Review within this window. The scope and quoted line distinguish revisions and +/- rows.
const unfinished = new Map<string, string>();

const SPLIT = "tazuna.review.split";
// unsent review comments preserved across accidental Esc/close while the window runs (review 24, D3)
const draftComments = new Map<string, Comment[]>();
// Keep progress across closing Review, not across a different revision of the diff.
// Store only a short fingerprint and the viewed paths, never the diff text.
const progress = new Map<string, { revision: string; paths: Set<string> }>();
function fingerprint(text: string) {
  let h = 2166136261;
  for (let i = 0; i < text.length; i++) h = Math.imul(h ^ text.charCodeAt(i), 16777619);
  return `${text.length}:${h}`;
}

// The review: a pane over the conversation (Esc goes back to it), not a dialog over the window, since desktop 0.1.94
// (design review 9, variant A of mockups/v6.html). Every changed file one under another, the list on the left jumps to
// one; the words that changed inside a line are marked; unified or split. Each piece, or a whole file, can be staged or
// reverted in the work tree (on uncommitted changes); a click on a line's gutter + button leaves a comment without
// interfering with text selection, and the comments go to the agent together. Scopes: uncommitted, the branch against
// its base, one turn (from its change card).
export function ReviewView({ start, turns, onClose, onSend, draftKey = "default" }: {
  /** with `path`: that file in view once the diff is in (a change card's "Diff") */
  start: { scope: string; turn?: number; path?: string }; turns: number[]; onClose: () => void; onSend: (text: string) => void; draftKey?: string;
}) {
  const [scope, setScope] = useState(start);
  const [review, setReview] = useState<Review | null>(null);
  const [sel, setSel] = useState<string | null>(start.path ?? null);
  const [comments, setCommentsNow] = useState<Comment[]>(() => draftComments.get(draftKey) ?? []);
  const setComments = (next: Comment[]) => {
    setCommentsNow(next);
    if (next.length) draftComments.set(draftKey, next); else draftComments.delete(draftKey);
  };
  const [writing, setWriting] = useState<string | null>(null);
  const [body, setBody] = useState("");
  const dismiss = () => { setWriting(null); pane.current?.focus(); };
  const cancel = () => { if (writing) unfinished.delete(writing); dismiss(); };
  const [split, setSplitNow] = useState(() => localStorage.getItem(SPLIT) === "1");
  const setSplit = (on: boolean) => { localStorage.setItem(SPLIT, on ? "1" : "0"); setSplitNow(on); };
  // a whole file or hunk reverted takes a second click (its changes leave the work tree)
  const [armed, setArmed] = useState<string | null>(null);
  const [armedPiece, setArmedPiece] = useState<string | null>(null);
  // per-file Viewed checkmarks scoped to (scope, turn) so switching Uncommitted -> Branch never hides unreviewed files
  const scopeKey = `${scope.scope}:${scope.turn ?? ""}`;
  const progressKey = JSON.stringify([draftKey, scopeKey]);
  const revision = useMemo(() => fingerprint(review?.text ?? ""), [review?.text]);
  const [viewed, setViewed] = useState(new Set<string>());
  const toggleViewed = (path: string) => {
    const paths = new Set(viewed);
    if (paths.has(path)) paths.delete(path); else paths.add(path);
    progress.delete(progressKey);
    if (paths.size) progress.set(progressKey, { revision, paths });
    if (progress.size > 64) progress.delete(progress.keys().next().value!);
    setViewed(paths);
  };
  const pane = useRef<HTMLElement>(null), scroller = useRef<HTMLDivElement>(null), files_ = useRef<Record<string, HTMLDivElement | null>>({}), hunks = useRef<{ key: string; el: HTMLDivElement }[]>([]);
  const [activeHunk, setActiveHunk] = useState<string | null>(null);
  const hunkAt = useRef(-1);
  const writingNow = useRef(writing);
  writingNow.current = writing;
  const commentsNow = useRef(comments);
  commentsNow.current = comments;
  const closeWithNotice = () => {
    const n = commentsNow.current.length;
    if (n > 0) toast(`${n} unsent review comment${n === 1 ? "" : "s"} kept until you return to Review`, { key: "review-draft" });
    onClose();
  };
  const closeRef = useRef(closeWithNotice);
  closeRef.current = closeWithNotice;
  const [loadError, setLoadError] = useState(false);
  const load = () => {
    setLoadError(false);
    return core.review(scope.scope, scope.turn).catch(() => setLoadError(true));
  };
  const stepHunk = (dir: 1 | -1) => {
    const list = hunks.current.filter((h) => h.el?.isConnected);
    if (!list.length) return;
    hunkAt.current = hunkAt.current < 0 ? (dir > 0 ? 0 : list.length - 1) : (hunkAt.current + dir + list.length) % list.length;
    const hit = list[hunkAt.current];
    setActiveHunk(hit.key);
    hit.el.scrollIntoView({ block: "center", behavior: matchMedia("(prefers-reduced-motion: reduce)").matches ? "auto" : "smooth" });
  };
  const listedRef = useRef<FileDiff[]>([]);
  const selRef = useRef<string | null>(null);
  selRef.current = sel;
  const toggleViewedRef = useRef(toggleViewed);
  toggleViewedRef.current = toggleViewed;
  const stepFile = (dir: 1 | -1) => {
    const fs = listedRef.current;
    if (!fs.length) return;
    const idx = fs.findIndex((f) => f.path === selRef.current);
    const next = fs[(Math.max(0, idx) + dir + fs.length) % fs.length];
    setSel(next.path);
    files_.current[next.path]?.scrollIntoView({ block: "start", behavior: matchMedia("(prefers-reduced-motion: reduce)").matches ? "auto" : "smooth" });
  };
  useEffect(() => {
    // Clear stale diff on scope switch so Uncommitted never masquerades as Branch while loading (review 25, D7).
    setReview(null);
    setWriting(null);
    setArmed(null); setArmedPiece(null);
    // its own scope's answer alone, every file (a step asks for one file's in a turn with the same op, for its line numbers)
    const off = core.onReview((r) => {
      if (r.scope !== scope.scope || (r.turn ?? undefined) !== scope.turn || r.path) return;
      const saved = progress.get(progressKey);
      setViewed(saved && saved.revision === fingerprint(r.text) ? saved.paths : new Set());
      setReview(r);
    });
    load();
    hunkAt.current = -1;
    setActiveHunk(null);
    pane.current?.focus();
    // Esc goes back to the conversation unless a dialog/menu, FindBar or comment editor sits above it;
    // j/k step hunks, [/] step files, v toggles Viewed on the active file (review 25, S2).
    const key = (e: KeyboardEvent) => {
      const t = e.target as HTMLElement | null;
      const inField = t instanceof HTMLInputElement || t instanceof HTMLTextAreaElement || t?.isContentEditable;
      const modalUp = !!document.querySelector("[role=dialog]:not(.tz-out), [role=alertdialog]:not(.tz-out), [role=menu], [role=search], .tz-pop:not(.tz-out)");
      if (e.key === "Escape" && !modalUp) {
        if (writingNow.current) { dismiss(); return; }
        closeRef.current();
        requestAnimationFrame(() => document.querySelector<HTMLTextAreaElement>("textarea[aria-label=Message]")?.focus());
      } else if (!inField && !modalUp && !e.metaKey && !e.ctrlKey && !e.altKey) {
        if (e.key === "j") { e.preventDefault(); stepHunk(1); }
        else if (e.key === "k") { e.preventDefault(); stepHunk(-1); }
        else if (e.key === "]") { e.preventDefault(); stepFile(1); }
        else if (e.key === "[") { e.preventDefault(); stepFile(-1); }
        else if (e.key === "v") {
          const cur = selRef.current ?? listedRef.current[0]?.path;
          if (cur) { e.preventDefault(); toggleViewedRef.current(cur); }
        }
      }
    };
    window.addEventListener("keydown", key);
    return () => { off.then((f) => f()); window.removeEventListener("keydown", key); };
  }, [scope.scope, scope.turn]);
  // the files edited first, what a build or test run wrote (bytecode, caches) after them (review 16)
  const files = useMemo(() => { const all = parse(review?.text ?? ""); return [...all.filter((f) => !generated(f.path)), ...all.filter((f) => generated(f.path))]; }, [review]);
  // what a build or test run wrote is folded, as the change card and the panel fold it (review 20: Review listed three .pyc
  // files as A with "A binary file" cards, "5 files" beside the card's "2 files changed"); Show lists them after the rest
  const gen = useMemo(() => files.filter((f) => generated(f.path)), [files]);
  const [showGen, setShowGen] = useState(() => !!start.path && generated(start.path));
  const listed = showGen || gen.length === files.length ? files : files.filter((f) => !generated(f.path));
  listedRef.current = listed;
  // a change card's "Diff" opens here at its file
  const [wanted, setWanted] = useState(start.path);
  useEffect(() => {
    if (!wanted || !files.length) return;
    files_.current[wanted]?.scrollIntoView({ block: "start" });
    setWanted(undefined);
  }, [files, wanted]);
  // scroll-spy: highlight whichever file sits at the top of the diff viewport
  const onDiffScroll = () => {
    const box = scroller.current;
    if (!box || !listed.length) return;
    const top = box.getBoundingClientRect().top + 48;
    let active = listed[0].path;
    for (const f of listed) {
      const el = files_.current[f.path];
      if (el && el.getBoundingClientRect().top <= top) active = f.path;
    }
    setSel((cur) => (cur === active ? cur : active));
  };
  const act = (patch: string, stage: boolean) => core.piece(patch, stage).then(() => setTimeout(load, 300)).catch((e) => {
    toast(`Could not ${stage ? "stage" : "revert"}: ${String(e).replace(/^Error:\s*/, "")}`, { kind: "error" });
  });
  const revertFile = (f: FileDiff) => {
    if (armed !== f.path) { setArmed(f.path); setTimeout(() => setArmed((a) => (a === f.path ? null : a)), 3000); return; }
    setArmed(null);
    act(patchOfFile(f), false);
  };
  const revertPiece = (f: FileDiff, p: FileDiff["pieces"][number], key: string) => {
    if (armedPiece !== key) { setArmedPiece(key); setTimeout(() => setArmedPiece((a) => (a === key ? null : a)), 3000); return; }
    setArmedPiece(null);
    act(patchOf(f, p), false);
  };
  const send = () => {
    const body = comments.map((c) => `- \`${c.path}\` line ${c.line}: ${c.text}\n  > ${c.quote.slice(1).trim()}`).join("\n");
    onSend(`Review comments on the changes; please address each:\n\n${body}`);
    setComments([]);
    onClose();
  };
  const lineKey = (path: string, line: number, quote: string) => JSON.stringify([draftKey, scopeKey, path, line, quote]);
  const keep = (w: Comment) => {
    // key by (path, line, quote) so commenting on deleted line N and added line N never overwrite each other
    const rest = comments.filter((x) => !(x.path === w.path && x.line === w.line && x.quote === w.quote));
    setComments(w.text.trim() ? [...rest, { ...w, text: w.text.trim() }] : rest);
    cancel();
  };
  // the scopes as one switch of three, the turn picked in a menu beside it: a segment per turn ran off the header's row
  // past the thirteenth, with no way to reach the rest (the user, 2026-12-09)
  const scopes: (readonly [string, string])[] = [["uncommitted", "Uncommitted"], ["branch", "Branch"], ...(turns.length ? [["turn", "Turn"] as const] : [])];
  const lastTurn = useRef<number | undefined>(start.turn);
  if (scope.scope === "turn") lastTurn.current = scope.turn;
  const pickTurn = (t: number) => { setScope({ scope: "turn", turn: t }); setSel(null); };
  const added = listed.reduce((n, f) => n + f.added, 0), removed = listed.reduce((n, f) => n + f.removed, 0);
  const canMutate = scope.scope === "uncommitted";
  const viewedCount = listed.filter((f) => viewed.has(f.path)).length;
  const textButton = "min-h-6 shrink-0 rounded px-2 py-0.5 text-[12px] hover:bg-hover";
  hunks.current = [];

  /** One side of a line: its number, its sign, its code with the changed words marked (the shared CodeRow). Commenting
   * lives on a dedicated 24 px gutter button so double-clicking or drag-selecting code never pops open an editor and
   * keyboard users don't tab through hundreds of individual lines (review 24, D3). */
  const line = (f: FileDiff, i: number, marks: Map<number, [number, number]>, nums: ReturnType<typeof numbered>, num: "old" | "new" | "both", width: number) => {
    const l = nums[i], kind = l.line[0], at = l.new ?? l.old ?? 0;
    const c = comments.find((x) => x.path === f.path && x.line === at && x.quote === l.line);
    const id = lineKey(f.path, at, l.line);
    const comment = () => {
      setBody(unfinished.get(id) ?? c?.text ?? "");
      setWriting(id);
    };
    return (
      <CodeRow text={l.line.slice(1)} kind={kind} mark={marks.get(i)} language={langOf(f.path)} width={width}
        nums={num === "old" ? [l.old] : num === "new" ? [l.new] : [l.old, l.new]}
        before={kind !== "\\" ? (
          <button type="button" onClick={comment} aria-label={`${c ? "Edit the comment on" : "Comment on"} line ${at}`}
            title={c ? "Edit comment" : `Comment on line ${at}`}
            className={`ml-1 grid size-6 flex-none place-items-center rounded text-faint hover:bg-hover hover:text-accent ${c ? "text-accent opacity-100" : "opacity-0 group-hover:opacity-100 focus-visible:opacity-100"}`}>
            {c ? <MessageSquare size={12} strokeWidth={1.75} /> : <Plus size={13} strokeWidth={2} />}
          </button>
        ) : <span aria-hidden="true" className="ml-1 w-6 flex-none" />}
        className="group items-center hover:bg-hover/60" />
    );
  };
  /** The comment kept on a line, or the editor while one is written, under that line. */
  const thread = (f: FileDiff, nums: ReturnType<typeof numbered>, i: number | null) => {
    if (i == null) return null;
    const l = nums[i], at = l.new ?? l.old ?? 0;
    const c = comments.find((x) => x.path === f.path && x.line === at && x.quote === l.line);
    const id = lineKey(f.path, at, l.line);
    const draft = unfinished.get(id);
    if (writing === id) {
      const save = () => keep({ path: f.path, line: at, quote: l.line, text: body });
      return (
        <div className="border-y border-line-soft bg-main px-3 py-2.5 pl-24 font-sans">
          <div className="max-w-[640px] rounded-lg border border-accent bg-card">
            <textarea autoFocus rows={2} value={body} aria-label={`Comment on ${f.path} line ${at}`} onChange={(e) => {
              const text = e.target.value;
              if (text.trim() && text !== c?.text) unfinished.set(id, text); else unfinished.delete(id);
              setBody(text);
            }}
              onKeyDown={(e) => {
                if (e.nativeEvent.isComposing || e.keyCode === 229) return;
                if (e.key === "Escape") { e.stopPropagation(); dismiss(); }
                if (e.key === "Enter" && (e.metaKey || e.ctrlKey)) { e.preventDefault(); save(); }
              }}
              placeholder={`Ask tazuna to change line ${at}…`}
              className="block w-full resize-none rounded-t-lg bg-transparent px-3 py-2 text-[13px] text-ink outline-none placeholder:text-faint" />
            <div className="flex items-center gap-2 border-t border-line-soft px-3 py-1.5 text-[11.5px] text-faint">
              <span className="flex flex-1 items-center">Esc keeps a draft<Sep />{keysOf("⌘↵")} saves</span>
              <button onClick={cancel} className={quietButton}>{draft ? "Discard draft" : "Cancel"}</button>
              <button onClick={save} className={quietButton}>{c ? "Save" : "Add comment"}</button>
            </div>
          </div>
        </div>
      );
    }
    if (!draft && !c) return null;
    return <>
      {draft && <button type="button" onClick={() => { setBody(draft); setWriting(id); }} title={`Resume draft on line ${at}`}
        className="flex w-full items-center gap-2 border-y border-line-soft bg-accent-soft px-3 py-2 pl-12 text-left font-sans text-[12.5px] hover:bg-hover">
        <span className="font-medium text-accent-ink">Draft</span><span className="min-w-0 flex-1 truncate text-ink-2">{draft}</span>
        <span className="text-[11.5px] text-muted">Resume</span></button>}
      {c && <div className="flex items-start gap-2 border-y border-line-soft bg-main px-3 py-2 pl-24 font-sans text-[12.5px]">
        <span className="flex-none pt-px text-[11.5px] text-faint">You</span><span className="max-w-[640px] flex-1 text-ink-2">{c.text}</span>
        <button onClick={() => setComments(comments.filter((x) => x !== c))} title="Remove the comment" aria-label="Remove the comment" className="grid size-6 flex-none place-items-center rounded text-faint hover:text-ink"><X size={13} strokeWidth={1.5} /></button>
      </div>}
    </>;
  };

  return (
    <section ref={pane} tabIndex={-1} aria-label="Review changes" className="tz-enter @container/review absolute inset-0 z-20 flex min-h-0 flex-col bg-main outline-none">
      {/* on the conversation's header's row (a drag region as it is), clear of the traffic lights in a narrow window */}
      <div data-tauri-drag-region="deep" className={`flex h-[calc(40*var(--tz-pt)+1px)] flex-none items-center gap-2.5 border-b border-line-soft pl-3 pr-4 ${macOverlay ? "max-[1000px]:pl-[calc(92*var(--tz-pt)-8px)]" : ""}`}>
        <button onClick={closeWithNotice} aria-label="Back to the conversation" title="Back to the conversation (Esc)" className="flex min-h-7 flex-none items-center gap-1.5 rounded-md px-2 py-1 text-[12.5px] text-muted hover:bg-hover hover:text-ink">
          <ChevronLeft size={14} strokeWidth={1.5} /><span className="@max-[900px]/review:hidden">Conversation</span><kbd className="rounded-[5px] border border-line px-[5px] font-mono text-[11px] text-faint @max-[800px]/review:hidden">Esc</kbd></button>
        <span className="h-4 w-px bg-line-strong" aria-hidden="true" />
        <span className="font-medium @max-[860px]/review:hidden">Review</span>
        <Segmented label="What to review" value={scope.scope} options={scopes}
          onChange={(v) => v === "turn" ? pickTurn(lastTurn.current !== undefined && turns.includes(lastTurn.current) ? lastTurn.current : turns[turns.length - 1])
            : (setScope({ scope: v, turn: undefined }), setSel(null))} />
        {scope.scope === "turn" && scope.turn !== undefined && <TurnMenu turns={turns} turn={scope.turn} onPick={pickTurn} />}
        <span className="min-w-0 flex-1 truncate text-[12px] text-faint">{review?.scope === "branch" && review.base ? `against ${review.base}` : ""}</span>
        {listed.some((f) => f.pieces.length > 0) && (
          <span className="flex flex-none items-center gap-0.5">
            <button onClick={() => stepHunk(-1)} title="Previous hunk (k)" aria-label="Previous hunk" className="grid size-6 place-items-center rounded text-muted hover:bg-hover hover:text-ink"><ChevronUp size={14} strokeWidth={1.5} /></button>
            <button onClick={() => stepHunk(1)} title="Next hunk (j)" aria-label="Next hunk" className="grid size-6 place-items-center rounded text-muted hover:bg-hover hover:text-ink"><ChevronDown size={14} strokeWidth={1.5} /></button>
          </span>
        )}
        <Segmented label="Layout" value={split ? "split" : "unified"} options={[["unified", "Unified"], ["split", "Split"]]} onChange={(v) => setSplit(v === "split")} />
        {comments.length > 0 && <button onClick={send} className={`${accentButton} flex-none`}>
          Send {comments.length} <span className="@max-[860px]/review:sr-only">comment{comments.length === 1 ? "" : "s"}</span></button>}
      </div>
      <div className="flex min-h-0 flex-1">
        <nav aria-label="Changed files" className="flex w-60 flex-none flex-col overflow-auto border-r border-line-soft p-2">
          {loadError ? <div role="alert" className="px-2 py-1.5 text-[12.5px] text-muted">Couldn’t load changes. <button onClick={load} className={quietButton}>Retry</button></div>
            : !review && <div className="px-2 py-1.5 text-[12.5px] text-faint">Loading…</div>}
          {review && files.length === 0 && <div className="px-2 py-1.5 text-[12.5px] text-faint">{review.scope === "branch" && review.base && !review.text ? review.base : "No changes."}</div>}
          {listed.length > 0 && <div className="mb-1 px-2 py-2">
            <div className="mb-1.5 flex items-center justify-between text-[12px]">
              <span className="font-medium text-ink">Changed files</span>
              <span className="tabular-nums text-muted">{viewedCount}/{listed.length} viewed</span>
            </div>
            <div role="progressbar" aria-label="Files viewed" aria-valuemin={0} aria-valuenow={viewedCount} aria-valuemax={listed.length} className="h-1 overflow-hidden rounded-full bg-line">
              <div className={`h-full transition-[width] ${viewedCount === listed.length ? "bg-ok" : "bg-live"}`} style={{ width: `${100 * viewedCount / listed.length}%` }} />
            </div>
          </div>}
          {listed.length > 1 && viewedCount < listed.length && <button type="button" className="mb-1 flex min-h-7 items-center justify-between rounded-md px-2 text-[12px] text-accent-ink hover:bg-hover" onClick={() => {
            const at = Math.max(0, listed.findIndex((f) => f.path === sel));
            const next = [...listed.slice(at + 1), ...listed.slice(0, at + 1)].find((f) => !viewed.has(f.path));
            if (next) { setSel(next.path); files_.current[next.path]?.scrollIntoView({ block: "start" }); }
          }}>Next unreviewed<ChevronDown size={13} /></button>}
          {listed.map((f) => {
            const st = f.head.some((h) => h.startsWith("new file")) ? ["A", "text-ok"] : f.head.some((h) => h.startsWith("deleted file")) ? ["D", "text-bad"] : ["M", "text-warn"];
            const name = f.path.slice(f.path.lastIndexOf("/") + 1), dir = f.path.slice(0, f.path.length - name.length);
            const isViewed = viewed.has(f.path);
            return (
              <button key={f.path} title={f.path} onClick={() => { setSel(f.path); files_.current[f.path]?.scrollIntoView({ block: "start", behavior: matchMedia("(prefers-reduced-motion: reduce)").matches ? "auto" : "smooth" }); }}
                aria-current={(sel ?? listed[0].path) === f.path ? "true" : undefined}
                className={`flex w-full items-center gap-2 rounded-md px-2 py-1.5 text-left text-[12.5px] ${isViewed ? "text-muted" : "text-ink-2"} aria-current:bg-selected hover:bg-hover`}>
                <span className={`w-3 flex-none font-mono text-[11px] ${isViewed ? "text-ok" : st[1]}`}>{isViewed ? "✓" : st[0]}</span>
                <span className="min-w-0 flex-1"><span className="block truncate font-medium">{name}</span>{dir && <span className="block truncate font-mono text-[11.5px] text-faint">{dir}</span>}</span>
                <Counts added={f.added} removed={f.removed} className="text-[11.5px]" />
              </button>
            );
          })}
          {/* hairlines, not middle dots (design review 10) */}
          {listed.length > 0 && <Parts className="mt-2 flex border-t border-line-soft px-2 pt-2 text-[11.5px] text-faint"
            items={[`${listed.length} file${listed.length === 1 ? "" : "s"}`, (added > 0 || removed > 0) && <span key="n"><Counts added={added} removed={removed} /></span>,
              comments.length > 0 && `${comments.length} comment${comments.length === 1 ? "" : "s"}`]} />}
          {gen.length > 0 && gen.length < files.length && <button onClick={() => setShowGen(!showGen)} title={gen.map((f) => f.path).join("\n")}
            className="mt-1 flex w-full items-center justify-between rounded-md px-2 py-1 text-left text-[11.5px] text-faint hover:bg-hover hover:text-ink">
            <span>{gen.length} generated file{gen.length === 1 ? "" : "s"}</span><span className="text-accent-ink">{showGen ? "Hide" : "Show"}</span></button>}
        </nav>
        <div className="relative flex min-h-0 min-w-0 flex-1 flex-col">
        <FindBar rootSelector="[data-review-find-root]" placeholder="Find in this diff" />
        <div ref={scroller} data-review-find-root="" onScroll={onDiffScroll} className="min-w-0 flex-1 overflow-auto px-5 py-4">
          {!review && !loadError && <div className="px-1 py-2 text-[12.5px] text-faint">Loading diff…</div>}
          {review && !files.length && <div className="mx-auto max-w-[360px] py-16 text-center">
            <p className="font-prose text-[21px] text-ink">No changes to review</p>
            <p className="mt-2 text-[13px] text-muted">Try a different scope or return to the conversation.</p>
            <button className={`mt-4 ${quietButton}`} onClick={closeWithNotice}>Back to conversation</button>
          </div>}
          {listed.map((f) => {
            const isViewed = viewed.has(f.path);
            return (
            <div key={f.path} ref={(el) => { files_.current[f.path] = el; }} className="mb-4 scroll-mt-4 rounded-lg border border-line bg-card">
              <div className={`sticky top-0 z-10 flex flex-wrap items-center gap-x-2.5 gap-y-1 border-b border-line bg-field px-3 py-2 ${isViewed ? "rounded-lg border-b-0" : "rounded-t-lg"}`}>
                <span className={`min-w-0 truncate font-mono text-[12.5px] ${isViewed ? "text-muted" : "text-ink"}`}>{f.path}</span>
                <Counts added={f.added} removed={f.removed} className="text-[12px]" />
                <span className="flex-1" />
                <button type="button" role="checkbox" aria-checked={isViewed} onClick={() => toggleViewed(f.path)}
                  className={`flex items-center gap-1.5 rounded px-2 py-0.5 text-[12px] hover:bg-hover ${isViewed ? "text-ok" : "text-muted hover:text-ink"}`}>
                  <span aria-hidden="true" className={`grid size-3.5 place-items-center rounded-[4px] border-[1.5px] ${isViewed ? "border-accent bg-accent text-on-accent" : "border-line-strong"}`}>{isViewed && <Check size={10} strokeWidth={3} />}</span>
                  Viewed
                </button>
                {!f.binary && canMutate && <>
                  <button onClick={() => act(patchOfFile(f), true)} title="Add the whole file's changes to the next commit" className={`${textButton} text-muted hover:text-ink`}>Stage file</button>
                  <button onClick={() => revertFile(f)} title="Take the whole file's changes out of the work tree"
                    className={`${textButton} ${armed === f.path ? "bg-bad/15 font-medium text-bad" : "text-bad"}`}>{armed === f.path ? "Click again to revert" : "Revert file"}</button>
                </>}
              </div>
              {!isViewed && f.binary && <div className="px-3 py-2 text-[12.5px] text-faint">A binary file: no text to review.</div>}
              {!isViewed && f.pieces.map((p, k) => {
                // the numbers' column as wide as the piece's last number (4.5 digits at the least: the review's 40 px)
                const nums = numbered(p), rows = sideBySide(p), marks = wordMarks(p), w = Math.max(4.5, String(Math.max(p.oldStart, p.newStart) + p.lines.length).length);
                const pkey = `${f.path}\0${k}`;
                const isHunk = activeHunk === pkey;
                return (
                  <div key={`${k}:${p.header}`} ref={(el) => { if (el) hunks.current.push({ key: pkey, el }); }} className={`${k > 0 ? "border-t border-line" : ""} ${isHunk ? "shadow-[inset_2.5px_0_0_var(--accent)]" : ""}`}>
                    <div className="flex items-center gap-2 border-b border-line-soft bg-accent-soft/40 px-3 py-1">
                      <span className="min-w-0 flex-1 truncate font-mono text-[11.5px] text-faint">{p.header}</span>
                      {canMutate && <>
                        <button onClick={() => act(patchOf(f, p), true)} title="Add this piece to the next commit (git add, for this piece)" className={`${textButton} text-muted hover:text-ink`}>Stage</button>
                        <button onClick={() => revertPiece(f, p, pkey)} title="Take this piece out of the files"
                          className={`${textButton} ${armedPiece === pkey ? "bg-bad/15 font-medium text-bad" : "text-bad"}`}>{armedPiece === pkey ? "Click again to revert" : "Revert"}</button>
                      </>}
                    </div>
                    <div className="font-mono text-[12px] leading-[1.6] select-text">
                      {split
                        ? rows.map((r, n) => (
                          <div key={n}>
                            <div className="grid grid-cols-2 divide-x divide-line-soft">
                              {r.left != null ? line(f, r.left, marks, nums, "old", w) : <span />}
                              {r.right != null ? line(f, r.right, marks, nums, "new", w) : <span />}
                            </div>
                            {thread(f, nums, r.left)}{r.right !== r.left && thread(f, nums, r.right)}
                          </div>
                        ))
                        : nums.map((_, i) => <div key={i}>{line(f, i, marks, nums, "both", w)}{thread(f, nums, i)}</div>)}
                    </div>
                  </div>
                );
              })}
            </div>
            );
          })}
        </div>
        </div>
      </div>
    </section>
  );
}

/** The turn under review and its menu (PopMenu: the arrows, Esc): every turn that changed files, the newest first, the one
 * in view ticked. */
function TurnMenu({ turns, turn, onPick }: { turns: number[]; turn: number; onPick: (t: number) => void }) {
  const [at, setAt] = useState<{ x: number; y: number } | null>(null), button = useRef<HTMLButtonElement>(null);
  const newest = turns[turns.length - 1];
  return <>
    <button ref={button} onClick={(e) => { const r = e.currentTarget.getBoundingClientRect(); setAt(at ? null : { x: r.left, y: r.bottom + 6 }); }}
      aria-haspopup="menu" aria-expanded={!!at} aria-label={`Turn ${turn + 1}, pick another`} title="Pick the turn"
      className={`-ml-1 flex flex-none items-center gap-1 tabular-nums ${quietButton}`}>{turn + 1}<ChevronDown size={13} strokeWidth={1.5} className="text-faint" /></button>
    {at && <PopMenu at={at} label="Turns" anchor={button.current} onClose={() => setAt(null)}>
      <div className="max-h-[min(60vh,420px)] overflow-y-auto">
        {[...turns].reverse().map((t) => <button key={t} role="menuitem" onClick={() => { setAt(null); onPick(t); }} className={menuItem}>
          <span className="flex-1 tabular-nums">Turn {t + 1}{t === newest && <span className="ml-2 text-faint">latest</span>}</span>
          {t === turn && <Check size={14} strokeWidth={1.75} className="text-muted" />}</button>)}
      </div>
    </PopMenu>}
  </>;
}
