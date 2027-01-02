import { ArchiveRestore, Ellipsis, FolderOpen, Layers, List, type LucideIcon, MessageSquare, Plus, Search, Trash2, X } from "lucide-react";
import { Fragment, useEffect, useLayoutEffect, useRef, useState, type HTMLAttributes, type ReactNode, type RefObject } from "react";
import { useDialog } from "../lib/dialog";
import { bare } from "../lib/computers";
import { keysOf, tilde, type Thread } from "../lib/types";
import { dialogShell, quietButton } from "./Controls";
import { dayOf, MoreButton, when, type Open } from "./Sidebar";

// All conversations, as a window in the middle (the user, 2027-01-02: the slim sidebar opened to a wide list, and only its own
// button shut that again). Like Settings: the places at the left, what is in the chosen one at the right; Esc, a press beside it
// or choosing a conversation shuts it. Made by Sidebar.tsx from the same rows, menus and drags as the full sidebar's list.

/** Where conversations are: the plain chats, a folder, or a project of either (under it). */
export type Place = { key: string; kind: "chats" | "folder" | "group"; name: string; before?: string; /** its folder on disk */ path?: string; threads: Thread[]; /** how many it has, with those not sent yet */ count: number; pending?: number };

export const ALL = "all";
const REMOVED = "removed", ICON: Record<Place["kind"], LucideIcon> = { chats: MessageSquare, folder: FolderOpen, group: Layers };
/** How many rows are drawn at first, and with each "Show more". */
const ROWS = 60;

export function ChatsWindow({ at, onAt, onClose, onSearch, switcher, blocked, note, places, open, pinned, recent, removed, removedTotal, onMoreRemoved, onRestore, onMore, home, rowOf, openRow, list, listRef, navRef, settle, dragging, dropOf, naming, onMenu, onNew }: {
  /** the place shown, by its key; one that is gone shows all */ at: string; onAt: (key: string) => void;
  onClose: () => void; /** to the search of what was said in them */ onSearch: (q: string) => void;
  /** whose conversations: shown once there is more than one computer; `blocked`: why none of that one can be shown; `note`: what to know about them */
  switcher?: ReactNode; blocked?: ReactNode; note?: ReactNode;
  places: Place[]; /** the ones open now, by what they need */ open: (readonly [string, Open[]])[]; pinned: Thread[]; /** every other, newest first */ recent: Thread[];
  removed: Thread[]; removedTotal: number; onMoreRemoved?: () => void; onRestore?: (t: Thread, open: boolean) => void;
  /** the older ones of a place, which the core holds back until asked */ onMore?: (p: Place) => void;
  home?: string | null;
  rowOf: (t: Thread, at?: string) => ReactNode; openRow: (o: Open) => ReactNode;
  list: HTMLAttributes<HTMLDivElement>; listRef: RefObject<HTMLDivElement | null>; navRef: RefObject<HTMLElement | null>; /** one Tab stop for the rows there are now */ settle: () => void; dragging: boolean;
  /** what makes a place's row take a dropped conversation, and a project's own row be dragged */ dropOf: (p: Place) => HTMLAttributes<HTMLElement> & { className?: string };
  /** the box for a project's name: in the place of its row while it is renamed, or after the place a new one is made in */ naming: (p: Place) => { instead?: ReactNode; after?: ReactNode };
  /** a place's menu: opened on its row, or by the button beside its name */ onMenu: (p: Place, at: { x: number; y: number }) => void;
  onNew: (p: Place) => (() => void) | undefined;
}) {
  const [q, setQ] = useState(""), [cap, setCap] = useState(ROWS);
  const place = places.find((p) => p.key === at) ?? null, where = place ? place.key : at === REMOVED && removed.length ? REMOVED : ALL;
  const dialog = useDialog(), field = useRef<HTMLInputElement>(null), close = useRef(onClose);
  close.current = onClose;
  useEffect(() => {
    // (a name being typed, a question on a row, a menu and a drag have an Esc of their own)
    const esc = (e: KeyboardEvent) => { if (e.key === "Escape" && !e.defaultPrevented && !e.isComposing && e.keyCode !== 229) { e.preventDefault(); close.current(); } };
    window.addEventListener("keydown", esc);
    return () => window.removeEventListener("keydown", esc);
  }, []);
  const go = (key: string) => { onAt(key); setCap(ROWS); if (key === REMOVED) onMoreRemoved?.(); };
  useLayoutEffect(() => { if (listRef.current) listRef.current.scrollTop = 0; }, [where, q]);

  const words = q.toLowerCase().split(/\s+/).filter(Boolean);
  // (by its ID too, from its start: "64" found the chats with a 64 somewhere in theirs)
  const hit = (code: string | null | undefined, ...of: (string | undefined)[]) => { const t = of.filter(Boolean).join(" ").toLowerCase(), id = (w: string) => w.length > 2 && !!code?.startsWith(w); return words.every((w) => t.includes(w) || id(w) || (w === "chat" && words.some(id))); };
  const found = (t: Thread) => !words.length || hit(t.handle, t.title, t.full, t.place, t.group);
  const lifted = where === ALL ? open.map(([head, l]) => [head, l.filter((o) => hit(null, o.title, o.place))] as const).filter(([, l]) => l.length) : [];
  const top = where === ALL ? pinned.filter(found) : [], rows = (where === ALL ? recent : where === REMOVED ? removed : place!.threads).filter(found);
  const shown = rows.slice(0, cap), none = !rows.length && !top.length && !lifted.length;
  // the ones the core still holds back, of this place or of all of them
  const held = (where === ALL ? places.filter((p) => p.kind !== "group") : place ? [place] : []).filter((p) => p.count > p.threads.length), older = held.reduce((n, p) => n + p.count - p.threads.length, 0);
  const rest = rows.length - shown.length + (words.length ? 0 : older);

  // Enter in the field opens the first one, which looks chosen while something is typed there
  const first = () => listRef.current?.querySelector<HTMLElement>("[data-nav]");
  useLayoutEffect(() => { for (const x of listRef.current?.querySelectorAll("[data-enter]") ?? []) x.removeAttribute("data-enter"); if (words.length) first()?.setAttribute("data-enter", ""); settle(); });
  const navKeys = (e: React.KeyboardEvent<HTMLElement>) => {
    if ((e.target as Element).closest("input") || e.metaKey || e.ctrlKey || e.altKey) return;
    const all = [...e.currentTarget.querySelectorAll<HTMLElement>("[data-nav]")], i = all.indexOf((e.target as Element).closest<HTMLElement>("[data-nav]")!);
    const to = { ArrowDown: i + 1, ArrowUp: i - 1, Home: 0, End: all.length - 1 }[e.key];
    if (e.key === "ArrowRight") { e.preventDefault(); first()?.focus(); }
    if (to === undefined || i < 0) return;
    e.preventDefault(); const x = all[Math.max(0, Math.min(all.length - 1, to))]; x.click(); x.focus();
  };
  const listKeys = (e: React.KeyboardEvent<HTMLDivElement>) => {
    const t = e.target as HTMLElement;
    if (t.closest("input") || e.metaKey || e.ctrlKey || e.altKey) return;
    if (e.key === "ArrowUp" && t === first()) { e.preventDefault(); field.current?.focus(); return; }
    if (e.key === "ArrowLeft" && t.matches("[data-nav]")) { e.preventDefault(); navRef.current?.querySelector<HTMLElement>("[tabindex='0']")?.focus(); return; }
    // what is typed on a row goes into the field
    if (e.key.length === 1 && e.key !== " " && !e.nativeEvent.isComposing) { field.current?.focus(); return; }
    list.onKeyDown?.(e);
  };

  const navRow = (key: string, I: LucideIcon, name: ReactNode, count: number, more: HTMLAttributes<HTMLElement> & { className?: string } = {}, sub = false) => {
    const on = where === key, { className = "", ...rest } = more;
    return <a data-nav role="button" tabIndex={on ? 0 : -1} aria-current={on ? "page" : undefined} onClick={() => go(key)} onKeyDown={(e) => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); go(key); } }} {...rest}
      className={`flex min-h-[30px] flex-none items-center gap-2 rounded-md pr-2.5 text-[13px] ${sub ? "pl-[28px]" : "pl-2.5"} ${on ? "bg-selected font-medium text-ink" : "text-ink-2 hover:bg-hover"} ${className}`}>
      <I size={14} strokeWidth={1.5} aria-hidden="true" className={`flex-none ${on ? "text-accent-ink" : "text-faint"}`} /><span data-tip-text className="min-w-0 flex-1 truncate">{name}</span>
      {count > 0 && <span className="flex-none text-[11.5px] font-normal tabular-nums text-faint">{count}</span>}</a>;
  };
  const placeRow = (p: Place) => {
    const box = naming(p), menu = (e: React.MouseEvent | React.KeyboardEvent, x: number, y: number) => { e.preventDefault(); onMenu(p, { x, y }); };
    return <Fragment key={p.key}>{box.instead ?? navRow(p.key, ICON[p.kind], <>{p.before && <span className="font-normal text-faint">{p.before}</span>}{p.name}</>, p.count, { ...dropOf(p), title: p.path ? tilde(bare(p.path), home) : p.name,
      onContextMenu: (e) => menu(e, e.clientX, e.clientY),
      onKeyDownCapture: (e) => { if (e.key === "ContextMenu" || (e.shiftKey && e.key === "F10")) { const r = e.currentTarget.getBoundingClientRect(); menu(e, r.left + 12, r.bottom - 4); } } }, p.kind === "group")}{box.after}</Fragment>;
  };
  const head = (name: string, n?: number) => <div data-slide={name} className="flex items-center pb-1 pl-[27px] pr-3 pt-3.5 text-[11.5px] font-semibold text-muted"><span className="flex-1">{name}</span>{n !== undefined && <span className="tabular-nums">{n}</span>}</div>;
  const cut = places.findIndex((p) => p.kind === "folder"), plain = cut < 0 ? places : places.slice(0, cut), folders = cut < 0 ? [] : places.slice(cut), make = place && onNew(place);
  return (
    <div onMouseDown={onClose} className="tz-fade fixed inset-0 z-30 grid place-items-center bg-scrim p-10">
      <div ref={dialog} role="dialog" aria-modal="true" aria-label="All conversations" tabIndex={-1} onMouseDown={(e) => e.stopPropagation()} className={`${dialogShell(860)} h-[620px]`}>
        <div className="flex flex-none items-center gap-3 border-b border-line-soft py-2.5 pl-[18px] pr-4">
          <Search size={15} strokeWidth={1.5} className="-mr-1 flex-none text-muted" aria-hidden="true" />
          <input ref={field} autoFocus value={q} onChange={(e) => { setQ(e.target.value); setCap(ROWS); }} aria-label="Find a conversation" placeholder={place ? `Find a conversation in ${place.name}` : where === REMOVED ? "Find a removed conversation" : "Find a conversation"}
            onKeyDown={(e) => { if (e.nativeEvent.isComposing || e.keyCode === 229) return; if (e.key === "ArrowDown") { e.preventDefault(); first()?.focus(); } else if (e.key === "Enter" && words.length) { e.preventDefault(); first()?.click(); } }}
            className="h-7 min-w-0 flex-1 bg-transparent text-[14px] text-ink outline-none placeholder:text-faint" />
          {switcher && <div className="w-[250px] flex-none *:mb-0">{switcher}</div>}
          <button onClick={onClose} title="Close (Esc)" aria-label="Close" className="grid size-6 flex-none place-items-center rounded text-muted hover:bg-hover"><X size={15} strokeWidth={1.5} /></button>
        </div>
        {blocked ? <div className="mx-auto w-full max-w-[380px] flex-1 overflow-y-auto pt-10">{blocked}</div> : <div className={`flex min-h-0 flex-1 ${dragging ? "tz-dragging" : ""}`}>
          <nav ref={navRef} aria-label="Places" onKeyDown={navKeys} className="tz-tiles flex w-[212px] flex-none flex-col gap-0.5 overflow-y-auto border-r border-line-soft bg-sidebar px-2 py-2.5 *:shrink-0">
            {navRow(ALL, List, "All", places.reduce((n, p) => n + (p.kind === "group" ? 0 : p.count), 0))}
            {plain.map(placeRow)}
            {folders.length > 0 && <div className="px-2.5 pb-1 pt-3.5 text-[11.5px] font-semibold text-muted">Folders</div>}
            {folders.map(placeRow)}
            {removed.length > 0 && <div className="mt-auto flex flex-col pt-3">{navRow(REMOVED, Trash2, "Removed", Math.max(removedTotal, removed.length), { title: "Taken off the list: their recordings stay, and each can be put back" })}</div>}
          </nav>
          <div className="flex min-w-0 flex-1 flex-col">
            {(place || where === REMOVED) && <div className="flex flex-none items-center gap-1.5 pb-1 pl-[35px] pr-4 pt-3.5">
              <div className="min-w-0 flex-1"><h2 className="truncate text-[14px] font-medium text-ink">{place ? place.name : "Removed"}</h2>
                <p className="truncate text-[11.5px] text-faint">{!place ? "A click puts one back and opens it" : place.kind === "folder" ? tilde(bare(place.path ?? place.name), home) : place.kind === "chats" ? "In no folder" : `A project${place.path ? ` in ${tilde(bare(place.path), home)}` : ""}`}</p></div>
              {make && <button onClick={make} className={`${quietButton} flex items-center gap-1.5`}><Plus size={14} strokeWidth={1.5} className="text-muted" />New chat here</button>}
              {place && <button onClick={(e) => { const r = e.currentTarget.getBoundingClientRect(); onMenu(place, { x: r.right - 200, y: r.bottom + 4 }); }} title="More" aria-label={`${place.name}: more`} aria-haspopup="menu" className="grid size-7 flex-none place-items-center rounded-md text-muted hover:bg-hover hover:text-ink"><Ellipsis size={15} strokeWidth={1.5} /></button>}
            </div>}
            <div ref={listRef} {...list} onKeyDown={listKeys} className="tz-edges tz-tiles relative flex min-h-0 flex-1 flex-col gap-0.5 overflow-y-auto px-2 pb-[18px] *:shrink-0">
              {note}
              {where === REMOVED ? <div className="flex flex-col gap-0.5 pt-2.5">{shown.map((t) => { const back = onRestore && (() => onRestore(t, true)); return (
                <div key={t.id} className="group relative"><a data-nav role="button" tabIndex={-1} onClick={back} onKeyDown={(e) => { if ((e.key === "Enter" || e.key === " ") && e.target === e.currentTarget) { e.preventDefault(); back?.(); } }} title={`${t.full ?? t.title} (put back and open)`}
                  className="flex items-center gap-2 rounded-md py-1.5 pl-[27px] pr-[9px] text-muted group-hover:bg-hover group-hover:text-ink-2"><span className="min-w-0 flex-1 truncate">{t.title}</span>
                  <span className="max-w-[38%] flex-none truncate text-[11.5px] text-faint">{t.place}</span><span className="w-[58px] flex-none text-right text-[11.5px] tabular-nums text-faint group-focus-within:opacity-0 group-hover:opacity-0">{when(t.at)}</span></a>
                {onRestore && <span className="pointer-events-none absolute inset-y-0 right-0 flex items-center rounded-r-md bg-gradient-to-r from-transparent via-hover to-hover pl-6 pr-1.5 opacity-0 transition-opacity group-focus-within:pointer-events-auto group-focus-within:opacity-100 group-hover:pointer-events-auto group-hover:opacity-100">
                  <button tabIndex={-1} onClick={() => onRestore(t, false)} title="Put back in the list" aria-label={`Put back “${t.title}”`} className="grid size-6 place-items-center rounded text-faint hover:text-ink"><ArchiveRestore size={13} strokeWidth={1.5} /></button></span>}</div>); })}</div>
              : <>
                {lifted.map(([name, l]) => <div key={name} className="flex flex-col gap-0.5">{head(name, l.length)}{l.map(openRow)}</div>)}
                {top.length > 0 && <div className="flex flex-col gap-0.5">{head("Pinned")}{top.map((t) => rowOf(t))}</div>}
                {(["Today", "Yesterday", "This week", "Earlier"] as const).map((day) => { const l = shown.filter((t) => dayOf(t.at) === day); return l.length > 0 && <div key={day} className="flex flex-col gap-0.5">{head(day)}{l.map((t) => rowOf(t, place ? t.group && place.kind !== "group" ? t.group : "" : undefined))}</div>; })}
              </>}
              {!none && rest > 0 && <MoreButton n={rest} indent={27} go={() => { setCap((n) => n + 200); held.forEach((p) => onMore?.(p)); }} />}
              {none && <p role="status" className="px-[27px] pt-6 text-[12.5px] text-muted [overflow-wrap:anywhere]">{words.length ? `No conversation here has “${q.trim()}” in its name.` : "No conversations here yet."}</p>}
              {/* (the field looks at names and places; what was said is the search's) */}
              {words.length > 0 && <button data-nav tabIndex={-1} onClick={() => onSearch(q.trim())} className="mt-2 flex items-center gap-2 rounded-md py-1.5 pl-[27px] pr-[9px] text-left text-[12.5px] text-accent-ink hover:bg-hover"><span className="min-w-0 truncate">Look for “{q.trim()}” in the messages</span><kbd className="ml-auto flex-none font-mono text-[11px] text-faint">{keysOf("⌘K")}</kbd></button>}
            </div>
          </div>
        </div>}
      </div>
    </div>
  );
}
