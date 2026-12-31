// The preview's three conversations: two of Claude's on the plan ("Move the billing jobs", on screen; "Fix the flaky retry
// test"), one on DeepSeek ("Bump the TLS library"). window.__PAUSE__.moment(name, window): "works" (97% used), "paused" (99%,
// a step of each of Claude's waits), "message" (99%, nothing at work, a message sent), "after" (the reset), "settings". Its
// buttons do what the core does: Go on now, Stop, a message sent.
(() => { const T = window.__TAURI_INTERNALS__; if (!T?.cbs) return; const inv = T.invoke.bind(T), emit = T.emit.bind(T);
  const P = "/Users/x/api-gateway", OPUS = "claude-opus-5-6", FLASH = "deepseek-v4.1-flash", MIN = 60_000;
  const u = (i, c, o) => ({ input: i, cache_write: 0, cache_read: c, output: o });
  const tool = (id, name, input, secs, result = "ok") => ({ kind: "tool", id, name, input, result, error: false, secs, running: false });
  const open_ = (t) => ({ ...t, result: null, running: true });
  const done = (secs, model = OPUS, more = {}) => ({ kind: "done", ok: true, secs, turns: 6, cost: 0.31, usage: u(9_400, 412_000, 5_200), stopped: false, model, plan: model === OPUS, ...more });
  const JOBS = [{ kind: "prompt", text: "Move the billing jobs from cron to the new queue, one after the other. Run the tests after each." },
    tool("a1", "Read", { file_path: `${P}/src/jobs/invoices.ts` }, 0.1), tool("a2", "Edit", { file_path: `${P}/src/jobs/invoices.ts`, old_string: "cron.daily(", new_string: "queue.every(\"day\", " }, 0.2),
    tool("a3", "Bash", { command: "npm test -- invoices" }, 7.1, "14 passed"), tool("a4", "Edit", { file_path: `${P}/src/jobs/reminders.ts`, old_string: "cron.hourly(", new_string: "queue.every(\"hour\", " }, 0.2)];
  const NEXT = tool("a5", "Bash", { command: "npm test -- reminders" }, 5.8, "9 passed");
  const ANSWER = { kind: "text", text: "Invoices and reminders run on the queue now, each with its tests passing. The cron entries are gone.", live: false };
  const TLS = [{ kind: "prompt", text: "Bump the TLS library to the latest minor" }, tool("c1", "Bash", { command: "npm outdated" }, 1.2), tool("c2", "Bash", { command: "npm install tls-lib@2.4" }, 4.9)];
  const RETRY = [{ kind: "prompt", text: "The retry test fails on CI but passes locally. Find out why and fix it." }, tool("b1", "Read", { file_path: `${P}/tests/retry.test.ts` }, 0.1)];
  const IDS = ["pause1", "p1", "p2"], tids = {}, began = Date.now();
  let at = "works", win = "5-hour window", own = null, sent = [];
  const until = () => { const d = new Date(Date.now() + (win === "week" ? 41 * 60 : 134) * MIN); d.setMinutes(win === "week" ? 0 : 50, 0, 0); if (win === "week") d.setHours(3); return Math.floor(d / 1000); };
  const base = (id, model) => ({ type: "view", from: 0, model, effort: "high", cwd: P, profile: "repo", mode: "auto", session_id: id, cost: 1.92, usage: u(61_000, 3_900_000, 31_000), turns: 21, context: 142_000, context_window: 1_000_000,
    compact: true, balance: null, edit_points: [], calls: [], tasks: [], subagents: [], changes: [], cache: null, paused: null, waiting: null, quiet_since: null, blocks: [] });
  const plan = () => ({ limits: at === "after" ? [2, win === "week" ? 0 : 83] : at === "works" || at === "settings" ? [97, 82] : win === "week" ? [41, 99] : [99, 83], limits_reset: at === "after" ? Math.floor(Date.now() / 1000) + 290 * 60 : win === "week" ? Math.floor(Date.now() / 1000) + 134 * 60 : until(), limits_at: Math.floor(Date.now() / 1000) });
  const queue = () => sent.map((text) => ({ kind: "prompt", text, queued: true }));
  function view(id) {
    const pause = { window: win, until: until(), at: "" }, full = at === "paused" || at === "message";
    if (id === "p2") return { ...base(id, FLASH), ...plan(), cost: 0.04, activity: "Tool", blocks: [...TLS, open_(tool("c3", "Bash", { command: "npm test" }, 12))] };
    if (id === "p1") return { ...base(id, OPUS), ...plan(), ...(at === "after" ? { activity: "Done", blocks: [...RETRY, { kind: "text", text: "The test slept 100 ms, the backoff takes up to 125. It uses the fake clock now.", live: false }, done(52)] }
      : { activity: "Tool", paused: full ? pause : null, blocks: [...RETRY, open_(tool("b2", "Bash", { command: "npm test -- retry" }, 3))] }) };
    const v = { ...base(id, OPUS), ...plan() }, how = own ?? (at === "message" ? "message" : at === "paused" ? "paused" : at === "after" ? "after" : "works");
    if (how === "works") return { ...v, activity: "Tool", blocks: [...JOBS, open_(NEXT)] };
    if (how === "paused") return { ...v, activity: "Tool", paused: pause, blocks: [...JOBS, open_(NEXT), ...queue()] };
    if (how === "stopped") return { ...v, activity: "Done", blocks: [...JOBS, { ...NEXT, result: null, stopped: true }, done(31, OPUS, { ok: false, stopped: true }), ...queue()], paused: sent.length ? pause : null };
    if (how === "after") return { ...v, activity: "Done", blocks: [...JOBS, NEXT, ANSWER, done(44), ...(at === "message" ? [] : [])] };
    return { ...v, activity: "Done", paused: sent.length ? pause : null, blocks: [...JOBS, NEXT, ANSWER, done(44), ...queue()] };
  }
  const all = () => { for (const id of IDS) if (tids[id]) T.view(tids[id], view(id)); if (tids.pause1) accounts(tids.pause1); };
  // the plan's own reading, for the bar at the bottom
  const accounts = (tid) => { const p = plan(), as = (s) => { const d = new Date(s * 1000), h = d.getHours(); return `${d.toLocaleString("en-US", { month: "short" })} ${d.getDate()} at ${h % 12 || 12}:${String(d.getMinutes()).padStart(2, "0")}${h < 12 ? "am" : "pm"} (Europe/Berlin)`; };
    const week = win === "week" && at !== "after" ? until() : Math.floor(Date.now() / 1000) + 41 * 3600;
    T.emit("tazuna-view", { tid, msg: { type: "accounts", ...window.__ACCOUNTS__, plan: [{ label: "Current session", used: p.limits[0], resets: as(p.limits_reset) }, { label: "Current week (all models)", used: p.limits[1], resets: as(week) }] } }); };
  const byText = (sel, t) => [...document.querySelectorAll(sel)].find((b) => b.innerText?.trim().startsWith(t));
  const settings = (on) => {
    const shut = byText("button", "Back") ?? document.querySelector("button[aria-label^='Close settings'], button[aria-label='Close']"), row = () => document.querySelector("[role=switch][aria-label^='Pause Claude']");
    if (on) { if (!row()) document.querySelector("button[aria-label='Settings'], button[title^='Settings']")?.click() ?? byText("aside button", "Settings")?.click();
      let n = 0; const to = setInterval(() => { const r = row(); if (r) r.scrollIntoView({ block: "center" }); else byText("button, a", "General")?.click(); if (r || ++n > 20) clearInterval(to); }, 120); }
    else if (row() || document.querySelector("[role=dialog]")) { shut?.click(); if (row()) window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true })); }
  };
  let step = 0;
  // the three opened as you would, the one on screen last
  const ready = () => {
    const order = ["Bump the TLS", "Fix the flaky", "Move the billing"], id = ["p2", "p1", "pause1"];
    if (step < 3) { if (step && !tids[id[step - 1]]) return false; const row = byText("aside [data-nav], nav [data-nav]", order[step]); if (!row) return false; row.click(); step++; return false; }
    return !!tids.pause1;
  };
  const moment = (m, w) => { settings(m === "settings"); if (m !== at || w !== win || own) { own = null; sent = m === "message" ? ["And add a line on it to the changelog."] : []; } at = m; win = w ?? win; all(); };
  window.__PAUSE__ = { moment, ready };
  T.invoke = async (cmd, args) => {
    const op = cmd === "op" ? args.msg.op : cmd, mine = args?.tid && args.tid === tids.pause1;
    if (op === "models") { const c = (o) => ({ efforts: ["low", "medium", "high", "xhigh"], effort: "high", bench: "", why_not: null, key_env: null, url: null, current: false, ...o }), flash = args.tid === tids.p2;
      setTimeout(() => T.emit("tazuna-view", { tid: args.tid, msg: { type: "models", rebuild: null, choices: [c({ model: OPUS, label: "Opus 5.6", place: "Claude · subscription", provider: "Claude", price: "plan", current: !flash }), c({ model: FLASH, label: "DeepSeek V4.1 Flash", place: "DeepSeek", provider: "DeepSeek", price: "$0.15 / $0.60", url: "https://api.deepseek.com", key_env: "DEEPSEEK_API_KEY", current: flash })] } }), 10); return null; }
    if (op === "accounts") { setTimeout(() => accounts(args.tid), 50); return null; }
    if (op === "resume" && IDS.includes(args.msg.id)) { tids[args.msg.id] = args.tid; setTimeout(all, 10); return null; }
    if (mine && op === "go_on") { own = "works"; const q = sent; sent = []; if (at === "message" || q.length) { own = null; T.view(args.tid, { ...view("pause1"), activity: "Thinking", paused: null, blocks: [...JOBS, NEXT, ANSWER, done(44), ...q.map((text) => ({ kind: "prompt", text }))] }); } else all(); return null; }
    if (mine && op === "interrupt") { const q = sent; sent = []; if (at === "paused" && own !== "stopped") own = "stopped"; q.forEach((text) => T.emit("tazuna-view", { tid: args.tid, msg: { type: "send_rejected", text } })); setTimeout(all, 60); return null; }
    if (mine && op === "send" && (at === "paused" || at === "message")) { sent.push(args.text ?? args.msg.text); setTimeout(all, 30); return null; }
    return inv(cmd, args);
  };
  T.emit = (event, payload) => { const m = payload?.msg, proj = m?.type === "sessions" && m.dirs.find((d) => d.dir === P);
    if (proj && !proj.list.some((e) => e.id === "pause1")) proj.list.unshift({ id: "pause1", first: "Move the billing jobs to the queue", last_at: Math.floor(Date.now() / 1000) + 5, messages: 14, model: OPUS });
    return emit(event, payload); };
})();
