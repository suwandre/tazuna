import { render } from "preact";
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { RIBBON, silk, type View } from "../silk.ts";
import { Ridges, Tiles, calm, useGo } from "./charts.tsx";
import { ago, long, many, mine, month, sample, sum, usd, type Computer, type Data, type Range } from "./data.ts";

type Kids = { children?: preact.ComponentChildren };
const Mark = () => <svg class="mark" viewBox="0 0 16 16" aria-hidden="true"><path d="M5.5 5h3V4h3v1h-3v1h-3zM5.5 7h3v1h-3zM4.5 9h4v1h-4zM9.5 6h1v6h-4v-1h3z" /></svg>;
const Look = () => <button class="look" type="button" aria-label="Switch between dark and light" onClick={() => { const r = document.documentElement; if (r.dataset.look) delete r.dataset.look; else r.dataset.look = "light"; try { localStorage.setItem("look", r.dataset.look ?? "dark"); } catch { /* not kept then */ } }}><svg viewBox="0 0 20 20" aria-hidden="true"><circle cx="10" cy="10" r="6.25" /><path d="M10 3.75a6.25 6.25 0 0 1 0 12.5z" /></svg></button>;

/** One of a few, with the ground that slides to the chosen one. */
function Pick<T extends string>({ of, value, on, label, kind = "" }: { of: [T, string][]; value: T; on: (v: T) => void; label: string; kind?: string }) {
  const ref = useRef<HTMLDivElement>(null), [box, set] = useState([0, 0]), lay = () => { const b = ref.current?.querySelector<HTMLElement>("[aria-checked=true]"); if (b) set([b.offsetLeft, b.offsetWidth]); };
  useLayoutEffect(lay, [value, of.length]); useEffect(() => { const o = new ResizeObserver(lay); o.observe(ref.current!); return () => o.disconnect(); }, []);
  return <div class={`tabs ${kind}`} role="radiogroup" aria-label={label} ref={ref} onKeyDown={(e) => { const d = { ArrowRight: 1, ArrowLeft: -1 }[e.key]; if (!d) return; e.preventDefault(); const i = (of.findIndex(([v]) => v === value) + d + of.length) % of.length; on(of[i][0]); ref.current!.querySelectorAll("button")[i].focus(); }}>
    <span class="on" style={{ width: box[1], transform: `translateX(${box[0]}px)` }} />{of.map(([v, w]) => <button key={v} type="button" role="radio" aria-checked={v === value} tabIndex={v === value ? 0 : -1} onClick={() => on(v)}>{w}</button>)}
  </div>;
}
/** Asks where it is pressed, before something that cannot be taken back. */
function Sure({ word, ask, yes, on }: { word: string; ask: string; yes: string; on: () => void }) {
  const [open, set] = useState(false); if (!open) return <button class="btn quiet" type="button" onClick={() => set(true)}>{word}</button>;
  return <span class="sure"><span>{ask}</span><button class="btn bad" type="button" autoFocus onClick={() => { set(false); on(); }}>{yes}</button><button class="btn quiet" type="button" onClick={() => set(false)}>Keep</button></span>;
}
const Switch = ({ on, set, label }: { on: boolean; set: (v: boolean) => void; label: string }) => <button class="switch" type="button" role="switch" aria-checked={on} aria-label={label} onClick={() => set(!on)}><i /></button>;

function Usage({ d }: { d: Data }) {
  const [range, setRange] = useState<Range>("30"), [only, setOnly] = useState("all"), [table, setTable] = useState(false), s = useMemo(() => sum(d, range, only === "all" ? null : +only), [d, range, only]);
  const [plan, paid, fresh, cached, out] = useGo([s.plan, s.paid, s.fresh, s.cached, s.out]), all = Math.max(1, s.fresh + s.cached + s.out), head = s.models.slice(0, 6), rest = s.models.slice(6), most = Math.max(0.01, ...s.models.map((m) => m.usd)), when = { 7: "In the last seven days", 30: "In the last thirty days", 12: "In the last twelve months" }[range];
  const sizes = useGo([...head, ...Array(6 - head.length).fill({ usd: 0 })].map((m) => m.usd / most));
  return <>
    <div class="over"><Pick kind="seg" label="How far back" value={range} on={setRange} of={[["7", "7 days"], ["30", "30 days"], ["12", "12 months"]]} />{d.computers.length > 1 && <Pick kind="plain" label="Computer" value={only} on={setOnly} of={[["all", "All computers"], ...d.computers.map((c, i) => [String(i), c.name] as [string, string])]} />}</div>
    <h1 class="said">{when} your plans covered <span class="sum"><i class="key plan" />{usd(plan)}</span> and you paid <span class="sum"><i class="key paid" />{usd(paid)}</span>.</h1>
    <p class="note">Both at the providers' API prices. A plan costs what it costs, however much of this it covers.</p>
    <Tiles bars={s.bars} every={5} />
    <button class="as" type="button" aria-expanded={table} onClick={() => setTable(!table)}>{table ? "Hide the table" : "Show as a table"}</button>
    {table && <div class="table"><table><thead><tr><th>{range === "12" ? "Month" : "Day"}</th><th>Covered by plans</th><th>Paid</th><th>Replies</th></tr></thead><tbody>{[...s.bars].reverse().map((b) => <tr key={b.from}><td>{range === "12" ? month(b.from) : long(b.from)}</td><td>{usd(b.plan)}</td><td>{usd(b.paid)}</td><td>{b.n}</td></tr>)}</tbody></table></div>}
    <div class="two">
      <div class="col">
        <section><h2>When it worked for you</h2><p class="sub">Replies by hour of the day, the newest in front.</p><Ridges rows={s.ridges} /></section>
        {d.plans.length > 0 && <section><h2>Left on your plan</h2><ul class="left">{d.plans.map((p) => <li key={p.name}><span class="what">{p.name}</span><span class="n">{p.left}%</span><span class="bar"><i class="plan" style={{ width: `${p.left}%` }} /></span><span class="sub">Full again {p.resets}</span></li>)}</ul></section>}
      </div>
      <div class="col">
        <section><h2>Models</h2><ul class="models">{head.map((m, i) => <li key={`${m.m}${m.paid}`}><span class="what">{d.models[m.m]}</span><span class="n">{m.usd ? usd(m.usd) : "free"}</span><span class="bar"><i class={m.paid ? "paid" : "plan"} style={{ width: `${Math.max(0.4, sizes[i] * 100)}%` }} /></span></li>)}{rest.length > 0 && <li class="rest"><span class="what">{rest.length} more</span><span class="n">{usd(rest.reduce((n, m) => n + m.usd, 0))}</span></li>}{!head.length && <li class="rest">Nothing in this time.</li>}</ul></section>
        <section><h2>Tokens</h2><p class="big">{many(cached)} <span>of {many(all)} came from the cache</span></p><span class="split" role="img" aria-label={`Cache ${many(s.cached)}, new input ${many(s.fresh)}, written ${many(s.out)}`}><i style={{ flexGrow: s.cached / all }} /><i style={{ flexGrow: s.fresh / all }} /><i style={{ flexGrow: s.out / all }} /></span><p class="three"><span><i />Cache {Math.round((s.cached / all) * 100)}%</span><span><i />New input {many(fresh)}</span><span><i />Written {many(out)}</span></p></section>
      </div>
    </div>
  </>;
}

/** Links a computer: the word to type there, then a number both show. The number is drawn from the two keys, so nobody in between can fake it. */
function Link({ done, close }: { done: () => void; close?: () => void }) {
  const [code, set] = useState(""); useEffect(() => { const t = setTimeout(() => set("4821"), 2600); return () => clearTimeout(t); }, []);
  return <div class="link"><ol>
    <li class={code ? "ok" : "now"}><b>Type this in tazuna, on the computer you want to link</b><code>/sync</code><p class="sub">{code ? "A computer has answered: MacBook Pro, macOS 27.3." : <><i class="wait" /> Waiting for it</>}</p></li>
    <li class={code ? "now" : "later"}><b>Compare the number</b>{code ? <><p class="code" aria-label="4 8 2 1">{[...code].map((c, i) => <span key={i} style={{ animationDelay: `${i * 45}ms` }}>{c}</span>)}</p><p class="sub">tazuna shows a number too. Is it the same one?</p><p class="btns"><button class="btn main" type="button" onClick={done}>It is the same</button><button class="btn quiet" type="button" onClick={() => { set(""); close?.(); }}>It is different</button></p></> : <p class="sub">It appears here and in tazuna.</p>}</li>
  </ol></div>;
}
function Computers({ d, set }: { d: Data; set: (c: Computer[]) => void }) {
  const [open, setOpen] = useState(false), days = useMemo(() => d.computers.map((_, i) => sum(d, "30", i)), [d]), most = Math.max(0.01, ...days.flatMap((s) => s.bars.map((b) => b.plan + b.paid)));
  return <><h1 class="said">{d.computers.length === 1 ? "One computer sends its numbers here." : `${["No", "", "Two", "Three", "Four", "Five"][d.computers.length] ?? d.computers.length} computers send their numbers here.`}</h1><p class="note">Each one seals them before they leave. Unlink one and it stops at once; what it has sent stays until you delete it.</p>
    <ul class="computers">{d.computers.map((c, i) => <li key={c.name}><div><b>{c.name}</b><p class="sub">{c.system}, tazuna {c.version}{c.version < "0.17.0" ? <span class="old"> An update is ready there</span> : null}</p></div>
      <svg class="month" viewBox="0 0 239 40" aria-label={`${usd(days[i].plan + days[i].paid)} in thirty days`} role="img">{days[i].bars.map((b, k) => { const h = Math.max(1.5, ((b.plan + b.paid) / most) * 38); return <rect key={k} x={k * 8} y={40 - h} width={6} height={h} rx={1} />; })}</svg>
      <div class="money"><b>{usd(days[i].plan + days[i].paid)}</b><p class="sub">in 30 days</p></div><p class="sub sent">Sent {ago(c.ago)}<br />Linked {c.linked === "today" ? "today" : `on ${c.linked}`}</p><Sure word="Unlink" ask="Stop it from sending?" yes="Unlink" on={() => set(d.computers.filter((x) => x !== c))} /></li>)}</ul>
    {open ? <Link done={() => { setOpen(false); set([...d.computers, { name: `New computer ${d.computers.length + 1}`, system: "macOS 27.3", version: "0.17.0", ago: 0, linked: "today" }]); }} close={() => setOpen(false)} /> : <button class="btn main" type="button" onClick={() => setOpen(true)}>Link a computer</button>}</>;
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
  const [server, set] = useState(false), [cut, setCut] = useState(""), text = `{ "hour": "2026-12-24 21:00",\n  "computer": "MacBook Pro",\n  "model": "Opus 5.6",\n  "covered": 3.18,\n  "new": 48210, "cache": 1204388,\n  "written": 9127, "replies": 4 }`;
  useEffect(() => { void (async () => { const k = await crypto.subtle.generateKey({ name: "AES-GCM", length: 256 }, false, ["encrypt"]), b = new Uint8Array(await crypto.subtle.encrypt({ name: "AES-GCM", iv: crypto.getRandomValues(new Uint8Array(12)) }, k, new TextEncoder().encode(text))); setCut(btoa(String.fromCharCode(...b)).slice(0, 204)); })(); }, []);
  return <div class="sealed"><Pick kind="seg" label="Seen by" value={server ? "s" : "y"} on={(v) => set(v === "s")} of={[["y", "What you see"], ["s", "What the server has"]]} /><pre key={String(server)}>{server ? cut.replace(/(.{34})/g, "$1\n") : text}</pre></div>;
}
function Settings({ d }: { d: Data }) {
  const [on, set] = useState<Record<string, boolean>>({ usage: true, settings: true, automations: false, chats: false }), row = (k: string, name: string, what: string) => <li key={k}><div><b>{name}</b><p class="sub">{what}</p></div><Switch label={name} on={on[k]} set={(v) => set({ ...on, [k]: v })} /></li>;
  return <><h1 class="said">You choose what leaves your computers.</h1><p class="note">Whatever does is sealed there first, with a key only your computers and your passkey have.</p>
    <div class="two even"><section><h2>Sent and sealed</h2><ul class="switches">{row("usage", "Usage", "Cost, tokens, model and hour. Not what you asked, nor in which folder.")}{row("settings", "Settings", "Model, effort, permissions, look and limits, the same on every computer.")}{row("automations", "Automations", "Their prompts and times, so another computer can take over.")}{row("chats", "Chats", "To go on with a conversation on another computer. They can hold your code.")}<li class="never"><div><b>API keys</b><p class="sub">They stay where you typed them. There is no switch for this.</p></div><span class="sub">Never sent</span></li></ul></section>
      <section><h2>One hour, as it is kept</h2><p class="sub">Whoever runs the server, or breaks into it, gets the second one.</p><Sealed /></section></div>
    {on.settings && <section class="wide"><h2>Your settings, computer by computer</h2><p class="sub">Change one in tazuna and the others follow. A computer may keep its own.</p><Matrix key={d.computers.length} names={d.computers.map((c) => c.name)} /></section>}</>;
}
function Account({ d, leave }: { d: Data; leave: () => void }) {
  const [keys, set] = useState([["This MacBook", "Touch ID, added on 3 March"], ["iPhone", "Face ID, added on 3 March"]]), [word, setWord] = useState("");
  const save = () => { const a = Object.assign(document.createElement("a"), { href: URL.createObjectURL(new Blob([JSON.stringify(d, null, 1)], { type: "application/json" })), download: "tazuna-usage.json" }); a.click(); URL.revokeObjectURL(a.href); };
  return <><h1 class="said">No email, no password. Your passkeys are the account.</h1><p class="note">We do not know who you are, so we cannot let you back in either. That is what the second passkey and the recovery key are for.</p>
    <div class="two even"><section><h2>Passkeys</h2><ul class="switches">{keys.map(([k, v]) => <li key={k}><div><b>{k}</b><p class="sub">{v}</p></div>{keys.length > 1 && <Sure word="Remove" ask="It will no longer open this." yes="Remove" on={() => set(keys.filter((x) => x[0] !== k))} />}</li>)}</ul><button class="btn quiet edge" type="button" onClick={() => set([...keys, [`Passkey ${keys.length + 1}`, "Added just now"]])}>Add a passkey</button></section>
      <section><h2>Recovery key</h2><p class="sub">Six words that open your account when no passkey is left. Saved on 3 March. A new one replaces the old one.</p>{word ? <p class="words">{word.split(" ").map((w, i) => <span key={w} style={{ animationDelay: `${i * 40}ms` }}>{w}</span>)}</p> : null}<button class="btn quiet edge" type="button" onClick={() => setWord("cedar lantern orbit velvet harbour nine")}>{word ? "Written down?" : "Make a new one"}</button></section></div>
    <section class="wide"><h2>Your data</h2><ul class="switches"><li><div><b>Take it with you</b><p class="sub">Everything here as one JSON file, opened on this computer.</p></div><button class="btn quiet edge" type="button" onClick={save}>Download</button></li><li><div><b>Sign out</b><p class="sub">Only this browser. Your computers go on sending.</p></div><button class="btn quiet edge" type="button" onClick={leave}>Sign out</button></li><li><div><b>Delete everything</b><p class="sub">Gone from the server at once. tazuna on your computers keeps its own numbers.</p></div><Sure word="Delete" ask="This cannot be taken back." yes="Delete everything" on={leave} /></li></ul></section></>;
}

function Door({ enter }: { enter: () => void }) {
  const cloth = useRef<HTMLDivElement>(null), at = useRef<HTMLButtonElement>(null), [busy, set] = useState(false);
  useEffect(() => silk(cloth.current!.querySelector("canvas")!, (): View => { const r = at.current!.getBoundingClientRect(), w = innerWidth, h = innerHeight, y = r.top + r.height / 2, small = w < 700;
    return { a: RIBBON, b: RIBBON, t: 0, alpha: 1, light: document.documentElement.dataset.look === "light", cord: [0, 0, 0], bands: [{ y: 0, h: 0, n: 620, lit: 1, x: 0 }], guide: small ? [-60, h * 0.1, w * 0.7, -h * 0.04, w * 0.4, h * 0.36, w * 1.3, h * 0.16] : [r.right - 4, y, r.right + w * 0.3, y, w * 0.62, h * 0.1, w * 1.14, h * 0.42], wide: small ? [h * 0.3, h * 0.05, h * 0.3] : [2, h * 0.17, h * 0.62] }; }, (e) => e.button === 0 && e.pointerType === "mouse" && !(e.target as Element).closest("a, button, p, h1, aside")).stop, []);
  return <div class="door" ref={cloth}><canvas aria-hidden="true" /><header><a class="name" href="../index.html"><Mark />tazuna</a><span class="gap" /><Look /></header>
    <div class="in-here"><h1>Sign in</h1><p>With your fingerprint, your face or your computer's PIN. There is no email to give and no password to lose.</p><button class="btn thread" type="button" ref={at} disabled={busy} onClick={() => { set(true); setTimeout(enter, calm.matches ? 0 : 420); }}>{busy ? "Opening" : "Continue with a passkey"}</button><p class="first">New here? The same button makes your account.</p></div></div>;
}

const TABS = { usage: "Usage", computers: "Computers", settings: "Settings", account: "Account" } as const; type Tab = keyof typeof TABS;
function App() {
  const read = () => (location.hash.slice(1) in TABS ? (location.hash.slice(1) as Tab) : "usage"), [made] = useState(sample), [own, setOwn] = useState<Data | null>(null), [state, setState] = useState<"out" | "new" | "in" | "own">(() => (location.hash ? "in" : "out")), [tab, setTab] = useState<Tab>(read), [pcs, setPcs] = useState<Computer[] | null>(null);
  useEffect(() => { void mine().then(setOwn); const f = () => setTab(read()); addEventListener("hashchange", f); return () => removeEventListener("hashchange", f); }, []);
  const base = state === "own" && own ? own : made, d = useMemo(() => ({ ...base, computers: pcs ?? base.computers }), [base, pcs]), known = useMemo(() => ({ ...d, rows: d.rows.filter((r) => r.c < base.computers.length) }), [d, base]), go = (s: typeof state) => { setPcs(null); setState(s); scrollTo(0, 0); };
  const Page = (p: Kids) => <main key={state + tab} class="page">{p.children}</main>;
  return <>{state === "out" ? <Door enter={() => go("in")} /> : <>
    <header class="bar"><a class="name" href="../index.html" aria-label="tazuna"><Mark /><span>tazuna</span></a><nav aria-label="Your tazuna">{(Object.keys(TABS) as Tab[]).map((t) => <a key={t} href={`#${t}`} aria-current={t === tab && state !== "new" ? "page" : undefined}>{TABS[t]}</a>)}</nav><Look /></header>
    {Page({ children: state === "new" ? <><h1 class="said">Nothing here yet. Link the computer you work on.</h1><p class="note">It sends what it has used so far, sealed, and from then on each new hour.</p><Link done={() => go("in")} /></> : tab === "usage" ? <Usage d={known} /> : tab === "computers" ? <Computers d={known} set={setPcs} /> : tab === "settings" ? <Settings d={d} /> : <Account d={d} leave={() => go("out")} /> })}</>}
    <aside class="preview"><span>Preview</span><Pick kind="seg" label="Show" value={state} on={go} of={[["out", "Signed out"], ["new", "First time"], ["in", innerWidth < 620 ? "Made-up" : "Made-up numbers"], ...(own ? [["own", innerWidth < 620 ? "Yours" : "Your numbers"] as ["own", string]] : [])]} /></aside></>;
}
render(<App />, document.getElementById("you")!);
