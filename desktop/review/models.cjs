// Choosing a model (design review 33) on a built desktop with a stand-in for the core's lists: one model on several
// providers, effort levels per route, pins that lose their key or their model, prices and rows that change while the picker
// is open, lists that cannot be renewed, and the question before a paid model. No model is needed; about 20 seconds an engine.
//   PW=playwright ENGINE=webkit node review/models.cjs http://127.0.0.1:1420
const fs = require('node:fs'), path = require('node:path');
const url = process.argv[2], engine = process.env.ENGINE || 'chromium', only = process.env.ONLY ? process.env.ONLY.split(',') : null;
const results = [];
const check = (name, pass, detail = '') => { results.push(!!pass); if (!pass) console.log(`FAIL ${engine}: ${name}: ${typeof detail === 'string' ? detail : JSON.stringify(detail)}`); };
const same = (name, got, want) => check(name, JSON.stringify(got) === JSON.stringify(want), `${JSON.stringify(got)}, wanted ${JSON.stringify(want)}`);

const five = ['low', 'medium', 'high', 'xhigh', 'max'];
/** The core's row of a model on a provider (src/main.rs `app_models`): one that can be picked whole, one that cannot compact. */
const on = (provider, model, price, efforts = five, more = {}) => ({ model, label: model, place: provider, provider, url: `https://${provider.toLowerCase().replace(/\W+/g, '-')}.example/v1`, key_env: `${provider.toUpperCase().replace(/\W+/g, '_')}_API_KEY`,
  efforts, effort: efforts.includes('high') ? 'high' : efforts[0] ?? null, price, bench: '', why_not: null, model_server: false, current: false, ...more });
const off = (provider, model, price, why_not = 'no key') => ({ model, provider, price, why_not, no_key: why_not === 'no key' });
const claude = (model, label, more = {}) => ({ ...on('Claude', model, 'plan'), label, url: null, key_env: null, effort: 'medium', ...more });
const fill = (provider, n, at = 0) => Array.from({ length: n }, (_, i) => on(provider, `${provider.toLowerCase().replace(/\W+/g, '-')}-model-${at + i + 1}`, `${i + 1} / 0.1 / ${2 * (i + 1)}`));
const LIST = () => [
  claude('claude-opus-5-6', 'Opus 5.6', { current: true }), claude('claude-sonnet-5-6', 'Sonnet 5.6'),
  on('Mortera', 'glm-5.4', '0.0735 / 0.0123 / 0.205', ['low', 'high', 'max']), on('Mortera', 'deepseek-v4.1-flash', '0.0307 / 0.00123 / 0.0613', ['none', 'low', 'high', 'max']), on('Mortera', 'gpt-oss-120b', '0 / 0 / 0', ['low', 'medium', 'high']), ...fill('Mortera', 12),
  on('OpenRouter', 'z-ai/glm-5.4', '1.4 / 0.26 / 4.4', ['low', 'high', 'max']), on('OpenRouter', 'z-ai/glm-5.4-air', '0.2 / 0.03 / 1.1'), on('OpenRouter', 'deepseek/deepseek-v4.1-flash', '0.13 / 0.002 / 0.59', ['none', 'low', 'high', 'max']), on('OpenRouter', 'openrouter/auto', 'varies'), ...fill('OpenRouter', 12),
  on('SubRouter', 'glm-5.4', 'from 0.116 / – / 0.366', five, { place: 'SubRouter, 12 providers' }), on('SubRouter', 'deepseek-v4.1-flash', 'from 0.00075 / – / 0.003', five, { place: 'SubRouter, 31 providers' }),
  on('Qwen Cloud Token Plan', 'glm-5.4', 'plan', ['low', 'high', 'max']), on('Caffeine', 'deepseek-v4.1-flash', '0.2 / 0.05 / 0.5', []),
  off('Chutes', 'zai-org/glm-5.4', '0.2 / 0.8', 'not trusted: the code would go to llm.chutes.ai'), off('Groq', 'gpt-oss-120b', '0.15 / 0.6'),
];
const NOW = () => Math.floor(Date.now() / 1000);
const LISTS = (at = NOW() - 720) => ['OpenRouter', 'SubRouter', 'Mortera', 'Qwen Cloud Token Plan', 'Caffeine'].map((provider) => ({ provider, state: 'ready', at, refreshing: false, failed: null }));
// the core's answers, kept over a reload as its files are; a test changes `__core` and says so (`__said`)
const core = `(() => {
  const T = window.__TAURI_INTERNALS__, inv = T.invoke.bind(T), S = window.__core = JSON.parse(sessionStorage.getItem("models.core") ?? "null") ?? { choices: null, catalogs: [] };
  const mine = JSON.parse(sessionStorage.getItem("models.mine") ?? "null"); if (mine) for (const [k, v] of Object.entries(mine)) localStorage.setItem(k, v);
  window.addEventListener("pagehide", () => { sessionStorage.setItem("models.core", JSON.stringify(S)); sessionStorage.setItem("models.mine", JSON.stringify({ ...localStorage })); });
  const raw = (tid, msg) => setTimeout(() => { for (const id of T.h["tazuna-view"] || []) T.cbs[id]({ event: "tazuna-view", id: 1, payload: JSON.parse(JSON.stringify({ tid, msg })) }); }, 5);
  window.__tid = () => [...window.__SENT__].reverse().find((x) => x[0] === "start")[1].tid;
  const models = (tid) => raw(tid, { type: "models", choices: S.choices, rebuild: null, cautions: S.cautions ?? {}, catalogs: S.catalogs, servers: [] });
  window.__said = (light) => (light ? raw(window.__tid(), { type: "model_lists", catalogs: S.catalogs }) : models(window.__tid()));
  const cur = () => S.choices.find((c) => c.current);
  const view = (tid) => { const c = cur(); raw(tid, { type: "view", from: 0, model: c.model, effort: c.effort, cwd: S.cwd ?? "/Users/x", profile: S.cwd ? "repo" : "chat", session_id: S.id ?? null, mode: "auto", cost: 0, usage: { input: 0, cache_write: 0, cache_read: 0, output: 0 }, turns: 0, context: 0,
    context_window: 200000, changes: [], edit_points: [], calls: [], limits: null, balance: 1, activity: "Ready", blocks: S.blocks ?? [] }); };
  window.__view = () => view(window.__tid());
  T.invoke = async (cmd, args, o) => {
    if (cmd !== "op" || !S.choices) return inv(cmd, args, o);
    const m = args.msg, tid = args.tid;
    if (["models", "model", "effort", "seller_costs", "seller_facts", "refresh_model_list", "worktree_new"].includes(m.op)) window.__SENT__.push([cmd, args]);
    if (m.op === "seller_facts") {
      raw(tid, { type: "seller_facts", req: m.req - 1, facts: { audited: false, sellers: {} }, done: true });
      raw(tid, { type: "seller_facts", req: m.req, facts: S.facts ?? null, done: !S.later, error: S.why });
      if (S.later) window.__later = () => raw(tid, { type: "seller_facts", req: m.req, facts: S.later, done: true });
      return null;
    }
    if (m.op === "seller_costs") {
      raw(tid, { type: "seller_costs", req: m.req - 1, costs: {} });
      raw(tid, { type: "seller_costs", req: m.req, costs: S.costs ?? null, waits: S.waits ?? null });
      return null;
    }
    if (m.op === "models") return models(tid), null;
    if (m.op === "worktree_new") { const n = S.trees = (S.trees ?? 0) + 1; raw(tid, { type: "worktree", path: "/Users/x/wt-" + n, branch: "tazuna/wt-" + n, port: 4000 + 10 * n, copied: [] }); return null; }
    if (m.op === "refresh_model_list") return null;
    if (m.op === "model") { for (const c of S.choices) {
      const pin = c.sellers?.find((s) => s.model === m.model);
      c.current = !c.why_not && (c.model === m.model || !!pin) && (c.url ?? null) === (m.url ?? null);
      if (c.current && c.sellers) { c.seller = pin?.name; c.seller_model = pin?.model; }
      if (c.current && m.effort) c.effort = m.effort;
    } view(tid); return null; }
    if (m.op === "effort") { cur().effort = m.effort; view(tid); return null; }
    return inv(cmd, args, o);
  };
})()`;

async function open(browser, { w = 1280, h = 860, keys = {}, change = null, cwd = null, resume = null } = {}) {
  const context = await browser.newContext({ viewport: { width: w, height: h }, userAgent: 'Mozilla/5.0 (X11; Linux x86_64) Chrome/140' });
  await context.addInitScript(fs.readFileSync(path.join(__dirname, 'mock.js'), 'utf8')); await context.addInitScript(core);
  const p = await context.newPage(), errors = []; p.setDefaultTimeout(8000);
  p.on('pageerror', (e) => errors.push(String(e).split('\n')[0])); p.on('console', (m) => { if (m.type() === 'error' && !/Failed to load resource/.test(m.text())) errors.push(m.text().slice(0, 200)); });
  await p.goto(url);
  const data = { choices: LIST(), catalogs: LISTS(), cwd }; change?.(data);
  await p.evaluate(([data, keys]) => { Object.assign(window.__core, data); localStorage.setItem('tazuna.setup', '1'); for (const [k, v] of Object.entries(keys)) localStorage.setItem(k, typeof v === 'string' ? v : JSON.stringify(v)); }, [data, keys]);
  await p.reload(); await p.waitForTimeout(700);
  if (resume) { await p.getByText(resume, { exact: true }).first().click(); await p.waitForTimeout(400); }
  await p.evaluate(() => window.__view()); await p.waitForTimeout(150);
  // (by its role: the window's own tooltip takes a title away while the pointer is on the button)
  const wait = (ms) => p.waitForTimeout(ms), pill = p.locator('[data-composer] button[aria-haspopup=dialog]').last(), picker = p.getByRole('dialog', { name: 'Model and effort' }), flat = (s) => s.replace(/\s+/g, ' ').trim();
  const t = { p, context, wait, errors, picker, k: p.keyboard, m: p.mouse,
    open: async () => { if (!(await picker.count())) await pill.click(); await wait(250); }, shut: async () => { await p.keyboard.press('Escape'); await wait(200); },
    find: async (text) => { await picker.getByRole('textbox').fill(text); await wait(200); },
    /** the list as it reads: a heading, then its rows */
    list: () => picker.evaluate((e) => [...e.querySelectorAll('.font-semibold')].filter((h) => h.parentElement.querySelector('[data-row]')).map((h) => { const f = (x) => x.innerText.replace(/\s+/g, ' ').trim(); return [f(h), [...h.parentElement.querySelectorAll('button[data-row]')].map(f)]; })),
    group: async (name) => (await t.list()).find(([h]) => h.startsWith(name))?.[1] ?? null,
    row: (text) => picker.locator('button[data-row]', { hasText: text }).first(),
    strip: () => picker.locator('div[aria-live]').innerText({ timeout: 300 }).then(flat, () => ''),
    fresh: () => picker.locator('span[aria-live]').innerText({ timeout: 300 }).then(flat, () => ''),
    core: async (f, a, light) => { await p.evaluate(f, a); await p.evaluate((l) => window.__said(l), !!light); await wait(150); },
    sent: (op) => p.evaluate((op) => window.__SENT__.filter((x) => x[0] === 'op' && x[1].msg.op === op).map((x) => x[1].msg), op),
    pill: () => pill.innerText().then(flat),
    kept: (k) => p.evaluate((k) => JSON.parse(localStorage.getItem(k) ?? 'null'), k) };
  return t;
}
const key = (c) => `${c.model}|${c.url ?? ''}|${c.key_env ?? ''}|${c.label ?? ''}`;
const row = (provider, model) => LIST().find((c) => c.provider === provider && c.model === model);
const parts = {
  // one model on five providers: together in a search, each with its levels and its price, the terms of none in the way
  async routes(t) {
    await t.open(); await t.find('glm 5.4');
    const l = await t.list(), g = l[0];
    same('the routes of one ID stand under its name', g?.[0], 'GLM-5.4 4 providers');
    same('each with its levels and its price', g?.[1], ['Mortera low, high, max 0.073 / 0.012 / 0.2', 'OpenRouter low, high, max 1.4 / 0.26 / 4.4', 'SubRouter low to max from 0.12 / – / 0.37', 'Qwen Cloud Token Plan low, high, max on your plan']);
    same('another ID stays apart', l[1], ['OpenRouter', ['GLM-5.4 Air 0.2 / 0.03 / 1.1']]);
    same('one that cannot run is counted, not mixed in', await t.picker.getByText("more that can't run yet").innerText().catch(() => ''), "1 more that can't run yet");
    check('its levels and where it starts, on a hover', /effort low, high, max, starts at high/.test((await t.row('Mortera').getAttribute('title')) ?? ''), await t.row('Mortera').getAttribute('title'));
    await t.k.press('ArrowDown'); await t.k.press('ArrowDown'); await t.k.press('ArrowDown'); await t.k.press('Enter'); await t.wait(250);
    same('the keys take the third', (await t.sent('model')).at(-1)?.key_env, 'SUBROUTER_API_KEY');
    await t.open(); same('the conversation is on it', (await t.list())[0], ['Current SubRouter Compare 4 providers', ['GLM-5.4 from 0.12 / – / 0.37']]);
    await t.picker.getByRole('button', { name: 'Compare 4 providers' }).click(); await t.wait(200);
    same('Compare puts it first among them', (await t.group('GLM-5.4'))?.map((r) => r.split(' ')[0]), ['SubRouter', 'Mortera', 'OpenRouter', 'Qwen']);
    same('and marks it', await t.picker.locator('.bg-selected svg.lucide-check').count(), 1);
    await t.find('deepseek flash'); same('a route without levels says so', (await t.group('DeepSeek V4.1 Flash'))?.find((r) => r.startsWith('Caffeine')), 'Caffeine no effort levels 0.2 / 0.05 / 0.5');
    await t.find('openrouter glm'); same('a provider named: its models under its name', (await t.list())[0], ['OpenRouter', ['GLM-5.4 1.4 / 0.26 / 4.4', 'GLM-5.4 Air 0.2 / 0.03 / 1.1']]);
  },
  // a price that is not one: the lowest of many providers, a router's, and free
  async prices(t) {
    await t.open();
    same('only what costs nothing is free', (await t.group('Free'))?.map((r) => r.split(' 0')[0].trim()), ['GPT OSS 120B Mortera free']);
    await t.find('auto'); check('a router says its price varies', /varies$/.test((await t.group('OpenRouter'))?.[0] ?? ''), (await t.list())[0]);
    await t.find('subrouter deepseek'); check('several behind one route: from', /from 0\.00075 \/ – \/ 0\.003$/.test((await t.group('SubRouter'))?.[0] ?? ''), (await t.list())[0]);
    check('said in full on a hover', /from \$0\.00075 \/ – \/ \$0\.003 per M tokens \(in \/ cached \/ out\), by the provider that answers/.test((await t.row('DeepSeek').getAttribute('title')) ?? ''), await t.row('DeepSeek').getAttribute('title'));
  },
  // eight pins: all there with what tells them apart, and one that cannot run says why instead of leaving
  async pins(t) {
    await t.open(); const g = await t.group('Pinned');
    same('every pin is listed', g?.length, 8);
    check('a line each', (await t.row('OpenRouter').boundingBox()).height < 36, await t.row('OpenRouter').boundingBox());
    same('with provider, levels and price', g?.slice(0, 2), ['GLM-5.4 Mortera low, high, max 0.073 / 0.012 / 0.2', 'GLM-5.4 OpenRouter low, high, max 1.4 / 0.26 / 4.4']);
    await t.core(() => { const S = window.__core; S.choices = S.choices.map((c) => (c.provider === 'OpenRouter' ? { model: c.model, provider: c.provider, price: c.price, why_not: 'no key', no_key: true } : c)).filter((c) => !(c.provider === 'Mortera' && c.model === 'glm-5.4')); });
    await t.shut(); await t.open(); const h = await t.group('Pinned');
    same('none leaves without a word', h?.length, 8);
    same('one whose key is gone says what it needs', h?.[1], 'GLM-5.4 OpenRouter needs a key 1.4 / 0.26 / 4.4');
    same('no name, provider or reason is cut', await t.picker.evaluate((e) => [...e.querySelectorAll('[aria-label=Pinned] [data-row][title]')].filter((b) => /needs a key/.test(b.innerText)).map((b) => b.querySelector('.truncate')).filter((x) => x.scrollWidth > x.clientWidth).length), 0);
    same('one its provider dropped says so', h?.[0], 'GLM-5.4 Mortera not in the provider’s list now 0.073 / 0.012 / 0.2');
    const star = t.picker.getByRole('button', { name: 'Unpin GLM-5.4 on Mortera' }); same('and can be unpinned', await star.count(), 1);
    if (await star.count()) { await star.click(); await t.wait(150); same('the rows hold still as it goes', (await t.group('Pinned'))?.length, 8); await t.shut(); await t.open(); same('gone the next time', (await t.group('Pinned'))?.length, 7); }
    await t.p.reload(); await t.wait(800); await t.p.evaluate(() => window.__view()); await t.wait(150); await t.open(); same('kept over a restart', (await t.group('Pinned'))?.length, 7);
  },
  // a pin whose price moved since you last looked
  async moved(t) {
    await t.open(); await t.shut();
    await t.core(() => { window.__core.choices.find((c) => c.provider === 'OpenRouter' && c.model === 'z-ai/glm-5.4').price = '2.8 / 0.5 / 8.8'; });
    await t.open(); same('says what it was', (await t.group('Pinned'))?.[1], 'GLM-5.4 OpenRouter was 1.4 / 4.4 low, high, max 2.8 / 0.5 / 8.8');
    check('all of it on the hover', /was \$1\.4 \/ \$0\.26 \/ \$4\.4 per M/.test((await t.row('was').getAttribute('title')) ?? ''), await t.row('was').getAttribute('title'));
    await t.shut(); await t.open(); same('once', (await t.group('Pinned'))?.[1], 'GLM-5.4 OpenRouter low, high, max 2.8 / 0.5 / 8.8');
  },
  // the pins on one task: chosen already, told apart by their provider
  async compare(t) {
    await t.open(); await t.picker.getByRole('button', { name: /^Compare on a task/ }).click(); await t.wait(300);
    const d = t.p.getByRole('dialog', { name: 'Try on several models' });
    same('the first four pins, each with its provider and effort', (await d.locator('.rounded-full.bg-accent-soft').allInnerTexts()).map((s) => s.replace(/\s+/g, ' ').trim()), ['GLM-5.4Mortera, high', 'GLM-5.4OpenRouter, low', 'GLM-5.4SubRouter, high', 'DeepSeek V4.1 FlashMortera, high']);
    same('it opens on the pins', [await d.getByRole('tab', { name: 'Pinned' }).getAttribute('aria-selected'), await d.getByRole('checkbox').count()], ['true', 8]);
    await d.getByRole('button', { name: 'Remove GLM-5.4 on SubRouter' }).click(); await t.wait(100);
    await d.getByRole('textbox', { name: 'Task' }).fill('Fix the retry'); same('ready to go', await d.getByRole('button', { name: 'Start 3 lanes' }).isEnabled(), true);
    await d.getByRole('button', { name: 'Start 3 lanes' }).click(); await t.wait(1500); same('each lane runs at the effort shown', (await t.sent('model')).map((m) => `${m.key_env} ${m.effort}`), ['MORTERA_API_KEY high', 'OPENROUTER_API_KEY low', 'MORTERA_API_KEY high']);
  },
  // lists that arrive while you choose: nothing moves under the pointer, prices change in place, what is gone cannot be taken
  async still(t) {
    await t.open(); const at = (s) => t.row(s).boundingBox().then((b) => b && Math.round(b.y)), target = 'Mortera Model 3';
    await t.row(target).scrollIntoViewIfNeeded(); await t.wait(100); const b = await t.row(target).boundingBox(); await t.m.move(b.x + 60, b.y + 8); await t.m.move(b.x + 64, b.y + 9); await t.wait(100);
    const y = await at(target), tall = () => t.picker.evaluate((e) => e.querySelector('.overflow-auto:has([role=group])').clientHeight), room = await tall();
    await t.core((extra) => { const S = window.__core, i = S.choices.findIndex((c) => c.provider === 'Mortera'); S.choices.splice(i, 0, ...extra); S.choices = S.choices.filter((c) => c.model !== 'mortera-model-4'); S.choices.find((c) => c.model === 'mortera-model-3').price = '9 / 0.9 / 18'; },
      Array.from({ length: 6 }, (_, i) => on('Mortera', `a-new-one-${i}`, '0 / 0 / 0')));
    same('the row stays under the pointer', await at(target), y); same('and the list keeps its height', await tall(), room);
    same('with its new price beside the old', (await t.row(target).innerText()).replace(/\s+/g, ' ').trim(), 'Mortera Model 3 was 3 / 6 9 / 0.9 / 18');
    const sent = (await t.sent('model')).length, gone = t.row('Mortera Model 4');
    check('one that has gone says so', /not in the provider’s list now/.test(await gone.innerText().catch(() => '')), await gone.innerText().catch(() => 'no row'));
    await gone.click({ timeout: 800 }).catch(() => {}); await t.wait(150); same('and cannot be taken', [(await t.sent('model')).length - sent, await t.picker.count()], [0, 1]);
    same('the new ones wait', await t.fresh(), 'Show 6 new');
    await t.picker.getByRole('button', { name: 'Show 6 new' }).click(); await t.wait(200); check('and come when asked', !!(await t.row('A New One 0').count()) && (await t.fresh()) === '', await t.fresh());
    await t.shut(); await t.open(); await t.core((x) => { window.__core.choices.push(x); }, on('Mortera', 'late-one', '1 / 1 / 1')); await t.find('late one');
    same('lists that come before you touch it just join', [(await t.group('Mortera'))?.length ?? 0, await t.fresh()], [1, '']);
    // the keyboard: the focus stays where it was
    await t.shut(); await t.open(); await t.k.press('ArrowDown'); await t.k.press('ArrowDown'); const focus = () => t.p.evaluate(() => document.activeElement.innerText.replace(/\s+/g, ' ').trim()), f = await focus();
    await t.core((x) => { window.__core.choices.splice(1, 0, ...x); }, Array.from({ length: 3 }, (_, i) => claude(`claude-new-${i}`, `New ${i}`))); same('the focus too', await focus(), f);
  },
  // a provider that is down: its models stay, their age is said, and one click tries again
  async offline(t) {
    await t.open(); same('nothing to say while all is well', await t.strip(), '');
    const again = t.picker.getByRole('button', { name: 'Refresh model lists' }); same('every list can be read again', await again.count(), 1);
    check('with the age of the oldest', /oldest: 12 min ago/.test((await again.getAttribute('title').catch(() => '')) ?? ''));
    await again.click({ timeout: 800 }).catch(() => {}); await t.wait(100); same('it asks for all of them', (await t.sent('refresh_model_list')).at(-1), { op: 'refresh_model_list' });
    await t.core(() => { for (const c of window.__core.catalogs) c.refreshing = true; }, null, true); same('busy meanwhile', [await again.getAttribute('aria-busy').catch(() => null), await again.isDisabled().catch(() => null)], ['true', true]);
    const at = NOW() - 5 * 3600 - 60;
    await t.core((at) => { for (const c of window.__core.catalogs) { c.refreshing = false; if (c.provider === 'Mortera') Object.assign(c, { at, failed: "couldn't reach mortera.cloud" }); else c.at = Math.floor(Date.now() / 1000); } }, at, true);
    same('the one that failed, how old its copy is, and why', await t.strip(), "Mortera List from 5 h ago Couldn't reach mortera.cloud. Prices may have changed since. Try again");
    await t.find('mortera glm'); same('its models are still there', (await t.group('Mortera'))?.length, 1);
    await t.picker.getByRole('button', { name: 'Try again' }).click({ timeout: 800 }).catch(() => {}); await t.wait(100); same('Try again asks that provider', (await t.sent('refresh_model_list')).at(-1), { op: 'refresh_model_list', provider: 'Mortera' });
    await t.core((at) => { for (const c of window.__core.catalogs) Object.assign(c, { at, failed: 'no answer' }); }, at, true); same('all of them down: one line', await t.strip(), 'OpenRouter, SubRouter and 3 more Lists from 5 h ago These couldn’t be read again. Prices may have changed since. Try again');
    await t.core(() => { for (const c of window.__core.catalogs) Object.assign(c, { at: Math.floor(Date.now() / 1000), failed: null }); }, null, true); same('back: nothing to say', await t.strip(), '');
    await t.core(() => { Object.assign(window.__core.catalogs[4], { state: 'unavailable', at: null, failed: 'caffeine.ai refused the key' }); }, null, true); same('one never read says why', await t.strip(), 'Caffeine Model list unavailable A key is configured, but caffeine.ai refused the key. Retry list');
  },
  // the question before a paid model: once, and again when it costs clearly more than you said yes to
  async paid(t) {
    const box = t.p.getByRole('textbox', { name: 'Message' }), send = async () => { await box.fill('hello'); await t.k.press('Enter'); await t.wait(200); }, asks = () => t.p.getByText(/^This goes to/).innerText({ timeout: 300 }).then((s) => s.replace(/\s+/g, ' '), () => '');
    const n = () => t.p.evaluate(() => window.__SENT__.filter((x) => x[0] === 'send').length);
    await t.open(); await t.find('mortera glm'); await t.k.press('Enter'); await t.wait(200); await t.p.evaluate(() => window.__said()); await t.wait(150);
    await send(); check('asked the first time', /GLM-5\.4 on Mortera, a paid API/.test(await asks()), await asks()); await t.p.getByRole('button', { name: 'Send', exact: true }).first().click(); await t.wait(250); same('sent on yes', await n(), 1);
    await t.p.evaluate(() => window.__view()); await t.wait(150); await send(); same('not asked again', [await asks(), await n()], ['', 2]);
    await t.core(() => { window.__core.choices.find((c) => c.current).price = '0.0835 / 0.0123 / 0.215'; }); await t.p.evaluate(() => window.__view()); await t.wait(150); await send(); same('nor for a little more', [await asks(), await n()], ['', 3]);
    await t.core(() => { window.__core.choices.find((c) => c.current).price = '0.3 / 0.03 / 0.9'; }); await t.p.evaluate(() => window.__view()); await t.wait(150); await send();
    same('asked again when it is far dearer, with both prices', await asks(), 'This goes to GLM-5.4 on Mortera, which now costs $0.3 / $0.03 / $0.9 per M tokens (in / cached / out), up from 0.073 / 0.012 / 0.2. Paid spend stops at your cap per 24 hours (Settings).'); same('nothing sent meanwhile', await n(), 3);
  },
  // every current model with every search and filter: the picker stays, no heading without rows, no route twice
  async any(t) {
    const bad = [], qs = ['', 'glm', 'glm 5.4', 'openrouter glm', 'subrouter', 'mortera glm 5.4', 'deepseek flash', 'free', 'plan', 'groq', 'air', 'nothing like it'];
    for (const at of ['Opus 5.6|Claude', 'z-ai/glm-5.4|OpenRouter', 'glm-5.4|SubRouter', 'glm-5.4|Qwen Cloud Token Plan', 'deepseek-v4.1-flash|Caffeine', 'gpt-oss-120b|Mortera', 'gone-1|Gone']) {
      const [model, provider] = at.split('|'); await t.shut();
      await t.core(([m, p]) => { for (const c of window.__core.choices) c.current = c.provider === p && (c.model === m || c.label === m); }, [model, provider]); await t.open();
      for (const tab of await t.picker.getByRole('tab').allInnerTexts()) {
        await t.picker.getByRole('tab', { name: tab, exact: true }).click();
        for (const q of qs) {
          await t.picker.getByRole('textbox').fill(q, { timeout: 1500 }).catch(() => {}); await t.wait(12);
          const say = await t.p.evaluate(() => { const d = document.querySelector('[role=dialog][aria-label="Model and effort"]'); if (!d) return 'the picker went'; const g = [...d.querySelectorAll('[role=group][aria-label]')].filter((x) => x.querySelector('.font-semibold'));
            if (g.some((x) => !x.querySelector('[data-row]'))) return 'a heading without rows'; const r = g.flatMap((x) => [...x.querySelectorAll('button[data-row]')].map((b) => b.title)).filter((x) => /https?:|per M|plan/.test(x)); return new Set(r).size === r.length ? '' : `twice: ${r.find((x, i) => r.indexOf(x) !== i)}`; });
          if (say) { bad.push(`${at}, ${tab}, “${q}”: ${say}`); if (say === 'the picker went') return same('any search with any model', bad.slice(0, 3), []); }
        }
      }
    }
    same('any search with any model', bad.slice(0, 3), []);
  },
  // far more models than the 300 rows drawn, the current one past them all: one letter took the picker, and its button
  async many(t) {
    const went = [], all = await t.p.evaluate(() => window.__core.choices.filter((c) => !c.why_not && `${c.label} ${c.model} ${c.place} ${c.provider}`.toLowerCase().includes('o')).length); await t.open();
    for (const k of 'opus') { await t.k.type(k); await t.wait(120); if (!(await t.picker.count())) went.push(k); if (k !== 'o') continue;
      const l = await t.list(); same('one letter: the current model among its providers, first', [l[0]?.[0], l[0]?.[1].map((r) => r.split(' ')[0])], ['Opus 5.6 2 providers', ['Claude', 'OpenRouter']]);
      same('no group of one provider', l.map(([h]) => h).filter((h) => /\b1 providers/.test(h)), []);
      same('300 rows, the rest counted', [l.reduce((n, [, r]) => n + r.length, 0), await t.picker.getByText(/more: narrow the search$/).innerText().catch(() => '')], [300, `${all - 300} more: narrow the search`]); }
    same('the picker stays with every letter', went, []); same('and so does its button', await t.pill().catch(() => 'gone'), 'Opus 5.6, medium');
    same('the whole word finds both', (await t.list())[0]?.[1].length, 2);
  },
  // the picker throwing for whatever reason (here a price that is none): said in its place, its button stays, a way back
  async broken(t) {
    const box = t.p.getByRole('textbox', { name: 'Message' }), failed = t.p.getByRole('menu').filter({ hasText: 'The model list stopped working' }), again = t.p.getByRole('menuitem', { name: 'Open it again' });
    await box.fill('half a message'); await t.open(); await t.find('glm');
    same('it says so, its button stays', [await failed.count(), await t.pill().catch(() => 'gone')], [1, 'Opus 5.6, medium']);
    same('the way back has the focus', await again.evaluate((e) => e === document.activeElement).catch(() => false), true);
    await t.k.press('Enter'); await t.wait(250); same('and opens it, its search empty', [await failed.count(), await t.picker.getByRole('textbox').inputValue({ timeout: 500 }).catch(() => 'gone'), (await t.list().catch(() => []))[0]?.[0]], [0, '', 'Current Claude Compare 2 providers']);
    await t.find('glm').catch(() => {}); await t.shut(); same('Esc shuts it', [await failed.count(), await t.pill().catch(() => 'gone')], [0, 'Opus 5.6, medium']);
    same('the message is untouched', await box.inputValue(), 'half a message');
    check('the error is the one made here', t.errors.length > 0 && t.errors.every((e) => /startsWith/.test(e)), t.errors); t.errors.length = 0;
  },
  // an Antseed model's sellers in a window of their own: every number an order, what is on its way, the chosen one in words
  async sellers(t) {
    const model = 'deepseek-v4.1-flash-1214', id = (c) => c.repeat(40) + '@' + model, now = NOW();
    await t.core(({ model, ids, now }) => {
      const seller = (i, name, price, more) => ({ model: ids[i], name, price, prices: price.split(' / ').map(Number), context_window: i === 2 ? 1050000 : null, success: 0.97, trust: 55, first_token_ms: null, ...more });
      const S = window.__core, c = S.choices.find((r) => r.current);
      Object.assign(c, { model, label: model, provider: 'Antseed', url: 'https://gateway.example/v1', key_env: 'ANTSEED_API_KEY', price: '0.0025 / 0.0005 / 0.01', sellers: [
        seller(0, 'Token', '0.0025 / 0.0005 / 0.01'), seller(1, 'Unknown', '0.01 / 0.01 / 0.02', { success: null, trust: null }), seller(2, 'Best', '0.01 / 0.0097 / 0.014', { first_token_ms: 2210, trust: 38 }), seller(3, 'Tie', '1 / 0.1 / 3', { success: 0.5 }) ] });
      S.costs = { [ids[0]]: 0.0036, [ids[2]]: 0.0016, [ids[3]]: 0.0016 };
      const wait = (first_ms, whole, own = null) => ({ price: 0.00003, seconds: 6.2, success: 0.95, first_ms, whole, own });
      S.waits = { [ids[0]]: wait(null, null), [ids[2]]: wait(620, { tps: 55.4, calls: 39 }, { worked: (now - 7200) * 1000, failed: null }), [ids[3]]: wait(8100, null, { worked: null, failed: (now - 600) * 1000 }) };
      const audit = (state, wrong) => ({ state, asked: 100, wrong, usual: 6, at: 1798413423 }), fact = (check, cached, calls, per_m, audit = null, more = {}) => ({ check, audit, cached, calls, days: 7, per_m, guess: cached == null, free: null, live: null, trust: null, ...more });
      const free = (calls, tiers, more = {}) => ({ calls, each: calls ?? 100, ip: 3 * (calls ?? 100), ms: 86400000, stakers: calls == null, tiers, ...more });
      const trust = (more) => ({ score: 42, stake: 14, use: 5, identity: 9, kind: 'github', free: 5, checks: 9, right: 10, wrong: 1, wash: false, ...more });
      const sellers = { [ids[0]]: fact('diff', 0.4, 60, 0.0017, audit('diff', 26), { trust: trust({ wash: true, score: 0 }), copied: 45 }),
        [ids[1]]: fact(null, null, null, 0.0101, { state: 'expired', asked: null }, { free: free(null, [[250, 100], [2500, null]]) }),
        [ids[2]]: fact('same', 0.954, 3207, 0.00981, audit('verified', 1), { free: free(50, [[250, 500], [1924, 1000], [100000, null]]), trust: trust(), live: { h1: 12, h24: 1891, free: 40, last: now - 720, buyers: 113, since: 1789505105 }, reported: 41, speed: { tps: 48.2, claims: 13139 } }),
        [ids[3]]: fact('tokens', 0.77, 132, 0.31, audit('diff', 1), { live: { h1: 0, h24: 1, free: 0, last: now - 40000, buyers: 1, since: null }, free: free(200, [], { ms: 2592000000 }), speed: { tps: 8.64, claims: 9 } }) };
      // the first of four has answered; the others are on their way
      const waits = { ...fact(null, null, null, 0.01), pending: true };
      S.facts = { audited: true, rates: [1, 4], live: null, sellers: { [ids[0]]: sellers[ids[0]], [ids[1]]: waits, [ids[2]]: { ...waits, check: 'same' }, [ids[3]]: waits } }; S.later = { audited: true, live: now, more: true, gone: false, sellers };
    }, { model, ids: ['a', 'b', 'c', 'd'].map(id), now });
    const box = t.p.getByRole('dialog', { name: 'Sellers' }), rows = box.locator('[data-seller]').filter({ has: t.p.locator('[data-name]') }), said = box.locator('dl');
    const order = () => rows.locator('[data-name]').allTextContents(), numbers = (col) => rows.locator(`[data-col=${col}]`).allTextContents();
    const by = (s) => box.getByRole('group', { name: 'Sort sellers' }).getByRole('button', { name: s, exact: true }), use = box.getByRole('button', { name: /^Use / }), show = async () => { await t.p.mouse.move(4, 4); await t.wait(120); await t.p.getByTitle('Antseed seller').first().click(); await box.waitFor(); await t.wait(250); };
    const original = ['Token', 'Unknown', 'Best', 'Tie'], asks = async () => [(await t.sent('seller_costs')).length, (await t.sent('seller_facts')).length];
    await t.p.setViewportSize({ width: 1440, height: 900 }); await t.wait(150);
    same('nothing asked on catalog load', await asks(), [0, 0]);
    await show(); await box.getByText('Reading cache rates: 1 of 4 sellers').waitFor();
    check('a window, not a menu: it covers the rest, and the search has the keyboard', await box.getAttribute('aria-modal') === 'true' && await t.p.evaluate(() => document.activeElement?.getAttribute('aria-label')) === 'Search sellers');
    const bones = () => rows.evaluateAll((all) => all.map((r) => [...r.querySelectorAll('.tz-bone')].map((b) => b.parentElement.dataset.col ?? 'check')));
    const dueOwn = ['call', 'rate', 'h1', 'h24', 'last'], due = ['call', 'rate', 'tps', 'h1', 'h24', 'last']; // (one's own calls tell a speed at once)
    same('what is on its way is a bar in its place, what is known stands', [await bones(), await numbers('call')], [[['h1', 'h24', 'last'], due, dueOwn, due], ['$0.0017', '', '', '']]);
    const line = box.getByRole('progressbar', { includeHidden: true }), far = async () => [await line.getAttribute('aria-valuenow'), await line.getAttribute('aria-valuemax'), await line.getAttribute('aria-hidden')];
    same('how far it is', await far(), ['1', '4', 'false']);
    same('the core’s order until the numbers are there', await order(), original);
    // the numbers come while the mouse is over the list: it sorts once, when most is there
    await rows.nth(1).hover(); await t.p.mouse.move(700, 330); await t.p.evaluate(() => window.__later()); await t.wait(200);
    same('all there: no bar, no line, sorted by what an agent’s call costs, a guess marked', [(await bones()).flat(), (await far())[2], await order(), await numbers('call')], [[], 'true', ['Token', 'Best', 'Unknown', 'Tie'], ['$0.0017', '$0.00981', '~$0.0101', '$0.31']]);
    same('stickers: another model, the one it names, none, only its count of tokens', (await rows.allTextContents()).map((r) => r.match(/Verified model|Different model|Token count off/)?.[0] ?? ''), ['Different model', 'Verified model', '', 'Token count off']);
    // every column: its numbers, and its order
    const sorted = async (name, col, want, cells) => { await by(name).click(); await t.wait(60); same(`by ${name}`, [await order(), await numbers(col), await by(name).getAttribute('aria-pressed')], [want, cells, 'true']); };
    await sorted('Input', 'input', original, ['$0.0025', '$0.01', '$0.01', '$1']);
    await sorted('Cached', 'read', ['Token', 'Best', 'Unknown', 'Tie'], ['$0.0005', '$0.0097', '$0.01', '$0.1']);
    await sorted('Output', 'output', ['Token', 'Best', 'Unknown', 'Tie'], ['$0.01', '$0.014', '$0.02', '$3']);
    await sorted('Cache rate', 'rate', ['Best', 'Tie', 'Token', 'Unknown'], ['95%', '77%', '40%', '—']);
    await sorted('TTFT', 'ttft', ['Best', 'Tie', 'Token', 'Unknown'], ['0.6 s', '8.1 s', '—', '—']);
    await sorted('Tokens/s', 'tps', ['Best', 'Tie', 'Token', 'Unknown'], ['55', '~8.6', '—', '—']);
    await sorted('Success', 'success', ['Token', 'Best', 'Tie', 'Unknown'], ['97%', '97%', '50%', '—']);
    await sorted('Trust', 'trust', ['Tie', 'Best', 'Token', 'Unknown'], ['55', '42', '0', '—']);
    await sorted('1 h', 'h1', ['Best', 'Token', 'Unknown', 'Tie'], ['12', '0', '0', '0']);
    await sorted('24 h', 'h24', ['Best', 'Tie', 'Token', 'Unknown'], ['1,891+', '1+', '0', '0']);
    await sorted('Last served', 'last', ['Best', 'Tie', 'Token', 'Unknown'], ['12 min', '11 h', '—', '—']);
    await sorted('Free/day', 'free', ['Best', 'Tie', 'Unknown', 'Token'], ['50', '200*', 'Stakers', '—']);
    same('sorting did not pick', (await t.sent('model')).length, 0);
    for (const [name, words] of [['TTFT', /Time to first token/], ['Tokens/s', /the wait for the first one included/], ['Last served', /settled on Antseed’s chain/], ['Free/day', /what a stake adds/]]) { await by(name).hover(); await t.wait(60); check(`${name} says what it means`, words.test(await box.textContent())); }
    if (process.env.SHOTS) await t.p.screenshot({ path: path.join(process.env.SHOTS, `sellers-${engine}.png`) });
    // the first click tells of a seller, and takes nothing
    const tell = async (name) => { await rows.filter({ hasText: name }).click(); await t.p.mouse.move(4, 4); await t.wait(80); return (await said.innerText()).replace(/\s+/g, ' '); };
    const best = await tell(/^Best/), token = await tell(/^Token(?! count)/), tie = await tell(/^Tie/), unknown = await tell(/^Unknown/);
    check('a seller in words: its check, what its call is made of', /Verified: 1 of 100 test answers wrong, the real model gets up to 6, checked Dec 2[78]\./.test(best) && /95% of it cached \(3,207 calls in 7 days\): \$0\.0097 cached, \$0\.01 new, \$0\.014 output/.test(best) && /1,050,000 tokens of context/.test(best), best);
    check('its speed, by whom, and what one’s own gateway saw', /0\.6 s to the first token\. 55 tokens a second over the whole call, in your 39 longer calls of the last 7 days\. It claims 13,139, which leaves out the wait\./.test(best) && /About 8\.6 tokens a second over the whole call\. The first call/.test(tie) && /the very same figures for 45 models/.test(token) && /97% of 41 calls worked in the last hour, it reports\./.test(best) && /last answered your gateway 2 h ago/.test(best) && /It failed your gateway 10 min ago/.test(tie), [best, tie, token]);
    check('its use, and its trust as the sum it is', /1,891\+ calls in 24 hours, 12 in the last one, 40 free\. 113 buyers for all its models since Sep 2026\./.test(best) && /Trust 42 of 100: 14 for staked ANTS, 5 for paid use last week, 9 for a proven GitHub account, 5 for a free model, 9 for passed checks\. Your gateway counts 38\./.test(best) && /Of its 11 checked models 10 are what they say, 1 is not\./.test(best), best);
    check('one call, one buyer', /1\+ call in 24 hours/.test(tie) && /1 buyer for all/.test(tie), tie);
    check('its free calls, and what a stake adds', /50 a day for you, 150 for all who share your internet address, then you pay\. More with ANTS staked on it for a year, calls a day: 250 ANTS 500 1,924 ANTS 1,000 100,000 ANTS no limit Half as many if locked for two years/.test(best), best);
    check('free for stakers alone, or in another time', /Only for who stakes ANTS on it; others pay\. ANTS staked for a year, calls a day: 250 ANTS 100 2,500 ANTS no limit/.test(unknown) && /200 in 30 days for you/.test(tie), [unknown, tie]);
    check('another model, one that buys from itself', /Very likely another model than it names: 26 of 100/.test(token) && /Trust 0: Antseed caught it buying from itself/.test(token) && /No calls of this model in 24 hours/.test(token), token);
    check('only the count of tokens', /Answers like the model it names, but counts input tokens differently/.test(tie), tie);
    check('an old check, too few calls, a speed nobody measured', /Its last check has expired/.test(unknown) && /too few calls to tell/.test(unknown) && /Nobody has measured it yet/.test(unknown), unknown);
    same('looking took nothing', [(await t.sent('model')).length, await box.count()], [0, 1]);
    // the search and the filters
    await box.getByLabel('Search sellers').fill('t'); same('found by name', await order(), ['Best', 'Tie', 'Token']); await box.getByLabel('Search sellers').fill('');
    const filter = (s) => box.getByRole('button', { name: s, exact: true, pressed: undefined }).first();
    await filter('Verified').click(); same('only the verified', await order(), ['Best']); await filter('Free calls').click(); same('that also give free calls', await order(), ['Best']); await filter('Verified').click(); same('all that give some', await order(), ['Best', 'Tie', 'Unknown']); await filter('Used today').click(); same('and were used', await order(), ['Best', 'Tie']);
    await box.getByLabel('Search sellers').fill('zzz'); await box.getByText('No seller fits.').waitFor(); await box.getByRole('button', { name: 'Show all' }).click(); same('and all again', (await order()).length, 4);
    // the keyboard: down from the search, the arrows tell, Enter takes
    await by('Agent call').click(); await box.getByLabel('Search sellers').focus(); for (let i = 0; i < 3; i++) await t.k.press('ArrowDown'); await t.wait(60);
    check('the arrows tell', /95% of it cached/.test(await said.textContent()) && (await t.sent('model')).length === 0);
    // numbers under their heads, nothing cut off, only the list scrolls: at every size, down to a phone's
    const fits = () => box.evaluate((e) => { const v = e.getBoundingClientRect(), seen = (x) => x.getClientRects().length > 0 && getComputedStyle(x).clipPath === 'none' && x.getBoundingClientRect().width > 1, heads = [...e.querySelectorAll('[aria-label="Sort sellers"] button')].filter(seen), rows = [...e.querySelectorAll('[data-seller]')].filter((r) => r.querySelector('[data-name]'));
      const ink = (x) => { const q = document.createRange(); q.selectNodeContents(x); return q.getBoundingClientRect(); }, hit = (a, b) => Math.min(a.right, b.right) - Math.max(a.left, b.left) > .5 && Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top) > .5;
      const cells = (r) => [...r.querySelectorAll('[data-col]')].filter(seen), apart = rows.every((r) => { const c = [r.querySelector('[data-name]').getBoundingClientRect(), ...cells(r).map(ink)]; return c.every((a, i) => a.right <= v.right && c.every((b, j) => j <= i || !hit(a, b))); });
      const right = (x) => ink(x).right, table = cells(rows[0]).length > 1, foot = e.querySelector('button.bg-accent, button[disabled].bg-accent').getBoundingClientRect(), list = rows[0].parentElement.getBoundingClientRect();
      return { heads: heads.length, cells: cells(rows[0]).length, inside: v.left >= 0 && v.right <= innerWidth && v.top >= 0 && v.bottom <= innerHeight && heads.every((h) => h.getBoundingClientRect().right <= v.right), under: !table || heads.every((h, i) => Math.abs(right(h) - right(cells(rows[0])[i])) <= 1.5),
        flat: e.scrollWidth <= e.clientWidth + 1 && document.documentElement.scrollWidth <= innerWidth, apart, names: Math.min(...rows.map((r) => r.querySelector('[data-name]').getBoundingClientRect().width)) >= 110, foot: foot.bottom <= v.bottom, list: list.height >= 96 }; });
    for (const [w, h, heads, cells] of [[1720, 1000, 13, 13], [1440, 900, 13, 13], [1280, 800, 13, 13], [1180, 760, 5, 5], [960, 600, 5, 5], [768, 480, 5, 5], [700, 760, 5, 5], [500, 700, 5, 1], [390, 844, 5, 1], [320, 568, 5, 1]]) {
      await t.p.setViewportSize({ width: w, height: h }); await t.wait(200);
      same(`${w} x ${h}: whole, numbers under their heads, names readable`, await fits(), { heads, cells, inside: true, under: true, flat: true, apart: true, names: true, foot: true, list: true });
      if (process.env.SHOTS) await t.p.screenshot({ path: path.join(process.env.SHOTS, `sellers-${w}-${engine}.png`) });
      if (heads === 5) { for (const g of ['Speed and trust', 'Calls', 'Price']) { await box.getByRole('radio', { name: g, exact: true }).click(); await t.wait(60); const f = await fits(); check(`${w}: ${g}`, f.heads === 5 && f.inside && f.under && f.apart && f.flat, f); } }
    }
    await t.p.setViewportSize({ width: 1440, height: 900 }); await t.wait(200);
    // two clicks on one seller, or the button, take it; never its place in the list
    await t.core(() => { const S = window.__core; S.facts = S.later; S.later = null; });
    await rows.filter({ hasText: /^Tie/ }).click(); await rows.filter({ hasText: /^Best/ }).click(); await t.wait(60); same('two different ones take nothing', (await t.sent('model')).length, 0);
    await use.click(); await t.wait(250); same('the button takes the one in words', [(await t.sent('model')).at(-1)?.model, await box.count()], [id('c'), 0]);
    await show(); check('the one in use is marked, and told of at once', await rows.filter({ hasText: /^Best/ }).getAttribute('aria-checked') === 'true' && /95% of it cached/.test(await said.textContent()) && await use.isDisabled());
    await rows.filter({ hasText: /^Tie/ }).dblclick(); await t.wait(250); same('a double click', [(await t.sent('model')).at(-1)?.model, await box.count()], [id('d'), 0]);
    await show(); await t.k.press('ArrowDown'); await t.k.press('ArrowDown'); await t.k.press('Enter'); await t.wait(250); same('Enter', (await t.sent('model')).at(-1)?.model, id('a'));
    await show(); await t.k.press('Escape'); await t.wait(200); same('Esc shuts it and takes nothing', [await box.count(), (await t.sent('model')).length], [0, 3]);
    // nothing came: said as it is, and asked again
    await t.core(() => { Object.assign(window.__core, { costs: null, waits: null, facts: null, later: null }); }); await show();
    await box.getByText('No answer about these sellers.').waitFor(); same('nothing told keeps all sellers', await order(), original);
    check('what is not known cannot be sorted by', await by('TTFT').isEnabled() && await by('Cache rate').isDisabled() && await by('24 h').isDisabled() && await by('Input').isEnabled());
    const before = await asks(); await t.core(() => { window.__core.facts = { audited: false, live: null, gone: true, sellers: {} }; }); await box.getByRole('button', { name: 'Try again' }).click();
    await box.getByText('Antseed’s explorer didn’t answer.').waitFor(); same('asked again', await asks(), before.map((n) => n + 1));
    await t.core(() => { window.__core.why = 'PC 1 cannot tell yet what is known of its sellers. Update tazuna there.'; window.__core.facts = null; }); await box.getByRole('button', { name: 'Try again' }).click();
    await box.getByText('Update tazuna there.').waitFor(); await t.core(() => { delete window.__core.why; });
    // nobody checks this model: how its sellers' others did stands there, and no filter for what nobody has
    await t.k.press('Escape'); await t.core(({ ids, now }) => { const of = (right, wrong) => ({ check: null, cached: null, calls: null, per_m: 1, guess: true, trust: { right, wrong, score: 5, wash: false } }); window.__core.facts = { audited: false, live: now, sellers: { [ids[0]]: of(0, 4), [ids[2]]: of(12, 0), [ids[3]]: of(1, 0) } }; }, { ids: ['a', 'b', 'c', 'd'].map(id), now }); await show();
    same('no check of the model: how the others did', [await box.getByText('Verified', { exact: true }).count(), (await rows.allTextContents()).map((r) => r.match(/\d+ of \d+ right/)?.[0] ?? '')], [0, ['0 of 4 right', '12 of 12 right', '1 of 1 right', '']]);
    check('and in words', /None of its 4 checked models is what it says\./.test(await tell(/^Token/)) && /All 12 of its checked models are what they say\./.test(await tell(/^Best/)) && /The one model of its that was checked is what it says\./.test(await tell(/^Tie/)));
    await rows.filter({ hasText: /^Token/ }).dblclick(); same('the one in use is looked at, not taken again', [await box.count(), (await t.sent('model')).length], [1, 3]);
    await box.getByRole('radio', { name: 'Any seller' }).click(); await box.getByText(/stays with this conversation’s last one/).waitFor(); await use.click(); await t.wait(250);
    same('any again', (await t.sent('model')).at(-1)?.model, model);
  },
  // the work panel open beside it: no menu of the message box goes under it, on the start page or in a conversation, where the box is at
  // the foot and in no scroller (0.26.0: the sellers' table did there, and was cut off); the sellers' window covers both
  async beside(t) {
    await t.core(() => {
      const S = window.__core, c = S.choices.find((r) => r.current), model = 'deepseek-v4.1-flash-1214', price = '0.0025 / 0.0005 / 0.01';
      Object.assign(c, { model, label: model, provider: 'Antseed', url: 'https://gateway.example/v1', key_env: 'ANTSEED_API_KEY', price, sellers: Array.from({ length: 16 }, (_, i) => ({ model: `${String(i).padStart(40, '0')}@${model}`, name: `Seller ${i + 1}`, price, prices: [0.0025, 0.0005, 0.01], success: 0.97, trust: 55 })) });
      S.facts = { audited: false, sellers: {} };
    });
    await t.p.getByTitle(/^Open the work panel/).first().click(); await t.wait(500);
    const pills = t.p.locator('[data-composer] button[aria-haspopup]:enabled'), pop = t.p.locator('[data-composer] .tz-pop');
    for (const page of ['start', 'conversation']) for (const [w, h] of [[1720, 1000], [1440, 900], [1280, 800], [1180, 760], [960, 600]]) {
      if (page === 'conversation' && w === 1720) { await t.core(() => { window.__core.blocks = [{ kind: 'prompt', text: 'What is my computer called?' }, { kind: 'text', text: 'It is called tower.', live: false }]; }); await t.p.evaluate(() => window.__view()); await t.p.getByText('It is called tower.').waitFor(); }
      await t.p.setViewportSize({ width: w, height: h }); await t.wait(400); const out = [], seen = [];
      for (let i = 0; i < await pills.count(); i++) {
        const name = await pills.nth(i).getAttribute('title') ?? await pills.nth(i).innerText(); await pills.nth(i).click(); await t.wait(200);
        if (/seller/.test(name)) { const r = await t.p.getByRole('dialog', { name: 'Sellers' }).boundingBox(); seen.push(name); if (!r || r.x < 0 || r.y < 0 || r.x + r.width > w || r.y + r.height > h) out.push(`${name}: ${JSON.stringify(r)}`); if (process.env.SHOTS) await t.p.screenshot({ path: path.join(process.env.SHOTS, `beside-${page}-${w}-${engine}.png`) }); await t.p.keyboard.press('Escape'); await t.wait(200); continue; }
        if (!(await pop.count())) continue; seen.push(name);
        const by = await pop.first().evaluate((e) => { const r = e.getBoundingClientRect(), m = e.closest('main').getBoundingClientRect(); return [m.left - r.left, r.right - m.right, m.top - r.top, r.bottom - m.bottom].map((n) => Math.max(0, Math.round(n))); });
        if (by.some(Boolean)) out.push(`${name}: ${by.join(', ')} px out (left, right, top, bottom)`);
        await t.p.keyboard.press('Escape'); await t.wait(120);
      }
      check(`${page}, ${w} x ${h}: every menu stays beside the panel`, !out.length && seen.length >= 3 && seen.includes('Antseed seller'), out.length ? out : seen);
    }
  },
  // narrow, dark, and by the keyboard alone
  async small(t) {
    await t.open(); for (const q of ['', 'glm 5.4', 'deepseek']) { await t.find(q); const o = await t.picker.evaluate((e) => { const r = e.getBoundingClientRect(); return [[...e.querySelectorAll('[data-row]')].filter((x) => { const b = x.getBoundingClientRect(); return b.right > r.right + 1 || x.scrollWidth > x.clientWidth + 1; }).length, r.left >= 0 && r.right <= innerWidth]; }); same(`“${q}” fits the picker`, o, [0, true]); }
    await t.find('glm 5.4'); const n = await t.picker.locator('[role=group]').first().getAttribute('aria-label').catch(() => null); same('a screen reader hears the group', n, 'GLM-5.4, 4 providers');
  },
};
const PINS = [row('Mortera', 'glm-5.4'), row('OpenRouter', 'z-ai/glm-5.4'), row('SubRouter', 'glm-5.4'), row('Mortera', 'deepseek-v4.1-flash'), row('OpenRouter', 'deepseek/deepseek-v4.1-flash'), row('SubRouter', 'deepseek-v4.1-flash'), row('Caffeine', 'deepseek-v4.1-flash'), row('Claude', 'claude-sonnet-5-6')];
const pinned = { 'tazuna.pinned-models': PINS.map(key) };
const opus = on('OpenRouter', 'anthropic/claude-opus-5.6', '5 / 0.5 / 25');
const setups = { many: { change: (d) => { d.choices = [on('Overflow', 'twin-o', '1 / 0.1 / 2'), ...fill('Overflow', 319), ...d.choices, opus, on('SubRouter', 'twin-o', '1 / 0.1 / 2')]; } },
  broken: { change: (d) => { d.choices.push(opus, off('Groq', 'no-price', null)); } }, pins: { keys: pinned }, moved: { keys: pinned }, compare: { change: (d) => { d.choices.find((c) => c.model === 'z-ai/glm-5.4').effort = 'low'; }, keys: pinned, cwd: '/Users/x/api-gateway', resume: 'Fix the flaky retry test' }, beside: { cwd: '/Users/x/api-gateway', resume: 'Fix the flaky retry test' }, small: { w: 700, h: 620, keys: { ...pinned, 'tazuna.theme': 'dark' } } };

module.exports = { open, on, off, claude, LIST, LISTS, PINS, key, setups, NOW };
if (require.main === module) (async () => {
  if (!url) throw new Error('usage: node review/models.cjs URL');
  const browser = require('./tiles.cjs')(await require(process.env.PW || 'playwright')[engine].launch(), check);
  try {
    await Promise.all(Object.entries(parts).filter(([name]) => !only || only.includes(name)).map(async ([name, part]) => {
      let t;
      try { t = await open(browser, setups[name]); await part(t); } catch (e) { check(`${name} ran to its end`, false, `${String(e.stack).split('\n').filter((l, i) => i < 3 || /models\.cjs/.test(l)).slice(0, 5).join(' ')}`); }
      same(`${name}: no page errors`, t?.errors, []); await t?.context.close();
    }));
  } finally { await browser.close(); }
  console.log(`${results.filter(Boolean).length}/${results.length} checks passed`);
  if (results.some((r) => !r)) process.exitCode = 1;
})().catch((e) => { console.error(e); process.exitCode = 1; });
