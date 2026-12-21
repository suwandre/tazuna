#!/bin/bash
# Judge the Qwen3.8 Flash round (tz-qwf, 2026-12-21): GPT-6.3 Astra xhigh through Mortera, 2 passes, one blind pool per
# task; unfinished (timed-out) runs judged from the work they left (JUDGE_PARTIAL=1), as in the DeepSeek round.
set -u
cd "$(dirname "$0")" || exit 1
export MORTERA_API_KEY=$(python3 -I -c "import json;print(json.load(open('$HOME/.config/tazuna/keys.json'))['MORTERA_API_KEY'])")
M=qwen3.8-flash:medium
export JUDGE_KEY_ENV=MORTERA_API_KEY JUDGE_PARTIAL=1
BENCH_SET=tasks-shapes JUDGE_OUT=judge.qwf-shapes.astra.jsonl JUDGE_ONLY="tazuna-ownqwc-v0427@$M,omp-qwc-v1221@$M,pi-qwc-v1221@$M,opencode-qwc-v1221@$M,freehand-qwc-v1221@$M" python3 -u judge.py --model "gpt-6.3-astra@https://mortera.cloud/v1" --effort xhigh --passes 2 >> qwf-judge.log 2>&1
BENCH_SET=tasks JUDGE_OUT=judge.qwf-go.astra.jsonl JUDGE_ONLY="tazuna-ownqwc-v0427@$M,omp-qwc-v1221@$M,pi-qwc-v1221@$M" python3 -u judge.py --model "gpt-6.3-astra@https://mortera.cloud/v1" --effort xhigh --passes 2 >> qwf-judge.log 2>&1
echo JUDGE-END >> qwf-judge.log
