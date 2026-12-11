#!/bin/bash
# 2026-12-11: the lean tools' paths from the project root (branch fix/lean-paths-from-root) against tazuna 0.4.5, side by
# side on the 8 tasks-shapes tasks. Part 1, the Claude path's lean profile at Haiku 5.5 low: the fix 5 runs a task, 0.4.5
# two more beside its 3 from the three-way round (40 runs each), with the usage guard. Part 2, the own loop at DeepSeek
# V4.1 Flash 1017 high on Qwen Cloud's Token Plan (no Claude use): the fix 2 runs a task, 0.4.5 one more beside its smoke
# run. No judge: hidden checks.
set -u
cd "$(dirname "$0")" || exit 1
export PATH=$HOME/.local/bin:/usr/local/go/bin:$PATH
source ~/.bench-token
export QWENCLOUD_TOKEN_PLAN_API_KEY=$(python3 -I -c "import json,os;print(json.load(open(os.path.expanduser('~/.config/tazuna/keys.json')))['QWENCLOUD_TOKEN_PLAN_API_KEY'])")
FIX=$HOME/bench-homes/tz-src-pathfix/target/release/tazuna
export HARNESS_BIN=$HOME/bench-homes/tz-src-v045/target/release/tazuna HARNESS_BINS="tazuna-noboss-v045p=$FIX,tazuna-ownqwc-v045p=$FIX"
export BENCH_JAIL=1 BENCH_TIMEOUT=2700 BENCH_SET=tasks-shapes
log() { echo "$(date '+%m-%d %H:%M') $*" >> pilot-shapes.log; }
rm -f ../PAUSE ../ABORT
nohup python3 -u ../guard.py >> ../guard.log 2>&1 &
GUARD=$!
sleep 30
CL=claude-haiku-5-5:low DS=deepseek-v4.1-flash-1017:high
log "start pathfix A/B, Claude path lean"
caffeinate -ims python3 -u run.py --harness "tazuna-noboss-v045p@$CL,tazuna-noboss-v045@$CL" --runs 5 --workers 6 >> pathfix-ab.out 2>&1 < /dev/null
kill $GUARD
log "start pathfix A/B, own loop"
caffeinate -ims python3 -u run.py --harness "tazuna-ownqwc-v045p@$DS,tazuna-ownqwc-v045@$DS" --runs 2 --workers 4 >> pathfix-ab.out 2>&1 < /dev/null
log PATHFIX-DONE
