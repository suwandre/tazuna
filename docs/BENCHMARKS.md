# Benchmarks

How tazuna compares with other coding agents, what each comparison can show, and where the runs behind it are.
Indigo marks tazuna in the charts, regardless of rank.

[Back to the README](../README.md) | [Every PC number](PC-0424.md) | [Benchmark kit](../bench/README.md)

## The three numbers in the README

| | Compared with | Where it is from |
| --- | --- | --- |
| **Up to 36% cheaper** | OMP, over twenty real issues with DeepSeek V4.1 Flash at high effort: $0.0152 a run against $0.0237, at one list price. Both passed every hidden test in 36 of 40 runs | [tazuna 0.15.0 against OMP and pi](../bench/realwork/round-0150/README.md), December 24, 2026 |
| **Up to 27% cheaper** | Claude Code, on eight tasks with the same Claude model and effort | [Claude: score and cost](#claude-score-and-cost) |
| **816 of 816 hidden tests** | OpenCode, OMP, pi and Freehand, on eight tasks with DeepSeek V4.1 Flash: 408 at high and 408 at low effort | [DeepSeek: five coding agents](#deepseek-five-coding-agents) |
| **Up to 188x and 20x lighter** | OpenCode and Claude Code, idle on Linux: 1.32 MiB against 248.7 and 27.1. Counted from unrounded medians and rounded down | [Memory and startup](#memory-and-startup) |

"Up to" is the largest gap we measured. Others are smaller, and on some tasks and measurements another tool is ahead: the tables behind each link show all of them.

## Results

These measurements are from **tazuna 0.4.24**, December 18 and 19, 2026, and on Windows from **0.9.0**, December 23.

[Interactive report](benchmarks/tazuna-0424.html) (download the HTML and open it locally) | [macOS chart](img/pc0424-mac.png) | [Linux chart](img/pc0424-linux.png) | [Windows chart](img/pc090-windows.png)

### Claude: score and cost

On eight build and analysis tasks, tazuna's estimated cost was **18–27% lower** than Claude Code's with
the same model and effort. The blind judge's average scores differed by at most 0.25 points out of 10.
Costs use API prices for the tokens consumed, not the price of a subscription.

![Judge scores and total cost by model and effort. At medium effort on Opus, tazuna scored 8.56 at $10.34 versus Claude Code's 8.42 at $13.62 across 24 runs each.](img/claude-0424-score-cost.png)

### DeepSeek: five coding agents

Only tazuna passed **408/408 checks at both effort levels** on the eight tasks. On six Go pull requests,
OMP passed the most checks. The five agents' average Go scores were within the benchmark's 0.75-point noise threshold.

![Five agents running DeepSeek V4.1 Flash. At high and low effort, tazuna scored 8.46 and 8.58 on build and analysis, and passed 58 and 55 of 72 checks on the Go pull requests.](img/own-loop-0424-field.png)

### Memory and startup

With its own agent loop, tazuna used **4.4 MiB at idle on macOS and 1.3 MiB on Linux**. The same local simulator
supplied the replies, so these tests measure the tools rather than the models. The lineup varies by test.

![Ten CLIs on macOS and Linux. tazuna had the lowest median in 15 of 17 metrics on macOS and 14 on Linux. pi used the least idle CPU. After 100 turns tazuna held 13.5 MiB on macOS and 6.9 on Linux.](img/pc0424-field.png)

On Windows, tazuna 0.9.0 used **2.2 MiB at idle** and took its first input after **194 ms**, against 39.2 MiB and 672 ms for
Claude Code. It was behind in steady work: ten minutes took 24.0 s of CPU time, against Claude Code's 8.6 s. A fix in 0.13.0
[brought that level](../bench/PC.md#ten-minutes-of-steady-work-on-windows-2026-12-24): 10.2 and 8.8 s in two later runs of
tazuna's own loop with it, beside 10.0 s for Claude Code. The chart shows 0.9.0. Nearly every tool here is a newer version
than in the chart above, so don't compare the two.

![Nine CLIs on Windows. tazuna 0.9.0 had the lowest median in 13 of 17 metrics. pi used the least CPU for one reply: 422.6 ms, against tazuna's 538.8.](img/pc090-windows-field.png)

[PC measurements](PC-0424.md) | [Windows measurements](../bench/PC.md#090-round-windows-2026-12-23) | [Scores and methodology](../CHANGELOG.md#tazuna-0424-against-claude-code-on-the-claude-plan-and-five-own-loops-on-deepseek-v41-flash-2026-12-18-to-12-19-bench-only) | [Raw runs](../bench/realwork/round-0424/) | [Benchmark kit](../bench/README.md)
