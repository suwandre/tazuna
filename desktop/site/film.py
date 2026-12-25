"""The recordings, small enough for the page (each line of the screen kept once, each screen as the lines that changed):
`python3 desktop/site/film.py OUT` writes film.json from film.mjs's and terminal.html, the screen as it asks, for a page without script;
`python3 desktop/site/film.py OUT views` writes views.json from views.mjs's two cockpit.html, its last screen, and place.html,
the screen after the first message."""
import html, json, re, sys
from pathlib import Path

out, here = Path(sys.argv[1]), Path(__file__).parent
GROUND = "171613"  # (what tazuna paints everywhere: here the window has a ground of its own)
HOME = re.compile(r"/[^\s\"]*/work/(?=api-gateway)")  # (the folder it was recorded in is nobody's business: shown as ~/work)
load = lambda n: [json.loads(HOME.sub("~/work/", l.replace(f'"{GROUND}"', '"default"'))) for l in open(out / f"{n}.jsonl")]
lines, seen = [], {}


def look(fg, bg, bold):
    return ";".join(x for x in (fg != "default" and f"color:#{fg}", bg != "default" and f"background:#{bg}", bold and "font-weight:500") if x)


def signs(t):
    """What Geist Mono has no sign for comes from another font: it gets a box one character wide, so the line keeps its columns."""
    return "".join(f"<u>{c}</u>" if c in "⌁▸✓✗" or 0x2800 <= ord(c) < 0x2900 else html.escape(c, False) for c in t)


def line(runs):
    runs = [list(r) for r in runs]
    while runs and not runs[-1][0].strip() and runs[-1][2] == "default":
        runs.pop()
    if runs and runs[-1][2] == "default":
        runs[-1][0] = runs[-1][0].rstrip()
    text = "".join(f'<i style="{s}">{signs(t)}</i>' if (s := look(f, b, w)) and t.strip() or b != "default" else signs(t) for t, f, b, w in runs)
    if text not in seen:
        seen[text] = len(lines)
        lines.append(text)
    return seen[text]


def pack(frames, before, longest=900):
    """[milliseconds since the last screen, row, line, row, line …], a wait never longer than `longest`."""
    reel, t = [], frames[0]["t"]
    for f in frames:
        now = [line(l) for l in f["lines"]]
        step = [x for i, (a, b) in enumerate(zip(before or [None] * len(now), now)) if a != b for x in (i, b)]
        if step:
            reel.append([min(longest, round((f["t"] - t) * 1000)), *step])
            t = f["t"]
        before = now
    return reel, before


def told(film):
    print({k: (len(v), sum(f[0] for f in v) if k != "lines" else "") for k, v in film.items()}, "characters:", "".join(sorted({c for l in lines for c in html.unescape(l) if ord(c) > 126})))


if sys.argv[2:] == ["views"]:
    film = {}
    for view in ("zen", "cockpit"):
        film[view], stop = pack(load(view), None)
    film["lines"] = list(lines)
    page = lambda name, stop: (here / f"{name}.html").write_text("".join(f"<div>{lines[n]}</div>" for n in stop) + "\n")
    page("cockpit", stop)
    page("place", pack(load("place"), None)[1])
    (here / "views.json").write_text(json.dumps(film, ensure_ascii=False, separators=(",", ":")) + "\n")
    told(film)
    sys.exit()

yes, no = load("yes"), load("no")
at = {n: float((out / f"{n}.asked").read_text()) for n in ("yes", "no")}
part = lambda film, n, after: [f for f in film if (f["t"] > at[n]) == after]
ask, stop = pack(part(yes, "yes", False), None)
film = {"ask": ask, "yes": pack(part(yes, "yes", True), stop)[0], "no": pack(part(no, "no", True), stop)[0], "lines": lines}
(here / "film.json").write_text(json.dumps(film, ensure_ascii=False, separators=(",", ":")) + "\n")
(here / "terminal.html").write_text("".join(f"<div>{lines[n]}</div>" for n in stop) + "\n")
told(film)
