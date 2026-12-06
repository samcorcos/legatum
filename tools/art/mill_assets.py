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
    # The squared stone blocks (7) belong to a quarry, not a mine.
    'heaps-sheet.png': (4, 2, 96, [1, 2, 3, 4, 5, 6, 8], 'mine', 'heap'),
    'minehead-sheet.png': (2, 2, 160, [1, 2, 3, 4], 'mine', 'works'),
}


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


if __name__ == '__main__':
    cut(Path(sys.argv[1]))
