import { ExternalLink, Monitor } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { core } from "../lib/tazuna";
import { agoSaid, type SyncState } from "../lib/sync";
import { onMac, usd } from "../lib/types";
import { shortName, type Computers } from "../lib/computers";
import { Segmented, Switch, accentButton, quietButton } from "./Controls";
import { notYet } from "./Computers";
import { CopyMark, useCopy } from "./Copied";
import { Row, Section } from "./SettingsView";

// Settings > Sync: what all of the user's computers used, together. The web app opens in the browser, both show a number,
// done. Nothing is sent before that.
const THIS = onMac ? "this Mac" : "this PC";

export function SyncSettings() {
  const [st, setSt] = useState<SyncState | null>(null), [error, setError] = useState(""), [asked, setAsked] = useState(false), [sure, setSure] = useState(false);
  // the web app opens once by itself, for the click on Link
  const opens = useRef(false);
  const say = (what: string) => { setError(""); void core.sync({ do: what }).catch((e) => { setError(String(e)); setAsked(false); }); };
  useEffect(() => {
    const off = core.onSync((m) => {
      setAsked(false);
      setError(m.error ?? "");
      setSt((was) => (m.error && !m.computers && was ? { ...was, code: null, asks: null } : m));
      if (m.code && opens.current) { opens.current = false; void core.openLink(m.code.link).catch(() => {}); }
    });
    void off.then(() => say("look"));
    // (a code is good while it is shown)
    return () => { void off.then((f) => f()); void core.sync({ do: "stop" }).catch(() => {}); };
  }, []);
  if (!st) return error ? <p role="alert" className="text-[12.5px] text-bad">{error}</p> : null;
  const { code, asks } = st, all = st.computers ?? [], sum = (k: "plan" | "paid") => all.reduce((n, c) => n + c[k], 0);
  return (<>
    <Section title="Sync" note={st.on ? undefined : <>What all your computers used, in one place: here under Usage, and on {st.site}. Cost, tokens, model and hour are sent, sealed on {THIS} first. Never what you asked, nor in which folder.</>}>
      {!st.on && <div key={asks ? "asks" : code ? "code" : "none"} className="tz-fade">
        {asks ? (
          <div className="px-4 py-4">
            <div className="text-[13px] font-medium text-ink">{asks.name} wants to link {THIS}. Does it show this number?</div>
            <div role="status" className="my-3 font-mono text-[30px] leading-none tracking-[.04em] text-ink">{asks.number}</div>
            <p role="status" className="mb-3 text-[12px] leading-relaxed text-muted">{asks.same ? "Now say so in the browser too." : "The same number there: say so here, and in the browser too. Another one, or no browser of yours that asks: say that it is different."}</p>
            <div className="flex flex-wrap gap-2">{!asks.same && <button onClick={() => say("yes")} className={accentButton}>It is the same</button>}
              <button onClick={() => say("no")} className={quietButton}>It is different</button><button onClick={() => say("stop")} className={quietButton}>Stop</button></div>
          </div>
        ) : code ? <Code code={code} site={st.site} closed={!!st.closed} stop={() => say("stop")} />
          : <Row title={`Link ${THIS}`} note={st.ended || `Opens ${st.site} in your browser. A passkey signs you in: no email, no password.`}>
            <button onClick={() => { setAsked(true); opens.current = true; say("link"); }} disabled={asked} className={accentButton}>{asked ? "One moment" : `Link ${THIS}`}</button></Row>}
      </div>}
      {st.on && <Row title={`In the last 30 days your plans covered ${usd(sum("plan"))} and you paid ${usd(sum("paid"))}`} note={<>
        Sent {st.sent ? agoSaid(st.sent * 1000) : "not yet"}, sealed. What a plan covered is at API prices. Day by day it is under Usage.
        {st.trouble && <span role="status" className="mt-0.5 block text-warn">The last try did not get through: {st.trouble}. It is tried again by itself.</span>}</>}>
        <button onClick={() => { setAsked(true); say("send"); }} disabled={asked} className={quietButton}>{asked ? "Sending" : "Send now"}</button>
        <button onClick={() => void core.openLink(st.page!).catch(() => {})} className={`${quietButton} flex items-center gap-1.5`}>Open {st.site}<ExternalLink size={12} strokeWidth={1.5} aria-hidden="true" /></button></Row>}
    </Section>
    {error && <p role="alert" className="mt-2 text-[12.5px] text-bad">{error}</p>}
    {st.on && <Section title="Sync" label="Your computers">
      {all.map((c) => c.here && sure
        ? <Row key={c.id} title={`Unlink ${THIS}?`} note={`It sends no more, and forgets the others' numbers. What it sent stays on ${st.site} until you delete it there.`}>
          <button autoFocus onClick={() => { setSure(false); say("unlink"); }} className={`${quietButton} text-bad`}>Unlink</button><button onClick={() => setSure(false)} className={quietButton}>Keep</button></Row>
        : <Row key={c.id} title={<span className="flex items-center gap-2"><Monitor size={15} strokeWidth={1.5} className="text-muted" aria-hidden="true" />{c.name}{c.here && <span className="font-normal text-muted">{THIS}</span>}</span>}
          note={`${c.system}, tazuna ${c.version}. ${c.gone ? "Unlinked" : c.seen ? `Sent ${agoSaid(c.seen)}` : "Nothing sent yet"}`}>
          <span className="text-right text-[12px] tabular-nums leading-relaxed text-muted"><span className="block text-ink">{usd(c.plan)} covered</span>{usd(c.paid)} paid</span>
          {c.here && <button onClick={() => setSure(true)} className={quietButton}>Unlink</button>}</Row>)}
      <Row title="Another computer" note={`Install tazuna there and link it the same way: Settings, Sync, or /sync in the terminal. To unlink one that is not here, open ${st.site}.`} />
    </Section>}
    {st.on && <ChatsOf />}
  </>);
}

/** Each other computer's chats here, and this one's there: a yes of its own on each, apart from the usage above. */
function ChatsOf() {
  const [pcs, setPcs] = useState<Computers | null>(null);
  useEffect(() => { const off = core.onComputers(setPcs); void off.then(() => core.computers({ do: "look" }).catch(() => {})); return () => { void off.then((f) => f()); }; }, []);
  const others = pcs?.list.filter((c) => !c.here) ?? [];
  if (!others.length) return null;
  const say = (msg: Parameters<typeof core.computers>[0]) => void core.computers(msg).catch(() => {}), shown = others.some((c) => c.ours !== "off");
  return (
    <Section title="Sync" label={<>Chats<span className="mt-0.5 block text-[12px] font-normal leading-relaxed text-muted">A chat stays on its computer and runs there. You see it here live, sealed from end to end. Each computer says yes for itself.</span></>}>
      {others.map((c) => { const n = shortName(c.name); return [
        <Row key={`${c.id}:there`} title={`${n}'s chats here`} note={c.may === "asks" ? c.number ? <>Say yes on {n}. It shows this number too: <span role="status" className="font-mono text-[13px] tracking-[.04em] text-ink">{c.number}</span></> : <span role="status">{c.note || `Calling ${n}. tazuna has to be open there.`}</span>
          : c.may === "off" ? c.able ? c.note ? <span role="status" className="text-warn">{c.note}</span> : `Not shown. The yes comes from ${n}.` : `Not shown. ${notYet(c)}` : c.may === "read" ? `You can read them. To answer too, allow it on ${n}.` : "You can read and answer them, and start new ones."}>
          {c.may === "off" ? <button onClick={() => say({ do: "ask", id: c.id })} disabled={!c.able} className={accentButton}>Ask {n}</button>
            : <button onClick={() => say({ do: "leave", id: c.id })} className={quietButton}>{c.may === "asks" ? "Cancel" : "Stop showing them"}</button>}</Row>,
        <Row key={`${c.id}:here`} title={`${THIS[0].toUpperCase()}${THIS.slice(1)}'s chats on ${n}`} note={!c.known ? `${n} can't see them. Ask for them there: Settings, Sync.` : c.ours === "off" ? `${n} can't see them.` : c.ours === "read" ? `${n} can read them, and open the pages they made.` : `${n} can read and answer them, start new ones, and open the pages they made and what runs here.`}>
          {c.known && <Segmented label={`What ${n} may do with ${THIS}'s chats`} value={c.ours} onChange={(may) => say({ do: "ours", id: c.id, may })} options={[["off", "No"], ["read", "Read"], ["write", "Read and answer"]]} />}</Row>,
        // (more than the chats: a yes of its own, and only beside theirs)
        c.known && c.ours === "write" && c.ours_term != null && <Row key={`${c.id}:term`} title={`A terminal here for ${n}`} note={c.ours_term ? `${n} can run any command on ${THIS.replace("This", "this")}, as you.` : `Off. ${n} can ask for it, and you say yes here.`}>
          <Switch label={`A terminal here for ${n}`} on={c.ours_term} onChange={(on) => say({ do: "ours_term", id: c.id, on })} /></Row>]; })}
      {shown && <Row title="Reachable while tazuna is closed" note={`A small part of tazuna keeps running, for your own computers and phones. Without it, ${THIS}'s chats are there while tazuna is open.`}>
        <Switch label="Reachable while tazuna is closed" on={!!pcs?.closed} onChange={(on) => say({ do: "closed", on })} /></Row>}
    </Section>);
}

/** The web app is open in the browser; or its code, for a browser that is signed in elsewhere. */
function Code({ code, site, closed, stop }: { code: NonNullable<SyncState["code"]>; site: string; closed: boolean; stop: () => void }) {
  const [copied, copy] = useCopy("The link could not be copied.");
  return (
    <div className="px-4 py-4">
      <div className="text-[13px] font-medium text-ink">Go on in your browser</div>
      <p className="mt-0.5 text-[12px] leading-relaxed text-muted" role="status">{site} is open there and asks for your passkey{closed ? "" : ", or makes you an account"}.</p>
      {closed && <p className="mt-1.5 text-[12px] leading-relaxed text-warn">New accounts are not open to everyone yet. You need one, or an invitation.</p>}
      <p className="mt-3 text-[12px] leading-relaxed text-muted">Signed in on another computer or phone? Choose Link a computer there, and type
        <span className="mt-1 block select-text font-mono text-[17px] tracking-[.06em] text-ink">{code.code.slice(0, 4)} {code.code.slice(4)}</span></p>
      <div className="mt-3 flex flex-wrap gap-2"><button onClick={() => void core.openLink(code.link).catch(() => {})} className={quietButton}>Open it again</button>
        <button onClick={() => void copy(code.link)} className={`${quietButton} flex items-center gap-1.5`}><CopyMark done={copied === code.link} />Copy the link</button><button onClick={stop} className={quietButton}>Cancel</button></div>
    </div>
  );
}
