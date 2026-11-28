#!/bin/bash
# 2026-11-28: the README's cheap-model round again, for tazuna 0.1.235, at three efforts: DeepSeek V4.1 Flash 1017 on the
# Mistral Vibe plan (~/.mistral-vibe-key; the 2026-11-12 round ran on SubRouter at high), tazuna's own loop
# (tazuna-ownmisv as in the misv rounds; --no-escalate: no Claude use) against OpenCode 2.4.2, OMP 19.2.1 and pi 1.7.0 on
# their own Mistral support (run.py's -misv harnesses), caddy, hugo and k6 x 3 runs, no web, a build cache per run,
# leakscan after (run.py). One round per level, the four harnesses interleaved in it, chained in this order: off (no
# thinking: "none" on the wire), high (DeepSeek's level that stands for xhigh), max. smoke_levels.py checked what each
# harness sends at each level; BENCH_RELAY_LOG keeps every request of OpenCode, OMP and pi (tazuna calls Mistral itself).
# The plan pays: costs at API prices (TAZUNA_PRICE for tazuna, the others from their tokens at the same prices).
# Stop: no new runs once the finished runs reach $45, everything killed at $50 (report_1235.py spend). The judge runs
# apart (own-1235-judge.sh, one pool per task and level). Start with nohup: session commands die at 2 hours.
# Workers: off ran at 8 (load average ~60 on the 8 vCPU, every run building with a cold cache of its own; three of the
# first burst's four hugo runs hit the 90-minute limit), so high and max run at 6: the chain was restarted (14:44 UTC)
# with LEVELS="high max" WORKERS=6 RESUME_AFTER=<off's run.py pid> (waited for, then off's after-steps). After each
# level's round its timed-out runs (the VM's load, not the harness) go once more at 3 workers, so each harness has its
# 3 runs per task for the judge; a re-run that times out again stays a timeout, and re-runs' minutes are not comparable.
set -u
cd ~/tazuna/bench/realwork || exit 1
export PATH=$HOME/.local/bin:/usr/local/go/bin:$PATH
source ~/.mistral-vibe-key
export HARNESS_BIN=$HOME/bench-homes/tz-v1235/tazuna TAZUNA_PRICE=0.3,0.007,1.2
log() { echo "$(date '+%m-%d %H:%M') $*" >> own-1235.log; }
free() { df -h / | tail -1 | awk '{print $4}'; }
T=caddy-quoted-braces,hugo-template-return,k6-run-once
LEVELS=${LEVELS:-off high max} WORKERS=${WORKERS:-8}
labels() { printf "%s-v1235@deepseek-v4-1-flash-1017:$1," tazuna-ownmisv opencode-misv omp-misv pi-misv | sed 's/,$//'; }
rerun() {  # a level's timed-out runs once more at 3 workers; its other failed runs skipped (report_1235.py rerun)
  read -r n skip < <(python3 -I report_1235.py rerun "$1")
  [ "${n:-0}" -gt 0 ] || return 0
  if [ -e ../ABORT ] || [ -e ../STOPPED ]; then log "stopped: no re-run of $1's $n timed-out runs"; return 0; fi
  log "rerun $1: $n timed-out runs at 3 workers"
  BENCH_RELAY_LOG=$PWD/own-1235.$1.relay.jsonl python3 -u run.py --harness "$(labels "$1")" --tasks $T --runs 3 \
    --workers 3 --skip "${skip:-}" > "own-1235.$1.rerun.out" 2>&1 < /dev/null
  log "rerun $1 done: $(grep -cE "v1235@\S+ +r[012]: [0-9]+/" "own-1235.$1.rerun.out") of $n finished"
}
after() {  # a level's end: its leak scan kept, the shared build cache cleaned (a killed run can leave its own in /tmp)
  n=$(cat "own-1235.$1.out" "own-1235.$1.rerun.out" 2>/dev/null | grep -cE "v1235@\S+ +r[012]: [0-9]+/")
  cp leaks.jsonl "leaks-own1235-$1.jsonl" 2>/dev/null
  GOCACHE=$HOME/bench-gocache go clean -cache 2>/dev/null
  find /tmp -maxdepth 1 -name 'gocache-*' -user bench -exec chmod -R u+w {} + -exec rm -rf {} + 2>/dev/null
  log "LEVEL-DONE $1: $n of 36 runs finished, spend \$$(python3 -I report_1235.py spend) ($(free) free)"
}
rm -f ../PAUSE ../ABORT ../STOPPED
# the spend stop, in the background; killed at the end by its pid
( stopped=""
  while :; do
    s=$(python3 -I report_1235.py spend 2>/dev/null || echo 0)
    if [ -z "$stopped" ] && awk "BEGIN{exit !($s >= 50)}"; then
      touch ../ABORT; pkill -f "run.py --harness"
      for p in "tazuna --run" "opencode run" "omp -p" "pi -p"; do pkill -f "$p"; done
      echo "$(date) spend \$$s >= \$50: killed" > ../STOPPED; log "STOP: spend \$$s, runs killed"; stopped=1
    elif [ ! -e ../ABORT ] && awk "BEGIN{exit !($s >= 45)}"; then
      touch ../ABORT; log "spend \$$s: no new runs"
    fi
    sleep 60
  done ) &
WATCH=$!
if [ -n "${RESUME_AFTER:-}" ]; then  # the off round's run.py, started by the first chain (not this shell's child)
  log "chain resumed: waiting for run.py $RESUME_AFTER (off), then $LEVELS at $WORKERS workers"
  while kill -0 "$RESUME_AFTER" 2>/dev/null; do sleep 30; done
  rerun off
  after off
else
  log "chain start ($(free) free; opencode $(opencode --version), omp $(omp --version), pi $(pi --version), $($HARNESS_BIN --version))"
fi
for LV in $LEVELS; do
  if [ -e ../ABORT ] || [ -e ../STOPPED ]; then log "stopped: $LV not started"; break; fi
  log "start $LV ($(free) free, spend \$$(python3 -I report_1235.py spend), $WORKERS workers)"
  BENCH_RELAY_LOG=$PWD/own-1235.$LV.relay.jsonl python3 -u run.py --harness "$(labels "$LV")" \
    --tasks $T --runs 3 --workers "$WORKERS" > "own-1235.$LV.out" 2>&1 < /dev/null
  rerun "$LV"
  after "$LV"
done
kill "$WATCH" 2>/dev/null
log "OWN-1235-DONE ($(free) free)"
