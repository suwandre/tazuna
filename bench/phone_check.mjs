// The phone end to end, for nothing: a home folder of its own, a model server that answers from a script, the real binary
// (a window's app-server and the phone host), and the phone's own client code (desktop/phone). Prints what failed, exits 1.
//
//     cargo build && node bench/phone_check.mjs [target/debug/tazuna]
import { spawn, execFileSync } from "node:child_process";
import { createServer } from "node:http";
import { createInterface } from "node:readline";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { Line, connectNew } from "../desktop/phone/net.ts";
import { makeMe, unb64 } from "../desktop/phone/seal.ts";
import { apply } from "../desktop/phone/state.ts";

const EXE = path.resolve(process.argv[2] ?? "target/debug/tazuna"), wrong = [], sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const ok = (what, right, more = "") => { console.log(`${right ? "ok    " : "WRONG "}${what}${right ? "" : `   ${typeof more === "string" ? more : JSON.stringify(more)}`}`); if (!right) wrong.push(what); };
/** Waits until `f` gives something. */
async function until(what, f, ms = 15000) {
  for (const end = Date.now() + ms; Date.now() < end; await sleep(20)) { const v = f(); if (v) return v; }
  ok(what, false, "never came");
  return null;
}

const asked = [], LONG = Array.from({ length: 400 }, (_, i) => `word${i}`).join(" ");
const model = createServer((req, res) => {
  if (req.method === "GET") { res.setHeader("content-type", "application/json"); return res.end(JSON.stringify({ object: "list", data: [{ id: "stand-in", object: "model", owned_by: "vllm", max_model_len: 200000 }] })); }
  let b = "";
  req.on("data", (d) => (b += d));
  req.on("end", async () => {
    const m = JSON.parse(b).messages, text = (x) => (typeof x.content === "string" ? x.content : (x.content ?? []).map((p) => p.text ?? "").join(" "));
    asked.push(m);
    const last = m.findLastIndex((x) => x.role === "user"), want = text(m[last]), done = m.slice(last).filter((x) => x.role === "tool").length;
    const steps = want.includes("WRITE") ? [{ command: "echo new > made.txt" }] : want.includes("SLOW") ? [{ command: "sleep 60" }] : [];
    const say = want.includes("LONG") ? LONG : want.includes("WRITE") ? "Made one file." : "Hello from the stand-in.";
    res.writeHead(200, { "content-type": "text/event-stream", connection: "close" });
    const send = (v) => res.write(`data: ${JSON.stringify(v)}\n\n`);
    if (done < steps.length) send({ choices: [{ index: 0, delta: { role: "assistant", tool_calls: [{ index: 0, id: `c${asked.length}`, type: "function", function: { name: "bash", arguments: JSON.stringify(steps[done]) } }] } }] });
    else for (const w of say.match(/\S+\s*/g)) { send({ choices: [{ index: 0, delta: { content: w } }] }); if (want.includes("LONG")) await sleep(3); }
    send({ choices: [{ index: 0, delta: {}, finish_reason: done < steps.length ? "tool_calls" : "stop" }] });
    send({ choices: [], usage: { prompt_tokens: 1000, completion_tokens: 20, total_tokens: 1020 } });
    res.end("data: [DONE]\n\n");
  });
});
await new Promise((r) => model.listen(8000, "127.0.0.1", r));
const PORT = 20000 + Math.floor(Math.random() * 20000), MODEL = { model: "stand-in", url: "http://127.0.0.1:8000/v1", key_env: "VLLM_API_KEY", effort: "low" };

const cache = path.join(os.homedir(), ".cache");
fs.mkdirSync(cache, { recursive: true });
const tmp = fs.realpathSync(fs.mkdtempSync(path.join(cache, "tazuna-phone-"))), home = path.join(tmp, "home"), repo = path.join(tmp, "work", "proj"), kept = path.join(home, ".local/share/tazuna/phone");
for (const d of [home, repo]) fs.mkdirSync(d, { recursive: true });
const env = { ...Object.fromEntries(Object.entries(process.env).filter(([k]) => !/^(TAZUNA|CLAUDE|ANTHROPIC|OPENAI)/.test(k))), HOME: home, USERPROFILE: home, TAZUNA_PHONE_PORT: String(PORT), VLLM_API_KEY: "x" };
const git = (...a) => execFileSync("git", ["-c", "user.name=t", "-c", "user.email=t@t", ...a], { cwd: repo, env });
git("init", "-q", "-b", "main"); fs.writeFileSync(path.join(repo, "a.txt"), "a\n"); git("add", "-A"); git("commit", "-qm", "first");

/** A window's core, as the desktop runs it. */
function openWindow() {
  const p = spawn(EXE, ["app-server", "--allow-non-git"], { cwd: repo, env, stdio: ["pipe", "pipe", "inherit"] }), w = { p, view: null, blocks: [], phone: null, back: null };
  createInterface({ input: p.stdout }).on("line", (l) => {
    const v = JSON.parse(l);
    if (v.type === "phone") w.phone = v;
    if (v.type === "send_rejected") w.back = v;
    if (v.blocks) { w.blocks = w.blocks.slice(0, v.from ?? 0).concat(v.blocks); w.view = { ...v, blocks: w.blocks }; }
  });
  w.say = (v) => p.stdin.write(`${JSON.stringify(v)}\n`);
  return w;
}
/** A phone: its line, what it shows, and how many bytes came for it. */
function phoneOf(pc, me) {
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

const prompts = (f) => f.talk.blocks.filter((b) => b.kind === "prompt").map((b) => b.text);

const w = openWindow();
try {
  await until("the window is up", () => w.view);
  w.say({ op: "phone", do: "look", req: 1 });
  const off = await until("the window hears how it stands", () => w.phone);
  ok("nothing runs before a phone is set up", off?.on === false && !fs.existsSync(kept), off);

  // pairing
  w.say({ op: "phone", do: "pair", req: 2 });
  const shown = (await until("a code is shown", () => w.phone?.code && w.phone))?.code;
  ok("the code is short and the link's secret is long", /^[A-Z2-9]{8}$/.test(shown.code) && unb64(shown.secret).length === 16, shown);
  const me = await makeMe(), url = `ws://127.0.0.1:${PORT}/ws`;
  let number = null;
  const pairing = connectNew(url, me, "Test phone", unb64(shown.secret), false, (n) => (number = n));
  const asks = (await until("the computer asks", () => w.phone?.asks && w.phone))?.asks;
  await until("the phone shows a number", () => number);
  ok("both screens show one number", asks.number === number && /^\d{3} \d{3}$/.test(number), [asks, number]);
  ok("a code is good once", w.phone.code === null, w.phone);
  w.say({ op: "phone", do: "allow", phone: asks.id, yes: true, req: 3 });
  const pc = await pairing;
  ok("it is paired", pc.dev && pc.host.length === 65, pc);
  const mode = process.platform === "win32" ? 0o600 : fs.statSync(path.join(kept, "phone.json")).mode & 0o777;
  ok("the keys are for this user only", mode === 0o600, mode.toString(8));

  // wrong ones
  const said = async (p) => { try { await p; return "came in"; } catch (e) { return e.message; } };
  ok("no code, no pairing", (await said(connectNew(url, me, "x", new Uint8Array(16), false, () => {}))).includes("No code is shown"));
  w.say({ op: "phone", do: "pair", req: 4 });
  await until("a new code", () => w.phone?.code);
  const typed = w.phone.code.code;
  ok("a wrong code is refused", (await said(connectNew(url, me, "x", new TextEncoder().encode("WRONGONE"), true, () => {}))) !== "came in");
  await until("and ends the code", () => w.phone?.code === null, 3000);
  ok("the right one after it too", (await said(connectNew(url, me, "x", new TextEncoder().encode(typed), true, () => {}))).includes("No code is shown"));
  const stranger = phoneOf({ ...pc }, await makeMe());
  await sleep(400);
  ok("another phone with this one's name does not come in", !stranger.states.includes("on") && !stranger.home, stranger.states);
  stranger.line.close();
  const other = phoneOf({ ...pc, host: (await makeMe()).pub }, me);
  await sleep(300);
  ok("a phone does not talk to another computer", !other.states.includes("on") && !other.home, other.states);
  other.line.close();

  // a conversation of the window's, live
  const f = phoneOf(pc, me);
  await until("the phone is connected", () => f.home);
  ok("nothing was yet", f.home.list.length === 0, f.home);
  w.say({ op: "model", ...MODEL });
  w.say({ op: "mode", mode: "ask" });
  w.say({ op: "send", text: "Say hello" });
  await until("the window has its answer", () => w.blocks.some((b) => b.kind === "done"));
  const run = await until("the phone's list has it", () => f.home.running.find((r) => r.said && !r.busy && r.id));
  ok("with its last words", run.said === "Hello from the stand-in." && run.title && run.dir === repo, run);
  f.open(run.id, run.dir);
  await until("the phone opens it", () => f.talk);
  ok("as the window has it", f.texts().join() === "Hello from the stand-in." && prompts(f).join() === "Say hello", f.talk?.blocks);

  // sent from the phone, streamed
  f.bytes = 0;
  ok("a message goes", (await f.do({ op: "send", text: "LONG one" })) === true);
  await until("the long answer", () => f.texts().at(-1) === LONG && !f.talk.blocks.some((b) => b.live));
  await until("it ended", () => f.talk.blocks.at(-1)?.kind === "done");
  await until("the window has it too", () => w.blocks.at(-1)?.kind === "done" && w.blocks.some((b) => b.text === "LONG one"));
  ok("the reply comes once, not again with each word", f.bytes < LONG.length * 6, `${f.bytes} bytes for ${LONG.length}`);
  if (process.env.BYTES) console.log("      since it was opened:", f.kinds, "the long answer:", f.bytes);

  // a question
  await f.do({ op: "send", text: "WRITE it" });
  const q = await until("the question comes", () => f.talk.top.asking);
  ok("with its command", q.what.includes("echo new > made.txt") && q.id, q);
  ok("the list says that it asks", (await until("in the list", () => f.home.running.find((r) => r.asking)))?.asking.id === q.id);
  await f.do({ op: "answer", id: "another", allow: true });
  await sleep(300);
  ok("an answer to another question does nothing", f.talk.top.asking?.id === q.id && !fs.existsSync(path.join(repo, "made.txt")));
  await f.do({ op: "answer", id: q.id, allow: true });
  await until("it goes on", () => f.texts().at(-1) === "Made one file." && f.talk.blocks.at(-1).kind === "done");
  ok("and did it", fs.existsSync(path.join(repo, "made.txt")) && !f.talk.top.asking);
  const at = f.talk.blocks.findIndex((b) => b.kind === "tool"), step = await f.line.ask({ op: "step", c: f.c, i: f.talk.base + at });
  ok("a step comes whole when it is asked for", step.kind === "tool" && "result" in step && !("result" in f.talk.blocks[at]), step);
  const ch = await f.line.ask({ op: "changes", c: f.c });
  ok("the changes", JSON.stringify(ch).includes("made.txt"), ch);
  const spent = await f.line.ask({ op: "usage" });
  ok("the usage", spent.day.in > 0 && spent.month.out >= spent.day.out, spent);

  // not the phone's to do
  await f.do({ op: "mode", mode: "full" });
  await f.do({ op: "trust" });
  await sleep(300);
  ok("full access is not given from a phone", w.view.mode === "ask", w.view.mode);

  // stopped
  await f.do({ op: "send", text: "SLOW" });
  await until("the slow one asks", () => f.talk.top.asking);
  await f.do({ op: "answer", id: f.talk.top.asking.id, allow: true });
  await until("it runs", () => !f.talk.top.asking && f.home.running.some((r) => r.busy && r.doing));
  const t0 = Date.now();
  await f.do({ op: "interrupt" });
  await until("stopped", () => f.home.running.every((r) => !r.busy));
  ok("Stop stops", Date.now() - t0 < 4000, `${Date.now() - t0} ms`);

  // the network drops, and comes back
  f.line.ws.close();
  await until("it says so", () => f.states.at(-1) !== "on");
  f.talk = null;
  await until("and comes back by itself", () => f.states.at(-1) === "on" && f.talk?.blocks.length);
  ok("with the conversation", f.texts().includes("Made one file."));

  // a new one from the phone, with no window
  const a = await f.line.ask({ op: "start", dir: repo, text: "Say hello from my phone", model: MODEL });
  f.open(a.c, repo);
  await until("a new conversation answers", () => f.texts().at(-1) === "Hello from the stand-in." && f.talk.blocks.at(-1).kind === "done", 30000);
  ok("in that folder", f.talk.top.cwd === repo && prompts(f).join() === "Say hello from my phone", f.talk.blocks);
  ok("but not in a folder tazuna never saw", (await said(f.line.ask({ op: "start", dir: "/etc", text: "x" }))).includes("has not worked in that folder"));

  // one that is closed on the computer is opened again
  w.say({ op: "quit" });
  await until("the window is gone", () => w.p.exitCode !== null);
  f.line.send({ op: "home" });
  const row = await until("the closed one is in the list", () => f.home.running.length === 1 && f.home.list.find((r) => r.id === run.id));
  f.open(row.id, row.dir);
  await until("it opens", () => f.texts().includes("Made one file."), 30000);
  await f.do({ op: "send", text: "Say hello again" });
  await until("and goes on", () => f.texts().at(-1) === "Hello from the stand-in." && f.talk.blocks.at(-1).kind === "done" && f.talk.blocks.some((b) => b.text === "Say hello again"), 30000);
  ok("with what was said before in the model's context", JSON.stringify(asked.at(-1)).includes("WRITE it"));
  const found = await f.line.ask({ op: "search", q: "from my phone" });
  ok("the search finds the other", JSON.stringify(found).includes("from my phone"), found);

  // only reading, and taken away
  const w2 = openWindow();
  await until("a window again", () => w2.view);
  w2.say({ op: "phone", do: "may", phone: pc.dev, may: "read", req: 1 });
  await until("may read", () => w2.phone?.phones?.[0]?.may === "read");
  ok("one that may only read does not write", (await said(f.do({ op: "send", text: "x" }))).includes("only read"));
  w2.say({ op: "phone", do: "remove", phone: pc.dev, req: 2 });
  await until("it is told", () => f.why?.includes("was removed"));
  await until("nothing is left on", () => !fs.existsSync(path.join(kept, "on")), 5000);
  const back = phoneOf(pc, me);
  await sleep(600);
  ok("and does not come in again", !back.home, back.states);
  back.line.close();
  f.line.close();
  w2.say({ op: "quit" });
  await until("the window ends", () => w2.p.exitCode !== null);
} catch (e) {
  ok("the check runs through", false, e.stack);
} finally {
  if (w.p.exitCode === null) w.p.kill();
  model.close();
  const pids = execFileSync("ps", ["-axo", "pid=,command="]).toString().split("\n").filter((l) => l.includes(EXE) && /phone host|app-server/.test(l));
  await sleep(300);
  if (wrong.length) console.log("kept:", tmp, pids.join("\n")); else fs.rmSync(tmp, { recursive: true, force: true });
}
console.log(wrong.length ? `${wrong.length} wrong` : "all right");
process.exit(wrong.length ? 1 : 0);
