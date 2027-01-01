// Pictures in an answer, each where the answer names it, and the viewer every picture of the window opens in. A file here is
// read through the core's window (the page itself may read no disk); one on the web waits for a click, with its whole
// address said: loading it tells its server that you read this.
import { ChevronLeft, ChevronRight, Image as ImageMark, ImageOff, X } from "lucide-react";
import { createContext, useContext, useEffect, useRef, useState, type ReactNode, type RefObject } from "react";
import { createPortal } from "react-dom";
import { useDialog } from "../lib/dialog";
import { elsewhere } from "../lib/elsewhere";
import { glide } from "../lib/glide";
import { accentButton, quietButton } from "./Controls";

/** Where pictures come from, as data URLs: `file` for a path (relative ones from the conversation's folder), `web` for an
 * address, `open` for one in its own app or the browser. None (a browser, a conversation from elsewhere): an answer's
 * pictures are their words. */
export type Source = { file: (path: string) => Promise<string>; web?: (url: string) => Promise<string>; open?: (target: string) => void; /** a sound, on a card (Made.tsx) or in an answer (Sounds.tsx) */ sound?: (path: string) => Promise<ArrayBuffer>; /** how long it is, in seconds */ secs?: (path: string) => Promise<number> };
export const PicturesCtx = createContext<Source | null>(null);

/** A picture in the viewer: `src` once it is loaded, `drawn` for a diagram (on the card's fill, as wide as there is room). */
export type Pic = { src?: string; name: string; path?: string; drawn?: boolean };
type Loaded = { src: string; w: number; h: number };

/** Loaded and decoded, so its place on the page has its size at once. */
async function decoded(src: string): Promise<Loaded> {
  const i = new Image();
  i.src = src;
  try { await i.decode(); } catch { throw "not a picture"; }
  return { src, w: i.naturalWidth, h: i.naturalHeight };
}
/** A path as an answer writes it: `file:///…` too, and "%20" for a space where there is no file of that very name. */
export async function fromFile<T>(read: (path: string) => Promise<T>, path: string): Promise<T> {
  const plain = path.replace(/^file:\/\//i, "").replace(/^\/(?=[A-Za-z]:\/)/, ""), said = /%[0-9a-f]{2}/i.test(plain) ? (() => { try { return decodeURIComponent(plain); } catch { return plain; } })() : plain;
  if (elsewhere(plain) || elsewhere(said)) throw "not on this computer, so it is not loaded";
  try { return await read(plain); } catch (e) { if (said === plain) throw e; return read(said); }
}
// the last few loaded from the web, so an answer read again does not ask (nor load) again while the window is open
const web = new Map<string, Loaded>();

/** Once it comes near what is in view (`root`'s, the transcript's): a long conversation's pictures are not all in memory. */
export function useNear(box: RefObject<HTMLElement | null>, on: boolean, near: () => void) {
  const go = useRef(near);
  go.current = near;
  useEffect(() => {
    if (!on || !box.current) return;
    const seen = new IntersectionObserver((e) => { if (e.some((x) => x.isIntersecting)) { seen.disconnect(); go.current(); } }, { root: box.current.closest(".tz-scroller"), rootMargin: "1200px 0px" });
    seen.observe(box.current);
    return () => seen.disconnect();
  }, [on]);
}

/** What went wrong, in words. */
export const reason = (e: unknown) => { const t = String((e as Error)?.message ?? e); return /os error [23]\b|no such file|cannot find/i.test(t) ? "There is no file there" : t.replace(/^./, (c) => c.toUpperCase()); };

/** Every picture of the answer `one` is in (those under it too), in its order, for the viewer to step through; one not loaded
 * yet is by the time it is shown. The keyboard comes back to `one` after: WebKit focuses no button for a click. */
export function answerPics(one: HTMLElement): { pics: Pic[]; at: number } {
  (one.matches("button") ? one : one.querySelector<HTMLElement>(".tz-shot"))?.focus({ preventScroll: true });
  const all = [...((one.closest("[data-msg]") ?? one.closest(".prose-answer"))?.querySelectorAll<HTMLElement>("[data-pic]") ?? [one])];
  return { at: Math.max(0, all.indexOf(one)), pics: all.map((e) => ({ name: e.dataset.name!, path: e.dataset.pic!, src: e.querySelector("img")?.src })) };
}

/** One picture with its words under it. `small`: in a table's cell, its words only for a screen reader. */
function Figure({ alt, target, small }: { alt: string; target: string; small?: boolean }) {
  const from = useContext(PicturesCtx), away = /^https?:\/\//i.test(target), name = alt || target.slice(target.lastIndexOf("/") + 1);
  const [got, setGot] = useState<Loaded | null>(() => web.get(target) ?? null), [why, setWhy] = useState<string | null>(null), [busy, setBusy] = useState(false);
  const [show, setShow] = useState<{ pics: Pic[]; at: number } | null>(null);
  const box = useRef<HTMLElement>(null), here = useRef(true);
  useEffect(() => { here.current = true; return () => { here.current = false; }; }, []);
  useNear(box, !away && !got, () => { fromFile(from!.file, target).then(decoded).then((l) => { if (here.current) setGot(l); }, (e) => { if (here.current) setWhy(reason(e)); }); });
  const fetchIt = async () => {
    if (busy) return;
    setBusy(true); setWhy(null);
    try {
      const l = await decoded(await from!.web!(target));
      web.delete(target); web.set(target, l);
      if (web.size > 8) web.delete(web.keys().next().value!);
      if (!here.current) return;
      const had = box.current?.contains(document.activeElement);
      glide(box.current, () => setGot(l));
      if (had) box.current?.querySelector("button")?.focus({ preventScroll: true });
    } catch (e) { if (here.current) setWhy(reason(e)); }
    if (here.current) setBusy(false);
  };
  if (!got && (away || why)) return (
    <figure ref={box} className="tz-pic">
      <div className="tz-pic-row">
        {away ? <ImageMark size={18} strokeWidth={1.5} aria-hidden="true" /> : <ImageOff size={18} strokeWidth={1.5} aria-hidden="true" />}
        <div className="min-w-0 flex-1">
          {alt && <span className="block font-medium text-ink">{alt}</span>}
          <span className="block font-mono text-[11.5px] text-muted [overflow-wrap:anywhere]">{target}</span>
          {why && <span role="status" className="mt-0.5 block text-muted">{why}{away && "."}</span>}
        </div>
        {away && from?.web && <button type="button" className={`${quietButton} flex-none aria-disabled:opacity-60`} aria-disabled={busy || undefined} onClick={fetchIt}>{busy ? "Loading…" : why ? "Try again" : "Load picture"}</button>}
        {!away && /^Larger/.test(why ?? "") && from?.open && <button type="button" className={`${quietButton} flex-none`} onClick={() => from.open!(target)}>Open</button>}
      </div>
    </figure>
  );
  return (
    <figure ref={box} className={`tz-pic ${small ? "small" : ""}`} data-pic={target} data-name={name}>
      <div>
        {got ? <button type="button" className="tz-shot" aria-label={`${name}: show it larger`} onClick={() => setShow(answerPics(box.current!))}><img src={got.src} width={got.w || undefined} height={got.h || undefined} alt={name} /></button>
          : <div className="tz-pic-wait" aria-hidden="true" />}
        {alt && !small && <figcaption>{alt}</figcaption>}
      </div>
      {show && <Viewer {...show} onClose={() => setShow(null)} />}
    </figure>
  );
}

/** Pictures that follow each other stand side by side: three in a row, any other number in twos. */
export function Pictures({ list, small }: { list: { alt: string; target: string }[]; small?: boolean }) {
  const all = list.map((p, i) => <Figure key={`${i} ${p.target}`} {...p} small={small} />);
  // (one element whatever their number: a second one coming in keeps the first as it is)
  return small ? <>{all}</> : <div className="tz-pics" style={{ gridTemplateColumns: list.length > 1 ? `repeat(auto-fit, minmax(min(100%, ${list.length % 3 ? 240 : 180}px), 1fr))` : undefined }}>{all}</div>;
}

/** A picture whole over the window (attachments, an answer's pictures and diagrams): the arrows go to the next one, Esc or a
 * click beside it closes. One alone takes the size it needs; several share one, so that nothing jumps on the way. */
export function Viewer({ pics, at: first = 0, dim, onRemove, onClose }: { pics: Pic[]; at?: number; dim?: [number, number] | null; onRemove?: () => void; onClose: () => void }) {
  const dialog = useDialog(), from = useContext(PicturesCtx), many = pics.length > 1;
  const [at, setAt] = useState(first), [size, setSize] = useState<Record<number, [number, number]>>(dim ? { [first]: dim } : {}), [late, setLate] = useState<Record<number, string>>({});
  const p = pics[at], step = (by: number) => setAt((n) => (n + by + pics.length) % pics.length), src = (n: number) => pics[n].src ?? late[n];
  useEffect(() => {
    const keys = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
      else if (many && (e.key === "ArrowRight" || e.key === "ArrowLeft") && !e.metaKey && !e.ctrlKey && !e.altKey) step(e.key === "ArrowRight" ? 1 : -1);
      else return;
      e.preventDefault(); e.stopPropagation();
    };
    window.addEventListener("keydown", keys, true);
    return () => window.removeEventListener("keydown", keys, true);
  }, [onClose, many]);
  // this one and those beside it: a step shows the next at once
  const near = [...new Set(many ? [at, (at + 1) % pics.length, (at + pics.length - 1) % pics.length] : [at])];
  useEffect(() => { for (const n of near) if (!src(n) && pics[n].path && from) fromFile(from.file, pics[n].path!).then(decoded).then((l) => setLate((m) => ({ ...m, [n]: l.src })), () => {}); }, [at]);
  const arrow = (by: number, mark: ReactNode, says: string) => <button type="button" onClick={() => step(by)} aria-label={says} title={says} className="grid size-6 flex-none place-items-center rounded text-muted hover:bg-hover hover:text-ink">{mark}</button>;
  return createPortal(
    <div onMouseDown={onClose} className="tz-fade fixed inset-0 z-50 grid place-items-center bg-scrim p-8">
      <div ref={dialog} role="dialog" aria-modal="true" aria-label={p.name} tabIndex={-1} onMouseDown={(e) => e.stopPropagation()}
        className={`tz-dialog flex max-h-[90vh] max-w-[calc(100vw-4rem)] flex-col overflow-hidden rounded-xl border border-line-strong bg-main ${many || p.drawn ? "w-[960px]" : "sm:max-w-[min(860px,calc(100vw-4rem))]"}`}>
        <div className="flex items-center gap-2 border-b border-line-soft px-4 py-2.5 text-[12.5px]">
          <span aria-live={many ? "polite" : undefined} className={`min-w-0 flex-1 truncate text-ink ${p.path?.endsWith(p.name) ? "font-mono" : "font-medium"}`} title={p.path ?? p.name}>{p.name}</span>
          {size[at] && !p.drawn && <span className="flex-none text-[11.5px] tabular-nums text-faint">{size[at][0]} × {size[at][1]}</span>}
          {many && <span className="flex flex-none items-center gap-0.5 text-[11.5px] tabular-nums text-faint"><span className="mr-1">{at + 1} of {pics.length}</span>
            {arrow(-1, <ChevronLeft size={15} strokeWidth={1.5} />, "Previous picture (←)")}{arrow(1, <ChevronRight size={15} strokeWidth={1.5} />, "Next picture (→)")}</span>}
          <button type="button" onClick={onClose} aria-label="Close" title="Close (Esc)" className="grid size-6 flex-none place-items-center rounded text-muted hover:bg-hover"><X size={15} strokeWidth={1.5} /></button>
        </div>
        <div className={`grid min-h-0 flex-1 place-items-center overflow-auto p-4 ${p.drawn ? "bg-card" : "bg-desk"} ${many ? "h-[70vh] grid-rows-[minmax(0,1fr)] grid-cols-[minmax(0,1fr)]" : ""}`}>
          {near.map((n) => src(n) && <img key={n} src={src(n)} alt={n === at ? pics[n].name : ""} aria-hidden={n !== at || undefined} onLoad={(e) => { const i = e.currentTarget; setSize((s) => ({ ...s, [n]: [i.naturalWidth, i.naturalHeight] })); }}
            className={`max-w-full rounded-md object-contain transition-opacity duration-150 [grid-area:1/1] ${many ? "max-h-full" : "max-h-[70vh]"} ${pics[n].drawn ? "w-full" : "shadow-[var(--shadow-pop)]"} ${n === at ? "" : "pointer-events-none opacity-0"}`} />)}
        </div>
        <div className="flex items-center justify-between gap-2 border-t border-line-soft px-4 py-2.5">
          {onRemove ? <button type="button" onClick={() => { onClose(); onRemove(); }} className={`${quietButton} text-bad!`}>Remove attachment</button> : <span className="min-w-0 truncate font-mono text-[11.5px] text-faint" title={p.path}>{p.path}</span>}
          <button type="button" autoFocus onClick={onClose} className={accentButton}>Done</button>
        </div>
      </div>
    </div>, document.body);
}
