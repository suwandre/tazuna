// Under a message that begins with /image, /video, /music or /speak: what will be made, said as a sentence whose words can be
// changed, with its price. It goes straight to that model; the one you talk to is not asked, so nothing of a plan is used.
import { useRef, useState } from "react";
import { about, jobOf, modelOf, SHAPES, type JobId, type Jobs } from "../lib/making";
import { menuItem, PopMenu } from "./Controls";
import { Check } from "lucide-react";

export type Direct = { want: number; shape: number; model: string | null; secs: number };
export const DIRECT: Direct = { want: 4, shape: 1, model: null, secs: 5 };

function Word<T>({ label, about: why, value, options, onPick }: { label: string; about: string; value: T; options: [T, string, string?][]; onPick: (v: T) => void }) {
  const [at, setAt] = useState<{ x: number; y: number } | null>(null), b = useRef<HTMLButtonElement>(null);
  return <>
    <button ref={b} type="button" aria-haspopup="menu" aria-expanded={!!at} title={why} onMouseDown={(e) => e.preventDefault()} onClick={() => { const r = b.current!.getBoundingClientRect(); setAt(at ? null : { x: r.left, y: r.bottom + 6 }); }} className="tz-word cursor-pointer whitespace-nowrap">{label}</button>
    {at && <PopMenu at={at} anchor={b.current} label={why} onClose={() => setAt(null)}>{options.map(([v, name, note], i) => (
      <button key={i} role="menuitem" onClick={() => { onPick(v); setAt(null); }} className={menuItem}><Check size={13} strokeWidth={1.75} className={`flex-none ${v === value ? "text-accent-ink" : "invisible"}`} /><span className="min-w-0 flex-1">{name}</span>{note && <span className="flex-none text-[11.5px] tabular-nums text-faint">{note}</span>}</button>))}</PopMenu>}
  </>;
}

export function MakeSentence({ jobs, job: id, words, how, onHow, onSet }: { jobs: Jobs | null; job: JobId; words: string; how: Direct; onHow: (h: Direct) => void; /** to the page where a model is picked for it */ onSet: () => void }) {
  const job = jobOf(jobs, id), m = job?.models.find((x) => x.id === how.model) ?? modelOf(job), set = (p: Partial<Direct>) => onHow({ ...how, ...p });
  const box = "tz-fade pb-2.5 font-prose text-[14.5px] leading-[1.7] text-muted";
  if (!m) return <p className={box}>No model does this yet. <button type="button" onClick={onSet} className="tz-word cursor-pointer">Pick one</button> once, and it is there for the chat too.</p>;
  const n = id === "picture" ? how.want : id === "voice" ? Math.max(0.05, words.length / 1000) : id === "video" ? how.secs : 1, cost = m.price == null ? null : m.price * n;
  const model = <Word label={m.name} about="Which model" value={m.id} options={job!.models.map((x) => [x.id, x.name, x.via])} onPick={(model) => set({ model })} />;
  return (
    <p className={box}>
      {id === "picture" ? <><Word label={how.want === 1 ? "One" : how.want === 2 ? "Two" : "Four"} about="How many" value={how.want} options={[[1, "One"], [2, "Two"], [4, "Four"]]} onPick={(want) => set({ want })} />{" "}
        <Word label={SHAPES.find((s) => s[1] === how.shape)?.[0] ?? "square"} about="Which shape" value={how.shape} options={SHAPES.map(([name, v]) => [v, name.charAt(0).toUpperCase() + name.slice(1)])} onPick={(shape) => set({ shape })} /> {how.want === 1 ? "picture" : "pictures"} with {model}</>
        : id === "video" ? <>A video of <Word label={`${how.secs} seconds`} about="How long" value={how.secs} options={[[4, "4 seconds"], [5, "5 seconds"], [8, "8 seconds"], [10, "10 seconds"]]} onPick={(secs) => set({ secs })} /> with {model}</>
        : id === "music" ? <>Music with {model}</> : <>Read aloud by {model}</>}
      {cost != null && <>, <span className="tabular-nums">{about(cost)}</span></>}. <span className="text-faint">It doesn’t use your plan.</span>
    </p>
  );
}
