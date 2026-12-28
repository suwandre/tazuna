---
name: tazuna
description: Install, set up and script tazuna, a coding agent for the terminal and the desktop that runs on a person's own model plan, API key or local model. Use when somebody asks to install, start, update or automate tazuna.
---

# tazuna

tazuna is a coding agent: a terminal program and a desktop app for macOS, Windows and Linux. It needs no account of its own. The models come from the person's own plan, API key or model server.

## Before you start

- Ask before you install anything. The script puts one program into `~/.local/bin`.
- Leave signing in to the person, and never ask for an API key in the chat. They type it into tazuna themselves.
- A run costs what the person's plan or key costs. Ask before you start one.

## Install

Git comes first; on Windows it is Git for Windows.

macOS and Linux:

```sh
curl -fsSL https://raw.githubusercontent.com/suwandre/tazuna/main/install.sh | sh
```

Windows, in PowerShell:

```powershell
irm https://raw.githubusercontent.com/suwandre/tazuna/main/install.ps1 | iex
```

`tazuna --version` shows that it worked. If the shell does not find it, add `export PATH="$HOME/.local/bin:$PATH"` to the shell's profile and open a new terminal. `tazuna update` installs a newer release.

The desktop app is a file on the [releases page](https://github.com/suwandre/tazuna/releases): the newest entry that starts with `desktop-v`. It brings the agent with it. How it is opened the first time on each system: [guide](https://github.com/suwandre/tazuna/blob/main/docs/GUIDE.md#desktop).

## Connect a model

| The person has | What to do, once |
| --- | --- |
| A Claude plan | Install Claude Code, then they run `claude auth login` |
| A ChatGPT plan, or a key of another provider | They type `/login` in tazuna, then choose with `/model` |
| A model on their own computer | [Add the model server](https://github.com/suwandre/tazuna/blob/main/docs/GUIDE.md#local-models) |

## Start

The person opens a Git repository they trust and runs `tazuna`. It is an interactive program, for them and not for you.

By default it edits files and runs commands by itself in a Git repository, and asks before commands it recognizes as destructive. That check is not a sandbox. `tazuna --mode ask` asks for approval at each step, `tazuna --mode plan` plans without editing.

## Run one task without the interface

```sh
tazuna --run task.txt
```

It reads the task from the file, works in the current folder and prints the result as JSON. Nobody is asked for approval, not even with `--mode ask`, so use it only in a checkout the person trusts, and say so first.

- `--model ID` and `--effort LEVEL` choose the model.
- `--verify "cargo test"` names the tests to run after edits; without it tazuna looks for them itself. `--no-verify` turns that off.

## More

- [Guide](https://github.com/suwandre/tazuna/blob/main/docs/GUIDE.md)
- [Permissions and data](https://github.com/suwandre/tazuna/blob/main/docs/GUIDE.md#permissions-and-data)
