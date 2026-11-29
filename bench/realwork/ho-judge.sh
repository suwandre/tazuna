#!/bin/bash
# Judge ho.sh: blind GPT-6.2 Sol xhigh through SubRouter, 2 passes, one pool per task with all five harnesses' runs.
# Unfinished runs judged from their partial diff. Key piped in from the Mac at run time (JUDGE_KEY_ENV), never stored here.
set -u
cd ~/tazuna/bench/realwork || exit 1
M=deepseek-v4-1-flash-1017:high
export JUDGE_ONLY="tazuna-ownmisv-v1236ho@$M,tazuna-ownmisv-v1235ho@$M,pi-misv-v1236ho@$M,omp-misv-v1236ho@$M,opencode-misv-v1236ho@$M"
export JUDGE_OUT=judge-ho.sol.jsonl JUDGE_PARTIAL=1 BENCH_TIMEOUT=3600
export JUDGE_TASKS=hugo-section-slug,prometheus-duration-parens,terraform-import-foreach
python3 -u judge.py --model "gpt-6.2-sol@https://subrouter.ai/v1" --effort xhigh --passes 2 ${1:-}
