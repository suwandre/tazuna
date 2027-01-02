// The first screen: what waits for you, what works, what was; how much is left; and a box to begin something.
import { useContext, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { ChatsCtx, titled } from "../src/lib/chats";
import { creditState, goesOnAt, items, withLive, type Item } from "../src/lib/health";
import { usd } from "../src/lib/types";
import type { SearchHit } from "../src/lib/tazuna";
import { app, sameTalk, useApp, type Brief, type Home as Data } from "./app";
import { WaitCard } from "./ask";
import { Away, clock, Composer, daysAgo, doing, folderOf, Icon, Mark, ModelChip, Parts, Ring, when } from "./bits";
import { In, Stay, Swap } from "./move";

/** The accounts as the usage page of the window reads them: Claude's windows first, then each provider's credit. */
export function accountsOf(h: Data | null): { claude: Item[]; others: Item[]; credit: number | null } {
  if (!h) return { claude: [], others: [], credit: null };
  const l = h.limits, acc = withLive(h.accounts ?? null, (h.read ?? 0) * 1000, l && { limits: l.used, limits_at: l.at, limits_reset: l.reset });
  const all = items(acc, { plan5h: l?.used[0] ?? null, planWeek: l?.used[1] ?? null, resetAt: l?.reset }), untracked = new Set(h.accounts?.untracked ?? []);
  const money = (h.accounts?.credits ?? []).filter((c) => !untracked.has(c.provider)).map((c) => creditState(c).usd).filter((d): d is number => d != null);
  return { claude: all.filter((i) => i.provider === "Claude"), others: all.filter((i) => i.provider !== "Claude" && !untracked.has(i.provider)), credit: money.length ? money.reduce((a, b) => a + b, 0) : null };
}
export const Bar = ({ n, w }: { n: number; w?: number }) => <span className={`bar ${n >= 90 ? "hi" : ""}`} style={w ? { width: w } : undefined}><i style={{ width: `${Math.min(100, n)}%` }} /></span>;

function Gauge({ h }: { h: Data | null }) {
  const { claude, others, credit } = accountsOf(h), at = (l: string) => claude.find((i) => i.label === l), five = at("5 hours"), week = at("Week");
  // no Claude plan here: the fullest of the other plans
  const rest = five ? [] : others.filter((i) => i.pct != null).sort((a, b) => b.pct! - a.pct!).slice(0, 1);
  const parts: [string, number][] = [...(five ? [["5 h", Math.round(five.pct!)] as [string, number]] : []), ...(week ? [["Week", Math.round(week.pct!)] as [string, number]] : []), ...rest.map((i) => [i.provider, Math.round(i.pct!)] as [string, number])];
  if (!parts.length && credit == null) return null;
  return (
    <button className="gz" onClick={() => app.set({ sheet: { is: "use" } })} aria-label={`Usage: ${[...parts.map(([k, n]) => `${k} ${n}% used`), credit != null && `${usd(credit)} of API credit left`].filter(Boolean).join(", ")}`}>
      {parts.map(([k, n]) => <span key={k}>{k} <Bar n={n} w={34} /><b><Swap>{`${n}%`}</Swap></b></span>)}
      {credit != null && <span className="end">API <b><Swap>{usd(credit)}</Swap></b></span>}
    </button>
  );
}

export const openTalk = (c: string, dir: string | null) => app.go({ page: "talk", c, dir }, "in");
/** Claude waits until the plan has room again. */
export const pausedSaid = (p: { until: number }) => `Paused, goes on ${goesOnAt(p.until * 1000)}`;
export const nowSaid = (b: Brief) => (b.stopping ? "Stopping" : b.paused ? pausedSaid(b.paused) : b.doing ? doing(b.doing.name, b.doing.input, b.dir) : b.said || "Thinking");

const Line = ({ title, at, works, children, open }: { title: string; at: string; works?: boolean; children: ReactNode; open: () => void }) => (
  <button className="row" onClick={open}><span className="t">{works && <Ring />}<span className="cut">{title}</span><time>{at}</time></span><span className="l cut">{children}</span></button>
);
const words = (t: string) => t.replace(/[#*_`>]+/g, "").replace(/\s+/g, " ").trim();

export function Home() {
  const a = useApp(), h = a.home, off = a.state === "off", scroll = useRef<HTMLDivElement>(null), [on, setOn] = useState(false);
  useLayoutEffect(() => { const e = scroll.current!; e.scrollTop = a.scrolled; setOn(e.scrollTop > 2); }, []);
  const known = useContext(ChatsCtx), named = (b: Brief) => titled(b.title, known) || "New conversation";
  const running = h?.running ?? [], asks = (b: Brief) => !!b.asking && !a.answered.has(b.asking.id);
  const waits = off ? [] : running.filter(asks), works = running.filter((b) => b.busy && (off || !asks(b))), taken = [...waits, ...works];
  // an idle one that is open somewhere says its last words; the others only where they worked
  const idle = running.filter((b) => !b.busy && !asks(b));
  const rows = (h?.list ?? []).filter((r) => !taken.some((b) => r.ids.some((i) => sameTalk(b, i)))).map((r) => ({ ...r, b: idle.find((b) => r.ids.some((i) => sameTalk(b, i))) }));
  const fresh = idle.filter((b) => b.last && !rows.some((r) => r.b === b));
  const days = [["Today", 0, 0], ["Yesterday", 1, 1], ["This week", 2, 6], ["Earlier", 7, Infinity]] as const, now = Date.now();
  const list: ReactNode[] = [];
  if (off || a.why) list.push(<In key="away" way="grow"><Away /></In>);
  const queued = a.queue.filter((w) => w.pc === a.pc?.id).length;
  if (queued || a.unaddressed.length) list.push(<In key="outbox" way="grow"><Line title="Outbox" at="" open={() => a.set({ sheet: { is: "outbox" } })}>
    <Parts of={[queued > 0 && `${queued} for ${a.pc?.name}`, a.unaddressed.length > 0 && `${a.unaddressed.length} to recover`]} /></Line></In>);
  if (waits.length) list.push(<In key="h:waits" way="grow"><h2>Waits for you <b><Swap>{`${waits.length}`}</Swap></b></h2></In>);
  for (const b of waits) list.push(<In key={`w:${b.asking!.id}`} way="grow"><WaitCard b={b} title={named(b)} folder={folderOf(b.dir)} readOnly={a.readOnly} open={() => openTalk(b.id ?? b.of!, b.dir)} /></In>);
  if (works.length) list.push(<In key="h:works" way="grow"><h2>{off ? "At work when it was last heard" : "Working"}</h2></In>);
  for (const b of works) list.push(<In key={`b:${b.of ?? b.ids[0]}`} way="grow"><Line title={named(b)} at={off ? "" : "now"} works={!off && !b.paused} open={() => openTalk(b.id ?? b.of!, b.dir)}>{off ? folderOf(b.dir) : <span className={b.paused ? "" : "live"}>{words(nowSaid(b))}</span>}</Line></In>);
  for (const [name, from, to] of days) {
    const mine = rows.filter((r) => { const n = Math.max(0, daysAgo(r.at * 1000, now)); return n >= from && n <= to; }), first = name === "Today" ? fresh : [];
    if (!mine.length && !first.length) continue;
    list.push(<In key={`h:${name}`} way="grow"><h2>{name}</h2></In>);
    for (const b of first) list.push(<In key={`b:${b.of ?? b.ids[0]}`} way="grow"><Line title={named(b)} at={b.ended_at ? clock(b.ended_at) : ""} open={() => openTalk(b.id ?? b.of!, b.dir)}><Parts of={[folderOf(b.dir), b.said && words(b.said)]} /></Line></In>);
    for (const r of mine) list.push(<In key={`b:${r.b?.of ?? r.ids[0]}`} way="grow"><Line title={r.title} at={when(r.at * 1000, now)} open={() => openTalk(r.id, r.dir)}><Parts of={[folderOf(r.dir), r.b?.said && words(r.b.said)]} /></Line></In>);
  }
  const start = a.starts();
  return (<>
    <header className={on ? "on" : ""}>
      <button className="pc" onClick={() => a.set({ sheet: { is: "pc" } })}><Mark size={26} /><span className="cut">{h?.pc ?? a.pc?.name}</span><span className={`dot ${a.state}`} aria-label={a.state === "on" ? "connected" : a.state === "off" ? "out of reach" : "connecting"} /><Icon n="down" size={16} w={2} /></button>
      <span className="gap" />
      <button className="ib" aria-label="Search" disabled={off} onClick={() => a.go({ page: "search" }, "in")}><Icon n="search" size={21} /></button>
    </header>
    <div className="scroll" ref={scroll} onScroll={(e) => { if (!scroll.current) return; a.scrolled = e.currentTarget.scrollTop; setOn(a.scrolled > 2); }}>
      <Gauge h={h} />
      <Stay>{list}</Stay>
      {!list.length && <p className="empty">{h ? "Nothing here yet. What you ask below runs on your computer, and its window shows it too." : "Connecting to your computer"}</p>}
      <div className="end-room" />
    </div>
    <Composer c="" ph={off ? "Write now, it goes when it is back" : "Ask, or start something"} onSend={(t) => a.send(t)}
      chips={<><button className="chip" onClick={() => a.set({ sheet: { is: "place" } })}><Icon n={a.place ? "folder" : "chat"} size={16} /><Swap className="cut">{folderOf(a.place)}</Swap></button><ModelChip model={start?.model} effort={start?.effort} /></>} />
  </>);
}

export function Search() {
  const a = useApp(), [q, setQ] = useState(""), [hits, setHits] = useState<SearchHit[] | null>(null), late = useRef<ReturnType<typeof setTimeout>>(undefined), asked = useRef("");
  const type = (v: string) => {
    setQ(v);
    clearTimeout(late.current);
    asked.current = v.trim();
    if (!v.trim()) return setHits(null);
    late.current = setTimeout(() => a.search(v.trim()).then((r) => { if (asked.current === v.trim()) setHits(r); }, (e) => a.say((e as Error).message)), 220);
  };
  return (<>
    <header className="on"><button className="ib" aria-label="Back" onClick={() => a.back()}><Icon n="back" size={24} /></button>
      <input className="find" type="search" enterKeyHint="search" autoFocus placeholder="Search what was said" aria-label="Search what was said" value={q} onChange={(e) => type(e.currentTarget.value)} /></header>
    <div className="scroll">
      {hits?.map((r) => <Line key={r.id} title={r.title} at={when(r.at * 1000)} open={() => openTalk(r.id, r.dir)}><Parts of={[folderOf(r.dir), found(words(r.snippet), q)]} /></Line>)}
      {hits && !hits.length && <p className="empty">Nothing with these words.</p>}
    </div>
  </>);
}
function found(t: string, q: string): ReactNode {
  const i = t.toLowerCase().indexOf(q.trim().toLowerCase());
  return i < 0 ? t : <>{i > 24 ? "…" : ""}{t.slice(Math.max(0, i - 24), i)}<b>{t.slice(i, i + q.trim().length)}</b>{t.slice(i + q.trim().length)}</>;
}
