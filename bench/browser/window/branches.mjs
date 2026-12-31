// Every branch of the project, in the real window over a real repository: the list on the start page and in the folder's menu, the
// folder put on another one, git's refusal, and a first message that goes to a new branch in a folder of its own. What is on the
// disk is looked at with git (the rest of it is src/changes/branch.rs and desktop/review/branch-preview/walk.mjs).
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const home = (process.env.AT_HOME = mkdtempSync(join(process.env.OUT, "home-"))), shop = `${home}/shop`, far = `${home}/far.git`; mkdirSync(shop, { recursive: true });
const at = (dir) => (...a) => execFileSync("git", ["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false", ...a], { cwd: dir, encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] }).trim(), git = at(shop), put = (f, t) => { mkdirSync(join(shop, f, ".."), { recursive: true }); writeFileSync(join(shop, f), t); }, read = (f, dir = shop) => readFileSync(join(dir, f), "utf8").replace(/\r/g, "");
git("init", "-q", "-b", "main"); put("README.md", "shop\n"); put("price.txt", "main\n"); git("add", "."); git("commit", "-qm", "one");
git("switch", "-qc", "fix/price"); put("price.txt", "fixed\n"); put(".tazuna/setup.sh", "echo ready > made-by-setup.txt\n"); git("add", "."); git("commit", "-qm", "two");
git("init", "-q", "--bare", far); git("remote", "add", "origin", far); git("push", "-q", "origin", "main", "fix/price:theirs", "fix/price:guest"); git("switch", "-q", "main"); git("worktree", "add", "-q", "-b", "elsewhere", `${home}/shop-two`);
for (let i = 0; i < 30; i++) git("branch", `old/${i}`);
// (the project is a trusted one, as after the user's yes: its setup script may be asked about)
mkdirSync(`${home}/.local/share/tazuna`, { recursive: true }); writeFileSync(`${home}/.local/share/tazuna/trusted.json`, JSON.stringify([(process.platform === "win32" ? "\\\\?\\" : "") + realpathSync.native(shop)]));

const { js, until, is, text, ok, end, say, press, shot, idle, log, later, project, opened } = await import("./chat.mjs");
const WORD = `document.querySelector("[data-composer] .tz-word[title='The branch it works on']")`, ROWS = `[...document.querySelectorAll("[data-branch]")]`, on = () => git("branch", "--show-current");
const open = async () => { await js(`${WORD}?.click(); return 1`); return until(`return ${ROWS}.length`); }, pick = async (n) => { const there = await until(`const r = ${ROWS}.find((r) => r.querySelector(".font-mono").innerText === ${JSON.stringify(n)}); r?.click(); return !!r`); if (!there) ok(`${n} is in the list`, false, await text()); return there; }, said = () => js(`return ${WORD}?.innerText`), chip = () => js(`return document.querySelector("header svg.lucide-git-branch")?.parentElement?.innerText.trim()`);

ok("the start page names the branch", await until(`return ${WORD}?.innerText === "main"`), await text());
const n = await open(); ok("all 35 are there", n === 35, n);
const rows = await js(`return ${ROWS}.map((r) => r.innerText.replace(/\\s+/g, " ").trim())`);
ok("this folder's first, one elsewhere, one only the remote has", /^main this folder$/.test(rows[0]) && rows.some((r) => /^elsewhere open in shop-two$/.test(r)) && rows.slice(-2).every((r) => /^(theirs|guest) on origin/.test(r)), [rows[0], rows.at(-1), rows.find((r) => /elsewhere/.test(r))]);
// (whole, over what comes later, and nothing lies on its switch: a notice did)
const free = (css, re) => js(`const b = [...document.querySelectorAll(${JSON.stringify(css)})].find((b) => ${re}.test(b.innerText.trim())), r = b?.getBoundingClientRect(); return !!r && b.contains(document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2))`);
await until(`return /is out/.test(document.body.innerText)`, 4000); await later(1200); const edge = await js(`const m = ${ROWS}[0].closest(".tz-pop"), r = m.getBoundingClientRect(), s = m.closest(".tz-scroller").getBoundingClientRect(); return [r.bottom, s.bottom]`);
ok("the menu ends above the page's edge", edge[0] <= edge[1], edge); ok("and its switch is free", (await free("[role=radio]", "/^This folder$/")) && (await free("[role=radio]", "/^A folder of its own$/")), await text()); await shot("branches-list");
ok("picked", await pick("fix/price")); ok("the folder is on it", (await is(() => on() === "fix/price")) && read("price.txt") === "fixed\n", on());
ok("the page says so", await until(`return ${WORD}?.innerText === "fix/price"`), await said());

// a file not committed is in the way: nothing happens
put("price.txt", "mine\n"); await open(); ok("one file not committed is said", await until(`return /1 file not committed/.test(${ROWS}[0].innerText)`), await js(`return ${ROWS}[0].innerText`)); await pick("main");
ok("it says why not", await until(`const d = document.querySelector("[role=alertdialog]")?.innerText ?? ""; return /Still on fix\\/price/.test(d) && /price\\.txt/.test(d)`), await text()); ok("and nothing changed", on() === "fix/price" && read("price.txt") === "mine\n"); await shot("branches-refused");

// from there: a new branch from main, in a folder of its own, made by the first message
const trees = () => git("worktree", "list", "--porcelain").split("\n\n").map((t) => [/^worktree (.+)$/m.exec(t)?.[1], /^branch refs\/heads\/(.+)$/m.exec(t)?.[1]]).filter(([, b]) => /^tazuna\//.test(b ?? ""));
ok("another way is offered", await press("/^Start from main in its own folder$/")); ok("the page says so too", await until(`return ${WORD}?.innerText === "a new branch from main"`), await said()); ok("no folder yet", trees().length === 0, trees());
await say("Say hello"); ok("the message made it", await is(() => trees().length === 1, 15000), [trees(), await text()]);
const made = trees()[0]; ok("from main, with nothing of mine", read("price.txt", made[0]) === "main\n" && at(made[0])("rev-parse", "HEAD") === git("rev-parse", "main"), made);
ok("the conversation is there, and answered", (await until(`return /^tazuna\\/wt-/.test(document.querySelector("header svg.lucide-git-branch")?.parentElement?.innerText ?? "") && /Say hello/.test(document.querySelector("main").innerText) && /Hello\\./.test(document.querySelector("main").innerText)`, 20000)), [await chip(), await text()]); ok("my folder is as it was", on() === "fix/price" && read("price.txt") === "mine\n"); await shot("branches-made");
await idle();

// a branch changed behind its back: the model hears of it with the next message, once
at(made[0])("switch", "-qc", "renamed"); await say("And again"); await until(`return (document.querySelector("main").innerText.match(/Hello\\./g) ?? []).length >= 2`, 20000);
const heard = () => log().flatMap((l) => l.last.filter((m) => m.role === "user").map((m) => JSON.stringify(m.content))); ok("the model is told", heard().some((m) => /this folder is on the branch renamed now\. It was on tazuna\/wt-/.test(m) && /And again/.test(m)), heard().slice(-3));
ok("the window says that it was", await until(`return /Told the model this folder is on renamed now, not tazuna\\/wt-/.test(document.querySelector("main").innerText)`), await text());
await idle(); await say("Once more"); await until(`return (document.querySelector("main").innerText.match(/Hello\\./g) ?? []).length >= 3`, 20000); ok("once", heard().filter((m) => /Once more/.test(m)).every((m) => !/on the branch/.test(m)), heard().slice(-1)); await idle();

// the same list in a conversation, by the folder's menu; the branch is clean here, so it goes
await js(`document.querySelector("header svg.lucide-folder").closest("button").click(); return 1`); ok("the folder's menu has them", await until(`const b = [...document.querySelectorAll("[role=menuitem]")].find((b) => /^Branches/.test(b.innerText.trim())); b?.click(); return !!b`)); ok("and the list", await until(`return ${ROWS}.length > 30`)); await shot("branches-menu");
ok("one only the remote has", await pick("theirs")); ok("is one here now, and follows it", (await is(() => at(made[0])("branch", "--show-current") === "theirs")) && at(made[0])("rev-parse", "--abbrev-ref", "theirs@{u}") === "origin/theirs", at(made[0])("branch", "--show-current")); ok("the header says so", await until(`return document.querySelector("header svg.lucide-git-branch")?.parentElement?.innerText.trim() === "theirs"`), await chip());

// a branch with a setup script of its own: all of it is shown, and a no gives the message back
// (the word clicked in the moment it is there, before the folder's core runs: on a slow computer nothing came of it; the folder menu's list fades out first: it was taken for this one)
await until(`return !${ROWS}.length`); await js(`[...document.querySelectorAll("aside button")].find((b) => b.innerText.trim() === "shop").click(); const over = performance.now() + 8000, go = () => { const w = ${WORD}; if (w) w.click(); else if (performance.now() < over) requestAnimationFrame(go); }; go(); return 1`); ok("a click right away opens it too", await until(`return ${ROWS}.length > 30`), await text()); await press("/^A folder of its own$/", "[role=radio]"); await later(150); await pick("fix/price"); ok("a folder of its own is kept", await until(`return ${WORD}?.innerText === "a new branch from fix/price"`), await said());
await say("Set it up"); ok("that branch's script is shown", await until(`return /echo ready > made-by-setup\\.txt/.test(document.querySelector("main").innerText)`), await text()); ok("and can be answered", await is(() => free("button", "/^Run it$/"), 3000)); await shot("branches-setup");
await press("/^Cancel$/"); ok("a no gives the message back", await until(`return document.querySelector("[data-composer] textarea:not([aria-hidden])")?.value === "Set it up" && ${WORD}?.innerText === "a new branch from fix/price"`), [await said(), await js(`return document.querySelector("[data-composer] textarea:not([aria-hidden])")?.value`)]); ok("and nothing was made", trees().length === 0 || trees().every(([, b]) => b === made[1]), trees());
await js(`document.querySelector("[data-composer] button[aria-label=Send]").click(); return 1`); await until(`return /made-by-setup/.test(document.querySelector("main").innerText)`); await press("/^Run it$/");
const second = () => git("worktree", "list", "--porcelain").split("\n").filter((l) => l.startsWith("worktree ")).map((l) => l.slice(9)).find((p) => /wt-/.test(p) && p !== made[0]); ok("a yes runs it there", await is(() => !!second() && existsSync(join(second(), "made-by-setup.txt")), 15000), [second(), await text()]); ok("with the message", await until(`return /Set it up/.test(document.querySelector("main").innerText) && /Hello\\./.test(document.querySelector("main").innerText)`, 20000), await text());
// a branch that only the remote has: nobody here has seen its settings, so the new folder is not a trusted one
const asks = `return /This folder's settings run code/.test(document.querySelector("main").innerText)`, place = (name) => js(`[...document.querySelectorAll("aside button")].find((b) => b.innerText.trim() === ${JSON.stringify(name)})?.click(); return 1`);
ok("a yes to the project is one for its own branches", !(await js(asks)), await text());
await idle(); await place("shop"); await until(`return !!${WORD} && /working on in shop\\?/.test(document.body.innerText)`); await open(); await press("/^A folder of its own$/", "[role=radio]"); await later(150); await pick("guest"); await say("Look at it"); await until(`return /made-by-setup/.test(document.querySelector("main").innerText)`); await press("/^Skip$/");
ok("not for one from elsewhere", await until(asks, 20000), await text()); ok("and the message is there", await until(`return /Look at it/.test(document.querySelector("main").innerText) && /Hello\\./.test(document.querySelector("main").innerText)`, 20000), await text()); await idle(); await shot("branches-guest");

// a folder nobody has said yes to, put on a branch that brings a hook: it asks, as it would have at the start
const plain = `${home}/plain`; mkdirSync(`${plain}/.claude`, { recursive: true }); const g = at(plain); g("init", "-q", "-b", "main"); writeFileSync(`${plain}/a.txt`, "a\n"); g("add", "."); g("commit", "-qm", "one"); g("switch", "-qc", "hooks"); writeFileSync(`${plain}/.claude/settings.json`, '{"hooks": {}}'); g("add", "."); g("commit", "-qm", "two"); g("switch", "-q", "main");
await project(plain); await opened(plain); ok("another folder, on main", await until(`return ${WORD}?.innerText === "main"`, 15000), await text()); ok("nothing to ask there", !(await js(asks)), await text()); await open(); await pick("hooks");
ok("the branch's hook waits for a yes", (await is(() => g("branch", "--show-current") === "hooks")) && (await until(asks)), await text());
await end();
