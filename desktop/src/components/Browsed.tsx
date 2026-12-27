// A step on a page, opened: what was done there, one line each, and what the page said to it (the short text the agent reads
// a page as, or the picture it took).
import { ArrowLeft, Eye, Globe, KeyRound, Keyboard, MousePointerClick, MoveVertical, Scaling, TextSearch } from "lucide-react";
import { actionsOf, type Action } from "../lib/browser";

const ICON: Record<Action["do"], typeof Globe> = { open: Globe, read: TextSearch, click: MousePointerClick, type: Keyboard, scroll: MoveVertical, look: Eye, size: Scaling, back: ArrowLeft, login: KeyRound };
const SAID: Record<Action["do"], string> = { open: "Opened", read: "Read", click: "Clicked", type: "Typed", scroll: "Scrolled", look: "Took a picture", size: "Resized to", back: "Went back", login: "You signed in on" };

export function Browsed({ input, result, ok }: { input?: Record<string, unknown> | null; result: string; ok: boolean }) {
  const all = actionsOf(input), shot = /^data:image\//.test(result) ? result : null, text = shot ? "" : result.trim();
  return (
    <div className="mt-1 overflow-hidden rounded-md bg-field text-[12px] leading-[1.5] text-ink-2 select-text">
      {all.length > 1 && <ol className="max-h-56 overflow-auto px-2.5 py-2">{all.map((a, i) => { const I = ICON[a.do] ?? Globe; return (
        <li key={i} className="flex items-baseline gap-2 py-[1.5px]"><I size={12.5} strokeWidth={1.5} className="flex-none translate-y-[2px] text-faint" aria-hidden="true" /><span className="min-w-0 break-words"><span className="text-muted">{SAID[a.do]}</span>{a.text && <> “{a.text}”{a.on && <span className="text-muted"> into</span>}</>}{a.on && <> {a.on}</>}</span></li>); })}</ol>}
      {text && <pre className={`max-h-72 overflow-auto whitespace-pre-wrap break-words px-2.5 py-2 font-mono text-[11.5px] ${all.length > 1 ? "border-t border-line-soft" : ""} ${ok ? "" : "text-bad"}`}>{text}</pre>}
      {shot && <img src={shot} alt="The page as tazuna saw it" className="m-2 max-h-72 max-w-[calc(100%-16px)] rounded border border-line" />}
    </div>
  );
}
