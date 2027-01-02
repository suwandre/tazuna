// A conversation begun on the phone or another computer, opened in the window: an agent had it there, and it goes on with one
// here, with the page. Until 0.42.1 the window opened all outside a project as plain chats, which have no tools (2027-01-02).
import { spawn } from "node:child_process";
import { dirname, join } from "node:path";
import { createInterface } from "node:readline";
import { end, home, idle, is, js, later, log, ok, os, press, say, shot, text, until } from "./chat.mjs";

// what the phone's host starts (src/phone/host.rs `core`), in the home folder
const env = { ...process.env, HOME: home, USERPROFILE: home, TAZUNA_PHONE: "k1", TAZUNA_TAILSCALE: "/bin/false", PATH: `${home}/bin${os === "win32" ? ";" : ":"}${process.env.PATH ?? process.env.Path}` }; delete env.TAZUNA_BROWSER; delete env.TAZUNA_PAGE;
const core = spawn(join(dirname(process.env.APP), os === "win32" ? "tazuna.exe" : "tazuna"), ["app-server", "--allow-non-git"], { cwd: home, env, stdio: ["pipe", "pipe", "ignore"] }), tell = (o) => core.stdin.write(JSON.stringify(o) + "\n");
let pick, said = ""; createInterface({ input: core.stdout }).on("line", (l) => { try { const m = JSON.parse(l); pick ??= m.choices?.find((c) => c.model === "stand-in"); said += (m.blocks ?? []).map((b) => `${b.kind} ${b.text ?? ""}\n`).join(""); } catch { /* not ours */ } });
tell({ op: "models" }); ok("(the model is there)", await is(() => !!pick, 15000)); tell({ op: "model", model: pick?.model, url: pick?.url, key_env: pick?.key_env, effort: null }); tell({ op: "mode", mode: "auto" }); await later(600);
tell({ op: "send", text: "What is on my list?" }); ok("it is answered there", await is(() => /text Hello\.[^]*done/.test(said), 20000), said.slice(-400));
const there = log().findLast((l) => l.tools.length); ok("by an agent without the browser", there?.tools.includes("bash") && !there.tools.includes("browser"), there?.tools);
tell({ op: "quit" }); await is(() => core.exitCode !== null, 8000);

// opened here by its row
await js(`window.dispatchEvent(new Event("focus")); return 1`); ok("it is in the sidebar", await until(`return [...document.querySelectorAll("aside a[data-nav]")].some((e) => /^What is on my list/.test(e.innerText.trim()))`, 15000), await text());
await press("/^What is on my list/", "aside a[data-nav]"); ok("it opens", await until(`return /Hello\\./.test(document.querySelector("main").innerText)`, 15000), await text()); await idle(); await later(500);
await say("shop in your browser please"); ok("the agent opens its browser", await until(`return !!document.querySelector("[data-web]")`, 9000), await text());
const here = log().findLast((l) => l.tools.length); ok("with the tools it had", here?.tools.includes("bash") && here.tools.includes("browser"), here?.tools); ok("in the same conversation", /What is on my list/.test(await js(`return document.querySelector("main").innerText`)), await text()); await later(500); await shot("afar");

// a new chat is a plain one, as before
ok("(a new chat)", await press("/^New chat/", "aside button")); await later(1200);
await end();
