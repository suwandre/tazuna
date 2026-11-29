# tazuna (手綱)

A lean terminal coding agent for any model. Claude runs through the official `claude` CLI on
your own subscription; DeepSeek, GPT, Kimi, GLM, Mistral and others run on tazuna's own agent loop. Every change is
benchmarked before it stays.

[Install](#install) · [Results](#results) · [What it does](#what-it-does) · [Other models](#models-beyond-claude) ·
[Changelog](CHANGELOG.md) · [Roadmap](ROADMAP.md)

## Install

macOS and Linux:

```sh
curl -fsSL https://raw.githubusercontent.com/suwandre/tazuna/main/install.sh | sh
```

Windows (PowerShell):

```powershell
irm https://raw.githubusercontent.com/suwandre/tazuna/main/install.ps1 | iex
```

The binary goes to `~/.local/bin` (on Windows also onto your PATH; `TAZUNA_INSTALL_DIR` picks another folder), and
`tazuna update` replaces it with the newest release later. Releases have builds for macOS (Apple silicon, Intel), Linux
(x86_64, ARM) and Windows (x86_64).

You also need git, and for Claude the [`claude` CLI](https://docs.claude.com/en/docs/claude-code), logged in. On Windows,
Git for Windows too: like Claude Code there, tazuna runs commands in Git Bash. From source: `cargo install --path .`.

The desktop app is on the [releases page](https://github.com/suwandre/tazuna/releases) (tags `desktop-v…`): a .dmg for
macOS (Apple silicon), an .msi or setup .exe for Windows, an AppImage, .deb or .rpm for Linux. The macOS build is not
notarized by Apple, so macOS calls the downloaded .dmg "damaged". Clear its quarantine flag first, then open it and drag
tazuna to Applications:

```sh
xattr -d com.apple.quarantine ~/Downloads/tazuna_*_aarch64.dmg
```

## Start

```sh
cd your-repo
tazuna                                          # Claude; the router picks model and effort
tazuna --model claude-sonnet-5-5 --effort high
tazuna -c                                       # continue this repo's last session
tazuna --run task.txt                           # one task, headless, result as JSON
```

Type a task and press enter. `/model` switches to another model mid-session (Claude or the own loop) and asks its effort
after, `/effort` changes only the effort (the conversation goes on), `/login` adds a provider's key or signs in, `/mcp` brings your
tools, `/keys` lists every key and command.

## Results

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/img/harnesses-dark.svg">
  <img alt="Judge score against cost per task on the same Claude model, Claude Code 2.1.332 against tazuna 0.1.235, six Go PRs, three runs each (2026-11-28). Haiku 5.5: low 6.78 at $0.05 against 6.39 at $0.04, medium 6.39 at $0.12 against 6.50 at $0.12, high (cut short at 8 and 9 runs) 6.96 at $0.30 against 6.04 at $0.27. Sonnet 5.5: low 5.97 at $0.24 against 5.97 at $0.19, medium 6.19 at $0.26 against 5.94 at $0.21. Opus 5.5: low 6.42 at $0.54 against 6.47 at $0.41, medium 6.94 at $1.05 against 6.83 at $0.93" src="docs/img/harnesses-light.svg">
</picture>

Judged by a blind GPT-6.2 Sol xhigh through SubRouter: one pool per task and config holding both harnesses' runs, two
passes in two orders, each run's hidden-test results given. A point is the mean of the six task means; its cost the mean
per run at API prices (claude's own total), per task.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/img/versions-dark.svg">
  <img alt="Judge score, cost per task and runs passing every hidden test over versions, every run judged again in one blind GPT-6.2 Sol pool per task and model (2026-11-28). Opus 5.5 low: Claude Code 2.1.319 (2026-11-09, Mac) 6.42, $0.55, 8 of 12, then 2.1.332 (2026-11-28, VM) 6.47, $0.54, 13 of 18; tazuna 0.1.83 6.17, $0.40, 8 of 12, then 0.1.235 6.42, $0.41, 12 of 18; 0.1.83 in boss mode 6.00, $0.25, 7 of 12. Opus 5.5 medium: Claude Code 2.1.295 (2026-10-09, Mac) 7.08, $0.91, 8 of 12, then 2.1.332 6.67, $1.05, 11 of 18; tazuna 0.0.28 7.29, $0.66, 8 of 12, then 0.1.235 6.86, $0.93, 12 of 18; 0.0.32 in boss mode 7.42, $0.45, 8 of 12. Sonnet 5.5 medium: tazuna 0.0.37 (2026-10-11, Mac, 1 run a task) 6.00, $0.22, 4 of 6, then 0.1.235 5.69, $0.21, 10 of 18; Claude Code 2.1.332 6.06, $0.26, 10 of 18" src="docs/img/versions-light.svg">
</picture>

Judged again on 2026-11-28: every surviving complete set of these setups went into one pool per task and model with the
2026-11-28 runs (blind GPT-6.2 Sol xhigh through SubRouter, two passes, hidden-test results given), so old and new runs
are scored side by side by one judge; the 2026-11-28 runs score up to 0.27 apart from their own round's pools. Setups
differ beyond the version: the earlier rounds ran on the Mac (the October ones before the jail that keeps agents off the
web and the repos' history), 2 runs a task (Sonnet 0.0.37: 1), and boss mode did not run on 2026-11-28. Not rebuilt: the
2026-11-10/11 rounds (Claude Code 2.1.322, tazuna 0.1.91-0.1.96), whose diffs survive but whose result rows were lost.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/img/own-loop-dark.svg">
  <img alt="Judge score against cost per task on DeepSeek V4.1 Flash 1017 on Mistral's API, four harnesses at three thinking levels, three Go PRs, three runs each (2026-11-28). tazuna 0.1.235: off 4.89 at $0.12, high 6.39 at $0.16, max 6.39 at $0.17. OpenCode 2.4.2: off 4.33 at $0.17, high 6.06 at $0.19, max 6.33 at $0.34. OMP 19.2.1: off 3.61 at $0.28, high 6.33 at $0.15, max 6.33 at $0.17. pi 1.7.0: off 5.44 at $0.15, high 6.39 at $0.17, max 6.17 at $0.18" src="docs/img/own-loop-light.svg">
</picture>

Judged by the same blind GPT-6.2 Sol xhigh, two passes, one pool per task and level holding the four harnesses' runs. A
run cut off at the 90-minute limit (after one re-run) is judged from the diff it left, so every harness has all 9
attempts in the mean. A point is the mean of the three task means; its cost the mean per finished run at Mistral's API
prices, per task.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/img/same-model-dark.svg">
  <img alt="Minutes per task with the same model: DeepSeek V4.1 Flash, Mistral Vibe CLI 21 minutes against tazuna 7; Kimi K3.1 Pro, Kimi Code 20.5 minutes against tazuna 14.3" src="docs/img/same-model-light.svg">
</picture>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/img/memory-dark.svg">
  <img alt="Peak memory, tazuna 0.1.235 on the bench VM: tazuna's UI 10.6 MB against Claude Code's own UI 190 MB (2026-10-08, not measured again); a whole agent run 17 MB on tazuna's own loop, 115-116 MB for pi 1.7.0, 246-250 MB for tazuna on the claude CLI 2.1.332, 302-329 MB for OMP 19.2.1, 508-557 MB for OpenCode 2.4.2" src="docs/img/memory-light.svg">
</picture>

In short: on the same Claude model, tazuna 0.1.235 and Claude Code 2.1.332 score level within judge noise in the six
complete model and effort configs of the 2026-11-28 round; on Haiku high, cut short at 8-9 runs each, Claude Code leads
by 0.92, too few runs to tell. tazuna costs less in six of seven: 20-24% less on four, 10-11% on Opus medium and Haiku
high (inside cost noise), the same on Haiku medium. On Opus medium its lead shrank from 25% (2026-11-11) to 11%. It
finished faster in six of seven, with 8 runs at once on one VM. On a cheap model (DeepSeek V4.1 Flash on Mistral's
API, 2026-11-28), tazuna's own loop, OpenCode, OMP and pi all score within judge noise at high and at max, tazuna first
at both (level with pi at high); with thinking off pi leads tazuna by 0.55 (within noise), OMP trails both beyond it,
and tazuna costs the least (23% under pi). High to max adds nothing measurable for any of them, while OpenCode's cost
nearly doubles; OMP finished fastest at both. tazuna 0.1.236 fixed two causes found in that round's transcripts
(2026-11-29, A/B against 0.1.235 on the same three Go tasks, so the gain may read high; rivals' runs from the day before,
judged in the same pools): at high 7.94 against 6.50 for both 0.1.235 and pi, at half the cost, in 22 minutes against
pi's 38 and OMP's 28; at off level with pi (5.16 against 5.39). Only DeepSeek on Mistral's API is measured so far; a
same-day round on three other tasks is running. Command Code scored higher at twelve times the cost and ran past the time
limit (2026-11-09). Judged again in one pool with their earlier runs (2026-10-09 to 11-09), neither harness's score
moved beyond noise on Opus low, Opus medium or Sonnet medium; on Opus medium tazuna's cost per task rose 41% since
0.0.28, Claude Code's 16%.

How to read these: tasks are real merged PRs (Go: caddy, hugo, k6, prometheus, terraform) with the PR's own tests hidden
from the agent, and a blind judge scoring every candidate for a task together (GPT-6.2 Sol xhigh for the 2026-11-28
rounds; Fable 5.2 high, Opus 5.5 xhigh or an earlier Sol for older rounds). One run varies by about ±1.5 judge points, so
judge differences under 0.75 count as noise, and cost differences under 15%. Judges disagree on single runs, so compare
means within a round, not scores across rounds. All rounds since 2026-11-09 run on one Linux VM, every harness in the
same sandbox. Every measured change is in the [changelog](CHANGELOG.md); the kit is in [bench/](bench/README.md); the
charts come from [docs/charts.py](docs/charts.py).

<details>
<summary>The numbers as tables</summary>

Claude path, seven models and efforts, the same six Go PRs × 3 runs, Claude Code 2.1.332 against tazuna 0.1.235
(2026-11-28). Each cell reads Claude Code / tazuna. Judge: blind GPT-6.2 Sol xhigh, one pool per task and config, 2
passes, the mean of the task means. Cost: the sum over the six tasks of the mean cost per run, at API prices. Minutes:
the same sum; 8 runs went at once on the bench VM, so they are not comparable with earlier rounds. Cached input: cache
reads over all input (input + cache writes + cache reads), as tazuna's own stats count cache hits, the mean over runs;
tazuna's is 0.7-3.2 points lower because it reads 15-21% fewer cached tokens a run (fewer calls, a shorter prompt) and
writes about as many.

| Model, effort | Judge | All hidden tests pass | Cost, six tasks | Minutes | Cached input |
|---|---|---|---|---|---|
| Haiku 5.5 low | 6.78 / 6.39 | 11 / 9 of 18 | $0.28 / $0.22 (-22%) | 109 / 89 | 96.3% / 95.0% |
| Sonnet 5.5 low | 5.97 / 5.97 | 9 / 9 of 18 | $1.43 / $1.15 (-20%) | 67 / 72 | 94.8% / 91.6% |
| Opus 5.5 low | 6.42 / 6.47 | 13 / 12 of 18 | $3.26 / $2.48 (-24%) | 95 / 87 | 94.8% / 91.6% |
| Haiku 5.5 medium | 6.39 / 6.50 | 10 / 10 of 18 | $0.71 / $0.73 (+3%) | 146 / 130 | 97.0% / 96.3% |
| Sonnet 5.5 medium | 6.19 / 5.94 | 10 / 10 of 18 | $1.59 / $1.27 (-20%) | 81 / 76 | 94.3% / 91.5% |
| Opus 5.5 medium | 6.94 / 6.83 | 11 / 12 of 18 | $6.31 / $5.59 (-11%) | 128 / 114 | 96.0% / 93.2% |
| Haiku 5.5 high, cut short | 6.96 / 6.04 | 6 of 8 / 5 of 9 | $1.77 / $1.60 (-10%) | 129 / 121 | 97.4% / 96.4% |

A second judge on Opus medium, GPT-6.2 Astra xhigh: Claude Code 6.56, tazuna 6.75. The judges: on pools Fable 5.2 high
had judged, Sol orders 68% of the answer pairs Fable tells apart the same way on code tasks (60 answers) and 54% on answer
and review tasks (48 answers), where Fable agrees with itself on 76% across re-judged pools (2,128 pairs). Sol and Astra
order 51% of the 67 pairs Sol tells apart on Opus medium the same way, while both have the harnesses level. Per-run scores
depend on the judge, so compare means within a round; these scores are not comparable with the Opus- and Fable-judged
rounds below.

Over versions, every surviving run of these setups judged again in one pool per task and model with the 2026-11-28 runs
(blind GPT-6.2 Sol xhigh, 2 passes, 2026-11-28). Judge, cost per task and cached input as above; tests are runs passing
every hidden test:

| Model, effort | Harness | Date, machine, runs a task | Judge | All hidden tests pass | Cost per task | Cached input |
|---|---|---|---|---|---|---|
| Opus 5.5 low | Claude Code 2.1.319 | 2026-11-09, Mac, 2 | 6.42 | 8 of 12 | $0.55 | 95.0% |
| | Claude Code 2.1.332 | 2026-11-28, VM, 3 | 6.47 | 13 of 18 | $0.54 | 94.8% |
| | tazuna 0.1.83 | 2026-11-09, Mac, 2 | 6.17 | 8 of 12 | $0.40 | 93.0% |
| | tazuna 0.1.83, boss mode | 2026-11-09, Mac, 2 | 6.00 | 7 of 12 | $0.25 | 86.6% |
| | tazuna 0.1.235 | 2026-11-28, VM, 3 | 6.42 | 12 of 18 | $0.41 | 91.6% |
| Opus 5.5 medium | Claude Code 2.1.295 | 2026-10-09, Mac, 2 | 7.08 | 8 of 12 | $0.91 | 95.9% |
| | Claude Code 2.1.332 | 2026-11-28, VM, 3 | 6.67 | 11 of 18 | $1.05 | 96.0% |
| | tazuna 0.0.28 | 2026-10-09, Mac, 2 | 7.29 | 8 of 12 | $0.66 | 93.8% |
| | tazuna 0.0.32, boss mode (opt-in then) | 2026-10-10, Mac, 2 | 7.42 | 8 of 12 | $0.45 | 80.4% |
| | tazuna 0.1.235 | 2026-11-28, VM, 3 | 6.86 | 12 of 18 | $0.93 | 93.2% |
| Sonnet 5.5 medium | tazuna 0.0.37 | 2026-10-11, Mac, 1 | 6.00 | 4 of 6 | $0.22 | 91.8% |
| | Claude Code 2.1.332 | 2026-11-28, VM, 3 | 6.06 | 10 of 18 | $0.26 | 94.3% |
| | tazuna 0.1.235 | 2026-11-28, VM, 3 | 5.69 | 10 of 18 | $0.21 | 91.5% |

Claude path, Opus 5.5 medium, six Go PRs × 3 runs, one Opus 5.5 xhigh judge pool per task, cost the sum of task medians
(2026-11-11; Claude Code 2.1.322):

| Task | Claude Code | tazuna 0.1.96 | tazuna 0.1.95 |
|---|---|---|---|
| caddy | 8.33 · $0.50 | 8.00 · $0.48 | 8.00 · $0.45 |
| hugo (section slug) | 7.33 · $0.48 | 8.00 · $0.31 | 7.67 · $0.34 |
| hugo (template return) | 5.67 · $1.62 | 6.67 · $1.10 | 5.00 · $1.11 |
| k6 | 7.00 · $1.19 | 6.67 · $0.90 | 6.33 · $0.72 |
| prometheus | 7.67 · $1.06 | 6.67 · $1.09 | 7.33 · $0.85 |
| terraform | 4.00 · $0.68 | 4.00 · $0.26 | 4.00 · $0.34 |
| **all six** | **6.67 · $5.52 · 71 min** | **6.67 · $4.15 · 45 min** | **6.39 · $3.82 · 52 min** |

Low against medium effort, the same six PRs × 3 runs, judged per effort (2026-11-10; tazuna 0.1.93):

| Task | Claude Code low | tazuna low, no explorer | Claude Code medium | tazuna medium (default) |
|---|---|---|---|---|
| caddy | 8.00 · $0.29 | 5.00 · $0.16 | 8.33 · $0.49 | 8.00 · $0.43 |
| hugo (section slug) | 7.00 · $0.35 | 7.00 · $0.22 | 7.67 · $0.51 | 7.67 · $0.34 |
| hugo (template return) | 7.00 · $0.86 | 5.67 · $0.58 | 6.00 · $1.62 | 5.33 · $1.19 |
| k6 | 6.00 · $0.48 | 7.00 · $0.33 | 7.33 · $1.20 | 6.67 · $0.68 |
| prometheus | 7.67 · $0.64 | 8.00 · $0.53 | 7.67 · $1.02 | 7.33 · $0.91 |
| terraform | 5.00 · $0.40 | 5.00 · $0.26 | 4.67 · $0.68 | 4.00 · $0.34 |
| **all six** | **6.78 · $3.02** | **6.28 · $2.08** | **6.94 · $5.52** | **6.50 · $3.89** |

Medium adds about 0.2 judge points over low for either harness, at about 1.8× the cost.

Own loop, DeepSeek V4.1 Flash 1017 on Mistral's API (the Vibe plan) at three thinking levels, three Go PRs (caddy, hugo,
k6) × 3 runs per harness and level, no web for any agent and a build cache of its own per run, tazuna 0.1.235 against
OpenCode 2.4.2, OMP 19.2.1 and pi 1.7.0 (2026-11-28). Judge: blind GPT-6.2 Sol xhigh, one pool per task and level, 2
passes, the mean of the task means over all 9 attempts; a run cut off at the 90-minute limit after one re-run (OMP and
pi, one hugo run each at off) is judged from the diff it left, and the finished runs alone are in brackets. Cost: the sum
over the three tasks of the mean cost per finished run, at Mistral's API prices. Minutes: the same sum; off ran 8 at
once on the VM, overloaded, high and max 6 at once, and the re-runs 3 at once (6 at off, 1 at max): compare minutes
within a level only. Cached input as above. Every agent call went out at its level (OpenCode, OMP and pi checked in a
relay log, tazuna by a smoke call).

| Level | Harness | Judge | caddy / hugo / k6 | All hidden tests pass | Cost, three tasks | Minutes | Cached input |
|---|---|---|---|---|---|---|---|
| off | pi 1.7.0 | 5.44 (5.97) | 7.33 / 4.17 / 4.83 | 4 of 9 | $0.46 | 111 | 98.0% |
| | **tazuna 0.1.235** | 4.89 | 6.50 / 3.83 / 4.33 | 3 of 9 | $0.36 | 76 | 97.8% |
| | OpenCode 2.4.2 | 4.33 | 5.67 / 3.17 / 4.17 | 2 of 9 | $0.51 | 79 | 98.6% |
| | OMP 19.2.1 | 3.61 (3.78) | 2.67 / 3.00 / 5.17 | 2 of 9 | $0.84 | 118 | 99.0% |
| high | **tazuna 0.1.235** | 6.39 | 8.33 / 5.00 / 5.83 | 6 of 9 | $0.48 | 52 | 98.1% |
| | pi 1.7.0 | 6.39 | 9.33 / 5.17 / 4.67 | 5 of 9 | $0.50 | 38 | 97.4% |
| | OMP 19.2.1 | 6.33 | 8.33 / 4.17 / 6.50 | 6 of 9 | $0.44 | 28 | 98.0% |
| | OpenCode 2.4.2 | 6.06 | 8.33 / 4.17 / 5.67 | 6 of 9 | $0.56 | 47 | 98.2% |
| max | **tazuna 0.1.235** | 6.39 | 8.33 / 4.83 / 6.00 | 5 of 9 | $0.52 | 41 | 97.8% |
| | OpenCode 2.4.2 | 6.33 | 9.17 / 5.17 / 4.67 | 5 of 9 | $1.03 | 60 | 98.6% |
| | OMP 19.2.1 | 6.33 | 8.67 / 4.33 / 6.00 | 6 of 9 | $0.51 | 32 | 98.3% |
| | pi 1.7.0 | 6.17 | 8.83 / 4.50 / 5.17 | 6 of 9 | $0.54 | 40 | 97.9% |

Thinking pays: off to high adds 0.95-2.72 judge points for every harness (beyond noise for all four) at 48% less to 35%
more cost. High to max moves no score beyond noise and costs 8-15% more, OpenCode 84% more.

The same three PRs earlier, at high only on one SubRouter route, × 3 runs, no web for any agent and a build cache of its
own per run (2026-11-12). Judge: blind Fable 5.2 high, the mean of the per-task means (not comparable with the Sol scores
above):

| Harness | Judge | caddy / hugo / k6 | All hidden tests pass | Median minutes |
|---|---|---|---|---|
| OpenCode 2.2 | 6.44 | 8.00 / 5.33 / 6.00 | 46/54 | 42 |
| OMP 18.18 | 6.00 | 7.00 / 5.33 / 5.67 | 41/54 | 30 |
| **tazuna 0.1.106** | **5.78** | 7.67 / 4.00 / 5.67 | **43/54** | **29** |
| pi 1.5 | 5.78 | 8.33 / 4.33 / 4.67 | 45/54 | 24 |

Earlier rounds overstated OMP and pi: some of their runs read the merged fix or its hidden tests from web mirrors, and
later DeepSeek agents of every harness read the hidden tests' names out of the shared Go build cache. The bench now
gives agents no web, hides the repo's history, and gives each run its own build cache; leakscan flags any transcript
holding three of the hidden tests' new names.

Same model, its maker's harness, four Go PRs, one run each (DeepSeek 2026-11-07, Kimi 2026-10-29/30):

| Model | Harness | Judge | Hidden tests | Minutes per task | Cost per task |
|---|---|---|---|---|---|
| DeepSeek V4.1 Flash (Mistral's API) | **tazuna 0.1.73** | **8.00** | **11/11** | **7** | ~$0.06-0.35 |
| | Mistral Vibe CLI 3.1, max | 7.50 | 10/11 | 21 | plan usage |
| Kimi K3.1 Pro (SubRouter) | **tazuna 0.1.4** | 6.88 | 11/13 | **14.3** | **$0.05** |
| | Kimi Code 2.4.0 | 7.25 | 11/13 | 20.5 | $0.11 |

Earlier round, eight harnesses on Claude Sonnet 5.5 high, six Go PRs × 2 runs (2026-10-07, tazuna 0.0.11): tazuna 6.67,
OMP 6.54, Claude Code 6.38, Hermes 6.21, pi 6.08, tazuna lean 6.04, OMO 5.38, Empryo 5.12 (judge; median cost
$0.28-0.55 a task).

Footprint, tazuna 0.1.235 on the bench VM (Linux x86_64, 8 vCPU, 2026-11-28): binary 8.4 MB; UI 10.6 MB RAM, ~1.8% CPU
while animating, first frame in 5.9 ms. A whole agent run on one small fix: 17 MB on the own loop (DeepSeek V4.1 Flash on
Mistral's API), 246-250 MB on the claude CLI 2.1.332; on the same Mistral model pi 1.7.0 115-116 MB, OMP 19.2.1 302-329
MB, OpenCode 2.4.2 508-557 MB. Claude Code's own UI was not measured again: 190 MB, 0.45 s to start (2026-10-08, on the
Mac).

</details>

## What it does

- **Two paths, one UI.** Claude runs through the official `claude` CLI, headless, on your subscription: no token reuse,
  no impersonation. Every other model runs on tazuna's own loop, on any OpenAI-compatible, Responses or Anthropic
  Messages API. A task the cheap model cannot finish can go to Opus (on by default with `--provider`; `--no-escalate`).
- **Verified, not claimed.** When the agent says it is done, tazuna runs the tests and type checks for what changed and
  sends failures back, up to two rounds. Type errors from an edit come back right after the edit.
- **Lean by default.** The router puts tiny repos on Sonnet and the rest on Opus at medium effort. Repos with agent
  config run Claude Code's own prompt with the repo's settings, hooks and skills; others run a ~10-line prompt with four
  tools. Long command output is cut to its start and end. Boss mode (`/boss`; the default for `--run` on Opus) lets Opus
  direct while Haiku workers read, edit and test.
- **MCP for every model.** `/mcp add atlassian https://mcp.atlassian.com/v1/mcp`, then `/mcp on`, and "fix ABC-123" is
  enough. Servers that need a login get one in the browser, as tazuna itself; on Claude your claude.ai connectors come
  along. The list is `~/.config/tazuna/mcp.json`, in Claude Code's format.
- **A terminal UI that stays small.** Two designs (`ctrl-t`, remembered; zen by default, cockpit shows context, cache, cost, tools and
  files as they change), click and drag in the message box, `@` for files, images with `ctrl-v`, `!cmd` to run a
  command and send its output to the model, `/diff`, `/rewind`, `/resume`, and permission modes on `shift-tab` (auto,
  ask, edits, plan).
- **Recordings.** Every session is saved to `~/.local/share/tazuna/sessions/` and replays like a video:
  `tazuna <file>.jsonl`.
- **And:** `/loop` builds the open items of a `TODO.md` one by one, `/jira ABC-123` puts a ticket in the message without
  MCP, `--review-model` adds an independent reviewer, `tazuna --log` shows the run log.

## Models beyond Claude

`/model` shows the providers on the left and the selected one's models on the right, with prices and benchmark
scores; typing searches every provider at once. A provider without a key is greyed out until you log in: `/login` lists
the providers, and picking one opens the page where its keys are made in your browser and asks for the key. tazuna keeps
it in `~/.config/tazuna/keys.json` (readable by you only) and puts the provider on `~/.config/tazuna/trusted-providers`,
since it will see your code. A key in the environment (`MORTERA_API_KEY` and so on) still works and wins.

Five plans take a sign-in instead of a key, in `/login` and the desktop's Settings: **ChatGPT** through OpenAI's own Sign
in with ChatGPT for open-source apps (requests use your ChatGPT plan; manage it at chatgpt.com/settings/usage), and
**GitHub Copilot**, **SuperGrok**, **Gemini CLI** and **Antigravity**, which send another app's identity (OpenCode's
GitHub app and Copilot CLI's headers, xAI's Grok CLI, Google's sign-in as Gemini CLI or Antigravity): each says so with
its provider's terms before the first sign-in, and you confirm once. Google's terms forbid both Google logins outside
their own apps and let Google suspend the account for it, which it has done for Antigravity: use them at your own risk.
Signing out of them deletes tazuna's tokens only: the grant stays at Google until you remove it at
myaccount.google.com/connections, which also signs Gemini CLI or Antigravity itself out. Their tokens stay in
`~/.config/tazuna/logins/` (readable by you only), never in an environment the agent's commands see; tazuna never picks
their models on its own. Claude models a plan serves (Copilot's, Antigravity's) are offered as that plan's; Claude's own
login is never used outside the claude CLI.

- **SubRouter** (DeepSeek, GPT, Kimi, GLM, MiniMax ...): your own key, or `tazuna subrouter --manage` makes one with the
  providers tazuna checked (they differ a lot: some serve another model, some barely cache); `tazuna subrouter --apply`
  sets them on your own key.
- **Mistral** and **Mistral Vibe**: the same models on Mistral's API, billed per token on an API key, or against the Vibe
  plan on the Vibe API key (chat.mistral.ai/code/extensions, under "Advanced >"; shown "on your plan"). A key saved for
  both before 0.1.198 is used by neither until you say which it is on its row.
- **Mortera** (Gemini, GPT, Kimi, Grok, Qwen, GLM, DeepSeek ... at reseller prices): once its key is in, `/model` lists
  every text model on its list, as not checked yet.
- **OpenRouter**: every model on its list that takes tools (about 300), newest free ones first, then the newest paid
  ones. Free models are rate-limited, and their providers may keep or train on your code.
- **Kenari** (a gateway priced in rupiah): every chat model on its list that takes tools (85, Claude included, billed by
  kenari), the free ones first (5 calls a minute and 50 a day without a top-up), each with its own effort levels.
- **TokenRouter**: create a key in [API Keys](https://www.tokenrouter.com/console/token), then choose TokenRouter in
  `/login` or desktop **Settings → Providers**. The picker lists its text models from its public catalog, read without a
  key, so they show before one is saved. Try `deepseek/deepseek-v4.1-flash-1017-free`, which the catalog lists as free.
  Available models depend on your key, and picker prices are estimates from the public catalog (the base rate for tiered
  models: long prompts cost more). TokenRouter publishes no privacy policy or terms and reuses cached results across
  upstream providers it does not name, which may keep or train on your code: it stays untrusted until you allow it.
- **Anything else** OpenAI-compatible: `--provider URL --key-env VAR --model ID` (its host on the trusted list, or
  `--data any`).

## Safety

- tazuna expects a git repo: in auto mode (the default) the agent edits and runs commands without asking, and `git diff`
  is the review. Auto still asks before a destructive command: rm, chmod or chown outside the project (the temporary
  folders count as inside), `git push --force`, `git reset --hard`, `git clean -f`, sudo, and disk or system tools such
  as dd, diskutil and mkfs. Full mode (`--mode full`, or shift-tab) never asks. A project outside a repo starts in ask mode; a plain chat keeps
  your mode.
- A repo's `CLAUDE.md` / `AGENTS.md` go into the prompt; a repo whose config runs code (hooks, skills) asks "Trust this
  repo?" once. In repos you did not write, add `--no-project-instructions`.
- On the own loop the provider key never reaches the agent's commands, and keys saved in tazuna (and the managed
  SubRouter key) are never put in tazuna's environment. Keys you export in your shell are visible to Claude's commands,
  as in any terminal. MCP logins sit
  in `~/.config/tazuna/mcp-auth/`, readable by you only.

## Development

`cargo build --release`, `cargo test`. [ROADMAP.md](ROADMAP.md) holds the goals, the order of work and what was tried
or ruled out; [CHANGELOG.md](CHANGELOG.md) every change with its numbers; [bench/README.md](bench/README.md) the
benchmark kit.
