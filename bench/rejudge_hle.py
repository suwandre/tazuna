#!/usr/bin/env python3
"""Grades stored HLE answers (canary_hle.py rows with `answer`) again with another judge and prints both judges' accuracy
and their agreement. 2026-11-30: two Sol runs to compare had different judges (GPT Luna on Nov 5, DeepSeek 1017 now).

  JUDGE_URL=... JUDGE_KEY_ENV=... JUDGE_MODEL=... [JUDGE_EFFORT=medium] rejudge_hle.py ROUTE MODEL EFFORT
"""
import json, os, re, sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent))
os.environ["CANARY_JUDGE_URL"] = os.environ["JUDGE_URL"]
import canary_hle as h

route, model, effort = sys.argv[1:4]
qs = {q["id"]: q for q in map(json.loads, h.SET.open())}
rows = [r for r in map(json.loads, h.OUT.open()) if r["route"] == route and r["model"] == model and r["effort"] == effort and r.get("answer")]
key, jm, je = os.environ[os.environ["JUDGE_KEY_ENV"]], os.environ["JUDGE_MODEL"], os.environ.get("JUDGE_EFFORT", "medium")


def grade(r):
    q = qs[r["id"]]
    j = h.chat(jm, key, "", h.JUDGE.format(question=q["question"], response=r["answer"], correct_answer=q["answer"]), je)
    m = re.search(r"correct:\s*\**\s*(yes|no)", (j or "").lower())
    return r, (m.group(1) == "yes") if m else None


with ThreadPoolExecutor(8) as ex:
    res = list(ex.map(grade, rows))
a = sum(r["ok"] for r, _ in res)
b = sum(bool(v) for _, v in res)
agree = sum(r["ok"] == bool(v) for r, v in res)
print(f"{model} {route} {effort}: {len(res)} answers; {rows[0].get('judge') if rows else '?'} {a} right, {jm} {b} right; "
      f"agree {agree}/{len(res)}; ungraded by {jm}: {sum(v is None for _, v in res)}")
