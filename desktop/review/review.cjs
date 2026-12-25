// Reviewing changes (design review 34) on a built desktop with a stand-in for the core's answers: renames, binary and
// empty files, what is staged, a revert and its Undo, a file that changed meanwhile, comments and Viewed over a diff that
// moves, Find in what is folded or far off, and a diff of 20,000 lines. No model is needed; under a minute an engine. What
// the core does with a real repository is in src/changes.rs's tests.
//   PW=playwright ENGINE=webkit node review/review.cjs http://127.0.0.1:1420
const fs = require('node:fs'), path = require('node:path');
const url = process.argv[2], engine = process.env.ENGINE || 'chromium', only = process.env.ONLY ? process.env.ONLY.split(',') : null;
const results = [];
const check = (name, pass, detail = '') => { results.push(!!pass); if (!pass) console.log(`FAIL ${engine}: ${name}: ${typeof detail === 'string' ? detail : JSON.stringify(detail)}`); };
const same = (name, got, want) => check(name, JSON.stringify(got) === JSON.stringify(want), `${JSON.stringify(got)}, wanted ${JSON.stringify(want)}`);

// a file as git writes it: its pieces as [first line, "rows"], ids from its content
const id = (s) => [...s].reduce((h, c) => Math.imul(h ^ c.charCodeAt(0), 16777619) >>> 0, 2166136261).toString(16).padStart(8, '0').repeat(5);
const file = (p, pieces = [], { head = '', facts = {}, from } = {}) => {
  const a = from ?? p, body = pieces.map(([at, rows]) => { const l = rows.replace(/\n$/, '').split('\n'), n = (s) => l.filter((x) => s.includes(x[0])).length; return `@@ -${at},${n(' -')} +${at},${n(' +')} @@\n${l.join('\n')}\n`; }).join('');
  return { text: `diff --git a/${a} b/${p}\n${from ? `similarity index 90%\nrename from ${from}\nrename to ${p}\n` : ''}${head}${body ? `index ${id(a)}..${id(body)} 100644\n--- a/${a}\n+++ b/${p}\n${body}` : ''}`, facts: { path: p, ...(from ? { from } : {}), ...facts } };
};
const binary = (p, sides, head = '') => file(p, [], { head: `${head}index ${id(p)}..${id(JSON.stringify(sides))}\nBinary files a/${p} and b/${p} differ\n`, facts: { sides } });
const say = (files, more = {}) => ({ text: files.map((f) => f.text).join(''), files: files.map((f) => f.facts), prefix: '', ...more });
const A = (extra = '', facts = {}) => file('src/a.ts', [[1, ` one\n${extra}-const limit = await load(user, limit);\n+const maxTries = await load(user, maxTries);\n three\n`], [40, ' forty\n-old\n+new\n end\n']], { facts });
const B = (word = 'two', facts = {}) => file('src/b.ts', [[5, ` b five\n-b six\n+b ${word}\n b seven\n`]], { facts });

const core = `(() => {
  const T = window.__TAURI_INTERNALS__, inv = T.invoke.bind(T), S = window.__core = { say: {}, alone: {}, asked: [], acts: [], tids: [], answer: () => ({ ok: true, undo: null }), wait: 5 };
  T.invoke = async (cmd, args, o) => {
    const m = args?.msg, say = (msg, ms) => setTimeout(() => T.emit("tazuna-view", { tid: args.tid, msg }), ms ?? S.wait);
    if (cmd === "op" && m.op === "review" && !m.path) {
      S.asked.push(m); if (S.dead) throw new Error("offline");
      const it = m.file ? S.alone[m.file] : S.say[m.scope];
      if (it) say({ type: "review", scope: m.scope, turn: m.turn ?? null, file: m.file ?? null, base: m.scope === "branch" ? "main" : null, ...it });
      return null;
    }
    if (cmd === "op" && m.op === "piece") { S.acts.push(m); S.tids.push(args.tid); if (m.do) { const a = S.answer(m); if (a) say({ type: "piece", req: m.req, do: m.do, path: m.path, ...a }); } return null; }
    return inv(cmd, args, o);
  };
})()`;

async function open(browser, answers, { w = 1280, h = 860, theme = 'light', scope = 'Uncommitted' } = {}) {
  const context = await browser.newContext({ viewport: { width: w, height: h }, colorScheme: theme, userAgent: 'Mozilla/5.0 (X11; Linux x86_64) Chrome/140' });
  await context.addInitScript(fs.readFileSync(path.join(__dirname, 'mock.js'), 'utf8')); await context.addInitScript(core);
  const p = await context.newPage(), errors = []; p.setDefaultTimeout(6000);
  p.on('pageerror', (e) => errors.push(String(e).split('\n')[0])); p.on('console', (m) => { if (m.type() === 'error' && !/Failed to load resource/.test(m.text())) errors.push(m.text().slice(0, 300)); });
  await p.goto(url);
  const set = (scope, it) => p.evaluate(([s, it]) => { window.__core.say[s] = it; }, [scope, it]);
  for (const [s, it] of Object.entries(answers)) await set(s, it);
  const wait = (ms = 120) => p.waitForTimeout(ms), pane = p.locator('section[aria-label="Review changes"]');
  const enter = async () => { await p.locator('button:has-text("Review")').first().click(); await pane.waitFor(); await wait(); if (scope) { await pane.getByText(scope, { exact: true }).first().click(); await wait(); } };
  await wait(300); if (w < 1000) { await p.getByRole('button', { name: 'Conversations', exact: true }).click(); await wait(); }
  await p.locator('aside a[title^="Fix the flaky retry test"]').first().click(); await wait(350); await enter();
  const card = (name) => pane.locator('[data-review-find-root] > div', { has: p.locator('[data-source-line]', { hasText: new RegExp(`^${name.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}$`) }) }).first();
  const row = (text) => pane.locator('[data-source-line]', { hasText: text }).first();
  return { p, set, wait, pane, enter, card, row, errors, body: pane.locator('[data-review-find-root]'), nav: pane.locator('nav'),
    again: async (it) => { await set('uncommitted', it); await p.evaluate(() => dispatchEvent(new Event('focus'))); await wait(); },
    text: async (l) => (await l.innerText()).replace(/\s+/g, ' ').trim(), core: (f) => p.evaluate(f),
    seen: (l) => l.evaluate((el) => { const r = el.getBoundingClientRect(), b = el.closest('[data-review-find-root]').getBoundingClientRect(); return r.top >= b.top - 1 && r.bottom <= b.bottom + 1; }),
    comment: async (text, words, how = 'Control+Enter') => { const r = pane.locator('[data-source-line]', { hasText: text }).first(); await r.hover(); await r.locator('button').click(); await pane.locator('textarea').fill(words); if (how) await p.keyboard.press(how); await wait(60); },
    done: async () => { check('no page errors', !errors.length, errors.slice(0, 3)); await context.close(); } };
}

const tests = {
  // every kind of change says what it is: no empty card, no name in git's escapes
  async kinds(b) {
    const s = await open(b, { uncommitted: say([file('src/new.ts', [], { from: 'src/old.ts' }), file('lib/moved.ts', [[3, ' x\n-y\n+z\n']], { from: 'lib/was.ts' }), file('run.sh', [], { head: 'old mode 100644\nnew mode 100755\n' }), file('made.txt', [], { head: 'new file mode 100644\n' }), file('gone.txt', [], { head: 'deleted file mode 100644\n' }),
      binary('pic.png', [[12_400, false], [15_100, false]]), binary('new.bin', [null, [150, false]], 'new file mode 100644\n'), binary('was.txt', [[11, true], [12, false]]), binary('gone.bin', [[3000, false], null], 'deleted file mode 100644\n'),
      file('c.ts', [[1, ' a\n+<<<<<<< HEAD\n']], { facts: { conflict: true } }), file('mod', [[1, '-Subproject commit 1\n+Subproject commit 2\n']], { facts: { submodule: true } }), { text: 'diff --git "a/\\303\\274 \\"q\\".txt" "b/\\303\\274 \\"q\\".txt"\nnew file mode 100644\n', facts: { path: 'ü "q".txt' } }]) });
    same('each file\'s letter', (await s.nav.locator('button[title*=","] > span:first-child').allInnerTexts()), ['R', 'R', 'M', 'A', 'D', 'M', 'A', 'M', 'D', 'C', 'M', 'A']);
    for (const [name, words] of [['src/new.ts', 'Renamed. What is in it stayed the same.'], ['run.sh', 'Made executable.'], ['made.txt', 'A new file, empty so far.'], ['gone.txt', 'An empty file, deleted.'], ['pic.png', 'A binary file: 12 KB before, 15 KB now.'], ['new.bin', 'A new binary file, 150 bytes.'],
      ['was.txt', 'It was text and is a binary file now: 11 bytes before, 12 bytes now.'], ['gone.bin', 'A binary file, deleted. It was 3.0 KB.'], ['c.ts', 'In the middle of a merge'], ['mod', 'A repository of its own'], ['ü "q".txt', 'A new file, empty so far.']]) check(`${name} says what changed`, (await s.text(s.card(name))).includes(words), await s.text(s.card(name)));
    check('a rename shows both names', (await s.text(s.card('src/new.ts'))).replace('is now ', '').replace(/\s*→\s*/, ' → ').startsWith('src/old.ts → src/new.ts'), await s.text(s.card('src/new.ts')));
    for (const [name, n] of [['c.ts', 0], ['mod', 0], ['pic.png', 1], ['run.sh', 1]]) same(`${name}: Stage file is there or not`, await s.card(name).getByText('Stage file').count(), n);
    same('a rename\'s piece can go alone, a file that is one piece has one set of buttons', [await s.card('lib/moved.ts').getByText('Stage', { exact: true }).count(), await s.card('c.ts').getByText('Stage', { exact: true }).count()], [1, 0]);
    await s.done();
    const old = await open(b, { turn: say([file('src/new.ts', [], { from: 'src/old.ts' })]) }, { scope: null });
    same('a turn\'s files cannot be staged', [await old.pane.getByText('Stage file').count(), await old.pane.getByText('Revert file').count()], [0, 0]);
    await old.done();
  },
  async empty(b) {
    const s = await open(b, { uncommitted: say([], { error: 'This folder is not a git repository, so there is nothing to compare with.' }), branch: say([], { error: 'No default branch to compare with (origin/HEAD, main or master).' }) });
    check('not a repository is said, not "no changes"', (await s.text(s.body)).startsWith('Nothing to compare This folder is not a git repository'), await s.text(s.body));
    await s.pane.getByText('Branch', { exact: true }).click(); await s.wait();
    check('no default branch', (await s.text(s.body)).includes('No default branch'), await s.text(s.body));
    await s.set('uncommitted', say([])); await s.pane.getByText('Uncommitted', { exact: true }).click(); await s.wait();
    check('no changes', (await s.text(s.body)).startsWith('No changes to review'));
    const gen = [binary('pkg/__pycache__/a.pyc', [null, [900, false]], 'new file mode 100644\n'), file('dist/out.js', [[1, '+built\n']])];
    await s.again(say(gen));
    check('only generated files: listed, and said', (await s.text(s.nav)).startsWith('Generated files') && (await s.text(s.body)).startsWith('Only files that a build or a test run writes changed') && await s.card('dist/out.js').count() === 1, await s.text(s.body));
    await s.again(say([...gen, B()], { more: 1200 }));
    check('beside others they are folded away', await s.card('dist/out.js').count() === 0 && (await s.text(s.nav)).includes('2 generated files Show') && (await s.text(s.nav)).includes('and 1,200 more files'), await s.text(s.nav));
    await s.done();
  },
  async staging(b) {
    const s = await open(b, { uncommitted: say([A('', { staged: 1, pieces: [2, 0] }), B('two', { staged: 2 }), file('src/c.ts', [[1, '-c\n+C\n']])]) }), a = s.card('src/a.ts');
    same('what is staged shows', [await a.getByText('Partly staged').count(), await a.getByText('Staged', { exact: true }).count(), await a.getByText('Unstage', { exact: true }).count(), await a.getByText('Stage', { exact: true }).count(), await s.card('src/b.ts').getByText('Unstage file').count(), await s.card('src/c.ts').getByText('Stage file').count()], [1, 1, 1, 1, 1, 1]);
    check('and in the list', /a\.ts \+2 −2 src\/ partly staged .*b\.ts \+1 −1 src\/ staged .*3 files .*1 staged/.test(await s.text(s.nav)), await s.text(s.nav));
    await s.core(() => { window.__core.answer = () => null; });
    await a.getByText('Stage', { exact: true }).click(); await s.wait(40);
    check('its buttons wait for the answer', await a.getByText('Stage file').isDisabled() && await a.getByText('Unstage', { exact: true }).isDisabled());
    const act = await s.core(() => window.__core.acts.at(-1));
    same('the piece is sent as shown', [act.do, act.path, act.piece, act.head.split('\n')[0], act.stage], ['stage', 'src/a.ts', '@@ -40,3 +40,3 @@\n forty\n-old\n+new\n end\n', 'diff --git a/src/a.ts b/src/a.ts', undefined]);
    await s.set('uncommitted', say([A('', { staged: 2 }), B('two', { staged: 2 }), file('src/c.ts', [[1, '-c\n+C\n']])]));
    await s.core(() => { const m = window.__core.acts.at(-1), T = window.__TAURI_INTERNALS__; T.emit('tazuna-view', { tid: [...window.__SENT__].reverse().find((x) => x[0] === 'start')[1].tid, msg: { type: 'piece', req: m.req, ok: true } }); });
    await s.wait(250);
    same('then the review says the new state', [await a.getByText('Staged', { exact: true }).count(), await a.getByText('Partly staged').count(), await s.pane.getByText('2 staged').count()], [3, 0, 1]);
    await s.core(() => { window.__core.answer = () => ({ ok: true, undo: null }); });
    await a.getByText('Unstage file').click(); await s.wait();
    same('a whole file is sent without a piece', await s.core(() => { const m = window.__core.acts.at(-1); return [m.do, m.path, m.piece ?? null]; }), ['unstage', 'src/a.ts', null]);
    await s.done();
  },
  async revert(b) {
    const s = await open(b, { uncommitted: say([A(), B()]) }), a = s.card('src/a.ts'), n = () => s.core(() => window.__core.acts.map((m) => m.do));
    await s.core(() => { window.__core.answer = (m) => ({ ok: true, undo: m.do === 'revert' ? 7 : null }); });
    await a.getByText('Revert', { exact: true }).nth(1).click(); await s.wait(40);
    same('the first click only asks', [await n(), await a.getByText('Click again to revert').count()], [[], 1]);
    await s.set('uncommitted', say([B()]));
    await a.getByText('Click again to revert').click(); await s.wait(200);
    check('the second reverts, and says so with Undo', (await n()).join() === 'revert' && await s.p.getByText('Reverted a piece of src/a.ts').isVisible() && await s.card('src/a.ts').count() === 0, await n());
    await s.set('uncommitted', say([A(), B()]));
    await s.p.getByRole('button', { name: 'Undo', exact: true }).last().click(); await s.wait(200);
    same('Undo asks for that revert back', [await s.core(() => { const m = window.__core.acts.at(-1); return [m.do, m.undo ?? null]; }), await s.card('src/a.ts').count(), await s.p.getByText('src/a.ts is back as it was').count()], [['restore', 7], 1, 1]);
    // from the keyboard
    await s.card('src/b.ts').getByText('Revert file').click(); await s.card('src/b.ts').getByText('Click again to revert').click(); await s.wait(200);
    await s.p.keyboard.press('Control+z'); await s.wait(200); await s.p.keyboard.press('Control+z'); await s.wait();
    same('Control+Z takes the last one back, once', await n(), ['revert', 'restore', 'revert', 'restore']);
    // the file was edited between the two clicks: the core refuses, the pane says why and shows the file as it is
    await s.core(() => { window.__core.answer = () => ({ ok: false, error: 'src/b.ts has changed since you opened it here. Nothing was reverted; this is how it is now.' }); });
    await s.card('src/b.ts').getByText('Revert file').click(); await s.set('uncommitted', say([A(), B('edited meanwhile')])); await s.card('src/b.ts').getByText('Click again to revert').click(); await s.wait(200);
    check('refused, said, and shown as it is now', await s.p.getByText('Nothing was reverted; this is how it is now.').isVisible() && await s.row('b edited meanwhile').count() === 1 && !await s.card('src/b.ts').getByText('Revert file').isDisabled(), await s.text(s.card('src/b.ts')));
    await a.getByText('Revert file').click(); await s.wait(3200);
    same('an armed Revert goes back by itself', await a.getByText('Click again to revert').count(), 0);
    // Undo after another chat was opened goes to the chat that reverted
    await s.core(() => { window.__core.answer = (m) => ({ ok: true, undo: m.do === 'revert' ? 9 : null }); });
    await a.getByText('Revert file').click(); await a.getByText('Click again to revert').click(); await s.wait(200);
    await s.p.keyboard.press('Escape'); await s.wait(); await s.p.locator('aside a[title]').nth(4).click(); await s.wait(400);
    await s.p.getByRole('button', { name: 'Undo', exact: true }).last().click(); await s.wait(200);
    same('its Undo from another chat goes to the one that reverted', await s.core(() => { const [r, u] = window.__core.acts.slice(-2), ids = window.__core.tids.slice(-2); return [r.do, u.do, u.undo, ids[0] === ids[1], ids[0] !== [...window.__SENT__].reverse().find((x) => x[0] === 'start')?.[1].tid || 'same chat']; }), ['revert', 'restore', 9, true, true]);
    await s.done();
    const old = await open(b, { uncommitted: { text: A().text } }), o = old.card('src/a.ts');
    await o.getByText('Stage', { exact: true }).first().click(); await old.wait(400);
    same('an older core gets the patch as before', await old.core(() => { const m = window.__core.acts.at(-1); return [m.stage, m.do ?? null, m.patch.startsWith('diff --git a/src/a.ts') && m.patch.includes('+const maxTries')]; }), [true, null, true]);
    await old.done();
  },
  async revisions(b) {
    const s = await open(b, { uncommitted: say([A(), B(), file('src/c.ts', [[1, '-c\n+C\n']])]) }), box = (n) => s.card(n).getByRole('checkbox');
    for (const f of ['src/a.ts', 'src/b.ts']) await box(f).click();
    await s.again(say([A(), B('six again'), file('src/c.ts', [[1, '-c\n+C\n']])]));
    same('Viewed stays for the file that is the same, and goes with a word for the one that changed', [await box('src/a.ts').getAttribute('aria-checked'), await box('src/b.ts').getAttribute('aria-checked'), await s.card('src/b.ts').getByText('Changed since you viewed it').count(), await s.card('src/c.ts').getByText('Changed since').count(), await s.nav.getByText('1/3 viewed').count()], ['true', 'false', 1, 0, 1]);
    await box('src/b.ts').click(); same('viewed anew', await s.card('src/b.ts').getByText('Changed since').count(), 0);
    await s.card('src/a.ts').locator('button[aria-expanded]').click(); await s.wait();
    same('a viewed file can be looked at again and stays viewed', [await s.row('three').count(), await box('src/a.ts').getAttribute('aria-checked')], [1, 'true']);
    await box('src/a.ts').click(); await box('src/a.ts').click(); await box('src/a.ts').click(); await s.wait();
    // comments: one whose line moves, one whose line changes, a draft
    await s.comment('const maxTries', 'Keep the old name.'); await s.comment('b forty', '').catch(() => {});
    await s.comment(/^new$/, 'Why new?'); await s.comment(/^end$/, 'half a thought', 'Escape');
    same('three in the list, two to send', [await s.nav.locator('section button').count(), await s.pane.getByText('Send 2 comments').count(), await s.nav.getByText('draft', { exact: true }).count()], [3, 1, 1]);
    await s.again(say([file('src/a.ts', [[1, ' one\n+a line above\n+and another\n-const limit = await load(user, limit);\n+const maxTries = await load(user, maxTries);\n three\n'], [40, ' forty\n-old\n+newer\n end\n']]), B()]));
    same('the comment went down with its line', [await s.card('src/a.ts').getByText('Keep the old name.').count(), await s.nav.getByText('a.ts:4', { exact: true }).count()], [1, 1]);
    // a comment is there from every view, a draft in its own
    await s.set('branch', say([B()])); await s.pane.getByText('Branch', { exact: true }).click(); await s.wait();
    same('from another view: what is sent, and where it is', [await s.nav.locator('section button').count(), await s.nav.getByText('uncommitted', { exact: true }).count(), await s.pane.getByText('Send 2 comments').count()], [2, 2, 1]);
    await s.nav.getByText('Keep the old name.').click(); await s.wait(300);
    check('and a click goes there', await s.card('src/a.ts').getByText('Keep the old name.').isVisible() && await s.nav.locator('section button').count() === 3);
    const lost = s.pane.locator('section[aria-label="Comments on lines that changed"]');
    check('the one whose line changed is kept in sight', (await s.text(lost)).includes('src/a.ts:41 new You Why new?') && await s.nav.getByText('line changed').count() === 1, await s.text(s.pane));
    check('a draft stays with its line', await s.card('src/a.ts').getByText('half a thought').isVisible());
    // the file leaves the diff and comes back
    await s.again(say([B()])); same('a file gone from the diff: its comments are still there', [await lost.locator('button').count(), await s.pane.getByText('Send 2 comments').count()], [3, 1]);
    await s.again(say([A(), B()], { prefix: 'src/' })); same('and back on their lines with it', [await lost.count(), await s.card('src/a.ts').getByText('Why new?').count()], [0, 1]);
    // the diff is not changed under someone writing
    await s.comment('b seven', 'while I write', null);
    const asked = await s.core(() => window.__core.asked.length); await s.again(say([A(), B('three')], { prefix: 'src/' }));
    same('nothing is read again while a comment is written', [await s.core(() => window.__core.asked.length), await s.row('b two').count(), await s.pane.locator('textarea').inputValue()], [asked, 1, 'while I write']);
    await s.p.keyboard.press('Control+Enter'); await s.wait(200);
    same('and is once it is done', [await s.row('b three').count(), await s.card('src/b.ts').getByText('while I write').count()], [1, 1]);
    await s.p.keyboard.press('Escape'); await s.wait(200); await s.enter();
    same('closing keeps them all', [await s.pane.getByText('Send 3 comments').count(), await s.nav.locator('section button').count()], [1, 4]);
    await s.again(say([file('src/a.ts', [[40, ' forty\n-old\n+new\n end\n']]), B('three')], { prefix: 'src/' }));
    await s.pane.getByText('Send 3').click(); await s.wait(200);
    // the chat is at work, so the message waits in it
    const sent = await s.p.locator('main').innerText();
    check('sent from the project\'s folder, the changed line said', /- a\.ts line 41: Why new\?/.test(sent) && /- a\.ts line \d (\(the line has changed since\)): Keep the old name\./.test(sent) && /- b\.ts line 7: while I write/.test(sent) && !sent.includes('half a thought'), sent.slice(-900));
    await s.enter(); same('and the draft is what is left', [await s.nav.locator('section button').count(), await s.pane.getByText(/^Send \d/).count()], [1, 0]);
    await s.done();
  },
  async find(b) {
    const lock = file('web/yarn.lock', [[1, Array.from({ length: 80 }, (_, i) => `+needle-${i} "1.${i}"\n`).join('')]]), s = await open(b, { uncommitted: say([A(), B('needle'), lock, file('dist/needle.js', [[1, '+var needle\n']])]) });
    await s.card('src/b.ts').getByRole('checkbox').click(); await s.wait();
    same('a lock file starts folded and says so', [await s.card('web/yarn.lock').getByText('A lock file, 80 changed lines.').count(), await s.row('needle-3').count()], [1, 0]);
    await s.p.keyboard.press('Control+f'); const input = s.p.getByLabel('Find in this diff'), status = s.pane.locator('[role=status]');
    await input.fill('needle'); await s.wait(200);
    same('folded, viewed and generated files are searched, their names too', await s.text(status), '1 of 83');
    check('and the match\'s file unfolded, viewed as it was', await s.row('b needle').isVisible() && await s.card('src/b.ts').getByRole('checkbox').getAttribute('aria-checked') === 'true');
    const now = () => s.core(() => { const h = CSS.highlights?.get('tz-find-now'); return h ? [...h].map((r) => r.startContainer.parentElement.closest('[data-source-line]').textContent)[0] : null; });
    same('the match is marked', await now(), 'b needle');
    for (let i = 0; i < 30; i++) await s.p.keyboard.press('Enter'); await s.wait(200);
    same('thirty on, in the lock file', [await s.text(status), await now(), await s.seen(s.row('needle-29 '))], ['31 of 83', 'needle-29 "1.29"', true]);
    await s.p.keyboard.press('Shift+Enter'); for (let i = 0; i < 30; i++) await s.p.keyboard.press('Shift+Enter'); await s.wait(250);
    same('back past the first to the last, a generated file', [await s.text(status), await now(), await s.card('dist/needle.js').count()], ['83 of 83', 'var needle', 1]);
    await input.fill('maxtries'); await s.wait(200); same('any case; two on one line', [await s.text(status), await now()], ['1 of 2', 'const maxTries = await load(user, maxTries);']);
    await input.fill('revert'); await s.wait(200); same('the buttons\' words are no matches', await s.text(status), 'No matches');
    await s.p.keyboard.press('Escape'); await s.wait(); await s.pane.getByText('Split', { exact: true }).click(); await s.wait(); await s.p.keyboard.press('Control+f'); await input.fill('forty'); await s.wait(200);
    same('split: a line in both columns is one match', [await s.text(status), await s.row('forty').count()], ['1 of 1', 1]);
    await s.p.keyboard.press('Escape'); await s.pane.getByText('Unified', { exact: true }).click(); await s.done();
  },
  // what changed inside a line, in marks that stop where the line stayed the same
  async words(b) {
    const s = await open(b, { uncommitted: say([A(), file('src/d.ts', [[1, '-alpha beta\n+gamma delta\n-end();\n\\ No newline at end of file\n+end(1);\n']])]) });
    same('two changes, two marks', await s.pane.locator('mark').allInnerTexts(), ['limit', 'limit', 'maxTries', 'maxTries', '1']);
    check('the missing newline is said in words, outside a comment\'s reach', await s.pane.getByText('No newline at the end of the file').count() === 1 && await s.pane.getByLabel(/Comment on/).count() === 12, await s.pane.getByLabel(/Comment on/).count());
    same('a removed line is called one', await s.pane.getByLabel('Comment on removed line 41').count(), 1);
    await s.done();
  },
  async place(b) {
    const many = (n, grow = 0) => say(Array.from({ length: n }, (_, i) => file(`src/f${i}.ts`, [[1, ` top ${i}\n${i === 1 ? '+grown\n'.repeat(grow) : ''}${`-old ${i}\n+new ${i}\n`.repeat(8)}`]])));
    const s = await open(b, { uncommitted: many(20) }), top = (n) => s.card(n).evaluate((el) => Math.round(el.getBoundingClientRect().top - el.parentElement.getBoundingClientRect().top));
    await s.nav.getByText('f12.ts').click(); await s.wait(500); await s.body.evaluate((el) => { el.scrollTop += 60; }); await s.wait();
    const was = await top('src/f12.ts'); await s.again(many(20, 30));
    same('what is read stays when a file above it grows', await top('src/f12.ts'), was);
    await s.again(say(JSON.parse(JSON.stringify(many(20, 30))).files.map((facts, i) => i).filter((i) => i !== 3).map((i) => file(`src/f${i}.ts`, [[1, ` top ${i}\n${i === 1 ? '+grown\n'.repeat(30) : ''}${`-old ${i}\n+new ${i}\n`.repeat(8)}`]]))));
    check('and when one above it goes', Math.abs(await top('src/f12.ts') - was) <= 1, [await top('src/f12.ts'), was]);
    await s.p.keyboard.press('j'); await s.wait(400); await s.p.keyboard.press('j'); await s.wait(400);
    check('j goes piece by piece', await s.card('src/f1.ts').locator('[data-piece]').evaluate((el) => getComputedStyle(el).boxShadow !== 'none'));
    await s.p.keyboard.press('v'); await s.wait(); same('v marks the file it is in', await s.card('src/f1.ts').getByRole('checkbox').getAttribute('aria-checked'), 'true');
    // the agent works on meanwhile: read again when its work changes something
    const asked = () => s.core(() => window.__core.asked.length), n = await asked();
    await s.p.keyboard.press(']'); await s.wait(300); same('stepping reads nothing', await asked(), n);
    // a repository that takes long to read: five asks while one is on its way are one more
    await s.core(() => { window.__core.wait = 400; }); await s.core(() => { for (let i = 0; i < 5; i++) dispatchEvent(new Event('focus')); }); await s.wait(1100);
    same('one reading at a time, and once more after it', await asked(), n + 2);
    await s.done();
  },
  // 20,000 lines in one file, 200 files, and a file too big to send with the rest
  async big(b) {
    const L = (i, w) => `const value${i} = ${w}(${i}); // step ${i}\n`, huge = (n, at = 0) => Array.from({ length: n / 2 }, (_, i) => `-${L(at + i, 'compute')}`).join('') + Array.from({ length: n / 2 }, (_, i) => `+${L(at + i, 'measure')}`).join('');
    const files = [file('first.ts', [[1, huge(1400)]]), ...Array.from({ length: 200 }, (_, i) => file(`src/f${i}.ts`, [[1, huge(80, i * 100)], [900, huge(20, i * 100 + 50)]])), file('data.sql', [], { head: '--- a/data.sql\n+++ b/data.sql\n', facts: { left_out: 5_617_936, added: 60_000, removed: 60_000 } })];
    const s = await open(b, {}, { scope: null }); await s.set('uncommitted', say(files));
    const ms = await s.core(async () => { const t = performance.now(); [...document.querySelectorAll('section[aria-label="Review changes"] button')].find((x) => x.textContent === 'Uncommitted').click(); while (!document.querySelector('[data-piece]')) await new Promise((r) => setTimeout(r, 4)); await new Promise((r) => requestAnimationFrame(() => setTimeout(r, 0))); return performance.now() - t; });
    const count = () => s.pane.evaluate((el) => el.querySelectorAll('*').length);
    check('a big review opens quickly and draws a part of itself', ms < 1500 && await count() < 60_000, `${Math.round(ms)} ms, ${await count()} elements`);
    const line = (name) => s.card(name).evaluate((el) => Math.round(el.getBoundingClientRect().top - el.parentElement.getBoundingClientRect().top));
    await s.nav.getByText('f150.ts').click(); await s.wait(350);
    check('a jump far down lands on the file, drawn', Math.abs(await line('src/f150.ts')) <= 18 && await s.row('const value15000 = compute').isVisible(), await line('src/f150.ts'));
    // up into parts not drawn before: what is in view does not jump
    let worst = 0; for (let i = 0; i < 12; i++) { const r = await s.body.evaluate(async (el) => { const at = [...el.querySelectorAll('[data-source-line]')].find((x) => x.getBoundingClientRect().top > el.getBoundingClientRect().top + 300), y = at.getBoundingClientRect().top; el.scrollTop -= 500; await new Promise((r) => setTimeout(r, 60)); return at.getBoundingClientRect().top - y - 500; }); worst = Math.max(worst, Math.abs(r)); }
    check('scrolling up into what was not drawn yet does not jump', worst <= 2, worst);
    // a letter in a comment does not draw the review again
    await s.nav.getByText('first.ts').click(); await s.wait(300); await s.comment('const value3 = compute', '', null);
    const type = await s.core(async () => { const t = document.querySelector('section[aria-label="Review changes"] textarea'), set = Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, 'value').set, all = []; for (let i = 0; i < 12; i++) { const a = performance.now(); set.call(t, 'x'.repeat(i + 1)); t.dispatchEvent(new Event('input', { bubbles: true })); await new Promise((r) => setTimeout(r, 0)); all.push(performance.now() - a); } return all.sort((a, b) => a - b)[6]; });
    check('a letter typed is quick', type < 30, `${type.toFixed(1)} ms`);
    await s.p.keyboard.press('Escape'); await s.wait();
    await s.p.keyboard.press('Control+f'); await s.p.getByLabel('Find in this diff').fill('value19955 = measure'); await s.wait(400);
    same('Find reaches a line far off', [await s.text(s.pane.locator('[role=status]')), await s.seen(s.row('const value19955 = measure').first())], ['1 of 1', true]);
    await s.body.evaluate((el) => { el.scrollTop -= 3000; }); const y = await s.body.evaluate((el) => el.scrollTop); await s.wait(300);
    check('and lets go when scrolled away', Math.abs(await s.body.evaluate((el) => el.scrollTop) - y) < 400, [y, await s.body.evaluate((el) => el.scrollTop)]);
    await s.p.keyboard.press('Escape');
    // the one left out
    const sql = s.card('data.sql'); check('a file too big says so, and can still be staged', (await s.text(sql)).includes('120,000 changed lines, 5.6 MB of diff.') && await sql.getByText('Stage file').count() === 1 && (await s.text(sql)).includes('+60,000'), await s.text(sql));
    await s.p.evaluate((t) => { window.__core.alone['data.sql'] = { text: t, files: [{ path: 'data.sql' }] }; window.__core.wait = 150; }, `${files.at(-1).text}@@ -1,6000 +1,6000 @@\n${huge(12000, 70000)}`);
    await sql.getByRole('button', { name: 'Show', exact: true }).click(); await s.wait(50); check('Show asks for it alone', (await s.text(sql)).includes('Loading its diff'), await s.text(sql));
    await s.wait(400); check('and then has its lines', await s.row('const value70000 = compute').count() === 1 && await s.core(() => window.__core.asked.at(-1).file) === 'data.sql' && await count() < 120_000, `${await count()} elements`);
    await s.done();
  },
  async narrow(b) {
    for (const [w, theme] of [[760, 'light'], [960, 'dark']]) {
      const s = await open(b, { uncommitted: say([file('packages/service/src/components/very/deep/folder/with-a-long-name.test.ts', [[1, '-a\n+b\n'], [90, '-c\n+d\n']], { facts: { staged: 1, pieces: [2, 0] }, from: 'packages/service/src/components/other/folder/with-a-long-name.ts' }), A('', { staged: 2 })]) }, { w, theme });
      const wide = await s.pane.evaluate((el) => [...el.querySelectorAll('*')].filter((x) => { const r = x.getBoundingClientRect(), p = el.getBoundingClientRect(); return r.width && (r.right > p.right + 1 || r.left < p.left - 1); }).length);
      same(`nothing runs out of a ${w} px window`, [wide, await s.body.evaluate((el) => window.__wide(el))], [0, 0]);
      check(`its buttons are whole at ${w} px`, await s.pane.locator('button:visible').evaluateAll((l) => l.every((x) => x.scrollWidth <= x.clientWidth + 1 || x.querySelector('.truncate') || x.className.includes('truncate'))));
      await s.done();
    }
  },
};

(async () => {
  const browser = require('./tiles.cjs')(await require(process.env.PW || 'playwright')[engine].launch(), check);
  const names = Object.keys(tests).filter((n) => !only || only.includes(n));
  // three at a time: more made timings fail on a busy machine
  await Promise.all(Array.from({ length: 3 }, async () => { for (let n; (n = names.shift());) await tests[n](browser).catch((e) => check(`${n} ran to its end`, false, String(e).split('\n').slice(0, 3).join(' | '))); }));
  console.log(`${results.filter(Boolean).length}/${results.length} passed`);
  await browser.close();
  if (results.includes(false)) process.exitCode = 1;
})();
