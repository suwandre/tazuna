// The website's picture of the phone, a real one: a conversation about a test that really fails, run by tazuna in its terminal, opened again
// by the desktop's side and answered on the phone's page. Only the model's words come from a script.
//   node desktop/site/screens.mjs OUT        after `cargo build` and `npm run phone`
import fs from "node:fs"; import path from "node:path"; import { createRequire } from "node:module"; import { fileURLToPath } from "node:url";
process.chdir(fileURLToPath(new URL("../..", import.meta.url)));
const { MODEL, PLAY, ok, sleep, stage, until, wrong } = await import("../../bench/phone_stage.mjs"), pw = createRequire(import.meta.url)(process.env.PW ?? "playwright"), { ASK, SAY, STEPS, branch } = await import("./story.mjs");
const OUT = path.resolve(process.argv[2] ?? "out/site"), EXE = process.env.EXE ?? "target/debug/tazuna"; fs.mkdirSync(OUT, { recursive: true });

const NEXT = "Good. Merge it into main.";
/** (as long as a model takes over a step: the times on the screens are the run's own) */
PLAY.wait = 1400; PLAY["fails on CI"] = [STEPS, SAY.yes]; PLAY["Merge it into main"] = [[["bash", { command: "git switch main && git merge fix/retry" }]], "Merged into `main`."];
MODEL.model = "your-model";

const s = await stage(EXE, "desktop/dist-phone", { TAZUNA_PHONE_IDLE: "600" }, "api-gateway");
try {
  branch(s);

  // in the terminal
  const t = s.openTerminal(["--mode", "auto", "--model", MODEL.model], 30, 96); await until("the terminal", () => t.text.trim());
  await sleep(1500); 
  await t.say(ASK); await until("it asks", () => t.has("Allow this command?"), 40000); await sleep(1200); t.key("y"); await sleep(1200); t.key("\r"); await until("pushed", () => t.has("Pushed to"), 20000); await sleep(2500); console.log(t.text);
  t.p.kill(); await sleep(500);

  // in the window
  const w = s.openWindow(); await until("window", () => w.view); w.say({ op: "sessions" });
  const row = fs.readFileSync(path.join(s.home, ".local/share/tazuna/runs.jsonl"), "utf8").trim().split("\n").map(JSON.parse).at(-1), id = row.meta.session_id;
  w.say({ op: "resume", id }); await until("the conversation", () => w.blocks.some((b) => b.kind === "done")); await sleep(500);

  // on the phone: it asks before it pushes
  w.say({ op: "mode", mode: "ask" }); w.say({ op: "phone", do: "pair", req: 1 });
  for (const dark of [false, true]) {
    w.phone = null; w.say({ op: "phone", do: "pair", req: dark ? 3 : 1 }); const link = (await until("code", () => w.phone?.code)).link, b = await pw.webkit.launch();
    const c = await b.newContext({ ...pw.devices["iPhone 15 Pro"], viewport: { width: 393, height: 812 }, colorScheme: dark ? "dark" : "light", deviceScaleFactor: 3 }), p = await c.newPage(); p.setDefaultTimeout(8000);
    await p.addInitScript(() => addEventListener("DOMContentLoaded", () => { const e = document.createElement("style"); e.textContent = `:root { --top: 54px !important; --bot: 20px !important; }`; document.head.append(e); }));
    await p.goto(`http://127.0.0.1:${s.PORT}/?here&check${link.slice(link.indexOf("#"))}`);
    const ask = await until("number", () => [w.phone?.asks].flat()[0]); w.say({ op: "phone", do: "allow", phone: ask.id, yes: true, req: 2 }); await sleep(1200);
    await p.locator(".box button, .pair button").last().click().catch(() => {}); await sleep(600); const skip = p.getByText("Not now"); if (await skip.count()) await skip.click();
    if (!dark) { w.say({ op: "send", text: NEXT }); await until("it asks", () => w.view.asking, 20000); }
    await sleep(700); await p.screenshot({ path: path.join(OUT, `phone-home-${dark ? "dark" : "light"}.png`) });
    await p.getByText("The retry test fails").first().click(); await sleep(1800); await p.screenshot({ path: path.join(OUT, `phone-${dark ? "dark" : "light"}.png`) });
    if (dark) console.log(JSON.stringify(w.view.asking).slice(0, 300)); await b.close();
  }
  console.log(w.view.blocks.map((b) => `${b.kind} ${b.name ?? ""} ${(b.text ?? b.cmd ?? JSON.stringify(b.input ?? "")).slice(0, 90)}`).join("\n"));
} catch (e) { ok("runs through", false, e.stack); } finally { await s.stop(); }
console.log(wrong.length ? `${wrong.length} wrong` : "all right"); process.exit(0);
