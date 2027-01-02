import { Blocks, ChevronRight, ExternalLink, Info, KeyRound, LoaderCircle, Palette, RefreshCw, Search, Shield, SlidersHorizontal, Smartphone, X, Workflow } from "lucide-react";
import { createContext, Fragment, useContext, useEffect, useRef, useState } from "react";
import { getVersion } from "@tauri-apps/api/app";
import { useDialog } from "../lib/dialog";
import { checkUpdate, installUpdate, progressText, useUpdate } from "../lib/update";
import { safeMode } from "../lib/plugins";
import { HOTKEY, core, defaultHotkey, usageReq, type Allowance, type GalleryItem, type Hook, type Learned, type Mcp, type Models, type Provider, type Settings, type SignIn, type UsageMethod, type UsageSource } from "../lib/tazuna";
import { asked0, askUsage, cap as capital, usageAnswer, usageExpire, usageState, type Asked } from "../lib/health";
import { andList, matchesWords, onMac, usd } from "../lib/types";
import { chordSaid } from "../lib/keys";
import { dryRun, summary, widgets, type UserWidget } from "../lib/widgets";
import { ACCENT, ACCENTS, GROUND, GROUND_AS, GROUND_AT, SIDEBAR, LIVE, NUMBERS, PROSE, STATS, TEXT_SIZES, THEME, ZOOM, accentNow, groundAs, groundAt, groundNow, look, sidebarNow } from "../lib/chrome";
import { GROUND_PICTURE, dropGround, groundPicture, keepGround } from "../lib/ground";
import { Parts } from "./Sep";
import { PhoneSettings } from "./PhoneSettings";
import { SyncSettings } from "./SyncSettings";
import { CopyMark, useCopy } from "./Copied";
import { accentButton, Segmented, Swatches, dialogShell, quietButton, Switch } from "./Controls";
import { JOBS_TAB, JobSettings, partsOf } from "./Jobs";
import { SUBAGENTS, type TeamChange } from "./SubagentSettings";
import { ClaudeButtons, ClaudeNote, useClaude } from "./Setup";
import { ShortcutKeys } from "./ShortcutKeys";
import { PICK_MODEL } from "./Composer";
import { openUsage } from "./Rail";
import { Mark } from "./Mark";
import { toast } from "../lib/toast";

// Settings: provider keys (saved by tazuna, never shown again), the data policy for this session, the router. The
// terminal's /login, /data and /route in one page. Each part is a section: a heading, a line on what it is for, and a card
// of rows (a setting's name and what it does on the left, its control on the right), so the page reads as parts and
// not as one run of text (2026-11-18).
type PluginProps = {
  items?: UserWidget[]; /** fails when it could not (its code changed since it was read) */ onEnable?: (w: UserWidget, on: boolean) => Promise<unknown>; onEdit?: (id: string) => void; onRemove?: (id: string) => void;
  /** a panel or plugin came in (a file, the gallery): the list again */
  onChanged?: () => void;
};

// The page's parts, one on screen at a time, chosen in the list on its left (until desktop 0.1.87 one scroll of eight parts
// in a 720 px dialog, with nothing to say where you were; design review 8). The last one open comes back.
export const TAB = "tazuna.settings.tab";
const TabCtx = createContext("");

const SETTINGS_TABS = [
  ["General", SlidersHorizontal],
  ["Appearance", Palette],
  ["Providers", KeyRound],
  ["Models by job", Workflow],
  ["Phone", Smartphone],
  ["Sync", RefreshCw],
  ["Privacy & spend", Shield],
  ["Tools & plugins", Blocks],
  ["About", Info],
] as const;

/** Maps earlier 9-tab names kept in localStorage to the 6 consolidated sections. */
function normalizeTab(raw: string | null): string {
  switch (raw?.split("/")[0]) {
    case "General": case "Quick chat": case "After each turn": return "General";
    case "Appearance": return "Appearance";
    case "Providers": return "Providers";
    case "Models by job": case "Subagents": return "Models by job";
    case "Privacy & spend": case "Privacy and routing": case "Paid API spend": return "Privacy & spend";
    case "Tools & plugins": case "Tools from MCP servers": case "Panels and plugins": return "Tools & plugins";
    case "About": return "About";
    case "Phone": return "Phone";
    case "Sync": return "Sync";
    default: return "Appearance";
  }
}

/** A saved key's outcome in the window's words: the core's line names the keys file and the trusted list, which read as a
 * log ("logged in to Mortera: key saved in /Users/…/keys.json (readable by you only); mortera.cloud may see the code now
 * (trusted-providers); its models are in the model picker", review 16). Other outcomes are shown as they come. */
export function keySaid(text: string): string {
  return text.split("; ").map((part) => {
    if (/^logged in to .*: key saved in /.test(part)) return "Key saved, readable by you only";
    const trusted = /^(\S+) may see the code now \(trusted-providers\)$/.exec(part);
    if (trusted) return `${trusted[1]} may now see your code`;
    if (/^its models are in the model picker$/.test(part)) return "";
    // what the provider said to it (core 0.11), before it was saved
    const silent = /^not checked, (\S+) didn't answer$/.exec(part);
    if (silent) return `Not checked: ${silent[1]} didn't answer`;
    return part.charAt(0).toUpperCase() + part.slice(1);
  }).filter(Boolean).join(". ") + ".";
}

/** A key that is in the environment tazuna started with and not saved: the core says "key in this terminal only", the
 * terminal's words; the window has no terminal (review 18) */
const ENV_ONLY = "key in this terminal only";
const keyState = (k: string) => (k === ENV_ONLY ? "key from the environment only, not saved" : k);

/** Why something was not kept, without the system's number for it. */
const why = (text: string) => text.replace(/ \(os error \d+\)$/, "");
/** An amount for the cap as typed: "$5", "1.50", "1,50" (a comma and two digits are cents, "1,500" is not taken for one). */
const dollars = (typed: string) => typed.trim().replace(/^\$\s*/, "").replace(/^(\d+),(\d{1,2})$/, "$1.$2");
const amountText = (n: number) => n.toLocaleString("en-US", { useGrouping: false, maximumFractionDigits: 20 });

/** The settings the core keeps, each as one word: what was asked and what came back are compared by it. */
type Kept = "route" | "data" | "compact" | "reasoning" | "recall" | "warm" | "pause" | "firecrawl" | "cap";
const keptNow = (x: Settings): Record<Kept, string> => ({ route: x.route ? "on" : "off", data: x.data_any ? "any" : "trusted", compact: x.autocompact == null ? "default" : String(x.autocompact),
  reasoning: x.reasoning_as_text === "off" ? "off" : "auto", recall: x.recall === false ? "off" : "on", warm: x.keep_warm === false ? "off" : "on", pause: x.pause_at_limit ? "on" : "off", firecrawl: x.firecrawl === false ? "off" : "on", cap: x.spend_cap == null ? "none" : String(x.spend_cap) });

/** What was typed and not saved when Settings closed: there again when it opens (a key never is). */
const left: { cap?: string; hook?: { cwd: string; text: string }; server?: { name: string; target: string } } = {};

export function SettingsView({ onClose: shut, focus, items = [], onEnable, onEdit, onRemove, onChanged, chat, onModelServers, onBack, running = 0, models, onModels }: { onClose: () => void;
  /** the user's models, for the subagents' page, and to ask for them */
  models?: Models | null; onModels?: () => void;
  /** Settings again, after it closed with something typed and not saved */
  onBack?: () => void;
  /** the conversations working now: a reload of the window stops them */
  running?: number;
  /** opened from a plain chat: what is a project's alone (the command after each turn) says so, with no home-folder command */
  chat?: boolean;
  /** opened on this provider (the model picker's "No key yet"): its row in view, its key field open */
  focus?: string | null;
  /** opens the local model servers manager from Settings → Providers */
  onModelServers?: () => void } & PluginProps) {
  const [st, setSt] = useState<Settings | null>(null);
  // Claude Code: the first of your providers, signed in or how to sign in (core C1; Settings had no row for it)
  const [claude, checkClaude, checkingClaude] = useClaude();
  const [tab, setTabNow] = useState(() => normalizeTab(localStorage.getItem(TAB)));
  const setTab = (t: string) => { localStorage.setItem(TAB, t); aim.current = null; setPart(SUBAGENTS); setTabNow(t); };
  // the models' page has parts, named under it on the left: a click goes to one, and the one that is read is lit. It can be opened
  // on one ("/subagents", the limit under a price: "Models by job/Cost and files")
  const page = useRef<HTMLDivElement>(null), aim = useRef<string | null>(localStorage.getItem(TAB) === SUBAGENTS ? SUBAGENTS : localStorage.getItem(TAB)?.split("/")[1] ?? null), chosen = useRef(false), [part, setPart] = useState(aim.current ?? SUBAGENTS);
  const toPart = (p: string, slow: boolean) => {
    const el = page.current?.querySelector(`[data-part="${p}"]`); if (!el) return false;
    chosen.current = true; setPart(p);
    if (p === SUBAGENTS) page.current!.scrollTo({ top: 0, behavior: slow ? "smooth" : "auto" }); else el.scrollIntoView({ block: "start", behavior: slow ? "smooth" : "auto" });
    return true;
  };
  useEffect(() => { if (tab === JOBS_TAB && aim.current && toPart(aim.current, false)) aim.current = null; });
  // (a part near the page's end cannot come to its top: what was clicked stays lit until the page is moved by hand)
  const lit = () => { const box = page.current; if (tab !== JOBS_TAB || chosen.current || !box) return; const top = box.getBoundingClientRect().top + 60, all = [...box.querySelectorAll<HTMLElement>("[data-part]")];
    const now = box.scrollTop + box.clientHeight >= box.scrollHeight - 2 ? all[all.length - 1] : all.filter((e) => e.getBoundingClientRect().top <= top).pop() ?? all[0]; if (now) setPart(now.dataset.part!); };
  const byHand = () => { chosen.current = false; };
  // how the window looks (lib/chrome.ts keeps and applies it)
  const readLooks = () => ({ ground: groundNow(), groundAs: groundAs(), groundAt: groundAt(), sidebar: sidebarNow(), theme: localStorage.getItem(THEME) ?? "system", accent: accentNow(), zoom: localStorage.getItem(ZOOM) ?? "1", prose: localStorage.getItem(PROSE) ?? "serif",
    stats: localStorage.getItem(STATS) === "rows" ? "rows" : "tiles", numbers: localStorage.getItem(NUMBERS) ?? "under", live: localStorage.getItem(LIVE) === "off" ? "off" : "on" });
  const [looks, setLooks] = useState(readLooks);
  // changed here or by the keyboard (the theme, the text size)
  useEffect(() => { const on = () => setLooks(readLooks()); window.addEventListener("tz-looks", on); return () => window.removeEventListener("tz-looks", on); }, []);
  // eight choices gone on one click: it can be taken back
  const ownPicture = useRef<HTMLInputElement>(null), [picture, setPicture] = useState<string | null | undefined>();
  useEffect(() => { if (tab !== "Appearance") return; const read = () => void groundPicture().then((p) => setPicture(p ?? null)); read(); window.addEventListener(GROUND_PICTURE, read); return () => window.removeEventListener(GROUND_PICTURE, read); }, [tab]);
  const choosePicture = async (f?: File) => { if (!f) return; try { await keepGround(f); look(GROUND, "own"); } catch (e) { toast(e instanceof Error ? e.message : String(e), { kind: "error" }); } };
  const resetLooks = () => {
    const keys = [ACCENT, ZOOM, PROSE, STATS, NUMBERS, LIVE, THEME, GROUND, GROUND_AS, GROUND_AT, SIDEBAR], before = keys.map((k) => localStorage.getItem(k));
    for (const key of keys) localStorage.removeItem(key);
    look(THEME, "system");
    if (before.some((v, i) => v != null && !(keys[i] === THEME && v === "system"))) toast("Appearance is back to the defaults", { key: "looks", action: { label: "Undo", run: () => {
      keys.forEach((k, i) => (before[i] == null ? localStorage.removeItem(k) : localStorage.setItem(k, before[i]!)));
      look(THEME, before[6] ?? "system");
    } } });
  };
  // a provider's key field shows when asked for (seven open fields down the page read as a form to fill in)
  const [keyFor, setKeyFor] = useState<string | null>(focus ?? null);
  // the providers without a key (some seventy since core 0.1.196) folded under one line, searched by name or host
  const [more, setMore] = useState(!!focus && focus !== "Claude");
  // with no provider yet, the list is what Providers is for: open (review 20: "Add a key" landed on a folded list)
  useEffect(() => { if (st && !st.providers.some((p) => p.key)) setMore(true); }, [!!st]);
  const [find, setFind] = useState("");
  const dialog = useDialog();
  const [keys, setKeys] = useState<Record<string, string>>({});
  // Antseed's gateway as typed on its row while its key field is open (absent: the one in use, unchanged)
  const [gateways, setGateways] = useState<Record<string, string>>({});
  const [askAny, setAskAny] = useState(false);
  const [hotkey, setHotkey] = useState(() => localStorage.getItem(HOTKEY) ?? defaultHotkey);
  const [hotkeyNote, setHotkeyNote] = useState<{ text: string; bad?: boolean } | null>(null);
  const [cap, setCap] = useState<string | null>(left.cap ?? null);
  const [capSaved, setCapSaved] = useState(false);
  // Only an intentionally empty field removes a cap. Infinity serializes as JSON null.
  const amount = dollars(cap ?? "");
  const invalidCap = !!amount && (!/^(?:\d+\.?\d*|\.\d+)$/.test(amount) || !Number.isFinite(Number(amount)));
  const [hookSaved, setHookSaved] = useState(false);
  // A setting the core keeps: what was asked shows at once, with a spinner until the settings come back with it (an older
  // reply does not end it; the newest click wins). Where the core could not keep it, it says why; no word of it for 6 s, or
  // no core to ask, is "Not saved" too. `last`: what was asked, past its wait: a late reply that has it takes the note away.
  // (Auto-compact alone had this until 0.11.0: a cap that could not be written read "Saved", review 36.)
  const [waiting, setWaiting] = useState<Partial<Record<Kept, string>>>({}), waits = useRef(waiting), last = useRef<Partial<Record<Kept, string>>>({});
  const [refused, setRefused] = useState<Partial<Record<Kept, string>>>({});
  const asks = useRef<Partial<Record<Kept, number>>>({});
  const ended = (name: Kept, bad?: string) => {
    const { [name]: _, ...rest } = waits.current;
    setWaiting((waits.current = rest));
    setRefused(({ [name]: _, ...r }) => (bad == null ? r : { ...r, [name]: bad }));
    if (name === "cap" && bad == null) { setCap(null); setCapSaved(true); setTimeout(() => setCapSaved(false), 2500); }
  };
  const keep = (name: Kept, value: string, send: () => Promise<unknown>) => {
    const n = (asks.current[name] ?? 0) + 1;
    asks.current[name] = n;
    last.current[name] = value;
    setWaiting((waits.current = { ...waits.current, [name]: value }));
    setRefused(({ [name]: _, ...r }) => r);
    const mine = () => waits.current[name] != null && asks.current[name] === n;
    send().then(refresh, () => { if (mine()) ended(name, "tazuna isn't running in this conversation"); });
    setTimeout(() => { if (mine()) ended(name, ""); }, 6000);
  };
  const cameBack = (x: Settings) => {
    if (teamAsked.current) { teamAsked.current = false; setTeamBad(x.unsaved ? why(x.unsaved) : null); }
    const now = keptNow(x);
    for (const name of Object.keys(waits.current) as Kept[]) if (waits.current[name] === now[name]) ended(name); else if (x.unsaved) ended(name, why(x.unsaved));
    setRefused((r) => Object.fromEntries(Object.entries(r).filter(([name]) => last.current[name as Kept] !== now[name as Kept])));
  };
  // the helpers' settings: several values in one, so the page shows its own change until the core's comes back
  const [teamBad, setTeamBad] = useState<string | null>(null), teamAsked = useRef(false);
  const changeTeam = (c: TeamChange) => {
    teamAsked.current = true; setTeamBad(null);
    core.setTeam(c).then(refresh, () => { teamAsked.current = false; setTeamBad("tazuna isn't running in this conversation"); });
  };
  const saving = (name: Kept) => waiting[name] != null && <LoaderCircle size={12} strokeWidth={2} className="animate-spin text-faint" aria-label="Saving" />;
  const notSaved = (name: Kept) => refused[name] != null && <span role="status" className="block break-words text-bad">Not saved{refused[name] && `: ${refused[name]}`}</span>;
  const saveCap = () => {
    if (cap == null || invalidCap || waiting.cap != null) return;
    setCapSaved(false);
    keep("cap", amount ? String(Number(amount)) : "none", () => core.setSpendCap(amount ? Number(amount) : null));
  };
  const [mcp, setMcp] = useState<Mcp | null>(null);
  const [mcpState, setMcpState] = useState<Record<string, { ok?: boolean; text: string }>>({});
  // sign-ins (core oauth.rs): the one whose warning is being confirmed, each one's progress and outcome, the ChatGPT plan's
  // welcome (once, after the first sign-in that uses it: OpenAI's guidelines)
  const [confirming, setConfirming] = useState<string | null>(null);
  const [signing, setSigning] = useState<Record<string, SignIn>>({});
  const [welcome, setWelcome] = useState(false);
  const [adding, setAdding] = useState(left.server ?? { name: "", target: "" }), addAsk = useRef<string | null>(null);
  const [hook, setHook] = useState<Hook | null>(null);
  // each provider's ways to read its usage and the user's choice (core usage sources), what the console reader's visits
  // found, and a word on the last change (refused, signed out of a console)
  const [sources, setSources] = useState<Record<string, UsageSource>>({});
  const [learned, setLearned] = useState<Record<string, Learned | null>>({});
  const [usageNote, setUsageNote] = useState<{ provider: string; text: string; bad?: boolean } | null>(null);
  // the usage requests in flight (lib/health.ts askUsage), by the window's own number (`req`, said back on its reply): a
  // button waits until then, and a track request's choice is what the line shows until its own reply, so a reply to an
  // earlier click never puts the picker back (the user's recording: Console, then CLI, and it jumped back); let go after
  // 20 s or when the core exits
  const flight = useRef<Asked>(asked0);
  const [, setFlown] = useState(0);
  const fly = (a: Asked) => { flight.current = a; setFlown((n) => n + 1); };
  const pending = (provider: string, kind: string) => flight.current.pend.find((x) => x.provider === provider && x.kind === kind);
  const ask = (provider: string, kind: "track" | "check" | "save", send: (req: number) => Promise<unknown>, track?: { on: boolean; method: string }) => {
    const req = usageReq();
    setUsageNote(null);
    fly(askUsage(flight.current, { provider, kind, req, at: Date.now(), track }));
    setTimeout(() => fly(usageExpire(flight.current, Date.now())), 20_100);
    send(req).catch(() => fly({ ...flight.current, pend: flight.current.pend.filter((x) => x.req !== req) }));
  };
  const learn = (provider: string) => core.consoleLearned(provider).then((l) => setLearned((all) => ({ ...all, [provider]: l })), () => {});
  // the app's own version beside its core's: "tazuna 0.1.173" alone read as the terminal's
  const [appVersion, setAppVersion] = useState("");
  useEffect(() => { getVersion().then(setAppVersion).catch(() => {}); }, []);
  useEffect(() => {
    if (!st || !focus) return;
    const at = document.querySelector<HTMLElement>(`[data-key-for="${CSS.escape(focus)}"], [aria-label="${CSS.escape(focus)} key"], [data-sign-in="${CSS.escape(focus)}"]`);
    at?.scrollIntoView({ block: "center" });
    if (at?.tagName === "BUTTON") at.focus();
  }, [!!st, claude !== undefined]);
  // updates from here (until 0.1.58 only the sidebar's row, when one was found, and Cmd-K)
  const update = useUpdate();
  const [checking, setChecking] = useState(false);
  // a plugin read before it is enabled (its code and what it would register, from one read); sharing and the gallery
  const [reading, setReading] = useState<{ w: UserWidget; code: string; print: string; would: string } | null>(null);
  const [plugNote, setPlug] = useState({ text: "", bad: false });
  const setPlugNote = (text: string, bad = false) => setPlug({ text, bad });
  const [gallery, setGallery] = useState<{ items?: GalleryItem[]; error?: string } | null>(null);
  // the gallery entries asked for and not yet in: each answer is taken once (a second click or listener adds no copy)
  const asked = useRef(new Set<string>());
  const [, setAskedN] = useState(0);
  const read = async (w: UserWidget) => {
    const c = await widgets.code(w.id).catch(() => null);
    if (!c) { setPlugNote(`Could not read ${w.title}'s code.`, true); return; }
    // the code at once: the trial run takes up to 5 s
    setReading({ w, code: c.code, print: c.print, would: "Trying it in a sandbox…" });
    const r = await dryRun(w.id);
    // what a trial run saw it register: the plugin's own behaviour there, not a promise (it can act differently later)
    setReading((now) => (now?.w.id === w.id && now.print === c.print ? { ...now, would: r.error ? `In a trial run it failed: ${r.error}.` : `In a trial run it registered: ${summary(r.rec) || "nothing"}.` } : now));
  };
  const turn = (w: UserWidget, on: boolean) => Promise.resolve(onEnable?.(w, on)).then(() => true, (e) => { setPlugNote(`${w.title} is not ${on ? "on" : "off"}: ${e}`, true); return false; });
  const arrived = (id: string | null, from: string) => {
    if (!id) return;
    onChanged?.();
    setPlugNote(`Added ${id} from ${from}. A plugin stays off until you read its code and enable it; a panel shows at once, sandboxed.`);
  };
  const [hookCmd, setHookCmd] = useState<string | null>(null), hookAsk = useRef<string | null>(null);
  const saveHook = () => {
    if (hookCmd == null) return;
    hookAsk.current = hookCmd.trim();
    core.hook(hookAsk.current).catch(() => { hookAsk.current = null; setHook((h) => h && { ...h, note: "Not saved: tazuna isn't running in this conversation" }); });
  };
  const canAdd = !!adding.name.trim() && !!adding.target.trim();
  // one of that name is there: it would go, with its login and what was written by hand in mcp.json
  const taken = !!mcp?.servers.some((m) => m.name === adding.name.trim());
  // the fields are emptied once the core took it: a refused name or a list it cannot write left nothing to correct
  const addServer = () => {
    addAsk.current = adding.name.trim();
    core.mcpAdd(addAsk.current, adding.target.trim()).catch(() => { addAsk.current = null; setMcp((m) => m && { ...m, note: "Not added: tazuna isn't running in this conversation" }); });
  };
  const dropAsk = useRef<{ name: string; tid: string } | null>(null);
  const removeServer = (name: string) => { dropAsk.current = { name, tid: core.now() }; core.mcpRemove(name).catch(() => { dropAsk.current = null; }); };
  const saveHotkey = (chord: string) => core.hotkey(chord)
    .then(() => { localStorage.setItem(HOTKEY, chord); setHotkey(chord); setHotkeyNote({ text: chord ? "Saved." : "Off." }); })
    // the shell says why; the one before is wanted back (off while the keys were pressed)
    .catch((e) => { core.hotkey(hotkey).catch(() => {}); setHotkeyNote({ text: `Not set: ${e}.${hotkey ? ` ${chordSaid(hotkey, onMac)} stays.` : ""}`, bad: true }); });
  const hearHotkey = (on: boolean, why?: string) => {
    setHotkeyNote(!on ? null : why ? { text: `${why}.`, bad: true } : { text: `Press the keys you want.${hotkey ? ` Esc keeps ${chordSaid(hotkey, onMac)}.` : ""}` });
    if (!why) core.hotkey(on ? "" : hotkey).catch(() => {});
  };
  const refresh = () => core.settings().catch(() => {});
  // closed with something typed and not saved: said, and kept for when it opens again
  const unsaved = useRef<() => string[]>(() => []);
  unsaved.current = () => {
    // (one that is on its way counts as saved)
    left.cap = cap != null && waiting.cap == null && amount !== (st?.spend_cap == null ? "" : amountText(st.spend_cap)) ? cap : undefined;
    const hookLeft = hook && hookCmd != null && hookAsk.current == null && hookCmd.trim() !== (hook.after_turn ?? "");
    // one typed for another project stays its own
    left.hook = hookLeft ? { cwd: hook.cwd, text: hookCmd } : left.hook?.cwd !== hook?.cwd ? left.hook : undefined;
    left.server = addAsk.current == null && (adding.name.trim() || adding.target.trim()) ? adding : undefined;
    return [left.cap != null && "the cap", hookLeft && "the project hook", left.server && "the MCP server",
      ...Object.entries(keys).filter(([p, k]) => k.trim() && !(signing[p] && signing[p].ok == null)).map(([p]) => `the key for ${p}`)].filter((x): x is string => !!x);
  };
  const onClose = () => {
    const names = unsaved.current();
    shut();
    if (names.length) toast(`Not saved: ${andList(names)}`, { key: "unsaved", ...(onBack && { action: { label: "Back to Settings", run: onBack } }) });
  };
  // asked once when opened (the window re-renders on every streamed view, with a new onClose each time)
  const close = useRef(onClose);
  close.current = onClose;
  // Escape steps out of inline sub-states (plugin code review, provider sign-in confirm, key field) before closing Settings
  const [dropping, setDropping] = useState<string | null>(null), [reloading, setReloading] = useState<boolean | null>(null);
  const subStateRef = useRef({ reading: false, confirming: false, asking: false, keyFor: null as string | null });
  subStateRef.current = { reading: !!reading, confirming: !!confirming, asking: !!dropping || reloading != null || askAny, keyFor };
  useEffect(() => {
    const off = core.onSettings((x) => { setSt(x); cameBack(x); });
    // (one that is tried before it is picked says so as that begins, and how it went)
    const jobs = core.onJobs((j) => setSt((s) => s && { ...s, jobs: j }));
    const offMcp = core.onMcp((m) => {
      setMcp(m.note && (addAsk.current || dropAsk.current) ? { ...m, note: `Not ${addAsk.current ? "added" : "removed"}: ${m.note}` } : m);
      // off the list, and back on it with its login (the conversation that took it off has them)
      const gone = dropAsk.current;
      dropAsk.current = null;
      if (gone && !m.servers.some((s) => s.name === gone.name)) toast(`Removed ${gone.name}`, { key: "mcp", action: { label: "Undo", run: () => {
        core.mcpRestoreIn(gone.tid).catch(() => toast(`${gone.name} could not be put back: that conversation is closed`, { kind: "error" })); } } });
      const name = addAsk.current;
      addAsk.current = null;
      if (!name || m.note) return;
      setAdding({ name: "", target: "" });
      setMcpState((all) => ({ ...all, [name]: { text: "connecting…" } }));
    });
    const offStatus = core.onMcpStatus((m) => setMcpState((all) => ({ ...all, [m.name]: m })));
    const offHook = core.onHook((h) => {
      const asked = hookAsk.current;
      setHook(asked != null && h.note ? { ...h, note: `Not saved: ${h.note}` } : h);
      hookAsk.current = null;
      if (asked == null) { if (left.hook?.cwd === h.cwd) setHookCmd((c) => c ?? left.hook!.text); return; }
      if (h.note || (h.after_turn ?? "") !== asked) return;
      setHookCmd(null); setHookSaved(true); setTimeout(() => setHookSaved(false), 2500);
    });
    const offSign = core.onSignIn((m) => {
      setSigning((all) => ({ ...all, [m.provider]: m }));
      // a key taken: its field closes; one refused stays there to be put right
      if (m.ok) closeKey(m.provider);
      if (m.ok != null && removing.current === m.provider) {
        removing.current = null;
        if (m.ok) { setSigning(({ [m.provider]: _, ...rest }) => rest); toast(`${m.provider}: ${m.text}`, { key: "key" }); }
      }
      if (m.ok != null) { core.settings().catch(() => {}); core.models().catch(() => {}); }
      if (m.first) setWelcome(true);
    });
    const offGallery = core.onGallery(setGallery), offItem = core.onGalleryItem((g) => {
      if (g.file && !asked.current.delete(g.file)) return;
      setAskedN((n) => n + 1);
      if (g.error || !g.text) { setPlugNote(`The gallery entry did not come: ${g.error ?? "empty"}`, true); return; }
      widgets.importText(g.text).then((id) => arrived(id, "the gallery")).catch((e) => setPlugNote(`Not added: ${e}`, true));
    });
    const offSources = core.onUsageSources((list, error, req) => {
      // a reply answers its request and every one before it; a refusal is said on its own request's row
      const { a, provider } = usageAnswer(flight.current, req);
      if (a !== flight.current) fly(a);
      if (error && provider) setUsageNote({ provider, text: error, bad: true });
      if (!list) return;
      setSources(Object.fromEntries(list.map((x) => [x.provider, x])));
      for (const x of list) if (x.methods.some((m) => m.id === "console")) learn(x.provider);
    });
    const offConsole = core.onConsoleClosed(learn), offExit = core.onExit(() => {
      fly(asked0);
      setSigning((all) => Object.fromEntries(Object.entries(all).map(([p, s]) => [p, s.ok == null ? { ...s, ok: false, text: "Not done: tazuna stopped in this conversation" } : s])));
    });
    core.usageSources().catch(() => {});
    refresh();
    core.mcp().catch(() => {});
    core.hook().catch(() => {});
    const esc = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      if (document.querySelector("[aria-labelledby=plan-welcome], [data-job-models][role=dialog], [aria-label$=' key']:focus, [data-listens]")) return;
      // a menu or the model picker over the page closes alone
      if (document.querySelector("[role=menu], [role=dialog][aria-label='Model and effort']")) return;
      // only out of one that is on screen: one left open on another page, or under the folded More providers, took the first
      // Escape and nothing one could see happened (review 55); a key typed there is said as Settings closes ("Not saved")
      const st_ = subStateRef.current, seen = (k: string) => !!document.querySelector(`[data-inner=${k}]`);
      if (st_.reading && seen("reading")) { e.preventDefault(); e.stopPropagation(); setReading(null); return; }
      if (st_.confirming && seen("confirming")) { e.preventDefault(); e.stopPropagation(); setConfirming(null); return; }
      if (st_.asking && seen("asking")) { e.preventDefault(); e.stopPropagation(); setDropping(null); setReloading(null); setAskAny(false); return; }
      if (st_.keyFor && seen("key")) { e.preventDefault(); e.stopPropagation(); closeKey(st_.keyFor); return; }
      e.preventDefault(); e.stopPropagation(); close.current();
    };
    window.addEventListener("keydown", esc, true);
    return () => { for (const o of [off, jobs, offMcp, offStatus, offHook, offGallery, offItem, offSign, offSources, offConsole, offExit]) o.then((f) => f()); window.removeEventListener("keydown", esc, true); };
  }, []);
  // opened before the conversation's core runs (at a start), the ask is dropped: asked again each second until it answers,
  // as Setup does (it read "Loading…" for good; review 36). `slow`: no answer yet after 4 of them
  const [slow, setSlow] = useState(false);
  useEffect(() => {
    if (st) return;
    let n = 0;
    const t = setInterval(() => { if (++n === 4) setSlow(true); refresh(); core.mcp().catch(() => {}); core.hook().catch(() => {}); core.usageSources().catch(() => {}); }, 1000);
    return () => { clearInterval(t); setSlow(false); };
  }, [!!st]);
  // `key` given: what to send whatever the field holds ("" for Mistral's "Yes": keep the key it has); how it went comes
  // back as a `signin` line for the row
  const save = async (name: string, key = keys[name] ?? "") => {
    if (signing[name] && signing[name].ok == null) return;
    // the provider is asked first (core 0.11): a second or two
    setSigning((all) => ({ ...all, [name]: { provider: name, text: key.trim() ? "Checking the key…" : "Saving…" } }));
    // a gateway's row sends its gateway field too: the core saves it when it changed
    const gw = st?.providers.find((p) => p.name === name)?.gateway;
    await core.login(name, key, gw != null ? gateways[name] ?? gw : undefined)
      .catch(() => setSigning((all) => ({ ...all, [name]: { provider: name, ok: false, text: "Not saved: tazuna isn't running in this conversation" } })));
  };
  const removing = useRef<string | null>(null);
  const removeKey = (p: Provider) => {
    removing.current = p.name;
    setDropping(null); closeKey(p.name);
    setSigning((all) => ({ ...all, [p.name]: { provider: p.name, text: "Removing…" } }));
    core.removeKey(p.name).catch(() => setSigning((all) => ({ ...all, [p.name]: { provider: p.name, ok: false, text: "Not removed: tazuna isn't running in this conversation" } })));
  };
  // a key field closed (Cancel, Escape, saved): what was typed in it goes, so nothing abandoned is sent later
  const closeKey = (name: string) => { setKeys((k) => ({ ...k, [name]: "" })); setGateways(({ [name]: _, ...rest }) => rest); setKeyFor((k) => (k === name ? null : k)); setDropping(null); };
  // something to save on a row: a key typed, or (Antseed) its gateway changed
  const savable = (p: Provider) => !busy(p) && (!!keys[p.name]?.trim() || p.gateway != null && gateways[p.name] != null && gateways[p.name].trim() !== p.gateway);
  // a Gemini CLI account's Google Cloud project, typed on its row when its sign-in said it needs one
  const [projects, setProjects] = useState<Record<string, string>>({});
  const input = "rounded-md border border-line-strong bg-card px-2 py-1 font-mono text-[12px] text-ink outline-none focus:border-accent placeholder:font-sans placeholder:text-faint";
  const button = quietButton;
  const trusted = st?.providers.filter((p) => p.trusted && !p.local).map((p) => p.name) ?? [];
  const safe = (on: boolean) => { if (on) localStorage.setItem("tazuna.safe", "1"); else localStorage.removeItem("tazuna.safe"); location.reload(); };
  // the code to read, in view: under a long list it opened below the edge
  const shown = (el: HTMLElement | null) => { if (el && el !== seen.current) { seen.current = el; el.scrollIntoView({ block: "nearest" }); } };
  const seen = useRef<HTMLElement | null>(null);
  // Yours: the providers with a key and the model servers running here; the rest under More providers
  const yours = st?.providers.filter((p) => p.key || p.local) ?? [], others = st?.providers.filter((p) => !p.key && !p.local) ?? [];
  const found = others.filter((p) => matchesWords(find, `${p.name} ${p.host}`));
  const signIn = (p: Provider, other = false) => {
    setConfirming(null);
    setSigning((all) => ({ ...all, [p.name]: { provider: p.name, text: "Starting…" } }));
    (other ? core.signInOther(p.name) : core.signIn(p.name, p.warn, p.needs_project != null ? projects[p.name] ?? p.needs_project : undefined)).catch(() => {});
  };
  const busy = (p: Provider) => !!signing[p.name] && signing[p.name].ok == null;
  // tracked or not, and how: the choice shown at once and kept until its own reply (latest wins)
  const track = (u: UsageSource, on: boolean, method: string) => ask(u.provider, "track", (req) => core.usageTrack(u.provider, on, method, req), { on, method });
  const allow = (u: UsageSource, a: Allowance | null) => ask(u.provider, "save", (req) => core.usageAllowance(u.provider, a, req));
  const check = (u: UsageSource) => { if (!pending(u.provider, "check")) ask(u.provider, "check", (req) => core.usageSources(req, u.provider)); };
  // the usage line: on your providers' rows, on a console's without a key too (it reads with a sign-in), and on any other
  // row while it is tracked; a track request in flight shows its choice
  const usageOf = (p: Provider) => {
    const u = sources[p.name], t = pending(p.name, "track")?.track;
    return u && (p.key || p.local || u.track.on || u.methods.some((m) => m.id === "console")) ? (t ? { ...u, track: t } : u) : undefined;
  };
  const provider = (p: Provider) => (
    <Row key={p.name} title={p.name} below={usageOf(p) && <UsageLine u={usageOf(p)!} learned={learned[p.name]} track={track} allow={allow} check={check} refreshLearned={learn}
      busy={{ track: !!pending(p.name, "track"), check: !!pending(p.name, "check"), save: !!pending(p.name, "save") }}
      note={usageNote?.provider === p.name ? usageNote : null} say={(text, bad) => setUsageNote({ provider: p.name, text, bad })} />} note={<>{/* one line: with the key field open, "managed key (tazuna subrouter --manage)" broke inside "--manage" */}
      <span title={p.key === ENV_ONLY ? "Set in the environment tazuna started with: Save it keeps it for every start" : p.key || p.host}
        className={`block truncate ${p.plan_off || p.unsure ? "text-warn" : p.key ? "text-ok" : "font-mono text-[11.5px] text-faint"}`}>{p.key ? capital(keyState(p.key)) : p.host}</span>
      {/* its terms, quiet; in the warning colour only where the account may be at risk or it may refuse tazuna */}
      {p.note && <span className={`block ${p.warn ? "text-warn" : "text-faint"}`}>{p.note}</span>}
      {/* Antseed: the gateway its key is for (this machine's, or one the user runs elsewhere) */}
      {p.gateway != null && <span title={p.gateway} className="block truncate font-mono text-[11.5px] text-faint">Gateway: {p.gateway}</span>}
      {/* a key the core cannot price for sure (Mistral's MISTRAL_API_KEY from the environment) */}
      {p.hint && <span className="block text-warn">{p.hint}</span>}
      {/* Mistral's key kept from before under Mistral Vibe: asked on both rows */}
      {p.unsure === "old_vibe" && p.name === "Mistral" && <span className="block text-warn">The key saved for both before stays under Mistral Vibe, unused: is it your Vibe key?</span>}
      {dropping === p.name && <span className="block text-warn">Remove the saved key?{p.shares?.length ? ` ${andList(p.shares)} ${p.shares.length === 1 ? "uses" : "use"} it too.` : ""}</span>}
      {/* a sign-in: what to do now (a code to type, the browser tab), then how it went; a key's save, how it went */}
      {signing[p.name] && <span role="status" className={`block ${signing[p.name].ok === false ? "text-bad" : signing[p.name].ok ? "text-ok" : "text-ink-2"}`}>{signing[p.name].ok ? keySaid(signing[p.name].text) : capital(why(signing[p.name].text))}
        {/* a key that opened a provider's models: straight to them (review 16) */}
        {signing[p.name].ok && /its models are in/.test(signing[p.name].text) && <button onClick={() => { onClose(); setTimeout(() => window.dispatchEvent(new Event(PICK_MODEL)), 0); }}
          className="ml-2 font-medium text-accent-ink hover:underline">Choose a model</button>}</span>}</>}>
      {/* the Google Cloud project a Gemini CLI account needs, before signing in again */}
      {p.needs_project != null && !p.key && <input value={projects[p.name] ?? p.needs_project} onChange={(e) => setProjects((all) => ({ ...all, [p.name]: e.target.value }))}
        aria-label={`${p.name} Google Cloud project`} placeholder="Google Cloud project ID" autoComplete="off" spellCheck={false} className={`w-44 ${input}`} />}
      {p.sign_in && <>
        {confirming === p.name ? <>
          <button data-inner="confirming" onClick={() => setConfirming(null)} className={quietButton}>Cancel</button>
          <button autoFocus onClick={() => signIn(p)} className={accentButton}>I understand, sign in</button>
        </> : p.key ? <>
          {/* plan use declined at the consent page: a sign-in that asks for it again; ChatGPT: another account in its place */}
          {p.plan_off ? <button disabled={busy(p)} onClick={() => signIn(p)} className={button}>Allow plan use</button>
            : p.sign_in === "chatgpt" && <button disabled={busy(p)} onClick={() => signIn(p, true)} className={button}>Other account</button>}
          <button disabled={busy(p)} onClick={() => { setSigning((all) => ({ ...all, [p.name]: { provider: p.name, text: "Signing out…" } })); core.signOut(p.name).catch(() => {}); }}
            data-sign-in={p.name} className={button}>Sign out</button>
        </>
        // Devin's `devin auth login` under way: it can be stopped
        : busy(p) && p.sign_in === "devin" ? <button onClick={() => core.signInCancel(p.name).catch(() => {})} className={quietButton}>Cancel</button>
        // OpenAI's wording for its sign-in button; a warning to confirm first where the sign-in sends another app's identity
        : <button disabled={busy(p)} onClick={() => (p.warn && !p.confirmed ? setConfirming(p.name) : signIn(p))} data-sign-in={p.name}
          className={button}>{p.sign_in === "chatgpt" ? "Continue with ChatGPT" : "Sign in"}</button>}
        <button onClick={() => core.openKeyPage(p.page).catch((e) => toast(`Could not open ${p.place}: ${e}`, { kind: "error" }))} aria-label={`Open ${p.place}`} title={`Open ${p.place}`} className="grid size-6 place-items-center rounded text-muted hover:text-ink"><ExternalLink size={14} strokeWidth={1.5} /></button>
      </>}
      {!p.local && !p.sign_in && <>
        {dropping === p.name ? <>
          <button data-inner="asking" onClick={() => setDropping(null)} className={quietButton}>Cancel</button>
          <button autoFocus onClick={(e) => { if (e.detail < 2) removeKey(p); /* not by the second half of a double click */ }} className={accentButton}>Remove key</button>
        </> : keyFor === p.name ? <>
          {/* Antseed's gateway: this machine's, or the address of one the user runs elsewhere (its key comes from its console) */}
          {p.gateway != null && <input value={gateways[p.name] ?? p.gateway} onChange={(e) => setGateways((g) => ({ ...g, [p.name]: e.target.value }))}
            onKeyDown={(e) => { if (e.key === "Enter" && savable(p)) save(p.name); }} aria-label={`${p.name} gateway`} title="The gateway's address, as https://gateway.example.com; empty: this machine's"
            placeholder="Gateway (empty: this machine's)" autoComplete="off" spellCheck={false} className={`w-56 ${input}`} />}
          <input autoFocus type="password" value={keys[p.name] ?? ""} onChange={(e) => setKeys((k) => ({ ...k, [p.name]: e.target.value }))}
            onKeyDown={(e) => { if (e.key === "Enter" && savable(p)) save(p.name); if (e.key === "Escape") { e.stopPropagation(); closeKey(p.name); } }} aria-label={`${p.name} key`}
            placeholder={p.key ? (p.gateway != null ? "Paste a new key (empty: keep it)" : "Paste a new key") : `Paste a key${p.example ? ` (${p.example})` : ""}`} autoComplete="off" spellCheck={false} className={`w-56 ${input}`} />
          <button disabled={!savable(p)} onClick={() => save(p.name)} className={button}>Save</button>
          {p.saved && <button onClick={() => setDropping(p.name)} className={button}>Remove…</button>}
          <button data-inner="key" onClick={() => closeKey(p.name)} className={quietButton}>Cancel</button>
        </> : <>
          {/* the same key on Mistral and Mistral Vibe: the row's line asks which it is; yes keeps it here (nothing typed is sent)
            and takes it off the other. Kept from before under Mistral Vibe: yes confirms it there, remove takes it out */}
          {p.unsure === "pair" && <button onClick={() => save(p.name, "")} data-key-for={p.name} className={button}>Yes</button>}
          {p.unsure === "old_vibe" && <>
            <button onClick={() => save("Mistral Vibe", "")} data-key-for={p.name} className={button}>Yes</button>
            <button onClick={() => { core.removeKey("Mistral Vibe").catch(() => {}); refresh(); }} className={button}>Remove it</button>
          </>}
          {/* nothing typed saves the key the environment has (core: a login with no key and the key only there) */}
          {p.key === ENV_ONLY && <button onClick={() => save(p.name, "")} title="Keep this key for every start, readable by you only" className={button}>Save it</button>}
          <button onClick={() => setKeyFor(p.name)} className={button}>{p.key ? (p.gateway != null ? "Change" : "Change key") : "Add key"}</button>
        </>}
        <button onClick={() => core.openKeyPage(p.page).catch((e) => toast(`Could not open ${p.place}: ${e}`, { kind: "error" }))} aria-label={`Make a key in ${p.place}`} title={`Make a key in ${p.place}`} className="grid size-6 place-items-center rounded text-muted hover:text-ink"><ExternalLink size={14} strokeWidth={1.5} /></button>
      </>}
    </Row>
  );
  return (
    <div onMouseDown={onClose} className="tz-fade fixed inset-0 z-30 grid place-items-center bg-scrim p-10">
      <div ref={dialog} role="dialog" aria-modal="true" aria-label="Settings" tabIndex={-1} onMouseDown={(e) => e.stopPropagation()} className={`${dialogShell(860)} h-[620px] flex-row!`}>
        <nav aria-label="Settings" className="flex w-[196px] flex-none flex-col gap-0.5 overflow-y-auto border-r border-line-soft bg-sidebar px-2 pb-3 pt-2.5">
          <div className="px-2.5 pb-2.5 pt-px font-medium">Settings</div>
          {SETTINGS_TABS.map(([t, Icon]) => (
            <Fragment key={t}><button onClick={() => setTab(t)} aria-current={t === tab ? "page" : undefined}
              className={`flex items-center gap-2 rounded-md px-2.5 py-[6px] text-left text-[13px] ${t === tab ? "bg-selected font-medium text-ink" : "text-ink-2"}`}>
              <Icon size={14} strokeWidth={1.5} className={`flex-none ${t === tab ? "text-accent-ink" : "text-faint"}`} aria-hidden="true" />
              <span>{t}</span>
            </button>
            {t === JOBS_TAB && tab === t && <div role="group" aria-label={`Parts of ${t}`} className="tz-fade mb-1 ml-[17px] flex flex-col border-l border-line-soft pl-[7px]">
              {partsOf(st?.jobs).map((p) => <button key={p} onClick={() => toPart(p, !matchMedia("(prefers-reduced-motion: reduce)").matches)} aria-current={p === part ? "location" : undefined}
                className={`rounded-md px-2 py-[4px] text-left text-[12.5px] hover:bg-hover ${p === part ? "font-medium text-ink" : "text-muted"}`}>{p}</button>)}</div>}
            </Fragment>
          ))}
        </nav>
        <div className="flex min-w-0 flex-1 flex-col">
        <div className="flex items-center border-b border-line-soft py-2.5 pl-6 pr-4">
          <span className="flex-1 font-medium">{tab}</span>
          <button onClick={onClose} title="Close (Esc)" aria-label="Close" className="grid size-6 place-items-center rounded text-muted hover:bg-hover"><X size={15} strokeWidth={1.5} /></button>
        </div>
        <div key={tab} ref={page} onScroll={lit} onWheel={byHand} onPointerDown={byHand} onKeyDown={byHand} className="tz-tiles flex-1 overflow-auto bg-main px-6 pb-7 pt-5">
          <TabCtx.Provider value={tab}>
          {tab === "Phone" && <PhoneSettings />}
          {tab === "Sync" && <SyncSettings />}
          {tab === "Appearance" && <div className="mb-4 flex items-center gap-3 rounded-lg border border-line bg-card px-3.5 py-3">
            <Mark size={24} />
            <div className="min-w-0 flex-1">
              <div className="mb-1 text-[11.5px] font-medium text-accent-ink">Preview</div>
              <div className="prose-answer">Your answers will look like this, with <code>inline code</code>.</div>
            </div>
            <button type="button" className={quietButton} onClick={resetLooks}>Reset appearance</button>
          </div>}
          <Section title="Appearance">
            {/* the labels and the controls say it: no line under each (design review 14) */}
            <Row title="Theme">
              <Segmented label="Theme" value={looks.theme} options={[["system", "System"], ["light", "Light"], ["dark", "Dark"]]} onChange={(v) => look(THEME, v)} />
            </Row>
            {/* design review 13 (D2): the accents, each drawn for both themes; a swatch shows the theme's own (styles.css) */}
            <Row title="Accent">
              <Swatches label="Accent" value={looks.accent} options={ACCENTS} onChange={(v) => look(ACCENT, v)} />
            </Row>
            <Row title="Background">
              <Segmented label="Background" value={looks.ground} options={[["dots", "Dots"], ["own", "Your picture"], ["plain", "Plain"], ["sheet", "Sheet"]]} onChange={(v) => { if (v === "own" && !picture) ownPicture.current?.click(); else look(GROUND, v); }} />
              <input ref={ownPicture} type="file" accept="image/*" aria-label="A picture for the background" className="hidden" onChange={(e) => { const f = e.target.files?.[0]; e.target.value = ""; void choosePicture(f); }} />
            </Row>
            {looks.ground === "own" && <>
              <Row title="Your picture">
                <span className="flex items-center gap-2">
                  {picture && <img src={picture} alt="The picture chosen" className="h-[30px] w-12 flex-none rounded-md object-cover" />}
                  <button type="button" className={quietButton} onClick={() => ownPicture.current?.click()}>{picture ? "Change…" : "Choose…"}</button>
                  {picture && <button type="button" className={quietButton} onClick={() => { look(GROUND, "dots"); void dropGround(); }}>Remove</button>}
                </span>
              </Row>
              <Row title="Picture style">
                <span className="flex items-center gap-2">
                  <Segmented label="Picture style" value={looks.groundAs} options={[["dots", "In dots"], ["photo", "As it is"]]} onChange={(v) => look(GROUND_AS, v)} />
                  <Segmented label="Strength" value={looks.groundAt} options={[["soft", "Soft"], ["medium", "Medium"], ["strong", "Strong"]]} onChange={(v) => look(GROUND_AT, v)} />
                </span>
              </Row>
            </>}
            {looks.ground !== "sheet" && <Row title="Sidebar">
              <Segmented label="Sidebar" value={looks.sidebar} options={[["slim", "Slim"], ["full", "Full"]]} onChange={(v) => look(SIDEBAR, v)} />
            </Row>}
            <Row title="Text size">
              <Segmented label="Text size" value={looks.zoom} options={TEXT_SIZES} onChange={(v) => look(ZOOM, v)} />
            </Row>
            <Row title="Answers">
              <Segmented label="Answers" value={looks.prose} options={[["serif", "Serif"], ["sans", "Sans"]]} onChange={(v) => look(PROSE, v)} />
            </Row>
            {/* the work panel's Stats: tiles, or rows on the desk (design review 14, S4 of mockups/v12.html) */}
            <Row title="Stats">
              <Segmented label="Stats" value={looks.stats} options={[["tiles", groundNow() === "sheet" ? "Tiles" : "Charts"], ["rows", "Rows"]]} onChange={(v) => look(STATS, v)} />
            </Row>
            {/* the conversation's numbers: the composer's strip, or the status bar, or nowhere (design review 14, mockups/v13.html) */}
            <Row title="Conversation numbers">
              <Segmented label="Conversation numbers" value={looks.numbers} options={[["under", "Under the box"], ["above", "Above the box"], ["bar", "In the status bar"], ["off", "Off"]]}
                onChange={(v) => look(NUMBERS, v)} />
            </Row>
            {/* they and the Stats count every frame while a reply streams, or move as each model call ends */}
            <Row title="Live stats">
              <Segmented label="Live stats" value={looks.live} options={[["on", "On"], ["off", "Off"]]} onChange={(v) => look(LIVE, v)} />
            </Row>
          </Section>
          {!st && tab !== "Appearance" && tab !== "About" && <div role="status" className="mb-6 text-[12.5px] text-faint">{!slow ? "Loading…"
            : "tazuna isn't answering in this conversation, so its settings can't be read. Send a message there to start it again, or open another conversation."}</div>}
          {st && <>
            {tab === JOBS_TAB && <JobSettings jobs={st.jobs} team={st.team} models={models ?? null} onModels={onModels} onTeam={changeTeam} teamBad={teamBad} unsaved={st.jobs ? st.unsaved : null} onPick={(job, id) => void core.pickJob(job, id)} onAskFrom={(d) => void core.askFrom(d)} onClear={() => void core.clearMade()} onProviders={() => setTab("Providers")} />}
            {/* General: routing, agent behavior, global quick chat, and project after-turn hook */}
            <Section title="General" label="Behavior and routing">
              <Row title="Answer general questions as a chat" note={<>Inside a project, a question that is not about the code gets a chat answer. Off: everything you send goes to the agent.{notSaved("route")}</>}>
                {saving("route")}
                <Switch label="Answer general questions as a chat" on={(waiting.route ?? (st.route ? "on" : "off")) === "on"} onChange={(on) => keep("route", on ? "on" : "off", () => core.setRoute(on))} />
              </Row>
              {st.recall !== undefined && <Row title="Look up earlier conversations" note={<>When you refer to earlier work, the agent can search this project's past conversations. What it reads goes to the model you use. Applies to new conversations.{notSaved("recall")}</>}>
                {saving("recall")}
                <Switch label="Look up earlier conversations" on={(waiting.recall ?? keptNow(st).recall) === "on"} onChange={(on) => keep("recall", on ? "on" : "off", () => core.setRecall(on))} />
              </Row>}
              {st.autocompact !== undefined && <Row title="Auto-compact" note={<>Summarise older turns automatically once context reaches this share of the window.{notSaved("compact")}</>}>
                {saving("compact")}
                {/* a percent of the user's own, written in its file, is a key of its own: nothing was chosen */}
                <Segmented label="Auto-compact" value={waiting.compact ?? keptNow(st).compact}
                  options={[["default", "Default"], ...[...new Set([50, 70, 80, 90, ...(st.autocompact != null ? [st.autocompact] : [])])].sort((a, b) => a - b).map((p) => [String(p), `${p}%`] as const)]}
                  onChange={(v) => keep("compact", v, () => core.setAutocompact(v === "default" ? null : Number(v)))} />
              </Row>}
              {st.keep_warm !== undefined && <Row title="Keep Claude's cache warm" note={<>Leave a large conversation open and its cache lasts about 2½ hours instead of one, so coming back doesn't store it all again. Uses a little of your plan or API credit.{notSaved("warm")}</>}>
                {saving("warm")}
                <Switch label="Keep Claude's cache warm" on={(waiting.warm ?? keptNow(st).warm) === "on"} onChange={(on) => keep("warm", on ? "on" : "off", () => core.setKeepWarm(on))} />
              </Row>}
              {st.pause_at_limit !== undefined && <Row title="Pause Claude at 99% of the plan" note={<>Once 99% of your 5 hours or your week is used, Claude's chats wait between two steps and go on by themselves after the reset, while tazuna is open. Off, they run until the plan is used up, or into paid extra usage.{notSaved("pause")}</>}>
                {saving("pause")}
                <Switch label="Pause Claude at 99% of the plan" on={(waiting.pause ?? keptNow(st).pause) === "on"} onChange={(on) => keep("pause", on ? "on" : "off", () => core.setPauseAtLimit(on))} />
              </Row>}
              {st.reasoning_as_text !== undefined && <Row title="Send earlier reasoning back as text" note={<>Faster and cheaper; slightly less thorough.{notSaved("reasoning")}</>}>
                {saving("reasoning")}
                <Switch label="Send earlier reasoning back as text" on={(waiting.reasoning ?? keptNow(st).reasoning) !== "off"} onChange={(on) => keep("reasoning", on ? "auto" : "off", () => core.setReasoningAsText(on ? "auto" : "off"))} />
              </Row>}
            </Section>
          </>}
            <Section title="General" label="Quick chat">
              <Row title="Global shortcut" note={hotkeyNote ? <span role="status" className={hotkeyNote.bad ? "text-bad" : undefined}>{hotkeyNote.text}</span> : "Brings tazuna up with a new chat, from any app. Press it here to record another."}>
                <ShortcutKeys keys={hotkey} onSet={saveHotkey} onListen={hearHotkey} />
              </Row>
            </Section>
          {st && <>
            {hook && (
              <Section title="General" label="Project hook" note={chat ? <>A command of yours for a project, such as a formatter, run after each turn that changed files at no token cost.</>
                : <>Runs in <span className="font-mono">{hook.cwd}</span> after each turn that changed files, at no token cost. Kept in your settings, never the repository's.</>}>
                {chat ? <div className="px-4 py-3 text-[12.5px] text-muted">For projects only: open a project, then set its command here.</div> : <>
                <div className="flex items-center gap-2 px-4 py-3">
                  <input value={hookCmd ?? hook.after_turn ?? ""} onChange={(e) => { setHookCmd(e.target.value); setHookSaved(false); }} placeholder="none, e.g. cargo fmt" aria-label="Command after each turn"
                    spellCheck={false} onKeyDown={(e) => { if (e.key === "Enter") saveHook(); }} className={`min-w-0 flex-1 ${input}`} />
                  {hookSaved && <span role="status" className="text-[12px] text-ok">Saved</span>}
                  <button disabled={hookCmd == null} onClick={saveHook} className={button}>Save</button>
                </div>
                {hook.note && <div role="status" className="break-words px-4 py-2.5 text-[12px] text-bad">{why(hook.note)}</div>}
                </>}
              </Section>
            )}

            {st.keys_error && <Section title="Providers"><div role="alert" className="break-words px-4 py-2.5 text-[12.5px] text-bad">Your saved keys can't be read, so none of them is used: {why(st.keys_error)}</div></Section>}
            <Section title="Providers" label="Yours" note="Claude runs on your subscription; other providers take a key or a sign-in.">
              <Row title="Claude" note={<ClaudeNote s={claude} />}><ClaudeButtons s={claude} check={checkClaude} checking={checkingClaude} /></Row>
              {yours.length ? yours.map(provider) : <div className="px-4 py-2.5 text-[12.5px] text-faint">No keys yet: sign in or add one below.</div>}
            </Section>
            {onModelServers && (
              <Section title="Providers" label="Local and custom servers">
                <Row title="OpenAI-compatible model servers" note="Connect Ollama, llama.cpp, LM Studio, vLLM, or a server on your network.">
                  <button onClick={onModelServers} className={button}>Manage servers…</button>
                </Row>
              </Section>
            )}
            <Section title="Providers" label={<button onClick={() => setMore(!more)} aria-expanded={more} className="-mx-1.5 flex items-center gap-1 rounded-md px-1.5 py-0.5 hover:text-ink">
              <ChevronRight size={14} strokeWidth={1.5} className={`text-faint transition-transform ${more ? "rotate-90" : ""}`} />More providers<span className="font-normal text-faint">{others.length}</span></button>}>
              {more && <>
                <div className="flex items-center gap-2 px-4 py-2.5 text-muted">
                  <Search size={14} strokeWidth={1.5} />
                  <input autoFocus={!yours.length} value={find} onChange={(e) => setFind(e.target.value)} placeholder="Search by name or host" aria-label="Search providers" spellCheck={false}
                    className="flex-1 bg-transparent text-[13px] text-ink outline-none placeholder:text-faint" />
                </div>
                {found.map(provider)}
                {!found.length && <div className="px-4 py-2.5 text-[12.5px] text-faint">No provider matches.</div>}
              </>}
            </Section>

            <Section title="Privacy & spend" label="Data policy" note="Control which providers are allowed to see your repository.">
              <Row title="Who may see your code" note={<>{st.data_any ? "Any provider, in this conversation only and until tazuna closes: the picker may use providers off the trusted list, which may store your code or train on it."
                : <>Trusted providers only: the ones you saved a key for, and the ones on your trusted list.{trusted.length > 0 && <span className="mt-0.5 block">Now: {trusted.length > 8 ? `${trusted.slice(0, 7).join(", ")} and ${trusted.length - 7} more` : andList(trusted)}.</span>}</>}
                {st.model_blocked && <span role="status" className="block text-warn">The model in use here isn't one of them: nothing is sent until you pick another.</span>}{notSaved("data")}</>}>
                {saving("data")}
                <Segmented label="Who may see your code" value={askAny ? "any" : (waiting.data as "any" | "trusted") ?? (st.data_any ? "any" : "trusted")} options={[["trusted", "Trusted only"], ["any", "Any provider"]]}
                  onChange={(v) => { if (v === "trusted") { setAskAny(false); if (st.data_any || waiting.data) keep("data", "trusted", () => core.setData("trusted")); } else if (!st.data_any) setAskAny(true); }} />
              </Row>
              {askAny && !st.data_any && (
                <div data-inner="asking" className="flex items-center gap-2 px-4 py-2.5 text-[12px]">
                  <span className="flex-1 text-warn">For a work repository this may not be allowed.</span>
                  <button onClick={() => { setAskAny(false); keep("data", "any", () => core.setData("any", true)); }} className={button}>Allow in this conversation</button>
                  <button onClick={() => setAskAny(false)} className={quietButton}>Cancel</button>
                </div>
              )}
            </Section>

            {st.firecrawl !== undefined && <Section title="Privacy & spend" label="Web pages">
              <Row title="Read blocked pages through Firecrawl" note={<>When a page blocks tazuna, needs a browser or is a PDF, Firecrawl reads it. It gets the page's address, never your code. It also searches when Exa's free limit is reached. Claude has its own way to the web.{notSaved("firecrawl")}</>}>
                {saving("firecrawl")}
                <Switch label="Read blocked pages through Firecrawl" on={(waiting.firecrawl ?? keptNow(st).firecrawl) === "on"} onChange={(on) => keep("firecrawl", on ? "on" : "off", () => core.setFirecrawl(on))} />
              </Row>
            </Section>}
            <Section title="Privacy & spend" label="Paid API spend" note="Models on a provider's API cost money; Claude on your plan does not.">
              <Row title="Cap per 24 hours" note={<>tazuna sends nothing to paid APIs once the last 24 hours reach it. Last 24 hours: <span className="font-medium tabular-nums text-ink">{usd(st.spent_24h ?? 0)}</span>. Empty: no cap.
                {st.spend_cap != null && (st.spent_24h ?? 0) >= st.spend_cap && <span role="status" className="block text-warn">{st.spend_cap === 0 ? "At $0 no paid model runs." : "The cap is reached: paid models wait until older spending is 24 hours old, or you raise it."}</span>}{notSaved("cap")}</>}>
                {capSaved && <span role="status" className="text-[12px] text-ok">Saved</span>}
                <span className="text-ink-2">$</span>
                <input disabled={waiting.cap != null} aria-invalid={invalidCap} aria-describedby={invalidCap ? "cap-error" : undefined} value={cap ?? (st.spend_cap == null ? "" : amountText(st.spend_cap))} onChange={(e) => { setCap(e.target.value); setCapSaved(false); }}
                  onKeyDown={(e) => { if (e.key === "Enter") saveCap(); }} placeholder="no cap" inputMode="decimal" aria-label="Cap in dollars per 24 hours" className={`w-24 ${input} aria-invalid:border-bad`} />
                <button disabled={cap == null || invalidCap || waiting.cap != null} onClick={saveCap} className={button}>{waiting.cap != null ? "Saving…" : cap != null && !amount ? "Remove cap" : "Save"}</button>
              </Row>
              {invalidCap && <div id="cap-error" role="alert" className="px-4 py-2 text-[12px] text-bad">Enter a dollar amount such as 1.50, or 0 to block paid runs.</div>}
              <Row title="Usage and spending" note="Live quotas, credits, cache savings, and cost by day and model.">
                <button onClick={() => { onClose(); openUsage(); }} className={button}>Open Usage</button>
              </Row>
            </Section>

            <Section title="Tools & plugins" label="MCP servers" note={<>Servers for every model, from tazuna's list. A server runs its command on this machine: add only ones you trust.</>}>
              {mcp ? <>
                <Row title="Use them in this conversation" note={`Remembered for new conversations.${mcp.claude ? " On Claude, your claude.ai connectors come too." : ""} Their tools take room in every request.`}>
                  <Switch label="Use MCP servers in this conversation" on={mcp.on} onChange={(on) => core.mcpOn(on)} />
                </Row>
                {mcp.servers.length === 0 && !mcp.note && <div className="px-4 py-2.5 text-[12.5px] text-faint">No servers yet.</div>}
                {mcp.servers.map((m) => {
                  const ms = mcpState[m.name];
                  return (
                    <Row key={m.name} title={m.name} note={<><span className="block truncate font-mono text-[11.5px] text-faint" title={m.target}>{m.target}</span>
                      {ms && <span role="status" className={`block text-[11.5px] ${ms.ok === false ? "text-bad" : ms.ok ? "text-ok" : "text-muted"}`}>{why(ms.text)}</span>}</>}>
                      <button onClick={() => { setMcpState((all) => ({ ...all, [m.name]: { text: "connecting…" } })); core.mcpCheck(m.name); }} className={button}>Check</button>
                      {/^https?:/.test(m.target) && <button onClick={() => { setMcpState((all) => ({ ...all, [m.name]: { text: "logging in…" } })); core.mcpCheck(m.name, true); }}
                        title="Log in again in the browser" className={button}>Log in</button>}
                      <button onClick={() => removeServer(m.name)} aria-label={`Remove ${m.name}`} title="Remove" className="grid size-6 place-items-center rounded text-muted hover:text-ink"><X size={14} strokeWidth={1.5} /></button>
                    </Row>
                  );
                })}
                {mcp.note && <div role="status" className="break-words px-4 py-2.5 text-[12px] text-bad">{why(mcp.note)}</div>}
                {taken && <div role="status" className="px-4 py-2.5 text-[12px] text-warn">{adding.name.trim()} is on the list already. Replacing it takes its login and what you wrote for it in mcp.json with it.</div>}
                <div className="flex items-center gap-2 px-4 py-3">
                  <input value={adding.name} onChange={(e) => setAdding({ ...adding, name: e.target.value })} placeholder="name" aria-label="Server name" spellCheck={false} className={`w-28 ${input}`} />
                  <input value={adding.target} onChange={(e) => setAdding({ ...adding, target: e.target.value })} placeholder="https://… or a command and its arguments"
                    aria-label="Server URL or command" spellCheck={false} onKeyDown={(e) => { if (e.key === "Enter" && canAdd) addServer(); }} className={`min-w-0 flex-1 ${input}`} />
                  <button disabled={!canAdd} onClick={addServer} className={button}>{taken ? "Replace" : "Add"}</button>
                </div>
              </> : <div className="px-4 py-2.5 text-[12.5px] text-faint">Loading…</div>}
            </Section>
          </>}
            {/* these two are the window's own: there without the core too (safe mode is for a window that is in trouble) */}
            <Section title="Tools & plugins" label="Panels and plugins" note={<>A panel only shows the conversation's numbers. A plugin can do whatever the window can: read conversations, send
              messages, run commands. Enable only plugins you made or trust. <code>/create</code> in a conversation makes either.</>}>
              {items.length === 0 && <div className="px-4 py-2.5 text-[12.5px] text-faint">No panels or plugins yet.</div>}
              {items.map((w) => (
                <Row key={w.id} title={w.title} note={<Parts className="block truncate" items={[w.kind === "panel" ? "Panel, sandboxed" : w.state === "enabled" ? "Plugin, on"
                  : w.state === "changed" ? "Plugin: its code changed since you enabled it, look before enabling again" : "Plugin, off", w.about]} />}>
                  {w.kind === "plugin" && <button onClick={() => { setPlugNote(""); if (w.state === "enabled") turn(w, false); else read(w); }}
                    className={`${button} ${w.state === "enabled" ? "text-ink-2" : "border-line-strong"}`}>{w.state === "enabled" ? "Turn off" : "Read and enable"}</button>}
                  <button onClick={() => widgets.share(w.id).then((p) => p && setPlugNote(`Saved ${w.title} to ${p}: anyone can add it with "Add from a file".`)).catch((e) => setPlugNote(`Not saved: ${e}`, true))}
                    title="Save it as one file to give to someone" className={button}>Share</button>
                  <button onClick={() => { onClose(); onEdit?.(w.id); }} className={button}>Change with tazuna</button>
                  <button onClick={() => onRemove?.(w.id)} aria-label={`Remove ${w.title}`} title="Remove (its folder moves to .removed)" className="grid size-6 place-items-center rounded text-muted hover:text-ink"><X size={14} strokeWidth={1.5} /></button>
                </Row>
              ))}
              {reading && (
                <div data-inner="reading" role="region" aria-label={`${reading.w.title}: its code`} ref={shown} className="scroll-mt-2 px-4 py-3">
                  <div className="text-[12.5px] font-medium text-ink">{reading.w.title}</div>
                  {reading.w.imported && <div className="text-[12.5px] font-medium text-warn">It came from someone else (a shared file or the gallery). Enable it only if you
                    have read the code and trust where it came from.</div>}
                  <div className="mb-1.5 text-[12px] text-muted">{reading.would} A plugin can act differently later: the code below is what counts. It runs inside the
                    window and can do whatever the window can: read your conversations, send messages, run commands and open files.</div>
                  <pre tabIndex={0} className="max-h-56 overflow-auto whitespace-pre-wrap break-all rounded-md bg-field px-2.5 py-2 font-mono text-[11.5px] text-ink select-text">{reading.code}</pre>
                  <div className="mt-2 flex justify-end gap-2">
                    <button onClick={() => setReading(null)} className={quietButton}>Cancel</button>
                    <button onClick={() => { turn({ ...reading.w, print: reading.print }, true); setReading(null); }}
                      className={accentButton}>Enable this code</button>
                  </div>
                </div>
              )}
              <div className="px-4 py-3">
                <div className="flex items-center gap-2">
                  <button onClick={() => widgets.importFile().then((id) => arrived(id, "the file")).catch((e) => setPlugNote(`Not added: ${e}`, true))} className={button}>Add from a file…</button>
                  <button onClick={() => { setGallery({}); core.gallery().catch(() => {}); }} className={button}>Browse the gallery</button>
                </div>
                {plugNote.text && <div role="status" className={`mt-1.5 break-words text-[12px] ${plugNote.bad ? "text-bad" : "text-muted"}`}>{plugNote.text}</div>}
              </div>
              {gallery && <>
                {!gallery.items && !gallery.error && <div className="px-4 py-2.5 text-[12.5px] text-faint">Loading the gallery…</div>}
                {gallery.error && <div className="px-4 py-2.5 text-[12.5px] text-bad">{gallery.error}</div>}
                {gallery.items?.map((g) => (
                  <Row key={g.file} title={<>{g.title} <Parts className="text-[11.5px] font-normal text-faint" items={[g.kind, g.author && `by ${g.author}`]} /></>} note={g.about}>
                    <button disabled={asked.current.has(g.file)} onClick={() => { asked.current.add(g.file); setAskedN((n) => n + 1); core.galleryGet(g.file); }}
                      className={button}>{asked.current.has(g.file) ? "Adding…" : "Add"}</button>
                  </Row>
                ))}
                {gallery.items && <div className="px-4 py-2.5 text-[11.5px] text-faint">From gallery/ in tazuna's repository; anyone can propose one there with a pull request.</div>}
              </>}
              <Row title="Safe mode: start without plugins" note={<>For when a plugin breaks the window. Panels stay. The window reloads: terminals and running replies end.
                {reloading != null && <span role="status" className="block text-warn">{running === 1 ? "A conversation is" : `${running} conversations are`} working now, and would be stopped.</span>}</>}>
                {reloading != null ? <>
                  <button data-inner="asking" onClick={() => setReloading(null)} className={quietButton}>Cancel</button>
                  <button autoFocus onClick={(e) => { if (e.detail < 2) safe(reloading); }} className={accentButton}>Stop and reload</button>
                </> : <Switch label="Safe mode" on={safeMode()} onChange={(on) => (running ? setReloading(on) : safe(on))} />}
              </Row>
            </Section>
            {/* the colophon: the app's paper and type, said about itself (review 20; every rival's About is a version line) */}
            {tab === "About" && <Colophon version={appVersion} core={st?.version} />}
            <Section title="About">
              <Row title={<span className="flex items-center gap-2">Version <span className="rounded border border-line bg-field px-1.5 py-px font-mono text-[11.5px] font-normal text-ink-2">{appVersion || "?"}</span></span>}
                note={<>The app carries its own tazuna{st && <> (<span className="tabular-nums">{st.version}</span>)</>}, apart from the one in your terminal. It looks for updates every hour.</>}>
                {update.version
                  ? update.installing ? <span role="status" className="text-[12px] text-muted">{progressText(update)}</span>
                    : <button onClick={() => installUpdate()} title="tazuna restarts once no reply is running"
                        className={accentButton}>Install {update.version} and restart</button>
                  // aria-disabled, not disabled, while checking: a disabled button drops focus, which then had nowhere to
                  // come back to when the answer's dialog closed
                  : <button aria-disabled={checking} onClick={async () => { if (checking) return; setChecking(true); await checkUpdate(true); setChecking(false); }}
                      className={`flex items-center gap-1.5 ${button} aria-disabled:opacity-60`}><RefreshCw size={12} strokeWidth={1.75} className={checking ? "animate-spin" : ""} aria-hidden="true" />{checking ? "Checking…" : "Check for updates"}</button>}
              </Row>
              {/* what each version changed, on the release pages (the core's notes and the app's; review 16) */}
              <Row title="What's new" note="Every version's notes: what changed, and for the core what it measured.">
                <span className="flex gap-1.5">
                  <button onClick={() => { core.openLink("https://github.com/suwandre/tazuna/releases").catch(() => {}); }} className={`flex items-center gap-1.5 ${button}`}>
                    <ExternalLink size={12} strokeWidth={1.75} aria-hidden="true" />Release notes</button>
                </span>
              </Row>
            </Section>
          </TabCtx.Provider>
        </div>
        </div>
      </div>
      {welcome && <PlanWelcome onClose={() => setWelcome(false)} />}
    </div>
  );
}

/** The first sign-in that uses the ChatGPT plan, once (OpenAI's guidelines for ChatGPT plan usage): what it means, and
 * where its usage is managed. */
function PlanWelcome({ onClose }: { onClose: () => void }) {
  const dialog = useDialog();
  const close = useRef(onClose);
  close.current = onClose;
  useEffect(() => {
    // before Settings' own Escape, which would close the whole page
    const esc = (e: KeyboardEvent) => { if (e.key === "Escape") { e.stopPropagation(); e.preventDefault(); close.current(); } };
    window.addEventListener("keydown", esc, true);
    return () => window.removeEventListener("keydown", esc, true);
  }, []);
  return (
    <div onMouseDown={(e) => { e.stopPropagation(); onClose(); }} className="tz-fade fixed inset-0 z-40 grid place-items-center bg-scrim p-10">
      <div ref={dialog} role="dialog" aria-modal="true" aria-labelledby="plan-welcome" tabIndex={-1} onMouseDown={(e) => e.stopPropagation()} className={`${dialogShell(420)} p-5`}>
        <div id="plan-welcome" className="text-[14px] font-semibold text-ink">You're using your ChatGPT plan</div>
        <p className="mt-1 text-[12.5px] leading-relaxed text-muted">Requests on ChatGPT's models in tazuna use your ChatGPT plan. You can see that usage and set its limits in
          ChatGPT's settings.</p>
        <div className="mt-5 flex justify-end gap-2">
          <button onClick={() => core.openLink("https://chatgpt.com/settings/usage").catch(() => {})} className={quietButton}>Manage usage</button>
          <button autoFocus onClick={onClose} className={accentButton}>Got it</button>
        </div>
      </div>
    </div>
  );
}

/** A part of the page: its heading, a line on what it is for, and its rows in one card, a line between each. */
export function Section({ title, note, label, part, children }: { title: string; note?: React.ReactNode; label?: React.ReactNode; /** its name on the left, where a page has parts */ part?: string; children: React.ReactNode }) {
  // the part chosen on the left is the one on screen; its name is the page's heading
  if (useContext(TabCtx) !== title) return null;
  return (
    // a part may come in pieces, each under its own `label` (Providers: yours, then the rest)
    <section data-part={part} className="mt-6 scroll-mt-4 first:mt-0">
      {/* (its words stood over the heading they are about until review 55) */}
      {label && <div className={`text-[12.5px] font-medium text-ink-2 ${note ? "" : "mb-2"}`}>{label}</div>}
      {note && <p className="mb-2.5 mt-0.5 text-[12px] leading-relaxed text-muted">{note}</p>}
      {children && <div className="divide-y divide-line-soft rounded-lg border border-line bg-card">{children}</div>}
    </section>
  );
}

/** One setting: its name and what it does on the left, its control on the right. */
export function Row({ title, note, children, below }: { title: React.ReactNode; note?: React.ReactNode; children?: React.ReactNode;
  /** a line of its own under the row, the card's width (a provider's usage) */
  below?: React.ReactNode }) {
  return (
    // the control goes under its label where the row is too narrow for both (Larger text): it ran past the card
    <div className="flex flex-wrap items-center gap-x-4 gap-y-2 px-4 py-3">
      <div className="min-w-[150px] flex-1">
        <div className="text-[13px] font-medium text-ink">{title}</div>
        {note && <div className="mt-0.5 text-[12px] leading-relaxed text-muted">{note}</div>}
      </div>
      {children && <div className="flex flex-none items-center gap-2">{children}</div>}
      {below && <div className="min-w-0 basis-full">{below}</div>}
    </div>
  );
}

// A provider's usage line (review 14, usage sources; its fix after the user's review): the Track switch, how it is read (a
// choice where there are several), one short state and the one thing to do for it; the method's steps on the state's
// hover. An admin key is never shown: it tells a month's spend, not the plan's use, and offered nothing to do. Every
// request waits on its own reply: its button says so, and a second click meanwhile does nothing.
const METHOD: Record<UsageMethod["id"], string> = { api: "API", api_scope: "API", admin_key: "Admin key", cli: "CLI", console: "Console", local: "Count here", none: "None" };
const UNITS: [Allowance["unit"], string][] = [["tokens", "Tokens"], ["usd", "USD"], ["requests", "Requests"]];
const PERIODS: [Allowance["period"], string][] = [["day", "Day"], ["week", "Week"], ["month", "Month"]];
// a week's first day as the core counts it: 0 Sunday to 6 Saturday, listed from Monday
const WEEKDAYS: [number, string][] = [[1, "Monday"], [2, "Tuesday"], [3, "Wednesday"], [4, "Thursday"], [5, "Friday"], [6, "Saturday"], [0, "Sunday"]];
/** A reset that fits the period: a month's day 1-31, a week's 0-6 (Monday where the old one does not fit), a day's 0. */
const resetFor = (period: Allowance["period"], r: number | null) =>
  period === "day" ? 0 : period === "week" ? (r != null && r >= 0 && r <= 6 ? r : 1) : r != null && r >= 1 && r <= 31 ? r : 1;

function UsageLine({ u, learned, busy, track, check, allow, note, say, refreshLearned }: { u: UsageSource; learned: Learned | null | undefined;
  busy: { track: boolean; check: boolean; save: boolean };
  track: (u: UsageSource, on: boolean, method: string) => void; check: (u: UsageSource) => void; allow: (u: UsageSource, a: Allowance | null) => void;
  refreshLearned: (provider: string) => void; note: { text: string; bad?: boolean } | null; say: (text: string, bad?: boolean) => void }) {
  const ways = u.methods.filter((x) => x.id !== "admin_key");
  const m = ways.find((x) => x.id === u.track.method) ?? ways[0];
  const [copied, copy] = useCopy("Could not copy the command. Select it and copy manually.");
  // the console window's open and Forget: Tauri commands that answer when done
  const [doing, setDoing] = useState<"" | "open" | "forget">("");
  const [form, setForm] = useState<Allowance>(() => (u.allowance ? { ...u.allowance, reset: resetFor(u.allowance.period, u.allowance.reset) } : { amount: 0, unit: "tokens", period: "month", reset: 1 }));
  if (!m) return null;
  const st = usageState(m, u, learned);
  const field = "rounded-md border border-line-strong bg-card px-2 py-1 text-[12.5px] tabular-nums text-ink outline-none focus:border-accent";
  // a day's reset is 0 here and may be null from the core: the same
  const same = (a: Allowance | null) => !!a && a.amount === form.amount && a.unit === form.unit && a.period === form.period && (a.reset ?? 0) === (form.reset ?? 0);
  const valid = form.amount > 0 && Number.isFinite(form.amount) && resetFor(form.period, form.reset) === (form.reset ?? 0);
  const console_ = (what: "open" | "forget") => {
    if (doing) return;
    setDoing(what);
    (what === "open" ? core.consoleOpen(u.provider, true) : core.consoleForget(u.provider).then(() => { say("Signed out of its console."); refreshLearned(u.provider); }))
      .catch((e) => say(`${what === "open" ? "Could not open its console" : "Not forgotten"}: ${e}`, true)).finally(() => setDoing(""));
  };
  // a button whose request is in flight: its words say so, and it takes no second click (aria-disabled keeps its focus)
  const act = (label: string, waiting: string, on: boolean, run: () => void, disabled = false) => (
    <button aria-disabled={on || undefined} disabled={disabled && !on} onClick={() => { if (!on) run(); }} className={`flex items-center gap-1.5 ${quietButton} aria-disabled:opacity-60`}>
      {on && <LoaderCircle size={12} strokeWidth={2} className="animate-spin" aria-hidden="true" />}{on ? waiting : label}</button>
  );
  const isConsole = u.track.on && m.id === "console";
  const forget = (label: string) => act(label, "Forgetting…", doing === "forget", () => console_("forget"), doing === "open");
  return (
    <div className="flex flex-col gap-2 text-[12.5px]">
      <div className="flex flex-wrap items-center gap-x-2.5 gap-y-1.5">
        <span className="text-faint">Usage</span>
        <Switch on={u.track.on} busy={busy.track} onChange={(on) => track(u, on, m.id)} label={`Track ${u.provider}'s usage`} />
        {/* untracked: the switch alone (and its wait, turning it off) */}
        {!u.track.on && busy.track && <LoaderCircle size={12} strokeWidth={2} className="animate-spin text-faint" aria-label="Saving" />}
        {u.track.on && <>
          {ways.length > 1
            ? <Segmented label={`How tazuna reads ${u.provider}'s usage`} value={m.id} options={ways.map((x) => [x.id, METHOD[x.id]] as const)} onChange={(id) => track(u, true, id)} />
            : <span className="text-ink-2">{METHOD[m.id]}</span>}
          {busy.track && <LoaderCircle size={12} strokeWidth={2} className="animate-spin text-faint" aria-label="Saving" />}
          {/* it narrows and wraps beside its button rather than send the button to a line of its own */}
          {st.text && <span title={m.steps || undefined} className="min-w-0 flex-[1_1_7rem] text-muted">{st.text}</span>}
        </>}
        {u.track.on && <span className="ml-auto flex flex-none items-center gap-2">
          {st.action === "check" && act("Check again", "Checking…", busy.check, () => check(u))}
          {st.action === "use" && m.instead && <button onClick={() => track(u, true, m.instead!)} className={quietButton}>Use {METHOD[m.instead]}</button>}
          {(st.action === "signin" || st.action === "open") && act(st.action === "signin" ? "Sign in…" : "Open again", "Opening…", doing === "open", () => console_("open"), doing === "forget")}
        </span>}
      </div>
      {/* the sign-in's line: what it risks, and its sign-in to forget (two buttons beside the state sent both under it); read
          another way or not at all, its sign-in can go all the same */}
      {isConsole && <div className="flex items-center gap-2"><p className="min-w-0 flex-1 text-faint">Uses your sign-in; may break the provider's terms.</p>
        {learned?.store && forget("Forget sign-in")}</div>}
      {u.track.on && !!st.commands?.length && <div className="flex flex-wrap items-center gap-2">
        {st.commands.map((c) => <span key={c} className="flex items-center gap-1">
          <code className="rounded-md bg-field px-2 py-1 font-mono text-[11.5px] text-ink-2">{c}</code>
          <button onClick={() => copy(c)} aria-label={`Copy ${c}`} title="Copy" className="grid size-6 place-items-center rounded text-muted hover:text-ink">
            <CopyMark done={copied === c} size={13} /></button>
        </span>)}
      </div>}
      {u.track.on && m.id === "local" && <div className="flex flex-wrap items-center gap-2">
        <input type="number" min={0} step="any" value={form.amount || ""} onChange={(e) => setForm({ ...form, amount: Number(e.target.value) })} placeholder="Allowance"
          aria-label={`${u.provider}'s allowance`} className={`w-28 ${field} placeholder:text-faint`} />
        {/* the system's own menus: three Segmented keys each ran the form onto a second line */}
        <select aria-label="Unit" value={form.unit} onChange={(e) => setForm({ ...form, unit: e.target.value as Allowance["unit"] })} className={field}>
          {UNITS.map(([v, l]) => <option key={v} value={v}>{l}</option>)}</select>
        <span className="text-muted">a</span>
        <select aria-label="Period" value={form.period} onChange={(e) => { const period = e.target.value as Allowance["period"]; setForm({ ...form, period, reset: resetFor(period, form.reset) }); }} className={field}>
          {PERIODS.map(([v, l]) => <option key={v} value={v}>{l}</option>)}</select>
        {form.period === "month" && <label className="flex items-center gap-1.5 text-muted">from day
          <input type="number" min={1} max={31} value={form.reset || ""} onChange={(e) => setForm({ ...form, reset: Number(e.target.value) })} className={`w-14 ${field}`} /></label>}
        {form.period === "week" && <label className="flex items-center gap-1.5 text-muted">from
          <select aria-label="Resets on" value={form.reset ?? 1} onChange={(e) => setForm({ ...form, reset: Number(e.target.value) })} className={field}>
            {WEEKDAYS.map(([v, d]) => <option key={d} value={v}>{d}</option>)}</select></label>}
        {act("Save", "Saving…", busy.save, () => allow(u, form), !busy.save && (same(u.allowance) || !valid))}
        {u.allowance && !busy.save && <button onClick={() => { setForm({ amount: 0, unit: "tokens", period: "month", reset: 1 }); allow(u, null); }} className={quietButton}>Clear</button>}
      </div>}
      {!isConsole && learned?.store && <div className="flex items-center gap-2"><p className="min-w-0 flex-1 text-faint">Console sign-in kept</p>{forget("Forget")}</div>}
      {note && <p role="status" className={note.bad ? "text-bad" : "text-ink-2"}>{note.text}</p>}
    </div>
  );
}


/** About's head: the mark writing itself, the name and what it means, and the three faces the window is set in, each in
 * its own face (review 20). */
function Colophon({ version, core: coreVersion }: { version: string | null | undefined; core?: string }) {
  const face = "flex items-baseline justify-between gap-4 border-t border-line-soft py-2.5";
  return (
    <section className="mb-6">
      <div className="flex items-center gap-4">
        <span className="text-ink"><Mark size={56} motion="write" /></span>
        <div className="min-w-0">
          <div className="font-prose text-[30px] leading-none tracking-[-0.01em] text-ink">tazuna</div>
          <div className="mt-1.5 text-[12.5px] text-muted"><span className="font-prose text-[14px] text-ink-2">手綱</span>, the reins: every model in one hand, and what each answer cost on its receipt.</div>
        </div>
      </div>
      <div className="mt-5 rounded-lg border border-line bg-card px-4">
        <div className="pt-2.5 pb-1 text-[11.5px] font-medium text-faint">Colophon</div>
        <div className={face}><span className="font-prose text-[19px] text-ink">A spacious answer</span><span className="flex-none text-[12px] text-muted">Answers in Source Serif 4</span></div>
        <div className={face}><span className="text-[15px] text-ink">The window around it</span><span className="flex-none text-[12px] text-muted">Interface in the system sans</span></div>
        <div className={face}><span className="font-mono text-[14px] text-ink">brew_time("sencha", 2)</span><span className="flex-none text-[12px] text-muted">Code in Geist Mono</span></div>
        <div className={`${face} pb-3`}><span className="text-[12.5px] text-muted">The mark: 手, drawn in stroke order</span>
          <Parts className="flex flex-none items-center font-mono text-[11.5px] tabular-nums text-faint" items={[`app ${version || "?"}`, `core ${coreVersion ?? "?"}`]} /></div>
      </div>
    </section>
  );
}
