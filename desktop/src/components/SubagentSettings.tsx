import { useEffect, useRef, useState } from "react";
import { Check, ChevronDown, X } from "lucide-react";
import { MenuRule, menuItem, menuRow, PopMenu, quietButton, Segmented } from "./Controls";
import { isFree, ModelPicker, price } from "./ModelPicker";
import { Row, Section } from "./SettingsView";
import type { ModelChoice, Models, Team, TeamPick, TeamRole, TeamWhen } from "../lib/tazuna";
import { modelLabel } from "../lib/types";

// Settings, Models by job, the part on subagents: whether every conversation has helpers or only one that `/build` is used in, and which model does
// which part (core team.rs). What is suggested is what our tests came out with; every choice is the user's.

type Lead = "claude" | "other";
/** One change as the core takes it (team.rs `change`). */
export type TeamChange = { auto: boolean } | { most: number } | { lead: Lead; role: string; pick: TeamPick | null } | { role: string; when: TeamWhen } | { add: { name: string; does: string; when: TeamWhen } } | { remove: string };

const SAME: TeamPick = { model: "same" }, OFF: TeamPick = { model: "off" };
const nameOf = (p: TeamPick) => (p.model === "same" ? "Same as the lead" : p.model === "off" ? "Off" : p.name || modelLabel(p.model));
const samePick = (a: TeamPick, b: TeamPick) => a.model === b.model && (a.url ?? null) === (b.url ?? null);
const LEVEL: Record<string, string> = { "": "As the lead", xhigh: "XHigh" };
const levelName = (e: string) => LEVEL[e] ?? e[0].toUpperCase() + e.slice(1);
/** The row of the user's list a pick is, where it can run. */
const rowOf = (p: TeamPick, models: Models | null) => models?.choices.find((c) => c.model === p.model && (c.url ?? null) === (p.url ?? null) && (!p.url || (c.key_env ?? "") === (p.key_env ?? "")));
/** The effort levels to choose from: the model's own; the lead's model is not known here, so its usual ones. */
const levelsOf = (p: TeamPick, lead: Lead, models: Models | null) => (p.model === "off" ? [] : p.model === "same" ? ["", "low", "medium", "high", ...(lead === "claude" ? ["xhigh", "max"] : [])] : rowOf(p, models)?.efforts ?? []);

/** What the settings say once a change is in, before the core has said so. */
export function changed(t: Team, c: TeamChange): Team {
  if ("auto" in c) return { ...t, auto: c.auto };
  if ("most" in c) return { ...t, most: c.most };
  if ("remove" in c) return { ...t, claude: t.claude.filter((r) => r.id !== c.remove), other: t.other.filter((r) => r.id !== c.remove) };
  if ("when" in c) { const at = (l: TeamRole[]) => l.map((r) => (r.id === c.role ? { ...r, when: c.when } : r)); return { ...t, claude: at(t.claude), other: at(t.other) }; }
  if ("lead" in c) return { ...t, [c.lead]: t[c.lead].map((r) => (r.id !== c.role ? r : { ...r, url: undefined, key_env: undefined, name: undefined, via: undefined, effort: "", ...(c.pick ?? r.best), suggested: !c.pick })) };
  return t;
}

function Pick({ role, lead, models, onModels, onPick }: { role: TeamRole; lead: Lead; models: Models | null; onModels?: () => void; onPick: (p: TeamPick | null) => void }) {
  const [at, setAt] = useState<{ x: number; y: number } | null>(null), [level, setLevel] = useState<{ x: number; y: number } | null>(null), [all, setAll] = useState(false);
  const button = useRef<HTMLButtonElement>(null), effort = useRef<HTMLButtonElement>(null);
  const under = (b: HTMLElement) => { const r = b.getBoundingClientRect(); return { x: r.left, y: r.bottom + 6 }; };
  const levels = levelsOf(role, lead, models), name = nameOf(role);
  // the lead's own model, what is suggested, what is picked, none; the rest is in the picker
  const few = [SAME, ...[role.best, role].filter((p) => p.model !== "same" && p.model !== "off")].filter((p, i, l) => l.findIndex((o) => samePick(o, p)) === i);
  const item = (p: TeamPick) => {
    const row = rowOf(p, models), best = !role.own && samePick(p, role.best);
    return (
      <button key={p.model + (p.url ?? "")} role="menuitem" onClick={() => { setAt(null); onPick(best ? null : { ...p, effort: samePick(p, role) ? role.effort : p.effort }); }} className={menuItem}>
        <Check size={13} strokeWidth={1.75} className={`flex-none ${samePick(p, role) ? "text-accent-ink" : "invisible"}`} />
        <span className="flex-1">{nameOf(p)}</span>
        {best ? <span className="text-[11.5px] text-ok">Suggested</span> : row && <span className="text-[11.5px] tabular-nums text-faint">{price(row.price)}</span>}
      </button>
    );
  };
  const take = (c: ModelChoice) => { setAll(false); onPick({ model: c.model, url: c.url ?? null, key_env: c.key_env ?? null, name: c.label || modelLabel(c.model), via: c.provider, effort: c.efforts?.includes(role.effort ?? "") ? role.effort : c.effort ?? "" }); };
  return (
    <>
      {!role.own && (role.suggested ? <span className="text-[11.5px] text-faint">Suggested</span> : <button onClick={() => onPick(null)} className="rounded px-1 text-[11.5px] text-accent-ink hover:bg-hover">Use suggested</button>)}
      <span className="relative inline-block">
        <button ref={button} aria-haspopup="menu" aria-expanded={!!at || all} aria-label={`${role.title}: ${name}`} className={`${quietButton} flex w-[176px] items-center gap-1.5`}
          onClick={() => { onModels?.(); setAll(false); setAt(at ? null : under(button.current!)); }}>
          <span className="min-w-0 flex-1 truncate text-left">{name}</span><ChevronDown size={13} strokeWidth={1.5} className="flex-none text-faint" /></button>
        {all && <ModelPicker models={models && { ...models, choices: models.choices.map((c) => ({ ...c, current: c === rowOf(role, models) })) }} current={rowOf(role, models)?.model} onClose={() => { setAll(false); button.current?.focus(); }} onPick={take} />}
      </span>
      {at && <PopMenu at={at} anchor={button.current} onClose={() => setAt(null)} label={`${role.title}'s model`}>
        {few.map(item)}{item(OFF)}<MenuRule />
        <button role="menuitem" onClick={() => { setAt(null); setAll(true); }} className={menuItem}><span className="w-[13px] flex-none" />Another model…</button>
      </PopMenu>}
      {levels.length > 1 && <button ref={effort} aria-haspopup="menu" aria-expanded={!!level} aria-label={`${role.title}'s effort: ${levelName(role.effort ?? "")}`} className={`${quietButton} flex w-[116px] items-center gap-1.5`}
        onClick={() => setLevel(level ? null : under(effort.current!))}>
        <span className="min-w-0 flex-1 truncate text-left">{levelName(role.effort || (role.model === "same" ? "" : levels[0]))}</span><ChevronDown size={13} strokeWidth={1.5} className="flex-none text-faint" /></button>}
      {level && <PopMenu at={level} anchor={effort.current} onClose={() => setLevel(null)} label={`${role.title}'s effort`}>
        {levels.map((e) => <button key={e} role="menuitem" onClick={() => { setLevel(null); onPick({ model: role.model, url: role.url, key_env: role.key_env, name: role.name, via: role.via, effort: e }); }} className={menuItem}>
          <Check size={13} strokeWidth={1.75} className={`flex-none ${e === (role.effort ?? "") ? "text-accent-ink" : "invisible"}`} />{levelName(e)}</button>)}
      </PopMenu>}
    </>
  );
}

const WHEN: [TeamWhen, string, string][] = [["helps", "when it helps", "The lead decides"], ["end", "at the end of every build", "One more run each time"], ["asked", "only when you ask", "Name it in your message: “use the tester”"]];
/** When a role runs: a button as its model and its effort are, under them and as wide as both. */
function When({ title, when, onPick, className = "" }: { title: string; when: TeamWhen; onPick: (w: TeamWhen) => void; className?: string }) {
  const [at, setAt] = useState<{ x: number; y: number } | null>(null), button = useRef<HTMLButtonElement>(null), said = WHEN.find(([w]) => w === when)![1], who = title.trim() || "The new role";
  return (
    <>
      <button ref={button} type="button" aria-haspopup="menu" aria-expanded={!!at} aria-label={`${who} runs ${said}`} className={`${quietButton} flex items-center gap-1.5 ${className}`}
        onClick={(e) => { e.currentTarget.focus(); const r = button.current!.getBoundingClientRect(); setAt(at ? null : { x: r.left, y: r.bottom + 6 }); }}>
        <span className="min-w-0 flex-1 truncate text-left"><span className="text-muted">Runs</span> {said}</span><ChevronDown size={13} strokeWidth={1.5} className="flex-none text-faint" /></button>
      {at && <PopMenu at={at} anchor={button.current} onClose={() => setAt(null)} label={`When ${who} runs`}>
        {WHEN.map(([w, label, about]) => <button key={w} type="button" role="menuitem" onClick={() => { setAt(null); onPick(w); }} className={`${menuRow} items-start py-[6px]`}>
          <Check size={13} strokeWidth={1.75} className={`mt-[3px] flex-none ${w === when ? "text-accent-ink" : "invisible"}`} />
          <span><span className="block text-ink">{label[0].toUpperCase() + label.slice(1)}</span><span className="block text-[11.5px] text-faint">{about}</span></span></button>)}
      </PopMenu>}
    </>
  );
}

/** What is said under a role's work: who is paid, or that its model cannot run now. */
function Told({ role, models }: { role: TeamRole; models: Models | null }) {
  if (role.model === "same" || role.model === "off") return null;
  const row = rowOf(role, models);
  if (models && (!row || (row.why_not && row.why_not !== "not checked"))) return <span className="block text-warn">{nameOf(role)} can’t run now{row?.why_not ? ` (${row.why_not})` : ""}: the lead does this part itself.</span>;
  return role.via && role.via !== "Claude" ? <span className="block text-faint">On {role.via}{row && isFree(row) ? ", free" : ""}</span> : null;
}

export const SUBAGENTS = "Subagents";
export function SubagentSettings({ title, team, models, onModels, onChange, refused }: { /** the page it is a part of */ title: string; /** absent: not read yet */ team?: Team; models: Models | null; onModels?: () => void; onChange: (c: TeamChange) => void;
  /** why the last change was not kept */ refused?: string | null }) {
  const [mine, setMine] = useState<Team | null>(null), [lead, setLead] = useState<Lead>("claude"), [adding, setAdding] = useState<{ name: string; does: string; when: TeamWhen } | null>(null);
  useEffect(() => { setMine(null); }, [team, refused]);
  useEffect(() => { onModels?.(); }, []);
  const t = mine ?? team;
  if (!t) return null;
  const change = (c: TeamChange) => { setMine(changed(t, c)); onChange(c); };
  const add = () => { if (!adding?.name.trim() || !adding.does.trim()) return; onChange({ add: { name: adding.name.trim(), does: adding.does.trim(), when: adding.when } }); setAdding(null); };
  const input = "rounded-md border border-line-strong bg-card px-2 py-1 text-[12.5px] text-ink outline-none focus:border-accent placeholder:text-faint";
  return (
    <Section title={title} part={SUBAGENTS} label={SUBAGENTS} note="Each takes a part of a big job and works on it by itself, in many steps: it reads files, changes them and reports back.">
      <Row title="Who does the work" note={<>{t.auto ? "The model you pick leads. In a big job it plans, builds the base and hands parts to the subagents below; a small one it does alone. New conversations follow this."
        : <>The model you pick does everything itself. For one big job, start your message with <span className="font-mono text-[11.5px] text-ink-2">/build</span>: it then plans, builds the base and hands parts to the subagents below.</>}
        {refused && <span role="status" className="block break-words text-bad">Not saved: {refused}</span>}</>}>
        <Segmented label="Who does the work" value={t.auto ? "auto" : "one"} options={[["one", "One model"], ["auto", "Auto"]]} onChange={(v) => change({ auto: v === "auto" })} />
      </Row>
      <Row title="At most at once" note="More of them finish sooner only where the parts don't depend on each other. In our tests 3 was enough.">
        <Segmented label="At most at once" value={String(t.most)} options={[...new Set(["1", "2", "3", "4", "6", "8", String(t.most)])].sort().map((n) => [n, n] as const)} onChange={(n) => change({ most: Number(n) })} />
      </Row>
      <div className="flex flex-wrap items-center justify-between gap-3 bg-field/40 px-4 py-2 text-[12px] text-muted">Which model does what
        <Segmented label="The lead" value={lead} options={[["claude", "When Claude leads"], ["other", "Other models"]]} onChange={setLead} /></div>
      {t[lead].map((r) => (
        <Row key={lead + r.id} title={r.own ? <span className="inline-flex items-center gap-1">{r.title}<button onClick={() => change({ remove: r.id })} aria-label={`Remove ${r.title}`} title="Remove this role" className="grid size-5 place-items-center rounded text-faint hover:bg-hover hover:text-ink"><X size={12} strokeWidth={1.75} /></button></span> : r.title}
          note={<>{r.does}<Told role={r} models={models} /></>}>
          <div className="flex flex-col items-end gap-1.5"><div className="flex items-center gap-2"><Pick role={r} lead={lead} models={models} onModels={onModels} onPick={(pick) => change({ lead, role: r.id, pick })} /></div>
            {r.when && r.model !== "off" && <When title={r.title} when={r.when} onPick={(when) => change({ role: r.id, when })} className="w-[300px]" />}</div>
        </Row>
      ))}
      {adding ? (
        <form onSubmit={(e) => { e.preventDefault(); add(); }} onKeyDown={(e) => { if (e.key === "Escape") { e.stopPropagation(); setAdding(null); } }} className="flex flex-wrap items-center gap-2 px-4 py-3">
          <input autoFocus aria-label="The role's name" value={adding.name} maxLength={40} onChange={(e) => setAdding({ ...adding, name: e.target.value })} placeholder="Name, such as Tester" className={`${input} w-[170px]`} />
          <input aria-label="What it does" value={adding.does} maxLength={300} onChange={(e) => setAdding({ ...adding, does: e.target.value })} placeholder="What it does, in a sentence the lead reads" className={`${input} min-w-[220px] flex-1`} />
          <When title={adding.name} when={adding.when} onPick={(when) => setAdding({ ...adding, when })} className="w-[250px]" />
          <span className="ml-auto flex items-center gap-2"><button type="button" onClick={() => setAdding(null)} className="rounded px-1.5 text-[12.5px] text-muted hover:text-ink">Cancel</button>
            <button type="submit" disabled={!adding.name.trim() || !adding.does.trim()} className={quietButton}>Add</button></span>
        </form>
      ) : <button onClick={() => setAdding({ name: "", does: "", when: "helps" })} className="block w-full rounded-b-lg px-4 py-2.5 text-left text-[12.5px] text-accent-ink hover:bg-hover">Add a role…</button>}
    </Section>
  );
}

export function demoTeam() {
  const role = (id: string, best: TeamPick, more: Partial<TeamRole> = {}): TeamRole => ({ id, title: id, does: "", suggested: true, own: false, best, effort: "", ...best, ...more });
  const t: Team = { auto: false, most: 3, claude: [role("worker", { model: "same", effort: "low" }), role("cook", SAME, { own: true })], other: [role("worker", SAME), role("cook", SAME, { own: true })] };
  const flash: TeamPick = { model: "deepseek-v4.1-flash", url: "https://x/v1", key_env: "X", name: "DeepSeek V4.1 Flash", via: "X", effort: "high" };
  const picked = changed(t, { lead: "claude", role: "worker", pick: flash }), back = changed(picked, { lead: "claude", role: "worker", pick: null }), gone = changed(t, { remove: "cook" });
  const models = { choices: [{ model: "deepseek-v4.1-flash", provider: "X", price: "0", why_not: null, url: "https://x/v1", key_env: "X", efforts: ["low", "high"] }], rebuild: null } as Models;
  const got = [picked.claude[0].model, picked.claude[0].suggested, picked.other[0].model, back.claude[0].model, back.claude[0].effort, back.claude[0].url ?? "none", back.claude[0].suggested, gone.claude.length + gone.other.length, changed(t, { most: 4 }).most, changed(t, { auto: true }).auto, changed(t, { role: "cook", when: "end" }).other[1].when, changed(t, { role: "cook", when: "end" }).claude[0].when ?? "none",
    nameOf(picked.claude[0]), levelsOf(flash, "claude", models).join("+"), levelsOf(SAME, "other", models).length, levelsOf(OFF, "claude", models).length, rowOf({ ...flash, key_env: "Y" }, models) ? "found" : "not found"].join();
  if (got !== "deepseek-v4.1-flash,false,same,same,low,none,true,2,4,true,end,none,DeepSeek V4.1 Flash,low+high,4,0,not found") throw new Error(`subagent settings: ${got}`);
  console.log("subagent settings ok");
}
