// The other computer's pages and terminal in the real window: a second home on this machine is the PC (../../phone_stage.mjs),
// with a window's core and a host of its own. A page the agent there wrote opens in the Browser tab as the system's own web view
// shows it, follows what changes, and stays while the PC is out of reach; a shell there works in the Terminal tab once the PC's
// user said yes, and goes on after the line was broken.
import { mkdirSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { dirname, join } from "node:path";
process.env.MODEL_PORT = "0"; // (the model of this check is servers.mjs's; the stage's own stays out of the way)
const { accountServer, stage, until: comes } = await import("../../phone_stage.mjs");
const exe = join(dirname(process.env.APP), `tazuna${process.platform === "win32" ? ".exe" : ""}`), win = process.platform === "win32", account = await accountServer(), web = { TAZUNA_SYNC: account.url };
const mac = await stage(exe, null, { ...web, TAZUNA_COMPUTER: "Studio" }, "site"), pc = await stage(exe, null, { ...web, TAZUNA_COMPUTER: "PC 1", ...(win ? {} : { SHELL: "/bin/sh" }) }, "shop");
account.link(pc); const MAC = account.link(mac);
Object.assign(process.env, { AT_HOME: mac.home, MORE_ENV: JSON.stringify({ ...web, TAZUNA_COMPUTER: "Studio", TAZUNA_PHONE_PORT: String(mac.PORT), TAZUNA_PHONE_RELAY: "", VLLM_API_KEY: "x" }) });
const { js, raw, page, events, later, ok, end, until, text, project, menu, is, shot, say, go } = await import("./app.mjs");

const other = (x) => x.heard.computers?.list.find((c) => !c.here), must = async (what, yes, got = text) => { ok(what, yes, yes ? null : await got()); if (!yes) { await mac.stop(); await pc.stop(); await end(); } };
const w = pc.openWindow(); await comes("the PC's core", () => w.view);
const url = "http://127.0.0.1:4872/v1", its = () => w.heard.models?.choices?.find((c) => c.url === url);
w.say({ op: "model_server", req: 1, name: "Stand-in", url, model: "stand-in" }); await comes("its model", () => { if (w.heard.model_server && !its()) w.say({ op: "models" }); return its(); });
w.say({ op: "model", model: "stand-in", url, key_env: its().key_env, effort: "low" }); w.say({ op: "computers", do: "look" });
mkdirSync(`${pc.repo}/look`); writeFileSync(`${pc.repo}/look/a.css`, "h1 { color: rgb(0, 128, 128) }"); writeFileSync(`${pc.repo}/look/a.js`, "document.title += ' on'");
w.say({ op: "mode", mode: "auto" }); w.say({ op: "send", text: "page please" }); await comes("a page made there", () => w.blocks.at(-1)?.kind === "done", 20000);

await project(mac.repo);
await must("the PC has a tab", await until(`const t = [...document.querySelectorAll("[role=tab]")].find((x) => /^PC 1/.test(x.innerText.trim())); if (!t) return false; t.click(); return true`, 45000));
await must("its chats are asked for", await until(`const b = [...document.querySelectorAll("button")].find((x) => x.innerText.trim() === "Ask PC 1"); if (!b || b.disabled) return false; b.click(); return true`, 45000));
await comes("the PC asks its user", () => w.heard.computers?.asks); w.say({ op: "computers", do: "answer", ask: w.heard.computers.asks.ask, yes: true, may: "write" });
await must("and listed", await until(`const b = [...document.querySelectorAll("aside[aria-label=Conversations] a[data-nav]")].find((x) => /page please/i.test(x.innerText)); if (!b) return false; b.click(); return true`, 20000));

// the page, by its name in the answer
await must("the chat names it", await until(`const b = [...document.querySelectorAll("[data-msg] code[role=button]")].find((x) => x.innerText === "report.html"); if (!b) return false; b.click(); return true`, 15000));
const at = () => events.filter((e) => e.event === "tazuna-browser" && e.is?.page?.url).at(-1)?.is.tid;
let why = ""; const seen = async () => { const r = await raw(`const h = document.querySelector("h1"); return [location.origin, document.title, h?.innerText, h && getComputedStyle(h).color]`, at()); why = r.err ?? ""; return r.ok; }, shows = (f, ms) => is(async () => { const s = await seen(); return s && f(s); }, ms);
const from = Date.now(); await must("it opens in the Browser tab, with its style and script", await shows((s) => s[1] === "Sales on" && s[2] === "Week 52" && s[3] === "rgb(0, 128, 128)", 12000), async () => {
  // (when what of it came, and whether its address answers at all: without its cookie it says no)
  const t = performance.now(), says = await fetch(page()?.url ?? "", { signal: AbortSignal.timeout(5000) }).then((r) => r.status, (e) => String(e)), ms = Math.round(performance.now() - t);
  console.log("   its answer:", why, "| the address:", says, ms, "ms |", events.filter((e) => e.event === "tazuna-browser" && e.came > from - 500).map((e) => `${e.came - from} ${e.is?.page?.loading ? "loading" : "still"} ${e.is?.page?.url?.replace(/k=[^&]+/, "k=")} ${e.is?.page?.failed ?? ""}`).join("; ").slice(0, 1500));
  return [await seen(), page(), await text()];
});
console.log(`   there after ${Date.now() - from} ms`);
const said = () => js(`return document.querySelector("[data-web]")?.innerText.replace(/\\s+/g, " ")`), bar = () => js(`return document.querySelector("[data-address]")?.value ?? document.querySelector("[data-web]")?.innerText`);
ok("it is called by its name there", !!(await until(`return /report\\.html/.test((document.querySelector("[data-address]")?.value ?? "") + document.body.innerText) && !/127\\.0\\.0\\.1:\\d/.test(document.querySelector("[data-web]")?.innerText ?? "")`)), [await bar(), await said()]);
ok("and said to be live from there", !!(await until(`return /Live from PC 1/.test(document.body.innerText)`)), await said()); await later(400); await shot("far-page");
// what the agent there changes is here by itself
await say("redo please"); await must("a change there is here by itself", await shows((s) => s[2] === "Week 53", 20000), async () => [await seen(), await text()]);

// what runs there, by its port
const server = createServer((_, r) => { r.writeHead(200, { "content-type": "text/html" }); r.end("<!doctype html><title>Stall</title><h1>Oat milk</h1>"); }); await new Promise((r) => server.listen(0, "127.0.0.1", r));
await go(String(server.address().port)); await must("a port typed is what runs there", await shows((s) => s[2] === "Oat milk", 9000), async () => [await seen(), page(), await text()]);
ok("by an address of its own here", !(await seen())[0].endsWith(`:${server.address().port}`), await seen());

// links: "localhost" in that chat is the PC, in the answer, on a page of its, and in its terminal (below)
await say("links please"); await must("an answer with links", await until(`return document.querySelectorAll("[data-msg] a[href*='4871']").length >= 2`, 20000));
const follow = (n) => js(`[...document.querySelectorAll("[data-msg] a[href*='4871']")].at(${n}).click(); return 1`), there = async (port) => { const o = (await seen())?.[0] ?? ""; return /^http:\/\/localhost:\d+$/.test(o) && !o.endsWith(`:${port}`); };
await follow(-2); await must("a link opens what runs there", await shows((s) => s[1] === "Test shop", 9000), async () => [await seen(), page(), await text()]); ok("from the PC, not from here", await there(4871), await seen());
await follow(-1); ok("the second link too, with its path", await shows((s) => s[1] === "Sign in" && /\/login\.html$/.test(page()?.url ?? ""), 9000) && (await there(4871)), [await seen(), page()?.url]);
await raw(`setTimeout(() => { location.href = "http://127.0.0.1:${server.address().port}/"; }, 30); return 1`, at()); ok("and one on the page itself", await shows((s) => s[2] === "Oat milk", 9000) && (await is(() => there(server.address().port), 6000)), [await seen(), page()?.url]);
ok("no site is left that was only passed through", !(await js(`return document.querySelector("nav[aria-label='Sites opened here']")?.innerText`))?.includes("127.0.0.1"), await js(`return document.querySelector("nav[aria-label='Sites opened here']")?.innerText`));

// a terminal: asked for once, and the PC's user says yes
const lines = () => js(`return document.querySelector(".xterm-rows")?.innerText`), types = (t) => js(`const e = document.querySelector(".xterm-helper-textarea"); e.focus(); for (const c of ${JSON.stringify(t)}) e.dispatchEvent(new InputEvent("input", { data: c, inputType: "insertText", bubbles: true })); return 1`);
await menu("terminal"); await must("the terminal is asked for first", await until(`const b = [...document.querySelectorAll("button")].find((x) => x.innerText.trim() === "Ask PC 1"); if (!b || b.disabled || !/goes further than its chats/.test(document.body.innerText)) return false; b.click(); return true`, 9000));
await comes("the PC asks its user", () => w.heard.computers.asks?.term); await later(300); await shot("far-ask");
w.say({ op: "computers", do: "answer", ask: w.heard.computers.asks.ask, yes: true });
await must("a shell opens by itself", await is(async () => /\S/.test((await lines()) ?? ""), 12000)); await later(300);
await types("pwd\r"); ok("in the chat's folder there", await is(async () => /[\\/]shop\s/.test((await lines()) ?? ""), win ? 30000 : 8000), await lines());
await types("echo $((40+2))\r"); /* (PowerShell's too) */ ok("what is typed runs there", await is(async () => /\b42\b/.test((await lines()) ?? ""), 8000), await lines()); await shot("far-term");
// (what a dev server says when it starts, clicked)
await types("echo http://localhost:4871/second.html\r"); await later(600);
const point = await until(`const r = [...document.querySelectorAll(".xterm-rows > div")].filter((d) => /^\\s*http:..localhost:4871.second/.test(d.innerText)).at(-1)?.getBoundingClientRect(); return r && r.width ? [r.left + 60, r.top + r.height / 2] : null`, 9000);
await js(`const e = document.querySelector(".xterm-screen"), on = (k, b) => e.dispatchEvent(new MouseEvent(k, { bubbles: true, cancelable: true, view: window, clientX: ${point?.[0]}, clientY: ${point?.[1]}, buttons: b })); on("mousemove", 0); setTimeout(() => { on("mousemove", 0); on("mousedown", 1); on("mouseup", 0); on("click", 0); }, 300); return 1`);
ok("a link in its terminal opens from there too", await is(async () => /second\.html/.test(page()?.url ?? "") && (await there(4871)), 9000), [point, page()?.url, await lines()]);
await go(String(server.address().port)); await shows((s) => s[2] === "Oat milk", 9000); await later(300);

// the line breaks: the PC's host answers nothing for a while (as asleep), then goes on
if (!win) {
  await types("for i in 1 2 3 4 5 6; do sleep 1; done; echo went-$((3+4))\r"); await later(300);
  const host = pc.host(); process.kill(host, "SIGSTOP"); const t = Date.now();
  await must("out of reach is said", await until(`return /Offline\\. What runs there goes on\\./.test(document.body.innerText)`, 60000)); console.log(`   said after ${((Date.now() - t) / 1000).toFixed(0)} s`);
  ok("the page stays as it was", !!(await until(`return /as it was/.test(document.body.innerText)`, 5000)) && (await seen())?.[2] === "Oat milk", [await seen(), await said()]); await later(300); await shot("far-off");
  process.kill(host, "SIGCONT"); await must("it is back by itself", await until(`return /Live from PC 1/.test(document.body.innerText)`, 45000));
  ok("and what ran there went on", await is(async () => /went-7/.test((await lines()) ?? ""), 20000), await lines());
  await types("echo $((50+5))\r"); ok("in the same shell", await is(async () => /\b55\b/.test((await lines()) ?? ""), 8000), await lines());
}
// taken back there: it ends here, in a sentence
w.say({ op: "computers", do: "ours_term", id: MAC, on: false }); ok("taken back, it says so", !!(await until(`return /PC 1 took this terminal back\\. What ran in it has ended\\./.test(document.body.innerText)`, 9000)), await text()); await later(300); await shot("far-back");
server.close(); server.closeAllConnections?.(); await mac.stop(); await pc.stop(); account.stop(); await end();
