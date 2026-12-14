#!/bin/bash
# 2026-12-12: the own-loop round against the other harnesses, all on DeepSeek V4.1 Flash 1017 through Qwen Cloud's Token
# Plan (no Claude use): tazuna 0.4.6 (branch fix/lean-paths-from-root), pi, OMP, OpenCode and Freehand on their own
# OpenAI-compatible support through the relay, interleaved, in the jail. The 8 tasks-shapes tasks and the six Go PRs of
# tasks/, 3 runs each, hidden checks. Level: high (all five) or off ("none" on the wire; Freehand refuses none for this
# model, so it sits out). Qwen's DeepSeek has no real low: low and medium think as much as high (effortprobe, 2026-12-12).
#   nohup bench/realwork/ownloop-round.sh high|off &
set -u
cd "$(dirname "$0")" || exit 1
LEVEL=${1:?high or off}
export PATH=$HOME/.local/bin:/usr/local/go/bin:$PATH
export QWENCLOUD_TOKEN_PLAN_API_KEY=$(python3 -I -c "import json,os;print(json.load(open(os.path.expanduser('~/.config/tazuna/keys.json')))['QWENCLOUD_TOKEN_PLAN_API_KEY'])")
export HARNESS_BIN=$HOME/bench-homes/tz-src-pathfix/target/release/tazuna BENCH_JAIL=1 BENCH_TIMEOUT=2700
DS=deepseek-v4.1-flash-1017:$LEVEL
ARMS="tazuna-ownqwc-v046@$DS,pi-qwc@$DS,omp-qwc@$DS,opencode-qwc@$DS"
[ "$LEVEL" = high ] && ARMS="$ARMS,freehand-qwc@$DS"
log() { echo "$(date '+%m-%d %H:%M') $*" >> ownloop-round.log; }
log "start $LEVEL tasks-shapes [$ARMS]"
BENCH_SET=tasks-shapes caffeinate -ims python3 -u run.py --harness "$ARMS" --runs 3 --workers 6 >> ownloop-round.$LEVEL.out 2>&1 < /dev/null
log "start $LEVEL tasks (Go PRs)"
caffeinate -ims python3 -u run.py --harness "$ARMS" --tasks caddy-quoted-braces,hugo-section-slug,hugo-template-return,k6-run-once,prometheus-duration-parens,terraform-import-foreach --runs 3 --workers 6 >> ownloop-round.$LEVEL.out 2>&1 < /dev/null
log "ROUND-DONE $LEVEL"
