import { ArrowUp, Square, X } from "lucide-react";
import { useEffect, useState } from "react";
import { messages as viewMessages, replyOut } from "../lib/fromView";
import type { View } from "../lib/tazuna";
import { Approval } from "./Approval";
import { Transcript } from "./Transcript";

/** A side chat beside the conversation (docs/DESKTOP.md 0.2): a fork of it on the same model, so it knows everything said
 * so far, in plan mode, so it changes no file; nothing in it goes back to the conversation. */
export function SideChat({ view, onSend, onStop, onAnswer, onClose, over }: {
  view: View | null; onSend: (text: string) => void; onStop: () => void; onAnswer: (allow: boolean, always: boolean) => void; onClose: () => void;
  /** narrow window: floats over the conversation instead of crushing the reading column */ over?: boolean;
}) {
  const [text, setText] = useState("");
  const busy = !!view && !["Ready", "Done"].includes(view.activity);
  // nothing goes to it until its core says plan mode (it set that with the fork; a failed fork is not sent to)
  const ready = view?.mode === "plan";
  const messages = view ? viewMessages(view) : [];
  const send = () => { const t = text.trim(); if (t && ready) { onSend(t); setText(""); } };
  useEffect(() => {
    const esc = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      if (document.querySelector("[role=dialog]:not(.tz-out), [role=alertdialog]:not(.tz-out), [role=menu], .tz-pop:not([data-side]):not(.tz-out)")) return;
      const inside = (e.target as HTMLElement)?.closest?.("[data-side]");
      if (busy && inside) { e.preventDefault(); e.stopPropagation(); onStop(); }
      else if (!busy && (inside || over)) { e.preventDefault(); e.stopPropagation(); onClose(); }
    };
    window.addEventListener("keydown", esc, true);
    return () => window.removeEventListener("keydown", esc, true);
  }, [busy, over, onClose, onStop]);
  return (
    <aside data-side aria-label="Side chat" className={over
      ? "tz-pop fixed bottom-9 right-4 top-[calc(48*var(--tz-pt)+8px)] z-30 flex w-[min(400px,calc(100vw-2rem))] flex-col overflow-hidden rounded-xl border border-line-strong bg-main"
      : "mr-2 mt-[calc(8*var(--tz-pt))] flex min-h-0 flex-col overflow-hidden rounded-xl bg-main shadow-sheet"}>
      {/* one row, the conversation's header's height: the three sheets' rules were at three heights (design review 11); a
          drag region, as that header is */}
      <div data-tauri-drag-region="deep" className="flex h-[calc(40*var(--tz-pt)+1px)] flex-none items-center gap-2 border-b border-line-soft pl-4 pr-3">
        <span className="flex min-w-0 flex-1 items-baseline gap-2"><span className="flex-none font-medium">Side chat</span>
          <span className="truncate text-[12px] text-faint" title="Knows this conversation. Nothing here goes back to it, and it changes no files.">knows this conversation, changes nothing</span></span>
        <button onClick={onClose} title="Close the side chat (Esc)" aria-label="Close the side chat" className="grid size-6 place-items-center rounded text-muted hover:bg-hover"><X size={15} strokeWidth={1.5} /></button>
      </div>
      {messages.length === 0 && !busy && <div className="px-4 pt-4 text-[12.5px] text-faint">{!view ? "Starting…" : ready ? "Ask about the conversation: what it decided and why, what is left, what a step did." : "Not in plan mode, so nothing is sent."}</div>}
      <Transcript messages={messages} busy={busy} activity={view?.asking ? undefined : view?.compacting ? "Compacting" : view?.activity} asking={!!view?.asking}
        since={view?.compacting ? view.compacting_since ?? undefined : undefined} out={busy ? replyOut(view) : 0} live={busy ? view?.live : null} jumps={false} />
      {view?.asking && <Approval asking={view.asking} onAnswer={onAnswer} keys={false} cwd={view.cwd} />}
      {/* the box's bottom on the main box's line (both 22 px over the sheet's edge; design review 10) */}
      <div className="px-3 pb-[22px]">
        <div className="flex items-end gap-2 rounded-xl border border-line-strong bg-card py-2 pl-3 pr-2 shadow-composer focus-within:border-accent">
          <textarea rows={2} autoFocus value={text} onChange={(e) => setText(e.target.value)} placeholder="Ask on the side…"
            onKeyDown={(e) => { if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) { e.preventDefault(); send(); } }}
            className="min-w-0 flex-1 resize-none bg-transparent text-ink outline-none placeholder:text-faint" />
          {/* Stop stays visible beside Send while typing during a busy reply */}
          {busy && <button onClick={onStop} title="Stop (Esc)" aria-label="Stop" className="grid size-[28px] flex-none place-items-center rounded-full bg-ink text-canvas"><Square size={11} strokeWidth={2} fill="currentColor" /></button>}
          {(!busy || text.trim()) && <button onClick={send} disabled={!text.trim() || !ready} title="Send (Enter)" aria-label="Send"
            className={`grid size-[28px] flex-none place-items-center rounded-full ${text.trim() && ready ? "bg-accent text-on-accent" : "border border-line bg-field text-faint"}`}><ArrowUp size={15} strokeWidth={1.75} /></button>}
        </div>
      </div>
    </aside>
  );
}
