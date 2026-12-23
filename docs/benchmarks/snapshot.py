"""Refresh the data in tazuna-0424.html from the published trials. No benchmark runs."""

import json
import statistics
import subprocess
from decimal import Decimal
from pathlib import Path


HERE = Path(__file__).resolve().parent
REVISION = "91a2a0ea6ad50366aa9a67d82f1aa4cacf904a44"
NAMES = {
    "tazuna": "Tazuna",
    "tazuna-claude": "Tazuna via Claude",
    "claude": "Claude Code",
    "codex": "Codex",
    "opencode": "OpenCode",
    "pi": "pi",
    "omp": "OMP",
    "freehand": "Freehand",
    "maki": "Maki",
    "dirge": "Dirge",
    "goose": "Goose",
}

LOOPS = {
    "tazuna-ownqwc-v0424": "tazuna",
    "omp-qwc": "omp",
    "opencode-qwc": "opencode",
    "pi-qwc": "pi",
    "freehand-qwc": "freehand",
}


def at_end(row):
    """Memory when the session's last turn is done. Not `peak_mib`: in these rows that is the launch's peak
    (pc_screen.startup stops sampling at the first input), which this report showed as the session's until 2026-12-23."""
    return row["checkpoints"][-1]["footprint_mib"]


def rows(path):
    raw = subprocess.check_output(["git", "show", f"{REVISION}:{path}"], cwd=HERE)
    return list(map(json.loads, raw.splitlines()))


def collect(system):
    metrics = {}
    idle = "ac-idle-2" if system == "mac" else "ac-idle"
    parallel = "concurrent" if system == "mac" else "concurrent-2"

    def add(key, label, unit, note, file, field, n, **filters):
        path = f"bench/realwork/pc-0424-{system}/{file}.jsonl"
        groups = {}
        for row in rows(path):
            if row.get("error") or row.get("stream_error") or row["setup"] not in NAMES:
                continue
            if not all(row[k] == v for k, v in filters.items()):
                continue
            groups.setdefault(row["setup"], []).append(field(row) if callable(field) else row[field])
        # Only compare complete sets of matching trials, never substitute missing cells.
        values = {k: statistics.median(v) for k, v in groups.items() if len(v) == n}
        assert "tazuna" in values and "claude" in values and min(values.values()) > 0
        metrics[key] = dict(label=label, unit=unit, note=note, path=path, n=n, values=values)

    footprint = "Physical footprint" if system == "mac" else "Anonymous plus shared memory"
    add("idle", "Idle memory", "MiB", f"{footprint} over 30 seconds with an empty prompt.",
        idle, "footprint_mib", 10)
    add("warm", "Warm startup", "ms", "Launch to first input sent, with the file cache warm. Input echo verified.",
        "startup", "sent_ms", 20)
    add("cold", "Cold startup", "ms", "Launch to first input sent after evicting CLI files from cache. Input echo verified.",
        "cold", "sent_ms", 20)
    add("echo", "First visible input", "ms", "Warm launch to the first typed marker appearing on screen.",
        "startup", "ready_ms", 20)
    add("launch", "Startup peak memory", "MiB", "Peak sampled resident memory at warm launch, including shared pages.",
        "startup", "peak_mib", 20)
    add("idleCPU", "Idle CPU time", "ms", "Process tree CPU time over 30 seconds at an empty prompt.",
        idle, "idle_cpu_ms", 10)
    for count in (1, 3, 5, 10):
        label = "1 session" if count == 1 else f"{count} parallel sessions"
        add(f"p{count}", label, "MiB", "Peak combined RSS during the concurrent test. Freehand buffered its output.",
            parallel, "sampled_peak_mib", 3, count=count)
    for read, prefix, task in [(False, "reply", "One reply"), (True, "read", "File read")]:
        note = "One simulated reply in 101 chunks " + ("with a file read." if read else "without tools.")
        add(prefix, f"{task} · peak memory", "MiB", "Peak sampled RSS. " + note, "work", "peak_mib", 3, read=read)
        add(prefix + "CPU", f"{task} · CPU time", "ms", "Process tree CPU time. " + note, "work", "cpu_ms", 3, read=read)
    add("turns", "After 100 turns · memory", "MiB", f"{footprint} at the end of a scripted 100-turn session.",
        "session", at_end, 3)
    add("steady", "After 10 minutes · memory", "MiB", f"{footprint} after a reply every 10 seconds and a file read every fifth turn.",
        "sustained-ac", at_end, 3)
    add("steadyCPU", "10 minutes · CPU time", "ms", "Process tree CPU time with a reply every 10 seconds and a file read every fifth turn.",
        "sustained-ac", "cpu_ms", 3)
    return metrics


def tasks(suite):
    """Join hidden checks and blind Astra scores for the matched DeepSeek arms only."""
    folder = "bench/realwork/round-0424"
    model = "deepseek-v4.1-flash-1214"
    trials = [r for r in rows(f"{folder}/results-{suite}.jsonl") if r["model"] == model]
    names = sorted({r["task"] for r in trials})
    assert len(names) == {"go": 6, "shapes": 8}[suite]
    result = {}
    for effort in ("high", "low"):
        judges = rows(f"{folder}/judge.own1214-{suite}-{effort}.astra.jsonl")
        scores = {(r["harness"], r["task"], r["run"]): r["overall"] for r in judges}
        assert len(scores) == len(judges) == len(names) * 3 * len(LOOPS)
        for prefix, key in LOOPS.items():
            arm = f"{prefix}@{model}:{effort}"
            matched = [r for r in trials if r["harness"] == arm]
            assert len(matched) == len(names) * 3
            for task in ["all", *names]:
                group = [r for r in matched if task == "all" or r["task"] == task]
                if task != "all":
                    assert {r["run"] for r in group} == {0, 1, 2}
                values = [scores[arm, r["task"], r["run"]] for r in group]
                result.setdefault(task, {}).setdefault(key, {})[effort] = {
                    "score": round(statistics.mean(values), 2),
                    "passed": sum(r["passed"] for r in group),
                    "total": sum(r["total"] for r in group),
                }
    return result


def score_cost(suite):
    """Compare only identical task/run sets on the same Claude model and effort."""
    folder = "bench/realwork/round-0424"
    trials = rows(f"{folder}/results-{suite}.jsonl")
    arms = {"tazuna": "tazuna-noboss-v0424", "claude": "cc-v0424"}
    comparisons = []
    for model, effort in [("opus", "high"), ("opus", "medium"), ("opus", "low"), ("sonnet", "high")]:
        # The Go round stopped after two Opus High runs for Tazuna and three for Claude Code.
        if suite == "go" and (model, effort) == ("opus", "high"):
            continue
        judges = rows(f"{folder}/judge.grid0424-{suite}-{model}-{effort}.astra.jsonl")
        count = 24 if suite == "shapes" else (6 if model == "sonnet" else 18)
        pairs = {}
        totals = {}
        entry = dict(model=model.title(), effort=effort.title(), runs=count)
        for key, prefix in arms.items():
            arm = f"{prefix}@claude-{model}-5-5:{effort}"
            group = [r for r in trials if r["harness"] == arm]
            ratings = [r for r in judges if r["harness"] == arm]
            pairs[key] = {(r["task"], r["run"]) for r in group}
            assert len(group) == len(ratings) == len(pairs[key]) == count
            assert pairs[key] == {(r["task"], r["run"]) for r in ratings}
            assert all(r["cost"] > 0 for r in group)
            totals[key] = sum(Decimal(str(r["cost"])) for r in group)
            score = statistics.mean(r["overall"] for r in ratings)
            entry[key] = dict(score=f"{score:.2f}", cost=f"{totals[key]:.2f}")
        assert pairs["tazuna"] == pairs["claude"]
        entry["tasks"] = len({task for task, _ in pairs["tazuna"]})
        ratio = totals["tazuna"] / totals["claude"]
        entry.update(relativeCost=float(ratio), savings=round(100 * (1 - ratio)))
        comparisons.append(entry)
    return comparisons


def embed_snapshot(html, data):
    """Replace only the pinned data, leaving the offline report and its assets intact."""
    start = '<script id="snapshot">'
    end = "</script>"
    before, content = html.split(start)
    _, after = content.split(end, 1)
    payload = json.dumps(data, indent=2).replace("<", r"\u003c")
    return f"{before}{start}\n// Generated by snapshot.py\nconst PC = {payload};\n  {end}{after}"


if __name__ == "__main__":
    data = dict(revision=REVISION, names=NAMES, mac=collect("mac"), linux=collect("linux"),
                tasks={suite: tasks(suite) for suite in ("shapes", "go")},
                costs={suite: score_cost(suite) for suite in ("shapes", "go")})
    report = HERE / "tazuna-0424.html"
    report.write_text(embed_snapshot(report.read_text(encoding="utf-8"), data), encoding="utf-8", newline="\n")
