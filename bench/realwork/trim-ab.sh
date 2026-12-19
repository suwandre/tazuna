#!/bin/bash
# 2026-12-19: --repo-tools trim A/B. The six Go PRs (the repo profile: AGENTS.md), Opus 5.5 low, 3 runs per arm,
# interleaved: tazuna --trust --no-boss as the user runs it, against the same with --repo-tools trim (13 never-called
# Claude Code tools left out, 3.5k tokens a call). Same binary (feat/trim-tools on 0.4.26). Guard: pause 95, kill 99.
# The flag and the tazuna-rttrim label live on branch feat/trim-tools only (not released: ROADMAP, tried or ruled out).
set -u
cd "$(dirname "$0")" || exit 1
export PATH=$HOME/.local/bin:/usr/local/go/bin:$PATH
source ~/.bench-token
export HARNESS_BIN=$HOME/bench-homes/tz-trim-bin/tazuna BENCH_JAIL=1 BENCH_TIMEOUT=2700 BENCH_STAMP=1
log() { echo "$(date '+%m-%d %H:%M') $*" >> trim-ab.log; }
reading() { python3 -I -c "import json;s=json.load(open('../guard.state.json'));print(f\"5h {s.get('five_hour')}% week {s.get('seven_day')}% extra {s.get('extra')}\")" 2>/dev/null || echo "no reading"; }
rm -f ../PAUSE ../ABORT
GUARD_PAUSE_AT=95 GUARD_KILL_AT=99 GUARD_POLL=60 nohup python3 -u ../guard.py >> ../guard.log 2>&1 &
GUARD=$!
sleep 30
log "start: $(reading)"
GO=caddy-quoted-braces,hugo-section-slug,hugo-template-return,k6-run-once,prometheus-duration-parens,terraform-import-foreach
ME=claude-opus-5-5:low
caffeinate -ims python3 -u run.py --harness "tazuna-noboss-v0426t@$ME,tazuna-rttrim-v0426t@$ME" --tasks $GO --runs 3 --workers 6 >> trim-ab.out 2>&1 < /dev/null
log "end: $(reading)"
kill $GUARD 2>/dev/null
log AB-END
