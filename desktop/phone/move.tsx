// How things come and go. What is new comes in, what is gone leaves with its last look, a number that changes passes over
// into the next. 120 to 200 ms, a whole screen or sheet 240; with reduced motion nothing moves.
import { cloneElement, createContext, isValidElement, useContext, useLayoutEffect, useRef, useReducer, Children, type ReactElement, type ReactNode } from "react";
import { app } from "./app";

const calm = matchMedia("(prefers-reduced-motion: reduce)"), EASE = "cubic-bezier(.2,0,0,1)";
const come = (e: HTMLElement, f: Keyframe[], ms: number, delay = 0) => e.animate(f, { duration: ms, delay, easing: EASE, fill: "backwards" });
const leave = (e: HTMLElement, f: Keyframe[], ms: number) => e.animate(f, { duration: ms, easing: EASE, fill: "forwards" });
const full = (e: HTMLElement): Keyframe => ({ height: `${e.offsetHeight}px`, opacity: 1, overflow: "hidden" }), flat: Keyframe = { height: "0px", opacity: 0, overflow: "hidden" };
const x = (n: number): Keyframe => ({ opacity: n ? 0 : 1, transform: `translateX(${n}px)` }), side = (n: number): Keyframe => ({ transform: `translateX(${n}%)` });
const low: Keyframe = { transform: "translateY(100%)" }, still: Keyframe = { transform: "none" };

export type Way = "grow" | "rise" | "fade" | "show" | "up" | "dock" | "turn" | "page" | "none";
const COME: Record<Way, (e: HTMLElement) => Animation | void> = {
  none: () => {},
  grow: (e) => come(e, [flat, full(e)], 200),
  rise: (e) => come(e, [{ opacity: 0, transform: "translateY(8px)" }, { opacity: 1, transform: "none" }], 200),
  fade: (e) => come(e, [{ opacity: 0 }, { opacity: 1 }], 200),
  show: (e) => come(e, [{ opacity: 0 }, { opacity: 1 }], 160),
  up: (e) => come(e, [low, still], 240),
  dock: (e) => come(e, [low, still], 240),
  turn: (e) => come(e, [x(24), x(0)], 150, 50),
  page: (e) => { e.style.zIndex = app.going === "back" ? "0" : "2"; if (app.going) return come(e, app.going === "in" ? [side(100), side(0)] : [side(-24), side(0)], 240); },
};
const GO: Record<Way, (e: HTMLElement) => Animation | void> = {
  none: () => {}, rise: () => {}, show: () => {},
  grow: (e) => leave(e, [full(e), flat], 160),
  fade: (e) => leave(e, [{ opacity: 1 }, { opacity: 0 }], 160),
  // from where a finger left it (Pull)
  up: (e) => leave(e, [{ transform: e.style.transform || "none" }, low], 200),
  dock: (e) => { e.style.cssText += ";position:absolute;left:0;right:0;bottom:0"; return leave(e, [still, low], 200); },
  turn: (e) => { e.style.cssText += ";position:absolute;inset:0"; return leave(e, [x(0), x(-16)], 80); },
  page: (e) => { e.style.zIndex = app.going === "back" ? "2" : "0"; if (app.going) return leave(e, app.going === "in" ? [side(0), side(-24)] : [side(0), side(100)], 240); },
};

/** Whether what holds this is itself only now drawn: its first contents are there, they do not come in. */
const First = createContext<{ current: boolean }>({ current: false });

type Kid = ReactElement<{ gone?: () => void }>;
/** Holds `In`s with keys: one that is no longer given stays until it has left. */
export function Stay({ children }: { children: ReactNode }) {
  const was = useRef<{ kid: Kid; gone: boolean }[]>([]), first = useRef(true), [, again] = useReducer((n: number) => n + 1, 0);
  const now = Children.toArray(children).filter(isValidElement) as Kid[], here = new Set(now.map((k) => k.key));
  // one that left keeps its place: before the next one that stays
  const before = new Map<unknown, typeof was.current>();
  let pend: typeof was.current = [];
  for (const w of was.current) {
    if (!here.has(w.kid.key)) pend.push({ kid: w.kid, gone: true });
    else if (pend.length) { before.set(w.kid.key, pend); pend = []; }
  }
  const all = [...now.flatMap((kid) => [...(before.get(kid.key) ?? []), { kid, gone: false }]), ...pend];
  was.current = all;
  useLayoutEffect(() => { first.current = false; }, []);
  return <First.Provider value={first}>{all.map(({ kid, gone }) => (gone
    ? cloneElement(kid, { key: kid.key, gone: () => { was.current = was.current.filter((w) => !(w.gone && w.kid.key === kid.key)); again(); } })
    : kid))}</First.Provider>;
}

/** Something that comes and goes (`way`), in a Stay. */
export function In({ way, as: Tag = "div", gone, children, className, inert, ...rest }: { way: Way; as?: "div" | "section"; gone?: () => void; children: ReactNode; className?: string; inert?: boolean; [k: string]: unknown }) {
  const el = useRef<HTMLDivElement>(null), first = useContext(First), leaving = !!gone, run = useRef<Animation | void>(undefined);
  useLayoutEffect(() => {
    const e = el.current!;
    if (leaving) {
      run.current && run.current.cancel();
      const a = calm.matches ? undefined : GO[way](e);
      if (!a) return gone!();
      a.finished.then(() => gone!(), () => {});
      run.current = a;
      return () => a.cancel(); // it is wanted again
    }
    if (!first.current && !calm.matches) run.current = COME[way](e);
  }, [leaving]);
  return <Tag ref={el} className={className} data-gone={leaving || undefined} {...{ inert: leaving || inert || undefined }} {...rest}>{children}</Tag>;
}

/** Words or a number that pass over into the next: the old ones out, then the new ones in; `way` -1 or 1 where they are before
 * or after it. */
export function Swap({ children, way = 0, className = "" }: { children: string; way?: number; className?: string }) {
  const el = useRef<HTMLSpanElement>(null), was = useRef(children);
  useLayoutEffect(() => {
    const e = el.current!, old = was.current;
    was.current = children;
    if (old === children || calm.matches || !e.offsetParent) return;
    const ghost = e.cloneNode() as HTMLElement;
    ghost.textContent = old;
    ghost.setAttribute("aria-hidden", "true");
    ghost.style.cssText = `position:absolute;left:${e.offsetLeft}px;top:${e.offsetTop}px;white-space:nowrap`;
    e.parentElement!.append(ghost);
    const done = () => ghost.remove();
    leave(ghost, [x(0), { opacity: 0, transform: `translateX(${-6 * way}px)` }], 80).finished.then(done, done);
    come(e, [{ opacity: 0, transform: `translateX(${8 * way}px)` }, x(0)], 150, 50);
  }, [children]);
  return <span className={`swap ${className}`}><span ref={el}>{children}</span></span>;
}

/** A box whose height glides to its contents' (a sheet that shows something else). */
export function Glide({ on, children }: { on: string; children: ReactNode }) {
  const el = useRef<HTMLDivElement>(null), was = useRef({ on, h: 0 });
  useLayoutEffect(() => {
    const e = el.current!, h = e.offsetHeight, old = was.current;
    was.current = { on, h };
    if (old.h && old.on !== on && old.h !== h && !calm.matches) come(e, [{ height: `${old.h}px`, overflow: "hidden" }, { height: `${h}px`, overflow: "hidden" }], 200);
  });
  return <div ref={el}>{children}</div>;
}

/** Pulls a sheet down by its top: past a third of it, or quickly, it goes. */
export function usePull(shut: () => void) {
  const kept = useRef<ReturnType<typeof pull> | null>(null);
  return (kept.current ??= pull(shut));
}
function pull(shut: () => void) {
  let y = 0, t = 0, sheet: HTMLElement | null = null;
  const by = (e: React.PointerEvent) => Math.max(0, e.clientY - y);
  return {
    onPointerDown(e: React.PointerEvent) { y = e.clientY; t = e.timeStamp; sheet = (e.currentTarget as HTMLElement).closest(".sheet"); (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId); },
    onPointerMove(e: React.PointerEvent) { if (sheet) sheet.style.transform = `translateY(${by(e)}px)`; },
    onPointerUp(e: React.PointerEvent) {
      if (!sheet) return;
      const d = by(e), s = sheet;
      sheet = null;
      if (d > s.offsetHeight / 3 || d > 24 && d / (e.timeStamp - t) > 0.5) return shut();
      if (d && !calm.matches) come(s, [{ transform: `translateY(${d}px)` }, still], 200);
      s.style.transform = "";
    },
    onPointerCancel() { if (sheet) sheet.style.transform = ""; sheet = null; },
  };
}
export const isCalm = () => calm.matches;
