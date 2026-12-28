// What scrolls, as the Mac's engine draws it: in one piece up to 2,048 px, in tiles past them, and it never gives the piece back
// when an area goes from one to the other while it can be scrolled (`.tz-tiles` in styles.css, review 55). Every window of the
// browser given has `__wide(e)`: how far an area goes to the side without the point the class puts there. In WebKit each frame
// is looked at too: an area that goes from one to the other with neither the class nor `data-wide` (lib/wide.ts) fails the run.
// (Not the message box: a text field takes no such class, and only a text of a hundred lines and one more pasted do it.)
//   const browser = tiles(await playwright.webkit.launch(), check)
const page = (watch) => {
  window.__wide = (e) => { const on = e.classList.contains('tz-tiles'); e.classList.remove('tz-tiles'); const by = e.scrollWidth - e.clientWidth; if (on) e.classList.add('tz-tiles'); return by; };
  if (!watch) return;
  const was = new WeakMap(), moves = /auto|scroll/, look = () => {
    for (const e of document.querySelectorAll('[class*="overflow-auto"]:not(textarea), [class*="overflow-y-auto"]:not(textarea), .prose-answer pre, .table-wrap')) {
      const s = getComputedStyle(e), on = (moves.test(s.overflowY) && e.scrollHeight > e.clientHeight) || (moves.test(s.overflowX) && e.scrollWidth > e.clientWidth);
      const now = !on ? 0 : Math.max(e.scrollWidth, e.scrollHeight) > 2048 ? 2 : 1, before = was.get(e); was.set(e, now);
      if (before && now && before !== now && !e.hasAttribute('data-wide')) window.__past(`${e.closest('[aria-label]')?.getAttribute('aria-label') ?? ''} <${e.tagName.toLowerCase()} class="${String(e.className).slice(0, 70)}"> ${e.scrollWidth} x ${e.scrollHeight}`);
    }
    requestAnimationFrame(look);
  };
  requestAnimationFrame(look);
};
module.exports = (browser, check) => {
  const watch = browser.browserType().name() === 'webkit', said = new Set();
  const past = (what) => { const name = what.replace(/> .*$/, '>'); if (said.has(name)) return; said.add(name); check('what scrolls gets past 2,048 px as `tz-tiles`', false, what); };
  const real = browser.newContext.bind(browser); // (its newPage makes its context with it)
  browser.newContext = async (o) => { const made = await real(o); if (watch) await made.exposeFunction('__past', past); await made.addInitScript(page, watch); return made; };
  return browser;
};
