import { Check, ChevronDown, ChevronLeft, ChevronUp } from "lucide-react";
import { memo, useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { flushSync } from "react-dom";
import { core, type Review } from "../lib/tazuna";
import { setDesk, STEPS, useDesk, type Step } from "../lib/commit";
import type { Pr } from "../lib/pr";
import { patchOf, patchOfFile, sideBySide } from "../lib/unidiff";
import { folds, follow, headId, isOn, letter, rowsOf, shown, statusOf, type Note, type Shown } from "../lib/review";
import { toast } from "../lib/toast";
import { FindBar } from "./FindBar";
import { EAGER, partKey, ReviewFile, Said, type Ops } from "./ReviewFile";
import { Counts, Parts } from "./Sep";
import { generated } from "../lib/types";
import { accentButton, menuItem, PopMenu, Segmented, quietButton } from "./Controls";
import { CommitPlace } from "./CommitBox";

const SPLIT = "tazuna.review.split";
// Comments and drafts not sent yet, kept while the window runs: over an accidental Esc (review 24, D3), and over a diff that
// changes under them (review 34).
const kept = new Map<string, Note[]>();
let ids = 0;
// What was viewed, by conversation and scope: each file's path with the content it had (never the diff's text), so a change
// to one file takes back its own mark alone.
const progress = new Map<string, Map<string, string>>();
const NONE: Note[] = [];

// The review: a pane over the conversation (Esc goes back to it), not a dialog over the window, since desktop 0.1.94
// (design review 9, variant A of mockups/v6.html). Every changed file one under another, the list on the left jumps to
// one; the words that changed inside a line are marked; unified or split. Each piece, or a whole file, can be staged,
// unstaged or reverted in the work tree (on uncommitted changes); a click on a line's gutter + button leaves a comment
// without interfering with text selection, and the comments go to the agent together. Scopes: uncommitted, the branch
// against its base, one turn (from its change card). It reads the files again when the window comes back to the front and
// when the agent's work changed something (`work`), and keeps the place, what was viewed and the comments (review 34).
export function ReviewView({ start, turns, onClose, onSend, draftKey = "default", work, foot, git }: {
  /** with `path`: that file in view once the diff is in (a change card's "Diff") */
  start: { scope: string; turn?: number; path?: string }; turns: number[]; onClose: () => void; onSend: (text: string) => void; draftKey?: string;
  /** differs once the agent may have changed files */ work?: string;
  /** under the diff: a question tazuna asks meanwhile (Review lies over the conversation, and it with it) */ foot?: ReactNode;
  /** a commit and a pull request from here (CommitBox.tsx): the conversation, its folder and its pull request */
  git?: { id: string; folder: string; branch: string | null; busy: boolean; pr: Pr | null; onDone: (step: Step) => void; openPr: () => void };
}) {
  const [scope, setScope] = useState(start);
  const [review, setReview] = useState<Review | null>(null);
  const [sel, setSel] = useState<string | null>(start.path ?? null);
  const scopeKey = `${scope.scope}:${scope.turn ?? ""}`, progressKey = JSON.stringify([draftKey, scopeKey]);
  // the newest in a ref too: typing keeps its text there without drawing the review again
  const [notes, setNotesNow] = useState<Note[]>(() => kept.get(draftKey) ?? NONE), notesRef = useRef(notes);
  const hold = (next: Note[]) => { notesRef.current = next; if (next.length) kept.set(draftKey, next); else kept.delete(draftKey); };
  const setNotes = (next: Note[]) => { hold(next); setNotesNow(next); };
  const [writing, setWriting] = useState<number | null>(null);
  const [split, setSplitNow] = useState(() => localStorage.getItem(SPLIT) === "1");
  const setSplit = (on: boolean) => { localStorage.setItem(SPLIT, on ? "1" : "0"); setSplitNow(on); };
  const [viewed, setViewed] = useState<Map<string, string>>(() => progress.get(progressKey) ?? new Map());
  // files unfolded or folded by hand, over how they start
  const [open, setOpen] = useState(new Map<string, boolean>());
  // a file too big for the whole review, asked for alone: its lines, by the content they are of ("" while on their way)
  const [alone, setAlone] = useState(new Map<string, Shown | "">());
  const pane = useRef<HTMLElement>(null), scroller = useRef<HTMLDivElement>(null), cards = useRef(new Map<string, HTMLDivElement>());
  const [activeHunk, setActiveHunk] = useState<{ path: string; k: number } | null>(null);
  const [loadError, setLoadError] = useState(false);
  const saved = notes.filter((n) => n.text), now = useRef({ writing, saved: 0 });
  now.current = { writing, saved: saved.length };
  // the box at the foot: a commit of the uncommitted changes, a pull request of the branch. A turn's changes are part of the
  // folder's: its way to a commit leads there (the change card's Review opens a turn, and it had none). None where there is
  // no repository (its review names no place in one), nor on a core that does not say what a commit would take
  const onTurn = scope.scope === "turn", desk = useDesk(git?.id ?? ""), canBox = !!git && !(review && (review.prefix == null || (scope.scope === "uncommitted" && !review.marks))), boxOn = canBox && !onTurn && desk.open;
  const openBox = (on: boolean) => { if (!git) return; setDesk(git.id, { open: on }); if (!on) pane.current?.focus({ preventScroll: true }); };
  const toBox = () => {
    if (!canBox) return;
    // (at the file you were looking at)
    if (onTurn) { setScope({ scope: "uncommitted", turn: undefined }); setSel(current ?? null); setWanted(current); }
    // (what was just done stands there: on to the next)
    if (boxOn && desk.done && !desk.run) setDesk(git!.id, { done: null, bad: null });
    openBox(true);
    requestAnimationFrame(() => (document.querySelector<HTMLElement>("[data-commit] textarea") ?? document.querySelector<HTMLElement>("[data-commit]"))?.focus({ preventScroll: true }));
  };
  const closeWithNotice = () => {
    const n = now.current.saved;
    if (n > 0) toast(`${n} unsent review comment${n === 1 ? "" : "s"} kept until you return to Review`, { key: "review-draft" });
    onClose();
  };
  // one reading at a time: a big repository takes seconds, and the agent's steps come faster (`more`: once more after it)
  const asked = useRef({ at: 0, more: false });
  const load = () => {
    if (asked.current.at && Date.now() - asked.current.at < 20_000) { asked.current.more = true; return Promise.resolve(); }
    asked.current = { at: Date.now(), more: false };
    setLoadError(false);
    return core.review(scope.scope, scope.turn).catch(() => { asked.current.at = 0; setLoadError(true); });
  };

  const files = useMemo(() => {
    // the files edited first, what a build or test run wrote (bytecode, caches) after them (review 16)
    const all = review ? shown(review) : [];
    return [...all.filter((f) => !generated(f.path)), ...all.filter((f) => generated(f.path))].map((f) => { const own = alone.get(f.id); return own ? { ...own, id: f.id } : f; });
  }, [review, alone]);
  // what a build or test run wrote is folded, as the change card and the panel fold it (review 20: Review listed three .pyc
  // files as A with "A binary file" cards, "5 files" beside the card's "2 files changed"); Show lists them after the rest
  const gen = useMemo(() => files.filter((f) => generated(f.path)), [files]), allGen = gen.length > 0 && gen.length === files.length;
  const [showGen, setShowGen] = useState(() => !!start.path && generated(start.path));
  const listed = useMemo(() => (showGen || allGen ? files : files.filter((f) => !generated(f.path))), [files, showGen, allGen]);
  const isViewed = (f: Shown) => viewed.get(f.path) === f.id;

  // Find reads the diff, not the page: every file, folded, generated or far off, its name first and then its lines
  const { lines, starts, eager } = useMemo(() => {
    const lines: string[] = [], starts = new Map<string, number>(), rows = files.reduce((n, f) => n + f.pieces.reduce((n, p) => n + p.lines.length, 0), 0);
    // a small diff is drawn whole; of a big one the first screenful, the rest as the window comes near
    const eager = new Map<string, number>();
    for (const f of files) {
      starts.set(f.path, lines.length + 1);
      eager.set(f.path, rows <= EAGER ? Infinity : Math.max(0, 200 - lines.length));
      lines.push(f.path);
      for (const p of f.pieces) for (const l of p.lines) lines.push(l[0] === "\\" ? "" : l.slice(1));
    }
    return { lines, starts, eager };
  }, [files]);
  const [shownFor, setShownFor] = useState(0);

  const quietly = () => matchMedia("(prefers-reduced-motion: reduce)").matches;
  /** Brings a file, a piece of it, or one of its lines into view, unfolded and drawn. Smooth where it is near: a far one is
   * gone to at once, not flown over. */
  const goTo = (path: string, k?: number, i?: number) => {
    const f = files.find((f) => f.path === path);
    if (!f) return;
    const row = i === undefined || !split ? i ?? 0 : Math.max(0, sideBySide(f.pieces[k!]).findIndex((r) => r.left === i || r.right === i));
    const key = partKey(path, k ?? 0, row);
    ops.wanted.key = key;
    flushSync(() => {
      if (generated(path)) setShowGen(true);
      if (k !== undefined) setOpen((o) => new Map(o).set(path, true));
      ops.parts.get(key)?.();
    });
    const card = cards.current.get(path), box = scroller.current;
    const el = i !== undefined ? card?.querySelector(`[data-source-line="${starts.get(path)! + 1 + f.pieces.slice(0, k).reduce((n, p) => n + p.lines.length, 0) + i}"]`)
      : k !== undefined ? card?.querySelector(`[data-piece="${CSS.escape(`${path}\0${k}`)}"]`) ?? [...card?.querySelectorAll("[data-piece]") ?? []][k] : card;
    ops.wanted.key = null;
    if (!el || !box) return;
    const far = Math.abs(el.getBoundingClientRect().top - box.getBoundingClientRect().top) > 1.5 * box.clientHeight;
    el.scrollIntoView({ block: i !== undefined ? "center" : "start", behavior: far || quietly() ? "auto" : "smooth" });
  };
  /** Find's match on line `n` of `lines`: its file unfolded, its rows drawn. */
  const reveal = (n: number) => {
    const f = [...files].reverse().find((f) => starts.get(f.path)! <= n);
    if (!f) return;
    let i = n - starts.get(f.path)! - 1, k = 0;
    if (generated(f.path)) setShowGen(true);
    if (i >= 0) {
      while (i >= f.pieces[k].lines.length) i -= f.pieces[k++].lines.length;
      const row = split ? Math.max(0, sideBySide(f.pieces[k]).findIndex((r) => r.left === i || r.right === i)) : i, key = partKey(f.path, k, row);
      ops.wanted.key = key;
      setOpen((o) => new Map(o).set(f.path, true));
      ops.parts.get(key)?.();
    }
    setShownFor((v) => v + 1);
  };
  // the file asked for (a change card's row, the list, a key) stays the chosen one until you scroll: near the end of the
  // changes it cannot come up to the top, and the one above it was marked (review 55)
  const chosen = useRef<string | null>(null);
  const toFile = (path: string) => { chosen.current = path; setSel(path); goTo(path); };
  const go = useRef((path: string) => latest.current.toFile(path));
  const stepFile = (dir: 1 | -1) => {
    if (!listed.length) return;
    toFile(listed[(Math.max(0, listed.findIndex((f) => f.path === sel)) + dir + listed.length) % listed.length].path);
  };
  const stepHunk = (dir: 1 | -1) => {
    const all = listed.filter((f) => open.get(f.path) ?? (!isViewed(f) && !folds(f))).flatMap((f) => f.pieces.map((_, k) => ({ path: f.path, k })));
    if (!all.length) return;
    const at = activeHunk ? all.findIndex((h) => h.path === activeHunk.path && h.k === activeHunk.k) : -1;
    const next = all[at < 0 ? (dir > 0 ? 0 : all.length - 1) : (at + dir + all.length) % all.length];
    chosen.current = next.path; setActiveHunk(next); setSel(next.path);
    goTo(next.path, next.k);
  };
  const toggleViewed = (path: string) => {
    const f = files.find((f) => f.path === path), next = new Map(viewed);
    if (!f) return;
    if (isViewed(f)) next.delete(path); else next.set(path, f.id);
    progress.delete(progressKey);
    if (next.size) progress.set(progressKey, next);
    if (progress.size > 64) progress.delete(progress.keys().next().value!);
    setViewed(next);
    setOpen((o) => { const n = new Map(o); n.delete(path); return n; });
  };

  /** The last revert put back: the files, and what of them was staged. */
  const undo = useRef<{ back: () => Promise<unknown>; path: string } | null>(null);
  const restore = () => {
    const last = undo.current;
    if (!last) return;
    undo.current = null;
    last.back().then(() => { toast(`${last.path} is back as it was`, { key: "review-revert" }); }, (e) => fail(e)).finally(() => { if (pane.current) load(); });
  };
  const fail = (e: unknown) => toast(String(e).replace(/^Error:\s*/, ""), { kind: "error", key: "review-act" });
  const act: Ops["act"] = async (f, what, k) => {
    const p = k === null ? null : f.pieces[k];
    if (!review?.files) {
      // a core before 0.11 takes the patch, says how it went in the chat, and knows no Unstage
      await core.piece(p ? patchOf(f, p) : patchOfFile(f), what === "stage").catch(fail);
      await new Promise((r) => setTimeout(r, 300));
      return void load();
    }
    try {
      const back = await core.act({ do: what, path: f.path, from: f.from, head: `${f.head.join("\n")}\n`, piece: p ? [p.header, ...p.lines, ""].join("\n") : undefined });
      if (what === "revert" && back) {
        undo.current = { back, path: f.path };
        toast(`Reverted ${p && f.pieces.length > 1 ? "a piece of " : ""}${f.path}`, { key: "review-revert", action: { label: "Undo", run: () => latest.current.restore() } });
      }
    } catch (e) { fail(e); }
    void load();
  };
  // the cards' way to all of this: one object for good, what it does always the newest
  const latest = useRef({ act, toggleViewed, restore, comment: (_f: Shown, _k: number, _i: number) => {}, close: (_id: number, _how: "save" | "draft" | "drop", _text?: string) => {}, showAlone: (_path: string) => {}, stepHunk, stepFile, toFile, closeWithNotice, sel, listed, load, boxOn, openBox, toBox });
  const ops = useRef<Ops>({
    act: (...a) => latest.current.act(...a), view: (p) => latest.current.toggleViewed(p),
    fold: (path, on) => { setOpen((o) => new Map(o).set(path, on)); if (on) latest.current.showAlone(path); },
    comment: (...a) => latest.current.comment(...a), write: (id) => setWriting(id),
    type: (id, text) => hold(notesRef.current.map((n) => (n.id === id ? { ...n, draft: text.trim() && text !== n.text ? text : undefined } : n))),
    close: (...a) => latest.current.close(...a),
    remove: (id) => setNotes(notesRef.current.filter((n) => n.id !== id)),
    parts: new Map(), wanted: { key: null }, letters: { n: 90 },
  }).current;
  const comment: Ops["comment"] = (f, k, i) => {
    const rows = rowsOf(f), at = rows.findIndex((r) => r.k === k && r.i === i), r = rows[at];
    // one left with what is in it, as a click beside an editor does
    const rest = notesRef.current.filter((n) => n.text || n.draft), there = rest.find((n) => isOn(n, f.path, r.line, r.quote) && (n.scope === scopeKey || n.text));
    const note = there ?? { id: ++ids, scope: scopeKey, path: f.path, line: r.line, quote: r.quote, around: [rows[at - 1]?.quote.slice(1) ?? "", rows[at + 1]?.quote.slice(1) ?? ""] as [string, string], text: "" };
    setNotes(there ? rest : [...rest, note]);
    setWriting(note.id);
  };
  const close: Ops["close"] = (id, how, text) => {
    setNotes(notesRef.current.map((n) => (n.id !== id || how === "draft" ? n : { ...n, text: how === "save" ? text!.trim() : n.text, draft: undefined })).filter((n) => n.text || n.draft));
    setWriting(null);
    pane.current?.focus({ preventScroll: true });
  };
  const showAlone = (path: string) => {
    const f = files.find((f) => f.path === path);
    if (!f?.facts.left_out || alone.has(f.id)) return;
    setAlone((m) => new Map(m).set(f.id, ""));
    core.review(scope.scope, scope.turn, f.path, f.from).catch(() => setAlone((m) => { const n = new Map(m); n.delete(f.id); return n; }));
  };
  latest.current = { act, toggleViewed, restore, comment, close, showAlone, stepHunk, stepFile, toFile, closeWithNotice, sel, listed, load, boxOn, openBox, toBox };

  // the file at the top of the view and how far it is from there: put back after the diff changed above or in it
  const place = useRef<{ path: string; top: number } | null>(null);
  useLayoutEffect(() => {
    const p = place.current, card = p && cards.current.get(p.path), box = scroller.current;
    place.current = null;
    if (p && card && box) box.scrollTop += card.getBoundingClientRect().top - box.getBoundingClientRect().top - p.top;
  }, [review]);
  useEffect(() => {
    // Clear stale diff on scope switch so Uncommitted never masquerades as Branch while loading (review 25, D7).
    setReview(null);
    setWriting(null);
    setOpen(new Map()); setAlone(new Map());
    setViewed(progress.get(progressKey) ?? new Map());
    // what was being typed when the scope changed is a draft there
    setNotes(notesRef.current.filter((n) => n.text || n.draft));
    let last = "";
    // its own scope's answer alone, every file (a step asks for one file's in a turn with the same op, for its line numbers)
    const off = core.onReview((r) => {
      if (r.scope !== scope.scope || (r.turn ?? undefined) !== scope.turn || r.path) return;
      if (r.file) {
        const own = shown(r)[0];
        if (own) setAlone((m) => { const n = new Map(m); for (const [id, was] of m) if (was === "" && id === headId(own)) n.set(id, own); return n; });
        return;
      }
      const more = asked.current.more;
      asked.current = { at: 0, more: false };
      if (more) void latest.current.load();
      // the same as it was: nothing is drawn again (`marks`: a file whose lines are not shown can be another one)
      const is = JSON.stringify([r.text, r.files, r.error, r.marks]);
      if (is === last) return;
      last = is;
      const box = scroller.current, top = box?.getBoundingClientRect().top ?? 0;
      const first = [...cards.current].filter(([, el]) => el.isConnected).map(([path, el]) => ({ path, top: el.getBoundingClientRect().top - top, end: el.getBoundingClientRect().bottom - top })).filter((c) => c.end > 0).sort((a, b) => a.top - b.top)[0];
      if (first && box && box.scrollTop > 0) place.current = first;
      setNotes(follow(notesRef.current, shown(r), scopeKey));
      setReview(r);
    });
    asked.current = { at: 0, more: false };
    load();
    setActiveHunk(null);
    // (its box has the keyboard as it opens, and as its own buttons change the scope)
    if (!document.activeElement?.closest("[data-commit]")) pane.current?.focus();
    // Esc goes back to the conversation unless a dialog/menu, FindBar or comment editor sits above it;
    // j/k step hunks, [/] step files, v toggles Viewed on the active file (review 25, S2), c goes to the commit box; undo takes
    // a revert back. Esc shuts that box first.
    const key = (e: KeyboardEvent) => {
      const t = e.target as HTMLElement | null, on = latest.current;
      const inField = t instanceof HTMLInputElement || t instanceof HTMLTextAreaElement || t?.isContentEditable;
      const modalUp = !!document.querySelector("[role=dialog]:not(.tz-out), [role=alertdialog]:not(.tz-out), [role=menu], [role=search], .tz-pop:not(.tz-out)");
      if (e.key === "Escape" && !modalUp) {
        if (now.current.writing !== null) { on.close(now.current.writing, "draft"); return; }
        if (on.boxOn) { on.openBox(false); return; }
        on.closeWithNotice();
        requestAnimationFrame(() => document.querySelector<HTMLTextAreaElement>("textarea[aria-label=Message]")?.focus());
      } else if (!inField && !modalUp && (e.metaKey || e.ctrlKey) && !e.shiftKey && !e.altKey && e.key.toLowerCase() === "z") {
        e.preventDefault(); on.restore();
      } else if (!inField && !modalUp && !e.metaKey && !e.ctrlKey && !e.altKey) {
        if (e.key === "j") { e.preventDefault(); on.stepHunk(1); }
        else if (e.key === "k") { e.preventDefault(); on.stepHunk(-1); }
        else if (e.key === "]") { e.preventDefault(); on.stepFile(1); }
        else if (e.key === "[") { e.preventDefault(); on.stepFile(-1); }
        else if (e.key === "c") { e.preventDefault(); on.toBox(); }
        else if (e.key === "v") {
          const cur = on.sel ?? on.listed[0]?.path;
          if (cur) { e.preventDefault(); on.toggleViewed(cur); }
        }
      }
    };
    window.addEventListener("keydown", key);
    return () => { off.then((f) => f()); window.removeEventListener("keydown", key); };
  }, [scope.scope, scope.turn]);
  // The files may have changed: read again when the window comes back to the front, and shortly after the agent did
  // something; not while a comment is written (its line would move under it: then once it is done). A turn's diff is fixed.
  const due = useRef(false), fixed = scope.scope === "turn";
  useEffect(() => {
    if (fixed) return;
    const again = () => { if (now.current.writing !== null) due.current = true; else void latest.current.load(); };
    window.addEventListener("focus", again);
    return () => window.removeEventListener("focus", again);
  }, [fixed]);
  const first = useRef(true);
  useEffect(() => {
    if (first.current) { first.current = false; return; }
    if (fixed) return;
    if (now.current.writing !== null) { due.current = true; return; }
    const t = setTimeout(() => void latest.current.load(), 600);
    return () => clearTimeout(t);
  }, [work]);
  useEffect(() => { if (writing === null && due.current) { due.current = false; void latest.current.load(); } }, [writing]);
  // a change card's "Diff" opens here at its file
  const [wanted, setWanted] = useState(start.path);
  // asked for again while it is open (the palette): that scope, that file
  const began = useRef(start);
  useEffect(() => {
    if (began.current === start) return;
    began.current = start;
    setScope({ scope: start.scope, turn: start.turn }); setSel(start.path ?? null); setWanted(start.path);
  }, [start]);
  /** The line a key stands on (0: the file). */
  const showLine = (path: string, line: number) => {
    const f = files.find((f) => f.path === path), r = f && line ? rowsOf(f).find((r) => r.line === line && r.quote[0] !== "-") : undefined;
    chosen.current = path; setSel(path);
    if (r) goTo(path, r.k, r.i); else goTo(path);
  };
  useEffect(() => {
    // (the files of the scope before are still there for a moment as it changes)
    if (!wanted || !files.length || review?.scope !== scope.scope) return;
    const f = files.find((f) => f.path === wanted) ?? files.find((f) => f.from === wanted);
    if (f) { cards.current.get(f.path)?.scrollIntoView({ block: "start" }); chosen.current = f.path; setSel(f.path); }
    setWanted(undefined);
  }, [files, wanted]);
  // about how many letters a row holds, for the height of parts not drawn yet
  useLayoutEffect(() => { if (scroller.current) ops.letters.n = (scroller.current.clientWidth - 42) / 7.2 - 18; });
  // scroll-spy: highlight whichever file sits at the top of the diff viewport
  const onDiffScroll = () => {
    const box = scroller.current;
    if (!box || !listed.length || (chosen.current && listed.some((f) => f.path === chosen.current))) return;
    const top = box.getBoundingClientRect().top + 48;
    // the last file that begins above that line, by halves: thousands of them were measured on every step
    let a = 0, b = listed.length - 1;
    while (a < b) {
      const m = (a + b + 1) >> 1, el = cards.current.get(listed[m].path);
      if (el && el.getBoundingClientRect().top <= top) a = m; else b = m - 1;
    }
    const active = listed[a].path;
    setSel((cur) => (cur === active ? cur : active));
  };
  const byHand = () => { chosen.current = null; };
  const nav = useRef<HTMLDivElement>(null), current = sel !== null && listed.some((f) => f.path === sel) ? sel : listed[0]?.path;
  useEffect(() => { nav.current?.querySelector("[aria-current]")?.scrollIntoView({ block: "nearest" }); }, [current]);

  const send = () => {
    onSend(letter(saved, review?.prefix ?? ""));
    setNotes(notesRef.current.filter((n) => !n.text));
    onClose();
  };
  const byFile = useMemo(() => { const m = new Map<string, Note[]>(); for (const n of notes) if (!n.lost && (n.text || n.scope === scopeKey)) m.set(n.path, [...m.get(n.path) ?? [], n]); return m; }, [notes, scopeKey]);
  const lost = notes.filter((n) => n.lost && n.scope === scopeKey);
  const rowOf = (n: Note) => { const f = files.find((f) => f.path === n.path); return f && rowsOf(f).find((r) => isOn(n, n.path, r.line, r.quote)); };
  /** Shown in this view: one of its own, or a comment on a line that is the same here. */
  const here = (n: Note) => n.scope === scopeKey || !!rowOf(n);
  const mine = notes.filter((n) => n.text || (n.draft && n.scope === scopeKey));
  const scopeName = (key: string) => { const [s, t] = key.split(":"); return s === "turn" ? `turn ${+t + 1}` : s === "branch" ? "branch" : "uncommitted"; };
  // a comment of another view: gone to once that view's files are in
  const goal = useRef<number | null>(null);
  const toNote = (n: Note) => {
    const r = rowOf(n);
    if (r) return goTo(n.path, r.k, r.i);
    if (n.scope === scopeKey) return scroller.current?.scrollTo({ top: 0 });
    const [s, t] = n.scope.split(":");
    goal.current = n.id; setSel(null); setScope({ scope: s, turn: t ? +t : undefined });
  };
  useEffect(() => {
    const n = goal.current !== null && review ? notesRef.current.find((n) => n.id === goal.current && n.scope === scopeKey) : undefined;
    if (n) { goal.current = null; toNote(n); }
  }, [review]);
  // the scopes as one switch of three, the turn picked in a menu beside it: a segment per turn ran off the header's row
  // past the thirteenth, with no way to reach the rest (the user, 2026-12-09)
  const scopes: (readonly [string, string])[] = [["uncommitted", "Uncommitted"], ["branch", "Branch"], ...(turns.length ? [["turn", "Turn"] as const] : [])];
  const lastTurn = useRef<number | undefined>(start.turn);
  if (scope.scope === "turn") lastTurn.current = scope.turn;
  const pickTurn = (t: number) => { setScope({ scope: "turn", turn: t }); setSel(null); };
  const added = listed.reduce((n, f) => n + f.added, 0), removed = listed.reduce((n, f) => n + f.removed, 0);
  const viewedCount = listed.filter(isViewed).length, stagedCount = listed.filter((f) => f.facts.staged === 2).length;
  const plural = (n: number, w: string) => `${n} ${w}${n === 1 ? "" : "s"}`;
  // why there is nothing to compare: the core's words (an older one says a branch's as its base)
  const error = review?.error ?? (review?.scope === "branch" && !review.text && review.base?.includes(" ") ? review.base : null);

  return (
    <section ref={pane} tabIndex={-1} aria-label="Review changes" className="tz-enter @container/review absolute inset-0 z-20 flex min-h-0 flex-col bg-main outline-none">
      {/* on the conversation's header's row (a drag region as it is), clear of the traffic lights in a narrow window */}
      <div data-tauri-drag-region="deep" className="flex h-[calc(40*var(--tz-pt)+1px)] flex-none items-center gap-2.5 border-b border-line-soft pl-[max(12px,var(--tz-lights,0px))] pr-4">
        <button onClick={closeWithNotice} aria-label="Back to the conversation" title="Back to the conversation (Esc)" className="flex min-h-7 flex-none items-center gap-1.5 rounded-md px-2 py-1 text-[12.5px] text-muted hover:bg-hover hover:text-ink">
          <ChevronLeft size={14} strokeWidth={1.5} /><span className="@max-[900px]/review:hidden">Conversation</span><kbd className="rounded-[5px] border border-line px-[5px] font-mono text-[11px] text-faint @max-[800px]/review:hidden">Esc</kbd></button>
        <span className="h-4 w-px bg-line-strong" aria-hidden="true" />
        <span className="font-medium @max-[860px]/review:hidden">Review</span>
        <Segmented label="What to review" value={scope.scope} options={scopes}
          onChange={(v) => v === "turn" ? pickTurn(lastTurn.current !== undefined && turns.includes(lastTurn.current) ? lastTurn.current : turns[turns.length - 1])
            : (setScope({ scope: v, turn: undefined }), setSel(null))} />
        {scope.scope === "turn" && scope.turn !== undefined && <TurnMenu turns={turns} turn={scope.turn} onPick={pickTurn} />}
        <span className="min-w-0 flex-1 truncate text-[12px] text-faint">{review?.scope === "branch" && review.base && !error ? `against ${review.base}` : ""}</span>
        {listed.some((f) => f.pieces.length > 0) && (
          <span className="flex flex-none items-center gap-0.5">
            <button onClick={() => stepHunk(-1)} title="Previous hunk (k)" aria-label="Previous hunk" className="grid size-6 place-items-center rounded text-muted hover:bg-hover hover:text-ink"><ChevronUp size={14} strokeWidth={1.5} /></button>
            <button onClick={() => stepHunk(1)} title="Next hunk (j)" aria-label="Next hunk" className="grid size-6 place-items-center rounded text-muted hover:bg-hover hover:text-ink"><ChevronDown size={14} strokeWidth={1.5} /></button>
          </span>
        )}
        <Segmented label="Layout" value={split ? "split" : "unified"} options={[["unified", "Unified"], ["split", "Split"]]} onChange={(v) => setSplit(v === "split")} />
        {saved.length > 0 && <button onClick={send} className={`${accentButton} flex-none`}>
          Send {saved.length} <span className="@max-[860px]/review:sr-only">comment{saved.length === 1 ? "" : "s"}</span></button>}
        {canBox && <button onClick={() => (boxOn && !desk.done ? openBox(false) : toBox())} aria-expanded={boxOn} aria-keyshortcuts="c"
          title={scope.scope === "branch" ? "Push this branch, or open a pull request (c)" : "Commit what changed, and push it or open a pull request with it (c)"} className={`${quietButton} flex-none ${boxOn ? "bg-hover" : ""}`}>
          {desk.run && desk.run.step !== "write" ? <span className="tz-live">{STEPS[desk.run.step]}</span> : scope.scope === "branch" ? "Pull request…" : "Commit…"}</button>}
      </div>
      <div className="flex min-h-0 flex-1">
        <nav aria-label="Changed files" className="flex w-60 flex-none flex-col border-r border-line-soft">
          <div ref={nav} className="tz-tiles flex min-h-0 flex-1 flex-col overflow-auto p-2">
          {loadError ? <div role="alert" className="px-2 py-1.5 text-[12.5px] text-muted">Couldn’t load changes. <button onClick={load} className={quietButton}>Retry</button></div>
            : !review && <div className="px-2 py-1.5 text-[12.5px] text-faint">Loading…</div>}
          {review && files.length === 0 && <div className="px-2 py-1.5 text-[12.5px] text-faint">{error ? "Nothing to compare." : "No changes."}</div>}
          {listed.length > 0 && <div className="mb-1 px-2 py-2">
            <div className="mb-1.5 flex items-center justify-between text-[12px]">
              <span className="font-medium text-ink">{allGen ? "Generated files" : "Changed files"}</span>
              <span className="tabular-nums text-muted">{viewedCount}/{listed.length} viewed</span>
            </div>
            <div role="progressbar" aria-label="Files viewed" aria-valuemin={0} aria-valuenow={viewedCount} aria-valuemax={listed.length} className="h-1 overflow-hidden rounded-full bg-line">
              <div className={`h-full transition-[width] ${viewedCount === listed.length ? "bg-ok" : "bg-live"}`} style={{ width: `${100 * viewedCount / listed.length}%` }} />
            </div>
          </div>}
          {listed.length > 1 && viewedCount < listed.length && <button type="button" className="mb-1 flex min-h-7 flex-none items-center justify-between rounded-md px-2 text-[12px] text-accent-ink hover:bg-hover" onClick={() => {
            const at = Math.max(0, listed.findIndex((f) => f.path === current));
            const next = [...listed.slice(at + 1), ...listed.slice(0, at + 1)].find((f) => !isViewed(f));
            if (next) toFile(next.path);
          }}>Next unreviewed<ChevronDown size={13} /></button>}
          {listed.map((f) => <FileRow key={f.path} f={f} viewed={isViewed(f)} current={current === f.path} onGo={go.current} />)}
          {review?.more ? <div className="px-2 py-1.5 text-[11.5px] text-faint">and {review.more.toLocaleString("en-US")} more files, too many to list</div> : null}
          {/* hairlines, not middle dots (design review 10) */}
          {listed.length > 0 && <Parts className="mt-2 flex flex-wrap border-t border-line-soft px-2 pt-2 text-[11.5px] text-faint"
            items={[plural(listed.length, "file"), (added > 0 || removed > 0) && <span key="n"><Counts added={added} removed={removed} /></span>, stagedCount > 0 && `${stagedCount} staged`]} />}
          {gen.length > 0 && !allGen && <button onClick={() => setShowGen(!showGen)} title={gen.slice(0, 40).map((f) => f.path).join("\n")}
            className="mt-1 flex w-full flex-none items-center justify-between rounded-md px-2 py-1 text-left text-[11.5px] text-faint hover:bg-hover hover:text-ink">
            <span>{plural(gen.length, "generated file")}</span><span className="text-accent-ink">{showGen ? "Hide" : "Show"}</span></button>}
          </div>
          {/* every comment that will be sent, wherever its line is (folded, far off, gone from the diff, in another view), and
              this view's drafts */}
          {mine.length > 0 && <section aria-label="Your comments" className="max-h-[40%] flex-none overflow-auto border-t border-line-soft p-2">
            <h3 className="px-2 py-1 text-[12px] font-medium text-ink">Your comments</h3>
            {mine.map((n) => <button key={n.id} type="button" onClick={() => toNote(n)} title={`${n.path}, line ${n.line}\n${n.text || n.draft}`}
              className="flex w-full flex-col rounded-md px-2 py-1 text-left hover:bg-hover">
              <span className="block w-full truncate text-[12.5px] text-ink-2">{n.text || n.draft}</span>
              <Parts className="flex w-full min-w-0 text-[11.5px] text-faint" items={[<span key="p" className="min-w-0 truncate font-mono">{n.path.slice(n.path.lastIndexOf("/") + 1)}:{n.line}</span>,
                !n.text && "draft", n.lost && "line changed", !here(n) && scopeName(n.scope)].map((x) => typeof x === "string" ? <span key={x} className="flex-none">{x}</span> : x)} />
            </button>)}
          </section>}
        </nav>
        <div className="relative flex min-h-0 min-w-0 flex-1 flex-col">
        <FindBar rootSelector="[data-review-find-root]" placeholder="Find in this diff" file={{ lines, start: shownFor, reveal }} />
        <div ref={scroller} data-review-find-root="" onScroll={onDiffScroll} onWheel={byHand} onTouchMove={byHand} onPointerDown={byHand} onKeyDown={byHand} className="tz-tiles min-w-0 flex-1 overflow-auto px-5 py-4 [overflow-anchor:none]">
          {!review && !loadError && <div className="px-1 py-2 text-[12.5px] text-faint">Loading diff…</div>}
          {review && !files.length && <div className="mx-auto max-w-[380px] py-16 text-center">
            <p className="font-prose text-[21px] text-ink">{error ? "Nothing to compare" : "No changes to review"}</p>
            <p className="mt-2 text-[13px] text-muted">{error ?? "Try a different scope or return to the conversation."}</p>
            <button className={`mt-4 ${quietButton}`} onClick={closeWithNotice}>Back to conversation</button>
          </div>}
          {allGen && <p className="mb-4 text-[12.5px] text-muted">Only files that a build or a test run writes changed, none that anyone edits.</p>}
          {lost.length > 0 && <section aria-label="Comments on lines that changed" className="mb-4 rounded-lg border border-line bg-card">
            <div className="border-b border-line-soft px-3 py-2 text-[12.5px] text-muted">{lost.length === 1 ? "The line of this comment has changed since. It is still sent, with the line as it was." : "The lines of these comments have changed since. They are still sent, with the lines as they were."}</div>
            {lost.map((n) => <div key={n.id} className="border-b border-line-soft px-3 py-2 text-[12.5px] last:border-0">
              <div className="mb-1 flex min-w-0 gap-2 font-mono text-[11.5px] text-faint"><span className="flex-none">{n.path}:{n.line}</span><span className="min-w-0 truncate">{n.quote.slice(1).trim()}</span></div>
              <div className="flex items-start gap-2"><Said note={n} ops={ops} /></div></div>)}
          </section>}
          {listed.map((f) => <div key={f.path} ref={(el) => { if (el) cards.current.set(f.path, el); else cards.current.delete(f.path); }} className="mb-4 scroll-mt-4 rounded-lg border border-line bg-card">
            <ReviewFile f={f} viewed={isViewed(f) ? "yes" : viewed.has(f.path) ? "stale" : null} open={open.get(f.path)} split={split} canAct={scope.scope === "uncommitted" && !!git}
              notes={byFile.get(f.path) ?? NONE} writing={writing !== null && byFile.get(f.path)?.some((n) => n.id === writing) ? writing : null} active={activeHunk?.path === f.path ? activeHunk.k : null}
              at={starts.get(f.path)!} eager={eager.get(f.path)!} loading={alone.get(f.id) === ""} ops={ops} /></div>)}
        </div>
        </div>
      </div>
      {canBox && <CommitPlace open={boxOn} id={git!.id} kind={scope.scope === "branch" ? "branch" : "commit"} folder={git!.folder} branch={git!.branch} review={scope.scope === "uncommitted" ? review : null} busy={git!.busy} pr={git!.pr}
        onSay={(text) => { onSend(text); onClose(); }} onReload={() => { void latest.current.load(); }} onShow={showLine} onDone={git!.onDone} openPr={git!.openPr} onClose={() => openBox(false)}
        onKind={(k) => { setScope({ scope: k === "branch" ? "branch" : "uncommitted", turn: undefined }); setSel(null); }} />}
      {foot && <div className="flex-none border-t border-line-soft bg-main pb-1 pt-3">{foot}</div>}
    </section>
  );
}

/** One file in the list: its letter (a tick once viewed), its name and folder, its counts, whether it is staged. */
const FileRow = memo(function FileRow({ f, viewed, current, onGo }: { f: Shown; viewed: boolean; current: boolean; onGo: (path: string) => void }) {
  const [letter, word] = statusOf(f), name = f.path.slice(f.path.lastIndexOf("/") + 1), dir = f.path.slice(0, f.path.length - name.length), held = f.facts.staged;
  const tone = { A: "text-ok", D: "text-bad", M: "text-warn", R: "text-accent-ink", C: "text-bad" }[letter];
  return (
    <button title={`${f.path}, ${word}`} onClick={() => onGo(f.path)} aria-current={current ? "true" : undefined}
      className={`flex w-full flex-none items-center gap-2 rounded-md px-2 py-1.5 text-left text-[12.5px] ${viewed ? "text-muted" : "text-ink-2"} aria-current:bg-selected hover:bg-hover`}>
      <span className={`w-3 flex-none font-mono text-[11px] ${viewed ? "text-ok" : tone}`}>{viewed ? "✓" : letter}</span>
      <span className="min-w-0 flex-1"><span className="flex items-baseline gap-2"><span className="min-w-0 flex-1 truncate font-medium">{name}</span><Counts added={f.added} removed={f.removed} className="flex-none text-[11.5px]" /></span>
        {(dir || held) && <span className="flex items-baseline gap-2 text-[11.5px] text-faint">{dir && <span className="min-w-0 flex-1 truncate font-mono">{dir}</span>}{held && <span className="flex-none">{held === 2 ? "staged" : "partly staged"}</span>}</span>}</span>
    </button>
  );
});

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
