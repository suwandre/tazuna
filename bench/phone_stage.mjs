// What the phone's two checks stand on (phone_check.mjs, ../desktop/review/phone.mjs), for nothing: a home folder of its
// own, a model server that answers from a script, windows (the desktop's app-server) and the phone host, all the real binary.
import { spawn, execFileSync } from "node:child_process";
import { createServer } from "node:http";
import { createInterface } from "node:readline";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";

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
/** What the model does with a message, by a word in it. */
const PLAY = {
  LONG: [[], LONG], SLOW: [[["bash", { command: "sleep 60" }]], "Slept."], WRITE: [[["bash", { command: "echo new > made.txt" }]], "Made one file."],
  RETRY: [[["read", { path: "retry.ts" }], ["bash", { command: "git log --oneline -5" }], ["bash", { command: "cat nope.txt" }], ["edit", { path: "retry.ts", old: "  { tries = 3, wait = 200 } = {}", new: "  { tries = 3, wait = 200, clock = real }: Options = {}" }]], RICH],
  PUSH: [[["bash", { command: "git push --force origin fix/retry-clock" }]], "Pushed. The checks have started."], BREAK: null,
};
const model = createServer((req, res) => {
  if (req.method === "GET") { res.setHeader("content-type", "application/json"); return res.end(JSON.stringify({ object: "list", data: [{ id: "stand-in", object: "model", owned_by: "vllm", max_model_len: 200000 }] })); }
  let b = "";
  req.on("data", (d) => (b += d));
  req.on("end", async () => {
    const m = JSON.parse(b).messages, text = (x) => (typeof x.content === "string" ? x.content : (x.content ?? []).map((p) => p.text ?? "").join(" "));
    asked.push(m);
    const last = m.findLastIndex((x) => x.role === "user"), want = text(m[last]), done = m.slice(last).filter((x) => x.role === "tool").length, word = Object.keys(PLAY).find((k) => want.includes(k));
    if (word === "BREAK") { res.writeHead(400, { "content-type": "application/json" }); return res.end(JSON.stringify({ error: { message: "the model is not here", type: "invalid_request_error" } })); }
    const [steps, say] = PLAY[word] ?? [[], "Hello from the stand-in."];
    res.writeHead(200, { "content-type": "text/event-stream", connection: "close" });
    const send = (v) => res.write(`data: ${JSON.stringify(v)}\n\n`);
    if (done < steps.length) send({ choices: [{ index: 0, delta: { role: "assistant", tool_calls: [{ index: 0, id: `c${asked.length}`, type: "function", function: { name: steps[done][0], arguments: JSON.stringify(steps[done][1]) } }] } }] });
    else for (const w of say.match(/\S+\s*/g)) { send({ choices: [{ index: 0, delta: { content: w } }] }); if (word === "LONG" || word === "RETRY") await sleep(3); }
    send({ choices: [{ index: 0, delta: {}, finish_reason: done < steps.length ? "tool_calls" : "stop" }] });
    send({ choices: [], usage: { prompt_tokens: 1000, completion_tokens: 20, total_tokens: 1020 } });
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
export const MODEL = { model: "stand-in", url: "http://127.0.0.1:8000/v1", key_env: "VLLM_API_KEY", effort: "low" };

/** `web`: the folder of the phone's page, served by the host. `more`: into the environment. */
export async function stage(exe, web, more = {}) {
  await new Promise((r) => model.listen(8000, "127.0.0.1", r));
  const EXE = path.resolve(exe), PORT = 20000 + Math.floor(Math.random() * 20000), cache = path.join(os.homedir(), ".cache");
  fs.mkdirSync(cache, { recursive: true });
  const tmp = fs.realpathSync(fs.mkdtempSync(path.join(cache, "tazuna-phone-"))), home = path.join(tmp, "home"), repo = path.join(tmp, "work", "proj"), kept = path.join(home, ".local/share/tazuna/phone");
  for (const d of [home, repo]) fs.mkdirSync(d, { recursive: true });
  const env = { ...Object.fromEntries(Object.entries(process.env).filter(([k]) => !/^(TAZUNA|CLAUDE|ANTHROPIC|OPENAI)/.test(k))), HOME: home, USERPROFILE: home, TAZUNA_PHONE_PORT: String(PORT), VLLM_API_KEY: "x", ...(web ? { TAZUNA_PHONE_WEB: path.resolve(web) } : {}), ...more };
  const git = (...a) => execFileSync("git", ["-c", "user.name=t", "-c", "user.email=t@t", ...a], { cwd: repo, env });
  git("init", "-q", "-b", "main");
  fs.writeFileSync(path.join(repo, "a.txt"), "a\n");
  fs.writeFileSync(path.join(repo, "retry.ts"), "import { sleep } from './sleep'\n\nexport async function retry<T>(\n  run: () => Promise<T>,\n  { tries = 3, wait = 200 } = {}\n): Promise<T> {\n  for (let n = 1; ; n++) {\n    try { return await run() }\n    catch (e) { if (n === tries) throw e }\n    await sleep(wait * 2 ** n)\n  }\n}\n");
  git("add", "-A"); git("commit", "-qm", "first");
  const windows = [];
  /** A window's core, as the desktop runs it. */
  const openWindow = () => {
    const p = spawn(EXE, ["app-server", "--allow-non-git"], { cwd: repo, env, stdio: ["pipe", "pipe", "inherit"] }), w = { p, view: null, blocks: [], phone: null, back: null };
    createInterface({ input: p.stdout }).on("line", (l) => {
      const v = JSON.parse(l);
      if (v.type === "phone") w.phone = v;
      if (v.type === "send_rejected") w.back = v;
      if (v.blocks) { w.blocks = w.blocks.slice(0, v.from ?? 0).concat(v.blocks); w.view = { ...v, blocks: w.blocks }; }
    });
    w.say = (v) => p.stdin.write(`${JSON.stringify(v)}\n`);
    windows.push(w);
    return w;
  };
  // (whatever ends this ends them too: a host would stay for ten minutes with what it started)
  process.on("exit", () => { for (const w of windows) w.p.kill(); try { process.kill(JSON.parse(fs.readFileSync(path.join(kept, "host.json"))).pid); } catch { /* none, or gone */ } });
  const stop = async () => {
    for (const w of windows) if (w.p.exitCode === null) w.p.kill();
    model.close();
    await sleep(300);
    if (wrong.length) console.log("kept:", tmp); else fs.rmSync(tmp, { recursive: true, force: true });
  };
  return { PORT, tmp, home, repo, kept, env, git, openWindow, stop };
}
