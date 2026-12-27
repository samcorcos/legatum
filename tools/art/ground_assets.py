#!/usr/bin/env python3
"""Grade generated ground paintings and make their opposite edges identical.

The raw image-generated paintings are kept in the pass's progress directory.
This script only prepares game-size repeating assets; it does not paint them.
"""
import argparse
from pathlib import Path

import web_copies
from PIL import Image, ImageStat

GROUND = Path(__file__).resolve().parents[2] / 'assets/terrain-sources/ground'
TARGET = {
    'grassland': (179, 191, 135),
    'plains': (216, 202, 146),
    'desert': (232, 211, 162),
}


def seam_blend(image: Image.Image, width: int) -> Image.Image:
    """Blend paired opposing border strips toward the same pixels at the cut."""
    out = image.load()
    size = image.width
    blend = lambda a, b, weight: tuple(round(v * (1 - weight) + u * weight) for v, u in zip(a, b))
    for i in range(width):
        weight = 0.5 * (1 - i / (width - 1)) ** 2
        for y in range(size):
            left, right = out[i, y], out[size - 1 - i, y]
            out[i, y] = blend(left, right, weight)
            out[size - 1 - i, y] = blend(right, left, weight)
    for i in range(width):
        weight = 0.5 * (1 - i / (width - 1)) ** 2
        for x in range(size):
            top, bottom = out[x, i], out[x, size - 1 - i]
            out[x, i] = blend(top, bottom, weight)
            out[x, size - 1 - i] = blend(bottom, top, weight)
    # Account for intermediate floating-point rounding at the two corners.
    for y in range(size):
        out[size - 1, y] = out[0, y]
    for x in range(size):
        out[x, size - 1] = out[x, 0]
    return image


def prepare(source: Path, target: tuple[int, int, int], contrast: float) -> Image.Image:
    image = Image.open(source).convert('RGB').resize((1024, 1024), Image.Resampling.LANCZOS)
    mean = ImageStat.Stat(image).mean
    channels = image.split()
    graded = [channel.point(lambda value: max(0, min(255, round((value - mean[n]) * contrast + target[n]))))
              for n, channel in enumerate(channels)]
    return seam_blend(Image.merge('RGB', graded), 96)


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument('--source-dir', type=Path, required=True)
    parser.add_argument('--contrast', type=float, default=0.75)
    args = parser.parse_args()
    for kind, target in TARGET.items():
        path = GROUND / kind / 'texture-1024.png'
        image = prepare(args.source_dir / f'{kind}.png', target, args.contrast)
        image.save(path, optimize=True)
        print(path)
    web_copies.main()


if __name__ == '__main__':
    main()
