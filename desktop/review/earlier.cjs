// Earlier conversations the agent looked up, on a built desktop with the fixture bridge: how a search and a read are said while
// they run and after, what was found as rows with their words marked, a click that opens the conversation at that message, one
// that is in no list any more, and the setting. No model is needed; a few seconds an engine.
//   PW=playwright ENGINE=webkit node review/earlier.cjs http://127.0.0.1:1420
// SHOTS=folder: its pictures, light and dark
const fs = require('node:fs'), path = require('node:path');
const url = process.argv[2], engine = process.env.ENGINE || 'chromium', shots = process.env.SHOTS;
const results = [];
const check = (name, pass, detail = '') => { results.push(!!pass); if (!pass) console.log(`FAIL ${engine}: ${name}: ${typeof detail === 'string' ? detail : JSON.stringify(detail)}`); };
const same = (name, got, want) => check(name, JSON.stringify(got) === JSON.stringify(want), `${JSON.stringify(got)}, wanted ${JSON.stringify(want)}`);

async function open(browser, { w = 1240, h = 860, theme = 'light' } = {}) {
  const context = await browser.newContext({ viewport: { width: w, height: h }, colorScheme: theme, deviceScaleFactor: shots ? 2 : 1, userAgent: 'Mozilla/5.0 (X11; Linux x86_64) Chrome/140' });
  await context.addInitScript(fs.readFileSync(path.join(__dirname, 'mock.js'), 'utf8'));
  const p = await context.newPage(), errors = []; p.setDefaultTimeout(6000);
  p.on('pageerror', (e) => errors.push(String(e).split('\n')[0]));
  await p.goto(url); await p.waitForTimeout(400);
  if (w < 1000) { await p.getByRole('button', { name: /^Conversations/ }).first().click(); await p.waitForTimeout(200); }
  await p.locator('aside a[title^="Do you remember yesterday"]').first().click(); await p.waitForTimeout(400);
  const page = p.locator('[data-find-root]');
  return { p, context, errors, page, wait: (ms = 150) => p.waitForTimeout(ms), moment: async (m) => { await p.evaluate((m) => window.__EARLIER__.moment(m), m); await p.waitForTimeout(250); },
    unfold: async () => { const f = page.locator('button[aria-expanded="false"]', { hasText: /^(Worked|Working)/ }).first(); if (await f.count()) { await f.click(); await p.waitForTimeout(300); } },
    step: (words) => page.locator('button[aria-expanded]', { hasText: words }).last(),
    show: async (words) => { const s = page.locator('button[aria-expanded]', { hasText: words }).last(); if (await s.getAttribute('aria-expanded') === 'false') await s.click(); await p.waitForTimeout(150); },
    top: () => p.evaluate(() => { const r = document.querySelector('[data-find-root]').getBoundingClientRect(), m = [...document.querySelectorAll('[data-find-root] [data-msg]')].find((e) => { const b = e.getBoundingClientRect(); return b.bottom > r.top + 40; }); return m?.innerText.trim().split('\n')[0]; }),
    shot: async (name) => { if (shots) await p.screenshot({ path: path.join(shots, `${name}-${theme}.png`) }); } };
}

(async () => {
  const browser = await require(process.env.PW || 'playwright')[engine].launch();
  for (const theme of ['light', 'dark']) {
    const t = await open(browser, { theme });
    await t.moment('searching'); await t.unfold();
    check('a search that runs says so', /Searching earlier conversations\s*refund rounding/.test(await t.page.innerText()), await t.page.innerText());
    await t.shot('searching');
    await t.moment('reading');
    check('a read that runs names the conversation', /Reading an earlier conversation\s*“Refunds are off by a cent on some orders, can you find out why\?”\s*message 3/.test(await t.page.innerText()), await t.page.innerText());
    await t.moment('done'); await t.unfold();
    const text = await t.page.innerText();
    check('the fold says it in a few words', /looked up earlier conversations/.test(text) && !/other tool|mcp__|k3f9a/.test(text), text);
    check('how many it found, beside its row', /refund rounding\s*3 conversations/.test(text) && /store credit\s*nothing found/.test(text), text);
    await t.shot('row');
    await t.step('refund rounding').click(); await t.wait();
    const found = await t.page.innerText();
    check('what it found, as rows', /The best 5 of 23 matching messages/.test(found) && /yesterday 14:31/.test(found) && !/Read one in full|\[k3f9a\]/.test(found), found);
    same('its words marked, endings and all', [...new Set((await t.page.locator('mark').allInnerTexts()).map((x) => x.toLowerCase()))].sort(), ['refund', 'refunds', 'round', 'rounded', 'rounding']);
    check('every one it found is in view', await t.page.getByRole('region', { name: /Which rounding/ }).isVisible() && await t.page.evaluate((r) => [...r.querySelectorAll('section')].every((e) => { const b = e.parentElement; return b.scrollHeight <= b.clientHeight + 1; })));
    check('its length at rest, Open under the pointer', !await t.page.getByRole('region', { name: /Speed up/ }).getByText('Open', { exact: true }).isVisible() && await t.page.getByRole('region', { name: /Speed up/ }).getByText('9 messages').isVisible());
    same('nothing pushes the page sideways', await t.p.evaluate(() => { const r = document.querySelector('[data-find-root]'); return r.scrollWidth - r.clientWidth; }), 0);
    await t.shot('found');
    await t.step('refund rounding').click(); await t.wait();
    await t.step('Read an earlier conversation').click(); await t.wait();
    const read = await t.page.innerText();
    check('a message read in full, as it went', /do the same for partial refunds/.test(read) && /\$ grep -rn/.test(read) && /- return lines\.map/.test(read) && !/Message 3 of 4|It finished\.|User: |old_string/.test(read), read);
    await t.shot('read');
    // opened at the message, not at its end
    await t.step('Read an earlier conversation').click(); await t.wait();
    await t.step('refund rounding').click(); await t.wait();
    await t.page.getByTitle('Open it at message 3').click(); await t.wait(700);
    same('the click opens it at that message', await t.top(), 'And do the same for partial refunds, but keep the old rounding for orders before the switch');
    await t.shot('opened');
    same('no errors', t.errors, []);
    await t.context.close();
  }
  // the other shapes, the keyboard, one that is gone, a narrow window, the setting
  const parts = [async () => {
    const t = await open(browser);
    await t.moment('latest'); await t.unfold(); await t.show('Listed earlier conversations');
    const text = await t.page.innerText();
    check('the latest, with how each was left', /Listed earlier conversations\s*15 conversations/.test(text) && /Latest first/.test(text) && /12 older not shown/.test(text) && /Dec 18, 09:31/.test(text), text);
    await t.shot('latest');
    await t.moment('output'); await t.unfold(); await t.show('81731');
    check('a step\'s output said to be one', /Not in what was said, only in what a command printed/.test(await t.page.innerText()));
    await t.shot('output');
    const other = t.page.getByTitle('Open that conversation'); await other.last().click(); await t.wait(4300);
    check('one in no list any more says so', /not in your list any more/.test(await t.p.locator('body').innerText()));
    await t.context.close();
  }, async () => {
    const t = await open(browser);
    await t.moment('done'); await t.unfold(); await t.step('refund rounding').focus(); await t.p.keyboard.press('Enter'); await t.wait();
    let on = '';
    // (Safari's Tab leaves buttons out until asked: Alt-Tab goes to them; a box that scrolls is a stop of its own)
    for (let i = 0; i < 3 && !on.startsWith('Open this'); i++) { await t.p.keyboard.press(engine === 'webkit' ? 'Alt+Tab' : 'Tab'); on = await t.p.evaluate(() => document.activeElement.title || document.activeElement.getAttribute('aria-description') || ''); }
    await t.p.keyboard.press('Enter'); await t.wait(700);
    check('the keyboard opens one', /^Open this conversation$/.test(on) && /Refunds are off by a cent/.test(await t.page.innerText()) && !/store credit/.test(await t.page.innerText()), on);
    await t.context.close();
  }, async () => {
    // ⌘K, inside messages: the found conversation opens at the message with the words, also when it is open already
    const t = await open(browser);
    const search = async () => {
      await t.p.keyboard.press('Control+k'); await t.wait(); await t.p.keyboard.press('Tab'); await t.wait();
      await t.p.keyboard.type('partial refunds'); await t.p.getByRole('dialog').getByText('keep the old rounding').waitFor(); await t.shot('palette');
      await t.p.keyboard.press('Enter'); await t.wait(700);
    };
    const want = 'And do the same for partial refunds, but keep the old rounding for orders before the switch';
    await search(); same('a message found with ⌘K opens at its place', await t.top(), want);
    await t.page.evaluate((r) => r.scrollTo(0, 0)); await t.wait(300);
    await search(); same('again, the conversation open', await t.top(), want);
    await t.context.close();
  }, async () => {
    const t = await open(browser, { w: 560, h: 780 });
    await t.p.keyboard.press('Escape'); await t.moment('done'); await t.unfold(); await t.step('refund rounding').click(); await t.wait();
    same('a narrow window: nothing sideways', await t.p.evaluate(() => { const r = document.querySelector('[data-find-root]'); return r.scrollWidth - r.clientWidth; }), 0);
    await t.shot('narrow');
    await t.context.close();
  }, async () => {
    for (const theme of ['light', 'dark']) {
      const t = await open(browser, { theme });
      await t.p.evaluate(() => localStorage.setItem('tazuna.settings-tab', 'General')); await t.p.keyboard.press('Control+,'); await t.wait(500);
      const general = t.p.getByRole('tab', { name: 'General' }).or(t.p.getByRole('button', { name: 'General' })).first(); if (await general.count()) await general.click(); await t.wait(300);
      const s = t.p.getByRole('switch', { name: 'Look up earlier conversations' });
      same('the setting is on until it is switched off', await s.getAttribute('aria-checked'), 'true');
      await t.shot('setting');
      await s.click(); await t.wait(300);
      same('off, and kept', [await s.getAttribute('aria-checked'), await t.p.evaluate(() => window.__SENT__.filter((x) => x[1]?.msg?.op === 'recall').map((x) => x[1].msg.on).concat(window.__KEPT__.recall))], ['false', [false]]);
      await t.context.close();
    }
  }];
  await Promise.all(parts.map((f) => f().catch((e) => check('ran', false, String(e).split('\n').slice(0, 3).join(' ')))));
  await browser.close();
  console.log(`earlier ${engine}: ${results.filter(Boolean).length} of ${results.length} checks`);
  process.exit(results.every(Boolean) ? 0 : 1);
})();
