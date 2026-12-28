// The agent listens to a page and keeps what it heard: the core, its loop (a stand-in model), the page; what the model is told,
// what lies in the project, what the user sees, and the player a sound opens in.
import { readFileSync } from "node:fs";
import { js, later, ok, end, until, text, press, say, log, shot, dir, os } from "./chat.mjs";
// (a frame of the page plays by itself: in Edge nothing does before a press)
const n = os === "win32" ? 2 : 3;
import { SOUNDS } from "./servers.mjs";
await say("hear please");
ok("it asks before it saves", await until(`return /Save this into the project\\?[\\s\\S]*2 sounds from localhost:4871 into assets/.test(document.querySelector("[data-asking]")?.innerText ?? "")`, 30000), await text()); await later(1000); await press("/^Save$/", "[data-asking] button");
ok("it is done", await until(`return /all of it in/.test(document.body.innerText)`, 30000), await text());
const told = log().flatMap((l) => l.last).map((m) => (typeof m.content === "string" ? m.content : JSON.stringify(m.content ?? ""))).filter((t) => /listened for/.test(t)).at(-1) ?? "";
ok("the model is told in words", new RegExp(`2\\. listened for [\\d.]+ s, ${n} sounds were played`).test(told) && /sine 659\.255 Hz[^\n]*not played: the page has to be pressed first/.test(told) === (n === 2) && /s1 click\.wav \(0\.25 s, 22 KB\) http:\/\/localhost:4871\/click\.wav: peak -\d+ dB/.test(told) && /press on “Tone”: square 440 Hz → 220 Hz in 0\.1 s/.test(told) && /heard: [\d.]+ s of what its scripts played/.test(told), told.slice(0, 1800)); console.log(`   ${told.slice(0, told.indexOf("\n\nHow this page")).length} characters of it\n${told.slice(0, 1400).replace(/^/gm, "   | ")}`);
const at = (n) => { try { return readFileSync(`${dir}/assets/${n}`); } catch { return null; } };
ok("the file is in the project, byte for byte", at("click.wav")?.equals(SOUNDS["click.wav"])); ok("and the recording", at("heard.wav")?.toString("latin1", 0, 4) === "RIFF" && at("heard.wav").length > 50000, at("heard.wav")?.length);
for (let still = 0; still < 3;) { still = (await js(`const all = document.querySelectorAll("[data-msg] button[aria-expanded=false]"); for (const b of all) b.click(); return all.length`)) ? 0 : still + 1; await later(300); }
const said = (await js(`return [...document.querySelectorAll("[data-msg]")].map((m) => m.innerText).join("\\n")`)).replace(/\s+/g, " "); ok("said to the user", new RegExp(`Heard ${n} sounds in [\\d.]+ s`).test(said) && /Saved assets[\\/]click\.wav/.test(said), said.slice(0, 1500)); await shot("hear-done");
ok("a sound of the answer can be opened", await press("/^assets.click.wav$/", "[data-msg] code[role=button]"), said.slice(-400));
ok("and played", await until(`return document.querySelector("[data-peek-dialog] button[aria-label=Play]:not([disabled])") && /0\\.3 s|0\\.2 s/.test(document.querySelector("[data-peek-dialog]").innerText)`, 6000), await js(`return document.querySelector("[data-peek-dialog]")?.innerText`)); await later(500); await shot("hear-player");
await press("/^Play$/", "[data-peek-dialog] button"); ok("to its end", await until(`return !document.querySelector("[data-peek-dialog] button[aria-label=Pause]") && !!document.querySelector("[data-peek-dialog] button[aria-label=Play]")`, 6000));
await end();
