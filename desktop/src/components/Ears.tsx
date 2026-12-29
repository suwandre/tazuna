// Settings: a model that can hear listens to recordings for the ones that cannot. Off until one is chosen; a model is chosen
// by playing it a test sound, since many a provider says its model takes sound and drops it on the way (measured 2026-12-29).
import { Check, LoaderCircle, VolumeX } from "lucide-react";
import { priceSaid, type EarRoute, type Ears } from "../lib/hearing";
import { quietButton, Switch } from "./Controls";
import { Row } from "./SettingsView";
import { Parts } from "./Sep";

export function EarsRow({ ears, onPick, onOn, onProviders }: { ears: Ears; onPick: (id: string) => void; onOn: (on: boolean) => void; onProviders: () => void }) {
  const chosen = ears.routes.find((r) => r.id === ears.pick), open = ears.on;
  return (
    <Row title="Listen to recordings" note={<>Claude and most other models cannot hear. A model that can listens for them and writes down what it hears: a game’s sounds, a voice note, what a page plays.{!ears.on ? " Off, no recording goes anywhere." : chosen ? ` Recordings go to ${chosen.via}, only when the agent asks.` : ears.routes.length ? " Pick who listens; until then no recording goes anywhere." : ""}</>}
      below={open && <div className="-mx-1 mt-1">
        {ears.routes.length ? <div role="radiogroup" aria-label="Who listens" className="flex flex-col">
          {ears.routes.map((r) => <Route key={r.id} r={r} on={r.id === ears.pick} trying={r.id === ears.trying} busy={!!ears.trying} onPick={() => onPick(r.id)} />)}
        </div> : <div className="flex items-center gap-3 px-1 pb-1 text-[12.5px] text-muted"><span className="min-w-0 flex-1">None of your providers has a model that can hear. Antseed, Mortera, OpenRouter and Google have some.</span><button type="button" onClick={onProviders} className={quietButton}>Add a provider</button></div>}
      </div>}>
      <Switch label="Listen to recordings" on={ears.on} onChange={onOn} />
    </Row>
  );
}

function Route({ r, on, trying, busy, onPick }: { r: EarRoute; on: boolean; trying: boolean; busy: boolean; onPick: () => void }) {
  const bad = !trying && !on && (r.tried === "silent" || r.tried === "wrong" || r.tried === "failed");
  const became = trying ? "Playing it a test sound" : on && r.tried === "heard" ? "Heard the test sound" : r.tried === "silent" ? "The test sound never reached it" : r.tried === "wrong" ? "It got the test sound wrong" : r.tried === "failed" ? r.why || "It did not answer" : null;
  return (
    <button type="button" role="radio" aria-checked={on} aria-busy={trying || undefined} disabled={busy && !trying} onClick={onPick} title={bad ? "Play it the test sound again" : on ? undefined : "Play it a test sound, and choose it if it hears it"}
      className={`flex w-full items-center gap-3 rounded-md px-2 py-[7px] text-left ${on ? "" : "hover:bg-hover"} disabled:opacity-60 disabled:hover:bg-transparent`}>
      <span aria-hidden="true" className={`grid size-4 flex-none place-items-center rounded-full border-[1.5px] ${on ? "border-accent" : "border-control"}`}>{on && <span className="size-2 rounded-full bg-accent" />}</span>
      <span className="min-w-0 flex-1">
        <span className="block truncate text-[13px] text-ink">{r.name}</span>
        <Parts className="block truncate text-[11.5px] text-faint" items={[`through ${r.via}`, r.score && `${r.score[0]} of ${r.score[1]} details right in tazuna’s test`]} />
      </span>
      <span className="flex min-w-0 flex-none flex-col items-end text-right text-[11.5px]">
        <span role={trying ? "status" : undefined} className={`flex items-center gap-1.5 ${bad ? "text-warn" : trying ? "text-muted" : "text-ok"}`}>
          {trying ? <LoaderCircle size={12} strokeWidth={2} className="animate-spin" /> : bad ? <VolumeX size={12.5} strokeWidth={1.6} /> : became ? <Check size={12.5} strokeWidth={1.75} /> : null}{became}</span>
        <span className="tabular-nums text-faint">{r.price != null && !bad && `${priceSaid(r.price)} a recording`}</span>
      </span>
    </button>
  );
}
