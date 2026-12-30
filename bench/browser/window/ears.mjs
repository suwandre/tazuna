// A model that cannot hear has what the page played listened to by one that can (src/hear.rs; both stand-ins): the recording
// comes out of the window, goes to the listener as a sound, and what was heard comes back, is told to the user, and can be
// played as it was then, out of tazuna's own folder.
import { readdirSync, statSync, writeFileSync } from "node:fs";
import { js, later, ok, end, until, text, press, say, log, heard, shot, home } from "./chat.mjs";
const url = "http://127.0.0.1:4872/v1", way = { id: "stand-in:m", name: "Stand-in Ears", via: "Here", model: "ears", url, var: "VLLM_API_KEY", price: [1, 5], way: "input_audio", by: [["ears", [1, 5]]] };
writeFileSync(`${home}/.config/tazuna/ears.json`, JSON.stringify({ on: true, pick: way, tried: { [way.id]: { how: "heard" } } }));
await say("ears please");
ok("it is done", await until(`return /The tone falls, as it should/.test(document.body.innerText)`, 40000), await text());
const told = log().flatMap((l) => l.last).filter((m) => m.role === "tool").map((m) => (typeof m.content === "string" ? m.content : (m.content ?? []).map((c) => c.text ?? "").join(" ")));
ok("the page's answer says who can tell how it sounds", told.some((t) => /\(hear with path "heard" tells how it sounds\)/.test(t)), told.slice(0, 2));
const h = heard()[0]; ok("the listener got the recording as a sound", heard().length === 1 && h.wav && h.rate <= 24000 && h.secs > 0.2 && h.secs < 20 && /It asks: Does the tone fall\?$/.test(h.asks), h);
const back = told.find((t) => /^Heard by/.test(t)) ?? ""; ok("what it heard comes back, the answer first, with what was measured", /^Heard by Stand-in Ears through Here, \$0\.0002\. It can mishear a detail; what is measured is exact\.\nMeasured: [\d.]+ s, peak (?:-\d+|0) dB[^\n]*\nYes, it falls\.\n0\.1 s: A buzzy tone that falls quickly\.$/.test(back), back);
ok("a recording that is not there is said to be gone, and looked for nowhere else", told.some((t) => /^Not heard: heard-7: there is no such recording \(any more\): listen again/.test(t)), told.slice(-1));
const kept = readdirSync(`${home}/.local/share/tazuna/heard`); ok("the sound is kept once", kept.length === 1 && statSync(`${home}/.local/share/tazuna/heard/${kept[0]}`).size > 10000, kept);
for (let still = 0; still < 3;) { still = (await js(`const all = document.querySelectorAll("[data-msg] button[aria-expanded=false]"); for (const b of all) b.click(); return all.length`)) ? 0 : still + 1; await later(300); }
const said = (await js(`return [...document.querySelectorAll("[data-msg]")].map((m) => m.innerText).join("\\n")`)).replace(/\s+/g, " ");
ok("said to the user", /listened to \d recordings?/i.test(said) && /Listened to the page.s recording/.test(said) && /Asked: Does the tone fall\? Yes, it falls\. 0\.1 s A buzzy tone that falls quickly\./.test(said) && /Heard by Stand-in Ears through Here/.test(said), said.slice(0, 1800));
ok("its receipt says who was paid for it", /Paid to Here for listening \$0\.000\d+/.test(said) && /Tools [^$]*listened to \d recordings?[^$]*\$0\.000\d+/.test(said), said.slice(-900)); ok("and there to play", await until(`return !!document.querySelector("[data-msg] button[aria-label=Play]:not([disabled])")`, 6000), said.slice(-600)); await shot("ears-done");
await press("/^Play$/", "[data-msg] button"); ok("to its end", await until(`return !document.querySelector("[data-msg] button[aria-label=Pause]") && !!document.querySelector("[data-msg] button[aria-label=Play]")`, 9000));
await end();
