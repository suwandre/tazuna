#!/usr/bin/env python3
"""2026-11-28: what each harness of the own-loop round sends Mistral at each level (off, high, max), one tiny task each.
2026-12-12: SMOKE_ROUTE=qwc for Qwen Cloud's Token Plan (harnesses pi-qwc, omp-qwc, opencode-qwc, freehand-qwc,
tazuna-ownqwc; its model id deepseek-v4.1-flash-1017).
OpenCode, OMP and pi run through run.py's own -misv code path (relay, logged by BENCH_RELAY_LOG); tazuna (which calls
api.mistral.ai itself in the round) through the same relay for this check only. Prints the logged effort fields per call
and the reply's reasoning (thinking blocks / reasoning tokens) per run. No key is printed: the harnesses hold a dummy."""
import json, os, subprocess, sys, tempfile, time
from pathlib import Path
HERE = Path(__file__).resolve().parent
LOG = Path(sys.argv[1])
os.environ["BENCH_RELAY_LOG"] = str(LOG)
sys.path.insert(0, str(HERE))
import run  # noqa: E402

QWC = os.environ.get("SMOKE_ROUTE") == "qwc"
M = "deepseek-v4.1-flash-1017" if QWC else "deepseek-v4-1-flash-1017"
PROMPT = ("Do not use any tools and do not change any files. A train leaves at 9:47 and arrives at 13:18. "
          "How many minutes is the trip? Reply with the number only.")
levels = sys.argv[2].split(",") if len(sys.argv) > 2 else ["off", "high", "max"]
harnesses = sys.argv[3].split(",") if len(sys.argv) > 3 else ([f"{h}-qwc" for h in ("pi", "omp", "opencode", "freehand")] + ["tazuna-ownqwc"] if QWC
             else ["pi-misv", "omp-misv", "opencode-misv", "tazuna-ownmisv"])


def reasoning_seen(text):
    """Thinking in a harness's JSON events: pi/OMP thinking blocks, OpenCode's reasoning tokens."""
    n = 0
    for line in text.splitlines():
        try:
            e = json.loads(line)
        except ValueError:
            continue
        m = e.get("message") or {}
        if e.get("type") == "message_end" and m.get("role") == "assistant":
            n += sum(len(c.get("thinking", "")) for c in m.get("content", []) if isinstance(c, dict) and c.get("type") == "thinking")
        if e.get("type") == "step_finish":
            n += ((e.get("part") or {}).get("tokens") or {}).get("reasoning", 0)
    return n


for lv in levels:
    for hb in harnesses:
        h = f"{hb}-v9999@{M}:{lv}"
        w = Path(tempfile.mkdtemp(prefix=f"rw-smoke-{hb}-{lv}-"))
        subprocess.run(["git", "init", "-q"], cwd=w)
        (w / "README.md").write_text("smoke\n")
        mark = LOG.stat().st_size if LOG.exists() else 0
        t0 = time.time()
        try:
            if hb in ("tazuna-ownmisv", "tazuna-ownqwc"):
                url = (run.relay("https://token-plan.maas.qwencloudapi.com", os.environ["QWENCLOUD_TOKEN_PLAN_API_KEY"]) + "/compatible-mode/v1" if QWC
                       else run.relay("https://api.mistral.ai", os.environ["MISTRAL_VIBE_API_KEY"]) + "/v1")
                pf = w.parent / (w.name + ".prompt")
                pf.write_text(PROMPT)
                env = {"PATH": os.environ["PATH"], "HOME": str(w), "RELAY_DUMMY": "relay", "TAZUNA_PRICE": "0,0,0" if QWC else "0.3,0.007,1.2"}
                r = subprocess.run([os.environ["HARNESS_BIN"], "--run", str(pf), "--model", M, "--effort", lv, "--data", "any",
                                    "--provider", url, "--key-env", "RELAY_DUMMY", "--no-escalate"], cwd=w, env=env,
                                   capture_output=True, text=True, timeout=600)
                d = json.loads(r.stdout.strip().splitlines()[-1])
                u = d.get("usage") or {}
                res = f"answer={str(d.get('result'))[:30]!r} out={u.get('output_tokens')} usage_keys={sorted(u)} err={r.stderr.strip()[-200:]!r}"
            else:
                out = run.HARNESSES[hb](h, w, PROMPT)
                tr = (run.BENCH_HOMES / hb / "transcripts" / f"{w.name}.jsonl")
                seen = reasoning_seen(tr.read_text()) if tr.exists() else "?"
                tr.unlink(missing_ok=True)
                res = f"answer={out['final'][:30]!r} out={out['out']} thinking={seen}"
        except Exception as x:  # noqa: BLE001
            res = f"FAILED {str(x)[:300]}"
        calls = []
        if LOG.exists():
            with open(LOG) as f:
                f.seek(mark)
                for line in f:
                    c = json.loads(line)
                    calls.append({k: v for k, v in c.items() if k not in ("t", "bytes", "msgs", "tools", "stream_options")})
        print(f"{lv:5} {hb:15} {time.time() - t0:5.0f}s {res}")
        for c in calls:
            print("      call", json.dumps(c))
        sys.stdout.flush()
