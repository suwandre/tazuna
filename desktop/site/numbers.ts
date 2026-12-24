/** Memory at rest in MiB, tazuna 0.4.24's round (docs/PC-0424.md, Idle). */
export const idle = {
  mac: [["tazuna", 4.4], ["Dirge", 16.8], ["Maki", 37.5], ["Codex", 38.9], ["Freehand", 42.1], ["Claude Code", 42.8], ["pi", 98.3], ["OMP", 164.3], ["OpenCode", 281.8]],
  linux: [["tazuna", 1.3], ["Dirge", 12.1], ["Claude Code", 27.1], ["Codex", 28.7], ["Maki", 29.0], ["Freehand", 33.7], ["pi", 74.8], ["OMP", 201.9], ["OpenCode", 248.7]],
} as Record<string, [string, number][]>;
/** The eight work-shape tasks against Claude Code, same model and effort (CHANGELOG, 0.4.24): cost in dollars, tazuna's then Claude Code's, and Astra's scores in the same order. */
export const pairs: [string, number, number, number, number][] = [["Opus, high", 16.51, 21.25, 9.0, 9.04], ["Opus, medium", 10.34, 13.62, 8.56, 8.42], ["Opus, low", 5.37, 7.39, 8.46, 8.21], ["Sonnet, high", 5.95, 7.23, 8.71, 8.77]];
