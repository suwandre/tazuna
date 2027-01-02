// Pictures made for real in the desktop window, for nothing: the real core in a home folder of its own (bench/phone_stage.mjs),
// its window in a browser, and a stand-in that draws where the image model would be. Asked for at the box and by the agent; put
// in the project, changed, more of them, stopped, one that fails, one that is asked about first, opened again, and deleted.
//   npx vite build --outDir DIST && (cd .. && cargo build) && PW=playwright node review/makes.mjs DIST [SHOTS] [tazuna]
// LOOK=light; ENGINE=webkit; PICS: a folder of pictures it gives in place of those it draws.
import { createServer } from "node:http";
import fs from "node:fs";
import path from "node:path";
import zlib from "node:zlib";
import { asked, MODEL, ok, PLAY, sleep, stage } from "../../bench/phone_stage.mjs";
import { exe, files, until, windowOn } from "./made_window.mjs";

// ── the one who draws: LATER waits, FAIL cannot, all others get a sheet of their own colour ──
const drawn = [], HUES = [[234, 122, 60], [74, 144, 164], [122, 162, 84], [196, 92, 120], [150, 118, 190], [214, 168, 62]];
function sheet(n, w = 512, h = 512) {
  const c = HUES[n % HUES.length], raw = Buffer.alloc((w * 3 + 1) * h);
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) { const inside = Math.abs(x - w / 2) < (y - h * 0.22) * 0.55 && y < h * 0.78, fold = x > w / 2; raw.set(inside ? c.map((v) => (fold ? v * 0.78 : v)) : [244, 236, 222], y * (w * 3 + 1) + 1 + x * 3); }
  const chunk = (t, d) => { const a = Buffer.alloc(4), e = Buffer.alloc(4), b = Buffer.concat([Buffer.from(t), d]); a.writeUInt32BE(d.length); e.writeUInt32BE(zlib.crc32(b)); return Buffer.concat([a, b, e]); }, head = Buffer.alloc(13);
  head.writeUInt32BE(w); head.writeUInt32BE(h, 4); head.set([8, 2, 0, 0, 0], 8);
  return Buffer.concat([Buffer.from("\x89PNG\r\n\x1a\n", "latin1"), chunk("IHDR", head), chunk("IDAT", zlib.deflateSync(raw)), chunk("IEND", Buffer.alloc(0))]);
}
const PICS = process.env.PICS ? fs.readdirSync(process.env.PICS).filter((f) => /^logo-\d\.png$/.test(f)).map((f) => fs.readFileSync(path.join(process.env.PICS, f))) : [0, 1, 2, 3, 4, 5].map((n) => sheet(n));
let given = 0, held = [];
const draws = createServer((q, r) => { const parts = []; q.on("data", (d) => parts.push(d)); q.on("end", async () => {
  const body = Buffer.concat(parts).toString("latin1"); drawn.push({ url: q.url, body, key: q.headers.authorization });
  if (body.includes("LATER")) await new Promise((go) => held.push(go)); else await sleep(500 + 250 * (drawn.length % 4));
  if (body.includes("FAIL")) { r.writeHead(500, { "content-type": "application/json" }); return r.end(JSON.stringify({ error: { message: "the model is busy" } })); }
  r.writeHead(200, { "content-type": "application/json" }); r.end(JSON.stringify({ data: [{ b64_json: PICS[given++ % PICS.length].toString("base64") }] }));
}); });
await new Promise((r) => draws.listen(0, "127.0.0.1", r));
const WHO = { id: "subrouter:stand-in", name: "Muse Image 2", via: "SubRouter", model: "muse-image-2", url: `http://127.0.0.1:${draws.address().port}/v1`, var: "SUBROUTER_API_KEY", price: 0.0059, edits: true, sizes: {} };

const s = await stage(exe, null, { SUBROUTER_API_KEY: "test", OPENROUTER_API_KEY: "test", ANTSEED_API_KEY: "test", MORTERA_API_KEY: "", TAZUNA_SYNC: "http://127.0.0.1:9" }, "foldfox");
const setting = path.join(s.home, ".config/tazuna/jobs.json"), data = path.join(s.home, ".local/share/tazuna");
fs.mkdirSync(path.dirname(setting), { recursive: true }); fs.writeFileSync(setting, JSON.stringify({ picture: WHO })); fs.mkdirSync(data, { recursive: true });
// (Antseed's market as the core keeps it, and OpenRouter's models that make pictures: one that only changes them, one by batch)
const trader = (name, price, takes) => ({ peer: name[0].toLowerCase().repeat(40), name, service: "m", price, per: null, takes, image: takes.includes("image"), formats: [] });
fs.writeFileSync(path.join(data, "antseed-makers.json"), JSON.stringify({ data: [{ id: "qwen-image-uncensored", name: "Qwen Image Uncensored", type: "image", voices: [], sellers: [trader("Aa", 0.004, ["size"])] },
  { id: "gpt-image-2-6-flare-edit", name: "GPT Image 2 6 Flare Edit", type: "image", voices: [], sellers: [trader("Bb", 0.02, ["size", "image"])] }, { id: "z-image", name: "Z Image", type: "image", voices: [], sellers: [trader("Cc", 0, ["size"]), trader("Dd", 0.005, ["size"])] }] }));
const drawer = (id, name) => ({ id, name, architecture: { input_modalities: ["text", "image"], output_modalities: ["image"] }, pricing: { image_output: "0.00000239520958083832" } });
fs.writeFileSync(path.join(data, "openrouter-images.json"), JSON.stringify({ data: [drawer("openai/gpt-image-2.6-flare", "OpenAI: GPT Image 2.6 Flare"), drawer("openai/gpt-image-2.6-flare:batch", "OpenAI: GPT Image 2.6 Flare (batch)")] }));
const seller = (o) => ({ category: "image", ...o }), sells = (model_name, ...provider_prices) => ({ model_name, supported_endpoint_types: ["image-generation"], provider_prices });
fs.writeFileSync(path.join(data, "subrouter-pricing.json"), JSON.stringify({ data: [sells("seedream-5.5", seller({ is_per_call: true, fixed_price: 0.353 })), sells("grok-imagine-2.0", seller({ is_per_call: true, fixed_price: 0.0176 })), sells("gpt-image-2.6", seller({ is_per_call: true, fixed_price: 0.02 }), seller({ is_per_call: true, fixed_price: 0.04 }))] }));

Object.assign(PLAY, { DRAW: [[["make", { prompt: "a fox folded from orange paper", title: "Fox for the start page", count: 2, put: "assets/fox.png" }]], "-"],
  // (what it says once it has seen them: the own loop shows a tool's pictures in a message of their own)
  "the pictures you just read": [[], "There they are. The first reads better when it is small."],
  DEAR: [[["make", { prompt: "a large poster of the forest", title: "Forest poster", count: 4 }]], "All right, that is that."], "Still there": [[], "Still here."], NAP: [[["bash", { command: "sleep 3" }]], "Slept."] });
const first = s.openWindow(); await until("the core", () => first.view); first.say({ op: "model", ...MODEL }); first.say({ op: "mode", mode: "auto" });
// (the lists of models take a while to read: what is sent meanwhile waits for none of them, 2027-01-01)
let lists = 0; Object.defineProperty(first.heard, "models", { set: () => { lists += first.blocks.some((b) => b.kind === "prompt") ? 0 : 1; } });
for (let i = 0; i < 5; i++) first.say({ op: "models" }); first.say({ op: "send", text: "Which colours suit the start screen?" });
await until("a chat from before", () => first.blocks.at(-1)?.kind === "done", 20_000); ok("a message does not wait for the model lists asked for before it", lists < 5, `${lists} came first`); first.p.kill();
const { p, shot, opened, has, box, side, over } = await windowOn(s), card = () => p.locator("[data-made=picture]").last(), btn = (n) => card().getByRole("button", { name: n });
const send = async (t) => { await box.fill(t); await box.press("Enter"); }, there = (n) => card().getByRole("radio", { name: /^Picture/ }).count().then((k) => k === n);

try {
  await until("the chat is listed", () => side.getByText("Which colours suit").first().isVisible(), 20_000);
  await side.getByText("Which colours suit").first().click(); await until("and opens", () => has("Hello from the stand-in."));
  // ── at the box ──
  await until("the picture model is known", async () => { await box.fill("/image a paper fox asleep under a leaf"); return has("It doesn’t use your plan."); });
  ok("with its price", /Four square pictures with Muse Image 2, about \$0\.02(36|4)\./.test((await p.locator("[data-composer]").innerText()).replace(/\s+/g, " ")), await p.locator("[data-composer]").innerText());
  await shot("1-box");
  await box.fill("/"); await sleep(200); ok("only the commands that work are offered", (await has("/image")) && (await has("/music")) && (await has("/speak")) && !(await p.getByText("/video").count()));
  await send("/image a paper fox asleep under a leaf"); await until("the card is there at once", () => has("Making 4 pictures"), 2000); await shot("2-making", true);
  await until("four pictures", () => there(4)); await until("done", () => btn("More like these").isVisible()); await shot("3-made");
  const turn = p.locator("[data-msg]").last(); ok("no receipt under it, the price on it", (await card().innerText()).includes("$0.024") && !/tokens|cached/.test(await turn.innerText()), await turn.innerText());
  const chat = files(path.join(data, "made"))[0]; ok("kept in tazuna's own folder", files(path.join(data, "made", chat)).length === 4 && s.git("status", "--porcelain").toString() === "", files(path.join(data, "made", chat)));
  // ── into the project ──
  await card().getByRole("radio").nth(1).click(); await btn("Put in the project").click(); await until("it says where", () => btn("Take out").isVisible());
  const put = s.git("status", "--porcelain", "-uall").toString().trim().slice(3); ok("the second one is there", /\.png$/.test(put) && fs.readFileSync(path.join(s.repo, put)).equals(fs.readFileSync(path.join(data, "made", chat, files(path.join(data, "made", chat)).find((f) => /-2\.png$/.test(f))))), put); await shot("4-in-project");
  await btn("Take out").click(); await until("and out again", () => btn("Put in the project").isVisible()); ok("nothing left of it", s.git("status", "--porcelain").toString() === "" || !fs.existsSync(path.join(s.repo, put)));
  // ── changed, and more ──
  await btn("Change it…").click(); await p.keyboard.type("Taller ears, at night"); await p.keyboard.press("Enter"); await until("the changed one beside the one before", async () => (await btn(/^Before/).isVisible()) && (await btn("Change it…").isVisible()));
  ok("the chosen picture went along", drawn.at(-1).url === "/v1/images/edits" && drawn.at(-1).body.includes("Change this picture: Taller ears, at night") && drawn.at(-1).body.includes("PNG"), drawn.at(-1).url); await shot("5-changed");
  await btn("More like these").click(); await until("more of them", () => card().getByRole("radio", { name: "More", exact: true }).isVisible()); await until("four again", () => there(4)); await until("done again", () => btn("Change it…").isVisible());
  // ── the model you talk to hears of it once ──
  await send("What do you think of them?"); await until("an answer", async () => (await p.getByText("Hello from the stand-in.").count()) === 2, 20_000);
  const heard = () => asked.at(-1).filter((m) => m.role === "user").map((m) => JSON.stringify(m.content)); ok("it is told what was made, and where", /the user had pictures made without you, they are on screen: “A paper fox asleep under a leaf” by Muse Image 2, in the folder /.test(heard().at(-1)), heard().at(-1)); ok("and you see that it was", await has("Told the model which pictures you had made")); await shot("6-told");
  await send("And now?"); await until("another", async () => (await p.getByText("Hello from the stand-in.").count()) === 3, 20_000); ok("once", !heard().at(-1).includes("pictures made without you"), heard().at(-1));
  // ── by the agent ──
  await send("DRAW a fox for the start page"); await until("its card", () => has("Fox for the start page")); await until("two of them, and its answer", async () => (await there(2)) && (await has("There they are.")), 20_000); await until("its receipt", () => btn("Put in the project").isVisible()); await shot("7-agent");
  const told = asked.at(-1).filter((m) => m.role === "tool").at(-1); ok("it got the files and a look at them", JSON.stringify(told).includes("Made by Muse Image 2 through SubRouter, $0.012") || JSON.stringify(asked.at(-1)).includes("Made by Muse Image 2 through SubRouter, $0.012"), JSON.stringify(told).slice(0, 300));
  await btn("Put in the project").click(); await until("at the place it named", () => fs.existsSync(path.join(s.repo, "assets/fox.png")));
  // ── from a picture attached at the box ──
  s.picks = [path.join(s.repo, "assets/fox.png")]; await p.getByRole("button", { name: /^Attach/ }).or(p.locator("button[title^=Attach]")).first().click(); await until("attached", () => p.getByRole("group", { name: "1 attachments" }).isVisible());
  await box.fill("/image the same fox in blue"); await until("it says what it goes by", async () => /Four square pictures from the one you attached with Muse Image 2/.test((await p.locator("[data-composer]").innerText()).replace(/\s+/g, " "))); await shot("7-from-one");
  const had = drawn.length; await box.press("Enter"); await until("four from it", () => there(4), 15_000); ok("the picture went along", drawn.slice(had).length === 4 && drawn.slice(had).every((x) => x.url === "/v1/images/edits" && x.body.includes("the same fox in blue") && x.body.includes("PNG")), drawn.slice(had).map((x) => x.url));
  ok("and is off the box", !(await p.getByRole("group", { name: "1 attachments" }).count())); await until("done with them", () => btn("More like these").isVisible());
  // ── asked first ──
  const set = JSON.parse(fs.readFileSync(setting)); fs.writeFileSync(setting, JSON.stringify({ ...set, ask_from: 0.02 }));
  await send("DEAR one please"); await until("the question", () => has("Make 4 pictures for about $0.024?")); await shot("8-asked"); const before = drawn.length;
  await p.getByRole("button", { name: /^Don’t/ }).click(); await until("a no is a no", () => has("Not made: you said no.")); await until("its step says none was made", () => has("made no pictures")); await until("and it goes on", () => has("All right, that is that.")); ok("nothing was asked for", drawn.length === before);
  await send("DEAR one again"); await until("asked again", () => p.getByRole("button", { name: /^Make it/ }).isVisible()); await p.getByRole("button", { name: /^Make it/ }).click(); await until("made then", () => there(4), 15_000); await until("the reply is over", async () => (await p.getByText("There they are.").count()) === 2, 15_000);
  // ── stopped, and failed ──
  await send("/image LATER snow on the forest"); await until("on its way", () => btn("Stop").isVisible()); await until("asked for", () => held.length === 4); await btn("Stop").click(); await until("says what is still coming", () => has("4 were already on the way: they may still come, and are paid for.")); await shot("9-stopped");
  held.splice(0).forEach((go) => go()); await until("what came after all is kept", () => there(4)); await until("and it says so no more", async () => !(await has("already on the way")));
  await send("/image FAIL a storm"); await until("why it did not work", () => has("the model is busy")); await shot("10-failed"); const n = drawn.length; await btn("Try again").click(); await until("tried again", () => drawn.length === n + 4); await until("and says so again", () => btn("Try again").isVisible());
  // ── during a reply: after it ──
  await send("NAP a little"); await until("at work", () => has("Running")); await send("/image a hill at noon"); await until("it waits", () => has("as soon as this reply is done")); await until("then it is made", () => there(4), 20_000);
  // ── a chat that begins with pictures, and everything opened again ──
  const total = await p.locator("[data-made=picture]").count();
  await side.getByRole("button", { name: /New/ }).first().click(); await sleep(600); await until("the picture model there", async () => { await box.fill("/image a kite"); return has("It doesn’t use your plan."); }); await box.press("Enter"); await until("its pictures", () => there(4)); await until("done there", () => btn("More like these").isVisible());
  await p.reload(); await until("both are listed", async () => (await side.getByText("Which colours suit").first().isVisible()) && (await side.getByText("a kite").first().isVisible()), 20_000);
  await side.getByText("a kite").first().click(); await until("the new one opens with its card", () => there(4)); await shot("11-again");
  await side.getByText("Which colours suit").first().click(); await until("the old one with all of them", async () => (await p.locator("[data-made=picture]").count()) === total, 15_000); ok("none is at work", (await p.getByText(/^Making/).count()) === 0);
  await send("Still there?"); await until("it goes on", () => has("Still here."), 20_000);
  // ── the settings ──
  await side.getByRole("button", { name: /^Settings/ }).click(); const d = p.getByRole("dialog", { name: "Settings" }); await d.getByRole("button", { name: "Models by job" }).click(); await until("its row", () => d.getByRole("button", { name: "Pictures: Muse Image 2" }).isVisible()); await shot("12-settings");
  const count = files(path.join(data, "made")).flatMap((x) => files(path.join(data, "made", x))).length; ok("how much there is", (await d.innerText()).includes(`${count} files`), [count, (await d.innerText()).slice(-400)]);
  await d.getByRole("button", { name: /^Open in/ }).click(); await until("its folder opens", () => opened.at(-1)?.[0] === path.join(data, "made"));
  await d.getByRole("button", { name: /^Pictures:/ }).click(); const k = p.getByRole("dialog", { name: "Model for: Pictures" }); await k.waitFor(); await shot("13-picker"); ok("their prices", /Seedream 5\.5\s+\$0\.\d/.test(await k.innerText()) && /\s+not listed/.test(await k.innerText()), await k.innerText()); /* (SubRouter's list is public: the core has fetched today's by now) */
  const row = k.locator("[data-row]", { hasText: "GPT Image 2.6" }).first(), id = (await row.getAttribute("title")).split(",")[0]; await row.click(); await until("another is picked", () => d.getByRole("button", { name: /^Pictures: GPT Image 2\.6/ }).isVisible()); ok("and kept", JSON.parse(fs.readFileSync(setting)).picture.id === id, id);
  // ── nobody is hidden: what one is for stands on it, and one that cannot be asked yet is there and says why ──
  await d.getByRole("button", { name: /^Pictures:/ }).click(); const find = k.getByRole("textbox"), rows = async (q) => { await find.fill(q); await sleep(150); return (await k.locator("[data-row]:not([data-row=footer])").allInnerTexts()).map((t) => t.replace(/\s+/g, " ").trim()); };
  const un = await rows("uncensored antseed"), free = await rows("z image antseed"), ed = await rows("flare edit antseed"), late = await rows("2.6 flare openrouter"); await shot("13-search");
  ok("uncensored ones", un.length === 1 && un[0] === "Qwen Image Uncensored $0.004", un); ok("free and paid apart", free.join("|") === "Z Image (free) free|Z Image $0.005", free); ok("one that only changes", ed.join() === "GPT Image 2.6 Flare Edit only changes pictures $0.02", ed);
  ok("a batch, last", late.length === 2 && /\(batch\) only in batches, hours later/.test(late[1]), late); await k.locator("[data-row]", { hasText: "(batch)" }).click({ force: true }); await sleep(200); ok("is not picked", await k.isVisible());
  await rows("flare edit antseed"); await k.locator("[data-row]").first().click(); await until("one for changes is picked", () => d.getByRole("button", { name: /^Pictures: GPT Image 2\.6 Flare Edit/ }).isVisible()); ok("kept with who sells it", JSON.parse(fs.readFileSync(setting)).picture.sellers?.[0]?.name === "Bb");
  await p.keyboard.press("Escape"); await until("the box again", async () => { await box.fill("/image a boat"); return has("changes a picture you give it. Attach one, and write what should change."); }); await shot("13-needs-one"); const none = drawn.length; await box.press("Enter"); await sleep(400); ok("nothing goes out without one", drawn.length === none && (await box.inputValue()) === "/image a boat"); await box.fill("");
  await side.getByRole("button", { name: /^Settings/ }).click(); await d.getByRole("button", { name: "Models by job" }).click();
  await d.getByRole("radio", { name: "Always" }).click(); await until("asked always", () => JSON.parse(fs.readFileSync(setting)).ask_from === 0); await d.getByRole("radio", { name: "Never" }).click(); await until("asked never", () => JSON.parse(fs.readFileSync(setting)).ask_from === null);
  await d.getByRole("button", { name: "Delete all…" }).click(); await shot("14-sure"); await d.getByRole("button", { name: "Cancel" }).click(); ok("not without a yes", files(path.join(data, "made")).length > 0);
  await d.getByRole("button", { name: "Delete all…" }).click(); await d.getByRole("button", { name: "Delete", exact: true }).click(); await until("none are left", () => d.getByText("Nothing made yet").isVisible()); ok("the project's own stays", !files(path.join(data, "made")).length && fs.existsSync(path.join(s.repo, "assets/fox.png")));
  await d.getByRole("button", { name: /^Pictures:/ }).click(); await p.getByRole("button", { name: "Turn off" }).click(); await until("off", () => d.getByRole("button", { name: "Pictures: Off" }).isVisible()); await p.keyboard.press("Escape"); await sleep(300);
  await p.reload(); await side.getByText("a kite").first().click(); await until("a card without its pictures says so", () => has("Not here any more")); await shot("15-gone");
  await box.fill("/image a boat"); await until("off: it asks for a model", () => has("No model does this yet.")); await box.fill("");
} catch (e) { await over.wrong(e); }
ok("nobody but the stand-in was asked, with the right key", drawn.every((x) => x.key === "Bearer test"));
await over(() => draws.close());
