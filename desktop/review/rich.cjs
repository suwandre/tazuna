// Pictures, sounds, diagrams and tables in answers (2026-12-24) on a built desktop with the fixture bridge: each picture stands where
// it is named, at its size, and steps in the viewer; nothing comes from the web without a click; diagrams are drawn in the
// window's colours or say why not; a table sorts, copies and charts what it holds. No model and no network is needed, the
// machine's clipboard is not touched; about 20 seconds an engine.
//   PW=playwright ENGINE=webkit node review/rich.cjs http://127.0.0.1:1420
const fs = require('node:fs'), path = require('node:path');
const url = process.argv[2], engine = process.env.ENGINE || 'chromium', only = process.env.ONLY ? process.env.ONLY.split(',') : null;
const results = [];
const check = (name, pass, detail = '') => { results.push(!!pass); if (!pass) console.log(`FAIL ${engine}: ${name}: ${typeof detail === 'string' ? detail : JSON.stringify(detail)}`); };
const same = (name, got, want) => check(name, JSON.stringify(got) === JSON.stringify(want), `${JSON.stringify(got)}, wanted ${JSON.stringify(want)}`);
const near = (name, got, want, by = 1) => check(name, typeof got === 'number' && Math.abs(got - want) <= by, `${got}, wanted ${want}`);
const ask = (text) => ({ kind: 'prompt', text }), say = (text, live = false) => ({ kind: 'text', text, live });
const done = { kind: 'done', ok: true, secs: 41, turns: 3, cost: 0.042, usage: { input: 2100, cache_write: 0, cache_read: 12900, output: 1400 }, stopped: false };

// the pictures there are, by path: their size is in their name; the web's, and how it answers
const system = `(() => { const T = window.__TAURI_INTERNALS__, inv = T.invoke.bind(T); window.__asked = []; window.__web = []; window.__clip = [];
  Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText: async (t) => { window.__clip.push(t); } } });
  const pic = (w, h) => "data:image/svg+xml," + encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" width="' + w + '" height="' + h + '"><rect width="100%" height="100%" fill="#5b8"/></svg>');
  window.__heard = []; const wav = (secs) => { const n = Math.round(8000 * secs), b = new DataView(new ArrayBuffer(44 + n * 2)), w = (at, s) => [...s].forEach((c, i) => b.setUint8(at + i, c.charCodeAt(0)));
    w(0, "RIFF"); b.setUint32(4, 36 + n * 2, true); w(8, "WAVEfmt "); b.setUint32(16, 16, true); b.setUint16(20, 1, true); b.setUint16(22, 1, true); b.setUint32(24, 8000, true); b.setUint32(28, 16000, true); b.setUint16(32, 2, true); b.setUint16(34, 16, true); w(36, "data"); b.setUint32(40, n * 2, true);
    for (let i = 0; i < n; i++) b.setInt16(44 + i * 2, Math.sin(i / 5) * Math.exp((-(i / 8000) * 3) / secs) * 2000, true); return b.buffer; };
  T.invoke = async (cmd, args, o) => {
    if (cmd === "image_data") { window.__asked.push(args.path); const m = /(\\d+)x(\\d+)[^/]*\\.\\w+$/.exec(args.path); if (/broken/.test(args.path)) return "data:image/png;base64,AAAA"; if (/huge/.test(args.path)) throw "larger than 8 MB"; const v = /drawn-(\\d+)-(\\d+)\\.svg$/.exec(args.path); if (v) return "data:image/svg+xml;base64," + btoa('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ' + v[1] + " " + v[2] + '"><rect width="100%" height="100%" fill="#5b8"/></svg>'); if (!m) throw "No such file or directory (os error 2)"; return pic(m[1], m[2]); }
    if (cmd === "sound_data") { window.__heard.push(args.path); window.__cwd = args.cwd; if (/gone|%20/.test(args.path)) throw "No such file or directory (os error 2)"; if (/huge/.test(args.path)) throw "larger than 64 MB"; if (/none/.test(args.path)) return new TextEncoder().encode("no sound at all").buffer; return wav(/jump/.test(args.path) ? 0.25 : 3); }
    if (cmd === "web_image") { window.__web.push(args.url); await new Promise((r) => setTimeout(r, 60)); if (/fails/.test(args.url) && window.__web.filter((u) => u === args.url).length < 2) throw "the site could not be reached"; return pic(800, 500); }
    return inv(cmd, args, o); }; })()`;

async function open(browser, { w = 1440, h = 900, dark = false, still = false, lateStyles = 0 } = {}) {
  const context = await browser.newContext({ viewport: { width: w, height: h }, colorScheme: dark ? 'dark' : 'light', reducedMotion: still ? 'reduce' : 'no-preference', userAgent: 'Mozilla/5.0 (X11; Linux x86_64) Chrome/140' });
  await context.addInitScript(fs.readFileSync(path.join(__dirname, 'mock.js'), 'utf8')); await context.addInitScript(system);
  const p = await context.newPage(), errors = [], net = []; p.setDefaultTimeout(6000);
  p.on('pageerror', (e) => errors.push(String(e).split('\n')[0])); p.on('console', (m) => { if (m.type() === 'error') errors.push(m.text().slice(0, 200)); }); p.on('request', (r) => { if (!r.url().startsWith(url) && !/^(data|blob):/.test(r.url())) net.push(r.url()); });
  if (lateStyles) await p.route('**/*.css', async (r) => { await new Promise((ok) => setTimeout(ok, lateStyles)); await r.continue(); });
  await p.goto(url); await p.evaluate(() => localStorage.setItem('tazuna.setup', '1')); await p.reload(); await p.waitForTimeout(900);
  if (w < 1000) { await p.getByRole('button', { name: 'Conversations', exact: true }).click(); await p.waitForTimeout(300); }
  await p.locator('aside a', { hasText: 'Fix the flaky retry test' }).first().click(); await p.waitForTimeout(400);
  await p.evaluate(() => {
    const T = window.__TAURI_INTERNALS__, tid = [...window.__SENT__].reverse().find((x) => x[0] === 'start')[1].tid, real = T.view.bind(T); T.view = () => {};
    window.__put = (blocks, activity = 'Ready') => real(tid, { type: 'view', from: 0, model: 'claude-opus-5-5', effort: 'high', cwd: '/Users/x/api-gateway', profile: 'repo', session_id: 'p1', mode: 'auto', cost: 0.05,
      usage: { input: 2600, cache_write: 0, cache_read: 15100, output: 1700 }, turns: 6, context: 68000, context_window: 200000, changes: [], edit_points: [], calls: [], limits: [36, 79], limits_reset: Math.floor(Date.now() / 1000) + 8000, balance: 12.4, activity, blocks });
    window.__drawn = () => new Promise((r) => requestAnimationFrame(() => setTimeout(r, 0)));
  });
  const wait = (ms) => p.waitForTimeout(ms), a = p.locator('[data-find-root] .prose-answer');
  return { p, context, wait, errors, net, a, k: p.keyboard, put: (blocks, activity) => p.evaluate(([b, a]) => window.__put(b, a), [blocks, activity]),
    show: async (text, ms = 350) => { await p.evaluate((b) => window.__put(b), [ask('Show me'), say(text), done]); await wait(ms); }, clip: () => p.evaluate(() => window.__clip.at(-1)), top: () => p.evaluate(() => { document.querySelector('[data-find-root]').scrollTop = 0; }) };
}
const sideways = (t) => t.p.evaluate(() => { return [window.__wide(document.querySelector('[data-find-root]')), document.documentElement.scrollWidth - innerWidth]; });

const KINDS = { flowchart: 'flowchart LR\n  A[Your message] --> B{Which model?}\n  B -->|Claude| C[claude]\n  B -->|Any other| D[own loop]', sequence: 'sequenceDiagram\n  M->>T: Run git push\n  T->>Y: Allow this?\n  Note over T,Y: it waits', state: 'stateDiagram-v2\n  [*] --> Idle\n  Idle --> Working: send',
  class: 'classDiagram\n  class Session {\n    +id: String\n  }\n  Session --> Live', er: 'erDiagram\n  USER ||--o{ SESSION : opens\n  USER {\n    string id PK\n  }', gantt: 'gantt\n  dateFormat YYYY-MM-DD\n  section Build\n  Pictures :a1, 2026-12-24, 2d\n  Diagrams :after a1, 1d' };
const fence = (t) => `\`\`\`mermaid\n${t}\n\`\`\``;
const TABLE = '| Terminal | Memory (MiB) | Change | Wakeups/s |\n|---|--:|--:|--:|\n| **tazuna** | 14.43 | -56% | 57.12 |\n| `pi` | 151.55 | +3% | 0.13 |\n| Dirge, "new" | 34.00 | n/a | 2,150.93 |';

const parts = {
  async pictures(t) {
    await t.show('The page:\n\n![The list](out/1200x800.png)\n\nBefore and after:\n\n![Before](/Users/x/Desktop/Screenshot 2026-12-24 at 10.00 900x600.png)\n![After](out/900x600.png)\n\nSmall: ![An icon](out/64x48.png)\n\nThe phone: ![Tall](out/390x1600.png)\n\nWide: ![Wide](out/2000x200.png)\n\nThe file is `out/320x200.png`, and `out/900x600.png` is above.\n\n- in a list: ![Listed](out/300x200.png)\n- after\n\n| Before | After |\n|---|---|\n| ![old](out/700x500.png) | ![new](out/701x500.png) |');
    const b = await t.p.evaluate(() => Object.fromEntries([...document.querySelectorAll('.prose-answer .tz-pic')].map((f) => { const i = f.querySelector('img').getBoundingClientRect(), c = f.querySelector('figcaption')?.getBoundingClientRect(); return [f.dataset.name, [Math.round(i.width), Math.round(i.height), Math.round(i.top), c ? Math.round(c.top - i.bottom) : null]]; })));
    const col = await t.a.last().evaluate((e) => e.clientWidth), size = (n) => b[n].slice(0, 2);
    same('a large one is at most 400 px high', size('The list'), [600, 400]); same('a tall one too, in its shape', size('Tall'), [98, 400]); same('a small one is not enlarged', size('An icon'), [64, 48]);
    near('a wide one is as wide as the column', b.Wide[0], col, 2); near('and keeps its shape', b.Wide[1], col / 10, 1);
    check('two in a row stand side by side, alike', b.Before[2] === b.After[2] && b.Before[0] === b.After[0] && b.Before[0] < col / 2, [b.Before, b.After]); check('their words are under them', Object.entries(b).every(([n, v]) => ['old', 'new'].includes(n) ? v[3] == null : v[3] >= 4 && v[3] <= 12), b);
    check('in a table the two are beside each other', b.old[2] === b.new[2] && b.old[1] <= 221, [b.old, b.new]);
    same('what is only named is under the answer, once', await t.p.evaluate(() => [...document.querySelectorAll('[data-msg] > :not(.prose-answer) [data-pic]')].map((e) => e.dataset.pic)), ['out/320x200.png']);
    same('nothing goes sideways', await sideways(t), [0, 0]); same('nothing came from the web', t.net, []);
    // (review 55: a drawing with a viewBox and no size was 0 by 0 px)
    await t.show('The chart:\n\n![Latency](out/drawn-500-300.svg)\n\nAnd the mark:\n\n![Mark](out/drawn-24-24.svg)');
    same('a drawing that names no size stands at its own units, an icon large enough to see', await t.p.evaluate(() => [...document.querySelectorAll('.prose-answer .tz-pic img')].map((i) => { const r = i.getBoundingClientRect(); return [Math.round(r.width), Math.round(r.height)]; })), [[500, 300], [240, 240]]);
    await t.show('Gone: ![An old chart](out/gone.png)\n\n![Not one](out/broken.png)\n\n![](out/huge.png)\n\n![Far](//server/share/1x300x200.png) ![](file:////server/share/2x300x200.png) ![](%5C%5Cserver/3x300x200.png), `//server/share/4x300x200.png`');
    const says = (await t.a.last().innerText()).replace(/\n+/g, ' | '); check('one that is gone, broken or too large says so', /An old chart \| out\/gone\.png \| There is no file there \| Not one \| out\/broken\.png \| Not a picture \| out\/huge\.png \| Larger than 8 MB \| Open/.test(says), says);
    same("another computer's is never asked for", await t.p.evaluate(() => window.__asked.filter((p) => /server/.test(p))), []); check('and says why', /Not on this computer, so it is not loaded/.test(says), says);
  },
  // sounds stand in the answer as pictures do, on a card, and play there for real; nothing by itself, nothing twice
  async sounds(t) {
    const rows = () => t.p.evaluate(() => [...document.querySelectorAll('[data-find-root] .tz-sounds')].map((c) => [...c.querySelectorAll('[data-sound]')].map((e) => e.innerText.replace(/\s*\n\s*/g, ' | ')))), heard = () => t.p.evaluate(() => window.__heard);
    const ready = async (n) => { for (let i = 0; i < 60 && (await t.p.locator('[data-find-root] [data-sound] button[aria-label=Play]:enabled').count()) < n; i++) await t.wait(50); };
    await t.show('A slow theme for harp and flute:\n\n![Forest theme](out/forest.wav)\n\nAnd for the game:\n\n![Jump](assets/jump.wav)\n![Coin](assets/coin%20a.wav)\n\nIt is in [forest.wav](out/forest.wav) too, and `out/named.wav` and `out/forest.wav` and `out/gone.wav`.'); await ready(4);
    same('each where it is named, two in a row on one card, one only named under the answer, once', await rows(), [['Forest theme | forest.wav | 0.0 s / 3.0 s'], ['Jump | jump.wav | 0.0 s / 0.3 s', 'Coin | coin%20a.wav | 0.0 s / 3.0 s'], ['named.wav | 0.0 s / 3.0 s']]);
    same('a link in a sentence stays one', await t.a.first().locator('button.file-link').allInnerTexts(), ['forest.wav']);
    check('a name with a space in it is found', (await heard()).includes('assets/coin a.wav'), await heard()); same('from the folder of the conversation', await t.p.evaluate(() => window.__cwd), '/Users/x/api-gateway'); same('nothing goes sideways', await sideways(t), [0, 0]);
    const row = (file) => t.p.locator(`[data-find-root] [data-sound="${file}"]`), key = (file) => row(file).getByRole('button', { name: /^(Play|Pause)$/ }), at = async (file) => Number(await row(file).getByRole('slider').getAttribute('aria-valuenow')), on = async (file) => (await key(file).getAttribute('aria-label')) === 'Pause';
    same('nothing plays by itself', await t.p.locator('[data-find-root] button[aria-label=Pause]').count(), 0);
    const plays = async (file) => { for (let i = 0; i < 60; i++) { if ((await on(file)) && (await at(file)) > 0.2) return true; await t.wait(40); } return false; };
    await key('out/forest.wav').click(); check('a click plays it, there', await plays('out/forest.wav'), await at('out/forest.wav')); await key('out/named.wav').click(); check('another one stops it', await plays('out/named.wav') && !(await on('out/forest.wav')), await at('out/forest.wav'));
    // a reply that goes on, or the next one, leaves a sound that plays alone
    await row('out/named.wav').getByRole('button', { name: 'Play it round and round' }).click(); same('round and round', await row('out/named.wav').getByRole('button', { name: 'Play it round and round' }).getAttribute('aria-pressed'), 'true'); await t.wait(3200); check('past its end it goes on', await on('out/named.wav'), await at('out/named.wav')); await key('out/named.wav').click();
    const tall = await row('assets/jump.wav').boundingBox(); near('a row is one line high', tall.height, 62, 6);
    await row('out/forest.wav').getByRole('button', { name: 'forest.wav', exact: true }).click(); await t.wait(250); const box = t.p.locator('[data-peek-dialog]'); check('its name opens the file by itself', /out\/forest\.wav/.test(await box.innerText()), await box.count()); await t.k.press('Escape'); await t.wait(200);
    await t.show('Gone: ![Old theme](out/gone.wav)\n\n![](out/none.mp3)\n\n![](out/huge.wav)\n\n![Far](//server/share/a.wav)\n\n![On the web](https://example.com/a.mp3)'); await t.wait(400);
    const says = (await t.a.last().innerText()).replace(/\n+/g, ' | ');
    check('one that is gone, none, too large or elsewhere says so', /Old theme \| gone\.wav \| It cannot be played: there is no file there\..*none\.mp3 \| It cannot be played: this system’s page engine cannot play this kind of file\. \| huge\.wav \| It cannot be played: larger than 64 MB\. \| Far \| a\.wav \| It cannot be played: not on this computer, so it is not loaded\./.test(says), says);
    same("another computer's is never asked for", (await heard()).filter((p) => /server/.test(p)), []); same('one on the web is a link', [await t.a.last().locator('a[href="https://example.com/a.mp3"]').innerText(), t.net], ['On the web', []]);
    await t.show('| Sound | |\n|---|---|\n| Jump | ![Jump](assets/jump.wav) |\n| Coin | ![Coin](assets/coin.wav) |\n\n- [jump.wav](assets/jump.wav)\n- [coin.wav](assets/coin.wav)'); await ready(4);
    same('in a table the player alone, a list of them one card', await t.p.evaluate(() => [document.querySelectorAll('.prose-answer td [data-sound] [role=slider]').length, document.querySelectorAll('.prose-answer ul').length, document.querySelectorAll('.tz-sounds > [data-sound]').length]), [2, 0, 2]); same('and nothing goes sideways', await sideways(t), [0, 0]);
    // written word by word: a player once its mark is whole, the same one while the next words come
    await t.put([ask('q'), say('![One](out/a.wav)\n\nA', true)], 'Writing'); await ready(1); await key('out/a.wav').click(); await plays('out/a.wav'); await t.put([ask('q'), say('![One](out/a.wav)\n![Two](out/b.wav)\n\nAnd more of it.', true)], 'Writing'); await t.wait(300); check('one that plays goes on as more is written', await on('out/a.wav'), await rows()); await key('out/a.wav').click();
    // copied, it is its name; far up, it is not read
    await t.put(Array.from({ length: 12 }, (_, i) => [ask(`Question ${i}`), say(`${'A line to read. '.repeat(60)}\n\n![Sound ${i}](far/${i}.wav)\n\n${'More of it here. '.repeat(120)}`), done]).flat()); await t.wait(500); const n = (await heard()).filter((p) => /^far/.test(p)).length; check('sounds far up are not read', n >= 1 && n <= 6, n);
  },
  // a page the agent read: its pictures are their words, whatever it names; the agent's answer beside it shows its own
  async steps(t) {
    await t.put([ask('What does the page say?'), { kind: 'tool', id: 's1', name: 'WebFetch', input: { url: 'https://example.com/docs', prompt: 'the setup' }, result: '## Setup\n\nThe page shows ![its logo](/img/9x300x200.png) and\n\n![a chart](https://example.com/chart.png)\n\nEnd of the page.', error: false, secs: 1.2, running: false }, say('It says:\n\n![Mine](out/300x200.png)'), done]); await t.wait(300);
    for (let i = 0; i < 4 && !(await t.p.getByText('End of the page.').count()); i++) { const shut = t.p.locator('[data-find-root] [data-msg] button[aria-expanded=false]').first(); if (await shut.count()) await shut.click(); await t.wait(250); }
    const page = t.p.locator('[data-find-root] .prose-answer', { hasText: 'End of the page.' }).first(); same('a step shows its page', await page.count(), 1);
    same("with the pictures' words alone", [await page.locator('.tz-pic').count(), /its logo/.test(await page.innerText()), /a chart/.test(await page.innerText())], [0, true, true]); same('nothing of it is asked for', await t.p.evaluate(() => [window.__asked, window.__web]), [['out/300x200.png'], []]);
  },
  // a long conversation loads those near what is read
  async near(t) {
    const far = Array.from({ length: 12 }, (_, i) => [ask(`Question ${i}`), say(`${'A line to read. '.repeat(60)}\n\n![Picture ${i}](out/${i}-600x400.png)\n\n${'More of it here. '.repeat(120)}`), done]).flat();
    await t.put(far); await t.wait(500); const n = await t.p.evaluate(() => window.__asked.length); check('pictures far up are not read', n >= 1 && n <= 6, n);
    await t.p.evaluate(() => { document.querySelector('[data-find-root]').scrollTop = 0; }); await t.wait(400); check('until they come near', await t.p.evaluate(() => window.__asked.includes('out/0-600x400.png')), await t.p.evaluate(() => window.__asked));
    // read further up, a picture loading above does not move the line
    await t.put([]); await t.wait(100); await t.put(far); await t.wait(400);
    const worst = await t.p.evaluate(async () => { const c = document.querySelector('[data-find-root]'); let worst = 0; for (let i = 0; i < 25; i++) { c.scrollTop -= 220; await new Promise((r) => requestAnimationFrame(r)); const e = [...c.querySelectorAll('[data-msg] > .prose-answer > p')].find((x) => x.getBoundingClientRect().top > 120), y = e.getBoundingClientRect().top; await new Promise((r) => setTimeout(r, 40)); worst = Math.max(worst, Math.abs(e.getBoundingClientRect().top - y)); } return worst; });
    near('and what is read stays while they load', worst, 0, 1.5);
  },
  async viewer(t) {
    await t.show('![One](out/1200x800.png)\n\nText.\n\n![Two](out/390x1600.png)\n![Three](out/64x48.png)\n\nAnd `out/320x200.png`.'); await t.top();
    const d = t.p.getByRole('dialog'), head = async () => (await d.innerText()).split('\n').slice(0, 3).join(' '), two = t.a.last().getByRole('button', { name: 'Two: show it larger' });
    await two.click(); await t.wait(250); check('a click opens it among the others', /^Two 390 × 1600 2 of 4/.test(await head()), await head()); check('its path is under it', (await d.innerText()).includes('out/390x1600.png'));
    const box = JSON.stringify(await d.boundingBox()); await t.k.press('ArrowRight'); await t.wait(250); check('the arrows step', /^Three 64 × 48 3 of 4/.test(await head()), await head()); same('and the viewer keeps its size', JSON.stringify(await d.boundingBox()), box);
    near('a small one is not enlarged there', (await d.locator('img:not([aria-hidden])').boundingBox()).width, 64);
    await t.k.press('ArrowRight'); await t.wait(200); check('one under the answer is among them', /320x200/.test(await head()), await head()); await d.getByRole('button', { name: /^Next/ }).click(); await t.wait(250); check('past the last comes the first', /^One/.test(await head()), await head());
    await t.k.press('Escape'); await t.wait(250); same('Esc shuts it', await d.count(), 0); same('and the keyboard is back on the picture', await t.p.evaluate(() => document.activeElement.getAttribute('aria-label')), 'Two: show it larger');
    await t.k.press('Enter'); await t.wait(250); same('the keyboard opens it too', await d.count(), 1); await t.p.mouse.click(8, 450); await t.wait(250); same('a click beside it shuts it', await d.count(), 0);
    await t.show('Only ![this](out/320x200.png)'); await t.a.last().locator('.tz-shot').click(); await t.wait(250); check('one alone has no arrows', !/ of /.test(await head()) && !(await d.getByRole('button', { name: /^Next/ }).count()), await head()); await t.k.press('Escape');
  },
  // nothing from the web without a click
  async web(t) {
    const at = 'https://example.com/issues/214/sketch.png'; await t.show(`The sketch: ![Sketch of the page](${at})\n\n![](https://example.com/fails.png)\n\nInside ![a sentence](https://example.com/in.png) too.`);
    const text = await t.a.last().innerText(), load = t.a.last().getByRole('button', { name: 'Load picture' });
    check('its words and its whole address are there', text.includes('Sketch of the page') && text.includes(at), text); same('nothing is asked for', [await t.p.evaluate(() => window.__web), t.net], [[], []]);
    await load.first().focus(); await t.k.press('Enter'); await t.wait(500); same('a click loads that one', await t.p.evaluate(() => window.__web), [at]); same('it takes its place, the keyboard on it', await t.p.evaluate(() => document.activeElement.getAttribute('aria-label')), 'Sketch of the page: show it larger');
    await load.first().click(); await t.wait(400); const says = await t.a.last().innerText(); check('one that fails says why, with another try', says.includes('The site could not be reached.') && says.includes('Try again'), says);
    await t.a.last().getByRole('button', { name: 'Try again' }).click(); await t.wait(500); same('and the second try loads it', await t.a.last().locator('.tz-shot').count(), 2);
    await t.put([]); await t.wait(100); await t.show(`Again: ![Sketch of the page](${at})`); same('one loaded is not asked for twice', [await t.a.last().locator('.tz-shot').count(), await t.p.evaluate((at) => window.__web.filter((u) => u === at).length, at)], [1, 1]); same('the page itself asked for nothing', t.net, []);
  },
  async diagrams(t) {
    const loaded = () => t.p.evaluate(() => performance.getEntriesByType('resource').some((r) => /mermaid-/.test(r.name)));
    same('Mermaid is not read before there is a diagram', await loaded(), false);
    await t.show(Object.values(KINDS).map(fence).join('\n\n'), 1200); same('and is with the first', await loaded(), true);
    const all = await t.p.evaluate(() => [...document.querySelectorAll('.tz-draw img')].map((i) => { const css = decodeURIComponent(i.src); return { drawn: i.complete && i.naturalWidth > 40, own: /color\(from|foreignObject|<script|https?:\/\/(?!www\.w3\.org)/.exec(css)?.[0] ?? null, small: i.getBoundingClientRect().width / i.naturalWidth }; }));
    same('all six kinds are drawn', all.map((x) => x.drawn), Object.keys(KINDS).map(() => true)); same('in colours every system reads, with nothing in them that loads or runs', all.map((x) => x.own), all.map(() => null)); check('none smaller than three quarters', all.every((x) => x.small >= 0.74 && x.small <= 1.01), all.map((x) => x.small)); same('nothing goes sideways', await sideways(t), [0, 0]);
    // another theme: drawn again in its colours, never gone in between
    const was = await t.p.evaluate(() => document.querySelector('.tz-draw img').src); const gone = await t.p.evaluate(async () => { document.documentElement.classList.add('dark'); let gone = 0; for (let i = 0; i < 40; i++) { await new Promise((r) => requestAnimationFrame(r)); if (document.querySelectorAll('.tz-draw img').length < 6) gone++; } await new Promise((r) => setTimeout(r, 500)); return gone; });
    check('the dark theme draws them anew', was !== await t.p.evaluate(() => document.querySelector('.tz-draw img').src)); same('with none gone meanwhile', gone, 0); await t.p.evaluate(() => document.documentElement.classList.remove('dark'));
    await t.show(`${fence(KINDS.flowchart)}\n\n${fence('flowchart LR\n  A[Start --> B[Build]\n  B --> C')}\n\n${fence('pie title Time\n  "npm ci" : 94')}`, 900); const one = t.a.last().locator('.code-block').first(), radio = (n) => one.getByRole('radio', { name: n });
    const says = await t.a.last().innerText(); check('a mistake names its line, over the source', says.includes('This diagram has a mistake on line 2, so here is its source.') && says.includes('A[Start --> B[Build]'), says); check('a kind that is not drawn says so', says.includes("tazuna doesn't draw this kind of diagram") && says.includes('"npm ci" : 94'), says);
    await t.top(); await radio('Source').click(); await t.wait(350); same('its source', (await one.locator('pre').innerText()).trim(), KINDS.flowchart); await one.getByRole('button', { name: /Copy source/ }).click(); await t.wait(80); same('to copy', await t.clip(), KINDS.flowchart);
    await t.k.press('Tab'); await radio('Diagram').click(); await t.wait(350); same('and back', await one.locator('.tz-draw img').count(), 1); await one.getByRole('button', { name: 'Diagram: show it larger' }).click(); await t.wait(300); const big = await t.p.getByRole('dialog').locator('img').boundingBox(), here = await one.locator('img').boundingBox(); check('a click shows it larger', big.width > here.width * 1.1, [big.width, here.width]); await t.k.press('Escape'); await t.wait(250); same('the keyboard back on it', await t.p.evaluate(() => document.activeElement.getAttribute('aria-label')), 'Diagram: show it larger');
    // as large as models write them (bench/drawings): a sequence between seven is in sight whole, a small one keeps its room, a schema's line ends stay clear of its words
    const seven = 'sequenceDiagram\n    actor C as Customer\n    participant A as api / orders\n    participant S as stock\n    participant Q as jobs queue\n    participant W as worker\n    participant P as payment provider\n    participant M as mail\n    C->>A: POST /orders\n    A->>S: reserve(items)\n    A-->>C: 202, state "reserved", and the charge follows later\n    W->>P: charge (up to 3 tries)\n    Note over W: state "failed", release stock\n    W->>M: send "declined"';
    const schema = 'erDiagram\n  customers ||--o{ addresses : has\n  customers |o--o| carts : fills\n  addresses |o--o{ orders : "used by"\n  orders }|--|{ products : lists\n  customers {\n    INTEGER id PK\n    TEXT email UK\n  }\n  orders {\n    INTEGER id PK\n  }';
    await t.show([seven, KINDS.sequence, schema].map(fence).join('\n\n'), 1200);
    const big3 = await t.p.evaluate(() => [...document.querySelectorAll('.tz-draw')].map((e) => { const i = e.querySelector('img'), h = document.createElement('div'); h.style.cssText = 'position:fixed;left:0;top:0'; h.innerHTML = decodeURIComponent(i.src.slice(i.src.indexOf(',') + 1)); document.body.append(h);
      const boxes = (q) => [...h.querySelectorAll(q)].map((x) => x.getBoundingClientRect()), words = boxes('g.edgeLabel'), ends = boxes('g.marker'); h.remove();
      return { over: e.scrollWidth - e.clientWidth, w: i.naturalWidth, ends: ends.length, hidden: ends.filter((m) => words.some((l) => l.width && m.left < l.right && m.right > l.left && m.top < l.bottom - 1 && m.bottom > l.top + 1)).length }; }));
    check('a sequence between seven is in sight whole', big3[0].over <= 0, big3[0]); check('one between three keeps its room', big3[1].w > 480, big3[1]); same("a schema's line ends are clear of its words", [big3[2].ends, big3[2].hidden], [8, 0]); check('and it is in sight whole', big3[2].over <= 0, big3[2]);
    // what a diagram's text asks for from the web is never fetched
    await t.show(fence('flowchart LR\n  A@{ img: "https://example.com/spy.png", label: "x" } --> B["<img src=\'https://example.com/spy2.png\'>"]\n  click B "https://example.com/spy3"'), 900); same('a diagram fetches nothing', t.net, []);
  },
  // while it is written: the source, then the drawing in its place; a picture and a table once they are whole
  async live(t) {
    const text = `Here it is:\n\n${fence(KINDS.flowchart)}\n\nAnd the page ![The list](out/600x400.png)\n\n${TABLE}\n\nDone.`;
    const o = await t.p.evaluate(async (text) => { let s = '', raw = [], tools = 0, early = 0; for (const part of text.match(/\s*\S{1,6}|\s+/g)) { s += part; window.__put([{ kind: 'prompt', text: 'q' }, { kind: 'text', text: s, live: true }], 'Writing'); await window.__drawn(); const e = document.querySelector('[data-find-root] .prose-answer'); if (!e || !/^He/.test(e.textContent)) continue; // (on a busy computer the page of before stands a moment longer)
      const c = e.cloneNode(true); c.querySelectorAll('pre, .code-head').forEach((x) => x.remove()); if (/[![\]()]\w|https|\.png|\|/.test(c.textContent.replace(/\(MiB\)/g, ''))) raw.push(c.textContent.slice(-60)); if (e.querySelector('.tz-draw') && !s.includes('own loop]\n```')) early++; if (e.querySelector('.tz-table-tools') && !s.includes('2,150.93 |\n\n')) tools++; } await new Promise((r) => setTimeout(r, 700)); return { raw: raw.slice(0, 3), early, tools, drawn: document.querySelectorAll('.tz-draw img').length, pics: document.querySelectorAll('.tz-shot').length, table: document.querySelectorAll('.tz-table-tools').length }; }, text);
    same('as it is written', o, { raw: [], early: 0, tools: 0, drawn: 1, pics: 1, table: 1 });
    // a picture that came stays the same element while the next words come
    await t.put([ask('q'), say('![One](out/500x300.png)', true)], 'Writing'); await t.wait(300); same('kept as more comes', await t.p.evaluate(async () => { const i = document.querySelector('.tz-shot img'); for (const s of ['\n![Two](out/501x300.png)', '\n![Two](out/501x300.png)\n\nWords', '\n![Two](out/501x300.png)\n\nWords and more']) { window.__put([{ kind: 'prompt', text: 'q' }, { kind: 'text', text: `![One](out/500x300.png)${s}`, live: true }], 'Writing'); await window.__drawn(); } return i.isConnected; }), true);
  },
  async tables(t) {
    await t.show(`${'Words before it. '.repeat(120)}\n\n${TABLE}\n\n${'Words after it. '.repeat(400)}`); const box = t.a.last().locator('.tz-table'), first = () => box.locator('tbody tr td:first-child').allInnerTexts(), head = (n) => box.getByRole('button', { name: n, exact: true });
    await box.scrollIntoViewIfNeeded(); await t.wait(150); const w0 = (await box.locator('table').boundingBox()).width, own = ['tazuna', 'pi', 'Dirge, "new"'];
    same('as the model wrote it', await first(), own); await head('Memory (MiB)').click(); await t.wait(300); same('a heading sorts, the largest first', await first(), ['pi', 'Dirge, "new"', 'tazuna']); same('and says so', await box.locator('th').nth(1).getAttribute('aria-sort'), 'descending');
    await head('Memory (MiB)').click(); await t.wait(300); same('again: the smallest first', await first(), ['tazuna', 'Dirge, "new"', 'pi']); await head('Memory (MiB)').click(); await t.wait(300); same("a third time: the table's own order", [await first(), await box.locator('th[aria-sort]').count()], [own, 0]); near('its width never changed', (await box.locator('table').boundingBox()).width, w0, 0.5);
    await head('Change').click(); await t.wait(300); same('a cell with no number is last', await first(), ['pi', 'tazuna', 'Dirge, "new"']); await head('Change').click(); await t.wait(300); same('either way', await first(), ['tazuna', 'pi', 'Dirge, "new"']);
    await head('Terminal').focus(); await t.k.press('Enter'); await t.wait(300); same('words from A, by the keyboard', await first(), ['Dirge, "new"', 'pi', 'tazuna']); same('which stays on the heading', await t.p.evaluate(() => document.activeElement.innerText.trim()), 'Terminal');
    await box.getByRole('button', { name: 'Copy', exact: true }).click(); await t.wait(80); same('copied as cells, in the order shown', await t.clip(), 'Terminal\tMemory (MiB)\tChange\tWakeups/s\nDirge, "new"\t34.00\tn/a\t2,150.93\npi\t151.55\t+3%\t0.13\ntazuna\t14.43\t-56%\t57.12');
    await box.getByRole('button', { name: 'Copy as CSV' }).click(); await t.wait(80); same('and as CSV', await t.clip(), 'Terminal,Memory (MiB),Change,Wakeups/s\n"Dirge, ""new""",34.00,n/a,"2,150.93"\npi,151.55,+3%,0.13\ntazuna,14.43,-56%,57.12');
    // the chart: the control clicked stays under the pointer
    const chart = box.getByRole('radio', { name: 'Chart' }), still = async () => { for (let was = NaN, y; ; was = y) { y = (await chart.boundingBox()).y; if (y === was) return y; await t.wait(120); } }, y = await still(); await chart.click(); await t.wait(500); near('Chart stays under the pointer', await still(), y, 1.5);
    const bars = () => t.p.evaluate(() => [...document.querySelectorAll('.tz-bars > div')].map((r) => { const i = r.querySelector('i')?.getBoundingClientRect(), p = r.querySelector('.tz-plot').getBoundingClientRect(); return [r.firstElementChild.innerText, r.querySelector('b').innerText, i ? Math.round((i.width / p.width) * 100) : null, i ? Math.round(((i.left - p.left) / p.width) * 100) : null]; }));
    same('a bar for each row, in the same order', await bars(), [['Dirge, "new"', '34.00', 22, 0], ['pi', '151.55', 100, 0], ['tazuna', '14.43', 10, 0]]); const way = box.locator('.tz-chart-by > button');
    same('which it names', await way.innerText(), 'A to Z, by Terminal'); await way.click(); await t.wait(400); same('its own order by a click', [await way.innerText(), (await bars()).map((b) => b[0])], ['Largest first', ['pi', 'Dirge, "new"', 'tazuna']]);
    await box.getByRole('radio', { name: 'Change' }).click(); await t.wait(500); same('another column, sorted alike; a fall goes the other way, nothing has no bar', await bars(), [['pi', '+3%', 5, 95], ['tazuna', '-56%', 95, 0], ['Dirge, "new"', 'n/a', null, null]]);
    await box.locator('.tz-bars > div').nth(1).hover(); await t.wait(150); same("a row's numbers beside the pointer", (await t.p.locator('.tz-card').innerText()).split(/\n+/), ['tazuna', '14.43', 'Memory (MiB)', '-56%', 'Change', '57.12', 'Wakeups/s']); await t.p.mouse.move(5, 5); await t.wait(150); same('gone with it', await t.p.locator('.tz-card').count(), 0);
    await box.getByRole('radio', { name: 'Table' }).click(); await t.wait(400); same('the table again, in the same order', await first(), ['pi', 'tazuna', 'Dirge, "new"']);
    // the find bar reads the answer, not these buttons
    await t.k.press('Control+f'); await t.wait(200); await t.p.locator('[role=search] input').fill('Copy as CSV'); await t.wait(250); check("find does not find the window's own words", !/1 of|1\/1/.test(await t.p.locator('[role=search]').innerText()), await t.p.locator('[role=search]').innerText()); await t.k.press('Escape');
    await t.show('| A | B |\n|---|---|\n| x | y |\n| z | w |\n\n| One | N |\n|---|---|\n| row | 5 |\n\n| # | Name | Year |\n|---|---|---|\n| 1 | a | 2024 |\n| 2 | b | 2025 |'); same('no chart of words, of one row, or of what only counts the rows', [await t.a.last().getByRole('radio', { name: 'Chart' }).count(), await t.a.last().getByRole('button', { name: 'Copy as CSV' }).count()], [0, 3]); near('Copy starts at the table\'s edge', await t.p.evaluate(() => { const e = document.querySelector('.tz-table'); return e.querySelector('.tz-table-tools svg').getBoundingClientRect().left - e.querySelector('table').getBoundingClientRect().left; }), 0, 1);
    await t.show('| Case | A | B |\n|---|---|---|\n| only one |\n| **b** | 3 ms | 1.2 s | more |\n\n| Empty |\n|---|'); same('a ragged or an empty table is no trouble', t.errors, []);
  },
  // a selection across them copies as it reads
  async copy(t) {
    await t.show(`First.\n\n${fence('flowchart LR\n  A --> B')}\n\n![The list](out/600x400.png)\n\n${TABLE}\n\nLast.`, 900);
    const take = () => t.p.evaluate(() => { const e = [...document.querySelectorAll('[data-find-root] .prose-answer')].at(-1), r = document.createRange(); r.selectNodeContents(e); getSelection().removeAllRanges(); getSelection().addRange(r); const ev = new ClipboardEvent('copy', { clipboardData: new DataTransfer(), bubbles: true, cancelable: true }); document.body.dispatchEvent(ev); return ev.clipboardData.getData('text/plain'); });
    const cells = 'Terminal\tMemory (MiB)\tChange\tWakeups/s\ntazuna\t14.43\t-56%\t57.12\npi\t151.55\t+3%\t0.13\nDirge, "new"\t34.00\tn/a\t2,150.93', want = `First.\n\nflowchart LR\n  A --> B\n\nThe list\n\n${cells}\n\nLast.`;
    same('its words, the source, the cells', await take(), want); await t.a.last().getByRole('radio', { name: 'Chart' }).click(); await t.wait(400); same('a chart as its cells', await take(), want); await t.a.last().getByRole('radio', { name: 'Source' }).click(); await t.wait(400); same('the source shown, the same', await take(), want);
  },
};
// colours: the window's own, though its styles came late (WebKit does not wait for them), and though the theme changes meanwhile
const colours = async (t) => {
  const inks = () => t.p.evaluate(() => [...document.querySelectorAll('.tz-draw img')].map((i) => decodeURIComponent(i.src).includes(getComputedStyle(document.documentElement).getPropertyValue('--ink').trim()))), all = Object.keys(KINDS).map(() => true), odd = () => t.p.evaluate(() => [...document.querySelectorAll('.tz-draw img')].filter((i) => /color\(from/.test(decodeURIComponent(i.src))).length);
  const theme = (dark) => t.p.evaluate((dark) => document.documentElement.classList.toggle('dark', dark), dark);
  await t.put([ask('Show me'), say(Object.values(KINDS).map(fence).join('\n\n')), done]); for (let n = 0; n < 60 && (await inks()).length < all.length; n++) await t.wait(100); await t.wait(500); same('in its ink from the start', [await inks(), await odd()], [all, 0]);
  await t.put([ask('Again'), say(Object.values(KINDS).map((k) => fence(`${k}\n%% again`)).join('\n\n')), done]); await t.p.evaluate(() => new Promise((r) => requestAnimationFrame(r))); await theme(true); await t.wait(30); await theme(false); await t.wait(30); await theme(true); await t.wait(1500);
  same("in the dark theme's ink", [await inks(), await odd()], [all, 0]); await theme(false); await t.wait(800); same("and in the light one's, though both were drawn at once", [await inks(), await odd()], [all, 0]);
};
// the narrowest window, dark, without motion
const narrow = async (t) => {
  await t.show(`![Before](out/900x600.png)\n![After](out/901x600.png)\n\n![Sketch](https://example.com/${'a-long-address/'.repeat(12)}x.png)\n\n${fence(KINDS.flowchart)}\n\n${TABLE}`, 900);
  same('narrow: nothing goes sideways', await sideways(t), [0, 0]); await t.a.last().getByRole('radio', { name: 'Chart' }).click(); await t.wait(100); same('nor a chart', await sideways(t), [0, 0]); same('without motion nothing moves', await t.p.evaluate(() => document.querySelector('.tz-table').getAnimations({ subtree: true }).filter((a) => a.playState === 'running' && a.effect.getTiming().duration > 50).length), 0);
  await t.a.last().locator('.tz-shot').first().click(); await t.wait(200); const b = await t.p.getByRole('dialog').boundingBox(), v = t.p.viewportSize(); check('the viewer fits', b.x >= 0 && b.y >= 0 && b.x + b.width <= v.width && b.y + b.height <= v.height, b);
};

(async () => {
  if (!url) throw new Error('usage: node review/rich.cjs URL');
  const browser = require('./tiles.cjs')(await require(process.env.PW || 'playwright')[engine].launch(), check);
  try {
    await Promise.all([...Object.entries(parts).map(([n, run]) => [n, run, {}]), ['narrow', narrow, { w: 700, h: 640, dark: true, still: true }], ['colours', colours, { lateStyles: 700 }]].filter(([name]) => !only || only.includes(name)).map(async ([name, run, how]) => {
      let t;
      try { t = await open(browser, how); await run(t); } catch (e) { check(`${name} ran to its end`, false, String(e).split('\n').slice(0, 3).join(' ')); }
      if (t) { same(`${name}: no page errors`, t.errors, []); await t.context.close(); }
    }));
  } finally { await browser.close(); }
  console.log(`${engine}: ${results.filter(Boolean).length}/${results.length} checks passed`);
  if (results.some((r) => !r)) process.exitCode = 1;
})().catch((e) => { console.error(e); process.exitCode = 1; });
