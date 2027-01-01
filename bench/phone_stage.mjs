// What the phone's checks stand on (phone_check.mjs, phone_terminal.mjs, ../desktop/review/phone.mjs), for nothing: a home folder of its
// own, a model server that answers from a script, windows (the desktop's app-server) and the phone host, all the real binary.
import { spawn, execFileSync } from "node:child_process";
import { generateKeyPairSync, randomBytes } from "node:crypto";
import { createServer } from "node:http";
import { createInterface } from "node:readline";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import zlib from "node:zlib";
import { Line } from "../desktop/phone/net.ts";
import { unb64 } from "../desktop/phone/seal.ts";
import { apply } from "../desktop/phone/state.ts";

const b64u = (b) => Buffer.from(b).toString("base64url");
export const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
export const wrong = [];
export const ok = (what, right, more = "") => { console.log(`${right ? "ok    " : "WRONG "}${what}${right ? "" : `   ${typeof more === "string" ? more : JSON.stringify(more)}`}`); if (!right) wrong.push(what); };
/** Waits until `f` gives something. */
export async function until(what, f, ms = 15000) {
  for (const end = Date.now() + ms; Date.now() < end; await sleep(20)) { const v = await f(); if (v) return v; }
  ok(what, false, "never came");
  return null;
}

export const asked = [], LONG = Array.from({ length: 400 }, (_, i) => `word${i}`).join(" ");
const RICH = "The test sleeps for real and compares wall clock times, so a slow machine makes it fail.\n\n## What changed\n\n- `retry()` takes a **clock** it can be handed\n- the test moves time *itself*\n\n```ts\nexport async function retry<T>(run: () => Promise<T>, { tries = 3, wait = 200, clock = real }: Options = {}) {\n  return attempt(run, tries); // 3 at most\n}\n```\n\n| Run | Before | After |\n|---|---:|---:|\n| one | 31 s | 0.4 s |\n| 200 | never | 82 s |\n\nIt passed 200 times in a row.";
/** The pictures SHOWN names: a page drawn small, and one of more than a megabyte; and its sound, a second of a bell. */
export function pictures(repo) {
  const crc = (b) => zlib.crc32(b), chunk = (t, d) => { const h = Buffer.alloc(8), e = Buffer.alloc(4), body = Buffer.concat([Buffer.from(t), d]); h.writeUInt32BE(d.length); h.write(t, 4); e.writeUInt32BE(crc(body)); return Buffer.concat([h.subarray(0, 4), body, e]); };
  const at = (x, y, w, h) => (y < h * 0.09 ? [40, 42, 46] : x > w * 0.08 && x < w * 0.92 && ((y / h) * 14) % 1 > 0.45 && x < w * (0.45 + 0.4 * Math.abs(Math.sin(Math.floor((y / h) * 14) * 7))) ? [120, 132, 148] : [246, 243, 236]);
  const png = (w, h) => { const raw = Buffer.alloc((w * 3 + 1) * h); for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) raw.set(at(x, y, w, h), y * (w * 3 + 1) + 1 + x * 3); const head = Buffer.alloc(13); head.writeUInt32BE(w); head.writeUInt32BE(h, 4); head.set([8, 2, 0, 0, 0], 8); return Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk("IHDR", head), chunk("IDAT", zlib.deflateSync(raw)), chunk("IEND", Buffer.alloc(0))]); };
  const bmp = (w, h) => { const row = w * 3 + ((4 - ((w * 3) % 4)) % 4), b = Buffer.alloc(54 + row * h); b.write("BM"); b.writeUInt32LE(b.length, 2); b.writeUInt32LE(54, 10); b.writeUInt32LE(40, 14); b.writeInt32LE(w, 18); b.writeInt32LE(h, 22); b.writeUInt16LE(1, 26); b.writeUInt16LE(24, 28); for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) b.set(at(x, h - y, w, h).toReversed(), 54 + y * row + x * 3); return b; };
  const bell = (n = 22050) => { const b = Buffer.alloc(44 + n * 2); b.write("RIFF", 0); b.writeUInt32LE(36 + n * 2, 4); b.write("WAVEfmt ", 8); b.writeUInt32LE(16, 16); b.writeUInt16LE(1, 20); b.writeUInt16LE(1, 22); b.writeUInt32LE(n, 24); b.writeUInt32LE(n * 2, 28); b.writeUInt16LE(2, 32); b.writeUInt16LE(16, 34); b.write("data", 36); b.writeUInt32LE(n * 2, 40);
    for (let i = 0; i < n; i++) b.writeInt16LE(Math.round(Math.sin(i / 4) * Math.exp((-i / n) * 5) * 9000), 44 + i * 2); return b; };
  fs.mkdirSync(path.join(repo, "shots"), { recursive: true });
  for (const [n, b] of [["start.png", png(1280, 800)], ["narrow.png", png(390, 844)], ["large.bmp", bmp(900, 560)], ["bell.wav", bell()]]) fs.writeFileSync(path.join(repo, "shots", n), b);
}
const SHOWN = "The page as it is now:\n\n![The start page](shots/start.png)\n\nBoth sizes, one after the other:\n\n![Wide](shots/start.png) ![Narrow](shots/narrow.png)\n\n![Too large to come by itself](shots/large.bmp)\n\n![Gone](shots/gone.png)\n\n![On the web](https://example.com/a/picture.png)\n\n![The bell](shots/bell.wav)\n\n## How it runs\n\n```mermaid\nflowchart LR\n  A[Phone] --> B[Relay]\n  B --> C[Computer]\n  C --> D{Asks?}\n  D -->|yes| A\n```\n\n| Suite | Before (s) | After (s) |\n|---|---:|---:|\n| unit | 12.4 | 3.1 |\n| browser | 48 | 21.5 |\n| lint | 6 | 6.2 |\n\nThat is all.";
/** A call's tokens as a provider would count them, four characters each: what the last call sent already is cached. */
let sent = 0; const counted = (body, said) => { const all = Math.round(body.length / 4), cached = Math.min(sent, all) >> 7 << 7, out = Math.round(said.length / 4) + 60; sent = all; return { prompt_tokens: all, completion_tokens: out, total_tokens: all + out, prompt_tokens_details: { cached_tokens: cached } }; };
/** What the model does with a message, by a word in it. (`wait`: ms before each answer; `counts`: usage by what was really sent; `blind`: it refuses pictures) */
export const PLAY = {
  LONG: [[], LONG], SHOWN: [[], SHOWN], SLOW: [[["bash", { command: "sleep 60" }]], "Slept."], WRITE: [[["bash", { command: "echo new > made.txt" }]], "Made one file."],
  RETRY: [[["read", { path: "retry.ts" }], ["bash", { command: "git log --oneline -5" }], ["bash", { command: "cat nope.txt" }], ["edit", { path: "retry.ts", old: "  { tries = 3, wait = 200 } = {}", new: "  { tries = 3, wait = 200, clock = real }: Options = {}" }]], RICH],
  PUSH: [[["bash", { command: "git push --force origin fix/retry-clock" }]], "Pushed. The checks have started."], BREAK: null,
};
const model = createServer((req, res) => {
  if (req.method === "GET") { res.setHeader("content-type", "application/json"); return res.end(JSON.stringify({ object: "list", data: [{ id: MODEL.model, object: "model", owned_by: "vllm", max_model_len: 200000 }] })); }
  let b = "";
  req.on("data", (d) => (b += d));
  req.on("end", async () => {
    const m = JSON.parse(b).messages, text = (x) => (typeof x.content === "string" ? x.content : (x.content ?? []).map((p) => p.text ?? "").join(" "));
    asked.push(Object.assign(m, { key: req.headers.authorization })); // (whose it is: VLLM_API_KEY)
    const last = m.findLastIndex((x) => x.role === "user"), want = text(m[last]), done = m.slice(last).filter((x) => x.role === "tool").length, word = Object.keys(PLAY).find((k) => k !== "wait" && k !== "counts" && k !== "blind" && want.includes(k));
    if (PLAY.blind && JSON.stringify(m).includes("image_url")) { res.writeHead(400, { "content-type": "application/json" }); return res.end(JSON.stringify({ error: { message: "This model does not support image input", type: "invalid_request_error" } })); }
    if (word === "BREAK") { res.writeHead(400, { "content-type": "application/json" }); return res.end(JSON.stringify({ error: { message: "the model is not here", type: "invalid_request_error" } })); }
    const [steps, say] = PLAY[word] ?? [[], "Hello from the stand-in."];
    res.writeHead(200, { "content-type": "text/event-stream", connection: "close" });
    const send = (v) => res.write(`data: ${JSON.stringify(v)}\n\n`);
    if (PLAY.wait) await sleep(PLAY.wait);
    if (done < steps.length) send({ choices: [{ index: 0, delta: { role: "assistant", tool_calls: [{ index: 0, id: `c${asked.length}`, type: "function", function: { name: steps[done][0], arguments: JSON.stringify(steps[done][1]) } }] } }] });
    else for (const w of say.match(/\S+\s*/g)) { send({ choices: [{ index: 0, delta: { content: w } }] }); if (word === "LONG" || word === "RETRY") await sleep(3); }
    send({ choices: [{ index: 0, delta: {}, finish_reason: done < steps.length ? "tool_calls" : "stop" }] });
    send({ choices: [], usage: PLAY.counts ? counted(b, done < steps.length ? JSON.stringify(steps[done]) : say) : { prompt_tokens: 1000, completion_tokens: 20, total_tokens: 1020 } });
    res.end("data: [DONE]\n\n");
  });
});
/** A push service, and a browser that asked it for an address: what comes is opened and checked as that browser does it. */
export async function pushService() {
  const S = crypto.subtle, b64 = (b) => Buffer.from(b).toString("base64url"), raw = async (k) => new Uint8Array(await S.exportKey("raw", k)), te = new TextEncoder();
  const its = await S.generateKey({ name: "ECDH", namedCurve: "P-256" }, true, ["deriveBits"]), own = await S.generateKey({ name: "ECDSA", namedCurve: "P-256" }, true, ["sign", "verify"]), auth = crypto.getRandomValues(new Uint8Array(16));
  const mine = await raw(its.publicKey), p = { got: [], heads: [], says: 201 };
  const hkdf = async (salt, key, info, n) => new Uint8Array(await S.deriveBits({ name: "HKDF", hash: "SHA-256", salt, info }, await S.importKey("raw", key, "HKDF", false, ["deriveBits"]), n * 8));
  const open = async (b) => {
    const salt = b.subarray(0, 16), theirs = b.subarray(21, 21 + b[20]), z = new Uint8Array(await S.deriveBits({ name: "ECDH", public: await S.importKey("raw", theirs, { name: "ECDH", namedCurve: "P-256" }, false, []) }, its.privateKey, 256));
    const key = await hkdf(auth, z, Buffer.concat([te.encode("WebPush: info\0"), mine, theirs]), 32), cek = await hkdf(salt, key, te.encode("Content-Encoding: aes128gcm\0"), 16), iv = await hkdf(salt, key, te.encode("Content-Encoding: nonce\0"), 12);
    const t = new Uint8Array(await S.decrypt({ name: "AES-GCM", iv }, await S.importKey("raw", cek, "AES-GCM", false, ["decrypt"]), b.subarray(21 + b[20]))), end = t.findLastIndex((x) => x !== 0);
    if (t[end] !== 2) throw new Error("no end of a record");
    return JSON.parse(new TextDecoder().decode(t.subarray(0, end)));
  };
  const signed = async (h) => {
    const [, t, k] = /^vapid t=([^,]+), k=(.+)$/.exec(h) ?? [], [a, b, s] = t.split("."), says = JSON.parse(Buffer.from(b, "base64url").toString());
    const right = await S.verify({ name: "ECDSA", hash: "SHA-256" }, await S.importKey("raw", Buffer.from(k, "base64url"), { name: "ECDSA", namedCurve: "P-256" }, false, ["verify"]), Buffer.from(s, "base64url"), te.encode(`${a}.${b}`));
    return right && says.aud === `http://127.0.0.1:${server.address().port}` && says.exp - Date.now() / 1000 < 86_400 && says.exp * 1000 > Date.now() && /^https:/.test(says.sub);
  };
  const server = createServer((req, res) => {
    // (another tazuna here that looks what runs on this computer asks each port for its icon)
    if (req.method !== "POST") return res.end();
    const parts = [];
    req.on("data", (d) => parts.push(d));
    req.on("end", async () => {
      if (p.says === 201) { const body = new Uint8Array(Buffer.concat(parts)); p.heads.push({ ...req.headers, signed: await signed(req.headers.authorization), size: body.length }); p.got.push(await open(body).catch((e) => ({ error: String(e) }))); }
      res.writeHead(p.says); res.end();
    });
  });
  await new Promise((r) => server.listen(0, "127.0.0.1", r));
  p.to = { endpoint: `http://127.0.0.1:${server.address().port}/push/a`, p256dh: b64(mine), auth: b64(auth), pub: b64(await raw(own.publicKey)), d: (await S.exportKey("jwk", own.privateKey)).d };
  p.stop = () => server.close();
  return p;
}
/** A phone: its line, what it shows, and how many bytes came for it. */
export function phoneOf(pc, me) {
  const f = { home: null, talk: null, c: null, states: [], lost: null, back: null, bytes: 0, kinds: {}, why: null };
  f.line = new Line(pc, me, (m) => {
    f.bytes += JSON.stringify(m).length;
    if (process.env.BYTES) f.kinds[m.t] = (f.kinds[m.t] ?? 0) + JSON.stringify(m).length;
    if (m.t === "home") f.home = { ...f.home, ...m };
    else if (m.t === "lost") f.lost = m;
    else if (m.t === "back") f.back = m;
    else if (m.t === "view" && m.c === f.c) { const n = apply(f.talk, m); if (!n) ok("a view fits on the one before", false, m); f.talk = n; }
  }, (s, why) => { f.states.push(s); f.why = why ?? f.why; if (s === "on" && f.c) f.line.send({ op: "open", c: f.c, dir: f.dir }); });
  f.open = (c, dir) => { Object.assign(f, { c, dir, talk: null }); f.line.send({ op: "open", c, dir }); };
  f.texts = () => (f.talk?.blocks ?? []).filter((b) => b.kind === "text").map((b) => b.text);
  f.do = (v) => f.line.ask({ op: "talk", c: f.c, do: v });
  return f;
}

export const secretOf = (shown) => unb64(/#c=([\w-]+)/.exec(shown.link)[1]);
export const prompts = (f) => f.talk.blocks.filter((b) => b.kind === "prompt").map((b) => b.text);
export const MODEL = { model: "stand-in", url: "http://127.0.0.1:8000/v1", key_env: "VLLM_API_KEY", effort: "low" };

/** The account's server as far as computers together need it (accounts/worker.js; its own checks are sync_units.mjs): who there is,
 * and what each said of itself, sealed. `link` makes a stage's computer one of the account's. */
export async function accountServer() {
  const a = { all: [], down: false, asked: 0 }, k = b64u(randomBytes(32)), account = b64u(randomBytes(16));
  const server = createServer((req, res) => {
    let b = "";
    req.on("data", (d) => (b += d));
    req.on("end", () => {
      // (whoever only looks whether a web server is here: far_check's list of what runs)
      if (!b) { res.writeHead(404); return res.end(); }
      const id = String(req.headers["x-tazuna"]).split(".")[1], me = a.all.find((c) => c.id === id), v = JSON.parse(b), say = (status, o) => { res.writeHead(status, { "content-type": "application/json" }); res.end(JSON.stringify(o)); };
      a.asked += 1;
      if (a.down) return say(503, { why: "down" });
      if (!me || me.gone) return say(410, { why: "gone" });
      if (v.leave) me.gone = Date.now();
      Object.assign(me, { seen: Date.now(), about: v.about ?? me.about });
      say(200, { n: 0, got: [], now: Date.now(), computers: a.all });
    });
  });
  await new Promise((r) => server.listen(0, "127.0.0.1", r));
  a.url = `http://127.0.0.1:${server.address().port}`;
  a.link = (s) => {
    const id = b64u(randomBytes(16)), d = path.join(s.home, ".local/share/tazuna/sync");
    fs.mkdirSync(d, { recursive: true, mode: 0o700 });
    fs.writeFileSync(path.join(d, "sync.json"), JSON.stringify({ server: a.url, account, computer: id, key: b64u(generateKeyPairSync("ec", { namedCurve: "prime256v1" }).privateKey.export({ type: "pkcs8", format: "der" })), k }), { mode: 0o600 });
    a.all.push({ id, about: null, made: Date.now(), seen: Date.now(), gone: null });
    return id;
  };
  a.stop = () => server.close();
  return a;
}

/** The relay as `wrangler dev` runs it here, on `port`. `kept`: a folder of its own. */
export function relayHere(port) {
  if (!fs.existsSync("desktop/dist-phone/index.html")) throw new Error("first: npm --prefix desktop run phone");
  const windows = process.platform === "win32", cwd = path.resolve("relay"), kept = fs.mkdtempSync(path.join(windows ? os.tmpdir() : "/tmp", "tazuna-relay-")), url = `http://127.0.0.1:${port}`;
  let worker = null;
  // (wrangler's own processes are ended with it: a group of their own)
  const up = async () => {
    worker = spawn(process.execPath, [path.join(cwd, "node_modules/wrangler/bin/wrangler.js"), "dev", "--port", String(port), "--ip", "127.0.0.1", "--persist-to", kept], { cwd, detached: !windows, stdio: "ignore", env: { ...process.env, WRANGLER_SEND_METRICS: "false" } });
    await until("the relay is up", () => fetch(`${url}/`).then((r) => r.ok, () => false), 40000);
  };
  const down = async () => {
    const w = worker; worker = null; if (!w) return;
    const end = new Promise((r) => w.once("exit", r));
    if (windows) execFileSync("taskkill", ["/T", "/F", "/PID", String(w.pid)], { stdio: "ignore" }); else process.kill(-w.pid, "SIGTERM");
    await Promise.race([end, sleep(5000)]);
  };
  return { url, kept, up, down, clean: () => fs.rmSync(kept, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 }) };
}

/** `web`: the folder of the phone's page, served by the host. `more`: into the environment. `project`: its folder's name. */
export async function stage(exe, web, more = {}, project = "proj") {
  // (MODEL_PORT=0: any free one, beside another check that has the usual)
  if (!model.listening) await new Promise((r) => model.listen(+(process.env.MODEL_PORT ?? 8000), "127.0.0.1", r));
  MODEL.url = `http://127.0.0.1:${model.address().port}/v1`;
  const EXE = path.resolve(exe), PORT = 20000 + Math.floor(Math.random() * 20000), cache = path.join(os.homedir(), ".cache");
  fs.mkdirSync(cache, { recursive: true });
  const tmp = fs.realpathSync(fs.mkdtempSync(path.join(cache, "tazuna-phone-"))), home = path.join(tmp, "home"), repo = path.join(tmp, "work", project), kept = path.join(home, ".local/share/tazuna/phone");
  for (const d of [home, repo]) fs.mkdirSync(d, { recursive: true });
  // (the real relay hears nothing of a check)
  const env = { ...Object.fromEntries(Object.entries(process.env).filter(([k]) => !/^(TAZUNA|CLAUDE|ANTHROPIC|OPENAI)/.test(k))), HOME: home, USERPROFILE: home, TAZUNA_PHONE_PORT: String(PORT), TAZUNA_PHONE_RELAY: "", VLLM_API_KEY: "x", ...(web ? { TAZUNA_PHONE_WEB: path.resolve(web) } : {}), ...more };
  const git = (...a) => execFileSync("git", ["-c", "user.name=t", "-c", "user.email=t@t", ...a], { cwd: repo, env });
  git("init", "-q", "-b", "main");
  fs.writeFileSync(path.join(repo, "a.txt"), "a\n");
  fs.writeFileSync(path.join(repo, "retry.ts"), "import { sleep } from './sleep'\n\nexport async function retry<T>(\n  run: () => Promise<T>,\n  { tries = 3, wait = 200 } = {}\n): Promise<T> {\n  for (let n = 1; ; n++) {\n    try { return await run() }\n    catch (e) { if (n === tries) throw e }\n    await sleep(wait * 2 ** n)\n  }\n}\n");
  git("add", "-A"); git("commit", "-qm", "first");
  const windows = [], terminals = [];
  /** A window's core, as the desktop runs it. (`heard`: the last line of each kind) */
  const openWindow = (more = {}, cwd = repo, ...args) => {
    const p = spawn(EXE, ["app-server", "--allow-non-git", ...args], { cwd, env: { ...env, ...more }, stdio: ["pipe", "pipe", "inherit"] }), w = { p, view: null, blocks: [], phone: null, back: null, heard: {} };
    createInterface({ input: p.stdout }).on("line", (l) => {
      const v = JSON.parse(l);
      if (v.type) w.heard[v.type] = v;
      if (v.type === "phone") w.phone = v;
      if (v.type === "send_rejected") w.back = v;
      if (v.blocks) { w.blocks = w.blocks.slice(0, v.from ?? 0).concat(v.blocks); w.view = { ...v, blocks: w.blocks }; }
    });
    w.say = (v) => p.stdin.write(`${JSON.stringify(v)}\n`);
    windows.push(w);
    return w;
  };
  /** tazuna in a terminal of its own (pty_screen.py; python with pyte: uv brings it, or PYTHON has it). */
  const openTerminal = (args = [], rows = 40, cols = 100, more = {}, at = repo) => {
    const run = [path.join(import.meta.dirname, "pty_screen.py"), rows, cols, EXE, ...(args[0] === "shell" ? [] : ["--allow-non-git"]), ...args].map(String), [cmd, ...first] = process.env.PYTHON ? [process.env.PYTHON] : ["uv", "run", "-q", "--with", "pyte==0.8.2", "python3"];
    // (never this user's browser or clipboard)
    const p = spawn(cmd, [...first, ...run], { cwd: at, env: { ...env, UV_CACHE_DIR: process.env.UV_CACHE_DIR ?? path.join(os.homedir(), ".cache/uv"), TAZUNA_NO_UPDATE_CHECK: "1", TAZUNA_CLIPBOARD_FILE: path.join(tmp, "clip"), ...more }, stdio: ["pipe", "pipe", "inherit"] }), t = { p, text: "", ended: undefined, paged: 0 };
    createInterface({ input: p.stdout }).on("line", (l) => { const v = JSON.parse(l); if (v.text != null) t.text = v.text; if (v.page) t.paged += 1; if ("ended" in v) t.ended = v.ended; });
    const say = (v) => p.stdin.write(`${JSON.stringify(v)}\n`);
    t.key = (key) => say({ key });
    t.size = (r, c) => { t.text = ""; say({ size: [r, c] }); }; // (what it drew before counts no more)
    t.page = async (file) => { const n = t.paged; say({ page: file }); await until("the screen as a page", () => t.paged > n); };
    /** Typed, and sent once it stands there: enter in the same breath is part of a paste. */
    t.say = async (text) => { t.key(text); await until(`"${text}" is typed`, () => t.has(text)); await sleep(60); t.key("\r"); };
    /** The screen on one line, its frames gone: words that wrap are found too. */
    t.flat = () => t.text.replace(/[│╭╮╰╯─▎]/g, " ").replace(/\s+/g, " ");
    t.has = (x) => t.flat().includes(x.replace(/\s+/g, " "));
    terminals.push(t);
    return t;
  };
  // (whatever ends this ends them too: a host would stay for ten minutes with what it started)
  process.on("exit", () => { for (const w of [...windows, ...terminals]) w.p.kill(); try { process.kill(JSON.parse(fs.readFileSync(path.join(kept, "host.json"))).pid); } catch { /* none, or gone */ } });
  const stop = async () => {
    for (const w of [...windows, ...terminals]) if (w.p.exitCode === null) w.p.kill();
    model.close();
    await sleep(300);
    // (Windows: a process that just ended still holds its folder, and a window that is still open does: far.mjs)
    if (wrong.length) console.log("kept:", tmp); else try { fs.rmSync(tmp, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 }); } catch (e) { console.log("left:", tmp, e.code); }
  };
  const host = () => { try { return JSON.parse(fs.readFileSync(path.join(kept, "host.json"))).pid; } catch { return null; } };
  return { PORT, tmp, home, repo, kept, env, git, host, openWindow, openTerminal, stop };
}
