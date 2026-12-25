// The computers that send their numbers here, and how one is linked.
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { app } from "../numbers.ts";
import { readCode, type Linking } from "./account.ts";
import { Tiles } from "./charts.tsx";
import { ago, older, sample, sum, usd, type Data } from "./data.ts";
import { Sure, Wrong, useDoing, type Acts } from "./parts.tsx";

/** Links a computer: the word to send there, its code, then a number that both show. The number is drawn from the keys of both, so nobody in between can fake it as long as both sides are asked.
 *  `code`: tazuna opened this page with it. */
export function Link({ code, acts, done, close }: { code: string | null; acts: Acts; done: () => void; close?: () => void }) {
  const [typed, type] = useState(""), [met, setMet] = useState<Linking | null>(null), [sends, setSends] = useState(false), look = useDoing(), yes = useDoing(), now = useRef<Linking | null>(null), field = useRef<HTMLInputElement>(null), asks = useRef<HTMLElement>(null);
  now.current = met;
  const back = (why = "") => { now.current = null; setMet(null); type(""); look.setWrong(why); };
  const go = (c: string) => void look.run(async () => { try { setMet(await acts.meet(c, back)); } catch (e) { type(""); throw e; } });
  useEffect(() => { if (code) go(code); else if (matchMedia("(hover: hover)").matches) field.current?.focus({ preventScroll: true }); return () => now.current?.close(); }, []);
  // (the question has the focus, not its answer: an enter pressed for something else must not say yes)
  useLayoutEffect(() => { if (met) asks.current?.focus({ preventScroll: true }); }, [met]);
  const put = (t: string) => { const c = t.toUpperCase().replace(/[^A-Z0-9]/g, "").slice(0, 8); type(c.length > 4 ? `${c.slice(0, 4)} ${c.slice(4)}` : c); look.setWrong(""); if (c.length === 8) { const whole = readCode(c); if (whole) go(whole); else look.setWrong("That is not a code of tazuna's. It has no 0, 1, I or O."); } };
  if (sends) return <div class="link"><p role="status"><i class="wait" /> Linked. It is sending what it has so far.</p><Wrong>{yes.wrong}</Wrong></div>;
  return <div class="link"><ol>
    <li class={met || look.busy ? "ok" : "now"}><b>{met ? "Your computer has answered" : "Send this in tazuna, on the computer you want to link"}</b><code>/sync</code><p class="sub">{met ? "It asks you the same. Press y there, or the button in the desktop app." : "Or in the desktop app: Settings, then Sync."}</p></li>
    {met ? <li class="now"><b ref={asks} tabIndex={-1}>Does your tazuna show the same number?</b><p class="code" aria-label={met.number}>{[...met.number].map((c, i) => c === " " ? <i key={i} /> : <span key={i} style={{ animationDelay: `${i * 45}ms` }}>{c}</span>)}</p>
      {yes.busy ? <p class="sub waits" role="status"><i class="wait" /> Now say so in tazuna too.</p> : <p class="btns"><button class="btn main" type="button" onClick={() => void yes.run(async () => { const id = await met.yes().catch((e) => { if (met.there()) throw e; back((e as Error).message); return null; }); if (!id) return; now.current = null; setSends(true); await acts.linked(id); done(); })}>It is the same</button><button class="btn quiet" type="button" onClick={() => { met.close(); back("Nothing was linked. Somebody may sit between this page and that computer: try it in another network."); }}>It is different</button></p>}<Wrong>{yes.wrong}</Wrong></li>
      : <li class={look.busy ? "now" : ""}><label><b>Then type the code it shows</b><input ref={field} value={typed || (look.busy && code ? `${code.slice(0, 4)} ${code.slice(4)}` : "")} placeholder="K7QF 2M9X" aria-invalid={!!look.wrong} autocomplete="off" autocapitalize="characters" spellcheck={false} readOnly={look.busy} onInput={(e) => put(e.currentTarget.value)} /></label>
        {look.wrong ? <Wrong>{look.wrong}</Wrong> : <p class="sub" role="status">{look.busy ? <><i class="wait" /> Looking for it</> : "Is it on this computer? Then press enter there: tazuna opens this page with the code."}</p>}
        {close && <p class="btns"><button class="btn quiet" type="button" onClick={close}>Cancel</button></p>}</li>}
  </ol></div>;
}

export function Computers({ d, acts, code }: { d: Data; acts: Acts; code: string | null }) {
  const on = d.computers.filter((c) => !c.gone), [open, setOpen] = useState(!on.length || !!code), days = useMemo(() => d.computers.map((c) => sum(d, "30", c.c)), [d]), most = Math.max(0.01, ...days.flatMap((s) => s.bars.map((b) => b.plan + b.paid)));
  return <><div class="lead"><div><h1 class="said mid" aria-live="polite">{on.length === 0 ? "No computer sends its numbers here." : on.length === 1 ? "One computer sends its numbers here." : `${["", "", "Two", "Three", "Four", "Five"][on.length] ?? on.length} computers send their numbers here.`}</h1><p class="note">Each one seals them before they leave. Unlink one and it stops at once; its numbers stay until you delete them.</p></div>{!open && <button class="btn main" type="button" onClick={() => setOpen(true)}>Link a computer</button>}</div>
    {open && <Link code={code} acts={acts} done={() => setOpen(false)} close={on.length ? () => setOpen(false) : undefined} />}
    {d.computers.length > 0 && <ul class="computers">{d.computers.map((c, i) => <li key={c.c} class={c.gone ? "gone" : ""}><div><b><a href={`#usage/30/${c.c}`} aria-label={`${c.name}, its usage`}>{c.name}</a></b><p class="sub">{c.system}{c.system && ", "}tazuna {c.version}</p>{!c.gone && c.version && older(c.version, app) && <p class="sub old">Update ready: {app}</p>}</div>
      <svg class="month" viewBox="0 0 239 40" aria-label={`${usd(days[i].plan + days[i].paid)} in thirty days`} role="img">{days[i].bars.map((b, k) => { const h = Math.max(1.5, ((b.plan + b.paid) / most) * 38); return <rect key={k} x={k * 8} y={40 - h} width={6} height={h} rx={1} />; })}</svg>
      <div class="money"><b>{usd(days[i].plan + days[i].paid)}</b><p class="sub">in 30 days</p></div><p class="sub sent">{c.gone ? <>Unlinked<br />Sends nothing</> : <><i class={c.ago !== null && c.ago < 180 ? "beat" : "beat off"} />{c.ago === null ? "Nothing sent yet" : `Sent ${ago(c.ago)}`}<br /><span>Linked {c.linked === "today" ? "today" : `on ${c.linked}`}</span></>}</p>
      {c.gone ? <Sure key="d" word="Delete its numbers" ask="Gone for good." yes="Delete" during="Deleting" on={() => acts.forget(c)} /> : <Sure key="u" word="Unlink" ask="Stop sending?" yes="Unlink" during="Unlinking" on={() => acts.unlink(c)} />}</li>)}</ul>}</>;
}
/** Before the first computer is linked: what to do, and what comes of it. */
export function First({ code: given, acts }: { code: string | null; acts: Acts }) {
  // (it is used up as soon as it is tried)
  const [code] = useState(given), bars = useMemo(() => sum(sample(), "30", null).bars, []);
  return <><h1 class="said mid">{code ? "Link your first computer." : "Nothing here yet. Link the computer you work on."}</h1><p class="note">It sends what it has used so far, sealed, and from then on whatever is new.</p><Link code={code} acts={acts} done={() => (location.hash = "#usage")} /><p class="note get">No tazuna on it yet? <a href="../index.html">Get it first</a>.</p>
    <div class="ghost" aria-hidden="true" inert><p class="sub">What you will see here (these numbers are made up)</p><Tiles bars={bars} every={5} /></div></>;
}
