// The pictures of an answer on the phone, in place of the window's components/Pictures.tsx (vite.config.ts). They lie on the
// computer: each comes when it is near what is in view, a large one when it is asked for, and none from the web (its address
// is there to open). A tap shows one over the whole screen, where it is swiped to the next and made larger with two fingers.
import { createContext, useContext, useEffect, useLayoutEffect, useRef, useState, type ReactNode, type RefObject } from "react";
import { createPortal } from "react-dom";
import { app } from "./app";
import { Edge, Icon } from "./bits";
import { isCalm } from "./move";

export type Loaded = { src: string; w: number; h: number };
/** `get`: the picture at `path`, or how many bytes it has where that is more than `most`. */
export type Source = { get: (path: string, most: number) => Promise<Loaded | number> };
export const PicturesCtx = createContext<Source | null>(null);
export type Pic = { src?: string; name: string; path?: string; drawn?: boolean };

/** What comes by itself, on whatever network this phone is. */
const AT_ONCE = 1 << 20;
const mb = (n: number) => `${(n / 1e6).toFixed(1)} MB`;

/** Once it comes near what is in view. */
export function useNear(box: RefObject<HTMLElement | null>, on: boolean, near: () => void) {
  const go = useRef(near);
  go.current = near;
  useEffect(() => {
    if (!on || !box.current) return;
    const seen = new IntersectionObserver((e) => { if (e.some((x) => x.isIntersecting)) { seen.disconnect(); go.current(); } }, { root: box.current.closest(".scroll"), rootMargin: "600px 0px" });
    seen.observe(box.current);
    return () => seen.disconnect();
  }, [on]);
}

function Figure({ alt, target, small }: { alt: string; target: string; small?: boolean }) {
  const from = useContext(PicturesCtx), away = /^https?:\/\//i.test(target), name = alt || target.slice(target.lastIndexOf("/") + 1);
  const [got, setGot] = useState<Loaded | null>(null), [size, setSize] = useState(0), [why, setWhy] = useState(""), [busy, setBusy] = useState(false), [show, setShow] = useState<{ pics: Pic[]; at: number } | null>(null);
  const box = useRef<HTMLElement>(null), here = useRef(true);
  useEffect(() => { here.current = true; return () => { here.current = false; }; }, []);
  const load = async (most: number) => {
    setBusy(true); setWhy("");
    try { const l = await from!.get(target, most); if (here.current) { if (typeof l === "number") setSize(l); else setGot(l); } } catch (e) { if (here.current) setWhy((e as Error).message); }
    if (here.current) setBusy(false);
  };
  useNear(box, !away && !!from && !got, () => void load(AT_ONCE));
  const row = (icon: ReactNode, sub: ReactNode, act?: ReactNode) => <figure ref={box} className="fig"><div className="fig-row">{icon}<span><b>{name}</b><small>{sub}</small></span>{act}</div></figure>;
  if (away) return row(<Icon n="share" size={18} />, target, <a href={target} target="_blank" rel="noopener noreferrer">Open</a>);
  if (!got && (why || size)) return row(<Icon n={why ? "warn" : "picture"} size={18} />, why || mb(size), <button disabled={busy} onClick={() => void load(Infinity)}>{busy ? "Loading" : why ? "Try again" : "Load"}</button>);
  return (
    <figure ref={box} className={`fig ${small ? "small" : ""}`} data-pic={target} data-name={name}>
      {got ? <button aria-label={`${name}: show it larger`} onClick={() => setShow(those(box.current!))}><img src={got.src} width={got.w || undefined} height={got.h || undefined} alt={name} /></button> : <div className="fig-wait pulse" aria-hidden="true" />}
      {alt && !small && <figcaption>{alt}</figcaption>}
      {show && <Viewer {...show} onClose={() => setShow(null)} />}
    </figure>
  );
}
/** The pictures of the reply `one` is in that are here, and which of them it is. */
function those(one: HTMLElement) {
  const all = [...(one.closest(".reply")?.querySelectorAll<HTMLElement>("[data-pic]") ?? [one])].filter((e) => e.querySelector("img"));
  return { at: Math.max(0, all.indexOf(one)), pics: all.map((e) => ({ name: e.dataset.name!, path: e.dataset.pic!, src: e.querySelector("img")!.src })) };
}

/** Pictures that follow each other: two side by side, more in a row to swipe through. */
export function Pictures({ list, small }: { list: { alt: string; target: string }[]; small?: boolean }) {
  const all = list.map((p, i) => <Figure key={`${i} ${p.target}`} {...p} small={small} />);
  return small ? <>{all}</> : <div className={`figs ${list.length > 1 ? "many" : ""}`}>{all}</div>;
}

/** The sounds of an answer: what they are. They play in tazuna's window; no sound comes to a phone yet. */
export function Sounds({ list, small }: { list: { alt: string; target: string }[]; small?: boolean; onOpen?: (path: string) => void }) {
  const all = list.map((s, i) => { const file = s.target.slice(s.target.lastIndexOf("/") + 1); return <figure key={i} className="fig" data-sound={s.target}><div className="fig-row"><Icon n="sound" size={18} /><span><b>{s.alt || file}</b><small>{s.alt && s.alt !== file ? `${file}, plays` : "Plays"} in tazuna on your computer</small></span></div></figure>; });
  return small ? <>{all}</> : <div className="figs">{all}</div>;
}

const LARGEST = 6, EASE = "cubic-bezier(.2,0,0,1)";
/** One picture, as large as it fits; two fingers or a double tap make it larger, a finger moves it then. */
function One({ p, zoomed }: { p: Pic; zoomed: (on: boolean) => void }) {
  const box = useRef<HTMLDivElement>(null), said = useRef(zoomed);
  said.current = zoomed;
  useEffect(() => {
    const b = box.current!, i = b.firstElementChild as HTMLImageElement;
    let s = 1, fit = [0, 0], from: { s: number; d: number } | null = null, last = { t: 0, x: 0, y: 0 };
    /** `n` times as large as it fits; what is at `x`, `y` on the screen stays there. */
    const to = (n: number, x: number, y: number, glide = false) => {
      const r = i.getBoundingClientRect();
      if (s === 1) fit = [r.width, r.height];
      s = Math.min(LARGEST, Math.max(1, n));
      i.style.cssText = s === 1 ? "" : `width:${fit[0] * s}px;height:${fit[1] * s}px;max-width:none;max-height:none`;
      const now = i.getBoundingClientRect(), px = (x - r.left) / r.width, py = (y - r.top) / r.height;
      b.scrollLeft += now.left + px * now.width - x;
      b.scrollTop += now.top + py * now.height - y;
      b.classList.toggle("large", s > 1);
      said.current(s > 1);
      const end = i.getBoundingClientRect();
      if (glide && !isCalm()) i.animate([{ transformOrigin: "0 0", transform: `translate(${r.left - end.left}px, ${r.top - end.top}px) scale(${r.width / end.width})` }, { transformOrigin: "0 0", transform: "none" }], { duration: 200, easing: EASE });
    };
    const two = (e: TouchEvent) => { const [a, c] = e.touches; return { d: Math.hypot(a.clientX - c.clientX, a.clientY - c.clientY), x: (a.clientX + c.clientX) / 2, y: (a.clientY + c.clientY) / 2 }; };
    const down = (e: TouchEvent) => { if (e.touches.length === 2) from = { s, d: two(e).d }; };
    const move = (e: TouchEvent) => { if (e.touches.length !== 2 || !from) return; e.preventDefault(); const t = two(e); to((from.s * t.d) / from.d, t.x, t.y); };
    const up = (e: TouchEvent) => { if (e.touches.length < 2) from = null; };
    const tap = (e: MouseEvent) => {
      const again = e.timeStamp - last.t < 320 && Math.hypot(e.clientX - last.x, e.clientY - last.y) < 30;
      last = again ? { t: 0, x: 0, y: 0 } : { t: e.timeStamp, x: e.clientX, y: e.clientY };
      if (again) to(s > 1 ? 1 : 2.5, e.clientX, e.clientY, true);
    };
    b.addEventListener("touchstart", down, { passive: true }); b.addEventListener("touchmove", move, { passive: false }); b.addEventListener("touchend", up); b.addEventListener("touchcancel", up); b.addEventListener("click", tap);
    return () => { b.removeEventListener("touchstart", down); b.removeEventListener("touchmove", move); b.removeEventListener("touchend", up); b.removeEventListener("touchcancel", up); b.removeEventListener("click", tap); };
  }, []);
  return <div ref={box} className={`one ${p.drawn ? "drawn" : ""}`}><img src={p.src} alt={p.name} draggable={false} /></div>;
}

/** Pictures over the whole screen; the phone's own way back closes it. */
export function Viewer({ pics, at: first = 0, onClose }: { pics: Pic[]; at?: number; onClose: () => void }) {
  const el = useRef<HTMLDivElement>(null), row = useRef<HTMLDivElement>(null), [at, setAt] = useState(first), [large, setLarge] = useState(false), p = pics[at];
  const shut = () => {
    const e = el.current;
    if (!e || isCalm()) return onClose();
    e.inert = true;
    e.animate([{ opacity: 1, transform: "none" }, { opacity: 0, transform: "scale(.98)" }], { duration: 140, easing: EASE, fill: "forwards" }).finished.then(onClose, onClose);
  };
  useLayoutEffect(() => {
    const e = el.current!, back = document.activeElement as HTMLElement | null, keys = (k: KeyboardEvent) => { if (k.key === "Escape") { k.stopPropagation(); shut(); } };
    row.current!.scrollLeft = first * row.current!.clientWidth;
    e.focus({ preventScroll: true });
    if (!isCalm()) e.animate([{ opacity: 0, transform: "scale(.97)" }, { opacity: 1, transform: "none" }], { duration: 200, easing: EASE });
    app.over = shut;
    addEventListener("keydown", keys, true);
    return () => { app.over = null; removeEventListener("keydown", keys, true); back?.focus({ preventScroll: true }); };
  }, []);
  return createPortal(
    <div ref={el} className="viewer" role="dialog" aria-modal="true" aria-label={p.name} tabIndex={-1}>
      <Edge /><header><button className="ib" aria-label="Close" onClick={shut}><Icon n="x" /></button><span className="ti cut">{p.name}</span>{pics.length > 1 && <span className="sub" aria-live="polite">{at + 1} of {pics.length}</span>}</header>
      <div ref={row} className={`ones ${large ? "held-still" : ""}`} onScroll={(e) => { const r = e.currentTarget, n = Math.round(r.scrollLeft / r.clientWidth); if (n !== at && pics[n]) setAt(n); }}>
        {pics.map((x, n) => <One key={n} p={x} zoomed={setLarge} />)}
      </div>
    </div>, document.getElementById("app")!);
}
