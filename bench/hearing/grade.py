"""Blind grading of run.py's answers: python3 grade.py OUT. Every answer beside the recording's facts, no model names, shuffled;
Opus 5.6 through the official claude CLI. OUT/graded.json, and a line for each listener."""
import json, os, random, subprocess, collections, sys, statistics as st
H = sys.argv[1].rstrip("/") + "/"; F = json.load(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "facts.json"))); best = {}
for l in open(H + "answers.jsonl"):
    x = json.loads(l)
    if not x.get("error"): best.setdefault((x["model"] + (" 2nd" if x["rep"] else ""), x["name"]), x)
rows = [(m, n, x["answer"]) for (m, n), x in best.items()]
random.Random(7).shuffle(rows)
ask = """Each item is a description of a sound recording by someone who may have misheard. FACTS are true of the recording, in order. For each item judge, strictly from the description's words: "met": for every fact true/false (true only if the description says it, or says something that clearly implies it; a missing statement is false), and "false_claims": how many things it states as heard that contradict the facts or cannot be there given the facts (an invented note, voice, wrong count, wrong direction, wrong words, wrong tune name; NOT harmless detail such as timbre words, small time differences, a sudden end). Answer with nothing but a JSON array of {"id":number,"met":[...],"false_claims":number}, one for each item, in order.\n\n"""
def grade(part):
    text = ask + "\n\n".join(f"ITEM {i}\nFACTS: {json.dumps(F[n], ensure_ascii=False)}\nDESCRIPTION: {a or '(nothing)'}" for i, (m, n, a) in part)
    r = json.loads(subprocess.run(["claude", "-p", "--model", "claude-opus-5-6", "--output-format", "json", "--tools", "", "--strict-mcp-config", "--setting-sources", ""], input=text, capture_output=True, text=True, cwd=H, timeout=280).stdout)
    t = r["result"]; return json.loads(t[t.index("["):t.rindex("]") + 1]), r.get("total_cost_usd") or 0
from concurrent.futures import ThreadPoolExecutor
idx = list(enumerate(rows)); parts = [idx[i::4] for i in range(4)]
with ThreadPoolExecutor(4) as ex: got = list(ex.map(grade, parts))
G = {g["id"]: g for p, _ in got for g in p}; out = [dict(model=m, name=n, met=G[i]["met"], false=G[i]["false_claims"], answer=a) for i, (m, n, a) in idx]
json.dump(out, open(H + "graded.json", "w"), indent=1, ensure_ascii=False); print("grading cost at API prices", round(sum(c for _, c in got), 3))
by = collections.defaultdict(list); [by[r["model"]].append(r) for r in out]
for m, v in sorted(by.items(), key=lambda kv: -sum(sum(r["met"]) for r in kv[1])):
    t = [x for (k, _), x in best.items() if k == m]
    print(f"{m:27} recordings {len(v):2}  facts {sum(sum(r['met']) for r in v)}/{sum(len(F[r['name']]) for r in v)}  whole {sum(all(r['met']) and not r['false'] for r in v)}  false claims {sum(r['false'] for r in v)}" + (f"  {st.median(x['secs'] for x in t):.0f} s  ${st.mean(x['cost'] for x in t):.5f}" if t else ""))
E = sorted(by); print("\n" + " " * 11 + "  ".join(m.split(":")[-1].split("/")[-1][:12].ljust(12) for m in E))
for n in F: print(n.ljust(11) + "  ".join(next((("".join("x" if q else "." for q in r["met"]) + (f" !{r['false']}" if r["false"] else "")) for r in by[m] if r["name"] == n), "-").ljust(12) for m in E))
