// What is written stays in its box, whatever becomes of the page's storage: another copy of tazuna started beside this one writes
// to the same file, and the web view then refuses all this window saves, without a word (2026-12-31).
import { execFileSync, spawn } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync } from "node:fs";
import { join } from "node:path";
import { again, BOX, dir, end, home, idle, is, js, later, ok, opened, os, out, say, text, until } from "./chat.mjs";

const box = () => js(`return ${BOX}?.value`), type = (t) => js(`const b = ${BOX}; b.focus(); Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, "value").set.call(b, ${JSON.stringify(t)}); b.dispatchEvent(new Event("input", { bubbles: true })); return 1`);
const go = (re, css = "aside button") => until(`const b = [...document.querySelectorAll(${JSON.stringify(css)})].find((b) => ${re}.test(b.innerText.trim())); b?.click(); return !!b`), boxIs = (t) => until(`return ${BOX}?.value === ${JSON.stringify(t)}`, 5000), fresh = () => until(`return /What are we working on/.test(document.querySelector("main").innerText)`);
// what the web view itself holds, past the window's own memory: a frame has a storage object of its own over the same file
const disk = (k) => js(`const f = document.createElement("iframe"); document.body.append(f); const v = f.contentWindow.localStorage.getItem(${JSON.stringify(k)}); f.remove(); return v`), file = `${home}/.config/tazuna/desktop/unsaved.json`;

// a conversation, and words left in the new one's box
await opened(dir); await say("Say hello"); await until(`return /Hello\\./.test(document.querySelector("main").innerText)`, 20000); await idle();
await js(`localStorage.setItem("tazuna.prompt-history", JSON.stringify(Array.from({ length: 40 }, (_, i) => "an earlier message " + i + " ".repeat(200) + "."))); return 1`);
await go("/^New chat/"); await fresh(); await type("an old message"); await later(1500); ok("nothing is kept beside the storage while it works", (await disk("tazuna.draft.new")) === "an old message" && !existsSync(file), await disk("tazuna.draft.new"));

// the other copy: the same program with a home of its own, so the same storage and nothing else
const second = mkdtempSync(join(out, "second-")); mkdirSync(`${second}/.config/tazuna`, { recursive: true }); let said = "", id = 0;
const two = spawn(process.env.APP, [], { env: { ...process.env, HOME: second, USERPROFILE: second, TAZUNA_TAILSCALE: "/bin/false" }, stdio: ["pipe", "pipe", "ignore"] }); two.stdout.on("data", (d) => (said += d));
const there = (code) => two.stdin.write(JSON.stringify({ id: ++id, js: `(() => { ${code} })()` }) + "\n");
ok("a second copy is up", await is(async () => { there(`return document.querySelector("#root")?.childElementCount > 0`); await later(300); return /"ok":true/.test(said); }, 25000), said.slice(-200));
let stuck = false;
for (let i = 0; i < 12 && !stuck; i++) { await js(`const k = "tazuna.prompt-history", h = JSON.parse(localStorage.getItem(k)); h.push("more ${i}"); localStorage.setItem(k, JSON.stringify(h)); return 1`); there(`localStorage.setItem("tazuna.other", "x${i}"); return 1`); await type(`beside ${i}`); await later(400); stuck = (await disk("tazuna.draft.new")) !== `beside ${i}`; }
two.stdin.end(); await later(300); two.kill("SIGKILL"); await later(400);
await type("half a thought"); await later(700); console.log(`   the web view ${(await disk("tazuna.draft.new")) === "half a thought" ? "still saves" : "saves nothing any more"}`);

// what the user does then
ok("(to the other chat)", await go("/^Say hello/", "aside a[data-nav]")); await until(`return /Hello\\./.test(document.querySelector("main").innerText)`); ok("the other chat has its own box", await boxIs(""), await box()); await type("for the other chat"); await later(200);
await go("/^New chat/"); await fresh(); ok("what was typed is there after a look at another chat", await boxIs("half a thought"), await box());
ok("(to the other chat)", await go("/^Say hello/", "aside a[data-nav]")); ok("and in that one", await boxIs("for the other chat"), await box());
await go("/^New chat/"); await fresh(); await boxIs("half a thought"); await say("Send this one");
// (answered for sure: on a slow computer the chat before is still on the page, its "Hello." was taken for this one, and tazuna was quit
// before the message had gone. It is back in the box then, as it should be)
ok("and is answered", await until(`const t = document.querySelector("main").innerText; return !/What are we working on/.test(t) && !/Say hello/.test(t) && /Send this one[\\s\\S]*Hello\\./.test(t)`, 30000), await text()); await idle();
await go("/^New chat/"); await fresh(); ok("a message sent is not in the next new chat", await boxIs(""), await box()); await type("before I quit"); await later(900);
ok("what the storage does not take is in the file", (await disk("tazuna.draft.new")) === "before I quit" || existsSync(file), [await disk("tazuna.draft.new"), existsSync(file)]);

await again(); await fresh(); ok("there after a restart", await boxIs("before I quit"), await box());
ok("saved again as ever, and the file is gone", await is(async () => (await disk("tazuna.draft.new")) === "before I quit" && !existsSync(file), 9000), [await disk("tazuna.draft.new"), existsSync(file)]);
ok("(to the other chat)", await go("/^Say hello/", "aside a[data-nav]")); ok("in the other chat too", await boxIs("for the other chat"), [await box(), await text()]);
await type(""); await go("/^New chat/"); await fresh(); await type(""); await later(1500); ok("and nothing when it is taken out", (await disk("tazuna.draft.new")) === null && !existsSync(file), await disk("tazuna.draft.new"));

// a message to a conversation whose core hangs, and tazuna quit meanwhile: it never got there, so it is in the box again. It was
// forgotten after 2 s, and gone. (Windows has no signal that holds a process)
if (os !== "win32") {
  const under = (pid, what) => execFileSync("ps", ["-axo", "pid=,ppid=,command="]).toString().split("\n").map((l) => l.trim().split(/\s+/)).filter(([, of, ...c]) => +of === pid && c.join(" ").includes(what)).map(([p]) => +p);
  const cores = under(process.pid, "tazuna-check").flatMap((p) => under(p, "app-server")); for (const p of cores) process.kill(p, "SIGSTOP");
  await say("Never arrived"); await later(3500); ok("(the core hangs)", cores.length > 0 && !(await until(`return /Hello\\./.test(document.querySelector("main").innerText)`, 300)), [cores, await text()]);
  const back = again(); await later(400); for (const p of cores) try { process.kill(p, "SIGKILL"); } catch { /* gone with the app */ } await back; await fresh(); ok("a message that never arrived is in the box again", await boxIs("Never arrived"), await box());
  await type(""); await later(700);
}
await end();
