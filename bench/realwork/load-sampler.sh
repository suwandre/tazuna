#!/bin/bash
# 2026-12-12: the Mac's load while a round runs (load averages, CPU idle, running jobs), one line a minute, to see whether
# 6 runs at once saturate its 18 cores during Go builds. Ends when no round script runs.
cd "$(dirname "$0")" || exit 1
while pgrep -f "ownloop-round.sh|claude-grid.sh" >/dev/null; do
  la=$(uptime | sed 's/.*load averages: //')
  idle=$(top -l 2 -n 0 -s 2 | grep -E "^CPU usage" | tail -1 | sed -E 's/.* ([0-9.]+)% idle.*/\1/')
  go=$(ps -axo command= | grep -cE "[c]ompile -o|[g]o (test|build|vet)|[l]ink -o")
  echo "$(date '+%m-%d %H:%M') load $la idle ${idle}% go-processes $go" >> load-sampler.log
  sleep 58
done
