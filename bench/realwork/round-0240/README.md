# Round 0240: Claude Code and tazuna at the same cache lifetime

Rules, written on 2026-12-29 before the first run.

**Question.** What does an everyday tazuna session cost next to Claude Code, on the same Claude model? Round 0424 (27% less on the
eight tasks, 4 to 12% on Go repositories with agent files) was all `tazuna --run`, which writes the prompt cache for five minutes
(1.25 x the input price). Claude Code writes it for an hour (2 x), and so do tazuna's live sessions. Priced again from the recorded
tokens the saving shrinks to 11 to 14% and disappears with agent files (`round-0424/ranges.py`, "at one hour"). This round measures it.

**Arms.** Claude Opus 5.6 at low effort in both, on one plan, interleaved.
- `tazuna-noboss1h-v0240`: tazuna 0.24.0 as released, `--run --trust --no-boss --cache-ttl 1h`. A live session on Opus 5.6 has the same
  two settings by default. It stands in for one: a live session also has pauses, follow-ups and a user, which this round does not measure.
- `cc-v0240`: stock Claude Code 2.1.357, `claude -p`, its default cache lifetime.

Web search is off on both sides.

**Tasks.** The eight build and analysis tasks (no CLAUDE.md or AGENTS.md) and the six Go pull requests (five in repositories with one,
Terraform without), three runs a side: 84 runs. None of them is unseen: all were used while tazuna was built.

**Reading.**
- The main figure is the cost at list prices, as the `claude` CLI reports it, tazuna against Claude Code: the eight tasks, and the five Go tasks with
  agent files. Never one number over both. Terraform is given alone.
- 95% intervals resample the tasks. A saving is claimed only if the whole interval is below zero. Otherwise the pages say that none is shown.
- The new figures replace 27% and 12% as the main ones even if they are smaller. The old ones stay, named as one-off runs (`--run`).
- Hidden tests: passes a side. A difference of more than two runs of 84 is looked at run by run before anything is said about cost.
- Judged scores are not part of this round. The patches are kept, so they can be judged later.
- A run that never reached the model (setup, network) is run again. A run that failed or ran out of time counts, with its cost.
- First check: tazuna's cost has to fit the one-hour price (2 x input for cache writes). If it does not, the round stops.
- A free reading beside it: what the question tool (`AskUserQuestion`) adds to a `--run`, from the recorded requests.

**Machine.** A boxd Linux VM (8 vCPU, 32 GB), each run in the bubblewrap jail. Six runs at once: three build or analysis tasks, two Go, one Hugo.

**Stops.** No new runs at 95% of the 5-hour window or 99% of the week, everything at 99% and 100%, at once on any extra usage
(`bench/guard.py`). No new runs once the rows add up to $40 at list prices. Both arms run every task once before any runs again.
