import { render } from "preact";
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { RIBBON, silk, type View } from "../silk.ts";
import { Ridges, Tiles, calm, useGo } from "./charts.tsx";
import { ago, change, long, many, mine, month, older, sample, sum, usd, type Computer, type Data, type Range } from "./data.ts";

const Mark = () => <svg class="mark" viewBox="0 0 16 16" aria-hidden="true"><path d="M5.5 5h3V4h3v1h-3v1h-3zM5.5 7h3v1h-3zM4.5 9h4v1h-4zM9.5 6h1v6h-4v-1h3z" /></svg>;
const Key = () => <svg class="glyph" viewBox="0 0 20 20" aria-hidden="true"><circle cx="7.6" cy="6" r="3" /><path d="M2.2 16.4c.2-3 2.4-5 5.4-5 1.1 0 2 .2 2.9.7" /><circle cx="14.8" cy="9.6" r="2.5" /><path d="M14.8 12.1v5.7l1.7-1.5-1.2-1.2 1.2-1.3" /></svg>;
const Look = () => <button class="look" type="button" aria-label="Switch between dark and light" onClick={() => { const r = document.documentElement; if (r.dataset.look) delete r.dataset.look; else r.dataset.look = "light"; try { localStorage.setItem("look", r.dataset.look ?? "dark"); } catch { /* not kept then */ } }}><svg viewBox="0 0 20 20" aria-hidden="true"><circle cx="10" cy="10" r="6.25" /><path d="M10 3.75a6.25 6.25 0 0 1 0 12.5z" /></svg></button>;

/** One of a few, with the ground that slides to the chosen one. */
function Pick<T extends string>({ of, value, on, label, kind = "" }: { of: [T, string][]; value: T; on: (v: T) => void; label: string; kind?: string }) {
  const ref = useRef<HTMLDivElement>(null), [box, set] = useState([0, 0]), lay = () => { const b = ref.current?.querySelector<HTMLElement>("[aria-checked=true]"); const row = ref.current!; if (b) { set([b.offsetLeft, b.offsetWidth]); if (row.scrollWidth > row.clientWidth) row.scrollTo({ left: b.offsetLeft - (row.clientWidth - b.offsetWidth) / 2, behavior: calm.matches ? "auto" : "smooth" }); } };
  useLayoutEffect(lay, [value, of.length]); useEffect(() => { const o = new ResizeObserver(lay); o.observe(ref.current!); return () => o.disconnect(); }, []);
  return <div class={`tabs ${kind}`} role="radiogroup" aria-label={label} ref={ref} onKeyDown={(e) => { const d = { ArrowRight: 1, ArrowLeft: -1 }[e.key]; if (!d) return; e.preventDefault(); const i = (of.findIndex(([v]) => v === value) + d + of.length) % of.length; on(of[i][0]); ref.current!.querySelectorAll("button")[i].focus(); }}>
    <span class="on" style={{ width: box[1], transform: `translateX(${box[0]}px)` }} />{of.map(([v, w]) => <button key={v} type="button" role="radio" aria-checked={v === value} tabIndex={v === value ? 0 : -1} onClick={() => on(v)}>{w}</button>)}
  </div>;
}
/** Asks where it is pressed, before something that cannot be taken back. The way out has the focus, so a second Enter does no harm. */
function Sure({ word, ask, yes, kind = "quiet", on }: { word: string; ask: string; yes: string; kind?: string; on: () => void }) {
  const [open, set] = useState(false), first = useRef<HTMLButtonElement>(null), was = useRef(false), shut = () => set(false);
  useLayoutEffect(() => { if (open || was.current) first.current?.focus({ preventScroll: true }); was.current = open; }, [open]);
  if (!open) return <button class={`btn ${kind}`} type="button" ref={first} onClick={() => set(true)}>{word}</button>;
  return <span class="sure" onKeyDown={(e) => { if (e.key === "Escape") shut(); }}><span>{ask}</span><button class="btn bad" type="button" onClick={() => { shut(); on(); }}>{yes}</button><button class="btn quiet" type="button" ref={first} onClick={shut}>Keep it</button></span>;
}
const Switch = ({ on, set, label }: { on: boolean; set: (v: boolean) => void; label: string }) => <button class="switch" type="button" role="switch" aria-checked={on} aria-label={label} onClick={() => set(!on)}><i /></button>;

/** What the usage page shows is in its address, so a reload, the way back and a link from another page find it. */
let last: [Range, string] = ["30", "all"]; const where = (): [Range, string] => { const [, a, b] = location.hash.split("/"); return a ? [(["7", "30", "12"].includes(a) ? a : "30") as Range, b ?? "all"] : last; };
function Usage({ d }: { d: Data }) {
  const [[range, only], pick] = useState(where), setRange = (v: Range) => pick([v, only]), setOnly = (v: string) => pick([range, v]), one = d.computers.some((c) => String(c.c) === only) ? +only : null, [table, setTable] = useState(false), s = useMemo(() => sum(d, range, one), [d, range, one]), more = useMemo(() => change(d, range, one), [d, range, one]);
  useEffect(() => { last = [range, only]; history.replaceState(null, "", `#usage/${range}${one === null ? "" : `/${one}`}`); }, [range, one]); useEffect(() => { const f = () => pick(where()); addEventListener("hashchange", f); return () => removeEventListener("hashchange", f); }, []);
  const [plan, paid, fresh, cached, out] = useGo([s.plan, s.paid, s.fresh, s.cached, s.out]), all = Math.max(1, fresh + cached + out), head = s.models.slice(0, 6), rest = s.models.slice(6), most = Math.max(0.01, ...s.models.map((m) => m.usd)), when = { 7: "In the last seven days", 30: "In the last thirty days", 12: "In the last twelve months" }[range];
  const sizes = useGo([...head, ...Array(6 - head.length).fill({ usd: 0 })].map((m) => m.usd / most));
  const tokens = <section><h2>Tokens</h2><p class="big">{s.n ? Math.round((cached / all) * 100) : 0}% <span>of {many(s.n ? all : 0)} came from the cache</span></p><span class="split" role="img" aria-label={`Cache ${many(s.cached)}, new input ${many(s.fresh)}, written ${many(s.out)}`}><i style={{ flexGrow: s.cached }} /><i style={{ flexGrow: s.fresh }} /><i style={{ flexGrow: s.out }} /></span><p class="three"><span><i />Cache {many(cached)}</span><span><i />New input {many(fresh)}</span><span><i />Written {many(out)}</span></p></section>;
  return <>
    <div class="over"><Pick kind="seg" label="How far back" value={range} on={setRange} of={[["7", "7 days"], ["30", "30 days"], ["12", "12 months"]]} />{d.computers.length > 1 && <Pick kind="seg" label="Computer" value={one === null ? "all" : only} on={setOnly} of={[["all", "All computers"], ...d.computers.map((c) => [String(c.c), c.name] as [string, string])]} />}</div>
    <h1 class="said">{when} your plans covered <span class="sum"><i class="key plan" />{usd(plan)}</span> and you paid <span class="sum"><i class="key paid" />{usd(paid)}</span>.</h1>
    <p class="note">{more && <><b>{more}.</b> </>}Both at the providers' API prices; a plan costs what it costs, however much of this it covers.</p>
    <Tiles bars={s.bars} every={5}><button class="as" type="button" aria-expanded={table} onClick={() => setTable(!table)}>{table ? "Hide the table" : "Show as a table"}</button></Tiles>
    {table && <div class="table"><table><thead><tr><th>{range === "12" ? "Month" : "Day"}</th><th>Covered by plans</th><th>Paid</th><th>Replies</th></tr></thead><tbody>{[...s.bars].reverse().map((b) => <tr key={b.from}><td>{range === "12" ? month(b.from) : long(b.from)}</td><td>{usd(b.plan)}</td><td>{usd(b.paid)}</td><td>{b.n}</td></tr>)}</tbody></table></div>}
    <div class="two">
      <div class="col"><section><h2>When it worked for you</h2><p class="sub">Replies by hour of the day, the newest in front.</p><Ridges rows={s.ridges} /></section>{d.plans.length > 0 && tokens}</div>
      <div class="col">
        {d.plans.length > 0 && <section><h2>Left on your plan</h2><ul class="left">{d.plans.map((p) => <li key={p.name}><span class="what">{p.name}</span><span class="n">{p.left}%</span><span class="bar"><i class="plan" style={{ width: `${p.left}%` }} /></span><span class="sub">Full again {p.resets}</span></li>)}</ul></section>}
        <section><h2>Models</h2><ul class="models">{head.map((m, i) => <li key={`${m.m}${m.paid}`}><span class="what">{d.models[m.m]}</span><span class="n">{m.usd ? usd(m.usd) : "free"}</span><span class="bar"><i class={m.paid ? "paid" : "plan"} style={{ width: `${Math.max(0.4, sizes[i] * 100)}%` }} /></span></li>)}{rest.length > 0 && <li class="rest"><span class="what">{rest.length} more</span><span class="n">{usd(rest.reduce((n, m) => n + m.usd, 0))}</span></li>}{!head.length && <li class="rest">Nothing in this time.</li>}</ul></section>
        {d.plans.length === 0 && tokens}
      </div>
    </div>
  </>;
}

/** Links a computer: the word to type there, then a number both show. The number is drawn from the two keys, so nobody in between can fake it. */
function Link({ done, close }: { done: () => void; close?: () => void }) {
  const [code, set] = useState(""); useEffect(() => { const t = setTimeout(() => set("4821"), 2600); return () => clearTimeout(t); }, []);
  return <div class="link"><ol>
    <li class={code ? "ok" : "now"}><b>Type this in tazuna, on the computer you want to link</b><code>/sync</code><p class="sub" role="status">{code ? "A computer has answered: MacBook Pro, macOS 27.3." : <><i class="wait" /> Waiting for it</>}</p></li>
    <li class={code ? "now" : "later"}><b>Compare the number</b>{code ? <><p class="code" aria-label="4 8 2 1">{[...code].map((c, i) => <span key={i} style={{ animationDelay: `${i * 45}ms` }}>{c}</span>)}</p><p class="sub">tazuna shows a number too. Is it the same one?</p><p class="btns"><button class="btn main" type="button" onClick={done}>It is the same</button><button class="btn quiet" type="button" onClick={() => { set(""); close?.(); }}>It is different</button></p></> : <p class="sub">It appears here and in tazuna.</p>}</li>
  </ol></div>;
}
function Computers({ d, set }: { d: Data; set: (c: Computer[]) => void }) {
  const on = d.computers.filter((c) => !c.gone), [open, setOpen] = useState(!on.length), days = useMemo(() => d.computers.map((c) => sum(d, "30", c.c)), [d]), most = Math.max(0.01, ...days.flatMap((s) => s.bars.map((b) => b.plan + b.paid))), put = (c: Computer, o: Partial<Computer>) => set(d.computers.map((x) => (x === c ? { ...x, ...o } : x)));
  return <><div class="lead"><div><h1 class="said mid" aria-live="polite">{on.length === 0 ? "No computer sends its numbers here yet." : on.length === 1 ? "One computer sends its numbers here." : `${["", "", "Two", "Three", "Four", "Five"][on.length] ?? on.length} computers send their numbers here.`}</h1><p class="note">Each one seals them before they leave. Unlink one and it stops at once; its numbers stay until you delete them.</p></div>{!open && <button class="btn main" type="button" onClick={() => setOpen(true)}>Link a computer</button>}</div>
    {open && <Link done={() => { setOpen(false); set([{ c: Math.max(0, ...d.computers.map((c) => c.c)) + 1, name: `New computer ${d.computers.length + 1}`, system: "macOS 27.3", version: "0.17.0", ago: 0, linked: "today" }, ...d.computers]); }} close={on.length ? () => setOpen(false) : undefined} />}
    {d.computers.length > 0 && <ul class="computers">{d.computers.map((c, i) => <li key={c.c} class={c.gone ? "gone" : ""}><div><b><a href={`#usage/30/${c.c}`} aria-label={`${c.name}, its usage`}>{c.name}</a></b><p class="sub">{c.system}, tazuna {c.version}</p>{!c.gone && older(c.version, "0.17.0") && <p class="sub old">Update ready: 0.17.0</p>}</div>
      <svg class="month" viewBox="0 0 239 40" aria-label={`${usd(days[i].plan + days[i].paid)} in thirty days`} role="img">{days[i].bars.map((b, k) => { const h = Math.max(1.5, ((b.plan + b.paid) / most) * 38); return <rect key={k} x={k * 8} y={40 - h} width={6} height={h} rx={1} />; })}</svg>
      <div class="money"><b>{usd(days[i].plan + days[i].paid)}</b><p class="sub">in 30 days</p></div><p class="sub sent">{c.gone ? <>Unlinked today<br />Sends nothing</> : <><i class={c.ago < 180 ? "beat" : "beat off"} />Sent {ago(c.ago)}<br /><span>Linked {c.linked === "today" ? "today" : `on ${c.linked}`}</span></>}</p>
      {c.gone ? <Sure key="d" word="Delete its numbers" ask="Gone for good." yes="Delete" on={() => set(d.computers.filter((x) => x !== c))} /> : <Sure key="u" word="Unlink" ask="Stop sending?" yes="Unlink" on={() => put(c, { gone: true })} />}</li>)}</ul>}</>;
}

const SETTINGS: [string, string[]][] = [["Model", ["Opus 5.6", "Opus 5.6", "Opus 5.6"]], ["Effort", ["Low", "Low", "Low"]], ["Asks before", ["Shell commands", "Shell commands", "Everything"]], ["Helper model", ["Haiku 5.5", "Haiku 5.5", "Haiku 5.5"]], ["Look", ["As the system", "Dark", "Dark"]], ["Spending limit", ["$20 a day", "$20 a day", "$20 a day"]]];
/** One setting across the computers: where neighbours agree they share a cell, so what differs is what you see. */
function Matrix({ names }: { names: string[] }) {
  const [rows, set] = useState(SETTINGS.map(([k, v]) => [k, names.map((_, i) => v[i % 3])] as [string, string[]]));
  const often = (v: string[]) => [...v].sort((a, b) => v.filter((x) => x === b).length - v.filter((x) => x === a).length)[0], fix = (k: string, v: string[]) => !v.every((x) => x === v[0]) && <button class="btn quiet" type="button" onClick={() => set(rows.map((r) => (r[0] === k ? [k, v.map(() => often(v))] : r)))}>{often(v)} everywhere</button>;
  return <><ul class="switches tight">{rows.map(([k, v]) => <li key={k}><div><b>{k}</b>{[...new Set(v)].map((x) => <p key={x} class="sub"><span class={x === often(v) ? "" : "odd"}>{x}</span>{new Set(v).size > 1 && ` on ${names.filter((_, i) => v[i] === x).join(" and ")}`}</p>)}</div>{fix(k, v)}</li>)}</ul>
  <div class="table"><table class="matrix"><thead><tr><th>Setting</th>{names.map((c) => <th key={c}>{c}</th>)}<th /></tr></thead><tbody>{rows.map(([k, v]) => { const runs: [string, number][] = []; for (const x of v) runs.at(-1)?.[0] === x ? runs.at(-1)![1]++ : runs.push([x, 1]);
    return <tr key={k}><th scope="row">{k}</th>{runs.map(([x, w], i) => <td key={i} colSpan={w}><span class={x === often(v) ? "val" : "val odd"}>{x}</span></td>)}<td class="do">{fix(k, v)}</td></tr>; })}</tbody></table></div></>;
}
/** The same record twice: as you read it, and as the server has it. Sealed here and now, with the browser's own AES. */
function Sealed() {
  const [cut, setCut] = useState(""), text = `{ "hour": "2026-12-24 21:00",\n  "computer": "MacBook Pro",\n  "model": "Opus 5.6",\n  "covered": 3.18,\n  "new": 48210, "cache": 1204388,\n  "written": 9127, "replies": 4 }`;
  useEffect(() => { void (async () => { const k = await crypto.subtle.generateKey({ name: "AES-GCM", length: 256 }, false, ["encrypt"]), b = new Uint8Array(await crypto.subtle.encrypt({ name: "AES-GCM", iv: crypto.getRandomValues(new Uint8Array(12)) }, k, new TextEncoder().encode(text))); setCut(btoa(String.fromCharCode(...b))); })(); }, []);
  return <div class="sealed"><h3>What you see</h3><pre>{text}</pre><h3>What the server has</h3><pre class="cut">{cut}</pre></div>;
}
function Settings({ d }: { d: Data }) {
  const [on, set] = useState<Record<string, boolean>>({ usage: true, settings: true, automations: false, chats: false }), names = d.computers.filter((c) => !c.gone).map((c) => c.name), row = (k: string, name: string, what: string) => <li key={k}><div><b>{name}</b><p class="sub">{what}</p></div><Switch label={name} on={on[k]} set={(v) => set({ ...on, [k]: v })} /></li>;
  return <><h1 class="said mid">You choose what leaves your computers.</h1><p class="note">Whatever does is sealed there first, with a key only your computers and your passkey have.</p>
    <div class="two even"><section><h2>What is sent</h2><ul class="switches">{row("usage", "Usage", "Cost, tokens, model and hour. Not what you asked, nor in which folder.")}{row("settings", "Settings", "Model, effort, permissions, look and limits, the same on every computer.")}{row("automations", "Automations", "Their prompts and times, so another computer can take over.")}{row("chats", "Chats", "To go on with a conversation on another computer. They can hold your code.")}<li class="never"><div><b>API keys</b><p class="sub">They stay where you typed them. There is no switch for this.</p></div><span class="sub">Never sent</span></li></ul></section>
      <section><h2>One hour, as it is kept</h2><p class="sub">Whoever runs the server, or breaks into it, gets only the second one.</p><Sealed /></section></div>
    {on.settings && names.length > 1 && <section class="wide"><h2>Your settings, computer by computer</h2><p class="sub">Change one in tazuna and the others follow. A computer may keep its own.</p><Matrix key={names.length} names={names} /></section>}</>;
}
const WORDS = "cedar lantern orbit velvet harbour nine";
function Account({ d, leave }: { d: Data; leave: (note: string) => void }) {
  const [keys, set] = useState([["This MacBook", "Touch ID, added on 3 March"], ["iPhone", "Face ID, added on 3 March"]]), [word, setWord] = useState(""), [saved, setSaved] = useState("on 3 March"), [copied, setCopied] = useState(false), box = useRef<HTMLElement>(null);
  const save = () => { const a = Object.assign(document.createElement("a"), { href: URL.createObjectURL(new Blob([JSON.stringify(d, null, 1)], { type: "application/json" })), download: "tazuna-usage.json" }); a.click(); URL.revokeObjectURL(a.href); };
  return <><h1 class="said mid">No email, no password. Your passkeys are the account.</h1><p class="note">We do not know who you are, so we cannot let you back in either. That is what the second passkey and the recovery key are for.</p>
    <div class="two even"><section><h2>Passkeys</h2><ul class="switches">{keys.map(([k, v]) => <li key={k}><div><b>{k}</b><p class="sub">{v}</p></div>{keys.length > 1 ? <Sure word="Remove" ask="Remove it?" yes="Remove" on={() => set(keys.filter((x) => x[0] !== k))} /> : <span class="sub">Your only one</span>}</li>)}</ul><button class="btn quiet edge" type="button" onClick={() => set([...keys, [`Passkey ${keys.length + 1}`, "Added just now"]])}>Add a passkey</button></section>
      <section ref={box} tabIndex={-1}><h2>Recovery key</h2><p class="sub">{word ? "Write these six words down, in this order. They are shown only now." : `Six words that open your account when no passkey is left. Saved ${saved}.`}</p>{word ? <><ol class="words">{word.split(" ").map((w, i) => <li key={w} style={{ animationDelay: `${i * 40}ms` }}>{w}</li>)}</ol><p class="btns"><button class="btn main" type="button" onClick={() => { setWord(""); setSaved("today"); setCopied(false); box.current?.focus({ preventScroll: true }); }}>I have written them down</button><button class="btn quiet" type="button" onClick={() => { void navigator.clipboard?.writeText(word).then(() => setCopied(true), () => {}); }}>{copied ? "Copied" : "Copy"}</button></p></> : <p class="edge-row"><Sure kind="quiet edge" word="Make a new one" ask="The old one stops working." yes="Replace it" on={() => setWord(WORDS)} /></p>}</section></div>
    <section class="wide"><h2>Your data</h2><ul class="switches"><li><div><b>Take it with you</b><p class="sub">Everything here as one JSON file, opened on this computer.</p></div><button class="btn quiet edge" type="button" onClick={save}>Download</button></li><li><div><b>Sign out</b><p class="sub">Only this browser. Your computers go on sending.</p></div><button class="btn quiet edge" type="button" onClick={() => leave("You are signed out.")}>Sign out</button></li><li><div><b>Delete everything</b><p class="sub">Gone from the server at once. tazuna on your computers keeps its own numbers.</p></div><Sure kind="bad" word="Delete" ask="This cannot be taken back." yes="Delete everything" on={() => leave("Everything is deleted. Nothing of yours is left here.")} /></li></ul></section></>;
}

function Door({ enter, note }: { enter: () => void; note: string }) {
  const cloth = useRef<HTMLDivElement>(null), at = useRef<HTMLButtonElement>(null), field = useRef<HTMLTextAreaElement>(null), [busy, set] = useState(false), [words, setWords] = useState(false), [wrong, setWrong] = useState("");
  useEffect(() => silk(cloth.current!.querySelector("canvas")!, (): View => { const r = at.current!.getBoundingClientRect(), w = innerWidth, h = innerHeight, y = r.top + r.height / 2, small = w < 700;
    return { a: RIBBON, b: RIBBON, t: 0, alpha: 1, n: 620, guide: small ? [-60, h * 0.1, w * 0.7, -h * 0.04, w * 0.4, h * 0.36, w * 1.3, h * 0.16] : [r.right - 4, y, r.right + w * 0.3, y, w * 0.62, h * 0.1, w * 1.14, h * 0.42], wide: small ? [h * 0.3, h * 0.05, h * 0.3] : [2, h * 0.17, h * 0.62] }; }, (e) => e.button === 0 && e.pointerType === "mouse" && !(e.target as Element).closest("a, button, p, h1, label, textarea, aside")).stop, []);
  const go = () => { set(true); setTimeout(enter, calm.matches ? 0 : 420); }, turn = (on: boolean) => { setWords(on); setWrong(""); requestAnimationFrame(() => (on ? field.current : at.current)?.focus()); };
  const open = () => { const n = field.current!.value.trim().split(/[\s,]+/).filter(Boolean).length; if (n === 6) return go(); setWrong(n ? `${n === 1 ? "That is one word" : `Those are ${n} words`}. The key has six.` : "Type the six words first."); field.current!.focus(); };
  return <div class="door" ref={cloth}><canvas aria-hidden="true" /><header><a class="name" href="../index.html"><Mark />tazuna</a><span class="gap" /><Look /></header>
    <div class="in-here">{note && <p class="done" role="status">{note}</p>}<h1>Sign in</h1>
      {words ? <label class="six"><span>Your recovery key, six words</span><textarea ref={field} rows={2} autocomplete="off" autocapitalize="none" spellcheck={false} aria-invalid={!!wrong} aria-describedby="wrong" onInput={() => setWrong("")} onKeyDown={(e) => { if (e.key === "Enter") { e.preventDefault(); open(); } else if (e.key === "Escape") turn(false); }} /></label> : <p class="what">What all your computers used, in one place. Your fingerprint, face or PIN opens it: no email, no password.</p>}
      <button class="btn thread" type="button" ref={at} disabled={busy} onClick={words ? open : go}>{!words && <Key />}{busy ? "Opening" : words ? "Open my account" : "Continue with a passkey"}</button>
      <p class="first" id="wrong" role={wrong ? "alert" : undefined}>{wrong || (words ? "Then add a new passkey, and make a new key." : "New here? The same button makes your account.")}</p><button class="as" type="button" onClick={() => turn(!words)}>{words ? "Back to the passkey" : "No passkey at hand? Use your recovery key"}</button></div></div>;
}
/** Before the first computer is linked: what to do, and what comes of it. */
function First({ done, made }: { done: () => void; made: Data }) {
  const bars = useMemo(() => sum(made, "30", null).bars, [made]);
  return <><h1 class="said mid">Nothing here yet. Link the computer you work on.</h1><p class="note">It sends what it has used so far, sealed, and from then on each new hour.</p><Link done={done} /><p class="note get">No tazuna on it yet? <a href="../index.html">Get it first</a>.</p>
    <div class="ghost" aria-hidden="true" inert><p class="sub">What you will see here (these numbers are made up)</p><Tiles bars={bars} every={5} /></div></>;
}

const TABS = { usage: "Usage", computers: "Computers", settings: "Settings", account: "Account" } as const; type Tab = keyof typeof TABS;
function App() {
  const read = () => { const t = location.hash.slice(1).split("/")[0]; return t in TABS ? (t as Tab) : "usage"; }, [made] = useState(sample), [own, setOwn] = useState<Data | null>(null), [state, setState] = useState<"out" | "new" | "in" | "own">(() => (location.hash ? "in" : "out")), [note, setNote] = useState(""), [tab, setTab] = useState<Tab>(read), [pcs, setPcs] = useState<Computer[] | null>(null);
  useEffect(() => { void mine().then(setOwn); const f = () => { setTab(read()); scrollTo(0, 0); }; addEventListener("hashchange", f); return () => removeEventListener("hashchange", f); }, []);
  const base = state === "own" && own ? own : made, d = useMemo((): Data => { if (state === "new") return { ...base, computers: [], rows: [], plans: [] }; const c = pcs ?? base.computers, ids = new Set(c.map((x) => x.c)); return { ...base, computers: c, rows: pcs ? base.rows.filter((r) => ids.has(r.c)) : base.rows }; }, [base, pcs, state]);
  const go = (s: typeof state, say = "") => { setPcs(null); setNote(say); setState(s); if (s === "out") { last = ["30", "all"]; history.replaceState(null, "", location.pathname); setTab("usage"); } scrollTo(0, 0); }, link = () => { history.replaceState(null, "", "#usage"); setTab("usage"); go("in"); };
  return <>{state === "out" ? <Door enter={() => go("in")} note={note} /> : <>
    <header class="bar"><a class="name" href="../index.html" aria-label="tazuna"><Mark /><span>tazuna</span></a><nav aria-label="Your tazuna">{(Object.keys(TABS) as Tab[]).map((t) => <a key={t} href={`#${t}`} aria-current={t === tab ? "page" : undefined}>{TABS[t]}</a>)}</nav><Look /></header>
    <main key={state + tab} class="page">{tab === "usage" ? (d.computers.length ? <Usage d={d} /> : <First done={link} made={made} />) : tab === "computers" ? <Computers d={d} set={(c) => { if (state === "new") link(); else setPcs(c); }} /> : tab === "settings" ? <Settings d={d} /> : <Account d={d} leave={(say) => go("out", say)} />}</main></>}
    <aside class="preview"><span>Preview</span><Pick kind="seg" label="Show" value={state} on={(s) => go(s)} of={[["out", "Signed out"], ["new", "First time"], ["in", innerWidth < 620 ? "Made-up" : "Made-up numbers"], ...(own ? [["own", innerWidth < 620 ? "Yours" : "Your numbers"] as ["own", string]] : [])]} /></aside></>;
}
render(<App />, document.getElementById("you")!);
