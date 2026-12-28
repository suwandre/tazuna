import { useEffect, useState, type ReactNode } from "react";
import { safeMode } from "../lib/plugins";
import { Guard, slots, useSlots } from "../lib/slots";
import { toast } from "../lib/toast";
import { accentButton, quietButton } from "./Controls";
import { Mark } from "./Mark";

/** What can be shut shuts by itself: a word of it, and the window goes on. */
function Shut({ name, onClose }: { name: string; onClose: () => void }) {
  useEffect(() => { toast(`${name} stopped working and was closed. Your conversation is as it was.`, { kind: "error", key: `part ${name}` }); onClose(); }, []);
  return null;
}

/** A part of the window. One that threw took all of it along, and a black window with nothing to press was left (review 55).
 * It stops alone now: what can be shut (`onClose`) shuts, what always stands there says so in its place, with a way back. */
export function Part({ name, note, onClose, children }: { name: string; note?: string; onClose?: () => void; children: ReactNode }) {
  return (
    <Guard id={`window: ${name}`} source="tazuna" fallback={(again) => onClose ? <Shut name={name} onClose={onClose} /> : (
      <div role="alert" className="grid min-h-0 min-w-0 flex-1 place-content-center justify-items-center px-5 py-8 text-center text-[13px] text-muted">
        <p className="font-prose text-[17px] leading-snug text-ink">{name} stopped working</p>
        {note && <p className="mt-1">{note}</p>}
        <button tabIndex={0} onClick={again} className={`mt-3 ${quietButton}`}>Try again</button>
      </div>)}>{children}</Guard>
  );
}

/** In the window's place when all of it throws (main.tsx): what is safe, and the way back. Without plugins too, where some run. */
export function WindowStopped() {
  useSlots(); // (what went wrong is kept only after this first stands there)
  const [plugins] = useState(() => !safeMode() && Object.values(slots.map()).some((s) => s.some((e) => e.source.startsWith("plugin:")))), why = slots.errors().at(-1)?.message;
  return (
    <div role="alert" data-tauri-drag-region="deep" className="grid h-screen place-content-center justify-items-center bg-main px-8 text-center">
      <Mark size={40} />
      <p className="mt-6 font-prose text-[27px] leading-tight text-ink">The window stopped working</p>
      <p className="mt-2 max-w-[52ch] text-[13.5px] text-muted [text-wrap:balance]">Your conversations are saved. Load the window again to go on. A reply or a command that still runs ends with it.</p>
      <div className="mt-5 flex gap-2">
        <button tabIndex={0} autoFocus onClick={() => location.reload()} className={accentButton}>Load it again</button>
        {plugins && <button tabIndex={0} onClick={() => { localStorage.setItem("tazuna.safe", "1"); location.reload(); }} title="Settings turns them on again" className={quietButton}>Without plugins</button>}
      </div>
      {why && <p className="mt-8 max-w-[70ch] font-mono text-[11.5px] text-faint [overflow-wrap:anywhere]">{why}</p>}
    </div>
  );
}
