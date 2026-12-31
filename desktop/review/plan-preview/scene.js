// The preview's conversation ("Rate limits per API key", /build on Claude Opus 5.6, its workers on DeepSeek V4.1 Flash): it plans,
// two readers look things up, it builds the base, two workers go side by side, the lead checks. window.__PLAN__.moment(name): "plan", "readers", "workers", "checking", "done".
(() => { const T = window.__TAURI_INTERNALS__; if (!T?.cbs) return; const inv = T.invoke.bind(T), emit = T.emit.bind(T);
  const P = "/Users/x/api-gateway", t0 = Date.now(), MODEL = "claude-opus-5-6", WORKER = "deepseek-v4.1-flash", u = (i, c, o) => ({ input: i, cache_write: 0, cache_read: c, output: o });
  const tool = (id, name, input, secs, o = {}) => ({ kind: "tool", id, name, input, result: "ok", error: false, secs, running: false, ...o });
  const agent = (id, d, type, o = {}) => tool(id, type === "worker" ? "mcp__tazuna_window__helper" : "Agent", { description: d, subagent_type: type, role: type, prompt: "…" }, 30, { result: "…", ...o });
  const S = {
    count: { title: "Find where requests are counted", type: "reader", calls: ["c-count"], prompt: "Find every place that counts requests today: middleware, metrics, the usage table. Give the file, the lines and what each counts. Change nothing.",
      steps: [[1, "Grep", "Searching for requests in src"], [3, "Read", "Reading src/middleware/usage.ts"], [6, "Read", "Reading src/metrics/requests.ts"], [9, "Grep", "Searching for usage.record in src"], [12, "Read", "Reading src/db/usage.ts"]],
      result: "Requests are counted once, in `src/middleware/usage.ts:31`, after the key is checked. `metrics/requests.ts` reads the same number; nothing else counts." },
    errors: { title: "See how errors are answered", type: "reader", calls: ["c-errors"], prompt: "How does this service answer an error today: the shape of the body, the headers, and where that is built? Change nothing.",
      steps: [[1, "Grep", "Searching for problem( in src"], [4, "Read", "Reading src/http/problem.ts"], [7, "Read", "Reading tests/problem.test.ts"]],
      result: "Every error goes through `problem()` in `src/http/problem.ts`: a JSON body with `type`, `title`, `status`. It takes extra headers as its third argument." },
    tests: { title: "Cover the limits with tests", type: "worker", calls: ["c-tests"], prompt: "Write tests/limits.test.ts for src/middleware/limit.ts: under the limit, at it, over it, refilled after a pause, two keys apart, a key without a limit. Use the fake clock in tests/clock.ts. Change nothing outside tests/. Run them with `npm test -- limits` and report what they show.",
      steps: [[2, "Read", "Reading src/middleware/limit.ts"], [5, "Read", "Reading tests/clock.ts"], [9, "Read", "Reading tests/usage.test.ts"], [24, "Write", "Writing tests/limits.test.ts"], [31, "Bash", "Running npm test -- limits"], [44, "Edit", "Editing tests/limits.test.ts"], [52, "Bash", "Running npm test -- limits"]],
      result: "Six tests in `tests/limits.test.ts`, all pass.\n\nOne of them failed first: a key without a limit was given the default. I left the code alone and wrote the test for what the middleware does today; say if a key without a limit should be unlimited." },
    docs: { title: "Describe the limits in the API docs", type: "worker", calls: ["c-docs"], prompt: "Add a section on rate limits to docs/api.md: the default, how to raise it for a key, the 429 answer with Retry-After and an example. Match the tone of the page. Change nothing else.",
      steps: [[2, "Read", "Reading docs/api.md"], [6, "Read", "Reading src/middleware/limit.ts"], [17, "Edit", "Editing docs/api.md"], [22, "Bash", "Running npm run docs:check"]],
      result: "`docs/api.md` has a section \"Rate limits\" with the default, the 429 answer and an example. `docs:check` passes." },
  };
  // [status, seconds so far, steps so far, tokens, block, ended block, its calls' in, cached, out, cost]
  const AT = {
    plan: {}, readers: { count: ["running", 9, 4, 8200, 4, null, 19000, 14000, 380, 0.0009], errors: ["running", 6, 3, 6100, 5, null, 12000, 8000, 260, 0.0006] },
    workers: { count: ["done", 15, 5, 9400, 4, 6, 31000, 24000, 700, 0.0013], errors: ["done", 10, 3, 6900, 5, 6, 17000, 12000, 420, 0.0008], tests: ["running", 33, 5, 17800, 9, null, 74000, 61000, 2900, 0.0044], docs: ["running", 18, 3, 11200, 10, null, 38000, 29000, 1200, 0.0024] },
    checking: { count: ["done", 15, 5, 9400, 4, 6, 31000, 24000, 700, 0.0013], errors: ["done", 10, 3, 6900, 5, 6, 17000, 12000, 420, 0.0008], tests: ["done", 58, 7, 24600, 9, 11, 131000, 112000, 4100, 0.0068], docs: ["done", 26, 4, 12900, 10, 11, 55000, 44000, 1600, 0.0031] },
  };
  AT.done = AT.checking;
  const plan = {
    plan: ["doing", "todo", "todo", "todo", "todo", "todo"], readers: ["doing", "todo", "todo", "todo", "todo", "todo"],
    workers: ["done", "done", "done", "doing", "doing", "todo"], checking: ["done", "done", "done", "done", "done", "doing"], done: ["done", "done", "done", "done", "done", "done"] };
  const STEPS = [["Find where requests are counted and how errors are answered", null, 16], ["Add a limit per API key, refilled every second", null, 41], ["Answer 429 with Retry-After when a key is over it", null, 12],
    ["Cover it with tests", "tests", 58], ["Describe the limits in docs/api.md", "docs", 26], ["Read both changes and run the whole suite", null, 23]];
  const items = (m) => STEPS.map(([text, by, secs], i) => { const status = plan[m][i]; return { text, status, by: by && AT[m][by] ? by : null, secs: status === "done" ? secs : null }; });
  const sub = (id, m) => { const s = S[id], [status, secs, n, tokens, block, ended, i, c, o, cost] = AT[m][id], run = status === "running";
    const ended_at = run ? null : began[m] - 4000, started_at = (ended_at ?? began[m]) - secs * 1000;
    const more = run ? Math.min(s.steps.length, s.steps.filter(([at]) => at <= (Date.now() - started_at) / 1000).length || n) : n;
    return { id, calls: s.calls, title: s.title, type: s.type, background: false, status, by_you: false, stopping: false, started_at, ended_at, secs: run ? null : secs, block, ended_block: ended, steps: s.steps.slice(0, Math.max(n, more)),
      tokens, tools: Math.max(n, more), prompt: s.prompt, result: run ? "" : s.result, model: s.type === "worker" ? WORKER : "claude-haiku-5-5", usage: { calls: n + 1, in: i, cached: c, out: o, cost } }; };
  const light = ({ steps, prompt, result, ...x }) => ({ ...x, step: steps[steps.length - 1] ?? null, steps_n: steps.length, first: result.split("\n").find((l) => l.trim()) ?? "" });
  const ask = { kind: "prompt", text: "/build Give every API key a rate limit, 100 requests a minute by default. Over it, answer 429 with Retry-After. With tests, and describe it in the API docs." };
  const went = (m, i) => ["plan", "readers", "workers", "checking", "done"].indexOf(m) >= i;
  const view = (m) => {
    const b = [ask, tool("r1", "Read", { file_path: `${P}/src/server.ts` }, 0.1), tool("p1", "mcp__tazuna_window__plan", { description: "6 steps" }, 0.1), { kind: "text", text: "I'll look at how requests are counted and how errors are answered first, side by side.", live: m === "plan" }];
    if (went(m, 1)) b.push(...["count", "errors"].map((id) => agent(S[id].calls[0], S[id].title, "reader", m === "readers" ? { running: true, result: null, secs: 8 } : {})));
    if (went(m, 2)) b.push(tool("w1", "Write", { file_path: `${P}/src/middleware/limit.ts`, content: "export function limit() {}" }, 0.8), tool("e1", "Edit", { file_path: `${P}/src/server.ts`, old_string: "app.use(usage)", new_string: "app.use(usage)\napp.use(limit)" }, 0.4),
      { kind: "text", text: "The limit is in. Tests and docs touch different files, so two workers do them at the same time.", live: false }, ...["tests", "docs"].map((id) => agent(S[id].calls[0], S[id].title, "worker", m === "workers" ? { running: true, result: null, secs: 18 } : {})));
    if (went(m, 3)) b.push(tool("d1", "Bash", { command: "git diff tests docs" }, 0.1), tool("e2", "Edit", { file_path: `${P}/src/middleware/limit.ts`, old_string: "?? DEFAULT", new_string: "?? Infinity" }, 0.3), tool("s1", "Bash", { command: "npm test" }, 21.4, m === "checking" ? { running: true, result: null } : { result: "148 passed" }));
    if (m === "done") b.push({ kind: "text", text: "Every API key now has a limit of 100 requests a minute. Over it the service answers 429 with `Retry-After`, in the same error format as before.\n\nWhile testing, a worker found that a key without a limit was given the default one. You hadn't said which you want, so such a key is now unlimited; it is one line in `limit.ts` if you'd rather have the default.\n\nAll 148 tests pass, six of them new, and `docs/api.md` describes the limits.", live: false },
      { kind: "done", ok: true, secs: 176, turns: 14, cost: 0.7369, usage: u(61000, 402000, 11800), stopped: false, run_cost: 0.7369, run_usage: u(61000, 402000, 11800), model: MODEL, plan: true, provider: null, price_m: null, helped: [["Mortera", 0.0099, false]] });
    return { type: "view", from: 0, model: MODEL, effort: "xhigh", cwd: P, profile: "repo", mode: "auto", session_id: "plan1", activity: m === "done" ? "Done" : m === "plan" ? "Writing" : "Tool", cost: m === "done" ? 0.7369 : 0.31, usage: u(61000, 402000, 11800), turns: 14, context: 38400, context_window: 1_000_000,
      limits: [24, 31], balance: null, edit_points: [], calls: [], tasks: [], blocks: b, plan: items(m), subagents: Object.keys(AT[m]).map((id) => light(sub(id, m))),
      changes: m === "done" ? [{ turn: 0, at_block: b.length - 1, undone: false, can_undo: true, files: [{ path: "src/middleware/limit.ts", added: 46, removed: 0, status: "A" }, { path: "src/server.ts", added: 2, removed: 0, status: "M" }, { path: "tests/limits.test.ts", added: 71, removed: 0, status: "A" }, { path: "docs/api.md", added: 24, removed: 0, status: "M" }] }] : [] };
  };
  let tid = null, at = "readers", began = { plan: t0, readers: t0, workers: t0, checking: t0, done: t0 };
  const show = (m) => { if (m !== at) began[m] = Date.now(); at = m; if (tid) T.view(tid, view(m)); };
  setInterval(() => { if (tid && (at === "readers" || at === "workers")) T.view(tid, view(at)); }, 2500);
  const open = () => { const row = [...document.querySelectorAll("aside button, nav button, button")].find((b) => b.innerText.trim().includes("Give every API key a rate limit")); row?.click(); return !!row; };
  window.__PLAN__ = { moment: show, open, at: () => at,
    settings: (on) => { localStorage.setItem("tazuna.settings.tab", "Subagents"); window.dispatchEvent(new KeyboardEvent("keydown", { key: on ? "," : "Escape", ctrlKey: on, bubbles: true })); } };
  // Settings, Subagents: core team.rs in small
  const model = (m, name, effort, via, url) => ({ model: m, name, effort, via, url: url ?? null, key_env: url ? "MORTERA_API_KEY" : null }), same = (effort = "") => ({ model: "same", effort }), off = () => ({ model: "off", effort: "" });
  const role = (id, title, does, best, pick) => ({ id, title, does, own: false, suggested: !pick, best, ...(pick ?? best) });
  const DOES = { reader: "Finds the lines that matter, so the lead does not read whole files.", worker: "Does a whole piece of work with a fresh memory. The lead checks its changes.", reviewer: "Reads the finished changes with fresh eyes." };
  const team = { auto: false, most: 3,
    claude: [role("reader", "Reader", DOES.reader, model("claude-haiku-5-5", "Haiku 5.5", "medium", "Claude")), role("worker", "Worker", DOES.worker, same("low"), model(WORKER, "DeepSeek V4.1 Flash", "high", "Mortera", "https://mortera.cloud/v1")), role("reviewer", "Reviewer", DOES.reviewer, off())],
    other: [role("reader", "Reader", DOES.reader, same()), role("worker", "Worker", DOES.worker, same()), role("reviewer", "Reviewer", DOES.reviewer, off())] };
  const setTeam = (c) => {
    if ("auto" in c) team.auto = c.auto; else if ("most" in c) team.most = c.most;
    else if (c.add) { const id = c.add.name.toLowerCase().replace(/[^a-z0-9]+/g, "-"); for (const l of ["claude", "other"]) team[l] = [...team[l], { id, title: c.add.name, does: c.add.does, own: true, suggested: true, best: same(), ...same() }]; }
    else if (c.remove) for (const l of ["claude", "other"]) team[l] = team[l].filter((r) => r.id !== c.remove);
    else if (c.role) team[c.lead] = team[c.lead].map((r) => (r.id !== c.role ? r : role(r.id, r.title, r.does, r.best, c.pick)));
  };
  T.invoke = async (cmd, args) => {
    const op = cmd === "op" ? args.msg.op : "";
    if (op === "resume" && args.msg.id === "plan1") { tid = args.tid; setTimeout(() => show(at), 10);
      void inv("op", { tid, msg: { op: "model", model: MODEL, url: null, key_env: null } }); return null; }
    if (op === "team") { setTeam(args.msg); return null; }
    if (op === "sub" && args.tid === tid && AT[at][args.msg.id]) { const full = sub(args.msg.id, at), from = Math.min(args.msg.from ?? 0, full.steps.length);
      setTimeout(() => emit("tazuna-view", { tid, msg: { type: "sub", id: full.id, sub: { ...full, steps: full.steps.slice(from), steps_from: from } } }), 15); return null; }
    return inv(cmd, args);
  };
  T.emit = (event, payload) => { if (payload?.msg?.type === "settings") payload.msg.team = JSON.parse(JSON.stringify(team));
    const own = payload?.msg?.type === "models" && payload.msg.choices; if (own && !own.some((c) => c.model === WORKER && c.url === "https://mortera.cloud/v1")) own.push({ efforts: ["low", "medium", "high"], effort: "high", bench: "", why_not: null, current: false, model: WORKER, label: "DeepSeek V4.1 Flash", place: "Mortera", provider: "Mortera", price: "0.03 / 0.0012 / 0.06", url: "https://mortera.cloud/v1", key_env: "MORTERA_API_KEY" });
    const m = payload?.msg, proj = m?.type === "sessions" && m.dirs.find((d) => d.dir === P);
    if (proj && !proj.list.some((e) => e.id === "plan1")) proj.list.unshift({ id: "plan1", first: "/build Give every API key a rate limit", last_at: Math.floor(t0 / 1000), messages: 2, model: MODEL });
    return emit(event, payload); };
})();
