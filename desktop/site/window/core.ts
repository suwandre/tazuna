// The program behind the window on the website: a stand-in for `tazuna app-server` and the Tauri shell. It knows one recorded conversation
// (story.json, from ../views.mjs) and a few made-up ones (world.ts), does what needs no model (another model picked, a mode, an automation
// switched off, a review read), and says plainly that nobody answers here. Nothing is kept and nothing leaves the page.
import story from "./story.json";
import { FLASH, HOME, OPUS, PROJECT, automations, choices, done, keys, now, rows, sources, talks, use } from "./world.ts";

declare const VERSION: string;
type Any = Record<string, any>;
const here = window as Any, calm = matchMedia("(prefers-reduced-motion: reduce)").matches, later = (ms: number) => new Promise((r) => setTimeout(r, ms));

// what the window keeps on a computer is kept for this visit only: the page around it says it stores nothing
const drawer = () => { const m = new Map<string, string>(); return { getItem: (k: string) => m.get(k) ?? null, setItem: (k: string, v: string) => void m.set(k, String(v)), removeItem: (k: string) => void m.delete(k), clear: () => m.clear(), key: (i: number) => [...m.keys()][i] ?? null, get length() { return m.size; } }; };
for (const name of ["localStorage", "sessionStorage"]) Object.defineProperty(window, name, { value: drawer(), configurable: true });
localStorage.setItem("tazuna.setup", "1"); localStorage.setItem("tazuna.projects", JSON.stringify([PROJECT])); localStorage.setItem("tazuna.theme", new URLSearchParams(location.search).get("look") ?? "dark");

// it stands inside a page: nothing in it may take the page's focus before it was used, or move the page under the reader
const focus = HTMLElement.prototype.focus; HTMLElement.prototype.focus = function (o) { if (document.hasFocus()) focus.call(this, { ...o, preventScroll: true }); };
Element.prototype.scrollIntoView = function (o) {
  const to = typeof o === "object" ? o : { block: o === false ? "end" : "start" } as ScrollIntoViewOptions;
  for (let e = this.parentElement; e && e !== document.documentElement; e = e.parentElement) {
    if (e.scrollHeight <= e.clientHeight + 1 || !/auto|scroll/.test(getComputedStyle(e).overflowY)) continue;
    const a = this.getBoundingClientRect(), b = e.getBoundingClientRect(), up = a.top - b.top - e.clientTop, down = a.bottom - b.top - e.clientTop - e.clientHeight;
    const by = to.block === "center" ? (up + down) / 2 : to.block === "end" ? down : to.block === "nearest" ? (up < 0 ? up : down > 0 ? Math.min(down, up) : 0) : up; if (by) e.scrollBy({ top: by, behavior: calm ? "auto" : to.behavior });
  }
};

// the conversations that are open: what each shows, told again whole each time something in it changes
const told: Record<string, number[]> = {}, back: ((m: Any) => void)[] = [], open = new Map<string, Any>();
const tell = (event: string, payload: unknown) => { for (const id of told[event] ?? []) back[id]?.({ event, id: 1, payload: structuredClone(payload) }); }, msg = (tid: string, m: Any) => setTimeout(() => tell("tazuna-view", { tid, msg: m }), 12), show = (tid: string) => { const v = open.get(tid); if (v) tell("tazuna-view", { tid, msg: v }); };
const blank = (cwd: string): Any => ({ type: "view", from: 0, model: OPUS, effort: "high", cwd, profile: cwd === HOME ? "chat" : "repo", mode: "auto", cost: 0, usage: use(0, 0, 0), turns: 0, context: 0, context_window: 200_000, changes: [], edit_points: [], blocks: [], calls: [], subagents: [], tasks: [], activity: "Ready", session_id: null, limits: [36, 58], limits_reset: now + 2 * 3600 + 14 * 60, balance: 12.4 });

const REC = story.view as Any, ends = REC.blocks.flatMap((b: Any, i: number) => (b.kind === "done" ? [i] : [])), shift = (now - 45) * 1000 - REC.blocks[ends[2]].ended_at;
/** The recorded conversation, as if it had ended a moment ago. */
const recorded = (): Any => ({ ...blank(PROJECT), ...structuredClone(REC), from: 0, calls_from: 0, subagents_from: 0, profile: "repo", session_id: "story", limits: null, balance: 12.4, blocks: REC.blocks.filter((b: Any) => !/^(lane manual|── resumed)/.test(b.text ?? "")).map((b: Any) => (b.kind === "done" ? { ...b, ended_at: b.ended_at + shift, provider: "DeepSeek" } : b)) });
{ // (without its first line, which says how it was started)
  const n = REC.blocks.findIndex((b: Any) => b.kind === "prompt"); REC.calls = REC.calls.map((c: Any) => ({ ...c, block: c.block - n, provider: "DeepSeek" }));
  REC.changes = [[0, "test/retry.test.js", 4, 2], [2, "test/queue.test.js", 3, 2]].map(([turn, path, added, removed]) => ({ turn, at_block: ends[turn as number] - n, undone: false, can_undo: true, files: [{ path, added, removed, status: "M" }] }));
  REC.edit_points = [];
}
const talk = (id: string): Any => { if (id === "story") return recorded(); const t = talks[id]; return t ? { ...blank(t.dir), model: t.model, session_id: id, blocks: structuredClone(t.blocks), cost: t.cost, usage: t.use, turns: 1, context: t.context, changes: t.changes ?? [], asking: t.asking ?? null, activity: t.asking ? "Tool" : "Ready", limits: t.model.startsWith("claude") ? [36, 58] : null } : { ...blank(PROJECT), session_id: id }; };
const diffs = story.diffs as string[], CREDIT = "diff --git a/src/credit.js b/src/credit.js\n--- a/src/credit.js\n+++ b/src/credit.js\n@@ -3,5 +3,5 @@ import { add, roundCents } from \"./money.js\";\n /** What goes back as store credit. */\n export function creditFor(lines) {\n-  return lines.map(roundCents).reduce(add, 0);\n+  return roundCents(lines.reduce(add, 0));\n }\n";
const diffOf = (tid: string, turn: number | null | undefined, path?: string | null) => (open.get(tid)?.session_id === "credit" ? CREDIT : (turn == null ? diffs : [diffs[turn ? 1 : 0]]).filter((d) => !path || d.includes(` b/${path}\n`)).join(""));

/** Words that come as a model's do. */
async function write(tid: string, text: string, secs = 2) {
  const v = open.get(tid)!, b = { kind: "text", text: "", live: true }; v.blocks.push(b); v.activity = "Text";
  if (!calm) for (const w of text.match(/\S+\s*/g)!) { b.text += w; show(tid); await later(26); if (!open.has(tid)) return; }
  b.text = text; b.live = false; v.blocks.push(done(secs, 0, use(0, 0, 0), 0, v.model)); v.activity = "Ready"; show(tid);
}
const HONEST = "This is tazuna's real window, but here in your browser there is no model behind it, so nobody can answer that.\n\nHave a look around: open a step, review the change, switch the model, ask in the side chat what it knows. [Get tazuna](https://github.com/suwandre/tazuna#readme) and the answer is a real one.";
const SIDE = "In the app I'd answer that. A side chat knows the whole conversation, changes no file, and nothing in it goes back. Here in your browser there is no model behind it.";
async function reply(tid: string, text: string, say: string, wait = 900) {
  const v = open.get(tid); if (!v) return; v.blocks.push({ kind: "prompt", text }); v.activity = "Thinking"; v.session_id ??= `new-${tid}`; show(tid); await later(calm ? 0 : wait); if (open.has(tid)) await write(tid, say);
}
/** The library's question, answered. */
async function decide(tid: string, yes: boolean) {
  const v = open.get(tid); if (!v?.asking) return; v.asking = null; const step = v.blocks.at(-1); v.activity = "Tool"; show(tid); await later(yes && !calm ? 1400 : 200);
  Object.assign(step, { running: false, secs: 1.4, declined: !yes, error: !yes, result: yes ? "changed 1 package in 1s" : "declined" }); show(tid);
  if (yes) { v.blocks.push({ kind: "tool", id: "u3", name: "bash", input: { command: "npm test" }, result: null, error: false, running: true, secs: 0 }); show(tid); await later(calm ? 0 : 1600); Object.assign(v.blocks.at(-1), { running: false, secs: 3.2, result: "✔ 46 tests" }); }
  await write(tid, yes ? "It is on 2.4.1 now, and all 46 tests pass. 3.0 is out as well, but it drops the callback we still use in `gateway.js`, so I left that alone." : "Not installed, because you said no. 2.4.1 is there when you want it.", 6);
}

let picked = ""; const settings: Any = { data_any: false, route: true, spend_cap: 5, spent_24h: 0.41, recall: true, autocompact: null, reasoning_as_text: "auto" }, mcp: Any = { on: true, servers: [{ name: "github", target: "https://api.githubcopilot.com/mcp/" }] };
const phone: Any = { on: false, phones: [], way: "relay", about: "tazuna's relay, from any network. What passes is sealed here and opened on your phone, so the relay cannot read it.", off: null, closed: false, awake: false, code: null, asks: null };
const listed = (id: string, first: string, ago: number, messages: number, model: string) => ({ id, first, last_at: now - ago, messages, model });
const OPS: Record<string, (tid: string, m: any, v: any) => unknown> = {
  sessions: (tid, m) => msg(tid, { type: "sessions", removed: m.removed, dirs: m.removed ? [] : [HOME, PROJECT].map((dir) => ({ dir, list: [...(dir === PROJECT ? [listed("story", "The retry test fails on CI but passes here. Fix it on my branch and push it.", 45, 3, FLASH)] : []), ...Object.entries(talks).filter(([, t]) => t.dir === dir).map(([id, t]) => listed(id, t.title, t.ago, t.messages, t.model))] })) }),
  resume: (tid, m) => { open.set(tid, talk(m.id)); setTimeout(() => show(tid), 10); },
  full: (tid) => show(tid),
  models: (tid, _, v) => msg(tid, { type: "models", rebuild: null, choices: choices.map((c) => ({ ...c, current: c.model === (picked && !v?.blocks.length ? picked : v?.model ?? OPUS) })) }),
  model: (tid, m, v) => { picked = m.model; Object.assign(v, { model: m.model, effort: m.effort ?? v.effort, limits: m.model.startsWith("claude") ? [36, 58] : null }); show(tid); OPS.models(tid, m, v); },
  effort: (tid, m, v) => { v.effort = m.effort; show(tid); }, mode: (tid, m, v) => { v.mode = m.mode; show(tid); },
  automations: (tid) => msg(tid, { type: "automations", closed: null, list: automations }),
  automation_on: (tid, m) => { const a = automations.find((x) => x.id === m.id); if (a) a.on = m.on; OPS.automations(tid, m, null); msg(tid, { type: "moved", req: m.req, ok: true }); },
  automation_read: (tid, m) => { for (const a of automations) if (!m.id || a.id === m.id) for (const r of a.runs) r.unread = false; OPS.automations(tid, m, null); },
  usage: (tid) => msg(tid, { type: "usage", rows: rows(VERSION) }), usage_sources: (tid) => msg(tid, { type: "usage_sources", seq: Date.now(), providers: sources }),
  accounts: (tid) => msg(tid, { type: "accounts", plan: [{ label: "Current session", used: 36, resets: reset(134) }, { label: "Current week (all models)", used: 58, resets: reset(26 * 60) }], plan_notes: [], credits: [{ provider: "DeepSeek", left: "$12.40 left", page: "https://platform.deepseek.com" }], omniroute: [] }),
  setup: (tid) => msg(tid, { type: "setup", claude: "2.1.357 (Claude Code)", claude_login: true }), pr: (tid) => msg(tid, { type: "pr", none: true, branch: "fix/retry" }), context_info: (tid) => msg(tid, { ...story.context, type: "context_info", instructions: [{ label: "CLAUDE.md", tokens: 214 }], instructions_tokens: 214, mcp_on: true, mcp_servers: ["github"], mcp_tokens: 1460 }),
  complete: (tid) => msg(tid, { type: "complete", commands: [["/clear", "Start a new conversation in this folder"], ["/compact", "Summarize the conversation so far to free context"], ["/create", "Make a command, skill or tool for every model"], ["/init", "Write a CLAUDE.md for this repository"], ["/review", "Review a pull request"]], files: ["src/retry.js", "src/queue.js", "src/credit.js", "src/refunds.js", "src/gateway.js", "test/retry.test.js", "test/queue.test.js", "package.json", ".github/workflows/ci.yml", "README.md"] }),
  review: (tid, m) => msg(tid, { type: "review", scope: m.scope, turn: m.turn ?? null, path: m.path ?? null, prefix: "", base: "main", text: diffOf(tid, m.scope === "turn" ? m.turn : null, m.path) }), diff: (tid, m) => msg(tid, { type: "diff", turn: m.turn, path: m.path, text: diffOf(tid, m.turn, m.path) }),
  undo: (tid, m, v) => { const c = v.changes.find((x: Any) => x.turn === m.turn); if (c) Object.assign(c, { undone: true, can_undo: false, can_redo: true }); show(tid); }, redo: (tid, m, v) => { const c = v.changes.find((x: Any) => x.turn === m.turn); if (c) Object.assign(c, { undone: false, can_undo: true, can_redo: false }); show(tid); },
  fork: (tid, m) => { open.set(tid, { ...blank(PROJECT), model: m.model, effort: m.effort ?? "", mode: "plan", session_id: `side-${tid}`, limits: null }); setTimeout(async () => { show(tid); if (!tour) return; tour = false; await later(700); await reply(tid, "Why 200 ms and not 100?", "On CI the second try waits 80 ms and half as much again, so it comes after 120. 200 is safely past that, and it costs nothing: the test moves the clock, nobody waits.", 1100); }, 30); },
  answer: (tid, m) => void decide(tid, m.allow !== false), rename: () => {}, pin: () => {}, hide: () => {},
  settings: (tid) => msg(tid, { type: "settings", version: VERSION, unsaved: null, keys_error: null, model_blocked: false, providers: keys, ...settings }), route: (_, m) => { settings.route = m.on; }, recall: (_, m) => { settings.recall = m.on; }, spend_cap: (_, m) => { settings.spend_cap = m.value; }, data: (_, m) => { settings.data_any = m.policy === "any"; }, autocompact: (_, m) => { settings.autocompact = m.value; }, reasoning_as_text: (_, m) => { settings.reasoning_as_text = m.value; },
  mcp: (tid) => msg(tid, { type: "mcp", claude: true, note: "", ...mcp }), mcp_on: (tid, m) => { mcp.on = m.on; OPS.mcp(tid, m, null); }, hook: (tid) => msg(tid, { type: "hook", cwd: PROJECT, after_turn: null, note: "" }), gallery: (tid) => msg(tid, { type: "gallery", list: [], items: [] }), phone: (tid, m) => msg(tid, { type: "phone", req: m.req ?? null, ...phone }),
  search_sessions: (tid, m) => msg(tid, { type: "session_search", query: m.query, hits: [] }),
};
function reset(min: number) { const d = new Date(Date.now() + min * 60_000), h = d.getHours(); return `${d.toLocaleString("en-US", { month: "short" })} ${d.getDate()} at ${h % 12 || 12}:${String(d.getMinutes()).padStart(2, "0")}${h < 12 ? "am" : "pm"}`; }

const ONLY = "Only in the app. There is no folder behind this window.";
const CMDS: Record<string, (a: Any) => unknown> = {
  "plugin:event|listen": (a) => ((told[a.event] ??= []).push(a.handler), a.handler), "plugin:app|version": () => VERSION, widgets_list: () => [], cli_versions: () => [], console_refresh: () => "skipped", copied_files: () => [], open_in: () => [],
  start: async (a) => { open.set(a.tid, blank(a.cwd ?? HOME)); if (picked) open.get(a.tid)!.model = picked; show(a.tid); await later(20); return a.cwd ?? HOME; }, stop: (a) => { open.delete(a.tid); },
  op: (a) => { const { op, req } = a.msg; if (OPS[op]) return OPS[op](a.tid, a.msg, open.get(a.tid)); if (req) msg(a.tid, { type: op === "piece" ? "piece" : "moved", req, ok: false, error: ONLY }); }, git_branch: (a) => (a.path === PROJECT ? "fix/retry" : null), open_link: (a) => { const u = a.url ?? a.href; if (/^https:/.test(u)) window.open(u, "_blank", "noopener"); },
  send: (a) => void reply(a.tid, a.text, open.get(a.tid)?.mode === "plan" && String(open.get(a.tid)?.session_id).startsWith("side-") ? SIDE : HONEST), interrupt: (a) => { const v = open.get(a.tid); if (v) { v.activity = "Ready"; show(a.tid); } },
  open_file: () => { throw ONLY; }, pty_open: () => { throw ONLY; }, image_data: () => { throw ONLY; }, web_image: () => { throw ONLY; },
  read_file: (a) => { const b = [...REC.blocks].reverse().find((x: Any) => x.name === "read" && a.path?.endsWith(x.input.path)); if (!b) throw "Not in the browser."; const text = b.result.replace(/^\[read #\d+\]\n/, ""); return { path: b.input.path, abs: `${PROJECT}/${b.input.path}`, text, lines: text.split("\n").length }; },
};
here.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} };
here.__TAURI_INTERNALS__ = { metadata: { currentWindow: { label: "main" }, currentWebview: { label: "main", windowLabel: "main" } }, transformCallback: (f: (m: Any) => void) => back.push(f) - 1, invoke: async (cmd: string, a: Any = {}) => (await CMDS[cmd]?.(a)) ?? null };

// a Mac's three buttons, which the system draws there and a page does not have
if (navigator.userAgent.includes("Mac")) addEventListener("DOMContentLoaded", () => { const d = document.createElement("div"); d.style.cssText = "position:fixed;left:20.5px;top:21.5px;z-index:99;display:flex;gap:10px;pointer-events:none"; d.innerHTML = ["#ff5f57", "#febc2e", "#28c840"].map((c) => `<i style="width:13px;height:13px;border-radius:50%;background:${c};box-shadow:inset 0 0 0 .5px #0003"></i>`).join(""); document.body.append(d); });

// what the page around it asks for (`tazuna.go`, one of its tabs; `tazuna.look`), and what it hears back when the window is used by hand (`moved`)
let tour = false; type Find = HTMLElement | null | undefined;
const $ = (s: string) => document.querySelector<HTMLElement>(s), named = (s: string, re: RegExp) => [...document.querySelectorAll<HTMLElement>(s)].filter((e) => (re.test(e.title) || re.test(e.textContent!)) && e.offsetParent).at(-1), press = async (e: Find, ms = 60) => { e?.click(); await later(ms); }, esc = () => document.body.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
const until = async (f: () => Find, ms = 3000) => { for (const end = Date.now() + ms; Date.now() < end; await later(30)) { const v = f(); if (v) return v; } }, row = (re: RegExp) => named("aside a[title]", re), over = () => $("[role=dialog]:not(.tz-out), [role=menu]"), back2 = () => named("button", /^(Back to the )?conversation/i), panel = () => named("button", /^Close the work panel/), side = () => $("[data-side]");
/** To a conversation: by its dot in the slim sidebar once it is open, else by its row, there or in the window of all conversations (it shuts as one is chosen). */
const all = () => named("aside button", /^All conversations/), CHATS = "[role=dialog][aria-label='All conversations']:not(.tz-out)", to = async (re: RegExp) => {
  const open = named("aside .tz-qchats button", re) ?? row(re); if (open) { if (open.getAttribute("aria-current") == null) await press(open); return; }
  if (all()) await press(all()); const r = await until(() => row(re) ?? named(`${CHATS} .tz-edges [data-nav]`, re), 1500); if (r) await press(r); else if ($(CHATS)) esc();
};
const home = async () => { for (let i = 0; i < 4 && (over() || back2()); i++) { esc(); await later(90); } if (back2() || !/^The retry test/.test($("main > header h1")?.textContent ?? "")) await to(/^The retry test/); await until(() => named("button", /^Review$/)); };
const WAYS: Record<string, () => Promise<unknown>> = {
  talk: async () => { await home(); if (side()) await press(named("[data-side] button", /^Close the side chat/)); await press(named("button", /^Close$/)); if (!panel()) await press(named("button", /^Open the work panel/)); },
  side: async () => { await home(); if (!side()) { tour = true; await press(named("button", /^Side chat/)); } },
  review: async () => { await home(); if (side()) await press(named("[data-side] button", /^Close the side chat/)); await press([...document.querySelectorAll<HTMLElement>("main button")].find((e) => e.textContent === "Review" && e.offsetParent) ?? named("button", /^Review$/)); }, automations: async () => { for (let i = 0; i < 3 && over(); i++) { esc(); await later(90); } await press(named("aside button, aside a", /^Automations/)); },
  models: async () => { await WAYS.talk(); await press(named("button", /^Model and effort/)); }, usage: async () => { for (let i = 0; i < 3 && over(); i++) { esc(); await later(90); } dispatchEvent(new Event("tazuna-usage")); },
};
const where = () => ($("[role=dialog][aria-label=Usage]:not(.tz-out)") ? "usage" : $("[role=dialog][aria-label='Model and effort']:not(.tz-out)") ? "models" : named("aside [aria-current]", /^Automations/) ? "automations" : back2() ? "review" : side() ? "side" : "talk");
for (const e of ["click", "keyup"]) addEventListener(e, (x) => { if (x.isTrusted || (x as MouseEvent).detail === 0) setTimeout(() => { if (!going) here.tazuna.moved?.(where()); }, 260); }, true);
let line: Promise<unknown> = Promise.resolve(), last = 0, going = 0;
here.tazuna = {
  /** Only the last one asked for is gone to. */
  go: (way: string) => { const me = ++last; going++; return (line = line.then(() => (me === last ? WAYS[way]() : null)).catch(() => {}).then(() => later(300)).then(() => { going--; })); },
  look: (look: string) => { localStorage.setItem("tazuna.theme", look); document.documentElement.classList.toggle("dark", look === "dark"); dispatchEvent(new Event("tz-looks")); }, moved: null,
  /** The window is up: one conversation waits for an answer, the recorded one is open. */
  ready: (async () => { await until(() => row(/^Bump/) ?? all(), 9000); await to(/^Bump/); await until(() => named("button", /^Allow/)); await WAYS.talk(); await later(500); })(),
};
