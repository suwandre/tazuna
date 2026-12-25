// Every number the page shows, and where it is from. Nothing here is rounded in tazuna's favour, and where another tool is ahead, it says so.

/** The systems, as the page names them. */
export type System = "macOS" | "Windows" | "Linux";

/** Memory at rest in MiB, medians of ten 30-second windows: tazuna 0.4.24's round on a Mac and on Linux (docs/PC-0424.md, Idle), 0.9.0's on
 *  Windows (bench/PC.md; Freehand was not in it). `first`: in how many of the 17 things measured tazuna had the lowest median. */
export const idle: Record<System, { first: number; list: [string, number][] }> = {
  macOS: { first: 15, list: [["tazuna", 4.4], ["Dirge", 16.8], ["Maki", 37.5], ["Codex", 38.9], ["Freehand", 42.1], ["Claude Code", 42.8], ["pi", 98.3], ["OMP", 164.3], ["OpenCode", 281.8]] },
  Windows: { first: 13, list: [["tazuna", 2.2], ["Dirge", 11.2], ["Maki", 38.7], ["Claude Code", 39.2], ["Codex", 40.2], ["pi", 48.5], ["OpenCode", 297.8], ["OMP", 313.8]] },
  Linux: { first: 14, list: [["tazuna", 1.3], ["Dirge", 12.1], ["Claude Code", 27.1], ["Codex", 28.7], ["Maki", 29.0], ["Freehand", 33.7], ["pi", 74.8], ["OMP", 201.9], ["OpenCode", 248.7]] },
};

/** The eight work-shape tasks against Claude Code, same model and effort (CHANGELOG, 0.4.24): cost in dollars, tazuna's then Claude Code's, and Astra's scores in the same order. */
export const pairs: [string, number, number, number, number][] = [["Opus, high", 16.51, 21.25, 9.0, 9.04], ["Opus, medium", 10.34, 13.62, 8.56, 8.42], ["Opus, low", 5.37, 7.39, 8.46, 8.21], ["Sonnet, high", 5.95, 7.23, 8.71, 8.77]];

/** Five own loops on DeepSeek V4.1 Flash, the same eight tasks (bench/realwork/round-0424/results-shapes.jsonl): each task's hidden tests, and
 *  every run that missed some, as [low effort, task, run, how many]. */
export type Miss = [number, number, number, number];
export const tasks: [string, number][] = [["sequencing", 12], ["climate stations", 12], ["accounts", 11], ["household tax", 14], ["booking service", 17], ["link shortener", 24], ["site generator", 23], ["scheduler", 23]];
export const loops: [string, Miss[]][] = [["tazuna", []], ["OpenCode", [[1, 3, 1, 6], [1, 5, 1, 1], [1, 5, 2, 1]]], ["pi", [[0, 0, 0, 1], [0, 3, 0, 8], [1, 6, 0, 1]]], ["Freehand", [[0, 3, 1, 6], [1, 0, 0, 1], [1, 3, 0, 6], [1, 6, 0, 1]]], ["OMP", [[1, 1, 2, 2], [1, 2, 0, 3], [1, 2, 2, 6], [1, 3, 1, 7]]]];

/** The newest round, 2026-12-24 (bench/LOOPS.md, "The own loop against OMP and pi"): DeepSeek V4.1 Flash at high, twenty tasks, two runs each.
 *  Dollars a run, minutes a run, runs that passed every hidden test of 40. */
export const newest: [string, number, number, number][] = [["tazuna", 0.0152, 8.7, 36], ["pi", 0.0181, 9.9, 35], ["OMP", 0.0237, 14.4, 36]];

/** The round before it, 2026-12-18: fourteen tasks at high and at low effort, three runs each = 84 runs an agent, the same DeepSeek V4.1 Flash. Dollars
 *  for all of them at one list price ($0.30 in, $0.006 from the cache, $1.20 out a million), from the tokens in round-0424's rows. */
export const before: [string, number][] = [["tazuna", 3.82], ["pi", 3.94], ["OpenCode", 4.01], ["Freehand", 4.12], ["OMP", 4.74]];

/** One line of a comparison: [what, tazuna's, theirs, unit, how it is said]. `less` and `faster`: lower is better, said as times from twice on and as
 *  percent below that; `share`: lower is better, always in percent; `count` and `score`: higher is better. Who is ahead comes from the numbers. */
export type Line = [string, number, number, string, "less" | "faster" | "share" | "count" | "score", upTo?: boolean];
const TESTS = "Hidden tests passed, eight tasks", GO = "Hidden tests passed, six harder Go tasks", RUN = "Cost of a run, fourteen tasks";
/** The work itself, and what has to be said with it. */
export const from: Record<string, { work: Line[]; note: string }> = {
  "Claude Code": { work: [["Cost of the same eight tasks, Opus at low effort", 5.37, 7.39, "$", "share", true], ["Hidden tests passed on them, all four setups", 1632, 1632, "", "count"], [GO, 126, 130, "", "count"]], note: "" },
  Codex: { work: [["Judged out of 10, GPT-6.1 Sol in both", 6.81, 6.5, "", "score"], ["Judged out of 10, GPT-6 Astra in both", 6.38, 6.88, "", "score"], ["Hidden tests passed, both models", 73, 75, "%", "score"], ["Cost of a run, GPT-6 Astra, as billed", 0.0775, 0.3473, "$", "share", true]],
    note: "Four Go tasks in October 2026, with tazuna 0.0.99 and 0.1.0. A run with Sol took tazuna 8.3 minutes and Codex 20.4; with Astra it was 17.1 and 9.7. A round with today's versions is still to come." },
  OpenCode: { work: [[TESTS, 816, 808, "", "count"], [GO, 113, 111, "", "count"], [RUN, 0.0454, 0.0477, "$", "share"]], note: "Both with DeepSeek V4.1 Flash, December 18, 2026. On the eight tasks alone OpenCode was 4% cheaper." },
  OMP: { work: [[TESTS, 816, 798, "", "count"], [GO, 113, 118, "", "count"], ["Cost of a run, newest twenty tasks", 0.0152, 0.0237, "$", "share", true], ["Time of a run, newest twenty tasks", 8.7, 14.4, "min", "share", true]], note: "Both with DeepSeek V4.1 Flash, December 18 and 24, 2026. Counting every task the same, it is 28% less cost and 29% less time." },
  pi: { work: [[TESTS, 816, 806, "", "count"], [GO, 113, 109, "", "count"], [RUN, 0.0454, 0.047, "$", "share"]], note: "Both with DeepSeek V4.1 Flash, December 18, 2026. On twenty newer tasks tazuna's bill was 16% lower in total, and 7% higher when every task counts the same." },
  Freehand: { work: [[TESTS, 816, 802, "", "count"], [GO, 113, 114, "", "count"], [RUN, 0.0454, 0.049, "$", "share"]], note: "Both with DeepSeek V4.1 Flash, December 18, 2026." },
};

/** What each needs on the computer, medians, tazuna with its own loop (docs/PC-0424.md; Windows: bench/PC.md and its rows): milliseconds from
 *  launch until you can type, MiB at rest, MiB after a hundred turns, processor milliseconds for one reply and for thirty seconds of waiting. */
export const NEEDS: [string, string, Line[4]][] = [["From launch until you can type", "ms", "faster"], ["Memory while it waits", "MiB", "less"], ["Memory after 100 turns", "MiB", "less"], ["Processor time for a reply", "ms", "less"], ["Processor time in 30 seconds of waiting", "ms", "less"]];
type Five = [number | null, number, number | null, number | null, number];
export const pc: Record<System, Record<string, Five>> = {
  macOS: { tazuna: [10.3, 4.4, 13.5, 38.7, 28.7], "Claude Code": [76.4, 42.8, 53.6, 143.5, 102.8], Codex: [null, 38.9, 61.9, 125.4, 114.8], OpenCode: [null, 281.8, null, null, 665.4], OMP: [null, 164.3, null, 939.4, 520.5], pi: [180.4, 98.3, 101.6, 324.3, 1.1], Freehand: [null, 42.1, 61.7, 141.8, 836.1] },
  Windows: { tazuna: [209, 2.2, 9.6, 538.8, 51.7], "Claude Code": [748, 39.2, 62.6, 662.3, 102.2], Codex: [728, 40.2, 71.5, 1569.6, 123.7], OpenCode: [1059, 297.8, null, null, 686.6], OMP: [943, 313.8, null, 1376.3, 524.2], pi: [450, 48.5, 95.5, 422.6, 75.5] },
  Linux: { tazuna: [14.2, 1.3, 6.9, 50.2, 31.9], "Claude Code": [188.4, 27.1, 46.8, 260.3, 136.3], Codex: [null, 28.7, 57.0, 349.2, 179.0], OpenCode: [null, 248.7, null, null, 703.4], OMP: [null, 201.9, null, 2389.6, 573.1], pi: [411.0, 74.8, 153.7, 709.3, 1.2], Freehand: [null, 33.7, 55.1, 286.9, 955.0] },
};
/** tazuna's memory after a hundred turns with a Claude model, when Claude's own CLI runs beside it. */
export const beside: Record<System, number> = { macOS: 54.4, Windows: 55.9, Linux: 38.3 };

/** The desktop app's newest release: its files carry the number in their names (set it when one comes out, before the site is built). */
export const app = "0.16.5";
