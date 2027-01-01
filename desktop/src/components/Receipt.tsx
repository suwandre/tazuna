import { Fragment, type ReactNode } from "react";
import { Image } from "lucide-react";
import { andList, median, modelLabel, paidTo, pct1, pctText, tenths, usd, usdExact, writing, type Billing, type Call, type Lost, type Meta, type ToolStep } from "../lib/types";
import { asWords, fewer, share, type Cell, type Row, type Said } from "../lib/picture";
import { Mark } from "./Mark";
import { CopyWords, useCopy } from "./Copied";

/** A row number's column, as wide as the largest number and a gap: a fixed 16-20 px ran "111" into the title (the user,
 * design review 14). */
const gutter = (most: number) => ({ minWidth: `${String(Math.max(1, most)).length + 1}ch` });

// The receipt (design review 11, variant A of mockups/v8.html): what an answer cost, itemised, on a slip of paper with a
// torn lower edge. No other harness shows the price of a reply honestly; here it is one faint line under every answer
// that opens into its model calls, and the conversation's own from the status bar. Real numbers only: a row whose number
// the core does not send is left out, never guessed.

/** What a turn would have cost with nothing read from the cache: its cost, with its cached tokens at the input price
 * instead of the cached one. Null where that cannot be told: no prices with the turn (none known, or several providers),
 * its subagents' calls in its cost, its cost not known. Its tokens at list prices were set beside a provider's billed
 * figure until design review 12 ("$1.00 without the cache" under a $0.70 total with nothing cached). */
export function withoutCache(t: { cost: number | null; cached?: number; billing?: Billing; subCalls?: number; basis?: Meta["basis"] }): number | null {
  const p = t.billing?.perM;
  return p && t.cost != null && t.cached != null && !t.subCalls && !t.basis ? t.cost + (t.cached * (p[0] - p[1])) / 1e6 : null;
}

/** How near a cost is: true, about (tazuna's estimate, or what the account went down by); "at least", counted at the
 * cheapest of the providers it may have run on; false, as told. Of several, in their order, the loosest (what one passed on
 * to the next is in the sum). */
export type Near = boolean | "at least";
export const nearOf = (...ts: { estimate?: boolean; basis?: Meta["basis"] }[]): Near => ts.some((t) => t.basis === "at_least") || ts[ts.length - 1]?.basis === "rest_next" ? "at least" : ts.some((t) => t.estimate || t.basis);
/** A price in words: "about" where it is tazuna's estimate (nobody reported one), "not known" where nobody can tell (never
 * $0 for that). `exact`: a slip's own cell, the figure as it is (`usdExact`); else said short (`usd`). */
export const priceSaid = (cost: number | null, near?: Near, exact = false) => (cost == null ? "not known" : `${near === "at least" ? "at least " : near ? "about " : ""}${(exact ? usdExact : usd)(cost)}`);

type Aside = Pick<Meta, "heard" | "helped" | "billing">;
/** What each was paid for: as the sum says it, and as a row's name. */
const ASIDE: Record<string, [string, string]> = { hear: ["listening", "Listening to a recording"], see: ["looking at pictures", "Looking at a picture"], make: ["what was made", "What was made"] };
const asideFor = (what?: string) => ASIDE[what ?? "hear"] ?? ASIDE.hear;
/** What was paid beside a turn's own model, to whom and for what: models asked for one job (Settings, Models by job) and
 * subagents on other models (`/build`). In its cost, never the plan's nor its own provider's part, and no call of its own. */
const besides = (t: Aside): [who: string, n: number, what: string][] =>
  [...(t.heard ?? []).map(([w, n, what]) => [w, n, asideFor(what)[0]] as [string, number, string]), ...(t.helped ?? []).filter((h) => !h[2]).map(([w, n]) => [w, n, "subagents"] as [string, number, string])];
/** All it was for, said once each: "for listening and for subagents". */
export const asideSaid = (t: Aside) => [...new Set(besides(t).map(([, , what]) => `for ${what}`))].join(" and ");
/** Subagents on a plan under a model that is paid for: at API prices, not billed. (Under one on the plan they are the plan's
 * part as its own calls are.) */
const plansToo = (t: Aside) => (t.billing?.plan === true ? [] : (t.helped ?? []).filter((h) => h[2]));
export const onPlanToo = (t: Aside) => plansToo(t).reduce((a, h) => a + h[1], 0);
/** Both: what of its cost is not its own model's. */
export const asideOf = (t: Aside) => besides(t).reduce((a, [, n]) => a + n, 0) + onPlanToo(t);
/** A turn's cost without that: what the plan or its provider had of it. */
export const ownOf = (t: Aside & Pick<Meta, "cost">) => (t.cost == null ? null : Math.max(0, t.cost - asideOf(t)));
/** What it went to, as a row's name. */
const asideName = (t: Aside) => [...new Set((t.heard ?? []).map(([, , what]) => asideFor(what)[1])), asideOf(t) > (t.heard ?? []).reduce((a, [, n]) => a + n, 0) ? "Subagents" : ""].filter(Boolean).join(", ") || "Subagents";

/** Why a total is "about" or not known, and what is not in it: calls whose cost is not known, tries the provider may have
 * billed. */
export function gaps(m: { cost: number | null; estimate?: boolean; basis?: Meta["basis"]; billing?: Billing; uncounted?: number; unknownCalls?: number }): string[] {
  const n = m.unknownCalls ?? 0, t = m.uncounted ?? 0, who = m.billing?.provider ?? "The provider";
  return [
    m.basis === "at_least" ? `${who} picks who answers and doesn't say what it charged: counted at the cheapest price there. It may have cost more.`
      : m.basis === "rest_next" ? `The next message went out before ${who} had booked all of this one: the rest is in that one's cost.`
      : m.basis === "balance" ? `${who} doesn't say what a call cost. Your balance there went down by this much while the reply ran, anything else you ran on it included.` : "",
    m.cost == null ? "No cost was reported for this turn, and tazuna has no list prices for its model." : m.estimate ? "No cost was reported for this turn: an estimate at list prices." : "",
    n ? `${n} call${n === 1 ? "'s cost is" : "s' costs are"} not known (no usage reported, or cut off by a stop): not in the total.` : "",
    t ? `${t} ${t === 1 ? "try is" : "tries are"} not in the total (sent again after an empty or timed-out reply; the provider may bill ${t === 1 ? "it" : "them"}).` : "",
  ].filter(Boolean);
}

/** What one provider was paid: its name, how much, how near that is, and what the slip says in place of $0 where some of it
 * cannot be told ("Free on SubRouter" stood under turns whose cost nobody knew, review 55). */
type Paid = [who: string, n: number, near: Near, gap?: "not known" | "not reported"];
const paidSaid = ([who, n, near, gap]: Paid): [string, string] => [`${n === 0 && !gap ? "Free on" : "Paid to"} ${who}`, (n === 0 && gap) || priceSaid(n, near)];
/** No turn's cost is known, and nothing else was counted. */
const dark = (s: { unknown: number; total: number }, turns: unknown[]) => turns.length > 0 && s.unknown === turns.length && s.total === 0;

/** A conversation's sums from its turns: the plan's part and each provider's, where every turn says how it was paid;
 * `known` is false as soon as one turn (or a part still running) does not, and then only the total stands. A turn whose
 * cost is not known adds nothing (nor is it in the core's total) and is counted in `unknown`. */
export function sumsOf(turns: Turn[], rest = 0): { total: number; known: boolean; plan: number; paid: Paid[]; bare: number | null; about: Near; unknown: number; unknownCalls: number; uncounted: number } {
  const cost = (t: Turn) => t.cost ?? 0;
  const total = turns.reduce((a, t) => a + cost(t), 0) + rest, known = rest === 0 && turns.length > 0 && turns.every((t) => t.billing && (t.billing.plan === true || paidTo(t.billing)));
  const paid = new Map<string, number>();
  let plan = 0;
  // a turn that changed provider inside it is paid to both, together ("SubRouter and OpenRouter")
  const to = (who: string, n: number) => paid.set(who, (paid.get(who) ?? 0) + n);
  if (known) for (const t of turns) { const own = ownOf(t) ?? 0; if (t.billing!.plan) plan += own; else to(paidTo(t.billing)!, own); plan += onPlanToo(t); besides(t).forEach(([who, n]) => to(who, n)); }
  const bares = turns.map(withoutCache), bare = known && bares.every((b) => b != null) ? bares.reduce((a, b) => a! + b!, 0) : null;
  const sum = (f: (t: Turn) => number | undefined) => turns.reduce((a, t) => a + (f(t) ?? 0), 0);
  // each part by its own: one provider's estimate made every line "about"
  const near = (who: string) => nearOf(...turns.filter((t) => t.billing && paidTo(t.billing) === who));
  const gap = (who: string) => { const of = turns.filter((t) => t.billing && paidTo(t.billing) === who); return !of.length ? undefined : of.every((t) => t.cost == null) ? "not known" : of.some((t) => t.cost == null || t.unknownCalls) ? "not reported" : undefined; };
  return { total, known, plan, paid: [...paid].map(([who, n]) => [who, n, near(who), gap(who)]), bare, about: nearOf(...turns), unknown: turns.filter((t) => t.cost == null).length,
    unknownCalls: sum((t) => t.unknownCalls), uncounted: sum((t) => t.uncounted) };
}

export function demoReceipt() {
  const plan: Billing = { plan: true }, sub: Billing = { plan: false, provider: "SubRouter", perM: [0.14, 0.014, 0.56] }, two: Billing = { plan: false, providers: ["SubRouter", "OpenRouter"] };
  const t = (cost: number | null, billing?: Billing, more: Partial<Turn> = {}): Turn => ({ title: "", secs: 1, cost, in: 1_000_000, cached: 1_000_000, out: 500_000, billing, ...more });
  const near = (a: number | null, b: number) => a != null && Math.abs(a - b) < 1e-9;
  const moved = sumsOf([t(0.02, sub), t(0.04, two)]);
  const mixed = sumsOf([t(0.5, plan), t(0.02, sub), t(0.03, sub)]), old = sumsOf([t(0.5, plan), t(0.02)]), running = sumsOf([t(0.5, plan)], 0.1), paid = sumsOf([t(0.02, sub)]);
  const stopped = sumsOf([t(0.18, { plan: false, provider: "Anthropic API", perM: [4, 0.4, 20] }, { estimate: true }), t(null, plan, { estimate: true }), t(0.01, sub, { unknownCalls: 1, uncounted: 2 })]);
  const ok =
    // without the cache: the turn's cost with its cached tokens at the input price, not its tokens at list prices beside a
    // billed figure ($0.70 billed, 30% under the list, nothing cached: $0.70, not $1.00)
    near(withoutCache(t(0.7, { plan: false, provider: "X", perM: [0.6, 0.06, 0.8] }, { cached: 0 })), 0.7) && near(withoutCache(t(0.02, sub)), 0.146)
    && withoutCache(t(0.02, sub, { subCalls: 2 })) === null && withoutCache(t(0.02, two)) === null && withoutCache(t(null, sub)) === null && withoutCache(t(0.02, { plan: false, provider: "X" })) === null
    // a plan turn and two paid ones: each part on its own, and the total is their sum
    && mixed.known && near(mixed.plan, 0.5) && mixed.paid.length === 1 && mixed.paid[0][0] === "SubRouter" && near(mixed.paid[0][1], 0.05) && near(mixed.total, 0.55) && mixed.bare === null
    // one turn that does not say how it was paid, or a part still running: the total alone
    && !old.known && near(old.total, 0.52) && !running.known && near(running.total, 0.6)
    && paid.known && near(paid.bare, 0.146) && !sumsOf([]).known
    // a turn on two providers (a route switch inside it): paid to both, no price list, so no line without the cache
    && paidTo(two) === "SubRouter and OpenRouter" && paidTo({ plan: false, providers: ["A", "B", "C"] }) === "A, B, and C" && paidTo(plan) === undefined
    && moved.known && moved.paid.map(([w]) => w).join("|") === "SubRouter|SubRouter and OpenRouter" && moved.bare === null
    // a `plan` the core did not send is not known: nobody is named as paid, and the conversation's parts are not split
    && paidTo({ provider: "SubRouter" }) === undefined && !sumsOf([t(0.02, { provider: "SubRouter" })]).known
    // a stopped turn's estimate is about; a cost nobody can tell is neither $0 nor in the total; what is not in it is said
    && stopped.about && stopped.unknown === 1 && near(stopped.total, 0.19) && stopped.unknownCalls === 1 && stopped.uncounted === 2 && stopped.bare === null
    && priceSaid(0.18, true) === "about $0.18" && priceSaid(null) === "not known" && priceSaid(0) === "$0"
    && gaps({ cost: 0, unknownCalls: 1, uncounted: 2 }).join(" ") === "1 call's cost is not known (no usage reported, or cut off by a stop): not in the total. 2 tries are not in the total (sent again after an empty or timed-out reply; the provider may bill them)."
    && gaps({ cost: null, estimate: true })[0].startsWith("No cost was reported for this turn, and tazuna has no list prices") && gaps({ cost: 0.1 }).length === 0
    // a provider that names no cost: at least, or by the balance, and only its own line says so
    && nearOf({ basis: "rest_next" }) === "at least" && nearOf({ basis: "rest_next" }, { basis: "balance" }) === true && nearOf({ basis: "balance" }, { basis: "rest_next" }) === "at least"
    && nearOf({ basis: "at_least" }, { estimate: true }) === "at least" && nearOf({ basis: "balance" }) === true && nearOf({}) === false
    && priceSaid(0.18, "at least") === "at least $0.18" && gaps({ cost: 1, basis: "at_least", billing: sub })[0].startsWith("SubRouter picks who answers")
    && sumsOf([t(0.02, sub, { basis: "at_least" }), t(0.03, { plan: false, provider: "OpenRouter" })]).paid.map((p) => p[2]).join() === "at least,false"
    && withoutCache(t(0.02, sub, { basis: "balance" })) === null && note([], 0, false, true) === "The rows are at the cheapest price there."
    && note([], 0) === undefined && note([{ estimate: false }], 3) === "3 subagent calls are in the total, not in the rows."
    && note([{ estimate: true }], 1) === "1 subagent call is in the total, not in the rows; the rows are at list prices."
    && note([{ estimate: true }], 0, true) === "The total is the CLI's exact one; the rows are at list prices.";
  // a recording listened to on the way: paid, on a plan too, and by its own name beside the turn's provider
  const ears = sumsOf([t(0.5002, plan, { heard: [["SubRouter", 0.0002]] }), t(0.0203, sub, { heard: [["SubRouter", 0.0002], ["Mortera", 0.0001]] })]);
  if (!near(ears.plan, 0.5) || !near(ears.total, 0.5205) || ears.paid.map(([w, n, , gap]) => `${w} ${n.toFixed(4)} ${gap ?? ""}`).join("|") !== "SubRouter 0.0204 |Mortera 0.0001 ") throw new Error(`receipt, listened to: ${JSON.stringify(ears)}`);
  // subagents on other models (/build): paid ones by name on a plan too; the plan's under a paid model are not billed; under
  // a model on the plan they are its own part
  const crew = sumsOf([t(0.53, plan, { helped: [["Mortera", 0.03, false]] }), t(0.7, plan, { helped: [["Claude", 0.2, true]] }), t(0.42, sub, { helped: [["Claude", 0.4, true], ["Mortera", 0.01, false]] })]);
  if (!near(crew.plan, 1.6) || !near(crew.total, 1.65) || crew.paid.map(([w, n]) => `${w} ${n.toFixed(2)}`).join("|") !== "Mortera 0.04|SubRouter 0.01") throw new Error(`receipt, subagents: ${JSON.stringify(crew)}`);
  if (!ok) throw new Error(`receipt: ${JSON.stringify([mixed, old, running, paid, moved, stopped])}`);
  // why a call read nothing from the cache: under its row; what came again and again and nobody can help is one line
  const gone: Lost = { why: "gone", idleMs: 1200 }, says = [lostSaid({ why: "pause", idleMs: 15_720_000 }, 0), lostSaid({ why: "pause", idleMs: null }, 0), lostSaid(gone, 9000), lostSaid({ why: "model", idleMs: 1 }, 0), lostSaid({ why: "provider", idleMs: 1 }, 0)].join("|");
  if (says !== "Nothing cached: 4 h 22 min since the last step, too long for the provider’s cache|Nothing cached: too long since the last step for the provider’s cache|Little cached: the provider no longer had it, 1 s after the last step|Nothing cached: the step before ran on another model|Nothing cached: the step before went to another provider"
    || [0.2, 59.6, 2520, 3590, 90_000, 259_200].map((s) => pause(s * 1000)).join() !== "1 s,1 min,42 min,1 h,25 h,3 days") throw new Error(`receipt, no cache: ${says}`);
  const rows = lostRows([{ cached: 0, lost: { why: "pause", idleMs: 3_600_000 } }, { cached: 5 }, { cached: 0, lost: gone }, { cached: 0, lost: gone }, { cached: 0, lost: gone }]);
  if (rows.under.map((u) => (u ? 1 : 0)).join("") !== "10000" || rows.note !== "For 3 of the 5 calls the provider no longer had the cache moments after the step before." || lostRows([{ cached: 0, lost: gone }]).under[0] == null || lostRows([{ cached: 0 }]).note) throw new Error(`receipt, no cache: ${JSON.stringify(rows)}`);
  demoPictures(t, plan, sub);
  console.log("receipt ok");
}

/** The two pictures' words: the same figures as their slips, no word of the user's unless it is marked as theirs. */
function demoPictures(t: (cost: number | null, billing?: Billing, more?: Partial<Turn>) => Turn, plan: Billing, sub: Billing) {
  const must = (what: string, got: unknown, want: string) => { if (JSON.stringify(got) !== want && got !== want) throw new Error(`receipt's picture, ${what}: ${JSON.stringify(got)} (wanted ${want})`); };
  const call = (cost: number | null, model = "claude-opus-5-6", tools = "Read"): NonNullable<Meta["calls"]>[number] => ({ tools, fresh: 1000, cached: 9000, out: 200, cost, firstMs: 1, tps: 1, totalMs: 1, model });
  const m = (more: Partial<Meta>): Meta => ({ cost: 0.1746, tokens: 1, in: 20_000, cached: 18_000, out: 400, secs: 41, calls: [call(0.0873), call(0.0873, undefined, "")], billing: sub, ...more });
  const says = (meta: Meta, asked?: string) => answerSaid(meta, { asked, toolsSaid: "read 2 files, ran 3 commands", priced: !refless(meta.billing) });
  const a = says(m({}), "Fix the\n retry in ledger");
  must("the headline", [a.of, a.amount, a.near ?? ""].join("|"), "This answer cost|$0.175|");
  must("under it", a.said.join("|").replace(/\u00a0/g, "_"), "2 model calls with Opus 5.6 in 41 s|Read_2_files, ran_3_commands|Paid to SubRouter");
  must("its rows, the model named once", a.rows.map((r) => `${r.n} ${r.name} ${r.cells.join(" ")}`).join("|"), "1 Read 10.0k 9.0k,90.0% 200 $0.087|2 Answer 10.0k 9.0k,90.0% 200 $0.087");
  must("the total is the headline's", a.total?.cells[3], "$0.175");
  must("your words, apart", [a.asked, JSON.stringify({ ...a, asked: "" }).includes("ledger")].join("|"), "Fix the retry in ledger|false");
  must("two models, each by its row", says(m({ calls: [call(0.1), call(0.07, "glm-5.4", "")] })).rows.map((r) => r.name).join("|"), "Opus 5.6 Read|GLM-5.4 Answer");
  const many = says(m({ calls: Array.from({ length: 57 }, () => call(0.01)) }));
  must("many calls", [many.rows.length, many.rows[5].name, many.rows[5].cells[3], many.rows[9].n].join("|"), "10|48 more calls|$0.48|57");
  must("on a plan", says(m({ billing: plan })).said[2], "At Claude’s API prices. On the Claude plan, not billed");
  const none = says(m({ billing: { plan: true, provider: "Z.ai Coding Plan" }, cost: 0 }));
  must("a plan without prices", [none.of, none.amount, none.near ?? "", none.said[2], none.heads.join(" ")].join("|"), "This answer|Not billed||On the Z.ai Coding Plan, not billed|Call In Cached Out");
  must("free", [says(m({ cost: 0, billing: sub })).amount, says(m({ cost: 0, billing: sub })).said[2]].join("|"), "$0|Free on SubRouter");
  must("not reported", [says(m({ cost: 0, unknownCalls: 2 })).of, says(m({ cost: 0, unknownCalls: 2 })).amount, says(m({ cost: null })).amount].join("|"), "This answer|Not reported|Not known");
  must("an estimate", [says(m({ estimate: true })).near, says(m({ basis: "at_least" })).near].join("|"), "about|at least");
  const turn = (cost: number, title: string, b = sub) => t(cost, b, { title, calls: 3, secs: 60, models: ["claude-opus-5-6"], in: 1_000_000, cached: 900_000, out: 1000 }), chat = (turns: Turn[], rest = 0) => chatSaid(turns, sumsOf(turns, rest), rest, { notes: [] });
  const c = chat([turn(0.5, "Fix ledger"), turn(0.25, "Why?")]);
  must("a conversation", [c.of, c.amount, ...c.said].join("|"), "This conversation cost|$0.75|2 turns with Opus 5.6 in 2 min|2.0M in (90.0% cached), 2.0k out|Paid to SubRouter");
  must("its turns: yours, and a bar until you pick them", c.rows.map((r) => `${r.own} ${r.part} ${r.cells.join(" ")}`).join("|"), "true 1 3 1 min $0.50|true 0.5 3 1 min $0.25");
  must("one payer is said above, two stand below", [c.sums.length, chat([turn(0.5, "a", plan), turn(0.25, "b")]).sums.join("; ")].join("|"), "0|On the Claude plan,$0.50, not billed; Paid to SubRouter,$0.25");
  // nobody can tell: no "$0", and nothing was free
  const lost = chat([t(null, sub, { title: "a" }), t(null, sub, { title: "b" })]), half = chat([t(null, sub, { title: "a" }), turn(0, "b")]);
  must("no cost known", [lost.of, lost.amount, lost.said[lost.said.length - 1], lost.rows.map((r) => r.cells[2]).join(), half.amount, half.said[half.said.length - 1]].join("|"), "This conversation|Not known|Paid to SubRouter|–,–|$0|Paid to SubRouter");
  must("a reply under way", chat([turn(0.5, "a")], 0.02).rows.map((r) => r.name).join("|"), "a|Not in a finished turn");
  must("a free one's bars are its times", chat([{ ...turn(0, "a"), secs: 30 }, turn(0, "b")]).rows.map((r) => r.part).join(), "0.5,1");
  const long = chat(Array.from({ length: 30 }, () => turn(0.1, "x")));
  const ears = says(m({ cost: 0.1748, heard: [["SubRouter", 0.0002]], billing: plan }));
  const eyes = m({ cost: 0.1748, heard: [["SubRouter", 0.0002], ["Mortera", 0.0009, "see"], ["Mortera", 0.01, "make"]], helped: [["X", 0.01, false]], billing: plan });
  must("what each was for", [says(eyes).rows[2].name, asideSaid(eyes), asideSaid(m({ cost: 1, heard: [["A", 0.1, "see"], ["B", 0.1, "see"]] }))].join("|"), "Listening to a recording, Looking at a picture, What was made, Subagents|for listening and for looking at pictures and for what was made and for subagents|for looking at pictures");
  must("one that listened", [ears.rows.length, ears.rows[2].name, ears.rows[2].cells.join(""), ears.total?.cells[3], ears.said[2]].join("|"), "3|Listening to a recording|$0.00020|$0.175|At Claude’s API prices. On the Claude plan, not billed");
  const crew = says(m({ cost: 0.1846, helped: [["SubRouter", 0.01, false]], billing: plan })), both = says(m({ cost: 0.1846, heard: [["X", 0.004]], helped: [["Claude", 0.006, true]], billing: { plan: false, provider: "Mortera" } }));
  must("one with subagents", [crew.rows[2].name, crew.rows[2].cells.join(""), crew.said[2], both.rows[2].name, both.rows[2].cells.join(""), both.said[2]].join("|"), "Subagents|$0.01|At Claude’s API prices. On the Claude plan, not billed|Listening to a recording, Subagents|$0.01|Paid to Mortera");
  must("a long one", [long.rows.length, long.rows[5].name, long.rows[5].cells.join(" ")].join("|"), "10|21 more turns|63 21 min $2.10");
}

export const tok = (n: number) => (n >= 1e6 ? `${(n / 1e6).toFixed(1)}M` : n >= 1000 ? `${(n / 1000).toFixed(1)}k` : `${n}`);
/** "41 s", "2 min 5 s"; "<1 s" under a second: the core's time is its own run's, without the model's start, and a quick
 * local answer of 0.25 s read "0 s" (design review 12) */
export const dur = (secs: number) => {
  if (secs < 1) return "<1 s";
  const s = Math.round(secs);
  // an hour and more in hours and minutes ("1 h 38 min", not "98 min 35 s": the slip's column ran past its edge)
  if (s >= 3600) { const m = Math.round((s % 3600) / 60), h = Math.floor(s / 3600) + (m === 60 ? 1 : 0); return m % 60 ? `${h} h ${m} min` : `${h} h`; }
  return s < 60 ? `${s} s` : s % 60 ? `${Math.floor(s / 60)} min ${s % 60} s` : `${s / 60} min`;
};
/** A pause: "12 s", "42 min", "4 h 22 min", "3 days" (the terminal's, session.rs `pause_str`). */
const pause = (ms: number) => {
  const s = Math.round(ms / 1000), m = Math.round(ms / 60_000);
  return s < 60 ? `${Math.max(1, s)} s` : m < 60 ? `${m} min` : m >= 2880 ? `${Math.floor(m / 1440)} days` : m % 60 ? `${Math.floor(m / 60)} h ${m % 60} min` : `${m / 60} h`;
};
/** Why a call found next to nothing in the provider's cache, in the terminal's words (session.rs `Lost::said`). */
export function lostSaid({ why, idleMs }: Lost, cached: number): string {
  const t = idleMs == null ? "" : pause(idleMs);
  return `${cached ? "Little" : "Nothing"} cached: ${why === "pause" ? `${t ? `${t} since the last step, too long` : "too long since the last step"} for the provider’s cache`
    : why === "model" ? "the step before ran on another model" : why === "provider" ? "the step before went to another provider" : `the provider no longer had it${t ? `, ${t} after the last step` : ""}`}`;
}
/** The calls whose reason stands under their row: all of them, but for one that cannot be helped and came again and again
 * (`gone` more than twice), which is then one line under the table. */
export function lostRows(calls: Pick<Call, "lost" | "cached">[]): { under: (string | undefined)[]; note?: string } {
  const gone = calls.filter((c) => c.lost?.why === "gone").length, many = gone > 2;
  return { under: calls.map((c) => (c.lost && !(many && c.lost.why === "gone") ? lostSaid(c.lost, c.cached) : undefined)),
    note: many ? `For ${gone} of the ${calls.length} calls the provider no longer had the cache moments after the step before.` : undefined };
}
const took = (ms: number | null) => (ms == null ? "" : ms < 10_000 ? tenths(ms / 1000) : dur(Math.round(ms / 1000)));

const th = "border-b border-line pb-[5px] text-[11.5px] font-medium text-faint";
const num = "whitespace-nowrap pl-3 pt-1 text-right", head = "whitespace-nowrap pl-3 text-right", first = "truncate pt-1";
// the totals row: under a rule, a little apart
const tot = "whitespace-nowrap border-t border-line pl-3 pt-[5px] text-right";
// the columns a narrow slip leaves out, speed first (the user, 2026-11-25): by the slip's own width, where the call's name
// would have under ~120 px (the Call column takes what the numbers leave, and is cut)
const speed = "@max-[500px]:hidden", ttft = "@max-[430px]:hidden";
/** "219 t/s": the user's way, never "/s" or "tok/s" (2026-11-25) */
export const perSec = (tps: number) => `${Math.round(tps)} t/s`;
/** A cached count, its share of the input small and faint beside it ("10.8k 99.8%"); nothing cached is a faint 0 (every
 * first call said "0 0%", review 55). */
const Cached = ({ part, whole }: { part: number; whole: number }) => (part ? <>{tok(part)}<span className="ml-1 text-[11px] font-normal text-faint">{pctText(pct1(part, whole))}%</span></> : <span className="font-normal text-faint">0</span>);

/** The slip itself: its title beside the mark, a word on the right, the rows, the sums under a dashed rule. `float`: over
 * the window (the conversation's, from the status bar), on the popover's fill with its shadow. */
export function Slip({ title, right, float, wide, children }: { title: string; right?: ReactNode; float?: boolean;
  /** an answer's, with its time to first token and speed (the user, 2026-11-25): wider, its own width deciding which
   * columns fit (`@container`) */
  wide?: boolean; children: ReactNode }) {
  return (
    <div className={`tz-slip-wrap ${float ? "float" : ""} ${wide ? "wide" : ""}`}>
      <div className="tz-slip @container text-[12.5px] tabular-nums text-ink-2">
        <div className="flex items-center justify-between text-[12px] text-faint">
          <span className="inline-flex items-center gap-[7px] text-[12.5px] font-medium text-ink"><Mark size={20} />{title}</span>{right != null && <span>{right}</span>}</div>
        {children}
      </div>
    </div>
  );
}

export const Rule = () => <div className="mb-[7px] mt-[9px] border-t border-dashed border-line-strong" />;
export const Sum = ({ what, children, quiet, strong }: { what: string; children: ReactNode; quiet?: boolean; strong?: boolean }) => (
  <div className={`flex justify-between gap-4 py-px ${quiet ? "text-faint" : ""}`}><span>{what}</span><span className={strong ? "font-semibold text-ink" : ""}>{children}</span></div>
);

/** Whose plan a turn ran on: the provider a plan's own loop names (core: Mistral Vibe's key, the user, 2026-11-25), else
 * Claude's (the core names no provider on the Claude plan). */
const planOf = (b: Billing) => b.provider ?? "Claude";
/** "On your Mistral Vibe plan", "On your Z.ai Coding Plan": a name that says plan already is not given a second (the
 * terminal's plan_label). */
export const onYour = (plan: string) => `On your ${plan}${/ plan$/i.test(plan) ? "" : " plan"}`;
/** A plan's own loop with no reference price (its catalog lists none): the plan, no money, never "$0 at API prices" (the
 * user, 2026-11-25; the terminal says "on Mistral Vibe plan" alone). */
export const refless = (b?: Billing) => b?.plan === true && !!b.provider && !b.perM;

/** The sums under one answer's receipt, from how that turn itself was paid: on the plan its price at API prices and that
 * nothing was billed, to a provider what it was paid, and what the cache saved where that can be told. A turn that does
 * not say (older data) has its total alone: nothing is taken from the conversation's model of now. An estimate says
 * "about", a cost nobody can tell is no amount, and what is not in the total is said under it. */
function Sums({ meta, note, rows }: { meta: Meta; /** why the rows above do not add up to the total */ note?: string;
  /** the rows' own totals row says the price already: a bare "Total" under it would say it twice (design review 14) */
  rows?: boolean }) {
  const { billing } = meta, cost = meta.cost, own = ownOf(meta), bare = withoutCache(meta), heard = besides(meta), free = plansToo(meta);
  // a provider that reported no usage for any call: not "Paid to X $0"
  const said = own === 0 && meta.unknownCalls ? "not reported" : priceSaid(own, nearOf(meta));
  const notes = [note, ...gaps(meta)].filter(Boolean), cheaper = bare != null && cost != null && bare > cost * 1.005;
  if (rows && billing?.plan !== true && !paidTo(billing) && !notes.length && !cheaper && !heard.length && !free.length) return null;
  return <>
    <Rule />
    {/* any plan as Claude's (mockups/v11.html, the user, 2026-11-25): its total at the provider's API prices, and that the
        plan paid ("Paid $0" under it said the same again); a plan's own loop without a reference price has the plan alone.
        A free model's turn is free on its provider: "Paid to Mortera $0" said a payment that was not (review 18) */}
    {billing?.plan === true ? <>
      {!refless(billing) && <Sum what={`${heard.length ? planOf(billing) : "Total"} at ${heard.length ? "" : `${planOf(billing)}'s `}API prices`} strong>{said}</Sum>}
      <Sum what={onYour(planOf(billing))} quiet>not billed</Sum>
    </> : paidTo(billing) ? <Sum what={`${own === 0 && !meta.unknownCalls ? "Free on" : "Paid to"} ${paidTo(billing)}`} strong>{said}</Sum> : !rows && <Sum what="Total" strong>{said}</Sum>}
    {/* on a plan too: a listener is a provider's, never the plan's, and so is a subagent on another provider's model */}
    {heard.map(([who, n, what]) => <Sum key={what + who} what={`Paid to ${who} for ${what}`}>{usdExact(n)}</Sum>)}
    {free.map(([who, n]) => <Sum key={who} what={`Subagents on the ${who} plan, not billed`} quiet>{usdExact(n)}</Sum>)}
    {notes.map((n) => <div key={n} className="pt-px text-[11.5px] text-faint">{n}</div>)}
    {cheaper && (() => {
      const saved = bare! - cost!, paidPct = Math.max(2, Math.min(98, (cost! / bare!) * 100));
      return (
        <>
          <Rule />
          <div className="pt-0.5">
            <div className="flex justify-between gap-4 text-[12px]">
              <span className="font-medium text-ok">Saved {priceSaid(saved, nearOf(meta))} with cache</span>
              <span className="text-faint">{priceSaid(bare, nearOf(meta))} without cache</span>
            </div>
            <div aria-hidden="true" className="mt-1 flex h-[5px] overflow-hidden rounded-[3px] bg-field">
              <i className="block h-full bg-live" style={{ width: `${paidPct}%` }} />
              <i className="block h-full bg-[color-mix(in_srgb,var(--ok)_45%,transparent)]" style={{ width: `${100 - paidPct}%` }} />
            </div>
          </div>
        </>
      );
    })()}
  </>;
}

/** One-click plain-text copy of the itemized receipt for PRs or cost reports (review 24, S5), and the receipt as a picture
 * (review 55). On a narrow slip the second is its mark alone. */
function TakeReceipt({ text, picture }: { text: string; picture: () => Said }) {
  const [done, copy] = useCopy("Could not copy the receipt. Check clipboard access.");
  const button = "inline-flex h-6 items-center rounded px-1.5 text-[11.5px] text-muted hover:bg-hover hover:text-ink";
  return (
    <span className="ml-2 inline-flex">
      <button type="button" tabIndex={0} onClick={() => copy(text)} title="Copy the receipt as text" className={button}><CopyWords done={done != null} size={11} /></button>
      <button type="button" tabIndex={0} onClick={() => share(picture())} title="The receipt as a picture, to share" aria-label="As a picture…" className={`${button} gap-1`}><Image size={12} strokeWidth={1.5} /><span className="@max-[360px]:hidden">Picture…</span></button>
    </span>
  );
}

// The same receipt as a picture to share (lib/picture.ts): for other eyes, so nothing of it is the user's own words unless
// they pick that there, and a plan is "the Claude plan", not yours.
const MOST = 10;
const nearWord = (n: Near) => (n === "at least" ? "at least" : n ? "about" : undefined);
/** Which models answered: "Opus 5.6", "GLM 5.4 and Opus 5.6", "4 models". */
const modelsSaid = (ids: (string | undefined)[]) => { const l = [...new Set(ids.filter((i): i is string => !!i).map(modelLabel))]; return l.length > 2 ? `${l.length} models` : andList(l); };
const someCalls = (n: number, what = "model call") => `${n} ${what}${n === 1 ? "" : "s"}`;
/** Who paid for one turn: "Paid to OpenRouter", "Free on Mortera", "At Claude's API prices. On the Claude plan, not billed". */
function payer(m: Pick<Meta, "billing" | "cost" | "unknownCalls" | "heard" | "helped">): string {
  const { billing: b } = m, cost = ownOf(m), who = paidTo(b);
  if (b?.plan === true) return `${refless(b) ? "" : `At ${planOf(b)}’s API prices. `}${onYour(planOf(b)).replace("your", "the")}, not billed`;
  return who ? `${cost === 0 && !m.unknownCalls ? "Free on" : "Paid to"} ${who}` : "";
}
const amountOf = (m: Pick<Meta, "billing" | "cost" | "unknownCalls" | "heard" | "helped">) => (refless(m.billing) && !asideOf(m) ? "Not billed" : m.cost === 0 && m.unknownCalls ? "Not reported" : m.cost == null ? "Not known" : usd(m.cost));
/** Each part of a list held together where it breaks into lines: never "ran" on one and "14 commands" on the next. */
const held = (list: string) => list.split(", ").map((p) => p.replace(/ /g, "\u00a0")).join(", ");
/** "This answer cost" over an amount, "This answer" over words. */
const ofSaid = (what: string, amount: string) => (/\d/.test(amount) ? `${what} cost` : what);
const cachedCell = (part: number, whole: number): Cell => (part ? [tok(part), `${pctText(pct1(part, whole))}%`] : "0");
/** What the cache spared, where it can be told and is worth a word. */
const spared = (cost: number | null, bare: number | null, near: Near): Said["saved"] =>
  bare != null && cost != null && bare > cost * 1.005 ? { said: `Saved ${priceSaid(bare - cost, near)} with cache`, bare: `${priceSaid(bare, near)} without cache`, part: cost / bare } : undefined;

/** One answer's: its model calls with what each read and wrote. Many are the first and the last ones, the others in one row. */
export function answerSaid(meta: Meta, more: { asked?: string; toolsSaid?: string; note?: string; priced: boolean }): Said {
  const calls = meta.calls ?? [], models = modelsSaid(calls.map((c) => c.model)), one = new Set(calls.map((c) => c.model)).size < 2;
  const cells = (cs: typeof calls): Cell[] => {
    const add = (f: (c: (typeof calls)[number]) => number) => cs.reduce((a, c) => a + f(c), 0), input = add((c) => c.fresh + c.cached);
    return [tok(input), cachedCell(add((c) => c.cached), input), tok(add((c) => c.out)), ...(more.priced ? [cs.every((c) => c.cost == null) ? "–" : usdExact(add((c) => c.cost ?? 0))] : [])];
  };
  // (every call on one model: it is named once, under the amount)
  const rows = calls.map((c, i): Row & { of: typeof calls } => ({ n: `${i + 1}`, name: [one ? "" : modelLabel(c.model), c.role || c.tools || "Answer"].filter(Boolean).join(" "), cells: cells([c]), of: [c] }));
  const said = [calls.length ? `${someCalls(calls.length)}${models ? ` with ${models}` : ""} in ${dur(meta.secs)}` : `In ${dur(meta.secs)}`, more.toolsSaid ? held(more.toolsSaid[0].toUpperCase() + more.toolsSaid.slice(1)) : "", payer(meta)].filter(Boolean);
  // what listened to a recording, and subagents on other models, are a row of their own, and in the total
  const heard = more.priced ? asideOf(meta) : 0, all = cells(calls);
  if (heard) all[3] = usdExact(calls.reduce((a, c) => a + (c.cost ?? 0), heard));
  return { of: ofSaid(meta.compaction === "only" ? "Compacting the conversation" : "This answer", amountOf(meta)), at: meta.endedAt, asked: more.asked ? asWords(more.asked) : undefined, amount: amountOf(meta), near: (refless(meta.billing) && !asideOf(meta)) || meta.cost == null || (meta.cost === 0 && meta.unknownCalls) ? undefined : nearWord(nearOf(meta)), said,
    heads: calls.length ? ["Call", "In", "Cached", "Out", ...(more.priced ? ["Price"] : [])] : [],
    rows: [...fewer(rows, MOST, (b) => ({ name: `${b.length} more calls`, faint: true, cells: cells(b.flatMap((r) => r.of)), of: [] })).map(({ of: _, ...r }) => r),
      ...(heard ? [{ name: asideName(meta), cells: ["", "", "", usdExact(heard)] }] : [])],
    total: calls.length > 1 || heard ? { name: "Total", cells: all } : undefined, sums: [],
    notes: [...(more.note ? [more.note] : []), ...gaps(meta)], saved: spared(meta.cost, withoutCache(meta), nearOf(meta)) };
}

/** A conversation's: its turns, by their share of the dearest until their words are picked. */
export function chatSaid(turns: Turn[], s: ReturnType<typeof sumsOf>, rest: number, more: { busy?: boolean; notes: string[] }): Said {
  // a free conversation's bars are its times
  const by = turns.some((t) => t.cost) ? (t: { cost: number | null; secs: number }) => t.cost ?? 0 : (t: { secs: number }) => t.secs, most = Math.max(...turns.map(by), 0) || 1;
  const price = (cost: number | null, near: Near) => (cost == null ? "–" : `${near ? "~" : ""}${usdExact(cost)}`);
  const rows = turns.map((t, i): Row & { of: Turn[] } => ({ n: `${i + 1}`, name: t.title, own: true, part: by(t) / most, cells: [t.calls ? `${t.calls}` : "–", dur(t.secs), refless(t.billing) && !asideOf(t) ? "not billed" : price(t.cost, nearOf(t))], of: [t] }));
  const add = (f: (t: Turn) => number | undefined, of = turns) => of.reduce((a, t) => a + (f(t) ?? 0), 0), input = add((t) => t.in), cached = add((t) => t.cached);
  const models = modelsSaid(turns.flatMap((t) => t.models ?? [])), plans = [...new Set(turns.flatMap((t) => (t.billing?.plan === true ? [planOf(t.billing)] : [])))];
  const onPlans = plans.length === 1 ? onYour(plans[0]).replace("your", "the") : "On plans";
  // one payer is said under the amount, several each on a line
  const parts: [string, string][] = !s.known ? [] : [...(plans.length ? [[onPlans, s.plan > 0 ? `${usd(s.plan)}, not billed` : "not billed"] as [string, string]] : []),
    ...s.paid.map(paidSaid)];
  const none = turns.length > 0 && turns.every((t) => refless(t.billing) && !asideOf(t));
  const said = [`${someCalls(turns.length, "turn")}${models ? ` with ${models}` : ""} in ${dur(add((t) => t.secs))}`, input ? `${tok(input)} in${cached ? ` (${pctText(pct1(cached, input))}% cached)` : ""}, ${tok(add((t) => t.out))} out` : "",
    parts.length !== 1 ? "" : plans.length ? `${none ? "" : `At ${plans.length === 1 ? `${plans[0]}’s ` : ""}API prices. `}${onPlans}, not billed` : parts[0][0]].filter(Boolean);
  const amount = none ? "Not billed" : dark(s, turns) ? "Not known" : usd(s.total);
  return { of: ofSaid("This conversation", amount), at: turns[turns.length - 1]?.endedAt, amount, near: none || dark(s, turns) ? undefined : nearWord(s.about), said, heads: ["Turn", "Calls", "Time", "Price"],
    rows: [...fewer(rows, MOST, (b) => { const of = b.flatMap((r) => r.of); return { name: `${of.length} more turns`, faint: true, cells: [`${add((t) => t.calls, of) || "–"}`, dur(add((t) => t.secs, of)), price(add((t) => t.cost ?? 0, of), nearOf(...of))], of: [] }; }).map(({ of: _, ...r }) => r),
      ...(rest > 0 ? [{ name: more.busy ? "Running now, so far" : "Not in a finished turn", faint: true, cells: ["", "", usdExact(rest)] }] : [])],
    sums: parts.length > 1 ? parts : [], notes: more.notes, saved: spared(s.total, s.bare, s.about) };
}

/** Why a reply's rows do not add up to its total: its subagents' calls are in the total and not among the rows (boss mode's
 * workers too), and claude's rows are at list prices against the CLI's exact total; the own loop's rows are what it was
 * charged. */
export function note(calls: { estimate?: boolean }[], subs: number, plan = false, balance = false): string | undefined {
  const listed = calls.some((c) => c.estimate);
  if (balance) return `The rows are at the cheapest price there${subs > 0 ? `; ${subs} subagent call${subs === 1 ? " is" : "s are"} in the total alone` : ""}.`;
  if (subs > 0) return `${subs} subagent call${subs === 1 ? " is" : "s are"} in the total, not in the rows${listed ? "; the rows are at list prices" : ""}.`;
  if (listed) return plan ? "The total is the CLI's exact one; the rows are at list prices." : "The total is as reported; the rows are at list prices.";
  return undefined;
}

/** One answer's receipt: a row per model call (its model and role where the core sends them, else what it called; its
 * input, the part read from the cache and its share, its output, its time to first token, its speed while writing, its
 * time, and its price where it was fixed when the call ended), the tools' own time, the totals, then the sums. */
export function AnswerSlip({ meta, tools = [], toolsSaid, asked }: { meta: Meta; tools?: ToolStep[]; /** the steps in words, "ran 2 commands, searched" */ toolsSaid?: string;
  /** your message it answered, for its picture */ asked?: string }) {
  const calls = meta.calls ?? [], ran = tools.filter((t) => t.kind !== "thinking" && t.kind !== "said");
  const toolMs = Math.round(ran.reduce((a, t) => a + t.secs, 0) * 1000);
  // a price per call only where each call brings its own (with its model); else the column would be an estimate at the
  // prices of the model the conversation runs on now, 20 to 100 times off after a change of model. A plan with no reference
  // price has none: its calls come at $0 (the core's [0,0,0]), never shown (the review of 2026-11-25)
  const priced = !refless(meta.billing) && calls.length > 0 && calls.every((c) => c.model);
  // the rows fall short of the total, or are off it by more than rounding: why, said under them
  const heard = asideOf(meta), off = priced && meta.cost != null && Math.abs(calls.reduce((a, c) => a + (c.cost ?? 0), heard) - meta.cost) > Math.max(0.0005, meta.cost * 0.005);
  // a narrow slip drops the speed first, then the time to first token; the cache's share stays (the user, 2026-11-25)
  const cols: [string, string, string?][] = [["In", "input tokens, the cached ones included"], ["Cached", "input tokens read from the cache, and their share of the input"], ["Out", "output tokens"],
    ["TTFT", "time to the first token", ttft], ["Speed", "output tokens a second while writing (after the first token)", speed], ["Time", "the whole call, the wait included"],
    ...(priced ? [["Price", "as charged when the call ended"] as [string, string]] : [])];
  const sum = (f: (c: (typeof calls)[number]) => number | null) => { const xs = calls.map(f).filter((x): x is number => x != null); return xs.length ? xs.reduce((a, b) => a + b, 0) : null; };
  const input = sum((c) => c.fresh + c.cached) ?? 0, cached = sum((c) => c.cached) ?? 0, med = median(calls.flatMap((c) => (c.firstMs == null ? [] : [c.firstMs]))), tps = writing(calls);
  const time = sum((c) => c.totalMs), charged = sum((c) => c.cost), price = heard ? (charged ?? 0) + heard : charged;
  // a compaction's turn says what it paid for: its title when that was all it did (a /compact), else a line under the rows
  // where the summary call has no row of its own (claude streams none of it; the own loop's is its "Compaction" row)
  const compacted = meta.compaction === "also" && !calls.some((c) => c.role === "Compaction") ? "Compacting the conversation is in the total, not in the rows." : undefined;
  const lost = lostRows(calls);
  const why = [off ? note(calls, meta.subCalls ?? 0, meta.billing?.plan === true, meta.basis === "balance") : undefined, compacted, lost.note].filter(Boolean).join(" ") || undefined;
  const copyText = [
    `tazuna receipt (${calls.length} call${calls.length === 1 ? "" : "s"}, ${dur(meta.secs)})`,
    ...calls.map((c, i) => `  ${i + 1}. ${c.model ? modelLabel(c.model) : "call"} ${c.role || c.tools || "Answer"} — ${tok(c.fresh + c.cached)} in (${tok(c.cached)} cached), ${tok(c.out)} out${priced && c.cost != null ? `, ${usdExact(c.cost)}` : ""}${lost.under[i] ? ` (${lost.under[i]![0].toLowerCase()}${lost.under[i]!.slice(1)})` : ""}`),
    ...(ran.length ? [`Tools: ${toolsSaid || ran.length} (${took(toolMs)})${heard ? `, ${usdExact(heard)}` : ""}`] : []),
    ...besides(meta).map(([who, n, what]) => `Paid to ${who} for ${what}: ${usdExact(n)}`),
    ...plansToo(meta).map(([who, n]) => `Subagents on the ${who} plan, not billed: ${usdExact(n)}`),
    `${heard && meta.billing ? meta.billing.plan ? planOf(meta.billing) : paidTo(meta.billing) ?? "Total" : "Total"}: ${refless(meta.billing) ? "not billed" : priceSaid(meta.billing ? ownOf(meta) : meta.cost, nearOf(meta))}${meta.billing?.plan && !refless(meta.billing) ? " at API prices, not billed" : ""}${meta.in ? ` (${tok(meta.in)} in, ${tok(meta.out ?? 0)} out)` : ""}`,
    ...gaps(meta), ...(why ? [why] : []),
  ].join("\n");
  return (
    <Slip wide title={meta.compaction === "only" ? "Compacting the conversation" : "Receipt"}
      right={<span className="inline-flex items-center gap-2"><span className="@max-[430px]:hidden">{calls.length ? `${calls.length} model call${calls.length === 1 ? "" : "s"}` : ""}</span>
        <span title="Elapsed time for the whole reply" className="font-medium text-ink-2">{dur(meta.secs)}</span><TakeReceipt text={copyText} picture={() => answerSaid(meta, { asked, toolsSaid, note: why, priced })} /></span>}>
      {calls.length > 0 ? (
        <table className="mt-2 w-full border-collapse">
          <thead><tr><th scope="col" className={`${th} w-full text-left`}>Call</th>
            {cols.map(([h, why, hide]) => <th key={h} scope="col" title={why} className={`${th} ${head} ${hide ?? ""}`}>{h}</th>)}</tr></thead>
          <tbody>
            {calls.map((c, i) => (<Fragment key={i}>
              <tr>
                <td className={`${first} max-w-0`} title={c.role === "Compaction" ? "It summarised the conversation" : c.tools || "It wrote the answer"}><span className="inline-block text-faint" style={gutter(calls.length)}>{i + 1}</span>
                  {c.model ? <>{modelLabel(c.model)} <span className="text-faint">{c.role || c.tools || "Answer"}</span></> : c.role || c.tools || "Answer"}</td>
                <td className={num}>{tok(c.fresh + c.cached)}</td><td className={num} title={c.lost && lostSaid(c.lost, c.cached)}><Cached part={c.cached} whole={c.fresh + c.cached} /></td><td className={num}>{tok(c.out)}</td>
                <td className={`${num} ${ttft}`}>{took(c.firstMs) || "–"}</td><td className={`${num} ${speed}`}>{c.tps ? perSec(c.tps) : "–"}</td>
                {/* what a narrow slip leaves out, on hover */}
                <td className={num} title={[c.firstMs != null && `first token after ${took(c.firstMs)}`, c.tps && `${perSec(c.tps)} while writing`].filter(Boolean).join(", ") || undefined}>{took(c.totalMs) || "–"}</td>
                {priced && <td className={num} title={c.cost == null ? "not known: no usage reported, or cut off by a stop" : undefined}>{c.cost == null ? "–" : usdExact(c.cost)}</td>}
              </tr>
              {lost.under[i] && <tr><td colSpan={8} className="text-faint"><span className="flex"><span className="flex-none" style={gutter(calls.length)} /><span className="text-[11.5px]">{lost.under[i]}</span></span></td></tr>}
            </Fragment>))}
            {ran.length > 0 && (
              <tr>
                <td className={`${first} max-w-0`} colSpan={4} title="The time the tools themselves took"><span className="inline-block" style={gutter(calls.length)} />Tools <span className="text-faint">{toolsSaid}</span></td>
                <td className={ttft} /><td className={speed} /><td className={num}>{took(toolMs)}</td>{priced && (heard ? <td className={num} title={`${asideName(meta)}: not this model’s, in the total`}>{usdExact(heard)}</td> : <td />)}
              </tr>
            )}
            {/* the sums of the rows: the cache's share overall, the middle time to first token, the speed over all the
                writing time, the time with the tools' (the user, 2026-11-25, mockups/v11.html) */}
            {calls.length + (ran.length ? 1 : 0) > 1 && (
              <tr className="font-medium text-ink">
                <td className="max-w-0 truncate border-t border-line pt-[5px]"><span className="inline-block" style={gutter(calls.length)} />Total</td>
                <td className={tot}>{tok(input)}</td><td className={tot}><Cached part={cached} whole={input} /></td><td className={tot}>{tok(sum((c) => c.out) ?? 0)}</td>
                <td className={`${tot} ${ttft}`} title="the median of the calls">{med == null ? "–" : <>{took(med)}<span className="ml-1 text-[11px] font-normal text-faint">med</span></>}</td>
                <td className={`${tot} ${speed}`}>{tps ? perSec(tps) : "–"}</td>
                <td className={tot}>{time == null && !ran.length ? "–" : took((time ?? 0) + toolMs)}</td>
                {priced && <td className={tot}>{price == null ? "–" : usdExact(price)}</td>}
              </tr>
            )}
          </tbody>
        </table>
      // a reply without its calls (an older saved one) still knows how long its tools took
      ) : ran.length > 0 && <div className="mt-2 flex justify-between gap-4" title="The time the tools themselves took"><span className="min-w-0 truncate">Tools <span className="text-faint">{toolsSaid}</span></span><span>{took(toolMs)}</span></div>}
      <Sums meta={meta} note={why} rows={priced && !off && price != null && calls.length + (ran.length ? 1 : 0) > 1} />
    </Slip>
  );
}

/** One turn of a conversation, for its receipt: its reply's Meta, the calls counted. */
export type Turn = Omit<Meta, "calls" | "tokens"> & { title: string; calls?: number; /** those that answered */ models?: string[]; in: number; out: number };

/** The conversation's receipt: a row per turn (and one for what is not a finished turn: a reply running now, or one that
 * ended without its sum), then the sums, the plan's part and each provider's on a line of their own. Its total is the sum
 * of its rows. */
export function ChatSlip({ turns, cost, busy, children }: { turns: Turn[]; /** the conversation's cost so far, the running reply's estimate included */ cost: number; busy?: boolean;
  /** under the sums: the way on to the usage page */ children?: ReactNode }) {
  const listed = turns.reduce((a, t) => a + (t.cost ?? 0), 0), rest = cost - listed > Math.max(0.0005, cost * 0.005) ? cost - listed : 0;
  const s = sumsOf(turns, rest), loose = turns.find((t) => t.basis === "at_least") ?? turns.find((t) => t.basis === "balance") ?? turns.find((t) => t.basis);
  // whose plans: one by its name, several as plans (a Mistral Vibe turn read "On your Claude plan", the user, 2026-11-25)
  const plans = [...new Set(turns.flatMap((t) => (t.billing?.plan === true ? [planOf(t.billing)] : [])))];
  // a short window (the smallest one at the largest text size is 384 px tall) lists fewer turns: the slip has no scroll
  const last = Math.max(2, Math.min(8, Math.floor((window.innerHeight - 300) / 22)));
  const total = dark(s, turns) ? "not known" : priceSaid(s.total, s.about);
  const copyText = [
    `tazuna conversation receipt (${turns.length} turn${turns.length === 1 ? "" : "s"})`,
    ...turns.map((t, i) => `  ${i + 1}. ${t.title} — ${dur(t.secs)}, ${refless(t.billing) && !asideOf(t) ? "not billed" : priceSaid(t.cost, nearOf(t), true)}${t.billing?.plan && !refless(t.billing) ? " at API prices, not billed" : ""}`),
    `Total: ${total}${plans.length ? " (includes plan usage at API prices, not billed)" : ""}`,
    ...s.paid.map((p) => `  ${p[0]}: ${paidSaid(p)[1]}`),
    ...(s.unknown ? [`${s.unknown} turn(s) with unknown costs excluded.`] : []),
    ...gaps({ cost: 0, basis: loose?.basis, billing: loose?.billing, unknownCalls: s.unknownCalls, uncounted: s.uncounted }),
  ].join("\n");
  // what is not in the total, said under it
  const notes = [s.unknown ? `${s.unknown} turn${s.unknown === 1 ? "'s cost is" : "s' costs are"} not known: not in the total.` : "", ...gaps({ cost: 0, basis: loose?.basis, billing: loose?.billing, unknownCalls: s.unknownCalls, uncounted: s.uncounted })].filter(Boolean);
  return (
    <Slip float title="This conversation" right={<span className="inline-flex items-center">{turns.length} turn{turns.length === 1 ? "" : "s"}<TakeReceipt text={copyText} picture={() => chatSaid(turns, s, rest, { busy, notes })} /></span>}>
      <table className="mt-2 w-full border-collapse">
        <thead><tr><th scope="col" className={`${th} text-left`}>Turn</th>{["Calls", "Time", "Price"].map((h) => <th key={h} scope="col" className={`${th} ${head}`}>{h}</th>)}</tr></thead>
        <tbody>
          {/* a long conversation: its last turns, the earlier ones as one row */}
          {turns.length > last && <tr className="text-faint"><td className={first} colSpan={3}>{turns.length - last} earlier turn{turns.length - last === 1 ? "" : "s"}</td>
            <td className={num}>{priceSaid(turns.slice(0, -last).reduce((a, t) => a + (t.cost ?? 0), 0), nearOf(...turns.slice(0, -last)), true)}</td></tr>}
          {turns.slice(-last).map((t, i) => (
            <tr key={i}>
              <td className={`w-full max-w-0 ${first}`} title={t.title}><span className="inline-block text-faint" style={gutter(turns.length)}>{Math.max(0, turns.length - last) + i + 1}</span>{t.title}</td>
              <td className={num}>{t.calls ?? "–"}</td><td className={num}>{dur(t.secs)}</td><td className={num}>{refless(t.billing) && !asideOf(t) ? "not billed" : priceSaid(t.cost, nearOf(t), true)}</td>
            </tr>
          ))}
          {rest > 0 && <tr className="text-faint"><td className={first} colSpan={3}><span className="inline-block" style={gutter(turns.length)} />{busy ? "Running now, so far" : "Not in a finished turn"}</td><td className={num}>{usdExact(rest)}</td></tr>}
        </tbody>
      </table>
      <Rule />
      <Sum what={s.known && s.plan > 0 ? "Total, at API prices" : "Total"} strong>{total}</Sum>
      {s.known && <>
        {/* a plan with no reference price keeps its line, without an amount (the review of 2026-11-25) */}
        {plans.length > 0 && <Sum what={plans.length === 1 ? onYour(plans[0]) : "On your plans"}>{s.paid.length && s.plan > 0 ? `${usd(s.plan)}, not billed` : "not billed"}</Sum>}
        {s.paid.map(paidSaid).map(([what, much]) => <Sum key={what} what={what}>{much}</Sum>)}
        {!s.paid.length && <Sum what="Paid">$0</Sum>}
        {s.bare != null && s.bare > s.total * 1.005 && <><Rule /><Sum what="The same without the cache" quiet>{priceSaid(s.bare, s.about)}</Sum></>}
      </>}
      {notes.map((n) => <div key={n} className="pt-px text-[11.5px] text-faint">{n}</div>)}
      {children}
    </Slip>
  );
}
