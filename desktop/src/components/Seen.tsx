// A picture that was looked at for a model that cannot see, opened: the picture itself, and beside it what that model was told.
import { useEffect, useMemo, useState } from "react";
import { core } from "../lib/tazuna";
import { seenOf } from "../lib/seeing";
import { Viewer } from "./Pictures";
import { Parts } from "./Sep";

export function Seen({ result, path, cwd, question }: { result: string; path: string; cwd?: string; question?: string }) {
  const s = useMemo(() => seenOf(result), [result]), [src, setSrc] = useState<string>(), [big, setBig] = useState(false), name = path.slice(path.lastIndexOf("/") + 1);
  useEffect(() => { core.imageData(path, cwd).then(setSrc).catch(() => {}); }, [path, cwd]);
  return (
    <div className="mt-1 overflow-hidden rounded-md bg-field text-[12.5px] leading-[1.55] text-ink-2 select-text">
      <div className="flex flex-wrap gap-x-4 gap-y-2.5 p-3">
        {src && <button type="button" onClick={() => setBig(true)} aria-label={`Preview ${name}`} title="Click to enlarge" className="flex-none self-start overflow-hidden rounded-md border border-line"><img src={src} alt={name} className="block max-h-[190px] max-w-[180px]" /></button>}
        <div className="min-w-[200px] flex-1">
          {question && <p className="mb-1.5 text-muted">Asked: <span className="text-ink-2">{question}</span></p>}
          <div className="max-h-72 overflow-auto whitespace-pre-wrap break-words">{s.text}</div>
        </div>
      </div>
      {s.by && <div className="border-t border-line-soft px-3 py-2 text-[11.5px] leading-[1.55] text-faint"><Parts className="block" items={[<><span className="text-muted">Seen by</span> {s.by}{s.via && ` through ${s.via}`}</>, s.cost, "It can miss a detail"]} /></div>}
      {big && src && <Viewer pics={[{ src, name, path }]} onClose={() => setBig(false)} />}
    </div>
  );
}
