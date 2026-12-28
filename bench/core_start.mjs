// How long a conversation's core takes to be there and to go, as the desktop app starts and ends one (`tazuna app-server`):
//   node bench/core_start.mjs PATH/TO/tazuna [times]
// A home of its own, no model, nothing leaves the computer but the public model list. Medians in ms.
import { spawn } from "node:child_process";
import { mkdirSync, mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { createInterface } from "node:readline";
const [bin, times = "7"] = process.argv.slice(2), home = mkdtempSync(join(tmpdir(), "tazuna-start-")), work = join(home, "shop"); mkdirSync(join(home, ".config", "tazuna"), { recursive: true }); mkdirSync(work);
const env = { ...process.env, HOME: home, USERPROFILE: home }, mid = (a) => [...a].sort((x, y) => x - y)[a.length >> 1];
/** Asked to quit `after` ms from its first view on. */
const one = (after) => new Promise((done) => {
  const from = performance.now(), p = spawn(resolve(bin), ["app-server"], { cwd: work, env, stdio: ["pipe", "pipe", "inherit"] }); let first = 0, asked = 0;
  createInterface({ input: p.stdout }).on("line", () => { if (first) return; first = performance.now() - from; setTimeout(() => { asked = performance.now(); p.stdin.write('{"op":"quit"}\n'); p.stdin.end(); }, after); });
  const over = setTimeout(() => p.kill(), 20_000); p.on("exit", () => { clearTimeout(over); done([Math.round(first), Math.round(performance.now() - asked)]); });
});
for (const after of [0, 300, 2000]) { const all = []; for (let i = 0; i < +times; i++) all.push(await one(after)); console.log(`${after} ms after its first view: there in ${mid(all.map((a) => a[0]))}, gone in ${mid(all.map((a) => a[1]))} (${all.map((a) => a.join("/")).join(" ")})`); }
