#!/bin/bash
# Round 0240 (rules: README.md beside this file), on the VM from bench/realwork.  round.sh try | all
set -u
cd ~/tz/bench/realwork || exit 1
export PATH=$HOME/.local/bin:/usr/local/go/bin:$PATH TMPDIR=$HOME/benchtmp
source ~/.bench-token
unset ANTHROPIC_API_KEY CLAUDE_CODE_PROMPT_CACHE_TTL
export DISABLE_AUTOUPDATER=1 HARNESS_BIN=$HOME/.local/bin/tazuna BENCH_JAIL=1 BENCH_TIMEOUT=2700 BENCH_STAMP=1
STOPF=$HOME/tz/bench/STOP-0240; export BENCH_STOP_FILE=$STOPF
A=tazuna-noboss1h-v0240@claude-opus-5-6:low,cc-v0240@claude-opus-5-6:low
spent() { cat results.jsonl results-tasks-shapes.jsonl 2>/dev/null | python3 -I -c "import json,sys;r=[json.loads(l) for l in sys.stdin if l.startswith('{')];print(len(r),'rows',round(sum(x.get('cost') or 0 for x in r),2))"; }
reading() { python3 -I -c "import json;s=json.load(open('../guard.state.json'));print(f\"5h {s.get('five_hour')}% week {s.get('seven_day')}% extra {s.get('extra')}\")" 2>/dev/null || echo "no reading"; }
log() { echo "$(date '+%m-%d %H:%M') $*; $(spent) dollars; $(reading); load $(cut -d' ' -f1 /proc/loadavg); $(df -h / | awk 'END{print $4}') free" >> round.log; }
shapes() { BENCH_SET=tasks-shapes python3 -u run.py --harness "$A" --runs "$1" --workers "$2" ${3:+--tasks $3} >> shapes.out 2>&1 < /dev/null; }
go() { python3 -u run.py --harness "$A" --tasks "$2" --runs "$1" --workers "$3" >> "go-$4.out" 2>&1 < /dev/null; }
rm -f ../PAUSE ../ABORT "$STOPF"
GUARD_PAUSE_AT=95 GUARD_KILL_AT=99 GUARD_WEEK_PAUSE_AT=99 GUARD_WEEK_KILL_AT=100 GUARD_POLL=45 python3 -u ../guard.py >> ../guard.log 2>&1 &
G=$!; trap 'kill $G $W 2>/dev/null' EXIT; W=
until [ -s ../guard.state.json ]; do sleep 3; done
log "start $1: $("$HARNESS_BIN" --version | head -1), claude $(claude --version)"
if [ "$1" = try ]; then shapes 1 2 build-py-sitegen; log "try done"; exit; fi
( while sleep 60; do s=$(spent | awk '{print $3}'); awk "BEGIN{exit !($s >= 40)}" && { touch "$STOPF"; log "stop: 40 dollars reached"; break; }; done ) & W=$!
( while sleep 600; do log running; done ) & W="$W $!"
shapes 3 3 & go 3 caddy-quoted-braces,k6-run-once,prometheus-duration-parens,terraform-import-foreach 2 rest & go 3 hugo-section-slug,hugo-template-return 1 hugo & 
for p in $(jobs -p); do case " $G $W " in *" $p "*) ;; *) wait "$p";; esac; done
log ROUND-END
