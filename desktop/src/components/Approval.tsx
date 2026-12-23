import { ShieldQuestion } from "lucide-react";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { View } from "../lib/tazuna";
import { dismiss, toast } from "../lib/toast";
import { keysOf } from "../lib/types";
import { Sep } from "./Sep";
import { Given, PathLabel, writes } from "./Step";
import { stripCd } from "../lib/steps";

// how long before a key the one before it went down, window-wide and first (capture), so keys typed before the card came
// count too; the window coming back counts as a key (a key pressed as it comes back was meant for where it was)
let lastKey = 0, gap = Infinity;
addEventListener("keydown", (e) => { gap = e.timeStamp - lastKey; lastKey = e.timeStamp; }, true);
const back = () => { lastKey = performance.now(); };
addEventListener("focus", back);
document.addEventListener("visibilitychange", back);

const textFocused = () => {
  const t = document.activeElement;
  return t instanceof HTMLInputElement || t instanceof HTMLTextAreaElement || (t instanceof HTMLElement && t.isContentEditable);
};

/** Whether the card can be seen: something over it (Settings, a dialog, Review) covers its whole middle. */
function inSight(card: HTMLElement | null): boolean {
  if (!card) return false;
  const r = card.getBoundingClientRect(), y = r.top + r.height / 2;
  return [0.2, 0.5, 0.8].some((x) => card.contains(document.elementFromPoint(r.left + r.width * x, y)));
}

/** Whether a key answers the question: only after a pause of 800 ms, never one typed into a text field (the box too, empty:
 * "explain why" answered allow+always, deny and allow, and a first "y" of "you…" would have; design review 13), nor one
 * something else took: a menu, a dialog, the palette, an input method composing. Clicks, or Enter on a button, still do;
 * a key on the card's own buttons (reached with Shift+Tab: meant for it) needs no pause. */
function answers(e: KeyboardEvent, onCard: boolean): boolean {
  const t = e.target as HTMLElement | null;
  if (e.defaultPrevented || e.isComposing || e.keyCode === 229 || e.metaKey || e.ctrlKey || e.altKey) return false;
  if (t instanceof HTMLInputElement || t instanceof HTMLTextAreaElement || t?.isContentEditable) return false;
  // typing in the side chat answers nothing; nor a key in a dialog, a menu or a popover (a native one, the narrow window's
  // sidebar, too: Escape there shuts it)
  if (t?.closest?.("[role=dialog], [role=alertdialog], dialog[open], [role=menu], .tz-pop, [data-side]")) return false;
  return onCard || gap >= 800;
}

/** What is asked about, all of it: each line on its own (the core writes a line's end as ⏎), and where it is taller than its
 * box, how much there is. Cut at 400 characters and with no sign that it scrolled, a script's last lines were allowed unseen
 * (review 39). */
function Whole({ text }: { text: string }) {
  const box = useRef<HTMLPreElement>(null), [over, setOver] = useState(false), lines = text.split("⏎").length;
  useLayoutEffect(() => {
    const el = box.current;
    if (!el) return;
    el.scrollTop = 0;
    const read = () => setOver(el.scrollHeight > el.clientHeight + 2), seen = new ResizeObserver(read);
    read();
    seen.observe(el);
    return () => seen.disconnect();
  }, [text]);
  return (
    <div className="mb-2.5">
      <pre ref={box} {...(over ? { tabIndex: 0, role: "region", "aria-label": "What would run" } : {})}
        className="max-h-[min(14rem,28vh)] overflow-auto whitespace-pre-wrap break-all rounded-md bg-field px-2.5 py-2 font-mono text-[12px] text-ink select-text">{text.replaceAll("⏎", "⏎\n")}</pre>
      {over && <div className="mt-1 pl-0.5 text-[11.5px] text-warn">{lines > 1 ? `${lines} lines: scroll to read them all` : "It goes on: scroll to read all of it"}</div>}
    </div>
  );
}

// tazuna's permission question over the composer: allow once, always (this command or tool, for the session), or
// decline. y / a / n answer from the keyboard (see `answers`); nothing answers in the first 600 ms of each question, so a
// key meant for something else cannot approve a question that just appeared (the terminal's ANSWER_DELAY_MS).
export function Approval({ asking, onAnswer, onShow, keys = true, input, cwd }: { asking: NonNullable<View["asking"]>; onAnswer: (allow: boolean, always: boolean) => void;
  /** what lies over it goes away: offered where it cannot be seen */ onShow?: () => void;
  /** y / a / n answer it (the side chat's question and Review's take clicks only: keys there are the conversation's, and
   * the diff's) */ keys?: boolean;
  /** what the asked call was given (its step's input): an edit or a write shows what would change */
  input?: Record<string, unknown> | null;
  /** the conversation's folder: the file's path is shown from it */ cwd?: string }) {
  // auto asks before a destructive command alone (the core's `risky` and `risky_why`; an older core's note says so):
  // why, under the title, as the terminal says it; Allow then no filled button, as plain as Decline, so a reflex click
  // does not take it, and never "always" (design review 13). Risky with no reason said: its note, as before
  const why = asking.risky_why ?? asking.note.match(/auto asks: (.+?)(?: · always = .*)?$/)?.[1];
  const risky = asking.risky ?? !!why;
  const always = !asking.once && !risky;
  const card = useRef<HTMLDivElement>(null);
  // each question its own: the same command asked again after an answer waits its 600 ms again. Ready only once that
  // question's own timer ran, set before paint, so no frame shows the buttons enabled
  const [answered, setAnswered] = useState(0);
  const key = `${asking.tool}\n${asking.what}\n${answered}`;
  const [readyFor, setReadyFor] = useState<string | null>(null);
  useLayoutEffect(() => { const t = setTimeout(() => setReadyFor(key), 600); return () => clearTimeout(t); }, [key]);
  const ready = readyFor === key;
  // y / a / n never answer while a text field has the focus (`answers`): say how the keys are reached instead of
  // advertising letters that would type into the field. Focusin/out capture: focus does not bubble.
  const [inText, setInText] = useState(textFocused);
  useEffect(() => {
    const read = () => setInText(textFocused());
    document.addEventListener("focusin", read, true);
    document.addEventListener("focusout", read, true);
    window.addEventListener("focus", read);
    window.addEventListener("blur", read);
    read();
    return () => {
      document.removeEventListener("focusin", read, true);
      document.removeEventListener("focusout", read, true);
      window.removeEventListener("focus", read);
      window.removeEventListener("blur", read);
    };
  }, []);
  const keyLetters = keys && !inText;
  // answered from the card's buttons (or with nothing focused): the focus goes to the box, not to the page, where the
  // next words typed answered the next question ("yes but use npm ci" allowed it). The box's own textarea: a hidden
  // mirror comes first
  const answer = (allow: boolean, all: boolean) => {
    const at = document.activeElement;
    setAnswered((n) => n + 1);
    onAnswer(allow, all);
    if (keys && (!at || at === document.body || card.current?.contains(at))) document.querySelector<HTMLTextAreaElement>("[data-composer] textarea:not([aria-hidden])")?.focus();
  };
  // asked while something lies over the card (Settings, the palette, a dialog): said over that, once for each question. The
  // reply waited there with nothing to see (the window has the focus, so no notification came either)
  useEffect(() => {
    if (!keys) return;
    let said: number | null = null, told = false;
    const look = setInterval(() => {
      const seen = inSight(card.current);
      if (!seen && !told) { told = true; said = toast("tazuna is waiting for your answer", { key: "asking", sticky: true, action: onShow && { label: "Show", run: onShow } }); }
      else if (seen && said != null) { dismiss(said); said = null; }
    }, 700);
    return () => { clearInterval(look); if (said != null) dismiss(said); };
  }, [key, keys]);
  useEffect(() => {
    if (!ready || !keys) return;
    const press = (e: KeyboardEvent) => {
      // (a question nobody can see is never answered: "y" typed over Review allowed a push behind it)
      if (!answers(e, !!card.current?.contains(e.target as Node)) || !inSight(card.current)) return;
      const k = e.key.toLowerCase();
      const pick = k === "y" ? [true, false] : k === "a" && always ? [true, true] : k === "n" || k === "escape" ? [false, false] : null;
      if (pick) { e.preventDefault(); answer(pick[0], pick[1]); }
    };
    window.addEventListener("keydown", press);
    return () => window.removeEventListener("keydown", press);
  }, [ready, asking, onAnswer, keys]);
  // the core sends the tool, what it would do and the note apart (each made safe): shown whole, nothing cut (an edit's path
  // from the project's folder, wrapped where it is long: PathLabel's `wrap`)
  const tool = asking.tool.replace(/^mcp__lean__/, "");
  const what = asking.what;
  const btn = "rounded-md px-2.5 py-1 text-[12px] font-medium disabled:opacity-60";
  // a command without its `cd <project> &&` (review 16: half of it at 80 columns was the folder it already runs in); a cd
  // into a folder inside the project is said under it, one elsewhere stays in the command
  const cd = /^bash$/i.test(tool) ? stripCd(what, cwd) : null, shown = cd ? cd.cmd : what, dirSaid = cd?.dir || null;
  return (
    <div ref={card} data-asking={keys || undefined} className="tz-enter mx-auto mb-2 w-full max-w-[756px] px-7">
      {/* the one thing waiting on you: the warn colour on its edge, its words in ink (it read as one more card) */}
      <div className="rounded-lg border border-[color-mix(in_srgb,var(--warn)_55%,var(--line-strong))] bg-card px-3.5 py-3 shadow-[var(--shadow-composer)]">
        <div className="mb-1.5 flex items-center gap-2 text-[12.5px] font-medium text-ink">
          <ShieldQuestion size={15} strokeWidth={1.5} className="text-warn" />
          {/^bash$/i.test(tool) ? "Allow a shell command?" : writes(asking.tool) ? "Allow this edit?" : `Allow ${tool}?`}
          {asking.queued > 0 && <span className="flex items-center text-faint"><Sep />{asking.queued} more waiting</span>}
          {asking.reviewing && <span role="status" className="flex items-center text-muted"><Sep />the reviewer is checking it; you can answer first</span>}
        </div>
        {/* one of several agents at work: whose command this is */}
        {asking.by && <div className="-mt-0.5 mb-1.5 pl-[23px] text-[12px] text-muted">Asked by {asking.by}</div>}
        {why && <div className="-mt-0.5 mb-1.5 pl-[23px] text-[12px] text-warn">{why}</div>}
        {/* an edit or a write: the file, then what would change in it, as the step shows it (it showed the file's name
            alone, design review 12); its own scroll, so the buttons stay in sight */}
        {input && writes(asking.tool) ? <div className="mb-2.5"><PathLabel path={what} cwd={cwd} wrap className="text-[12px] select-text" />
          <Given name={asking.tool} input={input} cap="max-h-[min(14rem,28vh)]" cwd={cwd} /></div>
          : <Whole text={shown} />}
        {dirSaid && <div className="-mt-1.5 mb-2.5 text-[11.5px] text-faint">in {dirSaid}</div>}
        <div className="flex flex-wrap items-center gap-1.5">
          <button disabled={!ready} onClick={() => answer(true, false)} className={`${btn} border ${risky ? "border-line text-ink" : "border-transparent bg-accent text-on-accent"}`}>Allow{keyLetters && <> <kbd className={`ml-1 font-mono ${risky ? "text-faint" : "opacity-70"}`}>y</kbd></>}</button>
          {always && (
            <button disabled={!ready} onClick={() => answer(true, true)} className={`${btn} border border-line text-ink`}
              title={`${asking.note ? `${asking.note}, ` : ""}for the rest of the session`}>
              Allow for session{keyLetters && <> <kbd className="ml-1 font-mono text-faint">a</kbd></>}
            </button>
          )}
          <button disabled={!ready} onClick={() => answer(false, false)} className={`${btn} border border-line ${risky ? "text-ink" : "text-muted"}`}>Decline{keyLetters && <> <kbd className="ml-1 font-mono text-faint">n</kbd></>}</button>
          {keys && inText && <span className="ml-1 text-[11.5px] text-faint">{keysOf("⇧Tab")}, then {always ? "y, a or n" : "y or n"}</span>}
          {(asking.once || risky) && !why && <span className="ml-1 text-[11.5px] text-faint">{asking.note}</span>}
        </div>
      </div>
    </div>
  );
}
