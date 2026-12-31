// The microphone at the message box: while it listens the box's row of buttons is the sound of your voice, and what you said
// stands in the box a moment later, to be read and sent by you. Nothing is sent by itself. And what the box says of a recording
// that is attached: who writes it down first, for the model you talk to only reads.
import { Check, Mic as MicIcon, X } from "lucide-react";
import { useContext, useEffect, useRef, useState } from "react";
import { about, jobOf, JobsCtx, modelOf, type JobModel } from "../lib/making";
import { recorder, type Mic } from "../lib/mic";
import { core } from "../lib/tazuna";
import { SOUND_FILE } from "../lib/types";
import type { ComposerBag } from "./Composer";
import { JobDialog } from "./JobPicker";
import { Mark } from "./Mark";


export function MicButton({ composer: c }: { composer: ComposerBag }) {
  const m = modelOf(jobOf(useContext(JobsCtx), "write"));
  if (!m || !c.onSpeak || c.making) return null;
  return <button type="button" tabIndex={0} onClick={c.onSpeak} aria-label="Speak your message" title={`Speak instead of typing. ${m.name} writes it down`} className="rounded-full px-2 py-[3px] text-muted hover:bg-hover"><MicIcon size={14} strokeWidth={1.5} /></button>;
}

const EVERY = 55, clock = (s: number) => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, "0")}`;

/** In the place of the row's buttons. `onEnd`: the words, or null when it was thrown away. */
export function Dictation({ onEnd }: { onEnd: (said: string | null) => void }) {
  const mic = useRef<Mic | null>(null), strip = useRef<HTMLDivElement>(null), over = useRef(false), end = useRef(onEnd); end.current = onEnd;
  const [state, setState] = useState<"opens" | "hears" | "writes" | { no: string }>("opens"), [secs, setSecs] = useState(0);
  const m = modelOf(jobOf(useContext(JobsCtx), "write"));
  const drop = () => { if (over.current) return; over.current = true; mic.current?.drop(); end.current(null); };
  const done = () => { if (over.current || !mic.current || state !== "hears") return; setState("writes"); mic.current.text().then((t) => { if (!over.current) { over.current = true; end.current(t); } }, (e) => setState({ no: String(e?.message ?? e) })); };
  const doneNow = useRef(done), dropNow = useRef(drop); doneNow.current = done; dropNow.current = drop;
  useEffect(() => {
    let gone = false;
    recorder()?.().then((x) => { if (gone) x.drop(); else { mic.current = x; setState("hears"); } }, () => setState({ no: "tazuna may not use the microphone. Allow it in the system’s settings, under Privacy." }));
    // (Enter and Escape are its own while it listens, wherever the focus is)
    const key = (e: KeyboardEvent) => { if (e.isComposing || (e.key !== "Enter" && e.key !== "Escape") || document.querySelector("[role=dialog]:not(.tz-out)")) return; e.preventDefault(); e.stopPropagation(); if (e.key === "Enter") doneNow.current(); else dropNow.current(); };
    window.addEventListener("keydown", key, true);
    return () => { gone = true; window.removeEventListener("keydown", key, true); if (!over.current) { over.current = true; mic.current?.drop(); } };
  }, []);
  // the voice as it comes: a bar for each moment, the newest at the right, those before it move on to the left
  useEffect(() => {
    if (state !== "hears") return;
    const began = Date.now(), bars = [...strip.current!.children] as HTMLElement[], all = bars.map(() => 0);
    const t = setInterval(() => { all.push(mic.current?.level() ?? 0); all.shift(); bars.forEach((b, i) => { b.style.transform = `scaleY(${Math.max(0.09, all[i])})`; b.style.opacity = String(all[i] > 0.02 ? 1 : 0.4); }); setSecs((Date.now() - began) / 1000); }, EVERY);
    return () => clearInterval(t);
  }, [state]);
  const round = "grid size-[30px] flex-none place-items-center rounded-full";
  return (
    <div role="group" aria-label="Speaking your message" className="tz-fade flex min-h-[30px] items-center gap-2.5">
      <button type="button" onClick={drop} aria-label="Throw it away" title="Throw it away (Esc)" className={`${round} -ml-2 text-muted hover:bg-hover hover:text-ink`}><X size={16} strokeWidth={1.6} /></button>
      {typeof state === "object" ? <p role="alert" className="min-w-0 flex-1 text-[12.5px] text-bad">{state.no}</p>
        : state === "writes" ? <span role="status" className="flex min-w-0 flex-1 items-center gap-2 text-[13px]"><Mark size={16} motion="write" /><span className="tz-live">Writing it down</span></span>
        : <><div ref={strip} aria-hidden="true" className="flex h-[26px] min-w-0 flex-1 items-center justify-end gap-[2px] overflow-hidden">{Array.from({ length: 150 }, (_, i) => <span key={i} className="h-full w-[2px] flex-none rounded-full bg-live" style={{ transform: "scaleY(.09)", opacity: 0.4, transition: `transform ${EVERY}ms linear` }} />)}</div>
          <span role="timer" className="flex-none text-[12px] tabular-nums text-muted">{clock(secs)}</span></>}
      <button type="button" onClick={done} disabled={state !== "hears"} aria-label="Write it down" title={`Write it down (Enter)${m ? `, by ${m.name}` : ""}`} className={`${round} ${state === "hears" ? "bg-accent text-on-accent" : "border border-line bg-field text-faint"}`}><Check size={16} strokeWidth={2} /></button>
    </div>
  );
}

/** Under what is attached, where a recording is among it: who writes it down before the model you talk to reads it, and what that
 * costs; or that nobody does yet. */
export function Heard({ files, talks }: { files: string[]; /** the model you talk to */ talks: string }) {
  const jobs = useContext(JobsCtx), job = jobOf(jobs, "write"), m = modelOf(job), all = files.filter((f) => SOUND_FILE.test(f)), key = all.join("\n"), [long, setLong] = useState<number | null>(null), [open, setOpen] = useState(false);
  useEffect(() => { let on = true; setLong(null); if (key && job) Promise.all(key.split("\n").map((f) => core.soundSecs(f))).then((s) => { if (on && s.every((x) => x > 0)) setLong(s.reduce((a, b) => a + b, 0)); }, () => {}); return () => { on = false; }; }, [key, !job]);
  if (!job || !all.length) return null;
  const one = all.length === 1, name = one ? all[0].split(/[\\/]/).pop()! : `these ${all.length} recordings`, cost = !m || m.price == null || long == null ? null : (m.price * long) / 3600;
  const pick = (label: string) => <button type="button" aria-haspopup="dialog" title="Which model" onClick={() => setOpen(true)} className="tz-word cursor-pointer whitespace-nowrap">{label}</button>;
  return (
    <p className="tz-fade pb-2.5 font-prose text-[14.5px] leading-[1.7] text-muted">
      {m ? <>{pick(m.name)} writes {name} down first{cost != null ? <> (<span className="tabular-nums">{about(cost)}</span>)</> : m.about ? ` (${m.about})` : ""}.</>
        : <>{talks} can’t hear. {pick("Pick a model")} that writes {one ? "it" : "them"} down, or it only sees the name.</>}
      {open && <JobDialog job={job} now={job.pick} onPick={(id) => void core.pickJob("write", id)} onClose={() => setOpen(false)} />}
    </p>
  );
}
export type { JobModel };
