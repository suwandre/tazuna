// The desktop app's screens for its part of the page: the built window on the review's test data (../review/mock.js), with the real
// conversation screens.mjs recorded in it (view.json) and that change as its diff. It writes desk-NAME-LOOK.png.
//   WIN=built PW=playwright node desktop/site/window.mjs OUT        after screens.mjs OUT
import fs from "node:fs"; import os from "node:os"; import path from "node:path"; import http from "node:http"; import { execFileSync } from "node:child_process"; import { createRequire } from "node:module"; import { fileURLToPath } from "node:url";
process.chdir(fileURLToPath(new URL("../..", import.meta.url)));
const { STEPS, branch } = await import("./story.mjs"), pw = createRequire(import.meta.url)(process.env.PW ?? "playwright"), OUT = path.resolve(process.argv[2] ?? "out/site"), WIN = process.env.WIN, view = JSON.parse(fs.readFileSync(path.join(OUT, "view.json"), "utf8")), sleep = (ms) => new Promise((r) => setTimeout(r, ms));

// the change once more, in a folder of its own
const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "tazuna-site-")), repo = path.join(tmp, "api-gateway"), git = (...a) => execFileSync("git", ["-C", repo, "-c", "user.name=x", "-c", "user.email=x@example.com", ...a]).toString();
fs.mkdirSync(repo); execFileSync("git", ["init", "-q", repo]); for (const f of ["a.txt", "retry.ts"]) fs.writeFileSync(path.join(repo, f), ""); branch({ repo, tmp, git });
const { path: changed, old, new: now } = STEPS.find(([tool]) => tool === "edit")[1], file = path.join(repo, changed); fs.writeFileSync(file, fs.readFileSync(file, "utf8").replace(old, now)); const diff = git("diff");

// (a Mac's window: its three buttons, which the system draws and a page does not have)
const LIGHTS = `;addEventListener("DOMContentLoaded", () => { const d = document.createElement("div"); d.style.cssText = "position:fixed;left:20.5px;top:21.5px;z-index:99;display:flex;gap:10px;pointer-events:none"; d.innerHTML = ["#ff5f57", "#febc2e", "#28c840"].map((c) => \`<i style="width:13px;height:13px;border-radius:50%;background:\${c};box-shadow:inset 0 0 0 .5px #0003"></i>\`).join(""); document.body.append(d); });`;
const mock = fs.readFileSync("desktop/review/mock.js", "utf8").replace("const views = {\n  p1: {", `const REAL = ${JSON.stringify(view)};\nconst views = {\n  p1: { ...REAL, limits: base.limits, limits_reset: base.limits_reset, profile: "repo", session_id: "p1" }, was: {`)
  .replace(/const diff = "(?:[^"\\]|\\.)*"/, () => `const diff = ${JSON.stringify(diff)}`)
  .replaceAll(/"0\.1\.(64|170|176)"/g, '"0.17.0"').replaceAll("Opus 5.5", "Opus 5.6").replaceAll("claude-opus-5-5", "claude-opus-5-6").replaceAll("Sonnet 5.5", "Sonnet 5.6").replaceAll("claude-sonnet-5-5", "claude-sonnet-5-6").replaceAll("fix/retry-backoff", "fix/retry").replaceAll("Mock Coder 7B", "Qwen3 Coder 30B").replaceAll("mock-coder-7b", "qwen3-coder-30b")
  .replace(/\{ provider: "Devin"[\s\S]*?unlimited: false \}\] \}\]/, "]").replace("X11; Linux x86_64) Chrome/140", "Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15") + LIGHTS;
if (!mock.includes("const REAL") || !mock.includes("t.mock.timers.enable") || /0\.1\.\d\d"/.test(mock.slice(0, 9000))) throw new Error("the mock's shape changed");

const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".svg": "image/svg+xml", ".woff2": "font/woff2" };
const at = await new Promise((r) => { const h = http.createServer((q, a) => { const u = q.url.split("?")[0], f = path.join(WIN, u === "/" ? "index.html" : decodeURIComponent(u)); if (!fs.existsSync(f)) { a.writeHead(404); return a.end(); } a.setHeader("content-type", types[path.extname(f)] ?? "application/octet-stream"); a.end(fs.readFileSync(f)); }).listen(0, "127.0.0.1", () => r(`http://127.0.0.1:${h.address().port}`)); });
const b = await pw.webkit.launch(); let bad = 0;
const WAYS = {
  talk: async (p) => { await p.getByRole("button", { name: /^Worked/ }).first().click(); await sleep(500); await p.getByRole("button", { name: /retry\.test\.js/ }).last().click(); await sleep(500); },
  review: async (p) => { await p.getByRole("button", { name: /^Worked/ }).first().click(); await sleep(400); await p.locator("button:has-text('Review')").first().click(); await sleep(1200); },
  automations: async (p) => { await p.locator("aside").getByText("Automations").first().click(); await sleep(900); },
  models: async (p) => { await p.getByTitle("Model and effort").first().click(); await sleep(1200); },
  usage: async (p) => { await p.evaluate(() => window.dispatchEvent(new Event("tazuna-usage"))); await sleep(1500); await p.getByText("Spending", { exact: true }).first().evaluate((e) => { let b = e; while (b.scrollHeight <= b.clientHeight + 40 || !/auto|scroll/.test(getComputedStyle(b).overflowY)) b = b.parentElement; b.scrollTop += e.getBoundingClientRect().top - b.getBoundingClientRect().top - 22; }); await sleep(400); },
};
await Promise.all([false, true].flatMap((dark) => Object.entries(WAYS).map(async ([name, go]) => {
  const c = await b.newContext({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2, colorScheme: dark ? "dark" : "light", reducedMotion: "reduce" }), p = await c.newPage(); p.setDefaultTimeout(6000); p.on("pageerror", (e) => console.log(name, e.message));
  await p.addInitScript(mock); await p.goto(at); await sleep(1800); await p.locator("aside a[title*='retry']").first().click(); await sleep(1200);
  try { await go(p); } catch (e) { bad++; console.log(name, e.message.slice(0, 300)); }
  await p.evaluate(() => document.activeElement?.blur()); await p.mouse.move(640, 798); await sleep(500); await p.screenshot({ path: path.join(OUT, `desk-${name}-${dark ? "dark" : "light"}.png`) }); await c.close();
}))); await b.close(); console.log(bad ? `${bad} missing` : "all right"); process.exit(0);
