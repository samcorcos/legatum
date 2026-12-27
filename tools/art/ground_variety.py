#!/usr/bin/env python3
"""Derive quiet, seamless macro variation from the pass-3 painted ground art."""
import math
from pathlib import Path

import web_copies
from PIL import Image, ImageEnhance, ImageStat

ROOT = Path(__file__).resolve().parents[2] / 'assets/terrain-sources/ground'


def match_mean(image, reference):
    means = ImageStat.Stat(image).mean
    wanted = ImageStat.Stat(reference).mean
    return Image.merge('RGB', tuple(ch.point(lambda v, d=round(target - current): max(0, min(255, v + d)))
                                    for ch, current, target in zip(image.split(), means, wanted)))


def seal(image):
    pixels = image.load()
    for y in range(image.height): pixels[image.width - 1, y] = pixels[0, y]
    for x in range(image.width): pixels[x, image.height - 1] = pixels[x, 0]
    return image


def grassland():
    path = ROOT / 'grassland/texture-1024.png'
    source = Image.open(path).convert('RGB')
    turned = source.transpose(Image.Transpose.ROTATE_90)
    # A periodic, broad mask shifts the brush direction across the world without tile seams.
    mask = Image.new('L', source.size)
    data = []
    for y in range(source.height):
        for x in range(source.width):
            wave = math.sin(math.tau * x / 1024 + 0.5 * math.sin(math.tau * y / 1024))
            cross = math.sin(math.tau * y / 1024 + 0.8)
            t = max(0, min(1, 0.5 + 0.48 * wave * cross + 0.17 * math.sin(math.tau * x / 512)))
            # Nearly all of each patch keeps one brush direction; only the join blends.
            t = max(0, min(1, (t - 0.42) / 0.16))
            data.append(round(255 * t * t * (3 - 2 * t)))
    mask.putdata(data)
    out = match_mean(ImageEnhance.Contrast(Image.composite(turned, source, mask)).enhance(0.92), source)
    out = seal(out)
    out.save(ROOT / 'grassland/texture-variety-1024.png', optimize=True)


def desert():
    path = ROOT / 'desert/texture-1024.png'
    source = Image.open(path).convert('RGB')
    out = match_mean(ImageEnhance.Contrast(source).enhance(1.25), source)
    out = seal(out)
    out.save(ROOT / 'desert/texture-variety-1024.png', optimize=True)


if __name__ == '__main__':
    grassland()
    desert()
    web_copies.main()
