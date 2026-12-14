#!/usr/bin/env python3
"""2026-12-13: what the warm Go build cache (run.py warm_gocache) saves. Per task: build the warm cache once (timed), then
in a fresh work tree compile the hidden tests' packages (`go test -count=1 -run '^$' PKGS`) twice, on an empty cache and
on a clone of the warm one, and print both times. Local only, no model calls.

  python3 measure_warm.py TASK [TASK ...]
"""
import json, os, re, subprocess, sys, tempfile, time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import run  # noqa: E402


def compile_time(task, cache_from):
    g = json.loads((task / "git.json").read_text())
    pkgs = " ".join(p for p in re.findall(r"\s(\./\S+)", g["hidden_cmd"]))
    with tempfile.TemporaryDirectory(prefix="mw-") as w, tempfile.TemporaryDirectory(prefix="gocache-") as c:
        w = Path(w)
        run._TL.gocache = c
        if cache_from:
            subprocess.run(["cp", "-c", "-R", f"{cache_from}/.", c], check=True)
        run.setup_workdir(task, w)
        env = {**os.environ, **run.cur_go_env()}
        env.pop("BENCH_JAIL", None)
        t0 = time.time()
        r = subprocess.run(f"go test -count=1 -run '^$' {pkgs}", cwd=w, shell=True, env=env, capture_output=True, text=True, timeout=2400)
        return time.time() - t0, r.returncode, pkgs


for name in sys.argv[1:]:
    task = run.TASKS / name
    run._TL.gomod = run.BENCH_HOMES / "gomod" / name
    g = json.loads((task / "git.json").read_text())
    run._TL.gowork = subprocess.run(["git", "-C", run.repo_path(g["repo"]), "cat-file", "-e", f"{g['base']}:go.work"], capture_output=True).returncode == 0
    t0 = time.time()
    warm = run.warm_gocache(task)
    built = time.time() - t0
    cold, rc1, pkgs = compile_time(task, None)
    hot, rc2, _ = compile_time(task, warm)
    print(f"{name}: warm cache built in {built:.0f}s; compiling {pkgs}: cold {cold:.0f}s (rc {rc1}), warm {hot:.0f}s (rc {rc2}), "
          f"{(1 - hot / cold) * 100:.0f}% less", flush=True)
