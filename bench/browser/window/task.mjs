// A whole job in the window: the core, its loop (a stand-in model) and the page; what the user sees of it, and is asked.
import { act, js, page, events, later, ok, end, until, text, press, say, log, shot } from "./chat.mjs";
const row = () => js(`return [...document.querySelectorAll("[data-msg]")].map((m) => m.innerText).join("\\n----\\n")`);
const t0 = Date.now(); await say("shop please");
ok("the tab opens by itself", await until(`return !!document.querySelector("[data-web]")`, 12000), await text());
const at = Date.now(); console.log("   first page after", at - t0, "ms");
const holder = async (h, ms = 9000) => { for (const end = Date.now() + ms; Date.now() < end; await later(60)) if (page()?.holder === h) return true; return false; };
ok("the agent has the page", events.some((e) => e.is?.page?.holder === "agent"), page());
ok("it asks before it deletes", await until(`return !!document.querySelector("[data-asking]")`, 15000), await text());
const card = await js(`return document.querySelector("[data-asking]")?.innerText`);
ok("said as a press", /Press “Delete” on localhost:4871\?/.test(card) && /It deletes something on the site\. The place is marked on the page\./.test(card) && /All like this, for now/.test(card), card);
ok("the page waits", page().holder === "asks", page());
await later(700); await shot("task-asks");
await later(300); await press("/^Allow/", "[data-asking] button");
ok("it goes on to its end", await until(`return /out of the cart/.test(document.body.innerText)`, 15000), await text());
await later(400); ok("the page is the user's again", page().holder === "you", page());
// (all unfolded, again after a list folds itself as the reply ends)
for (let still = 0; still < 3;) { still = (await js(`const all = document.querySelectorAll("[data-msg] button[aria-expanded=false]"); for (const b of all) b.click(); return all.length`)) ? 0 : still + 1; await later(300); }
const said = await row();
ok("what was pressed has its name", /Clicked Add to cart/.test(said.replace(/\s+/g, " ")) || /Add to cart/.test(said), said.slice(0, 1500));
const pic = await until(`const i = [...document.querySelectorAll("[data-msg] img")]; return i.length ? i.map((x) => [x.naturalWidth, x.naturalHeight]).join(" ") : ""`, 4000); ok("its picture shows", !!pic, pic); console.log("   pictures", pic);
ok("no guide, no picture path to read", !/How this page works|picture: \//.test(said), said.match(/.{80}(How this page works|picture: \/).{80}/s)?.[0]);
ok("the model has the tool", log().some((l) => l.tools.includes("browser")), log()[0]?.tools);
await shot("task-done"); await end();
