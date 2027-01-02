<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/img/banner-dark.webp">
    <img alt="tazuna. Hold the reins." src="docs/img/banner-light.webp">
  </picture>
</p>

<p align="center">
  <b>The coding agent that gets more out of your model, and takes less out of your wallet.</b><br>
  In your terminal, on your desktop and on your phone.
</p>

<p align="center">
  <a href="https://tazuna.fyi">Website</a>&ensp;|&ensp;<a href="#install">Install</a>&ensp;|&ensp;<a href="docs/GUIDE.md">Guide</a>&ensp;|&ensp;<a href="docs/BENCHMARKS.md">Benchmarks</a>&ensp;|&ensp;<a href="CHANGELOG.md">Changelog</a>
</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/img/terminal-dark.webp">
  <img alt="tazuna at work in the terminal. Asked to fix a failing test and push it, it finds the cause, changes the test and runs it. The push is turned down, so it asks before it forces it: Allow this command? After the answer it pushes and sums up what was wrong." src="docs/img/terminal-light.webp">
</picture>

<table>
  <tr>
    <td width="33%" valign="top">
      <picture><source media="(prefers-color-scheme: dark)" srcset="docs/img/cents-dark.webp"><img alt="" src="docs/img/cents-light.webp" width="230"></picture>
      <h3>Up to 36% cheaper</h3>
      than other agents, and up to 27% cheaper than Claude Code in one-off runs
    </td>
    <td width="33%" valign="top">
      <picture><source media="(prefers-color-scheme: dark)" srcset="docs/img/gone-dark.webp"><img alt="" src="docs/img/gone-light.webp" width="230"></picture>
      <h3>816 of 816</h3>
      hidden tests passed. The four other agents we tested all missed some
    </td>
    <td width="33%" valign="top">
      <picture><source media="(prefers-color-scheme: dark)" srcset="docs/img/tens-dark.webp"><img alt="" src="docs/img/tens-light.webp" width="230"></picture>
      <h3>Up to 188x lighter</h3>
      on idle memory than other agents, and up to 20x lighter than Claude Code
    </td>
  </tr>
</table>

Same model, same tasks, measured in December 2026. [How, and against whom](docs/BENCHMARKS.md).

The 27% is from one-off runs (`tazuna --run`) on a Claude subscription, in projects without a `CLAUDE.md` or `AGENTS.md`. In projects with one, it was up to 12%.
In everyday sessions tazuna saves less: by our estimate up to 14%, and nothing we can show in projects with one of those files. With an API key it saves less, too. [Why](docs/BENCHMARKS.md#one-off-runs-and-everyday-sessions).

The memory is tazuna's with any model but Claude's:
those run through Claude Code's own CLI, and tazuna then takes [about as much as Claude Code](docs/BENCHMARKS.md#with-a-claude-model).

## Install

**macOS or Linux**

```sh
curl -fsSL https://raw.githubusercontent.com/suwandre/tazuna/main/install.sh | sh
```

Or with Homebrew:

```sh
brew install suwandre/tap/tazuna
```

**Windows**, in PowerShell with [Git for Windows](https://git-scm.com/download/win) installed

```powershell
irm https://raw.githubusercontent.com/suwandre/tazuna/main/install.ps1 | iex
```

Or with WinGet:

```powershell
winget install suwandre.tazuna
```

**Prefer a desktop app?** Get it for macOS, Windows or Linux on the [releases page](https://github.com/suwandre/tazuna/releases): the builds that start with
`desktop-v`. On a Mac it needs macOS 13.3 or later. [First start on each system](docs/GUIDE.md#desktop)

## Start

Open a Git repository you trust and run `tazuna`. Then connect a model, once:

| You have | Do this |
| --- | --- |
| A Claude plan | Install [Claude Code](https://code.claude.com/docs/en/setup) and run `claude auth login`. Already signed in? Then you're done |
| A ChatGPT plan, or a key from one of 80+ providers | Type `/login`, then pick a model with `/model` |
| A model on your own computer | [Add your model server](docs/GUIDE.md#local-models) |

Something to try first:

> Pick one test. Show me the code it covers and one edge case it misses. Then add a test for that case and run it.

In a Git repository tazuna edits files and runs commands by itself, and stops before risky ones such as a forced push.
To approve every step, start it with `tazuna --mode ask` or press `Shift+Tab`.

## What you get

- **Any model, any time.** Your plan, your key or your own computer. `/model` switches in the middle of a conversation.
- **It checks its own work.** After an edit it runs the tests it finds for the changed files. If it broke one, it goes back to fix it.
- **A memory that keeps every word.** Ask "do you remember yesterday, when we fixed the upload?" and it finds the exact message,
  command and output in that project, whichever model did the work.
- **You say how far.** Plan, Ask, Auto and Full: four modes, one key.
- **Lean, or guns blazing.** `Ctrl+T` goes from a quiet view to one with cost, context, cache and every tool, live.
- **Automations.** A brief in the morning, the tests at night, a fix on a branch of its own. [Set one up](docs/GUIDE.md#automations)
- **A browser it uses too.** In the desktop app, ask for something on a page and watch it click, type and read. It asks before it sends, buys or deletes, and you take over with a click. [The browser](docs/GUIDE.md#the-browser)
- **Your phone.** Follow the work and answer its questions from any network. [Pair it with `/phone`](docs/GUIDE.md#on-your-phone)
- **Your other computers.** The chats of your PC, live on your Mac: read them, answer them, start new ones, open the pages they made, use a terminal there. Nothing is copied. [Set it up](docs/GUIDE.md#the-chats-of-your-other-computers)

### The same conversation, in a window of its own

Start in the terminal and go on in the desktop app. Read the change, write on a line and it goes back as your next message,
then commit and open the pull request.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/img/app-dark.webp">
  <img alt="The desktop app: one calm window with a dotted picture on its ground. On the left a slim sidebar, one of its conversations waiting for an answer. In the middle a finished task with the file it changed, what it cost and how much came from the cache." src="docs/img/app-light.webp">
</picture>

## Next to other agents

### Score and cost, next to Claude Code

In one-off runs with the same Claude model and effort, tazuna was 18 to 27% cheaper over eight build and analysis tasks. A judge who didn't know whose work
it read found tazuna's no worse. Those projects have no `CLAUDE.md` or `AGENTS.md`. On Go pull requests in projects that do, tazuna was 4 to 12% cheaper.
[Everyday sessions save less](docs/BENCHMARKS.md#one-off-runs-and-everyday-sessions).

![Judge scores and total cost by model and effort. At medium effort on Opus, tazuna scored 8.56 at $10.34 versus Claude Code's 8.42 at $13.62 across 24 runs each.](docs/img/claude-0424-score-cost.png)

### Hidden tests, next to four others

With the same DeepSeek model, only tazuna passed all 816 hidden tests over the eight tasks, 408 at each effort. On the Go pull requests OMP
passed the most, and the five finished close together. We had used these tasks, and the twenty issues below, while building tazuna.

![Five agents running DeepSeek V4.1 Flash. At high and low effort, tazuna scored 8.46 and 8.58 on build and analysis, and passed 58 and 55 of 72 checks on the Go pull requests.](docs/img/own-loop-0424-field.png)

In a later round over twenty real issues, tazuna was 36% cheaper than OMP. Both passed every hidden test in 36 of 40 runs.

### Memory and startup

The replies came from a simulator, the same for every agent, so this measures the agents and not the models. tazuna runs its own agent loop here.

![Ten CLIs on macOS and Linux. tazuna had the lowest median in 15 of 17 metrics on macOS and 14 on Linux. pi used the least idle CPU. After 100 turns tazuna held 13.5 MiB on macOS and 6.9 on Linux.](docs/img/pc0424-field.png)

Windows was measured later, with newer versions of nearly every agent, so don't compare the two charts.

![Nine CLIs on Windows. tazuna 0.9.0 had the lowest median in 13 of 17 metrics. pi used the least CPU for one reply: 422.6 ms, against tazuna's 538.8.](docs/img/pc090-windows-field.png)

[Every comparison, with its limits and raw runs](docs/BENCHMARKS.md)

## Safety

The provider you choose receives your prompts and the code they need: read the [provider notes](docs/GUIDE.md#providers) before you connect an account.
In a folder that is new to it, tazuna runs none of the project's own checks, hooks or skills until you say so: only allow what you've reviewed. For a checkout you don't know, use `tazuna --mode ask --no-project-instructions`.

[Permissions and data](docs/GUIDE.md#permissions-and-data) | [Security model](SECURITY_MODEL.md)

## Development

Build with `cargo build --release` and test with `cargo test`. The [roadmap](ROADMAP.md) says what is next and what was tried.

## License

tazuna is free to use, at work too, and its code is here to read. It isn't open source: [what you may do with it](LICENSE).
The libraries inside keep [their own licenses](THIRD-PARTY-LICENSES.txt).

<br>

<p align="center"><i>tazuna</i> (手綱) is Japanese for reins. The model does the pulling. The hand is yours.</p>
