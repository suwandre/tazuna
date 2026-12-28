import { bare } from "../lib/computers";
import { ArrowUpRight, CircleAlert, FolderOpen, FolderX, History, MessageSquare, Plus, RotateCcw } from "lucide-react";
import { useLayoutEffect, useRef, type ReactNode } from "react";
import { age } from "./Sidebar";
import { Sep } from "./Sep";
import { leaves } from "../lib/glide";
import { keysOf, pctText, tilde, usd } from "../lib/types";
import { Mark } from "./Mark";
import { accentButton, quietButton } from "./Controls";

// A new conversation before its first message (the second design review, prototype mockups/v3.html): the message box in
// the middle under a question, a way back into recent work and into a project, the keys worth knowing. Until desktop
// 0.1.68 it was an empty page with the box at the bottom.

/** The core of a conversation did not start: why, and what to do (desktop 0.1.77; it was a red line under demo numbers). */
export function CoreFailed({ error, folder, onRetry, onChat, onPick }: { error: string; folder: string | null; onRetry: () => void; onChat: () => void; onPick: () => void }) {
  // a project moved or deleted since: nothing is wrong with tazuna, and trying again won't bring it back
  const gone = /no such folder: /.test(error);
  if (gone && folder) return (
    <div className="flex min-h-0 flex-1 flex-col items-center overflow-auto px-7 py-10">
      <div role="alert" className="my-auto w-full max-w-[560px] pb-[6vh]">
        <div className="flex items-start gap-3 rounded-xl border border-line-strong bg-card px-5 py-4">
          <FolderX size={18} strokeWidth={1.5} className="mt-0.5 flex-none text-muted" />
          <div className="min-w-0 flex-1">
            <h2 className="text-[15px] font-semibold text-ink">This folder is not there any more</h2>
            <p className="mt-1 text-[13px] text-ink-2">It was moved, renamed or deleted. Its conversations are kept, and open again once it is back.</p>
            <div className="mt-2.5 break-words rounded-md bg-field px-2.5 py-2 font-mono text-[11.5px] text-muted">{tilde(folder)}</div>
            <div className="mt-3 flex flex-wrap gap-2">
              <button onClick={onPick} className={`flex items-center gap-1.5 ${accentButton}`}><FolderOpen size={13} strokeWidth={1.75} />Open another folder</button>
              <button onClick={onRetry} className={`flex items-center gap-1.5 ${quietButton}`}><RotateCcw size={13} strokeWidth={1.75} />Look again</button>
              <button onClick={onChat} className={`flex items-center gap-1.5 ${quietButton}`}><MessageSquare size={13} strokeWidth={1.5} />A chat instead</button>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
  return (
    <div className="flex min-h-0 flex-1 flex-col items-center overflow-auto px-7 py-10">
      <div role="alert" className="my-auto w-full max-w-[560px] pb-[6vh]">
        <div className="flex items-start gap-3 rounded-xl border border-bad/35 bg-bad/[0.06] px-5 py-4">
          <CircleAlert size={18} strokeWidth={1.5} className="mt-0.5 flex-none text-bad" />
          <div className="min-w-0 flex-1">
            <h2 className="text-[15px] font-semibold text-ink">tazuna could not start {folder ? "in this project" : "a chat"}</h2>
            <p className="mt-1 text-[13px] text-ink-2">The window runs the tazuna command for each conversation, and it did not come up. Check that it runs in a
              terminal (<code className="font-mono text-[12px]">tazuna --version</code>), then try again.</p>
            <pre className="mt-2.5 whitespace-pre-wrap break-words rounded-md bg-field px-2.5 py-2 font-mono text-[11.5px] text-muted">{error}</pre>
            <div className="mt-3 flex gap-2">
              <button onClick={onRetry} className={`flex items-center gap-1.5 ${accentButton}`}><RotateCcw size={13} strokeWidth={1.75} />Try again</button>
              {folder && <button onClick={onChat} className={`flex items-center gap-1.5 ${quietButton}`}><MessageSquare size={13} strokeWidth={1.5} />A chat instead</button>}
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}

/** `full`: its first message said whole (the title is made short from it), for the row's tooltip */
export type StartItem = { id: string; title: string; full?: string; place: string; dir: string | null; at: number;
  /** words of yours wait in its box, not sent (the sidebar's "Unsent") */
  unsent?: boolean };
export type StartProject = { path: string; name: string; count: number };

/** Where a new project conversation often starts: a click puts the words in the box, to send or change (review 16; ZCode
 * shows chips like these). */
const STARTERS: [string, string][] = [
  ["Run the tests", "Run the tests and fix what fails."],
  ["Explain this project", "Explain how this project is organized: the main parts, where to start reading, how to run it."],
  ["Review my changes", "Review my uncommitted changes: anything wrong, missing or risky?"],
];

export function Start({ place, on, away, composer, recent, projects, onResume, onProject, onFolder, today, onUsage, home, onSuggest }: {
  /** a starter chip clicked (a project only): its words into the box */
  onSuggest?: (text: string) => void;
  /** the home folder: the projects' paths from ~ */
  home?: string | null;
  /** today's runs on this machine from the run log (lib/usage.ts `today`): the ledger line; null, none; "soon", not read yet */
  today?: { runs: number; paid: number; cachePct: number | null } | "soon" | null; onUsage?: () => void;
  /** the project's name, or null in a chat */
  place: string | null;
  /** the other computer it runs on (lib/computers.ts) */
  on?: string; away?: boolean;
  composer: ReactNode; recent: StartItem[]; projects: StartProject[];
  onResume: (s: StartItem) => void; onProject: (path: string) => void; onFolder: () => void;
}) {
  const row = "group flex w-full items-center gap-2.5 rounded-lg px-2 py-2.5 text-left hover:bg-hover focus-visible:outline-offset-[-2px]";
  const head = "mx-2 mb-1 flex items-center gap-2 border-b border-line pb-2 text-[13px] font-medium text-ink-2";
  // its box glides to where the next thing has it, or came from there (lib/glide.ts): what is around it comes in and goes
  // out by itself
  const page = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => () => leaves(page.current, "[data-around]", 8), []);
  return (
    // the block in the middle of the page, a little above it (it sat 12% from the top, and a tall window was empty in its
    // lower half, desktop 0.1.75); my-auto, not justify-center, so a short window still scrolls to its top. A short window
    // takes less room around it, and what does not fit scrolls under a fade, as the transcript does: at 960×600 the cards
    // ended cut at the trust bar, as if under it (design review 12). The padding is as tall as the fades.
    <div className="tz-doc-edges relative flex min-h-0 flex-1 flex-col">
    <div ref={page} className="tz-col tz-scroller flex min-h-0 flex-1 flex-col items-center overflow-auto px-7 py-10 [--tz-pad:28px] [@media(max-height:720px)]:pb-9 [@media(max-height:720px)]:pt-7">
      <div className="my-auto flex w-full flex-col items-center pb-[6vh] [@media(max-height:720px)]:pb-0">
      {/* the mark over the question, and under it the day's ledger from your own numbers (design review 11, variant A of
          mockups/v8.html: the page read like every other harness's start). Without a run today, the line that says what
          the box is for, as before: no zeros. */}
      <div data-around className="tz-enter flex w-full flex-col items-center">
      <div className="mb-5 [@media(max-height:720px)]:mb-2"><Mark size={40} /></div>
      <h2 className="mb-2 max-w-[700px] text-balance text-center font-prose text-[clamp(28px,3vw,36px)] font-normal leading-tight tracking-[-0.025em] text-ink [overflow-wrap:anywhere]">
        {place ? <>What are we working on in {place}?</> : "What are we working on?"}</h2>
      {today === "soon" ? <div aria-hidden="true" className="mb-3 py-0.5 text-[13px]">&nbsp;</div> : today ? (
        <button onClick={onUsage} title="Today on this machine, from the run log. Opens the usage page" className="mb-3 flex items-center rounded-md px-2 py-0.5 text-[13px] tabular-nums text-muted hover:bg-hover">
          <span className="mr-2.5 text-faint">Today</span>
          <b className="mr-1 font-medium text-ink">{today.runs}</b>{today.runs === 1 ? "run" : "runs"}
          {today.paid > 0 && <><Sep /><b className="mr-1 font-medium text-ink">{usd(today.paid)}</b>paid</>}
          {today.cachePct != null && <><Sep /><b className="mr-1 font-medium text-ink">{pctText(today.cachePct)}%</b>from the cache</>}
        </button>
      ) : <div className="mb-3 py-0.5 text-center text-[12.5px] text-muted">{away ? "What you opened here before can still be read." : on ? `This runs on ${on}, with its files, keys and models.` : place ? "A change in this project, or a question about it." : "A question for a chat, or a change in one of your projects."}</div>}
      </div>
      <div className="w-full max-w-[756px]">{composer}</div>
      <div data-around className="tz-enter flex w-full flex-col items-center">
      {place && onSuggest && (
        <div className="-mt-2.5 mb-2 flex w-full max-w-[756px] flex-wrap gap-2 px-7" aria-label="Start with">
          {STARTERS.map(([label, text]) => (
            <button key={label} onClick={() => onSuggest(text)} title={text}
              className="rounded-full border border-line bg-card px-3 py-1 text-[12.5px] text-ink-2 hover:border-[color-mix(in_srgb,var(--accent)_40%,var(--line))] hover:bg-hover hover:text-ink">{label}</button>
          ))}
        </div>
      )}
      {(recent.length > 0 || !place) && (
        <div className={`mt-3 grid w-full max-w-[756px] grid-cols-1 gap-6 px-5 ${recent.length > 0 && !place && !away ? "sm:grid-cols-2" : ""}`}>
          {recent.length > 0 && (
            <section className="min-w-0">
              <div className={head}><History size={15} strokeWidth={1.5} />Recent conversations</div>
              {recent.map((s) => (
                // the tooltip says the whole first message, only where the row does not show all of it (a cut title's
                // tooltip was the cut title, "…and add…", design review 12)
                <button key={s.id} onClick={() => onResume(s)} title={s.full || s.title} data-tip-clip={(s.full || s.title).toLowerCase() === s.title.toLowerCase() ? "" : undefined} className={row}>
                  <span className="min-w-0 flex-1"><span data-tip-text className="block truncate text-ink">{s.title}</span>{/* (on a project's page all of them are that project's) */}
                    {s.place !== place && <span className="block truncate text-[11.5px] text-faint">{s.place}</span>}</span>
                  <span className="relative flex-none text-[11.5px] tabular-nums text-faint"><span className="group-hover:invisible group-focus-visible:invisible">{s.unsent ? <span className="text-live-ink" title="A message of yours here was not sent: it waits in the box">Unsent</span> : age(s.at)}</span>
                    <ArrowUpRight aria-hidden="true" size={15} className="absolute right-0 top-0 hidden text-accent-ink group-hover:block group-focus-visible:block" /></span>
                </button>
              ))}
            </section>
          )}
          {!place && !away && <section className="min-w-0">
            <div className={head}><FolderOpen size={15} strokeWidth={1.5} />Start in a project</div>
            {projects.map((p) => (
              <button key={p.path} onClick={() => onProject(p.path)} title={bare(p.path)} className={row}>
                <FolderOpen size={14} strokeWidth={1.5} className="flex-none text-muted" />
                <span className="min-w-0 flex-1"><span className="block truncate text-ink">{p.name}</span>
                  <span className="block truncate text-[11.5px] text-faint"><span className="flex min-w-0"><span className="truncate">{tilde(bare(p.path), home)}</span>{p.count ? <span className="flex flex-none items-center"><Sep />{p.count} conversation{p.count === 1 ? "" : "s"}</span> : null}</span></span></span>
              </button>
            ))}
            {!on && <button onClick={onFolder} className={`${row} ${projects.length ? "" : "mx-2 w-[calc(100%-1rem)]! border border-dashed border-line-strong bg-card py-4!"}`}>
              <Plus size={14} strokeWidth={1.5} className="flex-none text-muted" />
              <span className="min-w-0 flex-1 text-ink">Open a folder…</span>
            </button>}
          </section>}
        </div>
      )}
      {/* a short window leaves the keys out (the palette and the shortcut sheet have them): at 960×600 they were what did
          not fit */}
      <div className="mt-5 flex gap-4 text-[11.5px] text-faint [@media(max-height:720px)]:hidden">
        {/* Search's key is on the sidebar's search field already */}
        {([["Mode", "⌘⇧M"], ["Shortcuts", "⌘/"]] as const).map(([what, keys]) => (
          <span key={what}>{what} <kbd className="ml-1 rounded-[5px] border border-line px-[5px] font-mono text-[11px]">{keysOf(keys)}</kbd></span>
        ))}
      </div>
      </div>
      </div>
    </div>
    </div>
  );
}
