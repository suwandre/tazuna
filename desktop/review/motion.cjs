// Motion (design review 37) on a built desktop, frame by frame: what moves while nothing happens, while a tool runs and under
// a dialog; the sidebar's rows when conversations change in quick succession; a reply's end; what comes and how it goes;
// copies; errors; hovers; and all of it with reduced motion. No model is needed; under a minute an engine.
//   PW=playwright ENGINE=webkit node review/motion.cjs http://127.0.0.1:1420
const fs = require('node:fs'), path = require('node:path');
const url = process.argv[2], engine = process.env.ENGINE || 'chromium', only = process.env.ONLY ? process.env.ONLY.split(',') : null;
const { AsyncLocalStorage } = require('node:async_hooks'), mine = new AsyncLocalStorage(); // each part's own results: two run at a time
const check = (name, pass, detail = '') => { mine.getStore().push([!!pass, `${name}: ${typeof detail === 'string' ? detail : JSON.stringify(detail)}`]); };
const same = (name, got, want) => check(name, JSON.stringify(got) === JSON.stringify(want), `${JSON.stringify(got)}, wanted ${JSON.stringify(want)}`);
const RETRY = 'The retry test fails', LOGGER = 'Make the request logger';

// every timer and frame asked for is counted; the core's views are kept, to be changed; the clipboard is a stand-in
const count = `(() => { const c = window.__count = { frames: 0, timers: 0, changes: 0 }, raf = requestAnimationFrame, si = setInterval, st = setTimeout;
  window.__raf = raf.bind(window); window.requestAnimationFrame = (f) => raf((t) => { c.frames++; f(t); });
  window.setInterval = (f, ms, ...a) => si(() => { c.timers++; f(); }, ms, ...a); window.setTimeout = (f, ms, ...a) => st(() => { c.timers++; typeof f === "function" && f(...a); }, ms);
  addEventListener("DOMContentLoaded", () => new MutationObserver((l) => { c.changes += l.length; }).observe(document, { subtree: true, childList: true, attributes: true, characterData: true })); })()`;
const core = `(() => {
  const T = window.__TAURI_INTERNALS__, emit = T.emit.bind(T), S = window.__core = { views: {}, clip: [], no: false };
  T.emit = (ev, p) => { if (ev === "tazuna-view" && p?.msg?.type === "view") S.views[p.tid] = p.msg; return emit(ev, p); };
  Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText: async (t) => { if (S.no) throw new Error("denied"); S.clip.push(t); }, readText: async () => "" } });
  document.execCommand = ((was) => (c, ...a) => (c === "copy" ? !S.no : was(c, ...a)))(document.execCommand.bind(document));
  const u = { input: 1, cache_write: 0, cache_read: 1, output: 1 };
  const ended = (ok, secs = 12) => ({ kind: "done", ok, stopped: false, secs, turns: 2, cost: 0.05, usage: u, run_cost: 0.01, run_usage: u, model: "claude-opus-5-5", plan: false, provider: null, price_m: null });
  S.change = (words, f) => { const [tid, v] = Object.entries(S.views).filter(([, v]) => v.blocks.some((b) => b.kind === "prompt" && b.text.includes(words))).pop(); const n = structuredClone(v); f(n, n.blocks.findLastIndex((b) => b.kind === "prompt")); n.from = 0; T.emit("tazuna-view", { tid, msg: n }); };
  const run = { kind: "tool", id: "z", name: "Bash", input: { command: "npm test" }, result: null, error: false, secs: 1, running: true };
  S.work = (w) => S.change(w, (v, last) => { v.activity = "Tool"; v.asking = null; v.blocks = v.blocks.filter((b, i) => i <= last || (b.kind !== "done" && b.id !== "z")).concat(run); });
  S.end = (w, { ok = true, text = "The suite passes: 42 tests, none skipped." } = {}) => S.change(w, (v) => { v.activity = "Done"; v.asking = null; v.blocks = v.blocks.map((b) => ({ ...b, running: false, ...(b.running ? { result: "ok" } : {}) }));
    v.blocks.push(ok ? { kind: "text", text, live: false } : { kind: "notice", text: "The provider refused the request: overloaded (529)", error: true }, ended(ok)); });
  S.ask = (w) => S.change(w, (v) => { v.asking = { tool: "Bash", what: "git push", note: "", once: false, queued: 0 }; });
  S.answered = (w) => S.change(w, (v) => { v.asking = null; });
  S.long = (w, done) => S.change(w, (v, last) => { v.blocks = v.blocks.slice(0, last + 1);
    for (let i = 0; i < 14; i++) v.blocks.push({ kind: "tool", id: "L" + i, name: i % 3 ? "Read" : "Bash", input: i % 3 ? { file_path: "src/f" + i + ".ts" } : { command: "npm test -- " + i }, result: "ok", error: false, secs: 1, running: false });
    v.blocks.push({ kind: "text", live: !done, text: Array.from({ length: 14 }, (_, i) => "Paragraph " + (i + 1) + ". The backoff starts at 80 ms with up to 25% jitter, so on a slow runner the second attempt lands after the wait and the assertion sees one call instead of two.").join("\\n\\n") });
    v.activity = done ? "Done" : "Writing"; if (done) v.blocks.push(ended(true, 52)); });
  // what each frame paints, for ms. Read in the frame, in a new ResizeObserver's first call: it comes after the page's own
  // observers have put things right. Before them, or in a task after the frame, a busy machine shows places never painted
  // (Chromium moves an animation's clock on between frames: up to 108 px)
  window.__film = (sels, ms) => new Promise((r) => { const t0 = performance.now(), out = [];
    const f = () => { const t = performance.now() - t0; out.push({ t: Math.round(t), ...Object.fromEntries(Object.entries(sels).map(([k, [sel, words, id]]) => [k, [...document.querySelectorAll(sel)].filter((e) => !words || e.textContent.includes(words)).map((e) => { let o = 1; for (let x = e; x; x = x.parentElement) o *= +getComputedStyle(x).opacity; const b = e.getBoundingClientRect(); return { id: id ? e.getAttribute(id) ?? e.dataset.slide : "", top: Math.round(b.top * 10) / 10, h: Math.round(b.height * 10) / 10, x: Math.round(b.left), o: Math.round(o * 100) / 100, out: e.classList.contains("tz-out") }; })])) }); if (t < ms) __raf(() => { const ro = new ResizeObserver(() => { ro.disconnect(); f(); }); ro.observe(document.documentElement); }); else r(out); };
    f(); });
  window.__moving = () => document.getAnimations().filter((a) => a.playState === "running" && a.effect?.target?.isConnected).map((a) => (a.animationName ?? a.transitionProperty ?? a.id ?? "web") + (a.effect.getTiming().iterations === Infinity ? " for ever" : ""));
})()`;

async function open(browser, { rows = [RETRY], w = 1440, h = 900, reduced = false, init } = {}) {
  const context = await browser.newContext({ viewport: { width: w, height: h }, colorScheme: 'light', reducedMotion: reduced ? 'reduce' : 'no-preference' });
  for (const s of [count, init, fs.readFileSync(path.join(__dirname, 'mock.js'), 'utf8'), core].filter(Boolean)) await context.addInitScript(s);
  const p = await context.newPage(), errors = []; p.setDefaultTimeout(5000);
  p.on('pageerror', (e) => errors.push(String(e).split('\n')[0])); p.on('console', (m) => { if (m.type() === 'error' && !/Failed to load resource/.test(m.text())) errors.push(m.text().slice(0, 300)); });
  await p.goto(url);
  const wait = (ms = 120) => p.waitForTimeout(ms), titles = { [RETRY]: 'Fix the flaky retry test', [LOGGER]: 'Make the request logger', tls: 'Bump the TLS library' };
  await wait(350); for (const r of rows) { await p.locator(`aside a[title^="${titles[r] ?? r}"]`).first().click(); await wait(300); }
  await p.mouse.move(700, 5);
  const t = { p, wait, k: p.keyboard, core: (f, a) => p.evaluate(f, a), moving: () => p.evaluate(() => __moving()),
    film: async (sels, ms, act) => { const f = p.evaluate(([s, ms]) => __film(s, ms), [sels, ms]); await act(); return f; },
    key: (k) => p.keyboard.press(`${engine === 'webkit' ? 'Meta' : 'Control'}+${k}`),
    settings: async () => { await t.key(','); await wait(100); if (!await p.getByRole('dialog', { name: 'Settings' }).count()) await p.locator('aside button', { hasText: 'Settings' }).click(); },
    toasts: () => p.evaluate(() => [...document.querySelectorAll('.tz-float[role]')].map((x) => x.innerText.trim()).filter(Boolean)),
    done: async () => { check('no page errors', !errors.length, errors.slice(0, 3)); await context.close(); } };
  return t;
}
// the biggest step between two frames of what `key` found under each id, `inside` a stretch of the window. A step over a
// dropped frame is two steps
const step = (film, key, [from, to] = [0, 1e4]) => { let most = { d: 0 }; for (let i = 1; i < film.length; i++) for (const e of film[i][key]) { const was = film[i - 1][key].find((x) => x.id === e.id); if (!was || was.top < from || e.top < from || was.top > to || e.top > to) continue;
  const d = Math.abs(e.top - was.top) / Math.max(1, (film[i].t - film[i - 1].t) / 17); if (d > most.d) most = { d: Math.round(d * 10) / 10, id: e.id, at: film[i].t }; } return most; };

const tests = {
  // nothing happens: not a frame, a timer or a change, at the start and with a conversation open; a cold cache is not watched
  async idle(b) {
    for (const [what, rows, cache] of [['the start', [], 0], ['a finished conversation', [LOGGER], 0], ['with a warm cache', [LOGGER], 600_000], ['with a cold cache', [LOGGER], -60_000]]) {
      const t = await open(b, { rows });
      if (cache) await t.core(([w, ms]) => __core.change(w, (v) => { v.cache = { ttl_ms: 3_600_000, warm_until: Date.now() + ms, rebuild: 9000, rebuild_usd: 0.02, plan: false }; }), [LOGGER, cache]);
      await t.wait(1600); await t.core(() => { Object.assign(__count, { frames: 0, timers: 0, changes: 0 }); }); await t.wait(1500);
      same(`${what}: at rest`, { ...await t.core(() => __count), moving: await t.moving() }, { frames: 0, timers: 0, changes: 0, moving: [] });
      await t.done();
    }
  },
  // a tool runs: what turns and shimmers; the sweeps in steps; under a dialog all of it waits, under two as well, and goes
  // on after them; the dialog's own goes on
  async working(b) {
    const t = await open(b), names = async () => [...new Set(await t.moving())].sort(), all = ['spin for ever', 'tz-mark-crown for ever', 'tz-mark-first for ever', 'tz-mark-hook for ever', 'tz-mark-pulse for ever', 'tz-mark-second for ever', 'tz-shimmer for ever', 'tz-sweep for ever'];
    await t.wait(300); same('what moves', await names(), all);
    const timing = await t.core(() => ['.tz-live', '.tz-shimmer'].map((s) => { const c = getComputedStyle(document.querySelector(s)); return parseFloat(c.animationDuration) / +/steps\((\d+)/.exec(c.animationTimingFunction)[1]; }));
    check('the sweeps paint 20 times a second', timing.every((s) => Math.abs(s - 0.05) < 0.001), timing);
    await t.settings(); await t.wait(500); same('under Settings: nothing', await names(), []);
    await t.core(() => { const s = document.createElement('i'); s.className = 'animate-spin'; s.id = 'own'; document.querySelector('[aria-modal=true]').append(s); }); same('its own goes on', await names(), ['spin for ever']);
    await t.core(() => document.querySelector('#own').remove());
    await t.k.press('Escape'); await t.wait(350); same('and all of it after', await names(), all);
    await t.key('k'); await t.wait(300); same('under the palette', await names(), []); await t.k.press('Escape'); await t.wait(300); same('after it', await names(), all);
    // a menu is no page over it
    await t.p.locator('.tz-pill').first().click(); await t.wait(250); same('beside a menu it goes on', await names(), all); await t.k.press('Escape');
    await t.done();
  },
  // a step that waits for your answer has not started: nothing turns, its dot is the sidebar's
  async waits(b) {
    const t = await open(b, { rows: ['tls'] }); await t.wait(200);
    const row = t.p.locator('main button', { hasText: 'waits for you' }).first();
    same('nothing turns in it', await row.locator('.animate-spin').count(), 0); same('its dot', await row.locator('span.bg-warn').count(), 1);
    same('the whole window: only what other conversations do', (await t.moving()).filter((x) => /shimmer|sweep|crown/.test(x)), []);
    await t.done();
  },
  // the sidebar: one change slides rows and headings together; six in 420 ms never jump; nor does a list scrolled down, nor
  // one whose folder was unfolded since; a heading that comes fades in
  async rows(b) {
    const t = await open(b, { rows: [LOGGER, RETRY], h: 1040 }), rows = { row: ['aside [data-flip], aside [data-slide]', '', 'data-flip'] }, box = await t.core(() => { const r = document.querySelector('aside .tz-edges').getBoundingClientRect(); return [r.top, r.bottom - 40]; });
    let f = await t.film(rows, 450, () => t.core((w) => __core.end(w), RETRY)); const one = step(f, 'row', box), tops = (x) => Object.fromEntries(x.row.map((r) => [r.id, r.top])), from = tops(f[0]), to = tops(f.at(-1)), most = Math.max(one.d, 27) * 1.35 + 2; // (27: one change at 60 frames a second)
    const at = (i, id) => f[i]?.row.find((x) => x.id === id)?.top, mid = f.findIndex((x) => x.t > 60);
    check('a row moves over several frames', one.d > 3 && one.d < 45, one);
    check('its heading with it', Math.abs(at(0, 'Today') - at(f.length - 1, 'Today')) > 20 && Math.abs(at(mid, 'Today') - at(f.length - 1, 'Today')) > 1, [at(0, 'Today'), at(mid, 'Today'), at(f.length - 1, 'Today')]);
    f = await t.film(rows, 900, () => t.core(async (w) => { for (let i = 0; i < 6; i++) { i % 2 ? __core.end(w) : __core.work(w); await new Promise((r) => setTimeout(r, 70)); } }, RETRY)); const six = step(f, 'row', box);
    check('six changes in 420 ms: no step bigger than one change makes', six.d <= most, { one, six });
    // (each change turns it round after 70 of its 200 ms: at the far end it was thrown there)
    const thrown = f.flatMap((x) => x.row).filter((r) => Math.max(from[r.id], to[r.id]) < box[1] && Math.abs(from[r.id] - to[r.id]) > 20 && Math.abs(r.top - from[r.id]) < 5); check('each goes on from where it is', !thrown.length, thrown.slice(0, 4));
    check('all at rest after', f.at(-1).row.every((x) => x.o === 1 || x.top > box[1]) && step(f.slice(-4), 'row', box).d < 0.6, step(f.slice(-4), 'row', box));
    // the conversation that changes is in sight all the way, over the rows and the heading it passes: down, up, and turned round
    // on the way (from the list's top, where it comes second under Today and the others go further than it does)
    await t.p.locator('aside .tz-edges').evaluate((e) => { e.scrollTop = 0; }); await t.wait(200);
    const under = await t.core(async (w) => { const S = __core, id = 'p1', bad = []; let n = 0; const look = (how, ms) => new Promise((r) => { const t0 = performance.now(), f = () => { const e = document.querySelector(`aside [data-flip="${id}"]`), b = e.getBoundingClientRect(); n++;
        for (const y of [b.top + 6, b.top + b.height / 2, b.bottom - 6]) { const hit = document.elementFromPoint(b.left + 40, y); if (!e.contains(hit)) bad.push([how, Math.round(performance.now() - t0), Math.round(y - b.top), hit?.closest('[data-flip], [data-slide]')?.textContent.slice(0, 20)]); }
        performance.now() - t0 < ms ? __raf(f) : r(); }; __raf(f); });
      S.work(w); await look('up', 300); S.end(w); await look('down', 300); S.work(w); await look('up again', 80); S.end(w); await look('turned round', 80); S.work(w); await look('and again', 300); S.end(w); await look('back', 300); return { n, bad: bad.slice(0, 6) }; }, RETRY);
    check('the conversation that changes goes over the others', under.n > 40 && !under.bad.length, under);
    f = await t.film(rows, 350, () => t.core((w) => __core.work(w), RETRY));
    check('a heading that comes fades in', f.some((x) => x.row.some((r) => r.id === 'Working' && r.o > 0 && r.o < 0.95)), f.map((x) => x.row.find((r) => r.id === 'Working')?.o));
    // unfolded since, and scrolled to it
    await t.p.getByRole('button', { name: "Show api-gateway's conversations" }).click(); await t.wait(300); await t.p.locator('aside .tz-edges').evaluate((e) => { e.scrollTop = 200; }); await t.wait(200);
    const before = await t.core(() => __film({ row: ['aside [data-flip], aside [data-slide]', '', 'data-flip'] }, 1)); f = await t.film(rows, 400, () => t.core((w) => __core.end(w), RETRY));
    const went = tops(before[0]), end = tops(f.at(-1)), far = f.flatMap((x) => x.row).filter((r) => r.top > box[0] && r.top < box[1] && went[r.id] !== undefined && Math.max(Math.min(went[r.id], end[r.id]) - r.top, r.top - Math.max(went[r.id], end[r.id])) > 3);
    check('scrolled and unfolded: no row starts from elsewhere', !far.length, far.slice(0, 3)); check('nor jumps', step(f, 'row', box).d <= most, step(f, 'row', box));
    await t.done();
  },
  // a reply that only thought before it answered ends: its thought folds from the row it was, and never opens on the way (its
  // words stood there for a frame, and the answer went down by them and back, review 56)
  async thought(b) {
    for (const [w, h] of [[1440, 900], [1280, 640]]) {
      const t = await open(b, { w, h }), say = (done) => t.core(([w, done]) => __core.change(w, (v, last) => {
        v.blocks = [...v.blocks.slice(0, last + 1), { kind: "thinking", tokens: 580, live: false, text: Array.from({ length: 14 }, (_, i) => "Line " + (i + 1) + " of what it thought, which nobody asked to see while it answers.").join(String.fromCharCode(10)) },
          { kind: "text", live: !done, text: "The first of two paragraphs, long enough to wrap in the column where the answer stands, so that its place is a measure.\n\nThe second one." }];
        v.activity = done ? "Done" : "Writing"; if (done) v.blocks.push({ kind: "done", ok: true, stopped: false, secs: 10, turns: 1, cost: 0, usage: { input: 1, cache_write: 0, cache_read: 1, output: 1 }, run_cost: 0, run_usage: { input: 1, cache_write: 0, cache_read: 1, output: 1 }, model: "claude-opus-5-5", plan: false, provider: null, price_m: null });
      }), [RETRY, done]);
      await say(false); await t.wait(500);
      const f = await t.film({ p: ['.prose-answer p', 'The first of two'], words: ['main', 'nobody asked to see'] }, 500, () => say(true)), tops = f.map((x) => x.p[0]?.top);
      check(`${w}x${h}: its words never show`, f.every((x) => !x.words.length), f.filter((x) => x.words.length).length);
      check(`${w}x${h}: the answer only goes up`, tops.every((y, i) => !i || y <= tops[i - 1] + 1.2) && tops[0] - Math.min(...tops) < 60, tops.join(' '));
      // and it is still there for a click
      await t.p.getByRole('button', { name: /^Thought/ }).last().click(); await t.wait(300); check(`${w}x${h}: a click opens them`, /nobody asked to see/.test(await t.p.locator('main').innerText())); await t.done();
    }
  },
  // a reply ends: followed, its last words glide up as the receipt opens; read in its middle, they stay; a short page has no
  // snap at the end; a conversation opened with its replies in it plays none of that
  async ends(b) {
    let t = await open(b, { w: 1280, h: 700 }); const last = { p: ['.prose-answer p', 'Paragraph 14.'], six: ['.prose-answer p', 'Paragraph 6.'], nine: ['.prose-answer p', 'Paragraph 9.'] };
    await t.core((w) => __core.long(w, false), RETRY); await t.wait(400);
    let f = await t.film(last, 500, () => t.core((w) => __core.long(w, true), RETRY)); const up = f[0].p[0].top - f.at(-1).p[0].top, s = step(f, 'p');
    check('the last words glide', up > 20 && s.d < up * 0.6, { up, s }); check('and never back', f.every((x, i) => !i || x.p[0].top <= f[i - 1].p[0].top + 1.2), f.map((x) => x.p[0].top).join(' '));
    await t.done();
    t = await open(b, { w: 1280, h: 700 }); await t.core((w) => __core.long(w, false), RETRY); await t.wait(400); await t.p.mouse.move(700, 300); await t.p.mouse.wheel(0, -450); await t.wait(350);
    f = await t.film(last, 500, () => t.core((w) => __core.long(w, true), RETRY)); const off = Math.max(...f.flatMap((x) => [x.six[0].top - f[0].six[0].top, x.nine[0].top - f[0].nine[0].top].map(Math.abs)));
    check('read in its middle: it stays', off < 2.1, `${off} px`);
    f = await t.film({ b: ['[aria-label="Jump to the latest"]', ''] }, 300, () => t.core(() => {})); if (f[0].b.length) { f = await t.film({ b: ['[aria-label="Jump to the latest"]', ''] }, 700, () => t.p.getByRole('button', { name: 'Jump to the latest' }).click()); check('the way back to the end fades', f.some((x) => x.b[0]?.o > 0 && x.b[0]?.o < 0.95) && !f.at(-1).b.length, f.map((x) => x.b[0]?.o)); } else check('a way back to the end', false);
    await t.done();
    for (const ok of [true, false]) {
      t = await open(b); f = await t.film({ row: ['[data-msg="3"]', ''], alert: ['main [role=alert]', ''] }, 500, () => t.core(([w, ok]) => __core.end(w, { ok }), [RETRY, ok]));
      /* (by time, not by frames: WebKit draws 30 a second in Low Power Mode) */ const h = f.map((x) => x.row[0].h), tail = h.slice(-Math.ceil((h.length * 2) / 3)); check(`${ok ? 'done' : 'failed'}: no snap at the end`, tail.every((x, i) => !i || Math.abs(x - tail[i - 1]) < 3.1), h.join(' '));
      if (!ok) check('the error comes in', f.some((x) => x.alert[0]?.o > 0 && x.alert[0]?.o < 0.95) && f.at(-1).alert[0]?.o === 1, f.map((x) => x.alert[0]?.o));
      await t.done();
    }
    t = await open(b, { rows: [] }); f = await t.film({ r: ['[data-msg="1"]', ''] }, 700, () => t.p.locator('aside a[title^="Make the request"]').first().click()); const hs = [...new Set(f.filter((x) => x.r.length).map((x) => x.r[0].h))];
    check('opened: the receipts stand there', hs.length === 1, hs); await t.done();
  },
  // a menu, a dialog, a snackbar, the panel, a side chat: each goes as it came, in a copy that takes no click and has no role
  async exits(b) {
    const button = (name) => (t) => t.p.getByRole('button', { name }).first().click(), esc = (t) => t.k.press('Escape');
    const cases = [['Settings', (t) => t.settings(), esc], ['the palette', (t) => t.key('k'), esc], ['a menu', (t) => t.p.locator('.tz-pill').first().click(), esc], ['a row\'s menu', (t) => t.p.locator('aside a[title^="Names for"]').first().click({ button: 'right' }), esc],
      ['the search', (t) => t.key('f'), esc], ['the work panel', (t) => t.p.getByTitle(/^Open the work panel/).first().click(), (t) => t.p.getByTitle(/^(Close|Hide) the work panel/).first().click()],
      ['a side chat', async (t) => { await button(/side chat/i)(t); await t.wait(400); await esc(t); }, (t) => t.p.locator('[data-side]').getByRole('button', { name: /^(Close|Discard|End)/ }).last().click()],
      ['a snackbar', async (t) => { await t.p.locator('aside a[title^="Names for"]').first().click({ button: 'right' }); await t.p.getByRole('menuitem', { name: 'Pin' }).waitFor(); await t.wait(150); await t.p.getByRole('menuitem', { name: /^Copy path|^Remove/ }).last().click(); await t.wait(200); const y = t.p.locator('aside').getByRole('button', { name: /^Remove$/ }); if (await y.count()) await y.first().click(); }, async (t) => { await t.p.mouse.move(700, 5); await t.p.getByRole('button', { name: 'Dismiss' }).last().click(); }]];
    const t = await open(b, { w: 1640 });
    for (const [name, come, go] of cases) {
      try { let f, seen, gone, os; for (let i = 0; i < 3 && !(gone > 60); i++) { // (a busy computer draws too few frames to tell: looked at again)
          if (i) await t.wait(300); await come(t); await t.wait(450); f = await t.film({ out: ['.tz-out', ''] }, 420, () => go(t)); seen = f.filter((x) => x.out.length);
          gone = seen.length ? seen.at(-1).t - seen[0].t : -1; os = seen.map((x) => Math.min(...x.out.map((e) => e.o))); }
        check(`${name}: fades`, os.some((o) => o > 0.02 && o < 0.98), os.join(' ')); check(`${name}: soon gone`, gone > 60 && gone < 260 && !f.at(-1).out.length, `${gone} ms`); }
      catch (e) { check(name, false, String(e.message).split('\n').slice(0, 2).join(' ')); }
      await t.wait(150);
    }
    // a plugin's panel in it is not run again by the copy
    await t.p.getByTitle(/^Open the work panel/).first().click(); await t.wait(300); let asked = 0; await t.p.route('**/a-plugin', (r) => { asked++; return r.fulfill({ contentType: 'text/html', body: 'hi' }); });
    await t.core(() => { const f = document.createElement('iframe'); f.src = '/a-plugin'; document.querySelector('aside[aria-label="The work"]').append(f); }); await t.wait(250);
    await t.p.getByTitle(/^(Close|Hide) the work panel/).first().click(); await t.wait(300); same('a plugin in the panel: loaded once', asked, 1);
    // the copy takes nothing: no role, no click, out of the tab order
    await t.p.locator('.tz-pill').first().click(); await t.wait(250);
    const ghost = await t.core(() => new Promise((r) => { new MutationObserver((l, o) => { const g = document.querySelector('.tz-out'); if (g) { o.disconnect(); r([g.inert, g.getAttribute('aria-hidden'), g.querySelectorAll('[role], [id]').length, getComputedStyle(g).pointerEvents]); } }).observe(document.body, { subtree: true, childList: true }); document.activeElement.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true })); setTimeout(() => r('no copy'), 800); }));
    same('its copy takes no input', ghost, [true, 'true', 0, 'none']);
    await t.done();
  },
  // a question comes up over the box, and its answer is not held up by it
  async question(b) {
    const t = await open(b), f = await t.film({ card: ['[data-asking]', ''], box: ['[data-composer]', ''] }, 400, () => t.core((w) => __core.ask(w), RETRY));
    check('it comes in', f.some((x) => x.card[0] && x.card[0].o < 0.5) && f.at(-1).card[0]?.o === 1, f.map((x) => x.card[0]?.o)); same('the box stays', new Set(f.map((x) => Math.round(x.box[0]?.top))).size, 1);
    await t.core((w) => __core.answered(w), RETRY); await t.wait(150); same('gone with its answer', await t.p.locator('[data-asking]').count(), 0); await t.done();
  },
  // each copy button: the same width whatever it says, "Copied" for its whole time from the last press, a failure in words
  async copies(b) {
    const t = await open(b, { rows: [LOGGER], w: 1280 });
    await t.core(([w]) => __core.change(w, (v) => { const i = v.blocks.findLastIndex((x) => x.kind === 'text'); v.blocks[i].text = 'Run it:\n\n```sh\nnpm test\n```'; }), [LOGGER]); await t.wait(200);
    await t.p.locator('main button[title^="The receipt:"]').last().click(); await t.wait(300);
    const cases = [['an answer', t.p.locator('main button', { hasText: 'Copied' }).filter({ hasNot: t.p.locator('.code-head') }).last()], ['its code', t.p.locator('.code-head button').last()], ['a receipt', t.p.getByTitle('Copy the receipt as text').last()]];
    for (const [name, at] of cases) {
      const el = await at.elementHandle(); if (!el) { check(name, false, 'not there'); continue; }
      const said = () => el.innerText().then((x) => x.trim()), wide = async () => { const r = await el.boundingBox(); return [Math.round(r.x), Math.round(r.width)]; };
      await el.scrollIntoViewIfNeeded(); await t.wait(80); const w0 = await wide(); same(`${name}: before`, await said(), 'Copy'); await el.click(); await t.wait(100); same(`${name}: copied`, await said(), 'Copied'); same(`${name}: as wide as it was`, await wide(), w0);
      check(`${name}: said aloud`, await t.core(() => [...document.querySelectorAll('body > .sr-only[aria-live]')].map((e) => e.textContent).join() === 'Copied'));
      await t.wait(850); await el.click(); await t.wait(850); same(`${name}: pressed again, still said`, await said(), 'Copied'); await t.wait(900); same(`${name}: and over`, await said(), 'Copy');
      await t.core(() => { __core.no = true; }); await el.click(); await t.wait(150); check(`${name}: refused, it says so`, (await t.toasts()).some((x) => /^Could not copy/.test(x)) && await said() === 'Copy', await t.toasts()); await t.core(() => { __core.no = false; });
      await t.p.getByRole('button', { name: 'Dismiss' }).last().click(); await t.wait(200);
    }
    // a path from a menu, and refused
    const path_ = async () => { await t.p.locator('aside').getByRole('button', { name: /^api-gateway/ }).last().click({ button: 'right' }); await t.p.getByRole('menuitem', { name: 'Copy path' }).click(); await t.wait(150); return (await t.toasts()).join(' ; '); };
    same('a path', await path_(), 'Path copied'); await t.core(() => { __core.no = true; }); check('a path, refused: which', /^Could not copy the path: \/Users\/x\/api-gateway$/.test(await path_()), await t.toasts());
    await t.done();
  },
  // a hover answers in one time everywhere
  async hovers(b) {
    const t = await open(b), odd = await t.core(() => [...document.querySelectorAll('button, aside a, [class*="hover:"]')].filter((e) => e.getClientRects().length).flatMap((e) => { const s = getComputedStyle(e), d = s.transitionDuration.split(', '), n = s.transitionProperty.split(', ');
      return n.map((p, i) => [p, d[i % d.length]]).filter(([p, d]) => /background-color|^color|opacity|border-color/.test(p) && d !== '0.12s').map(([p, d]) => `${(e.getAttribute('aria-label') || e.textContent).trim().slice(0, 20)}: ${p} ${d}`); }));
    same('one time', [...new Set(odd)].slice(0, 5), []);
    const still = await t.core(() => [...document.querySelectorAll('aside a, main button, aside button')].filter((e) => e.getClientRects().length && /hover:bg/.test(e.className) && getComputedStyle(e).transitionDuration === '0s').map((e) => e.className.slice(0, 60))); same('none is a cut', still.slice(0, 3), []);
    await t.done();
  },
  // reduced motion: nothing moves, whatever happens
  async reduced(b) {
    const t = await open(b, { rows: [LOGGER, RETRY], reduced: true }); same('while a tool runs', await t.moving(), []);
    const moved = async (what, act) => { await t.core(() => { window.__seen = new Set(); const f = () => { for (const x of __moving()) __seen.add(x); if (document.querySelector('.tz-out')) __seen.add('a copy'); if (window.__seen) __raf(f); }; f(); }); await act(); await t.wait(250); same(what, await t.core(() => { const s = [...__seen]; window.__seen = null; return s; }), []); await t.wait(40); };
    await moved('a reply ends', () => t.core((w) => __core.end(w), RETRY)); await moved('one starts', () => t.core((w) => __core.work(w), RETRY)); await moved('a question', () => t.core((w) => __core.ask(w), RETRY)); await moved('one fails', () => t.core((w) => __core.end(w, { ok: false }), RETRY));
    await moved('Settings', () => t.settings()); await moved('and shut', () => t.k.press('Escape'));
    await moved('the panel', () => t.p.getByTitle(/^Open the work panel/).first().click()); await moved('and shut', () => t.p.getByTitle(/^(Close|Hide) the work panel/).first().click());
    await t.done();
  },
};

(async () => {
  const browser = await require(process.env.PW || 'playwright')[engine].launch(), names = Object.keys(tests).filter((n) => !only || only.includes(n));
  // two at a time: a frame is a measure here. A part that fails is looked at once more, alone: a busy computer draws too few
  // frames to tell a jump from a gap
  const run = (n) => mine.run([], async () => { try { await tests[n](browser); } catch (e) { check(n, false, String(e.message).split('\n').slice(0, 3).join(' ')); } return mine.getStore(); });
  const got = {}, todo = [...names], one = async () => { for (let n; (n = todo.shift());) got[n] = await run(n); };
  await Promise.all([one(), one()]);
  for (const n of names) if (got[n].some(([ok]) => !ok)) got[n] = await run(n);
  await browser.close();
  const all = names.flatMap((n) => got[n]), bad = all.filter(([ok]) => !ok).length;
  for (const [ok, said] of all) if (!ok) console.log(`FAIL ${engine}: ${said}`);
  console.log(`${engine}: ${all.length - bad}/${all.length} motion checks`);
  process.exit(bad ? 1 : 0);
})();
