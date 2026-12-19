#!/bin/bash
# Retry of the steps the first Linux round lost to the 60% busy stop, the RAM-disk /tmp and omp's surviving worker
# (2026-12-18), into fresh files (-2): the runners keep failure rows and resume past them.
S=$HOME/stage
L=$HOME/logs
mkdir -p $HOME/tmp
export TMPDIR=$HOME/tmp PC_BUSY_LIMIT=.9
log() { echo "$(date '+%F %T') $*" >> $L/round.log; }
step() {
  local name=$1; shift
  log "start $name (load $(cut -d' ' -f1 /proc/loadavg))"
  local t0=$(date +%s)
  ~/py "$@" >> $L/$name.out 2>> $L/$name.err
  log "end $name rc=$? $(( $(date +%s) - t0 ))s"
}
step concurrent1-2 bench/pc_concurrent.py --rounds 1 $S $L/concurrent-2.jsonl
step concurrent-2 bench/pc_concurrent.py $S $L/concurrent-2.jsonl
for c in lines diff read pages paste64 paste1024; do step large-$c-2 bench/pc_large.py $S $L/large-$c-2.jsonl $c; done
step typing-2 bench/pc_typing.py $S $L/typing-2.jsonl
for c in small files history; do step repo-$c-2 bench/pc_repo.py $S $L/repo-$c-2.jsonl $c; done
step ac-cancel-2 bench/pc_ac.py $S $L/ac-cancel-2.jsonl cancel
step ac-session-2 bench/pc_ac.py $S $L/ac-session-2.jsonl session
log RETRY-DONE
