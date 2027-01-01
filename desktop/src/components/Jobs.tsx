// Settings, Models by job: the model you talk to is picked at the message box; here is who does the single jobs around it.
// Every one of them is off until a model is picked, and says what one of it costs there.
import { ChevronDown } from "lucide-react";
import { useState } from "react";
import { core } from "../lib/tazuna";
import { bytes } from "../lib/review";
import { filesApp, tilde } from "../lib/types";
import { jobOf, modelOf, priceOf, type Job, type JobId, type Jobs } from "../lib/making";
import { quietButton, Segmented, Switch } from "./Controls";
import { JobDialog } from "./JobPicker";
import { Row, Section } from "./SettingsView";

export const JOBS_TAB = "Models by job";
const GROUPS: [label: string, note: string | undefined, rows: [JobId, string, React.ReactNode][]][] = [
  ["Makes things", undefined, [
    ["picture", "Pictures", <>Logos, game art, pictures for a page. Ask in the chat, or type <Key k="/image" /></>],
    ["video", "Video", <>A few seconds at a time, ready after a minute or more. <Key k="/video" /></>],
    ["music", "Music and sounds", <>A theme, a loop, the click of a button. <Key k="/music" /></>],
    ["voice", "Voices", <>Reads a text aloud, as a file for your project. <Key k="/speak" /></>]]],
  ["Takes things in", undefined, [
    ["write", "Speech to text", "Speak instead of typing, with the microphone at the message box. Or drop in a call or a voice note and get who said what, and when."],
    ["hear", "How something sounds", "Listens for a model that cannot hear: a game's sounds, what a page plays."],
    ["watch", "Screen recordings", "Drop a video into the chat. The model you talk to sees its key moments as pictures, so no other model is needed."]]],
  ["Finds and decides", undefined, [
    ["near", "Search by meaning", "Finds an earlier chat by what it was about, also in other words. What you wrote goes to this model once."],
    ["decide", "Yes or no", "A small check before a big model starts: an automation can run only if the answer is yes."]]],
  ["Works for the model you talk to", "It leads, and hands parts on to these. A free model here can do the work while a better one plans it.", [
    ["plan", "Plans", "Breaks a big task into steps."],
    ["build", "Builds", "Writes the code, step by step."],
    ["check", "Checks", "Reads what was built with fresh eyes."]]],
];
const LEAD = new Set<JobId>(["plan", "build", "check"]);
/** Jobs that are on or off, with no model to pick: the one you talk to does them. */
const SWITCHED = new Set<JobId>(["watch"]);
function Key({ k }: { k: string }) { return <code className="rounded bg-field px-1 py-px font-mono text-[11px] text-ink-2">{k}</code>; }

function Pick({ job, name, onPick, onProviders }: { job: Job; name: string; onPick: (id: string | null) => void; onProviders: () => void }) {
  const [open, setOpen] = useState(false), m = modelOf(job), none = LEAD.has(job.id) ? "Same as the lead" : "Off";
  return (
    <span className="flex w-[196px] flex-col items-stretch gap-[3px]">
      <button type="button" aria-haspopup="dialog" aria-expanded={open} aria-label={`${name}: ${m?.name ?? none}`} onClick={(e) => { e.currentTarget.focus(); /* (WebKit gives a clicked button no focus to come back to) */ setOpen(true); }} className={`${quietButton} flex items-center gap-1.5`}>
        <span className={`min-w-0 flex-1 truncate text-left ${m ? "" : "text-muted"}`}>{m?.name ?? none}</span><ChevronDown size={13} strokeWidth={1.5} className="flex-none text-faint" /></button>
      {m && <span className="tz-fade truncate px-1 text-right text-[11.5px] tabular-nums text-faint" title={`through ${m.via}, ${priceOf(m)}`}>{m.price === 0 ? <span className="text-ok">Free</span> : priceOf(m)}</span>}
      {open && <JobDialog job={job} now={job.pick} onPick={onPick} onClose={() => setOpen(false)} onProviders={onProviders} onOff={m && [LEAD.has(job.id) ? "Same as the lead" : "Turn off", () => onPick(null)]} />}
    </span>
  );
}

export function JobSettings({ jobs, unsaved, onPick, onAskFrom, onClear, onProviders }: { jobs: Jobs; /** why the last change could not be kept */ unsaved?: string | null; /** deletes the files made so far */ onClear: () => void; onPick: (job: JobId, id: string | null) => void; onAskFrom: (dollars: number | null) => void; onProviders: () => void }) {
  const from = jobs.ask_from == null ? "never" : String(jobs.ask_from), all = GROUPS.map(([label, note, rows]) => ({ label, note, rows: rows.flatMap(([id, name, does]) => { const job = jobOf(jobs, id); return job ? [{ job, name, does }] : []; }) })).filter((g) => g.rows.length);
  return (
    <>
      <Section title={JOBS_TAB} note="You talk to the model picked at the message box. These do single jobs around it. Each is off until you pick a model, and what is off costs nothing and adds nothing to a chat.">{unsaved && <p role="alert" className="px-4 py-3 text-[12.5px] text-bad">Not saved: {unsaved}</p>}</Section>
      {all.map((g) => (
        <Section key={g.label} title={JOBS_TAB} label={g.label} note={g.note}>
          {g.rows.map(({ job, name, does }) => <Row key={job.id} title={name} note={does}>
            {!job.models.length && !SWITCHED.has(job.id) ? <button type="button" onClick={onProviders} title={`None of your providers has a model for it. ${job.id === "music" ? "OpenRouter, SubRouter and Cheaper Inference" : job.id === "write" ? "OpenRouter, SubRouter, Mortera, Cheaper Inference and Mistral" : "OpenRouter, SubRouter, Mortera, Antseed and Cheaper Inference"} do.`} className={quietButton}>Add a provider</button>
              : job.models.length ? <Pick job={job} name={name} onPick={(id) => onPick(job.id, id)} onProviders={onProviders} /> : <Switch label={name} on={job.pick != null} onChange={(on) => onPick(job.id, on ? "on" : null)} />}
          </Row>)}
        </Section>
      ))}
      <Section title={JOBS_TAB} label="Before it pays">
        <Row title="Ask me first" note={from === "never" ? "It pays without asking. Each cost still stands on its card and on the receipt." : from === "0" ? "Before everything it makes, with its price." : "Cheaper ones are made at once. Each cost stands on its card and on the receipt."}>
          <Segmented label="Ask me first" value={from} options={[["0", "Always"], ["0.1", "From $0.10"], ["1", "From $1"], ["never", "Never"]]} onChange={(v) => onAskFrom(v === "never" ? null : Number(v))} />
        </Row>
      </Section>
      {jobs.kept && <Kept {...jobs.kept} onClear={onClear} />}
    </>
  );
}

/** The files made so far: on this computer, in tazuna's own folder, until you delete them. */
function Kept({ files, bytes: size, dir, onClear }: { files: number; bytes: number; dir: string; onClear: () => void }) {
  const [sure, setSure] = useState(false), n = `${files} file${files === 1 ? "" : "s"}`;
  return (
    <Section title={JOBS_TAB} label="What was made">
      <Row title={files ? `${n}, ${bytes(size)}` : "Nothing yet"} note={sure ? <span className="text-warn">Delete {files === 1 ? "it" : `all ${files}`}? The cards in your chats are empty then. What you put in a project is a copy and stays.</span>
        : <>Kept on this computer, in <span className="font-mono text-[11.5px]">{tilde(dir)}</span>. “Put in the project” copies one to your project.</>}>
        {files > 0 && (sure ? <span className="flex gap-1.5"><button type="button" autoFocus onClick={() => setSure(false)} className={quietButton}>Cancel</button><button type="button" onClick={() => { setSure(false); onClear(); }} className={`${quietButton} text-bad`}>Delete</button></span>
          : <span className="flex gap-1.5"><button type="button" onClick={() => void core.openIn(dir, "files").catch(() => {})} className={quietButton}>Open in {filesApp}</button><button type="button" onClick={() => setSure(true)} className={quietButton}>Delete all…</button></span>)}
      </Row>
    </Section>
  );
}
