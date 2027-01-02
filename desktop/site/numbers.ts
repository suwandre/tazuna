// Every number the page shows, and where it is from. Nothing here is rounded in tazuna's favour, and where another tool is ahead, it says so.

/** The systems, as the page names them. */
export type System = "macOS" | "Windows" | "Linux";

/** Memory at rest in MiB, medians of ten 30-second windows: tazuna 0.4.24's round on a Mac and on Linux (docs/PC-0424.md, Idle), 0.9.0's on
 *  Windows (bench/PC.md; Freehand was not in it). `first`: in how many of the 17 things measured tazuna had the lowest median.
 *  (tazuna's own with two places: everything else is counted in it, and 1.3 for 1.318 would make each of them look heavier than it is.) */
export const idle: Record<System, { first: number; list: [string, number][] }> = {
  macOS: { first: 15, list: [["tazuna", 4.42], ["Dirge", 16.8], ["Maki", 37.5], ["Codex", 38.9], ["Freehand", 42.1], ["Claude Code", 42.8], ["pi", 98.3], ["OMP", 164.3], ["OpenCode", 281.8]] },
  Windows: { first: 13, list: [["tazuna", 2.16], ["Dirge", 11.2], ["Maki", 38.7], ["Claude Code", 39.2], ["Codex", 40.2], ["pi", 48.5], ["OpenCode", 297.8], ["OMP", 313.8]] },
  Linux: { first: 14, list: [["tazuna", 1.32], ["Dirge", 12.1], ["Claude Code", 27.1], ["Codex", 28.7], ["Maki", 29.0], ["Freehand", 33.7], ["pi", 74.8], ["OMP", 201.9], ["OpenCode", 248.7]] },
};

/** The eight work-shape tasks against Claude Code, same model and effort (CHANGELOG, 0.4.24): what each task cost in dollars, its three runs
 *  together, tazuna's then Claude Code's (round-0424/results-shapes.jsonl), and Astra's scores in the same order. */
export const pairs: [string, number[], number[], number, number][] = [
  ["Opus, low", [0.3068, 0.232, 0.2664, 0.9497, 0.8815, 0.9148, 1.1604, 0.6566], [0.5319, 0.4687, 0.5264, 1.2278, 1.2355, 1.15, 1.3815, 0.8668], 8.46, 8.21],
  ["Opus, medium", [0.3771, 0.4324, 0.4019, 1.6069, 1.6025, 1.8255, 2.8367, 1.2579], [0.6697, 0.7611, 0.7476, 2.018, 2.2074, 2.1646, 3.2709, 1.778], 8.56, 8.42],
  ["Opus, high", [0.4627, 0.6131, 0.5457, 2.171, 2.689, 2.958, 3.8285, 3.2447], [0.7889, 0.851, 0.8677, 2.6385, 3.5096, 3.1355, 6.2719, 3.1826], 9.0, 9.04],
  ["Sonnet, high", [0.1595, 0.2281, 0.2011, 0.6972, 0.991, 1.2247, 1.4436, 1.0028], [0.2818, 0.3668, 0.2943, 1.0417, 1.3841, 1.1925, 1.6905, 0.9778], 8.71, 8.77]];

/** Five own loops on DeepSeek V4.1 Flash, the same eight tasks (bench/realwork/round-0424/results-shapes.jsonl): each task's hidden tests, and
 *  every run that missed some, as [low effort, task, run, how many]. */
export type Miss = [number, number, number, number];
export const tasks: [string, number][] = [["sequencing", 12], ["climate stations", 12], ["accounts", 11], ["household tax", 14], ["booking service", 17], ["link shortener", 24], ["site generator", 23], ["scheduler", 23]];
export const loops: [string, Miss[]][] = [["tazuna", []], ["OpenCode", [[1, 3, 1, 6], [1, 5, 1, 1], [1, 5, 2, 1]]], ["pi", [[0, 0, 0, 1], [0, 3, 0, 8], [1, 6, 0, 1]]], ["Freehand", [[0, 3, 1, 6], [1, 0, 0, 1], [1, 3, 0, 6], [1, 6, 0, 1]]], ["OMP", [[1, 1, 2, 2], [1, 2, 0, 3], [1, 2, 2, 6], [1, 3, 1, 7]]]];

/** What each task cost, in the order of the round's list. */
export type Round = { tasks: string[]; bills: [who: string, each: number[]][] };
/** The newest round, 2026-12-24 (bench/realwork/round-0150): twenty tasks at high effort, each
 *  the mean of its two runs, at one list price. All three solved 35 or 36 of 40 (OMP's one timeout counts in that, and has no cost). */
export const newest: Round = {
  tasks: ["Caddy", "Hugo", "Hugo", "k6", "Prometheus", "Terraform", "Caddy", "Caddy", "Prometheus", "rclone", "Telegraf", "Caddy", "just", "bat", "Black", "NetworkX", "Django", "tRPC", "Astro", "Astro"],
  bills: [["tazuna", [0.0044, 0.0155, 0.0233, 0.0154, 0.0149, 0.0096, 0.0084, 0.009, 0.039, 0.0181, 0.0048, 0.0138, 0.0078, 0.0078, 0.0209, 0.0356, 0.0074, 0.0162, 0.0112, 0.0213]],
    ["pi", [0.0043, 0.0124, 0.0459, 0.0136, 0.02, 0.0058, 0.0077, 0.0069, 0.0606, 0.02, 0.0085, 0.0055, 0.0104, 0.009, 0.0141, 0.0658, 0.0092, 0.0186, 0.0112, 0.0115]],
    ["OMP", [0.0051, 0.0193, 0.0263, 0.0435, 0.0248, 0.0072, 0.0165, 0.0124, 0.0765, 0.0166, 0.0094, 0.0157, 0.0167, 0.0201, 0.0176, 0.0564, 0.011, 0.0176, 0.0341, 0.0282]]],
};

/** The round before it, 2026-12-18: fourteen tasks, three runs at high and three at low effort together = 84 runs an agent, the same DeepSeek V4.1
 *  Flash at one list price ($0.30 in, $0.006 from the cache, $1.20 out a million), from the tokens in round-0424's rows. */
export const before: Round = {
  tasks: ["sequencing", "accounts", "climate stations", "household tax", "booking service", "site generator", "link shortener", "scheduler", "Caddy", "Hugo", "Prometheus", "k6", "Hugo", "Terraform"],
  bills: [["tazuna", [0.0362, 0.0594, 0.072, 0.3394, 0.1269, 0.3645, 0.2838, 0.209, 0.1572, 0.4257, 0.4097, 0.3994, 0.7079, 0.2247]],
    ["pi", [0.0274, 0.0588, 0.0576, 0.4286, 0.112, 0.3339, 0.2705, 0.1901, 0.1705, 0.4717, 0.4023, 0.5652, 0.6031, 0.2519]],
    ["OpenCode", [0.0381, 0.0566, 0.0484, 0.3738, 0.1422, 0.3449, 0.2635, 0.1577, 0.158, 0.4114, 0.4648, 0.6676, 0.6597, 0.2196]],
    ["Freehand", [0.034, 0.0863, 0.0714, 0.3734, 0.1379, 0.4188, 0.3219, 0.1727, 0.1518, 0.4682, 0.4934, 0.4987, 0.6973, 0.189]],
    ["OMP", [0.0388, 0.0597, 0.0727, 0.4145, 0.2053, 0.4124, 0.3501, 0.2186, 0.1774, 0.4599, 0.6212, 0.5683, 0.9093, 0.2358]]],
};

/** One line of a comparison: [what, tazuna's, theirs, unit, how it is said]. `less` and `faster`: lower is better, said as times from twice on and as
 *  percent below that; `share`: lower is better, always in percent; `count` and `score`: higher is better. Who is ahead comes from the numbers. */
export type Line = [string, number, number, string, "less" | "faster" | "share" | "count" | "score", upTo?: boolean];
const TESTS = "Hidden tests passed, eight tasks", GO = "Hidden tests passed, six harder Go tasks", RUN = "Cost of a run, fourteen tasks";
/** The work itself, and what has to be said with it. */
export const from: Record<string, { work: Line[]; note: string }> = {
  "Claude Code": { work: [["Cost of the same eight tasks in one-off runs, Opus at low effort", 5.37, 7.39, "$", "share", true], ["Hidden tests passed on them, all four setups", 1632, 1632, "", "count"], [GO, 126, 130, "", "count"]], note: "" },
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
  macOS: { tazuna: [10.3, 4.42, 13.5, 38.7, 28.7], "Claude Code": [76.4, 42.8, 53.6, 143.5, 102.8], Codex: [null, 38.9, 61.9, 125.4, 114.8], OpenCode: [null, 281.8, null, null, 665.4], OMP: [null, 164.3, null, 939.4, 520.5], pi: [180.4, 98.3, 101.6, 324.3, 1.1], Freehand: [null, 42.1, 61.7, 141.8, 836.1] },
  Windows: { tazuna: [209, 2.16, 9.6, 538.8, 51.7], "Claude Code": [748, 39.2, 62.6, 662.3, 102.2], Codex: [728, 40.2, 71.5, 1569.6, 123.7], OpenCode: [1059, 297.8, null, null, 686.6], OMP: [943, 313.8, null, 1376.3, 524.2], pi: [450, 48.5, 95.5, 422.6, 75.5] },
  Linux: { tazuna: [14.2, 1.32, 6.9, 50.2, 31.9], "Claude Code": [188.4, 27.1, 46.8, 260.3, 136.3], Codex: [null, 28.7, 57.0, 349.2, 179.0], OpenCode: [null, 248.7, null, null, 703.4], OMP: [null, 201.9, null, 2389.6, 573.1], pi: [411.0, 74.8, 153.7, 709.3, 1.2], Freehand: [null, 33.7, 55.1, 286.9, 955.0] },
};
/** tazuna's memory after a hundred turns with a Claude model, when Claude's own CLI runs beside it. */
export const beside: Record<System, number> = { macOS: 54.4, Windows: 55.9, Linux: 38.3 };

/** The desktop app's newest release: its files carry the number in their names (set it when one comes out, before the site is built). */
export const app = "0.41.0";
/** What the terminal's install line downloads, in MB (millions of bytes): the sizes of that release's `tazuna-…` archives. They change with every
 *  release, so set them together with `app`. */
export const weighs: Record<System, number> = { macOS: 6.8, Windows: 7.8, Linux: 7.3 };
