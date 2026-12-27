// A step on a page, opened: what was done there, one line each, and what the page said to it (the short text the agent reads
// a page as, or the picture it took).
import { ArrowLeft, Clock, CornerDownLeft, Download, Eye, Globe, KeyRound, Keyboard, MousePointerClick, MoveVertical, Palette, Scaling, TextSearch } from "lucide-react";
import { actionsOf, browsedParts, intoOf, saidOf, targetOf, type Does } from "../lib/onpage";
import { Pictures } from "./Pictures";

const ICON: Record<Does, typeof Globe> = { open: Globe, read: TextSearch, click: MousePointerClick, type: Keyboard, scroll: MoveVertical, look: Eye, size: Scaling, back: ArrowLeft, login: KeyRound, key: CornerDownLeft, wait: Clock, design: Palette, save: Download };
const SAID: Record<Does, string> = { open: "Opened", read: "Read", click: "Clicked", type: "Typed", scroll: "Scrolled", look: "Took a picture", size: "Resized to", back: "Went back", login: "You signed in on", key: "Pressed", wait: "Waited", design: "Read the design", save: "Saved" };

export function Browsed({ input, result, ok }: { input?: Record<string, unknown> | null; result: string; ok: boolean }) {
  const all = actionsOf(input), { text, pictures } = browsedParts(result, all.length), said = saidOf(result, all.length);
  return (
    <div className="mt-1 overflow-hidden rounded-md bg-field text-[12px] leading-[1.5] text-ink-2 select-text">
      {all.length > 1 && <ol className="max-h-56 overflow-auto px-2.5 py-2">{all.map((a, i) => { const I = ICON[a.do] ?? Globe, to = targetOf(a, said[i]), into = intoOf(a, said[i]), done = !result || !!said[i]; return (
        <li key={i} className={`flex items-baseline gap-2 py-[1.5px] ${done ? "" : "text-faint"}`}><I size={12.5} strokeWidth={1.5} className="flex-none translate-y-[2px] text-faint" aria-hidden="true" /><span className="min-w-0 break-words"><span className={done ? "text-muted" : ""}>{done ? SAID[a.do] ?? a.do : `Not done: ${a.do}`}</span>{to && <> {a.do === "type" ? `“${to}”` : to}</>}{into && <><span className="text-muted"> into</span> {into}</>}</span></li>); })}</ol>}
      {text && <pre className={`max-h-72 overflow-auto whitespace-pre-wrap break-words px-2.5 py-2 font-mono text-[11.5px] ${all.length > 1 ? "border-t border-line-soft" : ""} ${ok ? "" : "text-bad"}`}>{text}</pre>}
      {pictures.length > 0 && <div className="p-2"><Pictures small list={pictures.map((target) => ({ alt: "The page as tazuna saw it", target }))} /></div>}
    </div>
  );
}
