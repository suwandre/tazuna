// The window with a project and the stand-in model, and what a user does in it.
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { basename } from "node:path";
import { js, until, text, ok, BOX, inv, tid, project, opened, home, out, os } from "./app.mjs";
export * from "./app.mjs";

// (off the Mac only a real click moves the keyboard between two pages of a window)
export const box = async () => { if (os === "darwin") return js(`${BOX}.focus(); return 1`); const { hand } = await import("./app.mjs"), r = await js(`const r = ${BOX}.getBoundingClientRect(); return [r.left + 60, r.top + r.height / 2]`); await hand.click(...r); };
export const idle = () => until(`return !!document.querySelector("[data-composer] button[aria-label=Send]") && !document.querySelector("[data-composer] button[aria-label=Stop]")`);
export const log = () => readFileSync(`${out}/model.log`, "utf8").trim().split("\n").filter(Boolean).map((l) => JSON.parse(l)).filter((l) => l.home === basename(home)), heard = () => readFileSync(`${out}/model.log`, "utf8").trim().split("\n").filter((l) => l.startsWith('{"heard"')).map((l) => JSON.parse(l).heard), lastTool = () => log().flatMap((l) => l.last.filter((m) => m.role === "tool").map((m) => m.content)).at(-1) ?? "";

export const dir = `${home}/shop`; mkdirSync(`${dir}/.git`, { recursive: true }); writeFileSync(`${dir}/README.md`, "shop\n");
await project(dir);
const server = () => inv("op", { tid: tid(), msg: { op: "model_server", req: 1, name: "Stand-in", url: "http://127.0.0.1:4872/v1", model: "stand-in" } });
const there = async (ask) => { for (let i = 0; i < 4; i++) { if (ask) await ask(); if (await until(`return /Stand In/.test(document.querySelector("[data-composer]")?.innerText ?? "")`, 5000)) return; } ok("the stand-in model is there", false, await text()); };
// (asked again: a core just built takes seconds to start, and what comes before that is lost)
await there(server);
// (a conversation of its own, on Claude until its core has found that nobody is signed in there)
await opened(dir); await there();
