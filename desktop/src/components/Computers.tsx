import { Check, ChevronDown, LoaderCircle, Monitor } from "lucide-react";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { shortName, type Computer } from "../lib/computers";
import { onMac } from "../lib/types";
import { PopMenu, menuRow, quietButton, rovingKeys } from "./Controls";
import { agoSaid } from "../lib/sync";

// The conversations of the user's other computers, beside this one's: the switch over the list, the computer's name where
// conversations of several stand together, and what is said while one can't be reached.
export const THIS = onMac ? "This Mac" : "This PC";
const label = (c: Computer) => (c.here ? THIS : shortName(c.name));
type Now = { working: number; asking: number };

const ago = (seen: number) => agoSaid(seen * 1000);

/** How a computer is, beside its name: away, waiting for you, at work; nothing where there is nothing to say. (On the switch no
 * question is marked: "Needs you" under it lists those of every computer.) */
function How({ c, now, asks }: { c: Computer; now?: Now; asks?: boolean }) {
  if (!c.here && !c.on) return <span title={`${c.name} is offline`} className="size-[7px] flex-none rounded-full border-[1.5px] border-control" />;
  if (asks && now?.asking) return <span title={`${now.asking} ${now.asking === 1 ? "needs" : "need"} you`} className="size-1.5 flex-none rounded-full bg-warn" />;
  if (now?.working) return <LoaderCircle size={11} strokeWidth={2} className="flex-none animate-spin text-live" aria-hidden="true" />;
  return null;
}
const said = (c: Computer, now?: Now) => [label(c), !c.here && !c.on && "offline", now?.asking && `${now.asking} need you`, now?.working && `${now.working} at work`].filter(Boolean).join(", ");

/** Whose conversations the list shows. Up to three are keys side by side; from four on their names would be cut to nothing, and
 * it is a menu. */
export function ComputerSwitch({ list, at, now, onPick }: { list: Computer[]; at: string | null; now: (id: string | null) => Now; onPick: (id: string | null) => void }) {
  const ids = list.map((c) => (c.here ? null : c.id)), i = Math.max(0, ids.indexOf(at)), track = useRef<HTMLDivElement>(null);
  const [thumb, setThumb] = useState<{ left: number; width: number } | null>(null), [menu, setMenu] = useState<{ x: number; y: number } | null>(null);
  const measure = () => { const b = track.current?.querySelectorAll<HTMLElement>("[role=tab]")[i]; setThumb(b ? { left: b.offsetLeft, width: b.offsetWidth } : null); };
  useLayoutEffect(measure, [i, list.length]);
  useEffect(() => { const el = track.current; if (!el) return; const ro = new ResizeObserver(measure); ro.observe(el); return () => ro.disconnect(); }, [i, list.length]);
  if (list.length > 3) {
    const c = list[i];
    return <>
      <button aria-haspopup="menu" aria-expanded={!!menu} title="Whose conversations are shown" onClick={(e) => { const r = e.currentTarget.getBoundingClientRect(); setMenu(menu ? null : { x: r.left, y: r.bottom + 4 }); }}
        className="mb-1 flex w-full items-center gap-2 rounded-md bg-field px-[9px] py-[6px] text-left font-medium text-ink shadow-[inset_0_0_0_1px_var(--line)] hover:bg-hover">
        <Monitor size={15} strokeWidth={1.5} className="flex-none text-muted" aria-hidden="true" /><span className="min-w-0 truncate">{label(c)}</span><How c={c} />
        <ChevronDown size={14} strokeWidth={1.5} className="ml-auto flex-none text-faint" aria-hidden="true" />
      </button>
      {menu && <PopMenu at={menu} label="Computers" onClose={() => setMenu(null)}>{list.map((x, k) => (
        <button key={x.id} role="menuitemradio" aria-checked={k === i} onClick={() => { setMenu(null); onPick(ids[k]); }} className={`${menuRow} items-center py-[5px] text-ink`}>
          <span className="w-3.5 flex-none text-accent">{k === i && <Check size={14} strokeWidth={1.75} />}</span>
          <span className="min-w-0 flex-1 truncate pr-4">{label(x)}</span>
          <span className="flex items-center gap-1.5 text-[11.5px] text-faint">{!x.here && !x.on ? "offline" : now(ids[k]).asking ? "needs you" : ""}<How c={x} now={now(ids[k])} asks /></span>
        </button>))}</PopMenu>}
    </>;
  }
  return (
    <div ref={track} role="tablist" aria-label="Computers" onKeyDown={(e) => rovingKeys(e, ids, i, onPick)} className="relative mb-1 flex flex-none rounded-[7px] bg-field p-0.5 text-[12.5px] shadow-[inset_0_0_0_1px_var(--line)]">
      {thumb && <span aria-hidden="true" className="tz-seg-thumb" style={{ left: thumb.left, width: thumb.width, top: 2, bottom: 2 }} />}
      {list.map((c, k) => {
        const away = !c.here && !c.on;
        return <button key={c.id} role="tab" aria-selected={k === i} aria-label={said(c, now(ids[k]))} title={away ? `${c.name} is offline${c.seen ? `, last seen ${ago(c.seen)}` : ""}` : c.name} tabIndex={k === i ? 0 : -1} onClick={() => onPick(ids[k])}
          className={`relative z-[1] flex min-w-0 flex-1 items-center justify-center gap-1.5 rounded-[5px] px-2 py-[4px] hover:bg-transparent ${k === i ? `font-medium ${away ? "text-muted" : "text-ink"}` : away ? "text-faint hover:text-muted" : "text-muted hover:text-ink"}`}>
          <span className="truncate">{label(c)}</span>{(away || k !== i) && <How c={c} now={now(ids[k])} />}</button>;
      })}
    </div>
  );
}

/** A conversation's computer, where those of several stand together and over the conversation itself. */
export function OnComputer({ name, off, icon }: { name: string; off?: boolean; icon?: boolean }) {
  return <span title={off ? `On ${name}, which is offline` : `Runs on ${name}`} className={`inline-flex flex-none items-center gap-1 rounded-[5px] border px-[5px] align-baseline text-[11px] font-medium leading-[16px] ${off ? "border-dashed border-line-strong text-faint" : "border-line-strong text-muted"}`}>
    {icon && <Monitor size={11} strokeWidth={1.75} aria-hidden="true" />}{shortName(name)}</span>;
}

/** Over the list of a computer that can't be reached. */
export function AwayNote({ c }: { c: Computer }) {
  return <p role="status" className="tz-fade px-[9px] pb-1 pt-2 text-[12px] leading-[1.45] text-muted"><span className="font-medium text-ink-2">{shortName(c.name)} is offline</span>{c.seen ? `, last seen ${ago(c.seen)}` : ""}. What you opened here before can still be read.</p>;
}

/** Its conversations are not open to this computer yet, or it said no. */
export function NotShared({ c, onAsk, onLeave }: { c: Computer; onAsk?: () => void; onLeave?: () => void }) {
  return (
    <div className="tz-fade mt-3 px-[9px] text-[12.5px] leading-[1.5] text-muted">
      {c.may === "asks" ? <>
        <p className="font-medium text-ink">Say yes on {shortName(c.name)}</p>
        <p className="mt-1">It shows this number too:</p>
        <p role="status" className="my-2.5 font-mono text-[24px] leading-none tracking-[.04em] text-ink">{c.number}</p>
        <button onClick={onLeave} className={quietButton}>Cancel</button>
      </> : <>
        <p className="font-medium text-ink">See {shortName(c.name)}'s chats here</p>
        <p className="mt-1">They stay on {shortName(c.name)} and run there. You read and answer them from {THIS.replace("This", "this")}.</p>
        <button onClick={onAsk} disabled={!c.on} className={`mt-3 ${quietButton}`}>Ask {shortName(c.name)}</button>
        {!c.on && <p className="mt-2 text-[12px] text-faint">It is offline now.</p>}
      </>}
    </div>
  );
}

/** In the message box's place, where nothing can be sent. `fresh`: nothing was in it yet; `busy`: it was at work when the
 * computer went out of reach. */
export function ReadOnly({ c, fresh, busy, onHere }: { c: Computer; fresh?: boolean; busy?: boolean; onHere?: () => void }) {
  const n = shortName(c.name);
  return (
    <div className="w-full px-7 pb-4">
      <div role="status" className="tz-fade mx-auto flex max-w-[700px] items-center gap-3 rounded-xl border border-dashed border-line-strong px-4 py-3 text-[13px] leading-[1.5] text-muted">
        <Monitor size={16} strokeWidth={1.5} className="flex-none text-faint" aria-hidden="true" />
        {c.on ? <span className="min-w-0 flex-1"><b className="font-medium text-ink">Only for reading.</b> To answer too, allow it on {n}: Settings, Sync.</span>
          : <span className="min-w-0 flex-1"><b className="font-medium text-ink">{n} is offline.</b> {fresh ? "You can start here once it is back." : <>{busy ? "It was at work here and may go on there; you see" : "You see"} the chat as it was {c.seen ? ago(c.seen) : "last"}.</>}</span>}
        {fresh && !c.on && <button onClick={onHere} className={quietButton}>New chat on {THIS.replace("This", "this")}</button>}
      </div>
    </div>
  );
}
