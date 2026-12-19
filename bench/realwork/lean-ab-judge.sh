#!/bin/bash
# Judge lean-ab.sh: GPT-6.3 Astra xhigh through Mortera, 2 passes, one blind pool per task with both arms' runs.
set -u
cd "$(dirname "$0")" || exit 1
until grep -q LEAN-END lean-ab.log; do sleep 30; done
export MORTERA_API_KEY=$(python3 -I -c "import json;print(json.load(open('$HOME/.config/tazuna/keys.json'))['MORTERA_API_KEY'])")
M=claude-sonnet-5-5:high
export JUDGE_KEY_ENV=MORTERA_API_KEY JUDGE_ONLY="tazuna-noboss-v0427@$M,tazuna-rtall-v0427@$M" JUDGE_PARTIAL=1
BENCH_SET=tasks JUDGE_TASKS=terraform-import-foreach JUDGE_OUT=judge.lean-ab.astra.jsonl python3 -u judge.py --model "gpt-6.3-astra@https://mortera.cloud/v1" --effort xhigh --passes 2 >> lean-ab-judge.log 2>&1
BENCH_SET=tasks-oct JUDGE_TASKS=telegraf-snmp-reconnect JUDGE_OUT=judge.lean-ab.oct.astra.jsonl python3 -u judge.py --model "gpt-6.3-astra@https://mortera.cloud/v1" --effort xhigh --passes 2 >> lean-ab-judge.log 2>&1
echo JUDGE-END >> lean-ab-judge.log
