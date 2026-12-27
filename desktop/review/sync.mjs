// Accounts and usage from two computers, end to end and for nothing: the web app as it is built, its server as `wrangler dev`
// runs it here, two real tazunas with home folders of their own (one as the desktop app runs it, one in a terminal), and a
// browser with a passkey device of its own. A second account has a passkey that opens nothing (no PRF), so its six words do.
// Then how the pages look: contrast, what is cut, narrow and wide, dark and light, Chromium and WebKit. About a minute.
//   npm ci --prefix ../accounts && npm run site:app && npm run site:build && (cd .. && cargo build) && PW=playwright node review/sync.mjs [SHOTS]
import { spawn } from "node:child_process";
import { createRequire } from "node:module";
import { createInterface } from "node:readline";
import fs from "node:fs";
import http from "node:http";
import os from "node:os";
import path from "node:path";
import { MODEL, ok, sleep, stage, until as comes, wrong } from "../../bench/phone_stage.mjs";

const require = createRequire(import.meta.url), pw = require(process.env.PW || "playwright"), audit = require("./audit.cjs"), root = path.resolve(path.dirname(new URL(import.meta.url).pathname), "../.."), shots = process.argv[2], windows = process.platform === "win32";
if (shots) fs.mkdirSync(shots, { recursive: true });
const PORT = 20000 + Math.floor(Math.random() * 20000), SITE = `http://localhost:${PORT}`, EXE = path.join(process.env.CARGO_TARGET_DIR || path.join(root, "target"), `debug/tazuna${windows ? ".exe" : ""}`), began = Date.now(), INVITE = "a-long-random-word";
setTimeout(() => { console.log("too long"); process.exit(1); }, 150_000).unref();
const until = async (what, f, ms = 12_000) => (await comes(what, f, ms)) || (() => { throw new Error(what); })();

// ---- the server
const pc = await stage(EXE, null, { TAZUNA_SYNC: SITE, TAZUNA_NO_UPDATE_CHECK: "1" }), kept = path.join(pc.tmp, "server"), accounts = path.join(root, "accounts");
const server = spawn(process.execPath, [path.join(accounts, "node_modules/wrangler/bin/wrangler.js"), "dev", "--port", String(PORT), "--ip", "127.0.0.1", "--persist-to", kept, "--local-upstream", `localhost:${PORT}`, "--upstream-protocol", "http", "--var", "RP:localhost", "--var", `ORIGINS:${SITE}`, "--var", "ACCOUNTS:1000", "--var", "WHERE:", "--var", "OPEN:", "--var", `INVITE:${INVITE}`, "--var", "LOUD:1"],
  { cwd: accounts, detached: !windows, stdio: ["ignore", process.env.LOG ? "inherit" : "ignore", process.env.LOG ? "inherit" : "ignore"], env: { ...process.env, WRANGLER_SEND_METRICS: "false", CI: "1" } });
const halt = () => { try { if (windows) server.kill(); else process.kill(-server.pid); } catch { /* gone */ } };
process.on("exit", halt);

// ---- two computers with runs in their logs: the same prompt in all of them, which nobody else may ever see
const SECRET = "prompt-nobody-may-see", FOLDER = "folder-nobody-may-see", now = Math.floor(Date.now() / 1000);
const run = (ts, usd, plan, model, more = {}) => ({ ts, id: "x", prompt: SECRET, cost_usd: usd, plan_cost_usd: null, meta: { model, mode: "live", plan, cwd: `/home/me/${FOLDER}`, version: "0.17.0", ...more }, tokens: { input: 100, cache_write: 2000, cache_read: 30_000, output: 400 } });
const logs = { mac: Array.from({ length: 600 }, (_, i) => run(now - i * 7000 - 60, 0.2 + (i % 7) / 10, i % 4 !== 0, ["claude-opus-5-6", "claude-sonnet-5-6", "gpt-6.3"][i % 3])), pc: Array.from({ length: 250 }, (_, i) => run(now - i * 20_000 - 60, 0.31 + (i % 5) / 10, i % 3 === 0, ["claude-opus-5-6", "qwen3.8-flash"][i % 2])) };
const share = (home) => path.join(home, ".local/share/tazuna"), write = (home, rows) => { fs.mkdirSync(share(home), { recursive: true }); fs.writeFileSync(path.join(share(home), "runs.jsonl"), rows.map((r) => JSON.stringify(r)).join("\n") + "\n"); };
const macHome = path.join(pc.tmp, "mac"); write(macHome, logs.mac); write(pc.home, logs.pc);
const midnight = new Date(); midnight.setHours(0, 0, 0, 0); midnight.setDate(midnight.getDate() - 29);
const sum = (...all) => { const s = { plan: 0, paid: 0, n: 0 }; for (const r of all.flat()) if (r.ts * 1000 >= +midnight) { s[r.meta.plan ? "plan" : "paid"] += r.cost_usd; s.n++; } return s; };
const usd = (v) => (v >= 100 ? `$${Math.round(v).toLocaleString("en-US")}` : `$${v.toFixed(2)}`), near = (a, b) => Math.abs(a - b) < 0.005, says = (s) => `your plans covered ${usd(s.plan)} and you paid ${usd(s.paid)}.`;
/** tazuna as the desktop app runs it. */
const mac = { env: { ...pc.env, HOME: macHome, USERPROFILE: macHome }, sync: null, usage: null, seen: [] };
mac.p = spawn(EXE, ["app-server", "--allow-non-git"], { cwd: macHome, env: mac.env, stdio: ["pipe", "pipe", "inherit"] });
createInterface({ input: mac.p.stdout }).on("line", (l) => { const v = JSON.parse(l); if (v.type === "sync") { mac.sync = v; mac.seen.push(v); } if (v.type === "usage") mac.usage = v; if (v.type === "usage_sync") mac.usage = { ...mac.usage, sync: v.sync }; });
mac.say = (v) => mac.p.stdin.write(`${JSON.stringify(v)}\n`);
process.on("exit", () => mac.p.kill());
/** `tazuna sync send`, as it runs after a run. */
const send = (env) => new Promise((yes) => { const t = Date.now(), p = spawn(EXE, ["sync", "send"], { env, stdio: "ignore" }); p.on("exit", (c) => yes([c, Date.now() - t])); });

const chrome = await pw.chromium.launch(), safari = pw.webkit.launch();
/** A browser of its own, with a device that keeps passkeys. `prf`: they open the numbers too. */
async function browser(name, prf = true, look = {}) {
  const cx = await chrome.newContext({ viewport: { width: 1280, height: 900 }, ...look }), p = await cx.newPage(), b = { cx, p, asked: [], name };
  const cdp = await cx.newCDPSession(p); await cdp.send("WebAuthn.enable");
  const { authenticatorId } = await cdp.send("WebAuthn.addVirtualAuthenticator", { options: { protocol: "ctap2", ctap2Version: "ctap2_1", transport: "internal", hasResidentKey: true, hasUserVerification: true, isUserVerified: true, automaticPresenceSimulation: true, hasPrf: prf } });
  b.keys = async () => (await cdp.send("WebAuthn.getCredentials", { authenticatorId })).credentials; b.bring = async (all) => { for (const credential of all) await cdp.send("WebAuthn.addCredential", { authenticatorId, credential }); };
  // (whoever closes the browser's question, once)
  b.refuse = () => p.evaluate(() => { const f = navigator.credentials.create; navigator.credentials.create = () => { navigator.credentials.create = f; return Promise.reject(new DOMException("closed", "NotAllowedError")); }; });
  watch(b);
  return b;
}
function watch(b) {
  b.p.on("request", (r) => { if (r.url().includes("/api/")) b.asked.push(r.url().split("/api/")[1]); });
  b.p.on("pageerror", (e) => ok(`${b.name}: no error in the page`, false, e.message)); b.p.on("console", (m) => { if (m.type() === "error" && !/status of 4\d\d|WebSocket connection/.test(m.text())) ok(`${b.name}: nothing in the console`, false, m.text()); });
  b.h1 = async () => (await b.p.locator("h1").first().textContent({ timeout: 5000 }).catch(() => "")) ?? ""; b.is = (t, ms) => until(`${b.name}: "${t}"`, async () => (await b.h1()).includes(t), ms);
  b.has = (t, ms) => until(`${b.name}: "${t}"`, () => b.p.evaluate((t) => document.body.innerText.replace(/\s+/g, " ").includes(t), t), ms); b.press = (t, n = 0) => b.p.getByRole("button", { name: t, exact: true }).nth(n).click();
  b.go = async (t) => { await b.p.evaluate((t) => { location.hash = t; }, t); await until(`${b.name}: the page ${t}`, () => b.p.evaluate((t) => document.querySelector(".bar [aria-current]")?.getAttribute("href") === `#${t.split("/")[0]}`, t)); };
  b.shot = async (n) => { if (shots) await b.p.screenshot({ path: path.join(shots, `${b.name}-${n}.png`), fullPage: true }); };
}
const sixOf = async (b) => { const n = b.p.locator(".words li"); await until("six words", async () => (await n.count()) === 6); return (await n.allTextContents()).join(" "); };
const linkUp = async (b) => { const n = b.p.locator(".code"); await until("the number", () => n.count()); return n.getAttribute("aria-label"); };

/** The website for everybody, as files at an address of its own. */
const files = path.join(root, "desktop/dist-site"), KIND = { html: "text/html", js: "text/javascript", css: "text/css", woff2: "font/woff2", svg: "image/svg+xml" };
const page = http.createServer((q, a) => { let f = path.join(files, path.normalize(new URL(q.url, "http://x").pathname)); if (f.endsWith(path.sep)) f = path.join(f, "index.html"); if (!f.startsWith(files) || !fs.existsSync(f)) return a.writeHead(404).end(); a.writeHead(200, { "Content-Type": KIND[f.split(".").at(-1)] ?? "application/octet-stream" }).end(fs.readFileSync(f)); });
await new Promise((yes) => page.listen(0, "127.0.0.1", yes)); page.unref(); const PAGE = `http://localhost:${page.address().port}`;

/** The first account: a Mac, a PC, and all that can be done. */
async function main() {
  const b = await browser("page"), { p } = b;
  await p.goto(`${SITE}/`); await b.is("Sign in");
  ok("a stranger's visit asks the server nothing", b.asked.length === 0, b.asked);
  await b.shot("door"); await b.press("Continue with a passkey"); await b.has("No passkey was used.");
  await p.reload(); await b.has("New accounts are not open to everyone yet."); ok("nobody is asked to make one before that", (await p.getByText("New here? Make an account").count()) === 0); await p.goto(`${SITE}/#invite/${INVITE}`); await b.has("You are invited"); ok("the invitation is out of the address", !p.url().includes(INVITE), p.url());
  await b.refuse(); await b.press("New here? Make an account"); await b.has("No passkey was used.");
  await b.press("New here? Make an account"); await b.is("Nothing here yet"); await b.shot("first");

  // the Mac, by its code
  mac.say({ op: "sync", do: "link" }); const code = (await until("a code", () => mac.sync?.code?.code)); await until("the computer hears that new accounts are not open", () => mac.sync?.closed === true);
  ok("nothing runs on a computer before it is linked", !fs.existsSync(path.join(share(macHome), "sync/sync.json")));
  await p.fill(".link input", "0O1I"); await p.fill(".link input", "ABCD000O"); await b.has("That is not a code of tazuna's.");
  await p.fill(".link input", "ZZZZ9999"); await b.has("No computer shows this code.");
  // (its beginning is right, the rest is a guess)
  const guess = code.slice(0, 4) + (code.endsWith("2222") ? "3333" : "2222"); await p.fill(".link input", guess); await b.has("That was not the whole code. The computer shows a new one now.");
  const second = await until("a new code after a wrong one", () => mac.sync?.code?.code !== code && !mac.sync.asks && mac.sync?.code?.code);
  await p.fill(".link input", second.toLowerCase()); let number = await linkUp(b); await until("tazuna asks", () => mac.sync.asks); ok("both show one number", number === mac.sync.asks.number && mac.sync.asks.name.startsWith("Chrome on "), [number, mac.sync.asks]);
  await sleep(500); await b.shot("number"); const tall = () => p.evaluate(() => document.querySelector(".link").offsetHeight), was = await tall(); await b.press("It is different"); await b.has("Nothing was linked."); const third = await until("and another after that", () => mac.sync?.code?.code !== second && !mac.sync.asks && mac.sync?.code?.code);
  ok("nothing was handed over", !fs.existsSync(path.join(share(macHome), "sync/sync.json")));
  // the browser says yes, the computer no: whoever sits in between could have made up the browser
  const keptHere = () => fs.existsSync(path.join(share(macHome), "sync/sync.json")), asksMac = () => until("tazuna asks", () => mac.sync.asks);
  await p.fill(".link input", third); await linkUp(b); await asksMac(); ok("an enter says no yes", await p.evaluate(() => document.activeElement.tagName !== "BUTTON")); await b.press("It is the same"); await b.has("Now say so in tazuna too"); await sleep(600); await b.shot("waits"); ok("the box stays as it is while it waits", (await tall()) === was, [await tall(), was]); ok("no key is taken before somebody said yes at the computer", !keptHere() && !!mac.sync.asks);
  mac.say({ op: "sync", do: "no" }); await b.has("Nothing was linked: that computer went away, or somebody there said"); const fourth = await until("another code after a no there", () => mac.sync?.code?.code !== third && !mac.sync.asks && mac.sync?.code?.code);
  ok("and the computer is not left in the list", !keptHere() && (await p.evaluate(() => fetch("/api/all", { method: "POST", headers: { "Content-Type": "application/json" }, body: "{}" }).then((r) => r.json()))).computers.length === 0);
  // the computer first, then the browser
  await p.fill(".link input", fourth); number = await linkUp(b); await asksMac(); mac.say({ op: "sync", do: "yes" }); await until("it waits for the browser", () => mac.sync.asks?.same); await sleep(300); ok("nor before somebody said yes in the browser", !keptHere()); await b.press("It is the same");
  const one = sum(logs.mac); await b.is(says(one), 20_000); await until("the Mac knows it is linked", () => mac.sync.on && mac.sync.computers.length === 1);
  ok("tazuna counts the same", near(mac.sync.computers[0].plan, one.plan) && near(mac.sync.computers[0].paid, one.paid) && mac.sync.computers[0].runs === one.n, [mac.sync.computers[0], one]);
  if (!windows) ok("the key is this user's file alone", (fs.statSync(path.join(share(macHome), "sync/sync.json")).mode & 0o77) === 0);

  // the PC, from its terminal: enter opens the page with the code
  const t = pc.openTerminal(["--provider", MODEL.url, "--key-env", MODEL.key_env, "--model", MODEL.model, "--data", "any", "--price", "0,0,0"], 40, 100);
  await until("the terminal is up", () => t.has("Stand In"), 25_000); await sleep(300); await t.say("/sync");
  const link = await until("a code in the terminal", () => /\b([A-HJ-NP-Z2-9]{4}) ([A-HJ-NP-Z2-9]{4})\b/.exec(t.flat())); if (shots) await t.page(path.join(shots, "terminal-code.html"));
  t.key("c"); const url = await until("c copies the link", () => fs.existsSync(path.join(pc.tmp, "clip")) && fs.readFileSync(path.join(pc.tmp, "clip"), "utf8")); ok("the link is this code's", url === `${SITE}/#link/${link[1]}${link[2]}`, url);
  await p.goto(url); number = await linkUp(b); ok("the code is out of the address", !p.url().includes("link/"), p.url()); await until("the terminal shows the number", () => t.has(number)); if (shots) await t.page(path.join(shots, "terminal-number.html"));
  await b.press("It is the same"); await b.has("Now say so in tazuna too"); t.key("\r"); await sleep(400); ok("an enter says no yes in the terminal either", t.has(number) && !fs.existsSync(path.join(share(pc.home), "sync/sync.json"))); t.key("y"); await b.is("Two computers send their numbers here.", 20_000);
  const both = sum(logs.mac, logs.pc); await b.go("usage"); await b.is(says(both)); await until("the terminal has both", () => t.has(`covered ${usd(both.plan)} and you paid ${usd(both.paid)}`)); if (shots) await t.page(path.join(shots, "terminal-both.html"));
  await p.getByRole("radio", { name: /./ }).nth(4).click(); await b.is(says(sum(logs.mac))); await p.getByRole("radio", { name: "All computers" }).click();

  // the Mac's own usage page hears of the PC, and what is new goes out by itself
  logs.mac.unshift(run(now - 30, 7, true, "claude-opus-5-6")); write(macHome, logs.mac);
  const [left, ms] = await send(mac.env); ok("what is new is sent", left === 0, left); const three = sum(logs.mac, logs.pc);
  const before = b.asked.length, answers = []; p.on("response", async (r) => { if (r.url().endsWith("/api/all")) answers.push((await r.json().catch(() => ({}))).records?.length); });
  await p.reload(); await b.is(says(three)); ok("a visit asks once, and gets only what is new", b.asked.length === before + 1 && answers[0] === 1, [b.asked.slice(before), answers]);
  mac.say({ op: "usage", since: 0 }); const u = await until("the usage page's rows", () => mac.usage?.sync?.others?.[0]?.rows?.length && mac.usage), rows = u.sync.others[0].rows.filter((r) => r[0] * 1000 >= +midnight);
  ok("the desktop app has the PC's", u.sync.others.length === 1 && near(rows.reduce((n, r) => n + r[4], 0), sum(logs.pc).plan + sum(logs.pc).paid), u.sync.others[0]);

  // the recovery key, a second browser, a second passkey
  await b.go("account"); await b.press("Make one"); const words = await sixOf(b); await b.shot("words"); await b.press("I have written them down"); await b.has("Made today.");
  const c = await browser("second"), typed = words.split(" ").map((w) => w.slice(0, 4)).join(" "); await c.p.goto(`${SITE}/`); await c.press("No passkey at hand? Use your recovery key");
  await c.p.fill("textarea", "apple tazuna"); await c.press("Open my account"); await c.has("\"tazuna\" is not one of the words."); await c.p.fill("textarea", `  ${typed.toUpperCase()}\n`); await c.press("Open my account"); await c.is(says(three));
  await c.go("account"); await c.press("Add a passkey"); await until("two passkeys", async () => (await c.p.getByRole("button", { name: "Remove", exact: true }).count()) === 2); await c.shot("account");
  await c.press("Sign out"); await c.is("Sign in"); await c.press("Continue with a passkey"); await c.is(says(three));
  await p.reload(); await b.is("No email"); await b.shot("account"); const file = p.waitForEvent("download"); await b.press("Download"); const all = JSON.parse(fs.readFileSync(await (await file).path(), "utf8")); ok("all of it to take along", all.computers.length === 2 && near(all.computers.flatMap((x) => x.hours).reduce((n, h) => n + h.cost, 0), [...logs.mac, ...logs.pc].reduce((n, r) => n + r.cost_usd, 0)), all.computers.map((x) => x.name));
  await b.go("privacy"); await b.shot("privacy"); await looks(words, three);

  // what the server keeps, all of it (not what `wrangler dev` notes for itself: each request with the browser's name, "Macintosh". A Wi-Fi may call this computer "Mac")
  const stored = fs.readdirSync(kept, { recursive: true, withFileTypes: true }).filter((f) => f.isFile() && !f.parentPath.includes("observability")).map((f) => fs.readFileSync(path.join(f.parentPath, f.name))), whole = Buffer.concat(stored), secrets = [SECRET, FOLDER, "opus", "qwen", "macOS", ...[os.hostname().split(".")[0]].filter((n) => n.length > 4), mac.sync.computers[0].name, words.split(" ").slice(0, 2).join(" "), JSON.parse(fs.readFileSync(path.join(share(macHome), "sync/sync.json"))).k];
  ok("the server has nothing that can be read", whole.length > 100_000 && !secrets.some((s) => whole.includes(s)), [whole.length, secrets.filter((s) => whole.includes(s)).length]);

  // unlinking from the page, from the terminal, and all of it gone
  await b.go("computers"); await b.shot("computers"); const first = p.locator(".computers > li").first(); await first.getByRole("button", { name: "Unlink" }).click(); await first.locator(".sure .bad").click(); await b.is("One computer sends its numbers here."); await b.has("Sends nothing");
  await send(mac.env); mac.say({ op: "sync", do: "look" }); await until("the Mac hears it", () => mac.sync.on === false && mac.sync.ended); ok("and forgets the key and the others", !["sync.json", "others.json"].some((f) => fs.existsSync(path.join(share(macHome), "sync", f))), mac.sync);
  // linked again, its old numbers do not count twice
  mac.say({ op: "sync", do: "link" }); const again = await until("a code to link it again", () => mac.sync?.code?.code); await b.press("Link a computer"); await p.fill(".link input", again); await linkUp(b); await asksMac(); mac.say({ op: "sync", do: "yes" }); await b.press("It is the same");
  await b.is("Two computers send their numbers here.", 20_000); await until("the old copy goes by itself", async () => (await p.locator(".computers > li").count()) === 2); await b.go("usage"); await b.is(says(three)); await b.go("computers");
  mac.say({ op: "sync", do: "unlink" }); await until("the Mac unlinks itself", () => !keptHere()); await p.reload(); await b.is("One computer sends its numbers here."); const macRow = p.locator(".computers > li.gone"); await macRow.getByRole("button", { name: "Delete its numbers" }).click(); await macRow.locator(".sure .bad").click(); await until("one is left", async () => (await p.locator(".computers > li").count()) === 1); await b.go("usage"); await b.is(says(sum(logs.pc)));
  t.key("s"); await until("the terminal is alone", () => !t.has(usd(three.plan)) && t.has(`covered ${usd(sum(logs.pc).plan)}`)); t.key("u"); await until("it asks", () => t.has("Press u again to unlink")); if (shots) await t.page(path.join(shots, "terminal-unlink.html")); t.key("u"); await until("unlinked in the terminal", () => !fs.existsSync(path.join(share(pc.home), "sync/sync.json"))); await p.reload(); await b.go("computers"); await b.is("No computer sends its numbers here.");
  await b.go("account"); await b.press("Delete"); await b.press("Delete everything"); await b.is("Sign in"); await b.has("Everything is deleted."); ok("the browser took the passkey off its list", (await b.keys()).length === 0);
  await c.p.reload(); await c.is("Sign in"); await c.press("Continue with a passkey"); await c.has("This passkey opens no account here.");
  return ms;
}

/** Whose passkey has no secret of its own: its six words come first, and open it in a new browser. */
async function plain() {
  const b = await browser("plain", false); await b.p.goto(`${SITE}/#invite/${INVITE}`); await b.has("You are invited"); /* (tazuna opens a page of its own) */ await b.p.goto("about:blank"); await b.p.goto(`${SITE}/you/#link/ABCDEFGH`); /* (its address of the first day leads on, with what is behind the #) */ await b.has("To link your computer, sign in or make an account."); await b.press("New here? Make an account"); await b.is("write down your recovery key"); await b.shot("must");
  const words = await sixOf(b); await b.press("I have written them down"); await b.is("Link your first computer."); await b.p.reload(); await b.is("Nothing here yet");
  const c = await browser("sealed", false); await c.bring(await b.keys()); await c.p.goto(`${SITE}/`); await c.press("Continue with a passkey"); await c.is("Almost in"); await c.shot("almost"); await c.p.reload(); await c.is("Almost in");
  await c.p.fill("textarea", words); await c.p.keyboard.press("Enter"); await c.is("Nothing here yet"); await c.p.reload(); await c.is("Nothing here yet");
}

/** Every page of the first account, and the legal one, narrow and wide, dark and light, in WebKit (the rest above ran in Chromium). */
async function looks(words, s) {
  const w = await safari, cx = await w.newContext({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true, deviceScaleFactor: 2 }), b = { cx, p: await cx.newPage(), asked: [], name: "webkit" }; watch(b);
  await b.p.goto(`${SITE}/`); await b.is("Sign in"); await b.shot("door"); await b.press("No passkey at hand? Use your recovery key"); await b.p.fill("textarea", words); await b.press("Open my account"); await b.is(says(s));
  const seen = async (at, name) => {
    const a = await b.p.evaluate(audit), low = Object.entries(a.contrast).filter(([k]) => !/^rgba\(0, 0, 0, 0\)/.test(k));
    ok(`${at}: read easily, nothing cut, nothing wider than the window`, !low.length && !a.clipped.length && !a.unreadable.length && !a.overflowX, { low, clipped: a.clipped, unreadable: a.unreadable, wide: a.overflowX }); if (shots) await b.p.screenshot({ path: path.join(shots, `look-${name}.png`), fullPage: true });
  };
  for (const light of [false, true]) {
    if (light) await b.press("Switch between dark and light");
    for (const [width, height] of [[390, 844], [1280, 900]]) for (const t of ["usage", "computers", "privacy", "account"]) {
      await b.p.setViewportSize({ width, height }); await b.go(t); await sleep(500);
      await seen(`${t}, ${width} wide, ${light ? "light" : "dark"}`, `${t}-${width}-${light ? "light" : "dark"}`);
    }
    await b.p.goto(`${PAGE}/legal/`); if (light) await b.p.evaluate(() => { document.documentElement.dataset.look = "light"; }); await seen(`legal, ${light ? "light" : "dark"}`, `legal-${light ? "light" : "dark"}`); await b.p.goBack(); await b.is("No email");
  }
}

try {
  await until("the server is up", () => fetch(`${SITE}/.well-known/webauthn`).then((r) => r.ok, () => false), 40_000);
  const [ms] = await Promise.all([main(), plain()]); console.log(`a send took ${ms} ms`);
} catch (e) { ok(e.message, false, e.stack.split("\n").slice(1, 4).join(" ")); if (shots) for (const [i, cx] of chrome.contexts().entries()) for (const p of cx.pages()) await p.screenshot({ path: path.join(shots, `last-${i}.png`) }).catch(() => {}); }
await Promise.all([chrome.close(), safari.then((s) => s.close())]); mac.p.kill(); halt(); await pc.stop();
console.log(wrong.length ? `${wrong.length} wrong` : "all right", `(${Math.round((Date.now() - began) / 1000)} s)`);
process.exit(wrong.length ? 1 : 0);
