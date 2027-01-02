// What a model for a single job made, over the answer it belongs to: pictures to choose from, a tune, voices, a film, a
// recording written down. The card is there from the first moment (sheets that unfold one by one as they come), so a film that
// takes minutes has its place, and what comes next is always the same three things: put it in the project, have it changed, or
// have another.
import { Check, CornerDownLeft, FolderInput, Images, Maximize2, Mic, Music, Pause, Play, ScanEye, Video, Volume2, VolumeX, X } from "lucide-react";
import { useContext, useEffect, useRef, useState, type ReactNode } from "react";
import { core } from "../lib/tazuna";
import { about, jobOf, JobsCtx, keepVoice, paidSaid, saidBy, srtOf, textOf, timed, type Made, type MadeFile } from "../lib/making";
import { accentButton, menuItem, plainButton, PopMenu, quietButton, rovingKeys, Segmented } from "./Controls";
import { useCopy } from "./Copied";
import { Mark } from "./Mark";
import { PicturesCtx, Viewer, type Pic } from "./Pictures";
import { Parts } from "./Sep";
import { clock, Looped, Sound, type Hand } from "./Sound";

const ICON = { picture: Images, video: Video, music: Music, voice: Mic, written: Mic, watched: ScanEye };
const iconKey = "grid size-6 flex-none place-items-center rounded text-muted hover:bg-hover hover:text-ink disabled:opacity-40";

export function MadeCard({ id, m }: { id: string; m: Made }) {
  // the newest round on screen, unless an older one was picked since it came
  const [seen, setSeen] = useState<[number, number]>([m.takes.length, m.takes.length - 1]), last = m.takes.length - 1;
  const at = seen[0] === m.takes.length ? Math.max(0, seen[1]) : last, take = m.takes[at], [one, setOne] = useState<Record<number, string>>({});
  // (by its file: one that comes later may stand before it)
  const was = take && one[at] ? take.files.findIndex((f) => f.path === one[at]) : -1, sel = was >= 0 ? was : m.at?.[0] === at ? m.at[1] : 0, choose = (t: number, n: number) => { const f = m.takes[t]?.files[n]; if (f) setOne({ ...one, [t]: f.path }); };
  const Icon = ICON[m.kind], first = take?.files[0], pick = (n: number) => { choose(at, n); keepVoice(m.maker, take?.files[n]); }, making = m.state === "making";
  const p = { id, m, take: at, files: take?.files ?? [], sel, pick, goTo: (t: number, n: number) => { setSeen([m.takes.length, t]); choose(t, n); } };
  return (
    <section aria-label={m.title} data-made={m.kind} className="tz-made mb-4 overflow-hidden rounded-xl border border-line bg-card font-sans text-[12.5px] leading-[1.5] text-ink-2">
      <header className="flex min-h-[42px] items-center gap-2 py-1.5 pl-3.5 pr-2">
        <Icon size={15} strokeWidth={1.5} className="flex-none text-muted" aria-hidden="true" />
        <span className="min-w-0 flex-1 truncate text-[13px] font-medium text-ink">{/* (its words stand under it, and what you asked for has no other title) */ m.kind === "voice" && m.own ? "Read aloud" : m.title}</span>
        {m.takes.length > 1 && <Segmented label="Which round" value={String(at)} options={m.takes.map((t, i) => [String(i), <span className="inline-block max-w-[17ch] truncate align-bottom" title={t.said}>{t.said}</span>] as const)} onChange={(v) => setSeen([m.takes.length, Number(v)])} />}
      </header>
      {m.state === "asks" ? <div className="pb-2"><Blank shape={7} still>Waits for your yes</Blank></div>
        : m.kind === "picture" ? <Choice {...p} /> : m.kind === "video" ? (first ? <Film key={first.path} file={first} /> : making && <Blank shape={m.shape ?? 16 / 9} />)
        : m.kind === "music" ? (first ? <Tune key={first.path} file={first} title={m.title} /> : making && <Blank shape={9} />)
        : m.kind === "voice" ? <Voices {...p} /> : m.kind === "written" ? <Written id={p.id} m={m} path={first?.path ?? m.given?.[0]} /> : <Strip m={m} files={p.files} />}
      {(m.state === "failed" || m.state === "stopped" || (m.state === "done" && m.why)) && <p role={m.state === "failed" ? "alert" : undefined} className="px-3.5 pb-3 pt-1 text-muted">{m.state === "stopped" ? (m.late ? `Stopped. ${m.late === 1 ? "One was" : `${m.late} were`} already on the way: ${m.late === 1 ? "it" : "they"} may still come, and ${m.late === 1 ? "is" : "are"} paid for.` : "Stopped.") : m.why}</p>}
      {(m.kind !== "written" || !m.lines?.length) && m.state !== "asks" && <Foot {...p} making={making} />}
    </section>
  );
}

type Part = { id: string; m: Made; take: number; files: MadeFile[]; sel: number; pick: (n: number) => void; /** to another round, and one in it */ goTo: (take: number, n: number) => void };
const NEXT: Partial<Record<Made["kind"], [more: string, change: string, hint: string]>> = {
  picture: ["More like these", "Change it…", "What should change? “Taller ears, at night”"], music: ["Another", "Change it…", "What should change? “Slower, with a flute”"],
  video: ["Another", "Change it…", "What should change? “The fox comes from the right”"], voice: ["Other voices", "Change it…", "How should it sound? “Slower, like a secret”"] };

/** Who made it and what it cost on the left, what to do with it on the right; one line for a change in their place. */
function Foot({ id, m, take, files, sel, making }: Part & { making: boolean }) {
  const [asks, setAsks] = useState(false), [text, setText] = useState(""), next = NEXT[m.kind], there = !!m.at && m.at[0] === take && m.at[1] === sel, field = useRef<HTMLInputElement>(null);
  const first = m.takes[0], each = first && !first.unpriced ? first.cost / Math.max(1, first.files.length) : null, by = <>{m.by}{m.via && ` through ${m.via}`}</>;
  // (one that makes pictures from words alone cannot change one; who made it may be gone from the lists: then the core says)
  const maker = jobOf(useContext(JobsCtx), m.kind as "picture")?.models.find((x) => x.id === m.maker), fixed = maker?.edits === false;
  const change = () => { if (!text.trim()) return; void core.make("change", id, { take, one: sel, text: text.trim() }); setText(""); setAsks(false); };
  if (making) return (
    <footer className="flex min-h-[46px] items-center gap-2.5 px-3.5 pb-2 pt-1.5">
      <Mark size={16} motion="write" />
      <Parts className="min-w-0 flex-1 truncate" items={[<span className="tz-live">{m.kind === "picture" ? `Making ${m.want === 1 ? "a picture" : `${m.want} pictures`}` : m.kind === "music" ? "Composing" : m.kind === "voice" ? "Speaking" : m.kind === "written" ? "Writing it down" : "Making the video"}</span>,
        <Since key={m.began} began={m.began ?? 0} about={m.about} />, m.about && m.about > 40 && <span className="text-faint">you can go on meanwhile</span>]} />
      <button type="button" onClick={() => void core.make("stop", id)} className={quietButton}>Stop</button>
    </footer>
  );
  if (asks) return (
    <footer className="flex min-h-[46px] items-center gap-1.5 px-2 pb-2 pt-1.5">
      <label className="tz-fade flex h-[30px] min-w-0 flex-1 items-center gap-2 rounded-md border border-line-strong bg-field pl-2.5 pr-1 focus-within:border-accent">
        <input ref={field} autoFocus value={text} onChange={(e) => setText(e.target.value)} aria-label="What should change" placeholder={next?.[2]} className="min-w-0 flex-1 bg-transparent text-[13px] text-ink outline-none placeholder:text-faint"
          onKeyDown={(e) => { if (e.nativeEvent.isComposing) return; if (e.key === "Enter") { e.preventDefault(); change(); } if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); setAsks(false); } }} />
        {each != null && <span className="flex-none text-[11.5px] tabular-nums text-faint">{about(each)}</span>}
        <button type="button" disabled={!text.trim()} onClick={change} aria-label="Have it changed" title="Have it changed (Enter)" className={iconKey}><CornerDownLeft size={14} strokeWidth={1.5} /></button>
      </label>
      <button type="button" onClick={() => setAsks(false)} aria-label="Leave it as it is" title="Leave it as it is (Esc)" className={iconKey}><X size={15} strokeWidth={1.5} /></button>
    </footer>
  );
  return (
    <footer className="flex min-h-[46px] flex-wrap items-center gap-x-1.5 gap-y-1 px-2 pb-2 pt-1.5">
      <Parts className="min-w-[120px] flex-1 truncate pl-1.5 text-[11.5px] text-faint" items={[m.kind === "watched" ? `${m.by} looked at ${files.length} of ${m.of} pictures, where something changed` : by, m.kind === "watched" ? m.tokens && `~${m.tokens.toLocaleString("en-US")} tokens` : paidSaid(m) && <span className="tabular-nums">{paidSaid(m)}</span>]} />
      {next && files.length > 0 && <>
        <button type="button" onClick={() => void core.make("more", id, { take })} className={`${plainButton} text-ink-2`}>{m.kind === "voice" && !files[0].voice ? "Read it again" : next[0]}</button>
        <button type="button" disabled={fixed} title={fixed ? (m.kind === "voice" ? `${m.by} takes no directions for how to speak. Another model does: Settings, Models by job` : `${m.by} makes pictures from words alone. Another model can change one: Settings, Models by job`) : undefined} onClick={() => setAsks(true)} className={`${plainButton} text-ink-2`}>{next[1]}</button>
        {m.put && (there ? <span className="tz-fade ml-1 flex min-w-0 items-center gap-1.5 text-ok"><Check size={14} strokeWidth={1.75} className="flex-none" /><span className="min-w-0 truncate" title={m.put}>In <span className="font-mono text-[11.5px]">{m.put}</span></span><button type="button" onClick={() => void core.make("back", id)} className={`${plainButton} text-muted`}>Take out</button></span>
          : <button type="button" onClick={() => { keepVoice(m.maker, files[sel]); void core.make("use", id, { take, one: sel }); }} title={`Writes ${m.put}${m.at ? ", in place of the one there" : ""}`} className={`${accentButton} ml-1 flex items-center gap-1.5`}><FolderInput size={13} strokeWidth={1.75} />Put in the project</button>)}
      </>}
      {(next || m.kind === "written") && !files.length && !m.late && <button type="button" onClick={() => void core.make("more", id, { take: 0 })} className={quietButton}>Try again</button>}
    </footer>
  );
}

/** How long it has been at it, of about how long that takes; a clock of the window's own, since the core only speaks at the end. */
function Since({ began, about }: { began: number; about?: number }) {
  const [now, setNow] = useState(Date.now);
  useEffect(() => { const t = setInterval(() => setNow(Date.now()), 500); return () => clearInterval(t); }, []);
  const s = Math.max(0, Math.floor((now - (began || now)) / 1000)), said = (n: number) => (n < 90 ? `${n} s` : `${Math.floor(n / 60)} min${n % 60 && n < 600 ? ` ${n % 60} s` : ""}`);
  return <span className="tabular-nums text-faint">{said(s)}{about ? (s <= about ? ` of about ${said(about)}` : `, longer than the usual ${said(about)}`) : ""}</span>;
}

/** A sheet with nothing on it yet. */
function Blank({ shape, still, children }: { shape: number; still?: boolean; children?: ReactNode }) {
  return <div className="px-2"><div className={`tz-blank grid place-items-center rounded-lg text-muted ${still ? "still" : ""}`} style={{ aspectRatio: shape }}>{children}</div></div>;
}

/** The picture itself; null while it loads, false where it is not there (any more). */
function usePicture(path: string | undefined) {
  const from = useContext(PicturesCtx), [src, setSrc] = useState<string | null | false>(null);
  useEffect(() => { let here = true; if (path && from) from.file(path).then(async (s) => { const i = new Image(); i.src = s; await i.decode().catch(() => {}); if (here) setSrc(s); }, () => { if (here) setSrc(false); }); return () => { here = false; }; }, [path, from]);
  return src;
}

/** Pictures to choose from: a click chooses, the corner opens it large. */
function Choice({ m, take, files, sel, pick, goTo }: Part) {
  const n = m.takes[take] ? files.length : m.want, coming = m.state === "making" && !m.takes[take], [show, setShow] = useState<number | null>(null), late = m.state === "making" && take === m.takes.length - 1 && files.length < m.want ? m.want - files.length : 0;
  // a changed one stands beside the one it came from
  const from = m.takes[take]?.from, was = from && m.takes[from[0]]?.files[from[1]];
  const total = coming ? m.want : n + late, cols = was ? 2 : total, pics: Pic[] = files.map((f) => ({ name: f.name ?? f.path, path: f.path }));
  return (
    <>
      <div role="radiogroup" aria-label="Which one" onKeyDown={(e) => rovingKeys(e, files.map((_, i) => i), sel, pick)} className="grid gap-2 px-2" style={{ gridTemplateColumns: `repeat(${Math.min(4, cols)}, minmax(0, 1fr))`, maxWidth: cols === 1 ? 420 : undefined }}>
        {Array.from({ length: total }, (_, i) => files[i] ? <Tile key={`${take} ${files[i].path}`} f={files[i]} shape={m.shape ?? 1} on={i === sel} used={m.at?.[0] === take && m.at[1] === i} alone={cols === 1} order={i} onPick={() => pick(i)} onLarge={() => { pick(i); setShow(i); }} />
          : <div key={`blank ${i}`} className="tz-blank rounded-lg" style={{ aspectRatio: m.shape ?? 1, animationDelay: `${i * -0.4}s` }} />)}
        {was && <Before f={was} shape={m.shape ?? 1} onClick={() => goTo(from[0], from[1])} />}
      </div>
      {show != null && <Viewer pics={pics} at={show} onClose={() => setShow(null)} />}
    </>
  );
}
/** What a changed picture was before: a click goes back to it. */
function Before({ f, shape, onClick }: { f: MadeFile; shape: number; onClick: () => void }) {
  const src = usePicture(f.path);
  return (
    <button type="button" onClick={onClick} title={`Back to it: ${f.name}`} aria-label={`Before: ${f.name}`} className="tz-fade group/was relative block overflow-hidden rounded-lg bg-field" style={{ aspectRatio: shape }}>
      {src && <img src={src} alt="" draggable={false} className="size-full object-cover opacity-45 transition-opacity duration-150 group-hover/was:opacity-100" />}
      <span className="absolute bottom-2 left-2 rounded-md border border-line-strong bg-card px-1.5 py-px text-[11.5px] text-ink-2">Before</span>
    </button>
  );
}
function Tile({ f, shape, on, used, alone, order, onPick, onLarge }: { f: MadeFile; shape: number; on: boolean; used: boolean; alone: boolean; order: number; onPick: () => void; onLarge: () => void }) {
  const src = usePicture(f.path);
  return (
    <div className="group/tile relative" style={{ aspectRatio: shape }}>
      <button type="button" role="radio" aria-checked={on} aria-label={f.name} tabIndex={on ? 0 : -1} onClick={onPick} onDoubleClick={onLarge}
        className={`block size-full overflow-hidden rounded-lg bg-field outline-offset-[3px] transition-shadow duration-150 ${on && !alone ? "shadow-[0_0_0_2px_var(--card),0_0_0_4px_var(--accent)]" : ""}`}>
        {src ? <img src={src} alt="" draggable={false} className="tz-unfold size-full object-cover" style={{ animationDelay: `${order * 70}ms` }} /> : src === false ? <span title={f.path} className="tz-blank still grid size-full place-items-center px-2 text-[11.5px] text-muted">Not here any more</span> : <span className="tz-blank block size-full" />}
      </button>
      {used && <span aria-label="In the project" title="In the project" className="tz-fade pointer-events-none absolute bottom-1.5 left-1.5 grid size-5 place-items-center rounded-full bg-accent text-on-accent"><Check size={12} strokeWidth={2.5} /></span>}
      <button type="button" onClick={onLarge} aria-label={`${f.name}: show it larger`} title="Larger" className="absolute right-1.5 top-1.5 grid size-6 place-items-center rounded-md border border-line-strong bg-card text-ink opacity-0 transition-opacity duration-100 focus-visible:opacity-100 group-hover/tile:opacity-100"><Maximize2 size={12} strokeWidth={1.75} /></button>
    </div>
  );
}

/** A sound's bytes, from here or from the computer its conversation is on. */
function useSounds() {
  const from = useContext(PicturesCtx);
  return from?.sound ?? ((path: string) => core.soundData(path));
}

/** Music: its wave to play and to go through; round and round, as a game has it (a click of a button plays once). */
function Tune({ file, title }: { file: MadeFile; title: string }) {
  const sound = useSounds();
  return <Looped first={(file.secs ?? 0) >= 10} name={title} load={() => sound(file.path)} />;
}

/** One text in several voices: the words once, a voice a row. Playing one chooses it. */
function Voices({ m, take, files, sel, pick }: Part) {
  const sound = useSounds(), coming = m.state === "making" && take === Math.max(0, m.takes.length - 1) ? Math.max(0, m.want - files.length) : 0, alone = files.length + coming === 1;
  return (
    <div className="px-2">
      {m.words && <blockquote tabIndex={m.words.length > 400 ? 0 : undefined} className="max-h-[156px] overflow-y-auto whitespace-pre-line px-1.5 pb-2.5 pt-0.5 font-prose text-[16px] leading-[1.55] text-ink">{m.words}</blockquote>}
      <div role="radiogroup" aria-label="Which voice" onKeyDown={(e) => { if (e.key.startsWith("Arrow") && !(e.target as HTMLElement).matches("[role=radio]")) return; rovingKeys(e, files.map((_, i) => i), sel, pick); }} className="divide-y divide-line-soft border-t border-line-soft">
        {files.map((f, i) => (
          <div key={f.path} className="flex items-center">
            <button type="button" role="radio" aria-checked={i === sel} tabIndex={i === sel ? 0 : -1} onClick={() => pick(i)} title={f.note} className="flex w-[172px] flex-none items-center gap-2.5 self-stretch rounded-md px-1.5 text-left hover:bg-transparent">
              {!alone && <span aria-hidden="true" className={`grid size-4 flex-none place-items-center rounded-full border-[1.5px] ${i === sel ? "border-accent" : "border-control"}`}>{i === sel && <span className="size-2 rounded-full bg-accent" />}</span>}
              <span className="min-w-0"><span className="block truncate text-[13px] text-ink">{f.name}</span><span className="block truncate text-[11.5px] text-faint">{f.note}</span></span>
            </button>
            <div className="min-w-0 flex-1" onClickCapture={() => i !== sel && pick(i)}><Sound small why name={f.name ?? f.path} load={() => sound(f.path)} /></div>
          </div>
        ))}
        {Array.from({ length: coming }, (_, i) => <div key={i} className="py-2.5"><div className="tz-blank h-8 rounded-md" style={{ animationDelay: `${i * -0.4}s` }} /></div>)}
      </div>
    </div>
  );
}

/** A film with the window's own controls: the engines' bars look like another program's, and each like its own. */
function Film({ file }: { file: MadeFile }) {
  const [src, setSrc] = useState<string | null>(null), [on, setOn] = useState(false), [at, setAt] = useState(0), [long, setLong] = useState(file.secs ?? 0), [quiet, setQuiet] = useState(false), [went, setWent] = useState(false), v = useRef<HTMLVideoElement>(null), bar = useRef<HTMLDivElement>(null);
  useEffect(() => { let here = true; void core.filmUrl(file.path).then((u) => here && setSrc(u), () => {}); return () => { here = false; }; }, [file.path]);
  useEffect(() => { if (!on) return; let f = 0; const look = () => { if (v.current) setAt(v.current.currentTime); f = requestAnimationFrame(look); }; look(); return () => cancelAnimationFrame(f); }, [on]);
  const toggle = () => { const e = v.current; if (!e) return; if (e.paused) { setWent(true); void e.play().catch(() => {}); } else e.pause(); };
  const go = (t: number) => { const e = v.current; if (!e || !long) return; e.currentTime = Math.max(0, Math.min(long, t)); setAt(e.currentTime); setWent(true); };
  const where = (x: number) => { const r = bar.current!.getBoundingClientRect(); return ((x - r.left) / r.width) * long; };
  return (
    <div className="px-2">
      <div className="group/film relative overflow-hidden rounded-lg bg-field" style={{ aspectRatio: 16 / 9 }}>
        {src && <video ref={v} src={src} muted={quiet} playsInline preload="auto" onClick={toggle} onPlay={() => setOn(true)} onPause={() => setOn(false)} onEnded={() => setAt(0)} onLoadedMetadata={(e) => { setLong(e.currentTarget.duration); if (!went) e.currentTarget.currentTime = e.currentTarget.duration * 0.46; }} className="tz-unfold block size-full cursor-pointer object-cover" />}
        {!on && src && <button type="button" onClick={() => { if (!went && v.current) v.current.currentTime = 0; toggle(); }} aria-label="Play" className="tz-fade absolute inset-0 m-auto grid size-14 place-items-center rounded-full bg-[#0f0e0cb8] text-[#f5f1e9] transition-transform duration-150 hover:scale-105 hover:bg-[#0f0e0ce0]"><Play size={22} strokeWidth={1.6} fill="currentColor" className="translate-x-[1.5px]" /></button>}
      </div>
      <div className="flex items-center gap-2.5 px-1 pt-2">
        <button type="button" onClick={() => { if (!went && v.current?.paused) v.current.currentTime = 0; toggle(); }} aria-label={on ? "Pause" : "Play"} className={iconKey}>{on ? <Pause size={14} strokeWidth={1.6} /> : <Play size={14} strokeWidth={1.6} />}</button>
        <div ref={bar} role="slider" tabIndex={0} aria-label="Where in the video" aria-valuemin={0} aria-valuemax={Number(long.toFixed(1))} aria-valuenow={Number((went ? at : 0).toFixed(1))} aria-valuetext={`${clock(went ? at : 0, long)} of ${clock(long)}`}
          onPointerDown={(e) => { if (e.button) return; e.currentTarget.setPointerCapture(e.pointerId); go(where(e.clientX)); }} onPointerMove={(e) => { if (e.currentTarget.hasPointerCapture(e.pointerId)) go(where(e.clientX)); }}
          onKeyDown={(e) => { const d = { ArrowRight: 0.5, ArrowLeft: -0.5 }[e.key]; if (d) { e.preventDefault(); go(at + d); } else if (e.key === " ") { e.preventDefault(); toggle(); } }} className="group/bar flex h-6 min-w-0 flex-1 cursor-pointer touch-none items-center">
          <span className="relative h-[3px] w-full rounded-full bg-line-strong"><span className="absolute inset-y-0 left-0 rounded-full bg-accent" style={{ width: `${long && went ? (at / long) * 100 : 0}%` }} /><span className="absolute top-1/2 size-[11px] -translate-x-1/2 -translate-y-1/2 rounded-full bg-accent opacity-0 transition-opacity group-hover/bar:opacity-100" style={{ left: `${long && went ? (at / long) * 100 : 0}%` }} /></span>
        </div>
        <span className="flex-none text-[11.5px] tabular-nums text-muted"><span className="text-ink">{clock(went ? at : 0, long)}</span> / {clock(long)}</span>
        <button type="button" aria-pressed={quiet} onClick={() => setQuiet(!quiet)} aria-label={quiet ? "Sound on" : "Sound off"} title={quiet ? "Sound on" : "Sound off"} className={iconKey}>{quiet ? <VolumeX size={14} strokeWidth={1.6} /> : <Volume2 size={14} strokeWidth={1.6} />}</button>
        <button type="button" onClick={() => void v.current?.requestFullscreen?.().catch(() => {})} aria-label="Whole screen" title="Whole screen" className={iconKey}><Maximize2 size={13} strokeWidth={1.6} /></button>
      </div>
    </div>
  );
}

/** A recording written down: who said what and when, as far as the model told. A line plays from there; a name is given once and
 * stands everywhere. */
function Written({ id, m, path }: { id: string; m: Made; path?: string }) {
  const sound = useSounds(), [who, setWho] = useState(m.who ?? []), [names, setNames] = useState<number | null>(null), hand = useRef<Hand | null>(null), [ready, setReady] = useState(false), [now, setNow] = useState<number | null>(null), [done, copy] = useCopy("Could not copy it. Select the text and copy it by hand.");
  const lines = m.lines ?? [], when = timed(m), several = who.length > 1, lit = now == null || !when ? -1 : lines.reduce((k, l, i) => (l[0] <= now + 0.05 ? i : k), -1), long = m.secs ?? 0, key = (m.who ?? []).join("\n");
  // (named in another window, or on the phone)
  useEffect(() => setWho(m.who ?? []), [key]);
  const name = (w: number, to: string) => { const all = who.map((x, i) => (i === w ? to.trim() : x)); setNames(null); if (all[w] !== who[w]) { setWho(all); void core.make("names", id, { who: all }); } };
  return (
    <>
      {path && <Sound small why name={m.title} load={() => sound(path)} hand={hand} onAt={setNow} onReady={() => setReady(true)} marks={when ? lines.map((l) => l[0]) : undefined} />}
      {!lines.length ? m.state === "making" && <div aria-hidden="true" className="space-y-2 border-t border-line-soft px-3.5 pb-2 pt-3">{[82, 64, 73].map((w, i) => <div key={w} className="tz-blank h-3 rounded" style={{ width: `${w}%`, animationDelay: `${i * -0.4}s` }} />)}</div> : <>
      {several && <div className="flex flex-wrap items-baseline gap-x-1 border-t border-line-soft px-3.5 pb-1 pt-2.5 text-muted">
        <span>Between</span>
        {who.map((_, w) => <span key={w} className="flex items-baseline gap-1">{w > 0 && w === who.length - 1 && <span>and</span>}{names === w
          ? <input autoFocus aria-label={`Who is speaker ${w + 1}`} defaultValue={who[w]} placeholder={`Speaker ${w + 1}`} maxLength={60} onBlur={(e) => name(w, e.target.value)} onKeyDown={(e) => { if (e.nativeEvent.isComposing) return; if (e.key === "Escape") e.currentTarget.value = who[w]; if (e.key === "Enter" || e.key === "Escape") { e.preventDefault(); e.stopPropagation(); e.currentTarget.blur(); } }} className="tz-word w-[110px]" />
          : <span className="whitespace-nowrap"><button type="button" onClick={() => setNames(w)} title="Say who this is: the name goes in every line" className="tz-word cursor-text">{saidBy(w, who)}</button>{w < who.length - 2 && ","}</span>}</span>)}
        {who.every((x) => !x) && names == null && <span className="text-faint">{m.parts ? `(it went in ${m.parts} parts, so one person can be here twice: click a name to say who it is)` : "(click a name to say who it is)"}</span>}
      </div>}
      <ol className={`max-h-[320px] overflow-auto px-2 pb-2 ${several ? "" : "border-t border-line-soft pt-2"}`}>
        {lines.map(([t, w, text], i) => {
          const row = <>
            {when && <span className={`${long >= 3600 ? "w-[44px]" : "w-[34px]"} flex-none text-right text-[11.5px] tabular-nums ${lit === i ? "text-accent-ink" : "text-faint"}`}>{clock(t, Math.max(long, 10))}</span>}
            {several && <span title={saidBy(w, who)} className={`w-[76px] flex-none truncate font-medium ${w % 2 ? "text-muted" : "text-ink"}`}>{saidBy(w, who)}</span>}
            <span className={`min-w-0 flex-1 text-[13px] ${lit === i ? "text-ink" : "text-ink-2"}`}>{text}</span></>, box = `flex w-full items-baseline gap-3 rounded-md px-1.5 py-[4px] text-left ${lit === i ? "bg-accent-soft" : ""}`;
          return <li key={i}>{when && ready ? <button type="button" onClick={() => hand.current?.play(t)} title={`Play it from ${clock(t, Math.max(long, 10))}`} className={`${box} ${lit === i ? "" : "hover:bg-hover"}`}>{row}</button> : <div className={`${box} select-text`}>{row}</div>}</li>;
        })}
      </ol>
      <footer className="flex min-h-[46px] flex-wrap items-center gap-1.5 border-t border-line-soft px-2 py-1.5">
        <Parts className="min-w-[120px] flex-1 truncate pl-1.5 text-[11.5px] text-faint" items={[<>{m.by}{m.via && ` through ${m.via}`}</>, paidSaid(m), ...(m.saved ? [] : ["It can mishear a word"])]} />
        <button type="button" onClick={() => copy(textOf(m, who))} className={`${plainButton} text-ink-2`}>{done != null ? "Copied" : "Copy the text"}</button>
        <SaveText name={m.title.replace(/\.[^.]+$/, "")} saved={m.saved} plain={!when} onSave={(as) => void core.make("save", id, { as, text: as === "srt" ? srtOf(m, several ? who : []) : `${textOf(m, who)}\n` })} />
      </footer></>}
    </>
  );
}

/** Into the project, as words or as subtitles for a film. */
function SaveText({ name, saved, plain, onSave }: { name: string; saved?: string; /** no times: words alone */ plain: boolean; onSave: (as: "txt" | "srt") => void }) {
  const [at, setAt] = useState<{ x: number; y: number } | null>(null), b = useRef<HTMLButtonElement>(null);
  return <>
    <button ref={b} type="button" aria-haspopup={plain ? undefined : "menu"} aria-expanded={plain ? undefined : !!at} onClick={() => { if (plain) return onSave("txt"); const r = b.current!.getBoundingClientRect(); setAt(at ? null : { x: r.left, y: r.bottom + 6 }); }} className={saved ? `${plainButton} text-ink-2` : accentButton}>{saved ? <><Check size={13} strokeWidth={1.75} className="mr-1 inline text-ok" />In the project: {saved}</> : "Put in the project"}</button>
    {at && <PopMenu at={at} anchor={b.current} label="Save it as" onClose={() => setAt(null)}>{([["txt", "The text", `${name}.txt`], ["srt", "Subtitles", `${name}.srt`]] as const).map(([as, label, file]) => (
      <button key={as} role="menuitem" onClick={() => { setAt(null); onSave(as); }} className={menuItem}><span className="min-w-0 flex-1">{label}</span><span className="flex-none text-[11.5px] text-faint">{file}</span></button>))}</PopMenu>}
  </>;
}

/** What was looked at of a screen recording: the moments where something changed, not every second of it. */
function Strip({ m, files }: { m: Made; files: MadeFile[] }) {
  const [show, setShow] = useState<number | null>(null);
  return (
    <>
      <div className="grid gap-2 px-2" style={{ gridTemplateColumns: `repeat(${files.length || m.want}, minmax(0, 1fr))` }}>
        {files.length ? files.map((f, i) => <Moment key={f.path} f={f} long={m.secs ?? 0} order={i} onOpen={() => setShow(i)} />) : Array.from({ length: m.want }, (_, i) => <div key={i} className="tz-blank rounded-md" style={{ aspectRatio: m.shape ?? 0.75, animationDelay: `${i * -0.3}s` }} />)}
      </div>
      {show != null && <Viewer pics={files.map((f) => ({ name: `${m.title} at ${clock(f.secs ?? 0, m.secs)}`, path: f.path }))} at={show} onClose={() => setShow(null)} />}
    </>
  );
}
function Moment({ f, long, order, onOpen }: { f: MadeFile; long: number; order: number; onOpen: () => void }) {
  const src = usePicture(f.path);
  return (
    <button type="button" onClick={onOpen} aria-label={`At ${clock(f.secs ?? 0, long)}: show it larger`} className="group/m block rounded-md text-left hover:bg-transparent">
      <span className="block overflow-hidden rounded-md border border-line bg-field group-hover/m:border-accent">{src ? <img src={src} alt="" className="tz-unfold block w-full" style={{ animationDelay: `${order * 60}ms` }} /> : <span className="tz-blank block" style={{ aspectRatio: 0.75 }} />}</span>
      <span className="mt-1 block text-center text-[11.5px] tabular-nums text-faint">{clock(f.secs ?? 0, long)}</span>
    </button>
  );
}
