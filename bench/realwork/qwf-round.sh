#!/bin/bash
# 2026-12-20: the own-loop round on a second model, Qwen3.8 Flash (Qwen Cloud Token Plan, medium: pi's catalog has no high for it, low/medium/xhigh): tazuna 0.4.27, OMP and
# pi (the closest rivals on DeepSeek V4.1 Flash, 0.4.24 round), interleaved, in the jail. The 8 tasks-shapes tasks, then
# the six Go PRs, 2 runs each (84 runs). Probe: ~32-36 plan credits a tazuna run (5,737 left at the start); the
# user reads the balance between the halves. Labels -v1221 keep the round apart from the smoke runs. ../STOP-QWF stops it before the Go half.
# Ran as written, on the VM (caffeinate dropped). The credits left after it went to OpenCode and Freehand on the shape
# tasks, the same command with opencode-qwc-v1221 and freehand-qwc-v1221; their Go runs and the low level did not fit.
set -u
cd "$(dirname "$0")" || exit 1
export PATH=$HOME/.local/bin:/usr/local/go/bin:$PATH
export QWENCLOUD_TOKEN_PLAN_API_KEY=$(python3 -I -c "import json,os;print(json.load(open(os.path.expanduser('~/.config/tazuna/keys.json')))['QWENCLOUD_TOKEN_PLAN_API_KEY'])")
export HARNESS_BIN=$HOME/bench-homes/tz-0427-bin/tazuna BENCH_JAIL=1 BENCH_TIMEOUT=2700
M=qwen3.8-flash:medium
ARMS="tazuna-ownqwc-v0427@$M,omp-qwc-v1221@$M,pi-qwc-v1221@$M"
log() { echo "$(date '+%m-%d %H:%M') $*" >> qwf-round.log; }
log "start shapes [$ARMS]"
BENCH_SET=tasks-shapes caffeinate -ims python3 -u run.py --harness "$ARMS" --runs 2 --workers 6 >> qwf-round.out 2>&1 < /dev/null
log "SHAPES-DONE"
[ -e ../STOP-QWF ] && { log "stopped before Go"; exit 0; }
caffeinate -ims python3 -u run.py --harness "$ARMS" --tasks caddy-quoted-braces,hugo-section-slug,hugo-template-return,k6-run-once,prometheus-duration-parens,terraform-import-foreach --runs 2 --workers 6 >> qwf-round.out 2>&1 < /dev/null
log "ROUND-DONE"
