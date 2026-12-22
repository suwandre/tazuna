import { Check, ChevronLeft, ChevronRight, Columns3, Plus, Search, Star, X } from "lucide-react";
import { useEffect, useLayoutEffect, useMemo, useRef, useState, type CSSProperties, type RefObject } from "react";
import type { ModelChoice, Models } from "../lib/tazuna";
import { capital, matchesWords, modelLabel, unDot } from "../lib/types";
import { menuItem, menuRow, rovingKeys, Segmented } from "./Controls";
import { Sep } from "./Sep";

const PINNED_KEY = "tazuna.pinned-models";
const RECENT_KEY = "tazuna.recent-models";
const choiceKey = (c: Pick<ModelChoice, "model" | "url" | "key_env" | "label">) => `${c.model}|${c.url ?? ""}|${c.key_env ?? ""}|${c.label ?? ""}`;
const readKeys = (k: string): string[] => { try { const v = JSON.parse(localStorage.getItem(k) ?? "[]"); return Array.isArray(v) ? v.filter((x) => typeof x === "string") : []; } catch { return []; } };
const writeKeys = (k: string, xs: string[]) => { try { localStorage.setItem(k, JSON.stringify(xs)); } catch { /* ignore */ } };

// The model picker over the composer: the terminal's /model catalog, grouped by provider. With nothing typed it lists the
// models usable now; typing searches all of them, and a row that needs a key or trust says what to do.
/** Where a popover on the composer opens: above the whole message box where it fits, else below it, else (neither side
 * has room) from its button over the box, as tall as the page
 * around it has room for. Every menu there uses it: the start page's box sits high, and the model picker (desktop 0.1.73)
 * and then the permission menu were cut off at the top; above a conversation's box a menu covered its text.
 * `line`: the line being typed, for a menu that completes it, which must never lie on it (review 30: on the start page
 * `/` was typed under its own menu). `whole`: a list left with a strip takes the page's height, over its button too: as
 * much as it holds, or (`"tall"`) all it may, for one that is still filling. */
export function usePlace(box: RefObject<HTMLElement | null>, want = 420, { width, line, whole }: { width?: number; line?: () => { top: number; bottom: number } | null; whole?: true | "tall" } = {}): { style: CSSProperties; side: string } {
  const [p, setP] = useState<{ down: boolean; lift: number; max: number; horizontal?: CSSProperties } | null>(null);
  useLayoutEffect(() => {
    const el = box.current, anchor = el?.parentElement;
    if (!el || !anchor) return;
    const card = anchor.closest("[data-composer]") ?? anchor;
    let clip: Element | null = card.parentElement;
    while (clip && clip !== document.body && !/auto|scroll|hidden/.test(getComputedStyle(clip).overflowY)) clip = clip.parentElement;
    const boundary = clip ?? document.body;
    const measure = () => {
      const a = anchor.getBoundingClientRect(), button = anchor.querySelector(":scope > button")?.getBoundingClientRect() ?? a, b = card.getBoundingClientRect(), v = boundary.getBoundingClientRect();
      const above = b.top - v.top - 12, below = v.bottom - b.bottom - 12, need = Math.min(want, el.scrollHeight);
      let down = above < need && below > above, lift = down ? b.bottom - a.bottom : a.top - b.top, room = down ? below : above;
      // no room on either side of the box (a long draft makes it tall): from its button, over the box's own text, rather than
      // a strip that showed no row (2026-12-01: the picker was a search field and its column heads)
      // (three rows of a completion are enough beside the box: over it, it hides what is being written)
      if (room < Math.min(need, line ? 125 : 320)) {
        const by = line?.() ?? a, up = by.top - v.top - 12, dn = v.bottom - by.bottom - 12;
        down = up < need && dn > up; lift = down ? by.bottom - a.bottom : a.top - by.top; room = down ? dn : up;
        if (whole && room < 260) { down = false; room = Math.min(whole === "tall" ? want : need, v.height - 24); lift = a.top - v.top - 20 - room; }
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
 * cached price listed), "free" for "0 / – / 0"; a pair "in / out" too. */
export function price(p: string): string {
  const parts = p.split("/").map((x) => x.trim());
  const n = parts.map(Number);
  const cachedGap = parts.length === 3 && parts[1] === "–";
  if (parts.length < 2 || parts.length > 3 || n.some((x, i) => Number.isNaN(x) && !(cachedGap && i === 1))) return p;
  const [input, output] = [n[0], n[n.length - 1]];
  if (input === 0 && output === 0) return "free";
  return parts.map((_, i) => (cachedGap && i === 1 ? "–" : n[i] === 0 ? "0" : n[i] >= 1 ? String(+n[i].toFixed(2)) : String(+n[i].toPrecision(2)))).join(" / ");
}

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

/** The picker's first group with nothing typed: the free models that run now. */
const FREE = "\u0000free";
const routeFilters: Record<string, (c: ModelChoice) => boolean> = {
  Free: (c) => !c.model_server && isFree(c),
  Plan: (c) => c.price === "plan",
  Loopback: (c) => {
    if (!c.url) return false;
    try { return ["127.0.0.1", "localhost", "[::1]"].includes(new URL(c.url).hostname); }
    catch { return false; }
  },
  Servers: (c) => !!c.model_server,
};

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

/** A row that cannot run, in a few words for its right-hand column: "not installed", never "on your plan" (design review 14). */
const shortWhy = (why: string) => (/not installed/i.test(why) ? "not installed" : /not signed in/i.test(why) ? "not signed in" : why.split(/[:.·]/)[0].trim());

const CATALOG_STATUS = {
  loading: { label: "Loading model list", detail: "A key is configured. Models will appear when the list is ready.", tone: "bg-live" },
  ready: { label: "Models ready", detail: "", tone: "bg-ok" },
  unavailable: { label: "Model list unavailable", detail: "A key is configured, but the list couldn’t load.", tone: "bg-warn" },
};

export function ModelPicker({ models, current, onPick, onClose, onKey, onRefreshModelList, onModelServers, onBestOf, efforts = [], effort, onEffort }: { models: Models | null; onPick: (c: ModelChoice) => void; onClose: () => void;
  onModelServers?: () => void;
  /** the conversation's model (its id): its row comes first, as "Current", even when it cannot run (the core marks only a
   * row that can) */
  current?: string;
  /** "Try on several models…": the picker's last row, in a project */
  onBestOf?: () => void;
  /** a row whose provider has no key: Settings on that provider, its key field open */
  onKey?: (provider: string) => void;
  onRefreshModelList?: (provider: string) => void;
  /** the current model's effort levels, chosen at the top (one pill for model and effort since desktop 0.1.70, as Claude,
   * MonoCode and DeepSeek Harness have it) */
  efforts?: string[]; effort?: string; onEffort?: (e: string) => void }) {
  const [q, setQ] = useState("");
  const [prov, setProv] = useState("All");
  const [pinned, setPinned] = useState<string[]>(() => readKeys(PINNED_KEY));
  const [recents, setRecents] = useState<string[]>(() => readKeys(RECENT_KEY));
  // a search's rows that cannot run, shown after a click on the line that counts them (a new search folds them again)
  const [showOff, setShowOff] = useState(false);
  useEffect(() => setShowOff(false), [q, prov]);
  const [seenPending, setSeenPending] = useState<Set<string>>(() => new Set());
  const box = useRef<HTMLDivElement>(null);
  const search = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const place = usePlace(box, 480, { width: 554, whole: "tall" });
  // above the box it opens as tall as the room there and stays so: it grew and shrank from its bottom as you typed, and the
  // search field went from y 207 to 72 to 318 (design review 14); the list scrolls inside. Below the box its top is fixed
  // anyway, and it is as tall as what it lists
  const above = place.side.startsWith("bottom") && place.style.maxHeight != null;
  const pick = (c: ModelChoice) => {
    const k = choiceKey(c);
    const next = [k, ...recents.filter((x) => x !== k)].slice(0, 6);
    setRecents(next); writeKeys(RECENT_KEY, next);
    onPick(c);
  };
  const togglePin = (c: ModelChoice) => {
    const k = choiceKey(c);
    const next = pinned.includes(k) ? pinned.filter((x) => x !== k) : [k, ...pinned].slice(0, 12);
    setPinned(next); writeKeys(PINNED_KEY, next);
  };
  // the keyboard through the rows (design review 13: only a click picked): Enter in the search takes the first row that
  // can be taken (a "no key" row opens Settings; nothing typed: the current model stays, the picker shuts), ArrowDown goes
  // to it, the arrows, Home and End between rows, ArrowUp from the first back to the search; Enter or Space on a row is
  // its button's own. Not while an input method composes (its Enter takes the word)
  const keys = (e: React.KeyboardEvent) => {
    if (e.nativeEvent.isComposing || e.keyCode === 229) return;
    const rows = [...(box.current?.querySelectorAll<HTMLButtonElement>("button[data-row]:not(:disabled)") ?? [])];
    const inSearch = e.target === search.current, i = rows.indexOf(e.target as HTMLButtonElement);
    const inTabs = !!(e.target as Element | null)?.closest?.("[role=tablist]");
    if (inSearch && e.key === "Enter" && !q.trim()) { e.preventDefault(); onClose(); return; }
    if (!rows.length || (!inSearch && !inTabs && i < 0)) return;
    const go = (n: number) => { e.preventDefault(); const to = n < 0 ? search.current : rows[Math.min(n, rows.length - 1)]; to?.focus({ preventScroll: true }); to?.scrollIntoView({ block: "nearest" }); };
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
  const providers = useMemo(() => {
    const usable = (models?.choices ?? []).filter((c) => !c.why_not);
    const filters = Object.keys(routeFilters).filter((name) => usable.some(routeFilters[name]));
    return ["All", ...filters, ...new Set(usable.map((c) => `provider:${c.provider}`))];
  }, [models]);
  useEffect(() => { if (models && !providers.includes(prov)) setProv("All"); }, [providers, prov, models]);
  const quick = useMemo(() => {
    if (q.trim() || prov !== "All" || !models) return [];
    const usable = new Map(models.choices.filter((c) => !c.why_not).map((c) => [choiceKey(c), c]));
    const ids = [...new Set([...pinned, ...recents])];
    return ids.map((k) => usable.get(k)).filter((c): c is ModelChoice => !!c).slice(0, 6);
  }, [models, q, prov, pinned, recents]);
  const { groups, hidden, folded } = useMemo(() => {
    const all = models?.choices ?? [], f = q.trim().toLowerCase();
    // the conversation's own row, first: the one the core marks, else (it marks none that cannot run) its model's, Claude's
    // where several providers have it
    const same = () => { const name = modelLabel(current), s = all.filter((c) => c.model === current || modelLabel(c.model) === name); return s.find((c) => c.provider === "Claude") ?? s.find((c) => !c.why_not) ?? s[0]; };
    const cur = all.find((c) => c.current) ?? (current ? same() : undefined);
    const inProv = (c: ModelChoice) => prov === "All" || (Object.hasOwn(routeFilters, prov) ? routeFilters[prov](c) : `provider:${c.provider}` === prov);
    // "free" finds a model priced at nothing too, not only one named "(free)" (review 16: HY4 Flash and ERNIE on Mortera
    // were missed)
    const found = (c: ModelChoice) => matchesWords(f, [modelLabel(c.model), c.label, c.model, c.place, c.provider, isFree(c) ? "free" : ""].join(" "));
    const words = f.split(/\s+/).filter(Boolean), named = (c: ModelChoice) => words.filter((w) => c.provider.toLowerCase().includes(w)).length;
    const pool = all.filter(inProv);
    const matched = (f ? pool.filter(found).sort((a, b) => Number(!!a.why_not) - Number(!!b.why_not) || named(b) - named(a)) : pool.filter((c) => !c.why_not)).filter((c) => c !== cur);
    const off = matched.filter((c) => c.why_not).length, fold = !!f && off > 0 && off < matched.length && !showOff;
    const rows = fold ? matched.filter((c) => !c.why_not) : matched;
    const groups = new Map<string, ModelChoice[]>(cur && inProv(cur) && (!f || found(cur)) ? [["Current", [cur]]] : []);
    // nothing typed and unfiltered: the free models that run now first, best scored first
    if (!f && prov === "All") { const free = rows.filter(routeFilters.Free).sort((a, b) => score(b) - score(a)).slice(0, 6); if (free.length) groups.set(FREE, free); }
    for (const c of rows.slice(0, 300)) {
      if (groups.get(FREE)?.includes(c) && !models?.cautions?.[c.provider]) continue;
      const k = c.why_not ? `${c.provider}\u0000off` : c.provider;
      groups.set(k, [...(groups.get(k) ?? []), c]);
    }
    for (const [k, g] of groups) if (k !== "Current" && k !== FREE) groups.set(k, byLevel(g));
    return { groups: [...groups], hidden: f || prov !== "All" ? Math.max(0, rows.length - 300) : all.length - rows.length - (cur ? 1 : 0) + Math.max(0, rows.length - 300), folded: fold ? off : 0 };
  }, [models, q, prov, current, showOff]);
  // the fade and the room under the last row only while the list scrolls (measured only when contents or height change)
  const [scrolls, setScrolls] = useState(false);
  useLayoutEffect(() => {
    const el = list.current;
    if (el) setScrolls(el.scrollHeight - parseFloat(getComputedStyle(el).paddingBottom) > el.clientHeight - 4);
  }, [groups.length, hidden, folded, above, prov, quick.length]);
  // the score column only where a row has one (a "Score" header stood over an empty column, design review 12)
  const scored = groups.some(([, rows]) => rows.some((c) => c.bench));
  const query = q.trim().toLowerCase();
  const resetSearch = () => { setQ(""); setProv("All"); search.current?.focus(); };
  useLayoutEffect(() => { if (list.current) list.current.scrollTop = 0; }, [query, prov]);
  // a list that is loading or failed, and one that became ready while the picker was open; not "Models ready" under every
  // provider a search lists (two such lines took the room of the rows above them)
  const catalogs = models?.catalogs?.filter(({ provider, state }) => state !== "ready" || seenPending.has(provider)) ?? [];
  const modelServer = models?.choices.some((c) => c.current && c.model_server);
  const effortLabel = modelServer && efforts.length === 3 && efforts.includes("on") && (efforts.includes("off") || efforts.includes("none")) ? "Thinking" : "Effort";
  const levelLabel = (e: string) => modelServer && e === "none" ? "Off" : modelServer && e === "xhigh" ? "Extra High" : capital(e);
  return (
    <div ref={box} role="dialog" aria-label="Model and effort" style={above ? { ...place.style, height: place.style.maxHeight } : place.style} onKeyDown={keys}
      className={`tz-pop absolute ${place.side} left-0 z-10 flex flex-col overflow-hidden rounded-xl border border-line-strong bg-card shadow-composer`}>
      <div className="flex items-center gap-2 border-b border-line-soft px-3 py-2 text-muted">
        <Search size={14} strokeWidth={1.5} />
        <input ref={search} autoFocus aria-label="Search models and providers" value={q} onChange={(e) => setQ(e.target.value)} placeholder="Search models and providers" className="min-w-0 flex-1 bg-transparent text-ink outline-none placeholder:text-faint" />
        {q && <button type="button" aria-label="Clear model search" onClick={() => { setQ(""); search.current?.focus(); }} className="-my-1 grid size-6 place-items-center rounded hover:bg-hover"><X size={14} /></button>}
      </div>
      {providers.length > 2 && <ProviderTabs providers={providers} value={prov} onChange={setProv} className="border-b border-line-soft px-2 py-1.5" />}
      {prov === "Loopback" && <div className="px-3 pt-2 text-[11.5px] text-muted">Endpoints on this machine. A server can still forward requests elsewhere.</div>}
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
      <div ref={list} className={`scroll-pt-7 overflow-auto ${above ? "min-h-0 flex-1" : ""} ${scrolls ? "tz-scrollfade scroll-pb-6 pb-6!" : "pb-1.5"}`}>
        {quick.length > 0 && (
          <div className="border-b border-line-soft px-3 py-2">
            <div className="mb-1.5 text-[11px] font-medium text-faint">Pinned &amp; recent</div>
            <div className="flex flex-wrap gap-1.5">
              {quick.map((c) => (
                <button key={choiceKey(c)} type="button" data-row onClick={() => pick(c)} title={`${c.model}, ${unDot(c.provider)}`}
                  className={`inline-flex min-h-6 max-w-full items-center gap-1.5 rounded-md border px-2.5 py-0.5 text-[11.5px] ${c.current ? "border-accent/50 bg-selected font-medium text-ink" : "border-line bg-card text-ink-2 hover:bg-hover hover:text-ink"}`}>
                  {pinned.includes(choiceKey(c)) && <Star size={11} fill="currentColor" className="flex-none text-muted" />}
                  <span className="truncate">{modelLabel(c.model)}</span>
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
          <span className="flex-1">Model</span>{scored && <span className="w-[64px] flex-none text-right" title="tazuna bench: judge score out of 10 (runs)">Score / 10</span>}
          <span className="w-[168px] flex-none text-right" title="dollars per million tokens: input / cached input / output (– where the provider lists no cached price)">$ per M, in / cached / out</span>
          <span className="mr-1.5 w-6 flex-none" aria-hidden="true" /></div>}
        {!models && <div className="px-3 py-2 text-[12.5px] text-faint">Loading…</div>}
        {models && groups.length === 0 && <div role="status" className="px-4 py-4 text-[12.5px] text-muted">
          {query || prov !== "All" ? <>
            <div className="font-medium text-ink">No matching models{prov !== "All" ? ` in ${prov.replace(/^provider:/, "")}` : ""}</div>
            <button type="button" onClick={resetSearch} className="-ml-1.5 mt-1 min-h-6 rounded px-1.5 text-accent-ink hover:bg-hover">Clear search and filters</button>
          </> : <>No models are available yet. Search for a provider to connect it, or open Settings → Providers.</>}
        </div>}
        {groups.map(([key, rows], gi) => { const provider = key === "Current" || key === FREE ? key : rows[0].provider;
          // its terms under its first group alone (a provider's rows that cannot run may follow as a second group)
          const caution = groups.findIndex(([k, r]) => k !== "Current" && k !== FREE && r[0].provider === provider) === gi ? models?.cautions?.[provider] : undefined; return (
          <div key={key}>
            <div className="flex items-center px-3 pb-0.5 pt-2.5 text-[13px] font-semibold text-muted">{provider === "Current" ? <>Current<Sep />{unDot(rows[0].provider)}</> : provider === FREE ? <>Free<Sep /><span className="font-normal">runs now</span></> : unDot(provider)}</div>
            {/* its terms once, under its name: in the warning colour only where the account may be at risk or it may refuse tazuna */}
            {caution?.note && <div className={`px-3 pb-0.5 text-[11.5px] ${caution.warn ? "text-warn" : "text-faint"}`}>{unDot(caution.note)}</div>}
            {(() => {
              // Disambiguate rows in the same group that share a display label (e.g. OmniRoute multi-channel Sonnet 4.6; review 25, P3).
              const labelCounts = new Map<string, number>();
              for (const r of rows) { const n = modelLabel(r.model); labelCounts.set(n, (labelCounts.get(n) ?? 0) + 1); }
              return rows.map((c) => {
              const toKey = c.no_key && onKey, ck = choiceKey(c), isPin = pinned.includes(ck);
              const baseName = modelLabel(c.model);
              const dup = (labelCounts.get(baseName) ?? 0) > 1;
              const channel = dup ? (c.model.includes("/") ? c.model.split("/")[0] : c.label && c.label !== baseName ? c.label : c.model) : "";
              // one unified calm tooltip per row (avoids 3 nested competing tooltips flickering horizontally)
              const rowTip = toKey ? NO_KEY[c.why_not ?? ""] ?? NO_KEY["no key"]
                : [c.model, unDot(c.why_not ?? c.place ?? ""), c.model_server ? c.url : c.price.includes("/") ? `$${price(c.price).replaceAll(" / ", " / $").replace("$–", "–")} per M tokens (${c.price.split("/").length === 3 ? "in / cached / out" : "in / out"})` : ""].filter(Boolean).join(", ");
              return (
              <div key={`${key}|${ck}`} className={`group mx-[5px] flex items-center rounded-md hover:bg-hover ${c.current ? "bg-selected" : ""}`}>
                <button data-row disabled={!!c.why_not && !toKey} onClick={() => (toKey ? onKey(c.provider) : pick(c))} title={rowTip}
                  className="flex min-w-0 flex-1 items-center gap-2 rounded-md py-[5px] pl-[7px] pr-2 text-left outline-offset-[-2px] hover:bg-transparent focus-visible:bg-hover disabled:cursor-default">
                  <span className="w-3.5 flex-none text-accent">{c.current && <Check size={14} strokeWidth={1.75} />}</span>
                  <span className="min-w-0 flex-1">
                    <span className={`block truncate ${c.why_not ? "text-faint" : "text-ink"}`}>{baseName}{channel && <span className="ml-1.5 font-mono text-[11px] font-normal text-faint">{channel}</span>}</span>
                    {c.why_not && !(!c.no_key && /not installed/i.test(c.why_not)) && <span className="block truncate text-[11.5px] text-faint">{c.no_key ? NO_KEY[c.why_not ?? ""] ?? NO_KEY["no key"] : unDot(c.why_not)}</span>}
                    {key === FREE && <span className="block truncate text-[11.5px] text-faint">{unDot(c.provider)}</span>}
                  </span>
                  {scored && <span className="w-[64px] flex-none whitespace-nowrap text-right text-[11.5px] tabular-nums text-faint">{c.bench}</span>}
                  <span className={`w-[168px] flex-none whitespace-nowrap text-right text-[11.5px] tabular-nums ${isFree(c) && !c.why_not ? "text-ok" : "text-muted"}`}>{c.model_server ? "model server" : c.price === "plan" ? (c.why_not ? shortWhy(c.why_not) : "on your plan") : price(c.price)}</span>
                </button>
                {!c.why_not ? (
                  <button type="button" onClick={() => togglePin(c)} aria-label={isPin ? `Unpin ${baseName}` : `Pin ${baseName}`} title={isPin ? "Unpin" : "Pin to top"}
                    className={`mr-px grid size-6 flex-none place-items-center rounded hover:bg-card ${isPin ? "text-warn" : "text-faint opacity-0 group-hover:opacity-100 focus-visible:opacity-100"}`}>
                    <Star size={12} strokeWidth={1.75} fill={isPin ? "currentColor" : "none"} />
                  </button>
                ) : <span className="mr-px w-6 flex-none" aria-hidden="true" />}
              </div>
            ); }); })()}
          </div>
        ); })}
        {folded > 0 && <button type="button" data-row onClick={() => { setShowOff(true); search.current?.focus(); }} title="Models that need a key, a sign-in or an install first"
          className={`${menuRow} items-center py-2 text-[11.5px] text-faint outline-offset-[-2px] hover:text-muted focus-visible:bg-hover`}>
          <span className="flex-1">{folded} more that can't run yet</span><span className="text-accent-ink">Show</span></button>}
        {hidden > 0 && <div className="px-3 py-2 text-[11.5px] text-faint">{q ? `${hidden.toLocaleString("en-US")} more: narrow the search` : `${hidden.toLocaleString("en-US")} more models: type to search them`}</div>}
      </div>
      {catalogs.length > 0 && (
        <div className="max-h-32 shrink-0 divide-y divide-line-soft overflow-auto border-t border-line-soft" aria-live="polite">
          {catalogs.map(({ provider, state }) => {
            const { label, detail, tone } = CATALOG_STATUS[state];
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
                  <button type="button" aria-label={`Retry ${provider} model list`} onClick={() => { search.current?.focus(); onRefreshModelList(provider); }}
                    className="shrink-0 rounded-md border border-line px-2 py-1 text-[11.5px] text-ink hover:bg-hover focus-visible:outline focus-visible:outline-accent">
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
      {onBestOf && <button data-row="footer" tabIndex={0} onClick={onBestOf} title="One task on two to four models, each in a worktree of its own; then you compare"
        className="flex flex-none items-center gap-2 border-t border-line-soft px-3 py-[7px] text-left text-ink outline-offset-[-2px] hover:bg-hover focus-visible:bg-hover">
        <span className="w-3.5 flex-none text-muted"><Columns3 size={14} strokeWidth={1.5} /></span>Try on several models…</button>}
    </div>
  );
}

/** A small menu on the composer that closes on a click outside or Esc, placed as the model picker is (usePlace). The
 * keyboard moves through it: focus on the checked item (or the first) when it opens, arrows and Home/End between items,
 * Tab closes it (until desktop 0.1.77 focus stayed on the button and the arrows did nothing). */
export function Menu({ children, onClose, width = 240 }: { children: React.ReactNode; onClose: () => void; width?: number }) {
  const box = useRef<HTMLDivElement>(null);
  const place = usePlace(box, 420, { width, whole: true });
  const items = () => [...(box.current?.querySelectorAll<HTMLButtonElement>("button:not(:disabled)") ?? [])];
  useEffect(() => { const all = items(); (all.find((b) => b.querySelector("svg.lucide-check")) ?? all[0])?.focus(); }, []);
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
  return <div ref={box} role="menu" onKeyDown={keys} style={{ width, ...place.style }} className={`tz-pop absolute ${place.side} left-0 z-10 overflow-y-auto rounded-xl border border-line-strong bg-card py-[5px] shadow-composer [&_button]:outline-offset-[-2px] [&_button:focus-visible]:bg-hover`}>{children}</div>;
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
