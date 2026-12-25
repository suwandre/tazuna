// What is wider than an answer (code, a table) moves sideways in a box of its own. Of such a box the Mac's engine keeps a
// picture of all of it, twice, while the conversation is open, seen or not: 35 MB for 80 lines of code. `data-wide` says
// which boxes do move; styles.css has those drawn in tiles, only what can be seen (`.tz-long`). The observer hears of a new
// width after the layout and before anything is drawn: also while the code is still being written.
const boxes = typeof CSS === "undefined" || !CSS.supports("font: -apple-system-body") ? null : new ResizeObserver((all) => {
  // (every width read before any is written: the page is laid out once)
  const now = all.map(({ target }) => { const box = target.closest("pre, .table-wrap"); return [box, !!box && box.scrollWidth > box.clientWidth] as const; });
  for (const [box, wide] of now) box?.toggleAttribute("data-wide", wide);
});

/** The ref of what makes the box wide: its lines, or the table. */
export const wide = (el: Element | null) => { if (el) boxes?.observe(el); return () => { if (el) boxes?.unobserve(el); }; };
