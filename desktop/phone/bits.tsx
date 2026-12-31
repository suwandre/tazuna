// Small parts every screen uses: the drawn icons, the box to write in, how a time, a folder and a step are said.
import { Fragment, useContext, useEffect, useLayoutEffect, useMemo, useReducer, useRef, useState, type ReactNode } from "react";
import { app, useApp } from "./app";
import { shown, small, type Att } from "./files";
import { edited, shown as inBox, snapped, toShown, toText, type Shown } from "../src/lib/chatbox";
import { ask, ChatsCtx, idsIn, idText, useAsked } from "../src/lib/chats";
import { modelLabel } from "../src/lib/types";
import { stripCd } from "../src/lib/steps";
import { In, Stay, Swap } from "./move";

const DRAWN = {
  back: "m15 18-6-6 6-6", down: "m6 9 6 6 6-6", right: "m9 18 6-6-6-6", up: "M12 19V5M6 11l6-6 6 6", latest: "M12 5v14M6 13l6 6 6-6", plus: "M12 5v14M5 12h14", x: "M6 6l12 12M18 6 6 18", check: "m5 12 5 5 9-10",
  folder: "M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z", chat: "M21 12a8 8 0 0 1-8 8H4l2-3a8 8 0 1 1 15-5z", steps: "m5 8 4 4-4 4M12 17h7", diff: "M12 4v10M7 9h10M7 20h10",
  moon: "M20 14.5A8.5 8.5 0 0 1 9.5 4a8.5 8.5 0 1 0 10.5 10.5z", share: "M12 15V3M8 7l4-4 4 4M6 11H5v10h14V11h-1", again: "M20 11a8 8 0 1 0-2.3 6.3M20 5v6h-6", bars: "M5 20V11M12 20V5M19 20v-6", hand: "M12 3 5 6v5c0 4.5 3 8.2 7 10 4-1.8 7-5.5 7-10V6z",
  along: "m15 10 5 5-5 5M4 4v7a4 4 0 0 0 4 4h12", clock: "M12 3.5a8.5 8.5 0 1 0 0 17 8.5 8.5 0 0 0 0-17zM12 7.5V12l3 2", search: "M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM20 20l-3.5-3.5", pc: "M5 4h14a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zM9 20h6M12 16v4", more: "M5 12h.01M12 12h.01M19 12h.01",
  sound: "M9 18V6l11-2v12M9 18a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0zM20 16a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0z", plusbox: "M8 4h8a4 4 0 0 1 4 4v8a4 4 0 0 1-4 4H8a4 4 0 0 1-4-4V8a4 4 0 0 1 4-4zM12 8.5v7M8.5 12h7", warn: "M12 8v5M12 16.5h.01M12 3.5a8.5 8.5 0 1 0 0 17 8.5 8.5 0 0 0 0-17z", pause: "M9 6v12M15 6v12", bell: "M6 16V11a6 6 0 1 1 12 0v5l1.5 2h-15zM10 21h4", bin: "M5 7h14M10 7V4h4v3M7 7l1 13h8l1-13", ring: "M21 12a9 9 0 1 1-6.2-8.6", picture: "M5 4h14a1.5 1.5 0 0 1 1.5 1.5v13A1.5 1.5 0 0 1 19 20H5a1.5 1.5 0 0 1-1.5-1.5v-13A1.5 1.5 0 0 1 5 4zM4 17l5-5 4 4 2.5-2.5L20 18M15.5 9h.01", copy: "M9 9h10v11H9zM15 9V5H5v11h4",
} as const;
export type IconName = keyof typeof DRAWN;
export const Icon = ({ n, size = 20, w = 1.75 }: { n: IconName; size?: number; w?: number }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={n === "more" ? 3 : w} strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d={DRAWN[n]} /></svg>
);
export const Mark = ({ size }: { size: number }) => (
  <span className="mark" style={{ width: size, height: size }} aria-hidden="true"><svg viewBox="0 0 16 16" width={size} height={size} fill="currentColor"><path transform="translate(.5 0)" d="M5 5h3V4h3v1H8v1H5zM5 7h3v1H5zM4 9h4v1H4zM9 6h1v6H6v-1h3z" /></svg></span>
);
export const Sep = () => <span className="sep" />;
/** It works: the turning ring of the desktop's list, wherever a conversation is at work. */
export const Ring = ({ size = 15 }: { size?: number }) => <span className="ring spin" aria-hidden="true"><Icon n="ring" size={size} w={2.25} /></span>;
/** Behind an iPhone's clock (style.css `.edge`): on every screen, and on what covers one. iOS paints the
 *  strip under its clock in the bar's color: `dim` where the screen is darker for a sheet. */
export const Edge = ({ dim }: { dim?: boolean }) => <i className={`edge ${dim ? "dim" : ""}`} aria-hidden="true" />;
export const Parts = ({ of }: { of: ReactNode[] }) => <>{of.filter((p) => p != null && p !== false && p !== "").map((p, i) => <span key={i}>{i > 0 && <Sep />}{p}</span>)}</>;

export const nameOf = (dir: string) => dir.replace(/[\\/]+$/, "").split(/[\\/]/).pop() || dir;
/** The folder a conversation works in, or that it is a chat: one without a folder runs in the home folder. */
export const folderOf = (dir: string | null | undefined) => (!dir || /^(\/Users\/[^/]+|\/home\/[^/]+|\/root|[A-Za-z]:\\Users\\[^\\]+)$/.test(dir) ? "Chat" : nameOf(dir));
/** A path from the home folder, its end in sight where it is too long. */
export const Path = ({ of }: { of: string }) => <span className="cut-left">{`\u200e${of.replace(/^(\/Users\/[^/]+|\/home\/[^/]+)(?=\/)/, "~")}\u200e`}</span>;
export const clock = (ms: number) => new Date(ms).toLocaleTimeString([], { hour: "numeric", minute: "2-digit" });
const day = (ms: number) => { const d = new Date(ms); return new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime(); };
/** Days ago, by the calendar. */
export const daysAgo = (ms: number, now = Date.now()) => Math.round((day(now) - day(ms)) / 86_400_000);
export const when = (ms: number, now = Date.now()) => { const n = daysAgo(ms, now); return n <= 1 ? clock(ms) : n < 7 ? new Date(ms).toLocaleDateString([], { weekday: "short" }) : new Date(ms).toLocaleDateString([], { day: "numeric", month: "short" }); };
export const since = (ms: number) => { const n = daysAgo(ms); return n ? `${n === 1 ? "yesterday" : new Date(ms).toLocaleDateString([], { weekday: "long" })} ${clock(ms)}` : clock(ms); };

const own = (name: string) => name.replace(/^mcp__\w+?__/, "");
const NOW: [RegExp, string][] = [[/^bash$|^powershell$/i, "Running"], [/^read$/i, "Reading"], [/^(multi_?)?edit$|^notebookedit$/i, "Editing"], [/^write$/i, "Writing"], [/^grep$/i, "Searching for"], [/^glob$/i, "Looking for"], [/^(web_?)?fetch$/i, "Reading"], [/^(web)?search$/i, "Searching the web for"], [/^(task|agent)$/i, "Asked a subagent:"]];
/** What a step does right now: "Running npm test", "Reading src/a.ts". */
export function doing(name: string, input: Record<string, unknown> | null | undefined, cwd?: string): string {
  const n = own(name), verb = NOW.find(([r]) => r.test(n))?.[1], i = input ?? {};
  const s = (k: string) => (typeof i[k] === "string" ? (i[k] as string) : "");
  const file = s("file_path") || s("path") || s("notebook_path"), to = s("command") ? stripCd(s("command"), cwd).cmd : file && !s("pattern") ? nameOf(file) : s("pattern") || s("query") || s("url") || s("description");
  return `${verb ?? `Using ${n}`}${to && verb ? ` ${to}` : ""}`.replace(/\s+/g, " ").slice(0, 160);
}

/** The model a conversation runs on, or a new one will. */
export const modelSaid = (model?: string | null, effort?: string | null) => (model ? `${modelLabel(model)}${effort && effort !== "none" ? `, ${effort}` : ""}` : "Default model");

/** A picture this phone sent, small; its name where it is no picture, or not one of this phone's. */
export function Pic({ id, name }: { id: string | null; name: string }) {
  const [url, set] = useState(id && shown(id));
  useEffect(() => { let on = true; if (id && !url) void small(id).then((u) => { if (on && u) set(u); }); return () => { on = false; }; }, [id]);
  return url ? <img className="pic" src={url} alt={name} /> : <span className="att"><Icon n="copy" size={15} /><span className="cut">{name}</span></span>;
}
const kb = (n: number) => (n < 1000 ? `${n} B` : n < 1e6 ? `${Math.round(n / 1000)} kB` : `${(n / 1e6).toFixed(1)} MB`);
const Held = ({ c, a }: { c: string; a: Att }) => (
  <span className={`held ${a.image ? "" : "doc"}`}>{a.image ? <Pic id={a.id} name={a.name} /> : <><Icon n="copy" size={18} /><span className="cut">{a.name}<small>{kb(a.size)}</small></span></>}
    <button aria-label={`Take off ${a.name}`} onClick={() => app.detach(c, a.id)}><i><Icon n="x" size={12} w={2.75} /></i></button></span>
);

/** The box's words again, unseen, behind its own: what makes a chat's title one thing in the sentence. */
function Under({ v }: { v: Shown }) {
  let at = 0;
  return <>{[...v.pieces, ...v.missing].sort((a, b) => a.from - b.from).map((m) => { const before = v.value.slice(at, m.from); at = m.to; return <Fragment key={m.from}>{before}{"chat" in m ? <span data-chat={m.chat.handle}><Icon n="chat" size={13} />{m.label}</span> : <span data-missing>{v.value.slice(m.from, m.to)}</span>}</Fragment>; })}{v.value.slice(at)}{"\u200b"}</>;
}

/** What stands at the foot of the screen: a short note comes up over it, not on it, however tall it is (`.toasts`). */
export const foot = (e: HTMLElement | null) => {
  if (!e) return;
  const all = e.closest<HTMLElement>(".foot") ?? e, o = new ResizeObserver(() => document.documentElement.style.setProperty("--foot", `${all.offsetHeight}px`));
  o.observe(all);
  return () => o.disconnect();
};

/** The box: what is written stays in it until it is sent, whatever else happens. `c`: whose words they are. A chat named by its ID
 * is its title there, in one piece, as in the window's box (lib/chatbox.ts); the draft keeps the ID. */
export function Composer({ c, ph, chips, busy, stopping, onSend }: { c: string; ph: string; chips?: ReactNode; busy?: boolean; stopping?: boolean; onSend: (text: string) => void }) {
  const ta = useRef<HTMLTextAreaElement>(null), [, again] = useReducer((n: number) => n + 1, 0);
  const readOnly = app.readOnly, text = app.drafts[c] ?? "", held = app.atts[c] ?? [], some = !!text.trim() || held.length > 0, stop = busy && !some, pick = useRef<HTMLInputElement>(null);
  const add = (l: FileList | null | undefined) => { if (l?.length) void app.attach(c, [...l]); };
  const known = useContext(ChatsCtx), { none } = useAsked(), v = useMemo(() => inBox(text, known, none), [text, known, none]), under = useRef<HTMLDivElement>(null);
  // `at`: the caret, in the message. `typed`: the box's words as the keyboard left them; others are put there from here
  const names = useRef(new Map<string, string>()), at = useRef(0), typed = useRef(v.value), was = useRef<[number, number]>([0, 0]);
  for (const p of v.pieces) names.current.set(p.label, p.chat.handle);
  const beside = () => { const e = ta.current!, u = under.current; if (u) { u.style.height = `${e.clientHeight}px`; u.scrollTop = e.scrollTop; } };
  useLayoutEffect(() => {
    const e = ta.current!; e.style.height = "0px"; e.style.height = `${Math.min(140, Math.max(42, e.scrollHeight))}px`;
    if (v.value !== typed.current) { typed.current = v.value; if (document.activeElement === e) { const to = toShown(v, at.current); e.setSelectionRange(to, to); } }
    beside();
  }, [v]);
  useEffect(() => {
    const ids = text.length > 200_000 ? [] : idsIn(text).filter((id) => !known.has(id));
    if (!ids.length) return;
    const t = setTimeout(() => ask(ids, true), 200);
    return () => clearTimeout(t);
  }, [text, known]);
  // the caret goes past a name, not into it
  useEffect(() => {
    const moved = () => {
      const e = ta.current;
      if (!e || document.activeElement !== e || e.value !== v.value) return;
      const s = e.selectionStart, t = e.selectionEnd, to = v.pieces.length ? snapped(v, s, t, was.current) : null;
      was.current = to ?? [s, t]; at.current = toText(v, was.current[1]);
      if (to) e.setSelectionRange(...to);
    };
    document.addEventListener("selectionchange", moved);
    return () => document.removeEventListener("selectionchange", moved);
  }, [v]);
  const send = () => {
    const t = text.trim();
    if (app.readOnly || !app.pc) return;
    if (!t && !held.length) return ta.current?.focus();
    if (app.making) return app.say("Your picture is still being made ready.");
    app.draft(c, "");
    again();
    onSend(t);
  };
  return (
    <div className="box" ref={foot}><div className="comp">
      {readOnly && <p className="none" role="status">Read only on {app.pc?.name}. Your draft stays on this phone.</p>}
      <Stay>{(held.length > 0 || app.making > 0) && <In key="held" way="grow"><div className="helds"><Stay>{[...held.map((a) => <In key={a.id} way="show"><Held c={c} a={a} /></In>), app.making > 0 && <In key="making" way="none"><span className="held doc pulse" role="status">Getting it ready</span></In>]}</Stay></div></In>}</Stay>
      {v.missing.length > 0 && <p className="none" role="status">No {[...new Set(v.missing.map((m) => idText(m.handle)))].join(", ")} on your computer</p>}
      <div className="words">{v.pieces.length + v.missing.length > 0 && <div ref={under} className="under" aria-hidden="true"><Under v={v} /></div>}
      <textarea ref={ta} rows={1} placeholder={readOnly ? "Write a draft" : ph} aria-label="Message" value={v.value} onScroll={beside} onChange={(e) => {
        const { value, selectionStart } = e.currentTarget, n = edited(v, value, selectionStart, names.current, (e.nativeEvent as InputEvent).inputType === "insertFromPaste");
        typed.current = value; at.current = n.at; app.draft(c, n.text); again(); }}
        onPaste={(e) => { if (e.clipboardData?.files.length) { e.preventDefault(); add(e.clipboardData.files); } }}
        onKeyDown={(e) => { if (e.key === "Enter" && (e.metaKey || e.ctrlKey)) { e.preventDefault(); send(); } }} /></div>
      <div className="tools">{!readOnly && <><button className="ib add" aria-label="Add pictures or files" onClick={() => pick.current?.click()}><Icon n="plus" size={21} /></button>{chips}</>}
        <input ref={pick} type="file" multiple hidden tabIndex={-1} aria-hidden="true" onChange={(e) => { add(e.currentTarget.files); e.currentTarget.value = ""; }} />
        {stop && !readOnly ? <button className="send stop" aria-label={stopping ? "Stopping" : "Stop"} disabled={stopping} onClick={() => void app.do(c, { op: "interrupt" })}><svg width="13" height="13" aria-hidden="true"><rect width="13" height="13" rx="3" fill="currentColor" /></svg></button>
          : <button className={`send ${some ? "" : "idle"}`} aria-label="Send" disabled={readOnly} onClick={send}><Icon n="up" w={2.25} /></button>}
      </div>
    </div></div>
  );
}
export const ModelChip = ({ model, effort }: { model?: string | null; effort?: string | null }) => (
  <button className="chip" onClick={() => app.set({ sheet: { is: "model" } })}><Swap className="cut">{modelSaid(model, effort)}</Swap></button>
);

/** Why the computer may be out of reach: what can be, as nobody there can say it. `stays`: it is reached with tazuna closed
 *  too; `tail`: it is reached through Tailscale, which this phone can have switched off as well. */
export const mayBe = (stays: boolean, tail: boolean) => {
  const l = ["it is asleep or offline", ...(stays ? [] : ["tazuna is closed there"]), ...(tail ? ["Tailscale is off on this phone"] : [])], s = l.length > 1 ? `${l.slice(0, -1).join(", ")} or ${l.at(-1)}` : l[0];
  return `${s[0].toUpperCase()}${s.slice(1)}.`;
};
/** Said where the computer is out of reach. */
export function Away({ talk }: { talk?: boolean }) {
  const a = useApp();
  if (a.why) return <div className="ban"><Icon n="warn" /><span><b>{a.why}</b></span></div>;
  const here = navigator.onLine === false, at = a.heard ? since(a.heard) : "";
  return (
    <div className="ban"><Icon n="moon" /><span><b>{here ? "This phone is offline." : `${a.pc?.name} can't be reached.`}</b> {here ? "" : `${mayBe(!!a.home?.stays, !!a.pc && !a.pc.url.includes("/ws?r="))} `}{talk ? `This is as it was ${at ? `at ${at}` : "last"}.`
      : at ? `Last heard: ${at}.` : ""}
      <button className="again" onClick={() => a.again()}>Try now</button></span></div>
  );
}
export const isOff = () => app.state === "off";
