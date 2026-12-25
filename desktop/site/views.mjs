// The terminal's two views on one piece of work: a session of three messages, the last one filmed, once in Zen and once in Cockpit. The
// program, its tools, the tests and git are real; the model's words come from a script, and its tokens are counted from what was sent.
//   EXE=target/release/tazuna node desktop/site/views.mjs OUT zen, then with cockpit, then with place, which stops after the first message
//   (they share a port: one after the other)        then `python3 desktop/site/film.py OUT views`
import fs from "node:fs"; import path from "node:path"; import { fileURLToPath } from "node:url";
process.chdir(fileURLToPath(new URL("../..", import.meta.url)));
const { MODEL, PLAY, ok, sleep, stage, until, wrong } = await import("../../bench/phone_stage.mjs"), { ASK, SAY, STEPS, MORE, branch, second } = await import("./story.mjs");
const OUT = path.resolve(process.argv[2] ?? "out/film"), name = process.argv[3] ?? "zen", view = name === "zen" ? "zen" : "cockpit", EXE = process.env.EXE ?? "target/debug/tazuna", ROWS = 30, COLS = 128; fs.mkdirSync(OUT, { recursive: true });
PLAY.wait = 500; PLAY.counts = true; MODEL.model = "your-model"; PLAY["fails on CI"] = [STEPS, SAY.yes]; for (const [word, , steps, say] of MORE) PLAY[word] = [steps, say];

const s = await stage(EXE, "desktop/dist-phone", {}, "api-gateway");
try {
  branch(s); second(s);
  const t = s.openTerminal(["--mode", "auto", "--design", view, "--provider", MODEL.url, "--key-env", MODEL.key_env, "--model", MODEL.model, "--price", "0.3,0.006,1.2"], ROWS, COLS); await until("the terminal", () => t.text.trim()); await sleep(2500);
  const done = () => /✓ (Done|done)/.test(t.text);
  await t.say(ASK); await until("it asks", () => t.has("Allow this command?"), 40000); await sleep(1300); t.key("y"); await sleep(1200); t.key("\r"); await until("pushed", () => t.has("Pushed to") && done(), 30000); await sleep(1500);
  if (name === "place") { t.p.stdin.write(`${JSON.stringify({ film: path.join(OUT, "place.jsonl") })}\n`); await sleep(1200); console.log(t.text); await s.stop(); process.exit(0); }
  await t.say(MORE[0][1]); await until("answered", () => t.has("to spare.") && done(), 30000); await sleep(1500);
  t.p.stdin.write(`${JSON.stringify({ film: path.join(OUT, `${view}.jsonl`) })}\n`); await sleep(500);
  for (const c of MORE[1][1]) { t.key(c); await sleep(24); } await sleep(300); t.key("\r"); await sleep(1500); await until("mended", () => t.has("no longer waits on") && done(), 40000); await sleep(3000); console.log(t.text);
} catch (e) { ok("runs through", false, e.stack); } finally { await s.stop(); }
console.log(wrong.length ? `${wrong.length} wrong` : "all right"); process.exit(0);
