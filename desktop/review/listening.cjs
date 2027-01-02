// A model that listens for one that cannot hear (2026-12-29) on a built desktop with the fixture bridge: the setting (Models by job: off, who
// can, the test sound that is heard or gets lost, no provider that has one), and a conversation in which two sounds were
// listened to: the step at work, opened, played from a line, one that failed, one that is not kept any more, the page's own.
// The sounds are played for real by the engine. No model and no network is needed; about 12 seconds an engine.
//   PW=playwright ENGINE=webkit [SHOTS=folder] node review/listening.cjs http://127.0.0.1:1420
const fs = require('node:fs'), path = require('node:path'), audit = require('./audit.cjs');
const url = process.argv[2], engine = process.env.ENGINE || 'chromium', shots = process.env.SHOTS;
const results = [];
const check = (name, pass, detail = '') => { results.push(!!pass); if (!pass) console.log(`FAIL ${engine}: ${name}: ${typeof detail === 'string' ? detail : JSON.stringify(detail)}`); };
const same = (name, got, want) => check(name, JSON.stringify(got) === JSON.stringify(want), `${JSON.stringify(got)}, wanted ${JSON.stringify(want)}`);

async function open(browser, { w = 1440, h = 900, dark = false } = {}) {
  const context = await browser.newContext({ viewport: { width: w, height: h }, colorScheme: dark ? 'dark' : 'light', userAgent: 'Mozilla/5.0 (X11; Linux x86_64) Chrome/140' });
  await context.addInitScript('window.__HEARING_ROW__ = true;'); await context.addInitScript(fs.readFileSync(path.join(__dirname, 'mock.js'), 'utf8'));
  const p = await context.newPage(), errors = []; p.setDefaultTimeout(6000);
  p.on('pageerror', (e) => errors.push(String(e).split('\n')[0])); p.on('console', (m) => { if (m.type() === 'error') errors.push(m.text().slice(0, 200)); });
  await p.goto(url); await p.evaluate((t) => { localStorage.setItem('tazuna.setup', '1'); localStorage.setItem('tazuna.theme', t); localStorage.setItem('tazuna.settings.tab', 'Models by job'); }, dark ? 'dark' : 'light'); await p.reload(); await p.waitForTimeout(900);
  const t = { p, context, errors, k: p.keyboard, wait: (ms) => p.waitForTimeout(ms), name: `${dark ? 'dark' : 'light'}${w < 1000 ? ' narrow' : ''}`,
    asked: () => p.evaluate(() => window.__SENT__.filter(([c, a]) => c === 'op' && a.msg.op === 'jobs' && a.msg.job).map(([, a]) => a.msg)) };
  t.is = async (f, ms = 5000) => { for (const end = Date.now() + ms; Date.now() < end; await t.wait(40)) if (await f()) return true; return false; };
  t.aside = async () => { if (w < 1000) { await p.getByRole('button', { name: 'Conversations', exact: true }).click(); await t.wait(300); } };
  t.clean = async (what) => { await t.wait(350); const a = await p.evaluate(audit); for (const c of Object.keys(a.contrast)) if (c.startsWith('rgba(0, 0, 0, 0)')) delete a.contrast[c]; /* (the light that runs over "Working"; the sidebar's own headings are not this suite's) */ a.small = a.small.filter((s) => !/the chats/.test(s)); check(`${t.name}: ${what}: nothing cut, all readable`, !Object.values(a).some((v) => (Array.isArray(v) ? v.length : v && typeof v === 'object' ? Object.keys(v).length : v)), a); if (shots) await p.screenshot({ path: path.join(shots, `listening-${what}-${t.name.replace(' ', '-')}-${engine}.png`) }); };
  return t;
}

// Settings, Models by job: who listens is picked as every job's model is, from the same list, and is played a test sound first
async function setting(t) {
  const n = (x) => `${t.name}: ${x}`, { p } = t, pick = p.getByRole('button', { name: /^How something sounds: / }), list = p.getByRole('dialog', { name: 'Model for: How something sounds' }), of = (name, via) => list.getByRole('group', { name: via }).locator('[data-row]').filter({ hasText: name });
  await t.aside(); await p.locator('aside').getByRole('button', { name: /^Settings/ }).first().click();
  await pick.waitFor(); await pick.scrollIntoViewIfNeeded(); const at = () => pick.getAttribute('aria-label'), row = async () => (await pick.locator('xpath=ancestor::*[contains(., "Listens for a model")][1]').innerText()).replace(/\s+/g, ' '), flat = async (l) => (await l.innerText()).replace(/\s+/g, ' ');
  same(n('off at first'), await at(), 'How something sounds: Off'); check(n('and the page says what that means'), /Until you pick a model, no file goes anywhere\./.test(await p.locator('section[data-part="Sees and hears"]').innerText()), await row());
  await pick.click(); check(n('everybody who can listen is there'), await t.is(async () => await list.locator('[data-row]:not([data-row=footer])').count() === 5), await list.locator('[data-row]').count());
  const first = of('GPT-6.3 Astra', 'SubRouter'); check(n('with its score in our test and its price'), /GPT-6\.3 Astra 31 of 32 details right in our test under \$0\.001/.test(await flat(first)), await flat(first)); same(n('nobody can be turned off where nobody is picked'), await list.getByRole('button', { name: 'Turn off' }).count(), 0); await t.clean('who');
  // a test sound first: only one that hears it is taken, and no other is asked meanwhile
  await first.click(); check(n('it is played a test sound'), await t.is(async () => /Playing it a test sound/.test(await row()) && await at() === 'How something sounds: trying GPT-6.3 Astra', 1500), await row()); same(n('the others wait'), await pick.isDisabled(), true); same(n('the core was told'), await t.asked(), [{ op: 'jobs', job: 'hear', pick: 'subrouter:gpt-6-3-astra' }]); await t.clean('trying');
  check(n('it heard it, and listens'), await t.is(async () => await at() === 'How something sounds: GPT-6.3 Astra' && await pick.isEnabled()), await at()); check(n('who gets them, and what one costs'), /SubRouter, under \$0\.001 a recording/.test(await row()), await row());
  await pick.click(); const lost = of('GPT-6.3 Astra', 'Mortera'); await lost.click(); check(n('a sound that got lost is said'), await t.is(async () => /GPT-6\.3 Astra through Mortera: the test sound never reached it\. It was not picked\./.test(await row())), await row()); same(n('the one before still listens'), await at(), 'How something sounds: GPT-6.3 Astra'); await t.clean('lost');
  await pick.click(); check(n('and the list says it too'), /GPT-6\.3 Astra the test sound never reached it/.test(await flat(lost)), await flat(lost)); check(n('the one that listens stands first'), /GPT-6\.3 Astra SubRouter, 31 of 32/.test(await flat(list.getByRole('group', { name: 'Current' }))), await flat(list));
  await list.getByRole('button', { name: 'Turn off' }).click(); check(n('off again'), await t.is(async () => await at() === 'How something sounds: Off'), await at()); same(n('and told'), (await t.asked()).at(-1), { op: 'jobs', job: 'hear', pick: null });
  // no provider of yours has one
  await p.evaluate(() => { window.__EARS__.models = []; window.__TAURI_INTERNALS__.emit('tazuna-view', { tid: window.__SENT__.findLast(([c, a]) => c === 'op' && a.msg.op === 'jobs')[1].tid, msg: { type: 'jobs', jobs: window.__JOBS__() } }); });
  const add = p.getByRole('button', { name: 'Add a provider' }); check(n('none that can: how to get one'), await t.is(async () => await add.count() === 1), 'no way to one'); await t.clean('none');
  await add.click(); check(n('it leads to the providers'), await t.is(async () => await p.getByRole('tab', { name: 'Providers' }).or(p.getByRole('button', { name: 'Providers' })).first().evaluate((e) => /true|page/.test(`${e.getAttribute('aria-selected')} ${e.getAttribute('aria-current')} ${e.getAttribute('aria-pressed')}`))), 'not there');
}

async function heard(t) {
  const n = (x) => `${t.name}: ${x}`, { p } = t, main = p.locator('main'), moment = (m) => p.evaluate((m) => window.__HEARING__.moment(m), m), step = (re) => main.getByRole('button', { name: re });
  await t.aside(); await p.locator('aside a', { hasText: 'Make a jump and a coin' }).first().click(); await t.wait(500);
  await moment('listening'); check(n('at work it says what it listens to'), await t.is(async () => /Listening to\s+sounds\/\s*jump\.wav/.test(await main.innerText())), await main.innerText()); await t.clean('listening');
  await moment('done'); const fold = main.getByRole('button', { name: /listened to 3 recordings/ }); check(n('the reply says how many'), await t.is(async () => await fold.count() === 1), await main.innerText());
  await t.is(async () => await fold.getAttribute('aria-expanded') === 'false', 2500); /* (it folds once the reply is over) */ if (await fold.getAttribute('aria-expanded') !== 'true') await fold.click(); await t.wait(400); const one = step(/^Listened to/).first(); check(n('its row: the file and how long it is'), /Listened to\s*sounds\/\s*jump\.wav\s*0\.4 s/.test(await one.innerText()), await one.innerText());
  await one.click(); const play = main.getByRole('button', { name: /^(Play|Pause)$/ }).first(), wave = main.getByRole('slider').first(), lines = main.locator('ol li button'); check(n('opened, the sound is there to play'), await t.is(async () => await play.count() && await play.isEnabled()), await main.innerText());
  const words = (await main.innerText()).replace(/\s+/g, ' '); check(n('what was asked and heard'), /Asked: Does it sound like a light jump\?.*0\.0 s A buzzy tone that falls quickly.*0\.3 s It stops dead/.test(words), words); check(n('what was measured, by whom, for how much'), /Measured 0\.4 s, peak -13 dB, average -17 dB, ends at full volume Heard by GPT-6\.3 Astra through SubRouter ?\$0\.00017 ?It can mishear a detail/.test(words), words);
  check(n('the message box keeps the keyboard'), await p.evaluate(() => !/Play|Pause/.test(document.activeElement?.getAttribute('aria-label') ?? '')), 'the player took it'); await t.clean('heard');
  same(n('a line for each place'), await lines.count(), 2); await lines.nth(1).click(); check(n('a click on a line plays from there'), await t.is(async () => Number(await wave.getAttribute('aria-valuenow')) >= 0.29, 1500), await wave.getAttribute('aria-valuenow'));
  await t.is(async () => (await play.getAttribute('aria-label')) === 'Play'); await play.click(); check(n('the line that is heard is lit'), await t.is(async () => lines.first().evaluate((e) => /bg-accent-soft/.test(e.className)), 1500), await lines.first().evaluate((e) => e.className)); check(n('and none once it ends'), await t.is(async () => !(await lines.evaluateAll((l) => l.some((e) => /bg-accent-soft/.test(e.className))))), 'still lit');
  // the listener's money is a provider's: beside the plan's part, in the sum, and in no model call
  const line = main.locator('button[title^="The receipt: every"]'); check(n('the line under the reply: the plan and the listener, apart'), /\$0\.092 at API prices, not billed.*\$0\.00051 for listening/s.test(await line.innerText()), await line.innerText());
  await line.click(); const slip = main.locator('.tz-slip'); await t.is(async () => /for listening/.test(await slip.innerText())); /* (it opens first) */ const paid = (await slip.innerText()).replace(/\s+/g, ' ');
  check(n('its receipt: the tools have a price, the total is the sum'), /Tools .*\$0\.00051 Total .*\$0\.093 /.test(paid), paid); check(n('and who was paid'), /Claude at API prices \$0\.092 On your Claude plan not billed Paid to SubRouter for listening \$0\.00051/.test(paid), paid); await t.clean('receipt'); await line.click();
  // the second one is its own recording, though the file has the same name
  await step(/^Listened to/).nth(1).click(); check(n('the same file later: what it was then'), await t.is(async () => (await main.getByRole('slider').count()) === 4 /* (the answer plays both too) */ && /It fades out softly/.test(await main.innerText())), await main.innerText());
  await moment('failed'); await t.wait(400); const bad = step(/Listened to/).first(); if (!(await bad.count())) await main.getByRole('button', { expanded: false }).first().click(); await t.wait(300); check(n('one that did not work is no success'), await bad.locator('svg[aria-label="failed"]').count() === 1, await bad.innerHTML());
  if (await bad.getAttribute('aria-expanded') !== 'true') await bad.click(); check(n('and says why'), await t.is(async () => /the recording did not reach GPT-6\.3 Astra through SubRouter/.test(await main.innerText())), await main.innerText()); await t.clean('failed');
  await moment('page'); await t.wait(400); const fold2 = main.getByRole('button', { name: /listened to 1 recording/ }); if (await fold2.count() && await fold2.getAttribute('aria-expanded') !== 'true') await fold2.click(); await t.wait(300);
  const paged = step(/^Listened to/).first(); check(n('what the browser recorded has a name of its own'), /Listened to\s*the page.s recording\s*3 s/.test(await paged.innerText()), await paged.innerText()); check(n('in words, not as a file'), await paged.evaluate((e) => ![...e.querySelectorAll('*')].some((x) => /recording/.test(x.textContent) && /mono/i.test(getComputedStyle(x).fontFamily))), await paged.innerHTML()); await paged.click();
  check(n('a recording that is gone: what was heard stays'), await t.is(async () => /The recording is not kept on this computer\./.test(await main.innerText()) && /A slow piano tune/.test(await main.innerText())), await main.innerText()); same(n('with no line to press'), await lines.count(), 0); await t.clean('page');
}

(async () => {
  if (!url) throw new Error('usage: node review/listening.cjs URL'); if (shots) fs.mkdirSync(shots, { recursive: true });
  const browser = require('./tiles.cjs')(await require(process.env.PW || 'playwright')[engine].launch(engine === 'chromium' ? { args: ['--autoplay-policy=no-user-gesture-required'] } : {}), check);
  try {
    await Promise.all([[setting, {}], [setting, { w: 760, h: 640, dark: true }], [heard, {}], [heard, { w: 760, h: 640, dark: true }]].map(async ([run, how]) => {
      let t; try { t = await open(browser, how); await run(t); } catch (e) { check(`${run.name} ran to its end`, false, String(e).split('\n').slice(0, 3).join(' ')); }
      if (t) { same(`${t.name}: ${run.name}: no page errors`, t.errors, []); await t.context.close(); }
    }));
  } finally { await browser.close(); }
  console.log(`${engine}: ${results.filter(Boolean).length}/${results.length} checks passed`);
  if (results.some((r) => !r)) process.exitCode = 1;
})().catch((e) => { console.error(e); process.exitCode = 1; });
