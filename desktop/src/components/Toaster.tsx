import { CircleAlert, CircleCheck, Info, X } from "lucide-react";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { floatsOn, useDialog } from "../lib/dialog";
import { dismiss, hold, useToasts, type Toast } from "../lib/toast";
import { progressText, useUpdate } from "../lib/update";
import { accentButton, dialogShell, quietButton } from "./Controls";

const icon = (t: Toast, size: number) => t.kind === "error" ? <CircleAlert size={size} strokeWidth={1.75} className="flex-none text-bad" aria-hidden="true" />
  : t.kind === "ok" ? <CircleCheck size={size} strokeWidth={1.75} className="flex-none text-ok" aria-hidden="true" />
  : <Info size={size} strokeWidth={1.75} className="flex-none text-live" aria-hidden="true" />;

/** Where the snackbars were dragged to, from the window's bottom centre (px); null: nowhere, they keep to their place. */
const MOVED = "tazuna.toast-offset";
const movedAt = (): [number, number] | null => {
  try { const v = JSON.parse(localStorage.getItem(MOVED) ?? "null"); return Array.isArray(v) && v.length === 2 && v.every(Number.isFinite) ? [v[0], v[1]] : null; } catch { return null; }
};

/** The snackbars, over the message box (its middle, not the window's: with the sidebar they stood 120 px left of it, review
 * 55), or where the user dragged them (the user,
 * 2026-11-27: "tazuna desktop 0.1.136 is out" sat over the work, and closing it lost the reminder): pressed anywhere but on
 * a button and moved, they follow the pointer, inside the window, and the next ones come up there too. The newest modal
 * one in the middle. */
export function Toaster() {
  const toasts = useToasts();
  const bar = toasts.filter((t) => !t.modal), modal = toasts.filter((t) => t.modal).at(-1);
  const update = useUpdate();
  const stack = useRef<HTMLDivElement>(null);
  const [moved, setMoved] = useState(movedAt), [mid, setMid] = useState(0), [aside, setAside] = useState(0), [free, setFree] = useState(0);
  /** Dragged ones keep off a page in the Browser tab too: one on it had only a picture of the page under it, and what the
   * agent did there was not seen (2027-01-01). Without the page they are where they were dragged to. */
  const clear = ([x, y]: [number, number]): [number, number] => [aside ? Math.min(free, Math.max(-free, x)) : x, y];
  const off: [number, number] = moved ? clear(moved) : [mid, 0];
  // the offset on screen now (the stack's measured place has it in)
  const now = useRef(off);
  now.current = off;
  /** The stack's place without the offset: measured with the offset on screen now taken out. */
  const home = () => { const r = stack.current?.getBoundingClientRect(); return r && { left: r.left - now.current[0], top: r.top - now.current[1], w: r.width, h: r.height }; };
  /** An offset kept inside the window (8 px from each edge) for the stack at `h`. */
  const inside = ([x, y]: [number, number], h = home()): [number, number] => {
    if (!h) return [x, y];
    const pad = 8;
    return [Math.round(Math.min(Math.max(x, pad - h.left), innerWidth - pad - h.left - h.w)), Math.round(Math.min(Math.max(y, pad - h.top), innerHeight - pad - h.top - h.h))];
  };
  const shown = bar.length > 0 || !!update.installing;
  // above the message box, not on it (review 20: "Undone… Redo" and "Removed… Undo" sat on the box's words and pickers):
  // 12 px over the visible box's top, or 112 px up where there is none
  const [lift, setLift] = useState(112);
  // (over the narrow window's sidebar too, "Removed… Undo" is about a row in it)
  const [on, setOn] = useState<HTMLElement>(document.body);
  useLayoutEffect(() => {
    if (!shown) return;
    const place = () => {
      setOn(floatsOn());
      const page = [...document.querySelectorAll("[aria-modal=true]")].pop()?.getBoundingClientRect(), review = document.querySelector("section[aria-label='Review changes']")?.getBoundingClientRect();
      const box = [...document.querySelectorAll<HTMLElement>("main [data-composer], [data-composer]")].find((e) => e.offsetParent);
      const r = box?.getBoundingClientRect();
      // the middle of what it stands over, whole inside the window
      const under = page ?? review ?? (r?.width ? r : document.querySelector("main")?.getBoundingClientRect()), half = (stack.current?.offsetWidth ?? 0) / 2;
      // beside a page in the Browser tab, not on it: it is over all the window draws. The middle is that part's then
      const tab = document.querySelector("[data-web]"), web = page || review || !tab || getComputedStyle(tab).visibility === "hidden" ? undefined : tab.getBoundingClientRect(), beside = web && web.left > 440 ? Math.round(innerWidth - web.left) : 0;
      const centre = (innerWidth - beside) / 2, room = Math.max(0, centre - 8 - half);
      setAside(beside); setFree(room);
      setMid(under ? Math.round(Math.min(room, Math.max(-room, under.left + under.width / 2 - centre))) : 0);
      // the review covers the box: at its foot, off the lines being read (review 34), over its own box where that is open
      const commit = review && document.querySelector("[data-commit]")?.getBoundingClientRect();
      if (review) { setLift(commit ? Math.round(innerHeight - commit.top + 12) : 44); return; }
      // over what stands on the box too: an open question, whose buttons are right above it (a snackbar lay on "Allow",
      // 2026-12-27), the notice that a folder isn't trusted (one lay on the folder's name, review 56), whatever is there
      const over = [...document.querySelector("[data-foot]")?.children ?? []].find((e) => !e.contains(box ?? null) && e.getBoundingClientRect().height > 0)?.getBoundingClientRect();
      // the start page has its box in the middle: at the window's foot, off the "Today" line over the box (review 36)
      // (a menu open under it, its branches or its models: over the box then, off the menu's rows and its switch, 2026-12-31)
      const menu = r && box?.querySelector(".tz-pop")?.getBoundingClientRect(), below = !!menu && menu.top >= r.bottom - 1 && r.top > 120;
      // (a terminal open at the foot is the floor then, not the window's edge: one lay on its lines)
      const floor = innerHeight - (document.querySelector<HTMLElement>("[data-term]")?.offsetHeight ?? 0);
      const up = !r || r.top <= 0 || r.top >= innerHeight ? 112 : below ? Math.round(innerHeight - r.top + 12) : r.bottom < floor - 140 ? Math.max(innerHeight - floor + 44, over ? Math.round(innerHeight - over.top + 12) : 0)
        : Math.max(16, Math.round(innerHeight - (over && over.bottom <= r.top + 1 ? Math.max(64, over.top) : r.top) + 12));
      // a page over it all that reaches down there: under its foot, or at the window's edge (one snackbar is some 42 px;
      // "Removed… Undo" sat on Settings' rows, review 36)
      const foot = page?.bottom ?? 0;
      setLift(foot > innerHeight - up - 42 ? Math.max(8, Math.round(innerHeight - foot - 54)) : up);
    };
    place();
    const t = setInterval(place, 400);
    addEventListener("resize", place); document.addEventListener("close", place, true);
    return () => { clearInterval(t); removeEventListener("resize", place); document.removeEventListener("close", place, true); };
    // (measured before one more is seen: a wider one that came up beside a page stood out over it until the next look)
  }, [shown, toasts, !!update.installing]);
  // the snackbars wait while the pointer is on them or drags them (one gone mid-drag lost the drag and its new place)
  const [over, setOver] = useState(false), [dragging, setDragging] = useState(false);
  // back inside the window when it gets smaller or the stack changes size (a snackbar more or replaced, a longer one)
  useLayoutEffect(() => {
    if (!shown) return;
    const fit = () => setMoved((o) => { if (!o) return o; const n = inside(o); return n[0] === o[0] && n[1] === o[1] ? o : n; });
    fit();
    const r = new ResizeObserver(fit);
    if (stack.current) r.observe(stack.current);
    addEventListener("resize", fit);
    // (gone from under the pointer: no pointerleave comes)
    return () => { r.disconnect(); removeEventListener("resize", fit); setOver(false); };
  }, [shown]);
  useEffect(() => { hold(over || dragging); }, [over, dragging]);
  useEffect(() => () => hold(false), []);
  // a drag starts once the pointer has moved 4 px: a click, a double or triple click (selecting an error's text to copy it)
  // stays the page's own
  const drag = (e: React.PointerEvent<HTMLDivElement>) => {
    if (e.button !== 0 || (e.target as HTMLElement).closest("button")) return;
    const x0 = e.clientX, y0 = e.clientY, start = now.current;
    let at = start, moving = false;
    const quiet = (s: Event) => { if (moving) s.preventDefault(); };
    const move = (m: PointerEvent) => {
      if (!moving) {
        if (Math.hypot(m.clientX - x0, m.clientY - y0) < 4) return;
        moving = true; setDragging(true); getSelection()?.removeAllRanges();
      }
      // measured each time: a snackbar coming or going mid-drag changes the stack's size
      at = clear(inside([start[0] + m.clientX - x0, start[1] + m.clientY - y0])); setMoved(at);
    };
    const up = () => {
      removeEventListener("pointermove", move); removeEventListener("pointerup", up); removeEventListener("pointercancel", up); removeEventListener("selectstart", quiet);
      if (moving) { setDragging(false); localStorage.setItem(MOVED, JSON.stringify(at)); }
    };
    addEventListener("pointermove", move); addEventListener("pointerup", up); addEventListener("pointercancel", up); addEventListener("selectstart", quiet);
  };
  const grab = `touch-none ${dragging ? "cursor-grabbing select-none" : "cursor-grab"}`;
  return <>
    {/* on the body (`floatsOn`): under a page it lies on the status bar, which is over everything in the window's own part */}
    {shown && createPortal(<div data-fades className="pointer-events-none fixed inset-x-0 z-50 flex justify-center" style={{ bottom: lift, right: aside }}>
     <div ref={stack} data-over-page onPointerEnter={() => setOver(true)} onPointerLeave={() => setOver(false)} className="flex flex-col items-center gap-2" style={{ transform: `translate(${off[0]}px, ${off[1]}px)` }}>
      {/* an update on its way: its progress until the restart (no close: it cannot be stopped halfway) */}
      {update.installing && (
        <div role="status" onPointerDown={drag} className={`tz-enter pointer-events-auto w-[360px] rounded-lg border border-line-strong bg-card px-3 py-2.5 text-[13px] text-ink tz-float ${grab}`}>
          <div className="flex items-center gap-2.5"><Info size={16} strokeWidth={1.75} className="flex-none text-live" aria-hidden="true" />
            <span className="min-w-0 flex-1 truncate">{progressText(update)}</span></div>
          <div className="mt-2 h-1 overflow-hidden rounded bg-line"><i className={`block h-full rounded bg-live transition-[width] duration-200 ${update.stage === "installing" || !update.total ? "animate-pulse" : ""}`}
            style={{ width: `${update.stage === "installing" ? 100 : update.total ? Math.min(100, (100 * (update.got ?? 0)) / update.total) : 30}%` }} /></div>
        </div>
      )}
      {bar.map((t) => (
        // crisp floating snackbars matching the update card; torn-paper .tz-slip stays exclusive to cost Receipts
        <div key={t.id} data-fades role={t.kind === "error" ? "alert" : "status"} onPointerDown={drag}
          className={`tz-enter tz-float pointer-events-auto flex max-w-[520px] items-center gap-2.5 rounded-lg border border-line-strong px-3 py-2 text-[13px] text-ink ${grab}`}>
          {icon(t, 16)}
          {/* selectable (a double or triple click), an error's words to copy; the app's text is not otherwise */}
          <span className={`min-w-0 flex-1 ${dragging ? "" : "select-text"}`}>{t.text}</span>
          {t.action && <button onClick={() => { dismiss(t.id); t.action!.run(); }}
            className={`flex-none ${accentButton}`}>{t.action.label}</button>}
          <button onClick={() => { dismiss(t.id); t.shut?.(); }} aria-label="Dismiss" className="grid size-6 flex-none place-items-center rounded text-muted hover:bg-hover hover:text-ink"><X size={14} strokeWidth={1.5} /></button>
        </div>
      ))}
     </div>
    </div>, on)}
    {modal && <ToastDialog key={modal.id} t={modal} />}
  </>;
}

/** A modal snackbar: in the middle over a dimmed window; Esc, × or a click outside closes it alone (Settings under it
 * stays open), and focus goes back where it was. */
function ToastDialog({ t }: { t: Toast }) {
  const dialog = useDialog();
  const close = () => dismiss(t.id);
  useEffect(() => {
    // caught before the panels' own Escape (theirs listen on the way back up)
    const esc = (e: KeyboardEvent) => { if (e.key === "Escape") { e.stopPropagation(); e.preventDefault(); dismiss(t.id); } };
    window.addEventListener("keydown", esc, true);
    return () => window.removeEventListener("keydown", esc, true);
  }, [t.id]);
  return (
    <div onMouseDown={close} className="tz-fade fixed inset-0 z-50 grid place-items-center bg-scrim p-10">
      <div ref={dialog} role="alertdialog" aria-modal="true" aria-labelledby={`toast-${t.id}`} aria-describedby={t.detail ? `toast-${t.id}-detail` : undefined}
        tabIndex={-1} onMouseDown={(e) => e.stopPropagation()} className={`${dialogShell(420)} p-5`}>
        <div className="flex items-start gap-3">
          <span className="mt-0.5">{icon(t, 20)}</span>
          <div className="min-w-0 flex-1">
            <div id={`toast-${t.id}`} className="text-[14px] font-semibold text-ink">{t.text}</div>
            {t.detail && <div id={`toast-${t.id}-detail`} className="mt-1 whitespace-pre-wrap text-[12.5px] leading-relaxed text-muted">{t.detail}</div>}
          </div>
          <button onClick={close} aria-label="Close" title="Close (Esc)" className="-mr-1 -mt-1 flex-none rounded p-1 text-muted hover:text-ink"><X size={15} strokeWidth={1.5} /></button>
        </div>
        <div className="mt-5 flex justify-end gap-2">
          <button autoFocus={!t.action} onClick={close} className={quietButton}>{t.action ? "Later" : "OK"}</button>
          {t.action && <button autoFocus onClick={() => { close(); t.action!.run(); }}
            className={accentButton}>{t.action.label}</button>}
        </div>
      </div>
    </div>
  );
}
