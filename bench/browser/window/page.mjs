// The page alone, by what the agent does on it: reading, pressing, typing, questions, pictures, and what it is told when a
// step cannot be done.
import { act, page, events, later, ok, end } from "./app.mjs";
const U = "http://localhost:4871/", num = (r, w) => +(r.ok.lines.join("\n").match(new RegExp(`\\[(\\d+) [a-z ]+ "${w}`))?.[1] ?? 0), log = async () => { const r = await act("read"); return r.ok?.lines?.find((_, i, a) => a[i - 1] === "# Shelf"); };
let r = await act("open", { url: "http://localhost:4999/" }); ok("nothing there: said in words", /Nothing answers at localhost:4999/.test(r.err), r); ok("and the window is told", /Nothing answers/.test(page()?.failed), page());
r = await act("open", { url: U }); ok("opens", r.ok?.title === "Test shop", r); console.log("   open", r.ms, "ms"); ok("asks the window to show it", events.some((e) => e.event === "tazuna-browser-open"));
r = await act("read"); console.log(`   read ${r.ms} ms, ${r.ok?.lines?.length} lines`); const p = r;
ok("text nobody sees is left out", !/evil/.test(r.ok.lines.join())); ok("the frame of the same site is read", num(p, "In the frame") > 0);
for (const [what, want] of [["Add to cart", "added"], ["Inside a shadow", "shadow pressed"], ["In the frame", "frame pressed"], ["Far below", "far pressed"]]) { r = await act("click", { on: num(p, what) }); const l = await log(); ok(`click ${what} (${r.ms} ms)`, l === want, [r, l]); }
r = await act("click", { on: num(p, "Delete") }); ok("confirm without a yes: no, and told", (await log()) === "kept" && r.ok?.asked?.text === "Delete 2 posts for good?" && r.ok.asked.yes === false, r);
r = await act("click", { on: num(p, "Delete"), yes: true }); ok("confirm with a yes", (await log()) === "deleted" && r.ok?.asked?.yes === true, r);
r = await act("click", { on: num(p, "Say hello") }); ok("alert does not hang", (await log()) === "after alert" && r.ok?.asked?.kind === "alert", r);
r = await act("click", { on: num(p, "Under it") }); ok("a covered button says so", /covered/.test(r.err), r); r = await act("click", { on: num(p, "Switched off") }); ok("a switched-off one too", /switched off/.test(r.err), r);
r = await act("click", { on: num(p, "Size") }); ok("a choice lists what there is", r.ok?.options?.length === 3, r); r = await act("type", { on: num(p, "Size"), text: "large" }); ok("a choice by its words", (await log()) === "size l", r); r = await act("type", { on: num(p, "Size"), text: "huge" }); ok("one it has not", /has no/.test(r.err), r);
r = await act("type", { on: num(p, "Name"), text: "Ada Löve 東京 🦀" }); ok(`typing replaces (${r.ms} ms)`, r.ok?.value === "Ada Löve 東京 🦀" && (await log()) === "name Ada Löve 東京 🦀", [r, await log()]);
r = await act("type", { on: num(p, "Name"), text: "x", enter: true }); ok("Enter", (await log()) === "enter with x", [r, await log()]);
r = await act("type", { on: num(p, "Password"), text: "x" }); ok("a password is refused", /user's to type/.test(r.err), r); r = await act("type", { on: num(p, "Notes"), text: "two\nlines" }); ok("a longer field", r.ok?.value === "two\nlines", r);
r = await act("type", { on: num(p, "Editor"), text: "new words" }); ok("an editor", r.ok?.value?.trim() === "new words", r); r = await act("click", { on: num(p, "Upload") }); ok("a file is the user's", /file/.test(r.err), r);
r = await act("click", { on: num(p, "Late") }); r = await act("wait", { text: "came late", ms: 4000 }); ok("waits for words", !r.err, r); r = await act("wait", { text: "never", ms: 500 }); ok("and says when they do not come", /did not appear/.test(r.err), r);
r = await act("click", { on: num(p, "Route") }); ok("a script's route: the address follows", /route\/7/.test(r.ok?.url) && r.ok.title === "Route 7", r);
r = await act("click", { on: num(p, "Second page") }); ok(`a link (${r.ms} ms)`, r.ok?.title === "Second", r); ok("numbers of the old page are gone", /not on the page/.test((await act("click", { on: num(p, "Delete") })).err)); r = await act("back"); ok("back", /route\/7|4871\/$/.test(r.ok?.url), r);
let q = await act("read"); r = await act("click", { on: num(q, "In a new tab") }); await later(600); r = await act("where"); ok("a link for a new tab opens here", /second/.test(r.ok.url), r);
r = await act("look"); ok("a picture", r.ok?.pictures?.[0]?.png.length > 2000, r); console.log("   look", r.ms, "ms", r.ok.pictures[0].size, r.ok.page); r = await act("look", { times: 4, over: 600 }); ok("several in a row", r.ok?.pictures?.length === 4 && new Set(r.ok.pictures.map((x) => x.png)).size > 1, r.ok?.pictures?.map((x) => [x.at, x.size]));
r = await act("size", { text: "phone" }); ok("as a phone", r.ok?.size?.[0] === 390, r); r = await act("design"); ok("its design", /#e33|#ee3333/.test(r.ok?.design) && /go/.test(r.ok.design), r); await act("size", { text: "fit" });
await act("open", { url: U }); r = await act("key", { text: "ArrowDown" }); ok("a key", /key ArrowDown ArrowDown/.test(await log()), [r, await log()]); r = await act("key", { text: "shift+w" }); ok("a key with another held", /KeyW shift/.test(await log()), [r, await log()]); r = await act("key", { text: "nokey" }); ok("no such key", /no key/.test(r.err), r);
r = await act("scroll", { text: "bottom" }); r = await act("read"); ok("scrolls", /100%/.test(r.ok?.at), r.ok?.at); r = await act("scroll", { text: "nowhere to be found" }); ok("words that are not there", /not on the page/.test(r.err), r);
r = await act("open", { url: "file:///etc/hosts" }); ok("no file of this computer", /http/.test(r.err), r);
await end();
