#!/usr/bin/env python3
"""What screens.mjs took, as the site uses it: the pictures small (AVIF), the terminal as text.
  uv run --with pillow python3 desktop/site/cut.py TAKEN"""
import html, re, sys
from pathlib import Path
from PIL import Image
taken, here = Path(sys.argv[1]), Path(__file__).parent
for name, width in [("window", 2240), ("review", 2240), ("phone", 786)]:
    for look in ("light", "dark"):
        im = Image.open(taken / f"{name}-{look}.png").convert("RGB")
        if name == "review":  # (its sheet, as far as the change goes)
            im = im.crop((492, 0, 2560, 1010))
        im.resize((width, round(im.height * width / im.width)), Image.LANCZOS).save(here / "img" / f"{name}-{look}.avif", quality=58, speed=2)
rows = re.findall(r"<div>(.*?)</div>", (taken / "terminal.html").read_text())
out = []
for row in rows:
    runs = []  # [colour, ground, bold, text]
    for style, c in re.findall(r'<i style="([^"]*)">(.*?)</i>', row):
        fg, bg = re.search(r"color:(#\w+)", style), re.search(r"background:(#\w+)", style)
        k = (fg[1], bg[1], "font-weight" in style)
        if html.unescape(c) == " ":  # (a space has no colour of its own, only a ground)
            k = (runs[-1][0][0] if runs and runs[-1][0][1] == bg[1] else "#ddd", bg[1], runs[-1][0][2] if runs and runs[-1][0][1] == bg[1] else False)
        if runs and runs[-1][0] == k: runs[-1][1] += c
        else: runs.append([k, c])
    ground = "#171613"
    while runs and runs[-1][0][1] == ground and not runs[-1][1].strip(): runs.pop()
    line = "".join(t if fg == "#ddd" and bg == ground and not b else f'<i style="color:{fg}{";background:" + bg if bg != ground else ""}{";font-weight:500" if b else ""}">{t}</i>' for (fg, bg, b), t in runs)
    out.append(re.sub(r"^  ", "", line) if line.startswith("  ") else line)
# (the empty rows between what was said and the box are the window's height, not the conversation)
blank = [i for i, l in enumerate(out) if not l.strip()]
out = [re.sub(r" +</i>$", "</i>", l) if "background" not in l.rsplit("<i", 1)[-1] else l for l in out]
out = out[next(i for i, l in enumerate(out) if "▎" in l):]  # (from the message on: what stands above it is this check's own model)
text = "\n".join(out); text = re.sub(r"\n{4,}", "\n\n\n", text).strip("\n")
(here / "terminal.html").write_text(text + "\n")
print(len(text), "characters of terminal;", {p.name: p.stat().st_size for p in sorted((here / "img").iterdir())})
