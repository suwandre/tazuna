import { useContext, useEffect, useLayoutEffect, useRef, useState, type ComponentProps, type ComponentType, type ReactNode } from "react";
import { Bot, Check, ChevronLeft, ChevronRight, ChevronUp, FileText, FolderSearch, Globe, LoaderCircle, Pencil, ScrollText, Search, Square, SquareTerminal, X } from "lucide-react";
import { Markdown } from "../lib/markdown";
import { groundNow } from "../lib/chrome";
import { shortPath } from "../lib/steps";
import { meetSubs, placeOfSub, SubOpen } from "../lib/subs";
import type { Sub, SubFull, SubStep as Step } from "../lib/tazuna";
import { modelLabel, pct1, pctText, type Message, type ToolStep } from "../lib/types";
import { quietButton } from "./Controls";
import { strokes } from "./Mark";
import { dur, priceSaid, Rule, Slip, Sum, tok } from "./Receipt";
import { Sep } from "./Sep";
import { PathLabel } from "./Step";

// Claude's subagents (design review 15, mockups/v15.html: S1 a, S2 a, S3 b, S4 a): the pill over the box with the latest
// batch, its popover, the Subagents tab (a list, then one's detail), and their rows in the transcript. Loaded the first time
// a conversation has one (App, builtins.tsx): nothing of it before.

/** How long it has worked by `now` (ms): its own count where it has ended, else the time since it started. */
export const secsOf = (s: Sub, now = Date.now()) => s.status === "running" ? Math.max(s.secs ?? 0, (now - s.started_at) / 1000) : s.secs ?? Math.max(0, ((s.ended_at ?? now) - s.started_at) / 1000);
/** A step's time from its start, "1:32". */
export const clockOf = (secs: number) => `${Math.floor(secs / 60)}:${String(Math.floor(secs % 60)).padStart(2, "0")}`;
const base = (p: string) => p.split("/").pop() ?? p;
/** A path in a step's words (claude names most files whole: "Reading /Users/x/app/src/a.ts"). */
const pathy = (t: string) => /^[~/]?[\w.@-]+(\/[\w.@-]+)+$|^[\w.-]+\.\w+$/.test(t);
/** A step's words said short (the pill's): a path to its file's name ("Reading upload.e2e.ts"). */
export const short = (said: string) => said.split(" ").map((w) => (pathy(w) && w.includes("/") ? base(w) : w)).join(" ");
/** A step's words with its paths from the conversation's folder ("Reading src/a.ts"; ~ for home outside it). */
export const rel = (said: string, cwd?: string) => said.split(" ").map((w) => { if (!pathy(w)) return w; const { dir, name } = shortPath(w, cwd); return dir + name; }).join(" ");
/** The result's first line, its markdown marks taken off (a heading's #, a list's -, **, `). */
export function firstLine(text: string): string {
  const line = text.split("\n").map((l) => l.trim()).find((l) => l && !/^(```|---|\|)/.test(l)) ?? "";
  return line.replace(/^#+\s*/, "").replace(/^([-*+]|\d+\.)\s+/, "").replace(/\*\*|__|`/g, "").replace(/\[([^\]]+)\]\([^)]*\)/g, "$1").trim();
}
/** Running first, then ended; the newest first in each (the tab's, the popover's and the stack's order). */
export const ordered = (subs: Sub[]) => [...subs].sort((a, b) => Number(b.status === "running") - Number(a.status === "running") || b.started_at - a.started_at);
/** The newest step among the running ones: the pill's live step. */
export const newest = (subs: Sub[]) => subs.filter((s) => s.status === "running" && s.step)
  .reduce<Sub | null>((m, s) => (!m || s.started_at + s.step![0] * 1000 > m.started_at + m.step![0] * 1000 ? s : m), null);
/** "now", "5m", "3h", "2d" since `at` (Unix s): the sidebar's ages (Sidebar.tsx `age`, which needs a window to load). */
const age = (at: number, now: number) => { const s = now - at; return s < 60 ? "now" : s < 3600 ? `${Math.floor(s / 60)}m` : s < 86400 ? `${Math.floor(s / 3600)}h` : `${Math.floor(s / 86400)}d`; };
const said = (s: Sub) => (s.status === "running" ? "working" : s.status === "done" ? "done" : s.status === "failed" ? "failed" : s.by_you ? "stopped by you" : "stopped");

/** Re-renders each second while `on` (a running one's time). */
function useNow(on: boolean) {
  const [now, setNow] = useState(Date.now);
  useEffect(() => { if (!on) return; setNow(Date.now()); const t = setInterval(() => setNow(Date.now()), 1000); return () => clearInterval(t); }, [on]);
  return now;
}

/** Its avatar (S2 a): the mark's negative, ink strokes on a paper tile with a hairline, writing its strokes in `live` while
 * it works (the mark's stroke order; drawn whole under reduced motion); a badge once it ended: a check (done), a cross
 * (failed), a square (stopped). */
export function Avatar({ s, size = 20, z }: { s: Sub; size?: number; z?: number }) {
  const run = s.status === "running";
  if (groundNow() !== "sheet") return <Face s={s} size={size} z={z} />;
  return (
    <span role="img" aria-label={`${s.title}: ${said(s)}`} title={`${s.title}: ${said(s)}`} className={`tz-av ${s.status} ${run ? "tz-mark-write" : ""}`} style={{ ["--s" as string]: `${size}px`, zIndex: z }}>
      <svg viewBox="1.5 1.5 13 13" fill="currentColor" aria-hidden="true"><g transform="translate(0.5 0)">{run && <g className="tz-mark-guide">{strokes}</g>}<g className="tz-mark-strokes">{strokes}</g></g></svg>
      {!run && <i aria-hidden="true" className={`tz-av-badge ${s.status}`}>{s.status === "done" ? <Check strokeWidth={3.2} /> : s.status === "failed" ? <X strokeWidth={3.2} /> : <i className="tz-av-sq" />}</i>}
    </span>
  );
}
// a face of its own for each subagent, so one is known again in the card, in the transcript and in its tab: half of a
// 7 by 7 figure, mirrored, in one of six colours that mean nothing else (no green, red or amber)
const FACES = ["0010 0111 1101 1111 0111 0101 1000", "0001 0011 0111 1101 1111 0010 0101", "1000 0111 1101 1111 1111 0101 0100", "0110 1111 1101 1111 0111 0010 0110", "0011 0111 1101 1111 1011 0011 0110", "1001 1011 1111 1101 1111 0111 0010", "0001 0111 0101 0111 1111 1010 0010", "0100 0010 0111 1101 1111 1011 0010"]
  .map((f) => f.split(" ").flatMap((r, y) => [...r, ...[...r].slice(0, 3).reverse()].flatMap((c, x) => (c === "1" ? `M${x} ${y}h1v1h-1z` : []))).join(""));
function Face({ s, size = 20, z }: { s: Sub; size?: number; z?: number }) {
  const n = placeOfSub(s.id), run = s.status === "running";
  return (
    <span role="img" aria-label={`${s.title}: ${said(s)}`} title={`${s.title}: ${said(s)}`} className={`tz-av tz-face f${n % 6} ${s.status}`} style={{ ["--s" as string]: `${size}px`, zIndex: z }}>
      <svg viewBox="-1.5 -1.5 10 10" fill="currentColor" shapeRendering="crispEdges" aria-hidden="true"><path d={FACES[n % FACES.length]} /></svg>
      {!run && s.status !== "done" && <i aria-hidden="true" className={`tz-av-badge ${s.status}`}>{s.status === "failed" ? <X strokeWidth={3.2} /> : <i className="tz-av-sq" />}</i>}
    </span>
  );
}
/** The subagents in the quiet window's card: running first, four at most, the rest a click away. */
export function SubFloat({ subs, onOpen, onStop }: { subs: Sub[]; onOpen: (id: string | null) => void; onStop: (id: string) => void }) {
  const list = ordered(subs), run = subs.filter((s) => s.status === "running").length, bad = subs.filter((s) => s.status === "failed").length, now = useNow(run > 0);
  // one that failed is never among "the rest"
  const top = [...list.slice(0, 4)], lost = list.find((s) => s.status === "failed"); if (lost && !top.includes(lost)) top[3] = lost;
  return <>
    <button onClick={() => onOpen(null)} className="tz-qhead" title="All subagents"><span>Subagents</span><span className="tabular-nums">{run ? `${run} running` : bad ? `${list.length - bad} done, ${bad} failed` : `${list.length} done`}</span><ChevronRight size={13} strokeWidth={1.5} /></button>
    {top.map((s) => <div key={s.id} className="tz-qsub"><button onClick={() => onOpen(s.id)}><Face s={s} size={24} />
      <span className="min-w-0 flex-1"><span className="flex items-baseline gap-2"><span className="min-w-0 truncate text-ink">{s.title}</span><span className="ml-auto flex-none text-[11.5px] tabular-nums text-faint">{dur(secsOf(s, now))}</span></span>
        <span className="block truncate text-[12px] text-muted"><LineOf s={s} /></span></span></button>{s.status === "running" && <span className="tz-qstop"><StopButton s={s} onStop={onStop} /></span>}</div>)}
    {list.length > top.length && <button onClick={() => onOpen(null)} className="tz-qmore">{list.length - top.length} more</button>}
  </>;
}
/** Up to three avatars, the first on top, each cut out of the one under it. */
const Stack = ({ subs, size = 20 }: { subs: Sub[]; size?: number }) => <span className="tz-stack">{subs.slice(0, 3).map((s, i) => <Avatar key={s.id} s={s} size={size} z={3 - i} />)}</span>;

/** What one says in a line: its live step (the verb shimmering), the result's first line, or why it ended. `full`: the
 * step's path from the folder `cwd` (the tab's), else its file's name. */
export function LineOf({ s, full, cwd }: { s: Sub; full?: boolean; cwd?: string }) {
  if (s.status === "running") {
    const last = s.step?.[2];
    if (!last) return <span className="tz-live">Starting</span>;
    const [verb, ...rest] = (full ? rel(last, cwd) : short(last)).split(" ");
    return <><span className="tz-live">{verb}</span> {rest.join(" ")}</>;
  }
  const first = firstLine(s.first);
  if (s.status === "failed") return <><span className="text-bad">Failed:</span> {first || "it reported nothing"}</>;
  if (s.status === "stopped") return <>{s.by_you ? "Stopped by you" : first || "Stopped"}</>;
  return <>{first || "Done"}</>;
}
const timeOf = (s: Sub, now: number) => `${s.status === "failed" ? "after " : ""}${dur(secsOf(s, now))}`;

/** Stop, beside a row (never inside its button); "Stopping…" once sent, until claude says it ended or refused. */
const StopButton = ({ s, onStop }: { s: Sub; onStop: (id: string) => void }) => (
  <button onClick={() => onStop(s.id)} disabled={s.stopping} title={s.stopping ? "Asked to stop: waiting for claude" : "Stop this subagent: the conversation and the others go on"}
    className={`${quietButton} flex flex-none items-center gap-1.5 !px-2 !py-px text-[12px] disabled:!opacity-100 disabled:text-muted`}>
    {s.stopping ? <LoaderCircle size={11} strokeWidth={1.75} className="animate-spin text-live" /> : <Square size={9} strokeWidth={2} fill="currentColor" />}{s.stopping ? "Stopping…" : "Stop"}</button>
);

/** The pill over the box (S1 a): the latest batch's avatars (and any still running), how many run, the newest live step,
 * how many ended and how; a click opens the popover (S4 a). It stays until your next message goes. `onOpen` and `onAll`
 * absent: the tab cannot show now (a side chat holds the column), so the rows open nothing. */
export function SubPill({ subs, all, onOpen, onAll, onStop }: { subs: Sub[]; all: number; onOpen?: (id: string) => void; onAll?: () => void; onStop: (id: string) => void }) {
  const [pop, setPop] = useState(false);
  const box = useRef<HTMLDivElement>(null), button = useRef<HTMLButtonElement>(null), dialog = useRef<HTMLDivElement>(null);
  const list = ordered(subs), n = (st: Sub["status"]) => subs.filter((s) => s.status === st).length, run = n("running");
  const now = useNow(pop && run > 0), live = newest(subs);
  useEffect(() => {
    if (!pop) return;
    // the keyboard goes into it; Esc there (or on the pill) shuts it and comes back, an Esc anywhere else is not its
    dialog.current?.querySelector<HTMLElement>("button:not(:disabled)")?.focus({ preventScroll: true });
    const away = (e: MouseEvent) => { if (!box.current?.contains(e.target as Node)) setPop(false); };
    const key = (e: KeyboardEvent) => { if (e.key === "Escape" && box.current?.contains(document.activeElement)) { e.stopPropagation(); setPop(false); button.current?.focus(); } };
    window.addEventListener("mousedown", away, true); window.addEventListener("keydown", key, true);
    return () => { window.removeEventListener("mousedown", away, true); window.removeEventListener("keydown", key, true); };
  }, [pop]);
  const parts: ReactNode[] = [];
  if (run) parts.push(<span key="r" className="flex-none font-medium text-ink">{run} running</span>);
  if (live) parts.push(<span key="l" className="min-w-0 truncate">{short(live.step![2])}</span>);
  if (n("done")) parts.push(<span key="d" className={`flex-none ${run ? "" : "font-medium text-ink"}`}>{n("done")} done</span>);
  if (n("failed")) parts.push(<span key="f" className="flex-none text-bad">{n("failed")} failed</span>);
  if (n("stopped")) parts.push(<span key="s" className="flex-none">{n("stopped")} stopped</span>);
  return (
    <div ref={box} className="relative flex min-w-0 justify-center">
      <button ref={button} onClick={() => setPop(!pop)} aria-expanded={pop} aria-haspopup="dialog" title={live ? `${live.title}: ${short(live.step![2])}` : "Subagents since your last message"}
        className={`flex h-8 min-w-0 max-w-full items-center gap-[9px] rounded-full border bg-card pl-[7px] pr-2.5 text-[12.5px] tabular-nums text-muted [--ring:var(--card)] hover:border-faint ${pop ? "border-faint" : "border-line-strong"}`}>
        <Stack subs={list} />
        {parts.map((p, i) => <span key={i} className={`flex items-center gap-[9px] ${i && i === 1 && live ? "min-w-0" : "flex-none"}`}>{i > 0 && <span aria-hidden="true" className="h-[0.85em] w-px flex-none bg-line-strong" />}{p}</span>)}
        <ChevronUp size={13} strokeWidth={1.5} className="-ml-0.5 flex-none text-faint" />
      </button>
      {pop && (
        <div ref={dialog} role="dialog" aria-label="Subagents since your last message" className="tz-pop absolute bottom-[calc(100%+8px)] left-1/2 z-40 w-[420px] max-w-[calc(100vw-40px)] -translate-x-1/2 overflow-hidden rounded-xl border border-line-strong [--ring:var(--pop)]">
          <div className="px-3.5 pb-1.5 pt-2.5 text-[11.5px] font-medium text-faint">Since your last message</div>
          <div className="max-h-[330px] overflow-y-auto px-1 pb-1">
            {list.map((s) => {
              const body = <>
                <Avatar s={s} />
                <span className="min-w-0 flex-1">
                  <span className="flex items-baseline gap-2"><span className="min-w-0 truncate text-[13px] text-ink">{s.title}</span><span className="ml-auto flex-none whitespace-nowrap text-[12px] tabular-nums text-faint">{timeOf(s, now)}</span></span>
                  <span className="block truncate text-[12px] text-muted"><LineOf s={s} /></span>
                </span>
                {s.status !== "running" && onOpen && <ChevronRight size={13} strokeWidth={1.5} className="flex-none text-faint" />}
              </>;
              // the row opens it, its Stop beside the row's button, never inside it
              return (
                <div key={s.id} className="flex items-center rounded-lg hover:bg-hover hover:[--ring:var(--hover)]">
                  {onOpen ? <button onClick={() => { setPop(false); onOpen(s.id); }} title="Open it in the Subagents tab"
                    className="flex min-w-0 flex-1 items-center gap-2.5 rounded-lg px-2.5 py-[7px] text-left outline-offset-[-2px]">{body}</button>
                    : <div className="flex min-w-0 flex-1 items-center gap-2.5 px-2.5 py-[7px]">{body}</div>}
                  {s.status === "running" && <span className="pr-2.5"><StopButton s={s} onStop={onStop} /></span>}
                </div>
              );
            })}
          </div>
          {onAll && <button onClick={() => { setPop(false); onAll(); }} className="flex h-[38px] w-full items-center gap-2 border-t border-line-soft px-3.5 text-left text-[12.5px] text-ink hover:bg-hover">
            <Bot size={14} strokeWidth={1.5} className="text-faint" />All subagents<span className="ml-auto tabular-nums text-faint">{all}</span><ChevronRight size={13} strokeWidth={1.5} className="text-faint" /></button>}
        </div>
      )}
    </div>
  );
}

/** The Subagents tab (C): every subagent of the conversation, running first then ended, the newest first; a click opens its
 * detail here (Back returns to the list), whole from the core (`full`, asked with `onRead` as it changes). Ended ones never
 * go. `focus`: it was opened by a click just now (the keyboard goes to its Back), not by coming back to the conversation. */
export function SubsTab({ subs, full, open, onOpen, onRead, onStop, onTranscript, plan, cwd, focus }: { subs: Sub[]; full: Record<string, SubFull>; open: string | null;
  onOpen: (id: string | null) => void; onRead: (id: string, from: number) => void; onStop: (id: string) => void; onTranscript: (s: Sub) => void;
  /** the conversation runs on the Claude plan (its turns say so) */ plan?: boolean; cwd?: string; focus?: boolean }) {
  const now = useNow(subs.some((s) => s.status === "running"));
  const shown = open ? subs.find((s) => s.id === open) : undefined;
  // back from one's detail: the list where it was scrolled to, the keyboard on that one's row (it fell to the page, and
  // the next Tab began at the top of the window)
  const list_ = useRef<HTMLDivElement>(null), from = useRef<{ id: string; top?: number } | null>(null), [back, setBack] = useState(0);
  const scroller = (el: Element | null | undefined) => el?.closest<HTMLElement>(".overflow-y-auto");
  const go = (id: string) => { from.current = { id, top: scroller(list_.current)?.scrollTop ?? 0 }; onOpen(id); };
  useLayoutEffect(() => {
    const was = from.current, el = list_.current;
    if (!back || !was || !el) return;
    const s = scroller(el), known = was.top != null;
    if (s && known) s.scrollTop = was.top!;
    // (one opened from the pill or a reply: its row is brought into view)
    el.querySelector<HTMLElement>(`[data-sub="${CSS.escape(was.id)}"]`)?.focus({ preventScroll: known });
  }, [back]);
  if (shown) return <Detail key={shown.id} s={shown} f={full[shown.id]} now={now} onBack={() => { if (from.current?.id !== shown.id) from.current = { id: shown.id }; onOpen(null); setBack((n) => n + 1); }} onRead={onRead} onStop={onStop} onTranscript={onTranscript} plan={plan} cwd={cwd} focus={focus} />;
  const list = ordered(subs), run = list.filter((s) => s.status === "running"), ended = list.filter((s) => s.status !== "running");
  if (!list.length) return <p className="px-2 pt-1 text-[12.5px] text-muted">No subagents in this conversation yet.</p>;
  const group = (name: string, l: Sub[], first: boolean) => l.length > 0 && <>
    <div className={`flex justify-between px-2 pb-1.5 text-[12px] font-medium tabular-nums ${name === "Running" ? "text-live-ink" : "text-muted"} ${first ? "pt-0.5" : "mt-3 border-t border-line pt-3"}`}><span>{name}</span><span>{l.length}</span></div>
    {l.map((s) => <Row key={s.id} s={s} now={now} cwd={cwd} onOpen={() => go(s.id)} onStop={onStop} />)}
  </>;
  return <div ref={list_} className="flex flex-col pb-4">{group("Running", run, true)}{group("Ended", ended, !run.length)}</div>;
}

/** A row of the tab: one button for the whole row (its detail), its Stop beside it at the top right, never inside it. */
function Row({ s, now, cwd, onOpen, onStop }: { s: Sub; now: number; cwd?: string; onOpen: () => void; onStop: (id: string) => void }) {
  const meta = [s.type || "subagent", modelLabel(s.model), dur(secsOf(s, now)), s.tokens ? `${tok(s.tokens)} tokens` : "", `${s.tools} tool${s.tools === 1 ? "" : "s"}`].filter(Boolean);
  const run = s.status === "running";
  return (
    <div className="relative rounded-lg hover:bg-hover hover:[--ring:var(--hover)]">
      <button data-sub={s.id} onClick={onOpen} title="See its steps and result" className="flex w-full items-start gap-2.5 rounded-lg p-2 text-left outline-offset-[-2px]">
      <span className="mt-px flex"><Avatar s={s} /></span>
      <span className="min-w-0 flex-1">
        {/* (room on the first line for Stop, which lies over the row's right end) */}
        <span className={`flex min-h-[22px] items-center gap-2 ${run ? (s.stopping ? "pr-[92px]" : "pr-[62px]") : ""}`}><span title={s.title} className={`min-w-0 [overflow-wrap:anywhere] ${run ? "line-clamp-2 font-medium text-ink" : "truncate text-ink-2"}`}>{s.title}</span>
          {!run && <span className="ml-auto flex-none text-[12px] tabular-nums text-faint">{age(Math.floor((s.ended_at ?? s.started_at) / 1000), now / 1000)}</span>}</span>
        <span className={`mt-px block text-[12.5px] leading-[1.45] text-muted ${run ? "truncate" : "line-clamp-2"}`}><LineOf s={s} full cwd={cwd} /></span>
        {/* its type, time, tokens and tools; on a narrow panel they wrap, each hairline going with the word after it */}
        <span className="mt-[3px] block overflow-hidden"><span className="-ml-[13px] flex flex-wrap items-center text-[11.5px] tabular-nums text-faint">
          {meta.map((m) => <span key={m} className="whitespace-nowrap"><span aria-hidden="true" className="mx-1.5 inline-block h-[0.85em] w-px translate-y-[0.1em] bg-line-strong" />{m}</span>)}</span></span>
      </span>
      </button>
      {run && <span className="absolute right-2 top-2"><StopButton s={s} onStop={onStop} /></span>}
    </div>
  );
}

/** A tool's icon in the trail. */
const ICON: Record<string, typeof FileText> = { Read: FileText, Grep: Search, Glob: FolderSearch, Bash: SquareTerminal, Edit: Pencil, MultiEdit: Pencil, Write: Pencil, NotebookEdit: Pencil, WebFetch: Globe, WebSearch: Globe };
const PAST: Record<string, string> = { Reading: "Read", Searching: "Searched", Listing: "Listed", Editing: "Edited", Writing: "Wrote", Fetching: "Fetched", Running: "Ran" };
/** A group of one tool's steps said whole (S3 b): "Read 4 files", "Ran 3 commands". */
const NOUN: Record<string, [string, string, string]> = { Read: ["Read", "file", "files"], Grep: ["Searched", "time", "times"], Glob: ["Listed", "folder", "folders"], Bash: ["Ran", "command", "commands"],
  Edit: ["Edited", "file", "files"], MultiEdit: ["Edited", "file", "files"], Write: ["Wrote", "file", "files"], WebFetch: ["Fetched", "page", "pages"], WebSearch: ["Searched the web", "time", "times"] };
/** One step's words: the verb in the past once done ("Reading x" is "Read x"; a command's description alone), the path as
 * a path label (its folder faint, its name whole). */
function Words({ said, live, cwd }: { said: string; live?: boolean; cwd?: string }) {
  const [verb, ...rest] = said.split(" "), what = rest.join(" ");
  const obj = pathy(what) ? <PathLabel path={what} cwd={cwd} className="text-[11.5px]" /> : <span className="min-w-0 truncate">{what}</span>;
  if (live) return <><span className="tz-live flex-none">{verb}</span>{obj}</>;
  if (verb === "Running") return <span className="min-w-0 truncate">{what}</span>;
  return <><span className="flex-none">{PAST[verb] ?? verb}</span>{obj}</>;
}

/** Its trail grouped by tool (S3 b): consecutive steps of one tool as one row with their names under it, the order kept; a
 * running one's newest step last, live. Each with its time from the start. */
export function Trail({ steps, running, cwd }: { steps: Step[]; running: boolean; cwd?: string }) {
  const done = running ? steps.slice(0, -1) : steps, live = running ? steps[steps.length - 1] : undefined;
  const groups: { tool: string; items: Step[] }[] = [];
  for (const st of done) { const g = groups[groups.length - 1]; if (g && g.tool === st[1]) g.items.push(st); else groups.push({ tool: st[1], items: [st] }); }
  const icon = (tool: string, cls = "text-faint") => { const I = ICON[tool] ?? Check; return <I size={14} strokeWidth={1.5} className={`mt-[2.5px] flex-none ${cls}`} />; };
  const name = (tool: string, d: string) => { const w = d.split(" ").slice(1).join(" "); return tool === "Bash" ? d.replace(/^Running /, "") : pathy(w) ? base(w) : w; };
  return (
    <div className="flex flex-col gap-px">
      {groups.map((g, i) => {
        const [t0, tool, d] = g.items[0];
        const [verb, one, many] = NOUN[g.tool] ?? [g.tool, "step", "steps"];
        return (
          <div key={i} className="flex min-w-0 items-start gap-2 py-0.5 text-[12.5px] text-muted">
            {icon(tool)}
            {g.items.length === 1 ? <span title={rel(d, cwd)} className="flex min-w-0 flex-1 items-baseline gap-1 overflow-hidden whitespace-nowrap"><Words said={d} cwd={cwd} /></span>
              : <span className="min-w-0 flex-1">{verb} {g.items.length} {g.items.length === 1 ? one : many}
                <span className={`block break-words text-faint [overflow-wrap:anywhere] ${g.tool === "Bash" ? "text-[12px] leading-[1.5]" : "font-mono text-[11.5px] leading-[1.55]"}`}>{g.items.map(([, t, x]) => name(t, x)).join(", ")}</span></span>}
            <span className="mt-px flex-none text-[12px] tabular-nums text-faint">{clockOf(t0)}</span>
          </div>
        );
      })}
      {live && (
        <div className="flex min-w-0 items-start gap-2 py-0.5 text-[12.5px] text-muted">
          <LoaderCircle size={14} strokeWidth={1.75} className="mt-[2.5px] flex-none animate-spin text-live" />
          <span title={rel(live[2], cwd)} className="flex min-w-0 flex-1 items-baseline gap-1 overflow-hidden whitespace-nowrap"><Words said={live[2]} live cwd={cwd} /></span>
          <span className="mt-px flex-none text-[12px] tabular-nums text-faint">{clockOf(live[0])}</span>
        </div>
      )}
    </div>
  );
}

/** "read 4 files, ran 7 commands, searched": the trail in words, as a reply's fold says its steps. */
function stepsSaid(steps: Step[]) {
  const n = (t: string[]) => steps.filter((x) => t.includes(x[1])).length, plural = (k: number, one: string) => `${k} ${one}${k === 1 ? "" : "s"}`;
  const read = n(["Read"]), ran = n(["Bash"]), edits = n(["Edit", "MultiEdit", "Write", "NotebookEdit"]), found = n(["Grep", "Glob"]);
  return [read && `read ${plural(read, "file")}`, edits && `edited ${plural(edits, "file")}`, ran && `ran ${plural(ran, "command")}`, found && (found === 1 ? "searched" : `searched ${found} times`)].filter(Boolean).join(", ");
}

/** One subagent's detail in the tab (D): title, type and model; its prompt (two lines, a click shows it whole); while it runs
 * its live trail and Stop, once ended "Worked …" folding the trail, then its result as markdown; its receipt line (an
 * estimate from its transcript at list prices, in muted), which unfolds to a slip; Open full transcript (the sheet beside
 * the conversation). */
function Detail({ s, f, now, onBack, onRead, onStop, onTranscript, plan, cwd, focus }: { s: Sub; f?: SubFull; now: number; onBack: () => void; onRead: (id: string, from: number) => void;
  onStop: (id: string) => void; onTranscript: (s: Sub) => void; plan?: boolean; cwd?: string; focus?: boolean }) {
  const [whole, setWhole] = useState(false), [open, setOpen] = useState(false), [slip, setSlip] = useState(false);
  const run = s.status === "running", secs = secsOf(s, now), when = s.ended_at ? age(Math.floor(s.ended_at / 1000), now / 1000) : "";
  const ago = when === "now" ? "just now" : when && /\d[mhd]$/.test(when) ? `${when} ago` : when;
  const back = useRef<HTMLButtonElement>(null);
  // (its top, though the list was scrolled down to its row)
  useLayoutEffect(() => { const s = back.current?.closest(".overflow-y-auto"); if (s) s.scrollTop = 0; if (focus) back.current?.focus({ preventScroll: true }); }, []);
  // whole from the core as it changes: a new step, its end (its transcript is read once more then), its first sight
  const have = f?.steps.length ?? 0;
  useEffect(() => { onRead(s.id, have); }, [s.id, s.steps_n, s.status]);
  const steps = f?.steps ?? [], prompt = f?.prompt ?? "", result = f?.result ?? "";
  const stat = run ? <><span className="tz-shimmer font-medium">Working</span><span className="tabular-nums">{dur(secs)}</span>{s.tokens > 0 && <span className="text-faint">{tok(s.tokens)} tokens</span>}</>
    : s.status === "done" ? <><Check size={14} strokeWidth={1.75} className="text-ok" /><span>Done in {dur(secs)}</span>{ago && <span className="whitespace-nowrap text-faint">{ago}</span>}</>
    : s.status === "failed" ? <><X size={14} strokeWidth={1.75} className="text-bad" /><span className="text-bad">Failed after {dur(secs)}</span>{ago && <span className="whitespace-nowrap text-faint">{ago}</span>}</>
    : <><Square size={9} strokeWidth={2} fill="currentColor" className="mx-0.5 text-faint" /><span>{s.by_you ? "Stopped by you" : "Stopped"} after {dur(secs)}</span></>;
  const u = s.usage, cost = u?.cost ?? null;
  return (
    <div className="flex flex-col pb-4">
      <div className="mb-3 flex min-h-[26px] items-center gap-2">
        <button ref={back} onClick={onBack} className="-ml-1 inline-flex h-[26px] items-center gap-1 rounded-md pl-1 pr-2 text-[12.5px] text-muted hover:bg-hover hover:text-ink"><ChevronLeft size={14} strokeWidth={1.5} />Subagents</button>
        <span className="flex-1" />
        {run && <StopButton s={s} onStop={onStop} />}
      </div>
      <div className="flex items-start gap-3">
        <Avatar s={s} size={32} />
        <div className="min-w-0">
          <h3 className="text-[15px] font-semibold leading-[1.35] tracking-[-0.005em] text-ink">{s.title}</h3>
          <div className="mt-0.5 flex flex-wrap items-center text-[12px] text-faint">{s.type || "subagent"}{s.model && <><Sep />{modelLabel(s.model)}</>}</div>
        </div>
      </div>
      <div className="mb-3.5 mt-3 flex flex-wrap items-center gap-[7px] text-[12.5px] tabular-nums text-ink-2">{stat}</div>
      {prompt && <div className="border-t border-line pb-3 pt-2.5">
        <button onClick={() => setWhole(!whole)} aria-expanded={whole} className="mb-1.5 flex min-h-5 items-center gap-1.5 text-[11.5px] font-medium text-faint hover:text-ink">
          <ChevronRight size={12} strokeWidth={1.5} className={`transition-transform duration-150 ${whole ? "rotate-90" : ""}`} />Prompt</button>
        <div onClick={() => { if (!window.getSelection()?.toString()) setWhole(!whole); }} className="cursor-default select-text whitespace-pre-wrap rounded-lg bg-field px-[11px] py-2 text-[12.5px] leading-[1.5] text-ink"><span className={whole ? "" : "line-clamp-2"}>{prompt}</span></div>
      </div>}
      <div className="border-t border-line pb-3 pt-2.5">
        {run ? <>
          <div className="mb-1.5 flex min-h-5 items-center text-[11.5px] font-medium text-faint">Steps<span className="ml-auto font-normal tabular-nums">{s.tools} tool{s.tools === 1 ? "" : "s"} so far</span></div>
          {steps.length ? <Trail steps={steps} running cwd={cwd} /> : <p className="text-[12.5px] text-muted"><span className="tz-live">{s.steps_n ? "Reading its steps" : "Starting"}</span></p>}
        </> : <>
          <button onClick={() => setOpen(!open)} aria-expanded={open} disabled={!steps.length} className="-ml-1.5 inline-flex max-w-full items-center gap-1.5 overflow-hidden whitespace-nowrap rounded-md px-1.5 py-0.5 text-[12.5px] text-muted hover:bg-hover hover:text-ink disabled:hover:bg-transparent">
            <ChevronRight size={13} strokeWidth={1.5} className={`flex-none transition-transform duration-150 ${open ? "rotate-90" : ""}`} /><span className="flex-none">Worked {dur(secs)}</span>
            {stepsSaid(steps) && <span className="flex min-w-0 items-center truncate text-faint"><Sep />{stepsSaid(steps)}</span>}</button>
          {open && <div className="ml-[5px] mt-1.5 border-l border-line pl-3"><Trail steps={steps} running={false} cwd={cwd} /></div>}
        </>}
      </div>
      {!run && <div className="border-t border-line pb-3 pt-2.5">
        <div className="mb-1.5 text-[11.5px] font-medium text-faint">Result</div>
        {s.status === "done" && result ? <div className="prose-answer select-text !text-[14.5px] !leading-[1.6] text-ink"><Markdown text={result} /></div>
          : <div className={`flex items-start gap-2 text-[13px] leading-[1.5] ${s.status === "failed" ? "text-ink" : "text-muted"}`}>
            {s.status === "failed" && <X size={14} strokeWidth={1.75} className="mt-0.5 flex-none text-bad" />}
            <span className="select-text">{result ? firstLine(result) === result.trim() ? result : <Markdown text={result} /> : !f ? firstLine(s.first) || "…" : s.status === "stopped" ? s.by_you ? "None: you stopped it before it reported." : "None: it stopped before it reported." : "It reported nothing."}</span></div>}
      </div>}
      {u && <div className="text-[12px] tabular-nums text-faint">
        <button onClick={() => setSlip(!slip)} aria-expanded={slip} title="Counted from its transcript at list prices: an estimate"
          className="-ml-1.5 inline-flex max-w-[calc(100%+6px)] items-center overflow-hidden whitespace-nowrap rounded-md px-1.5 py-0.5 hover:bg-hover hover:text-ink-2">
          <ChevronRight size={12} strokeWidth={1.5} className={`mr-1.5 flex-none transition-transform duration-150 ${slip ? "rotate-90" : ""}`} />
          {/* a narrow panel drops the cache's share first, then the time, then the output (the line never wraps) */}
          <span className="font-medium text-muted">{priceSaid(cost, true)}</span>{run && <>&nbsp;so far</>}<Sep />{tok(u.in)} in<span className="ml-1 hidden @[450px]:inline">({pctText(u.in ? pct1(u.cached, u.in) : 0)}% cached)</span>
          <span className="hidden @[280px]:contents"><Sep />{tok(u.out)} out</span><span className="hidden @[360px]:contents"><Sep />{dur(secs)}</span></button>
        {slip && <div className="pt-2"><Slip title={s.title} right={s.model ? modelLabel(s.model) : undefined}>
          <div className="mt-1.5"><Sum what="Calls"><span className="text-muted">{u.calls}</span></Sum>
            <Sum what="In"><span className="text-muted">{tok(u.in)}</span> <span className="text-faint">{pctText(u.in ? pct1(u.cached, u.in) : 0)}% cached</span></Sum>
            <Sum what="Out"><span className="text-muted">{tok(u.out)}</span></Sum><Sum what="Tools">{s.tools}</Sum><Sum what="Time">{dur(secs)}</Sum></div>
          <Rule />
          <Sum what={`${run ? "So far" : "Total"} at API prices`} strong><span className="whitespace-nowrap text-muted">{priceSaid(cost, true)}</span></Sum>
          {plan && <Sum what="On your Claude plan" quiet>not billed</Sum>}
          <div className="pt-px text-[11.5px] text-faint">From its transcript, at list prices.</div>
        </Slip></div>}
      </div>}
      <div className="mt-3 flex"><button onClick={() => onTranscript(s)} title="Its whole conversation beside this one: reasoning, every call and result"
        className={`${quietButton} flex items-center gap-1.5`}><ScrollText size={14} strokeWidth={1.5} className="text-muted" />Open full transcript</button></div>
    </div>
  );
}

/** Its row in the transcript (E): avatar, title, live step or the result's first line, time, Watch or Open (none where the
 * tab cannot show: a side chat holds the column, or this is a side chat's or a subagent's own transcript). */
function SubRow({ s, card }: { s: Sub; card?: boolean }) {
  const now = useNow(s.status === "running"), run = s.status === "running", onSub = useContext(SubOpen);
  return (
    <div className={`flex min-w-0 items-center gap-2 whitespace-nowrap text-[12.5px] text-muted ${card ? "h-10 pl-3 pr-2 [&+&]:border-t [&+&]:border-line-soft" : "min-h-6"}`}>
      <Avatar s={s} size={16} />
      <span title={s.title} className="max-w-[45%] flex-none truncate text-ink">{s.title}</span>
      <span aria-hidden="true" className="h-[0.85em] w-px flex-none bg-line-strong" />
      <span className="min-w-0 truncate"><LineOf s={s} /></span>
      <span className={`flex-none text-[12px] tabular-nums text-faint ${card ? "ml-auto pl-2" : ""}`}>{timeOf(s, now)}</span>
      {onSub && <button onClick={() => onSub(s.id)} title={run ? "See what it is doing: its steps so far" : "See what it did and its result"}
        className="flex-none rounded px-1.5 py-px text-[12px] text-accent-ink hover:bg-hover">{run ? "Watch" : "Open"}</button>}
    </div>
  );
}

/** An Agent call in a reply's steps: a foreground subagent's row, or a background one's quiet "Started … in the background"
 * (its live row is the card under the answer, so it shows once). */
export function SubStep({ t }: { t: ToolStep }) {
  const s = t.sub!;
  if (!s.background) return <SubRow s={s} />;
  return (
    <div className="flex min-h-[22px] items-center gap-2 py-0.5 text-[12.5px] text-muted">
      <Check size={14} strokeWidth={1.5} className="flex-none text-ok" /><span className="flex-none">Started</span>
      <span className="min-w-0 truncate text-ink-2">{s.title}</span><span className="flex-none">in the background</span>
      <span className="flex-none text-[12px] tabular-nums text-faint">{dur(t.secs)}</span>
    </div>
  );
}

/** The background subagents a reply started, in a hairline card under its answer (E): each turns into its done row. */
export function SubCard({ message: m }: { message: Message }) {
  if (m.role !== "agent" || !m.subs?.length) return null;
  return <div className="my-3 rounded-lg border border-line bg-card [--ring:var(--card)]">{m.subs.map((s) => <SubRow key={s.id} s={s} card />)}</div>;
}

const parts = { SubPill, SubsTab, SubStep, SubCard, SubFloat };
/** One of the parts by its name (`lib/subs.ts` SubPart: one lazy component for all). */
export function Part<K extends keyof typeof parts>({ part, ...props }: { part: K } & ComponentProps<(typeof parts)[K]>) {
  const C = parts[part] as ComponentType<object>;
  return <C {...props} />;
}

/** A check: `npx tsx -e 'import("./src/components/Subagents.tsx").then(m => m.demo())'` (the sweep's v15 block runs it). */
export async function demo() {
  const { renderToStaticMarkup: html } = await import("react-dom/server");
  const must = (ok: unknown, what: string) => { if (!ok) throw new Error(`subagents: ${what}`); };
  const sub = (o: Partial<Sub>): Sub => ({ id: "a", calls: ["t1"], title: "Map the upload flow", type: "Explore", background: false, status: "running", by_you: false, started_at: 1_000_000,
    ended_at: null, secs: null, block: 1, ended_block: null, step: null, steps_n: 0, tokens: 0, tools: 0, first: "", model: null, usage: null, ...o });
  must(firstLine("## Summary\n\n**Passed 5 of 5 runs** after one `rerun`.") === "Summary" && firstLine("\n- **Four tests** cover [uploads](x).") === "Four tests cover uploads.", "the first line");
  must(short("Reading tests/e2e/upload.e2e.ts") === "Reading upload.e2e.ts" && short("Running Start the dev server") === "Running Start the dev server", "a step said short");
  // claude names most files whole: the pill says the file's name, the tab the path from the folder (~ outside it)
  must(short("Reading /Users/x/app/src/upload/retry.ts") === "Reading retry.ts", `an absolute path said short: ${short("Reading /Users/x/app/src/upload/retry.ts")}`);
  must(rel("Reading /Users/x/app/src/a.ts", "/Users/x/app") === "Reading src/a.ts" && rel("Reading /Users/x/other/b.ts", "/Users/x/app") === "Reading ~/other/b.ts"
    && rel("Searching for upload in tests", "/Users/x/app") === "Searching for upload in tests", `a path from the folder: ${rel("Reading /Users/x/other/b.ts", "/Users/x/app")}`);
  must(clockOf(122) === "2:02" && clockOf(3) === "0:03", "a step's time");
  // its time: its own count once ended, the clock while it runs (never less than its last count)
  must(secsOf(sub({ secs: 30 }), 1_010_000) === 30 && secsOf(sub({ secs: 5 }), 1_010_000) === 10 && secsOf(sub({ status: "done", secs: 72 })) === 72, "its time");
  // running first, the newest first; the pill's live step is the newest step among the running ones
  const a = sub({ id: "a", started_at: 1, step: [50, "Read", "Reading a.ts"], steps_n: 1 }), b = sub({ id: "b", started_at: 2, step: [10, "Grep", "Searching for x"], steps_n: 1 }), c = sub({ id: "c", status: "done", started_at: 9 });
  must(ordered([c, a, b]).map((s) => s.id).join() === "b,a,c", "the order");
  must(newest([a, b, c])?.id === "a", "the newest live step");
  // S3 b: consecutive steps of one tool are one row with the names under it, in order; the live step last, live; absolute
  // paths from the folder
  const t = html(<Trail running cwd="/Users/x/app" steps={[[3, "Read", "Reading /Users/x/app/package.json"], [6, "Read", "Reading /Users/x/app/src/playwright.config.ts"], [11, "Bash", "Running Start the dev server"],
    [19, "Bash", "Running Wait for it"], [92, "Read", "Reading /Users/x/app/test-results/trace.txt"], [101, "Grep", "Searching for EADDRINUSE"]]} />);
  const text = t.replace(/<[^>]+>/g, "|").replace(/\|+/g, "|");
  must(text.includes("|Read 2 files|package.json, playwright.config.ts|0:03|") && text.includes("|Ran 2 commands|Start the dev server, Wait for it|0:11|"), `the groups: ${text}`);
  must(text.includes("|Read|test-results/|trace.txt|1:32|") && /tz-live[^>]*>Searching</.test(t) && t.indexOf("Searching") > t.indexOf("trace.txt"), `the live step: ${text}`);
  // the avatar: a figure of its own, the same wherever it stands, whichever was drawn first; on the sheet the mark, writing
  // while it runs; a badge once it failed or was stopped; its words in the label (no colour alone)
  meetSubs([b, a]);
  const face = (s: Sub) => html(<Avatar s={s} />).match(/tz-face f\d/)?.[0], before = [b, a].map(face).join();
  must(before === "tz-face f1,tz-face f0" && [a, b].map(face).reverse().join() === before && !html(<Avatar s={a} />).includes("tz-av-badge"), `a figure of its own: ${before}`);
  const real = Object.getOwnPropertyDescriptor(globalThis, "localStorage");
  Object.defineProperty(globalThis, "localStorage", { configurable: true, value: { getItem: () => "sheet" } });
  const mark = html(<Avatar s={a} />); real ? Object.defineProperty(globalThis, "localStorage", real) : delete (globalThis as { localStorage?: unknown }).localStorage;
  must(mark.includes("tz-mark-write") && !mark.includes("tz-av-badge") && !mark.includes("tz-face"), "a running avatar on the sheet");
  must(html(<Avatar s={sub({ status: "failed" })} />).includes("tz-av-badge failed") && html(<Avatar s={sub({ status: "stopped", by_you: true })} />).includes("stopped by you"), "an ended avatar");
  // a line: failed says so in the result colour; stopped by you; done its result's first line; the tab's paths from the folder
  const line = (s: Sub, cwd?: string) => html(<LineOf s={s} full={!!cwd} cwd={cwd} />).replace(/<[^>]+>/g, "");
  must(line(sub({ status: "failed", first: "The API was overloaded." })) === "Failed: The API was overloaded." && line(sub({ status: "stopped", by_you: true })) === "Stopped by you"
    && line(sub({ status: "done", first: "**Passed** 5 of 5." })) === "Passed 5 of 5." && line(a) === "Reading a.ts", "a line");
  must(line(sub({ step: [1, "Read", "Reading /Users/x/app/src/a.ts"] }), "/Users/x/app") === "Reading src/a.ts", "the tab's line from the folder");
  // no middle dots anywhere it says something; a row's Stop beside its button (a key on Stop is Stop's, never the row's),
  // "Stopping…" and no second Stop once sent
  const none = () => {};
  const tab = html(<SubsTab subs={[a, b, c]} full={{}} open={null} onOpen={none} onRead={none} onStop={none} onTranscript={none} />);
  must(!tab.includes("·") && tab.includes(">Running<") && tab.includes(">Ended<"), "the tab's groups");
  const rows = tab.split(/(?=<div class="relative rounded-lg)/).slice(1);
  must(rows.length === 3 && rows.every((r) => !/<button[^>]*>(?:(?!<\/button>).)*<button/.test(r)), "a button inside a row's button");
  must(rows[0].includes(">Stop</button>") && rows[2].indexOf(">Stop<") < 0, "Stop on the running rows alone");
  const stopping = html(<SubsTab subs={[sub({ stopping: true })]} full={{}} open={null} onOpen={none} onRead={none} onStop={none} onTranscript={none} />);
  must(/<button[^>]*disabled[^>]*>.*Stopping…<\/button>/.test(stopping) && !stopping.includes(">Stop</button>"), "Stopping…");
  console.log("subagents ok");
}
