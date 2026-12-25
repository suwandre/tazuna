// What all computers used, or one of them.
import { useEffect, useMemo, useState } from "react";
import { Ridges, Tiles, useGo } from "./charts.tsx";
import { change, long, many, month, sum, usd, type Data, type Range } from "./data.ts";
import { Pick } from "./parts.tsx";

/** What the usage page shows is in its address, so a reload, the way back and a link from another page find it. */
let last: [Range, string] = ["30", "all"];
/** The next one who signs in starts with the last thirty days. */
export const startOver = () => { last = ["30", "all"]; };
const where = (): [Range, string] => { const [, a, b] = location.hash.split("/"); return a ? [(["7", "30", "12"].includes(a) ? a : "30") as Range, b ?? "all"] : last; };
export function Usage({ d, words }: { d: Data; /** there is a recovery key */ words: boolean }) {
  const [[range, only], pick] = useState(where), setRange = (v: Range) => pick([v, only]), setOnly = (v: string) => pick([range, v]), one = d.computers.some((c) => String(c.c) === only) ? +only : null, [table, setTable] = useState(false), s = useMemo(() => sum(d, range, one), [d, range, one]), more = useMemo(() => change(d, range, one), [d, range, one]);
  useEffect(() => { last = [range, only]; history.replaceState(null, "", `#usage/${range}${one === null ? "" : `/${one}`}`); }, [range, one]); useEffect(() => { const f = () => pick(where()); addEventListener("hashchange", f); return () => removeEventListener("hashchange", f); }, []);
  const [plan, paid, fresh, cached, out] = useGo([s.plan, s.paid, s.fresh, s.cached, s.out]), all = Math.max(1, fresh + cached + out), head = s.models.slice(0, 6), rest = s.models.slice(6), most = Math.max(0.01, ...s.models.map((m) => m.usd)), when = { 7: "In the last seven days", 30: "In the last thirty days", 12: "In the last twelve months" }[range];
  const sizes = useGo([...head, ...Array(6 - head.length).fill({ usd: 0 })].map((m) => m.usd / most));
  const tokens = <section><h2>Tokens</h2><p class="big">{s.n ? Math.round((cached / all) * 100) : 0}% <span>of {many(s.n ? all : 0)} came from the cache</span></p><span class="split" role="img" aria-label={`Cache ${many(s.cached)}, new input ${many(s.fresh)}, written ${many(s.out)}`}><i style={{ flexGrow: s.cached }} /><i style={{ flexGrow: s.fresh }} /><i style={{ flexGrow: s.out }} /></span><p class="three"><span><i />Cache {many(cached)}</span><span><i />New input {many(fresh)}</span><span><i />Written {many(out)}</span></p></section>;
  return <>
    <div class="over"><Pick kind="seg" label="How far back" value={range} on={setRange} of={[["7", "7 days"], ["30", "30 days"], ["12", "12 months"]]} />{d.computers.length > 1 && <Pick kind="seg" label="Computer" value={one === null ? "all" : only} on={setOnly} of={[["all", "All computers"], ...d.computers.map((c) => [String(c.c), c.name] as [string, string])]} />}</div>
    <h1 class="said">{when} your plans covered <span class="sum"><i class="key plan" />{usd(plan)}</span> and you paid <span class="sum"><i class="key paid" />{usd(paid)}</span>.</h1>
    <p class="note">{more && <><b>{more}.</b> </>}Both at the providers' API prices; a plan costs what it costs, however much of this it covers.</p>
    {!words && <p class="note hint">You have no recovery key yet: if your passkey gets lost, so does this page. <a href="#account">Make one</a></p>}
    <Tiles bars={s.bars} every={5}><button class="as" type="button" aria-expanded={table} onClick={() => setTable(!table)}>{table ? "Hide the table" : "Show as a table"}</button></Tiles>
    {table && <div class="table"><table><thead><tr><th>{range === "12" ? "Month" : "Day"}</th><th>Covered by plans</th><th>Paid</th><th>Replies</th></tr></thead><tbody>{[...s.bars].reverse().map((b) => <tr key={b.from}><td>{range === "12" ? month(b.from) : long(b.from)}</td><td>{usd(b.plan)}</td><td>{usd(b.paid)}</td><td>{b.n}</td></tr>)}</tbody></table></div>}
    <div class="two">
      <div class="col"><section><h2>When it worked for you</h2><p class="sub">Replies by hour of the day, the newest in front.</p><Ridges rows={s.ridges} /></section>{d.plans.length > 0 && tokens}</div>
      <div class="col">
        {d.plans.length > 0 && <section><h2>Left on your plan</h2><ul class="left">{d.plans.map((p) => <li key={p.name}><span class="what">{p.name}</span><span class="n">{p.left}%</span><span class="bar"><i class="plan" style={{ width: `${p.left}%` }} /></span><span class="sub">Full again {p.resets}</span></li>)}</ul></section>}
        <section><h2>Models</h2><ul class="models">{head.map((m, i) => <li key={`${m.m}${m.paid}`}><span class="what">{d.models[m.m]}{m.paid && <small> paid</small>}</span><span class="n">{m.usd ? usd(m.usd) : "free"}</span><span class="bar"><i class={m.paid ? "paid" : "plan"} style={{ width: `${Math.max(0.4, sizes[i] * 100)}%` }} /></span></li>)}{rest.length > 0 && <li class="rest"><span class="what">{rest.length} more</span><span class="n">{usd(rest.reduce((n, m) => n + m.usd, 0))}</span></li>}{!head.length && <li class="rest">Nothing in this time.</li>}</ul></section>
        {d.plans.length === 0 && tokens}
      </div>
    </div>
  </>;
}
