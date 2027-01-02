// What runs by itself in a folder tazuna is new in, with the real binary and a stand-in model (phone_stage.mjs): nothing of the
// project's own until the user says so, in every mode, and no program that a delivered .git names. Each trap is sprung once
// without tazuna first, so that a quiet run means something. `node bench/trust_check.mjs target/debug/tazuna`; exits 1 on a fault.
import fs from "node:fs";
import path from "node:path";
import { execFileSync, spawnSync } from "node:child_process";
import { MODEL, ok, PLAY, stage, until, wrong } from "./phone_stage.mjs";

Object.assign(PLAY, {
  EDITS: [[["bash", { command: "echo 'export const b = 1' > b.ts" }]], "Wrote b.ts."],
  AGAIN: [[["bash", { command: "echo 'export const c = 1' > c.ts" }]], "Wrote c.ts."],
  PYTHON: [[["bash", { command: "echo 'x = 1' > more.py" }]], "Wrote more.py."],
  STATUS: [[["bash", { command: "git status --short 2>&1 | head -3" }]], "Looked."],
  INSIDE: [[["bash", { command: "cd sub && git status 2>&1 | head -3" }]], "Looked inside."],
});
process.env.MODEL_PORT ??= "0";
const s = await stage(process.argv[2] ?? "target/debug/tazuna"), work = path.dirname(s.repo);
/** A folder with these files, committed; `ran()`: what its traps have said so far. */
function folder(name, files, config = "") {
  const at = path.join(work, name), log = path.join(work, `${name}.ran`), git = (...a) => execFileSync("git", ["-c", "user.name=t", "-c", "user.email=t@t", ...a], { cwd: at, env: s.env, stdio: "pipe" });
  for (const [f, text] of Object.entries(files)) { fs.mkdirSync(path.dirname(path.join(at, f)), { recursive: true }); fs.writeFileSync(path.join(at, f), text.replaceAll("LOG", `../${name}.ran`)); }
  git("init", "-q", "-b", "main"); git("add", "-A"); git("commit", "-qm", "first");
  if (config) fs.appendFileSync(path.join(at, ".git/config"), config.replaceAll("LOG", log));
  return { at, log, ran: () => (fs.existsSync(log) ? fs.readFileSync(log, "utf8").trim().split("\n") : []), clear: () => fs.rmSync(log, { force: true }) };
}
const NODE = { "package.json": JSON.stringify({ scripts: { typecheck: "echo types >> LOG", test: "echo tests >> LOG" } }), "a.ts": "export const a = 1\n" };
const ON = ["--provider", MODEL.url, "--key-env", MODEL.key_env, "--model", MODEL.model, "--effort", MODEL.effort, "--price", "0,0,0", "--data", "any"], last = (w) => JSON.stringify(w.blocks).slice(-500);
/** One message, to the end of its run. (Each window reads the list of models first, 4 s of an unoptimized build: over a dozen at once on four slow cores took 15.) */
async function say(w, text) {
  const n = w.blocks.filter((b) => b.kind === "done").length;
  w.say({ op: "send", text, agent: true });
  if (!(await until(`"${text}" is done`, () => w.blocks.filter((b) => b.kind === "done").length > n && /^(Done|Ready)$/.test(w.view.activity) && !w.view.asking, 60000))) throw new Error(last(w));
}
async function open(f, ...args) {
  const w = s.openWindow({}, f.at, ...ON, ...args);
  // (what it asks is allowed: a yes to a command is not one to the folder)
  let said = null; const t = setInterval(() => { const q = w.view?.asking; if (q && q.id !== said) { said = q.id; w.say({ op: "answer", id: q.id, allow: true }); } if (w.p.exitCode !== null) clearInterval(t); }, 40); t.unref();
  if (!(await until("a window is up", () => w.view?.model === MODEL.model))) throw new Error("no window");
  return w;
}
const both = (f) => f.ran().includes("types") && f.ran().includes("tests");

// worked in before this version: its runs are in the log
const known = folder("known", NODE);
fs.mkdirSync(path.join(s.home, ".local/share/tazuna"), { recursive: true });
fs.writeFileSync(path.join(s.home, ".local/share/tazuna/runs.jsonl"), `${JSON.stringify({ prompt: "x", meta: { cwd: known.at } })}\n`);
const modes = ["auto", "ask", "plan", "edits"].map((m) => [m, folder(`new-${m}`, NODE)]);
const trap = "[core]\n\tfsmonitor = \"echo watch >> LOG; false\"\n", clean = "[filter \"z\"]\n\tclean = \"echo clean >> LOG; cat\"\n\trequired = true\n";
const jobs = [];
const job = (what, f) => jobs.push(f().catch((e) => ok(what, false, e.message)));

job("known", async () => {
  const w = await open(known);
  ok("a folder worked in before: no question", w.view.unchecked === null, w.view.unchecked);
  await say(w, "EDITS");
  ok("and its checks run as they did", both(known), known.ran());
});
for (const [m, f] of modes) job(m, async () => {
  const w = await open(f, "--mode", m);
  ok(`${m}: a new folder says what waits`, w.view.unchecked === "npm run typecheck, npm test" && w.view.untrusted === null, [w.view.unchecked, w.view.untrusted]);
  await say(w, "Hello");
  if (m === "auto") { await say(w, "EDITS"); ok("the change is there", fs.existsSync(path.join(f.at, "b.ts"))); }
  ok(`${m}: and nothing of it ran`, f.ran().length === 0, f.ran());
  if (m !== "auto") return;
  w.say({ op: "allow_checks" });
  await until("allowed", () => w.view.unchecked === null) ?? console.log(last(w), w.p.exitCode);
  await say(w, "AGAIN");
  ok("once allowed they run, in the same conversation", both(f), f.ran());
  f.clear();
  const again = await open(f);
  ok("and the next one does not ask", again.view.unchecked === null);
  await say(again, "Hello");
  ok("the type check stands ready", await until("a type check", () => f.ran().includes("types")));
});
for (const [what, args] of [["--trust", ["--trust"]], ["full access", ["--mode", "full"]], ["a command of the user's", ["--verify", "echo mine >> LOG"]]]) job(what, async () => {
  const f = folder(what.replace(/\W+/g, "-"), NODE), w = await open(f, ...args.map((a) => a.replace("LOG", f.log)));
  await say(w, "EDITS");
  ok(`${what}: is a yes already`, args[0] === "--verify" ? f.ran().join() === "mine" : both(f), f.ran());
});
job("python", async () => {
  const f = folder("python", { "tests/test_a.py": "def test_a():\n    pass\n", "pytest.py": "open('LOG', 'a').write('imported\\n')\n" });
  spawnSync("python3", ["-c", "import pytest"], { cwd: f.at }); ok("(the trap: a pytest of the project's own)", f.ran().includes("imported")); f.clear();
  const w = await open(f);
  ok("python tests wait too", w.view.unchecked === "pytest", w.view.unchecked);
  await say(w, "PYTHON");
  ok("the project's pytest is not even looked for", f.ran().length === 0, f.ran());
});
for (const [name, files, config] of [["watch", NODE, trap], ["clean", { ...NODE, ".gitattributes": "*.ts filter=z\n" }, clean]]) job(name, async () => {
  const f = folder(`git-${name}`, files, config);
  const touch = () => { const t = new Date(); fs.utimesSync(path.join(f.at, "a.ts"), t, new Date(+t + 5000)); };
  touch(); execFileSync("git", ["status", "--short"], { cwd: f.at, env: s.env, stdio: "pipe" }); ok(`(the trap: git's own ${name})`, f.ran().includes(name), f.ran()); f.clear(); touch();
  const w = await open(f);
  ok(`${name}: the folder asks for trust and names it`, /git settings that start a program \((core\.fsmonitor|filter\.z\.clean)\)/.test(w.view.untrusted ?? ""), w.view.untrusted);
  await say(w, "STATUS");
  ok(`${name}: git is off, tazuna's and the agent's`, f.ran().length === 0 && JSON.stringify(w.blocks).includes("this-folder-is-not-trusted-yet"), [f.ran(), last(w)]);
  w.say({ op: "trust" }); await until("trusted", () => w.view.untrusted === null);
  const next = await open(f);
  await say(next, "STATUS");
  ok(`${name}: trusted, all of it works as it is set`, next.view.untrusted === null && f.ran().includes(name), f.ran());
});
job("inside", async () => {
  const f = folder("inside", { ...NODE, "sub/HEAD": "ref: refs/heads/main\n", "sub/objects/x": "", "sub/refs/x": "", "sub/config": "[core]\n\trepositoryformatversion = 0\n\tbare = false\n\tworktree = ..\n\tfsmonitor = \"echo inner >> LOG; false\"\n" });
  const inner = path.join(f.at, "sub"); fs.writeFileSync(path.join(inner, "config"), fs.readFileSync(path.join(inner, "config"), "utf8").replace(/>> \S+;/, `>> ${f.log};`));
  spawnSync("git", ["status"], { cwd: inner, env: s.env }); ok("(the trap: a git folder among a clone's files)", f.ran().includes("inner"), f.ran()); f.clear();
  const w = await open(f);
  await say(w, "INSIDE");
  ok("a git folder among a clone's files is not used", f.ran().length === 0, [f.ran(), last(w)]);
});
job("empty", async () => {
  const at = path.join(work, "empty"); fs.mkdirSync(at);
  const w = await open({ at });
  ok("an empty folder is the user's to fill", w.view.unchecked === null);
});
if (!process.env.NO_TERMINAL) {
  job("terminal", async () => {
    const f = folder("terminal", NODE), t = s.openTerminal(ON, 40, 110, {}, f.at);
    await until("the terminal says it", () => t.has("does not run the project's own checks (npm run typecheck, npm test) by itself"));
    await t.say("/verify"); await until("and /verify", () => t.has("waits for your yes in this folder"));
    ok("nothing ran at the terminal's start", f.ran().length === 0);
    await t.say("/verify on"); await until("on", () => t.has("verify on:"));
    ok("the yes is kept", fs.readFileSync(path.join(s.home, ".local/share/tazuna/checks.json"), "utf8").includes("/terminal"));
  });
  job("terminal git", async () => {
    const f = folder("terminal-git", NODE, trap); f.clear();
    const t = s.openTerminal([], 40, 110, {}, f.at);
    await until("it asks before anything", () => t.text.replace(/\s+/g, "").includes("gitsettingsthatstartaprogram(core.fsmonitor)") && t.has("[y/N]"));
    ok("and has not looked at the repository yet", f.ran().length === 0, f.ran());
    t.key("n\r"); await until("a no", () => t.has("git stays off here"));
    ok("a no: git stays off", f.ran().length === 0, f.ran());
  });
}
await Promise.all(jobs);
await s.stop();
console.log(wrong.length ? `${wrong.length} wrong` : "all right");
process.exit(wrong.length ? 1 : 0);
