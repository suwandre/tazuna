import { base } from "../lib/folders";
import { Search } from "lucide-react";
import { Fragment, useEffect, useMemo, useRef, useState } from "react";
import { useDialog } from "../lib/dialog";
import { core, inTauri, menuKeys, type SearchHit } from "../lib/tazuna";
import { keysOf, shortTitle } from "../lib/types";
import { dialogShell, KeyHints, Segmented } from "./Controls";
import { age } from "./Sidebar";

/** One thing the palette can do: shown under its group, found by its label and `keywords`. */
export type Action = { id: string; group: string; label: string; hint?: string; keys?: string; keywords?: string; unavailable?: string; /** a chat's ID: found by it, and said on the row then */ code?: string; run: () => void };

// Cmd-K: every action of the window in one searchable list (new chat, folders, conversations, model, effort, mode, undo,
// theme). Arrows move, Enter runs, Esc closes. With nothing typed it shows the first few of each group.
/** The typed words marked in a row's label, so it shows why the row matched. */
function marked(label: string, q: string) {
  const words = q.toLowerCase().split(/\s+/).filter(Boolean);
  if (!words.length) return label;
  const re = new RegExp(`(${words.map((w) => w.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")).join("|")})`, "ig");
  return label.split(re).map((p, i) => (i % 2 ? <mark key={i} className="rounded-[2px] bg-accent-soft text-ink">{p}</mark> : p));
}

/** The rows for what was typed: every word somewhere in the row (its group, label, hint or keywords), the label's matches
 * first (a label that starts with a word, then a word of it that does, then one that holds it), then those found only in
 * the hint or keywords; each group where its best row falls, in its own order. "set" listed Auto (its hint says "reset")
 * above Settings (design review 14). */
export function ranked(actions: Action[], q: string): Action[] {
  const words = q.toLowerCase().split(/\s+/).filter(Boolean);
  const hits = actions.filter((a) => { const t = `${a.group} ${a.label} ${a.hint ?? ""} ${a.keywords ?? ""} ${a.code ? `chat ${a.code}` : ""}`.toLowerCase(); return words.every((w) => t.includes(w)); });
  const rank = (a: Action) => Math.max(...words.map((w) => { const l = a.label.toLowerCase(), i = l.indexOf(w); return i === 0 ? 0 : new RegExp(`\\b${w.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}`).test(l) ? 1 : i > 0 ? 2 : 3; }));
  const r = new Map(hits.map((a) => [a, rank(a)])), best = new Map<string, number>();
  for (const a of hits) best.set(a.group, Math.min(best.get(a.group) ?? 9, r.get(a)!));
  const groups = [...best.keys()];
  return hits.map((a, i) => [a, i] as const).sort(([a, i], [b, j]) => best.get(a.group)! - best.get(b.group)! || groups.indexOf(a.group) - groups.indexOf(b.group) || r.get(a)! - r.get(b)! || i - j).map(([a]) => a);
}
export function demo() {
  const run = () => {};
  const a: Action[] = [{ id: "auto", group: "Permission mode", label: "Auto", hint: "asks before rm, reset --hard", run }, { id: "settings", group: "Window", label: "Settings: provider keys", run },
    { id: "theme", group: "Window", label: "Light or dark", run }, { id: "up", group: "Window", label: "Check for updates", keywords: "upgrade version", run }, { id: "asset", group: "Projects", label: "my-assets", run }];
  const got = (q: string) => ranked(a, q).map((x) => x.id).join(",");
  if (got("set") !== "settings,asset,auto" || got("up") !== "up" || got("version") !== "up" || got("") !== "auto,settings,theme,up,asset") throw new Error(`palette: ${got("set")} | ${got("")}`);
  console.log("palette ok");
}

export function Palette({ actions, onClose, query = "", within = "all", searchDirs = [], placeName = base, home, onOpenHit }: {
  actions: Action[]; onClose: () => void; query?: string; /** "msgs": opened on the messages */ within?: "all" | "msgs";
  /** folders to scan when the user switches ⌘K to Messages full-text search (review 24, S3) */
  searchDirs?: string[]; placeName?: (dir: string) => string; home?: string | null; onOpenHit?: (dir: string | null, hit: SearchHit) => void;
}) {
  const [q, setQ] = useState(query);
  const [mode, setMode] = useState<"all" | "msgs">(within);
  const [sel, setSel] = useState(0);
  const [hits, setHits] = useState<SearchHit[]>([]);
  const [searching, setSearching] = useState(false);
  const [failed, setFailed] = useState(false);
  const dialog = useDialog();
  const list = useRef<HTMLDivElement>(null);
  const inputRef = useRef<HTMLInputElement>(null);
  const latestQuery = useRef(""), found = useRef<Record<string, SearchHit[]>>({});
  const switchMode = (next: "all" | "msgs") => {
    setMode(next);
    // Keep typing uninterrupted when switching Commands <-> Messages (review 25, P2).
    requestAnimationFrame(() => inputRef.current?.focus());
  };
  const rows = useMemo(() => {
    const words = q.toLowerCase().split(/\s+/).filter(Boolean);
    if (!words.length) {
      const seen = new Map<string, number>();
      return actions.filter((a) => { const n = seen.get(a.group) ?? 0; seen.set(a.group, n + 1); return n < 5; });
    }
    return ranked(actions, q).slice(0, 60);
  }, [actions, q]);
  useEffect(() => {
    if (!inTauri) return;
    // Guard against stale async search replies arriving out of order while typing rapidly (review 25, P2).
    const off = core.onSessionSearch((r) => {
      if (r.query.trim() !== latestQuery.current) return;
      // (each of the user's other computers answers for itself, a moment later)
      found.current[r.pc ?? ""] = r.hits;
      setHits([...found.current[""] ?? [], ...Object.entries(found.current).filter(([k]) => k).flatMap(([, h]) => h)]);
      if (!r.pc) setSearching(false);
    });
    return () => { off.then((f) => f()); };
  }, []);
  useEffect(() => {
    if (mode !== "msgs" || !inTauri || !searchDirs.length) return;
    const trimmed = q.trim();
    latestQuery.current = trimmed;
    // Never leave the previous query's first result actionable under new text.
    found.current = {}; setHits([]); setFailed(false);
    if (trimmed.length < 2) { setSearching(false); return; }
    setSearching(true);
    const t = setTimeout(() => { core.searchSessions(searchDirs, trimmed).catch(() => {
      if (latestQuery.current === trimmed) { setSearching(false); setFailed(true); }
    }); }, 180);
    return () => { clearTimeout(t); latestQuery.current = ""; };
  }, [mode, q, searchDirs.join("|")]);
  // on the one in use where the words name its kind only ("effort"): Enter lowered High to Low, the first row (review 48)
  useEffect(() => {
    const first = rows[0], word = q.trim().toLowerCase();
    setSel(mode === "all" && word && first && !first.label.toLowerCase().includes(word) ? Math.max(0, rows.findIndex((a) => a.group === first.group && a.hint === "current")) : 0);
  }, [q, mode, hits.length]);
  useEffect(() => { list.current?.querySelector(`[data-i="${sel}"]`)?.scrollIntoView({ block: "nearest" }); }, [sel]);
  const closeRef = useRef(onClose);
  closeRef.current = onClose;
  useEffect(() => {
    const esc = (e: KeyboardEvent) => { if (e.key === "Escape" && !e.isComposing && e.keyCode !== 229) { e.preventDefault(); e.stopPropagation(); closeRef.current(); } };
    window.addEventListener("keydown", esc, true);
    return () => window.removeEventListener("keydown", esc, true);
  }, []);
  const move = (dir: 1 | -1) => {
    const len = mode === "msgs" ? hits.length : rows.length;
    if (!len) return;
    setSel((s) => {
      if (mode === "msgs") return (s + dir + len) % len;
      for (let step = 1; step <= len; step++) {
        const next = (s + dir * step + len) % len;
        if (!rows[next].unavailable) return next;
      }
      return s;
    });
  };
  const run = (a?: Action) => { if (!a || a.unavailable) return; onClose(); a.run(); };
  const openHit = (h?: SearchHit) => { if (!h || !onOpenHit) return; onClose(); onOpenHit(h.dir === home ? null : h.dir, h); };
  return (
    <div onMouseDown={onClose} className="tz-fade fixed inset-0 z-30 flex justify-center bg-scrim pt-[12vh]">
      <div ref={dialog} role="dialog" aria-modal="true" aria-label="Commands" tabIndex={-1} onMouseDown={(e) => e.stopPropagation()}
        className="tz-dialog flex max-h-[60vh] w-[580px] max-w-[calc(100vw-5rem)] flex-col self-start overflow-hidden rounded-xl border border-line-strong bg-main">
        <div className="flex items-center gap-2 border-b border-line-soft px-3.5 py-2.5 text-muted">
          <Search size={15} strokeWidth={1.5} className="flex-none" />
          <input ref={inputRef} autoFocus value={q} aria-label={mode === "msgs" ? "Search messages" : "Search commands"} onChange={(e) => setQ(e.target.value)}
            placeholder={mode === "msgs" ? "Search inside all past messages…" : "Type a command, a conversation or a model"}
            onKeyDown={(e) => {
              if (e.nativeEvent.isComposing || e.keyCode === 229) return;
              if (e.key === "ArrowDown") { e.preventDefault(); move(1); }
              else if (e.key === "ArrowUp") { e.preventDefault(); move(-1); }
              else if (e.key === "Tab" && !e.shiftKey && inTauri && onOpenHit && searchDirs.length > 0) { e.preventDefault(); switchMode(mode === "all" ? "msgs" : "all"); }
              else if (e.key === "Enter") { e.preventDefault(); if (mode === "msgs") openHit(hits[sel]); else run(rows[sel]); }
            }}
            className="min-w-0 flex-1 bg-transparent text-[14px] text-ink outline-none placeholder:text-faint" />
          {inTauri && onOpenHit && searchDirs.length > 0 && (
            <Segmented label="Search scope" value={mode} options={[["all", "Commands"], ["msgs", "Messages"]]} onChange={(v) => switchMode(v)} />
          )}
        </div>
        <div ref={list} className="tz-tiles overflow-auto py-1">
          {mode === "msgs" ? (
            <>
              {q.trim().length < 2 && <div className="px-3.5 py-3 text-[12.5px] text-faint">Type at least 2 characters to search across all saved conversations.</div>}
              {q.trim().length >= 2 && searching && hits.length === 0 && <div className="px-3.5 py-3 text-[12.5px] text-faint">Searching conversations…</div>}
              {q.trim().length >= 2 && !searching && hits.length === 0 && <div role="status" className="px-4 py-5 text-[12.5px] text-muted [overflow-wrap:anywhere]">
                {failed ? "Could not search conversations. Edit your query to try again." : <>No messages match “{q.trim()}”. Try fewer words.</>}
              </div>}
              {hits.map((h, i) => (<Fragment key={`${h.dir}:${h.id}`}>
                {h.near && !hits[i - 1]?.near && <div className="flex items-baseline gap-2 px-3.5 pb-0.5 pt-2 text-[11.5px] font-medium text-faint">Close in meaning{i === 0 && <span className="font-normal">No message has all these words. These are about it</span>}</div>}
                <button data-i={i} onMouseMove={() => setSel(i)} onClick={() => openHit(h)}
                  className={`flex w-full flex-col gap-0.5 px-3.5 py-2 text-left ${i === sel ? "bg-selected text-ink" : "text-ink-2"}`}>
                  <span className="flex w-full items-baseline gap-2">
                    <span className="min-w-0 flex-1 truncate font-medium text-ink">{shortTitle(h.title, h.named) || "(no message)"}</span>
                    <span className="flex-none text-[11.5px] tabular-nums text-faint">{placeName(h.dir)}, {age(h.at)}</span>
                  </span>
                  <span className="line-clamp-2 text-[12px] text-muted">{h.near ? h.snippet : marked(h.snippet, q)}</span>
                </button>
              </Fragment>))}
            </>
          ) : (
            <>
              {rows.length === 0 && <div role="status" className="px-4 py-5 text-[12.5px] text-muted">Nothing matches. {inTauri && onOpenHit && searchDirs.length > 0 && <button onClick={() => switchMode("msgs")} className="min-h-6 rounded px-1 text-accent-ink hover:bg-hover">Search inside messages</button>}</div>}
              {rows.map((a, i) => (
                <div key={a.id}>
                  {(i === 0 || rows[i - 1].group !== a.group) && <div className="px-3.5 pb-0.5 pt-2 text-[11.5px] font-medium text-faint">{a.group}</div>}
                  <button data-i={i} disabled={!!a.unavailable} title={a.unavailable} onMouseMove={() => setSel(i)} onClick={() => run(a)}
                    className={`flex w-full items-center gap-3 px-3.5 py-[6px] text-left disabled:cursor-default disabled:text-faint ${i === sel ? "bg-selected text-ink" : "text-ink-2"}`}>
                    <span className="min-w-0 flex-1 truncate">{marked(a.label, q)}{(a.unavailable || a.hint) && <span className="ml-2 text-[12px] text-faint">{a.unavailable || a.hint}</span>}</span>
                    {a.code && q.toLowerCase().split(/\s+/).some((w) => w.length > 1 && a.code!.startsWith(w)) && <span className="flex-none font-mono text-[11.5px] text-faint">{marked(a.code, q)}</span>}
                    {a.keys && <kbd className="rounded-[5px] border border-line px-[5px] py-px font-mono text-[11px] text-faint">{keysOf(a.keys)}</kbd>}
                  </button>
                </div>
              ))}
            </>
          )}
        </div>
        <KeyHints items={[["↑↓", "move"], ["↵", mode === "msgs" ? "open" : "run"], ["Esc", "close"]]} />
      </div>
    </div>
  );
}

/** The window's keys by what they are for (one list of twenty-one until 0.17, with no key to another conversation, Review or
 * the terminal in it). Several keys of one row are apart by a space: each is a key of its own on the sheet. */
const SHORTCUTS: [string, [string, string][]][] = [
  ["Conversations", [["⌘N", "New chat"], ["⌘O", "Open a folder"], ["⌘K", "Search and commands"], ["⌃Tab ⌃⇧Tab", "Next, previous"], ["⌘1 … ⌘9", "The first nine in the sidebar"], ["⌘W", "Close what is on top"]]],
  ["Writing", [["↵", "Send"], ["⇧↵", "New line"], ["⌘↵", "Send now, while a reply runs"], ["↑ ↓", "Your earlier messages"], ["⌘⇧M", "Next permission mode"], ["Esc", "Close a menu, or stop the reply"]]],
  ["When it asks", [["y a n", "Allow, always allow, decline"], ["⇧Tab", "To the question's buttons"]]],
  ["Review", [["⌃⇧G", "Open or close Review"], ["j k", "Next, previous change"], ["] [", "Next, previous file"], ["v", "File viewed"], ["c", "Commit, or open a pull request"]]],
  ["Window", [["⌘B", "Sidebar or all conversations"], ["⌘\\", "Work panel"], ["⌘J", "Terminal"], ["⌘⇧B", "Browser"], ["F6", "Out of the terminal"], ["⌘F", "Find in what is on screen"], ["⌘⇧U", "Usage"], ["⌘,", "Settings"], ["⌘⇧L", "Light or dark"], ["⌘+ ⌘-", "Text size"], ["⌘/", "This sheet"]]],
];
const DEMO = ["⌘K", "⌘/", "⇧↵", "⌘\\", "⌘⇧L"];

/** Cmd-/: the keyboard shortcuts. */
export function Shortcuts({ onClose, readOnly = false }: { onClose: () => void; readOnly?: boolean }) {
  const dialog = useDialog();
  useEffect(() => {
    const esc = (e: KeyboardEvent) => { if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); onClose(); } };
    window.addEventListener("keydown", esc, true);
    return () => window.removeEventListener("keydown", esc, true);
  }, [onClose]);
  return (
    <div onMouseDown={onClose} className="tz-fade fixed inset-0 z-30 grid place-items-center bg-scrim">
      <div ref={dialog} role="dialog" aria-modal="true" aria-label="Keyboard shortcuts" tabIndex={-1} onMouseDown={(e) => e.stopPropagation()} className={`${dialogShell(readOnly ? 420 : menuKeys ? 600 : 780)} overflow-y-auto! px-6 py-5`}>
        <h2 className="mb-3 text-[15px] font-semibold text-ink">Keyboard shortcuts</h2>
        {readOnly && <p className="mb-2 text-[12px] text-muted">Read-only demo: shortcuts for this preview</p>}
        <div className={readOnly ? "" : "columns-2 gap-9 max-[640px]:columns-1"}>
          {(readOnly ? [["Window", SHORTCUTS.flatMap(([, rows]) => rows).filter(([k]) => DEMO.includes(k))] as const] : SHORTCUTS).map(([group, rows]) => (
            <section key={group} className="mb-4 break-inside-avoid">
              <h3 className="mb-0.5 text-[11.5px] font-semibold text-faint">{group}</h3>
              {rows.map(([keys, what]) => (
                <div key={keys} className="flex items-center gap-1 border-b border-line-soft py-[5px] text-[13px] text-ink-2 last:border-0">
                  <span className="min-w-0 flex-1">{what}</span>
                  {keys.split(" ").map((k) => (k === "…" ? <span key={k} className="text-faint">to</span> : <kbd key={k} className="min-w-[22px] flex-none rounded-[5px] border border-line px-[6px] py-px text-center font-mono text-[11.5px] text-muted">{keysOf(k)}</kbd>))}
                </div>
              ))}
            </section>
          ))}
        </div>
      </div>
    </div>
  );
}
