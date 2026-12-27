// What a page costs beside the window: memory and the work at rest, by hand on a Mac (`node bench/browser/window.mjs weight`;
// it opens three public pages). Each page in the window's panel, then out of sight, then closed.
import { spawnSync } from "node:child_process";
import { act, inv, js, tid, is, page, later, ok, end, pid } from "./chat.mjs";
const sh = (c, ...a) => spawnSync(c, a, { encoding: "utf8" }).stdout ?? "";
const kits = () => new Map(sh("ps", "-axo", "pid=,comm=").split("\n").filter((l) => l.includes("com.apple.WebKit.")).map((l) => [+l.trim().split(" ")[0], l.split(".").pop().trim()]));
// (WebKit's helpers of this app alone: those that came with it)
const others = new Set((process.env.KITS ?? "").split(",").map(Number)), mine = () => [pid, ...[...kits().keys()].filter((k) => !others.has(k))];
const one = (k) => { const m = sh("footprint", "-p", `${k}`).match(/Footprint:\s*([\d.]+)\s*(KB|MB|GB)/); return m ? m[1] * { KB: 1 / 1024, MB: 1, GB: 1024 }[m[2]] : 0; };
const work = (all) => sh("ps", "-o", "time=", "-p", all.join(",")).trim().split("\n").reduce((n, t) => n + t.trim().split(":").reduce((a, b) => a * 60 + +b, 0), 0);
const rest = async (what) => { await later(4000); const all = mine(), a = all.map((k) => work([k])), t = Date.now(); await later(8000); const cpu = all.map((k, i) => ((work([k]) - a[i]) / (Date.now() - t)) * 1e5), mb = all.map(one), names = kits(), sum = (l) => l.reduce((x, y) => x + y, 0); console.log(`   ${what.padEnd(26)} ${Math.round(sum(mb))} MB  ${sum(cpu).toFixed(1)}% of a core: ${all.map((k, i) => `${names.get(k) ?? "tazuna"} ${Math.round(mb[i])}${cpu[i] > 0.2 ? ` (${cpu[i].toFixed(1)}%)` : ""}`).join(", ")}`); return sum(mb); };
const id = tid(), win = (what, o = {}) => inv("browser", { tid: id, msg: { do: what, ...o } });
const box = { box: { x: 820, y: 96, w: 560, h: 700, r: 9, zoom: 1, covered: false } };
console.log("   moving in the window:", await js(`return document.getAnimations().filter((a) => a.playState === "running").map((a) => a.animationName ?? a.transitionProperty).join(", ") || "nothing"`)); const none = await rest("the window, no page"); let most = 0;
for (const [name, url] of [["a small page", "http://localhost:4871/"], ["tazuna.fyi", "https://tazuna.fyi/"], ["Wikipedia, an article", "https://en.wikipedia.org/wiki/Rein"], ["GitHub, a project", "https://github.com/tauri-apps/wry"]]) {
  await win("place", box); await win("go", { url }); await is(() => page()?.url.startsWith(url) && !page().loading, 20000); most = Math.max(most, (await rest(name)) - none);
}
await win("place", { box: null }); await rest("the same, out of sight"); await win("place", box);

ok(`a page adds up to ${Math.round(most)} MB`, most < 400, most); await end();
