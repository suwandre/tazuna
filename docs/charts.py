"""Historical charts, as SVG in a light and a dark version (docs/img/). Run: python3 docs/charts.py
The current README terminal comparison comes from the saved trials via python3 docs/pc_report.py.

Every number comes from a measured round; the source is named next to it (CHANGELOG versions, ROADMAP). A new round
changes the data here, then the script runs again. tazuna is the one series in color, everything it is compared with
is gray (emphasis): the charts are about tazuna against a reference, not about telling eight harnesses apart.
"""

import os
from xml.sax.saxutils import escape

THEMES = {
    # dataviz reference palette, slot 1 and the muted gray; surfaces are GitHub's page backgrounds (the SVGs are
    # transparent and sit on them). Validated: blue vs gray ΔE 15.9 under CVD, both ≥ 3:1 on either surface.
    "light": dict(ink="#0b0b0b", ink2="#52514e", muted="#6e6d68", grid="#e1e0d9", axis="#c3c2b7",
                  hi="#2a78d6", lo="#898781", ring="#ffffff", band="0.1"),
    "dark": dict(ink="#f0efec", ink2="#c3c2b7", muted="#9a9890", grid="#2a2e35", axis="#3d434c",
                 hi="#3987e5", lo="#898781", ring="#0d1117", band="0.2"),
}
FONT = "system-ui,-apple-system,'Segoe UI',Helvetica,Arial,sans-serif"
W = 760


def text(x, y, s, size=12, fill="ink", anchor="start", weight=400):
    return (f'<text x="{x:.1f}" y="{y:.1f}" font-size="{size}" font-weight="{weight}" text-anchor="{anchor}" '
            f'fill="{{{fill}}}">{escape(s)}</text>')


def header(title, sub, legend):
    out = [text(16, 26, title, 16, "ink", weight=600)]
    for i, line in enumerate(sub):
        out.append(text(16, 46 + 16 * i, line, 12, "ink2"))
    # legend, top right: a swatch beside each name (identity never rests on color alone)
    x = W - 16
    for name, color in reversed(legend):
        width = 7 * len(name) + 22
        x -= width
        if color.endswith("-hollow"):  # a hollow marker's key: the outline only
            out.append(f'<rect x="{x + 1}" y="18" width="8" height="8" rx="2" fill="none" stroke="{{{color[:-7]}}}" stroke-width="2"/>')
        else:
            out.append(f'<rect x="{x}" y="17" width="10" height="10" rx="2" fill="{{{color}}}"/>')
        out.append(text(x + 15, 26, name, 12, "ink2"))
    return out


def bars(title, sub, legend, groups, domain, ticks, unit_fmt, name):
    """Horizontal bars, grouped: groups = [(heading, [(label, value, color, tip), ...]), ...]."""
    left, right, top = 210, W - 24, 52 + 16 * len(sub)
    rows = sum(len(g[1]) for g in groups)
    height = top + 28 * len(groups) + 30 * rows + 36
    sx = lambda v: left + (right - 150 - left) * v / domain  # room past the longest bar for its label
    out = header(title, sub, legend)
    axis_y = height - 30
    for t in ticks:
        out.append(text(sx(t), axis_y + 16, unit_fmt(t), 11, "muted", "middle"))
    y = top + 6
    for heading, items in groups:
        y += 20
        out.append(text(16, y, heading, 12, "ink", weight=600))
        y += 8
        # the grid and the baseline run beside each group's bars only: a heading never has a line through it
        y1 = y + 30 * len(items)
        for t in ticks:
            out.append(f'<line x1="{sx(t):.1f}" x2="{sx(t):.1f}" y1="{y - 2}" y2="{y1}" stroke="{{{"axis" if t == 0 else "grid"}}}" stroke-width="1"/>')
        for label, value, color, tip in items:
            out.append(text(left - 10, y + 14, label, 12, "ink2", "end"))
            x0, x1, h, r = left, sx(value), 18, 4
            # 4px rounded data end, square at the baseline
            out.append(f'<path d="M{x0},{y + 2} H{x1 - r:.1f} A{r},{r} 0 0 1 {x1:.1f},{y + 2 + r} V{y + 2 + h - r} '
                       f'A{r},{r} 0 0 1 {x1 - r:.1f},{y + 2 + h} H{x0} Z" fill="{{{color}}}"/>')
            # a halo in the page colour: the grid lines run behind the value, not through it
            out.append(text(x1 + 6, y + 15, tip, 12, "ink").replace("<text ", '<text stroke="{ring}" stroke-width="4" paint-order="stroke" ', 1))
            y += 30
    return name, height, out


def halo(s):
    """A text in the page colour's halo: grid lines and bands run behind a label, not through it."""
    return s.replace("<text ", '<text stroke="{ring}" stroke-width="4" paint-order="stroke" ', 1)


def dot(x, y, color, hollow=False):
    # >= 8px markers in a 2px ring of the page colour; a hollow one is a setup apart (cut short, opt-in)
    if hollow:
        return f'<circle cx="{x:.1f}" cy="{y:.1f}" r="4.5" fill="{{ring}}" stroke="{{{color}}}" stroke-width="2.5"/>'
    return f'<circle cx="{x:.1f}" cy="{y:.1f}" r="5" fill="{{{color}}}" stroke="{{ring}}" stroke-width="2"/>'


def label_at(x, y, s, side, bold=False):
    dx, dy, anchor = {"above": (0, -11, "middle"), "below": (0, 19, "middle"), "left": (-9, 4, "end"),
                      "right": (9, 4, "start"), "above-left": (-4, -10, "end"), "above-right": (4, -10, "start"),
                      "below-left": (-4, 18, "end"), "below-right": (4, 18, "start")}[side]
    return halo(text(x + dx, y + dy, s, 11, "ink", anchor, 600 if bold else 400))


def effort(name):
    # The 2026-11-28 round on the bench VM (CHANGELOG): six Go tasks x 3 runs per harness and config, one blind GPT-6.2 Sol
    # xhigh judge pool per task and config (judge-1235-*.sol.jsonl). judge = mean of the task means; cost per task = the six
    # tasks' sum of mean cost per run / 6. Haiku high stopped after 8 (Claude Code) and 9 (tazuna) of 18 runs.
    # (effort, cost per task, judge, label side)
    panels = [
        ("Haiku 5.5", 0.35, {
            "lo": [("low", 0.047, 6.78, "above-right"), ("medium", 0.119, 6.39, "below"), ("high", 0.296, 6.96, "right")],
            "hi": [("low", 0.037, 6.39, "below-right"), ("medium", 0.122, 6.50, "above"), ("high", 0.266, 6.04, "right")]}),
        ("Sonnet 5.5", 0.35, {
            "lo": [("low", 0.239, 5.97, "below-right"), ("medium", 0.264, 6.19, "right")],
            "hi": [("low", 0.191, 5.97, "above-left"), ("medium", 0.212, 5.94, "below")]}),
        ("Opus 5.5", 1.25, {
            "lo": [("low", 0.543, 6.42, "below"), ("medium", 1.051, 6.94, "above")],
            "hi": [("low", 0.414, 6.47, "above"), ("medium", 0.931, 6.83, "below")]}),
    ]
    sub = ["Six merged Go PRs, three runs each, hidden tests and one blind GPT-6.2 Sol judge pool per task and config, both",
           "harnesses together (2026-11-28; Claude Code 2.1.332, tazuna 0.1.235). Up and to the left is better; under 0.75 judge",
           "points is within noise. Cost from $0 on each panel's own scale. Haiku high: stopped after 8 and 9 of 18 runs."]
    out = header("Effort against cost, same model", sub, [("tazuna", "hi"), ("Claude Code", "lo")])
    left, right, y0, ph = 70, W - 30, 46 + 16 * len(sub) + 4, 118
    lo_j, hi_j = 5.5, 7.5
    for title, xmax, series in panels:
        out.append(text(16, y0 + 12, title, 12, "ink", weight=600))
        top, bottom = y0 + 24, y0 + 24 + ph
        sx = lambda v, xmax=xmax: left + (right - left) * v / xmax
        sy = lambda v, top=top, bottom=bottom: bottom - (bottom - top) * (v - lo_j) / (hi_j - lo_j)
        for t in (5.5, 6.0, 6.5, 7.0, 7.5):
            out.append(f'<line x1="{left}" x2="{right}" y1="{sy(t):.1f}" y2="{sy(t):.1f}" stroke="{{grid}}" stroke-width="1"/>')
            out.append(text(left - 8, sy(t) + 4, f"{t:.1f}", 11, "muted", "end"))
        out.append(f'<line x1="{left}" x2="{right}" y1="{bottom}" y2="{bottom}" stroke="{{axis}}" stroke-width="1"/>')
        step = 0.05 if xmax < 1 else 0.25
        for i in range(round(xmax / step) + 1):
            out.append(text(sx(i * step), bottom + 16, f"${i * step:.2f}", 11, "muted", "middle"))
        for color in ("lo", "hi"):  # tazuna drawn last, on top
            pts = series[color]
            for (e0, c0, j0, _), (e1, c1, j1, _) in zip(pts, pts[1:]):
                dash = ' stroke-dasharray="5 4"' if e1 == "high" else ""
                out.append(f'<line x1="{sx(c0):.1f}" y1="{sy(j0):.1f}" x2="{sx(c1):.1f}" y2="{sy(j1):.1f}" stroke="{{{color}}}" '
                           f'stroke-width="2" stroke-linecap="round"{dash}/>')
            for e, c, j, side in pts:
                out.append(dot(sx(c), sy(j), color, hollow=e == "high"))
                runs = {"lo": " (8 runs)", "hi": " (9 runs)"}[color] if e == "high" else ""
                out.append(label_at(sx(c), sy(j), f"{e} {j:.2f}{runs}", side, bold=color == "hi"))
        y0 = bottom + 30
    out.append(text((left + right) / 2, y0 + 4, "cost per task (API prices)", 11, "muted", "middle"))
    mid = (46 + 16 * len(sub) + 4 + y0) / 2
    out.append(f'<text x="20" y="{mid:.1f}" font-size="11" fill="{{muted}}" text-anchor="middle" '
               f'transform="rotate(-90 20 {mid:.1f})">judge score (1-10)</text>')
    return name, y0 + 18, out


def own_effort(name):
    # The 2026-11-28 own-loop round on the bench VM (CHANGELOG): DeepSeek V4.1 Flash 1017 on Mistral's API, caddy, hugo, k6 x 3
    # runs per harness and level, one blind GPT-6.2 Sol xhigh judge pool per task and level (judge-own1235-*.sol.jsonl, runs
    # cut off at the time limit judged from their partial diff). judge = mean of the task means over all 9 attempts; cost per
    # task = the three tasks' sum of mean cost per finished run / 3, at Mistral's API prices (report_1235.py own).
    # (harness, colour, [(level, cost per task, judge, label side), ...])
    series = [
        ("tazuna 0.1.235", "hi", [("off", 0.1187, 4.89, "left"), ("high", 0.1600, 6.39, "above-left"),
                                  ("max", 0.1744, 6.39, "above-right")]),
        ("OpenCode 2.4.2", "lo", [("off", 0.1689, 4.33, "right"), ("high", 0.1865, 6.06, "below-right"),
                                  ("max", 0.3430, 6.33, "above")]),
        ("OMP 19.2.1", "lo", [("off", 0.2799, 3.61, "right"), ("high", 0.1461, 6.33, "above-left"),
                              ("max", 0.1686, 6.33, "above-right")]),
        ("pi 1.7.0", "lo", [("off", 0.1532, 5.44, "left"), ("high", 0.1664, 6.39, "above-left"),
                            ("max", 0.1805, 6.17, "below-right")]),
    ]
    sub = ["DeepSeek V4.1 Flash 1017 on Mistral's API at three thinking levels; caddy, hugo and k6, three runs each, hidden tests",
           "and one blind GPT-6.2 Sol judge pool per task and level (2026-11-28). A run cut off at the time limit is judged from the",
           "work it left. Up and to the left is better; under 0.75 judge points is within noise. One scale in all four panels."]
    out = header("Effort against cost, four harnesses on one cheap model", sub, [("tazuna", "hi"), ("the others", "lo")])
    gap, ph, xmax, lo_j, hi_j = 50, 150, 0.35, 3.0, 7.0
    pw = (W - 30 - 70 - gap) / 2
    y0 = 46 + 16 * len(sub) + 4
    for k, (title, color, pts) in enumerate(series):
        left = 70 + (k % 2) * (pw + gap)
        right = left + pw
        top = y0 + 24 + (k // 2) * (ph + 60)
        bottom = top + ph
        sx = lambda v, left=left: left + pw * v / xmax
        sy = lambda v, bottom=bottom: bottom - ph * (v - lo_j) / (hi_j - lo_j)
        out.append(text(left - 34, top - 12, title, 12, "ink", weight=600))
        for t in (3, 4, 5, 6, 7):
            out.append(f'<line x1="{left}" x2="{right:.1f}" y1="{sy(t):.1f}" y2="{sy(t):.1f}" stroke="{{{"axis" if t == lo_j else "grid"}}}" stroke-width="1"/>')
            out.append(text(left - 8, sy(t) + 4, f"{t:.1f}", 11, "muted", "end"))
        for c in (0, 0.1, 0.2, 0.3):
            out.append(text(sx(c), bottom + 16, f"${c:.2f}", 11, "muted", "middle"))
        d = " ".join(f"{'M' if i == 0 else 'L'}{sx(c):.1f},{sy(j):.1f}" for i, (_, c, j, _) in enumerate(pts))
        out.append(f'<path d="{d}" fill="none" stroke="{{{color}}}" stroke-width="2" stroke-linejoin="round" stroke-linecap="round"/>')
        for e, c, j, side in pts:
            out.append(dot(sx(c), sy(j), color))
        for e, c, j, side in pts:
            out.append(label_at(sx(c), sy(j), f"{e} {j:.2f}", side, bold=color == "hi"))
    y1 = y0 + 24 + 2 * ph + 60
    out.append(text(W / 2, y1 + 38, "cost per task (Mistral's API prices; the round ran on its Vibe plan)", 11, "muted", "middle"))
    mid = (y0 + y1) / 2
    out.append(f'<text x="20" y="{mid:.1f}" font-size="11" fill="{{muted}}" text-anchor="middle" '
               f'transform="rotate(-90 20 {mid:.1f})">judge score (1-10)</text>')
    return name, y1 + 52, out


def versions(name):
    # Every surviving complete set of these setups on the six Go tasks, judged again on 2026-11-28 in one blind GPT-6.2 Sol
    # xhigh pool per task and setup, 2 passes (judge-ver-*.sol.jsonl, CHANGELOG): judge = mean of the task means; cost per
    # task = the six tasks' sum of mean cost per run / 6 (claude's own total_cost_usd); tests = runs passing every hidden test.
    # Series: (name, colour, hollow, [(day of 2026, judge, cost per task, runs passing, runs), ...]); day 282 = Oct 9.
    rows = [
        ("Opus 5.5 low",
         ["2026-11-09 on the Mac, 2 runs a task: Claude Code 2.1.319, tazuna 0.1.83 without boss mode (hollow: with it, then",
          "the default for headless runs). 2026-11-28 on the bench VM, 3 runs: Claude Code 2.1.332, tazuna 0.1.235 without."],
         [("Claude Code", "lo", False, [(313, 6.42, 0.550, 8, 12), (332, 6.47, 0.543, 13, 18)]),
          ("tazuna", "hi", False, [(313, 6.17, 0.399, 8, 12), (332, 6.42, 0.414, 12, 18)]),
          ("boss", "hi", True, [(313, 6.00, 0.2451, 7, 12)])]),
        ("Opus 5.5 medium",
         ["2026-10-09 on the Mac, 2 runs a task, before the bench's jail (web and repo history open; the leak scan flags none of",
          "these runs): Claude Code 2.1.295, tazuna 0.0.28 (its default, a Haiku explorer; hollow: 0.0.32's boss mode, opt-in then,",
          "2026-10-10). 2026-11-28 on the bench VM, 3 runs: Claude Code 2.1.332, tazuna 0.1.235 without boss mode."],
         [("Claude Code", "lo", False, [(282, 7.08, 0.910, 8, 12), (332, 6.67, 1.051, 11, 18)]),
          ("tazuna", "hi", False, [(282, 7.29, 0.661, 8, 12), (332, 6.86, 0.931, 12, 18)]),
          ("boss", "hi", True, [(283, 7.42, 0.449, 8, 12)])]),
        ("Sonnet 5.5 medium",
         ["2026-10-11 on the Mac, 1 run a task, before the jail: tazuna 0.0.37 (its default, a Haiku explorer); no Claude Code run",
          "on Sonnet medium then. 2026-11-28 on the bench VM, 3 runs: Claude Code 2.1.332, tazuna 0.1.235 without boss mode."],
         [("Claude Code", "lo", False, [(332, 6.06, 0.264, 10, 18)]),
          ("tazuna", "hi", False, [(284, 6.00, 0.224, 4, 6), (332, 5.69, 0.212, 10, 18)])]),
    ]
    cols = [("Judge score", (5.0, 8.0), (5, 6, 7, 8), lambda v: f"{v:g}", lambda p: f"{p[1]:.2f}"),
            ("Cost per task", (0, 1.25), (0, 0.5, 1.0), lambda v: f"${v:.2f}", lambda p: f"${p[2]:.2f}"),
            ("Runs passing every hidden test", (0, 100), (0, 50, 100), lambda v: f"{v:g}%", lambda p: f"{p[3]}/{p[4]}")]
    value = [lambda p: p[1], lambda p: p[2], lambda p: 100 * p[3] / p[4]]
    sub = ["The same six Go PRs. Every surviving run of these setups judged again together, hidden-test results given: one blind",
           "GPT-6.2 Sol xhigh pool per task and model, 2 passes (2026-11-28). Shaded: 0.75 judge points, the noise line, either",
           "side of a harness's first score; a later score inside it is no change. Cost and tests do not depend on the judge."]
    out = header("Over versions: tazuna and Claude Code", sub, [("tazuna", "hi"), ("boss mode", "hi-hollow"), ("Claude Code", "lo")])
    gap, ph = 22, 100
    cw = (W - 32 - 2 * gap) / 3
    y = 46 + 16 * len(sub) - 2
    month = lambda d: f"Oct {d - 273}" if d <= 304 else f"Nov {d - 304}"
    for title, detail, series in rows:
        out.append(text(16, y + 12, title, 12, "ink", weight=600))
        for i, line in enumerate(detail):
            out.append(text(16, y + 28 + 14 * i, line, 11, "ink2"))
        top = y + 28 + 14 * len(detail) + 22
        bottom = top + ph
        days = [p[0] for s in series for p in s[3]]
        d0, d1 = min(days), max(days)
        pad = (d1 - d0) * 0.22
        for c, (ctitle, (v0, v1), ticks, tick_fmt, val_fmt) in enumerate(cols):
            x0 = 16 + c * (cw + gap)
            left, right = x0 + 34, x0 + cw - 4
            sx = lambda d, left=left, right=right: left + (right - left) * (d - d0 + pad) / (d1 - d0 + 2 * pad)
            sy = lambda v, v0=v0, v1=v1, top=top, bottom=bottom: bottom - (bottom - top) * (v - v0) / (v1 - v0)
            out.append(text(x0, top - 10, ctitle, 11, "muted"))
            for t in ticks:
                out.append(f'<line x1="{left}" x2="{right}" y1="{sy(t):.1f}" y2="{sy(t):.1f}" stroke="{{{"axis" if t == ticks[0] else "grid"}}}" stroke-width="1"/>')
                out.append(text(left - 6, sy(t) + 4, tick_fmt(t), 11, "muted", "end"))
            for d in sorted({d0, d1}):
                out.append(text(sx(d), bottom + 15, month(d), 11, "muted", "middle"))
            if c == 0:  # the noise band from each harness's first score on
                for _, color, hollow, pts in series:
                    if len(pts) > 1:
                        b0, b1 = sy(min(v1, pts[0][1] + 0.75)), sy(max(v0, pts[0][1] - 0.75))
                        out.append(f'<rect x="{sx(pts[0][0]):.1f}" y="{b0:.1f}" width="{sx(pts[-1][0]) - sx(pts[0][0]):.1f}" '
                                   f'height="{b1 - b0:.1f}" fill="{{{color}}}" fill-opacity="{{band}}"/>')
            marks = []
            for _, color, hollow, pts in series:
                xy = [(sx(p[0]), sy(value[c](p)), p) for p in pts]
                for (xa, ya, _), (xb, yb, _) in zip(xy, xy[1:]):
                    out.append(f'<line x1="{xa:.1f}" y1="{ya:.1f}" x2="{xb:.1f}" y2="{yb:.1f}" stroke="{{{color}}}" stroke-width="2" stroke-linecap="round"/>')
                marks += [(xa, ya, color, hollow, val_fmt(p)) for xa, ya, p in xy]
            # labels: points a few px apart in x form a group; the highest is labelled above, the lowest below, one between on the right
            groups = []
            for m in sorted(marks):
                if groups and m[0] - groups[-1][-1][0] < 8:
                    groups[-1].append(m)
                else:
                    groups.append([m])
            for g in groups:
                g.sort(key=lambda m: m[1])
                for m in g:
                    out.append(dot(m[0], m[1], m[2], m[3]))
                # the same value at the same height is said once; a label below that would reach the baseline goes outward
                # (right of the earlier points, left of the later ones), as does a point between two others
                g = [m for i, m in enumerate(g) if not (i and m[4] == g[i - 1][4] and m[1] - g[i - 1][1] < 2)]
                out_side = "right" if g[0][0] < (left + right) / 2 else "left"
                for i, m in enumerate(g):
                    side = "above" if i == 0 else "below" if i == len(g) - 1 and m[1] + 19 < bottom - 2 else out_side
                    same = sum(1 for n in marks if n[4] == m[4] and abs(n[0] - m[0]) < 8 and abs(n[1] - m[1]) < 2) > 1
                    out.append(label_at(m[0], m[1], m[4], side, bold=m[2] == "hi" and not m[3] and not same))
        y = bottom + 30
    return name, y, out


def grid(name):
    # The 2026-12-12/13 grid on the Mac (CHANGELOG, "The Claude grid ..."): six Go PRs x 3 runs per side and setup, hidden
    # tests passed of 72; cost = sum of task medians at API prices. Hollow: 0.4.7 (no test-scope rule), later rounds
    # (2026-12-13/14; at Sonnet low the mean of two rounds), where Claude Code re-run the same nights scored 52-57.
    rows = [("Opus high", 62, 65, None, 7.07, 7.54), ("Opus medium", 61, 63, 64, 5.41, 6.09),
            ("Opus low", 60, 61, None, 2.66, 3.17), ("Sonnet high", 60, 63, None, 2.57, 2.84),
            ("Sonnet medium", 57, 56, None, 1.35, 1.43), ("Sonnet low", 51, 57, 54.5, 1.25, 1.32),
            ("Haiku high", 58, 57, None, 2.21, 1.63), ("Haiku medium", 52, 60, 53, 0.61, 0.65),
            ("Haiku low", 49, 57, 56, 0.22, 0.24)]
    sub = ["Six merged Go PRs, three runs per side and setup, hidden tests from the merged fix (2026-12-12/13, on the Mac;",
           "Claude Code 2.1.332, tazuna's 0.4.7 path-change build). Hollow: 0.4.7 without the test-scope rule, measured in later",
           "rounds at four setups. Identical rounds move 4-6 tests. On the 8 exercises the two are level (3,654 vs 3,650 of 3,672)."]
    out = header("The Claude path against Claude Code", sub, [("tazuna", "hi"), ("tazuna 0.4.7", "hi-hollow"), ("Claude Code", "lo")])
    top = 46 + 16 * len(sub) + 30
    a0, a1, b0, b1 = 140, 450, 500, W - 150
    v0, v1, c0, c1 = 46, 68, -20, 40
    sa = lambda v: a0 + (a1 - a0) * (v - v0) / (v1 - v0)
    sb = lambda v: b0 + (b1 - b0) * (v - c0) / (c1 - c0)
    rh = 34
    bottom = top + rh * len(rows)
    out.append(text(a0, top - 12, "Go PR hidden tests passed, of 72", 11, "muted"))
    out.append(text(b0, top - 12, "tazuna's cost against Claude Code's, %", 11, "muted"))
    out.append(f'<line x1="{a0}" x2="{a1}" y1="{bottom}" y2="{bottom}" stroke="{{axis}}" stroke-width="1"/>')
    for t in (50, 55, 60, 65):
        out.append(f'<line x1="{sa(t):.1f}" x2="{sa(t):.1f}" y1="{top}" y2="{bottom}" stroke="{{grid}}" stroke-width="1"/>')
        out.append(text(sa(t), bottom + 16, f"{t}", 11, "muted", "middle"))
    for t in (-20, 0, 20, 40):
        out.append(f'<line x1="{sb(t):.1f}" x2="{sb(t):.1f}" y1="{top}" y2="{bottom}" stroke="{{{"axis" if t == 0 else "grid"}}}" stroke-width="1"/>')
        out.append(text(sb(t), bottom + 16, f"{t:+d}" if t else "0", 11, "muted", "middle"))
    for i, (label, tz, cc, new, ctz, ccc) in enumerate(rows):
        y = top + rh * i + rh / 2
        out.append(text(16, y + 4, label, 12, "ink2"))
        out.append(f'<line x1="{sa(min(tz, cc)):.1f}" x2="{sa(max(tz, cc)):.1f}" y1="{y:.1f}" y2="{y:.1f}" stroke="{{lo}}" stroke-width="2"/>')
        out.append(dot(sa(cc), y, "lo"))
        out.append(dot(sa(tz), y, "hi"))
        lo_side, hi_side = ("left", "right")
        out.append(label_at(sa(tz), y, f"{tz}", lo_side if tz <= cc else hi_side, bold=True))
        # Claude Code's label goes below where 0.4.7's marker sits just past it
        cc_side = "below" if new is not None and 0 < new - cc < 2 else (hi_side if tz <= cc else lo_side)
        out.append(label_at(sa(cc), y, f"{cc}", cc_side))
        if new is not None:
            out.append(dot(sa(new), y, "hi", hollow=True))
            out.append(label_at(sa(new), y, f"0.4.7: {new:g}", "above", bold=True).replace('font-size="11"', 'font-size="10"'))
        pct = round(100 * (ctz / ccc - 1))
        out.append(f'<line x1="{sb(0):.1f}" x2="{sb(pct):.1f}" y1="{y:.1f}" y2="{y:.1f}" stroke="{{hi}}" stroke-width="2"/>')
        out.append(dot(sb(pct), y, "hi"))
        out.append(label_at(sb(pct), y, f"{pct:+d}%  (${ctz:.2f} vs ${ccc:.2f})" if pct > 0 else f"{pct:+d}%", "right" if pct > 0 else "left"))
    out.append(text(b0, bottom + 34, "the six PRs at API prices; left of 0 is cheaper", 11, "muted"))
    return name, bottom + 48, out


def card_charts():
    """The 0.4.24 round's loop charts, as model-release style column cards (docs/cards.py)."""
    import cards
    # The 2026-12-18/19 grid (CHANGELOG, "tazuna 0.4.24 against Claude Code on the Claude plan"): judge = blind GPT-6.3
    # Astra xhigh, two passes, mean over the runs (bench/realwork/round-0424/judge.grid0424-*.astra.jsonl); cost = the
    # set's runs at API prices. Opus high on Go stopped at 2-3 runs: left out.
    shapes = [("Opus\nhigh", 9.00, 9.04, 16.51, 21.25), ("Opus\nmedium", 8.56, 8.42, 10.34, 13.62),
              ("Opus\nlow", 8.46, 8.21, 5.37, 7.39), ("Sonnet\nhigh", 8.71, 8.77, 5.95, 7.23)]
    go = [("Opus\nmedium", 6.92, 6.94, 15.84, 17.46), ("Opus\nlow", 6.42, 6.39, 7.49, 8.88),
          ("Sonnet\nhigh", 7.33, 7.25, 2.93, 3.04)]
    def judge(rows, title):
        return dict(title=title, sub="judge score, 1-10 (under 0.75 apart: level)", better="higher", top=11.5,
                    ticks=(2.5, 5, 7.5, 10), groups=[(l, [(a, "hi", f"{a:.2f}"), (b, "lo", f"{b:.2f}")]) for l, a, b, _, _ in rows])
    def cost(rows, title, top):
        return dict(title=title, sub="the set's runs at API prices", better="lower", top=top,
                    groups=[(l, [(c, "hi", f"${c:.2f}"), (d, "lo", f"${d:.2f}")]) for l, _, _, c, d in rows])
    yield cards.figure(
        "claude-grid-0424", "The Claude path against Claude Code",
        ["tazuna 0.4.24 and Claude Code on the same model and effort, three runs a task and side (2026-12-18/19):",
         "eight work-shape tasks and six merged Go PRs. Judge means within 0.75, lower cost; all 408 shape tests passed on both sides."],
        [judge(shapes, "Shape tasks: quality"), cost(shapes, "Shape tasks: cost", 25),
         judge(go, "Go PRs: quality"), cost(go, "Go PRs: cost", 20.5)],
        2, 250, legend=(("tazuna", "hi"), ("Claude Code", "lo")))
    # The 2026-12-19 own-loop round (CHANGELOG): DeepSeek V4.1 Flash 1214 on Qwen Cloud's coding plan; judge as above
    # (judge.own1214-*.astra.jsonl), one pool of all five per task and level; hidden tests from the same runs.
    rows = [("tazuna", 8.46, 8.58, 408, 408, 6.33, 6.22, 58, 55), ("OMP", 8.33, 7.42, 408, 390, 6.36, 6.33, 60, 58),
            ("OpenCode", 8.29, 8.08, 408, 400, 5.92, 6.39, 56, 55), ("pi", 7.88, 8.35, 399, 407, 6.47, 6.08, 57, 52),
            ("Freehand", 7.75, 7.60, 402, 400, 5.83, 6.19, 57, 57)]
    def own(title, k, tk, of):
        return dict(title=title, sub=f"judge score, 1-10; hidden tests passed of {of} below", better="higher", top=11.5,
                    ticks=(2.5, 5, 7.5, 10),
                    groups=[(f"{r[0]}\n{r[tk]}/{of}", [(r[k], "hi" if r[0] == "tazuna" else "lo", f"{r[k]:.2f}")]) for r in rows])
    yield cards.figure(
        "own-loop-0424", "The own loop against other harnesses, one cheap model",
        ["DeepSeek V4.1 Flash through Qwen Cloud's coding plan, every harness at high and at low effort, three runs a",
         "task (2026-12-19). tazuna alone passed every work-shape test at both efforts; on the Go PRs all five are level."],
        [own("Shape tasks, high effort", 1, 3, 408), own("Shape tasks, low effort", 2, 4, 408),
         own("Go PRs, high effort", 5, 7, 72), own("Go PRs, low effort", 6, 8, 72)],
        2, 250)


def charts():
    yield grid("claude-grid")
    yield bars(
        "The own loop against other harnesses, one cheap model",
        ["DeepSeek V4.1 Flash 1017 at high through Qwen Cloud's Token Plan, every harness through the bench relay in the Mac jail",
         "(2026-12-12): minutes for the set, sum of task medians, shorter is better; three runs a task. tazuna 0.4.7's path-change",
         "build, pi 1.7.0, OMP 19.4.0, OpenCode 2.4.3, Freehand 0.1.3. Quality beside each bar: level across all five."],
        [("tazuna's own loop", "hi"), ("the others", "lo")],
        [("Six merged Go PRs", [("OpenCode", 63.8, "lo", "63.8 min, 56/72 tests"), ("Freehand", 61.2, "lo", "61.2 min, 57/72 tests"),
                                ("pi", 53.3, "lo", "53.3 min, 59/72 tests"), ("OMP", 52.5, "lo", "52.5 min, 58/72 tests"),
                                ("tazuna", 27.8, "hi", "27.8 min, 56/72 tests")]),
         ("Eight exercises (builds and data analyses)", [("Freehand", 64.7, "lo", "64.7 min, 407/408 checks"),
                                                         ("OMP", 54.7, "lo", "54.7 min, 408/408 checks"),
                                                         ("OpenCode", 53.6, "lo", "53.6 min, 401/408 checks"),
                                                         ("tazuna", 43.9, "hi", "43.9 min, 408/408 checks"),
                                                         ("pi", 42.5, "lo", "42.5 min, 408/408 checks")])],
        70, (0, 10, 20, 30, 40, 50, 60, 70), lambda t: f"{t} min", "own-loop-qwen")
    yield effort("harnesses")
    yield versions("versions")
    yield bars(
        "Same model: its maker's harness against tazuna",
        ["Minutes per task, shorter is better; four Go PRs, one run each, blind judge (DeepSeek on Mistral's API:",
         "tazuna 0.1.73 against Vibe CLI 3.1 at max; Kimi on SubRouter: tazuna 0.1.4 against Kimi Code 2.4.0)."],
        [("tazuna's own loop", "hi"), ("the maker's harness", "lo")],
        [("DeepSeek V4.1 Flash", [("Mistral Vibe CLI", 21, "lo", "21 min, judge 7.50, 10/11 tests"),
                                  ("tazuna", 7, "hi", "7 min, judge 8.00, 11/11 tests")]),
         ("Kimi K3.1 Pro", [("Kimi Code", 20.5, "lo", "20.5 min, judge 7.25, 11/13 tests"),
                            ("tazuna", 14.25, "hi", "14.3 min, judge 6.88, 11/13 tests")])],
        25, (0, 5, 10, 15, 20, 25), lambda t: f"{t} min", "same-model")
    yield own_effort("own-loop")
    yield bars(
        "Memory on the Mac",
        ["Apple M5 Pro, median of three runs. Idle: process-tree RSS at 5–10 s, before a message, external connections blocked.",
         "Active: sampled peak harness RSS on one tiny Python fix. Haiku 5.5 low on the Claude CLI; DeepSeek Flash 1017 high",
         "on Qwen Cloud for the other active runs. Both workloads measured December 14 after updating the CLIs."],
        [("tazuna", "hi"), ("others", "lo")],
        [("Idle terminal · December 14", [(label, v, color, f"{v:g} MiB") for label, v, color in [
            ("tazuna 0.4.8", 14.4, "hi"), ("Freehand 0.1.5", 55.7, "lo"), ("Codex 0.177.4", 102, "lo"),
            ("pi 1.10.0", 139.7, "lo"), ("Claude Code 2.1.346", 171.7, "lo"), ("OpenCode 2.5.1", 559.8, "lo"),
            ("OMP 19.6.1", 732.5, "lo")]]),
         ("Peak during a fix · December 14", [(label, v, color, f"{v:g} MiB") for label, v, color in [
            ("tazuna 0.4.8 own loop", 18.9, "hi"), ("Freehand 0.1.5", 56.7, "lo"), ("pi 1.10.0", 148.4, "lo"),
            ("tazuna 0.4.8 on claude", 195.5, "hi"), ("Claude Code 2.1.346", 200.6, "lo"),
            ("OpenCode 2.5.1", 464, "lo"), ("OMP 19.6.1", 693.1, "lo")]])],
        800, (0, 200, 400, 600, 800), lambda t: f"{t} MiB", "memory")


def main():
    out_dir = os.path.join(os.path.dirname(os.path.abspath(__file__)), "img")
    os.makedirs(out_dir, exist_ok=True)
    for name, height, parts in charts():
        for theme, colors in THEMES.items():
            body = "\n".join(parts)
            for k, v in colors.items():
                body = body.replace("{" + k + "}", v)
            svg = (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {height}" width="{W}" height="{height}" '
                   f'font-family="{FONT}" role="img" aria-label="{escape(name)}">\n{body}\n</svg>\n')
            with open(os.path.join(out_dir, f"{name}-{theme}.svg"), "w") as f:
                f.write(svg)
            print(f"docs/img/{name}-{theme}.svg")
    import cards
    for name, height, parts in card_charts():
        for theme in cards.THEMES:
            with open(os.path.join(out_dir, f"{name}-{theme}.svg"), "w") as f:
                f.write(cards.render(name, height, parts, theme))
            print(f"docs/img/{name}-{theme}.svg")


if __name__ == "__main__":
    main()
