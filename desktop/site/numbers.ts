// Every number the page shows, and where it is from. Nothing here is rounded in tazuna's favour, and where another tool is ahead, it says so.

/** Memory at rest in MiB, tazuna 0.4.24's round (docs/PC-0424.md, Idle). */
export const idle = {
  mac: [["tazuna", 4.4], ["Dirge", 16.8], ["Maki", 37.5], ["Codex", 38.9], ["Freehand", 42.1], ["Claude Code", 42.8], ["pi", 98.3], ["OMP", 164.3], ["OpenCode", 281.8]],
  linux: [["tazuna", 1.3], ["Dirge", 12.1], ["Claude Code", 27.1], ["Codex", 28.7], ["Maki", 29.0], ["Freehand", 33.7], ["pi", 74.8], ["OMP", 201.9], ["OpenCode", 248.7]],
} as Record<string, [string, number][]>;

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

/** Coming from another tool: [what, tazuna's, theirs, unit, how to say the difference]. `less` and `faster`: how many times; `off`: percent less;
 *  `more`: how many more; `level`: no real difference; `them`: they are ahead. Macs unless said (docs/PC-0424.md); tests and cost from the rounds above. */
type Say = "less" | "faster" | "off" | "more" | "level" | "them";
export type Line = [string, number, number, string, Say];
const REST = "Memory while it waits", LONG = "Memory after 100 turns", REPLY = "Processor time for a reply", READY = "From launch until you can type", IDLE = "Processor in 30 seconds of waiting", TESTS = "Hidden tests passed, eight tasks", GO = "Hidden tests passed, six harder Go tasks";
export const from: Record<string, { lines: Line[]; note: string }> = {
  "Claude Code": { lines: [["Cost of the same eight tasks, same model", 38.17, 49.49, "$", "off"], ["Hidden tests passed on them", 1632, 1632, "", "level"], [GO, 126, 130, "", "them"], [READY, 10.3, 76.4, "ms", "faster"], [REST, 4.4, 42.8, "MiB", "less"], [LONG, 13.5, 53.6, "MiB", "less"]], note: "Your Claude plan comes with you. For a Claude model tazuna runs the official claude command beside it, and then its memory at work is about Claude Code's own: 54.4 MiB after 100 turns. The last three lines are its own loop, with any other model." },
  Codex: { lines: [[REST, 4.4, 38.9, "MiB", "less"], [LONG, 13.5, 61.9, "MiB", "less"], ["Most memory during a reply", 14.5, 117.9, "MiB", "less"], [REPLY, 38.7, 125.4, "ms", "less"], [IDLE, 28.7, 114.8, "ms", "less"]], note: "How the work itself compares is not measured yet: no round has had Codex and tazuna on the same model." },
  OpenCode: { lines: [[TESTS, 816, 808, "", "more"], [GO, 113, 111, "", "level"], [REST, 4.4, 281.8, "MiB", "less"], [IDLE, 28.7, 665.4, "ms", "less"]], note: "What each spent is left out: the token counts OpenCode reported in this round look too low to be right." },
  OMP: { lines: [[TESTS, 816, 798, "", "more"], [GO, 113, 118, "", "them"], ["Cost of a task, newest round", 0.0152, 0.0237, "$", "off"], ["Time for a task, newest round", 8.7, 14.4, "min", "off"], [REST, 4.4, 164.3, "MiB", "less"], [REPLY, 38.7, 939.4, "ms", "less"]], note: "Counting each task the same, the newest round's gap in cost is 28% and in time 29%." },
  pi: { lines: [[TESTS, 816, 806, "", "more"], [GO, 113, 109, "", "level"], ["Cost of a task, newest round", 0.0152, 0.0181, "$", "level"], [READY, 10.3, 180.4, "ms", "faster"], [REST, 4.4, 98.3, "MiB", "less"], [LONG, 13.5, 101.6, "MiB", "less"], [IDLE, 28.7, 1.1, "ms", "them"]], note: "Cost counts as level: counting each task the same, tazuna's is 7% higher, not lower." },
  Freehand: { lines: [[TESTS, 816, 802, "", "more"], [GO, 113, 114, "", "level"], [REST, 4.4, 42.1, "MiB", "less"], [LONG, 13.5, 61.7, "MiB", "less"], [REPLY, 38.7, 141.8, "ms", "less"], [IDLE, 28.7, 836.1, "ms", "less"]], note: "Tests are from the round of December 18 with DeepSeek V4.1 Flash in both." },
};

/** The desktop app's newest release: its files carry the number in their names (set it when one comes out, before the site is built). */
export const app = "0.16.1";
