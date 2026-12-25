import { modelLabel } from "../../src/lib/types.ts";
import type { All, Hour } from "./account.ts";

/** What a computer sends (sealed): one row per hour, model and way of paying. Nothing about what was asked, or where. */
export type Row = { h: number; c: number; m: number; paid: boolean; usd: number; fresh: number; cached: number; out: number; n: number };
/** `c` is what its rows carry; an unlinked one stays as long as its numbers do. `ago`: minutes since it sent, null: it never did. */
export type Computer = { c: number; id?: string; gone?: boolean; name: string; system: string; version: string; ago: number | null; linked: string };
export type Plan = { name: string; left: number; resets: string };
export type Data = { now: number; computers: Computer[]; models: string[]; rows: Row[]; plans: Plan[]; from: string };
export const HOUR = 3600e3, DAY = 24 * HOUR;

/** A made-up year, the same on every load: working days with two peaks, some evenings, one quiet holiday. */
export function sample(): Data {
  let s = 20261224; const r = () => ((s = (Math.imul(s, 1664525) + 1013904223) >>> 0) / 2 ** 32);
  const now = new Date(); now.setMinutes(0, 0, 0); const today = new Date(now); today.setHours(0, 0, 0, 0); const rows: Row[] = [];
  const price = [[4, 0.4, 20], [2.4, 0.24, 12], [0.8, 0.08, 4], [0.27, 0.027, 1.1], [1.6, 0.16, 9], [0, 0, 0]], share = [0.44, 0.2, 0.1, 0.14, 0.07, 0.05];
  for (let d = 364; d >= 0; d--) {
    const day = new Date(today); day.setDate(day.getDate() - d); const wd = day.getDay(), free = wd === 0 || wd === 6, away = d > 138 && d < 153, grow = 0.42 + 0.58 * (1 - d / 364), mood = 0.5 + r() * 0.9;
    for (let h = 7; h < 24; h++) {
      if (+day + h * HOUR > +now) break;
      const work = Math.exp(-((h - 10.6) ** 2) / 4) + 0.86 * Math.exp(-((h - 15.4) ** 2) / 5.5), eve = 0.42 * Math.exp(-((h - 21.3) ** 2) / 2.4), busy = (free ? eve * 1.5 + work * 0.12 : work + eve * (r() < 0.5 ? 1 : 0.1)) * grow * mood * (away ? 0.04 : 1);
      if (busy < 0.05 || r() > busy * 1.5 + 0.12) continue;
      for (let k = 0; k < (busy > 0.5 ? 2 : 1); k++) {
        let p = r(), m = 0; while (p > share[m] && m < 5) p -= share[m++];
        const n = 1 + Math.floor(busy * 5 * r()), out = Math.round(n * (1400 + r() * 5200)), fresh = Math.round(n * (7000 + r() * 24000)), cached = Math.round(n * (120000 + r() * 520000)), [a, b, c] = price[m];
        rows.push({ h: +day + h * HOUR, c: m === 5 ? 1 : h > 19 || free ? 2 : r() < 0.78 ? 0 : 1, m, paid: m > 2 && m < 5, usd: (fresh * a * 1.25 + cached * b + out * c) / 1e6, fresh, cached, out, n });
      }
    }
  }
  return { now: +now, rows, from: "sample", models: ["Opus 5.6", "Sonnet 5.6", "Haiku 5.5", "DeepSeek V4.1 Flash", "GPT-6.3 Astra", "Qwen3.8 on your PC"],
    computers: [{ c: 0, name: "MacBook Pro", system: "macOS 27.3", version: "0.17.0", ago: 4, linked: "3 March" }, { c: 1, name: "Workshop PC", system: "Windows 11", version: "0.17.0", ago: 62, linked: "3 March" }, { c: 2, name: "Laptop at home", system: "Ubuntu 26.04", version: "0.16.1", ago: 1190, linked: "19 July" }],
    plans: [{ name: "Claude, 5 hours", left: 64, resets: "in 2 h 14 min" }, { name: "Claude, week", left: 41, resets: "on Friday, 09:00" }] };
}

/** The account as the pages show it. Times are said: "today", "on 3 March". */
export type Me = { d: Data; /** when the recovery key was made */ words: string | null; passkeys: { id: string; name: string; made: string; used: string; opens: boolean; here: boolean }[];
  newest: { computer: string; box: string; rows: { hour: string; model: string; plan: boolean; cost: number; fresh: number; cached: number; out: number; n: number }[] } | null };
const numbers = new Map<string, number>();
/** A computer keeps its number for as long as the page is open, whichever others go. */
const numberOf = (id: string) => numbers.get(id) ?? (numbers.set(id, numbers.size), numbers.size - 1);
const when = (t: number, now: number) => { const a = midnight(t), days = Math.round((midnight(now) - a) / DAY); return days <= 0 ? "today" : days === 1 ? "yesterday" : `on ${new Date(t).toLocaleDateString("en-GB", { day: "numeric", month: "long", ...(now - t > 300 * DAY && { year: "numeric" }) })}`; };
const clock = (h: number) => { const d = new Date(h * 1000), p = (n: number) => String(n).padStart(2, "0"); return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())} ${p(d.getHours())}:${p(d.getMinutes())}`; };
const row = ([h, model, , plan, usd, input, wrote, read, out, n]: Hour) => ({ hour: clock(h), model: modelLabel(model), plan, cost: Math.round(usd * 1e4) / 1e4, fresh: input + wrote, cached: read, out, n });
export function real(all: All): Me {
  const models = new Map<string, number>(), rows: Row[] = [];
  for (const [id, hours] of all.hours) for (const [h, model, , plan, usd, input, wrote, read, out, n] of hours) {
    const name = modelLabel(model) || "Not recorded"; if (!models.has(name)) models.set(name, models.size);
    rows.push({ h: h * 1000, c: numberOf(id), m: models.get(name)!, paid: !plan, usd, fresh: input + wrote, cached: read, out, n });
  }
  // (two of one name are told apart, the older one keeps it)
  const names = new Map<string, number>(), called = (n: string) => { const k = (names.get(n) ?? 0) + 1; names.set(n, k); return k > 1 ? `${n} ${k}` : n; };
  const computers = all.computers.map((c): Computer => ({ c: numberOf(c.id), id: c.id, gone: !!c.gone, name: called(c.name), system: c.system, version: c.version, ago: c.seen && Math.max(0, Math.round((all.now - c.seen) / 60_000)), linked: when(c.made, all.now).replace(/^on /, "") }));
  return { d: { now: all.now, computers, models: [...models.keys()], rows, plans: [], from: "real" }, words: all.words ? when(all.words, all.now) : null, passkeys: all.passkeys.map((p) => ({ ...p, made: when(p.made, all.now), used: when(p.used, all.now) })),
    newest: all.newest && all.newest.rows.length ? { computer: computers.find((c) => c.id === all.newest!.computer)?.name ?? "", box: all.newest.box, rows: all.newest.rows.map(row) } : null };
}

/** Unlinked computers that are linked again under a new name: whatever they sent is among another one's, to the last token, but for
 *  the hour that was still going on. They would count twice. */
export function twice(all: All): string[] {
  const rows = (id: string) => new Map((all.hours.get(id) ?? []).map((r) => [r.slice(0, 4).join("\n"), r])), on = all.computers.filter((c) => !c.gone).map((c) => rows(c.id));
  return all.computers.filter((c) => {
    if (!c.gone) return false;
    const old = [...rows(c.id)], last = Math.max(...old.map(([, r]) => r[0]));
    return on.some((now) => {
      let equal = 0;
      return old.every(([k, r]) => { const n = now.get(k), as = (f: (a: number, b: number) => boolean) => !!n && r.slice(4).every((x, i) => f(n[i + 4] as number, x as number)); if (as((a, b) => a === b)) return ++equal > 0; return r[0] === last && as((a, b) => a >= b); }) && equal > 0;
    });
  }).map((c) => c.id);
}

/** Numbers of this computer's own, only while the preview runs here (`node site/you/local.mjs` writes the file, git ignores it). */
export async function mine(): Promise<Data | null> {
  if (!import.meta.env.DEV) return null;
  try { const r = await fetch("./local.json"); return r.ok && r.headers.get("content-type")?.includes("json") ? ((d: Data) => ({ ...d, computers: d.computers.map((c, i) => ({ ...c, c: i })) }))(await r.json()) : null; } catch { return null; }
}

export type Range = "7" | "30" | "12";
export type Bucket = { from: number; to: number; label: string; tick: string; plan: number; paid: number; n: number };
const f = (o: Intl.DateTimeFormatOptions) => { const x = new Intl.DateTimeFormat("en-GB", o); return (t: number) => x.format(t); };
export const long = f({ weekday: "long", day: "numeric", month: "long" }), short = f({ day: "numeric", month: "short" }), month = f({ month: "long", year: "numeric" }), mon = f({ month: "short" }), wday = f({ weekday: "short" });
const midnight = (t: number, back = 0) => { const d = new Date(t); d.setHours(0, 0, 0, 0); d.setDate(d.getDate() - back); return +d; };

/** The columns of a range: seven days, thirty days, or the last twelve months with this one. */
export function buckets(now: number, range: Range): Bucket[] {
  if (range === "12") return Array.from({ length: 12 }, (_, i) => { const d = new Date(midnight(now)); d.setDate(1); d.setMonth(d.getMonth() - 11 + i); const e = new Date(d); e.setMonth(e.getMonth() + 1); return { from: +d, to: +e, label: month(+d), tick: mon(+d), plan: 0, paid: 0, n: 0 }; });
  const n = +range; return Array.from({ length: n }, (_, i) => { const a = midnight(now, n - 1 - i), b = midnight(now, n - 2 - i); return { from: a, to: b, label: i === n - 1 ? "Today" : long(a), tick: n === 7 ? wday(a) : short(a), plan: 0, paid: 0, n: 0 }; });
}
export type Sum = { bars: Bucket[]; plan: number; paid: number; fresh: number; cached: number; out: number; n: number; models: { m: number; usd: number; paid: boolean; n: number }[]; ridges: { label: string; hours: number[] }[] };
export function sum(d: Data, range: Range, only: number | null): Sum {
  const bars = buckets(d.now, range), first = bars[0].from, by = new Map<string, Sum["models"][number]>(), s: Sum = { bars, plan: 0, paid: 0, fresh: 0, cached: 0, out: 0, n: 0, models: [], ridges: [] };
  const weeks = range === "30" ? Array.from({ length: 5 }, (_, i) => ({ from: midnight(d.now, 6 + 7 * (4 - i)), label: i === 4 ? "This week" : `From ${short(midnight(d.now, 6 + 7 * (4 - i)))}` })) : bars.map((b) => ({ from: b.from, label: range === "7" ? (b.label === "Today" ? "Today" : wday(b.from)) : b.tick }));
  s.ridges = weeks.map((w) => ({ label: w.label, hours: Array(24).fill(0) }));
  for (const r of d.rows) {
    if (only !== null && r.c !== only) continue;
    let k = weeks.length - 1; while (k >= 0 && r.h < weeks[k].from) k--; if (k >= 0) s.ridges[k].hours[new Date(r.h).getHours()] += r.n;
    if (r.h < first) continue;
    let i = bars.length - 1; while (r.h < bars[i].from) i--;
    bars[i][r.paid ? "paid" : "plan"] += r.usd; bars[i].n += r.n; s[r.paid ? "paid" : "plan"] += r.usd; s.fresh += r.fresh; s.cached += r.cached; s.out += r.out; s.n += r.n;
    const key = `${r.m}${r.paid}`, m = by.get(key) ?? { m: r.m, usd: 0, paid: r.paid, n: 0 }; m.usd += r.usd; m.n += r.n; by.set(key, m);
  }
  s.models = [...by.values()].sort((a, b) => b.usd - a.usd || b.n - a.n); return s;
}
/** How this time compares with as much time right before it, up to the same hour; nothing when there is too little to compare with. */
export function change(d: Data, range: Range, only: number | null): string {
  if (range === "12") return ""; const days = +range, from = buckets(d.now, range)[0].from, back = midnight(from, days); let now = 0, then = 0;
  if (!d.rows.some((r) => r.h < back + DAY)) return "";
  for (const r of d.rows) if (only === null || r.c === only) { if (r.h >= from) now += r.usd; else if (r.h >= back && r.h <= d.now - days * DAY) then += r.usd; }
  if (then < 0.5) return ""; const x = now / then, by = Math.round(Math.abs(x - 1) * 100), before = `the ${range === "7" ? "seven" : "thirty"} days before`;
  return by < 2 ? `About as much as in ${before}` : x >= 3 ? `${Math.round(x)} times as much as in ${before}` : `${by}% ${x > 1 ? "more" : "less"} than in ${before}`;
}
export const older = (a: string, b: string) => a.localeCompare(b, "en", { numeric: true }) < 0;
export const usd = (v: number) => (v >= 1000 ? `$${Math.round(v).toLocaleString("en-US")}` : v >= 100 ? `$${v.toFixed(0)}` : `$${v.toFixed(2)}`);
export const many = (v: number) => (v >= 1e9 ? `${(v / 1e9).toFixed(1)}B` : v >= 1e6 ? `${(v / 1e6).toFixed(v < 1e7 ? 1 : 0)}M` : v >= 1e3 ? `${Math.round(v / 1e3)}K` : String(Math.round(v)));
export const ago = (min: number) => (min < 1 ? "just now" : min < 60 ? `${min} min ago` : min < 1440 ? `${Math.round(min / 60)} h ago` : `${Math.round(min / 1440)} days ago`);
