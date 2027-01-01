// A whole job in the window: the core, its loop (a stand-in model) and the page; what the user sees of it, and is asked.
import { act, js, page, events, later, ok, end, until, text, press, say, log, shot, menu, inv } from "./chat.mjs";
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
await shot("task-done");
// a notice dragged to the right keeps off the page, and so does a wider one that joins it: on it, it left a picture there in
// the page's place (2027-01-01)
const STACK = `document.querySelector("[aria-label=Dismiss]")?.parentElement.parentElement`, notice = () => js(`const t = ${STACK}?.getBoundingClientRect(), w = document.querySelector("[data-web]")?.getBoundingClientRect(); return t && w ? [t.left, t.right, t.top, t.bottom, w.left, w.right, w.top, w.bottom].map(Math.round) : null`);
const from = events.length; await menu("actual"); let n = null; for (let i = 0; i < 40 && !(n = await notice()); i++) await later(50); ok("a notice beside the page", n && n[1] <= n[4], n);
await js(`const t = ${STACK}.lastElementChild, r = t.getBoundingClientRect(), x = r.left + 20, y = r.top + 8, ev = (k, dx, dy) => new PointerEvent(k, { bubbles: true, cancelable: true, button: 0, pointerId: 1, clientX: x + dx, clientY: y + dy }); t.dispatchEvent(ev("pointerdown", 0, 0)); for (const d of [10, 200, 500, 700]) window.dispatchEvent(ev("pointermove", d, -d / 7)); window.dispatchEvent(ev("pointerup", 700, -100)); return 1`);
await later(500); const to = await notice(); ok("dragged onto it, it stops at its edge", to && to[1] <= to[4] && to[0] > n[0] + 20 && to[2] < n[2], [n, to]);
await inv("plugin:event|emit", { event: "tazuna-browser-saved", payload: { path: "/tmp/a-file-with-a-long-name-of-its-own-2027.zip", ok: true } }); await until(`return /is in your downloads/.test(document.body.innerText)`, 4000); const both = await notice(); ok("a wider one that joins it too", both && both[1] <= both[4] && both[1] - both[0] > to[1] - to[0] + 40, [to, both]); await later(700);
await shot("task-notice"); const stood = events.slice(from).filter((e) => e.event === "tazuna-browser-still" && e.is.src).length; ok("and the page is there itself all the while", !stood, stood); await end();
