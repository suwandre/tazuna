import { Check } from "lucide-react";
import { Children, Fragment, useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { floatsOn } from "../lib/dialog";
import { keysOf } from "../lib/types";

// The window's shared controls (design review 11, prototype mockups/v8.html "one control, one button, one dialog"): each
// was drawn three ways (a lilac key in Settings, a raised one in the review, a bare one on the usage page; Cancel as plain
// words, bordered and filled; dialogs with three shadows and two body fills).

/** A switch between a few choices: a raised key on a field track. Lilac (`selected`) stays the selected row of a list.
 * A radio group for the keyboard too: Tab stops on the chosen key alone, the arrows (and Home, End) move and choose.
 * `tabs`: the keys are tabs over panels of their own (the work panel's Work and Terminal): a tablist, each key
 * `${tabs}-tab-${value}` controlling the panel `${tabs}-${value}`. */
export function Segmented<T extends string>({ value, options, onChange, label, wrap, tabs }: {
  /** `byKey`: chosen by the arrows (a tab's panel may take the keyboard on a click, not while the arrows move) */
  value: T; options: (readonly [T, ReactNode])[]; onChange: (v: T, byKey?: boolean) => void;
  /** what is being chosen, for a screen reader */
  label: string;
  /** more keys than a narrow place holds: they go on to a second row */
  wrap?: boolean;
  tabs?: string;
}) {
  const at = options.findIndex(([v]) => v === value);
  const track = useRef<HTMLSpanElement>(null);
  const [thumb, setThumb] = useState<{ left: number; top: number; width: number; height: number } | null>(null);
  const measure = () => {
    const el = track.current;
    if (!el || at < 0) { setThumb(null); return; }
    const btn = el.querySelectorAll<HTMLElement>("[role=radio], [role=tab]")[at];
    if (!btn) { setThumb(null); return; }
    setThumb({ left: btn.offsetLeft, top: btn.offsetTop, width: btn.offsetWidth, height: btn.offsetHeight });
  };
  useLayoutEffect(measure, [at, options.length, wrap]);
  useEffect(() => {
    const el = track.current;
    if (!el) return;
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    return () => ro.disconnect();
  }, [at, options.length]);
  const role = (v: T) => (tabs ? { role: "tab", "aria-selected": v === value, id: `${tabs}-tab-${v}`, "aria-controls": v === value ? `${tabs}-${v}` : undefined } : { role: "radio", "aria-checked": v === value });
  return (
    <span ref={track} role={tabs ? "tablist" : "radiogroup"} aria-label={label} onKeyDown={(e) => rovingKeys(e, options.map(([v]) => v), at, (v) => onChange(v, true))} className={`relative inline-flex flex-none rounded-[7px] bg-field p-0.5 text-[12.5px] ${wrap ? "flex-wrap" : ""}`}>
      {thumb && <span aria-hidden="true" className="tz-seg-thumb" style={{ left: thumb.left, top: thumb.top, width: thumb.width, height: thumb.height }} />}
      {options.map(([v, l], i) => (
        <button key={v} {...role(v)} tabIndex={i === Math.max(0, at) ? 0 : -1} onClick={() => onChange(v)}
          className={`relative z-[1] whitespace-nowrap rounded-[5px] px-[11px] py-[3px] hover:bg-transparent ${v === value ? "font-medium text-ink" : "text-muted hover:text-ink"} ${!thumb && v === value ? "bg-key shadow-[0_0_0_1px_var(--line-strong)]" : ""}`}>{l}</button>
      ))}
    </span>
  );
}

/** A radio group's or a tablist's keys: the arrows, Home and End choose, and the focus goes with the choice. */
export function rovingKeys<T>(e: React.KeyboardEvent<HTMLElement>, options: readonly T[], at: number, onChange: (v: T) => void) {
  const n = options.length, to = e.key === "ArrowRight" || e.key === "ArrowDown" ? (at + 1) % n : e.key === "ArrowLeft" || e.key === "ArrowUp" ? (at + n - 1) % n : e.key === "Home" ? 0 : e.key === "End" ? n - 1 : -1;
  if (to < 0 || !n) return;
  e.preventDefault();
  onChange(options[to]);
  e.currentTarget.querySelectorAll<HTMLElement>("[role=radio], [role=tab]")[to]?.focus();
}

/** The accents to choose from (design review 13): round swatches, a radio group with Segmented's keys, each named by its
 * tooltip; the chosen one ringed in ink, clear of the card, and the focus ring outside that. Each is coloured by its own
 * `data-accent` (styles.css), so it follows a flip of light and dark with no render. */
export function Swatches<T extends string>({ value, options, onChange, label }: { value: T; options: readonly T[]; onChange: (v: T) => void; label: string }) {
  const at = options.indexOf(value);
  return (
    <span role="radiogroup" aria-label={label} onKeyDown={(e) => rovingKeys(e, options, at, onChange)} className="inline-flex flex-none gap-[5px]">
      {options.map((v, i) => (
        <button key={v} role="radio" aria-checked={v === value} aria-label={v} title={v} tabIndex={i === Math.max(0, at) ? 0 : -1} onClick={() => onChange(v)} data-accent={v.toLowerCase()}
          className="grid size-6 place-items-center rounded-full hover:bg-transparent focus-visible:outline-offset-[2px]">
          <span aria-hidden="true" style={{ background: "var(--accent)" }}
            className={`block size-[18px] rounded-full ${v === value ? "shadow-[inset_0_0_0_1px_#0003,0_0_0_2px_var(--card),0_0_0_4px_var(--ink)]" : "shadow-[inset_0_0_0_1px_#0003]"}`} />
        </button>
      ))}
    </span>
  );
}

/** One look for a button that cannot be used (review 29: five strengths of fading, its words down to 1.6:1): flat, its words
 * faint but read, no hover. One that is busy (aria-disabled, "Saving…") keeps its look at 60%; an icon alone goes to 40%. */
const flat = "disabled:cursor-default disabled:border-line disabled:text-faint";
/** The quiet button beside the one accent button (Cancel, Later, Close, Skip): bordered, on the card's fill. */
export const quietButton = `rounded-md border border-line-strong bg-card px-2.5 py-[3px] text-[12.5px] text-ink hover:bg-hover disabled:bg-transparent ${flat}`;
/** A button in a card's own line (a change card's Review and Undo): words, no border, its fill on hover; the colour is its
 * place's. Two files with four bordered buttons were the loudest thing in a conversation (review 55). */
export const plainButton = "flex-none rounded-md px-2 py-[3px] text-[12.5px] hover:bg-hover disabled:cursor-default disabled:text-faint";
/** What the keys do in a floating list, under it: the same words in the palette and over the message box (review 55: "esc
 * close" in one, "Esc close" in the other, "run" and "accept"). */
export const KeyHints = ({ items }: { items: [keys: string, does: string][] }) => (
  <div className="flex gap-3.5 border-t border-line-soft px-3.5 py-1.5 text-[11.5px] text-faint">
    {items.map(([k, does]) => <span key={does} className="whitespace-nowrap last:ml-auto"><kbd className="font-sans font-medium text-muted">{keysOf(k)}</kbd> {does}</span>)}
  </div>
);
/** A choice said as a word of a sentence (the start page, the commit box): ink over a dashed line, its menu under it (placed by
 * `wordAt`), cut where it is long. */
export const word = "tz-word cursor-pointer whitespace-nowrap", wordAt = "relative inline-block max-w-full font-prose", cutWord = "inline-block max-w-[26ch] truncate align-bottom";
/** The one accent button of a dialog or a bar. */
export const accentButton = `rounded-md border border-accent bg-accent px-2.5 py-[3px] text-[12.5px] font-medium text-on-accent disabled:bg-field ${flat}`;

/** A dialog's frame: one of five widths (420 for a question or a short sheet, 1200 for a table to compare by), never wider or taller than the window less
 * its margin, the pop shadow; its body is the sheet's fill (`main`), its groups are cards with a hairline. The command
 * palette alone keeps a geometry of its own (560 px, near the window's top, at most 60% of its height). */
export const dialogShell = (width: 420 | 600 | 780 | 860 | 1200) =>
  `tz-dialog flex max-h-[calc(100vh-5rem)] max-w-[calc(100vw-5rem)] flex-col overflow-hidden rounded-xl border border-line-strong bg-main ${width === 420 ? "w-[420px]" : width === 600 ? "w-[600px]" : width === 780 ? "w-[780px]" : width === 860 ? "w-[860px]" : "w-[1200px]"}`;

/** On or off, told apart by shape as well as colour (review 29): on, a filled track with a full knob in the accent's own ink
 * (white on a dark theme's pale accent was 1.7-2.6:1); off, an outline with a smaller one. `busy` while its change is being
 * saved: a click then does nothing. */
export function Switch({ on, onChange, label, busy, disabled }: { on: boolean; onChange: (on: boolean) => void; label: string; busy?: boolean; disabled?: boolean }) {
  return (
    <button role="switch" aria-checked={on} aria-label={label} aria-busy={busy || undefined} disabled={disabled} onClick={() => { if (!busy) onChange(!on); }}
      className={`relative h-5 w-9 flex-none rounded-full disabled:opacity-50 ${on ? "bg-accent" : "bg-field shadow-[inset_0_0_0_1.5px_var(--control)] hover:bg-hover"}`}>
      <span className={`absolute left-0.5 top-0.5 size-4 rounded-full transition-[translate,scale,background-color] duration-150 ${on ? "translate-x-4 bg-on-accent" : "scale-[.7] bg-control"}`} />
    </button>
  );
}

/** A choice of several that can be on together, as a row: a drawn 14 px box (the accent when on), the row's hover as the
 * model picker's rows have it, the focus ring inside the row, Space (or Enter, or a click) to toggle. The best-of dialog's
 * were the browser's own boxes (design review 14). */
export function CheckRow({ on, onChange, disabled, children }: { on: boolean; onChange: () => void; disabled?: boolean; children: ReactNode }) {
  return (
    // tabIndex: WebKit's Tab skips buttons (the sidebar's rows do the same)
    <button type="button" role="checkbox" aria-checked={on} disabled={disabled} onClick={onChange} tabIndex={0}
      className="flex w-full items-center gap-2.5 rounded-md px-2 py-[5px] text-left outline-offset-[-2px] enabled:hover:bg-hover focus-visible:bg-hover disabled:cursor-default disabled:opacity-60">
      <span aria-hidden="true" className={`grid size-3.5 flex-none place-items-center rounded-[4px] border-[1.5px] ${on ? "border-accent bg-accent text-on-accent" : "border-control"}`}>
        {on && <Check size={10} strokeWidth={3} />}</span>
      {children}
    </button>
  );
}

/** A menu at a point (a row's right click, a header button's own menu): the window's menu (tz-pop), kept inside the window,
 * focus on its first item, the arrows, Home and End between items, Esc, Tab or a click outside to shut; focus goes back to
 * what had it unless an item put it elsewhere. Its items are buttons with role="menuitem" (`menuItem`). */
export function PopMenu({ at, onClose, label, children, anchor }: { at: { x: number; y: number }; onClose: () => void; label: string; children: ReactNode;
  /** the button that opened it: a press there is its own (it toggles), not a click outside */
  anchor?: HTMLElement | null }) {
  const box = useRef<HTMLDivElement>(null), close = useRef(onClose);
  close.current = onClose;
  const [pos, setPos] = useState<{ x: number; y: number; max?: number } | null>(null);
  // what had the focus, read while rendering: the first item takes it before any effect runs
  const [back] = useState(() => document.activeElement as HTMLElement | null), [on] = useState(floatsOn);
  const items = () => [...(box.current?.querySelectorAll<HTMLButtonElement>("[role=menuitem]:not(:disabled)") ?? [])];
  useLayoutEffect(() => {
    // (offset sizes: the menu is still growing in, its rectangle a little small)
    const w = box.current!.offsetWidth, h = box.current!.offsetHeight, b = anchor?.getBoundingClientRect(), x = Math.max(8, Math.min(at.x, innerWidth - w - 8));
    const down = innerHeight - 8 - at.y, up = b ? b.top - 14 : 0;
    // under its button, else over it, as tall as the room there: moved up to fit, it covered the button (review 30)
    if (b && h > down) setPos(h <= up || up > down ? { x, y: b.top - 6 - Math.min(h, up), max: up } : { x, y: at.y, max: down });
    else setPos({ x, y: Math.max(8, Math.min(at.y, innerHeight - h - 8)) });
    items()[0]?.focus({ preventScroll: true });
  }, [at.x, at.y]);
  useEffect(() => {
    const away = (e: MouseEvent) => { if (!box.current?.contains(e.target as Node) && !anchor?.contains(e.target as Node)) close.current(); };
    const esc = (e: KeyboardEvent) => { if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); close.current(); } };
    const shut = () => close.current();
    // what is behind an open menu stays where it is, as behind the system's own: the list scrolled away under it
    const still = (e: WheelEvent) => { if (!box.current?.contains(e.target as Node)) e.preventDefault(); };
    window.addEventListener("mousedown", away, true); window.addEventListener("keydown", esc, true); window.addEventListener("resize", shut); window.addEventListener("wheel", still, { capture: true, passive: false });
    return () => {
      window.removeEventListener("wheel", still, true); window.removeEventListener("mousedown", away, true); window.removeEventListener("keydown", esc, true); window.removeEventListener("resize", shut);
      if (back?.isConnected && (!document.activeElement || document.activeElement === document.body)) back.focus({ preventScroll: true });
    };
  }, []);
  const keys = (e: React.KeyboardEvent) => {
    const all = items(), i = all.indexOf(document.activeElement as HTMLButtonElement);
    const go = (n: number) => { e.preventDefault(); all[(n + all.length) % all.length]?.focus(); };
    if (e.key === "ArrowDown") go(i + 1); else if (e.key === "ArrowUp") go(i - 1); else if (e.key === "Home") go(0); else if (e.key === "End") go(all.length - 1);
    else if (e.key === "Tab") { e.preventDefault(); onClose(); }
    // a letter: the next item that starts with it
    else if (e.key.length === 1 && e.key !== " " && !e.metaKey && !e.ctrlKey && !e.altKey) { const n = [...all.slice(i + 1), ...all.slice(0, i + 1)].find((b) => b.innerText.trim().toLowerCase().startsWith(e.key.toLowerCase())); if (n) { e.preventDefault(); n.focus(); } }
  };
  return createPortal(
    <div ref={box} role="menu" aria-label={label} onKeyDown={(e) => { keys(e); e.stopPropagation(); }} onClick={(e) => e.stopPropagation()} onContextMenu={(e) => { e.preventDefault(); e.stopPropagation(); }} style={{ left: pos?.x ?? at.x, top: pos?.y ?? at.y, maxHeight: pos?.max, opacity: pos ? undefined : 0 }}
      className="tz-pop fixed z-50 max-h-[calc(100vh-16px)] min-w-[200px] max-w-[320px] overflow-y-auto rounded-xl border border-line-strong py-[5px] text-[13px] [overflow-wrap:anywhere] [&_button:focus-visible]:bg-hover [&_button]:outline-offset-[-2px]">
      {children}
    </div>, on);
}
/** A row of any floating list (a menu, the picker, the / menu): inset and rounded as the palette's and the sidebar's are, its
 * words 12 px in, under a heading's (review 29: these ran edge to edge, square in a round box). */
export const menuRow = "mx-[5px] flex w-[calc(100%-10px)] gap-2 rounded-md px-[7px] text-left hover:bg-hover disabled:cursor-default disabled:text-faint";
/** A PopMenu's item, and the hairline between two groups of them. */
export const menuItem = `${menuRow} items-center py-[5px] text-ink`;
export const MenuRule = () => <div role="separator" className="my-[5px] border-t border-line-soft" />;
/** A menu's groups in the system's order (what opens something, what changes it, where it is, and last what takes it away), a
 * hairline between two that have items. */
export const menuGroups = (...groups: ReactNode[]) => groups.map((g) => Children.toArray(g)).filter((g) => g.length).map((g, i) => <Fragment key={i}>{i > 0 && <MenuRule />}{g}</Fragment>);
