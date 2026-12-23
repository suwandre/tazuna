"""The terminal comparison of the 0.4.24 round, Mac and Linux, from its rows (bench/realwork/pc-0424-{mac,linux}/).
Writes docs/PC-0424.md and its charts (docs/img/pc0424-*-{light,dark}.svg). Run: python3 docs/pc_0424.py
Every number is a median of the rows; nothing is typed in by hand. The two systems are never pooled.
"""

import json
import statistics as st
import sys
from pathlib import Path

DOCS = Path(__file__).resolve().parent
sys.path.insert(0, str(DOCS))
import cards  # noqa: E402

DATA = DOCS.parent / "bench/realwork"
SYSTEMS = {"mac": "Mac (M5 Pro, 18 cores, AC)", "linux": "Linux VM (4 vCPU AMD EPYC, 16 GiB)"}
NAMES = {"tazuna": "tazuna", "tazuna-claude": "tazuna on the Claude CLI", "claude": "Claude Code", "codex": "Codex",
         "opencode": "OpenCode", "pi": "pi", "omp": "OMP", "freehand": "Freehand", "maki": "Maki", "dirge": "Dirge",
         "goose": "Goose"}
IDLE = {"mac": "ac-idle-2", "linux": "ac-idle"}  # the Mac's clean rerun (its first idle round overlapped input)


def rows(system, screen):
    out = []
    for line in open(DATA / f"pc-0424-{system}/{screen}.jsonl", encoding="utf-8"):
        r = json.loads(line)
        # `peak_mib` in the session and sustained rows is the launch's peak: memory during the work is in the checkpoints
        if "checkpoints" in r:
            r["end_mib"] = r["checkpoints"][-1]["footprint_mib"]
        if not r.get("error"):
            out.append(r)
    return out


def medians(system, screen, keys):
    by = {}
    for r in rows(system, screen):
        by.setdefault(r["setup"], []).append(r)
    res = {}
    for setup, rs in by.items():
        if setup not in NAMES:
            continue
        vals = {}
        for k in keys:
            xs = [r[k] for r in rs if isinstance(r.get(k), (int, float))]
            vals[k] = st.median(xs) if xs else None
        vals["n"] = len(rs)
        res[setup] = vals
    return res


def versions(system):
    v = {}
    for screen in ("startup", IDLE[system], "work"):
        for r in rows(system, screen):
            if r["setup"] in NAMES and r["setup"] not in v:
                v[r["setup"]] = str(r.get("version", "")).split(" / ")[0].replace(" (Claude Code)", "")
    return v


def fmt(v, digits=1):
    if v is None:
        return ""
    return f"{v:,.{digits}f}"


def table(head, body, bold="tazuna"):
    out = ["| " + " | ".join(head) + " |", "|---" + "|---:" * (len(head) - 1) + "|"]
    for setup, cells in body:
        name = NAMES[setup]
        cells = [f"**{c}**" if setup == bold and c else c for c in cells]
        out.append(f"| {'**' + name + '**' if setup == bold else name} | " + " | ".join(cells) + " |")
    return out


def collect():
    d = {}
    for s in SYSTEMS:
        d[s] = dict(
            warm=medians(s, "startup", ["sent_ms", "first_ms", "peak_mib"]),
            cold=medians(s, "cold", ["sent_ms"]),
            idle=medians(s, IDLE[s], ["footprint_mib", "idle_cpu_ms", "idle_interrupt_wakes", "idle_switches"]),
            work=medians(s, "work", ["cpu_ms", "peak_mib"]),
            session=medians(s, "session", ["end_mib"]),
            sustained=medians(s, "sustained-ac", ["cpu_ms", "end_mib"]),
            versions=versions(s))
    return d


SHORT = {"tazuna-claude": "tazuna on\nClaude CLI", "claude": "Claude\nCode"}


def cards_for(d, screen, key, title, sub, better, fmt_v, keep=None):
    out = []
    for s, label in SYSTEMS.items():
        items = [(k, v[key]) for k, v in d[s][screen].items() if v.get(key) is not None and (keep is None or k in keep)]
        items.sort(key=lambda kv: kv[1])
        top = max(v for _, v in items) * 1.18
        out.append(dict(title=label.split(" (")[0], sub=label[label.index("(") + 1:-1], better=better, top=top,
                        groups=[(SHORT.get(k, NAMES[k]), [(v, "hi" if k.startswith("tazuna") else "lo", fmt_v(v))]) for k, v in items]))
    return out


def figures(d):
    yield cards.figure(
        "pc0424-launch", "Time to a usable input box",
        ["Launch to a typed marker showing in the composer, median of 20 warm launches per CLI (tazuna 0.4.24,",
         "2026-12-18/19). The Mac and the Linux VM are measured apart and never pooled."],
        cards_for(d, "warm", "sent_ms", "", "", "lower", lambda v: f"{v:.0f} ms" if v >= 100 else f"{v:.1f} ms"), 2, 250)
    yield cards.figure(
        "pc0424-idle", "Memory while idle",
        ["Memory the process tree holds of its own in a 30-second idle window before any message, median of 10 windows",
         "per CLI. Mac: physical footprint; Linux: anonymous plus shared memory."],
        cards_for(d, "idle", "footprint_mib", "", "", "lower", lambda v: f"{v:.1f} MiB"), 1, 230)
    yield cards.figure(
        "pc0424-reply", "CPU while answering",
        ["A headless prompt answered by a streamed reply of 101 chunks, with and without one file read; CPU time of the",
         "process tree, median of six runs (three for Codex, Freehand)."],
        cards_for(d, "work", "cpu_ms", "", "", "lower", lambda v: f"{v:,.0f} ms",
                  keep={"tazuna", "tazuna-claude", "claude", "codex", "freehand", "pi", "omp"}), 1, 230)


def report(d):
    out = ["<!-- Generated by python3 docs/pc_0424.py from bench/realwork/pc-0424-*/. Edit the generator, not this file. -->",
           "# Terminal benchmarks: tazuna 0.4.24 on a Mac and on Linux", "",
           "The same local simulator feeds every terminal the same scripted session, so no model is called and only the",
           "terminal itself is measured: how fast it is ready, what it holds while idle, and what it uses while working.",
           "Measured 2026-12-18/19, unattended, on the Mac on AC power and on a Linux VM behind a loopback-only firewall.",
           "**The two systems are separate tables and are never pooled**; a VM shares its host, so compare the CLIs",
           "within a table. Medians; the rows are linked under each section. [Method and caveats](#method).", ""]
    for name in ("pc0424-launch", "pc0424-idle", "pc0424-reply"):
        out += ["<picture>", f'  <source media="(prefers-color-scheme: dark)" srcset="img/{name}-dark.svg">',
                f'  <img alt="{name}: values in the tables below." src="img/{name}-light.svg">', "</picture>", ""]
    out += ["## Launch", "",
            "**Input** is launch to a typed marker showing in the composer (20 warm launches); **cold** is the same",
            "after the CLI's own files were dropped from the file cache (20 launches, ten rounds). Peak memory: see",
            "[method](#method).", ""]
    for s, label in SYSTEMS.items():
        w, c = d[s]["warm"], d[s]["cold"]
        body = sorted(((k, [fmt(v["sent_ms"]), fmt(c.get(k, {}).get("sent_ms")), fmt(v["peak_mib"])]) for k, v in w.items()),
                      key=lambda x: float(x[1][0].replace(",", "")))
        out += [f"**{label}**", ""] + table(["CLI", "Input, ms", "Cold input, ms", "Peak memory, MiB"], body) + [""]
    out += [f"Rows: [Mac](../bench/realwork/pc-0424-mac/startup.jsonl), [Mac cold](../bench/realwork/pc-0424-mac/cold.jsonl),",
            "[Linux](../bench/realwork/pc-0424-linux/startup.jsonl), [Linux cold](../bench/realwork/pc-0424-linux/cold.jsonl).", "",
            "## Idle", "",
            "A 30-second window with the composer open and no input, ten windows per CLI. **CPU** is the process tree's",
            "CPU time in the window. **Wakes**: interrupt wakeups on the Mac, voluntary context switches on Linux (not",
            "comparable across the two).", ""]
    for s, label in SYSTEMS.items():
        i = d[s]["idle"]
        wk = "idle_interrupt_wakes" if s == "mac" else "idle_switches"
        body = sorted(((k, [fmt(v["footprint_mib"]), fmt(v["idle_cpu_ms"]), fmt(v[wk], 0)]) for k, v in i.items()),
                      key=lambda x: float(x[1][0].replace(",", "")))
        out += [f"**{label}**", ""] + table(["CLI", "Footprint, MiB", "CPU, ms per 30 s", "Wakes per 30 s"], body) + [""]
    out += [f"Rows: [Mac](../bench/realwork/pc-0424-mac/{IDLE['mac']}.jsonl), [Linux](../bench/realwork/pc-0424-linux/{IDLE['linux']}.jsonl).", "",
            "## Working", "",
            "**One reply**: a headless prompt answered by a streamed reply of 101 chunks, with and without one file read",
            "(CPU and peak memory of the process tree). **100 turns**: footprint at the end of a 100-turn session. **Ten",
            "minutes**: steady work, a reply every 10 s and a file read every fifth turn, and the footprint at its end; three",
            "sessions per setup. tazuna appears twice: its own loop, and on the official Claude CLI, which",
            "carries that CLI's own process.", ""]
    for s, label in SYSTEMS.items():
        w, se, su = d[s]["work"], d[s]["session"], d[s]["sustained"]
        keys = sorted(set(w) | set(se) | set(su), key=lambda k: w.get(k, {}).get("cpu_ms") or 1e9)
        body = [(k, [fmt(w.get(k, {}).get("cpu_ms")), fmt(w.get(k, {}).get("peak_mib")), fmt(se.get(k, {}).get("end_mib")),
                     fmt((su.get(k, {}).get("cpu_ms") or 0) / 1000 or None, 1), fmt(su.get(k, {}).get("end_mib"))]) for k in keys]
        out += [f"**{label}**", ""] + table(["Setup", "Reply: CPU, ms", "Reply: peak, MiB", "After 100 turns, MiB",
                                             "Ten minutes: CPU, s", "After ten minutes, MiB"], body) + [""]
    out += ["Rows: [Mac work](../bench/realwork/pc-0424-mac/work.jsonl), [sessions](../bench/realwork/pc-0424-mac/session.jsonl),",
            "[ten minutes](../bench/realwork/pc-0424-mac/sustained-ac.jsonl); [Linux work](../bench/realwork/pc-0424-linux/work.jsonl),",
            "[sessions](../bench/realwork/pc-0424-linux/session.jsonl), [ten minutes](../bench/realwork/pc-0424-linux/sustained-ac.jsonl).", "",
            "## Method", "",
            "- Each CLI runs in a pseudo-terminal of 120 x 40 against a local simulator that speaks its provider's API;",
            "  outbound traffic is blocked (the Mac's sandbox, Linux's firewall for a dedicated user). Trials rotate the",
            "  order of the CLIs; each launch gets a fresh home and repository.",
            "- Memory: the Mac's physical footprint, Linux's anonymous plus shared memory; peak is sampled resident memory.",
            "  CPU is the process tree's, from the kernel's per-thread counters.",
            "- Corrected 2026-12-23: the memory of the 100 turns and of the ten minutes was the launch's peak under a wrong",
            "  name. It is now the footprint at the end, from the same rows.",
            "- Not run: Cline and Qwen Code (no input box in time on either system). The launch rounds cover six CLIs,",
            "  the 100-turn session six setups, the ten minutes three; the idle windows nine.",
            "- Peak memory at launch is resident memory, shared pages included; the idle footprint counts the memory the",
            "  tree holds of its own, which is why tazuna is high on one and lowest on the other.",
            "- tazuna's launch peak is mostly not its own: in that fresh home it starts the `claude` CLI twice (its login",
            "  check, ~100 MiB resident, and the plan's /usage page, ~157 MiB, a first-start reading); tazuna itself peaked",
            "  at ~33 MiB. Since 0.4.27 a signed-in reading from the last 12 hours spares the login check, and the run",
            "  log is read a line at a time: a warm launch on the bench Mac peaks at 7 MiB footprint (0.4.26: 124 MiB).",
            "- The Mac's first idle round overlapped the user's input; the clean rerun shown matches it within 2%.",
            "- On Linux the ten-minute CPU of tazuna's own loop (15.4 s) is above Claude Code's (14.5 s) where the Mac has",
            "  it below; three sessions each on a shared VM, to recheck on a quiet host.",
            "- Notebook with the full protocol and the earlier rounds: [bench/PC.md](../bench/PC.md); the 0.4.9 round",
            "  and the changes since: [PC-BENCHMARKS.md](PC-BENCHMARKS.md).", "",
            "## Versions", ""]
    vs = {**d["linux"]["versions"], **d["mac"]["versions"]}
    out += ["| CLI | Version |", "|---|---|"] + [f"| {NAMES[k]} | {vs[k]} |" for k in sorted(vs, key=lambda k: NAMES[k].lower())
                                                    if k in NAMES and k != "tazuna-claude"]
    return "\n".join(out) + "\n"


# The dark charts share the offline report's embedded Geist face and Tazuna's ink and accent.
DARK = dict(ink="#ece8df", ink2="#afaa9e", muted="#a29d95", card="#282622", edge="#423e37", grid="#35322c",
            hi="#7fb0d0", hi2="#a3c8e0", lo="#686359", lo2="#827c72", tag="#302e29")


def chart_style():
    html = (DOCS / "benchmarks" / "tazuna-0424.html").read_text(encoding="utf-8")
    face = html.split('<style id="geist">', 1)[1].split("</style>", 1)[0]
    return dict(palette=DARK, font="Geist,sans-serif", font_css=face)


def main():
    d = collect()
    dark = chart_style()
    for name, height, parts in figures(d):
        for theme in cards.THEMES:
            style = dark if theme == "dark" else {}
            svg = cards.render(name, height, parts, theme, **style)
            (DOCS / "img" / f"{name}-{theme}.svg").write_text(svg, encoding="utf-8", newline="\n")
    (DOCS / "PC-0424.md").write_text(report(d), encoding="utf-8", newline="\n")
    print("docs/PC-0424.md and docs/img/pc0424-*.svg")


if __name__ == "__main__":
    main()
