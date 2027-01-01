// Settings, Models by job: the model you talk to is picked at the message box; here is who does the single jobs around it.
// First the subagents, who take whole parts of a big job; then the models that are asked for one thing. Each of those is off until a
// model is picked, and says what one of it costs there.
import { ChevronDown, LoaderCircle } from "lucide-react";
import { useState } from "react";
import { core, type Models, type Team } from "../lib/tazuna";
import { bytes } from "../lib/review";
import { filesApp, tilde } from "../lib/types";
import { jobOf, modelOf, priceOf, tryingOf, trySaid, type Job, type JobId, type Jobs } from "../lib/making";
import { quietButton, Segmented, Switch } from "./Controls";
import { JobDialog } from "./JobPicker";
import { Row, Section } from "./SettingsView";
import { SUBAGENTS, SubagentSettings, type TeamChange } from "./SubagentSettings";

export const JOBS_TAB = "Models by job";
/** The page's last part: what it asks before it pays, and the files made. */
export const COST = "Cost and files";
type Group = [label: string, note: string | undefined, rows: [JobId, string, React.ReactNode][]];
const GROUPS: Group[] = [
  ["Sees and hears", "Asked once, by the model you talk to: it hands over a file, gets words back and goes on. Until you pick a model, no file goes anywhere.", [
    ["see", "What a picture shows", "Looks at a screenshot or a photo for a model that can't. Claude, GPT and most new models see for themselves; it is never asked then. Before one is picked it has to read a test picture."],
    ["hear", "How something sounds", "Listens for a model that can't: a game's sounds, a voice note, what a page plays. Claude can't either. Before one is picked it has to hear a test sound."],
    ["write", "Speech to text", "Speak instead of typing, with the microphone at the message box. Or drop in a call or a voice note and get who said what, and when."],
    ["watch", "Screen recordings", "Drop a video into the chat. The model you talk to sees its key moments as pictures, so no other model is needed."]]],
  ["Makes things", "Ask for it in the chat, or type the command.", [
    ["picture", "Pictures", <>Logos, game art, pictures for a page. <Key k="/image" /></>],
    ["video", "Video", <>A few seconds at a time, ready after a minute or more. <Key k="/video" /></>],
    ["music", "Music and sounds", <>A theme, a loop, the click of a button. <Key k="/music" /></>],
    ["voice", "Voices", <>Reads a text aloud, as a file for your project. <Key k="/speak" /></>]]],
  ["Finds and decides", undefined, [
    ["near", "Search by meaning", "Finds an earlier chat by what it was about, also in other words. What you wrote goes to this model once."],
    ["decide", "Yes or no", "A small check before a big model starts: an automation can run only if the answer is yes."]]],
];
/** The page's parts, as the list on the left names them: those this core has something in. */
export const partsOf = (jobs: Jobs | null | undefined) => [SUBAGENTS, ...GROUPS.filter(([, , rows]) => rows.some(([id]) => jobOf(jobs, id))).map(([label]) => label), ...(jobs ? [COST] : [])];
/** Jobs that are on or off, with no model to pick: the one you talk to does them. */
const SWITCHED = new Set<JobId>(["watch"]);
function Key({ k }: { k: string }) { return <code className="rounded bg-field px-1 py-px font-mono text-[11px] text-ink-2">{k}</code>; }

function Pick({ job, name, onPick, onProviders }: { job: Job; name: string; onPick: (id: string | null) => void; onProviders: () => void }) {
  const [open, setOpen] = useState(false), now = modelOf(job), trying = tryingOf(job), m = trying ?? now, none = "Off";
  return (
    <span className="flex w-[196px] flex-col items-stretch gap-[3px]">
      <button type="button" disabled={!!trying} aria-haspopup="dialog" aria-expanded={open} aria-label={`${name}: ${trying ? "trying " : ""}${m?.name ?? none}`} onClick={(e) => { e.currentTarget.focus(); /* (WebKit gives a clicked button no focus to come back to) */ setOpen(true); }} className={`${quietButton} flex items-center gap-1.5`}>
        <span className={`min-w-0 flex-1 truncate text-left ${m ? "" : "text-muted"}`}>{m?.name ?? none}</span>{trying ? <LoaderCircle size={13} strokeWidth={1.75} className="flex-none animate-spin text-live" /> : <ChevronDown size={13} strokeWidth={1.5} className="flex-none text-faint" />}</button>
      {trying ? <span role="status" aria-label={trySaid(job, trying)} className="tz-fade px-1 text-right text-[11.5px] text-muted">{job.id === "hear" ? "Playing it a test sound" : "Showing it a test picture"}</span> : m && <span className="tz-fade px-1 text-right text-[11.5px] tabular-nums text-faint">{/* (who gets what you hand over, then what it costs) */}{m.via}, {m.price === 0 ? <span className="text-ok">free</span> : priceOf(m).replace(/^[PU]/, (c) => c.toLowerCase())}</span>}
      {open && <JobDialog job={job} now={job.pick} onPick={onPick} onClose={() => setOpen(false)} onProviders={onProviders} onOff={now && ["Turn off", () => onPick(null)]} />}
    </span>
  );
}

export function JobSettings({ jobs, unsaved, team, models, teamBad, onModels, onTeam, onPick, onAskFrom, onClear, onProviders }: { /** absent: a core before them */ jobs?: Jobs | null; /** why the last change could not be kept */ unsaved?: string | null;
  /** the subagents' roles, the models they can run on, and why the last change to them was not kept */ team?: Team; models: Models | null; teamBad?: string | null; onModels?: () => void; onTeam: (c: TeamChange) => void;
  /** deletes the files made so far */ onClear: () => void; onPick: (job: JobId, id: string | null) => void; onAskFrom: (dollars: number | null) => void; onProviders: () => void }) {
  const from = jobs?.ask_from == null ? "never" : String(jobs.ask_from), all = GROUPS.map(([label, note, rows]) => ({ label, note, rows: rows.flatMap(([id, name, does]) => { const job = jobOf(jobs, id); return job ? [{ job, name, does }] : []; }) })).filter((g) => g.rows.length);
  return (
    <>
      <Section title={JOBS_TAB} note="You talk to the model picked at the message box. The ones here work for it. What is off costs nothing and adds nothing to a chat.">{unsaved && <p role="alert" className="px-4 py-3 text-[12.5px] text-bad">Not saved: {unsaved}</p>}</Section>
      <SubagentSettings title={JOBS_TAB} team={team} models={models} onModels={onModels} onChange={onTeam} refused={teamBad} />
      {all.map((g) => (
        <Section key={g.label} title={JOBS_TAB} part={g.label} label={g.label} note={g.note}>
          {g.rows.map(({ job, name, does }) => <Row key={job.id} title={name} note={<>{does}{job.failed && !job.trying && <span role="status" className="block text-warn">{job.failed.name}{job.failed.via && ` through ${job.failed.via}`}: {job.failed.why}. It was not picked.</span>}</>}>
            {!job.models.length && !SWITCHED.has(job.id) ? <button type="button" onClick={onProviders} title={`None of your providers has a model for it. ${job.id === "music" ? "OpenRouter, SubRouter and Cheaper Inference" : job.id === "write" ? "OpenRouter, SubRouter, Mortera, Cheaper Inference and Mistral" : "OpenRouter, SubRouter, Mortera, Antseed and Cheaper Inference"} do.`} className={quietButton}>Add a provider</button>
              : job.models.length ? <Pick job={job} name={name} onPick={(id) => onPick(job.id, id)} onProviders={onProviders} /> : <Switch label={name} on={job.pick != null} onChange={(on) => onPick(job.id, on ? "on" : null)} />}
          </Row>)}
        </Section>
      ))}
      {jobs && <Section title={JOBS_TAB} part={COST} label={COST}>
        <Row title="Ask me first" note={from === "never" ? "It pays without asking. Each cost still stands on its card and on the receipt." : from === "0" ? "Before everything it makes, with its price." : "Cheaper ones are made at once. Each cost stands on its card and on the receipt."}>
          <Segmented label="Ask me first" value={from} options={[["0", "Always"], ["0.1", "From $0.10"], ["1", "From $1"], ["never", "Never"]]} onChange={(v) => onAskFrom(v === "never" ? null : Number(v))} />
        </Row>
        {jobs.kept && <Kept {...jobs.kept} onClear={onClear} />}
      </Section>}
    </>
  );
}

/** The files made so far: on this computer, in tazuna's own folder, until you delete them. */
function Kept({ files, bytes: size, dir, onClear }: { files: number; bytes: number; dir: string; onClear: () => void }) {
  const [sure, setSure] = useState(false), n = `${files} file${files === 1 ? "" : "s"}`;
  return (
    <Row title={files ? `What was made: ${n}, ${bytes(size)}` : "Nothing made yet"} note={sure ? <span className="text-warn">Delete {files === 1 ? "it" : `all ${files}`}? The cards in your chats are empty then. What you put in a project is a copy and stays.</span>
        : <>Kept on this computer, in <span className="font-mono text-[11.5px]">{tilde(dir)}</span>. “Put in the project” copies one to your project.</>}>
        {files > 0 && (sure ? <span className="flex gap-1.5"><button type="button" autoFocus onClick={() => setSure(false)} className={quietButton}>Cancel</button><button type="button" onClick={() => { setSure(false); onClear(); }} className={`${quietButton} text-bad`}>Delete</button></span>
          : <span className="flex gap-1.5"><button type="button" onClick={() => void core.openIn(dir, "files").catch(() => {})} className={quietButton}>Open in {filesApp}</button><button type="button" onClick={() => setSure(true)} className={quietButton}>Delete all…</button></span>)}
    </Row>
  );
}
