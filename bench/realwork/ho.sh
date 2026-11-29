#!/bin/bash
# 2026-11-29 held-out round: does 0.1.236's gain hold on tasks its study never looked at? tazuna 0.1.236 (release binary)
# and 0.1.235 (the 2026-11-28 round's binary) against pi 1.7.0, OMP 19.2.1 and OpenCode 2.4.2 on their own Mistral support,
# DeepSeek V4.1 Flash 1017 through Mistral's API (Vibe plan) at high, the same day, all five interleaved in one round:
# hugo-section-slug, prometheus-duration-parens, terraform-import-foreach (tasks/) x 3 runs, 6 workers, 60-minute limit.
# Stop: no new runs at $9, everything killed at $10 (API prices). Judge apart (ho-judge.sh). Start with nohup.
set -u
cd ~/tazuna/bench/realwork || exit 1
export PATH=$HOME/.local/bin:/usr/local/go/bin:$PATH
source ~/.mistral-vibe-key
M=deepseek-v4-1-flash-1017:high
A=tazuna-ownmisv-v1236ho; B=tazuna-ownmisv-v1235ho
export HARNESS_BINS="$A=$HOME/bench-homes/tz-v1236/tazuna,$B=$HOME/bench-homes/tz-v1235/tazuna"
export TAZUNA_PRICE=0.3,0.007,1.2 BENCH_TIMEOUT=3600
log() { echo "$(date '+%m-%d %H:%M') $*" >> ho.log; }
spend() { python3 -I ho_report.py spend; }
rm -f ../PAUSE ../ABORT ../STOPPED
log "start ($(df -h / | tail -1 | awk '{print $4}') free; $("$HOME"/bench-homes/tz-v1236/tazuna --version) vs $("$HOME"/bench-homes/tz-v1235/tazuna --version))"
( stopped=""
  while :; do
    s=$(spend 2>/dev/null || echo 0)
    if [ -z "$stopped" ] && awk "BEGIN{exit !($s >= 10)}"; then
      touch ../ABORT; pkill -f "run.py --harness"; pkill -f "tazuna --run"
      echo "$(date) spend \$$s >= \$10: killed" > ../STOPPED; log "STOP: spend \$$s, runs killed"; stopped=1
    elif [ ! -e ../ABORT ] && awk "BEGIN{exit !($s >= 9)}"; then
      touch ../ABORT; log "spend \$$s: no new runs"
    fi
    sleep 60
  done ) &
WATCH=$!
python3 -u run.py --harness "$A@$M,$B@$M,pi-misv-v1236ho@$M,omp-misv-v1236ho@$M,opencode-misv-v1236ho@$M" \
  --tasks hugo-section-slug,prometheus-duration-parens,terraform-import-foreach --runs 3 --workers 6 > ho.out 2>&1 < /dev/null &
RUN=$!
wait "$RUN"
kill "$WATCH" 2>/dev/null
cp leaks.jsonl leaks-ho.jsonl 2>/dev/null
GOCACHE=$HOME/bench-gocache go clean -cache 2>/dev/null
find /tmp -maxdepth 1 -name 'gocache-*' -user bench -exec chmod -R u+w {} + -exec rm -rf {} + 2>/dev/null
log "HO-DONE: $(grep -cE 'v123[56]ho@\S+ +r[0-9]: [0-9]+/' ho.out) of 45 finished, spend \$$(spend) ($(df -h / | tail -1 | awk '{print $4}') free)"
