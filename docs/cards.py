"""Column charts in cards, in the style of model-release benchmark charts: one card per measure, tazuna's columns in
blue (a soft gradient), the others in gray, the value on top of each column and "higher/lower is better" on the card.
Light and dark versions; the SVGs are transparent around the cards and sit on GitHub's page colours.
Used by docs/charts.py and docs/pc_0424.py. Palette: the validated blue/gray pair of charts.py (identity never rests on
colour alone: tazuna's name is bold and its value printed).
"""

from xml.sax.saxutils import escape

THEMES = {
    "light": dict(ink="#1f2328", ink2="#59636e", muted="#818b98", card="#f6f8fa", edge="#d1d9e0", grid="#e3e8ee",
                  hi="#2a78d6", hi2="#5b9ef0", lo="#a3a9b1", lo2="#bcc1c7", tag="#eaeef2"),
    "dark": dict(ink="#f0f6fc", ink2="#9198a1", muted="#768390", card="#151b23", edge="#2a313c", grid="#232a33",
                 hi="#3987e5", hi2="#6aa8f5", lo="#545d68", lo2="#656d79", tag="#212830"),
}
FONT = "system-ui,-apple-system,'Segoe UI',Helvetica,Arial,sans-serif"


def t(x, y, s, size=12, fill="ink", anchor="start", weight=400, extra=""):
    return (f'<text x="{x:.1f}" y="{y:.1f}" font-size="{size}" font-weight="{weight}" text-anchor="{anchor}" '
            f'fill="{{{fill}}}"{extra}>{escape(str(s))}</text>')


def column(x, w, y0, y1, color):
    """A column from the baseline y0 up to y1, its top corners rounded (4px), the base square."""
    h = max(y0 - y1, 0.5)
    r = min(4, w / 2, h)
    return (f'<path d="M{x:.1f},{y0:.1f} V{y0 - h + r:.1f} Q{x:.1f},{y0 - h:.1f} {x + r:.1f},{y0 - h:.1f} '
            f'H{x + w - r:.1f} Q{x + w:.1f},{y0 - h:.1f} {x + w:.1f},{y0 - h + r:.1f} V{y0:.1f} Z" '
            f'fill="url(#g-{color})"/>')


def card(x, y, w, h, p):
    """One card: p = dict(title, sub, better, groups=[(label, [(value, color, text)]), ...], top, ticks)."""
    out = [f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="12" fill="{{card}}" stroke="{{edge}}" stroke-width="1"/>',
           t(x + 18, y + 28, p["title"], 14, "ink", weight=650)]
    tag = ("↑ higher is better" if p["better"] == "higher" else "↓ lower is better")
    tw = 6.6 * len(tag) + 14
    out.append(f'<rect x="{x + w - 18 - tw:.1f}" y="{y + 14}" width="{tw:.1f}" height="21" rx="10.5" fill="{{tag}}"/>')
    out.append(t(x + w - 18 - tw / 2, y + 28.5, tag, 10.5, "ink2", "middle", 500))
    if p.get("sub"):
        out.append(t(x + 18, y + 47, p["sub"], 11.5, "ink2"))
    groups = p["groups"]
    left, right = x + 18, x + w - 18
    base = y + h - (44 if any(g[0] for g in groups) else 18)
    plot_top = y + (78 if p.get("sub") else 60)
    top = p["top"]
    sy = lambda v: base - (base - plot_top) * v / top
    for tick in p.get("ticks", ()):
        out.append(f'<line x1="{left}" x2="{right}" y1="{sy(tick):.1f}" y2="{sy(tick):.1f}" stroke="{{grid}}" stroke-width="1" stroke-dasharray="2 4"/>')
    out.append(f'<line x1="{left}" x2="{right}" y1="{base:.1f}" y2="{base:.1f}" stroke="{{edge}}" stroke-width="1"/>')
    n = len(groups)
    slot = (right - left) / n
    for i, (label, bars) in enumerate(groups):
        k = len(bars)
        bw = min(46 if k == 1 else 30, (slot - 14 - 3 * (k - 1)) / k)
        gx = left + slot * i + (slot - (bw * k + 3 * (k - 1))) / 2
        for j, (value, color, text) in enumerate(bars):
            bx = gx + j * (bw + 3)
            out.append(column(bx, bw, base, sy(value), color))
            out.append(t(bx + bw / 2, sy(value) - 7, text, 11.5 if k == 1 else 10.5, "ink" if color == "hi" else "ink2",
                         "middle", 700 if color == "hi" else 500))
        if label:
            bold = any(c == "hi" for _, c, _ in bars) and k == 1
            lines = label.split("\n")
            for li, line in enumerate(lines):
                out.append(t(left + slot * i + slot / 2, base + 18 + 14 * li, line, 11.5, "ink" if bold else "ink2",
                             "middle", 650 if bold else 400))
    return out


def figure(name, title, sub, cards, cols, card_h, legend=(("tazuna", "hi"), ("the others", "lo")), width=760):
    """cards laid out in `cols` columns; returns (name, height, svg body parts with {colour} placeholders)."""
    out = [t(2, 22, title, 18, "ink", weight=700)]
    for i, line in enumerate(sub):
        out.append(t(2, 44 + 17 * i, line, 12.5, "ink2"))
    lx = width - 2
    for label, color in reversed(legend):
        lw = 7.4 * len(label) + 24
        lx -= lw
        out.append(f'<rect x="{lx:.1f}" y="11" width="12" height="12" rx="3" fill="url(#g-{color})"/>')
        out.append(t(lx + 17, 21.5, label, 12, "ink2"))
    gap = 14
    cw = (width - 4 - gap * (cols - 1)) / cols
    y0 = 44 + 17 * len(sub) + 14
    rows = (len(cards) + cols - 1) // cols
    for i, p in enumerate(cards):
        cx = 2 + (i % cols) * (cw + gap)
        cy = y0 + (i // cols) * (card_h + gap)
        out += card(cx, cy, cw, card_h, p)
    return name, y0 + rows * (card_h + gap), out


def render(name, height, parts, theme, width=760, *, palette=None, font=FONT, font_css=""):
    c = THEMES[theme] if palette is None else palette
    style = f"<style>{font_css}</style>" if font_css else ""
    defs = "".join(f'<linearGradient id="g-{k}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{c[k + "2"]}"/>'
                   f'<stop offset="1" stop-color="{c[k]}"/></linearGradient>' for k in ("hi", "lo"))
    body = "\n".join(parts)
    for k, v in c.items():
        body = body.replace("{" + k + "}", v)
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} {height}" width="{width}" height="{height}" '
            f'font-family="{font}" role="img" aria-label="{escape(name)}">{style}\n<defs>{defs}</defs>\n{body}\n</svg>\n')
