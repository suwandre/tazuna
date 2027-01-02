// A model that looks at pictures for one that takes none, picked and used for real in the desktop window, for nothing: the real
// core in a home folder of its own (bench/phone_stage.mjs), its window in a browser, and stand-ins in place of the models. The
// one that looks really reads tazuna's test picture; one is blind, and one is never there. Then who does what in a /build: when
// each role runs, and the line before its plan. All of it is on one page of the settings.
//   npx vite build --outDir DIST && (cd .. && cargo build) && PW=playwright node review/sees.mjs DIST [SHOTS] [tazuna]
// LOOK=light; ENGINE=webkit.
import { createServer } from "node:http";
import fs from "node:fs";
import path from "node:path";
import { createHash } from "node:crypto";
import zlib from "node:zlib";
import { asked, MODEL, ok, pictures, PLAY, sleep, stage } from "../../bench/phone_stage.mjs";
import { exe, until, windowOn } from "./made_window.mjs";

// ── the one that looks: what stands in the test picture, read from its dots (src/see.rs `test_picture`) ──
const FONT = ["75557", "26227", "71747", "71717", "55711", "74717", "74757", "71111", "75757", "75717"];
function digits(png) {
  let at = 8, w = 0; const parts = [];
  while (at < png.length) { const n = png.readUInt32BE(at), kind = png.toString("latin1", at + 4, at + 8), d = png.subarray(at + 8, at + 8 + n); if (kind === "IHDR") w = d.readUInt32BE(0); if (kind === "IDAT") parts.push(d); at += 12 + n; }
  const raw = zlib.inflateSync(Buffer.concat(parts)), dark = (x, y) => raw[(y * 16 + 8) * (w + 1) + 1 + x * 16 + 8] < 128;
  return w !== 336 ? null : [0, 1, 2, 3, 4].map((d) => FONT.indexOf([1, 2, 3, 4, 5].map((y) => [0, 1, 2].reduce((v, x) => v * 2 + (dark(1 + d * 4 + x, y) ? 1 : 0), 0)).join(""))).join("");
}
const looked = []; let hold = null;
const looks = createServer((q, r) => { if (q.method === "GET") { r.setHeader("content-type", "application/json"); return r.end(JSON.stringify({ object: "list", data: ["eagle-2", "mole-1"].map((id) => ({ id, object: "model" })) })); }
  let b = ""; q.on("data", (d) => (b += d)); q.on("end", async () => {
    const v = JSON.parse(b), parts = v.messages.flatMap((m) => (Array.isArray(m.content) ? m.content : [])), pic = parts.find((p) => p.type === "image_url")?.image_url.url, bytes = pic && Buffer.from(pic.split(",")[1], "base64");
    looked.push({ model: v.model, tools: v.tools?.length ?? 0, words: parts.map((p) => p.text ?? "").join(" "), bytes, key: q.headers.authorization });
    if (hold) await hold;
    const n = bytes && digits(bytes), say = v.model === "mole-1" ? "The digits are 12345." : n ?? "The start page of a shop. At the top a dark bar; its title is cut off at the right.";
    r.writeHead(200, { "content-type": "text/event-stream", connection: "close" });
    for (const x of [{ choices: [{ index: 0, delta: { role: "assistant", content: say } }] }, { choices: [{ index: 0, delta: {}, finish_reason: "stop" }] }, { choices: [], usage: { prompt_tokens: 900, completion_tokens: 30, total_tokens: 930 } }]) r.write(`data: ${JSON.stringify(x)}\n\n`);
    r.end("data: [DONE]\n\n");
  }); });
await new Promise((r) => looks.listen(0, "127.0.0.1", r));

const s = await stage(exe, null, { SUBROUTER_API_KEY: "test", OPENROUTER_API_KEY: "test", MORTERA_API_KEY: "", TAZUNA_SYNC: "http://127.0.0.1:9" }, "foldfox");
pictures(s.repo); s.git("add", "-A"); s.git("commit", "-qm", "shots");
const conf = path.join(s.home, ".config/tazuna"), data = path.join(s.home, ".local/share/tazuna"), at = `http://127.0.0.1:${looks.address().port}/v1`, read = (f) => JSON.parse(fs.readFileSync(path.join(conf, f)));
fs.mkdirSync(conf, { recursive: true }); fs.mkdirSync(data, { recursive: true });
// (what OpenRouter's list says of who takes pictures: two that do and one that does not)
const model = (id, name, sees, price) => ({ id, name, context_length: 200000, architecture: { input_modalities: sees ? ["text", "image"] : ["text"], output_modalities: ["text"] }, pricing: { prompt: price, completion: price }, supported_parameters: ["tools"] });
fs.writeFileSync(path.join(data, "openrouter-models.json"), JSON.stringify({ data: [model("meta/muse-ember-1.1", "Meta: Muse Ember 1.1", true, "0.000001"), model("z-ai/glm-5.3", "Z.ai: GLM 5.3", false, "0.0000002"), model("google/gemma-4-31b-it:free", "Google: Gemma 4 31B (free)", true, "0")] }));

// (a server of the user's own, as the core keeps it: src/model_servers.rs)
const server = `TAZUNA_MODEL_SERVER_${createHash("sha256").update(at).digest("hex").toUpperCase()}`; fs.mkdirSync(path.join(data, "model-servers"), { recursive: true });
fs.writeFileSync(path.join(data, "model-servers", `${server}.json`), JSON.stringify({ name: "Lookout", url: at, key: "", models: ["eagle-2", "mole-1"], efforts: [] }));

// ── the one you talk to takes no pictures: its server says so at the first, and then it asks for a look ──
Object.assign(PLAY, { LOOK: [[["see", { path: "shots/start.png", question: "Is anything cut off?" }]], "Its title is cut off at the right."], AGAIN: [[["see", { path: "shots/gone.png" }]], "That one is not there."],
  BUILD: [[["bash", { command: "sleep 2" }], ["plan", { steps: ["the base", "the shop page", "the whole checked"], doing: [1] }], ["bash", { command: "sleep 1" }]], "Built."] });
PLAY.blind = true;
const first = s.openWindow(); await until("the core", () => first.view); first.say({ op: "model", ...MODEL }); first.say({ op: "mode", mode: "auto" }); first.say({ op: "send", text: "Which colours suit the start screen?" });
await until("a chat from before", () => first.blocks.at(-1)?.kind === "done", 20_000); first.p.kill();
const { p, shot, has, box, side, over } = await windowOn(s), d = p.getByRole("dialog", { name: "Settings" }), k = p.getByRole("dialog", { name: "Model for: What a picture shows" });
const settings = async (part) => { await side.getByRole("button", { name: /^Settings/ }).click(); await d.getByRole("button", { name: "Models by job" }).click(); if (part) await d.getByRole("button", { name: part, exact: true }).click(); await sleep(250); };
const row = (n) => d.getByRole("button", { name: new RegExp(`^${n}: `) }), sight = () => p.locator("[data-composer]").getByRole("status"), flat = async (l) => (await l.innerText()).replace(/\s+/g, " ");
const attach = async (f) => { s.picks = [path.join(s.repo, f)]; await p.getByRole("button", { name: /^Attach/ }).or(p.locator("button[title^=Attach]")).first().click(); await until("attached", () => p.getByRole("group", { name: "1 attachments" }).isVisible()); };
const send = async (t) => { await box.fill(t); await box.press("Enter"); };

try {
  await until("the chat is listed", () => side.getByText("Which colours suit").first().isVisible(), 20_000); await side.getByText("Which colours suit").first().click(); await until("and opens", () => has("Hello from the stand-in."));
  // ── nobody is picked: the picture is refused, as before; then the box knows ──
  await attach("shots/narrow.png"); ok("nothing is said where nobody knows", !(await sight().count())); await send("What is this?"); await until("answered without it", async () => (await p.getByText("Hello from the stand-in.").count()) === 2, 20_000);
  await attach("shots/narrow.png"); await until("now it is known", () => p.getByText("can’t see pictures.").isVisible()); await shot("1-nobody");
  // ── the settings: everybody who may see, and how many do not ──
  await p.locator("[data-composer]").getByRole("button", { name: "Pick one…" }).click(); await k.waitFor(); /* (a long list comes in two goes, this line with the second) */ await until("how many do not", () => k.getByText(/not listed\.$/).isVisible()); const list = await flat(k), find = k.getByRole("textbox"), found = async (q) => { await find.fill(q); await sleep(150); return (await k.locator("[data-row]:not([data-row=footer])").allInnerTexts()).map((t) => t.replace(/\s+/g, " ").trim()); };
  ok("those that see are listed, the blind one is counted", /\d+ more of your models take no pictures, so they are not listed|One more of your models takes no pictures, so it is not listed/.test(list), list.slice(-300)); await shot("2-picker");
  const ember = await found("ember openrouter"), glm = await found("glm openrouter"), own = await found("lookout"); ok("one that sees, with about what a look costs", ember.length === 1 && /\$0\.0016$/.test(ember[0]), ember); ok("one that does not is not there", !glm.length, glm); ok("one nobody knows of is, and it says so", own.length === 2 && own.every((t) => /may not see pictures/.test(t)), own);
  await k.getByRole("button", { name: "Close" }).click(); await k.waitFor({ state: "hidden" });
  // ── two on a server of the user's own: one that reads the test picture, one that does not ──
  await settings("Sees and hears"); await shot("4-off");
  const choose = async (name) => { await row("What a picture shows").click(); await k.waitFor(); await k.getByRole("textbox").fill(name); await sleep(150); await k.locator("[data-row]:not([data-row=footer])").first().click(); };
  let go; hold = new Promise((r) => (go = r)); await choose("mole-1"); await until("it is shown a test picture", () => d.getByText("Showing it a test picture").isVisible()); ok("and cannot be changed meanwhile", await row("What a picture shows").isDisabled()); await shot("5-trying"); hold = null; go();
  await until("one that guesses is not picked", () => d.getByText(/read the test picture wrong\. It was not picked\./).isVisible()); ok("nobody is", /Off$/.test(await row("What a picture shows").getAttribute("aria-label")) && !read("jobs.json").see); await shot("6-failed");
  await choose("eagle-2"); await until("one that reads it is", () => row("What a picture shows").getAttribute("aria-label").then((t) => /: Eagle 2$/.test(t)), 15_000); ok("kept", read("jobs.json").see?.model === "eagle-2", read("jobs.json")); ok("the other's line is gone", !(await d.getByText("It was not picked").count())); await shot("7-picked");
  ok("asked without tools, with nothing but the picture", looked.every((l) => l.tools === 0 && l.bytes), looked.map((l) => [l.model, l.tools]));
  await p.keyboard.press("Escape"); await until("the box says who looks", async () => /Eagle 2 looks at it for/i.test(await flat(sight()))); await shot("8-box");
  // ── it is used ──
  const n = looked.length, a = asked.length; await send("LOOK at it"); await until("the answer", () => has("Its title is cut off at the right."), 20_000);
  ok("the picture went to the one that looks, not to the other", looked.length === n + 1 && looked.at(-1).bytes.equals(fs.readFileSync(path.join(s.repo, "shots/start.png"))) && asked.slice(a).every((m) => !JSON.stringify(m).includes("image_url")), looked.length - n); ok("with the question", looked.at(-1).words.includes("Is anything cut off?"), looked.at(-1).words);
  ok("the other was told what was attached", JSON.stringify(asked.at(-1)).includes("narrow.png did not come along: you take no pictures."), JSON.stringify(asked.at(-1)).slice(-900));
  const turn = p.locator("[data-msg]").last(); const fold = turn.getByRole("button", { name: /^Worked/ }).first(); await until("the steps fold once it is over", async () => (await fold.getAttribute("aria-expanded")) === "false"); await sleep(300); await fold.click(); await until("its step", () => turn.getByText(/start\.png/).first().isVisible()); await shot("9-steps"); await turn.getByRole("button", { name: /Looked at/ }).first().click(); await until("what it was told, beside the picture", () => has("Seen by")); await until("and the picture itself", () => p.getByRole("button", { name: "Preview start.png" }).isVisible()); await turn.getByText("It can miss a detail").scrollIntoViewIfNeeded(); await shot("9-step");
  await send("AGAIN please"); await until("one that is not there is said so", () => has("That one is not there."), 20_000); ok("and nobody was asked", looked.length === n + 1);
  // ── who does what in a /build, and when ──
  await settings("Subagents"); const when = (who) => d.getByRole("button", { name: new RegExp(`^${who} runs `) }); ok("the two that build have no time to choose", !(await when("Worker").count()) && !(await when("Reader").count()) && !(await when("Reviewer").count())); await shot("10-roles");
  await d.getByRole("button", { name: "Add a role…" }).click(); await p.keyboard.type("Tester"); await d.getByRole("textbox", { name: "What it does" }).fill("Runs the program and says what breaks"); await when("Tester").click(); await shot("11-when"); await p.getByRole("menuitem", { name: /At the end of every build/ }).click(); await d.getByRole("button", { name: "Add", exact: true }).click();
  await until("the role is there", () => when("Tester").isVisible()); ok("with its time, kept", read("team.json").when?.tester === "end" && read("team.json").own[0].name === "Tester", read("team.json"));
  await when("Tester").click(); await p.getByRole("menuitem", { name: /Only when you ask/ }).click(); await until("changed", () => read("team.json").when?.tester === "asked"); await d.getByRole("radio", { name: "Other models" }).or(d.getByRole("button", { name: "Other models" })).first().click(); ok("the same under every lead", /only when you ask/.test(await when("Tester").innerText())); await when("Tester").scrollIntoViewIfNeeded(); await shot("12-role");
  await d.getByRole("button", { name: /^Reviewer: / }).click(); await p.getByRole("menuitem", { name: /Same as the lead/ }).click(); await until("a reviewer that is on has one too", () => when("Reviewer").isVisible()); await when("Reviewer").click(); await p.getByRole("menuitem", { name: /At the end/ }).click(); await until("kept too", () => read("team.json").when?.reviewer === "end");
  await p.keyboard.press("Escape"); await d.waitFor({ state: "hidden" });
  await send("/build the BUILD of a shop"); await until("it says why no plan is there yet", () => has("Reading the project first, then the plan"), 20_000); await shot("13-reading", true); await until("then the plan", () => p.getByRole("button", { name: /0 of 3/ }).isVisible(), 20_000); ok("and the line is gone", !(await has("Reading the project first")));
  await until("done", () => has("Built."), 20_000); const brief = JSON.stringify(asked.at(-1)); ok("the lead knows when each runs", brief.includes("Runs the program and says what breaks. Only when the user asks for it.") && brief.includes("always call the reviewer once on the whole"), brief.slice(0, 3000));
  // ── off again ──
  await settings("Sees and hears"); await row("What a picture shows").click(); await k.getByRole("button", { name: "Turn off" }).click(); await until("off", () => row("What a picture shows").getAttribute("aria-label").then((t) => /Off$/.test(t))); ok("and not kept", !read("jobs.json").see); await shot("14-off");
} catch (e) { await over.wrong(e); }
await over(() => looks.close());
