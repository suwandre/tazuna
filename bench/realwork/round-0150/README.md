# tazuna's own loop against OMP and pi, 2026-12-24

The question: with the same cheap model, does tazuna's own loop deliver as good a change as OMP and pi, and at what cost? The round before it, with five
agents, is in the [changelog](../../../CHANGELOG.md#tazuna-0424-against-claude-code-on-the-claude-plan-and-five-own-loops-on-deepseek-v41-flash-2026-12-18-to-12-19-bench-only).

**Result: level with both in quality. Cheaper than OMP; against pi no cost gap by the rules below.** Every number here comes out of the rows in this folder:
`python3 -I table.py`.

| DeepSeek V4.1 Flash 1214, high effort, 40 runs each | tazuna 0.15.0 | OMP 19.8.14 | pi 1.11.0 |
|---|---:|---:|---:|
| Runs passing every hidden test | 36 | 36 | 35 |
| Runs that broke an existing test | 3 | 3 | 2 |
| Judge, GPT-6.3 Astra, out of 10 | 7.36 | 7.53 | 7.17 |
| Cost per run, all at one list price | $0.0152 | $0.0237 | $0.0181 |
| Minutes per run, without the provider's slow time (19 tasks) | 8.7 | 14.4 | 9.9 |
| Replies per run | 44 | 54 | 37 |

- **Against OMP:** the judge -0.16 [-0.60, +0.29], full passes equal: level. Cost 36% lower in total, 28% with each task counted the same. Minutes 40% and 29% lower, but on the faster listing alone only 18% and 17%.
- **Against pi:** the judge +0.19 [-0.21, +0.59], one full pass more: level. Cost 16% lower in total and 7% higher with each task counted the same (a few long runs of pi's make the total); minutes 13% lower and 2% higher. No difference by the rules.
- **What only one half shows:** outside Go the judge puts tazuna 0.66 [+0.28, +1.09] ahead of pi, short of the 0.75 for a claim; in Go nothing of it is left (-0.12). Against OMP it is 0.38 [-0.94, +0.21] behind in Go and 0.16 ahead outside.
- **Failures:** no agent solved the Terraform task or Hugo's `return` task (OMP once ran into the hour there); pi missed one Telegraf test.
- **What tazuna's final check missed:** it said "verified" on all three runs that broke a test. On `black` the model had rewritten the test's expected value, as in the other two arms. On k6 the broken test is in a package that only uses the changed ones, and the check
  tested the changed ones alone; since 0.16.7 it goes on to packages that use them.
- **Where the judge takes most off tazuna:** `rclone` (6.50 against 8.25 and 8.50) and k6 (5.25 against 7.25 and 6.00). Two runs a task: a hint, not a finding.

What it cannot show: other models, whose habits differ, long chats, and building something from nothing.

## The rules, written before the first run

- **Arms:** the released Linux binary of tazuna, OMP and pi, all current that day, with the same model id and `reasoning_effort: high`, checked on what they send. OMP and pi are stock, but pi gets tazuna's patience with provider errors (its own gives up after 14 seconds).
  Not matched: tazuna's final check runs the tests once more and sends failures back; the others have no such thing. That is part of the product.
- **Twenty tasks, two runs each, 120 runs:** real issues from open source projects, twelve in Go and eight in Rust, Python and TypeScript. Hidden tests are tests no agent saw.
- **Judged:** GPT-6.3 Astra at xhigh, two passes, one blind pool of the six patches per task, after a scan for runs that had looked the answer up.
- **Read as:** each task's mean of two runs, then the mean over twenty, with 95% intervals by resampling the tasks. Cost in both averages: the total, and each task counted the same.
  - **Behind** if 0.75 or more behind with the judge with an interval that leaves out zero, or at least 5 full passes of 40 fewer. **Ahead** by the same numbers the other way round.
  - **Level** if less than 0.4 apart and at most 3 full passes. In between: no claim.
  - **Cost or minutes** count as different from 20% on in both averages.
- **Failed runs:** one that ends because the provider failed is run once more at the end, in every arm alike. Any other failure or timeout (60 minutes) stays as it is.

## What changed while it ran

- **The provider became slow** from about 15:40 UTC on. Written before any run going at that point had ended: a run that hits the 60 minutes during the slow time counts as a provider failure and is run once more, in every arm alike, and minutes are read
  without the runs of that time. Quality and cost keep every run.
- **The rest went to the provider's faster listing of the same model** (`-fast` in the rows): the last 30 runs, in all three arms alike. Checked first with 70 public questions to both: 65 right on both, the same answer on 69. In two tasks the second run is mixed, because some arms had
  finished it before (`change-astro-18651`, `change-bat-4084`); leaving them out changes no verdict. Cost is compared at the normal list price for every run. From the normal listing's runs alone the gaps are -42% and -27% (OMP), -25% and +8% (pi).

## Files

- [`results-own3.jsonl`](results-own3.jsonl): one row per run, 119; OMP's one timeout left none and is counted in the script.
- `judge.own3-TASK.astra.jsonl`: the judge's scores and reasons. For the timed-out run it got the patch that run had left.
- [`table.py`](table.py): works everything above out from them.
