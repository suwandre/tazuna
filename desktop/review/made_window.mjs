// The desktop window over the real core for the checks of things made (makes.mjs: pictures, sounds.mjs: music and voices, speech.mjs: what was said, as text): the
// shell's part over HTTP, for one window, and a browser in place of the app. PW: Playwright; LOOK=light; ENGINE=webkit.
//   node review/CHECK.mjs DIST [SHOTS] [tazuna]
import { execFile, spawn } from "node:child_process";
import { createRequire } from "node:module";
import { createServer } from "node:http";
import { createInterface } from "node:readline";
import fs from "node:fs";
import path from "node:path";
import { ok, sleep, until as waits, wrong } from "../../bench/phone_stage.mjs";

const require = createRequire(import.meta.url), pw = require(process.env.PW || "playwright"), audit = require("./audit.cjs"), look = process.env.LOOK || "dark", engine = process.env.ENGINE || "chromium";
const [dist, shots, program = "../target/debug/tazuna"] = process.argv.slice(2);
if (!dist) throw new Error("the built page first: npx vite build --outDir DIST");
if (shots) fs.mkdirSync(shots, { recursive: true });
const slow = process.env.CI ? 3 : 1; // (a runner is slower than a Mac)
setTimeout(() => { console.log("too long"); process.exit(1); }, 150_000 * slow).unref();
export const exe = program;
export const until = async (what, f, ms = 10_000) => { const v = await waits(what, f, ms * slow); if (!v) throw new Error(`stopped at "${what}"`); return v; };
export const files = (d) => (fs.existsSync(d) ? fs.readdirSync(d) : []);

const TYPES = { ".html": "text/html; charset=utf-8", ".js": "text/javascript", ".css": "text/css", ".svg": "image/svg+xml", ".woff2": "font/woff2" };
const inPage = ([projects, theme]) => {
  Object.defineProperty(navigator, "userAgent", { get: () => "Mozilla/5.0 (X11; Linux x86_64) Chrome/140" });
  if (!localStorage.getItem("tazuna.setup")) { localStorage.setItem("tazuna.setup", "1"); localStorage.setItem("tazuna.projects", JSON.stringify(projects)); localStorage.setItem("tazuna.theme", theme); localStorage.setItem("tazuna.sidebar", "full"); /* (the chats are found by their rows) */ }
  const h = {}, cbs = {}; let n = 0;
  new EventSource("/events").onmessage = (e) => { const ev = JSON.parse(e.data); for (const id of h[ev.event] || []) cbs[id]({ event: ev.event, id: 1, payload: ev.payload }); };
  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} };
  window.__TAURI_INTERNALS__ = { metadata: { currentWindow: { label: "main" }, currentWebview: { label: "main", windowLabel: "main" } }, transformCallback: (cb) => ((cbs[++n] = cb), n),
    async invoke(cmd, args) {
      if (cmd === "plugin:event|listen") { (h[args.event] ??= []).push(args.handler); return n; }
      const raw = args instanceof Uint8Array, r = await fetch(raw ? `/raw/${cmd}` : "/", { method: "POST", body: raw ? args : JSON.stringify({ cmd, args }) }); if (/octet/.test(r.headers.get("content-type") ?? "")) return r.arrayBuffer();
      const v = await r.json(); if (v.err) throw v.err; return v.ok; } };
};

/** The window on the stage `s` (bench/phone_stage.mjs), its page open. `over()` ends it and the check; `over.wrong(e)`: it stopped. */
export async function windowOn(s) {
  // (what went to and fro last, with the seconds since the start: said when the check stops)
  const began = Date.now(), lately = [], note = (way, tid, what) => { lately.push(`${((Date.now() - began) / 1000).toFixed(2)} ${way} ${String(tid).slice(0, 4)} ${what}`); if (lately.length > 70) lately.shift(); };
  const told = ({ type, from, blocks }) => `${type}${blocks ? ` from ${from ?? 0}: ${blocks.map((b) => b.kind).join(" ")}` : ""}`;
  const kids = new Map(), ears = new Set(), opened = [], emit = (ev) => { if (ev.payload?.msg) note("<", ev.payload.tid, told(ev.payload.msg)); else note("<", ev.payload, ev.event); ears.forEach((r) => r.write(`data: ${JSON.stringify(ev)}\n\n`)); };
  const say = (tid, v) => { if (!kids.has(tid)) throw "that conversation is not running"; kids.get(tid).stdin.write(`${JSON.stringify(v)}\n`); }, stop = (tid) => { const k = kids.get(tid); kids.delete(tid); k?.stdin.end('{"op":"quit"}\n'); };
  const asks = (...a) => new Promise((done) => execFile(path.resolve(exe), a, { cwd: s.home, env: { ...s.env, TAZUNA_NO_UPDATE_CHECK: "1" } }, (_, out) => { try { done(JSON.parse(out)); } catch { done(null); } }));
  const T = {
    start: async ({ tid, cwd, profile, savedModel }) => {
      stop(tid);
      await new Promise((r) => setTimeout(r, 60)); // (a busy computer: what the window asks meanwhile has to wait for it)
      const k = spawn(path.resolve(exe), ["app-server", "--allow-non-git", ...(profile ? ["--profile", profile] : [])], { cwd: cwd ?? s.home, env: { ...s.env, TAZUNA_NO_UPDATE_CHECK: "1" }, stdio: ["pipe", "pipe", "inherit"] });
      kids.set(tid, k); if (savedModel) say(tid, { op: "model", restore: true, ...savedModel });
      createInterface({ input: k.stdout }).on("line", (l) => { let msg; try { msg = JSON.parse(l); } catch { return; } /* (one it ended in the middle of: the shell leaves it out too) */ emit({ event: "tazuna-view", payload: { tid, msg } }); }); k.on("exit", () => kids.get(tid) === k && emit({ event: "tazuna-exit", payload: tid }));
      return cwd ?? s.home;
    },
    op: ({ tid, msg }) => say(tid, msg), send: ({ tid, text, agent, draft }) => say(tid, { op: "send", text, agent, draft }), interrupt: ({ tid }) => say(tid, { op: "interrupt" }), 
    // (a core sends what changed; what it still had to say as it was closed joins nothing the window has, and is nobody's any more)
    stop: ({ tid }) => { stop(tid); emit({ event: "tazuna-view", payload: { tid, msg: { type: "view", from: 9, blocks: [] } } }); },
    image_data: ({ path: p, cwd }) => { const f = path.resolve(cwd ?? "/", p); if (!fs.existsSync(f)) throw "No such file"; return `data:image/png;base64,${fs.readFileSync(f).toString("base64")}`; },
    // (as the shell has it, src-tauri `sound_data`: from the conversation's folder, or by its whole path)
    sound_data: ({ path: p, cwd }) => { if (!cwd && !path.isAbsolute(p)) throw "a relative path needs its folder"; const f = path.resolve(cwd ?? "/", p); if (!fs.existsSync(f)) throw "it is not here any more"; return fs.readFileSync(f); },
    // (src-tauri `sound_secs` and `dictate`: the core's part, asked as they ask it)
    sound_secs: async ({ path: p, cwd }) => { const v = await asks("secs", path.resolve(cwd ?? "/", p)); if (typeof v !== "number") throw "it does not say how long it is"; return v; },
    dictate: async (wav) => { const f = path.join(s.home, `said-${Date.now()}.wav`); fs.writeFileSync(f, wav); const v = await asks("dictate", f); fs.rmSync(f); if (typeof v?.text !== "string") throw v?.error ?? "nothing came back"; return v.text; },
    open_in: ({ path: p, app }) => { if (app) opened.push([p, app]); return ["files", "vscode"]; }, widgets_list: () => [], pick_files: () => s.picks ?? [], "plugin:app|version": () => "0.33.0", git_branch: () => "main",
  };
  const web = createServer(async (q, r) => {
    const u = q.url.split("?")[0];
    if (u === "/events") { r.writeHead(200, { "content-type": "text/event-stream" }); ears.add(r); return q.on("close", () => ears.delete(r)); }
    if (q.method === "POST") { const all = []; for await (const c of q) all.push(c); const b = Buffer.concat(all), { cmd, args } = u.startsWith("/raw/") ? { cmd: u.slice(5), args: b } : JSON.parse(b.toString()); if (args?.tid) note(">", args.tid, `${cmd} ${JSON.stringify(args.msg ?? args.text ?? "").slice(0, 110)}`); try { const v = (await T[cmd]?.(args ?? {})) ?? null; if (Buffer.isBuffer(v)) { r.writeHead(200, { "content-type": "application/octet-stream" }); r.end(v); } else r.end(JSON.stringify({ ok: v })); } catch (e) { r.end(JSON.stringify({ err: String(e) })); } return; }
    const f = path.join(dist, u === "/" ? "index.html" : path.normalize(u)); if (!fs.existsSync(f)) { r.writeHead(404); return r.end(); }
    r.writeHead(200, { "content-type": TYPES[path.extname(f)] ?? "application/octet-stream" }); r.end(fs.readFileSync(f));
  });
  await new Promise((r) => web.listen(0, "127.0.0.1", r));
  const browser = await pw[engine].launch(engine !== "chromium" ? {} : { ...(process.env.CHROMIUM ? { executablePath: process.env.CHROMIUM } : {}), args: s.voice ? ["--use-fake-ui-for-media-stream", "--use-fake-device-for-media-stream", `--use-file-for-fake-audio-capture=${s.voice}`] : [] }), errors = [];
  const c = await browser.newContext({ viewport: { width: 1280, height: 860 }, colorScheme: look, deviceScaleFactor: 1 }); await c.addInitScript(inPage, [[s.repo], look]);
  const p = await c.newPage(); p.setDefaultTimeout(9000 * slow); let ended = false; p.on("pageerror", (e) => ended || errors.push(String(e))); p.on("console", (m) => ended || (m.type() === "error" && !/404/.test(m.text()) && errors.push(m.text())));
  const shot = async (n, moves) => { await sleep(350); if (shots) await p.screenshot({ path: path.join(shots, `${look}-${n}.png`) }); if (moves) return; /* (words that shimmer have no colour of their own to measure) */ const a = await p.evaluate(audit); ok(`${n}: nothing is cut or too pale`, !a.overflowX && !Object.keys(a.contrast).length && !(a.unreadable ?? []).length, { contrast: a.contrast, unreadable: a.unreadable, x: a.overflowX }); };
  const over = async (then) => {
    ok("the page had no errors", !errors.length, errors.slice(0, 5));
    ended = true; await browser.close(); for (const t of [...kids.keys()]) stop(t); web.closeAllConnections(); web.close(); then?.(); await s.stop();
    console.log(wrong.length ? `${wrong.length} wrong` : `all right (${engine}, ${look})`); process.exit(wrong.length ? 1 : 0);
  };
  over.wrong = async (e) => { ok(String(e), false); if (shots) await p.screenshot({ path: path.join(shots, `${look}-wrong.png`) }).catch(() => {}); console.log((await p.locator("main").innerText().catch(() => "")).slice(-900)); console.log(`── the box: ${JSON.stringify(await p.getByRole("textbox", { name: "Message", exact: true }).inputValue().catch(() => ""))}, ${((Date.now() - began) / 1000).toFixed(2)} s; what went to and fro last:\n${lately.join("\n")}`); };
  await p.goto(`http://127.0.0.1:${web.address().port}/`);
  return { p, shot, opened, over, has: (t, o) => p.getByText(t, o).first().isVisible(), box: p.getByRole("textbox", { name: "Message", exact: true }), side: p.locator("aside[aria-label=Conversations]") };
}
