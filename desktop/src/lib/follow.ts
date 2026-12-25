// A page that grows at its end (the transcript). At its end it follows what comes; anywhere else it holds what is being read
// where it stands, whatever happens around it: a reply's steps folding above its answer, older messages no longer drawn,
// earlier ones coming in, a picture loading, the column getting narrower. It moved by 210, 1,985 and about 12,000 px in the
// first three (review 31). The browser's own scroll anchoring is off here: WebKit has none, and it fought the following.
import { useEffect, useLayoutEffect, useRef, useState, type PointerEvent, type MouseEvent, type WheelEvent } from "react";

const PRESS_MS = 400; // a fold's own time to open or shut, and some
const RISE_MS = 220; // from a turn of the wheel or a key until the page has gone up, and some
/** Sent (bubbling) from a place in the page just before it is scrolled to: the find bar's match. */
export const GOES = "tazuna-goes";
const UP = ["PageUp", "Home", "ArrowUp"]; // (and Shift+Space; with Cmd or Option they are the first two)

/** What a reader has at the top of the page: a message, the block of its answer (-1: the message itself), and how far down it
 * stands. */
type Place = { msg: number; block: number; off: number };
// where each conversation was left, while the window is open: gone to another one and back, or its core closed or crashed
// meanwhile, it opened at its end (review 46). One left at its end has none
const PLACES = new Map<string, Place>();
const BLOCKS = ":scope > .prose-answer > *";

/** `busy`: a reply is being written, so a step opened at the end takes the page off it only when it is no small one. `id`: the
 * conversation, for its place. */
export function useFollow(busy: boolean, id?: string) {
  const box = useRef<HTMLElement>(null), body = useRef<HTMLDivElement>(null);
  // scrolled well up from the end: a way back down (new output no longer pulls the page there)
  const [away, setAway] = useState(false);
  // `kept`: what is in view and where it stands in the content (not on screen, so a scroll whose event is still to come is
  // no movement). `press`: a control just clicked (`data-holds`: or what it is in), which stays under the pointer. `down`: a press or a drag going on.
  // `picked`: the words selected in it, as getSelection() has them
  const at = useRef({ follow: true, top: 0, kept: [] as [Element, number][], press: null as Element | null, down: false, picked: null as [Node, number, Node, number] | null,
    // (`go`: until when; a second press starts it anew, the first one's end let the page go in the middle of it)
    go: 0 as ReturnType<typeof setTimeout> | number,
    // on its way up (`rise`): until when, and the scroll position it began at
    rise: 0 as ReturnType<typeof setTimeout> | number, start: 0,
    // the scroll position `kept` was taken at, and the place to go back to once its message is there
    from: 0, want: (id ? PLACES.get(id) : undefined) ?? null as Place | null }).current;
  const named = useRef(id);
  named.current = id;
  const gap = () => { const el = box.current!; return el.scrollHeight - el.scrollTop - el.clientHeight; };
  const selected = () => !!at.picked?.[0].isConnected;
  const stand = (e: Element) => e.getBoundingClientRect().top - box.current!.getBoundingClientRect().top + box.current!.scrollTop;
  const keep = (off = 0) => {
    const r = box.current!.getBoundingClientRect(), seen = (e: Element) => { const b = e.getBoundingClientRect(); return b.height > 0 && b.bottom > r.top && b.top < r.bottom; };
    const rows = [...box.current!.querySelectorAll("[data-msg]")].filter(seen);
    // an answer's blocks first: its message starts above its steps, and those fold
    const parts = rows.flatMap((m) => [...m.querySelectorAll(BLOCKS)].filter(seen)).slice(0, 4);
    at.kept = [...(at.press ? [at.press] : []), ...parts, ...rows].map((e) => [e, stand(e) - off]);
    at.from = box.current!.scrollTop;
  };
  /** Where the reader is, from what was in view (also when that is no longer drawn); null at the end. */
  const place = (): Place | null => {
    if (at.follow) return null;
    for (const [e, top] of at.kept) {
      const m = e.closest<HTMLElement>("[data-msg]"), block = m ? [...m.querySelectorAll(BLOCKS)].indexOf(e) : -1;
      if (m && (m === e || block >= 0)) return { msg: Number(m.dataset.msg), block, off: top - at.from };
    }
    return null;
  };
  /** The page back to where what is read stands on screen. A part of a pixel it could not go waits for the next time (a
   * fold's eleven frames added up to 5 px). */
  const hold = () => {
    const el = box.current!, was = el.scrollTop, k = at.kept.find(([e]) => e.isConnected && e.getClientRects().length), by = k ? stand(k[0]) - k[1] : 0;
    if (Math.abs(by) >= 0.5) el.scrollTop += by;
    const went = el.scrollTop - was, off = by - went;
    at.start += went; // (the page's own way is none of the reader's)
    keep(Math.abs(off) < 1 ? off : 0);
  };
  /** React writes a growing text anew, and a selection in it was gone (Chromium) or began at its start (WebKit). */
  const reselect = () => {
    const p = at.picked, s = getSelection();
    if (!p || !s || !p[0].isConnected || !p[2].isConnected || p[1] > (p[0].nodeValue ?? "").length || p[3] > (p[2].nodeValue ?? "").length) return;
    if (s.isCollapsed || (p[1] > 0 && s.anchorOffset === 0) || (p[3] > 0 && s.focusOffset === 0)) s.setBaseAndExtent(...p);
  };
  const settle = () => {
    const el = box.current;
    if (!el) return;
    // all of it gone from under the reader (its core starts again): back there once it is drawn again
    if (at.kept.length && at.kept.every(([e]) => !e.isConnected)) at.want = place() ?? at.want;
    reselect();
    if (at.follow && !at.press && !at.down && !selected()) el.scrollTop = el.scrollHeight;
    else {
      // words selected or a step opened at the end, and the reply has gone on below: from here the reader is up the page
      if (at.follow && gap() > (at.press && !busy ? 1 : 40) && (at.press || selected())) at.follow = false;
      hold();
    }
    // (the end came up to the reader: messages taken back, a fold shut)
    if (gap() <= 1 && !at.rise) at.follow = true;
    at.top = el.scrollTop;
    setAway(gap() > 240);
  };
  const now = useRef(settle);
  now.current = settle;
  /** Up the page by the wheel, a key or to a match: it follows no more from here, not from the scroll itself. WebKit tells of
   * that a frame or more later, and by then a page following a reply being written was back at its end (two of three turns
   * of the wheel, PageUp nearly always, a match of the find bar in both engines; review 55). One that has not gone up after
   * all follows again. */
  const rise = () => {
    if (!at.follow) return;
    const el = box.current!;
    at.follow = false; at.start = at.top; // (the wheel's event may come after its scroll: from where the page was last)
    clearTimeout(at.rise);
    at.rise = setTimeout(() => { at.rise = 0; if (el.scrollTop >= at.start) at.follow = true; if (box.current) now.current(); }, RISE_MS);
  };
  const rising = useRef(rise);
  rising.current = rise;
  // before the paint, so nothing is drawn where it will not stay
  useLayoutEffect(settle);
  useLayoutEffect(() => () => {
    const p = at.want ?? place(), of = named.current;
    if (of) { if (p) PLACES.set(of, p); else PLACES.delete(of); }
  }, []);
  // and when the page or what is in it changes size with no render here: a fold, a picture, the work panel sliding open
  useEffect(() => {
    const ro = new ResizeObserver(() => now.current()), up = () => { at.down = false; }, ends = ["pointerup", "pointercancel", "dragend", "blur"];
    const pick = () => {
      const s = getSelection(), [a, b] = [s?.anchorNode, s?.focusNode];
      at.picked = s && a && b && !s.isCollapsed && box.current?.contains(a) ? [a, s.anchorOffset, b, s.focusOffset] : null;
    };
    const press = () => { at.picked = null; }; // (a click lets the words go; its selectionchange comes later)
    // (with nothing focused they go to the body, and scroll what was clicked last)
    const key = (e: KeyboardEvent) => {
      const on = e.target as Element, el = box.current;
      if ((UP.includes(e.key) || (e.key === " " && e.shiftKey)) && el && (on === document.body || el.contains(on)) && !on.closest("input, textarea, [contenteditable]")) rising.current();
    };
    const goes = () => rising.current(), el = box.current;
    document.addEventListener("selectionchange", pick);
    window.addEventListener("pointerdown", press, true);
    window.addEventListener("keydown", key, true);
    el?.addEventListener(GOES, goes);
    for (const e of [box.current, body.current]) if (e) ro.observe(e);
    for (const t of ends) window.addEventListener(t, up);
    return () => {
      ro.disconnect();
      for (const t of ends) window.removeEventListener(t, up);
      document.removeEventListener("selectionchange", pick);
      window.removeEventListener("pointerdown", press, true);
      window.removeEventListener("keydown", key, true);
      el?.removeEventListener(GOES, goes);
      clearTimeout(at.rise);
    };
  }, []);
  return {
    box, body, away,
    /** what is drawn may change under the reader (older messages dropped): only while the page follows */
    free: () => at.follow && !at.press && !at.down && !selected(),
    /** the message to have drawn before `back` (null: nowhere to go back to) */
    want: () => at.want?.msg ?? null,
    /** to where this conversation was left */
    back: () => {
      const p = at.want, el = box.current, m = p && el?.querySelector(`[data-msg="${p.msg}"]`);
      if (!p || !el || !m) return;
      const e = m.querySelectorAll(BLOCKS)[p.block] ?? m;
      at.want = null; at.follow = false;
      el.scrollTop += e.getBoundingClientRect().top - el.getBoundingClientRect().top - p.off;
      keep(); at.top = el.scrollTop; setAway(gap() > 240);
    },
    /** the page stays here (earlier messages asked for, a jump to one) */
    stay: () => { at.follow = false; at.press = null; at.want = null; clearTimeout(at.rise); at.rise = 0; },
    /** to the end and following; `glide` where nothing is being written */
    toEnd: (glide = false) => {
      at.follow = true; at.press = null; at.want = null; clearTimeout(at.rise); at.rise = 0;
      box.current?.scrollTo({ top: box.current.scrollHeight, behavior: glide && !matchMedia("(prefers-reduced-motion: reduce)").matches ? "smooth" : "auto" });
    },
    on: {
      // only a scroll up stops the following, however short (a slow one was pulled back 20 times a second), and only the end
      // starts it again
      onScroll: () => {
        const top = box.current!.scrollTop, left = gap(), was = at.follow;
        if (top < at.top && left > 1) at.follow = false;
        else if (!at.rise && (left <= 1 || (left < 40 && top > at.top))) at.follow = true;
        at.top = top;
        // (a fold may have moved since the last look: while the page is held, that is put right first)
        if (was || at.follow) keep(); else { hold(); at.top = box.current!.scrollTop; }
        setAway(left > 240);
      },
      // (not over a box in it that goes up itself, nor for a pinch)
      onWheel: (e: WheelEvent) => {
        if (!(e.deltaY < 0) || e.ctrlKey || !at.follow) return;
        for (let n = e.target as Element | null; n && n !== box.current; n = n.parentElement) if (n.scrollTop > 0) return;
        rise();
        // (the page went to its end between the scroll and this event of it: that scroll is gone, and made up for)
        const el = box.current!, by = e.deltaY;
        setTimeout(() => { if (at.rise && el.scrollTop >= at.start) el.scrollTop = at.start + by; }, 60);
      },
      // (not on the scrollbar: Chromium does not say when it is let go)
      onPointerDown: (e: PointerEvent) => { if (e.button === 0 && e.clientX < box.current!.getBoundingClientRect().left + box.current!.clientWidth) { at.down = true; keep(); } },
      onClickCapture: (e: MouseEvent) => {
        const b = (e.target as Element).closest("[aria-expanded], [data-more], [data-holds]");
        if (!b) return;
        at.press = b;
        keep();
        clearTimeout(at.go);
        at.go = setTimeout(() => { if (at.press === b) { at.press = null; now.current(); } }, PRESS_MS);
      },
    },
  };
}
