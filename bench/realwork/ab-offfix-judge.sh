#!/bin/bash
# Judge ab-offfix.sh: blind GPT-6.2 Sol xhigh through SubRouter (judge.py's API path), 2 passes, one pool per task with
# both arms and the 2026-11-28 round's pi off runs as anchors (pi-misv-v1235@...:off, judged again in this pool).
# Unfinished runs judged from their partial diff (JUDGE_PARTIAL=1); BENCH_TIMEOUT=3600 so the judge reads "60 min" (pi's
# one unfinished hugo run stopped at 90). The key comes in the variable JUDGE_KEY_ENV names, piped in from the Mac at run
# time, never stored here. `ab-offfix-judge.sh [--dry-run]`.
set -u
cd ~/tazuna/bench/realwork || exit 1
M=deepseek-v4-1-flash-1017:off
export JUDGE_ONLY="tazuna-ownmisv-v1235ab@$M,tazuna-ownmisv-v1236ab@$M,pi-misv-v1235@$M"
export JUDGE_OUT=judge-ab-offfix.sol.jsonl JUDGE_PARTIAL=1 BENCH_TIMEOUT=3600
export JUDGE_TASKS=caddy-quoted-braces,hugo-template-return,k6-run-once
python3 -u judge.py --model "gpt-6.2-sol@https://subrouter.ai/v1" --effort xhigh --passes 2 ${1:-}
