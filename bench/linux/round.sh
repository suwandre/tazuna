#!/bin/bash
# The full PC round on a Linux bench machine, as the bench user with its network closed (setup.sh close).
#   nohup ~/tz/bench/linux/round.sh > ~/logs/round.out 2>&1 &
# Each step resumes its own output; the log is ~/logs/round.log. The energy screens are Mac-only.
S=$HOME/stage
L=$HOME/logs
mkdir -p $L $HOME/tmp
# /tmp is a RAM disk on the boxd VM (7.9 GB): the repository screen needs 10 GiB on disk
export TMPDIR=$HOME/tmp
# 60% of 4 cores is reached by a CLI's own start-up burst: stop only when the host is nearly full
export PC_BUSY_LIMIT=${PC_BUSY_LIMIT:-.9}
log() { echo "$(date '+%F %T') $*" >> $L/round.log; }
step() {
  local name=$1; shift
  log "start $name (load $(cut -d' ' -f1 /proc/loadavg))"
  local t0=$(date +%s)
  ~/py "$@" >> $L/$name.out 2>> $L/$name.err
  log "end $name rc=$? $(( $(date +%s) - t0 ))s"
}
# Cline and Qwen Code left out (2026-12-19): never showed an input box on either system, and not used here
CLIS=(tazuna claude codex opencode pi omp freehand vibe maki dirge kilo aider crush goose gemini copilot)
~/py bench/pc_storage.py $S > $L/storage.jsonl 2> $L/storage.err
step screen bench/pc_screen.py $S $L/screen.jsonl "${CLIS[@]}"
step startup bench/pc_screen.py --startup $S $L/startup.jsonl tazuna claude dirge maki goose pi
step work bench/pc_work.py $S $L/work.jsonl
step ui bench/pc_work.py --ui $S $L/ui.jsonl
step session bench/pc_session.py $S $L/session.jsonl
step concurrent1 bench/pc_concurrent.py --rounds 1 $S $L/concurrent.jsonl
step concurrent bench/pc_concurrent.py $S $L/concurrent.jsonl
for c in lines diff read pages paste64 paste1024; do step large-$c bench/pc_large.py $S $L/large-$c.jsonl $c; done
step typing bench/pc_typing.py $S $L/typing.jsonl
step resume bench/pc_resume.py $S $L/resume.jsonl
for c in small files history; do step repo-$c bench/pc_repo.py $S $L/repo-$c.jsonl $c; done
step ac-cancel bench/pc_ac.py $S $L/ac-cancel.jsonl cancel
step ac-session bench/pc_ac.py $S $L/ac-session.jsonl session
step ac-idle4 bench/pc_ac.py --rounds 4 $S $L/ac-idle.jsonl idle
step ac-idle bench/pc_ac.py $S $L/ac-idle.jsonl idle
step external bench/pc_edges.py $S $L/external-ac.jsonl external
for n in 1 2 3; do step sustained$n bench/pc_edges.py --rounds $n $S $L/sustained-ac.jsonl sustained; done
step cold bench/pc_cold.py --rounds 10 $S $L/cold.jsonl tazuna claude goose maki dirge pi
step network bench/pc_network.py --rounds 3 $S $L/network.jsonl tazuna claude goose maki dirge pi codex opencode
log DONE
