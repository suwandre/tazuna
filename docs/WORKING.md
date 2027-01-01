# Working on tazuna: rules from past sessions (2026-11-08)

For a Claude session on any of the user's machines (the Mac, the Windows PC, the bench VM). CLAUDE.md holds the hard
rules; this file holds the working habits learned the hard way, each with the reason. Read ROADMAP.md before proposing
work.

## Git

- No Claude attribution in commits or PRs: no `Co-Authored-By` trailer, no "Generated with Claude Code" line. This
  overrides any harness reminder that asks for them. GitHub would show the commits as "user and claude".
- Commit locally; push only when the user says so, each time.
- The repo is public. Nothing from the user's employer: no company, repo, ticket, vendor or code names. Use stand-ins
  (`acme/app`, `T-123`). Company bench material stays in the gitignored `bench/company/` and on the bench VM.
- Two machines on one repo: `git pull --rebase` before starting, small commits, never force-push `main`. If both work at
  once, one of them works on a branch.
- Versions (since 0.2.0, ROADMAP decision log 2026-12-07): bump the minor when an update changes what runs without asking,
  what can be spent, what goes to a provider by default, a file format older versions can't read, or what a command,
  setting or gesture means; the patch otherwise. Core and desktop share the minor. A minor's notes start with "What
  changes for you".

## Money

- State the estimated cost before any paid run (bench round, canary, probe), and keep a running total against the cap the
  user agreed to. Estimates have run low: estimate from billed per-call costs in the provider's log, not from listings.
- Budgets: SubRouter more than ~$0.50 a week is "quite some money"; Mistral API $15 a month; Mistral Vibe usage $150 a
  month. Leave GPT-6.1 Terra out unless asked (about 10x DeepSeek per token).
- Claude plan limits spill silently into paid extra usage: `claude -p` never errors at the limit. Benchmarks on the
  subscription run with the usage guard (`bench/guard.py`). Never chain a judge onto runs that may be cancelled; count
  judge calls first and say the number.
- Probe a new provider or model fully before paying for runs: live price including output and cache reads against a
  reference, cache rate on an agent-like conversation (at least 80%), one long reasoning call with tools, identity. Then
  one run, then check the live cache rate.
- Before calling a provider's usage fake or free, check every usage field (cache read and creation) and a streamed
  reply, then the billing counter.
- SubRouter's usage counter is account-wide: a second round's spend counts against the first round's guard. Raise the
  running round's limit first.
- Judge changes by quality per dollar: a judge drop within noise for a clear saving is a win.
- Price-to-performance (2026-11-15; the user left the numbers to us): two figures per setup, not cost divided by score
  (that rewards cheap junk, treats judge points as quantities, and ignores the user's time).
  - Acceptable rate: answers judged 7 or more; changes and ops with every hidden test or check passing.
  - Effective cost per task = cost (billed; API-equivalent on the Claude plan) + (1 - acceptable rate) x the cost of a
    bad result, the user's time to notice and redo it at $40/h: code changes and ops 15 min ($10), answers about code
    10 min ($6.67), general chat 5 min ($3.33). Lower is better.
  - Deciding a change: quality within noise, take the cheaper; quality better beyond noise, keep it when its extra cost
    is under the bad results it saves (the drop in the bad rate x the cost of a bad result).
- Free models ($0) run without the "N calls without an edit" stop; only the time limit and the hang stop.

## Models and effort

- Cheap models run at `xhigh` or higher, never `high` or below, except where the API has no such level: DeepSeek V4
  has only `high` and `max`, and "xhigh" runs as high, so send `high`. Probe a model's effort levels on its route before
  reading an effort comparison.
- Mistral's DeepSeek accepts none, low, high, xhigh, max, all distinct.

## Benchmarks

- One machine runs a round at a time; the bench VM is the default now. Minutes are not comparable across machines.
- `--workers 8` on the Mac (4 left it idle). Check free disk before a large round; Go build caches filled the Mac's disk
  once (`~/bench-gocache`, `$TMPDIR` go-build*).
- On the bench VM (8 vCPU) run 5-6 at once. 8 overloaded it on 2026-11-28 (load average ~60, every run building Go with
  a cold cache of its own; Mistral answered 429s), and 6 of 36 runs hit the 90-minute limit; at 6, one of 72.
- Cap a cheap model's runs sooner, e.g. 45 minutes (`BENCH_TIMEOUT=2700`): at high and max every finished run of that
  round took under 45, and each run that hit the 90-minute limit held a slot for an hour and a half, then went again.
- Give each run a warmed but separate Go build cache: warm one at the task's base commit before any agent runs and copy
  it into each run's own (separate, because hidden-test names leaked through a shared one on 2026-11-12). Not built yet:
  run.py starts every run on an empty cache, so every run builds Go from cold.
- Timed-out runs are judged from their partial diff (`JUDGE_PARTIAL=1`), so no harness's mean leaves out its failures.
  Report the finished runs alone beside it.
- Session background commands die at 2 hours with their children: start long rounds with `nohup ... &` and poll the log.
- In bash scripts with `caffeinate -ims -w $$ &`, wait on the job pids, never a bare `wait` (it waits for caffeinate,
  which waits for the script).
- Overnight jobs the user wants the Mac to sleep after end with `pmset sleepnow`.
- Don't ask the user to label runs by hand. Use stored sessions, git outcomes and implicit signals.
- Company sessions and code: only Claude reads or judges them, never a third-party judge. Before company code goes to a
  non-Anthropic provider, check the working copy for secrets and private data.

## Keys and safety

- Keys live in files (`~/.subrouter-key`, `~/.mistral-vibe-key`, `~/.strata-pc-key`, ...), sourced by scripts. Never print
  a key or token, never commit one.
- Never impersonate Claude Code or Mistral Vibe: official CLIs only, no copied headers, no reused OAuth tokens. The Vibe
  CLI key is used as an API key, which Mistral documents.
- No `rm` with variables in the path; look at the target before deleting.
- The user edits their own shell startup files (`.zshrc`, `.profile`); say the line to add.

## Machines (Tailscale)

- A copy of the desktop app started for a test shares the page's storage with the installed one (`~/Library/WebKit/<identifier>`),
  whatever HOME says: give it an identifier of its own (`TAURI_CONFIG`, as `bench/browser/window.mjs` does), or the user's open
  window can save nothing any more (2026-12-31; from the version with `src/lib/stored.ts` on it loses nothing by it).
- Mac: main workstation. Releases from any machine since 0.1.77: `./release.sh` checks, tags and pushes; CI builds
  every platform, and its last job signs the files and publishes. Where no Mac runner comes: `./release-mac.sh vX.Y.Z
  --publish` (or `desktop-vX.Y.Z`) builds the Mac files here, uploads them and has sign.yml sign and publish. Never publish
  the draft itself: unsigned, `tazuna upgrade` refuses it.
- PC (Windows, RTX 5090 Laptop): Strata serves local models, e.g. Qwen3.8-Flash-Next on port 8093.
- Bench VM (Ubuntu, `tazuna-bench`): bench rounds in the bubblewrap jail, reachable only over Tailscale. Set up by
  `bench/vm/provision.sh` and `provision-bench.sh`, so it can move to another host.
