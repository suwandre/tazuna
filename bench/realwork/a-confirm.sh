#!/bin/bash
# 2026-12-13: confirming arm A (tazuna-nbnotest: no test-scope rule, no narrow-checks rule; the repo profile only, the
# lean profile never had the rule) on the six Go PRs, 3 runs each. Step 1, a second round of A at Sonnet 5.5 low (first:
# 55/72, 10 of 18 all-pass; tazuna as it is 7-9 of 18 in three rounds, Claude Code 11 in two). Step 2, A against tazuna
# 0.4.6 as it is, side by side at Opus 5.5 medium (the default model), for what dropping the rule costs there (it saved
# 58% of the time at Opus medium in 0.1.40). Guard 95/99; week_stop.py ends everything at 40% (the user's cap).
set -u
cd "$(dirname "$0")" || exit 1
export PATH=$HOME/.local/bin:/usr/local/go/bin:$PATH
source ~/.bench-token
export HARNESS_BIN=$HOME/bench-homes/tz-src-pathfix/target/release/tazuna BENCH_JAIL=1 BENCH_TIMEOUT=2700 BENCH_STAMP=1
log() { echo "$(date '+%m-%d %H:%M') $*" >> a-confirm.log; }
reading() { python3 -I -c "import json;s=json.load(open('../guard.state.json'));print(f\"5h {s.get('five_hour')}% week {s.get('seven_day')}%\")" 2>/dev/null || echo "no reading"; }
rm -f ../PAUSE ../ABORT
GUARD_PAUSE_AT=95 GUARD_KILL_AT=99 GUARD_POLL=60 nohup python3 -u ../guard.py >> ../guard.log 2>&1 &
GUARD=$!
nohup python3 -u week_stop.py 40 a-confirm.sh >> a-confirm.log 2>&1 &
sleep 30
GO=caddy-quoted-braces,hugo-section-slug,hugo-template-return,k6-run-once,prometheus-duration-parens,terraform-import-foreach
log "step 1, A at Sonnet low: $(reading)"
caffeinate -ims python3 -u run.py --harness "tazuna-nbnotest-v046b@claude-sonnet-5-5:low" --tasks $GO --runs 3 --workers 6 >> a-confirm.out 2>&1 < /dev/null
if [ ! -e ../ABORT ]; then
  log "step 2, A against tazuna as it is at Opus medium: $(reading)"
  caffeinate -ims python3 -u run.py --harness "tazuna-nbnotest-v046@claude-opus-5-5:medium,tazuna-noboss-v046c@claude-opus-5-5:medium" --tasks $GO --runs 3 --workers 6 >> a-confirm.out 2>&1 < /dev/null
fi
log "end: $(reading)"
kill $GUARD 2>/dev/null
log A-CONFIRM-END
