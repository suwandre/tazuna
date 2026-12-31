import { LoaderCircle, Pause, SquareTerminal } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { useDialog } from "../lib/dialog";
import { goesOnAt } from "../lib/health";
import { accentButton, dialogShell, quietButton } from "./Controls";
import { dur } from "./Receipt";

/** What goes on in the window and would end with it: a reply (`since`: when it began, or when a paused one goes on; `behind`: how many of your messages wait
 * for its end), one that waits for your answer, a commit's or a push's step (`ends`: what is over with it), a command in a
 * terminal (`place`: its folder). */
export type Going = { key: string; name: string; state: "working" | "asking" | "paused" | "step" | "command"; since?: number; behind?: number; ends?: string; place?: string };

const SHOWN = 5;
const waits = (n = 0) => (n ? `, ${n} message${n === 1 ? "" : "s"} behind it` : "");
const said = (g: Going, now: number) => (g.state === "command" || g.state === "step" ? g.place : g.state === "asking" ? `waits for your answer${waits(g.behind)}` : g.state === "paused" ? `paused, goes on ${goesOnAt(g.since ?? now)}${waits(g.behind)}` : `working${g.since ? ` ${dur(Math.max(1, (now - g.since) / 1000))}` : ""}${waits(g.behind)}`);

/** The question before the window closes while something runs in it (review 55: the red button, ⌘W and ⌘Q ended every reply
 * and terminal without a word). It says what would stop, names each, and offers to wait for the replies. What had ended by
 * the time you choose is gone from the list; Esc, a click outside and Enter keep the window. `restart`: the same before one
 * of an update, which waits for the rest by itself, so only commands in terminals are in it. */
export function Leave({ going, restart, onStay, onLater, onNow }: { going: Going[]; restart?: boolean; onStay: () => void; onLater?: () => void; onNow: () => void }) {
  const dialog = useDialog(), stay = useRef(onStay);
  stay.current = onStay;
  const [now, setNow] = useState(Date.now);
  useEffect(() => { const t = setInterval(() => setNow(Date.now()), 1000); return () => clearInterval(t); }, []);
  useEffect(() => {
    // before a panel's own Escape under it, as the snackbars' dialog does
    const esc = (e: KeyboardEvent) => { if (e.key === "Escape") { e.stopPropagation(); e.preventDefault(); stay.current(); } };
    window.addEventListener("keydown", esc, true);
    return () => window.removeEventListener("keydown", esc, true);
  }, []);
  const replies = going.filter((g) => g.state === "working" || g.state === "asking" || g.state === "paused"), ends = going.filter((g) => g.state !== "command"), more = going.length - SHOWN, n = going.length;
  return (
    <div onMouseDown={onStay} className="tz-fade fixed inset-0 z-50 grid place-items-center bg-scrim p-10">
      <div ref={dialog} role="alertdialog" aria-modal="true" aria-labelledby="tz-leave" aria-describedby="tz-leave-why" tabIndex={-1} onMouseDown={(e) => e.stopPropagation()} className={`${dialogShell(420)} p-5`}>
        <h2 id="tz-leave" className="text-[15px] font-semibold text-ink">{restart ? "Restart tazuna?" : "Close tazuna?"}</h2>
        <p id="tz-leave-why" className="mt-1 text-[12.5px] leading-relaxed text-muted">
          {!n ? "Everything is done now." : `${n === 1 ? "This is still running and stops" : "These are still running and stop"} with ${restart ? "the restart" : "the window"}.${replies.length ? ` ${replies.length === 1 ? "The conversation keeps" : "Conversations keep"} everything up to there.` : ""}`}</p>
        {n > 0 && <ul className="mt-3.5 min-h-0 divide-y divide-line-soft overflow-y-auto rounded-lg border border-line bg-card">
          {going.slice(0, SHOWN).map((g) => (
            <li key={g.key} className="flex items-center gap-2.5 px-3 py-2 text-[13px]">
              <span className="grid w-3.5 flex-none place-items-center" aria-hidden="true">{g.state === "working" || g.state === "step" ? <LoaderCircle size={13} strokeWidth={2} className="animate-spin text-live" />
                : g.state === "paused" ? <Pause size={12} strokeWidth={2} className="text-warn" />
                : g.state === "asking" ? <span className="size-[7px] rounded-full bg-warn" /> : <SquareTerminal size={13} strokeWidth={1.5} className="text-faint" />}</span>
              <span className={`min-w-0 flex-1 truncate text-ink ${g.state === "command" ? "font-mono text-[12px]" : ""}`} title={g.name}>{g.name}</span>
              <span className="flex-none text-[12px] tabular-nums text-faint">{said(g, now)}</span>
            </li>
          ))}
          {more > 0 && <li className="px-3 py-2 pl-[38px] text-[12.5px] text-muted">and {more} more</li>}
        </ul>}
        <div className="mt-5 flex items-center justify-end gap-2">
          <button onClick={onNow} className={`${quietButton} mr-auto ${n ? "text-bad!" : ""}`}>{restart ? (n ? "Restart now" : "Restart") : n ? "Close now" : "Close"}</button>
          {/* (one that waits for your answer alone is not done by itself; a command, a server say, may never be) */}
          {onLater && ends.some((g) => g.state !== "asking") && <button onClick={onLater} className={quietButton}>Close when {ends.length === 1 ? "it is" : "they are"} done</button>}
          <button autoFocus onClick={onStay} className={accentButton}>{restart ? "Not now" : "Keep it open"}</button>
        </div>
      </div>
    </div>
  );
}
