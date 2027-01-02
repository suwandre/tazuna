// What plays (2026-12-28) on a built desktop with the fixture bridge: the player a sound of the project opens in, played for
// real by the engine, by pointer and by key, and what it says where a file cannot be played; the speaker of the Browser tab,
// in its address bar and on the tab itself. No model and no network is needed; about 15 seconds an engine.
//   PW=playwright ENGINE=webkit [SHOTS=folder] node review/sound.cjs http://127.0.0.1:1420
const fs = require('node:fs'), path = require('node:path'), audit = require('./audit.cjs');
const url = process.argv[2], engine = process.env.ENGINE || 'chromium', shots = process.env.SHOTS;
const results = [];
const check = (name, pass, detail = '') => { results.push(!!pass); if (!pass) console.log(`FAIL ${engine}: ${name}: ${typeof detail === 'string' ? detail : JSON.stringify(detail)}`); };
const same = (name, got, want) => check(name, JSON.stringify(got) === JSON.stringify(want), `${JSON.stringify(got)}, wanted ${JSON.stringify(want)}`);

// the project's sounds, by name: one of a quarter second, one of three, one that is none, one the shell would not read
const system = `(() => { const T = window.__TAURI_INTERNALS__, inv = T.invoke.bind(T); window.__asked = [];
  const wav = (secs) => { const n = Math.round(22050 * secs), b = new DataView(new ArrayBuffer(44 + n * 2)), w = (at, s) => [...s].forEach((c, i) => b.setUint8(at + i, c.charCodeAt(0)));
    w(0, "RIFF"); b.setUint32(4, 36 + n * 2, true); w(8, "WAVEfmt "); b.setUint32(16, 16, true); b.setUint16(20, 1, true); b.setUint16(22, 1, true); b.setUint32(24, 22050, true); b.setUint32(28, 44100, true); b.setUint16(32, 2, true); b.setUint16(34, 16, true); w(36, "data"); b.setUint32(40, n * 2, true);
    for (let i = 0; i < n; i++) b.setInt16(44 + i * 2, Math.sin(i / 12) * Math.exp((-(i / 22050) * 3) / secs) * 2000, true); return b.buffer; };
  T.invoke = async (cmd, args, o) => {
    if (cmd === "sound_data") { window.__asked.push([cmd, args.path]); if (/none/.test(args.path)) return new TextEncoder().encode("no sound at all").buffer; if (/large/.test(args.path)) throw "larger than 64 MB"; return wav(/click/.test(args.path) ? 0.25 : 3); }
    if (cmd === "open_local" || (cmd === "browser" && args.msg.do === "mute")) { window.__asked.push([cmd, args.path ?? args.msg.on]); return null; }
    return inv(cmd, args, o); }; })()`;

async function open(browser, { w = 1440, h = 900, dark = false } = {}) {
  const context = await browser.newContext({ viewport: { width: w, height: h }, colorScheme: dark ? 'dark' : 'light', userAgent: 'Mozilla/5.0 (X11; Linux x86_64) Chrome/140' });
  await context.addInitScript(fs.readFileSync(path.join(__dirname, 'mock.js'), 'utf8')); await context.addInitScript(system);
  const p = await context.newPage(), errors = []; p.setDefaultTimeout(6000);
  p.on('pageerror', (e) => errors.push(String(e).split('\n')[0])); p.on('console', (m) => { if (m.type() === 'error') errors.push(m.text().slice(0, 200)); });
  await p.goto(url); await p.evaluate((t) => { localStorage.setItem('tazuna.setup', '1'); localStorage.setItem('tazuna.theme', t); }, dark ? 'dark' : 'light'); await p.reload(); await p.waitForTimeout(900);
  if (w < 1000) { await p.getByRole('button', { name: 'Conversations', exact: true }).click(); await p.waitForTimeout(300); }
  await p.locator('aside a', { hasText: 'Fix the flaky retry test' }).first().click(); await p.waitForTimeout(500);
  const t = { p, context, errors, k: p.keyboard, wait: (ms) => p.waitForTimeout(ms), box: p.locator('[data-peek-dialog]'), asked: () => p.evaluate(() => window.__asked), name: `${dark ? 'dark' : 'light'}${w < 1000 ? ' narrow' : ''}` };
  t.is = async (f, ms = 4000) => { for (const end = Date.now() + ms; Date.now() < end; await t.wait(40)) if (await f()) return true; return false; };
  t.peek = async (file) => { await p.evaluate((path) => dispatchEvent(new CustomEvent('tazuna-peek', { detail: { path } })), file); await t.box.waitFor(); };
  t.play = t.box.getByRole('button', { name: /^(Play|Pause)$/ }); t.word = () => t.play.getAttribute('aria-label'); t.slider = t.box.getByRole('slider'); t.at = async () => Number(await t.slider.getAttribute('aria-valuenow'));
  t.clean = async (what) => { await t.wait(350); const a = await p.evaluate(audit); for (const c of Object.keys(a.contrast)) if (c.startsWith('rgba(0, 0, 0, 0)')) delete a.contrast[c]; /* (the light that runs over "Working") */ check(`${t.name}: ${what}: nothing is cut or too pale`, !a.overflowX && !Object.keys(a.contrast).length && !(a.unreadable ?? []).length, { contrast: a.contrast, unreadable: a.unreadable }); if (shots) await p.screenshot({ path: path.join(shots, `${engine}-${t.name}-${what}.png`.replace(/ /g, '-')) }); };
  return t;
}

async function player(t) {
  const n = (x) => `${t.name}: ${x}`;
  await t.peek('assets/theme.wav'); check(n('a sound opens in a player'), await t.is(async () => await t.play.count() && await t.play.isEnabled()), await t.box.innerText());
  check(n('with its length and size'), /3\.0 s, 129 KB/.test(await t.box.innerText()), await t.box.innerText());
  const bars = await t.slider.evaluate((e) => [...e.children].map((c) => parseFloat(c.style.height))); check(n('its wave falls as the sound does'), bars.length === 150 && bars[2] > 90 && bars[75] < bars[2] * 0.4 && bars.at(-1) >= 3, [bars.length, bars[2], bars[75], bars.at(-1)]);
  same(n('the button has the keyboard'), await t.p.evaluate(() => document.activeElement?.getAttribute('aria-label')), 'Play'); await t.clean('player');
  await t.k.press('Space'); check(n('the space bar plays it'), await t.is(async () => (await t.word()) === 'Pause' && (await t.at()) > 0.3), [await t.word(), await t.at()]);
  await t.k.press('Space'); await t.wait(100); const a = await t.at(); await t.wait(400); same(n('and stops it where it is'), [await t.word(), await t.at()], ['Play', a]); check(n('part of it is behind'), a > 0.3 && a < 2.5, a);
  await t.play.click(); await t.wait(400); check(n('it goes on from there'), (await t.at()) > a + 0.1, [a, await t.at()]); await t.play.click();
  await t.slider.focus(); await t.k.press('Home'); same(n('Home is its start'), await t.at(), 0); await t.k.press('ArrowRight'); await t.k.press('ArrowRight'); same(n('an arrow a small step'), await t.at(), 0.3); await t.k.press('ArrowLeft'); same(n('and back'), await t.at(), 0.15);
  await t.k.press('End'); same(n('End is its end, in words'), await t.slider.getAttribute('aria-valuetext'), '3.0 s of 3.0 s'); await t.k.press('Enter'); check(n('from there it begins anew'), await t.is(async () => (await t.word()) === 'Pause' && (await t.at()) < 1), await t.at()); await t.k.press('Enter');
  const b = await t.slider.boundingBox(), y = b.y + b.height / 2; await t.p.mouse.move(b.x + b.width / 2, y); await t.p.mouse.down(); check(n('a press on the wave goes there'), Math.abs((await t.at()) - 1.5) < 0.05, await t.at()); await t.p.mouse.move(b.x + b.width * 0.9, y, { steps: 4 }); check(n('and a drag along with it'), Math.abs((await t.at()) - 2.7) < 0.05, await t.at());
  await t.p.mouse.move(b.x + b.width + 300, y); same(n('never past its end'), await t.at(), 3); await t.p.mouse.up();
  await t.k.press('Home'); await t.play.click(); await t.wait(200); await t.k.press('Escape'); await t.wait(200); same(n('Escape closes it'), await t.box.count(), 0);
  await t.peek('assets/click.wav'); await t.is(async () => await t.play.count() && await t.play.isEnabled()); check(n('a short one says its tenths'), /0\.3 s, 11 KB/.test(await t.box.innerText()), await t.box.innerText()); await t.play.click(); check(n('and is over by itself'), await t.is(async () => (await t.word()) === 'Pause', 1000) && await t.is(async () => (await t.word()) === 'Play' && (await t.at()) === 0, 3000), [await t.word(), await t.at()]); await t.k.press('Escape');
  // what cannot be played is said, with a way on
  await t.peek('assets/none.mp3'); check(n('one it cannot play'), await t.is(async () => /assets\/none\.mp3 cannot be played here: this system’s page engine cannot play this kind of file\./.test(await t.box.innerText())), await t.box.innerText()); await t.clean('not played');
  await t.box.getByRole('button', { name: 'Open it in its own app' }).click(); same(n('opens in its own app'), (await t.asked()).at(-1), ['open_local', 'assets/none.mp3']); await t.k.press('Escape');
  await t.peek('assets/large.wav'); check(n('one that is too large says so'), await t.is(async () => /cannot be played here: larger than 64 MB\./.test(await t.box.innerText())), await t.box.innerText()); await t.k.press('Escape');
}

async function speaker(t) {
  const n = (x) => `${t.name}: ${x}`, page = (o) => t.p.evaluate((o) => { const T = window.__TAURI_INTERNALS__, tid = [...window.__SENT__].reverse().find((x) => x[0] === 'start')[1].tid; T.emit('tazuna-browser', { tid, page: { url: 'http://localhost:5173/play?level=3', title: 'Blip', loading: false, failed: '', back: true, forward: false, holder: 'you', doing: '', size: 'fit', picking: false, picks: [], servers: [], lately: [], sites: [], been: [], ...o } }); }, o).then(() => t.wait(80));
  await t.p.evaluate(() => dispatchEvent(new Event('tazuna-browse'))); await t.p.locator('[data-address]').waitFor();
  const button = t.p.getByRole('button', { name: 'Sound off', exact: true }), tab = t.p.getByRole('tab', { name: /Browser/ }), sign = tab.getByRole('img', { name: 'The page plays a sound' });
  await page({ sound: '' }); same(n('no speaker on a quiet page'), await button.count(), 0);
  await page({ sound: 'on' }); same(n('one while it plays'), [await button.getAttribute('aria-pressed'), await button.getAttribute('title')], ['false', 'Turn this page’s sound off']);
  const line = await t.p.evaluate(() => { const f = document.querySelector('[data-address]').form, words = f.querySelector('span[aria-hidden]').getBoundingClientRect(), b = f.querySelector('[aria-label="Sound off"]').getBoundingClientRect(), r = f.querySelector('[aria-label=Reload]').getBoundingClientRect(); return [words.right <= b.left + 1, b.right <= r.left + 1, b.width >= 24]; }); same(n('beside the address, not over it'), line, [true, true, true]);
  await t.clean('speaker'); await button.click(); same(n('a click asks for quiet'), (await t.asked()).at(-1), ['browser', true]);
  await t.p.mouse.move(700, 890); await page({ sound: 'off' }); await t.wait(300); /* (a tooltip takes the title for as long) */ same(n('and says that it is'), [await button.getAttribute('aria-pressed'), await button.getAttribute('title')], ['true', 'Turn this page’s sound on']); await t.clean('muted'); await button.click(); same(n('a second one for sound'), (await t.asked()).at(-1), ['browser', false]);
  // out of sight the tab says it
  await page({ sound: 'on' }); same(n('the tab in front says nothing more'), await sign.count(), 0); await t.p.getByRole('tab', { name: 'Work', exact: true }).click(); await t.wait(200); same(n('out of sight the tab has the speaker'), await sign.count(), 1); const wide = () => tab.evaluate((e) => e.getBoundingClientRect().width), loud = await wide(); await t.clean('tab');
  await page({ sound: 'off' }); same(n('not once it is off'), await sign.count(), 0); same(n('it stood in the place of the globe'), await wide(), loud); await page({ sound: 'on', holder: 'login' }); same(n('a page that waits for you says that too'), [await sign.count(), await tab.getByRole('img', { name: 'The page waits for you' }).count()], [1, 1]);
}

(async () => {
  if (!url) throw new Error('usage: node review/sound.cjs URL'); if (shots) fs.mkdirSync(shots, { recursive: true });
  const browser = require('./tiles.cjs')(await require(process.env.PW || 'playwright')[engine].launch(), check);
  try {
    await Promise.all([[player, {}], [player, { w: 760, h: 640, dark: true }], [speaker, {}], [speaker, { dark: true }]].map(async ([run, how]) => {
      let t; try { t = await open(browser, how); await run(t); } catch (e) { check(`${run.name} ran to its end`, false, String(e).split('\n').slice(0, 3).join(' ')); }
      if (t) { same(`${t.name}: ${run.name}: no page errors`, t.errors, []); await t.context.close(); }
    }));
  } finally { await browser.close(); }
  console.log(`${engine}: ${results.filter(Boolean).length}/${results.length} checks passed`);
  if (results.some((r) => !r)) process.exitCode = 1;
})().catch((e) => { console.error(e); process.exitCode = 1; });
