import { ArrowUpRight, Check, CircleAlert, PenLine, X } from "lucide-react";
import { useEffect, useLayoutEffect, useRef, useState, type FormEvent, type ReactNode } from "react";
import { core, type Review } from "../lib/tazuna";
import { askFor, branchFor, comparePage, deskOf, doneSaid, finish, goesTo, keepThen, lastThen, onGitHub, onScreen, parts, placeOf, requestFrom, requestWith, setDesk, STEPS, thens, useDesk, whatSaid, type Bad, type Desk, type GitState, type Step, type Then } from "../lib/commit";
import type { Pr } from "../lib/pr";
import { EASE, grow } from "../lib/glide";
import { still } from "../lib/live";
import { dismissKey } from "../lib/toast";
import { generated, keysOf, modelLabel } from "../lib/types";
import { accentButton, cutWord, menuRow, plainButton, quietButton, word, wordAt } from "./Controls";
import { CopyWords, useCopy } from "./Copied";
import { Menu } from "./ModelPicker";
import { Elapsed } from "./Step";

const commits = (n: number) => (n === 1 ? "One commit" : `${n} commits`);

/** The review's last steps, in the message box's place under the diff (review 55: you could stage there, and not finish): what
 * changed in your words, and one sentence that says what the button does ("Commit all 3 files to fix/x, and open a pull
 * request."), each choice in it a word with its menu, as on the start page. Over the branch's review the same box opens the
 * pull request. Nothing leaves this computer but by a button that says so. */
function CommitBox({ id, kind, folder, branch, review, busy, pr, onSay, onReload, onShow, onKind, onDone, openPr, onClose }: {
  /** the conversation: what goes on is kept by it (lib/commit.ts) */ id: string;
  /** of uncommitted changes a commit, of the branch a pull request */ kind: "commit" | "branch";
  folder: string; /** the one it is on, as the header has it: another reads the words again */ branch?: string | null; review: Review | null; /** tazuna is at work: more may change */ busy: boolean; pr: Pr | null;
  onSay: (text: string) => void; onReload: () => void; onShow: (path: string, line: number) => void; onKind: (kind: "commit" | "branch") => void;
  /** a step is done: the branch, or what is on GitHub, is another */ onDone: (step: Step) => void; openPr: () => void; onClose: () => void;
}) {
  const d = useDesk(id), set = (now: Partial<Desk>) => setDesk(id, now), box = useRef<HTMLDivElement>(null), field = useRef<HTMLTextAreaElement>(null);
  const branching = kind === "branch", at = branching ? "request" as const : "text" as const, text = d[at];
  const run = d.run && d.run.step !== "write" ? d.run : null, writing = d.run?.step === "write";

  // where it goes and what can follow: read again as the changes do, and after each step
  const [repo, setRepo] = useState<GitState | null>(null), reads = useRef(0);
  // (and as the window comes back: a branch may have been changed or pushed in a terminal)
  const [back, setBack] = useState(0);
  useEffect(() => { const again = () => setBack((n) => n + 1); window.addEventListener("focus", again); return () => window.removeEventListener("focus", again); }, []);
  useEffect(() => {
    if (d.run) return;
    const n = ++reads.current;
    core.gitHere()({ do: "state" }).then((r) => {
      if (n !== reads.current || !r.ok) return;
      const s = r as unknown as GitState, given = branching ? requestFrom(s.commits, s.branch ?? "") : s.message ?? "", now = deskOf(id);
      setRepo(s);
      // git's own words for a merge, the branch's commits for its pull request: until yours stand there
      if (given && given !== now.given[at] && (!now[at].trim() || now[at] === now.given[at])) set({ [at]: given, given: { ...now.given, [at]: given } });
    }).catch(() => {});
  }, [review?.marks?.all, review?.marks?.staged, kind, d.done, !d.run, branch, back]);

  // the keyboard is in it as it opens, and as its own buttons bring its other form; the review's switch keeps it
  const mine = useRef(true);
  const go = () => { const f = field.current; if (f) { f.focus({ preventScroll: true }); f.setSelectionRange(f.value.length, f.value.length); } else box.current?.focus({ preventScroll: true }); };
  useEffect(() => { if (mine.current) { mine.current = false; go(); } }, [kind]);
  const other = (to: "commit" | "branch") => { mine.current = true; onKind(to); };
  // one that was left while a step went on has its end told by a snackbar (App). What was done is no news the next time
  const over = useRef(false);
  useEffect(() => {
    const off = onScreen(id);
    dismissKey(`git ${id}`); // (it says so itself now)
    return () => { off(); const now = deskOf(id); if (now.done && !now.run && (!now.bad || over.current)) setDesk(id, { done: null, bad: null, open: false }); };
  }, [id]);

  const files = review?.files ?? [], all = files.length + (review?.more ?? 0), staged = review?.staged ?? 0, partly = files.filter((f) => f.staged === 1).length;
  const conflicts = files.filter((f) => f.conflict).length, made = files.filter((f) => generated(f.path)).length;
  const [picked, setWhat] = useState<"all" | "staged">("staged"), what = staged && picked === "staged" ? "staged" : "all";
  // what follows it: as chosen here, else as after the last commit in this folder, where that can be
  const [own, setOwn] = useState<boolean | null>(null), [named, setNamed] = useState<string | null>(null), [chosen, setThen] = useState<Then | null>(null);
  const isOpen = pr?.number && pr.state === "OPEN" ? pr.number : undefined, open = own || !repo?.branch || repo.apart || (pr?.headRefName && pr.headRefName !== repo.branch && !repo.fork) ? undefined : isOpen;
  const can = repo ? thens(repo, open) : [], wish = chosen ?? lastThen(folder), then: Then = can.some((c) => c.id === wish) ? wish! : open && (wish === "pr" || wish === "draft") ? "push" : "keep";
  const asks = then === "pr" || then === "draft";
  // a branch of its own: picked, or needed (none here, or a pull request from the branch it would go into)
  const fresh = !!repo && (own ?? (!repo.branch || (asks && repo.branch === repo.default))), said = repo && text.trim() ? branchFor(text, repo.branches) : "", name = named?.trim() || said;
  const [draft, setDraft] = useState(false);

  /** Where there is nothing to write, or no more: how it is, and the ways on. */
  const plain: { said: string; ask?: "rebase" | "conflict"; commit?: boolean; push?: boolean; request?: boolean; see?: boolean } | null = !repo ? null
    : repo.under === "rebase" ? { said: "A rebase is under way here. It has to be finished before anything else.", ask: "rebase" }
    : !branching ? conflicts ? { said: `${conflicts === 1 ? "One file is" : `${conflicts} files are`} in conflict. That has to be settled before a commit.`, ask: "conflict" }
      : review && !all && !staged && !repo.under ? { said: `There is nothing to commit.${repo.fork ? "" : repo.remote && repo.ahead ? ` ${commits(repo.ahead)} ${repo.ahead === 1 ? "is" : "are"} not pushed yet.` : open ? ` Pull request #${open} has all of it.` : ""}`, push: !!repo.fork || (!!repo.remote && !!repo.branch && repo.ahead > 0), see: !!open,
        request: onGitHub(repo) && !open && !repo.fork && !!repo.branch && repo.branch !== repo.default && repo.commits.length > 0 } : null
    // (what a fork has is not known here: its pull request's page says it)
    : repo.fork ? { said: `${open ? `Pull request #${open}` : "This branch"} comes from ${repo.fork}. A push sends your commits there.`, push: true, see: !!open }
    : !repo.branch ? { said: "This folder is on no branch. A commit can start one.", commit: repo.dirty > 0 }
    : !repo.remote ? { said: "This repository has no remote yet, so there is nowhere to push it to." }
    : repo.branch === repo.default ? { said: `This is ${repo.branch}, the branch the others go into.${repo.ahead ? ` ${commits(repo.ahead)} ${repo.ahead === 1 ? "is" : "are"} not pushed yet.` : ""}`, push: repo.ahead > 0, commit: repo.dirty > 0 }
    : open ? { said: `Pull request #${open} is open${repo.ahead ? `. ${commits(repo.ahead)} here ${repo.ahead === 1 ? "is" : "are"} not in it yet.` : " and has all of this branch."}`, push: repo.ahead > 0, see: true }
    : !repo.commits.length ? { said: "This branch has no commits of its own yet.", commit: repo.dirty > 0 }
    : !onGitHub(repo) ? { said: repo.ahead || !repo.pushed ? `${commits(repo.commits.length)} for ${repo.default}, not on ${placeOf(repo)} yet.` : `${placeOf(repo)} has all of this branch.`, push: repo.ahead > 0 || !repo.pushed } : null;
  // (looked at first where there may be nothing to write: the field did not stand there for a moment)
  const looking = !repo && (branching || conflicts > 0 || (!!review && !all && !staged)), form = !run && !d.done && !looking && !plain;

  // another form in it: the box goes to its height, and the keyboard stays with it
  const shape = run ? "run" : d.bad ? `bad ${d.bad.step} ${d.bad.why}` : d.done ? "done" : looking ? "looking" : plain ? plain.said : "form", height = useRef(0), first = useRef(true);
  useEffect(() => { const ro = new ResizeObserver(() => { height.current = box.current?.offsetHeight ?? 0; }); ro.observe(box.current!); return () => ro.disconnect(); }, []);
  useLayoutEffect(() => {
    if (first.current) { first.current = false; return; }
    grow(box.current, height.current);
    if (!document.activeElement || [document.body, box.current].includes(document.activeElement as HTMLElement)) go();
  }, [shape, kind]);
  // what was wrong with the changes is no word on what they are now (that something changed is the trouble itself: it stays. And
  // a hook that changed files as it refused them is read with those changes right after)
  const marks = `${review?.marks?.all} ${review?.marks?.staged}`, marked = useRef(marks);
  useEffect(() => {
    if (marked.current === marks || !review) return;
    marked.current = marks;
    if (d.bad && ["commit", "undo"].includes(d.bad.step) && d.bad.why !== "moved" && Date.now() - d.bad.at > 5000) set({ bad: null });
  }, [marks]);

  const after = (step: Step | "end") => { if (step === "end") { onReload(); return; } if (step === "commit") { setOwn(null); setNamed(null); } onDone(step); };
  const words = parts(text), title = branching ? text.split("\n")[0].trim() : words.title, ready = !!repo && !writing && !!title && (branching || (!!review?.marks && (!fresh || !!name) && (all > 0 || staged > 0 || !!repo.under)));
  const commit = (sure = false) => {
    if (!ready || d.run) return;
    keepThen(folder, then);
    void finish(id, { commit: { do: "commit", what, mark: review!.marks![what], message: text.trim(), on: repo!.branch, to: fresh ? name : undefined, sure }, then, to: goesTo(repo!),
      request: asks ? { ...requestWith(text, repo.commits), base: repo.default ?? undefined } : undefined }, after);
  };
  const here = () => ({ branch: repo?.branch, to: repo && goesTo(repo) });
  const push = () => { if (!d.run) void finish(id, { then: "push", ...here() }, after); };
  const request = () => { if (ready && !d.run) void finish(id, { then: draft ? "draft" : "pr", ...here(), request: { title, body: text.split("\n").slice(1).join("\n").trim(), base: repo.default ?? undefined } }, after); };
  const act = branching ? request : () => commit();
  /** A second try: of what was not done yet. */
  const again = () => {
    if (d.bad?.step === "commit") return commit(!!d.todo?.commit?.sure && d.todo.commit.mark === review?.marks?.[what]);
    if (branching && !d.done) return d.todo?.then === "push" ? push() : request();
    // (where the words were out of date, they are read again by now)
    if (d.todo) void finish(id, { ...d.todo, ...(d.bad?.why === "moved" && here()), commit: undefined, then: d.todo.then === "keep" ? "push" : d.todo.then }, after);
  };
  const undo = async () => {
    const done = d.done!, r = await core.gitHere()({ do: "undo" });
    set(r.ok ? { done: null, bad: null, text: done.message ?? "" } : { done: { ...done, undo: false }, bad: { step: "undo", at: Date.now(), why: r.why ?? "", error: r.error ?? "It could not be undone." } });
    if (r.ok) onDone("commit");
    onReload();
  };
  // a model writes it: into an empty box, or in place of its own words
  const writes = useRef(0);
  const write = async () => {
    const n = ++writes.current;
    set({ run: { step: "write", at: Date.now(), line: "" }, bad: null });
    const r = await core.gitHere()({ do: "write", what: branching ? "branch" : what });
    if (n !== writes.current) return;
    set(r.ok ? { run: null, [at]: r.text!, made: r.text! } : { run: null, bad: { step: "write", at: Date.now(), why: "", error: `It was not written: ${r.error ?? "no answer came."}` } });
    requestAnimationFrame(go);
  };
  const stop = () => { if (writing) { writes.current++; set({ run: null }); go(); } else if (d.run) { set({ run: { ...d.run, stopping: true } }); core.gitStop().catch(() => {}); } };
  /** Handed to tazuna: the trouble is its matter now. */
  const say = (t: string) => { set({ bad: null }); onSay(t); };

  const wait = (w: string) => <span aria-hidden="true" className="tz-soon">{w}</span>, sentence = "min-w-0 flex-[1_1_320px] font-prose text-[15.5px] leading-[1.9] text-muted", x = "grid size-6 flex-none place-items-center rounded text-muted hover:bg-hover hover:text-ink";
  const trouble = d.bad && <Trouble key={`${d.bad.step} ${d.bad.why} ${d.bad.error}`} bad={d.bad} repo={repo} request={d.todo?.request} onSay={say} onShow={onShow} onAgain={again} onSure={() => commit(true)} />;
  const shut = () => { over.current = true; onClose(); };
  return (
    <div className="border-t border-line-soft bg-main px-7 pb-[22px] pt-3.5">
      <div ref={box} data-commit="" tabIndex={-1} role="group" aria-label={branching ? "Pull request" : "Commit"} onKeyDown={(e) => {
        if (e.key === "Escape" && !e.defaultPrevented) { e.preventDefault(); e.stopPropagation(); shut(); }
        // from its words too: after a pick in a menu the keyboard is on that word
        else if (form && e.key === "Enter" && (e.metaKey || e.ctrlKey) && !e.nativeEvent.isComposing && !(e.target as HTMLElement).closest("[role=menu]")) { e.preventDefault(); act(); }
      }}
        className="relative mx-auto max-w-[700px] rounded-xl border border-line-strong bg-card py-2 pl-4 pr-3 shadow-composer outline-none has-[textarea:focus]:border-typing">
        <div>
          {run ? (
            <div role="status" className="flex min-h-[34px] items-center gap-3">
              <span className="flex min-w-0 flex-1 items-baseline gap-2">
                {/* (a hook may take a moment to put its files back) */}
                <span className="tz-live flex-none font-prose text-[15.5px]">{run.stopping ? "Stopping" : STEPS[run.step as Step]}</span>
                <span className="flex-none text-[12px] tabular-nums text-faint"><Elapsed key={run.at} secs={(Date.now() - run.at) / 1000} /></span>
                <span className="min-w-0 truncate font-mono text-[11.5px] text-faint">{run.line}</span></span>
              {!run.stopping && <button tabIndex={0} onClick={stop} className={plainButton}>Stop</button>}
            </div>
          ) : d.done ? <>
            <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
              <span role="status" className="flex min-h-[34px] min-w-0 max-w-full flex-[1_1_auto] items-center gap-2 font-prose text-[15.5px] text-ink">
                <Check size={15} strokeWidth={2} className="flex-none text-ok" aria-hidden="true" /><span className="min-w-0 truncate" title={doneSaid(d.done)}>{doneSaid(d.done)}</span>
                {d.done.id && !d.done.pr && <span className="flex-none font-mono text-[11.5px] text-faint">{d.done.id}</span>}</span>
              <span className="ml-auto flex flex-none items-center gap-1.5">
                {d.done.undo && <button tabIndex={0} onClick={undo} title="Take the commit back: the files stay as they are, and what was staged is staged again" className={`${plainButton} text-muted hover:text-ink`}>Undo</button>}
                {d.done.pr ? <>
                  <button tabIndex={0} onClick={openPr} className={plainButton}>Checks and reviews</button>
                  <button tabIndex={0} onClick={() => { core.openLink(d.done!.pr!.url).catch(() => {}); }} className={`flex items-center gap-1 ${quietButton}`}>Open on GitHub<ArrowUpRight size={13} strokeWidth={1.5} /></button>
                </> : !d.bad && repo && <>
                  {!d.done.pushed && goesTo(repo) && <button tabIndex={0} onClick={push} title={open ? `To ${repo.fork ?? placeOf(repo)}: pull request #${open} gets it` : `To ${repo.fork ?? placeOf(repo)}, for others to see`} className={quietButton}>{open ? `Push to #${open}` : "Push"}</button>}
                  {d.done.pushed && open && <button tabIndex={0} onClick={openPr} className={quietButton}>Pull request #{open}</button>}
                  {d.done.pushed && d.done.url && !onGitHub(repo) && <button tabIndex={0} onClick={() => { core.openLink(d.done!.url!).catch(() => {}); }} title={d.done.url} className={`flex items-center gap-1 ${quietButton}`}>Open its page<ArrowUpRight size={13} strokeWidth={1.5} /></button>}
                  {onGitHub(repo) && !open && !repo.fork && repo.branch && repo.branch !== repo.default && <button tabIndex={0} onClick={() => { set({ done: null }); other("branch"); }} className={d.done.pushed ? quietButton : plainButton}>Pull request…</button>}
                </>}
                <button tabIndex={0} onClick={shut} aria-label="Done" title="Done (Esc)" className={x}><X size={14} strokeWidth={1.5} /></button>
              </span>
            </div>
            {trouble}
          </> : looking ? <p role="status" className="flex min-h-[34px] items-center font-prose text-[15.5px]"><span className="tz-live">Looking at the {branching ? "branch" : "folder"}</span></p>
          : plain ? <>
            <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
              <p className="flex min-h-[34px] min-w-0 flex-[1_1_260px] items-center font-prose text-[15.5px] leading-[1.45] text-ink-2 [text-wrap:pretty]">{plain.said}</p>
              <span className="ml-auto flex flex-none items-center gap-1.5">
                {plain.see && <button tabIndex={0} onClick={openPr} className={plain.push ? plainButton : quietButton}>Checks and reviews</button>}
                {plain.ask && <button tabIndex={0} onClick={() => say(askFor({ step: "commit", at: 0, why: plain.ask!, error: "" }, repo)!.text)} className={quietButton}>{askFor({ step: "commit", at: 0, why: plain.ask, error: "" }, repo)!.label}</button>}
                {plain.request && <button tabIndex={0} onClick={() => other("branch")} className={plain.push ? plainButton : quietButton}>Pull request…</button>}
                {plain.commit && <button tabIndex={0} onClick={() => other("commit")} className={plain.push ? plainButton : quietButton}>Commit…</button>}
                {plain.push && <button tabIndex={0} onClick={push} title={`To ${repo!.fork ?? placeOf(repo!)}`} className={accentButton}>{repo!.ahead > 1 ? `Push ${repo!.ahead} commits` : "Push it"}</button>}
                <button tabIndex={0} onClick={shut} aria-label="Close" title="Close (Esc)" className={x}><X size={14} strokeWidth={1.5} /></button>
              </span>
            </div>
            {trouble}
          </> : <>
            {/* the field is as tall as its words by the copy behind it: measured in script it shrank for a moment, and the diff over it jumped */}
            <div className="flex items-start gap-3">
            <div className="grid max-h-[30vh] min-w-0 flex-1 overflow-y-auto pb-1.5 pt-1 text-[14px] leading-[1.55] *:[grid-area:1/1]">
              <span aria-hidden="true" className="pointer-events-none invisible whitespace-pre-wrap [overflow-wrap:anywhere]">{`${text}\n`}</span>
              <textarea ref={field} key={kind} rows={2} value={text} readOnly={writing} aria-label={branching ? "Title and description" : "What changed, and why"} onChange={(e) => set({ [at]: e.target.value })}
                placeholder={writing ? "" : branching ? "A title. From the second line on: what changed, and why" : "What changed, and why. The first line is its title"}
                className="block w-full resize-none overflow-hidden bg-transparent text-ink outline-none [overflow-wrap:anywhere] placeholder:text-faint" />
              {writing && <span role="status" className="tz-live pointer-events-none h-fit w-fit bg-card">Reading the changes</span>}
            </div>
            {/* beside the field, not in the sentence's row: gone with the first letter, it took a line of the box with it */}
            {writing ? <button tabIndex={0} onClick={stop} className={plainButton}>Stop</button>
              : repo?.writer && (!text.trim() || text === d.made || text === d.given[at]) && <button tabIndex={0} onClick={write} title={`${modelLabel(repo.writer)} reads the changes and writes it. Nothing is ${branching ? "opened" : "committed"} by that.`}
                className={`flex items-center gap-1.5 text-muted hover:text-ink ${plainButton}`}><PenLine size={13} strokeWidth={1.5} />{text && text === d.made ? "Write it again" : "Write it for me"}</button>}
            </div>
            {trouble}
            {branching && repo && repo.dirty > 0 ? <p className="mb-1 text-[12px] text-faint">{repo.dirty === 1 ? "One file here is not committed yet and stays out of it." : `${repo.dirty} files here are not committed yet and stay out of it.`} <button tabIndex={0} onClick={() => other("commit")} className="rounded text-accent-ink hover:underline">Commit first</button></p>
              : busy && !branching ? <p className="mb-1 text-[12px] text-faint">tazuna is still at work here: more may change.</p> : null}
            {/* a push takes the whole branch */}
            {!branching && then !== "keep" && repo && repo.ahead > 0 && <p className="mb-1 text-[12px] text-faint">{repo.ahead === 1 ? "The commit before it is not pushed yet and goes along." : `The ${repo.ahead.toLocaleString("en-US")} commits before it are not pushed yet and go along.`}</p>}
            <div className="flex flex-wrap items-end justify-end gap-x-3 gap-y-1.5 pb-0.5">
              {branching ? (
                <p className={sentence}>Open <Word said={draft ? "a draft pull request" : "a pull request"} title="Whether it is ready to be looked at">{(shut) => <>
                  <Row on={!draft} label="a pull request" about="Ready to be looked at" go={() => { setDraft(false); shut(); }} />
                  <Row on={draft} label="a draft pull request" about="Marked as not ready yet" go={() => { setDraft(true); shut(); }} /></>}</Word>
                  {" for "}{repo ? <span className={`${cutWord} text-ink-2`} title={repo.branch!}>{repo.branch}</span> : wait("fix/retry-backoff")} into <span className="whitespace-nowrap text-ink-2">{repo?.default ?? "main"}.</span></p>
              ) : (
                <p className={sentence}>
                  {repo?.under ? `Finish the ${repo.under}: commit ` : "Commit "}<Word said={review ? whatSaid(what, all, staged, partly) : "all files"} title="What goes into it">{(shut) => <>
                    <Row on={what === "all"} label={whatSaid("all", all, 0, 0)} about={made ? `Everything on this page, ${made === 1 ? "a generated file" : `${made} generated files`} too` : "Everything on this page"} go={() => { setWhat("all"); shut(); }} />
                    <Row on={what === "staged"} off={!staged} label={staged ? whatSaid("staged", all, staged, partly) : "only what is staged"} about={staged ? "Nothing else goes in" : "Nothing yet: Stage stands beside each file and each piece"} go={() => { setWhat("staged"); shut(); }} /></>}</Word>
                  {" to "}{repo ? <span className="whitespace-nowrap"><Word said={!fresh ? repo.branch! : name ? <>a new branch, {name}</> : "a new branch"} title={`The branch it goes to${fresh && !name ? "" : `: ${fresh ? name : repo.branch}`}`} width={330}>{(shut) => <>
                    {repo.branch && <Row on={!fresh} label={repo.branch} about="The branch this folder is on" go={() => { setOwn(false); if (asks && repo.branch === repo.default) setThen("push"); shut(); }} />}
                    <Row on={fresh} label="a new branch" about={repo.branch ? `${repo.branch} stays as it is` : "This folder is on none"} go={() => setOwn(true)} />
                    {fresh && <BranchName name={named ?? said} said={said} onName={setNamed} onEnter={shut} />}</>}</Word>{can.length > 0 && ","}</span> : wait("fix/retry-backoff")}
                  {can.length > 0 && <> and <span className="whitespace-nowrap"><Word said={can.find((c) => c.id === then)!.said} title="What follows it" width={320}>{(shut) => can.map((c) => <Row key={c.id} on={c.id === then} label={c.said} about={c.about}
                    go={() => { setThen(c.id); if ((c.id === "pr" || c.id === "draft") && repo!.branch === repo!.default) setOwn(null); shut(); }} />)}</Word>.</span></>}{repo && !can.length && "."}
                </p>
              )}
              <button tabIndex={0} onClick={act} disabled={!ready} title={keysOf("⌘↵")} className={`mb-[2px] flex-none ${accentButton}`}>
                {branching ? (repo && (repo.ahead > 0 || !repo.pushed) ? "Push and open" : "Open it") : then === "keep" ? "Commit" : then === "push" ? "Commit and push" : "Commit and open"}</button>
            </div>
          </>}
        </div>
      </div>
    </div>
  );
}

/** The box's place at the review's foot: the diff makes room as it comes, and takes it back as it goes. */
export function CommitPlace({ open, ...box }: { open: boolean } & Parameters<typeof CommitBox>[0]) {
  const [held, setHeld] = useState(open), place = useRef<HTMLDivElement>(null), first = useRef(true), shows = useRef(box);
  if (open && !held) setHeld(true);
  // (what it showed stands in it while it goes: a turn's review has none of it)
  if (open) shows.current = box;
  useLayoutEffect(() => {
    // (one left open is there with the review)
    const el = place.current, there = open && first.current;
    first.current = false;
    if (!el || there) return;
    if (still()) { if (!open) setHeld(false); return; }
    const h = el.offsetHeight;
    el.style.overflow = "clip";
    const a = el.animate(open ? { height: ["0px", `${h}px`], opacity: [0, 1] } : { height: [`${h}px`, "0px"], opacity: [1, 0] }, { duration: open ? 200 : 140, easing: EASE, fill: open ? "none" : "forwards" });
    a.onfinish = () => { el.style.overflow = ""; if (!open) setHeld(false); };
    return () => { a.onfinish = null; a.cancel(); el.style.overflow = ""; };
  }, [open, held]);
  return held ? <div ref={place} inert={!open} className="flex-none"><CommitBox {...shows.current} /></div> : null;
}

/** A word of the sentence and its menu. */
function Word({ said, title, width = 300, children }: { said: ReactNode; title: string; width?: number; children: (shut: () => void) => ReactNode }) {
  const [open, setOpen] = useState(false), shut = () => setOpen(false);
  return (
    <span className={wordAt}>
      <button tabIndex={0} onClick={() => setOpen(!open)} aria-haspopup="menu" aria-expanded={open} title={title} className={word}><span className="inline-block max-w-[min(46ch,100%)] truncate align-bottom">{said}</span></button>
      {open && <Menu onClose={shut} width={width}>{children(shut)}</Menu>}
    </span>
  );
}
function Row({ on, off, label, about, go }: { on: boolean; off?: boolean; label: string; about: string; go: () => void }) {
  return (
    <button role="menuitemradio" aria-checked={on} disabled={off} onClick={go} className={`${menuRow} items-start py-[6px]`}>
      <span className="mt-0.5 w-3.5 flex-none text-accent">{on && <Check size={14} strokeWidth={1.75} />}</span>
      <span className="min-w-0 flex-1"><span className={`block truncate ${off ? "" : "text-ink"}`} title={label}>{label}</span><span className="block text-[11.5px] text-faint">{about}</span></span>
    </button>
  );
}
/** The new branch's name in its menu: as the message has it, until another is typed. */
function BranchName({ name, said, onName, onEnter }: { name: string; said: string; onName: (n: string) => void; onEnter: () => void }) {
  const field = useRef<HTMLInputElement>(null);
  // (after the menu gave the keyboard to its row)
  useEffect(() => { const t = setTimeout(() => { field.current?.focus(); field.current?.select(); }); return () => clearTimeout(t); }, []);
  return (
    <div className="px-[34px] pb-1.5 pt-1"><input ref={field} aria-label="Name of the new branch" placeholder={said || "Its name"} value={name} spellCheck={false} autoCapitalize="off" autoCorrect="off" onChange={(e) => onName(e.target.value.replace(/\s+/g, "-"))}
      onKeyDown={(e) => { if (e.key === "Enter" && !e.nativeEvent.isComposing) { e.preventDefault(); onEnter(); } else if (["Home", "End"].includes(e.key)) e.stopPropagation(); }}
      className="w-full rounded-md border border-line-strong bg-field px-2 py-1 font-mono text-[12px] text-ink outline-none placeholder:text-faint focus:border-typing" /></div>
  );
}

/** Nothing for a second try to do: something else has to happen first. */
const ONCE = ["key", "name", "message", "moved", "nothing", "conflict", "rebase", "behind", "remote", "branch", "many", "gone"];
/** What kept a step from being done: said plainly, what git or a hook printed where that helps, and the ways on. */
function Trouble({ bad: b, repo, request, onSay, onShow, onAgain, onSure }: { bad: Bad; repo: GitState | null; /** the pull request that was to be opened */ request?: { title: string; body: string };
  onSay: (text: string) => void; onShow: (path: string, line: number) => void; onAgain: () => void; onSure: () => void }) {
  const [who, setWho] = useState({ name: "", email: "" }), [no, setNo] = useState(""), out = useRef<HTMLPreElement>(null), [copied, copy] = useCopy("Could not copy the command. Select it and copy manually.");
  useLayoutEffect(() => { if (out.current) out.current.scrollTop = 1e6; }, []);
  const help = askFor(b, repo), signIn = b.why === "gh-login" || (b.why === "login" && !!repo && onGitHub(repo)), noGh = b.why === "gh" || b.why === "gh-login";
  const page = noGh && repo?.web && repo.branch && request ? comparePage(repo, repo.branch, request.title, request.body) : null;
  const save = async (e: FormEvent) => { e.preventDefault(); const r = await core.gitHere()({ do: "identity", ...who }); if (r.ok) onAgain(); else setNo(r.error ?? "It was not saved."); };
  const input = "min-w-0 flex-[1_1_150px] rounded-md border border-line-strong bg-field px-2 py-1 text-[12.5px] text-ink outline-none placeholder:text-faint focus:border-typing";
  return (
    <div role="alert" className="mb-2 mt-1 rounded-lg border border-line bg-field/60 px-3 py-2.5 text-[12.5px]">
      <div className="flex items-start gap-2 text-ink-2"><CircleAlert size={14} strokeWidth={1.5} className={`mt-[2.5px] flex-none ${["key", "moved", "more", "identity", "gh", "gh-login"].includes(b.why) ? "text-warn" : "text-bad"}`} aria-hidden="true" />
        <span className="min-w-0 [overflow-wrap:anywhere]">{no || b.error}{b.why === "identity" && !no && " They stand in every commit you make on this computer from now on."}
          {b.why === "key" && " Once pushed, others can read it, and it stays in the history."}
          {noGh && page && " GitHub's own page can open it too, with your words in it."}</span></div>
      {b.output && !["behind", "offline"].includes(b.why) && <pre ref={out} tabIndex={0} aria-label="What it printed" className="mt-2 max-h-[min(24vh,170px)] overflow-auto whitespace-pre-wrap rounded-md bg-term px-2.5 py-2 font-mono text-[11.5px] leading-[1.55] text-muted [overflow-wrap:anywhere]">{b.output}</pre>}
      {b.why === "identity" ? (
        <form onSubmit={save} className="mt-2 flex flex-wrap items-center gap-1.5 pl-[22px]">
          <input autoFocus aria-label="Your name" placeholder="Your name" autoComplete="off" value={who.name} onChange={(e) => setWho({ ...who, name: e.target.value })} className={input} />
          <input aria-label="Your email address" placeholder="Your email address" type="email" autoComplete="off" value={who.email} onChange={(e) => setWho({ ...who, email: e.target.value })} className={input} />
          <button tabIndex={0} type="submit" disabled={!who.name.trim() || !who.email.includes("@")} className={quietButton}>Save and commit</button>
        </form>
      ) : <>
        {signIn && <p className="mt-1.5 pl-[22px] text-muted">Sign in once in a terminal, then try again: <code className="font-mono text-ink-2">gh auth login</code></p>}
        <div className="mt-2 flex flex-wrap items-center gap-1.5 pl-[22px] empty:hidden">
          {page && <button tabIndex={0} onClick={() => { core.openLink(page).catch(() => {}); }} className={`flex items-center gap-1 ${quietButton}`}>Finish it in the browser<ArrowUpRight size={13} strokeWidth={1.5} /></button>}
          {help && <button tabIndex={0} onClick={() => onSay(help.text)} className={quietButton}>{help.label}</button>}
          {b.why === "key" && b.path && <button tabIndex={0} onClick={() => onShow(b.path!, b.line ?? 0)} className={plainButton}>Show it</button>}
          {b.why === "key" && <button tabIndex={0} onClick={onSure} className={`${plainButton} text-muted hover:text-ink`}>Commit it anyway</button>}
          {signIn && <button tabIndex={0} onClick={() => copy("gh auth login")} className={page ? plainButton : quietButton}><CopyWords done={copied != null}>Copy the command</CopyWords></button>}
          {b.why === "gh" && <button tabIndex={0} onClick={() => { core.openLink("https://cli.github.com").catch(() => {}); }} className={plainButton}>Get gh</button>}
          {(!ONCE.includes(b.why) || (b.why === "moved" && b.step !== "commit")) && b.step !== "undo" && b.step !== "write" && <button tabIndex={0} onClick={onAgain} className={plainButton}>{b.why === "more" ? "Push it anyway" : "Try again"}</button>}
        </div>
      </>}
    </div>
  );
}
