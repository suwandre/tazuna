// What a table's cells hold, for sorting and for a chart drawn from them (components/AnswerTable.tsx). A column is one of
// numbers only if every cell in it is a number, or says that it has none: "412 ms" beside "fast" stays words, and nothing is
// guessed. The cells come as plain words (lib/markdown.tsx `plain`).

/** A cell that says it has no value: sorted last, no bar. */
const NONE = /^(?:[-–—−?…]|\.\.\.|n\/?a|none|unknown|tbd|)$/i;
// what one unit is of its family's first: a column may mix those of one family ("980 ms", "1.2 s"), never two
const FAMILIES: Record<string, number>[] = [
  { ns: 1e-9, "µs": 1e-6, "μs": 1e-6, us: 1e-6, ms: 1e-3, s: 1, sec: 1, secs: 1, second: 1, seconds: 1, m: 60, min: 60, mins: 60, minute: 60, minutes: 60, h: 3600, hr: 3600, hrs: 3600, hour: 3600, hours: 3600, d: 86400, day: 86400, days: 86400 },
  { B: 1, byte: 1, bytes: 1, kB: 1e3, KB: 1e3, MB: 1e6, GB: 1e9, TB: 1e12, KiB: 1024, MiB: 1024 ** 2, GiB: 1024 ** 3, TiB: 1024 ** 4 },
  { "": 1, k: 1e3, K: 1e3, M: 1e6, B: 1e9, bn: 1e9 },
];
const TIME = FAMILIES[0];

type Part = { n: number; unit: string };
// a sign, a currency, the digits with whatever groups them, a unit
const PART = /([+\-−–]?)\s*([$€£¥]?)\s*([+\-−–]?)(\d[\d.,'\u00a0\u202f]*(?: \d{3}(?![\d.,]))*)\s*([$€£¥%]|\/?[A-Za-zµμ°×][A-Za-zµμ²³]*(?:\/[A-Za-z]+)?)?\s*/y;

/** "1,234.5", "1.234,5", "1 234", "3,85" and "12" as numbers; NaN for what is none (a version, a date). */
function digits(raw: string): number {
  const s = raw.replace(/[.,']$/, "");
  if (/^\d{1,3}(?:[,'\u00a0\u202f ]\d{3})+(?:\.\d+)?$/.test(s)) return Number(s.replace(/[^\d.]/g, ""));
  if (/^\d{1,3}(?:\.\d{3})+,\d+$/.test(s) || /^\d{1,3}(?:\.\d{3}){2,}$/.test(s)) return Number(s.replace(/\./g, "").replace(",", "."));
  if (/^\d+,\d+$/.test(s)) return Number(s.replace(",", "."));
  return /^\d+(?:\.\d+)?$/.test(s) ? Number(s) : NaN;
}

/** A cell's number and its unit, "1 min 30 s" as one in seconds; null for words. What only qualifies it goes: "~40",
 * "12 (3%)", "1.2 ± 0.1", "14 *". */
function amount(cell: string): Part | null {
  const s = cell.replace(/^[~≈<>≤≥]+\s*/, "").replace(/(?<=\S)\s*(?:\([^()]*\)|[*†‡]+|±.*)$/, "");
  const parts: Part[] = [];
  PART.lastIndex = 0;
  for (let m; PART.lastIndex < s.length && (m = PART.exec(s));) {
    const n = digits(m[4]);
    if (Number.isNaN(n)) return null;
    parts.push({ n: m[1] && m[1] !== "+" || m[3] && m[3] !== "+" ? -n : n, unit: (m[2] ?? "") + (m[5] ?? "") });
    if (PART.lastIndex >= s.length) {
      if (parts.length === 1) return parts[0];
      return parts.every((p, i) => p.unit in TIME && (i === 0 || (p.n >= 0 && TIME[p.unit] < TIME[parts[i - 1].unit]))) ? { n: parts.reduce((a, p) => a + p.n * TIME[p.unit], 0), unit: "s" } : null;
    }
  }
  return null;
}

/** A column's numbers, all in one unit so they can be compared (null: a cell that has none); null for a column of words. */
export function numbers(cells: string[]): (number | null)[] | null {
  const all = cells.map((c) => (NONE.test(c.trim()) ? undefined : amount(c.trim())));
  if (all.includes(null)) return null;
  const said = all.filter((a) => a != null), units = new Set(said.filter((a) => a.n !== 0 || a.unit).map((a) => a.unit)); // ("0" beside "12 ms")
  if (!said.length) return null;
  if (units.size <= 1) return all.map((a) => a?.n ?? null);
  // one currency throughout, then its short forms ("$950", "$1.2k")
  const money = [...units].map((u) => /^[$€£¥]?/.exec(u)![0]);
  if (new Set(money).size > 1) return null;
  const bare = (u: string) => u.slice(money[0].length), of = FAMILIES.find((f) => [...units].every((u) => bare(u) in f));
  return of ? all.map((a) => (a ? a.n * (of[bare(a.unit)] ?? 1) : null)) : null;
}

/** A heading's name and its unit: "Memory (MiB)". */
export function named(head: string): { name: string; unit?: string } {
  const m = /^(.*\S)\s*[([]([^()[\]]+)[)\]]$/.exec(head.trim());
  return m ? { name: m[1], unit: m[2] } : { name: head.trim() };
}

/** Rows as a sheet reads them: tabs between cells, or commas (CSV: a cell with a comma, a quote or a line's end is quoted). */
export const asTabs = (rows: string[][]) => rows.map((r) => r.map((c) => c.replace(/[\t\n]+/g, " ")).join("\t")).join("\n");
export const asCsv = (rows: string[][]) => rows.map((r) => r.map((c) => (/[",\n\r]/.test(c) ? `"${c.replaceAll('"', '""')}"` : c)).join(",")).join("\n");

/** `npx tsx -e 'import("./src/lib/cells.ts").then(m => m.demo())'` */
export function demo() {
  const cases: [string[], (number | null)[] | null][] = [
    [["14.43", "2,150.93", "0.13"], [14.43, 2150.93, 0.13]], [["412 ms", "1.2 s", "0"], [0.412, 1.2, 0]], [["12 ms", "8 ms"], [12, 8]], [["1 min 30 s", "45 s"], [90, 45]], [["1m 30s", "2h 5m"], [90, 7500]],
    [["$0.042", "$1.2k", "$950"], [0.042, 1200, 950]], [["+12%", "−3%", "-1.5%"], [12, -3, -1.5]], [["512 KB", "1.5 MB"], [512e3, 1.5e6]], [["~40", "12 (3%)", "1.2 ± 0.1", "7*"], [40, 12, 1.2, 7]],
    [["1.234,56 €", "3,85 €"], [1234.56, 3.85]], [["1 234", "5"], [1234, 5]], [["3", "n/a", "-", ""], [3, null, null, null]], [["14.43 MB/s", "9 MB/s"], [14.43, 9]],
    // words, whatever digits they hold
    [["0.4.9", "0.4.10"], null], [["2026-12-24", "2026-12-25"], null], [["3/5", "4/5"], null], [["12", "fast"], null], [["12 ms", "4 MB"], null], [["$3", "€4"], null], [["10-20", "5"], null], [["-", "n/a"], null], [["v1", "v2"], null], [["1st", "2nd"], null],
  ];
  for (const [cells, want] of cases) {
    const got = numbers(cells), same = got && want ? got.length === want.length && got.every((n, i) => (n == null || want[i] == null ? n === want[i] : Math.abs(n - want[i]!) < 1e-9 * Math.max(1, Math.abs(n)))) : got === want;
    if (!same) throw new Error(`cells: ${JSON.stringify(cells)} read as ${JSON.stringify(got)}`);
  }
  const t0 = performance.now();
  numbers([`1${" 234".repeat(5000)} x`, `${"1 h ".repeat(5000)}?`, "1".repeat(20000)]);
  if (performance.now() - t0 > 500) throw new Error("cells: a long cell took too long");
  if (named("Memory (MiB)").unit !== "MiB" || named("(x)").name !== "(x)" || named("Name").unit) throw new Error("cells: a heading's unit");
  if (asCsv([["a", 'say "x", y']]) !== 'a,"say ""x"", y"' || asTabs([["a", "b\tc"]]) !== "a\tb c") throw new Error("cells: copied rows");
  console.log("cells ok");
}
