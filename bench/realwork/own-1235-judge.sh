#!/bin/bash
# Judge one level of own-1235.sh: blind GPT-6.2 Sol xhigh through SubRouter (judge.py's API path), 2 passes, one pool per
# task with the four harnesses' runs together; runs leakscan flagged are left out (judge.py). Unfinished runs (the time
# limit, after one re-run) are judged too from the work they left (JUDGE_PARTIAL=1; the user, 2026-11-28): every harness
# has its 3 attempts per task in the pool. The key comes in the variable JUDGE_KEY_ENV names, piped in from the Mac at run
# time, never stored here. `own-1235-judge.sh off [--dry-run]`. (Off was first judged without the unfinished runs:
# judge-own1235-off.sol.jsonl.without-partials, kept for reference.)
set -u
cd ~/tazuna/bench/realwork || exit 1
M=deepseek-v4-1-flash-1017:$1
JUDGE_ONLY=$(printf "%s-v1235@$M," tazuna-ownmisv opencode-misv omp-misv pi-misv)
export JUDGE_ONLY=${JUDGE_ONLY%,} JUDGE_OUT=judge-own1235-$1.sol.jsonl JUDGE_PARTIAL=1
export JUDGE_TASKS=caddy-quoted-braces,hugo-template-return,k6-run-once
python3 -u judge.py --model "gpt-6.2-sol@https://subrouter.ai/v1" --effort xhigh --passes 2 ${2:-}
