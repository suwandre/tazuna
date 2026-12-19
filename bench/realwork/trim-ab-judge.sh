#!/bin/bash
# Judge trim-ab.sh: GPT-6.3 Astra xhigh through Mortera, 2 passes, one blind pool per task with both arms' runs.
set -u
cd "$(dirname "$0")" || exit 1
until grep -q AB-END trim-ab.log; do sleep 30; done
export MORTERA_API_KEY=$(python3 -I -c "import json;print(json.load(open('$HOME/.config/tazuna/keys.json'))['MORTERA_API_KEY'])")
M=claude-opus-5-5:low
export JUDGE_KEY_ENV=MORTERA_API_KEY JUDGE_OUT=judge.trim-ab.astra.jsonl JUDGE_ONLY="tazuna-noboss-v0426t@$M,tazuna-rttrim-v0426t@$M" JUDGE_PARTIAL=1
python3 -u judge.py --model "gpt-6.3-astra@https://mortera.cloud/v1" --effort xhigh --passes 2 >> trim-ab-judge.log 2>&1
echo JUDGE-END >> trim-ab-judge.log
