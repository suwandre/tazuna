import { Fragment, useMemo, type ReactNode } from "react";
import { looked, searchedWords, type FoundMessage, type FoundTalk, type ReadPart } from "../lib/earlier";
import { plain } from "../lib/ansi";
import { Markdown } from "../lib/markdown";
import { PicturesCtx } from "./Pictures";

/** Opens an earlier conversation by the name the tool gives it, at its message `n` whose words are `asked` (App listens). */
export const OPEN_EARLIER = "tazuna-earlier";
export type OpenEarlier = { handle: string; n?: number; asked?: string };
export const openEarlier = (handle: string, n?: number, asked?: string) => window.dispatchEvent(new CustomEvent<OpenEarlier>(OPEN_EARLIER, { detail: { handle, n, asked } }));

/** The words searched for, each marked whole ("refund" finds "refunds"), as the core finds them inside words too. */
function marked(text: string, words: string[]): ReactNode {
  if (!words.length) return text;
  const re = new RegExp(`([\\p{L}\\p{N}]*(?:${words.join("|")})[\\p{L}\\p{N}]*)`, "giu");
  return text.split(re).map((p, i) => (i % 2 ? <mark key={i} className="rounded-[2px] bg-accent-soft text-ink">{p}</mark> : <Fragment key={i}>{p}</Fragment>));
}

// the step's box, its rows to its edges so a hover fills them; tall enough for a search's six messages, so only a long list
// scrolls in it
const box = "mt-1 max-h-[34rem] overflow-auto rounded-md bg-field p-1 text-[12.5px] leading-[1.5] text-ink-2 select-text";
const note = "px-2 pb-1 pt-0.5 text-[11.5px] text-faint";
// one column for the times (or numbers), so the words beside them start on one line
const row = "flex w-full items-baseline gap-3 rounded px-2 py-1 text-left";

/** What the agent got from its look at earlier conversations: the conversations a search found, each message with its time,
 * the words marked; or a conversation's messages, or one of them in full. A click opens the conversation at that message. */
export function Looked({ result, query, handle }: { result: string; query: string; handle?: string | null }) {
  // (drawn once per text: each view of a reply brings the same one again)
  return useMemo(() => draw(result, query, handle ?? null), [result, query, handle]);
}

function draw(result: string, query: string, handle: string | null): ReactNode {
  const l = looked(result), words = searchedWords(query);
  if (l.kind === "none") return <div className={`${box} px-2.5 py-2`}>{l.text}</div>;
  if (l.kind === "message") return <div className={`${box} flex flex-col gap-2 px-2.5 py-2`}>{l.parts.map((p, i) => <Part key={i} p={p} />)}</div>;
  if (l.kind === "index") return (
    <div className={box}>{l.rows.map((r) => {
      const said = <><span className="w-6 flex-none text-right text-[11.5px] tabular-nums text-faint">{r.n}</span><span className="min-w-0 flex-1 truncate">{r.asked}</span>
        {r.what && <span className="flex-none text-[11.5px] text-faint">{r.what}</span>}</>;
      return handle ? <button key={r.n} onClick={() => openEarlier(handle, r.n, r.asked)} title="Open the conversation at this message" className={`${row} hover:bg-hover`}>{said}</button> : <div key={r.n} className={row}>{said}</div>;
    })}</div>
  );
  const head = l.output ? "Not in what was said, only in what a command printed" : l.of ? `The best ${l.talks.reduce((n, t) => n + t.messages.length, 0)} of ${l.of} matching messages` : l.latest ? "Latest first" : null;
  return (
    <div className={box}>
      {head && <div className={note}>{head}</div>}
      {l.talks.map((t, i) => <Talk key={t.handle} t={t} words={words} first={i === 0} />)}
      {l.older && <div className={`${note} pt-1.5`}>{l.older} older not shown</div>}
    </div>
  );
}

function Talk({ t, words, first }: { t: FoundTalk; words: string[]; first: boolean }) {
  return (
    <section aria-label={t.title} className={first ? "" : "mt-1 border-t border-line pt-1"}>
      <button onClick={() => openEarlier(t.handle, t.messages[0]?.n, t.messages[0]?.asked)} title="Open this conversation" className={`${row} group/talk hover:bg-hover`}>
        <span className="min-w-0 flex-1 truncate font-medium text-ink">{t.title}</span>
        {/* how long it is, and Open in its place under the pointer: the row's one action, said where the eye is */}
        <span className="grid flex-none text-right text-[11.5px] tabular-nums">
          <span className="col-start-1 row-start-1 text-faint group-hover/talk:invisible group-focus-visible/talk:invisible">{t.count ? `${t.count} message${t.count === 1 ? "" : "s"}` : ""}</span>
          <span aria-hidden="true" className="invisible col-start-1 row-start-1 text-accent-ink group-hover/talk:visible group-focus-visible/talk:visible">Open</span></span>
      </button>
      {t.messages.map((m) => <Found key={m.n} m={m} t={t} words={words} />)}
    </section>
  );
}

function Found({ m, t, words }: { m: FoundMessage; t: FoundTalk; words: string[] }) {
  // what you asked is not said again where it is the title over it
  const same = (m.asked ?? "").replace(/…$/, "").slice(0, 60) === t.title.replace(/…$/, "").slice(0, 60), asked = m.asked && !(same && (m.reply || m.did)) ? m.asked : null;
  const code = m.did ?? m.output;
  return (
    <button onClick={() => openEarlier(t.handle, m.n, m.asked)} title={`Open it at message ${m.n}`} className={`${row} hover:bg-hover`}>
      <span className="w-[106px] flex-none text-[11.5px] tabular-nums text-faint">{m.when ?? t.when}</span>
      <span className="flex min-w-0 flex-1 flex-col gap-0.5">
        {asked && <span className="truncate">{marked(asked, words)}</span>}
        {m.reply && <span className="line-clamp-2 text-muted">{marked(m.reply, words)}</span>}
        {code && <span className="line-clamp-2 break-words font-mono text-[11.5px] text-muted">{marked(code, words)}</span>}
      </span>
    </button>
  );
}

/** A part of a message read in full: yours beside a rule, the answer as prose, a step as its command over what it printed. */
function Part({ p }: { p: ReadPart }) {
  if (p.who === "you") return <div className="whitespace-pre-wrap break-words border-l-2 border-line-strong pl-2.5 text-ink">{p.text}</div>;
  if (p.who === "agent") return <div className="prose-answer !font-sans !text-[12.5px] !leading-[1.55] [&>*:last-child]:!mb-0">{/* (its folder is not this one's: a path here may be another file) */}<PicturesCtx.Provider value={null}><Markdown text={p.text} /></PicturesCtx.Provider></div>;
  if (p.who === "step") return (
    <div className="whitespace-pre-wrap break-words font-mono text-[11.5px]">
      {p.text}
      {p.input && <Given input={p.input} />}
      {p.output && <div className={`mt-0.5 max-h-24 overflow-auto ${p.failed ? "text-bad" : "text-faint"}`}>{plain(p.output)}</div>}
    </div>
  );
  return <div className={`text-[11.5px] ${p.who === "error" ? "text-bad" : "text-faint"}`}>{p.text}</div>;
}

/** What a tool was given: an edit as its lines out and in, anything else by name. */
function Given({ input }: { input: Record<string, string> }) {
  const out = input.old_string ?? input.old, into = input.new_string ?? input.new, rest = Object.entries(input).filter(([k]) => !(out != null && /^(old|new)(_string)?$/.test(k)));
  return (
    <div className="mt-0.5 max-h-40 overflow-auto">
      {rest.map(([k, v]) => <div key={k}><span className="text-faint">{k.replace(/_/g, " ")}</span> {v}</div>)}
      {out && <div className="bg-diff-del px-1.5">{out.replace(/^/gm, "- ")}</div>}
      {out != null && into && <div className="bg-diff-add px-1.5">{into.replace(/^/gm, "+ ")}</div>}
    </div>
  );
}
