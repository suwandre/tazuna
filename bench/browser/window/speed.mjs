// How long a list that loads as one scrolls takes, and that nothing of it is left out.
import { act, ok, end } from "./app.mjs";
let t0 = Date.now(); await act("open", { url: "http://localhost:4892/bookmarks" }); const l0 = (await act("read")).ok.lines; console.log(`   open ${Date.now() - t0} ms, ${l0.length} lines`); for (const p of ["shop", "book", "chart"]) { t0 = Date.now(); await act("open", { url: `http://localhost:4892/${p}` }); console.log(`   ${p} ${Date.now() - t0} ms`); } await act("open", { url: "http://localhost:4892/bookmarks" });
const all = new Set(), t = Date.now(); let n = 0, still = 0, high = 0, times = [];
await act("scroll", { text: "top", more: true }); (await act("read")).ok.lines.forEach((x) => all.add(x));
for (; n < 60 && still < 2; n++) { let a = Date.now(); const r = await act("scroll", { text: "down", more: true }); const b = Date.now(); const l = (await act("read")).ok.lines; times.push(`${b - a}+${Date.now() - b}`); const was = all.size; l.forEach((x) => all.add(x)); if (r.ok.end) { const w = Date.now(); await act("wait", { change: 700 }); times.push(`w${Date.now() - w}`); (await act("read")).ok.lines.forEach((x) => all.add(x)); still = all.size === was || r.ok.high === high ? still + 1 : 0; high = r.ok.high; } }
const titles = [...all].filter((x) => x.startsWith("###")).length; console.log(`   ${n} screens in ${Date.now() - t} ms (scroll and read of each: ${times.join(" ")})`); ok("every entry is read", titles === 43, titles); 
await end();
