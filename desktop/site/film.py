"""The recordings, small enough for the page (each line of the screen kept once, each screen as the lines that changed):
`python3 desktop/site/film.py OUT` writes film.json from film.mjs's and terminal.html, the screen as it asks, for a page without script, with their colours in film.css;
`python3 desktop/site/film.py OUT views` writes views.json from views.mjs's two cockpit.html, its last screen, and place.html,
the screen after the first message, with twin.css."""
import html, json, re, sys
from pathlib import Path

out, here = Path(sys.argv[1]), Path(__file__).parent
GROUND = "171613"  # (what tazuna paints everywhere: here the window has a ground of its own)
HOME = re.compile(r"/[^\s\"]*/work/(?=api-gateway)")  # (the folder it was recorded in is nobody's business: shown as ~/work)
load = lambda n: [json.loads(HOME.sub("~/work/", l.replace(f'"{GROUND}"', '"default"'))) for l in open(out / f"{n}.jsonl")]
lines, seen = [], {}

# Recorded once, in the dark of 0.17.0, and shown in both looks: each colour tazuna paints there with its light one (src/ui/mod.rs, LIGHT) and with the
# darker one it has since (DARK, sumi ink), where that changed. In between are the frames of a fade or a flash: they are found on the line between two of these,
# and lie at the same place between the other two.
INK = {"ece8df": "23221e", "d2cdc2": "3f3c35", "afaa9e": "5b574f", "a29d95": "625e56", "7fb0d0": "1d5f86", "e0b46a": "8c5811", "e08b7f": "aa4236", "7cc08f": "347045", "3a3731": "d8d2c5", "ffffff": "0f0e0c"}
BACK = {GROUND: "fffefb", "211f1b": "f3f0e8", "2a2823": "ebe7de", "273127": "dde8dd", "3d5742": "b3cfb9", "372924": "f3dfda", "63423c": "e2b9b2", "2a2824": "2a2824", "7fb0d0": "1d5f86"}
INKIER = {"ece8df": "f5f1e9", "d2cdc2": "d8d3c9", "afaa9e": "aaa499", "a29d95": "9a9489", "7fb0d0": "86b9db", "3a3731": "3c3933", "211f1b": "1f1e1a", "2a2823": "26241f", "2a2824": "26241f"}
rgb, code = lambda c: [int(c[i:i + 2], 16) for i in (0, 2, 4)], lambda v: "".join(f"{round(x):02x}" for x in v)
used = {"a": {}, "b": {}}  # (inks and grounds, each with the number its class carries)


def looks(c, table):
    """What a recorded colour is now: (light, dark)."""
    dark = lambda x: INKIER.get(x, x)
    if c.endswith("!"):  # (on the badge, which is dark in both looks)
        return (dark(c[:-1]),) * 2
    if c == "2a2824":
        return (dark(c),) * 2
    if c in table:
        return table[c], dark(c)
    if table is BACK:
        raise SystemExit(f"a new ground: {c}")
    best = None
    for a, x in [*BACK.items(), *INK.items()]:
        for b, y in INK.items():
            p, q, v = rgb(a), rgb(b), rgb(c)
            d = [n - m for m, n in zip(p, q)]
            if not (long := sum(n * n for n in d)):
                continue
            t = min(1, max(0, sum((o - m) * n for o, m, n in zip(v, p, d)) / long))
            off = sum((o - m - n * t) ** 2 for o, m, n in zip(v, p, d))
            if best is None or off < best[0] - .5:
                best = off, *(code([m + (n - m) * t for m, n in zip(rgb(u), rgb(v2))]) for u, v2 in ((x, y), (dark(a), dark(b))))
    if best[0] > 30:
        raise SystemExit(f"a new colour: {c}, off by {best[0]:.0f}")
    return best[1:]


def name(kind, c):
    return f"{kind}{used[kind].setdefault(c, len(used[kind]))}"


def look(fg, bg, bold):
    return " ".join(x for x in (fg != "default" and name("a", fg + "!" * (bg == "2a2824")), bg != "default" and name("b", bg), bold and "k") if x)


def signs(t):
    """What Geist Mono has no sign for comes from another font: it gets a box one character wide, so the line keeps its columns."""
    return "".join(f"<u>{c}</u>" if c in "⌁▸✓✗" or 0x2800 <= ord(c) < 0x2900 else html.escape(c, False) for c in t)


def line(runs):
    runs = [list(r) for r in runs]
    while runs and not runs[-1][0].strip() and runs[-1][2] == "default":
        runs.pop()
    if runs and runs[-1][2] == "default":
        runs[-1][0] = runs[-1][0].rstrip()
    text = "".join(f'<i class="{s}">{signs(t)}</i>' if (s := look(f, b, w)) and t.strip() or b != "default" else signs(t) for t, f, b, w in runs)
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


def brisk(reel, typing=620, work=1650, gap=34):
    """The first film, cut to what somebody waits for: it asks its question after `typing` + `work` milliseconds. Every step stays, in its order;
    pictures that would follow each other within `gap` go into one."""
    sent = next(i for i, f in enumerate(reel) if any("Working" in lines[n] for n in f[2::2]))
    clock = lambda part, ms: [ms * sum(f[0] for f in part[:i + 1]) / max(1, sum(f[0] for f in part)) for i in range(len(part))]
    at = [*clock(reel[:sent], typing), *(typing + t for t in clock(reel[sent:], work))]
    out, rows, last = [], {}, 0
    for i, (f, t) in enumerate(zip(reel, at)):
        rows.update(zip(f[1::2], f[2::2]))
        if i == 0 or t - last >= gap or i == len(reel) - 1:
            out.append([round(t - last), *(x for r in rows.items() for x in r)])
            rows, last = {}, t
    return out


def told(film, kind):
    """What was written, and its colours with both looks' values (each part of the page has a sheet of its own: the views' comes with them)."""
    (here / f"{kind}.css").write_text("".join(f".{kind} .{k}{n}{{{'color' if k == 'a' else 'background'}:light-dark({','.join('#' + x for x in looks(c, INK if k == 'a' else BACK))})}}\n" for k, all in used.items() for c, n in all.items()))
    print({k: (len(v), sum(f[0] for f in v) if k != "lines" else "") for k, v in film.items()}, {k: len(v) for k, v in used.items()}, "characters:", "".join(sorted({c for l in lines for c in html.unescape(l) if ord(c) > 126})))


if sys.argv[2:] == ["views"]:
    film = {}
    for view in ("zen", "cockpit"):
        film[view], stop = pack(load(view), None)
    film["lines"] = list(lines)
    page = lambda name, stop: (here / f"{name}.html").write_text("".join(f"<div>{lines[n]}</div>" for n in stop) + "\n")
    page("cockpit", stop)
    page("place", pack(load("place"), None)[1])
    (here / "views.json").write_text(json.dumps(film, ensure_ascii=False, separators=(",", ":")) + "\n")
    told(film, "twin")
    sys.exit()

yes, no = load("yes"), load("no")
at = {n: float((out / f"{n}.asked").read_text()) for n in ("yes", "no")}
part = lambda film, n, after: [f for f in film if (f["t"] > at[n]) == after]
ask, stop = pack(part(yes, "yes", False), None)
film = {"ask": brisk(ask), "yes": pack(part(yes, "yes", True), stop)[0], "no": pack(part(no, "no", True), stop)[0], "lines": lines}
used_lines = sorted({n for k in ("ask", "yes", "no") for f in film[k] for n in f[2::2]} | set(stop))
number = {n: i for i, n in enumerate(used_lines)}
film = {**{k: [[f[0], *(x for r, n in zip(f[1::2], f[2::2]) for x in (r, number[n]))] for f in film[k]] for k in ("ask", "yes", "no")}, "lines": [lines[n] for n in used_lines]}
(here / "film.json").write_text(json.dumps(film, ensure_ascii=False, separators=(",", ":")) + "\n")
(here / "terminal.html").write_text("".join(f"<div>{lines[n]}</div>" for n in stop) + "\n")
told(film, "film")
