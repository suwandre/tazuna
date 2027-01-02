// More computers behind the website's stand-in (../window/core.ts): PC 1 with a chat at work and one that asks, up to three
// more, and what the page around the window sets (`far.set`): how many, reached or not, what they allow.
import type { Computer, Computers, May } from "../../src/lib/computers";
import "../window/core.ts";
import { FLASH, OPUS, choices, done, now, use } from "../window/world.ts";

type Any = Record<string, any>;
const later = (ms: number) => new Promise((r) => setTimeout(r, ms)), T = (window as Any).__TAURI_INTERNALS__, LOCAL = "qwen3.8-27b";
// the listeners the window adds, heard here too
const cbs = new Map<number, (m: Any) => void>(), ears: Record<string, number[]> = {}, was = { t: T.transformCallback, invoke: T.invoke };
T.transformCallback = (f: (m: Any) => void) => { const id = was.t(f); cbs.set(id, f); return id; };
const msg = (tid: string, m: Any) => { for (const id of ears["tazuna-view"] ?? []) cbs.get(id)?.({ event: "tazuna-view", id: 1, payload: { tid, msg: structuredClone(m) } }); };

const ask = (text: string) => ({ kind: "prompt", text }), say = (text: string) => ({ kind: "text", text, live: false });
const step = (id: string, name: string, input: Any, secs: number, result: string | null = "ok", more: Any = {}) => ({ kind: "tool", id, name, input, result, error: false, declined: false, secs, running: result === null, stopped: false, sub: null, ...more });
type Chat = { dir: string; title: string; ago: number; model: string; messages: number; blocks: Any[]; kept?: boolean; asking?: Any; activity?: string; context: number; cost: number };
const STOCK = "@pc1|C:\\code\\inventory", PRICES = "@pc1|C:\\code\\price-watch", LAB = "@mini|/Users/you/home-lab", BOOKS = "@office|C:\\work\\bookkeeping", CAMS = "@linux|/home/you/cameras";
const chats: Record<string, Chat> = {
  prices: { dir: PRICES, title: "Import the supplier's new price list", ago: 40, model: OPUS, messages: 1, context: 41_000, cost: 0.22, activity: "Tool", kept: true, blocks: [
    ask("Import the supplier's new price list. It is in Downloads. Tell me what went up by more than 10%."),
    step("i1", "bash", { command: "Get-Item ~\\Downloads\\prices-2027.xlsx" }, 0.2, "prices-2027.xlsx  1.4 MB"),
    step("i2", "read", { path: "src/import.py" }, 0.1, "def load(path):\n    book = open_workbook(path)"),
    say("The new list has 4,120 rows and one column more than the last one: the price now comes per pack, with the pack size beside it. The importer would have read a pack's price as a piece's, so I teach it the pack size first."),
    step("i3", "edit", { path: "src/import.py", old: "    price = row[\"price\"]\n", new: "    price = row[\"price\"] / (row[\"pack\"] or 1)\n" }, 0.1),
    step("i4", "bash", { command: "python -m pytest tests/test_import.py" }, 4.1, "9 passed in 3.8s"),
    step("i5", "bash", { command: "python -m price_watch import prices-2027.xlsx" }, 0, null)] },
  stock: { dir: STOCK, title: "Tidy up the old stock tables", ago: 190, model: FLASH, messages: 1, context: 9_200, cost: 0.002, activity: "Tool", blocks: [
    ask("Tidy up the old stock tables. Remove the ones nothing uses any more."),
    step("s1", "bash", { command: "rg -n \"stock_old|stock_2024\" --type py" }, 0.3, "(nothing found)"),
    step("s2", "bash", { command: "sqlite3 inventory.db \".tables\"" }, 0.1, "parts  stock  stock_2024  stock_old  suppliers"),
    say("Nothing reads `stock_old` or `stock_2024`: no code, no view, no trigger. I made a copy of the database first (`inventory-before.db`). Shall I drop the two?"),
    step("s3", "bash", { command: "sqlite3 inventory.db \"drop table stock_old; drop table stock_2024;\"" }, 0, null)],
    asking: { id: "far1", tool: "bash", what: "sqlite3 inventory.db \"drop table stock_old; drop table stock_2024;\"", note: "", once: false, queued: 0 } },
  minimum: { dir: STOCK, title: "Which parts are under their minimum?", ago: 3 * 3600, model: OPUS, messages: 2, context: 18_000, cost: 0.11, kept: true, blocks: [
    ask("Which parts are under their minimum?"), step("m1", "bash", { command: "sqlite3 inventory.db < queries/below_minimum.sql" }, 0.2, "14 rows"),
    say("Fourteen, and three of them are empty:\n\n| Part | In stock | Minimum |\n|---|---:|---:|\n| M3 screws, 8 mm | 0 | 500 |\n| 60 mm fan | 0 | 12 |\n| USB-C sockets | 0 | 40 |\n| Heat sinks | 6 | 20 |\n\nThe other ten miss only a few. The fans take the longest to come: 16 days the last time."), done(9, 0.06, use(1900, 14_000, 420), 3 * 3600 + 900),
    ask("Write the order for the three empty ones."), step("m2", "write", { path: "orders/2026-12-25.csv", content: "part,amount\nM3x8,1000\nFAN60,24\nUSBC,80\n" }, 0.1),
    say("It is in `orders/2026-12-25.csv`: 1,000 screws, 24 fans, 80 sockets, twice the minimum of each. Nothing is sent yet."), done(7, 0.05, use(900, 16_000, 300), 3 * 3600)] },
  fans: { dir: "@pc1|~", title: "A quiet fan curve for this PC", ago: 26 * 3600, model: LOCAL, messages: 1, context: 1900, cost: 0, kept: true, blocks: [ask("A quiet fan curve for this PC"),
    say("Start low and let it get warm before the fans react:\n\n- up to 50 °C: 25%\n- 65 °C: 40%\n- 75 °C: 60%\n- 85 °C: 100%\n\nSet the response time to about 5 seconds, so a short load does not make them jump."), done(6, 0, use(400, 0, 160), 26 * 3600, LOCAL)] },
  driver: { dir: "@pc1|~", title: "Is my graphics driver up to date?", ago: 2 * 86400, model: LOCAL, messages: 1, context: 1200, cost: 0, blocks: [ask("Is my graphics driver up to date?"), say("Yes: 591.44 is installed, and it is the newest one."), done(5, 0, use(300, 0, 60), 2 * 86400, LOCAL)] },
  alerts: { dir: PRICES, title: "Tell me by email when a price drops", ago: 3 * 86400, model: OPUS, messages: 5, context: 52_000, cost: 0.64, blocks: [ask("Tell me by email when a price drops"), say("Done: every morning at 7 it compares the day's prices with yesterday's and writes to you when one fell by 5% or more."), done(140, 0.64, use(8000, 90_000, 3100), 3 * 86400)] },
  backup: { dir: LAB, title: "Did last night's backup run?", ago: 7 * 3600, model: FLASH, messages: 1, context: 3000, cost: 0.0005, kept: true, blocks: [ask("Did last night's backup run?"), step("b1", "bash", { command: "tail -3 ~/home-lab/backup.log" }, 0.1, "02:14 done, 3.1 GB in 9 min"), say("Yes, at 02:14: 3.1 GB in 9 minutes, no errors."), done(4, 0.0005, use(900, 1800, 60), 7 * 3600, FLASH)] },
  names: { dir: "@mini|~", title: "Short names for a home server", ago: 4 * 86400, model: FLASH, messages: 1, context: 700, cost: 0.0001, blocks: [ask("Short names for a home server"), say("Hearth, Attic, Moss, Harbor, Lantern."), done(3, 0.0001, use(300, 0, 40), 4 * 86400, FLASH)] },
  taxes: { dir: BOOKS, title: "Sort December's receipts", ago: 86400, model: OPUS, messages: 3, context: 22_000, cost: 0.2, blocks: [ask("Sort December's receipts"), say("41 receipts, sorted by day and kind. Two have no date: I put them in `check/`."), done(60, 0.2, use(3000, 20_000, 900), 86400)] },
  night: { dir: CAMS, title: "The garden camera drops at night", ago: 5 * 86400, model: OPUS, messages: 4, context: 30_000, cost: 0.4, blocks: [ask("The garden camera drops at night"), say("Its infrared light draws more than the long cable carries. A thicker cable or a supply beside the camera fixes it."), done(80, 0.4, use(3000, 30_000, 900), 5 * 86400)] },
};
const pcOf = (dir: string) => /^@([^|]+)/.exec(dir)![1], bare = (dir: string) => dir.replace(/^@[^|]+\|/, "");

// how things stand, as the page around the window sets it
const at = { n: 1, on: true, may: "write" as May, number: "", gone: 0 }, ours: Record<string, "off" | "read" | "write"> = {}, open = new Map<string, Any>();
const some: [string, string, string, string[]][] = [["pc1", "PC 1", "Windows 11", [PRICES, STOCK]], ["mini", "Mac mini", "macOS 27", [LAB]], ["office", "Office PC", "Windows 11", [BOOKS]], ["linux", "Linux box", "Ubuntu 26.04", [CAMS]]];
const list = (): Computer[] => [{ id: "here", name: "Your MacBook Pro", system: "macOS 27", here: true, on: true, may: "write", ours: "write", home: "", folders: [], kept: [] },
  ...some.slice(0, at.n).map(([id, name, system, folders], i): Computer => ({ id, name, system, on: i ? id !== "office" : at.on, seen: i ? now - 2 * 86400 : at.gone, may: i ? "write" : at.may, number: i ? undefined : at.number, ours: ours[id] ?? "write", home: `@${id}|~`, folders,
    kept: Object.entries(chats).filter(([, c]) => c.kept && pcOf(c.dir) === id).map(([k]) => k) }))];
const reached = (id: string) => { const c = list().find((x) => x.id === id); return !!c?.on && (c.may === "read" || c.may === "write"); };
const state = (c: Chat) => (c.asking ? "asking" : c.activity ? "working" : null);
const computers = (): Computers & Any => ({ type: "computers", list: list(), live: Object.entries(chats).filter(([, c]) => state(c) && reached(pcOf(c.dir))).map(([id, c]) => ({ id, dir: c.dir, title: c.title, state: state(c)! })) });
let me = ""; const tellAll = () => { if (me) msg(me, computers()); };

const viewOf = (c: Chat, id: string | null): Any => { const away = !reached(pcOf(c.dir));
  return { type: "view", from: 0, calls_from: 0, subagents_from: 0, model: c.model, effort: c.model === LOCAL ? "" : "high", cwd: bare(c.dir), profile: /\|~$/.test(c.dir) ? "chat" : "repo", mode: "auto", cost: c.cost, usage: use(2000, Math.max(0, c.context - 2000), 700), turns: c.messages, context: c.context, context_window: c.model === LOCAL ? 65_536 : 200_000,
    changes: [], edit_points: [], calls: [], subagents: [], tasks: [], limits: c.model.startsWith("claude") ? [36, 58] : null, balance: 12.4, session_id: id, activity: c.activity && !away ? c.activity : c.blocks.length ? "Done" : "Ready", asking: away ? null : c.asking ?? null,
    blocks: away ? c.blocks.map((b) => (b.running ? { ...b, running: false, stopped: true } : b)) : c.blocks }; };
const show = (id: string) => { for (const [tid, v] of open) if (v.id === id) msg(tid, viewOf(chats[id] ?? v.chat, v.saved === false ? null : id)); };
async function write(id: string, text: string) { const c = chats[id], b = { ...say(""), live: true }; c.blocks.push(b); c.activity = "Text"; for (const w of text.match(/\S+\s*/g)!) { b.text += w; show(id); await later(26); } b.live = false; }
const finish = (id: string, secs: number) => { const c = chats[id], cost = c.model === LOCAL ? 0 : c.model === FLASH ? 0.0008 : 0.03; c.cost += cost; c.blocks.push(done(secs, cost, use(900, 12_000, 300), 0, c.model)); c.activity = undefined; c.ago = 0; show(id); tellAll(); };

// PC 1's chat at work goes on by itself, seen or not
(async () => {
  const c = chats.prices, last = () => c.blocks.at(-1)!, run = async (ms: number, result: string) => { await later(ms); Object.assign(last(), { running: false, result, secs: ms / 1000 }); show("prices"); await later(700); };
  await run(26_000, "4,120 rows, 0 errors");
  c.blocks.push(step("i6", "bash", { command: "python -m price_watch compare --over 10" }, 0, null)); show("prices"); await run(14_000, "37 parts");
  await write("prices", "All 4,120 rows are in. **37 parts went up by more than 10%**, most of them cables. The largest steps:\n\n| Part | Was | Is now | |\n|---|---:|---:|---:|\n| HDMI cable, 2 m | €4.10 | €5.90 | +44% |\n| 60 mm fan | €3.20 | €4.05 | +27% |\n| USB-C sockets | €0.38 | €0.46 | +21% |\n\nThe whole list is in `reports/over-10.csv`.");
  finish("prices", 71);
})();

const OPS: Record<string, (tid: string, m: Any) => unknown> = {
  resume: (tid, m) => { open.set(tid, { id: m.id, dir: chats[m.id].dir }); chats[m.id].kept = true; setTimeout(() => show(m.id), 120); },
  full: (tid) => { const v = open.get(tid); if (v) show(v.id); },
  models: (tid) => { const v = open.get(tid)!, c = chats[v.id] ?? v.chat; msg(tid, { type: "models", rebuild: null, choices: [...choices.filter((x: Any) => x.place && x.model !== "qwen3-coder-30b"), { model: LOCAL, label: "Qwen3.8 27B", place: `llama.cpp · ${list().find((x) => x.id === pcOf(c.dir))!.name}`, provider: "llama.cpp", price: "0 / 0", efforts: [], effort: null, bench: "", why_not: null, key_env: null, url: null }].map((x: Any) => ({ ...x, current: x.model === c.model })) }); },
  model: (tid, m) => { const v = open.get(tid)!, c = chats[v.id] ?? v.chat; c.model = m.model; msg(tid, viewOf(c, v.saved === false ? null : v.id)); OPS.models(tid, m); },
  answer: (_tid, m) => void (async () => { const c = chats.stock; if (!c.asking) return; const yes = m.allow !== false; c.asking = undefined; tellAll(); show("stock"); await later(yes ? 900 : 200);
    Object.assign(c.blocks.at(-1)!, { running: false, secs: 0.4, declined: !yes, error: !yes, result: yes ? "" : "declined" }); await write("stock", yes ? "Both are gone, and the program starts and counts as before. The copy from before stays in `inventory-before.db` until you delete it." : "I left both tables as they are."); finish("stock", 12); })(),
};
T.invoke = async (cmd: string, a: Any = {}) => {
  if (cmd === "plugin:event|listen") { (ears[a.event] ??= []).push(a.handler); return was.invoke(cmd, a); }
  const op = cmd === "op" ? a.msg.op : "", dir = String(a.cwd ?? "");
  if (cmd === "start" && dir.startsWith("@")) { const id = `new-${a.tid.slice(0, 6)}`, chat: Chat = { dir, title: "", ago: 0, model: pcOf(dir) === "pc1" && dir.endsWith("~") ? LOCAL : OPUS, messages: 0, blocks: [], context: 0, cost: 0 }; open.set(a.tid, { id, dir, chat, saved: false }); setTimeout(() => { if (open.get(a.tid)?.id === id) msg(a.tid, viewOf(chat, null)); }, 60); return dir; }
  if (op === "computers") { me = a.tid; const m = a.msg;
    if (m.do === "ask") { at.may = "asks"; at.number = "4 7 2"; setTimeout(() => { if (at.may === "asks") { at.may = "write"; tellAll(); far.moved?.(); } }, 6000); far.moved?.(); }
    if (m.do === "leave") { at.may = "off"; far.moved?.(); } if (m.do === "ours") ours[m.id] = m.may; setTimeout(tellAll, 30); return null; }
  if (op === "sessions" && !a.msg.removed) { const dirs = (a.msg.dirs as string[]).filter((d) => d.startsWith("@")); if (dirs.length) setTimeout(() => msg(a.tid, { type: "sessions", dirs: dirs.map((d) => ({ dir: d, list: Object.entries(chats).filter(([, c]) => c.dir === d && c.title).map(([id, c]) => ({ id, first: c.title, last_at: Math.floor(Date.now() / 1000) - c.ago, messages: c.messages, model: c.model })).sort((x, y) => y.last_at - x.last_at) })) }), 20); }
  if (op === "sync") { if (a.msg.do !== "stop") setTimeout(() => msg(a.tid, { type: "sync", on: true, site: "app.tazuna.fyi", ended: "", page: "https://app.tazuna.fyi", sent: now - 140, computers: list().map((c, i) => ({ id: c.id, name: c.name, system: c.system, version: "0.18.0", made: 0, seen: (c.on ? now - 140 * (i + 1) : c.seen!) * 1000, gone: null, here: !!c.here, plan: [212.4, 96.1, 8.2, 31, 4.4][i], paid: [3.12, 0.84, 0.1, 0, 0.02][i], runs: 100 })) }), 20); return null; }
  const v = open.get(a.tid);
  if (op === "resume" && !chats[a.msg.id]) open.delete(a.tid);
  else if (op === "resume" || (v && OPS[op])) return OPS[op](a.tid, a.msg), null;
  if (v && cmd === "send") { const id = v.id; if (!chats[id]) { chats[id] = v.chat; v.saved = true; } const c = chats[id]; c.title ||= a.text; c.messages++; c.blocks.push(ask(a.text)); c.activity = "Thinking"; c.ago = 0; show(id); tellAll(); await later(900);
    const name = list().find((x) => x.id === pcOf(c.dir))!.name; await write(id, `This is the preview, so no model answers. In the app this would run on ${name} now: its files, its keys, its models. You could close this window and it would go on there.`); finish(id, 3); return null; }
  if (v && cmd === "interrupt") { const c = chats[v.id]; if (c) { c.activity = undefined; show(v.id); tellAll(); } return null; }
  if (cmd === "stop" && v) { open.delete(a.tid); return null; }
  if (v && (op === "mode" || op === "effort" || op === "pr" || op === "context_info")) return null;
  return was.invoke(cmd, a);
};

const far = (window as Any).far = {
  at, moved: null as null | (() => void),
  /** `n` other computers; PC 1 reached or not; what it allows here. */
  set: (to: Partial<typeof at>) => { const on = at.on; Object.assign(at, to); if (on && !at.on) at.gone = Math.floor(Date.now() / 1000); tellAll(); for (const id of new Set([...open.values()].map((v) => v.id))) if (chats[id]) show(id); },
};
