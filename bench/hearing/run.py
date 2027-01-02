"""How well tazuna's `hear` tells what is in 16 made recordings (make.py, facts.json): python3 run.py TAZUNA OUT ROUTE… [--runs 2]

Each ROUTE ("antseed:gpt-6-3-astra", as Settings lists them) is picked in a home of its own, by its test sound, as the user
does it; then `tazuna hear` is asked about each recording. Keys and model lists are the user's own, linked; their settings are
not touched. grade.py judges the answers blind."""
import concurrent.futures as cf, json, os, pathlib, re, subprocess, sys, threading, time
runs = int(sys.argv[sys.argv.index("--runs") + 1]) if "--runs" in sys.argv else 1
taz, out, routes = os.path.abspath(sys.argv[1]), pathlib.Path(sys.argv[2]).absolute(), [a for a in sys.argv[3:] if ":" in a]
real, wavs = pathlib.Path.home(), out / "wav"; out.mkdir(exist_ok=True)
def home(route):
    h = out / "homes" / re.sub(r"\W+", "-", route)
    for d in (".config/tazuna", ".local/share/tazuna"): (h / d).mkdir(parents=True, exist_ok=True)
    for f in [*(real / ".config/tazuna").glob("keys.json"), *(real / ".config/tazuna").glob("trusted-providers")] + [f for g in ("*models*.json", "routes.json", "*.tsv", "*pricing.json") for f in (real / ".local/share/tazuna").glob(g)]:
        l = h / f.relative_to(real)
        if not os.path.lexists(l): l.symlink_to(f)
    return h
def pick(route):
    h = home(route); (h / ".config/tazuna/ears.json").write_text('{"on":true}'); t = time.time()
    p = subprocess.Popen([taz, "app-server"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, env={**os.environ, "HOME": str(h)}, cwd=h)
    p.stdin.write(json.dumps({"op": "ears", "pick": route}) + "\n"); p.stdin.flush()
    for l in p.stdout:
        e = (json.loads(l) if l[:1] == "{" else {}).get("ears")
        r = next((r for r in (e or {}).get("routes", []) if r["id"] == route), None)
        if r and r["tried"] and not e["trying"]: break
        if time.time() - t > 200: break
    p.kill(); k = json.loads((h / ".config/tazuna/ears.json").read_text())
    print(f"{route}: {(k.get('tried') or {}).get(route)} in {time.time() - t:.0f} s, {(k.get('pick') or {}).get('model')} at {(k.get('pick') or {}).get('price')}", flush=True)
    return h if k.get("pick") else None
ALONE = threading.Lock()  # (Antseed holds money back for each call under way: one at a time there)
def one(j):
    if j[0].startswith("antseed"):
        with ALONE: return ask(j)
    return ask(j)
def ask(j):
    route, h, n, rep = j; t = time.time()
    r = subprocess.run([taz, "hear", str(wavs / f"{n}.wav")], env={**os.environ, "HOME": str(h)}, cwd=h, capture_output=True, text=True, timeout=200)
    text = r.stdout.strip(); c = re.search(r"^Heard by .*?, \$([\d.]+)\. ", text)
    return {"model": route, "name": n, "rep": rep, "answer": re.sub(r"^Heard by .*\n", "", text), "secs": round(time.time() - t, 1), "cost": float(c[1]) if c else 0, **({"error": text} if r.returncode else {})}
with cf.ThreadPoolExecutor(9) as ex:
    homes = [(r, h) for r, h in zip(routes, ex.map(pick, routes)) if h]
    jobs = [(r, h, n, i) for i in range(runs) for n in json.loads((pathlib.Path(__file__).parent / "facts.json").read_text()) for r, h in homes]
    got = []
    with open(out / "answers.jsonl", "w") as f:
        for g in ex.map(one, jobs): got.append(g); print(json.dumps(g, ensure_ascii=False), file=f, flush=True)
for r, _ in homes:
    g = [x for x in got if x["model"] == r]; print(f"{r}: {len(g)} asked, {sum('error' in x for x in g)} without an answer, ${sum(x['cost'] for x in g):.4f}, median {sorted(x['secs'] for x in g)[len(g) // 2]} s")
