#!/bin/bash
# 2026-11-29: A/B of DeepSeek's reasoning sent back on Mistral (as its thinking blocks) against tazuna 0.1.235, effort
# high, where the 2026-11-28 round had tazuna at 837 output tokens a call against 480-590 for OpenCode, OMP and pi and 52
# minutes against pi's 38. Arm A tazuna-ownmisv-v1235rb = ~/bench-homes/tz-v1235/tazuna (the round's binary); arm B
# tazuna-ownmisv-v1237rb = ~/bench-homes/tz-v1237rb/tazuna (0.1.235 + the change, ~/tz-rb). caddy, hugo-template, k6 x 3
# runs per arm, 6 workers, 60-minute limit. Waits for ab-offfix.sh to end first (one round at a time: the time is the
# metric). Stop: no new runs at $5, everything killed at $6. Judge apart (ab-rb-judge.sh). Start with nohup.
set -u
cd ~/tazuna/bench/realwork || exit 1
export PATH=$HOME/.local/bin:/usr/local/go/bin:$PATH
source ~/.mistral-vibe-key
M=deepseek-v4-1-flash-1017:high
A=tazuna-ownmisv-v1235rb
B=tazuna-ownmisv-v1237rb
export HARNESS_BINS="$A=$HOME/bench-homes/tz-v1235/tazuna,$B=$HOME/bench-homes/tz-v1237rb/tazuna"
export TAZUNA_PRICE=0.3,0.007,1.2 BENCH_TIMEOUT=3600
log() { echo "$(date '+%m-%d %H:%M') $*" >> ab-rb.log; }
spend() { python3 -I ab_rb.py spend; }
log "waiting for ab-offfix"
until grep -q AB-OFFFIX-DONE ab-offfix.log 2>/dev/null || ! pgrep -f ab-offfix.sh >/dev/null; do sleep 60; done
rm -f ../PAUSE ../ABORT ../STOPPED
log "start ($(df -h / | tail -1 | awk '{print $4}') free)"
( stopped=""
  while :; do
    s=$(spend 2>/dev/null || echo 0)
    if [ -z "$stopped" ] && awk "BEGIN{exit !($s >= 6)}"; then
      touch ../ABORT; pkill -f "run.py --harness"; pkill -f "tazuna --run"
      echo "$(date) spend \$$s >= \$6: killed" > ../STOPPED; log "STOP: spend \$$s, runs killed"; stopped=1
    elif [ ! -e ../ABORT ] && awk "BEGIN{exit !($s >= 5)}"; then
      touch ../ABORT; log "spend \$$s: no new runs"
    fi
    sleep 60
  done ) &
WATCH=$!
python3 -u run.py --harness "$A@$M,$B@$M" --tasks caddy-quoted-braces,hugo-template-return,k6-run-once --runs 3 --workers 6 \
  > ab-rb.out 2>&1 < /dev/null &
RUN=$!
wait "$RUN"
kill "$WATCH" 2>/dev/null
cp leaks.jsonl leaks-ab-rb.jsonl 2>/dev/null
GOCACHE=$HOME/bench-gocache go clean -cache 2>/dev/null
find /tmp -maxdepth 1 -name 'gocache-*' -user bench -exec chmod -R u+w {} + -exec rm -rf {} + 2>/dev/null
log "AB-RB-DONE: $(grep -cE 'v123[57]rb@\S+ +r[0-9]: [0-9]+/' ab-rb.out) of 18 finished, spend \$$(spend)"
