// The core's view (Session::view) turned into what the window draws.
import { browsedSaid, isBrowser } from "./onpage";
import { earlierCount, earlierSaid, isEarlier } from "./earlier";
import { HEARD, heardLong, isHear, PAGE_SOUND, pageSound } from "./hearing";
import { isSee, SEEN, seenOf } from "./seeing";
import { isMake, madeSaid } from "./making";
import { once, start } from "./once";
import { isFree } from "./route";
import { asksHelper, rewritten, shortCommand, shortPath, stripCd } from "./steps";
import type { ModelChoice, Sub, View } from "./tazuna";
import { planName } from "./usage";
import { generated, median, paidTo, pct1, usd, writing, type Call, type Checked, type Lost, type Message, type ToolStep, type Usage } from "./types";

/** Words before a later step that are an aside, not an answer: one short paragraph, no code block, table or list. */
export const interim = (text: string) => { const t = text.trim(); return t.length <= 280 && !/\n\s*\n/.test(t) && !/^\s*(```|\||[-*+]\s|\d+[.)]\s|#)/m.test(t); };

/** A provider's error as its message alone: "provider error in stream: {\"message\":\"[404]: … not found.\", …}"
 * (cut at 300 characters, so not always JSON) is "[404]: … not found.". The terminal reads it the same way (src/ui/mod.rs).
 * A retry's ", trying again in 2s" goes; text from before 0.3.7 had " · " there and before the message. */
export function readableError(text: string): string {
  const m = text.match(/"message"\s*:\s*"((?:[^"\\]|\\.)*)"/);
  const msg = m ? m[1].replace(/\\n/g, " ").replace(/\\(.)/g, "$1") : text.replace(/^[\w ]+ · /, "").replace(/(?:,| ·) trying again in \d+(?:\.\d+)?\s*s$/, "");
  // "[404]: Antigravity upstream error (404): …" says its code twice: the first goes (design review 9; src/ui/mod.rs too);
  // the provider's error codes ("(rate_limit_exceeded, rate_limit_error)") are for the raw reply, and it starts with a
  // capital (design review 14)
  const said = msg.trim().replace(/^\[(\d{3})\]:\s*(?=.*\b\1\b)/, "").replace(/\s*\((?:[a-z]+_[a-z_]+(?:,\s*)?)+\)(?=\)*$)/, "");
  // only an ordinary word ("the provider is…"), never a name or a code ("ssh: …", "gpt-5 is…")
  return /^[a-z]+(?:'t)? /.test(said) ? said.charAt(0).toUpperCase() + said.slice(1) : said;
}

/** An error as its card says it: what went wrong as the heading, the rest under it. "OpenRouter refused the key" and "HTTP 401:
 * Unauthorized"; "Claude is overloaded" and "10 tries failed (HTTP 529, overloaded)". Until review 55 every card was headed
 * "The provider could not answer", the reason in small print. Null for a text with no such start (a tool's own error). */
export function errorSaid(text: string): [string, string] | null {
  const up = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);
  const tries = /^(.+?)(?: \(HTTP \d{3}\b.*?\))?: (\d+ (?:try|tries) failed\b[\s\S]*)$/.exec(text), at = text.search(/: |; |\. (?=[A-Z])| \(HTTP /);
  const head = (tries ? tries[1] : at < 0 ? text : text.slice(0, at)).replace(/\.$/, "");
  if (head.length < 8 || head.length > 90 || head.split(" ").length < (tries || text[at] === " " ? 2 : 3) || /\n|[{}]|^\W/.test(head)) return null;
  const rest = tries ? tries[2] : at < 0 ? "" : text.slice(at).replace(/^(?:: |; |\. | )/, "");
  return [up(head), up(/^\(.*\)\.?$/.test(rest) ? rest.replace(/^\(|\)\.?$/g, "") : rest)];
}

const target = once((input: Record<string, unknown>, cwd?: string): string => {
  for (const k of ["file_path", "command", "pattern", "path", "url", "query", "skill", "description"]) {
    // a command that first goes to the project's folder (or a folder in it) says only what it runs there: every step read
    // `cd "/Users/…/application" && gh pr view …` (design review 6; the whole command is in the step's details). A cd
    // elsewhere stays: "cd /tmp && rm -rf build" is not "rm -rf build" (review of review 14)
    const said = input[k], file = typeof said === "string" && (k === "file_path" || k === "path") ? shortPath(said, cwd) : null;
    const v = file ? file.dir + file.name : typeof said === "string" && k === "command" ? shortCommand(stripCd(said, cwd).cmd, cwd) : said;
    if (typeof v === "string" && v) return v.length > 80 ? `${start(v, 80)}…` : v;
  }
  return "";
});

const VERBS: Record<string, string> = { Read: "Read", read: "Read", Bash: "Ran", bash: "Ran", Grep: "Searched", Glob: "Listed", Edit: "Edited", edit: "Edited", MultiEdit: "Edited", multi_edit: "Edited", Write: "Wrote", write: "Wrote",
    fetch: "Fetched", WebFetch: "Fetched", Skill: "Used skill", WebSearch: "Searched the web", search: "Searched the web", plan: "Planned", TodoWrite: "Planned" };
function verb(name: string, input?: Record<string, unknown> | null): string {
  if (isEarlier(name)) return earlierSaid(input, []).verb;
  if (isBrowser(name)) return browsedSaid(input).verb;
  if (isHear(name)) return HEARD;
  if (isSee(name)) return SEEN;
  if (isMake(name)) return "Made";
  if (asksHelper(name)) return "Asked a subagent";
  const n = name.replace(/^mcp__\w+__/, "");
  return VERBS[n] ?? n;
}

/** Each call with what it called: the tool blocks from its start to the next call's (or the end). */
function calls(v: View): (Call & { block: number })[] {
  const list = v.calls ?? [];
  return list.map((c, i) => {
    const end = list[i + 1]?.block ?? v.blocks.length, counts = new Map<string, number>();
    for (const b of v.blocks.slice(c.block, end)) if (b.kind === "tool") { const w = verb(b.name, b.input).replace(/:$/, ""); counts.set(w, (counts.get(w) ?? 0) + 1); }
    const tools = [...counts].map(([w, n]) => [w === HEARD ? "Listened" : w, n] as const).map(([w, n]) => (n > 1 ? `${w} ×${n}` : w)).join(", ");
    return { block: c.block, tools, fresh: c.fresh, cached: c.cached, out: c.out, cost: c.cost, firstMs: c.first_ms, tps: c.tps, totalMs: c.total_ms, model: c.model, role: c.role, estimate: c.estimate,
      ...(c.lost && { lost: { why: c.lost.why as Lost["why"], idleMs: c.lost.idle_ms } }) };
  });
}

/** The running reply's output tokens so far (design review 13, D1: "↓ 1.2k tokens" on its Working row): the output of the
 * model calls that began after the last finished turn, read from the view alone, so a reply begun out of sight or a side
 * chat drawn again counts the same (not after the last message: one queued during the reply adds a prompt). A subagent's
 * tokens are its whole context, not output: they stay on its own row. */
export const replyOut = (v: View | null | undefined) => {
  const done = (v?.blocks ?? []).reduce((n, b, i) => (b.kind === "done" ? i : n), -1);
  return (v?.calls ?? []).filter((c) => c.block > done).reduce((n, c) => n + c.out, 0);
};

type Done = Extract<View["blocks"][number], { kind: "done" }>;
/** A call's number in its scope and a value of it. */
export type Point = [number, number];

/** The work panel's Stats (the user, 2026-11-25, mockups/v11.html): the calls of this turn or of the whole conversation and
 * what they add up to, from the view alone. This turn is replyOut's: the calls after the last finished turn while a reply
 * runs (or that no finished turn took), else the last finished turn's. Real numbers only: a call without a time to first
 * token, a speed or any input is left out of that series, never 0; a cost or a time not known is null. */
export function stats(v: View, scope: "turn" | "all") {
  const busy = !["Ready", "Done"].includes(v.activity), all = v.calls ?? [];
  const dones = v.blocks.flatMap((b, i) => (b.kind === "done" ? [{ i, b }] : []));
  const last = dones[dones.length - 1]?.i ?? -1, prev = dones[dones.length - 2]?.i ?? -1, after = all.filter((c) => c.block > last);
  const open = scope === "turn" && (busy || after.length > 0);
  const calls = scope === "all" ? all : open ? after : all.filter((c) => c.block > prev && c.block <= last);
  const turns: Done[] = scope === "all" ? dones.map((d) => d.b) : open ? [] : dones.slice(-1).map((d) => d.b);
  const sum = (f: (c: (typeof all)[number]) => number) => calls.reduce((a, c) => a + f(c), 0);
  const input = sum((c) => c.fresh + c.cached), cached = sum((c) => c.cached);
  const series = (f: (c: (typeof all)[number]) => number | null): Point[] => calls.flatMap((c, i) => { const x = f(c); return x == null ? [] : [[i + 1, x] as Point]; });
  const run = (b: Done) => (b.run_cost === undefined ? b.cost : b.run_cost);
  // a plan's own loop without a reference price: the plan, no money, never $0 at API prices (core, the user, 2026-11-25)
  const noRef = (b: Done) => b.plan === true && !!b.provider && !b.price_m;
  // the turn running now, by the receipt's rule: a sum only where every call brings its model (claude's models but Opus
  // carry none, their figure at Opus's prices) and it comes to something; "about" where one is at list prices
  const running = scope === "all" || open ? after : [], runSum = running.reduce((a, c) => a + (c.cost ?? 0), 0);
  const runCost = running.length && running.every((c) => c.model) && runSum > 0 ? runSum : null;
  // how it was paid, from the finished turns themselves (as the receipt has it); one still running says so when it ends, so
  // its money is "so far" (a paid reply after plan turns read "not billed": the review of 2026-11-25)
  const said = turns.length > 0 && turns.every((b) => b.model !== undefined && b.plan != null), plan = said ? turns.filter((b) => b.plan) : [];
  // (a recording listened to and a subagent on a provider's model are paid for on a plan too, by who was paid: `heard`,
  // `helped`; one on the plan is not billed under a paid model either: `free`)
  const add = (of: Done[], f: (b: Done) => number) => of.reduce((a, b) => a + f(b), 0), helpers = (b: Done, onPlan: boolean) => (b.helped ?? []).reduce((a, h) => a + (h[2] === onPlan ? h[1] : 0), 0);
  const ears = add(plan, (b) => (b.heard ?? []).reduce((s, [, n]) => s + n, 0) + helpers(b, false)), free = add(said ? turns.filter((b) => !b.plan) : [], (b) => helpers(b, true));
  const planned = plan.reduce((a, b) => a + (run(b) ?? 0), 0) - ears + free, paid = turns.reduce((a, b) => a + (b.plan ? 0 : run(b) ?? 0), 0) + ears - free;
  const noMoney = said && turns.every(noRef) && runCost == null && !ears;
  // the turn running on a plan, each of its calls (core 0.1.230's `plan`), after finished turns all on a plan: at API prices
  // and not billed as they are, not "so far" (the review of 2026-11-26: "about $0.759 so far" counted up on Claude's plan)
  const planNow = running.length > 0 && running.every((c) => c.plan) && (!turns.length || (said && plan.length === turns.length)) && !ears;
  // this turn: what runs now, or its own when it has ended; the conversation: the core's total, or while a reply runs the
  // finished turns' and that reply's by the same rule
  const done = turns.reduce((a, b) => a + (run(b) ?? 0), 0);
  const cost = noMoney ? null : scope === "turn" ? (open ? runCost : run(turns[0])) ?? null
    : running.length ? (runCost == null ? null : done + runCost) : v.cost;
  const about = turns.some((b) => b.estimate) || running.some((c) => c.estimate);
  // a payee nobody named (a model on this machine, a gateway it cannot name): no word, as the receipt has none
  const payees = [...new Set(turns.map((b) => paidTo({ plan: b.plan, provider: b.provider ?? undefined, providers: b.providers })))];
  const how = noMoney ? "not billed" : cost == null || !said && !running.length ? undefined : planNow ? "at API prices, not\u00a0billed" : running.length ? "so far"
    : plan.length === turns.length && !ears ? "at API prices, not\u00a0billed" : !plan.length && !free
    // nothing to pay (a free model): "free on Mortera", not "paid to Mortera" under $0 (review 18)
    ? (cost === 0 ? (payees.length === 1 && payees[0] ? `free on ${payees[0]}` : "free") : payees.every(Boolean) ? (payees.length === 1 ? `paid to ${payees[0]}` : "paid") : undefined)
    : `${planned > 0 ? `${usd(planned)} ` : ""}not\u00a0billed + ${usd(paid)} paid`;
  // the finished turns' own time (the receipt line's), and the running one's calls so far
  const secs = turns.reduce((a, b) => a + b.secs, 0) + (scope === "all" || open ? after : []).reduce((a, c) => a + (c.total_ms ?? 0) / 1000, 0);
  // on a plan alone (every finished turn says so), and the plans' providers (none: the claude CLI's, "Claude plan")
  const planOnly = said && plan.length === turns.length && !ears, plans = [...new Set([...plan.map((b) => b.provider ?? null), ...(planNow ? running.map((c) => c.provider ?? null) : [])])];
  // a finished reply with output but no writing speed says why, never a blank (the user, 2026-11-30): the core times a call
  // only from 20 tokens, 5 streamed pieces and half a second after its first token, and one handed over at once (claude's
  // short replies) has no first token either
  const out = sum((c) => c.out), tps = writing(calls);
  // the reply's biggest call says which (a 2-token hand-off call timed, then Mortera's Claude handed 418 and 794 tokens over
  // in 0.2 s each after 4-6 s of nothing: "sent all at once", "arrived at once" until review 16 read as jargon, 2026-11-30); a burst also gets the rate over the calls' whole
  // time, the wait included, said as such
  const main = calls.reduce<(typeof calls)[number] | undefined>((a, c) => (!a || c.out > a.out ? c : a), undefined);
  const ms = sum((c) => c.total_ms ?? 0), overall = ms > 0 ? (out * 1000) / ms : null;
  const untimed = !busy && !open && main && out > 0 && tps == null
    ? (main.first_ms != null ? "too short to measure speed" : overall != null ? `sent all at once, ${overall < 1 ? "<1" : Math.round(overall)}\u00a0t/s\u00a0overall` : "sent all at once") : undefined;
  return { busy, open, calls: calls.length, input, cached, hit: input ? (100 * cached) / input : null, out, tps, untimed, cost, about, how, secs, noMoney, planOnly, planNow, plans, done,
    ttft: series((c) => (c.first_ms == null ? null : c.first_ms / 1000)), speed: series((c) => c.tps || null),
    hits: series((c) => (c.fresh + c.cached ? (100 * c.cached) / (c.fresh + c.cached) : null)) };
}

/** The running reply has steps, so its fold says it is working and the line under the transcript does not: a reply with
 * no done yet and steps, never the part of a turn above a "Context compacted" divider or above a message claude took in
 * during a reply it began by itself (`cut`: done, its fold not live).
 * Counting that part hid the Working row of every later reply in a conversation that once compacted mid-turn: a /compact
 * there showed nothing but Stop for a minute (the user, 2026-12-01). */
export const foldWorks = (messages: Message[], busy: boolean) => busy && messages.some((m) => m.role === "agent" && !m.meta && !m.cut && (m.tools?.length ?? 0) > 0);

/** One of tazuna's own checks, as every place in the window says it. */
export function checkedOf(b: Extract<View["blocks"][number], { kind: "verify" }>): Checked {
  const why = b.cannot_run ? "Checks can't run here, not verified" : b.timed_out ? `Checks stopped after ${Math.max(1, Math.round(b.secs / 60))} min, not verified` : b.no_tests ? "No tests found" : undefined;
  const state = b.stopped ? "stopped" : why ? "none" : b.ok == null ? "running" : b.ok ? "passed" : "failed", w = b.whole;
  return { cmd: b.cmd, state, why, secs: b.secs, output: state === "failed" && b.output?.trim() ? b.output : undefined,
    whole: w ? { fixes: w.fixes, cost: w.cost, plan: w.plan, secs: w.secs, estimate: w.estimate, basis: w.basis ?? undefined } : undefined };
}
/** The last message's checks failed, and nothing fixed them. */
export function checksFail(v: View): boolean {
  for (let k = v.blocks.length - 1; k >= 0; k--) { const b = v.blocks[k]; if (b.kind === "verify") return checkedOf(b).state === "failed"; if (went(b)) return false; }
  return false;
}

/** A message that went: a prompt the core has started, not one it still holds (`queued`, core 0.1.228: held while a reply
 * or its checks run, at the end of the view until it starts). Only these open a turn, name a conversation or count. */
export const went = (b: View["blocks"][number]): b is Extract<View["blocks"][number], { kind: "prompt" }> => b.kind === "prompt" && !b.queued;
/** How many messages went in a view. */
export const promptsIn = (v: View | null | undefined) => (v?.blocks ?? []).filter(went).length;
/** The pill's subagents (mockups/v15.html, B): those started since your last message (a refused one, its words back in the
 * box, is none), and any still running, whenever it started: one from an earlier message had no sign once the next went
 * (the user, 2026-11-20). */
export const batchOf = (v: View | null | undefined, refused: ReadonlyMap<number, string> = new Map()) => {
  const gone = orphans(v, refused), last = (v?.blocks ?? []).reduce((at, b, k) => (went(b) && !gone.has(k) ? k : at), -1);
  return (v?.subagents ?? []).filter((s) => s.block > last || s.status === "running");
};

/** Nothing is at work in it: no reply, and no message held until the plan has room again. */
export const atRest = (v: Pick<View, "activity" | "paused">) => ["Ready", "Done"].includes(v.activity) && !v.paused;

/** A running reply's clock: when it began and how long questions held it (the time a question waited for you is no work:
 * "Worked 14 s" for a 2 s turn after an approval, design review 14). Kept from every view of its conversation, on screen
 * or not; a new message or the reply's end (a Retry is a new reply) starts it again. The live count is now - start - paused. */
export type Clock = { turn: number; start: number; paused: number; at?: number };
export function clockOf(c: Clock | undefined, v: View, now: number): Clock | undefined {
  if (["Ready", "Done"].includes(v.activity)) return undefined;
  // (a pause for the plan is no work either)
  const turn = promptsIn(v), k: Clock = c?.turn === turn ? { ...c } : { turn, start: now, paused: 0 }, held = !!v.asking || !!v.paused;
  if (held && k.at == null) k.at = now;
  else if (!held && k.at != null) { k.paused += now - k.at; k.at = undefined; }
  return k;
}

/** The prompts shown before the core refused them (the router's check, then the refusal) whose words are what went back
 * into the box: left out with their refusal, so a send again does not show it twice (`refused` as messages() has it). The
 * prompt is the nearest before the refusal past notices that are no error (a mode picked during the router's check). */
export function orphans(v: View | null | undefined, refused: ReadonlyMap<number, string>): Set<number> {
  const out = new Set<number>(), blocks = v?.blocks ?? [];
  for (const [k, back] of refused) {
    let i = k - 1;
    while (i >= 0 && ((blocks[i].kind === "notice" && !(blocks[i] as { error: boolean }).error) || (blocks[i].kind === "prompt" && (blocks[i] as { queued?: boolean }).queued))) i--;
    const p = blocks[i];
    if (back.trim() && p && went(p) && p.text.trim() === back.trim()) out.add(i);
  }
  return out;
}

/** The prompts messages() shows: the conversation's title, whether it is saved or empty, read from these. */
export const asked = (v: View | null | undefined, refused: ReadonlyMap<number, string> = new Map()) => {
  const gone = orphans(v, refused);
  return (v?.blocks ?? []).flatMap((b, k) => (went(b) && !gone.has(k) ? [b.text] : []));
};

/** Where messages() stands between two replies' parts, no message open: the blocks behind it and the messages made of them,
 * and what it goes on with from there. */
type Mark = { at: number; out: number; taken: number; ask: string; lastError: string; open: boolean; turnAt: number; found: string[] };
/** The last messages of each conversation (by its first block) and the mark they are kept up to: a running reply sends up to 20
 * views a second, each the one before and a few words more, and the whole conversation was made anew for each, however long
 * (review 55). Kept only where all that went into them is the same; what is kept is the same object, so its row is not drawn
 * again either. */
const before = new WeakMap<object, { blocks: View["blocks"]; calls: View["calls"]; subs: Sub[]; rest: string; mark: Mark; out: Message[] }>();

/** `refused` (App's alone): the error notices of sends the core refused whose words went back into the box, each with
 * those words as the box sent them ("" not known); a side chat or a subagent keeps every error a row */
export function messages(v: View, refused: ReadonlyMap<number, string> = new Map()): Message[] {
  const gone = orphans(v, refused), subs = v.subagents ?? [], rest = JSON.stringify([v.cwd, v.profile, !!v.asking, v.edit_points, v.changes, [...refused], [...gone]]);
  const had = v.blocks.length ? before.get(v.blocks[0]) : undefined;
  // (a call's price can come once its reply is over: the calls are compared too)
  const kept = had && had.rest === rest && had.mark.at <= v.blocks.length && had.subs.length === subs.length && sameUpTo(had.subs, subs, subs.length) && sameUpTo(had.calls ?? [], v.calls ?? [], had.mark.taken)
    && sameUpTo(had.blocks, v.blocks, had.mark.at) ? had : undefined;
  // (a check's result can come for a reply that is kept: then all of it anew)
  const again = () => { before.delete(v.blocks[0]); return messages(v, refused); };
  const out: Message[] = kept ? kept.out.slice(0, kept.mark.out) : [];
  // the calls not yet given to a reply: each done block takes those that began before it
  let taken = kept?.mark.taken ?? 0, left: ReturnType<typeof calls> | null = null;
  const pending = () => (left ??= calls(v).slice(taken));
  let agent: Extract<Message, { role: "agent" }> | null = null, ask = kept?.mark.ask ?? "";
  // the last error a reply met (an error notice, or a provider's retry): what a failed or stopped reply shows
  let lastError = kept?.mark.lastError ?? "";
  // a reply to a message of yours runs: no done yet
  let open = kept?.mark.open ?? false;
  const edits = new Map((v.edit_points ?? []).map((e) => [e.block, e]));
  let at = 0;
  // where the turn now drawn began (its message, or claude going on by itself): the "N subagents ended" divider's from
  let turnAt = kept?.mark.turnAt ?? -1;
  // a message stands where claude took it: one sent during a reply waits as `queued` until then, and claude may take it in at
  // the reply's next step. Held here until that reply's done, it was drawn under its own answer, and each message after it
  // under its own too (the user, 2026-12-24)
  const prompt = (text: string) => {
    // taken in during a reply: one done for both, which goes to the part below, so the part above is done with it. Left open
    // it counted as running for good, and hid the Working row of every later reply: 4 minutes of waiting for Claude showed
    // nothing at all (the user, 2026-12-24)
    if (agent && !agent.meta) agent.cut = true;
    // (no Edit on one taken in during the reply to another: the turn's files go back to before both)
    out.push({ role: "user", text, edit: open ? undefined : edits.get(at) }); agent = null; ask = text; open = true; lastError = ""; turnAt = at;
  };
  // the subagents by the calls that started them (core subagents.rs); claude going on by itself after background ones ended
  // (no message of yours between): a quiet divider before it, "2 subagents ended" (mockups/v15.html, E)
  // (those that ended since the turn before began, each counted once: one that ends during a later reply and wakes claude
  // after it is counted there)
  const byCall = new Map(subs.flatMap((x) => x.calls.map((c) => [c, x] as const))), counted = new Set<string>();
  const current = () => {
    if (!agent && out[out.length - 1]?.role === "agent") {
      const ended = subs.filter((x) => x.background && !counted.has(x.id) && x.ended_block != null && x.ended_block > turnAt && x.ended_block <= at);
      ended.forEach((x) => counted.add(x.id));
      if (ended.length) out.push({ role: "notice", text: `${ended.length} subagent${ended.length === 1 ? "" : "s"} ended` });
      turnAt = at;
    }
    return (agent ??= (out.push({ role: "agent", prose: [], tools: [] }), out[out.length - 1] as Extract<Message, { role: "agent" }>));
  };
  // words the model wrote before a later step are no answer: they go into the fold, in their place among the steps, as a
  // quiet line ("I'll look at the folder first." showed under the finished fold as if said at the end, design review 12).
  // Longer ones (more than a paragraph of ~280 characters, or with a code block, table or list) fold only once the reply
  // has an answer of its own after its last step (below the loop); until then, or with only a short one after them, they
  // are the answer: a long answer and then a to-do step folded the whole answer away, and Copy took only the "Done." after
  // it. Kept in the answer always, a model's working notes ("Wait — grep returned 1 … No problem.") read as its answer
  // (the user, 2026-12-05)
  const early = new Map<Extract<Message, { role: "agent" }>, ToolStep[]>();
  const step = (t: ToolStep) => {
    const a = current();
    delete a.retrying; delete a.retryAt;
    for (const text of a.prose) {
      const said: ToolStep = { kind: "said", verb: "", target: "", secs: 0, ok: true, text };
      a.tools!.push(said);
      if (!interim(text)) early.set(a, [...(early.get(a) ?? []), said]);
    }
    a.prose = [];
    a.tools!.push(t);
  };
  const changeAt = new Map((v.changes ?? []).map((c) => [c.at_block, c]));
  // what looks at earlier conversations gave, the latest first: a later one reads a conversation they named
  const found: string[] = [...(kept?.mark.found ?? [])];
  let mark: Mark | null = null;
  // (the subagents counted so far need no keeping: they ended before `turnAt`)
  const standsAt = (k: number): Mark => ({ at: k, out: out.length, taken, ask, lastError, open, turnAt, found: [...found] });
  for (let k = kept?.mark.at ?? 0; k < v.blocks.length; k++) {
    const b = v.blocks[k];
    at = k;
    if (!agent) mark = standsAt(k);
    // (one the core still holds is drawn last; a refused one's words are back in the box)
    if (b.kind === "prompt") { if (!b.queued && !gone.has(k)) prompt(b.text); }
    // the summary that went in front of the message just before it: its card, under that message
    else if (b.kind === "earlier") {
      const i = lastOf(out, "user"), u = out[i];
      if (kept && i < kept.mark.out) return again();
      if (u?.role === "user") { if (b.chats?.length) u.named = { chats: b.chats.map((c) => c.handle), text: b.text, tokens: b.tokens }; else u.earlier = { title: b.title, text: b.text, tokens: b.tokens }; mark = null; }
    }
    // the router answered it as a chat (app server, 0.1.127's router): the reply carries the tag and the ask, for "send to agent"
    else if (b.kind === "notice" && b.text.startsWith("answered as a chat")) { Object.assign(current(), { routedChat: true, ask }); }
    // the agent answered in a chat's place (the chat replied [[agent]], or you sent it there)
    else if (b.kind === "notice" && b.text.startsWith("answered by the agent")) { current().handedOff = b.text.replace(/^answered by the agent:?\s*/, ""); }
    // a saved conversation shown but not continued (its model cannot run here now): said under it, in words (design
    // review 9: it opened empty under a red "/model to the model it used first")
    else if (b.kind === "notice" && !b.error && b.text.startsWith("This conversation ran on ")) { (current().info ??= []).push(b.text); }
    // a model switch that went on in a new session (core C5): a quiet divider, the conversation above it stays
    else if (b.kind === "notice" && !b.error && /^─+\s*continued on /.test(b.text)) out.push({ role: "notice", text: b.text.replace(/^[─\s]+|[─\s]+$/g, "") });
    // the context compacted (claude's /compact or its own, the own loop's since 2026-11-27): the same divider where it
    // happened; a turn that goes on after it does so in a block below it (its steps, notes and answer above it read as if
    // they came first), the part above done
    // what this conversation did in the terminal or another window meanwhile (the core's continuity.rs)
    else if (b.kind === "notice" && !b.error && /^The last (\d+ messages|message) came in from another window$|^This conversation is at work in another window/.test(b.text)) out.push({ role: "notice", text: b.text });
    // "Edit from here" with files: the ones it left, with someone else's work in them by now (core 0.20.1)
    // a pause the core kept Claude's cache through (session.rs `kept_warm`), or could not
    else if (b.kind === "notice" && !b.error && b.text.startsWith("Claude's cache ")) out.push({ role: "notice", text: b.text });
    else if (b.kind === "notice" && !b.error && b.text.startsWith("not put back, changed since ")) out.push({ role: "notice", text: `N${b.text.slice(1)}` });
    else if (b.kind === "notice" && !b.error && /^─+\s*context compacted/.test(b.text)) {
      // (set in `current`, a closure: the narrowing here does not see it)
      const was = agent as Extract<Message, { role: "agent" }> | null;
      if (was) was.cut = true;
      out.push({ role: "notice", text: "Context compacted" });
      agent = null;
    }
    // the own loop's auto-compaction gone off for the conversation: a quiet line under the turn, no error
    else if (b.kind === "notice" && !b.error && b.text.startsWith("Auto-compact off")) { (current().info ??= []).push(b.text); }
    // an attachment that did not go as one, and why (the terminal said so, the window did not: review 46)
    else if (b.kind === "notice" && !b.error && b.text.includes("went as its path, not as an image")) { (current().info ??= []).push(b.text); }
    else if (b.kind === "text") {
      // the check the pass note asked for, then the answer: the check a quiet line in the fold (review 16)
      if (b.check?.trim()) current().tools!.push({ kind: "said", verb: "", target: "", secs: 0, ok: true, text: b.check });
      if (b.text.trim()) { current().prose.push(b.text); delete current().retrying; delete current().retryAt; }
    }
    // ToolSearch is Claude Code loading a deferred tool before using it ("select:mcp__lean__bash"): plumbing, not a step
    // (it showed in every hand-off and added "used 1 other tool" to the summary; real window, 2026-11-22)
    else if (b.kind === "tool" && b.name === "ToolSearch") { /* nothing */ }
    else if (b.kind === "tool") {
      const t: ToolStep = { kind: "tool", id: b.id, name: b.name, verb: verb(b.name, b.input), target: b.input ? target(b.input, v.cwd) : "", secs: b.secs ?? 0, ok: !b.error && !b.tests?.[1],
        running: b.running, since: b.since, stopped: b.stopped, declined: b.declined, refused: b.refused, unclear: b.unclear, input: b.input, result: b.declined && !b.refused ? undefined : b.result ?? undefined,
        waiting: !!(b.running && v.asking), paused: !!(b.running && v.paused), cwd: v.cwd, sub: byCall.get(b.id), tests: b.tests };
      if (isBrowser(b.name)) { const { verb: did, target: to, detail } = browsedSaid(b.input, b.result); t.verb = did; t.target = to; t.detail = detail; }
      // what a model for the job made: a card of its own over the answer, and its step in the fold
      if (b.made) {
        const s = madeSaid(b.made); [t.verb, t.target, t.detail] = [s.verb, s.target, s.detail]; (current().made ??= []).push({ id: b.id, m: b.made });
        // (asked for at the box: no step of a reply, the card is all there is)
        if (b.made.own) continue;
      }
      // (the number of its step in the plan is for the plan, which shows who is at it)
      if (asksHelper(b.name)) t.target = t.target.replace(/^\d{1,2}(?:[:)]\s*|\.\s+)(?=\S)/, "");
      if (isHear(b.name)) { if (pageSound(b.input?.path)) t.target = PAGE_SOUND; if (b.result && !b.error) t.detail = heardLong(b.result); }
      if (isSee(b.name) && b.result && !b.error) t.detail = seenOf(b.result).cost;
      // a look at earlier conversations: the words searched for and how many it found, one read by its title
      if (isEarlier(b.name)) {
        const { target: to, detail } = earlierSaid(b.input, found);
        t.target = to; t.detail = detail;
        if (b.result && !b.error) { t.detail ??= earlierCount(b.result, !!b.input?.conversation); found.unshift(b.result); }
      }
      step(t);
      // one in the background has a row under the answer too, in a card of its own (it outlives the fold)
      if (t.sub?.background && t.sub.calls[0] === b.id) (current().subs ??= []).push(t.sub);
    }
    else if (b.kind === "thinking") {
      const tok = b.tokens >= 1000 ? `${(b.tokens / 1000).toFixed(1)}k` : `${b.tokens}`;
      step({ kind: "thinking", verb: b.live ? "Thinking" : "Thought", target: "", detail: b.tokens ? `~${tok} tokens` : undefined,
        secs: 0, ok: true, running: b.live, text: b.text });
    }
    // the user's own pictures, asked for at the box: no reply, so no receipt (what they cost is on their card)
    else if (b.kind === "done" && b.made) { current().cut = true; agent = null; open = false; }
    else if (b.kind === "done") {
      // the reply's own cost and tokens (the totals so far were shown under every answer until desktop 0.1.80); a cost the
      // core says it cannot tell (null) stays unknown, only a core before 0.1.183 sends the totals alone
      const u = b.run_usage ?? b.usage, total = u.input + u.cache_write + u.cache_read + u.output, read = u.input + u.cache_write + u.cache_read;
      // a call belongs to the first done block from where it began (`block`: the blocks there were then): a call that
      // added no block began at the done's own place, and went under the next reply
      let n = 0;
      while (n < pending().length && pending()[n].block <= k) n++;
      const mine = pending().splice(0, n).map(({ block: _, ...c }) => c), unknown = mine.filter((c) => c.cost == null).length;
      // a turn that compacted the conversation: all it did (a /compact: no words, no steps), or beside its work
      const worked = current().prose.length > 0 || (current().tools ?? []).some((t) => t.kind !== "thinking");
      current().meta = { cost: b.run_cost === undefined ? b.cost : b.run_cost, tokens: total, in: read, cached: u.cache_read, out: u.output, cachedPct: read ? pct1(u.cache_read, read) : undefined, secs: b.secs, endedAt: b.ended_at,
        calls: mine.length ? mine : undefined,
        // how the turn was paid comes from the turn itself or not at all (the conversation's model of now said "not billed"
        // under answers a provider had billed, design review 11); a `plan` not sent is not known, not false
        billing: b.model === undefined ? undefined : { plan: b.plan ?? undefined, provider: b.provider ?? undefined, perM: b.price_m ?? undefined, providers: b.providers },
        subCalls: b.sub_calls, estimate: b.estimate, basis: b.basis, uncounted: b.uncounted, heard: b.heard, helped: b.helped, unknownCalls: unknown || undefined, compaction: b.compaction ? (worked ? "also" : "only") : undefined };
      // a reply that ended without its answer says why, where a provider's error before it said (until desktop 0.1.74 the
      // error was its raw JSON, as the answer's text, and a failed reply ended with nothing)
      if (!b.ok || b.stopped) {
        // (stopped while it waited for the next try: there is none)
        const f = current().failure = { text: lastError ? readableError(b.stopped ? lastError.replace(/(\d+ (?:try|tries) failed), trying again/, "$1") : lastError) : b.stopped ? "" : "It ended before its answer was done.", cut: !lastError && !b.stopped, raw: lastError, stopped: b.stopped, ask,
          need: b.need, provider: b.provider ?? (b.model?.startsWith("claude-") ? "Claude" : undefined), model: b.model,
          retrying: b.stopped && !!current().retrying };
        // an answer that only repeats its error is said once, in the error card ("Not logged in · Please run /login" twice)
        current().prose = current().prose.filter((p) => !(f.text && [f.text, f.raw].some((e) => e.trim() === p.trim())));
      }
      else if (b.routed_chat && current().handedOff == null) Object.assign(current(), { routedChat: true, ask });
      // a plain chat's own answer can go to the agent too
      else if (v.profile === "chat" && current().handedOff == null) Object.assign(current(), { chat: true, ask });
      // a reply that answered and then took one more step (a last to-do list) has its last words as its answer, not none
      const a = current(), said = a.tools!.map((t) => t.kind).lastIndexOf("said");
      if (b.ok && !b.stopped && !a.prose.length && said >= 0) a.prose.push(a.tools!.splice(said, 1)[0].text!);
      delete current().retrying; delete current().retryAt; delete current().tries; delete current().of;
      const c = changeAt.get(k);
      if (c) {
        const change = current().change = { turn: c.turn, files: c.files, undone: c.undone, canUndo: c.can_undo, canRedo: !!c.can_redo, key: `${c.at_block}:${c.turn}:${JSON.stringify(c.files)}` };
        // its done steps know it too: an edit's lines are numbered from the turn's diff (components/Step.tsx), not a piece a
        // later step may have rewritten (one failed or declined changed nothing; a stopped one may have)
        const tools = current().tools ?? [], changed = (t: ToolStep) => t.kind === "tool" && !t.declined && (t.ok || !!t.stopped);
        tools.forEach((t, i) => {
          if (t.kind !== "tool" || !t.ok || t.declined || t.stopped) return;
          t.change = change;
          t.unsure = rewritten({ name: t.name, input: t.input }, tools.slice(i + 1).filter(changed).map((l) => ({ name: l.name, input: l.input })), v.cwd);
        });
      }
      agent = null;
      open = false;
      taken += n;
    }
    // tazuna's check of the reply that just ended, and whether its failure went back (the reply under it is the fix)
    else if (b.kind === "verify" || (b.kind === "notice" && b.text.startsWith("↻ sent the fail"))) {
      const i = lastOf(out, "agent"), last = out[i] as Extract<Message, { role: "agent" }> | undefined;
      if (kept && i < kept.mark.out) return again();
      if (last && b.kind === "verify") last.checked = checkedOf(b);
      else if (last?.checked) last.checked.sentBack = true;
    }
    // a call tried again (the core's retry notice): said while the reply runs, in its place; once the reply ends it goes
    // (past it, or into the error card). In a plain chat it showed only once the reply had failed, 55 s later
    else if (b.kind === "notice" && !b.error && /: \d+ (?:try|tries) failed/.test(b.text)) { lastError = b.text; Object.assign(current(), { retrying: b.text, retryAt: b.retry_at, tries: b.tries, of: b.of }); }
    else if (b.kind === "notice" && (b.error || /provider error|HTTP \d{3}/.test(b.text))) {
      // a send the core refused, its words back in the box (`refused`): said beside the box until a message goes
      // (`standing`), not a row; they piled up at the top with nothing of what was sent (design review 13). Its message,
      // shown before the refusal, is left out too (`orphans`). Every other error stays a row (a run that could not start
      // and gave nothing back, a command's reply)
      if (!refused.has(k)) {
        lastError = b.text;
        // an error the reply went on past (a tool server that failed to start) stays in sight, in words; a provider's retry
        // shows only if the reply then fails
        if (b.error) (current().notes ??= []).push(b.text);
      }
      // the message could not start (claude not found): its turn is over
      if (b.ended) open = false;
    }
  }
  // the longer words before a step back in the answer where no answer of its own came after the last step (`step`)
  for (const [a, said] of early) {
    if (a.prose.some((t) => !interim(t))) continue;
    const back = said.filter((s) => a.tools!.includes(s));
    a.tools = a.tools!.filter((t) => !back.includes(t));
    a.prose = [...back.map((s) => s.text!), ...a.prose];
  }
  if (!agent) mark = standsAt(v.blocks.length);
  if (mark?.at) before.set(v.blocks[0], { blocks: v.blocks, calls: v.calls, subs, rest, mark, out });
  for (const text of queued(v)) out.push({ role: "user", text, queued: true });
  return out;
}
const lastOf = (out: Message[], role: Message["role"]) => { let i = out.length - 1; while (i >= 0 && out[i].role !== role) i--; return i; };
const sameUpTo = <T,>(a: T[], b: T[], n: number) => { for (let i = 0; i < n; i++) if (a[i] !== b[i]) return false; return true; };

/** A check: what messages() goes on from is what it would have made anew, part by part and whatever comes late, and a
 * message handed out is never changed in place (its row would not be drawn again). */
export function demoKept() {
  const usage = { input: 1, cache_write: 1, cache_read: 1, output: 1 }, base = { profile: "repo", cwd: "/p", activity: "Writing", usage, calls: [] } as unknown as View, was = new WeakMap<Message, string>();
  // each of the views in turn, the next one of the same parts
  const go = (what: string, ...views: ({ blocks: object[]; refused?: [number, string][] } & Record<string, unknown>)[]) => views.map(({ refused, ...v }, n) => {
    const full = { ...base, ...v } as unknown as View, map = new Map(refused), got = messages(full, map), anew = JSON.stringify(messages(structuredClone(full), map));
    if (JSON.stringify(got) !== anew) throw new Error(`kept (${what} ${n}): ${JSON.stringify(got)}\n  anew: ${anew}`);
    for (const m of got) { const said = JSON.stringify(m); if ((was.get(m) ?? said) !== said) throw new Error(`kept (${what} ${n}): changed in place: ${was.get(m)} is ${said}`); was.set(m, said); }
    return got;
  });
  const prompt = (text: string, queued?: boolean) => ({ kind: "prompt", text, queued }), text = (t: string, live = false) => ({ kind: "text", text: t, live }), note = (t: string, error = false) => ({ kind: "notice", text: t, error });
  const tool = (id: string, more: object = {}) => ({ kind: "tool", id, name: "Agent", input: { description: id }, result: "ok", error: false, running: false, ...more }), done = { kind: "done", ok: true, secs: 1, turns: 1, cost: 1, usage, stopped: false };
  const checked = { kind: "verify", cmd: "test", ok: false, secs: 1 }, earlier = { kind: "earlier", id: "x", title: "E", text: "s", tokens: 1 }, packed = note("── context compacted: earlier turns are now a summary ──");
  // a conversation as it grows, and its last answer word by word
  const all = [prompt("a"), text("I look first."), tool("1"), packed, tool("2"), text("Done."), done, checked, note("↻ sent the failure back"), text("Fixed."), done, prompt("b"), earlier, tool("3"), text("Yes."), done, prompt("c")];
  const calls = [0, 2, 4, 9, 13].map((block) => ({ block, fresh: 1, cached: 1, out: 1, cost: null })), upTo = (k: number) => ({ blocks: all.slice(0, k), calls: calls.filter((c) => c.block < k) }), v = upTo(all.length);
  go("growing", ...all.map((_, k) => upTo(k + 1)));
  const [one, two] = go("words", { ...v, blocks: [...all, text("So", true)] }, { ...v, blocks: [...all, text("So it", true)] });
  // (the point of it: what is over is the same object, so nothing of it is worked out or drawn again)
  if (one.length !== two.length || one.slice(0, -1).some((m, i) => m !== two[i]) || one.at(-1) === two.at(-1)) throw new Error("kept: a finished message was made anew");
  // back to a message, and a summary come in the middle of a reply and gone again
  go("back", v, upTo(14), upTo(12), upTo(9), upTo(8), upTo(3)); go("summary", { blocks: [all[0], all[1], earlier] }, { blocks: [all[0], all[1]] });
  // what comes late, each alone: a price, a change and its undo, a message's Edit, a question while a step runs, a chat, a folder
  const change = { turn: 0, at_block: 6, undone: false, can_undo: true, files: [] }, sub = { id: "s", calls: ["1"], background: true, status: "running", block: 3, ended_block: null };
  go("price", v, { ...v, calls: calls.map((c, i) => (i ? c : { ...c, cost: 2 })) }); go("change", v, { ...v, changes: [change] }, { ...v, changes: [{ ...change, undone: true }] });
  go("Edit", v, { ...v, edit_points: [{ cp: 0, block: 0 }] }); go("Edit of the next", { blocks: [all[0]], edit_points: [{ cp: 0, block: 1 }] }, { blocks: [all[0], prompt("b")], edit_points: [{ cp: 0, block: 1 }] });
  const runs = [all[0], tool("1", { running: true }), done, prompt("b")];
  go("question", { blocks: runs }, { blocks: runs, asking: { id: "q" } }); go("chat", v, { ...v, profile: "chat" }); go("folder", v, { ...v, cwd: "/q" });
  // a subagent that ends after its reply, and what claude goes on with by itself then
  const wakes = [all[0], tool("1"), done], woke = [...wakes, text("It says"), done], subagents = [{ ...sub, status: "done", ended_block: 3 }];
  go("subagent", { blocks: wakes, subagents: [sub] }, { blocks: wakes, subagents }, { blocks: woke, subagents }, { blocks: [...woke, text("And"), done], subagents });
  // what a reply takes from before it: its message, an error, an earlier conversation's title
  const failed = { ...done, ok: false }, look = (input: object, result: string) => tool("e", { name: "mcp__tazuna_history__earlier", input, result }), found = look({ query: "x" }, "1 conversation, latest first.\n[k3f9a] “fix the login” (yesterday 14:02, 3 messages)");
  go("ask", { blocks: [all[0]] }, { blocks: [all[0], failed] }); const err = [all[0], note("provider error HTTP 500")]; go("error", { blocks: err }, { blocks: [...err, failed] });
  go("title", { blocks: [all[0], found, done] }, { blocks: [all[0], found, done, look({ conversation: "k3f9a" }, "x")] });
  // sends the core refused: their words, known or not, and which message they were
  const sent = [prompt("a"), note("This conversation ran on X"), note("Not now", true)], more = [...sent, prompt("b")];
  go("refused", { blocks: sent, refused: [[2, "a"]] }, { blocks: [sent[0], text("Yes."), sent[2]], refused: [[2, "a"]] }); go("a row again", { blocks: more, refused: [[2, ""]] }, { blocks: more });
}

/** The error shown beside the box: the last refused send's (`refused`, as messages() has it), until a message goes; a
 * change of mode or of model, or any other notice, leaves it. */
export function standing(v: View, refused: ReadonlyMap<number, string> = new Map()): string | undefined {
  const k = standingAt(v, refused);
  return k < 0 ? undefined : (v.blocks[k] as { text: string }).text;
}
/** Where that error is in the view (-1: none): App keeps the model it was refused on, and a change of model leaves it. */
export function standingAt(v: View, refused: ReadonlyMap<number, string> = new Map()): number {
  let error = -1;
  for (const [k, b] of v.blocks.entries()) {
    if (went(b)) error = -1;
    else if (b.kind === "notice" && refused.has(k)) error = k;
  }
  return error;
}

/** A check of the receipt's data: `npx tsx -e 'import("./src/lib/fromView.ts").then(m => m.demoView())'`. A field the core
 * does not send, or sends as null, is not known: never false, never $0. */
export function demoView() {
  const u = { input: 1000, cache_write: 0, cache_read: 0, output: 10 }, call = (block: number, cost: number | null) => ({ block, fresh: 1000, cached: 0, out: 10, cost, first_ms: null, tps: null, total_ms: null, model: "claude-sonnet-5-5" });
  const v = { blocks: [{ kind: "prompt", text: "a" }, { kind: "done", ok: false, secs: 3, turns: 1, cost: 0, usage: u, stopped: true, run_cost: null, run_usage: u, estimate: true, model: "claude-sonnet-5-5", provider: null, price_m: null },
    { kind: "prompt", text: "b" }, { kind: "done", ok: true, secs: 2, turns: 1, cost: 0.1, usage: u, stopped: false, run_cost: 0.1, run_usage: u, model: "glm-5.3", plan: false, provider: "SubRouter", price_m: [1, 0.1, 2], uncounted: 2 },
    { kind: "prompt", text: "c" }, { kind: "done", ok: true, secs: 1, turns: 1, cost: 0.2, usage: u, stopped: false }],
    calls: [call(1, null), call(3, 0.1)], model: "", effort: "", cwd: "", profile: "", mode: "", activity: "Done", cost: 0.1, usage: u, turns: 2, context: 0 } as View;
  const m = messages(v).flatMap((x) => (x.role === "agent" && x.meta ? [x.meta] : []));
  const ok = m.length === 3 && m[0].cost === null && m[0].estimate === true && m[0].billing?.plan === undefined && m[0].unknownCalls === 1 && m[0].calls?.length === 1
    && m[1].cost === 0.1 && m[1].billing?.plan === false && m[1].uncounted === 2 && m[1].calls?.[0].cost === 0.1 && m[1].cached === 0
    && m[2].cost === 0.2 && m[2].billing === undefined;
  if (!ok) throw new Error(`view: ${JSON.stringify(m)}`);
  // tazuna's checks stand on the reply they checked: the first failed and went back, the second passed and carries the sum
  const check = (ok: boolean | null, more = {}) => ({ kind: "verify", cmd: "cargo test", ok, secs: 1.5, output: ok === false ? "FAILED" : "", ...more }), end = { kind: "done", ok: true, secs: 1, turns: 1, cost: 0.1, usage: u, stopped: false };
  const twice = { ...v, calls: [], blocks: [{ kind: "prompt", text: "fix" }, end, check(false), { kind: "notice", text: "↻ sent the failure back to be fixed (round 1 of 2)", error: false }, end,
    check(true, { whole: { fixes: 1, cost: 0.2, plan: false, secs: 5, estimate: false } })] } as View;
  const told = messages(twice).flatMap((x) => (x.role === "agent" ? [`${x.checked?.state}/${!!x.checked?.sentBack}/${x.checked?.output ?? ""}/${x.checked?.whole?.fixes ?? 0}`] : [])).join(" ");
  if (told !== "failed/true/FAILED/0 passed/false//1" || checksFail(twice) || !checksFail({ ...twice, blocks: twice.blocks.slice(0, 3) } as View)) throw new Error(`checks: ${told}`);
  // a step's own result: tests that failed behind a pipe are a failure, and what was refused says why where a "no" of yours does not
  const step = (more: object) => (messages({ ...v, calls: [], blocks: [{ kind: "prompt", text: "x" }, { kind: "tool", id: "a", name: "Bash", input: { command: "npm test | tail -5" }, result: "why", error: false, running: false, ...more }, end] } as View)[1] as Extract<Message, { role: "agent" }>).tools![0];
  const went = [step({}), step({ tests: [3, 1] }), step({ error: true, declined: true }), step({ error: true, declined: true, refused: true }), step({ result: null, error: true, stopped: true })].map((s) => `${s.ok}/${s.result ?? ""}`).join(" ");
  if (went !== "true/why false/why false/ false/why false/") throw new Error(`steps' results: ${went}`);
  const none = [check(false, { stopped: true }), check(false, { timed_out: true, secs: 600 }), check(false, { cannot_run: true }), check(true, { no_tests: true }), check(null)]
    .map((b) => checkedOf(b as Parameters<typeof checkedOf>[0])).map((c) => c.why ?? c.state).join(", ");
  if (none !== "stopped, Checks stopped after 10 min, not verified, Checks can't run here, not verified, No tests found, running") throw new Error(`no result: ${none}`);
  // the cache's share to a tenth (the user, 2026-11-26): the receipt's line, the bar and the strip read the same figure
  const cu = { input: 2, cache_write: 0, cache_read: 998, output: 10 };
  const cdone = { kind: "done", ok: true, secs: 1, turns: 1, cost: 0, usage: cu, run_usage: cu, stopped: false };
  const cached = messages({ ...v, usage: cu, calls: [], blocks: [{ kind: "prompt", text: "a" }, cdone] } as View)
    .flatMap((x) => (x.role === "agent" && x.meta ? [x.meta.cachedPct] : []));
  if (cached.join() !== "99.8" || usage({ ...v, usage: cu } as View).cachedPct !== 99.8) throw new Error(`cachedPct: ${JSON.stringify(cached)}`);
  // a plain chat: the agent's answer in the chat's place says why, the chat's own offers "Send to agent"
  const done = { kind: "done", ok: true, secs: 1, turns: 1, cost: 0, usage: u, stopped: false } as const;
  const chat = messages({ ...v, profile: "chat", calls: [], blocks: [{ kind: "prompt", text: "rain tomorrow?" }, { kind: "notice", text: "answered by the agent: needed to look something up", error: false },
    { kind: "text", text: "Yes.", live: false }, done, { kind: "prompt", text: "a sci-fi novel?" }, { kind: "text", text: "Dune.", live: false }, done] } as View)
    .flatMap((x) => (x.role === "agent" ? [[x.handedOff, x.chat, x.ask]] : []));
  if (JSON.stringify(chat) !== JSON.stringify([["needed to look something up", undefined, undefined], [undefined, true, "a sci-fi novel?"]])) throw new Error(`chat: ${JSON.stringify(chat)}`);
  const routed = messages({ ...v, profile: "repo", calls: [], blocks: [{ kind: "prompt", text: "a sci-fi novel?" },
    { kind: "text", text: "Dune.", live: false }, { ...done, routed_chat: true },
    { kind: "prompt", text: "Agent follow-up" }, { kind: "text", text: "Done.", live: false }, done] } as View)
    .flatMap((x) => (x.role === "agent" ? [[x.routedChat, x.ask]] : []));
  if (JSON.stringify(routed) !== JSON.stringify([[true, "a sci-fi novel?"], [undefined, undefined]])) throw new Error(`routed chat: ${JSON.stringify(routed)}`);
  // design review 12: prose before a later step is in the fold, in order; an answer that repeats its error once; a switch's divider
  const runs = messages({ ...v, calls: [], blocks: [{ kind: "prompt", text: "a" }, { kind: "tool", id: "1", name: "bash", input: { command: "ls" }, error: false, running: true, since: 1_001_000 }] } as View).at(-1);
  if (runs?.role !== "agent" || runs.tools?.[0].since !== 1_001_000) throw new Error(`a running step's start: ${JSON.stringify(runs)}`);
  const bash = { kind: "tool", id: "1", name: "bash", input: { command: "ls" }, result: "", error: false, secs: 1, running: false } as const;
  const shaped = messages({ ...v, calls: [], blocks: [{ kind: "prompt", text: "a" }, { kind: "text", text: "I'll look first.", live: false }, bash, { kind: "text", text: "Done.", live: false }, done,
    { kind: "prompt", text: "c" }, { kind: "text", text: "All set.", live: false }, bash, done,
    { kind: "notice", text: "── continued on Mock Coder 7B ──", error: false }, { kind: "prompt", text: "b" }, { kind: "text", text: "Not logged in · Please run /login", live: false },
    { kind: "notice", text: "Not logged in · Please run /login", error: true }, { ...done, ok: false }] } as View)
    .map((x) => (x.role === "user" ? `user:${x.text}` : x.role === "notice" ? `notice:${x.text}` : `agent:${x.tools!.map((t) => t.kind).join("+")}|${x.prose.join("+")}|${x.failure?.text ?? ""}`));
  if (shaped.join(" / ") !== "user:a / agent:said+tool|Done.| / user:c / agent:tool|All set.| / notice:continued on Mock Coder 7B / user:b / agent:||Please run /login") throw new Error(`shapes: ${shaped.join(" / ")}`);
  const stayed = messages({ ...v, calls: [], blocks: [{ kind: "notice", text: "1 file back as before that message", error: false }, { kind: "notice", text: "not put back, changed since by you or another conversation: a.ts", error: false }, { kind: "prompt", text: "a" }] } as View);
  if (stayed.map((m) => (m.role === "agent" ? "agent" : m.text)).join(" / ") !== "Not put back, changed since by you or another conversation: a.ts / a") throw new Error(`files left as they are: ${JSON.stringify(stayed)}`);
  const warm = "Claude's cache kept warm while you were away: ≈ $0.04 of plan usage, storing it again takes ≈ $1.58";
  const rested = messages({ ...v, calls: [], blocks: [{ kind: "prompt", text: "a" }, { kind: "text", text: "Done.", live: false }, done, { kind: "notice", text: warm, error: false }, { kind: "prompt", text: "b" }] } as View);
  if (rested.map((m) => (m.role === "agent" ? "agent" : `${m.role}:${m.text}`)).join(" / ") !== `user:a / agent / notice:${warm} / user:b`) throw new Error(`cache kept warm: ${JSON.stringify(rested)}`);
  const compacted = messages({ ...v, calls: [], blocks: [{ kind: "prompt", text: "/compact" }, { kind: "notice", text: "── context compacted: earlier turns are now a summary ──", error: false }, done] } as View);
  if (compacted[1]?.role !== "notice" || compacted[1].text !== "Context compacted") throw new Error(`compacted: ${JSON.stringify(compacted)}`);
  // compacted inside a turn: its steps before the divider above it, the rest of the turn below it (the failure, the answer)
  const midRun = messages({ ...v, calls: [], blocks: [{ kind: "prompt", text: "a" }, bash, { kind: "notice", text: "── context compacted: earlier turns are now a summary ──", error: false },
    { ...bash, id: "2" }, { kind: "notice", text: "Compaction failed: boom", error: true }, { kind: "text", text: "Done.", live: false }, done] } as View)
    .map((x) => (x.role === "agent" ? `agent:${x.tools!.length}|${(x.notes ?? []).join()}|${x.prose.join()}|${x.cut ? "cut" : ""}` : `${x.role}:${x.text}`));
  if (midRun.join(" / ") !== "user:a / agent:1|||cut / notice:Context compacted / agent:1|Compaction failed: boom|Done.|") throw new Error(`mid-run: ${midRun.join(" / ")}`);
  // a compaction's turn (the core's `compaction`): all it did, a /compact's, or beside its work; a turn without none. A later
  // reply in that conversation still has the Working row before its first step: the cut part above the divider is done
  const kdone = { ...done, compaction: true }, compactTurn = (blocks: unknown[]) => messages({ ...v, calls: [], blocks } as View).flatMap((x) => (x.role === "agent" && x.meta ? [x.meta.compaction ?? "none"] : []));
  const turnsSaid = [compactTurn([{ kind: "prompt", text: "/compact" }, { kind: "notice", text: "── context compacted: earlier turns are now a summary ──", error: false }, kdone]),
    compactTurn([{ kind: "prompt", text: "a" }, bash, { kind: "notice", text: "── context compacted: earlier turns are now a summary ──", error: false }, { kind: "text", text: "Done.", live: false }, kdone, { kind: "prompt", text: "b" }, done]),
    compactTurn([{ kind: "prompt", text: "/compact" }, { kind: "notice", text: "Compaction failed: Conversation too long", error: true }, kdone])].map((x) => x.join("+")).join(" / ");
  if (turnsSaid !== "only / also+none / only") throw new Error(`compaction turns: ${turnsSaid}`);
  const later = messages({ ...v, activity: "Waiting", calls: [], blocks: [{ kind: "prompt", text: "a" }, bash, { kind: "notice", text: "── context compacted: earlier turns are now a summary ──", error: false },
    { kind: "text", text: "Done.", live: false }, kdone, { kind: "prompt", text: "/compact" }] } as View);
  if (foldWorks(later, true) || !foldWorks(messages({ ...v, calls: [], blocks: [{ kind: "prompt", text: "a" }, bash] } as View), true)) throw new Error("a reply's fold: the cut part counted as the running reply's");
  // a message claude took in during a reply it had begun by itself (a background task ended): one done for both, so the part
  // above that message is done with it. The next message still has its Working row, and the message's own steps their fold
  const taken = [{ kind: "prompt", text: "a" }, done, bash, { kind: "prompt", text: "b" }], next = (blocks: unknown[]) => messages({ ...v, activity: "Waiting", calls: [], blocks } as View);
  const joined = next([...taken, { ...bash, id: "2" }, { kind: "text", text: "Done.", live: false }, done, { kind: "prompt", text: "c" }]);
  const rows = joined.map((x) => (x.role === "agent" ? `agent:${x.tools!.length}${x.cut ? "cut" : ""}${x.meta ? "done" : ""}` : `${x.role}:${x.text}`)).join(" / ");
  if (rows !== "user:a / agent:0done / agent:1cut / user:b / agent:1done / user:c" || foldWorks(joined, true) || foldWorks(next(taken), true) || !foldWorks(next([...taken, { ...bash, id: "2" }]), true))
    throw new Error(`a message taken in by a reply claude began itself: ${rows}`);
  // a step's title drops a cd into the project or a folder in it, and keeps one elsewhere (review of review 14)
  const cmd = (id: string, command: string) => ({ ...bash, id, input: { command } });
  const titles = messages({ ...v, cwd: "/p", calls: [], blocks: [{ kind: "prompt", text: "a" }, cmd("1", 'cd "/p" && ls'), cmd("2", "cd /p/src && make"), cmd("3", "cd /tmp && rm -rf build"), done] } as View)
    .flatMap((x) => (x.role === "agent" ? x.tools!.map((t) => t.target) : []));
  if (titles.join(" | ") !== "ls | make | cd /tmp && rm -rf build") throw new Error(`cd titles: ${titles.join(" | ")}`);
  const retry = { kind: "notice", text: "the provider is rate limiting this model: 2 tries failed, trying again (HTTP 429: busy)", error: false } as const;
  const live = messages({ ...v, calls: [], blocks: [{ kind: "prompt", text: "fail" }, retry] } as View)[1], ended = messages({ ...v, calls: [], blocks: [{ kind: "prompt", text: "fail" }, retry, { ...done, ok: false }] } as View)[1];
  if (live.role !== "agent" || !live.retrying || ended.role !== "agent" || ended.retrying || !ended.failure?.raw.includes("2 tries")) throw new Error("retry notice");
  // the core's countdown where it sends one; stopped during the tries: said so, the codes left for the raw reply
  const timed = messages({ ...v, calls: [], blocks: [{ kind: "prompt", text: "fail" }, { ...retry, retry_at: 5000, tries: 2 }] } as View)[1];
  const halted = messages({ ...v, calls: [], blocks: [{ kind: "prompt", text: "fail" }, { ...retry, text: `${retry.text.slice(0, -1)} (rate_limit_exceeded, rate_limit_error))` }, { ...done, ok: false, stopped: true }] } as View)[1];
  if (readableError("ssh: connect to host x port 22") !== "ssh: connect to host x port 22" || readableError("gpt-5 is not available") !== "gpt-5 is not available")
    throw new Error("readableError capitalised a name");
  if (timed.role !== "agent" || timed.retryAt !== 5000 || timed.tries !== 2 || halted.role !== "agent" || !halted.failure?.retrying
    || halted.failure.text !== "The provider is rate limiting this model: 2 tries failed (HTTP 429: busy)") throw new Error(`retry countdown, stop: ${JSON.stringify([timed, halted])}`);
  // what a failed turn needs, and whose model it was: the card's heading and its way out
  const failed = (d: object, text: string) => { const m = messages({ ...v, calls: [], blocks: [{ kind: "prompt", text: "a" }, { kind: "notice", text, error: true }, { ...end, ok: false, ...d }] } as unknown as View).at(-1)!; return m.role === "agent" ? [m.failure?.text, m.failure?.need, m.failure?.provider] : []; };
  for (const [d, text, want] of [
    [{ need: "key", provider: "DeepSeek", model: "deepseek-v4.1-flash" }, "the provider refused the key (HTTP 401: Unauthorized)", ["The provider refused the key (HTTP 401: Unauthorized)", "key", "DeepSeek"]],
    [{ provider: null, model: "claude-opus-5-5" }, "can't reach Claude: check your internet connection (ENOTFOUND)", ["Can't reach Claude: check your internet connection (ENOTFOUND)", undefined, "Claude"]],
    [{ provider: null, model: "qwen3" }, "Model server http://127.0.0.1:1 is off", ["Model server http://127.0.0.1:1 is off", undefined, undefined]],
  ] as const) if (JSON.stringify(failed(d, text)) !== JSON.stringify(want)) throw new Error(`a failed turn: ${JSON.stringify(failed(d, text))}`);
  for (const [text, want] of [
    ["OpenRouter is rate limiting this model: 13 tries failed (HTTP 429: busy)", ["OpenRouter is rate limiting this model", "13 tries failed (HTTP 429: busy)"]],
    ["OpenRouter failed (HTTP 503: down): 3 tries failed (HTTP 503: down)", ["OpenRouter failed", "3 tries failed (HTTP 503: down)"]],
    ["OpenRouter refused the key (HTTP 401: Unauthorized: no such key.)", ["OpenRouter refused the key", "HTTP 401: Unauthorized: no such key."]],
    ["Can't reach Claude: check your internet connection (ENOTFOUND)", ["Can't reach Claude", "Check your internet connection (ENOTFOUND)"]],
    ["Model server http://127.0.0.1:1 is off", ["Model server http://127.0.0.1:1 is off", ""]],
    ["OpenRouter's content filter refused this message (its policy, not tazuna's); another provider or other words may go through", ["OpenRouter's content filter refused this message (its policy, not tazuna's)", "Another provider or other words may go through"]],
    ["Error: spawn ENOENT", null], ["{\"odd\": true, \"and\": 1}", null], [`${"word ".repeat(30)}: x`, null],
  ] as const) if (JSON.stringify(errorSaid(text)) !== JSON.stringify(want)) throw new Error(`an error's heading: ${JSON.stringify([text, errorSaid(text)])}`);
  const answering = messages({ ...v, calls: [], blocks: [{ kind: "prompt", text: "x" }, retry, { kind: "text", text: "Here", live: true }] } as View)[1];
  if (answering.role !== "agent" || answering.retrying) throw new Error("retry notice once the text comes");
  const refused = { kind: "notice", text: "starting claude: program not found", error: true, ended: true } as const;
  const after = messages({ ...v, calls: [], blocks: [{ kind: "prompt", text: "a" }, refused, { kind: "prompt", text: "b" }, refused] } as View);
  if (after.some((m) => m.role === "user" && m.queued) || after.filter((m) => m.role === "user").length !== 2) throw new Error(`a refused message holds up the next: ${JSON.stringify(after)}`);
  // a send the core refused (claude not found; send_rejected named block 2): beside the box, no row, gone once a message
  // goes, not when a mode changes; without App's word (a side chat), a row. Shown before the refusal (the router's check),
  // its message goes too when it is what came back. A run that could not start and gave nothing back stays a row
  const lost = { kind: "notice", text: "starting claude: program not found", error: true } as const, was = [{ kind: "prompt", text: "a" }, done, lost];
  const mode = { kind: "notice", text: "mode: plan", error: false } as const, back = new Map([[2, "write a haiku"]]);
  const see = (blocks: unknown[], r?: Map<number, string>) => [messages({ ...v, calls: [], blocks } as View, r).map((m) => m.role[0]).join(""), standing({ ...v, blocks } as View, r) ?? ""].join();
  const between = [{ kind: "prompt", text: "a" }, done, { kind: "prompt", text: "write a haiku" }, mode, { ...lost, ended: true }];
  if (see(between, new Map([[4, "write a haiku"]])) !== `ua,${lost.text}`) throw new Error(`a refused message after a mode's notice: ${see(between, new Map([[4, "write a haiku"]]))}`);
  const seen = [see(was, new Map([[2, ""]])), see([...was, mode], new Map([[2, ""]])), see([...was, { kind: "prompt", text: "b" }], new Map([[2, ""]])), see(was),
    see([{ kind: "prompt", text: "a" }, done, { kind: "prompt", text: "write a haiku" }, { ...lost, ended: true }], new Map([[3, "write a haiku"]])),
    see([{ kind: "prompt", text: "a" }, { ...lost, ended: true }]), see([{ kind: "prompt", text: "a" }, done, lost], back)];
  const want = [`ua,${lost.text}`, `ua,${lost.text}`, "uau,", "uaa,", `ua,${lost.text}`, "ua,", `ua,${lost.text}`];
  if (seen.join(" / ") !== want.join(" / ")) throw new Error(`a refused message's error: ${seen.join(" / ")}`);
  // a message the core holds while the checks run (core 0.1.228, `queued`): drawn queued at the end, no title, no turn of its
  // own, and a refusal standing before it stays (it hid one and the checks' status sat under it)
  const heldB = { kind: "prompt", text: "b", queued: true } as const, ver = { kind: "verify", cmd: "npm test", secs: 0 } as const;
  const holding = { ...v, calls: [], activity: "Verifying", blocks: [{ kind: "prompt", text: "a" }, { kind: "text", text: "Done.", live: false }, done, heldB, ver] } as View;
  const P = (text: string, q?: boolean) => ({ kind: "prompt", text, ...(q && { queued: true }) }), D = end, N = { kind: "notice", text: "could not start", error: true, ended: true };
  // a message stands where claude took it, also in the middle of a reply (its answer was drawn above it, and so was the answer
  // to each message after it): the reply's part above it is done, its done and its answer are below it; Edit only on one that
  // began a turn. One still waiting stays last
  const T = (text: string) => ({ kind: "text", text, live: false }), eds = (...at: number[]) => at.map((block, cp) => ({ cp, block }));
  for (const [blocks, said, waits] of [
    [[P("a"), bash, P("b"), T("b's"), D, P("c"), T("c's"), D], "a* | :cut | b | b's:done | c* | c's:done", ""],
    [[P("a"), bash, P("b"), T("b's"), D, P("c"), T("c's")], "a* | :cut | b | b's:done | c* | c's:", ""],
    [[P("a"), bash, P("b"), P("c"), T("both"), D, P("d")], "a* | :cut | b | c | both:done | d*", ""],
    [[P("a"), P("b"), T("both"), D], "a* | b | both:done", ""],
    [[P("a"), bash, P("b", true)], "a* | : | b(queued)", "b"],
    [[P("a"), bash, P("b"), bash, P("c", true)], "a* | :cut | b | : | c(queued)", "c"],
    [[P("a"), N, P("b"), T("b's"), D], "a* | :cut | b* | b's:done", ""],
  ] as [{ kind: string }[], string, string][]) {
    const w = { ...v, activity: "Writing", calls: [], blocks, edit_points: eds(...blocks.flatMap((b, k) => (b.kind === "prompt" ? [k] : []))) } as unknown as View;
    const got = messages(w).map((m) => (m.role === "user" ? `${m.text}${m.queued ? "(queued)" : ""}${m.edit ? "*" : ""}` : m.role === "agent" ? `${m.prose.join()}:${m.cut ? "cut" : ""}${m.meta ? "done" : ""}` : m.text)).join(" | ");
    if (got !== said || queued(w).join() !== waits) throw new Error(`a message taken in during a reply: ${got}, not ${said}; waiting ${queued(w)}`);
  }
  const drawn = messages(holding).map((m) => (m.role === "user" ? `${m.text}${m.queued ? "(queued)" : ""}` : m.role[0])).join(",");
  const refusedThen = { ...v, calls: [], blocks: [{ kind: "prompt", text: "a" }, done, lost, heldB] } as View;
  if (drawn !== "a,a,b(queued)" || asked(holding).join() !== "a" || promptsIn(holding) !== 1 || standingAt(refusedThen, new Map([[2, ""]])) !== 2
    || heldTurn({ ...holding, activity: "Done" }, { prompts: 1, at: 0 }, 500) !== 1500) throw new Error(`held prompts: ${drawn} | ${asked(holding)} | ${standingAt(refusedThen, new Map([[2, ""]]))}`);
  // the clock: a question at 10 s answered at 65 s, the conversation off screen meanwhile (views still come), counts 10 s
  const tool = { ...v, activity: "Tool", blocks: [{ kind: "prompt", text: "a" }] } as View, asking = { ...tool, asking: { tool: "Bash", what: "ls", note: "", once: false, queued: 0 } } as View;
  let clock = clockOf(undefined, tool, 0);
  clock = clockOf(clock, asking, 10_000); clock = clockOf(clock, asking, 30_000); clock = clockOf(clock, tool, 65_000);
  if (!clock || 70_000 - clock.start - clock.paused !== 15_000 || clockOf(clock, { ...tool, activity: "Done" }, 70_000) !== undefined
    || clockOf(clock, { ...tool, blocks: [...tool.blocks, { kind: "prompt", text: "b" }] } as View, 71_000)?.start !== 71_000) throw new Error(`clock: ${JSON.stringify(clock)}`);
  // a long answer, then a to-do step, then "Done.": the answer stays the answer
  const long = `${"The cache is keyed on the lock file. ".repeat(4)}\n\n- one\n- two`;
  const kept = messages({ ...v, calls: [], blocks: [{ kind: "prompt", text: "a" }, { kind: "text", text: long, live: false }, { ...bash, name: "TodoWrite" }, { kind: "text", text: "Done.", live: false }, done] } as View)[1];
  if (kept.role !== "agent" || kept.prose.join("|") !== `${long}|Done.` || kept.tools!.some((t) => t.kind === "said")) throw new Error(`long prose: ${JSON.stringify(kept)}`);
  // one conversation across sessions; the window's queue waits for the last message sent to be taken
  const sw = { ...v, session_id: null, earlier_sessions: ["a", "b"], blocks: [{ kind: "prompt", text: "x" }] } as View;
  if (sessionIds(sw, ["b", "c"]).join() !== "b,a,c" || sessionIds({ ...sw, session_id: "d" }).join() !== "d,b,a" || !unsaved(sw) || unsaved({ ...sw, session_id: "d" }) || unsaved({ ...v, session_id: null, blocks: [] }))
    throw new Error("session ids");
  const idle = { ...sw, activity: "Done" } as View, turns = [heldTurn(idle, undefined, 0), heldTurn(idle, { prompts: 1, at: 0 }, 500), heldTurn(idle, { prompts: 1, at: 0 }, 2500),
    heldTurn(idle, { prompts: 0, at: 0 }, 500), heldTurn({ ...idle, activity: "Tool" }, undefined, 0)];
  if (turns.join() !== "0,1500,0,0,-1") throw new Error(`held turns: ${turns}`);
  // the queue waits after a reply that failed or was cut off, not after one you stopped or one that came
  const fails = { ...done, ok: false } as const, ends = (...blocks: unknown[]) => failedLast({ ...idle, blocks } as View), mine = { kind: "prompt", text: "x" };
  if ([ends(mine, fails), ends(mine, { ...fails, stopped: true }), ends(mine, done), ends(mine, fails, mine), ends(mine, fails, heldB), ends(), failedLast(null)].join() !== "true,false,false,false,true,false,false") throw new Error("failedLast");
  // a sent message is in its conversation once that is saved with it; a command that adds none, once idle for 2 s; any other
  // that is not there, only where the conversation was at work since
  const f = { text: "x", at: 0, prompts: 0 }, saved = { ...idle, session_id: "d" } as View, slash = { ...f, prompts: 1, text: "/compact" };
  if ([landed(null, f, 9000), landed(idle, f, 9000), landed(saved, f, 1), landed(saved, slash, 1), landed(saved, slash, 2500), landed({ ...saved, activity: "Tool" }, slash, 2500),
    landed(saved, { ...f, prompts: null }, 1), landed(saved, { ...f, prompts: null, text: "y" }, 1)].join() !== "false,false,true,false,true,false,true,false") throw new Error("landed");
  const away = { ...f, prompts: 1 };
  if ([landed(saved, away, 90000), landed(saved, { ...away, text: "/agent do it" }, 90000), landed(saved, { ...away, text: "/agents" }, 2500), landed(saved, { ...away, ran: true }, 1), landed(saved, { ...away, ran: true }, 2500)].join() !== "false,false,true,false,true") throw new Error("landed: not there");
  // a second message sent before the conversation has its id: once there it is not on its way any more; a command ahead of it
  // counts for none, one not there yet for one; and its words tell it where the count is off
  const has = (...t: string[]) => ({ ...saved, session_id: null, blocks: t.map((text) => ({ kind: "prompt", text })) }) as View, a = { text: "a", prompts: 0, from: 0 }, b = (...onWay: Sent[]) => ({ text: "b", prompts: askedBefore(has("a"), onWay), from: 1 });
  if ([b(a).prompts, b(a, { text: "/cost", prompts: 1 }).prompts, b(a, { text: "c", prompts: 1, from: 1 }).prompts].join() !== "1,1,2" || shown(has("a"), b(a)) || !shown(has("a", "b"), b(a)) || !shown(has("a", "b"), { ...b(), prompts: 5 }) || shown(has("a", "c"), { ...b(), prompts: 5 }))
    throw new Error("a second message on its way");
  // a view whose core is gone: nothing runs in it
  const over = coreGone({ ...idle, activity: "Tool", asking: { tool: "Bash", what: "ls", note: "", once: false, queued: 0 }, blocks: [{ kind: "tool", id: "1", name: "Bash", input: null, error: false, running: true }, { kind: "text", text: "a", live: true }],
    tasks: [{ running: true }], subagents: [{ status: "running" }] } as unknown as View, 5);
  if (over.activity !== "Done" || over.asking || (over.blocks[0] as { running: boolean }).running || (over.blocks[1] as { live: boolean }).live || over.tasks![0].running || over.subagents![0].status !== "stopped") throw new Error(`coreGone: ${JSON.stringify(over)}`);
  if (usage({ ...v, context: 5000, context_window: null }).contextPct !== 0 || usage({ ...v, context: 5000 }).contextPct !== 3) throw new Error("context window");
  // an approval shows the asked call's change only: the exact path, else the one near match, else none (never a guess)
  const ed = (id: string, p: string) => ({ kind: "tool", id, name: "Edit", input: { file_path: p }, error: false, secs: 0, running: true });
  const ask = (blocks: unknown[], what: string) => askedInput({ ...v, blocks, asking: { tool: "Edit", what, note: "", once: false, queued: 0 } } as unknown as View);
  if (ask([ed("1", "/p/a.ts"), ed("2", "/p/b.ts")], "/p/a.ts")?.file_path !== "/p/a.ts" || ask([ed("1", "/p/src/a.ts")], "src/a.ts")?.file_path !== "/p/src/a.ts"
    || ask([ed("1", "/p/x/a.ts"), ed("2", "/p/y/a.ts")], "a.ts") !== null || ask([ed("1", "/p/b.ts")], "/p/a.ts") !== null) throw new Error("view: askedInput");
  // a reply's tokens: the calls after the last finished turn, a message queued during it not starting again
  const running = { ...v, blocks: [...v.blocks, { kind: "prompt", text: "d" }], calls: [...v.calls!, call(7, null)] } as View;
  if (replyOut(v) !== 0 || replyOut(running) !== 10 || replyOut({ ...running, blocks: [...running.blocks, { kind: "prompt", text: "e" }], calls: [...running.calls!, call(9, null)] } as View) !== 20 || replyOut(null) !== 0) throw new Error("view: replyOut");
  // the Stats: this turn by replyOut's rule (the running one, else the last finished), a call's number kept where a series
  // leaves a call out, the writing speed over the calls' writing time, a plan's turn at API prices and not billed; the review
  // of 2026-11-25: a running turn's cost only where every call has its model and it comes to something (else not known,
  // never $0), "about" passed on, "so far" while a reply runs (a paid one after plan turns), no payee no word
  const sc = (block: number, fresh: number, cached: number, out: number, first_ms: number | null, tps: number | null, total_ms: number, cost: number, more: object = {}) =>
    ({ block, fresh, cached, out, cost, first_ms, tps, total_ms, model: "deepseek-v4.1-flash", ...more });
  const three = [sc(0, 1000, 0, 100, 2000, 50, 4000, 0.01), sc(1, 100, 900, 300, null, 100, 5000, 0.04), sc(2, 0, 2000, 200, 1000, 200, 3000, 0.002, { provider: "SubRouter" })];
  const vibe = { kind: "done", ok: true, secs: 4, turns: 1, cost: 0.05, usage: u, stopped: false, run_cost: 0.05, model: "deepseek-v4.1-flash", plan: true, provider: "Mistral Vibe", price_m: [0.3, 0.007, 1.2] };
  const sv = (activity: string, calls: unknown[], ...ds: object[]) => ({ ...v, activity, cost: 0.1, blocks: [...(ds.length ? ds : [vibe]).flatMap((d) => [{ kind: "prompt", text: "a" }, d]), { kind: "prompt", text: "b" }], calls } as View);
  const said = (s: ReturnType<typeof stats>) => JSON.stringify([s.calls, s.input, s.cached, s.hit, s.out, s.tps, s.cost, s.about, s.how, s.secs, s.ttft, s.speed.length, s.hits.length]);
  const two = three.slice(0, 2), free = { ...vibe, provider: "Z.ai Coding Plan", price_m: null, run_cost: 0, cost: 0 };
  const cases: [string, ReturnType<typeof stats>, unknown[]][] = [
    ["running", stats(sv("Tool", three), "turn"), [1, 2000, 2000, 100, 200, 200, 0.002, false, "so far", 3, [[1, 1]], 1, 1]],
    ["finished plan", stats(sv("Done", two), "turn"), [2, 2000, 900, 45, 400, 80, 0.05, false, "at API prices, not\u00a0billed", 4, [[1, 2]], 2, 2]],
    ["a paid reply running after a plan turn", stats(sv("Tool", three), "all"), [3, 4000, 2900, 72.5, 600, 100, 0.05 + 0.002, false, "so far", 7, [[1, 2], [3, 1]], 3, 3]],
    ["no reference price", stats(sv("Done", two, { ...vibe, price_m: null }), "turn"), [2, 2000, 900, 45, 400, 80, null, false, "not billed", 4, [[1, 2]], 2, 2]],
    ["paid", stats(sv("Done", two, { ...vibe, plan: false, provider: "SubRouter" }), "turn"), [2, 2000, 900, 45, 400, 80, 0.05, false, "paid to SubRouter", 4, [[1, 2]], 2, 2]],
    ["running, no reference price", stats(sv("Tool", [...two, sc(2, 0, 2000, 200, 1000, 200, 3000, 0)], free), "turn"), [1, 2000, 2000, 100, 200, 200, null, false, null, 3, [[1, 1]], 1, 1]],
    ["running, a call without its model", stats(sv("Tool", [...two, sc(2, 0, 2000, 200, 1000, 200, 3000, 0.3, { model: undefined, estimate: true })]), "turn"), [1, 2000, 2000, 100, 200, 200, null, true, null, 3, [[1, 1]], 1, 1]],
    ["running at list prices", stats(sv("Tool", [...two, sc(2, 0, 2000, 200, 1000, 200, 3000, 0.002, { estimate: true })]), "turn"), [1, 2000, 2000, 100, 200, 200, 0.002, true, "so far", 3, [[1, 1]], 1, 1]],
    ["paid to nobody named", stats(sv("Done", two, { ...vibe, plan: false, provider: null }), "turn"), [2, 2000, 900, 45, 400, 80, 0.05, false, null, 4, [[1, 2]], 2, 2]],
    ["a free model: free, not paid to", stats(sv("Done", two, { ...vibe, plan: false, provider: "Mortera", run_cost: 0, cost: 0, price_m: [0, 0, 0] }), "turn"), [2, 2000, 900, 45, 400, 80, 0, false, "free on Mortera", 4, [[1, 2]], 2, 2]],
    ["a free local model, nobody named", stats(sv("Done", two, { ...vibe, plan: false, provider: null, run_cost: 0, cost: 0, price_m: null }), "turn"), [2, 2000, 900, 45, 400, 80, 0, false, "free", 4, [[1, 2]], 2, 2]],
    ["a plan turn and a paid one", stats(sv("Done", [sc(0, 10, 0, 1, null, null, 100, 0.05), sc(2, 10, 0, 1, null, null, 100, 0.03)], vibe, { ...vibe, plan: false, provider: "SubRouter", run_cost: 0.03 }), "all"),
      [2, 20, 0, 0, 2, null, 0.1, false, "$0.05 not\u00a0billed + $0.03 paid", 8, [], 0, 2]],
  ];
  const off = cases.filter(([, s, w]) => said(s) !== JSON.stringify(w));
  if (off.length) throw new Error(`view: stats\n${off.map(([n, s, w]) => `${n}: ${said(s)}, wanted ${JSON.stringify(w)}`).join("\n")}`);
  // a finished reply too short to time, or handed over at once, says so; a timed or a running one has no note
  const short = stats(sv("Done", [sc(0, 700, 0, 43, 300, null, 800, 0.001)]), "turn").untimed, once = stats(sv("Done", [sc(0, 700, 0, 43, null, null, 800, 0.001)]), "turn").untimed;
  const mixed = stats(sv("Done", [sc(0, 300, 0, 2, 2000, null, 2100, 0), sc(0, 300, 0, 418, null, null, 4200, 0.001)]), "turn").untimed;
  if (mixed !== "sent all at once, 67\u00a0t/s\u00a0overall") throw new Error(`view: untimed by the biggest call ${mixed}`);
  if (short !== "too short to measure speed" || once !== "sent all at once, 54\u00a0t/s\u00a0overall" || stats(sv("Done", two), "turn").untimed !== undefined || stats(sv("Tool", three), "turn").untimed !== undefined) throw new Error(`view: untimed ${short} ${once}`);
  const slow = stats(sv("Done", [sc(0, 700, 0, 33, null, null, 296_000, 0.001)]), "turn").untimed;
  if (slow !== "sent all at once, <1\u00a0t/s\u00a0overall") throw new Error(`view: slow burst ${slow}`);
  if (median([3, 1, 2]) !== 2 || median([4, 1, 2, 3]) !== 2.5 || median([]) !== null || writing([{ out: 10, tps: null }]) !== null) throw new Error("view: median, writing");
  // the turn's card on its done edits alone (not failed, declined, stopped), and a piece a later step rewrote marked unsure
  const edit = (id: string, old_string: string, new_string: string, more = {}) => ({ kind: "tool", id, name: "Edit", input: { file_path: "/p/a.ts", old_string, new_string }, result: "ok", error: false, running: false, ...more });
  const ev = { ...v, cwd: "/p", calls: [], blocks: [{ kind: "prompt", text: "x" }, edit("a", "foo", "bar"), edit("b", "q", "r", { error: true }), edit("c", "q", "r", { declined: true }),
    edit("d", "q", "r", { stopped: true }), edit("e", "bar", "baz"), { kind: "done", ok: true, secs: 1, turns: 1, cost: 0, usage: u, stopped: false }],
    changes: [{ turn: 0, at_block: 6, undone: false, can_undo: true, files: [{ path: "a.ts", added: 1, removed: 1, status: "M" }] }] } as View;
  const marked = messages(ev).flatMap((x) => (x.role === "agent" ? x.tools ?? [] : [])).map((t) => [t.id, !!t.change, t.unsure ?? null]);
  if (JSON.stringify(marked) !== JSON.stringify([["a", true, [true]], ["b", false, null], ["c", false, null], ["d", false, null], ["e", true, [false]]])) throw new Error(`view: edits' turn ${JSON.stringify(marked)}`);
  // subagents (design review 15): a foreground one is its Agent step's row, a background one a card under the answer too; when
  // background ones ended and claude went on by itself, a divider before it says how many; the pill's batch is since the
  // last message
  const sb = (id: string, call: string, background: boolean, block: number, ended: number | null) => ({ id, calls: [call], title: id, type: "Explore", background, status: ended == null ? "running" : "done",
    by_you: false, started_at: 1, ended_at: ended == null ? null : 2, secs: 1, block, ended_block: ended, step: null, steps_n: 0, tokens: 0, tools: 0, first: "", model: null, usage: null }) as NonNullable<View["subagents"]>[number];
  const agentCall = (id: string) => ({ kind: "tool", id, name: "Agent", input: {}, error: false, secs: 1, running: false, result: "ok" });
  const subv = { ...v, calls: [], subagents: [sb("fg", "c1", false, 2, 3), sb("bg1", "c2", true, 4, 6), sb("bg2", "c3", true, 5, 6), sb("later", "c4", false, 9, null)],
    blocks: [{ kind: "prompt", text: "go" }, { kind: "text", text: "Looking.", live: false }, agentCall("c1"), agentCall("c2"), agentCall("c3"), done,
      { kind: "text", text: "Both passed.", live: false }, done, { kind: "prompt", text: "again" }, agentCall("c4")] } as View;
  const sm = messages(subv);
  const steps = sm[1].role === "agent" ? sm[1].tools ?? [] : [];
  if (steps.filter((t) => t.sub).map((t) => t.sub!.id).join() !== "fg,bg1,bg2" || sm[1].role !== "agent" || sm[1].subs?.map((x) => x.id).join() !== "bg1,bg2") throw new Error(`subagents' rows: ${JSON.stringify(sm[1])}`);
  if (sm[2].role !== "notice" || sm[2].text !== "2 subagents ended" || sm[3].role !== "agent") throw new Error(`the divider: ${JSON.stringify(sm.slice(2, 4))}`);
  if (batchOf(subv).map((x) => x.id).join() !== "later") throw new Error(`the batch: ${batchOf(subv).map((x) => x.id)}`);
  // the pill keeps one still running from an earlier message (it had no sign once the next went)
  const still = { ...subv, subagents: [...subv.subagents!.slice(0, 3), { ...sb("old", "c9", true, 1, null) }, sb("later", "c4", false, 9, null)] } as View;
  if (batchOf(still).map((x) => x.id).join() !== "old,later") throw new Error(`a running one from before: ${batchOf(still).map((x) => x.id)}`);
  // a message taken in during the reply counts from where it stands; a refused one is none
  const queuedV = { ...v, calls: [], subagents: [sb("mid", "c1", false, 2, 3), sb("after", "c2", false, 5, 6)],
    blocks: [{ kind: "prompt", text: "go" }, agentCall("c1"), { kind: "prompt", text: "also this" }, { kind: "text", text: "Done.", live: false }, done, agentCall("c2"), done] } as View;
  if (batchOf(queuedV).map((x) => x.id).join() !== "after") throw new Error(`a message sent during the reply: ${batchOf(queuedV).map((x) => x.id)}`);
  const refusedV = { ...v, calls: [], subagents: [sb("kept", "c1", false, 2, 3)],
    blocks: [{ kind: "prompt", text: "go" }, agentCall("c1"), done, { kind: "prompt", text: "write it" }, { kind: "notice", text: "Claude Code isn't installed.", error: true, ended: true, rejected: true }] } as View;
  if (batchOf(refusedV, new Map([[4, "write it"]])).map((x) => x.id).join() !== "kept") throw new Error(`a refused message: ${batchOf(refusedV, new Map([[4, "write it"]])).map((x) => x.id)}`);
  // one that ends during the next reply and wakes claude after it is counted in the divider before claude goes on
  const wakeV = { ...v, calls: [], subagents: [sb("late", "c1", true, 2, 5)],
    blocks: [{ kind: "prompt", text: "go" }, agentCall("c1"), done, { kind: "prompt", text: "next" }, { kind: "text", text: "On it.", live: false }, done, { kind: "text", text: "It finished.", live: false }, done] } as View;
  const wm = messages(wakeV).map((x) => (x.role === "notice" ? x.text : x.role));
  if (wm.join("|") !== "user|agent|user|agent|1 subagent ended|agent") throw new Error(`the divider after a later reply: ${wm.join("|")}`);
  // an earlier conversation's summary sent with a message: the card of that message, never a turn of its own
  const recapV = { ...v, calls: [], subagents: [], blocks: [{ kind: "prompt", text: "go on" }, { kind: "earlier", id: "s1", title: "fix the login", text: "SUMMARY", tokens: 2 }, { kind: "text", text: "Done.", live: false }, done] } as View;
  const rm = messages(recapV);
  if (rm.map((x) => x.role).join("|") !== "user|agent" || rm[0].role !== "user" || rm[0].earlier?.title !== "fix the login" || rm[0].earlier.text !== "SUMMARY") throw new Error(`the earlier card: ${JSON.stringify(rm[0])}`);
  // and those of the chats it names beside it, a line of their own
  const both = messages({ ...recapV, blocks: [...recapV.blocks.slice(0, 2), { kind: "earlier", id: "s2", title: "x", text: "TWO", tokens: 9, chats: [{ handle: "k7m2p", id: "s2", title: "x" }, { handle: "9xw3t", id: "s3", title: "y" }] }, ...recapV.blocks.slice(2)] } as View)[0];
  if (both.role !== "user" || both.earlier?.text !== "SUMMARY" || both.named?.text !== "TWO" || both.named.chats.join() !== "k7m2p,9xw3t") throw new Error(`the named chats' line: ${JSON.stringify(both)}`);
  console.log("view ok");
}

/** What the call being asked about was given, for the approval's diff: among the open steps of that tool, the one whose
 * file is the question's, else the oldest (the core asks the oldest open question first; two edits waiting showed the
 * second one's diff under the first one's file). */
export function askedInput(v: View | null): Record<string, unknown> | null | undefined {
  if (!v?.asking) return undefined;
  const b = v.blocks[askedStep(v)];
  return b?.kind === "tool" ? b.input : null;
}
/** Which block that step is; -1: not known. */
export function askedStep(v: View): number {
  const name = (n: string) => n.replace(/^mcp__\w+?__/, ""), a = v.asking!;
  const open = v.blocks.flatMap((b, i) => (b.kind === "tool" && b.running && name(b.name) === name(a.tool) ? [i] : [])), input = (i: number) => (v.blocks[i] as { input: Record<string, unknown> | null }).input;
  const file = (i: Record<string, unknown> | null) => [i?.file_path, i?.path, i?.notebook_path].find((p): p is string => typeof p === "string");
  // the change shown before Allow must be the asked call's own: the one open call whose path is the question's, never a
  // guess (an automated security review, 0.1.104: the newest, then the first open call, could show another file's diff)
  const same = open.filter((i) => file(input(i)) === a.what);
  const near = open.filter((i) => { const f = file(input(i)); return !!f && (a.what.endsWith(`/${f}`) || f.endsWith(`/${a.what}`)); });
  return same.length === 1 ? same[0] : same.length === 0 && near.length === 1 ? near[0] : -1;
}

/** The files this conversation has changed so far, counted live (the work panel's tab), by the panel's own rule: the
 * finished turns' (`done`, from git when each ended) and those the reply now running has edited or written inside the
 * project; none of the running reply's where the folder is not a git repository (`git` false: the panel never lists them,
 * and "Changes 2" fell to 0 at the reply's end; so did a plan written to ~/.claude). */
export function changedCount(v: View | null, folder: string | null, done: string[], git = true): number {
  // the files edited, as the turn's card counts them: not what a build or test run wrote, unless that is all (review 18: the
  // switch said 5 with three __pycache__ files beside a card of 2)
  const made = done.filter((p) => !generated(p)), files = new Set(made.length ? made : done);
  const last = v ? v.blocks.map((b) => b.kind).lastIndexOf("done") : -1;
  for (const b of git && folder ? v?.blocks.slice(last + 1) ?? [] : []) {
    if (b.kind !== "tool" || b.running || b.error || b.declined || !/^(Edit|edit|Write|write|MultiEdit|multi_edit|NotebookEdit)$/.test(b.name.replace(/^mcp__\w+?__/, ""))) continue;
    const path = [b.input?.file_path, b.input?.path, b.input?.notebook_path].find((p): p is string => typeof p === "string");
    const rel = !path ? null : path.startsWith(`${folder}/`) ? path.slice(folder!.length + 1) : /^(\/|~|[A-Za-z]:[\\/]|\.\.\/)/.test(path) ? null : path.replace(/^\.\//, "");
    if (rel) files.add(rel);
  }
  return files.size;
}

/** Every id a conversation goes by, newest first: its session's, the core's earlier ones (a change of model and a Retry go
 * on in a new session, core C5), and those the window saw it by before (`seen`, newest first). */
export const sessionIds = (v: View | null, seen: string[] = []) =>
  [...new Set([v?.session_id, ...[...(v?.earlier_sessions ?? [])].reverse(), ...seen].filter((x): x is string => !!x))];

/** A conversation whose change of model lives only in its core: messages, and no session yet (its first turn on the new
 * model has not run). */
export const unsaved = (v: View | null, refused?: ReadonlyMap<number, string>) => !!v && !v.session_id && asked(v, refused).length > 0;

/** When the next message waiting in the window may go: -1 not now (no view, a reply running, a question open), else the ms
 * still to wait for the last one sent to be taken (one more message of yours in the view; a command that adds none counts
 * after 2 s), 0 now. */
export function heldTurn(v: View | null, last: { prompts: number; at: number } | undefined, now: number): number {
  if (!v || !atRest(v) || v.asking) return -1;
  const prompts = promptsIn(v), wait = last ? 2000 - (now - last.at) : 0;
  return last && prompts <= last.prompts && wait > 0 ? wait : 0;
}

/** The last reply failed or was cut off, and nothing went since: the messages behind it wait for you (three conversations'
 * queues went one by one into a provider that was down, P0 review). One you stopped is no failure. */
export function failedLast(v: View | null): boolean {
  const b = [...(v?.blocks ?? [])].reverse().find((x) => x.kind === "done" || went(x));
  return b?.kind === "done" && !b.ok && !b.stopped;
}

/** A message sent. `prompts`: how many of yours there were before it (null: an earlier one sent again, known by its words);
 * `from`: how many the view held as it went. */
type Sent = { text: string; prompts: number | null; from?: number };
/** Whether it is one of the view's: by its place among yours, or by its words among those that came since. */
export function there(v: View, f: Sent): boolean {
  const mine = v.blocks.filter(went), is = (b?: { text: string }) => b?.text.trim() === f.text.trim();
  return f.prompts === null ? is(mine[mine.length - 1]) : mine.length > f.prompts || mine.slice(f.from ?? f.prompts).some(is);
}
/** How many of yours come before the next one: those in the view, and those on their way that it does not hold yet (a first
 * message is on its way until its conversation has an id: counted in both, it left the second one standing twice). A command
 * counts for none, most add no message. */
export const askedBefore = (v: View | null | undefined, onWay: Sent[]) => promptsIn(v) + onWay.filter((f) => !f.text.startsWith("/") && !(v && there(v, f))).length;

/** A sent message is in its conversation, which is saved under its id with it: nothing is lost with the window any more. A
 * command that adds none is done with once idle for 2 s. Any other is not: a conversation that is only slow to start, or
 * hangs, stands idle too, and with tazuna quit then the message was gone (2027-01-01). It has to have been at work since
 * (`ran`), and come to rest without it. */
export function landed(v: View | null, f: Sent & { at: number; ran?: boolean }, now: number): boolean {
  if (!v) return false;
  return there(v, f) ? !!v.session_id : atRest(v) && now - f.at > 2000 && (!!f.ran || /^\/(?!agent\s)/.test(f.text));
}

/** Whether the view shows that message: as a turn, or waiting in the core behind a reply. */
export const shown = (v: View, f: Sent): boolean => queued(v).some((t) => t.trim() === f.text.trim()) || there(v, f);

/** A view whose core is gone: what it had written stays, and nothing in it runs or asks any more (it said "Working" for
 * good, P0 review). */
export const coreGone = (v: View, now = Date.now()): View => ({ ...v, activity: "Done", asking: null, paused: null, live: null, waiting: null, compacting: false, stopping: false,
  blocks: v.blocks.map((b) => (b.kind === "tool" && b.running ? { ...b, running: false, stopped: true } : "live" in b && b.live ? { ...b, live: false } : b)),
  tasks: v.tasks?.map((t) => (t.running ? { ...t, running: false, status: "stopped" } : t)),
  subagents: v.subagents?.map((s) => (s.status === "running" ? { ...s, status: "stopped" as const, stopping: false, ended_at: now } : s)) });

/** The messages waiting behind the reply now running (sent during it; the core holds them until claude takes them). */
export const queued = (v: View) => v.blocks.flatMap((b) => (b.kind === "prompt" && b.queued ? [b.text] : []));

/** The window the context's share is of, said whole: "136k usable (200k window)" where that is less than the model's (the
 * own loop's input room), else "the model's 200k window". */
export const windowSaid = (u: Pick<Usage, "contextMax" | "contextFull">) => (u.contextFull ? `${u.contextMax} usable (${u.contextFull} window)` : `the model's ${u.contextMax} window`);

/** Tokens said short: "514k", "1.2M". */
export const short = (n: number) => (n >= 1e6 ? `${+(n / 1e6).toFixed(1)}M` : n >= 1000 ? `${Math.round(n / 1000)}k` : `${n}`);
/** The share of the model's window from which the context is drawn in the warning colour (the bar and the percent: the
 * composer's strip, Stats, the status bar), and Claude's Compact button shows. */
export const CONTEXT_WARN = 85;
/** The Compact button shows (the strip's and the status bar's): the session takes /compact (the view's `compact`: the own
 * loop always, Claude where its claude lists it), the context is from CONTEXT_WARN of a known window, and no reply runs. */
export const compactable = (can: boolean | undefined, u: Pick<Usage, "contextPct" | "contextMax">, busy: boolean) => !!can && !!u.contextMax && u.contextPct >= CONTEXT_WARN && !busy;

export function usage(v: View): Usage {
  // a window the core does not know (null, core C9: a local model) has no share: "context 1% of 200k" was made up
  const win = v.context_window === null ? 0 : v.context_window ?? 200000;
  const k = short;
  const u = v.usage, read = u.input + u.cache_write + u.cache_read;
  return { contextPct: win ? Math.min(100, Math.round((100 * v.context) / win)) : 0, contextUsed: k(v.context), contextMax: win ? k(win) : "",
    contextFull: win && v.context_window_full ? k(v.context_window_full) : "",
    plan5h: v.limits ? Math.round(v.limits[0]) : null, plan5hReset: resetIn(v.limits_reset), planWeek: v.limits ? Math.round(v.limits[1]) : null,
    threadCost: v.cost, threadTurns: v.turns, cachedPct: read ? pct1(u.cache_read, read) : 0, saved: 0, today: v.cost, todayTurns: v.turns, todaySeries: [], balance: v.balance };
}

/** "in 2 h 14 min" until the plan's 5-hour window resets; empty when unknown or past. */
export function resetIn(at?: number | null, now = Date.now() / 1000): string {
  if (!at || at <= now) return "";
  const m = Math.round((at - now) / 60), h = Math.floor(m / 60);
  return h ? `in ${h} h ${m % 60} min` : `in ${m} min`;
}

/** What the composer's numbers say the conversation cost: [the value, its words, the tooltip], or nothing to say. A plan's
 * turns at API prices and not billed (the plan named on hover), or "not billed" where it has no reference price; a free
 * model's nothing; while a reply runs the Stats' "so far", the finished turns' sum where its calls bring no price, so the
 * part never goes and comes back (the review of design review 14: a paid reply after plan turns read "not billed"). */
export function costSaid(s: ReturnType<typeof stats>, choice: ModelChoice | undefined, busy: boolean, on?: string | null): [string, string, string] | null {
  const plan = s.plans.map(planName).join(", ") || planName(null), money = (n: number) => `${s.about ? "about " : ""}${usd(n)}`;
  if (s.noMoney) return ["not billed", `(${plan})`, `On your ${plan}: it has no reference price, not billed`];
  // live streaming on a non-priced coding plan (e.g. Qwen Cloud Token Plan, Mistral Vibe): show "not billed" right away
  // instead of "– so far" before snapping at turn end (review 24, D9)
  if (choice && choice.price === "plan" && choice.provider !== "Claude" && !s.cost && !s.done) {
    const p = planName(choice.provider);
    return ["not billed", `(${p})`, `On your ${p}: it has no reference price, not billed`];
  }
  if (choice && isFree(choice) && !s.cost) return ["free", /^https?:\/\/(localhost|127\.|\[::1\])/.test(choice.url ?? "") ? `on ${on ?? "this machine"}` : "", "Nothing paid"];
  if (busy) { const n = s.cost ?? s.done;
    // (no price yet, or a model server's none ever: nothing, not a dash; review 55)
    return !n ? null : s.planNow ? [money(n), "at API prices, not billed", `On your ${plan}: what it would cost at API prices so far, not billed`] : [money(n), "so far", "This conversation's cost so far"]; }
  if (s.cost && s.planOnly) return [money(s.cost), "at API prices, not billed", `On your ${plan}: what it would cost at API prices, not billed`];
  return s.cost ? [money(s.cost), "this chat", `This conversation's cost${s.how ? `, ${s.how}` : ""}`] : null;
}

/** A check of the composer's numbers' cost: `npx tsx -e 'import("./src/lib/fromView.ts").then(m => m.demoStrip())'`. */
export function demoStrip() {
  const done = (cost: number, o: object = {}) => ({ kind: "done", cost, run_cost: cost, secs: 5, ok: true, model: "claude-sonnet-5-5", plan: true, ...o });
  const call = (block: number, o: object = {}) => ({ block, fresh: 100, cached: 900, out: 50, first_ms: 800, tps: 40, total_ms: 2000, role: null, ...o });
  const view = (blocks: object[], calls: object[], activity = "Done", cost = 0) => ({ activity, blocks, calls, cost, context: 1000, usage: { input: 0, cache_write: 0, cache_read: 0, output: 0 } }) as unknown as View;
  const said = (v: View, busy: boolean, choice?: ModelChoice) => costSaid(stats(v, "all"), choice, busy)?.slice(0, 2).join(" ") ?? "none";
  const plan3 = [done(0.2), done(0.2), done(0.13)], p = { kind: "prompt", text: "go" };
  const cases: [string, string, string][] = [
    ["three Claude plan turns", said(view(plan3, [call(0), call(1), call(2)], "Done", 0.53), false), "$0.53 at API prices, not billed"],
    // the 2026-11-25 bug class: a paid reply after plan turns is "so far", never "not billed"
    ["then a paid reply running", said(view([...plan3, p], [call(0), call(1), call(2), call(4, { model: "deepseek-v4.1-flash", cost: 0.01 })], "Tool", 0.53), true), "$0.54 so far"],
    // calls with no model (Claude's Sonnet): no running sum, the finished turns' stays
    ["a reply running with no price yet", said(view([...plan3, p], [call(0), call(1), call(2), call(4)], "Tool", 0.53), true), "$0.53 so far"],
    ["the first reply running with no price", said(view([p], [call(1)], "Tool"), true), "none"],
    // the review of 2026-11-26: a reply running on the plan after plan turns is at API prices, not billed, as they are; after a
    // paid turn, or with a call not on the plan, "so far"
    ["a plan reply running after plan turns", said(view([...plan3, p], [call(0), call(1), call(2), call(4, { model: "claude-opus-5-5", cost: 0.01, plan: true })], "Writing", 0.53), true), "$0.54 at API prices, not billed"],
    ["the first plan reply running", said(view([p], [call(1, { model: "claude-opus-5-5", cost: 0.01, plan: true })], "Writing"), true), "$0.01 at API prices, not billed"],
    ["a plan reply running after a paid turn", said(view([done(0.02, { plan: false, provider: "DeepSeek" }), p], [call(0), call(2, { model: "claude-opus-5-5", cost: 0.01, plan: true })], "Writing", 0.02), true), "$0.03 so far"],
    ["a plan reply with a paid call", said(view([...plan3, p], [call(0), call(1), call(2), call(4, { model: "claude-opus-5-5", cost: 0.01, plan: true }), call(5, { model: "deepseek-v4.1-flash", cost: 0.01 })], "Tool", 0.53), true), "$0.55 so far"],
    // a recording listened to is paid for: the sum, and how much of it on hover
    ["plan turns and a paid subagent", costSaid(stats(view([...plan3, done(0.06, { helped: [["Mortera", 0.03, false], ["Claude", 0.01, true]] })], [call(0), call(1), call(2), call(3)], "Done", 0.59), "all"), undefined, false)!.join(" "), "$0.59 this chat This conversation's cost, $0.56 not\u00a0billed + $0.03 paid"],
    ["plan turns and a listener", costSaid(stats(view([...plan3, done(0.0305, { heard: [["SubRouter", 0.0005]] })], [call(0), call(1), call(2), call(3)], "Done", 0.5605), "all"), undefined, false)!.join(" "), "$0.56 this chat This conversation's cost, $0.56 not\u00a0billed + <$0.001 paid"],
    ["a plan with no reference price", said(view([done(0, { provider: "Z.ai Coding Plan", model: "glm-5.3" })], [call(0)]), false), "not billed (Z.ai Coding Plan)"],
    ["a local model", said(view([done(0, { plan: false, provider: "Ollama" })], [call(0)]), false, { model: "q", provider: "Ollama", price: "free", why_not: null, url: "http://localhost:11434/v1" }), "free on this machine"],
    ["paid", said(view([done(0.02, { plan: false, provider: "DeepSeek" })], [call(0)], "Done", 0.02), false), "$0.02 this chat"],
  ];
  const bad = cases.filter(([, got, want]) => got !== want).map(([what, got, want]) => `${what}: ${got} (wanted ${want})`);
  if (bad.length) throw new Error(bad.join("\n"));
  console.log("strip ok");
}
