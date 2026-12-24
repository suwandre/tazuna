// The website's screens, all of them real: one conversation about a test that really fails, run by tazuna in its terminal, opened again
// by the desktop's window and answered on the phone's page. Only the model's words come from a script (it is called "demo").
//   node desktop/site/screens.mjs OUT        after `cargo build`, `npm run phone` and `vite build --outDir WIN`
import fs from "node:fs"; import path from "node:path"; import http from "node:http"; import { createRequire } from "node:module"; import { fileURLToPath } from "node:url";
process.chdir(fileURLToPath(new URL("../..", import.meta.url)));
const { MODEL, PLAY, ok, sleep, stage, until, wrong } = await import("../../bench/phone_stage.mjs"), pw = createRequire(import.meta.url)(process.env.PW ?? "playwright");
const OUT = path.resolve(process.argv[2] ?? "out/site"), WIN = process.env.WIN, EXE = process.env.EXE ?? "target/debug/tazuna"; fs.mkdirSync(OUT, { recursive: true });

const retry = `const sleep = (ms) => new Promise((done) => setTimeout(done, ms));

/** Runs it again when it fails, after a wait that doubles. */
export async function retry(run, { tries = 3, wait = 80 } = {}) {
  for (let n = 0; ; n++) {
    try { return await run(); }
    catch (e) { if (n + 1 === tries) throw e; }
    const jitter = process.env.CI ? 0.5 : Math.random() * 0.2;
    await sleep(wait * 2 ** n * (1 + jitter));
  }
}
`, slow = `  const first = retry(run);
  await new Promise((done) => setTimeout(done, 100));
  assert.equal(calls, 2);
  assert.equal(await first, "ok");`, fast = `  t.mock.timers.enable({ apis: ["setTimeout"] });
  const first = retry(run);
  await tick();
  t.mock.timers.tick(200);
  assert.equal(await first, "ok");
  assert.equal(calls, 2);`, test = `import test from "node:test";
import assert from "node:assert/strict";
import { setImmediate as tick } from "node:timers/promises";
import { retry } from "../src/retry.js";

test("tries again after a failure", async (t) => {
  let calls = 0;
  const run = async () => { if (++calls === 1) throw new Error("busy"); return "ok"; };
${slow}
});

test("gives up after three", async () => {
  await assert.rejects(retry(async () => { throw new Error("busy"); }, { wait: 1 }), /busy/);
});
`;
const ASK = "The retry test fails on CI but passes here. Find out why and fix it.", PUSH = "Good. Commit it on a branch and push it.";
/** (as long as a model takes over a step: the times on the screens are the run's own) */
PLAY.wait = 1400;
PLAY["fails on CI"] = [[["read", { path: "src/retry.js" }], ["read", { path: "test/retry.test.js" }], ["bash", { command: "CI=1 npm test" }], ["edit", { path: "test/retry.test.js", old: slow, new: fast }], ["bash", { command: "CI=1 npm test" }]],
  "The test looks after 100 ms, but on CI the second attempt comes after 120: 80 ms of backoff and half of it again as jitter. Here the jitter stays small, so it passes.\n\nThe test now moves the clock itself and waits for nothing. `retry()` is unchanged."];
PLAY["Commit it on a branch"] = [[["bash", { command: "git switch -c fix/retry-clock && git commit -qam 'Retry test: move the clock, do not wait for it'" }], ["bash", { command: "git push -u origin fix/retry-clock" }]], "Pushed to `fix/retry-clock`."];
MODEL.model = "stand-in";

const s = await stage(EXE, "desktop/dist-phone", { TAZUNA_PHONE_IDLE: "600" }, "api-gateway");
try {
  for (const f of ["a.txt", "retry.ts"]) fs.rmSync(path.join(s.repo, f));
  for (const [f, t] of [["src/retry.js", retry], ["test/retry.test.js", test], ["package.json", `${JSON.stringify({ name: "api-gateway", type: "module", scripts: { test: "node --test" } }, null, 2)}\n`]]) { fs.mkdirSync(path.dirname(path.join(s.repo, f)), { recursive: true }); fs.writeFileSync(path.join(s.repo, f), t); }
  s.git("add", "-A"); s.git("commit", "-qm", "A retry with backoff");
  s.git("init", "-q", "--bare", path.join(s.tmp, "origin.git")); s.git("remote", "add", "origin", path.join(s.tmp, "origin.git"));

  // in the terminal
  const t = s.openTerminal(["--mode", "auto", "--model", MODEL.model], 30, 96); await until("the terminal", () => t.text.trim());
  await sleep(1500); 
  await t.say(ASK); await until("fixed", () => t.has("is unchanged") && /passed/.test(t.text), 40000); await sleep(1500);
  await t.page(path.join(OUT, "terminal.html")); fs.writeFileSync(path.join(OUT, "terminal.txt"), t.text); console.log(t.text);
  t.p.kill(); await sleep(500);

  // in the window
  const w = s.openWindow(); await until("window", () => w.view); w.say({ op: "sessions" });
  const row = fs.readFileSync(path.join(s.home, ".local/share/tazuna/runs.jsonl"), "utf8").trim().split("\n").map(JSON.parse).at(-1), id = row.meta.session_id;
  w.say({ op: "resume", id }); await until("the conversation", () => w.blocks.some((b) => b.kind === "done")); await sleep(500);
  const [added, removed] = s.git("diff", "--numstat").toString().split("\t").map(Number), view = { ...w.view, cwd: "/Users/x/api-gateway" };
  if (!view.changes?.length) view.changes = [{ turn: 0, at_block: view.blocks.findIndex((b) => b.kind === "done"), undone: false, can_undo: true, files: [{ path: "test/retry.test.js", added, removed, status: "M" }] }]; fs.writeFileSync(path.join(OUT, "view.json"), JSON.stringify(view));
  const serve = (dir) => new Promise((r) => { const h = http.createServer((q, a) => { const f = path.join(dir, q.url.split("?")[0] === "/" ? "index.html" : decodeURIComponent(q.url.split("?")[0])); if (!fs.existsSync(f)) { a.writeHead(404); return a.end(); } a.setHeader("content-type", { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".svg": "image/svg+xml", ".woff2": "font/woff2" }[path.extname(f)] ?? "application/octet-stream"); a.end(fs.readFileSync(f)); }).listen(0, "127.0.0.1", () => r(`http://127.0.0.1:${h.address().port}`)); });
  const mock = fs.readFileSync("desktop/review/mock.js", "utf8").replace("const views = {\n  p1: {", `const REAL = ${JSON.stringify(view)};\nconst views = {\n  p1: { ...REAL, limits: base.limits, limits_reset: base.limits_reset, profile: "repo", session_id: "p1" }, was: {`);
  const diff = s.git("diff").toString(), shown = mock.replace(/const diff = "(?:[^"\\]|\\.)*"/, () => `const diff = ${JSON.stringify(diff)}`).replaceAll('"0.1.64"', '"0.17.0"').replaceAll("Opus 5.5", "Opus 5.6").replaceAll("claude-opus-5-5", "claude-opus-5-6").replaceAll("fix/retry-backoff", "main").replace(/\{ provider: "Devin"[\s\S]*?unlimited: false \}\] \}\]/, "]");
  if (!mock.includes("const REAL") || !shown.includes("retry.test.js") || shown.includes("0.1.64")) throw new Error("the mock's shape changed");
  const at = await serve(WIN), b = await pw.webkit.launch();
  for (const dark of [false, true]) {
    const c = await b.newContext({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2, colorScheme: dark ? "dark" : "light", reducedMotion: "reduce" }), p = await c.newPage(); p.setDefaultTimeout(5000);
    p.on("pageerror", (e) => console.log("window:", e.message)); await p.addInitScript(shown); await p.goto(at); await sleep(1500);
    await p.locator("aside a[title*='flaky retry'], aside a[title*='retry']").first().click(); await sleep(1500);
    const shot = async (n) => { await p.evaluate(() => document.activeElement?.blur()); await p.mouse.move(700, 2); await sleep(500); await p.screenshot({ path: path.join(OUT, `${n}-${dark ? "dark" : "light"}.png`) }); };
    await p.getByRole("button", { name: /^Worked/ }).first().click(); await sleep(500);
    await p.getByRole("button", { name: /retry\.test\.js/ }).last().click().catch((e) => console.log("step:", e.message.slice(0, 200))); await shot("window");
    await p.locator("button:has-text('Review')").first().click().catch((e) => console.log("review:", e.message.slice(0, 200))); await sleep(1200); await shot("review"); await c.close();
  }
  await b.close();

  // on the phone: it asks before it pushes
  w.say({ op: "mode", mode: "ask" }); w.say({ op: "phone", do: "pair", req: 1 });
  for (const dark of [false, true]) {
    w.phone = null; w.say({ op: "phone", do: "pair", req: dark ? 3 : 1 }); const link = (await until("code", () => w.phone?.code)).link, b = await pw.webkit.launch();
    const c = await b.newContext({ ...pw.devices["iPhone 15 Pro"], viewport: { width: 393, height: 812 }, colorScheme: dark ? "dark" : "light", deviceScaleFactor: 3 }), p = await c.newPage(); p.setDefaultTimeout(8000);
    await p.addInitScript(() => addEventListener("DOMContentLoaded", () => { const e = document.createElement("style"); e.textContent = ":root { --top: 54px !important; --bot: 20px !important; }"; document.head.append(e); }));
    await p.goto(`http://127.0.0.1:${s.PORT}/?here&check${link.slice(link.indexOf("#"))}`);
    const ask = await until("number", () => [w.phone?.asks].flat()[0]); w.say({ op: "phone", do: "allow", phone: ask.id, yes: true, req: 2 }); await sleep(1200);
    await p.locator(".box button, .pair button").last().click().catch(() => {}); await sleep(600); const skip = p.getByText("Not now"); if (await skip.count()) await skip.click();
    if (!dark) { w.say({ op: "send", text: PUSH }); await until("it asks", () => w.view.asking, 20000); }
    await sleep(700); await p.screenshot({ path: path.join(OUT, `phone-home-${dark ? "dark" : "light"}.png`) });
    await p.getByText("The retry test fails").first().click(); await sleep(1800); await p.screenshot({ path: path.join(OUT, `phone-${dark ? "dark" : "light"}.png`) });
    if (dark) console.log(JSON.stringify(w.view.asking).slice(0, 300)); await b.close();
  }
  console.log(w.view.blocks.map((b) => `${b.kind} ${b.name ?? ""} ${(b.text ?? b.cmd ?? JSON.stringify(b.input ?? "")).slice(0, 90)}`).join("\n"));
} catch (e) { ok("runs through", false, e.stack); } finally { await s.stop(); }
console.log(wrong.length ? `${wrong.length} wrong` : "all right"); process.exit(0);
