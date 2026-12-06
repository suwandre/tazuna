import { ChevronDown, ChevronUp, Search, X } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { menuKeys } from "../lib/tazuna";

/** The window event that opens the find bar (the macOS menu's Find…; Ctrl+F elsewhere is caught here). */
export const FIND = "tazuna-find";
// the CSS Custom Highlight API marks matches without touching the page's nodes (WebKit since Safari 17.2); without it a
// match is still scrolled to and counted
const marks = typeof CSS !== "undefined" && "highlights" in CSS;

/** Find in the conversation (review 16: Cmd+F did nothing; the palette searches titles only). Over the transcript's top
 * right: what is drawn in it is searched (folded steps and earlier messages not shown are not), matches marked, the current
 * one scrolled into the middle. Enter and the arrows go to the next one, Shift+Enter back, Esc closes. */
export function FindBar() {
  const [open, setOpen] = useState(false);
  const [q, setQ] = useState("");
  const [n, setN] = useState(0);
  const [at, setAt] = useState(0);
  const input = useRef<HTMLInputElement>(null);
  const ranges = useRef<Range[]>([]);
  const atRef = useRef(0);
  atRef.current = at;
  useEffect(() => {
    const show = () => { setOpen(true); requestAnimationFrame(() => { input.current?.focus(); input.current?.select(); }); };
    const key = (e: KeyboardEvent) => {
      if (!menuKeys && (e.ctrlKey || e.metaKey) && !e.shiftKey && !e.altKey && e.key.toLowerCase() === "f") { e.preventDefault(); show(); }
    };
    window.addEventListener(FIND, show);
    window.addEventListener("keydown", key);
    return () => { window.removeEventListener(FIND, show); window.removeEventListener("keydown", key); };
  }, []);
  const clear = () => {
    if (marks) { CSS.highlights.delete("tz-find"); CSS.highlights.delete("tz-find-now"); }
    ranges.current = [];
  };
  const go = (k: number) => {
    const all = ranges.current;
    if (!all.length) return;
    const i = ((k % all.length) + all.length) % all.length;
    setAt(i);
    if (marks) CSS.highlights.set("tz-find-now", new Highlight(all[i]));
    all[i].startContainer.parentElement?.scrollIntoView({ block: "center", behavior: matchMedia("(prefers-reduced-motion: reduce)").matches ? "auto" : "smooth" });
  };
  const search = (text: string, keep = false) => {
    clear();
    const root = document.querySelector("[data-find-root]"), t = text.trim().toLowerCase();
    if (!root || !t) { setN(0); setAt(0); return; }
    const found: Range[] = [];
    const walk = document.createTreeWalker(root, NodeFilter.SHOW_TEXT, {
      acceptNode: (nd) => (nd.parentElement?.closest("[aria-hidden=true]") ? NodeFilter.FILTER_REJECT : NodeFilter.FILTER_ACCEPT),
    });
    for (let nd = walk.nextNode(); nd; nd = walk.nextNode()) {
      const s = (nd.nodeValue ?? "").toLowerCase();
      for (let i = s.indexOf(t); i >= 0; i = s.indexOf(t, i + t.length)) {
        const r = document.createRange();
        r.setStart(nd, i); r.setEnd(nd, i + t.length);
        found.push(r);
      }
    }
    ranges.current = found;
    setN(found.length);
    if (marks && found.length) CSS.highlights.set("tz-find", new Highlight(...found));
    if (found.length) go(keep ? Math.min(atRef.current, found.length - 1) : 0); else setAt(0);
  };
  useEffect(() => { if (open) search(q); }, [q, open]);
  // the conversation moves on while the bar is open (a reply streams): searched again, the place kept
  useEffect(() => {
    const root = document.querySelector("[data-find-root]");
    if (!open || !q.trim() || !root) return;
    let t: ReturnType<typeof setTimeout> | undefined;
    const mo = new MutationObserver(() => { clearTimeout(t); t = setTimeout(() => search(q, true), 300); });
    mo.observe(root, { childList: true, subtree: true, characterData: true });
    return () => { mo.disconnect(); clearTimeout(t); };
  }, [open, q]);
  const close = () => { clear(); setOpen(false); setN(0); };
  useEffect(() => () => clear(), []);
  if (!open) return null;
  const btn = "grid size-6 place-items-center rounded text-muted hover:bg-hover hover:text-ink disabled:opacity-40";
  return (
    <div role="search" data-esc-own className="tz-pop absolute right-5 top-3 z-20 flex items-center gap-1 rounded-lg border border-line-strong bg-card py-1 pl-2.5 pr-1 shadow-[var(--shadow-pop)]">
      <Search size={14} strokeWidth={1.5} className="flex-none text-faint" aria-hidden="true" />
      <input ref={input} value={q} onChange={(e) => setQ(e.target.value)} aria-label="Find in this conversation" placeholder="Find in this conversation"
        onKeyDown={(e) => {
          if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); close(); }
          else if (e.key === "Enter" || e.key === "ArrowDown") { e.preventDefault(); go(e.shiftKey ? at - 1 : at + 1); }
          else if (e.key === "ArrowUp") { e.preventDefault(); go(at - 1); }
        }}
        className="w-52 bg-transparent py-0.5 text-[13px] text-ink outline-none placeholder:text-faint" />
      <span role="status" className="min-w-[64px] text-right text-[12px] tabular-nums text-faint">{q.trim() ? (n ? `${at + 1} of ${n}` : "No matches") : ""}</span>
      <button disabled={!n} onClick={() => go(at - 1)} aria-label="Previous match" title="Previous (Shift+Enter)" className={btn}><ChevronUp size={15} strokeWidth={1.5} /></button>
      <button disabled={!n} onClick={() => go(at + 1)} aria-label="Next match" title="Next (Enter)" className={btn}><ChevronDown size={15} strokeWidth={1.5} /></button>
      <button onClick={close} aria-label="Close find" title="Close (Esc)" className={btn}><X size={14} strokeWidth={1.5} /></button>
    </div>
  );
}
