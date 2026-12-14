#!/bin/bash
# 2026-12-12: the Mac ran the night on battery. Below 20% on battery, no new runs anywhere (../ABORT: the runners of both
# rounds end at their next job, the running ones finish), so sleep-when-done.sh puts the Mac to sleep cleanly instead of
# macOS sleeping mid-run. Ends when the rounds are over.
cd "$(dirname "$0")" || exit 1
while pgrep -f "claude-grid.sh|ownloop-round.sh|abc-round.sh|d-round.sh|s2-round.sh|a-confirm.sh|ownnc-round.sh|hl-round.sh|cm-round.sh|an-cm.sh" >/dev/null; do
  b=$(pmset -g batt)
  pct=$(echo "$b" | grep -oE '[0-9]+%' | head -1 | tr -d '%')
  if echo "$b" | grep -q "discharging" && [ "${pct:-100}" -lt 20 ]; then
    echo "$(date '+%m-%d %H:%M') battery at $pct% and discharging: no new runs (ABORT)" >> sleep-when-done.log
    touch ../ABORT
    break
  fi
  sleep 120
done
