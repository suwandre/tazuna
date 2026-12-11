#!/usr/bin/env python3
"""Builds bench/realwork/tasks-shapes (2026-12-11): tasks shaped by the kind of work a harness changes, not by the domain
(ROADMAP, the pilot that finds which kinds separate harnesses). Two kinds so far:

- build: a program from a spec in a near-empty repo; hidden acceptance tests decide (Go tests, or a checker script).
- analysis: questions over data files too large to read whole; answers in answers.json, checked against exact values.

Each task is a module in bench/realwork/shapes/ with build() -> Task. Everything is generated from fixed seeds, so the
Mac and the bench VM build the same base commits. Per task this writes:

  ~/bench-repos/shape-<name>     a git repo, one commit with fixed dates (its hash is the task's base)
  tasks-shapes/<name>/           git.json, prompt.txt, meta.json, expected.json (hidden_total), hidden/ (copied over the
                                 agent's tree only after its diff is taken), solution/ (a reference, never shown)

tasks-shapes/ is not committed (.gitignore): it is this script's output, the same on every build, and its hidden tests and
solutions are fragments that only build over the base repos (a Go tool run on them in place finds no module).

  python3 build_shapes.py [name ...]      build all, or the named ones
  python3 build_shapes.py --validate      also: the reference passes every check, the untouched base passes none

Hidden checks print go-test-style JSON lines ({"Test": name, "Action": "pass"|"fail"}); run.py's hidden_score reads them.
Test names must not contain "/" (run.py ignores subtests). The repo is public: only generated or public-domain data.
"""
import importlib, json, os, shutil, subprocess, sys, tempfile
from dataclasses import dataclass, field
from pathlib import Path

HERE = Path(__file__).resolve().parent
OUT = HERE / "tasks-shapes"
REPOS = Path.home() / "bench-repos"
DATE = "2026-12-11T12:00:00+00:00"


@dataclass
class Task:
    name: str
    prompt: str
    files: dict            # base repo: path -> str or bytes
    hidden: dict           # copied over the agent's tree before hidden_cmd: path -> str or bytes
    hidden_cmd: str        # run in the work tree; prints {"Test", "Action"} lines
    total: int             # number of checks (hidden_total)
    meta: dict             # kind, domain, lang, difficulty, split
    solution: dict = field(default_factory=dict)  # a reference: files laid over the base (build), or answers.json (analysis)
    setup: str = "true"


def write_tree(root, files):
    for p, c in files.items():
        f = root / p
        f.parent.mkdir(parents=True, exist_ok=True)
        (f.write_bytes if isinstance(c, bytes) else f.write_text)(c)


def commit_repo(name, files):
    repo = REPOS / f"shape-{name}"
    if repo.exists():
        shutil.rmtree(repo)
    repo.mkdir(parents=True)
    write_tree(repo, files)
    env = {**os.environ, "GIT_AUTHOR_DATE": DATE, "GIT_COMMITTER_DATE": DATE, "GIT_AUTHOR_NAME": "bench", "GIT_AUTHOR_EMAIL": "bench@localhost",
           "GIT_COMMITTER_NAME": "bench", "GIT_COMMITTER_EMAIL": "bench@localhost"}
    run = lambda *a: subprocess.run(["git", *a], cwd=repo, env=env, check=True, capture_output=True, text=True).stdout.strip()
    run("init", "-q", "-b", "main")
    run("add", "-A")
    run("commit", "-qm", "base")
    return repo, run("rev-parse", "HEAD")


def build(mod):
    t: Task = importlib.import_module(f"shapes.{mod}").build()
    repo, base = commit_repo(t.name, t.files)
    d = OUT / t.name
    if d.exists():
        shutil.rmtree(d)
    d.mkdir(parents=True)
    (d / "git.json").write_text(json.dumps({"repo": str(repo), "base": base, "setup": t.setup, "hidden_cmd": t.hidden_cmd, "suite_cmd": "true"}, indent=2) + "\n")
    (d / "prompt.txt").write_text(t.prompt.strip() + "\n")
    (d / "meta.json").write_text(json.dumps({**t.meta, "split": t.meta.get("split", "dev")}, indent=2) + "\n")
    (d / "expected.json").write_text(json.dumps({"hidden_total": t.total}) + "\n")
    write_tree(d / "hidden", t.hidden)
    write_tree(d / "solution", t.solution)
    return t, repo, base


def score(t, repo, base, overlay):
    """Run the hidden checks the way run.py does (base tree, the overlay, then hidden/), outside any jail."""
    with tempfile.TemporaryDirectory(prefix=f"shape-{t.name}-") as w:
        w = Path(w)
        subprocess.run(f"git -C '{repo}' archive {base} | tar -x -C '{w}'", shell=True, check=True)
        write_tree(w, overlay)
        write_tree(w, t.hidden)
        r = subprocess.run(t.hidden_cmd, cwd=w, shell=True, capture_output=True, text=True, timeout=900,
                           env={**os.environ, "GOFLAGS": "-mod=mod", "GOPROXY": "off"})
        final = {}
        for line in r.stdout.splitlines():
            try:
                e = json.loads(line)
            except ValueError:
                continue
            if e.get("Test") and "/" not in e["Test"] and e.get("Action") in ("pass", "fail", "skip"):
                final[e["Test"]] = e["Action"]
        return sum(a == "pass" for a in final.values()), len(final), (r.stdout + r.stderr)[-1500:]


def main():
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    validate = "--validate" in sys.argv
    sys.path.insert(0, str(HERE))
    mods = args or sorted(p.stem for p in (HERE / "shapes").glob("*.py") if not p.stem.startswith("_"))
    bad = 0
    for m in mods:
        t, repo, base = build(m)
        line = f"{t.name}: base {base[:10]}, {t.total} checks"
        if validate:
            ok, n, tail = score(t, repo, base, t.solution)
            zero, n0, _ = score(t, repo, base, {})
            line += f"; reference {ok}/{n}, untouched base {zero}/{n0}"
            if ok != t.total or n != t.total or zero > 0:
                bad += 1
                line += "  <-- FAILS VALIDATION\n" + tail
        print(line, flush=True)
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
