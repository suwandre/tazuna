import { CalendarClock, Check, ChevronLeft, CircleAlert, Clock, Copy, Ellipsis, FolderOpen, GitBranch, MessageCircle, Play, Plus, Shield, Square, Trash2 } from "lucide-react";
import { createContext, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { KINDS, MAYS, STARTS, clock, daysWords, kindWords, monthDay, nameFrom, nextOf, soon, timeSaid, whenOf, whenWords, type AutoRun, type Automation, type Automations, type Draft, type May, type OnlyIf, type When } from "../lib/automations";

import type { ModelChoice, Models } from "../lib/tazuna";
import { capital, modelLabel, usd } from "../lib/types";
import { jobOf, JobsCtx, modelOf, priceOf } from "../lib/making";
import { accentButton, CheckRow, menuItem, menuRow, MenuRule, PopMenu, quietButton, Switch } from "./Controls";
import { Mark } from "./Mark";
import { Menu, ModelPicker } from "./ModelPicker";
import { Sep } from "./Sep";
import { SidebarCtx } from "./Sidebar";

// Automations: messages that send themselves. A pane over the conversation as the review is, with two pages: all of them,
// and one. There is no form: what it does is a message box as everywhere, and when, where and how it runs is one sentence
// under it, whose words are its controls. The same sentence says it back, so nothing has to be looked up twice.

export type Place = { label: string; hint: string; path: string | null; git?: boolean };
/** What the page opens on: one of them, or a message to send later (`talk`: the conversation it was written in). */
export type AutoStart = { id?: string; draft?: Draft; talk?: Draft["talk"] };
type Page = { id: string } | { draft: Draft; talk?: Draft["talk"] } | null;

/** The sidebar's entry: how many results wait unread, the live dot while one runs. */
export const AutomationsCtx = createContext<{ open?: () => void; shown?: boolean; unread?: number; running?: boolean }>({});
export function AutomationsButton() {
  const { open, shown, unread, running } = useContext(AutomationsCtx), { onNewChat, far } = useContext(SidebarCtx);
  if (!onNewChat || far) return null;
  return (
    <button onClick={open} aria-current={shown ? "page" : undefined} className={`group flex w-full items-center gap-2 rounded-md px-[9px] py-[7px] text-left text-ink transition-colors ${shown ? "bg-selected" : "hover:bg-hover"}`}>
      <CalendarClock size={16} strokeWidth={1.5} className="flex-none text-muted" />{(running || !!unread) && <b aria-hidden="true" className={`tz-qbadge ${running ? "running" : ""}`} />}<span className="flex-1">Automations</span>
      {running ? <span title="One is running" className="size-1.5 rounded-full bg-live" /> : unread ? <span title={`${unread} new result${unread === 1 ? "" : "s"}`} className="text-[11.5px] tabular-nums text-live-ink">{unread} new</span> : null}
    </button>
  );
}

const col = "mx-auto w-full max-w-[756px] px-7";
const head = "flex items-baseline gap-3 border-b border-line pb-2 text-[13px] font-medium text-ink-2";
const draftOf = ({ name, prompt, dir, talk, when, only_if, may, model, effort, url, key_env }: Automation): Draft => ({ name, prompt, dir, talk, when, only_if, may, model, effort, url, key_env });

export function AutomationsView({ data, start, models, places, onModels, onClose, onSave, onOn, onRun, onTry, onStop, onRemove, onClosed, onOpenRun }: {
  data: Automations | null; models: Models | null; places: Place[]; onModels: () => void;
  /** opened with a message to repeat, or on one automation */
  start?: AutoStart;
  onClose: () => void; onSave: (id: string | null, d: Draft, on: boolean) => void; onOn: (id: string, on: boolean) => void;
  onRun: (a: Automation) => void; onStop: (a: Automation, r: AutoRun) => void;
  /** a new one kept switched off and run once: its id */
  onTry: (d: Draft) => Promise<string | undefined>; onRemove: (id: string) => void; onClosed: (on: boolean) => void; onOpenRun: (a: Automation, r: AutoRun) => void;
}) {
  const pane = useRef<HTMLElement>(null), current = models?.choices.find((c) => c.current);
  const blank = (over: Partial<Draft> = {}): Draft => ({ name: "", prompt: "", dir: places.find((p) => p.path)?.path ?? null, talk: null, when: { kind: "weekday", time: "09:00" }, only_if: null, may: "read",
    model: current?.model ?? "claude-opus-5-6", effort: current?.effort ?? "low", url: current?.url ?? null, key_env: current?.key_env ?? null, ...over });
  const [asked, setPage] = useState<Page>(() => (start?.id ? { id: start.id } : start?.draft ? { draft: start.draft, talk: start.talk } : null));
  const one = asked && "id" in asked ? data?.list.find((a) => a.id === asked.id) ?? null : null, list = data?.list ?? [];
  // (deleted meanwhile, in another window: the list)
  const page = asked && "id" in asked && !one ? null : asked;
  const back = () => (page ? setPage(null) : onClose());
  // the keyboard stays in the page: when it opens, and when what had the focus is gone ("Save" once it is saved). A field
  // that took it by itself keeps it
  const opened = useRef(false);
  useEffect(() => {
    const first = !opened.current; opened.current = true;
    // (after a menu that closed has given it back to its word)
    queueMicrotask(() => { const on = document.activeElement; if (!pane.current?.contains(on) && (first || on === document.body)) pane.current?.focus({ preventScroll: true }); });
  });
  const [menu, setMenu] = useState<{ x: number; y: number } | null>(null), more = useRef<HTMLButtonElement>(null);
  return (
    <section ref={pane} tabIndex={-1} aria-label="Automations" className="tz-enter absolute inset-0 z-20 flex min-h-0 flex-col bg-main outline-none"
      onKeyDown={(e) => { if (e.key === "Escape" && !e.defaultPrevented) { e.preventDefault(); e.stopPropagation(); back(); } }}>
      <div data-tauri-drag-region="deep" className="flex h-[calc(40*var(--tz-pt)+1px)] flex-none items-center gap-2.5 border-b border-line-soft pl-[max(12px,var(--tz-lights,0px))] pr-4">
        <button onClick={back} title={page ? "All automations (Esc)" : "Back to the conversation (Esc)"} className="flex min-h-7 flex-none items-center gap-1.5 rounded-md px-2 py-1 text-[12.5px] text-muted hover:bg-hover hover:text-ink">
          <ChevronLeft size={14} strokeWidth={1.5} />{page ? "Automations" : "Conversation"}<kbd className="rounded-[5px] border border-line px-[5px] font-mono text-[11px] text-faint">Esc</kbd></button>
        {/* one's own page has its name in it, large */}
        {!page && <span className="h-4 w-px bg-line-strong" aria-hidden="true" />}
        <h1 className={page ? "sr-only" : "min-w-0 flex-1 truncate font-medium"}>{!page ? "Automations" : one ? one.name : "New automation"}</h1>{page && <span className="flex-1" />}
        {!page && list.length > 0 && <button onClick={() => setPage({ draft: blank() })} className={`${accentButton} flex flex-none items-center gap-1.5`}><Plus size={13} strokeWidth={2} />New automation</button>}
        {one && <>
          <button ref={more} title="More" aria-label="More" aria-haspopup="menu" onClick={(e) => { const r = e.currentTarget.getBoundingClientRect(); setMenu(menu ? null : { x: r.right - 200, y: r.bottom + 6 }); }}
            className="grid size-7 place-items-center rounded-md text-muted hover:bg-hover hover:text-ink"><Ellipsis size={16} strokeWidth={1.5} /></button>
          {menu && <PopMenu at={menu} anchor={more.current} label={one.name} onClose={() => setMenu(null)}>
            <button role="menuitem" className={menuItem} onClick={() => { setMenu(null); setPage({ draft: { ...draftOf(one), name: `${one.name} 2` } }); }}><Copy size={14} strokeWidth={1.5} className="text-muted" />Duplicate</button>
            <MenuRule />
            <button role="menuitem" className={menuItem} onClick={() => { setMenu(null); setPage(null); onRemove(one.id); }}><Trash2 size={14} strokeWidth={1.5} className="text-muted" />Delete</button>
          </PopMenu>}
        </>}
      </div>
      <div className="tz-doc-edges relative flex min-h-0 flex-1 flex-col">
        <div className="tz-scroller tz-tiles min-h-0 flex-1 overflow-auto py-10">
          {page ? <One key={"id" in page ? page.id : "new"} saved={one} draft={"draft" in page ? page.draft : one ? draftOf(one) : blank()} talk={"draft" in page ? page.draft.talk ?? page.talk : one?.talk} models={models} places={places} closed={data?.closed ?? null} onModels={onModels} onClosed={onClosed}
            onSave={(d, on) => { onSave(one?.id ?? null, d, on); if (!one) setPage(null); }} onRun={(d) => { if (one) onRun(one); else onTry(d).then((id) => { if (id) setPage({ id }); }); }} onOn={(on) => one && onOn(one.id, on)} onStop={(r) => one && onStop(one, r)} onOpenRun={(r) => one && onOpenRun(one, r)} />
          : !data ? null : list.length ? <All data={data} places={places} onOpen={(id) => setPage({ id })} onOn={onOn} onClosed={onClosed} />
          : <None onPick={(d) => setPage({ draft: blank(d) })} />}
        </div>
      </div>
    </section>
  );
}

/** Before the first one: what it is for, and four to begin with. */
function None({ onPick }: { onPick: (d: Partial<Draft>) => void }) {
  return (
    <div className={`${col} pt-[6vh]`}>
      <div className="flex justify-center"><Mark size={40} /></div>
      <h2 className="mt-4 text-center font-prose text-[clamp(26px,3vw,34px)] leading-tight tracking-[-0.025em] text-ink">What should run by itself?</h2>
      <p className="mx-auto mt-2 max-w-[52ch] text-center text-[13px] text-muted">A message that sends itself when it is time. Each run is a conversation you can open and go on with.</p>
      <div className="mt-7 grid grid-cols-1 gap-3 sm:grid-cols-2">
        {STARTS.map((s) => (
          <button key={s.name} onClick={() => onPick({ name: s.name, prompt: s.prompt, when: s.when, only_if: s.only_if, may: s.may })} className="rounded-lg border border-line bg-card px-4 py-3 text-left hover:bg-hover">
            <span className="block font-medium text-ink">{s.name}</span><span className="mt-0.5 block text-[12.5px] text-muted">{s.about}</span>
            <span className="mt-2 block text-[11.5px] text-faint">{whenWords(s.when)}</span>
          </button>
        ))}
      </div>
      <div className="mt-5 text-center"><button onClick={() => onPick({})} className={quietButton}>Start from nothing</button></div>
    </div>
  );
}

const placeOf = (places: Place[], dir: string | null) => places.find((p) => p.path === dir)?.label ?? (dir ? dir.split(/[\\/]/).pop()! : "Chat");

/** Over a conversation's box: its messages that wait for their time. */
export function Later({ list, onNow, onChange, onRemove }: { list: Automation[]; onNow: (a: Automation) => void; onChange: (a: Automation) => void; onRemove: (a: Automation) => void }) {
  const act = "flex-none rounded px-1 text-[12px] text-muted hover:text-ink";
  return (
    <div role="group" aria-label="Messages sent later" className="mx-auto w-full max-w-[756px] px-7">
      {list.map((a) => (
        <div key={a.id} className="mb-1.5 flex items-center gap-2 px-4 text-[12.5px]">
          <Clock size={13} strokeWidth={1.5} className="flex-none text-muted" />
          <button onClick={() => onChange(a)} title="Change when it goes" className="flex-none rounded tabular-nums text-ink-2 hover:underline">{a.when.kind === "reset" ? "When the limit resets" : a.next ? capital(soon(a.next)) : whenWords(a.when)}</button>
          <span className="min-w-0 flex-1 truncate text-muted" title={a.prompt}>{a.prompt}</span>
          <button onClick={() => onNow(a)} className={act}>Send now</button>
          <button onClick={() => onRemove(a)} title="Back into the box" className={act}>Take back</button>
        </div>
      ))}
    </div>
  );
}

/** All of them: what each is, how it went last, when it is next. */
function All({ data, places, onOpen, onOn, onClosed }: { data: Automations; places: Place[]; onOpen: (id: string) => void; onOn: (id: string, on: boolean) => void; onClosed: (on: boolean) => void }) {
  // the next one first, then those without a time, then the ones that are off: as the page opens or a new one comes. Until
  // then each keeps its place: one turned off went down at once, and a second press there turned off another (review 55)
  const order = useRef<string[]>([]);
  const list = useMemo(() => {
    const all = [...data.list].sort((a, b) => (a.on ? a.next ?? 9e11 : 9e12) - (b.on ? b.next ?? 9e11 : 9e12) || a.name.localeCompare(b.name)), at = (a: Automation) => order.current.indexOf(a.id);
    if (all.some((a) => at(a) < 0)) order.current = all.map((a) => a.id);
    return all.sort((a, b) => at(a) - at(b));
  }, [data.list]);
  return (
    <div className={col}>
      <div className="divide-y divide-line-soft overflow-hidden rounded-lg border border-line bg-card">
        {list.map((a) => {
          const last = a.runs[0];
          return (
            <div key={a.id} className="relative px-4 py-3.5 hover:bg-hover">
              {/* the whole row opens it; the switch stands over it. It lies over the words: a background of its own on hover would cover them */}
              <button onClick={() => onOpen(a.id)} aria-label={a.name} className="absolute inset-0 outline-offset-[-2px] hover:bg-transparent" />
              <div className="flex items-center gap-3.5">
                <span className={`min-w-0 flex-1 truncate font-medium ${a.on ? "text-ink" : "text-muted"}`}>{a.name}</span>
                <span className="flex-none text-[12.5px] tabular-nums text-muted">{!a.on ? "Off" : a.next ? capital(soon(a.next)) : a.when.kind === "reset" ? "At the reset" : "Over"}</span>
                <span className="relative flex flex-none"><Switch label={`${a.name}: on`} on={a.on} onChange={(on) => onOn(a.id, on)} /></span>
              </div>
              <div className={a.on ? "" : "opacity-70"}>
                <div className="mt-0.5 flex items-center truncate text-[12.5px] text-muted"><span className="truncate">{whenWords(a.when)}</span><Sep /><span className="truncate">{a.talk ? `“${a.talk.title}”` : placeOf(places, a.dir)}</span></div>
                {last && <div className="mt-2 flex items-baseline gap-2 text-[12.5px]"><Sign run={last} /><span className="flex-none tabular-nums text-faint">{capital(soon(last.at))}</span>
                  <span className={`min-w-0 truncate ${last.how === "failed" ? "text-bad" : last.unread ? "text-ink" : "text-muted"}`}>{line(last)}</span></div>}
              </div>
            </div>
          );
        })}
      </div>
      <div className="mt-6 flex items-center gap-4 px-4">
        <div className="min-w-0 flex-1"><div className="text-[13px] font-medium text-ink">Run while tazuna is closed</div>
          <div className="mt-0.5 max-w-[60ch] text-[12px] leading-relaxed text-muted">Your computer starts tazuna when one is due, and it ends after the run. Nothing stays running in between. Asleep at the time? It runs once when your computer wakes.</div></div>
        <Switch label="Run while tazuna is closed" on={data.closed === true} onChange={onClosed} />
      </div>
    </div>
  );
}

/** A run's mark: a dot for a result not read yet, the red sign for one that failed, a tick or nothing for the rest. */
function Sign({ run }: { run: AutoRun }) {
  const box = "flex h-[1.5em] w-3.5 flex-none items-center justify-center self-start";
  if (run.how === "running") return <span className={box}><Mark size={14} motion="write" /></span>;
  if (run.how === "failed") return <span className={`${box} text-bad`}><CircleAlert aria-label="Failed" size={14} strokeWidth={1.75} /></span>;
  if (run.unread) return <span className={box}><span aria-label="New" className="size-[7px] rounded-full bg-live" /></span>;
  return run.how === "done" ? <span className={`${box} text-faint`}><Check aria-hidden="true" size={14} strokeWidth={1.75} /></span> : <span className={box}><span aria-hidden="true" className="h-px w-2 bg-control" /></span>;
}
const line = (r: AutoRun) => (r.how === "skipped" ? `Skipped: ${r.line}` : r.how === "quiet" ? "Nothing to report" : r.how === "running" ? "Working" : r.line);

/** One automation: its message, its sentence, and under them how it went. A new one is the same page, empty. */
function One({ saved, draft, talk, models, places, closed, onModels, onClosed, onSave, onRun, onOn, onStop, onOpenRun }: { saved: Automation | null; draft: Draft; talk?: Draft["talk"]; models: Models | null; places: Place[]; closed: boolean | null; onModels: () => void; onClosed: (on: boolean) => void;
  onSave: (d: Draft, on: boolean) => void; onRun: (d: Draft) => void; onOn: (on: boolean) => void; onStop: (r: AutoRun) => void; onOpenRun: (r: AutoRun) => void }) {
  const [d, setD] = useState(draft), set = (p: Partial<Draft>) => setD((x) => ({ ...x, ...p }));
  const changed = !!saved && JSON.stringify(d) !== JSON.stringify(draftOf(saved)), name = d.name.trim() || nameFrom(d.prompt), next = nextOf(d.when), running = saved?.runs.some((r) => r.how === "running");
  const ready = d.prompt.trim() && (d.when.kind !== "once" || next) && (d.only_if?.kind !== "command" || d.only_if.command.trim()) && (d.only_if?.kind !== "decide" || (d.only_if.command.trim() && d.only_if.question.trim()));
  const save = () => ready && onSave({ ...d, name: name || "Automation" }, saved?.on ?? true);
  return (
    <div className={col} onKeyDown={(e) => { if ((e.metaKey || e.ctrlKey) && (e.key === "Enter" || e.key.toLowerCase() === "s")) { e.preventDefault(); if (!saved || changed) save(); } }}>
      <input aria-label="Name" value={d.name} placeholder={nameFrom(d.prompt) || "New automation"} onChange={(e) => set({ name: e.target.value })} spellCheck={false}
        className="tz-auto-name mb-3 w-full bg-transparent font-prose text-[26px] leading-tight tracking-[-0.02em] text-ink outline-none placeholder:text-faint" />
      <div className="rounded-xl border border-line-strong bg-card shadow-composer focus-within:border-typing">
        <textarea aria-label="What it should do" autoFocus={!saved && !d.prompt} value={d.prompt} onChange={(e) => set({ prompt: e.target.value })} placeholder="What should it do each time? It can use the project's files, commands and the web."
          className="block min-h-[84px] w-full resize-none bg-transparent px-5 pb-2 pt-4 leading-[1.6] text-ink outline-none [field-sizing:content] placeholder:text-faint" />
        <Sentence asked={saved?.month.asked} d={d} set={set} talk={talk} models={models} places={places} onModels={onModels} />
      </div>
      <div className="mt-3 flex min-h-8 items-center gap-2 pl-5">
        {/* its one switch, by the words that say what it does: one stood in the header and a "Turn on" here (review 55) */}
        {saved && <span className="mr-1 flex flex-none"><Switch label={`${saved.name}: on`} on={saved.on} disabled={!saved.on && !ready} onChange={onOn} /></span>}
        <p className="min-w-0 flex-1 text-[12.5px] text-muted">
          {d.when.kind === "once" && !next ? <span className="text-bad">That time has passed.</span> : d.when.kind === "reset" ? "Waits for your plan's next 5 hours." : next && <>{saved && !saved.on ? "Off. It would go " : "Next: "}<span className="tabular-nums text-ink">{soon(next.getTime() / 1000)}</span></>}
          {closed !== true && (!saved || saved.on) && <>, if tazuna is open. <button onClick={() => onClosed(true)} className="rounded text-accent-ink underline decoration-1 underline-offset-2 hover:decoration-2">Run it when closed too</button></>}
        </p>
        {!changed && <button disabled={!ready || running} onClick={() => onRun({ ...d, name: name || "Automation" })} title={running ? "It is at work" : saved ? "Run it once, now" : "One run now, to see what comes back. It stays off until you turn it on"} className={`${quietButton} flex items-center gap-1.5`}><Play size={12} strokeWidth={1.75} />{saved ? "Run now" : "Try it"}</button>}
        {saved && changed && <button onClick={() => setD(draftOf(saved))} className={quietButton}>Discard</button>}
        {(!saved || changed) && <button disabled={!ready} onClick={save} className={accentButton}>{saved ? "Save" : "Turn on"}</button>}
      </div>
      {saved && <Runs a={saved} onOpen={onOpenRun} onStop={onStop} />}
    </div>
  );
}

/** A word of the sentence that opens its choices. Ink over a dashed line: a control that reads as text. */
const word = "tz-word cursor-pointer whitespace-nowrap";
function Word({ label, about, children }: { label: ReactNode; about: string; children: (close: () => void) => ReactNode }) {
  const [open, setOpen] = useState(false);
  return (
    <span className="relative inline-block font-prose">
      <button type="button" tabIndex={0} aria-haspopup="menu" aria-expanded={open} title={about} onClick={() => setOpen(!open)} className={word}>{label}</button>
      {/* right beside its button, which it is placed by (usePlace); in the window's type: .tz-word ~ .tz-pop */}
      {open && children(() => setOpen(false))}
    </span>
  );
}
/** A day or a time of the sentence. It reads as the words around it and is the system's own field while it is edited: each
 *  system keeps other room in one, and has its own idea of am and pm. */
function Field({ type, value, said, about, onPick }: { type: "date" | "time"; value: string; said: string; about: string; onPick: (v: string) => void }) {
  return (
    <span className="tz-field">
      <span aria-hidden className={word}>{said}</span>
      <input type={type} aria-label={about} title={about} value={value} onChange={(e) => e.target.value && onPick(e.target.value)} className={word}
        onClick={(e) => { if (type === "date") try { e.currentTarget.showPicker(); } catch { /* the field alone */ } }} />
    </span>
  );
}
/** Its choices, one of them on: each with a line of what it means. */
function Choices<T>({ value, options, onPick, onClose, width = 290 }: { value: T; options: { v: T; label: ReactNode; about?: string; icon?: ReactNode; off?: string; tint?: boolean }[]; onPick: (v: T) => void; onClose: () => void; width?: number }) {
  return (
    <Menu onClose={onClose} width={width}>
      {options.map((o, i) => (
        <button key={i} role="menuitemradio" aria-checked={o.v === value} disabled={!!o.off} onClick={() => { onClose(); onPick(o.v); }} className={`${menuRow} items-start py-[6px]`}>
          <span className="mt-0.5 w-3.5 flex-none text-accent">{o.v === value && <Check size={14} strokeWidth={1.75} />}</span>
          <span className="min-w-0 flex-1"><span className={`flex items-center gap-1.5 ${o.off ? "" : o.tint ? "text-warn" : "text-ink"}`}>{o.icon}{o.label}</span>{(o.off || o.about) && <span className="block text-[11.5px] text-faint">{o.off ?? o.about}</span>}</span>
        </button>
      ))}
    </Menu>
  );
}

/** The place that is a conversation: no folder has this path. */
const HERE = "\n";
type Decide = Extract<OnlyIf, { kind: "decide" }>;
function Sentence({ d, set, talk, models, places, onModels, asked }: { asked?: Automation["month"]["asked"]; d: Draft; talk?: Draft["talk"]; set: (p: Partial<Draft>) => void; models: Models | null; places: Place[]; onModels: () => void }) {
  const w = d.when, git = d.dir !== null && places.find((p) => p.path === d.dir)?.git !== false;
  const choice = models?.choices.find((c) => c.model === d.model && (c.url ?? null) === (d.url ?? null)), when = (p: Partial<When>) => set({ when: { ...w, ...p } as When });
  // (no core has this job yet: the choice is there once one does, since Settings has nothing to pick before)
  const judge = jobOf(useContext(JobsCtx), "decide"), small = modelOf(judge);
  const only = d.only_if?.kind ?? "every", may = MAYS.find(([m]) => m === d.may)!;
  return (
    <div className="border-t border-line-soft px-5 pb-4 pt-3">
      <p className="font-prose text-[17px] leading-[1.95] text-ink-2">
        <Word label={kindWords(w.kind)} about="How often">{(close) => <Choices<When["kind"]> value={w.kind} onClose={close} onPick={(k) => set({ when: whenOf(k, w) })} options={KINDS.map(([v, label, about]) => ({ v, label, about }))} />}</Word>
        {w.kind === "week" && <> on <Word label={daysWords(w.days) || "no day"} about="On which days">{(close) => <Menu onClose={close} width={190}><span className="block px-[5px]">{[1, 2, 3, 4, 5, 6, 7].map((n) => (
          <CheckRow key={n} on={w.days.includes(n)} onChange={() => { const days = w.days.includes(n) ? w.days.filter((x) => x !== n) : [...w.days, n].sort(); if (days.length) when({ days }); }}><span className="text-ink">{daysWords([n])}</span></CheckRow>))}</span></Menu>}</Word></>}
        {w.kind === "month" && <> on the <Word label={monthDay(w.day)} about="On which day">{(close) => <Menu onClose={close} width={252}><span className="grid grid-cols-7 gap-0.5 px-2 py-1">{Array.from({ length: 28 }, (_, i) => i + 1).concat(31).map((n) => (
          <button key={n} aria-pressed={n === w.day} onClick={() => { close(); when({ day: n }); }} className={`h-7 rounded-md text-center text-[12.5px] tabular-nums hover:bg-hover ${n === 31 ? "col-span-3" : ""} ${n === w.day ? "bg-selected font-medium text-ink" : "text-ink-2"}`}>{n === 31 ? "Last day" : n}</button>))}</span></Menu>}</Word></>}
        {w.kind === "once" && <> on <Field type="date" about="On which day" value={dateField(w.at)} said={daySaid(w.at)} onPick={(v) => when({ at: stamp(v, clock(new Date(w.at * 1000))) })} /></>}
        {w.kind === "once" ? <> at <Field type="time" about="At what time" value={clock(new Date(w.at * 1000))} said={timeSaid(new Date(w.at * 1000))} onPick={(v) => when({ at: stamp(dateField(w.at), v) })} /></>
          : "time" in w && <> at <Field type="time" about="At what time" value={w.time} said={timeSaid(new Date(`2026-01-01T${w.time}`))} onPick={(time) => when({ time })} /></>}
        {d.talk ? ", going on with " : d.dir === null ? " as a " : " in "}
        <Word label={d.talk ? <span className="inline-block max-w-[26ch] truncate align-bottom">“{d.talk.title}”</span> : d.dir === null ? "chat" : placeOf(places, d.dir)} about="Where it runs">{(close) => <Choices<string | null> value={d.talk ? HERE : d.dir} onClose={close} onPick={(dir) => (dir === HERE ? set({ talk }) : set({ talk: null, dir, only_if: dir === null && d.only_if?.kind === "commits" ? null : d.only_if, may: dir === null || (d.may === "copy" && places.find((p) => p.path === dir)?.git === false) ? "read" : d.may }))}
          options={[...(talk ? [{ v: HERE, label: <span className="truncate">“{talk.title}”</span>, about: "Goes on with this conversation", icon: <MessageCircle size={13} strokeWidth={1.5} className="flex-none text-muted" /> }] : []), ...places.map((p) => ({ v: p.path, label: <span className="truncate">{p.label}</span>, about: p.hint, icon: p.path ? <FolderOpen size={13} strokeWidth={1.5} className="flex-none text-muted" /> : <MessageCircle size={13} strokeWidth={1.5} className="flex-none text-muted" /> }))]} />}</Word>
        {w.kind !== "once" && w.kind !== "reset" && <>, <Word label={only === "every" ? "always" : only === "commits" ? "only if there are new commits" : only === "decide" ? "only if a small model says yes" : "only if a command succeeds"} about="Whether it is worth a run: looked at first">{(close) => <Choices value={only} onClose={close} width={320}
          onPick={(k) => set({ only_if: k === "every" ? null : k === "commits" ? { kind: "commits" } : k === "decide" ? (d.only_if?.kind === "decide" ? d.only_if : { kind: "decide", command: "", question: "" }) : d.only_if?.kind === "command" ? d.only_if : { kind: "command", command: "" } })}
          options={[{ v: "every", label: "Always" }, { v: "commits", label: "Only if there are new commits", about: "Since its last run. Otherwise skipped, at no cost", off: git ? undefined : "Only in a Git repository" },
            { v: "command", label: "Only if a command succeeds", about: "Your own check, without a model. Otherwise skipped, at no cost" },
            ...(!judge && only !== "decide" ? [] : [{ v: "decide" as const, label: "Only if a small model says yes", about: small ? `${small.name} reads what is new and answers yes or no, ${priceOf(small).toLowerCase()}. Otherwise skipped` : "It reads what is new and answers yes or no. Otherwise skipped", off: small ? undefined : "Pick a model for “Yes or no” in Settings first" }])]} />}</Word></>}
        {". "}
        <span className="whitespace-nowrap">It <Word label={<span className={d.may === "all" ? "text-warn" : undefined}>{may[1]}</span>} about="What it may do while nobody is there">{(close) => <Choices<May> value={d.may} onClose={close} width={320} onPick={(m) => set({ may: m })}
          options={MAYS.map(([v, label, about]) => ({ v, label: capital(label), about, tint: v === "all", off: d.dir === null && (v === "copy" || v === "folder") ? "Only in a project" : v === "copy" && !git ? "Only in a Git repository" : undefined }))} />}</Word></span>
        {/* a conversation goes on with its own model */}
        {!d.talk && <>, with <ModelWord d={d} models={models} choice={choice} onModels={onModels} set={set} /></>}.
      </p>
      {d.only_if?.kind === "decide" && small && <div className="tz-fade mt-2 divide-y divide-line rounded-md bg-field text-[12px] text-muted">
        <label className="flex items-center gap-2.5 px-2.5 py-1.5"><span className="w-[74px] flex-none">It reads</span>
          <input aria-label="A command that prints what is new" spellCheck={false} value={d.only_if.command} placeholder="mail list --unread --since last-run" onChange={(e) => set({ only_if: { ...(d.only_if as Decide), command: e.target.value } })} className="min-w-0 flex-1 bg-transparent font-mono text-[12px] text-ink outline-none placeholder:text-faint" /></label>
        <label className="flex items-center gap-2.5 px-2.5 py-1.5"><span className="w-[74px] flex-none">and is asked</span>
          <input aria-label="The question it answers with yes or no" autoFocus={!d.only_if.question} value={d.only_if.question} placeholder="Does a customer ask for their money back?" onChange={(e) => set({ only_if: { ...(d.only_if as Decide), question: e.target.value } })} className="min-w-0 flex-1 bg-transparent text-[13px] text-ink outline-none placeholder:text-faint" /></label>
        <p className="flex items-baseline gap-2 px-2.5 py-1.5 text-[11.5px] text-faint"><span className="min-w-0 flex-1">{small.name} through {small.via}</span>{asked && <span className="flex-none tabular-nums">This month: asked {asked.n} times, yes {asked.yes} times, {usd(asked.cost)}</span>}</p>
      </div>}
      {d.only_if?.kind === "command" && <label className="mt-2 flex items-center gap-2.5 rounded-md bg-field px-2.5 py-1.5 text-[12px] text-muted"><span className="flex-none">Runs if this succeeds</span>
        <input aria-label="The command" autoFocus={!d.only_if.command} spellCheck={false} value={d.only_if.command} placeholder="git fetch && git log HEAD..@{u} | grep -q ." onChange={(e) => set({ only_if: { kind: "command", command: e.target.value } as OnlyIf })} className="min-w-0 flex-1 bg-transparent font-mono text-[12px] text-ink outline-none placeholder:text-faint" /></label>}
    </div>
  );
}
const daySaid = (at: number) => { const x = new Date(at * 1000); return x.toLocaleDateString("en-US", { weekday: "short", month: "short", day: "numeric", ...(x.getFullYear() !== new Date().getFullYear() && { year: "numeric" }) }); };
const dateField = (at: number) => { const x = new Date(at * 1000); return `${x.getFullYear()}-${String(x.getMonth() + 1).padStart(2, "0")}-${String(x.getDate()).padStart(2, "0")}`; };
const stamp = (date: string, time: string) => Math.floor(new Date(`${date}T${time}`).getTime() / 1000);

function ModelWord({ d, models, choice, onModels, set }: { d: Draft; models: Models | null; choice?: ModelChoice; onModels: () => void; set: (p: Partial<Draft>) => void }) {
  const [open, setOpen] = useState(false);
  const here = models && { ...models, choices: models.choices.map((c) => ({ ...c, current: c === choice })) };
  return <span className="relative inline-block font-prose"><button type="button" tabIndex={0} aria-haspopup="dialog" aria-expanded={open} title="Model and effort" onClick={() => { onModels(); setOpen(!open); }} className={word}>{modelLabel(d.model)}{d.effort && `, ${d.effort}`}</button>
    {open && <ModelPicker models={here} current={d.model} onClose={() => setOpen(false)} onPick={(c) => { setOpen(false); set({ model: c.model, url: c.url ?? null, key_env: c.key_env ?? null, effort: c.efforts?.includes(d.effort) ? d.effort : c.effort ?? "" }); }}
      efforts={choice?.efforts ?? []} effort={d.effort} onEffort={(effort) => set({ effort })} />}
  </span>;
}

/** Its runs, the newest first; ones skipped for the same reason in a row are one line. */
function Runs({ a, onOpen, onStop }: { a: Automation; onOpen: (r: AutoRun) => void; onStop: (r: AutoRun) => void }) {
  const rows = useMemo(() => {
    const out: (AutoRun & { times: number })[] = [];
    for (const r of a.runs) { const l = out[out.length - 1]; if (l && l.how === "skipped" && r.how === "skipped" && l.line === r.line) l.times++; else out.push({ ...r, times: 1 }); }
    return out;
  }, [a.runs]);
  const m = a.month;
  return (
    <section className="mt-9">
      <div className={head}><h2 className="flex-1">Runs</h2>
        {m.runs + m.skipped > 0 && <span className="flex items-center text-[12px] font-normal tabular-nums text-muted">{new Date().toLocaleDateString("en-US", { month: "long" })}: {m.runs} run{m.runs === 1 ? "" : "s"}{m.cost > 0 && <><Sep />{usd(m.cost)}</>}{m.skipped > 0 && <><Sep />{m.skipped} skipped, {m.asked ? usd(m.asked.cost) : "free"}</>}</span>}</div>
      {!rows.length && <p className="px-2 py-4 text-[12.5px] text-faint">Not run yet.</p>}
      {rows.map((r) => {
        const spent = r.secs != null && <span className="inline-flex items-center">{r.secs < 60 ? `${Math.round(r.secs)} s` : `${Math.floor(r.secs / 60)} min ${Math.round(r.secs % 60)} s`}{r.cost != null && <><Sep />{usd(r.cost)}</>}</span>;
        const inner = <>
          <Sign run={r} />
          <span className="w-[112px] flex-none text-[12.5px] tabular-nums text-faint">{capital(soon(r.at))}{spent && <span className="mt-0.5 block text-[11.5px] min-[760px]:hidden">{spent}</span>}</span>
          <span className="min-w-0 flex-1">
            <span className={`line-clamp-2 ${r.how === "failed" ? "text-bad" : r.unread ? "text-ink" : r.how === "done" ? "text-ink-2" : "text-faint"}`}>{line(r)}{r.times > 1 && `, ${r.times} times`}</span>
            {r.late && <span className="block text-[11.5px] text-faint">It was due {soon(r.late)}, when tazuna was closed or your computer asleep</span>}
            {r.branch && <span title={r.dir} className="mt-0.5 flex items-center gap-1.5 text-[11.5px] text-faint"><GitBranch aria-hidden="true" size={12} strokeWidth={1.75} className="flex-none" /><span className="flex-none">On its branch</span><code title={r.branch} className="truncate font-mono">{r.branch}</code></span>}
            {r.left_out?.map((c) => <span key={c} className="mt-0.5 flex items-center gap-1.5 text-[11.5px] text-warn"><Shield aria-hidden="true" size={12} strokeWidth={1.75} className="flex-none" /><span className="flex-none">Left for you:</span><code title={c} className="truncate font-mono">{c}</code></span>)}
          </span>
          <span className="flex-none text-right text-[11.5px] tabular-nums text-faint max-[759px]:hidden">{spent}</span>
        </>;
        const row = "flex min-w-0 flex-1 items-baseline gap-2.5 rounded-lg px-2 py-2.5 text-left";
        return <div key={r.id} className="flex items-center gap-1">{r.session ? <button onClick={() => onOpen(r)} title={r.how === "running" ? "Watch it work" : "Open this conversation"} className={`${row} hover:bg-hover focus-visible:outline-offset-[-2px]`}>{inner}</button> : <div className={row}>{inner}</div>}
          {r.how === "running" && <button onClick={() => onStop(r)} className={`${quietButton} flex flex-none items-center gap-1.5`}><Square size={10} strokeWidth={1.75} className="fill-current" />Stop</button>}</div>;
      })}
    </section>
  );
}
