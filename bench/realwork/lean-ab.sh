#!/bin/bash
# 2026-12-19: lean profile against the repo profile on the two hard tasks whose repos have no agent files (terraform
# 4 runs, telegraf 3 runs per arm), Sonnet 5.5 high, where tazuna's lean runs trailed Claude Code on terraform (3 vs 7
# of 9 on the v046 grid). tazuna 0.4.27: --trust --no-boss (lean, as chosen for a bare repo) against the same with
# --profile repo (Claude Code's prompt and tools), interleaved. Guard: pause 95, kill 99.
set -u
cd "$(dirname "$0")" || exit 1
export PATH=$HOME/.local/bin:/usr/local/go/bin:$PATH
source ~/.bench-token
export HARNESS_BIN=$HOME/bench-homes/tz-0427-bin/tazuna BENCH_JAIL=1 BENCH_TIMEOUT=2700 BENCH_STAMP=1
log() { echo "$(date '+%m-%d %H:%M') $*" >> lean-ab.log; }
reading() { python3 -I -c "import json;s=json.load(open('../guard.state.json'));print(f\"5h {s.get('five_hour')}% week {s.get('seven_day')}% extra {s.get('extra')}\")" 2>/dev/null || echo "no reading"; }
rm -f ../PAUSE ../ABORT
GUARD_PAUSE_AT=95 GUARD_KILL_AT=99 GUARD_POLL=60 nohup python3 -u ../guard.py >> ../guard.log 2>&1 &
GUARD=$!
sleep 30
log "start: $(reading)"
ME=claude-sonnet-5-5:high
A="tazuna-noboss-v0427@$ME,tazuna-rtall-v0427@$ME"
caffeinate -ims python3 -u run.py --harness "$A" --tasks terraform-import-foreach --runs 4 --workers 4 >> lean-ab.out 2>&1 < /dev/null
[ -e ../ABORT ] || BENCH_SET=tasks-oct caffeinate -ims python3 -u run.py --harness "$A" --tasks telegraf-snmp-reconnect --runs 3 --workers 6 >> lean-ab.out 2>&1 < /dev/null
log "end: $(reading)"
kill $GUARD 2>/dev/null
log LEAN-END
