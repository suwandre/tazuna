import { ChevronDown, ChevronUp, Search, X } from "lucide-react";
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { GOES } from "../lib/follow";
import { menuKeys } from "../lib/tazuna";

/** The window event that opens the find bar (the macOS menu's Find…; Ctrl+F elsewhere is caught here). */
export const FIND = "tazuna-find";
// the CSS Custom Highlight API marks matches without touching the page's nodes (WebKit since Safari 17.2); without it a
// match is still scrolled to and counted
const marks = typeof CSS !== "undefined" && "highlights" in CSS;

// the blocks a match does not run across: within one, its text is searched whole, whatever its spans (review 18: "green tea"
// was no match in "Fresh **green** tea")
// (what is no part of it: hidden words, and the window's own on a code block and under a table)
const OWN = "[aria-hidden=true], .code-head, .tz-table-tools, .tz-chart-by";
const BLOCK = "p,li,pre,h1,h2,h3,h4,h5,h6,td,th,blockquote,summary,button,dt,dd,figcaption,div";

/** `s` folded for a match (lower case, any space a space), and each folded unit's start and end in `s`. A letter whose
 * lower case is longer keeps its place (review 18: "İ" is two units lowered, and the offsets past it threw IndexSizeError,
 * which unmounted the window). */
export function fold(s: string) {
  let out = "";
  const from: number[] = [], to: number[] = [];
  for (let i = 0; i < s.length;) {
    const ch = String.fromCodePoint(s.codePointAt(i)!), f = /\s/.test(ch) ? " " : ch.toLowerCase();
    for (let k = 0; k < f.length; k++) { from.push(i); to.push(i + ch.length); }
    out += f; i += ch.length;
  }
  return { out, from, to };
}

/** Find in the conversation (review 16: Cmd+F did nothing; the palette searches titles only). Over the transcript's top
 * right: what is drawn in it is searched (folded steps and earlier messages not shown are not), matches marked, the current
 * one scrolled into the middle. Enter and the arrows go to the next one, Shift+Enter back, Esc closes and gives the focus
 * back to where it was. */
export function FindBar({ rootSelector = "[data-find-root]", placeholder = "Find in this conversation", activeWhen, file }: {
  rootSelector?: string; placeholder?: string; activeWhen?: () => boolean;
  /** Text not all of which is drawn (a long file, the review's folded and far files): matches are counted in `lines`, marked
   * in the rows that are drawn (`data-source-line`, from 1), and `reveal` draws the row of one that is not; `start` says
   * that it did. */
  file?: { lines: string[]; start: number; reveal: (line: number) => void };
} = {}) {
  const [open, setOpen] = useState(false);
  const [q, setQ] = useState("");
  const [n, setN] = useState(0);
  const [at, setAt] = useState(0);
  const input = useRef<HTMLInputElement>(null);
  // Prefix counts (one number per line, not one Range per hit in a large file).
  const counts = useMemo(() => {
    if (!file || !open || !q.trim()) return null;
    const needle = fold(q.trim()).out, sums = [0];
    for (const line of file.lines) {
      const text = /[^\x20-\x7e]/.test(line) ? fold(line).out : line.toLowerCase();
      let count = sums[sums.length - 1];
      for (let i = text.indexOf(needle); i >= 0; i = text.indexOf(needle, i + needle.length)) count++;
      sums.push(count);
    }
    return sums;
  }, [file?.lines, open, q]);
  // the matches that are drawn, by their number (a line in both columns of a split review is there twice: `twins`)
  const ranges = useRef(new Map<number, Range>());
  // a match was asked for that was not drawn yet: gone to once it is, and only then (a row drawn by scrolling pulled back)
  const wanted = useRef(false);
  const atRef = useRef(0);
  // what had the focus when the bar opened: it goes back there on close (review 17: the body kept it)
  const back = useRef<HTMLElement | null>(null);
  atRef.current = at;
  const activeRef = useRef(activeWhen);
  activeRef.current = activeWhen;
  useEffect(() => {
    const allowed = () => {
      if (activeRef.current) return activeRef.current();
      if (document.querySelector("[role=dialog]:not(.tz-out), [role=alertdialog]:not(.tz-out)")) return false;
      if (rootSelector === "[data-find-root]") {
        if (document.querySelector("section[aria-label='Review changes'], [data-peek-dialog]")) return false;
        if (document.activeElement?.closest(".xterm")) return false;
      }
      return true;
    };
    const show = () => {
      if (!allowed()) return;
      if (!document.activeElement?.closest("[role=search]")) back.current = document.activeElement as HTMLElement | null;
      setOpen(true);
      requestAnimationFrame(() => { input.current?.focus(); input.current?.select(); });
    };
    const key = (e: KeyboardEvent) => {
      if (!menuKeys && (e.ctrlKey || e.metaKey) && !e.shiftKey && !e.altKey && e.key.toLowerCase() === "f") {
        if ((e.target as Element | null)?.closest?.(".xterm")) return;
        if (!allowed()) return;
        e.preventDefault(); show();
      }
    };
    window.addEventListener(FIND, show);
    window.addEventListener("keydown", key);
    return () => { window.removeEventListener(FIND, show); window.removeEventListener("keydown", key); };
  }, [rootSelector]);
  const clear = () => {
    if (marks) { CSS.highlights.delete("tz-find"); CSS.highlights.delete("tz-find-now"); }
    ranges.current = new Map();
  };
  const go = (k: number) => {
    const total = counts ? counts[counts.length - 1] : ranges.current.size;
    if (!total) return;
    const i = ((k % total) + total) % total;
    atRef.current = i;
    setAt(i);
    const hit = ranges.current.get(i);
    if (!hit) {
      if (counts && file && !wanted.current) { wanted.current = true; file.reveal(counts.findIndex((end) => end > i)); }
      return;
    }
    wanted.current = false;
    if (marks) CSS.highlights.set("tz-find-now", new Highlight(hit));
    hit.startContainer.parentElement?.dispatchEvent(new Event(GOES, { bubbles: true })); // (the page may be following a reply)
    hit.startContainer.parentElement?.scrollIntoView({ block: "center", behavior: file || matchMedia("(prefers-reduced-motion: reduce)").matches ? "auto" : "smooth" });
  };
  const step = (k: number) => { wanted.current = false; go(k); };
  /** Finds and marks what is drawn; `keep`: the same words again, after the page changed. */
  const search = (text: string, keep = false) => {
    clear();
    const root = document.querySelector(rootSelector), t = fold(text.trim()).out;
    if (!root || !t) { setN(0); setAt(0); return; }
    let found: Range[] = [];
    const twins: Range[] = [];
    // a block's text nodes in a row, searched as one text; each folded unit knows its node and offsets there
    let text_ = "", nodes: Node[] = [], from: number[] = [], to: number[] = [], block: Element | null = null;
    const flush = () => {
      for (let i = text_.indexOf(t); i >= 0; i = text_.indexOf(t, i + t.length)) {
        const j = i + t.length - 1;
        try {
          const r = document.createRange();
          r.setStart(nodes[i], from[i]); r.setEnd(nodes[j], to[j]);
          found.push(r);
        } catch { /* a node gone since: not a match, never a blank window */ }
      }
      text_ = ""; nodes = []; from = []; to = [];
    };
    const read = (el: Element) => {
      const walk = document.createTreeWalker(el, NodeFilter.SHOW_TEXT, { acceptNode: (nd) => (nd.parentElement?.closest(OWN) ? NodeFilter.FILTER_REJECT : NodeFilter.FILTER_ACCEPT) });
      for (let nd = walk.nextNode(); nd; nd = walk.nextNode()) {
        const b = nd.parentElement?.closest(BLOCK) ?? null;
        if (b !== block) { flush(); block = b; }
        const f = fold(nd.nodeValue ?? "");
        text_ += f.out;
        for (let k = 0; k < f.out.length; k++) { nodes.push(nd); from.push(f.from[k]); to.push(f.to[k]); }
      }
      flush();
    };
    if (counts) {
      for (const el of root.querySelectorAll<HTMLElement>("[data-source-line]")) {
        const line = +el.dataset.sourceLine!, first = counts[line - 1], n = counts[line] - first;
        if (!(n > 0)) continue;
        found = []; read(el);
        found.slice(0, n).forEach((r, k) => { if (ranges.current.has(first + k)) twins.push(r); else ranges.current.set(first + k, r); });
      }
    } else { read(root); found.forEach((r, k) => ranges.current.set(k, r)); }
    const total = counts ? counts[counts.length - 1] : found.length;
    setN(total);
    if (marks && ranges.current.size) {
      const highlight = new Highlight();
      for (const r of [...ranges.current.values(), ...twins]) highlight.add(r);
      CSS.highlights.set("tz-find", highlight);
    }
    if (!total) { setAt(0); return; }
    if (!keep) wanted.current = false;
    const i = keep ? Math.min(atRef.current, total - 1) : 0, now = ranges.current.get(i);
    // the rest of a page that is not all drawn came into view: marked, not gone to
    if (file && keep && !wanted.current) { atRef.current = i; setAt(i); if (marks && now) CSS.highlights.set("tz-find-now", new Highlight(now)); }
    else go(i);
  };
  const lastQuery = useRef("");
  useLayoutEffect(() => {
    if (open) search(q, !!file && lastQuery.current === q);
    lastQuery.current = open ? q : "";
  }, [q, open, file?.start, file?.lines]);
  // the conversation moves on while the bar is open (a reply streams): searched again, the place kept
  useEffect(() => {
    const root = document.querySelector(rootSelector);
    if (!open || !q.trim() || !root) return;
    let t: ReturnType<typeof setTimeout> | undefined;
    const mo = new MutationObserver(() => { clearTimeout(t); t = setTimeout(() => search(q, true), file ? 60 : 300); });
    mo.observe(root, { childList: true, subtree: true, characterData: true });
    return () => { mo.disconnect(); clearTimeout(t); };
  }, [open, q, rootSelector, file?.lines]);
  const close = () => {
    clear(); setOpen(false); setN(0);
    const to = back.current?.isConnected ? back.current : document.querySelector<HTMLElement>("textarea[aria-label=Message]");
    requestAnimationFrame(() => to?.focus());
  };
  // Esc closes FindBar even after clicking into the transcript (unless a modal/menu sits above it)
  const closeRef = useRef(close);
  closeRef.current = close;
  useEffect(() => {
    if (!open) return;
    const esc = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      // The preview's own dialog is below its Find bar, not another modal above it.
      if (!input.current?.closest("[data-peek-dialog]") && document.querySelector("[role=dialog]:not(.tz-out), [role=alertdialog]:not(.tz-out), [role=menu], [role=listbox], .tz-pop:not([role=search]):not(.tz-out)")) return;
      e.preventDefault(); e.stopPropagation(); closeRef.current();
    };
    window.addEventListener("keydown", esc, true);
    return () => window.removeEventListener("keydown", esc, true);
  }, [open]);
  useEffect(() => () => clear(), []);
  if (!open) return null;
  const btn = "grid size-6 place-items-center rounded text-muted hover:bg-hover hover:text-ink disabled:opacity-40";
  return (
    <div role="search" data-esc-own onKeyDown={(e) => { if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); close(); } }} className="tz-pop absolute right-5 top-3 z-30 flex items-center gap-1 rounded-lg border border-line-strong bg-card py-1 pl-2.5 pr-1 shadow-[var(--shadow-pop)]">
      <Search size={14} strokeWidth={1.5} className="flex-none text-faint" aria-hidden="true" />
      <input ref={input} value={q} onChange={(e) => setQ(e.target.value)} aria-label={placeholder} placeholder={placeholder}
        onKeyDown={(e) => {
          if (e.key === "Enter" || e.key === "ArrowDown") { e.preventDefault(); step(e.shiftKey ? at - 1 : at + 1); }
          else if (e.key === "ArrowUp") { e.preventDefault(); step(at - 1); }
        }}
        className="w-52 bg-transparent py-0.5 text-[13px] text-ink outline-none placeholder:text-faint" />
      <span role="status" className="min-w-[64px] text-right text-[12px] tabular-nums text-faint">{q.trim() ? (n ? `${at + 1} of ${n}` : "No matches") : ""}</span>
      <button disabled={!n} onClick={() => step(at - 1)} aria-label="Previous match" title="Previous (Shift+Enter)" className={btn}><ChevronUp size={15} strokeWidth={1.5} /></button>
      <button disabled={!n} onClick={() => step(at + 1)} aria-label="Next match" title="Next (Enter)" className={btn}><ChevronDown size={15} strokeWidth={1.5} /></button>
      <button onClick={close} aria-label="Close find" title="Close (Esc)" className={btn}><X size={14} strokeWidth={1.5} /></button>
    </div>
  );
}
