#!/bin/bash
# 2026-12-19: the own loop against pi, OMP, OpenCode and Freehand on DeepSeek V4.1 Flash 1214 through Qwen Cloud's Token
# Plan (no Claude use), on a boxd Linux VM (8 vCPU, 32 GB) in the bubblewrap jail: tazuna 0.4.24, pi 1.10.0, OMP 19.6.1,
# OpenCode 2.5.1, Freehand 0.1.5. As ownloop-round.sh (2026-12-12): the 8 tasks-shapes tasks and the six Go PRs, 3 runs
# each, interleaved, 6 at once. The user: high first, then low (the plan's quota runs out in three days).
#   nohup bench/realwork/ownloop-1214.sh high &
set -u
cd "$(dirname "$0")" || exit 1
LEVEL=${1:?level}
export PATH=$HOME/.local/bin:/usr/local/go/bin:$PATH
export QWENCLOUD_TOKEN_PLAN_API_KEY=$(python3 -I -c "import json,os;print(json.load(open(os.path.expanduser('~/.config/tazuna/keys.json')))['QWENCLOUD_TOKEN_PLAN_API_KEY'])")
export HARNESS_BIN=$HOME/.local/bin/tazuna BENCH_JAIL=1 BENCH_TIMEOUT=2700
DS=deepseek-v4.1-flash-1214:$LEVEL
ARMS="tazuna-ownqwc-v0424@$DS,pi-qwc@$DS,omp-qwc@$DS,opencode-qwc@$DS,freehand-qwc@$DS"
log() { echo "$(date '+%m-%d %H:%M') $*" >> ownloop-1214.log; }
log "start $LEVEL tasks-shapes [$ARMS]"
BENCH_SET=tasks-shapes python3 -u run.py --harness "$ARMS" --runs 3 --workers 6 >> ownloop-1214.$LEVEL.out 2>&1 < /dev/null
log "start $LEVEL tasks (Go PRs)"
python3 -u run.py --harness "$ARMS" --tasks caddy-quoted-braces,hugo-section-slug,hugo-template-return,k6-run-once,prometheus-duration-parens,terraform-import-foreach --runs 3 --workers 6 >> ownloop-1214.$LEVEL.out 2>&1 < /dev/null
log "ROUND-DONE $LEVEL"
