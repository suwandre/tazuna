// Which model does one job, picked as the one you talk to is: a search over every provider's list, the providers as chips, the
// price in its own column. A menu held three; a provider alone lists 37 models for video. It stands in the model picker at the
// message box (under "Pictures" and so on), and as a dialog over Settings and over the question before a video.
import { Check, Plus, Power, Search, X } from "lucide-react";
import { startTransition, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { floatsOn, useDialog } from "../lib/dialog";
import { costSaid, firstOf, groupsOf, JOB_NAME, mixed, unitOf, type Job, type JobModel } from "../lib/making";
import { ProviderTabs } from "./ModelPicker";
import { dialogShell } from "./Controls";
import { Sep } from "./Sep";

const foot = "flex w-full flex-none items-center gap-2 border-t border-line-soft px-3 py-[7px] text-left text-ink outline-offset-[-2px] hover:bg-hover focus-visible:bg-hover";

/** One row: its name, who has it where its group does not say so, and what one costs. */
export function JobRow({ m, on, via, unit, onPick }: { m: JobModel; on?: boolean; via?: boolean; /** what one is, where no column head says it */ unit?: boolean; onPick: () => void }) {
  const p = costSaid(m);
  return (
    <button type="button" data-row aria-current={on || undefined} aria-disabled={!!m.off || undefined} onClick={m.off ? undefined : onPick} title={m.off ?? [m.id, m.via, m.price ? `${p} ${m.unit}` : p, m.via === "Antseed" && "from the cheapest seller there, who sees what you send"].filter(Boolean).join(", ")}
      className={`mx-[5px] flex w-[calc(100%-10px)] items-center gap-2 rounded-md py-[5px] pl-[7px] pr-2 text-left outline-offset-[-2px] hover:bg-hover focus-visible:bg-hover ${on ? "bg-selected" : ""} ${m.off ? "cursor-default opacity-55" : ""}`}>
      <span className="w-3.5 flex-none text-accent">{on && <Check size={14} strokeWidth={1.75} />}</span>
      <span className="min-w-0 flex-1 truncate text-ink">{m.name}{(via || m.says) && <>{" "}<span className="ml-1 text-[11.5px] text-faint">{[via && m.via, m.says].filter(Boolean).join(", ")}</span></>}</span>
      <span className={`flex-none whitespace-nowrap text-right text-[11.5px] tabular-nums ${m.price === 0 ? "text-ok" : "text-muted"}`}>{p}{unit && m.price ? ` ${m.unit}` : ""}</span>
    </button>
  );
}

/** The list with its search, chips and keys; its box is whoever shows it. */
export function JobList({ job, now, inSettings, onPick, onProviders, onOff, quiet }: { job: Job; now: string | null; /** `now` is what Settings has for the job, not what this box writes to */ inSettings?: boolean; onPick: (id: string) => void; onProviders?: () => void; /** no model for it: the words, and what it does */ onOff?: [string, () => void]; /** it came by the arrows over it: they keep the focus */ quiet?: boolean }) {
  const [q, setQ] = useState(""), [prov, setProv] = useState("All"), box = useRef<HTMLDivElement>(null), search = useRef<HTMLInputElement>(null), list = useRef<HTMLDivElement>(null);
  const chips = useMemo(() => ["All", ...(job.models.some((m) => m.price === 0) ? ["Free"] : []), ...[...new Set(job.models.map((m) => m.via))].map((v) => `provider:${v}`)], [job]);
  // (two thousand rows take a quarter of a second: what fits is there at once, the rest a moment later)
  const [whole, setWhole] = useState(job.models.length < 200); useEffect(() => startTransition(() => setWhole(true)), []);
  const groups = useMemo(() => groupsOf(job, now, q, prov), [job, now, q, prov]), name = JOB_NAME[job.id], n = groups.reduce((s, [, r]) => s + r.length, 0);
  useLayoutEffect(() => { if (list.current) list.current.scrollTop = 0; }, [q, prov]);
  // as in the model picker: Enter in the search takes the first row, the arrows go through them, up from the first is the search
  const keys = (e: React.KeyboardEvent) => {
    if (e.nativeEvent.isComposing || e.keyCode === 229) return;
    const rows = [...box.current!.querySelectorAll<HTMLElement>("[data-row]")], i = rows.indexOf(e.target as HTMLElement), typing = e.target === search.current, tabs = !!(e.target as Element).closest("[role=tablist]");
    const go = (n: number) => { e.preventDefault(); const to = n < 0 ? search.current : rows[Math.min(n, rows.length - 1)]; to?.focus({ preventScroll: true }); to?.scrollIntoView({ block: "nearest" }); };
    if (typing && e.key === "Enter") { e.preventDefault(); if (q.trim()) rows.find((r) => r.dataset.row !== "footer" && !r.ariaDisabled)?.click(); }
    else if (e.key === "ArrowDown" && (typing || tabs || i >= 0)) go(i + 1);
    else if (e.key === "ArrowUp" && (tabs || i >= 0)) go(tabs ? -1 : i - 1);
    else if (e.key === "Home" && i >= 0) go(0); else if (e.key === "End" && i >= 0) go(rows.length - 1);
  };
  return (
    <div ref={box} onKeyDown={keys} className="flex min-h-0 flex-1 flex-col">
      <div className="flex flex-none items-center gap-2 border-b border-line-soft px-3 py-2 text-muted">
        <Search size={14} strokeWidth={1.5} />
        <input ref={search} autoFocus={!quiet} aria-label={`Search models: ${name}`} value={q} onChange={(e) => setQ(e.target.value)} placeholder={`Search ${job.models.length} models and their providers`} className="min-w-0 flex-1 bg-transparent text-ink outline-none placeholder:text-faint" />
        {q && <button type="button" aria-label="Clear model search" onClick={() => { setQ(""); search.current?.focus(); }} className="-my-1 grid size-6 place-items-center rounded hover:bg-hover"><X size={14} /></button>}
      </div>
      {chips.length > 2 && <ProviderTabs providers={chips} value={prov} onChange={setProv} className="border-b border-line-soft px-2 py-1.5" />}
      <div ref={list} className="tz-tiles min-h-0 flex-1 scroll-pt-7 overflow-auto pb-2">
        {n > 0 && <div className="sticky top-0 z-[1] flex bg-[var(--under,var(--pop))] pb-0.5 pl-3 pr-[13px] pt-1.5 text-[11px] text-faint"><span className="flex-1">Model</span><span>{unitOf(job)}</span></div>}
        {n === 0 && <div role="status" className="px-4 py-4 text-[12.5px] text-muted"><div className="font-medium text-ink">No matching models{prov !== "All" ? ` in ${prov.replace(/^provider:/, "")}` : ""}</div>
          <button type="button" onClick={() => { setQ(""); setProv("All"); search.current?.focus(); }} className="-ml-1.5 mt-1 min-h-6 rounded px-1.5 text-accent-ink hover:bg-hover">Clear search and filters</button></div>}
        {(whole ? groups : firstOf(groups, 40)).map(([title, rows, of = rows.length]) => (
          <div key={title} role="group" aria-label={title}>
            <div className="px-3 pb-0.5 pt-2.5 text-[13px] font-semibold text-muted">{inSettings && title === "Current" ? "Picked in Settings" : title}{rows[0].via === title && <><Sep /><span className="font-normal">{of}</span></>}</div>
            {rows.map((m) => <JobRow key={`${m.via}|${m.id}`} m={m} on={m.id === now && !inSettings} via={m.via !== title} unit={mixed(job)} onPick={() => onPick(m.id)} />)}
          </div>
        ))}
        {!!job.blind && !q && whole && <p className="px-3 pb-1 pt-3 text-[11.5px] text-faint">{job.blind === 1 ? "One more of your models takes no pictures, so it is" : `${job.blind} more of your models take no pictures, so they are`} not listed.</p>}
      </div>
      {onOff && <button type="button" data-row="footer" tabIndex={0} onClick={onOff[1]} className={foot}><span className="w-3.5 flex-none text-muted"><Power size={13} strokeWidth={1.5} /></span>{onOff[0]}</button>}
      {onProviders && <button type="button" data-row="footer" tabIndex={0} onClick={onProviders} className={foot}><span className="w-3.5 flex-none text-muted"><Plus size={14} strokeWidth={1.5} /></span>Add a provider for more…</button>}
    </div>
  );
}

/** The same over what is open: a dialog of its own. */
export function JobDialog({ onClose, onPick, ...p }: Parameters<typeof JobList>[0] & { onClose: () => void }) {
  const dialog = useDialog(), [on] = useState(floatsOn), shut = useRef(onClose), name = JOB_NAME[p.job.id]; shut.current = onClose;
  useEffect(() => {
    // (Escape shuts this one alone: Settings under it leaves the key to it, by `data-job-models`)
    const esc = (e: KeyboardEvent) => { if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); shut.current(); } };
    window.addEventListener("keydown", esc, true); return () => window.removeEventListener("keydown", esc, true);
  }, []);
  return createPortal(
    <div onMouseDown={(e) => { e.stopPropagation(); onClose(); }} className="tz-fade fixed inset-0 z-40 grid place-items-center bg-scrim p-10">
      <div ref={dialog} data-job-models role="dialog" aria-modal="true" aria-label={`Model for: ${name}`} tabIndex={-1} onMouseDown={(e) => e.stopPropagation()} className={`${dialogShell(600)} h-[560px] [--under:var(--main)]`}>
        <div className="flex flex-none items-center gap-2 border-b border-line-soft py-2 pl-3.5 pr-2"><span className="min-w-0 flex-1 truncate font-medium">{name}</span>
          <button type="button" aria-label="Close" onClick={onClose} className="grid size-6 place-items-center rounded text-muted hover:bg-hover hover:text-ink"><X size={14} strokeWidth={1.75} /></button></div>
        <JobList {...p} onPick={(id) => { onPick(id); onClose(); }} onOff={p.onOff && [p.onOff[0], () => { p.onOff![1](); onClose(); }]} onProviders={p.onProviders && (() => { onClose(); p.onProviders!(); })} />
      </div>
    </div>, on);
}
