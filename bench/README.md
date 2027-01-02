# Benchmarks

## Terminal performance

[Comparison and charts](../docs/PC-BENCHMARKS.md). [Methodology and how to repeat the measurements](PC.md).

From the repo root, with Python 3.10+ and no extra packages:

```sh
python3 docs/pc_report.py          # regenerate the report and both SVG themes
python3 docs/pc_report.py --check  # read-only; exits nonzero if an output is stale or missing
python3 -m unittest discover -s docs -p 'test_pc_report.py'
```

The generator reads the pinned `bench/realwork/pc-*-049-mac.jsonl` data. It does not launch agents or call models.
Keep different machines and protocols separate. For a new baseline, update the release, data suffix, machine,
date and protocol/sample expectations in `docs/pc_report.py`, not the generated numbers.

## Running benchmarks

- `earlier/`: picking up an earlier conversation (src/recap.rs): the summary alone, the summary with the `earlier` tool,
  a pointer with the tool, or no pick, on one synthetic session with facts planted where the summary keeps or drops
  them. `run.py --offline` checks the wiring and the cases with no model call. [README](earlier/README.md).
- `drawings/`: whether the desktop app's sentence on pictures, sounds and diagrams makes a model draw where it helps, and only there
  (2026-12-24): eight questions with and without it. `run.py --offline` checks the arms with no model call, `--report` prints
  the round. A question that asks for a chart may open a browser window in the arm without the sentence.
- `browser/`: the desktop app's browser. `node bench/browser/window.mjs` builds the app with its test channel (feature `probe`) and checks
  reading, pressing, typing, questions, taking over and the keyboard in the real window, for nothing; `… weight` says what a page holds in
  memory (Mac). `jobs.mjs` runs the jobs of `tasks.mjs` with a real model (Opus 5.6 low: about $0.06 each) and judges them by what the site got.
  `sites.mjs PATH/TO/tazuna tour look5 …` counts, with a real model and a stand-in for the page, how many of the sites it was told to look at are opened in the tab, and how many only in a browser of its own.
- `far_check.mjs PATH/TO/tazuna`: pages and a terminal of another of the user's computers, end to end with two home folders on this machine: what opens, what is refused, a key's way there and back, 3 MB and 20 MB. For nothing, half a minute;
  `browser/window.mjs far` is the same in the desktop app's real window.
  `browser/window.mjs afar`: a conversation begun as the phone begins one goes on in the window with its agent's tools and the browser.
- `hearing/`: how well a model that hears tells one that does not what is in a recording (src/hear.rs): 16 made recordings with 32 known details, by provider and model,
  judged blind; and questions that expect something wrong. About $0.15 for four listeners twice. [README](hearing/README.md).
- `core_start.mjs PATH/TO/tazuna`: how long a conversation's core takes to be there and to go, as the desktop app starts and ends one. Runs in windows.yml on Windows and Linux.
- `trust_check.mjs PATH/TO/tazuna`: what runs by itself in a folder tazuna is new in, with a stand-in model. Every trap is sprung once without tazuna first. Beside
  another check that holds port 8000, `MODEL_PORT=0` takes any free one (`phone_check.mjs` too).
- `tier0.sh`: every change. Binary size, replay render time, tokens per turn, startup, UI CPU and memory.
- `python3 bench/idle_footprint.py /path/to/tazuna [runs]`: offline macOS terminal comparison. Three launches per installed
  CLI by default; fake keys, no external IP connections or prompts. The 120×40 PTY records time to first visible text;
  `ps` samples the CLI and its descendants every 50 ms in the first two seconds, then every 250 ms. Reports sampled
  peak RSS, and median RSS and CPU over seconds 5–10. Check `complete` and `screen_hint` before comparing: a setup
  dialog is not the composer. Fresh config each launch, warm executable caches; not a cold boot or a live task.
- `agent_footprint.py <binary> [flags]`: peak RAM and CPU of a whole headless agent run (tazuna plus the claude CLI or the
  own loop's engine), on one small fix; compares the claude path with the own loop. To repeat the Mac comparison with
  installed versions: `python3 bench/realwork/fp_current.py > fresh-round.jsonl` (15 Qwen-plan tasks, 6 Claude-plan tasks,
  no judge). Verify the versions on PATH first. Requires the configured bench credentials and a fresh `guard.py` meter
  event; stops on pause, overage, stale readings, timeouts or a failed fix rather than retrying.
- `realwork/`: real-work tasks with hidden tests from the merged PR. `tasks/` (6 Go fixes), `tasks-hard/` (4), `tasks-oct/`
  (7 merged 1-10 October 2026, after DeepSeek V4.1's release). Each task: `prompt.txt`, `git.json` (repo and base commit,
  cloned at run time), `hidden/` tests, `solution.patch` (the reference fix).
  - `run.py --harness H@MODEL:EFFORT --tasks a,b --runs N --workers 8` runs the agents. `BENCH_SET=tasks-oct` picks the set.
    Results go to `results[-SET].jsonl` and diffs to `runs[-SET]/`.
  - `judge.py`: blind Fable 5.2 high judge over the saved diffs (Opus 5.5 xhigh until 2026-11-11; scores compare within a round). One pass by default; `--passes 2` for results a default
    rests on. `--dry-run` first: it prints the number of judge calls. `JUDGE_ONLY=harness[-rN]`, `JUDGE_NOREF=1`,
    `JUDGE_PARTIAL=1` (a run cut off at its time limit is judged from its `.diff.partial`, so no mean leaves out failures).
  - `calibrate.py`: does a cheap judge rank like Opus (Experiential Labs balance, no Claude usage).
  - `build_shapes.py` (`--validate`): builds `tasks-shapes/` from `shapes/*.py`, tasks by the kind of work (builds from a
    spec, analyses over data files) with generated repos under ~/bench-repos and hidden checks; `BENCH_SET=tasks-shapes`.
    `tasks-shapes/` is generated, not committed: run it once on a machine before a round (same base commits everywhere).
  - Every Go run starts from a warm build cache: `run.py` compiles the graded packages once per task base commit into
    `~/bench-homes/gocache-warm` (hidden from the agents) and gives each run an APFS clone of it; `BENCH_COLD_GOCACHE=1`
    turns it off. `measure_warm.py TASK` times what it saves (the first compile 35-53% shorter on hugo and terraform).
  - `why_failed.py TASK LABEL RUN`: rebuilds a run's tree from its saved diff, grades it as `run.py` does and prints the
    failing tests and build errors. No model calls.
  - Round scripts (`*-round.sh`, `claude-grid.sh`, `a-confirm.sh`, ...) record how each published round ran. Nets for
    unattended rounds: `week_stop.py CAP SCRIPT` (stops everything when the weekly meter reaches CAP),
    `battery-guard.sh` (no new runs below 20% on battery), `sleep-when-done.sh` (keeps the Mac awake, sleeps it after).
- `model_check.py`: the daily model check (ROADMAP Next 5). `roles.json` holds who does what, why, and how each kind of
  role weighs benchmark categories. Sources: Artificial Analysis (key in `ARTIFICIAL_ANALYSIS_API_KEY`) and Epoch AI (no
  key, CC BY 4.0), ~1,000 models and ~80 benchmarks; each benchmark is scaled from random (0) to ceiling (1) and put in a
  category (agentic coding, coding, tool use, instruction following, long context, reasoning, math, knowledge; saturated
  or unrelated ones are ignored on purpose). A candidate is compared with the pick only on shared benchmarks, at the
  pick's effort (cheap models at max), at most 10% dearer per task (our own runs in `realwork/results*.jsonl` first,
  then Epoch's cost-per-task columns, then the token price: MiMo V2.6 Pro was 1.3x DeepSeek on Epoch's numbers and 33x
  on our loop); a flag needs 3 shared benchmarks and a lead over 0.03. A flag
  starts a gauge run on our benchmark; only that may change a pick. `--why NAME` shows a model's scores.
  `model_check_daily.sh install` runs it daily at 9:00 (launchd, from a copy in `~/.local/share/tazuna/model-check`,
  since macOS keeps background jobs out of ~/Desktop; rerun install after changes) with a notification on new flags.
  `test_model_check.py` checks the scoring offline.
- `guard.py`: start it before any run. It polls the subscription meter, pauses new runs at `GUARD_PAUSE_AT`, kills agents
  at `GUARD_KILL_AT` and on any rise in extra-usage credits. The judge refuses to run without a fresh guard reading. It
  kills only bench runs (the descendants of `run.py --harness`, and orphans of them), never an interactive claude session.

Tokens stay outside the repo: `~/.bench-token` (`CLAUDE_CODE_OAUTH_TOKEN`), `~/.ci-key` (CheaperInference),
`~/.el-key` (Experiential Labs). Company tickets (`company/`) and cloned plugins (`addons/`) are never committed.

## Harness Leaderboard (`harbor/`)

Hugging Face's [Harness Leaderboard](https://huggingface.co/spaces/harness-hub/harness-leaderboard) runs coding agents on Terminal-Bench 2.1 and
DeepSWE v1.1 through Harbor and publishes every trial, so our own run on the same tasks can be laid beside them.
`harbor/tazuna_agent.py` is tazuna as a Harbor agent, `harbor/meter.py` holds the key on the host, pins provider and effort, counts what the calls cost and stops at a budget
(`--replay` runs a script through tazuna with no model, free), `harbor/pi_agent.py` is pi as the board sets it up, a control whose score there is known; `harbor/grid.py` runs every task
once with both; `harbor/rank.py` places our trials among the board's. It needs docker and an x86-64
machine: a VM, not the Mac. DeepSWE runs offline: add `--allow-agent-host 172.17.0.1`.
