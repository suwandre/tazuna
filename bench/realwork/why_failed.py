#!/usr/bin/env python3
"""2026-12-13: why a run lost hidden tests. Rebuilds the run's tree from its saved diff (the task's base plus the diff),
then runs the grading as run.py does (hidden tests over the tree, then the repo's suite) and prints what failed: the
failing test names, and for a package that did not build, the compiler's first errors. Local only, no model calls.

  python3 why_failed.py TASK LABEL RUN [RUN ...]      e.g. why_failed.py caddy-quoted-braces cc-v046@claude-sonnet-5-5:low 0
"""
import json, os, re, shutil, subprocess, sys, tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import run  # noqa: E402


def failures(out):
    """Failing tests and build errors from `go test -json` output (or plain output)."""
    fails, builds = [], []
    for line in out.splitlines():
        try:
            e = json.loads(line)
        except ValueError:
            if re.search(r"\.go:\d+:\d+: ", line) or line.startswith("FAIL") and "[build failed]" in line:
                builds.append(line.strip())
            continue
        if e.get("Action") == "fail" and e.get("Test") and "/" not in e["Test"]:
            fails.append(e["Test"])
        if e.get("Action") == "output" and re.search(r"\.go:\d+:\d+: |build failed|setup failed", e.get("Output", "")):
            builds.append(e["Output"].strip())
    return sorted(set(fails)), list(dict.fromkeys(builds))[:6]


def one(task_name, label, i):
    task = run.TASKS / task_name
    diff = run.RUNS / task_name / f"{run.fname(label)}-r{i}.diff"
    g = json.loads((task / "git.json").read_text())
    with tempfile.TemporaryDirectory(prefix="why-") as d:
        w = Path(d)
        run.setup_workdir(task, w)
        if diff.read_text().strip():
            r = subprocess.run(["git", "apply", "--whitespace=nowarn", str(diff)], cwd=w, capture_output=True, text=True)
            if r.returncode:
                return f"diff does not apply: {r.stderr[:200]}"
        hidden = task / "hidden"
        for pkg in {f.parent.relative_to(hidden) for f in hidden.rglob("*_test.go")}:  # as hidden_score: the agent's new test files go
            for t in (w / pkg).glob("*_test.go"):
                rel = str(t.relative_to(w))
                if subprocess.run(["git", "cat-file", "-e", f"bench-start:{rel}"], cwd=w, capture_output=True).returncode == 0:
                    subprocess.run(["git", "checkout", "bench-start", "--", rel], cwd=w, capture_output=True)
                else:
                    t.unlink()
        for f in (p for p in hidden.rglob("*") if p.is_file()):
            dst = w / f.relative_to(hidden)
            dst.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy(f, dst)
        env = {**os.environ, **run.cur_go_env()}
        h = subprocess.run(g["hidden_cmd"], cwd=w, shell=True, capture_output=True, text=True, timeout=900, env=env)
        s = subprocess.run(g["suite_cmd"] + " -json" if "go test" in g["suite_cmd"] else g["suite_cmd"], cwd=w, shell=True,
                           capture_output=True, text=True, timeout=1200, env=env)
        hf, hb = failures(h.stdout + h.stderr)
        sf, sb = failures(s.stdout + s.stderr)
        return (f"hidden failed: {hf or 'none'}" + (f"\n      hidden build: {hb}" if hb else "") +
                f"\n    suite rc={s.returncode} failed: {sf[:8] or 'none'}" + (f"\n      suite build: {sb}" if sb else ""))


if __name__ == "__main__":
    task_name, label, runs = sys.argv[1], sys.argv[2], sys.argv[3:]
    run._TL.gomod = run.BENCH_HOMES / "gomod" / task_name  # the task's own module cache, as run.py uses
    g0 = json.loads((run.TASKS / task_name / "git.json").read_text())  # workspace mode as run.py decides it (prometheus's go.work)
    run._TL.gowork = subprocess.run(["git", "-C", run.repo_path(g0["repo"]), "cat-file", "-e", f"{g0['base']}:go.work"], capture_output=True).returncode == 0
    for i in runs:
        print(f"  {label.split('@')[0]} r{i}: {one(task_name, label, int(i))}", flush=True)
