// An answer's table: a heading sorts it, and the row under it copies it (as cells or CSV) or shows it as a chart of its own
// numbers. All from the text the model wrote: it is told nothing of this and spends nothing on it.
import { ArrowDown, ArrowUp, ArrowUpDown, ChartBar, Table2 } from "lucide-react";
import { useMemo, useRef, useState, type CSSProperties, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { asCsv, asTabs, named, numbers } from "../lib/cells";
import { glide, reorder } from "../lib/glide";
import { wide } from "../lib/wide";
import { Segmented } from "./Controls";
import { CopyWords, useCopy } from "./Copied";

type Sort = { by: number; down: boolean } | null;
const align = (a?: string): CSSProperties => ({ textAlign: a === "r" ? "right" : a === "c" ? "center" : "left" });
// a column that only counts or names its rows is nothing to draw
const COUNTS = /^(?:#|no\.?|nr\.?|rank|id|pr|line|year|)$/i;

function CopyText({ text, title, children }: { text: () => string; title: string; children: string }) {
  const [done, copy] = useCopy("Could not copy the table. Select it and copy manually.");
  return <button type="button" onClick={() => copy(text())} title={title}><CopyWords done={done != null}>{children}</CopyWords></button>;
}

/** `text`: the table as written; `read`: its cells as plain words, the heading first; `heads` and `row`: as they are drawn.
 * `live`: it is still being written, so it only reads. */
export function AnswerTable({ text, n, live, aligns, read, heads, row }: {
  text: string; n: number; live: boolean; aligns: string; read: () => string[][]; heads: ReactNode[]; row: (i: number) => ReactNode;
}) {
  const [sort, setSort] = useState<Sort>(null), [view, setView] = useState<"table" | "chart">("table"), [picked, setPicked] = useState<number | null>(null);
  const body = useRef<HTMLDivElement>(null), rows = useRef<HTMLTableSectionElement>(null), bars = useRef<HTMLDivElement>(null);
  const data = useMemo(() => {
    if (live) return null;
    const [head, ...all] = read(), cells = all.map((r) => head.map((_, c) => r[c] ?? "")), nums = head.map((_, c) => numbers(cells.map((r) => r[c])));
    const label = Math.max(0, nums.findIndex((v) => !v)), names = head.map(named);
    const cols = nums.flatMap((v, c) => (v && c !== label && v.filter((x) => x != null).length > 1 && !COUNTS.test(names[c].name) ? [c] : []));
    // (two columns of one name but for their units keep them)
    return { head, cells, nums, label, cols, units: names.map((x) => x.unit), names: names.map((x, c) => (names.some((y, d) => d !== c && y.name === x.name) ? head[c] : x.name)) };
  }, [live, text]);
  const order = useMemo(() => {
    const at = Array.from({ length: n }, (_, i) => i);
    if (!sort || !data) return at;
    const { by, down } = sort, v = data.nums[by], say = new Intl.Collator(undefined, { numeric: true, sensitivity: "base" }), of = (i: number) => data.cells[i][by];
    const none = (i: number) => (v ? v[i] == null : !of(i)); // (a cell with nothing in it is last either way)
    return at.sort((a, b) => Number(none(a)) - Number(none(b)) || (none(a) ? 0 : (down ? -1 : 1) * (v ? v[a]! - v[b]! : say.compare(of(a), of(b)))) || a - b);
  }, [sort, data, n]);
  /** A column's first way (numbers from the largest, names from A), its other way, then the table's own order again. */
  const next = (by: number): Sort => { const first = !!data?.nums[by]; return sort?.by !== by ? { by, down: first } : sort.down === first ? { by, down: !first } : null; };
  const cols = data?.cols ?? [], measure = picked ?? cols[0], sortable = !!data && n > 1, all = () => [data!.head, ...order.map((i) => data!.cells[i])];
  const way = !sort || !data ? "In the table's order" : `${data.nums[sort.by] ? (sort.down ? "Largest first" : "Smallest first") : sort.down ? "Z to A" : "A to Z"}${sort.by !== measure ? `, by ${data.names[sort.by]}` : ""}`;
  return (
    <div className="tz-table">
      <div ref={body}>
        {data && view === "chart"
          ? <div className="tz-chart" data-copy={asTabs(all())}>
            <div className="tz-chart-by">
              {cols.length > 1 && <Segmented wrap label="Column" value={String(measure)} options={cols.map((c) => [String(c), data.names[c]] as const)} onChange={(v) => reorder(bars.current, () => { setPicked(+v); if (sort) setSort({ by: +v, down: sort.down }); })} />}
              <button type="button" title="Change the order" onClick={() => reorder(bars.current, () => setSort(next(measure)))}><ArrowUpDown size={12} strokeWidth={1.5} />{way}</button>
            </div>
            <Bars box={bars} data={data} order={order} measure={measure} />
          </div>
          : <div className="table-wrap"><div className="tz-cut"><div className="tz-long"><table ref={wide}>
            <thead><tr>{heads.map((h, c) => {
              const on = sort?.by === c ? sort : null, Mark = on ? (on.down ? ArrowDown : ArrowUp) : ArrowUpDown, mark = <Mark size={11} strokeWidth={1.75} aria-hidden="true" />;
              return <th key={c} scope="col" style={align(aligns[c])} aria-sort={on ? (on.down ? "descending" : "ascending") : undefined}>
                {/* (the arrow's room is there from the start: a table written to its end does not get wider) */}
                <button type="button" disabled={!sortable} title={sortable ? `Sort by ${data!.names[c] || `column ${c + 1}`}` : undefined} onClick={() => reorder(rows.current, () => setSort(next(c)))}>{aligns[c] === "r" && mark}<span>{h}</span>{aligns[c] !== "r" && mark}</button></th>;
            })}</tr></thead>
            <tbody ref={rows}>{order.map((i) => row(i))}</tbody>
          </table></div></div></div>}
      </div>
      {data && n > 0 && <div className="tz-table-tools" data-holds>
        {cols.length > 0 && n > 1 && <Segmented label="Show as" value={view} options={[["table", <span key="t"><Table2 size={13} strokeWidth={1.5} />Table</span>], ["chart", <span key="c"><ChartBar size={13} strokeWidth={1.5} />Chart</span>]]} onChange={(v) => glide(body.current, () => setView(v))} />}
        <CopyText text={() => asTabs(all())} title="Copy the table: its cells go into a sheet's">Copy</CopyText>
        <CopyText text={() => asCsv(all())} title="Copy the table as CSV">Copy as CSV</CopyText>
      </div>}
    </div>
  );
}

type Data = { head: string[]; cells: string[][]; nums: ((number | null)[] | null)[]; label: number; cols: number[]; units: (string | undefined)[]; names: string[] };
type Tip = { i: number; x: number; y: number } | null;

/** One bar for each row, from nothing at zero: a negative one goes the other way. */
function Bars({ box, data, order, measure }: { box: React.RefObject<HTMLDivElement | null>; data: Data; order: number[]; measure: number }) {
  const { cells, label, units } = data, vals = data.nums[measure]!, said = vals.filter((v) => v != null), tip = useRef<(t: Tip) => void>(() => {});
  const low = Math.min(0, ...said), span = Math.max(0, ...said) - low || 1, zero = (-low / span) * 100;
  const room = { "--tz-label": `min(38%, ${Math.min(28, Math.max(...cells.map((r) => r[label].length)) + 1)}ch)`, "--tz-value": `${Math.min(24, Math.max(...cells.map((r) => r[measure].length)) + 2)}ch`, "--tz-zero": `${zero}%` } as CSSProperties;
  const keys = (e: React.KeyboardEvent) => {
    const all = [...box.current!.children] as HTMLElement[], at = all.indexOf(document.activeElement as HTMLElement), to = e.key === "ArrowDown" ? at + 1 : e.key === "ArrowUp" ? at - 1 : e.key === "Home" ? 0 : e.key === "End" ? all.length - 1 : -1;
    if (at < 0 || !all[to]) return;
    e.preventDefault(); all[to].focus();
  };
  return (
    <>
      <div ref={box} role="list" aria-label={`${data.names[measure]} by ${data.names[label] || "row"}`} className="tz-bars" style={room} onKeyDown={keys} onPointerLeave={() => tip.current(null)}>
        {order.map((i, k) => {
          const v = vals[i], end = v == null ? zero : ((v - low) / span) * 100;
          return (
            <div key={i} role="listitem" tabIndex={k ? -1 : 0} aria-label={`${cells[i][label]}: ${cells[i][measure] || "nothing"}`} onPointerMove={(e) => tip.current({ i, x: e.clientX, y: e.clientY })}
              onFocus={(e) => { if (e.currentTarget.matches(":focus-visible")) { const r = e.currentTarget.getBoundingClientRect(); tip.current({ i, x: r.left + r.width / 2, y: r.bottom - 8 }); } }} onBlur={() => tip.current(null)}>
              <span>{cells[i][label]}</span>
              <div className="tz-plot">{v != null && <i className={v < 0 ? "under" : undefined} style={{ left: `${Math.min(zero, end)}%`, width: `${Math.abs(end - zero)}%` }} />}<b style={{ left: `${Math.max(zero, end)}%` }}>{cells[i][measure]}</b></div>
            </div>
          );
        })}
      </div>
      {units[measure] && <p className="tz-unit" style={room}><span>{units[measure]}</span></p>}
      <Card data={data} bind={tip} />
    </>
  );
}

/** All of a row's numbers beside the pointer (or under the row the keyboard is on). */
function Card({ data, bind }: { data: Data; bind: React.RefObject<(t: Tip) => void> }) {
  const [at, setAt] = useState<Tip>(null), box = useRef<HTMLDivElement>(null);
  bind.current = setAt;
  if (!at) return null;
  const w = box.current?.offsetWidth ?? 220, h = box.current?.offsetHeight ?? 40 + data.cols.length * 20;
  return createPortal(
    <div ref={box} aria-hidden="true" className="tz-card" style={{ left: Math.max(8, Math.min(at.x + 14, innerWidth - w - 12)), top: at.y + 16 + h > innerHeight - 8 ? at.y - h - 10 : at.y + 16 }}>
      <p>{data.cells[at.i][data.label]}</p>
      <div>{data.cols.map((c) => <div key={c}><b>{data.cells[at.i][c] || "-"}</b><span>{data.head[c]}</span></div>)}</div>
    </div>, document.body);
}
