// Automations on a built desktop with the fixture bridge: the list, one and its sentence (every word a control), a run
// started, watched and stopped, a new one tried and turned on, a message sent later from the box, what goes wrong, the
// keyboard and a narrow window. No model is needed; a few seconds an engine.
//   PW=playwright ENGINE=webkit node review/automations.cjs http://127.0.0.1:1420
// SHOTS=folder: its pictures, light and dark
const fs = require('node:fs'), path = require('node:path');
const url = process.argv[2], engine = process.env.ENGINE || 'chromium', shots = process.env.SHOTS;
const results = [];
const check = (name, pass, detail = '') => { results.push(!!pass); if (!pass) console.log(`FAIL ${engine}: ${name}: ${typeof detail === 'string' ? detail : JSON.stringify(detail)}`); };
const same = (name, got, want) => check(name, JSON.stringify(got) === JSON.stringify(want), `${JSON.stringify(got)}, wanted ${JSON.stringify(want)}`);

async function open(browser, { w = 1300, h = 860, theme = 'light', none = false, locale = 'en-GB', page = true } = {}) {
  const context = await browser.newContext({ viewport: { width: w, height: h }, colorScheme: theme, locale, deviceScaleFactor: shots ? 2 : 1, userAgent: 'Mozilla/5.0 (X11; Linux x86_64) Chrome/140' });
  await context.addInitScript(fs.readFileSync(path.join(__dirname, 'mock.js'), 'utf8'));
  if (none) await context.addInitScript(() => sessionStorage.setItem('tz.auto', 'none'));
  const p = await context.newPage(), errors = []; p.setDefaultTimeout(6000);
  p.on('pageerror', (e) => errors.push(String(e).split('\n')[0]));
  await p.goto(url); await p.waitForTimeout(400);
  const nav = async () => { if (w < 1000) { await p.getByRole('button', { name: /^Conversations/ }).first().click(); await p.waitForTimeout(200); } await p.getByRole('button', { name: /^Automations/ }).first().click(); await p.waitForTimeout(250); };
  if (page) await nav();
  const view = p.getByRole('region', { name: 'Automations' });
  return { p, context, errors, view, nav, wait: (ms = 150) => p.waitForTimeout(ms), text: () => view.innerText(), one: (name) => view.getByRole('button', { name, exact: true }).click(),
    word: (about) => view.locator(`.tz-word[title="${about}"]`), pick: async (about, label) => { await view.locator(`.tz-word[title="${about}"]`).click(); await view.getByRole('menuitemradio', { name: label }).click(); await p.waitForTimeout(80); },
    // the sentence as it reads, its fields as their values (a menu that fades out is no part of it)
    sentence: () => view.locator('p.font-prose').first().evaluate((e) => { const say = (n) => (n.classList?.contains('tz-pop') || n.tagName === 'INPUT' ? '' : n.nodeType === 3 ? n.data : n.tagName === 'INPUT' ? n.value : [...n.childNodes].map(say).join('')); return say(e).replace(/\s+/g, ' ').trim(); }),
    sent: (op) => p.evaluate((op) => window.__SENT__.filter((x) => x[1]?.msg?.op === op).map((x) => x[1].msg), op),
    toast: (words) => p.getByText(words).last().waitFor({ timeout: 4000 }).then(() => true, () => false),
    sideways: () => view.locator('.tz-scroller').evaluate((r) => window.__wide(r)),
    // how far apart the lightest and the darkest point of a piece of the page are, as drawn (0 to 255): words that something covers have none
    contrast: async (at) => { const png = (await at.screenshot()).toString('base64'); return p.evaluate(async (png) => { const i = new Image(); i.src = `data:image/png;base64,${png}`; await i.decode(); const c = document.createElement('canvas'); c.width = i.width; c.height = i.height; const g = c.getContext('2d'); g.drawImage(i, 0, 0); const d = g.getImageData(0, 0, c.width, c.height).data; let lo = 255, hi = 0; for (let k = 0; k < d.length; k += 4) { const v = (d[k] + d[k + 1] + d[k + 2]) / 3; lo = Math.min(lo, v); hi = Math.max(hi, v); } return Math.round(hi - lo); }, png); },
    shot: async (name) => { if (shots) { await p.waitForTimeout(250); await p.screenshot({ path: path.join(shots, `${name}-${w < 1000 ? 'narrow-' : ''}${theme}.png`) }); } } };
}

(async () => {
  const browser = require('./tiles.cjs')(await require(process.env.PW || 'playwright')[engine].launch(), check);
  const looks = (theme) => async () => {
    const t = await open(browser, { theme });
    check('the sidebar says how many are new', /Automations\s*2 new/.test(await t.p.locator('aside').first().innerText()));
    const text = await t.text();
    check('each with when, where and how it went', /Morning brief[\s\S]*Every weekday at 09:00[\s\S]*api-gateway[\s\S]*11 commits by 3 people/.test(text) && /1 of 412 failed/.test(text) && /Skipped: your check said no/.test(text), text);
    check('the ones that are off last', text.indexOf('Dependencies') > text.indexOf('Reviews waiting') && /Dependencies\s*Off/.test(text), text);
    await t.shot('list');
    for (const name of ['Nightly tests', 'Morning brief', 'Dependencies']) {
      const words = t.view.getByText(name, { exact: true }).last(); await words.hover({ force: true }); await t.wait(200);
      const apart = await t.contrast(words); check(`under the pointer the words of ${name} can be read`, apart > 90, apart);
    }
    await t.one('Nightly tests'); await t.wait();
    const ran = t.view.getByText(/^1 of 412 failed/).last(); await ran.hover({ force: true }); await t.wait(200);
    { const apart = await t.contrast(ran); check('and those of a run', apart > 90, apart); }
    const one = await t.text();
    check('a copy says its branch, and what is left for you', /On its branch\s*tazuna\/nightly-tests-1f0a9c/.test(one) && /Left for you:\s*git push --force origin main/.test(one), one);
    check('the month in a line', /9 runs[\s\S]*\$2\.37[\s\S]*14 skipped, free/.test(one), one);
    await t.shot('copy');
    await t.p.keyboard.press('Escape'); await t.wait(); await t.one('Morning brief'); await t.wait();
    same('its sentence', await t.sentence(), 'Every weekday at 09:00 in api-gateway, only if there are new commits. It only reads, with Opus 5.5, low.');
    { const was = t.p.viewportSize(), alone = []; for (const width of [1440, 1280, 1180, 1100, 1020]) { await t.p.setViewportSize({ width, height: 900 }); await t.wait(200); const off = await t.view.locator('.tz-word[title^="What it may do"]').evaluate((b) => { const n = document.createTreeWalker(b.closest('p'), NodeFilter.SHOW_TEXT), r = document.createRange(); while (n.nextNode() && !/\bIt\b/.test(n.currentNode.data)); const i = n.currentNode.data.indexOf('It'); r.setStart(n.currentNode, i); r.setEnd(n.currentNode, i + 2); const x = r.getBoundingClientRect(), y = b.getBoundingClientRect(); return Math.abs(x.top + x.height / 2 - y.top - y.height / 2); }); if (off > 8) alone.push([width, Math.round(off)]); } await t.p.setViewportSize(was); await t.wait(200); same('"It" stands beside its words at every width', alone, []); }
    check('skipped in a row is one line, a late one says why', /no new commits, 2 times/.test(await t.text()) && /when tazuna was closed or your computer asleep/.test(await t.text()), await t.text());
    await t.shot('one');
    await t.word('How often').click(); await t.shot('one-when'); await t.p.keyboard.press('Escape'); await t.wait();
    same('and the keyboard is back on its word', await t.p.evaluate(() => document.activeElement.textContent), 'Every weekday');
    check('Escape closes the menu alone', await t.view.getByRole('textbox', { name: 'What it should do' }).isVisible() && !await t.view.getByRole('menu').count());
    await t.word('What it may do while nobody is there').click(); await t.shot('one-may'); await t.p.keyboard.press('Escape');
    await t.word('Model and effort').click(); await t.wait(); await t.shot('one-model'); await t.p.keyboard.press('Escape'); await t.wait();
    await t.view.getByRole('button', { name: 'Run now' }).click(); await t.wait();
    check('at work: a row to watch and to stop', /Working/.test(await t.text()) && await t.view.getByRole('button', { name: 'Stop', exact: true }).isVisible() && await t.view.getByTitle('Watch it work').count() === 1 && await t.view.getByRole('button', { name: 'Run now' }).isDisabled());
    await t.shot('running');
    same('nothing sideways', await t.sideways(), 0);
    same('no errors', t.errors, []);
    await t.context.close();
  };
  // a day and a time read as the words around them, whatever clock the system has, and are fields while they are edited
  const reads = (locale, time) => async () => {
    const t = await open(browser, { locale }); await t.one('Morning brief'); await t.wait();
    same(`${locale}: its sentence`, await t.sentence(), `Every weekday at ${time} in api-gateway, only if there are new commits. It only reads, with Opus 5.5, low.`);
    // from the end of each field to the next letter: a space, no more and no less
    const gaps = () => t.view.locator('.tz-field').evaluateAll((all) => all.map((f) => { const r = document.createRange(), n = f.nextSibling, i = n.data.search(/\S/); r.setStart(n, i); r.setEnd(n, i + 1); const g = r.getBoundingClientRect().left - f.getBoundingClientRect().right; return g > 2 && g < 9 ? 'a space' : g; }));
    same(`${locale}: a space behind the time`, await gaps(), ['a space']);
    await t.shot(`reads-${locale}`);
    await t.view.getByLabel('At what time').focus(); await t.wait(200);
    same(`${locale}: and while it is edited`, await gaps(), ['a space']);
    check(`${locale}: the field shows, its words do not`, await t.view.locator('.tz-field > input').evaluate((i) => getComputedStyle(i).opacity === '1' && getComputedStyle(i.previousElementSibling).display === 'none'));
    await t.view.getByLabel('At what time').fill('17:30'); await t.view.getByRole('textbox', { name: 'What it should do' }).focus(); await t.wait();
    check(`${locale}: a new time reads the same way`, (await t.sentence()).includes(locale === 'en-US' ? 'at 5:30pm in' : 'at 17:30 in'), await t.sentence());
    await t.pick('How often', /^Once/); await t.wait();
    check(`${locale}: once, on its day`, /^Once on (Mon|Tue|Wed|Thu|Fri|Sat|Sun), [A-Z][a-z]{2} \d+(, \d{4})? at /.test(await t.sentence()), await t.sentence());
    same(`${locale}: a space behind the day and the time`, await gaps(), ['a space', 'a space']);
    await t.shot(`once-${locale}`);
    same(`${locale}: no errors`, t.errors, []);
    await t.context.close();
  };
  const parts = [reads('en-US', '9am'), reads('en-GB', '09:00'), looks('light'), looks('dark'), async () => {
    // changed: every part of the sentence, saved as it reads
    const t = await open(browser);
    await t.one('Morning brief');
    await t.pick('How often', /^Every week\b/); await t.word('On which days').click();
    // (today's weekday is chosen from the start: a second click would take it away, each Monday and Friday)
    for (const d of ['Monday', 'Friday']) { const box = t.view.getByRole('checkbox', { name: d, exact: true }); if (await box.getAttribute('aria-checked') !== 'true') await box.click(); }
    await t.p.keyboard.press('Escape'); await t.wait();
    await t.view.getByLabel('At what time').fill('07:45');
    await t.pick('Where it runs', /^Chat/);
    await t.word('Whether it is worth a run: looked at first').click(); const worth = t.view.getByRole('menuitemradio', { name: /^Only if/ }); await worth.first().waitFor();
    check('only what there is can be chosen', await worth.count() === 2 && !/small model/.test((await worth.allInnerTexts()).join()), await worth.allInnerTexts());
    await worth.filter({ hasText: 'a command' }).click(); await t.wait(80);
    const save = t.view.getByRole('button', { name: 'Save', exact: true });
    check('a check with no command is not saved', await save.isDisabled());
    await t.view.getByLabel('The command').fill('test -e go');
    const said = await t.sentence();
    check('the sentence follows', /^Every week on .*Mon.*Fri.* at 07:45 as a chat, only if a command succeeds\. It only reads, with Opus 5\.5, low\.$/.test(said), said);
    await t.shot('changed');
    await save.click(); await t.wait(250);
    const [m] = await t.sent('automation_save');
    same('saved as it reads', m && [m.id, m.on, m.dir, m.may, m.when.kind, m.when.time, m.when.days.includes(1) && m.when.days.includes(5), m.only_if], ['a1', true, null, 'read', 'week', '07:45', true, { kind: 'command', command: 'test -e go' }]);
    check('said so', await t.toast('Saved “Morning brief”'));
    await t.view.getByRole('button', { name: 'Run now' }).waitFor();
    // the other shapes
    await t.pick('How often', /^Every month/); await t.word('On which day').click(); await t.view.getByRole('button', { name: 'Last day' }).click();
    check('the last day of a month', /^Every month on the last day at 07:45/.test(await t.sentence()), await t.sentence());
    await t.pick('How often', /^Once/); check('once has a day', /^Once on [A-Z][a-z]{2}, [A-Z][a-z]{2} \d+(, \d{4})? at 07:45/.test(await t.sentence()), await t.sentence());
    await t.view.getByLabel('On which day').fill('2020-01-01'); await t.wait();
    check('a time that has passed is said, and not saved', /That time has passed/.test(await t.text()) && await save.isDisabled());
    await t.pick('How often', /5-hour limit/); check('the reset needs no time', /^Once, when my 5-hour limit resets as a chat/.test(await t.sentence()) && /Waits for your plan/.test(await t.text()), await t.sentence());
    await t.view.getByRole('button', { name: 'Discard' }).click(); check('Discard is what was saved', /^Every week on/.test(await t.sentence()));
    await t.view.getByLabel('What it should do').fill(''); check('an empty message is not saved', await save.isDisabled());
    same('no errors', t.errors, []);
    await t.context.close();
  }, async () => {
    // a run: its end is said where you are, opened from there, and stopped
    const t = await open(browser);
    await t.one('Reviews waiting for me'); await t.view.getByRole('button', { name: 'Run now' }).click();
    await t.p.getByTitle(/^All automations/).click(); await t.p.getByTitle(/^Back to the conversation/).click();
    check('its end is said over the conversation', await t.toast('Reviews waiting for me: Nothing new since this morning.'));
    await t.shot('news');
    await t.p.getByRole('button', { name: 'Open', exact: true }).last().click(); await t.wait(300);
    same('opened and read', [(await t.p.evaluate(() => window.__SENT__.filter((x) => x[0] === 'op' && x[1].msg?.op === 'resume').length)) + (await t.sent('automation_read')).length > 0, await t.view.count()], [true, 0]);
    await t.p.evaluate(() => { window.__AUTO_MS__ = 60000; }); await t.nav();
    await t.one('Morning brief'); await t.view.getByRole('button', { name: 'Run now' }).click(); await t.view.getByRole('button', { name: 'Stop', exact: true }).click(); await t.wait(200);
    check('stopped', /Stopped by you/.test(await t.text()) && await t.view.getByRole('button', { name: 'Run now' }).isEnabled(), await t.text());
    // deleted and back
    await t.view.getByRole('button', { name: 'More' }).click(); await t.p.getByRole('menuitem', { name: 'Delete' }).click(); await t.wait(200);
    check('deleted, the list again', !/Morning brief/.test(await t.text()) && /Nightly tests/.test(await t.text()));
    await t.p.getByRole('button', { name: 'Undo' }).click(); await t.wait(250); check('Undo has it back', /Morning brief/.test(await t.text()));
    // its switch in the list does not open it; what the core refuses is said
    await t.view.getByRole('switch', { name: 'Nightly tests: on' }).click(); await t.wait(200);
    check('off in the list', /Nightly tests\s*Off/.test(await t.text()) && await t.view.getByRole('switch', { name: 'Run while tazuna is closed' }).isVisible(), await t.text());
    await t.p.evaluate(() => { window.__AUTO_FAIL__ = 'this system has no systemd user timers, so tazuna has to be open'; });
    const closed = t.view.getByRole('switch', { name: 'Run while tazuna is closed' }); await closed.click();
    check('refused: why, and the switch stays off', await t.toast(/no systemd user timers/) && await closed.getAttribute('aria-checked') === 'false');
    await closed.click(); await t.wait(200); same('on', await closed.getAttribute('aria-checked'), 'true');
    same('no errors', t.errors, []);
    await t.context.close();
  }, async () => {
    // the first one: from nothing, from a start, tried before it is on
    for (const theme of ['light', 'dark']) { const t = await open(browser, { theme, none: true }); check('before the first', /What should run by itself\?/.test(await t.text())); await t.shot('none'); await t.context.close(); }
    const t = await open(browser, { none: true });
    await t.view.getByRole('button', { name: /^Nightly tests/ }).click(); await t.wait();
    same('a start is a message and its sentence', await t.sentence().then((s) => s.replace(/ in [\w-]+,/, ' in X,').replace(/with .*/, 'with M')), 'Every day at 02:00 in X, only if there are new commits. It works in a copy, with M');
    await t.shot('new');
    await t.view.getByRole('button', { name: 'Try it' }).click(); await t.wait(300);
    check('tried: kept, off, at work', /Nightly tests/.test(await t.view.getByLabel('Name').inputValue()) && /Working/.test(await t.text()) && await t.view.getByRole('switch', { name: 'Nightly tests: on' }).getAttribute('aria-checked') === 'false', await t.text());
    await t.shot('tried');
    // (one switch turns it on and off, by the words that say what it does)
    const on = t.view.getByRole('switch', { name: 'Nightly tests: on' });
    await on.click(); await t.wait(200);
    same('turned on there', [await on.count(), await on.getAttribute('aria-checked'), await t.view.getByRole('button', { name: 'Turn on' }).count()], [1, 'true', 0]);
    await t.p.keyboard.press('Escape'); await t.wait(); await t.view.getByRole('button', { name: 'New automation' }).click(); await t.wait();
    check('nothing to turn on yet', await t.view.getByRole('button', { name: 'Turn on' }).isDisabled());
    await t.p.keyboard.type('Say hello. Then stop'); await t.p.keyboard.press(process.platform === 'darwin' ? 'Meta+Enter' : 'Control+Enter'); await t.wait(250);
    check('typed at once, on with the keyboard, named by its first words', /Say hello\s/.test(await t.text()) && (await t.sent('automation_save')).at(-1).name === 'Say hello', await t.text());
    same('no errors', t.errors, []);
    await t.context.close();
  }, async () => {
    // from the message box
    const t = await open(browser, { page: false });
    const box = t.p.getByLabel('Message', { exact: true }), later = t.p.getByLabel('Send later');
    check('nothing written: nothing to send later', await later.isDisabled());
    await box.fill('Also bump the changelog'); await later.click(); await t.shot('later');
    await t.p.getByRole('menuitem', { name: /^Tomorrow morning/ }).click(); await t.wait(250);
    const m = (await t.sent('automation_save')).at(-1);
    same('kept, once, on', m && [m.prompt, m.when.kind, m.on, m.id], ['Also bump the changelog', 'once', true, null]);
    same('the box is empty', await box.inputValue(), '');
    if (m.talk) {
      check('it waits over the box', await t.p.getByRole('group', { name: 'Messages sent later' }).isVisible()); await t.shot('waits');
      await t.p.getByRole('button', { name: 'Take back' }).click(); await t.wait(250); same('taken back into the box', await box.inputValue(), 'Also bump the changelog');
    } else {
      check('said when, and what it may do', await t.toast(/^Goes tomorrow 09:00\. It /)); await box.fill('Also bump the changelog');
    }
    await later.click(); await t.p.getByRole('menuitem', { name: 'Repeat…' }).click(); await t.wait(250);
    check('Repeat opens the page with it', await t.view.getByLabel('What it should do').inputValue() === 'Also bump the changelog' && /^Every weekday at 09:00/.test(await t.sentence()), await t.sentence());
    await t.p.keyboard.press('Escape'); await t.p.keyboard.press('Escape'); await t.wait();
    await t.p.keyboard.press('Control+k'); await t.wait(); await t.p.keyboard.type('Nightly'); await t.wait(200); await t.p.keyboard.press('Enter'); await t.wait(300);
    check('⌘K opens one', await t.view.getByLabel('Name').inputValue() === 'Nightly tests');
    same('no errors', t.errors, []);
    await t.context.close();
  }, async () => {
    const t = await open(browser, { w: 560, h: 780 });
    same('narrow: the list, nothing sideways', await t.sideways(), 0); await t.shot('list');
    await t.one('Nightly tests'); await t.wait(); same('narrow: one, nothing sideways', await t.sideways(), 0); await t.shot('copy');
    for (const about of ['How often', 'Where it runs', 'Whether it is worth a run: looked at first', 'What it may do while nobody is there']) {
      await t.word(about).click(); await t.wait();
      check(`narrow: the menu of ${about} is on screen`, await t.view.getByRole('menu').first().evaluate((e) => { const r = e.getBoundingClientRect(); return r.left >= 0 && r.right <= innerWidth && r.bottom <= innerHeight; }));
      await t.p.keyboard.press('Escape'); await t.wait(60);
    }
    await t.context.close();
    const u = await open(browser, { locale: 'en-US' });
    check('the user\'s own clock', /Every weekday at 9am/.test(await u.text()), await u.text());
    await u.context.close();
  }];
  await Promise.all(parts.map((f, i) => f().catch((e) => check(`part ${i + 1} ran`, false, String(e).split('\n').slice(0, 4).join(' ')))));
  await browser.close();
  console.log(`automations ${engine}: ${results.filter(Boolean).length} of ${results.length} checks`);
  process.exit(results.every(Boolean) ? 0 : 1);
})();
