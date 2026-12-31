// What comes up from the bottom: usage, the model, where to begin, the computers, more of a conversation, a step.
import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { idText } from "../src/lib/chats";
import { usd } from "../src/lib/types";
import { withModel } from "../src/lib/startPick";
import { sameTalk, useApp, type Choice, type Spent } from "./app";
import { daysAgo, folderOf, Icon, modelSaid, Path, since, type IconName } from "./bits";
import { accountsOf, Bar } from "./home";
import { Glide, In, Stay, Swap, usePull } from "./move";
import { toInstall } from "./pair";
import { StepSheet } from "./step";
import { can, denied, set, want, type Want } from "./tell";

const Pick = ({ icon, on, sub, children, onClick, accent, off }: { icon?: IconName; on?: boolean; sub?: ReactNode; children: ReactNode; onClick: () => void; accent?: boolean; off?: boolean }) => (
  <button className={`pick ${accent ? "accent" : ""}`} aria-pressed={on} disabled={off} onClick={onClick}>{icon && <Icon n={icon} />}<span>{children}{sub && <small>{sub}</small>}</span>{on && <Icon n="check" w={2} />}</button>
);
const LOW = "At 80% and 95% of 5 hours or the week, and when a balance falls under $2.";
/** Something this phone is told of while nobody looks, on or off; why not, where it cannot be. */
function Told({ what, children, about }: { what: keyof Want; children: ReactNode; about: string }) {
  const [error, setError] = useState(""), on = want()[what], why = !can() ? (toInstall ? "Put tazuna on your Home Screen first: Share, then Add to Home Screen." : "This browser cannot show notifications.") : denied() ? "Notifications are off for tazuna. Your phone's settings switch them on." : error;
  return <button className="sw" role="switch" aria-checked={on} disabled={!can() || denied()} onClick={() => { setError(""); void set({ [what]: !on }).then(setError); }}><span>{children}<small>{about}</small>{why && what !== "done" && <small className="m" role="status">{why}</small>}</span><i /></button>;
}
export const k = (n: number) => (n >= 1e9 ? `${(n / 1e9).toFixed(1)}B` : n >= 1e8 ? `${Math.round(n / 1e6)}M` : n >= 1e6 ? `${(n / 1e6).toFixed(1).replace(/\.0$/, "")}M` : n >= 1000 ? `${Math.round(n / 1000)}k` : `${Math.round(n)}`);
const Figures = ({ fresh, cached, out, way }: { fresh: number; cached: number; out: number; way?: number }) => (
  <div className="fg">{([[k(fresh), "New in"], [k(cached), `From cache${fresh + cached ? `, ${Math.round((100 * cached) / (fresh + cached))}%` : ""}`], [k(out), "Out"]] as const).map(([n, t]) => <span key={t.slice(0, 4)}><b><Swap way={way}>{n}</Swap></b><small>{t}</small></span>)}</div>
);

function Usage() {
  const a = useApp(), [span, setSpan] = useState<keyof Spent>("day"), [way, setWay] = useState(0), off = a.state === "off", h = a.home;
  useEffect(() => { void a.usage(); }, []);
  const t = "c" in a.at ? a.talks.get(a.at.c) : null, u = t?.top.usage, { claude, others } = accountsOf(h), order = ["day", "week", "month"] as const;
  const plan = t && !t.blocks.some((b) => b.kind === "done" && b.plan === false), read = h?.read ? h.read * 1000 : 0, mins = Math.round((Date.now() - read) / 60_000);
  const s = a.spent?.[span];
  const said = off ? (a.heard ? `As of ${since(a.heard)}` : "") : h?.reading ? "Reading" : !read ? "" : mins < 1 ? "Read just now" : mins < 60 ? `Read ${mins} min ago` : `Read ${daysAgo(read) ? since(read) : `at ${since(read)}`}`;
  return (<>
    <div className="uh"><h3>Usage</h3><span className="sub"><Swap>{said}</Swap></span><button className="ib" aria-label="Read again" disabled={off || h?.reading} onClick={() => a.read()}><span className={h?.reading ? "spin" : ""}><Icon n="again" size={18} /></span></button></div>
    <div className="us">
      {t && u && <><h4>This conversation</h4><Figures fresh={u.input + u.cache_write} cached={u.cache_read} out={u.output} />
        <div className="ln"><span>{plan ? "On your plan" : "Paid"}</span><span><b>{usd(t.top.cost)}</b>{plan && <span className="sub"> at API prices, not billed</span>}</span></div></>}
      {claude.length > 0 && <><h4>Claude plan</h4>{claude.map((i) => <div key={i.key} className="mt"><div className="ln"><span>{i.label}</span><span><b><Swap>{`${Math.round(i.pct!)}% used`}</Swap></b>{i.note && <><span className="sep" /><span className="sub">{i.note}</span></>}</span></div><Bar n={i.pct!} /></div>)}</>}
      {others.length > 0 && <><h4>Other providers</h4>{others.map((i) => i.pct != null ? <div key={i.key} className="mt"><div className="ln"><span>{i.provider === "OmniRoute" ? i.name : i.label}</span><span><b>{Math.round(i.pct)}% used</b>{i.note && <><span className="sep" /><span className="sub">{i.note}</span></>}</span></div><Bar n={i.pct} /></div>
        : <div key={i.key} className="ln"><span>{i.label}</span>{i.value ? <b className={i.level === "out" ? "m" : ""}>{i.value}</b> : <span className="sub">does not report a balance</span>}</div>)}</>}
      <h4>Used<span className="sg" role="group" aria-label="Time"><i className="th" style={{ transform: `translateX(${order.indexOf(span) * 100}%)` }} />{([["day", "Today"], ["week", "7 days"], ["month", "30 days"]] as const).map(([x, name]) => <button key={x} aria-pressed={span === x} onClick={() => { setWay(Math.sign(order.indexOf(x) - order.indexOf(span))); setSpan(x); }}>{name}</button>)}</span></h4>
      {s ? <><Figures fresh={s.in} cached={s.cached} out={s.out} way={way} />
        <div className="ln"><span>Paid to API providers</span><b><Swap way={way}>{usd(s.paid)}</Swap></b></div>
        {(s.plan > 0 || claude.length > 0) && <div className="ln"><span>On your plans</span><span><b><Swap way={way}>{usd(s.plan)}</Swap></b><span className="sub"> at API prices, not billed</span></span></div>}</> : <p className="sub">{off ? "This is counted on your computer." : "Counting"}</p>}
      <Told what="low" about={LOW}>Tell me before it runs out</Told>
    </div>
  </>);
}

function Model() {
  const a = useApp(), [q, setQ] = useState(""), c = "c" in a.at ? a.at.c : null, t = c ? a.talks.get(c) : null, start = a.starts();
  useEffect(() => { if (!a.models) void a.catalog(); }, []);
  const now = t ? { model: t.top.model, effort: t.top.effort } : { model: start?.model, effort: start?.effort };
  const all = a.models ?? [], is = (m: Choice) => m.model === now.model && (!!t || (m.url ?? null) === (start?.url ?? null)), cur = all.find(is);
  const words = q.toLowerCase().split(/\s+/).filter(Boolean), hits = all.filter((m) => words.every((w) => `${m.label} ${m.model} ${m.provider}`.toLowerCase().includes(w)));
  const pick = (m: Choice, effort?: string | null) => {
    const e = effort ?? (now.effort && m.efforts.includes(now.effort) ? now.effort : m.efforts[Math.floor((m.efforts.length - 1) / 2)] ?? null);
    if (c) void a.do(c, effort ? { op: "effort", effort } : { op: "model", model: m.model, url: m.url, key_env: m.key_env, effort: e }); else a.picked(withModel({ model: m.model, url: m.url ?? null, key_env: m.key_env ?? null, effort: e }));
    if (!effort) a.set({ sheet: null });
  };
  const groups = [...new Set(hits.map((m) => m.provider))];
  return (<>
    <h3>Model</h3><p className="us sub">{t ? `For this conversation, from the next message on. Now ${modelSaid(now.model, now.effort)}.` : now.model ? `For what you start here. Now ${modelSaid(now.model, now.effort)}.` : "What you start here runs on the model your computer starts with, until you pick one."}</p>
    {cur && cur.efforts.length > 1 && <div className="effort" role="group" aria-label="Effort">{cur.efforts.map((e) => <button key={e} aria-pressed={e === now.effort} onClick={() => pick(cur, e)}>{e}</button>)}</div>}
    {all.length > 8 && <input className="find in-sheet" type="search" placeholder="Find a model" aria-label="Find a model" value={q} onChange={(e) => setQ(e.currentTarget.value)} />}
    {!a.models && <p className="us sub">Reading them from your computer</p>}
    {groups.map((g) => <div key={g}><h4 className="grp">{g}</h4>{hits.filter((m) => m.provider === g).slice(0, words.length ? 60 : 12).map((m) => <Pick key={`${m.url}${m.key_env}${m.model}`} on={is(m)} sub={m.price && m.price !== "plan" ? priceSaid(m.price) : undefined} onClick={() => pick(m)}>{m.label}</Pick>)}
      {!words.length && hits.filter((m) => m.provider === g).length > 12 && <p className="us sub">{hits.filter((m) => m.provider === g).length - 12} more: find them by name</p>}</div>)}
  </>);
}
const priceSaid = (p: string) => (/^free/.test(p) ? p : /\//.test(p) ? `$${p.split("/").map((x) => x.trim()).filter((x) => x !== "–").join(", $")} per million tokens` : p);

function Place() {
  const a = useApp(), dirs = [...new Set((a.home?.list ?? []).map((r) => r.dir))].filter((d) => folderOf(d) !== "Chat");
  return (<><h3>Where</h3>
    {dirs.map((d) => <Pick key={d} icon="folder" on={a.place === d} sub={<Path of={d} />} onClick={() => a.placed(d)}>{folderOf(d)}</Pick>)}
    <Pick icon="chat" on={!a.place} sub="Without a folder" onClick={() => a.placed(null)}>Chat</Pick></>);
}

function Computers() {
  const a = useApp(), [sure, setSure] = useState<string | null>(null);
  return (<><h3>Computers</h3>
    {a.pcs.map((p) => { const on = p.id === a.pc?.id; return sure === p.id
      ? <div key={p.id} className="sure"><p>Disconnect {p.name}? What is kept of it on this phone is deleted. To connect again you need a new code from it.</p><div className="two"><button className="btn" onClick={() => setSure(null)}>Keep</button><button className="btn bad" onClick={() => void a.remove(p)}>Disconnect</button></div></div>
      : <div key={p.id} className="with"><Pick icon="pc" on={on} sub={on ? (a.state === "on" ? "Connected" : a.state === "off" ? (a.heard ? `Not reached since ${since(a.heard)}` : "Not reached") : "Connecting") : "Tap to look at it"} onClick={() => (on ? a.set({ sheet: null }) : void a.use(p))}>{p.name}</Pick><button className="ib" aria-label={`Disconnect ${p.name}`} onClick={() => setSure(p.id)}><Icon n="bin" size={19} /></button></div>; })}
    <Pick icon="plus" accent onClick={() => a.go({ page: "pair" }, "in")}>Add a computer</Pick>
    <div className="rule" /><Pick icon="bell" sub={toldOf(want())} onClick={() => a.set({ sheet: { is: "tell" } })}>Notifications</Pick></>);
}

const toldOf = (w: Want) => { const l = [w.asks && "questions", w.done && "what is done", w.low && "what runs low"].filter(Boolean) as string[]; return l.length ? cap(l.length > 1 ? `${l.slice(0, -1).join(", ")} and ${l.at(-1)}` : l[0]) : "Off"; };
const cap = (t: string) => t.charAt(0).toUpperCase() + t.slice(1);
function Tell() {
  useApp();
  return (<><h3>Notifications</h3><div className="us sws">
    <Told what="asks" about="A command to allow, a question, a plan. Not while you are at your computer and answer there.">When it needs an answer</Told>
    <Told what="done" about="What you asked for here, long work once you have left your computer, and automations.">When it is done</Told>
    <Told what="low" about={LOW}>Before it runs out</Told>
    <p className="sub">They come straight from your computer, sealed: the service that passes them on cannot read them.</p></div></>);
}

const MODES: [string, string, string][] = [["ask", "Ask", "Asks before commands, edits and the web"], ["edits", "Edits", "Edits freely, asks for commands"], ["auto", "Auto", "Asks before risky commands"], ["review", "Review", "A second model approves commands"], ["plan", "Plan", "Reads only, no edits"]];
export const modeName = (m?: string) => MODES.find(([x]) => x === m)?.[1] ?? (m === "full" ? "Full" : m ?? "");
function Mode({ c }: { c: string }) {
  const a = useApp(), m = a.talks.get(c)?.top.mode;
  return (<><h3>What it may do</h3>{MODES.map(([x, name, about]) => <Pick key={x} on={m === x} sub={about} onClick={() => { void a.do(c, { op: "mode", mode: x }); a.set({ sheet: null }); }}>{name}</Pick>)}
    <p className="us sub">{m === "full" ? "It now runs everything without asking. " : ""}Full access is given at the computer only.</p></>);
}

function More({ c, dir }: { c: string; dir: string | null }) {
  const a = useApp(), t = a.talks.get(c), b = a.home?.running.find((r) => sameTalk(r, c)), row = a.home?.list.find((r) => r.ids.includes(c) || b?.ids.some((i) => r.ids.includes(i))), id = row?.handle && idText(row.handle);
  const copy = () => void navigator.clipboard.writeText(id!).then(() => { a.set({ sheet: null }); a.say(`Copied “${id}”. Paste it into any message.`); }, () => a.say("Your browser did not let it be copied."));
  return (<><h3>{b?.title || "This conversation"}</h3>
    {folderOf(t?.top.cwd ?? dir) !== "Chat" && <Pick icon="diff" sub="Since the last commit" onClick={() => a.go({ page: "review", c, dir }, "in")}>All uncommitted changes</Pick>}
    {!a.readOnly && <Pick icon="hand" sub={MODES.find(([x]) => x === t?.top.mode)?.[2] ?? "Never asks"} onClick={() => a.set({ sheet: { is: "mode" } })}>What it may do: {modeName(t?.top.mode)}</Pick>}
    <Pick icon="bars" sub={t ? `${usd(t.top.cost)} so far` : undefined} onClick={() => a.set({ sheet: { is: "use" } })}>Usage</Pick>
    <Pick icon="copy" off={!id} sub={id ?? (row ? "Your computer's tazuna is too old for it" : "After its first reply")} onClick={copy}>Copy chat ID</Pick></>);
}

function Outbox() {
  const a = useApp(), pc = a.pc;
  return <><h3>Outbox</h3>
    {a.queue.filter((w) => w.pc === pc?.id).map((w) => <div className="outbox-row" key={w.id}>
      <Pick icon="clock" sub={`${a.sending === w.id ? "Sending to" : w.attempted ? "Awaiting confirmation from" : "Queued for"} ${pc?.name}`} onClick={() => a.go({ page: "talk", c: w.c, dir: w.dir }, "in")}>{w.text || w.files?.[0]?.name}</Pick>
      {!w.attempted && <button className="link" disabled={a.sending === w.id} onClick={() => a.unsend(w)}>Take back</button>}
    </div>)}
    {a.unaddressed.length > 0 && <p className="us sub">These older items have no computer assigned. Recover them as drafts to check before you send.</p>}
    {pc && a.unaddressed.map((w) => <Pick key={w.id} sub={`Recover as a draft for ${pc.name}`} onClick={() => a.recover(w, pc.id)}>{w.text || w.files?.[0]?.name}</Pick>)}
  </>;
}

export function Sheets() {
  const a = useApp(), s = a.sheet, shut = () => a.set({ sheet: null }), hold = usePull(shut), c = "c" in a.at ? a.at.c : "", dir = "dir" in a.at ? a.at.dir : null, box = useRef<HTMLDivElement>(null), was = useRef(false);
  const names = { use: "Usage", model: "Model", place: "Where", pc: "Computers", tell: "Notifications", more: "More", mode: "What it may do", step: "Step", outbox: "Outbox" } as const;
  useLayoutEffect(() => {
    if (!s) {
      if (was.current && a.sheetFrom?.isConnected && !a.sheetFrom.closest("[inert]")) a.sheetFrom.focus({ preventScroll: true });
      was.current = false;
      return;
    }
    was.current = true;
    box.current?.focus({ preventScroll: true });
    const keys = (e: KeyboardEvent) => {
      if (e.key === "Escape") { e.preventDefault(); shut(); return; }
      if (e.key !== "Tab") return;
      const dialog = box.current?.closest(".sheet");
      if (!dialog) return;
      const items = [...dialog.querySelectorAll<HTMLElement>("button, input, textarea, select, a[href], [tabindex]")]
        .filter((el) => el.tabIndex >= 0 && !el.matches(":disabled") && !el.closest("[inert]") && el.getClientRects().length && getComputedStyle(el).visibility === "visible");
      const i = items.indexOf(document.activeElement as HTMLElement);
      // Safari's native Tab policy can skip buttons and jump to browser chrome even with an inert page.
      e.preventDefault();
      const next = i < 0 ? (e.shiftKey ? items.length - 1 : 0) : (i + items.length + (e.shiftKey ? -1 : 1)) % items.length;
      (items[next] ?? box.current)?.focus();
    };
    addEventListener("keydown", keys);
    return () => removeEventListener("keydown", keys);
  }, [s?.is, s?.step]);
  useEffect(() => { if (a.readOnly && (s?.is === "model" || s?.is === "mode" || s?.is === "place")) shut(); }, [a.readOnly, s?.is]);
  const what = s && { use: <Usage />, model: <Model />, place: <Place />, pc: <Computers />, tell: <Tell />, more: <More c={c} dir={dir} />, mode: <Mode c={c} />, step: <StepSheet c={c} i={Number(s.step)} />, outbox: <Outbox /> }[s.is];
  return <Stay>{s ? [<In key="scrim" way="fade" className="scrim" onClick={shut}>{null}</In>,
    <In key="sheet" way="up" className="sheet" role="dialog" aria-modal="true" aria-label={names[s.is]}><div className="sheet-top"><div className="grip" {...hold} aria-hidden="true" /><button className="ib" aria-label="Close" onClick={shut}><Icon n="x" size={18} /></button></div><Glide on={`${s.is}${s.step ?? ""}`}><div ref={box} tabIndex={-1} className="in-sheet-all" key={`${s.is}${s.step ?? ""}`}>{what}</div></Glide></In>] : null}</Stay>;
}
