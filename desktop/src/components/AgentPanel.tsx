import { LoaderCircle, Square, X } from "lucide-react";
import { useEffect, useRef } from "react";
import { messages as viewMessages } from "../lib/fromView";
import type { Sub, Task, View } from "../lib/tazuna";
import { Parts } from "./Sep";
import { Transcript } from "./Transcript";
import { quietButton } from "./Controls";

const tokens = (n: number) => (n >= 1000 ? `${(n / 1000).toFixed(1)}k tokens` : n > 0 ? `${n} tokens` : null);

/** A subagent's own conversation beside the one that started it (desktop 0.1.92; the terminal's ctrl-b, enter): what it
 * was asked, its reasoning, steps and answers so far, drawn as any conversation. Read only: it answers to the agent that
 * started it, not to you. While it runs it can be stopped here; the conversation and its other tasks go on. */
export function AgentPanel({ view, task, sub, title, running, onStop, onClose, over }: {
  /** `sub`: the core's subagent for it (design review 15), its type and how it ended in the window's words */
  view: View | null; task?: Task; sub?: Sub; title: string; running: boolean; onStop?: () => void; onClose: () => void;
  /** narrow window: floats over the conversation instead of crushing the reading column */ over?: boolean;
}) {
  const closeRef = useRef(onClose);
  closeRef.current = onClose;
  useEffect(() => {
    const esc = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      if (document.querySelector("[role=dialog]:not(.tz-out), [role=alertdialog]:not(.tz-out), [role=menu], .tz-pop:not([data-side]):not(.tz-out)")) return;
      e.preventDefault(); e.stopPropagation(); closeRef.current();
    };
    window.addEventListener("keydown", esc, true);
    return () => window.removeEventListener("keydown", esc, true);
  }, []);
  const ended = sub ? (sub.status === "stopped" && sub.by_you ? "stopped by you" : sub.status) : task?.status ?? "ended";
  const n = sub ?? task;
  const messages = view ? viewMessages(view) : [];
  return (
    <aside data-side aria-label="Subagent" className={over
      ? "tz-pop fixed bottom-9 right-4 top-[calc(48*var(--tz-pt)+8px)] z-30 flex w-[min(440px,calc(100vw-2rem))] flex-col overflow-hidden rounded-xl border border-line-strong bg-main"
      : "tz-enter mr-2 mt-[calc(8*var(--tz-pt))] flex min-h-0 w-[432px] flex-col overflow-hidden rounded-xl bg-main shadow-sheet"}>
      {/* one row, the conversation's header's height (design review 11), a drag region as it is */}
      <div data-tauri-drag-region="deep" className="flex h-[calc(40*var(--tz-pt)+1px)] flex-none items-center gap-2 border-b border-line-soft pl-4 pr-3">
        <span className="flex min-w-0 flex-1 items-baseline gap-2"><span className="max-w-[55%] flex-none truncate font-medium" title={title}>{title || "Subagent"}</span>
          <Parts className="min-w-0 truncate text-[12px] text-faint" items={[sub?.type || task?.agent || "subagent", running ? "working" : ended,
            n && tokens(n.tokens), n && n.tools > 0 && `${n.tools} step${n.tools === 1 ? "" : "s"}`]} /></span>
        {running && onStop && <button onClick={onStop} disabled={sub?.stopping} title={sub?.stopping ? "Asked to stop: waiting for claude" : "Stop this subagent: the conversation and its other tasks go on"}
          className={`flex flex-none items-center gap-1.5 ${quietButton} disabled:!opacity-100 disabled:text-muted`}>{sub?.stopping ? <LoaderCircle size={11} strokeWidth={1.75} className="animate-spin text-live" /> : <Square size={9} strokeWidth={2} fill="currentColor" />}{sub?.stopping ? "Stopping…" : "Stop"}</button>}
        <button onClick={onClose} title="Close (Esc)" aria-label="Close" className="grid size-6 place-items-center rounded text-muted hover:bg-hover"><X size={15} strokeWidth={1.5} /></button>
      </div>
      {!view && <div className="px-4 pt-4 text-[12.5px] text-faint">Reading what it has done so far…</div>}
      {view && messages.length === 0 && <div className="px-4 pt-4 text-[12.5px] text-faint">Nothing from it yet.</div>}
      {/* it works until its task ends: the transcript's own "working" line under what it has said so far */}
      <Transcript messages={messages} busy={running} activity={running ? "Tool" : undefined} jumps={false} />
    </aside>
  );
}
