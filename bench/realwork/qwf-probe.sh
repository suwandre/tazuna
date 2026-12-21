#!/bin/bash
# 2026-12-20: probe for an own-loop round on Qwen3.8 Flash (Qwen Cloud Token Plan): tazuna 0.4.27's own loop, one
# shape task (build-go-booking) and one Go PR (caddy-quoted-braces), one run each, high; to see the model drive the tools
# and what a run costs in plan credits (the user reads the balance before and after: 5805.98 of 66303 left at the start).
set -u
cd "$(dirname "$0")" || exit 1
export PATH=$HOME/.local/bin:/usr/local/go/bin:$PATH
export QWENCLOUD_TOKEN_PLAN_API_KEY=$(python3 -I -c "import json,os;print(json.load(open(os.path.expanduser('~/.config/tazuna/keys.json')))['QWENCLOUD_TOKEN_PLAN_API_KEY'])")
export HARNESS_BIN=$HOME/bench-homes/tz-0427-bin/tazuna BENCH_JAIL=1 BENCH_TIMEOUT=2700
M=qwen3.8-flash:high
echo "$(date '+%m-%d %H:%M') start" >> qwf-probe.log
BENCH_SET=tasks-shapes caffeinate -ims python3 -u run.py --harness "tazuna-ownqwc-v0427@$M" --tasks build-go-booking --runs 1 --workers 1 >> qwf-probe.out 2>&1 < /dev/null
echo "$(date '+%m-%d %H:%M') shape done" >> qwf-probe.log
caffeinate -ims python3 -u run.py --harness "tazuna-ownqwc-v0427@$M" --tasks caddy-quoted-braces --runs 1 --workers 1 >> qwf-probe.out 2>&1 < /dev/null
echo "$(date '+%m-%d %H:%M') PROBE-END" >> qwf-probe.log
