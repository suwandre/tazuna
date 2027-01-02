import { ArchiveRestore, ChevronRight, Copy, Ellipsis, FolderInput, FolderOpen, Layers, LoaderCircle, List, MessageSquare, MessageSquarePlus, Monitor, PanelLeft, Pause, Pencil, Pin, PinOff, Plus, Search, Settings, SquareTerminal, Trash2, X, Hash } from "lucide-react";
import { createContext, Fragment, useContext, useEffect, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { Slot } from "../lib/slots";
import { away, bare, farOf, opens, type Computer } from "../lib/computers";
import type { Project, Thread } from "../lib/types";
import { idText } from "../lib/chats";
import { toClipboard } from "./Copied";
import { AwayNote, ComputerSwitch, NotShared, OnComputer } from "./Computers";
import { ALL, ChatsWindow, type Place } from "./ChatsWindow";
import { Mark } from "./Mark";
import { RailChats, type RailChat } from "./Quiet";
import { Parts } from "./Sep";
import { clock } from "../lib/clock";
import { floatsOn } from "../lib/dialog";
import { filesApp, keysOf, modelLabel, tilde } from "../lib/types";
import { base } from "../lib/folders";
import { toast } from "../lib/toast";
import { PopMenu, menuGroups, menuItem } from "./Controls";

const icon = { size: 16, strokeWidth: 1.5 };

/** A row's key. Only Search shows its own all the time; the others come with the row's hover or focus: eight key chips on
 * the start screen read as a cheat sheet (design review 9). The shortcut sheet (⌘/) has them all. */
function Kbd({ children, always }: { children: string; always?: boolean }) {
  return <kbd className={`ml-auto rounded-[5px] border border-line px-[5px] py-px font-mono text-[11px] text-faint ${always ? "" : "opacity-0 transition-opacity group-hover:opacity-100 group-focus-visible:opacity-100"}`}>{keysOf(children)}</kbd>;
}

/** A row that holds buttons of its own (rename, close) cannot be a button itself: it acts as one, for the keyboard and the
 * pointer (a hand, Enter and Space), as the window's other buttons do. */
/** A row's own buttons (rename, close): overlaid on the right edge with a feathered gradient mask so hovering never
 * reflows or clips the title horizontally (0px jump), while remaining Tab-reachable in the DOM. */
// as high as its row: over the middle alone, the ends of the title's letters stood out above it (review 48)
const overlayActs = "absolute inset-y-0 right-0 flex items-center gap-0.5 rounded-r-md pl-6 pr-1.5 opacity-0 pointer-events-none transition-opacity group-hover:opacity-100 group-hover:*:pointer-events-auto group-focus-within:opacity-100 group-focus-within:*:pointer-events-auto";
const reach = "absolute opacity-0 pointer-events-none group-hover:static group-hover:opacity-100 group-hover:pointer-events-auto group-focus-visible:static group-focus-visible:opacity-100 group-focus-visible:pointer-events-auto";
const press = (go?: () => void) => ({
  role: "button", tabIndex: go ? 0 : -1, "aria-disabled": !go || undefined,
  onKeyDown: (e: React.KeyboardEvent) => { if ((e.key === "Enter" || e.key === " ") && e.target === e.currentTarget) { e.preventDefault(); go?.(); } },
});

/** "Nov 3", from one formatter for all rows: a new one each time took 65 µs, and every saved conversation's age is worded
 * at every piece of a reply (3,000 of them: 200 ms). Made anew when the computer's time zone moves. */
let dates: { zone: number; f: Intl.DateTimeFormat } | undefined;
function dateName(d: Date): string {
  if (Number.isNaN(d.getTime())) return "";
  const zone = new Date().getTimezoneOffset();
  if (dates?.zone !== zone) dates = { zone, f: new Intl.DateTimeFormat(undefined, { month: "short", day: "numeric" }) };
  return dates.f.format(d);
}

/** "now", "5m", "3h", "2d", "Nov 3": how long since a conversation last ran. */
export function age(at?: number, now = Date.now() / 1000): string {
  if (!at) return "";
  const s = now - at;
  if (s < 60) return "now";
  if (s < 3600) return `${Math.floor(s / 60)}m`;
  if (s < 86400) return `${Math.floor(s / 3600)}h`;
  if (s < 7 * 86400) return `${Math.floor(s / 86400)}d`;
  return dateName(new Date(at * 1000));
}

/** The day a conversation last ran, in the user's own time: the saved list's groups (until desktop 0.1.94 one "Recent", an
 * age on every row). */
/** Rows with the same title in the same place told apart on their second line: the model where theirs differ, else how
 * long each is (review 16: "The test for total_pages fails" twice, four minutes apart, nothing else on either row). */
export function twins<R extends { t: Thread }>(rows: R[]): R[] {
  const key = (t: Thread) => `${t.place ?? ""}\u0000${t.title.toLowerCase()}`, n = new Map<string, Thread[]>();
  for (const { t } of rows) n.set(key(t), [...(n.get(key(t)) ?? []), t]);
  return rows.map((r) => {
    const same = n.get(key(r.t)) ?? [];
    if (same.length < 2) return r;
    const models = new Set(same.map((t) => t.model ?? "")), sizes = new Set(same.map((t) => t.messages ?? 0));
    const twin = models.size > 1 && r.t.model ? modelLabel(r.t.model) : sizes.size > 1 && r.t.messages ? `${r.t.messages} message${r.t.messages === 1 ? "" : "s"}` : undefined;
    return twin ? { ...r, t: { ...r.t, twin } } : r;
  });
}

export function dayOf(at?: number, now = Date.now()): "Today" | "Yesterday" | "This week" | "Earlier" {
  const start = new Date(now);
  start.setHours(0, 0, 0, 0);
  const t = (at ?? 0) * 1000, s = start.getTime();
  return t >= s ? "Today" : t >= s - 864e5 ? "Yesterday" : t >= s - 6 * 864e5 ? "This week" : "Earlier";
}

/** What a row says of when, beside its group's name: today its age ("3h"), yesterday its time, this week its day, before
 * that its date. */
export function when(at?: number, now = Date.now()): string {
  if (!at) return "";
  const d = new Date(at * 1000);
  switch (dayOf(at, now)) {
    case "Today": return age(at, now / 1000);
    case "Yesterday": return clock(d);
    case "This week": return d.toLocaleDateString([], { weekday: "short" });
    default: return dateName(d);
  }
}

const groupHead = "flex items-center px-[9px] pb-1 pt-3.5 text-[11.5px] font-semibold text-muted";

/** Where a row's menu opens: at the pointer (a right click), or under the row (the keyboard's menu key or Shift+F10). */
type At = { x: number; y: number };
const menuAt = (e: React.MouseEvent | React.KeyboardEvent): At | null => {
  if (e.type === "contextmenu") { const m = e as React.MouseEvent; return { x: m.clientX, y: m.clientY }; }
  const k = e as React.KeyboardEvent;
  if (k.key !== "ContextMenu" && !(k.shiftKey && k.key === "F10")) return null;
  const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
  return { x: r.left + 12, y: r.bottom - 4 };
};
export const copyPath = async (path: string) => ((await toClipboard(path)) ? toast("Path copied", { kind: "ok", key: "copy" }) : toast(`Could not copy the path: ${path}`, { kind: "error", key: "copy" }));
/** A chat's ID, to name it in a message (lib/chats.tsx). */
export const copyId = async (handle: string) => ((await toClipboard(idText(handle))) ? toast(`Copied “${idText(handle)}”. Paste it into any message`, { kind: "ok", key: "copy" }) : toast(`Could not copy it: ${idText(handle)}`, { kind: "error", key: "copy" }));
type Icon = typeof Copy;
/** A menu's item; `go` closes the menu first; `hint` at its end. */
const Item = ({ icon: I, label, go, title, bad, hint, off }: { icon: Icon; label: string; go: () => void; title?: string; bad?: boolean; hint?: string; off?: boolean }) => (
  <button role="menuitem" onClick={go} disabled={off} title={title} className={`${menuItem} ${bad ? "!text-bad" : ""}`}><I size={14} strokeWidth={1.5} className={`flex-none ${bad || off ? "" : "text-muted"}`} />{hint ? <><span className="flex-1">{label}</span><span className={`pl-4 text-[11.5px] text-faint ${off ? "" : "font-mono"}`}>{hint}</span></> : label}</button>
);
/** A folder's own items in a row's menu: the folder in the file manager, its path copied. */
const folderItems = (path: string | undefined, onReveal: ((path: string) => void) | undefined, close: () => void) => path && [
  onReveal && <Item key="reveal" icon={FolderOpen} label={`Open in ${filesApp}`} go={() => { close(); onReveal(path); }} />,
  <Item key="copy" icon={Copy} label="Copy path" go={() => { close(); copyPath(path); }} />,
];

/** What a row asks or takes instead of its name: a new name (as typed so far), whether to take it off the list, whether to
 * stop it. Kept by the sidebar, not the row: a row that moved to another group while a name was typed lost it (review 32). */
type Edit = { at: string; kind: "rename" | "hide" | "stop"; text: string };
/** What can be done with a conversation, the same wherever it is listed. */
type Acts = {
  onClick?: () => void; onRename?: (title: string) => void; onHide?: () => void; onClose?: () => void;
  /** a new conversation that starts with a summary of this one (core recap.rs) */
  onContinue?: () => void;
  /** open this conversation in the terminal CLI (`tazuna --resume <id>`; review 24, S6) */
  onOpenCli?: () => void;
  onPin?: () => void;
  /** a project's folder in the file manager (design review 14) */
  onReveal?: (path: string) => void;
  /** the pointer pressed on it: it may be dragged to another folder or project; and the same from its menu */
  onGrab?: (e: React.PointerEvent) => void; onMoveMenu?: (at: At) => void;
};

/** A conversation: its name, where it runs and when it last did, or what it does now. `o`: it is open. */
function Row({ id, t, o, acts, active, sub, lifted, noPlace, wide, indent, dragged, nth, edit, setEdit }: {
  /** the row's own (one conversation can be under its day and under its folder) */
  id: string; t: Thread; o?: Open; acts: Acts; active: boolean;
  /** in a folder's or a project's list: one line, and further in (px) */
  sub?: boolean; indent?: number;
  /** in a group of what is open now: what it does takes the time's place */
  lifted?: boolean;
  /** every row of the list is in the same place: the place is not repeated under each title */
  noPlace?: boolean;
  /** in the window of all conversations: one line with its whole title, where it is (this, or nothing) and when it ran */
  wide?: { at?: string };
  /** being dragged now: faded where it was */
  dragged?: boolean;
  /** which one from the top it is (1 to 9): ⌘ and that number opens it, said on the row while ⌘ is held (`data-keys`) */
  nth?: number;
  edit: Edit | null; setEdit: (e: Edit | null) => void;
}) {
  const { onClick, onRename, onHide, onClose, onContinue, onOpenCli, onPin, onReveal, onGrab, onMoveMenu } = acts;
  // the row's own menu (a right click, the menu key): what its buttons do, and a project's folder (design review 14)
  const [menu, setMenu] = useState<At | null>(null);
  const any = onRename || onClose;
  const openMenu = (e: React.MouseEvent | React.KeyboardEvent) => { const at = any ? menuAt(e) : null; if (at) { e.preventDefault(); setMenu(at); } };
  const mode = edit?.at === id ? edit.kind : "view", ask = (kind: Edit["kind"]) => setEdit({ at: id, kind, text: t.title });
  // back from a question by Cancel or Esc, the keyboard's focus is on the row again (it fell to the window)
  const row = useRef<HTMLAnchorElement>(null), back = useRef(false);
  useEffect(() => { if (mode === "view" && back.current) { back.current = false; row.current?.focus(); } }, [mode]);
  const leave = () => { back.current = true; setEdit(null); };
  const working = o?.state === "working", busy = working || o?.state === "asking" || o?.state === "paused";
  if (mode === "rename") {
    const keep = () => { const name = edit!.text.trim(); if (name && name !== t.title) onRename?.(name); };
    return (
      <input autoFocus aria-label="Name" value={edit!.text} onChange={(e) => setEdit({ ...edit!, text: e.target.value })} onBlur={(e) => { if (left(e)) { keep(); setEdit(null); } }}
        onKeyDown={(e) => { if (e.nativeEvent.isComposing) return; if (e.key === "Enter") { keep(); leave(); } if (e.key === "Escape") { e.preventDefault(); leave(); } }}
        style={indent ? { marginLeft: indent - 5 } : undefined} className={`mx-[2px] rounded-md border border-line-strong bg-card px-[7px] ${wide ? "ml-[18px] py-[5px]" : sub ? "ml-6 py-[5px]" : "py-[11px]"} text-ink outline-none`} />
    );
  }
  if (mode !== "view") {
    // closing one that works or waits for you stops its reply, and one whose first reply has not ended is not saved yet: it
    // asks first (review 18: × on a Working row ended the reply at once and the conversation left every list)
    const stop = mode === "stop", twoLinesAsk = !stop && !sub && !wide && !noPlace && !!t.place;
    return (
      // the row's own height and its name stay: it said only "Remove?" and the list jumped by 18 px (design review 11).
      // Esc, Cancel or the focus going elsewhere leaves the question. A press inside it moves no focus: WebKit on a Mac gives
      // a pressed button none and takes it off the one that had it, so the question closed before the click on Remove or Stop
      // (its key: else React turns the row's own buttons into these, and `autoFocus` counts for new ones only: Enter did nothing)
      <div key="ask" onMouseDown={(e) => e.preventDefault()} onKeyDown={(e) => { if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); leave(); } }}
        onBlur={(e) => { if (!e.currentTarget.contains(e.relatedTarget)) setEdit(null); }}
        className={`rounded-md bg-field px-[9px] ${twoLinesAsk ? "py-[5px]" : "flex items-center gap-2 py-1.5"} ${wide ? "pl-[27px]" : sub ? "pl-7" : ""}`}>
        <span className={`block min-w-0 flex-1 truncate text-ink ${stop ? "text-[11.5px]" : ""}`}>{!stop ? t.title : o?.id ? "Stop its reply and close?" : "Stop it? It is not saved yet"}</span>
        <span className="flex flex-none items-center gap-2 whitespace-nowrap text-[11.5px]">{twoLinesAsk && <span className="flex-1 text-faint">Remove?</span>}
          <button autoFocus onClick={() => { (stop ? onClose : onHide)?.(); setEdit(null); }} className="font-medium text-bad">{stop ? "Stop" : "Remove"}</button>
          <button onClick={leave} className="text-muted">Cancel</button></span>
      </div>
    );
  }
  const twoLines = !wide && (lifted || (!sub && (!!(noPlace ? "" : t.place) || !!t.twin))), pc = o?.pc ?? t.pc;
  // one waiting for you: a dot in the warning's colour (an "asks" badge said it a third time, under "Needs you" and over
  // "waiting for your answer", and took the title's room; design review 11)
  const mark = working ? <LoaderCircle size={12} strokeWidth={2} className="flex-none animate-spin text-live" aria-hidden="true" />
    : o?.state === "paused" ? <Pause size={12} strokeWidth={2} className="flex-none text-warn" aria-hidden="true" />
    : o && (lifted || o.state !== "idle") ? <span className={`size-1.5 flex-none rounded-full ${STATE[o.state][0]}`} />
    : o ? <span title="Open" className="size-1.5 flex-none rounded-full bg-live" /> : null;
  const time = !lifted && !sub && !busy && <span className="tz-when ml-auto flex-none text-[11.5px] transition-opacity tabular-nums text-faint group-hover:opacity-0 group-focus-visible:opacity-0 group-has-[:focus-visible]:opacity-0">{t.unsent ? <span className="text-live-ink" title="A message of yours here was not sent: it waits in the box">Unsent</span>
    : t.news === "failed" ? <span className="font-medium text-bad" title="Its reply could not finish: open it to see why">Failed</span>
    : t.news === "checks" ? <span className="font-medium text-bad" title="Its reply ended, but the checks fail">Checks fail</span>
    : t.news ? <span className="font-medium text-live-ink" title="A reply you have not seen">New</span> : when(t.at)}</span>;
  // (a title cut short for the sidebar goes on here as it was written: there is room)
  const name = <span data-tip-text className="truncate">{wide && t.title.endsWith("…") && t.full?.startsWith(t.title.slice(0, -1)) ? t.full.slice(0, 200) : t.title}</span>;
  // (one on another computer goes on there)
  const shut = () => (busy && !o?.far ? ask("stop") : onClose?.());
  // 24 px to hit (WCAG 2.2's minimum; they were 16, design review 5)
  const act = (I: Icon, title: string, label: string, go: () => void) => <button tabIndex={-1} title={title} aria-label={label} onClick={(e) => { e.stopPropagation(); go(); }} className="grid size-6 flex-none place-items-center rounded text-faint hover:bg-hover hover:text-ink"><I size={12} strokeWidth={1.5} /></button>;
  return (
    <>
    <div className="group relative min-w-0" data-flip={sub ? undefined : t.id} data-nth={nth}>
    <a ref={row} data-nav aria-current={active ? "page" : undefined} data-tip-clip={!lifted && (t.full ?? t.title).toLowerCase() === t.title.toLowerCase() ? "" : undefined} onClick={onClick} {...press(onClick)} tabIndex={-1}
      onPointerDown={onGrab} style={indent ? { paddingLeft: indent } : undefined}
      onContextMenu={openMenu} onKeyDownCapture={openMenu} aria-haspopup={any ? "menu" : undefined} title={t.shut ? `${t.title} (opens once that computer is back)` : lifted ? `${t.title} (${STATE[o!.state][1]})` : onClick ? t.full ?? t.title : "Example conversation, in the desktop app"} className={`group relative flex items-center gap-2 truncate rounded-md px-[9px] ${wide ? "min-h-[30px] py-1" : twoLines ? "py-[5px]" : "py-1.5"} text-ink-2 transition-colors ${!onClick ? "cursor-default" : active ? "" : "group-hover:bg-hover focus-visible:bg-hover has-[:focus-visible]:bg-hover"} ${sub ? "pl-7" : ""} ${active ? "bg-selected text-ink" : ""} ${dragged ? "opacity-45" : ""}`}>
      {sub && (working || o?.state === "paused" ? mark : <span className={`size-1.5 flex-none rounded-full ${t.running ? "bg-live shadow-[0_0_0_3px_var(--live-soft)]" : "bg-faint"}`} />)}
      {wide ? <>
        <span className="-mr-0.5 grid w-3 flex-none place-items-center">{mark}</span>
        <span className={`flex min-w-0 flex-1 items-baseline gap-2 ${t.shut ? "text-faint" : active || lifted ? "text-ink" : ""}`}>{name}{t.twin && <span className="flex-none text-[11.5px] text-faint">{t.twin}</span>}</span>
        {pc && <OnComputer name={pc} />}<span className="max-w-[38%] flex-none truncate text-[11.5px] text-faint transition-opacity group-hover:opacity-0 group-focus-visible:opacity-0 group-has-[:focus-visible]:opacity-0">{wide.at}</span>
        <span className="flex w-[58px] flex-none justify-end">{time}</span>
      </> : twoLines ? (
        <span className="min-w-0 flex-1">
          <span className={`flex items-center gap-1.5 ${t.shut ? "text-faint" : "text-ink"}`}>{mark}{name}</span>
          <span className="flex gap-2 text-[11.5px] text-faint">{pc && <OnComputer name={pc} />}<Parts className="truncate" items={[!noPlace && t.place, t.twin, o?.state === "asking" && !pc && "waiting for your answer", o?.state === "stopped" && "stopped"]} />{time}</span>
        </span>
      ) : <span className="flex min-w-0 flex-1 items-center gap-1.5">{!sub && mark}{name}{time}</span>}
    </a>
      {any && <span className={`${overlayActs} bg-gradient-to-r from-transparent ${active ? "via-selected to-selected" : "via-hover to-hover"}`}>
        {lifted || busy ? act(X, "Close (the conversation stays in the lists)", `Close ${t.title}`, shut) : <>
          {onRename && act(Pencil, "Rename", `Rename “${t.title}”`, () => ask("rename"))}
          {wide && onPin && act(t.pinned ? PinOff : Pin, t.pinned ? "Unpin" : "Pin to the top", `${t.pinned ? "Unpin" : "Pin"} “${t.title}”`, onPin)}
          {onHide && act(Trash2, "Remove from the list (its recording stays)", `Remove “${t.title}” from the list`, () => ask("hide"))}</>}
        {wide && <button tabIndex={-1} title="More" aria-label={`“${t.title}”: more`} aria-haspopup="menu" onClick={(e) => { e.stopPropagation(); const r = e.currentTarget.getBoundingClientRect(); setMenu({ x: r.right - 200, y: r.bottom + 2 }); }} className="grid size-6 flex-none place-items-center rounded text-faint hover:bg-hover hover:text-ink"><Ellipsis size={13} strokeWidth={1.5} /></button>}
      </span>}
      {nth && <kbd aria-hidden="true" className="tz-nth">{keysOf(`⌘${nth}`)}</kbd>}
    </div>
    {/* beside the row, not in it: a click in the menu is not the row's. One at work has what can be done meanwhile */}
    {menu && <PopMenu at={menu} label={t.title} onClose={() => setMenu(null)}>
      {menuGroups([
        !busy && onContinue && <Item icon={MessageSquarePlus} label="Continue in a new conversation" title="A new conversation; a summary of this one goes in front of your first message there" go={() => { setMenu(null); onContinue(); }} />,
        !busy && onOpenCli && <Item icon={SquareTerminal} label="Open in CLI" title="Resume this conversation in your terminal CLI" go={() => { setMenu(null); onOpenCli(); }} />,
        // always there, and why where it cannot be: it was missing without a word (the user, 2026-12-29)
        t.handle ? <Item icon={Hash} label="Copy chat ID" hint={t.handle} title="Name this chat in any message: the agent reads what it needs from it" go={() => { setMenu(null); void copyId(t.handle!); }} />
          : t.handle === null || o?.far || o?.pc ? <Item icon={Hash} label="Copy chat ID" off hint="on another computer" title="An agent on this computer cannot read a chat of another one" go={() => {}} />
          : <Item icon={Hash} label="Copy chat ID" off hint="after its first reply" title="A chat gets its ID once it is saved, with its first reply" go={() => {}} />,
      ], [
        onPin && <Item icon={t.pinned ? PinOff : Pin} label={t.pinned ? "Unpin" : "Pin"} title={t.pinned ? undefined : "Keep it at the top of the list"} go={() => { setMenu(null); onPin(); }} />,
        onRename && <Item icon={Pencil} label="Rename" go={() => { setMenu(null); ask("rename"); }} />,
        !busy && onMoveMenu && <Item icon={FolderInput} label="Move to…" title="To Chats, another folder or a project (or drag the row there)" go={() => { const at = menu; setMenu(null); onMoveMenu(at); }} />,
      ], folderItems(t.project && bare(t.project), onReveal, () => setMenu(null)), [
        o && onClose && <Item icon={X} label="Close" go={() => { setMenu(null); shut(); }} />,
        !busy && onHide && <Item icon={Trash2} label="Remove from the list" title="Its recording stays" go={() => { setMenu(null); ask("hide"); }} />,
      ])}
    </PopMenu>}
    </>
  );
}

export type Open = { tid: string; title: string; place: string; state: "working" | "asking" | "paused" | "idle" | "stopped"; id?: string | null; model?: string;
  /** nothing sent in it yet (the one on screen after New chat) */
  blank?: boolean;
  /** the computer it runs on, where that is not the one whose list this is */
  pc?: string; /** it runs on another computer than this one */ far?: boolean };

/** A box left for another part of the window: what is typed there is kept, as in the system's file manager. (Another app in
 * front leaves it as it is.) */
const left = (e: React.FocusEvent) => document.activeElement !== e.currentTarget;

/** The conversations taken off the lists, folded under the projects: a click puts one back and opens it, its button puts it
 * back only. Remove kept the recording but had no way back after the Undo snackbar (review 18; Claude's desktop app is
 * faulted for the same gap). */
function RemovedGroup({ rows, total, onMore, onRestore }: { rows: Thread[]; total: number; onMore?: () => void; onRestore?: (t: Thread, open: boolean) => void }) {
  const [shown, setShown] = useState(false), [all, setAll] = useState(false), n = Math.max(total, rows.length), hidden = all ? n - rows.length : Math.max(0, n - 30);
  return (
    <div data-slide="Removed" className="flex flex-col gap-0.5">
      <button data-nav tabIndex={-1} onClick={() => setShown(!shown)} aria-expanded={shown} title="Conversations taken off the list: their recordings stay, and each can be put back"
        className={`${groupHead} w-full rounded-md text-left transition-colors hover:text-muted`}>
        <span className="flex flex-1 items-center gap-1">Removed<ChevronRight size={12} strokeWidth={1.75} aria-hidden="true" className={`text-faint transition-transform duration-150 ${shown ? "rotate-90" : ""}`} /></span>
        <span className="tabular-nums">{n}</span>
      </button>
      {shown && (all ? rows : rows.slice(0, 30)).map((t) => {
        const back = onRestore && (() => onRestore(t, true));
        return (
          <a key={t.id} data-nav onClick={back} {...press(back)} tabIndex={-1} title={`${t.full ?? t.title} (put back and open)`}
            className="group flex items-center gap-2 rounded-md px-[9px] py-[5px] text-muted transition-colors hover:bg-hover hover:text-ink-2">
            <span className="min-w-0 flex-1">
              <span className="block truncate" title={t.title}>{t.title}</span>
              <span className="flex gap-2 text-[11.5px] text-faint"><span className="truncate">{t.place}</span>
                <span className="ml-auto flex-none tabular-nums group-hover:hidden group-focus-visible:hidden group-has-[:focus-visible]:hidden">{when(t.at)}</span></span>
            </span>
            {onRestore && <span className={`${reach} flex flex-none focus-within:static focus-within:opacity-100 focus-within:pointer-events-auto`}>
              <button tabIndex={-1} title="Put back in the list" aria-label={`Put back “${t.title}”`} onClick={(e) => { e.stopPropagation(); onRestore(t, false); }}
                className="grid size-6 place-items-center rounded text-faint hover:bg-hover hover:text-ink"><ArchiveRestore size={12} strokeWidth={1.5} /></button>
            </span>}
          </a>
        );
      })}
      {shown && hidden > 0 && <MoreButton n={hidden} indent={9} go={() => { setAll(true); onMore?.(); }} />}
    </div>
  );
}

export const MoreButton = ({ n, indent, go }: { n: number; indent: number; go: () => void }) => <button data-nav tabIndex={-1} onClick={go} style={{ paddingLeft: indent }} className="rounded-md py-1 text-left text-[12px] text-faint hover:bg-hover hover:text-ink">Show {n} more</button>;

// in the Tauri window on macOS the title bar is an overlay: the traffic lights sit on the window's top row, beside the brand
// (or the sheet's header, in a narrow window), moved there by tauri.conf.json's trafficLightPosition
export const macOverlay = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window && navigator.userAgent.includes("Mac");

type Props = {
  chats: Thread[]; projects: Project[]; active: string; planLeft: string;
  /** the home folder, for a project's path from ~ on its row's tooltip */
  home?: string | null;
  onNewChat?: () => void; onOpenFolder?: () => void; onOpenProject?: (p: Project) => void;
  /** a saved conversation: a chat (no `project`) or one of a folder's */
  onOpenThread?: (t: Thread) => void;
  onSearch?: () => void;
  onSettings?: () => void;
  /** the sidebar put away (⌘B brings it back, and the button at the window's top left) */
  onFold?: () => void;
  onRename?: (t: Thread, title: string) => void;
  onHide?: (t: Thread) => void;
  /** a new conversation in the row's folder that starts from a summary of it */
  onContinue?: (t: Thread) => void;
  /** open this saved conversation in the terminal CLI (`tazuna --resume <id>`; review 24, S6) */
  onOpenCli?: (t: Thread) => void;
  /** the ones kept at the top, in the order they were pinned, of any folder; and one pinned or unpinned */
  pinned?: Thread[]; onPin?: (t: Thread, on: boolean) => void;
  /** a folder taken off the list; its conversations stay */
  onForget?: (path: string) => void;
  /** a project's folder in the file manager, from a row's menu */
  onReveal?: (path: string) => void;
  /** the conversations open now, each with its own core: working ones keep going while another is on screen */
  open?: Open[];
  activeTid?: string;
  onSwitch?: (tid: string) => void;
  onClose?: (tid: string) => void;
  onDismiss?: () => void;
  /** the conversations taken off the lists, newest first, and putting one back (opened, or listed only) */
  removed?: Thread[];
  /** how many there are (the core sends each folder's newest 30), and asking for all of them */
  removedTotal?: number; onMoreRemoved?: () => void;
  onRestore?: (t: Thread, open: boolean) => void;
  /** the projects of the plain chats (the home folder's), in the order they were made */
  chatGroups?: string[];
  /** a conversation moved to another folder (`dir`; the home folder: Chats) or into one of its projects */
  onMove?: (t: Thread, to: Spot) => void;
  /** a folder's project made, renamed (`to` its new name), deleted or moved (`to` a folder) */
  onGroup?: (action: "add" | "rename" | "delete" | "move", dir: string, name: string, to?: string) => void;
  /** a new conversation in a folder's project */
  onNewChatIn?: (dir: string, group: string) => void;
  /** Each place's number of conversations by project ("" for none; the core sends its newest 30), and asking for a place's
   * whole history. */
  totals?: Record<string, Record<string, number>>;
  onMore?: (dir: string) => void;
  /** on one ground: a rail of icons, what opens all conversations, and what runs or waits (Quiet.tsx `RailChats`) */ slim?: { all: () => void; chats: RailChat[] };
  /** all conversations as a window in the middle (ChatsWindow.tsx), which shuts as one is chosen; `onSearch`: what was typed there, looked for in the messages */ win?: { onClose: () => void; onSearch: (q: string) => void };
  /** the user's computers (this one first) once another one is linked, whose list this is (null: this one's), and what goes on
   * at each */
  computers?: { list: Computer[]; at: string | null; now: (id: string | null) => { working: number; asking: number }; onPick: (id: string | null) => void; onAsk?: () => void; onLeave?: () => void };
};

/** The sidebar's conversations in the order they stand in: the open ones by what they need (an answer, time to work), then
 * those open that no list has; the pinned ones; the newest twenty, by day. */
export function standing({ chats, projects, pinned = [], open = [], activeTid, most = 20 }: Pick<Props, "chats" | "projects" | "pinned" | "open" | "activeTid"> & { /** of the newest */ most?: number }) {
  const saved = new Map([...chats, ...projects.flatMap((p) => p.threads), ...pinned].map((t) => [t.id, t]));
  // a pinned one stays where it is while it works; only one that waits for you is lifted out of there
  const kept = new Set(pinned.map((t) => t.id));
  const needs = open.filter((o) => o.state === "asking"), working = open.filter((o) => o.state === "working" && !kept.has(o.id ?? "")), paused = open.filter((o) => o.state === "paused" && !kept.has(o.id ?? ""));
  // only what needs you or works lifts a conversation out of its day; one open with nothing to do stays under its day, marked
  // by a dot (design review 10: the row you clicked jumped into an "Open" group). A conversation in a group above shows
  // there only.
  const lifted = new Set([...needs, ...working, ...paused].map((o) => o.id).filter(Boolean));
  const top = pinned.filter((t) => !lifted.has(t.id));
  const recent = twins([...saved.values()].filter((t) => !lifted.has(t.id) && !kept.has(t.id)).sort((a, b) => (b.at ?? 0) - (a.at ?? 0)).slice(0, most).map((t) => ({ t })));
  // the open one a row is, for its mark and its Close (one alone, with nothing to do, is the one on screen: no mark)
  const openAs = new Map(open.filter((o) => o.id && (open.length > 1 || o.state !== "idle")).map((o) => [o.id!, o]));
  // an open one the lists do not hold (older than the twenty, or not saved yet) keeps a group of its own
  const shown = new Set([...recent.map(({ t }) => t.id), ...kept]);
  // (not a blank one that has sent nothing: it showed as "New conversation" in its own Open group, review 18; the one on
  // screen also when it is the only one: an old one opened by the search was marked nowhere, review 32)
  const idle = open.filter((o) => (o.state === "stopped" || (o.state === "idle" && (open.length > 1 || o.tid === activeTid))) && !o.blank && !(o.id && shown.has(o.id)));
  return { saved, needs, working, paused, idle, top, recent, openAs };
}
/** The same as one list, for the keys that go to the next conversation or to the nth (App): an open one by its `tid`, else a
 * saved one. */
export const stopsOf = (s: ReturnType<typeof standing>): { id: string; tid?: string; t?: Thread }[] => [
  ...[...s.needs, ...s.working, ...s.paused, ...s.idle].map((o) => ({ id: o.id ?? o.tid, tid: o.tid })),
  ...[...s.top, ...s.recent.map(({ t }) => t)].map((t) => ({ id: t.id, tid: s.openAs.get(t.id)?.tid, t })),
];
export function demo() {
  const t = (id: string, at: number): Thread => ({ id, title: id, at }), o = (tid: string, state: Open["state"], id?: string): Open => ({ tid, id, state, title: tid, place: "" });
  const all = { chats: [t("a", 50), t("b", 40)], projects: [{ name: "p", path: "/p", threads: [t("c", 60), t("d", 30)] }] as Project[], pinned: [t("b", 40)] };
  const order = (open: Open[], activeTid?: string) => stopsOf(standing({ ...all, open, activeTid })).map((x) => x.tid ?? x.id).join(" ");
  const cases: [string, string, string][] = [
    ["pinned first, then by time", order([]), "b c a d"],
    ["one that asks, then one that works, above them", order([o("w", "working", "d"), o("q", "asking", "a")]), "q w b c"],
    ["one paused for the plan, after those", order([o("p", "paused", "d"), o("w", "working", "a"), o("q", "asking", "c")]), "q w p b"],
    ["a pinned one stays while it works", order([o("w", "working", "b"), o("x", "idle", "a")]), "w c x d"],
    ["one in no list, with nothing to do", order([o("n", "idle"), o("x", "idle", "a")], "n"), "n b c x d"],
    ["a new one with nothing sent is no stop", order([{ ...o("n", "idle"), blank: true }], "n"), "b c a d"],
  ];
  const bad = cases.filter(([, got, want]) => got !== want).map(([what, got, want]) => `${what}: ${got} (wanted ${want})`);
  if (bad.length) throw new Error(bad.join("\n"));
  console.log("sidebar ok");
}

/** Where a conversation can go: a folder (the home folder for Chats), and a project of it. */
export type Spot = { dir: string; group?: string };
type Grabbed = { kind: "chat"; t: Thread; from: string } | { kind: "group"; dir: string; name: string };

const STATE: Record<string, [string, string]> = {
  working: ["bg-live shadow-[0_0_0_3px_var(--live-soft)]", "working"],
  asking: ["bg-warn shadow-[0_0_0_3px_color-mix(in_srgb,var(--warn)_25%,transparent)]", "waiting for your answer"],
  paused: ["bg-warn", "paused until your plan has room again"],
  idle: ["bg-faint", "idle"],
  stopped: ["bg-bad", "stopped"],
};

const FOLDS = "tazuna.folds";
/** How near an end of the list a drag scrolls it (px), and how long it rests on a folded folder before that opens (ms). */
const EDGE = 36, REST = 600;

export function Sidebar({ chats, projects, active, planLeft, home, onNewChat: newChat, onOpenFolder, onOpenProject: openProject, onOpenThread: openThread, onSearch, onSettings, onFold, onRename, onHide, onContinue: goOnNew, onOpenCli, pinned = [], onPin, onForget, onReveal, open = [], activeTid, onSwitch: switchTo, onClose, onDismiss, removed: takenOff = [], removedTotal = 0, onMoreRemoved, onRestore: restore, chatGroups = [], onMove, onGroup, onNewChatIn: newChatIn, totals = {}, onMore, slim, win, computers }: Props) {
  // what goes to a conversation shuts the window it was chosen in
  const away1 = <A extends unknown[]>(f?: (...a: A) => void) => f && win ? (...a: A) => { win.onClose(); f(...a); } : f;
  const onNewChat = away1(newChat), onOpenProject = away1(openProject), onOpenThread = away1(openThread), onContinue = away1(goOnNew), onSwitch = away1(switchTo), onNewChatIn = away1(newChatIn);
  const onRestore = restore && ((t: Thread, go: boolean) => { if (go) win?.onClose(); restore(t, go); });
  // a project row's menu: which project, and where
  const [projectMenu, setProjectMenu] = useState<{ p: Project; at: At } | null>(null);
  // the chevron folds and unfolds a project's conversations by itself (until 0.1.57 "open" was only "the active project":
  // a click opened it and nothing folded it again); the name opens the project
  const [fold, setFold] = useState<Record<string, boolean>>(() => { try { return JSON.parse(localStorage.getItem(FOLDS) ?? "{}"); } catch { return {}; } });
  // as it was left, over a restart and in the narrow window's sheet, which is made anew each time (review 32)
  useEffect(() => { try { localStorage.setItem(FOLDS, JSON.stringify(fold)); } catch { /* full: it folds again next time */ } }, [fold]);
  const [edit, setEdit] = useState<Edit | null>(null);
  // a conversation or a project dragged to another folder or project (2026-12-17, mockups/projects.html). Pointer events,
  // not the webview's drag events, which the window's own file drop takes on Windows; a press that moves under 6 px is a click
  const [drag, setDrag] = useState<{ item: Grabbed; x: number; y: number; over: string | null } | null>(null);
  const overRef = useRef<string | null>(null);
  const spotKey = (sp: Spot) => JSON.stringify([sp.dir, sp.group ?? ""]);
  const spotOf = (key: string): Spot => { const [dir, group] = JSON.parse(key) as [string, string]; return { dir, group: group || undefined }; };
  const fits = (item: Grabbed, sp: Spot) => item.kind === "chat" ? !(sp.dir === item.from && (sp.group ?? "") === (item.t.group ?? "")) : !sp.group && sp.dir !== item.dir;
  // the window of all conversations: the place it shows, which a project renamed or moved there takes with it
  const [place, setPlace] = useState(ALL), follow = (was: Spot, to: Spot) => setPlace((k) => (k === spotKey(was) ? spotKey(to) : k));
  const drop = (item: Grabbed, sp: Spot) => item.kind === "chat" ? onMove?.(item.t, sp) : (onGroup?.("move", item.dir, item.name, sp.dir), follow({ dir: item.dir, group: item.name }, { dir: sp.dir, group: item.name }));
  const grab = (item: Grabbed) => (e: React.PointerEvent) => {
    if (e.button !== 0 || !(item.kind === "chat" ? onMove : onGroup) || (e.target as Element).closest("button, input")) return;
    const x0 = e.clientX, y0 = e.clientY;
    let live = false, x = x0, y = y0, frame = 0, rest = 0, on: Element | null = null;
    // what is under the pointer now: also as the list moves under a pointer held still
    const aim = () => {
      const at = document.elementFromPoint(x, y)?.closest<HTMLElement>("[data-drop]") ?? null, key = at?.dataset.drop ?? null;
      overRef.current = key && fits(item, spotOf(key)) ? key : null;
      setDrag({ item, x, y, over: overRef.current });
      if (at === on) return;
      clearTimeout(rest); on = at;
      const folded = at?.querySelector<HTMLElement>("button[aria-expanded=false]");
      if (folded) rest = window.setTimeout(() => folded.click(), REST);
    };
    // held at an end of the list, it scrolls: a folder below the fold could not be reached (review 32)
    const roll = () => {
      const box = [navRef.current, listRef.current].find((b) => { const r = b?.getBoundingClientRect(); return r && x >= r.left && x <= r.right; }), r = box?.getBoundingClientRect();
      const by = !box || !r || x < r.left || x > r.right ? 0 : y < r.top + EDGE ? y - r.top - EDGE : y > r.bottom - EDGE ? y - r.bottom + EDGE : 0;
      if (by) { const was = box!.scrollTop; box!.scrollTop += Math.max(-EDGE, Math.min(EDGE, by)) / 3; if (box!.scrollTop !== was) aim(); }
      frame = requestAnimationFrame(roll);
    };
    const stop = () => {
      cancelAnimationFrame(frame); clearTimeout(rest);
      window.removeEventListener("pointermove", move); window.removeEventListener("pointerup", up); window.removeEventListener("keydown", esc, true);
      overRef.current = null; setDrag(null);
    };
    const move = (ev: PointerEvent) => {
      if (!live && Math.hypot(ev.clientX - x0, ev.clientY - y0) < 6) return;
      if (!live) frame = requestAnimationFrame(roll);
      live = true; x = ev.clientX; y = ev.clientY;
      aim();
    };
    const up = () => {
      const key = overRef.current, was = live;
      stop();
      if (!was) return;
      // the click that ends a drag is not the row's
      const eat = (c: MouseEvent) => { c.stopPropagation(); c.preventDefault(); };
      window.addEventListener("click", eat, { capture: true, once: true });
      setTimeout(() => window.removeEventListener("click", eat, { capture: true }), 0);
      if (key) drop(item, spotOf(key));
    };
    // Esc puts it back where it was
    const esc = (k: KeyboardEvent) => { if (k.key === "Escape" && live) { k.preventDefault(); k.stopPropagation(); live = false; stop(); } };
    window.addEventListener("pointermove", move); window.addEventListener("pointerup", up); window.addEventListener("keydown", esc, true);
  };
  const pcNow = computers?.list.find((c) => c.id === computers.at) ?? null, opensIt = !pcNow || opens(pcNow);
  // (those taken off the lists are this computer's: they stood under another one's conversations too)
  const removed = pcNow ? [] : takenOff;
  const dropCls = (sp: Spot) => (drag?.over === spotKey(sp) ? "tz-drop" : "");
  const placeName = (dir: string) => { const p = projects.find((p) => p.path === dir); return dir === home ? "Chats" : p ? `${p.before ?? ""}${p.name}` : base(dir); };
  const spotName = (sp: Spot) => (sp.group ? `${placeName(sp.dir)} › ${sp.group}` : placeName(sp.dir));
  // a conversation's folder: a project's, or the home folder's for a chat
  const fromOf = (t: Thread) => t.project ?? home ?? "";
  const chatGrab = (t: Thread): Grabbed => ({ kind: "chat", t, from: fromOf(t) });
  // the Move to menu (a row's, a project's), a project's own menu, a project being named or renamed
  const [dest, setDest] = useState<{ at: At; item: Grabbed } | null>(null);
  const [groupMenu, setGroupMenu] = useState<{ at: At; dir: string; name: string } | null>(null);
  const [adding, setAdding] = useState<string | null>(null);
  const [renaming, setRenaming] = useState<{ dir: string; name: string } | null>(null);
  const places = [...(home ? [{ dir: home, name: "Chats", before: "", groups: chatGroups }] : []), ...projects.filter((p) => p.path && p.path !== home).map((p) => ({ dir: p.path!, name: p.name, before: p.before, groups: p.groups ?? [] }))];
  const stands = standing({ chats, projects, pinned, open, activeTid, most: win ? Infinity : undefined }), { saved, needs, working, paused, idle, top, recent, openAs } = stands;
  // the first nine, for ⌘1 to ⌘9
  const nths = new Map((win ? [] : stopsOf(stands)).slice(0, 9).map((x, i) => [x.tid ?? x.id, i + 1]));
  // a list where every row says the same place ("tazuna" twenty times) does not repeat it under each title
  const samePlace = recent.length > 1 && recent.every(({ t }) => t.place === recent[0].t.place);
  // rows and headings slide to where they go (a conversation that starts working lifts into Working), not a jump cut: keyed
  // to list membership/order so streaming updates don't force synchronous layout reads every frame
  const flipKey = [...needs, ...working, ...paused, ...idle].map((o) => `${o.state}:${o.id ?? o.tid}`).join(",") + "|" + top.map((t) => t.id).join(",") + "|" + recent.map(({ t }) => t.id).join(",");
  const listRef = useRef<HTMLDivElement>(null), navRef = useRef<HTMLElement>(null), tops = useRef(new Map<string, number>()), flipped = useRef(flipKey);
  // from where each stands on screen as the list changes, so a slide cut short by the next goes on from there (review 37:
  // it began again from its old end, 34 px in a frame), and neither a scroll nor a folder folded since counts as a move
  const sliding = () => [...listRef.current?.querySelectorAll<HTMLElement>("[data-flip], [data-slide]") ?? []], idOf = (el: HTMLElement) => (el.dataset.flip ?? el.dataset.slide)!;
  const seen = () => new Map(sliding().map((el) => [idOf(el), el.getBoundingClientRect().top]));
  if (flipped.current !== flipKey) { flipped.current = flipKey; tops.current = seen(); }
  useLayoutEffect(() => {
    const box = listRef.current, was = tops.current;
    if (!box || !was.size || window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    const { top: from, bottom: to } = box.getBoundingClientRect(), out = (y: number) => y < from - 60 || y > to;
    const all = sliding();
    for (const el of all) for (const a of el.getAnimations()) if (a.id === "slide") a.cancel();
    const now = seen();
    // how many of the others each one passes: the conversation that changed passes most, so it goes over them (the one that
    // went furthest did, and a conversation that came second under Today went out of sight under the first)
    const before = new Map([...was.keys()].map((id, i) => [id, i])), order = [...now.keys()].filter((id) => before.has(id));
    const passes = (id: string) => { const i = order.indexOf(id), b = before.get(id)!; return order.filter((o, j) => j !== i && (before.get(o)! < b) !== (j < i)).length; };
    for (const el of all) {
      const y0 = was.get(idOf(el)), y = now.get(idOf(el))!;
      if (out(y) && (y0 === undefined || out(y0))) continue; // (out of sight before and after)
      if (y0 === undefined) el.animate([{ opacity: 0 }, { opacity: 1 }], { id: "slide", duration: 200, easing: "ease-out" });
      // on the desk's own ground, a row over a heading: their words ran through each other. (The z-index also keeps the slide
      // on WebKit's main thread: one of the compositor's that took over from a slide cut short stood halfway again in its
      // last frame, 14 times in 104)
      else {
        const n = passes(idOf(el)), over = { zIndex: 2 * n + (el.dataset.flip ? 1 : 0), backgroundColor: win ? "var(--main)" : "var(--desk)", borderRadius: "7px" };
        if (n || Math.abs(y0 - y) > 1) el.animate([{ transform: `translateY(${y0 - y}px)`, ...over }, { transform: "none", ...over }], { id: "slide", duration: 200, easing: "cubic-bezier(0.2, 0, 0, 1)" });
      }
    }
  }, [flipKey]);
  // one Tab stop for the whole list, and the arrows between its rows (a year's list took hundreds of Tabs to pass, review
  // 32): the row the keyboard was on last, else the conversation on screen, else the first. Its own buttons come after it
  const wasOn = useRef<HTMLElement | null>(null);
  const stopAt = (el?: HTMLElement | null) => {
    if (!el || el.tabIndex === 0) return;
    for (const x of listRef.current?.querySelectorAll<HTMLElement>("[tabindex='0']") ?? []) x.tabIndex = -1;
    el.tabIndex = 0;
    // (not a folder's chevron, before its name: → and ← do that)
    for (const x of el.closest(".group")?.querySelectorAll("button") ?? []) if (el.compareDocumentPosition(x) & Node.DOCUMENT_POSITION_FOLLOWING) x.tabIndex = 0;
  };
  const navOf = (e: React.SyntheticEvent) => (e.target as Element).closest<HTMLElement>("[data-nav]") ?? (e.target as Element).closest(".group")?.querySelector<HTMLElement>("[data-nav]");
  const settle = () => { const box = listRef.current, q = (at: string) => box?.querySelector<HTMLElement>(`[data-nav]${at}`); stopAt(wasOn.current?.isConnected ? wasOn.current : q("[aria-current]") ?? q("")); };
  useLayoutEffect(settle);
  const arrows = (e: React.KeyboardEvent) => {
    const el = navOf(e), all = [...listRef.current!.querySelectorAll<HTMLElement>("[data-nav]")], i = el ? all.indexOf(el) : -1;
    if (i < 0 || e.metaKey || e.ctrlKey || e.altKey) return;
    const to = { ArrowDown: i + 1, ArrowUp: i - 1, Home: 0, End: all.length - 1 }[e.key], fold = { ArrowRight: "false", ArrowLeft: "true" }[e.key];
    if (to !== undefined) { e.preventDefault(); all[Math.max(0, Math.min(all.length - 1, to))].focus(); }
    // → and ← unfold and fold, as in any tree
    const twist = fold && (el!.matches("[aria-expanded]") ? el! : el!.closest("[data-drop]")?.querySelector<HTMLElement>("[aria-expanded]"));
    if (twist && twist.getAttribute("aria-expanded") === fold) { e.preventDefault(); twist.click(); }
  };
  // the conversation on screen in sight, when it was opened from somewhere else than its row (the palette, a notification)
  useEffect(() => {
    if (win) return; // (it opens at its top)
    const box = listRef.current, rows = [...(box?.querySelectorAll("[aria-current=page]") ?? [])], r = box?.getBoundingClientRect();
    const seen = (e: Element) => { const q = e.getBoundingClientRect(); return q.bottom > r!.top && q.top < r!.bottom; };
    if (r?.height && rows.length && !rows.some(seen)) rows[0].scrollIntoView({ block: "nearest" });
  }, [active, activeTid]);
  // what can be done with a conversation, the same in every list (under its folder it had no Open in CLI, and at work no menu)
  const actsOf = (t: Thread, o?: Open): Acts => {
    const known = saved.has(t.id), id = known || !!o?.id;
    return {
      onClick: o ? () => onSwitch?.(o.tid) : t.shut ? undefined : onOpenThread && (() => onOpenThread(t)), onClose: o && !o.tid.startsWith("far:") && onClose ? () => onClose(o.tid) : undefined, onReveal,
      onRename: id && onRename && !t.shut ? (title) => onRename(t, title) : undefined, onPin: known && onPin ? () => onPin(t, !t.pinned) : undefined,
      ...(known && { onHide: onHide && !t.shut ? () => onHide(t) : undefined, onContinue: onContinue && (() => onContinue(t)), onOpenCli: onOpenCli && (() => onOpenCli(t)),
        onGrab: o && o.state !== "idle" && o.state !== "stopped" ? undefined : grab(chatGrab(t)), onMoveMenu: onMove && ((at: At) => setDest({ at, item: chatGrab(t) })) }),
    };
  };
  const rowOf = (t: Thread, where: "day" | "in", more: { sub?: boolean; indent?: number; noPlace?: boolean; lifted?: boolean; wide?: { at?: string }; o?: Open } = {}) => {
    const o = more.o ?? openAs.get(t.id);
    return <Row key={t.id} id={`${where}:${t.id}`} t={t} nth={where === "day" ? nths.get(o?.tid ?? t.id) : undefined} acts={actsOf(t, o)} active={o ? o.tid === activeTid : t.id === active} dragged={drag?.item.kind === "chat" && drag.item.t.id === t.id} edit={edit} setEdit={setEdit} {...more} o={o} />;
  };
  // one open now, by what it needs: named and placed as it is open, else as it is saved
  const openRow = (o: Open) => rowOf({ ...saved.get(o.id ?? ""), id: o.id ?? o.tid, title: o.title, place: o.place, pc: o.pc }, "day", { o, lifted: true });
  // a list in a place or a project: its newest 15, then "Show more" (the rest, and the place's older ones the core holds back)
  const [more, setMore] = useState<Record<string, boolean>>({});
  const listed = (key: string, dir: string, rows: Thread[], indent: number, group = "") => {
    const older = Math.max(0, (totals[dir]?.[group] ?? rows.length) - rows.length), all = more[key];
    const hidden = all ? older : Math.max(0, rows.length - 15) + older;
    return <>
      {(all ? rows : rows.slice(0, 15)).map((t) => rowOf(t, "in", { sub: true, indent }))}
      {hidden > 0 && <MoreButton key="more" n={hidden} indent={indent + 6} go={() => { setMore((m) => ({ ...m, [key]: true })); if (older > 0) onMore?.(dir); }} />}
    </>;
  };
  // a project's name typed: Enter or leaving the box keeps it, Esc drops it
  const nameInput = (init: string, indent: number, done: (name: string | null) => void) => <input key="name" autoFocus defaultValue={init} aria-label="Project name" placeholder="Project name" maxLength={60}
    onBlur={(e) => { if (left(e)) done(e.currentTarget.value.trim() || null); }} onKeyDown={(e) => { if (e.nativeEvent.isComposing) return; if (e.key === "Enter") done(e.currentTarget.value.trim() || null); if (e.key === "Escape") { e.preventDefault(); done(null); } }}
    style={{ marginLeft: indent + 2 }} className="mr-[2px] rounded-md border border-line-strong bg-card px-[7px] py-1 text-ink outline-none" />;
  // a project: its row (a drop target, dragged to another folder, its own menu) and, unfolded, its conversations
  const groupBlock = (dir: string, name: string, threads: Thread[], indent: number) => {
    const key = `g\u0000${dir}\u0000${name}`, shown = fold[key] ?? true, sp = { dir, group: name }, count = totals[dir]?.[name] ?? threads.length;
    if (renaming?.dir === dir && renaming.name === name) return <div key={key}>{nameInput(name, indent, (v) => { setRenaming(null); if (v && v !== name) onGroup?.("rename", dir, name, v); })}</div>;
    const menuHere = (e: React.MouseEvent | React.KeyboardEvent) => { const at = onGroup ? menuAt(e) : null; if (at) { e.preventDefault(); setGroupMenu({ at, dir, name }); } };
    return (
      <div key={key}>
        <div data-drop={spotKey(sp)} onPointerDown={grab({ kind: "group", dir, name })} onContextMenu={menuHere} onKeyDownCapture={menuHere} style={indent ? { paddingLeft: indent } : undefined}
          className={`group flex items-center rounded-md text-ink-2 hover:bg-hover ${dropCls(sp)} ${drag?.item.kind === "group" && drag.item.dir === dir && drag.item.name === name ? "opacity-45" : ""}`}>
          <button data-nav tabIndex={-1} onClick={() => setFold((f) => ({ ...f, [key]: !shown }))} aria-expanded={shown} aria-label={`${shown ? "Hide" : "Show"} ${name}'s conversations`}
            className="grid size-6 flex-none place-items-center rounded text-faint hover:bg-hover hover:text-ink">
            <ChevronRight size={14} strokeWidth={1.5} className={`transition-transform duration-150 ${shown ? "rotate-90" : ""}`} />
          </button>
          <Layers size={13} strokeWidth={1.5} aria-hidden="true" className="ml-1 flex-none text-faint" />
          <span className="min-w-0 flex-1 truncate py-1.5 pl-2">{name}</span>
          {count > 0 && <span className="mr-1 text-[11.5px] tabular-nums text-faint">{count}</span>}
          {onGroup && <button tabIndex={-1} title="More" aria-label={`${name}: more`} onClick={(e) => { const r = e.currentTarget.getBoundingClientRect(); setGroupMenu({ at: { x: r.left, y: r.bottom }, dir, name }); }}
            className="mr-1 grid size-6 flex-none place-items-center rounded text-faint opacity-0 hover:bg-field hover:text-ink focus-visible:opacity-100 group-hover:opacity-100"><Ellipsis size={14} strokeWidth={1.5} /></button>}
        </div>
        {shown && (count ? listed(key, dir, threads, indent + 28, name) : <div className="py-1 text-[12px] italic text-faint" style={{ paddingLeft: indent + 34 }}>No chats yet</div>)}
      </div>
    );
  };
  // the menus of a folder, of a project and of where to move something
  const menus = <>
      {projectMenu && (() => { const { p, at } = projectMenu, shut = () => setProjectMenu(null); return <PopMenu at={at} label={p.name} onClose={shut}>{menuGroups([
        <Item icon={Plus} label="New chat here" go={() => { shut(); (p.path === home ? onNewChat : () => onOpenProject?.(p))?.(); }} />,
        onGroup && <Item icon={Layers} label="New project here" go={() => { shut(); setAdding(p.path!); setFold((f) => ({ ...f, [p.path!]: true })); }} />,
      ], p.path !== home && folderItems(p.path && bare(p.path), farOf(p.path) ? undefined : onReveal, shut), p.path !== home && onForget && <Item icon={Trash2} label="Remove from the list" title="Its files and conversations stay; Open folder brings it back" go={() => { shut(); onForget(p.path!); }} />)}</PopMenu>; })()}
      {groupMenu && (() => { const g = groupMenu, shut = () => setGroupMenu(null); return <PopMenu at={g.at} label={g.name} onClose={shut}>{menuGroups(
        onNewChatIn && <Item icon={Plus} label="New chat here" go={() => { shut(); onNewChatIn(g.dir, g.name); }} />, [
        <Item icon={Pencil} label="Rename" go={() => { shut(); setRenaming({ dir: g.dir, name: g.name }); }} />,
        <Item icon={FolderInput} label="Move to…" go={() => { shut(); setDest({ at: g.at, item: { kind: "group", dir: g.dir, name: g.name } }); }} />,
      ], <Item icon={Trash2} label="Delete project" title="Its conversations stay in the folder" bad go={() => { shut(); onGroup?.("delete", g.dir, g.name); }} />)}</PopMenu>; })()}
      {dest && <PopMenu at={dest.at} label="Move to" onClose={() => setDest(null)}>
        <div className="px-3 pb-0.5 pt-1 text-[11.5px] text-faint">Move to</div>
        {places.map((pl) => <Fragment key={pl.dir}>
          <button role="menuitem" disabled={!fits(dest.item, { dir: pl.dir })} onClick={() => { const it = dest.item; setDest(null); drop(it, { dir: pl.dir }); }} className={menuItem}>
            {pl.dir === home ? <MessageSquare size={14} strokeWidth={1.5} className="text-muted" /> : <FolderOpen size={14} strokeWidth={1.5} className="text-muted" />}<span>{pl.before && <span className="text-faint">{pl.before}</span>}{pl.name}</span></button>
          {dest.item.kind === "chat" && pl.groups.map((g) => <button key={g} role="menuitem" disabled={!fits(dest.item, { dir: pl.dir, group: g })} onClick={() => { const it = dest.item; setDest(null); drop(it, { dir: pl.dir, group: g }); }}
            style={{ paddingLeft: 25 }} className={menuItem}><Layers size={14} strokeWidth={1.5} className="text-muted" />{g}</button>)}
        </Fragment>)}
      </PopMenu>}
  </>;
  const listOn = { onKeyDown: arrows, onFocus: (e: React.FocusEvent) => { const el = navOf(e); if (el) stopAt(wasOn.current = el); } };
  // rows keep their height and the list scrolls (*:shrink-0): a row's truncate hides its overflow, so in a full list the
  // flex column squeezed every row to fit and they overlapped (desktop 0.1.64, with many saved conversations)
  // relative: the rows' offsetTop for the sliding; tz-edges fades the list at its ends, so a row cut by the scroll reads
  // as more to come, not as a sliced heading (design review 10)
  const list = (
      <div key={computers?.at ?? "here"} ref={listRef} {...listOn} className={`tz-edges tz-tiles relative flex min-h-0 flex-1 flex-col gap-0.5 overflow-y-auto pb-[18px] *:shrink-0 ${computers ? "tz-fade" : ""} ${drag ? "tz-dragging" : ""}`}>
      {pcNow && away(pcNow) && opensIt && <AwayNote c={pcNow} />}
      {pcNow && !opensIt && <NotShared c={pcNow} onAsk={computers?.onAsk} onLeave={computers?.onLeave} />}
      {/* the conversations open now by what they need: an answer from you, time to work, nothing (when more than one is open);
          then every saved one by when it last ran, its project and age under its name; then the projects (2026-11-18) */}
      {([["Needs you", needs], ["Working", working], ["Paused", paused], ["Open", idle]] as const).map(([head, list]) => list.length > 0 && (
        <div key={head} className="flex flex-col gap-0.5">
          <div data-slide={head} className={groupHead}><span className="flex-1">{head}</span><span className="tabular-nums">{list.length}</span></div>
          {list.map(openRow)}
        </div>
      ))}
      {/* the pinned ones, each in its place for good: after what needs you, before what comes and goes with the day */}
      {top.length > 0 && <div className="flex flex-col gap-0.5"><div data-slide="Pinned" className={groupHead}>Pinned</div>{top.map((t) => rowOf(t, "day"))}</div>}
      {(["Today", "Yesterday", "This week", "Earlier"] as const).map((day) => {
        const list = recent.filter(({ t }) => dayOf(t.at) === day);
        return list.length > 0 && <div key={day} className="flex flex-col gap-0.5"><div data-slide={day} className={groupHead}>{day}</div>{list.map(({ t }) => rowOf(t, "day", { noPlace: samePlace }))}</div>;
      })}
      {/* the plain chats, folded as a folder is: their projects, then the chats in none, all of them by "Show more" (until
          2026-12-17 only the projects: the heading looked empty). The heading takes a dropped conversation back to Chats, its
          + makes a project */}
      {home && onGroup && (() => {
        const shown = fold["\u0000chats"] ?? false, n = Object.values(totals[home] ?? {}).reduce((a, b) => a + b, 0) || chats.length;
        return <div data-slide="Chats" className="flex flex-col gap-0.5">
          <div data-drop={spotKey({ dir: home })} className={`${groupHead} group flex items-center rounded-md ${dropCls({ dir: home })}`}>
            <button data-nav tabIndex={-1} onClick={() => setFold((f) => ({ ...f, "\u0000chats": !shown }))} aria-expanded={shown} aria-label={`${shown ? "Hide" : "Show"} the chats`}
              className="-my-1 flex flex-1 items-center gap-1 rounded text-left hover:bg-transparent! hover:text-ink">
              Chats<ChevronRight size={12} strokeWidth={1.75} className={`text-faint transition-transform duration-150 ${shown ? "rotate-90" : ""}`} />
            </button>
            {/* the count where the other headings have theirs; under the pointer the + takes its place */}
            {n > 0 && <span className="tabular-nums transition-opacity group-hover:opacity-0 group-has-[:focus-visible]:opacity-0">{n}</span>}
            <span className="relative w-0 self-stretch"><button tabIndex={-1} title="New project in Chats" aria-label="New project in Chats" onClick={() => { setAdding(home); setFold((f) => ({ ...f, "\u0000chats": true })); }}
              className="absolute -right-[7px] top-1/2 grid size-6 -translate-y-1/2 place-items-center rounded text-faint opacity-0 hover:bg-hover hover:text-ink focus-visible:opacity-100 group-hover:opacity-100"><Plus size={14} strokeWidth={1.5} /></button></span>
          </div>
          {shown && chatGroups.map((g) => groupBlock(home, g, chats.filter((t) => t.group === g), 0))}
          {shown && adding === home && nameInput("", 0, (v) => { setAdding(null); if (v) onGroup("add", home, v); })}
          {shown && listed("\u0000chats", home, chats.filter((t) => !t.group), 0)}
        </div>;
      })()}
      {/* the folders (until 2026-12-17 "Projects"): each holds its projects, then its conversations in none */}
      {projects.length > 0 && <div data-slide="Folders" className={groupHead}>Folders</div>}
      {projects.map((p) => {
        // folded until unfolded by hand: its conversations are in Recent too (unfolded on open, desktop 0.1.76 listed each twice)
        const key = p.path ?? p.name, shown = fold[key] ?? false, groups = p.groups ?? [];
        const loose = p.threads.filter((t) => !t.group), sp = p.path ? { dir: p.path } : null;
        return (
        <div key={key} data-slide={`at ${key}`}>
          <div data-drop={sp ? spotKey(sp) : undefined} onContextMenu={(e) => { const at = p.path && onOpenProject ? menuAt(e) : null; if (at) { e.preventDefault(); setProjectMenu({ p, at }); } }}
            onKeyDownCapture={(e) => { const at = p.path && onOpenProject ? menuAt(e) : null; if (at) { e.preventDefault(); setProjectMenu({ p, at }); } }}
            className={`group flex items-center rounded-md text-ink-2 ${p.path && p.path === active ? "bg-selected text-ink" : ""} ${sp ? dropCls(sp) : ""}`}>
            {/* the chevron's stroke on the other rows' text edge (it sat 4 px in from it, design review 14) */}
            {p.threads.length > 0 || groups.length > 0 || adding === p.path ? (
              <button tabIndex={-1} onClick={() => setFold((f) => ({ ...f, [key]: !shown }))} aria-expanded={shown} aria-label={`${shown ? "Hide" : "Show"} ${p.name}'s conversations`}
                className="grid size-6 place-items-center rounded text-faint hover:bg-hover hover:text-ink">
                <ChevronRight size={14} strokeWidth={1.5} className={`transition-transform duration-150 ${shown ? "rotate-90" : ""}`} />
              </button>
            ) : <span className="w-6" />}
            <button data-nav tabIndex={-1} disabled={!onOpenProject} onClick={() => onOpenProject?.(p)} title={onOpenProject ? tilde(bare(p.path ?? p.name), home) : "Available in the desktop app"}
              className={`flex min-w-0 flex-1 items-center gap-2 rounded-md py-1.5 pl-1 pr-[9px] text-left disabled:cursor-default disabled:text-muted ${p.path && p.path === active ? "hover:bg-transparent!" : "enabled:hover:bg-hover"}`}>
              <span className="flex-1 truncate">{p.before && <span className="text-faint">{p.before}</span>}{p.name}</span>
              {p.pending ? <span className="rounded-full bg-live px-1.5 text-[10.5px] font-semibold leading-[17px] text-on-accent">{p.pending}</span> : null}
            </button>
            {onGroup && p.path && <button tabIndex={-1} title={`New project in ${p.name}`} aria-label={`New project in ${p.name}`} onClick={() => { setAdding(p.path!); setFold((f) => ({ ...f, [key]: true })); }}
              className="mr-1 grid size-6 flex-none place-items-center rounded text-faint opacity-0 hover:bg-field hover:text-ink focus-visible:opacity-100 group-hover:opacity-100"><Plus size={14} strokeWidth={1.5} /></button>}
          </div>
          {shown && p.path && groups.map((g) => groupBlock(p.path!, g, p.threads.filter((t) => t.group === g), 16))}
          {shown && p.path && adding === p.path && nameInput("", 16, (v) => { setAdding(null); if (v && onGroup) onGroup("add", p.path!, v); })}
          {shown && listed(key, p.path ?? key, loose, 0)}
        </div>
        );
      })}
      {menus}
      {removed.length > 0 && <RemovedGroup rows={removed} total={removedTotal} onMore={onMoreRemoved} onRestore={onRestore} />}
      </div>
  );
  /** All conversations as a window (ChatsWindow.tsx): the same rows, menus and drags, its places a column of their own. */
  const chatsWindow = ({ onClose: shut, onSearch: look }: NonNullable<Props["win"]>) => {
    const count = (dir: string | undefined, n: number, group?: string) => Math.max(n, group !== undefined ? totals[dir ?? ""]?.[group] ?? 0 : Object.values(totals[dir ?? ""] ?? {}).reduce((a, b) => a + b, 0));
    const inside = (dir: string, groups: string[], all: Thread[]): Place[] => groups.map((g) => { const l = all.filter((t) => t.group === g); return { key: spotKey({ dir, group: g }), kind: "group", name: g, path: dir, threads: l, count: count(dir, l.length, g) }; });
    const newest = (l: Thread[]) => [...l].sort((a, b) => (b.at ?? 0) - (a.at ?? 0)), chatsAt = pcNow ? pcNow.home ?? undefined : home ?? undefined;
    const list: Place[] = [...(chats.length || (home && onGroup) ? [{ key: "chats", kind: "chats" as const, name: "Chats", path: chatsAt, threads: newest(chats), count: count(chatsAt, chats.length) }, ...(home ? inside(home, chatGroups, chats) : [])] : []),
      ...projects.flatMap((p): Place[] => [{ key: p.path ?? p.name, kind: "folder", name: p.name, before: p.before, path: p.path, threads: newest(p.threads), count: count(p.path, p.threads.length), pending: p.pending }, ...(p.path ? inside(p.path, p.groups ?? [], p.threads) : [])])];
    const spot = (p: Place): Spot | null => (!p.path ? null : p.kind === "group" ? { dir: p.path, group: p.name } : { dir: p.path }), folder = (p: Place) => projects.find((x) => x.path === p.path && x.name === p.name);
    return <ChatsWindow key={computers?.at ?? "here"} at={place} onAt={setPlace} onClose={shut} onSearch={look} home={home} places={list} open={[["Needs you", needs], ["Working", working], ["Paused", paused], ["Open", idle]]} pinned={top} recent={recent.map(({ t }) => t)}
      removed={removed} removedTotal={removedTotal} onMoreRemoved={onMoreRemoved} onRestore={onRestore} onMore={(p) => p.path && onMore?.(p.path)}
      switcher={computers && <ComputerSwitch list={computers.list} at={computers.at} now={computers.now} onPick={(id) => { setPlace(ALL); computers.onPick(id); }} />}
      blocked={pcNow && !opensIt ? <NotShared c={pcNow} onAsk={computers?.onAsk} onLeave={computers?.onLeave} /> : undefined} note={pcNow && away(pcNow) && opensIt ? <AwayNote c={pcNow} /> : undefined}
      rowOf={(t, at) => rowOf(t, "day", { wide: { at: at ?? t.place } })} openRow={(o) => rowOf({ ...saved.get(o.id ?? ""), id: o.id ?? o.tid, title: o.title, place: o.place, pc: o.pc }, "day", { o, lifted: true, wide: { at: o.place } })}
      list={listOn} listRef={listRef} navRef={navRef} settle={settle} dragging={!!drag}
      dropOf={(p) => { const sp = onMove || onGroup ? spot(p) : null; return { ...(sp && { "data-drop": spotKey(sp), className: dropCls(sp) }), ...(p.kind === "group" && p.path && { onPointerDown: grab({ kind: "group", dir: p.path, name: p.name }) }) }; }}
      naming={(p) => ({
        instead: p.kind === "group" && renaming?.dir === p.path && renaming?.name === p.name ? nameInput(p.name, 18, (v) => { setRenaming(null); if (v && v !== p.name) { onGroup?.("rename", p.path!, p.name, v); if (!list.some((x) => x.key === spotKey({ dir: p.path!, group: v }))) follow({ dir: p.path!, group: p.name }, { dir: p.path!, group: v }); } }) : undefined,
        after: p.kind !== "group" && p.path && adding === p.path ? nameInput("", 18, (v) => { setAdding(null); if (v) onGroup?.("add", p.path!, v); }) : undefined })}
      onMenu={(p, at) => { if (p.kind === "group") { if (onGroup) setGroupMenu({ at, dir: p.path!, name: p.name }); } else if (p.path && onOpenProject) setProjectMenu({ at, p: folder(p) ?? { name: p.name, path: p.path, open: false, threads: p.threads } }); }}
      onNew={(p) => (p.kind === "chats" ? onNewChat : p.kind === "group" ? onNewChatIn && (() => onNewChatIn(p.path!, p.name)) : onOpenProject && p.path ? () => onOpenProject(folder(p)!) : undefined)} />;
  };
  // what is dragged, and where it goes when let go (over the whole window: the sidebar is a level of its own)
  const dragged = drag && createPortal(<div className="pointer-events-none fixed z-50 flex max-w-[280px] items-center gap-1.5 rounded-md px-2.5 py-1 text-[12.5px] text-ink" style={{ left: drag.x + 14, top: drag.y + 10, background: "var(--pop)", boxShadow: "var(--shadow-pop)" }}>
        <span className="truncate">{drag.item.kind === "chat" ? drag.item.t.title : drag.item.name}</span>
        {drag.over && <span className="flex-none text-accent-ink">→ {spotName(spotOf(drag.over))}</span>}
      </div>, floatsOn());
  const ctx = { onNewChat, onOpenFolder, onSettings, planLeft, far: !!pcNow };
  if (win) return <>{chatsWindow(win)}{menus}{dragged}</>;
  // slim (lib/chrome.ts SIDEBAR): the same parts in a rail of icons. Its words come with the pointer or the keyboard; all
  // conversations are a window of their own (until 2027-01-02 they opened here, and only the same button shut them again)
  if (slim) return (
    // (a pressed one keeps no focus: it came back with the window's Esc, and the rail stood open with its words)
    <aside aria-label="Conversations" data-slim="" className="tz-quiet-rail" onClickCapture={(e) => { if (e.detail) (e.target as Element).closest<HTMLElement>("button, a")?.blur(); }}>
      <SidebarCtx.Provider value={ctx}>
      <div className="tz-qpart"><Slot name="sidebar.top" props={{}} /></div>
      <div className="tz-qpart">
        {pcNow && <button className="tz-qrow" onClick={slim.all} aria-haspopup="dialog" aria-label={`Conversations of ${pcNow.name}`}><i><Monitor {...icon} className="text-live-ink" /></i><span className="tz-qword">{pcNow.name}</span></button>}
        <button className="tz-qrow tz-qsearch" onClick={onSearch} aria-haspopup="dialog" aria-label="Search"><i><Search {...icon} /></i><span className="tz-qword">Search<kbd>{keysOf("⌘K")}</kbd></span></button>
        <button data-side-show className="tz-qrow" onClick={slim.all} aria-haspopup="dialog" aria-label="All conversations"><i><List {...icon} /></i><span className="tz-qword">All conversations<kbd>{keysOf("⌘B")}</kbd></span></button>
      </div>
      <RailChats chats={slim.chats} />
      <div className="tz-qpart"><Slot name="sidebar.footer" props={{ planLeft }} /></div>
      </SidebarCtx.Provider>
    </aside>
  );
  return (
    // the column's whole width, whatever its rows: with a short list it shrank to them and left a strip of the window's
    // background between it and the conversation (desktop 0.1.75)
    <aside aria-label="Conversations" className="flex min-w-0 flex-1 flex-col gap-0.5 overflow-hidden px-2.5 pb-3.5">
      {/* the window's one top row (design review 12, A2 of mockups/v9.html): the traffic lights, then the brand on their line,
          the sheet's header centred on it too (y 28); a drag region, its words too ("deep": Tauri's drag ignores children) */}
      <div data-tauri-drag-region="deep" className={`-mx-2.5 mb-1.5 flex h-[calc(48*var(--tz-pt))] flex-none items-center gap-2 pt-[calc(8*var(--tz-pt))] font-semibold tracking-[-0.01em] ${macOverlay ? "pl-[calc(92*var(--tz-pt)-var(--free-l,0px))]" : "pl-[18px]"}`}>
        {/* at work while any open conversation's reply runs (design review 13, D1) */}
        <Mark motion={working.length > 0 ? "pulse" : "still"} />
        <span>tazuna</span>
        {onFold && <button type="button" onClick={onFold} aria-label="Hide the sidebar" title={`Hide the sidebar (${keysOf("⌘B")})`} className="ml-auto mr-2 grid size-7 place-items-center rounded-md text-faint hover:bg-hover hover:text-ink"><PanelLeft {...icon} /></button>}
        {onDismiss && <button type="button" onClick={onDismiss} aria-label="Close conversations" title="Close conversations" className="ml-auto mr-2.5 grid size-7 place-items-center rounded-md text-muted hover:bg-hover hover:text-ink"><X {...icon} /></button>}
      </div>
      <button onClick={onSearch} className="tz-search mb-1 flex items-center gap-2 rounded-md border border-line px-[9px] py-[7px] text-left text-muted hover:bg-hover">
        <Search {...icon} /><span>Search</span><Kbd always>⌘K</Kbd>
      </button>
      {/* Search looks through every computer; from here on the column is the chosen one's, New chat too */}
      {computers && <ComputerSwitch list={computers.list} at={computers.at} now={computers.now} onPick={computers.onPick} />}
      <SidebarCtx.Provider value={ctx}>
      <Slot name="sidebar.top" props={{}} />
      {list}
      <div className="mt-auto"><Slot name="sidebar.footer" props={{ planLeft }} /></div>
      {dragged}
      </SidebarCtx.Provider>
    </aside>
  );
}

/** The sidebar's actions for its built-in parts (and a plugin that replaces one). */
export const SidebarCtx = createContext<{ onNewChat?: () => void; onOpenFolder?: () => void; onSettings?: () => void; planLeft?: string; /** the list is another computer's */ far?: boolean }>({});

export function NewChatButton() {
  const { onNewChat, far } = useContext(SidebarCtx);
  return <button disabled={!onNewChat} title={onNewChat ? undefined : far ? "Not possible there now" : "Available in the desktop app"} onClick={onNewChat} className="group flex w-full items-center gap-2 rounded-md px-[9px] py-[7px] text-left text-ink transition-colors enabled:hover:bg-hover disabled:cursor-default disabled:text-muted">
    <Plus {...icon} /><span>New chat</span><Kbd>⌘N</Kbd></button>;
}

export function OpenFolderButton() {
  const { onOpenFolder, far } = useContext(SidebarCtx);
  // (another computer's folders are not in this one's dialog: those it worked in are in the list)
  if (far) return null;
  return <button disabled={!onOpenFolder} title={!onOpenFolder ? "Available in the desktop app" : undefined} onClick={onOpenFolder} className="group flex w-full items-center gap-2 rounded-md px-[9px] py-[7px] text-left text-ink transition-colors enabled:hover:bg-hover disabled:cursor-default disabled:text-muted">
    <FolderOpen {...icon} /><span>Open folder</span><Kbd>⌘O</Kbd></button>;
}


export function SettingsRow() {
  const { onSettings } = useContext(SidebarCtx);
  return (
    <div className="border-t border-line pt-1.5">
      <button disabled={!onSettings} title={!onSettings ? "Available in the desktop app" : undefined} onClick={onSettings} className="group flex w-full items-center gap-2 rounded-md px-[9px] py-[7px] text-left text-muted transition-colors enabled:hover:bg-hover enabled:hover:text-ink disabled:cursor-default">
        {/* a gear: the "S" in a circle read as someone's avatar (design review 10) */}
        <Settings {...icon} />
        <span>Settings</span>
        {/* planLeft stays in the context for a plugin; the plan's figures are by the composer now */}
        <Kbd>⌘,</Kbd>
      </button>
    </div>
  );
}
