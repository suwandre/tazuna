#!/bin/bash
# 2026-12-13: the reworded test-scope rule (TAZUNA_SCOPE_V2, branch exp/scope-rule-v2: narrow testing kept, the hand-off
# to tazuna's final check dropped, every named case checked before finishing) against tazuna 0.4.6 as it is, both fresh
# side by side, at Sonnet 5.5 low, where tazuna passed every hidden test in 7 of 18 runs twice (Claude Code and the rules-
# off arm 11). The six Go PRs, 3 runs each, 6 at once. Guard 95/99; week_stop.py ends everything at 35% of the week.
set -u
cd "$(dirname "$0")" || exit 1
export PATH=$HOME/.local/bin:/usr/local/go/bin:$PATH
source ~/.bench-token
export HARNESS_BIN=$HOME/bench-homes/tz-src-pathfix/target/release/tazuna HARNESS_BINS="tazuna-nbscope2-v046=$HOME/bench-homes/tz-src-scope2/target/release/tazuna"
export BENCH_JAIL=1 BENCH_TIMEOUT=2700 BENCH_STAMP=1
log() { echo "$(date '+%m-%d %H:%M') $*" >> s2-round.log; }
reading() { python3 -I -c "import json;s=json.load(open('../guard.state.json'));print(f\"5h {s.get('five_hour')}% week {s.get('seven_day')}%\")" 2>/dev/null || echo "no reading"; }
rm -f ../PAUSE ../ABORT
GUARD_PAUSE_AT=95 GUARD_KILL_AT=99 GUARD_POLL=60 nohup python3 -u ../guard.py >> ../guard.log 2>&1 &
GUARD=$!
nohup python3 -u week_stop.py 35 s2-round.sh >> s2-round.log 2>&1 &
sleep 30
GO=caddy-quoted-braces,hugo-section-slug,hugo-template-return,k6-run-once,prometheus-duration-parens,terraform-import-foreach
ME=claude-sonnet-5-5:low
log "start $ME: $(reading)"
caffeinate -ims python3 -u run.py --harness "tazuna-nbscope2-v046@$ME,tazuna-noboss-v046c@$ME" --tasks $GO --runs 3 --workers 6 >> s2-round.out 2>&1 < /dev/null
log "end $ME: $(reading)"
kill $GUARD 2>/dev/null
log S2-END
