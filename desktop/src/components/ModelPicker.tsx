import { Check, ChevronLeft, ChevronRight, Columns3, Plus, RefreshCw, Search, Star, X } from "lucide-react";
import { useEffect, useLayoutEffect, useMemo, useRef, useState, type CSSProperties, type RefObject } from "react";
import type { ModelChoice, Models } from "../lib/tazuna";
import { choiceKey, idOf, levelsText, moved, oldLists, PINS, pinnedRows, pins, priceOf, sameIds, since } from "../lib/routes";
import { andList, besidePrice, capital, matchesWords, modelLabel, unDot } from "../lib/types";
import { groupsOf, jobOf, JOB_NAME, MAKES, type Jobs, type MakeId, type Making } from "../lib/making";
import { menuItem, menuRow, rovingKeys, Segmented } from "./Controls";
import { JobList, JobRow } from "./JobPicker";
import { Sep } from "./Sep";

// The model picker over the composer: the terminal's /model catalog, grouped by provider. With nothing typed it lists the
// models usable now; typing searches all of them, and a row that needs a key or trust says what to do.
/** Where a popover on the composer opens: above the whole message box where it fits, else below it, else (neither side
 * has room) from its button over the box, as tall as the page
 * around it has room for. Every menu there uses it: the start page's box sits high, and the model picker (desktop 0.1.73)
 * and then the permission menu were cut off at the top; above a conversation's box a menu covered its text.
 * `line`: the line being typed, for a menu that completes it, which must never lie on it (review 30: on the start page
 * `/` was typed under its own menu). `whole`: a list left with a strip takes the page's height, over its button too: as
 * much as it holds, or (`"tall"`) all it may, for one that is still filling. */
export function usePlace(box: RefObject<HTMLElement | null>, want = 420, { width, line, whole, least, enough }: { /** a list that scrolls: the height it is still good at, so it goes down where that fits */ enough?: number; width?: number; line?: () => { top: number; bottom: number } | null; whole?: true | "tall"; /** the height under which it had better cover the box */ least?: number } = {}): { style: CSSProperties; side: string } {
  const [p, setP] = useState<{ down: boolean; lift: number; max: number; horizontal?: CSSProperties } | null>(null);
  useLayoutEffect(() => {
    const el = box.current, anchor = el?.parentElement;
    if (!el || !anchor) return;
    const card = anchor.closest("[data-composer], [data-commit]") ?? anchor;
    let clip: Element | null = card.parentElement;
    // (.tz-frame: the window's own frames cut by `clip`. Without them a conversation's box, in no scroller, took the window for its room;
    // any `clip` would be too much, as what glides open has it for a moment)
    while (clip && clip !== document.body && !clip.matches(".tz-frame") && !/auto|scroll|hidden/.test(getComputedStyle(clip).overflowY)) clip = clip.parentElement;
    const boundary = clip ?? document.body;
    const measure = () => {
      // (not placed yet, it may stand out on the right, and taking the focus there scrolled the page sideways: Chromium)
      if (boundary.scrollLeft) boundary.scrollLeft = 0;
      const a = anchor.getBoundingClientRect(), button = anchor.querySelector(":scope > button")?.getBoundingClientRect() ?? a, b = card.getBoundingClientRect(), v = boundary.getBoundingClientRect();
      const above = b.top - v.top - 12, below = v.bottom - b.bottom - 12, need = Math.min(want, enough ?? el.scrollHeight);
      // (on the start page downwards where it fits: the sentence is at the box's lower edge, the greeting over it)
      let down = card !== anchor && card.closest(".tz-scroller") ? below >= need || below > above : above < need && below > above, lift = down ? b.bottom - a.bottom : a.top - b.top, room = down ? below : above;
      // no room on either side of the box (a long draft makes it tall): from its button, over the box's own text, rather than
      // a strip that showed no row (2026-12-01: the picker was a search field and its column heads)
      // (three rows of a completion are enough beside the box: over it, it hides what is being written)
      if (room < Math.min(need, line ? 125 : least ?? 320)) {
        const by = line?.() ?? a, up = by.top - v.top - 12, dn = v.bottom - by.bottom - 12;
        down = up < need && dn > up; lift = down ? by.bottom - a.bottom : a.top - by.top; room = down ? dn : up;
        if (whole && room < Math.min(need, least ?? 260)) { down = false; room = Math.min(whole === "tall" ? want : need, v.height - 24); lift = a.top - v.top - 20 - room; }
      }
      let horizontal: CSSProperties | undefined;
      if (width != null) {
        const left = Math.max(v.left, 0) + 12, right = Math.min(v.right, window.innerWidth) - 12;
        const fit = Math.min(width, Math.max(0, right - left));
        horizontal = { width: fit, marginLeft: Math.max(left, Math.min(button.left, right - fit)) - a.left };
      }
      setP({ down, lift, max: Math.max(120, Math.min(want, room)), horizontal });
    };
    measure();
    const resized = new ResizeObserver(measure);
    resized.observe(boundary);
    resized.observe(card);
    // (what stands around the box: a line that came over it moved the box down, and the open menu's foot was cut off, 2026-12-31)
    if (clip?.firstElementChild) resized.observe(clip.firstElementChild);
    window.addEventListener("resize", measure);
    // closed: focus back on the button that opened it (it fell to the page)
    // (after the commit, and only if it is really gone: a development remount ran this and took the focus from its search)
    return () => {
      resized.disconnect();
      window.removeEventListener("resize", measure);
      queueMicrotask(() => {
        if (!el.isConnected && (!document.activeElement || document.activeElement === document.body)) anchor.querySelector("button")?.focus();
      });
    };
  }, [box, want, width]);
  // measured before it shows: transparent, not hidden, so its search field can take the focus (hidden, it could not, and
  // typing after a click went nowhere, design review 5)
  if (!p) return { style: { opacity: 0, width }, side: "bottom-full" };
  const style = { maxHeight: p.max, ...p.horizontal };
  return p.down ? { style: { ...style, marginTop: p.lift + 8 }, side: "top-full origin-top" } : { style: { ...style, marginBottom: p.lift + 8 }, side: "bottom-full origin-bottom" };
}

/** A press outside a menu shuts it; one on the button that opened it is the button's own (it shuts it: with both, a
 * second click on a pill shut its menu and opened it again, review 30). */
const outside = (menu: HTMLElement | null, at: Node) => !!menu && !menu.contains(at) && !menu.parentElement?.querySelector(":scope > button")?.contains(at);

/** "$ per M in / cached / out" said evenly: "0.069 / 0.0046 / 0.4" for "0.0693 / 0.0046 / 0.396", "0.3 / – / 0.9" (no
 * cached price listed), "free" for "0 / – / 0"; a pair "in / out" too. "from …" where a gateway picks among several
 * providers and this is the lowest: never "free". */
export function price(p: string): string {
  if (p.startsWith("from ")) return `from ${price(p.slice(5)).replace("free", "0")}`;
  const parts = p.split("/").map((x) => x.trim());
  const n = parts.map(Number);
  const cachedGap = parts.length === 3 && parts[1] === "–";
  if (parts.length < 2 || parts.length > 3 || n.some((x, i) => Number.isNaN(x) && !(cachedGap && i === 1))) return p;
  const [input, output] = [n[0], n[n.length - 1]];
  if (input === 0 && output === 0) return "free";
  return parts.map((_, i) => (cachedGap && i === 1 ? "–" : n[i] === 0 ? "0" : n[i] >= 1 ? String(+n[i].toFixed(2)) : String(+n[i].toPrecision(2)))).join(" / ");
}

/** The input and output of a price, for "was …" in a row that has no room for the third number (its hover has all). */
const inOut = (p: string) => { const n = price(p).split(" / "); return n.length === 3 ? `${n[0]} / ${n[2]}` : price(p); };

/** A price in dollars for a line of text: "$0.3 / $0.03 / $1.2 per M tokens (in / cached / out)"; "plan" and the like as they are. */
export const priceSaid = (p: string) => (p.includes("/") && priceOf(p) && price(p) !== "free" ? `${price(p).replace(/[\d.]+/g, "$$$&")} per M tokens (${p.split("/").length === 3 ? "in / cached / out" : "in / out"})${p.startsWith("from ") ? ", by the provider that answers" : ""}` : price(p));

/** A model priced at nothing ("0 / 0", "free", or a free promotion "free until …"; review 24, D8). */
export const isFree = (c: Pick<ModelChoice, "price">) => {
  const p = price(c.price).toLowerCase();
  return p === "free" || p.startsWith("free ");
};

/** Horizontal provider chip bar with feathered overflow edges, ‹/› scroll chevrons and arrow-key tablist navigation
 * (review 24, D8: 15 providers overflowed by 757–877 px with a hidden scrollbar and zero scroll cues). */
export function ProviderTabs({ providers, value, onChange, className = "" }: { providers: string[]; value: string; onChange: (p: string) => void; className?: string }) {
  const bar = useRef<HTMLDivElement>(null);
  const [edges, setEdges] = useState({ left: false, right: false });
  const sync = () => {
    const el = bar.current;
    if (!el) return;
    setEdges({ left: el.scrollLeft > 2, right: el.scrollLeft + el.clientWidth < el.scrollWidth - 2 });
  };
  useLayoutEffect(sync, [providers.length]);
  useEffect(() => {
    const el = bar.current;
    if (!el) return;
    const ro = new ResizeObserver(sync);
    ro.observe(el);
    return () => ro.disconnect();
  }, []);
  const at = Math.max(0, providers.indexOf(value));
  const mask = edges.left && edges.right
    ? "[mask-image:linear-gradient(to_right,transparent,#000_16px,#000_calc(100%-16px),transparent)]"
    : edges.right ? "[mask-image:linear-gradient(to_right,#000_calc(100%-20px),transparent)]"
    : edges.left ? "[mask-image:linear-gradient(to_right,transparent,#000_20px)]" : "";
  const scrollBy = (dx: number) => bar.current?.scrollBy({ left: dx, behavior: matchMedia("(prefers-reduced-motion: reduce)").matches ? "auto" : "smooth" });
  return (
    <div className={`flex flex-none items-center gap-0.5 ${className}`}>
      {edges.left && (
        <button type="button" tabIndex={-1} aria-label="Scroll providers left" onClick={() => scrollBy(-160)}
          className="grid size-6 flex-none place-items-center rounded text-muted hover:bg-hover hover:text-ink"><ChevronLeft size={13} strokeWidth={1.75} /></button>
      )}
      <div ref={bar} role="tablist" aria-label="Filter by provider" onScroll={sync}
        onKeyDown={(e) => {
          if (e.key === "ArrowLeft" || e.key === "ArrowRight" || e.key === "Home" || e.key === "End") {
            rovingKeys(e, providers, at, onChange);
            requestAnimationFrame(() => bar.current?.querySelector<HTMLElement>("[aria-selected=true]")?.scrollIntoView({ block: "nearest", inline: "nearest" }));
          }
        }}
        className={`flex min-w-0 flex-1 gap-1 overflow-x-auto [scrollbar-width:none] ${mask}`}>
        {providers.map((p, i) => (
          <button key={p} type="button" role="tab" aria-selected={value === p} tabIndex={i === at ? 0 : -1} onClick={() => onChange(p)}
            className={`flex-none whitespace-nowrap rounded-full border px-2.5 py-0.5 text-[11.5px] ${value === p ? "border-accent/40 bg-selected font-medium text-ink" : "border-transparent text-muted hover:bg-hover hover:text-ink"}`}>{unDot(p.replace(/^provider:/, ""))}</button>
        ))}
      </div>
      {edges.right && (
        <button type="button" tabIndex={-1} aria-label="Scroll providers right" onClick={() => scrollBy(160)}
          className="grid size-6 flex-none place-items-center rounded text-muted hover:bg-hover hover:text-ink"><ChevronRight size={13} strokeWidth={1.75} /></button>
      )}
    </div>
  );
}
/** Its tazuna bench score, for ordering (none: 0). */
const score = (c: ModelChoice) => parseFloat(c.bench ?? "") || 0;
const LEVEL: Record<string, number> = { minimal: 1, low: 2, medium: 3, high: 4, xhigh: 5, max: 6 };
/** A group's rows with one model's levels together and in order ("Opus 5.5 Low … Max", then "… Low Fast … Max Fast"), each
 * model where its first row was; rows without a level keep their place. */
function byLevel(rows: ModelChoice[]): ModelChoice[] {
  const parts = (c: ModelChoice) => {
    const words = modelLabel(c.model).split(" ");
    const lastW = words.at(-1)?.toLowerCase() ?? "";
    const tier = lastW === "fast" ? 1 : lastW === "lightning" ? 2 : lastW === "priority" ? 3 : 0;
    const tail = tier > 0 ? 1 : 0;
    const lvl = words.at(-1 - tail)?.toLowerCase() ?? "";
    if (LEVEL[lvl]) return { base: words.slice(0, -1 - tail).join(" "), rank: tier * 10 + LEVEL[lvl] };
    if (tier > 0) return { base: words.slice(0, -1).join(" "), rank: tier * 10 };
    return { base: modelLabel(c.model), rank: 0 };
  };
  const first = new Map<string, number>();
  rows.forEach((c, i) => { const b = parts(c).base; if (!first.has(b)) first.set(b, i); });
  return rows.map((c, i) => ({ c, i, ...parts(c) })).sort((a, b) => first.get(a.base)! - first.get(b.base)! || a.rank - b.rank || a.i - b.i).map((x) => x.c);
}

/** The picker's groups that are no provider's: with nothing typed, the routes you pinned and the free models that run now;
 * in a search, the routes of one model ID that several providers list (`SAME` and the ID). */
const FREE = "\u0000free", PINNED = "\u0000pinned", SAME = "\u0000same:";
const routeFilters: Record<string, (c: ModelChoice) => boolean> = {
  Free: (c) => !c.model_server && isFree(c),
  Plan: (c) => c.price === "plan",
  Local: (c) => {
    if (!c.url) return false;
    try { return ["127.0.0.1", "localhost", "[::1]"].includes(new URL(c.url).hostname); }
    catch { return false; }
  },
  Servers: (c) => !!c.model_server,
};

/** The chips over the list: all, the properties, and each provider. A property that holds just what one provider's chip holds,
 * or what the one before it does, has no chip of its own: Loopback, Servers and Studio were the same two rows three times
 * (review 55). Free always has: it is a word people look for. */
export function chipsOf(usable: ModelChoice[]): string[] {
  const by = new Map<string, ModelChoice[]>();
  for (const c of usable) by.set(c.provider, [...(by.get(c.provider) ?? []), c]);
  const same = (a: ModelChoice[], b: ModelChoice[]) => a.length === b.length && a.every((c) => b.includes(c));
  const props: [string, ModelChoice[]][] = [];
  for (const [name, has] of Object.entries(routeFilters)) {
    const rows = usable.filter(has);
    if (rows.length && (name === "Free" || ![...by.values(), ...props.filter(([n]) => n !== "Free").map(([, r]) => r)].some((r) => same(r, rows)))) props.push([name, rows]);
  }
  return ["All", ...props.map(([name]) => name), ...[...by.keys()].map((p) => `provider:${p}`)];
}

/** What an effort level does, where it was measured (the realwork bench, 2026-12-03): low on SWE-2.1 ran 3x faster and scored
 * 0.9 lower (worse on 9 of 11 tasks); no thinking on Caffeine's router collapsed (half the runs hit the cost cap); Opus above
 * medium, and max on DeepSeek, cost 4x for the same score. One line under the levels, for the chosen one alone. */
const EFFORT_HINT: Record<string, string> = {
  default: "Use the provider’s default",
  none: "No thinking: coding runs often go wrong", off: "No thinking: coding runs often go wrong",
  minimal: "Much faster, less thorough", low: "Much faster, less thorough",
  max: "Slowest and dearest, rarely better",
};

/** What a row that cannot be picked needs, by the core's reason: a key, or a sign-in's state (core oauth.rs). */
const NO_KEY: Record<string, string> = { "no key": "Add a key in Settings", "not signed in": "Sign in from Settings",
  "plan use not allowed": "Allow plan use in Settings", "model list not loaded": "Its model list has not loaded yet",
  "which key": "Say in Settings which key: Mistral or Mistral Vibe" };

/** The same in a pin's one line, beside its provider: what to do is on its hover, and a click goes there. */
const PIN_WHY: Record<string, string> = { "no key": "needs a key", "model list not loaded": "list not loaded yet", "which key": "say which key" };

/** A row that cannot run, in a few words for its right-hand column: "not installed", never "on your plan" (design review 14). */
const shortWhy = (why: string) => (/not installed/i.test(why) ? "not installed" : /not signed in/i.test(why) ? "not signed in" : why.split(/[:.·]/)[0].trim());

const CATALOG_STATUS = {
  loading: { label: "Loading model list", detail: "A key is configured. Models will appear when the list is ready.", tone: "bg-live" },
  ready: { label: "Models ready", detail: "", tone: "bg-ok" },
  unavailable: { label: "Model list unavailable", detail: "A key is configured, but the list couldn’t load.", tone: "bg-warn" },
};
const listButton = "shrink-0 rounded-md border border-line px-2 py-1 text-[11.5px] text-ink enabled:hover:bg-hover focus-visible:outline focus-visible:outline-accent disabled:text-faint";
const names = (l: string[]) => (l.length < 4 ? andList(l) : `${l.slice(0, 2).join(", ")} and ${l.length - 2} more`);

export function ModelPicker({ models, current, onPick, onClose, onKey, onRefreshModelList, onModelServers, onBestOf, efforts = [], effort, onEffort, jobs, making, startAt, onMaking, onJobs }: { models: Models | null; onPick: (c: ModelChoice) => void; /** `kept`: with Enter, the model as it is */ onClose: (kept?: boolean) => void;
  onModelServers?: () => void;
  /** the conversation's model (its id): its row comes first, as "Current", even when it cannot run (the core marks only a
   * row that can) */
  current?: string;
  /** "Try on several models…": the picker's last row, in a project */
  onBestOf?: (models?: ModelChoice[]) => void;
  /** a row whose provider has no key: Settings on that provider, its key field open */
  onKey?: (provider: string) => void;
  onRefreshModelList?: (provider?: string) => void;
  /** the current model's effort levels, chosen at the top (one pill for model and effort since desktop 0.1.70, as Claude,
   * MonoCode and DeepSeek Harness have it) */
  efforts?: string[]; effort?: string; onEffort?: (e: string) => void;
  /** the models that make pictures, video, music and voices, on keys of their own over the search: one picked there takes what
   * is written at the box, with no command before it. `startAt`: whose models it opens on; `onJobs`: to their page in Settings */
  jobs?: Jobs | null; making?: Making | null; startAt?: MakeId | null; onMaking?: (m: Making) => void; onJobs?: () => void }) {
  const makes = jobs && onMaking ? MAKES.filter((id) => jobOf(jobs, id)?.models.length) : [], [[kind, byKey], setKind] = useState<["chat" | MakeId, boolean]>([startAt ?? making?.job ?? "chat", false]);
  const [q, setQ] = useState("");
  const [prov, setProv] = useState("All");
  const [pinned, setPinned] = useState(pins.keys), [recents] = useState(pins.recent);
  // what is kept of the pins, their prices as they stood when the picker was last open (`was` on a row that moved since)
  const [info, setInfo] = useState(pins.info);
  // The rows hold still under your hand: lists that arrive once you are in the list (the pointer moves over it, the keys walk
  // it, it is scrolled) change prices in place and mark what has gone, and what is new waits for a click or the next search.
  // They moved the rows as they came, and a click took the one that had slid under it (review 33).
  const [held, setHeld] = useState(models), [heldPins, setHeldPins] = useState(pinned);
  const inHand = useRef(false);
  const settle = () => { inHand.current = false; setHeld(models); setHeldPins(pinned); };
  useEffect(() => { if (!inHand.current || !held) setHeld(models); }, [models]);
  const touch = () => { inHand.current = true; };
  // a search's rows that cannot run, shown after a click on the line that counts them (a new search folds them again)
  const [showOff, setShowOff] = useState(false);
  useEffect(() => { setShowOff(false); settle(); }, [q, prov]);
  const [seenPending, setSeenPending] = useState<Set<string>>(() => new Set());
  const box = useRef<HTMLDivElement>(null);
  const search = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const place = usePlace(box, 480, { width: 600, whole: "tall" });
  // above the box it opens as tall as the room there and stays so: it grew and shrank from its bottom as you typed, and the
  // search field went from y 207 to 72 to 318 (design review 14); the list scrolls inside. Below the box its top is fixed
  // anyway, and it is as tall as what it lists
  const above = place.side.startsWith("bottom") && place.style.maxHeight != null;
  const pick = (c: ModelChoice) => { pins.used(c); onPick(c); };
  const togglePin = (c: ModelChoice) => {
    const k = choiceKey(c), next = pinned.includes(k) ? pinned.filter((x) => x !== k) : [k, ...pinned].slice(0, PINS);
    const about = { ...info, [k]: info[k] ?? { model: c.model, provider: c.provider, price: c.price } };
    setPinned(next); setInfo(about); pins.save(next, about);
  };
  // pins from before 0.11 get their provider as soon as the lists are there: one whose model then went left without a word
  useEffect(() => {
    const now = (models?.choices ?? []).flatMap((c) => { const k = choiceKey(c); return c.why_not || info[k] || !pinned.includes(k) ? [] : [[k, { model: c.model, provider: c.provider, price: c.price }] as const]; });
    if (now.length) setInfo({ ...info, ...Object.fromEntries(now) });
  }, [models]);
  // the prices you saw are the ones to compare with next time
  const seen = useRef({ pinned, info, models });
  seen.current = { pinned, info, models };
  useEffect(() => () => {
    const { pinned, info, models } = seen.current, by = new Map((models?.choices ?? []).filter((c) => !c.why_not).map((c) => [choiceKey(c), c]));
    if (pinned.length) pins.save(pinned, { ...info, ...Object.fromEntries(pinned.flatMap((k) => { const c = by.get(k); return c ? [[k, { model: c.model, provider: c.provider, price: c.price }]] : []; })) });
  }, []);
  // the keyboard through the rows (design review 13: only a click picked): Enter in the search takes the first row that
  // can be taken (a "no key" row opens Settings; nothing typed: the current model stays, the picker shuts), ArrowDown goes
  // to it, the arrows, Home and End between rows, ArrowUp from the first back to the search; Enter or Space on a row is
  // its button's own. Not while an input method composes (its Enter takes the word)
  const keys = (e: React.KeyboardEvent) => {
    if (kind !== "chat" || e.nativeEvent.isComposing || e.keyCode === 229) return;
    const rows = [...(box.current?.querySelectorAll<HTMLButtonElement>("button[data-row]:not(:disabled)") ?? [])];
    const inSearch = e.target === search.current, i = rows.indexOf(e.target as HTMLButtonElement);
    const inTabs = !!(e.target as Element | null)?.closest?.("[role=tablist]");
    if (inSearch && e.key === "Enter" && !q.trim()) { e.preventDefault(); onClose(true); return; }
    if (!rows.length || (!inSearch && !inTabs && i < 0)) return;
    const go = (n: number) => { e.preventDefault(); touch(); const to = n < 0 ? search.current : rows[Math.min(n, rows.length - 1)]; to?.focus({ preventScroll: true }); to?.scrollIntoView({ block: "nearest" }); };
    // (Enter takes a model, never the footer's "Try on several models…")
    if (inSearch && e.key === "Enter") { e.preventDefault(); rows.find((r) => r.dataset.row !== "footer")?.click(); }
    else if (e.key === "ArrowDown") go(inSearch || inTabs ? 0 : i + 1);
    else if (e.key === "ArrowUp" && !inSearch && !inTabs) go(i - 1);
    else if (e.key === "ArrowUp" && inTabs) { e.preventDefault(); search.current?.focus({ preventScroll: true }); }
    else if (e.key === "Home" && !inSearch && !inTabs) go(0);
    else if (e.key === "End" && !inSearch && !inTabs) go(rows.length - 1);
  };
  useEffect(() => {
    const away = (e: MouseEvent) => { if (outside(box.current, e.target as Node)) onClose(); };
    // capture + stopPropagation: closing the picker never leaks Escape to a floating work panel or Stop
    const esc = (e: KeyboardEvent) => { if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); onClose(); } };
    document.addEventListener("mousedown", away);
    window.addEventListener("keydown", esc, true);
    return () => { document.removeEventListener("mousedown", away); window.removeEventListener("keydown", esc, true); };
  }, [onClose]);
  useEffect(() => {
    const pending = models?.catalogs?.filter(({ state }) => state !== "ready").map(({ provider }) => provider);
    if (pending?.length) setSeenPending((seen) => pending.every((p) => seen.has(p)) ? seen : new Set([...seen, ...pending]));
  }, [models?.catalogs]);
  // Filter by verifiable route properties, never infer privacy or quality from a name.
  const providers = useMemo(() => chipsOf((held?.choices ?? []).filter((c) => !c.why_not)), [held]);
  useEffect(() => { if (held && !providers.includes(prov)) setProv("All"); }, [providers, prov, held]);
  // the rows as the lists have them now, for those on screen
  const now = useMemo(() => (models === held ? null : new Map((models?.choices ?? []).filter((c) => !c.why_not).map((c) => [choiceKey(c), c]))), [models, held]);
  const live = (c: ModelChoice): ModelChoice => (!now || c.why_not ? c : now.get(choiceKey(c)) ?? { ...c, current: false, why_not: "not in the provider’s list now" });
  const added = useMemo(() => { if (!now) return 0; const had = new Set((held?.choices ?? []).filter((c) => !c.why_not).map(choiceKey)); return [...now.keys()].filter((k) => !had.has(k)).length; }, [now, held]);
  const quick = useMemo(() => {
    if (q.trim() || prov !== "All" || !held) return [];
    const usable = new Map(held.choices.filter((c) => !c.why_not && !c.current).map((c) => [choiceKey(c), c]));
    return recents.filter((k) => !heldPins.includes(k)).map((k) => usable.get(k)).filter((c): c is ModelChoice => !!c).slice(0, 4);
  }, [held, q, prov, heldPins, recents]);
  const same = useMemo(() => sameIds(held?.choices ?? []), [held]);
  const { groups, hidden, folded } = useMemo(() => {
    const all = held?.choices ?? [], f = q.trim().toLowerCase();
    // the conversation's own row, first: the one the core marks, else (it marks none that cannot run) its model's, Claude's
    // where several providers have it
    const own = () => { const name = modelLabel(current), s = all.filter((c) => c.model === current || modelLabel(c.model) === name); return s.find((c) => c.provider === "Claude") ?? s.find((c) => !c.why_not) ?? s[0]; };
    const cur = all.find((c) => c.current) ?? (current ? own() : undefined);
    const inProv = (c: ModelChoice) => prov === "All" || (Object.hasOwn(routeFilters, prov) ? routeFilters[prov](c) : `provider:${c.provider}` === prov);
    // "free" finds a model priced at nothing too, not only one named "(free)" (review 16: HY4 Flash and ERNIE on Mortera
    // were missed)
    const found = (c: ModelChoice) => matchesWords(f, [modelLabel(c.model), c.label, c.model, c.place, c.provider, isFree(c) ? "free" : ""].join(" "));
    const words = f.split(/\s+/).filter(Boolean), named = (c: ModelChoice) => words.filter((w) => c.provider.toLowerCase().includes(w)).length;
    const pool = all.filter(inProv);
    // searching: the current route stands among the model's other ones, to be compared with them
    const beside = !!f && !!cur && !cur.why_not && inProv(cur) && found(cur) && pool.some((c) => c !== cur && !c.why_not && c.provider !== cur.provider && idOf(c.model) === idOf(cur.model) && found(c));
    const matched = (f ? pool.filter(found).sort((a, b) => Number(!!a.why_not) - Number(!!b.why_not) || named(b) - named(a)) : pool.filter((c) => !c.why_not)).filter((c) => c !== cur || beside);
    const off = matched.filter((c) => c.why_not).length, fold = !!f && off > 0 && off < matched.length && !showOff;
    const listed = fold ? matched.filter((c) => !c.why_not) : matched;
    // the current model's routes first: 300 rows are drawn, and where its own came later its group had none, which threw
    // (2026-12-24: 2,487 models matched "n"; the picker went without a word, and its button with it)
    const id = beside ? idOf(cur!.model) : "", route = (c: ModelChoice) => !c.why_not && idOf(c.model) === id;
    const rows = beside ? [...listed.filter(route), ...listed.filter((c) => !route(c))] : listed, drawn = rows.slice(0, 300);
    const groups = new Map<string, ModelChoice[]>(cur && !beside && inProv(cur) && (!f || found(cur)) ? [["Current", [cur]]] : []);
    if (!f && prov === "All") { const pins = pinnedRows(heldPins, info, all).filter((c) => c !== cur); if (pins.length) groups.set(PINNED, pins); }
    // one ID on several of the providers drawn: its routes together, the current one's first
    const ids = f ? sameIds(drawn) : null;
    if (ids && beside) groups.set(SAME + id, []);
    // nothing typed and unfiltered: the free models that run now first, best scored first
    if (!f && prov === "All") { const free = rows.filter((c) => routeFilters.Free(c) && !groups.get(PINNED)?.includes(c)).sort((a, b) => score(b) - score(a)).slice(0, 6); if (free.length) groups.set(FREE, free); }
    for (const c of drawn) {
      if ((groups.get(FREE)?.includes(c) || groups.get(PINNED)?.includes(c)) && !held?.cautions?.[c.provider]) continue;
      const k = c.why_not ? `${c.provider}\u0000off` : ids?.has(idOf(c.model)) ? SAME + idOf(c.model) : c.provider;
      groups.set(k, [...(groups.get(k) ?? []), c]);
    }
    for (const [k, g] of groups) if (k !== "Current" && !k.startsWith("\u0000")) groups.set(k, byLevel(g));
    if (ids && beside) groups.get(SAME + id)!.sort((a, b) => Number(b === cur) - Number(a === cur));
    return { groups: [...groups], hidden: f || prov !== "All" ? Math.max(0, rows.length - 300) : all.length - rows.length - (cur ? 1 : 0) + Math.max(0, rows.length - 300), folded: fold ? off : 0 };
  }, [held, heldPins, q, prov, current, showOff]);
  // the fade and the room under the last row only while the list scrolls (measured only when contents or height change)
  const [scrolls, setScrolls] = useState(false);
  useLayoutEffect(() => {
    const el = list.current;
    if (el) setScrolls(el.scrollHeight - parseFloat(getComputedStyle(el).paddingBottom) > el.clientHeight - 4);
  }, [groups.length, hidden, folded, above, prov, quick.length]);
  // the score column only where a row has one (a "Score" header stood over an empty column, design review 12)
  const scored = groups.some(([, rows]) => rows.some((c) => c.bench));
  const query = q.trim().toLowerCase();
  // a name typed here that makes something ("muse image") is found too, under what it makes
  const made = query && prov === "All" ? makes.flatMap((id) => { const rows = groupsOf(jobOf(jobs, id)!, null, query).flatMap(([, r]) => r); return rows.length ? [[id, rows] as const] : []; }) : [];
  const resetSearch = () => { setQ(""); setProv("All"); search.current?.focus(); };
  useLayoutEffect(() => { if (list.current) list.current.scrollTop = 0; }, [query, prov]);
  // a list that is loading or failed, and one that became ready while the picker was open; not "Models ready" under every
  // provider a search lists (two such lines took the room of the rows above them)
  const catalogs = models?.catalogs?.filter(({ provider, state }) => state !== "ready" || seenPending.has(provider)) ?? [];
  // a copy that could not be renewed is said: its prices may be old (a provider that was down read "ready", review 33)
  const old = oldLists(models?.catalogs ?? []), renewing = !!models?.catalogs?.some((c) => c.refreshing);
  const oldest = Math.min(...(models?.catalogs ?? []).flatMap((c) => (c.at != null ? [c.at] : [])));
  const refresh = (p?: string) => { search.current?.focus(); onRefreshModelList?.(p); };
  // the pins that can run now, for "Compare on a task"
  const ready = pinnedRows(heldPins, info, held?.choices ?? []).map(live).filter((c) => !c.why_not);
  const modelServer = models?.choices.some((c) => c.current && c.model_server);
  const effortLabel = modelServer && efforts.length === 3 && efforts.includes("on") && (efforts.includes("off") || efforts.includes("none")) ? "Thinking" : "Effort";
  const levelLabel = (e: string) => modelServer && e === "none" ? "Off" : e === "xhigh" ? (modelServer ? "Extra High" : "XHigh") : capital(e);
  return (
    <div ref={box} role="dialog" aria-label="Model and effort" style={above ? { ...place.style, height: place.style.maxHeight } : place.style} onKeyDown={keys}
      className={`tz-pop absolute ${place.side} left-0 z-10 flex flex-col overflow-hidden rounded-xl border border-line-strong bg-card shadow-composer`}>
      {makes.length > 0 && <div className="flex-none px-2.5 pb-1 pt-2"><Segmented label="What it makes" value={kind} options={[["chat", "Chat"], ...makes.map((id) => [id, id === "music" ? "Music" : JOB_NAME[id]] as const)]} onChange={(v, byKey) => setKind([v, !!byKey])} /></div>}
      {kind !== "chat" ? <JobList key={kind} quiet={byKey} job={jobOf(jobs, kind)!} now={making?.job === kind ? making.model : jobOf(jobs, kind)!.pick} inSettings={making?.job !== kind} onPick={(model) => onMaking!({ job: kind, model })} onProviders={onJobs} /> : <>
      <div className="flex items-center gap-2 border-b border-line-soft px-3 py-2 text-muted">
        <Search size={14} strokeWidth={1.5} />
        <input ref={search} autoFocus={!byKey} aria-label="Search models and providers" value={q} onChange={(e) => setQ(e.target.value)} placeholder="Search models and providers" className="min-w-0 flex-1 bg-transparent text-ink outline-none placeholder:text-faint" />
        {/* up here, where it takes no room from the rows: a line under them covered the one it was to hold still */}
        <span aria-live="polite" className="flex-none empty:hidden">{added > 0 && <button type="button" onClick={() => { settle(); search.current?.focus(); }} title={`The lists changed while this was open: ${added} more ${added === 1 ? "model" : "models"}`}
          className="-my-1 min-h-6 rounded px-1.5 text-[11.5px] text-accent-ink hover:bg-hover">Show {added} new</button>}</span>
        {q && <button type="button" aria-label="Clear model search" onClick={() => { setQ(""); search.current?.focus(); }} className="-my-1 grid size-6 place-items-center rounded hover:bg-hover"><X size={14} /></button>}
        {onRefreshModelList && !!models?.catalogs?.length && models.catalogs.some((c) => c.at !== undefined) && (
          <button type="button" aria-label="Refresh model lists" aria-busy={renewing} disabled={renewing} onClick={() => refresh()}
            title={renewing ? "Reading the providers’ model lists…" : `Read the providers’ model lists again${Number.isFinite(oldest) ? ` (oldest: ${since(oldest)})` : ""}`}
            className="-my-1 grid size-6 flex-none place-items-center rounded enabled:hover:bg-hover enabled:hover:text-ink"><RefreshCw size={13} strokeWidth={1.75} className={renewing ? "animate-spin" : ""} aria-hidden="true" /></button>
        )}
      </div>
      {providers.length > 2 && <ProviderTabs providers={providers} value={prov} onChange={setProv} className="border-b border-line-soft px-2 py-1.5" />}
      {prov === "Local" && <div className="px-3 pt-2 text-[11.5px] text-muted">On this computer. A server can still pass a request on to somewhere else.</div>}
      {efforts.length > 1 && onEffort && (
        <div className="border-b border-line-soft px-3 py-2 text-[12px]">
          <div className="flex items-center gap-2">
            <span className="text-faint">{effortLabel}</span>
            <Segmented label={effortLabel} wrap value={effort ?? ""} options={efforts.map((e) => [e, levelLabel(e)] as const)} onChange={onEffort} />
          </div>
          {effort && EFFORT_HINT[effort] && <div className="mt-1 text-[11.5px] text-faint">{EFFORT_HINT[effort]}</div>}
        </div>
      )}
      {models?.rebuild && <div className="border-b border-line-soft px-3 py-1.5 text-[12px] text-warn">Switching between Claude models: {models.rebuild}</div>}
      {/* scroll room under the sticky column heads and over the bottom fade (22 px; the last row needs the room under it
          too): a row reached by the keyboard is not under either */}
      <div ref={list} onPointerMove={touch} onWheel={touch} className={`tz-tiles scroll-pt-7 overflow-auto ${above ? "min-h-0 flex-1" : ""} ${scrolls ? "tz-scrollfade scroll-pb-6 pb-6!" : "pb-1.5"}`}>
        {quick.length > 0 && (
          <div className="border-b border-line-soft px-3 py-2">
            <div className="mb-1.5 text-[11px] font-medium text-faint">Recent</div>
            <div className="flex flex-wrap gap-1.5">
              {quick.map(live).map((c) => (
                <button key={choiceKey(c)} type="button" data-row disabled={!!c.why_not} onClick={() => pick(c)} title={[c.model, unDot(c.provider), c.why_not ?? priceSaid(c.price)].join(", ")}
                  className="inline-flex min-h-6 max-w-full items-center gap-1.5 rounded-md border border-line bg-card px-2.5 py-0.5 text-[11.5px] text-ink-2 hover:bg-hover hover:text-ink disabled:text-faint">
                  <span className="truncate">{isFree(c) ? besidePrice(c.model) : modelLabel(c.model)}</span>
                  <span className="max-w-[42%] truncate text-faint">{unDot(c.provider)}</span>
                  {isFree(c) && <span className="text-ok">free</span>}
                </button>
              ))}
            </div>
          </div>
        )}
        {/* what the numbers on the right are (until desktop 0.1.74 only a hover said: "8.4 (12)", "0.14 / 0.56");
            padding + spacer match the row button (pr-2) + pin column (w-6 mr-px) + the row's 5 px inset, so header, enabled, and disabled rows align 0 px */}
        {groups.length > 0 && <div className="sticky top-0 z-[1] flex items-center gap-2 bg-[var(--pop)] pb-0.5 pl-3 pr-0 pt-1.5 text-[11px] text-faint">
          <span className="flex-1">Model</span>{scored && <span className="w-[56px] flex-none text-right" title="tazuna bench: judge score out of 10 (runs)">Score / 10</span>}
          <span className="w-[140px] flex-none text-right" title="dollars per million tokens: input / cached input / output (– where the provider lists no cached price)">$ per M, in / cached / out</span>
          <span className="mr-1.5 w-6 flex-none" aria-hidden="true" /></div>}
        {!models && <div className="px-3 py-2 text-[12.5px] text-faint">Loading…</div>}
        {models && groups.length === 0 && made.length === 0 && <div role="status" className="px-4 py-4 text-[12.5px] text-muted">
          {query || prov !== "All" ? <>
            <div className="font-medium text-ink">No matching models{prov !== "All" ? ` in ${prov.replace(/^provider:/, "")}` : ""}</div>
            <button type="button" onClick={resetSearch} className="-ml-1.5 mt-1 min-h-6 rounded px-1.5 text-accent-ink hover:bg-hover">Clear search and filters</button>
          </> : <>No models are available yet. Search for a provider to connect it, or open Settings → Providers.</>}
        </div>}
        {groups.map(([key, rows], gi) => { const provider = key === "Current" || key.startsWith("\u0000") ? key : rows[0].provider;
          // its terms under its first group alone (a provider's rows that cannot run may follow as a second group)
          const caution = groups.findIndex(([k, r]) => k !== "Current" && !k.startsWith("\u0000") && r[0].provider === provider) === gi ? models?.cautions?.[provider] : undefined;
          const routes = key.startsWith(SAME), beside = key === "Current" ? new Set(same.get(idOf(rows[0].model))?.map((c) => c.provider)).size : 0;
          const link = "-my-1 ml-auto min-h-6 flex-none rounded px-1.5 text-[11.5px] font-normal text-accent-ink hover:bg-hover"; return (
          <div key={key} role="group" aria-label={routes ? `${modelLabel(rows[0].model)}, ${new Set(rows.map((c) => c.provider)).size} providers` : key === PINNED ? "Pinned" : key === FREE ? "Free" : provider}>
            <div className="flex items-center px-3 pb-0.5 pt-2.5 text-[13px] font-semibold text-muted">{provider === "Current" ? <>Current<Sep />{unDot(rows[0].provider)}
                {beside > 1 && !rows[0].why_not && <button type="button" className={link} title={`${modelLabel(rows[0].model)} on each provider that lists it: levels and prices side by side`}
                  onClick={() => { setQ(modelLabel(rows[0].model)); setProv("All"); search.current?.focus(); }}>Compare {beside} providers</button>}</>
              : key === PINNED ? <>Pinned{onBestOf && ready.length > 1 && <button type="button" className={link} title="One task on your pinned models, each in a worktree of its own; then you compare"
                  onClick={() => onBestOf(ready.slice(0, 4))}>Compare on a task…</button>}</>
              : routes ? <span title="The same model ID in each provider’s list. A provider may run its own version of it.">{modelLabel(rows[0].model)}<Sep /><span className="font-normal">{new Set(rows.map((c) => c.provider)).size} providers</span></span>
              : provider === FREE ? <>Free<Sep /><span className="font-normal">runs now</span></> : unDot(provider)}</div>
            {/* its terms once, under its name: in the warning colour only where the account may be at risk or it may refuse tazuna */}
            {caution?.note && <div className={`px-3 pb-0.5 text-[11.5px] ${caution.warn ? "text-warn" : "text-faint"}`}>{unDot(caution.note)}</div>}
            {(() => {
              // Disambiguate rows in the same group that share a display label (e.g. OmniRoute multi-channel Sonnet 4.6; review 25, P3).
              const labelCounts = new Map<string, number>();
              // ("GLM-5.3 (free)" is "GLM-5.3" here, its price says free; it and the paid one are still two names)
              const whole = (c: ModelChoice) => (routes ? unDot(c.provider) : modelLabel(c.model)), nameOf = (c: ModelChoice) => (!routes && isFree(c) ? besidePrice(c.model) : whole(c));
              for (const r of rows) labelCounts.set(whole(r), (labelCounts.get(whole(r)) ?? 0) + 1);
              // a route with terms of its own keeps them where its provider has no group here
              const warned = new Set<string>();
              return rows.map((shown) => {
              const c = live(shown), toKey = c.no_key && onKey, ck = choiceKey(shown), isPin = pinned.includes(ck);
              const baseName = nameOf(c), title = modelLabel(c.model);
              const terms = routes && !warned.has(c.provider) && models?.cautions?.[c.provider]?.warn ? models.cautions[c.provider].note : null;
              if (terms) warned.add(c.provider);
              // its price before: when the picker was last open (a pin), or when this list was drawn
              const was = c.why_not ? null : (key === PINNED || isPin ? info[ck]?.price : null) ?? shown.price;
              const went = was && !c.price.startsWith("from ") ? moved(was, c.price) : null, gone = !!c.why_not && !shown.why_not, bare = key === FREE || key === PINNED;
              const why = c.no_key ? NO_KEY[c.why_not ?? ""] ?? NO_KEY["no key"] : unDot(c.why_not ?? "");
              const dup = (labelCounts.get(whole(c)) ?? 0) > 1;
              const channel = dup && key !== PINNED && key !== FREE ? (c.model.includes("/") ? c.model.split("/")[0] : c.label && c.label !== baseName ? c.label : c.model) : "";
              // one unified calm tooltip per row (avoids 3 nested competing tooltips flickering horizontally)
              const rowTip = toKey ? NO_KEY[c.why_not ?? ""] ?? NO_KEY["no key"]
                : [c.model, unDot(c.why_not ?? c.place ?? ""), c.model_server ? c.url : c.price.includes("/") || c.price === "varies" ? priceSaid(c.price) : "", went ? `was ${priceSaid(was!)}` : "",
                   c.why_not ? "" : c.efforts?.length ? `effort ${levelsText(c.efforts)}${c.effort ? `, starts at ${c.effort}` : ""}` : ""].filter(Boolean).join(", ");
              return (
              <div key={`${key}|${ck}`} className={`group mx-[5px] flex items-center rounded-md hover:bg-hover ${c.current ? "bg-selected" : ""}`}>
                {/* (a row that went while you look at it keeps the focus, and does nothing) */}
                <button data-row disabled={!!c.why_not && !toKey && !gone} aria-disabled={gone || undefined} onClick={() => (toKey ? onKey(c.provider) : c.why_not ? undefined : pick(c))} title={rowTip}
                  className="flex min-w-0 flex-1 items-center gap-2 rounded-md py-[5px] pl-[7px] pr-2 text-left outline-offset-[-2px] hover:bg-transparent focus-visible:bg-hover disabled:cursor-default aria-disabled:cursor-default">
                  <span className="w-3.5 flex-none text-accent">{c.current && <Check size={14} strokeWidth={1.75} />}</span>
                  <span className="min-w-0 flex-1">
                    <span className={`block truncate ${c.why_not ? "text-faint" : "text-ink"}`}>{baseName}{channel && <span className="ml-1.5 font-mono text-[11px] font-normal text-faint">{channel}</span>}
                      {/* one line a row, the least needed last where it is cut: two lines each showed two pins and a half on the start page */}
                      {bare && <> <span className="ml-1 text-[11.5px] text-faint">{unDot(c.provider)}</span></>}
                      {went && <> <span className={`ml-1 text-[11.5px] tabular-nums ${went === "up" ? "text-warn" : "text-faint"}`}>was {inOut(was!)}</span></>}
                      {(routes || key === PINNED || gone) && <>{bare ? <Sep /> : " "}<span className={`text-[11.5px] text-faint ${bare ? "" : "ml-1"}`}>{!c.why_not ? levelsText(c.efforts) : key === PINNED ? PIN_WHY[c.why_not] ?? why : why}</span></>}</span>
                    {terms && <span className="block text-[11.5px] text-warn">{unDot(terms)}</span>}
                    {c.why_not && !gone && key !== PINNED && !(!c.no_key && /not installed/i.test(c.why_not)) && <span className="block truncate text-[11.5px] text-faint">{why}</span>}
                  </span>
                  {scored && <span className="w-[56px] flex-none whitespace-nowrap text-right text-[11.5px] tabular-nums text-faint">{c.bench}</span>}
                  <span className={`w-[140px] flex-none whitespace-nowrap text-right text-[11.5px] tabular-nums ${isFree(c) && !c.why_not ? "text-ok" : "text-muted"}`}>{c.model_server ? "model server" : c.price === "plan" ? (c.why_not ? shortWhy(c.why_not) : "on your plan") : price(c.price)}</span>
                </button>
                {!c.why_not || isPin ? (
                  <button type="button" onClick={() => togglePin(shown)} aria-label={`${isPin ? "Unpin" : "Pin"} ${title}${routes || key === PINNED ? ` on ${unDot(c.provider)}` : ""}`} title={isPin ? "Unpin" : pinned.length >= PINS ? `Pin to top (in place of the oldest of ${PINS})` : "Pin to top"}
                    className={`mr-px grid size-6 flex-none place-items-center rounded hover:bg-card ${isPin ? "text-warn" : "text-faint opacity-0 group-hover:opacity-100 focus-visible:opacity-100"}`}>
                    <Star size={12} strokeWidth={1.75} fill={isPin ? "currentColor" : "none"} />
                  </button>
                ) : <span className="mr-px w-6 flex-none" aria-hidden="true" />}
              </div>
            ); }); })()}
          </div>
        ); })}
        {made.map(([id, rows]) => (
          <div key={id} role="group" aria-label={JOB_NAME[id]}>
            <div className="flex items-center px-3 pb-0.5 pt-2.5 text-[13px] font-semibold text-muted">{JOB_NAME[id]}
              {rows.length > 4 && <button type="button" onClick={() => setKind([id, false])} className="-my-1 ml-auto min-h-6 flex-none rounded px-1.5 text-[11.5px] font-normal text-accent-ink hover:bg-hover">All {rows.length}</button>}</div>
            {rows.slice(0, 4).map((m) => <JobRow key={`${m.via}|${m.id}`} m={m} via unit onPick={() => onMaking!({ job: id, model: m.id })} />)}
          </div>
        ))}
        {folded > 0 && <button type="button" data-row onClick={() => { setShowOff(true); search.current?.focus(); }} title="Models that need a key, a sign-in or an install first"
          className={`${menuRow} items-center py-2 text-[11.5px] text-faint outline-offset-[-2px] hover:text-muted focus-visible:bg-hover`}>
          <span className="flex-1">{folded} more that can't run yet</span><span className="text-accent-ink">Show</span></button>}
        {hidden > 0 && <div className="px-3 py-2 text-[11.5px] text-faint">{q ? `${hidden.toLocaleString("en-US")} more: narrow the search` : `${hidden.toLocaleString("en-US")} more models: type to search them`}</div>}
      </div>
      {(catalogs.length > 0 || old) && (
        <div className="max-h-32 shrink-0 divide-y divide-line-soft overflow-auto border-t border-line-soft" aria-live="polite">
          {old && (
            <div className="flex items-center gap-3 px-3 py-2 text-[11.5px]">
              <div className="min-w-0 flex-1">
                <div className="flex items-center gap-1.5 font-medium text-ink"><span aria-hidden="true" className="size-1.5 shrink-0 rounded-full bg-warn" />
                  <span>{names(old.providers)}</span><span className="font-normal text-muted">{old.providers.length > 1 ? "Lists" : "List"} from {since(old.at)}</span></div>
                <p className="ml-3 mt-0.5 text-muted">{old.why ? `${old.why[0].toUpperCase()}${old.why.slice(1)}.` : "These couldn’t be read again."} Prices may have changed since.</p>
              </div>
              {onRefreshModelList && <button type="button" disabled={renewing} onClick={() => refresh(old.providers.length === 1 ? old.providers[0] : undefined)} className={listButton}>Try again</button>}
            </div>
          )}
          {catalogs.map(({ provider, state, failed }) => {
            const { label, tone } = CATALOG_STATUS[state], detail = state === "unavailable" && failed ? `A key is configured, but ${failed}.` : CATALOG_STATUS[state].detail;
            return (
              <div key={provider} className="flex items-center gap-3 px-3 py-2">
                <div className="min-w-0 flex-1">
                  <div className="flex items-center gap-1.5 text-[11.5px] font-medium text-ink">
                    <span aria-hidden="true" className={`size-1.5 shrink-0 rounded-full ${tone}`} />
                    <span>{provider}</span><span className="font-normal text-muted">{label}</span>
                  </div>
                  {detail && <p className="ml-3 mt-0.5 text-[11.5px] text-muted">{detail}</p>}
                </div>
                {state === "unavailable" && onRefreshModelList && (
                  <button type="button" aria-label={`Retry ${provider} model list`} onClick={() => refresh(provider)} className={listButton}>
                    Retry list
                  </button>
                )}
              </div>
            );
          })}
        </div>
      )}
      {/* rows for the arrows too (data-row), and Tab stops in WebKit */}
      {onModelServers && models?.servers && <button type="button" data-row="footer" tabIndex={0} onClick={onModelServers}
        className="flex flex-none items-center gap-2 border-t border-line-soft px-3 py-[7px] text-left text-ink outline-offset-[-2px] hover:bg-hover focus-visible:bg-hover">
        <span className="w-3.5 flex-none text-muted"><Plus size={14} strokeWidth={1.5} /></span>Add model server…</button>}
      {onBestOf && <button data-row="footer" tabIndex={0} onClick={() => onBestOf()} title="One task on two to four models, each in a worktree of its own; then you compare"
        className="flex flex-none items-center gap-2 border-t border-line-soft px-3 py-[7px] text-left text-ink outline-offset-[-2px] hover:bg-hover focus-visible:bg-hover">
        <span className="w-3.5 flex-none text-muted"><Columns3 size={14} strokeWidth={1.5} /></span>Try on several models…</button>}
      </>}
    </div>
  );
}

/** A small menu on the composer that closes on a click outside or Esc, placed as the model picker is (usePlace). The
 * keyboard moves through it: focus on the checked item (or the first) when it opens, arrows and Home/End between items,
 * Tab closes it (until desktop 0.1.77 focus stayed on the button and the arrows did nothing). */
export function Menu({ children, onClose, width = 240, height = 420, least, enough, className = "overflow-y-auto", own }: { enough?: number; children: React.ReactNode; onClose: () => void; width?: number; height?: number; least?: number; className?: string; /** what is in it takes the keyboard by itself (a search field) */ own?: boolean }) {
  const box = useRef<HTMLDivElement>(null);
  const place = usePlace(box, height, { width, whole: true, least, enough });
  const items = () => [...(box.current?.querySelectorAll<HTMLButtonElement>("button:not(:disabled)") ?? [])];
  useEffect(() => { if (own) return; const all = items(); (all.find((b) => b.querySelector("svg.lucide-check")) ?? all[0])?.focus(); }, []);
  const keys = (e: React.KeyboardEvent) => {
    const all = items(), i = all.indexOf(document.activeElement as HTMLButtonElement);
    const go = (n: number) => { e.preventDefault(); all[(n + all.length) % all.length]?.focus(); };
    if (e.key === "ArrowDown") go(i + 1); else if (e.key === "ArrowUp") go(i - 1); else if (e.key === "Home") go(0); else if (e.key === "End") go(all.length - 1);
    else if (e.key === "Tab") onClose();
  };
  useEffect(() => {
    const away = (e: MouseEvent) => { if (outside(box.current, e.target as Node)) onClose(); };
    const esc = (e: KeyboardEvent) => { if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); onClose(); } };
    document.addEventListener("mousedown", away);
    window.addEventListener("keydown", esc, true);
    return () => { document.removeEventListener("mousedown", away); window.removeEventListener("keydown", esc, true); };
  }, [onClose]);
  return <div ref={box} role="menu" onKeyDown={keys} style={{ width, ...place.style }} className={`tz-pop absolute ${place.side} left-0 z-10 ${className} rounded-xl border border-line-strong bg-card py-[5px] shadow-composer [&_button]:outline-offset-[-2px] [&_button:focus-visible]:bg-hover`}>{children}</div>;
}

/** In the picker's place when it throws: what happened, and a way back to it (`onAgain` draws it anew, its search empty). */
export function PickerFailed({ onAgain, onClose }: { onAgain: () => void; onClose: () => void }) {
  return (
    <Menu onClose={onClose} width={280}>
      <div role="alert" className="px-3 pb-1.5 pt-1 text-[12.5px]">
        <div className="font-medium text-ink">The model list stopped working</div>
        <div className="mt-0.5 text-muted">Your model and message are unchanged.</div>
      </div>
      <button role="menuitem" onClick={onAgain} className={menuItem}>
        <RefreshCw size={13} strokeWidth={1.75} className="flex-none text-muted" aria-hidden="true" />Open it again</button>
    </Menu>
  );
}

/** The current model's effort levels. */
export function EffortMenu({ efforts, current, onPick, onClose }: { efforts: string[]; current: string; onPick: (e: string) => void; onClose: () => void }) {
  return (
    <Menu onClose={onClose} width={160}>
      {efforts.map((e) => (
        <button key={e} role="menuitemradio" aria-checked={e === current} onClick={() => onPick(e)} className={menuItem}>
          <span className="w-3.5 text-accent">{e === current && <Check size={14} strokeWidth={1.75} />}</span>{capital(e)}
        </button>
      ))}
    </Menu>
  );
}
