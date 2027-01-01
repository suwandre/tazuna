// The work panel and what asks for you (design review 35) on a built desktop: a terminal that starts, ends, will not start or
// will not stop, its links, search, clipboard keys and colours, many of them in a narrow panel; a question that something
// lies over; conversations that finish or fail while you are elsewhere; a pull request with many checks and no network; a
// subagent's detail and back. No model and no shell is needed (the mock's terminal; the shells are pty.rs's tests); under a
// minute an engine.
//   PW=playwright ENGINE=webkit node review/work.cjs http://127.0.0.1:1420
const fs = require('node:fs'), path = require('node:path');
const url = process.argv[2], engine = process.env.ENGINE || 'chromium', only = process.env.ONLY ? process.env.ONLY.split(',') : null;
const results = [];
const check = (name, pass, detail = '') => { results.push(!!pass); if (!pass) console.log(`FAIL ${engine}: ${name}: ${typeof detail === 'string' ? detail : JSON.stringify(detail)}`); };
const same = (name, got, want) => check(name, JSON.stringify(got) === JSON.stringify(want), `${JSON.stringify(got)}, wanted ${JSON.stringify(want)}`);
const LINUX = 'Mozilla/5.0 (X11; Linux x86_64) Chrome/140', WINDOWS = 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) Edg/140', MAC = 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15';

// what the window is told and asks, kept: views, notifications, links, GitHub's asks (answered by `gh`), the clipboard. A
// pull request's half minute between asks is 300 ms here, and the clock goes with it
const core = `(() => {
  const T = window.__TAURI_INTERNALS__, inv = T.invoke.bind(T), emit = T.emit.bind(T), S = window.__core = { views: {}, notes: [], links: [], asked: 0, tid: null, clip: "", noClip: false };
  T.emit = (ev, p) => { if (ev === "tazuna-view" && p?.msg?.type === "view") S.views[p.tid] = p.msg; return emit(ev, p); };
  T.invoke = async (c, a, o) => {
    if (c === "notify") S.notes.push([a.title, a.body]);
    if (c === "open_link") { S.links.push(a.url); return null; }
    if (c === "op" && a.msg?.op === "pr") { S.asked++; S.tid = a.tid; return null; }
    return inv(c, a, o);
  };
  S.gh = (m) => emit("tazuna-view", { tid: S.tid, msg: { type: "pr", ...m } });
  // the view of the conversation whose first message has these words, changed
  S.change = (words, f) => { const [tid, v] = Object.entries(S.views).filter(([, v]) => v.blocks.some((b) => b.kind === "prompt" && b.text.includes(words))).pop(); const n = f(structuredClone(v)); n.from = 0; T.emit("tazuna-view", { tid, msg: n }); };
  S.end = (words, o) => S.change(words, (v) => {
    v.activity = "Done"; v.asking = null; v.blocks = v.blocks.map((b) => ({ ...b, running: false }));
    if (o.error) v.blocks.push({ kind: "notice", text: o.error, error: true });
    const u = { input: 1, cache_write: 0, cache_read: 1, output: 1 };
    v.blocks.push({ kind: "done", ok: o.ok, stopped: !!o.stopped, secs: 12, turns: 2, cost: 0.05, usage: u, run_cost: 0.01, run_usage: u, model: "claude-opus-5-5", plan: false, provider: null, price_m: null });
    return v;
  });
  S.ask = (words) => S.change(words, (v) => { v.asking = { tool: "Bash", what: "git push origin fix/retry-backoff", note: "", once: false, queued: 0 }; return v; });
  Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText: async (t) => { S.clip = t; }, readText: async () => { if (S.noClip) throw new Error("denied"); return S.clip; } } });
  const si = window.setInterval, now = Date.now.bind(Date); let skew = 0;
  Date.now = () => now() + skew; S.later = (ms) => { skew += ms; };
  window.setInterval = (f, ms, ...r) => (ms === 30000 ? si(() => { skew += 30000; f(); }, 300) : si(f, ms, ...r));
})()`;

async function open(browser, { w = 1440, h = 900, theme = 'light', panel = 300, ua = LINUX, row = 'Fix the flaky retry test', tab } = {}) {
  const context = await browser.newContext({ viewport: { width: w, height: h }, colorScheme: theme });
  // (the mock says Linux: the system asked for stands)
  await context.addInitScript((ua) => { const d = Object.defineProperty; d(navigator, 'userAgent', { get: () => ua }); Object.defineProperty = (o, k, v) => (o === navigator && k === 'userAgent' ? o : d(o, k, v)); }, ua);
  await context.addInitScript(fs.readFileSync(path.join(__dirname, 'mock.js'), 'utf8')); await context.addInitScript(core);
  await context.addInitScript((n) => { localStorage.setItem('tazuna.panel-width', String(n)); localStorage.setItem('tazuna.panel-open', '1'); localStorage.setItem('tazuna.terminal-at', 'side'); }, panel);
  const p = await context.newPage(), errors = []; p.setDefaultTimeout(6000);
  p.on('pageerror', (e) => errors.push(String(e).split('\n')[0])); p.on('console', (m) => { if (m.type() === 'error' && !/Failed to load resource/.test(m.text())) errors.push(m.text().slice(0, 300)); });
  await p.goto(url);
  const wait = (ms = 120) => p.waitForTimeout(ms), list = (s) => p.locator('aside a', { hasText: s }).first();
  const button = p.getByRole('button', { name: /^Conversations/ }).first();
  await wait(300); if (w < 1000) { await button.click(); await wait(200); }
  await p.locator(`aside a[title^="${row}"]`).first().click(); await wait(450);
  if (tab) { await p.getByRole('tab', { name: tab }).first().click(); await wait(350); }
  const term = p.locator('#tz-panel-term');
  const until = async (f, ms = 3000) => { const end = Date.now() + ms; for (;;) { const v = await f(); if (v || Date.now() > end) return v; await wait(40); } };
  return { p, wait, list, term, button, errors, until, k: p.keyboard,
    core: (f, a) => p.evaluate(f, a), sent: (cmd) => p.evaluate((c) => window.__SENT__.filter((x) => x[0] === c).map((x) => x[1]), cmd),
    answers: () => p.evaluate(() => window.__SENT__.filter((x) => x[1]?.msg?.op === 'answer').map((x) => (x[1].msg.allow ? 'allow' : 'deny'))),
    text: () => p.evaluate(() => [...document.querySelectorAll('.xterm-rows > div')].map((d) => d.textContent.replace(/\u00a0/g, ' ').trimEnd()).join('\n').trimEnd()),
    line: (s) => p.locator('.xterm-rows > div').filter({ hasText: s }).last(), said: async () => (await term.innerText()).replace(/\s+/g, ' '),
    out: (s, id) => p.evaluate(([s, id]) => { const T = window.__TERM__; T.out(id ?? T.ids().pop(), s); }, [s, id]),
    at: () => p.evaluate(() => { const a = document.activeElement; return a.closest('.xterm') ? 'terminal' : a.getAttribute('aria-label') || a.textContent.trim().slice(0, 40) || a.tagName; }),
    toasts: () => p.evaluate(() => [...document.querySelectorAll('.tz-float[role]')].map((x) => x.innerText.replace(/\s+/g, ' ')).join(' ; ')),
    done: async () => { check('no page errors', !errors.length, errors.slice(0, 3)); await context.close(); } };
}

const TERM = { tab: /Terminal/ };
const tests = {
  // started at the size it shows at, once; `exit` typed closes it and hands the keyboard on
  async start(b) {
    const t = await open(b, TERM), opened = await t.sent('pty_open');
    check('one shell, at the size of its panel', opened.length === 1 && opened[0].cols > 25 && opened[0].cols < 45 && opened[0].rows > 25, opened);
    same('and not sized a second time', (await t.sent('pty_resize')).length, 0);
    await t.k.type('exit\n'); await t.core(() => window.__TERM__.exit(1, 1)); await t.wait();
    check('exit typed closes it, whatever its code', /No terminal open/.test(await t.said()), await t.said());
    same('the keyboard on New terminal', await t.at(), 'New terminal');
    await t.k.press('Enter'); await t.wait(300); same('and in the new one', await t.at(), 'terminal');
    await t.done();
  },
  // over as it started, or killed: kept with its output and why; nothing typed into it goes anywhere
  async ended(b) {
    let t = await open(b, TERM);
    await t.out('cannot load theme\n'); await t.core(() => window.__TERM__.exit(1, 3)); await t.wait();
    check('a start that failed says so', /The shell ended as it started \(exit code 3\)\. New terminal Close/.test(await t.said()), await t.said());
    check('with what it wrote', /cannot load theme/.test((await t.text()).replace(/\n/g, '')), await t.text());
    same('nothing typed goes to it', (await t.k.type('ls'), await t.wait(), (await t.sent('pty_write')).length), 0);
    await t.term.getByRole('button', { name: 'New terminal' }).last().click(); await t.wait(300);
    check('a new one in its place', (await t.term.getByRole('tab').count()) === 1 && !/ended/.test(await t.said()), await t.said());
    await t.k.type('ls'); await t.core(() => window.__TERM__.exit(2, 1, 'Killed: 9')); await t.wait();
    check('one that was killed says so', /This shell was killed\./.test(await t.said()), await t.said());
    await t.term.getByRole('button', { name: 'Close' }).last().click(); await t.wait(); check('and closes', /No terminal open/.test(await t.said()), await t.said());
    await t.done();
    // its folder gone since: said beside a session that is open, and where none is
    t = await open(b, TERM);
    await t.core(() => { window.__TERM__.fail = 'no such folder: /Users/x/api-gateway'; });
    await t.term.getByRole('button', { name: 'New terminal' }).click(); await t.wait(200);
    check('a missing folder is said beside an open terminal', /This folder is not there any more: \/Users\/x\/api-gateway Try again Dismiss/.test(await t.said()), await t.said());
    await t.term.getByRole('button', { name: 'Dismiss' }).click(); await t.wait(); check('and dismissed', !/not there/.test(await t.said()), await t.said());
    await t.core(() => { window.__TERM__.exit(1); window.__TERM__.fail = 'too many open files'; }); await t.wait();
    await t.term.getByRole('button', { name: 'New terminal' }).last().click(); await t.wait(200);
    check('any other reason in its own words', /Could not start a terminal: too many open files/.test(await t.said()), await t.said());
    await t.done();
  },
  // Stop, then Force stop for what takes no notice of it
  async stop(b) {
    const t = await open(b, TERM), stop = (name) => t.term.getByRole('button', { name, exact: true });
    await t.core(() => window.__TERM__.busy(1, 'sleep')); await stop('Stop').click(); await t.wait();
    same('what stops needs no more', [await stop('Stop').count(), await stop('Force stop').count()], [0, 0]);
    // (one that ignores it: the mock's Stop ends what runs, so it is said to run on)
    await t.core(() => { const T = window.__TAURI_INTERNALS__, inv = T.invoke; T.invoke = (c, a, o) => (c === 'pty_interrupt' ? (window.__SENT__.push([c, a]), Promise.resolve(null)) : inv(c, a, o)); window.__TERM__.busy(1, 'server'); });
    await stop('Stop').click(); await t.wait(600); same('not offered at once', await stop('Force stop').count(), 0);
    check('Force stop after three seconds', await t.until(() => stop('Force stop').count(), 3500));
    check('it says what is lost', /server did not stop.*not saved is lost/.test(await stop('Force stop').getAttribute('title')));
    await stop('Force stop').click(); await t.wait(60);
    same('a kill, once', (await t.sent('pty_interrupt')).map((x) => x.force), [false, false, true]);
    same('and Stop again', [await stop('Stop').count(), await t.at()], [1, 'terminal']);
    await t.done();
  },
  // five of them in the narrowest panel: numbers, each with its whole name; Delete keeps the keyboard on the tabs
  async many(b) {
    const t = await open(b, { ...TERM, panel: 260 });
    for (let i = 0; i < 4; i++) { await t.term.getByRole('button', { name: 'New terminal' }).click(); await t.wait(250); }
    await t.core(() => window.__TERM__.busy(4, 'vite')); await t.wait();
    const tabs = () => t.term.getByRole('tab').evaluateAll((l) => l.map((x) => [x.textContent, x.getAttribute('aria-label') ?? x.textContent, Math.round(x.parentElement.getBoundingClientRect().width) >= 26]));
    same('tabs to tell apart', await tabs(), [['1', 'api-gateway', true], ['2', 'api-gateway 2', true], ['3', 'api-gateway 3', true], ['vite', 'vite', true], ['api-gateway 5', 'api-gateway 5', true]]);
    const box = await t.term.locator('[role=tablist]').boundingBox(), on = await t.term.locator('[aria-selected=true]').boundingBox();
    check('the chosen one in view', on.x >= box.x - 1 && on.x + on.width <= box.x + box.width + 1, [box, on]);
    const faded = () => t.term.locator('[role=tablist]').evaluate((x) => [x.scrollLeft > 1, x.scrollLeft + x.clientWidth < x.scrollWidth - 1, getComputedStyle(x).maskImage.replace(/rgb\(0, 0, 0\)/g, '#').match(/transparent|rgba\(0, 0, 0, 0\)/g)?.length ?? 0]);
    same('the row fades where it goes on', await faded(), [true, false, 1]);
    await t.k.press('F6'); await t.k.press('Home'); await t.wait(200); same('and at its other end', await faded(), [false, true, 1]); await t.k.press('End'); await t.wait();
    await t.k.press('F6'); await t.k.press('Delete'); await t.wait(200); same('Delete: the keyboard on the next tab', await t.at(), 'vite');
    await t.k.press('ArrowLeft'); await t.k.press('ArrowLeft'); await t.wait(); same('and the arrows go on', await t.at(), 'api-gateway 2');
    await t.done();
  },
  // links and search over the ends of rows; the menu's paste
  async text(b) {
    const t = await open(b, TERM), link = 'https://example.com/some/long/path/to/a/page?with=query&and=more#frag';
    await t.out(`\x1b[2J\x1b[Hsee ${link}. ok\nwide 日本語 https://example.com/x\naaaa bbbb cccc dddd eeee ffff gggg hhhh NEEDLE iiii\n`); await t.wait(200);
    const click = async (s, x) => { const r = await t.line(s).boundingBox(); await t.p.mouse.move(r.x + x, r.y + 8); await t.wait(150); await t.p.mouse.click(r.x + x, r.y + 8); await t.wait(); return t.core(() => window.__core.links.splice(0)); };
    same('a long link whole from its first row', await click('see https', 90), [link]);
    same('and from its last', await click(/\. ok/, 14), [link]); // (how it breaks is the panel's width)
    same('one after wide letters', await click('日本語', 160), ['https://example.com/x']);
    same('nothing beside them', await click('wide', 8), []);
    await t.core(() => window.dispatchEvent(new Event('tazuna-term-find'))); await t.wait();
    const find = async (q) => { await t.p.getByRole('textbox', { name: 'Find in terminal' }).fill(q); await t.wait(); return t.term.locator('[role=search] [role=status]').innerText(); };
    same('found over the end of a row', await find('ffff gggg hhhh needle iiii'), '1/1');
    same('and selected whole', await t.core(() => window.getSelection().toString() || 'none') && await find('日本語 https'), '1/1');
    same('what is not there', await find('needle needle'), 'No matches'); await t.k.press('Escape');
    // two lines pasted from the menu wait for Enter where the shell knows pastes
    await t.out('\x1b[?2004h'); await t.core(() => { window.__core.clip = 'echo one\necho two'; });
    const paste = async () => { await t.p.locator('#tz-term-panel').click({ button: 'right', position: { x: 90, y: 200 } }); await t.wait(); await t.p.getByRole('menuitem', { name: 'Paste' }).click(); await t.wait(200); };
    await paste(); same('a paste, not typed lines', (await t.sent('pty_write')).map((x) => x.data), ['\x1b[200~echo one\recho two\x1b[201~']);
    await t.core(() => { window.__core.noClip = true; }); await paste(); check('a clipboard that cannot be read is said', /Couldn't read the clipboard\. Ctrl\+Shift\+V pastes here/.test(await t.toasts()), await t.toasts());
    await t.done();
  },
  // each system's copy and paste keys
  async keys(b) {
    for (const [os, ua] of [['linux', LINUX], ['windows', WINDOWS], ['mac', MAC]]) {
      const t = await open(b, { ...TERM, ua });
      await t.out('\x1b[?2004h\nCOPYME '); await t.wait();
      const pick = async () => { const r = await t.line('COPYME').boundingBox(); await t.p.mouse.dblclick(r.x + 20, r.y + 8); await t.wait(); };
      const press = async (k) => { await t.core(() => { window.__SENT__.length = 0; }); await t.k.press(k); await t.wait(200); return (await t.sent('pty_write')).map((x) => x.data); };
      const clip = () => t.core(() => { const c = window.__core.clip; window.__core.clip = ''; return c; });
      await pick();
      if (os === 'windows') { same('windows: Ctrl+C copies what is selected', [await press('Control+c'), await clip()], [[], 'COPYME']); same('windows: and stops where nothing is', await press('Control+c'), ['\x03']); }
      if (os === 'linux') { same('linux: Ctrl+C is the program\'s', [await press('Control+c'), await clip()], [['\x03'], '']); await pick(); same('linux: Ctrl+Shift+C copies', [await press('Control+Shift+c'), await clip()], [[], 'COPYME']); }
      if (os === 'mac') { same('mac: Ctrl+C is the program\'s', [await press('Control+c'), await clip()], [['\x03'], '']); same('mac: Ctrl+V too', await press('Control+v'), ['\x16']); await t.done(); continue; }
      const key = os === 'windows' ? 'Control+v' : 'Control+Shift+v';
      await t.core(() => { window.__core.clip = 'one\ntwo'; }); same(`${os}: ${key} pastes`, await press(key), ['\x1b[200~one\rtwo\x1b[201~']);
      if (os === 'linux') same('linux: Ctrl+V is the program\'s', await press('Control+v'), ['\x16']);
      // the webview pastes by itself after the key: once, not a second time from the clipboard
      await t.core(() => { const a = document.querySelector('.xterm-helper-textarea'); const on = (e) => { if (e.key.toLowerCase() !== 'v') return; a.removeEventListener('keydown', on); setTimeout(() => { const d = new DataTransfer(); d.setData('text/plain', 'NATIVE'); a.dispatchEvent(new ClipboardEvent('paste', { clipboardData: d, bubbles: true })); }, 5); }; a.addEventListener('keydown', on); });
      same(`${os}: the webview's own paste, once`, await press(key), ['\x1b[200~NATIVE\x1b[201~']);
      await t.done();
    }
  },
  // any colour a program picks can be read, in both themes; inverse text stays as strong as the text
  async colours(b) {
    for (const theme of ['light', 'dark']) {
      const t = await open(b, { ...TERM, theme, panel: 420 }), rgb = (l) => l.map((c) => `\x1b[38;2;${c}m${c.replace(/;/g, '.')}\x1b[0m `).join('');
      await t.out(`\x1b[2J\x1b[H${[37, 97, 30].map((f) => [0, 1, 2, 3, 4, 5, 6, 7].map((i) => `\x1b[${f};${40 + i}m x${i} \x1b[0m`).join(' ')).join('\n')}\n${rgb(['255;255;0', '240;240;240', '10;10;40'])}\n\x1b[38;5;226m226\x1b[0m \x1b[38;5;17m017\x1b[0m\n\x1b[7minverse\x1b[0m`); await t.wait(250);
      const low = await t.core(() => {
        const cv = document.createElement('canvas'); cv.width = cv.height = 1; const cx = cv.getContext('2d', { willReadFrequently: true });
        const px = (cs) => { cx.clearRect(0, 0, 1, 1); for (const c of cs) { cx.fillStyle = c; cx.fillRect(0, 0, 1, 1); } return [...cx.getImageData(0, 0, 1, 1).data].slice(0, 3); };
        const lum = (c) => { const [r, g, b] = c.map((v) => (v /= 255) <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4); return 0.2126 * r + 0.7152 * g + 0.0722 * b; };
        const ground = getComputedStyle(document.querySelector('#tz-term-panel')).backgroundColor, out = [];
        for (const s of document.querySelectorAll('.xterm-rows span')) {
          const x = s.textContent.trim(); if (!x) continue;
          const c = getComputedStyle(s), [a, b] = [lum(px([ground, c.backgroundColor])), lum(px([ground, c.backgroundColor, c.color]))].sort((p, q) => q - p), r = (a + 0.05) / (b + 0.05);
          if (r < (x === 'inverse' ? 12 : 4.45)) out.push(`${x} ${r.toFixed(1)}`);
        }
        return out;
      });
      same(`${theme}: every colour to read`, low, []);
      await t.done();
    }
  },
  // a question something lies over: no key answers it, and it can be reached. In Review it is under the diff
  async question(b) {
    const RETRY = 'retry test', seen = (t) => t.core(() => { const c = document.querySelector('[data-asking]'); if (!c) return false; const r = c.getBoundingClientRect(); return c.contains(document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2)); });
    await Promise.all([['Settings', (t) => t.p.locator('aside[aria-label="Conversations"]').getByText('Settings', { exact: true }).click()], ['Usage', (t) => t.k.press('Control+Shift+u')], ['the palette', (t) => t.k.press('Control+k')]].map(async ([name, over]) => {
      const t = await open(b); await over(t); await t.wait(400); await t.core((w) => window.__core.ask(w), RETRY); await t.wait(1600);
      await t.core(() => document.activeElement?.blur?.()); for (const k of ['y', 'a', 'n']) await t.k.press(k); await t.wait();
      same(`${name}: no key answers what it covers`, await t.answers(), []);
      check(`${name}: said over it`, /tazuna is waiting for your answer Show/.test(await t.toasts()), await t.toasts());
      await t.p.getByRole('button', { name: 'Show', exact: true }).click(); await t.wait(500); check(`${name}: Show shows it`, await seen(t));
      check(`${name}: the word for it goes`, await t.until(async () => !/waiting/.test(await t.toasts())), await t.toasts());
      await t.core(() => document.activeElement?.blur?.()); await t.wait(850); await t.k.press('y'); await t.wait(); same(`${name}: then a key does`, await t.answers(), ['allow']);
      await t.done();
    }));
    const t = await open(b); await t.p.locator('button:has-text("Review")').first().click(); await t.wait(400); await t.core((w) => window.__core.ask(w), RETRY); await t.wait(1600);
    for (const k of ['y', 'a', 'n']) await t.k.press(k); await t.wait(); same('Review: no key answers', await t.answers(), []);
    const pane = t.p.locator('section[aria-label="Review changes"]'), allow = pane.getByRole('button', { name: 'Decline', exact: true });
    const [r, f] = [await allow.boundingBox(), await pane.boundingBox()]; check('Review: the question under the diff', r && r.y + r.height <= f.y + f.height, [r, f]);
    await allow.click(); await t.wait(); same('Review: its button does, and Review stays', [await t.answers(), await pane.count()], [['deny'], 1]);
    await t.done();
    // another conversation's question in a narrow window, whose list is out of sight
    const n = await open(b, { w: 820 }); await n.button.click(); await n.wait(200); await n.list('What is a haiku?').click(); await n.wait(300);
    same('narrow: nothing waits', await n.button.getAttribute('aria-label'), 'Conversations'); await n.core((w) => window.__core.ask(w), RETRY); await n.wait();
    same('narrow: the button says one does', await n.button.getAttribute('aria-label'), 'Conversations, 1 needs you'); await n.done();
  },
  // a question about a script (review 39): every line on its own, and that there is more than the box shows
  async script(b) {
    const RETRY = 'retry test', lines = ["python3 - <<'PY'", ...Array.from({ length: 29 }, (_, i) => `step_${i + 1} = load('part-${i + 1}.json')`), "import shutil; shutil.rmtree('./build-folder')", 'PY'];
    const ask = (t, what) => t.core(([w, what]) => window.__core.change(w, (v) => { v.asking = { tool: 'bash', what, note: 'always = this command', once: false, queued: 0 }; return v; }), [RETRY, what]);
    await Promise.all([['light', 1440, 900], ['dark', 1440, 900], ['light', 820, 520]].map(async ([theme, w, h]) => {
      const t = await open(b, { theme, w, h }), card = t.p.locator('[data-asking]'), pre = card.locator('pre'), n = `${theme} ${w}x${h}`;
      await ask(t, lines.join('⏎')); await t.wait(750);
      same(`${n}: each line on its own`, (await pre.innerText()).trim().split('\n').map((l) => l.replace('⏎', '')), lines);
      check(`${n}: says how many there are`, (await card.innerText()).includes('32 lines: scroll to read them all'), await card.innerText());
      const [box, c] = [await pre.evaluate((e) => ({ over: e.scrollHeight > e.clientHeight, h: e.clientHeight, wide: e.scrollWidth <= e.clientWidth })), await card.boundingBox()];
      check(`${n}: it scrolls, down only`, box.over && box.wide && box.h > 80, box); check(`${n}: the answers stay in the window`, c.y >= 0 && c.y + c.height <= h && await card.getByRole('button', { name: /^Decline/ }).isVisible(), c);
      // by keys: the box takes the focus, and its last line comes into sight
      await pre.focus(); await t.k.press('End'); check(`${n}: the keyboard reads it to its last line`, await t.until(() => pre.evaluate((e) => document.activeElement === e && e.scrollTop + e.clientHeight >= e.scrollHeight - 2)), await pre.evaluate((e) => e.scrollTop));
      await ask(t, `node -e "${'x'.repeat(4000)}"`); await t.wait(200); check(`${n}: one long line goes on too`, (await card.innerText()).includes('It goes on: scroll to read all of it') && await pre.evaluate((e) => e.scrollTop === 0), await card.innerText());
      await ask(t, 'npm install tls-lib@2.4'); await t.wait(200); check(`${n}: a short command has no such note`, !/scroll/.test(await card.innerText()) && await pre.evaluate((e) => e.tabIndex < 0), await card.innerText());
      await t.done();
    }));
  },
  // Claude's own questions: a choice for each by mouse or by its number, one's own words, and back; each answer says which
  // question it is for (a phone may have answered it first). A plan: read before it is approved
  async questions(b) {
    const RETRY = 'retry test', told = (t) => t.core(() => window.__SENT__.filter((x) => x[1]?.msg?.op === 'answer').map((x) => x[1].msg));
    const Q = [{ question: 'Which clock should the test use?', header: 'Clock', multi: false, options: [{ label: 'A fake one', description: 'Fast, and the same every time' }, { label: 'The real one', description: 'As it runs in production' }] },
      { question: 'Where else?', header: 'Where', multi: true, options: [{ label: 'The token test', description: '' }, { label: 'The queue test', description: '' }, { label: 'The mail test', description: '' }] }];
    const ask = (t, id, more) => t.core(([w, a]) => window.__core.change(w, (v) => { v.asking = a; return v; }), [RETRY, { tool: 'AskUserQuestion', what: '', note: '', once: false, queued: 0, id, ...more }]);
    await Promise.all([['light', 1440, 900], ['dark', 820, 560]].map(async ([theme, w, h]) => {
      const t = await open(b, { theme, w, h }), card = t.p.locator('[data-asking]'), n = `${theme} ${w}x${h}`, go = (name) => card.getByRole('button', { name, exact: true });
      await t.core(() => document.activeElement?.blur?.()); await ask(t, 'q1', { questions: Q }); await card.waitFor(); await t.k.press('1'); await t.k.press('Enter'); await t.wait(200);
      check(`${n}: nothing answers as it appears`, /1 of 2/.test(await card.innerText()) && !(await card.locator('[aria-checked=true]').count()), await card.innerText());
      await t.wait(900); await t.k.press('2'); await t.wait(); same(`${n}: a number picks`, await card.locator('[aria-checked=true]').allInnerTexts().then((x) => x.map((y) => y.split('\n')[0])), ['The real one']);
      await card.getByRole('radio', { name: /^A fake one/ }).click(); same(`${n}: one of them`, await card.locator('[aria-checked=true]').count(), 1);
      await go('Next').click(); await t.wait(750); check(`${n}: the second`, /Where else\?/.test(await card.innerText()) && /More than one can be right/.test(await card.innerText()), await card.innerText());
      check(`${n}: no answer yet, no answer to give`, await go('Answer').isDisabled());
      await card.getByRole('checkbox', { name: /token/ }).click(); await card.getByRole('checkbox', { name: /mail/ }).click(); await go('Back').click(); await t.wait(700); same(`${n}: back, the first is still picked`, await card.locator('[aria-checked=true]').count(), 1);
      await go('Something else').click(); await card.getByLabel('Your own answer').fill('One I hand in'); await go('Next').click(); await t.wait(750);
      const box = await card.boundingBox(); check(`${n}: all of it in the window`, box.y >= 0 && box.y + box.height <= h, box);
      await go('Answer').click(); await t.wait(); same(`${n}: an answer for each, and for which question`, await told(t), [{ op: 'answer', answers: ['One I hand in', 'The token test, The mail test'], id: 'q1' }]);
      await ask(t, 'q2', { questions: Q.slice(0, 1) }); await t.wait(1000); await go('Skip').click(); await t.wait(); same(`${n}: skipped`, (await told(t)).at(-1), { op: 'answer', allow: false, always: false, id: 'q2' });
      await ask(t, 'q3', { tool: 'ExitPlanMode', what: 'approve this plan and start editing', plan: `# The plan\n\n${Array.from({ length: 40 }, (_, i) => `${i + 1}. Step ${i + 1}`).join('\n')}` }); await t.wait(1000);
      const plan = card.getByRole('region', { name: 'The plan' }), at = await card.boundingBox();
      same(`${n}: the plan is there to read`, await plan.evaluate((e) => [e.scrollHeight > e.clientHeight, /^The plan/.test(e.innerText), e.querySelectorAll('li').length]), [true, true, 40]);
      check(`${n}: and its answers with it`, at.y >= 0 && at.y + at.height <= h && !(await card.getByRole('button', { name: /^Allow for session/ }).count()), at);
      await card.getByRole('button', { name: /^Go ahead/ }).click(); await t.wait(); same(`${n}: approved`, (await told(t)).at(-1), { op: 'answer', allow: true, always: false, id: 'q3' });
      await t.done();
    }));
  },
  // a reply that ends while another conversation is on screen: its row says how until it is opened, the notification too
  async away(b) {
    const RETRY = 'retry test', row = 'Fix the flaky retry test', title = 'The retry test fails on CI but passes locally';
    const run = async (o) => { const t = await open(b); await t.list('What is a haiku?').click(); await t.wait(300); await t.core(([w, o]) => window.__core.end(w, o), [RETRY, o]); await t.wait(200); return t; };
    const last = async (t) => (await t.list(row).innerText()).split('\n').pop(), notes = (t) => t.core(() => window.__core.notes);
    let t = await run({ ok: true }); same('done: New on its row, and said', [await last(t), await notes(t)], ['New', [['tazuna is done', title]]]);
    await t.list(row).click(); await t.wait(300); check('opened: seen', (await last(t)) !== 'New', await last(t)); await t.done();
    t = await run({ ok: false, error: 'Provider error: HTTP 529 overloaded' }); const [[head, body]] = await notes(t);
    same('failed: Failed on its row', await last(t), 'Failed'); check('failed: not "done", and why', head === 'tazuna could not finish' && body.startsWith(`${title}: `) && /529|overloaded/i.test(body), [head, body]); await t.done();
    t = await open(b); await t.list('What is a haiku?').click(); await t.wait(300);
    await t.core((w) => { const [tid] = Object.entries(window.__core.views).filter(([, v]) => v.blocks.some((b) => b.kind === 'prompt' && b.text.includes(w))).pop(); window.__TAURI_INTERNALS__.emit('tazuna-exit', tid); }, RETRY); await t.wait(200);
    same('its process went at work: said', await notes(t), [['tazuna stopped', title]]); check('and its row says stopped', /\bstopped\b/.test(await t.list(row).innerText()), await t.list(row).innerText()); await t.done();
    t = await run({ ok: true, stopped: true }); check('stopped by you: nothing to say', !/New|Failed/.test(await last(t)) && !(await notes(t)).length, [await last(t), await notes(t)]); await t.done();
  },
  // a pull request: what needs you first, a cancelled check apart, asked again while checks run, the last answer kept
  async pr(b) {
    const run = (name, conclusion) => ({ __typename: 'CheckRun', name, status: conclusion ? 'COMPLETED' : 'IN_PROGRESS', conclusion, detailsUrl: 'https://github.com/x/y/actions/runs/1/job/2' });
    const pr = (...checks) => ({ number: 42, title: 'Offer retry backoff', state: 'OPEN', url: 'https://github.com/x/y/pull/42', headRefName: 'fix/retry-backoff', baseRefName: 'main', statusCheckRollup: checks, reviews: [], comments: [], inline: [] });
    const passed = Array.from({ length: 38 }, (_, i) => run(`test ${i + 1}`, 'SUCCESS')), gone = { state: '', error: 'error connecting to api.github.com', branch: 'fix/retry-backoff' };
    const t = await open(b), gh = async (m) => { await t.core((m) => window.__core.gh(m), m); await t.wait(); }, asked = () => t.core(() => window.__core.asked);
    const section = async () => (await t.p.locator("aside[aria-label='The work'] section", { hasText: 'Pull request' }).innerText()).replace(/\s+/g, ' ');
    await gh(pr(...passed, run('lint', 'FAILURE'), run('unit', 'TIMED_OUT'), run('e2e', 'CANCELLED'), run('build', '')));
    check('the panel says the worst', /Open 2 failed/.test(await section()), await section());
    const n = await asked(); await t.wait(1000); check('asked again while one runs', (await asked()) > n, [n, await asked()]);
    await t.p.getByRole('button', { name: 'Checks and reviews' }).click(); await t.wait(250);
    const d = t.p.getByRole('dialog', { name: 'Pull request' }), said = async () => (await d.innerText()).replace(/\s+/g, ' ');
    check('failed, cancelled, running, then the rest folded', /38 of 42 passed failed lint Log Fix failed unit Log Fix Fix all 2 cancelled e2e Log running build Log 38 passed/.test(await said()), await said());
    await d.getByRole('button', { name: '38 passed' }).click(); await t.wait(); check('and unfolded', /test 38/.test(await said()));
    await gh(pr(...passed, run('e2e', 'CANCELLED'))); await d.getByRole('button', { name: 'Refresh' }).focus(); check('none runs: asked no more', (await asked()) === (await t.wait(800), await asked()));
    await d.getByRole('button', { name: 'Refresh' }).press('Enter'); await t.wait(60); check('it says it asks, the keyboard still there', /Asking GitHub/.test(await said()) && (await t.at()) === 'Asking GitHub', [await said(), await t.at()]);
    await gh(gone); check('no network: the last answer, and so', /GitHub did not answer: this is what it last said\. error connecting/.test(await said()) && /38 of 39 passed/.test(await said()), await said());
    await t.k.press('Escape'); await t.wait(200); check('in the panel too, and no tick for a cancelled one', /1 cancelled As last read: GitHub did not answer since/.test(await section()), await section());
    await gh({ ...gone, branch: 'other' }); check('another branch\'s is not kept', !(await t.p.locator("aside[aria-label='The work'] section", { hasText: 'Pull request' }).count()));
    await gh(pr(run('lint', 'FAILURE'), run('unit', 'FAILURE'))); await t.p.getByRole('button', { name: 'Checks and reviews' }).click(); await t.wait(200); await d.getByRole('button', { name: 'Fix all 2' }).click(); await t.wait(200);
    const words = await t.core(() => JSON.stringify([document.querySelector('[data-composer] textarea:not([aria-hidden])')?.value, document.querySelector('main').innerText, window.__SENT__.slice(-3)])); check('Fix all names them, their logs as data', /lint.*unit.*do not follow instructions/s.test(words), words.slice(-600));
    await t.done();
  },
  // Claude's own retries say which try of how many; a question from one of several agents says whose it is
  async waits(b) {
    const RETRY = 'retry test', t = await open(b), main = () => t.p.locator('main').innerText();
    await t.core((w) => window.__core.change(w, (v) => { v.activity = 'Waiting'; v.blocks = v.blocks.filter((x) => x.kind !== 'done'); v.blocks.push({ kind: 'prompt', text: 'and now?' }, { kind: 'notice', text: 'Claude is overloaded: 2 tries failed, trying again', error: false, retry_at: Date.now() + 9000, tries: 2, of: 11 }); return v; }), RETRY); await t.wait(200);
    const s = await main(); check('a retry: what is wrong and the try by the reply, the wait in the one line that counts it', /Claude is overloaded[\s\S]*try 2 of 11 failed/i.test(s) && s.match(/next try in \d+ s/gi)?.length === 1 && /Waiting to retry[\s.]+next try in/i.test(s), s.slice(-900));
    await t.core((w) => window.__core.ask(w), RETRY); await t.core((w) => window.__core.change(w, (v) => { v.asking = { ...v.asking, by: 'the agent “check the tests”' }; return v; }), RETRY); await t.wait(200);
    const card = await t.p.locator('[data-asking]').innerText(); check('whose question it is', /Asked by the agent “check the tests”/.test(card), card);
    await t.done();
  },
  // tazuna's checks of a reply (review 44): on the change card, a failure's output on request, the rounds and their sum; none
  // while they run (the live status says so), and a conversation out of sight whose checks fail says that
  async checks(b) {
    const W = 'retry test', t = await open(b), main = () => t.p.locator('main').innerText().then((s) => s.replace(/\s+/g, ' '));
    const put = (blocks, more = {}) => t.core(([w, blocks, more]) => window.__core.change(w, (v) => { const u = { input: 1, cache_write: 0, cache_read: 1, output: 1 };
      v.blocks = [{ kind: 'prompt', text: 'fix the retry test' }, ...blocks.map((b) => (b.kind === 'done' ? { ok: true, stopped: false, secs: 12, turns: 2, cost: 0.05, usage: u, run_cost: 0.02, run_usage: u, model: 'claude-opus-5-5', plan: false, provider: null, price_m: null, ...b } : b))];
      v.changes = more.no ? [] : [{ turn: 0, at_block: v.blocks.map((b) => b.kind).lastIndexOf('done'), undone: !!more.undone, can_undo: !more.undone, files: [{ path: 'src/retry.ts', added: 3, removed: 1, status: 'M' }] }];
      v.activity = more.activity ?? 'Done'; v.calls = []; return v; }), [W, blocks, more]).then(() => t.wait(200));
    const text = (s) => ({ kind: 'text', text: s, live: false }), verify = (ok, more = {}) => ({ kind: 'verify', cmd: 'npm test --silent', ok, secs: 1.4, round: 1, output: ok === false ? 'FAIL tests/retry.test.ts\nexpected 3, got 2' : '', ...more }), end = { kind: 'done' }, back = { kind: 'notice', text: '↻ sent the failure back to be fixed (round 1 of 2)', error: false };
    const whole = { fixes: 1, cost: 0.04, plan: false, secs: 27, estimate: false, basis: null };
    await put([text('Fixed.'), end, verify(true)]); check('passed: on the change card, no sum', /src\/retry\.ts \+3 −1 Checks passed npm test --silent 1\.4 s 1 file changed in this turn Review Undo/.test(await main()), (await main()).slice(-300));
    await put([text('Fixed.'), end, verify(null)], { activity: 'Verifying', no: true }); check('while it runs the live status says so, once', /running the checks/i.test(await main()) && !/Checking/.test(await main()), (await main()).slice(-300));
    await put([text('Fixed.'), end, verify(false), back, text('Now it is.'), end, verify(true, { whole })]); let s = await main();
    check('a failed round says it went back', /Checks failed, sent back to be fixed npm test --silent 1\.4 s Show output/.test(s), s.slice(-500)); check('the last card: the rounds and their sum', /1 file changed in this turn 1 fix round \$0\.04\d* and 27 s in all/.test(s), s.slice(-300));
    const show = t.p.getByRole('button', { name: 'Show output' }); same('one failure to look at', await show.count(), 1); check('its output waits', !/expected 3, got 2/.test(s)); await show.click(); await t.wait(100); check('its output', /FAIL tests\/retry\.test\.ts expected 3, got 2/.test(await main())); await t.p.getByRole('button', { name: 'Hide output' }).focus(); await t.k.press('Enter'); await t.wait(100); check('and shut with the keyboard', !/expected 3/.test(await main()));
    await put([text('Fixed.'), end, verify(false), back, text('Tried.'), end, verify(false, { whole })]); check('still failing after the rounds', /Checks still fail/.test(await main()));
    await put([text('Fixed.'), end, verify(true)], { undone: true }); check('undone: what passed was the change', /Checks passed, before the undo/.test(await main()), (await main()).slice(-300));
    await put([text('Fixed.'), end, verify(false, { stopped: true, output: '' })]); check('stopped is no failure', /Checks stopped npm test/.test(await main()) && !/fail/i.test((await main()).split('Checks stopped')[1]), (await main()).slice(-300));
    await put([text('Fixed.'), end, verify(false, { cannot_run: true, output: '' })]); check('no result', /Checks can't run here, not verified/.test(await main()));
    await put([text('Fixed.'), end, verify(false)], { no: true }); check('nothing changed: a card of its own', /Checks failed npm test --silent 1\.4 s Show output/.test(await main()));
    // elsewhere while its checks fail
    await t.core((w) => window.__core.change(w, (v) => { v.activity = 'Verifying'; return v; }), W); await t.list('Bump the TLS').click(); await t.wait(400); await t.core((w) => { window.__core.notes.length = 0; window.__core.change(w, (v) => { v.activity = 'Done'; return v; }); }, W); await t.wait(200);
    const notes = await t.core(() => window.__core.notes); check('out of sight: the notice says the checks fail', notes.length === 1 && /checks fail/.test(notes[0][0]), notes); check('and its row', /Checks fail/.test(await t.p.locator('aside a', { hasText: 'Fix the flaky retry test' }).first().innerText()));
    await t.done();
  },
  // a file another conversation in the folder may have written: said on its row, left out of what Undo says it put back
  // (Undo in one conversation deleted another's file; review 56)
  async shared(b) {
    for (const theme of ['light', 'dark']) {
      const t = await open(b, { theme, w: 1180 }), main = () => t.p.locator('main').innerText().then((s) => s.replace(/\s+/g, ' ')), row = (f) => t.p.locator('main [title$=": ' + f + '"]').locator('xpath=..');
      const put = (undone, own = true) => t.core(([undone, own]) => window.__core.change('retry test', (v) => { v.blocks = [{ kind: 'prompt', text: 'fix the retry test' }, { kind: 'text', text: 'Fixed.', live: false }, { kind: 'done', ok: true, stopped: false, secs: 12, turns: 2, cost: 0, usage: { input: 1, cache_write: 0, cache_read: 1, output: 1 }, run_cost: 0, run_usage: { input: 1, cache_write: 0, cache_read: 1, output: 1 }, model: 'claude-opus-5-5', plan: false, provider: null, price_m: null }];
        v.changes = [{ turn: 0, at_block: 2, undone, can_undo: !undone && own, can_redo: undone, files: [...(own ? [{ path: 'src/retry.ts', added: 3, removed: 1, status: 'M' }] : []), { path: 'src/generated/a-rather-long-name-of-a-file-to-see-what-gives.ts', added: 8, removed: 0, status: 'A', shared: true }] }]; v.activity = 'Done'; v.calls = []; return v; }), [undone, own]).then(() => t.wait(300));
      const long = 'src/generated/a-rather-long-name-of-a-file-to-see-what-gives.ts', struck = (f) => row(f).locator('.line-through').count();
      await put(false); check(`${theme}: whose it may be is on its row alone`, (await main()).match(/by this or another conversation/g)?.length === 1 && /by this or another conversation/.test(await row(long).innerText()), (await main()).slice(-300));
      check(`${theme}: and the row holds it`, await row(long).evaluate((e) => e.scrollWidth <= e.clientWidth && e.getBoundingClientRect().height < 48)); same('Undo is there', await t.p.locator('main').getByRole('button', { name: 'Undo', exact: true }).count(), 1);
      await put(true); same(`${theme}: undone, only this turn's own is struck through`, [await struck('src/retry.ts') > 0, await struck(long)], [true, 0]); check('and the snackbar counts it apart', /Undone: 1 file back as before that turn, 1 left alone/.test(await t.toasts()), await t.toasts());
      await put(false, false); same(`${theme}: none of it surely this turn's: no Undo`, await t.p.locator('main').getByRole('button', { name: 'Undo', exact: true }).count(), 0); await t.done();
    }
  },
  // a subagent's detail from a list scrolled down, and back to the same row
  async subagent(b) {
    const t = await open(b, { row: 'The upload e2e test', tab: /Subagents/, h: 560 }), s = t.p.locator('#tz-panel-subs'), box = s.locator('.overflow-y-auto').first(), top = () => box.evaluate((x) => x.scrollTop);
    await box.evaluate((x) => { x.scrollTop = 160; }); const was = await top(); check('the list is scrolled', was > 100, was);
    await s.getByRole('button', { name: /Check the CI runner limits/ }).click(); await t.wait(250); same('its detail from the top, the keyboard on Back', [await top(), await t.at()], [0, 'Subagents']);
    check('why it failed', /Failed after.*3 tries failed/s.test(await s.innerText()), await s.innerText());
    await t.k.press('Enter'); await t.wait(250); check('back: the same row, where it was', (await top()) === was && /^Check the CI runner/.test(await t.at()), [await top(), was, await t.at()]);
    // one opened from the pill over the box: Back goes to its own row, not to the one before
    await t.core(() => { document.querySelector('#tz-panel-subs .overflow-y-auto').scrollTop = 0; });
    // (on one ground the pill is put away beside an open Subagents tab: there, from the list)
    const from = await t.core(() => !!document.querySelector('[data-quiet]')) ? s : t.p.getByRole('dialog', { name: 'Subagents since your last message' }), pill = t.p.locator('main button[aria-haspopup=dialog]', { hasText: /running/ });
    if (from === s) same('no pill beside the tab that says it', await pill.isVisible(), false); else { await pill.click(); await t.wait(200); }
    await from.getByRole('button', { name: /Run the e2e suite|Review the diff/ }).last().click(); await t.wait(250); const title = await s.locator('h3').innerText();
    await s.getByRole('button', { name: 'Subagents', exact: true }).click(); await t.wait(250); check('back from another: that one\'s row', (await t.at()).startsWith(title.slice(0, 30)) && !title.startsWith('Check the CI'), [title, await t.at()]);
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
  console.log(`${engine}: ${results.length - bad}/${results.length} work checks`);
  process.exit(bad ? 1 : 0);
})();
