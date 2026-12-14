#!/bin/bash
# 2026-12-14: Context Mode (mksglu/context-mode 2.2.20, its Claude Code plugin: hooks that send big outputs to a local
# FTS5 store, its MCP tools ctx_*) on the Claude path, the user's A/B. Queued after hl-round.sh, at Haiku 5.5 low (cheapest;
# Opus only if it gains here). tazuna with the test-scope fix, with and without the plugin (tazuna-nbcm: TAZUNA_PLUGIN_DIR,
# branch exp/ctxmode-lever; its MCP server loads only without --strict-mcp-config), and Claude Code with it as a reference.
# Step 1, the six Go PRs (where the big outputs are; the baselines are hl-round's two arms). Step 2, the 8 tasks-shapes
# exercises, all four arms. 3 runs each, 4 at once; each run's store is fresh (its TMPDIR). Guard 95/99; week cap 40%.
set -u
cd "$(dirname "$0")" || exit 1
log() { echo "$(date '+%m-%d %H:%M') $*" >> cm-round.log; }
log "queued: waiting for hl-round.sh"
while pgrep -af "bash .*hl-round.sh" >/dev/null || ! grep -q HL-END hl-round.log; do sleep 30; done
[ -e ../ABORT ] && { log "ABORT is set: not starting"; exit 0; }
export PATH=$HOME/.local/bin:/usr/local/go/bin:$PATH
source ~/.bench-token
export HARNESS_BIN=$HOME/bench-homes/tz-src-pathfix/target/release/tazuna BENCH_JAIL=1 BENCH_TIMEOUT=2700 BENCH_STAMP=1
export HARNESS_BINS="tazuna-noboss-v046n=$HOME/bench-homes/tz-src-notest/target/release/tazuna,tazuna-nbcm-v046n=$HOME/bench-homes/tz-src-cm/target/release/tazuna"
reading() { python3 -I -c "import json;s=json.load(open('../guard.state.json'));print(f\"5h {s.get('five_hour')}% week {s.get('seven_day')}%\")" 2>/dev/null || echo "no reading"; }
rm -f ../PAUSE
GUARD_PAUSE_AT=95 GUARD_KILL_AT=99 GUARD_POLL=60 nohup python3 -u ../guard.py >> ../guard.log 2>&1 &
GUARD=$!
nohup python3 -u week_stop.py 40 cm-round.sh >> cm-round.log 2>&1 &
sleep 30
GO=caddy-quoted-braces,hugo-section-slug,hugo-template-return,k6-run-once,prometheus-duration-parens,terraform-import-foreach
M=claude-haiku-5-5:low
log "step 1, Go PRs [tazuna-nbcm-v046n, cc-ctxmode-v046] @ $M: $(reading)"
caffeinate -ims python3 -u run.py --harness "tazuna-nbcm-v046n@$M,cc-ctxmode-v046@$M" --tasks $GO --runs 3 --workers 4 >> cm-round.out 2>&1 < /dev/null
if [ ! -e ../ABORT ]; then
  log "step 2, exercises, four arms @ $M: $(reading)"
  BENCH_SET=tasks-shapes caffeinate -ims python3 -u run.py --harness "tazuna-noboss-v046n@$M,tazuna-nbcm-v046n@$M,cc-v046c@$M,cc-ctxmode-v046@$M" --runs 3 --workers 4 >> cm-round.out 2>&1 < /dev/null
fi
log "end: $(reading)"
kill $GUARD 2>/dev/null
log CM-END
