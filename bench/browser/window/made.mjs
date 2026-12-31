// Pictures made by a model picked for it, in the real window: their files come through the program behind the page (the rest of
// it is desktop/review/makes.mjs, which has a browser in its place). One of them is as large as a real one can be.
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
const draws = createServer((q, r) => { q.resume(); q.on("end", () => { r.writeHead(200, { "content-type": "application/json" }); r.end(JSON.stringify({ data: [{ b64_json: (given++ ? small : large).toString("base64") }] })); }); });
await new Promise((r) => draws.listen(0, "127.0.0.1", r));

const home = (process.env.AT_HOME = mkdtempSync(join(process.env.OUT, "home-"))); mkdirSync(`${home}/.config/tazuna`, { recursive: true });
writeFileSync(`${home}/.config/tazuna/jobs.json`, JSON.stringify({ picture: { id: "subrouter:stand-in", name: "Muse Image 2", via: "SubRouter", model: "muse-image-2", url: `http://127.0.0.1:${draws.address().port}/v1`, var: "SUBROUTER_API_KEY", price: 0.0059, edits: true, sizes: {} } }));
process.env.MORE_ENV = JSON.stringify({ SUBROUTER_API_KEY: "test", OPENROUTER_API_KEY: "", MORTERA_API_KEY: "" });
const { js, until, text, ok, end, say, press, shot, later, dir } = await import("./chat.mjs");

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
await js(`window.dispatchEvent(new Event("tazuna-jobs")); return 1`);
await later(400); ok("the settings have them", await until(`return /Muse Image 2/.test(document.querySelector("[role=dialog]")?.innerText ?? "") && /4 files, \\d+ MB/.test(document.querySelector("[role=dialog]").innerText)`), await js(`return document.querySelector("[role=dialog]")?.innerText.slice(0, 900)`));
await later(700); await shot("made-settings"); draws.close();
await end();
