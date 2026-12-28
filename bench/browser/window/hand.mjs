// By hand: the address, menus over the page, the keyboard's way in and out, a stop, taking over, a site refused.
import { act, js, keys, page, later, ok, end, until, text, press, say, is, idle, lastTool, menu, box, tid, inv, go, os } from "./chat.mjs";
const id = tid();
// by hand: the menu bar's item, an address that is none, one where nothing answers, a real one
await menu("browser"); ok("the menu bar's item opens the tab", await until(`return !!document.querySelector("[data-address]")`)); ok("with what could be asked", /One page, for you and tazuna/.test(await text()));
await go("localhost:4999"); ok("a page where nothing answers says so", await until(`return /localhost:4999 did not open/.test(document.body.innerText) && /Is the server running/.test(document.body.innerText)`), await text());
await go("file:///etc/hosts"); ok("an address that is none is said", await until(`return /web pages/i.test(document.querySelector("[data-over-page], [role=alert]")?.innerText ?? "")`, 4000), (await text())?.slice(-300));
// (a window that is not in front takes no keyboard for its page: off the Mac it is in front, there another program may be)
const front = os !== "darwin" || await js(`return document.hasFocus()`);
await go("localhost:4871"); ok("a page by hand", await is(() => page()?.title === "Test shop" && !page().loading), page());
await until(`return !!document.querySelector("[data-web]")`); await later(500); ok(front ? "the keyboard is in it then" : "the keyboard stays where it is: the window is not in front", (await keys()).page === front, [front, await keys()]);
await box(); await later(150); ok("a click in the message box takes it back", (await keys()).page === false);
{ const g = go("localhost:4871/?again"); await g; await box(); await is(() => /again/.test(page()?.url ?? "") && !page().loading); await later(500); ok("written meanwhile: it stays there", (await keys()).page === false); }
await js(`document.activeElement.blur(); return 1`); await inv("browser", { tid: id, msg: { do: "keys" } }); await later(150); const first = await keys(), had = await is(async () => (await keys()).page, 1500); await menu("close-page"); await later(500); const k = await keys(); ok("closed: the window has it back", had && !k.page && k.window, [first, had, k]); await menu("browser"); await until(`return !!document.querySelector("[data-web]")`); await later(500);
// what lies over it
await press("/^More$/"); ok("a menu over it: its picture stands there", await until(`return !!document.querySelector("[role=menu]") && !!document.querySelector("[data-web] img")`, 3000)); await press("/^Phone/", "[role=menuitem]"); ok("and goes with the menu", await until(`return !document.querySelector("[role=menu]") && !document.querySelector("[data-web] img")`, 3000)); await later(400);
const w = await js(`const r = document.querySelector("[data-web]").getBoundingClientRect(); return Math.round(r.width) + "x" + Math.round(r.height)`); ok("as wide as a phone", page().size === "phone" && /^390x/.test(w), w); await press("/^More$/"); await later(250); await press("/^As wide/", "[role=menuitem]"); await later(300);
await menu("palette"); ok("the palette too", await until(`return !!document.querySelector("[data-web] img")`, 3000)); await menu("palette"); ok("shut again", await until(`return !document.querySelector("[data-web] img")`, 3000));
// an element picked for the message
await press("/^Pick an element/"); ok("picking", await is(() => page().picking)); await act("where");
await inv("browser", { tid: id, msg: { do: "pick", on: false } }); await later(200);
// a stop in the middle of a wait
await say("slow one"); ok("it waits on the page", await is(() => /never there/.test(page()?.doing ?? "")), page()); await later(300); const t = Date.now(); await js(`document.querySelector("[data-composer] button[aria-label=Stop]")?.click(); return 1`); ok(`a stop gives the page back (${Date.now() - t} ms)`, await is(() => page().holder === "you", 3000), page()); await idle(); await later(300);
// taken over, given back
await say("slow again"); await is(() => /never there/.test(page()?.doing ?? "")); await press("/^Take over$/"); ok("taken over", await is(() => page().holder === "taken")); ok("the step says so", await until(`return /You have the page/.test(document.querySelector("[data-msg]:last-child")?.parentElement.innerText ?? "")`, 3000), (await text())?.slice(0, 200)); await press("/^Give it back$/"); ok("given back", await is(() => page().holder === "agent")); await js(`document.querySelector("[data-composer] button[aria-label=Stop]")?.click(); return 1`); await is(() => page().holder === "you"); await idle(); await later(300);
// a site it may not work on
await say("site please"); ok("a new site is asked about", await until(`return /Let tazuna work on example\\.com\\?/.test(document.querySelector("[data-asking]")?.innerText ?? "")`)); await later(900); await press("/^Decline/", "[data-asking] button"); ok("no is no", await until(`return /Read it\\./.test(document.body.innerText)`) && /does not want you on example\.com/.test(lastTool()), lastTool()); await idle();
await end();
