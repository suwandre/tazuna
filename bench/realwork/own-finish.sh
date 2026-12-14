#!/bin/bash
# 2026-12-12, the user's option 2: the off level's Go PRs end after the first run of each harness and task (24 of 72;
# at off most runs met the 45-minute limit, and the Claude grid waits for an idle Mac). run.py hands out every r0 job
# before any r1, 6 at once: once 18 of the 24 r0 runs are over, the other 6 have started, and ../ABORT keeps any r1
# from starting (the running ones finish). When the own-loop round has ended, the Claude grid starts (it clears ABORT).
cd "$(dirname "$0")" || exit 1
log() { echo "$(date '+%m-%d %H:%M') $*" >> ownloop-round.log; }
over() { python3 -I - <<'PY'
import json
arms = ("tazuna-ownqwc-v046", "pi-qwc", "omp-qwc", "opencode-qwc")
GO = ("caddy-quoted-braces","hugo-section-slug","hugo-template-return","k6-run-once","prometheus-duration-parens","terraform-import-foreach")
ok = sum(1 for l in open("results.jsonl") if any(json.loads(l)["harness"] == a + "@deepseek-v4.1-flash-1017:off" for a in arms))
err = sum(1 for l in open("ownloop-round.off.out") if "ERROR" in l and any(t in l for t in GO))
print(ok + err)
PY
}
until [ "$(over)" -ge 18 ]; do sleep 3; done
touch ../ABORT
log "option 2: 18 of 24 first runs over, the last 6 running: ABORT, no second or third runs at off on the Go PRs"
while pgrep -f "ownloop-round.sh" >/dev/null; do sleep 30; done
log "own-loop round over; starting the Claude grid"
nohup ./claude-grid.sh > claude-grid.launch.err 2>&1 &
