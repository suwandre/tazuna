// The user's turn to sign in, and what the agent saves into the project.
import { existsSync } from "node:fs";
import { js, page, later, ok, end, until, text, press, say, idle, lastTool, tid, inv, dir } from "./chat.mjs";
// signing in: its question goes by itself
await say("login please"); ok("asks to sign in", await until(`return /Please sign in on localhost/.test(document.querySelector("[data-asking]")?.innerText ?? "")`)); await inv("browser", { tid: tid(), msg: { do: "state" } }); await later(300); ok("whose turn it is", page().holder === "login", page());
await later(700);
await press("/^Go on without/", "[data-asking] button"); ok("going on without is told", await until(`return /You are in\\./.test(document.body.innerText)`) && /goes on without signing in/.test(lastTool()), lastTool()); await idle(); await later(300);
// saving into the project
await say("save please"); ok("asks to save", await until(`return /Save this into the project\\?\\s*A file from localhost:4871 into assets/.test(document.querySelector("[data-asking]")?.innerText ?? "")`)); await later(900); await press("/^Save/", "[data-asking] button"); ok("saved into the project", await until(`return /Saved it\\./.test(document.body.innerText)`, 15000) && existsSync(`${dir}/assets/a.mp3`), (await text())?.slice(-900)); ok("its design was read", /fonts?|type/i.test(lastTool()) && /saved assets[\\/]a\.mp3 \(7 B\)/.test(lastTool()), lastTool().slice(0, 600)); await idle();
await end();
