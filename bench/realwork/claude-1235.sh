#!/bin/bash
# 2026-11-28 night: the README's Claude-path round again, for tazuna 0.1.235 and Claude Code 2.1.332, then the same at other
# models and efforts while the plan lasts: each config Claude Code against tazuna (--trust --no-boss, as in the published
# 2026-11-11 round: boss mode is off in a live session; the Haiku explorer, verification and cover-all are on), the six Go
# PRs x 3 runs, both harnesses interleaved in one round, 8 agents at once. Order: Opus 5.5 medium (the published table),
# Haiku/Sonnet/Opus low, Haiku/Sonnet medium, Haiku/Sonnet/Opus high. Unattended (the user asleep): bench/latch.py stops new
# jobs and rounds at 97% of the tighter plan window and kills everything at 99% or on any extra usage, and never resumes.
# No judge tonight. Start with nohup.
set -u
cd ~/tazuna/bench/realwork || exit 1
export PATH=$HOME/.local/bin:/usr/local/go/bin:$PATH
source ~/.bench-token
export HARNESS_BIN=$HOME/bench-homes/tz-v1235/tazuna
log() { echo "$(date '+%m-%d %H:%M') $*" >> claude-1235.log; }
reading() { python3 -I -c "import json;s=json.load(open('../latch.state.json'));print(f\"5h {s.get('five_hour')}% week {s.get('seven_day')}% extra {s.get('extra')}\")" 2>/dev/null || echo "no reading"; }
T=caddy-quoted-braces,hugo-section-slug,hugo-template-return,k6-run-once,prometheus-duration-parens,terraform-import-foreach
rm -f ../PAUSE ../ABORT ../STOPPED
LATCH_SCRIPTS=claude-1235.sh setsid nohup python3 -u ../latch.py >> ../latch.log 2>&1 < /dev/null &
sleep 60
log "chain start: $(reading); claude $(claude --version | cut -d' ' -f1), $($HARNESS_BIN --version)"
for ME in claude-opus-5-5:medium claude-haiku-5-5:low claude-sonnet-5-5:low claude-opus-5-5:low claude-haiku-5-5:medium \
          claude-sonnet-5-5:medium claude-haiku-5-5:high claude-sonnet-5-5:high claude-opus-5-5:high; do
  if [ -e ../ABORT ] || [ -e ../STOPPED ]; then log "latched: $ME not started"; break; fi
  log "start $ME: $(reading)"
  python3 -u run.py --harness "tazuna-noboss-v1235@$ME,cc-v1235@$ME" --tasks $T --runs 3 --workers 8 > "claude-1235.${ME/:/-}.out" 2>&1 < /dev/null
  n=$(grep -cE "v1235@$ME +r[012]: [0-9]+/" "claude-1235.${ME/:/-}.out")
  log "end $ME: $n of 36 finished; $(reading)"
done
log "CHAIN-END: $(reading)"
