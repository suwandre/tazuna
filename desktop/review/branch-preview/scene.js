// The clickable preview of the branch list (2026-12-31), after review/mock.js: the real window over the real branches of the
// repository serve.mjs read (window.__REPO__). Nothing is switched or made on the disk. window.play(name): now, clean, busy, chat.
(() => { const T = window.__TAURI_INTERNALS__, inv = T.invoke.bind(T), emit = T.emit.bind(T), R = window.__REPO__, P = R.dir, NAME = P.split("/").pop(), MODEL = "claude-opus-5-6", secs = Math.floor(Date.now() / 1000);
  localStorage.setItem("tazuna.projects", JSON.stringify([P]));
  const wait = (ms) => new Promise((r) => setTimeout(r, ms)), u = (i, c, o) => ({ input: i, cache_write: 0, cache_read: c, output: o });
  const until = async (f, ms = 6000) => { for (const t = Date.now(); Date.now() - t < ms; await wait(50)) { const r = f(); if (r) return r; } return null; };
  // what each folder is on: the project's own, and those its other branches are open in
  const first = () => ({ [P]: R.on, ...Object.fromEntries(R.list.filter((b) => b.folder).map((b) => [b.folder, b.name])) });
  let on = first(), changed = R.changed, scene = "now", list = R.list.map((b) => ({ ...b })), made = 0;
  const reset = (name) => { scene = name; on = first(); changed = name === "now" ? R.changed : 0; list = R.list.map((b) => ({ ...b })); };
  const base = (cwd, o = {}) => ({ type: "view", from: 0, model: MODEL, effort: "high", cwd, profile: "repo", mode: "auto", cost: 0, usage: u(0, 0, 0), turns: 0, context: 0, context_window: 1000000, changes: [], edit_points: [], blocks: [], activity: "Ready", session_id: null, limits: [21, 34], limits_reset: secs + 9000, balance: 12.4, calls: [], tasks: [], subagents: [], ...o });
  const text = (t) => ({ kind: "text", text: t, live: false }), done = (s) => ({ kind: "done", ok: true, secs: s, turns: 1, cost: 0.02, usage: u(2100, 22000, 700), stopped: false }), tool = (id, name, input, running) => ({ kind: "tool", id, name, input, result: running ? null : "ok", error: false, secs: 1.2, running: !!running });
  const CHATS = {
    "b-chat": ["Why does the sidebar jump when a chat ends?", () => base(P, { session_id: "b-chat", activity: "Done", turns: 1, cost: 0.02, context: 26000, blocks: [{ kind: "prompt", text: "Why does the sidebar jump when a chat ends?" }, tool("r1", "Read", { file_path: "desktop/src/components/Sidebar.tsx" }), text("The row moves to the top as soon as the reply ends, because the list is sorted by the time of the last message. It could wait until you leave the chat."), done(14)] })],
    "b-busy": ["Run the whole suite and fix what fails", () => base(P, { session_id: "b-busy", activity: "Tool", turns: 1, blocks: [{ kind: "prompt", text: "Run the whole suite and fix what fails" }, tool("s1", "Bash", { command: "cargo test" }, true)] })] };
  const views = {}, folder = {}, draw = (tid, v) => { views[tid] = v; T.view(tid, v); };
  T.invoke = async (cmd, args) => { const m = cmd === "op" ? args.msg : null, tid = args?.tid;
    if (cmd === "git_branch") return on[args.path] ?? null;
    if (m?.op === "git" && m.do === "branches") { const at = views[tid]?.cwd ?? P, here = on[at], where = Object.fromEntries(Object.entries(on).map(([f, b]) => [b, f]));
      T.msg(tid, { type: "git", do: m.do, req: m.req, ok: true, on: here, main: R.main, changed: at === P ? changed : 0, more: 0, list: list.map((b) => ({ ...b, folder: b.name === here ? null : where[b.name] ?? null })) }); return null; }
    if (m?.op === "git" && m.do === "switch") { const at = views[tid]?.cwd ?? P, files = scene === "now" && at === P ? await (await fetch(`/clash?to=${encodeURIComponent(m.to)}`)).json() : [], say = (o) => T.msg(tid, { type: "git", do: m.do, req: m.req, ...o }); await wait(350);
      if (files.length) { say({ ok: false, why: "files", files: files.slice(0, 50), n: files.length }); return null; }
      const was = on[at]; on[at] = m.to; const b = list.find((x) => x.name === m.to); if (b) delete b.far; say({ ok: true, branch: m.to, was }); return null; }
    if (cmd === "start") { folder[tid] = args.cwd ?? "/Users/x"; if (args.cwd) { setTimeout(() => draw(tid, base(args.cwd)), 5); await wait(20); return args.cwd; } }
    if (cmd === "send" && views[tid]) { const v = views[tid], where = on[v.cwd] ?? "";
      draw(tid, { ...v, session_id: v.session_id ?? `n${tid}`, activity: "Done", turns: v.turns + 1, blocks: [...v.blocks, { kind: "prompt", text: args.text }, text(`This is the preview, so nobody answers here. The conversation works in \`${v.cwd.split("/").pop()}\` on \`${where}\`.`), done(1)] }); return null; }
    if (m?.op === "resume" && CHATS[m.id]) { setTimeout(() => draw(tid, CHATS[m.id][1]()), 10); return null; }
    if (m?.op === "worktree_new") { const from = m.from ?? on[folder[tid]] ?? R.on, name = `wt-${++made}`, path = `/Users/x/.local/share/tazuna/worktrees/${NAME}/${name}`, branch = `tazuna/${name}`; await wait(500);
      on[path] = branch; list.unshift({ name: branch, at: Math.floor(Date.now() / 1000), folder: path }); console.info("made from", from); T.msg(tid, { type: "worktree", path, branch, port: 4100, copied: [] }); return null; }
    if (m?.op === "review") { setTimeout(() => emit("tazuna-view", { tid, msg: { type: "review", scope: m.scope, text: "", base: null, files: [], req: m.req } }), 20); return null; }
    return inv(cmd, args); };
  const back = T.transformCallback.bind(T); T.transformCallback = (cb, once) => back((e) => { const m = e?.payload?.msg; if (m?.type === "sessions") { m.dirs = m.dirs.filter((d) => d.dir === P); m.pinned = []; } if (m?.type === "models") for (const c of m.choices) if (c.current) Object.assign(c, { model: MODEL, label: "Opus 5.6" }); return cb?.(e); }, once);
  T.emit = (event, payload) => { const m = payload?.msg; if (m?.type === "sessions") m.dirs = [{ dir: P, list: Object.entries(CHATS).map(([id, [title]], i) => ({ id, first: title, last_at: secs - 60 * (i * 11 + 2), messages: 2, model: MODEL })) }, ...m.dirs.filter((d) => d.dir !== P)]; return emit(event, payload); };
  // ── what the page around it asks for ──
  const q = (s) => document.querySelector(s), row = (words) => [...document.querySelectorAll("aside button, nav button, aside [role=button]")].find((b) => b.innerText?.trim().startsWith(words));
  const fresh = async () => { [...document.querySelectorAll("aside button")].find((b) => b.innerText?.trim() === NAME)?.click(); return until(() => q("[data-composer] .tz-word[title='The branch it works on']")); };
  let turn = 0;
  window.play = async (name) => { const mine = ++turn; await until(() => row(CHATS["b-chat"][0]));
    for (let i = 0; i < 4 && q(".tz-pop:not(.tz-out), [role=dialog]:not(.tz-out)"); i++) { (document.activeElement ?? document.body).dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true })); await wait(120); }
    if (mine !== turn) return; reset(name);
    if (name === "busy") { row(CHATS["b-busy"][0])?.click(); await wait(350); }
    if (name === "chat") { row(CHATS["b-chat"][0])?.click(); await wait(300); window.dispatchEvent(new Event("focus")); const h = await until(() => q("header button[aria-haspopup=menu] svg.lucide-folder")?.closest("button")); await wait(250); if (mine === turn) h?.click(); (await until(() => [...document.querySelectorAll("[role=menuitem]")].find((b) => b.innerText.trim().startsWith("Branches"))))?.click(); return; }
    const w = await fresh(); window.dispatchEvent(new Event("focus")); await wait(300); if (mine === turn && !q("[data-branch]")) (q("[data-composer] .tz-word[title='The branch it works on']") ?? w)?.click(); };
})();
