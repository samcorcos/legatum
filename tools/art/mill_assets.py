#!/usr/bin/env python3
"""Cut the Lumber Mill's and Mine's generated sheets into map sprites.

Usage: mill_assets.py RAW_DIR

Each sheet present in RAW_DIR is cut; missing sheets are skipped.

RAW_DIR holds the image-generated sheets (kept outside Git, prompts in
app/public/terrain/library/PROMPTS.md): logs-sheet.png (8 log stacks, 4x2, on plain white) and
sawmill-sheet.png (4 sawmills, 2x2, on plain white). They are keyed and cut like the tree library and
written to app/public/terrain/library/mill/: logs-NN.png and sawmill-NN.png, bottom-aligned on a
transparent canvas.
"""
import sys
from pathlib import Path

from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
from terrain_library_assets import LIB, key_white, subjects  # noqa: E402

# sheet: (grid cols, rows, canvas width px, subjects kept (1-based), output folder, output stem)
SHEETS = {
    'logs-sheet.png': (4, 2, 96, [1, 2, 3, 4, 5, 6, 7, 8], 'mill', 'logs'),
    # The first sawmill turns a water wheel; a forest hex has no stream for it, so it is left out.
    'sawmill-sheet.png': (2, 2, 160, [2, 3, 4], 'mill', 'sawmill'),
}
# Loose mine and quarry pieces, painted like the towns and scattered over the land. One scale for the whole sheet keeps
# the sizes the painter gave them (the widest working becomes 184 px); each piece keeps its own canvas width.
LOOSE_PIECES = [
    ('mine', 'pieces-sheet.png', 4, 3, 184, 'works', {'works': [1, 2, 3, 4], 'heap': [5, 6, 7, 8], 'detail': [9, 10, 11, 12]}),
    ('quarry', 'quarry-sheet.png', 4, 3, 184, 'work', {'cut': [1, 2, 3, 4], 'block': [5, 6, 7, 8], 'work': [9, 10, 11, 12]}),
    ('pasture', 'pasture-sheet.png', 4, 3, 184, 'pen', {'pen': [1, 2, 3, 4], 'shelter': [5, 6, 7, 8], 'detail': [9, 10, 11, 12]}),
    ('saltpetre', 'saltpetre-sheet.png', 4, 3, 184, 'shed', {'bed': [1, 2, 3, 4], 'shed': [5, 6, 7, 8], 'detail': [9, 10, 11, 12]}),
    ('oil', 'oil-sheet.png', 4, 3, 184, 'tank', {'rig': [1, 2, 3, 4], 'tank': [5, 6, 7, 8], 'detail': [9, 10, 11, 12]}),
    ('quartz', 'quartz-sheet.png', 4, 3, 184, 'shed', {'heap': [1, 2, 3, 4], 'shed': [5, 6, 7, 8], 'detail': [9, 10, 11, 12]}),
]


def banded_subjects(sheet: Image.Image, cols: int, rows: int):
    """Like subjects(), but rows split at the sheet's empty bands: tall pieces may cross the even grid line."""
    alpha = sheet.getchannel('A').point(lambda a: 255 if a > 20 else 0)
    filled = [alpha.crop((0, y, sheet.width, y + 1)).getbbox() is not None for y in range(sheet.height)]
    gaps, start = [], None
    for y, f in enumerate(filled + [True]):
        if not f and start is None:
            start = y
        elif f and start is not None:
            if 0 < start and y < sheet.height:
                gaps.append((start + y) // 2)
            start = None
    if len(gaps) != rows - 1:
        raise SystemExit(f'expected {rows - 1} empty bands between rows, found {len(gaps)}')
    edges = [0, *gaps, sheet.height]
    for r in range(rows):
        band = sheet.crop((0, edges[r], sheet.width, edges[r + 1]))
        yield from subjects(band, cols, 1)


def pale(r: int, g: int, b: int) -> bool:
    """Near-white and unsaturated: what is left of a painted 'soft contact shadow' after the white key."""
    return 0.299 * r + 0.587 * g + 0.114 * b > 205 and max(r, g, b) - min(r, g, b) < 40


def umber_shadow(im: Image.Image) -> Image.Image:
    """Repaint the pale smear the generator leaves at a piece's foot as a faint dark umber contact shadow,
    so the piece sits on the hill instead of on a white underline."""
    px = im.load()
    for y in range(im.height):
        for x in range(im.width):
            r, g, b, a = px[x, y]
            if 0 < a < 220 and pale(r, g, b):
                px[x, y] = (62, 48, 34, a * 2 // 5)
    return im


def cut(raw: Path):
    for name, (cols, rows, width, keep, folder, stem) in SHEETS.items():
        if not (raw / name).exists():
            print(f'skip {name}')
            continue
        OUT = LIB / folder
        OUT.mkdir(parents=True, exist_ok=True)
        found = list(subjects(key_white(Image.open(raw / name)), cols, rows))
        scale = (width - 8) / max(found[i - 1].width for i in keep)
        for n, i in enumerate(keep, 1):
            s = found[i - 1]
            s = s.resize((max(1, round(s.width * scale)), max(1, round(s.height * scale))), Image.Resampling.LANCZOS)
            canvas = Image.new('RGBA', (width, s.height + 6))
            canvas.alpha_composite(s, ((width - s.width) // 2, 2))
            canvas.putalpha(canvas.getchannel('A').point(lambda a: 0 if a < 4 else a))
            canvas.save(OUT / f'{stem}-{n:02d}.png', optimize=True)
        print(f'{stem}: {len(keep)} of {len(found)}')
    for folder, name, cols, rows, widest, ref_stem, groups in LOOSE_PIECES:
        if not (raw / name).exists():
            print(f'skip {name}')
            continue
        out = LIB / folder
        out.mkdir(parents=True, exist_ok=True)
        found = list(banded_subjects(key_white(Image.open(raw / name)), cols, rows))
        scale = widest / max(found[i - 1].width for i in groups[ref_stem])
        for stem, keep in groups.items():
            for n, i in enumerate(keep, 1):
                s = found[i - 1]
                s = s.resize((max(1, round(s.width * scale)), max(1, round(s.height * scale))), Image.Resampling.LANCZOS)
                canvas = Image.new('RGBA', (s.width + 8, s.height + 6))
                canvas.alpha_composite(s, (4, 2))
                canvas.putalpha(canvas.getchannel('A').point(lambda a: 0 if a < 4 else a))
                canvas = umber_shadow(canvas)
                canvas.save(out / f'{stem}-{n:02d}.png', optimize=True)
            print(f'{folder} {stem}: {len(keep)}')


if __name__ == '__main__':
    cut(Path(sys.argv[1]))
