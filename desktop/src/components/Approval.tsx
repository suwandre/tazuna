import { Globe, Images, KeyRound, ListChecks, MessageCircleQuestion, Mic, Music, ShieldQuestion } from "lucide-react";
import { isMake } from "../lib/making";
import { useEffect, useLayoutEffect, useRef, useState, type RefObject } from "react";
import { useQuestions } from "../lib/asking";
import { BROWSE, usePageShown } from "../lib/browser";
import { pageAsks } from "../lib/onpage";
import { Markdown } from "../lib/markdown";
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

/** Asked while something lies over the card (Settings, the palette, a dialog): said over that, once for each question. The
 * reply waited there with nothing to see (the window has the focus, so no notification came either). */
function useSaid(card: RefObject<HTMLDivElement | null>, key: string, keys: boolean, onShow?: () => void) {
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
}

/** Whether question `key` was there for 600 ms, before which nothing answers it. Ready only once its own timer ran, set
 * before paint, so no frame shows the buttons enabled. */
function useReady(key: string) {
  const [readyFor, setReadyFor] = useState<string | null>(null);
  useLayoutEffect(() => { const t = setTimeout(() => setReadyFor(key), 600); return () => clearTimeout(t); }, [key]);
  return readyFor === key;
}

/** Whether a text field has the focus: no key answers then (`answers`), and the card says how they are reached instead of
 * advertising letters that would type into the field. Focusin/out capture: focus does not bubble. */
function useInText() {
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
  return inText;
}

/** Answered from the card's buttons (or with nothing focused): the focus goes to the box, not to the page, where the next
 * words typed answered the next question ("yes but use npm ci" allowed it). The box's own textarea: a hidden mirror comes
 * first. */
function toBox(card: HTMLElement | null) {
  const at = document.activeElement;
  if (!at || at === document.body || card?.contains(at)) document.querySelector<HTMLTextAreaElement>("[data-composer] textarea:not([aria-hidden])")?.focus();
}

const cardShell = "rounded-lg border border-[color-mix(in_srgb,var(--warn)_55%,var(--line-strong))] bg-card px-3.5 py-3 shadow-[var(--shadow-composer)]";
const cardButton = "rounded-md px-2.5 py-1 text-[12px] font-medium disabled:opacity-60";

type AskProps = { asking: NonNullable<View["asking"]>; onAnswer: (allow: boolean, always: boolean) => void;
  /** Claude's own questions: an answer for each */ onChoices: (answers: string[]) => void;
  /** what lies over it goes away: offered where it cannot be seen */ onShow?: () => void;
  /** y / a / n answer it (the side chat's question and Review's take clicks only: keys there are the conversation's, and
   * the diff's) */ keys?: boolean;
  /** what the asked call was given (its step's input): an edit or a write shows what would change */
  input?: Record<string, unknown> | null;
  /** the conversation's folder: the file's path is shown from it */ cwd?: string; /** the conversation: whether its page is in sight */ tid?: string;
  /** the other computer it would run on */ on?: string };

export const Approval = (p: AskProps) => (p.asking.questions?.length ? <Questions {...p} key={JSON.stringify(p.asking.questions)} /> : <YesNo {...p} />);

/** Claude's questions with their choices, one after another (until 0.15 their JSON, and an Allow that answered nothing). A
 * number picks, Enter goes on; one's own words instead of a choice. */
function Questions({ asking, onAnswer, onChoices, onShow, keys = true }: AskProps) {
  const qs = asking.questions!, card = useRef<HTMLDivElement>(null);
  const s = useQuestions(qs, (answers) => { onChoices(answers); if (keys) toBox(card.current); }), { q } = s, key = `${JSON.stringify(q)}${s.at}`, ready = useReady(key), numbers = !useInText() && keys;
  // the last key this card took: the next one is meant for it too, without a pause before it
  const took = useRef(-Infinity);
  useSaid(card, key, keys, onShow);
  useEffect(() => {
    if (!ready || !keys) return;
    const press = (e: KeyboardEvent) => {
      if (!answers(e, !!card.current?.contains(e.target as Node) || e.timeStamp - took.current < 5000) || !inSight(card.current)) return;
      const o = /^[1-9]$/.test(e.key) && !s.writing ? q.options[+e.key - 1] : null;
      if (!o && !(e.key === "Enter" && !(e.target instanceof HTMLButtonElement) && s.can)) return;
      e.preventDefault();
      took.current = e.timeStamp;
      if (o) s.pick(o.label); else s.go();
    };
    window.addEventListener("keydown", press);
    return () => window.removeEventListener("keydown", press);
  });
  return (
    <div ref={card} data-asking={keys || undefined} className="tz-enter mx-auto mb-2 w-full max-w-[756px] px-7">
      <div className={cardShell} role="group" aria-label={q.question}>
        <div key={s.at} className={s.at ? "tz-fade" : undefined}>
          <div className="mb-2 flex items-baseline gap-2 text-[13px] font-medium text-ink">
            <MessageCircleQuestion size={15} strokeWidth={1.5} className="flex-none translate-y-[2.5px] text-warn" /><span className="min-w-0 flex-1 select-text">{q.question}</span>
            {qs.length > 1 && <span className="flex-none text-[12px] font-normal text-faint">{s.at + 1} of {qs.length}</span>}
          </div>
          {asking.by && <div className="-mt-1 mb-2 pl-[23px] text-[12px] text-muted">Asked by {asking.by}</div>}
          {s.writing ? <textarea autoFocus rows={3} aria-label="Your own answer" placeholder="Your own answer" value={s.own} onChange={(e) => s.write(e.target.value)}
              onKeyDown={(e) => { if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) { e.preventDefault(); if (ready) s.go(); } }}
              className="mb-2.5 block w-full resize-none rounded-md border border-line-strong bg-field px-2.5 py-2 text-[13px] leading-relaxed text-ink outline-none focus:border-accent" />
            : <div role={q.multi ? "group" : "radiogroup"} aria-label={q.question} className="mb-2.5 max-h-[min(20rem,40vh)] overflow-auto rounded-md border border-line-soft">{q.options.map((o, i) => {
              const on = s.has(o.label);
              return <button key={o.label} role={q.multi ? "checkbox" : "radio"} aria-checked={on} onClick={() => ready && s.pick(o.label)}
                className={`flex w-full items-baseline gap-2.5 border-t border-line-soft px-2.5 py-[7px] text-left first:border-t-0 ${on ? "bg-accent-soft" : "hover:bg-hover"}`}>
                <span aria-hidden="true" className={`size-3.5 flex-none translate-y-[2.5px] ${q.multi ? "rounded-[4px]" : "rounded-full"} ${on ? `bg-accent ${q.multi ? "" : "shadow-[inset_0_0_0_3px_var(--accent),inset_0_0_0_9px_var(--on-accent)]"}` : "shadow-[inset_0_0_0_1.5px_var(--control)]"}`}>
                  {on && q.multi && <svg viewBox="0 0 14 14" fill="none" stroke="var(--on-accent)" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round"><path d="M3.8 7.3l2.2 2.2 4.3-4.7" /></svg>}</span>
                <span className="min-w-0 flex-1 text-[13px] text-ink">{o.label}{o.description && <span className="block text-[12px] leading-relaxed text-muted">{o.description}</span>}</span>
                {numbers && <kbd className="flex-none font-mono text-[11.5px] text-faint">{i + 1}</kbd>}
              </button>;
            })}</div>}
        </div>
        <div className="flex flex-wrap items-center gap-1.5">
          <button disabled={!ready || !s.can} onClick={s.go} className={`${cardButton} border border-transparent bg-accent text-on-accent`}>{s.last ? "Answer" : "Next"}</button>
          {s.at > 0 && <button onClick={s.back} className={`${cardButton} border border-line text-ink`}>Back</button>}
          <button onClick={s.turn} className={`${cardButton} border border-line text-ink`}>{s.writing ? "Show the choices" : "Something else"}</button>
          <button disabled={!ready} onClick={() => { onAnswer(false, false); if (keys) toBox(card.current); }} className={`${cardButton} border border-line text-muted`}>Skip</button>
          {keys && !numbers && !s.writing && <span className="ml-1 text-[11.5px] text-faint">{keysOf("⇧Tab")} to answer by key</span>}
          {q.multi && !s.writing && <span className="ml-1 text-[11.5px] text-faint">More than one can be right</span>}
        </div>
      </div>
    </div>
  );
}

// tazuna's permission question over the composer: allow once, always (this command or tool, for the session), or
// decline. y / a / n answer from the keyboard (see `answers`); nothing answers in the first 600 ms of each question, so a
// key meant for something else cannot approve a question that just appeared (the terminal's ANSWER_DELAY_MS).
function YesNo({ asking, onAnswer, onShow, keys = true, input, cwd, tid, on }: AskProps) {
  // a destructive command, in whatever mode it is asked (the core's `risky` and `risky_why`; an older core's note says so):
  // why, under the title, as the terminal says it; Allow then no filled button, as plain as Decline, so a reflex click
  // does not take it, and never "always" (design review 13). Risky with no reason said: its note, as before
  const why = asking.risky_why ?? asking.note.match(/auto asks: (.+?)(?: · always = .*)?$/)?.[1];
  const risky = asking.risky ?? !!why;
  const always = !asking.once && !risky && asking.plan == null && (!asking.page || !!pageAsks(asking.page, asking.what).always);
  const card = useRef<HTMLDivElement>(null);
  // each question its own: the same command asked again after an answer waits its 600 ms again
  const [answered, setAnswered] = useState(0);
  const key = `${asking.tool}\n${asking.what}\n${answered}`;
  const ready = useReady(key);
  const inText = useInText();
  const keyLetters = keys && !inText;
  const answer = (allow: boolean, all: boolean) => {
    setAnswered((n) => n + 1);
    onAnswer(allow, all);
    if (keys) toBox(card.current);
  };
  useSaid(card, key, keys, onShow);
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
  const tool = asking.tool.replace(/^mcp__(lean|tazuna_history|tazuna_window)__/, "");
  const what = asking.what;
  const MakeIcon = asking.notice?.job === "voice" || asking.notice?.job === "write" ? Mic : asking.notice?.job === "music" ? Music : Images, btn = cardButton, plan = asking.plan, notice = asking.notice, page = asking.page, inSightThere = usePageShown(tid), about = page && pageAsks(page, what, inSightThere);
  // a command without its `cd <project> &&` (review 16: half of it at 80 columns was the folder it already runs in); a cd
  // into a folder inside the project is said under it, one elsewhere stays in the command
  const cd = /^bash$/i.test(tool) ? stripCd(what, cwd) : null, shown = cd ? cd.cmd : what, dirSaid = cd?.dir || null;
  return (
    <div ref={card} data-asking={keys || undefined} className="tz-enter mx-auto mb-2 w-full max-w-[756px] px-7">
      {/* the one thing waiting on you: the warn colour on its edge, its words in ink (it read as one more card) */}
      <div className={cardShell}>
        <div className="mb-1.5 flex items-center gap-2 text-[12.5px] font-medium text-ink">
          {plan != null ? <ListChecks size={15} strokeWidth={1.5} className="text-warn" /> : page?.kind === "login" ? <KeyRound size={15} strokeWidth={1.5} className="text-warn" /> : notice && isMake(asking.tool) ? <MakeIcon size={15} strokeWidth={1.5} className="text-warn" /> : page || notice ? <Globe size={15} strokeWidth={1.5} className="text-warn" /> : <ShieldQuestion size={15} strokeWidth={1.5} className="text-warn" />}
          {plan != null ? "Go ahead with this plan?" : notice ? `${notice.title}${on ? ` on ${on}` : ""}` : about ? <span className="min-w-0 [overflow-wrap:anywhere]">{about.title}</span> : `${/^bash$/i.test(tool) ? "Allow a shell command" : writes(asking.tool) ? "Allow this edit" : `Allow ${tool}`}${on ? ` on ${on}` : ""}?`}
          {asking.queued > 0 && <span className="flex items-center text-faint"><Sep />{asking.queued} more waiting</span>}
          {asking.reviewing && <span role="status" className="flex items-center text-muted"><Sep />the reviewer is checking it; you can answer first</span>}
        </div>
        {/* one of several agents at work: whose command this is */}
        {asking.by && <div className="-mt-0.5 mb-1.5 pl-[23px] text-[12px] text-muted">Asked by {asking.by}</div>}
        {why && <div className="-mt-0.5 mb-1.5 pl-[23px] text-[12px] text-warn">{why}</div>}
        {notice && <p className="-mt-0.5 mb-2 pl-[23px] text-[12.5px] leading-relaxed text-muted">{notice.text}</p>}
        {/* an edit or a write: the file, then what would change in it, as the step shows it (it showed the file's name
            alone, design review 12); its own scroll, so the buttons stay in sight */}
        {plan != null ? <div tabIndex={0} role="region" aria-label="The plan" className="prose-answer mb-2.5 max-h-[min(26rem,45vh)] overflow-auto rounded-md border border-line-soft bg-main px-3.5 py-2.5 select-text"><Markdown text={plan} /></div>
          // a page: what working there means, or the very place on it that would be pressed, as it looks now
          : page ? <>{about!.sites && <p className="-mt-0.5 mb-1 max-h-[min(8rem,20vh)] overflow-auto pl-[23px] text-[12.5px] leading-relaxed text-ink select-text [overflow-wrap:anywhere]">{about!.sites}</p>}{about!.note && <p className="-mt-0.5 mb-2.5 pl-[23px] text-[12.5px] leading-relaxed text-muted">{about!.note}</p>}
            {page.shot && !inSightThere && <img src={page.shot} alt={`The place on ${page.host} that would be pressed`} className="mb-2.5 ml-[23px] max-h-[min(12rem,26vh)] max-w-[calc(100%-23px)] rounded-md border border-line" />}</>
          : input && writes(asking.tool) ? <div className="mb-2.5"><PathLabel path={what} cwd={cwd} wrap className="text-[12px] select-text" />
          <Given name={asking.tool} input={input} cap="max-h-[min(14rem,28vh)]" cwd={cwd} /></div>
          : <Whole text={shown} />}
        {dirSaid && <div className="-mt-1.5 mb-2.5 text-[11.5px] text-faint">in {dirSaid}</div>}
        <div className="flex flex-wrap items-center gap-1.5">
          <button disabled={!ready} onClick={() => answer(true, false)} className={`${btn} border ${risky ? "border-line text-ink" : "border-transparent bg-accent text-on-accent"}`}>{plan != null ? "Go ahead" : notice?.yes ?? about?.yes ?? "Allow"}{keyLetters && <> <kbd className={`ml-1 font-mono ${risky ? "text-faint" : "opacity-70"}`}>y</kbd></>}</button>
          {always && (
            <button disabled={!ready} onClick={() => answer(true, true)} className={`${btn} border border-line text-ink`}
              title={about ? about.alwaysNote : `${asking.note ? `${asking.note}, ` : ""}for the rest of the session`}>
              {about?.always ?? "Allow for session"}{keyLetters && <> <kbd className="ml-1 font-mono text-faint">a</kbd></>}
            </button>
          )}
          <button disabled={!ready} onClick={() => answer(false, false)} className={`${btn} border border-line ${risky ? "text-ink" : "text-muted"}`}>{plan != null ? "Keep planning" : notice?.no ?? about?.no ?? "Decline"}{keyLetters && <> <kbd className="ml-1 font-mono text-faint">n</kbd></>}</button>
          {page && (page.kind === "press" || page.kind === "login") && !inSightThere && <button onClick={() => window.dispatchEvent(new Event(BROWSE))} className={`${btn} border border-line text-ink`}>Show the page</button>}
          {keys && inText && <span className="ml-1 text-[11.5px] text-faint">{keysOf("⇧Tab")} to answer by key</span>}
          {(asking.once || risky) && !why && !notice && <span className="ml-1 text-[11.5px] text-faint">{asking.note}</span>}
        </div>
      </div>
    </div>
  );
}
