#!/bin/bash
# 2026-11-28: the README's cheap-model round again, for tazuna 0.1.235: DeepSeek V4.1 Flash 1017 at high (DeepSeek's level
# that stands for xhigh) on the Mistral Vibe plan (~/.mistral-vibe-key; the 2026-11-12 round ran on SubRouter), tazuna's
# own loop (tazuna-ownmisv as in the misv rounds; --no-escalate: no Claude use) against OpenCode 2.4.2, OMP 19.2.1 and
# pi 1.7.0 on their own Mistral support (run.py's -misv harnesses), caddy, hugo and k6 x 3 runs, no web, a build cache per
# run, leakscan after. Each harness 2 at a time (8 agents), as in 2026-11-12. The plan pays: tazuna's costs at its API
# prices (TAZUNA_PRICE), the others' from their tokens at the same prices. The judge runs apart (one pool per task, the
# meter read before each call). Start with nohup: session background commands die at 2 hours with their children.
set -u
cd ~/tazuna/bench/realwork || exit 1
export PATH=$HOME/.local/bin:/usr/local/go/bin:$PATH
source ~/.mistral-vibe-key
export HARNESS_BIN=$HOME/bench-homes/tz-v1235/tazuna TAZUNA_PRICE=0.3,0.007,1.2
log() { echo "$(date +%H:%M) $*" >> own-1235.log; }
T=caddy-quoted-braces,hugo-template-return,k6-run-once
M=deepseek-v4-1-flash-1017:high
log "start ($(df -h / | tail -1 | awk '{print $4}') free; $(opencode --version), omp $(omp --version), pi $(pi --version))"
PIDS=""
start() { nohup python3 -u run.py --harness "$1@$M" --tasks $T --runs 3 --workers 2 > "own-1235.$1.out" 2>&1 < /dev/null & PIDS="$PIDS $!"; }
start tazuna-ownmisv-v1235
start opencode-misv-v1235
start omp-misv-v1235
start pi-misv-v1235
# the runs' own pids: a bare `wait` would also wait for anything else this shell started
for p in $PIDS; do wait "$p"; done
n=$(cat own-1235.*.out | grep -cE "v1235@\S+ r[012]: [0-9]+/")
log "runs done: $n of 36"
python3 -I leakscan.py > leakscan-1235.out 2>&1
GOCACHE=$HOME/bench-gocache /usr/local/go/bin/go clean -cache 2>/dev/null
log "OWN-1235-DONE ($(df -h / | tail -1 | awk '{print $4}') free)"
