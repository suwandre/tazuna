// The pages and the terminal of another of the user's computers, end to end, for nothing: two home folders on this machine
// stand for two computers of one account, each with the real binary and its phone host. A page there, what runs there and a
// shell there, as the window asks for them, as `tazuna shell` does and as the terminal does (/open, /terminal). Prints what
// failed, exits 1. Half a minute.
//
//     cargo build && node bench/far_check.mjs [target/debug/tazuna]       PYTHON=python with pyte, else uv brings it
import { execFile, spawn } from "node:child_process";
import { createHash } from "node:crypto";
import fs from "node:fs";
import http from "node:http";
import net from "node:net";
import path from "node:path";
import { accountServer, MODEL, ok, sleep, stage, until as waits, wrong } from "./phone_stage.mjs";

const until = async (what, f, ms = 8000) => { const v = await waits(what, f, ms); if (!v) throw new Error(`stopped at "${what}"`); return v; };
const exe = process.argv[2] ?? "target/debug/tazuna", win = process.platform === "win32", account = await accountServer();
// (what would open the user's browser writes down what it was asked for instead)
const fake = fs.mkdtempSync(path.join(process.env.TMPDIR ?? process.env.TEMP ?? "/tmp", "tazuna-open-")), opened = path.join(fake, "opened");
for (const n of ["open", "xdg-open"]) fs.writeFileSync(path.join(fake, n), `#!/bin/sh\necho "$1" >> '${opened}'\n`, { mode: 0o755 });
const more = { TAZUNA_SYNC: account.url, PATH: `${fake}${path.delimiter}${process.env.PATH}`, ...(win ? {} : { SHELL: "/bin/sh" }) };
const mac = await stage(exe, null, { ...more, TAZUNA_COMPUTER: "Studio" }, "site"), pc = await stage(exe, null, { ...more, TAZUNA_COMPUTER: "PC 1" }, "shop"), PC = account.link(pc), MAC = account.link(mac);
const tells = (x) => new Promise((r) => execFile(path.resolve(exe), ["sync", "send"], { env: x.env }, (e, _, err) => { if (e) ok("sync send", false, err); r(); }));
const other = (x) => x.heard.computers?.list.find((c) => !c.here), sha = (b) => createHash("sha256").update(b).digest("hex");

/** One request, as a browser makes it: over a connection of its own. */
const get = (url, headers = {}) => new Promise((done, no) => {
  const t = performance.now();
  http.get(url, { headers, agent: false }, (r) => { const b = []; r.on("data", (d) => b.push(d)); r.on("error", no); r.on("end", () => done({ code: r.statusCode, head: r.headers, body: Buffer.concat(b), ms: performance.now() - t })); }).on("error", no);
});
/** A browser of its own: what the address lets in, and the page it leads to. */
async function enter(url) {
  const a = await get(url);
  const cookie = a.head["set-cookie"]?.[0].split(";")[0], at = new URL(a.head.location ?? "/", url).href;
  return { code: a.code, at, get: (p, h = {}) => get(new URL(p, at).href, { cookie, "sec-fetch-dest": "document", ...h }), cookie };
}

// a terminal's frames, as the desktop window has them (src/pty.rs)
const INPUT = 0, RESIZE = 1, STOP = 2, CLOSE = 3, OUTPUT = 10, ENDED = 12, NONE = 13, FROM = 14;
function shell(dir, cols = 80, rows = 24) {
  const p = spawn(path.resolve(exe), ["shell", "--pipe", PC, dir, String(cols), String(rows)], { env: mac.env, stdio: ["pipe", "pipe", "inherit"] }), s = { p, text: "", bytes: 0, ended: null, no: null, on: false };
  let rest = Buffer.alloc(0);
  p.stdout.on("data", (d) => {
    rest = Buffer.concat([rest, d]);
    while (rest.length >= 5 && rest.length >= 5 + rest.readUInt32BE(1)) {
      const kind = rest[0], b = rest.subarray(5, 5 + rest.readUInt32BE(1));
      rest = rest.subarray(5 + b.length);
      if (kind === FROM) s.on = true;
      // (Windows' terminal begins with the question where the cursor is, and waits for the answer, as a real one gives it)
      if (kind === OUTPUT) { s.bytes += b.length; s.text = (s.text + b.toString()).slice(-200_000); if (b.includes("\x1b[6n")) s.say(INPUT, "\x1b[1;1R"); }
      if (kind === ENDED) s.ended = JSON.parse(b);
      if (kind === NONE) s.no = b.toString();
    }
  });
  s.say = (kind, b = "") => { const d = Buffer.from(b), h = Buffer.alloc(5); h[0] = kind; h.writeUInt32BE(d.length, 1); p.stdin.write(Buffer.concat([h, d])); };
  s.types = (t) => s.say(INPUT, `${t}\r`);
  return s;
}

const SERVER = `const http = require("node:http"), server = http.createServer((q, r) => {
  if (q.url === "/bits") { r.writeHead(200, { "content-type": "text/event-stream" }); let i = 0; const t = setInterval(() => { r.write("data: " + ++i + "\\n\\n"); if (i === 3) { clearInterval(t); r.end(); } }, 150); return; }
  r.writeHead(200, { "content-type": "text/html" }); r.end([q.method, q.url, q.headers.host, q.headers.cookie ?? "no cookie"].join(" "));
});
server.on("upgrade", (q, s) => { s.write("HTTP/1.1 101 Switching Protocols\\r\\nConnection: Upgrade\\r\\nUpgrade: websocket\\r\\n\\r\\n"); s.on("data", (d) => s.write(d)); s.on("error", () => {}); });
server.listen(0, "127.0.0.1", () => console.log(server.address().port));`;

let page, server;
try {
  // linked, and the PC's user said yes: the conversations (computers_check.mjs), nothing else
  await tells(pc); await tells(mac);
  const w = pc.openWindow(), m = mac.openWindow();
  await until("both windows are up", () => w.view && m.view);
  w.say({ op: "model", ...MODEL }); w.say({ op: "mode", mode: "auto" }); w.say({ op: "send", text: "Say hello, in the shop" });
  await until("a conversation there", () => w.blocks.at(-1)?.kind === "done");
  const id = w.view.session_id;
  for (const x of [w, m]) x.say({ op: "computers", do: "look" });
  await until("each knows the other", () => other(w)?.able && other(m)?.able, 45000);
  m.say({ op: "computers", do: "ask", id: PC });
  await until("asked", () => other(m).number && w.heard.computers.asks);
  w.say({ op: "computers", do: "answer", ask: w.heard.computers.asks.ask, yes: true, may: "write" });
  await until("shown", () => other(m).on && other(m).may === "write" && other(m).folders.length === 1);
  ok("which gives no terminal", other(m).term === "no" && other(w).ours_term === false, [other(m), other(w)]);
  const dir = other(m).folders[0], f = mac.openWindow({ TAZUNA_FAR: `@${PC}|${pc.repo}` }, mac.home);
  await until("its page", () => f.view);
  f.say({ op: "resume", id });
  await until("the conversation", () => f.blocks.length > 1);

  // a page of its folder
  const put = (n, b) => { fs.mkdirSync(path.dirname(path.join(pc.repo, n)), { recursive: true }); fs.writeFileSync(path.join(pc.repo, n), b); };
  const large = Buffer.alloc(3_000_000, 1).map((_, i) => (i * 31 + (i >> 7)) & 255);
  put("report.html", "<link rel=stylesheet href=look/a.css><script type=module src=look/a.js></script><h1>Shop</h1>");
  put("look/a.css", "h1 { color: teal }"); put("look/a.js", "document.title = 'on'"); put("look/large.png", large); put(".env", "KEY=1");
  let n = 0;
  const one = async (x, v) => { const req = ++n, t = `far_${v.do}`; x.heard[t] = null; x.say({ op: "computers", id: PC, req, ...v }); await until(`an answer to ${v.do}`, () => x.heard[t]?.req === req, 20000); return x.heard[t]; };
  const from = performance.now(), a = await one(f, { do: "page", dir, file: "report.html" }), took = performance.now() - from;
  ok("a page there has an address here", a.ok && /^http:\/\/127\.0\.0\.1:\d+\/__tazuna\?/.test(a.url) && a.page.pc === PC && path.resolve(a.page.root) === path.resolve(pc.repo), a);
  page = await enter(a.url);
  const html = await page.get(page.at);
  ok("which shows it", page.code === 303 && html.code === 200 && html.body.toString().includes("<h1>Shop</h1>") && /text\/html/.test(html.head["content-type"]), html.body.toString());
  const [css, js, img, env, none] = await Promise.all(["look/a.css", "look/a.js", "look/large.png", ".env", "gone.html"].map((p) => page.get(p)));
  ok("with its styles and scripts", css.body.toString().includes("teal") && /text\/css/.test(css.head["content-type"]) && /javascript/.test(js.head["content-type"]), [css.head, js.head]);
  ok("its pictures to the last byte", sha(img.body) === sha(large) && img.head["content-type"] === "image/png", img.body.length);
  ok("nothing hidden, and nothing that is not there", env.code === 404 && !env.body.includes("KEY") && none.code === 404, [env.code, none.code]);
  ok("nobody comes in without the key", (await get(page.at)).code === 403 && (await get(page.at, { cookie: "tazuna_page=x" })).code === 403);
  ok("nor by another name", (await page.get(page.at, { host: "evil.example" })).code === 403);
  ok("what the browser has does not come again", (await page.get(page.at, { "if-none-match": html.head.etag })).code === 304, html.head);
  console.log(`      (the address after ${took.toFixed(0)} ms, the page after ${html.ms.toFixed(0)}, 3 MB after ${img.ms.toFixed(0)})`);
  // many at once, as browsers ask: connections that are opened and not used, some let go of in the middle; no request may hang
  // (LOAD=60: so many seconds of it, to look for one that seldom does)
  {
    put("sales.html", "<!doctype html><title>Sales</title><link rel=stylesheet href=look/a.css><script src=look/a.js></script><h1>Week 52</h1>");
    const u = new URL(page.at), over = performance.now() + +(process.env.LOAD ?? 4) * 1000, slow = [], bad = {}, LATE = 3000; let n = 0;
    const load = (p, want) => new Promise((done) => {
      const t = performance.now(), says = (code) => { const ms = performance.now() - t; clearTimeout(late); n++; slow.push(ms); if (code !== want) bad[`${p} ${code}`] = (bad[`${p} ${code}`] ?? 0) + 1; done(); };
      const q = http.get({ host: "127.0.0.1", port: u.port, path: p, agent: false, headers: { cookie: page.cookie, host: u.host, connection: "keep-alive" } }, (r) => { r.resume(); r.on("error", (e) => says(e.code)); r.on("end", () => says(r.statusCode)); }).on("error", (e) => says(e.code)), late = setTimeout(() => { says("never came"); q.destroy(); }, 15000);
    });
    const lane = async () => { while (performance.now() < over) {
      const idle = net.connect(+u.port, "127.0.0.1").on("error", () => {}), gone = Math.random() < 0.2 ? net.connect(+u.port, "127.0.0.1", () => { gone.write(`GET /look/large.png HTTP/1.1\r\nHost: ${u.host}\r\nCookie: ${page.cookie}\r\n\r\n`); setTimeout(() => gone.destroy(), Math.random() * 8); }).on("error", () => {}) : null;
      await load("/sales.html", 200); await Promise.all([load("/look/a.css", 200), load("/look/a.js", 200), load("/favicon.ico", 404)]);
      idle.destroy(); await sleep(25); // (a computer has only so many addresses for connections that just ended)
    } };
    await Promise.all([lane(), lane(), lane()]); slow.sort((x, y) => x - y);
    ok("none of many hangs", !Object.keys(bad).length && slow.at(-1) < LATE, [bad, slow.slice(-5).map(Math.round)]);
    console.log(`      (${n} of them, half within ${slow[n >> 1].toFixed(0)} ms, the slowest ${slow.at(-1).toFixed(0)})`);
  }
  // it says when something of it changed
  ok("nothing changed yet", (await one(f, { do: "changed", origin: a.page.origin })).yes === false);
  put("look/a.css", "h1 { color: navy }");
  ok("a style did", (await one(f, { do: "changed", origin: a.page.origin })).yes === true);
  ok("and is new here", (await page.get("look/a.css")).body.includes("navy"));
  ok("(which is looked at from then on)", (await one(f, { do: "changed", origin: a.page.origin })).yes === false);
  for (const [v, why] of [[{ dir, file: "gone.html" }, /gone\.html/], [{ dir, file: ".env" }, /hidden/i], [{ dir: `@${PC}|/etc`, file: "hosts" }, /not worked in that folder/], [{ dir, file: "../../../../etc/hosts" }, /./]]) {
    const r = await one(f, { do: "page", ...v });
    ok(`${v.file} of ${v.dir.split("|")[1]} does not open`, r.ok === false && !r.url && why.test(r.error), r);
  }

  // what runs there: a page, its live connection, and an answer that comes bit by bit
  // (in a program of its own, in a project below the PC's home folder: only the user's own are listed)
  const work = path.join(pc.home, "stall"); fs.mkdirSync(work);
  server = spawn(process.execPath, ["-e", SERVER], { cwd: work, stdio: ["ignore", "pipe", "inherit"] });
  const port = await new Promise((r) => server.stdout.once("data", (d) => r(+d)));
  const looked = performance.now(), list = await one(f, { do: "servers" }), after = performance.now() - looked;
  // (Windows tells no program's folder, and `node -e` has none in its command line)
  ok("what runs there is known", list.ok && list.servers.some((s) => s.port === port && s.what === (win ? "node" : "stall, node")), list);
  ok("tazuna's own is not in it", !list.servers.some((s) => /tazuna/.test(s.what)), list);
  const b = await one(f, { do: "page", server: `localhost:${port}`, path: "/cart?a=1" }), live = await enter(b.url);
  ok("and opens here", (await live.get(live.at)).body.toString() === `GET /cart?a=1 localhost:${port} no cookie`, (await live.get(live.at)).body.toString());
  const bits = await new Promise((r) => { const at = [], t = performance.now(); http.get(new URL("/bits", live.at), { headers: { cookie: live.cookie }, agent: false }, (x) => { x.on("data", () => at.push(performance.now() - t)); x.on("end", () => r(at)); }); });
  ok("what comes bit by bit does here too", bits.length === 3 && bits[2] - bits[0] > 200, bits);
  const u = new URL(live.at), echo = await new Promise((r, no) => { const s = net.connect(+u.port, "127.0.0.1", () => s.write(`GET /hmr HTTP/1.1\r\nHost: ${u.host}\r\nCookie: ${live.cookie}\r\nConnection: Upgrade\r\nUpgrade: websocket\r\n\r\n`)); let t = "", sent = 0; s.on("data", (d) => { t += d; if (!sent && t.includes("\r\n\r\n")) { sent = performance.now(); s.write("ping"); } else if (t.endsWith("ping")) { s.end(); r(performance.now() - sent); } }); s.on("error", no); setTimeout(() => no(new Error("no echo")), 5000); });
  ok("a live connection stays open, both ways", echo < 500, echo);
  const asked = performance.now(), dead = await one(f, { do: "page", server: "localhost:1", path: "/" }), no1 = performance.now() - asked;
  ok("where nothing runs it says so", dead.ok === false && /1/.test(dead.error), dead);
  ok("at once", no1 < 1000 && took < 1000, [no1, took]);
  console.log(`      (what runs there after ${after.toFixed(0)} ms, that nothing does after ${no1.toFixed(0)})`);

  // a terminal: not before a yes of its own
  const no = shell(pc.repo);
  await until("a shell is refused", () => no.no);
  ok("in a sentence", no.no === "PC 1 gives this computer no terminal.", no.no);
  m.say({ op: "computers", do: "term", id: PC });
  await until("the PC asks its user", () => w.heard.computers.asks?.term && other(m).term === "asks");
  w.say({ op: "computers", do: "answer", ask: w.heard.computers.asks.ask, yes: true });
  await until("who says yes", () => other(m).term === "yes" && other(w).ours_term === true);
  // (these lines are PowerShell's as well as a Unix shell's; its first start on a computer takes a while)
  const s = shell(pc.repo), says = () => JSON.stringify(s.text.slice(-600));
  await until("it is there", () => s.on, 12000);
  s.types("pwd");
  await until("in its folder", () => s.text.includes(path.basename(pc.repo)), win ? 40000 : 8000).catch((e) => { throw new Error(`${e.message} ${says()}`); });
  s.types("echo $((40+2))");
  await until("and works", () => s.text.includes("42")).catch((e) => { throw new Error(`${e.message} ${says()}`); });
  s.say(RESIZE, Buffer.from([0, 101, 0, 31]));
  s.types(win ? 'echo "is $([Console]::WindowHeight) $([Console]::WindowWidth)"' : 'echo "is $(stty size)"'); await until("with this window's size", () => s.text.includes("is 31 101")).catch((e) => { throw new Error(`${e.message} ${says()}`); });
  // each key as fast as it is typed
  const keys = []; for (let i = 0; i < 20; i++) { const t = performance.now(), back = new Promise((r) => s.p.stdout.once("data", r)); s.say(INPUT, "x"); await back; keys.push(performance.now() - t); await sleep(30); }
  keys.sort((x, y) => x - y);
  console.log(`      (a key is on screen after ${keys[10].toFixed(0)} ms, at worst ${keys[19].toFixed(0)})`);
  s.say(STOP, Buffer.from([0]));
  s.types(`sleep 60${win ? ";" : " &&"} echo slept-$((1+1))`); await sleep(600); s.say(STOP, Buffer.from([0]));
  await sleep(300); s.types("echo after-$((2+2))");
  await until("stop stops what runs", () => s.text.includes("after-4") && !s.text.includes("slept-2"), 4000).catch((e) => { throw new Error(`${e.message} ${says()}`); });
  if (win) {
    const t = performance.now(); s.types("1..20000 | % { \"line $_\" }; echo all-$((3+3))");
    await until("much comes to its end", () => s.text.includes("all-6"), 60000);
    ok("(with its last line)", s.text.includes("line 20000"), s.text.slice(-300));
    console.log(`      (20,000 lines in ${((performance.now() - t) / 1000).toFixed(1)} s)`);
  } else {
    const had = s.bytes, t = performance.now(); s.types("head -c 20000000 /dev/zero | tr '\\0' 'a'; echo; echo all-$((3+3))");
    await until("much comes whole", () => s.text.includes("all-6"), 60000);
    ok("(to the last byte)", s.bytes - had >= 20_000_000, s.bytes - had);
    console.log(`      (20 MB in ${((performance.now() - t) / 1000).toFixed(1)} s)`);
  }
  // `tazuna shell` in a terminal of its own
  if (!win) {
    const t = mac.openTerminal(["shell", "pc", pc.repo], 24, 90);
    await until("tazuna shell PC", () => /\$/.test(t.text), 12000);
    t.key("echo $((50+5))\r");
    await until("runs there", () => t.has("55"));
    t.key("exit 3\r");
    await until("and ends as it ended", () => t.ended != null);
    ok("with its exit code", t.ended === 3, t.ended);
    const said = (...a) => new Promise((r) => execFile(path.resolve(exe), ["shell", ...a], { env: mac.env }, (e, _, err) => r(`${e?.code} ${err}`)));
    const [none, server_, piped] = await Promise.all([said(), said("server"), said("PC 1")]);
    ok("which computers there are", /a terminal there\. Your computers: PC 1/.test(none) && /There is no computer "server"\. Yours: PC 1/.test(server_), [none, server_]);
    ok("and it needs a terminal here", /^1 .*needs a terminal here too/s.test(piped), piped);
  }

  // in the terminal: /open and /terminal in the PC's chat
  if (!win) {
    const until = async (what, f, ms = 8000) => { const v = await waits(what, f, ms); if (!v) throw new Error(`stopped at "${what}":\n${t.text}`); return v; };
    const t = mac.openTerminal(["--provider", MODEL.url, "--key-env", MODEL.key_env, "--model", MODEL.model, "--data", "any", "--price", "0,0,0", "--theme", "dark"], 40, 110);
    await until("the Mac's terminal", () => t.has("Stand In"), 20000);
    await t.say("/resume");
    await until("the computers", () => t.has("PC 1"));
    await sleep(200); t.key("\t");
    await until("the PC's chats", () => t.has("Say hello, in the shop") && t.has("They run on PC 1."), 15000);
    t.key("\r");
    await until("one of them", () => t.has("Hello from the stand-in."));
    await t.say("/open report.html");
    await until("a page opens in the browser", () => fs.existsSync(opened) && t.has("report.html is open in your browser, live from PC 1."), 10000);
    ok("the right one", (await (await enter(fs.readFileSync(opened, "utf8").trim())).get("/report.html")).body.includes("<h1>Shop"));
    await t.say("/open");
    await until("what else there is", () => t.has("/open FILE or PORT shows it in your browser") && t.has(String(port)), 20000);
    await t.say("/terminal");
    await until("a terminal there, on the whole screen", () => t.has("exit leads back to the chat."), 10000);
    await sleep(400); t.key("echo $((60+6))\r");
    await until("which works", () => t.has("66"));
    t.key("exit\r");
    await until("and leads back", () => t.has("Hello from the stand-in.") && t.has("for commands") && !t.has("exit leads back"), 10000);
    await t.say("/keys");
    await until("where the keys are tazuna's again", () => t.has("shortcuts") || t.has("ctrl-g"), 5000);
  }

  // taken back there, whatever is open
  w.say({ op: "computers", do: "ours_term", id: MAC, on: false });
  await until("taken back, it ends here", () => s.no && other(m).term === "no");
  // only reading: files, and nothing that runs
  w.say({ op: "computers", do: "ours", id: MAC, may: "read" });
  await until("only reading", () => other(m).may === "read" && other(m).on);
  ok("a page of the folder opens still", (await one(f, { do: "page", dir, file: "report.html" })).ok);
  const r1 = await one(f, { do: "page", server: `localhost:${port}`, path: "/" }), r2 = await one(f, { do: "servers" });
  ok("what runs there does not", !r1.ok && /Read and answer/.test(r1.error) && !r2.servers.length, [r1, r2]);
  const old = await live.get(live.at).catch((e) => ({ code: String(e), body: "" }));
  ok("nor by the address it had", old.code !== 200, [old.code, String(old.body).slice(0, 200)]);
  // the PC goes away: the page says so instead of hanging
  w.p.kill(); process.kill(pc.host());
  await until("the PC is away", () => !other(m).on);
  const t0 = performance.now(), off = await page.get(page.at);
  ok("its page says so", off.code === 502 || off.code === 503 || off.code === 504, [off.code, off.body.toString().slice(0, 300)]);
  console.log(`      (after ${((performance.now() - t0) / 1000).toFixed(1)} s)`);
} catch (e) {
  ok("the check runs through", false, e.stack);
} finally {
  server?.kill(); account.stop();
  await mac.stop(); await pc.stop();
  fs.rmSync(fake, { recursive: true, force: true });
}
console.log(wrong.length ? `${wrong.length} wrong` : "all right");
process.exit(wrong.length ? 1 : 0);
