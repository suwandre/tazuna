import { Check, ChevronDown, ChevronRight, ExternalLink, X } from "lucide-react";
import { Fragment, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { core, type Accounts, type ClaudeSetup, type ModelChoice, type UsageSource } from "../lib/tazuna";
import { useDialog } from "../lib/dialog";
import { RANGES, barName, fieldOf, floorTo, fromField, needOf, perUnit, planName, rangeWords, spanOf, summarize, used, type Bar, type Choice, type Row, type Unit } from "../lib/usage";
import { modelLabel, pct1, pctText, unDot, usd } from "../lib/types";
import { hoursOf, type Synced } from "../lib/sync";
import { creditLevel, exactly, fallbackCredit, parseReset, trackedOnly, whenReset, type Credit } from "../lib/health";
import { Sep } from "./Sep";
import { MenuRule, PopMenu, Segmented, dialogShell, menuItem, quietButton } from "./Controls";

// The usage page (Cmd-Shift-U, the menu, a click on the plan bar or the cost): what each account has left right now
// (Claude's plan from claude's own /usage, OmniRoute's accounts, the providers' credits: src/accounts.rs), what a range
// cost (the last 15 minutes to All, or one picked by hand), and how the user's own runs went. In Settings' language since desktop 0.1.68 (the second design review,
// prototype mockups/v3.html): a section is a heading, a line on what it is, and a card of rows; a zero is a quiet line,
// not a big "$0.000".
const KEEP = "tazuna.usage-range", CUSTOM = "tazuna.usage-custom", WHOSE = "tazuna.usage-computer";
/** A kept range, or null: a hand-picked one from 1970 on, its start not after its end. */
const read = (key: string): Choice | null => {
  try {
    const c = JSON.parse(localStorage.getItem(key) ?? "null");
    if (c?.key === "custom" ? Number.isFinite(c.from) && Number.isFinite(c.to) && 0 <= c.from && c.from <= c.to : c?.key === "all" || RANGES.some(([k]) => k === c?.key)) return c;
  } catch { /* a broken entry is none */ }
  return null;
};
/** The range last chosen (a hand-picked one as it was), the last 30 days at first. */
const kept = (): Choice => read(KEEP) ?? { key: "30d" };
const big = (n: number) => (n >= 1e12 ? `${(n / 1e12).toFixed(1)} T` : n >= 1e9 ? `${(n / 1e9).toFixed(1)} B` : n >= 1e6 ? `${(n / 1e6).toFixed(1)} M` : n >= 1e3 ? `${Math.round(n / 1e3)}k` : `${n}`);
// totals in cents: "$0" for nothing, "< $0.01" below a cent ("$0.000072" beside "$0.26" in one column, design review 5)
const money = usd;

/** claude's window names, shorter: "Current session" is the 5 hours, "Current week (Fable)" the week on Fable. */
const windowName = (label: string) => {
  const l = label.replace(/^Current /, "");
  if (l === "session") return "5 hours";
  const m = l.match(/^week \((.*)\)$/);
  return m ? (m[1] === "all models" ? "Week" : `Week, ${m[1]}`) : l.charAt(0).toUpperCase() + l.slice(1);
};

function Section({ title, note, action, children }: { title: string; note?: ReactNode; action?: ReactNode; children: ReactNode }) {
  return (
    <section className="mt-6 first:mt-0">
      <div className="flex items-center gap-3"><h3 className="flex-1 text-[13px] font-semibold text-ink">{title}</h3>{action}</div>
      {note && <p className="mt-0.5 text-[12px] leading-relaxed text-muted">{note}</p>}
      <div className="mt-2.5 divide-y divide-line-soft overflow-hidden rounded-lg border border-line bg-card">{children}</div>
    </section>
  );
}

/** One account's window: its name and whose, the bar (amber from 75%), the share used and when it resets. */
function Meter({ name, of, used, at }: { name: string; of?: ReactNode; used: number | null; at?: number }) {
  const resets = whenReset(at);
  const pct = Math.max(0, Math.min(100, used ?? 0));
  return (
    <div className="flex items-center gap-3.5 px-3.5 py-2.5 text-[12.5px]">
      <span className="w-[200px] flex-none"><span className="block truncate text-ink" title={name}>{name}</span>{of && <span className="block truncate text-[11.5px] text-faint">{of}</span>}</span>
      <span className="h-1.5 min-w-0 flex-1 overflow-hidden rounded bg-line"><i className={`block h-full rounded ${pct >= 90 ? "bg-bad" : pct >= 75 ? "bg-warn" : "bg-live"}`} style={{ width: `${pct}%` }} /></span>
      <span className="w-[220px] flex-none truncate text-right tabular-nums text-muted"><span className="font-medium text-ink">{used == null ? "–" : `${Math.round(used)}% used`}</span>{resets && <><Sep /><span title={exactly(at)}>resets {resets}</span></>}</span>
    </div>
  );
}

/** A figure in a strip: its label, the number with what it is beside it ("3%  clear misses"), and the smaller numbers
 * under it each with its word ("3% pushback   467 runs"), or a quiet line when there is nothing. Until desktop 0.1.78 one
 * caption strung them with middle dots ("clear misses · 3% pushback · 467 runs", design review 6). The caption goes under
 * the number where both do not fit, never cut ("$1,045.98 at API prices, not …", the user). */
function Figure({ label, value, caption, more = [], quiet }: { label: string; value: string; caption?: string; more?: [string, string][]; quiet?: boolean }) {
  return (
    <div className="min-w-0 px-3.5 py-3">
      <div className="text-[11.5px] text-faint">{label}</div>
      {quiet ? <div className="pt-1.5 text-[13px] text-muted">{value}</div> : <>
        <div className="mt-0.5 flex flex-wrap items-baseline gap-x-2"><span className="text-[20px] font-semibold tabular-nums tracking-[-0.02em] text-ink">{value}</span>
          {caption && <span className="text-[12px] text-muted">{caption}</span>}</div>
        {more.length > 0 && <div className="mt-1 flex flex-wrap gap-x-4 gap-y-0.5 text-[12px]">{more.map(([n, what]) => (
          <span key={what} className="whitespace-nowrap"><span className="font-medium tabular-nums text-ink-2">{n}</span> <span className="text-faint">{what}</span></span>))}</div>}
      </>}
    </div>
  );
}

export function UsageView({ onClose, limits, balance, choices = [], claude, sources = null }: { onClose: () => void; limits?: [number, number] | null; balance?: number | null;
  /** which providers the user tracks (Settings › Providers, Usage): the others show nothing here */
  sources?: UsageSource[] | null;
  /** Claude Code as setup found it: why there is no plan reading, said truly (not installed, not signed in) */
  claude?: ClaudeSetup | null;
  /** the model catalog: names the provider of an API run the run log did not record (one recorded since 0.1.182) */
  choices?: ModelChoice[] }) {
  // the rows, the second they start at (the last 90 days, the whole log once All or an older hand-picked range asks) and
  // whether they carry the signals (read from the recordings: only while How the runs went is open, for the range)
  const [got, setGot] = useState<{ rows: Row[]; since: number; signals: boolean; none?: boolean } | null>(null);
  const [acc, setAcc] = useState<Accounts | null | undefined>(undefined);
  const dialog = useDialog();
  const [choice, setChoice] = useState(kept);
  const choose = (c: Choice) => { setChoice(c); setTyped({}); localStorage.setItem(KEEP, JSON.stringify(c)); if (c.key === "custom") localStorage.setItem(CUSTOM, JSON.stringify(c)); };
  const [fold, setFold] = useState(false);
  const [base] = useState(() => Math.floor(Date.now() / 1000) - 90 * 86_400);
  const need = needOf(choice, base);
  // what the page asked last, every start it asked for (a late answer to one is no news), and what it needs now
  // the user's other computers (Settings > Sync), and whose numbers are shown: "all", "here", or one's id
  const [synced, setSynced] = useState<Synced | null>(null), [whose, setWhose] = useState(() => localStorage.getItem(WHOSE) ?? "all");
  const asked = useRef({ since: Infinity, signals: false }), mine = useRef(new Set<number>()), want = useRef({ since: need, signals: fold });
  want.current = { since: need, signals: fold };
  const ask = (w: { since: number; signals: boolean }) => {
    asked.current = w; mine.current.add(w.since);
    core.usage(w.signals, w.since).catch(() => setGot({ rows: [], since: w.since, signals: w.signals }));
  };
  // a rolling range moves on while the page is open
  const [tick, setTick] = useState(0);
  const start = useRef<HTMLInputElement>(null);
  const [allModels, setAllModels] = useState(false);
  const providerOf = (model: string) => {
    if (model.startsWith("agy/")) return "OmniRoute";
    const ps = new Set(choices.filter((c) => c.model === model).map((c) => c.provider));
    return ps.size === 1 ? [...ps][0] : null;
  };
  // asked once when opened (the window re-renders on every streamed view; onClose is new each time)
  const close = useRef(onClose);
  close.current = onClose;
  useEffect(() => {
    // the page's own answer, or one reaching as far back with what it needs; the start page's (90 days from later, no
    // signals) is its refresh after a turn: the page asks its own range again, so a run just ended shows
    const off = core.onUsage((u) => {
      const a = asked.current, since = u.since ?? a.since, signals = u.signals ?? true;
      if (u.sync !== undefined) setSynced(u.sync);
      if (since <= a.since && (signals || !a.signals)) setGot({ rows: u.rows, since, signals, none: u.none });
      else if (since > a.since && !mine.current.has(since)) ask(want.current);
    });
    const offSync = core.onUsageSync(setSynced);
    const minute = setInterval(() => setTick((n) => n + 1), 60_000);
    // the reading asked here started before a change of tracking that came since: that change's credits stay
    const askedAcc = Date.now();
    let creditsAt = 0;
    const offAcc = core.onAccounts((a) => setAcc((old) => (old && creditsAt > askedAcc ? { ...a, credits: old.credits, untracked: old.untracked } : a)));
    const offCredits = core.onAccountsCredits((c) => { creditsAt = Date.now(); setAcc((a) => (a ? { ...a, ...c } : a)); });
    core.accounts().catch(() => setAcc(null));
    const esc = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      if (document.querySelector("[role=menu]")) return;
      e.preventDefault(); e.stopPropagation(); close.current();
    };
    window.addEventListener("keydown", esc, true);
    return () => { off.then((f) => f()); offSync.then((f) => f()); offAcc.then((f) => f()); offCredits.then((f) => f()); window.removeEventListener("keydown", esc, true); clearInterval(minute); };
  }, []);
  useEffect(() => { const a = asked.current; if (need < a.since || (fold && !a.signals)) ask({ since: need, signals: fold }); }, [need, fold]);
  const mineRuns = useMemo(() => (got ? used(got.rows) : null), [got]);
  const others = synced?.others ?? [], one = others.find((o) => o.id === whose), who = !others.length || whose === "here" ? "here" : one ? one.id : "all";
  const runs = useMemo(() => {
    if (!mineRuns || who === "here") return mineRuns;
    const theirs = (one ? [one] : others).flatMap((o) => hoursOf(o.rows));
    return one ? theirs.sort((a, b) => a.ts - b.ts) : [...mineRuns, ...theirs].sort((a, b) => a.ts - b.ts);
  }, [mineRuns, synced, who]);
  const ready = !!got && got.since <= need;
  const page = useMemo(() => {
    if (!runs || !ready) return null;
    const now = Date.now() / 1000, sp = spanOf(choice, now, runs[0]?.ts);
    const s = summarize(runs, sp);
    // (how the runs went is told by this computer's own log alone)
    return { sp, s, went: runs === mineRuns ? s : summarize(mineRuns ?? [], sp), words: rangeWords(choice, sp, now) };
  }, [runs, mineRuns, ready, choice, tick]);
  const s = page?.s, went = page?.went, words = page?.words ?? rangeWords(choice, spanOf(choice, Date.now() / 1000));
  // a range picked by hand is the last one picked (kept as it was), else the one shown to this minute; the focus goes to
  // its start
  const custom = () => {
    const now = Date.now() / 1000;
    if (choice.key !== "custom") choose(read(CUSTOM) ?? { key: "custom", from: floorTo(page?.sp.from ?? now - 7 * 86_400, "minute"), to: floorTo(now, "minute") });
    setTimeout(() => start.current?.focus());
  };
  // the two fields as typed: a date is typed in parts, and each part makes a date of its own (12, then 01, then 2025 went
  // through December of this year). They hold what is typed; the range follows once both are dates in order, and moves
  // neither end by itself (one typed past the other took it along for good; review 36)
  const [typed, setTyped] = useState<{ from?: string; to?: string }>({});
  const ends = choice.key === "custom" ? { from: typed.from ?? fieldOf(choice.from), to: typed.to ?? fieldOf(choice.to) } : null;
  const wrong = !!ends && fromField(ends.from) > fromField(ends.to);
  const setEnd = (end: "from" | "to", v: string) => {
    const e = { ...ends!, [end]: v }, from = fromField(e.from), to = fromField(e.to), ok = from <= to;
    setTyped(ok ? {} : { ...typed, [end]: v });
    if (ok) choose({ key: "custom", from, to });
  };
  // left half typed, or emptied: the range's own again
  const endLeft = (end: "from" | "to") => { if (ends && Number.isNaN(fromField(ends[end]))) setTyped(({ [end]: _, ...rest }) => rest); };
  const field = "rounded-md border border-line-strong bg-card px-2 py-[2px] text-[12.5px] tabular-nums text-ink outline-none focus:border-accent";
  const th = "px-3.5 pb-1.5 pt-2.5 text-left text-[11.5px] font-medium text-faint", td = "border-t border-line-soft px-3.5 py-[7px]";
  const num = `${td} text-right tabular-nums`;
  const plans = s?.plans.length === 1 ? s.plans[0].name : "Plans";
  const apiRuns = s ? s.byModel.filter((m) => !m.plan).reduce((a, m) => a + m.runs, 0) : 0, planRuns = s ? s.byModel.filter((m) => m.plan).reduce((a, m) => a + m.runs, 0) : 0;
  return (
    <div onMouseDown={onClose} className="tz-fade fixed inset-0 z-30 grid place-items-center bg-scrim p-10">
      <div ref={dialog} role="dialog" aria-modal="true" aria-label="Usage" tabIndex={-1} onMouseDown={(e) => e.stopPropagation()} className={`${dialogShell(780)} h-[900px]`}>
        <div className="flex items-center gap-3 border-b border-line-soft px-5 py-3">
          <span className="flex-1 font-medium">Usage</span>
          <button onClick={onClose} title="Close (Esc)" aria-label="Close" className="grid size-6 place-items-center rounded text-muted hover:bg-hover"><X size={15} strokeWidth={1.5} /></button>
        </div>
        <div className="overflow-auto bg-main px-6 pb-7 pt-5">
          {/* in words for anyone: it named "your OmniRoute accounts" to a new user (design review 14) */}
          <Section title="Right now" note="How much of each plan and account is used, and the credit left with each provider.">
            <RightNow acc={acc && trackedOnly(acc, sources)} limits={limits} balance={balance} claude={claude} />
          </Section>

          {/* the range by the sections it changes, not in the page's header: there it read as changing "Right now" too,
              which it never did (the user, desktop 0.1.72) */}
          <Section title="Spending" action={<>{others.length > 0 && <ComputerMenu value={who} here={synced?.here ?? null} others={others} onChoose={(id) => { setWhose(id); localStorage.setItem(WHOSE, id); }} />}<RangeMenu choice={choice} label={words.button} onChoose={(k) => (k === "custom" ? custom() : choose({ key: k }))} /></>}
            note={<>
              {choice.key === "custom" && <span className="mb-1.5 mt-1 flex items-center gap-2">From
                <input ref={start} type="datetime-local" aria-label="From" min="1970-01-01T00:00" value={ends!.from} aria-invalid={wrong || undefined} onChange={(e) => setEnd("from", e.target.value)} onBlur={() => endLeft("from")} className={`${field} aria-invalid:border-bad`} />to
                <input type="datetime-local" aria-label="To" min="1970-01-01T00:00" value={ends!.to} aria-invalid={wrong || undefined} onChange={(e) => setEnd("to", e.target.value)} onBlur={() => endLeft("to")} className={`${field} aria-invalid:border-bad`} /></span>}
              {wrong ? <span role="status" className="text-bad">The start is after the end. Below is still {words.button}.</span> : !page ? "From the run log." : who === "here" ? words.note : `${words.note.replace(/ (?:in|from) the run log/, one ? ` on ${one.name}` : " on all your computers")} ${one ? "It sends" : "The others send"} by the hour.`}</>}>
            {!s || !page ? <div className="px-3.5 py-2.5 text-[12.5px] text-faint">Reading the run log…</div>
              // nothing in the range: one quiet line, no empty figures or chart frame
              : !s.runs ? <div className="flex flex-wrap items-center justify-between gap-2 px-3.5 py-3 text-[12.5px] text-muted">
                {choice.key === "all" || got?.none ? "Nothing has run yet. Your first completed run will appear here." : <>
                  <span>Nothing ran {words.within}.</span><button className={quietButton} onClick={() => choose({ key: "all" })}>Show all time</button>
                </>}
              </div> : <>
              <div className="grid grid-cols-3 divide-x divide-line-soft">
                {/* nothing is said once, under the figures ("Nothing spent in these days."), not in each of them (design review 14) */}
                <Figure label="API providers" value={s.api > 0 ? money(s.api) : "–"} quiet={s.api <= 0} caption="billed" more={[[`${apiRuns}`, "runs"]]} />
                {/* each plan by its provider (the user, 2026-11-25: a Mistral Vibe run read "Claude plan"): one by name, several
                    as Plans with each one's part */}
                {/* plans with no reference price run at $0: counted by their runs, "not billed", never "$0" (the review of 2026-11-25) */}
                {/* "not billed" with the runs under the number: in its caption it was cut ("$1,045.98 at API prices, not …") */}
                <Figure label={plans} value={!planRuns ? "–" : s.plan > 0 ? money(s.plan) : "not billed"} quiet={!planRuns} caption={s.plan > 0 ? "at API prices" : undefined}
                  more={[...(s.plans.length > 1 ? s.plans.map((p) => [p.cost > 0 ? money(p.cost) : "not billed", p.name] as [string, string]) : []), [`${planRuns}`, s.plan > 0 ? "runs, not billed" : "runs"]]} />
                <Figure label="From the cache" value={s.read ? `${pctText(pct1(s.cached, s.read))}%` : "Nothing read yet"} quiet={!s.read} caption="of the input" more={[[big(s.cached), "tokens"]]} />
              </div>
              <Bars bars={s.bars} unit={page.sp.unit} plans={plans} within={words.within} />
              {s.byModel.length > 0 && (
                <table className="w-full text-[12.5px]"><thead><tr><th className={th}>Model</th><th className={th}>Provider</th>
                  <th className={`${th} text-right`}>Runs</th><th className={`${th} text-right`}>Cost</th><th className={`${th} text-right`}>From cache</th></tr></thead>
                  <tbody>{(allModels ? s.byModel : s.byModel.slice(0, 8)).map((m) => (
                    <tr key={`${m.plan}${m.model}${m.provider}`}><td className={td} title={m.model}>{modelLabel(m.model)}</td>
                      <td className={`${td} text-muted`}>{m.plan ? planName(m.provider) : m.provider ?? providerOf(m.model) ?? <span className="text-faint" title="An API run from before tazuna 0.1.182, which did not record its provider; several providers serve this model">Not recorded</span>}</td>
                      <td className={num}>{m.runs}</td><td className={num}>{m.plan && !m.cost ? "not billed" : money(m.cost)}</td><td className={num}>{pctText(m.cachePct)}%</td></tr>
                  ))}</tbody>
                  {/* the eight most used, the rest on request: every model ever tried made a list of 40 (design review 5) */}
                  {/* a button that looks like one: it read as a line of text until hovered (design review 6) */}
                  {s.byModel.length > 8 && <tfoot><tr><td colSpan={5} className="border-t border-line-soft p-2">
                    <button onClick={() => setAllModels(!allModels)} aria-expanded={allModels}
                      className="flex w-full items-center justify-center gap-1.5 rounded-md border border-line bg-field/60 py-1.5 text-[12.5px] text-ink-2 hover:bg-hover hover:text-ink">
                      {allModels ? "Show fewer" : `Show all ${s.byModel.length} models`}
                      <ChevronDown size={14} strokeWidth={1.75} className={`transition-transform duration-150 ${allModels ? "rotate-180" : ""}`} /></button></td></tr></tfoot>}
                </table>
              )}
            </>}
          </Section>

          {/* how the runs went is for tuning tazuna: folded at the bottom, closed (design review 9; it was a section as
              big as Spending, with a table per version) */}
          <details onToggle={(e) => setFold(e.currentTarget.open)} className="group mt-6 overflow-hidden rounded-lg border border-line bg-card">
            <summary className="flex cursor-pointer list-none items-center gap-2 px-3.5 py-2.5 text-[12.5px] hover:bg-hover [&::-webkit-details-marker]:hidden">
              <ChevronRight size={14} strokeWidth={1.5} className="flex-none text-faint transition-transform group-open:rotate-90" />
              {/* the hint under its title, not after a middle dot (design review 10) */}
              <span className="flex-1"><span className="block font-medium text-ink-2">How the runs went</span><span className="block text-[11.5px] text-faint">For tuning tazuna: clear misses and pushback by version and model{who !== "here" && ", on this computer"}</span></span>
            </summary>
            <p className="border-t border-line-soft px-3.5 py-2.5 text-[12px] leading-relaxed text-muted">The same range as Spending, read from what happened next, with nothing for you to label. A clear miss: you stopped or rewound it, it ended in an error,
            its change was thrown away, or your next message corrected it or asked the same again. Pushback: "wait, …", "why …?", "progress?".</p>
            <div className="border-t border-line-soft">
            {!went || !got?.signals ? <div className="px-3.5 py-2.5 text-[12.5px] text-faint">Reading the run log…</div>
              : went.byVersion.length === 0 ? <div className="px-3.5 py-2.5 text-[12.5px] text-muted">No runs of your own {words.within}.</div> : <>
              {went.lanes.length > 0 && <div className="grid divide-x divide-line-soft" style={{ gridTemplateColumns: `repeat(${went.lanes.length}, minmax(0, 1fr))` }}>
                {went.lanes.map((l) => <Figure key={l.lane} label={l.lane} value={`${l.missPct}%`} caption="clear misses" more={[[`${l.softPct}%`, "pushback"], [`${l.runs}`, "runs"]]} />)}
              </div>}
              <table className="w-full text-[12.5px]"><thead><tr><th className={th}>Version</th><th className={th}>Model</th>
                <th className={`${th} text-right`}>Runs</th><th className={`${th} text-right`}>Clear misses</th><th className={`${th} text-right`}>Pushback</th>
                <th className={th}>Mostly</th></tr></thead>
                <tbody>{went.byVersion.slice(0, 20).map((v) => (
                  <tr key={`${v.version}${v.model}`}><td className={td}>{v.version}</td>
                    <td className={`${td} text-ink-2`} title={v.model}>{modelLabel(v.model)}</td><td className={num}>{v.runs}</td><td className={num}>{v.missPct}%</td>
                    <td className={num}>{v.softPct}%</td><td className={`${td} text-[12px] text-muted`}>{v.top}</td></tr>
                ))}</tbody></table>
            </>}
</div>
          </details>
        </div>
      </div>
    </div>
  );
}

/** A group's heading in the account list: the account written out whole, wrapping, never cut. */
const groupHead = "flex flex-wrap items-center gap-y-0.5 bg-field/40 px-3.5 py-1.5 text-[11.5px] text-muted";

/** An OmniRoute provider as people say it: its id "openai-compatible-chat-585fa18d-…" is "OpenAI-compatible". */
const who = (p: string) => (p.startsWith("openai-compatible") ? "OpenAI-compatible" : p);

/** Every account's windows and credits, one row each. */
function RightNow({ acc, limits, balance, claude }: { acc: Accounts | null | undefined; limits?: [number, number] | null; balance?: number | null; claude?: ClaudeSetup | null }) {
  if (acc === undefined) return <div className="px-3.5 py-2.5 text-[12.5px] text-faint">Asking your accounts…</div>;
  // no reading from claude's /usage: the plan as the last reply's rate limits said it, if any
  const plan = acc?.plan ?? (limits ? [{ label: "Current session", used: limits[0], resets: "" }, { label: "Current week (all models)", used: limits[1], resets: "" }] : []);
  const credits: Credit[] = acc?.credits ?? (balance != null ? [fallbackCredit(balance)] : []);
  // an OmniRoute account with nothing used in any window (and a valid login) folds away; so do providers with no balance
  const idle = (a: Accounts["omniroute"][number]) => a.status === "valid" && a.windows.length > 0 && a.windows.every((w) => !w.unlimited && (w.used ?? 0) === 0);
  const busy = acc?.omniroute.filter((a) => !idle(a)) ?? [], quiet = acc?.omniroute.filter(idle) ?? [];
  const quietWindows = quiet.reduce((n, a) => n + a.windows.length, 0);
  const unread = credits.filter((c) => !c.left);
  // the true state of Claude: not installed, or not signed in (it said "not logged in to a subscription" with no claude at all)
  const why = claude?.claude === null ? "Claude Code isn't installed" : claude?.claude_login === false ? "Claude isn't signed in" : "no plan has reported its use yet";
  if (!plan.length && !credits.length && !acc?.omniroute.length) return <div className="px-3.5 py-2.5 text-[12.5px] text-muted">Nothing to read yet: {why}, and no readable provider balance is set up.</div>;
  return <>
    {/* each account a group under its heading, as OmniRoute's (until desktop 0.1.82 "Claude plan" and "credit" under every row) */}
    {plan.length > 0 && <div className={groupHead}><span className="font-medium text-ink-2">Claude plan</span></div>}
    {plan.map((r) => <Meter key={r.label} name={windowName(r.label)} used={r.used} at={parseReset(r.resets)} />)}
    {/* each OmniRoute account under its own heading, written out whole and wrapping (provider, account, plan, login); its
        windows below by name alone. In one 200 px line under each window the account and plan were cut to "…" with no way
        to read them (the user, desktop 0.1.80) */}
    {busy.map((a) => (
      <div key={`${a.provider}${a.name}`}>
        <div className={groupHead}>
          <span className="font-medium text-ink-2">OmniRoute</span><Sep />{who(a.provider)}{a.name && <><Sep /><span className="break-all">{a.name}</span></>}
          {a.plan && <><Sep />{a.plan}</>}{a.status !== "valid" && <><Sep /><span className="text-bad">login {a.status}</span></>}
        </div>
        {a.windows.map((w, i) => w.unlimited
          ? <div key={i} className="flex items-center gap-3.5 px-3.5 py-2.5 text-[12.5px]"><span className="w-[200px] flex-none text-ink">{[w.group, w.window].filter(Boolean).join(", ") || "Quota"}</span><span className="text-muted">unlimited</span></div>
          : <Meter key={i} name={[w.group, w.window].filter(Boolean).join(", ").replace(/^quota$/, "Quota") || "Quota"} used={w.used} at={w.resets ? Date.parse(w.resets) : undefined} />)}
      </div>
    ))}
    {quiet.length > 0 && <Fold label={`${quietWindows} window${quietWindows === 1 ? "" : "s"} at 0%`} note={`${quiet.length} OmniRoute account${quiet.length === 1 ? "" : "s"}`}>
      {quiet.map((a) => <div key={`${a.provider}${a.name}`}>
        <div className={groupHead}><span className="font-medium text-ink-2">OmniRoute</span><Sep />{who(a.provider)}{a.name && <><Sep /><span className="break-all">{a.name}</span></>}{a.plan && <><Sep />{a.plan}</>}</div>
        {a.windows.map((w, i) => <Meter key={i} name={[w.group, w.window].filter(Boolean).join(", ").replace(/^quota$/, "Quota") || "Quota"} used={w.used} at={w.resets ? Date.parse(w.resets) : undefined} />)}
      </div>)}
    </Fold>}
    {credits.length > 0 && <div className={groupHead}><span className="font-medium text-ink-2">Credit with each provider</span></div>}
    {credits.filter((c) => c.left).map((c) => credit(c))}
    {unread.length > 0 && <Fold label={`${unread.length} provider${unread.length === 1 ? " doesn't" : "s don't"} report a balance`} note={unread.map((c) => c.provider).join(", ")} right="their pages">
      {unread.map((c) => credit(c))}
    </Fold>}
    {acc && acc.plan_notes.length > 0 && <Contributing notes={acc.plan_notes} />}
  </>;
}

/** Rows that need no look, folded under one line that opens on a click: accounts with nothing used, providers whose
 * balance no API tells (design review 9: eight empty 0% bars in a row on the user's page). */
function Fold({ label, note, right, children }: { label: string; note?: string; right?: string; children: ReactNode }) {
  return (
    <details className="group">
      <summary className="flex cursor-pointer list-none items-center gap-2 px-3.5 py-2.5 text-[12.5px] text-ink-2 hover:bg-hover [&::-webkit-details-marker]:hidden">
        <ChevronRight size={14} strokeWidth={1.5} className="flex-none text-faint transition-transform group-open:rotate-90" />
        <span className="flex flex-1 items-center">{label}{note && <><Sep /><span className="text-faint">{note}</span></>}</span>
        {right && <span className="text-[11.5px] text-faint">{right}</span>}
      </summary>
      <div className="divide-y divide-line-soft border-t border-line-soft">{children}</div>
    </details>
  );
}

/** One provider's credit: what is left, in its level's colour as the status bar has it (health.ts creditLevel: red past
 * zero, used up or a window at 90%, amber low, a window at 75% or a key that may not read it), a plan's windows as meters
 * under it (its line without their summary: "(experimental)", "108 of 135 requests left"); where its API does not tell,
 * its page. */
function credit(c: Credit) {
  const tone = { out: "text-bad", low: "text-warn", ok: "", unknown: "" }[creditLevel(c)];
  const left = c.windows?.length ? c.left?.replace(/^(?:[\w -]+? \d+%, )*[\w -]+? \d+% used,? ?/, "") : c.left;
  return (
    <div key={c.provider}>
      <div className="flex items-center gap-3.5 px-3.5 py-2.5 text-[12.5px]">
        <span className="w-[200px] flex-none text-ink">{c.provider}</span>
        {c.left ? <><span className="flex-1" /><span className={`tabular-nums ${tone || "text-muted"}`}><span className={`font-medium ${tone || "text-ink"}`}>{left?.replace(/ (left|over).*/, "")}</span>{left?.match(/ (left|over).*/)?.[0]}</span></>
          : <><span className="flex-1" />{/* why is on the fold these rows sit under */}
            <button onClick={() => core.openLink(c.page).catch(() => {})} className={`flex items-center gap-1 ${quietButton}`}>{/* OpenAI's wording for its usage page */}{c.provider === "ChatGPT" ? "Manage usage" : "Open its page"}<ExternalLink size={12} strokeWidth={1.5} /></button></>}
      </div>
      {c.windows?.map((w, i) => <Meter key={i} name={w.window || "Quota"} used={w.used} at={w.resets ? Date.parse(w.resets) : undefined} />)}
    </div>
  );
}

type Period = { period: string; stats: string; items: { pct: number; title: string; detail?: string; run?: string }[]; tops: { label: string; items: [string, string][] }[] };

/** claude's "What's contributing to your usage?" lines as periods: "Last 24h · 865 requests · 7 sessions", then
 * "  98%  Start fresh when you switch tasks · run /clear" and "  Top skills: /a 3%, /b 1%". */
export function periods(notes: string[]): Period[] {
  const out: Period[] = [];
  for (const n of notes) {
    const head = n.match(/^Last (\S+) · (.*)$/);
    if (head) { out.push({ period: head[1], stats: head[2], items: [], tops: [] }); continue; }
    const p = out.at(-1);
    const item = n.match(/^\s*(\d+)%\s+(.*?)(?: · (.*))?$/);
    const top = n.match(/^\s*Top ([^:]+):\s*(.*)$/);
    if (p && item) {
      const run = item[3]?.match(/^run (\/\S+)$/)?.[1];
      p.items.push({ pct: +item[1], title: item[2], detail: run ? undefined : item[3], run });
    } else if (p && top) p.tops.push({ label: top[1], items: top[2].split(/,\s*/).map((x) => { const m = x.match(/^(.*?)\s+(\d+%)$/); return m ? [m[1], m[2]] : [x, ""]; }) });
  }
  return out;
}

/** What made the plan's use, as claude's /usage tells it: one period at a time, each cause with its share as a bar and
 * the command that helps as a chip, the top skills, subagents and MCP servers as tags. Until desktop 0.1.72 claude's text
 * as it came, indented lines under a "What's contributing" fold (the user: "cluttered and ugly"). */
function Contributing({ notes }: { notes: string[] }) {
  const all = useMemo(() => periods(notes), [notes]);
  const [at, setAt] = useState(0);
  const p = all[Math.min(at, all.length - 1)];
  const name = (x: string) => x.replace(/^(\d+)h$/, "$1 hours").replace(/^(\d+)d$/, "$1 days");
  const lead = "w-[96px] flex-none";
  return (
    <details className="group">
      <summary className="flex cursor-pointer list-none items-center gap-2 px-3.5 py-2.5 text-[12.5px] text-ink-2 hover:bg-hover [&::-webkit-details-marker]:hidden">
        <ChevronRight size={14} strokeWidth={1.5} className="flex-none text-faint transition-transform group-open:rotate-90" />
        <span className="flex-1">What's contributing to your Claude usage</span>
        <span className="text-[11.5px] text-faint">approximate, this machine only</span>
      </summary>
      {!p ? <pre className="border-t border-line-soft px-3.5 py-2.5 whitespace-pre-wrap font-sans text-[12px] leading-relaxed text-muted">{notes.filter((n) => !n.startsWith("Approximate")).join("\n")}</pre> : (
        <div className="border-t border-line-soft pb-1.5">
          <div className="flex items-center gap-3 px-3.5 pb-1 pt-2.5">
            {all.length > 1 && <Segmented label="Period" value={String(all.indexOf(p))} options={all.map((q, i) => [String(i), `Last ${name(q.period)}`] as const)} onChange={(i) => setAt(Number(i))} />}
            <span className="ml-auto text-[11.5px] tabular-nums text-faint">{unDot(p.stats)}</span>
          </div>
          {p.items.map((it) => (
            <div key={it.title} className="flex items-center gap-3.5 px-3.5 py-[7px] text-[12.5px]">
              <span className={`${lead} flex items-center gap-2`} title={`${it.pct}% of the period's use`}>
                <span className="w-9 text-right font-medium tabular-nums text-ink">{it.pct}%</span>
                <span className="h-1 flex-1 overflow-hidden rounded bg-line"><i className="block h-full rounded bg-live" style={{ width: `${Math.min(100, it.pct)}%` }} /></span>
              </span>
              <span className="min-w-0 flex-1"><span className="block text-ink">{it.title}</span>{it.detail && <span className="block text-[11.5px] text-faint">{it.detail}</span>}</span>
              {it.run && <code className="flex-none rounded-[5px] border border-line bg-sidebar px-1.5 py-px font-mono text-[11.5px] text-muted" title={`run ${it.run} in Claude Code`}>{it.run}</code>}
            </div>
          ))}
          {p.tops.length > 0 && <div className="mx-3.5 mt-1 space-y-1.5 border-t border-line-soft pt-2.5 pb-1">
            {p.tops.map((t) => (
              <div key={t.label} className="flex items-baseline gap-3.5 text-[12px]">
                <span className={`${lead} text-faint`}>{t.label.charAt(0).toUpperCase() + t.label.slice(1)}</span>
                <span className="flex min-w-0 flex-wrap gap-1.5">{t.items.map(([n, pct]) => (
                  <span key={n} className="rounded-md border border-line-soft bg-sidebar px-1.5 py-px"><span className="text-ink-2">{n}</span>{pct && <span className="ml-1 tabular-nums text-faint">{pct}</span>}</span>
                ))}</span>
              </div>
            ))}
          </div>}
        </div>
      )}
    </details>
  );
}

/** Whose numbers: all of the user's computers, this one, or one of the others. */
function ComputerMenu({ value, here, others, onChoose }: { value: string; here: string | null; others: Synced["others"]; onChoose: (id: string) => void }) {
  const [at, setAt] = useState<{ x: number; y: number } | null>(null), button = useRef<HTMLButtonElement>(null);
  const items: [string, string, string?][] = [["all", "All computers"], ["here", here || "This computer", "this one"], ...others.map((o): [string, string, string?] => [o.id, o.name, o.gone ? "unlinked" : undefined])];
  return <>
    <button ref={button} onClick={(e) => { const r = e.currentTarget.getBoundingClientRect(); setAt(at ? null : { x: r.right - 200, y: r.bottom + 6 }); }} aria-haspopup="menu" aria-expanded={!!at} aria-label={`Computer: ${items.find(([id]) => id === value)?.[1]}`}
      className={`flex max-w-[220px] items-center gap-1 ${quietButton}`}><span className="truncate">{items.find(([id]) => id === value)?.[1]}</span><ChevronDown size={13} strokeWidth={1.5} className="flex-none text-faint" /></button>
    {at && <PopMenu at={at} label="Computer" anchor={button.current} onClose={() => setAt(null)}>
      {items.map(([id, name, more], i) => <Fragment key={id}>{i === 1 && <MenuRule />}
        <button role="menuitem" onClick={() => { setAt(null); onChoose(id); }} className={menuItem}><span className="min-w-0 flex-1 truncate">{name}</span>{more && <span className="text-faint">{more}</span>}
          {value === id && <Check size={14} strokeWidth={1.75} className="flex-none text-muted" />}</button></Fragment>)}
    </PopMenu>}
  </>;
}

/** The range's button and its menu (PopMenu: the arrows, Esc): the presets, All and a range picked by hand, the chosen one
 * ticked. Nine keys in a Segmented were wider than the heading's row. */
function RangeMenu({ choice, label, onChoose }: { choice: Choice; label: string; onChoose: (k: Choice["key"]) => void }) {
  const [at, setAt] = useState<{ x: number; y: number } | null>(null), button = useRef<HTMLButtonElement>(null);
  const items: [Choice["key"], string][] = [...RANGES.map(([k, , l]) => [k, l] as [Choice["key"], string]), ["all", "All time"], ["custom", "Custom range…"]];
  return <>
    <button ref={button} onClick={(e) => { const r = e.currentTarget.getBoundingClientRect(); setAt(at ? null : { x: r.right - 200, y: r.bottom + 6 }); }} aria-haspopup="menu" aria-expanded={!!at}
      className={`flex items-center gap-1 tabular-nums ${quietButton}`}>{label}<ChevronDown size={13} strokeWidth={1.5} className="text-faint" /></button>
    {at && <PopMenu at={at} label="Range" anchor={button.current} onClose={() => setAt(null)}>
      {/* the minutes and hours, the days, then all of it and a range by hand, apart under rules */}
      {items.map(([k, l], i) => <Fragment key={k}>{(i === 4 || i === 7) && <MenuRule />}
        <button role="menuitem" onClick={() => { setAt(null); onChoose(k); }} className={menuItem}><span className="flex-1">{l}</span>
          {choice.key === k && <Check size={14} strokeWidth={1.75} className="text-muted" />}</button></Fragment>)}
    </PopMenu>}
  </>;
}

/** One bar per unit of the range (a minute to a month, lib/usage.ts) from a shared baseline, the plan's part and the paid
 * part stacked; hover or focus shows the bar. Its times on the app's one clock, its dates as every other date in the
 * window ("Nov 6", not "2026-11-06": design review 10). */
function Bars({ bars, unit, plans, within }: { bars: Bar[]; unit: Unit; /** what the plans' part is called: "Claude plan", "Plans" */ plans: string;
  /** the range in words, for its empty line: "in the last hour" */ within: string }) {
  const [at, setAt] = useState<number | null>(null);
  const max = Math.max(...bars.map((d) => d.plan + d.api), 0);
  if (max === 0) return <div className="px-3.5 py-2.5 text-[12.5px] text-muted">Nothing spent {within}.</div>;
  const d = at == null ? null : bars[at], now = Date.now() / 1000, name = (b: Bar) => barName(b.at, unit, now);
  return (
    <div className="relative px-3.5 pb-2.5 pt-3.5">
      {/* one stop for the keyboard, the arrows along the bars (each bar was a stop of its own and a click did nothing,
          design review 7) */}
      <div className="flex h-[110px] items-end gap-[3px] rounded-sm" onMouseLeave={() => setAt(null)} tabIndex={0} role="group"
        aria-label={d ? `${name(d)}: ${money(d.api)} billed, ${money(d.plan)} at plan API prices, not billed, ${d.runs} runs` : `Spending per ${unit}, ${name(bars[0])} to ${name(bars[bars.length - 1])}: arrows move along the bars`}
        onFocus={() => setAt((a) => a ?? bars.length - 1)} onBlur={() => setAt(null)}
        onKeyDown={(e) => { const n = e.key === "ArrowLeft" ? -1 : e.key === "ArrowRight" ? 1 : e.key === "Home" ? -bars.length : e.key === "End" ? bars.length : 0;
          if (n) { e.preventDefault(); setAt((a) => Math.max(0, Math.min(bars.length - 1, (a ?? bars.length - 1) + n))); } }}>
        {bars.map((bar, i) => (
          <span key={bar.at} onMouseEnter={() => setAt(i)} aria-hidden="true" className="flex h-full min-w-0 flex-1 flex-col justify-end">
            {/* the paid part solid on top, the plan's (counted at API prices, not billed) light under it: one colour in two
                strengths; the paid part was a dark pixel-high cap nobody could see (design review 10) */}
            <span className={`block w-full rounded-t-[3px] ${at === i ? "bg-live-ink" : "bg-live"}`} style={{ height: bar.api ? `${Math.max(3, (100 * bar.api) / max)}%` : 0 }} />
            <span className={`block w-full ${bar.api ? "" : "rounded-t-[3px]"} ${at === i ? "bg-[color-mix(in_srgb,var(--live)_64%,var(--card))]" : "bg-[color-mix(in_srgb,var(--live)_50%,var(--card))]"}`} style={{ height: bar.plan ? `${Math.max(2, (100 * bar.plan) / max)}%` : 0 }} />
          </span>
        ))}
      </div>
      <div className="mt-1.5 flex justify-between text-[11px] tabular-nums text-faint"><span>{name(bars[0])}</span><span>max {money(max)} {perUnit(unit)}</span><span>{name(bars[bars.length - 1])}</span></div>
      <div className="mt-1.5 flex gap-3.5 text-[11.5px] text-muted">
        <span className="flex items-center gap-1.5"><i className="size-2 rounded-sm bg-[color-mix(in_srgb,var(--live)_50%,var(--card))]" />{plans}, at API prices</span>
        <span className="flex items-center gap-1.5"><i className="size-2 rounded-sm bg-live" />Paid APIs</span>
      </div>
      {d && (
        <div className="pointer-events-none absolute top-0 z-10 -translate-x-1/2 whitespace-nowrap rounded-md border border-line-strong bg-card px-2.5 py-1.5 text-[12px] tz-float"
          style={{ left: `clamp(122px, ${((at! + 0.5) / bars.length) * 100}%, 100% - 122px)` }}>
          <div className="mb-1 font-medium text-ink">{name(d)}, {d.runs} run{d.runs === 1 ? "" : "s"}</div>
          <div className="flex justify-between gap-4 tabular-nums text-muted">API billed <b className="font-medium text-ink">{money(d.api)}</b></div>
          {d.plan > 0 && <div className="flex justify-between gap-4 tabular-nums text-muted">Plan, not billed <span>{money(d.plan)}</span></div>}
        </div>
      )}
    </div>
  );
}
