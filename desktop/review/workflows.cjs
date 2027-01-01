// Offline interaction regressions. Serve a built desktop, then run:
// PW=playwright ENGINE=webkit node review/workflows.cjs http://127.0.0.1:1420 [capture directory]
// Pass --baseline only to capture the same actions on a build from before these fixes.
const fs = require('node:fs'), path = require('node:path');
const browserType = require(process.env.PW || 'playwright')[process.env.ENGINE || 'chromium'];
const url = process.argv[2], out = process.argv[3], baseline = process.argv.includes('--baseline');
const fixture = fs.readFileSync(path.join(__dirname, 'mock.js'), 'utf8');
const checks = [], errors = [];
const check = (name, pass, detail = '') => {
  checks.push({ name, pass: !!pass, detail });
  if (!pass) console.log(`FAIL ${name}: ${JSON.stringify(detail)}`);
};
async function run(browser, theme) {
  const p = await browser.newPage({ viewport: { width: 1280, height: 800 }, colorScheme: theme });
  p.setDefaultTimeout(3500);
  p.on('pageerror', e => errors.push(e.message));
  await p.addInitScript(fixture);
  await p.addInitScript(() => {
    if (!sessionStorage.getItem('seeded')) localStorage.setItem('tazuna.draft-files.new', JSON.stringify(Array.from({ length: 18 }, (_, i) => `/workspace/analysis/week-${i + 1}-summary.md`)));
    // (the terminal as a tab of the work panel, where the bridge of this file looks for it)
    localStorage.setItem('tazuna.terminal-at', 'side');
    sessionStorage.setItem('seeded', '1');
  });
  await p.goto(url);
  const wait = (ms = 220) => p.waitForTimeout(ms);
  const msg = p.getByRole('textbox', { name: 'Message', exact: true });
  const click = async (locator) => { await locator.first().click(); await wait(); };
  const key = async k => { await p.keyboard.press(k); await wait(); };
  const btn = name => p.getByRole('button', { name, exact: true });
  const open = async title => { await click(p.locator(`aside a[title^="${title}"]`)); await wait(270); };
  const shot = async name => {
    if (!out) return;
    await p.mouse.move(1, 1); await wait();
    await p.screenshot({ path: path.join(out, `${theme}-${name}.png`) });
  };
  await msg.waitFor(); await wait(650);
  await shot('attachments');
  const files = await p.locator('[data-composer]').boundingBox();
  // (eighteen files: three rows and a part of the fourth, over the start page's three lines)
  check('bounded attachment list', files.height < 310, files.height);
  await p.evaluate(() => { localStorage.removeItem('tazuna.draft-files.new'); });
  await p.reload(); await msg.waitFor(); await wait(700);
  await p.evaluate(() => {
    const t = window.__TAURI_INTERNALS__, invoke = t.invoke.bind(t), view = t.view.bind(t);
    t.invoke = async (cmd, a) => {
      if (cmd !== 'read_file') return invoke(cmd, a);
      if (a.path === 'missing.ts') throw new Error('File not found');
      const lines = Array.from({ length: 2300 }, (_, i) => `const retry${i + 1} = ${i};`);
      lines[1] = 'const first = "green tea";'; lines[2010] = 'const last = "İ green tea, green tea";';
      return { path: a.path, abs: `/project/${a.path}`, lines: lines.length, text: lines.join('\r\n') + '\r\n' };
    };
    t.view = (id, v) => {
      if (v.session_id === 'c1') v.blocks[1].text = '## A deterministic retry\n\nWait for the clock instead of sleeping.\n\n```typescript\nconst delay = 100;\nawait vi.advanceTimersByTimeAsync(delay);\n```\n\n> Use the same clock in CI.\n\n| Attempt | Delay |\n|---|---:|\n| First | 80 ms |\n| Retry | 100 ms |';
      return view(id, v);
    };
  });
  await shot('start');
  await click(p.locator('button:has-text("Settings")'));
  const nav = p.locator('nav[aria-label=Settings]');
  for (const name of ['General', 'Privacy & spend', 'Providers', 'Tools & plugins', 'About', 'Appearance']) {
    await click(nav.getByText(name, { exact: true }));
    check(`Settings / ${name}`, (await nav.locator('[aria-current]').innerText()) === name);
    await shot(name.split(' ')[0].toLowerCase());
  }
  for (const accent of ['Indigo', 'Jade', 'Amber', 'Graphite', 'Rose']) {
    const swatch = p.getByRole('radio', { name: accent, exact: true });
    await click(swatch); check(`Accent ${accent}`, await swatch.getAttribute('aria-checked') === 'true');
  }
  await click(p.getByRole('radio', { name: 'Sans', exact: true })); await shot('appearance-custom');
  if (await btn('Reset appearance').count()) await click(btn('Reset appearance'));
  check('reset typography and accent', await p.evaluate(() => !document.documentElement.dataset.accent && !document.documentElement.classList.contains('prose-sans')));
  // (the default sidebar is the slim one; what follows goes by its rows)
  await p.evaluate(() => { localStorage.setItem('tazuna.sidebar', 'full'); dispatchEvent(new Event('tz-looks')); });
  if (baseline) { await click(p.getByRole('radio', { name: 'Ai', exact: true })); await click(p.getByRole('radio', { name: 'Serif', exact: true })); }
  await key('Escape');
  await click(p.locator('[title^="Today on this machine"]')); await wait(500);
  const bars = p.locator('[role=dialog] [role=group][tabindex="0"]').last();
  await bars.focus(); await key('ArrowLeft'); await shot('usage');
  check('usage separates plan from billed', (await bars.getAttribute('aria-label')).includes('not billed'));
  await key('Escape'); await open('Names for'); await shot('answer');
  await msg.fill('Please explain these changes.'); await msg.evaluate(e => e.setSelectionRange(0, 0));
  await p.keyboard.type('/mod'); await wait(); await shot('commands'); await key('Tab');
  await shot('preserved'); check('slash command preserves suffix', await msg.inputValue() === 'Please explain these changes.', await msg.inputValue());
  const search = p.getByLabel('Search models and providers');
  await search.fill('zzzz-no-model'); await wait(); await shot('no-model');
  if (await btn('Clear search and filters').count()) await click(btn('Clear search and filters'));
  check('reset model search', await search.inputValue() === '');
  await search.fill(''); await wait(); await shot('models'); await key('Escape');
  await msg.fill('/mod'); await key('Shift+Enter');
  check('Shift+Enter leaves command untouched', await msg.inputValue() === '/mod\n');
  if (await search.isVisible()) await key('Escape');
  await msg.fill(''); await open('Fix the flaky');
  await msg.fill('Review @ret'); await wait(); await key('Shift+Enter'); await shot('newline');
  check('Shift+Enter with a file menu', await msg.inputValue() === 'Review @ret\n');
  await msg.fill('Review @ret'); await wait(); await key('Tab'); check('complete file', await msg.inputValue() === 'Review @src/retry.ts ', await msg.inputValue());
  await key('ControlOrMeta+z'); check('undo file completion', await msg.inputValue() === 'Review @ret', await msg.inputValue());
  await key('ControlOrMeta+Shift+z'); check('redo file completion', await msg.inputValue() === 'Review @src/retry.ts ');
  await msg.fill('Review @zzzzzzzzz'); await wait(); await shot('no-file'); await key('Escape');
  await msg.fill('Please rerun the flaky test.'); await key('Enter'); await msg.fill('Also check the clock.'); await shot('queue');
  await click(p.locator('[title^="Move back into the message box"]')); await shot('edit-queue');
  check('editing queued message keeps current draft', await msg.inputValue() === 'Also check the clock.\n\nPlease rerun the flaky test.', await msg.inputValue());
  await msg.fill(''); await p.emulateMedia({ reducedMotion: 'reduce' }); await wait();
  const moving = await p.evaluate(() => document.getAnimations().map(a => a.animationName));
  check('reduced motion', !moving.length, moving); await shot('motion');
  await p.emulateMedia({ reducedMotion: 'no-preference' });
  await click(p.locator('[title^="The receipt:"]')); await shot('receipt');
  check('elapsed time on receipt', (await p.locator('.tz-slip').first().innerText()).includes('41 s'));
  await click(p.locator('[title^="The receipt:"]'));
  await click(p.locator('button:has-text("Review")'));
  const review = p.locator('[aria-label="Review changes"]'), editor = review.locator('textarea');
  const lines = review.locator('[aria-label^="Comment on line"]');
  await click(lines.first()); await editor.fill('Please keep this timeout under 100 ms.'); await click(lines.nth(1)); await shot('unsaved');
  await click(lines.first()); await shot('resumed');
  check('resume unfinished comment', await editor.inputValue() === 'Please keep this timeout under 100 ms.');
  await editor.fill('Do not send this draft.'); await key('Escape');
  await click(review.getByText('Branch', { exact: true }));
  check('scope isolation', !(await review.innerText()).includes('Do not send'));
  await click(review.getByText('Turn', { exact: true })); await click(lines.nth(1)); await editor.fill('Save this one'); await key('Control+Enter');
  await click(review.getByText('Split', { exact: true })); await shot('split');
  check('one saved comment and one separate draft', (await review.innerText()).includes('Do not send') && (await review.innerText()).includes('Send 1 comment'));
  await click(review.getByRole('checkbox')); await shot('progress');
  check('progress counts viewed files', await review.locator('[role=progressbar][aria-valuenow="1"]').count() === 1);
  await click(review.getByRole('checkbox')); await key('Escape');
  await click(p.locator('button:has-text("Review")'));
  check('draft survives reopening review', (await review.innerText()).includes('Do not send'));
  await key('Escape');
  const peek = async path => { await p.evaluate(path => dispatchEvent(new CustomEvent('tazuna-peek', { detail: { path, line: 12 } })), path); await wait(440); };
  await peek('main.ts'); await key('Control+f'); const find = p.getByLabel('Find in this file');
  await find.fill('green tea'); await wait(280); await key('Enter'); await shot('find');
  const status = () => p.locator('[data-peek-dialog] [role=status]').innerText();
  check('whole-file matches', await status() === '2 of 3', await status());
  check('window around distant hit', await p.locator('[data-source-line="2011"]').count() === 1 && await p.locator('[data-source-line]').count() <= 1000);
  await key('Enter'); await key('Enter'); check('find wraps to start', await status() === '1 of 3');
  await key('Shift+Enter'); check('backwards across window', await status() === '3 of 3');
  await find.fill('no such line'); await wait(); check('no results', await status() === 'No matches');
  await click(p.locator('[data-peek-find-root]')); await key('Escape'); await shot('escape');
  check('escape dismisses inner search', !await find.isVisible() && !!await p.locator('[data-peek-dialog]').count());
  await key('Escape'); check('next escape closes file peek', !await p.locator('[data-peek-dialog]').count());
  if (await find.isVisible()) { await find.focus(); await key('Escape'); await key('Escape'); }
  await peek('missing.ts'); check('preview error', (await p.locator('[data-peek-dialog]').innerText()).includes('File not found')); await key('Escape');
  await p.setViewportSize({ width: 1440, height: 870 }); await wait();
  await click(p.locator('button[title^="Open the work panel"]')); await wait(350); await shot('work');
  await p.getByRole('separator', { name: 'Width of the work panel' }).focus(); await key('Home');
  const tab = name => p.getByRole('tab', { name, exact: true });
  await click(tab('Terminal')); await wait(450); await key('Control+Shift+f');
  const terminalFind = p.getByLabel('Find in terminal'); await terminalFind.fill('unmatched'); await wait(); await shot('terminal');
  check('terminal search fits minimum width', await terminalFind.evaluate(e => { const r = e.closest('[role=search]').getBoundingClientRect(), parent = e.closest('#tz-term-panel').getBoundingClientRect(); return r.left >= parent.left && r.right <= parent.right; }));
  await p.getByLabel('Close terminal find').focus(); await key('Escape'); check('terminal find closes from its controls', !await terminalFind.isVisible());
  await click(tab('Work')); await open('The upload e2e');
  if (!await p.locator('#tz-panel-tab-subs').isVisible()) await click(p.locator('button[data-panel=true]'));
  await click(p.locator('#tz-panel-tab-subs')); await wait(350); await shot('subagents');
  check('agent groups', (await p.locator('body').innerText()).includes('Running'));
  await p.close();
}
(async () => {
  if (out) fs.mkdirSync(out, { recursive: true });
  const browser = require('./tiles.cjs')(await browserType.launch(), check);
  try { for (const theme of ['light', 'dark']) await run(browser, theme); }
  finally {
    await browser.close();
    if (out) fs.writeFileSync(path.join(out, 'results.json'), JSON.stringify({ checks, errors }, null, 2));
    console.log(`${checks.filter(c => c.pass).length}/${checks.length} checks passed; ${errors.length} page errors`);
    if (!baseline && (errors.length || checks.some(c => !c.pass))) process.exitCode = 1;
  }
})().catch(e => { console.error(e); process.exitCode = 1; });
