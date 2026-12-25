// The look's rules (design review 29), measured. First every accent against every ground, from styles.css alone; then, on a
// built desktop with the fixture bridge, what the pointer and a control's state change, in both themes. No model is needed.
//   node review/looks.cjs                                                          # the colours alone
//   PW=playwright ENGINE=webkit node review/looks.cjs http://127.0.0.1:1420        # and the window
const fs = require('node:fs'), path = require('node:path');
const results = [];
const check = (name, pass, detail = '') => { results.push(!!pass); if (!pass) console.log(`FAIL ${name}: ${detail}`); };
const lum = (c) => { const f = (v) => { v /= 255; return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; }; return 0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2]); };
const ratio = (a, b) => { const x = lum(a), y = lum(b); return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05); };

function colours() {
  const css = fs.readFileSync(path.join(__dirname, '../src/styles.css'), 'utf8');
  const tokens = (re) => Object.fromEntries([...(re.exec(css)?.[1] ?? '').replace(/\/\*[\s\S]*?\*\//g, '').matchAll(/--([\w-]+):\s*([^;]+);/g)].map((m) => [m[1], m[2].trim()]));
  const light = tokens(/:root \{([\s\S]*?)\n\}/), dark = { ...light, ...tokens(/\n\.dark \{([\s\S]*?)\n\}/) }, others = tokens(/\.dark\[data-accent\] \{([^}]*)\}/);
  const rgb = (t, v) => { const ref = /^var\(--([\w-]+)\)$/.exec(v); return ref ? rgb(t, t[ref[1]]) : [1, 3, 5].map((i) => parseInt(v.slice(i, i + 2), 16)); };
  const grounds = ['canvas', 'main', 'card', 'pop', 'field', 'hover', 'selected', 'accent-soft', 'live-soft', 'desk', 'sidebar'];
  const words = ['ink', 'ink-2', 'muted', 'faint', 'accent-ink', 'live-ink', 'ok', 'bad', 'warn'];
  for (const [theme, base] of [['light', light], ['dark', dark]]) for (const accent of ['ai', 'indigo', 'jade', 'amber', 'rose', 'graphite']) {
    const own = tokens(theme === 'light' ? new RegExp(`\\n\\[data-accent=${accent}\\] \\{([^}]*)\\}`) : new RegExp(`\\n\\.dark\\[data-accent=${accent}\\][^{]*\\{([^}]*)\\}`));
    const t = { ...base, ...(theme === 'dark' && accent !== 'ai' ? others : {}), ...own };
    const least = (fg, bg, n) => { const r = ratio(rgb(t, t[fg]), rgb(t, t[bg])); check(`${theme} ${accent}: ${fg} on ${bg}`, r >= n, `${r.toFixed(2)}, ${n} wanted`); };
    for (const g of grounds) { for (const w of words) least(w, g, 4.5); least('accent', g, 3); least('live', g, 3); }
    // pressed, a moment: faint words are drawn as muted there, a result's colour may go to 4.2
    for (const w of ['ink', 'ink-2', 'muted', 'accent-ink']) least(w, 'press', 4.5);
    for (const w of ['ok', 'bad', 'warn']) least(w, 'press', 4.2);
    least('ink', 'key', 4.5); least('on-accent', 'accent', 4.5); least('on-accent', 'accent-ink', 4.5);
    for (const g of ['main', 'card', 'field', 'pop']) least('control', g, 3);
  }
}

async function look(browser, engine, theme, url) {
  const context = await browser.newContext({ viewport: { width: 1440, height: 900 }, colorScheme: theme, userAgent: 'Mozilla/5.0 (X11; Linux x86_64) Chrome/140' });
  await context.addInitScript(fs.readFileSync(path.join(__dirname, 'mock.js'), 'utf8'));
  const p = await context.newPage(), errors = []; p.setDefaultTimeout(5000); p.on('pageerror', (e) => errors.push(String(e)));
  await p.goto(url); await p.evaluate((t) => { localStorage.setItem('tazuna.setup', '1'); localStorage.setItem('tazuna.theme', t); }, theme);
  await p.reload(); await p.waitForTimeout(900);
  const wait = (ms) => p.waitForTimeout(ms), is = (name, ...a) => check(`${engine} ${theme}: ${name}`, ...a);
  const css = (l, k) => l.evaluate((e, k) => getComputedStyle(e)[k], k), fill = (l) => css(l, 'backgroundColor');
  const token = (v) => p.evaluate((v) => { const i = document.createElement('i'); i.style.color = `var(${v})`; document.body.append(i); const c = getComputedStyle(i).color; i.remove(); return c; }, v);
  const [press, hover, selected, faint] = await Promise.all(['--press', '--hover', '--selected', '--faint'].map(token));
  const over = async (l, x = 40) => { const b = await l.boundingBox(); await p.mouse.move(b.x + x, b.y + b.height / 2); await wait(220); };
  const letGo = async () => { await p.mouse.move(720, 890); await p.mouse.up(); };
  const place = p.getByTitle(/Where it runs/).locator('span.truncate');
  is('the first pill shows its whole word', await place.evaluate((e) => e.scrollWidth <= e.clientWidth), await place.innerText());
  // (by its words: the window's tooltip takes a hovered row's title away)
  const row = p.locator('aside[aria-label=Conversations] a', { hasText: 'Names for a grey cat' }).first();
  await over(row); is('a row lights up', await fill(row) === hover, await fill(row));
  await p.mouse.down(); await wait(30); is('and turns at once when pressed', await fill(row) === press, await fill(row)); await letGo();
  await row.click(); await wait(700);
  const current = p.locator('aside[aria-label=Conversations] a[aria-current]').first(); await over(current);
  // (its edge is a short bar of the accent, inside it)
  const bar = await current.evaluate((e) => { const s = getComputedStyle(e, '::before'), i = document.createElement('i'); i.style.color = 'var(--accent)'; document.body.append(i); const accent = getComputedStyle(i).color; i.remove(); return [s.content !== 'none' && s.position === 'absolute', parseFloat(s.width), parseFloat(s.height) <= Math.min(20, e.offsetHeight - 10), s.backgroundColor === accent]; });
  is('the chosen row keeps its fill and its bar under the pointer', await fill(current) === selected && JSON.stringify(bar) === '[true,2.5,true,true]', `${await fill(current)}, ${JSON.stringify(bar)}`);
  // as drawn: the sheet's shadow lies under the sidebar's rows, not over their ends (review 55: the chosen row went dark there)
  await letGo(); await wait(250);
  const drawn = (await current.screenshot()).toString('base64'), ends = await p.evaluate(async (png) => {
    const i = new Image(); i.src = `data:image/png;base64,${png}`; await i.decode();
    const c = document.createElement('canvas'); c.width = i.width; c.height = i.height; const g = c.getContext('2d'); g.drawImage(i, 0, 0);
    return [i.width / 2, i.width - 10].map((x) => [...g.getImageData(x, 4, 1, 1).data].slice(0, 3));
  }, drawn);
  is("the chosen row's fill is one colour to its end", ends[0].every((v, i) => Math.abs(v - ends[1][i]) <= 1), JSON.stringify(ends));
  await p.keyboard.press('Control+n'); await wait(500); await p.getByTitle('Model and effort').click(); await wait(400);
  const picker = p.locator('[role=dialog][aria-label="Model and effort"]'), chosen = picker.locator('.bg-selected:not(.border)').first(), other = picker.locator('div.group', { hasText: 'Sonnet 5.5' }).first();
  is("the picker's rows are inset and round", (await chosen.boundingBox()).x - (await picker.boundingBox()).x >= 5 && await css(chosen, 'borderTopLeftRadius') === '7px', await css(chosen, 'borderTopLeftRadius'));
  await over(other, 60); await p.mouse.down(); await wait(40); is("a picker's row turns when pressed", await fill(other) === press, await fill(other)); await letGo();
  await over(other, 60); await over(other.locator('button').nth(1), 12); await p.mouse.down(); await wait(150); is('but not for its pin', await fill(other) === hover, await fill(other)); await letGo();
  await p.keyboard.press('Escape'); await p.keyboard.press('Escape');
  await p.keyboard.press('Control+,'); await wait(500); await p.locator('nav[aria-label=Settings]').getByText('Providers', { exact: true }).click(); await wait(400);
  for (const accent of ['ai', 'indigo', 'jade', 'amber', 'rose', 'graphite']) {
    await p.evaluate((a) => { document.documentElement.dataset.accent = a; }, accent); await wait(220);
    const s = await p.evaluate(() => Object.fromEntries(['true', 'false'].map((on) => { const e = document.querySelector(`[role=switch][aria-checked=${on}]`), k = e.firstElementChild, c = (x) => getComputedStyle(x).backgroundColor.match(/[\d.]+/g).slice(0, 3).map(Number);
      return [on, { track: c(e), knob: c(k), width: k.getBoundingClientRect().width }]; })));
    is(`${accent}: a switch reads on and off, by shape too`, ratio(s.true.track, s.true.knob) >= 3 && ratio(s.false.track, s.false.knob) >= 3 && s.false.width < s.true.width - 2, JSON.stringify(s));
  }
  const save = p.locator('[role=dialog] button:disabled', { hasText: /^Save$/ }).first(); await save.scrollIntoViewIfNeeded(); const before = await fill(save); await save.hover({ force: true }); await wait(200);
  is('a button that is off can be read and does not light up', await css(save, 'color') === faint && await css(save, 'opacity') === '1' && await fill(save) === before, `${await css(save, 'color')} at ${await css(save, 'opacity')}`);
  is('no page errors', !errors.length, errors[0]);
  await context.close();
}

(async () => {
  colours();
  const url = process.argv[2];
  if (url) {
    const engine = process.env.ENGINE || 'chromium', browser = require('./tiles.cjs')(await require(process.env.PW || 'playwright')[engine].launch(), check);
    try { await Promise.all(['light', 'dark'].map((theme) => look(browser, engine, theme, url))); } finally { await browser.close(); }
  }
  console.log(`${results.filter(Boolean).length}/${results.length} checks passed`);
  if (results.some((r) => !r)) process.exitCode = 1;
})().catch((e) => { console.error(e); process.exitCode = 1; });
