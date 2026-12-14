#!/bin/bash
# 2026-12-13: tazuna's three added prompt rules all off at once (arm D, tazuna-nbplain: no test-scope rule, no
# narrow-checks rule, no cover-all rule, no explorer: Claude Code's own prompt plus tazuna's final check and diagnostics)
# against tazuna 0.4.6 as it is and stock Claude Code 2.1.332, all three run fresh side by side (labels ...v046b), at the
# two configs where tazuna lost most hidden tests (Sonnet 5.5 low, Haiku 5.5 medium). The six Go PRs, 3 runs each, 6 at
# once. Guard: no new runs at 95% of the fuller plan window, everything at 99%; week_stop.py ends everything at 35% of
# the week (the user's cap for this round).
set -u
cd "$(dirname "$0")" || exit 1
export PATH=$HOME/.local/bin:/usr/local/go/bin:$PATH
source ~/.bench-token
export HARNESS_BIN=$HOME/bench-homes/tz-src-pathfix/target/release/tazuna BENCH_JAIL=1 BENCH_TIMEOUT=2700 BENCH_STAMP=1
log() { echo "$(date '+%m-%d %H:%M') $*" >> d-round.log; }
reading() { python3 -I -c "import json;s=json.load(open('../guard.state.json'));print(f\"5h {s.get('five_hour')}% week {s.get('seven_day')}%\")" 2>/dev/null || echo "no reading"; }
rm -f ../PAUSE ../ABORT
GUARD_PAUSE_AT=95 GUARD_KILL_AT=99 GUARD_POLL=60 nohup python3 -u ../guard.py >> ../guard.log 2>&1 &
GUARD=$!
nohup python3 -u week_stop.py 35 d-round.sh >> d-round.log 2>&1 &
sleep 30
GO=caddy-quoted-braces,hugo-section-slug,hugo-template-return,k6-run-once,prometheus-duration-parens,terraform-import-foreach
# configs as arguments (default both): ./d-round.sh claude-haiku-5-5:medium finishes one; finished runs are skipped
for ME in ${@:-claude-sonnet-5-5:low claude-haiku-5-5:medium}; do
  if [ -e ../ABORT ]; then log "stopped: $ME not started ($(reading))"; break; fi
  log "start $ME: $(reading)"
  caffeinate -ims python3 -u run.py --harness "tazuna-nbplain-v046@$ME,tazuna-noboss-v046b@$ME,cc-v046b@$ME" --tasks $GO --runs 3 --workers 6 >> d-round.out 2>&1 < /dev/null
  log "end $ME: $(reading)"
done
kill $GUARD 2>/dev/null
log D-END
