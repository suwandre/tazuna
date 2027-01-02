// What a reply's steps did, said in a few words (the transcript's fold, and the phone's).
import { BROWSED_NOW, isBrowser, NOT, openedIn } from "./onpage";
import { EARLIER_NOW } from "./earlier";
import { HEARD } from "./hearing";
import { SEEN } from "./seeing";
import { MADE_NOW } from "./making";
import { mark, once } from "./once";
import type { ToolStep } from "./types";

export const plural = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;

/** Two steps run the same thing: the same command once a `cd … &&` and a program's version digits are off ("python -m
 * pytest" and "python3 -m pytest"; not `SEED=1 npm test` and `SEED=2 npm test`), or the same file. */
export function sameRun(a: ToolStep, b: ToolStep): boolean {
  const said = (t: ToolStep) => (t.input ? ranOf(t.input) : null) ?? t.target;
  return said(a) === said(b);
}
/** The command, as a number to compare by: each one's text was 5 MB in a conversation of 3,800 parts (review 55). */
const ranOf = once((input: Record<string, unknown>) => {
  const c = typeof input.command === "string" ? input.command : typeof input.cmd === "string" ? input.cmd : null;
  // (and what only trims its output: "2>&1", "| tail -15")
  return c == null ? null : mark(c.replace(/^\s*cd\s+\S+\s*&&\s*/, "").replace(/\s*2>&1/g, "").replace(/\s*\|\s*(tail|head)\b[^|]*$/, "").trim()
    .replace(/^([^\s=/]+?)[\d.]+(?=\s|$)/, "$1").replace(/\s+/g, " "));
});

/** What a reply's steps did, in a few words: "read 2 files, edited 1, ran 3 commands". */
export function workSummary(tools: ToolStep[]): string {
  const n = new Map<string, number>();
  // a step you declined did not happen: said apart ("declined 1"), not "ran 1 command" (real window, 2026-11-22)
  for (const t of tools) if (t.kind !== "thinking" && t.kind !== "said" && !t.declined && !t.waiting) n.set(t.verb, (n.get(t.verb) ?? 0) + 1);
  const refused = tools.filter((t) => t.refused).length, declined = tools.filter((t) => t.declined).length - refused;
  // each file once (review 18: three edits of two files read "edited 3 files" over a card of 2 files changed)
  const edits = new Set(tools.filter((t) => (t.verb === "Edited" || t.verb === "Wrote") && t.kind !== "thinking" && t.kind !== "said" && !t.declined && !t.waiting).map((t) => t.target)).size;
  n.delete("Edited"); n.delete("Wrote");
  const parts: string[] = [];
  if (n.has("Read")) parts.push(`read ${plural(n.get("Read")!, "file")}`);
  if (edits) parts.push(`edited ${plural(edits, "file")}`);
  if (n.has("Ran")) parts.push(`ran ${plural(n.get("Ran")!, "command")}`);
  const searched = (n.get("Searched") ?? 0) + (n.get("Listed") ?? 0);
  if (searched) parts.push(searched === 1 ? "searched" : `searched ${searched} times`);
  for (const k of ["Read", "Ran", "Searched", "Listed"]) n.delete(k);
  // tools without a verb of their own (an MCP server's "toolsearch", a skill's "guide") as a count, not their raw names
  // (design review 5: "ran 15 commands, toolsearch ×3, guide")
  // (however it looked: searched, listed, then read two of them)
  let back = 0;
  for (const v of Object.keys(EARLIER_NOW)) { back += n.get(v) ?? 0; n.delete(v); }
  if (back) parts.push("looked up earlier conversations");
  if (n.has("Planned")) parts.push("made a plan");
  n.delete("Planned");
  if (n.has(HEARD)) parts.push(`listened to ${plural(n.get(HEARD)!, "recording")}`);
  n.delete(HEARD);
  if (n.has(SEEN)) parts.push(`looked at ${plural(n.get(SEEN)!, "picture")}`);
  n.delete(SEEN);
  // (what was made by its kind, the step's own words: "made 4 pictures", "wrote down call.m4a")
  for (const v of Object.keys(MADE_NOW)) { if (n.has(v)) parts.push(...new Set(tools.filter((t) => t.verb === v && !t.waiting && !t.declined && !t.running).map((t) => `${v.charAt(0).toLowerCase()}${v.slice(1)} ${t.target}`))); n.delete(v); }
  let pages = 0;
  for (const v of [...Object.keys(BROWSED_NOW), ...Object.values(NOT)]) { pages += n.get(v) ?? 0; n.delete(v); }
  // (several sites by their number: one page is open at a time, and whether all of them were is what one wants to know)
  const sites = pages ? new Set(tools.flatMap((t) => (t.name && isBrowser(t.name) && !t.declined ? openedIn(t.input, t.result) : []))).size : 0;
  if (pages) parts.push(sites > 1 ? `opened ${sites} sites` : "used the browser");
  const known = ["Asked a subagent", "Fetched", "Used skill", "Searched the web"];
  for (const [verb, count] of n) if (known.includes(verb)) parts.push(`${verb.toLowerCase()}${count > 1 ? ` ×${count}` : ""}`);
  const other = [...n].filter(([v]) => !known.includes(v)).reduce((a, [, c]) => a + c, 0);
  if (other) parts.push(`used ${plural(other, "other tool")}`);
  if (declined) parts.push(`declined ${declined}`);
  if (refused) parts.push(`refused ${refused}`);
  // not while a step waits for you: "Waiting for you | thought it through" (design review 12); nor while the thought is
  // still coming: "Working 34 s | thought it through" over a "Thinking" row (the user, 2026-12-08)
  if (!parts.length && tools.some((t) => t.kind === "thinking") && !tools.some((t) => t.waiting || (t.kind === "thinking" && t.running))) parts.push("thought it through");
  return parts.slice(0, 4).join(", ");
}
