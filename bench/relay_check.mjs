// The relay end to end, for nothing: the worker as `wrangler dev` runs it here, the real host behind it, and the phone's own
// client. What phone_check.mjs has about the conversations is not looked at again: here is only what lies in between.
//
//     (cd relay && npm install) && cargo build && node bench/relay_check.mjs [target/debug/tazuna]
import { execFileSync, spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { Line, connectNew, whereIs } from "../desktop/phone/net.ts";
import { makeMe, unb64 } from "../desktop/phone/seal.ts";
import { MODEL, ok, sleep, stage, until, wrong } from "./phone_stage.mjs";

const PORT = 8787, SITE = `ws://127.0.0.1:${PORT}`, relay = path.resolve("relay");
if (!fs.existsSync("desktop/dist-phone/index.html")) throw new Error("first: npm --prefix desktop run phone");
let worker = null;
const windows = process.platform === "win32", kept = fs.mkdtempSync(path.join(windows ? os.tmpdir() : "/tmp", "tazuna-relay-"));
/** Wrangler's own processes are ended with it: a group of their own. */
const up = async () => {
  worker = spawn(process.execPath, [path.join(relay, "node_modules/wrangler/bin/wrangler.js"), "dev", "--port", String(PORT), "--ip", "127.0.0.1", "--persist-to", kept], { cwd: relay, detached: !windows, stdio: "ignore", env: { ...process.env, WRANGLER_SEND_METRICS: "false" } });
  await until("the relay is up", () => fetch(`http://127.0.0.1:${PORT}/`).then((r) => r.ok, () => false), 40000);
};
const down = async () => { const w = worker; worker = null; if (!w) return; const end = new Promise((r) => w.once("exit", r)); if (windows) execFileSync("taskkill", ["/T", "/F", "/PID", String(w.pid)], { stdio: "ignore" }); else process.kill(-w.pid, "SIGTERM"); await Promise.race([end, sleep(5000)]); };
// (a stand-in for Tailscale: the real one would make a certificate, which names this computer in public)
const tail = path.join(kept, "tailscale");
fs.writeFileSync(tail, `#!/bin/sh
if [ "$1" = status ]; then echo '{"BackendState":"Running","Self":{"DNSName":"pc.a-b.ts.net."},"CertDomains":["pc.a-b.ts.net"]}'; exit; fi
echo "$@" > ${kept}/served; echo $$ > ${kept}/pid; echo "Available within your tailnet:"; echo; echo "https://pc.a-b.ts.net:7443/"; while :; do sleep 1; done
`, { mode: 0o755 });
const { openWindow, stop, kept: folder } = await stage(process.argv[2] ?? "target/debug/tazuna", null, { TAZUNA_PHONE_RELAY: `http://127.0.0.1:${PORT}`, TAZUNA_TAILSCALE: tail });
const said = async (p) => { try { await p; return "came in"; } catch (e) { return e.message; } };
const phoneOf = (pc, me) => { const f = { home: null, states: [], c: null }; f.line = new Line(pc, me, (m) => { if (m.t === "home") f.home = { ...f.home, ...m }; else if (m.t === "way") f.way = m.url; }, (s, why) => { f.states.push(s); f.why = why; }); return f; };

try {
  await up();
  const w = openWindow();
  await until("the window is up", () => w.view);
  const show = async () => { w.phone = null; w.say({ op: "phone", do: "pair", req: 1 }); return (await until("a code", () => w.phone?.code?.link && w.phone.off === null && w.phone)).code; };
  const allow = async (yes = true) => { const p = await until("the computer asks", () => w.phone?.asks); w.say({ op: "phone", do: "allow", phone: p.id, yes, req: 2 }); return p.number; };

  // scanned
  const code = await show(), room = /&r=([\w-]{22})$/.exec(code.link)?.[1];
  ok("the link leads to the relay's page, and names the room", code.link.startsWith(`http://127.0.0.1:${PORT}/#c=`) && !!room, code.link);
  const me = await makeMe(), secret = unb64(/#c=([\w-]+)/.exec(code.link)[1]);
  let number = "";
  const pairing = connectNew(`${SITE}/ws?r=${room}`, me, "Scanned", secret, false, (n) => (number = n));
  const here = await allow();
  await until("the phone shows a number", () => number);
  ok("both show one number", here === number, [here, number]);
  const pc = await pairing;
  const f = phoneOf(pc, me);
  await until("it is connected through the relay", () => f.home?.pc);

  // typed: the relay finds the computer by the first half
  const second = await show(), url = await whereIs(SITE, second.code);
  ok("a typed code finds its computer", url === `${SITE}/ws?r=${room}`, url);
  ok("another beginning finds none", (await said(whereIs(SITE, second.code[0] === "A" ? "BBBBAAAA" : "AAAABBBB"))).startsWith("No computer"));
  const me2 = await makeMe(), typed = connectNew(url, me2, "Typed", new TextEncoder().encode(second.code), true, () => {});
  await allow();
  const pc2 = await typed;
  ok("used, it finds none", (await until("the code is gone", async () => (await said(whereIs(SITE, second.code))).startsWith("No computer"), 3000)) === true);
  let g = phoneOf(pc2, me2);
  await until("two phones at once", () => g.home?.pc);

  // both hear, each its own
  w.say({ op: "model", ...MODEL });
  w.say({ op: "send", text: "Say hello" });
  await until("both hear the answer", () => [f, g].every((p) => p.home.running.some((r) => r.said === "Hello from the stand-in.")));
  g.line.send({ op: "home" });
  ok("one asks, and it is answered", (await f.line.ask({ op: "usage" })).day.in > 0);

  // nothing is said for a while: everyone stays (longer than either side waits for a first answer)
  const were = [f, g].map((p) => p.states.length);
  await sleep(11_000);
  w.phone = null;
  w.say({ op: "phone", do: "look", req: 8 });
  await until("the window's line is still up", () => w.phone, 500);
  ok("quiet is not gone", [f, g].every((p, i) => p.states.length === were[i]) && w.phone?.off === null, [f.states, g.states, w.phone?.off]);

  // nobody else's
  const http = (p, h = {}) => fetch(`http://127.0.0.1:${PORT}${p}`, { headers: { Connection: "Upgrade", ...h } }).then((r) => r.status);
  const opened = (u) => new Promise((r) => { const s = new WebSocket(u); s.onopen = () => { r("open"); s.close(); }; s.onerror = () => r("refused"); });
  ok("who has not the key cannot be the computer", (await opened(`${SITE}/host?r=${room}`)) === "refused");
  ok("a room has to look like one", (await opened(`${SITE}/ws?r=x`)) === "refused" && (await http("/ws")) === 426);
  const empty = new WebSocket(`${SITE}/ws?r=${"A".repeat(22)}`), heard = await new Promise((r) => { empty.onmessage = (e) => r(e.data); });
  ok("a computer that is not there is away", heard === '{"t":"away"}', heard);
  empty.close();

  // the relay goes, and comes back: everyone finds each other again
  await down();
  await until("the phone notices", () => f.states.at(-1) !== "on");
  await until("the window hears why", () => (w.say({ op: "phone", do: "look", req: 9 }), typeof w.phone?.off === "string"));
  f.home = null;
  await up();
  await until("and all is there again", () => f.states.at(-1) === "on" && g.states.at(-1) === "on" && f.home, 30000);
  w.say({ op: "phone", do: "leave", req: 10 });

  // the host ends (here: killed), the phone waits at the relay without asking again and again, and hears that it is back (a
  // new one that is there before the relay saw the old one go is handed the phone at once)
  const pidOf = () => { try { return JSON.parse(fs.readFileSync(path.join(folder, "host.json"))).pid; } catch { return 0; } }, pid = pidOf(), n = f.states.length;
  process.kill(pid, "SIGKILL");
  await until("a new host, and it is on again", () => pidOf() !== pid && f.states.length > n && f.states.at(-1) === "on", 20000);
  const seen = f.states.slice(n).join();
  ok("and not a try in between", seen === "off,on" || seen === "on", seen);
  ok("the new one answers", (await f.line.ask({ op: "ping" })) === true);

  // the computer sleeps (its host stopped, with the connection as it was): two minutes, only with SLEEP=1
  if (process.env.SLEEP) {
    const host = JSON.parse(fs.readFileSync(path.join(folder, "host.json"))).pid;
    process.kill(host, "SIGSTOP");
    const t0 = Date.now(), secs = () => Math.round((Date.now() - t0) / 1000);
    await until("a phone that looks at it hears nothing more", () => f.states.at(-1) !== "on", 70000);
    console.log(`      noticed after ${secs()} s`);
    await sleep(Math.max(0, 101_000 - (Date.now() - t0)));
    const late = new WebSocket(`${SITE}/ws?r=${room}`), word = await new Promise((r) => { late.onmessage = (e) => r(e.data); setTimeout(() => r("nothing"), 5000); });
    ok("after 100 seconds the relay knows that it is away", word === '{"t":"away"}', word);
    late.close();
    process.kill(host, "SIGCONT");
    const t1 = Date.now();
    await until("awake, it is there again", () => f.states.at(-1) === "on", 30000);
    console.log(`      back ${((Date.now() - t1) / 1000).toFixed(1)} s after it woke`);
  }

  // Tailscale instead: a phone that is not here keeps the relay open until it has heard where (its stand-in is a shell script)
  if (!windows) {
  const at = "wss://pc.a-b.ts.net:7443/ws";
  g.line.close();
  await until("one phone is gone", () => (w.say({ op: "phone", do: "look", req: 19 }), w.phone?.phones?.filter((p) => p.here).length === 1));
  w.say({ op: "phone", do: "way", way: "tailscale", req: 20 });
  await until("the one here hears of it", () => f.way === at);
  await sleep(4500);
  ok("the relay waits for the other", f.states.at(-1) === "on", f.states.slice(-3));
  g = phoneOf(pc2, me2);
  await until("the other hears of it when it comes", () => g.way === at, 8000);
  ok("it hands on to a door on this computer", /^serve --yes --https=7443 http:\/\/127\.0\.0\.1:\d+$/.test(fs.readFileSync(path.join(kept, "served"), "utf8").trim()));
  w.phone = null;
  w.say({ op: "phone", do: "pair", req: 21 });
  const direct = await until("a code", () => w.phone?.code?.link && w.phone.code);
  const door = /http:\S+/.exec(fs.readFileSync(path.join(kept, "served"), "utf8"))[0], home = await fetch(door), html = await home.text(), own = direct.link.startsWith("https://pc.a-b.ts.net:7443/#c=");
  // (cargo build --features page: the page comes from this computer too, and nothing of it from the relay's site)
  if (own) {
    const files = [...html.matchAll(/(?:src|href)="(\/[^"]+)"/g)].map((m) => m[1]), got = await Promise.all(files.map((x) => fetch(door + x)));
    ok("the page comes from here, whole", files.length > 2 && got.every((r) => r.ok) && got.some((r) => r.headers.get("content-encoding") === "gzip"), files.map((x, i) => [x, got[i].status]));
    ok("and may do no more than on the site", home.headers.get("content-security-policy") === /Content-Security-Policy: (.*)/.exec(fs.readFileSync("desktop/phone/public/_headers", "utf8"))[1] && !/https?:\/\//.test(html), home.headers.get("content-security-policy"));
    ok("a typed code is this computer's", (await (await fetch(`${door}/code?p=ABCD`)).json()).r === "");
  } else ok("its page is the site's", home.status === 404 && direct.link.endsWith("&w=pc.a-b.ts.net:7443") && direct.link.startsWith(`http://127.0.0.1:${PORT}/#c=`), direct.link);
  await until("the relay is let go", () => f.states.at(-1) === "off", 8000);
  // a host that is killed leaves Tailscale's process, which holds the address: the next one ends it, and has its own
  const served = () => { try { return Number(fs.readFileSync(path.join(kept, "pid"), "utf8")); } catch { return 0; } }, lives = (p) => { try { process.kill(p, 0); return true; } catch { return false; } }, left = served();
  process.kill(JSON.parse(fs.readFileSync(path.join(folder, "host.json"))).pid, "SIGKILL");
  await until("and the next host ends it, with one of its own", () => served() !== left && served() && !lives(left) && lives(served()), 20000);
  w.say({ op: "phone", do: "way", way: "relay", req: 22 });
  await until("and back: at the relay again", () => f.states.at(-1) === "on" && g.states.at(-1) === "on" && f.way.startsWith(SITE), 20000);
  await until("Tailscale hands on no more", () => { try { process.kill(Number(fs.readFileSync(path.join(kept, "pid"), "utf8")), 0); return false; } catch { return true; } });
  }

  // removed
  w.say({ op: "phone", do: "remove", phone: pc.dev, req: 11 });
  await until("a removed one is told so", () => f.why?.includes("was removed"));
  f.line.close();
  g.line.close();
  w.say({ op: "quit" });
  await until("the window ends", () => w.p.exitCode !== null);
} catch (e) {
  ok("the check runs through", false, e.stack);
} finally {
  await down();
  await stop();
  fs.rmSync(kept, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
}
console.log(wrong.length ? `${wrong.length} wrong` : "all right");
process.exit(wrong.length ? 1 : 0);
