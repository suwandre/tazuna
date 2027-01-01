// The message box's rules (design review 30) on a built desktop with the fixture bridge: what is dropped, picked and pasted
// lands in the right box in its order, every change can be taken back, and no menu lies on what it is for, at every size.
// No model is needed; about 20 seconds an engine.
//   PW=playwright ENGINE=webkit node review/composer.cjs http://127.0.0.1:1420
const fs = require('node:fs'), path = require('node:path');
const url = process.argv[2], engine = process.env.ENGINE || 'chromium', only = process.env.ONLY ? process.env.ONLY.split(',') : null;
const results = [];
const check = (name, pass, detail = '') => { results.push(!!pass); if (!pass) console.log(`FAIL ${engine}: ${name}: ${typeof detail === 'string' ? detail : JSON.stringify(detail)}`); };
const same = (name, got, want) => check(name, JSON.stringify(got) === JSON.stringify(want), `${JSON.stringify(got)}, wanted ${JSON.stringify(want)}`);

// the system's side of it: `__saves` how long each pasted image takes (or "fail"), `__pick` the file window's answer,
// `__copied` the files copied in Finder, `__drag` something dragged over the window
const system = `(() => { const T = window.__TAURI_INTERNALS__, inv = T.invoke.bind(T); let k = 0; window.__saves = []; window.__sent = [];
  T.invoke = async (cmd, args, o) => {
    if (cmd === "paste_image") { const n = ++k, s = window.__saves[n - 1] ?? 0; window.__sent.push([o?.headers?.["x-ext"], ...args.slice(0, 4)]); await new Promise((r) => setTimeout(r, s === "fail" ? 20 : s)); if (s === "fail") throw "no room"; return "/tmp/paste-" + n + ".png"; }
    if (cmd === "pick_files" && window.__pick) { await new Promise((r) => setTimeout(r, window.__pick.ms)); return window.__pick.files; }
    if (cmd === "copied_files") return window.__copied ?? [];
    if (cmd === "send") (window.__went ??= []).push(args.text);
    return inv(cmd, args, o); };
  window.__drag = (type, paths = []) => T.emit("tauri://drag-" + type, { paths, position: { x: 600, y: 400 } }); })()`;

async function open(browser, { w = 1440, h = 900, store = {} } = {}) {
  const context = await browser.newContext({ viewport: { width: w, height: h }, userAgent: 'Mozilla/5.0 (X11; Linux x86_64) Chrome/140' });
  await context.addInitScript(fs.readFileSync(path.join(__dirname, 'mock.js'), 'utf8')); await context.addInitScript(system);
  const p = await context.newPage(), errors = []; p.setDefaultTimeout(6000); p.on('pageerror', (e) => errors.push(String(e).split('\n')[0]));
  await p.goto(url); await p.evaluate((s) => { localStorage.setItem('tazuna.setup', '1'); for (const k in s) localStorage.setItem(k, s[k]); }, store); await p.reload(); await p.waitForTimeout(900);
  const box = p.locator('textarea[aria-label="Message"]'), wait = (ms) => p.waitForTimeout(ms), k = p.keyboard;
  return { p, context, box, wait, k, errors,
    text: () => box.inputValue(), focused: () => box.evaluate((e) => document.activeElement === e),
    // (how far the box is from showing its caret, which is at the end)
    unseen: () => box.evaluate((e) => (e.selectionStart === e.value.length ? Math.round(e.scrollHeight - e.clientHeight - e.scrollTop) : -1)),
    chips: () => p.evaluate(() => [...document.querySelectorAll('[role=group][aria-label$="attachments"] > span')].map((e) => e.innerText.split('\n')[0])),
    toasts: () => p.evaluate(() => [...document.querySelectorAll('[role=alert],[role=status]')].map((e) => e.innerText.replace(/\s*\n\s*/g, ' ')).filter(Boolean).join(' | ')),
    put: (t) => p.evaluate((t) => { const e = document.querySelector('textarea[aria-label="Message"]'); e.focus(); document.execCommand('insertText', false, t); }, t),
    go: async (t) => { await p.locator('aside a', { hasText: t }).first().click(); await wait(700); },
    // [name, type, contents as numbers or a size]
    paste: (files, text) => p.evaluate(([files, text]) => { const d = new DataTransfer();
      for (const [name, type, data = [137, 80, 78, 71]] of files) d.items.add(new File([new Uint8Array(data)], name, { type }));
      if (text) d.setData('text/plain', text);
      const e = new ClipboardEvent('paste', { clipboardData: d, bubbles: true, cancelable: true }); document.querySelector('textarea[aria-label="Message"]').dispatchEvent(e); return e.defaultPrevented; }, [files, text]),
    undo: async () => { await k.press('ControlOrMeta+z'); await wait(60); }, redo: async () => { await k.press('ControlOrMeta+Shift+z'); await wait(60); } };
}

const parts = {
  async drag(t) {
    const over = () => t.p.getByText('Drop files or images to attach').count(), drag = async (...a) => { await t.p.evaluate((a) => window.__drag(...a), a); await t.wait(120); };
    await drag('enter', []); await drag('over'); same('a sentence dragged over the window is no file', await over(), 0);
    await drag('drop', []); check('dropped, it says why nothing came', (await t.toasts()).includes('Only files can be dropped here'), await t.toasts());
    await drag('enter', ['/a/one.png']); await drag('over'); same('files dragged over the window', await over(), 1);
    await t.p.evaluate(() => document.activeElement.blur()); await drag('drop', ['/a/one.png', '/a/folder', '/a/two.pdf']);
    same('dropped, in their order', await t.chips(), ['one.png', 'folder', 'two.pdf']); same('and nothing hangs over the page', await over(), 0); check('and the box has the keyboard', await t.focused());
    await t.k.press('Control+,'); await t.wait(500); await drag('enter', ['/a/hidden.png']); same('nothing to drop on under Settings', await over(), 0);
    await drag('drop', ['/a/hidden.png']); await t.k.press('Escape'); await t.wait(400); same('a drop there does not go into the box behind', (await t.chips()).length, 3);
  },
  // a command with words after it: its page opens and the words stay, a switch goes to the core with its value, and none of
  // them is a message for the model (`/login KEY` was one until 0.37.0)
  async commands(t) {
    const went = () => t.p.evaluate(() => (window.__went ?? []).splice(0)), enter = async (s) => { await t.box.fill(s); await t.k.press('Escape'); await t.k.press('Enter'); await t.wait(450); };
    const page = () => t.p.evaluate(() => document.querySelector('[role=dialog] [role=tab][aria-selected=true], [role=dialog] nav [aria-current]')?.innerText.trim() ?? null), shut = async () => { await t.k.press('Escape'); await t.wait(350); };
    for (const [line, tab] of [['/login sk-test-1', 'Providers'], ['/mcp add files npx x', 'Tools & plugins'], ['/data any', 'Privacy & spend']]) {
      await enter(line); same(`${line}: its page`, await page(), tab); same(`${line}: no message`, await went(), []); await shut(); same(`${line}: the words stay`, await t.text(), line);
    }
    await enter('/subagents'); same('a name alone opens the settings', [await page(), await went()], ['Models by job', []]); await shut(); same('and leaves the box empty', await t.text(), '');
    await enter('/resume grey cat'); same('/resume and words: the search has them', await t.p.locator('[role=dialog] input, [role=combobox]').first().inputValue(), 'grey cat'); same('and no message', await went(), []); await shut();
    await enter('/model opus'); check('/model and words: the picker', (await t.p.getByPlaceholder(/model/i).count()) > 0); same('and no message', await went(), []); await shut();
    await enter('/subagents auto'); same('a switch and its value goes to the core', await went(), ['/subagents auto']); same('and leaves the box', await t.text(), '');
  },
  async pick(t) {
    const pick = async (ms, file) => { await t.p.evaluate((x) => { window.__pick = x; }, { ms, files: [file] }); await t.p.getByTitle(/^Attach files/).click(); };
    await pick(600, '/a/late.png'); await t.wait(100); await t.go('Names for a grey cat'); await t.wait(700); same('files picked for another conversation stay out of this one', await t.chips(), []);
    await t.k.press('Control+n'); await t.wait(700); same('and are in the box they were picked for', await t.chips(), ['late.png']);
    await pick(30, '/a/now.png'); await t.wait(300); same('picked files are attached', await t.chips(), ['late.png', 'now.png']); check('and the box has the keyboard', await t.focused());
  },
  async paste(t) {
    const img = (n) => [n, 'image/png'];
    await t.box.fill('look'); await t.p.evaluate(() => { window.__saves = [250, 'fail', 30, 120]; });
    await t.paste(['a.png', 'b.png', 'c.png', 'd.png'].map(img)); await t.wait(500);
    same('images saved out of order keep theirs, one failing', await t.chips(), ['paste-1.png', 'paste-3.png', 'paste-4.png']); check('the one that failed is named', (await t.toasts()).includes('Could not attach b.png.'), await t.toasts());
    await t.p.evaluate(() => { window.__copied = ['/a/plan.pdf', '/b/plan.pdf', '/a/notes.txt']; });
    same('files copied together do not come as text', await t.paste([['plan.pdf', 'application/pdf'], img('shot.png'), ['notes.txt', 'text/plain'], ['plan.pdf', 'application/pdf']], 'plan.pdf\nshot.png'), true); await t.wait(300);
    same('all kinds are attached, in their order', (await t.chips()).slice(3), ['plan.pdf', 'paste-5.png', 'notes.txt', 'plan.pdf']); same('the message is as it was', await t.text(), 'look');
    await t.paste([['gone.zip', 'application/zip'], ['gone.tar', 'application/x-tar'], img('big.png')]); await t.wait(200); check('what could not come is counted and named', (await t.toasts()).includes('Could not attach 2 of 3 files: gone.zip, gone.tar.'), await t.toasts());
    await t.p.evaluate(() => { window.__sent = []; }); await t.paste([['huge.png', 'image/png', (20 << 20) + 1]]); await t.wait(300);
    check('an image too large says so and is not sent on', (await t.toasts()).includes('Could not attach huge.png. An image can be up to 20 MB.') && !(await t.p.evaluate(() => window.__sent.length)), await t.toasts());
    await t.p.evaluate(() => { window.__copied = ['/a/logo.svg']; }); await t.paste([['logo.svg', 'image/svg+xml']]); await t.wait(200); same('an SVG goes by its path', [(await t.chips()).pop(), await t.p.evaluate(() => window.__sent.length)], ['logo.svg', 0]);
    // a TIFF of 1 x 1: WebKit reads it (macOS), and a picture the models take goes out; Chromium does not, and it goes by its path
    const tiff = [73, 73, 42, 0, 8, 0, 0, 0, 8, 0, ...[[256, 3, 1, 1], [257, 3, 1, 1], [258, 3, 1, 8], [259, 3, 1, 1], [262, 3, 1, 1], [273, 4, 1, 110], [278, 3, 1, 1], [279, 4, 1, 1]].flatMap(([tag, type, n, v]) => [tag & 255, tag >> 8, type, 0, n, 0, 0, 0, v, 0, 0, 0]), 0, 0, 0, 0, 128];
    await t.p.evaluate(() => { window.__copied = ['/a/scan.tiff']; }); await t.paste([['scan.tiff', 'image/tiff', tiff]]); await t.wait(400);
    const sent = await t.p.evaluate(() => window.__sent), last = (await t.chips()).pop();
    check('an image the models do not take becomes one they do, or goes by its path', sent.length ? sent[0].join() === 'png,137,80,78,71' : last === 'scan.tiff', { sent, last });
  },
  async undo(t) {
    const line = 'Look at @src/retry.ts and @src/gateway.ts please', seq = async (f) => { const all = []; for (let i = 0; i < 5; i++) { await f(); all.push(await t.text()); } return all; };
    await t.box.click(); await t.k.type('Look at @ret'); await t.wait(400); await t.k.press('Tab'); await t.wait(80); await t.k.type('and @gat'); await t.wait(300); await t.k.press('Tab'); await t.wait(80); await t.k.type('please');
    same('two names completed', await t.text(), line);
    const steps = ['Look at @src/retry.ts and @src/gateway.ts ', 'Look at @src/retry.ts and @gat', 'Look at @src/retry.ts ', 'Look at @ret', ''];
    same('undo goes back a step at a time', await seq(t.undo), steps); same('redo comes back the same way', await seq(t.redo), [...steps.slice(0, 4).reverse(), line]);
    // (the Mac's Edit menu; Chromium has none, and hands a script's undo to nobody)
    if (engine === 'webkit') await t.p.evaluate(() => document.execCommand('undo')); else await t.undo();
    await t.wait(80); same("the Edit menu's Undo is the same one, a step at a time", await t.text(), steps[0]);
    await t.p.evaluate(() => window.__drag('drop', ['/a/one.png', '/a/two.png'])); await t.wait(150); await t.p.getByRole('button', { name: 'Remove one.png' }).click(); await t.wait(100);
    same('an attachment taken off', await t.chips(), ['two.png']); check('and the box has the keyboard', await t.focused());
    await t.undo(); same('is put back by undo', await t.chips(), ['one.png', 'two.png']); await t.undo(); same('and the drop itself undone', [await t.chips(), await t.text()], [[], steps[0]]);
    await t.box.fill(''); await t.k.type('a first message'); await t.k.press('Enter'); await t.wait(1200); await t.undo(); same('a sent message leaves nothing behind', await t.text(), '');
  },
  async long(t) {
    const lines = Array.from({ length: 60 }, (_, i) => `line ${i + 1}`).join('\n');
    await t.p.evaluate((l) => localStorage.setItem('tazuna.prompt-history', JSON.stringify(['older', l])), lines); await t.box.click(); await t.k.press('ArrowUp'); await t.wait(150);
    same('a long prompt recalled shows its end, where the caret is', [await t.text() === lines, await t.unseen()], [true, 0]);
    await t.k.type(' @ret'); await t.wait(350); await t.k.press('Tab'); await t.wait(150); same('and a name completed there', await t.unseen(), 0);
    await t.k.type(' @re'); await t.wait(500); await t.p.reload(); await t.wait(1200); same('so does a draft after a restart', await t.unseen(), 0); same('with no menu of its own', await t.p.locator('#tz-complete').count(), 0);
    await t.box.fill(''); await t.put('y'.repeat(400_000)); await t.k.press('Enter'); await t.wait(1000); check('a log sent whole is not kept in the history', (await t.p.evaluate(() => localStorage.getItem('tazuna.prompt-history').length)) < 20_000);
  },
  async full(t) {
    await t.p.evaluate(() => { let at = ''; for (let n = 1 << 22; n >= 1024; n >>= 1) try { localStorage.setItem('filler', at + 'x'.repeat(n)); at += 'x'.repeat(n); } catch { /* as much as fits */ } });
    await t.put('0123456789 log line\n'.repeat(400)); await t.wait(500); await t.k.type('!'); await t.wait(200);
    same('a text the storage has no room for stays in the box', (await t.text()).length, 8001); check('and it says that it is not kept', (await t.toasts()).includes('too much text to keep a copy of'), await t.toasts());
  },
  async pills(t) {
    const menus = () => t.p.locator('[role=menu]:not(.tz-out), [role=dialog][aria-label="Model and effort"]:not(.tz-out)').count();
    for (const title of [/^Where it runs/, /^Permission mode/, /^Model and effort$/]) { const pill = t.p.getByTitle(title).first(); await pill.click(); await t.wait(250); const up = await menus(); await pill.click(); await t.wait(350); same(`${title}: a second click shuts its menu`, [up, await menus()], [1, 0]); }
  },
  async range(t) {
    for (const [w, h] of [[768, 480], [960, 600], [1440, 900]]) {
      await t.p.setViewportSize({ width: w, height: h }); await t.k.press('Control+Shift+U'); await t.wait(800);
      const button = t.p.locator('[role=dialog] button[aria-haspopup=menu]').first(); await button.scrollIntoViewIfNeeded(); await button.click(); await t.wait(350);
      const m = await t.p.locator('[role=menu]:not(.tz-out)').boundingBox(), b = await button.boundingBox();
      check(`${w} x ${h}: Usage's range opens beside its button`, (m.y >= b.y + b.height || m.y + m.height <= b.y) && m.y >= 0 && m.y + m.height <= h, { m, b }); await t.k.press('Escape'); await t.wait(200); await t.k.press('Escape'); await t.wait(400);
    }
  },
};

/** Every menu on the box, on the start page and in a conversation, with nothing written and with 60 lines. */
async function menus(browser, w, h) {
  const t = await open(browser, { w, h }), lines = Array.from({ length: 60 }, (_, i) => `line ${i + 1}`).join('\n');
  // (768 x 480 is the smallest window at the largest text size)
  if (w === 768) await t.p.evaluate(() => document.documentElement.style.setProperty('--tz-z', '1.25'));
  const at = () => t.p.evaluate(() => { const r = (e) => { const b = e.getBoundingClientRect(); return { x: b.x, y: b.y, r: b.right, b: b.bottom }; }, up = [...document.querySelectorAll('.tz-pop:not(.tz-out):not([data-side]):not([data-panel])')], button = document.querySelector('[aria-expanded=true][aria-haspopup]'), box = document.querySelector('textarea[aria-label=Message]'), q = r(box);
    return { up: up.map(r), button: button && r(button), line: q.b - q.y > 60 ? q.b - 24 : q.y + 12, w: innerWidth, h: innerHeight }; });
  const apart = (a, b) => a.r <= b.x + 1 || a.x >= b.r - 1 || a.b <= b.y + 1 || a.y >= b.b - 1;
  for (const place of ['start', 'chat']) for (const long of [false, true]) {
    const name = `${w} x ${h}, ${place}${long ? ', a long draft' : ''}`;
    if (place === 'chat' && !long) { const row = t.p.locator('aside a', { hasText: 'Speed up the CI build' }).first(); if (!(await row.isVisible())) { await t.p.getByRole('button', { name: 'Conversations' }).first().click(); await t.wait(400); } await row.click(); await t.wait(800); }
    await t.box.click(); await t.box.fill(''); if (long) await t.put(lines); await t.wait(150);
    for (const [pill, title] of [['where', /^Where it runs/], ['mode', /^Permission mode/], ['model', /^Model and effort$/]]) {
      const l = t.p.getByTitle(title).first(); if (!(await l.count()) || !(await l.isEnabled())) continue;
      await l.click(); await t.wait(330); const s = await at(), m = s.up[0]; await t.k.press('Escape'); await t.wait(160);
      check(`${name}: one ${pill} menu, inside the window`, s.up.length === 1 && m.x >= 0 && m.y >= 0 && m.r <= s.w && m.b <= s.h, s);
      if (pill === 'model') check(`${name}: the picker is tall enough to pick from`, m && m.b - m.y >= 260, s);
      if (pill !== 'model') check(`${name}: the ${pill} menu lines up with its button`, m && Math.abs(m.x - s.button.x) <= 1, s);
      if (h >= 600) check(`${name}: the ${pill} menu leaves its button free`, m && apart(m, s.button), s);
    }
    await t.box.click(); await t.k.press('ControlOrMeta+ArrowDown'); await t.k.type(long ? ' @re' : '/'); await t.wait(380);
    const s = await at(), m = s.up[0]; check(`${name}: completions stay off the line being typed, three rows or more`, s.up.length === 1 && (m.b <= s.line || m.y >= s.line) && m.b - m.y >= 110 && m.y >= 0 && m.b <= s.h, s);
    if (long) { await t.k.press('Escape'); await t.wait(150); continue; }
    await t.p.getByTitle(/^Permission mode/).first().click(); await t.wait(330); same(`${name}: a pill's menu takes the place of the completions`, (await at()).up.length, 1); await t.k.press('Escape'); await t.wait(160);
  }
  same(`${w} x ${h}: no page errors`, t.errors, []); await t.context.close();
}

(async () => {
  if (!url) throw new Error('usage: node review/composer.cjs URL');
  const browser = require('./tiles.cjs')(await require(process.env.PW || 'playwright')[engine].launch(), check), jobs = [];
  for (const [name, run] of Object.entries(parts)) if (!only || only.includes(name)) jobs.push((async () => { const t = await open(browser); try { await run(t); } catch (e) { check(`${name} ran to its end`, false, String(e).split('\n')[0]); } same(`${name}: no page errors`, t.errors, []); await t.context.close(); })());
  if (!only || only.includes('menus')) for (const [w, h] of [[768, 480], [960, 600], [960, 760], [1100, 700], [1440, 900]]) jobs.push(menus(browser, w, h).catch((e) => check(`menus at ${w} x ${h} ran to their end`, false, String(e).split('\n')[0])));
  try { await Promise.all(jobs); } finally { await browser.close(); }
  console.log(`${results.filter(Boolean).length}/${results.length} checks passed`);
  if (results.some((r) => !r)) process.exitCode = 1;
})().catch((e) => { console.error(e); process.exitCode = 1; });
