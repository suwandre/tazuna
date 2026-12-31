import { useEffect, useMemo, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { Check, Search } from "lucide-react";
import { core } from "../lib/tazuna";
import type { Branch, BranchList } from "../lib/commit";
import { toast } from "../lib/toast";
import { age } from "./Sidebar";
import { MenuRule, Segmented, accentButton, menuRow, plainButton, quietButton } from "./Controls";

/** A branch to start from; `far`: only that remote has it. */
export type Start = { name: string; far?: string | null };
/** What the list needs from where it opens: the start page's sentence, or the header's folder menu. */
export type BranchPlace = { folder: string; /** the folder's name */ name: string; /** its core runs: it can be asked */ ready: boolean;
  /** the branch a new one starts from, where a folder of its own was picked */ from: Start | null;
  /** conversations at work in this folder */ working: number;
  /** a new branch from this one, in a folder of its own (null: this folder after all) */ onFrom: (branch: Start | null) => void;
  /** this folder is on another branch now */ onSwitched: () => void;
  /** the folder that has the branch */ onOpen: (path: string) => void;
  /** what is not committed here */ onReview: () => void };

/** The names the search finds, those that start with it (or a part of them after a slash) first. */
export function found(list: Branch[], q: string): Branch[] {
  const want = q.trim().toLowerCase();
  if (!want) return list;
  const rank = (n: string) => (n === want ? 0 : n.startsWith(want) ? 1 : n.includes(`/${want}`) ? 2 : n.includes(want) ? 3 : 4);
  return list.map((b) => [b, rank(b.name.toLowerCase())] as const).filter(([, r]) => r < 4).sort((a, b) => a[1] - b[1]).map(([b]) => b);
}

/** Rows drawn at once: past them the search is the way to one. */
const ROWS = 400;
const files = (n: number) => `${n} file${n === 1 ? "" : "s"}`;
const last = (path: string) => path.split(/[\\/]/).filter(Boolean).pop() ?? path;

/** Every branch of the folder's repository: the one it is on, the default one, then by their last commit, and after them those
 * only the remote has. One pick switches the folder, or starts a new branch from it in a folder of its own: the switch at the
 * foot says which. A branch another folder has open is gone to there: git has each in one folder. The core reads and switches
 * (src/changes/branch.rs), never by force. */
export function Branches({ place: p, inChat, onClose }: { place: BranchPlace; inChat?: boolean; onClose: () => void }) {
  const [all, setAll] = useState<BranchList | null>(null), [failed, setFailed] = useState<string | null>(null);
  const [q, setQ] = useState(""), [own, setOwn] = useState(p.from != null), [going, setGoing] = useState<string | null>(null);
  const [stop, setStop] = useState<{ to: Branch; files?: string[]; n?: number; said?: string } | null>(null);
  const box = useRef<HTMLDivElement>(null), field = useRef<HTMLInputElement>(null);
  // (not before the folder's core runs: opened in that moment, it says that it reads)
  useEffect(() => { if (!p.ready) return; let on = true; core.gitHere()({ do: "branches" }).then((r) => { if (on) { if (r.ok) setAll(r as unknown as BranchList); else setFailed(r.error ?? "git said nothing."); } }); return () => { on = false; }; }, [p.folder, p.ready]);
  // (the box keeps the keyboard when its rows come and when a question goes)
  useEffect(() => { if (!stop) field.current?.focus({ preventScroll: true }); }, [stop]);
  const { top, rest, far } = useMemo(() => {
    const list = all?.list ?? [], first = [all?.on, all?.main].filter((n, i, a): n is string => !!n && a.indexOf(n) === i);
    return { top: first.map((n) => list.find((b) => b.name === n)).filter((b): b is Branch => !!b), rest: list.filter((b) => !b.far && !first.includes(b.name)), far: list.filter((b) => b.far && !first.includes(b.name)) };
  }, [all]);
  const hits = q.trim() ? found([...top, ...rest, ...far], q) : null;

  const go = (b: Branch) => {
    setGoing(b.name);
    core.gitHere()({ do: "switch", to: b.name, far: b.far }).then((r) => {
      if (r.ok) {
        // (a hook of the project's that runs after a switch can fail, and the folder is on the branch all the same)
        if (r.output != null) toast(`${p.name} is on ${b.name}, but a git hook failed after the switch`, { kind: "error", detail: r.output });
        p.onFrom(null); p.onSwitched(); onClose(); return;
      }
      setGoing(null);
      setStop({ to: b, files: r.files, n: r.n, said: r.files ? undefined : r.error ?? "git did not switch." });
    });
  };
  const pick = (b: Branch) => {
    if (own) { p.onFrom({ name: b.name, far: b.far }); onClose(); return; }
    if (b.name === all?.on) { p.onFrom(null); onClose(); return; }
    if (b.folder) { onClose(); p.onOpen(b.folder); return; }
    if (p.working) { setStop({ to: b }); return; }
    go(b);
  };

  // the arrows go through the rows from the search field and back to it; Enter there takes the first
  const keys = (e: KeyboardEvent) => {
    if (e.key === "Escape" || e.key === "Tab") return;
    e.stopPropagation();
    const rows = [...(box.current?.querySelectorAll<HTMLButtonElement>("[data-branch]") ?? [])], at = rows.indexOf(document.activeElement as HTMLButtonElement), typing = e.target === field.current;
    if (e.key === "Enter" && typing) { e.preventDefault(); if (q.trim()) rows[0]?.click(); return; }
    if ((e.target as HTMLElement).getAttribute("role") === "radio" || !rows.length) return;
    const to = e.key === "ArrowDown" ? at + 1 : e.key === "ArrowUp" ? at - 1 : typing ? null : e.key === "Home" ? 0 : e.key === "End" ? rows.length - 1 : null;
    if (to != null) { e.preventDefault(); if (to < 0) field.current?.focus(); else rows[Math.min(to, rows.length - 1)].focus(); }
    // a letter on a row goes on with the search
    else if (!typing && e.key.length === 1 && e.key !== " " && !e.metaKey && !e.ctrlKey && !e.altKey) field.current?.focus();
  };

  const row = (b: Branch) => {
    const here = b.name === all?.on, on = own ? b.name === p.from?.name && (b.far ?? null) === (p.from.far ?? null) : here && p.from == null, there = !own && b.folder && !here ? last(b.folder) : null;
    const side: ReactNode = here ? (all!.changed ? `this folder, ${files(all!.changed)} not committed` : "this folder") : there ? <>open in {there}</> : b.far ? [`on ${b.far}`, age(b.at)].filter(Boolean).join(", ") : age(b.at);
    return <button key={`${b.far ?? ""}:${b.name}`} data-branch role="menuitemradio" aria-checked={on} disabled={!!going} onClick={() => pick(b)}
      title={there ? `${b.name}: goes to ${b.folder}. Git has a branch open in one folder at a time.` : own ? `A new branch from ${b.name}` : b.name} className={`${menuRow} items-center py-[5px]`}>
      <span className="w-3.5 flex-none text-accent">{on && <Check size={14} strokeWidth={1.75} />}</span>
      <span className="min-w-[96px] flex-1 truncate font-mono text-[12px] text-ink">{b.name}</span>
      <span className="min-w-0 max-w-[62%] flex-none truncate text-[11.5px] text-faint">{going === b.name ? <span className="tz-live">Switching…</span> : side}</span>
    </button>;
  };
  const some = (list: Branch[]) => <>{list.slice(0, ROWS).map(row)}{list.length > ROWS && <p className="px-3 py-1 text-[11.5px] text-faint">{list.length - ROWS} more: search for one by its name.</p>}</>;
  const head = (words: string) => <div className="px-3 pb-0.5 pt-2 text-[11.5px] font-medium text-faint">{words}</div>;

  if (stop) {
    const n = stop.n ?? stop.files?.length ?? 0, clash = n > 0;
    return <div role="alertdialog" aria-label={`Not on ${stop.to.name}`} onKeyDown={(e) => { if (e.key !== "Escape") e.stopPropagation(); }} className="px-3 pb-2 pt-1.5 text-[12.5px]">
      <div className="font-medium text-ink">{clash || stop.said ? <>Still on <span className="font-mono text-[12px]">{all?.on}</span></> : p.working === 1 ? `Another conversation is working in ${p.name}` : `${p.working} other conversations are working in ${p.name}`}</div>
      <p className="mt-1 text-muted">{clash ? <>{files(n)} here {n === 1 ? "is" : "are"} not committed and different on <span className="font-mono text-[12px] text-ink-2">{stop.to.name}</span>, so git did not switch. Nothing changed.</>
        : stop.said ?? "A switch changes the files under it while it works."}</p>
      {clash && !!stop.files?.length && <div className="mt-1.5 rounded-md bg-field px-2 py-1 font-mono text-[11.5px] leading-[18px] text-ink-2">
        {stop.files.slice(0, 4).map((f) => <div key={f} title={f} className="truncate">{f}</div>)}{n > 4 && <div className="font-sans text-faint">and {n - 4} more</div>}</div>}
      <div className="mt-2.5 flex flex-wrap items-center gap-1.5">
        <button autoFocus onClick={() => { p.onFrom({ name: stop.to.name, far: stop.to.far }); onClose(); }} className={`${accentButton} max-w-full truncate`}>Start from {stop.to.name} in its own folder</button>
        {clash ? <button onClick={() => { onClose(); p.onReview(); }} className={quietButton}>Review the changes</button> : !stop.said && <button onClick={() => { const to = stop.to; setStop(null); go(to); }} className={quietButton}>Switch anyway</button>}
        <button onClick={() => setStop(null)} className={`${plainButton} text-muted`}>Back</button>
      </div>
    </div>;
  }
  return <div ref={box} onKeyDown={keys} className="flex min-h-0 flex-1 flex-col">
    <label className="flex flex-none items-center gap-2 px-3 pb-1.5 pt-0.5 text-muted">
      <Search size={13} strokeWidth={1.5} className="flex-none" aria-hidden="true" />
      <input ref={field} autoFocus value={q} onChange={(e) => { setQ(e.target.value); box.current?.querySelector("[data-list]")?.scrollTo(0, 0); }} aria-label="Find a branch" placeholder="Find a branch" spellCheck={false} autoCapitalize="none" autoComplete="off"
        className="min-w-0 flex-1 bg-transparent text-[13px] text-ink outline-none placeholder:text-faint" />
      {all && <span className="flex-none text-[11.5px] tabular-nums text-faint">{hits ? `${hits.length} of ${all.list.length}` : all.list.length}</span>}
    </label>
    <div className="flex-none border-t border-line-soft" />
    {/* one height, whatever the search leaves: the field and the foot never move */}
    <div data-list className="h-[286px] min-h-[84px] flex-initial overflow-y-auto overscroll-contain py-[5px]">
      {failed ? <p className="px-3 py-1 text-bad">The branches could not be read: {failed}</p>
        : !all ? <p className="px-3 py-1 text-faint"><span className="tz-live">Reading the branches…</span></p>
        : hits ? hits.length ? some(hits) : <p className="px-3 py-1 text-muted">No branch has “{q.trim()}” in its name.</p>
        : <>{top.map(row)}{rest.length > 0 && <MenuRule />}{some(rest)}{far.length > 0 && <>{head(new Set(far.map((b) => b.far)).size === 1 ? `Only on ${far[0].far}` : "Only on a remote")}{some(far)}</>}{!!all.more && <p className="px-3 py-1 text-[11.5px] text-faint">{all.more} older ones are not in this list.</p>}</>}
    </div>
    <div className="flex-none border-t border-line-soft px-3 pb-1 pt-2">
      <div className="flex items-center justify-between gap-3 text-[12.5px] text-muted">Work in
        <Segmented label="Where the branch is worked on" value={own ? "own" : "here"} options={[["here", "This folder"], ["own", "A folder of its own"]] as const} onChange={(v) => setOwn(v === "own")} /></div>
      <p className="mt-1.5 min-h-[34px] text-[11.5px] leading-[17px] text-faint">{own
        ? `${inChat ? "A new conversation on a new branch" : "A new branch"} from the one you pick, in a new folder. Nothing in ${p.name} changes.`
        : `Switches ${p.name} to the branch you pick. What you have not committed is kept.`}</p>
    </div>
  </div>;
}
