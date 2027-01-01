import { ArrowDown, Check, ChevronRight, CircleAlert, CornerDownRight, FileText, GitFork, Info, LoaderCircle, MessageCircle, Minus, Pencil, RotateCcw, Square, SquareMousePointer, SquareTerminal, X } from "lucide-react";
import { createContext, memo, useContext, useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { Slot } from "../lib/slots";
import { CopyWords, useCopy } from "./Copied";
import { sameRun, workSummary } from "../lib/worked";
import { errorSaid, foldWorks, readableError, short } from "../lib/fromView";
import { FindBar } from "./FindBar";
import { Printed } from "./Printed";
import { answerPics, PicturesCtx, useNear, Viewer, type Pic } from "./Pictures";
import { Sounds } from "./Sounds";
import { elsewhere, SOUND } from "../lib/elsewhere";
import { MarkdownPeekCtx } from "../lib/markdown";
import { FarPagesCtx, OpenPage, PAGE } from "../lib/farpages";
import { pickedOf } from "../lib/onpage";
import { attachments, besidePrice, generated, IMAGE_FILE, notesOf, pctText, tenths, unDot, usd, usdExact, type Change, type Checked, type Message, type Need, type ToolStep } from "../lib/types";
import { AnswerSlip, asideOf, dur, nearOf, onPlanToo, ownOf, priceSaid, refless, tok } from "./Receipt";
import { Parts, Sep, WrapParts } from "./Sep";
import { exactly, goesOnAt } from "../lib/health";
import { hours24 } from "../lib/clock";
import { timeName } from "../lib/usage";
import { listed } from "../lib/steps";
import { plainButton, quietButton } from "./Controls";
import { MadeCard } from "./Made";
import { Mark } from "./Mark";
import { Tokens } from "./Stats";
import type { Live } from "../lib/live";
import type { ModelChoice, View } from "../lib/tazuna";
import { ask, ChatsCtx, mayName, Named } from "../lib/chats";
import { useFollow } from "../lib/follow";
import { leaves } from "../lib/glide";

function inlineCode(text: string) {
  return text.split(/(`[^`]+`)/).map((part, i) => part.startsWith("`") ? <code key={i}>{part.slice(1, -1)}</code> : mayName(part) ? <Named key={i} text={part} /> : part);
}

// one "thinking" from send to the first output (no "starting", then "waiting", then "thinking")
// "Compacting": the view's `compacting` (App passes it as the activity, and its start as `since`): a summary call, Claude's
// or the own loop's, by /compact or by itself; no output streams while it runs (a minute on a 900k context)
const doing: Record<string, string> = { Starting: "thinking", Waiting: "thinking", Thinking: "thinking", Writing: "writing", Tool: "working", Verifying: "running the checks", Compacting: "compacting the conversation" };

type Props = {
  messages: Message[]; busy?: boolean; activity?: string;
  /** the conversation, by the id its place in it is kept under (lib/follow.ts); none: opened at its end */
  place?: string;
  /** your Stop or Send now went and the reply has not ended yet: Send now says "Stopping…" */
  stopping?: boolean;
  /** the reply running waits for your answer (an approval): its fold says so */
  asking?: boolean;
  /** when the reply running began (ms), for its time */
  since?: number;
  /** the running reply's output tokens so far, said on its Working row when there are any (its finished calls'), and the
   * call in flight, whose estimate counts with them (Live stats) */
  out?: number; live?: Live | null;
  onSendToAgent?: (text: string) => void;
  onDiff?: (turn: number, path: string) => void; onUndo?: (turn: number) => void; onReview?: (turn: number) => void;
  /** takes the newest undo back (its card's Redo, while nothing was sent since) */
  onRedo?: (turn: number) => void;
  /** "edit from here" on one of your messages */
  onEdit?: (edit: { cp: number; block: number }, text: string) => void;
  /** "fork from here": non-destructive sibling conversation from this checkpoint (review 24, S2) */
  onFork?: (edit: { cp: number; block: number }) => void;
  /** edit or remove one queued message without stopping the running reply (review 24, S2) */
  onEditHeld?: (text: string) => void;
  onRemoveHeld?: (text: string) => void;
  /** the checkpoint being edited: that message and everything after it fade */
  editFrom?: number;
  /** follows the rail's "tazuna-jump" (not the side chat's transcript) */
  jumps?: boolean;
  /** the conversation's first message comes on screen, or leaves it */
  onTop?: (seen: boolean) => void;
  /** runs the last failed turn again, without a second message (core C11) */
  onRetry?: () => void;
  /** a message waiting behind the reply: stop the reply and send this one now */
  onSendNow?: (text: string) => void;
  /** the message whose Retry works: the last reply (set by Transcript) */
  lastReply?: number;
  /** the last chat answer with a receipt, which keeps its line in a plain chat (set by Transcript) */
  lastChatReceipt?: number;
  /** your message a reply answers, by the reply's place: its receipt's picture can show it (set by Transcript) */
  askedOf?: (reply: number) => string | undefined;
  /** an image file an answer names, as a data URL (it fails for a file that is not there) */
  onImage?: (path: string) => Promise<string>;
  /** Stop, and Stop with the model picker after it: the actions of a call being tried again */
  onStop?: () => void; onChangeModel?: () => void;
  /** the model picker alone (a stopped reply's "Change model": a Stop sent then reached the Retry after it) */
  onChooseModel?: () => void;
  /** a free model that keeps being refused: another that runs now (`elsewhere`: on another provider), and going on with it
   * (`steps`: the reply had done some, which are kept) */
  otherFree?: (elsewhere: boolean, model?: string) => ModelChoice | null; onOtherFree?: (c: ModelChoice, steps: boolean) => void;
  /** Settings → Providers, on this one's row */
  onProviders?: (name?: string) => void;
  /** the provider holds the call open with no output yet (the view's `waiting`), and who that provider is: the Working
   * row says so in the warning colour, with Stop and Change model, not "thinking" (review 16) */
  waiting?: string | null; provider?: string;
  /** since when the running reply has had no word, while no answer has begun (epoch ms, the core's `quiet_since`) */
  quietSince?: number | null;
  /** it waits for the plan's next window (the view's `paused`), and going on now all the same */
  paused?: View["paused"]; onGoOn?: () => void;
};

const STATUS: Record<string, string> = { A: "added", D: "deleted", M: "changed" };
/** A quiet action in a line of text ("Send now", a retry's Stop): words, underlined on hover. */
const textAction = "rounded px-1 text-muted underline-offset-2 hover:text-ink hover:underline";

/** tazuna's check of a reply, one row: how it went, the command, its time; a failure's output on request. `undone`: the change
 * it checked is not there any more. */
function CheckRow({ c, undone, className = "" }: { c: Checked; undone?: boolean; className?: string }) {
  const [open, setOpen] = useState(false), bad = c.state === "failed" && !undone;
  const said = c.why ?? (c.state === "running" ? "Checking" : c.state === "stopped" ? "Checks stopped" : c.state === "passed" ? "Checks passed" : c.whole ? "Checks still fail" : "Checks failed");
  return (
    <div className={`text-[12.5px] ${className}`}>
      <div className="flex min-h-[41px] items-center gap-2 px-3 py-[7px]">
        {c.state === "passed" ? <Check size={14} strokeWidth={1.75} className={`flex-none ${undone ? "text-faint" : "text-ok"}`} />
          : c.state === "failed" ? <X size={14} strokeWidth={1.75} className={`flex-none ${undone ? "text-faint" : "text-bad"}`} />
          : c.state === "running" ? <LoaderCircle size={14} strokeWidth={1.75} className="flex-none animate-spin text-live" />
          : c.state === "stopped" ? <Square size={11} strokeWidth={2} className="mx-[1.5px] flex-none fill-current text-warn" /> : <Minus size={14} strokeWidth={1.75} className="flex-none text-faint" />}
        {/* one baseline for its words: centred each for itself, the system font stood a pixel above Geist Mono. As even in
            height as the icon, so both are rounded to the same pixel */}
        <span className="flex min-w-0 flex-1 items-baseline gap-2 leading-[18px]">
        <span className={`flex-none ${bad ? "font-medium text-bad" : undone ? "text-faint" : "text-ink-2"}`}>{said}{undone ? ", before the undo" : c.sentBack ? ", sent back to be fixed" : ""}</span>
        <code title={c.cmd} className="min-w-0 flex-1 truncate font-mono text-[11.5px] text-faint">{c.cmd}</code>
        {(c.state === "passed" || c.state === "failed" || c.state === "stopped") && <span className="flex-none text-[12px] tabular-nums text-faint">{c.secs < 10 ? tenths(c.secs) : dur(c.secs)}</span>}
        </span>
        {c.output && !undone && <button onClick={() => setOpen(!open)} aria-expanded={open} className={quietButton}>{open ? "Hide output" : "Show output"}</button>}
      </div>
      {open && !undone && <pre className="mx-3 mb-2.5 max-h-60 overflow-auto whitespace-pre-wrap rounded-md bg-field px-2.5 py-2 font-mono text-[11.5px] leading-[1.5] text-ink-2 [overflow-wrap:anywhere]"><Printed text={c.output ?? ""} /></pre>}
    </div>
  );
}

/** What a message came to over its fix rounds: "1 fix round | $0.03 and 1 min 2 s in all". */
const Whole = ({ w }: { w: NonNullable<Checked["whole"]> }) => <>{w.fixes} fix round{w.fixes === 1 ? "" : "s"}<Sep />
  {w.cost == null ? "cost not known" : <>{priceSaid(w.cost, nearOf(w))}{w.plan && " at API prices"}</>} and {dur(w.secs)} in all</>;

/** What a turn changed: each file with its lines added and removed, a row that opens its diff; undo for the last turn. */
function ChangeCard({ change, checked, busy, onDiff, onUndo, onRedo, onReview }: { change: Change; checked?: Checked; busy?: boolean; onDiff?: Props["onDiff"]; onUndo?: Props["onUndo"]; onRedo?: Props["onRedo"]; onReview?: Props["onReview"] }) {
  const [all, setAll] = useState(false);
  // what a build or test run wrote (bytecode, caches) after the files the turn edited, folded into one row until opened
  const made = change.files.filter((f) => !generated(f.path)), side = change.files.filter((f) => generated(f.path));
  const [showSide, setShowSide] = useState(false);
  const listed = [...made, ...(showSide || !made.length ? side : [])];
  const files = all ? listed : listed.slice(0, 6), far = useContext(FarPagesCtx);
  return (
    <div className="mt-1 rounded-lg border border-line bg-card text-[12.5px]">
      {/* undone: its files go faint, not see-through (at 60% they read 2.5-3.4:1, review 29), and there is no diff to show, so
          the row opens none: the files are as they were. Its footer (and Redo there) stays */}
      {files.map((f) => {
        // (one another conversation may have written stays as it is when the turn is undone)
        const gone = change.undone && !f.shared;
        const row = "flex w-full items-center gap-2.5 border-b border-line-soft px-3 py-[8px] text-left last:border-b-0 first:rounded-t-[9px]", said = <>
          <span className={`flex min-w-0 flex-1 items-center gap-[7px] font-mono text-[12px] ${gone ? "text-faint" : "text-ink-2"}`} title={`${STATUS[f.status] ?? f.status}: ${f.path}`}>
            <FileText size={14} strokeWidth={1.5} className="flex-none" /><span className="truncate">{f.path}</span>
            {f.status !== "M" && <span className="flex-none font-sans text-[11px] text-faint">{STATUS[f.status] ?? f.status}</span>}
          </span>
          {f.big ? <span className="flex-none text-[11px] text-faint" title="It is over 10 MB and not in git, so tazuna keeps no copy of it. Undo leaves it alone.">big file, no undo</span>
            : f.shared && <span className="flex-none text-[11px] text-faint" title="Another conversation was at work in this folder and may have written it. Undo leaves it alone.">by this or another conversation</span>}
          {/* undone, the counts are struck through and lose their colours: faded at 60% a green "+38" still read as applied
              (review 18) */}
          {f.big ? null : f.added == null ? <span className="text-[12px] text-faint">binary</span> : <>
            {f.added > 0 && <span className={`text-[12px] font-medium tabular-nums ${gone ? "text-faint line-through" : "text-ok"}`}>+{f.added}</span>}
            {(f.removed ?? 0) > 0 && <span className={`text-[12px] font-medium tabular-nums ${gone ? "text-faint line-through" : "text-bad"}`}>−{f.removed}</span>}
          </>}
          </>;
        // (undone, it keeps its height: nothing under the card moves)
        return gone || !onDiff ? <div key={f.path} className={`${row} ${gone ? "pr-[38px]" : ""}`}>{said}{!gone && f.status !== "D" && <OpenPage path={f.path} />}</div>
          // (a page made on another computer opens here, from a button of its own beside the row's)
          : <div key={f.path} className="relative border-b border-line-soft last:border-b-0">
            <button onClick={() => onDiff(change.turn, f.path)} aria-label={`${f.path}: show what changed`} className={`group/file ${row} !border-b-0 hover:bg-hover focus-visible:-outline-offset-2 ${far && PAGE.test(f.path) ? "pr-[70px]" : ""}`}>{said}
            <ChevronRight size={14} strokeWidth={1.5} aria-hidden="true" className={`flex-none text-faint group-hover/file:text-ink-2 ${far && PAGE.test(f.path) ? "hidden" : ""}`} /></button>
            {f.status !== "D" && <OpenPage path={f.path} className="absolute right-1.5 top-1/2 -translate-y-1/2" />}</div>;
      })}
      {side.length > 0 && made.length > 0 && !showSide && (
        <button data-more onClick={() => setShowSide(true)} title={side.map((f) => f.path).join("\n")}
          className="flex w-full items-center gap-2.5 border-b border-line-soft px-3 py-[7px] text-left text-[12px] text-faint hover:bg-hover">
          <span className="flex-1">{side.length} generated file{side.length === 1 ? "" : "s"} (caches, build output)</span><span className="text-accent-ink">Show</span>
        </button>)}
      {checked && <CheckRow c={checked} undone={change.undone} className="border-b border-line-soft" />}
      <div className="flex min-h-[38px] items-center gap-1 py-[5px] pl-3 pr-1.5 text-[12px] text-muted">
        <span className="flex-1">{made.length || change.files.length} file{(made.length || change.files.length) === 1 ? "" : "s"} changed in this turn{checked?.whole && <><Sep /><Whole w={checked.whole} /></>}
          {listed.length > 6 && !all && <button data-more onClick={() => setAll(true)} className="ml-2 text-accent-ink">Show all</button>}</span>
        {!change.undone && onReview && <button onClick={() => onReview(change.turn)} title="Go through this turn's changes piece by piece"
          className={`${plainButton} text-accent-ink`}>Review</button>}
        {change.undone ? <span className="flex items-center gap-1 text-faint">Undone
            {change.canRedo && onRedo ? <button disabled={busy} onClick={() => onRedo(change.turn)} title="Put these files back as this turn left them" className={`${plainButton} text-accent-ink`}>Redo</button> : <span className="w-1.5" />}</span>
          : change.canUndo && <button disabled={busy || !onUndo} onClick={() => onUndo?.(change.turn)} title={!onUndo ? "Undo — available in the desktop app" : "Put these files back as they were before this turn"}
              className={`${plainButton} text-muted hover:text-ink`}>Undo</button>}
      </div>
    </div>
  );
}

/** What the transcript's built-in parts need besides their slot props (callbacks, the busy state, the message being
 * edited): one context for the parts, so a plugin replacing one can use the same through `useTranscript`. */
export const TranscriptCtx = createContext<Omit<Props, "messages" | "activity">>({});
export const useTranscript = () => useContext(TranscriptCtx);

/** An earlier conversation on its way for the first time: the shape of one, once it takes longer than a moment. What you
 * sent meanwhile (`sent`) stands at its foot at once: it goes once the conversation is there, and was out of sight till then. */
export const Coming = ({ sent = [] }: { sent?: string[] }) => (
  <div className="flex min-h-0 flex-1 flex-col overflow-hidden">
    <div role="status" aria-label="Opening the conversation" className="tz-late tz-col min-h-0 flex-1 overflow-hidden pt-7">
      <div className="mx-auto max-w-[756px] px-7">
        <div className="mb-8 h-10 w-2/5 rounded-xl bg-field" />
        {["w-[94%]", "w-[88%]", "w-[91%]", "w-[46%]"].map((w) => <div key={w} className={`mb-3.5 h-3 rounded bg-field ${w}`} />)}
      </div>
    </div>
    {sent.length > 0 && <div className="tz-col max-h-[60%] flex-none overflow-hidden"><div className="mx-auto max-w-[756px] px-7">
      {sent.map((text, i) => <div key={i} className="pb-6"><UserMessage message={{ role: "user", text }} /></div>)}
    </div></div>}
  </div>
);

/** No first token for this long: the live status says the provider is silent, with Stop and Change model (review 20). */
const SILENT_MS = 30_000;

/** What the messages' parts draw by, the same object until a value of it changes: its functions call the newest of theirs, and
 * `less`, which moves with every piece of a reply, is only for the row that is being written. */
function useSteady<T extends object>(now: T, less: (keyof T)[]): T {
  const last = useRef(now), fns = useRef<Record<string, unknown>>({}), had = useRef<Record<string, unknown> | null>(null);
  last.current = now;
  const next: Record<string, unknown> = {};
  for (const [k, v] of Object.entries(now)) if (!less.includes(k as keyof T)) next[k] = typeof v !== "function" ? v
    : fns.current[k] ??= (...a: unknown[]) => (last.current as Record<string, (...a: unknown[]) => unknown>)[k]?.(...a);
  const a = had.current, keys = Object.keys(next);
  if (!a || Object.keys(a).length !== keys.length || keys.some((k) => !(k in a) || a[k] !== next[k])) had.current = next;
  return had.current as T;
}
/** One message's row, drawn again only when the message, its place (`by`) or what its parts draw by (`ctx`) is another. `draw`
 * is not compared: whatever else it reads has to be in one of these. `always`: the row a reply is written into, and the last
 * one, whose buttons ask for more than that (another model to try). */
const Row = memo(({ draw }: { m: Message; by: string; ctx: object; always: boolean; draw: () => ReactNode }) => <>{draw()}</>,
  (a, b) => a.m === b.m && a.by === b.by && a.ctx === b.ctx && !a.always && !b.always);

export function Transcript({ messages, activity, jumps = true, onTop, ...props }: Props) {
  const { busy, editFrom } = props;
  // Retry runs the last failed turn again: only the last reply's error card offers it
  // and in a plain chat the last answer with a receipt keeps its line: not the last reply, which a failure or a stop at once
  // leaves with none, and hid every line (design review 13, D3)
  const rest = { ...props, lastReply: messages.reduce((n, m, i) => (m.role === "agent" ? i : n), -1),
    lastChatReceipt: messages.reduce((n, m, i) => (m.role === "agent" && m.chat && hasReceipt(m) ? i : n), -1),
    askedOf: (reply: number) => { for (let i = reply - 1; i >= 0; i--) { const m = messages[i]; if (m.role === "user") return m.text; } } };
  // a reply with steps says it is working in its fold; the line under the transcript only until the first step
  const folded = foldWorks(messages, !!busy);
  // a call being tried again: the live status says so, with the time to the next try (design review 14)
  const last = busy ? [...messages].reverse().find((m) => m.role === "agent") : undefined, retry = last?.role === "agent" && last.retrying ? last : undefined;
  // the live status under its reply, above the messages queued behind it (it sat under them, as if one of them were being
  // written: design review 14)
  let queuedFrom = messages.length;
  while (queuedFrom > 0 && messages[queuedFrom - 1].role === "user" && (messages[queuedFrom - 1] as { queued?: boolean }).queued) queuedFrom--;
  // the window's own clock too (review 20): a route whose provider holds the call open without saying so (Devin's) has no
  // `waiting` note, and "thinking" ran for minutes with nothing coming. A call with no first token after 30 s is waiting.
  const [now, setNow] = useState(Date.now);
  useEffect(() => { if (!busy) return; const t = setInterval(() => setNow(Date.now()), 1000); return () => clearInterval(t); }, [busy]);
  // Claude's calls are not known before their answer begins: the core says since when nothing came (2026-12-24: four
  // minutes of it, said nowhere)
  const began = rest.live ? (rest.live.first == null && !(rest.live.out > 0) ? rest.live.started : null) : props.quietSince ?? null;
  const quiet = busy && began != null && now - began > SILENT_MS ? "no output yet" : null;
  const stalled = busy && !retry && !props.paused && (props.waiting || quiet) ? props.waiting || quiet : null;
  const stalledSince = quiet && !props.waiting && began != null ? began : rest.since;
  // when a reply already has a live WorkFold, stalled state renders INSIDE that fold (never a 2nd mark + 2nd clock below it; review 24, D7)
  const working = props.paused && !folded ? <PausedLine paused={props.paused} above={queuedFrom < messages.length} onGoOn={props.onGoOn} onStop={props.onStop} /> : busy && !folded && (stalled || (activity && doing[activity]))
    ? <Working what={retry ? "waiting to retry" : stalled ? `waiting for ${props.provider ?? "the provider"}` : doing[activity ?? ""]} since={stalledSince} out={rest.out} live={rest.live} retryAt={retry?.retryAt} above={queuedFrom < messages.length}
        stalled={!!stalled} onStop={props.onStop} onChangeModel={props.onChangeModel} /> : null;
  // at its end the page follows new output, elsewhere it stays on what is being read (lib/follow.ts)
  const page = useFollow(!!busy, props.place);
  // a long conversation draws its latest messages; earlier ones on request (a three-day session is ~1,900 blocks). While
  // one further up is read, a new message takes none of the drawn ones away
  const [limit, setLimit] = useState(40);
  const drawn = useRef(Infinity), latest = Math.max(0, messages.length - limit);
  const hidden = (drawn.current = page.free() ? latest : Math.min(drawn.current, latest));
  // opened again: where it was left, its message drawn first (after the follow's own effect, before the paint)
  useLayoutEffect(() => {
    const m = page.want();
    if (m == null || messages.length <= m) return;
    if (hidden > m) setLimit(messages.length - m); else page.back();
  });
  // another conversation comes: what is read here stays a moment under it
  useLayoutEffect(() => () => leaves(page.box.current, "[data-msg]"), []);
  // (measured before the first paint, after the page went to its end: the title over it never flashes)
  const first = hidden === 0 && messages.length > 0;
  useLayoutEffect(() => {
    const root = page.box.current, el = first ? root?.querySelector('[data-msg="0"]') : null;
    if (!onTop || !root || !el) { onTop?.(false); return; }
    const top = 20, r = el.getBoundingClientRect(), b = root.getBoundingClientRect();
    onTop(r.bottom > b.top + top && r.top < b.bottom);
    const io = new IntersectionObserver((all) => onTop(all[all.length - 1].isIntersecting), { root, rootMargin: `-${top}px 0px 0px 0px` });
    io.observe(el);
    return () => io.disconnect();
  }, [first]);
  // the rail's list of your messages (or a plugin) asks for message i with a "tazuna-jump" event: drawn if it was not, then
  // scrolled to
  const [jump, setJump] = useState<number | null>(null);
  useEffect(() => {
    if (!jumps) return;
    const on = (e: Event) => { const i = Number((e as CustomEvent).detail); if (!Number.isInteger(i) || i < 0 || i >= messages.length) return; page.stay(); setLimit((l) => Math.max(l, messages.length - i)); setJump(i); };
    window.addEventListener("tazuna-jump", on);
    return () => window.removeEventListener("tazuna-jump", on);
  }, [messages.length, jumps]);
  useEffect(() => {
    if (jump == null) return;
    const target = page.box.current?.querySelector<HTMLElement>(`[data-msg="${jump}"]`);
    target?.scrollIntoView({ block: "start" });
    // (again: drawn at its end the page follows, and the next drawing took it back there: a jump from the end went nowhere)
    page.stay();
    target?.focus({ preventScroll: true });
    setJump(null);
  }, [jump]);
  // a message of yours goes out: to the end, wherever the page was (it was added out of sight)
  useEffect(() => {
    if (!jumps) return;
    const on = () => page.toEnd();
    window.addEventListener("tazuna-sent", on);
    return () => window.removeEventListener("tazuna-sent", on);
  }, [jumps]);
  const shown = messages.slice(hidden), cut = Math.max(0, queuedFrom - hidden);
  // relative: an older chat answer's receipt shows in the gap under it, taking no room (design review 14)
  const ctx = useSteady(rest, ["live", "out", "since", "quietSince", "waiting"]);
  const faded = editFrom == null ? -1 : shown.findIndex((x) => x.role === "user" && x.edit?.cp === editFrom);
  // (a reply's line says when it was: by the day it is now and by this computer's 12 or 24 hours)
  const times = `${new Date().toDateString()} ${hours24()}`;
  const row = (m: Message, i: number) => <Row key={hidden + i} m={m} by={`${hidden + i} ${faded >= 0 && i >= faded} ${times}`} ctx={ctx} draw={() => drawRow(m, i)}
    always={hidden + i >= (rest.lastReply ?? 0) || (m.role === "agent" && !!busy && !m.meta && !m.cut)} />;
  const drawRow = (m: Message, i: number) => (
        <div data-msg={hidden + i} tabIndex={-1} className={`group relative mx-auto mb-[22px] max-w-[756px] scroll-mt-7 px-7 transition-opacity ${faded >= 0 && i >= faded ? "opacity-35" : ""}`}>
          {m.role === "user" ? <Slot name="message.user" props={{ message: m, index: hidden + i }} only /> : m.role === "notice" ? (
            // a model switch that went on in a new session: a quiet divider, the conversation above it is still the one
            <div className="flex items-center gap-3 text-[12px] text-faint"><span aria-hidden="true" className="h-px flex-1 bg-line" />{m.text}<span aria-hidden="true" className="h-px flex-1 bg-line" /></div>
          ) : (
            <>
              {/* no "tazuna" over each answer (nor "You" over each message): the field block says which is yours */}
              {m.routedChat && (
                <div className="mb-1.5">
                  <span className="inline-flex items-center gap-1.5 rounded-full bg-accent-soft px-2 py-px text-[11.5px] text-muted">
                    <MessageCircle size={13} strokeWidth={1.5} /> answered as a chat<Sep /><button disabled={busy || !rest.onSendToAgent} title={!rest.onSendToAgent ? "Available in the desktop app" : undefined} onClick={() => m.ask && rest.onSendToAgent?.(m.ask)} className="font-medium text-accent-ink disabled:opacity-50">send to agent</button>
                  </span>
                </div>
              )}
              {/* the agent answered in the chat's place, and why */}
              {m.handedOff != null && (
                <div className="mb-1.5">
                  <span className="inline-flex items-center gap-1.5 rounded-full bg-accent-soft px-2 py-px text-[11.5px] text-muted">
                    <SquareTerminal size={13} strokeWidth={1.5} /> answered by the agent{m.handedOff && <><Sep />{m.handedOff}</>}
                  </span>
                </div>
              )}
              {m.tools && m.tools.length > 0 && <WorkFold tools={m.tools} secs={m.meta?.secs} live={!!busy && !m.meta && !m.cut} asking={rest.asking} since={stalled ? stalledSince : rest.since} out={rest.out} liveCall={rest.live} retry={m.retrying ? m.retryAt ?? 0 : undefined} compacting={activity === "Compacting"} stalled={!!stalled} provider={props.provider} paused={props.paused} onGoOn={props.onGoOn} onStop={props.onStop} onChangeModel={props.onChangeModel} />}
              {m.made?.map((x) => <MadeCard key={x.id} {...x} />)}
              <div className="prose-answer text-ink">{m.prose.map((p, j) => <Slot key={j} name="message.text" props={{ text: p, live: !!busy && !m.meta && !m.cut && hidden + i === rest.lastReply && j === m.prose.length - 1 }} only />)}</div>
              <After live={!!busy && !m.meta && !m.cut && hidden + i === rest.lastReply}><Slot name="message.after" props={{ message: m, index: hidden + i }} /></After>
            </>
          )}
        </div>
  );
  return (
    <TranscriptCtx.Provider value={ctx}>
    <div className={`tz-doc-edges relative flex min-h-0 flex-1 flex-col ${page.away ? "away" : ""}`}>
    {/* find in the conversation on screen (not a side chat's) */}
    {jumps && <FindBar />}
    <section ref={page.box} data-find-root={jumps ? "" : undefined} {...page.on}
      className="tz-col tz-scroller tz-tiles min-h-0 flex-1 overflow-auto pb-9 pt-7 [overflow-anchor:none]">
      <div ref={page.body}>
      {hidden > 0 && (
        <div className="mx-auto mb-5 max-w-[756px] px-7">
          <button onClick={() => { page.stay(); setLimit((l) => l + 40); }} className={quietButton}>
            Show {Math.min(40, hidden)} earlier messages <span className="text-faint">({hidden} not shown)</span>
          </button>
        </div>
      )}
      {/* the messages, the live status, then the messages queued behind the reply: the status stays in one place in the tree
          (a queued message remounted it, and its mark started again) */}
      {shown.slice(0, cut).map((m, j) => row(m, j))}
      {working}
      {shown.slice(cut).map((m, j) => row(m, cut + j))}
      </div>
    </section>
      {/* over the scroller, not in it: the transcript's own fade is under the button (in it, the fade took the button
          too; before the fade it sat on a message's words, "public API s↓ame", design review 9) */}
      {page.away && (
        <div data-fades className="tz-col pointer-events-none absolute inset-x-0 bottom-1 z-[2] flex justify-center">
          <button onClick={() => page.toEnd(!busy)} title="Jump to the latest" aria-label="Jump to the latest"
            className="tz-enter pointer-events-auto grid size-8 place-items-center rounded-full border border-line-strong bg-card text-ink-2 shadow-[var(--shadow-pop)]"><ArrowDown size={15} strokeWidth={1.75} /></button>
        </div>
      )}
    </div>
    </TranscriptCtx.Provider>
  );
}


/** A part that unfolds and folds in height (180 ms open, 150 ms shut; at once under reduced motion): its body's ref and
 * the click. The steps had it first (design review 10: they appeared and went at once); the receipt opens the same way. */
const still = () => window.matchMedia("(prefers-reduced-motion: reduce)").matches;
// (its margin and padding too: they went in one frame at the end, a snap of 4 px under the steps and 12 at a receipt)
const SHUT = { height: "0px", opacity: 0, marginTop: "0px", paddingTop: "0px", paddingBottom: "0px" };
function useFold(shown: boolean, set: (open: boolean) => void) {
  const body = useRef<HTMLDivElement>(null), clicked = useRef(false), folding = useRef<Animation | null>(null);
  useLayoutEffect(() => {
    const el = body.current;
    if (!el || !clicked.current) return;
    clicked.current = false;
    if (still()) return;
    // clipped only while it moves: a step's focus ring reaches past the column
    el.style.overflow = "hidden";
    el.animate([{ ...SHUT }, { height: `${el.scrollHeight}px`, opacity: 1 }], { duration: 180, easing: "cubic-bezier(0.2, 0, 0, 1)" }).onfinish = () => { el.style.overflow = ""; };
  }, [shown]);
  const toggle = () => {
    const el = body.current;
    if (shown && el && !still()) {
      // Reverse an in-flight close from the current frame. Only the most recent
      // animation may remove the body; a quick third press should leave it open.
      if (folding.current?.playState === "running") {
        const a = folding.current;
        a.onfinish = () => { a.cancel(); folding.current = null; el.style.overflow = ""; };
        a.reverse();
        folding.current = null;
        return;
      }
      const height = el.getBoundingClientRect().height, opacity = getComputedStyle(el).opacity;
      el.getAnimations().forEach((animation) => animation.cancel());
      el.style.overflow = "hidden";
      // fill forwards: the body keeps the last frame (height 0, opacity 0) until React takes it out. Without it the
      // finished animation let go of the body for the frame before that removal, and the whole slip flashed back at
      // full height and opacity on its way out (the user's recording, 2026-11-26)
      const a = el.animate([{ height: `${height}px`, opacity }, { ...SHUT }], { duration: 150, easing: "cubic-bezier(0.2, 0, 0, 1)", fill: "forwards" });
      folding.current = a;
      a.onfinish = () => { folding.current = null; set(false); };
      return;
    }
    clicked.current = !shown;
    set(!shown);
  };
  return [body, toggle] as const;
}

/** What comes under an answer as its reply ends (the files it changed, why it failed, its receipt): it opens in the time the
 * steps over the answer fold, so the answer glides to its place; it went up 34 px in one frame (review 37). A conversation
 * opened with them in it shows them as they are. */
function After({ live, children }: { live: boolean; children: ReactNode }) {
  const box = useRef<HTMLDivElement>(null), was = useRef(live), from = useRef<number | null>(null);
  // (a picture the answer names stands there already: from its height)
  if (was.current && !live) from.current ??= box.current?.offsetHeight ?? 0;
  useLayoutEffect(() => {
    const el = box.current, h = from.current;
    was.current = live; from.current = null;
    if (!el || h == null || still()) return;
    // (clipped, its margins no longer fall into the answer's: taken off again, or it ended 8 px too low and snapped back)
    const row = el.parentElement!, natural = row.offsetHeight;
    el.style.overflow = "hidden";
    el.animate([{ height: `${h}px`, opacity: h ? 1 : 0, marginTop: "0px" }, { height: `${el.offsetHeight}px`, opacity: 1, marginTop: `${natural - row.offsetHeight}px` }], { duration: 180, easing: "cubic-bezier(0.2, 0, 0, 1)" }).onfinish = () => { el.style.overflow = ""; };
  }, [live]);
  return <div ref={box}>{children}</div>;
}

/** A reply's steps as one line, "Worked 41 s · read 2 files, ran 3 commands ›": open while the reply runs, folded once it
 * is done (a click keeps it as chosen). Until desktop 0.1.64 each step was a line of its own above every answer. */
function WorkFold({ tools, secs, live, asking, since, out, liveCall, retry, compacting, stalled, provider, paused, onGoOn, onStop, onChangeModel }: { tools: ToolStep[]; secs?: number; live: boolean; asking?: boolean; since?: number; out?: number; liveCall?: Live | null; compacting?: boolean;
  /** a call being tried again: when the next try is (epoch ms; 0 where the core does not say) */
  retry?: number;
  stalled?: boolean; provider?: string; paused?: View["paused"]; onGoOn?: () => void; onStop?: () => void; onChangeModel?: () => void }) {
  const [open, setOpen] = useState<boolean | null>(null);
  // Keep body mounted across the live -> !live frame so the 180 ms completion glide actually animates before unmounting (review 25, P1).
  const [kept, setKept] = useState(live);
  if (live && !kept) setKept(true);
  const shown = open ?? kept;
  // a reply that only thought (a chat answer): "Thought 6 s", not "Worked 6 s · thought it through" (review 16)
  const thoughtOnly = !live && tools.length > 0 && tools.every((t) => t.kind === "thinking");
  const what = thoughtOnly ? "" : workSummary(tools);
  // a failed step said folded too, in the result colour, as the terminal has it (design review 13: only the open list showed
  // the ✗ of a `cat nope.txt`); one a later run of the same command passed is "retried", quiet (review 16: `python` not
  // found, then `python3` passed, and the turn read "1 failed" in red)
  const fails = tools.filter((t) => t.kind !== "thinking" && t.kind !== "said" && !t.ok && !t.running && !t.stopped && !t.declined);
  const retried = fails.filter((f) => tools.slice(tools.indexOf(f) + 1).some((l) => l.kind === "tool" && l.ok && l.verb === f.verb && sameRun(l, f))).length;
  const failed = fails.length - retried;
  const took = secs == null ? "" : ` ${dur(secs)}`;
  const [body, toggle] = useFold(shown, setOpen);
  // folding away as the reply ends, it folds from what stood there: a lone thought's row gave way to all its words first,
  // open for one frame, and the answer under it went down by them and back (up to 278 px in 0.2 s; review 56)
  const leaving = kept && !live && open === null;
  useLayoutEffect(() => {
    if (live || !kept || open !== null) return;
    const el = body.current;
    if (!el || still()) { setKept(false); return; }
    el.style.overflow = "hidden";
    const a = el.animate([{ height: `${el.scrollHeight}px`, opacity: 1 }, { ...SHUT }],
      { duration: 180, easing: "cubic-bezier(0.2, 0, 0, 1)", fill: "forwards" });
    a.onfinish = () => setKept(false);
    return () => { a.cancel(); };
  }, [live, kept, open]);
  return (
    <div className="mb-2.5">
      {/* no gap between the parts: each hairline has the same room on both sides (design review 14: 12 px before it, 6 after) */}
      <div className="flex flex-wrap items-center gap-1">
      <button onClick={toggle} aria-expanded={shown} title={shown ? "Fold the steps" : "Show each step"}
        className="-ml-1.5 inline-flex max-w-full items-center rounded-md px-1.5 py-0.5 text-left text-[12.5px] text-muted hover:bg-hover hover:text-ink">
        <ChevronRight size={13} strokeWidth={1.5} className={`mr-1.5 flex-none transition-transform duration-150 ${shown ? "rotate-90" : ""}`} />
        {/* the mark at work where the spinning ring was, "Working" under a slow shimmer, and its tokens so far (design review
            13, D1 of mockups/v10.html); with reduced motion the mark is drawn whole and the words plain */}
        {live && !asking && <span className="mr-1.5 flex flex-none"><Mark size={MARK_AT_WORK} motion={stalled || paused ? "still" : "write"} /></span>}
        <span className={`flex-none ${live && (asking || stalled || paused) ? "font-medium text-warn" : ""}`}>{live ? (asking ? "Waiting for you"
          : paused ? <PausedWords paused={paused} />
          : stalled ? <>Waiting for {provider ?? "the provider"}<span className="font-normal text-faint">, no output for {since ? <Ticking since={since} /> : "30 s"}</span></>
          : retry != null ? <><span className="tz-shimmer font-medium">Waiting to retry</span>{retry > 0 && <> <span className="tabular-nums"><Countdown at={retry} /></span></>}</>
          : <><span className="tz-shimmer font-medium">{compacting ? "Compacting the conversation" : "Working"}</span>{since && <> <Ticking since={since} /></>}</>) : `${thoughtOnly ? "Thought" : "Worked"}${took}`}</span>
        {live && !asking && !stalled && !paused && <span className="flex flex-none items-center text-faint"><Tokens out={out} live={liveCall} /></span>}
        {what && !(live && paused) && <span className="flex min-w-0 items-center truncate text-faint"><Sep />{what}</span>}
        {failed > 0 && <span className="flex flex-none items-center text-bad"><Sep />{failed} failed</span>}
        {retried > 0 && <span className="flex flex-none items-center text-faint" title="A step failed and a later run of it passed"><Sep />{retried} retried</span>}
      </button>
      {live && !asking && paused && <PausedActions onGoOn={onGoOn} onStop={onStop} />}
      {live && stalled && (onStop || onChangeModel) && <span className="flex flex-none items-center gap-1 text-[12.5px]">
        {onStop && <button onClick={onStop} title="Stop the reply (Esc)" className={textAction}>Stop</button>}
        {onChangeModel && <button onClick={onChangeModel} title="Stop the reply and choose another model" className={textAction}>Change model</button>}
      </span>}
      </div>
      {shown && (
        <div ref={body} className="ml-[5px] mt-1 flex flex-col gap-0.5 border-l border-line pl-3.5">
          {/* a short thought is no step of its own (rows of "Thought ~14 tokens" between the commands): `listed` */}
          {listed(tools).map(([k, t], _, shown) => <Step key={k} step={t} solo={thoughtOnly && !leaving && shown.length === 1} />)}
        </div>
      )}
    </div>
  );
}

/** A step's row. `listed` makes a new object of each step for every piece of the reply, so what is in it is compared: in a reply
 * of 500 steps they were most of the work (2026-12-28). */
const Step = memo(({ step, solo }: { step: ToolStep; solo: boolean }) => <Slot name="tool.view" props={{ step, solo }} only />, (a, b) => {
  const x = a.step as unknown as Record<string, unknown>, y = b.step as unknown as Record<string, unknown>, keys = Object.keys(x);
  return a.solo === b.solo && keys.length === Object.keys(y).length
    && keys.every((k) => k in y && (x[k] === y[k] || (typeof x[k] === "object" && typeof y[k] === "object" && JSON.stringify(x[k]) === JSON.stringify(y[k]))));
});

/** The working mark's tile on a 12.5 px line (18.75 px high): 16 px, a CSS pixel for each cell of its 16-cell grid (at 10 px
 * it read as a grey smudge, design review 14; a 20 px tile would not fit the line). */
const MARK_AT_WORK = 16;

/** Under a reply that is still going: the mark at work, what it is doing with dots that count, how long the reply has run
 * (it stays mounted from the reply's start to its end) and its tokens so far. */
function Working({ what, since, out, live, retryAt, above, stalled, onStop, onChangeModel }: { what: string; since?: number; out?: number; live?: Live | null;
  /** a call being tried again: the next try (epoch ms), counted down in place of the time */
  retryAt?: number;
  /** messages queued behind the reply follow it */
  above?: boolean;
  /** the provider has sent nothing yet: said in the warning colour, no shimmer (nothing is being written), with the way out */
  stalled?: boolean; onStop?: () => void; onChangeModel?: () => void }) {
  // the reply's own start where App knows it (it leaves out the time a question waited for you); else when this mounted
  const [mounted] = useState(Date.now), start = since ?? mounted;
  return (
    <div role="status" className={`mx-auto flex max-w-[756px] items-center gap-2 px-7 text-[12.5px] text-muted ${above ? "mb-[22px]" : ""}`}>
      <Mark size={MARK_AT_WORK} motion={stalled ? undefined : "write"} />
      {/* stalled: a plain sentence, "waiting for Devin, no output for 1 min 15 s", no typing dots (nothing is being written)
          and no middle dot (the user, 2026-12-08) */}
      {stalled ? <span><span className="font-medium text-warn">{what}</span><span className="tabular-nums text-faint">, no output for <Ticking since={start} /></span></span> : <>
        <span className="tz-shimmer font-medium">{what}</span>
        <span className="tz-dots -ml-2" aria-hidden="true"><span>.</span><span>.</span><span>.</span></span>
        <span className="tabular-nums text-faint">{retryAt ? <Countdown at={retryAt} /> : <Ticking since={start} />}<Tokens out={out} live={live} /></span></>}
      {stalled && (onStop || onChangeModel) && <span className="ml-1 flex flex-none items-center gap-1">
        {onStop && <button onClick={onStop} title="Stop the reply (Esc)" className={textAction}>Stop</button>}
        {onChangeModel && <button onClick={onChangeModel} title="Stop the reply and choose another model" className={textAction}>Change model</button>}</span>}
    </div>
  );
}

/** Claude waits until the plan has room again (Settings: Pause Claude at 99% of the plan): which window, and when it goes on. */
const PausedWords = ({ paused }: { paused: NonNullable<View["paused"]> }) => <>Paused at 99% of your {paused.window}<span className="font-normal text-faint" title={exactly(paused.until * 1000)}>, goes on by itself {goesOnAt(paused.until * 1000)}</span></>;
const PausedActions = ({ onGoOn, onStop }: { onGoOn?: () => void; onStop?: () => void }) => <span className="flex flex-none items-center gap-1 text-[12.5px]">
  {onGoOn && <button onClick={onGoOn} title="Go on now with what is left of the plan: this chat does not pause again before the reset" className={textAction}>Go on now</button>}
  {onStop && <button onClick={onStop} title="Stop the reply (Esc)" className={textAction}>Stop</button>}</span>;

/** The same under the transcript: before the reply's first step, or with a message that waits and nothing at work. */
function PausedLine({ paused, above, onGoOn, onStop }: { paused: NonNullable<View["paused"]>; above?: boolean; onGoOn?: () => void; onStop?: () => void }) {
  return (
    <div role="status" className={`mx-auto flex max-w-[756px] flex-wrap items-center gap-2 px-7 text-[12.5px] text-muted ${above ? "mb-[22px]" : ""}`}>
      <Mark size={MARK_AT_WORK} motion="still" />
      <span className="font-medium text-warn"><PausedWords paused={paused} /></span>
      <PausedActions onGoOn={onGoOn} onStop={onStop} />
    </div>
  );
}

/** "next try in 12 s" until `at` (epoch ms), counting; "trying again" once it is past. */
function Countdown({ at }: { at: number }) {
  const [, tick] = useState(0);
  useEffect(() => { const t = setInterval(() => tick((n) => n + 1), 1000); return () => clearInterval(t); }, []);
  const left = Math.ceil((at - Date.now()) / 1000);
  return <>{left > 0 ? `next try in ${dur(left)}` : "trying again"}</>;
}

/** The seconds since `since`, counting. */
function Ticking({ since }: { since: number }) {
  const [, tick] = useState(0);
  useEffect(() => { const t = setInterval(() => tick((n) => n + 1), 1000); return () => clearInterval(t); }, []);
  return <span className="tabular-nums">{dur(Math.max(0, Math.floor((Date.now() - since) / 1000)))}</span>;
}

// tazuna's own parts of a message, registered in their spots (src/builtins.tsx)

/** tazuna's note to the model in the window's words: "Told the model you undid the last turn (2 files)" for an undo's note,
 * else the note itself, with a capital. */
export function told(note: string): string {
  const undo = /^the user undid the file changes of your previous turn; these files are back as they were before it: (.*)$/.exec(note);
  const own = /^the user had (pictures|these) made without you/.exec(note);
  if (own) return own[1] === "these" ? "Told the model what you had made" : "Told the model which pictures you had made";
  const on = /^this folder is on the branch (.*) now\. It was on (.*) at your last reply/.exec(note);
  if (on) return `Told the model this folder is on ${on[1]} now, not ${on[2]}`;
  if (!undo) return `Told the model: ${note}`;
  const files = undo[1].split(", ").filter((f) => !generated(f)).length;
  return `Told the model you undid its last turn${files ? ` (${files} file${files === 1 ? "" : "s"} back)` : ""}`;
}

export function UserMessage({ message: m }: { message: Message }) {
  const { busy, stopping, paused, onEdit, onFork, onSendNow, onEditHeld, onRemoveHeld } = useTranscript();
  const [all, setAll] = useState(false);
  if (m.role !== "user") return null;
  // the note tazuna adds after an undo ("[tazuna: ...]") is shown as what it is, apart from the message
  const { notes, text } = notesOf(m.text);
  // the files it carries show as tiles under it, not as their paths in its text (the user, 2026-11-24)
  const onPage = pickedOf(text), { text: said, files } = attachments(onPage.text);
  const long = said.length > 600 || said.split("\n").length > 6;
  return (
    <>
      {/* what tazuna told the model with this message, as a note of its own with room under it (review 16: "told the model:
          the user undid…" sat on the message's edge, its files listed .pyc and all); the whole of it on hover */}
      {notes.map((note, i) => <div key={i} title={note} className="mb-2 flex items-center gap-1.5 text-[11.5px] text-faint"><Info size={12} strokeWidth={1.5} className="flex-none" aria-hidden="true" />
        <span className="truncate">{told(note)}</span></div>)}
      <div className="flex items-start gap-1">
        {/* a long message (a pasted log, eight lines of links) folds to six lines; all of it on a click (design review 5) */}
        <div className="min-w-0">
          {/* your message: the field block, the turn's start you scan for. Until review 55 with the accent down its left edge,
              bent round the block's corners: every message had one, and so had the chosen row beside them */}
          {said && <div className={`inline-block max-w-full select-text rounded-lg px-3.5 py-2.5 text-ink ${m.queued
            ? "border border-dashed border-line-strong bg-card" : "bg-field"}`}>
            {/* as typed or pasted: its line breaks and tabs kept (a pasted table or list ran together into one paragraph) */}
            <div className={`whitespace-pre-wrap break-words ${!all && long ? "line-clamp-6" : ""}`}>{inlineCode(said)}</div>
            {long && <button onClick={() => setAll(!all)} className="mt-1 inline-flex min-h-6 items-center rounded px-1.5 -ml-1.5 text-[12px] text-muted hover:bg-hover hover:text-ink">{all ? "Show less" : "Show all"}</button>}
          </div>}
          {files.length > 0 && <Attachments files={files} />}
          {/* what was picked on the page for it: named here, whole on hover, as the model got it */}
          {onPage.picks.length > 0 && <div className="mt-1.5 flex flex-wrap gap-1.5">{onPage.picks.map((p, i) => <span key={i} title={p.line} className="inline-flex max-w-full items-center gap-1.5 rounded-lg border border-line bg-field px-2 py-1 text-[12px] text-ink-2">
            <SquareMousePointer size={13} strokeWidth={1.5} className="flex-none text-muted" aria-hidden="true" /><span className="truncate">{p.name}</span><span className="flex-none font-mono text-[11px] text-faint">{p.tag}</span></span>)}</div>}
          {m.earlier && <EarlierCard earlier={m.earlier} />}
          {m.named && <NamedSent named={m.named} />}
        </div>
        {/* Reserve exact width of Edit + Fork buttons (50 px when both offered, 24 px when Edit alone) so long messages never reflow when busy ends (review 25, P1). */}
        {onEdit && (busy || !m.edit) && <span aria-hidden="true" className={`mt-1.5 flex-none ${onFork ? "w-[50px]" : "w-6"}`} />}
        {m.edit && onEdit && !busy && (
          <span className="mt-1.5 flex flex-none items-center gap-0.5 opacity-0 transition-opacity focus-within:opacity-100 group-hover:opacity-100">
            <button onClick={() => onEdit(m.edit!, text)} title="Edit and send again from here: the conversation goes back to before this message" aria-label="Edit from here"
              className="grid size-6 place-items-center rounded text-faint hover:bg-hover hover:text-ink"><Pencil size={13} strokeWidth={1.5} /></button>
            {onFork && <button onClick={() => onFork(m.edit!)} title="Fork from here: start a sibling conversation without touching this one" aria-label="Fork from here"
              className="grid size-6 place-items-center rounded text-faint hover:bg-hover hover:text-ink"><GitFork size={13} strokeWidth={1.5} /></button>}
          </span>
        )}
      </div>
      {m.queued && <div className="mt-1 flex flex-wrap items-center gap-2 text-[11.5px] text-faint"><span className="font-medium text-live-ink">Queued</span>{m.hold ? `On hold: ${m.hold}` : paused ? "Goes once Claude goes on" : "After this reply"}{m.held && <Sep />}
        {m.held && onSendNow && !paused && <button onClick={() => onSendNow(m.text)} title={m.hold ? "Send this message now; the ones behind it follow once it is answered" : stopping ? "Stopping the reply: this message goes once it ends (click again to stop it at once)"
          : "Stop the reply and send this message now (a command still running stops too)"} className={textAction}>{stopping ? "Stopping…" : "Send now"}</button>}
        {m.held && onEditHeld && <button onClick={() => onEditHeld(m.text)} title="Move back into the message box to edit"
          className={textAction}>Edit</button>}
        {m.held && onRemoveHeld && <button onClick={() => onRemoveHeld(m.text)} title="Remove from the queue"
          className={`${textAction} hover:text-bad!`}>Remove</button>}</div>}
    </>
  );
}

/** The earlier conversation picked for a message (`@`, "Continue from…"): its title and how much went; the summary itself,
 * exactly as the model got it, on a click. */
function EarlierCard({ earlier: e }: { earlier: NonNullable<Extract<Message, { role: "user" }>["earlier"]> }) {
  const [open, setOpen] = useState(false);
  return (
    <div className="mt-1.5 max-w-full rounded-lg border border-line px-3 py-2 text-[12px]">
      <div className="flex items-center gap-2 text-ink-2">
        <MessageCircle size={13} strokeWidth={1.5} className="flex-none text-muted" aria-hidden="true" />
        <span className="min-w-0 truncate">Continues from “{e.title}”</span>
        <span className="flex-none text-faint">about {short(e.tokens)} tokens sent</span>
        <button onClick={() => setOpen(!open)} aria-expanded={open} className={`flex-none ${textAction}`}>{open ? "Hide" : "Show what was sent"}</button>
      </div>
      {open && <pre className="mt-2 max-h-[320px] select-text overflow-auto whitespace-pre-wrap break-words font-mono text-[11.5px] text-ink-2">{e.text}</pre>}
    </div>
  );
}

/** What went along for the chats a message names by their IDs. Their titles are in the message already: one quiet line, and the
 * summaries themselves, exactly as the model got them, on a click. */
function NamedSent({ named: n }: { named: NonNullable<Extract<Message, { role: "user" }>["named"]> }) {
  const [open, setOpen] = useState(false), known = useContext(ChatsCtx), many = n.chats.length;
  // (one that stands alone in the words, without "chat", and in none of the lists)
  useEffect(() => { ask(n.chats.filter((id) => !known.has(id))); }, [n.chats.join(), known]);
  return (
    <div className="mt-1 max-w-full text-[12px]">
      <button onClick={() => setOpen(!open)} aria-expanded={open} title={open ? "Hide what was sent" : "Show what was sent"} className="-ml-1.5 inline-flex min-h-6 max-w-full items-center gap-1.5 rounded px-1.5 text-muted hover:bg-hover hover:text-ink">
        <CornerDownRight size={12} strokeWidth={1.5} className="flex-none text-faint" aria-hidden="true" />
        <span className="truncate">With a summary of {many > 1 ? `those ${many} chats` : "that chat"}</span>
        <span className="flex-none text-faint">about {short(n.tokens)} tokens</span>
        <ChevronRight size={12} strokeWidth={1.5} className={`flex-none text-faint transition-transform duration-150 ${open ? "rotate-90" : ""}`} aria-hidden="true" />
      </button>
      {open && <pre className="tz-fade mt-1.5 max-h-[320px] select-text overflow-auto whitespace-pre-wrap break-words rounded-lg border border-line px-3 py-2 font-mono text-[11.5px] text-ink-2">{n.text}</pre>}
    </div>
  );
}

/** A message's attachments: an image as a thumbnail that opens whole over the window (a click or Esc closes it), any
 * other file, or an image no longer there, as its name. */
function Attachments({ files }: { files: string[] }) {
  const { onImage } = useTranscript();
  const [src, setSrc] = useState<Record<string, string>>({}), [big, setBig] = useState<string | null>(null);
  useEffect(() => { for (const f of files) if (onImage && IMAGE_FILE.test(f) && !src[f]) onImage(f).then((s) => setSrc((m) => ({ ...m, [f]: s }))).catch(() => {}); }, [files.join("|")]);
  const name = (f: string) => f.slice(Math.max(f.lastIndexOf("/"), f.lastIndexOf("\\")) + 1);
  return (
    <>
      <div className="mt-1.5 flex flex-wrap gap-2">
        {files.map((f) => src[f] ? (
          <button key={f} onClick={() => setBig(f)} title={f} aria-label={`${name(f)}: show it whole`}
            className="overflow-hidden rounded-lg border border-line bg-card p-0 hover:border-line-strong">
            <img src={src[f]} alt={name(f)} className="block h-[72px] max-w-[160px] object-cover" />
          </button>
        ) : (
          <span key={f} title={f} className="inline-flex max-w-[240px] items-center gap-1.5 rounded-lg border border-line bg-field py-1 pl-1 pr-2 text-[12px] text-ink-2">
            <span className="grid size-7 flex-none place-items-center rounded-md bg-card text-muted"><FileText size={14} strokeWidth={1.5} /></span>
            <span className="truncate">{name(f)}</span>
          </span>
        ))}
      </div>
      {/* in the window's one viewer, the message's other pictures an arrow away */}
      {big && src[big] && <Viewer pics={files.filter((f) => src[f]).map((f) => ({ src: src[f], name: name(f), path: f }))} at={files.filter((f) => src[f]).indexOf(big)} onClose={() => setBig(null)} />}
    </>
  );
}

/** The window event that says "Use X" was taken back: a Stop pressed before the change came (App.tsx `stop`). */
export const SWAP_OFF = "tazuna-swap-off";

/** What a failed reply waits for, as its button says it. */
const WAY_OUT: Record<Need, string> = { key: "Check its key", sign_in: "Sign in again", claude: "Sign in to Claude", balance: "Provider settings" };

/** Why a reply ended without its answer: the provider's error in words, its reply as it came on request, and Retry; a
 * reply you stopped says only that. Until desktop 0.1.74 the error was its raw JSON in the answer's font, after a "⚠". */
export function MessageFailure({ message: m, index }: { message: Message; index?: number }) {
  const { busy, onRetry, lastReply, onStop, onChangeModel, onChooseModel, onProviders, otherFree, onOtherFree } = useTranscript();
  // the model it goes on with, from the press until its reply is there (the error's card stood there for a moment between)
  const [raw, setRaw] = useState(false), [going, setGoing] = useState<string | null>(null), over = index !== lastReply || (m.role === "agent" && !m.retrying && !m.failure);
  useEffect(() => {
    if (!going) return;
    const off = () => setGoing(null), t = setTimeout(off, over ? 0 : 10_000);
    window.addEventListener(SWAP_OFF, off);
    return () => { clearTimeout(t); window.removeEventListener(SWAP_OFF, off); };
  }, [going, over]);
  if (m.role !== "agent") return null;
  const notes = (m.notes ?? []).filter((n) => n !== m.failure?.raw);
  const f = m.failure, r = m.retrying?.match(/^([\s\S]*?): (\d+ (?:try|tries) failed)/);
  const said = f?.text ? errorSaid(f.text) : null;
  // a free model keeps being refused: another one, one press away, from the second try on (review 55: one tried 13 times in
  // 75 seconds, and nothing but "Stop" and "Change model" stood beside it)
  const last = index === lastReply, steps = !!m.tools?.some((t) => t.kind === "tool" && !t.running);
  const other = !last || !onOtherFree ? null : m.retrying ? (busy && (m.tries ?? 2) > 1 ? otherFree?.(false) : null)
    : f?.text && !f.cut && !busy ? otherFree?.(!!f.need || /free requests for today/.test(f.text), f.model) : null;
  const name = other ? besidePrice(other.model) : null;
  const use = other && <button onClick={() => { setGoing(name); onOtherFree!(other, steps); }} title={`${m.retrying ? "Stop this try and " : ""}${steps ? "go on" : "ask again"} with ${name} on ${unDot(other.provider)}, free`.replace(/^./, (c) => c.toUpperCase())}
    className="rounded px-1 font-medium text-accent-ink underline-offset-2 hover:underline">Use {name}, free</button>;
  if (going && !over) return <div role="status" className="mt-1 flex items-center gap-2 text-[12.5px] text-muted"><RotateCcw size={12} strokeWidth={1.75} className="flex-none text-faint" aria-hidden="true" />Going on with {going}…</div>;
  return <>
    {/* a call being tried again, while it is: "OpenRouter is rate limiting this model | 2 tries failed", then what you can do
        about it (design review 14). Its clock is the reply's one live status, over the steps or under this: the same
        countdown stood in both (review 55) */}
    {m.retrying && <div role="status" className="mt-1 flex flex-wrap items-center gap-x-2 gap-y-0.5 text-[12.5px] text-muted"><RotateCcw size={12} strokeWidth={1.75} className="flex-none text-faint" aria-hidden="true" />
      <Parts className="min-w-0" items={r ? [readableError(r[1]), m.of ? `try ${m.tries} of ${m.of} failed` : r[2]] : [readableError(m.retrying)]} />
      {busy && last && onStop && <span className="ml-1 flex flex-none items-center gap-1">
        {use}
        <button onClick={onStop} title="Stop the reply (Esc)" className={textAction}>Stop</button>
        {onChangeModel && <button onClick={onChangeModel} title="Stop the reply and choose another model" className={textAction}>Change model</button>}</span>}</div>}
    {m.info?.map((n, i) => <div key={`i${i}`} className="mt-1 flex items-start gap-2 text-[12.5px] text-muted"><Info size={14} strokeWidth={1.5} className="mt-0.5 flex-none" />{n}</div>)}
    {notes.map((n, i) => <div key={i} className="mb-2 flex items-start gap-2 text-[12.5px] text-bad"><CircleAlert size={14} strokeWidth={1.5} className="mt-0.5 flex-none" />{readableError(n)}</div>)}
    {/* a reply you stopped: Retry and Change model on the last one (review 16: Stopped was a dead end; the core retries a
        stopped turn with no answer as it does a failed one) */}
    {f && !f.text && <div className="mt-1 flex items-center gap-1.5 text-[12.5px] text-muted"><Square size={11} strokeWidth={2} className="fill-current text-warn" />Stopped
      {onRetry && index === lastReply && !busy && <span className="ml-1.5 flex items-center gap-1">
        <button onClick={onRetry} title={m.prose.some((p) => p.trim()) ? "Ask again: a new reply takes this part's place" : "Run this turn again"} className={textAction}>Retry</button>
        {onChooseModel && <button onClick={onChooseModel} title="Choose another model, then Retry" className={textAction}>Change model</button>}</span>}</div>}
    {/* you stopped its tries and the conversation went on: a line of its history, not an error to act on (review 55) */}
    {f?.text && f.stopped && !last && <div className="mt-1 flex items-start gap-1.5 text-[12.5px] text-muted"><Square size={11} strokeWidth={2} className="mt-1 flex-none fill-current text-warn" />
      <Parts className="min-w-0" items={[f.retrying ? "Stopped while retrying" : "Stopped after an error", inlineCode(f.text)]} /></div>}
    {f && f.text && !(f.stopped && !last) && (
      <div role="alert" className="mt-1 rounded-lg border border-bad/35 bg-bad/[0.06] px-3.5 py-2.5 text-[13px]">
        <div className="flex items-start gap-2.5">
          <CircleAlert size={16} strokeWidth={1.5} className="mt-px flex-none text-bad" />
          <div className="min-w-0 flex-1">
            <div className="font-medium text-ink">{f.stopped ? (f.retrying ? "Stopped while retrying" : "Stopped after an error from the provider") : f.cut ? "This reply was cut off" : /^stopped: /i.test(f.text) ? "Stopped at a limit" : said ? inlineCode(said[0]) : `${f.need === "claude" ? "Claude" : f.provider || "The provider"} could not answer`}</div>
            {/* broken off after some steps: the model knows them (S4), and Retry alone read as if they were lost (review 48) */}
            <div className="mt-0.5 text-ink-2 empty:hidden [overflow-wrap:anywhere]">{f.cut && last && m.tools?.length ? "The steps above are kept: send “go on” to continue." : inlineCode(said && !f.stopped ? said[1] : f.text)}</div>
            {/* side by side, their first words under the message's (they read as one phrase, "Change model Show its reply") */}
            <div className="-ml-1 mt-1 flex flex-wrap items-center gap-x-3 text-[12px] empty:hidden">
              {/* what helps is a button as Retry is: Retry alone looked like the way on, and cannot help before it (review 48) */}
              {onProviders && f.need && !busy && index === lastReply && <button onClick={() => onProviders(f.need === "claude" ? "Claude" : f.provider)} title="Open Settings → Providers, then Retry" className={`my-1 ml-1 ${quietButton}`}>{WAY_OUT[f.need]}</button>}
              {use && <span className="my-1">{use}</span>}
              {onChooseModel && !f.cut && !busy && index === lastReply && <button onClick={onChooseModel} title="Choose another model, then Retry" className={textAction}>Change model</button>}
              {f.raw && f.raw.toLowerCase() !== f.text.toLowerCase() && <button onClick={() => setRaw(!raw)} aria-expanded={raw} className={textAction}>{raw ? "Hide" : "Show"} its reply <ChevronRight size={12} strokeWidth={1.5} aria-hidden="true" className={`inline-block align-[-1px] transition-transform duration-150 ${raw ? "rotate-90" : ""}`} /></button>}
            </div>
            {raw && <pre className="mt-1.5 max-h-48 overflow-auto whitespace-pre-wrap break-all rounded-md bg-field px-2.5 py-2 font-mono text-[11.5px] text-muted">{f.raw}</pre>}
          </div>
          {onRetry && index === lastReply && <button disabled={busy} onClick={onRetry} title="Run this turn again: the error makes way for the new reply"
            className={`flex flex-none items-center gap-1.5 ${quietButton}`}><RotateCcw size={12} strokeWidth={1.75} />Retry</button>}
        </div>
      </div>
    )}
  </>;
}

export function MessageChange({ message: m }: { message: Message }) {
  const { busy, onDiff, onUndo, onRedo, onReview } = useTranscript();
  // (while it runs the live status says so)
  if (m.role === "agent" && !m.change && m.checked && m.checked.state !== "running") return (
    <div className="mt-1 rounded-lg border border-line bg-card"><CheckRow c={m.checked} />
      {m.checked.whole && <div className="border-t border-line-soft px-3 py-[7px] text-[12px] text-muted"><Whole w={m.checked.whole} /></div>}</div>);
  return m.role === "agent" && m.change ? <ChangeCard change={m.change} checked={m.checked} busy={busy} onDiff={onDiff} onUndo={onUndo} onRedo={onRedo} onReview={onReview} /> : null;
}

/** Copies an answer's text as markdown (DeepSeek Harness puts copy under each answer; tazuna had only selecting it). */
function CopyAnswer({ text }: { text: string }) {
  const [done, copy] = useCopy("Could not copy the answer. Select it and copy manually.");
  return (
    <button onClick={() => copy(text)} title="Copy the answer (markdown)" className="inline-flex min-h-6 items-center rounded px-1.5 hover:bg-hover hover:text-ink"><CopyWords done={done != null} /></button>
  );
}

/** The image files an answer only names (`out/chart.png` in code marks), shown under it: up to four, each only if it is there
 * to read; one put into the answer as a picture stands where it is (Pictures.tsx). A click opens the viewer, on all of the
 * answer's pictures. Until desktop 0.1.87 a picture the agent made was a line of path. */
export function MessageImages({ message: m }: { message: Message }) {
  const { onImage } = useTranscript();
  const prose = m.role === "agent" ? m.prose.join("\n") : "";
  const paths = [...new Set([...prose.matchAll(/`([^`\s]+\.(?:png|jpe?g|gif|webp|svg))`/gi)].map((x) => x[1]).filter((p) => !/^(https?|data):/.test(p) && !elsewhere(p) && !prose.includes(`](${p})`)
    // (one a model made here stands in its card already)
    && !(m.role === "agent" && m.made?.some((x) => x.m.put === p))))].slice(0, 4);
  const [got, setGot] = useState<Record<string, string>>({}), [show, setShow] = useState<{ pics: Pic[]; at: number } | null>(null);
  useEffect(() => { for (const p of paths) if (onImage && !got[p]) onImage(p).then((src) => setGot((g) => ({ ...g, [p]: src }))).catch(() => {}); }, [paths.join("|")]);
  const shown = paths.filter((p) => got[p]);
  if (!shown.length) return null;
  return (
    <div className="mt-1 flex flex-wrap gap-2">
      {shown.map((p) => (
        <button key={p} onClick={(e) => setShow(answerPics(e.currentTarget))} data-pic={p} data-name={p} title="Show it larger" aria-label={`${p}: show it larger`}
          className="overflow-hidden rounded-lg border border-line bg-card p-0 text-left hover:border-line-strong">
          <img src={got[p]} alt={p} className="block max-h-[180px] max-w-[320px] object-contain" />
          <span className="block truncate border-t border-line-soft px-2 py-1 font-mono text-[11.5px] text-faint">{p}</span>
        </button>
      ))}
      {show && <Viewer {...show} onClose={() => setShow(null)} />}
    </div>
  );
}

/** The sounds an answer only names (`out/theme.wav` in code marks), under it on one card as its pictures are: up to four, each
 * only if it is there. One that plays in the answer (Sounds.tsx), or that its own card put there, does so once. */
export function MessageSounds({ message: m }: { message: Message }) {
  const from = useContext(PicturesCtx), canPeek = useContext(MarkdownPeekCtx), box = useRef<HTMLDivElement>(null), here = useRef(true);
  const prose = m.role === "agent" ? m.prose.join("\n") : "";
  const paths = !from?.sound ? [] : [...new Set([...prose.matchAll(/`([^`\n]+)`/g)].map((x) => x[1]).filter((p) => SOUND.test(p) && !/[*{}<>|]|^(https?|data):/.test(p) && !elsewhere(p) && !prose.includes(`](${p})`)
    && !(m.role === "agent" && m.made?.some((x) => x.m.put === p))))].slice(0, 4);
  // (read once, to see that it is there and to play it: a copy each time, as unpacking takes the bytes)
  const [got, setGot] = useState<Record<string, ArrayBuffer>>({}), [near, setNear] = useState(false);
  useEffect(() => { here.current = true; return () => { here.current = false; }; }, []);
  useNear(box, paths.length > 0 && !near, () => setNear(true));
  useEffect(() => { if (near) for (const p of paths) if (!got[p]) from!.sound!(p).then((b) => { if (here.current) setGot((g) => ({ ...g, [p]: b })); }, () => {}); }, [near, paths.join("|")]);
  const there = paths.filter((p) => got[p]), source = useMemo(() => ({ ...from!, sound: async (p: string) => got[p].slice(0) }), [from, got]);
  if (!paths.length) return null;
  return <div ref={box}>{there.length > 0 && <PicturesCtx.Provider value={source}><div className="prose-answer"><Sounds list={there.map((target) => ({ alt: "", target }))}
    onOpen={canPeek ? (path) => window.dispatchEvent(new CustomEvent("tazuna-peek", { detail: { path } })) : undefined} /></div></PicturesCtx.Provider>}</div>;
}

/** A turn that gave no answer and cost nothing has no receipt ("$0 | 0 s" under a failed attempt). */
const hasReceipt = (m: Message) => m.role === "agent" && !!m.meta && (!!m.prose.join("\n\n") || !!m.meta.in || !!m.meta.out || (m.meta.cost ?? 0) > 0);

export function MessageMeta({ message: m, index }: { message: Message; index?: number }) {
  const { busy, onSendToAgent, lastChatReceipt, askedOf } = useTranscript();
  const [open, setOpen] = useState(false);
  const [body, toggle] = useFold(open, setOpen);
  // the slip opens into view (under the last answer it opened below the message box's edge)
  const line = useRef<HTMLDivElement>(null);
  // (once it has unfolded: asked for while its height is still 0, only its top came into view)
  useEffect(() => { if (!open) return; const t = setTimeout(() => body.current?.scrollIntoView({ block: "nearest", behavior: still() ? "auto" : "smooth" }), still() ? 0 : 200); return () => clearTimeout(t); }, [open]);
  if (m.role !== "agent" || !m.meta || !hasReceipt(m)) return null;
  const text = m.prose.join("\n\n"), a = m.meta;
  // in a plain chat the last answer keeps its line and older ones show theirs on hover or focus, as their actions do
  // (design review 13, D3 of mockups/v10.html: every chat answer's numbers read as noise); an agent's run keeps it, its
  // cost is the work's
  // (a reply with no words, a /compact's, has no gap under it to lie in: its line stays in the flow, or it lay over the next
  // message on hover)
  const quiet = m.chat && !!text.trim() && index !== lastChatReceipt && !open;
  return (
    // the answer's receipt: one faint line, always there (design review 11, variant A of mockups/v8.html; until then its
    // numbers showed on the answer's hover only), a click unfolds every model call and what it cost. Copy stays on hover
    // and on the keyboard's focus.
    // a hidden one takes no room: it lies in the gap under the answer and shows there, nothing moving (it kept its row, and
    // the space over the next message was 54 px, not 22: design review 14)
    <div ref={line} className={`scroll-mb-3 text-[12px] tabular-nums text-faint ${quiet ? "absolute inset-x-7 top-full opacity-0 transition-opacity group-focus-within:opacity-100 group-hover:opacity-100" : "mt-2"}`}>
      <div className="flex items-center">
        <button onClick={toggle} aria-expanded={open} title={`The receipt: every model call of this reply and what it cost${a.cost != null && usd(a.cost) !== usdExact(a.cost) ? ` (${usdExact(a.cost)})` : ""}`}
          // its parts wrap whole on a narrow column, never inside one (review 16: the side chat's read "3.4k / in", "(96.6% / cached)")
          className="-ml-1.5 inline-flex min-w-0 items-start whitespace-nowrap rounded-md px-1.5 py-0.5 text-left hover:bg-hover hover:text-ink-2">
          <ChevronRight size={12} strokeWidth={1.5} aria-hidden="true" className={`mr-1.5 mt-[3px] flex-none transition-transform duration-150 ${open ? "rotate-90" : ""}`} />
          <WrapParts items={[
            // what a compaction's turn paid for, said first: its line was "$0.344 | 1 min 2 s" alone (the user, 2026-12-01)
            a.compaction === "only" && <span className="text-muted">Compacting the conversation</span>,
            // a plan without a reference price: no "$0" (the user, 2026-11-25)
            <span className="font-medium text-muted">{refless(a.billing) ? "not billed" : priceSaid(a.billing?.plan ? ownOf(a) : a.cost == null ? null : a.cost - onPlanToo(a), nearOf(a))}{a.billing?.plan && !refless(a.billing) && " at API prices, not billed"}</span>,
            // on a plan, what a listener and subagents on other models were paid beside it (a provider's turn has it in its
            // sum); and the other way round, what subagents used of the Claude plan
            !!a.billing?.plan && asideOf(a) > 0 && <>{usdExact(asideOf(a))} {[a.heard?.length && "for listening", a.helped?.some((h) => !h[2]) && "for subagents"].filter(Boolean).join(" and ")}</>,
            !a.billing?.plan && onPlanToo(a) > 0 && <>{usdExact(onPlanToo(a))} of subagents not billed</>,
            // (nothing cached, a conversation's first call: no "(0% cached)")
            !!a.in && <>{tok(a.in)} in{a.cachedPct != null && a.cachedPct > 0 && <span className="ml-1">({pctText(a.cachedPct)}% cached)</span>}</>,
            !!a.in && <>{tok(a.out ?? 0)} out</>,
            dur(a.secs),
            // when it ended, on the app's one clock, its date where not today (the user, 2026-12-09)
            a.endedAt != null && <time dateTime={new Date(a.endedAt).toISOString()} title={exactly(a.endedAt)}>{timeName(a.endedAt / 1000)}</time>,
            // compacted by itself mid-turn: part of the cost went there
            a.compaction === "also" && "includes compacting",
          ]} />
        </button>
        <span className="flex-1" />
        {text && <span className="inline-flex gap-1 opacity-0 transition-opacity focus-within:opacity-100 group-hover:opacity-100">
          {/* a plain chat's answer: the agent can take its question (it has a shell and the web) */}
          {m.chat && m.ask && onSendToAgent && <button disabled={busy} onClick={() => onSendToAgent(m.ask!)} title="Ask the agent instead: it can run commands and read the web"
            className="inline-flex items-center gap-1 rounded px-1 hover:bg-hover hover:text-ink disabled:opacity-50"><SquareTerminal size={12} strokeWidth={1.5} />Send to agent</button>}
          <CopyAnswer text={text} /></span>}
      </div>
      {open && <div ref={body} className="scroll-mb-10 pb-1 pt-2"><AnswerSlip meta={a} tools={m.tools} toolsSaid={workSummary(m.tools ?? [])} asked={index == null ? undefined : askedOf?.(index)} /></div>}
    </div>
  );
}

/** A check, run bundled (the file reaches a `.md` import tsx cannot load): esbuild with `--loader:.md=text`, then node. */
export async function demo() {
  const { renderToStaticMarkup: html } = await import("react-dom/server");
  const must = (ok: unknown, what: string) => { if (!ok) throw new Error(`transcript: ${what}`); };
  // a held message's Send now says "Stopping…" once your stop went, until the reply ends (a stop of 8.7 s looked like clicks
  // that did nothing, 2026-12-12); it stays a button: a click again stops at once
  const held = (stopping: boolean) => html(<TranscriptCtx.Provider value={{ busy: true, stopping, onSendNow: () => {} }}>
    <UserMessage message={{ role: "user", text: "and progress of the runs?", queued: true, held: true }} /></TranscriptCtx.Provider>);
  must(held(false).includes(">Send now</button>") && !held(false).includes("Stopping"), "Send now");
  must(/<button[^>]*>Stopping…<\/button>/.test(held(true)) && !held(true).includes(">Send now<") && !/<button[^>]*disabled[^>]*>Stopping/.test(held(true)), "Stopping…");
  // another seed is another run, a program's version is not; what tazuna refused for you is no "declined" of yours (review 55)
  const ran = (command: string, more: Partial<ToolStep> = {}): ToolStep => ({ kind: "tool", name: "Bash", verb: "Ran", target: command, secs: 0, ok: true, input: { command }, ...more });
  must(!sameRun(ran("SEED=1 npm test"), ran("SEED=2 npm test")) && !sameRun(ran("./day1"), ran("./day2")) && sameRun(ran("python -m pytest"), ran("cd /p && python3 -m pytest 2>&1 | tail -5")), "the same run");
  const page = (on: string, o: Partial<ToolStep> = {}): ToolStep => ({ verb: "On the page:", target: on, secs: 1, ok: true, kind: "tool", name: "mcp__tazuna_window__browser", input: { do: [{ do: "open", on }, { do: "look" }] }, result: `1. opened ${on}\n2. looked`, ...o });
  must(workSummary([page("a.example"), page("www.a.example/two"), page("b.example/x"), page("c.example", { result: "1. open: c.example could not be reached.\n(not done after that: look)", ok: false })]) === "opened 2 sites", "each site once, only those that opened");
  must(workSummary([page("a.example")]) === "used the browser", "one is no number");
  must(workSummary([ran("ls"), ran("rm -rf a", { ok: false, declined: true, refused: true }), ran("rm b", { ok: false, declined: true })]) === "ran 1 command, declined 1, refused 1", "refused in the fold's words");
  console.log("transcript ok");
}
