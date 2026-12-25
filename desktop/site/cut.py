#!/usr/bin/env python3
"""What screens.mjs (the phone) and window.mjs (the desktop) took, as the site uses it: the pictures small (AVIF). One that is not in TAKEN stays as it is.
  uv run --with pillow python3 desktop/site/cut.py TAKEN"""
import sys
from pathlib import Path
from PIL import Image
taken, here = Path(sys.argv[1]), Path(__file__).parent
(here / "img").mkdir(exist_ok=True)
for taken_as, name, width in [("desk-talk", "talk", 2240), ("desk-side", "side", 2240), ("desk-review", "review", 2240), ("desk-automations", "automations", 2240), ("desk-models", "models", 2240), ("desk-usage", "usage", 2240), ("phone", "phone", 786)]:
    for look in ("light", "dark"):
        if not (taken / f"{taken_as}-{look}.png").exists():
            continue
        im = Image.open(taken / f"{taken_as}-{look}.png").convert("RGB")
        im.resize((width, round(im.height * width / im.width)), Image.LANCZOS).save(here / "img" / f"{name}-{look}.avif", quality=52, speed=2)
print({p.name: p.stat().st_size for p in sorted((here / "img").iterdir())})
