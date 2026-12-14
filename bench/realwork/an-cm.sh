#!/bin/bash
# 2026-12-14: Context Mode's best case, cut down from cm-round.sh (stopped after 26 Go-PR runs per arm pair: +24-26% calls,
# no quality gain). tazuna with and without the plugin on the 4 analysis exercises (data files too large to read whole),
# Haiku 5.5 low, 3 runs each, 4 at once. If this shows nothing, Context Mode is dropped. Guard 95/99; week cap 40%.
set -u
cd "$(dirname "$0")" || exit 1
export PATH=$HOME/.local/bin:/usr/local/go/bin:$PATH
source ~/.bench-token
export HARNESS_BIN=$HOME/bench-homes/tz-src-pathfix/target/release/tazuna BENCH_JAIL=1 BENCH_TIMEOUT=2700 BENCH_STAMP=1 BENCH_SET=tasks-shapes
export HARNESS_BINS="tazuna-noboss-v046n=$HOME/bench-homes/tz-src-notest/target/release/tazuna,tazuna-nbcm-v046n=$HOME/bench-homes/tz-src-cm/target/release/tazuna"
log() { echo "$(date '+%m-%d %H:%M') $*" >> an-cm.log; }
reading() { python3 -I -c "import json;s=json.load(open('../guard.state.json'));print(f\"5h {s.get('five_hour')}% week {s.get('seven_day')}%\")" 2>/dev/null || echo "no reading"; }
rm -f ../PAUSE ../ABORT
GUARD_PAUSE_AT=95 GUARD_KILL_AT=99 GUARD_POLL=60 nohup python3 -u ../guard.py >> ../guard.log 2>&1 &
GUARD=$!
nohup python3 -u week_stop.py 40 an-cm.sh >> an-cm.log 2>&1 &
sleep 30
M=claude-haiku-5-5:low
AN=analysis-bio-sequencing-qc,analysis-climate-stations,analysis-finance-consolidation,analysis-tax-household
log "start: $(reading)"
caffeinate -ims python3 -u run.py --harness "tazuna-noboss-v046n@$M,tazuna-nbcm-v046n@$M" --tasks $AN --runs 3 --workers 4 >> an-cm.out 2>&1 < /dev/null
log "end: $(reading)"
kill $GUARD 2>/dev/null
log AN-CM-END
