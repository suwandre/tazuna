// What stays: a sign-in after a restart, until it is forgotten; a file loaded down; a small window a page opens.
import { existsSync, readFileSync } from "node:fs";
import { act, js, win, raw, page, events, is, later, again, home, os, ok, end } from "./app.mjs";
const U = "http://localhost:4871/", who = async () => { await act("open", { url: `${U}who` }); return (await act("read")).ok?.lines?.join(" "); }, num = (r, w) => +(r.ok.lines.join("\n").match(new RegExp(`\\[(\\d+) [a-z ]+ "${w}`))?.[1] ?? 0);
await act("open", { url: `${U}in` }); let w = await who(); ok("signed in", w === "ada kept", w); await later(1500);
await again(); w = await who(); ok("and still after a restart", w === "ada kept", w);
await win("site", { host: "localhost:4871", may: "forget" }); w = await who(); ok("forgotten: the cookie and the storage are gone", w === "nobody empty", w);
await act("open", { url: `${U}desk.html` }); let r = await act("read"); r = await act("click", { on: num(r, "Get the pack") }); const saved = () => events.filter((e) => e.event === "tazuna-browser-saved").at(-1)?.is;
ok("a file is loaded down", await is(() => saved()?.ok, 6000) && existsSync(saved().path ?? "") && readFileSync(saved().path, "utf8") === "PK not", [r, saved()]); ok("in the downloads", os === "win32" || saved()?.path === `${home}/Downloads/pack.zip`, saved()); ok("and the window says so", await is(async () => /pack\.zip is in your downloads/.test(await js("return document.body.innerText")), 3000)); ok("the agent hears where", !!r.ok?.saved && r.ok.saved === saved()?.path, r); ok("and the page stays", /desk\.html$/.test((await act("where")).ok.url) && !page()?.failed, page());
r = (await raw(`const e = document.querySelector('a[href="/pack.zip"]'), t = performance.now(); T.arm(e); setTimeout(() => e.click(), 300); return [await T.landed, performance.now() - t >= 295]`)).ok; ok("a link that leads to a file is known, also when its press comes late", r?.[0] === true && r[1], r); r = await act("where"); await later(500);
// (on a Mac it would open on the user's screen)
if (os !== "darwin") { r = await act("read"); await act("click", { on: num(r, "Sign in with a small window") }); ok("a small window answers its page and goes", await is(async () => /the small one said true/.test((await act("read")).ok?.lines?.join(" ") ?? ""), 6000), (await act("read")).ok?.lines); }
await end();
