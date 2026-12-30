// The preview's conversation ("Send a daily digest", own loop, GPT-6.3 Astra through Mortera, 243k tokens in).
// window.__CACHE__.moment(name): "soon" (20 minutes after the last reply), "late" (4 h 22 min after it), "compact" (then a
// /compact), "message" (or a message instead), "model" (or another model, two minutes after). The figures of "compact" are
// the user's own of 2026-12-30.
(() => { const T = window.__TAURI_INTERNALS__; if (!T?.cbs) return; const inv = T.invoke.bind(T), emit = T.emit.bind(T);
  const P = "/Users/x/api-gateway", ASTRA = "gpt-6.3-astra", FLASH = "deepseek-v4.1-flash", MIN = 60_000, LATE = 4 * 60 * MIN + 22 * MIN;
  const PRICE = { [ASTRA]: [0.302, 0.0152, 1.511], [FLASH]: [0.0307, 0.0012, 0.0613] }, u = (i, c, o) => ({ input: i, cache_write: 0, cache_read: c, output: o });
  const tool = (id, name, input, secs, result = "ok") => ({ kind: "tool", id, name, input, result, error: false, secs, running: false });
  const cost = (m, f, c, o) => (f * PRICE[m][0] + c * PRICE[m][1] + o * PRICE[m][2]) / 1e6;
  const call = (block, fresh, cached, out, first_ms, tps, m = ASTRA, more = {}) => ({ block, fresh, cached, out, cost: cost(m, fresh, cached, out), first_ms, tps, total_ms: first_ms + (out / tps) * 1000, model: m, role: null, provider: "Mortera", ...more });
  const done = (calls, secs, m = ASTRA, more = {}) => { const s = (k) => calls.reduce((a, c) => a + c[k], 0), used = u(s("fresh"), s("cached"), s("out"));
    return { kind: "done", ok: true, secs, turns: calls.length, cost: s("cost"), usage: used, stopped: false, run_cost: s("cost"), run_usage: used, model: m, plan: false, provider: "Mortera", price_m: PRICE[m], ...more }; };
  const first = [call(1, 9_800, 228_300, 610, 2100, 96), call(3, 2_100, 238_100, 1_900, 1900, 101), call(5, 1_300, 240_200, 380, 1700, 92)];
  const head = [{ kind: "prompt", text: "The digest goes out twice when the job is restarted. Find out why and make sure it can't." },
    tool("a1", "Read", { file_path: `${P}/src/jobs/digest.ts` }, 0.1), tool("a2", "Grep", { pattern: "sentAt", path: `${P}/src` }, 0.1),
    tool("a3", "Edit", { file_path: `${P}/src/jobs/digest.ts`, old_string: "await send(user);", new_string: "if (await claim(user, day)) await send(user);" }, 0.2),
    tool("a4", "Bash", { command: "npm test -- digest" }, 6.4, "9 passed"),
    { kind: "text", text: "The job marked a digest as sent only after the mail had gone out, so a restart in between sent it again. It now claims the day first, in one statement, and sends only if the claim was new. A test restarts the job between the two and expects one mail.", live: false },
    done(first, 38)];
  const extra = {
    soon: () => ({}), late: () => ({}),
    compact: () => { const c = [call(8, 243_280, 0, 5_400, 9200, 98, ASTRA, { role: "Compaction", lost: { why: "pause", idle_ms: LATE } })];
      return { blocks: [{ kind: "prompt", text: "/compact" }, { kind: "notice", text: "── context compacted: earlier turns are now a summary ──", error: false }, done(c, 64, ASTRA, { compaction: true })], calls: c, context: 6_900 }; },
    message: () => { const c = [call(8, 243_900, 0, 420, 9400, 94, ASTRA, { lost: { why: "pause", idle_ms: LATE } }), call(9, 1_500, 243_900, 2_300, 1800, 99), call(10, 2_600, 245_400, 310, 1900, 95), call(11, 700, 248_000, 260, 1700, 93)];
      return { blocks: [{ kind: "prompt", text: "Now the same for the weekly report." }, tool("b1", "Read", { file_path: `${P}/src/jobs/weekly.ts` }, 0.1), tool("b2", "Edit", { file_path: `${P}/src/jobs/weekly.ts`, old_string: "await send(user);", new_string: "if (await claim(user, week)) await send(user);" }, 0.2),
        tool("b3", "Bash", { command: "npm test -- weekly" }, 5.9, "6 passed"), { kind: "text", text: "The weekly report claims its week the same way now, with the same test.", live: false }, done(c, 46)], calls: c, context: 248_700, at: Date.now() + 60 * MIN }; },
    model: () => { const c = [call(9, 243_900, 0, 350, 3100, 180, FLASH, { lost: { why: "model", idle_ms: 2 * MIN } }), call(10, 900, 243_900, 240, 900, 190, FLASH)];
      return { blocks: [{ kind: "notice", text: "model: DeepSeek V4.1 Flash (high): the conversation continues on DeepSeek V4.1 Flash", error: false }, { kind: "prompt", text: "Write the changelog line for it." }, tool("c1", "Read", { file_path: `${P}/CHANGELOG.md` }, 0.1),
        { kind: "text", text: "“A digest is sent once a day, also when the job is restarted while it sends.”", live: false }, done(c, 9, FLASH)], calls: c, context: 244_800, model: FLASH, at: Date.now() + 60 * MIN }; },
  };
  const view = (m) => {
    const x = extra[m](), calls = [...first, ...(x.calls ?? [])], sum = (k) => calls.reduce((a, c) => a + c[k], 0), model = x.model ?? ASTRA, context = x.context ?? 243_280;
    const from = x.at ?? Date.now() + (m === "soon" ? 40 : -202) * MIN;
    return { type: "view", from: 0, model, effort: "high", cwd: P, profile: "repo", mode: "auto", session_id: "cache1", activity: "Done", cost: 1.84 + sum("cost"), usage: u(1_190_000 + sum("fresh"), 21_400_000 + sum("cached"), 96_000 + sum("out")), turns: 96,
      context, context_window: 400_000, compact: true, balance: 12.4, edit_points: [], calls, tasks: [], subagents: [], changes: [], cache: null, own_cache: context < 50_000 ? null : { cold_from: from, tokens: context, usd: (context * PRICE[model][0]) / 1e6 }, blocks: [...head, ...(x.blocks ?? [])] };
  };
  let tid = null, at = "late", timer = 0;
  // the last reply's receipt stands open where it is what there is to see
  const slip = () => { const b = [...document.querySelectorAll("button[aria-expanded][title^='The receipt']")].pop(); if (b && b.getAttribute("aria-expanded") === "false") b.click(); setTimeout(() => document.querySelector(".tz-slip")?.scrollIntoView({ block: "nearest" }), 350); };
  const show = (m) => { const again = m !== at; at = m; if (!tid) return; clearTimeout(timer); T.view(tid, view(m)); if (["compact", "message", "model"].includes(m)) timer = setTimeout(slip, again ? 500 : 900); };
  const open = () => { const row = [...document.querySelectorAll("aside button, nav button, button")].find((b) => b.innerText.trim().startsWith("Send a daily digest")); row?.click(); return !!row; };
  window.__CACHE__ = { moment: show, open };
  T.invoke = async (cmd, args) => {
    if (cmd === "op" && args.msg.op === "resume" && args.msg.id === "cache1") { tid = args.tid; setTimeout(() => show(at), 10); void inv("op", { tid, msg: { op: "model", model: ASTRA, url: null, key_env: null } }); return null; }
    return inv(cmd, args);
  };
  T.emit = (event, payload) => { const m = payload?.msg, proj = m?.type === "sessions" && m.dirs.find((d) => d.dir === P);
    if (proj && !proj.list.some((e) => e.id === "cache1")) proj.list.unshift({ id: "cache1", first: "Send a daily digest", last_at: Math.floor(Date.now() / 1000) + 5, messages: 14, model: ASTRA });
    return emit(event, payload); };
})();
