# Benchmarks

How tazuna compares with other coding agents, what each comparison can show, and where the runs behind it are.
Indigo marks tazuna in the charts, regardless of rank.

[Back to the README](../README.md) | [Every PC number](PC-0424.md) | [Benchmark kit](../bench/README.md)

## The three numbers in the README

| | Compared with | Where it is from |
| --- | --- | --- |
| **Up to 36% cheaper** | OMP, over twenty real issues with DeepSeek V4.1 Flash at high effort: $0.0152 a run against $0.0237, at one list price. Both passed every hidden test in 36 of 40 runs | [tazuna 0.15.0 against OMP and pi](../bench/realwork/round-0150/README.md), December 24, 2026 |
| **Up to 27% cheaper** | Claude Code, in one-off runs on eight tasks with the same Claude model and effort, in projects without a `CLAUDE.md` or `AGENTS.md`. With one: up to 12%. [Everyday sessions save less](#one-off-runs-and-everyday-sessions) | [Claude: score and cost](#claude-score-and-cost) |
| **816 of 816 hidden tests** | OpenCode, OMP, pi and Freehand, on eight tasks with DeepSeek V4.1 Flash: 408 at high and 408 at low effort | [DeepSeek: five coding agents](#deepseek-five-coding-agents) |
| **Up to 188x and 20x lighter** | OpenCode and Claude Code, idle on Linux, tazuna with its own agent loop: 1.32 MiB against 248.7 and 27.1. Counted from unrounded medians and rounded down | [Memory and startup](#memory-and-startup) |

"Up to" is the largest gap we measured. Others are smaller, and on some tasks and measurements another tool is ahead: the tables behind each link show all of them.

**We had used all of these tasks while building tazuna**, so a result on them can flatter it. In the week before the round below we found and fixed a bug on the eight tasks. The Go
tasks have been in use since October, and the other eight of the twenty real issues since November and December. A round on tasks tazuna has never met is still to come.

## Results

These measurements are from **tazuna 0.4.24**, December 18 and 19, 2026, and on Windows from **0.9.0**, December 23.

[Interactive report](benchmarks/tazuna-0424.html) (download the HTML and open it locally) | [macOS chart](img/pc0424-mac.png) | [Linux chart](img/pc0424-linux.png) | [Windows chart](img/pc090-windows.png)

### Claude: score and cost

How much tazuna saves depends on whether the project has a `CLAUDE.md` or `AGENTS.md`. Without one it runs lean, with a short prompt and few tools. With one it
keeps Claude Code's own prompt and tools, so that the project's rules, hooks and skills work as they do there.

| Same model and effort | Tasks | Opus high | Opus medium | Opus low | Sonnet high |
| --- | --- | ---: | ---: | ---: | ---: |
| **Without** | Eight build and analysis tasks | **-22%** (-34 to -9) | **-24%** (-33 to -18) | **-27%** (-36 to -22) | **-18%** (-29 to -7) |
| **Without** | One Go pull request (Terraform) | | -40% | -37% | |
| **With** | Five Go pull requests | | **-5%** (-13 to +3) | **-12%** (-23 to -1) | **-4%** (-16 to +15) |

tazuna's cost against Claude Code's in one-off runs (`tazuna --run`), with the 95% range in brackets. Three runs a task on each side; Sonnet's Go figure rests on six runs a side. Where a range
reaches past zero, the saving isn't certain. Costs use API prices for the tokens consumed, not the price of a subscription.

#### One-off runs and everyday sessions

About half of that saving comes from how long the prompt cache lives. Claude keeps what it has read for five minutes or for an hour, and an hour costs more to
store: 2 times the input price instead of 1.25. `tazuna --run` takes five minutes, because nobody pauses in a one-off run. A session you sit in front of takes an
hour, or every longer break would mean paying for the whole conversation again. Claude Code takes an hour in both when you use it with a Claude subscription, as we did.

So the table above holds for one-off runs. For everyday sessions we priced tazuna's recorded tokens again, at the hour's rate:

| Estimated, not measured | Tasks | Opus high | Opus medium | Opus low | Sonnet high |
| --- | --- | ---: | ---: | ---: | ---: |
| **Without** | Eight build and analysis tasks | -11% (-25 to +4) | **-12%** (-22 to -6) | **-14%** (-24 to -7) | -5% (-17 to +6) |
| **With** | Five Go pull requests | | +16% (+3 to +27) | +6% (-7 to +18) | +15% (-1 to +37) |

In projects with a `CLAUDE.md` or `AGENTS.md` we can't show a saving in everyday sessions, and tazuna may well cost more there. The estimate is probably a little hard
on tazuna, because with an hour it also reads some things from the cache that it had to store again in these runs. A round that measures it is running.

**With an API key** Claude Code takes five minutes by default, so one-off runs save less there too: 10 to 11% on Opus and 4% on Sonnet over the eight tasks, by the same
estimate, and nothing on the five Go tasks. tazuna's sessions take an hour there as well, so in a session without breaks it can cost more than Claude Code.

#### Quality

**No worse on the eight tasks.** The blind judge's average scores differed by at most 0.25 points out of 10. The whole 95% range stays above -0.5 in every setup and
with every judge, and we count 0.75 as a real difference. We don't call the two equal: at Opus low the range reaches past 0.75 with every judge, in tazuna's favour. On the five
Go tasks the same holds for Opus. Sonnet had too few runs there to say.

These ranges come from resampling five to eight tasks, so they are rough. [`ranges.py`](../bench/realwork/round-0424/ranges.py) works them out from the raw runs.

![Judge scores and total cost by model and effort. At medium effort on Opus, tazuna scored 8.56 at $10.34 versus Claude Code's 8.42 at $13.62 across 24 runs each.](img/claude-0424-score-cost.png)

### DeepSeek: five coding agents

Only tazuna passed **408/408 checks at both effort levels** on the eight tasks. On six Go pull requests,
OMP passed the most checks, and the five agents' average Go scores were less than 0.75 points apart. In an [earlier round](../CHANGELOG.md#the-claude-grid-the-own-loop-on-qwen-and-why-tazuna-lost-2026-12-12-to-14-bench-only)
with an older DeepSeek V4.1 Flash, pi and OMP passed all 408 at high effort too.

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

#### With a Claude model

Claude models run through Claude Code's own CLI, so its weight comes on top of tazuna's. The small numbers above are for every other model.

| | tazuna on the Claude CLI | Claude Code |
| --- | ---: | ---: |
| Memory after 100 turns, macOS | 54.4 MiB | 53.6 MiB |
| Memory after 100 turns, Linux | 38.3 MiB | 46.8 MiB |
| Memory after 100 turns, Windows | 55.9 MiB | 62.6 MiB |
| CPU time over ten minutes of steady work, macOS | 17.9 s | 13.1 s |
| CPU time over ten minutes of steady work, Linux | 21.9 s | 14.5 s |

About the same memory, and 37 to 51% more CPU. On Windows, after the fix in 0.13.0, ten minutes took 14.0 s in the one run we made, against Claude Code's 10.0.

[PC measurements](PC-0424.md) | [Windows measurements](../bench/PC.md#090-round-windows-2026-12-23) | [Scores and methodology](../CHANGELOG.md#tazuna-0424-against-claude-code-on-the-claude-plan-and-five-own-loops-on-deepseek-v41-flash-2026-12-18-to-12-19-bench-only) | [Raw runs](../bench/realwork/round-0424/) | [Benchmark kit](../bench/README.md)
