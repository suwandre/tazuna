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

**Agent loop** (2026-12-18/19, tazuna 0.4.24, a blind judge, GPT-6.3 Astra, scoring every run 1-10;
[details](CHANGELOG.md)). On the Claude path tazuna and Claude Code scored the same in every model and effort setup
(all within noise), and tazuna cost 18-27% less on eight work-shape tasks and 4-16% less on six Go PRs. On one cheap
model, DeepSeek V4.1 Flash, tazuna's own loop was the one harness of five to pass every hidden test on the work-shape
tasks at both efforts, and it scored highest there; on the Go PRs all five were level.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/img/claude-grid-0424-dark.svg">
  <img alt="tazuna 0.4.24 against Claude Code, judge score tazuna then Claude Code and tazuna's cost difference. Eight work-shape tasks: Opus high 9.00 and 9.04, -22%; Opus medium 8.56 and 8.42, -24%; Opus low 8.46 and 8.21, -27%; Sonnet high 8.71 and 8.77, -18%. Six Go PRs: Opus medium 6.92 and 6.94, -9%; Opus low 6.42 and 6.39, -16%; Sonnet high 7.33 and 7.25, -4%." src="docs/img/claude-grid-0424-light.svg">
</picture>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/img/own-loop-0424-dark.svg">
  <img alt="DeepSeek V4.1 Flash, judge score at high and low effort, hidden tests at high/low. Work-shape tasks: tazuna 8.46 and 8.58 (408/408), OMP 8.33 and 7.42 (408/390), OpenCode 8.29 and 8.08 (408/400), pi 7.88 and 8.35 (399/407), Freehand 7.75 and 7.60 (402/400). Go PRs: tazuna 6.33 and 6.22 (58/55), OMP 6.36 and 6.33 (60/58), OpenCode 5.92 and 6.39 (56/55), pi 6.47 and 6.08 (57/52), Freehand 5.83 and 6.19 (57/57)." src="docs/img/own-loop-0424-light.svg">
</picture>

**Terminal** ([report](docs/PC-0424.md)): the same scripted session fed to each CLI by a local simulator, no model
calls, on an M5 Pro Mac and on a Linux VM, measured apart. tazuna had a usable input box in 10 ms on the Mac and 14 ms
on Linux (the next CLI 39 and 123 ms), held the least memory while idle (4.4 and 1.3 MiB, the next 16.8 and 12.1), and
used the least CPU and memory answering a reply.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/img/pc0424-launch-dark.svg">
  <img alt="Time to a usable input box, median of 20 warm launches. Mac: tazuna 10.3 ms, Dirge 38.7, Goose 45.8, Maki 54.3, Claude Code 76.4, pi 180.4. Linux VM: tazuna 14.2 ms, Dirge 122.8, Goose 138.2, Claude Code 188.4, Maki 192.1, pi 411.0." src="docs/img/pc0424-launch-light.svg">
</picture>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/img/pc0424-idle-dark.svg">
  <img alt="Memory while idle, median of 10 windows. Mac: tazuna 4.4 MiB, Dirge 16.8, Maki 37.5, Codex 38.9, Freehand 42.1, Claude Code 42.8, pi 98.3, OMP 164.3, OpenCode 281.8. Linux VM: tazuna 1.3 MiB, Dirge 12.1, Claude Code 27.1, Codex 28.7, Maki 29.0, Freehand 33.7, pi 74.8, OMP 201.9, OpenCode 248.7." src="docs/img/pc0424-idle-light.svg">
</picture>

Earlier rounds, the bench leak of 2026-11-28 and every measurement since are in the [changelog](CHANGELOG.md); the kit
is in [bench/](bench/README.md).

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
  command and send its output to the model, `/diff`, `/rewind`, `/resume` (`c` there starts a new conversation that
  picks up from the selected one: a summary of it goes with your next message), and permission modes on `shift-tab` (auto,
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

Six plans take a sign-in instead of a key, in `/login` and the desktop's Settings: **ChatGPT** through OpenAI's own Sign
in with ChatGPT for open-source apps (requests use your ChatGPT plan; manage it at chatgpt.com/settings/usage), and
**GitHub Copilot**, **SuperGrok**, **Gemini CLI**, **Antigravity** and **Devin**, which send another app's identity
(OpenCode's GitHub app and Copilot CLI's headers, xAI's Grok CLI, Google's sign-in as Gemini CLI or Antigravity, the Devin
CLI with the key the official Devin CLI stored at `devin auth login`, read at each use and never copied, or on a Windsurf
(Enterprise) account Windsurf's own sign-in): each says so with its provider's terms before the first sign-in, and you
confirm once.
Google's terms forbid both Google logins outside their own apps and let Google suspend the account for it, which it has
done for Antigravity; Cognition's terms forbid using Devin to build competing products: use them at your own risk.
Signing out of them deletes tazuna's tokens only: the grant stays at Google until you remove it at
myaccount.google.com/connections, which also signs Gemini CLI or Antigravity itself out, the key Windsurf issued to its
sign-in is not revoked, and the Devin CLI stays signed in (`devin auth logout` there). Their tokens stay in
`~/.config/tazuna/logins/` (readable by you only), never in an environment the agent's commands see; tazuna never picks
their models on its own. Claude models a plan serves (Copilot's, Antigravity's) are offered as that plan's; Claude's own
login is never used outside the claude CLI.

- **SubRouter** (DeepSeek, GPT, Kimi, GLM, MiniMax ...): your own key, or `tazuna subrouter --manage` makes one with the
  providers tazuna checked (they differ a lot: some serve another model, some barely cache); `tazuna subrouter --apply`
  sets them on your own key.
- **Mistral** and **Mistral Vibe**: the same models on Mistral's API, billed per token on an API key, or against the Vibe
  plan on the Vibe API key (chat.mistral.ai/code/extensions, under "Advanced >"; shown "on your plan"). A key saved for
  both before 0.1.198 is used by neither until you say which it is on its row. Every call carries the `metadata` Mistral's
  API bills a call against (without it a call goes to the free API allowance even on a Vibe key, measured 2026-12-01). That
  is undocumented: since that date Mistral keeps the Vibe allowance for its own tools, so the Vibe row warns that tazuna may
  break its terms (the per token row does not).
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
- **Your own model server**: in the desktop model picker, choose **Add model server…**. Enter a name and the
  OpenAI-compatible Chat Completions base URL, such as `http://127.0.0.1:8080/v1` on this device or
  `http://gpu-box.lan:1234/v1` on a reachable machine. Add an API key only if the server requires it. Leave Model ID blank
  to fetch `/models`, or enter an exact ID to skip that request. Saved models appear by server in the desktop picker and
  in the terminal's `/model`. Adding a server does not select a model. Selecting it sends prompts and relevant project
  context to that URL; it does not fall back to a cloud model if the server is down. For another machine, use a trusted
  private network or VPN, and make sure the server is listening on an interface the client can reach. Plain HTTP is not
  encrypted. Edit or remove a server from **Add model server…**. Editing keeps the saved model list unless you enter a
  new Model ID or check **Refresh the model list**.
  Effort options are read from each model's `/models` entry when you add the server or refresh its list. They appear in
  the desktop picker and the terminal's `/effort`. **Default** sends no override. For servers that don't advertise effort
  levels, or when you enter a model ID manually, use **Advanced → Effort fallback** only if you know what the server accepts.
  That list applies only to models without usable effort metadata. If you added a server in an older preview, refresh its
  model list once to pick up any advertised levels.
  Server authors can include `"reasoning_effort_levels":["none","low","high","xhigh"]` next to the model's `id` in
  `GET /models`. Use exact Chat Completions `reasoning_effort` values from `none`, `off`, `on`, `minimal`, `low`,
  `medium`, `high`, `xhigh`, and `max`. `[]` means no override is supported, and `off`/`on` can describe a thinking
  switch. Don't include `default`: Tazuna adds it.
- **One-off custom route**: `--provider URL --key-env VAR --model ID` (its host on the trusted list or a saved server,
  or `--data any`).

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
