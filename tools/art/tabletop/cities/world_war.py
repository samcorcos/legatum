"""The Electronic Age (about 1914 to 1945): set-back towers of greyed limestone and buff brick with stepped crowns, brown brick
blocks with water tanks and fire stairs, and brick and stucco houses under tiled roofs. A little sombre.

Painted and modelled here from scratch, after no one building."""
import math

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

from kit import BAY, CELLS, FLOOR, FULL, HALF, QUARTER, TILE, grain

# ---- Paint. Drawn at twice its size, then made smaller, so that thin lines stay soft. ----
CELL = 64
GLASS, FRAME, BLIND = (58, 60, 62), (150, 142, 126), (176, 164, 138)
LIME, ASHLAR, BUFF, GREY = (212, 201, 177), (202, 193, 172), (182, 164, 138), (180, 172, 157)
BROWN, LOFT, DARK_BRICK, CREAM = (146, 112, 92), (150, 109, 89), (128, 102, 87), (204, 191, 164)
STUCCO, OCHRE, PEBBLE, RED = (212, 201, 177), (196, 176, 140), (182, 172, 154), (158, 118, 98)


def tone(colour, k):
    return tuple(int(min(255, max(0, c * k))) for c in colour)


def ground_coat(size, colour, dice, brick):
    """A plain wall with its bricks, or its large stones."""
    w, h = size
    tall, wide = (4, 11) if brick else (16, 32)
    rows, cols = h // tall + 1, w // wide + 2
    shade = 1 + dice.normal(0, 0.075 if brick else 0.028, (rows, cols))
    y, x = np.mgrid[0:h, 0:w]
    row = y // tall
    along = x + row % 2 * (wide // 2)
    value = shade[row, along // wide]
    joint = (y % tall == 0) | (along % wide == 0)
    value = np.where(joint, value * (0.9 if brick else 0.93), value)
    return Image.fromarray((np.array(colour, float) * value[..., None]).clip(0, 255).astype('u1'))


def weather(im, dice, streaks, amount=0.13):
    """Rain and soot: soft runs under the sills and uneven patches."""
    dirt = np.ones((im.height, im.width))
    for x, y, w in streaks:
        long = int(dice.integers(14, 54))
        fade = np.linspace(dice.uniform(0.3, 1) * amount, 0, long)[:, None]
        part = dirt[y:y + long, x:x + w]
        part *= 1 - fade[:part.shape[0]]
    dirt = np.array(Image.fromarray((dirt * 255).astype('u1')).filter(ImageFilter.GaussianBlur(2)), float) / 255
    im = Image.fromarray((np.array(im, float) * dirt[..., None]).clip(0, 255).astype('u1'))
    return grain(grain(im, 2.5, seed=int(dice.integers(99))), 5, 22, seed=int(dice.integers(99)))


def window(d, dice, box, bars=(1, 2), frame=FRAME, glass=GLASS):
    """A window set back in its wall: a dark head, a blind drawn to some height, and its bars."""
    x0, y0, x1, y1 = box
    d.rectangle(box, fill=tone(frame, 0.8))
    x0, y0, x1, y1 = x0 + 2, y0 + 2, x1 - 2, y1 - 1
    pane = tone(glass, dice.uniform(0.75, 1.3))
    d.rectangle((x0, y0, x1, y1), fill=pane)
    d.polygon([(x0, y1), (x1, y0 + (y1 - y0) * 0.45), (x1, y1)], fill=tone(pane, 1.18))
    if dice.random() < 0.5:
        d.rectangle((x0, y0, x1, y0 + (y1 - y0) * dice.uniform(0.15, 0.6)), fill=tone(BLIND, dice.uniform(0.6, 0.85)))
    across, up = bars
    for k in range(1, across):
        x = x0 + (x1 - x0) * k / across
        d.line((x, y0, x, y1), fill=tone(frame, 0.85), width=2)
    for k in range(1, up):
        y = y0 + (y1 - y0) * k / up
        d.line((x0, y, x1, y), fill=tone(frame, 0.85), width=2)
    d.rectangle((x0, y0, x1, y0 + 3), fill=tone(pane, 0.5))
    d.rectangle((x0, y0, x0 + 1, y1), fill=tone(pane, 0.55))


def facade(style, colour, seed):
    """Half a tile: 8 windows across, 16 storeys. The top storey carries the frieze, for a wall is painted from its top down."""
    dice = np.random.default_rng(seed)
    w, h, c = 8 * CELL, 16 * CELL, CELL
    im = ground_coat((w, h), colour, dice, style not in ('piers', 'ashlar', 'pairs'))
    d, streaks = ImageDraw.Draw(im), []
    light, dark, stone = tone(colour, 1.13), tone(colour, 0.66), tone(LIME, 0.94)
    if style in ('piers', 'brick piers'):
        # Tall recesses between piers; in brick each holds two windows.
        step = 1 if style == 'piers' else 2
        for i in range(0, 8, step):
            x0, x1 = i * c + 14, (i + step) * c - 14
            d.rectangle((x0, 34, x1, h), fill=tone(colour, 0.76))
            d.rectangle((x0, 34, x0 + 4, h), fill=dark)
            d.rectangle((x0 - 4, 14, x0 - 1, h), fill=tone(colour, 0.92))
            d.rectangle((x1 + 1, 14, x1 + 4, h), fill=light)
            d.rectangle((x0, 34, x1, 39), fill=dark)
            # A stepped head over every recess.
            mid = (x0 + x1) / 2
            for k in range(3):
                d.rectangle((mid - 16 + k * 5, 26 - k * 7, mid + 16 - k * 5, 32 - k * 7), fill=tone(light if style == 'piers' else stone, 1 - k * 0.05))
        d.rectangle((0, 0, w, 5), fill=light)
    if style == 'ashlar':
        for j in (0, 1, 6, 11):
            d.rectangle((0, j * c, w, j * c + 6), fill=light)
            d.rectangle((0, j * c + 7, w, j * c + 10), fill=dark)
    if style == 'pairs':
        d.rectangle((0, 0, w, 7), fill=light)
        for i in range(32):
            d.rectangle((i * 16 + 3, 10, i * 16 + 10, 18), fill=light)
            d.rectangle((i * 16 + 11, 10, i * 16 + 13, 18), fill=dark)
        for i in range(0, 9, 2):
            d.rectangle((i * c - 5, 20, i * c + 5, h), fill=tone(colour, 1.07))
            d.rectangle((i * c + 6, 20, i * c + 8, h), fill=dark)
    if style in ('sash', 'stairs'):
        for j, high in ((0, 9), (1, 5), (8, 7)):
            d.rectangle((0, j * c, w, j * c + high), fill=stone)
            d.rectangle((0, j * c + high + 1, w, j * c + high + 4), fill=dark)
        for i in range(32):
            d.rectangle((i * 16 + 2, 13, i * 16 + 8, 24), fill=tone(colour, 0.7))
    if style == 'loft':
        for j in range(16):
            d.rectangle((0, j * c, w, j * c + 7), fill=tone(CREAM, 0.72 if j else 0.95))
            d.rectangle((0, j * c + 8, w, j * c + 9), fill=dark)
    if style == 'bands':
        for j in range(16):
            d.rectangle((0, j * c + 54, w, j * c + 63), fill=CREAM)
            d.rectangle((0, j * c, w, j * c + 2), fill=tone(CREAM, 0.7))
        d.rectangle((0, 0, w, 14), fill=CREAM)
        d.rectangle((0, 18, w, 22), fill=CREAM)
    for j in range(16):
        for i in range(8):
            x, y = i * c, j * c
            low = 14 if j == 0 else 0
            if style == 'piers':
                window(d, dice, (x + 18, y + 10 + 2 * low, x + 46, y + 47), (2, 2))
                d.rectangle((x + 18, y + 48, x + 46, y + 63), fill=tone((120, 112, 98), dice.uniform(0.8, 0.95)))
                d.line([(x + 20, y + 61), (x + 32, y + 51), (x + 44, y + 61)], fill=tone(colour, 0.95), width=3)
            elif style == 'brick piers':
                side = 18 if i % 2 == 0 else 8
                window(d, dice, (x + side, y + 12 + 2 * low, x + side + 38, y + 48), (2, 2))
                d.rectangle((x + side, y + 49, x + side + 38, y + 53), fill=tone(stone, 0.85))
                streaks.append((x + side, y + 54, 38))
            elif style == 'ashlar':
                window(d, dice, (x + 17, y + 16 + low // 2, x + 47, y + 52), (2, 2))
                d.rectangle((x + 13, y + 53, x + 51, y + 57), fill=light)
                d.rectangle((x + 13, y + 58, x + 51, y + 59), fill=dark)
                streaks.append((x + 13, y + 59, 38))
            elif style == 'pairs':
                for q in (12, 35):
                    window(d, dice, (x + q, y + 13 + low, x + q + 18, y + 49), (1, 2))
                d.rectangle((x + 9, y + 50, x + 56, y + 54), fill=light)
                streaks.append((x + 9, y + 55, 47))
            elif style in ('sash', 'stairs'):
                window(d, dice, (x + 17, y + 17 + low // 2, x + 47, y + 51), (2, 2), (164, 154, 136))
                d.rectangle((x + 14, y + 11 + low // 2, x + 50, y + 16 + low // 2), fill=tone(stone, 0.86))
                d.rectangle((x + 14, y + 52, x + 50, y + 56), fill=stone)
                streaks.append((x + 14, y + 57, 36))
            elif style == 'loft':
                window(d, dice, (x + 7, y + 13, x + 57, y + 56), (4, 3), (104, 100, 90), (70, 76, 76))
                streaks.append((x + 7, y + 57, 50))
            elif style == 'bands':
                window(d, dice, (x + 5, y + 14 + low, x + 59, y + 50), (3, 1), (140, 132, 118))
    if style == 'stairs':
        iron, shadow = (46, 42, 40), tone(colour, 0.6)
        for j in range(1, 16):
            x0, x1, y = 3 * c - 4, 5 * c + 4, j * c + 58
            d.rectangle((x0 + 4, y + 4, x1 + 4, y + 9), fill=shadow)
            a, b = (x0 + 14, x1 - 14) if j % 2 else (x1 - 14, x0 + 14)
            d.line((a, y, b, y + c - 4), fill=iron, width=6)
            d.rectangle((x0, y, x1, y + 4), fill=iron)
            d.line((x0, y - 22, x1, y - 22), fill=iron, width=3)
            for k in range(9):
                d.line((x0 + k * 17, y - 22, x0 + k * 17, y), fill=iron, width=1)
    return weather(im, dice, streaks)


def beside(left, right):
    im = Image.new('RGB', (TILE, TILE))
    im.paste(left.resize((TILE // 2, TILE), Image.LANCZOS), (0, 0))
    im.paste(right.resize((TILE // 2, TILE), Image.LANCZOS), (TILE // 2, 0))
    return im


# The walls of the houses, one strip of two storeys each: wall below, wall above, trim, door.
HOMES = [
    (BROWN, BROWN, STUCCO, (72, 84, 74)), (STUCCO, STUCCO, (150, 126, 98), (92, 62, 48)),
    (LOFT, STUCCO, (92, 74, 60), (78, 58, 46)), (OCHRE, OCHRE, CREAM, (66, 76, 84)),
    (DARK_BRICK, PEBBLE, CREAM, (104, 58, 46)), (RED, RED, CREAM, (60, 68, 62)),
    (PEBBLE, PEBBLE, (104, 86, 70), (70, 62, 54)), (GREY, STUCCO, (120, 104, 86), (62, 78, 82)),
]


def homes():
    """Each strip, in windows: 4 of the front with its door, 3 of a side, 4 of the back, then plain wall for the gables."""
    c, dice, streaks = CELL, np.random.default_rng(31), []
    im = Image.new('RGB', (16 * c, 16 * c))
    for s, (below, above, trim, door) in enumerate(HOMES):
        for k, coat in enumerate((above, below)):
            im.paste(ground_coat((16 * c, c), coat, dice, coat in (BROWN, LOFT, DARK_BRICK, RED)), (0, (2 * s + k) * c))
        d, top = ImageDraw.Draw(im), 2 * s * c
        if above != below:
            d.rectangle((0, top + c - 4, 16 * c, top + c + 2), fill=trim)
        if s == 2:  # dark timbers over plaster
            for i in range(33):
                d.rectangle((i * 32 - 3, top, i * 32 + 2, top + c), fill=trim)
            d.rectangle((0, top, 16 * c, top + 5), fill=trim)
        d.rectangle((0, top + 2 * c - 10, 11 * c, top + 2 * c), fill=tone(GREY, 0.75))
        for i in range(11):
            for j in (0, 1):
                x, y = i * c, top + j * c
                if j and i == 1:
                    d.rectangle((x + 12, y + 2, x + 54, y + c), fill=tone(trim, 1.02))
                    d.rectangle((x + 18, y + 10, x + 48, y + c), fill=door)
                    d.rectangle((x + 23, y + 15, x + 43, y + 28), fill=GLASS)
                    d.rectangle((x + 23, y + 34, x + 43, y + 56), fill=tone(door, 0.8))
                    continue
                if (i in (4, 6) and s % 2 == 0) or (i == 9 and j == 0 and s % 3 == 0):
                    continue
                if s in (1, 3, 7):  # shutters
                    d.rectangle((x + 3, y + 14, x + 60, y + 48), fill=tone(door, 1.05))
                    for k in range(16, 48, 5):
                        d.line((x + 3, y + k, x + 60, y + k), fill=tone(door, 0.8), width=1)
                else:
                    d.rectangle((x + 10, y + 9, x + 54, y + 13), fill=tone(trim, 0.92))
                window(d, dice, (x + 13, y + 13, x + 51, y + 49), (3 if s % 2 else 2, 2), (198, 190, 172))
                d.rectangle((x + 10, y + 50, x + 54, y + 53), fill=tone(trim, 1.05))
                streaks.append((x + 10, y + 54, 44))
    return weather(im, dice, streaks, 0.1).resize((TILE, TILE), Image.LANCZOS)


# Places on a tile, in its pixels: tile, left, top, right, bottom.
PATCH = {
    'clay': ('roofs', 0, 0, 256, 128), 'brown tiles': ('roofs', 0, 128, 256, 256), 'slate': ('roofs', 256, 0, 512, 256),
    'tar': ('roofs', 0, 256, 170, 384), 'gravel': ('roofs', 171, 256, 341, 384), 'felt': ('roofs', 342, 256, 512, 384),
    'terrace': ('roofs', 0, 384, 170, 512), 'zinc': ('roofs', 171, 384, 341, 512), 'copper': ('roofs', 342, 384, 512, 512),
    'shops': ('trim', 0, 0, 512, 42), 'lobby': ('trim', 0, 42, 512, 84), 'docks': ('trim', 0, 84, 512, 126),
    'crown': ('trim', 0, 126, 512, 190), 'vents': ('trim', 0, 190, 512, 222),
    'foliage': ('trim', 0, 224, 128, 352), 'lawn': ('trim', 128, 224, 256, 352), 'paving': ('trim', 256, 224, 384, 352),
    'staves': ('trim', 384, 224, 512, 288), 'stone': ('trim', 384, 288, 512, 352),
    'portal': ('trim', 0, 352, 80, 480), 'clock': ('trim', 80, 352, 160, 432), 'tall window': ('trim', 160, 352, 224, 480),
    'cinema': ('trim', 224, 352, 384, 480), 'skylight': ('trim', 384, 352, 448, 416), 'columns': ('trim', 384, 416, 512, 480),
}
WALL_PATCH = {}  # facade: tile, first column


def tiles_of(size, colour, dice, tall, wide, pantile):
    """Rows of roof tiles or slates, each its own shade."""
    y, x = np.mgrid[0:size, 0:size]
    row = y // tall
    along = x + (0 if pantile else row % 2 * (wide // 2))
    shade = (1 + dice.normal(0, 0.1, (size // tall + 1, size // wide + 2)))[row, along // wide]
    drop = y % tall / tall
    value = shade * (1.08 - 0.32 * drop ** 3)
    if pantile:
        value *= 0.86 + 0.2 * np.sin(along % wide / wide * math.pi)
    else:
        value = np.where(along % wide == 0, value * 0.8, value)
    return grain(Image.fromarray((np.array(colour, float) * value[..., None]).clip(0, 255).astype('u1')), 7, 26)


def deck(colour, coping, dice, kind):
    """A flat roof with the coping round it, the shadow inside that, seams, patches and small vents."""
    w, h = 340, 256
    im = grain(Image.new('RGB', (w, h), colour), 5, 14, int(dice.integers(99)))
    d = ImageDraw.Draw(im)
    for _ in range(7):
        x, y = dice.integers(20, w - 90), dice.integers(20, h - 60)
        d.rectangle((x, y, x + dice.integers(24, 90), y + dice.integers(16, 56)), fill=tone(colour, dice.uniform(0.88, 1.1)))
    if kind == 'seams':
        for y in range(16, h, 40):
            d.line((0, y, w, y), fill=tone(colour, 0.78), width=2)
        for x in range(50, w, 96):
            d.line((x, 0, x, h), fill=tone(colour, 0.84), width=2)
    if kind == 'slabs':
        for y in range(0, h, 20):
            d.line((0, y, w, y), fill=tone(colour, 0.84), width=2)
        for x in range(0, w, 20):
            d.line((x, 0, x, h), fill=tone(colour, 0.84), width=2)
    im = im.filter(ImageFilter.GaussianBlur(0.8))
    d = ImageDraw.Draw(im)
    for _ in range(9):
        x, y = dice.integers(30, w - 40), dice.integers(30, h - 40)
        d.ellipse((x + 3, y + 3, x + 13, y + 13), fill=tone(colour, 0.55))
        d.ellipse((x, y, x + 9, y + 9), fill=tone(coping, 0.8))
    for k in range(9):
        d.rectangle((13 + k, 13 + k, w - 14 - k, h - 14 - k), outline=tone(colour, 0.6 + 0.045 * k))
    d.rectangle((0, 0, w - 1, h - 1), outline=coping, width=13)
    d.rectangle((11, 11, w - 12, h - 12), outline=tone(coping, 0.7), width=2)
    return grain(im, 3).resize((170, 128), Image.LANCZOS)


def seamed(size, colour, dice, every, stain=None):
    """Sheets of metal, or planks, that run up and down."""
    im = Image.new('RGB', size, colour)
    d = ImageDraw.Draw(im)
    for x in range(0, size[0], every):
        d.rectangle((x, 0, x + every, size[1]), fill=tone(colour, dice.uniform(0.86, 1.1)))
        d.line((x, 0, x, size[1]), fill=tone(colour, 0.66), width=2)
        if stain and dice.random() < 0.5:
            d.rectangle((x + 3, 0, x + every - 2, dice.integers(20, size[1])), fill=tone(stain, dice.uniform(0.85, 1.05)))
    return grain(im.filter(ImageFilter.GaussianBlur(0.7)), 4)


def roofs():
    dice, im = np.random.default_rng(12), Image.new('RGB', (TILE, TILE))
    for y, colour in ((0, (142, 98, 78)), (128, (118, 98, 84))):
        im.paste(tiles_of(512, colour, dice, 18, 13, True).resize((256, 256), Image.LANCZOS).crop((0, 0, 256, 128)), (0, y))
    im.paste(tiles_of(512, (118, 112, 106), dice, 15, 19, False).resize((256, 256), Image.LANCZOS), (256, 0))
    im.paste(deck((112, 105, 97), tone(BROWN, 1.15), dice, 'seams'), (0, 256))
    im.paste(deck((152, 144, 129), LIME, dice, 'gravel'), (171, 256))
    im.paste(deck((126, 117, 105), CREAM, dice, 'seams'), (342, 256))
    im.paste(deck((166, 156, 138), tone(LIME, 1.04), dice, 'slabs'), (0, 384))
    im.paste(seamed((170, 128), (138, 137, 132), dice, 14), (171, 384))
    im.paste(seamed((170, 128), (118, 142, 126), dice, 12, (90, 110, 98)), (342, 384))
    return im


def trim():
    dice, c = np.random.default_rng(23), CELL
    im = Image.new('RGB', (2 * TILE, 2 * TILE), GREY)
    # Street fronts, 16 windows long and 1.4 units high.
    for top, coat in ((0, tone(CREAM, 0.8)), (84, LIME), (168, LOFT)):
        im.paste(ground_coat((1024, 84), coat, dice, top == 168), (0, top))
    d = ImageDraw.Draw(im)
    awnings = [(112, 66, 52), (74, 86, 74), (140, 118, 82), (84, 82, 84), (104, 84, 62)]
    for i in range(8):
        x = i * 2 * c
        d.rectangle((x, 0, x + 127, 13), fill=tone((96, 80, 66), dice.uniform(0.8, 1.2)))
        d.rectangle((x + 6, 14, x + 122, 72), fill=(104, 90, 74))
        d.rectangle((x + 10, 18, x + 76, 64), fill=tone(GLASS, 1.25))
        d.polygon([(x + 10, 64), (x + 76, 34), (x + 76, 64)], fill=tone(GLASS, 1.6))
        d.rectangle((x + 84, 20, x + 116, 83), fill=tone((112, 86, 66), dice.uniform(0.8, 1.2)))
        d.rectangle((x + 89, 26, x + 111, 58), fill=GLASS)
        colour = awnings[dice.integers(5)]
        d.rectangle((x + 4, 14, x + 80, 32), fill=colour)
        for k in range(0, 76, 12):
            d.rectangle((x + 4 + k, 14, x + 9 + k, 32), fill=tone(colour, 1.35))
        d.rectangle((x + 4, 33, x + 80, 36), fill=(36, 33, 31))
    d.rectangle((0, 84, 1024, 90), fill=tone(LIME, 1.1))
    for i in range(16):
        x = i * c
        d.rectangle((x + 12, 104, x + 52, 167 if i % 5 == 2 else 154), fill=tone(LIME, 0.62))
        d.pieslice((x + 12, 92, x + 52, 122), 180, 360, fill=tone(LIME, 0.62))
        d.rectangle((x + 17, 108, x + 47, 167 if i % 5 == 2 else 150), fill=(84, 64, 48) if i % 5 == 2 else GLASS)
        d.pieslice((x + 17, 97, x + 47, 120), 180, 360, fill=tone(GLASS, 0.85))
        d.line((x + 32, 98, x + 32, 150), fill=tone(FRAME, 0.8), width=2)
        d.line((x + 17, 122, x + 47, 122), fill=tone(FRAME, 0.8), width=3)
    d.rectangle((0, 168, 1024, 175), fill=tone(CREAM, 0.75))
    for i in range(8):
        x = i * 2 * c
        if i % 3 == 1:
            d.rectangle((x + 16, 184, x + 112, 251), fill=tone((92, 96, 88), dice.uniform(0.8, 1.05)))
            for k in range(188, 250, 7):
                d.line((x + 16, k, x + 112, k), fill=(62, 62, 58), width=2)
        else:
            for q in (8, 70):
                window(d, dice, (x + q, 184, x + q + 50, 236), (4, 3), (104, 100, 90), (70, 76, 76))
    # A stone crown: tall fluted slots with stepped heads.
    im.paste(ground_coat((1024, 128), LIME, dice, False), (0, 252))
    d.rectangle((0, 252, 1024, 262), fill=tone(LIME, 1.12))
    for i in range(32):
        x = i * 32
        d.rectangle((x + 9, 288, x + 23, 380), fill=(76, 70, 62))
        d.rectangle((x + 12, 278, x + 20, 288), fill=(76, 70, 62))
        d.rectangle((x + 24, 270, x + 27, 380), fill=tone(LIME, 0.72))
        d.rectangle((x + 1, 266, x + 4, 380), fill=tone(LIME, 1.14))
        d.line([(x + 5, 276), (x + 16, 266), (x + 27, 276)], fill=tone(LIME, 0.76), width=3)
    # Louvres for the small houses on the roofs.
    d.rectangle((0, 380, 1024, 444), fill=(122, 112, 98))
    for i in range(16):
        x = i * c
        if i % 4 == 3:
            d.rectangle((x + 14, 388, x + 50, 444), fill=(82, 74, 64))
            continue
        for k in range(392, 432, 6):
            d.rectangle((x + 8, k, x + 56, k + 2), fill=(82, 76, 68))
    # Leaves, grass and paving.
    for (x, y), colour, spots in (((0, 448), (98, 108, 68), 900), ((256, 448), (118, 124, 82), 500)):
        part = grain(Image.new('RGB', (256, 256), colour), 8, 9)
        p = ImageDraw.Draw(part)
        for _ in range(spots):
            u, v, r = *dice.integers(-4, 256, 2), dice.integers(2, 7)
            p.ellipse((u, v, u + r, v + r), fill=tone(colour, dice.uniform(0.62, 1.32) if x == 0 else dice.uniform(0.88, 1.1)))
        im.paste(part, (x, y))
    part = Image.new('RGB', (256, 256))
    p = ImageDraw.Draw(part)
    for v in range(0, 256, 22):
        for u in range(-11 * (v // 22 % 2), 256, 32):
            p.rectangle((u, v, u + 32, v + 22), fill=tone((140, 132, 118), dice.uniform(0.92, 1.06)), outline=(118, 111, 99))
    im.paste(grain(part, 5, 12), (512, 448))
    staves = seamed((256, 128), (112, 88, 66), dice, 11)
    p = ImageDraw.Draw(staves)
    for y in (12, 42, 70, 96, 118):
        p.rectangle((0, y, 256, y + 3), fill=(58, 52, 48))
    im.paste(staves, (768, 448))
    im.paste(ground_coat((256, 128), LIME, dice, False), (768, 576))
    # A stepped stone entrance.
    for k, shade in enumerate((1.1, 0.92, 1.06, 0.7)):
        d.rectangle((k * 12, 704 + k * 18, 159 - k * 12, 959), fill=tone(LIME, shade))
    d.rectangle((50, 776, 109, 959), fill=(60, 54, 46))
    for x in (54, 82):
        d.rectangle((x, 850, x + 23, 959), fill=(112, 92, 62))
        d.rectangle((x + 4, 856, x + 19, 930), fill=GLASS)
    d.line([(52, 846), (80, 800), (107, 846)], fill=(146, 122, 82), width=4)
    d.line((80, 780, 80, 846), fill=(146, 122, 82), width=4)
    # A clock with plain marks.
    d.rectangle((160, 704, 319, 863), fill=tone(LIME, 0.95))
    d.ellipse((172, 716, 307, 851), fill=(92, 80, 60))
    d.ellipse((182, 726, 297, 841), fill=(216, 206, 180))
    for k in range(12):
        s, t = math.sin(k * math.pi / 6), math.cos(k * math.pi / 6)
        d.line((240 + 44 * s, 784 - 44 * t, 240 + 53 * s, 784 - 53 * t), fill=(60, 54, 46), width=5)
    d.line((240, 784, 266, 764), fill=(50, 46, 42), width=7)
    d.line((240, 784, 232, 738), fill=(50, 46, 42), width=5)
    # A tall arched window.
    d.rectangle((320, 704, 447, 959), fill=LIME)
    d.rectangle((342, 770, 425, 940), fill=GLASS)
    d.pieslice((342, 722, 425, 818), 180, 360, fill=GLASS)
    for x in (362, 383, 404):
        d.line((x, 728, x, 940), fill=tone(FRAME, 0.8), width=3)
    for y in range(770, 940, 28):
        d.line((342, y, 425, y), fill=tone(FRAME, 0.8), width=3)
    d.rectangle((334, 941, 433, 950), fill=tone(LIME, 1.12))
    # The front of a picture house: blank stone, fluted in the middle, doors below.
    im.paste(ground_coat((320, 256), CREAM, dice, False), (448, 704))
    for x in range(540, 680, 14):
        d.rectangle((x, 720, x + 6, 880), fill=tone(CREAM, 0.7))
    for y in (712, 726, 740):
        d.rectangle((448, y, 530, y + 5), fill=tone(CREAM, 0.76))
        d.rectangle((686, y, 768, y + 5), fill=tone(CREAM, 0.76))
    d.rectangle((448, 884, 768, 959), fill=(74, 62, 52))
    for x in range(458, 760, 38):
        d.rectangle((x, 900, x + 28, 959), fill=(120, 94, 62))
        d.rectangle((x + 5, 906, x + 23, 940), fill=GLASS)
    d.rectangle((768, 704, 895, 831), fill=(112, 108, 98))
    for x in range(774, 890, 24):
        d.rectangle((x, 710, x + 18, 826), fill=tone((104, 116, 116), dice.uniform(0.85, 1.2)))
    # A row of columns before a dark porch.
    d.rectangle((768, 832, 1023, 959), fill=(74, 68, 60))
    for x in range(772, 1023, 42):
        d.rectangle((x + 4, 846, x + 24, 950), fill=LIME)
        d.rectangle((x + 4, 846, x + 9, 950), fill=tone(LIME, 1.12))
        d.rectangle((x + 19, 846, x + 24, 950), fill=tone(LIME, 0.72))
        d.rectangle((x, 832, x + 28, 846), fill=tone(LIME, 1.08))
        d.rectangle((x, 950, x + 28, 959), fill=tone(LIME, 0.96))
    return grain(im.resize((TILE, TILE), Image.LANCZOS), 2.5)


def walls():
    pairs = {
        'lime': (('piers', LIME), ('ashlar', ASHLAR)), 'buff': (('brick piers', BUFF), ('pairs', GREY)),
        'brown': (('sash', BROWN), ('stairs', BROWN)), 'dark': (('loft', LOFT), ('bands', DARK_BRICK)),
    }
    out = {}
    for k, (tile, halves) in enumerate(pairs.items()):
        for column, (style, _) in enumerate(halves):
            WALL_PATCH[style] = (tile, column * 8)
        # The two brown halves share a seed, so that a wall with fire stairs matches the others.
        out[tile] = beside(*(facade(style, colour, 40 + 2 * k + (tile != 'brown' and n)) for n, (style, colour) in enumerate(halves)))
    return out | {'homes': homes(), 'roofs': roofs(), 'trim': trim()}


WALLS = walls()
LOW = 102
COLOURS = {
    'pavement': (158, 150, 135), 'iron': (62, 58, 55), 'bronze': (138, 116, 78), 'chimney': (132, 100, 84),
    'gate': (150, 140, 120), 'path': (156, 144, 120), 'hedge': (90, 100, 64), 'water': (92, 112, 112),
    'earth': (126, 112, 90), 'sill': (206, 195, 171), 'step': (166, 157, 138), 'canopy': (84, 74, 62),
}

# ---- Building. `m` is the mesh. A side is 's', 'e', 'n' or 'w'; fronts look south, which is +y. ----
STREET = 1.4
SIDES = {'s': (0, 1), 'e': (1, 0), 'n': (0, -1), 'w': (-1, 0)}


def spot(m, name, u, v):
    if name not in PATCH:
        return m.sheet.uv(name, u, v)
    tile, x0, y0, x1, y1 = PATCH[name]
    u, v = min(max(u, 0), 1), min(max(v, 0), 1)
    return m.sheet.uv(tile, (x0 + 1 + u * (x1 - x0 - 2)) / TILE, (y0 + 1 + v * (y1 - y0 - 2)) / TILE)


def side_of(x, y, w, d, side):
    """The two ends of a side of a rectangle, left to right as seen from outside."""
    nx, ny = SIDES[side]
    cx, cy, half = x + nx * w / 2, y + ny * d / 2, (w if ny else d) / 2
    return (cx - ny * half, cy + nx * half), (cx + ny * half, cy - nx * half)


def upright(m, a, b, z0, z1, side, uvs, foot=1.0, gloss=0):
    """One wall face. `foot` darkens its lower edge, where it meets a roof or the street."""
    low, high = int(m.light(z0) * foot), m.light(z1)
    m.face([(*a, z0), (*b, z0), (*b, z1), (*a, z1)], (*SIDES[side], 0), uvs, gloss, [low, low, high, high])


def sheet_of(m, name, a, b, z0, z1, side, across=(0, 1), foot=1.0):
    """A patch or colour laid over one wall face."""
    u, v = across
    upright(m, a, b, z0, z1, side, [spot(m, name, *p) for p in ((u, 1), (v, 1), (v, 0), (u, 0))], foot)


def front(m, a, b, z0, z1, side, style):
    """A wall in whole windows, painted from its top down."""
    tile, first = WALL_PATCH[style]
    wide = min(8, max(1, round(math.dist(a, b) / BAY)))
    u0, u1, tall, top = first / CELLS, (first + wide) / CELLS, FLOOR * CELLS, z1
    if wide < 8:
        u0, u1 = (u + (8 - wide) // 2 / CELLS for u in (u0, u1))
    while top > z0 + 1e-4:
        low = max(z0, top - tall)
        v = (top - low) / tall
        upright(m, a, b, low, top, side, [m.sheet.uv(tile, *p) for p in ((u0, v), (u1, v), (u1, 0), (u0, 0))],
                0.86 if low == z0 else 1, 24)
        top = low


def top(m, x, y, w, d, z, roof):
    """A level face, its picture along the longer side."""
    if w >= d:
        uvs = ((0, 1), (1, 1), (1, 0), (0, 0))
    else:
        uvs = ((0, 0), (0, 1), (1, 1), (1, 0))
    p = [(x - w / 2, y + d / 2, z), (x + w / 2, y + d / 2, z), (x + w / 2, y - d / 2, z), (x - w / 2, y - d / 2, z)]
    m.face(p, (0, 0, 1), [spot(m, roof, *u) for u in uvs], 0, [m.light(z + 6)] * 4)


def box(m, x, y, w, d, z0, z1, paint, roof=None, sides='senw', across=(0, 1), foot=0.88):
    """A small thing of one patch or colour on every side."""
    for s in sides:
        sheet_of(m, paint, *side_of(x, y, w, d, s), z0, z1, s, across, foot)
    if roof:
        top(m, x, y, w, d, z1, roof)


def block(m, x, y, w, d, z0, z1, style, roof, street=None, ledge=0.0, sides='senw', other=None, shift=0):
    """A building or one step of it. `street` is its ground floor, `ledge` how far its cornice stands out, `other` gives some
    sides another wall ({'n': 'stairs'}), `shift` moves the street front along."""
    low = z0
    if street and not m.far:
        low = z0 + STREET
        for k, s in enumerate(sides):
            a, b = side_of(x, y, w, d, s)
            wide = round(math.dist(a, b) / BAY)
            first = (shift + 2 * k) % (17 - wide)
            sheet_of(m, street, a, b, z0, low, s, (first / 16, (first + wide) / 16), 0.8)
    for s in sides:
        front(m, *side_of(x, y, w, d, s), low, z1, s, (other or {}).get(s, style))
    if ledge and not m.far:
        box(m, x, y, w + 2 * ledge, d + 2 * ledge, z1 - 0.16, z1 + 0.12, 'sill', roof, foot=0.75)
    elif roof:
        top(m, x, y, w, d, z1, roof)


def drum(m, x, y, rings, paint, sides=8, across=1.0, turn=None):
    """A flat-sided round shape: `rings` are (height, radius). It closes at the top when the last radius is 0."""
    sides = max(4, sides // 2) if m.far else sides
    turn = math.pi / sides if turn is None else turn
    at = lambda r, k: (x + r * math.cos(turn + k * math.tau / sides), y + r * math.sin(turn + k * math.tau / sides))
    tall = rings[-1][0] - rings[0][0] or 1
    for (z0, r0), (z1, r1) in zip(rings, rings[1:]):
        for k in range(sides):
            mid = turn + (k + 0.5) * math.tau / sides
            n = (math.cos(mid) * (z1 - z0), math.sin(mid) * (z1 - z0), r0 - r1)
            v0, v1 = ((rings[-1][0] - z) / tall for z in (z0, z1))
            u0, u1 = k / sides * across, (k + 1) / sides * across
            low = [(*at(r0, k), z0), (*at(r0, k + 1), z0)]
            if r1 == 0:
                m.face([*low, (x, y, z1)], n, [spot(m, paint, *p) for p in ((u0, v0), (u1, v0), ((u0 + u1) / 2, v1))])
            else:
                m.face([*low, (*at(r1, k + 1), z1), (*at(r1, k), z1)], n, [spot(m, paint, *p) for p in ((u0, v0), (u1, v0), (u1, v1), (u0, v1))])


def round_wall(m, x, y, r, z0, z1, style, roof, sides=12, arc=(0, math.tau), squash=1.0):
    """A curved wall in whole windows, or a part of one, with a flat roof."""
    sides = max(3, sides // 2) if m.far else sides
    tile, first = WALL_PATCH[style]
    turns = [arc[0] + (arc[1] - arc[0]) * k / sides for k in range(sides + 1)]
    ring = [(x + r * math.cos(t), y + r * squash * math.sin(t)) for t in turns]
    wide = max(1, round(math.dist(ring[0], ring[1]) / BAY))
    for k in range(sides):
        normals = [(math.cos(t), math.sin(t), 0) for t in turns[k:k + 2]]
        u0 = (first + k * wide % (9 - wide)) / CELLS
        u1, high = u0 + wide / CELLS, z1
        while high > z0 + 1e-4:
            low = max(z0, high - FLOOR * CELLS)
            v = (high - low) / FLOOR / CELLS
            m.face([(*ring[k], low), (*ring[k + 1], low), (*ring[k + 1], high), (*ring[k], high)], [*normals, *normals[::-1]],
                   [m.sheet.uv(tile, *q) for q in ((u1, v), (u0, v), (u0, 0), (u1, 0))], 24)
            high = low
    if roof:
        flat = ring if arc[1] - arc[0] < math.tau - 0.01 else ring[:-1]
        m.face([(*q, z1) for q in flat], (0, 0, 1), [spot(m, roof, 0.5 + 0.36 * (q[0] - x) / r, 0.5 + 0.36 * (q[1] - y) / r) for q in flat])


def slope(m, points, paint):
    """A pitched face: its two eaves corners first. Tiles keep their size, unless the roof is larger than their picture."""
    P = np.array(points, float)
    along = (P[1] - P[0]) / np.linalg.norm(P[1] - P[0])
    n = np.cross(P[1] - P[0], P[-1] - P[0])
    n *= math.copysign(1, n[2])
    up = P - P[0] - np.outer((P - P[0]) @ along, along)
    u, high = (P - P[0]) @ along, np.linalg.norm(up, axis=1)
    x0, y0, x1, y1 = PATCH[paint][1:]
    size = max(5.2 / 256, np.ptp(u) / (x1 - x0), high.max() / (y1 - y0))
    u, v = u / size / (x1 - x0), 1 - high / size / (y1 - y0)
    m.face(points, n, [spot(m, paint, a - min(u), b) for a, b in zip(u, v)], 0, [int(m.light(p[2] + 3)) for p in P])


def hip(m, x, y, w, d, z, rise, paint, ridge=None, out=0.16):
    """A roof that slopes on all four sides. `ridge` is its length, along the longer side."""
    a, b = w / 2 + out, d / 2 + out
    ridge = max(0, abs(w - d)) if ridge is None else ridge
    e = [(x - a, y + b, z), (x + a, y + b, z), (x + a, y - b, z), (x - a, y - b, z)]
    dx, dy = (ridge / 2, 0) if w >= d else (0, ridge / 2)
    p, q = (x - dx, y + dy, z + rise), (x + dx, y - dy, z + rise)
    if ridge < 0.05:
        faces = [(e[k], e[(k + 1) % 4], p) for k in range(4)]
    elif w >= d:
        faces = [(e[0], e[1], q, p), (e[1], e[2], q), (e[2], e[3], p, q), (e[3], e[0], p)]
    else:
        faces = [(e[0], e[1], p), (e[1], e[2], q, p), (e[2], e[3], q), (e[3], e[0], p, q)]
    for f in faces:
        slope(m, f, paint)


def gable(m, x, y, w, d, z, rise, paint, strip, along='x', out=0.16):
    """A pitched roof with its two end walls. The ridge runs along x or y."""
    turn = (lambda p, q, h: (x + p, y + q, h)) if along == 'x' else (lambda p, q, h: (x + q, y - p, h))
    a, b = (w / 2, d / 2) if along == 'x' else (d / 2, w / 2)
    drop = z - out * rise / b
    for s in (-1, 1):
        slope(m, [turn(-a - out, s * (b + out), drop), turn(a + out, s * (b + out), drop), turn(a + out, 0, z + rise), turn(-a - out, 0, z + rise)], paint)
        n = turn(s, 0, 0)
        v = strip / 8 + 0.002
        m.face([turn(s * a, -b, z), turn(s * a, b, z), turn(s * a, 0, z + rise)], (n[0] - x, n[1] - y, 0),
               [m.sheet.uv('homes', *p) for p in ((0.7, v + 0.055), (0.93, v + 0.055), (0.815, v))])


def tank(m, x, y, z, r=0.5):
    """A wooden water tank on its legs."""
    if m.far:
        drum(m, x, y, [(z, r), (z + 3.1 * r, r), (z + 4.1 * r, 0)], 'staves', 8)
        return
    box(m, x, y, r, r, z, z + 1.1 * r, 'iron')
    drum(m, x, y, [(z + 1.1 * r, r), (z + 3.1 * r, r * 0.96)], 'staves', 8)
    drum(m, x, y, [(z + 3.1 * r, r * 1.08), (z + 4.1 * r, 0)], 'zinc', 8)


def shed(m, x, y, w, d, z, high=0.8, roof='zinc'):
    """The small house on a flat roof where the stairs and the lift come out."""
    if not m.far:
        box(m, x, y, w, d, z, z + high, 'vents', roof, across=(0, 0.25))


def small(m, *args, **more):
    """A box only the near copy has."""
    if not m.far:
        box(m, *args, **more)


def on_wall(m, name, x, y, w, z0, z1, side='s'):
    """A patch that stands a finger's breadth before a wall."""
    if not m.far:
        nx, ny = SIDES[side]
        sheet_of(m, name, *side_of(x + nx * 0.05, y + ny * 0.05, 0 if nx else w, 0 if ny else w, side), z0, z1, side)


def tree(m, dice, x, y, r, z=0.2, tall=2.3):
    """A crown of leaves with an uneven outline. Its trunk is a dark stump in its shade."""
    sides, turn = 4 if m.far else 6, dice.uniform(0, 1)
    lumps, lean = dice.uniform(0.74, 1.14, (3, 6)), dice.uniform(-0.16, 0.16, (3, 2)) * r
    rings = [(z + 0.25 * r, 0.6 * r), (z + 1.1 * r, r), (z + (tall - 0.35) * r, 0.62 * r)]
    if m.far:
        rings = rings[1:]
        rings[0] = (z, 0.85 * r)
    rows = []
    for i, (h, wide) in enumerate(rings):
        cx, cy = x + lean[i][0], y + lean[i][1]
        rows.append([(cx + wide * lumps[i][k] * math.cos(turn + k * math.tau / sides), cy + wide * lumps[i][k] * math.sin(turn + k * math.tau / sides),
                      h + (lumps[i][k] - 0.94) * r) for k in range(sides)])
    mid = np.array((x, y, z + r * tall * 0.45))
    lit = lambda p: int(68 + 55 * min(1, max(0, (p[2] - z) / (tall * r))))
    for i, (low, high) in enumerate(zip(rows, rows[1:])):
        for k in range(sides):
            f = [low[k], low[(k + 1) % sides], high[(k + 1) % sides], high[k]]
            m.face(f, [np.array(p) - mid for p in f], [spot(m, 'foliage', (k + a) / sides, 1 - (i + b) / 3) for a, b in ((0, 0), (1, 0), (1, 1), (0, 1))], 0, [lit(p) for p in f])
    peak = (x, y, z + tall * r)
    for k in range(sides):
        f = [rows[-1][k], rows[-1][(k + 1) % sides], peak]
        m.face(f, [np.array(p) - mid for p in f], [spot(m, 'foliage', *p) for p in ((k / sides, 0.33), ((k + 1) / sides, 0.33), ((k + 0.5) / sides, 0))], 0, [lit(p) for p in f])


def paved(m, half):
    m.ground(half, 'pavement')


# ---- Landmarks: three for each size of city, which shows one of them. ----
def town_hall(m, dice):
    """10 high: a stone hall under slate, with a clock turret."""
    paved(m, FULL)
    block(m, 0, 0, 8.2, 4.8, 0.2, 4.3, 'ashlar', None, 'lobby', 0.0)
    small(m, 0, 0, 8.5, 5.1, 4.15, 4.4, 'sill', 'terrace')
    hip(m, 0, 0, 7.9, 4.5, 4.4, 1.7, 'slate', 4.2, 0.1)
    block(m, 0, 1.35, 3.0, 2.9, 0.2, 5.2, 'piers', 'terrace', sides='sew', ledge=0.1)
    on_wall(m, 'portal', 0, 2.8, 1.3, 0.2, 2.2)
    small(m, 0, 3.05, 2.4, 0.5, 0.2, 0.36, 'step', 'step', sides='sew')
    box(m, 0, 1.35, 1.8, 1.8, 5.3, 7.4, 'stone', 'terrace')
    for s in 'senw':
        nx, ny = SIDES[s]
        on_wall(m, 'clock', nx * 0.9, 1.35 + ny * 0.9, 1.2, 5.85, 7.05, s)
    small(m, 0, 1.35, 2.05, 2.05, 7.3, 7.5, 'sill', 'sill')
    drum(m, 0, 1.35, [(7.5, 0.75), (8.2, 0.75)], 'columns')
    drum(m, 0, 1.35, [(8.2, 0.9), (8.75, 0.62), (9.3, 0.16), (10, 0)], 'copper')
    for x in (-3.1, 3.1):
        small(m, x, -0.9, 0.5, 0.7, 5.0, 6.5, 'chimney', 'iron')
        if not m.far:
            tree(m, dice, x * 1.32, 3.0, 0.42)


def exchange(m, dice):
    """18 high: a stone office with a porch of columns and a stepped tower."""
    paved(m, FULL)
    block(m, 0, 0, 8.8, 5.6, 0.2, 5.6, 'ashlar', 'gravel', 'lobby', 0.14)
    block(m, 0, 0, 7.0, 4.4, 5.6, 7.9, 'pairs', 'terrace', ledge=0.08)
    small(m, 0, 2.95, 4.6, 0.6, 0.2, 0.45, 'step', 'step', sides='sew')
    small(m, 0, 2.95, 4.2, 0.35, 0.45, 3.6, 'columns', None, sides='sew')
    small(m, 0, 2.98, 4.5, 0.5, 3.6, 4.2, 'stone', 'sill', sides='sew')
    block(m, 0, 0, 4.0, 3.4, 7.9, 12.6, 'piers', 'terrace')
    block(m, 0, 0, 3.2, 3.9, 7.9, 11.6, 'piers', 'terrace')
    block(m, 0, 0, 2.7, 2.5, 12.6, 14.4, 'piers', 'terrace', ledge=0.08)
    for x in (-1, 1):
        for y in (-1, 1):
            small(m, x * 1.6, y * 1.35, 0.45, 0.45, 12.6, 13.6, 'stone', 'sill')
    drum(m, 0, 0, [(14.4, 1.05), (15.7, 1.0)], 'crown', across=0.5)
    drum(m, 0, 0, [(15.7, 1.15), (16.0, 0.8), (16.6, 0.55), (17.0, 0.16), (18, 0)], 'copper')
    for x in (-3.5, 3.5):
        shed(m, x, -1.2, 1.0, 1.2, 5.7)
        small(m, x, 0.8, 0.9, 1.6, 5.7, 5.95, 'skylight', 'skylight')


def fins(m, x, y, w, d, z0, z1, every, deep=0.14):
    """Thin stone piers that run up a tower's sides and stand above them."""
    if m.far:
        return
    for s, (nx, ny) in SIDES.items():
        wide = w if ny else d
        count = max(2, round(wide / every))
        for k in range(count):
            q = (k + 0.5) / count * wide - wide / 2
            px, py = x + nx * (w / 2 + deep / 2) + (q if ny else 0), y + ny * (d / 2 + deep / 2) + (q if nx else 0)
            box(m, px, py, 0.2 if ny else deep, 0.2 if nx else deep, z0, z1, 'sill', 'sill', sides=s + ('ew' if ny else 'ns'))


def bank_tower(m, dice):
    """30 high: a broad stone shaft with stepped shoulders under a steep copper roof."""
    paved(m, FULL)
    block(m, 0, 0, 9.0, 6.4, 0.2, 5.2, 'ashlar', 'terrace', 'lobby', 0.1)
    on_wall(m, 'portal', 0, 3.2, 2.2, 0.2, 3.7)
    small(m, 0, 3.3, 2.8, 0.3, 0.2, 0.36, 'step', 'step', sides='sew')
    block(m, 0, 0, 7.8, 4.6, 5.2, 11.5, 'piers', 'terrace')
    block(m, 0, 0, 6.6, 5.4, 5.2, 14.5, 'piers', 'terrace')
    block(m, 0, 0, 5.4, 4.4, 11.5, 21.5, 'piers', 'terrace')
    block(m, 0, 0, 4.2, 5.0, 14.5, 19.6, 'piers', 'terrace')
    block(m, 0, 0, 4.5, 3.7, 21.5, 24.2, 'piers', 'terrace', ledge=0.08)
    fins(m, 0, 0, 4.2, 5.0, 18.2, 20.2, 1.4)
    for x in (-1, 1):
        for y in (-1, 1):
            box(m, x * 2.35, y * 1.85, 0.6, 0.6, 21.5, 23.0, 'stone', 'sill')
            small(m, x * 1.95, y * 1.55, 0.45, 0.45, 24.2, 25.5, 'stone', 'sill')
            small(m, x * 3.5, y * 2.5, 0.8, 0.6, 5.3, 6.4, 'vents', 'zinc', across=(0, 0.1))
    box(m, 0, 0, 3.6, 2.9, 24.2, 25.2, 'crown', None, across=(0, 0.25))
    hip(m, 0, 0, 3.6, 2.9, 25.2, 3.0, 'copper', 0.9, 0.12)
    for s, (nx, ny) in SIDES.items():
        small(m, nx * 1.25, ny * 0.95, 0.5, 0.5, 25.5, 26.6, 'crown', 'copper', across=(0, 0.03))
    box(m, 0, 0, 0.7, 0.6, 28.0, 28.9, 'crown', None, across=(0, 0.06))
    drum(m, 0, 0, [(28.9, 0.5), (29.3, 0.12), (30, 0)], 'copper')


def great_tower(m, dice):
    """46 high: wings that step back one after the other, a shaft with cut corners, and an eight-sided stone lantern."""
    paved(m, FULL)
    block(m, 0, 0, 9.2, 6.6, 0.2, 6.0, 'ashlar', 'terrace', 'lobby', 0.1)
    for s, y in (('s', 3.3), ('n', -3.3)):
        on_wall(m, 'portal', 0, y, 2.6, 0.2, 4.4, s)
        small(m, 0, y * 1.02, 3.2, 0.24, 0.2, 0.36, 'step', 'step')
    block(m, 0, 0, 8.4, 4.4, 6.0, 12.5, 'piers', 'terrace')
    block(m, 0, 0, 6.4, 5.9, 6.0, 15.5, 'piers', 'terrace')
    block(m, 0, 0, 7.2, 3.6, 12.5, 19.0, 'piers', 'terrace')
    block(m, 0, 0, 4.4, 5.3, 15.5, 23.0, 'piers', 'terrace')
    block(m, 0, 0, 5.6, 4.2, 15.5, 31.5, 'piers', 'terrace')
    block(m, 0, 0, 4.5, 4.9, 23.0, 30.0, 'piers', 'terrace')
    block(m, 0, 0, 4.4, 3.6, 31.5, 35.4, 'piers', 'terrace')
    block(m, 0, 0, 3.4, 4.0, 31.5, 34.2, 'piers', 'terrace')
    fins(m, 0, 0, 4.5, 4.9, 28.0, 30.7, 1.5)
    fins(m, 0, 0, 5.6, 4.2, 29.5, 32.2, 1.4)
    fins(m, 0, 0, 4.4, 3.6, 33.5, 36.0, 1.1)
    for x in (-1, 1):
        for y in (-1, 1):
            box(m, x * 2.35, y * 1.75, 0.6, 0.6, 31.5, 33.4, 'stone', 'sill')
            small(m, x * 1.75, y * 1.4, 0.5, 0.5, 35.4, 37.0, 'stone', 'sill')
            small(m, x * 3.9, y * 2.6, 0.7, 0.7, 6.1, 7.3, 'stone', 'sill')
    drum(m, 0, 0, [(35.4, 1.65), (37.8, 1.6)], 'crown', across=0.6)
    drum(m, 0, 0, [(37.8, 1.75), (38.0, 1.3)], 'sill')
    drum(m, 0, 0, [(38.0, 1.25), (39.9, 1.2)], 'crown', across=0.4)
    drum(m, 0, 0, [(39.9, 1.35), (40.2, 1.05), (41.2, 0.8), (42.0, 0.35), (42.4, 0.2)], 'copper')
    drum(m, 0, 0, [(42.3, 0.2), (44.0, 0.12), (46, 0)], 'bronze', 4)


def station(m, dice):
    """10 high: a brick railway hall with great arched windows under tiles, and a slim tower to one side."""
    paved(m, FULL)
    block(m, 0.7, 0.2, 7.4, 4.6, 0.2, 3.4, 'brick piers', 'gravel', 'lobby', 0.1, shift=3)
    box(m, 0.7, 0.2, 4.6, 4.9, 0.2, 5.0, 'stone', None)
    for x in (-0.75, 0.7, 2.15):
        for y, s in ((2.65, 's'), (-2.25, 'n')):
            on_wall(m, 'tall window', x, y, 1.25, 0.9, 4.6, s)
    if m.far:
        for y, s in ((2.7, 's'), (-2.3, 'n')):
            sheet_of(m, 'tall window', *side_of(0.7, y, 3.6, 0, s), 0.9, 4.6, s)
    hip(m, 0.7, 0.2, 4.6, 4.9, 5.0, 1.7, 'clay', 2.4, 0.2)
    small(m, 0.7, 2.95, 5.4, 0.7, 1.5, 1.66, 'canopy', 'zinc')
    block(m, -3.75, 1.2, 1.5, 1.7, 0.2, 7.0, 'brick piers', None)
    box(m, -3.75, 1.2, 1.6, 1.8, 7.0, 8.5, 'stone', 'terrace')
    for s, (nx, ny) in SIDES.items():
        on_wall(m, 'clock', -3.75 + nx * 0.8, 1.2 + ny * 0.9, 1.1, 7.2, 8.3, s)
    hip(m, -3.75, 1.2, 1.6, 1.8, 8.5, 1.6, 'clay', 0, 0.14)


def water_tower(m, dice):
    """10.6 high: a round brick water tower over a low pump house."""
    paved(m, FULL)
    round_wall(m, -1.9, 0, 1.75, 0.2, 7.0, 'sash', None)
    drum(m, -1.9, 0, [(6.3, 1.75), (6.8, 2.15), (8.4, 2.15)], 'crown', 12, 0.8)
    drum(m, -1.9, 0, [(8.4, 2.4), (9.5, 0.75), (9.9, 0.55), (10.6, 0)], 'copper', 12)
    block(m, 2.2, 0.2, 4.2, 5.0, 0.2, 3.6, 'ashlar', None, 'docks', shift=5)
    hip(m, 2.2, 0.2, 4.2, 5.0, 3.6, 1.5, 'brown tiles', 1.6, 0.18)
    small(m, 3.4, -1.2, 0.6, 0.6, 4.0, 6.6, 'chimney', 'iron')
    if not m.far:
        for x, y in ((-3.9, 2.6), (-0.4, 2.7), (-4.0, -2.6)):
            tree(m, dice, x, y, 0.6)


def brick_town_hall(m, dice):
    """18 high: a plain brick hall round a yard and one tall square tower at its corner."""
    paved(m, FULL)
    block(m, 0.6, -1.9, 7.8, 2.4, 0.2, 5.6, 'sash', None, 'lobby', shift=2)
    hip(m, 0.6, -1.9, 7.8, 2.4, 5.6, 1.4, 'brown tiles', 5.6, 0.2)
    block(m, 3.3, 1.2, 2.4, 3.8, 0.2, 5.6, 'sash', None, 'lobby', sides='sew', shift=7)
    hip(m, 3.3, 0.7, 2.4, 4.8, 5.6, 1.4, 'brown tiles', 2.6, 0.2)
    block(m, -2.5, 1.0, 3.0, 3.2, 0.2, 13.6, 'sash', 'terrace', ledge=0.08)
    on_wall(m, 'portal', -2.5, 2.6, 1.5, 0.2, 2.8)
    box(m, -2.5, 1.0, 2.6, 2.8, 13.6, 15.4, 'crown', 'terrace', across=(0, 0.2))
    drum(m, -2.5, 1.0, [(15.4, 1.0), (16.2, 0.95)], 'columns', 8)
    drum(m, -2.5, 1.0, [(16.2, 1.2), (16.7, 0.6), (18, 0)], 'copper')
    for s, (nx, ny) in SIDES.items():
        on_wall(m, 'clock', -2.5 + nx * 1.5, 1.0 + ny * 1.6, 1.7, 11.2, 12.9, s)
    if not m.far:
        tree(m, dice, 0.4, 1.0, 0.75)
        tree(m, dice, 1.1, 2.6, 0.55)


def domed_library(m, dice):
    """17 high: a broad stone library under a great copper dome."""
    paved(m, FULL)
    block(m, 0, 0, 9.0, 5.0, 0.2, 5.4, 'ashlar', 'gravel', 'lobby', 0.14, shift=4)
    block(m, 0, 0, 5.8, 6.0, 0.2, 6.8, 'ashlar', 'terrace', 'lobby', 0.12, shift=1)
    small(m, 0, 3.12, 5.0, 0.36, 0.2, 0.45, 'step', 'step', sides='sew')
    small(m, 0, 3.1, 4.6, 0.3, 0.45, 5.0, 'columns', 'sill', sides='sew')
    drum(m, 0, 0, [(6.8, 2.75), (7.4, 2.7)], 'stone', 16)
    drum(m, 0, 0, [(7.4, 2.45), (10.0, 2.45)], 'crown', 16, 1)
    drum(m, 0, 0, [(10.0, 2.7), (10.3, 2.5)], 'stone', 16)
    drum(m, 0, 0, [(10.3, 2.4), (11.7, 2.15), (13.0, 1.6), (13.9, 0.75)], 'copper', 16)
    drum(m, 0, 0, [(13.8, 0.7), (15.2, 0.66)], 'crown', 8, 0.25)
    drum(m, 0, 0, [(15.2, 0.8), (15.9, 0.35), (17.0, 0)], 'copper')
    for x in (-3.7, 3.7):
        small(m, x, 0, 0.9, 2.6, 5.5, 5.9, 'skylight', 'skylight')


def stepped_offices(m, dice):
    """30 high: a wide mountain of buff brick that steps back on every side."""
    paved(m, FULL)
    steps = [(9.0, 6.4, 7.0), (8.0, 5.7, 10.4), (7.0, 5.1, 13.8), (6.0, 4.5, 17.2), (5.0, 3.9, 20.6), (4.0, 3.3, 24.0)]
    low = 0.2
    for k, (w, d, high) in enumerate(steps):
        block(m, 0, 0, w, d, low, high, 'brick piers', 'terrace', 'shops' if k == 0 else None, 0.0, shift=6)
        low = high
    block(m, 0, 0, 3.0, 6.0, 7.0, 15.6, 'piers', 'terrace')
    block(m, 0, 0, 2.6, 4.6, 15.6, 22.4, 'piers', 'terrace')
    fins(m, 0, 0, 4.0, 3.3, 22.4, 24.8, 1.0)
    for x in (-1, 1):
        for y in (-1, 1):
            small(m, x * 2.3, y * 1.75, 0.4, 0.4, 20.6, 21.7, 'sill', 'sill')
            small(m, x * 3.3, y * 2.35, 0.4, 0.4, 13.8, 14.9, 'sill', 'sill')
    box(m, 0, 0, 2.9, 2.3, 24.0, 26.6, 'crown', 'terrace', across=(0, 0.2))
    box(m, 0, 0, 1.8, 1.4, 26.6, 28.2, 'crown', 'zinc', across=(0, 0.12))
    drum(m, 0, 0, [(28.2, 0.14), (30, 0)], 'bronze', 4)


def round_tower(m, dice):
    """29 high: a round banded tower between two lower wings, in the taste of the 1930s."""
    paved(m, FULL)
    block(m, 0, -0.6, 9.0, 4.8, 0.2, 7.6, 'bands', 'felt', 'shops', shift=3)
    block(m, 0, -0.8, 6.8, 4.0, 7.6, 12.0, 'bands', 'felt')
    round_wall(m, 0, 0.35, 2.95, 0.2, 21.0, 'bands', 'terrace', 16)
    round_wall(m, 0, 0.35, 2.2, 21.0, 24.4, 'bands', 'terrace', 16)
    drum(m, 0, 0.35, [(24.4, 1.5), (26.2, 1.5)], 'crown', 12, 0.6)
    drum(m, 0, 0.35, [(26.2, 1.7), (26.6, 1.2), (27.1, 0.2)], 'zinc', 12)
    drum(m, 0, 0.35, [(27.0, 0.16), (29.4, 0)], 'iron', 4)
    for x in (-3.8, 3.8):
        shed(m, x, -1.6, 0.9, 1.4, 7.6)
        small(m, x, 0.6, 0.8, 1.6, 7.6, 7.95, 'skylight', 'skylight')


def broad_tower(m, dice):
    """46 high: buff brick that climbs to one side, with stone fins and a flat crown under a mast."""
    paved(m, FULL)
    block(m, 0, 0, 9.2, 6.6, 0.2, 8.0, 'brick piers', 'terrace', 'lobby', 0.1, shift=5)
    block(m, 0.4, 0, 8.0, 5.6, 8.0, 15.0, 'brick piers', 'terrace')
    block(m, 0.9, 0, 6.6, 5.0, 15.0, 23.0, 'brick piers', 'terrace')
    block(m, 1.4, 0, 5.2, 4.6, 23.0, 36.5, 'brick piers', 'terrace')
    block(m, 1.4, 0, 3.6, 5.4, 15.0, 33.0, 'piers', 'terrace')
    block(m, 1.4, 0, 4.0, 3.8, 36.5, 40.0, 'brick piers', 'terrace')
    fins(m, 1.4, 0, 5.2, 4.6, 34.0, 37.4, 1.1)
    fins(m, 1.4, 0, 4.0, 3.8, 38.4, 41.0, 1.0)
    fins(m, 0.9, 0, 6.6, 5.0, 21.6, 23.7, 1.4)
    box(m, 1.4, 0, 3.0, 2.8, 40.0, 42.4, 'crown', 'terrace', across=(0, 0.25))
    drum(m, 1.4, 0, [(42.4, 0.5), (43.2, 0.4), (43.3, 0.16), (46.3, 0)], 'bronze', 6)
    tank(m, -2.4, -1.4, 15.0, 0.6)
    shed(m, -2.9, 1.2, 1.0, 1.4, 15.0)
    on_wall(m, 'portal', 1.4, 3.3, 2.4, 0.2, 4.0)
    small(m, -3.9, 0, 0.6, 3.0, 8.1, 8.5, 'skylight', 'skylight')


def steep_tower(m, dice):
    """47 high: a brown brick shaft with a stone head and a very steep slate roof between four turrets."""
    paved(m, FULL)
    block(m, 0, 0, 9.0, 6.4, 0.2, 5.4, 'ashlar', 'gravel', 'shops', 0.12, shift=8)
    block(m, 0, -0.3, 8.4, 4.6, 5.4, 16.0, 'sash', 'tar', ledge=0.1, other={'n': 'stairs'})
    for x in (-3.1, 3.1):
        hip(m, x, -0.3, 1.9, 4.2, 16.1, 1.7, 'slate', 2.4, 0)
    block(m, 0, 0, 4.9, 5.0, 5.4, 30.0, 'sash', 'terrace', ledge=0.1)
    block(m, 0, 0, 4.3, 4.4, 30.0, 34.4, 'ashlar', 'terrace', ledge=0.12)
    hip(m, 0, 0, 3.5, 3.6, 34.5, 10.6, 'slate', 0, 0.1)
    drum(m, 0, 0, [(43.6, 0.36), (44.8, 0.3), (47.0, 0)], 'copper', 6)
    for x in (-1, 1):
        for y in (-1, 1):
            drum(m, x * 1.95, y * 2.0, [(32.8, 0.48), (35.9, 0.48)], 'crown', 6, 0.2)
            drum(m, x * 1.95, y * 2.0, [(35.9, 0.58), (38.0, 0)], 'copper', 6)
    for s, (nx, ny) in SIDES.items():
        small(m, nx * 1.25, ny * 1.3, 0.8, 0.8, 34.6, 37.0, 'crown', 'copper', across=(0, 0.06))
    on_wall(m, 'portal', 0, 3.2, 2.2, 0.2, 3.8)


# ---- Whole blocks. ----
def warehouse_store(m, dice):
    """15: a great brick store that steps back in terraces, with two tanks."""
    paved(m, FULL)
    block(m, 0, 0, 9.0, 6.4, 0.2, 7.6, 'loft', 'tar', 'shops', 0.1, shift=1)
    block(m, -0.5, -0.4, 7.2, 4.9, 7.6, 10.8, 'loft', 'tar', ledge=0.06)
    block(m, -1.0, -0.7, 5.2, 3.6, 10.8, 13.0, 'loft', 'felt', ledge=0.06)
    shed(m, -2.3, -0.8, 1.6, 1.8, 13.1, 1.0)
    tank(m, 0.4, -1.2, 13.1, 0.62)
    tank(m, 2.4, -1.6, 10.9, 0.52)
    shed(m, 2.3, 0.6, 0.9, 1.2, 10.9)
    small(m, 3.7, 0.6, 0.9, 2.6, 7.7, 8.1, 'skylight', 'skylight')
    small(m, -2.6, 2.6, 2.2, 0.6, 7.7, 8.05, 'skylight', 'skylight')
    small(m, 0, 3.3, 2.6, 0.36, 1.5, 1.64, 'canopy', 'canopy')


def hotel(m, dice):
    """21: brown brick wings round a light court, a stone base and tiled pavilions on top."""
    paved(m, FULL)
    block(m, 0, 0, 9.0, 6.4, 0.2, 3.4, 'ashlar', 'gravel', 'shops', 0.1, shift=4)
    block(m, 0, -1.7, 8.4, 2.7, 3.4, 16.8, 'sash', 'tar', ledge=0.12, other={'n': 'stairs'})
    for x in (-2.85, 2.85):
        block(m, x, 1.1, 2.7, 3.7, 3.4, 16.8, 'sash', 'tar', ledge=0.12, sides='sew')
        box(m, x, 1.2, 2.1, 2.6, 16.9, 18.3, 'crown', None, across=(0, 0.2))
        hip(m, x, 1.2, 2.1, 2.6, 18.3, 1.3, 'clay', 0.6)
    small(m, 0, 1.3, 1.8, 2.6, 3.5, 3.95, 'skylight', 'skylight')
    box(m, 0, -1.7, 2.6, 1.9, 16.9, 18.4, 'vents', 'zinc', across=(0, 0.2))
    tank(m, 0, -1.7, 18.4, 0.62)
    small(m, 0, 3.32, 2.8, 0.32, 1.5, 1.66, 'canopy', 'canopy')


def twin_towers(m, dice):
    """25: brown brick flats with a pair of towers under copper lanterns."""
    paved(m, FULL)
    block(m, 0, 0, 9.0, 6.4, 0.2, 3.4, 'ashlar', 'gravel', 'lobby', 0.1, shift=6)
    block(m, 0, 0, 8.6, 5.4, 3.4, 13.4, 'sash', 'felt', ledge=0.1, other={'n': 'stairs'})
    for x in (-2.7, 2.7):
        block(m, x, 0, 2.9, 4.0, 13.4, 19.6, 'sash', 'terrace', ledge=0.08)
        block(m, x, 0, 2.1, 2.8, 19.6, 21.6, 'ashlar', 'terrace')
        drum(m, x, 0, [(21.6, 0.85), (23.2, 0.8)], 'crown', across=0.3)
        drum(m, x, 0, [(23.2, 0.95), (24.0, 0.5), (25.0, 0)], 'copper')
        for y in (-1.7, 1.7):
            small(m, x, y, 1.0, 0.35, 19.7, 20.7, 'crown', 'sill', across=(0, 0.06))
    shed(m, 0, -0.8, 1.4, 1.2, 13.5)
    small(m, 0, 1.4, 1.4, 1.6, 13.5, 13.85, 'skylight', 'skylight')
    on_wall(m, 'portal', 0, 3.2, 1.7, 0.2, 3.1)


def slab_tower(m, dice):
    """30: a thin wide slab of grey stone whose ends step down."""
    paved(m, FULL)
    block(m, 0, 0, 9.0, 6.2, 0.2, 4.6, 'ashlar', 'gravel', 'lobby', 0.1, shift=3)
    block(m, 0, 0, 8.6, 3.2, 4.6, 14.0, 'pairs', 'terrace', ledge=0.06)
    block(m, 0, 0, 7.0, 3.8, 4.6, 20.5, 'pairs', 'terrace')
    block(m, 0, 0, 5.2, 3.3, 20.5, 24.6, 'pairs', 'terrace')
    block(m, 0, 0, 3.0, 4.4, 4.6, 25.8, 'piers', 'terrace')
    box(m, 0, 0, 2.4, 3.0, 25.8, 27.4, 'crown', 'gravel', across=(0, 0.2))
    drum(m, 0, 0, [(27.4, 0.12), (30, 0)], 'iron', 4)
    for x in (-1, 1):
        shed(m, x * 2.0, 0, 0.9, 1.4, 24.6, 0.9)
        shed(m, x * 3.0, -2.4, 1.6, 0.8, 4.7)
        small(m, x * 3.0, 2.4, 1.6, 0.8, 4.7, 5.0, 'skylight', 'skylight')


def insurance_tower(m, dice):
    """35: buff brick, off to one side of its base, with stone fins round its head."""
    paved(m, FULL)
    block(m, 0, 0, 9.0, 6.4, 0.2, 7.8, 'brick piers', 'gravel', 'shops', 0.1, shift=5)
    block(m, -0.6, 0, 7.0, 5.0, 7.8, 13.2, 'brick piers', 'terrace')
    block(m, -1.0, 0, 5.4, 4.4, 13.2, 27.5, 'brick piers', 'terrace')
    block(m, -1.0, 0, 4.2, 5.2, 13.2, 24.4, 'brick piers', 'terrace')
    block(m, -1.0, 0, 4.2, 3.5, 27.5, 32.0, 'brick piers', 'terrace')
    fins(m, -1.0, 0, 5.4, 4.4, 25.6, 28.1, 1.4)
    fins(m, -1.0, 0, 4.2, 3.5, 30.4, 32.7, 1.2)
    box(m, -1.0, 0, 3.0, 2.4, 32.0, 33.8, 'crown', None, across=(0, 0.2))
    hip(m, -1.0, 0, 3.0, 2.4, 33.8, 1.3, 'slate', 0.6)
    shed(m, 2.2, -0.8, 1.0, 1.4, 13.2)
    tank(m, 3.6, -1.9, 7.9, 0.55)
    small(m, 3.6, 1.2, 0.9, 2.2, 7.9, 8.25, 'skylight', 'skylight')


# ---- Half blocks, low to high. ----
def corner_shops(m, dice):
    """5: two brick houses over shops, one a storey higher."""
    paved(m, HALF)
    block(m, 0, 1.55, 4.4, 3.3, 0.2, 4.4, 'sash', 'tar', 'shops', 0.12, sides='sew', shift=2)
    block(m, 0, -1.6, 4.4, 3.0, 0.2, 5.3, 'ashlar', 'gravel', 'shops', 0.12, shift=6)
    shed(m, 1.1, -2.0, 1.1, 1.0, 5.4, 0.7)
    small(m, -1.3, 0.9, 0.45, 0.9, 4.5, 5.4, 'chimney', 'iron')
    small(m, 0.9, 1.7, 1.2, 1.4, 4.5, 4.8, 'skylight', 'skylight')
    small(m, -1.2, -2.2, 0.5, 0.8, 5.4, 6.1, 'chimney', 'iron')


def inn(m, dice):
    """6: a stone inn with tiled wings and a yard between them."""
    paved(m, HALF)
    block(m, -1.0, 0, 2.3, 6.2, 0.2, 4.5, 'ashlar', None, 'shops', shift=10)
    hip(m, -1.0, 0, 2.3, 6.2, 4.5, 1.3, 'clay', 4.0)
    block(m, 1.15, 1.95, 2.0, 2.3, 0.2, 3.4, 'ashlar', None, 'shops', sides='sen', shift=12)
    hip(m, 1.05, 1.95, 2.2, 2.3, 3.4, 1.0, 'clay', 0, 0.12)
    small(m, 1.1, -1.9, 1.9, 1.9, 0.2, 2.2, 'staves', 'zinc', sides='sen')
    if not m.far:
        tree(m, dice, 1.35, 0.05, 0.6)
        stack(m, -1.0, -1.6, 5.0, 6.4, 0.5, 0.7)
        stack(m, -1.0, 1.3, 5.0, 6.4, 0.5, 0.7)


def workshop(m, dice):
    """6: a workshop with a raised glass roof."""
    paved(m, HALF)
    block(m, 0, 0, 4.4, 6.5, 0.2, 5.0, 'loft', 'tar', 'docks', 0.06, shift=1)
    box(m, 0, -0.3, 1.9, 4.8, 5.0, 5.8, 'skylight', None, foot=0.8)
    hip(m, 0, -0.3, 1.9, 4.8, 5.8, 0.6, 'zinc', 4.0, 0.12)
    shed(m, -1.5, 2.4, 0.8, 0.9, 5.1, 0.8)
    small(m, 1.6, -2.6, 0.5, 0.5, 5.0, 7.0, 'chimney', 'iron')


def picture_house(m, dice):
    """8: a cinema with a tall blank front and a low vaulted hall behind."""
    paved(m, HALF)
    block(m, 0, -0.8, 4.3, 5.0, 0.2, 4.8, 'sash', None, 'docks', sides='enw', other={'n': 'stairs'})
    hip(m, 0, -0.8, 4.3, 5.0, 4.8, 1.3, 'zinc', 3.6, 0.08)
    box(m, 0, 2.35, 4.5, 1.6, 0.2, 6.6, 'stone', 'terrace', sides='enw')
    sheet_of(m, 'cinema', *side_of(0, 3.2, 4.5, 0, 's'), 0.2, 6.6, 's')
    small(m, 0, 3.32, 3.8, 0.34, 1.75, 2.1, 'canopy', 'sill')
    box(m, 0, 2.4, 1.7, 1.3, 6.6, 7.5, 'crown', 'terrace', across=(0, 0.16))
    small(m, 0, 2.6, 0.3, 0.9, 7.5, 8.4, 'sill', 'sill')


def flats(m, dice):
    """9: brick flats round a narrow court, fire stairs on the street, a tank above."""
    paved(m, HALF)
    block(m, -1.15, 0, 2.1, 6.4, 0.2, 7.6, 'sash', 'tar', 'shops', 0.1, other={'w': 'stairs'}, shift=3)
    block(m, 1.2, 1.6, 2.2, 3.0, 0.2, 7.6, 'sash', 'tar', 'shops', 0.1, sides='sen', shift=7)
    block(m, 1.2, -1.95, 2.2, 2.4, 0.2, 7.6, 'sash', 'tar', None, 0.1, sides='sen', other={'e': 'stairs'})
    shed(m, -1.1, 1.8, 1.0, 1.1, 7.7, 0.8)
    tank(m, 1.2, -1.9, 7.7, 0.52)
    small(m, 1.2, 2.2, 0.8, 0.45, 7.7, 8.5, 'chimney', 'iron')


def mansard(m, dice):
    """10: a stone house of flats under a steep slate roof with dormers."""
    paved(m, HALF)
    block(m, 0, 0, 4.3, 6.4, 0.2, 7.6, 'ashlar', None, 'shops', shift=8)
    small(m, 0, 0, 4.6, 6.7, 7.45, 7.75, 'sill', 'sill')
    a, b = (2.1, 3.15), (1.5, 2.55)
    for s, (nx, ny) in SIDES.items():
        (p, q), (r, t) = side_of(0, 0, 2 * a[0], 2 * a[1], s), side_of(0, 0, 2 * b[0], 2 * b[1], s)
        slope(m, [(*p, 7.75), (*q, 7.75), (*t, 9.4), (*r, 9.4)], 'slate')
    top(m, 0, 0, 2 * b[0], 2 * b[1], 9.4, 'zinc')
    for y in (-1.7, 0, 1.7):
        for x in (-1.72, 1.72):
            small(m, x, y, 0.55, 0.75, 7.9, 9.0, 'tall window', 'zinc', sides='sn' + ('e' if x > 0 else 'w'))
    for y in (-2.0, 1.2):
        small(m, 0.2, y, 1.1, 0.45, 9.4, 10.3, 'chimney', 'iron')


def printing_house(m, dice):
    """12: a brick loft with broad steel windows, a stair tower on its corner and a tank."""
    paved(m, HALF)
    block(m, 0, 0, 4.4, 6.4, 0.2, 10.0, 'loft', 'tar', 'docks', 0.1, shift=4)
    block(m, 1.35, -2.1, 1.7, 2.1, 10.0, 11.8, 'sash', 'felt', ledge=0.06)
    tank(m, -1.0, -1.2, 10.1, 0.62)
    shed(m, -1.0, 1.7, 1.2, 1.4, 10.1, 0.75)
    small(m, 1.1, 1.2, 1.1, 2.2, 10.1, 10.45, 'skylight', 'skylight')


def terrace_flats(m, dice):
    """14: dark brick with cream bands, its top floors set back."""
    paved(m, HALF)
    block(m, 0, 0, 4.4, 6.4, 0.2, 10.2, 'bands', 'felt', 'lobby', 0.0, shift=2)
    block(m, 0, -0.4, 3.5, 4.8, 10.2, 12.4, 'bands', 'felt')
    block(m, 0, -0.8, 2.5, 3.0, 12.4, 13.6, 'bands', 'terrace')
    shed(m, 0.4, -1.4, 1.0, 1.0, 13.6, 0.7)
    small(m, -1.0, 2.5, 1.4, 0.5, 10.2, 10.6, 'hedge', 'hedge')
    small(m, 1.0, 2.5, 1.0, 0.5, 10.2, 10.6, 'hedge', 'hedge')
    on_wall(m, 'portal', 0, 3.2, 1.1, 0.2, 2.1)


def rounded_flats(m, dice):
    """17: cream bands that run round a curved end, in the taste of the 1930s."""
    paved(m, HALF)
    block(m, 0, -1.0, 4.4, 4.4, 0.2, 14.4, 'bands', None, 'lobby', sides='enw', shift=5)
    round_wall(m, 0, 1.2, 2.2, 0.2, 14.4, 'bands', 'felt', 6, (0, math.pi), 0.95)
    top(m, 0, -1.0, 4.4, 4.4, 14.4, 'felt')
    block(m, 0, -1.3, 3.0, 2.9, 14.4, 16.6, 'bands', 'felt')
    drum(m, 0, 0.9, [(14.4, 1.2), (15.9, 1.2), (16.0, 0)], 'vents', 8, 0.4)
    shed(m, 0, -1.8, 1.2, 1.0, 16.6, 0.7)


def office(m, dice):
    """20: grey stone in three steps, with a slate lodge on top."""
    paved(m, HALF)
    block(m, 0, 0, 4.4, 6.5, 0.2, 11.0, 'pairs', 'gravel', 'shops', 0.1, shift=1)
    block(m, 0, 0, 3.7, 5.2, 11.0, 15.4, 'pairs', 'terrace')
    block(m, 0, 0, 3.0, 5.7, 11.0, 13.6, 'pairs', 'terrace')
    block(m, 0, 0, 2.8, 3.8, 15.4, 18.2, 'pairs', 'terrace', ledge=0.08)
    hip(m, 0, 0, 2.0, 2.8, 18.3, 1.6, 'slate', 0.9)
    shed(m, 0, 2.2, 1.0, 0.6, 15.4, 0.8)


def brick_tower(m, dice):
    """25: a slim tower of buff brick with stone fins and a tank behind its parapet."""
    paved(m, HALF)
    block(m, 0, 0, 4.5, 6.6, 0.2, 7.4, 'brick piers', 'gravel', 'lobby', 0.1, shift=7)
    block(m, 0, -0.2, 3.9, 5.0, 7.4, 19.4, 'brick piers', 'terrace')
    block(m, 0, -0.2, 3.1, 4.0, 19.4, 22.4, 'brick piers', 'terrace')
    fins(m, 0, -0.2, 3.9, 5.0, 18.0, 20.0, 1.9)
    box(m, 0, -0.8, 1.8, 1.8, 22.4, 23.6, 'crown', 'terrace', across=(0, 0.16))
    if not m.far:
        tank(m, 0, 1.0, 22.4, 0.55)
    small(m, -1.2, 2.8, 1.2, 0.7, 7.5, 7.85, 'skylight', 'skylight')


def stone_tower(m, dice):
    """31: a slim limestone tower of crossed steps with a copper cap."""
    paved(m, HALF)
    block(m, 0, 0, 4.5, 6.6, 0.2, 8.4, 'piers', 'terrace', 'lobby', 0.08, shift=9)
    block(m, 0, 0, 4.1, 4.2, 8.4, 20.5, 'piers', 'terrace')
    if not m.far:
        block(m, 0, 0, 3.2, 5.4, 8.4, 17.4, 'piers', 'terrace')
    block(m, 0, 0, 3.1, 4.4, 17.4, 25.4, 'piers', 'terrace')
    block(m, 0, 0, 2.5, 2.8, 25.4, 28.0, 'piers', 'terrace')
    fins(m, 0, 0, 3.1, 4.4, 24.2, 26.1, 1.5)
    small(m, 0, 0, 1.6, 1.8, 28.0, 29.2, 'crown', None, across=(0, 0.14))
    if m.far:
        hip(m, 0, 0, 1.8, 2.0, 28.0, 3.0, 'copper', 0, 0)
    else:
        hip(m, 0, 0, 1.6, 1.8, 29.2, 1.8, 'copper', 0, 0.1)
    on_wall(m, 'portal', 0, 3.3, 1.6, 0.2, 2.9)


# ---- Houses, a quarter of a block each. ----
def yard(m, dice, plants, path=-0.55):
    """A plot with a strip of pavement, grass, a path to the door and bushes."""
    m.ground(QUARTER, 'pavement')
    top(m, 0, -0.12, 4.6, 3.1, 0.25, 'lawn')
    if not m.far:
        top(m, path, 1.45, 0.5, 0.55, 0.28, 'path')
        for x, y, r in plants:
            bush(m, dice, x, y, r)


def bush(m, dice, x, y, r):
    """A low round bush, 12 triangles."""
    lumps = dice.uniform(0.85, 1.15, 4)
    turn = dice.uniform(0, 1)
    ring = lambda k, wide, h: (x + wide * lumps[k % 4] * math.cos(turn + k * math.pi / 2), y + wide * lumps[k % 4] * math.sin(turn + k * math.pi / 2), h)
    mid = np.array((x, y, 0.2 + r * 0.6))
    for k in range(4):
        f = [ring(k, r * 0.9, 0.2), ring(k + 1, r * 0.9, 0.2), ring(k + 1, r, 0.2 + r * 1.2), ring(k, r, 0.2 + r * 1.2)]
        m.face(f, [np.array(p) - mid for p in f], [spot(m, 'foliage', *p) for p in ((k / 4, 0.9), (k / 4 + 0.25, 0.9), (k / 4 + 0.25, 0.4), (k / 4, 0.4))], 0, [74, 74, 104, 104])
        f = [f[3], f[2], (x, y, 0.2 + r * 1.9)]
        m.face(f, [np.array(p) - mid for p in f], [spot(m, 'foliage', *p) for p in ((k / 4, 0.4), (k / 4 + 0.25, 0.4), (k / 4 + 0.12, 0))], 0, [104, 104, 122])


def home(m, x, y, w, d, high, strip, sides='senw', storeys=2):
    """The walls of a house. The door is in the second window of its front."""
    v0, v1 = (strip + (0 if storeys == 2 else 0.5)) / 8, (strip + 1) / 8 - 0.001
    for s in sides:
        first, last = {'s': (0, 4), 'n': (7, 11)}.get(s, (4, 7))
        a, b = side_of(x, y, w, d, s)
        upright(m, a, b, 0.2, 0.2 + high, s, [m.sheet.uv('homes', p / 16, v) for p, v in ((first, v1), (last, v1), (last, v0 + 0.001), (first, v0 + 0.001))], 0.84, 16)


def stack(m, x, y, z0, z1, w=0.42, d=0.42):
    small(m, x, y, w, d, z0, z1, 'chimney', 'iron')


def brick_house(m, dice):
    yard(m, dice, [(1.95, 1.15, 0.3)], -0.5)
    home(m, 0, -0.15, 3.7, 2.4, 1.95, 0)
    gable(m, 0, -0.15, 3.7, 2.4, 2.15, 1.05, 'clay', 0)
    stack(m, 1.35, -0.35, 2.5, 3.55)
    small(m, -0.47, 1.2, 0.8, 0.32, 1.25, 1.36, 'sill', 'clay', sides='sew')


def stucco_house(m, dice):
    yard(m, dice, [(-2.0, 1.1, 0.27), (2.0, -1.2, 0.3)], -0.45)
    home(m, 0, -0.15, 3.4, 2.6, 1.95, 1)
    hip(m, 0, -0.15, 3.4, 2.6, 2.13, 1.05, 'clay', 1.0, 0.24)
    stack(m, -0.95, -0.4, 2.5, 3.4)


def timbered_house(m, dice):
    """A front gable across the main roof."""
    yard(m, dice, [(-1.95, 1.15, 0.26)], -0.5)
    home(m, 0, -0.3, 3.8, 2.1, 1.85, 2)
    gable(m, 0, -0.3, 3.8, 2.1, 2.05, 1.0, 'slate', 2)
    if not m.far:
        a, b = side_of(0.95, 0.55, 1.5, 1.0, 's')
        upright(m, a, b, 0.2, 2.05, 's', [m.sheet.uv('homes', *p) for p in ((2 / 16, 0.374), (4 / 16, 0.374), (4 / 16, 0.251), (2 / 16, 0.251))], 0.84)
        for s in 'ew':
            sheet_of(m, 'gate', *side_of(0.95, 0.55, 1.5, 1.0, s), 0.2, 2.05, s)
        for s in (-1, 1):
            slope(m, [(0.95 + s * 0.9, 1.15, 1.9), (0.95 + s * 0.9, -0.3, 1.9), (0.95, -0.3, 2.85), (0.95, 1.15, 2.85)], 'slate')
        m.face([(0.2, 1.05, 2.05), (1.7, 1.05, 2.05), (0.95, 1.05, 2.82)], (0, 1, 0), [m.sheet.uv('homes', *p) for p in ((0.7, 0.3), (0.85, 0.3), (0.775, 0.252))])
    stack(m, -1.2, -0.5, 2.4, 3.45)


def cottage(m, dice):
    """One storey under a large roof with a dormer."""
    yard(m, dice, [(2.0, 1.05, 0.3)], -0.55)
    home(m, 0, -0.15, 3.9, 2.6, 1.08, 3, storeys=1)
    gable(m, 0, -0.15, 3.9, 2.6, 1.28, 1.55, 'clay', 3, out=0.2)
    if not m.far:
        home_v = (3 / 8 + 0.005, 3.5 / 8 - 0.005)
        a, b = side_of(0.1, 0.55, 1.5, 0.9, 's')
        upright(m, a, b, 1.5, 2.3, 's', [m.sheet.uv('homes', *p) for p in ((2 / 16, home_v[1]), (4 / 16, home_v[1]), (4 / 16, home_v[0]), (2 / 16, home_v[0]))])
        slope(m, [(-0.75, 1.12, 2.24), (0.95, 1.12, 2.24), (0.95, -0.1, 2.75), (-0.75, -0.1, 2.75)], 'clay')
        for s in 'ew':
            sheet_of(m, 'canopy', *side_of(0.1, 0.45, 1.5, 1.1, s), 1.6, 2.3, s)
    stack(m, -1.45, -0.45, 2.0, 3.15)


def pair_of_houses(m, dice):
    """Two homes under one roof."""
    yard(m, dice, [(-2.1, 1.1, 0.24)], -0.5)
    home(m, 0, -0.15, 4.0, 2.4, 1.95, 4)
    hip(m, 0, -0.15, 4.0, 2.4, 2.13, 1.0, 'slate', 2.2, 0.2)
    stack(m, 0, -0.3, 2.9, 3.6, 0.75, 0.4)
    small(m, 1.25, 1.18, 1.0, 0.3, 0.2, 1.3, 'gate', 'clay', sides='sew')


def tall_house(m, dice):
    """A narrow brick house with its gable to the street and a low wing."""
    yard(m, dice, [(1.95, 0.95, 0.3)], -1.1)
    home(m, -0.7, -0.15, 2.5, 2.7, 2.1, 5)
    gable(m, -0.7, -0.15, 2.5, 2.7, 2.3, 1.05, 'clay', 5, along='y')
    home(m, 1.2, -0.4, 1.4, 2.0, 1.08, 5, 's' if m.far else 'sen', 1)
    slope(m, [(2.05, 0.75, 1.2), (2.05, -1.55, 1.2), (0.55, -1.55, 1.95), (0.55, 0.75, 1.95)], 'clay')
    stack(m, -1.4, -0.7, 2.6, 3.6)


def barn_house(m, dice):
    """Grey plaster under a bent roof of brown tiles, its gable to the side."""
    yard(m, dice, [(2.0, 1.1, 0.28)], -0.5)
    home(m, 0, -0.15, 3.5, 2.6, 1.3, 6, storeys=1)
    if m.far:
        gable(m, 0, -0.15, 3.5, 2.6, 1.5, 1.7, 'brown tiles', 6)
        return
    for s in (-1, 1):
        eave, bend = [(q, -0.15 + s * 1.46, 1.4) for q in (-1.9, 1.9)], [(q, -0.15 + s * 0.92, 2.55) for q in (-1.9, 1.9)]
        slope(m, [*eave, *bend[::-1]], 'brown tiles')
        slope(m, [*bend, (1.9, -0.15, 3.15), (-1.9, -0.15, 3.15)], 'brown tiles')
        end = [(s * 1.75, -0.15 + q, h) for q, h in ((-1.3, 1.5), (1.3, 1.5), (0.88, 2.5), (0, 3.05), (-0.88, 2.5))]
        m.face(end, (s, 0, 0), [m.sheet.uv('homes', 0.82 + p[1] / 26, 6.4 / 8 - (p[2] - 1.5) / 40) for p in end])
    stack(m, 1.2, -0.3, 2.5, 3.6)


def square_house(m, dice):
    """A square house with shutters, a pointed slate roof and a porch."""
    yard(m, dice, [(-2.0, 0.9, 0.3), (1.9, -1.1, 0.26)], -0.45)
    home(m, 0, -0.2, 2.9, 2.6, 1.98, 7)
    hip(m, 0, -0.2, 2.9, 2.6, 2.16, 1.15, 'slate', 0.0, 0.22)
    small(m, 0.75, -0.5, 0.42, 0.42, 2.5, 3.5, 'chimney', 'iron', sides='sew')


# ---- Open ground. ----
def lawn_garden(m, dice):
    m.ground(QUARTER, 'pavement')
    top(m, 0, 0, 4.4, 3.1, 0.25, 'lawn')
    tree(m, dice, -1.25, -0.4, 0.78)
    if m.far:
        return
    bush(m, dice, 1.3, 0.75, 0.42)


def vegetable_garden(m, dice):
    """Beds and a shed."""
    m.ground(QUARTER, 'pavement')
    top(m, 0, 0, 4.4, 3.1, 0.25, 'earth')
    for k in range(4):
        small(m, -0.9 + k * 0.62, 0.35, 0.34, 2.0, 0.25, 0.42, 'hedge', 'hedge', sides='s')
    box(m, 1.55, -0.8, 1.1, 1.1, 0.2, 1.15, 'staves', None, sides='senw')
    hip(m, 1.55, -0.8, 1.1, 1.1, 1.15, 0.4, 'zinc', 0, 0.1)
    if not m.far:
        bush(m, dice, -1.85, -1.0, 0.36)


def court_garden(m, dice):
    """A paved court with a tree and low hedges."""
    m.ground(QUARTER, 'pavement')
    top(m, 0, 0, 4.4, 3.1, 0.24, 'paving')
    tree(m, dice, 0.3, -0.1, 0.8)
    for x in (-1.7, 1.75):
        small(m, x, 0, 0.45, 2.4, 0.24, 0.62, 'hedge', 'hedge', sides='sn' + ('e' if x < 0 else 'w'))


def square(m, dice, places, size):
    """Grass with crossing walks and trees."""
    paved(m, FULL)
    top(m, 0, 0, 9.4, 6.8, 0.23, 'paving')
    for x in (-1, 1):
        for y in (-1, 1):
            top(m, x * 2.45, y * 1.75, 4.1, 2.7, 0.3, 'lawn')
    for x, y in places:
        tree(m, dice, x, y, dice.uniform(*size))


def pond_square(m, dice):
    square(m, dice, [(-3.8, -2.5), (-2.0, -2.6), (3.7, -2.4), (1.9, -2.5), (-3.9, 2.2), (3.9, 2.3), (-3.9, -0.4), (3.9, 0.0)][:6 if m.far else 8], (0.62, 0.84))
    drum(m, 0, 0, [(0.2, 1.75), (0.5, 1.7)], 'sill', 12)
    drum(m, 0, 0, [(0.44, 1.5), (0.45, 0)], 'water', 12)
    if not m.far:
        drum(m, 0, 0, [(0.44, 0.35), (1.0, 0.2), (1.1, 0.55), (1.2, 0)], 'sill', 6)


def bandstand_square(m, dice):
    square(m, dice, [(3.8, -2.4), (2.0, -2.5), (-3.7, -2.4), (3.9, 2.3), (2.1, 2.4), (-3.8, 2.3), (-2.0, 2.4)][:6 if m.far else 7], (0.62, 0.86))
    drum(m, 0, 0, [(0.2, 1.35), (0.6, 1.35), (0.62, 0)], 'step', 8)
    drum(m, 0, 0, [(0.6, 1.0), (2.0, 1.0)], 'columns', 8, 1.0)
    drum(m, 0, 0, [(2.0, 1.4), (2.5, 0.5), (2.9, 0)], 'copper', 8)


def memorial_square(m, dice):
    """A stone needle between rows of trees."""
    square(m, dice, [(x, y) for x in (-3.7, -2.0, 2.0, 3.7) for y in (-2.5, 2.5)][:: 2 if m.far else 1], (0.62, 0.8))
    drum(m, 0, 0, [(0.2, 1.5), (0.45, 1.5), (0.46, 0)], 'step', 8)
    box(m, 0, 0, 1.0, 1.0, 0.45, 1.5, 'stone', 'sill')
    drum(m, 0, 0, [(1.5, 0.45), (4.6, 0.3), (5.1, 0)], 'stone', 4)


LOTS = [
    ('peak-0', 'peak', FULL, town_hall), ('peak-1', 'peak', FULL, exchange),
    ('peak-2', 'peak', FULL, bank_tower), ('peak-3', 'peak', FULL, great_tower),
    ('peak-0b', 'peak', FULL, station), ('peak-0c', 'peak', FULL, water_tower),
    ('peak-1b', 'peak', FULL, brick_town_hall), ('peak-1c', 'peak', FULL, domed_library),
    ('peak-2b', 'peak', FULL, stepped_offices), ('peak-2c', 'peak', FULL, round_tower),
    ('peak-3b', 'peak', FULL, broad_tower), ('peak-3c', 'peak', FULL, steep_tower),
    ('store', 'block', FULL, warehouse_store), ('hotel', 'block', FULL, hotel),
    ('twin-towers', 'block', FULL, twin_towers),
    ('slab-tower', 'block', FULL, slab_tower), ('insurance', 'block', FULL, insurance_tower),
    ('corner-shops', 'block', HALF, corner_shops), ('inn', 'block', HALF, inn),
    ('workshop', 'block', HALF, workshop),
    ('cinema', 'block', HALF, picture_house), ('flats', 'block', HALF, flats),
    ('mansard', 'block', HALF, mansard), ('print-house', 'block', HALF, printing_house),
    ('terrace-flats', 'block', HALF, terrace_flats), ('round-flats', 'block', HALF, rounded_flats),
    ('office', 'block', HALF, office), ('brick-tower', 'block', HALF, brick_tower),
    ('stone-tower', 'block', HALF, stone_tower),
    ('brick-house', 'block', QUARTER, brick_house), ('stucco-house', 'block', QUARTER, stucco_house),
    ('timber-house', 'block', QUARTER, timbered_house), ('cottage', 'block', QUARTER, cottage),
    ('pair-house', 'block', QUARTER, pair_of_houses), ('tall-house', 'block', QUARTER, tall_house),
    ('barn-house', 'block', QUARTER, barn_house), ('square-house', 'block', QUARTER, square_house),
    ('lawn', 'garden', QUARTER, lawn_garden), ('vegetables', 'garden', QUARTER, vegetable_garden),
    ('court', 'garden', QUARTER, court_garden), ('memorial', 'park', FULL, memorial_square),
    ('pond-square', 'park', FULL, pond_square), ('band-square', 'park', FULL, bandstand_square),
]
