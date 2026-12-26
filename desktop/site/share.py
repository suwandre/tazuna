#!/usr/bin/env python3
"""What share.mjs took, as it is used: the picture of a shared link (JPEG: every place that shows links takes it) and the README's (WebP; the terminal moves).
  uv run --with pillow python3 desktop/site/share.py TAKEN DOCS_IMG"""
import json
import sys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path
from PIL import Image, ImageDraw
taken, docs, public = Path(sys.argv[1]), Path(sys.argv[2]), Path(__file__).parent / "public"
public.mkdir(exist_ok=True)
Image.open(taken / "share.png").convert("RGB").save(public / "share.jpg", quality=88, optimize=True, progressive=True)


def keep(im, name, width, **how):
    """As WebP, about twice as wide as the README shows it."""
    im.resize((width, round(im.height * width / im.width)), Image.LANCZOS).save(docs / f"{name}.webp", method=6, **({"quality": 88} | how))


def readme(look):
    keep(Image.open(taken / f"app-{look}.png").convert("RGBA"), f"app-{look}", 1800)
    for name in ("cents", "gone", "tens"):
        keep(Image.open(taken / f"{name}-{look}.png").convert("RGBA"), f"{name}-{look}", 520, quality=92)
    # the banner with the corners and the hairline of a window
    im = Image.open(taken / f"banner-{look}.png").convert("RGBA")
    big = Image.new("L", (im.width * 2, im.height * 2))
    ImageDraw.Draw(big).rounded_rectangle((0, 0, big.width - 1, big.height - 1), 56, fill=255)
    line = Image.new("RGBA", big.size)
    ImageDraw.Draw(line).rounded_rectangle((1, 1, big.width - 2, big.height - 2), 55, outline=(255, 255, 255, 40) if look == "dark" else (0, 0, 0, 36), width=4)
    im = Image.alpha_composite(im, line.resize(im.size, Image.LANCZOS))
    im.putalpha(big.resize(im.size, Image.LANCZOS))
    keep(im, f"banner-{look}", 1800)
    # the terminal at work, every frame as long as share.mjs says. The finished work comes first: where nothing moves, that is what one sees
    files, times = sorted((taken / f"terminal-{look}").glob("*.png")), json.loads((taken / f"terminal-{look}" / "times.json").read_text())
    files, times = [files[-1], *files], [1600, *times[:-1], times[-1] - 1600]
    frames = [(im := Image.open(f).convert("RGBA")).resize((1600, round(im.height * 1600 / im.width)), Image.LANCZOS) for f in files]
    frames[0].save(docs / f"terminal-{look}.webp", save_all=True, append_images=frames[1:], duration=times, loop=0, lossless=True, quality=70, method=4, minimize_size=True)


if __name__ == "__main__":
    with ProcessPoolExecutor(2) as pool:
        list(pool.map(readme, ("light", "dark")))
    print({p.name: p.stat().st_size for p in [public / "share.jpg", *sorted(docs.glob("*-dark.webp")), *sorted(docs.glob("*-light.webp"))]})
