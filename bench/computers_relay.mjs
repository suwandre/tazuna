// The conversations of the user's other computers through the relay, for nothing: two computers of one account that cannot
// reach each other but there. One has the relay set, the other has none and takes the same. What computers_check.mjs has about
// the conversations is not looked at again.
//
//     (cd relay && npm install) && npm --prefix desktop run phone && cargo build && node bench/computers_relay.mjs [target/debug/tazuna]
import fs from "node:fs";
import path from "node:path";
import { accountServer, MODEL, ok, relayHere, sleep, stage, until as waits, wrong } from "./phone_stage.mjs";

// (where it stops, what the conversation shows then is said with it)
let shown = () => "";
const until = async (what, f, ms = 15000) => { const v = await waits(what, f, ms); if (!v) throw new Error(`stopped at "${what}"${shown()}`); return v; };
const exe = process.argv[2] ?? "target/debug/tazuna", relay = relayHere(8787), account = await accountServer();
// (no port of its own is told to the other one, as outside a check)
const web = { TAZUNA_SYNC: account.url, TAZUNA_PHONE_PORT: undefined };
const mac = await stage(exe, null, { ...web, TAZUNA_PHONE_RELAY: relay.url }, "site"), pc = await stage(exe, null, { ...web, TAZUNA_PHONE_RELAY: undefined }, "shop"), PC = account.link(pc);
account.link(mac);
const conf = (s) => { try { return JSON.parse(fs.readFileSync(path.join(s.kept, "phone.json"), "utf8")); } catch { return {}; } };
const other = (x) => x.heard.computers?.list.find((c) => !c.here), texts = (x) => x.blocks.filter((b) => b.kind === "text").map((b) => b.text);

try {
  await relay.up();
  const w = pc.openWindow(), m = mac.openWindow();
  await until("both windows are up", () => w.view && m.view);
  w.say({ op: "model", ...MODEL }); w.say({ op: "send", text: "Say hello, before" });
  await until("a conversation on the PC", () => w.blocks.at(-1)?.kind === "done");
  for (const x of [w, m, w, m]) { x.say({ op: "sync", do: "send" }); await sleep(250); }
  w.say({ op: "computers", do: "look" }); m.say({ op: "computers", do: "look" });
  await until("the Mac is reached through its relay", () => conf(mac).at?.startsWith("ws://127.0.0.1:8787/ws?r="));
  await until("the PC, which has none, takes the same", () => conf(pc).at?.startsWith("ws://127.0.0.1:8787/ws?r="), 30000);
  ok("each with a room of its own", conf(pc).at !== conf(mac).at);
  await until("the Mac knows where", () => account.all.find((c) => c.id === PC).about && other(m)?.able, 20000);
  m.say({ op: "computers", do: "ask", id: PC });
  await until("both show one number", () => other(m).number && other(m).number === w.heard.computers.asks?.number, 20000);
  w.say({ op: "computers", do: "answer", ask: w.heard.computers.asks.ask, yes: true, may: "write" });
  await until("the PC's chats are there", () => other(m).on && other(m).folders.length === 1);
  const f = mac.openWindow({ TAZUNA_FAR: `@${PC}|${pc.repo}` }, mac.home);
  const brief = (x) => JSON.stringify(x.blocks.slice(-6)).slice(0, 1500);
  shown = () => `\n  here: ${brief(f)}\n  there: ${brief(w)}\n  back in the box: ${JSON.stringify(f.back)}\n  the PC: ${JSON.stringify({ ...other(m), folders: undefined })}`;
  f.say({ op: "resume", id: w.view.session_id });
  await until("the conversation too", () => texts(f).length === 1);
  const from = Date.now();
  f.say({ op: "send", text: "LONG please" });
  await until("a long answer comes whole", () => texts(f)[1]?.endsWith("word399") && f.blocks.at(-1).kind === "done", 30000);
  console.log(`      (${Date.now() - from} ms)`);
  // the relay sleeps or is moved: said, and it is there again by itself
  await relay.down();
  await until("without the relay the PC is away", () => other(m).on === false, 60000);
  await relay.up();
  await until("and back with it", () => other(m).on === true, 60000);
  f.say({ op: "send", text: "Say hello again" });
  await until("the conversation goes on", () => texts(f).length === 3 && texts(f)[2] === "Hello from the stand-in.", 30000);
  // cut off right after a message left: it arrives all the same, once, and soon
  for (const [i, ms] of [0, 40, 200].entries()) {
    const text = `Say hello, cut off ${i}`, at = Date.now();
    f.back = null; f.say({ op: "send", text }); await sleep(ms); await relay.down(); await relay.up();
    await until(`one sent ${ms} ms before the relay went is answered`, () => texts(f).length === 4 + i && f.blocks.at(-1).kind === "done", 30000);
    ok(`once, and not back in the box (${Date.now() - at} ms)`, f.blocks.filter((b) => b.kind === "prompt" && b.text === text).length === 1 && !f.back);
  }
} catch (e) {
  ok("the check runs through", false, e.stack);
} finally {
  account.stop(); await relay.down(); await mac.stop(); await pc.stop(); relay.clean();
}
console.log(wrong.length ? `${wrong.length} wrong` : "all right");
process.exit(wrong.length ? 1 : 0);
