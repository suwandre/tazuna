// Your own numbers in the preview: this computer's run log, summed by hour. The file stays here (git ignores it), a build leaves it out.
import { createReadStream, writeFileSync } from "node:fs"; import { homedir } from "node:os"; import { createInterface } from "node:readline"; import { fileURLToPath } from "node:url";
const by = new Map(), models = [], hosts = new Map(), seen = new Set(); let now = 0;
const nice = (m) => m.replace(/^.*\//, "").replace(/^claude-(\w+)-(\d+)-(\d+).*$/, (_, a, b, c) => `${a[0].toUpperCase()}${a.slice(1)} ${b}.${c}`).replace(/:free$/, "") || "Unknown";
for await (const l of createInterface({ input: createReadStream(`${homedir()}/.local/share/tazuna/runs.jsonl`) })) {
  let r; try { r = JSON.parse(l); } catch { continue; } if (!r.tokens || seen.has(r.id)) continue; seen.add(r.id);
  const m = nice(r.meta?.model ?? ""), paid = r.meta?.plan === false || (r.meta?.plan == null && !!r.meta?.provider), h = Math.floor(r.ts / 3600) * 3600e3, k = `${h} ${m} ${paid}`; now = Math.max(now, h); hosts.set(r.meta?.host, 1);
  if (!models.includes(m)) models.push(m); const x = by.get(k) ?? { h, c: 0, m: models.indexOf(m), paid, usd: 0, fresh: 0, cached: 0, out: 0, n: 0 };
  x.usd += r.cost_usd || 0; x.fresh += (r.tokens.input || 0) + (r.tokens.cache_write || 0); x.cached += r.tokens.cache_read || 0; x.out += r.tokens.output || 0; x.n++; by.set(k, x);
}
writeFileSync(fileURLToPath(new URL("./local.json", import.meta.url)), JSON.stringify({ now, from: "mine", models, rows: [...by.values()], computers: [{ name: "This Mac", system: "macOS", version: "0.17.0", ago: 0, linked: "today" }], plans: [] }));
console.log(`${seen.size} replies, ${by.size} rows, ${models.length} models`);
