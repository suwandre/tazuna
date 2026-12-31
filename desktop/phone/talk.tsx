// One conversation: what was said, what was done, and the box. It opens at its end; older messages come at its top.
import { memo, useContext, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { askedStep, atRest, messages, readableError, short } from "../src/lib/fromView";
import { goesOnAt } from "../src/lib/health";
import { ask, ChatsCtx, Named, titled } from "../src/lib/chats";
import { Markdown } from "../src/lib/markdown";
import { attachments, usd, type Message, type ToolStep } from "../src/lib/types";
import type { View } from "../src/lib/tazuna";
import { sameRun, workSummary } from "../src/lib/worked";
import { app, sameTalk, useApp, type Asking, type Waiting } from "./app";
import { Dock } from "./ask";
import { Away, Composer, doing, folderOf, Icon, ModelChip, nameOf, Parts, Pic, Ring, Sep } from "./bits";
import { idOf, type Att } from "./files";
import { accountsOf } from "./home";
import { In, isCalm, Stay } from "./move";
import { PicturesCtx, type Source } from "./pictures";
import { touched, type Talk as Data } from "./state";

export const dur = (secs: number) => { const s = Math.round(secs); return secs < 1 ? "<1 s" : s < 60 ? `${s} s` : s < 3600 ? `${Math.floor(s / 60)} min${s % 60 ? ` ${s % 60} s` : ""}` : `${Math.floor(s / 3600)} h ${Math.floor((s % 3600) / 60)} min`; };
type Agent = Extract<Message, { role: "agent" }>;

/** The conversation as the window reads it: its blocks here begin at `base`, so what names a block is counted from there. */
export const viewOf = (t: Data): View => ({ ...t.top, changes: t.top.changes?.map((c) => ({ ...c, at_block: c.at_block - t.base })).filter((c) => c.at_block >= 0), blocks: t.blocks }) as View;

const cap = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);

/** The steps of a reply on one line, each of them under it when it is opened. */
function Steps({ tools, open, set, at }: { tools: ToolStep[]; open: boolean; set: (v: boolean) => void; at: (id: string) => number }) {
  const said = cap(workSummary(tools)), fails = tools.filter((t) => t.kind === "tool" && !t.ok && !t.running && !t.stopped && !t.declined);
  const failed = fails.filter((f) => !tools.slice(tools.indexOf(f) + 1).some((l) => l.kind === "tool" && l.ok && l.verb === f.verb && sameRun(l, f))).length, retried = fails.length - failed;
  if (!said) return null;
  return (<div>
    <button className="step" aria-expanded={open} onClick={() => set(!open)}><Icon n="steps" size={17} /><span>{said}{failed > 0 && <><Sep /><span className="m">{failed} failed</span></>}{retried > 0 && <><Sep />{retried} retried</>}</span><span className="c"><Icon n="right" size={16} w={2} /></span></button>
    <Stay>{open && <In key="list" way="grow"><div className="steps">{tools.map((t, i) => t.kind === "thinking" ? null
      : t.kind === "said" ? <p key={i} className="aside">{t.text}</p>
        : <button key={i} onClick={() => { const k = t.id ? at(t.id) : -1; if (k >= 0) app.set({ sheet: { is: "step", step: `${k}` } }); }}><span className={t.ok || t.running || t.stopped ? "" : "m"}>{t.refused ? "Refused" : t.declined ? "Declined" : t.verb}</span> <code>{t.target || t.detail || ""}</code></button>)}</div></In>}</Stay>
  </div>);
}

const Me = memo(({ text, queued, note, own, onBack, named }: { text: string; queued?: boolean; note?: string; own?: Att[]; onBack?: () => void; named?: Extract<Message, { role: "user" }>["named"] }) => {
  const known = useContext(ChatsCtx);
  useEffect(() => { if (named) ask(named.chats.filter((id) => !known.has(id))); }, [named?.chats.join(), known]);
  const { text: t, files } = attachments(text), all = own ? own.map((a) => ({ id: a.id, name: a.name })) : files.map((f) => ({ id: idOf(f), name: nameOf(f) }));
  return (<><div className={`me ${queued ? "queued" : ""}`}><Named text={own ? text : t} />{all.length > 0 && <span className={`pics ${(own ? text : t) ? "after-text" : ""}`}>{all.map((a) => <Pic key={a.id ?? a.name} id={a.id} name={a.name} />)}</span>}</div>
    {/* what went along for the chats it names: their titles are in the words */}
    {named && <p className="cap along"><Icon n="along" size={14} />With a summary of {named.chats.length > 1 ? `those ${named.chats.length} chats` : "that chat"}, about {short(named.tokens)} tokens</p>}
    {note && <p className="cap"><Icon n="clock" size={14} />{note}{onBack && <button onClick={onBack}>Take back</button>}</p>}</>);
});

/** A reply. `live`: it is still being written. */
function Reply({ m, live, off, c, at, now }: { m: Agent; live: boolean; off: boolean; c: string; at: (id: string) => number; now: string | null }) {
  const [open, setOpen] = useState(false), f = m.failure, meta = m.meta;
  // while it works, its latest words are in sight and not only among the steps: they say what a question is about
  const latest = live && !m.prose.length ? m.tools?.findLast((t) => t.kind === "said") : undefined;
  const price = meta && !meta.billing?.plan ? meta.cost : null, plan = meta?.billing?.plan;
  return (<div className="reply">
    {!!m.tools?.length && <Steps tools={latest ? m.tools.filter((t) => t !== latest) : m.tools} open={open} set={setOpen} at={at} />}
    {latest && <div className="said"><Markdown text={latest.text!} /></div>}
    {m.prose.map((p, i) => <div key={i} className="said"><Markdown text={p} live={live && i === m.prose.length - 1} /></div>)}
    {m.notes?.filter((n) => n !== f?.raw).map((n, i) => <p key={i} className="fail"><Icon n="warn" size={17} /><span>{readableError(n)}</span></p>)}
    {m.info?.map((n, i) => <p key={i} className="cap">{n}</p>)}
    {m.checked && <p className="step"><Icon n={m.checked.state === "passed" ? "check" : m.checked.state === "running" ? "steps" : "warn"} size={17} /><span className={m.checked.state === "failed" ? "m" : ""}>{m.checked.state === "running" ? "Checking" : m.checked.state === "passed" ? "Checked" : m.checked.state === "failed" ? "The check failed" : "Not checked"}: <code>{m.checked.cmd}</code></span></p>}
    {live && now && <div className="step now" role="status"><Ring size={17} /><span className="live cut">{now}</span></div>}
    {f && !f.stopped && <div className="fail card"><Icon n="warn" size={18} /><span>{f.text || "It ended before its answer was done."}{f.ask && !off && <button onClick={() => void app.do(c, { op: "retry" })}>Try again</button>}</span></div>}
    {f?.stopped && <p className="cap">You stopped it{f.text ? `: ${f.text}` : ""}</p>}
    {meta && !live && !f && meta.secs > 0 && <button className="rc" onClick={() => app.set({ sheet: { is: "use" } })}><Parts of={[dur(meta.secs), plan ? meta.cost != null && meta.cost > 0 && `${usd(meta.cost)} at API prices` : price != null && (price > 0 ? usd(price) : "free")]} /></button>}
  </div>);
}

export function Talk({ c, dir }: { c: string; dir: string | null }) {
  const a = useApp(), t = a.talks.get(c), off = a.state === "off", box = useRef<HTMLDivElement>(null), end = useRef(true), [far, setFar] = useState(false);
  const b = a.home?.running.find((r) => sameTalk(r, c)), row = a.home?.list.find((r) => r.ids.includes(c)), known = useContext(ChatsCtx);
  const v = useMemo(() => t && viewOf(t), [t]), all = useMemo(() => (v ? messages(v) : []), [v]);
  const asking = !off && v?.asking && !a.answered.has((v.asking as Asking).id) ? (v.asking as Asking) : null;
  const paused = (!off && v?.paused) || null, busy = !!v && !atRest(v) && !off, at = (id: string) => { const i = t!.blocks.findLastIndex((x) => x.kind === "tool" && x.id === id); return i < 0 ? -1 : i + t!.base; };
  const here = (w: Waiting) => w.pc === a.pc?.id && w.c === c;
  const waits: (Waiting & { gone?: boolean })[] = [...a.sent.filter(here).map((w) => ({ ...w, gone: true })), ...a.queue.filter(here)];
  const first = all.find((m) => m.role === "user"), title = titled(b?.title || row?.title || (first?.role === "user" ? first.text.slice(0, 60) : waits[0]?.text.slice(0, 60)), known) || "New conversation", cwd = v?.cwd ?? dir;

  const pictures = useMemo<Source>(() => ({ get: (path, most) => app.picture(c, path, most) }), [c]);
  // each message its key from its place, which stays when older ones come before it
  const shift = useRef({ base: t?.base ?? 0, n: all.length, by: 0, h: 0 }), s = shift.current;
  const older = t && t.base < s.base;
  if (older) s.by += all.length - s.n;
  if (t) { s.base = t.base; s.n = all.length; }
  useLayoutEffect(() => {
    const e = box.current!;
    // older ones came in above: what was read stays where it is
    if (older) e.scrollTop += e.scrollHeight - s.h;
    else if (end.current) e.scrollTop = e.scrollHeight;
    s.h = e.scrollHeight;
  });
  useLayoutEffect(() => { const e = box.current!, r = new ResizeObserver(() => { if (end.current) e.scrollTop = e.scrollHeight; }); r.observe(e); return () => r.disconnect(); }, []);
  const asked = useRef(0);
  const scrolled = () => {
    // a scroll can still be told of once the screen was left (home.tsx too, whose list then opened at its top)
    const e = box.current;
    if (!e) return;
    const d = e.scrollHeight - e.scrollTop - e.clientHeight;
    end.current = d < 60;
    setFar(d > 400);
    if (e.scrollTop < 300 && t && t.base > 0 && asked.current !== t.base && !off) { asked.current = t.base; a.older(c); }
  };
  useEffect(() => { asked.current = 0; }, [t?.base]);
  const down = () => { end.current = true; box.current!.scrollTo({ top: box.current!.scrollHeight, behavior: isCalm() ? "auto" : "smooth" }); };

  const last = all.findLastIndex((m) => m.role === "agent" && !m.meta && !m.failure), step = v?.blocks.findLast((x) => x.kind === "tool" && x.running);
  const writing = v?.blocks.findLast((x) => x.kind === "text")?.kind === "text" && (v.blocks.at(-1) as { live?: boolean })?.live && v.blocks.at(-1)?.kind === "text";
  const now = !busy || asking ? null : v.stopping ? "Stopping" : paused ? null : v.compacting ? "Compacting the conversation" : v.waiting ? "Waiting for the model" : step?.kind === "tool" ? doing(step.name, step.input, cwd ?? undefined) : writing ? null : "Thinking";
  const agentLast = last >= 0 && last === all.findLastIndex((m) => m.role !== "user" || !m.queued);
  const made = useMemo(() => touched(t?.top), [t?.top.changes, t?.top.files]);
  const five = accountsOf(a.home).claude.find((i) => i.label === "5 hours"), onPlan = !!v && !v.blocks.some((x) => x.kind === "done" && x.plan === false) && /^claude-/.test(v.model), tight = !!five && five.pct! >= 90 && onPlan && !off;
  const i = asking ? askedStep(v!) : -1;
  const given = i >= 0 ? { name: (v!.blocks[i] as { name: string }).name, i: i + t!.base } : null;
  return (<PicturesCtx.Provider value={pictures}>
    <header className="on">
      <button className="ib" aria-label="Back" onClick={() => a.back()}><Icon n="back" size={24} /></button>
      <span className="ti"><span className="cut">{title}</span><span className="sub cut"><Parts of={[folderOf(cwd), v?.worktree_isolated && nameOf(v.worktree_isolated.path)]} /></span></span>
      <button className="ib" aria-label="More" disabled={!t} onClick={() => a.set({ sheet: { is: "more" } })}><Icon n="more" size={21} /></button>
    </header>
    <div className="scroll talk" ref={box} onScroll={scrolled}>
      <Stay>{off && <In key="away" way="grow"><Away talk /></In>}</Stay>
      {t && t.base > 0 && <p className="cap mid">{off ? "Older messages are on your computer" : "Older messages"}</p>}
      <Stay>{[...all.map((m, k) => {
        const key = `m${k - s.by}`;
        return <In key={key} way="rise">{m.role === "user" ? <Me text={m.text} queued={m.queued} named={m.named} note={!m.queued ? undefined : paused ? "Goes once Claude goes on" : v?.activity === "Verifying" ? "Goes when this reply is done" : `${/^claude-/.test(v?.model ?? "") ? "Claude" : "The model"} reads it after this step`} />
          : m.role === "notice" ? <p className="div"><span>{m.text}</span></p>
            : <Reply m={m} live={busy && k === last && agentLast} off={off || a.readOnly} c={c} at={at} now={k === last && agentLast ? now : null} />}</In>;
      }), ...waits.map((w) => <In key={`w${w.id}`} way="rise"><Me text={w.text} own={w.files} queued={!w.gone} note={w.gone ? undefined : a.there[w.id] != null ? `Uploading to ${a.pc?.name} · ${Math.round(a.there[w.id] * 100)}%` : `${a.sending === w.id ? "Sending to" : w.attempted ? "Awaiting confirmation from" : "Queued for"} ${a.pc?.name}`} onBack={!w.gone && !w.attempted && a.sending !== w.id ? () => a.unsend(w) : undefined} /></In>)]}</Stay>
      {paused && !asking && !v!.stopping && <div className="step paused" role="status"><Icon n="pause" size={17} /><span className="cut"><b>Paused at 99% of your {paused.window}</b>, goes on {goesOnAt(paused.until * 1000)}</span>{!a.readOnly && <button onClick={() => void app.do(c, { op: "go_on" })}>Go on now</button>}</div>}
      {busy && !agentLast && now && <div className="step now" role="status"><Ring size={17} /><span className="live cut">{now}</span></div>}
      {!t && <p className="cap mid">{waits.length ? (off ? "" : "Starting on your computer") : off ? "This conversation was not open here yet. It is on your computer." : "Opening it on your computer"}</p>}
      <div className="end-room" />
    </div>
    <Stay>{asking && !a.readOnly ? <In key={`a${asking.id}`} way="dock" className="foot"><Dock c={c} a={asking} cwd={cwd ?? ""} given={given} /></In>
      : <In key="box" way="show" className="foot">
        <Stay>{far && <In key="down" way="fade" className="far"><button aria-label="To the latest" onClick={down}><Icon n="latest" size={18} w={2} /></button></In>}</Stay>
        <Stay>{[asking && a.readOnly && <In key="asks" way="grow"><p className="cap mid">Waiting for an answer on {a.pc?.name}.</p></In>,
          made.files > 0 && <In key="files" way="grow"><button className="strip" onClick={() => a.go({ page: "review", c, dir }, "in")}><Icon n="diff" size={17} /><span><b>Review all uncommitted changes</b><small>In this chat: {made.files} file{made.files === 1 ? "" : "s"} <span className="p">+{made.added}</span> <span className="m">−{made.removed}</span></small></span></button></In>,
          tight && !a.readOnly && <In key="tight" way="grow"><div className="tight"><span><b>5 hours: {Math.round(five!.pct!)}% used.</b>{five!.note && <><br />{cap(five!.note)}.</>}</span><button onClick={() => a.set({ sheet: { is: "model" } })}>Change model</button></div></In>]}</Stay>
        <Composer c={c} ph={off ? "Write now, it goes when it is back" : paused ? "Add something, it goes once Claude goes on" : busy ? "Add something, it goes after this" : "Reply"} busy={busy} stopping={!!v?.stopping} onSend={(x) => { end.current = true; a.send(x); }}
          chips={<ModelChip model={v?.model ?? b?.model ?? row?.model} effort={v?.effort ?? b?.effort} />} />
      </In>}</Stay>
  </PicturesCtx.Provider>);
}
