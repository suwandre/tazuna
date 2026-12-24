// Small parts every screen uses: the drawn icons, the box to write in, how a time, a folder and a step are said.
import { useEffect, useLayoutEffect, useReducer, useRef, useState, type ReactNode } from "react";
import { app, useApp } from "./app";
import { shown, small, type Att } from "./files";
import { modelLabel } from "../src/lib/types";
import { stripCd } from "../src/lib/steps";
import { In, Stay, Swap } from "./move";

const DRAWN = {
  back: "m15 18-6-6 6-6", down: "m6 9 6 6 6-6", right: "m9 18 6-6-6-6", up: "M12 19V5M6 11l6-6 6 6", latest: "M12 5v14M6 13l6 6 6-6", plus: "M12 5v14M5 12h14", x: "M6 6l12 12M18 6 6 18", check: "m5 12 5 5 9-10",
  folder: "M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z", chat: "M21 12a8 8 0 0 1-8 8H4l2-3a8 8 0 1 1 15-5z", steps: "m5 8 4 4-4 4M12 17h7", diff: "M12 4v10M7 9h10M7 20h10",
  moon: "M20 14.5A8.5 8.5 0 0 1 9.5 4a8.5 8.5 0 1 0 10.5 10.5z", share: "M12 15V3M8 7l4-4 4 4M6 11H5v10h14V11h-1", again: "M20 11a8 8 0 1 0-2.3 6.3M20 5v6h-6", bars: "M5 20V11M12 20V5M19 20v-6", hand: "M12 3 5 6v5c0 4.5 3 8.2 7 10 4-1.8 7-5.5 7-10V6z",
  clock: "M12 3.5a8.5 8.5 0 1 0 0 17 8.5 8.5 0 0 0 0-17zM12 7.5V12l3 2", search: "M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM20 20l-3.5-3.5", pc: "M5 4h14a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zM9 20h6M12 16v4", more: "M5 12h.01M12 12h.01M19 12h.01",
  plusbox: "M8 4h8a4 4 0 0 1 4 4v8a4 4 0 0 1-4 4H8a4 4 0 0 1-4-4V8a4 4 0 0 1 4-4zM12 8.5v7M8.5 12h7", warn: "M12 8v5M12 16.5h.01M12 3.5a8.5 8.5 0 1 0 0 17 8.5 8.5 0 0 0 0-17z", bell: "M6 16V11a6 6 0 1 1 12 0v5l1.5 2h-15zM10 21h4", bin: "M5 7h14M10 7V4h4v3M7 7l1 13h8l1-13", ring: "M21 12a9 9 0 1 1-6.2-8.6", picture: "M5 4h14a1.5 1.5 0 0 1 1.5 1.5v13A1.5 1.5 0 0 1 19 20H5a1.5 1.5 0 0 1-1.5-1.5v-13A1.5 1.5 0 0 1 5 4zM4 17l5-5 4 4 2.5-2.5L20 18M15.5 9h.01", copy: "M9 9h10v11H9zM15 9V5H5v11h4",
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
/** Behind an iPhone's clock (style.css `.edge`): on every screen, and on what covers one. iOS forgets it when the keyboard
 *  goes, and can have looked before it had made room for the clock: the title below was blurred until the phone went from
 *  light to dark. So it is told again, after each of those, and once more when what moved has come to rest: by a color nobody
 *  can tell from the last one, and by something fixed that comes or goes, which is what makes iOS look. The bar itself stays:
 *  after the first touch a new one may not be looked at. */
export function Edge() {
  const [n, again] = useReducer((x: number) => x + 1, 0);
  useEffect(() => {
    if (!document.documentElement.classList.contains("ios")) return;
    let all: ReturnType<typeof setTimeout>[] = [];
    const tell = () => { all.forEach(clearTimeout); all = [60, 350, 800, 1600].map((ms) => setTimeout(again, ms)); };
    const on = [[window, "resize"], [window.visualViewport, "resize"], [document, "focusout"], [document, "visibilitychange"], [matchMedia("(prefers-color-scheme: dark)"), "change"]] as [EventTarget | null, string][];
    on.forEach(([t, e]) => t?.addEventListener(e, tell));
    tell();
    return () => { all.forEach(clearTimeout); on.forEach(([t, e]) => t?.removeEventListener(e, tell)); };
  }, []);
  return <><i className={`edge ${n % 2 ? "odd" : ""}`} aria-hidden="true" />{n % 2 > 0 && <i className="edge look" aria-hidden="true" />}</>;
}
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

/** The box: what is written stays in it until it is sent, whatever else happens. `c`: whose words they are. */
export function Composer({ c, ph, chips, busy, stopping, onSend }: { c: string; ph: string; chips?: ReactNode; busy?: boolean; stopping?: boolean; onSend: (text: string) => void }) {
  const ta = useRef<HTMLTextAreaElement>(null), [, again] = useReducer((n: number) => n + 1, 0);
  const text = app.drafts[c] ?? "", held = app.atts[c] ?? [], some = !!text.trim() || held.length > 0, stop = busy && !some, pick = useRef<HTMLInputElement>(null);
  const add = (l: FileList | null | undefined) => { if (l?.length) void app.attach(c, [...l]); };
  useLayoutEffect(() => { const e = ta.current!; e.style.height = "0px"; e.style.height = `${Math.min(140, Math.max(42, e.scrollHeight))}px`; }, [text]);
  const send = () => {
    const t = text.trim();
    if (!t && !held.length) return ta.current?.focus();
    if (app.making) return app.say("Your picture is still being made ready.");
    app.draft(c, "");
    again();
    onSend(t);
  };
  return (
    <div className="box"><div className="comp">
      <Stay>{(held.length > 0 || app.making > 0) && <In key="held" way="grow"><div className="helds"><Stay>{[...held.map((a) => <In key={a.id} way="show"><Held c={c} a={a} /></In>), app.making > 0 && <In key="making" way="none"><span className="held doc pulse" role="status">Getting it ready</span></In>]}</Stay></div></In>}</Stay>
      <textarea ref={ta} rows={1} placeholder={ph} aria-label="Message" value={text} onChange={(e) => { app.draft(c, e.currentTarget.value); again(); }}
        onPaste={(e) => { if (e.clipboardData?.files.length) { e.preventDefault(); add(e.clipboardData.files); } }}
        onKeyDown={(e) => { if (e.key === "Enter" && (e.metaKey || e.ctrlKey)) { e.preventDefault(); send(); } }} />
      <div className="tools"><button className="ib add" aria-label="Add pictures or files" onClick={() => pick.current?.click()}><Icon n="plus" size={21} /></button>{chips}
        <input ref={pick} type="file" multiple hidden tabIndex={-1} aria-hidden="true" onChange={(e) => { add(e.currentTarget.files); e.currentTarget.value = ""; }} />
        {stop ? <button className="send stop" aria-label={stopping ? "Stopping" : "Stop"} disabled={stopping} onClick={() => void app.do(c, { op: "interrupt" })}><svg width="13" height="13" aria-hidden="true"><rect width="13" height="13" rx="3" fill="currentColor" /></svg></button>
          : <button className={`send ${some ? "" : "idle"}`} aria-label="Send" onClick={send}><Icon n="up" w={2.25} /></button>}
      </div>
    </div></div>
  );
}
export const ModelChip = ({ model, effort }: { model?: string | null; effort?: string | null }) => (
  <button className="chip" onClick={() => app.set({ sheet: { is: "model" } })}><Swap className="cut">{modelSaid(model, effort)}</Swap></button>
);

/** Said where the computer is out of reach. */
export function Away({ talk }: { talk?: boolean }) {
  const a = useApp();
  if (a.why) return <div className="ban"><Icon n="warn" /><span><b>{a.why}</b></span></div>;
  const at = a.heard ? ` since ${since(a.heard)}` : "";
  return (
    <div className="ban"><Icon n="moon" /><span>{talk ? <><b>{a.pc?.name} is asleep or offline.</b> This is as it was{a.heard ? ` at ${since(a.heard)}` : " last"}.</>
      : <><b>{a.pc?.name} is asleep or offline{at}.</b> You can read what was open here. What you write waits, and goes when it is back.</>}
      <button className="again" onClick={() => a.again()}>Try now</button></span></div>
  );
}
export const isOff = () => app.state === "off";
