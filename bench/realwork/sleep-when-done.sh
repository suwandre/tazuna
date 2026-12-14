#!/bin/bash
# 2026-12-14: the rounds are now hl-round.sh and cm-round.sh (queued after it); an ABORT (battery net, week cap) ends both.
# 2026-12-12: the user is asleep. Keeps the Mac awake (caffeinate) until the night's rounds are over, then puts it to
# sleep (pmset sleepnow). Over is either: both round scripts have ended (claude-grid.sh, ownloop-round.sh); or the Claude
# grid's stop file is set (its 5-hour window reached 95% after the weekly reset, the user's rule), and then no new run
# starts anywhere (../ABORT for the runners of both rounds; the own-loop round resumes later, run.py skips finished
# runs). Either way it waits for the runners and any agent still running before the Mac sleeps.
set -u
cd "$(dirname "$0")" || exit 1
caffeinate -ims -w $$ &
log() { echo "$(date '+%m-%d %H:%M') $*" >> sleep-when-done.log; }
ROUNDS="hl-round.sh|cm-round.sh"
running() { pgrep -af "bash .*($ROUNDS)|run.py --harness" >/dev/null; }
# bench agents only: an interactive claude session (the user's, this one's host) runs as `claude -p --input-format
# stream-json` too, and kept the Mac awake on 2026-12-12 until stopped by hand
agents() { ps -axo command= | grep -E "claude -p|tazuna --run|omp -p|pi -p|opencode run|freehand" | grep -v -e "--input-format stream-json" -e grep | grep -q .; }
log "watching: sleep when $ROUNDS are over"
while true; do
  if ! pgrep -af "bash .*($ROUNDS)" >/dev/null; then log "the rounds are over"; break; fi
  if [ -e ../STOP-CLAUDE ]; then
    log "the Claude grid's stop is set: no new runs anywhere (ABORT); waiting for the running ones"
    touch ../ABORT
    break
  fi
  sleep 60
done
while running || agents; do sleep 30; done
log "nothing running: sleeping the Mac"
pmset sleepnow
