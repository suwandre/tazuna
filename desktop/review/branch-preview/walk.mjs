// The branch list clicked through on the preview's page (serve.mjs on 1521): node review/branch-preview/walk.mjs chromium|webkit light|dark
// now|clean|busy|chat. PW: the playwright package; CHROMIUM, WEBKIT: a browser of another version than its own; SHOTS: a folder for pictures
import { createRequire } from "node:module"; const pw = createRequire(`${process.env.PW}/`)("./index.js");
const [, , engine, look, scene] = process.argv, OUT = process.env.SHOTS;
const b = await pw[engine].launch({ executablePath: process.env[engine.toUpperCase()] });
const p = await b.newPage({ viewport: { width: 1360, height: +(process.env.TALL ?? 860) } }), tag = `${scene} ${engine}`; let bad = 0;
const ok = (what, is, got) => { if (!is) bad++; console.log(is ? "ok  " : "BAD ", tag, what, is ? "" : JSON.stringify(got)); };
p.on("pageerror", (e) => ok("no page error", false, e.message)); p.on("console", (m) => m.type() === "error" && !/404/.test(m.text()) && ok("no console error", false, m.text().slice(0, 300)));
await p.goto(`http://127.0.0.1:1521/?s=${scene}&look=${look}`);
const f = await (async () => { for (;;) { const x = p.frames().find((x) => x.url().includes("window.html")); if (x) return x; await p.waitForTimeout(50); } })();
await f.waitForSelector("[data-branch]", { timeout: 15000 }); await p.waitForTimeout(400);
const shot = (n) => OUT && p.screenshot({ path: `${OUT}/${scene}-${n}-${look}-${engine}.png` });
const said = () => f.evaluate(() => document.querySelector("[data-composer] .tz-word[title='The branch it works on']")?.innerText ?? null);
const chip = () => f.evaluate(() => document.querySelector("header svg.lucide-git-branch")?.parentElement?.innerText ?? null), focus = () => f.evaluate(() => document.activeElement?.dataset?.branch != null ? "row" : document.activeElement?.getAttribute("aria-label") ?? document.activeElement?.innerText ?? null);
const row = (n) => f.locator("[data-branch]", { has: f.locator(`span.font-mono:text-is("${n}")`) }), gone = async () => (await f.locator("[data-branch]").count()) === 0;
const word = () => f.locator("[data-composer] .tz-word[title='The branch it works on']").click();
const names = () => f.evaluate(() => [...document.querySelectorAll("[data-branch] span.font-mono")].map((x) => x.innerText));
const total = await f.evaluate(() => window.__REPO__.list.length);
ok("every branch is a row", (await names()).length === total, [(await names()).length, total]);
ok("the search has the keyboard", (await focus()) === "Find a branch", await focus());
const under = () => f.evaluate(() => { const e = document.querySelector("[data-composer] .tz-pop, .tz-pop"), m = e.getBoundingClientRect(), foot = e.closest(".tz-scroller")?.getBoundingClientRect().bottom ?? innerHeight, w = document.querySelector("[data-composer] .tz-word[title='The branch it works on']")?.getBoundingClientRect(); return !w || (m.top >= w.bottom - 2 && m.bottom <= foot); });
ok("the menu is under its word", await under());
if (scene === "now") {
  await p.keyboard.type("sound"); const n = await names(); ok("search finds", n.length > 0 && n.every((x) => x.includes("sound")), n); await shot("search");
  await p.keyboard.press("ArrowDown"); ok("down goes to a row", (await focus()) === "row", await focus()); await p.keyboard.press("ArrowUp"); ok("up goes back", (await focus()) === "Find a branch", await focus());
  await f.locator("input[aria-label='Find a branch']").fill("zzzz"); ok("nothing found is said", (await f.getByText("No branch has “zzzz” in its name.").count()) === 1); await f.locator("input[aria-label='Find a branch']").fill("");
  await row("main").click(); await f.waitForSelector("[role=alertdialog]"); const t = await f.locator("[role=alertdialog]").innerText(); await p.waitForTimeout(200); await shot("refused");
  ok("the refusal names the files", /Still on loop-study-0424/.test(t) && /\d+ files here/.test(t) && /more/.test(t), t); ok("still on the old one", (await chip()) === "loop-study-0424", await chip());
  await f.getByRole("button", { name: "Back" }).click(); ok("back to the list", (await focus()) === "Find a branch", await focus());
  await row("main").click(); await f.waitForSelector("[role=alertdialog]"); await f.getByRole("button", { name: /^Start from main/ }).click(); await p.waitForTimeout(250);
  ok("the sentence says it", (await said()) === "a new branch from main", await said()); ok("the menu is shut", await gone()); ok("the box has the keyboard", (await focus()) === "Message", await focus()); await shot("from");
  await p.keyboard.type("Add a list of branches"); await p.keyboard.press("Enter"); await f.waitForFunction(() => /tazuna\/wt-1/.test(document.querySelector("header")?.innerText ?? ""), null, { timeout: 8000 }).catch(() => {});
  ok("the first message goes to the new folder", /wt-1/.test((await chip()) ?? ""), await chip()); await p.waitForTimeout(500); const body = await f.locator("main").innerText(); ok("with what was typed", body.includes("Add a list of branches") && body.includes("works in"), body.slice(0, 300)); await shot("sent");
}
if (scene === "clean") {
  // (a branch another folder has open right now: which one changes with the repository)
  const other = await f.evaluate(() => { const R = window.__REPO__, b = R.list.find((b) => b.folder && b.name !== R.on && b.name !== "main"); return b && { name: b.name, dir: b.folder.split("/").pop() }; });
  ok("another folder has a branch open", !!other, other);
  await row("main").click(); await p.waitForTimeout(900); ok("switched", (await said()) === "main" && (await chip()) === "main", [await said(), await chip()]); ok("the menu is shut", await gone()); await shot("switched");
  await word(); await f.waitForSelector("[data-branch]"); const first = (await names())[0]; ok("main is first now", first === "main", first); ok("under its word there too", await under());
  await f.getByRole("radio", { name: "A folder of its own" }).click(); await p.waitForTimeout(150); await shot("own"); await row(other.name).click(); await p.waitForTimeout(200); ok("from another folder's branch", (await said()) === `a new branch from ${other.name}`, await said());
  await word(); await f.waitForSelector("[data-branch]"); ok("opens on what was picked", (await f.getByRole("radio", { name: "A folder of its own" }).getAttribute("aria-checked")) === "true" && (await row(other.name).getAttribute("aria-checked")) === "true");
  await f.getByRole("radio", { name: "This folder" }).click(); await row("main").click(); await p.waitForTimeout(200); ok("back to this folder", (await said()) === "main", await said());
  await word(); await f.waitForSelector("[data-branch]"); await row(other.name).click(); await p.waitForTimeout(700); ok("goes to the folder that has it", (await chip()) === other.name && (await f.locator("header").innerText()).includes(other.dir), await chip());
  await word(); await f.waitForSelector("[data-branch]"); await p.keyboard.press("Escape"); await p.waitForTimeout(250); ok("Esc shuts it", await gone());
}
if (scene === "busy") {
  await row("main").click(); await f.waitForSelector("[role=alertdialog]"); await p.waitForTimeout(200); await shot("asked"); const t = await f.locator("[role=alertdialog]").innerText(); ok("it asks", /Another conversation is working in tazuna/.test(t), t); ok("nothing yet", (await chip()) === "loop-study-0424");
  await f.getByRole("button", { name: "Switch anyway" }).click(); await p.waitForTimeout(900); ok("switches after a yes", (await said()) === "main", await said());
}
if (scene === "chat") {
  await shot("menu"); await row("main").click(); await p.waitForTimeout(900); ok("switched", (await chip()) === "main", await chip()); ok("same conversation", /sidebar jump/.test(await f.locator("main").innerText()));
  await f.locator("header button[aria-haspopup=menu]").first().click(); await f.getByRole("menuitem", { name: /^Branches/ }).waitFor(); await p.waitForTimeout(200); await shot("folder"); await f.getByRole("menuitem", { name: /^Branches/ }).click(); await f.waitForSelector("[data-branch]");
  await p.keyboard.type("perf"); const n = await names(); ok("typing searches in the header too", n.length > 0 && n.every((x) => x.includes("perf")), n); await f.locator("input[aria-label='Find a branch']").fill("");
  await f.getByRole("radio", { name: "A folder of its own" }).click(); await row("main").click(); await p.waitForTimeout(700); ok("a new conversation that starts from it", (await said()) === "a new branch from main", await said()); await shot("new");
}
await b.close(); console.log(bad ? `FAILED ${bad}` : "all right", tag); process.exit(bad ? 1 : 0);
