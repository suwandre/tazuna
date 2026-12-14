#!/bin/bash
# 2026-12-13: why tazuna's own loop took 25% more calls than pi at the same quality (DeepSeek V4.1 Flash 1017 high on the
# Qwen plan): on the analysis tasks 1.5-2x pi's steps, mostly more small compute scripts, not more checking, not cut
# output. Suspect: the own loop's coding-shaped prompt, chiefly the cover-all rule ("cover every command, flag or API the
# task names, and each one's error cases"). tazuna 0.4.6's own loop with it off (TAZUNA_NO_COVER_ALL) against as it is,
# both fresh, side by side, on the 8 tasks-shapes tasks (4 analyses, where the steps are; 4 builds, where the rule may
# help quality), 3 runs each, 4 at once. No Claude use.
set -u
cd "$(dirname "$0")" || exit 1
export PATH=$HOME/.local/bin:/usr/local/go/bin:$PATH
export QWENCLOUD_TOKEN_PLAN_API_KEY=$(python3 -I -c "import json,os;print(json.load(open(os.path.expanduser('~/.config/tazuna/keys.json')))['QWENCLOUD_TOKEN_PLAN_API_KEY'])")
export HARNESS_BIN=$HOME/bench-homes/tz-src-pathfix/target/release/tazuna BENCH_JAIL=1 BENCH_TIMEOUT=2700 BENCH_SET=tasks-shapes
log() { echo "$(date '+%m-%d %H:%M') $*" >> ownnc-round.log; }
rm -f ../PAUSE ../ABORT
DS=deepseek-v4.1-flash-1017:high
log "start [tazuna-ownqwcnc-v046, tazuna-ownqwc-v046b] @ $DS"
caffeinate -ims python3 -u run.py --harness "tazuna-ownqwcnc-v046@$DS,tazuna-ownqwc-v046b@$DS" --runs 3 --workers 4 >> ownnc-round.out 2>&1 < /dev/null
log OWNNC-END
