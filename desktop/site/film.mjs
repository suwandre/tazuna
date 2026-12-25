// The first screen's terminal is a recording of the real program, not a drawing of one: this plays the session, once with a yes and once
// with a no to its question, and keeps every screen it drew. Only the model's words come from a script.
//   EXE=target/release/tazuna node desktop/site/film.mjs OUT yes, then with no (they share a port)        then `python3 desktop/site/film.py OUT`
import fs from "node:fs"; import path from "node:path"; import { fileURLToPath } from "node:url";
process.chdir(fileURLToPath(new URL("../..", import.meta.url)));
const { MODEL, PLAY, ok, sleep, stage, until, wrong } = await import("../../bench/phone_stage.mjs"), { ASK, SAY, STEPS, branch } = await import("./story.mjs");
const OUT = path.resolve(process.argv[2] ?? "out/film"), EXE = process.env.EXE ?? "target/debug/tazuna", ROWS = 21, COLS = 88; fs.mkdirSync(OUT, { recursive: true });
PLAY.wait = 700; MODEL.model = "your-model";

{
  const answer = process.argv[3] === "no" ? "no" : "yes";
  PLAY["fails on CI"] = [STEPS, SAY[answer]];
  const s = await stage(EXE, "desktop/dist-phone", {}, "api-gateway");
  try {
    branch(s);
    const t = s.openTerminal(["--mode", "auto", "--theme", process.env.LOOK ?? "dark", "--model", MODEL.model], ROWS, COLS); await until("the terminal", () => t.text.trim()); await sleep(2500);
    t.p.stdin.write(`${JSON.stringify({ film: path.join(OUT, `${answer}.jsonl`) })}\n`); await sleep(400);
    for (const c of ASK) { t.key(c); await sleep(16); } await until("typed", () => t.has(ASK)); await sleep(300); t.key("\r");
    await until("it asks", () => /force-with-lease/.test(t.text) && /allow|deny|decline/i.test(t.text), 40000); await sleep(900); console.log(`${t.text}\n${"=".repeat(COLS)}`); fs.writeFileSync(path.join(OUT, `${answer}.asked`), String(Date.now() / 1000));
    if (answer === "yes") { t.key("y"); await sleep(900); t.key("\r"); } else t.key("n"); await until("ended", () => t.has(answer === "yes" ? "Pushed to" : "Not pushed") && /Done|done/.test(t.text), 30000); await sleep(3500); console.log(t.text);
    ok(`${answer}: the remote ${answer === "yes" ? "has" : "does not have"} the fix`, (s.git("rev-parse", "HEAD").toString() === s.git("rev-parse", "origin/fix/retry").toString()) === (answer === "yes"));
  } catch (e) { ok("runs through", false, e.stack); } finally { await s.stop(); }
}
console.log(wrong.length ? `${wrong.length} wrong` : "all right"); process.exit(0);
