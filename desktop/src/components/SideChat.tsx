import { ArrowUp, Square, X } from "lucide-react";
import { useEffect, useLayoutEffect, useRef, useState, type MutableRefObject } from "react";
import { toast } from "../lib/toast";
import { messages as viewMessages, replyOut } from "../lib/fromView";
import type { View } from "../lib/tazuna";
import { Approval } from "./Approval";
import { quietButton } from "./Controls";
import { Transcript } from "./Transcript";

/** A side chat beside the conversation (docs/DESKTOP.md 0.2): a fork of it on the same model, so it knows everything said
 * so far, in plan mode, so it changes no file; nothing in it goes back to the conversation. */
export function SideChat({ view, onSend, onStop, onAnswer, onChoices, onClose, over, draft, closeRequest }: {
  draft: { text: string }; closeRequest: MutableRefObject<(() => void) | null>;
  view: View | null; onSend: (text: string) => Promise<unknown>; onStop: () => void; onAnswer: (allow: boolean, always: boolean) => void; onChoices: (answers: string[]) => void; onClose: () => void;
  /** narrow window: floats over the conversation instead of crushing the reading column */ over?: boolean;
}) {
  const [text, setText] = useState(draft.text);
  const [sending, setSending] = useState(false);
  const [confirmClose, setConfirmClose] = useState(false);
  const box = useRef<HTMLTextAreaElement>(null);
  const mirror = useRef<HTMLTextAreaElement>(null);
  const busy = !!view && !["Ready", "Done"].includes(view.activity);
  // nothing goes to it until its core says plan mode (it set that with the fork; a failed fork is not sent to)
  const ready = view?.mode === "plan";
  const messages = view ? viewMessages(view) : [];
  const hasHistory = messages.length > 0 || !!text.trim() || busy;
  const send = async () => {
    if (!text.trim() || !ready || sending) return;
    setSending(true); setConfirmClose(false);
    try { await onSend(text.trim()); draft.text = ""; setText(""); }
    catch { toast("Side message not sent. Your draft is still here.", { kind: "error" }); }
    finally { setSending(false); }
  };
  const requestClose = () => {
    if (hasHistory && !confirmClose) setConfirmClose(true);
    else onClose();
  };
  useLayoutEffect(() => {
    closeRequest.current = requestClose;
    return () => { closeRequest.current = null; };
  });
  // Measure height via off-flow mirror textarea so typing never collapses the live box or jiggles the transcript (review 25, P1).
  useLayoutEffect(() => {
    const el = box.current, m = mirror.current;
    if (!el || !m) return;
    m.style.width = `${el.clientWidth}px`;
    m.value = text;
    const h = `${Math.min(Math.max(m.scrollHeight, 40), 140)}px`;
    if (el.style.height !== h) el.style.height = h;
  }, [text]);
  useEffect(() => {
    if (!confirmClose) return;
    const t = setTimeout(() => setConfirmClose(false), 5000);
    return () => clearTimeout(t);
  }, [confirmClose]);
  useEffect(() => {
    const esc = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      if (document.querySelector("[role=dialog]:not(.tz-out), [role=alertdialog]:not(.tz-out), [role=menu], .tz-pop:not([data-side]):not(.tz-out)")) return;
      const inside = (e.target as HTMLElement)?.closest?.("[data-side]");
      if (busy && inside) { e.preventDefault(); e.stopPropagation(); onStop(); }
      else if (!busy && (inside || over)) {
        e.preventDefault(); e.stopPropagation();
        // protect side chat history from reflexive single-Esc destruction: ask once, second Esc closes
        if (hasHistory && !confirmClose) setConfirmClose(true);
        else onClose();
      }
    };
    window.addEventListener("keydown", esc, true);
    return () => window.removeEventListener("keydown", esc, true);
  }, [busy, over, hasHistory, confirmClose, onClose, onStop]);
  return (
    <aside data-side aria-label="Side chat" className={over
      ? "tz-pop fixed bottom-9 right-4 top-[calc(48*var(--tz-pt)+8px)] z-30 flex w-[min(400px,calc(100vw-2rem))] flex-col overflow-hidden rounded-xl border border-line-strong bg-main"
      : "tz-enter mr-2 mt-[calc(8*var(--tz-pt))] flex min-h-0 w-[372px] flex-none flex-col overflow-hidden rounded-xl bg-main shadow-sheet"}>
      {/* one row, the conversation's header's height: the three sheets' rules were at three heights (design review 11); a
          drag region, as that header is */}
      <div data-tauri-drag-region="deep" className="flex h-[calc(40*var(--tz-pt)+1px)] flex-none items-center gap-2 border-b border-line-soft pl-4 pr-3">
        <span className="flex min-w-0 flex-1 items-baseline gap-2"><span className="flex-none font-medium">Side chat</span>
          <span className="truncate text-[12px] text-faint" title="Knows this conversation. Nothing here goes back to it, and it changes no files.">knows this conversation, changes nothing</span></span>
        <button onClick={requestClose} title="Close the side chat (Esc)" aria-label="Close the side chat" className="grid size-6 place-items-center rounded text-muted hover:bg-hover"><X size={15} strokeWidth={1.5} /></button>
      </div>
      {confirmClose && (
        <div role="status" className="mx-3 mt-2 flex items-center gap-2 rounded-lg border border-warn/40 bg-warn/[0.08] px-3 py-2 text-[12px] text-ink-2">
          <span className="min-w-0 flex-1">{text.trim() ? "Discard this draft and close the side chat?" : "Close side chat? Its messages aren’t saved."}</span>
          <button onClick={() => { setConfirmClose(false); box.current?.focus(); }} className={quietButton}>Keep</button>
          <button onClick={onClose} className={`${quietButton} text-bad!`}>Close</button>
        </div>
      )}
      {messages.length === 0 && !busy && <div className="px-4 pt-4 text-[12.5px] text-faint">{!view ? "Starting…" : ready ? "Ask about the conversation: what it decided and why, what is left, what a step did." : "Not in plan mode, so nothing is sent."}</div>}
      <Transcript messages={messages} busy={busy} activity={view?.asking ? undefined : view?.compacting ? "Compacting" : view?.activity} asking={!!view?.asking}
        since={view?.compacting ? view.compacting_since ?? undefined : undefined} out={busy ? replyOut(view) : 0} live={busy ? view?.live : null} quietSince={busy ? view?.quiet_since : null} jumps={false} />
      {view?.asking && <Approval asking={view.asking} onAnswer={onAnswer} onChoices={onChoices} keys={false} cwd={view.cwd} />}
      {/* the box's bottom on the main box's line (both 22 px over the sheet's edge; design review 10) */}
      <div className="px-3 pb-[22px]">
        <div className="relative flex items-end gap-2 rounded-xl border border-line-strong bg-card py-2 pl-3 pr-2 shadow-composer focus-within:border-accent">
          <textarea ref={mirror} aria-hidden="true" tabIndex={-1} readOnly rows={2}
            className="pointer-events-none invisible absolute left-0 top-0 h-0 resize-none overflow-hidden" />
          <textarea ref={box} rows={2} autoFocus readOnly={sending} aria-label="Side message" value={text} onChange={(e) => { draft.text = e.target.value; setText(draft.text); if (confirmClose) setConfirmClose(false); }} placeholder="Ask on the side…"
            onKeyDown={(e) => { if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) { e.preventDefault(); send(); } }}
            className="min-w-0 flex-1 resize-none overflow-y-auto bg-transparent text-ink outline-none placeholder:text-faint" />
          {/* Stop stays visible beside Send while typing during a busy reply */}
          {busy && <button onClick={onStop} title="Stop (Esc)" aria-label="Stop" className="grid size-[28px] flex-none place-items-center rounded-full bg-ink text-canvas hover:bg-ink-2"><Square size={11} strokeWidth={2} fill="currentColor" /></button>}
          {(!busy || text.trim()) && <button onClick={send} disabled={sending || !text.trim() || !ready} title="Send (Enter)" aria-label="Send"
            className={`grid size-[28px] flex-none place-items-center rounded-full ${text.trim() && ready ? "bg-accent text-on-accent" : "border border-line bg-field text-faint"}`}><ArrowUp size={15} strokeWidth={1.75} /></button>}
        </div>
      </div>
    </aside>
  );
}
