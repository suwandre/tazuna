// What tazuna asks: may it run a command or change a file, a question with choices, a plan to approve. Nothing answers in
// the first 600 ms of a question, so a tap meant for something else cannot allow one that just came.
import { useEffect, useState } from "react";
import { useQuestions } from "../src/lib/asking";
import { stripCd } from "../src/lib/steps";
import { Markdown } from "../src/lib/markdown";
import { app, type Asking, type Brief } from "./app";
import { foot, Icon, nameOf, Sep } from "./bits";
import { pageAsks } from "../src/lib/onpage";
import { asks, writes } from "./say";
import { Given } from "./step";

export const headline = (a: Asking) => a.notice ? a.notice.title : a.page ? pageAsks(a.page, a.what, false, true).title : asks(a.tool, a.questions?.[0]?.question, a.plan != null);

/** When each question was first seen here: one looked at again on another screen need not wait again. */
const seen = new Map<string, number>();
function useReady(id: string) {
  const [, again] = useState(0);
  if (!seen.has(id)) seen.set(id, Date.now());
  const left = 600 - (Date.now() - seen.get(id)!);
  useEffect(() => { if (left <= 0) return; const t = setTimeout(() => again((n) => n + 1), left + 5); return () => clearTimeout(t); }, [id]);
  return left <= 0;
}

/** A command as it would run; its folder under it where it goes to another one first. */
const Command = ({ what, cwd }: { what: string; cwd: string }) => {
  const cd = stripCd(what.replaceAll("⏎", "\n"), cwd);
  return <><pre className="cmd" tabIndex={0}>{cd.cmd}</pre>{cd.dir && <p className="sub in">in {cd.dir}</p>}</>;
};

const Why = ({ a }: { a: Asking }) => <>{a.notice && <p className="sub in">{a.notice.text}</p>}{a.risky_why && <p className="why">{a.risky_why}</p>}{a.by && <p className="sub in">Asked by {a.by}</p>}{a.queued > 0 && <p className="sub in">{a.queued} more after this one</p>}</>;

function YesNo({ c, a, yes = "Allow", no = "Decline" }: { c: string; a: Asking; yes?: string; no?: string }) {
  const ready = useReady(a.id);
  return <div className="two"><button className="btn" disabled={!ready} onClick={() => void app.answer(c, a, { allow: false })}>{no}</button>
    <button className={`btn ${a.risky ? "" : "go"}`} disabled={!ready} onClick={() => void app.answer(c, a, { allow: true })}>{yes}</button></div>;
}

/** About a page in the browser on the computer: what it means, and the place it is about, as it looks there. */
const OnPage = ({ a }: { a: Asking }) => <>{pageAsks(a.page!, a.what, false, true).sites && <p className="in">{pageAsks(a.page!, a.what, false, true).sites}</p>}{pageAsks(a.page!, a.what, false, true).note && <p className="sub in">{pageAsks(a.page!, a.what, false, true).note}</p>}{a.page!.shot && <img className="place" src={a.page!.shot} alt="The place on the page that would be pressed" />}</>;

/** In the conversation, in place of the box. */
export function Dock({ c, a, cwd, given }: { c: string; a: Asking; cwd: string; given?: { name: string; i: number } | null }) {
  if (a.questions?.length) return <Questions c={c} a={a} />;
  const page = a.page && pageAsks(a.page, a.what, false, true);
  return (
    <div className="dock" ref={foot} role="dialog" aria-label={headline(a)}><h3>{headline(a)}</h3><Why a={a} />
      {a.plan != null ? <div className="plan said"><Markdown text={a.plan} /></div> : page ? <OnPage a={a} /> : writes(a.tool) ? <Edit c={c} given={given} what={a.what} /> : <Command what={a.what} cwd={cwd} />}
      <YesNo c={c} a={a} yes={a.plan != null ? "Go ahead" : a.notice?.yes ?? page?.yes} no={a.plan != null ? "Keep planning" : a.notice?.no ?? page?.no} />
      {!a.once && !a.risky && a.plan == null && (!page || page.always) && <button className="link" onClick={() => void app.answer(c, a, { allow: true, always: true })}>{page?.always ?? "Allow for this session"}</button>}
    </div>
  );
}

/** The change an edit would make, whole: it is fetched, as a step comes without what it writes. */
function Edit({ c, given, what }: { c: string; given?: { name: string; i: number } | null; what: string }) {
  const [input, set] = useState<Record<string, unknown> | null>(null), [failed, setFailed] = useState("");
  useEffect(() => { if (given) app.ask<{ input: Record<string, unknown> | null }>({ op: "step", c, i: given.i }).then((s) => set(s.input), (e) => setFailed((e as Error).message)); }, [c, given?.i]);
  return <><p className="path">{nameOf(what)}<span className="sub">{what}</span></p>{input ? <div className="given"><Given name={given!.name} input={input} /></div>
    : <p className="sub">{failed || (given ? "Reading the change" : "What it would change is not known here. Look at it on your computer.")}</p>}</>;
}

/** Claude's questions, one after another, each with its choices and one's own words. */
function Questions({ c, a }: { c: string; a: Asking }) {
  const qs = a.questions!, s = useQuestions(qs, (answers) => void app.answer(c, a, { allow: true, answers })), { q } = s, ready = useReady(`${a.id}${s.at}`);
  return (
    <div className="dock" ref={foot} role="dialog" aria-label={q.question}>
      {qs.length > 1 && <p className="sub in">{s.at > 0 && <button className="chip was" aria-label="The question before" onClick={s.back}><Icon n="back" size={16} w={2} /></button>}Question {s.at + 1} of {qs.length}</p>}
      <h3>{q.question}</h3>
      {s.writing ? <textarea className="own" autoFocus rows={3} aria-label="Your own answer" placeholder="Your own answer" value={s.own} onChange={(e) => s.write(e.currentTarget.value)} />
        : <div className="opts" role={q.multi ? "group" : "radiogroup"} aria-label={q.question}>{q.options.map((o) => {
          const on = s.has(o.label);
          return <button key={o.label} role={q.multi ? "checkbox" : "radio"} aria-checked={on} className={`opt ${q.multi ? "many" : ""} ${on ? "on" : ""}`}
            onClick={() => ready && s.pick(o.label)}><i>{q.multi && on && <Icon n="check" size={14} w={3} />}</i><span><b>{o.label}</b>{o.description && <span>{o.description}</span>}</span></button>;
        })}</div>}
      <div className="two auto"><button className="link" onClick={s.turn}>{s.writing ? "Show the choices" : "Something else"}</button>
        <button className="btn go" disabled={!s.can} onClick={() => ready && s.go()}>{s.last ? "Answer" : "Next"}</button></div>
    </div>
  );
}

/** On the home screen: a command is answered in place; what needs reading or choosing opens the conversation. */
export function WaitCard({ b, title, folder, open, readOnly }: { b: Brief; title: string; folder: string; open: () => void; readOnly?: boolean }) {
  const a = b.asking!, c = b.id ?? b.of!, n = a.questions?.[0]?.options.length ?? 0, here = !a.questions?.length && a.plan == null && !writes(a.tool);
  return (
    <div className="wait">
      <button className="of" onClick={open}><span className="cut">{title}</span><Sep /><span>{folder}</span><span className="gap" /><Icon n="right" size={16} w={2} /></button>
      {here ? <div className="in-card"><h3>{headline(a)}</h3><Why a={a} />{a.page ? <OnPage a={a} /> : <Command what={a.what} cwd={b.dir} />}{readOnly ? <p className="sub">Answer on your computer.</p> : <YesNo c={c} a={a} yes={a.notice?.yes ?? (a.page ? pageAsks(a.page, a.what, false, true).yes : undefined)} no={a.notice?.no ?? (a.page ? pageAsks(a.page, a.what, false, true).no : undefined)} />}</div>
        : <button className="in-card" onClick={open}><h3>{headline(a)}</h3><span className="sub">{n ? `${n} answers to choose from, or your own` : a.plan != null ? "Read the plan, then say yes or no" : nameOf(a.what)}</span></button>}
    </div>
  );
}
