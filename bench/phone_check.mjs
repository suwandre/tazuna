// The phone end to end, for nothing: a home folder of its own, a model server that answers from a script, the real binary
// (a window's app-server and the phone host), and the phone's own client code (desktop/phone). Prints what failed, exits 1.
//
//     cargo build && node bench/phone_check.mjs [target/debug/tazuna]
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { connectNew } from "../desktop/phone/net.ts";
import { makeMe } from "../desktop/phone/seal.ts";
import { asked, LONG, MODEL, ok, phoneOf, prompts, pushService, secretOf, sleep, stage, until, wrong } from "./phone_stage.mjs";

// (nobody at this computer for ten minutes, as far as the host can tell)
const { PORT, repo, kept, openWindow, stop } = await stage(process.argv[2] ?? "target/debug/tazuna", null, { TAZUNA_PHONE_IDLE: "600" }), push = await pushService();
// (a folder as tazuna tells it: on Windows with forward slashes, as Git's tools do)
const plain = (p) => (process.platform === "win32" ? p.replaceAll("\\", "/") : p);

const w = openWindow();
try {
  await until("the window is up", () => w.view);
  w.say({ op: "phone", do: "look", req: 1 });
  const off = await until("the window hears how it stands", () => w.phone);
  ok("nothing runs before a phone is set up", off?.on === false && !fs.existsSync(kept), off);

  // pairing
  w.say({ op: "phone", do: "pair", req: 2 });
  const shown = (await until("a code is shown", () => w.phone?.code && w.phone))?.code;
  ok("the code is short and the link's secret is long", /^[A-Z2-9]{8}$/.test(shown.code) && secretOf(shown).length === 16 && shown.qr.length > 20, shown);
  const me = await makeMe(), url = `ws://127.0.0.1:${PORT}/ws`;
  let number = null;
  const pairing = connectNew(url, me, "Test phone", secretOf(shown), false, (n) => (number = n));
  const asks = (await until("the computer asks", () => w.phone?.asks && w.phone))?.asks;
  await until("the phone shows a number", () => number);
  ok("both screens show one number", asks.number === number && /^\d{3} \d{3}$/.test(number), [asks, number]);
  ok("a code is good once", w.phone.code === null, w.phone);
  w.say({ op: "phone", do: "allow", phone: asks.id, yes: true, req: 3 });
  const pc = await pairing;
  ok("it is paired", pc.dev && pc.host.length === 65, pc);
  // (one that says nothing: let go after 20 seconds, and not before)
  const quiet = { at: Date.now(), s: new WebSocket(url) };
  quiet.s.onclose = () => (quiet.for = Date.now() - quiet.at);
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
  ok("with its last words", run.said === "Hello from the stand-in." && run.title && run.dir === plain(repo), run);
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

  // the answer to it lost on the way: sent again under its name, it is not done twice
  const n0 = asked.length, twice = { op: "talk", c: f.c, dir: repo, do: { op: "send", text: "Say it once" }, once: "a-name" };
  ok("sent twice under one name", (await f.line.ask(twice)) === true && (await f.line.ask(twice)) === true);
  await until("answered", () => f.talk.blocks.filter((b) => b.kind === "done").length === 3);
  await sleep(200);
  ok("it is done once", asked.length === n0 + 1 && prompts(f).filter((p) => p === "Say it once").length === 1, [prompts(f), asked.slice(n0).map((m) => JSON.stringify(m.at(-1)).slice(0, 160))]);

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
  const not = [];
  for (const v of [{ op: "mode", mode: "full" }, { op: "trust" }, { op: "resume", id: run.id }, { type: "phone", op: "send", text: "x" }]) not.push(await said(f.do(v)));
  await sleep(300);
  ok("full access is not given from a phone", not.every((x) => x.includes("does not let a phone")) && w.view.mode === "ask", [not, w.view.mode]);

  // stopped
  await f.do({ op: "send", text: "SLOW" });
  await until("the slow one asks", () => f.talk.top.asking);
  await f.do({ op: "answer", id: f.talk.top.asking.id, allow: true });
  await until("it runs", () => !f.talk.top.asking && f.home.running.some((r) => r.busy && r.doing));
  const t0 = Date.now();
  await f.do({ op: "interrupt" });
  await until("stopped", () => f.home.running.every((r) => !r.busy));
  ok("Stop stops", Date.now() - t0 < 4000, `${Date.now() - t0} ms`);

  // told while nobody looks
  const saved = () => JSON.parse(fs.readFileSync(path.join(kept, "phone.json"))).phones.find((p) => p.id === pc.dev);
  const tell = (to, want = { asks: true, done: true, low: true }) => f.line.ask({ op: "push", push: to, want });
  ok("only a browser's own service is written to", (await said(tell({ ...push.to, endpoint: "https://example.com/x" }))).includes("does not know") && (await said(tell({ ...push.to, endpoint: "https://push.apple.com.example.com/x" }))).includes("does not know") && !saved().push);
  await tell(push.to);
  ok("how it is told is kept", saved().push.endpoint === push.to.endpoint && saved().want.done === true, saved());
  // (its beat, every 20 seconds, would say that it saw the question: none falls between the question and the phone put away)
  clearInterval(f.line.beat);
  await f.do({ op: "send", text: "WRITE it again" });
  await until("it asks", () => f.talk.top.asking);
  await sleep(2500);
  ok("a phone that looks is told nothing", push.got.length === 0, push.got);
  f.line.send({ op: "seen", on: false });
  const n1 = await until("put away, it hears of the question", () => push.got[0], 5000), h1 = push.heads[0];
  ok("which one, and where", n1.k === "ask" && n1.tool === "bash" && n1.what.includes("echo new > made.txt") && n1.c === run.id && n1.d === plain(repo) && n1.p === pc.dev && n1.n === 1 && !!n1.t, n1);
  ok("signed and sealed as the services want it", h1.signed && h1["content-encoding"] === "aes128gcm" && h1.urgency === "high" && Number(h1.ttl) > 3600 && /^[\w-]{22}$/.test(h1.topic) && (h1.size - 86 - 16) % 512 === 0, h1);
  await sleep(1500);
  ok("once", push.got.length === 1, push.got.length);
  w.say({ op: "answer", id: w.view.asking.id, allow: true });
  const n2 = await until("and that what it asked for is done", () => push.got[1], 6000);
  ok("with its last words", n2.k === "done" && n2.b === "Made one file." && n2.ok === true && n2.c === run.id && n2.n === 0, n2);
  w.say({ op: "send", text: "Say hello to the window" });
  await until("the window's own is done", () => w.blocks.at(-1)?.kind === "done" && w.blocks.some((b) => b.text === "Say hello to the window"));
  await sleep(1800);
  ok("what the window asked for, and got at once, is no news", push.got.length === 2, push.got.slice(2));
  push.says = 410;
  // (put away before it is answered: an answer it saw come is no news)
  await f.do({ op: "send", text: "Say hello, nobody looks" });
  await until("an address that is gone is forgotten", () => saved().push === null, 6000);
  f.line.send({ op: "seen", on: true });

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
  ok("in the mode it was left in", f.talk.top.mode === "ask", f.talk.top.mode);
  await f.do({ op: "send", text: "Say hello again" });
  await until("and goes on", () => f.texts().at(-1) === "Hello from the stand-in." && f.talk.blocks.at(-1).kind === "done" && f.talk.blocks.some((b) => b.text === "Say hello again"), 30000);
  ok("with what was said before in the model's context", JSON.stringify(asked.at(-1)).includes("WRITE it"));
  // a message for one that is not open: written while the computer was away
  ok("a phone closes nothing", (await said(f.do({ op: "quit" }))).includes("does not let a phone") && f.home.running.some((r) => r.ids.includes(run.id)));
  const host = JSON.parse(fs.readFileSync(path.join(kept, "host.json"))).pid; // (what it started for the phone, ended)
  const its = process.platform === "win32" ? execFileSync("powershell", ["-NoProfile", "-Command", `(Get-CimInstance Win32_Process -Filter "ParentProcessId=${host}").ProcessId`]) : execFileSync("pgrep", ["-P", `${host}`]);
  for (const pid of `${its}`.split(/\s+/).filter(Boolean)) try { process.kill(+pid); } catch { /* it went by itself */ }
  await until("it is closed again", () => !f.home.running.some((r) => r.ids.includes(run.id)));
  ok("it is taken", (await f.line.ask({ op: "talk", c: run.id, dir: repo, do: { op: "send", text: "Say hello late" }, once: "late" })) === true);
  f.open(run.id, repo);
  await until("and answered", () => f.talk && prompts(f).at(-1) === "Say hello late" && f.talk.blocks.at(-1).kind === "done" && f.texts().at(-1) === "Hello from the stand-in.", 30000);
  const found = await f.line.ask({ op: "search", q: "from my phone" });
  ok("the search finds the other", JSON.stringify(found).includes("from my phone"), found);

  await until("a connection that says nothing is let go", () => quiet.for, 22000);
  ok("but not at once", quiet.for > 18000, `${quiet.for} ms`);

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
  push.stop();
  await stop();
}
console.log(wrong.length ? `${wrong.length} wrong` : "all right");
process.exit(wrong.length ? 1 : 0);
