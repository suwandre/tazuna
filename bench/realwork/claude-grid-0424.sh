#!/bin/bash
# 2026-12-18: the Claude path against Claude Code over models and efforts on tazuna 0.4.24 and Claude Code 2.1.346, on
# a boxd Linux VM (8 vCPU, 32 GB; BENCH_JAIL's bubblewrap jail) so the Mac's PC round stays undisturbed. As
# claude-grid.sh (2026-12-12): the week's remaining quota expires at its reset, so the dearest configs go first; the 8
# tasks-shapes tasks and the six Go PRs, 3 runs each, both harnesses interleaved per config, 6 at once. Stops: the guard
# (no new runs at 95% of the fuller plan window, everything at 99%, at once on any extra usage); after the weekly
# reset claude_cutoff.py ends the grid at 95% of the 5-hour window open then.
set -u
cd "$(dirname "$0")" || exit 1
export PATH=$HOME/.local/bin:/usr/local/go/bin:$PATH
source ~/.bench-token
unset ANTHROPIC_API_KEY
export HARNESS_BIN=$HOME/.local/bin/tazuna BENCH_JAIL=1 BENCH_TIMEOUT=2700 BENCH_STAMP=1
STOPF=$(cd .. && pwd)/STOP-CLAUDE
export BENCH_STOP_FILE=$STOPF
log() { echo "$(date '+%m-%d %H:%M') $*" >> claude-grid-0424.log; }
reading() { python3 -I -c "import json;s=json.load(open('../guard.state.json'));print(f\"5h {s.get('five_hour')}% week {s.get('seven_day')}% extra {s.get('extra')}\")" 2>/dev/null || echo "no reading"; }
rm -f ../PAUSE ../ABORT "$STOPF"
GUARD_PAUSE_AT=95 GUARD_KILL_AT=99 GUARD_POLL=60 nohup python3 -u ../guard.py >> ../guard.log 2>&1 &
GUARD=$!
GRID_SCRIPT=claude-grid-0424.sh nohup python3 -u claude_cutoff.py "$STOPF" >> claude-grid-0424.log 2>&1 &
CUT=$!
sleep 60
GO=caddy-quoted-braces,hugo-section-slug,hugo-template-return,k6-run-once,prometheus-duration-parens,terraform-import-foreach
for ME in claude-opus-5-5:high claude-opus-5-5:medium claude-opus-5-5:low claude-sonnet-5-5:high claude-sonnet-5-5:medium \
          claude-haiku-5-5:high claude-sonnet-5-5:low claude-haiku-5-5:medium claude-haiku-5-5:low; do
  if [ -e ../ABORT ] || [ -e "$STOPF" ]; then log "stopped: $ME not started ($(reading))"; break; fi
  A="tazuna-noboss-v0424@$ME,cc-v0424@$ME"
  log "start $ME: $(reading)"
  BENCH_SET=tasks-shapes python3 -u run.py --harness "$A" --runs 3 --workers 6 >> claude-grid-0424.out 2>&1 < /dev/null
  [ -e "$STOPF" ] || [ -e ../ABORT ] || python3 -u run.py --harness "$A" --tasks $GO --runs 3 --workers 6 >> claude-grid-0424.out 2>&1 < /dev/null
  log "end $ME: $(reading)"
done
kill $GUARD $CUT 2>/dev/null
log GRID-END
