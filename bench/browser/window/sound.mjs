// What a page plays, as the agent hears it: its files byte for byte, what its scripts make as a recipe, the recording of it,
// what set each off; a frame of its own site and one of another; a page that was open before; the speaker in the address bar;
// and a page that turns the listening against the user.
import { mkdtempSync, readFileSync } from "node:fs";
import { act, win, page, raw, is, later, ok, end, out } from "./app.mjs";
import { SOUNDS } from "./servers.mjs";
const U = "http://localhost:4871/", num = (r, w) => +(r.ok.lines.join("\n").match(new RegExp(`\\[(\\d+) [a-z ]+ "${w}`))?.[1] ?? 0), dir = mkdtempSync(`${out}/sounds-`);
const press = async (r, ...names) => { for (const n of names) { const c = await act("click", { on: num(r, n), more: true }); if (c.err) ok(`press ${n}`, false, c); } }, by = (h, e) => h.presses.filter((p) => p[0] <= e.t).at(-1)?.[1] ?? "";
let r = await act("heard", { most: 1 }); ok("nothing is heard before a page is there", !!r.err, r);
// listened to from its start
r = await act("listen", { ahead: true }); ok("it can be asked before a page is open", !r.err, r); await act("open", { url: `${U}sound.html` }); r = await act("listen"); ok("listens", !r.err, r);
let p = await act("read"); await later(1700); ok("a page that is listened to and plays nothing says nothing", page()?.sound === "", page()?.sound); await press(p, "Click", "Tone", "Noise"); let t = Date.now(); r = await act("heard", { most: 12 }); let h = r.ok; console.log(`   heard after ${Date.now() - t} ms`, JSON.stringify(h)?.slice(0, 1500));
ok("it ends once it is quiet", !r.err && Date.now() - t < 9000, r.err ?? Date.now() - t);
const file = h?.sounds.find((s) => s.what === "click.wav"), own = h?.sounds.find((s) => /filled in/.test(s.what)), e = (id) => h.all.find((x) => x.id === id), tone = h?.all.find((x) => /square/.test(x.text ?? "")), frame = h?.all.find((x) => /659/.test(x.text ?? ""));
ok("a sound of a file, with its address and what it is like", file?.url === `${U}click.wav` && file.size === SOUNDS["click.wav"].length && /tone of 8[78]\d Hz/.test(file.about), file); ok("how loud, and by which press", e(file?.id)?.way === "volume 0.4" && /Click/.test(by(h, e(file.id))), [e(file?.id), h?.presses]);
ok("a sound its script makes: the recipe", /^square 440 Hz → 220 Hz in 0\.1 s$/.test(tone?.text) && /lowpass at 800 Hz, volume 0\.3 → 0\.001 in 0\.2 s \(curve\)/.test(tone.way) && /Tone/.test(by(h, tone)), tone);
ok("a sound its script filled in", own?.long === 0.1 && e(own.id)?.way === "speed 1.5", [own, e(own?.id)]); ok("and what a frame of its own site plays, in its own numbers", frame?.text === "sine 659.255 Hz" && frame.way === "0.275 s long", h?.all);
ok("a frame of another site is not heard, only named", !h?.all.some((x) => /523/.test(x.text ?? "")) && h?.others?.length === 1 && h.others[0] === "http://127.0.0.1:4871/tone.html?hz=523", [h?.others, h?.all]);
const mix = h?.mix ?? []; ok("all of it is recorded", mix.length === 2 && mix.every((m) => m.secs > 0.3 && m.holes === 0), mix);
r = await act("files", { urls: ["s1", ...h.sounds.slice(1).map((s) => s.id), ...mix.map((m) => m.id), "s99"], dir }); const got = r.ok?.files ?? [], at = (u) => got.find((f) => f.url === u);
ok("the file comes byte for byte", at(file?.id)?.path?.endsWith("click.wav") && readFileSync(at(file.id).path).equals(SOUNDS["click.wav"]), got); ok("the one made by script as a file of its own", /\.wav$/.test(at(own?.id)?.path) && readFileSync(at(own.id).path).toString("latin1", 0, 4) === "RIFF", at(own?.id));
const wav = at("heard")?.path && readFileSync(at("heard").path), loud = wav && Array.from({ length: Math.floor((wav.length - 44) / 6) }, (_, i) => Math.abs(wav.readIntLE(44 + i * 6, 3) / 8388608)).reduce((a, b) => Math.max(a, b), 0); ok("the recording has it", loud > 0.05 && loud <= 1 && wav.readUInt16LE(34) === 24, [at("heard"), loud]); ok("a name nothing has is told", !!at("s99")?.error, at("s99"));
// so long as it is asked to; the page's own player; the speaker
await act("listen"); await press(p, "Music"); ok("a page that plays says so", await is(() => page()?.sound === "on", 4000), page()?.sound); t = Date.now(); r = await act("heard", { most: 2, given: true }); h = r.ok; ok("exactly as long as asked", Math.abs(Date.now() - t - 2000) < 1500, Date.now() - t);
const music = h?.sounds.find((s) => s.what === "theme.wav"); ok("music from a player: its file, its beat", music?.long === 8 && /120 beats a minute/.test(music.about) && /volume 0\.5, loops/.test(h.all.find((x) => x.id === music.id)?.way), [music, h?.all]); ok("what was heard before is not told again", h?.sounds.length === 1, h?.sounds);
await win("mute", { on: true }); ok("switched off by the user", page()?.sound === "off", page()?.sound); r = await act("read"); ok("and it stays off while the agent works on", page()?.sound === "off", page()?.sound);
await act("listen"); await press(p, "Tone"); r = await act("heard", { most: 2, given: true }); const still = r.ok?.mix[0]; r = await act("files", { urls: ["heard"], dir }); const off = r.ok?.files[0]?.path && readFileSync(r.ok.files[0].path); ok("a page switched off is recorded all the same", still?.secs > 0.3 && page()?.sound === "off" && !!off && Array.from({ length: Math.floor((off.length - 44) / 6) }, (_, i) => Math.abs(off.readIntLE(44 + i * 6, 3) / 8388608)).some((v) => v > 0.05), [still, r]); await win("mute", { on: false }); ok("and on again", await is(() => page()?.sound === "on", 4000), page()?.sound);
await press(p, "Stop"); ok("quiet again", await is(() => page()?.sound === "", 9000), page()?.sound);
// a page that was open before, in a reply of its own: nothing is left of the last one's listening
await act("end"); await act("open", { url: `${U}sound.html` });  p = await act("read"); await press(p, "Click"); await later(300);
await act("listen"); await press(p, "Click"); r = await act("heard", { most: 6 }); ok("one that was open before is heard from now on", r.ok?.late === true && r.ok.sounds[0]?.long === 0.25, r); await act("open", { url: `${U}second.html` }); r = await act("files", { urls: ["s1"], dir }); ok("a sound gone with its page is told", /gone with its page/.test(r.ok?.files[0].error), r);
r = await act("listen"); r = await act("heard", { most: 1 }); ok("a page without a sound", r.ok?.all.length === 0 && r.ok.sounds.length === 0, r);
// a page that turns it against the user
await act("open", { url: `${U}foe.html` }); p = await act("read"); const says = async (n) => { await act("click", { on: num(p, n) }); await is(async () => !!(await raw("return document.querySelector('#out').textContent")).ok, 4000); const t = (await raw("const o = document.querySelector('#out'), t = o.textContent; o.textContent = ''; return t")).ok; try { return JSON.parse(t); } catch { return t; } };
await act("listen"); let foe = await says("Ask the frame"); ok("a page gets nothing of a frame of another site through it", foe?.found === true && foe.own === true && foe.got.length === 0 && foe.reached !== true, foe);
const pressed = async () => (await act("heard", { most: 4 })).ok?.presses.map((x) => x[1]) ?? []; await act("heard", { most: 1 });
await act("listen"); await act("type", { on: num(p, "Word"), text: "" }); await act("key", { text: "q" }); let keys = await pressed(); ok("what is typed into a field is not told", keys.includes("a key") && !keys.some((k) => /key q/.test(k)), keys);
await raw("document.activeElement.blur(); return 1"); await act("listen"); await act("key", { text: "ArrowUp" }); keys = await pressed(); ok("a key of a game is", keys.includes("key ArrowUp"), keys);
await act("listen"); await says("Say nonsense"); r = await act("heard", { most: 2 }); ok("nonsense is left out, and the app goes on", r.ok?.sounds.length === 1 && r.ok.all.length === 1 && r.ok.mix.length === 0 && r.ok.others.length === 0, r);
await act("listen", { ahead: true }); await act("open", { url: `${U}foe.html` }); p = await act("read"); await act("listen"); await says("Give a text"); r = await act("heard", { most: 2 }); r = await act("files", { urls: ["s1", "s2"], dir }); ok("a text is no sound, whatever it calls itself", r.ok?.files.length === 2 && r.ok.files.every((f) => /is no sound/.test(f.error)), r);
await act("open", { url: `${U}foe.html` }); p = await act("read"); await act("listen"); await says("Say too much"); r = await act("heard", { most: 2 }); ok("more than somebody reads is not taken", !!r.err || r.ok.all.length <= 2000, r.err ?? r.ok?.all.length);
r = await act("read"); ok("the app and its page are there still", !r.err, r);
// the reply is over: nothing is left at work in the page, and one opened after it has nothing of ours
await act("open", { url: `${U}foe.html` }); await act("end"); await act("open", { url: `${U}foe.html` }); p = await act("read"); foe = await says("Ask the frame"); ok("nobody listens unasked", foe?.found === false && foe.own === true, foe);
await act("listen"); await act("open", { url: `${U}second.html` }); const waits = act("heard", { most: 20, given: true }); await later(300); await act("end"); r = await waits; ok("a stop ends the listening", /stopped/.test(r.err), r);
await end();
