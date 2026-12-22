import { Columns3, Search, X } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { useDialog } from "../lib/dialog";
import { core, inTauri, type ModelChoice, type Review, type View } from "../lib/tazuna";
import { matchesWords, modelLabel, unDot, usd } from "../lib/types";
import { langOf } from "../lib/markdown";
import { numbered, parse, wordMarks } from "../lib/unidiff";
import { CodeRow } from "./DiffView";
import { Counts, Parts, Sep } from "./Sep";
import { CheckRow, accentButton, dialogShell, quietButton } from "./Controls";
import { isFree, price, ProviderTabs } from "./ModelPicker";
import { choiceKey as id, pins } from "../lib/routes";
import { dur } from "./Receipt";

// Best-of-N (docs/DESKTOP.md 1.1): one task on several models, each in a worktree of its own, compared on cost, time,
// what each changed and whether its checks passed: price to performance on the spot.

export type Lane = { model: ModelChoice; path?: string; tid?: string };
export type Lanes = { task: string; origin: string; lanes: Lane[] };

function useEscape(onClose: () => void) {
  const close = useRef(onClose);
  close.current = onClose;
  useEffect(() => {
    const esc = (e: KeyboardEvent) => { if (e.key === "Escape") { e.stopPropagation(); e.preventDefault(); close.current(); } };
    window.addEventListener("keydown", esc, true);
    return () => window.removeEventListener("keydown", esc, true);
  }, []);
}

const CAP = 120;

/** The task and the models (two to four of those usable now), searchable and filterable by provider or Free. */
export function BestOfStart({ choices, initial = [], onStart, onClose }: { choices: ModelChoice[]; /** the picker's pinned models, chosen to begin with */ initial?: ModelChoice[]; onStart: (task: string, models: ModelChoice[]) => void; onClose: () => void }) {
  const dialog = useDialog();
  useEscape(onClose);
  const [task, setTask] = useState("");
  const [picked, setPicked] = useState<string[]>(() => initial.map(id)), [pinned] = useState(pins.keys);
  const [q, setQ] = useState("");
  const [prov, setProv] = useState(initial.length ? "Pinned" : "All");
  const usable = useMemo(() => choices.filter((c) => !c.why_not), [choices]);
  const byId = useMemo(() => new Map(usable.map((c) => [id(c), c])), [usable]);
  const providers = useMemo(() => {
    const seen = new Set<string>();
    for (const c of usable) seen.add(c.provider);
    return ["All", ...(usable.some((c) => pinned.includes(id(c))) ? ["Pinned"] : []), ...(usable.some(isFree) ? ["Free"] : []), ...seen];
  }, [usable]);
  const matched = useMemo(() => {
    const f = q.trim().toLowerCase();
    return usable.filter((c) => {
      if (prov === "Free" && !isFree(c)) return false;
      if (prov === "Pinned" && !pinned.includes(id(c))) return false;
      if (!["All", "Free", "Pinned"].includes(prov) && c.provider !== prov) return false;
      if (!f) return true;
      return matchesWords(f, [modelLabel(c.model), c.label, c.model, c.place, c.provider, isFree(c) ? "free" : ""].join(" "));
    });
  }, [usable, q, prov]);
  const shown = matched.slice(0, CAP), more = matched.length - shown.length;
  const ok = !!task.trim() && picked.length >= 2;
  const startLabel = picked.length < 2
    ? `Pick ${2 - picked.length} more model${picked.length === 1 ? "" : "s"}`
    : `Start ${picked.length} lanes`;
  return (
    <div onMouseDown={onClose} className="tz-fade fixed inset-0 z-30 grid place-items-center bg-scrim p-10">
      <div ref={dialog} role="dialog" aria-modal="true" aria-label="Try on several models" tabIndex={-1} onMouseDown={(e) => e.stopPropagation()}
        className={dialogShell(600)}>
        <div className="flex items-center border-b border-line-soft px-5 py-3">
          <span className="flex-1 font-medium">Try on several models</span>
          <button onClick={onClose} aria-label="Close" title="Close (Esc)" className="grid size-6 place-items-center rounded text-muted hover:bg-hover"><X size={15} strokeWidth={1.5} /></button>
        </div>
        <div className="flex min-h-0 flex-1 flex-col overflow-hidden px-5 py-4">
          <textarea autoFocus value={task} onChange={(e) => setTask(e.target.value)} rows={3} aria-label="Task" placeholder="The task, as you would send it"
            className="w-full flex-none resize-none rounded-md border border-line-strong bg-card px-2.5 py-2 text-ink outline-none focus:border-accent placeholder:text-faint" />
          <div className="mb-1.5 mt-3 flex items-center justify-between text-[11.5px] font-medium text-faint">
            <span>Models: two to four</span>
            <span className="tabular-nums font-normal">{matched.length} available</span>
          </div>
          <div className="flex flex-none items-center gap-2 rounded-md border border-line-strong bg-card px-2.5 py-1.5 text-muted focus-within:border-accent">
            <Search size={14} strokeWidth={1.5} className="flex-none" aria-hidden="true" />
            <input value={q} onChange={(e) => setQ(e.target.value)} aria-label="Search models" placeholder="Search models or providers…" spellCheck={false}
              className="min-w-0 flex-1 bg-transparent text-[13px] text-ink outline-none placeholder:text-faint" />
            {q && <button type="button" onClick={() => setQ("")} aria-label="Clear search" className="grid size-5 place-items-center rounded text-faint hover:text-ink"><X size={12} strokeWidth={1.75} /></button>}
          </div>
          {providers.length > 2 && <ProviderTabs providers={providers} value={prov} onChange={setProv} className="mt-2 pb-1" />}
          {picked.length > 0 && (
            <div className="mt-1.5 flex flex-none flex-wrap gap-1.5">
              {picked.map((pid) => {
                const c = byId.get(pid);
                if (!c) return null;
                return (
                  <span key={pid} className="inline-flex items-center gap-1 rounded-full bg-accent-soft py-0.5 pl-2.5 pr-1 text-[12px] text-accent-ink">
                    <span title={c.effort ? `Starts at ${c.effort} effort` : undefined}>{modelLabel(c.model)}<span className="ml-1.5 opacity-75">{[unDot(c.provider), c.effort].filter(Boolean).join(", ")}</span></span>
                    <button type="button" onClick={() => setPicked((p) => p.filter((x) => x !== pid))} aria-label={`Remove ${modelLabel(c.model)} on ${unDot(c.provider)}`}
                      className="grid size-4 place-items-center rounded-full hover:bg-hover"><X size={11} strokeWidth={2} /></button>
                  </span>
                );
              })}
            </div>
          )}
          {/* the app's own check rows, not the browser's boxes (design review 14) */}
          <div className="-mx-2 mt-1.5 min-h-[120px] flex-1 overflow-y-auto">
            {shown.map((c) => {
              const cid = id(c), on = picked.includes(cid);
              return (
                <CheckRow key={cid} on={on} disabled={!on && picked.length >= 4} onChange={() => setPicked((p) => (on ? p.filter((x) => x !== cid) : [...p, cid]))}>
                  <span className="truncate text-ink" title={c.model}>{modelLabel(c.model)}</span>
                  <Parts className="ml-auto flex-none text-[12px] tabular-nums text-muted" items={[unDot(c.provider), isFree(c) ? <span key="f" className="text-ok">free</span> : price(c.price)]} />
                </CheckRow>
              );
            })}
            {shown.length === 0 && <div className="px-2 py-3 text-[12.5px] text-faint">No models match this filter.</div>}
            {more > 0 && <div className="px-2 py-1.5 text-[11.5px] text-faint">{more.toLocaleString("en-US")} more models: narrow the search or pick a provider.</div>}
          </div>
          {/* one line; the rest (no setup script, auto mode, each billed as its model) in its tooltip */}
          <div className="mt-2.5 flex-none text-[12px] text-muted" title="Each lane gets a branch and folder of its own (the setup script does not run) and the same message, in auto mode: the agent works without asking inside its worktree, but asks before a destructive command. Each lane bills as its model does.">
            Each model works in its own worktree; then you compare.</div>
        </div>
        <div className="flex justify-end gap-2 border-t border-line-soft px-5 py-3">
          <button onClick={onClose} className={quietButton}>Cancel</button>
          <button disabled={!ok} onClick={() => onStart(task.trim(), picked.map((pid) => byId.get(pid)).filter((c): c is ModelChoice => !!c))}
            className={accentButton}>{startLabel}</button>
        </div>
      </div>
    </div>
  );
}

/** One lane's numbers from its conversation's view. */
export function laneStats(v: View | null | undefined) {
  if (!v) return null;
  const done = v.blocks.filter((b) => b.kind === "done");
  const files = (v.changes ?? []).filter((c) => !c.undone).flatMap((c) => c.files);
  const paths = new Set(files.map((f) => f.path));
  const checks = v.blocks.filter((b) => b.kind === "verify") as Extract<View["blocks"][number], { kind: "verify" }>[];
  const last = checks[checks.length - 1];
  return {
    running: !["Ready", "Done"].includes(v.activity) || done.length === 0,
    cost: v.cost, secs: done.reduce((n, b) => n + (b.kind === "done" ? b.secs : 0), 0),
    files: paths.size, added: files.reduce((n, f) => n + (f.added ?? 0), 0), removed: files.reduce((n, f) => n + (f.removed ?? 0), 0),
    check: !last ? "none" : last.cannot_run ? "could not run" : last.timed_out ? "timed out" : last.no_tests ? "no tests" : last.ok ? "passed" : last.ok === false ? "failed" : "running",
    error: v.blocks.some((b) => b.kind === "notice" && b.error),
  };
}

/** The lanes side by side: open one, compare their patches inline (review 24, S6), or keep one (the others' worktrees go). */
export function LanesView({ lanes, views, onOpen, onKeep, onClose }: {
  lanes: Lanes; views: Record<string, View | null | undefined>; onOpen: (tid: string) => void; onKeep: (lane: Lane) => void; onClose: () => void;
}) {
  const dialog = useDialog();
  useEscape(onClose);
  const [keep, setKeep] = useState<Lane | null>(null);
  const [compare, setCompare] = useState(false);
  const [diffs, setDiffs] = useState<Record<string, string>>({});
  const rows = lanes.lanes.map((l) => ({ l, s: laneStats(l.tid ? views[l.tid] : null) }));
  const cheapest = Math.min(...rows.filter((r) => r.s && !r.s.running).map((r) => r.s!.cost));
  const laneTids = rows.map((r) => r.l.tid).filter((t): t is string => !!t);
  useEffect(() => {
    if (!compare || !inTauri || !laneTids.length) return;
    const set = new Set(laneTids);
    let stop: (() => void) | undefined;
    listen<{ tid: string; msg: Review & { type?: string } }>("tazuna-view", (e) => {
      const { tid, msg } = e.payload;
      if (msg.type === "review" && msg.scope === "uncommitted" && !msg.path && !msg.file && set.has(tid)) {
        setDiffs((d) => ({ ...d, [tid]: msg.text }));
      }
    }).then((u) => {
      stop = u;
      for (const tid of laneTids) core.opIn(tid, { op: "review", scope: "uncommitted" }).catch(() => {});
    }).catch(() => {});
    return () => { stop?.(); };
  }, [compare, laneTids.join("|")]);
  return (
    <div onMouseDown={onClose} className="tz-fade fixed inset-0 z-30 grid place-items-center bg-scrim p-10">
      <div ref={dialog} role="dialog" aria-modal="true" aria-label="Lanes" tabIndex={-1} onMouseDown={(e) => e.stopPropagation()}
        className={dialogShell(860)}>
        <div className="flex items-center gap-2 border-b border-line-soft px-5 py-3">
          <span className="flex min-w-0 flex-1 items-center"><span className="flex-none font-medium">Lanes</span><Sep /><span className="min-w-0 truncate text-[12px] text-muted" title={lanes.task}>{lanes.task}</span></span>
          {laneTids.length > 0 && (
            <button type="button" onClick={() => setCompare(!compare)} aria-pressed={compare}
              className={`flex flex-none items-center gap-1.5 ${quietButton} ${compare ? "border-accent/60! bg-selected!" : ""}`}>
              <Columns3 size={13} strokeWidth={1.5} />{compare ? "Hide diffs" : "Compare diffs"}
            </button>
          )}
          <button onClick={onClose} aria-label="Close" title="Close (Esc)" className="grid size-6 flex-none place-items-center rounded text-muted hover:bg-hover"><X size={15} strokeWidth={1.5} /></button>
        </div>
        <div className="overflow-auto px-5 py-3">
          <table className="w-full border-collapse text-[12.5px] tabular-nums">
            <thead className="text-[11.5px] text-faint">
              <tr>{["Model", "State", "Cost", "Time", "Changed", "Checks", "Actions"].map((h, i) => <th key={i} scope="col" className={`py-1 pr-3 font-normal ${i >= 2 && i <= 4 ? "text-right" : "text-left"} ${i === 6 ? "sr-only" : ""}`}>{h}</th>)}</tr>
            </thead>
            <tbody>
              {rows.map(({ l, s }, i) => (
                <tr key={i} className="border-t border-line-soft">
                  <td className="py-2 pr-3"><span className="text-ink" title={l.model.model}>{modelLabel(l.model.model)}</span><span className="block text-[11.5px] text-faint">{[unDot(l.model.provider), l.model.effort].filter(Boolean).join(", ")}</span></td>
                  <td className="py-2 pr-3 text-muted">{!l.tid ? "starting…" : !s ? "starting…" : s.running ? "working…" : s.error ? "ended with an error" : "done"}</td>
                  <td className={`py-2 pr-3 text-right ${s && !s.running && s.cost === cheapest ? "font-medium text-ok" : ""}`}>{s ? (s.cost === 0 && isFree(l.model) ? "free" : usd(s.cost)) : "–"}</td>
                  <td className="py-2 pr-3 text-right">{s && s.secs ? dur(s.secs) : "–"}</td>
                  <td className="py-2 pr-3 text-right">{s ? <>{s.files} {s.files === 1 ? "file" : "files"}{s.added || s.removed ? ", " : ""}<Counts added={s.added} removed={s.removed} /></> : "–"}</td>
                  <td className={`py-2 pr-3 ${s?.check === "passed" ? "text-ok" : s?.check === "failed" ? "text-bad" : "text-muted"}`}>{s ? s.check : "–"}</td>
                  <td className="py-2 text-right whitespace-nowrap">
                    {l.tid && <button onClick={() => onOpen(l.tid!)} className={quietButton}>Open</button>}
                    {l.tid && s && !s.running && <button onClick={() => setKeep(l)} className={`ml-1.5 ${quietButton}`}>Keep</button>}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
          {compare && (
            <div className="mt-4 grid grid-cols-1 gap-3 border-t border-line-soft pt-3 md:grid-cols-2">
              {rows.map(({ l, s }, i) => {
                const text = l.tid ? diffs[l.tid] : undefined;
                const parsed = text ? parse(text) : [];
                return (
                  <div key={i} className="flex min-w-0 flex-col overflow-hidden rounded-lg border border-line bg-card">
                    <div className="flex items-center gap-2 border-b border-line-soft bg-field px-3 py-1.5 text-[12px]">
                      <span className="min-w-0 flex-1 truncate font-medium text-ink">{modelLabel(l.model.model)}<span className="ml-1.5 font-normal text-faint">{unDot(l.model.provider)}</span></span>
                      {s && <span className={`flex-none tabular-nums ${s.cost === 0 && isFree(l.model) ? "text-ok" : "text-muted"}`}>{s.cost === 0 && isFree(l.model) ? "free" : usd(s.cost)}</span>}
                    </div>
                    <div className="max-h-72 overflow-auto py-1.5 font-mono text-[11px] leading-[1.5] select-text">
                      {text === undefined ? <div className="px-3 py-1 text-faint">Loading diff…</div>
                        : parsed.length === 0 ? <div className="px-3 py-1 text-faint">No uncommitted changes.</div>
                        : parsed.slice(0, 6).map((f) => (
                          <div key={f.path} className="mb-1.5 last:mb-0">
                            <div className="px-2.5 pb-0.5 text-[11px] font-medium text-ink-2">{f.path}</div>
                            {f.pieces.slice(0, 3).map((p, k) => {
                              const nums = numbered(p), marks = wordMarks(p);
                              return nums.slice(0, 40).map((row, j) => (
                                <CodeRow key={`${k}:${j}`} text={row.line.slice(1)} kind={row.line[0]} mark={marks.get(j)} language={langOf(f.path)} nums={[row.new ?? row.old]} width={3} className="pl-1" />
                              ));
                            })}
                          </div>
                        ))}
                    </div>
                  </div>
                );
              })}
            </div>
          )}
          {keep && (
            <div role="alert" className="mt-3 flex items-center gap-2 rounded-md border border-line-strong px-3 py-2 text-[12.5px]">
              <span className="flex-1 text-ink-2">Keep the lane of {modelLabel(keep.model.model)} on {unDot(keep.model.provider)}? The other lanes' worktrees go, with their uncommitted changes (their branches stay).</span>
              <button onClick={() => { onKeep(keep); setKeep(null); }} className={`${quietButton} font-medium text-bad!`}>Remove the others</button>
              <button onClick={() => setKeep(null)} className={quietButton}>Cancel</button>
            </div>
          )}
          <div className="mt-3 text-[11.5px] text-faint">Changed: lines the turns changed, from the core's snapshots. Checks: tazuna's tests after the agent said it was done, where the project has them.</div>
        </div>
      </div>
    </div>
  );
}
