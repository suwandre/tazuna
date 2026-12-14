#!/bin/bash
# 2026-12-13: where tazuna loses hidden tests on the Go PRs. The grid (tazuna 0.4.6 against Claude Code 2.1.332) showed
# tazuna stopping at partial fixes (a second code path missed), most at Sonnet low and Haiku medium. Three arms, each one
# of tazuna's added prompt rules removed, against last night's tazuna and Claude Code at the same configs:
#   A tazuna-nbnotest   no test rule at all (--no-test-scope, and TAZUNA_WIDE_CHECKS so the narrow-checks rule is off too)
#   B tazuna-nbnocover  no cover-all rule (TAZUNA_NO_COVER_ALL)
#   C tazuna-nobossnx   no explorer rule and no explorer (--no-explorer)
# The six Go PRs of tasks/, 3 runs each, 6 at once, interleaved. Guard: no new runs at 95% of the fuller plan window,
# everything at 99%; week_stop.py ends everything at 30% of the week (the user's cap).
set -u
cd "$(dirname "$0")" || exit 1
export PATH=$HOME/.local/bin:/usr/local/go/bin:$PATH
source ~/.bench-token
export HARNESS_BIN=$HOME/bench-homes/tz-src-pathfix/target/release/tazuna BENCH_JAIL=1 BENCH_TIMEOUT=2700 BENCH_STAMP=1
log() { echo "$(date '+%m-%d %H:%M') $*" >> abc-round.log; }
reading() { python3 -I -c "import json;s=json.load(open('../guard.state.json'));print(f\"5h {s.get('five_hour')}% week {s.get('seven_day')}%\")" 2>/dev/null || echo "no reading"; }
rm -f ../PAUSE ../ABORT
GUARD_PAUSE_AT=95 GUARD_KILL_AT=99 GUARD_POLL=60 nohup python3 -u ../guard.py >> ../guard.log 2>&1 &
GUARD=$!
nohup python3 -u week_stop.py 30 abc-round.sh >> abc-round.log 2>&1 &
sleep 30
GO=caddy-quoted-braces,hugo-section-slug,hugo-template-return,k6-run-once,prometheus-duration-parens,terraform-import-foreach
for ME in claude-sonnet-5-5:low claude-haiku-5-5:medium; do
  if [ -e ../ABORT ]; then log "stopped: $ME not started ($(reading))"; break; fi
  log "start $ME: $(reading)"
  caffeinate -ims python3 -u run.py --harness "tazuna-nbnotest-v046@$ME,tazuna-nbnocover-v046@$ME,tazuna-nobossnx-v046@$ME" --tasks $GO --runs 3 --workers 6 >> abc-round.out 2>&1 < /dev/null
  log "end $ME: $(reading)"
done
kill $GUARD 2>/dev/null
log ABC-END
