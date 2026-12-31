// A diagram an answer writes as Mermaid text, drawn in the code block's own frame: Diagram or Source, the source to copy, a
// click for a larger one. While it is written it is its text; what can't be drawn stays that, and says why.
import { Info } from "lucide-react";
import { useEffect, useRef, useState, useSyncExternalStore } from "react";
import { glide } from "../lib/glide";
import type { Drawing } from "../lib/mermaid";
import { Segmented } from "./Controls";
import { CopyWords, useCopy } from "./Copied";
import { useNear, Viewer } from "./Pictures";

// the window's colours (styles.css) the drawings are in: another theme, or a plugin's, and they are drawn again
const COLOURS = ["main", "card", "field", "ink", "muted", "line-soft", "line-strong", "live", "live-soft", "bad"];
let colours = "";
const drawnFor = new Set<() => void>();
const read = () => { const css = getComputedStyle(document.documentElement); return COLOURS.map((c) => css.getPropertyValue(`--${c}`).trim()).join("|"); };
// (with no diagram there, read when the first one asks: WebKit runs the app before its styles are in, and all of them were "")
const changed = () => { const now = drawnFor.size ? read() : ""; if (now !== colours) { colours = now; drawnFor.forEach((f) => f()); } };
if (typeof document !== "undefined") { new MutationObserver(changed).observe(document.documentElement, { attributes: true, attributeFilter: ["class", "style"] }); addEventListener("load", changed); }
const useColours = () => useSyncExternalStore((f) => { drawnFor.add(f); return () => { drawnFor.delete(f); }; }, () => (colours ||= read()), () => "");

type Result = Drawing | { wrong: string };
const kept = new Map<string, Result>(), under = new Map<string, Promise<Result>>();
/** (a phone without a network, or whose page comes from its computer, where Mermaid's megabyte is not) */
const NONE: Result = { wrong: "Diagram preview is unavailable here. You can still view or copy its source." };
/** `source` drawn once in these colours; the last forty are kept. */
function drawing(source: string, colours: string): Promise<Result> {
  const key = colours + source, had = kept.get(key);
  if (had) return Promise.resolve(had);
  if (!under.has(key)) under.set(key, import("../lib/mermaid").then((m) => m.draw(source, colours.split("|")).catch((e): Result => ({ wrong: wrong(e) })), () => NONE).then((r) => {
    under.delete(key);
    if (r !== NONE) kept.set(key, r);
    if (kept.size > 40) kept.delete(kept.keys().next().value!);
    return r;
  }));
  return under.get(key)!;
}
function wrong(e: { code?: string; message?: string }) {
  if (e?.code === "UNSUPPORTED_DIAGRAM") return "tazuna doesn't draw this kind of diagram, so here is its source.";
  const line = /line (\d+)/i.exec(e?.message ?? "")?.[1];
  return line ? `This diagram has a mistake on line ${line}, so here is its source.` : "This diagram could not be drawn, so here is its source.";
}

/** Marks which ends of a scroller have more of it past them (`data-cut`: "left", "right" or both; styles.css fades them). */
const watchCut = (el: HTMLElement | null) => {
  if (!el) return;
  const see = () => { const cut = [el.scrollLeft > 2 && "left", el.scrollLeft + el.clientWidth < el.scrollWidth - 2 && "right"].filter(Boolean).join(" "); if (cut) el.dataset.cut = cut; else delete el.dataset.cut; };
  const size = new ResizeObserver(see);
  size.observe(el); el.addEventListener("scroll", see, { passive: true }); see();
  return () => { size.disconnect(); el.removeEventListener("scroll", see); };
};

export function Diagram({ source, live }: { source: string; live: boolean }) {
  const colours = useColours(), [done, copy] = useCopy("Could not copy the source. Select it and copy manually.");
  const [got, setGot] = useState<Result | null>(() => kept.get(colours + source) ?? null), [view, setView] = useState<"diagram" | "source">("diagram"), [large, setLarge] = useState(false);
  // its text was in sight (it was being written): the drawing takes its place in sight too
  const written = useRef(live), frame = useRef<HTMLDivElement>(null), body = useRef<HTMLDivElement>(null), [near, setNear] = useState(false);
  useNear(frame, !live && !near, () => setNear(true));
  useEffect(() => {
    if (live || !near) return;
    let on = true;
    drawing(source, colours).then((r) => { if (!on || r === got) return; if (written.current) glide(body.current, () => setGot(r)); else setGot(r); written.current = false; });
    return () => { on = false; };
  }, [source, colours, live, near]);
  const failed = got && "wrong" in got ? got.wrong : null, shown = !live && got && "src" in got ? got : null;
  const text = <pre tabIndex={0} className="outline-offset-[-2px]"><code>{source}</code></pre>;
  return (
    <div ref={frame} className="code-block">
      <div className="code-head">
        {live || failed ? <span>mermaid</span> : <span className="tz-diagram-as" data-holds><Segmented label="Show as" value={view} options={[["diagram", "Diagram"], ["source", "Source"]]} onChange={(v) => glide(body.current, () => setView(v))} /></span>}
        <button type="button" onClick={() => copy(source)} title="Copy the diagram's source"><CopyWords done={done != null}>{live || failed ? "Copy" : "Copy source"}</CopyWords></button>
      </div>
      <div ref={body}>
        {shown && view === "diagram"
          ? <div ref={watchCut} className="tz-draw" data-copy={source}><button type="button" aria-label="Diagram: show it larger" onClick={(e) => { e.currentTarget.focus({ preventScroll: true }); setLarge(true); }} style={{ minWidth: Math.round(shown.w * 0.75) + 32 }}><img src={shown.src} width={shown.w} height={shown.h} alt="Diagram" /></button></div>
          // (one of an older answer: its text's room, not its text, for the moment until it is drawn)
          : <div className={!live && !got && !written.current && view === "diagram" ? "invisible" : undefined}>{text}
            {failed && <p className="tz-draw-wrong"><Info size={13} strokeWidth={1.5} aria-hidden="true" />{failed}</p>}</div>}
      </div>
      {large && shown && <Viewer pics={[{ src: shown.src, name: "Diagram", drawn: true }]} onClose={() => setLarge(false)} />}
    </div>
  );
}
