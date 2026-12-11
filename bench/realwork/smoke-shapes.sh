#!/bin/bash
# 2026-12-11: one run per new tasks-shapes task with tazuna 0.4.5's own loop (DeepSeek V4.1 Flash 1017 high on Qwen
# Cloud's Token Plan), in the jail, to see each task work end to end in run.py; then pi, OMP and OpenCode once each on
# the new -qwc wiring. No Claude use.
set -u
cd "$(dirname "$0")" || exit 1
export PATH=$HOME/.local/bin:/usr/local/go/bin:$PATH
export QWENCLOUD_TOKEN_PLAN_API_KEY=$(python3 -I -c "import json,os;print(json.load(open(os.path.expanduser('~/.config/tazuna/keys.json')))['QWENCLOUD_TOKEN_PLAN_API_KEY'])")
export HARNESS_BIN=$HOME/bench-homes/tz-src-v045/target/release/tazuna BENCH_JAIL=1 BENCH_TIMEOUT=2700 BENCH_SET=tasks-shapes
DS=deepseek-v4.1-flash-1017:high
caffeinate -ims python3 -u run.py --harness "tazuna-ownqwc-v045@$DS" --runs 1 --workers 4 > smoke-shapes.out 2>&1 < /dev/null
caffeinate -ims python3 -u run.py --harness "pi-qwc@$DS,omp-qwc@$DS,opencode-qwc@$DS" --tasks analysis-finance-consolidation --runs 1 --workers 3 >> smoke-shapes.out 2>&1 < /dev/null
echo SMOKE-DONE >> smoke-shapes.out
