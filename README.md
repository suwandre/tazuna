# tazuna (手綱)

A coding agent for your terminal and desktop. Trace a bug in the terminal, then open the same conversation
on the desktop to review the diff, commit it and open the pull request. Switch models with `/model` without starting over.

After an edit, tazuna runs the tests it can identify for the changed files. If a test fails, it sends the
output back to the model for up to two more attempts.

[Install](#install) · [First task](#start) · [Benchmarks](#results) · [User guide](docs/GUIDE.md)

## Install

**macOS or Linux**

```sh
curl -fsSL https://raw.githubusercontent.com/suwandre/tazuna/main/install.sh | sh
```

**Windows** · PowerShell with [Git for Windows](https://git-scm.com/download/win) installed

```powershell
irm https://raw.githubusercontent.com/suwandre/tazuna/main/install.ps1 | iex
```

**Prefer a desktop app?** Pick a `desktop-v` build on the [releases page](https://github.com/suwandre/tazuna/releases). On a Mac it needs macOS 13.3 or later.
[Desktop setup](docs/GUIDE.md#desktop) · [Manual install and updates](docs/GUIDE.md#terminal)

## Start

If you use Claude, install [Claude Code](https://code.claude.com/docs/en/setup) and run `claude auth login`
once. Skip this step if you're already signed in or want to use a different model.

Open a Git repository you trust and run:

```sh
tazuna --mode ask
```

`ask` lets you review proposed edits and commands. Without that flag, tazuna defaults to `auto` in a Git
repository and can edit files and run commands without asking first.

**Using another model?** Type `/login` to connect your provider, then `/model` to pick a model.
You can also [connect a local model server](docs/GUIDE.md#local-models).

Try this in a project with tests:

> Pick one test. Show me the code it covers and one edge case it misses. Don't edit anything yet.

Then follow up in the same conversation:

> Add a test for that case and run it. Leave the implementation alone.

Type `/diff` to review the change. To pick up where you left off, run `tazuna -c --mode ask` in the same repository.

| In a session | What it does |
| --- | --- |
| `@` | Pick a file to include in your message |
| `Shift+Tab` | Change the permission mode |
| `Esc` | Stop the current task |
| `/usage` | Check plan usage and provider balances |
| `/automations` | Messages that send themselves, [on a schedule](docs/GUIDE.md#automations) |
| `/phone` | Go on [on your phone](docs/GUIDE.md#on-your-phone), from any network |
| `/sync` | What [all your computers](docs/GUIDE.md#all-your-computers-together) used, together |
| `/keys` | List commands and shortcuts |

## Results

These measurements are from **tazuna 0.4.24**, December 18–19, 2026, and on Windows from **0.9.0**, December 23.
Indigo marks tazuna, regardless of rank.

[Interactive report](docs/benchmarks/tazuna-0424.html) (download the HTML and open it locally) · [macOS chart](docs/img/pc0424-mac.png) · [Linux chart](docs/img/pc0424-linux.png) · [Windows chart](docs/img/pc090-windows.png)

### Claude: score and cost

On eight build and analysis tasks, tazuna's estimated cost was **18–27% lower** than Claude Code's with
the same model and effort. The blind judge's average scores differed by at most 0.25 points out of 10.
Costs use API prices for the tokens consumed, not the price of a subscription.

![Judge scores and total cost by model and effort. At medium effort on Opus, tazuna scored 8.56 at $10.34 versus Claude Code's 8.42 at $13.62 across 24 runs each.](docs/img/claude-0424-score-cost.png)

### DeepSeek: five coding agents

Only tazuna passed **408/408 checks at both effort levels** on the eight tasks. On six Go pull requests,
OMP passed the most checks. The five agents' average Go scores were within the benchmark's 0.75-point noise threshold.

![Five agents running DeepSeek V4.1 Flash. At high and low effort, tazuna scored 8.46 and 8.58 on build and analysis, and passed 58 and 55 of 72 checks on the Go pull requests.](docs/img/own-loop-0424-field.png)

### Memory and startup

With its own agent loop, tazuna used **4.4 MiB at idle on macOS and 1.3 MiB on Linux**. The same local simulator
supplied the replies, so these tests measure the tools rather than the models. The lineup varies by test.

![Ten CLIs on macOS and Linux. tazuna had the lowest median in 15 of 17 metrics on macOS and 14 on Linux. pi used the least idle CPU. After 100 turns tazuna held 13.5 MiB on macOS and 6.9 on Linux.](docs/img/pc0424-field.png)

On Windows, tazuna 0.9.0 used **2.2 MiB at idle** and took its first input after **194 ms**, against 39.2 MiB and 672 ms for
Claude Code. It was behind in steady work: ten minutes took 24.0 s of CPU time, against Claude Code's 8.6 s. A fix in 0.13.0
[brought that level](bench/PC.md#ten-minutes-of-steady-work-on-windows-2026-12-24): 10.2 and 8.8 s in two later runs of
tazuna's own loop with it, beside 10.0 s for Claude Code. The chart shows 0.9.0. Nearly every tool here is a newer version
than in the chart above, so don't compare the two.

![Nine CLIs on Windows. tazuna 0.9.0 had the lowest median in 13 of 17 metrics. pi used the least CPU for one reply: 422.6 ms, against tazuna's 538.8.](docs/img/pc090-windows-field.png)

[PC measurements](docs/PC-0424.md) · [Windows measurements](bench/PC.md#090-round-windows-2026-12-23) · [Scores and methodology](CHANGELOG.md#tazuna-0424-against-claude-code-on-the-claude-plan-and-five-own-loops-on-deepseek-v41-flash-2026-12-18-to-12-19-bench-only) · [Raw runs](bench/realwork/round-0424/) · [Benchmark kit](bench/README.md)

## Models beyond Claude

DeepSeek, GPT, Kimi, Mistral and other models use tazuna's own agent loop. The provider you choose receives
your prompts and relevant code. Read the [provider and sign-in notes](docs/GUIDE.md#providers) before connecting an account.

## Safety

Only trust project hooks and skills you've reviewed. For an unfamiliar checkout, use
`tazuna --mode ask --no-project-instructions`. [Permissions and data](docs/GUIDE.md#permissions-and-data) · [Security model](SECURITY_MODEL.md)

## Development

Build with `cargo build --release` and test with `cargo test`. [Changelog](CHANGELOG.md) · [Roadmap](ROADMAP.md)
