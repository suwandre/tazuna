// A sound of the project's, to listen to: its wave from its own samples, a button, and where one is in it. Played through the
// page's audio itself, from bytes the core's window read (the page may load no file, and no media).
import { Pause, Play, Repeat } from "lucide-react";
import { useEffect, useMemo, useRef, useState, type RefObject } from "react";
import { quietButton } from "./Controls";

const BARS = 150;
/** "0:07"; below ten seconds with its tenths: a click of a quarter second is not "0:00". */
export const clock = (s: number, all = s): string => (all < 10 ? `${s.toFixed(1)} s` : `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, "0")}`);
/** How loud each of `n` parts is, 0 to 1, the loudest part full: a quiet sound has a shape too. */
export function wave(d: Float32Array[], n = BARS): number[] {
  const long = d[0]?.length ?? 0, out = Array.from({ length: n }, (_, i) => { let top = 0; const a = Math.floor((i * long) / n), z = Math.max(a + 1, Math.floor(((i + 1) * long) / n)), step = Math.max(1, Math.floor((z - a) / 400)); for (const c of d) for (let j = a; j < z && j < long; j += step) { const v = Math.abs(c[j]); if (v > top) top = v; } return top; });
  const top = Math.max(...out, 1e-4); return out.map((v) => v / top);
}

type Heard = { b: AudioBuffer; bars: number[] };
/** What another part of the window may do with the player: play from a place. */
export type Hand = { play: (from: number) => void };
/** Stops the one that plays: another one begins (voices are heard one after the other, not together). */
let quiet: (() => void) | null = null;
export function Sound({ name, load, onOpen, onReady, small, marks, hand, onAt, loop, why }: { /** small, and it cannot be played: say why */ why?: boolean; /** it begins again at its end (music for a game) */ loop?: boolean; name: string; load: () => Promise<ArrayBuffer>; onOpen?: () => void; onReady?: (secs: number, bytes: number) => void;
  /** in a step: lower, and it does not take the keyboard */ small?: boolean; /** places worth a mark, in seconds */ marks?: number[]; hand?: RefObject<Hand | null>;
  /** where it is while it plays; null once it does not */ onAt?: (t: number | null) => void }) {
  const [s, setS] = useState<Heard | null>(null), [err, setErr] = useState<string | null>(null), [on, setOn] = useState(false), [at, setAt] = useState(0);
  const ctx = useRef<AudioContext | null>(null), now = useRef<{ node: AudioBufferSourceNode; from: number } | null>(null), box = useRef<HTMLDivElement>(null), button = useRef<HTMLButtonElement>(null), go = useRef({ load, onReady, onAt });
  go.current = { load, onReady, onAt };
  useEffect(() => {
    let live = true; setS(null); setErr(null); setAt(0);
    void (async () => {
      const bytes = await go.current.load(), size = bytes.byteLength;
      let b: AudioBuffer; try { b = await new OfflineAudioContext(1, 1, 44100).decodeAudioData(bytes); } catch { throw "this system’s page engine cannot play this kind of file"; }
      if (live) { setS({ b, bars: wave(Array.from({ length: b.numberOfChannels }, (_, i) => b.getChannelData(i))) }); go.current.onReady?.(b.duration, size); }
    })().catch((e) => { if (live) setErr(String(e).replace(/^Error:\s*/, "")); });
    return () => { live = false; halt(); void ctx.current?.close(); ctx.current = null; };
  }, [name]);
  useEffect(() => { if (s && !small) button.current?.focus({ preventScroll: true }); }, [s]);
  useEffect(() => { go.current.onAt?.(on ? at : null); }, [on, at]);
  // (where it is, told by the clock it plays by; only while it plays)
  useEffect(() => {
    if (!on || !s) return; let f = 0;
    const look = () => { if (now.current && ctx.current) { const t = ctx.current.currentTime - now.current.from; setAt(now.current.node.loop ? t % s.b.duration : Math.min(s.b.duration, t)); } f = requestAnimationFrame(look); };
    look(); return () => cancelAnimationFrame(f);
  }, [on, s]);
  const over = useRef(() => { halt(); setOn(false); });
  const halt = () => { if (quiet === over.current) quiet = null; const n = now.current; now.current = null; if (n) { n.node.onended = null; try { n.node.stop(); } catch { /* it is over */ } } };
  const play = (from: number) => {
    if (!s) return; halt(); quiet?.(); quiet = over.current; const c = (ctx.current ??= new AudioContext()); void c.resume();
    const node = c.createBufferSource(), t = from >= s.b.duration - 0.02 ? 0 : from; node.buffer = s.b; node.loop = !!loop; node.connect(c.destination); node.start(0, t);
    now.current = { node, from: c.currentTime - t }; node.onended = () => { if (quiet === over.current) quiet = null; now.current = null; setOn(false); setAt(0); }; setAt(t); setOn(true);
  };
  useEffect(() => { if (now.current && s) { const c = ctx.current!, t = (c.currentTime - now.current.from) % s.b.duration; now.current.from = c.currentTime - t; now.current.node.loop = !!loop; } }, [loop]);
  const toggle = () => { if (on) { halt(); setOn(false); } else play(at); }, move = (t: number) => { const to = Math.max(0, Math.min(s!.b.duration, t)); if (on) play(to); else setAt(to); };
  if (hand) hand.current = s ? { play } : null;
  const where = (x: number) => { const r = box.current!.getBoundingClientRect(); return ((x - r.left) / r.width) * s!.b.duration; };
  const part = s ? at / s.b.duration : 0, bars = useMemo(() => s?.bars ?? Array.from({ length: BARS }, () => 0), [s]), step = s ? Math.max(0.1, s.b.duration / 20) : 1;
  if (err && small && why) return <p className="px-3 py-3 text-[12.5px] text-muted">It cannot be played: {err}.</p>;
  if (err && small) return <p className="px-3 pb-1 pt-2.5 text-[11.5px] text-faint">The recording is not kept on this computer.</p>;
  if (err) return <div className="px-4 py-8 text-center font-sans text-[12.5px] text-muted">{name} cannot be played here: {err}.{onOpen && <div className="mt-3"><button type="button" onClick={onOpen} className={quietButton}>Open it in its own app</button></div>}</div>;
  return (
    <div className={`flex items-center font-sans ${small ? "gap-3 px-3 pb-2.5 pt-3" : "gap-4 px-5 py-9"}`}>
      <button ref={button} type="button" disabled={!s} onClick={toggle} aria-label={on ? "Pause" : "Play"} title={on ? "Pause (Space)" : "Play (Space)"} className={`grid ${small ? "size-8" : "size-10"} flex-none place-items-center rounded-full border border-line-strong bg-raised text-ink transition-colors hover:border-accent disabled:opacity-40`}>
        {on ? <Pause size={small ? 14 : 16} strokeWidth={1.6} /> : <Play size={small ? 14 : 16} strokeWidth={1.6} className="translate-x-[1px]" />}</button>
      <div ref={box} role="slider" tabIndex={s ? 0 : -1} aria-label={`Where in ${name}`} aria-valuemin={0} aria-valuemax={s ? Number(s.b.duration.toFixed(2)) : 0} aria-valuenow={Number(at.toFixed(2))} aria-valuetext={s ? `${clock(at, s.b.duration)} of ${clock(s.b.duration)}` : "Reading the file"}
        onPointerDown={(e) => { if (!s || e.button) return; e.currentTarget.setPointerCapture(e.pointerId); move(where(e.clientX)); }} onPointerMove={(e) => { if (s && e.currentTarget.hasPointerCapture(e.pointerId)) move(where(e.clientX)); }}
        onKeyDown={(e) => { const d = { ArrowRight: step, ArrowUp: step, ArrowLeft: -step, ArrowDown: -step }[e.key]; if (!s) return; if (d) { e.preventDefault(); move(at + d); } else if (e.key === "Home" || e.key === "End") { e.preventDefault(); move(e.key === "Home" ? 0 : s.b.duration); } else if (e.key === " " || e.key === "Enter") { e.preventDefault(); toggle(); } }}
        className={`relative flex ${small ? "h-10" : "h-16"} min-w-0 flex-1 touch-none items-center gap-px rounded-md ${s ? "cursor-pointer" : ""}`}>
        {bars.map((v, i) => <span key={i} aria-hidden="true" className={`min-w-0 flex-1 rounded-full transition-[height] duration-300 motion-reduce:transition-none ${(i + 0.5) / BARS < part ? "bg-accent" : "bg-control"}`} style={{ height: `${Math.max(3, v * 100)}%` }} />)}
        {/* (under the wave, so that a mark never hides a click it stands for) */}
        {s && marks?.map((m, i) => m <= s.b.duration && <span key={i} aria-hidden="true" className={`absolute -bottom-1 h-1 w-[2px] -translate-x-px rounded-full ${m <= at + 0.03 && on ? "bg-accent" : "bg-muted"}`} style={{ left: `${(m / s.b.duration) * 100}%` }} />)}
      </div>
      <span className={`${small ? "w-[74px] text-[11.5px]" : "w-[92px] text-[12px]"} flex-none text-right tabular-nums text-muted`}>{s ? <><span className="text-ink">{clock(at, s.b.duration)}</span> / {clock(s.b.duration)}</> : "Reading…"}</span>
    </div>
  );
}

/** The same with a button that plays it round and round, as a game has its music. `first`: it does so from the start. */
export function Looped({ first = false, name, load }: { first?: boolean; name: string; load: () => Promise<ArrayBuffer> }) {
  const [loop, setLoop] = useState(first), [ready, setReady] = useState(false);
  return (
    <div className="flex items-center gap-1 pr-2.5">
      <div className="min-w-0 flex-1"><Sound small why name={name} loop={loop} load={load} onReady={() => setReady(true)} /></div>
      <button type="button" aria-pressed={loop} onClick={() => setLoop(!loop)} aria-label="Play it round and round" title={loop ? "It begins again at its end" : "It ends at its end"} className={`grid size-7 flex-none place-items-center rounded-md hover:bg-hover ${ready ? "" : "invisible"} ${loop ? "bg-accent-soft text-accent-ink" : "text-faint"}`}><Repeat size={14} strokeWidth={1.6} /></button>
    </div>
  );
}
