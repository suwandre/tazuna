// Under the attachments, where the model you talk to takes no pictures: who looks at them for it and what that costs, or that
// nobody does yet, with the pick right here (Settings, Models by job has the same one).
import { Eye, EyeOff, LoaderCircle } from "lucide-react";
import { useContext, useState } from "react";
import { core } from "../lib/tazuna";
import { about, eachOf, jobOf, JobsCtx, modelOf, tryingOf, trySaid } from "../lib/making";
import { JobDialog } from "./JobPicker";

/** Picked: the keyboard is in the box again, as after every pick there. */
const toBox = () => requestAnimationFrame(() => document.querySelector<HTMLTextAreaElement>("textarea[aria-label=Message]")?.focus());

export function Sight({ name, n }: { /** the model you talk to */ name: string; /** how many pictures */ n: number }) {
  const job = jobOf(useContext(JobsCtx), "see"), m = modelOf(job), [open, setOpen] = useState(false), each = eachOf(m), cost = each == null ? m?.about ?? "" : about(each * n), it = n > 1 ? "them" : "it", trying = tryingOf(job);
  if (!job) return null;
  if (trying) return (
    <div role="status" className="mb-2 flex items-start gap-2 text-[12px] leading-[18px] text-muted">
      <LoaderCircle size={14} strokeWidth={1.75} className="mt-0.5 flex-none animate-spin text-live" /><span className="min-w-0">{trySaid(job, trying)}. If it reads that, it looks at {it} for {name}.</span></div>
  );
  return (
    <div role="status" className="mb-2 flex items-start gap-2 text-[12px] leading-[18px] text-muted">
      {m ? <Eye size={14} strokeWidth={1.5} className="mt-0.5 flex-none text-ok" /> : <EyeOff size={14} strokeWidth={1.5} className="mt-0.5 flex-none text-warn" />}
      <span className="min-w-0">
        {m ? <><span className="text-ink-2">{m.name}</span> looks at {it} for {name}{cost && `, ${cost}`}.</> : <><span className="text-ink-2">{name} can’t see pictures.</span> Another model can look at {it} and tell it what’s there.{job.failed && <span className="text-warn"> {job.failed.name}: {job.failed.why}.</span>}</>}
        {" "}<button type="button" aria-haspopup="dialog" onClick={(e) => { e.currentTarget.focus(); setOpen(true); }} className="whitespace-nowrap rounded px-1 text-accent-ink hover:bg-hover">{m ? "Change…" : "Pick one…"}</button>
      </span>
      {open && <JobDialog job={job} now={job.pick} onPick={(id) => { void core.pickJob("see", id); toBox(); }} onClose={() => setOpen(false)} onOff={m && ["Turn off", () => void core.pickJob("see", null)]} />}
    </div>
  );
}
