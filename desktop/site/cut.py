#!/usr/bin/env python3
"""What screens.mjs took, as the site uses it: the pictures small (AVIF).
  uv run --with pillow python3 desktop/site/cut.py TAKEN"""
import sys
from pathlib import Path
from PIL import Image
taken, here = Path(sys.argv[1]), Path(__file__).parent
for name, width in [("window", 2240), ("review", 2240), ("phone", 786)]:
    for look in ("light", "dark"):
        im = Image.open(taken / f"{name}-{look}.png").convert("RGB")
        if name == "review":  # (its sheet, as far as the change goes)
            im = im.crop((492, 0, 2560, 1010))
        im.resize((width, round(im.height * width / im.width)), Image.LANCZOS).save(here / "img" / f"{name}-{look}.avif", quality=58, speed=2)
print({p.name: p.stat().st_size for p in sorted((here / "img").iterdir())})
