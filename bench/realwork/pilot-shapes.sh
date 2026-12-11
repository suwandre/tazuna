#!/bin/bash
# 2026-12-11: the work-shape pilot (ROADMAP: which kinds of work separate harnesses on the same model). On the Mac, in the
# jail, two runs per task and harness, hidden checks only (no judge):
#   - build (4) and analysis (4) from tasks-shapes, fix-in-repo (4) from tasks/
#   - Claude side, Haiku 5.5 low on the plan (the cheapest config; the user saves quota, low efforts first):
#     tazuna 0.4.5's Claude path (--trust --no-boss) and stock Claude Code
#   - own-loop side, DeepSeek V4.1 Flash 1017 high on Qwen Cloud's Token Plan: tazuna 0.4.5's own loop, pi, OMP,
#     OpenCode and Freehand on their own OpenAI-compatible support through the relay
# The usage guard runs for the Claude side (pauses new runs at 70% of the 5-hour window, kills on extra usage).
#   RUNS=1 nohup bench/realwork/pilot-shapes.sh [claude-shapes|claude-3way|claude|own|all] &   (RUNS: runs per task, default 2;
#   run.py skips runs already done, so RUNS=2 later adds the second)
set -u
cd "$(dirname "$0")" || exit 1
WHICH=${1:-all}
export PATH=$HOME/.local/bin:/usr/local/go/bin:$PATH
source ~/.bench-token
export QWENCLOUD_TOKEN_PLAN_API_KEY=$(python3 -I -c "import json,os;print(json.load(open(os.path.expanduser('~/.config/tazuna/keys.json')))['QWENCLOUD_TOKEN_PLAN_API_KEY'])")
export HARNESS_BIN=$HOME/bench-homes/tz-src-v045/target/release/tazuna BENCH_JAIL=1 BENCH_TIMEOUT=2700
log() { echo "$(date '+%m-%d %H:%M') $*" >> pilot-shapes.log; }
FIX=caddy-quoted-braces,k6-run-once,hugo-template-return,terraform-import-foreach
CL=claude-haiku-5-5:low DS=deepseek-v4.1-flash-1017:high
CLAUDE="tazuna-noboss-v045@$CL,cc-v045@$CL"
# the three-way check (2026-12-11): tazuna's default on a bare repo (lean), its repo profile (Claude Code's prompt and tools),
# stock Claude Code; Claude Code's output timestamped (BENCH_STAMP) to count its calls afterwards
CLAUDE3="tazuna-noboss-v045@$CL,tazuna-rtall-v045@$CL,cc-v045@$CL"
OWN="tazuna-ownqwc-v045@$DS,pi-qwc@$DS,omp-qwc@$DS,opencode-qwc@$DS,freehand-qwc@$DS"

if [ "$WHICH" != own ]; then
  rm -f ../PAUSE ../ABORT
  nohup python3 -u ../guard.py >> ../guard.log 2>&1 &
  GUARD=$!
  sleep 30
fi
round() {  # set, tasks (empty: all of the set), harnesses
  log "start $1 [$3]"
  BENCH_SET=$1 caffeinate -ims python3 -u run.py --harness "$3" ${2:+--tasks $2} --runs ${RUNS:-2} --workers 6 >> "pilot-shapes.$1.out" 2>&1 < /dev/null
  log "end $1: $(grep -cE ' r[01]: [0-9]+/' pilot-shapes.$1.out) finished in the log"
}
case $WHICH in
  claude-shapes) round tasks-shapes "" "$CLAUDE" ;;
  claude-3way) export BENCH_STAMP=1; round tasks-shapes "" "$CLAUDE3" ;;
  claude) round tasks-shapes "" "$CLAUDE"; round tasks "$FIX" "$CLAUDE" ;;
  own) round tasks-shapes "" "$OWN"; round tasks "$FIX" "$OWN" ;;
  all) round tasks-shapes "" "$CLAUDE,$OWN"; round tasks "$FIX" "$CLAUDE,$OWN" ;;
esac
[ -n "${GUARD:-}" ] && kill $GUARD
log PILOT-DONE
