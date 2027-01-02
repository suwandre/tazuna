import { Suspense, createContext, lazy, useCallback, useContext, useEffect, useLayoutEffect, useMemo, useRef, useState, type CSSProperties, type ReactNode } from "react";
import { flushSync } from "react-dom";
import { Bot, ChevronDown, ChevronLeft, ChevronRight, Columns3, Copy, Folder, FolderOpen, FolderPlus, GitBranch, Globe, Layers, LoaderCircle, Lock, LogOut, MessagesSquare, PanelLeft, PanelRight, SquareArrowOutUpRight, SquareTerminal, Terminal, Volume2, X } from "lucide-react";
import { AgentPanel } from "./components/AgentPanel";
import { Approval } from "./components/Approval";
import { MakeAsk } from "./components/MakeAsk";
import { COST, JOBS_TAB } from "./components/Jobs";
import { JobsCtx, type Jobs } from "./lib/making";
import { Composer, MODES, PICK_MODEL, type Completions } from "./components/Composer";
import { DRAFT, NEW, QUEUE, addDraft, hasDraft, joined, keep, keptDraft, moveDraft, recover, saveFlights, startedKey, takeQueue, type Flight } from "./lib/drafts";
import { DiffView } from "./components/DiffView";
import { FilePeek, PEEK_FILE, type PeekRequest } from "./components/FilePeek";
import { AutomationsCtx, AutomationsView, Later, type AutoStart } from "./components/Automations";
import { ReviewView } from "./components/ReviewView";
import { MAYS, mayOf, nameFrom, whenOf, whenWords, type AutoRun, type Automation, type Automations, type Draft, type When } from "./lib/automations";
import { Palette, Shortcuts, type Action } from "./components/Palette";
import { OPEN_EARLIER, type OpenEarlier } from "./components/Earlier";
import { ask, ChatsCtx, KNOWN, titled as withTitles, useAsked, type ChatRef } from "./lib/chats";
import { messageAt } from "./lib/earlier";
import { creatorMessage, dryRun, summary, widgetData, widgetId, widgets, type UserWidget } from "./lib/widgets";
import { footprint, load, onPaletteChange, pluginActions, safeMode, setActions, setData, unload } from "./lib/plugins";
import { SettingsView, TAB } from "./components/SettingsView";
import { SideChat } from "./components/SideChat";
import { UsageView } from "./components/UsageView";
import { PrView } from "./components/PrView";
import { BestOfStart, LanesView, laneStats, type Lane, type Lanes } from "./components/BestOf";
import { Toaster } from "./components/Toaster";
import { Part } from "./components/Stopped";
import { SETUP, Setup } from "./components/Setup";
import { checksOf as prChecks, kept, prChip, type Pr } from "./lib/pr";
import { checkUpdate, setCommands, setReplying, watchUpdates } from "./lib/update";
import { routeLine } from "./lib/route";
import { lastDays, today as todayOf, type Row } from "./lib/usage";
import { PANEL, capital, filesApp, generated, tilde, unDot, usd, type ChangedFile, type Message, dockState, escFor, keysOf, panelState, sideSize, termSize } from "./lib/types";
import { askTerminal, atWork, keyOf, useAllTerms, useTerms } from "./lib/terms";
import { BROWSE, browser, onFirstPage, pageInFront, usePage } from "./lib/browser";
import { isBrowser, withPicks } from "./lib/onpage";
import { Sep } from "./components/Sep";
import type { Turn } from "./components/Receipt";
import { PanelEdge, Rail, UserPanel, WorkCtx, openUsage, type Work } from "./components/Rail";
import { Guard, Slot, slots } from "./lib/slots";
import { meetSubs, SubOpen, SubPart } from "./lib/subs";
import { QuietCard, QuietDots, type RailChat } from "./components/Quiet";
import { PlanComing, PlanPill } from "./components/Plan";
import { FOCUSABLE } from "./lib/dialog";
import { copyId, Sidebar, age, copyPath, macOverlay, standing, stopsOf, type Open as SidebarOpen, type Spot } from "./components/Sidebar";
import { Coming, SWAP_OFF, Transcript } from "./components/Transcript";
import { CoreFailed, Start, type StartItem } from "./components/Start";
import { ConvNumbers, NumbersSoon } from "./components/Stats";
import { StatusBar } from "./components/StatusBar";
import { getVersion } from "@tauri-apps/api/app";
import * as demo from "./lib/demo";
import { askedBefore, atRest, checksFail, asked, askedInput, batchOf, changedCount, clockOf, coreGone, failedLast, heldTurn, landed, messages as viewMessages, promptsIn, queued, readableError, replyOut, resetIn, sessionIds, shown, standingAt, there, unsaved, usage as viewUsage, went, type Clock, short } from "./lib/fromView";
import { keyId } from "./lib/keys";
import { cacheOf } from "./lib/live";
import { modelLabel, shortTitle, titleFrom, type Usage, type Thread as ListRow } from "./lib/types";
import { base, folderNames, isWorktree } from "./lib/folders";
import { away, bare, farHome, farOf, OnCtx, opens, shortName, type Computer, type Computers } from "./lib/computers";
import type { Far } from "./components/Browser";
import { AsksHere, OnComputer, ReadOnly, THIS } from "./components/Computers";
import { isFree, price, priceSaid } from "./components/ModelPicker";
import { choiceKey, dearer, nextFree, priceOf } from "./lib/routes";
import { Leave, type Going } from "./components/Leave";
import { ModelServers } from "./components/ModelServers";
import { MarkdownPeekCtx } from "./lib/markdown";
import { farPage, FarPagesCtx, farSaid, pagesMade, strays, thereOf, type Pc } from "./lib/farpages";
import { PicturesCtx, type Source as PictureSource } from "./components/Pictures";
import { share, useShared } from "./lib/picture";
import { dismiss, dismissKey, toast } from "./lib/toast";
import { clockIs } from "./lib/clock";
import { FIND } from "./components/FindBar";
import { afterGit, deskOf, doneSaid, ENDS, gitAtWork, onLeft, setDesk, STEPS, useAtWork, type Desk } from "./lib/commit";
import { dueConsoles, goesOnAt, items as accountItems, mine as accountOf, trackedOnly, withLive } from "./lib/health";
import { Parts } from "./components/Sep";

/** What is open over the window or the box that Esc should shut before the work panel over the conversation: menus and
 * popovers (`tz-pop`; a closed one's fading copy is `tz-out`), the completion menu, dialogs. */
const MENUS = ".tz-pop:not([data-panel]):not(.tz-out), [role=menu], [role=listbox], [role=dialog]:not(.tz-out), dialog[open]";

// the work panel's width, dragged by its edge (lib/types.ts `panelState`)
const PANEL_W = "tazuna.panel-width", PANEL_OPEN = "tazuna.panel-open", PAGE_W = "tazuna.browser-width";
// the sidebar's width and whether it shows, where the terminal is ("bottom", under the conversation, or "side", in the work
// panel) and its height there
const SIDE_W = "tazuna.sidebar-width", SIDE_OPEN = "tazuna.sidebar-open", TERM_AT = "tazuna.terminal-at", TERM_H = "tazuna.terminal-height", TERM_W = "tazuna.terminal-wide";
const onWindows = typeof navigator !== "undefined" && navigator.userAgent.includes("Windows");
// the editor last picked in "Open in": a file's preview opens there too (it was the first one found on the machine)
const EDITOR = "tazuna.editor";
const editorOf = (apps: string[]) => { const all = apps.filter((a) => a !== "files" && a !== "terminal"), last = localStorage.getItem(EDITOR); return all.find((a) => a === last) ?? all[0]; };
// the route line under the box ("→ DeepSeek V4.1 Flash on DeepSeek, paid, about $0.005 a message") is hidden for now (design
// review 14: the user is unsure); `localStorage["tazuna.route-line"] = "on"` brings it back. What shares its line stays: the
// plan running low, Claude signed out, a model not restored
const ROUTE_LINE = typeof localStorage !== "undefined" && localStorage.getItem("tazuna.route-line") === "on";
const NO_USAGE: Usage = { contextPct: 0, contextUsed: "0", contextMax: "", plan5h: null, plan5hReset: "", planWeek: null, threadCost: 0, threadTurns: 0, cachedPct: 0, saved: 0, today: 0, todayTurns: 0, todaySeries: [], balance: null };
import { ACCENT, ACCENTS, GROUND, NUMBERS, THEME, groundNow, SIDEBAR, GROUND_AS, GROUND_AT, accentNow, applyLooks, darkNow, groundAs, groundAt, sidebarNow, look, stepZoom, useLook } from "./lib/chrome";
import { HOTKEY, composed, core, defaultHotkey, inTauri, menuKeys, mergeAgent, mergeSub, type SubFull, type Accounts, type ClaudeSetup, type Diff, type ModelChoice, type Models, type SendDraft, type SessionRow, type Sessions, type UsageSource, type View } from "./lib/tazuna";
import { keepPick, savedPick, startPick, type StartPick, withEffort, withModel } from "./lib/startPick";
import { once } from "./lib/once";
import { listen } from "@tauri-apps/api/event";
import { Branches, type BranchPlace, type Start as StartBranch } from "./components/Branches";
import { CheckRow, MenuRule, PopMenu, Segmented, accentButton, menuItem, quietButton } from "./components/Controls";
// the work panel's Terminal tab: xterm.js and its shells load the first time it shows (components/Terminal.tsx)
const TerminalPane = lazy(() => import("./components/Terminal"));
// its Browser tab, in the same way
const BrowserPane = lazy(() => import("./components/Browser"));
// (its first drawing waits for its faces, so it never shows in others)
const ReceiptPicture = lazy(() => import("./components/ReceiptPicture").then(async (m) => { await m.faces(); return m; }));
/** The receipt's picture that is open (lib/picture.ts), over all else: the slip it came from may have shut. */
function SharedReceipt() {
  const said = useShared();
  return said && <Part name="The receipt’s picture" onClose={() => share(null)}><Suspense fallback={null}><ReceiptPicture said={said} onClose={() => share(null)} /></Suspense></Part>;
}

function Unread({ error }: { error: unknown }): ReactNode { throw error; }
function LeaveAnyway() { useEffect(() => { core.leave(true).catch(() => {}); }, []); return null; }

const RECENT = "tazuna.projects";
/** How many folders the list holds: the newest pushed the 13th out, and its conversations with it (review 32). */
const FOLDERS = 100;
const recent = (): string[] => { try { return JSON.parse(localStorage.getItem(RECENT) ?? "[]"); } catch { return []; } };
// the model and effort new conversations of a kind start on ("chat", "project"): the last ones the user picked by hand. A new
// chat started on Opus 5.5 right after the user had picked another model, and failed while Claude was signed out (design
// review 12). Until 2026-12-22 a Claude pick was not kept (Claude's were the router's choice per task): with Opus 5.6 at xhigh
// picked, each new conversation was back on Opus 5.5 at medium. Nothing picked: the router's choice still.
// With Claude signed out, a kind with no pick of its own takes the other kind's: the first project after a chat on another
// model started on Sonnet and failed (review 12's own check).
let claudeSignedOut = false;  // the last setup reading said claude is signed out or not installed (set in App)
/** Claude can't run, as far as is known: before this window's first reading, what the last window's said (nothing yet: maybe). */
const CLAUDE_OUT = "tazuna.claude-out";
let claudeRead = false;
const claudeMayBeOut = () => (claudeRead ? claudeSignedOut : localStorage.getItem(CLAUDE_OUT) !== "0");
/** Set once a message went on a model picked because Claude could not run: the "…, so this starts on X" line is said then. */
const STARTED_SEEN = "tazuna.started-on.seen";
/** The start page's recent conversations as they were last there, for its first moment: one list for each folder it stood in. */
const RECENTS = "tazuna.start-recent";
const allRecents = (): Record<string, StartItem[]> => { try { return JSON.parse(localStorage.getItem(RECENTS) ?? "") ?? {}; } catch { return {}; } };
const lastRecents = (folder: string | null) => { const all = allRecents()[folder ?? ""]; return Array.isArray(all) ? all : []; };
const keepRecents = (folder: string | null, now: StartItem[]) => {
  const all = allRecents(), key = folder ?? "";
  if (JSON.stringify(all[key] ?? []) === JSON.stringify(now)) return;
  const { [key]: _, ...rest } = all;
  try { localStorage.setItem(RECENTS, JSON.stringify(Object.fromEntries([[key, now], ...Object.entries(rest).slice(0, 7)]))); } catch { /* the page reads them again */ }
};
/** One removed from the list is out of them at once: it stood there for a moment at the next start. */
const dropRecent = (id: string) => { for (const [dir, rows] of Object.entries(allRecents())) if (Array.isArray(rows) && rows.some((r) => r.id === id)) keepRecents(dir || null, rows.filter((r) => r.id !== id)); };

/** (On another computer they start on what they start on there.) */
const startModel = (folder: string | null) => farOf(folder) ? null : startPick(savedPick(folder ? "project" : "chat"), savedPick(folder ? "chat" : "project"), claudeSignedOut);

/** The work panel's checks, newest first; a check of a turn whose change was undone says so (review 16: "Passed" stood
 * for a change no longer there). */
function checksOf(view: View | null): Work["checks"] {
  const blocks = view?.blocks ?? [];
  const turnOf = (at: number) => { let p = -1; blocks.forEach((b, i) => { if (b.kind === "prompt" && i < at) p = i; }); return p; };
  const undone = new Set((view?.changes ?? []).filter((c) => c.undone).map((c) => turnOf(c.at_block)));
  return blocks.flatMap((b, i) => (b.kind === "verify" ? [{ cmd: b.cmd, ok: b.ok ?? undefined, secs: b.secs, undone: undone.has(turnOf(i)),
    none: b.stopped ? "Stopped" : b.cannot_run ? "Could not run" : b.timed_out ? "Timed out" : b.no_tests ? "No tests found" : undefined }] : [])).reverse();
}

/** An open conversation: its own core, folder (null: a chat) and latest view. */
export type Thread = { tid: string; folder: string | null; view: View | null; error: string | null; used: number;
  /** the saved conversation it continues */
  resume?: string;
  /** on its way from the disk: `view` is how it looked when you left it (`leftAs`), or none yet */
  coming?: boolean;
  /** a new one's saved model and effort, until its core took them in: shown for its own start's meanwhile */
  starts?: StartPick | null;
  /** something goes to it by itself as it starts (a lane's task, a fork's messages): no start page meanwhile */
  busyStart?: boolean;
  /** a side chat: the thread it sits beside (not listed, closed with it) */
  side?: string;
  /** creator mode: this conversation builds ("new") or changes ("edit") a panel in its folder */
  creator?: "new" | "edit" };
/** A message waiting in the window: `agent`, past the router; `draft`, as the box had it. */
type Held = { text: string; agent: boolean; draft?: SendDraft };
/** The core of a conversation ended by itself (a crash, killed from outside). */
const STOPPED = "tazuna stopped in this conversation. Everything up to here is kept.", REOPENING = "Opening it again…";
const busyView = (v: View | null) => !!v && !atRest(v);
/** How its last reply ended ("checks": it did, and tazuna's checks of it fail); null: you stopped it. */
function endOf(v: View): "new" | "failed" | "checks" | null {
  let at = v.blocks.length - 1;
  while (at >= 0 && v.blocks[at].kind !== "done" && v.blocks[at].kind !== "prompt") at--;
  const b = v.blocks[at];
  if (b?.kind === "done") return b.stopped ? null : !b.ok ? "failed" : checksFail(v) ? "checks" : "new";
  return v.blocks.slice(at + 1).some((x) => x.kind === "notice" && x.error) ? "failed" : "new";
}
/** Whether closing its core would end work: a reply, or subagents and commands a finished turn left running in the
 * background (they died with it when a conversation was closed as idle). */
const keepsWorking = (v: View | null) => busyView(v) || !!v?.tasks?.some((t) => t.running) || !!v?.subagents?.some((s) => s.status === "running");
// idle open conversations kept running (each holds a claude process): more close, oldest first; they stay resumable
const KEEP_OPEN = 4;
/** How many conversations' last pages are kept after they closed (`leftAs`). */
const KEEP_PAGES = 6;

/** The open conversations (each its own core, so one can keep working while another is on screen) and the one on
 * screen. Outside the Tauri window there is no core (the demo data shows instead). */
function useCore(onDraftRejected: (draft: SendDraft) => void) {
  // Side drafts belong to the fork, not to the floating/docked instance of the editor.
  const [threads, setThreads] = useState<Record<string, Thread & { draft?: { text: string } }>>({});
  const [active, setActiveTid] = useState("");
  const [projects, setProjects] = useState<string[]>(recent);
  const [models, setModels] = useState<Models | null>(null);
  const [diff, setDiff] = useState<Diff | null>(null);
  // saved conversations per folder (the home folder's are the chats), as the terminal's /resume lists them
  const [sessions, setSessions] = useState<Record<string, SessionRow[]>>({});
  // the pinned ones, of any folder, in the order they were pinned
  const [pinned, setPinned] = useState<NonNullable<Sessions["pinned"]>>([]);
  // the ones taken off the lists, per folder: the sidebar's Removed group, to put one back (review 18), how many there are,
  // and whether all of them are shown
  const [removed, setRemoved] = useState<Record<string, SessionRow[]>>({}), [removedN, setRemovedN] = useState(0), [allRemoved, setAllRemoved] = useState(false);
  // each folder's projects (the home folder's are the Chats' ones), as the core lists them with its conversations
  const [groups, setGroups] = useState<Record<string, string[]>>({});
  // each place's number of conversations by project ("" for none), and the places whose whole history was asked for ("Show more")
  const [totals, setTotals] = useState<Record<string, Record<string, number>>>({});
  const [full, setFull] = useState<string[]>([]);
  // saved conversations with words of yours that never went, from the window before this one, until each is opened
  const [waiting, setWaiting] = useState<string[]>([]), [, sayTimes] = useState(0);
  const [home, setHome] = useState<string | null>(null);
  // the user's other computers (lib/computers.ts), and whose conversations the sidebar lists (null: this one's). It goes with
  // the conversation on screen; looking at another's list opens nothing
  const [pcs, setPcs] = useState<Computers | null>(null), [pcAt, setPcAt] = useState<string | null>(null);
  useEffect(() => { if (!inTauri) return; const off = core.onComputers((c) => setPcs((old) => (JSON.stringify(old) === JSON.stringify(c) ? old : c))); return () => { void off.then((f) => f()); }; }, []);
  const live = useRef<Record<string, Thread>>({});
  // an update waits for every running reply (lib/update.ts)
  setReplying(() => Object.values(live.current).some((t) => busyView(t.view)) || gitAtWork());
  live.current = threads;
  // each conversation's earlier sessions, newest first: a change of model and a Retry go on in a new session (core C5), and
  // the saved lists know it by an earlier id until a turn has run in the new one. It stays one conversation: one row, the
  // one selected, the one a click on that row shows (not a second copy)
  const earlier = useRef<Record<string, string[]>>({});
  const idsOf = (t: Thread) => sessionIds(t.view, earlier.current[t.tid]);
  // a conversation not started yet has one draft wherever it is to go: changing Chat to a folder and back keeps the words
  // in the box (one per place swapped them, the user 2026-11-28); a started one keeps its own under its id
  // (one with a message sent and no id yet has a key of its own: words typed while its first reply starts are not the next
  // new conversation's)
  const began = useRef(new Set<string>());
  const draftKeyOf = (t: Thread) => idsOf(t)[0] ?? t.resume ?? (began.current.has(t.tid) || asked(t.view, refusedIn(t.tid, t.view)).length ? startedKey(t.tid) : NEW);
  // the window's queue: when its last message went (and how many of yours the view had then), and the wait set for the next
  const sent = useRef<Record<string, { prompts: number; at: number }>>({});
  // each running reply's clock (`clockOf`), from every view of its conversation
  const clocks = useRef<Record<string, Clock>>({});
  const waits = useRef<Record<string, number>>({});
  const activeRef = useRef("");
  activeRef.current = active;
  const restoreDraft = (tid: string, draft: SendDraft) => {
    const t = live.current[tid];
    if (!t) return;
    // kept under its key on screen too: the box that shows it may be a new one (the start page's, when the refused message
    // leaves the conversation in the same render), and a new box takes what is kept, not a draft that came before it
    const key = draftKeyOf(t);
    // not twice: the box may have kept the words under its key already, when the refusal came before it cleared them
    // (a refused send showed "write me a haiku\n\nwrite me a haiku", design review 13); with the earlier conversation it
    // continues from (a refused send's chip, Continue in a new conversation's)
    addDraft(key, draft);
    // (the box takes all that is kept, not this one message: two that come back at once were one)
    if (tid === activeRef.current) onDraftRejected(keptDraft(key));
  };
  // messages sent that their conversation does not hold yet (`landed`), kept in the page's storage meanwhile: with the app
  // closed or its core gone in that moment, a first message was in no box and no list (P0 review)
  const flights = useRef<Record<string, Flight[]>>({});
  const inFlight = (tid: string) => !!flights.current[tid]?.length;
  const fly = (tid: string, list: Flight[]) => { if (list.length) flights.current[tid] = list; else delete flights.current[tid]; saveFlights(tid, list); };
  const settle = (tid: string, v = live.current[tid]?.view ?? null) => {
    const all = flights.current[tid];
    if (v && !atRest(v)) for (const f of all ?? []) f.ran = true;
    const left = all?.filter((f) => !landed(v, f, Date.now()));
    if (left && left.length < all.length) fly(tid, left);
  };
  /** One that did not go (refused, or its core gone): those sent after it have one fewer of yours before them. */
  const unfly = (tid: string, f?: Flight) => {
    const all = flights.current[tid] ?? [], i = f ? all.indexOf(f) : -1, v = live.current[tid]?.view;
    if (!f || i < 0) return;
    if (!f.text.startsWith("/") && !(v && there(v, f))) for (const x of all.slice(i + 1)) if (x.prompts) x.prompts--;
    fly(tid, all.filter((x) => x !== f));
  };
  // the messages that wait for their new conversation's model, by conversation (`deliver`)
  const firstPicks = useRef<Record<string, (bills?: string) => void>>({});
  // the conversations whose model is settled: picked and set, or nothing to pick
  const picksDone = useRef(new Set<string>());
  /** Every message of yours to a conversation goes through here. `prompts`: see `Flight`. */
  const deliver = async (tid: string, text: string, o: { agent?: boolean; draft?: SendDraft; prompts?: number | null; seen?: boolean } = {}) => {
    const t = live.current[tid], ahead = flights.current[tid] ?? [];
    const f: Flight = { key: t ? draftKeyOf(t) : NEW, text, draft: o.draft, at: Date.now(), prompts: o.prompts === undefined ? askedBefore(t?.view, ahead) : o.prompts, from: promptsIn(t?.view), seen: o.seen };
    fly(tid, [...ahead, f]);
    began.current.add(tid);
    setTick((n) => n + 1);
    // a command that adds no message of yours: seen to be done once idle, with no view to say so
    setTimeout(() => settle(tid), 2100);
    try {
      // where Claude can't run and no model was ever picked, the window picks a new conversation's once it has the list (the
      // effect with `autoPicked`): a message sent before that waits for it. The core refused it, having no model yet, and
      // it was back in the box without a word (review 56)
      // (a chat on another computer has its model from there)
      if (t && !t.resume && !farOf(t.folder) && claudeMayBeOut() && !startModel(t.folder)?.url && !picksDone.current.has(tid) && !t.view?.blocks.some((b) => b.kind === "prompt") && !text.startsWith("/"))
        await new Promise<void>((ok, no) => { firstPicks.current[tid] = (bills) => (bills ? no(`${bills} bills your key: seen first`) : ok()); setTimeout(ok, 10000); }).finally(() => { delete firstPicks.current[tid]; });
      await (o.draft ? core.sendDraft(tid, text, o.draft, o.agent) : core.sendIn(tid, text, o.agent ?? false));
    } catch (e) { unfly(tid, f); throw e; }
  };
  // a send the core refused (send_rejected: claude not found, an untrusted folder), its words put back in the box: its
  // error notice says so (`rejected`); a core before that field sends send_rejected before the view that brings the
  // notice, so the last error notice that view brings is taken for it. Kept by place and words, so blocks cut by a Retry
  // do not take another notice for it; the box shows it, the conversation does not (design review 13)
  const refusals = useRef<Record<string, { at: number; text: string; back: string }[]>>({});
  // (armed by send_rejected for the next view alone, within a second: a refusal with no notice, a model being restored or
  // /create, does not take a later error for its own)
  const rejected = useRef<Record<string, { from: number; back: string; at: number }>>({});
  const flagged = useRef(false);
  const refusedIn = (tid: string, v: View | null) => {
    const m = new Map<number, string>();
    v?.blocks.forEach((b, k) => { if (b.kind === "notice" && b.rejected) m.set(k, ""); });
    for (const r of refusals.current[tid] ?? []) { const b = v?.blocks[r.at]; if (b?.kind === "notice" && b.text === r.text) m.set(r.at, r.back); }
    return m;
  };
  const noteRefusal = (tid: string, v: View) => {
    if (v.blocks.some((b) => b.kind === "notice" && b.rejected !== undefined)) flagged.current = true;
    const r = rejected.current[tid];
    if (!r) return;
    delete rejected.current[tid];
    if (Date.now() - r.at > 1000) return;
    let at = v.blocks.length - 1;
    const is = (b: View["blocks"][number]) => b.kind === "notice" && (flagged.current ? !!b.rejected : b.error);
    while (at >= r.from && !is(v.blocks[at])) at--;
    if (at >= r.from) (refusals.current[tid] ??= []).push({ at, text: (v.blocks[at] as { text: string }).text, back: r.back });
  };
  // (in `live` at once, not from the next draw on: what comes in the same moment goes by it. A new core's own empty start,
  // come before that draw, passed for the earlier conversation it is to read: a new one, and with Claude out the start page's
  // pick below moved it to another model)
  const patch = (tid: string, p: Partial<Thread>) => {
    const t = live.current[tid];
    if (t) live.current = { ...live.current, [tid]: { ...t, ...p } };
    setThreads((t) => (t[tid] ? { ...t, [tid]: { ...t[tid], ...p } } : t));
  };
  // each thread's model list as its core last sent it: showing a thread puts its own back (review 20: switching to an open
  // conversation, or clicking its own row, left the list empty, and with it the free chip, the provider's meter and the
  // side chat's route), and asks its core again when there is none yet
  const modelsBy = useRef<Record<string, Models>>({});
  const show = (tid: string) => {
    core.use(tid); setActiveTid(tid); setModels(modelsBy.current[tid] ?? null); patch(tid, { used: Date.now() });
    if (live.current[tid]) setPcAt(farOf(live.current[tid].folder));
    setNews((m) => { if (!m[tid]) return m; const { [tid]: _, ...rest } = m; return rest; });
    if (!modelsBy.current[tid] && live.current[tid]?.view) core.opIn(tid, { op: "models" }).catch(() => {});
  };
  // a conversation out of sight that finishes, fails or asks for an answer says so with a system notification; one that ended
  // while another was on screen keeps a word on its row too, until it is opened (three finished at once told nothing apart)
  const [news, setNews] = useState<Record<string, "new" | "failed" | "checks">>({});
  const was = useRef<Record<string, string>>({});
  const namesRef = useRef<Map<string, string>>(new Map());
  const called = (tid: string, v: View) => {
    // by every session the conversation has been (a change of model or a Retry goes on in a new one), as nameOf has it
    const named = [...sessionIds(v, earlier.current[tid]), live.current[tid]?.resume].map((id) => (id ? namesRef.current.get(id) : undefined)).find(Boolean);
    return named || shortTitle(withTitles(asked(v, refusedIn(tid, v))[0], KNOWN.chats)) || "A conversation";
  };
  // the plan's window its conversations were told to wait for: said once for all of them, when you are elsewhere
  const pausedTold = useRef(0);
  const tell = (tid: string, v: View) => {
    if (v.paused && v.paused.until !== pausedTold.current) {
      pausedTold.current = v.paused.until;
      if (!document.hasFocus()) core.notify("Claude is paused", `99% of your ${v.paused.window} is used. Your chats go on by themselves ${goesOnAt(v.paused.until * 1000)}.`).catch(() => {});
    }
    if (live.current[tid]?.side) return;
    const now = v.asking ? "asking" : busyView(v) ? "working" : "idle", before = was.current[tid];
    was.current[tid] = now;
    if (now === before || (tid === activeRef.current && document.hasFocus())) return;
    const title = called(tid, v);
    if (now === "asking") core.notify("tazuna asks", `${title}: ${v.asking!.tool.replace(/^mcp__(lean|tazuna_history)__/, "")} ${v.asking!.what}`).catch(() => {});
    else if (now === "idle" && before === "working") {
      const how = endOf(v);
      // nothing to say of one you stopped, nor of one whose next message of yours goes now
      if (!how || (how === "new" && heldRef.current[tid]?.length)) return;
      if (tid !== activeRef.current) setNews((m) => ({ ...m, [tid]: how }));
      const why = how === "failed" ? [...v.blocks].reverse().find((b) => b.kind === "notice" && b.error) : undefined;
      core.notify(how === "failed" ? "tazuna could not finish" : how === "checks" ? "tazuna is done, but the checks fail" : "tazuna is done", why?.kind === "notice" ? `${title}: ${readableError(why.text).split("\n")[0]}` : title).catch(() => {});
    }
  };
  // where each queue is saved now, while it holds anything; dropped once it empties in this window (not on a first view)
  const queuedAt = useRef<Record<string, string>>({});
  // messages sent while a reply runs wait here, in the window, and go on one at a time, each when the reply before it has
  // ended: Stop puts all that wait back in the box. Sent to the core at once, they went to the agent the moment the reply
  // was stopped (design review 12). Every message of yours waits the same way, from the box or not (review comments, the
  // work panel's and the pull request's asks: `agent`, past the router).
  const [held, setHeld] = useState<Record<string, Held[]>>({});
  const heldRef = useRef(held);
  heldRef.current = held;
  const hold = (tid: string, text: string, agent = false, draft?: SendDraft) => setHeld((m) => ({ ...m, [tid]: [...(m[tid] ?? []), { text, agent, draft }] }));
  /** Send now: this held message first in its queue, and the reply stopped; the queue sends it as the stop ends the reply
   * (the drain below), the rest after it. Messages it was behind stay queued. */
  const sendHeldNow = (tid: string, text: string) => {
    setHeld((m) => { const q = m[tid] ?? [], i = q.findIndex((w) => w.text === text); return i < 0 ? m : { ...m, [tid]: [q[i], ...q.slice(0, i), ...q.slice(i + 1)] }; });
    released.current.add(tid);
    const t = live.current[tid];
    if (t?.error) reopen(tid); else if (busyView(t?.view ?? null)) core.interruptIn(tid).catch(() => {});
  };
  // your Send now goes also where the queue is on hold (after a failed reply, or with its core gone)
  const released = useRef(new Set<string>());
  /** What you just sent goes as soon as its conversation can take it, behind what waited already: its core gone, that is
   * started again; its messages still on their way, once they are here. Two sent so went out in reverse, and one sent while
   * a conversation opened whose last reply had failed waited for a word it had had (review 55). */
  const goOn = (tid: string) => { released.current.add(tid); if (live.current[tid]?.error) reopen(tid); };
  /** Going on with another model where a provider keeps refusing this one: the reply is stopped where it still runs, then the
   * model changes, then its message is asked again, or "go on" where it had done steps (the model keeps them so). What waits
   * behind the reply stays behind it (the drain below does it, ahead of the queue). */
  const swaps = useRef<Record<string, { c: ModelChoice; steps: boolean }>>({});
  const swapIn = (tid: string, c: ModelChoice, steps: boolean) => {
    swaps.current[tid] = { c, steps };
    if (busyView(live.current[tid]?.view ?? null)) core.interruptIn(tid).catch(() => {});
    setTick((n) => n + 1);
  };
  /** "Use X" taken back, by a Stop pressed after it: the model changed and the message was asked again all the same. True where
   * the change was still to come. */
  const noSwap = (tid: string) => { const had = !!swaps.current[tid]; delete swaps.current[tid]; return had; };
  /** A thread's held messages, taken out (Stop: back into its box). */
  const unhold = (tid: string) => { const q = heldRef.current[tid] ?? []; setHeld(({ [tid]: _, ...m }) => m); return q.map((w) => w.text); };
  /** Remove one specific held message from the queue without stopping the running reply (review 24, S2). */
  const removeHeld = (tid: string, text: string) => setHeld((m) => {
    const q = m[tid] ?? [], i = q.findIndex((w) => w.text === text);
    return i < 0 ? m : { ...m, [tid]: [...q.slice(0, i), ...q.slice(i + 1)] };
  });
  /** The queue as it stands (the core's and the window's), kept under the conversation's id while it holds anything: after
   * a restart it comes back in the box. From each view and whenever the window's queue changes (a long quiet command sends
   * no view, and a message queued then the app quit was lost); one sent to a conversation still opening, which has none
   * either, under the id it is opened by. */
  const keepQueue = (tid: string, v: View | null) => {
    const key = sessionIds(v, earlier.current[tid])[0] ?? live.current[tid]?.resume ?? startedKey(tid), had = queuedAt.current[tid];
    const q = [...(v && busyView(v) ? queued(v) : []), ...(heldRef.current[tid] ?? []).map((w) => w.text)];
    if (q.length) { keep(QUEUE + key, JSON.stringify(q)); queuedAt.current[tid] = key; } else delete queuedAt.current[tid];
    // (its id came, or its next session's: not left under the old one, to come back a second time)
    if (had && had !== queuedAt.current[tid]) localStorage.removeItem(QUEUE + had);
  };
  useEffect(() => { for (const t of Object.values(live.current)) keepQueue(t.tid, t.view); }, [held]);
  /** Messages of yours still to go there, or a commit or a push of the review's under way: it is not idle. */
  const unsentIn = (tid: string) => inFlight(tid) || !!heldRef.current[tid]?.length || !!deskOf(tid).run;
  /** Too many idle conversations open: the oldest idle ones close (not the one on screen, nothing working or asking). */
  const trim = (keep: string) => {
    const idle = Object.values(live.current).filter((t) => t.tid !== keep && !t.side && !keepsWorking(t.view) && !t.view?.asking && !unsentIn(t.tid)).sort((a, b) => b.used - a.used);
    for (const t of idle.slice(KEEP_OPEN - 1)) close(t.tid);
  };
  // how the last few looked when they were left. An idle one's core goes as you leave it, and a new one reads it again on
  // the way back: until it has, its page stands as it was, on its model (it showed "New chat" on the default one meanwhile)
  const leftAs = useRef<{ ids: string[]; view: View; models?: Models }[]>([]);
  // those whose core has read them: its next view is the conversation
  const read = useRef(new Set<string>());
  const close = (tid: string) => {
    const side = Object.values(live.current).find((t) => t.side === tid);
    if (side) close(side.tid);
    const gone = live.current[tid], ids = gone && !gone.side && !gone.error && !gone.coming && gone.view && !busyView(gone.view) ? idsOf(gone) : [];
    if (ids.length) leftAs.current = [{ ids, view: gone.view!, models: modelsBy.current[tid] }, ...leftAs.current.filter((x) => !x.ids.some((i) => ids.includes(i)))].slice(0, KEEP_PAGES);
    read.current.delete(tid);
    // a commit or a push at work in it goes on to its end, and its core with it: the core ends them as it goes. Its reply
    // does not wait for that
    if (busyView(gone?.view ?? null)) core.interruptIn(tid).catch(() => {});
    afterGit(tid, () => { core.stop(tid).catch(() => {}); });
    // one that never got an id: its box's words go on in the next new conversation's, as they do from place to place
    const own = startedKey(tid);
    if (hasDraft(own) && !hasDraft(NEW)) moveDraft(own, NEW);
    if (queuedAt.current[tid] === own) localStorage.removeItem(QUEUE + own);
    fly(tid, []); began.current.delete(tid); released.current.delete(tid); delete queuedAt.current[tid];
    // gone for what follows in the same tick too (a new one opened in its place must not find it)
    const { [tid]: _gone, ...left } = live.current;
    live.current = left;
    setThreads((t) => { const { [tid]: _, ...rest } = t; return rest; });
    // what was kept for it goes with it (its queue stays saved under its id, for when it is opened again)
    setHeld(({ [tid]: _, ...m }) => m);
    delete earlier.current[tid]; delete modelsBy.current[tid]; delete sent.current[tid]; delete clocks.current[tid]; delete refusals.current[tid]; delete rejected.current[tid]; clearTimeout(waits.current[tid]); delete waits.current[tid];
  };
  /** A side chat beside thread `of`: its own core in the same folder, the conversation forked on the same model and
   * provider (its cache is the conversation's; the own loop's saved history is that provider's), in plan mode. */
  const openSide = (of: string) => {
    const route = (of === activeRef.current ? models : null)?.choices.find((c) => c.current) ?? modelsBy.current[of]?.choices.find((c) => c.current);
    const p = live.current[of], id = p?.view?.session_id;
    if (!p || !id || Object.values(live.current).some((t) => t.side === of)) return;
    const tid = crypto.randomUUID?.() ?? `${Date.now().toString(36)}-${Math.random().toString(36).slice(2)}`;
    setThreads((t) => ({ ...t, [tid]: { tid, folder: p.folder, view: null, error: null, used: Date.now(), side: of, draft: { text: "" } } }));
    core.start(tid, p.folder ?? undefined, p.folder ? undefined : "chat")
      // the core puts the fork in plan mode itself; the side box opens only once its view says plan
      .then(() => core.opIn(tid, { op: "fork", id, model: p.view!.model, effort: p.view!.effort, mode: p.view!.mode, url: route?.url ?? null, key_env: route?.key_env ?? null }))
      .catch((e) => patch(tid, { error: String(e) }));
  };
  /** A folder leaves the list (a removed worktree, or by its menu). */
  const keepFolders = (change: (p: string[]) => string[]) => setProjects((p) => { const next = change(p); localStorage.setItem(RECENT, JSON.stringify(next)); return next; });
  const forget = (path: string) => keepFolders((p) => p.filter((x) => x !== path));
  /** One taken off the list by hand, put back where it was among the recent ones. */
  const unforget = (path: string, i: number) => keepFolders((p) => (p.includes(path) ? p : [...p.slice(0, i), path, ...p.slice(i)]));
  /** Closes thread `of`'s side chat; its fork leaves the saved lists (it was hidden when it got its id). */
  const closeSide = (of: string) => { const s = Object.values(live.current).find((t) => t.side === of); if (s) close(s.tid); };
  // a side chat's fork stays out of the saved lists: hidden as soon as it has its own id
  const hiddenForks = useRef(new Set<string>());
  const hideFork = (tid: string, v: View) => {
    const t = live.current[tid], parent = t?.side ? live.current[t.side] : undefined;
    const id = v.session_id;
    if (!parent || !id || id === parent.view?.session_id || hiddenForks.current.has(id)) return;
    hiddenForks.current.add(id);
    core.opIn(parent.tid, { op: "hide", id }).catch(() => {});
  };
  /** A new conversation in a folder (null: a chat), or `resume` an earlier one: on screen at once, in a thread of its
   * own; an earlier conversation already open is shown, not opened twice. */
  const open = (path: string | null, resume?: string, opts: { creator?: "new" | "edit"; keepActive?: boolean; then?: (tid: string) => void; busyStart?: boolean } = {}) => {
    if (path && !opts.creator && !farOf(path)) keepFolders((p) => [path, ...p.filter((x) => x !== path)].slice(0, FOLDERS));
    // (one that could not start, or is still on its way, by the id it was to open: a second copy opened beside it, and what
    // had been sent to the first was out of sight for good)
    const already = !opts.creator && !opts.keepActive && Object.values(live.current).find((t) => resume ? idsOf(t).includes(resume) || t.resume === resume
      : t.folder === path && !t.creator && !t.resume && !asked(t.view, refusedIn(t.tid, t.view)).length && !t.error && !unsentIn(t.tid));
    // an open one is reused; what was to follow its start (`then`) follows now
    if (already) { bring(already.tid); opts.then?.(already.tid); return; }
    // messages it had queued when the window last closed were never sent: they go back in its box
    if (resume) { takeQueue(resume); setWaiting((w) => w.filter((id) => id !== resume)); }
    // randomUUID needs a secure page, which some WebKit builds do not count the app's own pages as
    const tid = crypto.randomUUID?.() ?? `${Date.now().toString(36)}-${Math.random().toString(36).slice(2)}`;
    const page = resume ? leftAs.current.find((x) => x.ids.includes(resume)) : undefined;
    if (page?.models) modelsBy.current[tid] = page.models;
    const starts = resume ? null : startModel(path);
    const one: Thread = { tid, folder: path, view: page?.view ?? null, error: null, used: Date.now(), creator: opts.creator, resume, coming: !!resume, starts, busyStart: opts.busyStart };
    live.current = { ...live.current, [tid]: one };
    setThreads((t) => ({ ...t, [tid]: one }));
    // the one on screen goes when it is idle (unless `keepActive` protects a sibling lane/fork booting in parallel; review 25, D5)
    const was = live.current[activeRef.current];
    if (!opts.keepActive && was && !was.creator && !was.side && !was.error && !unsaved(was.view, refusedIn(was.tid, was.view)) && !unsentIn(was.tid) && (!was.view || (!keepsWorking(was.view) && !was.view.asking))) close(was.tid);
    show(tid); setPcAt(farOf(path));
    core.start(tid, path ?? undefined, path ? undefined : "chat", starts)
      .then((dir) => { if (!path) setHome(dir); if (resume) return core.resumeIn(tid, resume, page?.view.mode).then(() => opts.then?.(tid)); opts.then?.(tid); })
      .catch((e) => patch(tid, { error: String(e), coming: false }));
    trim(tid);
  };
  /** A conversation the terminal's /desktop handed over: opened in its folder and mode (its model comes with it), or a new
   * one there on the model the terminal had. False: none was. */
  const takeHanded = async () => {
    const h = await core.handed().catch(() => null);
    if (!h) return false;
    open(h.home ? null : h.dir, h.id ?? undefined, { then: (tid) => {
      if (!h.id) core.opIn(tid, { op: "model", model: h.model, url: h.url, key_env: h.key_env, effort: h.effort }).catch(() => {});
      core.modeIn(tid, h.mode).catch(() => {});
    } });
    return true;
  };
  const handedRef = useRef(takeHanded);
  handedRef.current = takeHanded;
  /** The conversation `id`, or the one on screen, in the user's terminal, as it is set here. */
  const toTerminal = (path: string | null, id?: string) => {
    const t = id ? Object.values(live.current).find((x) => idsOf(x).includes(id)) : live.current[activeRef.current];
    const c = t && modelsBy.current[t.tid]?.choices.find((x) => x.current), v = t?.view;
    core.openCli(path, id ?? (t && (idsOf(t)[0] ?? t.resume)), { mode: v?.mode, model: c?.model, effort: v?.effort, url: c?.url, key_env: c?.key_env })
      .catch((e) => toast(`Could not open it in a terminal: ${e}`, { kind: "error" }));
  };
  useEffect(() => {
    if (!inTauri) return;
    const offs = [
      core.onExit((tid) => {
        const v = live.current[tid]?.view;
        // nothing goes on in it, and what it had not taken yet is yours again
        const back = (flights.current[tid] ?? []).map((f) => f.draft ?? { text: f.text });
        fly(tid, []); starting.current.delete(tid); read.current.delete(tid); was.current[tid] = "idle";
        // gone in the middle of its work while you were elsewhere
        if (v && !live.current[tid]?.side && (busyView(v) || v.asking) && !(tid === activeRef.current && document.hasFocus())) core.notify("tazuna stopped", called(tid, v)).catch(() => {});
        if (back.length) restoreDraft(tid, { text: joined(back.map((d) => d.text)), files: back.flatMap((d) => d.files ?? []), earlier: back.find((d) => d.earlier)?.earlier });
        patch(tid, v ? { view: coreGone(v), error: STOPPED, coming: false } : { coming: false, error: "tazuna stopped. The app needs tazuna 0.1.128 or later (it carries its own; TAZUNA_BIN overrides)." });
      }),
      core.onUnsent(({ text }, tid) => restoreDraft(tid, { text })),
      // (its words as the box sent them: the text, then the attachments' paths, as its prompt block has them)
      core.onSendRejected(({ text, files }, tid) => {
        const words = composed({ text: text ?? "", files }), all = flights.current[tid] ?? [], f = all.find((x) => (x.draft ? composed(x.draft) : x.text) === words) ?? all[0];
        rejected.current[tid] = { from: live.current[tid]?.view?.blocks.length ?? 0, back: words, at: Date.now() };
        unfly(tid, f);
        restoreDraft(tid, { text, files });
      }),
      core.onResumed((tid) => read.current.add(tid)),
      core.onView((v, tid) => {
        // a new core's own empty start is not the conversation it is to read (one before `resumed`: known by its id or words)
        const at = live.current[tid];
        if (at?.coming && !read.current.has(tid) && v.session_id !== at.resume && !v.blocks.some(went)) return;
        read.current.delete(tid);
        noteRefusal(tid, v);
        const c = clockOf(clocks.current[tid], v, Date.now());
        if (c) clocks.current[tid] = c; else delete clocks.current[tid];
        const t = live.current[tid], was = t?.view?.session_id, key = t && draftKeyOf(t);
        // (a switch's view has no session until its first turn: the id before it is kept too)
        if (was && was !== v.session_id) earlier.current[tid] = [was, ...(earlier.current[tid] ?? []).filter((x) => x !== was)];
        // its id came, or its next session's: a draft left in it goes along, also with another conversation on screen
        const now = t && draftKeyOf({ ...t, view: v });
        if (key && now && key !== now && key !== NEW) moveDraft(key, now);
        starting.current.delete(tid); settle(tid, v); tell(tid, v); keepQueue(tid, v); hideFork(tid, v);
        // (an older core does not say when it took the pick in: once it runs, or something was sent)
        const from = at?.starts, taken = !from || v.restored || v.blocks.some(went) || (from.model != null && from.model === v.model);
        patch(tid, { view: v, error: null, coming: false, ...(taken ? { starts: null } : {}) });
      }),
      // the quick-chat shortcut brought the window up: a new chat, its box focused
      listen("quick-chat", () => { open(null); requestAnimationFrame(() => document.querySelector<HTMLTextAreaElement>("footer textarea")?.focus()); }),
      core.onModels((m, tid) => { modelsBy.current[tid] = m; if (tid === activeRef.current) setModels(m); }),
      core.onModelLists(({ catalogs }, tid) => { const m = modelsBy.current[tid]; if (!m) return; modelsBy.current[tid] = { ...m, catalogs }; if (tid === activeRef.current) setModels(modelsBy.current[tid]); }),
      core.onDiff(setDiff),
      core.onSessions((s) => {
        (s.removed ? setRemoved : setSessions)((old) => ({ ...old, ...Object.fromEntries(s.dirs.map((d) => [d.dir, d.list])) }));
        if (!s.removed) setGroups((old) => ({ ...old, ...Object.fromEntries(s.dirs.map((d) => [d.dir, d.projects ?? []])) }));
        if (!s.removed) setTotals((old) => ({ ...old, ...Object.fromEntries(s.dirs.map((d) => [d.dir, d.counts ?? {}])) }));
        else setRemovedN(s.dirs.reduce((n, d) => n + Object.values(d.counts ?? {}).reduce((a, b) => a + b, 0), 0));
        if (s.pinned) setPinned(s.pinned);
        // the same folder by two paths (a link to it, another spelling) had two rows and each conversation twice: the real one
        // stays, else the first
        const twice = s.dirs.filter((d, i) => d.folder && d.dir !== d.folder && s.dirs.some((o, j) => o.folder === d.folder && j !== i && (o.dir === o.folder || j < i))).map((d) => d.dir);
        if (twice.length) keepFolders((p) => p.filter((x) => !twice.includes(x)));
      }),
    ];
    Promise.all(offs).then(async () => { setWaiting(recover()); if (!await handedRef.current()) open(null); }).catch(() => {});
    core.hotkey(localStorage.getItem(HOTKEY) ?? defaultHotkey).catch((e) => console.error(`quick-chat shortcut: ${e}`));
    // (the times on screen are written again where the system writes them another way than the web view thought)
    core.clock24().then((long) => { if (clockIs(long)) sayTimes((n) => n + 1); }).catch(() => {});
    return () => offs.forEach((p) => p.then((off) => off()));
  }, []);
  const pick = () => core.pickFolder().then((p) => p && open(p)).catch(() => {});
  // Cmd-N a new chat, Cmd-O a folder (ignored inside .xterm on Windows/Linux and CapsLock-safe; review 25, X2 + X3)
  useEffect(() => {
    if (!inTauri) return;
    const key = (e: KeyboardEvent) => {
      if (menuKeys || !(e.metaKey || e.ctrlKey) || e.shiftKey || (e.target as Element | null)?.closest?.(".xterm")) return;
      const k = e.key.toLowerCase();
      if (k === "n") { e.preventDefault(); newHere.current(); }
      if (k === "o") { e.preventDefault(); pick(); }
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, []);
  // whose list is shown: New chat (and ⌘N) starts there
  const pc = pcs?.list.find((c) => !c.here && c.id === pcAt) ?? null;
  const newHere = useRef(() => {});
  newHere.current = () => { if (!pc) open(null); else if (opens(pc) && !away(pc) && pc.may === "write") open(pc.home); else toast(`${shortName(pc.name)} ${away(pc) && opens(pc) ? "is offline" : "does not take new chats from here"}: ${THIS} is one click away in the sidebar`, { key: "far" }); };
  const cur = threads[active];
  const view = cur?.view ?? null, folder = cur?.folder ?? null, error = cur?.error ?? null;
  // (new conversations another computer starts here begin on what they begin on in this window)
  const together = (pcs?.list.length ?? 0) > 1;
  useEffect(() => { if (together) core.phoneStart(); }, [together]);
  // the catalog for the picker and the model's name: again after each switch, so the current row is right
  // (of the core that has it: one still on its way has its page, and nothing to answer with yet)
  const up = !!view && !cur?.coming;
  const model = up ? `${active}|${view.model}|${view.effort}|${!!view.model_restore}` : "";
  // the lists again whenever a conversation's reply ends (the run log has it then, after tazuna's checks) and on another
  // folder. Until design review 12 by the view's `turns`, its model calls: the last refresh came during the reply's last
  // call, before the run log had the turn, and a new conversation left the sidebar when its first reply ended
  const turns = endedKey(Object.values(threads));
  const farDirs = (pcs?.list ?? []).filter(opens).flatMap((c) => [c.home, ...c.folders]);
  const refreshSessions = () => {
    const dirs = [home, ...projects, ...farDirs].filter((d): d is string => !!d);
    if (inTauri && dirs.length) core.sessions(dirs, false, full).catch(() => {});
  };
  // also once the conversation on screen has its view: one opened before its core answered (a project picked right after
  // launch) skipped the fetch, and the sidebar and start page stayed empty until another switch (desktop 0.1.76); and once
  // a core that was gone is back (its last reply ended with nobody to ask)
  useEffect(() => { if (up) refreshSessions(); }, [turns, folder, home, projects.length, active, up, full.length, !error, farDirs.join(), pcs?.rev]);
  // (after the lists: they are read in 20 ms, and waited for this one, half a megabyte, with the sidebar empty: review 55)
  useEffect(() => { if (inTauri && model) core.models().catch(() => {}); }, [model]);
  // the removed ones: once there is a core to ask, for another folder, and after a removal or a put back (not after every
  // reply, as the lists: nothing else changes them)
  const refreshRemoved = () => {
    const dirs = [home, ...projects].filter((d): d is string => !!d);
    if (inTauri && dirs.length) core.sessions(dirs, true, allRemoved ? dirs : []).catch(() => {});
  };
  useEffect(() => { if (up) refreshRemoved(); }, [home, projects.length, up, allRemoved]);
  // renamed, moved or removed meanwhile in the terminal or another window: read again when this one comes back
  const again = useRef(refreshSessions);
  again.current = refreshSessions;
  // (the terminal's /desktop brings it to the front too: the conversation it handed over)
  useEffect(() => { const back = () => { if (inTauri) handedRef.current().catch(() => {}); again.current(); }; window.addEventListener("focus", back); return () => window.removeEventListener("focus", back); }, []);
  const list = Object.values(threads).filter((t) => !t.side).sort((a, b) => b.used - a.used);
  const side = Object.values(threads).find((t) => t.side === active);
  /** A thread's core started again and conversation `id` read in it, or none yet: in the permission mode its page says. */
  const boot = (t: Thread, id: string | undefined, starts: Thread["starts"]) => {
    const mode = t.view?.mode;
    return core.start(t.tid, t.folder ?? undefined, t.folder ? undefined : "chat", starts).then(() => (id ? core.resumeIn(t.tid, id, mode) : mode ? core.modeIn(t.tid, mode) : undefined));
  };
  /** The thread on screen, which could not start, once more: an earlier conversation is read again (its folder is back). One
   * with nothing said yet starts anew (its folder is trusted now). */
  const restart = () => {
    const t = live.current[activeRef.current];
    if (!t) return;
    const starts = t.resume ? null : startModel(t.folder);
    patch(t.tid, { view: null, error: null, starts, coming: !!t.resume });
    boot(t, t.resume, starts).catch((e) => patch(t.tid, { error: String(e), coming: false }));
  };
  /** A conversation whose core is gone, started again where its recording ends (one with no id yet: from the start, its
   * words in the box). */
  const starting = useRef(new Set<string>());
  const reopen = (tid: string) => {
    const t = live.current[tid], id = t && (idsOf(t)[0] ?? t.resume);
    if (!t || starting.current.has(tid)) return;
    starting.current.add(tid);
    delete sent.current[tid]; delete clocks.current[tid];
    // (the messages and `error` stay until it is back: nothing is sent before)
    const starts = id ? null : startModel(t.folder);
    patch(tid, id ? { error: REOPENING, resume: id, coming: true } : { error: null, view: null, starts });
    boot(t, id, starts).catch((e) => { starting.current.delete(tid); patch(tid, { error: String(e), coming: false }); });
  };
  /** An open conversation on screen, its core started again where it is gone. */
  const bring = (tid: string) => { show(tid); const t = live.current[tid]; if (t?.error && t.view) reopen(tid); };
  // where the box's draft is kept: the conversation's id once known (a resumed one's from the start), else its folder's
  // (after a change of model, before its first turn, the session before it: not a new chat's key)
  const draftKey = cur ? draftKeyOf(cur) : undefined;
  // a saved conversation being opened, its messages still on their way (what is sent waits for them)
  const resuming = !!cur?.coming;
  // the first held message goes on once its conversation's reply has ended, the next once that one's reply has: a message
  // sent is taken when the view has one more of yours (a command that adds none: after 2 s idle)
  const [tick, setTick] = useState(0);
  useEffect(() => {
    for (const t of Object.values(threads)) {
      const q = held[t.tid], now = Date.now(), turn = heldTurn(t.view, sent.current[t.tid], now), swap = swaps.current[t.tid];
      if (swap) {
        if (turn < 0 && !t.error) continue;
        delete swaps.current[t.tid];
        if (t.error) continue;
        sent.current[t.tid] = { prompts: promptsIn(t.view), at: now };
        core.setModelIn(t.tid, swap.c).then(() => (swap.steps ? deliver(t.tid, "go on", { agent: true }) : core.retryIn(t.tid))).then(() => core.opIn(t.tid, { op: "models" })).catch(() => {});
        continue;
      }
      // (on hold after a failed reply until your Send now, or until a reply is answered again)
      if (!q?.length || t.error || turn < 0 || t.coming || (failedLast(t.view) && !released.current.has(t.tid))) continue;
      if (turn > 0) { clearTimeout(waits.current[t.tid]); waits.current[t.tid] = window.setTimeout(() => setTick((n) => n + 1), turn); continue; }
      sent.current[t.tid] = { prompts: promptsIn(t.view), at: now };
      released.current.delete(t.tid);
      const [first] = q;
      setHeld((m) => ({ ...m, [t.tid]: (m[t.tid] ?? []).slice(1) }));
      // not taken (the core gone for a moment): back at the head of the queue, tried again after the wait
      deliver(t.tid, first.text, { ...first, seen: true }).catch(() => setHeld((m) => (live.current[t.tid] ? { ...m, [t.tid]: [first, ...(m[t.tid] ?? [])] } : m)));
    }
  }, [threads, held, tick]);
  /** The id the saved lists know a conversation by: its session's, else an earlier one's they still hold. */
  const everyRow = [...Object.values(sessions).flat(), ...pinned];
  const listed = new Set(everyRow.map((r) => r.id));
  // a saved one being opened is the row clicked from the start (`resume`): until its messages came it matched no row, and
  // showed for a second or two as a "New conversation" of its own (the user, 2026-11-24)
  const listedId = (t?: Thread) => (t ? [...idsOf(t), t.resume ?? ""].find((id) => listed.has(id)) ?? t.view?.session_id ?? t.resume ?? undefined : undefined);
  // the row of the one on its way for the first time: its title and model stand from the click on
  const comingRow = resuming && !view ? everyRow.find((r) => r.id === cur?.resume) : undefined;
  // a name the user gave a conversation stands while a reply runs too: the working and asking rows, the header and the
  // notification titled it by its first message, so a renamed one showed its old title until the reply ended (the user,
  // 2026-11-25)
  const names = new Map(everyRow.filter((r) => r.named).map((r) => [r.id, r.first] as const));
  namesRef.current = names;
  const nameOf = (t?: Thread) => (t ? idsOf(t).map((id) => names.get(id)).find(Boolean) ?? (t.resume ? names.get(t.resume) : undefined) : undefined);
  const sinceOf = (tid: string) => { const c = clocks.current[tid]; return c && c.start + c.paused; };
  /** The conversations with work in them, side chats too: what would end with the window (a reply, what it left running in
   * the background, a question that waits for you, your messages on their way or behind it). */
  const going = (): Going[] => Object.values(threads).flatMap((t) => {
    const v = t.view, behind = held[t.tid]?.length ?? 0;
    if (t.error || !(v?.asking || keepsWorking(v) || inFlight(t.tid) || (behind && !failedLast(v)))) return [];
    const p = t.side ? threads[t.side] : t, name = p?.view ? called(p.tid, p.view) : "A conversation";
    return [{ key: t.tid, name: t.side ? `Side chat: ${name}` : name, state: v?.asking ? "asking" as const : v?.paused ? "paused" as const : "working" as const, since: v?.paused ? v.paused.until * 1000 : sinceOf(t.tid), behind }];
  });
  return { pcs, setPcs, farDirs, pc, pcAt, setPcAt, newHere, view, error, folder, projects, open, toTerminal, pick, models, sessions, groups, totals, setFull, pinned, removed, removedN, setAllRemoved, unforget, refreshRemoved, home, diff, setDiff, refreshSessions, threads: list, active, show: bring, close, restart, reopen, goOn, deliver, firstPicks, picksDone, waiting, creator: cur?.creator, draftKey, restoreDraft, side, openSide, closeSide, forget, resuming, held: (held[active] ?? []).map((w) => w.text), flying: (flights.current[active] ?? []).filter((f) => !view || !shown(view, f)), busyStart: !!cur?.busyStart, hold, unhold, removeHeld, sendHeldNow, swapIn, noSwap, listedId, refusedIn, nameOf, sinceOf, going, news, up, comingRow };
}

/** Light or dark: the choice in Settings (lib/chrome.ts keeps it; until desktop 0.1.87 a flip lasted until the window
 * closed), else the system's, followed as it changes. Returns the flip. */
function useTheme() {
  useEffect(() => {
    const media = window.matchMedia("(prefers-color-scheme: dark)");
    media.addEventListener("change", applyLooks);
    // Cmd/Ctrl-Shift-L flips light and dark (preventDefault + ignore inside .xterm on Win/Linux; review 25, X2 + X3)
    const key = (e: KeyboardEvent) => {
      if (!menuKeys && (e.metaKey || e.ctrlKey) && e.shiftKey && e.key.toLowerCase() === "l" && !(e.target as Element | null)?.closest?.(".xterm")) {
        e.preventDefault();
        flip();
      }
      // the text size, as a browser's zoom: ⌘+, ⌘- and ⌘0 (with Ctrl they are the shell's in a terminal)
      if (inTauri && (e.metaKey || e.ctrlKey && !(e.target as Element | null)?.closest?.(".xterm")) && !e.altKey && (e.key === "0" ? !e.shiftKey : /^[-=+_]$/.test(e.key))) {
        e.preventDefault();
        toast(`Text size: ${stepZoom(e.key === "0" ? 0 : /[-_]/.test(e.key) ? -1 : 1)}`, { key: "zoom" });
      }
    };
    window.addEventListener("keydown", key);
    return () => { media.removeEventListener("change", applyLooks); window.removeEventListener("keydown", key); };
  }, []);
  return flip;
}
const flip = () => look(THEME, darkNow() ? "light" : "dark");

/** Cmd-K opens the palette, Cmd-/ the shortcuts. */
function useOverlay() {
  const [overlay, setOverlay] = useState<"palette" | "shortcuts" | "settings" | "usage" | "setup" | "chats" | null>(() => (inTauri && !localStorage.getItem(SETUP) ? "setup" : null));
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (menuKeys || !(e.metaKey || e.ctrlKey) || (e.target as Element | null)?.closest?.(".xterm")) return;
      const k = e.key.toLowerCase();
      if (e.shiftKey && k === "u") { e.preventDefault(); if (inTauri) setOverlay((o) => (o === "usage" ? null : "usage")); return; }
      // Match "/" even when Shift is held on European keyboards (e.g. Shift+7 on DE/Nordic layouts; review 25, X3).
      if (e.key === "/" || (!e.shiftKey && e.code === "Slash")) { e.preventDefault(); setOverlay((o) => (o === "shortcuts" ? null : "shortcuts")); return; }
      if (e.shiftKey) return;
      if (k === "k") { e.preventDefault(); setOverlay((o) => (o === "palette" ? null : "palette")); }
      if (e.key === ",") { e.preventDefault(); if (inTauri) setOverlay((o) => (o === "settings" ? null : "settings")); }
    };
    const usage = () => { if (inTauri) setOverlay("usage"); };
    window.addEventListener("keydown", key);
    window.addEventListener("tazuna-usage", usage);
    return () => { window.removeEventListener("keydown", key); window.removeEventListener("tazuna-usage", usage); };
  }, []);
  return [overlay, setOverlay] as const;
}

export default function App() {
  const flipTheme = useTheme();
  const [overlay, setOverlay] = useOverlay();
  // what the palette opens with (`/resume` opens it on the conversations); empty again once it closes
  const [paletteQ, setPaletteQ] = useState(""), [paletteIn, setPaletteIn] = useState<"all" | "msgs">("all");
  useEffect(() => { if (overlay !== "palette") { setPaletteQ(""); setPaletteIn("all"); } }, [overlay]);
  // the provider Settings opens on (the model picker's "No key yet"), its key field open; that opening only
  const [keyFocus, setKeyFocus] = useState<string | null>(null);
  useEffect(() => { if (overlay !== "settings") setKeyFocus(null); }, [overlay]);
  // "edit from here": the message being edited (its checkpoint, its block, the files tazuna changed since, whether they
  // go back too) and the text put in the box
  const [editing, setEditing] = useState<{ cp: number; block: number; files: number; keep: boolean } | null>(null);
  const [draft, setDraft] = useState<SendDraft & { n: number; append?: boolean }>();
  // Esc leaves "edit from here", as it leaves every other passing state (review 16): not when a menu, a dialog or the
  // box's own list took it first (they handle it and mark it), nor in the terminal
  useEffect(() => {
    if (!editing) return;
    const key = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || e.defaultPrevented || (e.target as Element).closest?.(".xterm, [data-esc-own]") || document.querySelector(MENUS)) return;
      setEditing(null); setDraft({ text: "", n: Date.now() });
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [editing]);
  type ReviewTarget = { scope: string; turn?: number; path?: string };
  const [reviewTarget, setReviewTarget] = useState<{ tid: string; target: ReviewTarget } | null>(null);
  const { pcs, setPcs, farDirs, pc, pcAt, setPcAt, newHere, view, error, folder, projects, open, toTerminal, pick, models, sessions, groups, totals, setFull, pinned, removed, removedN, setAllRemoved, unforget, refreshRemoved, home, diff, setDiff, refreshSessions, threads, active, show, close, restart, reopen, goOn, deliver, firstPicks, picksDone, waiting, creator, draftKey, restoreDraft, resuming, side: sideChat, openSide, closeSide, forget, held, flying, busyStart, hold, unhold, removeHeld, sendHeldNow, swapIn, noSwap, listedId, refusedIn, nameOf, sinceOf, going: goingIn, news, up, comingRow } = useCore((draft) => setDraft({ ...draft, n: Date.now() + Math.random() }));
  // Never show the previous thread's diff (or its Send button) in a different conversation.
  const reviewing = reviewTarget?.tid === active ? reviewTarget.target : null;
  const setReviewing = (target: ReviewTarget | null) => { if (target) setAuto(null); setReviewTarget(target && { tid: active, target }); };
  /** The review with its box open: a commit of what changed, or the branch's pull request (components/CommitBox.tsx). */
  const toCommit = (scope: "uncommitted" | "branch" = "uncommitted") => { setDesk(active, { open: true }); setReviewing({ scope }); };
  const sideCloseRequest = useRef<(() => void) | null>(null);
  const discardSide = () => closeSide(active);
  // a side chat put aside for what stands at the right instead (the panel's button, its own): it goes on behind its button in the
  // header, which brings it back. Only its × ends it. (Until 2027-01-01 it held the column, and the panel's button was away.)
  const [asides, setAsides] = useState<Record<string, true>>({});
  const side = sideChat && !asides[sideChat.tid] ? sideChat : undefined;
  const showSide = () => { if (sideChat) setAsides(({ [sideChat.tid]: _, ...rest }) => rest); };
  const putAside = () => { if (sideChat) setAsides((a) => ({ ...a, [sideChat.tid]: true })); };
  // Quick File Peek sheet (review 24, S1): listens for clickable PathLabel & inline file:line spans
  const [peek, setPeek] = useState<PeekRequest | null>(null);
  useEffect(() => {
    const on = (e: Event) => setPeek((e as CustomEvent<PeekRequest>).detail);
    window.addEventListener(PEEK_FILE, on);
    return () => window.removeEventListener(PEEK_FILE, on);
  }, []);
  // (one opened with its conversation, a failed commit's Show, stays)
  useEffect(() => { setPeek(null); setReviewTarget((r) => (r?.tid === active ? r : null)); setAuto(null); }, [active]);
  // the automations: a page over the conversation too, opened on the list, on one, or with a message to send later
  const [auto, setAuto] = useState<AutoStart | null>(null), [autos, setAutos] = useState<Automations | null>(null);
  // another conversation on screen (⌘N, a notification): the window of all of them has done its part. Not where one was closed or removed in it
  const stays = useRef(0);
  useEffect(() => { if (Date.now() > stays.current) setOverlay((o) => (o === "chats" ? null : o)); }, [active, !!auto]);
  const openAuto = (start: AutoStart = {}) => { setReviewTarget(null); setPeek(null); setNavOpen(false); setAuto(start); };
  const autoNews = useRef<(a: Automations) => void>(() => {});
  useEffect(() => { if (!inTauri) return; const off = core.onAutomations((a) => { setAutos(a); autoNews.current(a); }); return () => { off.then((f) => f()); }; }, []);
  useEffect(() => { if (inTauri && active) core.automations().catch(() => {}); }, [active]);
  // a page, PDF or picture a link in an answer names, in its app (open_local checks it is one; a relative path is the project's)
  const dirs = useRef({ folder, extra: view?.add_dirs ?? [] });
  /** The same for a file of the other computer that this conversation runs on: here, in the Browser tab (set where it is known). */
  const openThere = useRef((_path: string) => {}), linkThere = useRef((_url: string, _outside: boolean) => {});
  dirs.current = { folder, extra: view?.add_dirs ?? [] };
  // the folder if it is on this computer; `far`: the conversation runs on another one, and what only works beside its files is not offered
  const far = farOf(folder), folderHere = far ? null : folder;
  // where an answer's pictures come from; none in a browser, where they are their words
  const picture = useCallback((p: string) => (farOf(folder) ? core.farImage(p) : core.imageData(p, folder ?? undefined)), [folder, active]);
  const pictures = useMemo<PictureSource | null>(() => (inTauri ? { file: picture, web: core.webImage, sound: (path) => (farOf(folder) ? core.farSound(path) : core.soundData(path, folder ?? undefined, dirs.current.extra)), secs: (path) => core.soundSecs(path, folder ?? undefined),
    open: (path) => window.dispatchEvent(new CustomEvent("tazuna-open-local", { detail: { path } })) } : null), [picture]);
  useEffect(() => {
    const on = (e: Event) => {
      const { path } = (e as CustomEvent<{ path: string }>).detail;
      if (farOf(dirs.current.folder)) openThere.current(path);
      else if (inTauri) core.openLocal(path, dirs.current.folder, dirs.current.extra).catch((err) => toast(`Could not open ${path}: ${String(err).replace(/^Error:\s*/, "")}`, { kind: "error" }));
    };
    window.addEventListener("tazuna-open-local", on);
    return () => window.removeEventListener("tazuna-open-local", on);
  }, []);
  // Active Context Inspector data keyed per thread so switching projects never bleeds MCP/hooks/instructions (review 25, S1).
  type CtxInfo = { instructions: { label: string; tokens: number }[]; instructions_tokens: number; mcp_on: boolean; mcp_servers: string[]; mcp_tokens: number; hook: string | null };
  const [ctxBy, setCtxBy] = useState<Record<string, CtxInfo>>({});
  useEffect(() => {
    if (!inTauri) return;
    const o = core.onContextInfo((c, tid) => setCtxBy((m) => ({ ...m, [tid]: c })));
    return () => { o.then((f) => f()); };
  }, []);
  useEffect(() => {
    if (!inTauri || !folder || !up) return;
    core.contextInfo().catch(() => {});
    if (!complete[active]) core.complete().catch(() => {});
  }, [active, folder, up]);
  /** True non-destructive Fork from here (review 25, D1): uses dedicated `fork_branch` op that preserves the
   * conversation's transcript up through checkpoint `e.cp` and keeps its permission mode (never forces side-chat Plan). */
  const forkFrom = (e: { cp: number; block: number }) => {
    const id = view?.session_id;
    if (!id || !view) return;
    const route = models?.choices.find((c) => c.current);
    open(folder, undefined, { keepActive: true, busyStart: true, then: (tid) => {
      core.opIn(tid, { op: "fork_branch", id, cp: e.cp, model: view.model, effort: view.effort, mode: view.mode, url: route?.url ?? null, key_env: route?.key_env ?? null })
        .then(() => toast("Forked into a new conversation (original untouched)", { kind: "ok", key: "fork" }))
        .catch((err) => toast(`Could not fork: ${err}`, { kind: "error", key: "fork" }));
    } });
  };
  useEffect(() => setEditing(null), [active]);
  useEffect(watchUpdates, []);
  // creator mode: the user's panels, read again whenever a conversation finishes a turn (a creator one may have made one)
  const [userWidgets, setUserWidgets] = useState<UserWidget[]>([]);
  const [, setPluginTick] = useState(0);
  const loadedIds = useRef<string[]>([]);
  const [paletteTick, setPaletteTick] = useState(0);
  useEffect(() => onPaletteChange(() => setPaletteTick((n) => n + 1)), []);
  const allTurns = endedKey(threads);
  const reloadWidgets = () => widgets.list().then((w) => setUserWidgets(w ?? [])).catch(() => {});
  useEffect(() => { if (inTauri) reloadWidgets(); }, [allTurns]);
  /** One off the window, with a way back (its folder is only moved). */
  const removeWidget = (id: string) => {
    const title = userWidgets.find((w) => w.id === id)?.title ?? id, bad = (e: unknown) => toast(String(e), { kind: "error" });
    widgets.remove(id).then((at) => toast(`Removed ${title}`, { key: "widget", action: { label: "Undo", run: () => { widgets.restore(id, at).catch(bad).then(reloadWidgets); } } }), bad).then(reloadWidgets);
  };
  // enabled plugins run (each reloaded when its code changes, taken back when turned off or removed); none in safe mode
  useEffect(() => {
    if (!inTauri || safeMode()) return;
    const on = userWidgets.filter((w) => w.kind === "plugin" && w.state === "enabled");
    on.forEach((w) => { load(w.id, w.print!).then(() => setPluginTick((n) => n + 1)); });
    loadedIds.current.forEach((id) => { if (!on.some((w) => w.id === id)) unload(id); });
    loadedIds.current = on.map((w) => w.id);
  }, [userWidgets]);
  // plugins read the conversation's data and act through these
  useEffect(() => { setData(data); });
  useEffect(() => setActions({
    send: (text) => core.send(text).catch(() => {}), newChat: () => open(null), setMode: (m) => core.setMode(m).catch(() => {}),
    notify: (title, body) => core.notify(title, body).catch(() => {}), openLink: (url) => core.openLink(url).catch(() => {}),
    review: (scope) => setReviewing({ scope }),
  }), []);
  // each user panel is an entry of the rail spot, after tazuna's own cards
  useEffect(() => {
    const offs = userWidgets.filter((w) => w.kind === "panel").map((w, i) => slots.register({ id: `panel:${w.id}`, slot: w.slot ?? "rail", order: 1000 + i, source: `panel:${w.id}`,
      render: ({ data }: { data: unknown }) => <UserPanel w={w} data={data} onEdit={() => editPanel(w.id)}
        onRemove={() => removeWidget(w.id)} /> }));
    return () => offs.forEach((off) => off());
  }, [userWidgets]);
  // creator mode checks its work: when a creator conversation finishes a turn, tazuna checks what it wrote without running
  // it in the window (a plugin runs once, sandboxed, against a stand-in; security review) and sends a failure or "shows
  // nowhere" back to the agent, up to two rounds (DeepSeek Harness's creator reports done for plugins that never loaded).
  // A plugin that passes waits for the user: what it would do, its code, and Enable.
  const creatorRuns = useRef<Record<string, { state: string; rounds: number }>>({});
  const [ready, setReady] = useState<Record<string, { id: string; title: string; print: string; code: string; summary: string } | null>>({});
  const [codeView, setCodeView] = useState<{ title: string; text: string } | null>(null);
  const verifyCreation = async (t: Thread, run: { rounds: number }) => {
    const id = t.folder?.split(/[\\/]/).pop();
    if (!id) return;
    const list = (await widgets.list().catch(() => [])) ?? [];
    setUserWidgets(list);
    const w = list.find((x) => x.id === id);
    let problem: string | null = null;
    if (!w) problem = "Nothing is in the folder that tazuna can load: no index.html (a panel) and no plugin.js (a plugin), or the files are empty.";
    else if (w.kind === "plugin") {
      // the code and its fingerprint from one read: what the user reads is what Enable turns on
      const read = await widgets.code(id).catch(() => null);
      const r = await dryRun(id);
      const said = summary(r.rec);
      if (r.error) problem = `It failed when run: ${r.error}`;
      else if (!said) problem = "It ran but registers nothing: no spot entry, no palette action, no style and no hidden part. Check the spot names against the specification.";
      else if (read && (w.state !== "enabled" || w.print !== read.print)) setReady((m) => ({ ...m, [t.tid]: { id, title: w.title, print: read.print, code: read.code, summary: said } }));
    }
    if (problem && run.rounds < 2) {
      run.rounds++;
      core.sendIn(t.tid, `tazuna checked what you wrote. ${problem} Fix it in this folder.`).catch(() => {});
    }
  };
  /** The user enables a plugin creator mode made: it loads; a part that throws when drawn goes back to the agent. */
  const enableReady = async (tid: string) => {
    const r = ready[tid];
    if (!r) return;
    setReady((m) => ({ ...m, [tid]: null }));
    await widgets.enable(r.id, r.print, true).catch(() => {});
    const since = Date.now();
    await load(r.id, r.print);
    reloadWidgets();
    await new Promise((res) => setTimeout(res, 900));
    const f = footprint(r.id, since);
    const problem = f.loadError ? `It failed to load in the window: ${f.loadError}` : f.errors.length ? `A part it registered threw when drawn: ${f.errors.slice(-3).join("; ")}` : null;
    if (problem) core.sendIn(tid, `The user enabled the plugin. ${problem} Fix it in this folder.`).catch(() => {});
  };
  useEffect(() => {
    for (const t of threads) {
      if (!t.creator || !t.view) continue;
      const st = busyView(t.view) || t.view.asking ? "working" : "idle";
      const run = (creatorRuns.current[t.tid] ??= { state: "idle", rounds: 0 });
      if (run.state === "working" && st === "idle") verifyCreation(t, run);
      run.state = st;
    }
  }, [threads]);
  /** A new panel or plugin: its folder, a conversation in it (writes inside allowed), the request with the specification. */
  const createPanel = (ask: string) => {
    widgets.create(widgetId(ask)).then((path) => open(path, undefined, { creator: "new", busyStart: true,
      then: (tid) => { core.allowRootIn(tid, path).then(() => core.sendIn(tid, creatorMessage(ask, false))).catch(() => {}); } })).catch(() => {});
  };
  /** A panel changed with tazuna: a conversation in its folder; the first message carries the specification. */
  const editPanel = (id: string) => {
    widgets.path(id).then((path) => {
      // the new conversation's box starts with this (its draft, before it has an id)
      localStorage.setItem(`${DRAFT}new`, "Change this panel: ");
      open(path, undefined, { creator: "edit", then: (tid) => { core.allowRootIn(tid, path).catch(() => {}); } });
    }).catch(() => {});
  };
  // where a message goes and what it costs (lib/route.ts), from the catalog and the run log's last 90 days
  const [rows, setRows] = useState<Row[] | null>(null);
  // 90 days whatever asked: the usage page's All or an older range fed the estimate all history
  useEffect(() => { if (!inTauri) return; const off = core.onUsage((u) => setRows(lastDays(u.rows))); return () => { off.then((f) => f()); }; }, []);
  const choice = models?.choices.find((c) => c.current);
  const [manageServers, setManageServers] = useState<boolean | string>(false);
  // A model or effort picked by hand shows at once: the core takes a moment to switch (a model pick reads its whole catalog,
  // then the pill waited for the model list as well: 1.8 s on a Windows PC, the user 2026-12-22). Shown until the core's
  // own view or list says the same, or for 6 s (a pick the core refused: its message says why, and the pill goes back)
  const [shownPick, setShownPick] = useState<{ tid: string; at: number; choice?: ModelChoice; effort?: string } | null>(null);
  const mine = shownPick?.tid === active ? shownPick : null;
  // (a new conversation's saved pick likewise, until its core took it in)
  const starts = mine ? null : threads.find((t) => t.tid === active)?.starts ?? null;
  const sameChoice = (a: ModelChoice, b: StartPick) => (a.seller_model ?? a.model) === b.model && (a.url ?? null) === (b.url ?? null) && (a.key_env ?? null) === (b.key_env ?? null);
  useEffect(() => {
    if (!shownPick) return;
    const t = setTimeout(() => setShownPick((p) => (p?.at === shownPick.at ? null : p)), 6000);
    return () => clearTimeout(t);
  }, [shownPick?.at]);
  useEffect(() => {
    if (!mine) return;
    const listed = models?.choices.find((c) => c.current);
    const modelDone = !mine.choice || (!!listed && sameChoice(listed, mine.choice));
    const effortDone = !mine.effort || view?.effort === mine.effort;
    if (modelDone && effortDone) setShownPick(null);
  }, [models, view?.effort]);
  /** A model picked by hand: new conversations of this kind start on it, at the effort it runs at here (START_MODEL). */
  const pickModel = (c: ModelChoice) => {
    // (one picked for another computer is one of that computer's: nothing starts on it here)
    if (!farOf(folder)) { keepPick(folder ? "project" : "chat", withModel(c)); core.phoneStart(); }
    setShownPick({ tid: active, at: Date.now(), choice: c });
    // Two saved servers can serve the same ID at the same effort; the view's model name won't change on that switch.
    return core.setModel(c).then(() => core.opIn(active, { op: "models" }));
  };
  // a free model that keeps being refused, and another that runs now (review 55): for this conversation only, the one you
  // picked stays the start of the next
  const tired = useRef<Record<string, Set<string>>>({});
  const otherFree = (elsewhere: boolean, model?: string) => (models && choice && isFree(choice) && !choice.model_server && (model == null || model === choice.model)
    ? nextFree(models.choices, choice, tired.current[active], elsewhere, models.cautions) : null);
  const goOnWith = (c: ModelChoice, steps: boolean) => {
    if (choice) (tired.current[active] ??= new Set()).add(choiceKey(choice));
    setShownPick({ tid: active, at: Date.now(), choice: c });
    if (busy) setStopAsked(active);
    swapIn(active, c, steps);
  };
  /** An effort picked by hand: kept for new conversations of this kind too (`withEffort`). */
  const pickEffort = (e: string) => {
    const kind = folder ? "project" : "chat", on = mine?.choice ?? choice, next = on && withEffort(savedPick(kind), on, e);
    if (next && !farOf(folder)) { keepPick(kind, next); core.phoneStart(); }
    setShownPick((p) => ({ tid: active, at: Date.now(), choice: p?.tid === active ? p.choice : undefined, effort: e }));
    return core.setEffort(e);
  };
  // what the pills show: the list with the pick as its current row
  const picked = mine?.choice ?? (starts?.model ? starts : null);
  const shownModels = picked && models ? { ...models, choices: models.choices.map((c) => ({ ...c, current: sameChoice(c, picked) })) } : models;
  useEffect(() => { if (inTauri && view) core.usage().catch(() => {}); }, [choice?.model, choice?.url, allTurns]);
  // whether Claude Code is there and signed in (core C1): read at the start, from Settings' "Check again", and when the window
  // comes back while it was signed out (a login in a terminal)
  const [claude, setClaude] = useState<ClaudeSetup | null>(null);
  const claudeRef = useRef(claude);
  claudeRef.current = claude;
  useEffect(() => {
    if (!inTauri) return;
    const off = core.onSetup((s) => {
      // signed in or out since: the catalog's Claude rows change with it
      if (claudeRef.current && claudeRef.current.claude_login !== s.claude_login) core.models().catch(() => {});
      setClaude(s);
      claudeSignedOut = s.claude === null || s.claude_login === false; claudeRead = true;
      localStorage.setItem(CLAUDE_OUT, claudeSignedOut ? "1" : "0");
    });
    const back = () => { if (claudeRef.current?.claude_login === false) core.setup().catch(() => {}); };
    window.addEventListener("focus", back);
    return () => { off.then((f) => f()); window.removeEventListener("focus", back); };
  }, []);
  useEffect(() => { if (inTauri && up) core.setup().catch(() => {}); }, [up]);
  // signed in in a terminal, then Retry: the answer came, and "Claude isn't signed in" still stood under it
  useEffect(() => { if (inTauri && claudeRef.current?.claude_login === false) core.setup().catch(() => {}); }, [allTurns]);
  // (a model server of your own runs them too: with one saved, "No model can run yet" stood under it, review 55)
  const noneRuns = !!models && !models.choices.some((c) => !c.why_not);
  // (the one a message goes to: a pick is on its way to the core before the list says so, and sending at once went unasked)
  // The catalog row is still Any seller. A pin has its own token price, regardless of the preview's $/answer.
  const pin = choice?.sellers?.find((s) => s.model === choice.seller_model);
  const goesTo = mine?.choice ?? (choice && pin ? { ...choice, model: pin.model, price: pin.price } : choice);
  const line = inTauri ? routeLine(goesTo, view, rows, models?.choices ?? []) : null;
  // where the conversation's numbers stand (Settings › Appearance): the composer's strip under the box (the default) or
  // above it, the status bar, or nowhere; each number once (design review 14, M-A of mockups/v13.html)
  const numbersAt = useLook(NUMBERS) ?? "under";
  // the conversation runs on Claude (its CLI: no url) and setup says it is signed out
  const claudeOut = (claude?.claude === null || claude?.claude_login === false) && !!view && !!models && (choice ? !choice.url : /^(claude-)?(opus|sonnet|haiku|fable)/.test(view.model));
  // the first message to a paid model asks once (per model; the cap in Settings holds after that)
  // the question before the first message to a paid model, in the conversation it was written in (another one opened
  // meanwhile, and Send sent it there); its words are kept as one on its way, and go back into its box when you leave it
  const [paidAsk, setPaidAskNow] = useState<{ tid: string; key: string; text: string; draft: SendDraft; now?: boolean } | null>(null);
  const setPaidAsk = (ask: { text: string; draft: SendDraft; now?: boolean } | null) => {
    const key = draftKey ?? NEW;
    saveFlights("ask", ask ? [{ key, text: ask.text, draft: ask.draft, at: Date.now(), prompts: null }] : []);
    setPaidAskNow(ask && { ...ask, tid: active, key });
  };
  useEffect(() => {
    if (!paidAsk || paidAsk.tid === active) return;
    if (paidAsk.key === draftKey) setDraft({ ...paidAsk.draft, append: true, n: Date.now() + Math.random() }); else addDraft(paidAsk.key, paidAsk.draft);
    setPaidAsk(null);
  }, [active]);
  const paidKeyOf = (c: ModelChoice) => `tazuna.paid-ok.${c.model}|${c.url}`;
  const paidKey = goesTo ? paidKeyOf(goesTo) : "";
  // the price you said yes to is kept ("1" until 0.11): asked again once it costs half as much again (review 33)
  const paidWas = (paidKey && localStorage.getItem(paidKey)) || null;
  const paidUp = !!paidWas && !!goesTo && dearer(paidWas, goesTo.price);
  const asksPaid = () => {
    if (!line?.paid || !goesTo) return false;
    if (paidWas === "1") localStorage.setItem(paidKey, goesTo.price);
    return !paidWas || paidUp;
  };
  // the pull request of the conversation's branch (gh, through the core): asked when a folder's conversation shows and
  // after each finished reply; the header chip and the PR panel read it
  const [prs, setPrs] = useState<Record<string, Pr>>({});
  const [showPr, setShowPr] = useState(false);
  // GitHub asked for a conversation's pull request: when last, and whether its answer is still to come
  const prAsked = useRef<Record<string, number>>({}), [prBusy, setPrBusy] = useState<Record<string, boolean>>({});
  const gotPr = (tid: string, p: Pr) => { setPrs((m) => ({ ...m, [tid]: kept(m[tid], p) })); setPrBusy((m) => ({ ...m, [tid]: false })); };
  const askPr = (tid: string) => {
    const at = prAsked.current[tid] = Date.now();
    setPrBusy((m) => ({ ...m, [tid]: true }));
    // a gh that hangs (a network that answers nothing) does not hold Refresh for good
    setTimeout(() => { if (prAsked.current[tid] === at) setPrBusy((m) => ({ ...m, [tid]: false })); }, 20_000);
    core.prIn(tid).catch((e) => gotPr(tid, { state: "", error: String(e) }));
  };
  useEffect(() => { if (!inTauri) return; const off = core.onPr((p, tid) => gotPr(tid, p)); return () => { off.then((f) => f()); }; }, []);
  const replies = view ? view.blocks.reduce((n, b) => n + (b.kind === "done" ? 1 : 0), 0) : 0;
  useEffect(() => { if (inTauri && folderHere && up) askPr(active); }, [active, folderHere, up, replies]);
  const pr = prs[active];
  // a commit or a push from the review: the header's branch and the pull request again
  const [gitDone, setGitDone] = useState(0);
  // one that ended with its box out of sight (another conversation, the review left) says so
  const leftGit = useRef<(tid: string, d: Desk) => void>(() => {});
  leftGit.current = (tid, d) => {
    const key = `git ${tid}`, there = threads.some((t) => t.tid === tid);
    if (d.bad) {
      if (d.bad.why === "stopped") return;
      const scope = d.todo?.commit || d.done?.id ? "uncommitted" : "branch";
      toast(d.bad.error, { kind: "error", key, action: there ? { label: "Show", run: () => { setDesk(tid, { open: true }); setAuto(null); show(tid); setReviewTarget({ tid, target: { scope } }); } } : undefined });
    } else if (d.done) toast(doneSaid(d.done), { kind: "ok", key, action: d.done.pr ? { label: "Open on GitHub", run: () => { core.openLink(d.done!.pr!.url).catch(() => {}); } } : undefined });
  };
  useEffect(() => onLeft((tid, d) => leftGit.current(tid, d)), []);
  const [appVersion, setAppVersion] = useState("");
  // what a project's folder can open in on this machine (the file manager, a terminal, the editors installed): asked once
  const [openApps, setOpenApps] = useState<string[]>([]);
  useEffect(() => { if (inTauri) core.openIn().then((a) => setOpenApps(a ?? [])).catch(() => {}); }, []);
  // the folder's branch for the header (git_branch reads .git/HEAD): again on another folder, after each reply, when the
  // window comes back (a checkout in another terminal), and after a command is entered or seen to end in this terminal.
  // (kept with its folder: another project's stood in the header until the new one was read)
  const [branchOf, setBranch] = useState<{ dir: string; name: string | null } | null>(null), branch = branchOf?.dir === folder ? branchOf?.name ?? null : null;
  const termBack = useTerms(keyOf(folder)).back;
  useEffect(() => {
    if (!inTauri || !folderHere) return;
    const read = () => { const set = (name: string | null) => setBranch({ dir: folderHere, name }); core.gitBranch(folderHere).then(set).catch(() => set(null)); };
    read();
    window.addEventListener("focus", read);
    return () => window.removeEventListener("focus", read);
  }, [folder, replies, termBack, gitDone]);
  useEffect(() => { if (inTauri) getVersion().then(setAppVersion).catch(() => {}); }, []);
  // the work panel (the right column): by rule (lib/types.ts `panelState`), and by hand (⌘\, the header's button): one
  // choice for the window, kept like its width, so moving to another conversation keeps the layout (the user, 2026-11-27:
  // it shut at every switch; per conversation since design review 11, when a plain chat's panel was empty: it has Stats
  // and the messages now). Over the conversation (a narrow window) it is a sheet: a click on another conversation shuts it
  const [panelOn, setPanelOn] = useState(() => localStorage.getItem(PANEL_OPEN) === "1");
  const setPanel = (on: boolean) => { setPanelOn(on); setPanelAsked(true); localStorage.setItem(PANEL_OPEN, on ? "1" : "0"); };
  // what the panel shows (its tabs, design review 14: Work, Terminal): kept while the window runs, across conversations;
  // the panel opened by its switch (⌘\, the header's button with the files changed) shows Work, and the window starts on it
  // (a Terminal kept from before started a shell at every launch)
  const [panelTab, setPanelTab] = useState<PanelTab>("work");
  // opened or shut by hand in this run: the sheet over the conversation shows only then (a choice kept from before did not
  // pop it over the conversation at launch)
  const [panelAsked, setPanelAsked] = useState(false);
  // the sheet over the conversation shut by Esc, a click outside or a jump: in this run only, the kept choice stays (a
  // glance at 1300 px shut the docked panel everywhere); another conversation starts it shut. A window that narrows with
  // the panel open carries it over the conversation instead of discarding the choice (the user, 2026-11-29)
  const dismissSheet = () => setPanelAsked(false);
  // the window's width: an open work panel floats over the conversation where it no longer fits beside it, and below
  // 1000 px the sidebar opens over the conversation from the header's button (at 980 px the panel left the conversation
  // 430 px and the composer's pills wrapped; design review, 2026-11-18)
  const [width, height] = useSize();
  const narrow = width < 1000;
  // on one ground (lib/chrome.ts GROUND) everything keeps one distance from the window's edge: the pieces' edges on the line of
  // the Mac's traffic lights (20 px), their words 10 px further in. The sidebar's pieces stand 10 px into it and the panel's 7,
  // so the grid keeps the rest free (styles.css `--rim`), and the widths are worked out from what is left
  useLook(GROUND); useLook(GROUND_AS); useLook(GROUND_AT); useLook(SIDEBAR);
  const ground = groundNow(), quiet = ground !== "sheet", rim = quiet && !narrow ? 20 : 0, free = { l: rim && rim - 10, r: rim && rim - 7 }, room = width - free.l - free.r;
  // the sidebar there: slim (a rail of icons that lies over the conversation with its words; all conversations are a window of
  // their own), or a column as on the sheet (Settings, Appearance: Sidebar)
  const slim = quiet && !narrow && sidebarNow() === "slim";
  const [navOpen, setNavOpen] = useState(false);
  const navDialog = useRef<HTMLDialogElement>(null);
  // the sidebar's width, dragged by its edge, and whether it shows (⌘B): the window's, kept like the panel's (review 55: 248
  // px for good, titles cut on a 2560 px screen too). Under 1000 px it is the sheet over the conversation, whatever was chosen
  const [sideWas, setSideOn] = useState(() => localStorage.getItem(SIDE_OPEN) !== "0"), sideOn = sideWas && !slim, [sideKept, setSideKept] = useState(() => Number(localStorage.getItem(SIDE_W)) || 0);
  const bar = sideSize(sideKept, room), noSide = narrow || !sideOn;
  const foldSide = (on = !sideOn) => {
    if (narrow) { setNavOpen((o) => !o); return; }
    if (slim) { setOverlay((o) => (o === "chats" ? null : "chats")); return; }
    const had = !!document.activeElement?.closest("aside[aria-label=Conversations]");
    setSideOn(on); localStorage.setItem(SIDE_OPEN, on ? "1" : "0");
    // the keyboard goes on from what brings it back, not from the page
    if (!on && had) requestAnimationFrame(() => document.querySelector<HTMLElement>("[data-side-show]")?.focus());
  };
  useLayoutEffect(() => { document.documentElement.style.setProperty("--tz-side", `${bar.w}px`); }, [bar.w]);
  // and when a dialog opens over the window: the narrow sidebar over it took the first click (review of design review 12)
  useEffect(() => setNavOpen(false), [active, narrow, overlay]);
  useLayoutEffect(() => {
    const dialog = navDialog.current;
    if (!narrow || !navOpen || !dialog) return;
    dialog.showModal();
    return () => dialog.close();
  }, [narrow, navOpen]);
  // in a project it stays folded, a small tab on the sheet's edge that counts the files changed so far, and it never opens
  // or closes by itself: opening at a turn's end moved the reading column under the reader, and Undo moved it back (design
  // review 12; review 11 had it open by itself at the first change)
  // its width, dragged by its edge (PanelEdge): one for the window, kept like the theme; the window holds it (`col.w`)
  const [panelW, setPanelW] = useState(() => Number(localStorage.getItem(PANEL_W)) || PANEL.base);
  // the Browser tab has a width of its own, as wide as the conversation leaves at first: at the other tabs' 300 px a page is a
  // phone's, and at a page's 600 their lists are mostly empty
  const [pageW, setPageW] = useState(() => Number(localStorage.getItem(PAGE_W)) || 720);
  const sizePanel = (w: number) => { if (panelTab === "web") { setPageW(w); localStorage.setItem(PAGE_W, String(w)); } else { setPanelW(w); localStorage.setItem(PANEL_W, String(w)); } };
  // where scrollbars always show the transcript's takes its width from the text (lib/chrome.ts measures it)
  // on one ground it floats at the right and takes no column (lib/types.ts `dockState`): the sheet's own width there, and what
  // the rail keeps of it
  const sbw = parseFloat(document.documentElement.style.getPropertyValue("--tz-sbw")) || 0, sheetW = width - (sideOn ? free.l + bar.w : free.l + 8) - free.r - 8, dockOf = (want: number) => dockState({ width: sheetW, left: slim ? 56 : 28, rim: -1, want, bar: sbw });
  const dock = quiet && !narrow ? dockOf(panelTab === "web" ? pageW : panelW) : null;
  const col = { ...panelState({ project: !!folder, width: room, side: sideOn ? bar.w : 0, choice: panelOn || undefined, panel: panelTab === "web" ? pageW : panelW, sbw }), ...(dock && (dock.over ? { over: true } : { over: false, w: dock.w, max: dock.max })) };
  useLayoutEffect(() => { document.documentElement.style.setProperty("--tz-panel", `${col.w}px`); }, [col.w]);
  const panelOpen = col.open && (!col.over || panelAsked);
  // the control pressed (the tab, the header's button), where focus goes back when the panel over the conversation shuts:
  // WebKit does not focus a button on a click, so what had focus then was the page
  const opener = useRef<HTMLElement | null>(null);
  const togglePanel = (e?: { currentTarget: EventTarget | null }, tab: PanelTab = "work") => {
    opener.current = (e?.currentTarget as HTMLElement | undefined) ?? (document.activeElement as HTMLElement | null);
    if (!panelOpen) setPanelTab(tab);
    if (panelOpen && !side && !agentHere) setPanel(false); else { clearRight(); setPanel(true); }
  };
  /** What holds the right side gives it to the panel: a subagent's sheet shuts, a side chat goes behind its button. */
  const clearRight = () => { setAgent(null); putAside(); };
  /** The panel on this tab, whatever stood there (`asked` false: nobody did, so a side chat stays in front of it). */
  const showPanel = (tab: PanelTab, asked = true) => { if (asked) clearRight(); else setAgent(null); if (panelOpen) { setPanelTab(tab); setPanelAsked(true); } else { opener.current = document.activeElement as HTMLElement | null; setPanelTab(tab); setPanel(true); } };
  /** The panel's tabs pressed: Terminal (while it is there) asks for a terminal in this folder (one starts there if it has none; nothing else
   * starts one). */
  const chooseTab = (t: PanelTab, byKey?: boolean) => { if (t === "term") askTerminal(keyOf(folder), !byKey); setPanelTab(t); };
  // the terminal: under the conversation, as wide as it is, or in the work panel as its Terminal tab (its button moves it).
  // Shut when the window starts, wherever it is (one kept open started a shell at every launch)
  const [termAt, setTermAt] = useState<"side" | "bottom">(() => (localStorage.getItem(TERM_AT) === "side" ? "side" : "bottom"));
  const [termOn, setTermOn] = useState(false), [termSeen, setTermSeen] = useState(false), [termKept, setTermKept] = useState(() => Number(localStorage.getItem(TERM_H)) || 0);
  const [termWide, setTermWide] = useState(() => localStorage.getItem(TERM_W) === "1");
  const term = termSize(termKept, height), termOpen = termAt === "bottom" ? termOn : panelOpen && panelTab === "term";
  useLayoutEffect(() => { document.documentElement.style.setProperty("--tz-term-h", `${term.h}px`); }, [term.h]);
  const toBox = () => document.querySelector<HTMLTextAreaElement>("textarea[aria-label=Message]")?.focus({ preventScroll: true });
  /** The terminal in this conversation's folder ("Open terminal here", ⌘J, the header's button). In the panel, what
   * stands at the right gives it the place (`clearRight`). */
  const openTerminal = () => {
    askTerminal(keyOf(folder));
    if (termAt === "bottom") { setTermSeen(true); setTermOn(true); return; }
    showPanel("term");
  };
  /** The Browser tab: the panel opens on it where it is shut. */
  const openBrowser = (asked = true) => showPanel("web", asked);
  const browse = useRef(openBrowser); browse.current = openBrowser;
  // the agent's first page in a conversation opens the tab by itself, once that conversation is in front. Where the panel would
  // float over the conversation it stays shut: the step says "Watch"
  const firstPage = useRef(new Set<string>()), showFirst = useRef((_: string) => {});
  showFirst.current = (tid) => { if (tid !== active) firstPage.current.add(tid); else if (!col.over && !(panelOpen && panelTab === "term")) openBrowser(false); };
  useEffect(() => onFirstPage((tid) => showFirst.current(tid)), []);
  useEffect(() => { if (firstPage.current.delete(active)) showFirst.current(active); }, [active]);
  useEffect(() => { const open = () => browse.current(); window.addEventListener(BROWSE, open); return () => window.removeEventListener(BROWSE, open); }, []);
  const webPage = usePage(active);
  useEffect(() => pageInFront(active), [active]);
  const hideTerminal = () => {
    const had = !!document.activeElement?.closest("[data-term], #tz-panel-term");
    if (termAt === "bottom") setTermOn(false); else setPanel(false);
    if (had) toBox();
  };
  const moveTerminal = (to: "side" | "bottom") => {
    setTermAt(to); localStorage.setItem(TERM_AT, to);
    setTermOn(to === "bottom"); setTermSeen(to === "bottom");
    if (to === "side") { clearRight(); setPanel(true); }
    setPanelTab(to === "side" ? "term" : "work");
  };
  /** The Subagents tab, on one's detail or the list (`id` null): the panel opens on it where it is shut; the keyboard
   * goes to the detail's Back (a click asked for it, `focus`). */
  const openSubs = (id: string | null) => {
    setSubOpen({ tid: active, id, focus: true });
    showPanel("subs");
  };
  const dismissNow = useRef(dismissSheet);
  dismissNow.current = dismissSheet;
  // Remember whether the panel was visibly open beside the conversation. A layout effect consumes that memory before
  // paint when the window crosses into the overlay width, so the same open panel reappears as the sheet rather than
  // shutting for a frame; a kept choice at launch or a conversation switch still starts the sheet shut.
  const dockedOpen = useRef(false);
  useEffect(() => { if (!col.over) dockedOpen.current = panelOpen; }, [col.over, panelOpen]);
  useLayoutEffect(() => {
    if (!col.over) return;
    if (dockedOpen.current) setPanelAsked(true);
    else setPanelAsked(false);
    dockedOpen.current = false;
  }, [active, col.over]);
  // a click on one of the composer's numbers: the panel open at Stats over its scope (Stats.tsx `openStats`), the number
  // the focus goes back to
  const [statsAsk, setStatsAsk] = useState<{ scope: "turn" | "all"; n: number }>({ scope: "all", n: 0 });
  useEffect(() => {
    const open = (e: Event) => {
      const { scope, from } = (e as CustomEvent<{ scope: "turn" | "all"; from: HTMLElement }>).detail;
      clearing.current();
      opener.current = from;
      setPanel(true);
      setPanelTab("work");
      setStatsAsk((a) => ({ scope, n: a.n + 1 }));
    };
    window.addEventListener("tazuna-stats", open);
    return () => window.removeEventListener("tazuna-stats", open);
  }, [active]);
  const clearing = useRef(clearRight);
  clearing.current = clearRight;
  /** A message of yours from anywhere but the box (review comments, the work panel, the pull request, "send to agent"): to
   * the agent, and during a reply it waits in the window's queue as the box's do (it jumped ahead of them, and Stop did not
   * bring it back) */
  const say = (text: string, agent = true) => post(text, agent);
  /** To the conversation on screen: behind its reply while one runs; with its core gone, once that is back. */
  const post = (text: string, agent = false, draft?: SendDraft) => {
    window.dispatchEvent(new Event("tazuna-sent")); // (the transcript goes to its end)
    if ((error && view) || resuming) { hold(active, text, agent, draft); goOn(active); return; }
    if (busy) { hold(active, text, agent, draft); return; }
    const tid = active;
    deliver(tid, text, { agent, draft }).catch((e) => { restoreDraft(tid, draft ?? { text }); notSent(e); });
  };
  const notSent = (e: unknown) => { console.error(e); toast("Not sent. Your message is back in the box.", { kind: "error", key: "send" }); };
  /** The box's model picker (it opens once no reply runs). */
  const chooseModel = () => window.dispatchEvent(new Event(PICK_MODEL));
  // the palette's actions that have a place of their own too (the model picker, the where-it-runs menu: design review 14)
  const worktreeNew = () => { core.worktreeNew(null).catch(() => {}); };
  // the start page's "a new branch from main": which branch, by folder, until its first message goes; that message waits for
  // the worktree and is the first one there
  const [startFrom, setStartFrom] = useState<Record<string, StartBranch>>({}), firstThere = useRef<{ tid: string; folder: string; from: StartBranch; draft: SendDraft; text: string; mode?: string; dirs: string[] } | null>(null);
  /** No worktree after all: what was written is back in its box, to be sent again or elsewhere. */
  const backFromThere = () => {
    const f = firstThere.current;
    firstThere.current = null;
    if (!f) return;
    setStartFrom((m) => ({ ...m, [f.folder]: f.from }));
    restoreDraft(f.tid, f.draft);
  };
  const backFromThereNow = useRef(backFromThere);
  backFromThereNow.current = backFromThere;
  useEffect(() => {
    if (!inTauri) return;
    const off = core.onExit((tid) => { if (firstThere.current?.tid === tid) { backFromThereNow.current(); setWt(null); } });
    return () => { off.then((f) => f()); };
  }, []);
  // the folder menu's Add folder… (the native picker, as Open folder's) and its folders' ×; the core refuses what is too wide
  const addFolder = () => { core.pickFolder().then((p) => p && core.addDir(p)).catch(() => {}); };
  const removeFolder = (p: string) => { core.addDir(p, true).catch(() => {}); };
  const tryModels = (models: ModelChoice[] = []) => { core.models().catch(() => {}); setBestOf(models); };
  const work: Work = {
    files: changedFiles(view),
    branch: pr?.headRefName ?? pr?.branch, base: pr?.baseRefName,
    checks: checksOf(view),
    pr: pr ?? null, folder,
    review: inTauri && folder ? (path?: string) => setReviewing({ scope: "uncommitted", path }) : undefined,
    openPr: inTauri && folderHere ? () => setShowPr(true) : undefined,
    commit: inTauri && folderHere ? () => toCommit() : undefined, newPr: inTauri && folderHere ? () => toCommit("branch") : undefined,
    ask: inTauri ? (text) => say(text) : undefined,
    view, active, statsAsk, openSub: (id) => openSubs(id),
  };
  // the tab's count, live: the files the finished turns changed and those the running reply has edited so far (it said
  // "Changes 0" while the fold said "Edited main.rs": a turn's changes come from git when it ends)
  // (a folder whose pull request reply has an empty branch is not a git repository; gh missing says nothing either way)
  const changes = changedCount(view, folder && bare(folder), work.files.map((f) => f.path), !(pr && pr.branch === "" && !pr.headRefName));
  // worktrees (src/worktree.rs): a new conversation in a worktree of this project; its setup script runs on the user's word
  const [wt, setWt] = useState<{ /** the branch one is being made from, for a first message */ making?: string; from?: StartBranch; ask?: boolean; script?: string; id?: string; error?: string; remove?: { path: string; dirty?: string } } | null>(null);
  const [wtNotes, setWtNotes] = useState<Record<string, string>>({});
  /** the folders whose checks are left alone for now ("Not now"): asked again the next time tazuna starts */
  const [uncheckedLater, setUncheckedLater] = useState<string[]>([]);
  const inWorktree = !!folderHere && isWorktree(folderHere);
  // best-of-N (components/BestOf.tsx): the lanes of one task, and the models still waiting for their worktree (made one
  // after another by the conversation they were started from)
  // (null: shut; else the models it opens with, from the picker's pins)
  const [bestOf, setBestOf] = useState<ModelChoice[] | null>(null);
  const [lanes, setLanes] = useState<Lanes | null>(null);
  const [showLanes, setShowLanes] = useState(false);
  const lanesRef = useRef(lanes);
  lanesRef.current = lanes;
  const laneQueue = useRef<ModelChoice[]>([]);
  // each worktree's event handled once (React's development mode listens twice)
  const seenWorktrees = useRef(new Set<string>());
  const startLanes = (task: string, models: ModelChoice[]) => {
    setLanes({ task, origin: active, lanes: models.map((model) => ({ model })) });
    laneQueue.current = [...models];
    core.opIn(active, { op: "worktree_new", run_setup: false }).catch(() => {});
    setShowLanes(true);
  };
  const keepLane = (keep: Lane) => {
    const ls = lanesRef.current;
    if (!ls) return;
    const via = threadsRef.current.some((t) => t.tid === ls.origin) ? ls.origin : keep.tid!;
    for (const l of ls.lanes) if (l !== keep && l.path) core.opIn(via, { op: "worktree_remove", path: l.path, force: true }).catch(() => {});
    setLanes(null); setShowLanes(false);
    if (keep.tid) show(keep.tid);
  };
  useEffect(() => {
    if (!inTauri) return;
    const offs = [
      core.onWorktree((w) => {
        if (w.ask_setup) { setWt({ ask: true, script: w.script, id: w.id, from: w.from ? { name: w.from, far: w.far } : undefined }); return; }
        if (w.error || !w.path) {
          // a lane's worktree failed: the lanes not started yet are dropped
          if (laneQueue.current.length) { laneQueue.current = []; setLanes((ls) => ls && { ...ls, lanes: ls.lanes.filter((l) => l.tid) }); }
          setWt({ error: w.error ?? "no worktree made" });
          backFromThereNow.current();
          return;
        }
        setWt(null);
        const parts = [`Branch ${w.branch}`, `ports ${w.port}-${(w.port ?? 0) + 9} (TAZUNA_PORT)`, w.copied?.length ? `copied ${w.copied.join(", ")}` : "no local files to copy"];
        if (w.setup) parts.push(w.setup.ok ? "setup ran" : `setup failed: ${w.setup.tail.split("\n").slice(-2).join(" ")}`);
        if (w.setup_skipped) parts.push(w.setup_skipped);
        setWtNotes((m) => ({ ...m, [w.path!]: parts.join("; ") }));
        if (seenWorktrees.current.has(w.path)) return;
        seenWorktrees.current.add(w.path);
        const model = laneQueue.current.shift(), ls = lanesRef.current;
        if (model && ls) {
          // a lane: keepActive prevents open(lane2) from closing lane1 while its core is still booting (review 25, D5)
          open(w.path, undefined, { keepActive: true, busyStart: true, then: (tid) => {
            core.opIn(tid, { op: "model", model: model.model, url: model.url, key_env: model.key_env, ...(model.effort ? { effort: model.effort } : {}) }).catch(() => {});
            core.modeIn(tid, "auto").catch(() => {});
            core.sendIn(tid, ls.task).catch(() => {});
            setLanes((cur) => cur && { ...cur, lanes: cur.lanes.map((l) => (l.model === model ? { ...l, path: w.path, tid } : l)) });
          } });
          if (laneQueue.current.length) core.opIn(ls.origin, { op: "worktree_new", run_setup: false }).catch(() => {});
          return;
        }
        const first = firstThere.current;
        firstThere.current = null;
        open(w.path, undefined, first ? { then: (tid) => {
          // (as it was set on the start page: what it may do, and the folders added. Its model is the project's pick)
          if (first.mode) core.modeIn(tid, first.mode).catch(() => {});
          for (const path of first.dirs) core.opIn(tid, { op: "add_dir", path }).catch(() => {});
          deliver(tid, first.text, { draft: first.draft }).catch((e) => { restoreDraft(tid, first.draft); notSent(e); });
        } } : {});
      }),
      core.onWorktreeRemoved((r) => {
        if (r.error) { setWt({ remove: { path: r.path, dirty: r.error } }); return; }
        setWt(null);
        // (the one on screen among them: another takes its place, as where one is closed by hand. The window was left with none,
        // on a start page whose box sent nowhere and lost what was typed)
        const gone = threadsRef.current.filter((t) => t.folder === r.path), here = gone.some((t) => t.tid === core.now()), next = threadsRef.current.find((t) => t.folder !== r.path);
        for (const t of gone) close(t.tid);
        if (here) { if (next) show(next.tid); else open(null); }
        forget(r.path);
      }),
    ];
    return () => offs.forEach((p) => p.then((off) => off()));
  }, []);
  const threadsRef = useRef(threads);
  threadsRef.current = threads;
  // /create's question, and what creating behaviour made in each conversation (the core's "creation" lines)
  const [createAsk, setCreateAsk] = useState<string | null>(null);
  const [creations, setCreations] = useState<Record<string, { state: string; dir?: string }>>({});
  useEffect(() => { if (!inTauri) return; const off = core.onCreation((c, tid) => setCreations((m) => ({ ...m, [tid]: c }))); return () => { off.then((f) => f()); }; }, []);
  // A subagent's own conversation beside this one (the terminal's ctrl-b): opened from its step or from the row that says
  // it is working in the background, by the call that started it. Asked for when opened and, while it runs, every 1.5 s.
  // ponytail: the whole of it each time; only what is new once a long agent's makes the window slow
  const [agent, setAgent] = useState<{ tid: string; call: string } | null>(null);
  const [agentViews, setAgentViews] = useState<Record<string, View>>({});
  // (a sheet read from its transcript comes as its blocks from the first that changed: `from`)
  useEffect(() => {
    if (!inTauri) return;
    const off = core.onAgent((a, tid) => setAgentViews((m) => {
      const v = mergeAgent(m[a.call], a.view);
      if (!v) { core.agentIn(tid, a.call).catch(() => {}); return m; }
      return { ...m, [a.call]: v };
    }));
    return () => { off.then((f) => f()); };
  }, []);
  useEffect(() => {
    const open = (e: Event) => setAgent({ tid: active, call: String((e as CustomEvent).detail) });
    window.addEventListener("tazuna-agent", open);
    return () => window.removeEventListener("tazuna-agent", open);
  }, [active]);
  const tasks = view?.tasks ?? [], subs = view?.subagents ?? [];
  meetSubs(subs);
  /** The header's side chat button: a new one, the one put aside back, or the one in front aside (one with nothing in it shuts). */
  const pressSide = () => {
    if (!sideChat) openSide(active);
    else if (!side || agentHere) { setAgent(null); showSide(); }
    else if (sideChat.draft?.text.trim() || busyView(sideChat.view) || (sideChat.view && viewMessages(sideChat.view).length)) putAside();
    else sideCloseRequest.current?.();
  };
  const agentHere = agent?.tid === active ? agent : null, agentTask = agentHere ? tasks.find((t) => t.calls.includes(agentHere.call)) : undefined;
  const agentSub = agentHere ? subs.find((s) => s.calls.includes(agentHere.call)) : undefined;
  // a subagent's detail in the Subagents tab (design review 15: in the tab, with Back), per conversation: opened from the
  // pill's popover, a row of the tab, or its Watch or Open in the transcript (Transcript's `onSub`); `focus` until shown
  const [subOpen, setSubOpen] = useState<{ tid: string; id: string | null; focus?: boolean }>({ tid: "", id: null });
  const subHere = subOpen.tid === active ? subOpen.id : null;
  useEffect(() => { if (subOpen.focus) setSubOpen((o) => ({ ...o, focus: false })); }, [subOpen.focus]);
  // each subagent whole as its detail asked the core for it (the view lists them short), by conversation and id
  const [subFull, setSubFull] = useState<Record<string, Record<string, SubFull>>>({});
  useEffect(() => {
    if (!inTauri) return;
    const off = core.onSub((m, tid) => setSubFull((all) => {
      const merged = mergeSub(all[tid]?.[m.id], m.sub);
      if (!merged) { core.subIn(tid, m.id, 0).catch(() => {}); return all; }
      return { ...all, [tid]: { ...all[tid], [m.id]: merged } };
    }));
    return () => { off.then((f) => f()); };
  }, []);
  // where the column beside the sheet would leave too little text, the panel floats over the conversation (`col.over`):
  // Esc (after any menu open over it: `escFor`), a click outside it, the tab, its button or ⌘\ shut it. Focus goes into it
  // and back to what had it. Both listeners in the capture phase: Tauri's drag regions stop a press at the document.
  const floating = panelOpen && col.over && !side && !agentHere && !reviewing && !auto;
  // a question about the page while the panel floats over the conversation: the panel goes, or it covers the question (which
  // shows a picture of the place then, and a way back to the page). To sign in the page is what is needed: it stays.
  const pageAsk = view?.asking?.page && view.asking.page.kind !== "login" ? view.asking.id ?? view.asking.what : null;
  useEffect(() => { if (pageAsk && floating && panelTab === "web") togglePanel(); }, [pageAsk]);
  // the pull request where it can be seen: its checks asked for again each half minute while some run, and when the window
  // comes back to the front ("3 running" stood there until the next reply; one opened on GitHub was not there). Not while it
  // is out of sight
  const prSeen = inTauri && !!folder && !!view && (showPr || (panelOpen && panelTab === "work" && !side && !agentHere && !reviewing));
  const prRuns = prSeen && pr?.state === "OPEN" && prChecks(pr).some((c) => c.state === "running");
  useEffect(() => {
    if (!prSeen || !pr) return;
    const again = () => { if (!document.hidden && Date.now() - (prAsked.current[active] ?? 0) >= 29_000) askPr(active); };
    const t = prRuns ? setInterval(again, 30_000) : 0;
    addEventListener("focus", again);
    return () => { clearInterval(t); removeEventListener("focus", again); };
  }, [prSeen, prRuns, active, !!pr]);
  const popRef = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!floating) return;
    const before = opener.current ?? (document.activeElement as HTMLElement | null);
    const pop = popRef.current;
    (pop?.querySelector<HTMLElement>(FOCUSABLE) ?? pop)?.focus({ preventScroll: true });
    const key = (e: KeyboardEvent) => {
      // Esc in the terminal is the shell's (vim, less); on a session tab asking whether to close, it takes the question back
      if (e.key !== "Escape" || (e.target as Element).closest?.(".xterm, [data-esc-own]") || escFor({ menu: !!document.querySelector(MENUS), over: true }) !== "panel") return;
      e.stopPropagation(); dismissNow.current();
    };
    // (a menu opened in it is drawn outside of it: the press on its item shut the panel, and nothing was picked, 2026-12-28)
    const away = (e: MouseEvent) => { if (!(e.target as Element).closest?.("[data-panel], [role=menu]")) dismissNow.current(); };
    // A timeline jump reveals the conversation, not a target left under this floating panel. The docked rail stays put.
    const jump = (e: Event) => { const i = Number((e as CustomEvent).detail); if (Number.isInteger(i) && i >= 0) dismissNow.current(); };
    window.addEventListener("keydown", key, true); window.addEventListener("mousedown", away, true);
    window.addEventListener("tazuna-jump", jump);
    return () => {
      window.removeEventListener("keydown", key, true); window.removeEventListener("mousedown", away, true);
      window.removeEventListener("tazuna-jump", jump);
      const now = document.activeElement;
      if (before?.isConnected && (!now || now === document.body || pop?.contains(now))) before.focus({ preventScroll: true });
    };
  }, [floating]);
  // a subagent with no task of its own (one that ran inside the reply) runs as long as its step does
  const agentStep = agentHere && (view?.blocks.find((b) => b.kind === "tool" && b.id === agentHere.call) as { running?: boolean; input?: Record<string, unknown> | null } | undefined);
  const agentRunning = agentSub ? agentSub.status === "running" : agentTask ? agentTask.running : !!agentStep?.running;
  useEffect(() => {
    if (!agentHere) return;
    const ask = () => { core.agentIn(agentHere.tid, agentHere.call).catch(() => {}); };
    ask();
    if (!agentRunning) return;
    const t = setInterval(ask, 1500);
    return () => clearInterval(t);
  }, [agentHere?.call, agentHere?.tid, agentRunning]);
  // what `/` and `@` complete to in each conversation, asked when one is first typed there
  const [complete, setComplete] = useState<Record<string, Completions>>({});
  useEffect(() => { if (!inTauri) return; const off = core.onComplete((c, tid) => setComplete((m) => ({ ...m, [tid]: c }))); return () => { off.then((f) => f()); }; }, []);
  /** A command, skill or tool: a new conversation in this folder makes it (src/create.rs), checked by the core. */
  const createBehaviour = (ask: string) => open(folder, undefined, { busyStart: true, then: (tid) => { core.createIn(tid, ask).catch(() => {}); } });
  const creation = creations[active];
  /** A message with what was picked on the page for it, which is taken off the box then. */
  const taking = (text: string) => { if (!webPage.picks.length || text.startsWith("/")) return text; void browser.unpick(active, ""); return withPicks(text, webPage.picks); };
  /** A message on its way: /create, a creator conversation's first, an edit from an earlier message, or a plain one. */
  const sendNow = (typed: string, draft: SendDraft) => {
    const text = taking(typed);
    // /create: part of the window (a panel or plugin) or something tazuna does (a command, skill or tool): asked first
    if (text.startsWith("/create ")) {
      if (far) { setDraft({ text, append: true, n: Date.now() }); toast("Commands, tools and panels are made in a chat on this computer", { key: "far-create" }); return; }
      setCreateAsk(text.slice(8).trim()); return;
    }
    if (!busy && creator === "edit" && !view?.blocks.some(went)) { post(creatorMessage(text, true), true, draft); return; }
    // to a new branch in a folder of its own: made first, then it goes there (`onWorktree`)
    const from = fresh && branches?.from;
    if (from) {
      firstThere.current = { tid: active, folder: branches.folder, from, text, draft, mode: view?.mode, dirs: view?.add_dirs ?? [] };
      branches.onFrom(null);
      setWt({ making: from.name });
      core.worktreeNew(null, undefined, from).catch((e) => { setWt(null); backFromThere(); notSent(e); });
      return;
    }
    if (busy || !editing) { post(text, false, draft); return; }
    const { cp, keep } = editing, tid = active;
    setEditing(null);
    window.dispatchEvent(new Event("tazuna-sent"));
    core.rewind(cp, keep).then(() => deliver(tid, text, { draft, prompts: null })).catch((e) => { restoreDraft(tid, draft); notSent(e); });
  };
  const refused = refusedIn(active, view);
  // why the queue does not go on by itself
  const onHold = error ? "tazuna stopped" : !busyView(view) && failedLast(view) ? "the last reply failed" : undefined;
  // (one sent before the core's first view stands in it from the start: its box was empty, and nothing said it went. One the
  // core has not answered in a moment does too; not at once, for a message it refuses is back in the box sooner, and not a
  // command, which may add no message at all. One that waited its turn in sight stays there: it was gone until the core
  // answered)
  const onItsWay = inTauri ? flying.filter((f) => !view || !f.text.startsWith("/")) : [], late = useAfter(onItsWay.length > 0, view ? 150 : 0, active);
  const onWay = onItsWay.filter((f) => !view || late || f.seen).map((f) => ({ role: "user" as const, text: f.text }));
  // (one whose data cannot be read says so in its own place, the transcript's: it took the window along)
  let own: Message[] = view || inTauri ? [] : demo.messages, unread: unknown;
  if (view) try { own = viewMessages(view, refused); } catch (e) { unread = e; }
  const messages: Message[] = [...own, ...onWay, ...held.map((text) => ({ role: "user" as const, text, queued: true, held: true, hold: onHold }))];
  // a conversation the agent looked up (components/Earlier.tsx), opened at the message it was about. It is named as the tool
  // names it; one that stands in no list is asked for by its ID (lib/chats.tsx). Also one found by ⌘K's search inside messages
  const byId = useAsked();
  const [lookBack, setLookBack] = useState<(OpenEarlier & { id?: string; at: number }) | null>(null);
  useEffect(() => {
    const on = (e: Event) => setLookBack({ ...(e as CustomEvent<OpenEarlier>).detail, at: Date.now() });
    window.addEventListener(OPEN_EARLIER, on);
    return () => window.removeEventListener(OPEN_EARLIER, on);
  }, []);
  useEffect(() => {
    if (!lookBack) return;
    if (lookBack.id == null) {
      const hit = Object.entries(sessions).flatMap(([dir, rows]) => rows.map((r) => ({ dir, id: r.id, handle: r.handle }))).find((r) => r.handle === lookBack.handle) ?? pinned.find((r) => r.handle === lookBack.handle) ?? byId.found.get(lookBack.handle);
      if (hit) { open(hit.dir === home ? null : hit.dir, hit.id); setLookBack({ ...lookBack, id: hit.id }); return; }
      const gone = () => { setLookBack(null); toast("That conversation is not on this computer any more", { kind: "error" }); };
      if (byId.none.has(lookBack.handle)) { gone(); return; }
      ask([lookBack.handle]);
      const t = setTimeout(gone, 4000);
      return () => clearTimeout(t);
    }
    // (gone elsewhere meanwhile: it does not jump the next time it is opened)
    if (Date.now() - lookBack.at > 15_000) { setLookBack(null); return; }
    if (!view?.blocks.length || !(threads.find((t) => t.tid === active)?.resume === lookBack.id || sessionIds(view).includes(lookBack.id))) return;
    const at = lookBack.n ? messageAt(messages, lookBack.n, lookBack.asked) : -1;
    if (at >= 0) window.dispatchEvent(new CustomEvent("tazuna-jump", { detail: at }));
    setLookBack(null);
  }, [lookBack, sessions, pinned, byId, active, messages.length]);
  /** Stop: the reply ends, and what waited behind it goes back into the box (it went to the agent at once). */
  // your Stop or Send now, until the reply ends: "Stopping…" at once, not only once the core's view says so (a stop of
  // 8.7 s looked like clicks that did nothing, 2026-12-12)
  const [stopAsked, setStopAsked] = useState<string | null>(null);
  const sendHeldHere = (text: string) => { if (busy) setStopAsked(active); sendHeldNow(active, text); };
  const stop = () => {
    setStopAsked(active); core.interrupt().catch(() => {});
    // (the model it was to go on with is not in the box any more, nor "Going on with" under the reply)
    if (noSwap(active)) { setShownPick(null); window.dispatchEvent(new Event(SWAP_OFF)); }
    const q = unhold(active); if (q.length) setDraft({ text: q.join("\n\n"), n: Date.now(), append: true });
  };
  // the core did not start: its reason and a way to try again, no conversation (until desktop 0.1.77 the demo's title,
  // plan and cost filled the window around a small red line)
  const failed = inTauri && !view && !!error;
  // the plan's windows are the account's: the newest reading of any open conversation, not the one on screen (a resumed
  // conversation showed its own days-old reading, design review 5)
  const planView = threads.map((t) => t.view).filter((v) => v?.limits).sort((a, b) => (b!.limits_at ?? 0) - (a!.limits_at ?? 0))[0];
  // every account's reading for the status bar (claude's own /usage: the CLI for a few seconds, no model call). Asked
  // for when something may have moved it, not by the clock (until desktop 0.1.89 at the start and every 15 minutes: the
  // bar stood still through a long reply, and read on while nothing ran): at the start, when a reply ends, when the
  // window comes back after a while (other programs spend the same plan), every 15 minutes while a reply runs, from the
  // usage page and from the bar's button. Idle, nothing. Between readings the plan's 5 hours and week come from the
  // conversations themselves (withLive).
  const [accounts, setAccounts] = useState<Accounts | null>(null);
  // when the reading came, and whether one is on its way (it gives up waiting after 45 s: the core may not answer)
  const [acct, setAcct] = useState<{ at?: number; busy: boolean }>({ busy: false });
  const creditsAt = useRef(0);
  useEffect(() => {
    if (!inTauri) return;
    // a full reading asked before the last change of tracking keeps that change's credits (it read the old choice)
    const off = core.onAccounts((a) => { setAccounts((old) => (old && creditsAt.current > askedAt.current ? { ...a, credits: old.credits, untracked: old.untracked } : a)); setAcct({ at: Date.now(), busy: false }); });
    // the plan comes first, about a second in: the bar has it then, the other accounts as they were until theirs come
    const offPlan = core.onAccountsPlan((p) => { setAccounts((a) => ({ credits: [], omniroute: [], ...a, ...p })); setAcct({ at: Date.now(), busy: false }); });
    // the credits alone after a change of tracking (Settings › Providers, Usage), merged the same way
    const offCredits = core.onAccountsCredits((c) => { creditsAt.current = Date.now(); setAccounts((a) => ({ plan: null, plan_notes: [], omniroute: [], ...a, ...c })); });
    return () => { off.then((f) => f()); offPlan.then((f) => f()); offCredits.then((f) => f()); };
  }, []);
  const askedAt = useRef(0);
  /** `auto`: one the window asks for by itself, at most once a minute. */
  const readAccounts = (auto = false) => {
    if (!inTauri || (auto && Date.now() - askedAt.current < 60_000)) return;
    askedAt.current = Date.now();
    setAcct((a) => ({ ...a, busy: true }));
    core.accounts().catch(() => setAcct((a) => ({ ...a, busy: false })));
    setTimeout(() => setAcct((a) => (a.busy ? { ...a, busy: false } : a)), 45_000);
  };
  const haveView = up;
  useEffect(() => { if (haveView) readAccounts(); }, [haveView]);
  // the replies running now, in any open conversation: one fewer is a reply that ended
  const working = threads.filter((t) => busyView(t.view)).length, workedBefore = useRef(0);
  useEffect(() => { if (working < workedBefore.current) readAccounts(true); workedBefore.current = working; }, [working]);
  useEffect(() => {
    if (!working) return;
    const t = setInterval(() => readAccounts(true), 15 * 60_000);
    return () => clearInterval(t);
  }, [working > 0]);
  useEffect(() => {
    const back = () => { if (Date.now() - askedAt.current > 3 * 60_000) readAccounts(true); };
    window.addEventListener("focus", back);
    return () => window.removeEventListener("focus", back);
  }, []);
  // which providers the user tracks and how (Settings › Providers, Usage; core usage sources): the bar and the usage page
  // leave the others out, and the console reader reads the ones tracked by their console
  const [sources, setSources] = useState<UsageSource[] | null>(null);
  useEffect(() => {
    if (!inTauri) return;
    const off = core.onUsageSources((s) => { if (s) setSources(s); });
    return () => { off.then((f) => f()); };
  }, []);
  useEffect(() => { if (haveView) core.usageSources().catch(() => {}); }, [haveView]);
  // the console reader (D4): each provider tracked by its console read in a hidden window at most every 15 minutes while the
  // app runs, and when the usage page opens; one at a time (the shell skips one with no extractor, no page to read or no
  // sign-in: its store never made, or forgotten; main.rs refresh_page); a
  // reading that came, or a sign-in page, is a new accounts reading. None while no provider is tracked that way.
  const consoleAt = useRef<Record<string, number>>({}), consoleBusy = useRef(false);
  const readConsoles = async () => {
    if (!inTauri || !sources || consoleBusy.current) return;
    const due = dueConsoles(sources, consoleAt.current);
    if (!due.length) return;
    consoleBusy.current = true;
    let news = false;
    for (const p of due) {
      consoleAt.current[p] = Date.now();
      news = (await core.consoleRefresh(p).catch(() => "skipped")) !== "skipped" || news;
    }
    consoleBusy.current = false;
    if (news) readAccounts();
  };
  useEffect(() => {
    if (!sources?.some((s) => s.track.on && s.track.method === "console")) return;
    readConsoles();
    const t = setInterval(readConsoles, 15 * 60_000);
    return () => clearInterval(t);
  }, [sources]);
  useEffect(() => { if (overlay === "usage") readConsoles(); }, [overlay]);
  const accountsNow = trackedOnly(withLive(accounts, acct.at, planView), sources);
  // when the numbers on screen were read: the full reading, or a conversation's newer one
  const readAt = withLive(accounts, acct.at, planView) === accounts ? acct.at : (planView!.limits_at ?? 0) * 1000;
  const usage = { ...(view ? viewUsage(view) : inTauri ? NO_USAGE : demo.usage),
    ...(planView?.limits ? { plan5h: Math.round(planView.limits[0]), planWeek: Math.round(planView.limits[1]), plan5hReset: resetIn(planView.limits_reset) } : {}) };
  const accts = accountItems(accountsNow, { plan5h: usage.plan5h, planWeek: usage.planWeek, resetAt: planView?.limits_reset, balance: view?.balance });
  const hereAccts = accountOf(accts, models?.choices.find((c) => c.current), view?.model ?? "");
  const busy = busyView(view);
  useEffect(() => { if (!busy) setStopAsked(null); }, [busy, active]);
  const stopping = busy && (!!view?.stopping || stopAsked === active);
  // when the reply now running began, less the time questions held it: from every view of its conversation, so the fold's
  // "Working 12 s" is right across a switch to another conversation and back (`clockOf`, lib/fromView.ts)
  const since = busy ? sinceOf(active) : undefined;
  // its output so far, on its Working row (design review 13, D1)
  const liveOut = busy ? replyOut(view) : 0;
  const session = view
    ? { model: mine?.choice?.model ?? (starts ? starts.model ?? "" : view.model || "default"), effort: mine?.effort ?? mine?.choice?.effort ?? (starts ? starts.model ? starts.effort ?? "" : "" : view.effort || ""), mode: view.mode, branch: "", changed: 0, lastCost: lastCost(view), blind: view.blind }
    : inTauri ? { model: comingRow?.model ?? starts?.model ?? "", effort: (starts?.model && starts.effort) || "", mode: "", branch: "", changed: 0, lastCost: 0 } : demo.session;
  // (the folder on screen too: it can be off the list)
  const folderNamed = useMemo(() => folderNames(projects), [projects]),
    farNamed = useMemo(() => new Map((pcs?.list ?? []).map((c) => [c.id, folderNames(c.folders)])), [pcs]),
    placeName = (dir: string) => (farHome(dir) ? "chat" : (farNamed.get(farOf(dir) ?? "") ?? folderNamed).get(dir)?.place ?? base(dir));
  // every chat of the lists by its ID (lib/chats.tsx), a removed one too, and those asked for: words of yours or of the agent's
  // name it
  const chats = useMemo(() => {
    const all = new Map<string, ChatRef>(), add = (dir: string, rows: SessionRow[]) => { for (const r of rows) if (r.handle && !all.has(r.handle)) {
      const far = farOf(dir), w = age(r.last_at);
      all.set(r.handle, { handle: r.handle, id: r.id, title: titles(r).title, place: dir === home || farHome(dir) ? "" : placeName(dir), when: /^\d+[mhd]$/.test(w) ? `${w} ago` : w, pc: far ? pcs?.list.find((c) => c.id === far)?.name : undefined });
    } };
    for (const [dir, rows] of Object.entries(sessions)) add(dir, rows);
    for (const r of pinned) add(r.dir, [r]);
    for (const [dir, rows] of Object.entries(removed)) add(dir, rows);
    for (const r of byId.found.values()) add(r.dir, [r]);
    return all;
  }, [sessions, pinned, removed, byId, folderNamed, farNamed, home]);
  KNOWN.chats = chats;
  // the other computer the conversation on screen is on: named in its header, on its questions and where nothing can be sent
  // (one that is not linked any more is still named by what it was, while its conversation is on screen)
  const pcWas = useRef<Computer | null>(null), pcHere = farOf(folder) ? pcs?.list.find((c) => !c.here && c.id === farOf(folder)) ?? (pcWas.current?.id === farOf(folder) ? { ...pcWas.current!, may: "off" as const, on: false } : null) : null;
  useEffect(() => { if (pcHere) pcWas.current = pcHere; });
  // what the Browser and the Terminal tab need of it (before it is known, it is as one out of reach: nothing of this computer's
  // stands in its place)
  const onPc = useMemo<Pc | undefined>(() => (!far ? undefined : !pcHere ? { id: far, name: "that computer", full: "That computer", windows: false, off: true, may: "off", term: "no" }
    : { id: far, name: shortName(pcHere.name), full: pcHere.name, windows: /^windows/i.test(pcHere.system), off: away(pcHere), may: pcHere.may === "write" || pcHere.may === "read" ? pcHere.may : "off", term: pcHere.term ?? "old", note: pcHere.term_note }), [far, pcHere]);
  const made = useMemo(() => (onPc ? pagesMade(view?.blocks) : []), [onPc, view?.blocks]);
  /** A page of that computer's, by what was clicked or typed: a file, a port, an address there. False: it is none of its. */
  const openPc = (typed: string): boolean => {
    const what = thereOf(typed);
    if (what) openAt(what);
    return !!what;
  };
  const openAt = (what: NonNullable<ReturnType<typeof thereOf>>, outside?: boolean) => {
    const tid = active;
    if (onPc && folder) core.farPage(onPc.id, "file" in what ? { dir: folder, file: what.file } : what).then((url) => (outside ? core.openLink(url) : browser.go(tid, url))).catch((e) => toast(String(e).replace(/^Error:\s*/, ""), { kind: "error", key: "far-page" }));
  };
  /** One of them by its address here, once more: that lets one browser in, and may be gone since. */
  const againPc = (url: string, outside?: boolean) => {
    const at = farSaid(url), u = new URL(url);
    if (at) openAt(at.page.server ? { server: at.page.server, path: u.pathname + u.search + u.hash } : { file: at.whole + at.after }, outside);
  };
  openThere.current = (file) => { browse.current(); openAt({ file }); };
  // a link its agent wrote, or a program in its terminal: what is on that computer comes from there, the rest is the web's
  linkThere.current = (url, outside) => {
    const what = thereOf(url);
    if (!outside) browse.current();
    if (what) openAt(what, outside); else if (outside) void core.openLink(url).catch(() => {}); else void browser.go(active, url);
  };
  // the same for one followed on a page of its: "localhost" there is that computer too, not this one
  const strayed = onPc ? strays(webPage.url) : null;
  useEffect(() => { if (strayed) openAt(strayed); }, [active, strayed && webPage.url]);
  const termAsk = useMemo(() => ({ onAsk: () => void core.computers({ do: "term", id: far! }).catch(() => {}), onLeave: () => void core.computers({ do: "term_leave", id: far! }).catch(() => {}) }), [far]);
  const pcPanel = onPc && { far: { pc: onPc, made, open: openPc, again: againPc }, term: termAsk };
  const farPages = useMemo(() => (onPc ? { name: onPc.name, made, open: (path: string) => openThere.current(path), link: (url: string, outside: boolean) => linkThere.current(url, outside) } : null), [onPc?.name, made]);
  // a page of its shown here follows what changes there: once a step that may have written a file is done, and when the computer
  // is back in reach
  const wrote = onPc ? view?.blocks.filter((b) => b.kind === "tool" && !b.running && !isBrowser(b.name)).length ?? 0 : 0, wroteWas = useRef({ tid: "", n: 0, off: false });
  useEffect(() => {
    const was = wroteWas.current; wroteWas.current = { tid: active, n: wrote, off: !!onPc?.off };
    const at = farPage(webPage.url);
    if (!onPc || onPc.off || !at || was.tid !== active) return;
    if (was.off) { if (webPage.failed) againPc(webPage.url); else void browser.reload(active); }
    else if (wrote > was.n && at.root) core.farChanged(at).then((yes) => { if (yes) void browser.reload(active); }, () => {});
  }, [active, wrote, onPc?.off]);
  const pcShut = pcHere && (away(pcHere) || pcHere.may !== "write"),
    // (a computer that went out of reach in the middle of a reply left a step without an end)
    wasBusy = !!pcHere && away(pcHere) && !!view?.blocks.length && view.blocks.at(-1)!.kind !== "done";
  const place = inTauri ? (folder && !farHome(folder) ? placeName(folder) : "Chat") : "api-gateway";
  const actions = (): Action[] => {
    const a: Action[] = [
      { id: "new", group: "Start", label: "New chat", keys: "⌘N", run: () => open(null) },
      { id: "folder", group: "Start", label: "Open folder…", keys: "⌘O", run: pick },
      { id: "automations", group: "Start", label: "Automations", hint: "messages that send themselves", keywords: "schedule cron timer later repeat every day recurring", run: () => openAuto() },
      ...(autos?.list ?? []).map((a) => ({ id: `au:${a.id}`, group: "Automations", label: a.name, hint: whenWords(a.when), keywords: "automation schedule", run: () => openAuto({ id: a.id }) })),
      ...projects.map((p) => ({ id: `p:${p}`, group: "Folders", label: placeName(p), hint: tilde(p, home), keywords: "open project folder", run: () => open(p) })),
      ...[...(home ? (sessions[home] ?? []).map((r) => [r, null] as const) : []), ...projects.flatMap((p) => (sessions[p] ?? []).map((r) => [r, p] as const))].sort(([a], [b]) => b.last_at - a.last_at)
        .map(([r, dir]) => ({ id: `s:${r.id}`, group: "Conversations", label: titles(r).title, hint: dir ? placeName(dir) : "chat", keywords: `resume continue ${r.first}`, code: r.handle, run: () => open(dir, r.id) })),
      ...(pcs?.list ?? []).filter(opens).flatMap((c) => [c.home, ...c.folders].flatMap((d) => (sessions[d] ?? []).map((r) => [r, d] as const)).sort(([a], [b]) => b.last_at - a.last_at)
        .map(([r, d]) => ({ id: `s:${r.id}`, group: `On ${shortName(c.name)}`, label: titles(r).title, hint: placeName(d), keywords: `resume continue ${r.first}`, unavailable: !away(c) || c.kept.includes(r.id) ? undefined : `${shortName(c.name)} is offline`, run: () => open(d, r.id) }))),
    ];
    if (busy) a.unshift({ id: "stop", group: "This conversation", label: "Stop the reply", keys: "Esc", run: stop });
    const undo = view?.changes?.find((c) => c.can_undo);
    if (undo && !busy) a.push({ id: "undo", group: "This conversation", label: `Undo the last turn's changes`, hint: `${undo.files.length} file${undo.files.length === 1 ? "" : "s"}`, run: () => core.undo(undo.turn) });
    if (view && folderHere) a.push({ id: "worktree", group: "This project", label: "New conversation in a worktree", hint: "a branch and folder of its own", keywords: "worktree branch parallel", run: worktreeNew },
      { id: "pr", group: "This project", label: "Pull request: checks and reviews", keywords: "pr github gh checks ci", run: () => setShowPr(true) },
      { id: "best-of", group: "This project", label: "Try on several models…", hint: "one task, a worktree each, compared", keywords: "best of n compare lanes models parallel",
        run: tryModels });
    if (lanes) a.push({ id: "lanes", group: "This project", label: "Compare the lanes", hint: `${lanes.lanes.length} models`, keywords: "best of n lanes", run: () => setShowLanes(true) });
    if (inWorktree) a.push({ id: "worktree-remove", group: "This project", label: "Remove this worktree", hint: "its branch stays", run: () => setWt({ remove: { path: folder! } }) });
    if (view?.session_id && !side && !far) a.push({ id: "side", group: "This conversation", label: sideChat ? "Show the side chat" : "Side chat", hint: "ask about it; nothing goes back", keywords: "btw aside question fork", run: () => pressSide() });
    if (idHere) a.push({ id: "copy-id", group: "This conversation", label: "Copy this chat's ID", hint: "to name it in another chat", keywords: "reference link share id", run: copyIdHere });
    if (side) a.push({ id: "side-close", group: "This conversation", label: "Close the side chat", run: () => sideCloseRequest.current?.() });
    if (view && folder) a.push(
      { id: "review-uncommitted", group: "Review", label: "Review uncommitted changes", keys: "⌃⇧G", keywords: "diff stage revert hunk", run: () => setReviewing({ scope: "uncommitted" }) },
      { id: "review-branch", group: "Review", label: "Review the branch against its base", keywords: "diff pr", run: () => setReviewing({ scope: "branch" }) },
      ...(far ? [] : [{ id: "commit", group: "Review", label: "Commit…", hint: "what changed here", keywords: "git save push stage", run: () => toCommit() }]),
      ...(far || pr?.number && pr.state === "OPEN" ? [] : [{ id: "pr-new", group: "Review", label: "Open a pull request…", hint: "from this branch", keywords: "pr github push merge request new", run: () => toCommit("branch") }]));
    if (view) {
      // each mode with what it does (the palette listed bare "auto, ask, edits", review 3); a plain chat's too (its
      // hand-offs ask, see ModePill)
      a.push(...MODES.filter(([m]) => !far || m !== "full").map(([m, about]) => ({ id: `m:${m}`, group: "Permission mode", label: capital(m), hint: m === view.mode ? `${about} (now)` : about, keywords: `mode permission ${m}`, run: () => core.setMode(m) })));
      const cur = models?.choices.find((c) => c.current);
      a.push(...(cur?.efforts ?? []).map((e) => ({ id: `e:${e}`, group: "Effort", label: capital(e), hint: e === view.effort ? "current" : undefined, keywords: "effort thinking", run: () => pickEffort(e) })));
      a.push(...(models?.choices ?? []).filter((c) => !c.why_not).map((c) => ({ id: `mo:${c.model}|${c.url}|${c.key_env}|${c.label}`, group: "Model", label: modelLabel(c.model), hint: c.current ? "current" : unDot(c.place ?? ""), keywords: `model ${c.provider}`, run: () => pickModel(c) })));
    }
    if (!far) a.push({ id: "create-behaviour", group: "Creator mode", label: "Make a command, skill or tool…", hint: "/create what it should do", keywords: "skill command mcp tool creator",
        run: () => setDraft({ text: "/create ", n: Date.now() }) });
    if (!far) a.push({ id: "create-panel", group: "Creator mode", label: "Create a panel…", hint: "/create what it should show", keywords: "widget creator customize",
        run: () => setDraft({ text: "/create ", n: Date.now() }) });
    a.push(...userWidgets.map((w) => ({ id: `edit-panel:${w.id}`, group: "Creator mode", label: `Change the panel "${w.title}"`, keywords: "widget edit", run: () => editPanel(w.id) })));
    void paletteTick;
    a.push(...pluginActions().map((p) => ({ id: p.id, group: "Plugins", label: p.label, hint: p.hint, run: p.run })));
    a.push({ id: "sidebar", group: "Window", label: slim ? "All conversations" : noSide ? "Show the sidebar" : "Hide the sidebar", keys: "⌘B", keywords: "conversations list left column", run: () => foldSide() },
      ...([{ id: "terminal", group: "Window", label: termOpen ? "Hide the terminal" : "Open the terminal", keys: "⌘J", hint: onPc ? `on ${onPc.name}` : undefined, keywords: "shell console command line", run: () => act("terminal") },
      { id: "terminal-at", group: "Window", label: termAt === "bottom" ? "Terminal in the work panel" : "Terminal under the conversation", keywords: "shell console move dock side bottom", run: () => { askTerminal(keyOf(folder)); moveTerminal(termAt === "bottom" ? "side" : "bottom"); } },
      { id: "browser", group: "Window", label: "Open the browser", keys: "⌘⇧B", keywords: "web page site localhost internet url address", run: openBrowser }]),
      { id: "panel", group: "Window", label: panelOpen ? "Close the work panel" : "Open the work panel", keys: "⌘\\", keywords: "right column changes checks stats", run: () => act("panel") });
    a.push({ id: "update", group: "Window", label: "Check for updates", keywords: "upgrade version new", run: () => checkUpdate(true) });
    a.push({ id: "usage", group: "Window", label: "Usage: cost by day and model, cache, plan", keys: "⌘⇧U", keywords: "spend money tokens stats", run: () => setTimeout(() => setOverlay("usage")) });
    a.push({ id: "theme", group: "Window", label: "Light or dark", keys: "⌘⇧L", run: flipTheme },
      { id: "keys", group: "Window", label: "Keyboard shortcuts", keys: "⌘/", run: () => setTimeout(() => setOverlay("shortcuts")) },
      { id: "settings", group: "Window", label: "Settings: provider keys, data policy, router", keys: "⌘,", run: () => setTimeout(() => setOverlay("settings")) },
      { id: "setup", group: "Window", label: "Set up tazuna", hint: "what is set, what is left", keywords: "welcome first run onboarding", run: () => setTimeout(() => setOverlay("setup")) });
    // the accents beside light and dark (design review 13, D2), last in their group: found by "accent" or a colour's name
    const accent = accentNow();
    a.push(...ACCENTS.map((n) => ({ id: `accent:${n}`, group: "Window", label: `Accent: ${n}`, hint: n === accent ? "now" : undefined, keywords: "accent colour color theme", run: () => look(ACCENT, n) })));
    return inTauri ? a : a.map((action) => ["theme", "keys"].includes(action.id) || action.id.startsWith("accent:") ? action : { ...action, unavailable: "Available in the desktop app" });
  };
  // a new conversation before its first message: the start screen, with the composer in its middle (design review 2,
  // prototype mockups/v3.html)
  // Not while a saved conversation's messages are on their way: the start screen showed for a moment before them, each
  // time one was opened (the user, 2026-11-20: "quickly flashes the main new chat page")
  // (a message the core refused, gone from the conversation, does not count)
  // It is there from the window's first frame, before its core's first view (half a second to two with an empty middle and
  // the box at the foot, then the start page: review 55)
  const soon = inTauri && !view && !resuming && !failed && !busyStart;
  const fresh = (soon || (inTauri && !!view && !unread && !busy && !view.asking && !resuming)) && !editing && !messages.some((m) => m.role === "user");
  // Claude unable to run here (not installed, or signed out) and a new conversation on it with nothing sent: it starts on
  // the best free model that runs instead, said under the box (review 16: a fresh install with a free key started on Opus
  // 5.5, and its first message failed). Not kept as the kind's start model: once Claude runs, new conversations go back to
  // the router's pick.
  // an undo the core took, with a way back (review 16: Undo was one click with no Redo): a snackbar with Redo, beside the
  // card's own Redo (the card may be scrolled away); only once the view says it is undone (a refused undo says why itself)
  const undoneSeen = useRef<{ tid: string; turns: Set<number> }>({ tid: "", turns: new Set() }), undoToast = useRef<number | null>(null);
  useEffect(() => {
    const now = new Set((view?.changes ?? []).filter((c) => c.undone).map((c) => c.turn)), seen = undoneSeen.current;
    if (seen.tid === active) {
      const fresh = (view?.changes ?? []).find((c) => c.undone && c.can_redo && !seen.turns.has(c.turn));
      // (the files edited, as the card counts them: not what a build or test run wrote,
      // nor one left alone, as another conversation may have written it)
      const back = fresh?.files.filter((f) => !f.shared) ?? [], left = (fresh?.files.length ?? 0) - back.length, n = back.filter((f) => !generated(f.path)).length || back.length;
      if (fresh) undoToast.current = toast(`Undone: ${n} file${n === 1 ? "" : "s"} back as before that turn${left ? `, ${left} left alone` : ""}`, { key: "undo",
        action: { label: "Redo", run: () => { core.redo(fresh.turn).catch(() => {}); } } });
    }
    // redone (from the card or the snackbar): the snackbar goes with it
    if (seen.tid === active && undoToast.current != null && [...seen.turns].some((t) => !now.has(t))) { dismiss(undoToast.current); undoToast.current = null; }
    undoneSeen.current = { tid: active, turns: now };
  }, [view?.changes, active]);
  const autoPicked = useRef(new Set<string>());
  const [startedOn, setStartedOn] = useState<{ tid: string; model: string; label: string; free: boolean; why: string } | null>(null);
  // said until a message has gone on that model once (review 20: it stood under every new conversation's box for good)
  useEffect(() => { if (startedOn && startedOn.tid === active && !fresh && view?.model === startedOn.model) localStorage.setItem(STARTED_SEEN, "1"); }, [fresh, active, startedOn, view?.model]);
  useEffect(() => {
    // (an earlier conversation keeps the model it ran on, also when Claude is out)
    const settled = (bills?: string) => { picksDone.current.add(active); firstPicks.current[active]?.(bills); };
    if (farOf(folder) || !(fresh || firstPicks.current[active]) || !view || !models || !claude || autoPicked.current.has(active) || threads.find((t) => t.tid === active)?.resume) return;
    const why = claude.claude === null ? "Claude Code isn't installed" : claude.claude_login === false ? "Claude isn't signed in" : "";
    if (!why || choice?.url || !/^(claude-)?(opus|sonnet|haiku|fable)/.test(view.model)) return settled();
    // the one last picked for this kind of conversation, or for the other (this core started before it was known that Claude
    // is out); then a server of your own, a free one, any with a key
    const left = startModel(folder), runs = models.choices.filter((c) => !c.why_not && c.url);
    const top = (all: ModelChoice[]) => [...all].sort((a, b) => (parseFloat(b.bench ?? "") || 0) - (parseFloat(a.bench ?? "") || 0))[0];
    const mine = left?.url ? runs.find((c) => c.model === left.model && c.url === left.url && (c.key_env ?? null) === (left.key_env ?? null)) : undefined;
    const best = mine ?? top(runs.filter((c) => c.model_server)) ?? top(runs.filter(isFree)) ?? top(runs);
    if (!best) return settled();
    autoPicked.current.add(active);
    const label = modelLabel(best.model);
    // (a message goes along to it; one that bills is seen first, unless you said yes to it before)
    const was = localStorage.getItem(paidKeyOf(best)), bills = routeLine(best, view, null, [])?.paid && (!was || dearer(was, best.price)) ? label : undefined;
    core.setModelIn(active, best, (mine && left?.effort) || undefined).then(() => {
      // (drawn before it counts as settled: a message sent in between went out as if nothing had been picked, unasked)
      flushSync(() => {
        setShownPick({ tid: active, at: Date.now(), choice: best });
        setStartedOn({ tid: active, model: best.model, label, free: isFree(best) && !/\bfree\b/i.test(label), why });
      });
      settled(bills);
    }).catch(() => settled());
  }, [fresh, view?.model, models, claude, active]);
  // the subagents: the pill's batch (since your last message) and the tab's body (every one of the conversation)
  const batch = batchOf(view, refused);
  // one ground for the whole window; the rail where the sidebar is folded, the card where there is room for it beside the column
  const over = !!reviewing || !!auto;
  // what stands at the right on one ground, and how far the conversation gives way to it (`--shift-l`, `--shift-r`)
  // (under a whole page, Review or Automations, it is out of sight and as wide as it was: nothing of it is laid out anew)
  const put = !dock || col.over ? null : agentHere ? dockOf(440) : side ? dockOf(380) : panelOpen ? dock : null, piece = over ? null : put;
  // (`--haze-l`: how far its haze may reach towards the words, to 12 px beside them, where the picture is clear. It lay on their last letters)
  const beside = (d: { w: number; l: number; r: number }) => sheetW - d.w + 1 - (sbw ? sbw + 6 : 0) - Math.min((d.l + sheetW - d.r) / 2 + 350, sheetW - d.r - 28);
  const giveWay = (d: { w: number; l: number; r: number } | null) => { for (const [k, v] of [["--shift-l", d?.l], ["--shift-r", d?.r], ["--haze-l", d ? Math.round(Math.min(96, Math.max(0, beside(d) - 12))) : 96]] as const) document.documentElement.style.setProperty(k, `${v ?? 0}px`); };
  useLayoutEffect(() => giveWay(piece), [piece?.l, piece?.r, piece?.w, sheetW, sbw]);
  // (the rail's words, pointed at, would lie on the conversation's: it is a card over them then)
  const textAt = Math.max((piece?.l ?? 0) + 28, ((piece?.l ?? 0) + sheetW - (piece?.r ?? 0)) / 2 - 350) + free.l + 8, tight = slim && textAt < 332;
  // (a terminal as wide as the window ends what floats over it)
  const footWide = (termOpen && termAt === "bottom" && termWide) || undefined;
  // what stands at the right is not said at the message box too: the figures while Work shows them in its Stats, the subagents'
  // pill while the card or their own tab lists them
  const atRight = piece && !side && !agentHere ? panelTab : null, statsSeen = atRight === "work" && !!(view?.calls?.length || busy);
  const quietCard = quiet && batch.length > 0 && !narrow && !fresh && !failed && !!view && !panelOpen && !side && !agentHere && !over && width - (sideOn ? bar.w + free.l : 0) - 2 * sbw >= 1300;
  /** The subagents' pill over the message box: not while the right side lists them (on one ground folded, so that it can glide). */
  const pillAway = quietCard || atRight === "subs", pilled = batch.length > 0 && (quiet || !pillAway);
  // on the Claude plan, as the last turn that says so ran: a subagent's slip says "not billed" under its price
  const paidBy = [...(view?.blocks ?? [])].reverse().find((b) => b.kind === "done" && b.plan != null);
  const planned = paidBy?.kind === "done" && paidBy.plan === true;
  const subsTab = { busy: subs.some((s) => s.status === "running"), body: <Part name="The list of subagents"><Suspense fallback={null}><SubPart part="SubsTab" subs={subs} full={subFull[active] ?? {}} open={subHere}
    onOpen={(id: string | null) => setSubOpen({ tid: active, id, focus: !!id })} onRead={(id, from) => { core.subIn(active, id, from).catch(() => {}); }}
    onStop={(id) => { core.taskStopIn(active, id).catch(() => {}); }} onTranscript={(s) => setAgent({ tid: active, call: s.calls[0] })} plan={planned} cwd={view?.cwd} focus={subOpen.focus} /></Suspense></Part> };
  // the first message on screen, in the conversation it was seen in: its words are there, so the header needs no title
  const [topSeen, setTopSeen] = useState<string | null>(null), titled = !fresh && topSeen !== active;
  const freshError = fresh && view ? [...view.blocks].reverse().find((b) => b.kind === "notice" && b.error) : undefined;
  // a send that started nothing (a message claude could not take): its error beside the box, the message back in it (the
  // core's send_rejected), on the start page and in a conversation alike (design review 13); the start page shows any
  // other error there too, as before
  // ...until a message goes, or the model changes: it stood under the box after another model was picked (design review 14).
  // Each refusal keeps the model it came on; once another one is picked it is gone for good (null), back on that model too
  const refusedAt = inTauri && view && !busy && !view.asking && !resuming ? standingAt(view, refused) : -1;
  const shownOn = useRef<Record<string, string | null>>({}), modelNow = view?.model ?? "";
  const stands = (key: string) => {
    if (!(key in shownOn.current)) shownOn.current[key] = modelNow; else if (shownOn.current[key] !== modelNow) shownOn.current[key] = null;
    return shownOn.current[key] === modelNow;
  };
  // (both asked every time: the second, looked at only once the first was gone, stood on the model picked instead)
  const refusedNow = refusedAt >= 0 && stands(`${active}:r${refusedAt}`), errorNow = freshError?.kind === "notice" && stands(`${active}:f${view!.blocks.indexOf(freshError)}`);
  const refusal = refusedNow ? (view!.blocks[refusedAt] as { text: string }).text : errorNow ? freshError.text : undefined;
  // the start page's ledger reads the run log again when the page shows and when the day turns: yesterday's numbers stood
  // there overnight as "Today", and runs made in the terminal never came (design review 11)
  const [day, setDay] = useState(0);
  useEffect(() => { if (fresh && view) core.usage().catch(() => {}); }, [fresh, active, day, !!view]);
  useEffect(() => { const t = setTimeout(() => setDay((n) => n + 1), new Date().setHours(24, 0, 1, 0) - Date.now()); return () => clearTimeout(t); }, [day]);
  // in a project, its own conversations; in a chat, everything by when it last ran
  const startRecent: StartItem[] = Object.entries(sessions).filter(([dir]) => (farHome(folder) ? farOf(dir) === pcHere?.id : folder ? dir === folder : !farOf(dir))).flatMap(([dir, rows]) => rows.filter((r) => !pcHere || !away(pcHere) || pcHere.kept.includes(r.id)).map((r) => ({ id: r.id, ...titles(r),
    place: dir === home ? "chat" : placeName(dir), dir: dir === home ? null : dir, at: r.last_at, unsent: waiting.includes(r.id) }))).sort((a, b) => b.at - a.at).slice(0, 3);
  // (until the lists are read, as they were the last time: they came in a moment after the page, and moved all of it up)
  const listsRead = !!Object.keys(sessions).length && (!folder || !!sessions[folder]);
  const recents = listsRead ? startRecent : lastRecents(folder);
  useEffect(() => { if (fresh && listsRead) keepRecents(folder, startRecent); });
  const branches: BranchPlace | undefined = inTauri && folderHere && branch ? { folder: folderHere, ready: !!view, name: placeName(folderHere), from: startFrom[folderHere] ?? null,
    working: Object.values(threads).filter((t) => t.tid !== active && t.folder === folderHere && keepsWorking(t.view)).length,
    onFrom: (b) => { setStartFrom(({ [folderHere]: _, ...m }) => (b ? { ...m, [folderHere]: b } : m)); if (b && view?.blocks.some((x) => x.kind === "prompt")) open(folderHere); },
    onSwitched: () => setGitDone((n) => n + 1), onOpen: (path) => open(path), onReview: () => setReviewing({ scope: "uncommitted" }) } : undefined;
  const where = pcHere ? { label: farHome(folder) ? "Chat" : placeName(folder!), folder: !farHome(folder), path: folder, pickFolder: undefined,
    choices: [{ label: "Chat", hint: `no folder, on ${shortName(pcHere.name)}`, path: pcHere.home as string | null }, ...pcHere.folders.slice(0, 6).map((p) => ({ label: placeName(p), hint: bare(p), path: p as string | null }))],
    pick: (path: string | null) => { if (path !== folder) open(path); }, worktree: undefined }
    : { label: folder ? placeName(folder) : "Chat", folder: !!folder, path: folder, branch, branches, pickFolder: pick,
    choices: [{ label: "Chat", hint: "No folder: a general question", path: null as string | null }, ...projects.slice(0, 6).map((p) => ({ label: placeName(p), hint: tilde(p, home), path: p as string | null }))],
    pick: (path: string | null) => { if (path !== folder) open(path); }, worktree: inTauri && view && folder ? worktreeNew : undefined };
  // the terminal's panels and switches, typed in the box (or taken from its `/` menu), open the window's own. Before, the
  // menu held only /create and /agent here, and a typed `/mcp` went on to the agent (the user, 2026-11-20).
  // it finds any conversation by its title, not only each folder's newest: all of them are asked for when it opens
  useEffect(() => { if (overlay === "palette" || overlay === "chats") setFull((f) => { const all = [home, ...projects].filter((d): d is string => !!d); return all.every((d) => f.includes(d)) ? f : all; }); }, [overlay, home, projects.length]);
  const settingsAt = (tab: string) => { localStorage.setItem(TAB, tab); setOverlay("settings"); };
  // the models for single jobs, as the settings last said them (the box and an automation offer what is picked)
  const [jobs, setJobs] = useState<Jobs | null>(null);
  useEffect(() => { if (!inTauri) return; const off = core.onSettings((s) => setJobs(s.jobs ?? null)), now = core.onJobs(setJobs), at = () => settingsAt(JOBS_TAB); window.addEventListener("tazuna-jobs", at); return () => { void off.then((f) => f()); void now.then((f) => f()); window.removeEventListener("tazuna-jobs", at); }; }, []);
  // (asked as a conversation opens, not only in Settings; one of another computer makes nothing here)
  useEffect(() => { if (inTauri && active && !far) core.askJobs().catch(() => {}); }, [active, !!far]);
  const find = (q: string) => { setPaletteQ(q); setOverlay("palette"); };
  // the ID of the chat on screen, once it is saved
  const idHere = view ? [...(sessions[folder ?? home ?? ""] ?? []), ...pinned].find((r) => [view.session_id, ...(view.earlier_sessions ?? [])].includes(r.id))?.handle : undefined;
  const copyIdHere = () => (idHere ? void copyId(idHere) : toast("This chat has no ID yet: it gets one with its first reply"));
  const windowCommands: Record<string, [string, (words?: string) => void]> = inTauri ? {
    new: ["A fresh conversation", () => open(folder)],
    id: ["Copy this chat's ID, to name it in another chat", copyIdHere],
    resume: ["Continue an earlier conversation", (words) => find(words ?? "resume")],
    mcp: ["Your MCP servers for every model", () => settingsAt("Tools & plugins")],
    login: ["Save a provider's API key", () => settingsAt("Providers")],
    data: ["Which providers may see your code", () => settingsAt("Privacy & spend")],
    route: ["Whether general questions may go to a chat", () => settingsAt("General")],
    recall: ["Whether the agent may look up earlier conversations", () => settingsAt("General")],
    "keep-warm": ["Whether Claude's cache is kept while you are away", () => settingsAt("General")],
    firecrawl: ["Whether Firecrawl reads pages that block tazuna", () => settingsAt("Privacy & spend")],
    "pause-at-limit": ["Whether Claude pauses at 99% of the plan and goes on after the reset", () => settingsAt("General")],
    subagents: ["Which models help with a big job, and when", () => settingsAt("Subagents")],
    phone: ["Your conversations on your phone", () => settingsAt("Phone")],
    usage: ["Cost by day and model, cache, plan", () => setOverlay("usage")],
    keys: ["All keyboard shortcuts", () => setOverlay("shortcuts")],
    ...(folder ? {
      diff: ["Review the uncommitted changes", () => setReviewing({ scope: "uncommitted" })],
      hook: ["A command of yours after each turn that changed files", () => settingsAt("General")],
    } satisfies Record<string, [string, () => void]> : {}),
  } : {};
  const modelRestore = view?.model_restore;
  /** Compact (the strip's or the status bar's): /compact to the core as it is, never through the box's ways (an
   * edit's rewind, a refusal put back in the draft); none while an earlier message is being edited */
  const compact = inTauri && !modelRestore && !editing ? () => core.send("/compact") : undefined;
  work.compact = compact;
  // the project's earlier conversations for the box's `@` (a summary of the one picked goes with the message, core recap.rs),
  // not the one on screen
  const here = new Set([view?.session_id, ...(view?.earlier_sessions ?? [])].filter(Boolean));
  const earlierHere = inTauri ? (sessions[folder ?? home ?? ""] ?? []).filter((r) => !here.has(r.id))
    .map((r) => { const w = age(r.last_at); return { id: r.id, title: titles(r).title, ago: /^\d+[mhd]$/.test(w) ? `${w} ago` : w }; }) : undefined;
  // this conversation's messages that wait for their time, over its box
  const laterHere = view?.session_id ? (autos?.list ?? []).filter((a) => a.on && a.talk?.id === view.session_id) : [];
  const sendLater = (text: string, when: When | null | "repeat") => {
    const talk = view?.session_id && view.blocks.length ? { id: view.session_id, title: given ?? titleOf(withTitles(asked(view, refusedIn(active, view))[0], chats)) } : null;
    const on = models?.choices.find((c) => c.current);
    const d: Draft = { name: nameFrom(text), prompt: text, dir: folder, url: on?.url ?? null, key_env: on?.key_env ?? null, talk: when === "repeat" ? null : talk, when: when === "repeat" ? { kind: "weekday", time: "09:00" } : when ?? whenOf("once"), only_if: null, may: mayOf(session.mode, folder), model: session.model, effort: session.effort };
    if (when === null || when === "repeat") { openAuto({ draft: d, talk }); return; }
    core.automationSave(null, d, true).then(([id]) => { if (!talk || d.may === "read") toast(`Goes ${when.kind === "reset" ? "when your 5-hour limit resets" : whenWords(when).replace("Once, ", "")}. It ${MAYS.find(([m]) => m === d.may)![1]}`, { key: "auto", action: { label: "Change", run: () => openAuto({ id }) } }); })
      .catch((e) => { setDraft({ text, append: true, n: Date.now() }); couldNot("save it for later")(e); });
  };
  /** A run's conversation, in the folder it worked in (a copy's own). */
  const openRun = (a: Automation, r: AutoRun) => { if (r.unread) core.automationRead(a.id, r.id).catch(() => {}); setAuto(null); open(r.dir ?? a.dir, r.session!); };
  // a run that ended while the window was open: a word at its edge, or the system's when you are elsewhere (closed: the run says it itself)
  const autoTold = useRef<Set<string> | null>(null);
  autoNews.current = (list) => {
    const ended = list.list.flatMap((a) => a.runs.filter((r) => r.unread && (r.how === "done" || r.how === "failed")).map((r) => ({ a, r }))), told = autoTold.current;
    autoTold.current = new Set([...(told ?? []), ...ended.map((e) => e.r.id)]);
    for (const { a, r } of told ? ended.filter((e) => !told.has(e.r.id)) : []) {
      if (!document.hasFocus()) core.notify(a.name, r.line).catch(() => {});
      else if (!auto) toast(`${a.name}: ${r.line}`, { key: `auto-${r.id}`, kind: r.how === "failed" ? "error" : undefined, action: r.session ? { label: "Open", run: () => openRun(a, r) } : { label: "Show", run: () => openAuto({ id: a.id }) } });
    }
  };
  // closing the window ends what runs in it, and the shell asks here first while something does (components/Leave.tsx): now,
  // once the replies are done ("wait"), or not at all
  const allTerms = useAllTerms(), commits = useAtWork();
  const going: Going[] = inTauri ? [...goingIn(), ...atWork(allTerms, onWindows).map((x) => ({ key: `term ${x.id}`, name: x.running || "Terminal", state: "command" as const, place: x.key ? placeName(x.key) : "home folder" })),
    ...commits.map((c) => ({ key: `git ${c.key}`, name: STEPS[c.step], state: "step" as const, ends: ENDS[c.step], place: placeName(threads.find((t) => t.tid === c.key)?.folder ?? "") }))] : [];
  const goingNow = useRef(going);
  goingNow.current = going;
  // (`ends_`: what comes to its end by itself, a reply or a git step; a command in a terminal, a server say, may never)
  const [leaving, setLeaving] = useState<"ask" | "wait" | null>(null), goes = going.length > 0, ends_ = going.filter((g) => g.state !== "command"), asks_ = going.filter((g) => g.state === "asking").length;
  const until = ends_.every((g) => g.state !== "step") ? (ends_.length === 1 ? "the reply is" : `the ${ends_.length} replies are`) : ends_.length === 1 ? `${ends_[0].ends} is` : "all of it is";
  useEffect(() => { if (inTauri) core.busy(goes).catch(() => {}); }, [goes]);
  useEffect(() => {
    if (!inTauri) return;
    const off = core.onLeaving(() => { const some = goingNow.current.length > 0; core.leave(!some).catch(() => {}); if (some) setLeaving("ask"); });
    return () => { off.then((f) => f()); };
  }, []);
  useEffect(() => {
    if (leaving !== "wait") { dismissKey("leaving"); return; }
    // (a moment after the last one: its record is written by then)
    if (!ends_.length) { const t = setTimeout(() => { core.leave(true).catch(() => {}); }, 1200); return () => clearTimeout(t); }
    const stay = () => setLeaving(null);
    toast(`tazuna closes when ${until} done${asks_ ? `. ${asks_ === ends_.length && asks_ === 1 ? "It waits" : asks_ === 1 ? "One waits" : `${asks_} wait`} for your answer` : ""}`, { key: "leaving", sticky: true, action: { label: "Keep it open", run: stay }, shut: stay });
  }, [leaving, until, ends_.length, asks_]);
  // a restart (an update, a newer Claude Code) waits for replies and git steps by itself; a command in a terminal would never
  // let it, so it is asked about (lib/update.ts)
  const commandsNow = () => goingNow.current.filter((g) => g.state === "command");
  const [restarting, setRestarting] = useState<((yes: boolean) => void) | null>(null);
  setCommands({ keys: () => commandsNow().map((g) => g.key), ask: () => new Promise((answer) => setRestarting(() => (yes: boolean) => { setRestarting(null); answer(yes); })) });
  /** ⌘W, what is on top first: the terminal's session with the keyboard in it, a menu or a dialog, a page over the conversation,
   * what stands beside it, the conversation (one at work goes on, its row says so), and from the start page the window. */
  const closeTop = () => {
    if (document.activeElement?.closest(".xterm, [role=tablist][aria-label=Terminals], #tz-term-panel")) { window.dispatchEvent(new Event("tazuna-term-close")); return; }
    if (leaving === "ask") return;
    // each of these shuts by its own Esc (a review's comment being written is kept, a side chat's question asked)
    const top = [...document.querySelectorAll<HTMLElement>(`${MENUS}, [role=alertdialog]:not(.tz-out)`)].pop() ?? (navOpen ? navDialog.current : null)
      ?? document.querySelector<HTMLElement>("section[aria-label='Review changes'], section[aria-label=Automations]");
    if (top) {
      if (navOpen) { setNavOpen(false); return; }
      const on = document.activeElement;
      (on && top.contains(on) ? on : top).dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }));
      return;
    }
    if (agentHere) { setAgent(null); return; }
    if (side) { sideCloseRequest.current?.(); return; }
    // (a saved one too that is still on its way, or could not start: the whole window went)
    if ((view && !fresh) || threads.find((t) => t.tid === active)?.resume) { open(folder); return; }
    import("@tauri-apps/api/window").then(({ getCurrentWindow }) => getCurrentWindow().close()).catch(() => {});
  };
  /** The sidebar's conversations in its order, for the keys that go through them (Sidebar.tsx `stopsOf`). */
  const goTo = (to: (list: ReturnType<typeof stopsOf>, at: number) => number) => {
    const list = stopsOf(standing(sideRows)), here = listedId(threads.find((t) => t.tid === active)), at = auto ? -1 : list.findIndex((x) => x.tid === active || (!!here && x.id === here));
    const x = list[to(list, at)];
    if (!x) return;
    setAuto(null);
    if (x.tid) show(x.tid); else if (x.t) open(x.t.project ?? null, x.t.id);
  };
  /** What an item of the Mac's menu bar or a key of the window does (main.rs `menu`, lib/keys.ts). Under a dialog the window
   * stays as it is. */
  const act = (id: string) => {
    // (a shortcut being recorded in Settings: its keys are its own, the menu bar's too)
    if (document.querySelector("[data-listens]")) return;
    const under = !!document.querySelector("[aria-modal=true]:not(.tz-out)");
    // (⌘B again shuts the window of all conversations)
    if (id === "sidebar" && overlay === "chats") { setOverlay(null); return; }
    if (under && /^(next|previous|sidebar|panel|terminal|review|\d)$/.test(id)) return;
    switch (id) {
      case "new-chat": newHere.current(); break;
      case "open-folder": pick(); break;
      case "palette": case "shortcuts": setOverlay((o) => (o === id ? null : id)); break;
      case "settings": case "usage": setOverlay(id); break;
      case "theme": flipTheme(); break;
      case "update": checkUpdate(true); break;
      case "find": window.dispatchEvent(new Event(FIND)); break;
      case "close": closeTop(); break;
      case "sidebar": foldSide(); break;
      case "panel": togglePanel(); break;
      case "browser": if (panelOpen && panelTab === "web" && !side && !agentHere) togglePanel(); else openBrowser(); break;
      case "close-page": if (panelOpen) togglePanel(); break;
      case "terminal": if (termOpen) hideTerminal(); else openTerminal(); break;
      case "review":
        if (reviewing) setReviewing(null);
        else if (folder && view) setReviewing({ scope: "uncommitted" });
        else toast("Review shows a project's changes: open a folder first", { key: "review" });
        break;
      case "next": goTo((list, at) => (at + 1) % list.length); break;
      case "previous": goTo((list, at) => (at <= 0 ? list.length - 1 : at - 1)); break;
      case "larger": case "smaller": case "actual": toast(`Text size: ${stepZoom(id === "larger" ? 1 : id === "smaller" ? -1 : 0)}`, { key: "zoom" }); break;
      case "guide": case "changes": case "issue": core.openLink(`https://github.com/suwandre/tazuna/${{ guide: "blob/main/docs/GUIDE.md", changes: "releases", issue: "issues/new" }[id]}`).catch(() => {}); break;
      default: if (/^\d$/.test(id)) goTo(() => Number(id) - 1);
    }
  };
  const actNow = useRef(act);
  actNow.current = act;
  useEffect(() => {
    if (!inTauri) return;
    // (without a menu bar it is a shortcut pressed in the browser's page: main's `window_key`)
    const off = core.onMenu((id) => actNow.current(id));
    // the keys the Mac's menu bar does not take before the page, and elsewhere all of them. In the terminal every one with
    // Ctrl but two is the shell's (Terminal.tsx `appKey`)
    const key = (e: KeyboardEvent) => {
      if (e.defaultPrevented || e.isComposing) return;
      const id = keyId(e, menuKeys, !!(e.target as Element | null)?.closest?.(".xterm"));
      if (id) { e.preventDefault(); actNow.current(id); }
    };
    // ⌘ (Ctrl elsewhere) held a moment: the first nine rows of the sidebar say their numbers
    const root = document.documentElement, which = menuKeys ? "Meta" : "Control";
    let t = 0;
    const quiet = () => { clearTimeout(t); delete root.dataset.keys; };
    const down = (e: KeyboardEvent) => {
      if (/^[1-9]$/.test(e.key) && root.dataset.keys !== undefined) return;
      if (e.key !== which) { quiet(); return; }
      if (!e.repeat) { clearTimeout(t); t = window.setTimeout(() => { root.dataset.keys = ""; }, 450); }
    };
    const offs: [string, EventListener, boolean][] = [["keydown", key as EventListener, false], ["keydown", down as EventListener, true], ["keyup", quiet, true], ["pointerdown", quiet, true], ["blur", quiet, false]];
    for (const [ev, f, c] of offs) window.addEventListener(ev, f, c);
    return () => { off?.then((f) => f()); for (const [ev, f, c] of offs) window.removeEventListener(ev, f, c); quiet(); };
  }, []);
  const page = fresh ? "start" : `view:${active}${resuming && !view ? ":soon" : ""}`, pageIn = useRef({ page: "", how: "" });
  if (pageIn.current.page !== page) pageIn.current = { page, how: fresh ? "" : pageIn.current.page === "start" ? "tz-come" : "tz-swap" };
  const composer = pcShut ? <ReadOnly c={pcHere} fresh={fresh} busy={wasBusy} onHere={() => open(null)} /> : (
        <Part key={active} name="The message box" note="What you wrote is kept."><Composer key={active} earlier={earlierHere} picks={webPage.picks} onUnpick={(id) => void browser.unpick(active, id)} readOnly={!inTauri} asking={!!view?.asking} sendBlocked={!!modelRestore} commands={windowCommands} where={fresh ? where : undefined} chat={inTauri && (!folder || farHome(folder))} noModel={noneRuns && claudeOut && !pcHere} draftKey={draftKey} session={session} threadCost={usage.threadCost} busy={busy} paused={!!view?.paused} stopping={stopping}
            onSendNow={inTauri ? (text, draft) => {
              if (asksPaid()) { setPaidAsk({ text, draft, now: true }); return; }
              const whole = taking(text); hold(active, whole); sendHeldHere(whole);
            } : undefined}
            onLater={inTauri && !far && !(fresh && branches?.from) ? (text, when) => sendLater(taking(text), when) : undefined} resetAt={(planView?.limits_reset ?? 0) * 1000 > Date.now() ? planView!.limits_reset! : undefined}
            onSend={inTauri ? (text, draft) => {
              if (asksPaid()) { setPaidAsk({ text, draft }); return; }
              sendNow(text, draft);
            } : undefined} cache={fresh ? null : cacheOf(view)}
            below={modelRestore ? (
              <div role="status" className={`text-[11.5px] ${modelRestore.waiting ? "text-muted" : "text-warn"}`}>
                {modelRestore.waiting ? `Restoring ${modelLabel(modelRestore.model)}…` : `Couldn’t restore ${modelLabel(modelRestore.model)}. Choose a model to send.`}
              </div>
            ) : !choice?.model_server && fresh && startedOn?.tid === active && view?.model === startedOn.model && !localStorage.getItem(STARTED_SEEN) ? (
              <div role="status" className="flex items-center text-[11.5px] text-faint">{startedOn.why}, so this starts on {startedOn.label}{startedOn.free ? " (free)" : ""}<Sep />
                <button onClick={chooseModel} className="font-medium text-accent-ink">Choose another</button></div>
            ) : claudeOut && refusal ? null : claudeOut ? (
              // a conversation on Claude while it is signed out: every message would fail (design review 12)
              // (with no other model either, a first start: all of the ways to one)
              <div className="flex items-center text-[11.5px] text-faint">{/* (the start page's sentence says that there is none) */noneRuns && !fresh ? "No model can run yet: " : ""}{claude?.claude === null ? "Claude Code isn't installed" : "Claude isn't signed in"}<Sep />
                {noneRuns ? <button onClick={() => setOverlay("setup")} className="font-medium text-accent-ink">Set up a model</button>
                  : <button onClick={() => { setKeyFocus("Claude"); settingsAt("Providers"); }} className="font-medium text-accent-ink">Settings → Providers</button>}</div>
            ) : line && (line.low || (ROUTE_LINE && (line.paid || line.plan))) && (
              <div className={`flex items-center gap-2 text-[11.5px] ${line.low ? "text-warn" : "text-faint"}`}>
                <span className="truncate" title="Where your next message goes and what it costs">→ {line.text}</span>
                {line.offer && <button onClick={() => pickModel(line.offer!)} className="font-medium text-accent-ink">Switch to {line.offer.label}</button>}
              </div>
            )}
            draft={draft} numbersTop={numbersAt === "above"}
            numbers={!fresh && view && (numbersAt === "under" || numbersAt === "above") ? <ConvNumbers view={view} choice={choice} busy={busy} turns={turnsOf(messages)} top={numbersAt === "above"} away={statsSeen}
              onCompact={compact} /> : resuming && !view && (numbersAt === "under" || numbersAt === "above") ? <NumbersSoon top={numbersAt === "above"} /> : null}
            above={paidAsk?.tid === active ? (
              <div className="mx-auto mb-2 flex max-w-[700px] items-center gap-3 rounded-lg border border-line-strong bg-card px-3.5 py-2 text-[12.5px] text-ink-2">
                <span className="flex-1">This goes to <span className="text-ink">{goesTo ? modelLabel(goesTo.model) : ""}</span> on {goesTo?.provider}, {paidUp ? <>which now costs <span className="text-ink">{priceOf(goesTo!.price) ? priceSaid(goesTo!.price) : "what each call states"}</span>, up from {price(paidWas!)}</> : <>a paid API{line?.est != null ? `: about ${usd(line.est)} a message` : ""}</>}. Paid spend stops at your cap per 24 hours (Settings).</span>
                <button onClick={() => {
                  localStorage.setItem(paidKey, goesTo?.price ?? "1");
                  const ask = paidAsk;
                  setPaidAsk(null);
                  if (ask.now) { hold(active, ask.text); sendHeldHere(ask.text); } else sendNow(ask.text, ask.draft);
                }} className={accentButton}>{paidAsk.now ? "Send now" : "Send"}</button>
                <button onClick={() => { setDraft({ ...paidAsk.draft, append: true, n: Date.now() }); setPaidAsk(null); }} className={quietButton}>Cancel</button>
              </div>
            ) : editing ? (
              <div className="mx-auto mb-2 flex max-w-[700px] items-center gap-3 rounded-lg border border-line-strong bg-card px-3.5 py-2 text-[12.5px] text-ink-2">
                <span className="flex-1">Editing an earlier message: sending it goes back to before it, and the messages after it leave the conversation. <span className="text-faint">Esc cancels.</span>
                  {editing.files > 0 && <div className="-mx-2 mt-1"><CheckRow on={editing.keep} onChange={() => setEditing({ ...editing, keep: !editing.keep })}><span className="text-ink">Also put back the {editing.files} file{editing.files === 1 ? "" : "s"} tazuna changed since</span></CheckRow></div>}</span>
                <button onClick={() => { setEditing(null); setDraft({ text: "", n: Date.now() }); }} className={quietButton}>Cancel</button>
              </div>
            ) : refusal && <Refusal text={refusal} onModel={chooseModel} onSetup={noneRuns ? () => setOverlay("setup") : undefined} />} onStop={stop}
            models={shownModels} onModels={inTauri ? () => core.models() : undefined}
            onRefreshModelList={inTauri ? (p?: string) => { core.refreshModelList(p).catch(() => {}); } : undefined}
            onModelServers={inTauri ? () => setManageServers(true) : undefined}
            onPickModel={inTauri ? pickModel : undefined} onPickEffort={inTauri ? pickEffort : undefined}
            onAddKey={inTauri ? (p) => { setKeyFocus(p); settingsAt("Providers"); } : undefined}
            onMode={inTauri ? (m) => core.setMode(m) : undefined}
            onPickFiles={inTauri ? core.pickFiles : undefined} onPasteImage={inTauri ? core.pasteImage : undefined} onCopiedFiles={inTauri ? core.copiedFiles : undefined} onDrop={inTauri ? core.onDrop : undefined}
            onPasteClipboardImage={inTauri && navigator.userAgent.includes("Linux") ? core.pasteClipboardImage : undefined}
            complete={complete[active] ?? null} onComplete={inTauri ? () => { core.complete().catch(() => {}); } : undefined}
            onImage={inTauri ? (p) => core.imageData(p, folderHere ?? undefined) : undefined} onBestOf={inTauri && view && folderHere ? tryModels : undefined} /></Part>
  );
  const data = widgetData(view);
  // the header: the short title, then the first message in full where it is longer (variant A of mockups/v6.html)
  // (a message the core refused and gave back is no title)
  const firstAsked = titleFrom(withTitles(asked(view, refused)[0], chats));
  const given = nameOf(threads.find((t) => t.tid === active));
  // (the whole first sentence: cut at 60 characters, the rest after the dash began mid-phrase, "(day, topic,… — exercise),
  // then…", review 16; the header's own ellipsis cuts it where the room ends)
  // (one on its way for the first time: as its row has it; one of no list, from a search, by what is going on)
  const title = given || (view ? shortTitle(firstAsked, false, Infinity) || "New chat" : !inTauri ? "Retry test fails on CI" : failed ? "Could not start" : resuming ? shortTitle(titleFrom(comingRow?.first ?? ""), false, Infinity) || "Opening…" : "New chat");
  // after the title, only what it left out: "— Can you find out why and fix it?", not the title's words again; nothing where
  // that cannot be said (a title without the polite opening repeated the whole message, design review 12)
  // the sidebar's moves (2026-12-17, mockups/projects.html): a conversation to another folder or project, a folder's projects
  // made, renamed, moved and deleted. Each says where it went, with Undo; one open in its old folder opens in its new one
  const placeOf = (sp: Spot) => `${sp.dir === home ? "Chats" : placeName(sp.dir)}${sp.group ? ` › ${sp.group}` : ""}`;
  const cut = (t: string) => (t.length > 26 ? `${t.slice(0, 25).trimEnd()}…` : t);
  const couldNot = (what: string) => (e: unknown) => toast(`Could not ${what}: ${String(e).replace(/^Error:\s*/, "")}`, { kind: "error" });
  /** The open conversations among `ids` closed where they ran, the one on screen opened again in `dir` (a core works in the
   * folder it started in); false when one is still replying. */
  const rehome = (ids: string[], dir: string, check = false) => {
    const open_ = threads.filter((x) => { const id = listedId(x); return !!id && ids.includes(id); });
    if (check) return !open_.some((x) => busyView(x.view));
    for (const x of open_) { const was = x.tid === active, id = listedId(x)!; close(x.tid); if (was) open(dir === home ? null : dir, id); }
    return true;
  };
  const moveChat = (t: ListRow, to: Spot) => {
    const from = t.project ?? home;
    if (!from) return;
    if (to.dir !== from && !rehome([t.id], to.dir, true)) { toast(`“${cut(t.title)}” is replying: move it once it is done`, { kind: "error" }); return; }
    core.move([t.id], from, to.dir, to.group ?? null).then(() => {
      if (to.dir !== from) rehome([t.id], to.dir);
      refreshSessions();
      toast(`Moved “${cut(t.title)}” to ${placeOf(to)}`, { key: "moved", action: { label: "Undo", run: () => {
        core.move([t.id], to.dir, from, t.group ?? null).then(() => { if (to.dir !== from) rehome([t.id], from); refreshSessions(); }).catch(couldNot("undo"));
      } } });
    }).catch(couldNot("move it"));
  };
  const groupOp = (action: "add" | "rename" | "delete" | "move", dir: string, name: string, dest = "") => {
    const after = groups[dir]?.[(groups[dir] ?? []).indexOf(name) + 1] ?? "";
    const inIt = (sessions[dir] ?? []).filter((r) => r.project === name).map((r) => r.id);
    if (action === "move" && !rehome(inIt, dest, true)) { toast(`A conversation in “${cut(name)}” is replying: move it once it is done`, { kind: "error" }); return; }
    // (what it held, as the core says: the window's list has a place's newest 30, and Undo left the rest behind)
    core.project(action, dir, name, dest).then((held) => {
      if (action === "move") rehome(held, dest);
      refreshSessions();
      if (action === "add") toast(`Made “${cut(name)}”`, { kind: "ok", key: "moved" });
      if (action === "move") toast(`Moved “${cut(name)}” to ${placeOf({ dir: dest })}`, { key: "moved", action: { label: "Undo", run: () => {
        core.project("move", dest, name, dir).then((back) => { rehome(back, dir); refreshSessions(); }).catch(couldNot("undo"));
      } } });
      if (action === "delete") toast(`Deleted “${cut(name)}”${held.length ? `, its ${held.length === 1 ? "chat" : `${held.length} chats`} kept` : ""}`, { key: "moved", action: { label: "Undo", run: () => {
        core.project("add", dir, name, after).then(() => (held.length ? core.move(held, dir, dir, name) : [])).then(refreshSessions).catch(couldNot("undo"));
      } } });
    }).catch(couldNot(action === "add" ? "make the project" : `${action} “${cut(name)}”`));
  };
  // a new conversation started from a project's menu: filed there once its first reply is saved (it has no id before)
  const fileLater = useRef<Record<string, Spot>>({});
  useEffect(() => {
    for (const [tid, sp] of Object.entries(fileLater.current)) {
      const t = threads.find((x) => x.tid === tid), id = t && listedId(t);
      if (!t) { delete fileLater.current[tid]; continue; }
      if (!id || !(sessions[sp.dir] ?? []).some((r) => r.id === id)) continue;
      delete fileLater.current[tid];
      core.move([id], sp.dir, sp.dir, sp.group ?? null).then(refreshSessions).catch(couldNot("file it"));
    }
  }, [sessions]);
  // (a row whose box has words that never went, from the window before this one, says so)
  const newsOf = new Map(threads.flatMap((t) => { const id = news[t.tid] && listedId(t); return id ? [[id, news[t.tid]] as const] : []; }));
  // how many other conversations wait for you, for the narrow window's button: its list is out of sight there
  const waits = threads.filter((t) => t.tid !== active && (t.error || t.view?.asking)).length;
  const needYou = waits ? `${waits} need${waits === 1 ? "s" : ""} you` : "";
  // what is going on at a computer: the conversations open in this window, and the others it told of
  const farLive = (pcs?.live ?? []).filter((c) => !threads.some((t) => listedId(t) === c.id));
  const nowAt = (id: string | null) => {
    const all = [...threads.filter((t) => farOf(t.folder) === id).map((t) => (t.view?.asking ? "asking" : busyView(t.view) && !t.view?.paused ? "working" : "")), ...farLive.filter((c) => farOf(c.dir) === id).map((c) => c.state)];
    return { asking: all.filter((s) => s === "asking").length, working: all.filter((s) => s === "working").length };
  };
  // (its name goes on a row only where that is not the computer whose list this is)
  const pcName = (dir: string | null) => { const id = farOf(dir); return id === pcAt ? undefined : id === null ? THIS : pcs?.list.find((c) => c.id === id)?.name; };
  const farRows = (dir: string, place?: string) => listRows(sessions[dir], place, dir).map((r) => ({ ...r, shut: !!pc && away(pc) && !pc.kept.includes(r.id) }));
  const listRows = (...of: Parameters<typeof rowsOf>) => rowsOf(...of).map((r) => (waiting.includes(r.id) ? { ...r, unsent: true } : newsOf.has(r.id) ? { ...r, news: newsOf.get(r.id) } : r));
  // the sidebar's rows, and the same for the keys that go through them (`goTo`)
  const sideRows: Parameters<typeof standing>[0] = {
    chats: pc ? opens(pc) ? farRows(pc.home) : [] : inTauri ? listRows(home ? sessions[home] : undefined) : demo.chats,
    projects: pc ? (opens(pc) ? [...farNamed.get(pc.id) ?? []] : []).map(([p, f]) => ({ name: f.name, before: f.before, path: p, open: p === folder, threads: farRows(p, f.place), groups: [] }))
      : inTauri ? [...folderNamed].map(([p, f]) => ({ name: f.name, before: f.before, path: p, open: p === folder, threads: listRows(sessions[p], f.place, p), groups: groups[p] ?? [] })) : demo.projects,
    pinned: pc ? [] : inTauri ? pinned.flatMap((r) => listRows([r], r.dir === home ? undefined : placeName(r.dir), r.dir === home ? undefined : r.dir)) : undefined,
    // a question is shown whatever the list: it holds work up, on any computer
    open: inTauri ? [...threads.filter((t) => (farOf(t.folder) === pcAt || t.view?.asking) && (t.tid === active || asked(t.view, refusedIn(t.tid, t.view)).length)).map((t): SidebarOpen => ({ tid: t.tid, pc: pcName(t.folder), far: !!farOf(t.folder), id: listedId(t), model: t.view?.model, title: nameOf(t) ?? titleOf(withTitles(asked(t.view, refusedIn(t.tid, t.view))[0], chats)), place: t.folder ? placeName(t.folder) : "chat",
      state: t.error ? "stopped" : t.view?.asking ? "asking" : t.view?.paused ? "paused" : busyView(t.view) ? "working" : "idle", blank: !t.error && !asked(t.view, refusedIn(t.tid, t.view)).length })),
      ...farLive.filter((c) => farOf(c.dir) === pcAt || c.state === "asking").map((c): SidebarOpen => ({ tid: `far:${c.id}`, id: c.id, pc: pcName(c.dir), title: c.title, place: placeName(c.dir), state: c.state }))].sort((a, b) => Number(!!a.pc) - Number(!!b.pc)) : [],
    activeTid: active,
  };
  // a chat keeps its place in the rail for as long as it is open
  const railOrder = useRef<string[]>([]), placeIn = (tid: string) => { const at = railOrder.current.indexOf(tid); return at >= 0 ? at : railOrder.current.push(tid) - 1; };
  // the rail's: what runs, waits or ended unread, the one on screen, and the three used before it (the way back)
  const lastUsed = threads.filter((t) => t.tid !== active).sort((a, b) => b.used - a.used).slice(0, 3).map((t) => t.tid);
  const railChats: RailChat[] = (sideRows.open ?? []).filter((o) => !o.blank && (o.state !== "idle" || o.tid === active || news[o.tid] || lastUsed.includes(o.tid))).slice(0, 8)
    .sort((a, b) => placeIn(a.tid) - placeIn(b.tid))
    .map((o) => ({ key: o.tid, title: o.title, place: o.place ?? "Chat", state: o.state === "idle" && news[o.tid] && o.tid !== active ? "news" : o.state as RailChat["state"], active: o.tid === active && !auto, go: () => { setAuto(null); show(o.tid); } }));
  const sidebarOf = (win?: { onClose: () => void; onSearch: (q: string) => void }) => <AutomationsCtx.Provider value={{ open: inTauri ? () => openAuto() : undefined, shown: !!auto, unread: autos?.list.flatMap((a) => a.runs).filter((r) => r.unread).length, running: autos?.list.some((a) => a.runs[0]?.how === "running") }}><Part name={win ? "All conversations" : "The sidebar"} onClose={win?.onClose}><Sidebar win={win} home={home} active={auto ? "" : inTauri ? listedId(threads.find((t) => t.tid === active)) ?? folder ?? "" : "t1"}
    computers={pcs && pcs.list.length > 1 ? { list: pcs.list, at: pcAt, now: nowAt, onPick: setPcAt, onAsk: () => void core.computers({ do: "ask", id: pcAt! }).catch(() => {}), onLeave: () => void core.computers({ do: "leave", id: pcAt! }).catch(() => {}) } : undefined}
    chats={sideRows.chats} chatGroups={inTauri && home && !pc ? groups[home] ?? [] : []}
    onMove={inTauri && !pc ? moveChat : undefined} onGroup={inTauri && !pc ? groupOp : undefined}
    totals={inTauri ? totals : undefined} onMore={inTauri ? (dir) => setFull((f) => (f.includes(dir) ? f : [...f, dir])) : undefined}
    onNewChatIn={pc ? (!away(pc) && pc.may === "write" ? (dir) => open(dir) : undefined) : inTauri ? (dir, group) => open(dir === home ? null : dir, undefined, { then: (tid) => { fileLater.current[tid] = { dir, group }; } }) : undefined}
    // by name: when they were last used is what the days above are for, and a list that moved with every conversation opened
    // had to be read anew each time (review 32)
    projects={sideRows.projects} pinned={sideRows.pinned}
    onPin={inTauri && !pc ? (t, on) => { core.pin(t.id, t.project ?? home ?? "", on).then(() => { refreshSessions(); toast(on ? `Pinned “${cut(t.title)}”` : `Unpinned “${cut(t.title)}”`, { kind: "ok", key: "moved" }); }).catch(couldNot(on ? "pin it" : "unpin it")); } : undefined}
    onForget={inTauri && !pc ? (path) => { const i = projects.indexOf(path); forget(path); toast(`Took “${cut(placeName(path))}” off the list`, { key: "moved", action: { label: "Undo", run: () => unforget(path, i) } }); } : undefined}
    onNewChat={inTauri && (!pc || (!away(pc) && pc.may === "write")) ? () => { setAuto(null); newHere.current(); } : undefined} onOpenFolder={inTauri ? pick : undefined} onOpenProject={inTauri ? (p) => { if (p.path) { setAuto(null); open(p.path); } } : undefined}
    onOpenThread={inTauri ? (t) => { setAuto(null); open(t.project ?? null, t.id); } : undefined} onSearch={() => setOverlay("palette")} onSettings={inTauri ? () => (pc && !opens(pc) ? settingsAt("Sync") : setOverlay("settings")) : undefined} onFold={narrow ? undefined : () => foldSide(false)} slim={slim && !win ? { all: () => foldSide(), chats: railChats } : undefined}
    open={sideRows.open}
    activeTid={auto ? "" : active} onSwitch={(tid) => { setAuto(null); const f = farLive.find((c) => tid === `far:${c.id}`); if (f) open(f.dir, f.id); else show(tid); }}
    // the one on screen closed: the open one used before it takes its place (review 18: a blank "New conversation" did, and
    // the closed one seemed to survive a delete); with none, a new one in its folder
    onClose={(tid) => {
      const t = threads.find((x) => x.tid === tid), next = threads.find((x) => x.tid !== tid);
      stays.current = Date.now() + 1500; close(tid);
      if (tid === active) { if (next) show(next.tid); else open(t?.folder ?? null); }
    }}
    onRename={inTauri && (!pc || (!away(pc) && pc.may === "write")) ? (t, title) => farOf(t.project) ? core.renameFar(farOf(t.project)!, t.id, title).then(() => {}, couldNot("rename it")) : core.rename(t.id, title).then(refreshSessions) : undefined}
    // a new conversation in its folder (null for a plain chat, never home), holding the earlier one as a chip. Kept under
    // its key, not only handed to the box on screen: an empty one already open is shown in the same render, and its box
    // mounts with the draft already there and takes it for an old one (the chip went missing, 2026-12-18)
    onContinue={inTauri && !pc ? (t) => open(t.project ?? null, undefined, { then: (tid) => restoreDraft(tid, { text: "", earlier: { id: t.id, title: t.title } }) }) : undefined}
    onOpenCli={inTauri && !pc ? (t) => toTerminal(t.project ?? null, t.id) : undefined}
    onReveal={openApps.includes("files") && !pc ? (path) => { core.openIn(path, "files").catch((e) => console.error(e)); } : undefined}
    // the conversation removed is closed where it is open: it stayed on screen, and a message sent there brought it back to
    // the list (the user, 2026-11-24); on screen, a new one in its place takes over
    onHide={inTauri && (!pc || (!away(pc) && pc.may === "write")) ? (t) => (farOf(t.project) ? core.hideFar(farOf(t.project)!, t.id) : core.hide(t.id)).then(() => {
      const shown = threads.find((x) => listedId(x) === t.id);
      const was = !!shown && shown.tid === active;
      if (shown) { stays.current = Date.now() + 1500; close(shown.tid); if (was) open(shown.folder ?? null); }
      refreshSessions(); refreshRemoved(); dropRecent(t.id);
      // a way back (review 18: Remove had no Undo): listed again, and on screen again if it was; later, from Removed
      toast(`Removed “${t.title}”`, { key: "removed", action: { label: "Undo", run: () => {
        (farOf(t.project) ? core.hideFar(farOf(t.project)!, t.id, false) : core.unhide(t.id)).then(() => { refreshSessions(); refreshRemoved(); if (was) open(t.project ?? null, t.id); }).catch(couldNot("put it back"));
      } } });
    }).catch((e) => toast(`Could not remove it: ${e}`, { kind: "error" })) : undefined}
    // the removed ones of every folder listed, newest first: put back (listed again), and opened where asked
    removed={inTauri ? [...rowsOf(home ? removed[home] : undefined), ...projects.flatMap((p) => rowsOf(removed[p], placeName(p), p))].sort((a, b) => (b.at ?? 0) - (a.at ?? 0)) : []}
    removedTotal={removedN} onMoreRemoved={() => setAllRemoved(true)}
    onRestore={inTauri ? (t, go) => core.unhide(t.id).then(() => {
      refreshSessions(); refreshRemoved();
      if (go) open(t.project ?? null, t.id); else toast(`Put back “${t.title}”`, { kind: "ok", key: "removed" });
    }).catch((e) => toast(`Could not put it back: ${e}`, { kind: "error" })) : undefined}
    onDismiss={narrow ? () => setNavOpen(false) : undefined}
    planLeft={view?.limits ? `${Math.round(100 - view.limits[0])}% left` : inTauri ? "" : "Max, 62% left"} /></Part></AutomationsCtx.Provider>, sidebar = sidebarOf();
  return (
    <JobsCtx.Provider value={jobs}><ChatsCtx.Provider value={chats}><FarPagesCtx.Provider value={farPages}><PicturesCtx.Provider value={pictures}><OnCtx.Provider value={pcHere ? shortName(pcHere.name) : null}>
    {/* paper on the desk (design review 10; subtle tactile desk fiber grain since review 24, S4): the window is the desk;
        the conversation (and a side chat or subagent beside it) is a smooth sheet on it */}
    <div data-quiet={quiet ? ground : undefined} data-near={(slim && textAt < 118) || undefined} data-tight={tight || undefined} data-still={reviewing ? "review" : auto ? "auto" : undefined} style={quiet ? { "--rim": `${rim}px`, "--free-l": `${free.l}px`, "--free-r": `${free.r}px`, "--top-r": rim ? "3px" : "16px", "--sb": sbw ? `${sbw + 6}px` : "0px" } as CSSProperties : undefined} className="tz-desk-grain tz-frame flex h-screen flex-col bg-desk">
    {(ground === "dots" || ground === "own") && <QuietDots left={sideOn && !narrow ? bar.w + free.l : 0} own={ground === "own" ? { as: groundAs(), at: groundAt() } : undefined} />}
    {/* no level of its own: a dialog in it has to lie over the status bar too */}
    <div data-tauri-drag-region className="tz-frame relative grid min-h-0 flex-1"
      // the right column is always a track (0 px when shut), so it slides: a track that came and went was a jump cut
      // SideChat and AgentPanel float over <main> when col.over (<1372 px with sidebar, 1395 on one ground) so the reading column isn't crushed
      style={{ gridTemplateColumns: [narrow ? null : sideOn ? "var(--tz-side)" : "0px", "minmax(0, 1fr)", dock || reviewing || auto || col.over ? "0px" : agentHere ? "440px" : side ? "380px" : panelOpen ? "var(--tz-panel)" : "0px"].filter(Boolean).join(" "), transition: "grid-template-columns .18s cubic-bezier(.2, 0, 0, 1)" }}>
      {narrow ? <dialog ref={navDialog} id="conversation-drawer" aria-label="Conversations"
        onCancel={(e) => { e.preventDefault(); setNavOpen(false); }}
        onClick={(e) => { if (e.target === e.currentTarget) setNavOpen(false); }}
        className="tz-enter fixed inset-y-0 left-0 m-0 h-dvh max-h-none w-[248px] max-w-none bg-desk shadow-[var(--shadow-pop)] open:flex backdrop:bg-scrim">
        {sidebar}
      </dialog> : /* its ground lies under the sheet's shadow, what is on it over it (z-[1]): with that shadow drawn over its
        list the Mac kept the sheet, and every level over it, as pictures of their own once the list scrolled: 113 MB for the
        start page, 76 this way (review 55) */
      slim ? <div className="min-w-0">{sidebar}</div> : <div inert={!sideOn} className="tz-frame relative flex min-h-0 min-w-0 justify-end bg-desk"><div className="relative z-[1] flex w-[var(--tz-side)] flex-none">{sidebar}</div>
        {sideOn && <PanelEdge of="side" w={bar.w} max={bar.max} onSize={(w) => { setSideKept(w); localStorage.setItem(SIDE_W, String(w)); }} className="right-0 w-2 before:right-0" />}</div>}
      {/* relative: the review is a pane over the conversation (header and box too), not a dialog over the window. tz-keep: the
          reading column centred in the sheet, gliding with the work panel's slide, its text on the box's edges where
          scrollbars always show (design review 14; styles.css .tz-col); a side chat or a subagent's sheet beside it centres
          it in what is left, as before. --tz-lights: where the Mac's traffic lights end on its top row, with no sidebar beside it */}
      {quietCard && <QuietCard files={work.files} onReview={work.review ? () => work.review!() : undefined}
        subs={subs.length > 0 && <Suspense fallback={null}><SubPart part="SubFloat" subs={subs} onOpen={openSubs} onStop={(id) => { core.taskStopIn(active, id).catch(() => {}); }} /></Suspense>} />}
      <div className="flex min-h-0 min-w-0 flex-col" style={{ "--tz-lights": noSide && macOverlay ? "calc(92 * var(--tz-pt) - 8px - var(--free-l, 0px))" : "0px" } as CSSProperties}>
      <main className={`tz-frame relative mr-2 mt-[calc(8*var(--tz-pt))] flex min-h-0 min-w-0 flex-1 flex-col rounded-xl bg-main shadow-sheet transition-[margin] duration-[.18s] ease-calm ${noSide ? "ml-2" : ""} ${(side || agentHere) && !dock ? "" : "tz-keep"}`}>
        {/* the window's top row (design review 12, A2): 40 points, centred on the traffic lights' line whatever the text size
            (`--tz-pt`, styles.css); with no sidebar on a Mac the lights sit on it, so it starts after them. A drag region,
            its title too */}
        <header data-tauri-drag-region="deep" className="flex h-[calc(40*var(--tz-pt)+1px)] flex-none items-center justify-between gap-3 border-b border-line-soft pl-[max(28px,var(--tz-lights))] pr-4 transition-[padding] duration-[.18s] ease-calm">
          <div className="flex min-w-0 flex-1 items-center gap-2 font-medium">
            {noSide && !slim && <button data-side-show onClick={(e) => { e.currentTarget.focus(); if (narrow) setNavOpen(true); else foldSide(true); }} aria-label={needYou ? `Conversations, ${needYou}` : "Conversations"} {...(narrow ? { "aria-haspopup": "dialog", "aria-controls": "conversation-drawer" } as const : {})}
              title={`${needYou ? `Conversations: ${needYou}` : narrow ? "Conversations" : "Show the sidebar"} (${keysOf("⌘B")})`} className={`${macOverlay ? "" : "-ml-3"} relative grid size-7 flex-none place-items-center rounded-md text-muted hover:text-ink`}><PanelLeft size={16} strokeWidth={1.5} />{needYou && <span aria-hidden="true" className="absolute right-0.5 top-0.5 size-[7px] rounded-full bg-warn shadow-[0_0_0_2px_var(--main)]" />}</button>}
            {pcHere && <OnComputer name={pcHere.name} off={away(pcHere)} icon />}
            {inTauri && folder && !pcHere ? <FolderPlace path={folder} name={placeName(folder)} branch={branch} branches={fresh ? undefined : branches} apps={openApps} home={home} title={title} context={view ? { profile: view.profile, untrusted: view.untrusted, info: ctxBy[active] ?? null, onSettings: settingsAt } : undefined} onTerminal={openTerminal}
              onOpenCli={() => toTerminal(folder)}
              dirs={view?.add_dirs ?? []} onAddDir={side ? undefined : addFolder} onRemoveDir={side ? undefined : removeFolder} />
              : <span className="flex-none text-muted">{place}</span>}
            {inTauri && folder && view?.worktree_isolated && <WorktreeOnly path={view.worktree_isolated.path} home={home} onLeave={side ? undefined : () => say(LEAVE_WORKTREE)} />}
            {/* the title once the message it is made of has scrolled away: until then it stood three times on one screen, here,
                in the sidebar and in the message (review 55). Always there to a screen reader */}
            <span key={`title:${active}`} className={`flex min-w-0 items-center gap-2 transition-[opacity,transform] duration-200 ease-calm ${titled ? "" : "pointer-events-none translate-y-1 opacity-0"}`}><span className="text-faint" aria-hidden="true">/</span>
              <h1 title={firstAsked || title} className="min-w-0 truncate text-[inherit] font-[inherit]">{title}</h1></span></div>
          <div className="flex flex-none items-center gap-1.5">
            {lanes && <LanesChip lanes={lanes} views={Object.fromEntries(threads.map((t) => [t.tid, t.view]))} activeTid={active} onSwitch={show} onCompare={() => setShowLanes(true)} />}
            <HeaderCtx.Provider value={{ modelLabel: modelLabel(models?.choices.find((c) => c.current)?.model ?? session.model), effort: session.effort,
              branch: session.branch, changed: session.changed, review: inTauri && folder ? () => setReviewing({ scope: "uncommitted" }) : undefined,
              side: inTauri && view?.session_id && !far ? pressSide : undefined, sideOpen: !!side && !agentHere, sideKept: !sideChat || (side && !agentHere) ? undefined : sideChat.view?.asking ? "asks" : busyView(sideChat.view) ? "works" : "waits",
              terminal: inTauri && view ? () => (termOpen ? hideTerminal() : openTerminal()) : undefined, terminalOpen: termOpen, terminalBusy: !termOpen && (allTerms[keyOf(folder)]?.list ?? []).some((x) => x.running),
              pr: pr ? prChip(pr) : null, openPr: () => setShowPr(true), cost: usage.threadCost, panelOpen: panelOpen && !side && !agentHere, togglePanel,
              files: changes }}>
              <Slot name="header.actions" props={{ data, folder }} />
            </HeaderCtx.Provider>
          </div>
        </header>
        {!inTauri && <div role="note" aria-label="Read-only demo" className="flex flex-none items-center gap-4 border-b border-line-soft bg-field/40 px-7 py-2 text-[12px] text-muted">
          <div className="min-w-0 flex-1"><span className="font-medium text-ink-2">Read-only demo</span><span className="block">Example conversation, no agent connected. Nothing is sent.</span></div>
          <button onClick={flipTheme} title="Switch light and dark theme" className="flex-none rounded-md border border-line px-2 py-1 text-ink-2 hover:bg-hover">Light / dark</button>
        </div>}
        {/* the start page's parts come in by themselves, around its box (Start.tsx); a first message comes up under it; from
            one conversation to another a short fade, over the copy of what was there (lib/glide.ts) */}
        <div key={page} className={`${pageIn.current.how} flex min-h-0 flex-1 flex-col`}>
        {failed ? <CoreFailed error={error!} folder={folder} onRetry={restart} onChat={() => open(null)} onPick={pick} />
        : fresh ? <Part name="The start page"><Start home={home} place={folder && !farHome(folder) ? placeName(folder) : null} on={pcHere ? shortName(pcHere.name) : undefined} away={away(pcHere)} composer={composer} recent={recents}
            onSuggest={(text) => { setDraft({ text, append: true, n: Date.now() }); requestAnimationFrame(() => document.querySelector<HTMLTextAreaElement>("textarea[aria-label=Message]")?.focus()); }} onResume={(r) => open(r.dir, r.id)} onFolder={pick}
            // the day's ledger is the whole machine's: on a project's page it read as that project's (review 18), which the run
            // log's rows cannot tell apart; the project's page says what it is for instead
            today={folder ? null : rows ? todayOf(rows) : "soon"} onUsage={() => setOverlay("usage")}
            projects={(pcHere?.folders ?? projects).filter((p) => p !== folder).slice(0, 3).map((p) => ({ path: p, name: placeName(p), count: Object.values(totals[p] ?? {}).reduce((a, b) => a + b, 0) || (sessions[p]?.length ?? 0) }))} onProject={(p) => open(p)} /></Part>
        : resuming && !view ? <Coming sent={held} />
        // keyed by the conversation, not its session: a change of model goes on in a new session with the same messages (core
        // C5), and the transcript stays where it was
        : <MarkdownPeekCtx.Provider value={inTauri && !!folderHere}><SubOpen.Provider value={openSubs}><Part key={active} name="This conversation" note="It is saved as it was.">{unread ? <Unread error={unread} /> : <Transcript key={active} place={side ? undefined : draftKey} onTop={(on) => setTopSeen(on ? active : null)} messages={messages} editFrom={editing?.cp} onSendNow={inTauri ? sendHeldHere : undefined}
          onEditHeld={inTauri ? (text) => { removeHeld(active, text); setDraft({ text, append: true, n: Date.now() }); } : undefined}
          onRemoveHeld={inTauri ? (text) => removeHeld(active, text) : undefined}
          onFork={inTauri && view?.session_id && !far ? forkFrom : undefined}
          onEdit={inTauri && !error ? (e, text) => {
            const files = new Set((view?.changes ?? []).filter((c) => c.at_block > e.block && !c.undone).flatMap((c) => c.files.filter((f) => !f.shared).map((f) => f.path))).size;
            setEditing({ ...e, files, keep: files > 0 }); setDraft({ text, n: Date.now() });
          } : undefined} busy={busy} stopping={stopping} activity={view?.asking ? undefined : view?.compacting ? "Compacting" : view?.activity} asking={!!view?.asking}
          // a compaction's own time while it runs (claude's own mid-turn: "Compacting the conversation 12 s", then the reply's again)
          since={view?.compacting && view.compacting_since ? view.compacting_since : since} out={liveOut} live={busy ? view?.live : null} onSendToAgent={inTauri ? (text) => say(text) : undefined} onRetry={inTauri && !error ? () => { core.retry().catch(() => {}); } : undefined}
          onImage={inTauri ? picture : undefined}
          onDiff={inTauri ? (turn, path) => setReviewing({ scope: "turn", turn, path }) : undefined} onReview={inTauri ? (turn) => setReviewing({ scope: "turn", turn }) : undefined}
          onUndo={inTauri ? (turn) => core.undo(turn) : undefined} onRedo={inTauri ? (turn) => { core.redo(turn).catch(() => {}); } : undefined}
          onStop={inTauri ? stop : undefined} onChangeModel={inTauri ? () => { stop(); chooseModel(); } : undefined} onChooseModel={inTauri ? chooseModel : undefined}
          otherFree={otherFree} onOtherFree={inTauri ? goOnWith : undefined}
          // (a model server of your own has its key in its dialog, not among the providers: review 55)
          onProviders={inTauri ? (p) => { const own = p == null && choice?.model_server && models?.servers?.find((s) => s.url === choice.url); if (own) { setManageServers(own.url); return; } setKeyFocus(p ?? null); settingsAt("Providers"); } : undefined}
          paused={view?.paused} onGoOn={inTauri ? () => { core.goOn().catch(couldNot("go on")); } : undefined} waiting={busy ? view?.waiting : null} quietSince={busy ? view?.quiet_since : null} provider={choice?.provider} />}</Part></SubOpen.Provider></MarkdownPeekCtx.Provider>}
        </div>
        {diff && <Part name="The diff" onClose={() => setDiff(null)}><DiffView diff={diff} onClose={() => setDiff(null)} /></Part>}
        {reviewing && <Part name="Review" onClose={() => setReviewing(null)}><ReviewView draftKey={view?.session_id ?? active} start={reviewing} turns={(view?.changes ?? []).filter((c) => !c.undone).map((c) => c.turn)}
          work={`${busy} ${view?.changes?.length ?? 0} ${view?.blocks.length ?? 0}`} onClose={() => setReviewing(null)} onSend={(text) => say(text)}
          git={folderHere ? { id: active, folder: folderHere, branch, busy, pr: pr ?? null, onDone: (step) => { setGitDone((n) => n + 1); if (step !== "commit") askPr(active); }, openPr: () => setShowPr(true) } : undefined}
          foot={view?.asking && <Approval keys={false} asking={view.asking} input={askedInput(view)} cwd={view.cwd} onAnswer={(allow, always) => core.answer(allow, always, view.asking?.id)} onChoices={(answers) => core.answerWith(answers, view.asking?.id)} />} /></Part>}
        {auto && <Part name="Automations" onClose={() => setAuto(null)}><AutomationsView key={JSON.stringify(auto)} data={autos} start={auto} models={models} onModels={() => { core.models().catch(() => {}); }} onClose={() => setAuto(null)}
          places={[{ label: "Chat", hint: "No folder: a general question", path: null }, ...projects.map((p) => ({ label: placeName(p), hint: tilde(p, home), path: p }))]}
          onSave={(id, d, on) => { core.automationSave(id, d, on).then(([made]) => toast(id ? `Saved “${d.name}”` : `“${d.name}” is on`, { kind: "ok", key: id ? "auto" : `on ${made}` })).catch(couldNot("save it")); }}
          // ("… is on" stood beside a switch just turned off)
          onOn={(id, on) => { dismissKey(`on ${id}`); core.automationOn(id, on).catch(couldNot(on ? "turn it on" : "turn it off")); }} onClosed={(on) => { core.automationsClosed(on).catch(couldNot("change that")); }}
          onRun={(a) => { core.automationRun(a.id).catch(couldNot("start it")); }} onStop={(a, r) => { core.automationStop(a.id, r.id).catch(couldNot("stop it")); }}
          onTry={(d) => core.automationSave(null, d, false).then(([id]) => core.automationRun(id).then(() => id, (e) => { couldNot("start it")(e); return id; }), (e) => { couldNot("try it")(e); return undefined; })}
          onRemove={(id) => { const name = autos?.list.find((a) => a.id === id)?.name; dismissKey(`on ${id}`); core.automationRemove(id).then(() => toast(`Deleted “${name}”`, { key: "auto", action: { label: "Undo", run: () => { core.automationRemove(id, false).catch(couldNot("put it back")); } } })).catch(couldNot("delete it")); }}
          onOpenRun={openRun} /></Part>}
        {/* what stands over the message box, and the box: in the reading column (tz-col), the 700 px ones on the box's edges.
            The snackbars keep over all of it (`data-foot`, Toaster) */}
        <div data-foot className="tz-col flex flex-none flex-col">
          {view?.untrusted && (
            <div className="mx-auto mb-2 flex w-full max-w-[756px] items-center gap-3 px-7 text-[12.5px] text-ink-2">
              <span className="flex-1">This folder's settings run code ({view.untrusted}). tazuna works {far ? "there" : "here"} without them until you trust it{far ? `, on ${shortName(pcHere?.name ?? "that computer")} itself` : ""}.</span>
              {/* (its core starts again with the folder's settings: not under a reply or a commit, and what was said is read again) */}
              {!far && <button disabled={busy || resuming || commits.some((c) => c.key === active)} title={busy ? "Once the reply has ended: tazuna starts again here with the folder's settings" : undefined} onClick={() => { core.trust().then(() => (fresh ? restart() : reopen(active))).catch(couldNot("trust it")); }} className={`${quietButton} font-medium`}>Trust folder</button>}
            </div>
          )}
          {view?.unchecked && !view.untrusted && !uncheckedLater.includes(view.cwd) && (
            <div className="mx-auto mb-2 flex w-full max-w-[756px] items-center gap-3 px-7 text-[12.5px] text-ink-2">
              <span className="flex-1">tazuna is new in this folder. May it check its changes with the project's own commands ({view.unchecked})?</span>
              <button onClick={() => { core.allowChecks().catch(couldNot("allow them")); }} title="They run after a change, and what they find goes back to the agent. Only for code you trust: a project's checks can do anything on this computer" className={`${quietButton} font-medium`}>Allow checks</button>
              <button onClick={() => setUncheckedLater((l) => [...l, view.cwd])} className={quietButton}>Not now</button>
            </div>
          )}
          {error && !failed && <div role="alert" className={`mx-auto mb-2 flex w-full max-w-[756px] items-center gap-3 px-7 text-[12.5px] ${error === REOPENING ? "text-muted" : "text-bad"}`}><span className="flex-1">{error}</span>
            {error !== REOPENING && <button onClick={() => reopen(active)} title="Start it again where it ended" className={`${quietButton} font-medium`}>Reopen</button>}</div>}
          {folder && wtNotes[folder] && (
            <div className="mx-auto mb-2 flex w-full max-w-[756px] items-center gap-3 px-7 text-[12.5px] text-ink-2">
              <span className="flex-1">Worktree ready. {wtNotes[folder]}.</span>
              <button onClick={() => setWtNotes((m) => { const { [folder]: _, ...rest } = m; return rest; })} className={quietButton}>Dismiss</button>
            </div>
          )}
          {createAsk != null && (
            <div className="mx-auto mb-2 flex w-[calc(100%-56px)] max-w-[700px] flex-wrap items-center gap-2 rounded-lg border border-line-strong bg-card px-3.5 py-2 text-[12.5px] text-ink-2">
              <span className="flex-1">What should <span className="text-ink">“{createAsk.length > 60 ? `${createAsk.slice(0, 59)}…` : createAsk}”</span> be?</span>
              <button onClick={() => { createPanel(createAsk); setCreateAsk(null); }} className={quietButton} title="A panel in the right column, or a plugin that changes the window">Part of the window</button>
              <button onClick={() => { createBehaviour(createAsk); setCreateAsk(null); }} className={accentButton} title="A /command, a skill the agent reads, or a tool (MCP server): on every model">Something tazuna does</button>
              <button onClick={() => setCreateAsk(null)} className={quietButton}>Cancel</button>
            </div>
          )}
          {creation && creation.state !== "done" && (
            <div className="mx-auto mb-2 flex w-[calc(100%-56px)] max-w-[700px] items-center gap-3 rounded-lg border border-line-strong bg-card px-3.5 py-2 text-[12.5px] text-ink-2">
              <span className="flex-1">{creation.state === "made" ? "It is made and checked: what it is and where it is are in the conversation above. Read it, then turn it on." : "It did not pass the checks: the conversation says why."}</span>
              {creation.state === "made" && <button onClick={() => core.createDoneIn(active, true).catch(() => {})} className={accentButton}>Enable</button>}
              <button onClick={() => core.createDoneIn(active, false).catch(() => {})} className={quietButton}>Discard</button>
            </div>
          )}
          {wt && (
            <div className="mx-auto mb-2 flex w-[calc(100%-56px)] max-w-[700px] items-center gap-3 rounded-lg border border-line-strong bg-card px-3.5 py-2 text-[12.5px] text-ink-2">
              {wt.ask && <><span className="flex-1">This project has <span className="font-mono">.tazuna/setup.sh</span>. Run it in the new worktree (installs and the like)?
                {wt.script != null && <pre className="mt-1.5 max-h-60 overflow-auto whitespace-pre-wrap rounded bg-field px-2 py-1.5 font-mono text-[11.5px] text-ink">{wt.script}</pre>}
                <span className="mt-1 block text-[11.5px] text-muted">This is the whole script; exactly this runs.</span></span>
                <button onClick={() => { core.worktreeNew(true, wt.id, wt.from).catch(() => {}); if (wt.from) setWt({ making: wt.from.name }); }} className={accentButton}>Run it</button>
                <button onClick={() => { core.worktreeNew(false, undefined, wt.from).catch(() => {}); if (wt.from) setWt({ making: wt.from.name }); }} className={quietButton}>Skip</button></>}
              {wt.error && <span className="flex-1 text-bad">The worktree was not made: {wt.error}</span>}
              {wt.remove && <><span className="flex-1">{wt.remove.dirty ? `It has changes that are not committed: ${wt.remove.dirty.slice(0, 160)}` : "Remove this worktree? Its folder goes; its branch and commits stay."}</span>
                <button onClick={() => core.worktreeRemove(wt.remove!.path, !!wt.remove!.dirty).catch(() => {})} className={`${quietButton} font-medium text-bad!`}>{wt.remove.dirty ? "Remove anyway" : "Remove"}</button></>}
              {wt.making ? <span role="status" className="flex-1"><span className="tz-live">Making a folder for a new branch from {wt.making}…</span></span>
                : <button onClick={() => { setWt(null); if (wt.ask) backFromThere(); }} className={quietButton}>{wt.ask ? "Cancel" : "Close"}</button>}
            </div>
          )}
          {inTauri && safeMode() && userWidgets.some((w) => w.kind === "plugin") && (
            <div className="mx-auto mb-2 max-w-[756px] px-7 text-[12.5px] text-muted">Safe mode: plugins are off (Settings turns them back on).</div>
          )}
          {ready[active] && (
            <div className="mx-auto mb-2 flex w-[calc(100%-56px)] max-w-[700px] items-center gap-3 rounded-lg border border-line-strong bg-card px-3.5 py-2.5 text-[12.5px] text-ink-2">
              <span className="flex-1"><span className="font-medium text-ink">{ready[active]!.title}</span> is ready. Its own code says it {ready[active]!.summary}.
                <span className="block text-[12px] text-muted">That is self-reported: read the code to be sure. A plugin runs inside tazuna's window and can send messages to the agent.</span></span>
              <button onClick={() => setCodeView({ title: ready[active]!.title, text: ready[active]!.code })}
                className={quietButton}>Code</button>
              <button onClick={() => enableReady(active)} className={accentButton}>Enable</button>
            </div>
          )}
          {codeView && <Part name="The code" onClose={() => setCodeView(null)}><DiffView diff={{ turn: 0, path: `${codeView.title} / plugin.js`, text: codeView.text }} plain onClose={() => setCodeView(null)} /></Part>}
          {/* claude's work that goes on after the reply: a subagent or a command in the background. The conversation looked
              idle while one ran and spent the plan (the user, 2026-11-20); the terminal says "1 working in background" */}
          {/* a subagent's state is the pill's (design review 15): the commands alone keep their row */}
          {tasks.some((t) => t.running && t.kind !== "local_agent") && (
            <div className="mx-auto mb-2 flex w-full max-w-[756px] flex-col gap-1 px-7">
              {tasks.filter((t) => t.running && t.kind !== "local_agent").map((t) => (
                <div key={t.id} className="flex w-full items-center gap-2 rounded-lg border border-line bg-card px-3 py-1.5 text-left text-[12.5px] text-ink-2">
                  <LoaderCircle size={13} strokeWidth={1.75} className="flex-none animate-spin text-live" aria-hidden="true" />
                  <span className="flex-none text-ink">Command in the background</span>
                  <span className="min-w-0 flex-1 truncate text-muted">{t.doing || t.description}</span>
                </div>
              ))}
            </div>
          )}
          {/* the subagents since your last message (S1 a of mockups/v15.html): centred over the box, in the flow; it stays
              until the next message goes */}
          {/* (on one ground its row folds as the figures in the box do, in the same time: at once, it threw the conversation 40 px
              up and the figures let it down again) */}
          {(pilled || !!view?.plan?.length || !!view?.planning) && !fresh && !failed && <div data-away={(pillAway && !view?.plan?.length && !view?.planning) || undefined} className={`mx-auto mb-2 flex w-[calc(100%-56px)] max-w-[700px] justify-center gap-2 ${quiet ? "tz-pillrow" : ""}`}>
            {view?.planning && busy && <PlanComing />}
            {!!view?.plan?.length && <PlanPill plan={view.plan} subs={subs} live={busy} onSub={openSubs} />}
            {pilled && <div inert={pillAway} className={quiet ? "tz-pillfold flex min-w-0" : "contents"} data-away={pillAway || undefined}><Guard id="window: subagents" source="tazuna"><Suspense fallback={null}><SubPart part="SubPill" subs={batch} all={subs.length} onOpen={openSubs} onAll={() => openSubs(null)}
            onStop={(id) => { core.taskStopIn(active, id).catch(() => {}); }} /></Suspense></Guard></div>}
          </div>}
          {view?.asking?.make && !reviewing && !pcShut && <Part name="The question" note="tazuna waits for your answer."><MakeAsk key={view.asking.make.id} ask={view.asking.make} from={jobs?.ask_from ?? 0} onLimit={() => settingsAt(`${JOBS_TAB}/${COST}`)} onAnswer={(yes, how) => { void core.make("answer", view.asking!.make!.id, { yes, ...how }); }} /></Part>}
          {view?.asking && !view.asking.make && !reviewing && !pcShut && <Part name="The question" note="tazuna waits for your answer."><Approval tid={active} on={pcHere ? shortName(pcHere.name) : undefined} asking={view.asking} input={askedInput(view)} cwd={view.cwd} onAnswer={(allow, always) => core.answer(allow, always, view.asking?.id)} onChoices={(answers) => core.answerWith(answers, view.asking?.id)}
            onShow={() => { setOverlay(null); setKeyFocus(null); setShowPr(false); setManageServers(false); setBestOf(null); setShowLanes(false); setPeek(null); setNavOpen(false); }} /></Part>}
          {laterHere.length > 0 && <Later list={laterHere} onNow={(a) => { core.automationRemove(a.id).then(() => deliver(active, a.prompt, { draft: { text: a.prompt }, prompts: null })).catch(notSent); }}
            onChange={(a) => openAuto({ id: a.id })} onRemove={(a) => { core.automationRemove(a.id).then(() => setDraft({ text: a.prompt, append: true, n: Date.now() })).catch(couldNot("take it back")); }} />}
          {!fresh && !failed && composer}
        </div>
      </main>
      {/* the terminal, a sheet of its own under the conversation's (its button moves it to the work panel): it comes up from
          the window's foot at its whole height, so its lines do not break anew as it slides. Kept once opened: put away, what
          runs in it goes on. Shown at once as it opens: what is still hidden does not take the keyboard */}
      {inTauri && termAt === "bottom" && termSeen && <div data-term={termWide ? "wide" : ""} inert={!termOpen} style={{ height: termOpen ? "calc(var(--tz-term-h) + var(--term-gap, 8px))" : "0px", "--in-l": noSide ? "8px" : "0px" } as CSSProperties}
        className={`relative flex-none duration-[.18s] ease-calm ${termOpen ? "transition-[height]" : "invisible transition-[height,visibility]"}`}>
        <section aria-label="Terminal" className={`absolute inset-x-0 top-2 mr-2 tz-frame flex h-[var(--tz-term-h)] flex-col rounded-t-xl bg-term shadow-sheet transition-[margin] duration-[.18s] ease-calm ${noSide ? "ml-2" : ""}`}>
          <Part name="The terminal"><Suspense fallback={null}><TerminalPane folder={folder} pc={onPc} {...termAsk} at="bottom" onMove={moveTerminal} onHide={hideTerminal} wide={termWide} onWide={dock ? () => setTermWide((w) => { localStorage.setItem(TERM_W, w ? "0" : "1"); return !w; }) : undefined} /></Suspense></Part></section>
        {termOn && <PanelEdge of="term" w={term.h} max={term.max} onSize={(h) => { setTermKept(h); localStorage.setItem(TERM_H, String(h)); }} className="top-0 h-3 before:top-[3.5px]" />}
      </div>}
      </div>
      {agentHere && !col.over ? <div data-fades={dock ? "" : "under"} data-foot={footWide} style={put ? { width: put.w } : undefined} className={dock ? "tz-dock" : "tz-frame flex min-h-0 min-w-0 justify-end"}><Part name="The subagent’s panel" onClose={() => setAgent(null)}><AgentPanel key={agentHere.call} view={agentViews[agentHere.call] ?? null} task={agentTask} sub={agentSub} running={agentRunning}
          title={agentSub?.title || agentTask?.description || String(agentStep?.input?.description ?? "")} onClose={() => setAgent(null)}
          onStop={agentSub || agentTask ? () => { core.taskStopIn(agentHere.tid, (agentSub ?? agentTask)!.id).catch(() => {}); } : undefined} /></Part></div>
        : side && !col.over ? <div data-fades={dock ? "" : "under"} data-foot={footWide} style={put ? { width: put.w } : undefined} className={dock ? "tz-dock" : "tz-frame flex min-h-0 min-w-0 justify-end"}><Part name="The side chat"><SideChat key={side.tid} view={side.view} draft={side.draft!} closeRequest={sideCloseRequest} onClose={discardSide} onStop={() => core.interruptIn(side.tid)}
          onSend={(text) => core.sendIn(side.tid, text)} onAnswer={(allow, always) => core.opIn(side.tid, { op: "answer", allow, always, id: side.view?.asking?.id })} onChoices={(answers) => core.opIn(side.tid, { op: "answer", answers, id: side.view?.asking?.id })} /></Part></div>
        : panelOpen && !col.over && <div data-fades={dock ? "" : "under"} data-foot={footWide} data-tall={panelTab === "web" || panelTab === "term" || undefined} className={dock ? "tz-dock" : "relative flex min-h-0"}><div className={dock ? "flex min-h-0 flex-col" : "tz-frame flex min-h-0 min-w-0 flex-1 justify-end"}><WorkPanel onShut={dock ? () => togglePanel() : undefined} tab={panelTab} onTab={chooseTab} folder={folder} tid={active} pc={pcPanel} onAsk={(text) => setDraft({ text, n: Date.now() })} subs={subsTab} narrow={col.w < 300} onMoveTerm={termAt === "side" ? moveTerminal : undefined}>
            <WorkCtx.Provider value={work}><Part name="The work panel"><Rail usage={usage} data={data} messages={messages} /></Part></WorkCtx.Provider></WorkPanel></div>
          {/* its edge over the desk between it and the sheet (a near miss there moved the window) */}
          {!reviewing && !auto && <PanelEdge w={col.w} max={col.max} onSize={sizePanel} live={dock ? (w) => giveWay(dockOf(w)) : undefined} className="-left-2 w-3 before:left-[3.5px]" />}</div>}
      {/* narrow windows: SideChat and AgentPanel float as lifted sheets over the conversation too */}
      {agentHere && col.over && !reviewing && !auto && <Part name="The subagent’s panel" onClose={() => setAgent(null)}><AgentPanel over key={agentHere.call} view={agentViews[agentHere.call] ?? null} task={agentTask} sub={agentSub} running={agentRunning}
          title={agentSub?.title || agentTask?.description || String(agentStep?.input?.description ?? "")} onClose={() => setAgent(null)}
          onStop={agentSub || agentTask ? () => { core.taskStopIn(agentHere.tid, (agentSub ?? agentTask)!.id).catch(() => {}); } : undefined} /></Part>}
      {!agentHere && side && col.over && !reviewing && !auto && <Part name="The side chat"><SideChat over key={side.tid} view={side.view} draft={side.draft!} closeRequest={sideCloseRequest} onClose={discardSide} onStop={() => core.interruptIn(side.tid)}
          onSend={(text) => core.sendIn(side.tid, text)} onAnswer={(allow, always) => core.opIn(side.tid, { op: "answer", allow, always, id: side.view?.asking?.id })} onChoices={(answers) => core.opIn(side.tid, { op: "answer", answers, id: side.view?.asking?.id })} /></Part>}
      {/* the panel over the conversation, under its tab (design review 12, B2 of mockups/v9.html): where the sheet beside a
          300 px panel would be under 816 px; as wide as the panel beside (to 45% of the window); nothing under it moves */}
      {floating && <div ref={popRef} data-panel tabIndex={-1} aria-label="The work panel" className={`tz-pop fixed right-5 top-[calc(48*var(--tz-pt)+47px)] z-30 flex max-h-[calc(100vh-48*var(--tz-pt)-88px)] w-[var(--tz-panel,300px)] flex-col overflow-hidden rounded-xl border border-line-strong outline-none ${panelTab === "term" || panelTab === "web" ? "h-[calc(100vh-48*var(--tz-pt)-88px)]" : ""}`}>
        <WorkPanel tab={panelTab} onTab={chooseTab} folder={folder} tid={active} pc={pcPanel} onAsk={(text) => setDraft({ text, n: Date.now() })} over subs={subsTab} narrow={col.w < 300} onMoveTerm={termAt === "side" ? moveTerminal : undefined}><WorkCtx.Provider value={work}><Part name="The work panel"><Rail usage={usage} data={data} messages={messages} over /></Part></WorkCtx.Provider></WorkPanel>
        <PanelEdge w={col.w} max={col.max} onSize={sizePanel} className="left-0 w-1.5 before:left-0" /></div>}
      <Slot name="overlay" props={{ data }} />
      {pcs?.asks && inTauri && <AsksHere key={pcs.asks.ask} asks={pcs.asks} onAnswer={(yes, may) => { const ask = pcs.asks!.ask; setPcs((p) => p && { ...p, asks: null }); core.computers({ do: "answer", ask, yes, may }).catch(couldNot("answer it")); }} />}
      {overlay === "palette" && <Part name="The search" onClose={() => setOverlay(null)}><Palette actions={actions()} query={paletteQ} within={paletteIn}
        searchDirs={[home, ...projects, ...farDirs].filter((d): d is string => !!d)} placeName={(d) => (d === home ? "chat" : placeName(d))} home={home}
        onOpenHit={inTauri ? (dir, h) => { open(dir, h.id); if (h.n) setLookBack({ handle: "", id: h.id, n: h.n, asked: h.asked ?? undefined, at: Date.now() }); } : undefined} onClose={() => setOverlay(null)} /></Part>}
      {peek && inTauri && folderHere && <Part name="The preview" onClose={() => setPeek(null)}><FilePeek req={peek} cwd={folderHere} extraDirs={view?.add_dirs ?? []}
        editor={editorOf(openApps) && APP_NAMES[editorOf(openApps)!]}
        onOpenEditor={(abs, line) => { const ed = editorOf(openApps); if (ed) core.openFile(abs, line, ed, folderHere, view?.add_dirs ?? []).catch((e) => toast(`Could not open file: ${e}`, { kind: "error" })); }}
        onClose={() => setPeek(null)} /></Part>}
      {overlay === "chats" && sidebarOf({ onClose: () => setOverlay(null), onSearch: (q) => { setPaletteQ(q); setPaletteIn("msgs"); setOverlay("palette"); } })}
      {overlay === "shortcuts" && <Shortcuts readOnly={!inTauri} onClose={() => setOverlay(null)} />}
      <SharedReceipt />
      {manageServers && <Part name="The model server’s page" onClose={() => setManageServers(false)}><ModelServers key={active} tid={active} servers={models?.servers ?? []} start={models?.servers?.find((s) => s.url === manageServers)} onClose={() => setManageServers(false)}
        onSaved={() => { setManageServers(false); chooseModel(); }} /></Part>}
      {bestOf && <Part name="The comparison" onClose={() => setBestOf(null)}><BestOfStart choices={models?.choices ?? []} initial={bestOf} onStart={(task, ms) => { setBestOf(null); startLanes(task, ms); }} onClose={() => setBestOf(null)} /></Part>}
      {showLanes && lanes && <Part name="The comparison" onClose={() => setShowLanes(false)}><LanesView lanes={lanes} views={Object.fromEntries(threads.map((t) => [t.tid, t.view]))}
        onOpen={(tid) => { setShowLanes(false); show(tid); }} onKeep={keepLane} onClose={() => setShowLanes(false)} /></Part>}
      <Toaster />
      {/* (one that cannot ask does not keep the window) */}
      {leaving === "ask" && <Guard id="window: leaving" source="tazuna" fallback={() => <LeaveAnyway />}><Leave going={going} onStay={() => setLeaving(null)} onLater={() => setLeaving("wait")} onNow={() => { core.leave(true).catch(() => {}); }} /></Guard>}
      {restarting && !leaving && <Guard id="window: restarting" source="tazuna" fallback={() => null}><Leave restart going={going.filter((g) => g.state === "command")} onStay={() => restarting(false)} onNow={() => restarting(true)} /></Guard>}
      {showPr && inTauri && <Part name="The pull request’s page" onClose={() => setShowPr(false)}><PrView pr={pr ?? null} worktree={inWorktree} busy={!!prBusy[active]} onClose={() => setShowPr(false)} onRefresh={() => askPr(active)}
        onSend={(text) => { setShowPr(false); say(text); }} onOpen={() => { setShowPr(false); toCommit("branch"); }} onRemoveWorktree={() => { setShowPr(false); setWt({ remove: { path: folder! } }); }} /></Part>}
      {overlay === "usage" && inTauri && <Part name="Usage" onClose={() => setOverlay(null)}><UsageView onClose={() => setOverlay(null)} limits={view?.limits} balance={view?.balance} choices={models?.choices} claude={claude} sources={sources} /></Part>}
      {overlay === "setup" && inTauri && <Part name="The setup" onClose={() => { localStorage.setItem(SETUP, "1"); setOverlay(null); }}><Setup onSettings={(tab = "Providers") => { localStorage.setItem(SETUP, "1"); localStorage.setItem(TAB, tab); setOverlay("settings"); }}
        // closed at the first start: the focus goes to the box, where the first message is typed (it fell to the page)
        onClose={() => { localStorage.setItem(SETUP, "1"); setOverlay(null); setTimeout(() => document.querySelector<HTMLTextAreaElement>("textarea[aria-label=Message]")?.focus(), 50); }} /></Part>}
      {overlay === "settings" && inTauri && <Part name="Settings" onClose={() => { setKeyFocus(null); setOverlay(null); }}><SettingsView onClose={() => { setKeyFocus(null); setOverlay(null); }} focus={keyFocus} items={userWidgets} onEdit={editPanel} chat={!folder} models={models} onModels={() => { core.models().catch(() => {}); }}
        onModelServers={() => { setKeyFocus(null); setOverlay(null); setManageServers(true); }}
        onBack={() => setOverlay("settings")} running={working} onEnable={(w, on) => widgets.enable(w.id, w.print!, on).finally(reloadWidgets)} onRemove={removeWidget} onChanged={reloadWidgets} /></Part>}
    </div>
    {inTauri ? <Guard id="window: status bar" source="tazuna"><StatusBar usage={usage} version={appVersion} idle={fresh || failed} numbers={numbersAt === "bar"} accounts={accts} here={hereAccts} turns={turnsOf(messages)} busy={busy} cache={cacheOf(view)}
      canCompact={view?.compact} compacting={view?.compacting} blocks={view?.blocks.length} onCompact={compact} thread={active}
      onRefresh={haveView ? () => readAccounts() : undefined} refreshing={acct.busy} readAt={readAt} /></Guard>
      : <footer aria-label="Demo status" className="flex h-7 flex-none items-center bg-desk px-3.5 text-[12px] text-muted">Example data, not live usage</footer>}
    </div>
    </OnCtx.Provider></PicturesCtx.Provider></FarPagesCtx.Provider></ChatsCtx.Provider></JobsCtx.Provider>
  );
}

/** The conversation's finished turns for its receipt: each message of yours (made short, as the sidebar's titles are) with
 * what its reply cost and took. */
function turnsOf(messages: Message[]): Turn[] {
  const out: Turn[] = [];
  let asked = "";
  for (const m of messages) {
    if (m.role === "user") asked = m.text;
    else if (m.role === "agent" && m.meta) out.push({ ...m.meta, title: shortTitle(withTitles(asked, KNOWN.chats)) || "(no message)", calls: m.meta.calls?.length, models: m.meta.calls?.flatMap((c) => c.model ?? []), in: m.meta.in ?? 0, out: m.meta.out ?? 0 });
  }
  return out;
}

/** The cost of the last finished turn. */
function lastCost(v: View): number {
  for (let i = v.blocks.length - 1; i >= 0; i--) { const b = v.blocks[i]; if (b.kind === "done") return b.cost; }
  return 0;
}

/** Changes whenever a conversation's reply starts or ends (or one opens or closes): what is read again after a reply. */
const endedKey = (ts: Thread[]) => ts.map((t) => `${t.tid}:${busyView(t.view) ? 1 : 0}`).join(",");

/** Whether `on` has held for `ms`, of the thing `of`. */
function useAfter(on: boolean, ms: number, of: string) {
  const [past, set] = useState<string | null>(null);
  useEffect(() => { if (!on) { set(null); return; } const t = setTimeout(() => set(of), ms); return () => clearTimeout(t); }, [on, ms, of]);
  return on && past === of;
}

/** The window's width and height, kept as it is resized. */
function useSize() {
  const [size, set] = useState(() => [window.innerWidth, window.innerHeight]);
  useEffect(() => { const on = () => set([window.innerWidth, window.innerHeight]); window.addEventListener("resize", on); return () => window.removeEventListener("resize", on); }, []);
  return size;
}

/** The files a conversation changed and has not undone, each once with its lines summed over the turns. */
function changedFiles(v: View | null): ChangedFile[] {
  const all = new Map<string, ChangedFile>();
  for (const c of v?.changes ?? []) {
    if (c.undone) continue;
    for (const f of c.files) {
      const o = all.get(f.path);
      all.set(f.path, o ? { ...f, added: o.added == null || f.added == null ? null : o.added + f.added, removed: o.removed == null || f.removed == null ? null : o.removed + f.removed } : { ...f });
    }
  }
  return [...all.values()];
}

/** A saved conversation's name, worked out once for each row as it comes: at every piece of a reply it was all of them again. */
const titles = once((r: SessionRow) => ({ title: shortTitle(r.first, r.named) || "(no message)", full: titleFrom(r.first) }));
const rowsOf = (rows?: SessionRow[], place = "chat", project?: string) => (rows ?? []).map((r) => ({ id: r.id, handle: r.handle, ...titles(r),
  // its project after its folder: "tazuna › UI/UX"
  place: r.project ? `${place} › ${r.project}` : place, group: r.project ?? undefined, project, at: r.last_at, model: r.model, messages: r.messages, pinned: r.pinned ?? undefined }));

/** An open conversation's name: its first message, else a new one's. */
const titleOf = (first?: string) => shortTitle(first) || "New conversation";

/** The header's built-in chips read this (and a plugin replacing one can too). */
export const HeaderCtx = createContext<{ modelLabel: string; effort: string; branch: string; changed: number; review?: () => void; side?: () => void; sideOpen?: boolean; /** a side chat put aside: it writes, asks, or only waits */ sideKept?: "works" | "asks" | "waits";
  /** the terminal's button: whether it shows, and whether a command runs in it out of sight */
  terminal?: () => void; terminalOpen?: boolean; terminalBusy?: boolean;
  pr?: string | null; openPr?: () => void; cost?: number; panelOpen?: boolean; togglePanel?: (e?: { currentTarget: EventTarget | null }) => void;
  /** the files this conversation changed, counted on the work panel's switch */
  files?: number }>({ modelLabel: "", effort: "", branch: "", changed: 0 });

function ModelChip() {
  const h = useContext(HeaderCtx);
  return <span className="rounded-full border border-line bg-field px-2.5 py-1 text-[12px] text-ink-2"><Parts items={[h.modelLabel, h.effort]} /></span>;
}
function BranchChip() {
  const h = useContext(HeaderCtx);
  return h.branch ? <span className="rounded-full border border-line px-2.5 py-1 text-[12px] text-ink-2"><Parts items={[h.branch, `${h.changed} changed`]} /></span> : null;
}
function ReviewChip() {
  const h = useContext(HeaderCtx);
  return h.review ? <button onClick={h.review} className="rounded-full border border-line px-2.5 py-1 text-[12px] text-ink-2 hover:bg-hover">Review</button> : null;
}
function SideChip() {
  const h = useContext(HeaderCtx), kept = h.sideKept && { works: "it is answering", asks: "it asks you something", waits: "still open" }[h.sideKept];
  // an icon like the panel's button beside it (it was the header's one text pill); one put aside has a dot, and comes back whole
  return h.side ? <button onClick={h.side} aria-pressed={!!h.sideOpen} aria-label={kept ? `Side chat: ${kept}` : "Side chat"} title={h.sideOpen ? "Put the side chat aside: it stays open behind this button" : kept ? `Show the side chat: ${kept}` : "Side chat: ask about this conversation; nothing in it goes back"}
    className={`relative grid size-7 place-items-center rounded-md ${h.sideOpen ? "bg-field text-ink hover:bg-hover" : "text-muted hover:text-ink"}`}><MessagesSquare size={16} strokeWidth={1.5} />
    {h.sideKept && <span aria-hidden="true" className={`absolute right-0.5 top-0.5 size-[7px] rounded-full ${h.sideKept === "asks" ? "bg-warn" : h.sideKept === "works" ? "bg-live" : "bg-muted"} shadow-[0_0_0_2px_var(--main)]`} />}</button> : null;
}
slots.register({ id: "header.side", slot: "header.actions", order: 40, source: "tazuna", render: SideChip });
function TerminalChip() {
  const h = useContext(HeaderCtx), what = `${h.terminalOpen ? "Hide" : "Open"} the terminal`;
  return h.terminal ? <button data-panel="term" onClick={h.terminal} aria-pressed={h.terminalOpen} aria-label={h.terminalBusy ? `${what}: a command is running` : what} title={`${what} (${keysOf("⌘J")})${h.terminalBusy ? ": a command is running" : ""}`}
    className={`relative grid size-7 place-items-center rounded-md ${h.terminalOpen ? "bg-field text-ink hover:bg-hover" : "text-muted hover:text-ink"}`}><SquareTerminal size={16} strokeWidth={1.5} />
    {h.terminalBusy && <span aria-hidden="true" className="absolute right-0.5 top-0.5 size-[7px] rounded-full bg-live shadow-[0_0_0_2px_var(--main)]" />}</button> : null;
}
slots.register({ id: "header.terminal", slot: "header.actions", order: 45, source: "tazuna", render: TerminalChip });
/** The apps the folder's menu opens it in, by the ids the shell sends. */
const APP_NAMES: Record<string, string> = { files: filesApp.replace(/^the f/, "F"), terminal: "Terminal", vscode: "VS Code", cursor: "Cursor", zed: "Zed", windsurf: "Windsurf" };
/** Where the conversation works (design review 14, A and S1-a of mockups/v14.html): the folder's name and its branch, one
 * button whose menu holds the path, the work panel's terminal there, the file manager, Copy path and the other apps it
 * opens in (the header's "Open in" until then). A short header drops the branch first: when the folder's name would be cut,
 * or the title cut under 120 px. */
function FolderPlace({ path, name, branch, branches, apps, home, title, context, onTerminal, onOpenCli, dirs = [], onAddDir, onRemoveDir }: { path: string; name: string; branch: string | null; apps: string[];
  /** every branch of its repository, a page of its own in the menu (the start page has them in its sentence) */
  branches?: BranchPlace; home: string | null; title: string; onTerminal?: () => void;
  /** what goes with each message here (`ContextInfo`), a page of its own in the menu */
  context?: Omit<Parameters<typeof ContextInfo>[0], "home" | "onBack" | "onSettings"> & { onSettings: (tab: string) => void };
  /** resume this conversation in the user's external terminal CLI (review 24, S6) */
  onOpenCli?: () => void;
  /** the folders added to the conversation (the core's `add_dirs`), Add folder… and a folder's × */
  dirs?: string[]; onAddDir?: () => void; onRemoveDir?: (path: string) => void }) {
  const [at, setAt] = useState<{ x: number; y: number } | null>(null), button = useRef<HTMLButtonElement>(null), chip = useRef<HTMLSpanElement>(null);
  const [inside, setInside] = useState<"" | "context" | "branches">(""), tokens = (context?.info?.instructions_tokens ?? 0) + (context?.info?.mcp_tokens ?? 0);
  useLayoutEffect(() => {
    // (the title, too: a new one, or another conversation's, cuts or frees the header with no resize)
    const c = chip.current, head = c?.closest("header"), h1 = head?.querySelector("h1"), label = c?.previousElementSibling;
    if (!c || !head || !h1 || !label) return;
    const cut = (e: Element) => e.scrollWidth > e.clientWidth;
    const fit = () => { c.hidden = false; c.hidden = cut(label) || (cut(h1) && h1.clientWidth < 120); };
    const ro = new ResizeObserver(fit);
    ro.observe(head);
    ro.observe(h1);
    return () => ro.disconnect();
  }, [branch, path, title]);
  const item = (icon: ReactNode, label: string, go: () => void) =>
    <button key={label} role="menuitem" onClick={() => { setAt(null); go(); }} className={menuItem}>{icon}{label}</button>;
  const ico = { size: 14, strokeWidth: 1.5, className: "flex-none text-muted" };
  const others = [...apps.filter((a) => a !== "files" && a !== "terminal"), ...apps.filter((a) => a === "terminal")];
  return <>
    <button ref={button} onClick={(e) => { const r = e.currentTarget.getBoundingClientRect(); setInside(""); setAt(at ? null : { x: r.left, y: r.bottom + 6 }); }} aria-haspopup="menu" aria-expanded={!!at} title={tilde(path, home)}
      className={`-ml-1.5 flex h-7 min-w-0 max-w-[45%] flex-none items-center gap-1.5 rounded-md pl-1.5 pr-1 ${at ? "bg-hover text-ink-2" : "text-muted hover:text-ink-2"}`}>
      <Folder size={14} strokeWidth={1.5} className="flex-none text-faint" /><span className="truncate">{name}</span>
      {branch && <span ref={chip} className="flex h-[22px] min-w-0 flex-none items-center gap-[5px] rounded-full border border-line px-2 text-[12px] font-normal text-ink-2 [&[hidden]]:hidden">
        <GitBranch size={12} strokeWidth={1.75} className="flex-none text-faint" /><span className="max-w-[160px] truncate">{branch}</span></span>}
      <ChevronDown size={13} strokeWidth={1.5} className="flex-none text-faint" /></button>
    {at && inside === "branches" && branches && <PopMenu key="branches" at={at} label="Branches" anchor={button.current} onClose={() => setAt(null)}>
      <div className="flex w-[318px] flex-col">
        <button role="menuitem" onClick={() => setInside("")} className={`${menuItem} text-muted`}><ChevronLeft size={14} strokeWidth={1.5} className="flex-none text-muted" />Branches</button>
        <MenuRule /><Branches place={branches} inChat onClose={() => setAt(null)} /></div></PopMenu>}
    {at && inside === "context" && context && <PopMenu key="context" at={at} label="Instructions and tools" anchor={button.current} onClose={() => setAt(null)}>
      <ContextInfo {...context} home={home} onBack={() => setInside("")} onSettings={(tab) => { setAt(null); context.onSettings(tab); }} /></PopMenu>}
    {at && !(inside === "context" && context) && !(inside === "branches" && branches) && <PopMenu key="folder" at={at} label="Folder" anchor={button.current} onClose={() => setAt(null)}>
      <div className="truncate px-3 pb-1.5 pt-1 font-mono text-[11.5px] text-faint" title={path}>{tilde(path, home)}</div>
      <MenuRule />
      {branches && branch && <><button role="menuitem" onClick={() => setInside("branches")} className={menuItem}><GitBranch {...ico} /><span className="flex-1">Branches</span>
        <span className="max-w-[150px] truncate font-mono text-[11.5px] text-faint">{branch}</span><ChevronRight size={13} strokeWidth={1.5} className="-mr-1 flex-none text-faint" /></button><MenuRule /></>}
      {onTerminal && item(<SquareTerminal {...ico} />, "Open terminal here", onTerminal)}
      {onOpenCli && item(<Terminal {...ico} />, "Open conversation in CLI", onOpenCli)}
      {apps.includes("files") && item(<FolderOpen {...ico} />, `Open in ${filesApp}`, () => { core.openIn(path, "files").catch((e) => console.error(e)); })}
      {item(<Copy {...ico} />, "Copy path", () => copyPath(path))}
      {(onAddDir || dirs.length > 0) && <MenuRule />}
      {dirs.length > 0 && <div className="px-3 pb-0.5 pt-1 text-[11.5px] font-medium text-faint">Added folders</div>}
      {dirs.map((d) => <div key={d} title={d} className="flex items-center gap-2 py-[2px] pl-3 pr-1.5">
        <Folder {...ico} /><span className="min-w-0 flex-1 truncate font-mono text-[12px] text-ink-2">{tilde(d, home)}</span>
        {onRemoveDir && <button role="menuitem" aria-label={`Remove ${tilde(d, home)}`} title="Remove from this conversation" onClick={() => { setAt(null); onRemoveDir(d); }}
          className="grid size-6 flex-none place-items-center rounded-md text-faint hover:bg-hover hover:text-ink"><X size={13} strokeWidth={1.5} /></button>}
      </div>)}
      {onAddDir && item(<FolderPlus {...ico} />, "Add folder…", onAddDir)}
      {context && <><MenuRule />
        <button role="menuitem" title="What goes to the model with each message here" onClick={() => setInside("context")} className={menuItem}><Layers {...ico} /><span className="flex-1">Instructions and tools</span>
          {tokens > 0 && <span className="text-[11.5px] tabular-nums text-faint">~{short(tokens)} tokens</span>}<ChevronRight size={13} strokeWidth={1.5} className="-mr-1 flex-none text-faint" /></button></>}
      {others.length > 0 && <MenuRule />}
      {others.map((a) => item(<SquareArrowOutUpRight {...ico} />, `Open in ${APP_NAMES[a] ?? a}`, () => { if (a !== "terminal") localStorage.setItem(EDITOR, a); core.openIn(path, a).catch((e) => console.error(e)); }))}
    </PopMenu>}
  </>;
}

/** What goes to the model with each message of a conversation, in the folder's menu: the instruction files found, the MCP
 * servers whose tools are described to it, the hook that runs after a reply, each with its size (the header's "Context" chip
 * until review 55). */
function ContextInfo({ profile, untrusted, info, home, onBack, onSettings }: {
  profile: string; untrusted?: string | null;
  info: { instructions: { label: string; tokens: number }[]; instructions_tokens: number; mcp_on: boolean; mcp_servers: string[]; mcp_tokens: number; hook: string | null } | null;
  home: string | null; onBack: () => void; onSettings: (tab: string) => void;
}) {
  const row = (name: string, what: string | null, none: string, tokens = 0) => (
    <div className="px-3 py-[5px] text-[12px]">
      <div className="flex items-baseline justify-between gap-6 text-muted">{name}{tokens > 0 && <span className="text-[11.5px] tabular-nums text-faint">~{short(tokens)} tokens</span>}</div>
      <div className={`break-words ${what ? "font-mono text-[11.5px] text-ink" : "text-faint"}`}>{what ? tilde(what, home) : none}</div>
    </div>);
  return <>
    <button role="menuitem" onClick={onBack} className={`${menuItem} text-muted`}><ChevronLeft size={14} strokeWidth={1.5} className="flex-none text-muted" />Instructions and tools</button>
    <MenuRule />
    <div className="w-[300px]">
      {row("Instructions", info?.instructions.map((r) => r.label).join(", ") || null, "None found", info?.instructions_tokens)}
      {row("MCP servers", (info?.mcp_on && info.mcp_servers.join(", ")) || null, info?.mcp_on ? "None added" : "Off", info?.mcp_on ? info.mcp_tokens : 0)}
      {row("After each reply", info?.hook ?? null, "Nothing runs")}
      {row("Profile", `${profile || "repo"}${untrusted ? " (not trusted)" : ""}`, "")}
    </div>
    <MenuRule />
    <button role="menuitem" onClick={() => onSettings("Tools & plugins")} className={menuItem}>Manage MCP and plugins…</button>
    <button role="menuitem" onClick={() => onSettings("General")} className={menuItem}>Set what runs after a reply…</button>
  </>;
}

/** What "Leave isolation" sends: a message of the user's, in the conversation like any other. */
const LEAVE_WORKTREE = "Leave the worktree isolation: use ExitWorktree with action \"keep\" (the worktree stays), then go on from the original folder.";
/** Claude keeps this session in a worktree (the core's `worktree_isolated`): it refuses git and edits outside it. A chip
 * by the folder; its menu says where and offers to leave it (`onLeave`: a message to the agent, LEAVE_WORKTREE). */
function WorktreeOnly({ path, home, onLeave }: { path: string; home: string | null; onLeave?: () => void }) {
  const [at, setAt] = useState<{ x: number; y: number } | null>(null), button = useRef<HTMLButtonElement>(null);
  return <>
    <button ref={button} onClick={(e) => { const r = e.currentTarget.getBoundingClientRect(); setAt(at ? null : { x: r.left, y: r.bottom + 6 }); }} aria-haspopup="menu" aria-expanded={!!at}
      className={`flex h-6 flex-none items-center gap-[5px] rounded-full border border-line px-2 text-[12px] font-normal ${at ? "bg-hover text-ink" : "text-ink-2 hover:bg-hover"}`}>
      <Lock size={12} strokeWidth={1.75} className="flex-none text-faint" />Worktree only</button>
    {at && <PopMenu at={at} label="Worktree isolation" anchor={button.current} onClose={() => setAt(null)}>
      <div className="px-3 pt-1 text-[12px] text-muted">Claude refuses git and edits outside this worktree.</div>
      <div className="truncate px-3 pb-1.5 pt-0.5 font-mono text-[11.5px] text-faint" title={path}>{tilde(path, home)}</div>
      {onLeave && <><MenuRule />
        <button role="menuitem" onClick={() => { setAt(null); onLeave(); }} className={`${menuItem} items-start`}>
          <LogOut size={14} strokeWidth={1.5} className="mt-[3px] flex-none text-muted" /><span>Leave isolation<span className="block text-[11.5px] text-faint">Asks Claude. The worktree stays.</span></span></button></>}
    </PopMenu>}
  </>;
}

type PanelTab = "work" | "term" | "web" | "subs";
/** The work panel (design review 14, S2-a of mockups/v14.html): its tabs on the window's top row, Work (its sections),
 * Terminal (where it was moved here: `onMoveTerm` moves it back under the conversation) and Subagents (design review 15), a
 * dot on Terminal while a command runs there out of sight and on Subagents while one works out of sight, a speaker for the
 * globe while a page plays out of sight; one width for every
 * tab (under 300 px the tabs drop their icons). A new tab is one more option and one more body here. */
function WorkPanel({ tab: asked, onTab, folder, tid, onAsk, over, subs, narrow, onMoveTerm, pc, onShut, children }: { tab: PanelTab; onTab: (t: PanelTab, byKey?: boolean) => void; folder: string | null;
  /** the other computer the conversation runs on, for the two tabs */ pc?: { far: Far; term: { onAsk: () => void; onLeave: () => void } };
  /** the conversation whose page the Browser tab shows, and words for its message box */ tid: string; onAsk: (text: string) => void; over?: boolean; narrow?: boolean; /** it floats on one ground: its own way to shut it, and only the tab shown says its name */ onShut?: () => void; onMoveTerm?: (to: "side" | "bottom") => void;
  /** the Subagents tab's body, and whether one works */
  subs: { body: ReactNode; busy: boolean }; children: ReactNode }) {
  const busy = useTerms(keyOf(folder)).list.some((s) => s.running), tab = asked === "term" && !onMoveTerm ? "work" : asked;
  const pad = over ? "px-4" : "pl-2.5 pr-4", { holder, sound } = usePage(tid);
  // (on one ground the tabs not shown are their icons alone: under 300 px both were hidden, the user, 2027-01-02)
  const icon = (I: typeof Bot) => <I size={14} strokeWidth={1.5} className={`flex-none ${onShut ? "" : "[.tz-narrow_&]:hidden"}`} />;
  const tip = (w: string) => (onShut ? w : undefined), word = (w: string) => <span className="tz-tabword">{w}</span>;
  const dot = (title: string, waits?: boolean) => <span role="img" aria-label={title} title={title} className={`size-1.5 flex-none rounded-full ${waits ? "bg-warn" : "bg-live shadow-[0_0_0_3px_var(--live-soft)]"}`} />;
  return (
    <div className={`flex min-h-0 flex-col ${narrow ? "tz-narrow" : ""} ${over ? "h-full w-full" : "w-[var(--tz-panel,300px)] flex-none"}`}>
      <div className={`tz-dockhead flex h-7 flex-none items-center ${pad} ${over ? "mt-3.5" : "mt-[calc(28*var(--tz-pt)-14px)]"}`}>
        <Segmented value={tab} onChange={onTab} label="The work panel shows" tabs="tz-panel" options={[
          ["work", <span title={tip("Work")} className="flex items-center gap-1.5">{icon(PanelRight)}{word("Work")}</span>],
          ...(onMoveTerm ? [["term", <span title={tip("Terminal")} className="flex items-center gap-1.5">{icon(SquareTerminal)}{word("Terminal")}{busy && tab !== "term" && dot("A command is running")}</span>] as const] : []),
          ...([["web", <span title={tip("Browser")} className="flex items-center gap-1.5">{tab !== "web" && sound === "on" ? <span role="img" aria-label="The page plays a sound" title="The page plays a sound" className="flex-none"><Volume2 size={14} strokeWidth={1.5} /></span> : icon(Globe)}{word("Browser")}{tab !== "web" && (holder === "agent" ? dot("tazuna works on a page") : holder === "login" || holder === "taken" ? dot("The page waits for you", true) : null)}</span>] as const]),
          ["subs", <span title={tip("Subagents")} className="flex items-center gap-1.5">{icon(Bot)}{word("Subagents")}{subs.busy && tab !== "subs" && dot("A subagent is working")}</span>],
        ]} />
        {onShut && <button onClick={onShut} title={`Close (${keysOf("⌘\\")})`} aria-label="Close the work panel" className="ml-auto grid size-7 flex-none place-items-center rounded-md text-faint hover:bg-hover hover:text-ink"><X size={15} strokeWidth={1.5} /></button>}
      </div>
      <div role="tabpanel" id={`tz-panel-${tab}`} aria-labelledby={`tz-panel-tab-${tab}`} className={`flex min-h-0 flex-1 flex-col ${tab === "term" || tab === "web" ? `${tab === "web" ? "pt-2.5" : "pt-3.5"} ${pad}` : ""}`}>
        {tab === "work" ? children : tab === "subs" ? <div className={`@container tz-tiles min-h-0 flex-1 overflow-y-auto pt-3.5 ${over ? "px-2.5 [--ring:var(--pop)]" : "pl-1 pr-2.5 [--ring:var(--desk)]"} [scrollbar-width:none]`}>{subs.body}</div>
          : tab === "web" ? <Part name="The browser"><Suspense fallback={null}><BrowserPane tid={tid} onAsk={onAsk} far={pc?.far} /></Suspense></Part>
          : inTauri ? <Part name="The terminal"><Suspense fallback={null}><TerminalPane folder={folder} pc={pc?.far.pc} {...pc?.term} onMove={onMoveTerm} /></Suspense></Part> : <p className="text-[12.5px] text-muted">The terminal runs in the desktop app.</p>}</div>
    </div>
  );
}
function PrChip() {
  const h = useContext(HeaderCtx);
  return h.pr ? <button onClick={h.openPr} title="The pull request: checks and reviews" className={`rounded-full border px-2.5 py-1 text-[12px] hover:bg-hover ${h.pr.includes("✗") ? "border-bad/40 text-bad" : "border-line text-ink-2"}`}>{h.pr}</button> : null;
}
// the header holds the thread's cost (the usage page on a click), the side chat and the work panel's switch; the model,
// branch, review and PR chips of desktop 0.1.63 and before went to the composer and the work panel (each shown once).
// ModelChip, BranchChip, ReviewChip and PrChip stay for a plugin that wants one back: slots.register({ ..., render: ModelChip }).
function CostChip() {
  const h = useContext(HeaderCtx);
  // nothing until there is a cost (a new chat showed $0.000)
  return h.cost ? <button onClick={openUsage} title={`This conversation's cost. Opens Usage (${keysOf("⌘⇧U")})`} className="rounded-md px-2 py-1 text-[12.5px] tabular-nums text-muted hover:text-ink">{usd(h.cost)}</button> : null;
}
/** The work panel's switch, with the files this conversation changed beside it as they land (the panel never opens by
 * itself). One control: a "Changes" tab on the sheet's edge did the same until desktop 0.1.139 (the user, 2026-11-27: "it
 * opens the entire sidebar, which has the icon just above it already"). */
function PanelChip() {
  const h = useContext(HeaderCtx), n = h.files ?? 0;
  const what = `${h.panelOpen ? "Close" : "Open"} the work panel${n ? `: ${n} file${n === 1 ? "" : "s"} changed` : ""}`;
  return h.togglePanel ? <button data-panel onClick={h.togglePanel} aria-pressed={h.panelOpen} aria-label={what} title={`${what} (${keysOf("⌘\\")})`}
    className={`flex h-7 min-w-7 items-center justify-center gap-1 rounded-md px-1.5 ${h.panelOpen ? "bg-field text-ink hover:bg-hover" : "text-muted hover:text-ink"}`}><PanelRight size={16} strokeWidth={1.5} />
    {n > 0 && <span className="text-[12px] font-medium tabular-nums text-ink-2">{n}</span>}</button> : null;
}
// the cost moved to the status bar (desktop 0.1.71): CostChip stays exported for a plugin that wants it in the header
slots.register({ id: "header.panel", slot: "header.actions", order: 50, source: "tazuna", render: PanelChip });
export { BranchChip, CostChip, ModelChip, PrChip, ReviewChip };

/** Quiet header switcher when Best-of-N lanes are active: live status dot, 1-click switch, and jump to Compare. */
function LanesChip({ lanes, views, activeTid, onSwitch, onCompare }: {
  lanes: Lanes; views: Record<string, View | null | undefined>; activeTid: string; onSwitch: (tid: string) => void; onCompare: () => void;
}) {
  const [at, setAt] = useState<{ x: number; y: number } | null>(null), button = useRef<HTMLButtonElement>(null);
  const stats = lanes.lanes.map((l) => ({ l, s: laneStats(l.tid ? views[l.tid] : null) }));
  const done = stats.filter((x) => x.s && !x.s.running).length, running = stats.length - done;
  return <>
    <button ref={button} onClick={(e) => { const r = e.currentTarget.getBoundingClientRect(); setAt(at ? null : { x: r.left, y: r.bottom + 6 }); }}
      aria-haspopup="menu" aria-expanded={!!at} title="Active Best-of-N lanes: switch or compare"
      className="flex h-7 flex-none items-center gap-1.5 rounded-full border border-[color-mix(in_srgb,var(--live)_45%,var(--line-strong))] px-2.5 text-[12px] text-ink-2 hover:bg-hover hover:text-ink">
      <span className={`size-1.5 rounded-full ${running > 0 ? "bg-live" : "bg-ok"}`} aria-hidden="true" />
      <Parts items={[`${stats.length} lanes`, `${done} done`]} />
      <ChevronDown size={12} strokeWidth={1.5} className="text-faint" />
    </button>
    {at && <PopMenu at={at} label="Active lanes" anchor={button.current} onClose={() => setAt(null)}>
      {stats.map(({ l, s }, i) => (
        <button key={i} role="menuitem" disabled={!l.tid} onClick={() => { setAt(null); if (l.tid) onSwitch(l.tid); }}
          className={`${menuItem} ${l.tid === activeTid ? "bg-selected font-medium" : ""}`}>
          <span className={`size-1.5 flex-none rounded-full ${!s || s.running ? "bg-live" : s.error ? "bg-bad" : "bg-ok"}`} aria-hidden="true" />
          <span className="min-w-0 flex-1 truncate">{modelLabel(l.model.model)}</span>
          <span className="flex-none text-[11.5px] tabular-nums text-faint">
            {!s ? "starting…" : s.running ? "working…" : s.error ? <span className="text-bad">error</span> : s.cost === 0 && isFree(l.model) ? "free" : usd(s.cost)}
          </span>
        </button>
      ))}
      <MenuRule />
      <button role="menuitem" onClick={() => { setAt(null); onCompare(); }} className={`${menuItem} font-medium text-accent-ink`}>
        <Columns3 size={14} strokeWidth={1.5} className="flex-none" />Compare all {stats.length} lanes
      </button>
    </PopMenu>}
  </>;
}

/** A send the core refused, as a notice over the box (design review 14: raw red text with backticks and a CLI hint): Claude
 * Code missing in words with its install page, any other refusal in its own words made readable; "Choose another model"
 * where the model is the cause (`onSetup`: none can run, so the ways to one). */
function Refusal({ text, onModel, onSetup }: { text: string; onModel: () => void; onSetup?: () => void }) {
  const missing = /Claude Code \(the `claude` command\) is not installed|\bclaude not installed|starting claude[^:]*: (program not found|No such file)/i.test(text);
  const said = readableError(text);
  const model = missing || /\/model\b|claude|not signed in|no key|api key|provider/i.test(text);
  return (
    <div role="alert" className="mx-auto mb-2 flex max-w-[700px] items-center gap-3 rounded-lg border border-line-strong bg-card px-3.5 py-2 text-[12.5px] text-ink-2">
      <span className="min-w-0 flex-1">{missing ? <span className="text-ink">{onSetup ? "Not sent: no model can run yet. Claude Code isn't installed." : "Claude Code isn't installed."}</span>
        : said.split(/(`[^`]+`)/).map((p, i) => (p.startsWith("`") ? <code key={i} className="font-mono text-[11.5px] text-ink">{p.slice(1, -1)}</code> : p))}</span>
      {missing && <button onClick={() => core.openLink("https://claude.com/claude-code").catch(() => {})} className={`flex-none ${quietButton}`}>Install page</button>}
      {model && <button onClick={onSetup ?? onModel} className={`flex-none ${onSetup ? accentButton : quietButton}`}>{onSetup ? "Set up a model" : "Choose another model"}</button>}
    </div>
  );
}
