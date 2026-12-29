"""The Future: a garden city. Slender glass and white towers whose shafts end one below the other in planted terraces, smooth
oval towers among them, and low white and pale-gold houses on lawns."""
import math

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

from kit import BAY, FLOOR, FULL, HALF, QUARTER, TILE, grain, turned

LOW = 106  # This age is bright down to its streets.
FINE = 2  # Tiles are painted this much larger, then shrunk.
CELL = TILE * FINE // 16
WHITE, GLASS, LEAF = (240, 240, 234), (116, 168, 180), (94, 120, 68)


# --- Paint ---

def canvas(colour):
    im = Image.new('RGB', (TILE * FINE, TILE * FINE), colour)
    return im, ImageDraw.Draw(im)


def shade(colour, f):
    return tuple(int(min(255, max(0, c * f))) for c in colour)


def finish(im, wear=2.5, seed=4):
    im = im.resize((TILE, TILE), Image.LANCZOS)
    return grain(grain(im, 2, 0, seed), wear, 14, seed + 1)


def leaves(d, dice, x0, y0, x1, y1, size, thick=1.0):
    """Clumps of planting over a stretch of a tile."""
    for _ in range(int(thick * (x1 - x0) * (y1 - y0) / size ** 2)):
        x, y, r = dice.uniform(x0, x1), dice.uniform(y0, y1), size * dice.uniform(0.5, 1.1)
        d.ellipse((x - r, y - r * 0.8, x + r, y + r * 0.8), fill=shade(LEAF, dice.uniform(0.62, 1.3)))


def sky(dice):
    """How bright each window's reflection is: soft clouds over a whole wall, and each pane a little its own way."""
    soft = Image.fromarray(dice.integers(0, 255, (5, 5)).astype('u1')).resize((16, 16), Image.BICUBIC)
    return 0.86 + np.array(soft, float) / 255 * 0.26 + dice.normal(0, 0.035, (16, 16))


def pane(d, x0, y0, x1, y1, bright, colour=GLASS):
    """A window: the shadow of the floor above it on top, and more sky lower down."""
    for k in range(4):
        a, b = y0 + (y1 - y0) * k / 4, y0 + (y1 - y0) * (k + 1) / 4
        d.rectangle((x0, a, x1, b), fill=shade(colour, bright * (0.8, 0.96, 1.04, 1.1)[k]))
    d.rectangle((x0, y0, x1, y0 + 4), fill=shade(colour, bright * 0.55))


def planted_loggia(d, dice, x, y, wide):
    """An open storey with plants in it."""
    d.rectangle((x, y + 8, x + wide, y + CELL - 8), fill=(74, 92, 84))
    leaves(d, dice, x + 5, y + 26, x + wide - 5, y + CELL - 12, 8, 1.6)


def ribbon():
    """White floors with long windows between them, and planters here and there."""
    dice = np.random.default_rng(1)
    im, d = canvas(WHITE)
    bright = sky(dice)
    for j in range(16):
        y = j * CELL
        for i in range(16):
            pane(d, i * CELL, y + 18, i * CELL + CELL - 1, y + 48, bright[j, i])
            d.line((i * CELL, y + 18, i * CELL, y + 48), fill=(222, 226, 222), width=4)
            d.line((i * CELL + 32, y + 20, i * CELL + 32, y + 48), fill=shade(GLASS, 0.8), width=2)
            if dice.random() < 0.13:
                leaves(d, dice, i * CELL + 4, y + 46, i * CELL + CELL * 1.5, y + 56, 6, 2)
        d.line((0, y + 50, TILE * FINE, y + 50), fill=(248, 248, 244), width=3)
        d.line((0, y + CELL - 1, TILE * FINE, y + CELL - 1), fill=(206, 206, 200), width=2)
    for i in range(0, 16, 4):
        planted_loggia(d, dice, i * CELL + 2, 0, CELL * 2)
    return finish(im)


def balcony():
    """Homes: deep balconies with glass rails, white floors and plants behind the rails."""
    dice = np.random.default_rng(2)
    im, d = canvas((176, 184, 180))
    bright = sky(dice)
    for j in range(16):
        y = j * CELL
        for i in range(16):
            x = i * CELL
            pane(d, x + 3, y + 10, x + CELL - 4, y + 54, bright[j, i] * 0.92, (128, 154, 158))
            if dice.random() < 0.18:
                d.rectangle((x + 8, y + 14, x + 26, y + 54), fill=(222, 212, 190))
            if dice.random() < 0.26:
                leaves(d, dice, x + 6, y + 26, x + CELL - 8, y + 44, 8, 1.5)
            d.rectangle((x, y + 34, x + CELL, y + 55), fill=shade((190, 214, 214), bright[j, i]))
            d.line((x, y + 33, x + CELL, y + 33), fill=(244, 244, 240), width=3)
        d.rectangle((0, y + 50, TILE * FINE, y + CELL), fill=WHITE)
        d.line((0, y + CELL, TILE * FINE, y + CELL), fill=(196, 198, 194), width=3)
    for i in range(0, 17, 2):
        d.rectangle((i * CELL - 4, 0, i * CELL + 4, TILE * FINE), fill=(232, 232, 226))
    return finish(im)


def glass():
    """A smooth glass wall between slim white fins."""
    dice = np.random.default_rng(3)
    im, d = canvas((176, 206, 210))
    bright = sky(dice)
    for j in range(16):
        y = j * CELL
        for i in range(16):
            x = i * CELL
            f = bright[j, i] * (1.14 - 0.012 * j)
            d.rectangle((x + 2, y + 2, x + CELL - 2, y + 47), fill=shade(GLASS, f))
            d.rectangle((x + 2, y + 2, x + CELL - 2, y + 8), fill=shade(GLASS, f * 0.74))
            d.rectangle((x + 2, y + 50, x + CELL - 2, y + CELL - 2), fill=shade((146, 186, 194), f))
    for i in range(0, 17, 2):
        d.rectangle((i * CELL - 5, 0, i * CELL + 4, TILE * FINE), fill=(236, 238, 234))
        d.line((i * CELL + 6, 0, i * CELL + 6, TILE * FINE), fill=shade(GLASS, 0.62), width=3)
    for i in range(2, 16, 6):
        planted_loggia(d, dice, i * CELL + 5, 0, CELL * 2 - 10)
    return finish(im, 2)


def gold():
    """Pale-gold stone with tall windows two storeys to a bay."""
    dice = np.random.default_rng(5)
    stone = (228, 212, 176)
    im, d = canvas(stone)
    bright = sky(dice)
    for j in range(16):
        y = j * CELL
        for i in range(16):
            x = i * CELL
            d.rectangle((x, y, x + CELL, y + CELL), fill=shade(stone, dice.uniform(0.96, 1.04)))
            top = 14 if j % 2 == 0 else 0
            d.rectangle((x + 10, y + top - 3, x + 53, y + (CELL if j % 2 == 0 else 50)), fill=(238, 232, 214))
            pane(d, x + 14, y + max(top, 6), x + 49, y + (56 if j % 2 == 0 else 46), bright[j, i] * 0.9)
            d.line((x + 32, y + top, x + 32, y + 48), fill=(232, 228, 214), width=3)
            if j % 2 == 1 and dice.random() < 0.2:
                leaves(d, dice, x + 12, y + 44, x + 52, y + 52, 6, 2)
        if j % 2 == 1:
            d.rectangle((0, y + 55, TILE * FINE, y + CELL), fill=(238, 234, 220))
            d.line((0, y + CELL, TILE * FINE, y + CELL), fill=(176, 160, 126), width=3)
    return finish(im, 4)


def fins():
    """Close white upright ribs with pale glass between them: lifts, stairs and smooth towers."""
    dice = np.random.default_rng(6)
    im, d = canvas(WHITE)
    bright = sky(dice)
    for j in range(16):
        y = j * CELL
        for i in range(32):
            x = i * CELL // 2
            d.rectangle((x + 9, y, x + 25, y + CELL), fill=shade((138, 180, 190), bright[j, i // 2]))
            d.line((x + 10, y, x + 10, y + CELL), fill=shade(GLASS, 0.74), width=3)
        d.rectangle((0, y + 58, TILE * FINE, y + CELL), fill=(214, 220, 216))
    return finish(im, 2)


# The parts of the two tiles that are not one wall: (tile, left, top, right, bottom) in pixels.
PARTS = {
    'front-white': ('homes', 0, 0, 256, 140), 'front-gold': ('homes', 256, 0, 512, 140),
    'side-white': ('homes', 0, 144, 192, 284), 'side-gold': ('homes', 192, 144, 384, 284), 'plain': ('homes', 390, 144, 512, 284),
    'lobby': ('homes', 0, 288, 512, 352), 'rail': ('homes', 0, 356, 512, 388),
    'shingle': ('homes', 0, 392, 124, 512), 'pale': ('homes', 128, 392, 252, 512),
    'zinc': ('homes', 256, 392, 380, 512), 'sand-tile': ('homes', 384, 392, 512, 512),
    'beds': ('tops', 0, 0, 256, 256), 'lawn': ('tops', 256, 0, 512, 256),
    'solar': ('tops', 0, 256, 256, 512), 'roof': ('tops', 256, 256, 512, 512),
}


def homes():
    """The faces of the houses at twice the usual size, the entrance floor of the towers, planted rails, and house roofs."""
    dice = np.random.default_rng(7)
    im, d = canvas(WHITE)
    s = 64 * FINE

    def window(x, y, w, h):
        d.rectangle((x - 5, y - 5, x + w + 5, y + h + 5), fill=(248, 247, 242))
        pane(d, x, y, x + w, y + h, dice.uniform(0.66, 0.86))
        d.line((x + w / 2, y, x + w / 2, y + h), fill=(238, 238, 232), width=4)
        d.line((x - 7, y + h + 8, x + w + 7, y + h + 8), fill=(170, 164, 150), width=4)

    for x0, colour, wide in ((0, WHITE, 512), (512, (232, 216, 180), 512)):
        d.rectangle((x0, 0, x0 + wide, 281), fill=colour)
        for y in range(0, 281, 14):
            d.line((x0, y, x0 + wide, y), fill=shade(colour, 0.955), width=2)
        d.rectangle((x0, 0, x0 + wide, 12), fill=shade(colour, 0.72))
        d.rectangle((x0, 136, x0 + wide, 146), fill=shade(colour, 0.86))
        d.rectangle((x0, 262, x0 + wide, 281), fill=(176, 168, 152))
        for x, w in ((38, 74), (168, 74), (298, 74), (424, 56)):
            window(x0 + x, 36, w, 74)
        window(x0 + 34, 168, 150, 78)
        window(x0 + 392, 168, 88, 70)
        d.rectangle((x0 + 240, 152, x0 + 318, 270), fill=(244, 243, 236))
        d.rectangle((x0 + 250, 162, x0 + 308, 270), fill=(136, 98, 62))
        d.rectangle((x0 + 288, 168, x0 + 300, 262), fill=(120, 150, 154))
        leaves(d, dice, x0 + 30, 254, x0 + 190, 272, 9, 1.6)
        leaves(d, dice, x0 + 386, 252, x0 + 490, 272, 9, 1.6)
    for x0, colour in ((0, WHITE), (384, (232, 216, 180))):
        d.rectangle((x0, 284, x0 + 383, 570), fill=colour)
        for y in range(288, 570, 14):
            d.line((x0, y, x0 + 383, y), fill=shade(colour, 0.955), width=2)
        d.rectangle((x0, 288, x0 + 383, 300), fill=shade(colour, 0.72))
        d.rectangle((x0, 424, x0 + 383, 434), fill=shade(colour, 0.86))
        d.rectangle((x0, 550, x0 + 383, 570), fill=(176, 168, 152))
        window(x0 + 60, 324, 70, 74)
        window(x0 + 240, 324, 70, 74)
        window(x0 + 52, 456, 120, 74)
        window(x0 + 262, 456, 60, 74)
        leaves(d, dice, x0 + 180, 520, x0 + 250, 562, 10, 1.4)
    d.rectangle((774, 284, 1024, 572), fill=(230, 226, 214))
    # Entrances: tall clear glass between slender timber posts, under a white floor.
    d.rectangle((0, 574, 1024, 706), fill=(140, 164, 166))
    for x in range(0, 1024, 32):
        pane(d, x + 2, 590, x + 30, 704, dice.uniform(0.72, 0.98), (150, 186, 190))
    for x in range(0, 1024, 64):
        d.rectangle((x - 4, 580, x + 4, 706), fill=(196, 168, 122))
    d.rectangle((0, 574, 1024, 588), fill=WHITE)
    # A terrace's edge: a white kerb, a rail, and plants that hang over it.
    d.rectangle((0, 708, 1024, 778), fill=(234, 235, 230))
    d.rectangle((0, 708, 1024, 730), fill=(150, 176, 170))
    leaves(d, dice, 0, 716, 1024, 730, 7, 0.7)
    for x in range(0, 1024, 32):
        d.line((x, 712, x, 734), fill=(236, 238, 234), width=3)
    d.line((0, 712, 1024, 712), fill=(246, 246, 242), width=4)
    x = 0
    while x < 1024:
        w = dice.integers(30, 90)
        leaves(d, dice, x, 730, min(1024, x + w), dice.uniform(738, 758), 7, 1.2)
        x += w + dice.integers(60, 190)
    # Roofs of houses, seen from above, their eaves at the bottom.
    for k, colour in enumerate(((208, 180, 128), (234, 231, 221), (188, 198, 200), (216, 198, 168))):
        x0 = k * 256
        d.rectangle((x0, 780, x0 + 256, 1024), fill=colour)
        for j, y in enumerate(range(784, 1024, 20)):
            for x in range(-(j % 2) * 16, 256, 32):
                left, right = max(x0, x0 + x), min(x0 + 255, x0 + x + 30)
                if left < right:
                    d.rectangle((left, y, right, y + 18), fill=shade(colour, dice.uniform(0.95, 1.04)))
            d.line((x0, y + 19, x0 + 255, y + 19), fill=shade(colour, 0.76), width=3)
        d.rectangle((x0, 784, x0 + 255, 792), fill=shade(colour, 1.12))
    return finish(im, 2.5)


def tops():
    """What is seen from above: planted beds, a lawn, solar panels and a plain pale roof."""
    dice = np.random.default_rng(8)
    im, d = canvas((128, 146, 88))
    leaves(d, dice, 0, 0, 512, 512, 13, 0.55)
    for x in (70, 230, 390):
        d.line([(x + 34 * math.sin(y / 60 + x), y) for y in range(0, 513, 16)], fill=(222, 214, 194), width=26, joint='curve')
    for _ in range(60):
        x, y, r = dice.uniform(0, 512), dice.uniform(0, 512), dice.uniform(4, 8)
        d.ellipse((x - r, y - r, x + r, y + r), fill=[(214, 196, 132), (206, 178, 170), (226, 224, 208)][dice.integers(3)])
    turf = Image.new('RGB', (512, 512), (122, 146, 84))
    t = ImageDraw.Draw(turf)
    for k in range(0, 512, 64):
        t.rectangle((k, 0, k + 31, 512), fill=(128, 152, 88))
    im.paste(grain(turf, 6, 5), (512, 0))
    d.rectangle((0, 512, 1024, 1024), fill=(214, 212, 202))
    for y in range(522, 1010, 70):
        for x in range(10, 500, 62):
            d.rectangle((x, y, x + 57, y + 52), fill=shade((92, 114, 132), dice.uniform(0.9, 1.15)))
            d.line((x + 28, y, x + 28, y + 52), fill=(116, 134, 148), width=2)
            d.line((x, y + 26, x + 57, y + 26), fill=(116, 134, 148), width=2)
    for k in range(0, 512, 64):
        d.line((512 + k, 512, 512 + k, 1024), fill=(196, 194, 184), width=3)
        d.line((512, 512 + k, 1024, 512 + k), fill=(196, 194, 184), width=3)
    for x, y, w, h in ((560, 560, 90, 60), (800, 610, 130, 80), (600, 820, 70, 120), (850, 880, 80, 60)):
        d.rectangle((x + 8, y + 8, x + w + 10, y + h + 10), fill=(168, 168, 162))
        d.rectangle((x, y, x + w, y + h), fill=(232, 232, 226))
        for k in range(x + 8, x + w, 12):
            d.line((k, y + 6, k, y + h - 6), fill=(158, 166, 166), width=4)
    return finish(im, 3)


WALLS = dict(ribbon=ribbon(), balcony=balcony(), glass=glass(), gold=gold(), fins=fins(), homes=homes(), tops=tops())
COLOURS = dict(leaves=(92, 118, 66), pave=(216, 211, 198), white=(238, 238, 232), water=(92, 142, 152), sand=(214, 200, 166),
               steel=(196, 202, 202), light_leaves=(112, 134, 74), olive=(120, 128, 82), grass=(124, 148, 86))


# --- Shapes ---

SIDES = {'n': (0, -1), 'e': (1, 0), 's': (0, 1), 'w': (-1, 0)}


def spot(m, part, u, v):
    """A place on one of `PARTS`, 0 to 1 each way."""
    tile, x0, y0, x1, y1 = PARTS[part]
    return m.sheet.uv(tile, (x0 + 3 + min(1, max(0, u)) * (x1 - x0 - 6)) / TILE, (y0 + 3 + min(1, max(0, v)) * (y1 - y0 - 6)) / TILE)


def panel(m, a, b, z0, z1, part, out, wide=1.0, gloss=0):
    """An upright face from place to place, painted with the first `wide` of a part."""
    m.face([(*a, z0), (*b, z0), (*b, z1), (*a, z1)], (*out, 0), [spot(m, part, u, v) for u, v in ((0, 1), (wide, 1), (wide, 0), (0, 0))], gloss)


def edge(box, side):
    """The two ends of one side of a box, from left to right as seen from outside."""
    x0, y0, x1, y1 = box
    return {'n': ((x1, y0), (x0, y0)), 'e': ((x1, y1), (x1, y0)), 's': ((x0, y1), (x1, y1)), 'w': ((x0, y0), (x0, y1))}[side]


def deck(m, box, z, part, gloss=0, unit=7.0):
    """A level floor or roof. `unit` is how much of the map one part covers."""
    x0, y0, x1, y1 = box
    u, v = min(1, (x1 - x0) / unit), min(1, (y1 - y0) / unit)
    m.face([(x0, y0, z), (x1, y0, z), (x1, y1, z), (x0, y1, z)], (0, 0, 1), [spot(m, part, *p) for p in ((0, 0), (u, 0), (u, v), (0, v))], gloss)


def bush(m, x, y, z, r, high, a=0.0, paint='leaves', sides=5):
    """A small round tree or a shrub."""
    rings = [(z, r * 0.62), (z + high * 0.45, r)]
    ring = lambda k, z_, r_: (x + r_ * math.cos(a + k / sides * math.tau), y + r_ * math.sin(a + k / sides * math.tau), z_)
    middle = np.array((x, y, z + high * 0.35))
    for k in range(sides):
        low = [ring(k, *rings[0]), ring(k + 1, *rings[0]), ring(k + 1, *rings[1]), ring(k, *rings[1])]
        m.face(low, [np.array(p) - middle for p in low], [m.sheet.uv(paint, u, v) for u, v in ((0, 1), (1, 1), (1, 0.4), (0, 0.4))], 0, [84, 84, 112, 112])
        cap = [ring(k, *rings[1]), ring(k + 1, *rings[1]), (x, y, z + high)]
        m.face(cap, [np.array(p) - middle for p in cap], [m.sheet.uv(paint, u, v) for u, v in ((0, 0.4), (1, 0.4), (0.5, 0))], 0, [112, 112, 127])


GREENS = ('leaves', 'light_leaves', 'olive')


def plant(m, dice, box, z, count, r=0.45):
    """Shrubs and small trees about a terrace, clear of its edge."""
    x0, y0, x1, y1 = box
    along = x1 - x0 > y1 - y0
    for k in range(count):
        f, g, size, a, c = (k + dice.uniform(0.25, 0.75)) / count, dice.uniform(0.2, 0.8), r * dice.uniform(0.75, 1.15), dice.uniform(0, 6), dice.integers(3)
        u, v = (f, g) if along else (g, f)
        size = min(size, (x1 - x0) / 2, (y1 - y0) / 2)
        place = lambda lo, hi, t: lo + size + max(0, hi - lo - 2 * size) * t
        if not m.far:
            bush(m, place(x0, x1, u), place(y0, y1, v), z, size, size * 2.1, a, GREENS[c], 4)


def upright(m, a, b, z0, z1, paint, out, gloss=0, most=9):
    """A wall. The far copy stretches its paint a little, to do with fewer pieces, `most` of them."""
    if not m.far:
        return m.wall(a, b, z0, z1, paint, (*out, 0), gloss)
    pieces = min(most, max(1, round((z1 - z0) / 22)))
    u = min(1, max(1, round(math.dist(a, b) / BAY)) / 16)
    for k in range(pieces):
        low, high = (z0 + (z1 - z0) * (k + q) / pieces for q in (0, 1))
        v = min(1, (high - low) / FLOOR / 16)
        m.face([(*a, low), (*b, low), (*b, high), (*a, high)], (*out, 0), [m.sheet.uv(paint, *q) for q in ((0, v), (u, v), (u, 0), (0, 0))], gloss)


def planted_ring(m, x, y, z, rx, ry, count, r=0.36):
    """Small trees round a tower where it steps in."""
    if not m.far:
        for k in range(count):
            t = k / count * math.tau
            bush(m, x + rx * math.cos(t), y + ry * math.sin(t), z, r, r * 2.5, t, GREENS[k % 3], 4)


def shaft(m, dice, box, top, paint, z=0.2, sides='nesw', roof='beds', shrubs=2, gloss=80, rim='nesw'):
    """A length of building from `z` up to its own roof terrace. `sides` are the walls that can be seen."""
    x0, y0, x1, y1 = box
    for s in sides:
        a, b = edge(box, s)
        upright(m, a, b, z, top, paint, SIDES[s], gloss)
    if not roof:
        return
    lip = 0.0 if m.far else 0.1
    wide = (x0 - lip * ('w' in rim), y0 - lip * ('n' in rim), x1 + lip * ('e' in rim), y1 + lip * ('s' in rim))
    if not m.far:
        for s in rim:
            a, b = edge(wide, s)
            panel(m, a, b, top - 0.3, top + 0.32, 'rail', SIDES[s], min(1, math.dist(a, b) / 9))
    deck(m, wide, top + (0 if m.far else 0.24), roof, 60 if roof == 'solar' else 0)
    plant(m, dice, box, top + 0.2, shrubs)


def base(m, box, top, roof='beds'):
    """The glass entrance floors under a tower."""
    for s in SIDES:
        a, b = edge(box, s)
        panel(m, a, b, 0.2, top, 'lobby', SIDES[s], min(1, math.dist(a, b) / 15), 90)
    deck(m, box, top, roof)


def core(m, box, top):
    """Lifts and stairs: one unbroken upright from the street to above the roofs."""
    for s in SIDES:
        a, b = edge(box, s)
        upright(m, a, b, 0.2, top, 'fins', SIDES[s], 70, most=1)
    deck(m, box, top, 'roof')


def mast(m, x, y, z, top, r=0.16):
    m.lathe(x, y, [(z, r), (top, 0.03)], 'steel', 100, 8 if m.far else 5)


def oval(m, x, y, r, top, paint, squash=0.72, shape=((0, 1.0), (0.5, 0.98), (0.85, 0.82), (1, 0.66)), sides=12, twist=0.0, a=0.0, z=0.2, gloss=110):
    """A smooth tower on an oval plan. `shape` is (part of its height, part of its width)."""
    profile = [(z + (top - z) * f, r * w) for f, w in shape]
    m.lathe(x, y, profile, paint, gloss, sides, squash, a, twist, 'grass' if m.far else 'white')
    if not m.far:
        r = profile[-1][1] * 0.82
        ring = [turned(r * math.cos(t), r * math.sin(t) * squash, a + twist) for t in (k / 10 * math.tau for k in range(10))]
        m.face([(x + p, y + q, top + 0.08) for p, q in ring], (0, 0, 1), [spot(m, 'beds', 0.45 + p / 9, 0.5 + q / 9) for p, q in ring])


def green(m, half):
    """A plot of grass inside a paved edge."""
    if m.far:
        return m.ground(half, 'grass')
    m.ground(half, 'pave')
    deck(m, (0.18 - half[0], 0.18 - half[1], half[0] - 0.18, half[1] - 0.18), 0.23, 'lawn', unit=9)


def green_quarter(m):
    """The same for a quarter plot. Its back always meets the next plot, so that side is left out. From afar only the front of
    its ground, by the street, is worth drawing."""
    for s in 's' if m.far else 'esw':
        a, b = edge((-2.4, -1.75, 2.4, 1.75), s)
        m.face([(*a, -0.9), (*b, -0.9), (*b, 0.2), (*a, 0.2)], (*SIDES[s], 0), [m.sheet.uv('pave', 0.5, 0.5)] * 4)
    if m.far:
        return deck(m, (-2.4, -1.75, 2.4, 1.75), 0.2, 'lawn', unit=9)
    m.flat(m.corners(0, 0, 4.8, 3.5), 0.2, 'pave')
    deck(m, (-2.22, -1.57, 2.22, 1.57), 0.23, 'lawn', unit=9)


def pool(m, x, y, rx, ry, z=0.24, sides=11):
    """Water with a soft uneven shore and a pale rim."""
    for grow, paint, up, gloss in ((1.0, 'sand', 0, 0), (0.88, 'water', 0.02, 125))[m.far:]:
        n = 7 if m.far else sides
        ring = [(x + math.cos(t) * rx * grow * (1 + 0.09 * math.sin(3 * t + 1)), y + math.sin(t) * ry * grow * (1 + 0.09 * math.sin(2 * t)), z + up)
                for t in (k / n * math.tau for k in range(n))]
        m.face(ring, (0, 0, 1), [m.sheet.uv(paint, 0.5 + 0.45 * (p[0] - x) / rx / 1.1, 0.5 + 0.45 * (p[1] - y) / ry / 1.1) for p in ring], gloss)


# --- Houses ---

def walls_of(m, box, z, top, tone, sides='nesw', front='s'):
    """A house's walls. The door is on its `front`."""
    for s in sides:
        a, b = edge(box, s)
        wide = math.dist(a, b)
        face, own = (f'front-{tone}', 4.0) if s == front else (f'side-{tone}', 3.0)
        # A low wall shows the ground floor only.
        v0 = max(0, 1 - (top - z) / 2.16)
        u1 = min(1, wide / own)
        m.face([(*a, z), (*b, z), (*b, top), (*a, top)], (*SIDES[s], 0), [spot(m, face, u, v) for u, v in ((0, 1), (u1, 1), (u1, v0), (0, v0))], 20)


def pitched(m, box, eaves, rise, tile, over=0.2, along=True):
    """A pitched roof with its two gable ends. Its ridge runs east and west, or north and south."""
    x0, y0, x1, y1 = box
    if along:
        put = lambda u, v, z: (u, v, z)
        a0, a1, b0, b1 = x0, x1, y0, y1
    else:
        put = lambda u, v, z: (v, u, z)
        a0, a1, b0, b1 = y0, y1, x0, x1
    mid, ridge = (b0 + b1) / 2, eaves + rise
    drop = over * rise / ((b1 - b0) / 2)
    for b, s in ((b0, -1), (b1, 1)):
        low = b + s * over
        m.face([put(a0 - over, low, eaves - drop), put(a1 + over, low, eaves - drop), put(a1 + over, mid, ridge), put(a0 - over, mid, ridge)],
               put(0, s * rise, (b1 - b0) / 2), [spot(m, tile, u, v) for u, v in ((0, 1), (1, 1), (1, 0), (0, 0))], 20)
    for a, s in ((a0, -1), (a1, 1)):
        m.face([put(a, b0, eaves), put(a, b1, eaves), put(a, mid, ridge - 0.04)], put(s, 0, 0), [spot(m, 'plain', u, v) for u, v in ((0, 1), (1, 1), (0.5, 0.5))])


def hipped(m, box, eaves, rise, tile, over=0.25):
    """A roof that slopes to all four sides."""
    x0, y0, x1, y1 = box[0] - over, box[1] - over, box[2] + over, box[3] + over
    mid, run, z, ridge = (y0 + y1) / 2, (y1 - y0) / 2, eaves - 0.08, eaves + rise
    a, b = (x0 + run, mid, ridge), (x1 - run, mid, ridge)
    slopes = (((x0, y0, z), (x1, y0, z), b, a), (0, -rise, run)), (((x0, y1, z), (x1, y1, z), b, a), (0, rise, run))
    for points, n in slopes:
        cut = run / (x1 - x0)
        m.face(points, n, [spot(m, tile, u, v) for u, v in ((0, 1), (1, 1), (1 - cut, 0), (cut, 0))], 20)
    for points, n in ((((x0, y0, z), (x0, y1, z), a), (-rise, 0, run)), (((x1, y0, z), (x1, y1, z), b), (rise, 0, run))):
        m.face(points, n, [spot(m, tile, u, v) for u, v in ((0, 1), (0.8, 1), (0.4, 0))], 20)


def leaning(m, box, low, high, tile, tone, sides='nesw', over=0.18):
    """A part of a house, its walls included, whose roof slopes one way, down to the south."""
    x0, y0, x1, y1 = box
    m.face([(x0 - over, y1 + over, low), (x1 + over, y1 + over, low), (x1 + over, y0 - over, high), (x0 - over, y0 - over, high)],
           (0, high - low, y1 - y0), [spot(m, tile, u, v) for u, v in ((0, 1), (0.8, 1), (0.8, 0), (0, 0))], 50 if tile == 'solar' else 20)
    top = {y0: high - 0.05, y1: low - 0.05}
    for s in sides:
        a, b = edge(box, s)
        face, own = (f'front-{tone}', 4.0) if s == 's' else (f'side-{tone}', 3.0)
        u1, v0 = min(1, math.dist(a, b) / own), max(0, 1 - (low - 0.2) / 2.16)
        m.face([(*a, 0.2), (*b, 0.2), (*b, top[b[1]]), (*a, top[a[1]])], (*SIDES[s], 0), [spot(m, face, u, v) for u, v in ((0, 1), (u1, 1), (u1, v0), (0, v0))], 20)


def arched(m, box, eaves, rise, tile, over=0.15, steps=3, end='plain'):
    """A curved roof. Its ridge runs east and west."""
    x0, y0, x1, y1 = box[0] - over, box[1] - over, box[2] + over, box[3] + over
    n = (steps + 1) // 2 if m.far else steps
    at = [(y0 + (y1 - y0) * (1 - math.cos(k / n * math.pi)) / 2, eaves - 0.06 + rise * math.sin(k / n * math.pi)) for k in range(n + 1)]
    lean = [(0, -math.cos(k / n * math.pi), 0.35 + math.sin(k / n * math.pi)) for k in range(n + 1)]
    for k in range(n):
        (ya, za), (yb, zb) = at[k], at[k + 1]
        m.face([(x0, ya, za), (x1, ya, za), (x1, yb, zb), (x0, yb, zb)], [lean[k], lean[k], lean[k + 1], lean[k + 1]],
               [spot(m, tile, u, v) for u, v in ((0, k / n), (1, k / n), (1, (k + 1) / n), (0, (k + 1) / n))], 60)
    for x, s in ((x0 + over, -1), (x1 - over, 1)):
        ends = [(x, y, z - 0.03) for y, z in at]
        m.face(ends, (s, 0, 0), [spot(m, end, k / n * (0.35 if end == 'lobby' else 1), 1 - 0.8 * math.sin(k / n * math.pi)) for k in range(n + 1)])


def house(make):
    """A house on its lawn. `make` may give a place and a size for a tree."""
    def whole(m, dice):
        green_quarter(m)
        tree = make(m)
        if tree and not m.far:
            x, y, r = tree
            bush(m, x, y, 0.2, r, r * 2.4, dice.uniform(0, 6), GREENS[dice.integers(3)], 4)
    return whole


def gabled_home(m):
    main, wing = (-2.0, -1.35, 0.9, 1.05), (0.9, -1.1, 2.15, 0.85)
    walls_of(m, main, 0.2, 2.3, 'white')
    pitched(m, main, 2.3, 0.95, 'shingle')
    leaning(m, wing, 1.3, 1.75, 'solar', 'gold', 'nes', 0.1)
    return 1.6, 1.25, 0.38


def crossed_home(m):
    main, wing = (-2.05, -1.3, 2.05, 0.75), (-1.95, 0.75, -0.3, 1.45)
    walls_of(m, main, 0.2, 2.2, 'gold')
    pitched(m, main, 2.2, 0.85, 'sand-tile')
    walls_of(m, wing, 0.2, 2.0, 'white', 'esw')
    deck(m, (-2.05, 0.7, -0.2, 1.55), 2.02, 'roof')
    return 1.45, 1.2, 0.42


def arched_home(m):
    main, wing = (-1.1, -1.3, 2.1, 1.1), (-2.1, -1.1, -1.1, 0.8)
    walls_of(m, main, 0.2, 2.25, 'white')
    arched(m, main, 2.25, 0.62, 'zinc')
    walls_of(m, wing, 0.2, 1.4, 'gold', 'nsw')
    deck(m, (-2.2, -1.2, -1.1, 0.9), 1.42, 'roof')


def hipped_home(m):
    main = (-1.9, -1.25, 1.75, 1.15)
    walls_of(m, main, 0.2, 2.2, 'white')
    hipped(m, main, 2.2, 0.9, 'sand-tile')
    return 2.05, 1.35, 0.3


def solar_home(m):
    left, right = (-2.05, -1.3, 0.2, 1.1), (0.2, -1.3, 2.05, 0.7)
    leaning(m, left, 2.3, 3.0, 'solar', 'gold')
    leaning(m, right, 1.75, 2.35, 'pale', 'white', 'nes', 0.12)


def tall_home(m):
    main = (-1.45, -1.35, 1.35, 1.15)
    walls_of(m, main, 0.2, 2.35, 'gold')
    pitched(m, main, 2.35, 0.85, 'pale', 0.18, along=False)
    return 1.95, 0.9, 0.42


def corner_home(m):
    main, wing = (-2.05, -1.35, 0.4, 1.0), (0.4, -1.35, 2.0, 0.3)
    walls_of(m, main, 0.2, 2.25, 'gold')
    pitched(m, main, 2.25, 0.9, 'pale', along=False)
    leaning(m, wing, 1.45, 2.0, 'shingle', 'white', 'nes')
    return 1.4, 1.15, 0.42


def court_home(m):
    left, right = (-2.05, -1.3, -0.2, 1.2), (-0.2, -1.3, 2.05, 0.5)
    walls_of(m, left, 0.2, 2.3, 'white')
    arched(m, left, 2.3, 0.5, 'sand-tile')
    walls_of(m, right, 0.2, 1.5, 'white', 'nes')
    deck(m, (-0.05, -1.4, 2.15, 0.6), 1.52, 'solar', 50)


# --- Blocks and towers, by height ---

def terrace_row(m, dice):
    """Five storeys of homes that step down to the street."""
    green(m, HALF)
    shaft(m, dice, (-2.0, -3.0, 2.0, -0.6), 5.0, 'balcony', roof='roof', shrubs=0)
    shaft(m, dice, (-2.0, -0.6, 2.0, 1.1), 3.7, 'balcony', sides='esw', shrubs=0, rim='esw')
    shaft(m, dice, (-2.0, 1.1, 2.0, 2.5), 2.3, 'balcony', sides='esw', shrubs=1, rim='esw')


def vaulted_school(m, dice):
    """Two halls under curved roofs beside a yard."""
    green(m, HALF)
    for y0, y1, top, rise in ((-3.0, -0.5, 3.9, 1.3), (-0.4, 1.6, 2.7, 1.0)):
        shaft(m, dice, (-2.0, y0, 2.0, y1), top, 'gold', roof=None, gloss=30)
        arched(m, (-2.0, y0, 2.0, y1), top, rise, 'zinc', steps=5, end='lobby')
    plant(m, dice, (-2.0, 1.9, 2.0, 3.2), 0.2, 2, 0.55)


def corner_block(m, dice):
    """Pale-gold flats about a corner garden."""
    green(m, HALF)
    shaft(m, dice, (-2.05, -3.05, 0.2, 2.9), 7.1, 'gold', shrubs=1, gloss=30)
    shaft(m, dice, (0.2, -3.05, 2.05, 0.2), 5.0, 'gold', sides='nes', rim='nes', shrubs=1, gloss=30)


def drum_pair(m, dice):
    """Two round blocks, one of glass and one white, with a small tree between them."""
    green(m, HALF)
    oval(m, -0.3, -1.4, 1.95, 7.9, 'glass', 1.0, ((0, 1), (1, 1)), 12)
    oval(m, 0.5, 1.75, 1.6, 5.4, 'balcony', 1.0, ((0, 1), (1, 1)), 10)


def drum(m, dice):
    """A round block with a garden on its roof."""
    m.ground(HALF, 'pave')
    oval(m, 0, -0.4, 2.15, 9.0, 'ribbon', 1.0, ((0, 1), (1, 1)), 14)
    plant(m, dice, (-1.4, 0.2, 1.4, 1.2), 9.0, 1, 0.5)
    plant(m, dice, (-2.1, 1.9, 2.1, 3.2), 0.2, 1, 0.6)


def garden_steps(m, dice):
    """A block cut back floor by floor on its sunny side."""
    m.ground(HALF, 'pave')
    shaft(m, dice, (-2.05, -3.0, 2.05, -1.0), 11.6, 'ribbon', roof='solar', shrubs=0)
    for y0, y1, top, shrubs in ((-1.0, 0.3, 9.4, 0), (0.3, 1.6, 7.2, 1), (1.6, 2.9, 5.0, 0)):
        shaft(m, dice, (-2.05, y0, 2.05, y1), top, 'ribbon', sides='esw', rim='esw', shrubs=shrubs)


def white_slab(m, dice):
    """A white slab with a set-back top floor and a low glass wing."""
    m.ground(HALF, 'pave')
    shaft(m, dice, (-1.95, -3.0, 0.3, 2.8), 9.0, 'balcony', shrubs=0)
    shaft(m, dice, (-1.4, -2.0, -0.2, 1.8), 10.4, 'glass', 9.0, roof='solar', shrubs=0, rim='')
    shaft(m, dice, (0.3, -2.4, 2.0, 2.2), 4.2, 'glass', sides='nes', rim='nes', shrubs=2)


def twin_slabs(m, dice):
    """Two thin slabs side by side, one of gold stone, one of glass."""
    m.ground(HALF, 'pave')
    shaft(m, dice, (-2.05, -2.9, -0.1, 2.3), 14.2, 'gold', shrubs=1, gloss=30)
    shaft(m, dice, (0.1, -2.3, 2.05, 2.9), 11.8, 'glass', shrubs=1, gloss=110)
    if not m.far:
        core(m, (-0.35, -0.7, 0.35, 0.7), 15.3)


def small_oval(m, dice):
    """A slim white oval beside a low garden hall."""
    m.ground(HALF, 'pave')
    oval(m, 0, -0.75, 2.2, 17.5, 'balcony', 1.15, ((0, 1), (0.8, 1), (1, 0.86)), 12)
    base(m, (-1.9, 1.7, 1.9, 3.0), 1.7)
    plant(m, dice, (-1.9, 1.7, 1.9, 3.0), 1.7, 1, 0.5)


def corner_steps(m, dice):
    """Three shafts about a core, each lower than the last."""
    m.ground(HALF, 'pave')
    core(m, (-0.5, -3.05, 0.8, -0.4), 22.0)
    shaft(m, dice, (-1.95, -2.85, 0.2, 0.5), 20.6, 'ribbon', shrubs=1)
    shaft(m, dice, (0.2, -2.5, 1.95, 0.5), 16.4, 'glass', sides='nes', rim='nes', shrubs=1, gloss=110)
    shaft(m, dice, (-1.95, 0.5, 0.2, 2.6), 11.5, 'ribbon', sides='esw', rim='esw', shrubs=1)


def gold_steps(m, dice):
    """A pale-gold tower that narrows twice, with a garden round each step."""
    m.ground(HALF, 'pave')
    shaft(m, dice, (-2.05, -2.8, 2.05, 2.8), 11.4, 'gold', shrubs=2, gloss=30)
    shaft(m, dice, (-1.6, -2.1, 1.6, 1.7), 20.0, 'gold', 11.4, shrubs=1, gloss=30)
    shaft(m, dice, (-0.9, -1.3, 0.9, 0.9), 24.0, 'glass', 20.0, roof='roof', shrubs=0, rim='')


def aqua_oval(m, dice):
    """A glass tower that swells and closes like a bud."""
    green(m, HALF)
    oval(m, 0, -0.2, 2.2, 26.5, 'glass', 1.25, ((0, 0.86), (0.35, 1), (0.75, 0.88), (1, 0.58)), 12, gloss=120)


def slim_steps(m, dice):
    """Homes on a slender shaft with two hanging gardens."""
    m.ground(HALF, 'pave')
    core(m, (0.9, -1.5, 2.05, 1.1), 32.4)
    shaft(m, dice, (-1.5, -2.4, 1.3, 0.9), 31.0, 'balcony', shrubs=1)
    shaft(m, dice, (-1.5, 0.9, 1.0, 2.7), 22.6, 'balcony', sides='esw', rim='esw', shrubs=1)


def gold_blade(m, dice):
    """A thin pale-gold shaft with a taller glass one against it."""
    m.ground(HALF, 'pave')
    shaft(m, dice, (-1.9, -2.6, 0.2, 2.0), 30.4, 'gold', shrubs=1, gloss=30)
    shaft(m, dice, (0.2, -1.9, 1.7, 2.6), 35.0, 'glass', shrubs=1, gloss=115)


def white_sail(m, dice):
    """A white oval that turns a little as it rises."""
    m.ground(HALF, 'pave')
    oval(m, 0, 0, 2.8, 37.5, 'fins', 0.7, ((0, 0.92), (0.4, 0.92), (0.75, 0.78), (1, 0.52)), 12, twist=0.5, a=1.2)


def tall_steps(m, dice):
    """A glass shaft with white ones stepping down on both sides."""
    m.ground(HALF, 'pave')
    core(m, (-2.05, -1.2, -1.2, 1.2), 42.6)
    shaft(m, dice, (-1.6, -1.7, 1.5, 1.4), 41.0, 'glass', shrubs=1, gloss=115)
    shaft(m, dice, (-1.6, 1.4, 1.1, 2.8), 31.0, 'ribbon', sides='esw', rim='esw', shrubs=1)
    shaft(m, dice, (-1.0, -2.9, 1.5, -1.7), 23.0, 'ribbon', sides='new', rim='new', shrubs=1)


def high_oval(m, dice):
    """The tallest of the smooth towers on half a block."""
    m.ground(HALF, 'pave')
    oval(m, 0, 0, 2.25, 48.0, 'ribbon', 1.2, ((0, 1), (0.36, 0.98), (0.72, 0.84), (1, 0.5)), 12)


def round_hall(m, dice):
    """A round hall under a wide roof, between two wings with gardens."""
    green(m, FULL)
    shaft(m, dice, (-4.4, -3.0, -0.6, 0.6), 13.0, 'balcony', shrubs=3)
    shaft(m, dice, (0.0, -3.0, 4.4, -0.6), 16.4, 'ribbon', shrubs=0, roof='solar')
    core(m, (-0.9, -3.15, 0.3, -1.0), 17.4)
    m.lathe(1.6, 1.0, [(0.2, 2.0), (3.0, 2.0), (3.1, 2.4, 'white'), (3.4, 2.4), (3.9, 1.1)], 'fins', 90, 18, cap='water')
    plant(m, dice, (-4.3, 1.3, -0.8, 3.2), 0.2, 6, 0.6)


def quad_steps(m, dice):
    """Four shafts about a core, over an entrance hall with a garden on it."""
    m.ground(FULL, 'pave')
    base(m, (-4.3, -3.1, 4.3, 3.1), 2.4)
    core(m, (-0.7, -1.0, 0.7, 1.0), 29.6)
    shaft(m, dice, (-3.0, -2.5, 0.1, 0.3), 28.0, 'ribbon', 2.4, shrubs=2)
    shaft(m, dice, (0.1, -2.5, 2.9, 0.1), 21.4, 'glass', 2.4, shrubs=2, gloss=110)
    shaft(m, dice, (0.1, 0.1, 3.3, 2.5), 25.0, 'ribbon', 2.4, shrubs=2)
    shaft(m, dice, (-3.0, 0.3, 0.1, 2.5), 15.4, 'glass', 2.4, shrubs=3, gloss=110)
    plant(m, dice, (3.3, -2.9, 4.2, 2.9), 2.4, 3, 0.45)
    plant(m, dice, (-4.2, -2.9, -3.2, 2.9), 2.4, 3, 0.45)


def twin_ovals(m, dice):
    """Two smooth towers joined by garden bridges."""
    m.ground(FULL, 'pave')
    base(m, (-4.3, -2.6, 4.3, 2.6), 2.2)
    oval(m, -2.15, -0.1, 1.95, 38.0, 'glass', 1.2, ((0, 1), (0.6, 0.98), (1, 0.7)), 12, gloss=120)
    oval(m, 2.15, 0.1, 1.95, 32.0, 'ribbon', 1.2, ((0, 1), (0.6, 0.98), (1, 0.74)), 12)
    for z in (12.0, 22.0):
        shaft(m, dice, (-0.6, -0.8, 0.6, 0.8), z + 1.1, 'glass', z, sides='ns', rim='ns', shrubs=1)
    for y0, y1 in ((-2.6, -1.9), (1.9, 2.6)):
        plant(m, dice, (-4.2, y0, 4.2, y1), 2.2, 3, 0.4)


def great_oval(m, dice):
    """A broad white tower with a garden cut through it at two thirds of its height."""
    m.ground(FULL, 'pave')
    base(m, (-4.2, -3.0, 4.2, 3.0), 2.2)
    oval(m, 0, 0, 3.5, 32.0, 'fins', 0.78, ((0, 1), (0.55, 0.98), (1, 0.9)), 16, z=2.0)
    planted_ring(m, 0, 0, 32.0, 2.72, 2.1, 6, 0.38)
    oval(m, 0, 0, 2.45, 47.0, 'fins', 0.78, ((0, 1), (0.6, 0.92), (1, 0.66)), 14, z=32.0)
    plant(m, dice, (-4.1, 2.0, 4.1, 2.9), 2.2, 3, 0.45)
    plant(m, dice, (-4.1, -2.9, 4.1, -2.0), 2.2, 3, 0.45)


def gold_pair(m, dice):
    """Two tall pale-gold shafts, shoulder to shoulder, with a lower glass one before them."""
    m.ground(FULL, 'pave')
    base(m, (-4.2, -3.0, 4.2, 3.0), 2.4)
    shaft(m, dice, (-3.0, -2.4, 0.3, 1.2), 43.0, 'gold', 2.4, shrubs=2, gloss=30)
    shaft(m, dice, (0.3, -1.6, 3.1, 2.2), 35.0, 'gold', 2.4, shrubs=2, gloss=30)
    shaft(m, dice, (-2.3, 1.2, 0.3, 2.6), 26.0, 'glass', 2.4, sides='esw', rim='esw', shrubs=2, gloss=115)
    plant(m, dice, (0.6, -2.9, 4.1, -1.7), 2.4, 3, 0.5)
    plant(m, dice, (-4.1, -2.9, -3.1, 2.9), 2.4, 3, 0.45)


def high_steps(m, dice):
    """Second only to the landmark: a white tower that climbs in four long steps."""
    m.ground(FULL, 'pave')
    base(m, (-4.2, -3.0, 4.2, 3.0), 2.4)
    core(m, (-0.6, -2.75, 1.0, -0.4), 55.0)
    shaft(m, dice, (-2.0, -2.45, 0.6, 0.6), 53.0, 'balcony', 2.4, shrubs=2)
    shaft(m, dice, (0.6, -2.3, 2.8, 0.6), 43.0, 'glass', 2.4, sides='nes', rim='nes', shrubs=2, gloss=110)
    shaft(m, dice, (-2.0, 0.6, 0.8, 2.5), 34.0, 'glass', 2.4, sides='esw', rim='esw', shrubs=2, gloss=110)
    shaft(m, dice, (-3.5, -1.8, -2.0, 1.8), 24.0, 'balcony', 2.4, sides='nsw', rim='nsw', shrubs=2)
    plant(m, dice, (1.0, 1.4, 4.1, 2.9), 2.4, 4, 0.5)


# --- The landmark of each size of city ---

def civic_hall(m, dice):
    """A small city's hall: a round glass drum over two planted wings."""
    m.ground(FULL, 'pave')
    shaft(m, dice, (-4.3, -2.6, 0, 1.2), 4.6, 'balcony', shrubs=4)
    shaft(m, dice, (0, -2.6, 4.3, 1.2), 3.5, 'balcony', shrubs=4)
    oval(m, 0, -0.2, 2.5, 6.9, 'glass', 1.0, ((0, 1), (1, 1)), 18)
    oval(m, 0, -0.2, 1.25, 8.6, 'fins', 1.0, ((0, 1), (1, 0.9)), 12, z=6.9)
    mast(m, 0, -0.2, 8.6, 10.0, 0.12)
    planted_ring(m, 0, -0.2, 6.95, 1.68, 1.68, 5, 0.3)
    pool(m, 0, 2.8, 2.0, 0.5)
    for x in (-3.3, 3.3):
        plant(m, dice, (x - 1.0, 2.0, x + 1.0, 3.2), 0.2, 2, 0.55)


def concert_hall(m, dice):
    """A small city's hall: a high vault with glass ends, between lower ones."""
    green(m, FULL)
    for x0, x1, y0, y1, top, rise in ((-3.3, 3.3, -1.9, 1.3, 5.6, 3.6), (-2.6, 2.6, 1.3, 2.7, 2.4, 1.3), (-2.6, 2.6, -3.1, -1.9, 2.4, 1.3)):
        shaft(m, dice, (x0, y0, x1, y1), top, 'fins', roof=None)
        arched(m, (x0, y0, x1, y1), top, rise, 'pale', steps=7, end='lobby')
    for x0 in (-4.6, 3.6):
        plant(m, dice, (x0, -3.0, x0 + 1.0, 3.0), 0.2, 3, 0.5)


def terrace_hall(m, dice):
    """A small city's hall: pale-gold floors that narrow step by step, gardens all round, a glass room on top."""
    m.ground(FULL, 'pave')
    for w, d, z, top, shrubs in ((4.3, 3.0, 0.2, 3.4, 5), (3.2, 2.2, 3.4, 5.6, 4), (2.1, 1.4, 5.6, 7.8, 2)):
        shaft(m, dice, (-w, -d, w, d), top, 'gold', z, shrubs=0, gloss=30)
        plant(m, dice, (-w, d - 0.7, w, d), top + 0.2, shrubs, 0.35)
        plant(m, dice, (-w, -d, w, 0.7 - d), top + 0.2, shrubs, 0.35)
    shaft(m, dice, (-1.1, -0.8, 1.1, 0.8), 10.4, 'glass', 7.8, roof='roof', shrubs=0, rim='', gloss=110)


def town_tower(m, dice):
    """The first real tower of a growing city."""
    m.ground(FULL, 'pave')
    base(m, (-4.3, -3.0, 4.3, 3.0), 2.4)
    core(m, (-0.5, -2.4, 0.9, 0.2), 21.8)
    shaft(m, dice, (-2.7, -2.1, 0.2, 1.0), 20.2, 'ribbon', 2.4, shrubs=2)
    shaft(m, dice, (0.2, -1.9, 2.9, 1.0), 15.6, 'glass', 2.4, sides='nes', rim='nes', shrubs=3, gloss=110)
    shaft(m, dice, (-1.6, 1.0, 1.5, 2.6), 11.0, 'ribbon', 2.4, sides='esw', rim='esw', shrubs=3)
    mast(m, 0.2, -1.1, 21.8, 24.0)
    plant(m, dice, (-4.2, -2.9, -2.9, 2.9), 2.4, 5, 0.5)
    plant(m, dice, (3.0, -2.9, 4.2, 2.9), 2.4, 5, 0.5)


def town_oval(m, dice):
    """A smooth glass tower that rises out of a round garden hall."""
    green(m, FULL)
    oval(m, 0, 0, 4.2, 3.6, 'balcony', 0.76, ((0, 1), (1, 1)), 18)
    planted_ring(m, 0, 0, 3.7, 3.2, 2.4, 8, 0.4)
    oval(m, 0, 0, 2.7, 24.0, 'glass', 0.8, ((0, 0.92), (0.4, 1), (0.8, 0.86), (1, 0.62)), 16, z=3.6, gloss=120)


def town_gate(m, dice):
    """Two pale-gold towers with a garden bridge across their tops."""
    m.ground(FULL, 'pave')
    base(m, (-4.3, -2.8, 4.3, 2.8), 2.4)
    shaft(m, dice, (-3.7, -2.0, -1.2, 2.0), 23.4, 'gold', 2.4, shrubs=2, gloss=30)
    shaft(m, dice, (1.2, -2.0, 3.7, 2.0), 20.0, 'gold', 2.4, shrubs=2, gloss=30)
    shaft(m, dice, (-1.2, -1.4, 1.2, 1.4), 18.0, 'glass', 13.6, sides='ns', rim='ns', shrubs=2, gloss=110)
    if not m.far:
        # The bridge is seen from below too.
        m.face([(-1.2, -1.4, 13.6), (1.2, -1.4, 13.6), (1.2, 1.4, 13.6), (-1.2, 1.4, 13.6)], (0, 0, -1), [m.sheet.uv('white', 0.5, 0.5)] * 4)
    plant(m, dice, (-1.1, -2.7, 1.1, 2.7), 2.4, 3, 0.5)


def city_tower(m, dice):
    """A cluster of five shafts, glass and white by turns."""
    m.ground(FULL, 'pave')
    base(m, (-4.4, -3.1, 4.4, 3.1), 2.4)
    core(m, (-0.8, -0.9, 0.8, 0.9), 41.2)
    shaft(m, dice, (-1.6, -2.6, 1.3, 0.2), 39.2, 'glass', 2.4, shrubs=2, gloss=115)
    shaft(m, dice, (-0.4, 0.2, 2.2, 2.6), 33.0, 'ribbon', 2.4, shrubs=2)
    shaft(m, dice, (1.3, -2.2, 3.4, 0.2), 25.5, 'ribbon', 2.4, sides='nes', rim='nes', shrubs=2)
    shaft(m, dice, (-2.8, 0.2, -0.4, 2.4), 19.0, 'glass', 2.4, sides='nsw', rim='nsw', shrubs=3, gloss=115)
    shaft(m, dice, (-3.5, -2.0, -1.6, 0.2), 28.4, 'ribbon', 2.4, sides='nsw', rim='nsw', shrubs=2)
    mast(m, 0, 0, 41.2, 44.0)
    plant(m, dice, (2.3, 1.2, 4.3, 3.0), 2.4, 4, 0.5)
    plant(m, dice, (-4.3, -3.0, -3.6, 3.0), 2.4, 4, 0.35)


def city_sails(m, dice):
    """Three smooth white and glass towers, each lower than the last, on one planted base."""
    m.ground(FULL, 'pave')
    base(m, (-4.4, -3.1, 4.4, 3.1), 2.4)
    shape = ((0, 1), (0.45, 0.98), (0.8, 0.82), (1, 0.58))
    oval(m, -0.7, -0.9, 2.2, 46.0, 'fins', 0.85, shape, 16, z=2.4)
    oval(m, 2.2, 0.9, 1.9, 34.0, 'glass', 0.95, shape, 14, z=2.4, gloss=120)
    oval(m, -2.5, 1.2, 1.7, 23.0, 'ribbon', 0.95, shape, 14, z=2.4)
    plant(m, dice, (-0.6, 1.4, 0.6, 3.0), 2.4, 2, 0.5)
    plant(m, dice, (1.6, -3.0, 4.3, -1.4), 2.4, 3, 0.5)


def city_steps(m, dice):
    """A pale-gold tower that narrows evenly on every side, with a glass crown."""
    m.ground(FULL, 'pave')
    base(m, (-4.4, -3.1, 4.4, 3.1), 2.4)
    for w, d, z, top in ((3.5, 2.6, 2.4, 14.0), (2.8, 2.2, 14.0, 26.0), (2.1, 1.75, 26.0, 36.0)):
        shaft(m, dice, (-w, -d, w, d), top, 'gold', z, shrubs=0, gloss=30)
        plant(m, dice, (-w, -d, 0.7 - w, d), top + 0.2, 2, 0.33)
        plant(m, dice, (w - 0.7, -d, w, d), top + 0.2, 2, 0.33)
    shaft(m, dice, (-1.4, -1.15, 1.4, 1.15), 41.0, 'glass', 36.0, shrubs=1, gloss=115)
    mast(m, 0.8, -0.6, 41.2, 44.0)


def great_tower(m, dice):
    """The landmark of the largest city: seven shafts climb round a white core, a garden on each."""
    m.ground(FULL, 'pave')
    base(m, (-4.5, -3.2, 4.5, 3.2), 2.6)
    core(m, (-0.9, -0.9, 0.9, 0.9), 63.6)
    shaft(m, dice, (-1.7, -2.6, 1.3, 0.1), 61.0, 'glass', 2.6, shrubs=2, gloss=120)
    shaft(m, dice, (-1.4, 0.1, 1.6, 2.6), 54.0, 'ribbon', 2.6, shrubs=2)
    shaft(m, dice, (1.3, -2.2, 2.9, 0.1), 46.0, 'ribbon', 2.6, sides='nes', rim='nes', shrubs=2)
    shaft(m, dice, (-3.1, -0.1, -1.4, 2.2), 38.5, 'glass', 2.6, sides='nsw', rim='nsw', shrubs=2, gloss=120)
    shaft(m, dice, (-3.1, -2.6, -1.7, -0.1), 30.5, 'ribbon', 2.6, sides='nsw', rim='nsw', shrubs=2)
    shaft(m, dice, (1.6, 0.1, 3.4, 2.6), 23.0, 'glass', 2.6, sides='nes', rim='nes', shrubs=2, gloss=120)
    shaft(m, dice, (-4.2, -1.6, -3.1, 1.6), 15.0, 'ribbon', 2.6, sides='nsw', rim='nsw', shrubs=2)
    shaft(m, dice, (2.9, -2.5, 4.1, 0.1), 12.5, 'ribbon', 2.6, sides='nesw', shrubs=2)
    mast(m, 0, 0, 63.6, 69.0, 0.2)
    plant(m, dice, (-4.4, 2.7, 4.4, 3.2), 2.6, 5, 0.25)


def great_needle(m, dice):
    """Another great landmark: one smooth white tower in four lengths, a ring of trees where each begins."""
    green(m, FULL)
    oval(m, 0, 0, 4.4, 3.4, 'balcony', 0.76, ((0, 1), (1, 1)), 20)
    lengths = ((3.4, 3.0, 24.0), (24.0, 2.6, 41.0), (41.0, 2.15, 55.0), (55.0, 1.65, 65.0))
    for k, (z, r, top) in enumerate(lengths):
        planted_ring(m, 0, 0, z + 0.05, r + 0.22, (r + 0.22) * 0.85, 7 - k, 0.32)
        oval(m, 0, 0, r, top, 'ribbon' if k % 2 else 'fins', 0.85, ((0, 1), (1, 0.96)), 16, z=z)
    mast(m, 0, 0, 65.0, 70.0, 0.2)


def great_trio(m, dice):
    """Another great landmark: three glass towers that lean on one white core, with bridges full of trees."""
    m.ground(FULL, 'pave')
    base(m, (-4.5, -3.2, 4.5, 3.2), 2.6)
    core(m, (-0.7, -0.8, 0.7, 0.8), 64.0)
    shape = ((0, 0.94), (0.4, 1), (0.8, 0.9), (1, 0.7))
    oval(m, -1.75, -0.6, 1.85, 67.0, 'glass', 1.15, shape, 14, z=2.6, gloss=120)
    oval(m, 1.85, -0.5, 1.75, 56.0, 'glass', 1.15, shape, 14, z=2.6, gloss=120)
    oval(m, 0.1, 1.55, 1.6, 43.0, 'balcony', 0.9, shape, 14, z=2.6)
    for z in (20.0, 34.0):
        shaft(m, dice, (-0.9, -1.7, 0.9, -0.8), z + 2.2, 'ribbon', z, sides='n', rim='n', shrubs=1)
    plant(m, dice, (-4.4, 1.7, -1.8, 3.1), 2.6, 3, 0.5)
    plant(m, dice, (1.9, 1.7, 4.4, 3.1), 2.6, 3, 0.5)


# --- Open ground ---

def lake_park(m, dice):
    """A pond, a pavilion and trees."""
    green(m, FULL)
    pool(m, 0.7, 0.4, 2.7, 1.7)
    m.lathe(-3.1, -1.6, [(0.2, 0.75), (1.2, 0.75), (1.3, 1.1, 'white'), (1.6, 0.5)], 'fins', 60, 10, cap='white')
    trees(m, dice, ((-3.9, 1.6), (-2.8, 2.6), (-1.2, 2.8), (3.6, 2.5), (4.0, -0.9), (2.7, -2.4), (0.0, -2.7), (-4.0, 0.3)))


def grove_park(m, dice):
    """Trees about a round lawn and a small pool."""
    green(m, FULL)
    pool(m, 0, 0, 1.2, 1.1, sides=10)
    trees(m, dice, ((-3.8, -2.4), (-1.6, -2.5), (0.6, -2.3), (3.2, -2.4), (3.8, 0.2), (2.9, 2.4), (0.6, 2.6), (-1.5, 2.3), (-3.6, 2.2), (-3.2, 0.0)))


def canal_park(m, dice):
    """A long pool between two rows of trees and beds of flowers."""
    green(m, FULL)
    deck(m, (-3.7, -0.75, 3.7, 0.75), 0.27, 'roof')
    m.flat([(-3.4, -0.45), (3.4, -0.45), (3.4, 0.45), (-3.4, 0.45)], 0.31, 'water', 125)
    if not m.far:
        for y in (-1.9, 1.3):
            deck(m, (-3.7, y, 3.7, y + 0.6), 0.29, 'beds')
    trees(m, dice, [(x, y) for y in (-2.6, 2.6) for x in (-3.6, -1.2, 1.2, 3.6)])


def trees(m, dice, places):
    for k, (x, y) in enumerate(places):
        r, a = dice.uniform(0.6, 0.85), dice.uniform(0, 6)
        r = min(r, 4.8 - abs(x), 3.5 - abs(y))
        if not m.far or k % 2 == 0:
            bush(m, x, y, 0.2, r, r * 2.4, a, GREENS[k % 3], 4 if m.far else 5)


def orchard(m, dice):
    green_quarter(m)
    for k, (x, y) in enumerate(((-1.5, -0.8), (0.1, 0.7), (1.5, -0.6))[:1 if m.far else 3]):
        bush(m, x, y, 0.2, 0.75, 1.9, k, GREENS[k], 4)


def kitchen_garden(m, dice):
    """Beds of greens and a small greenhouse."""
    green_quarter(m)
    deck(m, (-2.0, -1.3, 0.3, 1.3), 0.27, 'beds', unit=4)
    shaft(m, dice, (0.7, -1.1, 2.0, 0.9), 1.1, 'glass', roof=None)
    arched(m, (0.7, -1.1, 2.0, 0.9), 1.1, 0.5, 'zinc', 0.05, end='lobby')


def pool_garden(m, dice):
    green_quarter(m)
    pool(m, -0.6, 0.2, 1.3, 0.8, sides=9)
    if not m.far:
        for k, (x, y) in enumerate(((1.6, -0.8), (1.5, 0.9))):
            bush(m, x, y, 0.2, 0.65, 1.7, k, GREENS[k], 4)


LOTS = [(name, 'peak', FULL, make) for name, make in (
    ('peak-0', civic_hall), ('peak-0b', concert_hall), ('peak-0c', terrace_hall),
    ('peak-1', town_tower), ('peak-1b', town_oval), ('peak-1c', town_gate),
    ('peak-2', city_tower), ('peak-2b', city_sails), ('peak-2c', city_steps),
    ('peak-3', great_tower), ('peak-3b', great_needle), ('peak-3c', great_trio))]
LOTS += [(name, 'block', FULL, make) for name, make in (
    ('round-hall', round_hall), ('quad-steps', quad_steps), ('twin-ovals', twin_ovals), ('gold-pair', gold_pair), ('great-oval', great_oval), ('high-steps', high_steps))]
LOTS += [(name, 'block', HALF, make) for name, make in (
    ('terrace-row', terrace_row), ('vaulted-school', vaulted_school), ('corner-block', corner_block), ('drum-pair', drum_pair), ('drum', drum),
    ('white-slab', white_slab), ('garden-steps', garden_steps), ('twin-slabs', twin_slabs), ('small-oval', small_oval), ('corner-steps', corner_steps),
    ('gold-steps', gold_steps), ('aqua-oval', aqua_oval), ('slim-steps', slim_steps), ('gold-blade', gold_blade), ('white-sail', white_sail),
    ('tall-steps', tall_steps), ('high-oval', high_oval))]
LOTS += [(f'home-{name}', 'block', QUARTER, house(make)) for name, make in (
    ('gabled', gabled_home), ('crossed', crossed_home), ('arched', arched_home), ('hipped', hipped_home), ('solar', solar_home), ('tall', tall_home),
    ('corner', corner_home), ('court', court_home))]
LOTS += [('lake-park', 'park', FULL, lake_park), ('grove-park', 'park', FULL, grove_park), ('canal-park', 'park', FULL, canal_park),
         ('orchard', 'garden', QUARTER, orchard), ('pool-garden', 'garden', QUARTER, pool_garden), ('kitchen-garden', 'garden', QUARTER, kitchen_garden)]
