#!/bin/bash
# 2026-12-12: the Claude path against Claude Code over models and efforts, the most expensive first (the user: the
# week's remaining quota expires at its reset, so it goes to the dearest configs; the cheap ones take the new week).
# tazuna 0.4.6 (branch fix/lean-paths-from-root) as the user runs it (--trust --no-boss: lean in a bare repo, the repo
# profile where AGENTS.md is), Claude Code 2.1.332 stock. The 8 tasks-shapes tasks and the six Go PRs of tasks/, 3 runs
# each, both interleaved per config, 6 at once (beside the own-loop round). Output timestamped (BENCH_STAMP) for time to
# first token. Stops: the guard (no new runs at 95% of the fuller plan window, everything at 99%; runs go on after a
# 5-hour reset before the weekly one); after the weekly reset, claude_cutoff.py sets ../STOP-CLAUDE once the 5-hour
# window reaches 95%, so nothing starts again at that window's reset (the user's rule; the running ones finish).
set -u
cd "$(dirname "$0")" || exit 1
export PATH=$HOME/.local/bin:/usr/local/go/bin:$PATH
source ~/.bench-token
export HARNESS_BIN=$HOME/bench-homes/tz-src-pathfix/target/release/tazuna BENCH_JAIL=1 BENCH_TIMEOUT=2700 BENCH_STAMP=1
STOPF=$(cd .. && pwd)/STOP-CLAUDE
export BENCH_STOP_FILE=$STOPF
log() { echo "$(date '+%m-%d %H:%M') $*" >> claude-grid.log; }
reading() { python3 -I -c "import json;s=json.load(open('../guard.state.json'));print(f\"5h {s.get('five_hour')}% week {s.get('seven_day')}% extra {s.get('extra')}\")" 2>/dev/null || echo "no reading"; }
rm -f ../PAUSE ../ABORT "$STOPF"
GUARD_PAUSE_AT=95 GUARD_KILL_AT=99 GUARD_POLL=60 nohup python3 -u ../guard.py >> ../guard.log 2>&1 &
GUARD=$!
nohup python3 -u claude_cutoff.py "$STOPF" >> claude-grid.log 2>&1 &
CUT=$!
sleep 30
GO=caddy-quoted-braces,hugo-section-slug,hugo-template-return,k6-run-once,prometheus-duration-parens,terraform-import-foreach
for ME in claude-opus-5-5:high claude-opus-5-5:medium claude-opus-5-5:low claude-sonnet-5-5:high claude-sonnet-5-5:medium \
          claude-haiku-5-5:high claude-sonnet-5-5:low claude-haiku-5-5:medium claude-haiku-5-5:low; do
  if [ -e ../ABORT ] || [ -e "$STOPF" ]; then log "stopped: $ME not started ($(reading))"; break; fi
  A="tazuna-noboss-v046@$ME,cc-v046@$ME"
  log "start $ME: $(reading)"
  BENCH_SET=tasks-shapes caffeinate -ims python3 -u run.py --harness "$A" --runs 3 --workers 6 >> claude-grid.out 2>&1 < /dev/null
  [ -e "$STOPF" ] || caffeinate -ims python3 -u run.py --harness "$A" --tasks $GO --runs 3 --workers 6 >> claude-grid.out 2>&1 < /dev/null
  log "end $ME: $(reading)"
done
kill $GUARD $CUT 2>/dev/null
log GRID-END
