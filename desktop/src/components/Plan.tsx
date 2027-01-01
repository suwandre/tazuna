import { useContext, useEffect, useRef, useState } from "react";
import { Check, ChevronUp, LoaderCircle, Minus } from "lucide-react";
import type { PlanItem, Sub } from "../lib/tazuna";
import { Section, WorkCtx } from "./Rail";
import { Avatar } from "./Subagents";
import { dur } from "./Receipt";

// What the agent means to do, step by step, as it says it itself (claude's to-do list, the own loop's `plan` tool): a pill
// over the box with where it is, the whole list on a click, and the same list at the top of the work panel.

const over = (p: PlanItem) => p.status === "done" || p.status === "dropped";
/** Where a plan stands: the steps behind it, all of them, and the one it is at. */
export const standing = (plan: PlanItem[]) => ({ done: plan.filter(over).length, all: plan.length, at: plan.filter((p) => p.status === "doing") });

/** How far a plan is, as a ring; whole, a check. */
function Ring({ done, all }: { done: number; all: number }) {
  if (done === all) return <span className="grid size-5 flex-none place-items-center rounded-full bg-ok text-[var(--on-badge)]"><Check size={12} strokeWidth={2.6} /></span>;
  const r = 7.25, c = 2 * Math.PI * r;
  return (
    <svg width="20" height="20" viewBox="0 0 20 20" className="flex-none -rotate-90" aria-hidden="true">
      <circle cx="10" cy="10" r={r} fill="none" stroke="var(--line-strong)" strokeWidth="2.5" />
      <circle cx="10" cy="10" r={r} fill="none" stroke="var(--live)" strokeWidth="2.5" strokeLinecap="round" strokeDasharray={c} strokeDashoffset={c * (1 - Math.max(done / all, 0.04))} className="transition-[stroke-dashoffset] duration-200" />
    </svg>
  );
}

const Mark = ({ p, live }: { p: PlanItem; live: boolean }) => (
  <span className="mt-[2.5px] grid size-3.5 flex-none place-items-center">
    {p.status === "done" ? <Check size={14} strokeWidth={1.75} className="text-ok" /> : p.status === "dropped" ? <Minus size={13} strokeWidth={1.75} className="text-faint" />
      : p.status === "doing" && live ? <LoaderCircle size={14} strokeWidth={1.75} className="animate-spin text-live" />
      : <span className={`size-[11px] rounded-full border-[1.5px] ${p.status === "doing" ? "border-live" : "border-control"}`} />}
  </span>
);
const saidOf = { todo: "to do", doing: "at it", done: "done", dropped: "left out" };

/** The whole list, in the order the agent has it; a step a helper works on carries the helper, a click opens it. */
export function PlanList({ plan, subs, live, onSub }: { plan: PlanItem[]; subs: Sub[]; live: boolean; onSub?: (id: string) => void }) {
  return (
    <ol className="flex flex-col">
      {plan.map((p, i) => {
        const by = p.by ? subs.find((s) => s.id === p.by) : undefined;
        return (
          <li key={i} className="flex min-w-0 items-start gap-2 py-[3px] text-[12.5px] leading-[1.5]">
            <Mark p={p} live={live} /><span className="sr-only">{saidOf[p.status]}: </span>
            <span className={`min-w-0 flex-1 [overflow-wrap:anywhere] ${p.status === "doing" ? "font-medium text-ink" : p.status === "todo" ? "text-ink-2" : "text-muted"} ${p.status === "dropped" ? "line-through decoration-faint" : ""}`}>{p.text}</span>
            {by && (onSub ? <button onClick={() => onSub(by.id)} title={`${by.title}: see what it does`} className="-my-px flex flex-none items-center gap-1.5 rounded px-1 py-px text-[12px] text-muted hover:bg-hover hover:text-ink hover:[--ring:var(--hover)]"><Avatar s={by} size={14} />{by.type || "helper"}</button>
              : <span className="flex flex-none items-center gap-1.5 text-[12px] text-muted"><Avatar s={by} size={14} />{by.type || "helper"}</span>)}
            {!by && p.secs != null && <span className="flex-none text-[12px] tabular-nums text-faint">{dur(p.secs)}</span>}
          </li>
        );
      })}
    </ol>
  );
}

/** In its place while a `/build` reads and has no plan yet: minutes in a large project, and nothing said why no list came. */
export function PlanComing() {
  return (
    <div role="status" className="flex h-8 min-w-0 max-w-full items-center gap-[9px] rounded-full border border-line-strong bg-card pl-[9px] pr-3 text-[12.5px] text-muted">
      <LoaderCircle size={14} strokeWidth={1.75} className="flex-none animate-spin text-live" /><span className="min-w-0 truncate">Reading the project first, then the plan</span></div>
  );
}

/** The pill: how far, and the step it is at. It stays until your next message, as the subagents' does. */
export function PlanPill({ plan, subs, live, onSub }: { plan: PlanItem[]; subs: Sub[]; live: boolean; onSub?: (id: string) => void }) {
  const [pop, setPop] = useState(false), box = useRef<HTMLDivElement>(null), button = useRef<HTMLButtonElement>(null);
  const { done, all, at } = standing(plan);
  useEffect(() => {
    if (!pop) return;
    const away = (e: MouseEvent) => { if (!box.current?.contains(e.target as Node)) setPop(false); };
    const key = (e: KeyboardEvent) => { if (e.key === "Escape" && box.current?.contains(document.activeElement)) { e.stopPropagation(); setPop(false); button.current?.focus(); } };
    window.addEventListener("mousedown", away, true); window.addEventListener("keydown", key, true);
    return () => { window.removeEventListener("mousedown", away, true); window.removeEventListener("keydown", key, true); };
  }, [pop]);
  const now = at.length === 1 ? at[0].text : at.length > 1 ? `${at[0].text}, and ${at.length - 1} more` : done < all && !live ? "Not finished" : "";
  return (
    <div ref={box} className="relative flex min-w-0 justify-center">
      <button ref={button} onClick={() => setPop(!pop)} aria-expanded={pop} aria-haspopup="dialog" title="What tazuna means to do"
        className={`flex h-8 min-w-0 max-w-full items-center gap-[9px] rounded-full border bg-card pl-[6px] pr-2.5 text-[12.5px] tabular-nums text-muted hover:border-faint ${pop ? "border-faint" : "border-line-strong"}`}>
        <Ring done={done} all={all} />
        <span className="flex-none font-medium text-ink">{done === all ? `All ${all} done` : `${done} of ${all}`}</span>
        {now && <><span aria-hidden="true" className="h-[0.85em] w-px flex-none bg-line-strong" /><span className="min-w-0 truncate">{now}</span></>}
        <ChevronUp size={13} strokeWidth={1.5} className="-ml-0.5 flex-none text-faint" />
      </button>
      {pop && (
        <div role="dialog" aria-label="The plan" className="tz-pop absolute bottom-[calc(100%+8px)] left-1/2 z-40 w-[420px] max-w-[calc(100vw-40px)] -translate-x-1/2 overflow-hidden rounded-xl border border-line-strong [--ring:var(--pop)]">
          <div className="flex justify-between px-3.5 pb-1 pt-2.5 text-[11.5px] font-medium text-faint"><span>Plan</span><span className="tabular-nums">{done} of {all}</span></div>
          <div className="max-h-[330px] overflow-y-auto px-3.5 pb-2.5"><PlanList plan={plan} subs={subs} live={live} onSub={onSub && ((id) => { setPop(false); onSub(id); })} /></div>
        </div>
      )}
    </div>
  );
}

/** The work panel's: the list open for as long as the conversation has one. */
export function PlanSection() {
  const { view, openSub } = useContext(WorkCtx), plan = view?.plan ?? [];
  if (!plan.length) return null;
  const { done, all } = standing(plan);
  return <Section title="Plan" right={`${done} of ${all}`}><PlanList plan={plan} subs={view?.subagents ?? []} live={!!view && !["Ready", "Done"].includes(view.activity)} onSub={openSub} /></Section>;
}
