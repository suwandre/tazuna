// Texts read aloud and music, made for real in the desktop window, for nothing: the real core in a home folder of its own, its
// window in a browser, and a stand-in where the models would be (made_window.mjs). Asked for at the box and by the agent; heard,
// one after the other; put in the project, changed, others, by the voice chosen last; stopped, failed, asked about first, opened
// again, and gone.
//   npx vite build --outDir DIST && (cd .. && cargo build) && PW=playwright node review/sounds.mjs DIST [SHOTS] [tazuna]
// LOOK=light; ENGINE=webkit; SOUNDS: a folder of recordings (voice-1.wav, theme-1.wav) it gives in place of its own tones.
import { createServer } from "node:http";
import fs from "node:fs";
import path from "node:path";
import { asked, MODEL, ok, PLAY, sleep, stage } from "../../bench/phone_stage.mjs";
import { exe, files, until, windowOn } from "./made_window.mjs";

// ── who reads and who plays: LATER waits, FAIL cannot, all others get a tone as long as their words ──
/** Words of a tone, each fading, as a WAV. */
function tone(hz, secs, rate = 22050) {
  const n = Math.floor(secs * rate), b = Buffer.alloc(44 + n * 2);
  b.write("RIFF", 0); b.writeUInt32LE(36 + n * 2, 4); b.write("WAVEfmt ", 8); b.writeUInt32LE(16, 16); b.writeUInt16LE(1, 20); b.writeUInt16LE(1, 22); b.writeUInt32LE(rate, 24); b.writeUInt32LE(rate * 2, 28); b.writeUInt16LE(2, 32); b.writeUInt16LE(16, 34); b.write("data", 36); b.writeUInt32LE(n * 2, 40);
  for (let i = 0; i < n; i++) { const t = i / rate, w = (t * 2.6) % 1; b.writeInt16LE(Math.round(Math.sin(2 * Math.PI * hz * t) * 14000 * Math.sin(Math.PI * Math.min(1, w * 1.25)) * (0.4 + 0.6 * Math.abs(Math.sin(t * 1.7)))), 44 + i * 2); }
  return b;
}
/** A real MP3 with nothing to hear in it: frames whose every setting is zero (MPEG 1 layer 3, 128 kbit/s, 44.1 kHz). */
export const still = (secs) => Buffer.concat(Array.from({ length: Math.ceil(secs * 38.28) }, () => { const f = Buffer.alloc(417); f.set([0xff, 0xfb, 0x90, 0x00]); return f; }));
const kept = (kind) => (process.env.SOUNDS ? fs.readdirSync(process.env.SOUNDS).filter((f) => new RegExp(`^${kind}-\\d\\.wav$`).test(f)).map((f) => fs.readFileSync(path.join(process.env.SOUNDS, f))) : []);
const READ = kept("voice"), TUNES = kept("theme");
const VOICES = [["moira-en", "Moira - Warm", "en", "female", "Irish"], ["daniel-en", "Daniel - Calm", "en", "male", "British"], ["karen-en", "Karen - Clear", "en", "female", "Australian"], ["oliver-en", "Oliver - Bright", "en", "male", "American"], ["samantha-en", "Samantha - Friendly", "en", "female", "American"], ["greta-de", "Greta - Ruhig", "de", "female", "German"]]
  .map(([id, name, language, gender, accent]) => ({ id, name, language, gender, accent }));
const heard = []; let held = [];
const there = createServer((q, r) => { let t = ""; q.on("data", (d) => (t += d)); q.on("end", async () => {
  const json = (code, v) => { r.writeHead(code, { "content-type": "application/json" }); r.end(JSON.stringify(v)); };
  if (q.url.startsWith("/v1/audio/voices")) return json(200, { data: VOICES });
  const b = JSON.parse(t || "{}"), words = b.input ?? JSON.stringify(b.messages?.[0]?.content ?? ""), n = heard.push({ url: q.url, key: q.headers.authorization, voice: b.voice, how: b.instructions, words }) - 1;
  if (words.includes("LATER")) await new Promise((go) => held.push(go)); else await sleep(500 + 350 * (n % 3));
  if (words.includes("FAIL")) return json(500, { error: { message: "the model is busy" } });
  if (q.url.endsWith("/audio/speech")) { r.writeHead(200, { "content-type": "audio/mpeg" }); return r.end(READ[n % READ.length] ?? (b.voice === "moira-en" ? still(2.4) : tone(150 + 40 * (n % 5), 1.6 + 0.4 * (n % 3)))); }
  // (music comes as a chat's answer, in pieces, each of them base64 of its own)
  const tune = TUNES[n % TUNES.length] ?? tone(330, 12), cut = Math.floor(tune.length / 6) * 2; r.writeHead(200, { "content-type": "text/event-stream" });
  for (let i = 0; i < tune.length; i += cut) { r.write(`data: ${JSON.stringify({ choices: [{ delta: { audio: { data: tune.subarray(i, i + cut).toString("base64") } } }] })}\n\n`); await sleep(20); }
  r.end(`data: ${JSON.stringify({ choices: [{ delta: {}, finish_reason: "stop" }], usage: { cost: 0.04 } })}\n\ndata: [DONE]\n\n`);
}); });
await new Promise((r) => there.listen(0, "127.0.0.1", r));
const url = `http://127.0.0.1:${there.address().port}/v1`;
const READER = { job: "voice", id: "mortera:stand-in", name: "Cloud Reader", via: "Mortera", model: "cloud-reader", url, var: "MORTERA_API_KEY", price: 0.08, each: "letters", edits: true, sizes: {} };
const PLAYER = { job: "music", id: "openrouter:stand-in", name: "Lyre Clip", via: "OpenRouter", model: "lyre-clip", url, var: "OPENROUTER_API_KEY", price: 0.04, each: "one", edits: false, sizes: {} };

const s = await stage(exe, null, { SUBROUTER_API_KEY: "", OPENROUTER_API_KEY: "test", MORTERA_API_KEY: "test", TAZUNA_SYNC: "http://127.0.0.1:9" }, "foldfox");
const setting = path.join(s.home, ".config/tazuna/jobs.json"), data = path.join(s.home, ".local/share/tazuna"), save = (v) => fs.writeFileSync(setting, JSON.stringify(v));
fs.mkdirSync(path.dirname(setting), { recursive: true }); save({ voice: READER, music: PLAYER }); fs.mkdirSync(data, { recursive: true }); fs.mkdirSync(path.join(s.repo, "assets/audio"), { recursive: true });
// (a list of today's, so that nobody is asked for one: two that read, one free of them, and one that makes sounds by the second)
fs.writeFileSync(path.join(data, "openrouter-voices.json"), JSON.stringify({ data: [{ id: "a/reader-two", name: "Reader Two", in: 0.000015, out: 0, voices: ["Ann", "Bo"], formats: ["mp3"], how: true }, { id: "a/reader-free:free", name: "Reader Free", in: 0, out: 0, voices: [], formats: ["mp3"], how: false }, { id: "a/seed-sound", name: "Seed Sound", in: 0, out: 0.0025, voices: [], formats: ["mp3"], how: false }] }));

Object.assign(PLAY, { LINES: [[["make", { kind: "voice", prompt: "Welcome back, little fox.", title: "The greeting", voice: "a calm British man", how: "softly", count: 2, put: "assets/audio/greeting.mp3" }], ["make", { kind: "music", prompt: "a slow theme for a forest at dusk, harp", title: "Forest theme", put: "assets/audio/theme.mp3" }]], "Both are on the cards."],
  DEAR: [[["make", { kind: "voice", prompt: "Once upon a time.", title: "The story", count: 3 }]], "All right, that is that."], "Still there": [[], "Still here."] });
const first = s.openWindow(); await until("the core", () => first.view); first.say({ op: "model", ...MODEL }); first.say({ op: "mode", mode: "auto" }); first.say({ op: "send", text: "Which sounds suit the start screen?" });
await until("a chat from before", () => first.blocks.at(-1)?.kind === "done", 20_000);
// (asked for, and changed in the same breath: the answer begun before the change does not take the place of the one after it)
let told, tellings = 0; for (const t of ["jobs", "settings"]) Object.defineProperty(first.heard, t, { set: (v) => { told = v.jobs.list.find((j) => j.id === "voice").pick; tellings += t === "settings"; } });
const stood = []; for (let i = 0; i < 4; i++) { const was = tellings; first.say({ op: "jobs", ask: true }); first.say({ op: "jobs", job: "voice", pick: null }); await until("the settings", () => tellings > was, 20_000); await sleep(700); stood.push(told); save({ voice: READER, music: PLAYER }); }
ok("a voice turned off stays off in the window", stood.every((v) => v === null), stood); first.p.kill();
const { p, shot, has, box, side, over } = await windowOn(s), voice = () => p.locator("[data-made=voice]").last(), music = () => p.locator("[data-made=music]").last();
const send = async (t) => { await box.fill(t); await box.press("Enter"); }, rows = (n, c = voice()) => c.getByRole("radio").count().then(async (k) => k - (await c.getByRole("radiogroup", { name: "Which round" }).getByRole("radio").count()) === n);
const plays = (c, n) => c.getByRole("button", { name: /^(Play|Pause)$/ }).and(p.locator(":enabled")).count().then((k) => k === n), line = async () => (await p.locator("[data-composer]").innerText()).replace(/\s+/g, " "), done = (c, n) => until(`${n} to be heard`, () => plays(c, n), 15_000);
const WORDS = "The forest folds itself at dusk.", names = async () => (await voice().locator("[role=radiogroup][aria-label='Which voice'] [role=radio]").allInnerTexts()).map((t) => t.split("\n")[0].trim());

try {
  await until("the chat is listed", () => side.getByText("Which sounds suit").first().isVisible(), 20_000);
  await side.getByText("Which sounds suit").first().click(); await until("and opens", () => has("Hello from the stand-in."));
  // ── a line, read by three ──
  await until("who reads is known", async () => { await box.fill("/speak "); return has("It doesn’t use your plan."); });
  ok("what letters cost, before there are any", /Read aloud in three voices by Cloud Reader, \$0\.08 for 1,000 letters\./.test(await line()), await line());
  await box.fill(`/speak ${WORDS}`); await sleep(150); ok("then what these cost, all three", /by Cloud Reader, about \$0\.007[67]\d?\./.test(await line()), await line()); await shot("1-speak");
  await p.getByRole("button", { name: "three voices" }).click(); ok("nobody was chosen before", (await p.getByRole("menuitem").count()) === 3); await p.keyboard.press("Escape");
  await box.press("Enter"); await until("the card is there at once", () => has("Speaking"), 2000); await shot("2-speaking", true);
  await done(voice(), 3); await until("it is over", () => voice().getByRole("button", { name: "Other voices" }).isVisible()); const one = await names(); ok("three voices with their names, for an English line", one.length === 3 && !one.includes("Greta"), one); await shot("3-voices");
  ok("its price on it, the words once", (await voice().innerText()).includes("$0.007") && (await voice().getByText(WORDS).count()) === 1, await voice().innerText());
  // ── one after the other ──
  await voice().getByRole("button", { name: "Play" }).nth(0).click(); await until("it plays", async () => (await voice().getByRole("button", { name: "Pause" }).count()) === 1);
  await voice().getByRole("button", { name: "Play" }).nth(0).click(); await sleep(150); ok("the second alone is heard then, and is the one chosen", (await voice().getByRole("button", { name: "Pause" }).count()) === 1 && (await voice().getByRole("radio", { checked: true }).innerText()).startsWith(one[1]), await voice().getByRole("radio", { checked: true }).innerText());
  await until("it ends", async () => (await voice().getByRole("button", { name: "Pause" }).count()) === 0);
  await voice().getByRole("button", { name: "Put in the project" }).click(); await until("it says where", () => voice().getByRole("button", { name: "Take out" }).isVisible());
  const put = path.join(s.repo, "assets/audio", files(path.join(s.repo, "assets/audio"))[0] ?? "none"), kept_ = files(path.join(data, "made")).flatMap((c) => files(path.join(data, "made", c)).map((f) => path.join(data, "made", c, f)));
  ok("in the folder the project has for sounds", kept_.length === 3 && fs.existsSync(put) && /the-forest-folds/.test(put), [put, kept_]);
  // ── told how, others, and the same one again ──
  await voice().getByRole("button", { name: "Change it…" }).click(); await p.keyboard.type("Slower, like a secret"); await sleep(100); await shot("4-change"); await p.keyboard.press("Enter"); await until("read once more", () => rows(1), 15_000); await done(voice(), 1);
  ok("by the same voice, told how", heard.at(-1).how === "Slower, like a secret" && heard.at(-1).voice.startsWith(one[1].toLowerCase()), heard.at(-1)); await shot("5-changed");
  await voice().getByRole("button", { name: "Other voices" }).click(); await until("others", async () => (await voice().getByRole("radio", { name: "Others", exact: true }).count()) === 1); await until("done", () => voice().getByRole("button", { name: "Other voices" }).isVisible(), 15_000); const two = await names(); ok("they are others", two.length > 0 && two.every((x) => !one.includes(x)), two);
  await box.fill("/speak Good night, forest."); await p.getByRole("button", { name: "three voices" }).click(); const his = p.getByRole("menuitem", { name: new RegExp(`${one[1]}’s voice`) }); await his.waitFor(); await shot("6-whose"); await his.click();
  ok("one voice, one price", new RegExp(`Read aloud in ${one[1]}’s voice by Cloud Reader, about \\$0\\.0015`).test(await line()), await line()); await box.press("Enter"); await until("its card", () => has("Good night, forest.")); await done(voice(), 1); ok("the one chosen last reads it", heard.at(-1).voice.startsWith(one[1].toLowerCase()), heard.at(-1));
  // ── music ──
  await box.fill("/music a slow theme for a forest at dusk"); await sleep(150); ok("one track and its price", /One track with Lyre Clip, about \$0\.04\./.test(await line()), await line()); await box.press("Enter"); await until("at once, too", () => has("Composing"), 2000); await done(music(), 1); await until("over", () => music().getByRole("button", { name: "Another" }).isVisible()); await shot("7-music");
  ok("a theme goes round and round", (await music().getByRole("button", { name: "Play it round and round" }).getAttribute("aria-pressed")) === "true" && (await music().innerText()).includes("$0.04"), await music().innerText());
  await music().getByRole("button", { name: "Change it…" }).click(); await p.keyboard.type("Slower, with a flute"); await p.keyboard.press("Enter"); await until("made anew", () => heard.at(-1).words.includes("But with this change: Slower, with a flute")); await until("the second round", () => music().getByRole("radio", { name: "Slower, with a flute" }).isVisible()); await done(music(), 1); await until("over again", () => music().getByRole("button", { name: "Another" }).isVisible());
  // ── the model you talk to hears of it, and has some made itself ──
  await send("What do you think of them?"); await until("an answer", async () => (await p.getByText("Hello from the stand-in.").count()) === 2, 20_000);
  const said = JSON.stringify(asked.at(-1).filter((m) => m.role === "user").at(-1).content); ok("it is told, with the voice", said.includes("the user had these made without you") && said.includes(`(${one[1]})`), said); ok("and you see that it was", await has("Told the model what you had made"));
  await send("LINES for the start page"); await until("both cards, and its answer", async () => (await has("The greeting")) && (await has("Forest theme")) && (await has("Both are on the cards.")), 25_000); await done(voice(), 2); await done(music(), 1);
  const him = await names(); ok("the voice it wished for, first", him[0] === "Daniel" && heard.some((x) => x.how === "softly" && x.voice === "daniel-en"), him); await until("its receipt", () => voice().getByRole("button", { name: "Put in the project" }).isVisible()); await shot("8-agent");
  ok("its steps", (await p.locator("main").innerText()).match(/made (2 voices|music)/gi)?.length >= 1, (await p.locator("main").innerText()).slice(-600));
  await music().getByRole("button", { name: "Put in the project" }).click(); await until("the theme at its place", () => files(path.join(s.repo, "assets/audio")).some((f) => /^theme\.(mp3|wav)$/.test(f)));
  // ── asked first ──
  save({ ...JSON.parse(fs.readFileSync(setting)), ask_from: 0 }); await send("DEAR one please"); await until("the question", () => has(/Have 3 voices read this for about \$0\.004/)); await shot("9-asked"); const before = heard.length;
  await p.getByRole("button", { name: /^Don’t/ }).click(); await until("a no is a no", () => has("Not made: you said no.")); await until("and it goes on", () => has("All right, that is that.")); ok("nobody read it", heard.length === before);
  // ── stopped, and failed ──
  await send("/speak LATER, says the owl"); await until("asked for", () => held.length === 1 || held.length === 3); await voice().getByRole("button", { name: "Stop" }).click(); await until("says what is still coming", () => has(/already on the way: (it|they) may still come/)); await shot("10-stopped");
  held.splice(0).forEach((go) => go()); await until("what came after all is kept", async () => (await names()).length > 0 && !(await has("already on the way")));
  await send("/music FAIL a storm"); await until("why it did not work", () => has("the model is busy")); await until("and it can be tried again", () => music().getByRole("button", { name: "Try again" }).isVisible()); await shot("11-failed");
  // ── picked at the box: no command then ──
  await p.locator("[data-composer]").getByRole("button", { name: /Stand In|stand-in/i }).first().click(); await p.getByRole("tab", { name: "Voices" }).or(p.getByRole("button", { name: "Voices", exact: true })).or(p.getByRole("radio", { name: "Voices" })).first().click(); await shot("12-pick"); await p.getByRole("button", { name: /Reader Free/ }).first().click();
  await until("the box says what to write", async () => (await box.getAttribute("placeholder")).startsWith("Write what is read aloud")); await box.fill("Hello there"); await sleep(150); ok("free, one that names no voices, and the way back", /Read aloud three times, free\..*Back to/.test(await line()), await line()); await p.getByRole("button", { name: /^Back to/ }).click(); await box.fill("");
  // ── opened again, and the settings ──
  await p.reload(); await until("listed", () => side.getByText("Which sounds suit").first().isVisible(), 20_000); await side.getByText("Which sounds suit").first().click(); await until("all cards again", async () => (await p.locator("[data-made]").count()) >= 8, 15_000); await until("and they play", async () => (await p.locator("[data-made]").getByRole("button", { name: "Play", exact: true }).and(p.locator(":enabled")).count()) >= 8, 15_000);
  await side.getByRole("button", { name: /^Settings/ }).click(); const d = p.getByRole("dialog", { name: "Settings" }); await d.getByRole("button", { name: "Models by job" }).click(); await until("both rows", async () => (await d.getByRole("button", { name: "Voices: Cloud Reader" }).isVisible()) && (await d.getByRole("button", { name: "Music and sounds: Lyre Clip" }).isVisible())); await shot("13-settings");
  await d.getByRole("button", { name: /^Music and sounds:/ }).click(); const k = p.getByRole("dialog", { name: "Model for: Music and sounds" }); await k.waitFor(); await shot("14-picker"); ok("what each price is for", /Seed Sound[\s\S]*\$0\.0025 a second/.test(await k.innerText()) && /Lyre Clip[\s\S]*\$0\.04 a track/.test(await k.innerText()), await k.innerText()); await p.keyboard.press("Escape");
  await d.getByRole("button", { name: "Delete all…" }).click(); ok("said for sounds too", await d.getByText("The cards in your chats are empty then.").isVisible()); await d.getByRole("button", { name: "Delete", exact: true }).click(); await until("none are left", () => d.getByText("Nothing made yet").isVisible()); ok("the project's own stay", files(path.join(s.repo, "assets/audio")).length === 2, files(path.join(s.repo, "assets/audio")));
  await d.getByRole("button", { name: /^Voices:/ }).click(); await p.getByRole("button", { name: "Turn off" }).click(); await until("off", () => d.getByRole("button", { name: "Voices: Off" }).isVisible()); await p.keyboard.press("Escape"); await sleep(300);
  await p.reload(); await side.getByText("Which sounds suit").first().click(); await until("a card without its sound says so", () => has("It cannot be played: it is not here any more."), 15_000); await shot("15-gone");
  await box.fill("/speak a line"); await until("off: it asks for a model", () => has("No model does this yet.")); await box.fill("");
} catch (e) { await over.wrong(e); }
ok("nobody but the stand-in was asked, with the right key", heard.every((x) => x.key === "Bearer test"));
await over(() => there.close());
