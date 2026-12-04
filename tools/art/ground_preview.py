#!/usr/bin/env python3
"""Compare open-ground passes at game scale using Pillow only.

The pass-2 reference sheets are made before retiring its sprites and kept outside
Git. Use --pass2-dir to point to those sheets when regenerating these comparisons.
"""
import argparse
import math
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter

REPO = Path(__file__).resolve().parents[2]
GROUND = REPO / 'app/public/terrain/ground'
COLORS = {'grassland': '#b3bf85', 'plains': '#d8cb93', 'desert': '#e8d4a0', 'forest': '#8ea473'}
MASK32 = 0xffffffff


def rnd(a: int, b: int, salt: int) -> float:
    i, j, s = a * 7 + 13, b * 11 + 5, salt + 101
    h = (i * 374761393 + j * 668265263 + s * 982451653) & MASK32
    h = ((h ^ (h >> 13)) * 1274126177) & MASK32
    h ^= h >> 16
    return h / 4294967296


def hex_points(cx, cy, radius):
    return [(cx + math.cos(math.radians(60 * k - 30)) * radius,
             cy + math.sin(math.radians(60 * k - 30)) * radius) for k in range(6)]


def painted_points(cx, cy, radius, scale):
    """Shared world-position nudges approximate terrain.ts::wobblyHex."""
    corners = hex_points(cx, cy, radius)
    points = []
    for edge in range(6):
        ax, ay = corners[edge]
        bx, by = corners[(edge + 1) % 6]
        for step in range(4):
            x = ax + (bx - ax) * step / 4
            y = ay + (by - ay) * step / 4
            keyx = round(x / (3 * scale))
            keyy = round(y / (3 * scale))
            points.append((x + (rnd(keyx, keyy, 71) - .5) * 9 * scale,
                           y + (rnd(keyx, keyy, 72) - .5) * 9 * scale))
    return points


def centre(c, r, scale):
    radius = 36 * scale
    return (12 * scale + math.sqrt(3) * radius * (c + .5 * (r & 1)) + math.sqrt(3) * radius / 2,
            12 * scale + radius + 1.5 * radius * r)


def dimensions(scale):
    radius = 36 * scale
    return round(7.5 * math.sqrt(3) * radius + 24 * scale), round(8 * radius + 24 * scale)


def forest_tiles(c, r):
    return 1 <= r <= 3 and (c >= 5 or c == 4 and r == 2)


def mixed_kind(c, r):
    if forest_tiles(c, r):
        return 'forest'
    if r >= 3 and c >= 3:
        return 'desert'
    if c >= 3:
        return 'plains'
    return 'grassland'


def tile_texture(kind, scale, size):
    tile = Image.open(GROUND / kind / 'texture-1024.png').convert('RGB')
    if scale != 1:
        tile = tile.resize((1024 * scale, 1024 * scale), Image.Resampling.BILINEAR)
    image = Image.new('RGB', size)
    for y in range(0, size[1], tile.height):
        for x in range(0, size[0], tile.width):
            image.paste(tile, (x, y))
    return image


def feature(image, kind, c, r, scale):
    kinds = ['grassland', 'plains', 'desert']
    salt = 901 + kinds.index(kind)
    score = rnd(c, r, salt)
    if score >= .2:
        return
    near = ([(1, 0), (1, 1), (0, 1), (-1, 0), (0, -1), (1, -1)] if r & 1 else
            [(1, 0), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1)])
    if any(rnd(c + dc, r + dr, salt) < score for dc, dr in near):
        return
    angle = rnd(c, r, 902) * math.tau
    radius = 15 + rnd(c, r, 903) * 4
    cx, cy = centre(c, r, scale)
    file = 'desert/256/desert-1.png' if kind == 'desert' else 'plains/256/tree-no-patch.png'
    sprite = Image.open(GROUND / file).convert('RGBA')
    side = round((29 if kind == 'desert' else 27) * 36 / 27 * scale)
    sprite = sprite.resize((side, side), Image.Resampling.LANCZOS)
    sprite.putalpha(sprite.getchannel('A').point(lambda a: round(a * .72)))
    image.alpha_composite(sprite, (round(cx + math.cos(angle) * radius * 36 / 27 * scale - side / 2),
                                   round(cy + math.sin(angle) * radius * 36 / 27 * scale - side / 2)))


def draw_forest(image, scale):
    sprites = [Image.open(REPO / 'app/public/terrain/forests' /
                          ('128' if scale == 1 else '256') / f'forest-mixed-0{n}.png').convert('RGBA')
               for n in (1, 2, 3)]
    for r in range(5):
        for c in range(7):
            if not forest_tiles(c, r):
                continue
            cx, cy = centre(c, r, scale)
            for n, (dx, dy) in enumerate(((-11, -6), (11, 6))):
                side = 48 * scale
                sprite = sprites[(c + r + n) % 3].resize((side, side), Image.Resampling.LANCZOS)
                image.alpha_composite(sprite, (round(cx + dx * scale - side / 2),
                                               round(cy + dy * scale - side / 2)))


def furniture(image, scale):
    for path, c, r, side in [('app/src/assets/units/spearman-64.png', 2, 2, 48),
                             ('app/src/assets/resources/wheat-64.png', 3, 3, 32)]:
        sprite = Image.open(REPO / path).convert('RGBA')
        sprite = sprite.resize((side * scale, side * scale), Image.Resampling.LANCZOS)
        cx, cy = centre(c, r, scale)
        image.alpha_composite(sprite, (round(cx - sprite.width / 2), round(cy - sprite.height / 2)))


def render(scale, kind_at, with_forest=False, with_furniture=False):
    size = dimensions(scale)
    radius = 36 * scale
    # Approximate the renderer's narrow biome feather and explored-ground clip.
    field = Image.new('RGB', size, '#eee7d2')
    base = ImageDraw.Draw(field)
    extent = Image.new('L', size)
    extent_draw = ImageDraw.Draw(extent)
    masks = {kind: Image.new('L', size) for kind in COLORS if kind != 'forest'}
    draws = {kind: ImageDraw.Draw(mask) for kind, mask in masks.items()}
    for r in range(5):
        for c in range(7):
            kind = kind_at(c, r)
            cx, cy = centre(c, r, scale)
            points = hex_points(cx, cy, radius + 1 * scale)
            base.polygon(points, fill=COLORS[kind])
            extent_draw.polygon(hex_points(cx, cy, radius + .2 * scale), fill=255)
            if kind in masks:
                draws[kind].polygon(painted_points(cx, cy, radius + .3 * scale, scale), fill=255)
    field = field.filter(ImageFilter.GaussianBlur(2 * scale))
    # Open-ground texture is sampled once in world space; each kind's union mask is
    # feathered, so same-kind edges disappear and unlike kinds meet softly.
    for kind, mask in masks.items():
        feather = mask.filter(ImageFilter.GaussianBlur(2.4 * scale))
        feather = feather.point(lambda v: round(v * .9))
        field = Image.composite(tile_texture(kind, scale, size), field, feather)
    field = Image.composite(field, Image.new('RGB', size, '#eee7d2'), extent)
    image = field.convert('RGBA')
    if with_forest:
        draw_forest(image, scale)
    for r in range(5):
        for c in range(7):
            kind = kind_at(c, r)
            if kind != 'forest':
                feature(image, kind, c, r, scale)
    grid = Image.new('RGBA', size)
    d = ImageDraw.Draw(grid)
    for r in range(5):
        for c in range(7):
            cx, cy = centre(c, r, scale)
            points = hex_points(cx, cy, radius)
            d.line(points + [points[0]], fill=(77, 74, 53, 36), width=scale)
    image.alpha_composite(grid)
    if with_furniture:
        furniture(image, scale)
    return image.convert('RGB')


def references(path, kind, scale):
    sheet = Image.open(path / f'{kind}-{scale}x.png').convert('RGB')
    w, h = dimensions(scale)
    return sheet.crop((0, 30 * scale, w, h + 30 * scale)), sheet.crop((w + 12 * scale, 30 * scale,
                                                                      2 * w + 12 * scale, h + 30 * scale))


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--out-dir', type=Path, required=True)
    parser.add_argument('--pass2-dir', type=Path)
    args = parser.parse_args()
    args.out_dir.mkdir(parents=True, exist_ok=True)
    reference = args.pass2_dir or args.out_dir / 'pass2-reference'
    for kind in ('grassland', 'plains', 'desert'):
        for scale in (1, 2):
            old, pass2 = references(reference, kind, scale)
            plain = render(scale, lambda _c, _r: kind)
            forest = render(scale, lambda c, r: 'forest' if forest_tiles(c, r) else kind,
                            with_forest=True, with_furniture=True)
            gap, title = 12 * scale, 30 * scale
            sheet = Image.new('RGB', (old.width * 4 + gap * 3, old.height + title), '#eee7d2')
            for n, panel in enumerate((old, pass2, plain, forest)):
                x = n * (old.width + gap)
                sheet.paste(panel, (x, title))
                ImageDraw.Draw(sheet).text((x + 8 * scale, 8 * scale),
                                           ('Old', 'Pass 2', 'Pass 3', 'Pass 3 with forest, unit, resource')[n],
                                           fill='#494537')
            path = args.out_dir / f'{kind}-{scale}x.png'
            sheet.save(path, optimize=True)
            print(path)
    for scale in (1, 2):
        mixed = render(scale, mixed_kind, with_forest=True, with_furniture=True)
        path = args.out_dir / f'mixed-{scale}x.png'
        mixed.save(path, optimize=True)
        print(path)


if __name__ == '__main__':
    main()
