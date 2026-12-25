// A conversation open in the terminal, on a phone: /phone there pairs one, both hear the other, and either answers. The real
// binary in a terminal of its own, the phone host, the phone's own client code, a model server that answers from a script:
// for nothing. Prints what failed, exits 1. Half a minute.
//
//     cargo build && node bench/phone_terminal.mjs [target/debug/tazuna]       SHOTS=folder: the panel's looks, as pages
import fs from "node:fs";
import path from "node:path";
import { connectNew } from "../desktop/phone/net.ts";
import { makeMe } from "../desktop/phone/seal.ts";
import { asked, LONG, MODEL, ok, phoneOf, prompts, secretOf, sleep, stage, until as comes, wrong } from "./phone_stage.mjs";

const { PORT, tmp, repo, kept, openTerminal, stop } = await stage(process.argv[2] ?? "target/debug/tazuna", null, { TAZUNA_PHONE_IDLE: "600" });
const ON = ["--provider", MODEL.url, "--key-env", MODEL.key_env, "--model", MODEL.model, "--data", "any", "--price", "0,0,0", "--mode", "ask"];
const shot = async (t, name) => { if (process.env.SHOTS) { fs.mkdirSync(process.env.SHOTS, { recursive: true }); await sleep(150); await t.page(path.join(process.env.SHOTS, `${name}.html`)); } };

// (what comes next stands on what came before: the first that never comes ends it)
const until = async (what, f, ms = 8000) => (await comes(what, f, ms)) || (() => { throw new Error(what); })();

const t = openTerminal(ON);
let t2 = null;
try {
  await until("the terminal is up", () => t.has("Stand In"), 20000);
  await sleep(400);
  ok("nothing runs before /phone", !fs.existsSync(kept));

  // pairing, in the terminal alone
  await t.say("/phone");
  await until("a picture to scan", () => t.has("Scan this with your phone's camera") && t.text.includes("▀▀▀▀"));
  await shot(t, "code");
  t.key("c");
  const link = await until("c copies the link", () => fs.existsSync(path.join(tmp, "clip")) && fs.readFileSync(path.join(tmp, "clip"), "utf8"));
  ok("it is this computer's", link.startsWith(`http://127.0.0.1:${PORT}/#c=`), link);
  t.size(24, 40);
  await until("in a small window the link stands there to open", () => t.has("Open this on your phone") && !t.text.includes("▀▀▀▀"));
  await shot(t, "code-small");
  t.size(24, 80);
  await until("in one of 80 by 24 the picture is whole", () => t.text.split("\n").filter((l) => l.includes("▀▀▀▀")).length >= 17);
  await shot(t, "code-80");
  t.size(40, 100);
  const me = await makeMe();
  let number = null;
  const pairing = connectNew(`ws://127.0.0.1:${PORT}/ws`, me, "Test phone", secretOf({ link }), false, (n) => (number = n));
  await until("the terminal shows the number the phone does", () => number && t.has(number) && t.has("Does Test phone show this number?"));
  await shot(t, "number");
  t.key("x");
  await sleep(200);
  ok("no other key allows it", t.has("Does Test phone show this number?"));
  t.key("y");
  const pc = await pairing, f = phoneOf(pc, me);
  await until("asked once whether it stays reachable", () => t.has("Test phone is connected") && t.has("while tazuna is closed too?"));
  await shot(t, "stays");
  t.key("n");
  await until("it is in the list, connected", () => t.has("Test phone") && t.has("connected reads and writes"));
  await shot(t, "list");
  t.size(24, 40);
  await until("in a small window too", () => t.has("Test phone connected") && t.has("Reachable if closed off"));
  await shot(t, "list-small");
  t.size(40, 100);
  await until("back", () => t.has("connected reads and writes"));
  t.key("\r");
  await until("enter: it only reads", () => t.has("connected only reads"));
  t.key("\r");
  await until("and writes again", () => t.has("connected reads and writes"));
  t.key("d");
  await until("d asks first", () => t.has("Press d again to remove Test phone"));
  t.key("\x1b[A");
  await until("another key keeps it", () => !t.has("Press d again"));
  t.key("\x1b");
  await until("esc closes", () => !t.has("reads and writes"));
  ok("new conversations from the phone start on this one's model", (await until("it is kept", () => JSON.parse(fs.readFileSync(path.join(kept, "phone.json"))).start)).model === MODEL.model);

  // what is said here is there, and the other way round
  await until("the phone is connected", () => f.home);
  ok("a terminal with nothing said is not in its list", f.home.running.length === 0, f.home.running);
  await t.say("Say hello");
  const run = await until("the phone's list has it", () => f.home.running.find((r) => r.said && !r.busy && r.id));
  ok("with its last words", run.said === "Hello from the stand-in." && run.dir === repo, run);
  f.open(run.id, run.dir);
  await until("the phone opens it", () => f.talk?.blocks.at(-1)?.kind === "done");
  ok("as the terminal has it", f.texts().join() === "Hello from the stand-in." && prompts(f).join() === "Say hello" && f.talk.top.mode === "ask" && f.talk.top.model === MODEL.model, f.talk);
  t.key("a draft here");
  await until("a draft stands in the terminal", () => t.has("a draft here"));
  f.bytes = 0;
  ok("a message goes from the phone", (await f.do({ op: "send", text: "LONG one" })) === true);
  await until("the terminal shows it", () => t.has("LONG one"));
  await until("the phone has the answer", () => f.texts().at(-1) === LONG && f.talk.blocks.at(-1).kind === "done");
  await until("and the terminal", () => t.has("word399"));
  ok("the reply comes once, not again with each word", f.bytes < LONG.length * 6, `${f.bytes} bytes for ${LONG.length}`);
  ok("the draft is where it was", t.has("a draft here"));
  t.key("\x1b");
  await until("the draft is cleared", () => !t.has("a draft here"));

  // a question, answered on either side
  await f.do({ op: "send", text: "WRITE it" });
  const q = await until("the question comes to the phone", () => f.talk.top.asking);
  await until("and stands in the terminal", () => t.has("echo new > made.txt"));
  await f.do({ op: "answer", id: "another", allow: true });
  await sleep(300);
  ok("an answer to another question does nothing", f.talk.top.asking?.id === q.id && !fs.existsSync(path.join(repo, "made.txt")));
  await f.do({ op: "answer", id: q.id, allow: true });
  t.key("y"); // pressed for the same question a moment later
  await until("it goes on", () => f.texts().at(-1) === "Made one file." && f.talk.blocks.at(-1).kind === "done");
  ok("and did it", fs.readFileSync(path.join(repo, "made.txt"), "utf8") === "new\n" && !f.talk.top.asking);
  await until("the phone knows what it changed", () => f.talk.top.files?.some((x) => x.path === "made.txt"));
  t.key("\x1b");
  await f.do({ op: "send", text: "WRITE it again" });
  await until("the next question", () => f.talk.top.asking);
  await sleep(1600);
  t.key("y");
  await until("answered in the terminal, it leaves the phone", () => !f.talk.top.asking && f.talk.blocks.at(-1).kind === "done");

  // stopped, tried again, and what it may do
  await f.do({ op: "send", text: "SLOW" });
  await until("the slow one asks", () => f.talk.top.asking);
  await f.do({ op: "answer", id: f.talk.top.asking.id, allow: true });
  await until("it runs", () => !f.talk.top.asking && f.home.running.some((r) => r.busy && r.doing));
  const t0 = Date.now();
  await f.do({ op: "interrupt" });
  await until("stopped", () => f.home.running.every((r) => !r.busy));
  ok("Stop stops", Date.now() - t0 < 4000, `${Date.now() - t0} ms`);
  await f.do({ op: "send", text: "BREAK" });
  await until("it fails", () => f.talk.blocks.at(-1)?.kind === "done" && !f.talk.blocks.at(-1).ok && prompts(f).at(-1) === "BREAK");
  const n = asked.length;
  await f.do({ op: "retry" });
  await until("tried again", () => asked.length > n);
  await until("with no second copy of it", () => f.talk.blocks.at(-1)?.kind === "done" && prompts(f).filter((p) => p === "BREAK").length === 1);
  const not = async (v) => { try { await f.do(v); return "done"; } catch (e) { return e.message; } }, no = "does not let a phone";
  const full = await not({ op: "mode", mode: "full" });
  await sleep(900);
  ok("full access is not given from a phone", full.includes(no) && f.talk.top.mode === "ask" && !t.has("full access"), [full, f.talk.top.mode]);
  await f.do({ op: "mode", mode: "edits" });
  await until("another mode is", () => f.talk.top.mode === "edits");
  const n1 = asked.length, other = await not({ op: "send", type: "tazuna_route", general: true, text: "Say hello as something else" }), quit = await not({ op: "quit" });
  await sleep(500);
  ok("what calls itself something else is not done", other.includes(no) && asked.length === n1 && prompts(f).at(-1) === "BREAK", other);
  ok("a phone does not close a terminal", quit.includes(no) && t.ended === undefined && f.home.running.length === 1, quit);

  // the terminal closes: the phone goes on, and the terminal opened again has it all
  t.key("\x04");
  await until("the terminal is closed", () => t.ended !== undefined);
  await until("the phone's list says so", () => f.home.running.length === 0);
  ok("a message goes all the same", (await f.line.ask({ op: "talk", c: run.id, dir: repo, do: { op: "send", text: "Say hello late" }, once: "late" })) === true);
  await until("and is answered", () => f.home.running.some((r) => !r.busy && r.said === "Hello from the stand-in." && r.last === "Say hello late"), 30000);
  t2 = openTerminal([...ON, "-c"]);
  await until("the terminal has it", () => t2.has("Say hello late"), 20000);
  await until("the phone finds the terminal's", () => f.home.running.length === 2);
  f.open(run.id, repo);
  await until("it opens", () => f.talk && prompts(f).at(-1) === "Say hello late");
  await f.do({ op: "send", text: "LONG and seen here" });
  await until("the terminal answers it, not the one started for the phone", () => f.home.running.some((r) => r.busy && !r.of), 5000);
  await until("and shows it", () => t2.has("LONG and seen here"), 1000);
  await until("to its end", () => t2.has("word399") && f.talk.blocks.at(-1).kind === "done");

  // taken away
  await t2.say("/phone");
  await until("the list again", () => t2.has("connected reads and writes"));
  t2.key("dd");
  await until("it is told", () => /was removed|not connected to this computer any more/.test(f.why ?? "")); // (the second: it was just connecting anew)
  await until("none is left", () => t2.has("Connect a phone") && !t2.has("Test phone"));
  t2.key("\x1b");
  await until("and nothing runs for it", () => !fs.existsSync(path.join(kept, "on")), 5000);
} catch (e) { if (!wrong.length) ok(`it ended early: ${e.stack}`, false); }
if (wrong.length) for (const x of [t, t2]) if (x) console.log(x.text);
await stop();
console.log(wrong.length ? `${wrong.length} wrong` : "all right");
process.exit(wrong.length ? 1 : 0);
