import { useRef, useState } from "react";
import { Check, ChevronDown } from "lucide-react";
import { MenuRule, menuItem, PopMenu, quietButton, Segmented } from "./Controls";
import { Row, Section } from "./SettingsView";

// Settings, Subagents: whether the model you pick does all the work or hands parts of it on, and which model does which part.

export type Mode = "one" | "auto";
type Role = { id: string; name: string; does: string; best: string; note?: string };
const SAME = "same", OFF = "off";
const NAMES: Record<string, [name: string, price?: string]> = { [SAME]: ["Same as the lead"], [OFF]: ["Off"], "claude-haiku-5-5": ["Haiku 5.5", "0.10 / 0.50"], "claude-sonnet-5-6": ["Sonnet 5.6", "2 / 10"], "claude-opus-5-6": ["Opus 5.6", "4 / 20"],
  "deepseek-v4.1-flash": ["DeepSeek V4.1 Flash"], "muse-ember-1.1": ["Muse Ember 1.1"] };
const LEADS = { claude: ["claude-haiku-5-5", "claude-sonnet-5-6", "claude-opus-5-6"], other: ["deepseek-v4.1-flash", "muse-ember-1.1", "claude-haiku-5-5"] };
const ROLES: Record<keyof typeof LEADS, Role[]> = {
  claude: [
    { id: "reader", name: "Reader", does: "Finds the lines that matter, so the lead does not read whole files.", best: "claude-haiku-5-5" },
    { id: "worker", name: "Worker", does: "Does a whole piece of work with a fresh memory. The lead checks its changes.", best: SAME },
    { id: "reviewer", name: "Reviewer", does: "Reads the finished changes with fresh eyes.", best: OFF },
  ],
  other: [
    { id: "reader", name: "Reader", does: "Finds the lines that matter, so the lead does not read whole files.", best: SAME },
    { id: "worker", name: "Worker", does: "Does a whole piece of work with a fresh memory. The lead checks its changes.", best: SAME },
    { id: "reviewer", name: "Reviewer", does: "Reads the finished changes with fresh eyes.", best: OFF },
  ],
};

function Pick({ role, lead, value, onChange }: { role: Role; lead: keyof typeof LEADS; value: string; onChange: (v: string) => void }) {
  const [at, setAt] = useState<{ x: number; y: number } | null>(null), button = useRef<HTMLButtonElement>(null);
  const item = (v: string) => (
    <button key={v} role="menuitem" onClick={() => { onChange(v); setAt(null); }} className={menuItem}>
      <Check size={13} strokeWidth={1.75} className={`flex-none ${v === value ? "text-accent-ink" : "invisible"}`} />
      <span className="flex-1">{NAMES[v][0]}</span>
      {v === role.best ? <span className="text-[11.5px] text-ok">Suggested</span> : NAMES[v][1] && <span className="text-[11.5px] tabular-nums text-faint">{NAMES[v][1]}</span>}
    </button>
  );
  return (
    <>
      {value === role.best ? <span className="text-[11.5px] text-faint">Suggested</span> : <button onClick={() => onChange(role.best)} className="rounded px-1 text-[11.5px] text-accent-ink hover:bg-hover">Use suggested</button>}
      <button ref={button} aria-haspopup="menu" aria-expanded={!!at} aria-label={`${role.name}: ${NAMES[value][0]}`} className={`${quietButton} flex w-[176px] items-center gap-1.5`}
        onClick={() => { const r = button.current!.getBoundingClientRect(); setAt(at ? null : { x: r.left, y: r.bottom + 6 }); }}>
        <span className="min-w-0 flex-1 truncate text-left">{NAMES[value][0]}</span><ChevronDown size={13} strokeWidth={1.5} className="flex-none text-faint" /></button>
      {at && <PopMenu at={at} anchor={button.current} onClose={() => setAt(null)} label={`${role.name}'s model`}>
        {item(SAME)}<MenuRule />{LEADS[lead].map(item)}<MenuRule />{item(OFF)}
      </PopMenu>}
    </>
  );
}

export function SubagentSettings() {
  const [mode, setMode] = useState<Mode>("auto"), [lead, setLead] = useState<keyof typeof LEADS>("claude"), [most, setMost] = useState("4");
  const [picks, setPicks] = useState<Record<string, string>>({});
  return (
    <>
      <Section title="Subagents" label="How a conversation works">
        <Row title="Who does the work" note={mode === "auto" ? "The model you pick leads. It hands a part on only where that saves time or money, such as in a long conversation or when parts don't depend on each other."
          : "The model you pick does everything itself. No subagent starts unless you ask for one."}>
          <Segmented label="Who does the work" value={mode} options={[["one", "One model"], ["auto", "Auto"]]} onChange={setMode} />
        </Row>
      </Section>
      {mode === "auto" && <>
        <Section title="Subagents" label={<span className="flex items-center justify-between gap-3">Which model does what
          <Segmented label="The lead" value={lead} options={[["claude", "When Claude leads"], ["other", "Other models"]]} onChange={setLead} /></span>}>
          {ROLES[lead].map((r) => <Row key={lead + r.id} title={r.name} note={r.does}><Pick role={r} lead={lead} value={picks[lead + r.id] ?? r.best} onChange={(v) => setPicks({ ...picks, [lead + r.id]: v })} /></Row>)}
        </Section>
        <Section title="Subagents" label="Limits">
          <Row title="At most at once" note="More of them finish sooner only where the parts are independent.">
            <Segmented label="At most at once" value={most} options={[["2", "2"], ["4", "4"], ["8", "8"]]} onChange={setMost} />
          </Row>
        </Section>
      </>}
    </>
  );
}
