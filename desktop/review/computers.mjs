// The desktop window on two computers, for nothing: each a home folder of its own with the real core and host
// (bench/phone_stage.mjs), its window in a browser. One asks to see the other's chats, both show a number, the user says yes
// there; then the list, a chat at work, a question, a new chat, the search, a name, the settings, and the other one going away
// and coming back. SHOTS: a folder for pictures, light and dark.
//   npx vite build --outDir DIST && (cd .. && cargo build) && PW=playwright node review/computers.mjs DIST [SHOTS] [tazuna]
import { spawn } from "node:child_process";
import { createRequire } from "node:module";
import { createServer } from "node:http";
import { createInterface } from "node:readline";
import fs from "node:fs";
import path from "node:path";
import { accountServer, MODEL, ok, pictures, PLAY, sleep, stage, until as waits, wrong } from "../../bench/phone_stage.mjs";

const require = createRequire(import.meta.url), pw = require(process.env.PW || "playwright"), audit = require("./audit.cjs");
const [dist, shots, exe = "../target/debug/tazuna"] = process.argv.slice(2);
if (!dist) throw new Error("the built page first: npx vite build --outDir DIST");
if (shots) fs.mkdirSync(shots, { recursive: true });
setTimeout(() => { console.log("too long"); process.exit(1); }, 150_000).unref();
const until = async (what, f, ms = 10_000) => { const v = await waits(what, f, ms); if (!v) throw new Error(`stopped at "${what}"`); return v; };
const TYPES = { ".html": "text/html; charset=utf-8", ".js": "text/javascript", ".css": "text/css", ".svg": "image/svg+xml", ".woff2": "font/woff2" };

/** The shell's part (src-tauri/src/main.rs `start`, `op`, `send`…) over HTTP, for one computer's window. */
async function shell(s) {
  const kids = new Map(), ears = new Set(), refused = [], emit = (ev) => ears.forEach((r) => r.write(`data: ${JSON.stringify(ev)}\n\n`));
  // (what its Browser tab was sent to, and the page as the shell tells it)
  let front; const opened = [], page = (url, tid = front) => { front = tid; emit({ event: "tazuna-browser", payload: { tid, page: { url, title: "Shop", loading: false, failed: "", back: false, forward: false, holder: "you", doing: "", size: "fit", picking: false, picks: [], servers: [], lately: [], sites: [], been: [] } } }); };
  const say = (tid, v) => { if (!kids.has(tid)) throw "that conversation is not running"; kids.get(tid).stdin.write(`${JSON.stringify(v)}\n`); };
  const stop = (tid) => { const k = kids.get(tid); kids.delete(tid); k?.stdin.end('{"op":"quit"}\n'); };
  const T = {
    start: ({ tid, cwd, profile, savedModel }) => {
      stop(tid);
      const far = cwd?.startsWith("@") ? cwd : null, k = spawn(path.resolve(exe), ["app-server", "--allow-non-git", ...(profile ? ["--profile", profile] : [])], { cwd: far ? s.home : cwd ?? s.home, env: { ...s.env, TAZUNA_NO_UPDATE_CHECK: "1", ...(far && { TAZUNA_FAR: far }) }, stdio: ["pipe", "pipe", "inherit"] });
      kids.set(tid, k);
      if (savedModel && !far) say(tid, { op: "model", restore: true, ...savedModel });
      createInterface({ input: k.stdout }).on("line", (l) => emit({ event: "tazuna-view", payload: { tid, msg: JSON.parse(l) } }));
      k.on("exit", () => kids.get(tid) === k && emit({ event: "tazuna-exit", payload: tid }));
      return far ?? cwd ?? s.home;
    },
    op: ({ tid, msg }) => say(tid, msg), send: ({ tid, text, agent, draft }) => say(tid, { op: "send", text, agent, draft }), interrupt: ({ tid }) => say(tid, { op: "interrupt" }), stop: ({ tid }) => stop(tid),
    browser: ({ tid, msg }) => { if (msg.do === "go") { opened.push({ in: "tab", url: msg.url }); page(msg.url, tid); } }, open_link: ({ url }) => { opened.push({ in: "outside", url }); },
    widgets_list: () => [], pick_files: () => [], open_apps: () => ["files", "vscode"], "plugin:app|version": () => "0.22.0", git_branch: ({ path: p }) => { if (p.startsWith("@")) throw `asked this computer for ${p}`; return "main"; },
  };
  const server = createServer(async (q, r) => {
    const u = q.url.split("?")[0];
    if (u === "/events") { r.writeHead(200, { "content-type": "text/event-stream" }); ears.add(r); return q.on("close", () => ears.delete(r)); }
    if (q.method === "POST") {
      let b = ""; for await (const c of q) b += c;
      const { cmd, args } = JSON.parse(b), at = JSON.stringify(args ?? {});
      // (a folder of the other computer's in the hands of this one's system)
      if (cmd !== "start" && cmd !== "op" && at.includes('"@')) refused.push(`${cmd} ${at.slice(0, 200)}`);
      try { r.end(JSON.stringify({ ok: (await T[cmd]?.(args ?? {})) ?? null })); } catch (e) { r.end(JSON.stringify({ err: String(e) })); }
      return;
    }
    const f = path.join(dist, u === "/" ? "index.html" : path.normalize(u));
    if (!fs.existsSync(f)) { r.writeHead(404); return r.end(); }
    r.writeHead(200, { "content-type": TYPES[path.extname(f)] ?? "application/octet-stream" }); r.end(fs.readFileSync(f));
  });
  await new Promise((r) => server.listen(0, "127.0.0.1", r));
  return { url: `http://127.0.0.1:${server.address().port}/`, refused, opened, page, menu: (id) => emit({ event: "menu", payload: id }), end: () => { for (const t of [...kids.keys()]) stop(t); server.closeAllConnections(); server.close(); } };
}
const inPage = ([projects, theme]) => {
  Object.defineProperty(navigator, "userAgent", { get: () => "Mozilla/5.0 (X11; Linux x86_64) Chrome/140" });
  if (!localStorage.getItem("tazuna.setup")) { localStorage.setItem("tazuna.setup", "1"); localStorage.setItem("tazuna.projects", JSON.stringify(projects)); localStorage.setItem("tazuna.theme", theme); localStorage.setItem("tazuna.sidebar", "full"); /* (the chats are found by their rows) */ }
  const h = {}, cbs = {}; let n = 0;
  new EventSource("/events").onmessage = (e) => { const ev = JSON.parse(e.data); for (const id of h[ev.event] || []) cbs[id]({ event: ev.event, id: 1, payload: ev.payload }); };
  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} };
  window.__TAURI_INTERNALS__ = { metadata: { currentWindow: { label: "main" }, currentWebview: { label: "main", windowLabel: "main" } }, transformCallback: (cb) => ((cbs[++n] = cb), n),
    async invoke(cmd, args) { if (cmd === "plugin:event|listen") { (h[args.event] ??= []).push(args.handler); return n; } const r = await (await fetch("/", { method: "POST", body: JSON.stringify({ cmd, args }) })).json(); if (r.err) throw r.err; return r.ok; } };
};

const account = await accountServer(), web = { TAZUNA_SYNC: account.url };
const mac = await stage(exe, null, { ...web, TAZUNA_COMPUTER: "Alex's MacBook Pro", VLLM_API_KEY: "the-mac" }, "site"), pc = await stage(exe, null, { ...web, TAZUNA_COMPUTER: "PC 1" }, "shop");
account.link(pc); account.link(mac); pictures(pc.repo);
const browser = await pw.chromium.launch(), here = [], errors = [];
const windowOf = async (s, name, theme) => {
  const sh = await shell(s), c = await browser.newContext({ viewport: { width: 1280, height: 820 }, colorScheme: theme, deviceScaleFactor: 2 });
  await c.addInitScript(inPage, [[s.repo], theme]);
  const p = await c.newPage(); let shut = false; p.on("pageerror", (e) => shut || errors.push(`${name}: ${e}`)); p.on("console", (m) => shut || m.type() === "error" && errors.push(`${name}: ${m.text()}`));
  await p.goto(sh.url); here.push(sh);
  const w = { p, sh, shut: () => { shut = true; sh.end(); }, side: p.locator("aside[aria-label=Conversations]"), box: p.getByRole("textbox", { name: "Message", exact: true }) };
  w.has = (t, o) => p.getByText(t, o).first().isVisible();
  w.say = async (t) => { await w.box.fill(t); await w.box.press("Enter"); };
  w.shot = async (n) => { if (!shots) return; await sleep(350); await p.screenshot({ path: path.join(shots, `${n}.png`) }); };
  w.look = async (n) => { await sleep(350); const a = await p.evaluate(audit); ok(`${n}: nothing is cut or too pale`, !a.overflowX && !Object.keys(a.contrast).length && !(a.unreadable ?? []).length, { contrast: a.contrast, unreadable: a.unreadable, wide: a.overflowX }); await w.shot(n); };
  return w;
};

try {
  // (the Mac said who it is; a conversation on the PC from before)
  const first = mac.openWindow(); await until("the Mac's core", () => first.view); first.say({ op: "sync", do: "send" }); await until("it is linked", () => account.all.every((c) => c.about) || account.all[1].about);
  // (and a chat of its own, by its ID: src/recall.rs `handle`)
  first.say({ op: "model", ...MODEL }); first.say({ op: "send", text: "Say hello on the Mac" }); await until("a chat on the Mac", () => first.blocks.at(-1)?.kind === "done" && first.view.session_id, 20_000);
  const mine = (() => { let h = 0xcbf29ce484222325n; for (const b of Buffer.from(first.view.session_id)) h = ((h ^ BigInt(b)) * 0x100000001b3n) & 0xffffffffffffffffn; return [0, 1, 2, 3, 4].map((i) => "abcdefghijkmnpqrstuvwxyz23456789"[Number((h >> BigInt(i * 5)) & 31n)]).join(""); })();
  first.p.kill();
  const w = pc.openWindow(); await until("the PC's core", () => w.view);
  w.say({ op: "model", ...MODEL }); w.say({ op: "mode", mode: "auto" }); w.say({ op: "send", text: "The retry test fails about one time in ten. RETRY" });
  await until("a conversation from before", () => w.blocks.at(-1)?.kind === "done", 20_000); w.p.kill();
  const m = await windowOf(mac, "Mac", "dark"), q = await windowOf(pc, "PC", "light");
  const tab = m.side.getByRole("tab", { name: /^PC 1/ });
  await until("the Mac's window lists the PC", () => tab.isVisible(), 30_000);
  await m.shot("1-here");
  await tab.click();
  await until("and says how to see its chats", () => m.has("See PC 1's chats here"));
  await until("it can be asked", () => m.side.getByRole("button", { name: "Ask PC 1" }).isEnabled(), 30_000);
  await m.look("2-not-shared");
  await m.side.getByRole("button", { name: "Ask PC 1" }).click();
  const dialog = q.p.getByRole("alertdialog");
  await until("the PC's window asks", () => dialog.isVisible());
  const number = /\d{3} \d{3}/.exec(await dialog.innerText())?.[0];
  await until("both show one number", async () => number && (await m.side.innerText()).includes(number));
  ok("no key says yes by itself", !(await q.p.evaluate(() => document.activeElement?.textContent?.startsWith("Yes"))));
  await q.look("3-asked"); await m.shot("3-asks");
  await dialog.getByRole("button", { name: "Yes, show them" }).click();
  await until("the chats of the PC are listed", () => m.side.getByText("The retry test fails", { exact: false }).first().isVisible(), 15_000);
  await until("and the question is gone", async () => !(await dialog.isVisible()));
  await m.look("4-list");
  await m.side.getByText("The retry test fails", { exact: false }).first().click();
  await until("the chat is there", () => m.has("It passed 200 times in a row."));
  await m.look("5-chat");
  // its links open in the Browser tab: "localhost" is the PC, by an address of its own here; with Ctrl held in the user's own
  // browser. (The page itself: ../../bench/browser/window/far.mjs)
  const shop = createServer((r1, r2) => r2.end(`<title>Shop</title>${r1.url} ${r1.headers.host}`)); await new Promise((r) => shop.listen(0, "127.0.0.1", r)); const at = shop.address().port;
  PLAY.LINKS = [[], `It runs at http://localhost:${at}/cart?a=1 now, as [the docs](https://example.com/docs) say.`];
  await m.say("LINKS please"); const link = (t) => m.p.locator("[data-msg] a", { hasText: t }).last(); await until("an answer with links", () => link("the docs").isVisible(), 20_000);
  ok("a link says where it leads", /localhost.*\nOpens in the Browser tab, live from PC 1\. Ctrl\+click: in your own browser$/s.test(await link("localhost").getAttribute("title")) && /docs\nOpens in the Browser tab\. Ctrl/.test(await link("the docs").getAttribute("title")), [await link("localhost").getAttribute("title"), await link("the docs").getAttribute("title")]);
  const went = () => m.sh.opened.splice(0), one = async (what, f) => { went(); await f(); let got; await until(what, () => (got = went())[0], 9000); return got; };
  const tabOpen = () => m.p.getByRole("textbox", { name: "Address" }).isVisible(), away = async () => { m.sh.menu("browser"); await until("the tab is put away", async () => !(await tabOpen())); }; // (at this width it lies over the chat)
  const [here1] = await one("the shop there opens", () => link("localhost").click()), inTab = new URL(here1.url);
  ok("in the Browser tab", here1.in === "tab" && (await tabOpen()), here1); ok("from the PC, not from here", inTab.hostname === "localhost" && inTab.port !== String(at), here1);
  const r1 = await fetch(here1.url, { redirect: "manual" }), page1 = await (await fetch(new URL(r1.headers.get("location"), here1.url), { headers: { cookie: r1.headers.get("set-cookie").split(";")[0] } })).text();
  ok("the very page", page1.includes("/cart?a=1 "), page1);
  await away(); const [own] = await one("with Ctrl held", () => link("localhost").click({ modifiers: [process.platform === "darwin" ? "Meta" : "Control"] })); ok("in the user's own browser, from the PC too", own.in === "outside" && new URL(own.url).port === inTab.port, own);
  const [web1] = await one("a web page", () => link("the docs").click()); ok("a web page opens in the tab as it is", web1.in === "tab" && web1.url === "https://example.com/docs" && (await tabOpen()), web1);
  await away(); const [web2] = await one("a web page outside", () => link("the docs").click({ modifiers: [process.platform === "darwin" ? "Meta" : "Control"] })); ok("or in the user's own browser", web2.in === "outside" && web2.url === "https://example.com/docs", web2);
  // a page there that leads to another address of "localhost" (the shell says where the page is now)
  went(); m.sh.page(`http://localhost:${at}/next`); let after; await until("a link on the page is followed there", () => (after = went())[0], 9000); ok("to the PC as well", after[0].in === "tab" && new URL(after[0].url).port === inTab.port, after);
  m.sh.page(after[0].url); await sleep(500); ok("once", !went().length); shop.close();
  // what only works beside a chat's own files is not offered
  const offered = async () => { await m.p.keyboard.press("Control+k"); const d = m.p.getByRole("dialog"); await d.waitFor(); const t = await d.innerText(); await m.p.keyboard.press("Escape"); await until("the palette is gone", async () => !(await m.p.locator("[aria-modal=true]").count())); return t; };
  const there = await offered(), only = ["Commit…", "Side chat", "Try on several models", "New conversation in a worktree", "Create a panel", "Never asks"];
  ok("the palette has what can be done there alone", only.every((x) => !there.includes(x)) && ["Review uncommitted changes", "Open the terminal", "Open the browser"].every((x) => there.includes(x)), only.filter((x) => there.includes(x)));
  ok("and the header", !(await m.p.getByRole("button", { name: /^Side chat/ }).count()));
  // the PC's terminal: asked for, a word of its own on the PC, and no is no (the shell itself, and a page of the PC's:
  // ../../bench/browser/window/far.mjs, in the real window)
  m.sh.menu("terminal"); await until("the terminal is asked for first", () => m.has("That goes further than its chats", { exact: false })); await m.look("5-terminal");
  await m.p.getByRole("button", { name: "Ask PC 1" }).click(); await until("the PC's window asks for the terminal", () => dialog.isVisible() && dialog.innerText().then((t) => /terminal here\?/.test(t)));
  ok("no key says yes to it by itself", !(await q.p.evaluate(() => document.activeElement?.textContent?.startsWith("Yes")))); await until("the Mac says where to say yes", () => m.has("Say yes on PC 1")); await q.look("5-terminal-asked"); await m.look("5-terminal-asks");
  await dialog.getByRole("button", { name: /^No/ }).click(); await until("a no is said", () => m.has("Ask PC 1") ); await m.look("5-terminal-no"); m.sh.menu("terminal"); await until("and it folds away", async () => !(await m.has("That goes further than its chats", { exact: false })));
  // an ID of the Mac's own means nothing to the agent on the PC: it stays as written, and the box says why
  await m.box.fill(`Do it as in chat ${mine}`); await until("the box says where that chat is", () => m.has(`Chat ${mine} is on this computer, not on PC 1`));
  ok("and leaves the ID", (await m.box.inputValue()) === `Do it as in chat ${mine}`, await m.box.inputValue()); await m.look("5-named"); await m.box.fill("");
  // answered from the Mac
  await m.say("LONG please");
  await until("a message stands there at once", () => m.p.getByText("LONG please").last().isVisible(), 1000);
  await until("and is answered", () => m.has("word399"), 20_000);
  await until("the PC's list has it at work or done", async () => (await q.side.innerText()).includes("The retry test fails"));
  // the pictures of an answer come from there, and the changes in that folder
  await m.say("SHOWN please");
  await until("a picture of the PC's stands in the answer", () => m.p.evaluate(() => [...document.querySelectorAll("[data-pic] img, img[data-pic]")].some((i) => i.naturalWidth > 0)), 20_000);
  await m.look("5-picture");
  const bell = m.p.locator('[data-sound="shots/bell.wav"]'); await bell.scrollIntoViewIfNeeded(); await until("a sound of the PC's too", () => bell.getByRole("button", { name: "Play", exact: true }).isEnabled(), 15_000);
  await bell.getByRole("button", { name: "Play", exact: true }).click(); await until("and it plays here", async () => Number(await bell.getByRole("slider").getAttribute("aria-valuenow")) > 0.1); await m.look("5-sound");
  m.sh.menu("review"); await until("its uncommitted changes", () => m.has("retry.ts", { exact: false }), 15_000);
  await m.look("5-review"); ok("nothing is staged from here", !(await m.p.getByRole("button", { name: /^(Stage|Revert|Commit)/ }).count())); await m.p.keyboard.press("Escape");
  // a new one there
  await m.side.getByRole("button", { name: /New chat/ }).first().click();
  await until("a new chat on the PC", () => m.has("on PC 1", { exact: false }));
  await until("on the model of the PC", async () => /with Stand In/.test(await m.p.locator("main, body").first().innerText()) && !(await m.p.locator(".tz-soon").count()));
  await m.look("6-new");
  await m.say("Say hello from the Mac");
  await until("which answers", () => m.has("Hello from the stand-in."), 30_000);
  await until("and is listed", async () => (await m.side.innerText()).includes("Say hello from the Mac"));
  // the search
  await m.p.keyboard.press("Control+k"); await m.p.keyboard.type("retry test fails");
  await m.p.keyboard.press("Tab");
  await until("the search finds the PC's", () => m.p.getByRole("dialog").getByText("retry test fails", { exact: false }).first().isVisible());
  await m.look("7-search"); await m.p.keyboard.press("Escape");
  // the settings of both
  for (const [x, n] of [[m, "8-settings-mac"], [q, "8-settings-pc"]]) {
    await x.p.keyboard.press("Control+,"); await x.p.getByRole("button", { name: "Sync", exact: true }).or(x.p.getByRole("tab", { name: "Sync", exact: true })).first().click();
    await until("the settings say what is shown", () => x.has("chats on", { exact: false })); await x.look(n); await x.p.keyboard.press("Escape");
  }
  // the PC goes away, and is back
  q.shut(); process.kill(pc.host());
  await until("the Mac says that it is offline", () => m.has("PC 1 is offline", { exact: false }), 15_000);
  await m.look("9-away");
  const q2 = await windowOf(pc, "PC", "light");
  await until("and is back", async () => !(await m.has("PC 1 is offline", { exact: false })) && (await m.box.isVisible()), 30_000);
  await m.say("And once more"); await until("the chat begun from here goes on there", async () => (await m.p.getByText("Hello from the stand-in.").count()) > 1, 30_000);
  ok("under its own name", !(await m.has("no longer", { exact: false })));
  // taken back there
  await q2.p.keyboard.press("Control+,"); await q2.p.getByRole("button", { name: "Sync", exact: true }).or(q2.p.getByRole("tab", { name: "Sync", exact: true })).first().click();
  await q2.p.getByRole("radiogroup", { name: /What MacBook Pro may do/ }).getByText("Read", { exact: true }).click();
  await until("only reading", () => m.has("Only for reading.", { exact: false })); await m.look("10-reading");
  await q2.p.getByRole("radiogroup", { name: /What MacBook Pro may do/ }).getByText("No", { exact: true }).click();
  await until("not shown any more", () => m.has("does not show its chats here any more", { exact: false })); await m.look("11-taken-back");
} catch (e) {
  ok("the check runs through", false, e.stack);
  for (const c of browser.contexts()) for (const [i, p] of c.pages().entries()) if (shots) await p.screenshot({ path: path.join(shots, `stopped-${browser.contexts().indexOf(c)}-${i}.png`) });
} finally {
  ok("the pages had no errors", !errors.length, errors.slice(0, 8)); ok("nothing of the PC's was asked of the Mac's system", !here.some((h) => h.refused.length), here.flatMap((h) => h.refused).slice(0, 8));
  void PLAY; here.forEach((h) => h.end()); await browser.close(); account.stop(); await mac.stop(); await pc.stop();
}
console.log(wrong.length ? `${wrong.length} wrong` : "all right");
process.exit(wrong.length ? 1 : 0);
