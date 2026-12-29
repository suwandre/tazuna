// Chats named by their IDs (src/lib/chats.tsx, chatbox.ts), on a built desktop with the fixture bridge: the ID copied from a row's
// menu, its title in the message box key by key and whether the marks lie under the words, a chat that stands in none of the
// lists, one there is not, what went along under a message, and titles in messages, answers and steps. No model is needed; half
// a minute an engine. The terminal's own suite: chats.py.
//   PW=playwright ENGINE=webkit node review/chats.cjs http://127.0.0.1:1420
// SHOTS=folder: its pictures, light and dark
const fs = require('node:fs'), path = require('node:path');
const url = process.argv[2], engine = process.env.ENGINE || 'chromium', shots = process.env.SHOTS, NB = '\u00a0';
const results = [];
const check = (name, pass, detail = '') => { results.push(!!pass); if (!pass) console.log(`FAIL ${engine}: ${name}: ${typeof detail === 'string' ? detail : JSON.stringify(detail)}`); };
const same = (name, got, want) => check(name, JSON.stringify(got) === JSON.stringify(want), `${JSON.stringify(got)}, wanted ${JSON.stringify(want)}`);

async function open(browser, { w = 1240, h = 860, theme = 'light', before } = {}) {
  const context = await browser.newContext({ viewport: { width: w, height: h }, colorScheme: theme, deviceScaleFactor: shots ? 2 : 1, userAgent: 'Mozilla/5.0 (X11; Linux x86_64) Chrome/140', ...(engine === 'chromium' ? { permissions: ['clipboard-read', 'clipboard-write'] } : {}) });
  await context.addInitScript(fs.readFileSync(path.join(__dirname, 'mock.js'), 'utf8'));
  if (before) await context.addInitScript(before);
  const p = await context.newPage(), errors = []; p.setDefaultTimeout(6000);
  p.on('pageerror', (e) => errors.push(String(e).split('\n')[0])); p.on('console', (m) => m.type() === 'error' && errors.push(m.text().slice(0, 200)));
  await p.goto(url); await p.waitForTimeout(500);
  await p.locator('aside a[title^="Fix the flaky retry test"]').first().click(); await p.waitForTimeout(300);
  const box = p.locator('textarea[aria-label=Message]'), page = p.locator('[data-find-root]');
  const t = { p, context, errors, box, page, wait: (ms = 100) => p.waitForTimeout(ms), raw: () => box.inputValue(),
    names: p.locator('.tz-under [data-chat]'), item: p.getByRole('menuitem', { name: /Copy chat ID/ }),
    draft: () => p.evaluate(() => Object.entries(localStorage).filter(([k]) => /draft/i.test(k)).map(([, v]) => v).join('|')),
    sel: () => box.evaluate((e) => [e.selectionStart, e.selectionEnd]), to: async (a, b = a) => { await box.evaluate((e, [a, b]) => e.setSelectionRange(a, b), [a, b]); await p.waitForTimeout(50); },
    paste: (s) => box.evaluate((e, s) => { e.focus(); const d = new DataTransfer(); d.setData('text/plain', s); if (e.dispatchEvent(new ClipboardEvent('paste', { clipboardData: d, bubbles: true, cancelable: true }))) { e.setRangeText(s, e.selectionStart, e.selectionEnd, 'end'); e.dispatchEvent(new InputEvent('input', { bubbles: true, inputType: 'insertFromPaste', data: s })); } }, s),
    clear: async () => { await box.click(); await p.keyboard.press('ControlOrMeta+a'); await p.keyboard.press('Backspace'); await p.waitForTimeout(30); },
    // the menu of the row with this title: its ID
    id: async (title) => { await p.locator(`aside a[title^="${title}"]`).first().click({ button: 'right' }); const id = (await t.item.innerText()).trim().split(/\s+/).at(-1); await p.keyboard.press('Escape'); await p.locator('[role=menu]').waitFor({ state: 'detached' }); return id; },
    ops: (op) => p.evaluate((op) => window.__SENT__.filter((x) => x[0] === 'op' && x[1].msg.op === op).map((x) => x[1].msg), op),
    // the conversation on screen with these blocks
    show: async (blocks) => { await p.evaluate((blocks) => { const T = window.__TAURI_INTERNALS__, tid = window.__SENT__.filter((x) => x[0] === 'start').at(-1)[1].tid, use = { input: 900, cache_write: 0, cache_read: 9000, output: 500 };
      T.view(tid, { type: 'view', from: 0, calls_from: 0, subagents_from: 0, model: 'claude-opus-5-5', effort: 'high', cwd: '/Users/x/api-gateway', profile: 'repo', session_id: 'p1', mode: 'auto', activity: 'Done', cost: 0.01, usage: use, turns: 1, context: 9000, context_window: 200000, changes: [], edit_points: [], calls: [], subagents: [], tasks: [], limits: [36, 79], limits_reset: Math.floor(Date.now() / 1000) + 8000, balance: 1, blocks: [...blocks, { kind: 'done', ok: true, secs: 4, turns: 1, cost: 0.01, usage: use, stopped: false }] }); }, blocks); await p.waitForTimeout(250); },
    shot: async (name) => { if (shots) await p.screenshot({ path: path.join(shots, `chats-${name}-${theme}.png`) }); },
    // the marks against the box's own words: the same letters at the same places
    lies: () => p.evaluate(() => {
      const e = document.querySelector('textarea[aria-label=Message]'), u = document.querySelector('.tz-under'), out = []; if (!u) return ['no marks'];
      const r = e.getBoundingClientRect(), q = u.getBoundingClientRect(), s = getComputedStyle(e), t = getComputedStyle(u);
      for (const k of ['fontFamily', 'fontSize', 'lineHeight', 'letterSpacing', 'fontWeight', 'wordSpacing', 'tabSize', 'textIndent', 'fontFeatureSettings', 'fontKerning', 'textRendering', 'fontVariantLigatures', 'wordBreak', 'overflowWrap', 'whiteSpace', 'lineBreak', 'paddingTop', 'paddingLeft', 'paddingRight']) if (s[k] !== t[k]) out.push([k, s[k], t[k]]);
      if (Math.abs(r.left - q.left) > .5 || Math.abs(r.top - q.top) > .5 || u.scrollTop !== e.scrollTop || u.clientWidth !== e.clientWidth) out.push(['place', r.left, q.left, r.top, q.top, u.scrollTop, e.scrollTop, u.clientWidth, e.clientWidth]);
      if (u.scrollHeight !== e.scrollHeight && e.scrollHeight > e.clientHeight) out.push(['lines', u.scrollHeight, e.scrollHeight]);
      return out; }) };
  return t;
}
const TITLE = 'Bump the TLS library to the latest minor', OTHER = 'Speed up the CI build', named = (title) => title.replaceAll(' ', NB);

/** Copied from the menu, pasted, and every key around the title. */
async function box(browser) {
  const t = await open(browser), { p } = t, id = await t.id(TITLE), id2 = await t.id(OTHER);
  check('each has its own', /^[a-kmnp-z2-9]{5}$/.test(id) && /^[a-kmnp-z2-9]{5}$/.test(id2) && id !== id2, [id, id2]);
  if (engine === 'chromium') {
    await p.locator(`aside a[title^="${TITLE}"]`).first().click({ button: 'right' }); await t.item.click(); await t.wait();
    same('the menu copies it with its word', await p.evaluate(() => navigator.clipboard.readText()), `chat ${id}`);
    check('and says so', await p.getByText(`Copied “chat ${id}”. Paste it into any message`).isVisible());
  }
  await t.box.click(); await t.box.pressSequentially('Do it like in '); await t.paste(`chat ${id}`); await t.wait();
  check('pasted: the title in its place, once', (await t.raw()).startsWith(`Do it like in ${NB.repeat(6)}${named(TITLE)}`) && !(await t.raw()).includes(id), await t.raw());
  check('the draft keeps the ID', (await t.draft()).includes(`Do it like in chat ${id} `), await t.draft());
  await t.box.pressSequentially('but with '); await t.paste(`chat ${id2}`); await t.box.pressSequentially('please'); await t.wait();
  check('two in one message', (await t.names.count()) === 2 && (await t.draft()).includes(`Do it like in chat ${id} but with chat ${id2} please`), await t.draft());
  same('the marks lie under the words', await t.lies(), []); await t.shot('box');
  for (let i = 0; i < 8; i++) await p.keyboard.press('Backspace');
  check('backspace takes a title whole', (await t.draft()).includes(`chat ${id} but with `) && !(await t.draft()).includes(id2), await t.draft());
  await p.keyboard.press('ControlOrMeta+z'); check('undo brings it back', (await t.draft()).includes(id2)); await p.keyboard.press('ControlOrMeta+Shift+z'); check('redo', !(await t.draft()).includes(id2)); await p.keyboard.press('ControlOrMeta+z');
  await t.to(14); const len = (await t.names.first().textContent()).length;
  await p.keyboard.press('ArrowRight'); await t.wait(50); same('an arrow steps over it', await t.sel(), [14 + len, 14 + len]); await p.keyboard.press('ArrowLeft'); await t.wait(50); same('and back', await t.sel(), [14, 14]);
  await p.keyboard.press('Delete'); await t.wait(50); check('delete in front takes it', !(await t.draft()).includes(`chat ${id}`), await t.draft()); await p.keyboard.press('ControlOrMeta+z'); await t.wait(50);
  await t.to(14); await p.keyboard.press('Shift+ArrowRight'); await t.wait(); const card = p.getByRole('group', { name: `Chat “${TITLE}”` });
  same('selected whole', await t.sel(), [14, 14 + len]); check('its card is over it', await card.isVisible()); await t.shot('card');
  const at = await t.names.first().boundingBox(), over = await card.boundingBox(); check('in sight', over.y > 0 && over.x >= 0 && over.y + over.height <= at.y, [over, at]);
  await card.getByRole('button', { name: 'Remove' }).click(); await t.wait(); check('Remove takes it', (await t.draft()).includes('Do it like in but with chat'), await t.draft()); check('the box has the keyboard', await t.box.evaluate((e) => e === document.activeElement));
  await p.keyboard.press('ControlOrMeta+z'); await t.wait();
  if (engine === 'chromium') {
    await p.keyboard.press('ControlOrMeta+a'); await p.keyboard.press('ControlOrMeta+x'); same('cut: the IDs', (await p.evaluate(() => navigator.clipboard.readText())).trim(), `Do it like in chat ${id} but with chat ${id2}`);
    await p.keyboard.press('ControlOrMeta+v'); await t.wait(); same('pasted again: the titles', await t.names.count(), 2);
  }
  await t.clear(); await t.box.pressSequentially(`see chat ${id}`); await t.box.pressSequentially('so'); await t.wait(); check('typed: a title too, and a word beside it keeps off', (await t.draft()).includes(`see chat ${id} so`), await t.draft());
  // long, scrolled, in a wide and a narrow window
  await t.clear(); await t.paste(Array.from({ length: 24 }, (_, i) => `Line ${i} compares chat ${i % 2 ? id : id2} with the rest of what we have here, and with chat ${i % 3 ? id2 : id} as well, supercalifragilisticexpialidocious-ish.`).join('\n')); await t.wait();
  for (const w of [1240, 700]) { await p.setViewportSize({ width: w, height: 860 }); await t.wait(250); await t.box.evaluate((e) => { e.scrollTop = 200; }); await t.wait(80); same(`the marks at ${w}`, await t.lies(), []); }
  await p.setViewportSize({ width: 1240, height: 860 }); await t.clear();
  // sent: the ID, not the title
  await t.paste(`chat ${id}`); await t.box.pressSequentially('again, please'); await p.keyboard.press('Enter'); await t.wait(200);
  const sent = await p.evaluate(() => window.__SENT__.filter((x) => x[0] === 'send').map((x) => x[1].text)), held = await t.page.innerText();
  check('what goes is the ID', sent.includes(`chat ${id} again, please`) || held.includes(TITLE), [sent, held.slice(-300)]);
  same('no errors: the box', t.errors, []); await t.context.close();
}

/** One that stands in no list: older than they go back, or of a folder the sidebar does not have. */
async function outside(browser) {
  const t = await open(browser, { before: 'window.__CHATS_WAIT__ = 500' }), { p } = t, missing = p.getByText(/^No chat .* on this computer$/), id = await t.id(TITLE);
  same('nothing is asked for before one is named', await t.ops('chats'), []);
  await t.box.click(); await t.box.pressSequentially('Look at 14:30 again, abcde and src/ab3de.ts, and fix 45678 '); await t.wait(400);
  same('nor for words, times and files', (await t.ops('chats')).flatMap((m) => m.ids), ['45678']);
  await t.clear(); await t.paste(`chat ${id}`); await t.wait(400); same('nor one of the lists', (await t.ops('chats')).length, 1);
  await t.clear(); await t.paste('Do it like in chat 7qf3a'); await t.wait(350); check('until the answer it stands as written, without a word about it', (await t.raw()).startsWith('Do it like in chat 7qf3a') && !(await missing.count()), await t.raw());
  await t.wait(700); check('then with its title', (await t.raw()).startsWith(`Do it like in ${NB.repeat(6)}${named('Cap the retries of the webhook')}`), await t.raw()); same('the marks lie under it', await t.lies(), []); same('the caret stays behind it', await t.sel(), [(await t.raw()).length, (await t.raw()).length]);
  await t.box.pressSequentially('and w2k9d too'); await t.wait(1100); same('alone it is one too', await t.names.count(), 2); check('the draft keeps both IDs', (await t.draft()).includes('chat 7qf3a and w2k9d too'), await t.draft()); await t.shot('outside');
  await t.names.first().evaluate((e) => e.textContent); await t.to(14); await p.keyboard.press('Shift+ArrowRight'); await t.wait(); check('its card says which folder', /webhooks/.test(await p.getByRole('group', { name: /^Chat “Cap the retries/ }).innerText()));
  await t.clear(); await t.box.pressSequentially('chat q8w3z, then'); await t.wait(400); check('one there is not: nothing is said before the answer', !(await missing.count())); await t.wait(600);
  same('then it is', await missing.innerText(), 'No chat q8w3z on this computer'); same('marked as written', [await t.raw(), await p.locator('.tz-under [data-missing]').count()], ['chat q8w3z, then', 1]); await t.shot('missing');
  const n = async () => (await t.ops('chats')).filter((m) => m.ids.includes('q8w3z')).length; same('asked for once', await n(), 1);
  await t.box.pressSequentially(' more'); await t.wait(400); same('not at each key', await n(), 1);
  await p.evaluate(() => { const now = Date.now; Date.now = () => now() + 6000; }); await t.box.pressSequentially('.'); await t.wait(400); same('but again after a while', await n(), 2); await t.clear(); await t.wait(400); check('and gone with the words', !(await missing.count()));
  // in words
  await t.show([{ kind: 'prompt', text: 'Do it like in chat 7qf3a' }, { kind: 'text', text: 'As in chat w2k9d, and `chat 7qf3a`. Not chat again, nor [q9w9z].', live: false }]); await t.wait(1100);
  const titles = t.page.locator('.tz-chat-name'); same('titles in a message and in an answer', await titles.allInnerTexts(), ['Cap the retries of the webhook sender', 'Where should the rate limiter live?', 'Cap the retries of the webhook sender']); await t.shot('words');
  same('asked for only what is written as one', [...new Set((await t.ops('chats')).flatMap((m) => m.ids))].filter((x) => /again|q9w9z/.test(x)), ['q9w9z']);
  await titles.first().click(); await t.wait(400); const start = await p.evaluate(() => window.__SENT__.filter((x) => x[0] === 'start').at(-1)[1]), resume = (await t.ops('resume')).at(-1);
  same('a click opens it in its own folder', [start.cwd, resume.id], ['/Users/x/webhooks', 'out1']);
  same('no errors: outside the lists', t.errors, []); await t.context.close();
}

/** What went along with a message: a quiet line; and a step that read one. */
async function along(browser, theme) {
  const t = await open(browser, { theme }), { p } = t, id = await t.id(TITLE), id2 = await t.id(OTHER), prompt = (text) => ({ kind: 'prompt', text }), said = { kind: 'text', text: 'Done.', live: false };
  const went = (chats, text, tokens) => ({ kind: 'earlier', id: chats[0][1], title: chats[0][2], text, tokens, chats: chats.map(([handle, id, title]) => ({ handle, id, title })) });
  await t.show([prompt(`Do it like in chat ${id}`), went([[id, 'p2', TITLE]], 'THE SUMMARY', 840), said, { kind: 'done', ok: true, secs: 2, turns: 1, cost: 0, usage: { input: 1, cache_write: 0, cache_read: 0, output: 1 }, stopped: false },
    prompt(`Compare chat ${id} and w2k9d`), { kind: 'earlier', id: 'p3', title: 'Picked one', text: 'PICKED', tokens: 300 }, went([[id, 'p2', TITLE], ['w2k9d', 'out2', 'x']], 'BOTH OF THEM', 1900), said]);
  await t.wait(300); const one = t.page.getByRole('button', { name: /With a summary of that chat/ }), two = t.page.getByRole('button', { name: /With a summary of those 2 chats/ });
  check('one chat: a line with what it was', /With a summary of that chat\s*about 840 tokens/.test(await one.innerText()), await one.innerText()); check('two', /about 2k tokens/.test(await two.innerText()), await two.innerText());
  check('a picked conversation keeps its card beside it', await t.page.getByText('Continues from “Picked one”').isVisible());
  same('one that stands alone in the message has its title too', await t.page.locator('.tz-chat-name').allInnerTexts(), [TITLE, TITLE, 'Where should the rate limiter live?']); await t.shot('along');
  await two.click(); await t.wait(); check('a click shows what the model got', await t.page.getByText('BOTH OF THEM').isVisible() && !(await t.page.getByText('THE SUMMARY').count())); await t.shot('along-open'); await two.click(); await t.wait(400); same('and hides it', await t.page.getByText('BOTH OF THEM').count(), 0);
  // the agent looked for words in one of another project, and read a message of it
  const far = '(a conversation of another project, its files are in /Users/x/webhooks)\n', look = (id, input, result) => ({ kind: 'tool', id, name: 'mcp__tazuna_history__earlier', input, result: far + result, error: false, declined: false, secs: 0.1, running: false, stopped: false, sub: null });
  await t.show([prompt('What did it say?'), look('e0', { conversation: '7qf3a', query: 'retries tests' }, '2 messages with these words. Read one in full with its conversation and message.\n[7qf3a] “Cap the retries of the webhook sender” (4 messages)\n  message 2, yesterday 14:02: and the tests?\n    reply: They pass, the retries too.\n  message 4, yesterday 14:20: thanks\n    reply: Any time: the tests stay.\n'),
    look('e1', { conversation: '7qf3a', message: 2 }, 'Message 2 of 4\nUser: and the tests?\n\nAssistant: They pass.'), said]);
  const f = t.page.locator('button[aria-expanded="false"]', { hasText: /^(Worked|Working)/ }).first(); if (await f.count()) await f.click(); await t.wait(400);
  check('a step that read one has its title', /“Cap the retries of the webhook sender”/.test(await t.page.innerText()), await t.page.innerText());
  check('one that looked for words in it says them, and how many messages have them', /Searched an earlier conversation\s*retries tests\s*2 messages/.test(await t.page.innerText()), await t.page.innerText()); await t.shot('step');
  for (const s of ['Searched an earlier conversation', 'Read an earlier conversation']) { await t.page.locator('button[aria-expanded="false"]', { hasText: s }).last().click(); await t.wait(200); }
  const inside = await t.page.innerText(); check('both open as what was found and said, not as the raw text', /They pass, the retries too\./.test(inside) && /yesterday 14:20/.test(inside) && !/another project|with these words|Message 2 of 4|User: /.test(inside), inside);
  same('its words marked', [...new Set(await t.page.locator('mark').allInnerTexts())].sort(), ['retries', 'tests']); await t.shot('step-open');
  same('no errors: along', t.errors, []); await t.context.close();
}

(async () => {
  const browser = require('./tiles.cjs')(await require(process.env.PW || 'playwright')[engine].launch(), check);
  const went = await Promise.allSettled([box(browser), outside(browser), along(browser, 'light'), along(browser, 'dark')]);
  went.forEach((w, i) => { if (w.status === 'rejected') check(`part ${i + 1} went through`, false, String(w.reason?.stack ?? w.reason).slice(0, 600)); });
  await browser.close();
  console.log(`${engine}: ${results.filter(Boolean).length} of ${results.length} checks pass`);
  process.exit(results.every(Boolean) ? 0 : 1);
})();
