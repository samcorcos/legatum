#!/usr/bin/env python3
"""Pillow-only game-scale approximation of the 2D terrain layer.

It deliberately uses the shipped PNG sprites and ground textures. It is a review
sheet, not a browser or a pixel-identical port of the canvas renderer.
"""
import argparse
import math
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parents[2]
TERRAIN = ROOT / 'app/public/terrain'
W, H, R = 14, 9, 36
PALETTE = {'Grassland': '#b3bf85', 'Plains': '#d8cb93', 'Desert': '#e8d4a0',
           'Forest': '#93a878', 'Hills': '#b5af7e', 'Mountains': '#b5b5a0'}
MT = {'lone': 'ridge-lone', 'left': 'ridge-left', 'middle': 'ridge-double',
      'high': 'ridge-triple', 'right': 'ridge-right', 'foot': 'ridge-foothill'}
FOREST = ['wood-conifer', 'wood-broadleaf', 'wood-mixed', 'wood-sparse', 'wood-scrub', 'wood-upland']
HILLS = ['downs-long', 'downs-rocky', 'downs-twin', 'downs-dry', 'downs-ridge', 'downs-knoll']


def hash01(a, b, salt):
    x = (a * 374761393 + b * 668265263 + salt * 982451653) & 0xffffffff
    x = ((x ^ (x >> 13)) * 1274126177) & 0xffffffff
    return (x ^ (x >> 16)) / 4294967296


def terrain(c, r):
    mountains = {(3, 2), (4, 2), (5, 2), (6, 2), (6, 3), (7, 3), (8, 3), (9, 4), (10, 4),
                 (1, 6), (2, 6), (12, 1)}
    forest = {(c, r) for r in range(4, 8) for c in range(2, 8)
              if (c, r) not in {(2, 4), (7, 4), (7, 7), (4, 7)}} | {(9, 1), (10, 1), (12, 6), (13, 6)}
    hills = {(2, 2), (3, 3), (4, 3), (5, 3), (7, 2), (8, 2), (8, 4), (9, 3),
             (10, 3), (10, 5), (11, 4), (1, 3), (8, 6), (9, 6)}
    if (c, r) in mountains: return 'Mountains'
    if (c, r) in forest: return 'Forest'
    if (c, r) in hills: return 'Hills'
    if r >= 5 and c >= 9 or r >= 7 and c >= 7: return 'Desert'
    if c >= 7 or r >= 6 and c >= 6: return 'Plains'
    return 'Grassland'


def centre(c, r, s):
    return (s * (32 + math.sqrt(3) * R * (c + .5 * (r & 1) + .5)), s * (32 + R + 1.5 * R * r))


def size(s=1):
    return (round(s * (64 + math.sqrt(3) * R * (W + .5))), round(s * (64 + 2 * R + 1.5 * R * (H - 1))))


def polygon(c, r, jitter=0, s=1):
    x, y = centre(c, r, s)
    return [(x + math.cos(math.radians(60 * k - 30)) * (R + jitter) * s,
             y + math.sin(math.radians(60 * k - 30)) * (R + jitter) * s) for k in range(6)]


def wobbly_polygon(c, r, jitter=0, s=1):
    corners = polygon(c, r, 0, 1)
    cx, cy = centre(c, r, 1)
    factor = (R + jitter) / R
    points = []
    for edge in range(6):
        ax, ay = corners[edge]
        bx, by = corners[(edge + 1) % 6]
        for step in range(4):
            x, y = ax + (bx - ax) * step / 4, ay + (by - ay) * step / 4
            keyx, keyy = round(x / 3), round(y / 3)
            nx = x + (hash01(keyx, keyy, 71) - .5) * 13
            ny = y + (hash01(keyx, keyy, 72) - .5) * 13
            points.append((s * (cx + (nx - cx) * factor), s * (cy + (ny - cy) * factor)))
    return points


def sprite(image, family, name, x, y, side, opacity=1):
    path = TERRAIN / family / '256' / f'{name}.png'
    im = Image.open(path).convert('RGBA').resize((round(side), round(side)), Image.Resampling.LANCZOS)
    if opacity != 1:
        im.putalpha(im.getchannel('A').point(lambda a: round(a * opacity)))
    image.alpha_composite(im, (round(x - im.width / 2), round(y - im.height / 2)))


def ground(stage, s):
    sz = size(s)
    base = Image.new('RGB', sz, '#ece6d4')
    bd = ImageDraw.Draw(base)
    extent = Image.new('L', sz)
    ed = ImageDraw.Draw(extent)
    masks = {k: Image.new('L', sz) for k in ('Grassland', 'Plains', 'Desert')}
    def neighbor(c, r):
        return [(c + dc, r + dr) for dc, dr in
                ([(1, 0), (1, 1), (0, 1), (-1, 0), (0, -1), (1, -1)] if r & 1 else
                 [(1, 0), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1)])
                if 0 <= c + dc < W and 0 <= r + dr < H]
    for r in range(H):
        for c in range(W):
            k = terrain(c, r)
            color = PALETTE[k]
            if stage == 'final' and k in ('Mountains', 'Hills'):
                open_kinds = [terrain(a, b) for a, b in neighbor(c, r) if terrain(a, b) in masks]
                if open_kinds:
                    t = .76 if k == 'Mountains' else .85
                    a = tuple(bytes.fromhex(PALETTE[open_kinds[0]][1:]))
                    b = tuple(bytes.fromhex(color[1:]))
                    color = tuple(round(x * (1 - t) + y * t) for x, y in zip(a, b))
            bd.polygon(polygon(c, r, 1, s), fill=color)
            bd.polygon(wobbly_polygon(c, r, 1, s), fill=color)
            ed.polygon(polygon(c, r, .2, s), fill=255)
            if k in masks: ImageDraw.Draw(masks[k]).polygon(wobbly_polygon(c, r, .3, s), fill=255)
    base = base.filter(ImageFilter.GaussianBlur(2 * s))
    for kind, mask in masks.items():
        file = 'texture-variety-1024.png' if stage in ('hills', 'final') and kind in ('Grassland', 'Desert') else 'texture-1024.png'
        tex = Image.open(TERRAIN / 'ground' / kind.lower() / file).convert('RGB')
        if s != 1: tex = tex.resize((1024 * s, 1024 * s), Image.Resampling.BILINEAR)
        layer = Image.new('RGB', sz)
        for y in range(0, sz[1], 1024 * s):
            for x in range(0, sz[0], 1024 * s): layer.paste(tex, (x, y))
        base = Image.composite(layer, base, mask.filter(ImageFilter.GaussianBlur((3.2 if stage == 'final' else 2.4) * s)))
    return Image.composite(base, Image.new('RGB', sz, '#ece6d4'), extent).convert('RGBA')


def river(image, s):
    # The canvas has its own river strokes. This approximate river keeps the review map representative.
    pts = [centre(c, r, s) for c, r in [(0, 0), (1, 1), (1, 2), (2, 3), (2, 4), (1, 5), (1, 6), (0, 7)]]
    layer = Image.new('RGBA', image.size)
    d = ImageDraw.Draw(layer)
    d.line(pts, fill=(82, 121, 130, 150), width=5 * s, joint='curve')
    d.line(pts, fill=(177, 196, 184, 170), width=2 * s, joint='curve')
    image.alpha_composite(layer)


def mountains(image, stage, s):
    tiles = [(c, r) for r in range(H) for c in range(W) if terrain(c, r) == 'Mountains']
    long = [(c, r) for c, r in tiles if r < 5 and c < 11]
    items = []
    for c, r in tiles:
        x, y = centre(c, r, 1)
        if stage == 'before':
            items.append((y, 'mountain-' + f'{1 + int(hash01(c, r, 211) * 4):02}', x, y, 76))
            continue
        if (c, r) == (12, 1): name = MT['lone']; side = 80
        elif (c, r) in {(1, 6), (3, 2)}: name = MT['left']; side = 77
        elif (c, r) in {(2, 6), (10, 4)}: name = MT['right']; side = 77
        else:
            name = [MT['lone'], MT['left'], MT['middle'], MT['high'], MT['right']][int(hash01(c, r, 3) * 5)]
            side = 83 if (c, r) in long else 76
        items.append((y, name, x, y, side))
        items.append((y - 1, f'ridge-bed-0{1 + int(hash01(c, r, 431) * 4)}', x, y, 77))
    if stage != 'before':
        ridge = [(3, 2), (4, 2), (5, 2), (6, 2), (6, 3), (7, 3), (8, 3), (9, 4), (10, 4)]
        for (c, r), (cc, rr) in list(zip(ridge, ridge[1:])) + [((1, 6), (2, 6))]:
            x, y = centre(c, r, 1); xx, yy = centre(cc, rr, 1)
            items.append(((y + yy) / 2 + 5, MT['left'] if cc > c else MT['right'],
                          (x + xx) / 2, (y + yy) / 2, 61))
    for _, name, x, y, side in sorted(items): sprite(image, 'mountains', name, x * s, y * s, side * s)


def features(image, stage, s):
    for family, kind in [('forests', 'Forest'), ('hills', 'Hills')]:
        tiles = {(c, r) for r in range(H) for c in range(W) if terrain(c, r) == kind}
        if stage in ('before', 'mountains') or stage == 'forests' and kind == 'Hills':
            for c, r in tiles:
                x, y = centre(c, r, 1)
                names = ['forest-mixed-01', 'forest-mixed-02', 'forest-mixed-03'] if kind == 'Forest' else ['downs-01', 'downs-02', 'downs-03', 'downs-04']
                sprite(image, family, names[int(hash01(c, r, 40) * len(names))], x * s, y * s, (68 if kind == 'Forest' else 76) * s)
            continue
        # World-space lattice, independent of hex boundaries, with species patches and ragged margins.
        step = 32 if kind == 'Forest' else 38
        for j in range(round(size()[1] / step) + 1):
            for i in range(round(size()[0] / step) + 1):
                x = i * step + (hash01(i, j, 54) - .5) * step * .55
                y = j * step + (hash01(i, j, 55) - .5) * step * .55
                near = min(((c, r) for r in range(H) for c in range(W)),
                           key=lambda t: (centre(*t, 1)[0] - x) ** 2 + (centre(*t, 1)[1] - y) ** 2)
                if near not in tiles: continue
                if hash01(i, j, 56) < .10: continue  # natural clearings
                if kind == 'Forest':
                    c, r = near
                    if c >= 11 and r >= 5: choice = 4
                    elif r <= 2 or any(terrain(c + dc, r + dr) == 'Mountains' for dc, dr in ((1, 0), (-1, 0), (0, 1))): choice = 0
                    else: choice = [1, 2, 3][int(hash01(i // 4, j // 3, 58) * 3)]
                    side = 49 + 12 * hash01(i, j, 57)
                    name = FOREST[choice]
                else:
                    choice = 3 if near[0] >= 9 else int(hash01(i // 3, j // 3, 58) * 6)
                    name = HILLS[choice]
                    side = 58 + 12 * hash01(i, j, 57)
                sprite(image, family, name, x * s, y * s, side * s)


def furniture(image, s):
    grid = Image.new('RGBA', image.size)
    d = ImageDraw.Draw(grid)
    for path, c, r, side in [
        ('cities/ancient-town-128.png', 4, 1, 67), ('cities/medieval-town-128.png', 11, 7, 67),
        ('units/spearman-64.png', 5, 4, 50), ('units/archer-64.png', 10, 6, 47),
        ('resources/wheat-64.png', 1, 4, 36), ('resources/iron-64.png', 11, 2, 36),
    ]:
        full = ROOT / 'app/src/assets' / path
        if not full.exists(): continue
        x, y = centre(c, r, s)
        im = Image.open(full).convert('RGBA').resize((side * s, side * s), Image.Resampling.LANCZOS)
        image.alpha_composite(im, (round(x - side * s / 2), round(y - side * s / 2)))
    for r in range(H):
        for c in range(W):
            pts = polygon(c, r, 0, s)
            d.line(pts + [pts[0]], fill=(69, 65, 49, 28), width=s)
    image.alpha_composite(grid)


def render(stage, scale):
    image = ground(stage, scale)
    river(image, scale)
    mountains(image, stage, scale)
    features(image, stage, scale)
    furniture(image, scale)
    return image.convert('RGB')


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--out-dir', type=Path, required=True)
    ap.add_argument('--stage', choices=['mountains', 'forests', 'hills', 'final'], required=True)
    args = ap.parse_args()
    args.out_dir.mkdir(parents=True, exist_ok=True)
    for s in (1, 2):
        after = render(args.stage, s)
        after.save(args.out_dir / f'landscape-{s}x.png', optimize=True)
        before = render('before', s)
        sheet = Image.new('RGB', (after.width * 2 + 16 * s, after.height + 32 * s), '#eee7d2')
        sheet.paste(before, (0, 32 * s))
        sheet.paste(after, (after.width + 16 * s, 32 * s))
        d = ImageDraw.Draw(sheet)
        d.text((8 * s, 8 * s), 'Before: 01824fef7', fill='#484539')
        d.text((after.width + 24 * s, 8 * s), f'After: {args.stage}', fill='#484539')
        sheet.save(args.out_dir / f'before-after-{s}x.png', optimize=True)
        print(args.out_dir / f'landscape-{s}x.png')


if __name__ == '__main__':
    main()
