// What becomes of a conversation and of what you write in unusual orders (design review 55), on a built desktop: its core
// starts slowly, cannot start, dies or starts again; you leave and come back, send while it opens, stop, close, remove its
// folder. The stand-in here behaves as the shell and the core do (desktop/src-tauri/src/main.rs `start`; src/main.rs `resume`
// and `mode`): a core for each conversation, with its own mode and messages. No model is needed; about 25 seconds an engine.
//   PW=playwright ENGINE=webkit node review/turns.cjs http://127.0.0.1:1420
const url = process.argv[2], engine = process.env.ENGINE || 'chromium', only = process.env.ONLY ? process.env.ONLY.split(',') : null;
const results = [];
const check = (name, pass, detail = '') => { results.push(!!pass); if (!pass) console.log(`FAIL ${engine}: ${name}: ${typeof detail === 'string' ? detail : JSON.stringify(detail)}`); };
const same = (name, got, want) => check(name, JSON.stringify(got) === JSON.stringify(want), `${JSON.stringify(got)}, wanted ${JSON.stringify(want)}`);

const cores = (given) => {
  if (window !== window.top) return;
  Object.defineProperty(navigator, 'userAgent', { get: () => 'Mozilla/5.0 (X11; Linux x86_64) Chrome/140' });
  const HOME = '/Users/x', APP = '/Users/x/app', WT = '/Users/x/.tazuna/worktrees/app/wt-one';
  // how long each thing takes, a folder whose core cannot start, one that is not trusted, git's answers, messages set for later
  const S = window.__S = { start: 60, read: 40, reply: 300, stop: 60, git: 300, fail: {}, untrusted: {}, unchecked: {}, answer: null, autos: [], choices: null, refuses: null, log: [], cores: {}, ...given };
  if (!sessionStorage.on) { sessionStorage.on = 1; localStorage.setItem('tazuna.setup', '1'); localStorage.setItem('tazuna.sidebar', 'full'); localStorage.setItem('tazuna.projects', JSON.stringify([APP, WT])); }
  const sec = () => Math.floor(Date.now() / 1000), u = (i, c, o) => ({ input: i, cache_write: 0, cache_read: c, output: o }), clone = (x) => JSON.parse(JSON.stringify(x));
  const end = (ok, stopped = false) => ({ kind: 'done', ok, secs: 3, turns: 1, cost: 0.01, usage: u(300, 0, 40), stopped }), talk = (q, a) => [{ kind: 'prompt', text: q }, { kind: 'text', text: a, live: false }, end(true)];
  // what is on the disk: the conversations, and the mode each was left in (src/continuity.rs `keep_mode`)
  const saved = { s1: { dir: APP, blocks: talk('Fix the retry test', 'It is fixed.') }, s2: { dir: APP, blocks: talk('Speed up the build', 'It is faster.') }, w1: { dir: WT, blocks: talk('Work in the worktree', 'Done there.') }, c1: { dir: HOME, blocks: talk('Names for a grey cat', 'Ash, Smoke, Pebble.') },
    s3: { dir: APP, blocks: [{ kind: 'prompt', text: 'Read the failing log' }, { kind: 'notice', text: 'API Error: 529 overloaded', error: true }, end(false)] } }, left = {};
  let ids = 0;
  const T = window.__TAURI_INTERNALS__ = { metadata: { currentWindow: { label: 'main' }, currentWebview: { label: 'main', windowLabel: 'main' } }, cbs: {}, n: 0, h: {},
    transformCallback(cb) { const id = ++this.n; this.cbs[id] = cb; return id; }, unregisterCallback(id) { delete this.cbs[id]; },
    emit(event, payload) { for (const id of [...(this.h[event] || [])]) this.cbs[id]?.({ event, id, payload: clone(payload) }); } };
  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener(event, id) { T.h[event] = (T.h[event] || []).filter((x) => x !== id); } };
  const on = (c) => S.cores[c.tid] === c, say = (c, msg, ms = 5) => setTimeout(() => { if (on(c)) T.emit('tazuna-view', { tid: c.tid, msg }); }, ms), rest = (c) => ['Ready', 'Done'].includes(c.activity);
  const view = (c) => { if (on(c)) T.emit('tazuna-view', { tid: c.tid, msg: { type: 'view', from: 0, model: c.model, effort: 'high', cwd: c.cwd, profile: c.cwd === HOME ? 'chat' : 'repo', mode: c.mode, cost: 0.01, usage: u(300, 0, 40), turns: 1, context: 9000, context_window: 200000, changes: [], edit_points: [], calls: [],
    blocks: c.blocks, activity: c.activity, session_id: c.session, limits: [36, 79], limits_at: sec(), limits_reset: sec() + 7200, balance: 1, untrusted: c.untrusted, unchecked: S.unchecked[c.cwd] ?? null, asking: null, stopping: !!c.stopping, compact: true } }); };
  const close = (c, ok, stopped, words) => { c.session ??= `new${++ids}`; c.blocks = [...c.blocks.filter((b) => !b.retry_at), ...(words ? [{ kind: 'text', text: words, live: false }] : []), end(ok, stopped)]; c.activity = 'Done'; c.stopping = false; saved[c.session] = { dir: c.cwd, blocks: c.blocks }; left[c.session] = c.mode; view(c); };
  const reply = (c, text) => { c.blocks = [...c.blocks, { kind: 'prompt', text }]; c.activity = 'Waiting'; view(c); const n = c.turn = (c.turn ?? 0) + 1;
    if (c.model === S.refuses) { setTimeout(() => { if (on(c) && c.turn === n) { c.session ??= `new${++ids}`; c.blocks = [...c.blocks, { kind: 'notice', text: 'OpenRouter is rate limiting this model: 2 tries failed', error: false, retry_at: Date.now() + 20000, tries: 2 }]; view(c); } }, 60); return; }
    setTimeout(() => { if (on(c) && c.turn === n) close(c, true, false, `Answer to “${text}”.`); }, S.reply); };
  const op = (c, m) => {
    const done = (more = {}) => say(c, { type: 'moved', ok: true, req: m.req, ...more }, 10);
    switch (m.op) {
      case 'resume': setTimeout(() => { const s = saved[m.id]; if (!on(c)) return; if (s) { Object.assign(c, { blocks: [...s.blocks], session: m.id, activity: 'Done', model: S.of?.[m.id] ?? c.model }); const was = left[m.id] || m.mode; if (m.mode != null && was && (was !== 'full' || m.mode === 'full')) c.mode = was; } T.emit('tazuna-view', { tid: c.tid, msg: { type: 'resumed', id: m.id } }); view(c); }, S.read); return;
      case 'allow_checks': delete S.unchecked[c.cwd]; view(c); return;
      case 'mode': c.mode = m.mode; if (c.session) left[c.session] = m.mode; view(c); return;
      case 'model': c.model = m.model ?? c.model; if (S.slow) { c.till = Date.now() + S.slow; setTimeout(() => { view(c); models(c); }, S.slow); } else { view(c); models(c); } return;
      case 'retry': { const p = c.blocks.findLast((b) => b.kind === 'prompt'); c.blocks = c.blocks.slice(0, c.blocks.lastIndexOf(p)); reply(c, p.text); return; }
      case 'sessions': say(c, { type: 'sessions', ...(m.removed ? { removed: true } : { pinned: [] }), dirs: m.dirs.map((dir) => ({ dir, folder: dir, projects: [], counts: {}, list: Object.entries(saved).filter(([, s]) => s.dir === dir && !!s.hidden === !!m.removed).map(([id, s], i) => ({ id, first: s.blocks[0].text, last_at: sec() - 60 * (i + 1), messages: 2, model: 'claude-opus-5-5' })) })) }); return;
      case 'models': setTimeout(() => models(c), Math.max(0, (c.till ?? 0) - Date.now())); return;
      case 'worktree_remove': say(c, { type: 'worktree_removed', path: m.path }, 60); return;
      case 'hide': if (saved[m.id]) saved[m.id].hidden = m.hidden ?? true; done(); return;
      case 'git': { const r = m.do === 'state' ? { ok: true, branch: 'fix/one', born: true, remote: 'origin', host: 'github.com', web: 'https://github.com/o/r', default: 'main', pushed: true, ahead: 0, behind: 0, commits: ['One'], under: '', dirty: 1, branches: ['main', 'fix/one'], writer: null } : S.answer; say(c, { type: 'git', req: m.req, do: m.do, ...r }, m.do === 'state' ? 5 : S.git); return; }
      case 'review': say(c, { type: 'review', scope: m.scope, turn: m.turn ?? null, base: null, prefix: '', text: 'diff --git a/src/a.ts b/src/a.ts\nindex 1111111..2222222 100644\n--- a/src/a.ts\n+++ b/src/a.ts\n@@ -1,3 +1,3 @@\n one\n-two\n+three\n four\n', files: [{ path: 'src/a.ts', added: 1, removed: 1 }], marks: { all: 'm1', staged: 'm0' }, staged: 0 }, 10); return;
      case 'automations': say(c, { type: 'automations', list: S.autos, closed: null }); return;
      case 'automation_remove': S.autos = S.autos.filter((a) => a.id !== m.id); done({ ids: [m.id] }); say(c, { type: 'automations', list: S.autos, closed: null }, 12); return;
      case 'setup': say(c, { type: 'setup', claude: S.noClaude ? null : '2.1.0', claude_login: S.noClaude ? null : true }); return;
      case 'pr': say(c, { type: 'pr', none: true, branch: 'fix/one' }); return;
      default: if (m.req != null) done();
    }
  };
  const models = (c) => say(c, { type: 'models', rebuild: null, choices: (S.choices ?? [{ model: 'claude-opus-5-5', label: 'Opus 5.5', place: 'Claude', provider: 'Claude', price: 'plan' }]).map((x) => ({ efforts: ['low', 'high'], effort: 'high', bench: '', why_not: null, key_env: null, url: null, ...x, current: x.model === c.model })) }, 8);
  const need = (tid) => { if (!S.cores[tid]) throw 'that conversation is not running'; return S.cores[tid]; };
  T.invoke = async (cmd, a = {}) => {
    if (cmd === 'plugin:event|listen') { (T.h[a.event] ??= []).push(a.handler); return a.handler; }
    if (/^(start|stop|send|interrupt|trust|leave|plugin:window\|close)$/.test(cmd) || (cmd === 'op' && /^(resume|allow_checks|mode|model|retry|git)$/.test(a.msg.op))) S.log.push([cmd === 'op' ? a.msg.op : cmd, cmd === 'op' ? a.msg : cmd === 'send' ? { text: a.text, mode: S.cores[a.tid]?.mode, model: S.cores[a.tid]?.model } : a, a.tid]);
    switch (cmd) {
      case 'start': { delete S.cores[a.tid]; const cwd = a.cwd ?? HOME; await new Promise((r) => setTimeout(r, S.start)); if (S.fail[cwd]) throw S.fail[cwd];
        const c = S.cores[a.tid] = { tid: a.tid, cwd, mode: 'auto', model: a.savedModel?.model ?? 'claude-opus-5-5', session: null, blocks: [], activity: 'Ready', untrusted: S.untrusted[cwd] ?? null }; setTimeout(() => view(c), 5); if (S.autos.length) say(c, { type: 'automations', list: S.autos, closed: null }, 12); return cwd; }
      case 'stop': delete S.cores[a.tid]; return null;
      case 'send': { const c = need(a.tid); if (!rest(c)) throw 'busy'; if (S.noClaude && /^claude/.test(c.model)) { S.log.push(['refused', a.text, a.tid]); say(c, { type: 'send_rejected', text: a.text, files: [] }); return null; } reply(c, a.text); return null; }
      case 'interrupt': { const c = need(a.tid); if (rest(c)) return null; c.turn++; c.stopping = true; view(c); setTimeout(() => { if (on(c) && c.stopping) close(c, false, true); }, S.stop); return null; }
      case 'trust': { const c = need(a.tid); delete S.untrusted[c.cwd]; return null; }
      case 'op': op(need(a.tid), a.msg); return null;
      case 'plugin:app|version': return '0.17.0';
      case 'git_branch': return 'fix/one';
      case 'open_in': return a.app ? null : ['files', 'terminal'];
      case 'cli_versions': case 'widgets_list': case 'copied_files': return [];
    }
    return null;
  };
  // a core that ends by itself: the shell says so
  S.die = (words) => { const c = Object.values(S.cores).find((c) => c.blocks.some((b) => b.text === words)); delete S.cores[c.tid]; T.emit('tazuna-exit', c.tid); };
};

async function open(browser, given = {}, { w = 1440, h = 900 } = {}) {
  const context = await browser.newContext({ viewport: { width: w, height: h } }); await context.addInitScript(cores, given);
  const p = await context.newPage(), errors = []; p.setDefaultTimeout(5000); p.on('pageerror', (e) => errors.push(String(e).split('\n')[0]));
  await p.goto(url); const box = p.getByRole('textbox', { name: 'Message', exact: true }), wait = (ms = 120) => p.waitForTimeout(ms), flat = (s) => s.replace(/\s+/g, ' ').trim();
  const until = async (f, ms = 4000) => { const to = Date.now() + ms; for (;;) { const v = await f(); if (v || Date.now() > to) return v; await wait(30); } };
  await box.waitFor(); await until(() => p.locator('aside a').count()); await wait(250);
  const row = (s) => p.locator('aside[aria-label=Conversations] a', { hasText: s }).first(), pill = p.locator('button[title^="Permission mode"]').first();
  const t = { p, box, wait, until, row, k: p.keyboard, flat, core: (f, a) => p.evaluate(f, a), text: async () => flat(await p.locator('main').innerText()),
    // (the start page names the last conversations too: which one is on screen, its header says, out of sight under Review too)
    title: async () => flat(await p.locator('main > header').evaluate((h) => h.innerText || h.textContent)),
    log: (what) => p.evaluate((what) => window.__S.log.filter((x) => x[0] === what).map((x) => x[1]), what), sent: async () => (await t.log('send')).map((m) => m.text),
    // to one of the list, until its messages are there; a message; a mode, and the one the pill says
    to: async (s) => { await row(s).click(); await until(() => p.evaluate((s) => Object.values(window.__S.cores).some((c) => c.blocks.some((b) => b.text === s)), s)); await until(() => pill.count()); await wait(150); }, send: async (s) => { await box.fill(s); await box.press('Enter'); await wait(60); },
    mode: async (n) => { await pill.click(); await p.getByRole('menuitemradio', { name: new RegExp(`^${n}`) }).click(); await wait(80); }, says: async () => flat(await pill.innerText().catch(() => '')).split(',')[0],
    toast: () => p.evaluate(() => [...document.querySelectorAll('.tz-float[role]')].map((x) => x.innerText.replace(/\s+/g, ' ').trim()).filter(Boolean).join(' ; ')),
    palette: async (s) => { await p.keyboard.press('Control+k'); await wait(200); await p.keyboard.type(s); await wait(200); await p.keyboard.press('Enter'); await wait(250); },
    done: async () => { check('no page errors', !errors.length, errors.slice(0, 3)); await context.close(); } };
  return t;
}
const ONE = 'Fix the retry test', TWO = 'Speed up the build', BAD = 'Read the failing log', DOWN = 'could not start tazuna app-server: Resource temporarily unavailable';

const OWN = { model: 'ink-large', label: 'Ink Large', place: 'Studio', provider: 'Studio', url: 'http://127.0.0.1:9/v1', key_env: 'K', price: '0 / 0 / 0', model_server: true };
const BILLED = { ...OWN, model: 'dear-1', label: 'Dear 1', place: 'Dear', provider: 'Dear', url: 'https://dear.example/v1', price: '3 / 0.3 / 15', model_server: undefined };
const OPUS = { model: 'claude-opus-5-5', label: 'Opus 5.5', place: 'Claude', provider: 'Claude', price: 'plan' };
const parts = {
  // Plan is a promise: a conversation keeps the mode you gave it, wherever you were meanwhile and whatever its core did
  async mode(b) {
    const t = await open(b, { start: 250 }); await t.to(ONE); same('it starts in auto', await t.says(), 'Auto'); await t.mode('Plan');
    await t.to(TWO); same('another has its own', await t.says(), 'Auto'); await t.row(ONE).click(); await t.wait(90); same('back: its page says Plan at once', await t.says(), 'Plan');
    await t.send('look at it, change nothing'); await t.until(async () => (await t.sent()).length); same('and a message goes in plan', (await t.log('send')).at(-1).mode, 'plan'); await t.until(async () => /Answer to “look/.test(await t.text())); same('it stays so', await t.says(), 'Plan');
    await t.core(() => window.__S.die('look at it, change nothing')); await t.wait(120); await t.send('go on'); await t.until(async () => (await t.sent()).length > 1); same('its core gone and started again: still plan', (await t.log('send')).at(-1).mode, 'plan');
    await t.until(async () => /Answer to “go on/.test(await t.text())); await t.mode('Full'); await t.to(TWO); await t.to(ONE); same('full, too, while the window is open', await t.says(), 'Full'); await t.done();
  },
  // sent with the core gone: in the order written, behind what waited already
  async order(b) {
    const t = await open(b, { start: 400 }); await t.to(ONE); await t.core((w) => window.__S.die(w), ONE); await t.wait(120); await t.send('first'); await t.send('second'); await t.until(async () => (await t.sent()).length > 1, 6000); same('two, one after the other', await t.sent(), ['first', 'second']); await t.done();
    const v = await open(b, { reply: 1500 }); await v.to(ONE); for (const s of ['working on it', 'waits one', 'waits two']) await v.send(s); await v.core(() => { window.__S.reply = 200; window.__S.die('working on it'); }); await v.wait(120); await v.send('written after');
    await v.until(async () => (await v.sent()).length > 3, 7000); same('behind those that waited', await v.sent(), ['working on it', 'waits one', 'waits two', 'written after']); await v.done();
  },
  // sent while its conversation opens: it goes once that is there, and is never out of sight or off the disk before
  async opening(b) {
    const t = await open(b, { start: 500 }); await t.row(BAD).click(); await t.wait(80); await t.send('try again'); await t.until(async () => (await t.sent()).length, 2500); same('after a reply that failed it goes all the same', await t.sent(), ['try again']); await t.done();
    const v = await open(b, { start: 1500 }); await v.row(ONE).click(); await v.wait(80); await v.send('an important message'); await v.wait(80); await v.p.reload(); await v.box.waitFor(); await v.until(() => v.p.locator('aside a').count()); await v.row(ONE).click(); await v.wait(300);
    same('the window gone in that moment: it is back in the box', await v.box.inputValue(), 'an important message'); await v.done();
    const f = await open(b, { start: 200, fail: { '/Users/x/app': DOWN } }); await f.row(ONE).click(); await f.wait(60); await f.send('an important message'); await f.until(async () => /could not start/.test(await f.text())); await f.core(() => { window.__S.fail = {}; });
    await f.row('Names for a grey cat').click(); await f.wait(500); await f.row(ONE).click(); await f.wait(200); const again = f.p.getByRole('button', { name: /Try again|Look again/ }); same('it could not start: its row has the same one, not a second', await again.count(), 1); await again.click().catch(() => {});
    await f.until(async () => (await f.sent()).length); same('and what you wrote goes', await f.sent(), ['an important message']); await f.done();
    // ⌘W shuts the conversation that opens, not the window
    const w = await open(b, { start: 700 }); await w.row(ONE).click(); await w.wait(80); await w.k.press('Control+w'); await w.wait(900); same('⌘W on one still opening', [(await w.log('plugin:window|close')).length, (await w.title()).includes(ONE)], [0, false]); await w.k.press('Control+w'); await w.wait(150); same('then the window', (await w.log('plugin:window|close')).length, 1); await w.done();
  },
  // Stop means stop: also the change of model asked for a moment before
  async stop(b) {
    const free = (model) => ({ model, label: model, place: 'OpenRouter', provider: 'OpenRouter', price: 'free', url: 'https://a', key_env: 'A' });
    const t = await open(b, { stop: 500, refuses: 'free-a', of: { s1: 'free-a' }, choices: [free('free-a'), free('free-b')] }); await t.to(ONE); await t.send('hello'); const use = t.p.getByRole('button', { name: /^Use .*, free$/ }); await use.waitFor(); await use.click(); await t.wait(80); await t.box.focus(); await t.k.press('Escape'); await t.wait(1100);
    same('no other model, nothing asked again', [(await t.log('model')).filter((m) => m.model === 'free-b').length, (await t.log('retry')).length], [0, 0]); check('and nothing says there is', /Stopped/.test(await t.text()) && !/Going on with|free-b high|Free B high/i.test(await t.text()), await t.text()); await t.done();
  },
  // Trust folder starts the core again with the folder's settings: the conversation stays, in its mode
  async trust(b) {
    const t = await open(b, { reply: 700, untrusted: { '/Users/x/app': 'hooks in .claude/settings.json' } }), trust = t.p.getByRole('button', { name: 'Trust folder' }); await t.p.locator('aside button[title="~/app"]').click(); await t.wait(500); await t.mode('Plan'); await t.send('add a login page'); await t.wait(150);
    same('not under a reply', await trust.isDisabled(), true); await t.until(async () => /Answer to “add/.test(await t.text())); await trust.click(); await t.wait(700); check('what was said is still there', /add a login page.*Answer to “add/.test(await t.text()) && !(await trust.count()), await t.text());
    await t.send('now style it'); await t.wait(150); same('it goes on, in the same mode', [(await t.log('resume')).length, (await t.log('send')).at(-1)], [1, { text: 'now style it', mode: 'plan', model: 'claude-opus-5-5' }]); await t.done();
    const v = await open(b, { untrusted: { '/Users/x/app': 'hooks' } }); await v.p.locator('aside button[title="~/app"]').click(); await v.wait(500); await v.mode('Plan'); await v.p.getByRole('button', { name: 'Trust folder' }).click(); await v.wait(500); await v.send('begin'); await v.wait(150); same('nothing said yet: the mode picked stays', (await v.log('send')).at(-1)?.mode, 'plan'); await v.done();
  },
  // a folder tazuna is new in: its checks wait, said once and quietly; a yes is told to the core and starts nothing again
  async checks(b) {
    const APP = '/Users/x/app', WAITS = { [APP]: 'npm run typecheck, npm test' }, go = async (given) => { const t = await open(b, given); await t.p.locator('aside button[title="~/app"]').click(); await t.wait(500); return [t, t.p.getByRole('button', { name: 'Allow checks' })]; };
    const [t, allow] = await go({ unchecked: WAITS }); check('it says what waits', /new in this folder.*\(npm run typecheck, npm test\)/.test(await t.text()), await t.text()); if (process.env.SHOT) await t.p.screenshot({ path: `${process.env.SHOT}-${engine}.png` });
    const starts = (await t.log('start')).length; await allow.click(); await t.wait(150); same('allowed: gone, told once, nothing started again', [await allow.count(), (await t.log('allow_checks')).length, (await t.log('start')).length - starts], [0, 1, 0]); await t.done();
    const [v, later] = await go({ unchecked: WAITS }); await v.p.getByRole('button', { name: 'Not now' }).click(); await v.wait(100); same('not now: gone, nothing told', [await later.count(), (await v.log('allow_checks')).length], [0, 0]); await v.send('hello'); await v.until(async () => /Answer to “hello/.test(await v.text())); same('and it stays away', await later.count(), 0); await v.done();
    const [u, both] = await go({ unchecked: WAITS, untrusted: { [APP]: 'hooks' } }); same('trust is the larger question, and the only one', [await both.count(), await u.p.getByRole('button', { name: 'Trust folder' }).count()], [0, 1]); await u.done();
  },
  // a snackbar keeps over what stands above the message box: "Claude Code … is out" lay on the notice that names the folder
  // whose settings run code (review 56)
  async notice(b) {
    for (const [w, h] of [[1440, 900], [1100, 640]]) for (const at of ['start page', 'conversation']) {
      const t = await open(b, { untrusted: { '/Users/x/app': 'hooks in .claude/settings.json' } }, { w, h }), trust = t.p.getByRole('button', { name: 'Trust folder' }), n = `${at} ${w}x${h}`;
      if (at === 'conversation') await t.to(ONE); else { await t.p.locator('aside button[title="~/app"]').click(); await t.wait(500); }
      await trust.waitFor(); await t.row(TWO).click({ button: 'right' }); await t.p.getByRole('menuitem', { name: /^Remove/ }).last().click(); await t.p.locator('aside button', { hasText: /^Remove$/ }).first().click(); await t.until(async () => /Undo/.test(await t.toast())); await t.wait(700);
      const [over, seen] = await t.core(() => { const at = (e) => e.getBoundingClientRect(), s = at([...document.querySelectorAll('.tz-float[role]')].find((e) => /Undo/.test(e.innerText))), n = at([...document.querySelectorAll('main button')].find((e) => e.innerText === 'Trust folder').parentElement);
        return [Math.round(n.top - s.bottom), s.top >= 0 && s.left >= 0 && s.right <= innerWidth]; });
      check(`${n}: the snackbar is over the notice`, over >= 4 && over < 40 && seen, `${over} px between them`); await t.done();
    }
  },
  // no Claude, and no model ever picked: the window picks a new conversation's once it has the list. A message sent before
  // that waits for it (it came back to the box without a word; review 56), but not for one that bills
  async first(b) {
    for (const start of [60, 900]) {
      const t = await open(b, { noClaude: true, choices: [OWN], start }); await t.until(async () => (await t.log('model')).length); await t.p.locator('aside button[title="~/app"]').click(); await t.wait(30); await t.box.fill('add a login page'); await t.box.press('Enter');
      const back = []; for (let i = 0; i < 12; i++) { back.push(await t.box.inputValue().catch(() => '')); await t.wait(40); }
      await t.until(async () => /Answer to “add a login page”/.test(await t.text())); same(`core up in ${start} ms: it goes once, on the model picked, and never comes back`, [await t.log('refused'), (await t.log('send')).map((m) => [m.text, m.model]), back.filter(Boolean)], [[], [['add a login page', 'ink-large']], []]); await t.done();
    }
    for (const [n, c, ok] of [['on a plan you are signed in to', { ...BILLED, price: 'plan', key_env: 'TAZUNA_SIGNIN_DEAR' }], ['one that bills, agreed to before', BILLED, BILLED.price], ['one that bills, dearer since you agreed', BILLED, '1 / 0.1 / 5']]) {
      const t = await open(b, { noClaude: true, choices: [c], start: 600 }); if (ok) await t.p.evaluate((ok) => localStorage.setItem('tazuna.paid-ok.dear-1|https://dear.example/v1', ok), ok); await t.until(async () => (await t.log('model')).length); await t.p.locator('aside button[title="~/app"]').click(); await t.wait(30); await t.box.fill('add a login page'); await t.box.press('Enter');
      const no = ok && ok !== BILLED.price; await t.until(async () => (await t.log('send')).length || /Not sent/.test(await t.toast())); same(`${n}: ${no ? 'seen first' : 'goes along'}`, [(await t.log('send')).map((m) => [m.text, m.model]), /Not sent/.test(await t.toast())], no ? [[], true] : [[['add a login page', 'dear-1']], false]); await t.done();
    }
    // as the window opens again, before it has read whether Claude is there; and with Claude there, in the first start ever
    for (const noClaude of [true, false]) {
      const w = await open(b, { noClaude, choices: noClaude ? [OWN] : [OPUS, OWN], start: 300 }); if (noClaude) { await w.until(async () => (await w.log('model')).length); await w.p.reload(); } await w.box.waitFor(); await w.box.fill('add a login page'); await w.box.press('Enter');
      const at = Date.now(); await w.until(async () => /Answer to “add a login page”/.test(await w.text())); same(noClaude ? 'as the window opens again: it goes once, on the model picked' : 'with Claude there, in the first start ever: it goes to Claude, without a wait to notice', [await w.log('refused'), (await w.log('send')).map((m) => [m.text, m.model]), await w.box.inputValue(), Date.now() - at < 3000], [[], [['add a login page', noClaude ? 'ink-large' : 'claude-opus-5-5']], '', true]); await w.done();
    }
    const n = await open(b, { noClaude: true, choices: [] }); await n.p.locator('aside button[title="~/app"]').click(); await n.wait(30); await n.box.fill('add a login page'); await n.box.press('Enter'); await n.until(async () => (await n.log('refused')).length); same('no model at all: the core says so, as before', [(await n.log('refused')).length, await n.until(() => n.box.inputValue())], [1, 'add a login page']); await n.done();
  },
  // the one the window picked bills: asked about first, before it is picked, right after it, and once the window knows it
  async bills(b) {
    for (const [start, ms] of [[600, 30], [60, 60], [60, 90], [60, 120], [60, 900]]) {
      const d = await open(b, { noClaude: true, choices: [BILLED], start }), n = `one that bills, ${ms} ms after a click, core up in ${start}`; await d.until(async () => (await d.log('model')).length); await d.p.locator('aside button[title="~/app"]').click(); await d.wait(ms); await d.box.fill('add a login page'); await d.box.press('Enter');
      const asks = async () => /a paid API/.test(await d.text()); await d.until(async () => /Not sent/.test(await d.toast()) || await asks()); same(`${n}: not sent before it was asked`, await d.log('send'), []);
      if (!(await asks())) { same(`${n}: back in the box`, await d.box.inputValue(), 'add a login page'); await d.until(async () => /with Dear 1/.test(await d.text())); await d.wait(250); await d.box.press('Enter'); await d.until(asks); }
      await d.p.locator('main').getByRole('button', { name: 'Send', exact: true }).filter({ hasText: 'Send' }).click(); await d.until(async () => (await d.log('send')).length); same(`${n}: goes once agreed to`, (await d.log('send')).map((m) => [m.text, m.model]), [['add a login page', 'dear-1']]); await d.done();
    }
  },
  // with Claude there: one that bills picked by hand and sent to at once (its core takes a moment to switch), and one
  // picked in another conversation, which this new one starts on, sent to before its core is up
  async picked(b) {
    for (const later of [false, true]) {
      const h = await open(b, { choices: [OPUS, BILLED], start: 600, slow: 700 }), n = later ? 'picked elsewhere, new conversation' : 'picked by hand'; await h.p.locator('aside button[title="~/app"]').click(); await h.wait(1000);
      await h.p.locator('main').getByRole('button', { name: /Opus 5\.5/ }).first().click(); await h.wait(250); await h.p.keyboard.type('dear'); await h.wait(150); await h.p.keyboard.press('Enter'); await h.until(async () => (await h.log('model')).length);
      if (later) { await h.wait(1200); await h.p.locator('aside button[title="~/app"]').click(); await h.wait(60); }
      const asks = async () => /a paid API/.test(await h.text()); await h.box.fill('add a login page'); await h.box.press('Enter'); await h.until(async () => await asks() || /Not sent/.test(await h.toast()) || (await h.log('send')).length); same(`${n}: asked about before it is sent`, [(await h.log('send')).map((m) => [m.text, m.model]), await asks() || /Not sent/.test(await h.toast())], [[], true]); await h.done();
    }
  },
  // a worktree removed from a conversation in it: another takes its place, or a new one that sends
  async worktree(b) {
    const gone = async (t) => { await t.palette('Remove this worktree'); await t.p.getByRole('button', { name: 'Remove', exact: true }).last().click(); await t.wait(600); };
    const t = await open(b); await t.to('Work in the worktree'); await gone(t); await t.send('make the header blue'); await t.wait(200); same('the words go', [await t.sent(), await t.box.inputValue()], [['make the header blue'], '']); await t.done();
    const v = await open(b, { reply: 60000 }); await v.to(ONE); await v.send('a long job'); await v.to('Work in the worktree'); await gone(v); check('the one open before it takes its place', /a long job/.test(await v.text()), await v.text()); await v.done();
  },
  // a commit in a conversation out of sight: refused, Show opens it with its box; closed by hand, its reply ends at once and
  // its core once the commit is done
  async git(b) {
    const commit = async (t) => { await t.palette('Commit'); const f = t.p.getByRole('textbox', { name: 'What changed, and why' }); await f.fill('Fix the retry'); await t.wait(120); await f.press('Control+Enter'); await t.wait(150); };
    const t = await open(b, { git: 700, answer: { ok: false, why: 'hook', error: 'The check of this project refused the commit.', output: 'lint failed' } }); await t.to(ONE); await commit(t); await t.to(TWO); await t.p.getByRole('button', { name: 'Show', exact: true }).click(); await t.wait(500);
    same('Show: its conversation, and the box that says why', [(await t.title()).includes(ONE), await t.p.locator('[data-commit]').count(), /refused the commit/.test(await t.text())], [true, 1, true]); await t.done();
    const v = await open(b, { git: 1500, reply: 60000, answer: { ok: true, id: 'abc1234', n: 1, branch: 'fix/one', undo: true } }); await v.to(ONE); await v.send('a long job'); await commit(v); await v.to(TWO); const tid = await v.core((w) => Object.values(window.__S.cores).find((c) => c.blocks.some((b) => b.text === w)).tid, 'a long job');
    await v.row(ONE).hover(); await v.p.getByRole('button', { name: new RegExp(`^Close ${ONE}`) }).first().click(); await v.wait(150); await v.p.locator('aside').getByRole('button', { name: /^Stop/ }).first().click(); await v.wait(300);
    const at = () => v.core((tid) => [window.__S.log.some((x) => x[0] === 'interrupt' && x[2] === tid), !!window.__S.cores[tid]], tid); same('its reply is stopped, its commit goes on', await at(), [true, true]); await v.until(async () => !(await at())[1]); same('and then its core ends', (await at())[1], false); await v.done();
  },
  // words that come back into the box stand behind what you were writing
  async back(b) {
    const later = { id: 'a1', name: 'Look at the logs', prompt: 'Look at the logs again', dir: '/Users/x/app', url: null, key_env: null, talk: { id: 's1', title: ONE }, when: { kind: 'once', at: Date.now() / 1000 + 7200 }, only_if: null, may: 'auto', model: 'claude-opus-5-5', effort: 'high', on: true, runs: [], next: Date.now() / 1000 + 7200, month: { runs: 0, skipped: 0, cost: 0 } };
    const t = await open(b, { autos: [later] }); await t.to(ONE); await t.box.fill('a long message I was writing'); await t.wait(100); await t.p.getByRole('button', { name: 'Take back' }).click(); await t.wait(300); same('both are there', await t.box.inputValue(), 'a long message I was writing\n\nLook at the logs again'); await t.done();
  },
  // a window under 1000 px: the sidebar is a sheet over it, and its rows' menus and "Undo" lie on that
  async narrow(b) {
    const t = await open(b, {}, { w: 980 }), on = (l) => l.evaluate((e) => { const r = e.getBoundingClientRect(), at = document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2); return e === at || e.contains(at); }); await t.k.press('Control+b'); await t.wait(400);
    await t.row(ONE).click({ button: 'right' }); await t.wait(300); same('its menu is in front', await on(t.p.getByRole('menuitem', { name: 'Rename', exact: true })), true); await t.p.getByRole('menuitem', { name: /^Remove/ }).click(); await t.p.locator('aside').getByRole('button', { name: 'Remove', exact: true }).click(); await t.wait(600);
    const undo = t.p.getByRole('button', { name: 'Undo', exact: true }); same('and Undo can be pressed', [await undo.count(), await on(undo.first()).catch(() => false)], [1, true]); await undo.first().click(); await t.wait(400); same('it is back', await t.row(ONE).count(), 1);
    await t.k.press('Escape'); await t.wait(300); same('Esc shuts the sheet', await t.p.evaluate(() => !!document.querySelector('dialog[open]')), false); await t.done();
  },
};

(async () => {
  const browser = await require(process.env.PW || 'playwright')[engine].launch();
  try { for (const [name, run] of Object.entries(parts)) if (!only || only.includes(name)) await run(browser).catch((e) => check(`${name} ran to its end`, false, String(e).split('\n').slice(0, 4).join(' '))); }
  finally { await browser.close(); }
  console.log(`${engine}: ${results.filter(Boolean).length}/${results.length} checks of what becomes of a conversation`); process.exit(results.every(Boolean) ? 0 : 1);
})();
