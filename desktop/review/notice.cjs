// The one question that is no permission (2026-12-31): Firecrawl is about to be asked for the first time. Its own words and
// answers in the window, and that nothing answers it but its two buttons or their keys. No model and no network is needed.
//   PW=playwright ENGINE=webkit [SHOTS=folder] node review/notice.cjs http://127.0.0.1:1420
const fs = require('node:fs'), path = require('node:path'), audit = require('./audit.cjs');
const url = process.argv[2], engine = process.env.ENGINE || 'chromium', shots = process.env.SHOTS;
const results = [];
const check = (name, pass, detail = '') => { results.push(!!pass); if (!pass) console.log(`FAIL ${engine}: ${name}: ${typeof detail === 'string' ? detail : JSON.stringify(detail)}`); };
const same = (name, got, want) => check(name, JSON.stringify(got) === JSON.stringify(want), `${JSON.stringify(got)}, wanted ${JSON.stringify(want)}`);
const system = `(() => { const T = window.__TAURI_INTERNALS__, inv = T.invoke.bind(T), emit = T.emit.bind(T); window.__asked = []; window.__last = {};
  T.emit = (e, p) => { if (e === "tazuna-view" && p.msg?.blocks) window.__last[p.tid] = { ...window.__last[p.tid], ...p.msg }; return emit(e, p); };
  T.invoke = async (cmd, args, o) => { if (cmd === "op" && args.msg.op === "answer") { window.__asked.push([args.msg.allow, args.msg.always]); return null; } return inv(cmd, args, o); }; })()`;
// (the core's own words: firecrawl.rs)
const src = fs.readFileSync(path.join(__dirname, '../../src/firecrawl.rs'), 'utf8'), word = (k) => src.match(new RegExp(`pub const ${k}: &str = "(.*)";`))[1];
const PAGE = word('PAGE_TITLE'), SEARCH = word('SEARCH_TITLE'), TEXT = word('TEXT'), YES = word('YES'), NO = word('NO');

async function look(browser, { w = 1440, h = 900, dark = false }) {
  const name = `${dark ? 'dark' : 'light'} ${w}`, n = (x) => `${name}: ${x}`, errors = [];
  const context = await browser.newContext({ viewport: { width: w, height: h }, colorScheme: dark ? 'dark' : 'light' });
  await context.addInitScript(fs.readFileSync(path.join(__dirname, 'mock.js'), 'utf8')); await context.addInitScript(system);
  const p = await context.newPage(); p.setDefaultTimeout(6000); p.on('pageerror', (e) => errors.push(String(e).split('\n')[0]));
  await p.goto(url); await p.evaluate((t) => { localStorage.setItem('tazuna.setup', '1'); localStorage.setItem('tazuna.theme', t); }, dark ? 'dark' : 'light'); await p.reload(); await p.waitForTimeout(900);
  if (w < 1000) { await p.getByRole('button', { name: 'Conversations', exact: true }).click(); await p.waitForTimeout(300); }
  await p.locator('aside a', { hasText: 'Fix the flaky retry test' }).first().click(); await p.waitForTimeout(500);
  const card = p.locator('[data-asking]'), asked = () => p.evaluate(() => window.__asked), button = (t) => card.getByRole('button', { name: new RegExp(`^${t}`) });
  const ask = async (title, what) => { await p.evaluate((asking) => { const T = window.__TAURI_INTERNALS__, tid = [...window.__SENT__].reverse().find((x) => x[0] === 'start')[1].tid;
    T.emit('tazuna-view', { tid, msg: { ...window.__last[tid], type: 'view', from: 0, calls_from: 0, subagents_from: 0, asking } }); },
    { id: `q${Math.random()}`, tool: 'firecrawl', what, note: `once only: ${TEXT}`, once: true, queued: 0, notice: { title, text: TEXT, yes: YES, no: NO } }); await card.getByText(title).waitFor(); };
  await ask(PAGE, 'https://www.npmjs.com/package/zod');
  const said = await card.innerText();
  check(n('its own words, and the address that would go'), [PAGE, TEXT, 'https://www.npmjs.com/package/zod'].every((t) => said.includes(t)), said);
  check(n('said once, and no word of permissions'), said.split(TEXT).length === 2 && !/Allow|Decline|once only|firecrawl\?/.test(said), said);
  same(n('two answers'), await card.getByRole('button').evaluateAll((l) => l.map((b) => b.firstChild.textContent.trim())), [YES, NO]);
  await p.waitForTimeout(700); const a = await p.evaluate(audit); for (const c of Object.keys(a.contrast)) if (c.startsWith('rgba(0, 0, 0, 0)')) delete a.contrast[c];
  check(n('nothing is cut or too pale'), !a.overflowX && !Object.keys(a.contrast).length && !(a.unreadable ?? []).length, a);
  if (shots) await p.screenshot({ path: path.join(shots, `notice-${name.replace(' ', '-')}.png`) });
  await button(YES).click(); same(n('OK is a yes, once'), await asked(), [[true, false]]);
  await ask(SEARCH, 'zod 5 release date'); await p.waitForTimeout(700); check(n('a search says so'), (await card.innerText()).includes('zod 5 release date'));
  await button(NO).click(); same(n('Turn off is a no'), (await asked()).at(-1), [false, false]);
  // by key: only the letters shown, after a pause, and no "always"
  await ask(PAGE, 'https://a.example/'); await p.evaluate(() => document.activeElement?.blur()); await p.waitForTimeout(1500);
  await p.keyboard.press('a'); await p.waitForTimeout(900); same(n('"a" answers nothing'), (await asked()).length, 2);
  await p.evaluate(() => document.activeElement?.blur()); await p.waitForTimeout(900); await p.keyboard.press('n'); await p.waitForTimeout(150); same(n('"n" turns it off'), (await asked()).slice(2), [[false, false]]);
  same(n('no page errors'), errors, []); await context.close();
}

(async () => {
  if (!url) throw new Error('usage: node review/notice.cjs URL'); if (shots) fs.mkdirSync(shots, { recursive: true });
  const browser = await require(process.env.PW || 'playwright')[engine].launch();
  try { await Promise.all([{}, { dark: true }, { w: 760, h: 640 }, { w: 760, h: 640, dark: true }].map((how) => look(browser, how).catch((e) => check(`${JSON.stringify(how)} ran to its end`, false, String(e).split('\n').slice(0, 3).join(' '))))); }
  finally { await browser.close(); }
  console.log(`${engine}: ${results.filter(Boolean).length}/${results.length} notice checks`); process.exit(results.every(Boolean) ? 0 : 1);
})();
