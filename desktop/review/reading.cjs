// Reading an answer (design review 31) on a built desktop with the fixture bridge: what is being written shows no raw marks
// and does not jump, the page stays on what is read, a selection lives through new words and copies as it reads, formulas
// are drawn, nothing pushes the page sideways, and a file opens in the editor at its line. No model is needed and the
// machine's clipboard is not touched; about 25 seconds an engine.
//   PW=playwright ENGINE=webkit node review/reading.cjs http://127.0.0.1:1420
const fs = require('node:fs'), path = require('node:path');
const url = process.argv[2], engine = process.env.ENGINE || 'chromium', only = process.env.ONLY ? process.env.ONLY.split(',') : null;
const results = [];
const check = (name, pass, detail = '') => { results.push(!!pass); if (!pass) console.log(`FAIL ${engine}: ${name}: ${typeof detail === 'string' ? detail : JSON.stringify(detail)}`); };
const same = (name, got, want) => check(name, JSON.stringify(got) === JSON.stringify(want), `${JSON.stringify(got)}, wanted ${JSON.stringify(want)}`);
const near = (name, got, want, by = 1) => check(name, typeof got === 'number' && Math.abs(got - want) <= by, `${got}, wanted ${want}`);

const PROSE = 'The retry helper waits a fixed time before the second attempt, but the backoff starts at 80 ms with up to 25% jitter. On a slow runner the attempt lands after the wait, so the `src/retry.ts:42` assertion sees **one call** instead of two.';
const CODE = '```ts\nexport async function retry<T>(fn: () => Promise<T>, max = 3): Promise<T> {\n  for (let i = 0; ; i++) {\n    try { return await fn(); } // the attempt\n    catch (e) { if (i + 1 >= max) throw e; }\n  }\n}\n```';
const LIST = '1. Read the config\n2. Start the workers\n   - one for each core\n   - **never** more than `max`\n3. Wait for the first reply';
const TABLE = '| Case | Before | After |\n|---|--:|--:|\n| cold start | 412 ms | 180 ms |\n| `retry` off | 12 ms | 12 ms |';
const long = (n) => { let s = ''; for (let i = 0; s.length < n; i++) s += (s ? '\n\n' : '') + [`## Part ${i + 1}`, PROSE, CODE, PROSE.replace('retry', `retry ${i}`), LIST, TABLE][i % 6]; return s; };
const ask = (text) => ({ kind: 'prompt', text }), say = (text, live = false) => ({ kind: 'text', text, live });
const step = (id, command) => ({ kind: 'tool', id, name: 'Bash', input: { command }, result: 'ok', error: false, secs: 1.2, running: false });
const done = { kind: 'done', ok: true, secs: 41, turns: 3, cost: 0.042, usage: { input: 2100, cache_write: 0, cache_read: 12900, output: 1400 }, stopped: false };
const turns = (n) => Array.from({ length: n }, (_, i) => [ask(`Question ${i + 1}`), step(`r${i}`, 'cat src/retry.ts'), step(`b${i}`, 'npm test'), say(`Answer ${i + 1}. ${long(2200)}`), done]).flat();

const S = '[data-find-root]';
// the views the checks make themselves (`__put`), a project's file, and the editors of this machine
const system = `(() => { const T = window.__TAURI_INTERNALS__, inv = T.invoke.bind(T); window.__opened = [];
  T.invoke = async (cmd, args, o) => {
    if (cmd === "open_in") { if (args.app) window.__opened.push([args.app, args.path]); return ["files", "terminal", "vscode", "zed"]; }
    if (cmd === "read_file") return { path: args.path, abs: "/Users/x/api-gateway/" + args.path, text: Array.from({ length: 60 }, (_, i) => "const line" + (i + 1) + " = 1;").join("\\n"), lines: 60 };
    if (cmd === "open_file") { window.__opened.push([args.app, args.path, args.line ?? null]); return null; }
    return inv(cmd, args, o); }; })()`;

async function open(browser, { w = 1440, h = 900 } = {}) {
  const context = await browser.newContext({ viewport: { width: w, height: h }, userAgent: 'Mozilla/5.0 (X11; Linux x86_64) Chrome/140' });
  await context.addInitScript(fs.readFileSync(path.join(__dirname, 'mock.js'), 'utf8')); await context.addInitScript(system);
  const p = await context.newPage(), errors = []; p.setDefaultTimeout(6000); p.on('pageerror', (e) => errors.push(String(e).split('\n')[0]));
  await p.goto(url); await p.evaluate(() => localStorage.setItem('tazuna.setup', '1')); await p.reload(); await p.waitForTimeout(900);
  await p.locator('aside a', { hasText: 'Fix the flaky retry test' }).first().click(); await p.waitForTimeout(400);
  await p.evaluate((S) => {
    const T = window.__TAURI_INTERNALS__, tid = [...window.__SENT__].reverse().find((x) => x[0] === 'start')[1].tid, real = T.view.bind(T); T.view = () => {};
    window.__put = (blocks, activity = 'Ready') => real(window.__tid ?? tid, { type: 'view', from: 0, model: 'claude-opus-5-5', effort: 'high', cwd: '/Users/x/api-gateway', profile: 'repo', session_id: 'p1', mode: 'auto', cost: 0.05,
      usage: { input: 2600, cache_write: 0, cache_read: 15100, output: 1700 }, turns: 6, context: 68000, context_window: 200000, changes: [], edit_points: [], calls: [], limits: [36, 79], limits_reset: Math.floor(Date.now() / 1000) + 8000, balance: 12.4, activity, blocks });
    window.__box = () => document.querySelector(S); window.__drawn = () => new Promise((r) => requestAnimationFrame(() => setTimeout(r, 0)));
    // the first block of an answer in view below the top edge, and where it stands on screen
    window.__mark = () => { const c = window.__box(), top = c.getBoundingClientRect().top; window.__at = [...c.querySelectorAll('[data-msg] > .prose-answer > *')].find((e) => e.getBoundingClientRect().top > top + 40); return window.__at.getBoundingClientRect().top; };
    window.__gap = () => { const c = window.__box(); return Math.round(c.scrollHeight - c.scrollTop - c.clientHeight); };
  }, S);
  const wait = (ms) => p.waitForTimeout(ms);
  return { p, context, wait, errors, k: p.keyboard,
    put: (blocks, activity) => p.evaluate(([b, a]) => window.__put(b, a), [blocks, activity]),
    // (off its end by the wheel first, as a reader goes: a place set by a script is taken back when the page is drawn before
    // the scroll's event, one run in five of a busy WebKit)
    up: async (by) => { if (by) { const c = await p.locator(S).boundingBox(); await p.mouse.move(c.x + c.width / 2, c.y + c.height / 2); await p.mouse.wheel(0, -40); await wait(120); }
      await p.evaluate((by) => { const c = window.__box(); c.scrollTop = c.scrollHeight - c.clientHeight - by; }, by); await wait(120); },
    mark: () => p.evaluate(() => window.__mark()), at: () => p.evaluate(() => (window.__at.isConnected ? window.__at.getBoundingClientRect().top : 'gone')), gap: () => p.evaluate(() => window.__gap()) };
}

const parts = {
  // gone to another conversation and back: where it was read, also in a message that was not drawn at first; one left at its
  // end opens at its end, and a message sent goes there
  async place(t) {
    const away = async () => { await t.p.locator('aside a', { hasText: 'Upload retries twice' }).or(t.p.locator('aside a:not(:has-text("Fix the flaky"))')).first().click(); await t.wait(500); await t.p.locator('aside a', { hasText: 'Fix the flaky retry test' }).first().click(); await t.wait(300);
      // (its core was closed meanwhile: the new one sends the conversation again)
      await t.p.evaluate(() => { window.__tid = [...window.__SENT__].reverse().find((x) => x[0] === 'op' && x[1].msg.op === 'resume' && x[1].msg.id === 'p1')?.[1].tid; }); await t.put(turns(30)); await t.wait(200); };
    const seen = () => t.p.evaluate(() => { const c = window.__box(), top = c.getBoundingClientRect().top, e = [...c.querySelectorAll('[data-msg] > .prose-answer > *')].find((e) => e.getBoundingClientRect().top > top + 40), m = e.closest('[data-msg]'); return [Number(m.dataset.msg), [...m.querySelectorAll(':scope > .prose-answer > *')].indexOf(e), Math.round(e.getBoundingClientRect().top)]; });
    // (a part of a pixel may round the other way)
    const there = (name, got, want) => check(name, got[0] === want[0] && got[1] === want[1] && Math.abs(got[2] - want[2]) <= 1, `${got}, wanted ${want}`);
    await t.put(turns(30)); await t.wait(200); await away(); near('left at its end: opened at its end', await t.gap(), 0);
    await t.up(9000); let was = await seen(); await away(); there('left while reading further up: the same line in the same place', await seen(), was);
    await t.p.getByRole('button', { name: /earlier messages/ }).first().evaluate((e) => e.click()); await t.wait(200); await t.p.evaluate(() => { const c = window.__box(); c.scrollTop = 1500; }); await t.wait(150); was = await seen(); check('in a message drawn on request', was[0] < 18, was);
    await away(); there('and there too', await seen(), was); for (let i = 0; i < 4; i++) await away(); there('five times over: no creeping', await seen(), was); await t.put([]); await t.wait(150); await t.put(turns(30)); await t.wait(700); there('its core started again: the same', await seen(), was);
    await t.p.evaluate(() => window.dispatchEvent(new Event('tazuna-sent'))); await t.wait(200); near('a message sent: to the end', await t.gap(), 0); await away(); near('and it stays there', await t.gap(), 0);
  },
  // an answer a few characters at a time: no raw mark is seen, it never gets shorter, no word is drawn and then moved
  async live(t) {
    const texts = { bold: 'Here is **something important that runs on** and more after it.', link: 'See [the long name of a page](https://example.com/a/very/long/path.html) for more on this.', 'code word': 'Use `retry.max_attempts_per_second` in the config, *not* the env.',
      heading: '## A heading that says why\n\nText.', table: `Before.\n\n${TABLE}\n\nAfter.`, code: `Before.\n\n${CODE}\n\nAfter.`, formula: 'So\n\n$$\n\\frac{a}{b} = \\sum_{i=1}^{n} x_i\n$$\n\nand $O(n \\log n)$ in all.', list: `${LIST}\n\nAfter.`,
      rule: 'One line of text\n\n---\n\nAfter the rule.', quote: '> **Note**\n> - one\n> - two\n\nAfter.', tasks: '- [x] done\n- [ ] open' };
    for (const [name, text] of Object.entries(texts)) {
      const o = await t.p.evaluate(async ([text, table]) => {
        let s = '', tall = 0, shrank = 0, moved = 0, old = new Map(); const raw = [];
        for (const part of text.match(/\s*\S{1,5}|\s+/g)) {
          s += part; window.__put([{ kind: 'prompt', text: 'q' }, { kind: 'text', text: s, live: true }], 'Writing'); await window.__drawn();
          const e = document.querySelector('[data-find-root] .prose-answer'); if (!e) continue;
          const r = e.getBoundingClientRect(); if (r.height < tall - 0.5) shrank++; tall = r.height;
          const now = new Map(), walk = document.createTreeWalker(e, NodeFilter.SHOW_TEXT); let n, i = 0, seen = '';
          while ((n = walk.nextNode())) {
            if (n.parentElement.closest('.code-head')) continue;
            if (!n.parentElement.closest('pre')) seen += n.data + ' ';
            for (const m of n.data.matchAll(/\S+/g)) { const g = document.createRange(); g.setStart(n, m.index); g.setEnd(n, m.index + m[0].length); const q = g.getBoundingClientRect(); now.set(`${i++} ${m[0]}`, [q.left, q.top - r.top]); }
          }
          for (const [k, v] of now) { const w = old.get(k); if (w && !table && (Math.abs(w[0] - v[0]) > 2 || Math.abs(w[1] - v[1]) > 2)) moved++; }
          old = now; if (/[*~$|#`\\]|\]\(|https:|^\s*>|--|(^| )- |\[/.test(seen)) raw.push(seen.trim().slice(-40));
        }
        return { shrank, moved, raw };
      }, [text, name === 'table' || name === 'formula']);
      same(`${name}, as it is written`, o, { shrank: 0, moved: 0, raw: [] });
    }
  },
  // what is read stays where it stands on screen, whatever changes around it
  async still(t) {
    const base = turns(2), steps = Array.from({ length: 8 }, (_, i) => step(`s${i}`, `npm test -- part${i}`)), text = long(9000), live = (n) => [...base, ask('And now?'), ...steps, say(text.slice(0, n), true)];
    await t.put(live(8000), 'Writing'); await t.wait(400); near('while it is written the page is at its end', await t.gap(), 0);
    await t.up(1500); const y = await t.mark(); await t.put(live(9000), 'Writing'); await t.wait(100); near('new words below leave the page where it is', await t.at(), y);
    // every frame of the steps' fold as it was painted: read in the frame, after the page's own observers (in a task after it
    // a busy machine showed places never painted, up to 108 px off)
    const worst = await t.p.evaluate(async ([blocks, y]) => { window.__put(blocks); let worst = 0; for (let i = 0; i < 40; i++) await new Promise((r) => requestAnimationFrame(() => { const o = new ResizeObserver(() => { o.disconnect(); worst = Math.max(worst, Math.abs(window.__at.getBoundingClientRect().top - y)); r(); }); o.observe(window.__box()); })); return worst; }, [[...live(9000).slice(0, -1), say(text), done], y]);
    near('the reply ends and its steps fold away above: at every frame', worst, 0, 1.5); near('and after it', await t.at(), y);
    const w = t.p.viewportSize(); await t.p.setViewportSize({ width: 1000, height: w.height }); await t.wait(500); near('a narrower window', await t.at(), y, 2); await t.p.setViewportSize(w); await t.wait(400);
    // a long conversation: 40 messages are drawn
    const many = turns(25); await t.up(0); await t.put(many); await t.wait(400); await t.up(6000); let m = await t.mark();
    await t.put([...many, ask('And now?'), say('Working on it.', true)], 'Writing'); await t.wait(300); near('a new turn in a long conversation', await t.at(), m);
    await t.up(1e9); m = await t.mark(); await t.p.getByRole('button', { name: /^Show \d+ earlier/ }).click(); await t.wait(400); near('earlier messages asked for', await t.at(), m);
    await t.up(1e9); await t.wait(100); await t.p.getByRole('button', { name: 'Jump to the latest' }).click(); await t.wait(700); near('the arrow leads to the end', await t.gap(), 0);
    same('and only the latest messages stay drawn', await t.p.evaluate(() => document.querySelectorAll('[data-find-root] [data-msg]').length) <= 80, true);
  },
  // following, and leaving it
  async follow(t) {
    const text = long(9000), at = (n) => t.put([ask('q'), step('a', 'npm test'), say(text.slice(0, n), true)], 'Writing');
    await at(5000); await t.wait(400); near('at its end the page follows', await t.gap(), 0);
    // the smallest scroll up: it was pulled back at the next update
    await t.p.evaluate(() => { window.__box().scrollTop -= 6; }); await t.wait(100); const y = await t.mark(); for (let i = 1; i < 6; i++) { await at(5000 + i * 200); await t.wait(30); } near('a scroll of 6 px up is enough to stay', await t.at(), y);
    await t.up(0); await at(6400); await t.wait(100); near('back at the end it follows again', await t.gap(), 0);
    await t.up(1500); await t.p.locator('textarea[aria-label="Message"]').fill('One more thing'); await t.k.press('Enter'); await t.wait(400); near('a message of yours goes out: the page is at the end', await t.gap(), 0);
    // a step opened: its line stays under the pointer
    await t.put([ask('q'), step('a', 'npm test'), step('b', 'npm run lint'), say('Short.'), done]); await t.wait(500);
    const fold = t.p.locator(`${S} button[aria-expanded]`).first(), before = (await fold.boundingBox()).y; await fold.click(); await t.wait(600); near('the steps open under their line', (await fold.boundingBox()).y, before);
    await t.put([...turns(3)]); await t.wait(500); await t.up(0); const last = t.p.locator(`${S} button[aria-expanded]`, { hasText: 'Worked' }).last(); await last.scrollIntoViewIfNeeded(); await t.wait(200);
    const y0 = (await last.boundingBox()).y; await last.click(); await t.wait(700); near('and in a long page too', (await last.boundingBox()).y, y0); await last.click(); await t.wait(700); near('and shut under it', (await last.boundingBox()).y, y0, 2);
  },
  // up the page while a reply is written, a new view each 50 ms: WebKit tells of a scroll a frame or more after it, and by then
  // the page was back at its end (the wheel two times of three, PageUp nearly always, a match of the find bar in both engines)
  async rise(t) {
    const base = [...turns(12), ask('And now?')], text = long(60000), write = (base) => t.p.evaluate(([base, text]) => { let i = 4000; clearInterval(window.__write); window.__write = setInterval(() => { i += 12; window.__put([...base, { kind: 'text', text: text.slice(0, i), live: true }], 'Writing'); }, 50); }, [base, text]);
    await t.put([...base, say(text.slice(0, 4000), true)], 'Writing'); await t.wait(400); await write(base);
    const c = await t.p.locator(S).boundingBox(); await t.p.mouse.move(c.x + c.width / 2, c.y + c.height / 2);
    const end = async () => { await t.p.evaluate(() => window.dispatchEvent(new Event('tazuna-sent'))); await t.wait(180 + Math.random() * 60); };
    const often = async (name, n, act, ms, least) => { const lost = []; for (let i = 0; i < n; i++) { await end(); await act(); await t.wait(ms); const g = await t.gap(); if (g < least) lost.push(g); } same(`while it is written, ${name}: up the page each time`, lost, []); };
    const last = () => t.p.evaluate(() => [...document.querySelectorAll('[data-find-root] [data-msg]')].pop().focus({ preventScroll: true }));
    await often('one turn of the wheel', 10, () => t.p.mouse.wheel(0, -90), 260, 80);
    await often('PageUp', 4, async () => { await last(); await t.k.press('PageUp', { delay: 60 }); }, 500, 300); await often('Home', 3, async () => { await last(); await t.k.press('Home', { delay: 60 }); }, 700, 2000); await often('the arrow', 3, async () => { await last(); await t.k.press('ArrowUp', { delay: 100 }); }, 400, 30);
    // exactly as far as it was turned, once
    await end(); await t.p.mouse.wheel(0, -90); await t.wait(300); let y = await t.mark(); await t.wait(400); near('and it stays there', await t.at(), y);
    await t.p.evaluate(() => window.dispatchEvent(new Event('tazuna-find'))); await t.wait(200); const input = t.p.locator('[role=search] input').first(); await input.fill('Question 11'); await t.wait(400);
    await often('a match of the find bar', 3, async () => { await input.focus(); await t.k.press('Enter'); }, 1100, 800); await t.k.press('Escape');
    // nothing above to go to, and a box in the page that goes up itself: the page follows on
    await end(); await t.p.evaluate(() => { clearInterval(window.__write); }); await t.put([ask('q'), say('Short.', true)], 'Writing'); await t.wait(300); await t.p.mouse.wheel(0, -90); await t.wait(60); await t.put([ask('q'), say(text.slice(0, 5000), true)], 'Writing'); await t.wait(500);
    near('turned up where nothing is above: it follows as the reply outgrows it', await t.gap(), 0, 2);
    await write([ask('q')]); await t.wait(200); await t.p.evaluate(() => { const b = document.createElement('div'); b.id = 'own'; b.style.cssText = 'position:sticky;bottom:0;height:120px;overflow-y:auto'; b.innerHTML = '<div style="height:900px"></div>'; [...document.querySelectorAll('[data-find-root] [data-msg]')].pop().append(b); b.scrollTop = 700; });
    await t.wait(200); const o = await t.p.locator('#own').boundingBox(); await t.p.mouse.move(o.x + o.width / 2, o.y + 30); let most = 0; for (let i = 0; i < 6; i++) { await t.p.mouse.wheel(0, -40); await t.wait(50); most = Math.max(most, await t.gap()); }
    check('a box in the page turned up itself: the page follows all along', most <= 90 && (await t.p.evaluate(() => document.getElementById('own').scrollTop)) < 700, most); await t.wait(400); near('and after it', await t.gap(), 0, 70);
    await t.p.evaluate(() => { clearInterval(window.__write); document.getElementById('own').remove(); });
  },
  // a selection lives while the answer goes on, and the page does not run from under it
  async select(t) {
    const text = long(6000), at = (n) => t.put([ask('q'), say(text.slice(0, n), true)], 'Writing'), words = () => t.p.evaluate(() => getSelection().toString());
    await at(3500); await t.wait(400); const p = await t.p.locator(`${S} .prose-answer p`).last().boundingBox();
    await t.p.mouse.move(p.x + 20, p.y + 10); await t.p.mouse.down(); await t.p.mouse.move(p.x + 220, p.y + 12, { steps: 4 }); const had = await words(), top = await t.p.evaluate(() => window.__box().scrollTop);
    for (let i = 1; i <= 15; i++) { await at(3500 + i * 60); await t.wait(20); }
    check('words were selected', had.length > 10, had); same('they stay selected while it is written', await words(), had); near('and the page stays', await t.p.evaluate(() => window.__box().scrollTop), top);
    await t.p.mouse.up(); await at(4600); await t.wait(60); same('let go, they are still selected', await words(), had);
    await t.put([ask('q'), say(text.slice(0, 4600)), done]); await t.wait(300); same('and when the answer is done', await words(), had);
    await t.p.mouse.click(p.x + 5, p.y - 4); await t.wait(100); same('a click lets them go', await words(), '');
  },
  async copy(t) {
    await t.put([ask('First question'), step('a', 'npm test'), say(`First answer with \`code\` and **bold**, [a page](https://example.com).\n\n${CODE}`), done, ask('Second question'),
      say(`${LIST}\n\n${TABLE}\n\n- [x] ticked\n- [ ] open\n\nSo $E = mc^2$ and\n\n$$\\frac{a}{b}$$`), done, ask('Third question'), say('Third answer ends here.'), done]); await t.wait(400);
    const take = (from, to) => t.p.evaluate(([from, to]) => {
      const all = [...document.querySelectorAll('[data-find-root] .prose-answer')], text = (e, last) => { const w = document.createTreeWalker(e, 4); let n, x = null; while ((n = w.nextNode())) { x = n; if (!last) break; } return x; };
      const r = document.createRange(), [a, sa, oa] = from, [b, sb, ob] = to, s = sa ? text(all[a].querySelector(sa)) : null, e = sb ? text(all[b].querySelector(sb), true) : null;
      if (s) r.setStart(s, oa); else r.setStart(all[a], 0); if (e) r.setEnd(e, ob ?? e.length); else r.setEnd(all[b], all[b].childNodes.length);
      getSelection().removeAllRanges(); getSelection().addRange(r);
      const ev = new ClipboardEvent('copy', { clipboardData: new DataTransfer(), bubbles: true, cancelable: true }); document.body.dispatchEvent(ev);
      return ev.defaultPrevented ? { text: ev.clipboardData.getData('text/plain'), html: ev.clipboardData.getData('text/html') } : { text: getSelection().toString(), html: '' };
    }, [from, to]);
    const all = await take([0], [2]);
    same('from the first answer to the third', all.text, `First answer with code and bold, a page.\n\n${CODE.replace(/```(ts\n)?/g, '').trim()}\n\nSecond question\n\n1. Read the config\n2. Start the workers\n   - one for each core\n   - never more than max\n3. Wait for the first reply\n\n`
      + 'Case\tBefore\tAfter\ncold start\t412 ms\t180 ms\nretry off\t12 ms\t12 ms\n\n- [x] ticked\n- [ ] open\n\nSo $E = mc^2$ and\n\n$$\\frac{a}{b}$$\n\nThird question\n\nThird answer ends here.');
    check('and its HTML has the marks and no look', /<strong>bold<\/strong>, <a href="https:\/\/example\.com">a page<\/a>/.test(all.html) && /<li value="2">Start/.test(all.html) && !/style=|class=/.test(all.html), all.html.slice(0, 300));
    same('a few words', (await take([0, 'p', 6], [0, 'p', undefined])).text, 'answer with code and bold, a page.');
    same('one item of a list is its words', (await take([1, 'ol > li:last-child', 0], [1, 'ol > li:last-child', 8])).text, 'Wait for');
    same('from its second item on', (await take([1, 'ol > li:nth-child(2)', 0], [1, 'ol > li:last-child', 4])).text, '2. Start the workers\n   - one for each core\n   - never more than max\n3. Wait');
  },
  async math(t) {
    const F = ['\\begin{pmatrix} 1 & 2 \\\\ 3 & 4 \\end{pmatrix}', 'f(x) = \\begin{cases} x^2 & \\text{if } x > 0 \\\\ 0 & \\text{otherwise} \\end{cases}', '\\begin{aligned} a &= b + c \\\\ &= d \\end{aligned}', 'x \\in \\mathbb{R}^n, \\mathcal{L}(\\theta)', '\\boldsymbol{\\theta}, \\hat{y}, \\overline{AB}',
      '\\binom{n}{k} = \\frac{n!}{k!(n-k)!}', '\\lim_{x \\to 0} \\frac{\\sin x}{x}', '\\lVert x \\rVert_2 \\ll \\underbrace{a + b}_{n}', 'a \\equiv b \\pmod{n}, A \\xrightarrow{f} B', "f'(x) = \\left( \\frac{a}{b} \\right)^2", 'E = mc^2 \\tag{1}'];
    await t.put([ask('q'), say(F.map((f) => `$$${f}$$`).join('\n\n') + '\n\n$$\\weird{x} + 1$$')]); await t.wait(400);
    const o = await t.p.evaluate(() => [...document.querySelectorAll('.prose-answer .math-block')].map((d) => { const m = d.querySelector('math'); return m ? [...m.querySelectorAll('mi, mo, mtext')].map((e) => e.textContent).filter((w) => /[\\&]|^[a-z]{4,}$/.test(w) && !/otherwise/.test(w)) : d.textContent; }));
    same('each formula is drawn, none of its commands left as words', o.slice(0, -1), F.map(() => [])); same('one it does not know shows its TeX whole', o.at(-1), '\\weird{x} + 1');
    const fit = await t.p.evaluate(() => { const m = document.querySelector('.math-block math'), c = [...m.querySelectorAll('mtd')].map((e) => e.getBoundingClientRect()), glyph = [...m.querySelectorAll('mn')].map((e) => e.getBoundingClientRect()), b = m.querySelector('mo').getBoundingClientRect(), tb = m.querySelector('mtable').getBoundingClientRect(); return { rows: c[2].top >= c[0].bottom - 1, apart: glyph[1].left - glyph[0].right > 4, tall: b.height > tb.height * 0.75 }; });
    same("a matrix: its rows and columns apart, its brackets as tall as it", fit, { rows: true, apart: true, tall: true });
  },
  // nothing an answer holds pushes the conversation sideways
  async wide(t) {
    const big = `$$${Array.from({ length: 40 }, (_, i) => `x_{${i}} + \\frac{a_{${i}}}{b}`).join(' + ')} = 0$$`;
    for (const [name, text] of Object.entries({ formula: big, 'formula in a line': `So $${big.slice(2, -2)}$ here.`, table: `|${' a long header |'.repeat(14)}\n|${'---|'.repeat(14)}\n|${' some `code/in/it` |'.repeat(14)}`, code: `\`\`\`\n${'x'.repeat(5000)}\n\`\`\``, word: 'w'.repeat(3000), quote: `> \`\`\`\n> ${'y'.repeat(900)}\n> \`\`\`` })) {
      await t.put([ask('q'), say(text)]); await t.wait(150);
      same(`a wide ${name}`, await t.p.evaluate(() => { return [window.__wide(window.__box()), document.documentElement.scrollWidth - innerWidth]; }), [0, 0]);
    }
    // code and a table that get wider than the answer while they are written: marked in the frame they do (the Mac's engine
    // then keeps no picture of all of them), nothing in them moves by it, and there is nothing to scroll down to
    const rows = (n, more = '') => Array.from({ length: n }, (_, i) => `const row${i} = ${i};`).join('\n') + more, mark = engine === 'webkit', cells = (n, c = 3) => `|${' a head |'.repeat(c)}\n|${'---|'.repeat(c)}${`\n|${' some words |'.repeat(c)}`.repeat(n)}`;
    const box = (sel) => t.p.evaluate(async (sel) => { await window.__drawn(); const e = [...document.querySelectorAll(sel)].at(-1), r = e.getBoundingClientRect(), in_ = e.querySelector('code > span, th'), s = [...document.querySelectorAll('.prose-answer .code-head [aria-pressed]')].at(-1); return { wide: e.hasAttribute('data-wide'), over: e.scrollWidth > e.clientWidth, down: e.scrollHeight - e.clientHeight, h: r.height, first: in_.getBoundingClientRect().top - r.top, wrap: s?.getAttribute('aria-pressed') }; }, sel);
    for (const [name, sel, short, long, line] of [['code', '.prose-answer pre', `\`\`\`ts\n${rows(12)}`, `\`\`\`ts\n${rows(12, `\n// ${'far '.repeat(60)}`)}`, 1], ['a table', '.table-wrap', cells(4), cells(4, 30), 0]]) {
      await t.put([ask('q'), say(short, true)], 'Writing'); const a = await box(sel); await t.put([ask('q'), say(long, true)], 'Writing'); const z = await box(sel);
      same(`${name}: marked once it is wider`, [a.over, a.wide, z.over, z.wide], [false, false, true, mark]); same(`${name}: only sideways`, [a.down, z.down], [0, 0]); same(`${name}: its first line stays`, z.first, a.first);
      if (line) { check(`${name}: a line more is a line more`, Math.abs(z.h - a.h - (a.h - 24) / 12) < 0.6, [a.h, z.h]); await t.p.getByRole('button', { name: 'Wrap' }).last().click(); const w = await box(sel); same('wrapped: no mark, nothing sideways', [w.wrap, w.over, w.wide], ['true', false, false]); }
    }
    await t.put([ask('q'), say(`Before.\n\n\`\`\`ts\n${Array.from({ length: 90 }, (_, i) => `const row${i} = ${i};`).join('\n')}\n\`\`\`\n\nAfter.`)]); await t.wait(200);
    await t.p.evaluate(() => { window.__box().scrollTop = 800; }); await t.wait(100);
    near("a long code block's Copy stays in view", await t.p.evaluate(() => document.querySelector('.code-head').getBoundingClientRect().top - window.__box().getBoundingClientRect().top), 0, 2);
  },
  async words(t) {
    const html = async (text) => { await t.put([ask('q'), say(text)]); await t.wait(80); return t.p.evaluate(() => document.querySelector('[data-find-root] .prose-answer').innerHTML.replace(/ (?:class|title|tabindex|style|role)="[^"]*"/g, '')); };
    same('marks in marks', await html('**2 * 3 = 6** ***both*** _em_ snake_case_name'), '<p><strong>2 * 3 = 6</strong> <strong><em>both</em></strong> <em>em</em> snake_case_name</p>');
    same('the tags answers use', await html('a<br>b <kbd>Esc</kbd> H<sub>2</sub>O &lt;x&gt; <b>'), '<p>a<br>b <kbd>Esc</kbd> H<sub>2</sub>O &lt;x&gt; &lt;b&gt;</p>');
    same('a list in a quote', await html('> **Note**\n> - one\n>   - two'), '<blockquote><p><strong>Note</strong></p><ul><li>one<ul><li>two</li></ul></li></ul></blockquote>');
    same('an item with two paragraphs', await html('1. one\n\n   more\n2. two'), '<ol><li><p>one</p><p>more</p></li><li>two</li></ol>');
    const code = await t.p.evaluate(async () => { window.__put([{ kind: 'prompt', text: 'q' }, { kind: 'text', text: '- run\n\n  ```py\n  if x:\n      y()\n  ```', live: false }]); await window.__drawn(); return document.querySelector('.code-block code').textContent; });
    same("code in a list without the list's indentation", code, 'if x:\n    y()\n');
  },
  // a file an answer names: the preview at its line, and from there the editor
  async files(t) {
    const refs = ['src/a.ts:12', 'src/a.ts:12-20', 'src/a.ts:12:5', 'src/a.ts#L12', 'app/[id]/page.tsx:12', 'app/(shop)/+page.svelte:12'];
    await t.put([ask('q'), say(`${refs.map((r) => `\`${r}\``).join(' and ')} but not \`1/2.5\` or \`a\\b.ts:3\``)]); await t.wait(200);
    same('files an answer names are links', await t.p.evaluate(() => [...document.querySelectorAll('.prose-answer code[role=button]')].map((e) => e.textContent)), refs);
    const peek = t.p.locator('[data-peek-dialog]'), opened = () => t.p.evaluate(() => window.__opened);
    await t.p.getByText('src/a.ts:12-20', { exact: true }).click(); await t.wait(300); check('one opens at its line', (await peek.innerText()).includes('src/a.ts:12'), await peek.innerText());
    await peek.getByRole('button', { name: 'Open in VS Code' }).click(); await t.wait(100); same('and from there in the editor', await opened(), [['vscode', '/Users/x/api-gateway/src/a.ts', 12]]);
    await t.p.locator('header button[aria-haspopup]').first().click(); await t.wait(300); await t.p.getByRole('menuitem', { name: 'Open in Zed' }).click(); await t.wait(200);
    await t.p.getByText('app/[id]/page.tsx:12', { exact: true }).click(); await t.wait(300); await peek.getByRole('button', { name: 'Open in Zed' }).click(); await t.wait(100);
    const one = await opened();
    await t.p.locator('header button[aria-haspopup]').first().click(); await t.wait(300); await t.p.getByRole('menuitem', { name: 'Open in Terminal' }).click(); await t.wait(200);
    await t.p.getByText('src/a.ts:12', { exact: true }).click(); await t.wait(300); same('a terminal is no editor', await peek.getByRole('button', { name: /^Open in/ }).innerText(), 'Open in Zed'); await t.k.press('Escape'); await t.wait(150);
    same('the editor picked last is the one offered', one.at(-1), ['zed', '/Users/x/api-gateway/app/[id]/page.tsx', 12]);
  },
};

(async () => {
  if (!url) throw new Error('usage: node review/reading.cjs URL');
  const browser = require('./tiles.cjs')(await require(process.env.PW || 'playwright')[engine].launch(), check);
  try {
    await Promise.all(Object.entries(parts).filter(([name]) => !only || only.includes(name)).map(async ([name, run]) => {
      const t = await open(browser);
      try { await run(t); } catch (e) { check(`${name} ran to its end`, false, String(e).split('\n').slice(0, 3).join(' ')); }
      same(`${name}: no page errors`, t.errors, []); await t.context.close();
    }));
  } finally { await browser.close(); }
  console.log(`${results.filter(Boolean).length}/${results.length} checks passed`);
  if (results.some((r) => !r)) process.exitCode = 1;
})().catch((e) => { console.error(e); process.exitCode = 1; });
