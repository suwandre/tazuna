import { useEffect, useRef, useState } from "react";
import { chordOf, chordSaid } from "../lib/keys";
import { onMac } from "../lib/types";
import { plainButton } from "./Controls";

/** The quick-chat shortcut, pressed to record it (it was typed as text, "Alt+Space", and saved by a button; review 55). While
 * it listens the one in use is off, so the same keys can be pressed again; Esc keeps that one, a click elsewhere too. */
export function ShortcutKeys({ keys, onSet, onListen }: { keys: string; onSet: (chord: string) => void;
  /** listening (`why`: what was pressed won't do), or not any more: with nothing new, the one in use is wanted back */
  onListen: (on: boolean, why?: string) => void }) {
  const [held, setHeld] = useState<string | null>(null), listening = held != null;
  const now = useRef({ onSet, onListen });
  now.current = { onSet, onListen };
  const stop = (chord?: string) => { setHeld(null); if (chord == null) now.current.onListen(false); else now.current.onSet(chord); };
  useEffect(() => {
    if (!listening) return;
    const own = (e: KeyboardEvent) => { e.preventDefault(); e.stopImmediatePropagation(); };
    const down = (e: KeyboardEvent) => {
      own(e);
      if (e.repeat) return;
      if (e.key === "Escape" && !e.metaKey && !e.ctrlKey && !e.altKey) { stop(); return; }
      const c = chordOf(e, onMac);
      if (c.whole && !c.why) stop(c.chord); else { setHeld(c.whole ? "" : c.chord); if (c.why) now.current.onListen(true, c.why); }
    };
    const up = (e: KeyboardEvent) => { own(e); setHeld(chordOf({ ...pick(e), key: "Shift" }, onMac).chord); };
    const away = () => stop();
    window.addEventListener("keydown", down, true); window.addEventListener("keyup", up, true); window.addEventListener("blur", away); window.addEventListener("mousedown", away, true);
    return () => { window.removeEventListener("keydown", down, true); window.removeEventListener("keyup", up, true); window.removeEventListener("blur", away); window.removeEventListener("mousedown", away, true); };
  }, [listening]);
  // (closed while it listens: the one in use is wanted back)
  const heard = useRef(false);
  heard.current = listening;
  useEffect(() => () => { if (heard.current) now.current.onListen(false); }, []);
  const said = keys ? chordSaid(keys, onMac) : "";
  return <>
    {!listening && keys && <button type="button" className={plainButton} onClick={() => onSet("")}>Turn off</button>}
    <button type="button" data-listens={listening || undefined} aria-label={listening ? "Press the keys" : said ? `Shortcut: ${said}. Press to record another` : "Record a shortcut"}
      onClick={() => { if (listening) return; setHeld(""); onListen(true); }}
      className={`min-w-[132px] flex-none rounded-md border px-3 py-1 text-center text-[13px] ${listening ? "border-accent bg-card text-muted" : "border-line-strong bg-card text-ink hover:bg-hover"}`}>
      {listening ? (held ? <span className="text-ink">{chordSaid(held, onMac)}{onMac ? "" : "+"}…</span> : "Press the keys") : said || <span className="text-muted">Record</span>}
    </button>
  </>;
}
const pick = (e: KeyboardEvent) => ({ code: e.code, metaKey: e.metaKey, ctrlKey: e.ctrlKey, shiftKey: e.shiftKey, altKey: e.altKey });
