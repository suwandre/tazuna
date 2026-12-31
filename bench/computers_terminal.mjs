// The conversations of the user's other computers, in the terminal: /resume there asks another one, lists what it has, opens
// one live and works in it. Two home folders on this machine stand for two computers of one account, each with the real
// binary in a terminal of its own and its phone host; the account's server and the model are stand-ins: for nothing. Prints
// what failed, exits 1. Half a minute.
//
//     cargo build && node bench/computers_terminal.mjs [target/debug/tazuna]       SHOTS=folder: how it looks, as pages (THEME=light)
import { execFile } from "node:child_process";
import fs from "node:fs";
import { createServer } from "node:http";
import path from "node:path";
import { accountServer, asked, LONG, MODEL, ok, PLAY, sleep, stage, until as waits, wrong } from "./phone_stage.mjs";

const until = async (what, f, ms = 8000) => { const v = await waits(what, f, ms); if (!v) throw new Error(`stopped at "${what}"`); return v; };
const exe = process.argv[2] ?? "target/debug/tazuna", account = await accountServer(), more = { TAZUNA_SYNC: account.url };
const mac = await stage(exe, null, { ...more, VLLM_API_KEY: "the-mac", TAZUNA_COMPUTER: "Studio" }, "site"), pc = await stage(exe, null, { ...more, TAZUNA_COMPUTER: "PC 1" }, "shop");
const PC = account.link(pc), MAC = account.link(mac), far = path.join(mac.home, ".local/share/tazuna/far", PC);
const ON = ["--provider", MODEL.url, "--key-env", MODEL.key_env, "--model", MODEL.model, "--data", "any", "--price", "0,0,0", "--theme", process.env.THEME ?? "dark"];
const shot = async (t, name) => { if (process.env.SHOTS) { fs.mkdirSync(process.env.SHOTS, { recursive: true }); await sleep(250); await t.page(path.join(process.env.SHOTS, `${name}.html`)); } };
const tells = (x) => new Promise((r) => execFile(path.resolve(exe), ["sync", "send"], { env: x.env }, (e, _, err) => { if (e) ok("sync send", false, err); r(); }));
const down = "\x1b[B", tab = "\t", enter = "\r";
/** esc, alone: with a key right behind it, it is that key with alt held. */
const out = async (t) => { await sleep(60); t.key("\x1b"); await sleep(150); };
const gone = (t, x) => () => !t.has(x), times = (t, x) => t.flat().split(x).length - 1;

// (what opens a page in the user's browser writes its address down instead)
const bin = path.join(mac.tmp, "bin"), went = path.join(mac.tmp, "went"); fs.mkdirSync(bin); for (const n of ["open", "xdg-open"]) fs.writeFileSync(path.join(bin, n), `#!/bin/sh\necho "$1" >> '${went}'\n`, { mode: 0o755 });

let p = null, m = null, m2 = null;
try {
  await tells(pc); await tells(mac);
  p = pc.openTerminal([...ON, "--mode", "ask"]);
  await until("the PC's terminal is up", () => p.has("Stand In"), 20000);
  await p.say("Say hello, on the PC");
  await until("it has its answer", () => p.has("Hello from the stand-in."));
  m = mac.openTerminal([...ON, "--mode", "auto"], 40, 100, { PATH: `${bin}:${process.env.PATH}` });
  await until("the Mac's terminal is up", () => m.has("Stand In"), 20000);
  await m.say("Say hello, on the Mac");
  await until("so has the Mac's", () => m.has("Hello from the stand-in."));

  // /resume: the computers over the list, and what each is
  m.key("half a thought");
  await until("a draft stands there", () => m.has("half a thought"));
  m.key("\x18"); // (put aside)
  await m.say("/resume");
  await until("this computer's own list", () => m.has("Say hello, on the Mac") && m.has("PC 1"));
  ok("with nothing of the other's", !m.has("Say hello, on the PC"));
  await shot(m, "own");
  m.key(tab);
  // (its host starts once it heard of the Mac, and says then how it is reached)
  await until("tab: the PC, which was not asked", () => m.has("PC 1's chats are not open to") && m.has("Enter asks PC 1."), 30000);
  await shot(m, "ask");
  // asked, no
  const number = () => /too: (\d{3} \d{3})/.exec(m.flat())?.[1];
  m.key(enter);
  await until("a number to compare", () => number());
  await until("the PC's terminal asks, with the same", () => p.has("Does Studio show this number?") && p.has(number()));
  await shot(m, "number"); await shot(p, "asks-here");
  await sleep(900);
  p.key("x");
  await sleep(200);
  ok("no other key answers", p.has("Does Studio show this number?"));
  await sleep(900);
  p.key("n");
  await until("no", () => p.has("Studio does not see the chats here") && !p.has("Does Studio show"));
  await until("which the Mac says", () => m.has("said no"));
  ok("and nothing is there", !fs.existsSync(far));
  // asked again and taken back, then yes
  m.key(enter);
  await until("asked again", () => number() && p.has("Does Studio show this number?"));
  m.key("c");
  await until("c takes it back, on both", () => m.has("Enter asks PC 1.") && !p.has("Does Studio show"));
  m.key(enter);
  await until("and once more", () => number() && p.has("Does Studio show this number?"));
  await sleep(900);
  p.key("y");
  await until("yes", () => p.has("Studio sees the chats here now"));
  await until("its chats are listed", () => m.has("They run on PC 1.") && m.has("Say hello, on the PC") && m.has("shop"));
  ok("and this one's are not", !m.has("Say hello, on the Mac"));
  await shot(m, "list");

  // one of them, live
  m.key(enter);
  await until("it opens", () => m.has("Say hello, on the PC") && m.has("Hello from the stand-in.") && m.has("This chat runs on PC 1."));
  ok("in place of the own", !m.has("on the Mac?") && !m.has("Say hello, on the Mac"));
  await shot(m, "chat");
  let n = asked.length;
  await m.say("LONG one from the Mac");
  await until("its words come here", () => m.has("word399"), 20000);
  await until("and there: one screen is as the other, but for its name on top", () => { const rest = (t) => t.text.split("\n").slice(1).join("\n").trimEnd(); return m.has("✓ Done") && rest(m) === rest(p); });
  ok("asked once, by the PC", asked.slice(n).filter((x) => x.at(-1).content === "LONG one from the Mac").length === 1 && asked.slice(n).every((x) => x.key === "Bearer x"), asked.slice(n).map((x) => x.key));
  // a link that is clicked: "localhost" is the PC, and its page comes from there; the web's opens as it is
  const shop = createServer((r1, r2) => r2.end(`<title>Shop</title>${r1.url}`)); await new Promise((r) => shop.listen(0, "127.0.0.1", r));
  PLAY.LINKS = [[], `It runs at http://localhost:${shop.address().port}/cart?a=1 now.\n\nhttps://example.com/docs says more.`];
  await m.say("LINKS please"); await until("an answer with links", () => m.has("says more."));
  const click = async (t) => { const l = m.text.split("\n"), y = l.findLastIndex((x) => x.includes(t)), at = `${l[y].indexOf(t) + 3};${y + 1}`; fs.rmSync(went, { force: true }); m.key(`\x1b[<0;${at}M`); await sleep(60); m.key(`\x1b[<0;${at}m`); return (await until(`${t} opens`, () => fs.existsSync(went) && fs.readFileSync(went, "utf8").trim())); };
  const its = await click("http://localhost"), at1 = await fetch(its, { redirect: "manual" }), its2 = await (await fetch(new URL(at1.headers.get("location"), its), { headers: { cookie: at1.headers.get("set-cookie").split(";")[0] } })).text();
  ok("a click opens the PC's page", new URL(its).port !== String(shop.address().port) && its2 === "<title>Shop</title>/cart?a=1", [its, its2]);
  await until("and says so", () => m.has("is open in your browser, live from PC 1.")); ok("the web's opens as it is", (await click("https://example.com/docs")) === "https://example.com/docs"); shop.close();
  // it asks: answered here
  await m.say("WRITE it");
  await until("it asks here, and says where", () => m.has("echo new > made.txt") && m.has("on PC 1"));
  await until("and there", () => p.has("echo new > made.txt"));
  await shot(m, "asks");
  await sleep(900);
  m.key("y");
  await until("the answer is taken", () => m.has("Made one file.") && p.has("Made one file."));
  ok("done there", fs.existsSync(path.join(pc.repo, "made.txt")) && !fs.existsSync(path.join(mac.repo, "made.txt")));
  // what changed, the mode, the model, a stop
  await until("the line under the answer counts it, as there", () => m.has("made.txt +1") && p.has("made.txt +1"));
  await m.say("/diff");
  await until("what changed there, as git has it there", () => m.has("1 file changed") && m.has("new file") && /1 \+ ?new/.test(m.flat()));
  await shot(m, "diff");
  await out(m);
  await until("closed", gone(m, "1 file changed"));
  m.key("\x1b[Z");
  await until("shift-tab: the next mode, there too", () => m.has("edits") && p.has("edits"));
  await m.say("/mode auto");
  await until("/mode auto", () => m.has("auto") && p.has("auto"));
  await m.say("/mode full");
  await until("full is chosen there", () => m.has("Full is chosen on PC 1 itself."));
  await m.say("/model");
  await until("it is asked for its models", () => m.has("asking PC 1 for its models"));
  await until("the models of the PC", () => m.has("type to filter") || m.has("↑↓"));
  await shot(m, "models");
  await out(m);
  await m.say("SLOW one");
  await until("it works", () => m.has("sleep 60") && p.has("sleep 60"));
  await shot(m, "works");
  await out(m);
  await until("esc stops it there", () => p.has("stopped") || p.has("interrupted"));
  await until("which is seen here", () => m.has("stopped") || m.has("interrupted"));
  // what is only done there
  await m.say("/worktree");
  await sleep(300);
  m.key("\x15");
  await m.say("/login");
  await until("what only the PC does", () => m.has("That is only done on PC 1 itself."));
  await m.say("/desktop");
  await until("nor is another chat handed over", () => m.has("tazuna Desktop shows PC 1's chats too"));
  // back to a message
  await m.say("/rewind");
  await until("the messages it can go back to", () => m.has("Say hello, on the PC") && m.has("LONG one from the Mac") && m.has("WRITE it"));
  await shot(m, "rewind");
  await out(m);

  // the own one goes on behind it
  await m.say("/back");
  await until("/back: this computer's own", () => m.has("Say hello, on the Mac") && !m.has("WRITE it"));
  m.key("\x18");
  await until("with its draft", () => m.has("half a thought"));
  m.key("\x15");
  await until("(cleared)", gone(m, "half a thought"));
  await m.say("/resume");
  await until("the list opens on this computer's", () => m.has("Say hello, on the Mac") && m.has("PC 1"));
  m.key(tab);
  await until("the PC's", () => m.has("They run on PC 1."));
  // a name, taken off and put back, a search
  m.key("r");
  await sleep(100);
  m.key("\x15The shop's import"); await sleep(100); m.key(enter);
  await until("another name", () => m.has("The shop's import"));
  await until("kept there", () => fs.readdirSync(path.join(pc.home, ".local/share/tazuna")).some((f) => { try { return fs.readFileSync(path.join(pc.home, ".local/share/tazuna", f), "utf8").includes("The shop's import"); } catch { return false; } }));
  m.key("d");
  await until("d takes it off the list", () => m.has("removed “The shop's import”") && m.has("No chats on PC 1 yet."));
  m.key("u");
  await until("u puts it back", () => m.has("put back “The shop's import”"));
  m.key("/"); m.key("nothing like it");
  await until("a search finds nothing", () => m.has("nothing like it") && !m.has("shop's import 0") && times(m, "The shop's import") <= 1);
  await out(m);
  await until("esc ends it", () => m.has("The shop's import"));
  // a new one there
  m.key("n");
  await until("n: a new one there", () => m.has("It runs there, and you see it here live."));
  await shot(m, "new");
  n = asked.length;
  await m.say("Say hello, new from the Mac");
  await until("it answers", () => m.has("Hello from the stand-in."), 30000);
  ok("with the PC's key", asked.length > n && asked.at(-1).key === "Bearer x", asked.at(-1)?.key);

  // the PC goes away: what was opened is read, nothing is sent
  await m.say("/resume");
  await until("both are listed", () => m.has("The shop's import") && m.has("new from the Mac"));
  await shot(m, "list-two");
  m.key(down);
  await until("down, to the older one", () => /› +\S+ +\d+ msg +The shop's import/.test(m.flat()));
  m.key(enter);
  await until("the first one again", () => m.has("Made one file."));
  await sleep(1200);
  for (const pid of [pc.host()]) process.kill(pid);
  p.p.kill();
  await until("it is offline", () => m.has("offline") || m.has("last seen") || m.has("cannot be reached"), 20000);
  await shot(m, "offline");
  await m.say("Are you there?");
  await until("nothing is sent to nobody", () => m.has("PC 1 cannot be reached now.") && times(m, "Are you there?") === 1);
  m.key("\x15");
  await m.say("/resume");
  await until("the list says so", () => m.has("PC 1 is offline"));
  await shot(m, "list-offline");
  await out(m);
  await m.say("/back");
  await until("home", () => m.has("Say hello, on the Mac"));
  // tazuna ends, and with it what it had open there
  m.key("\x03"); await sleep(100); m.key("\x03");
  await until("the terminal ends", () => m.ended !== undefined);

  // small, and only this computer's
  m2 = mac.openTerminal([...ON, "--mode", "auto"], 24, 60);
  await until("a small one", () => m2.has("Stand In"), 20000);
  await m2.say("/resume");
  await until("with the switch", () => m2.has("PC 1"));
  m2.key(tab);
  await until("and its list", () => m2.has("PC 1 is offline"));
  await shot(m2, "small");
  m2.key("\x1b[Z");
  await until("shift-tab goes back", () => m2.has("Say hello, on the Mac"));
  ok("the Mac asked for its own only", asked.filter((x) => x.key === "Bearer the-mac").every((x) => JSON.stringify(x).includes("on the Mac")));
} catch (e) {
  ok("the check runs through", false, e.stack);
}
if (wrong.length) for (const x of [m, p, m2]) if (x) console.log(`${x.text}\n${"=".repeat(100)}`);
account.stop();
await mac.stop(); await pc.stop();
console.log(wrong.length ? `${wrong.length} wrong` : "all right");
process.exit(wrong.length ? 1 : 0);
