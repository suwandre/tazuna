#!/usr/bin/env python3
"""Every task once with tazuna and once with pi, one after the other on the same machine; run it on the VM, with meter.py up.

    grid.py TASKS.txt --out ~/ranking --calls ~/log/calls.jsonl --binary ~/bin/tazuna [--slots 5] [--model glm-5.3-flash] [--price IN,CACHED,OUT]

TASKS.txt: one "terminal-bench-2.1/NAME" or "deep-swe/NAME" a line, the longest first; "NAME pi" runs it with that agent alone. A trial that broke before its agent or its
grader ran is run once more; one that is done is not run again, so a stopped grid goes on where it was. A task's image goes
when both are done (DeepSWE's are 4 GB each). Stops starting tasks once the meter says the budget is used up."""
import argparse, json, os, subprocess, threading, time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent
HOME = Path.home()
ap = argparse.ArgumentParser()
ap.add_argument("tasks"), ap.add_argument("--out", required=True), ap.add_argument("--calls", required=True), ap.add_argument("--binary", required=True)
ap.add_argument("--slots", type=int, default=5), ap.add_argument("--model", default="glm-5.3-flash"), ap.add_argument("--effort", default="low")
ap.add_argument("--meter", default="http://172.17.0.1:8800/mortera.cloud/v1"), ap.add_argument("--price", default="0.014,0.00276,0.0466")
ap.add_argument("--agents", default="tazuna,pi")
ap.add_argument("--longer", type=float, default=1.0, help="Terminal-Bench's time limits times this, for a slow route: rank.py --calls then takes the route's waits off each trial's time and holds it to the task's own limit")
A = ap.parse_args()
OUT = Path(A.out).expanduser()
WHERE = {"terminal-bench-2.1": HOME / "tb21/tasks", "deep-swe": HOME / "deepswe/tasks"}
AGENTS = {
    "tazuna": {"name": "tazuna_agent:Tazuna", "model_name": A.model, "kwargs": {
        "binary": A.binary, "effort": A.effort, "meter": A.meter, "price": A.price, "context_window": 1_000_000}},
    "pi": {"name": "pi_agent:ControlPi", "model_name": f"control/{A.model}", "kwargs": {"thinking": A.effort, "meter": A.meter}},
}
AGENTS = {a: AGENTS[a] for a in A.agents.split(",")}
LOCK = threading.Lock()


def say(text):
    with LOCK:
        print(time.strftime("%H:%M:%S"), text, flush=True)


def broke():
    """The budget is used up: the meter answers 402 from here on."""
    try:
        return '"status": 402' in subprocess.run(["tail", "-n", "50", A.calls], capture_output=True, text=True).stdout
    except OSError:
        return False


def verdict(job):
    """What a trial came to: (scored, words)."""
    for f in (OUT / job).glob("*__*/result.json"):
        r = json.loads(f.read_text())
        reward = ((r.get("verifier_result") or {}).get("rewards") or {}).get("reward")
        error = (r.get("exception_info") or {}).get("exception_type")
        ran = bool((r.get("agent_execution") or {}).get("started_at"))
        return reward is not None and ran, f"reward {reward} {error or ''}".strip()
    return False, "no result"


def trial(bench, task, agent):
    name = f"{task}--{agent}"
    for job in (name, name + "--again"):
        done, words = verdict(job)
        if done or broke():
            return words
        cfg = {"job_name": job, "jobs_dir": str(OUT), "agent_setup_timeout_multiplier": 3.0, "environment_build_timeout_multiplier": 3.0,
               "agent_timeout_multiplier": A.longer if bench != "deep-swe" else 1.0, "n_concurrent_trials": 1, "quiet": True, "agents": [dict(AGENTS[agent], **({"extra_allowed_hosts": ["172.17.0.1"]} if bench == "deep-swe" else {}))],
               "tasks": [{"path": str(WHERE[bench] / task)}]}
        f = OUT / "configs" / f"{job}.json"
        f.write_text(json.dumps(cfg))
        with open(OUT / "logs" / job, "w") as log:
            subprocess.run([str(HOME / "venv/bin/harbor"), "run", "-y", "-c", str(f)], stdout=log, stderr=subprocess.STDOUT, env={**os.environ, "PYTHONPATH": str(HERE)})
        done, words = verdict(job)
        if done:
            return words
    return words + ", twice"


def both(line):
    line, *only = line.split()
    bench, task = line.split("/")
    if broke():
        return say(f"{task}: not started, the budget is used up")
    t0, got = time.time(), {a: trial(bench, task, a) for a in only or AGENTS}
    say(f"{task}: " + ", ".join(f"{a} {w}" for a, w in got.items()) + f", {(time.time() - t0) / 60:.0f} min")
    image = next((l.split('"')[1] for l in (WHERE[bench] / task / "task.toml").read_text().splitlines() if l.startswith("docker_image")), None)
    if image:
        subprocess.run(["docker", "rmi", image], capture_output=True)


for d in ("configs", "logs"):
    (OUT / d).mkdir(parents=True, exist_ok=True)
lines = [l.strip() for l in open(A.tasks) if l.strip()]
say(f"{len(lines)} tasks, {A.slots} at once")
with ThreadPoolExecutor(A.slots) as p:
    list(p.map(both, lines))
say("grid done")
