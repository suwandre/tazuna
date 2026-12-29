// A recording the agent had listened to, opened: the sound itself to play, and beside it what was heard, line by line. A line
// is a place in the sound: a click plays from there, and while it plays the line that is heard is the one lit.
import { useMemo, useRef, useState } from "react";
import { core } from "../lib/tazuna";
import { heardOf, lineAt } from "../lib/hearing";
import { Parts } from "./Sep";
import { clock, Sound, type Hand } from "./Sound";

export function Heard({ result, name, question }: { result: string; name: string; question?: string }) {
  const h = useMemo(() => heardOf(result), [result]), hand = useRef<Hand | null>(null), [now, setNow] = useState<number | null>(null), [ready, setReady] = useState(false);
  const marks = useMemo(() => h.lines.flatMap((l) => (l.at === undefined ? [] : [l.at])), [h]), lit = now === null ? -1 : lineAt(h.lines, now), long = h.secs ?? 0;
  return (
    <div className="mt-1 overflow-hidden rounded-md bg-field text-[12.5px] leading-[1.5] text-ink-2 select-text">
      {h.by && <Sound small name={name} load={() => core.heardData(result)} marks={marks} hand={hand} onAt={setNow} onReady={() => setReady(true)} />}
      {question && <p className="border-t border-line-soft px-3 pb-0.5 pt-2 text-muted first:border-0">Asked: <span className="text-ink-2">{question}</span></p>}
      <ol className={`max-h-72 overflow-auto px-1 py-1.5 ${question ? "" : "border-t border-line-soft"}`}>
        {h.lines.map((l, i) => {
          const words = <><span className={`w-[38px] flex-none text-[11.5px] tabular-nums ${lit === i ? "text-accent-ink" : "text-faint"}`}>{l.at === undefined ? "" : clock(l.at, long)}</span><span className={`min-w-0 flex-1 break-words ${lit === i ? "text-ink" : ""}`}>{l.text}</span></>;
          const row = `flex w-full items-baseline gap-3 rounded px-2 py-[3px] text-left ${lit === i ? "bg-accent-soft" : ""}`;
          return <li key={i}>{l.at !== undefined && ready ? <button type="button" onClick={() => hand.current?.play(l.at!)} title={`Play it from ${clock(l.at, long)}`} className={`${row} ${lit === i ? "" : "hover:bg-hover"}`}>{words}</button> : <div className={row}>{words}</div>}</li>;
        })}
      </ol>
      <div className="border-t border-line-soft px-3 py-2 text-[11.5px] leading-[1.55] text-faint">
        {h.measured.length > 0 && <div><span className="text-muted">Measured</span> {h.measured.join(", ")}</div>}
        {h.by && <Parts className="block" items={[<><span className="text-muted">Heard by</span> {h.by}{h.via && ` through ${h.via}`}</>, h.cost, "It can mishear a detail"]} />}
      </div>
    </div>
  );
}
