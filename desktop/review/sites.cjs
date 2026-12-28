// Several sites in the browser (2026-12-28) on a built desktop with the fixture bridge: the row of the sites opened, from the
// second one on, a click back to each, the rest behind its number, one that did not open; the one question that names them all;
// what the reply says about them. No model and no network is needed; about 10 seconds an engine.
//   PW=playwright ENGINE=webkit [SHOTS=folder] node review/sites.cjs http://127.0.0.1:1420
const fs = require('node:fs'), path = require('node:path'), audit = require('./audit.cjs');
const url = process.argv[2], engine = process.env.ENGINE || 'chromium', shots = process.env.SHOTS;
const results = [];
const check = (name, pass, detail = '') => { results.push(!!pass); if (!pass) console.log(`FAIL ${engine}: ${name}: ${typeof detail === 'string' ? detail : JSON.stringify(detail)}`); };
const same = (name, got, want) => check(name, JSON.stringify(got) === JSON.stringify(want), `${JSON.stringify(got)}, wanted ${JSON.stringify(want)}`);
const system = `(() => { const T = window.__TAURI_INTERNALS__, inv = T.invoke.bind(T), emit = T.emit.bind(T); window.__asked = []; window.__last = {};
  T.emit = (e, p) => { if (e === "tazuna-view" && p.msg?.blocks) window.__last[p.tid] = { ...window.__last[p.tid], ...p.msg }; return emit(e, p); };
  T.invoke = async (cmd, args, o) => { if (cmd === "browser" && args.msg.do === "go") { window.__asked.push(args.msg.url); return null; } if (cmd === "browser" && args.msg.do === "size") { window.__asked.push("size " + args.msg.size); return null; } if (cmd === "op" && args.msg.op === "answer") { window.__asked.push([args.msg.allow, args.msg.always]); return null; } return inv(cmd, args, o); }; })()`;
const SITES = ['a-first-site.example', 'www.second.example', 'third.example', 'a-site-with-quite-a-long-name-indeed.example', 'fifth.example', 'sixth.example', 'seventh.example', 'eighth-of-them.example', 'ninth.example'];
const bare = (h) => h.replace(/^www\./, ''), been = (n, bad = -1) => SITES.slice(0, n).map((h, i) => ({ url: `https://${h}/${i ? 'x' : ''}`, title: i === bad ? '' : `The page of ${h}`, failed: i === bad ? `${h} could not be reached.` : '' }));

async function open(browser, { w = 1440, h = 900, dark = false } = {}) {
  const context = await browser.newContext({ viewport: { width: w, height: h }, colorScheme: dark ? 'dark' : 'light', userAgent: 'Mozilla/5.0 (X11; Linux x86_64) Chrome/140' });
  await context.addInitScript(fs.readFileSync(path.join(__dirname, 'mock.js'), 'utf8')); await context.addInitScript(system);
  const p = await context.newPage(), errors = []; p.setDefaultTimeout(6000);
  p.on('pageerror', (e) => errors.push(String(e).split('\n')[0])); p.on('console', (m) => { if (m.type() === 'error') errors.push(m.text().slice(0, 200)); });
  await p.goto(url); await p.evaluate((t) => { localStorage.setItem('tazuna.setup', '1'); localStorage.setItem('tazuna.theme', t); }, dark ? 'dark' : 'light'); await p.reload(); await p.waitForTimeout(900);
  if (w < 1000) { await p.getByRole('button', { name: 'Conversations', exact: true }).click(); await p.waitForTimeout(300); }
  await p.locator('aside a', { hasText: 'Fix the flaky retry test' }).first().click(); await p.waitForTimeout(500);
  const t = { p, context, errors, wait: (ms) => p.waitForTimeout(ms), name: `${dark ? 'dark' : 'light'} ${w}`, asked: () => p.evaluate(() => window.__asked), row: p.getByRole('navigation', { name: 'Sites opened here' }) };
  t.is = async (f, ms = 4000) => { for (const end = Date.now() + ms; Date.now() < end; await t.wait(40)) if (await f()) return true; return false; };
  t.page = async (list, at, o = {}) => { await p.evaluate(({ list, at, o }) => { const T = window.__TAURI_INTERNALS__, tid = [...window.__SENT__].reverse().find((x) => x[0] === 'start')[1].tid;
    T.emit('tazuna-browser', { tid, page: { url: list[at]?.url ?? '', title: list[at]?.title ?? '', loading: false, failed: list[at]?.failed ?? '', back: at > 0, forward: false, holder: 'you', doing: '', size: 'fit', sound: '', picking: false, picks: [], servers: [], lately: [], sites: [], been: list, ...o } }); }, { list, at, o }); await t.wait(250); };
  t.view = (o) => p.evaluate((o) => { const T = window.__TAURI_INTERNALS__, tid = [...window.__SENT__].reverse().find((x) => x[0] === 'start')[1].tid; T.emit('tazuna-view', { tid, msg: { ...window.__last[tid], type: 'view', from: 0, calls_from: 0, subagents_from: 0, asking: null, ...o } }); }, o);
  t.clean = async (what) => { await t.wait(300); const a = await p.evaluate(audit); for (const c of Object.keys(a.contrast)) if (c.startsWith('rgba(0, 0, 0, 0)')) delete a.contrast[c]; check(`${t.name}: ${what}: nothing is cut or too pale`, !a.overflowX && !Object.keys(a.contrast).length && !(a.unreadable ?? []).length, { contrast: a.contrast, unreadable: a.unreadable }); if (shots) await p.screenshot({ path: `${shots}/sites-${engine}-${t.name}-${what}.png`.replaceAll(' ', '-') }); };
  return t;
}

async function row(t) {
  const n = (x) => `${t.name}: ${x}`, chips = () => t.row.locator('button:not([aria-haspopup])').allInnerTexts(), more = t.row.getByRole('button', { name: /more sites$/ }), now = () => t.row.locator('[aria-current=page]').allInnerTexts();
  await t.p.evaluate(() => dispatchEvent(new Event('tazuna-browse'))); await t.p.locator('[data-address]').waitFor();
  await t.page([], -1); same(n('nothing opened, no row'), await t.row.count(), 0); await t.page(been(1), 0); same(n('one site, no row: the address says it'), await t.row.count(), 0);
  await t.page(been(3), 2); same(n('from the second on, in the order they came'), await chips(), SITES.slice(0, 3).map(bare)); same(n('the one that is open is marked'), await now(), ['third.example']); await t.clean('three');
  const tall = await t.row.evaluate((e) => [e.getBoundingClientRect().height, ...[...e.children].map((c) => c.getBoundingClientRect().height)]); check(n('low, and yet large enough to press'), tall.every((h) => h >= 22 && h <= 28), tall);
  await t.row.getByRole('button', { name: 'second.example' }).click(); same(n('a click goes back to it, to the page last seen there'), (await t.asked()).at(-1), 'https://www.second.example/x');
  await t.page(been(3), 1); const had = (await t.asked()).length; await t.row.getByRole('button', { name: 'second.example' }).click(); same(n('the open one is not opened again'), (await t.asked()).length, had);
  // one that did not open: marked, and a click tries again
  await t.page(been(3, 1), 2); const bad = t.row.getByRole('button', { name: /second\.example/ }); same(n('one that did not open says so'), [await bad.getByLabel('Did not open:').count(), await bad.getAttribute('title')], [1, 'www.second.example could not be reached. Click to try again']); await t.clean('failed'); await bad.click(); same(n('and is tried again'), (await t.asked()).at(-1), 'https://www.second.example/x');
  // more than there is room for
  for (const at of [0, 4, 8]) {
    await t.page(been(9, 5), at); const seen = await chips(), left = Number((await more.innerText()).replace(/\D/g, '')), fits = await t.row.evaluate((e) => e.scrollWidth <= e.clientWidth && [...e.children].every((c) => c.getBoundingClientRect().right <= e.getBoundingClientRect().right + 0.5));
    check(n(`nine of them, the ${at + 1}th open: as many as fit, that one too`), fits && seen.length + left === 9 && seen.length >= 1 && (await now())[0] === bare(SITES[at]), [seen, left, fits, await now()]);
  }
  await t.clean('nine'); await more.click(); const menu = t.p.getByRole('menu', { name: 'Sites opened here' }), items = menu.getByRole('menuitem'); same(n('its number shows them all'), await items.count(), 9); check(n('with their titles, the failed one in words'), /The page of third\.example/.test(await items.nth(2).innerText()) && /Did not open/.test(await items.nth(5).innerText()), await menu.innerText());
  const inside = await menu.evaluate((e) => { const r = e.getBoundingClientRect(); return r.left >= 0 && r.right <= innerWidth && r.bottom <= innerHeight; }); check(n('inside the window'), inside); await t.clean('menu'); await items.nth(6).click(); same(n('a pick goes there'), [(await t.asked()).at(-1), await menu.count()], ['https://seventh.example/x', 0]);
  // (in a window where the panel lies over the conversation, a pick in its menus shut the panel)
  await t.p.getByRole('group', { name: 'The browser\'s bar' }).getByRole('button', { name: 'More', exact: true }).click(); await t.p.getByRole('menu', { name: 'The browser' }).getByRole('menuitem', { name: /^Phone/ }).click(); await t.wait(200); same(n('a pick in the browser’s own menu does it, and the panel stays'), [(await t.asked()).at(-1), await t.p.locator('[data-address]').count()], ['size phone', 1]);
  await t.page(been(9, 5), 8); await more.focus(); await t.p.keyboard.press('Enter'); await menu.waitFor(); await t.p.keyboard.press('Escape'); await t.wait(200); same(n('Escape closes the menu'), await menu.count(), 0);
}

async function question(t) {
  const n = (x) => `${t.name}: ${x}`, ask = (o) => t.view({ asking: { id: `q${Math.random()}`, tool: 'mcp__tazuna_window__browser', what: '', note: '', once: false, queued: 0, page: { kind: 'site', ...o } } }), card = t.p.locator('[data-asking], .tz-enter').filter({ has: t.p.getByRole('button', { name: /^Allow/ }) }).last();
  await ask({ host: 'third.example' }); await card.waitFor(); check(n('one site is asked about by its name'), /Let tazuna work on third\.example\?/.test(await card.innerText()) && await card.getByRole('button', { name: /^Always on this site/ }).count() === 1, await card.innerText());
  await ask({ host: SITES[0], hosts: SITES.map(bare) }); check(n('several in one question, each by its name'), await t.is(async () => { const s = await card.innerText(); return /Let tazuna work on these 9 sites\?/.test(s) && SITES.every((h) => s.includes(bare(h))); }), await card.innerText()); await t.clean('question');
  await t.wait(500); await card.getByRole('button', { name: /^Always on these sites/ }).click(); same(n('always holds for them all'), (await t.asked()).at(-1), [true, true]);
  // what the reply says: how many it opened, one that failed not among them
  const step = (id, on, bad) => ({ kind: 'tool', id, name: 'browser', input: { do: [{ do: 'open', on }, { do: 'look' }] }, result: bad ? `1. open: ${on} could not be reached.\n(not done after that: look)` : `1. opened ${on}\n2. looked`, error: !!bad, declined: false, secs: 1, running: false, stopped: false, sub: null });
  await t.view({ activity: 'Ready', blocks: [{ kind: 'prompt', text: 'Look at these three' }, step('a', 'one.example'), step('b', 'two.example', true), step('c', 'three.example'), { kind: 'text', live: false, text: 'Three is the calmest.' }] });
  check(n('the reply says how many it opened'), await t.is(async () => /opened 2 sites/i.test(await t.p.locator('main').innerText())), (await t.p.locator('main').innerText()).slice(0, 300)); await t.clean('reply');
}

(async () => {
  if (!url) throw new Error('usage: node review/sites.cjs URL'); if (shots) fs.mkdirSync(shots, { recursive: true });
  const browser = require('./tiles.cjs')(await require(process.env.PW || 'playwright')[engine].launch(), check);
  try {
    await Promise.all([[row, {}], [row, { dark: true }], [row, { w: 1100, h: 700 }], [question, {}], [question, { w: 760, h: 640, dark: true }]].map(async ([run, how]) => {
      let t; try { t = await open(browser, how); await run(t); } catch (e) { check(`${run.name} ran to its end`, false, String(e).split('\n').slice(0, 3).join(' ')); }
      if (t) { same(`${t.name}: ${run.name}: no page errors`, t.errors, []); await t.context.close(); }
    }));
  } finally { await browser.close(); }
  console.log(`${engine}: ${results.filter(Boolean).length}/${results.length} checks passed`);
  if (results.some((r) => !r)) process.exitCode = 1;
})().catch((e) => { console.error(e); process.exitCode = 1; });
