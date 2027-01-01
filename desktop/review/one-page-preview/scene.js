// The clickable preview of one page for all models (2026-12-31): Settings, Models by job with the subagents in it, and a model that looks at
// pictures for one that cannot. Made-up conversations in the real window, after review/mock.js; no model is asked. window.play(name): settings, looks, nobody.
(() => { const T = window.__TAURI_INTERNALS__, inv = T.invoke.bind(T), emit = T.emit.bind(T), P = "/Users/x/lampshop", now = () => Date.now(), secs = Math.floor(Date.now() / 1000), OPUS = "claude-opus-5-6", FLASH = "deepseek-v4.1-flash", MORTERA = "https://mortera.cloud/v1";
  localStorage.setItem("tazuna.projects", JSON.stringify([P]));
  const u = (i, c, o) => ({ input: i, cache_write: 0, cache_read: c, output: o }), wait = (ms) => new Promise((r) => setTimeout(r, ms));
  const base = { type: "view", from: 0, model: FLASH, effort: "high", cwd: P, profile: "repo", mode: "auto", cost: 0.004, usage: u(9200, 61000, 1900), turns: 2, context: 24000, context_window: 1000000, changes: [], edit_points: [], blocks: [], activity: "Ready", session_id: null, limits: [21, 34], limits_reset: secs + 9000, balance: 12.4, calls: [], tasks: [], subagents: [] };
  // ── the jobs, their models at the prices their lists had on 2026-12-31 ──
  const mod = (id, name, via, price, unit, o = {}) => ({ id, name, via, price, unit, ...o }), pic = "a picture", sec = "a second", tr = "a track", let_ = "for 1,000 letters", hr = "an hour";
  const later = (id) => (/:batch$/.test(id) ? { off: "It answers hours later, too late for a chat" } : {});
  const sees = [mod("claude:haiku", "Haiku 5.5", "Claude", null, "", { about: "Your plan" }), ...window.__SEES__.map(([id, name, via, price]) => mod(id, name.replace(/^GPT 6/, "GPT-6"), via, price, pic, { ...later(id), ...(id === "mortera:gpt-6.3-astra" && { best: true }) }))];
  const J = { ask_from: 0.1, kept: { files: 23, bytes: 31400000, dir: "/Users/x/.local/share/tazuna/made" }, list: [
    { id: "see", pick: "mortera:gpt-6.3-astra", models: sees },
    { id: "hear", pick: null, models: [mod("astrah", "GPT-6.3 Astra", "SubRouter", 0.0002, "a recording", { best: true })] },
    { id: "write", pick: null, models: [mod("cohere", "Cohere Transcribe 2", "OpenRouter", 0.09, hr, { best: true })] },
    { id: "watch", pick: "on", models: [] },
    { id: "picture", pick: "muse", models: [mod("muse", "Muse Image 2", "SubRouter", 0.0059, pic, { best: true }), mod("nano", "Gemini Nano Banana 2.1", "SubRouter", 0.0072, pic)] },
    { id: "video", pick: null, models: [mod("musev", "Muse Video 2", "OpenRouter", 0.08, sec, { best: true })] },
    { id: "music", pick: null, models: [mod("lyria", "Lyria 3 Clip", "OpenRouter", 0.04, tr, { best: true })] },
    { id: "voice", pick: "inworld", models: [mod("inworld", "Inworld TTS 2 Flash", "OpenRouter", 0.015, let_, { best: true })] },
    { id: "near", pick: null, models: [mod("qwen", "Qwen3 Embedding 4B", "SubRouter", 0.0016, "for 1,000 messages", { best: true })] },
    { id: "decide", pick: null, models: [mod("jev", "Jev", "SubRouter", 0.0001, "an answer", { best: true }), mod("haiku", "Haiku 5.5", "Claude", null, "", { about: "Your plan" })] } ] };
  // (the rest of each list as the other preview has it: review/jobs-preview/models.js)
  for (const j of J.list) { const same = (n, v) => `${n.replace(/\.0$/, "")}|${v}`, had = new Set(j.models.map((m) => same(m.name, m.via))), unit = j.models[0]?.unit ?? ""; if (j.id !== "see") for (const [id, name, via, price, about, more] of window.__MODELS__[j.id] ?? []) if (!had.has(same(name, via))) j.models.push(mod(id, name, via, price, unit, { ...(about && { about }), ...more })); }
  const job = (id) => J.list.find((j) => j.id === id);
  // ── the subagents: core team.rs in small ──
  const model = (m, name, effort, via, url) => ({ model: m, name, effort, via, url: url ?? null, key_env: url ? "MORTERA_API_KEY" : null }), same = (effort = "") => ({ model: "same", effort }), off = () => ({ model: "off", effort: "" });
  const role = (id, title, does, best, pick) => ({ id, title, does, own: false, suggested: !pick, best, ...(pick ?? best) });
  // (one of the user's own is there already, to show when it runs; WHEN: by role, the same for every lead)
  const WHEN = { reviewer: "helps", tester: "end" }, TESTER = () => ({ id: "tester", title: "Tester", does: "Uses the app as a customer would and says what breaks.", own: true, suggested: true, best: same(), ...same("low") });
  const DOES = { reader: "Finds the lines that matter, so the lead does not read whole files.", worker: "Does a whole piece of work with a fresh memory. The lead checks its changes.", reviewer: "Reads the finished changes with fresh eyes." };
  const team = { auto: false, most: 3, claude: [role("reader", "Reader", DOES.reader, model("claude-haiku-5-5", "Haiku 5.5", "medium", "Claude")), role("worker", "Worker", DOES.worker, same("low")), role("reviewer", "Reviewer", DOES.reviewer, off()), TESTER()],
    other: [role("reader", "Reader", DOES.reader, same()), role("worker", "Worker", DOES.worker, same()), role("reviewer", "Reviewer", DOES.reviewer, off()), TESTER()] };
  const setTeam = (c) => { if ("auto" in c) team.auto = c.auto; else if ("most" in c) team.most = c.most; else if ("when" in c) WHEN[c.role] = c.when;
    else if (c.add) { const id = c.add.name.toLowerCase().replace(/[^a-z0-9]+/g, "-"); WHEN[id] = c.add.when; for (const l of ["claude", "other"]) team[l] = [...team[l], { id, title: c.add.name, does: c.add.does, own: true, suggested: true, best: same(), ...same() }]; }
    else if (c.remove) for (const l of ["claude", "other"]) team[l] = team[l].filter((r) => r.id !== c.remove);
    else if (c.role) team[c.lead] = team[c.lead].map((r) => (r.id !== c.role ? r : r.own ? { ...r, url: undefined, key_env: undefined, name: undefined, via: undefined, ...(c.pick ?? r.best) } : role(r.id, r.title, r.does, r.best, c.pick))); };
  const teamSaid = () => { const t = JSON.parse(JSON.stringify(team)); for (const r of [...t.claude, ...t.other]) if (WHEN[r.id]) r.when = WHEN[r.id]; return t; };
  // ── what the window is told ──
  let tid = null, last = null, on = null; const copy = (x) => JSON.parse(JSON.stringify(x));
  const said = () => { if (tid) emit("tazuna-view", { tid, msg: { type: "settings", ...(last ?? { providers: [] }), jobs: copy(J), team: teamSaid() } }); };
  const row = (o) => ({ efforts: ["low", "medium", "high"], effort: "high", bench: "", why_not: null, current: false, url: MORTERA, key_env: "MORTERA_API_KEY", provider: "Mortera", place: "Mortera", ...o });
  const OWN = [row({ model: FLASH, label: "DeepSeek V4.1 Flash", price: "0.03 / 0.06", sees: false }), row({ model: "gpt-6.3-astra", label: "GPT-6.3 Astra", price: "0.30 / 1.51", efforts: ["low", "medium", "high", "xhigh"] }), row({ model: "mortera-cloud", label: "Mortera Cloud", price: "0 / 0", efforts: [] })];
  // ── the conversations ──
  const tool = (id, name, input, s, o = {}) => ({ kind: "tool", id, name, input, result: "ok", error: false, secs: s, running: false, ...o }), text = (t) => ({ kind: "text", text: t, live: false }), PHONE = "/Users/x/Downloads/checkout-phone.png", AFTER = `${P}/out/checkout-320.png`, PIC = { [PHONE]: "media/before.png", [AFTER]: "media/after.png" };
  const BEFORE = `Seen by GPT-6.3 Astra through Mortera, $0.0009. It can miss a detail.\n\nA checkout page in a narrow phone window, titled "Your order". Three rows: Desk lamp €48.00, Shipping €4.90, Total €52.90.\n\nThe green button below them is wider than the screen. Its right edge is cut off, and its label "Pay €52.90" sits right of the middle, with the last digits lost. The rows above fit; only the button runs over.\n\nUnder it is a line of small grey text, "You can cancel within 14 days", complete.`;
  const FIXED = `Seen by GPT-6.3 Astra through Mortera, $0.0007. It can miss a detail.\n\nYes. The button now has the same margin left and right as the rows above it, and "Pay €52.90" is complete and centred. Nothing on the page runs over the edge.`;
  const TITLE = { "s-look": "The pay button looks wrong on my phone", "s-box": "Tidy up the checkout page" }, S = {}, run = {};
  const draw = (id) => { const s = S[id]; if (s && on === id && tid) T.view(tid, { ...base, session_id: id, blocks: s.blocks, activity: s.busy ? "Tool" : "Done", changes: s.changes ?? [] }); };
  const START = {
    "s-look": async (s, go) => { const step = async (b, ms) => { s.blocks.push({ ...b, running: true, result: null }); go(); await wait(ms); s.blocks[s.blocks.length - 1] = b; go(); };
      s.blocks = [{ kind: "prompt", text: `The pay button looks wrong on my phone. Can you fix it? "${PHONE}"` }]; s.busy = true; go(); await wait(500);
      await step(tool("v1", "see", { path: PHONE }, 2.1, { result: BEFORE }), 2100); await step(tool("r1", "Read", { file_path: `${P}/shop/checkout.css` }, 0.1), 350);
      await step(tool("e1", "Edit", { file_path: `${P}/shop/checkout.css`, old_string: ".pay { width: 500px; }", new_string: ".pay { width: 100%; box-sizing: border-box; }" }, 0.2), 500);
      await step(tool("b1", "Bash", { command: "npm run shot -- checkout --width 320" }, 1.4, { result: "out/checkout-320.png" }), 1200);
      await step(tool("v2", "see", { path: AFTER, question: "Is the whole pay button inside the screen now, with its label complete?" }, 1.6, { result: FIXED }), 1600);
      s.blocks.push(text("The button had a fixed width of 500 px, wider than your phone's screen. It now takes the width of the rows above it, on every screen.\n\nI took a picture of the page at 320 px to be sure: the whole button is there and “Pay €52.90” is centred."), { kind: "done", ok: true, secs: 14, turns: 6, cost: 0.0041, usage: u(9200, 61000, 1900), stopped: false, run_cost: 0.0041, run_usage: u(9200, 61000, 1900), model: FLASH, plan: false, provider: "Mortera", price_m: null, helped: [["Mortera", 0.0016, false]], ended_at: now() });
      s.changes = [{ turn: 0, at_block: s.blocks.length - 1, undone: false, can_undo: true, files: [{ path: "shop/checkout.css", added: 1, removed: 1, status: "M" }] }]; s.busy = false; go(); },
    "s-box": async (s, go) => { s.blocks = [{ kind: "prompt", text: "Tidy up the checkout page: one style for all buttons." }, tool("r1", "Read", { file_path: `${P}/shop/checkout.css` }, 0.1), text("All five buttons now use the same class. The page looks as before; the style is in one place."), { kind: "done", ok: true, secs: 21, turns: 4, cost: 0.003, usage: u(9200, 61000, 1900), stopped: false, run_cost: 0.003, run_usage: u(9200, 61000, 1900), model: FLASH, plan: false, provider: "Mortera", ended_at: now() }]; go(); },
  };
  const open = (id, again) => { on = id; if (!S[id] || again) { const mine = run[id] = (run[id] ?? 0) + 1, s = S[id] = { blocks: [] }; void START[id](s, () => { if (run[id] === mine) draw(id); }); } else draw(id); };
  const url = async (path) => { const b = await (await fetch(`/${path}`)).blob(); return new Promise((r) => { const f = new FileReader(); f.onload = () => r(f.result); f.readAsDataURL(b); }); };
  T.invoke = async (cmd, args) => { const m = cmd === "op" ? args.msg : null; if (args?.tid) tid = args.tid;
    if (cmd === "image_data" && PIC[args.path]) return url(PIC[args.path]);
    if (cmd === "pick_files") return [PHONE];
    if (cmd === "send" && on) { S[on].blocks.push({ kind: "prompt", text: args.text }, text("This is the preview, so nobody answers here."), { kind: "done", ok: true, secs: 1, turns: 1, cost: 0, usage: u(0, 0, 0), stopped: false }); draw(on); return null; }
    if (m?.op === "resume" && START[m.id]) { setTimeout(() => { open(m.id); void inv("op", { tid, msg: { op: "models" } }); }, 10); return null; } if (m?.op === "resume") on = null;
    if (m?.op === "jobs") { if (m.job) job(m.job).pick = m.pick; else if (m.clear) J.kept = { ...J.kept, files: 0, bytes: 0 }; else if ("ask_from" in m) J.ask_from = m.ask_from; said(); return null; }
    if (m?.op === "team") { setTeam(m); said(); return null; }
    return inv(cmd, args); };
  T.emit = (event, payload) => { const m = payload?.msg; if (m?.type === "settings") { m.jobs = copy(J); m.team = teamSaid(); m.ears = null; const { type, ...rest } = m; last = rest; }
    if (m?.type === "models") m.choices = [...m.choices.filter((c) => c.model !== FLASH || c.url !== MORTERA).map((c) => ({ ...c, current: false, ...(c.model === "claude-opus-5-5" && { model: OPUS, label: "Opus 5.6" }), ...(c.model === "claude-sonnet-5-5" && { model: "claude-sonnet-5-6", label: "Sonnet 5.6" }) })), ...OWN.map((c) => ({ ...c, current: c.model === FLASH }))];
    if (m?.type === "sessions") { m.dirs = [{ dir: P, list: Object.entries(TITLE).map(([id, first], i) => ({ id, first, last_at: secs - 60 * (i * 7 + 1), messages: 2, model: FLASH })) }]; m.pinned = []; }
    return emit(event, payload); };
  // ── what the page around it asks for ──
  const q = (s) => document.querySelector(s), until = async (f, ms = 6000) => { for (const t = now(); now() - t < ms; await wait(60)) { const r = f(); if (r) return r; } return null; };
  const shut = async () => { for (let i = 0; i < 4 && q("[role=dialog]:not(.tz-out), .tz-pop:not(.tz-out)"); i++) { (document.activeElement ?? document.body).dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true })); [...document.querySelectorAll("[role=dialog] [aria-label=Close]")].pop()?.click(); await wait(160); } };
  const inList = (words) => [...document.querySelectorAll("aside button, nav button, aside [role=button]")].find((b) => b.innerText?.trim().startsWith(words)); let turn = 0;
  window.play = async (name) => { const mine = ++turn; await until(() => inList("The pay button")); await shut(); if (mine !== turn) return;
    const id = name === "looks" ? "s-look" : "s-box"; if (name !== "settings") job("see").pick = name === "looks" ? "mortera:gpt-6.3-astra" : null;
    if (on === id && S[id]) open(id, true); else { delete S[id]; inList(TITLE[id])?.click(); } await wait(200); said(); if (mine !== turn) return;
    if (name === "settings") { localStorage.setItem("tazuna.settings.tab", "Models by job"); await wait(250); inList("Settings")?.click(); }
    if (name === "looks") { await until(() => S[id] && !S[id].busy, 12000); await wait(900); if (mine !== turn) return; const fold = await until(() => [...document.querySelectorAll("button[aria-expanded=false]")].find((b) => /^Worked/.test(b.innerText.trim())), 2000); fold?.click(); const step = await until(() => [...document.querySelectorAll("button[aria-expanded=false]")].find((b) => /^Looked at/.test(b.innerText.trim())), 1500); if (mine === turn) step?.click(); }
    if (name === "nobody") { await wait(400); if (!q("[aria-label='Remove checkout-phone.png']")) (await until(() => q("button[title^='Attach files']")))?.click(); } };
})();
