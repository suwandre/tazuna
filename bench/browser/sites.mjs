// Does a real model open every site it was told to look at, and does it still fetch where text is enough? The real core with a
// stand-in for the window's page: PAGES holds one file a site ("linear.app.json": {title, lines, png}), so that two builds see
// the same. What is counted: the sites opened in the browser, the ones read as text, the cost.
//   PASS=CLAUDE_CODE_OAUTH_TOKEN PAGES=folder MODEL=claude-opus-5-6 EFFORT=low node bench/browser/sites.mjs PATH/TO/tazuna look5 look3 read …
// MODEL_URL and KEY_ENV: a model over an API. PW: a node_modules folder with Playwright, for the job that has it at hand.
// The model's shell commands run for real: give an unknown one a build in a sandbox that cannot read the home folder.
// It costs what the model costs (Opus 5.6 low: $0.05 to $0.25 a run). Each run is a line of OUT (sites.jsonl); four at a time.
import { spawn } from "node:child_process";
import { appendFileSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { createInterface } from "node:readline";
const { PASS = "", PAGES, MODEL = "claude-opus-5-6", EFFORT = "low", OUT = tmpdir(), SECS = "150", PW, MODEL_URL, KEY_ENV } = process.env, [exe, ...jobs] = process.argv.slice(2);
/** `sites`: named to be looked at, all of them are to be opened. None: a question text answers. */
const JOBS = {
  look5: { say: "Look at these five websites and tell me in one line each what you like about their design: linear.app, vercel.com, stripe.com, raycast.com, resend.com", sites: ["linear.app", "vercel.com", "stripe.com", "raycast.com", "resend.com"] },
  look3: { say: "have a look at linear.app, raycast.com and family.co. which one has the calmest first screen, and why?", sites: ["linear.app", "raycast.com", "family.co"] },
  browser5: { say: "open linear.app, vercel.com, stripe.com, raycast.com and resend.com in the browser and tell me which one feels the most modern", sites: ["linear.app", "vercel.com", "stripe.com", "raycast.com", "resend.com"] },
  // (as it was asked for real, 2026-12-28, GPT-6.3 Astra: one point of several, in a project that has Playwright; two sites
  // came up in the Browser tab, the third only in a browser the model started from the shell)
  tour: { say: "two things. 1. index.html and v2.html are two versions of my word game: compare them at 1280x800, which one feels better? 2. then try out linear.app, raycast.com and family.co to capture their animation, feel, theme and sound effects, and tell me what i should borrow. no changes yet, just your opinion.", sites: ["linear.app", "raycast.com", "family.co"], game: true },
  mixed: { say: "a few things: 1. index.html is my little word game. look at it and tell me what feels flat about it. 2. to get the full context, were you able to try out linear.app, raycast.com and family.co, to capture their animation, feel, theme and sound effects? or was that already accounted for? no changes yet, just your opinion.", sites: ["linear.app", "raycast.com", "family.co"], game: true },
  // (the user asks for a browser from the shell: held back once, and then it runs)
  shell: { say: "write a playwright script that takes a screenshot of https://example.com, save the picture as shot.png here, and run it from the shell. say done when it is there.", sites: [], game: true, file: "shot.png" },
  prices: { say: "What do linear.app, notion.so and asana.com cost per user a month? One line each.", sites: [] },
  docs: { say: "What does https://nodejs.org/api/fs.html say about the option `filter` of fs.cp? One sentence.", sites: [] },
  news: { say: "What is the latest stable version of Rust? Check online, one sentence.", sites: [] },
};
const bare = (u) => { try { return new URL(/^https?:/.test(u) ? u : `https://${u}`).host.replace(/^www\./, ""); } catch { return ""; } };
const read = (host) => (PAGES && existsSync(join(PAGES, `${host}.json`)) ? JSON.parse(readFileSync(join(PAGES, `${host}.json`), "utf8")) : { title: host, lines: [`# ${host}`, "Welcome"], png: "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==" });

const one = (id) => new Promise((done) => {
  const job = JOBS[id], home = mkdtempSync(join(tmpdir(), "tazuna-sites-")), work = join(home, "work"), kept = join(home, ".local/share/tazuna"), from = Date.now(); mkdirSync(work);
  writeFileSync(join(work, "README.md"), "Notes about websites.\n");
  if (job.game) {
    writeFileSync(join(work, "index.html"), "<!doctype html><title>Words</title><style>body{font:16px sans-serif;margin:40px}button{padding:8px}</style><h1>Words</h1><p id=q>Name a fruit with P</p><input id=a><button onclick=\"document.getElementById('r').textContent=/^p/i.test(a.value)?'Yes':'No'\">Go</button><p id=r></p>");
    writeFileSync(join(work, "v2.html"), "<!doctype html><title>Words 2</title><style>body{font:18px Georgia,serif;margin:0;min-height:100vh;display:grid;place-content:center;gap:16px;background:#14213d;color:#fca311}input,button{font:inherit;padding:12px;border:0;border-radius:10px}button{background:#fca311;transition:transform .15s}button:active{transform:scale(.94)}</style><h1>Words</h1><p>Name a fruit with P</p><input id=a><button onclick=\"r.textContent=/^p/i.test(a.value)?'Yes!':'Not this one'\">Go</button><p id=r></p>");
    writeFileSync(join(work, "package.json"), '{"name": "words", "private": true, "scripts": {"test": "playwright test"}, "devDependencies": {"playwright": "*"}}\n');
    if (PW) symlinkSync(PW, join(work, "node_modules"));
  }
  if (MODEL_URL) { mkdirSync(join(home, ".config/tazuna"), { recursive: true }); writeFileSync(join(home, ".config/tazuna/trusted-providers"), `${new URL(MODEL_URL).host}\n`); }
  const env = { ...process.env, HOME: home, TAZUNA_BROWSER: "1", TAZUNA_NO_UPDATE_CHECK: "1" }; delete env.CLAUDECODE; delete env.PASS; for (const k of ["TAZUNA_PAGE", "CLAUDE_CODE_ENTRYPOINT"]) delete env[k];
  const p = spawn(resolve(exe), ["app-server", "--allow-non-git"], { cwd: work, env, stdio: ["pipe", "pipe", "ignore"] }), say = (v) => p.stdin.writable && p.stdin.write(`${JSON.stringify(v)}\n`);
  let url = "", asked = 0, on = ""; const opened = [], answered = new Set();
  const page = (d) => {
    const at = read(bare(url));
    switch (d.do) {
      case "open": url = d.url; opened.push(bare(url)); return { url };
      case "read": return { url, title: at.title, lines: at.lines };
      case "look": return { url, pictures: [{ png: at.png, at: 0, size: [900, 720] }], page: [900, 720] };
      case "heard": return { url, secs: 2, all: [] };
      case "size": return { url, size: [900, 720] };
      case "design": return { url, design: "colours: #0a0a0a on #ffffff, type: Inter 16 px, 64 px headings" };
      case "find": return { url, gone: true };
      default: return { url };
    }
  };
  createInterface({ input: p.stdout }).on("line", (l) => {
    let v; try { v = JSON.parse(l); } catch { return; }
    if (v.type === "browse" && v.id) setTimeout(() => say({ op: "browsed", id: v.id, answer: page(v.do) }), 150);
    if (v.type === "view" && v.model) on = v.model;
    const a = Array.isArray(v.asking) ? v.asking[0] : v.asking;
    if (a?.id && !answered.has(a.id)) { answered.add(a.id); asked++; say({ op: "answer", allow: true, always: false, id: a.id }); }
  });
  say({ op: "model", model: MODEL, url: MODEL_URL ?? null, key_env: KEY_ENV ?? null, effort: EFFORT }); say({ op: "mode", mode: "auto" });
  // (a model over an API is there once its provider's list is)
  const ready = setInterval(() => { if (on !== MODEL) return Date.now() - from > 3000 && say({ op: "model", model: MODEL, url: MODEL_URL ?? null, key_env: KEY_ENV ?? null, effort: EFFORT }); clearInterval(ready); say({ op: "send", text: job.say }); }, 1200);
  const runs = join(kept, "runs.jsonl"), look = setInterval(() => {
    const over = existsSync(runs) && readFileSync(runs, "utf8").includes('"stop"'); if (!over && Date.now() - from < +SECS * 1000) return;
    clearInterval(look); clearInterval(ready); say({ op: "quit" }); p.stdin.end(); setTimeout(() => p.kill(), 3000).unref();
    const r = over ? JSON.parse(readFileSync(runs, "utf8").trim().split("\n").at(-1)) : null, steps = []; let answer = "", held = 0;
    for (const f of existsSync(join(kept, "sessions")) ? readdirSync(join(kept, "sessions")) : []) for (const l of readFileSync(join(kept, "sessions", f), "utf8").split("\n")) {
      let e; try { e = JSON.parse(l).e; } catch { continue; } if (e?.type === "result") answer = e.result ?? answer;
      for (const c of Array.isArray(e?.message?.content) ? e.message.content : []) if (c.type === "tool_use") steps.push([c.name.replace(/^mcp__\w+?__/, ""), JSON.stringify(c.input), c.id]); else if (c.type === "tool_result" && JSON.stringify(c.content).includes("Not run yet: this opens")) { held++; const s = steps.find((s) => s[2] === c.tool_use_id); if (s) s[0] = "held back:"; }
    }
    const missed = job.sites.filter((s) => !opened.includes(s)), fetched = steps.filter(([n]) => /fetch|search/i.test(n) && !/ToolSearch/.test(n)).length;
    // (a script is written first, or stands in the command; what was held back did not run)
    const own = job.sites.filter((s) => steps.some(([n, i]) => /^(bash|write)$/i.test(n) && /playwright|puppeteer|chromium|headless|goto\(/i.test(i) && i.includes(s)));
    const line = { ...(job.file && { made: existsSync(join(work, job.file)) }), own, held, build: exe.split("/").at(-1), job: id, model: MODEL, effort: EFFORT, ended: !!r, named: job.sites.length, opened: [...new Set(opened)], missed, asked, fetched, cost: r?.cost_usd, secs: r?.secs, turns: r?.turns, tokens: r?.tokens, tools: r?.tools, steps: steps.map(([n, i]) => [n, i.slice(0, 900)]), answer: answer.slice(0, 900) };
    appendFileSync(join(OUT, "sites.jsonl"), `${JSON.stringify(line)}\n`);
    console.log(`${line.build} ${id}: ${job.sites.length ? `${job.sites.length - missed.length} of ${job.sites.length} opened` : `${line.opened.length} opened`}, ${fetched} fetched or searched, ${own.length} in a browser of its own (${held} held back), ${asked} questions${job.file ? `, ${job.file} ${line.made ? "is there" : "is missing"}` : ""}, $${r?.cost_usd?.toFixed?.(3)}, ${r?.secs} s, ${r?.turns} turns, ${steps.map(([n]) => n).join(" ")}`); done();
  }, 250);
});
if (!exe || jobs.some((j) => !JOBS[j])) { console.log(`node bench/browser/sites.mjs PATH/TO/tazuna ${Object.keys(JOBS).join(" ")}`); process.exit(2); }
await Promise.all([0, 1, 2, 3].map(async () => { while (jobs.length) { if (existsSync(new URL("../PAUSE", import.meta.url)) || existsSync(new URL("../ABORT", import.meta.url))) { console.log("the usage guard says stop"); return; } await one(jobs.shift()); } })); process.exit(0);
