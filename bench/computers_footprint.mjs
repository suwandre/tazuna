// What the other computers' chats take on a computer: memory and CPU of its phone host and of a terminal, in each state they
// stand in for long. Two home folders on this machine, as in computers_terminal.mjs; the model and the account's server are
// stand-ins: for nothing. Three minutes; nothing else should run beside it.
//
//     cargo build --release --features page && node bench/computers_footprint.mjs [target/release/tazuna] [seconds each] [old: one before 0.30.0, which has no terminal to give]
import { execFile, execFileSync } from "node:child_process";
import path from "node:path";
import { accountServer, MODEL, sleep, stage, until as waits } from "./phone_stage.mjs";

const until = async (what, f, ms = 30000) => { const v = await waits(what, f, ms); if (!v) throw new Error(`stopped at "${what}"`); return v; };
const exe = process.argv[2] ?? "target/release/tazuna", secs = Number(process.argv[3] ?? 25), account = await accountServer(), more = { TAZUNA_SYNC: account.url };
const mac = await stage(exe, null, { ...more, TAZUNA_COMPUTER: "Studio" }, "site"), pc = await stage(exe, null, { ...more, TAZUNA_COMPUTER: "PC 1" }, "shop");
const ON = ["--provider", MODEL.url, "--key-env", MODEL.key_env, "--model", MODEL.model, "--data", "any", "--price", "0,0,0", "--mode", "auto"];
const shown = [];
const tells = (x) => new Promise((r) => execFile(path.resolve(exe), ["sync", "send"], { env: x.env }, () => r()));

/** Every process of `exe` in a stage: { host, terminal } as [MB, seconds of CPU]. */
const ps = () => execFileSync("ps", ["-axo", "pid=,ppid=,rss=,time=,args="], { encoding: "utf8" }).split("\n").map((l) => /^\s*(\d+)\s+(\d+)\s+(\d+)\s+(\S+)\s+(.*)$/.exec(l)).filter(Boolean)
  .map(([, pid, ppid, rss, time, args]) => ({ pid: +pid, ppid: +ppid, mb: rss / 1024, cpu: time.replace("-", ":").split(":").reverse().reduce((s, v, i) => s + v * [1, 60, 3600, 86400][i], 0), args }));
const look = (x, t) => { const all = ps(), under = (id) => all.filter((p) => p.ppid === id).flatMap((p) => [p, ...under(p.pid)]); return { host: all.find((p) => p.pid === x.host()), terminal: t && under(t.p.pid).find((p) => p.args.startsWith(path.resolve(exe))), shell: t && under(t.p.pid).find((p) => p.args.startsWith(`${path.resolve(exe)} shell `)) }; };
async function over(what, who) {
  await sleep(4000); // (it settles)
  const a = who.map(([, x, t]) => look(x, t)), s = Date.now();
  await sleep(secs * 1000);
  const b = who.map(([, x, t]) => look(x, t)), took = (Date.now() - s) / 1000;
  console.log(what);
  who.forEach(([name], i) => { for (const k of ["host", "terminal", "shell"]) if (b[i][k]) console.log(`    ${name.padEnd(4)} ${k.padEnd(9)} ${b[i][k].mb.toFixed(1).padStart(6)} MB  ${(((b[i][k].cpu - (a[i][k]?.cpu ?? 0)) / took) * 100).toFixed(2).padStart(6)}% CPU`); else if (k === "host") console.log(`    ${name.padEnd(4)} no host`); });
}

try {
  const p = pc.openTerminal(ON), m = mac.openTerminal(ON);
  shown.push(p, m);
  await until("both are up", () => p.has("Stand In") && m.has("Stand In"));
  const both = () => [["PC", pc, p], ["Mac", mac, m]];
  await over("no other computer", both());
  const PC = account.link(pc); account.link(mac);
  await tells(pc); await tells(mac); await tells(pc);
  await until("their hosts", () => pc.host() && mac.host(), 60000);
  await over("linked, never asked", both());
  await p.say("Say hello, on the PC");
  await until("an answer", () => p.has("Hello from the stand-in."));
  await m.say("/resume");
  await until("the list", () => m.has("PC 1"));
  m.key("\t");
  await until("it can be asked", () => m.has("Enter asks PC 1."), 60000);
  m.key("\r");
  await until("asked", () => p.has("Does Studio show this number?"));
  await sleep(900);
  p.key("y");
  await until("listed", () => m.has("Say hello, on the PC"));
  await over("its chats listed on the Mac", both());
  m.key("\r");
  await until("open", () => m.has("This chat runs on PC 1."));
  await over("one of them open on the Mac, nothing going on in it", both());
  if (process.argv[4] !== "old") {
    await m.say("/terminal");
    await until("a terminal is asked for", () => p.has("Give Studio a terminal here?"));
    await sleep(900);
    p.key("y");
    await until("allowed", () => m.has("PC 1 said yes."));
    await m.say("/terminal");
    await until("and there", () => m.has("exit leads back to the chat."));
    await over("a terminal of it open on the Mac, nothing going on in it", both());
    m.key("head -c 30000000 /dev/zero | tr '\\0' 'a'; echo; echo all-$((3+3))\r");
    await until("30 MB of output", () => m.has("all-6"), 60000);
    await over("after 30 MB in it", both());
    m.key("exit\r");
    await until("back in the chat", () => m.has("This chat runs on PC 1."));
  }
  await m.say("/back");
  await until("back", () => !m.has("This chat runs on PC 1."));
  console.log("(75 s until the line between them has ended)");
  await sleep(75000);
  await over("allowed, and nobody looks", both());
  void PC;
} catch (e) { console.log(String(e.message ?? e)); shown.forEach((t) => console.log(t.text)); process.exitCode = 1; } finally { await Promise.all([mac.stop(), pc.stop()]); account.stop(); process.exit(); }
