#!/bin/bash
# The Linux round from AC idle on, then the retries (2026-12-18: round.sh broke when it was replaced while running).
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
step ac-idle bench/pc_ac.py $S $L/ac-idle.jsonl idle
step external bench/pc_edges.py $S $L/external-ac.jsonl external
for n in 1 2 3; do step sustained$n bench/pc_edges.py --rounds $n $S $L/sustained-ac.jsonl sustained; done
step cold bench/pc_cold.py --rounds 10 $S $L/cold.jsonl tazuna claude goose maki dirge pi
step network bench/pc_network.py --rounds 3 $S $L/network.jsonl tazuna claude goose maki dirge pi codex opencode
log "ROUND DONE"
exec $HOME/tz/bench/linux/retry.sh
