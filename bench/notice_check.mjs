// That nothing goes to Firecrawl before the user was told, end to end: a home folder of its own, a model server that answers
// from a script, the real binary, and two real pages that turn tazuna away. Needs the internet, takes about three of
// Firecrawl's credits (its free ones, without a key). Prints what failed, exits 1.
//
//     cargo build && node bench/notice_check.mjs [target/debug/tazuna]
import { spawn } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { asked, MODEL, ok, PLAY, sleep, stage, until as within, wrong } from "./phone_stage.mjs";

const { tmp, home, repo, env, openWindow, openTerminal, stop } = await stage(process.argv[2] ?? "target/debug/tazuna", null, { TAZUNA_NO_UPDATE_CHECK: "1" });
const file = path.join(home, ".config/tazuna/firecrawl"), said = () => { try { return fs.readFileSync(file, "utf8").trim(); } catch { return null; } };
const ZOD = "https://www.npmjs.com/package/zod", LODASH = "https://www.npmjs.com/package/lodash";
Object.assign(PLAY, { ZOD: [[["fetch", { url: ZOD }]], "Looked at zod."], LODASH: [[["fetch", { url: LODASH }]], "Looked at lodash."] });
/** (what never comes ends the check: all after it stands on it) */
const until = async (what, f, ms) => { const v = await within(what, f, ms); if (!v) throw new Error(`no use going on: ${what}`); return v; };
/** What the model read from its last call. */
const read = () => { const c = asked.at(-1).findLast((m) => m.role === "tool")?.content; return typeof c === "string" ? c : (c ?? []).map((p) => p.text ?? "").join(" "); };
const ON = ["--provider", MODEL.url, "--key-env", MODEL.key_env, "--model", MODEL.model, "--data", "any", "--price", "0,0,0"];
const talk = async (mode) => { const w = openWindow(); await until("the window is up", () => w.view); w.say({ op: "model", ...MODEL }); w.say({ op: "mode", mode }); await until("the model is set", () => w.view.model === MODEL.model); return w; };
const texts = (w) => JSON.stringify(w.blocks), done = (w, t) => until(`"${t}" is said`, () => texts(w).includes(t) && !w.view.asking, 60000);

try {
  // a no, in a mode that asks
  const w = await talk("ask");
  w.say({ op: "send", text: "ZOD please" });
  const may = await until("this mode asks for the page itself", () => w.view.asking, 20000);
  ok("which is no notice yet", may.tool === "fetch" && !may.notice, may);
  w.say({ op: "answer", id: may.id, allow: true });
  const q = await until("then comes the notice", () => w.view.asking?.id !== may.id && w.view.asking, 45000);
  ok("it is the notice, with the page's address", q.notice?.yes === "OK" && q.notice.no === "Turn off" && q.what === ZOD && /Firecrawl/.test(q.notice.title), q);
  await sleep(1500);
  ok("it waits: nothing is kept, and the model has no answer yet", said() === null && !asked.some((m) => m.some((x) => x.role === "tool")), [said(), asked.length]);
  w.say({ op: "answer", id: q.id, allow: false });
  await done(w, "Looked at zod.");
  ok("Turn off is kept", said() === "off", said());
  ok("the page stays unread, and the model hears why", !/through Firecrawl/.test(read()) && /HTTP 403/.test(read()), read().slice(0, 300));
  ok("the chat says how to bring it back", texts(w).includes("/firecrawl on brings it back"), texts(w).slice(-600));
  w.say({ op: "mode", mode: "full" }); w.say({ op: "send", text: "LODASH please" }); await done(w, "Looked at lodash.");
  ok("off: no question, nothing sent", !/through Firecrawl/.test(read()) && said() === "off", read().slice(0, 300));

  // nobody there to be told: a run without a window
  fs.rmSync(file);
  const task = path.join(tmp, "task.txt"); fs.writeFileSync(task, "ZOD please");
  const run = spawn(path.resolve(process.argv[2] ?? "target/debug/tazuna"), ["--run", task, ...ON], { cwd: repo, env, stdio: ["ignore", "pipe", "inherit"] }); let out = "";
  run.stdout.on("data", (d) => (out += d));
  await until("the run without a window ends", () => run.exitCode !== null, 60000);
  ok("a run without a window sends nothing and keeps nothing", out.includes('"subtype":"success"') && said() === null && /has not said yes/.test(read()) && !/through Firecrawl/.test(read()), [said(), read().slice(0, 300), out.slice(0, 300)]);

  // a yes in the terminal, by its key; full mode asks for nothing else
  const t = openTerminal([...ON, "--mode", "full", "--theme", "dark"], 40, 100);
  await until("the terminal is up", () => t.has("Stand In"), 20000);
  await t.say("ZOD please");
  await until("the terminal shows the notice", () => t.has("so Firecrawl will") && t.has("turn off"), 45000);
  ok("with its address and its words, and no \"always\"", t.has(ZOD) && t.has("never your code or conversation") && !/always/i.test(t.flat().split("so Firecrawl will")[1] ?? "always"), t.flat().slice(-700));
  if (process.env.SHOTS) { fs.mkdirSync(process.env.SHOTS, { recursive: true }); fs.writeFileSync(path.join(process.env.SHOTS, "notice-terminal.txt"), t.text); }
  ok("full mode waits too", said() === null, said());
  await sleep(900); t.key("y");
  await until("the page is read", () => t.has("Looked at zod."), 60000);
  ok("OK is kept", said() === "on", said());
  ok("the model reads the page through Firecrawl", /through Firecrawl/.test(read()) && /schema|validation/i.test(read()), read().slice(0, 300));
  ok("the chat says how to end it", t.has("/firecrawl off ends it"), t.flat().slice(-700));

  // told once: another window, another page
  const w2 = await talk("full"); let again = false; const seen = setInterval(() => (again ||= !!w2.view.asking), 20);
  w2.say({ op: "send", text: "LODASH please" }); await done(w2, "Looked at lodash."); clearInterval(seen);
  ok("a second page asks nothing and is read", !again && /through Firecrawl/.test(read()), [again, read().slice(0, 300)]);
} catch (e) { ok("the check ran to its end", false, String(e)); } finally { await stop(); }
console.log(wrong.length ? `${wrong.length} wrong` : "all right"); process.exit(wrong.length ? 1 : 0);
