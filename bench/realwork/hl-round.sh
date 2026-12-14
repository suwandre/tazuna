#!/bin/bash
# 2026-12-14: the test-scope fix (branch fix/no-test-scope-rule: TEST_SCOPE_RULE opt-in) at Haiku 5.5 low, where the grid's
# largest Go-PR gap to Claude Code was (tazuna 49/72 hidden, 9 of 18 all-pass; Claude Code 57/72, 12 of 18). The fix was
# found at Sonnet low and checked at Opus medium; never run at Haiku. tazuna with the fix against Claude Code, both fresh,
# interleaved, on the six Go PRs, 3 runs each, 4 at once (warm Go cache). Guard 95/99; week_stop.py ends everything at 40%.
set -u
cd "$(dirname "$0")" || exit 1
export PATH=$HOME/.local/bin:/usr/local/go/bin:$PATH
source ~/.bench-token
export HARNESS_BIN=$HOME/bench-homes/tz-src-pathfix/target/release/tazuna BENCH_JAIL=1 BENCH_TIMEOUT=2700 BENCH_STAMP=1
export HARNESS_BINS="tazuna-noboss-v046n=$HOME/bench-homes/tz-src-notest/target/release/tazuna"
log() { echo "$(date '+%m-%d %H:%M') $*" >> hl-round.log; }
reading() { python3 -I -c "import json;s=json.load(open('../guard.state.json'));print(f\"5h {s.get('five_hour')}% week {s.get('seven_day')}%\")" 2>/dev/null || echo "no reading"; }
rm -f ../PAUSE ../ABORT
GUARD_PAUSE_AT=95 GUARD_KILL_AT=99 GUARD_POLL=60 nohup python3 -u ../guard.py >> ../guard.log 2>&1 &
GUARD=$!
nohup python3 -u week_stop.py 40 hl-round.sh >> hl-round.log 2>&1 &
sleep 30
GO=caddy-quoted-braces,hugo-section-slug,hugo-template-return,k6-run-once,prometheus-duration-parens,terraform-import-foreach
log "start: $(reading)"
caffeinate -ims python3 -u run.py --harness "tazuna-noboss-v046n@claude-haiku-5-5:low,cc-v046c@claude-haiku-5-5:low" --tasks $GO --runs 3 --workers 4 >> hl-round.out 2>&1 < /dev/null
log "end: $(reading)"
kill $GUARD 2>/dev/null
log HL-END
