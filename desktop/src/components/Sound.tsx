// A sound of the project's, to listen to: its wave from its own samples, a button, and where one is in it. Played through the
// page's audio itself, from bytes the core's window read (the page may load no file, and no media).
import { Pause, Play } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { quietButton } from "./Controls";

export const SOUND = /\.(?:mp3|wav|ogg|oga|opus|m4a|aac|flac|weba|aiff?)$/i;
const BARS = 150;
/** "0:07"; below ten seconds with its tenths: a click of a quarter second is not "0:00". */
export const clock = (s: number, all = s): string => (all < 10 ? `${s.toFixed(1)} s` : `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, "0")}`);
/** How loud each of `n` parts is, 0 to 1, the loudest part full: a quiet sound has a shape too. */
export function wave(d: Float32Array[], n = BARS): number[] {
  const long = d[0]?.length ?? 0, out = Array.from({ length: n }, (_, i) => { let top = 0; const a = Math.floor((i * long) / n), z = Math.max(a + 1, Math.floor(((i + 1) * long) / n)), step = Math.max(1, Math.floor((z - a) / 400)); for (const c of d) for (let j = a; j < z && j < long; j += step) { const v = Math.abs(c[j]); if (v > top) top = v; } return top; });
  const top = Math.max(...out, 1e-4); return out.map((v) => v / top);
}

type Heard = { b: AudioBuffer; bars: number[] };
export function Sound({ name, load, onOpen, onReady }: { name: string; load: () => Promise<ArrayBuffer>; onOpen?: () => void; onReady?: (secs: number, bytes: number) => void }) {
  const [s, setS] = useState<Heard | null>(null), [err, setErr] = useState<string | null>(null), [on, setOn] = useState(false), [at, setAt] = useState(0);
  const ctx = useRef<AudioContext | null>(null), now = useRef<{ node: AudioBufferSourceNode; from: number } | null>(null), box = useRef<HTMLDivElement>(null), button = useRef<HTMLButtonElement>(null), go = useRef({ load, onReady });
  go.current = { load, onReady };
  useEffect(() => {
    let live = true; setS(null); setErr(null); setAt(0);
    void (async () => {
      const bytes = await go.current.load(), size = bytes.byteLength;
      let b: AudioBuffer; try { b = await new OfflineAudioContext(1, 1, 44100).decodeAudioData(bytes); } catch { throw "this system’s page engine cannot play this kind of file"; }
      if (live) { setS({ b, bars: wave(Array.from({ length: b.numberOfChannels }, (_, i) => b.getChannelData(i))) }); go.current.onReady?.(b.duration, size); }
    })().catch((e) => { if (live) setErr(String(e).replace(/^Error:\s*/, "")); });
    return () => { live = false; halt(); void ctx.current?.close(); ctx.current = null; };
  }, [name]);
  useEffect(() => { if (s) button.current?.focus({ preventScroll: true }); }, [s]);
  // (where it is, told by the clock it plays by; only while it plays)
  useEffect(() => {
    if (!on || !s) return; let f = 0;
    const look = () => { if (now.current && ctx.current) setAt(Math.min(s.b.duration, ctx.current.currentTime - now.current.from)); f = requestAnimationFrame(look); };
    look(); return () => cancelAnimationFrame(f);
  }, [on, s]);
  const halt = () => { const n = now.current; now.current = null; if (n) { n.node.onended = null; try { n.node.stop(); } catch { /* it is over */ } } };
  const play = (from: number) => {
    if (!s) return; halt(); const c = (ctx.current ??= new AudioContext()); void c.resume();
    const node = c.createBufferSource(), t = from >= s.b.duration - 0.02 ? 0 : from; node.buffer = s.b; node.connect(c.destination); node.start(0, t);
    now.current = { node, from: c.currentTime - t }; node.onended = () => { now.current = null; setOn(false); setAt(0); }; setAt(t); setOn(true);
  };
  const toggle = () => { if (on) { halt(); setOn(false); } else play(at); }, move = (t: number) => { const to = Math.max(0, Math.min(s!.b.duration, t)); if (on) play(to); else setAt(to); };
  const where = (x: number) => { const r = box.current!.getBoundingClientRect(); return ((x - r.left) / r.width) * s!.b.duration; };
  const part = s ? at / s.b.duration : 0, bars = useMemo(() => s?.bars ?? Array.from({ length: BARS }, () => 0), [s]), step = s ? Math.max(0.1, s.b.duration / 20) : 1;
  if (err) return <div className="px-4 py-8 text-center font-sans text-[12.5px] text-muted">{name} cannot be played here: {err}.{onOpen && <div className="mt-3"><button type="button" onClick={onOpen} className={quietButton}>Open it in its own app</button></div>}</div>;
  return (
    <div className="flex items-center gap-4 px-5 py-9 font-sans">
      <button ref={button} type="button" disabled={!s} onClick={toggle} aria-label={on ? "Pause" : "Play"} title={on ? "Pause (Space)" : "Play (Space)"} className="grid size-10 flex-none place-items-center rounded-full border border-line-strong bg-raised text-ink transition-colors hover:border-accent disabled:opacity-40">
        {on ? <Pause size={16} strokeWidth={1.6} /> : <Play size={16} strokeWidth={1.6} className="translate-x-[1px]" />}</button>
      <div ref={box} role="slider" tabIndex={s ? 0 : -1} aria-label={`Where in ${name}`} aria-valuemin={0} aria-valuemax={s ? Number(s.b.duration.toFixed(2)) : 0} aria-valuenow={Number(at.toFixed(2))} aria-valuetext={s ? `${clock(at, s.b.duration)} of ${clock(s.b.duration)}` : "Reading the file"}
        onPointerDown={(e) => { if (!s || e.button) return; e.currentTarget.setPointerCapture(e.pointerId); move(where(e.clientX)); }} onPointerMove={(e) => { if (s && e.currentTarget.hasPointerCapture(e.pointerId)) move(where(e.clientX)); }}
        onKeyDown={(e) => { const d = { ArrowRight: step, ArrowUp: step, ArrowLeft: -step, ArrowDown: -step }[e.key]; if (!s) return; if (d) { e.preventDefault(); move(at + d); } else if (e.key === "Home" || e.key === "End") { e.preventDefault(); move(e.key === "Home" ? 0 : s.b.duration); } else if (e.key === " " || e.key === "Enter") { e.preventDefault(); toggle(); } }}
        className={`relative flex h-16 min-w-0 flex-1 touch-none items-center gap-px rounded-md ${s ? "cursor-pointer" : ""}`}>
        {bars.map((v, i) => <span key={i} aria-hidden="true" className={`min-w-0 flex-1 rounded-full transition-[height] duration-300 motion-reduce:transition-none ${(i + 0.5) / BARS < part ? "bg-accent" : "bg-line-strong"}`} style={{ height: `${Math.max(3, v * 100)}%` }} />)}
      </div>
      <span className="w-[92px] flex-none text-right text-[12px] tabular-nums text-muted">{s ? <><span className="text-ink">{clock(at, s.b.duration)}</span> / {clock(s.b.duration)}</> : "Reading…"}</span>
    </div>
  );
}
