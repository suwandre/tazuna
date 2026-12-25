import { Check, Copy } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { toast } from "../lib/toast";

/** `text` on the clipboard; false where it could not go. A webview without the clipboard API takes it the old way, through
 * a selected field. */
export async function toClipboard(text: string): Promise<boolean> {
  try { await navigator.clipboard.writeText(text); return true; }
  catch {
    const t = document.createElement("textarea"), back = document.activeElement as HTMLElement | null;
    t.value = text; t.style.position = "fixed"; t.style.opacity = "0"; (back?.closest("[role=dialog]") ?? document.body).appendChild(t); t.select(); // (a dialog takes back focus from outside it)
    try { return document.execCommand("copy"); } catch { return false; }
    finally { t.remove(); back?.focus({ preventScroll: true }); }
  }
}

// "Copied" for a screen reader: the button's own words change under its focus, which none reads out
let said: HTMLElement | undefined;
export function say(words: string) {
  if (!said?.isConnected) { said = document.body.appendChild(document.createElement("div")); said.className = "sr-only"; said.setAttribute("aria-live", "polite"); }
  said.textContent = "";
  setTimeout(() => { said!.textContent = words; }, 60);
}

/** What was copied last, for a second and a half from the last press (a second press within it cut its "Copied" short,
 * review 37), and the copying. One that could not go is said (`failed`, what to do instead): five of the eight copy
 * buttons did nothing. */
export function useCopy(failed: string) {
  const [done, setDone] = useState<string | null>(null), timer = useRef(0);
  useEffect(() => () => clearTimeout(timer.current), []);
  const copy = async (text: string) => {
    const ok = await toClipboard(text);
    clearTimeout(timer.current);
    setDone(ok ? text : null);
    if (!ok) { toast(failed, { kind: "error", key: "copy" }); return; }
    say("Copied");
    timer.current = window.setTimeout(() => setDone(null), 1500);
  };
  return [done, copy] as const;
}

/** A copy button's words: both hold their room, so the button keeps its width and nothing beside it moves. */
export const CopyWords = ({ done, size = 12, children = "Copy" }: { done: boolean; size?: number; children?: string }) => (
  <span className="grid justify-items-center *:[grid-area:1/1]">
    <span className={`inline-flex items-center gap-1 ${done ? "invisible" : ""}`}><Copy size={size} strokeWidth={1.5} />{children}</span>
    <span className={`inline-flex items-center gap-1 ${done ? "" : "invisible"}`}><CopyMark done size={size} />Copied</span>
  </span>
);
/** The mark alone, on a button with no words. */
export const CopyMark = ({ done, size = 12 }: { done: boolean; size?: number }) => (done ? <Check size={size} strokeWidth={1.75} className="text-ok" /> : <Copy size={size} strokeWidth={1.5} />);
