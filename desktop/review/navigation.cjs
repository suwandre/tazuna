// Finding your way among many conversations (design review 32) on a built desktop with a stand-in for the core's lists:
// hundreds of chats, folders of the same name and inside each other, projects changed here and elsewhere at the same time,
// the order of every menu, and pinned chats. No model is needed; about 30 seconds an engine.
//   PW=playwright ENGINE=webkit node review/navigation.cjs http://127.0.0.1:1420
const fs = require('node:fs'), path = require('node:path');
const url = process.argv[2], engine = process.env.ENGINE || 'chromium', only = process.env.ONLY ? process.env.ONLY.split(',') : null;
const results = [];
const check = (name, pass, detail = '') => { results.push(!!pass); if (!pass) console.log(`FAIL ${engine}: ${name}: ${typeof detail === 'string' ? detail : JSON.stringify(detail)}`); };
const same = (name, got, want) => check(name, JSON.stringify(got) === JSON.stringify(want), `${JSON.stringify(got)}, wanted ${JSON.stringify(want)}`);

const HOME = '/Users/x', API = `${HOME}/api-gateway`, UI = `${API}/packages/ui`, A = `${HOME}/client-a/app`, B = `${HOME}/client-b/app`, Z = `${HOME}/zebra`;
// the core's lists, as src/main.rs keeps them (`sessions_reply`, `move_conversations`, `project_op`, `name_conversation`): they
// outlive a reload, as its files do, and so do the window's own keys (mock.js writes the folder list anew on each load)
const core = `(() => {
  const T = window.__TAURI_INTERNALS__, inv = T.invoke.bind(T), HOME = ${JSON.stringify(HOME)};
  const S = window.__core = JSON.parse(sessionStorage.getItem("nav.core") ?? "null") ?? { chats: [], projects: {} };
  const mine = JSON.parse(sessionStorage.getItem("nav.mine") ?? "null"); if (mine) for (const [k, v] of Object.entries(mine)) localStorage.setItem(k, v);
  window.addEventListener("pagehide", () => { sessionStorage.setItem("nav.core", JSON.stringify(S)); sessionStorage.setItem("nav.mine", JSON.stringify({ ...localStorage })); });
  const raw = (tid, msg, ms = 5) => setTimeout(() => { T.ids(msg); for (const id of T.h["tazuna-view"] || []) T.cbs[id]({ event: "tazuna-view", id: 1, payload: JSON.parse(JSON.stringify({ tid, msg })) }); }, ms);
  window.__raw = raw;
  const row = (c) => ({ id: c.id, first: c.first, last_at: c.at, messages: c.messages ?? 2, model: c.model ?? "claude-opus-5-5", named: !!c.named, project: c.project ?? null, ...(c.pinned ? { pinned: c.pinned } : {}) });
  const byTime = (l) => [...l].sort((a, b) => b.at - a.at);
  const reply = (dirs, removed, full = []) => ({ type: "sessions", ...(removed ? { removed: true } : {}), dirs: dirs.map((dir) => {
      const l = byTime(S.chats.filter((c) => c.dir === (S.same?.[dir] ?? dir) && !!c.hidden === !!removed)), counts = {}; for (const c of l) counts[c.project ?? ""] = (counts[c.project ?? ""] ?? 0) + 1;
      return { dir, folder: S.same?.[dir] ?? dir, projects: S.projects[dir] ?? [], counts, list: (full.includes(dir) ? l : l.slice(0, 30)).map(row) }; }),
    ...(removed ? {} : { pinned: S.chats.filter((c) => c.pinned && !c.hidden).sort((a, b) => a.pinned - b.pinned).map((c) => ({ ...row(c), dir: c.dir })) }) });
  T.invoke = async (cmd, args, o) => {
    if (cmd === "open_in") return args.app ? null : ["files", "terminal"];
    if (cmd !== "op") return inv(cmd, args, o);
    const m = args.msg, tid = args.tid, find = (id) => S.chats.find((c) => c.id === id);
    const done = (error, more = {}) => raw(tid, { type: "moved", ok: !error, error: error ?? null, req: m.req, ...more }, m.op === "move" ? 30 : 5);
    if (["sessions", "move", "project", "rename", "hide", "pin", "search_sessions"].includes(m.op)) window.__SENT__.push([cmd, args]);
    if (m.op === "resume" && find(m.id)) { const c = find(m.id); window.__SENT__.push([cmd, args]); window.__at(tid, c.id, c.dir, "Done", false, c.first); return null; }
    if (m.op === "sessions") return raw(tid, reply(m.dirs, m.removed, m.full)), null;
    if (m.op === "search_sessions") {
      const q = m.query.toLowerCase(), hits = byTime(S.chats.filter((c) => !c.hidden && m.dirs.includes(c.dir) && c.first.toLowerCase().includes(q))).slice(0, 25);
      return raw(tid, { type: "session_search", query: m.query, hits: hits.map((c) => ({ id: c.id, dir: c.dir, title: c.first, named: !!c.named, at: c.at, snippet: c.first })) }), null;
    }
    if (m.op === "rename") { const c = find(m.id); c.first = m.title; c.named = true; return null; }
    if (m.op === "hide") { find(m.id).hidden = m.hidden ?? true; return null; }
    if (m.op === "pin") { find(m.id).pinned = m.pinned ? Date.now() : 0; return done(), null; }
    if (m.op === "move") { for (const id of m.ids ?? [m.id]) Object.assign(find(id), { dir: m.to, project: m.project || undefined }); if (m.project && !(S.projects[m.to] ??= []).includes(m.project)) S.projects[m.to].push(m.project); return done(), null; }
    if (m.op === "project") {
      const l = (S.projects[m.dir] ??= []), members = S.chats.filter((c) => c.dir === m.dir && c.project === m.name), ids = members.map((c) => c.id);
      const to = m.action === "rename" ? l : m.action === "move" ? (S.projects[m.to] ??= []) : l, name = m.action === "rename" ? m.to : m.name;
      if (m.action !== "delete" && to.includes(name)) return done("there is already a project called “" + name + "” there"), null;
      if (m.action === "add") l.splice(l.includes(m.to) ? l.indexOf(m.to) : l.length, 0, m.name);
      if (m.action === "rename") { l[l.indexOf(m.name)] = m.to; for (const c of members) c.project = m.to; }
      if (m.action === "delete") { l.splice(l.indexOf(m.name), 1); for (const c of members) delete c.project; }
      if (m.action === "move") { l.splice(l.indexOf(m.name), 1); to.push(m.name); for (const c of members) c.dir = m.to; }
      return done(null, { ids }), null;
    }
    return inv(cmd, args, o);
  };
  // the conversation on screen, or another open one, at work or asking
  window.__tid = () => [...window.__SENT__].reverse().find((x) => x[0] === "start")[1].tid;
  window.__at = (tid, id, cwd, activity, asking, said = "hello") => raw(tid, { type: "view", from: 0, model: "claude-opus-5-5", effort: "high", cwd, profile: cwd === HOME ? "chat" : "repo", session_id: id, mode: "auto", cost: 0.01, usage: { input: 1, cache_write: 0, cache_read: 1, output: 1 }, turns: 1, context: 9000,
    context_window: 200000, changes: [], edit_points: [], calls: [], limits: [36, 79], limits_reset: Math.floor(Date.now() / 1000) + 8000, balance: 1, activity, blocks: [{ kind: "prompt", text: said }, { kind: "text", text: "Hi.", live: activity === "Writing" }], ...(asking ? { asking: { tool: "Bash", what: "ls", note: "", once: false, queued: 0 } } : {}) });
})()`;

const now = Math.floor(Date.now() / 1000), H = 3600, D = 24 * H;
const chat = (id, first, dir, ago, more = {}) => ({ id, first, dir, at: now - ago, ...more });
/** A year's use: 320 chats and 5 folders, two called "app", one inside another. */
const YEAR = {
  chats: [
    ...Array.from({ length: 320 }, (_, i) => chat(`h${i}`, `Question number ${i + 1}`, HOME, 60 + i * 7 * H, i % 9 === 4 ? { project: 'Travel' } : {})),
    ...Array.from({ length: 70 }, (_, i) => chat(`g${i}`, `Gateway task ${i + 1}`, API, 90 + i * 11 * H, i % 2 ? { project: 'Rewrite' } : {})),
    chat('u1', 'Round the corners', UI, 2 * H), chat('a1', 'Fix the login page', A, 3 * H), chat('b1', 'Fix the login page', B, 4 * H), chat('z1', 'Count the stripes', Z, 5 * H),
  ],
  projects: { [HOME]: ['Travel', 'Empty'], [API]: ['Rewrite', 'Docs'] },
};
const FOLDERS = [Z, API, B, UI, A];

async function open(browser, { data = YEAR, folders = FOLDERS, w = 1440, h = 900, keys = {} } = {}) {
  const context = await browser.newContext({ viewport: { width: w, height: h }, userAgent: 'Mozilla/5.0 (X11; Linux x86_64) Chrome/140' });
  await context.addInitScript(fs.readFileSync(path.join(__dirname, 'mock.js'), 'utf8')); await context.addInitScript(core);
  const p = await context.newPage(), errors = []; p.setDefaultTimeout(5000);
  p.on('pageerror', (e) => errors.push(String(e).split('\n')[0])); p.on('console', (m) => { if (m.type() === 'error' && /same key|unique "key"/.test(m.text())) errors.push(m.text().slice(0, 160)); });
  await p.goto(url);
  await p.evaluate(([data, folders, keys]) => { Object.assign(window.__core, data); localStorage.setItem('tazuna.setup', '1'); localStorage.setItem('tazuna.projects', JSON.stringify(folders)); for (const [k, v] of Object.entries(keys)) localStorage.setItem(k, v); }, [data, folders, keys]);
  await p.reload(); await p.waitForTimeout(900);
  const wait = (ms) => p.waitForTimeout(ms), side = p.locator('aside[aria-label=Conversations]');
  const t = { p, context, wait, errors, side, k: p.keyboard, m: p.mouse,
    row: (text) => side.locator('a', { hasText: text }).first(),
    /** the chats' list order as it reads: headings, folders, rows */
    lines: () => side.evaluate((e) => [...e.querySelectorAll('[data-flip], [data-drop], .text-muted.font-semibold')].map((x) => x.innerText.replace(/\s+/g, ' ').trim())),
    folders: () => side.evaluate((e) => [...e.querySelectorAll('[data-drop]')].map((x) => [x.dataset.drop, x.innerText.replace(/\s+/g, ' ').trim()]).filter(([k]) => { const [d, g] = JSON.parse(k); return !g && d !== '/Users/x'; }).map(([, s]) => s)),
    folder: (dir, group = '') => side.locator(`[data-drop='${JSON.stringify([dir, group])}']`),
    unfold: async (dir, group) => { const b = t.folder(dir, group).locator('button[aria-expanded]').first(); if ((await b.getAttribute('aria-expanded')) === 'false') await b.click(); await wait(120); },
    menu: () => p.locator('[role=menu]').last().evaluate((m) => [...m.children].map((x) => (x.getAttribute('role') === 'separator' ? '-' : x.innerText.trim().replace(/^(Copy chat ID)\n[a-kmnp-z2-9]{5}$/, '$1')))), // (with its ID)
    pick: (name) => p.locator('[role=menu]').last().getByRole('menuitem', { name, exact: true }).click(),
    toast: () => p.locator('[role=status], [role=alert]').allInnerTexts().then((l) => l.map((s) => s.replace(/\s+/g, ' ').trim()).filter(Boolean).join(' | ')),
    state: (f) => p.evaluate(f), sent: (op) => p.evaluate((op) => window.__SENT__.filter((x) => x[0] === 'op' && x[1].msg.op === op).map((x) => x[1].msg), op),
    /** a list changed elsewhere (another window, the terminal), and the window comes back */
    elsewhere: async (f, a) => { await p.evaluate(f, a); await p.evaluate(() => window.dispatchEvent(new Event('focus'))); await wait(250); } };
  return t;
}

const CHAT_MENU = ['Continue in a new conversation', 'Open in CLI', 'Copy chat ID', '-', 'Pin', 'Rename', 'Move to…', '-', 'Open in the file manager', 'Copy path', '-', 'Remove from the list'];
/** a plain chat's: it has no folder */
const PLAIN = ['Continue in a new conversation', 'Open in CLI', 'Copy chat ID', '-', 'Pin', 'Rename', 'Move to…', '-', 'Remove from the list'];
const ALL = process.platform === 'darwin' ? 'Meta+a' : 'Control+a';
const parts = {
  // hundreds of chats: every one can be reached, by the list and by its name, and the one on screen is marked
  async many(t) {
    await t.unfold(HOME); await t.unfold(HOME, 'Travel');
    const n = () => t.side.locator('a', { hasText: 'Question number' }).count(), more = () => t.side.locator('button', { hasText: /^Show \d+ more$/ });
    const before = await n(); check('a long list starts short', before < 60, `${before}`);
    for (let i = 0; i < 12 && (await more().count()); i++) { await more().last().click(); await t.wait(200); }
    check('all of it by Show more', (await n()) >= 320, `${await n()} rows`);
    await t.k.press('Control+k'); await t.wait(200); await t.k.type('gateway task 64'); await t.wait(500);
    const hit = t.p.locator('[role=dialog] button', { hasText: 'Gateway task 64' }); same('an old one is found by its title', await hit.count(), 1);
    if (await hit.count()) { await t.k.press('Enter'); await t.wait(500); same('and is marked in the sidebar once open', await t.side.locator('[aria-current=page]').first().innerText().then((s) => s.split('\n')[0], () => 'nothing'), 'Gateway task 64'); }
  },
  // a reply is written while the whole list shows: the list costs it nothing
  async speed(t) {
    await t.unfold(HOME); for (let i = 0; i < 12; i++) { const b = t.side.locator('button', { hasText: /^Show \d+ more$/ }).last(); if (!(await b.count())) break; await b.click(); await t.wait(200); }
    const cost = await t.p.evaluate(async () => { const tid = window.__tid(); let n = 0; const seen = new MutationObserver((l) => { n += l.length; }); seen.observe(document.querySelector('aside[aria-label=Conversations]'), { subtree: true, childList: true, attributes: true, characterData: true });
      window.__at(tid, null, '/Users/x', 'Writing'); await new Promise((r) => setTimeout(r, 300)); n = 0; let sum = 0;
      for (let i = 0; i < 30; i++) { const a = performance.now(); for (const id of window.__TAURI_INTERNALS__.h['tazuna-view']) window.__TAURI_INTERNALS__.cbs[id]({ event: 'tazuna-view', id: 1, payload: { tid, msg: { type: 'view', from: 1, blocks: [{ kind: 'text', text: 'Hi. '.repeat(i + 2), live: true }], activity: 'Writing', model: 'claude-opus-5-5', effort: 'high', cwd: '/Users/x', profile: 'chat', session_id: null, mode: 'auto', cost: 0, usage: { input: 1, cache_write: 0, cache_read: 1, output: i }, turns: 1, context: 9000, context_window: 200000, changes: [], edit_points: [], calls: [], limits: [36, 79], limits_reset: 0, balance: 1 } } }); await new Promise((r) => { const c = new MessageChannel(); c.port1.onmessage = r; c.port2.postMessage(0); }); sum += performance.now() - a; await new Promise((r) => setTimeout(r, 20)); }
      return [sum / 30, n]; });
    console.log(`${engine}: ${cost[0].toFixed(1)} ms of work per update of a running answer beside ${await t.side.locator('a').count()} rows`);
    same('the sidebar is left alone while a reply is written', cost[1], 0);
  },
  // folders of the same name and one inside another are told apart wherever a folder is named
  async names(t) {
    same('folders by name, each told apart, one inside another after it', await t.folders(), ['api-gateway', 'api-gateway/packages/ui', 'client-a/app', 'client-b/app', 'zebra']);
    const place = (text, i) => t.side.locator('[data-flip] a', { hasText: text }).nth(i).evaluate((e) => e.innerText.split('\n')[1]);
    same('a row says which', [await place('Fix the login page', 0), await place('Fix the login page', 1)], ['client-a/app', 'client-b/app']);
    await t.row('Fix the login page').click({ button: 'right' }); await t.wait(150); await t.pick('Move to…'); await t.wait(150);
    same('so does Move to', (await t.menu()).filter((x) => /app|ui/.test(x)), ['api-gateway/packages/ui', 'client-a/app', 'client-b/app']);
    await t.k.press('Escape'); await t.row('Fix the login page').click(); await t.wait(400);
    check('so does the header', (await t.p.locator('header button[aria-haspopup=menu]').first().innerText()).includes('client-a/app'), await t.p.locator('header').first().innerText());
    await t.k.press('Control+k'); await t.wait(150); await t.k.type('app'); await t.wait(250);
    check('so does the palette', /client-a\/app[\s\S]*client-b\/app|client-b\/app[\s\S]*client-a\/app/.test(await t.p.locator('[role=dialog]').innerText()), await t.p.locator('[role=dialog]').innerText());
    await t.k.press('Escape'); await t.wait(150);
    const was = await t.folders(); await t.row('Count the stripes').click(); await t.wait(400); same('opening a conversation moves no folder', await t.folders(), was);
  },
  // many folders, and the same one by two paths
  async folders(t) {
    same('all 30 are listed', (await t.folders()).length, 30);
    await t.folder(`${HOME}/repo-07`).click({ button: 'right' }); await t.wait(150);
    same("a folder's menu", await t.menu(), ['New chat here', 'New project here', '-', 'Open in the file manager', 'Copy path', '-', 'Remove from the list']);
    if ((await t.menu()).includes('Remove from the list')) {
      await t.pick('Remove from the list'); await t.wait(250); check('a folder leaves the list', !(await t.folders()).includes('repo-07'), await t.toast());
      await t.p.getByRole('button', { name: 'Undo' }).click(); await t.wait(250); check('and comes back', (await t.folders()).includes('repo-07'));
    }
    await t.p.evaluate(([a, b]) => { window.__core.same = { [a]: b }; const l = JSON.parse(localStorage.getItem('tazuna.projects')); localStorage.setItem('tazuna.projects', JSON.stringify([a, ...l])); }, [`${HOME}/link-to-3`, `${HOME}/repo-03`]);
    await t.p.reload(); await t.wait(900);
    same('one folder by two paths is listed once', (await t.folders()).filter((f) => /link|repo-03/.test(f)).length, 1);
    same('and its conversations once', await t.side.locator('[data-flip]', { hasText: 'Task in 3' }).count(), 1);
  },
  // projects: nothing is mixed up or left behind, with more chats than the list shows and changes from elsewhere
  async projects(t) {
    const inside = (name, dir = API) => t.p.evaluate(([n, d]) => window.__core.chats.filter((c) => c.project === n && c.dir === d).length, [name, dir]);
    await t.unfold(API); const all = await inside('Rewrite'); same('35 chats in a project', all, 35);
    const act = async (name, what, dir = API) => { await t.folder(dir, name).click({ button: 'right' }); await t.wait(120); await t.pick(what); await t.wait(200); };
    same('its count', (await t.folder(API, 'Rewrite').innerText()).replace(/\s+/g, ' ').trim(), 'Rewrite 35');
    await act('Rewrite', 'Delete project'); same('deleted, they stay in the folder', [await inside('Rewrite'), await t.p.evaluate((d) => window.__core.chats.filter((c) => c.dir === d).length, API)], [0, 70]);
    check('it says how many', (await t.toast()).includes('35 chats'), await t.toast());
    await t.p.getByRole('button', { name: 'Undo' }).click(); await t.wait(500); same('Undo brings all of them back', await inside('Rewrite'), all);
    await act('Rewrite', 'Rename'); await t.k.press(ALL); await t.k.type('Docs'); await t.k.press('Enter'); await t.wait(250);
    same('a name that is taken mixes nothing', [await inside('Rewrite'), await inside('Docs')], [35, 0]); check('and says so', /already/.test(await t.toast()), await t.toast());
    await t.p.evaluate((d) => { window.__core.projects[d] = ['Docs']; window.__core.chats.push({ id: 'z2', first: 'Zebra docs', dir: d, at: 1, project: 'Docs' }); }, Z);
    await act('Docs', 'Move to…'); await t.pick('zebra'); await t.wait(250);
    same('nor does a move onto one', [await t.p.evaluate((d) => window.__core.projects[d], API), await inside('Docs', Z)], [['Rewrite', 'Docs'], 1]);
    await act('Rewrite', 'Move to…'); await t.pick('zebra'); await t.wait(300); same('a move takes all', [await inside('Rewrite'), await inside('Rewrite', Z)], [0, 35]);
    await t.p.getByRole('button', { name: 'Undo' }).click(); await t.wait(500); same('and Undo gives all back', [await inside('Rewrite'), await inside('Rewrite', Z)], [35, 0]);
    // changed elsewhere: the window shows it when it comes back, and what was typed stays
    await t.elsewhere((d) => { window.__core.projects[d].push('Elsewhere'); }, API); same('a project made elsewhere shows when the window comes back', await t.folder(API, 'Elsewhere').count(), 1);
    await t.row('Gateway task 1').click({ button: 'right' }); await t.wait(120); await t.pick('Rename'); await t.k.press(ALL); await t.k.type('Half a na');
    await t.elsewhere(() => { const c = window.__core.chats.find((c) => c.id === 'g0'); c.at -= 30 * 3600; }); await t.k.type('me'); await t.k.press('Enter'); await t.wait(200);
    same('a name being typed outlives a change of the list', await t.p.evaluate(() => window.__core.chats.find((c) => c.id === 'g0').first), 'Half a name');
  },
  // each menu in the order of the system's: what opens, what changes it, where it is, and what takes it away last
  async menus(t) {
    await t.row('Question number 1').click({ button: 'right' }); await t.wait(150); const day = await t.menu(); same("a chat's menu", day, PLAIN);
    await t.k.press('Escape'); await t.unfold(API);
    await t.row('Round the corners').click({ button: 'right' }); await t.wait(150); same("a folder chat's menu", await t.menu(), CHAT_MENU); await t.k.press('Escape');
    const under = t.side.locator('a.pl-7, a[style]', { hasText: 'Gateway task 1' }).first(); await under.click({ button: 'right' }); await t.wait(150); same('the same chat under its folder has the same menu', await t.menu(), CHAT_MENU); await t.k.press('Escape');
    await t.folder(API, 'Docs').click({ button: 'right' }); await t.wait(150); same("a project's menu", await t.menu(), ['New chat here', '-', 'Rename', 'Move to…', '-', 'Delete project']);
    await t.k.press('d'); same('a letter goes to the item that starts with it', await t.p.evaluate(() => document.activeElement.innerText.trim()), 'Delete project');
    await t.m.move(700, 500); await t.m.wheel(0, 200); await t.k.press('Escape'); await t.wait(120);
    // one at work or waiting for you: its menu too, not the web page's
    await t.row('Question number 2').click(); await t.wait(300); await t.p.evaluate(() => window.__at(window.__tid(), 'h1', '/Users/x', 'Writing')); await t.wait(300);
    const busy = t.side.locator('[data-flip=h1] a'); await busy.click({ button: 'right' }); await t.wait(200);
    same("a working chat's menu", await t.p.locator('[role=menu]').count() ? await t.menu() : 'none', ['Copy chat ID', '-', 'Pin', 'Rename', '-', 'Close']); await t.k.press('Escape');
    const own = await t.p.evaluate(() => { const e = new MouseEvent('contextmenu', { bubbles: true, cancelable: true, clientX: 120, clientY: 860 }); document.querySelector('aside[aria-label=Conversations]').dispatchEvent(e); return e.defaultPrevented; });
    check("a right click beside a row never opens the web page's own menu", own);
  },
  // the list by keyboard: one Tab stop, the arrows between rows
  async keys(t) {
    await t.unfold(API);
    await t.p.locator('.tz-search').focus(); const stops = []; for (let i = 0; i < 12; i++) { await t.k.press('Tab'); stops.push(await t.p.evaluate(() => (document.activeElement.closest('aside[aria-label=Conversations] .tz-edges') ? 'list' : document.activeElement.closest('aside') ? 'side' : 'out'))); }
    check('Tab passes the list in a few steps', stops.includes('out') || stops.lastIndexOf('side') > stops.indexOf('list'), stops.join(' '));
    await t.p.locator('.tz-search').focus(); for (let i = 0; i < 6; i++) { await t.k.press('Tab'); if (await t.p.evaluate(() => !!document.activeElement.closest('.tz-edges'))) break; }
    const at = () => t.p.evaluate(() => document.activeElement.innerText.split('\n')[0] || document.activeElement.getAttribute('aria-label')); await t.k.press('Home'); const first = await at(); await t.k.press('ArrowDown'); const second = await at(); check('↓ goes to the next row', second !== first && /Gateway|Question|Round|Fix|Count/.test(second), `${first} then ${second}`);
    await t.k.press('ArrowUp'); same('↑ back', await at(), first);
    await t.k.press('End'); await t.wait(80); check('End to the last', /zebra/.test(await at()), await at()); await t.k.press('Home'); same('Home to the first', await at(), first);
  },
  // pinned chats stay where they are, over a restart, a move, a reply and hundreds of newer ones
  async pinned(t) {
    const pinned = () => t.side.evaluate((e) => { const h = [...e.querySelectorAll('.font-semibold')].find((x) => x.innerText.startsWith('Pinned')); return h ? [...h.parentElement.querySelectorAll('[data-flip]')].map((x) => x.innerText.split('\n')[0].trim()) : []; });
    const pin = async (row, what = 'Pin') => { await row.click({ button: 'right' }); await t.wait(120); await t.pick(what); await t.wait(250); };
    await t.unfold(HOME); for (let i = 0; i < 3; i++) await t.side.locator('button', { hasText: /^Show \d+ more$/ }).last().click().then(() => t.wait(200), () => {});
    await pin(t.row('Question number 300')); await pin(t.row('Round the corners')); same('pinned, in the order they were', await pinned(), ['Question number 300', 'Round the corners']);
    same('and listed once above', await t.side.locator('[data-flip]', { hasText: 'Round the corners' }).count(), 1);
    await t.p.reload(); await t.wait(900); same('after a restart', await pinned(), ['Question number 300', 'Round the corners']);
    await t.row('Round the corners').click(); await t.wait(400); await t.p.evaluate((d) => window.__at(window.__tid(), 'u1', d, 'Writing'), UI); await t.wait(300);
    same('one at work stays in its place', await pinned(), ['Question number 300', 'Round the corners']); check('and shows it works', await t.side.locator('[data-flip=u1] .animate-spin').count() === 1);
    await t.p.evaluate((d) => window.__at(window.__tid(), 'u1', d, 'Tool', true), UI); await t.wait(300); check('one that asks is under Needs you', /^Needs you/.test((await t.lines())[0]) && !(await pinned()).includes('Round the corners'), (await t.lines()).slice(0, 4).join(' | '));
    await t.p.evaluate((d) => window.__at(window.__tid(), 'u1', d, 'Done'), UI); await t.wait(300);
    await t.elsewhere((d) => { localStorage.setItem('tazuna.projects', JSON.stringify(JSON.parse(localStorage.getItem('tazuna.projects')).filter((x) => x !== d))); }, UI); await t.p.reload(); await t.wait(900);
    same('also when its folder left the list', await pinned(), ['Question number 300', 'Round the corners']);
    await pin(t.row('Question number 300'), 'Unpin'); same('unpinned', await pinned(), ['Round the corners']);
  },
  // folding, the place in the list and a narrow window's sheet
  async kept(t) {
    await t.unfold(API); await t.unfold(HOME); await t.p.reload(); await t.wait(900);
    same('what was unfolded is so after a restart', [await t.folder(API).locator('button[aria-expanded]').first().getAttribute('aria-expanded'), await t.folder(HOME).locator('button[aria-expanded]').first().getAttribute('aria-expanded')], ['true', 'true']);
    await t.p.setViewportSize({ width: 800, height: 800 }); await t.wait(300); await t.p.locator('header button[aria-label=Conversations]').click(); await t.wait(300);
    same('and in the narrow sheet', await t.folder(API).locator('button[aria-expanded]').first().getAttribute('aria-expanded').catch(() => 'none'), 'true');
  },
  // a drag to a place out of sight: the list scrolls under it, and a folded folder opens
  async drag(t) {
    await t.unfold(HOME); await t.unfold(HOME, 'Travel'); await t.side.locator('.tz-edges').evaluate((e) => { e.scrollTop = 0; }); await t.wait(100); const box = await t.side.locator('.tz-edges').boundingBox(), from = await t.row('Question number 1').boundingBox();
    const seen = async (dir, g) => { const b = await t.folder(dir, g).boundingBox().catch(() => null); return !!b && b.y > box.y && b.y + b.height < box.y + box.height; };
    check('the target starts out of sight', !(await seen(Z)));
    await t.m.move(from.x + 40, from.y + 10); await t.m.down(); await t.m.move(from.x + 60, from.y + 70, { steps: 5 }); await t.wait(150);
    same('the rows it passes do not light up', await t.side.evaluate((e) => [...e.querySelectorAll('[data-flip]')].filter((x) => x.matches(':hover')).map((x) => x.innerText.split('\n')[0])), []);
    await t.m.move(from.x + 60, box.y + box.height - 8, { steps: 4 });
    for (let i = 0; i < 40 && !(await seen(API)); i++) await t.wait(100);
    check('at the edge the list scrolls to it', await seen(API));
    const f = await t.folder(API).boundingBox(); await t.m.move(f.x + 60, Math.min(f.y + 10, box.y + box.height - 60), { steps: 3 });
    const g = await t.folder(API).boundingBox(); await t.m.move(g.x + 60, g.y + 10, { steps: 2 }); await t.wait(1100);
    same('held over a folded folder, it opens', await t.folder(API, 'Docs').count(), 1);
    // its second project is below the 35 chats of the first: back to the edge until it shows, then onto it
    const onto = async (dir, g) => { const b = await t.folder(dir, g).boundingBox(); await t.m.move(b.x + 60, b.y + 10, { steps: 3 }); };
    if (await t.folder(API, 'Docs').count()) { check('its last project is out of sight', !(await seen(API, 'Docs'))); await t.m.move(g.x + 60, box.y + box.height - 8, { steps: 3 }); for (let i = 0; i < 80 && !(await seen(API, 'Docs')); i++) await t.wait(100); await onto(API, 'Docs'); await t.wait(100); await onto(API, 'Docs'); await t.wait(100); }
    await t.m.up(); await t.wait(300); same('and drops there', await t.p.evaluate(() => { const c = window.__core.chats.find((c) => c.id === 'h0'); return [c.dir, c.project]; }), [API, 'Docs']);
  },
  // the ones taken off the lists, more than fit
  async removed(t) {
    await t.side.getByRole('button', { name: /^Removed/ }).click(); await t.wait(200); const n = () => t.side.locator('a', { hasText: 'Old question' }).count();
    for (let i = 0; i < 6; i++) { const b = t.side.locator('button', { hasText: /^Show \d+ more$/ }).last(); if (!(await b.count())) break; await b.click(); await t.wait(250); }
    same('every removed chat can be put back', await n(), 90);
  },
  // the question in a row's place (Remove, Stop), answered with the mouse: on a Mac pressing a button takes the focus off the
  // one that had it, and the question closed before the click arrived (desktop 0.11.0 to 0.15.0)
  async asked(t) {
    const hidden = () => t.sent('hide').then((l) => l.filter((m) => m.hidden !== false).map((m) => m.id)), listed = (s) => t.side.locator('a', { hasText: s }).count();
    const trash = async (s) => { await t.row(s).hover(); await t.side.getByRole('button', { name: `Remove “${s}” from the list` }).first().click(); await t.wait(120); };
    const button = (name) => t.side.getByRole('button', { name, exact: true });
    await t.unfold(API); await t.unfold(A);
    await trash('Gateway task 1'); await button('Cancel').click(); await t.wait(120); same('Cancel keeps it', [await button('Remove').count(), await listed('Gateway task 1') > 0, await hidden()], [0, true, []]);
    await trash('Gateway task 1'); await t.side.locator('span', { hasText: /^Gateway task 1$/ }).first().click(); await t.wait(120); same('a press on its name leaves the question', await button('Remove').count(), 1);
    await t.p.mouse.click(900, 300); await t.wait(120); same('one elsewhere closes it', [await button('Remove').count(), await hidden()], [0, []]);
    await trash('Gateway task 1'); await t.k.press('Escape'); await t.wait(120); same('and so does Esc', [await button('Remove').count(), await hidden()], [0, []]);
    await trash('Fix the login page'); await button('Remove').click({ timeout: 1500 }).catch(() => {}); await t.wait(300);
    same('Remove takes it off the list', [await hidden(), await t.folder(A).count() && await t.side.locator('[data-flip=a1]').count(), /Removed “Fix the login page” ?Undo/.test(await t.toast())], [['a1'], 0, true]);
    await t.p.getByRole('button', { name: 'Undo' }).click(); await t.wait(300); same('Undo puts it back', (await t.sent('hide')).pop(), { op: 'hide', id: 'a1', hidden: false });
    await t.row('Round the corners').click({ button: 'right' }); await t.wait(120); await t.pick('Remove from the list'); await t.wait(120); await button('Remove').click({ timeout: 1500 }).catch(() => {}); await t.wait(300);
    same("from the row's menu too", (await hidden()).pop(), 'u1');
    await t.row('Count the stripes').hover(); await t.side.getByRole('button', { name: 'Remove “Count the stripes” from the list' }).first().click(); await t.wait(120); await t.k.press('Enter'); await t.wait(300); same('and by the keyboard', (await hidden()).pop(), 'z1');
    // the core could not be asked: said, and the row stays
    await t.p.evaluate(() => { const T = window.__TAURI_INTERNALS__, inv = T.invoke; T.invoke = async (cmd, a, o) => { if (cmd === 'op' && a.msg.op === 'hide') throw 'the core is gone'; return inv(cmd, a, o); }; });
    await trash('Gateway task 1'); await button('Remove').click({ timeout: 1500 }).catch(() => {}); await t.wait(300); check('one that could not be says so', /Could not remove it: the core is gone/.test(await t.toast()) && await listed('Gateway task 1') > 0, await t.toast());
    // one at work asks before its reply is stopped
    await t.row('Gateway task 2').click(); await t.wait(400); await t.p.evaluate((d) => window.__at(window.__tid(), 'g1', d, 'Writing'), API); await t.wait(300); const tid = await t.p.evaluate(() => window.__tid()), stopped = () => t.p.evaluate((tid) => window.__SENT__.filter((x) => x[0] === 'stop' && x[1].tid === tid).length, tid);
    const x = () => t.side.getByRole('button', { name: 'Close Gateway task 2' }).first(); await t.row('Gateway task 2').hover(); await x().click(); await t.wait(120);
    same('× on one at work asks', [await button('Stop').count(), await stopped()], [1, 0]);
    await button('Stop').click({ timeout: 1500 }).catch(() => {}); await t.wait(300); same('Stop stops it', [await stopped(), await button('Stop').count()], [1, 0]);
  },
};
const many = (n, f) => Array.from({ length: n }, (_, i) => f(i));
const setups = {
  folders: { folders: many(30, (i) => `${HOME}/repo-${String(i).padStart(2, '0')}`), data: { chats: many(30, (i) => chat(`r${i}`, `Task in ${i}`, `${HOME}/repo-${String(i).padStart(2, '0')}`, H + i * H)), projects: {} } },
  removed: { data: { chats: [...many(90, (i) => chat(`x${i}`, `Old question ${i + 1}`, HOME, D + i * H, { hidden: true })), chat('h0', 'Question number 1', HOME, 60)], projects: {} } },
};

(async () => {
  if (!url) throw new Error('usage: node review/navigation.cjs URL');
  const browser = require('./tiles.cjs')(await require(process.env.PW || 'playwright')[engine].launch(), check);
  const run = async ([name, part]) => {
    const t = await open(browser, setups[name]);
    try { await part(t); } catch (e) { check(`${name} ran to its end`, false, String(e).split('\n').slice(0, 3).join(' ')); }
    same(`${name}: no page errors`, t.errors, []); await t.context.close();
  };
  try {
    const list = Object.entries(parts).filter(([name]) => !only || only.includes(name));
    await Promise.all(list.filter(([n]) => n !== 'speed').map(run));
    await Promise.all(list.filter(([n]) => n === 'speed').map(run)); // alone: it is timed
  } finally { await browser.close(); }
  console.log(`${results.filter(Boolean).length}/${results.length} checks passed`);
  if (results.some((r) => !r)) process.exitCode = 1;
})().catch((e) => { console.error(e); process.exitCode = 1; });
