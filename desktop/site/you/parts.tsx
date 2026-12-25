// What the account's pages are made of.
import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import type { Linking } from "./account.ts";
import { calm } from "./charts.tsx";
import type { Computer } from "./data.ts";

/** What the pages can do to the account. Each fails with a sentence for whoever pressed. */
export type Acts = {
  meet: (code: string, gone: (why: string) => void) => Promise<Linking>; /** the first numbers of a computer just linked are here */ linked: (id: string) => Promise<void>;
  unlink: (c: Computer) => Promise<void>; forget: (c: Computer) => Promise<void>; addPasskey: () => Promise<void>; removePasskey: (id: string) => Promise<void>;
  words: (words: string) => Promise<void>; /** all of it, to take along */ save: () => object; leave: () => Promise<void>; erase: () => Promise<void>;
};

/** The website for everybody, at an address of its own. */
export const HOME = import.meta.env.DEV ? "../index.html" : "https://tazuna.fyi/";
/** `VITE_LEGAL`: where whoever runs this server says who they are (ours: the website's legal page, once it is online). */
const LEGAL = import.meta.env.DEV ? "../legal/index.html" : import.meta.env.VITE_LEGAL;
export const Foot = () => (LEGAL ? <footer class="foot"><a href={LEGAL}>Impressum and privacy</a></footer> : null);
export const Mark = () => <svg class="mark" viewBox="0 0 16 16" aria-hidden="true"><path d="M5.5 5h3V4h3v1h-3v1h-3zM5.5 7h3v1h-3zM4.5 9h4v1h-4zM9.5 6h1v6h-4v-1h3z" /></svg>;
export const Key = () => <svg class="glyph" viewBox="0 0 20 20" aria-hidden="true"><circle cx="7.6" cy="6" r="3" /><path d="M2.2 16.4c.2-3 2.4-5 5.4-5 1.1 0 2 .2 2.9.7" /><circle cx="14.8" cy="9.6" r="2.5" /><path d="M14.8 12.1v5.7l1.7-1.5-1.2-1.2 1.2-1.3" /></svg>;
export const Look = () => <button class="look" type="button" aria-label="Switch between dark and light" onClick={() => { const r = document.documentElement; if (r.dataset.look) delete r.dataset.look; else r.dataset.look = "light"; try { localStorage.setItem("look", r.dataset.look ?? "dark"); } catch { /* not kept then */ } }}><svg viewBox="0 0 20 20" aria-hidden="true"><circle cx="10" cy="10" r="6.25" /><path d="M10 3.75a6.25 6.25 0 0 1 0 12.5z" /></svg></button>;

/** One of a few, with the ground that slides to the chosen one. */
export function Pick<T extends string>({ of, value, on, label, kind = "" }: { of: [T, string][]; value: T; on: (v: T) => void; label: string; kind?: string }) {
  const ref = useRef<HTMLDivElement>(null), [box, set] = useState([0, 0]), lay = () => { const b = ref.current?.querySelector<HTMLElement>("[aria-checked=true]"); const row = ref.current!; if (b) { set([b.offsetLeft, b.offsetWidth]); if (row.scrollWidth > row.clientWidth) row.scrollTo({ left: b.offsetLeft - (row.clientWidth - b.offsetWidth) / 2, behavior: calm.matches ? "auto" : "smooth" }); } };
  useLayoutEffect(lay, [value, of.length]); useEffect(() => { const o = new ResizeObserver(lay); o.observe(ref.current!); return () => o.disconnect(); }, []);
  return <div class={`tabs ${kind}`} role="radiogroup" aria-label={label} ref={ref} onKeyDown={(e) => { const d = { ArrowRight: 1, ArrowLeft: -1 }[e.key]; if (!d) return; e.preventDefault(); const i = (of.findIndex(([v]) => v === value) + d + of.length) % of.length; on(of[i][0]); ref.current!.querySelectorAll("button")[i].focus(); }}>
    <span class="on" style={{ width: box[1], transform: `translateX(${box[0]}px)` }} />{of.map(([v, w]) => <button key={v} type="button" role="radio" aria-checked={v === value} tabIndex={v === value ? 0 : -1} onClick={() => on(v)}>{w}</button>)}
  </div>;
}
/** Something that takes a moment and may fail: whether it runs, what went wrong, and how to start it. */
export function useDoing() {
  const [busy, set] = useState(false), [wrong, setWrong] = useState(""), here = useRef(true);
  useEffect(() => () => void (here.current = false), []);
  const run = async (f: () => Promise<unknown>) => { if (busy) return; set(true); setWrong(""); try { await f(); } catch (e) { if (here.current) setWrong((e as Error).message); } finally { if (here.current) set(false); } };
  return { busy, wrong, setWrong, run };
}
export const Wrong = ({ children }: { children: string }) => (children ? <p class="wrong" role="alert">{children}</p> : null);
/** A button for it: it says so while it runs, and what went wrong under it. */
export function Do({ on, children, during, kind = "quiet edge" }: { on: () => Promise<unknown>; children: ReactNode; during: string; kind?: string }) {
  const { busy, wrong, run } = useDoing();
  return <span class="do-it"><button class={`btn ${kind}`} type="button" aria-busy={busy} onClick={() => void run(on)}>{busy ? during : children}</button><Wrong>{wrong}</Wrong></span>;
}
/** Asks where it is pressed, before something that cannot be taken back. The way out has the focus, so a second Enter does no harm. */
export function Sure({ word, ask, yes, during, kind = "quiet", on }: { word: string; ask: string; yes: string; during: string; kind?: string; on: () => Promise<unknown> }) {
  const [open, set] = useState(false), { busy, wrong, setWrong, run } = useDoing(), first = useRef<HTMLButtonElement>(null), was = useRef(false), shut = () => { set(false); setWrong(""); };
  useLayoutEffect(() => { if (open || was.current) first.current?.focus({ preventScroll: true }); was.current = open; }, [open]);
  if (!open) return <button class={`btn ${kind}`} type="button" ref={first} onClick={() => set(true)}>{word}</button>;
  return <span class="sure" onKeyDown={(e) => { if (e.key === "Escape" && !busy) shut(); }}><span role={wrong ? "alert" : undefined} class={wrong ? "wrong" : ""}>{wrong || ask}</span><button class="btn bad" type="button" aria-busy={busy} onClick={() => void run(async () => { await on(); set(false); })}>{busy ? during : yes}</button><button class="btn quiet" type="button" ref={first} disabled={busy} onClick={shut}>Keep it</button></span>;
}
