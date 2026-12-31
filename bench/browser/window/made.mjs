// Pictures made by a model picked for it, and a line read by three voices, in the real window: their files come through the
// program behind the page (the rest of it is desktop/review/makes.mjs and sounds.mjs, which have a browser in its place). And
// a sound the agent made by itself, played where its answer names it. One
// picture is as large as a real one can be; one voice is an MP3, which each system's page unpacks in its own way.
import { mkdirSync, mkdtempSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { randomFillSync } from "node:crypto";
import { join } from "node:path";
import zlib from "node:zlib";

const png = (w, h, fill) => {
  const raw = Buffer.alloc((w * 3 + 1) * h); fill(raw); for (let y = 0; y < h; y++) raw[y * (w * 3 + 1)] = 0;
  const chunk = (t, d) => { const a = Buffer.alloc(4), e = Buffer.alloc(4), b = Buffer.concat([Buffer.from(t), d]); a.writeUInt32BE(d.length); e.writeUInt32BE(zlib.crc32(b)); return Buffer.concat([a, b, e]); }, head = Buffer.alloc(13);
  head.writeUInt32BE(w); head.writeUInt32BE(h, 4); head.set([8, 2, 0, 0, 0], 8);
  return Buffer.concat([Buffer.from("\x89PNG\r\n\x1a\n", "latin1"), chunk("IHDR", head), chunk("IDAT", zlib.deflateSync(raw, { level: 1 })), chunk("IEND", Buffer.alloc(0))]);
};
// (noise does not get smaller: 18 MB)
const small = png(512, 512, (b) => b.fill(180)), large = png(3000, 2000, (b) => randomFillSync(b)); let given = 0;
/** A real MP3 with nothing to hear in it: frames whose every setting is zero (MPEG 1 layer 3, 128 kbit/s, 44.1 kHz), 2.6 s. */
const mp3 = Buffer.concat(Array.from({ length: 100 }, () => { const f = Buffer.alloc(417); f.set([0xff, 0xfb, 0x90, 0x00]); return f; }));
const wav = (n, b = Buffer.alloc(44 + n * 2)) => { b.write("RIFF", 0); b.writeUInt32LE(36 + n * 2, 4); b.write("WAVEfmt ", 8); b.writeUInt32LE(16, 16); b.writeUInt16LE(1, 20); b.writeUInt16LE(1, 22); b.writeUInt32LE(22050, 24); b.writeUInt32LE(44100, 28); b.writeUInt16LE(2, 32); b.writeUInt16LE(16, 34); b.write("data", 36); b.writeUInt32LE(n * 2, 40); for (let i = 0; i < n; i++) b.writeInt16LE(Math.round(9000 * Math.sin(i / 9)), 44 + i * 2); return b; };
const VOICES = [["moira-en", "Moira", "female"], ["daniel-en", "Daniel", "male"], ["karen-en", "Karen", "female"]].map(([id, name, gender]) => ({ id, name, gender, language: "en" }));
const draws = createServer((q, r) => { let t = ""; q.on("data", (d) => (t += d)); q.on("end", () => {
  const read = q.url.endsWith("/audio/speech"); r.writeHead(200, { "content-type": read ? "audio/mpeg" : "application/json" });
  r.end(read ? (JSON.parse(t).voice === "moira-en" ? mp3 : wav(33075)) : JSON.stringify(q.url.includes("/audio/voices") ? { data: VOICES } : { data: [{ b64_json: (given++ ? small : large).toString("base64") }] }));
}); });
await new Promise((r) => draws.listen(0, "127.0.0.1", r));

const home = (process.env.AT_HOME = mkdtempSync(join(process.env.OUT, "home-"))); mkdirSync(`${home}/.config/tazuna`, { recursive: true });
writeFileSync(`${home}/.config/tazuna/jobs.json`, JSON.stringify({ picture: { id: "subrouter:stand-in", name: "Muse Image 2", via: "SubRouter", model: "muse-image-2", url: `http://127.0.0.1:${draws.address().port}/v1`, var: "SUBROUTER_API_KEY", price: 0.0059, edits: true, sizes: {} },
  voice: { job: "voice", id: "mortera:stand-in", name: "Cloud Reader", via: "Mortera", model: "cloud-reader", url: `http://127.0.0.1:${draws.address().port}/v1`, var: "MORTERA_API_KEY", price: 0.08, each: "letters", edits: true, sizes: {} } }));
process.env.MORE_ENV = JSON.stringify({ SUBROUTER_API_KEY: "test", OPENROUTER_API_KEY: "", MORTERA_API_KEY: "test" });
const { js, until, text, ok, end, say, press, shot, later, dir, idle } = await import("./chat.mjs");

const seen = `[...document.querySelectorAll("[data-made=picture] img")].filter((i) => i.complete && i.naturalWidth > 0)`;
await say("/image a paper fox");
ok("four pictures, each to be seen", await until(`return ${seen}.length >= 4`, 40_000), [given, await js(`return [...document.querySelectorAll("[data-made=picture] img")].map((i) => [i.src.slice(0, 40), i.naturalWidth])`), (await text())?.slice(-400)]);
ok("the large one too", await js(`return ${seen}.some((i) => i.naturalWidth === 3000)`), await js(`return ${seen}.map((i) => i.naturalWidth)`));
await shot("made-card");
const made = `${home}/.local/share/tazuna/made`, chats = () => { try { return readdirSync(made); } catch { return []; } };
ok("kept in tazuna's own folder", chats().length === 1 && readdirSync(join(made, chats()[0])).length === 4, chats());
ok("put in the project", (await press("/^Put in the project$/")) && (await until(`return [...document.querySelectorAll("button")].some((b) => /^Take out$/.test(b.innerText.trim()))`)), (await text())?.slice(-400));
const put = readdirSync(dir).find((f) => /\.png$/.test(f)); ok("the file is there, whole", !!put && [small, large].some((b) => b.equals(readFileSync(join(dir, put)))), readdirSync(dir));
// opened again: from its recording and the folder
await js(`window.__old = true; setTimeout(() => location.reload(), 30); return 1`); await until(`return !window.__old && document.querySelector("#root")?.childElementCount > 0`, 15_000); await later(1500);
await until(`if (document.querySelector("[data-made=picture]")) return true; [...document.querySelectorAll("button")].find((b) => /^a paper fox/i.test(b.innerText.trim()))?.click(); return false`, 15_000);
ok("there again after the window was opened anew", await until(`return ${seen}.length >= 4`, 20_000), (await text())?.slice(-400));
ok("on the model that was picked, though no agent ran on it", await until(`return /Stand In/.test(document.querySelector("[data-composer]")?.innerText ?? "")`), await js(`return document.querySelector("[data-composer]")?.innerText`)); await shot("made-again");
// a line read by three: their sounds come through the program too, and lie in no project
const rows = `[...document.querySelectorAll("[data-made=voice] [role=radio]")].map((r) => [r.innerText.split("\\n")[0].trim(), r.parentElement.innerText, r.parentElement.querySelector("button[aria-label=Play]")?.disabled])`;
await say("/speak The forest folds itself at dusk.");
ok("three voices, each to be heard, the MP3 too", await until(`const r = ${rows}; return r.length === 3 && r.every((x) => x[2] === false) && /2\\.6 s/.test(r.find((x) => x[0] === "Moira")?.[1] ?? "") && r.filter((x) => /1\\.5 s/.test(x[1])).length === 2`, 40_000), await js(`return ${rows}`));
await shot("made-voices");
// what the agent made with a script of its own: a player in its answer, one more under it for the file it only names
mkdirSync(join(dir, "out")); writeFileSync(join(dir, "out/chime.wav"), wav(33075)); writeFileSync(join(dir, "out/slow chime.wav"), wav(66150));
await say("Thanks."); await until(`return /\\bHello\\./.test(document.querySelector("[data-find-root]")?.innerText ?? "")`, 20_000); await idle(); /* (this one tells it of the voices first) */ await say("chime for a paid order");
const plays = `[...document.querySelectorAll("[data-sound]")].map((r) => [r.dataset.sound, r.innerText.replace(/\\s+/g, " ").trim(), r.querySelector("button[aria-label=Play], button[aria-label=Pause]")?.getAttribute("aria-label"), Number(r.querySelector("[role=slider]")?.getAttribute("aria-valuenow"))])`;
ok("a sound of the project in the answer, and one only named under it", await until(`const r = ${plays}; return r.length === 2 && /^Two notes chime\\.wav .*1\\.5 s$/.test(r[0][1]) && /^slow chime\\.wav .*3\\.0 s$/.test(r[1][1])`, 20_000), [await js(`return ${plays}`), (await text())?.slice(-500)]);
await js(`document.querySelectorAll("[data-sound]")[1].querySelector("button[aria-label=Play]").click(); return 1`); ok("and it plays there", await until(`const r = ${plays}[1]; return r[2] === "Pause" && r[3] > 0.3`), await js(`return ${plays}`)); await shot("made-in-answer");
await js(`window.dispatchEvent(new Event("tazuna-jobs")); return 1`);
await later(400); ok("the settings have them", await until(`return /Muse Image 2/.test(document.querySelector("[role=dialog]")?.innerText ?? "") && /7 files, \\d+ MB/.test(document.querySelector("[role=dialog]").innerText)`), await js(`return document.querySelector("[role=dialog]")?.innerText.slice(0, 900)`));
await later(700); await shot("made-settings"); draws.close();
await end();
