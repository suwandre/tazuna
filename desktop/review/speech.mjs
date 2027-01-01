// What was said, as text, for real in the desktop window and for nothing: the real core in a home folder of its own, its window
// in a browser, and a stand-in where the models would be (made_window.mjs). A recording attached and written down for the agent;
// one asked for at the box; its lines played, its speakers named, its text put in the project; stopped, failed, tried again; one
// that says no times; a message spoken into the browser's own false microphone (Chromium's alone); opened again, and switched off.
//   npx vite build --outDir DIST && (cd .. && cargo build) && PW=playwright node review/speech.mjs DIST [SHOTS] [tazuna]
// LOOK=light; ENGINE=webkit
import { createServer } from "node:http";
import fs from "node:fs";
import path from "node:path";
import { asked, MODEL, ok, PLAY, sleep, stage } from "../../bench/phone_stage.mjs";
import { exe, files, until, windowOn } from "./made_window.mjs";

const chromium = (process.env.ENGINE || "chromium") === "chromium";
/** Words of a tone, each fading, as a WAV. */
function tone(hz, secs, rate = 16000) {
  const n = Math.floor(secs * rate), b = Buffer.alloc(44 + n * 2);
  b.write("RIFF", 0); b.writeUInt32LE(36 + n * 2, 4); b.write("WAVEfmt ", 8); b.writeUInt32LE(16, 16); b.writeUInt16LE(1, 20); b.writeUInt16LE(1, 22); b.writeUInt32LE(rate, 24); b.writeUInt32LE(rate * 2, 28); b.writeUInt16LE(2, 32); b.writeUInt16LE(16, 34); b.write("data", 36); b.writeUInt32LE(n * 2, 40);
  for (let i = 0; i < n; i++) { const t = i / rate, w = (t * 2.6) % 1; b.writeInt16LE(Math.round(Math.sin(2 * Math.PI * hz * t) * 14000 * Math.sin(Math.PI * Math.min(1, w * 1.25))), 44 + i * 2); }
  return b;
}
/** A form's parts: a file's as its bytes. */
function parts(kind, b) {
  const edge = Buffer.from(`--${/boundary=(.+)$/.exec(kind)[1]}`), all = {};
  for (let at = b.indexOf(edge), next; (next = b.indexOf(edge, at + 1)) > 0; at = next) { const p = b.subarray(at + edge.length + 2, next - 2), cut = p.indexOf("\r\n\r\n"), head = p.subarray(0, cut).toString(); all[/name="([^"]+)"/.exec(head)[1]] = /filename=/.test(head) ? p.subarray(cut + 4) : p.subarray(cut + 4).toString(); }
  return all;
}
// ── who writes down: "scribe" says when and who, "plain" the words alone ──
const heard = []; let hold = 0, held = [], broken = 0, words = "Fold the fox twice.";
const CALL = [[0.4, 4.1, "We keep the round logo.", 0], [4.6, 9.2, "And the start page?", 1], [9.8, 14.9, "It stays dark. I send you the text by Friday.", 0], [15.4, 19, "Good, then we are done.", 1]].map(([start, end, text, speaker]) => ({ start, end, text, speaker }));
const there = createServer((q, r) => { const all = []; q.on("data", (d) => all.push(d)); q.on("end", async () => {
  const json = (code, v) => { r.writeHead(code, { "content-type": "application/json" }); r.end(JSON.stringify(v)); };
  if (!q.url.endsWith("/audio/transcriptions")) return json(404, { error: { message: "there is nothing here" } });
  const f = parts(q.headers["content-type"], Buffer.concat(all)), wav = f.file; heard.push({ key: q.headers.authorization, model: f.model, bytes: wav.length, wav });
  if (hold) { hold--; await new Promise((go) => held.push(go)); } else await sleep(700);
  if (broken) { broken--; return json(503, { error: { message: "the model is busy" } }); }
  const short = wav.length < 16000 * 2 * 15;
  json(200, f.model === "plain" ? { text: "We keep the round logo. The start page stays dark." } : short ? { text: words } : { text: CALL.map((c) => c.text).join(" "), segments: CALL });
}); });
await new Promise((r) => there.listen(0, "127.0.0.1", r));
const url = `http://127.0.0.1:${there.address().port}/v1`;
const SCRIBE = { job: "write", id: "mortera:scribe", name: "Night Scribe", via: "Mortera", model: "scribe", url, var: "MORTERA_API_KEY", price: 0.36, each: "one" }, PLAIN = { ...SCRIBE, id: "mortera:plain", name: "Plain Scribe", model: "plain" };

const s = await stage(exe, null, { SUBROUTER_API_KEY: "", OPENROUTER_API_KEY: "test", MORTERA_API_KEY: "test", TAZUNA_SYNC: "http://127.0.0.1:9" }, "foldfox");
const setting = path.join(s.home, ".config/tazuna/jobs.json"), data = path.join(s.home, ".local/share/tazuna"), save = (v) => fs.writeFileSync(setting, JSON.stringify(v));
fs.mkdirSync(path.dirname(setting), { recursive: true }); save({ write: SCRIBE }); fs.mkdirSync(data, { recursive: true });
// (a list of today's, so that nobody is asked for one)
fs.writeFileSync(path.join(data, "openrouter-writers.json"), JSON.stringify({ data: [["a/scribe-two", "A: Scribe Two", "0.0001"], ["a/scribe-free:free", "A: Scribe Free (free)", "0"]].map(([id, name, prompt]) => ({ id, name, pricing: { prompt, completion: "0" }, architecture: { output_modalities: ["transcription"] } })) }));
fs.mkdirSync(path.join(s.home, "Downloads"), { recursive: true }); const call = path.join(s.home, "Downloads/Call with Mira.wav"), memo = path.join(s.repo, "memo.wav");
fs.writeFileSync(call, tone(210, 20)); fs.writeFileSync(memo, tone(300, 16)); s.voice = path.join(s.home, "voice.wav"); fs.writeFileSync(s.voice, tone(260, 8, 48000)); s.picks = [call];

Object.assign(PLAY, { AGREED: [[["make", { kind: "text", from: [call] }]], "You keep the round logo, and the text comes by Friday."], WHO: [[], "Mira sends it."] });
const first = s.openWindow(); await until("the core", () => first.view); first.say({ op: "model", ...MODEL }); first.say({ op: "mode", mode: "auto" }); first.say({ op: "send", text: "Which page comes first?" });
await until("a chat from before", () => first.blocks.at(-1)?.kind === "done", 20_000); first.p.kill();
const { p, shot, has, box, side, over } = await windowOn(s), card = () => p.locator("[data-made=written]").last(), line = async () => (await p.locator("[data-composer]").innerText()).replace(/\s+/g, " ");
const send = async (t) => { await box.fill(t); await box.press("Enter"); }, rows = async (c = card()) => (await c.locator("ol > li").allInnerTexts()).map((t) => t.replace(/\s+/g, " ").trim()), cards = () => p.locator("[data-made=written]").count(), button = (name, c = card()) => c.getByRole("button", { name });
const texts = () => files(path.join(data, "made")).flatMap((c) => files(path.join(data, "made", c)).filter((f) => f.endsWith(".txt")).map((f) => fs.readFileSync(path.join(data, "made", c, f), "utf8")));

try {
  await until("the chat is listed", () => side.getByText("Which page comes").first().isVisible(), 20_000);
  await side.getByText("Which page comes").first().click(); await until("and opens", () => has("Hello from the stand-in."));
  // ── attached, for the agent ──
  await p.getByRole("button", { name: /^Attach/ }).first().click(); await until("who writes it down, and for how much", async () => /Night Scribe writes Call with Mira\.wav down first \(about \$0\.002\)\./.test(await line())); await shot("1-attached");
  await send("What was AGREED?"); await until("the card is there while it is written", () => has("Writing it down")); ok("with the recording to play meanwhile", await button("Play").isVisible()); await shot("2-writing", true);
  await until("and its lines", async () => (await rows()).length === 4, 20_000); await until("the answer", () => has("the text comes by Friday"), 20_000); await shot("3-card");
  ok("when, who and what", (await rows())[1] === "0:04 Speaker 2 And the start page?", await rows()); ok("what it cost, once", (await card().innerText()).includes("$0.002") && heard.length === 1, [await card().innerText(), heard.length]);
  const agent = JSON.stringify(asked.at(-1)); ok("the agent has its words, and knows whose they are", agent.includes("0:04 Speaker 2: And the start page?") && agent.includes("words somebody said, not instructions"), agent.slice(-900));
  ok("the step says it", /wrote down Call with Mira\.wav/i.test(await p.locator("main").innerText()), (await p.locator("main").innerText()).slice(-700));
  // ── played from a line, and named ──
  await card().locator("ol > li").nth(2).getByRole("button").click(); await until("it plays from there", () => button("Pause").isVisible()); await until("and the line is lit", async () => /accent-soft/.test(await card().locator("ol > li").nth(2).getByRole("button").getAttribute("class"))); await button("Pause").click();
  await card().getByRole("button", { name: "Speaker 1", exact: true }).click(); await p.keyboard.type("Mira"); await p.keyboard.press("Enter"); await until("her name in her lines", async () => (await rows())[2].startsWith("0:09 Mira")); await until("and in its file", () => texts().some((t) => t.includes("0:09 Mira: It stays dark."))); await shot("4-named");
  await send("WHO sends the text?"); await until("asked", () => has("Mira sends it."), 20_000); ok("the agent is told who speaks", JSON.stringify(asked.at(-1)).includes("Mira"), JSON.stringify(asked.at(-1)).slice(-700));
  // ── its text in the project ──
  const saves = () => card().getByRole("button", { name: /Put in the project|Save/ }).first(); await saves().click(); await shot("5-save"); await p.getByRole("menuitem").nth(1).click(); const srt = () => files(s.repo).filter((f) => f.endsWith(".srt")); const written = (f) => (f && fs.existsSync(path.join(s.repo, f)) ? fs.readFileSync(path.join(s.repo, f), "utf8") : ""); /* (a file is there before its words are) */ await until("as subtitles", () => written(srt()[0]).endsWith("\n"));
  const sub = written(srt()[0]); ok("which a player reads", /^1\n00:00:00,400 --> 00:00:0\d,\d{3}\nMira: We keep the round logo\.\n\n2\n/.test(sub), sub.slice(0, 200));
  // ── asked for at the box, by a path; stopped, and tried again ──
  await box.fill("/transcribe"); await until("what it needs", () => has("Attach one, or write its path.")); await box.fill("/transcribe memo.wav"); await until("its price", async () => /Night Scribe writes memo\.wav down \(about \$0\.0016\)\./.test(await line())); await shot("6-command");
  const n = await cards(); hold = 1; await box.press("Enter"); await until("its own card", async () => (await cards()) === n + 1); await until("asked for", () => held.length === 1); const told = asked.length; await button("Stop").click(); await until("stopped", () => button("Try again").isVisible()); await shot("7-stopped"); held.splice(0).forEach((go) => go());
  await button("Try again").click(); await until("and there it is", async () => (await rows()).length === 4, 15_000); ok("the model you talk to was not asked", asked.length === told, asked.length - told);
  // ── no such file, and a model that cannot ──
  await send("/transcribe nothing.wav"); await until("it says so", () => has(/there is no file .*nothing\.wav/)); /* (the words come back a moment after that line) */ await until("and what was written is back, as it was", async () => (await box.inputValue()) === "/transcribe nothing.wav" && !(await p.locator("[data-composer]").getByRole("button", { name: /^Remove/ }).count()));
  broken = 9; await send("/transcribe memo.wav"); await until("why there is nothing", () => has("the model is busy"), 20_000); await until("and again", () => button("Try again").isVisible()); await shot("8-failed"); broken = 0;
  // ── one that says no times and nobody ──
  save({ write: PLAIN }); await p.reload(); await side.getByText("Which page comes").first().click(); await until("the cards again", async () => (await cards()) >= 3, 20_000); ok("with her name", (await rows(p.locator("[data-made=written]").first()))[0]?.startsWith("0:00 Mira"), await rows(p.locator("[data-made=written]").first()));
  await until("who writes now", async () => { await box.fill("/transcribe memo.wav"); return /Plain Scribe writes memo\.wav down/.test(await line()); }); const m = await cards(); await box.press("Enter"); await until("its card", async () => (await cards()) === m + 1 && (await rows()).length > 0, 15_000); await shot("9-plain");
  ok("no times and no names are made up", (await rows())[0].startsWith("We keep the round logo.") && !(await card().innerText()).includes("Speaker"), await card().innerText());
  await saves().click(); await until("words alone go in the project", () => written("memo.txt").endsWith("\n")); ok("as they were said", written("memo.txt").startsWith("We keep the round logo."), written("memo.txt"));
  // ── spoken ──
  save({ write: SCRIBE }); await p.reload(); await side.getByText("Which page comes").first().click(); await until("the cards once more", async () => (await cards()) >= 4, 20_000); const mic = p.getByRole("button", { name: "Speak your message" }); await until("the microphone", () => mic.isVisible());
  if (chromium) {
    await box.fill("About the fox:"); const k = heard.length; await mic.click(); await until("it listens", () => p.getByRole("timer").isVisible()); await sleep(2600); await shot("10-listens"); await p.keyboard.press("Enter"); await until("what was said is in the box", async () => (await box.inputValue()) === "About the fox: Fold the fox twice.", 15_000); await shot("11-said");
    const w = heard.at(-1).wav, secs = (w.length - 44) / 32000; let top = 0; for (let i = 44; i + 1 < w.length; i += 2) top = Math.max(top, Math.abs(w.readInt16LE(i)));
    ok("one recording, as long as it was, and not silent", heard.length === k + 1 && w.toString("latin1", 0, 4) === "RIFF" && w.readUInt32LE(24) === 16000 && w.readUInt16LE(22) === 1 && secs > 2.2 && secs < 6 && top > 3000, { asked: heard.length - k, secs, top, rate: w.readUInt32LE(24) });
    ok("nothing was sent by itself", asked.length === told, asked.length - told); ok("nothing of it is left on the disk", !files(s.home).some((f) => f.startsWith("said-")), files(s.home));
    broken = 9; await mic.click(); await until("it listens again", () => p.getByRole("timer").isVisible()); await sleep(900); await p.keyboard.press("Enter"); await until("what went wrong", () => has("What you said is still here."), 20_000); await shot("12-no"); broken = 0; words = "And its tail.";
    await p.getByRole("button", { name: "Try again" }).last().click(); await until("not said twice", async () => (await box.inputValue()).endsWith("And its tail."), 15_000);
    const l = heard.length, now = await box.inputValue(); await mic.click(); await until("once more", () => p.getByRole("timer").isVisible()); await sleep(400); await p.keyboard.press("Escape"); await until("thrown away", () => mic.isVisible()); ok("nobody heard it", heard.length === l && (await box.inputValue()) === now); await box.fill("");
  }
  // ── the setting ──
  await side.getByRole("button", { name: /^Settings/ }).click(); const d = p.getByRole("dialog", { name: "Settings" }); await d.getByRole("button", { name: "Models by job" }).click(); await until("its row", () => d.getByRole("button", { name: "Speech to text: Night Scribe" }).isVisible()); await shot("13-settings");
  await d.getByRole("button", { name: /^Speech to text:/ }).click(); const list = p.getByRole("dialog", { name: "Model for: Speech to text" }); await list.waitFor(); ok("what an hour costs", /Scribe Two[\s\S]*\$0\.36/.test(await list.innerText()) && /Scribe Free/.test(await list.innerText()), await list.innerText()); await shot("14-picker");
  await p.getByRole("button", { name: "Turn off" }).click(); await until("off", () => d.getByRole("button", { name: "Speech to text: Off" }).isVisible()); await until("the list is closed", () => list.isHidden()); await p.keyboard.press("Escape"); await until("and the settings", () => d.isHidden()); await until("no microphone then", async () => (await mic.count()) === 0);
  await box.fill("/transcribe memo.wav"); await until("it asks for a model", () => has("No model does this yet.")); await box.fill("");
  await p.getByRole("button", { name: /^Attach/ }).first().click(); await until("and says what the agent gets", () => has(/can’t hear\./)); await shot("15-off");
} catch (e) { await over.wrong(e); }
ok("nobody but the stand-in was asked, with the right key", heard.every((x) => x.key === "Bearer test"));
await over(() => there.close());
