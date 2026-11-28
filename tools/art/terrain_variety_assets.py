#!/usr/bin/env python3
"""Cut the three generated S2 contact sheets into transparent map sprites.

Run with PYTHONPATH pointing to Pillow and the raw sheet directory as argument.
The raw sheets and all rejected experiments live outside Git in .progress/terrain-variety.
"""
import sys
from pathlib import Path

from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parents[2]
FAMILIES = {
    'mountains': ['ridge-lone', 'ridge-left', 'ridge-double', 'ridge-triple', 'ridge-right', 'ridge-foothill'],
    'forests': ['wood-conifer', 'wood-broadleaf', 'wood-mixed', 'wood-sparse', 'wood-scrub', 'wood-upland'],
    'hills': ['downs-long', 'downs-rocky', 'downs-twin', 'downs-dry', 'downs-ridge', 'downs-knoll'],
}


def cut(raw: Path, family: str):
    atlas = Image.open(raw / f'{family}.png').convert('RGBA')
    if atlas.size != (1536, 1024):
        raise ValueError(f'{family}: expected a 1536x1024 three-by-two sheet, got {atlas.size}')
    for index, name in enumerate(FAMILIES[family]):
        col, row = index % 3, index // 3
        cell = atlas.crop((col * 512, row * 512, (col + 1) * 512, (row + 1) * 512))
        alpha = cell.getchannel('A').point(lambda a: 0 if a < 32 else a)
        box = alpha.getbbox()
        if not box:
            raise ValueError(f'{family}/{name}: empty cell')
        cell.putalpha(alpha)
        subject = cell.crop(box)
        # All pieces share a bottom baseline. Retain the original silhouette proportions.
        limit_h = 205 if family == 'forests' else 196 if family == 'mountains' else 130
        subject.thumbnail((235, limit_h), Image.Resampling.LANCZOS)
        if family == 'hills' and subject.height < 110:
            subject = subject.resize((subject.width, 110), Image.Resampling.LANCZOS)
        large = Image.new('RGBA', (256, 256))
        large.alpha_composite(subject, ((256 - subject.width) // 2, 225 - subject.height))
        for size in (128, 256):
            out = ROOT / 'app/public/terrain' / family / str(size) / f'{name}.png'
            out.parent.mkdir(parents=True, exist_ok=True)
            image = large if size == 256 else large.resize((128, 128), Image.Resampling.LANCZOS)
            image.save(out, optimize=True)
            print(out)


def cut_beds(raw: Path):
    atlas = Image.open(raw / 'mountain-beds.png').convert('RGBA')
    if atlas.size != (1536, 1024):
        raise ValueError(f'mountain beds: expected 1536x1024, got {atlas.size}')
    for index in range(4):
        col, row = index % 2, index // 2
        cell = atlas.crop((col * 768, row * 512, (col + 1) * 768, (row + 1) * 512))
        alpha = cell.getchannel('A').point(lambda a: 0 if a < 32 else a)
        cell.putalpha(alpha)
        subject = cell.crop(alpha.getbbox())
        # A broad, low base becomes a filled rocky mass at 36 px radius.
        subject = subject.resize((242, 190), Image.Resampling.LANCZOS)
        large = Image.new('RGBA', (256, 256))
        shore = [(-2, 1), (2, -2), (0, 2), (3, -1)][index]
        ImageDraw.Draw(large).polygon([
            (128 + shore[0], 18), (217, 66 + shore[1]), (229, 179),
            (128 + shore[1], 241), (27, 183), (37, 67 + shore[0]),
        ], fill=(155, 151, 138, 114))
        large.alpha_composite(subject, (7, 225 - subject.height))
        for size in (128, 256):
            out = ROOT / 'app/public/terrain/mountains' / str(size) / f'ridge-bed-0{index + 1}.png'
            image = large if size == 256 else large.resize((128, 128), Image.Resampling.LANCZOS)
            image.save(out, optimize=True)
            print(out)


if __name__ == '__main__':
    raw = Path(sys.argv[1])
    for family in sys.argv[2:] or FAMILIES:
        cut(raw, family)
    if 'mountains' in (sys.argv[2:] or FAMILIES):
        cut_beds(raw)
