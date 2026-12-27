// The window with a project and the stand-in model, and what a user does in it.
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { basename } from "node:path";
import { js, page, events, later, ok, end, home, out, is, os } from "./app.mjs";
export * from "./app.mjs";

/** `code` in the window until it gives something. */
export const until = async (code, ms = 9000) => { for (const over = Date.now() + ms; Date.now() < over; await later(120)) { const v = await js(code, 1500); if (v) return v; } return null; };
export const text = () => js(`return document.body.innerText`), press = (re, css = "button") => js(`const b = [...document.querySelectorAll(${JSON.stringify(css)})].find((b) => ${re}.test(b.innerText.trim()) || ${re}.test(b.getAttribute("aria-label") ?? "")); b?.click(); return !!b`);
export const inv = (cmd, o) => js(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(cmd)}, ${JSON.stringify(o)}); return 1`), menu = (id) => inv("plugin:event|emit", { event: "menu", payload: id }), tid = () => events.filter((e) => e.event === "view").at(-1)?.tid;
const BOX = `document.querySelector("[data-composer] textarea:not([aria-hidden])")`, write = (into, kind, t) => `const b = ${into}; b.focus(); Object.getOwnPropertyDescriptor(${kind}.prototype, "value").set.call(b, ${JSON.stringify(t)}); b.dispatchEvent(new Event("input", { bubbles: true }));`;
/** A message sent; an address opened; the message box clicked. */
export const say = async (t) => { await js(`${write(BOX, "HTMLTextAreaElement", t)} return 1`); await later(250); await js(`document.querySelector("[data-composer] button[aria-label=Send]")?.click(); return 1`); };
export const go = (url) => js(`${write(`document.querySelector("[data-address]")`, "HTMLInputElement", url)} b.form.requestSubmit(); return 1`);
// (off the Mac only a real click moves the keyboard between two pages of a window)
export const box = async () => { if (os === "darwin") return js(`${BOX}.focus(); return 1`); const { hand } = await import("./app.mjs"), r = await js(`const r = ${BOX}.getBoundingClientRect(); return [r.left + 60, r.top + r.height / 2]`); await hand.click(...r); };
export const idle = () => until(`return !!document.querySelector("[data-composer] button[aria-label=Send]") && !document.querySelector("[data-composer] button[aria-label=Stop]")`);
export const log = () => readFileSync(`${out}/model.log`, "utf8").trim().split("\n").filter(Boolean).map((l) => JSON.parse(l)).filter((l) => l.home === basename(home)), lastTool = () => log().flatMap((l) => l.last.filter((m) => m.role === "tool").map((m) => m.content)).at(-1) ?? "";

export const dir = `${home}/shop`; mkdirSync(`${dir}/.git`, { recursive: true }); writeFileSync(`${dir}/README.md`, "shop\n");
await js(`localStorage.setItem("tazuna.setup", "1"); localStorage.setItem("tazuna.projects", ${JSON.stringify(JSON.stringify([dir]))}); window.__old = true; setTimeout(() => location.reload(), 30); return 1`);
await until(`return !window.__old && document.querySelector("#root")?.childElementCount > 0`, 15000); await later(1500);
if (!(await is(() => !!tid(), 15000))) { ok("a conversation", false, await text()); await end(); }
await inv("op", { tid: tid(), msg: { op: "model_server", req: 1, name: "Stand-in", url: "http://127.0.0.1:4872/v1", model: "stand-in" } }); await later(1200);
if (!(await until(`if (/What are we working on in shop/.test(document.body.innerText)) return true; [...document.querySelectorAll("button")].find((b) => /^shop\\s*(~|[A-Z]:)/.test(b.innerText.trim()))?.click(); return false`, 15000))) { ok("in the project", false, await text()); await end(); }
await later(900);
