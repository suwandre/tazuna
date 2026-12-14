#!/bin/bash
# 2026-12-11: the lean tools' paths from the project root (0.4.6, branch fix/lean-paths-from-root) against 0.4.5 on real
# repositories: the six Go PRs of tasks/ (hidden tests from the merged fix). Each against a fresh 0.4.5 arm (...v045r, the
# same binary as 0.4.5), interleaved. Part 1, the Claude path with the lean profile forced (tazuna-leanopus: --trust
# --profile lean --no-boss; these repos carry AGENTS.md, so tazuna would pick the repo profile), Haiku 5.5 low, 2 runs a
# task, under the usage guard (new runs stop at 95% of the plan window, everything at 99%). Part 2, the own loop at
# DeepSeek V4.1 Flash 1017 high on Qwen Cloud's Token Plan (no Claude use), 3 runs a task.
set -u
cd "$(dirname "$0")" || exit 1
export PATH=$HOME/.local/bin:/usr/local/go/bin:$PATH
source ~/.bench-token
export QWENCLOUD_TOKEN_PLAN_API_KEY=$(python3 -I -c "import json,os;print(json.load(open(os.path.expanduser('~/.config/tazuna/keys.json')))['QWENCLOUD_TOKEN_PLAN_API_KEY'])")
FIX=$HOME/bench-homes/tz-src-pathfix/target/release/tazuna
export HARNESS_BIN=$HOME/bench-homes/tz-src-v045/target/release/tazuna HARNESS_BINS="tazuna-leanopus-v045p=$FIX,tazuna-ownqwc-v045p=$FIX"
export BENCH_JAIL=1 BENCH_TIMEOUT=2700
log() { echo "$(date '+%m-%d %H:%M') $*" >> pilot-shapes.log; }
rm -f ../PAUSE ../ABORT
GUARD_PAUSE_AT=95 GUARD_KILL_AT=99 GUARD_POLL=60 nohup python3 -u ../guard.py >> ../guard.log 2>&1 &
GUARD=$!
sleep 30
CL=claude-haiku-5-5:low DS=deepseek-v4.1-flash-1017:high
log "start pathfix real repos, Claude path lean forced"
caffeinate -ims python3 -u run.py --harness "tazuna-leanopus-v045p@$CL,tazuna-leanopus-v045r@$CL" --runs 2 --workers 6 >> pathfix-real.out 2>&1 < /dev/null
log "start pathfix real repos, own loop"
caffeinate -ims python3 -u run.py --harness "tazuna-ownqwc-v045p@$DS,tazuna-ownqwc-v045r@$DS" --runs 3 --workers 6 >> pathfix-real.out 2>&1 < /dev/null
kill $GUARD
log PATHFIX-REAL-DONE
