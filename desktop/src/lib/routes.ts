// One model on several providers ("routes"): which rows are the same ID, what a route's levels and price say in a few words,
// and what the picker keeps of the ones you pin. Facts of the providers' own lists only: nothing here ranks a route (docs/
// UI-UX-ROADMAP.md, "Ideas not advised").
import { isFree } from "./route";
import type { Catalog, ModelChoice, Models } from "./tazuna";

type On = Pick<ModelChoice, "model" | "url" | "key_env" | "label">;
export const choiceKey = (c: On) => `${c.model}|${c.url ?? ""}|${c.key_env ?? ""}|${c.label ?? ""}`;

/** A model's ID without its reseller's prefix or spelling: "z-ai/glm-5.4", "GLM-5.4" and "glm-5-4" are one ID. A suffix
 * (":free", "-fast") is another ID: a provider sells it as something else. */
export const idOf = (model: string) => model.trim().replace(/^[0-9a-f]{40}@/i, "").split("/").pop()!.toLowerCase().replace(/[._]/g, "-")
  // (the maker written before the family with a dash for the slash, "zai-glm-5-3-flash": src/models.rs id_of)
  .replace(/^(?:(?:z-ai|zai-org|zai)-(?=glm)|moonshotai-(?=kimi)|openai-(?=gpt)|anthropic-(?=claude)|google-(?=gem)|deepseek-ai-(?=deepseek)|(?:x-ai|xai)-(?=grok)|meta-(?=llama)|minimaxai-(?=minimax)|mistralai-(?=mistral)|xiaomi-(?=mimo))/, "");

/** The usable rows of every ID that two or more providers list, by ID. */
export function sameIds(choices: ModelChoice[]): Map<string, ModelChoice[]> {
  const by = new Map<string, ModelChoice[]>();
  for (const c of choices) if (!c.why_not) { const k = idOf(c.model), l = by.get(k); if (l) l.push(c); else by.set(k, [c]); }
  for (const [k, l] of by) if (new Set(l.map((c) => c.provider)).size < 2) by.delete(k);
  return by;
}

const SCALE = ["none", "minimal", "low", "medium", "high", "xhigh", "max"];
/** A route's effort levels in a few words: "low, high, max", "none, low to max"; three or more in a row are said as a range. */
export function levelsText(levels: string[] | undefined): string {
  const l = levels ?? [], out: string[] = [];
  if (!l.length) return "no effort levels";
  if (l.length === 1) return `${l[0]} only`;
  for (let i = 0; i < l.length;) {
    const at = SCALE.indexOf(l[i]);
    let n = 1;
    while (at >= 0 && i + n < l.length && SCALE[at + n] === l[i + n]) n++;
    if (n >= 3) { out.push(`${l[i]} to ${l[i + n - 1]}`); i += n; } else out.push(l[i++]);
  }
  return out.join(", ");
}

/** A price text's input and output, dollars per million tokens; `from`: the lowest of several providers' behind one route. */
export function priceOf(p: string): { from: boolean; input: number; output: number } | null {
  if (/^free\b/i.test(p.trim())) return { from: false, input: 0, output: 0 };
  const from = p.startsWith("from "), n = (from ? p.slice(5) : p).split("/").map((x) => x.trim());
  const input = Number(n[0]), output = Number(n[n.length - 1]);
  return n.length < 2 || n.length > 3 || !n[0] || Number.isNaN(input) || Number.isNaN(output) ? null : { from, input, output };
}
/** How a price moved since `was`: "up" or "down" where input or output is a tenth or more off, else null. */
export function moved(was: string, now: string): "up" | "down" | null {
  const a = priceOf(was), b = priceOf(now);
  if (!a || !b) return null;
  const off = (x: number, y: number) => Math.abs(x - y) > 0.1 * Math.max(x, y);
  if (!off(a.input, b.input) && !off(a.output, b.output)) return null;
  return b.input + b.output > a.input + a.output ? "up" : "down";
}
/** Whether a paid route is worth asking about again: half as much again as the price you said yes to, or no longer known. */
export function dearer(was: string, now: string): boolean {
  const a = priceOf(was), b = priceOf(now);
  if (!a) return false;
  return !b || b.input > a.input * 1.5 || b.output > a.output * 1.5;
}

const PINNED = "tazuna.pinned-models", INFO = "tazuna.pinned-info", RECENT = "tazuna.recent-models";
const read = <T,>(k: string, or: T): T => { try { return JSON.parse(localStorage.getItem(k) ?? "null") ?? or; } catch { return or; } };
const write = (k: string, v: unknown) => { try { localStorage.setItem(k, JSON.stringify(v)); } catch { /* full, or off */ } };
const strings = (v: unknown): string[] => (Array.isArray(v) ? v.filter((x) => typeof x === "string") : []);
/** What is kept of a pinned route beside its key: a row that cannot run now has neither URL nor key name in the core's
 * list, so its provider finds it; and its price as you last saw it. */
export type PinInfo = Record<string, { model: string; provider: string; price: string }>;
export const PINS = 12;
export const pins = {
  keys: () => strings(read<unknown>(PINNED, [])), info: () => read<PinInfo>(INFO, {}), recent: () => strings(read<unknown>(RECENT, [])),
  save: (keys: string[], info: PinInfo) => { write(PINNED, keys); write(INFO, Object.fromEntries(keys.flatMap((k) => (info[k] ? [[k, info[k]]] : [])))); },
  used: (c: ModelChoice) => { const k = choiceKey(c), l = [k, ...pins.recent().filter((x) => x !== k)].slice(0, 6); write(RECENT, l); return l; },
};
/** The pinned routes in their order, each as it stands now: its row; the row that says why it cannot run; or, where its
 * provider's list has it no more, one that says so. A pin never leaves the list by itself (until 0.11 it did, without a
 * word, and the seventh and later never showed). */
export function pinnedRows(keys: string[], info: PinInfo, choices: ModelChoice[]): ModelChoice[] {
  const by = new Map(choices.filter((c) => !c.why_not).map((c) => [choiceKey(c), c]));
  return keys.flatMap((k) => {
    const c = by.get(k), i = info[k];
    if (c || !i) return c ? [c] : [];
    const off = choices.find((x) => x.why_not && x.provider === i.provider && x.model === i.model);
    const [model, url, key_env, label] = k.split("|");
    // (a provider without a key lists one row for all its models: the pin needs what that row needs)
    const any = off ?? (choices.some((x) => x.provider === i.provider && !x.why_not) ? undefined : choices.find((x) => x.provider === i.provider && x.no_key));
    return [{ model, url, key_env, label, provider: i.provider, price: i.price, why_not: any?.why_not ?? "not in the provider’s list now", no_key: any?.no_key }];
  });
}

/** The free model to go on with where one keeps being refused: the best scored of those that run now, as the picker's Free
 * group has them. Not the same route again, nor one refused in this conversation before (`tired`, by choiceKey), nor one
 * whose provider has terms that put the account at risk; `elsewhere`: on another provider (a refused key, the day's free
 * requests used up). */
export function nextFree(choices: ModelChoice[], from: ModelChoice, tired: ReadonlySet<string> = new Set(), elsewhere = false, cautions: Models["cautions"] = {}): ModelChoice | null {
  const score = (c: ModelChoice) => parseFloat(c.bench ?? "") || 0;
  return choices.filter((c) => !c.why_not && !c.model_server && isFree(c) && !cautions?.[c.provider]?.warn && choiceKey(c) !== choiceKey(from) && !tired.has(choiceKey(c)) && !(elsewhere && c.provider === from.provider))
    .sort((a, b) => score(b) - score(a))[0] ?? null;
}

/** "just now", "12 min ago", "5 h ago", "3 days ago", from seconds since 1970. */
export function since(at: number, now = Date.now() / 1000): string {
  const m = Math.floor((now - at) / 60), h = Math.floor(m / 60), d = Math.floor(h / 24);
  return m < 1 ? "just now" : h < 1 ? `${m} min ago` : d < 1 ? `${h} h ago` : `${d} day${d === 1 ? "" : "s"} ago`;
}
/** The lists that could not be renewed though a copy is there: whose, how old the oldest copy is, and why where it is one. */
export function oldLists(catalogs: Catalog[]): { providers: string[]; at: number; why: string | null } | null {
  const l = catalogs.filter((c) => c.state === "ready" && c.failed && c.at != null);
  return l.length ? { providers: l.map((c) => c.provider), at: Math.min(...l.map((c) => c.at!)), why: l.length === 1 ? l[0].failed! : null } : null;
}

/** A check: `npx tsx -e 'import("./src/lib/routes.ts").then(m => m.demo())'`. */
export function demo() {
  const same = (what: string, got: unknown, want: unknown) => { if (JSON.stringify(got) !== JSON.stringify(want)) throw new Error(`${what}: ${JSON.stringify(got)}, wanted ${JSON.stringify(want)}`); };
  const c = (model: string, provider: string, more: Partial<ModelChoice> = {}): ModelChoice => ({ model, provider, price: "1 / 0.1 / 4", why_not: null, url: `https://${provider}`, key_env: provider, label: model, ...more });
  same("one ID, however spelled", ["z-ai/glm-5.4", "GLM-5.4", "glm-5-4", `${"a".repeat(40)}@glm-5.4`].map(idOf), Array(4).fill("glm-5-4"));
  same("the maker before it with a dash", ["zai-glm-5-4", "z-ai-glm-5.4", "zai-org/GLM-5.4", "openai-gpt-6", "meta-llama-4", "mistral-large"].map(idOf), ["glm-5-4", "glm-5-4", "glm-5-4", "gpt-6", "llama-4", "mistral-large"]);
  same("a suffix is another ID", idOf("z-ai/glm-5.4:free"), "glm-5-4:free");
  const all = [c("glm-5.4", "A"), c("z-ai/glm-5.4", "B"), c("glm-5.4", "C", { why_not: "no key" }), c("kimi-k4", "A"), c("agy/opus", "O"), c("cx/opus", "O")];
  same("IDs on two providers or more", [...sameIds(all)].map(([k, l]) => [k, l.length]), [["glm-5-4", 2]]);
  same("levels", [[], ["high"], ["low", "high", "max"], ["low", "medium", "high", "xhigh", "max"], ["none", "low", "medium", "high"], ["off", "high", "max"], ["none", "minimal", "low"]].map(levelsText),
    ["no effort levels", "high only", "low, high, max", "low to max", "none, low to high", "off, high, max", "none to low"]);
  same("prices", ["0.1 / – / 0.4", "from 0.03 / – / 0.06", "plan", "varies", "free until Dec 9", "1 / 2"].map(priceOf),
    [{ from: false, input: 0.1, output: 0.4 }, { from: true, input: 0.03, output: 0.06 }, null, null, { from: false, input: 0, output: 0 }, { from: false, input: 1, output: 2 }]);
  same("moved", [["1 / 4", "1.05 / 4"], ["1 / 4", "2 / 4"], ["1 / 4", "0.5 / 2"], ["free", "0.1 / 0.4"], ["plan", "1 / 4"]].map(([a, b]) => moved(a, b)), [null, "up", "down", "up", null]);
  same("asked again", [["1 / 4", "1.4 / 4"], ["1 / 4", "1.6 / 4"], ["1 / 4", "varies"], ["1", "9 / 9"]].map(([a, b]) => dearer(a, b)), [false, true, true, false]);
  const k = choiceKey(all[1]), info = { [k]: { model: "z-ai/glm-5.4", provider: "B", price: "1 / 0.1 / 4" } };
  same("a pin as it is", pinnedRows([k], info, all).map((x) => x.why_not), [null]);
  same("its key taken out", pinnedRows([k], info, [c("z-ai/glm-5.4", "B", { why_not: "no key", no_key: true, url: undefined })]).map((x) => [x.why_not, x.no_key]), [["no key", true]]);
  same("gone from the list", pinnedRows([k], info, [c("other", "B")]).map((x) => x.why_not), ["not in the provider’s list now"]);
  const free = [c("glm-5.4:free", "A", { price: "free" }), c("qwen:free", "A", { price: "free", bench: "7.1 (9)" }), c("kimi:free", "B", { price: "0 / 0", bench: "6.0 (3)" }), c("own", "Mine", { price: "free", model_server: true }),
    c("best", "C", { price: "free", bench: "9.9 (9)", why_not: "no key" }), c("risky", "D", { price: "free", bench: "9.0 (9)" }), c("paid", "A", { bench: "9.9 (9)" })];
  const after = (tired: ModelChoice[], elsewhere = false) => nextFree(free, free[0], new Set(tired.map(choiceKey)), elsewhere, { D: { note: "x", warn: true } })?.model ?? null;
  same("another free model", [after([]), after([free[1]]), after([], true), after([free[1], free[2]])], ["qwen:free", "kimi:free", "kimi:free", null]);
  same("ages", [30, 720, 5 * 3600, 86400, 3 * 86400].map((s) => since(1e6 - s, 1e6)), ["just now", "12 min ago", "5 h ago", "1 day ago", "3 days ago"]);
  const cat = (provider: string, at: number | null, failed: string | null): Catalog => ({ provider, state: at == null ? "unavailable" : "ready", at, failed });
  same("lists not renewed", [oldLists([cat("A", 5, null)]), oldLists([cat("A", 5, "x"), cat("B", null, "y")]), oldLists([cat("A", 5, "x"), cat("B", 3, "y")])],
    [null, { providers: ["A"], at: 5, why: "x" }, { providers: ["A", "B"], at: 3, why: null }]);
  console.log("routes ok");
}
