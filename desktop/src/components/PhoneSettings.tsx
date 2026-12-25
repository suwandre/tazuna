import { Check, Smartphone } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { core } from "../lib/tazuna";
import { qrPath, seenSaid, TAILSCALE, type PhoneState } from "../lib/phone";
import { onMac } from "../lib/types";
import { accentButton, quietButton, Segmented } from "./Controls";
import { CopyMark, useCopy } from "./Copied";
import { Row, Section, Switch } from "./SettingsView";

// Settings > Phone: this computer's conversations on a phone. Scan, compare a number, done; each phone can be taken off, and
// stops working at once. Nothing of it runs before the first code is shown.
const THIS = onMac ? "this Mac" : "this PC";

export function PhoneSettings() {
  const [st, setSt] = useState<PhoneState | null>(null), [error, setError] = useState(""), [asked, setAsked] = useState(false), [gone, setGone] = useState<string | null>(null);
  const now = useRef<PhoneState | null>(null);
  now.current = st;
  const say = (msg: Record<string, unknown>) => { setError(""); void core.phone(msg).catch((e) => setError(String(e))); };
  useEffect(() => {
    const off = core.onPhone((m) => {
      if (m.error) { setError(m.error); setAsked(false); return; }
      if ("phones" in m) { setSt(m); setAsked(false); }
    });
    void off.then(() => say({ do: "look" }));
    // a code is good while it is shown: closed, it is none any more
    return () => { void off.then((f) => f()); if (now.current?.code) void core.phone({ do: "pair_stop" }).catch(() => {}); void core.phone({ do: "leave" }).catch(() => {}); };
  }, []);
  // new conversations from a phone start on what they start on here
  const many = st?.phones.length ?? 0;
  useEffect(() => { if (many) core.phoneStart(); }, [many]);
  const pair = () => { setAsked(true); say({ do: "pair" }); };
  if (!st) return error ? <p role="alert" className="text-[12.5px] text-bad">{error}</p> : null;
  const asks = st.asks, code = st.code, offer = !asks && !code && !!st.offer;
  return (<>
    <Section title="Phone" note={many ? undefined : "Follow what runs here on your phone, answer its questions and start something new, from any network. It all still runs on this computer, and costs no more."}>
      <div key={asks ? "asks" : code ? "code" : offer ? "offer" : "none"} className="tz-fade">
        {asks ? (
          <div className="px-4 py-4" role="alertdialog" aria-label={`${asks.name} wants to connect`}>
            <div className="text-[13px] font-medium text-ink">Does {asks.name} show this number?</div>
            <div className="my-3 font-mono text-[30px] leading-none tracking-[.04em] text-ink">{asks.number}</div>
            <p className="mb-3 text-[12px] leading-relaxed text-muted">If it shows another one, somebody is in between: say no. Allowed, it can read your conversations here and write in them until you remove it.</p>
            <div className="flex gap-2"><button onClick={() => say({ do: "allow", phone: asks.id, yes: true })} className={accentButton}>Yes, allow it</button><button onClick={() => say({ do: "allow", phone: asks.id, yes: false })} className={quietButton}>No</button></div>
          </div>
        ) : code && !code.link && st.step ? <Steps now={st.step} stop={() => say({ do: "pair_stop" })} />
          : code ? <Code code={code} off={st.off} tail={st.way === "tailscale"} stop={() => say({ do: "pair_stop" })} />
          : offer ? (
          <div className="px-4 py-4" role="group" aria-label="Reachable while tazuna is closed?">
            <div className="text-[13px] font-medium text-ink">{st.phones.at(-1)?.name ?? "Your phone"} is connected. Should it reach {THIS} while tazuna is closed too?</div>
            <p className="mb-3 mt-1 text-[12px] leading-relaxed text-muted">A small part of tazuna keeps running then, for your phone alone. You can change it below.</p>
            <div className="flex gap-2"><button onClick={() => say({ do: "closed", on: true })} className={accentButton}>Yes, keep it reachable</button><button onClick={() => say({ do: "offer_no" })} className={quietButton}>Only while tazuna is open</button></div>
          </div>
        ) : <Row title={many ? "Connect another phone" : "Connect a phone"} note={st.relay ? "iPhone or Android. There is nothing to install from a store." : "iPhone or Android, through Tailscale: a free app for both."}>
            <button onClick={pair} disabled={asked} className={many ? quietButton : accentButton}>{asked ? "One moment" : "Show the code"}</button></Row>}
      </div>
    </Section>
    {error && <p role="alert" className="mt-2 text-[12.5px] text-bad">{error}</p>}
    {many > 0 && <Section title="Phone" label="Your phones">
      {st.phones.map((p) => gone === p.id
        ? <Row key={p.id} title={`Remove ${p.name}?`} note="It is cut off at once, and has to be connected again to come back.">
          <button autoFocus onClick={() => { setGone(null); say({ do: "remove", phone: p.id }); }} className={`${quietButton} text-bad`}>Remove</button><button onClick={() => setGone(null)} className={quietButton}>Keep</button></Row>
        : <Row key={p.id} title={<span className="flex items-center gap-2"><Smartphone size={15} strokeWidth={1.5} className="text-muted" aria-hidden="true" />{p.name}</span>}
          note={p.here ? <span className="flex items-center gap-1.5"><span className="size-1.5 rounded-full bg-live" />Connected</span> : `Used ${seenSaid(p.seen)}`}>
          <Segmented label={`What ${p.name} may do`} value={p.may} options={[["write", "Read and write"], ["read", "Only read"]]} onChange={(may) => say({ do: "may", phone: p.id, may })} />
          <button onClick={() => setGone(p.id)} className={quietButton}>Remove</button></Row>)}
    </Section>}
    {st.on && <Section title="Phone" label="Connection">
      <Row title="Goes through" note={<>{st.about}
        {st.off && !(code && st.step) ? <span role="status" className="mt-0.5 block text-warn">{st.off}</span> : st.off === "" ? <span role="status" className="mt-0.5 block">Connecting</span> : null}
        {!!st.still?.length && <span role="status" className="mt-0.5 block">{st.still.length > 1 ? `${st.still.slice(0, -1).join(", ")} and ${st.still.at(-1)} have` : `${st.still[0]} has`} not heard of this yet. {st.way === "tailscale" ? "The relay" : "The way through Tailscale"} stays open until {st.still.length > 1 ? "they have" : "it has"} opened tazuna once.</span>}</>}>
        {st.relay ? <Segmented label="Goes through" value={st.way ?? "relay"} options={[["relay", "Relay"], ["tailscale", "Tailscale"]]} onChange={(way) => say({ do: "way", way })} /> : <span className="text-[12.5px] text-ink">Tailscale</span>}
      </Row>
      <Row title="Reachable while tazuna is closed" note="A small part of tazuna keeps running, for your phone alone."><Switch label="Reachable while tazuna is closed" on={!!st.closed} onChange={(on) => say({ do: "closed", on })} /></Row>
      <Row title={`Keep ${THIS} awake while plugged in`} note={onMac ? "Asleep, it cannot be reached. With its lid closed a Mac sleeps all the same." : "Asleep, it cannot be reached."}><Switch label={`Keep ${THIS} awake while plugged in`} on={!!st.awake} onChange={(on) => say({ do: "awake", on })} /></Row>
    </Section>}
  </>);
}

/** What has to be there before a first phone can come through Tailscale: the step it is stuck at, what is done, what comes
 *  after. The computer looks again every few seconds, so the code takes its place by itself. */
function Steps({ now, stop }: { now: number; stop: () => void }) {
  return (
    <div className="px-4 py-4">
      <div className="text-[13px] font-medium text-ink">First, set up Tailscale</div>
      <p className="mt-0.5 text-[12px] leading-relaxed text-muted">A free app: your phone and {THIS} in one private network. The code comes by itself after that.</p>
      <ol className="mb-3.5 mt-3 flex flex-col gap-2.5">
        {TAILSCALE.map((s, i) => {
          const done = i + 1 < now, here = i + 1 === now;
          return (
            <li key={s.say} aria-current={here ? "step" : undefined} className={`flex items-start gap-2.5 text-[12.5px] leading-[20px] ${here ? "text-ink" : "text-muted"}`}>
              <span className={`grid size-5 flex-none place-items-center rounded-full text-[11px] font-medium tabular-nums ${here ? "bg-accent text-on-accent" : done ? "text-ok" : "border border-line-strong"}`}>{done ? <Check size={14} strokeWidth={2} aria-label="Done" /> : i + 1}</span>
              <span className="min-w-0 max-w-[430px]">{s.say}</span>
              {here && s.url && <button onClick={() => void core.openLink(s.url!).catch(() => {})} title={s.url} className={`${quietButton} -my-1 ml-auto flex-none`}>{s.at}</button>}
            </li>
          );
        })}
      </ol>
      <div className="flex items-center gap-3"><button onClick={stop} className={quietButton}>Cancel</button><span role="status" className="text-[12px] text-muted">Looking again every few seconds</span></div>
    </div>
  );
}

/** The picture to scan, and the same as a code to type or a link to copy. (A link with `w` leads by the relay's site to this
 * computer, which that site cannot find by a typed code.) */
function Code({ code, off, tail, stop }: { code: NonNullable<PhoneState["code"]>; off?: string | null; tail: boolean; stop: () => void }) {
  const [copied, copy] = useCopy("The link could not be copied. Scan the picture instead."), size = (code.qr?.length ?? 33) + 4, site = code.link && new URL(code.link).host;
  return (
    <div className="flex flex-wrap items-center gap-x-5 gap-y-3 px-4 py-4">
      {/* (dark on light in both themes: some cameras read no other) */}
      <div className="flex-none rounded-lg bg-white p-1 shadow-[inset_0_0_0_1px_#0002]">
        {code.qr ? <svg role="img" aria-label="The code to scan" viewBox={`0 0 ${size} ${size}`} shapeRendering="crispEdges" className="block size-[164px]"><path d={qrPath(code.qr)} fill="#16140f" /></svg> : <div className={`size-[164px] rounded-md bg-[#efebe3] ${off ? "" : "animate-pulse motion-reduce:animate-none"}`} />}
      </div>
      <div className="min-w-[200px] flex-1">
        <div className="text-[13px] font-medium text-ink">{code.link ? "Scan this with your phone's camera" : off ? "There is no code yet" : "One moment"}</div>
        {(code.link || !off) && <p className="mt-0.5 text-[12px] leading-relaxed text-muted" role="status">{code.link ? "It works once, for 10 minutes, while this page is open." : code.wait}</p>}
        {/* (without it the phone's browser only says that it cannot open the page) */}
        {code.link && tail && <p className="mt-1.5 text-[12px] leading-relaxed text-warn">Your phone needs Tailscale switched on, or the page does not open.</p>}
        {code.link && !code.link.includes("&w=") && <p className="mt-3 text-[12px] leading-relaxed text-muted">If your phone asks for a code:<span className="mt-1 block select-text font-mono text-[17px] tracking-[.06em] text-ink">{code.code.slice(0, 4)} {code.code.slice(4)}</span><span className="block select-text">{site}</span></p>}
        {off ? <p role="status" className="mt-2 text-[12px] text-warn">{off}</p> : null}
        <div className="mt-3 flex gap-2">{code.link && <button onClick={() => void copy(code.link!)} className={`${quietButton} flex items-center gap-1.5`}><CopyMark done={copied === code.link} />Copy the link</button>}<button onClick={stop} className={quietButton}>Cancel</button></div>
      </div>
    </div>
  );
}
