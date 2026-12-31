// Settings (design review 36) on a built desktop: what is saved, what could not be and why, what never answered; keys asked
// about, refused and removed; servers and plugins taken off and put back; no core yet; the text size by keyboard; the usage
// dates as they are typed. No model is needed and no key is real; under a minute an engine.
//   PW=playwright ENGINE=webkit node review/settings.cjs http://127.0.0.1:1420
const fs = require('node:fs'), path = require('node:path');
const url = process.argv[2], engine = process.env.ENGINE || 'chromium', only = process.env.ONLY ? process.env.ONLY.split(',') : null;
const results = [];
const check = (name, pass, detail = '') => { results.push(!!pass); if (!pass) console.log(`FAIL ${engine}: ${name}: ${typeof detail === 'string' ? detail : JSON.stringify(detail)}`); };
const same = (name, got, want) => check(name, JSON.stringify(got) === JSON.stringify(want), `${JSON.stringify(got)}, wanted ${JSON.stringify(want)}`);

// `__S__`: plugins in the folder; ops that find no core (`dead`) or get no answer (`mute`); the shell's word on a shortcut
const shell = `(() => {
  const T = window.__TAURI_INTERNALS__, inv = T.invoke.bind(T), S = window.__S__ = { dead: false, mute: [], plugins: [], removed: {}, hotkey: null, changed: false, ...(window.__S__ ?? {}) };
  S.log = [];
  T.invoke = async (c, a, o) => {
    S.log.push([c, a]);
    if (c === "op" && S.dead) throw "no such conversation";
    if (c === "op" && S.mute.includes(a.msg.op)) return null;
    if (c === "hotkey") { if (S.hotkey && a.keys === S.hotkey[0]) throw S.hotkey[1]; return null; }
    if (c === "widgets_list") return S.plugins;
    if (c === "plugins_code") return { code: "tazuna.slot('rail', () => null)\\n".repeat(30), print: "p1" };
    if (c === "plugins_enable") { if (S.changed) throw "its code changed since you read it"; S.plugins = S.plugins.map((w) => (w.id === a.id ? { ...w, state: a.on ? "enabled" : "new" } : w)); return null; }
    if (c === "widgets_remove") { S.removed[a.id] = S.plugins.find((w) => w.id === a.id); S.plugins = S.plugins.filter((w) => w.id !== a.id); return 77; }
    if (c === "widgets_restore") { if (S.lost) throw "it is not among the removed ones any more"; S.plugins = [...S.plugins, S.removed[a.id]]; return null; }
    return inv(c, a, o);
  };
})()`;

async function open(browser, tab, { kept, S, w = 1280, h = 860, row = 'Fix the flaky retry test', init, settings = true } = {}) {
  const context = await browser.newContext({ viewport: { width: w, height: h }, colorScheme: 'light' });
  await context.addInitScript(([k, s, t]) => { if (window !== window.top) return; window.__KEPT__ = k; window.__S__ = s; if (!sessionStorage.on) { sessionStorage.on = 1; localStorage.setItem('tazuna.settings.tab', t); } }, [kept ?? {}, S ?? {}, tab ?? 'General']);
  // (the window alone: a plugin's trial run is a frame of its own, with none of this)
  const top = (s) => context.addInitScript(`if (window === window.top) { ${s}\n}`);
  if (init) await top(init);
  await top(fs.readFileSync(path.join(__dirname, 'mock.js'), 'utf8')); await top(shell);
  const p = await context.newPage(), errors = []; p.setDefaultTimeout(5000);
  p.on('pageerror', (e) => errors.push(String(e).split('\n')[0])); p.on('console', (m) => { if (m.type() === 'error' && !/Failed to load resource|custom protocol|tzplugin:/.test(m.text())) errors.push(m.text().slice(0, 300)); });
  await p.goto(url);
  const wait = (ms = 120) => p.waitForTimeout(ms), d = p.getByRole('dialog', { name: 'Settings' });
  await wait(300); if (row) { await p.locator(`aside a[title^="${row}"]`).first().click(); await wait(400); }
  const t = { p, d, wait, k: p.keyboard, errors,
    show: async () => { await p.keyboard.press(engine === 'webkit' ? 'Meta+,' : 'Control+,'); await wait(100); if (!await d.count()) await p.getByRole('button', { name: 'Settings' }).first().click(); await d.waitFor(); await wait(200); },
    tab: async (name) => { await d.getByRole('button', { name, exact: true }).first().click(); await wait(); },
    core: (f, a) => p.evaluate(f, a), ops: (op) => p.evaluate((op) => window.__S__.log.filter((x) => x[0] === 'op' && x[1].msg.op === op).map((x) => x[1].msg), op),
    sent: (cmd) => p.evaluate((c) => window.__S__.log.filter((x) => x[0] === c).map((x) => x[1]), cmd),
    row: (title) => d.locator('div.flex-wrap', { has: p.locator('div', { hasText: new RegExp(`^${title}`) }) }).last(),
    said: async (x = d) => (await x.innerText()).replace(/\s+/g, ' '), button: (name, x = d) => x.getByRole('button', { name, exact: true }),
    until: async (f, ms = 3000) => { const end = Date.now() + ms; for (;;) { const v = await f(); if (v || Date.now() > end) return v; await wait(40); } },
    at: () => p.evaluate(() => { const a = document.activeElement; return a.getAttribute('aria-label') || a.textContent.trim().slice(0, 40) || a.tagName; }),
    toasts: () => p.evaluate(() => [...document.querySelectorAll('.tz-float[role]')].map((x) => x.innerText.replace(/\s+/g, ' ').trim()).filter(Boolean).join(' ; ')),
    undo: async (name = 'Undo') => { await p.locator('.tz-float[role]').getByRole('button', { name }).last().click(); await wait(200); },
    done: async () => { check('no page errors', !errors.length, errors.slice(0, 3)); await context.close(); } };
  if (settings) await t.show();
  return t;
}
const group = (t, name) => t.d.getByRole('radiogroup', { name }), chosen = (t, name) => group(t, name).locator('[aria-checked=true]').allInnerTexts(), sw = (t, name) => t.d.getByRole('switch', { name });
const NO_WRITE = '/Users/x/.config/tazuna/route: Permission denied (os error 13)', PLUGIN = { id: 'clock', title: 'Clock', kind: 'plugin', state: 'new', print: 'p1', about: 'Shows the time' };

const tests = {
  // Sync: linked by a code that the browser is opened with, one number on both, what each computer used; unlinked after a question
  async sync(b) {
    const t = await open(b, 'Sync', { init: `window.__SYNC__ = {};` }), hear = (m) => t.core((m) => { window.__SYNC__ = m; const T = window.__TAURI_INTERNALS__; T.emit('tazuna-view', { tid: window.__S__.log.findLast((x) => x[0] === 'op')[1].tid, msg: { type: 'sync', on: false, site: 'app.tazuna.fyi', ended: '', ...m } }); }, m).then(() => t.wait(150));
    const opened = () => t.p.evaluate(() => window.__S__.log.filter((x) => /open/.test(x[0]) && /#link/.test(JSON.stringify(x[1]))).length);
    check('what it is, before anything is sent', /Never what you asked, nor in which folder/.test(await t.said()) && (await t.ops('sync')).every((m) => m.do === 'look'), await t.ops('sync'));
    await t.d.getByRole('button', { name: /^Link this/ }).click(); await t.wait(); same('it asks for a code', (await t.ops('sync')).at(-1).do, 'link');
    const code = { code: 'K7QF2M9X', link: 'https://app.tazuna.fyi/#link/K7QF2M9X' }; await hear({ code }); same('the browser opens, once', await opened(), 1); check('the code for another one', /K7QF 2M9X/.test(await t.said())); if (process.env.SHOTS) await t.d.screenshot({ path: `${process.env.SHOTS}/sync-code.png` });
    await hear({ code }); same('and not again', await opened(), 1); await hear({ code, asks: { number: '471 920', name: 'Safari on macOS' } }); check('one number on both', /Safari on macOS wants to link this .* 471 920/.test(await t.said())); const asked = async () => (await t.ops('sync')).at(-1).do;
    await t.p.keyboard.press('Enter'); await t.wait(); same('an enter says nothing', await asked(), 'link'); await t.button('It is the same').click(); await t.wait(); same('it is said here', await asked(), 'yes'); await hear({ code, asks: { number: '471 920', name: 'Safari on macOS', same: true } });
    check('then the browser has to', /Now say so in the browser too/.test(await t.said()) && !await t.button('It is the same').count(), await t.said()); await t.button('It is different').click(); await t.wait(); same('or it is another one', await asked(), 'no'); if (process.env.SHOTS) await t.d.screenshot({ path: `${process.env.SHOTS}/sync-number.png` });
    await hear({ error: 'The connection broke off' }); check('what went wrong, and it can be tried again', /The connection broke off/.test(await t.said()) && await t.d.getByRole('button', { name: /^Link this/ }).count() === 1, await t.said());
    const now = Date.now(), pc = (id, name, more) => ({ id, name, system: 'macOS 26.6', version: '0.17.0', made: now, seen: now - 240_000, gone: null, here: false, plan: 812.4, paid: 3.2, runs: 900, ...more });
    const on = { on: true, page: 'https://app.tazuna.fyi/', sent: Math.floor(now / 1000) - 240, trouble: null, computers: [pc('a', 'MacBook Pro', { here: true }), pc('b', 'Desk', { system: 'Windows 11', plan: 96.1, paid: 41.77 }), pc('c', 'Old laptop', { system: 'Ubuntu 24.04', gone: now, plan: 0, paid: 0 })] };
    await hear(on); check('what they used together', /plans covered \$90[89](\.\d+)? and you paid \$44\.97/.test(await t.said()), await t.said()); check('each of them, and one that is unlinked', /Desk Windows 11, tazuna 0\.17\.0\. Sent 4 minutes ago/.test(await t.said()) && /Old laptop .*Unlinked/.test(await t.said()), await t.said()); if (process.env.SHOTS) await t.d.screenshot({ path: `${process.env.SHOTS}/sync-on.png` });
    await hear({ ...on, trouble: 'app.tazuna.fyi cannot be reached' }); check('a send that failed is said, and is tried again', /did not get through: app\.tazuna\.fyi cannot be reached\. It is tried again by itself/.test(await t.said()));
    same('only this one is unlinked here', await t.button('Unlink').count(), 1); await t.button('Unlink').click(); await t.wait(); check('it asks first', /It sends no more, and forgets the others' numbers/.test(await t.said())); await t.button('Keep').click(); await t.wait(); same('kept', (await t.ops('sync')).some((m) => m.do === 'unlink'), false);
    await t.button('Unlink').click(); await t.button('Unlink').click(); await t.wait(); same('unlinked', (await t.ops('sync')).at(-1).do, 'unlink'); await hear({ ended: 'This computer was unlinked at app.tazuna.fyi.' }); check('and it says so', /This computer was unlinked at app\.tazuna\.fyi\./.test(await t.said()));
    await t.done();
  },
  // the usage page: every computer, or one of them; what the others' hours add up to is what is shown
  async synced(b) {
    const hour = Math.floor(Date.now() / 3.6e6) * 3600, init = `window.__SYNCED__ = { here: 'MacBook Pro', others: [{ id: 'b', name: 'Desk', gone: false, seen: Date.now(), rows: [[${hour}, 'qwen3.8-flash', 'Qwen', false, 1234.56, 1, 2, 3, 4, 77], [${hour - 86400}, 'claude-opus-5-6', null, true, 2, 1, 2, 3, 4, 5]] }] };`;
    const t = await open(b, null, { settings: false, init: init + "localStorage.removeItem('tazuna.usage-computer');" }); await t.k.press(engine === 'webkit' ? 'Meta+Shift+u' : 'Control+Shift+u');
    const u = t.p.getByRole('dialog', { name: 'Usage' }), said = () => t.said(u), shot = (n) => process.env.SHOTS && u.screenshot({ path: `${process.env.SHOTS}/${n}.png` }), pick = async (name) => { await u.getByRole('button', { name: /^Computer: / }).click(); await t.wait(200); await shot('usage-menu'); await t.p.getByRole('menuitem', { name }).click(); await t.wait(250); };
    await u.getByRole('button', { name: 'Last 7 days' }).or(u.getByRole('button', { name: /^Last|^All time/ })).first().click(); await t.wait(200); await t.p.getByRole('menuitem', { name: 'Last 30 days' }).click(); await t.wait(250);
    const all = await said(); check('all computers together', /All computers/.test(all) && /\$1,2\d\d/.test(all) && /Qwen/.test(all), all.slice(0, 500)); await shot('usage-all');
    await pick(/^Desk/); const desk = await said(); check('one of them', /\$1,235|\$1,234\.56/.test(desk) && !/DeepSeek/.test(desk), desk.slice(0, 500)); await shot('usage-desk');
    await pick(/^MacBook Pro/); const here = await said(); check('this one alone', !/\$1,2\d\d/.test(here) && !/Qwen3/.test(here), here.slice(0, 500));
    await t.done();
  },
  // each setting the core keeps: at once, a spinner until it is kept; refused: its own value again and why
  async kept(b) {
    const t = await open(b, 'General'), route = sw(t, 'Answer general questions as a chat'), text = sw(t, 'Send earlier reasoning back as text');
    await t.core(() => { window.__SETTINGS_MS__ = 500; });
    await route.click(); await t.wait(60); same('off at once, being saved', [await route.getAttribute('aria-checked'), await t.d.getByLabel('Saving').count()], ['false', 1]);
    check('kept', await t.until(async () => !await t.d.getByLabel('Saving').count()) && await route.getAttribute('aria-checked') === 'false');
    await t.core(() => { window.__SETTINGS_MS__ = 20; }); await text.click(); await t.wait(200); same('the next too', [await text.getAttribute('aria-checked'), await t.ops('reasoning_as_text')], ['false', [{ op: 'reasoning_as_text', value: 'off' }]]);
    await t.core((w) => { window.__UNSAVED__ = w; }, NO_WRITE); await route.click(); await t.wait(250);
    same('refused: as it was', await route.getAttribute('aria-checked'), 'false');
    check('and why, without the system\'s number', /Not saved: \/Users\/x\/\.config\/tazuna\/route: Permission denied(?! \()/.test(await t.said(t.row('Answer general'))), await t.said(t.row('Answer general')));
    await t.core(() => { window.__UNSAVED__ = null; }); await route.click(); await t.wait(250); same('again, and it is kept', [await route.getAttribute('aria-checked'), /Not saved/.test(await t.said())], ['true', false]);
    await t.core(() => { window.__S__.dead = true; }); await route.click(); await t.wait();
    check('no core: said at once', /Not saved: tazuna isn't running in this conversation/.test(await t.said(t.row('Answer general'))) && await route.getAttribute('aria-checked') === 'true', await t.said(t.row('Answer general')));
    await t.core(() => { window.__S__.dead = false; window.__S__.mute = ['route']; }); await route.click(); await t.wait(200);
    same('no answer yet: still asked', [await route.getAttribute('aria-checked'), await t.d.getByLabel('Saving').count()], ['false', 1]);
    check('after six seconds it says so', await t.until(async () => /Not saved/.test(await t.said(t.row('Answer general'))), 7000) && await route.getAttribute('aria-checked') === 'true');
    await t.done();
  },
  // Firecrawl for blocked pages: on until switched off, beside who may see the code; a core before it has no such row
  async firecrawl(b) {
    const NAME = 'Read blocked pages through Firecrawl', t = await open(b, 'Privacy & spend'), one = sw(t, NAME);
    same('on by default', await one.getAttribute('aria-checked'), 'true');
    check('what goes there is said', /gets the page's address, never your code/.test(await t.said(t.row(NAME))), await t.said(t.row(NAME)));
    await one.click(); await t.wait(200); same('off, and kept', [await one.getAttribute('aria-checked'), await t.ops('firecrawl')], ['false', [{ op: 'firecrawl', on: false }]]);
    await t.core((w) => { window.__UNSAVED__ = w; }, NO_WRITE); await one.click(); await t.wait(250);
    same('refused: as it was, with why', [await one.getAttribute('aria-checked'), /Not saved: /.test(await t.said(t.row(NAME)))], ['false', true]);
    await t.core(() => { window.__UNSAVED__ = null; }); await one.click(); await t.wait(250); same('on again', [await one.getAttribute('aria-checked'), /Not saved/.test(await t.said())], ['true', false]);
    await t.done();
    const old = await open(b, 'Privacy & spend', { init: 'window.__OLD_CORE__ = true' }); same('an older core: no row', [await sw(old, NAME).count(), await old.d.getByText('Who may see your code').count() > 0], [0, true]);
    await old.done();
  },
  // a percent written by hand is a choice of its own; the quick ones around it
  async compact(b) {
    const t = await open(b, 'General', { init: 'window.__AUTOCOMPACT__ = 65' });
    same('65 among the others', [await group(t, 'Auto-compact').getByRole('radio').allInnerTexts(), await chosen(t, 'Auto-compact')], [['Default', '50%', '65%', '70%', '80%', '90%'], ['65%']]);
    await group(t, 'Auto-compact').getByRole('radio', { name: '80%' }).click(); await group(t, 'Auto-compact').getByRole('radio', { name: '90%' }).click(); await t.wait(250);
    same('the last of two clicks', [await chosen(t, 'Auto-compact'), await t.d.getByLabel('Saving').count(), /Not saved/.test(await t.said())], [['90%'], 0, false]);
    await t.done();
  },
  // the cap: typed as people write money, by Enter, "Saved" once it is
  async cap(b) {
    const t = await open(b, 'Privacy & spend'), f = t.d.getByLabel('Cap in dollars per 24 hours'), save = f.locator('..').getByRole('button').first(), row = t.row('Cap per 24 hours');
    for (const [typed, ok] of [['5,00', true], ['$7.50', true], ['.5', true], ['0', true], ['1,500', false], ['1e3', false], ['-1', false], ['five', false]]) { await f.fill(typed); same(`"${typed}"`, [await save.isEnabled(), await f.getAttribute('aria-invalid')], [ok, String(!ok)]); }
    await f.fill('$1,50'); await t.k.press('Enter'); await t.wait(200); same('Enter saves cents after a comma', [(await t.ops('spend_cap')).pop().value, await f.inputValue(), /Saved/.test(await t.said(row))], [1.5, '1.5', true]);
    await t.core((w) => { window.__UNSAVED__ = w; }, '/Users/x/.config/tazuna/spend-cap: Permission denied (os error 13)'); await f.fill('2'); await save.click(); await t.wait(200);
    same('refused: not "Saved", the text stays', [/Not saved: .*Permission denied/.test(await t.said(row)), /(^| )Saved/.test(await t.said(row)), await f.inputValue(), await save.isEnabled()], [true, false, '2', true]);
    await t.core(() => { window.__UNSAVED__ = null; window.__KEPT__.spent_24h = 3.2; }); await save.click(); await t.wait(200); check('reached: said', /The cap is reached: paid models wait/.test(await t.said(row)), await t.said(row));
    await f.fill('0'); await save.click(); await t.wait(200); check('nothing paid at $0', /At \$0 no paid model runs/.test(await t.said(row)), await t.said(row));
    await f.fill(''); same('empty', await save.innerText(), 'Remove cap'); await save.click(); await t.wait(200); same('no cap', [(await t.ops('spend_cap')).pop().value, await f.inputValue()], [null, '']);
    await f.fill('1' + '0'.repeat(21)); await save.click(); await t.wait(200); same('a very large one in digits', await f.inputValue(), '1' + '0'.repeat(21));
    await t.done();
  },
  // who may see the code: asked first, for this conversation only, and the names
  async policy(b) {
    const t = await open(b, 'Privacy & spend', { kept: { model_blocked: true } }), row = t.row('Who may see your code'), pick = (name) => group(t, 'Who may see your code').getByRole('radio', { name }).click();
    check('the trusted by name', /Now: .*DeepSeek.*\./.test(await t.said(row)), await t.said(row));
    check('a model outside them is said', /The model in use here isn't one of them/.test(await t.said(row)));
    await pick('Any provider'); await t.wait(); same('asked before anything is sent', [(await t.ops('data')).length, await t.button('Allow in this conversation').count()], [0, 1]);
    await t.k.press('Escape'); await t.wait(); same('Escape: as it was', [await t.d.count(), await t.button('Allow in this conversation').count(), await chosen(t, 'Who may see your code')], [1, 0, ['Trusted only']]);
    await pick('Any provider'); await t.button('Allow in this conversation').click(); await t.wait(200);
    same('allowed', [await chosen(t, 'Who may see your code'), await t.ops('data')], [['Any provider'], [{ op: 'data', policy: 'any', confirm: true }]]); check('for how long', /in this conversation only and until tazuna closes/.test(await t.said(row)), await t.said(row));
    await pick('Trusted only'); await t.wait(200); same('and back', await chosen(t, 'Who may see your code'), ['Trusted only']);
    await t.done();
  },
  // a key: asked about, refused with the text kept, unasked said, removed on a second yes
  async key(b) {
    const t = await open(b, 'Providers'), row = t.row('Groq'), field = t.d.getByLabel('Groq key'), change = t.button('Change key', row);
    await change.click(); await field.fill('sk stand in'); await t.k.press('Enter'); await t.wait(200);
    same('spaces: no key', [/Not saved: a key has no spaces in it/.test(await t.said(row)), await field.inputValue()], [true, 'sk stand in']);
    await field.fill('sk-refused'); await t.k.press('Enter'); await t.wait(60); same('asked first', [/Checking the key…/.test(await t.said(row)), await t.button('Save', row).isEnabled()], [true, false]);
    check('refused: the one before stays, the text too', await t.until(async () => /Groq refused this key: not saved, the one before stays/.test(await t.said(row))) && await field.inputValue() === 'sk-refused', await t.said(row));
    await field.fill('sk-silent'); await t.k.press('Enter'); await t.wait(250); check('nobody answered: saved and said', /Key saved.*Not checked: api\.groq\.com didn't answer/.test(await t.said(row)) && !await field.count(), await t.said(row));
    await change.click(); await t.button('Remove…', row).click(); await t.wait(); check('asked before it goes', /Remove the saved key\?/.test(await t.said(row)) && (await t.ops('login')).every((x) => !x.remove), await t.said(row));
    await t.k.press('Escape'); await t.wait(); same('Escape: the field again', [await t.d.count(), await field.count()], [1, 1]);
    await t.button('Remove…', row).click(); await t.button('Remove key', row).click(); await t.wait(250);
    same('gone, and said', [(await t.ops('login')).pop(), await t.toasts(), await t.row('Groq').count() ? /Add key/.test(await t.said(t.row('Groq'))) : true], [{ op: 'login', provider: 'Groq', remove: true }, 'Groq: key removed; api.groq.com no longer sees your code', true]);
    // the core gone in the middle
    const ds = t.row('DeepSeek'); await t.button('Change key', ds).click(); same('none to remove: it is the environment\'s', await t.button('Remove…', ds).count(), 0);
    await t.core(() => { window.__S__.mute = ['login']; }); await t.d.getByLabel('DeepSeek key').fill('sk-stand-in'); await t.k.press('Enter'); await t.wait(); check('waiting', /Checking the key…/.test(await t.said(ds)));
    await t.core(() => window.__TAURI_INTERNALS__.emit('tazuna-exit', window.__S__.log.filter((x) => x[0] === 'op').pop()[1].tid)); await t.wait(); check('no longer', /Not done: tazuna stopped/.test(await t.said(ds)), await t.said(ds));
    await t.done();
  },
  async keysbad(b) {
    const t = await open(b, 'Providers', { kept: { keys_error: '/Users/x/.config/tazuna/keys.json does not parse; tazuna leaves it as it is: trailing comma at line 1 column 35' } });
    check('why no key is used', /Your saved keys can't be read, so none of them is used: .*keys\.json does not parse/.test(await t.said()), (await t.said()).slice(0, 400));
    await t.done();
  },
  // a server: what was refused stays to be put right; one of the same name is said; removed and back
  async servers(b) {
    const t = await open(b, 'Tools & plugins'), name = t.d.getByLabel('Server name'), what = t.d.getByLabel('Server URL or command'), names = () => t.d.getByRole('button', { name: /^Remove / }).evaluateAll((l) => l.map((x) => x.getAttribute('aria-label').slice(7)));
    await name.fill('my notes'); await what.fill('npx notes-mcp'); await t.k.press('Enter'); await t.wait(200);
    same('refused: both stay', [await name.inputValue(), await what.inputValue(), /Not added: a server name takes letters/.test(await t.said())], ['my notes', 'npx notes-mcp', true]);
    await name.fill('notes'); await t.button('Add').click(); await t.wait(200); same('added: both empty', [await name.inputValue(), await what.inputValue(), await names(), /Not added/.test(await t.said())], ['', '', ['github', 'notes'], false]);
    await name.fill('notes'); await what.fill('npx other'); await t.wait(); same('the same name: said first', [/notes is on the list already/.test(await t.said()), await t.button('Replace').count()], [true, 1]);
    await name.fill(''); await what.fill('');
    await t.button('Remove github').click(); await t.wait(200); same('removed', [await names(), await t.toasts()], [['notes'], 'Removed github Undo']);
    const foot = (await t.d.boundingBox()), slip = await t.p.locator('.tz-float[role]', { hasText: 'Removed' }).boundingBox(); check('said under the page, not on its rows', slip.y > foot.y + foot.height - 12, [slip, foot]);
    await t.undo(); same('and back in its place', [await names(), (await t.ops('mcp_restore')).length], [['github', 'notes'], 1]);
    await t.core(() => { window.__UNSAVED__ = '/Users/x/.config/tazuna/mcp.json: Permission denied (os error 13)'; }); await t.button('Remove github').click(); await t.wait(200);
    same('one that could not be: no word of "Removed"', [/Not removed: .*Permission denied(?! \()/.test(await t.said()), await names(), /Removed github/.test(await t.toasts())], [true, ['github', 'notes'], false]);
    await t.done();
    const u = await open(b, 'Tools & plugins', { kept: { servers: [], mcp_note: '/Users/x/.config/tazuna/mcp.json does not parse; tazuna leaves it as it is: trailing comma at line 1 column 48' } });
    same('a list that cannot be read is not an empty one', [/No servers yet/.test(await u.said()), /mcp\.json does not parse/.test(await u.said())], [false, true]);
    await u.done();
  },
  async hook(b) {
    const t = await open(b, 'General'), f = t.d.getByLabel('Command after each turn'), row = f.locator('..');
    await t.core(() => { window.__UNSAVED__ = '/Users/x/.config/tazuna/hooks.json: Permission denied (os error 13)'; }); await f.fill('make fmt'); await t.k.press('Enter'); await t.wait(200);
    same('refused: the text stays, no "Saved"', [await f.inputValue(), /Saved/.test(await t.said(row)), /Not saved: .*hooks\.json: Permission denied(?! \()/.test(await t.said())], ['make fmt', false, true]);
    await t.core(() => { window.__UNSAVED__ = null; }); await t.button('Save', row).click(); await t.wait(200); same('kept', [await f.inputValue(), /Saved/.test(await t.said(row)), /Not saved/.test(await t.said())], ['make fmt', true, false]);
    await t.done();
  },
  // a plugin: its code at once, why it is not on, off the list and back
  async plugins(b) {
    const t = await open(b, 'Tools & plugins', { S: { plugins: [PLUGIN], changed: true } }), code = t.d.getByRole('region', { name: 'Clock: its code' });
    await t.button('Read and enable').click(); await t.wait(200); check('the code before its trial is over', /Trying it in a sandbox…/.test(await t.said(code)), await t.said(code));
    const box = await code.boundingBox(), page = await t.d.boundingBox(); check('in view', box.y < page.y + page.height - 80, [box, page]);
    await t.button('Enable this code').click(); await t.wait(200); check('why it is not on', /Clock is not on: its code changed since you read it/.test(await t.said()), (await t.said()).slice(-300));
    await t.core(() => { window.__S__.changed = false; }); await t.button('Read and enable').click(); await t.wait(200); await t.button('Enable this code').click(); await t.wait(250); same('on, and no old word', [await t.button('Turn off').count(), /is not on/.test(await t.said())], [1, false]);
    await t.button('Remove Clock').click(); await t.wait(200); same('removed', [await t.button('Remove Clock').count(), await t.toasts()], [0, 'Removed Clock Undo']);
    await t.undo(); same('and back', [await t.button('Remove Clock').count(), await t.sent('widgets_restore')], [1, [{ id: 'clock', at: 77 }]]);
    await t.core(() => { window.__S__.lost = true; }); await t.button('Remove Clock').click(); await t.wait(200); await t.undo(); check('one that cannot come back says so', /it is not among the removed ones any more/.test(await t.toasts()), await t.toasts());
    await t.done();
  },
  // safe mode reloads the window: asked first while something works there
  async safe(b) {
    const t = await open(b, 'Tools & plugins');
    await sw(t, 'Safe mode').click(); await t.wait(); check('asked, with what is lost', /conversations? (is|are) working now, and would be stopped/.test(await t.said()), (await t.said()).slice(-300));
    await t.button('Cancel').click(); await t.wait(); same('Cancel: nothing', [await t.core(() => localStorage.getItem('tazuna.safe')), await sw(t, 'Safe mode').getAttribute('aria-checked')], [null, 'false']);
    await sw(t, 'Safe mode').click(); await t.button('Stop and reload').click(); await t.wait(700); same('then it reloads', [await t.core(() => localStorage.getItem('tazuna.safe')), await t.d.count()], ['1', 0]);
    await t.done();
    const q = await open(b, 'Tools & plugins', { row: null }); await sw(q, 'Safe mode').click(); await q.wait(700); same('nothing works: at once', [await q.core(() => localStorage.getItem('tazuna.safe')), await q.d.count()], ['1', 0]); await q.done();
  },
  // opened before the conversation's core runs: what is the window's own is there, the rest comes when it does
  async early(b) {
    const t = await open(b, 'General', { settings: false }); await t.core(() => { window.__S__.dead = true; }); await t.show();
    same('its own part', [/Loading…/.test(await t.said()), await t.d.getByLabel('Shortcut').count()], [true, 1]);
    await t.tab('Tools & plugins'); same('plugins and safe mode', [await sw(t, 'Safe mode').count(), await t.button('Browse the gallery').count()], [1, 1]);
    await t.tab('About'); same('updates', [await t.button('Check for updates').count(), /Loading…/.test(await t.said())], [1, false]); await t.tab('General');
    check('then why', await t.until(async () => /tazuna isn't answering in this conversation, so its settings can't be read/.test(await t.said()), 6000), await t.said());
    await t.core(() => { window.__S__.dead = false; }); check('there by itself', await t.until(() => sw(t, 'Answer general questions as a chat').count(), 3000)); same('no word of it left', /isn't answering|Loading…/.test(await t.said()), false);
    await t.done();
  },
  // the first phone through Tailscale: chosen beside the code, what is waited for, and why there is none
  async phoneTailscale(b) {
    const t = await open(b, 'Phone'), says = (re) => t.until(async () => re.test(await t.said())), way = (name) => group(t, 'Goes through').getByRole('radio', { name }).click(), pic = () => t.d.getByRole('img', { name: 'The code to scan' }).count();
    await t.button('Show the code').click(); await t.until(pic); await way('Tailscale');
    check('what is waited for', await says(/One moment ?Tailscale gets a certificate for this computer/) && !(await pic()), await t.said());
    check('then the code, of this computer', await t.until(pic) && await says(/Scan this with your phone's camera.*K7QM 4XTR ?studio\.tail1a2b\.ts\.net:7443/), await t.said());
    check('and that the phone needs Tailscale too', await says(/Your phone needs Tailscale switched on/)); await way('Relay'); check('not for the relay', await says(/tazuna-phone\.example\.dev/) && !/needs Tailscale switched on/.test(await t.said())); await t.core(() => { window.__TAIL__ = 'Tailscale is not connected on this computer.'; }); await way('Tailscale');
    check('or why there is none', await says(/There is no code yet ?Tailscale is not connected on this computer\./) && !(await pic()) && !/certificate/.test(await t.said()) && !(await t.button('Copy the link').count()), await t.said());
    await t.done();
  },
  // as tazuna comes, with no relay: what Tailscale needs, one step after the other, and then the code
  async phoneFirst(b) {
    const t = await open(b, 'Phone', { init: "sessionStorage.setItem('tz.norelay', '1')" }), says = (re) => t.until(async () => re.test(await t.said())), step = () => t.d.locator('[aria-current=step]').innerText().then((s) => s.replace(/\s+/g, ' '));
    check('that it takes Tailscale', /iPhone or Android, through Tailscale: a free app for both\./.test(await t.said()), await t.said());
    await t.button('Show the code').click(); check('the first step, with its page', await says(/First, set up Tailscale/) && await step() === '1 Install it here and on your phone Get Tailscale', await t.said());
    await t.button('Get Tailscale').click(); same('it opens', (await t.sent('open_link')).map((x) => x.url), ['https://tailscale.com/download']);
    check('no code, and nothing to choose', !(await t.d.getByRole('img', { name: 'The code to scan' }).count()) && !(await group(t, 'Goes through').count()) && !/There is no code yet/.test(await t.said()), await t.said());
    await t.core(() => window.phoneStep(3)); check('two are done', await t.until(async () => /^3 Switch on MagicDNS/.test(await step())) && await t.d.getByLabel('Done').count() === 2, await t.said());
    await t.core(() => window.phoneStep(0)); check('the code takes its place', await says(/Scan this with your phone's camera/) && await says(/Your phone needs Tailscale switched on/) && !/First, set up/.test(await t.said()), await t.said());
    await t.core(() => window.phoneAsks('iPhone')); await t.button('Yes, allow it').click(); check('asked once whether it stays reachable', await says(/iPhone is connected\. Should it reach this (Mac|PC) while tazuna is closed too\?/), await t.said());
    await t.button('Yes, keep it reachable').click(); check('and it does', await t.until(async () => await sw(t, 'Reachable while tazuna is closed').getAttribute('aria-checked') === 'true') && await says(/Connect another phone/) && await t.until(async () => !/Should it reach/.test(await t.said())), await t.said());
    await t.done();
  },
  // `/phone` in the box, as in the terminal: Settings, at Phone
  async phoneCommand(b) {
    const t = await open(b, 'General', { settings: false }), box = t.p.getByLabel('Message', { exact: true });
    await box.fill('/pho'); check('it is among the commands', await t.until(() => t.p.getByText('Your conversations on your phone').count()));
    await t.k.press('Enter'); await t.until(() => t.d.count()); check('it opens Phone', await t.until(async () => /Follow what runs here on your phone/.test(await t.said())), await t.said());
    same('and is no message', [await box.inputValue(), (await t.ops('send')).length], ['', 0]);
    await t.done();
  },
  // a phone: the code, the number on both screens, what it may do, the way it comes, and taken off
  async phone(b) {
    const t = await open(b, 'Phone'), asked = async () => (await t.ops('phone')).filter((m) => !['look', 'leave', 'start'].includes(m.do)).map(({ op, req, ...m }) => m), says = (re) => t.until(async () => re.test(await t.said()));
    check('what it is for', /Follow what runs here on your phone/.test(await t.said()) && !(await t.d.getByText('Goes through').count()), await t.said());
    await t.button('Show the code').click(); check('a picture, and a code to type', await t.until(() => t.d.getByRole('img', { name: 'The code to scan' }).count()) && await says(/K7QM 4XTR/) && await says(/tazuna-phone\.example\.dev/), await t.said());
    await t.core(() => window.phoneAsks('iPhone')); check('the number, and no picture any more', await says(/Does iPhone show this number\?.*471 920/) && await t.until(async () => !(await t.d.getByRole('img', { name: 'The code to scan' }).count())), await t.said());
    await t.button('No').click(); check('no: none is there', await t.until(() => t.button('Show the code').count()) && !(await t.d.getByText('Your phones').count()));
    await t.button('Show the code').click(); await t.core(() => window.phoneAsks('iPhone')); await t.button('Yes, allow it').click(); check('allowed: it is there, connected', await says(/iPhone ?Connected/), await t.said());
    await t.button('Only while tazuna is open').click(); check('not kept reachable', await t.until(() => t.button('Show the code').count()) && await sw(t, 'Reachable while tazuna is closed').getAttribute('aria-checked') === 'false', await t.said());
    await group(t, 'What iPhone may do').getByRole('radio', { name: 'Only read' }).click(); await t.wait(); same('what it may do', await chosen(t, 'What iPhone may do'), ['Only read']);
    await t.core(() => window.phoneTell({ phones: [...window.__PHONE__.phones, { id: 'd2', name: 'Pixel 11', seen: Date.now() / 1000 - 2 * 86400, may: 'write', here: false }] }));
    await group(t, 'Goes through').getByRole('radio', { name: 'Tailscale' }).click(); check('one that has not heard of the new way, by name', await says(/Pixel 11 has not heard of this yet\. The relay stays open until it has opened tazuna once\./), await t.said());
    await sw(t, 'Reachable while tazuna is closed').click(); await t.d.getByRole('switch', { name: /^Keep this/ }).click(); await t.wait(); same('both on', await t.d.getByRole('switch').evaluateAll((x) => x.map((e) => e.getAttribute('aria-checked'))), ['true', 'true']);
    await t.core(() => window.phoneTell({ off: 'No network' })); check('why none can come', await says(/No network/));
    await t.row('iPhone').getByRole('button', { name: 'Remove' }).click(); check('asked first', await says(/Remove iPhone\?.*cut off at once/)); await t.button('Keep').click(); await t.wait(); same('kept', (await asked()).filter((m) => m.do === 'remove'), []);
    await t.row('iPhone').getByRole('button', { name: 'Remove' }).click(); await t.button('Remove').first().click(); check('taken off', await t.until(async () => !(await t.d.getByRole('radiogroup', { name: 'What iPhone may do' }).count()) && !/Remove iPhone/.test(await t.said())) && await says(/Pixel 11/), await t.said());
    await t.button('Show the code').click(); await t.d.getByRole('img', { name: 'The code to scan' }).waitFor(); await t.k.press('Escape'); await t.wait(250);
    same('all that was asked of the core', (await asked()).map((m) => [m.do, m.yes ?? m.may ?? m.way ?? m.on ?? m.phone ?? null]), [['pair', null], ['allow', false], ['pair', null], ['allow', true], ['offer_no', null], ['may', 'read'], ['way', 'tailscale'], ['closed', true], ['awake', true], ['remove', 'n7'], ['pair', null], ['pair_stop', null]]);
    check('closed, it hears no more', (await t.ops('phone')).at(-1).do === 'leave'); await t.done();
  },
  // the looks: the size by keyboard, all of them back to the defaults and undone
  async looks(b) {
    const t = await open(b, 'Appearance'), mod = engine === 'webkit' ? 'Meta' : 'Control', at = () => chosen(t, 'Text size');
    await t.k.press(`${mod}+=`); await t.wait(); same('larger', [await at(), await t.toasts()], [['Large'], 'Text size: Large']);
    await t.k.press(`${mod}+=`); await t.k.press(`${mod}+=`); await t.wait(); same('to the largest and no further', [await at(), await t.toasts()], [['Larger'], 'Text size: Larger']);
    await t.k.press(`${mod}+-`); await t.wait(); same('smaller', await at(), ['Large']);
    await group(t, 'Theme').getByRole('radio', { name: 'Dark' }).click(); await group(t, 'Answers').getByRole('radio', { name: 'Sans' }).click(); await t.button('Reset appearance').click(); await t.wait();
    same('the defaults', [await at(), await chosen(t, 'Theme'), await chosen(t, 'Answers')], [['Default'], ['System'], ['Serif']]);
    await t.undo(); same('and back', [await at(), await chosen(t, 'Theme'), await chosen(t, 'Answers')], [['Large'], ['Dark'], ['Sans']]);
    await t.k.press(`${mod}+0`); await t.wait(); same('the default by key', await at(), ['Default']);
    await t.k.press('Escape'); await t.wait(); await t.p.getByLabel('Message', { exact: true }).fill('a - b = c'); same('plain keys are text', await t.p.getByLabel('Message', { exact: true }).inputValue(), 'a - b = c');
    await t.done();
    // on the start page a message stands at its foot: "Today" over the box is a button
    const s = await open(b, null, { row: null, settings: false }); await s.k.press(`${mod}+=`); await s.wait(200);
    const over = await s.p.locator('.tz-float[role]', { hasText: 'Text size' }).boundingBox(), today = await s.p.locator('[title^="Today on this machine"]').first().boundingBox(), box = await s.p.locator('[data-composer]').first().boundingBox();
    check('off the start page\'s lines and its box', over.y > box.y + box.height && over.y > today.y + today.height, [over, today, box]); await s.done();
  },
  // closed with something typed: said, and there again; a key never is
  async leaving(b) {
    const t = await open(b, 'General');
    await t.k.press('Escape'); await t.wait(); same('nothing typed: no word', await t.toasts(), ''); await t.show();
    await t.d.getByLabel('Command after each turn').fill('make fmt'); await t.tab('Privacy & spend'); await t.d.getByLabel('Cap in dollars per 24 hours').fill('9');
    await t.tab('Providers'); await t.button('Change key', t.row('Groq')).click(); await t.d.getByLabel('Groq key').fill('sk-stand-in'); await t.button('Close').click(); await t.wait(250);
    same('what was not saved, by name', await t.toasts(), 'Not saved: the cap, the project hook and the key for Groq Back to Settings');
    await t.undo('Back to Settings'); await t.d.waitFor(); await t.wait(200); same('the key is gone', [await t.d.getByLabel('Groq key').count(), await t.core(() => document.body.innerHTML.includes('sk-stand-in'))], [0, false]);
    await t.tab('General'); same('the rest is there', await t.d.getByLabel('Command after each turn').inputValue(), 'make fmt'); await t.tab('Privacy & spend'); same('the cap too', await t.d.getByLabel('Cap in dollars per 24 hours').inputValue(), '9');
    await t.done();
  },
  // the quick-chat shortcut is pressed, not typed: what alone would be taken from every app is said, what the system refuses
  // too, and the one before stays; while it listens that one is off, so that its own keys can be pressed again
  async shortcut(b) {
    const t = await open(b, 'General'), row = t.row('Global shortcut'), record = row.getByRole('button', { name: /^(Shortcut:|Press the keys|Record a shortcut)/ }), said = () => t.said(row);
    const kept = () => t.core(() => localStorage.getItem('tazuna.hotkey')), asked = async () => (await t.sent('hotkey')).map((a) => a.keys), was = (await record.innerText()).trim(), n = async () => { const all = await asked(); return all.slice(from); };
    let from = (await asked()).length;
    await record.click(); await t.wait(); check('it listens and says so', await record.innerText() === 'Press the keys' && new RegExp(`Press the keys you want\\. Esc keeps ${was.replace(/\+/g, '\\+')}\\.`).test(await said()), await said()); same('the one in use is off meanwhile', await n(), ['']);
    await t.k.press('KeyK'); await t.wait(); check('a letter alone is not taken', /K alone would be taken from every app/.test(await said()) && await record.innerText() === 'Press the keys', await said());
    await t.k.press('Escape'); await t.wait(); same('Esc keeps the one before, Settings stay', [(await record.innerText()).trim(), (await n()).length, (await n()).at(-1) !== '', await t.d.count()], [was, 2, true, 1]);
    from = (await asked()).length; await record.click(); await t.k.down('Control'); await t.k.down('Shift'); await t.wait(); check('the keys held so far', /^Ctrl\+Shift\+…$/.test(await record.innerText()), await record.innerText());
    await t.k.press('KeyK'); await t.k.up('Shift'); await t.k.up('Control'); await t.wait(); same('pressed: set, kept, said', [await n(), await kept(), (await record.innerText()).trim(), /Saved\./.test(await said())], [['', 'Ctrl+Shift+K'], 'Ctrl+Shift+K', 'Ctrl+Shift+K', true]);
    await t.core(() => { window.__S__.hotkey = ['Alt+J', 'another app has it']; }); from = (await asked()).length; await record.click(); await t.k.press('Alt+KeyJ'); await t.wait(200);
    check('one the system refuses: why, and the one before stays', /Not set: another app has it\. Ctrl\+Shift\+K stays\./.test(await said()) && await kept() === 'Ctrl+Shift+K' && (await n()).at(-1) === 'Ctrl+Shift+K', [await said(), await n()]);
    from = (await asked()).length; await record.click(); await t.d.getByText('Quick chat', { exact: true }).first().click(); await t.wait(); same('a press elsewhere keeps it', [(await record.innerText()).trim(), (await n()).at(-1)], ['Ctrl+Shift+K', 'Ctrl+Shift+K']);
    await t.button('Turn off', row).click(); await t.wait(); same('off', [await kept(), (await n()).at(-1), (await record.innerText()).trim(), await t.button('Turn off', row).count()], ['', '', 'Record', 0]);
    // closed while it listens: the one in use is back
    await t.core(() => { window.__S__.hotkey = null; }); await record.click(); await t.k.press('Alt+KeyL'); await t.wait(); await record.click(); await t.wait(); await t.button('Close').click(); await t.wait(250); same('closed while it listens', (await asked()).at(-1), 'Alt+L');
    await t.done();
  },
  // Escape steps out of a question in sight (a key's field, "Remove the saved key?") and closes the page otherwise: one left
  // open on another page, or under the folded list, does not take it; opened from the model picker, which is gone by then,
  // the focus ends in the message box
  escape: async (browser) => {
    const t = await open(browser, 'Providers', { row: 'Names for a grey cat' });
    await t.button('Change key').first().click(); await t.wait(); await t.k.press('Escape'); await t.wait();
    same('Escape shuts the key field, not the page', [await t.d.count(), await t.d.locator('input[type=password]').count()], [1, 0]);
    await t.button('Change key').first().click(); await t.d.locator('input[type=password]').fill('typed-not-saved'); await t.tab('Appearance'); await t.k.press('Escape'); await t.wait(300);
    same('a key field on another page does not take it', await t.d.count(), 0);
    check('what was typed there is said', /^Not saved: /.test(await t.toasts()), await t.toasts());
    await t.show(); await t.tab('Privacy & spend'); await t.d.getByRole('radio', { name: 'Any provider' }).click(); await t.wait(); await t.k.press('Escape'); await t.wait();
    same('a question in sight takes it', [await t.d.count(), await t.d.getByText('For a work repository this may not be allowed.').count()], [1, 0]);
    await t.k.press('Escape'); await t.wait(300);
    await t.p.locator('[data-composer] button[aria-haspopup=dialog]').first().click(); await t.k.type('copilot'); await t.wait(300);
    await t.p.getByText('Sign in from Settings').first().click(); await t.d.waitFor(); await t.wait(300);
    await t.k.press('Escape'); await t.until(async () => !await t.d.count()); await t.wait(150);
    same('one Escape, and the focus is in the message box', [await t.d.count(), await t.at()], [0, 'Message']);
    await t.done();
  },
  // a range typed by hand: an end past the other is said, neither moves by itself
  async dates(b) {
    const t = await open(b, null, { settings: false, init: `localStorage.setItem('tazuna.usage-range', JSON.stringify({ key: 'custom', from: new Date(2026, 10, 23, 9).getTime() / 1000, to: new Date(2026, 10, 25, 18).getTime() / 1000 }))` });
    const u = t.p.getByRole('dialog', { name: 'Usage' }), from = u.getByLabel('From', { exact: true }), to = u.getByLabel('To', { exact: true }), v = async () => [await from.inputValue(), await to.inputValue(), await from.getAttribute('aria-invalid')];
    await t.k.press(engine === 'webkit' ? 'Meta+Shift+u' : 'Control+Shift+u'); await u.waitFor(); await t.wait(200);
    await from.fill('2026-11-28T09:00'); await t.wait(); same('past the end: kept as typed', await v(), ['2026-11-28T09:00', '2026-11-25T18:00', 'true']); check('and said', /The start is after the end\. Below is still/.test(await t.said(u)), (await t.said(u)).slice(0, 500));
    await to.fill('2026-11-30T18:00'); await t.wait(); same('put right by the other', [await v(), /start is after/.test(await t.said(u))], [['2026-11-28T09:00', '2026-11-30T18:00', null], false]);
    await from.fill('2025-01-12T09:00'); await t.wait(); same('the end stands', await v(), ['2025-01-12T09:00', '2026-11-30T18:00', null]);
    await from.fill(''); await t.wait(); await to.focus(); await t.wait(); same('emptied and left: the range\'s own', await v(), ['2025-01-12T09:00', '2026-11-30T18:00', null]);
    await t.done();
  },
};

(async () => {
  const browser = require('./tiles.cjs')(await require(process.env.PW || 'playwright')[engine].launch(), check), names = Object.keys(tests).filter((n) => !only || only.includes(n));
  // three at a time: each its own window
  const todo = [...names], one = async () => { for (let n; (n = todo.shift());) { try { await tests[n](browser); } catch (e) { check(n, false, String(e.message).split('\n').slice(0, 3).join(' ')); } } };
  await Promise.all([one(), one(), one()]);
  await browser.close();
  const bad = results.filter((r) => !r).length;
  console.log(`${engine}: ${results.length - bad}/${results.length} settings checks`);
  process.exit(bad ? 1 : 0);
})();
