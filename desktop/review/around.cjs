// What stands around a conversation (design review 55) on a built desktop with a stand-in for the core and the shell: the
// question before the window closes, the keys to get around, the sidebar, the terminal along the foot, the start page's
// sentence and the way from it into a conversation, a free model that keeps being refused, where a message stands, the
// review's last steps (commit, push, pull request) and a receipt as a picture. No model and no shell is needed; under a
// minute an engine. What the core does with a real repository is in src/changes/commit.rs's tests.
//   PW=playwright ENGINE=webkit node review/around.cjs http://127.0.0.1:1420
const fs = require('node:fs'), path = require('node:path');
const url = process.argv[2], engine = process.env.ENGINE || 'chromium', only = process.env.ONLY ? process.env.ONLY.split(',') : null;
const results = [];
const check = (name, pass, detail = '') => { results.push(!!pass); if (!pass) console.log(`FAIL ${engine}: ${name}: ${typeof detail === 'string' ? detail : JSON.stringify(detail)}`); };
const same = (name, got, want) => check(name, JSON.stringify(got) === JSON.stringify(want), `${JSON.stringify(got)}, wanted ${JSON.stringify(want)}`);
const LINUX = 'Mozilla/5.0 (X11; Linux x86_64) Chrome/140', MAC = 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15';

// what the window asks for, kept in `log`; views as they come; the answers a check gives: a repository (`review`, `git`),
// the save dialog's place, a clipboard that refuses
const shell = `(() => { if (window !== window.top) return;
  const T = window.__TAURI_INTERNALS__, inv = T.invoke.bind(T), emit = T.emit.bind(T), S = window.__A = { log: [], views: {}, review: null, git: null, place: null, refuse: false };
  T.emit = (ev, p) => { if (ev === "tazuna-view" && p?.msg?.type === "view") S.views[p.tid] = p.msg; return emit(ev, p); };
  S.change = (words, f) => { const [tid, v] = Object.entries(S.views).filter(([, v]) => v.blocks.some((b) => b.kind === "prompt" && b.text.includes(words))).pop(); const n = f(structuredClone(v)); n.from = 0; T.emit("tazuna-view", { tid, msg: n }); };
  S.end = (words) => S.change(words, (v) => { const u = { input: 1, cache_write: 0, cache_read: 1, output: 1 }; v.activity = "Done"; v.asking = null; v.blocks = v.blocks.map((b) => ({ ...b, running: false }));
    v.blocks.push({ kind: "done", ok: true, stopped: false, secs: 12, turns: 2, cost: 0.05, usage: u, run_cost: 0.01, run_usage: u, model: "claude-opus-5-5", plan: false, provider: null, price_m: null }); return v; });
  S.update = null; S.did = () => S.git ? S.log.filter(([c, a]) => c === "op" && a.msg.op === "git").map(([, a]) => a.msg) : [];
  T.invoke = async (c, a, o) => {
    if (c === "copy_picture" || c === "save_picture") { S.log.push([c, { bytes: a.length, png: String.fromCharCode(...a.slice(1, 4)), name: o?.headers?.["x-name"] }]); if (S.refuse) throw "the clipboard did not take it"; return c === "save_picture" ? S.place : null; }
    S.log.push([c, a]);
    const m = a?.msg, say = (msg, ms = 5) => setTimeout(() => emit("tazuna-view", { tid: a.tid, msg }), ms);
    if (c === "op" && m.op === "review" && !m.path && S.review) { say({ type: "review", scope: m.scope, turn: m.turn ?? null, file: m.file ?? null, base: m.scope === "branch" ? "main" : null, prefix: "", ...S.review }); return null; }
    if (S.update && /^update_/.test(c)) return c === "update_check" ? S.update : null;
    if (c === "op" && m.op === "mode" && S.views[a.tid]) { say({ ...S.views[a.tid], from: 0, mode: m.mode }); return null; }
    if (c === "op" && m.op === "git" && S.git) { const r = S.git(m); if (r) { const { line, wait, ...rest } = r; if (line) say({ type: "git_said", req: m.req, line }); say({ type: "git", req: m.req, do: m.do, ...rest }, wait ?? 15); } return null; }
    return inv(c, a, o);
  };
})()`;

async function open(browser, { w = 1440, h = 900, theme = 'light', ua = LINUX, row, init = '', store = {}, motion = 'no-preference' } = {}) {
  const context = await browser.newContext({ viewport: { width: w, height: h }, colorScheme: theme, reducedMotion: motion });
  await context.addInitScript((ua) => { const d = Object.defineProperty; d(navigator, 'userAgent', { get: () => ua }); Object.defineProperty = (o, k, v) => (o === navigator && k === 'userAgent' ? o : d(o, k, v)); }, ua);
  await context.addInitScript((s) => { if (window !== window.top || sessionStorage.on) return; sessionStorage.on = 1; for (const [k, v] of Object.entries(s)) localStorage.setItem(k, v); }, store);
  await context.addInitScript(fs.readFileSync(path.join(__dirname, 'mock.js'), 'utf8')); await context.addInitScript(shell); if (init) await context.addInitScript(init);
  const p = await context.newPage(), errors = []; p.setDefaultTimeout(6000);
  p.on('pageerror', (e) => errors.push(String(e).split('\n')[0])); p.on('console', (m) => { if (m.type() === 'error' && !/Failed to load resource/.test(m.text())) errors.push(m.text().slice(0, 300)); });
  await p.goto(url);
  const wait = (ms = 120) => p.waitForTimeout(ms), list = (s) => p.locator('aside a', { hasText: s }).first(), box = p.getByRole('textbox', { name: 'Message', exact: true });
  const until = async (f, ms = 4000) => { const end = Date.now() + ms; for (;;) { const v = await f(); if (v || Date.now() > end) return v; await wait(30); } };
  await box.waitFor(); await wait(700); if (row) { await list(row).click(); await wait(600); }
  const flat = (s) => s.replace(/\s+/g, ' ').trim();
  return { p, wait, list, box, until, errors, k: p.keyboard, m: p.mouse, context, flat,
    core: (f, a) => p.evaluate(f, a), log: (cmd) => p.evaluate((c) => window.__A.log.filter((x) => x[0] === c).map((x) => x[1]), cmd),
    ops: (op) => p.evaluate((op) => window.__A.log.filter((x) => x[0] === 'op' && x[1].msg.op === op).map((x) => x[1].msg), op),
    text: async (l = p.locator('main')) => flat(await l.innerText()), title: async () => flat(await p.locator('main > header h1').first().textContent()),
    rect: (s) => p.locator(s).first().evaluate((e) => { const r = e.getBoundingClientRect(); return { x: Math.round(r.left), y: Math.round(r.top), w: Math.round(r.width), h: Math.round(r.height) }; }),
    at: () => p.evaluate(() => { const a = document.activeElement; return a?.getAttribute('aria-label') || a?.innerText?.trim().slice(0, 40) || a?.tagName; }),
    // what every frame of the next `ms` shows, each only where it is another than the one before
    film: (f, ms = 1200) => p.evaluate(([f, ms]) => { const see = eval(f), T = (window.__film = []), t0 = performance.now(); let last = ''; const go = () => { const s = JSON.stringify(see()); if (s !== last) T.push(JSON.parse(last = s)); if (performance.now() - t0 < ms) requestAnimationFrame(go); }; go(); }, [f, ms]),
    seen: () => p.evaluate(() => window.__film),
    toast: () => p.evaluate(() => [...document.querySelectorAll('.tz-float[role]')].map((x) => x.innerText.replace(/\s+/g, ' ').trim()).filter(Boolean).join(' ; ')),
    done: async () => { check('no page errors', !errors.length, errors.slice(0, 3)); await context.close(); } };
}
const LIVE = 'The retry test fails on CI', ASKS = 'Bump the TLS library';

/** The window is one ground (the look since the dots), not sheets on a desk. */
const ground = (t) => t.core(() => !!document.querySelector('[data-quiet]'));
const tests = {
  // the red button, ⌘W and ⌘Q: nothing runs, no word; a reply runs, it asks, and each answer does what it says
  async leave(b) {
    const t = await open(b), busy = async () => (await t.log('busy')).at(-1)?.on ?? false, press = async () => { await t.core(() => window.__TAURI_INTERNALS__.emit('leaving', 1)); await t.wait(200); };
    const card = t.p.getByRole('alertdialog'), said = async () => (await t.log('leave')).map((a) => a.close);
    same('nothing runs: the shell need not ask', await busy(), false);
    await t.list('Fix the flaky retry test').click(); await t.until(busy); same('a reply runs: it is told', await busy(), true);
    await press(); check('it asks, and names what would stop', /^Close tazuna\? This is still running and stops with the window\. The conversation keeps everything up to there\. .*working \d+ s Close now Close when it is done Keep it open$/.test(await t.text(card)), await t.text(card));
    same('the window waits, the keyboard on the way out of it', [await said(), await t.at()], [[false], 'Keep it open']);
    await t.k.press('Escape'); await t.wait(200); same('Esc keeps it', [await card.count(), await said()], [0, [false]]);
    await press(); same('it lies over all of the window, the status bar too', await t.core(() => [[20, 20], [20, 886], [1420, 886], [700, 860]].every(([x, y]) => !document.elementFromPoint(x, y).closest('footer, aside, main'))), true);
    await t.m.click(20, 886); await t.wait(200); same('and so does a press beside it', await card.count(), 0);
    // one more that waits for an answer: both are named, the one that asks says so
    await t.list(ASKS).click(); await t.wait(500); await press(); check('each by its name', /These are still running and stop with the window\. Conversations keep .*waits for your answer/.test(await t.text(card)) && await card.locator('li').count() === 2, await t.text(card));
    await card.getByRole('button', { name: 'Close when it is done' }).or(card.getByRole('button', { name: 'Close when they are done' })).click(); await t.wait(200);
    check('it waits, and says so', /closes when/i.test(await t.toast()) && !(await card.count()), await t.toast());
    await t.p.locator('.tz-float').getByRole('button', { name: 'Keep it open' }).click(); await t.wait(250); check('Keep it open takes that back', !/closes when/i.test(await t.toast()), await t.toast());
    await t.core(([a]) => window.__A.change(a, (v) => ({ ...v, activity: 'Done', asking: null, blocks: [...v.blocks.map((x) => ({ ...x, running: false })), { kind: 'done', ok: true, stopped: false, secs: 2, turns: 1, cost: 0, usage: { input: 1, cache_write: 0, cache_read: 1, output: 1 } }] })), [ASKS]); await t.wait(250);
    const n = (await said()).length; await t.core((w) => window.__A.end(w), LIVE); await t.wait(500); same('taken back: the end of the reply closes nothing', (await said()).slice(n), []);
    same('nothing runs any more: it is told that too', await t.until(async () => !(await busy())), true);
    await t.done();
    const u = await open(b, { row: 'Fix the flaky retry test' }), q = u.p.getByRole('alertdialog'); const ask = async () => { await u.core(() => window.__TAURI_INTERNALS__.emit('leaving', 1)); await u.wait(200); };
    await ask(); await q.getByRole('button', { name: 'Close when it is done' }).click(); await u.wait(150); await u.core((w) => window.__A.end(w), LIVE);
    same('the reply is done: it closes', await u.until(async () => (await u.log('leave')).at(-1)?.close === true), true); await u.done();
    const v = await open(b, { row: 'Fix the flaky retry test' }); await v.core(() => window.__TAURI_INTERNALS__.emit('leaving', 1)); await v.wait(200); await v.p.getByRole('button', { name: 'Close now' }).click(); await v.wait(100); same('Close now', (await v.log('leave')).at(-1), { close: true }); await v.done();
  },
  // the sidebar, the next conversation, the nth, and what ⌘W shuts first
  async keys(b) {
    const t = await open(b, { row: 'Fix the flaky retry test' }), main = () => t.rect('main'), M = 'Control';
    const x0 = (await main()).x; await t.k.press(`${M}+b`); await t.wait(400); same('the sidebar hides: the sheet has the window', (await main()).x, await ground(t) ? 18 : 8);
    await t.p.locator('[data-side-show]').click(); await t.wait(400); same('its button in the header has it back', (await main()).x, x0);
    const edge = await t.rect("[role=separator][aria-label='Width of the sidebar']"); await t.m.move(edge.x + edge.w - 1, 420); await t.m.down(); await t.m.move(edge.x + 40, 420, { steps: 3 }); await t.m.move(332, 420, { steps: 4 }); await t.wait(60); await t.m.up(); await t.wait(150);
    check('dragged wider', Math.abs((await main()).x - 332) <= 3, await main()); await t.p.reload(); await t.box.waitFor(); await t.wait(500); check('and so after a restart', Math.abs((await main()).x - 332) <= 3, await main());
    await t.p.locator("[role=separator][aria-label='Width of the sidebar']").dblclick({ position: { x: 5, y: 400 } }); await t.wait(300); same('a double click: as it was', (await main()).x, x0);
    await t.list('Fix the flaky retry test').click(); await t.wait(600); const one = await t.title();
    await t.k.press('Control+Tab'); await t.wait(600); const two = await t.title(); await t.k.press('Control+Shift+Tab'); await t.wait(600); check('the next one and back', two !== one && await t.title() === one, [one, two, await t.title()]);
    await t.k.down(M); await t.wait(650); const nth = await t.p.locator('.tz-nth:visible').allInnerTexts(); check('their numbers while the key is held', nth.length >= 3 && /1$/.test(nth[0]) && /9$|\d$/.test(nth.at(-1)), nth);
    await t.k.press('2'); await t.k.up(M); await t.wait(600); const second = await t.title(); await t.k.press(`${M}+1`); await t.wait(600); check('the second, the first', second !== await t.title(), [second, await t.title()]); same('no number once it is let go', await t.p.locator('.tz-nth:visible').count(), 0);
    // the shortcuts' sheet names them; ⌘W shuts the sheet, then the conversation, then the window
    await t.k.press(`${M}+/`); await t.wait(300); const sheet = t.p.getByRole('dialog').first(); for (const w of ['Sidebar', 'Next, previous', 'Terminal']) check(`the sheet has “${w}”`, new RegExp(w, 'i').test(await t.text(sheet)), await t.text(sheet));
    await t.k.press(`${M}+w`); await t.wait(400); same('the sheet first', [await t.p.locator('[role=dialog]:not(.tz-out)').count(), (await t.log('leave')).length], [0, 0]);
    const was = await t.title(); await t.k.press(`${M}+w`); await t.wait(700); const now = await t.title(); check('then the conversation', was !== now && !(await t.log('leave')).length, [was, now]);
    await t.done();
  },
  // the terminal along the foot, as wide as the conversation; its button moves it into the work panel and back
  async terminal(b) {
    const t = await open(b, { row: 'Fix the flaky retry test' }), term = t.p.locator('[data-term]'), M = 'Control';
    await t.k.press(`${M}+j`); await t.wait(900); const m = await t.rect('main'), r = await t.rect('[data-term] section'); const wide = await ground(t) ? await t.rect('[data-composer]') : m; check('at the foot, as wide as the sheet (on one ground: as the message box)', Math.abs(r.w - wide.w) <= 1 && Math.abs(r.x - wide.x) <= 1 && r.h === 280 && r.y > m.y + m.h - 1, [r, wide]);
    same('the keyboard is in it', await t.core(() => !!document.activeElement?.closest('.xterm')), true);
    await t.k.press('Control+`'); await t.wait(500); check('put away: the keyboard in the box, the sheet whole', await t.at() === 'Message' && (await t.rect('main')).h > 800, [await t.at(), await t.rect('main')]);
    // what runs in it goes on out of sight, and its end moves nothing (its tab's new name was brought into view, the whole
    // window with it)
    const inIt = () => t.core(() => !!document.activeElement?.closest('.xterm')), place = () => t.core(() => ['main', 'aside', '[data-composer]'].map((s) => Math.round(document.querySelector(s).getBoundingClientRect().top)));
    const stood = await place(), run = async (name) => { await t.core((n) => window.__TERM__.busy(window.__TERM__.ids()[0], n), name); await t.wait(250); };
    await run('npm'); await run(''); same('a command that ends while it is away: the window stands still', await place(), stood);
    await t.k.press(`${M}+j`); await t.wait(500); same('and back: the same one, the keyboard in it', [await term.getByRole('tab').count(), await inIt()], [1, true]);
    await t.p.getByRole('button', { name: 'Move it to the work panel' }).click(); await t.wait(700); same('moved to the panel', [await t.p.locator('#tz-panel-term .xterm').count(), await term.count()], [1, 0]);
    await t.p.getByRole('button', { name: 'Move it under the conversation' }).click(); await t.wait(700); same('and back under', [await t.p.locator('#tz-panel-term .xterm').count(), await term.locator('.xterm').count()], [0, 1]);
    // its scrollbar is the app's, not the library's grey block
    same('a scrollbar as the others', await t.core(() => { const s = document.querySelector('.xterm .scrollbar.vertical > .slider'), a = getComputedStyle(s, '::after'); return [getComputedStyle(s).backgroundColor, a.width, a.borderRadius]; }), ['rgba(0, 0, 0, 0)', '7px', '999px']);
    // its upper edge: dragged, kept
    const e = await t.rect("[data-term] [role=separator]"); await t.m.move(700, e.y + e.h / 2); await t.m.down(); await t.m.move(700, e.y - 60, { steps: 4 }); await t.m.move(700, e.y - 100, { steps: 3 }); await t.m.up(); await t.wait(200); const tall = (await t.rect('[data-term] section')).h; check('dragged taller', tall > 350 && tall < 400, tall);
    for (const [w, h] of [[960, 640], [700, 560], [1440, 480]]) { await t.p.setViewportSize({ width: w, height: h }); await t.wait(400); const over = await t.core(() => [document.documentElement.scrollWidth - innerWidth, document.documentElement.scrollHeight - innerHeight]); check(`${w}×${h}: nothing past the window, the box in sight`, over.every((n) => n <= 0) && await t.box.isVisible() && (await t.rect('textarea[aria-label=Message]')).h > 15, over); }
    await t.done();
  },
  // a part that throws stops alone: what can be shut shuts and says so, a conversation says it in its place, and where all of
  // it goes there is a page with a way back, not a black window
  async nets(b) {
    const t = await open(b, { row: 'Fix the flaky retry test' }), alert = t.p.locator('main [role=alert]'), stopped = t.p.getByRole('button', { name: 'Load it again' }), errs = t.errors.length;
    await t.p.route('**/ReceiptPicture-*.js', (r) => r.abort()); await t.core((w) => window.__A.end(w), LIVE); await t.wait(400);
    await t.p.locator('main button[title^="The receipt:"]').last().click(); await t.wait(400); await t.p.getByRole('button', { name: /As a picture/ }).last().click(); await t.until(async () => /stopped working/.test(await t.toast()));
    check('a piece that is not there: said, and shut', /The receipt’s picture stopped working and was closed\. Your conversation is as it was\./.test(await t.toast()) && await t.box.isVisible() && !(await stopped.count()), await t.toast());
    // a page that throws as it opens, and opens once it does not
    await t.core(() => { const get = Storage.prototype.getItem; window.__get = get; Storage.prototype.getItem = function (k) { if (k === 'tazuna.review.split') throw new Error('no'); return get.call(this, k); }; });
    const review = t.p.locator('section[aria-label="Review changes"]'), press = async () => { await t.p.locator('button:has-text("Review")').first().click(); await t.wait(500); };
    await press(); check('a page: the same', /Review stopped working and was closed/.test(await t.toast()) && !(await review.count()) && await t.box.isVisible(), [await t.toast(), await review.count()]);
    await t.core(() => { Storage.prototype.getItem = window.__get; }); await press(); same('and it opens again', await review.count(), 1); await t.k.press('Escape'); await t.wait(300);
    // a conversation that cannot be drawn: it alone, the others go on
    await t.core((w) => window.__A.change(w, (v) => { v.blocks.splice(-1, 0, { kind: 'verify', cmd: 'npm test', ok: false, secs: 1, output: 5 }, { kind: 'verify', cmd: 'npm test', ok: true, secs: 1 }); return v; }), LIVE); await t.wait(400);
    check('a conversation: said in its place, the box still there', /^This conversation stopped working It is saved as it was\. Try again$/.test(await t.text(alert)) && await t.box.isVisible(), await t.text(alert).catch(() => 'no alert'));
    await t.list('Names for a grey cat').click(); await t.wait(600); same('another one is drawn', [await alert.count(), await t.p.locator('main [data-msg]').count() > 0], [0, true]);
    // all of it
    await t.core(() => { const [tid, v] = Object.entries(window.__A.views).pop(), msg = { ...structuredClone(v), from: 0 }; msg.blocks.find((b) => b.kind === 'prompt').text = { no: 'text' }; window.__TAURI_INTERNALS__.emit('tazuna-view', { tid, msg }); }); await t.until(() => stopped.count());
    check('the whole window: what is safe, and what went wrong', /^The window stopped working Your conversations are saved\. .* Load it again .+/.test(t.flat(await t.p.locator('body').innerText())), t.flat(await t.p.locator('body').innerText())); same('the keyboard on the way back', await t.at(), 'Load it again');
    await t.k.press('Enter'); await t.box.waitFor(); await t.wait(500); same('and it is back', [await stopped.count(), await t.p.locator('aside').count() > 0], [0, true]);
    t.errors.splice(errs); await t.done();
  },
  // the start page: one sentence says what will happen, its words are the choices, and nothing jumps on the way to the first
  // message
  async start(b) {
    const film = `(() => { const c = document.querySelector('[data-composer]')?.getBoundingClientRect(); return c && document.querySelector('main') ? [Math.round(c.top), Math.round(c.height)] : null; })`;
    const t = await open(b, { init: `if (window === window.top) { window.__first = []; const go = () => { const v = ${film}(); if (v && JSON.stringify(v) !== JSON.stringify(window.__first.at(-1))) window.__first.push(v); if (performance.now() < 2500) requestAnimationFrame(go); }; go(); }` });
    const told = async () => t.text(t.p.locator('[data-composer] p')), word = (w) => t.p.locator('[data-composer] p button').filter({ hasText: w }).first(), items = t.p.getByRole('menuitemradio');
    check('what will happen', /^A chat with Opus 5\.5, high\. It ?asks before risky commands\.$/.test(await told()), await told());
    await t.p.reload(); await t.box.waitFor(); await t.wait(1500); same('it stands still from its first frame on', (await t.core(() => window.__first)).length, 1);
    await word('chat').click(); await t.wait(250); await items.filter({ hasText: 'api-gateway' }).first().click(); await t.wait(700); check('in a project', /^In api-gateway(?: on \S+)?, with Opus 5\.5, high\. It ?asks before risky commands\.$/.test(await told()), await told());
    const says = {}; for (const [m, w] of [['Ask', /asks before commands, edits and the web/], ['Edits', /edits freely, and asks before commands/], ['Plan', /only reads/], ['Full', /ask|never/], ['Auto', /asks before risky commands/]]) { await t.p.locator('[data-composer] p button').last().click(); await t.wait(200); await items.filter({ hasText: new RegExp(`^${m}`) }).first().click(); await t.wait(250); const s = (await told()).split(/ It ?/)[1] ?? ''; if (!w.test(s)) says[m] = s; }
    same('each right in words', says, {});
    // however wide the window is, "It" never ends a line that its words are not on
    const alone = []; for (const width of [1440, 1180, 1000, 900, 820, 720, 640, 560]) { await t.p.setViewportSize({ width, height: 900 }); await t.wait(250); const off = await t.core(() => { const b = [...document.querySelectorAll('[data-composer] p button')].at(-1), n = document.createTreeWalker(b.closest('p'), NodeFilter.SHOW_TEXT), r = document.createRange(); while (n.nextNode() && !/\bIt\b/.test(n.currentNode.data)); const i = n.currentNode.data.indexOf('It'); r.setStart(n.currentNode, i); r.setEnd(n.currentNode, i + 2); const x = r.getBoundingClientRect(), y = b.getBoundingClientRect(); return Math.abs(x.top + x.height / 2 - y.top - y.height / 2); }); if (off > 8) alone.push([width, Math.round(off)]); } await t.p.setViewportSize({ width: 1440, height: 900 }); await t.wait(250);
    same('"It" stands beside its words at every width', alone, []);
    await word('Opus').click(); await t.wait(300); check('the model’s word opens the picker', await t.p.getByRole('dialog').count() === 1); await t.k.press('Escape'); await t.wait(200); check('Esc: back on its word', /^Opus 5\.5/.test(await t.at()), await t.at());
    // a pick is made to write on: the keyboard is in the box again, and Enter sends (it opened the menu once more)
    await t.box.fill('Explain the breaker'); const back = {}; for (const [n, w, item] of [['rights', 'asks before', /^Auto/], ['place', 'api-gateway', /^api-gateway/], ['model', 'Opus', null]]) { await word(w).click(); await t.wait(300); if (item) await items.filter({ hasText: item }).first().click(); else await t.k.press('Enter'); await t.wait(450); const s = [await t.at(), await t.box.inputValue()]; if (s[0] !== 'Message' || s[1] !== 'Explain the breaker') back[n] = s; } same('after a pick the keyboard is in the box, your words in it', back, {}); await t.box.fill('');
    // from the box through the sentence's words to Send
    await t.box.fill('hello'); await t.box.focus(); const stops = []; for (let i = 0; i < 7 && stops.at(-1) !== 'Send'; i++) { await t.k.press('Tab'); stops.push(await t.at()); } check('Tab goes through its words to Send', stops[0] === 'api-gateway' && stops.at(-1) === 'Send', stops); await t.box.fill('');
    // its first message: the box glides from the middle to the foot, no frame without either page
    await t.film(`(() => { const c = document.querySelector('[data-composer]').getBoundingClientRect(); return [Math.round(c.top), !!document.querySelector('main h2') || !!document.querySelector('main [data-msg]') || !!document.querySelector('.tz-leaves')]; })`, 900);
    await t.box.fill('Explain the retry'); await t.box.press('Enter'); await t.wait(1100); const f = await t.seen(), tops = f.map((x) => x[0]);
    check('no blank frame between', f.every((x) => x[1]), f.filter((x) => !x[1])); check('the box glides down, never back', tops.length > 4 && tops.every((y, i) => !i || y >= tops[i - 1] - 1), tops); same('no copy is left', await t.p.locator('.tz-leaves').count(), 0);
    check('and it went', (await t.log('send')).some((m) => m.text === 'Explain the retry'), await t.log('send'));
    await t.done();
    // sent the moment the window is there: it stands there at once and is sent once
    const u = await open(b); await u.p.reload(); await u.box.waitFor(); await u.film(`(() => document.querySelectorAll('main [data-msg]').length)`, 1500); await u.box.fill('explain it'); await u.box.press('Enter'); await u.wait(300); same('sent at once: in sight', await u.core(() => [...document.querySelectorAll('main [data-msg]')].map((e) => e.innerText.trim())[0]), 'explain it');
    await u.wait(1300); same('and it stays', await u.seen(), [0, 1]); same('and sent once', (await u.log('send')).filter((m) => m.text === 'explain it').length, 1); await u.done();
    // the list of models takes its time: what stood after the model last time, its server or its seller, keeps its room, and no
    // word moves as the list names it; another model than last time promises none, and a list that names none takes it away
    const hold = `if (window === window.top) { const T = window.__TAURI_INTERNALS__, inv = T.invoke; window.__late = new Set(); T.invoke = async (c, a, o) => (c === 'op' && a.msg.op === 'models' ? (window.__late.add(a.tid), null) : inv(c, a, o)); }`;
    const row = { model: 'claude-opus-5-5', label: 'Opus 5.5', place: '', price: 'plan', bench: '', why_not: null, key_env: null, url: null, current: true, efforts: ['low', 'high'], effort: 'high' };
    for (const [after, more] of [['on Studio', { provider: 'Studio (192.0.2.30)', url: 'http://192.0.2.30/v1', model_server: true }], ['from Blue Whale', { provider: 'Antseed', price: '0.3 / 1.2', seller: 'Blue Whale', sellers: [{ model: 'claude-opus-5-5@blue-whale', name: 'Blue Whale', price: '0.3 / 1.2' }] }]]) {
      const last = (model) => ({ 'tazuna.start-said': JSON.stringify({ chat: [model, 'asks before risky commands', after] }) }), l = await open(b, { init: hold, store: last('Opus 5.5, high') }), says = () => l.text(l.p.locator('[data-composer] p'));
      const words = () => l.core(() => { const all = [...document.querySelectorAll('[data-composer] p button')]; return [all[0], all[1], all.at(-1)].map((e) => { const r = e.getBoundingClientRect(); return [r.x, r.y, r.width].map(Math.round); }); }), soon = () => l.p.locator('[data-composer] .tz-soon').allInnerTexts();
      const list = (choices) => l.core((choices) => { for (const tid of window.__late) window.__TAURI_INTERNALS__.emit('tazuna-view', { tid, msg: { type: 'models', rebuild: null, choices } }); }, choices), want = `A chat with Opus 5.5, high ${after}. It asks before risky commands.`;
      same(`${after}: its room before the list is here`, [await says(), await soon()], [want, [after.split(' ').slice(1).join(' ')]]); const at = await words();
      await list([{ ...row, ...more }]); await l.until(async () => !(await soon()).length); same(`${after}: said by the list, and nothing has moved`, [await says(), await soon(), await words()], [want, [], at]);
      await list([{ ...row, provider: 'Claude' }]); await l.until(async () => !/ (on|from) /.test(await says())); same(`${after}: gone with it`, [await says(), JSON.parse(await l.core(() => localStorage['tazuna.start-said'])).chat[2]], ['A chat with Opus 5.5, high. It asks before risky commands.', '']); await l.done();
      const o = await open(b, { init: hold, store: last('Kimi K3, high') }); same(`${after}: another model than last time promises none`, [await o.text(o.p.locator('[data-composer] p')), await o.p.locator('[data-composer] .tz-soon').count()], ['A chat with Opus 5.5, high. It asks before risky commands.', 0]); await o.done();
    }
    // reduced motion: there at once
    const r = await open(b, { motion: 'reduce' }); await r.film(`(() => Math.round(document.querySelector('[data-composer]').getBoundingClientRect().top))`, 600); await r.box.fill('Explain it'); await r.box.press('Enter'); await r.wait(700); check('with less motion: from there to here', (await r.seen()).length <= 3, await r.seen()); await r.done();
  },
  // a core that takes its time: what you sent stands there meanwhile, once, and does not move as the core's own view comes;
  // one it refuses comes back into the box; a command, which may add no message, does not show as one
  async slow(b) {
    const t = await open(b, { row: 'Names for a grey cat' }), mine = `(() => { const m = [...document.querySelectorAll('main [data-msg]')].filter((e) => /black one|long does it|a red one/.test(e.innerText)); return [m.length, m[0] ? Math.round(m[0].getBoundingClientRect().top) : null]; })`;
    const answer = (ms, f) => t.core(([ms, f]) => { const A = window.__A, T = window.__TAURI_INTERNALS__, inv = A.inv ??= T.invoke, g = eval(f); T.invoke = async (c, a, o) => { if (c !== 'send') return inv(c, a, o); A.log.push([c, a]); setTimeout(() => g(a, A.views[a.tid], (msg) => T.emit('tazuna-view', { tid: a.tid, msg })), ms); return null; }; }, [ms, f]);
    await answer(700, `(a, v, say) => say({ ...v, from: 0, session_id: v.session_id ?? 's9', activity: 'Thinking', blocks: [...v.blocks, { kind: 'prompt', text: a.text }] })`);
    await t.film(mine, 1300); await t.box.fill('And for a black one?'); await t.box.press('Enter'); await t.wait(1400); const f = await t.seen(), at = f.filter((x) => x[0]).map((x) => x[1]);
    check('it is there before the answer, once, and stays', f[0][0] === 0 && f.slice(1).every((x) => x[0] === 1) && at.length >= 1, f); check('and stands still as the answer comes', Math.abs(at[0] - at.at(-1)) <= 60, f);
    await answer(40, `(a, v, say) => { say({ type: 'send_rejected', text: a.draft.text, files: [] }); say({ ...v, from: 0, blocks: [...v.blocks, { kind: 'notice', text: 'starting claude (is it installed and on PATH?)', error: true, rejected: true }] }); }`);
    await t.list('Refund for a train ticket').click(); await t.wait(700); await t.film(mine, 900); await t.box.fill('How long does it take?'); await t.box.press('Enter'); await t.wait(1000);
    same('one that is refused never stands there', (await t.seen()).map((x) => x[0]), [0]); same('it is back in the box', await t.box.inputValue(), 'How long does it take?');
    // one that waited behind a reply is in sight in every frame as its turn comes (it was gone until the core answered)
    await t.list('Fix the flaky retry test').click(); await t.wait(700); await t.box.fill('And a red one?'); await t.box.press('Enter'); await t.wait(200);
    await answer(600, `(a, v, say) => say({ ...v, from: 0, activity: 'Thinking', blocks: [...v.blocks, { kind: 'prompt', text: a.text }] })`);
    await t.film(mine, 1300); await t.core((w) => window.__A.end(w), LIVE); await t.wait(1400); same('one that waited its turn stays in sight as it goes', [(await t.seen()).every((x) => x[0] === 1), (await t.log('send')).some((a) => a.text === 'And a red one?')], [true, true]);
    // a new conversation whose id the core has not said yet: the next ones, sent now and during a reply, stand there once in every
    // frame and stay (they stood there twice, and only after a moment: a check that looks once saw one)
    const n = await open(b, { init: 'window.__DRAFT_SEND_SUCCESS__ = true;' }), rows = (w) => n.film(`(() => [...document.querySelectorAll('main [data-msg]')].filter((e) => e.innerText.includes('${w}')).length)`, 1400);
    await n.box.fill('First of all'); await n.box.press('Enter'); await n.wait(400); await n.box.fill('Second to that'); await n.box.press('Enter'); await n.wait(400);
    await rows('Second to that'); await n.p.getByRole('button', { name: 'Send now' }).first().click(); await n.wait(1500); same('a waiting one sent now: once, in every frame', await n.seen(), [1]);
    await rows('Third at last'); await n.box.fill('Third at last'); await n.box.press('Control+Enter'); await n.wait(1500); same('one sent during the reply: once', await n.seen(), [0, 1]); await n.done();
    await t.list('Refund for a train ticket').click(); await t.wait(700); await answer(5000, '() => {}'); const all = await t.p.locator('main [data-msg]').count(); await t.box.fill('/cost'); await t.box.press('Enter'); await t.wait(500); same('a command is no message', await t.p.locator('main [data-msg]').count(), all);
    await t.done();
  },
  // from one conversation to another and back: at once, and no word on the way that is of neither
  async between(b) {
    const t = await open(b, { row: 'Fix the flaky retry test' }); await t.list(ASKS).click(); await t.wait(500);
    await t.film(`(() => [document.querySelector('main > header h1')?.textContent.trim(), !!document.querySelector('main [data-msg]') || !!document.querySelector('.tz-leaves')])`, 700); await t.list('fails on CI').or(t.list('Fix the flaky')).first().click(); await t.wait(800);
    const f = await t.seen(); check('no frame without a conversation', f.every((x) => x[1]), f); check('no other name on the way', new Set(f.map((x) => x[0])).size <= 2 && !f.some((x) => /New chat|New conversation/.test(x[0] ?? '')), f); same('no copy is left', await t.p.locator('.tz-leaves').count(), 0);
    // removed from the list by the keyboard: the question has it, and gives it back
    await t.list('Speed up the CI build').click({ button: 'right' }); await t.wait(200); await t.p.getByRole('menuitem', { name: 'Remove from the list' }).click(); await t.wait(250); same('the question takes the keyboard', await t.at(), 'Remove'); await t.k.press('Enter'); await t.wait(500);
    const mid = (r) => Math.round(r.x + r.w / 2), note = await t.rect('.tz-float[role=status]'), box = await t.rect('[data-composer]'); check('a message at the foot stands over the box', Math.abs(mid(note) - mid(box)) <= 1 && note.y + note.h <= box.y, [note, box]);
    await t.done();
  },
  // without Claude a new chat takes a model that runs, an earlier conversation keeps its own (its core's own empty start, there
  // before the window had drawn it, passed for a new chat); one that could not start is read again, not started empty
  async out(b) {
    const t = await open(b, { init: 'window.__NO_CLAUDE__ = true;' }), picks = async () => (await t.ops('model')).map((m) => m.model);
    await t.until(async () => (await picks()).length); same('a new chat: on what runs', await picks(), ['mock-coder-7b']);
    for (const s of ['Names for a grey cat', 'Fix the flaky retry test', 'Refund for a train ticket']) { await t.list(s).click(); await t.wait(600); }
    same('an earlier conversation keeps its model', [await picks(), /continued on/.test(await t.text())], [['mock-coder-7b'], false]); await t.done();
    const f = await open(b, { init: `if (window === window.top) { const T = window.__TAURI_INTERNALS__, inv = T.invoke; window.__no = 0; T.invoke = async (c, a, o) => { if (c === 'start' && window.__no-- > 0) throw 'no such folder: /Users/x/api-gateway'; return inv(c, a, o); }; }` });
    await f.core(() => { window.__no = 1; }); await f.list('Speed up the CI build').click(); await f.p.getByRole('button', { name: 'Look again' }).click(); await f.wait(600);
    same('its folder is back: the conversation, not an empty one', [(await f.ops('resume')).map((m) => m.id), await f.p.locator('main [data-msg]').count() > 1], [['p3'], true]); await f.done();
  },
  // a quiet conversation: its name comes once your first message is gone, a step's time where there is one to tell, Peek
  // under the pointer, a file's row opens what changed
  async quiet(b) {
    const t = await open(b, { row: 'Fix the flaky retry test', h: 760 }), title = () => t.p.locator('main > header h1').evaluate((e) => Number(getComputedStyle(e.parentElement).opacity)), scroll = (y) => t.p.locator('[data-find-root]').first().evaluate((e, y) => { e.scrollTop = y; }, y);
    await scroll(0); await t.until(async () => await title() === 0); same('your first message in sight: no name over it', await title(), 0); await scroll(1e6); await t.until(async () => await title() === 1); same('gone: its name', await title(), 1);
    const steps = (await t.p.locator('main [data-msg] .group\\/step').allInnerTexts()).map(t.flat); check('no time under a second', steps.length > 1 && !steps.some((s) => /(^|\D)0\.\d s/.test(s)), steps);
    const row = t.p.locator('main button[aria-label$="show what changed"]').first(); same('a changed file is one button', await row.count(), 1); await row.click(); await t.wait(500); same('and opens what changed', await t.p.locator('section[aria-label="Review changes"]').count(), 1);
    await t.done();
  },
  // a free model that keeps being refused: from its second try on another one, one press away; the start's model stays
  async free(b) {
    const free = (o) => ({ efforts: [], effort: 'default', bench: '', why_not: null, key_env: 'OPENROUTER_API_KEY', url: 'https://openrouter.ai/api/v1', current: false, provider: 'OpenRouter', place: 'OpenRouter', price: 'free', ...o });
    const list = [free({ model: 'z-ai/glm-5.3:free', current: true }), free({ model: 'nvidia/nemotron-4-super:free' }), free({ model: 'deepseek/deepseek-v4.1', price: '0.3 / 1.2' })];
    const t = await open(b), S = 'Explain keep-alive'; await t.box.fill(S); await t.box.press('Enter'); await t.wait(400);
    const say = async (tries) => { await t.core(([S, tries, list]) => { const T = window.__TAURI_INTERNALS__, [tid] = Object.entries(window.__A.views).at(-1); window.__A.tid = tid; T.emit('tazuna-view', { tid, msg: { type: 'models', rebuild: null, choices: list } });
      T.emit('tazuna-view', { tid, msg: { ...window.__A.views[tid], from: 0, model: 'z-ai/glm-5.3:free', effort: 'default', activity: 'Waiting', session_id: 'f1', blocks: [{ kind: 'prompt', text: S }, { kind: 'notice', text: `OpenRouter is rate limiting this model: ${tries} ${tries === 1 ? 'try' : 'tries'} failed, trying again`, error: false, retry_at: Date.now() + 9000, tries, of: 13 }] } }); }, [S, tries, list]); await t.wait(250); };
    const use = t.p.locator('main').getByRole('button', { name: /^Use .*, free$/ });
    await say(1); same('the first refusal: said, nothing offered yet', [/OpenRouter is rate limiting this model try 1 of 13 failed/.test(await t.text()), await use.count()], [true, 0]);
    await say(2); same('the second: another free one', [await use.count(), /Nemotron/.test(await use.innerText().catch(() => '')), ((await t.text()).match(/next try in/g) ?? []).length], [1, true, 1]);
    const pick = await t.core(() => JSON.stringify(Object.entries(localStorage).filter(([k]) => k.startsWith('tazuna.start-model')))); await use.click(); await t.wait(200);
    check('it says what it goes on with', /Going on with Nemotron/.test(await t.text()), await t.text()); same('the reply is stopped first', (await t.log('interrupt')).length, 1);
    same('the one you start with stays', await t.core(() => JSON.stringify(Object.entries(localStorage).filter(([k]) => k.startsWith('tazuna.start-model')))), pick);
    await t.done();
  },
  // the review's last steps: a commit in one sentence, what follows it, a refusal and the way on, a push, a pull request
  async commit(b) {
    const diff = (p, a, c) => `diff --git a/${p} b/${p}\nindex 1111111..2222222 100644\n--- a/${p}\n+++ b/${p}\n@@ -1,2 +1,2 @@\n one\n-${a}\n+${c}\n`, KEY = 'sk-proj-' + 'a'.repeat(40);
    const review = (n = 2, more = {}) => ({ text: [diff('src/a.ts', 'old', 'new'), diff('src/b.ts', 'was', 'is')].slice(0, n).join(''), files: [{ path: 'src/a.ts' }, { path: 'src/b.ts' }].slice(0, n), prefix: '', staged: 0, marks: { all: `m${n}`, staged: 's0' }, ...more });
    const state = (o = {}) => ({ ok: true, branch: 'fix/retry-backoff', born: true, remote: 'origin', host: 'github.com', web: 'https://github.com/o/r', default: 'main', pushed: true, ahead: 0, behind: 0, commits: [], under: '', message: null, dirty: 2, branches: ['main', 'fix/retry-backoff'], writer: 'claude-opus-5-5', ...o });
    const t = await open(b, { row: 'Fix the flaky retry test' }), box = t.p.locator('[data-commit]'), field = box.getByRole('textbox'), pane = t.p.locator('section[aria-label="Review changes"]'), told = async () => t.flat(await box.locator('p').last().innerText()), did = async (what) => (await t.core(() => window.__A.did())).filter((m) => m.do === what);
    // (each step's answer, taken in turn; a step with none says ok)
    const set = (o) => t.core((o) => { const A = window.__A; Object.assign(A.K ??= { state: null, next: {} }, o.state ? { state: o.state } : {}); Object.assign(A.K.next, o.next ?? {}); if (o.review) A.review = o.review; A.git ??= (m) => (m.do === 'state' ? A.K.state : (A.K.next[m.do] ??= []).length ? A.K.next[m.do].shift() : { ok: true }); }, o);
    await set({ state: state(), review: review() }); await t.p.locator('button:has-text("Review")').first().click(); await pane.waitFor(); await t.wait(200);
    // the change card's Review is of its turn: from there straight to the folder's changes and the box, at the same file
    const on = async () => [await pane.getByRole('radiogroup', { name: 'What to review' }).locator('[aria-checked=true]').innerText(), (await pane.locator('nav [aria-current]').getAttribute('title')).split(',')[0]], scope = async (n) => { await pane.getByText(n, { exact: true }).first().click(); await t.wait(400); };
    await pane.locator('nav button', { hasText: 'b.ts' }).click(); await t.wait(150); same('the card’s Review is of its turn', await on(), ['Turn', 'src/b.ts']);
    await pane.getByRole('button', { name: 'Commit…' }).click(); await t.wait(500); same('its Commit… leads there, the keyboard in the box', [await on(), await box.count(), await t.at()], [['Uncommitted', 'src/b.ts'], 1, 'What changed, and why']);
    await field.fill('Half a mess'); await scope('Turn'); await box.waitFor({ state: 'detached' }); same('a turn has no box', [(await on())[0], await box.count()], ['Turn', 0]); await t.k.press('c'); await t.wait(500); same('c goes there too, your words still in it', [(await on())[0], await t.at(), await field.inputValue()], ['Uncommitted', 'What changed, and why', 'Half a mess']);
    await field.fill(''); await t.k.press('Escape'); await t.until(async () => !(await box.count())); same('Esc shuts the box alone', [await box.count(), await pane.count()], [0, 1]);
    await t.k.press('c'); await t.wait(450); same('c opens it, the keyboard in it', [await box.count(), await t.at()], [1, 'What changed, and why']);
    same('one sentence says what the button does', await told(), 'Commit both files to fix/retry-backoff, and keep it on this computer.'); check('nothing written: nothing to press', await box.getByRole('button', { name: 'Commit', exact: true }).isDisabled());
    // what follows it, picked; a hook that refuses it, with what it printed and what helps
    await box.getByRole('button', { name: 'keep it on this computer' }).click(); await t.wait(150); await t.p.getByRole('menuitemradio', { name: /^push it to GitHub/ }).click(); await t.wait(150);
    await field.fill('Retry on 5xx only\n\nA 4xx was tried again.'); await set({ next: { commit: [{ ok: false, why: 'hook', error: 'This project’s own check refused it.', output: 'lint: 2 errors' }] } }); await t.k.press('Control+Enter'); await t.wait(400);
    check('refused: why, what it printed, and a way on', /own check refused it/.test(await t.text(box)) && await box.getByRole('button', { name: 'Ask tazuna to fix it' }).count() === 1, await t.text(box)); same('your words are kept', await field.inputValue(), 'Retry on 5xx only\n\nA 4xx was tried again.');
    same('what was asked for', (await did('commit')).map(({ what, mark, message, to }) => [what, mark, message, to ?? null]), [['all', 'm2', 'Retry on 5xx only\n\nA 4xx was tried again.', null]]);
    // (from anywhere in the box: after a pick with the mouse the keyboard is on the word, in WebKit on the box. Not from an open menu)
    await set({ next: { commit: [{ ok: false, why: 'hook', error: 'This project’s own check refused it.', output: 'lint: 2 errors' }] } }); const pushes = box.getByRole('button', { name: 'push it to GitHub' }), n0 = (await did('commit')).length;
    await pushes.click(); await t.wait(150); await t.k.press('ArrowDown'); await t.k.press('Control+Enter'); await t.wait(200); same('Control+Enter in a menu is the menu’s', (await did('commit')).length, n0); if (await t.p.getByRole('menuitemradio').count()) { await t.k.press('Escape'); await t.wait(200); }
    await box.locator('p').last().getByRole('button').last().click(); await t.wait(150); await t.p.getByRole('menuitemradio', { name: /^push it to GitHub/ }).click(); await t.wait(200); check('the keyboard is not in the field', /^(push it to GitHub|Commit$)/.test(await t.at()), await t.at()); await t.k.press('Control+Enter'); await t.wait(400); same('Control+Enter from there commits', (await did('commit')).length, n0 + 1);
    // once more, with a push that is refused: the commit stays made
    await set({ next: { commit: [{ ok: true, id: 'ab12cd3', n: 2, branch: 'fix/retry-backoff', undo: true, line: 'running 128 tests', wait: 1200 }], push: [{ ok: false, why: 'offline', error: 'github.com could not be reached.' }, { ok: false, why: 'behind', error: 'origin has commits that are not here yet.' }] }, state: state({ ahead: 1, commits: ['Retry on 5xx only'], dirty: 0 }), review: review(0) });
    await t.k.press('Control+Enter'); check('at work: which step, what the check prints, a stop', await t.until(async () => /^Committing .*running 128 tests Stop$/.test(await t.text(box)), 1100), await t.text(box));
    const again = box.getByRole('button', { name: 'Try again' }); await t.until(async () => await again.count() === 1); check('committed, and why it is not pushed', /ab12cd3/.test(await t.text(box)) && /could not be reached/.test(await t.text(box)) && await again.count() === 1, await t.text(box));
    await again.click(); await t.wait(400); same('a second try pushes, and commits nothing', [(await did('push')).length, (await did('commit')).length], [2, n0 + 2]);
    check('behind: another try is no help, tazuna is', /commits that are not here yet/.test(await t.text(box)) && await box.getByRole('button', { name: 'Ask tazuna to bring them in' }).count() === 1 && !(await again.count()), await t.text(box));
    // its pull request, from the commit's own words
    await set({ state: state({ ahead: 1, commits: ['Retry on 5xx only\n\nA 4xx was tried again.'], dirty: 0 }) }); await t.k.press('Escape'); await t.wait(300); await t.k.press('c'); await t.wait(400);
    check('opened again: what is left to do', /One commit is not pushed yet\./.test(await t.text(box)) && await box.getByRole('button', { name: 'Push it' }).count() === 1, await t.text(box)); await box.getByRole('button', { name: 'Pull request…' }).click(); await t.wait(500); same('the pull request starts from its words', [await t.at(), await field.inputValue()], ['Title and description', 'Retry on 5xx only\n\nA 4xx was tried again.']);
    same('and says where it goes', await told(), 'Open a pull request for fix/retry-backoff into main.'); await set({ next: { pr: [{ ok: true, number: 42, url: 'https://github.com/o/r/pull/42', there: false }] } }); await box.getByRole('button', { name: 'Push and open' }).click(); await t.wait(500); same('what is not pushed yet goes first', (await did('push')).length, 3);
    same('opened with them', (await did('pr')).map(({ title, body, draft, base }) => [title, body, !!draft, base]), [['Retry on 5xx only', 'A 4xx was tried again.', false, 'main']]); check('and there it is', /42/.test(await t.text(box)) && await box.getByRole('button', { name: 'Open on GitHub' }).count() === 1, await t.text(box));
    await t.k.press('Escape'); await t.wait(400); same('Esc shuts the box, the review stays', [await box.count(), await pane.count()], [0, 1]);
    // no name for git yet, a key in the changes: asked, never committed by itself
    await set({ state: state(), review: review() }); await pane.getByText('Uncommitted', { exact: true }).first().click(); await t.wait(300); await t.k.press('c'); await t.wait(400); await field.fill('Keep the key out');
    await set({ next: { commit: [{ ok: false, why: 'key', error: 'src/a.ts holds a key.', path: 'src/a.ts', line: 2 }, { ok: false, why: 'identity', error: 'Git does not know your name here yet.' }] } }); await t.k.press('Control+Enter'); await t.wait(400);
    check('a key: which file, and three ways on', /src\/a\.ts/.test(await t.text(box)) && await box.getByRole('button', { name: 'Ask tazuna to take it out' }).count() === 1 && !(await t.core((k) => document.body.innerText.includes(k), KEY)), await t.text(box));
    await field.press('Control+Enter'); await t.wait(400); const who = box.getByRole('textbox', { name: /name/i }); check('no name yet: asked for it there', await who.count() === 1, await t.text(box));
    // a model writes the words where you ask it to
    await t.done();
    const v = await open(b, { row: 'Fix the flaky retry test' }), vb = v.p.locator('[data-commit]'); await v.core(([r, s]) => { const A = window.__A; A.review = r; A.git = (m) => (m.do === 'state' ? s : m.do === 'write' ? { ok: true, text: 'Try 5xx again, never 4xx', wait: 200 } : { ok: true }); }, [review(), state({ remote: null, host: null, web: null })]);
    await v.p.locator('button:has-text("Review")').first().click(); await v.wait(400); await v.p.locator('section[aria-label="Review changes"]').getByText('Uncommitted', { exact: true }).first().click(); await v.wait(200); await v.k.press('c'); await v.wait(400);
    same('no remote: a commit is all there is', v.flat(await vb.locator('p').last().innerText()), 'Commit both files to fix/retry-backoff.'); await vb.getByRole('button', { name: 'Write it for me' }).click(); await v.wait(90); check('it reads the changes', /Reading the changes/.test(await v.text(vb)), await v.text(vb)); await v.wait(400);
    same('its words, yours to change', [await vb.getByRole('textbox').inputValue(), await vb.getByRole('button', { name: 'Write it again' }).count()], ['Try 5xx again, never 4xx', 1]); await v.done();
    // a folder without git has no such button
    const n = await open(b, { row: 'Fix the flaky retry test' }); await n.core((r) => { window.__A.review = r; }, { text: '', files: [], prefix: null }); await n.p.locator('button:has-text("Review")').first().click(); await n.wait(500); same('no repository: nothing to commit to', await n.p.locator('section[aria-label="Review changes"]').getByRole('button', { name: /^(Commit|Pull request)…$/ }).count(), 0); await n.done();
  },
  // a commit, a push: they say what the box's words said, go on when their conversation is left or closed, and the window
  // waits for them as for a reply (review 55: closed by hand, by "when it is done" or for an update, it ended them)
  async gitwork(b) {
    const diff = 'diff --git a/src/a.ts b/src/a.ts\nindex 1111111..2222222 100644\n--- a/src/a.ts\n+++ b/src/a.ts\n@@ -1,2 +1,2 @@\n one\n-old\n+new\n';
    const state = (o = {}) => ({ ok: true, branch: 'fix/x', born: true, remote: 'origin', host: 'github.com', web: 'https://github.com/o/r', default: 'main', pushed: true, ahead: 0, behind: 0, commits: [], under: '', message: null, dirty: 1, branches: ['main', 'fix/x'], writer: null, ...o });
    const made = (o = {}) => ({ ok: true, id: 'ab12cd3', n: 1, branch: 'fix/x', undo: true, more: [], stopped: false, ...o }), out = (o = {}) => ({ ok: true, to: 'origin/fix/x', url: null, undo: false, ...o });
    // an idle conversation in a folder, its box open, words in it, and what follows picked
    const ready = async (next, { s = state(), then = 'push it to' } = {}) => {
      const t = await open(b, { row: 'Fix the flaky retry test' }), box = t.p.locator('[data-commit]'), field = box.getByRole('textbox');
      await t.core(([w, s, next, diff]) => { const A = window.__A; A.end(w); A.change(w, (v) => ({ ...v, tasks: [], subagents: [] })); A.K = { state: s, next }; A.review = { text: diff, files: [{ path: 'src/a.ts' }], prefix: '', staged: 0, marks: { all: 'm1', staged: 's0' } };
        A.git = (m) => (m.do === 'state' ? A.K.state : (A.K.next[m.do] ??= []).length ? A.K.next[m.do].shift() : { ok: true }); }, [LIVE, s, next, diff]);
      await t.p.locator('button:has-text("Review")').first().click(); await t.p.locator('section[aria-label="Review changes"]').getByText('Uncommitted', { exact: true }).first().click(); await t.wait(300); await t.k.press('c'); await t.wait(400); await field.fill('Say it');
      if (then) { await box.locator('p').last().getByRole('button').last().click(); await t.wait(150); await t.p.getByRole('menuitemradio', { name: new RegExp(`^${then}`) }).click(); await t.wait(250); }
      const did = async (what) => (await t.core(() => window.__A.did())).filter((m) => m.do === what), tid = await t.core(() => window.__A.log.filter(([c, a]) => c === 'op' && a.msg.op === 'git').at(-1)[1].tid);
      return { ...t, box, field, did, ended: async () => (await t.log('stop')).some((a) => a.tid === tid), says: async () => t.text(box) };
    };
    const pick = ({ on, to, branch }) => ({ on, to, branch });
    await Promise.all([
      (async () => {
        const t = await ready({ commit: [made({ wait: 1500 })], push: [out({ wait: 1000 })] }); await t.k.press('Control+Enter'); await t.wait(150);
        for (const s of ['Refund for a train ticket', 'Names for a grey cat']) { await t.list(s).click(); await t.wait(250); }
        same('left with a commit at work: its core stays', await t.ended(), false); await t.until(async () => (await t.did('push')).length); await t.wait(100); same('and with its push', await t.ended(), false);
        check('its end is told', await t.until(async () => /Committed one file to fix\/x and pushed it/.test(await t.toast()), 6000), await t.toast());
        same('what the words said goes along', [(await t.did('commit')).map(pick), (await t.did('push')).map(pick)], [[{ on: 'fix/x' }], [{ to: 'origin', branch: 'fix/x' }]]); await t.done();
      })(),
      (async () => {
        const t = await ready({ commit: [made({ wait: 7000 })] }, { then: null }); await t.k.press('Control+Enter'); await t.wait(150);
        await t.list('Refund for a train ticket').click(); await t.wait(250); await t.list('Fix the flaky retry test').click({ button: 'right' }); await t.wait(150); await t.p.getByRole('menuitem', { name: 'Close', exact: true }).click(); await t.wait(250);
        same('closed by hand with a commit at work: its core stays', [await t.ended(), await t.p.locator('aside a', { hasText: 'Refund for a train ticket' }).first().getAttribute('aria-current')], [false, 'page']); check('until that is made', await t.until(() => t.ended(), 12000) && /Committed one file to fix\/x/.test(await t.toast()), await t.toast()); await t.done();
      })(),
      (async () => {
        // more in it than was shown: looked at before it goes out
        const t = await ready({ commit: [made({ n: 2, more: ['gen/a.ts'] })], push: [out()] }); await t.k.press('Control+Enter'); await t.wait(500);
        check('a file nobody saw here: not pushed, and why', /The commit also holds gen\/a\.ts, which was not shown here\. Nothing was pushed\./.test(await t.says()) && !(await t.did('push')).length && await t.box.getByRole('button', { name: 'Undo' }).count() === 1, await t.says());
        await t.box.getByRole('button', { name: 'Push it anyway' }).click(); await t.wait(400); same('it goes when you say so, and is out then', [(await t.did('push')).map(pick), await t.box.getByRole('button', { name: 'Undo' }).count()], [[{ to: 'origin', branch: 'fix/x' }], 0]); await t.done();
      })(),
      (async () => {
        // stopped after it was made: nothing follows. Stopped in a push: it may have arrived
        const t = await ready({ commit: [made({ stopped: true, wait: 2500 })], push: [{ ok: false, why: 'stopped', error: 'Stopped. origin may have it already.', undo: false, wait: 200 }] }); await t.k.press('Control+Enter'); await t.wait(150);
        await t.box.getByRole('button', { name: 'Stop' }).click(); await t.wait(80); check('a stop is heard at once', /^Stopping/.test(await t.says()) && !(await t.box.getByRole('button', { name: 'Stop' }).count()) && (await t.did('stop')).length === 1, await t.says());
        await t.until(async () => /Committed/.test(await t.says())); await t.wait(200); check('made, and nothing more', /Committed one file to fix\/x/.test(await t.says()) && !(await t.did('push')).length, await t.says());
        await t.box.getByRole('button', { name: 'Push', exact: true }).click(); await t.wait(500); check('a push that was stopped: no Undo', /may have it already/.test(await t.says()) && !(await t.box.getByRole('button', { name: 'Undo' }).count()), await t.says()); await t.done();
      })(),
      (async () => {
        // the branch's earlier commits go along; another branch is read as the window comes back; a pull request from a fork
        const t = await ready({ commit: [made({ branch: 'patch-1' })] }, { s: state({ ahead: 2 }), then: null }), set = async (s) => { await t.core((s) => { window.__A.K.state = s; window.dispatchEvent(new Event('focus')); }, s); await t.wait(300); }, line = async () => t.flat(await t.box.locator('p').last().innerText());
        check('kept here: no word of them', !/commits before it/.test(await t.says()), await t.says()); await t.box.getByRole('button', { name: 'keep it on this computer' }).click(); await t.wait(150); await t.p.getByRole('menuitemradio', { name: /^push it to GitHub/ }).click(); await t.wait(250);
        check('pushed: they are told', /The 2 commits before it are not pushed yet and go along\./.test(await t.says()), await t.says());
        await set(state({ branch: 'other', ahead: 1 })); check('another branch meanwhile: the words follow', /^Commit the one file to other, and push it to GitHub\.$/.test(await line()) && /The commit before it is/.test(await t.says()), await t.says());
        await set(state({ branch: 'patch-1', fork: 'someone/app' })); same('from a fork: pushed there, and no request of its own', await line(), 'Commit the one file to patch-1, and push it to someone/app.');
        await t.box.locator('p').last().getByRole('button').last().click(); await t.wait(150); same('so two ways on', await t.p.getByRole('menuitemradio').count(), 2); await t.k.press('Escape'); await t.wait(150);
        await t.field.focus(); await t.k.press('Control+Enter'); await t.wait(400); same('its name goes along, not an address', (await t.did('push')).map(pick), [{ to: 'someone/app' , branch: 'patch-1' }]); await t.done();
      })(),
      (async () => {
        // the window is asked to go while a push runs
        const t = await ready({ commit: [made()], push: [out({ wait: 1500 })] }); await t.k.press('Control+Enter'); await t.until(async () => (await t.did('push')).length);
        await t.core(() => window.__TAURI_INTERNALS__.emit('leaving', 1)); const card = t.p.getByRole('alertdialog'); await card.waitFor(); check('it is named, and can be waited for', /^Close tazuna\? This is still running and stops with the window\. Pushing .* Close now Close when it is done Keep it open$/.test(await t.text(card)), await t.text(card));
        await card.getByRole('button', { name: 'Close when it is done' }).click(); await t.wait(200); check('and says for what', /tazuna closes when the push is done/.test(await t.toast()) && !(await t.log('leave')).some((a) => a.close), await t.toast());
        same('then it goes', await t.until(async () => (await t.log('leave')).at(-1)?.close === true), true); await t.done();
      })(),
      (async () => {
        // an update waits for a push, and asks about a command in a terminal
        const t = await ready({ commit: [made()], push: [out({ wait: 2500 })] }), card = t.p.getByRole('alertdialog', { name: 'Restart tazuna?' }), n = async (c) => (await t.log(c)).length;
        await t.k.press('Control+j'); await t.wait(900); await t.core(() => window.__TERM__.busy(window.__TERM__.ids()[0], 'npm')); await t.wait(200); await t.core(() => { window.__A.update = { version: '9.9.9' }; });
        const ask = async () => { await t.field.click(); await t.k.press('Control+k'); await t.wait(250); await t.k.type('Check for updates'); await t.wait(250); await t.k.press('Enter'); const go = t.p.getByRole('button', { name: 'Install and restart' }); await go.first().waitFor(); await t.wait(200); await go.first().click(); await card.waitFor(); };
        await ask(); check('a command would end with it: asked first', /npm .*Restart now Not now$/.test(await t.text(card)) && !(await n('update_download')), await t.text(card));
        await card.getByRole('button', { name: 'Not now' }).click(); await t.wait(500); same('not now: nothing is fetched, and the offer stays', [await n('update_download'), await t.p.getByRole('button', { name: 'Install and restart' }).count()], [0, 1]);
        await t.field.click(); await t.k.press('Control+Enter'); await t.until(async () => (await t.did('push')).length); await t.p.getByRole('button', { name: 'Install and restart' }).click(); await card.waitFor(); await card.getByRole('button', { name: 'Restart now' }).click();
        await t.until(() => n('update_download')); await t.wait(300); same('a push runs: it waits', [await n('update_download'), await n('update_apply')], [1, 0]); same('and starts again after it', await t.until(() => n('update_apply'), 6000), 1); await t.done();
      })(),
    ]);
  },
  // a receipt as a picture: copied by the shell, saved under a day's name, your words off it until you pick them
  async picture(b) {
    const t = await open(b, { row: 'Fix the flaky retry test' }), d = t.p.getByRole('dialog', { name: 'Receipt as a picture' }), pic = d.locator('canvas'), B = (name) => d.getByRole('button', { name }), kept = async (c) => (await t.log(c));
    await t.p.locator("main button[title^='The receipt:']").first().click(); await t.wait(400); const go = t.p.getByRole('button', { name: 'As a picture…' }).first(); await go.click(); await d.waitFor(); await t.wait(1000);
    same('the keyboard on what most want', await t.at(), 'Copy picture'); check('said in words: what stands on it', /^This answer cost \$0\.042\. .*Paid to|^This answer cost \$0\.042\./.test(await pic.getAttribute('aria-label')) && !/passes locally/.test(await pic.getAttribute('aria-label')), await pic.getAttribute('aria-label'));
    const whole = await d.evaluate((e) => { const c = e.querySelector('canvas').getBoundingClientRect(), r = e.getBoundingClientRect(); return c.height > 100 && c.top >= r.top && c.bottom <= r.bottom && r.top >= 0 && r.bottom <= innerHeight; }); check('all of it in sight', whole);
    await t.k.press('Enter'); await t.until(async () => (await kept('copy_picture')).length); const [c] = await kept('copy_picture'); same('Enter: a PNG to the clipboard, and it says so', [c?.png, c?.bytes > 10_000, await B(/^Copied/).count()], ['PNG', true, 1]);
    const sw = d.getByRole('switch', { name: 'Show what you asked' }); same('your words are off it', await sw.getAttribute('aria-checked'), 'false'); await sw.click(); await t.wait(200); check('picked: they stand on it', /passes locally/.test(await pic.getAttribute('aria-label')), await pic.getAttribute('aria-label'));
    await t.core(() => { window.__A.place = '/tmp/x.png'; }); await B(/^Save/).click(); await t.until(async () => (await kept('save_picture')).length); const [s] = await kept('save_picture'); check('saved under a day’s name', /^tazuna-receipt-\d{4}-\d\d-\d\d\.png$/.test(s.name) && s.png === 'PNG', s);
    await t.wait(1900); await t.core(() => { window.__A.refuse = true; }); await B('Copy picture').click(); await t.wait(300); same('one that fails says what to do', await d.getByRole('alert').innerText(), 'Couldn’t copy the picture. Save it instead.');
    await t.k.press('Escape'); await t.wait(300); same('Esc: shut, the keyboard back on its button', [await d.count(), await t.at()], [0, 'As a picture…']);
    // the conversation's own, in a low window: all of it, and the choice kept
    await t.p.locator('[data-opens-slip] > button').first().click(); await t.wait(400); await t.p.getByRole('dialog', { name: "This conversation's receipt" }).getByRole('button', { name: 'As a picture…' }).click(); await d.waitFor(); await t.p.setViewportSize({ width: 1000, height: 600 }); await t.wait(500);
    check('a low window: all of it in sight', await d.evaluate((e) => { const c = e.querySelector('canvas').getBoundingClientRect(), r = e.getBoundingClientRect(); return c.bottom <= r.bottom && r.top >= 0 && r.bottom <= innerHeight; })); same('the switch stayed as picked', await sw.getAttribute('aria-checked'), 'true'); check('the conversation’s', /^This conversation cost/.test(await pic.getAttribute('aria-label')), await pic.getAttribute('aria-label'));
    await t.k.press('Escape'); await t.wait(300); same('back on what opened it', await t.core(() => !!document.activeElement?.closest('[data-opens-slip]')), true);
    await t.done();
  },
  // a long conversation while a reply is written: what stands above it is not drawn again with every piece, and still says
  // what is true now (2026-12-28: 500 steps were drawn anew 20 times a second)
  async rows(b) {
    const init = `if (window === window.top) { const R = Date; window.__later = 0; window.Date = class extends R { constructor(...a) { if (a.length) super(...a); else super(R.now() + window.__later); } static now() { return R.now() + window.__later; } };
      window.__draws = 0; const seen = (f, was) => { for (let n = f; n; n = n.sibling) { const p = n.alternate; if ([0, 11, 14, 15].includes(n.tag) && (n.flags & 1) && (!p || p.memoizedProps !== n.memoizedProps || p.memoizedState !== n.memoizedState || p.child !== n.child)) window.__draws++; if (!p || n.child !== p.child) seen(n.child); } };
      window.__REACT_DEVTOOLS_GLOBAL_HOOK__ = { supportsFiber: true, renderers: new Map(), inject: () => 1, onCommitFiberUnmount() {}, onPostCommitFiberRoot() {}, onCommitFiberRoot: (_, r) => seen(r.current.child) }; }`;
    const t = await open(b, { row: 'Fix the flaky retry test', init });
    // `turns` finished replies of `steps` steps, then one being written after as many: `words` of it, `out` what the first
    // command printed. A `piece` carries what is new alone, as the core sends it
    const put = (turns, steps, words, { out = 'ok', piece = false } = {}) => t.core(({ turns, steps, words, out, piece }) => { const A = window.__A, tid = window.__tid ??= Object.keys(A.views).at(-1), u = { input: 1, cache_write: 0, cache_read: 1, output: 1 }, at = Date.now() - window.__later - 60e3;
      const did = (i) => Array.from({ length: steps }, (_, k) => ({ kind: 'tool', id: `s${i}.${k}`, name: 'Bash', input: { command: `npm test -- ${i}.${k}` }, result: i + k ? 'ok' : out, error: false, secs: 1, running: false }));
      const old = [...Array.from({ length: turns }, (_, i) => [{ kind: 'prompt', text: `Question ${i}` }, ...did(i), { kind: 'text', text: `Answer ${i}`, live: false },
        { kind: 'done', ok: true, stopped: false, secs: 12, turns: 2, cost: 0.05, usage: u, run_cost: 0.01, run_usage: u, model: 'claude-opus-5-5', plan: false, provider: null, price_m: null, ended_at: at }]).flat(), { kind: 'prompt', text: 'Go on' }, ...did(turns)];
      const { from: _, ...top } = window.__top ??= A.views[tid], now = { kind: 'text', text: words, live: true };
      window.__TAURI_INTERNALS__.emit('tazuna-view', { tid, msg: { ...top, changes: [], calls: [], subagents: [], asking: null, activity: 'Writing', from: piece ? old.length : 0, blocks: piece ? [now] : [...old, now] } }); }, { turns, steps, words, out, piece });
    const cost = async (turns, steps) => { await put(turns, steps, 'One'); await t.wait(500); const n = []; for (const w of ['One two', 'One two three', 'One two three four']) { await t.core(() => { window.__draws = 0; }); await put(turns, steps, w, { piece: true }); await t.wait(150); n.push(await t.core(() => window.__draws)); } return Math.min(...n); };
    const few = await cost(2, 3), many = await cost(30, 60); check('a piece of a reply draws as much after 30 long replies as after 2 short ones', few > 0 && many <= few + 10, { few, many });
    const times = () => t.p.locator('main time').allInnerTexts(); const today = await times(); check('a reply says when it was', today.length > 0 && today.every((x) => /^\d/.test(x)), today.slice(0, 3));
    await t.core(() => { window.__later = 864e5; }); await put(30, 60, 'One two three four five', { piece: true }); await t.wait(200); const next = await times(); check('past midnight: with its day', next.length === today.length && next.every((x) => /^[A-Z][a-z]{2} \d/.test(x)), next.slice(0, 3));
    // (what a step far up printed comes later, as a command in the background does)
    await put(3, 2, 'One'); await t.wait(200); await t.p.locator('main [data-msg="1"] button').first().click(); await t.wait(300); const step = t.p.locator('main [data-msg="1"]').getByText('npm test -- 0.0').first(); await step.click(); await t.wait(300);
    await put(3, 2, 'One two', { out: 'it ended later' }); await t.wait(250); check('a step far up that changed is drawn again', /it ended later/.test(await t.text(t.p.locator('main [data-msg="1"]'))), await t.text(t.p.locator('main [data-msg="1"]'))); await t.done();
  },
  // times as this computer writes them, wherever they stand
  async clock(b) {
    const t = await open(b, { row: 'Fix the flaky retry test', init: `if (window === window.top) { const T = window.__TAURI_INTERNALS__, inv = T.invoke.bind(T); T.invoke = async (c, a, o) => (c === "clock24" ? true : inv(c, a, o)); }` });
    await t.k.press('Control+Shift+u'); await t.wait(500); const u = t.p.getByRole('dialog', { name: 'Usage' }); await u.locator('button[aria-haspopup=menu]').first().click(); await t.wait(150); await t.p.getByRole('menuitem', { name: 'Last hour' }).click(); await t.wait(300); const text = await t.text(u);
    check('24 hours: no am and no pm', /\b\d\d:\d\d\b/.test(text) && !/\d(am|pm)\b/.test(text), text.slice(0, 500)); await t.done();
  },
};

(async () => {
  if (!url) throw new Error('usage: node review/around.cjs URL');
  const browser = require('./tiles.cjs')(await require(process.env.PW || 'playwright')[engine].launch(), check), names = Object.keys(tests).filter((n) => !only || only.includes(n));
  await Promise.all(names.map(async (n) => { try { await tests[n](browser); } catch (e) { check(`${n} ran to its end`, false, String(e).split('\n').slice(0, 4).join(' ')); } }));
  await browser.close();
  console.log(`${engine}: ${results.filter(Boolean).length}/${results.length} checks around a conversation`);
  if (results.some((r) => !r)) process.exitCode = 1;
})().catch((e) => { console.error(e); process.exitCode = 1; });
