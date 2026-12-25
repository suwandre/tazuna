import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { usd, type Bucket, type Sum } from "./data.ts";

export const calm = matchMedia("(prefers-reduced-motion: reduce)");
/** Numbers that go to their new value in a quarter of a second instead of jumping. A list of another length starts from nothing, and nothing goes before `on`. */
export function useGo(to: number[], on = true): number[] {
  const now = useRef(to), [, draw] = useState(0), key = on ? to.join() : "";
  const first = useRef(true);
  useLayoutEffect(() => {
    if (!on) return;
    if (calm.matches) { first.current = false; now.current = to; draw((n) => n + 1); return; }
    const from = first.current || now.current.length !== to.length ? to.map(() => 0) : now.current, t0 = performance.now(), ms = first.current ? 620 : 280; first.current = false; let id = 0;
    now.current = from; const step = (t: number) => { const k = Math.min(1, Math.max(0, (t - t0) / ms)), e = 1 - (1 - k) ** 3; now.current = to.map((v, i) => from[i] + (v - from[i]) * e); draw((n) => n + 1); if (k < 1) id = requestAnimationFrame(step); };
    draw((n) => n + 1); id = requestAnimationFrame(step); return () => cancelAnimationFrame(id);
  }, [key]);
  return on && now.current.length === to.length && !first.current ? now.current : to.map(() => 0);
}
function useWidth() { const ref = useRef<HTMLDivElement>(null), [w, set] = useState(0); useLayoutEffect(() => { const o = new ResizeObserver(() => set(ref.current?.clientWidth ?? 0)); o.observe(ref.current!); set(ref.current!.clientWidth); return () => o.disconnect(); }, []); return [ref, w] as const; }

const STEPS = [0.05, 0.1, 0.15, 0.2, 0.25, 0.3, 0.4, 0.5, 0.75, 1, 1.5, 2, 2.5, 3, 4, 5, 7.5, 10, 15, 20, 25, 30, 40, 50, 75, 100, 150, 200, 300, 400, 500, 750, 1000];
/** What was used, day by day, in tiles that are each worth the same: the paid ones at the bottom, what a plan covered on them. */
export function Tiles({ bars, every, children }: { bars: Bucket[]; every: number; children?: preact.ComponentChildren }) {
  const [ref, w] = useWidth(), [at, setAt] = useState<number | null>(null), small = w < 620, P = small ? 10 : 14, G = small ? 2 : 3, H = small ? 170 : 238, slot = w / bars.length;
  const wide = Math.max(1, Math.floor((slot - (bars.length > 12 ? 5 : 12)) / P)), high = Math.floor((H - 22) / P), most = Math.max(0.01, ...bars.map((b) => b.plan + b.paid)), one = STEPS.find((s) => most / s <= wide * high - 1) ?? 2000;
  // (in tiles, not in money: what a tile is worth changes at once, and old money in new tiles would shoot out of the picture)
  const go = useGo(bars.flatMap((b) => [b.paid / one, b.plan / one]), w > 0), top = bars.reduce((k, b, i) => (b.plan + b.paid > bars[k].plan + bars[k].paid ? i : k), 0);
  // from `a` to `b` in tiles, the first and the last one as wide as what is in them
  const run = (x: number, a: number, b: number) => { let d = ""; for (let i = Math.floor(a); i < b - 0.02; i++) { const p = Math.max(0, a - i), q = Math.min(1, b - i), l = Math.max(2, (q - p) * (P - G) - (p ? 1 : 0)); d += `M${(x + (i % wide) * P + p * (P - G) + (p ? 1 : 0)).toFixed(1)} ${H - (Math.floor(i / wide) + 1) * P}h${l.toFixed(1)}v${P - G}h-${l.toFixed(1)}z`; } return d; };
  let paid = "", plan = ""; const tall: number[] = [];
  bars.forEach((_, i) => { const x = i * slot + (slot - wide * P + G) / 2; const a = go[i * 2], b = a + go[i * 2 + 1]; paid += run(x, 0, a); plan += run(x, a, b); tall.push(Math.ceil((b - 0.02) / wide) * P); });
  const near = at === null ? 0 : Math.max(...tall.filter((_, i) => Math.abs(i - at) * slot < 120));
  const b = at === null ? null : bars[at], cx = at === null ? 0 : (at + 0.5) * slot, find = (e: PointerEvent) => { const r = ref.current!.getBoundingClientRect(); setAt(Math.min(bars.length - 1, Math.max(0, Math.floor((e.clientX - r.left) / slot)))); };
  useEffect(() => setAt(null), [bars.length]);
  return <figure class="chart">
    <figcaption><span><i class="key plan" />Covered by plans</span><span><i class="key paid" />Paid</span><span>One tile is <b>{one < 1 ? `${Math.round(one * 100)} cents` : `$${one % 1 ? one.toFixed(2) : one}`}</b></span>{children}</figcaption>
    <div class="plot" ref={ref} tabIndex={0} role="group" aria-label={`Used per ${bars.length === 12 ? "month" : "day"}. The arrow keys go through it.`} onPointerMove={find} onPointerDown={find} onPointerLeave={() => setAt(null)} onBlur={() => setAt(null)}
      onKeyDown={(e) => { const d = { ArrowRight: 1, ArrowLeft: -1 }[e.key]; if (e.key === "Escape") setAt(null); if (!d) return; e.preventDefault(); setAt((n) => (n === null ? (d < 0 ? bars.length - 1 : 0) : Math.min(bars.length - 1, Math.max(0, n + d)))); }}>
      {w > 0 && <svg width={w} height={H + 34} aria-hidden="true">
        {b && <rect class="here" x={at! * slot} y={0} width={slot} height={H + 3} rx={5} />}
        <path class="paid" d={paid} /><path class="plan" d={plan} /><line x1={0} x2={w} y1={H + 3.5} y2={H + 3.5} />
        {at === null && <text class="peak" x={Math.min(w - 26, Math.max(26, (top + 0.5) * slot))} y={H - tall[top] - 7}>{usd(bars[top].plan + bars[top].paid)}</text>}
        {bars.map((x, i) => (i === at || (bars.length - 1 - i) % (bars.length === 30 ? (small ? 7 : every) : small && bars.length === 12 ? 2 : 1) ? null : <text key={x.from} class={b && Math.abs(i - at!) * slot < 60 ? "tick off" : "tick"} x={Math.min(w - 22, Math.max(22, (i + 0.5) * slot))} y={H + 24}>{x.tick}</text>))}
      </svg>}
      {b && <><span class="pill" style={{ left: Math.min(w - 34, Math.max(34, cx)), top: H + 8 }}>{b.tick}</span>
        <div class="tip" role="status" style={{ left: Math.min(w - 108, Math.max(108, cx)), bottom: 34 + near + 14 }}><b>{b.label}</b><p><i class="key plan" /><strong>{usd(b.plan)}</strong> covered by plans</p><p><i class="key paid" /><strong>{usd(b.paid)}</strong> paid</p><p class="quiet-n">{b.n} {b.n === 1 ? "reply" : "replies"}</p></div></>}
    </div>
  </figure>;
}

/** When in the day tazuna worked for you: a line for each day, week or month, the newest in front. */
export function Ridges({ rows }: { rows: Sum["ridges"] }) {
  const [ref, w] = useWidth(), [at, setAt] = useState<[number, number] | null>(null), L = 84, gap = rows.length > 7 ? 27 : rows.length > 5 ? 36 : 46, amp = gap * 1.9, H = amp + gap * (rows.length - 1) + 8, W = Math.max(10, w - L), N = 96;
  const curves = useMemo(() => { const c = rows.map(({ hours }) => Array.from({ length: N + 1 }, (_, i) => { const x = (i / N) * 24; let s = 0; hours.forEach((v, h) => { const d = x - h - 0.5; s += v * Math.exp((-d * d) / 0.9); }); return s; })); const m = Math.max(0.01, ...c.map((r) => Math.max(...r))); return c.map((r) => r.map((v) => v / m)); }, [rows]);
  const go = useGo(curves.flat()), base = (i: number) => amp + i * gap, y = (i: number, k: number) => base(i) - go[i * (N + 1) + k] * (amp - 4);
  const line = (i: number) => { let d = ""; for (let k = 0; k <= N; k++) d += `${k ? "L" : "M"}${(L + (k / N) * W).toFixed(1)} ${y(i, k).toFixed(1)}`; return d; };
  const find = (e: PointerEvent) => { const r = ref.current!.getBoundingClientRect(), h = Math.floor(((e.clientX - r.left - L) / W) * 24); setAt(h < 0 || h > 23 ? null : [Math.min(rows.length - 1, Math.max(0, Math.round((e.clientY - r.top - amp + gap * 0.3) / gap))), h]); };
  const hx = at ? L + ((at[1] + 0.5) / 24) * W : 0, dot = at ? y(at[0], Math.round(((at[1] + 0.5) / 24) * N)) : 0;
  useEffect(() => setAt(null), [rows.length]);
  return <div class="plot ridges" ref={ref} tabIndex={0} role="group" aria-label="Replies by hour of the day. The arrow keys go through it." onPointerMove={find} onPointerDown={find} onPointerLeave={() => setAt(null)} onBlur={() => setAt(null)}
    onKeyDown={(e) => { const d = ({ ArrowRight: [0, 1], ArrowLeft: [0, -1], ArrowDown: [1, 0], ArrowUp: [-1, 0] } as Record<string, number[]>)[e.key]; if (e.key === "Escape") setAt(null); if (!d) return; e.preventDefault(); setAt((a) => (a ? [Math.min(rows.length - 1, Math.max(0, a[0] + d[0])), Math.min(23, Math.max(0, a[1] + d[1]))] : [rows.length - 1, 12])); }}>
    {w > 0 && <svg width={w} height={H + 28} aria-hidden="true">
      {rows.map((r, i) => <g key={r.label} class={i === rows.length - 1 ? "ridge last" : "ridge"}><path class="fill" d={`${line(i)}L${L + W} ${base(i) + 2}L${L} ${base(i) + 2}z`} /><path class="edge" d={line(i)} /><text x={0} y={base(i) - 1}>{r.label}</text></g>)}
      {at && <><line class="rule" x1={hx} x2={hx} y1={0} y2={H} /><circle cx={hx} cy={dot} r={5} class={at[0] === rows.length - 1 ? "last" : ""} /></>}
      {(w < 420 ? [0, 12, 24] : [0, 6, 12, 18, 24]).map((h) => <text key={h} class={at && Math.abs(L + (h / 24) * W - hx) < 44 ? "tick off" : "tick"} x={Math.min(w - 16, L + (h / 24) * W + (h ? 0 : 14))} y={H + 22}>{String(h).padStart(2, "0")}:00</text>)}
    </svg>}
    {at && <><span class="pill" style={{ left: Math.min(w - 34, hx), top: H + 6 }}>{String(at[1]).padStart(2, "0")}:00</span><div class="tip one" role="status" style={{ left: Math.min(w - 84, Math.max(84, hx)), top: Math.max(-14, dot - 62) }}><p><strong>{rows[at[0]].hours[at[1]]}</strong> {rows[at[0]].hours[at[1]] === 1 ? "reply" : "replies"}</p><p class="quiet-n">{rows[at[0]].label}</p></div></>}
  </div>;
}
