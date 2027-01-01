#!/usr/bin/env python3
"""Cut generated specimen sheets into the terrain primitive library.

Usage: terrain_library_assets.py RAW_DIR [--sheet OUT_PREFIX]

RAW_DIR holds the image-generated sheets (kept outside Git): trees-<species>.png
(grids painted on plain white, keyed here). Tree sprites go to app/public/terrain/library/trees/
(64 px plus 128 px masters in trees/128/).
"""
import argparse
import random
import statistics
import sys
from pathlib import Path

from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parents[2]
LIB = ROOT / 'app/public/terrain/library'
VELLUM = '#ece4ce'
# species: (grid cols, rows, tallest tree height in the 128 px master)
TREES = {'conifer': (4, 3, 114), 'broadleaf': (4, 3, 104), 'scrub': (4, 3, 78), 'bare': (3, 2, 104)}


def key_white(sheet: Image.Image, lo: float = 18, hi: float = 52) -> Image.Image:
    """Key a painting off its plain light background, unmixing the soft edge colour."""
    flat = Image.new('RGBA', sheet.size, (255, 255, 255, 255))
    flat.alpha_composite(sheet.convert('RGBA'))
    px = list(flat.convert('RGB').get_flattened_data())
    w, h = sheet.size
    ring = px[:w * 4] + px[-w * 4:]
    bg = tuple(statistics.median(p[c] for p in ring) for c in range(3))
    out = []
    for p in px:
        a = min(1.0, max(0.0, (sum((p[c] - bg[c]) ** 2 for c in range(3)) ** .5 - lo) / (hi - lo)))
        out.append((0, 0, 0, 0) if a == 0 else
                   tuple(max(0, min(255, round(bg[c] + (p[c] - bg[c]) / a))) for c in range(3)) + (round(a * 255),))
    keyed = Image.new('RGBA', sheet.size)
    keyed.putdata(out)
    return keyed


def subjects(sheet: Image.Image, cols: int, rows: int):
    w, h = sheet.width / cols, sheet.height / rows
    for i in range(cols * rows):
        c, r = i % cols, i // cols
        cell = sheet.crop((round(c * w), round(r * h), round((c + 1) * w), round((r + 1) * h)))
        # Drop specks: a pixel needs real coverage to count toward the subject's box.
        box = cell.getchannel('A').point(lambda a: 255 if a > 96 else 0).getbbox()
        if box:
            yield cell.crop(box)


def cut_trees(raw: Path):
    for species, (cols, rows, tallest) in TREES.items():
        src = raw / f'trees-{species}.png'
        if not src.exists():
            print(f'skip {species}: no {src.name}')
            continue
        sheet = key_white(Image.open(src))
        found = list(subjects(sheet, cols, rows))
        # One scale per species keeps the relative sizes the sheet painted.
        scale = tallest / max(s.height for s in found)
        for n, s in enumerate(found, 1):
            k = min(scale, 112 / s.width)
            s = s.resize((max(1, round(s.width * k)), max(1, round(s.height * k))), Image.Resampling.LANCZOS)
            master = Image.new('RGBA', (128, 128))
            master.alpha_composite(s, ((128 - s.width) // 2, 124 - s.height))
            for size, folder in ((128, LIB / 'trees/128'), (64, LIB / 'trees')):
                folder.mkdir(parents=True, exist_ok=True)
                out = master if size == 128 else master.resize((64, 64), Image.Resampling.LANCZOS)
                # Resampling ringing leaves alpha 1-3 specks; keep the empty margin truly empty.
                out.putalpha(out.getchannel('A').point(lambda a: 0 if a < 4 else a))
                out.save(folder / f'{species}-{n:02d}.png', optimize=True)
        print(f'{species}: {len(found)} trees')


def check():
    bad = []
    for p in sorted((LIB / 'trees').rglob('*.png')):
        im = Image.open(p).convert('RGBA')
        a = im.getchannel('A')
        w, h = im.size
        if any(a.getpixel(xy) for xy in ((0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1))):
            bad.append(f'{p.name}: opaque corner')
        if any(a.getpixel((x, 0)) or a.getpixel((0, x)) or a.getpixel((w - 1, x)) for x in range(w)):
            bad.append(f'{p.relative_to(LIB)}: touches the top or side edge')
    print('checks:', 'all passed' if not bad else bad)
    return not bad


def contact_sheet(prefix: Path):
    trees = sorted((LIB / 'trees').glob('*.png'))
    for s in (1, 2):
        cell, cols, grove = 72 * s, 12, 200 * s
        rows = (len(trees) + cols - 1) // cols
        sheet = Image.new('RGBA', (cols * cell + 32 * s, rows * (cell + 14 * s) + grove + 40 * s), VELLUM)
        d = ImageDraw.Draw(sheet)
        for i, p in enumerate(trees):
            im = Image.open(LIB / 'trees/128' / p.name if s == 2 else p).convert('RGBA')
            x, y = 16 * s + (i % cols) * cell, 16 * s + (i // cols) * (cell + 14 * s)
            sheet.alpha_composite(im, (x + (cell - im.width) // 2, y))
            d.text((x, y + im.height), p.stem, fill='#6b6350')
        # Scattered groves: the same sprites overlapping by the hundred, sorted back to front.
        rng = random.Random(7)
        y0 = 24 * s + rows * (cell + 14 * s)
        bands = [('conifer',), ('broadleaf', 'conifer'), ('scrub', 'bare')]
        band_w = (sheet.width - 64 * s) // 3
        stamps = []
        for b, kinds in enumerate(bands):
            pool = [p for p in trees if p.stem.split('-')[0] in kinds]
            for _ in range(150 if pool else 0):
                x = 16 * s + b * (band_w + 16 * s) + rng.uniform(0, band_w - 40 * s)
                y = y0 + rng.uniform(0, grove - 44 * s)
                stamps.append((y, x, rng.choice(pool), rng.random() < .5))
        for y, x, p, flip in sorted(stamps):
            im = Image.open(p).convert('RGBA').resize((40 * s, 40 * s), Image.Resampling.LANCZOS)
            sheet.alpha_composite(im.transpose(Image.Transpose.FLIP_LEFT_RIGHT) if flip else im, (round(x), round(y)))
        out = Path(f'{prefix}-{s}x.png')
        sheet.convert('RGB').save(out, optimize=True)
        print(out)


if __name__ == '__main__':
    ap = argparse.ArgumentParser()
    ap.add_argument('raw', type=Path)
    ap.add_argument('--sheet', type=Path)
    args = ap.parse_args()
    cut_trees(args.raw)
    ok = check()
    if args.sheet:
        contact_sheet(args.sheet)
    sys.exit(0 if ok else 1)
