// The work panel's Browser tab: one page the user and the agent share. Its bar (back, forward, the address, pick an element,
// more), the page in its frame, and a line under it that says whose the page is right now, with the one button that changes
// it. The page itself is the system's web view, laid over the frame by the shell (lib/browser.ts `place`): this draws what is
// around it. The frame's edge says the same as the line: the live colour while the agent works, amber while it waits for you.
import { ArrowLeft, ArrowRight, Check, ChevronLeft, Copy, Ellipsis, ExternalLink, FileText, Globe, Hand, KeyRound, Unplug, MessageSquare, Monitor, MoveHorizontal, RotateCw, Server, Smartphone, SquareMousePointer, Tablet, Volume2, VolumeX, X } from "lucide-react";
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { addressOf, addressSaid, browser, follow, pageShown, siteOf, SIZES, usePage, useStill, type Been, type Page, type PageSize } from "../lib/browser";
import { farPage, farSaid, strays, type Pc } from "../lib/farpages";
import { core } from "../lib/tazuna";
import { toast } from "../lib/toast";
import { accentButton, menuItem, MenuRule, PopMenu, quietButton } from "./Controls";

const tool = "grid size-7 flex-none place-items-center rounded-md text-muted hover:bg-hover hover:text-ink disabled:bg-transparent disabled:text-faint disabled:opacity-40";
const SIZE_ICON: Record<PageSize, typeof Tablet> = { fit: MoveHorizontal, phone: Smartphone, tablet: Tablet, desktop: Monitor };

/** `onAsk`: words for the message box (the empty tab's examples). `far`: the conversation runs on another computer; the pages it
 * `made` and what runs there open here too (`open`: a file or an address of its, false if it is neither; `again`: one that is
 * open by its address here, here or in the user's own browser). */
export type Far = { pc: Pc; made: string[]; open: (typed: string) => boolean; again: (url: string, outside?: boolean) => void };
export default function Browser({ tid, onAsk, far }: { tid: string; onAsk?: (text: string) => void; far?: Far }) {
  const all = usePage(tid), p = useMemo(() => (far ? { ...all, been: all.been.filter((b) => !strays(b.url)) } : all), [all, !!far]), [sites, setSites] = useState(false), [menu, setMenu] = useState<{ x: number; y: number } | null>(null), more = useRef<HTMLButtonElement>(null);
  useEffect(() => { void browser.open(tid); setSites(false); }, [tid]);
  useEffect(() => { if (p.holder !== "you") setSites(false); }, [p.holder]);
  useEffect(() => { pageShown(tid); return () => pageShown(null); }, [tid]);
  const there = farSaid(p.url), gone = !!there && !!far?.pc.off;
  const go = (url: string) => { setSites(false); if (far && farPage(url)) far.again(url); else void browser.go(tid, url); };
  // (the address a page of another computer has here may be gone since: it is asked for anew)
  const reload = () => { if (p.failed && there) far?.again(p.url); else void browser.reload(tid); };
  const open = !!p.url, waits = p.holder === "login" || p.holder === "asks", ring = !open || sites || p.failed ? "border-line" : p.holder === "agent" ? "border-live shadow-[0_0_0_3px_color-mix(in_srgb,var(--live)_18%,transparent)]" : waits ? "border-warn shadow-[0_0_0_3px_color-mix(in_srgb,var(--warn)_16%,transparent)]" : "border-line-strong";
  const copy = () => { void navigator.clipboard.writeText(there?.whole ?? p.url).then(() => toast("Address copied"), () => {}); };
  return (
    <div className="flex min-h-0 flex-1 flex-col gap-2 pb-1">
      <div className="flex h-7 flex-none items-center gap-0.5" role="group" aria-label="The browser's bar">
        <button className={tool} disabled={!p.back} onClick={() => void browser.back(tid)} aria-label="Back" title="Back"><ArrowLeft size={15} strokeWidth={1.6} /></button>
        <button className={tool} disabled={!p.forward} onClick={() => void browser.forward(tid)} aria-label="Forward" title="Forward"><ArrowRight size={15} strokeWidth={1.6} /></button>
        <Address p={p} pc={far?.pc} onGo={(typed) => { if (!far?.open(typed)) go(addressOf(typed)); else setSites(false); }} onReload={reload} onMute={(on) => void browser.mute(tid, on)} />
        <button className={`${tool} ${p.picking ? "!bg-accent-soft !text-accent-ink" : ""}`} disabled={!open || !!p.failed || p.holder === "agent"} aria-pressed={p.picking} onClick={() => void browser.pick(tid, !p.picking)} aria-label="Pick an element for your message" title="Pick an element for your message"><SquareMousePointer size={15} strokeWidth={1.6} /></button>
        <button ref={more} className={tool} aria-haspopup="menu" aria-expanded={!!menu} onClick={(e) => { const r = e.currentTarget.getBoundingClientRect(); setMenu(menu ? null : { x: r.right - 232, y: r.bottom + 6 }); }} aria-label="More" title="More"><Ellipsis size={15} strokeWidth={1.6} /></button>
        {menu && <PopMenu at={menu} label="The browser" anchor={more.current} onClose={() => setMenu(null)}>
          {(Object.keys(SIZES) as PageSize[]).map((s) => { const I = SIZE_ICON[s], on = p.size === s; return (
            <button key={s} role="menuitem" disabled={!open} onClick={() => { setMenu(null); void browser.size(tid, s); }} className={`${menuItem} w-[222px]`}><I size={14} strokeWidth={1.5} className="flex-none text-muted" /><span className="min-w-0 flex-1">{SIZES[s].name}</span>
              {on ? <Check size={14} strokeWidth={1.75} className="flex-none" aria-label="chosen" /> : SIZES[s].w && <span className="flex-none text-[11.5px] tabular-nums text-faint">{SIZES[s].w} px</span>}</button>); })}
          <MenuRule />
          <button role="menuitem" disabled={!open} onClick={() => { setMenu(null); copy(); }} className={menuItem}><Copy size={14} strokeWidth={1.5} className="flex-none text-muted" />{there?.page.root ? "Copy its path" : "Copy the address"}</button>
          <button role="menuitem" disabled={!open} onClick={() => { setMenu(null); if (there) far?.again(p.url, true); else void browser.outside(tid); }} className={menuItem}><ExternalLink size={14} strokeWidth={1.5} className="flex-none text-muted" />Open in your own browser</button>
          <MenuRule />
          <button role="menuitem" onClick={() => { setMenu(null); setSites(true); }} className={menuItem}><KeyRound size={14} strokeWidth={1.5} className="flex-none text-muted" />Sites and sign-ins</button>
        </PopMenu>}
      </div>
      {p.been.length > 1 && <Opened p={p} onGo={go} />}
      <div className={`relative min-h-0 flex-1 overflow-hidden rounded-lg border bg-card transition-[border-color,box-shadow] duration-200 ${ring}`}>
        {sites ? <Sites tid={tid} p={p} onBack={() => setSites(false)} /> : p.failed && !p.loading ? <Failed p={p} pc={far?.pc} onAgain={reload} /> : open ? <Frame tid={tid} p={p} /> : far ? <FarEmpty p={p} far={far} onGo={go} /> : <Empty p={p} onGo={go} onAsk={onAsk} />}
        {p.loading && <span aria-hidden="true" className="tz-loading absolute inset-x-0 top-0 z-[2] h-0.5" />}
      </div>
      <Whose tid={tid} p={p} pc={far?.pc} gone={gone} />
    </div>
  );
}

const chip = "flex h-6 min-w-0 flex-none items-center gap-1 rounded-md px-2 text-[12px]", CHIP = 170, MORE = 44;
const pen = typeof document === "undefined" ? null : document.createElement("canvas").getContext("2d");
/** What a site is called on its chip: another computer's page by its name there. */
const called = (url: string) => farSaid(url)?.name ?? siteOf(url);
/** How wide a site's chip is, before it is drawn. */
const wide = (b: Been, font: string): number => { if (!pen) return CHIP; pen.font = font; return Math.min(CHIP, Math.ceil(pen.measureText(called(b.url)).width) + 17 + (b.failed ? 16 : 0)); };

/** The sites opened in this conversation, from the second on: one page is open at a time, and each of them is a click away.
 * As many as have room, the one that is open always among them; the rest behind a number. */
function Opened({ p, onGo }: { p: Page; onGo: (url: string) => void }) {
  const row = useRef<HTMLElement>(null), more = useRef<HTMLButtonElement>(null), [room, setRoom] = useState(0), [menu, setMenu] = useState<{ x: number; y: number } | null>(null), [font, setFont] = useState("12px sans-serif");
  useLayoutEffect(() => { const el = row.current!, read = () => setRoom(el.clientWidth), seen = new ResizeObserver(read); read(); setFont(`12px ${getComputedStyle(el).fontFamily}`); seen.observe(el); return () => seen.disconnect(); }, []);
  const now = siteOf(p.url), open = (b: Been) => siteOf(b.url) === now, widths = p.been.map((b) => wide(b, font) + 2), sum = (n: number) => widths.slice(0, n).reduce((a, w) => a + w, 0);
  let fit = p.been.length; if (sum(fit) > room) while (fit > 1 && sum(fit) > room - MORE) fit--;
  const at = p.been.findIndex(open), shown = p.been.slice(0, fit), rest = p.been.length - fit;
  if (at >= fit) { let free = room - MORE - widths[at]; shown.length = 0; for (let i = 0; i < p.been.length && free >= widths[i] && shown.length < fit; i++) { if (i === at) break; shown.push(p.been[i]); free -= widths[i]; } shown.push(p.been[at]); }
  const left = p.been.length - shown.length, go = (b: Been) => { setMenu(null); if (!open(b) || b.failed) onGo(b.url); };
  const said = (b: Been) => (b.failed ? `${b.failed} Click to try again` : [b.title, farSaid(b.url)?.whole ?? b.url].filter(Boolean).join("\n"));
  return (
    <nav ref={row} aria-label="Sites opened here" className="tz-fade -my-0.5 flex h-6 flex-none items-center gap-0.5 overflow-hidden">
      {room > 0 && shown.map((b) => (
        <button key={siteOf(b.url)} onClick={() => go(b)} aria-current={open(b) ? "page" : undefined} title={said(b)} style={{ maxWidth: CHIP }} className={`tz-fade ${chip} ${open(b) ? "bg-hover text-ink" : "text-muted hover:bg-hover hover:text-ink"}`}>
          {b.failed && <Unplug size={12} strokeWidth={1.5} className="flex-none text-faint" aria-label="Did not open:" />}<span className="truncate">{called(b.url)}</span></button>))}
      {rest > 0 && left > 0 && <button ref={more} aria-haspopup="menu" aria-expanded={!!menu} aria-label={`${left} more sites`} title="All sites opened here" onClick={(e) => { const r = e.currentTarget.getBoundingClientRect(); setMenu(menu ? null : { x: r.right - 300, y: r.bottom + 6 }); }} className={`${chip} tabular-nums text-muted hover:bg-hover hover:text-ink`}>+{left}</button>}
      {menu && <PopMenu at={menu} label="Sites opened here" anchor={more.current} onClose={() => setMenu(null)}>
        {p.been.map((b) => <button key={siteOf(b.url)} role="menuitem" onClick={() => go(b)} className={`${menuItem} w-[290px]`}>{b.failed ? <Unplug size={14} strokeWidth={1.5} className="flex-none text-faint" /> : <Globe size={14} strokeWidth={1.5} className="flex-none text-muted" />}
          <span className="max-w-[55%] flex-none truncate">{called(b.url)}</span><span className="min-w-0 flex-1 truncate text-[11.5px] text-faint">{b.failed ? "Did not open" : b.title}</span>{open(b) && <Check size={14} strokeWidth={1.75} className="flex-none" aria-label="open now" />}</button>)}
      </PopMenu>}
    </nav>
  );
}

/** The address: its host in ink, the rest in grey; a click takes it whole to type over. Reload is in it, at its end, and before
 * it, as long as the page plays something or is not to, its speaker. A page of another computer's says whose it is before its
 * name there: "localhost:5173" is a different thing on each of them. */
function Address({ p, pc, onGo, onReload, onMute }: { p: Page; pc?: Pc; onGo: (typed: string) => void; onReload: () => void; onMute: (on: boolean) => void }) {
  const [typed, setTyped] = useState<string | null>(null), box = useRef<HTMLInputElement>(null), { host, rest } = addressSaid(p.url), local = /^(localhost|127\.|\[::1)/.test(host), Mark = local ? Server : Globe;
  const there = pc && farSaid(p.url), whole = there ? there.typed : p.url;
  return (
    <form onSubmit={(e) => { e.preventDefault(); const t = (typed ?? "").trim(); setTyped(null); box.current?.blur(); if (t && !(there && t === whole)) onGo(t); else if (t) onReload(); }}
      className={`@container relative mx-1 flex h-7 min-w-0 flex-1 items-center gap-1.5 rounded-[7px] border border-line bg-field pr-0.5 text-[12.5px] focus-within:border-accent ${there ? "pl-[3px]" : "pl-2"}`}>
      {there ? <span title={pc.off ? `On ${pc.full}, which is offline` : `Comes live from ${pc.full}`} className={`flex h-5 max-w-[45%] flex-none items-center gap-1 rounded-[5px] border px-[5px] text-[11px] font-medium ${pc.off ? "border-dashed border-line-strong text-faint" : "border-line-strong bg-card text-muted"}`}><Monitor size={11} strokeWidth={1.75} aria-hidden="true" className="flex-none" /><span className="hidden min-w-0 truncate @[210px]:inline">{pc.name}</span></span>
        : <Mark size={13} strokeWidth={1.5} className="flex-none text-faint" />}
      <span className="relative flex min-w-0 flex-1 items-center">
      <input ref={box} data-address aria-label="Address" spellCheck={false} autoCapitalize="off" autoCorrect="off" placeholder={pc ? `An address, or a port on ${pc.name}` : "Search or type an address"} value={typed ?? whole}
        onFocus={(e) => { const el = e.currentTarget; setTyped(whole); requestAnimationFrame(() => { if (document.activeElement === el) el.select(); }); }} onBlur={() => setTyped(null)} onChange={(e) => setTyped(e.target.value)}
        onKeyDown={(e) => { if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); setTyped(null); e.currentTarget.blur(); } }}
        className={`w-full min-w-0 bg-transparent text-ink outline-none placeholder:text-faint ${typed === null && p.url ? "text-transparent" : ""}`} />
      {typed === null && p.url && <span aria-hidden="true" className="pointer-events-none absolute inset-0 flex items-center overflow-hidden whitespace-nowrap">{there ? <>{there.before && <span className="tz-ltrunc min-w-0 text-muted"><bdi dir="ltr">{there.before}</bdi></span>}<span className={`truncate text-ink ${there.before ? "flex-none max-w-full" : "min-w-0"}`}>{there.name}</span><span className="min-w-0 truncate text-muted">{there.after}</span></>
        : <><span className="text-ink">{host}</span><span className="min-w-0 truncate text-muted">{rest}</span></>}</span>}</span>
      {p.url && p.sound && <button type="button" onClick={() => onMute(p.sound === "on")} aria-pressed={p.sound === "off"} aria-label="Sound off" title={p.sound === "on" ? "Turn this page’s sound off" : "Turn this page’s sound on"} className="tz-fade grid size-6 flex-none place-items-center rounded text-muted hover:text-ink">{p.sound === "on" ? <Volume2 size={13.5} strokeWidth={1.6} /> : <VolumeX size={13.5} strokeWidth={1.6} />}</button>}
      {p.url && <button type="button" onClick={onReload} aria-label={p.loading ? "Stop" : "Reload"} title={p.loading ? "Stop" : "Reload"} className="grid size-6 flex-none place-items-center rounded text-faint hover:text-ink">{p.loading ? <X size={13} strokeWidth={1.6} /> : <RotateCw size={13} strokeWidth={1.6} />}</button>}
    </form>
  );
}

/** Where the page lies. As wide as the panel, or at a device's width: laid out at that width, and drawn smaller where the
 * panel has less. The shell is told the box whenever it moves (the panel slides, its edge is dragged). */
function Frame({ tid, p }: { tid: string; p: Page }) {
  const room = useRef<HTMLDivElement>(null), box = useRef<HTMLDivElement>(null), [at, setAt] = useState({ w: 0, h: 0 });
  useLayoutEffect(() => { const el = room.current!, read = () => setAt({ w: el.clientWidth, h: el.clientHeight }), seen = new ResizeObserver(read); read(); seen.observe(el); return () => seen.disconnect(); }, []);
  const { w, h } = SIZES[p.size], fit = !w, pad = fit ? 0 : 12, cap = fit ? 0 : 26, scale = fit ? 1 : Math.min(1, (at.w - 2 * pad) / w!), tall = at.h - cap - pad, high = fit ? at.h : Math.min(h! * scale, tall);
  const how = useRef({ r: 0, zoom: 1 }), still = useStill(tid); how.current = { r: fit ? 7 : 8, zoom: scale };
  useLayoutEffect(() => follow(tid, box.current!, () => how.current), [tid]);
  return (
    <div ref={room} className={`absolute inset-0 ${fit ? "" : "bg-desk"}`}>
      {!fit && <div className="flex h-[26px] items-center justify-center gap-1.5 text-[11.5px] tabular-nums text-faint">{SIZES[p.size].name}, {w} px wide{scale < 0.995 && <span>at {Math.round(scale * 100)}%</span>}</div>}
      <div ref={box} data-web className={`mx-auto bg-white ${fit ? "h-full w-full" : "rounded-lg shadow-[0_0_0_1px_var(--line-strong)]"}`} style={fit ? undefined : { width: w! * scale, height: high }}>
        {still && <img src={still} alt="" className={`h-full w-full object-cover object-top ${fit ? "" : "rounded-lg"}`} />}
      </div>
    </div>
  );
}

/** A page that did not open: what went wrong in words, and the way to try again. */
function Failed({ p, pc, onAgain }: { p: Page; pc?: Pc; onAgain: () => void }) {
  const { host } = addressSaid(p.url), here = /^(localhost|127\.|\[::1)/.test(host), there = pc && farSaid(p.url);
  return (
    <div className="tz-fade absolute inset-0 grid place-items-center overflow-y-auto p-6 text-center">
      <div className="max-w-[320px]"><Unplug size={20} strokeWidth={1.5} className="mx-auto text-muted" aria-hidden="true" />
        <div className="mt-2.5 text-[13.5px] font-medium text-ink [overflow-wrap:anywhere]">{there?.name ?? host} did not open</div>
        <p className="mt-1 text-[12.5px] leading-relaxed text-muted">{there && pc.off ? `${pc.name} is offline. The page opens by itself once it is back.` : there?.page.server && /answers/.test(p.failed) ? `Nothing answers there on ${pc!.name}. Is the server running?` : here && !there ? "Nothing answers there. Is the server running?" : `${p.failed.replace(/[.\s]+$/, "").replace(/^./, (c) => c.toUpperCase())}.`}</p>
        <button onClick={onAgain} className={`${quietButton} mt-3.5`}>Try again</button></div>
    </div>
  );
}

/** Whose the page is, in one line, and the button that changes it. Always there: nothing moves when the agent starts. */
function Whose({ tid, p, pc, gone }: { tid: string; p: Page; pc?: Pc; gone?: boolean }) {
  const small = "!py-[2px] !text-[12px] flex-none", dot = (c: string) => <span aria-hidden="true" className={`mx-[3px] size-1.5 flex-none rounded-full ${c}`} />;
  const [icon, said, act]: [ReactNode, ReactNode, ReactNode?] = !p.url ? [null, pc ? `Sealed all the way from ${pc.name}, like its chats.` : "Signing in here does not touch your own browser."]
    : p.failed && p.holder === "you" ? [null, "Nothing is open here yet."]
    : p.holder === "agent" ? [dot("bg-live shadow-[0_0_0_3px_var(--live-soft)]"), <span className="tz-live">{p.doing || "tazuna works here"}</span>, <button onClick={() => void browser.take(tid)} title="tazuna stops where it is and waits. A click into the page does the same" className={`${quietButton} ${small}`}>Take over</button>]
    : p.holder === "taken" ? [<Hand size={13} strokeWidth={1.6} className="flex-none text-accent-ink" />, <span className="text-ink-2">It is yours. tazuna waits.</span>, <button onClick={() => void browser.give(tid)} title="tazuna looks at the page again and goes on" className={`${accentButton} ${small}`}>Give it back</button>]
    : p.holder === "login" ? [<KeyRound size={13} strokeWidth={1.6} className="flex-none text-warn" />, <span className="text-ink-2">Yours to sign in. tazuna goes on once you are in.</span>]
    : p.holder === "asks" ? [dot("bg-warn"), <span className="text-ink-2">Waits for your answer to its question.</span>]
    : p.picking ? [<SquareMousePointer size={13} strokeWidth={1.6} className="flex-none text-accent-ink" />, <span className="text-ink-2">Click what you mean. It goes into your message.</span>, <button onClick={() => void browser.pick(tid, false)} className={`${quietButton} ${small}`}>Cancel</button>]
    : gone ? [<span aria-hidden="true" className="mx-[3px] size-[7px] flex-none rounded-full border-[1.5px] border-control" />, <span className="text-ink-2">{pc!.name} is offline. This is the page as it was.</span>]
    : pc ? [null, farPage(p.url) ? `Live from ${pc.name}. It changes here as it changes there.` : `This page is only yours. The chat on ${pc.name} does not see it.`]
    : [null, "tazuna looks at this page only when you ask."];
  return <div role="status" className="flex h-7 flex-none items-center gap-2 px-0.5 text-[12px] text-faint">{icon}<span className="min-w-0 flex-1 truncate">{said}</span>{act}</div>;
}

const head = "px-3 pb-1 pt-4 text-[11.5px] font-medium text-faint", line = "mx-1 flex w-[calc(100%-8px)] items-center gap-2.5 rounded-md px-2 py-[7px] text-left hover:bg-hover";
const EXAMPLES = ["Open my saved posts, sort them into folders by topic and remove the ones that are gone", "Look at localhost:5173/cart on a phone's width and fix what is cut off"];

/** Nothing open yet: what runs on this computer, what was open lately, and what could be asked. */
function Empty({ p, onGo, onAsk }: { p: Page; onGo: (url: string) => void; onAsk?: (text: string) => void }) {
  return (
    <div className="absolute inset-0 overflow-y-auto pb-3 [scrollbar-width:thin]">
      <div className="px-3 pt-4"><div className="text-[13.5px] font-medium text-ink">One page, for you and tazuna</div>
        <p className="mt-0.5 text-[12.5px] leading-relaxed text-muted">Open something yourself, or ask for something to be done on a page. You see every step, and can take over at any moment.</p></div>
      {onAsk && <><div className={head}>Ask, for example</div>{EXAMPLES.map((t) => <button key={t} onClick={() => onAsk(t)} title="Puts it into the message box" className={`${line} !items-start text-[12.5px] leading-snug text-ink`}><MessageSquare size={14} strokeWidth={1.5} className="mt-px flex-none text-muted" /><span className="min-w-0 flex-1">{t}</span></button>)}</>}
      {p.servers.length > 0 && <><div className={head}>Running on this computer</div>{p.servers.map((s) => <button key={s.url} onClick={() => onGo(s.url)} className={line}><Server size={14} strokeWidth={1.5} className="flex-none text-muted" />
        <span className="min-w-0 flex-1 truncate text-[12.5px] tabular-nums text-ink">{addressSaid(s.url).host}</span><span className="min-w-0 truncate text-[12px] text-faint">{s.what}</span></button>)}</>}
      {p.lately.length > 0 && <><div className={head}>Lately</div>{p.lately.map((s) => <button key={s.url} onClick={() => onGo(s.url)} title={s.url} className={line}><Globe size={14} strokeWidth={1.5} className="flex-none text-muted" />
        <span className="min-w-0 flex-1 truncate text-[12.5px] text-ink">{s.title}</span><span className="min-w-0 truncate text-[12px] text-faint">{addressSaid(s.url).host}</span></button>)}</>}
    </div>
  );
}

/** Nothing open yet, in a conversation on another computer: the pages it made, and what runs there. */
function FarEmpty({ p, far, onGo }: { p: Page; far: Far; onGo: (url: string) => void }) {
  const { pc, made } = far, [servers, setServers] = useState<{ port: number; what: string }[] | null>(null), all = pc.may === "write" && !pc.off;
  const look = useCallback(() => { if (all) core.farServers(pc.id).then(setServers, () => setServers([])); else setServers(null); }, [pc.id, all]);
  // (a server just started there is here when you come back to look)
  useEffect(() => { look(); window.addEventListener("focus", look); return () => window.removeEventListener("focus", look); }, [look]);
  const cut = (path: string) => { const i = Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\")); return [path.slice(i + 1), path.slice(0, Math.max(0, i))]; };
  return (
    <div className="absolute inset-0 overflow-y-auto pb-3 [scrollbar-width:thin]">
      <div className="px-3 pt-4"><div className="text-[13.5px] font-medium text-ink">Pages from {pc.name}</div>
        <p className="mt-0.5 text-[12.5px] leading-relaxed text-muted">{pc.off ? `${pc.name} is offline. Its pages open here once it is back.` : "What this chat makes there opens here, and so does what runs there. Nothing to set up, nothing goes online."}</p></div>
      <div className={head}>From this chat</div>
      {made.length ? made.slice(0, 12).map((path) => { const [name, dir] = cut(path); return <button key={path} disabled={pc.off} onClick={() => far.open(path)} title={path} className={`${line} disabled:opacity-50`}><FileText size={14} strokeWidth={1.5} className="flex-none text-muted" />
        <span className="max-w-[70%] flex-none truncate text-[12.5px] text-ink">{name}</span><span className="tz-ltrunc min-w-0 flex-1 text-[12px] text-faint"><bdi dir="ltr">{dir}</bdi></span></button>; })
        : <p className="px-3 py-1 text-[12.5px] leading-relaxed text-muted">Web pages, PDFs and drawings it makes stand here.</p>}
      {pc.may === "read" ? <><div className={head}>Running on {pc.name}</div><p className="px-3 py-1 text-[12.5px] leading-relaxed text-muted">{pc.name} lets its chats only be read here. To open what runs there too, choose “Read and answer” on it: Settings, Sync.</p></>
        : servers && servers.length > 0 && <><div className={head}>Running on {pc.name}</div>{servers.map((s) => <button key={s.port} onClick={() => far.open(String(s.port))} className={`tz-fade ${line}`}><Server size={14} strokeWidth={1.5} className="flex-none text-muted" />
        <span className="flex-none text-[12.5px] tabular-nums text-ink">localhost:{s.port}</span><span className="min-w-0 flex-1 truncate text-[12px] text-faint">{s.what}</span></button>)}</>}
      {p.lately.length > 0 && <><div className={head}>Lately</div>{p.lately.map((s) => <button key={s.url} onClick={() => onGo(s.url)} title={s.url} className={line}><Globe size={14} strokeWidth={1.5} className="flex-none text-muted" />
        <span className="min-w-0 flex-1 truncate text-[12.5px] text-ink">{s.title}</span><span className="min-w-0 truncate text-[12px] text-faint">{addressSaid(s.url).host}</span></button>)}</>}
    </div>
  );
}

/** What each site may do here, and where the user is signed in: kept apart from their own browser, taken back with a click. */
function Sites({ tid, p, onBack }: { tid: string; p: Page; onBack: () => void }) {
  return (
    <div className="tz-fade absolute inset-0 overflow-y-auto pb-3 [scrollbar-width:thin]">
      <button onClick={onBack} className="mx-1 mt-1.5 flex items-center gap-1 rounded-md py-1 pl-1 pr-2 text-[13px] font-medium text-ink hover:bg-hover"><ChevronLeft size={15} strokeWidth={1.6} className="text-muted" />Sites and sign-ins</button>
      <p className="px-3 pt-1 text-[12.5px] leading-relaxed text-muted">Where tazuna may work without asking first. Before it sends, buys or deletes something it asks on every site, unless the conversation has full access.</p>
      {p.sites.length === 0 && <p className="px-3 pt-3 text-[12.5px] text-faint">None yet.</p>}
      <div className="mt-2 px-1">{p.sites.map((s) => (
        <div key={s.host} className="group/site flex min-h-11 items-center gap-2.5 rounded-md px-2 hover:bg-hover">
          {s.local ? <Server size={14} strokeWidth={1.5} className="flex-none text-muted" /> : <Globe size={14} strokeWidth={1.5} className="flex-none text-muted" />}
          <span className="min-w-0 flex-1"><span className="block truncate text-[12.5px] text-ink">{s.host}</span><span className="block truncate text-[11.5px] text-faint">{s.local ? "This computer: never asked" : s.signedIn ? "You are signed in" : "Not signed in"}</span></span>
          {!s.local && <><button onClick={() => void browser.site(tid, s.host, s.may === "always" ? "ask" : "always")} title="Click to change" className="flex-none rounded px-1.5 py-0.5 text-[12px] text-ink-2 hover:bg-press hover:text-ink">{s.may === "always" ? "Always allowed" : "Asks first"}</button>
            <button onClick={() => void browser.site(tid, s.host, "forget")} aria-label={`Forget ${s.host}`} title="Forget it: signs you out here, and takes the permission back" className="grid size-6 flex-none place-items-center rounded text-faint hover:bg-press hover:text-ink"><X size={13} strokeWidth={1.6} /></button></>}
        </div>))}</div>
    </div>
  );
}
