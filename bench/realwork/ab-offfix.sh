#!/bin/bash
# 2026-11-29: A/B of the thinking-off fix (no pass note at off, no round count in the check failure, a note listing
# debugging leftovers before the tests run) against tazuna 0.1.235, the exact binary of the 2026-11-28 round. DeepSeek
# V4.1 Flash 1017 on Mistral (Vibe plan key), effort off, --no-escalate (tazuna-ownmisv), both arms interleaved in one
# round: caddy and k6 x 5 runs, hugo x 3 per arm (26 runs), 6 workers, 60-minute limit (timed-out runs judged from their
# partial diff). Arm A tazuna-ownmisv-v1235ab = ~/bench-homes/tz-v1235/tazuna; arm B tazuna-ownmisv-v1236ab =
# ~/bench-homes/tz-v1236ab/tazuna (0.1.235 + the fix, built from the Mac commit's patch). run.py picks each label's
# binary from HARNESS_BINS. Stop: no new runs at $7, everything killed at $8 (finished runs at API prices plus $0.30 per
# unfinished run). Judge apart (ab-offfix-judge.sh). Start with nohup.
set -u
cd ~/tazuna/bench/realwork || exit 1
export PATH=$HOME/.local/bin:/usr/local/go/bin:$PATH
source ~/.mistral-vibe-key
M=deepseek-v4-1-flash-1017:off
A=tazuna-ownmisv-v1235ab
B=tazuna-ownmisv-v1236ab
export HARNESS_BINS="$A=$HOME/bench-homes/tz-v1235/tazuna,$B=$HOME/bench-homes/tz-v1236ab/tazuna"
export TAZUNA_PRICE=0.3,0.007,1.2 BENCH_TIMEOUT=3600
log() { echo "$(date '+%m-%d %H:%M') $*" >> ab-offfix.log; }
free() { df -h / | tail -1 | awk '{print $4}'; }
spend() { python3 -I ab_offfix.py spend; }
rm -f ../PAUSE ../ABORT ../STOPPED
log "start ($(free) free; $("$HOME"/bench-homes/tz-v1235/tazuna --version) vs $("$HOME"/bench-homes/tz-v1236ab/tazuna --version) + fix)"
( stopped=""
  while :; do
    s=$(spend 2>/dev/null || echo 0)
    if [ -z "$stopped" ] && awk "BEGIN{exit !($s >= 8)}"; then
      touch ../ABORT; pkill -f "run.py --harness"; pkill -f "tazuna --run"
      echo "$(date) spend \$$s >= \$8: killed" > ../STOPPED; log "STOP: spend \$$s, runs killed"; stopped=1
    elif [ ! -e ../ABORT ] && awk "BEGIN{exit !($s >= 7)}"; then
      touch ../ABORT; log "spend \$$s: no new runs"
    fi
    sleep 60
  done ) &
WATCH=$!
S=hugo-template-return
python3 -u run.py --harness "$A@$M,$B@$M" --tasks caddy-quoted-braces,$S,k6-run-once --runs 5 --workers 6 \
  --skip "$S/$A@$M/3,$S/$A@$M/4,$S/$B@$M/3,$S/$B@$M/4" > ab-offfix.out 2>&1 < /dev/null &
RUN=$!
wait "$RUN"
kill "$WATCH" 2>/dev/null
cp leaks.jsonl leaks-ab-offfix.jsonl 2>/dev/null
GOCACHE=$HOME/bench-gocache go clean -cache 2>/dev/null
find /tmp -maxdepth 1 -name 'gocache-*' -user bench -exec chmod -R u+w {} + -exec rm -rf {} + 2>/dev/null
log "AB-OFFFIX-DONE: $(grep -cE 'v123[56]ab@\S+ +r[0-9]: [0-9]+/' ab-offfix.out) of 26 finished, spend \$$(spend) ($(free) free)"
