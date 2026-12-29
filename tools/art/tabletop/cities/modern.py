"""The Modern age, about 1950 to today: a downtown of glass, steel, concrete and stone towers, offices and flats round it, and
streets of houses with gardens at the edge. No tower here is after a real one.

A plot's front, the side to the street, is +y. Towers are counted in storeys, so that no window is cut."""
import math

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

from kit import BAY, CELLS, FLOOR, FULL, HALF, QUARTER, TILE, grain, turned

LOW = 99  # the light at the foot of a wall
G = 0.2  # the top of a plot
FINE = 3  # paint is drawn this much larger, then shrunk, so that its edges are smooth
CELL = TILE // CELLS * FINE
SQUARE = ((0, 1), (1, 1), (1, 0), (0, 0))  # a whole picture on an upright face

COLOURS = dict(
    pave=(166, 162, 153), lawn=(116, 128, 82), path=(186, 178, 160), track=(150, 108, 92), concrete=(172, 169, 161),
    stone=(200, 192, 174), white=(214, 212, 204), steel=(150, 157, 162), dark=(70, 75, 80), brick=(144, 111, 95),
    cream=(212, 202, 180), board=(150, 160, 160), water=(104, 146, 154), wood=(142, 126, 106))


# ---- Paint ----

def cloud(seed, wide, high):
    """Soft uneven light that repeats without a seam, about 1 in size."""
    f = np.fft.fft2(np.random.default_rng(seed).normal(0, 1, (TILE, TILE)))
    x, y = np.fft.fftfreq(TILE), np.fft.fftfreq(TILE)[:, None]
    n = np.fft.ifft2(f * np.exp(-2 * (np.pi * wide * x) ** 2 - 2 * (np.pi * high * y) ** 2)).real
    return n / n.std()


def facade(seed, *halves):
    """A tile of walls, 16 storeys high, with two kinds of front side by side, 8 windows wide each. For each front:
    wall, glass   colours
    window        its left, top, right and bottom within a bay and storey, 0 to 1
    sky           how much the glass takes from the sky, which makes large soft shapes over many windows
    bars          upright bars within a window
    band          colour, top and bottom of a strip along each storey
    piers         colour, width and how many bays apart
    blinds        the share of windows with a blind down
    balcony       colour of the rail before every second pair of bays"""
    dice, side = np.random.default_rng(seed), TILE * FINE
    im = Image.new('RGB', (side, side))
    d = ImageDraw.Draw(im)
    big = lambda a: np.array(Image.fromarray(a.astype('f4')).resize((side, side), Image.BILINEAR))
    sky, wear = big(cloud(seed, 26, 60) + 0.6 * cloud(seed + 1, 9, 22)), big(cloud(seed + 2, 5, 34))
    mask, shine = Image.new('L', (side, side)), np.ones((side, side))
    md = ImageDraw.Draw(mask)
    for half, f in enumerate(halves):
        left = half * 8 * CELL
        d.rectangle((left, 0, left + 8 * CELL, side), fill=f['wall'])
        x0, y0, x1, y1 = (round(v * CELL) for v in f['window'])
        for j in range(CELLS):
            top = j * CELL
            if 'band' in f:
                c, a, b = f['band']
                d.rectangle((left, top + a * CELL, left + 8 * CELL, top + b * CELL), fill=c)
            for i in range(8):
                x = left + i * CELL
                box = (x + x0, top + y0, x + x1 - 1, top + y1 - 1)
                tone = np.array(f['glass'], float) * (1 + dice.normal(0, f.get('mixed', 0.06)))
                d.rectangle(box, fill=tuple(int(v) for v in tone.clip(0, 255)))
                md.rectangle(box, fill=255)
                shine[box[1]:box[3] + 1, box[0]:box[2] + 1] = f.get('sky', 0.08)
                if dice.random() < f.get('blinds', 0.1):
                    drop = y0 + (y1 - y0) * dice.uniform(0.3, 0.9)
                    pale = tuple(int(v * 0.6 + w * 0.4) for v, w in zip(tone, (206, 200, 184)))
                    d.rectangle((box[0], box[1], box[2], top + drop), fill=pale)
                d.rectangle((box[0], box[1], box[2], box[1] + CELL * 0.07), fill=tuple(int(v * 0.62) for v in f['glass']))
                bars = f.get('bars', 0)
                for k in range(1, bars + 1):
                    at = box[0] + (box[2] - box[0]) * k / (bars + 1)
                    d.rectangle((at - 1.5, box[1], at + 1.5, box[3]), fill=f.get('bar', f['wall']))
                if f.get('sill'):
                    d.rectangle((box[0] - 4, box[3] + 1, box[2] + 4, box[3] + CELL * 0.07), fill=f['sill'])
                if f.get('balcony') and i % 4 in (1, 2):
                    d.rectangle((x - 1, top + CELL * 0.56, x + CELL, top + CELL * 0.9), fill=f['balcony'])
                    d.rectangle((x - 1, top + CELL * 0.9, x + CELL, top + CELL), fill=(188, 184, 174))
        if 'piers' in f:
            c, wide, apart = f['piers']
            for i in range(0, 9, apart):
                x = left + i * CELL
                d.rectangle((max(left, x - wide * CELL / 2), 0, min(left + 8 * CELL, x + wide * CELL / 2) - 1, side), fill=c)
                d.rectangle((min(left + 8 * CELL - 1, x + wide * CELL / 2), 0, min(left + 8 * CELL - 1, x + wide * CELL / 2 + 3), side),
                            fill=tuple(int(v * 0.72) for v in c))
    a = np.array(im, float)
    glass = np.array(mask, float) / 255
    lift = np.where(glass > 0, sky * shine, wear * 0.03)[..., None]
    a = a * (1 + lift) + np.maximum(lift, 0) * glass[..., None] * np.array((16, 22, 26))
    im = Image.fromarray(a.clip(0, 255).astype('u1')).resize((TILE, TILE), Image.LANCZOS)
    return grain(im, 2.5, seed=seed)


BLUE = dict(wall=(122, 139, 148), glass=(105, 130, 145), window=(0.04, 0.03, 0.97, 0.80), bars=1, bar=(140, 154, 160), sky=0.17,
            band=((96, 113, 124), 0.80, 0.97), blinds=0.05, mixed=0.045)
PALE = dict(wall=(178, 184, 184), glass=(120, 142, 152), window=(0.0, 0.10, 1.0, 0.74), bars=1, bar=(152, 164, 168), sky=0.15,
            band=((192, 196, 194), 0.76, 0.98), blinds=0.06, mixed=0.05)
NAVY = dict(wall=(98, 108, 116), glass=(86, 103, 116), window=(0.05, 0.05, 0.97, 0.86), sky=0.18, piers=((150, 158, 162), 0.13, 1),
            band=((72, 81, 90), 0.86, 1.0), blinds=0.07, mixed=0.07)
SMOKE = dict(wall=(124, 121, 115), glass=(88, 93, 97), window=(0.10, 0.12, 0.92, 0.80), bars=1, bar=(104, 100, 94), sky=0.13,
             band=((124, 119, 111), 0.84, 0.98), blinds=0.12, mixed=0.08)
GRID = dict(wall=(196, 189, 173), glass=(84, 92, 98), window=(0.20, 0.16, 0.82, 0.84), bars=1, bar=(120, 120, 114), sky=0.10,
            sill=(212, 206, 190), blinds=0.2, mixed=0.1)
STRIPS = dict(wall=(150, 142, 130), glass=(82, 94, 102), window=(0.18, 0.04, 0.84, 0.70), sky=0.10, piers=((208, 201, 185), 0.34, 1),
              band=((140, 133, 122), 0.72, 1.0), blinds=0.16, mixed=0.08)
RIBBON = dict(wall=(206, 204, 196), glass=(92, 108, 120), window=(0.0, 0.20, 1.0, 0.66), bars=1, bar=(158, 162, 160), sky=0.12,
              sill=(188, 185, 176), blinds=0.16, mixed=0.08)
RAW = dict(wall=(172, 170, 163), glass=(78, 88, 95), window=(0.0, 0.28, 1.0, 0.74), bars=1, bar=(126, 124, 118), sky=0.10,
           band=((194, 191, 182), 0.10, 0.24), blinds=0.2, mixed=0.1)
FLATS = dict(wall=(150, 118, 100), glass=(84, 90, 94), window=(0.18, 0.18, 0.82, 0.80), bars=1, bar=(206, 200, 188), sky=0.07,
             sill=(196, 186, 168), blinds=0.3, mixed=0.1, balcony=(118, 122, 122))
TERRACE = dict(wall=(212, 203, 184), glass=(88, 98, 104), window=(0.14, 0.14, 0.86, 0.82), bars=1, bar=(226, 222, 212), sky=0.07,
               sill=(190, 182, 164), blinds=0.3, mixed=0.1, balcony=(142, 158, 166))


def courses(d, box, wide, high, colours, dice, step=0.5):
    """Bricks, boards, tiles or slates in rows, each of a slightly different tone."""
    x0, y0, x1, y1 = box
    for j in range(math.ceil((y1 - y0) / high)):
        x = x0 - (j % 2) * wide * step
        while x < x1:
            c = np.array(colours[dice.integers(len(colours))], float) * dice.uniform(0.9, 1.08)
            a, b, e = max(x, x0), y0 + j * high, min(x + wide, x1)
            if e > a:
                d.rectangle((a, b, e - 1, min(b + high, y1) - 1), fill=tuple(int(v) for v in c.clip(0, 255)))
                d.line((a, min(b + high, y1) - 1, e - 1, min(b + high, y1) - 1), fill=tuple(int(v * 0.8) for v in c.clip(0, 255)), width=2)
            x += wide


def homes():
    """The fronts and sides of houses, 64 pixels to a unit, over a row of shops, a lobby, a garage door and leaves."""
    dice, k = np.random.default_rng(31), FINE
    im = Image.new('RGB', (TILE * k, TILE * k), (120, 120, 118))
    d = ImageDraw.Draw(im)
    rect = lambda x0, y0, x1, y1, c: d.rectangle((x0 * k, y0 * k, x1 * k - 1, y1 * k - 1), fill=c)

    def window(x, y, w, h, frame, bars=1):
        rect(x - 3, y - 3, x + w + 3, y + h + 3, frame)
        rect(x, y, x + w, y + h, (78, 88, 96))
        rect(x, y, x + w, y + 4, (52, 58, 64))
        shine = ((x, y + h), (x + w * 0.7, y), (x + w, y), (x + w * 0.4, y + h))
        d.polygon([(a * k, b * k) for a, b in shine], fill=(100, 114, 122))
        for b in range(1, bars + 1):
            rect(x + w * b / (bars + 1) - 1, y, x + w * b / (bars + 1) + 1, y + h, frame)
        rect(x - 5, y + h + 3, x + w + 5, y + h + 6, tuple(int(v * 0.86) for v in frame))

    walls = [((12, 6), [(146, 112, 95), (137, 105, 90), (153, 121, 104)]), ((90, 60), [(214, 204, 183), (211, 202, 181)]),
             ((120, 9), [(154, 164, 164), (148, 158, 159)])]
    for row, ((wide, high), colours) in enumerate(walls):
        y, frame, door = row * 128, (224, 220, 210), [(70, 88, 92), (120, 74, 58), (92, 62, 50)][row]
        courses(d, (0, y * k, TILE * k, (y + 128) * k), wide * k, high * k, colours, dice)
        # the front: a door and a wide window below, windows above
        rect(110, y + 66, 142, y + 128, frame)
        rect(114, y + 70, 138, y + 128, door)
        rect(118, y + 76, 134, y + 90, (86, 98, 104))
        window(26, y + 74, 58, 34, frame, 2)
        window(176, y + 74, 48, 34, frame)
        for x in (30, 112, 184):
            window(x, y + 14, 32, 32, frame)
        # the side: fewer, smaller
        window(256 + 48, y + 16, 28, 30, frame)
        window(256 + 172, y + 16, 28, 30, frame)
        window(256 + 60, y + 76, 44, 32, frame)
        window(256 + 178, y + 80, 22, 26, frame, 0)
        rect(0, y + 120, 110, y + 128, (128, 122, 112))
        rect(142, y + 120, TILE, y + 128, (128, 122, 112))
    boards = ((122, 70, 60), (84, 100, 98), (150, 134, 104), (92, 96, 102), (96, 108, 88), (140, 118, 96), (76, 88, 104), (128, 124, 116))
    for i, c in enumerate(boards):  # shops: glass below a plain board
        x = i * 64
        rect(x, 384, x + 64, 448, (170, 164, 152))
        rect(x + 4, 400, x + 60, 446, (74, 84, 90))
        rect(x + 6, 402, x + 40, 440, [(134, 128, 112), (112, 122, 124)][i % 2])
        rect(x + 44, 404, x + 58, 446, (60, 66, 70))
        rect(x + 2, 388, x + 62, 402, c)
        rect(x + 2, 400, x + 62, 403, tuple(int(v * 0.7) for v in c))
    for i in range(8):  # a lobby
        x = i * 32
        rect(x, 448, x + 32, 512, (96, 116, 126) if i not in (3, 4) else (140, 146, 140))
        rect(x, 448, x + 32, 456, (54, 62, 68))
        rect(x + 29, 448, x + 32, 512, (166, 170, 170))
        rect(x, 474, x + 32, 476, (150, 156, 156))
    rect(256, 448, 352, 512, (204, 199, 187))
    for i in range(6):
        rect(264, 458 + i * 9, 344, 465 + i * 9, (180, 178, 170))
    rect(352, 448, 512, 512, (72, 88, 52))
    for _ in range(620):
        x, y, r, t = dice.uniform(352, 508), dice.uniform(448, 508), dice.uniform(2, 5), dice.uniform(0.72, 1.35)
        d.ellipse((x * k, y * k, min(x + r, 512) * k, (y + r) * k), fill=tuple(int(v * t) for v in (78, 95, 56)))
    return grain(grain(im.resize((TILE, TILE), Image.LANCZOS), 2.5, seed=5), 3, 9, seed=6)


def roofs():
    """Pitched roofs above, flat ones below, and what stands on them down the right side."""
    dice, k = np.random.default_rng(47), FINE
    im = Image.new('RGB', (TILE * k, TILE * k))
    d = ImageDraw.Draw(im)
    rect = lambda x0, y0, x1, y1, c: d.rectangle((x0 * k, y0 * k, x1 * k - 1, y1 * k - 1), fill=c)
    slopes = [((0, 0), (9, 9), [(140, 98, 80), (132, 92, 76), (148, 108, 90), (124, 88, 74)]),
              ((256, 0), (12, 8), [(110, 111, 112), (101, 102, 104), (120, 120, 119)]),
              ((0, 128), (14, 8), [(122, 104, 88), (112, 96, 82), (132, 114, 98)])]
    for (x, y), (wide, high), colours in slopes:
        courses(d, (x * k, y * k, (x + 256) * k, (y + 128) * k), wide * k, high * k, colours, dice)
        rect(x, y, x + 256, y + 4, tuple(int(v * 0.8) for v in colours[0]))
        rect(x, y + 124, x + 256, y + 128, tuple(int(v * 0.6) for v in colours[0]))
    rect(256, 128, 512, 256, (152, 158, 160))
    for x in range(256, 512, 12):
        rect(x, 128, x + 2, 256, (118, 124, 127))
        rect(x + 2, 128, x + 3, 256, (178, 183, 184))
    rect(0, 256, 256, 512, (168, 163, 152))  # gravel, with walkways, hatches and vents
    for _ in range(26):
        x, y, w = dice.uniform(0, 210), dice.uniform(256, 470), dice.uniform(14, 44)
        t = dice.uniform(0.94, 1.05)
        rect(x, y, x + w, y + w * 0.8, tuple(int(v * t) for v in (168, 163, 152)))
    rect(26, 256, 38, 512, (190, 186, 175))
    rect(26, 396, 230, 406, (190, 186, 175))
    for x, y, w, h in ((66, 284, 22, 16), (180, 300, 14, 14), (204, 440, 26, 18), (84, 452, 12, 12), (120, 350, 10, 10),
                       (152, 470, 10, 10)):
        rect(x + 3, y + 3, x + w + 5, y + h + 6, (112, 108, 102))
        rect(x, y, x + w, y + h, (198, 197, 190))
    rect(256, 256, 448, 512, (116, 117, 117))  # dark roofing in strips
    for y in range(256, 512, 20):
        t = dice.uniform(0.92, 1.08)
        rect(256, y, 448, y + 20, tuple(int(v * t) for v in (116, 117, 117)))
        rect(256, y, 448, y + 1.5, (92, 93, 94))
    for x, y, w, h in ((276, 280, 18, 14), (400, 330, 22, 16), (300, 440, 12, 12), (372, 468, 26, 14), (330, 360, 10, 10)):
        rect(x + 3, y + 3, x + w + 5, y + h + 6, (76, 77, 78))
        rect(x, y, x + w, y + h, (166, 168, 166))
    rect(448, 256, 512, 320, (178, 181, 180))  # a fan in its housing
    d.ellipse((454 * k, 262 * k, 506 * k, 314 * k), fill=(66, 70, 73))
    for a in range(6):
        d.pieslice((457 * k, 265 * k, 503 * k, 311 * k), a * 60, a * 60 + 26, fill=(112, 117, 119))
    rect(448, 320, 512, 384, (160, 163, 162))  # louvres
    for y in range(324, 384, 6):
        rect(451, y, 509, y + 3, (108, 112, 113))
    rect(448, 384, 512, 512, (70, 78, 90))  # solar panels
    for y in range(384, 512, 16):
        rect(448, y, 512, y + 1.5, (142, 150, 156))
    for x in range(448, 512, 16):
        rect(x, 384, x + 1, 512, (120, 130, 140))
    return grain(grain(im.resize((TILE, TILE), Image.LANCZOS), 2.5, seed=8), 4, 8, seed=9)


WALLS = {'glass-wall': facade(11, BLUE, PALE), 'steel-wall': facade(12, NAVY, SMOKE), 'stone-wall': facade(13, GRID, STRIPS),
             'ribbon-wall': facade(14, RIBBON, RAW), 'flats-wall': facade(15, FLATS, TERRACE),
             'homes': homes(), 'roofs': roofs()}
# The two fronts of each facade: tile, first bay, gloss.
SKINS = dict(blue=('glass-wall', 0, 105), pale=('glass-wall', 8, 90), navy=('steel-wall', 0, 105), smoke=('steel-wall', 8, 80),
             grid=('stone-wall', 0, 25), strips=('stone-wall', 8, 30), ribbon=('ribbon-wall', 0, 45),
             raw=('ribbon-wall', 8, 25), flats=('flats-wall', 0, 15), terrace=('flats-wall', 8, 15))
# Pictures within the last two tiles, in pixels.
PATCHES = dict(
    shops=('homes', 0, 384, 512, 448), lobby=('homes', 0, 448, 256, 512),
    garage=('homes', 256, 448, 352, 512), leaf=('homes', 352, 448, 512, 512),
    tiles=('roofs', 0, 0, 256, 128), slates=('roofs', 256, 0, 512, 128),
    shingle=('roofs', 0, 128, 256, 256), seams=('roofs', 256, 128, 512, 256),
    gravel=('roofs', 0, 256, 256, 512), felt=('roofs', 256, 256, 448, 512), fan=('roofs', 448, 256, 512, 320),
    louvre=('roofs', 448, 320, 512, 384), solar=('roofs', 448, 384, 512, 512))
for n, wall in enumerate(('brick', 'cream', 'board')):
    PATCHES[wall + '-front'] = ('homes', 0, n * 128, 256, n * 128 + 128)
    PATCHES[wall + '-side'] = ('homes', 256, n * 128, 512, n * 128 + 128)


# ---- Parts ----

def uv(m, paint, u, v):
    """A place on a picture of `PATCHES`, or on a plain colour."""
    if paint not in PATCHES:
        return m.sheet.uv(paint, u, v)
    tile, x0, y0, x1, y1 = PATCHES[paint]
    return m.sheet.uv(tile, (x0 + 1.5 + u * (x1 - x0 - 3)) / TILE, (y0 + 1.5 + v * (y1 - y0 - 3)) / TILE)


def rect(w, d, x=0, y=0, cut=0):
    """The plan of a block, with its corners cut off or not."""
    if not cut:
        return [(x + p * w / 2, y + q * d / 2) for p, q in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
    a, b = w / 2, d / 2
    return [(x + p, y + q) for p, q in ((cut - a, -b), (a - cut, -b), (a, cut - b), (a, b - cut),
                                        (a - cut, b), (cut - a, b), (-a, b - cut), (-a, cut - b))]


def oval(m, w, d, sides, x=0, y=0):
    sides = sides // 2 if m.far else sides
    return [(x + w / 2 * math.cos((k + 0.5) / sides * math.tau), y + d / 2 * math.sin((k + 0.5) / sides * math.tau)) for k in range(sides)]


def middle(plan):
    return np.mean(plan, 0)


def grown(plan, by):
    """A plan made larger all round, or smaller."""
    c, size = middle(plan), np.ptp(plan, 0)
    return [tuple(c + (np.array(p) - c) * (size + 2 * by) / size) for p in plan]


def sides(plan):
    """Each side of a plan with the way it faces."""
    c = middle(plan)
    for k, a in enumerate(plan):
        b = plan[(k + 1) % len(plan)]
        out = np.array((b[1] - a[1], a[0] - b[0])) / (math.dist(a, b) or 1)
        yield k, a, b, out if out @ (np.add(a, b) / 2 - c) > 0 else -out


def lid(m, plan, z, paint, gloss=0):
    """A flat top of any plan. `z` is one height or one for each corner."""
    P, low = np.array(plan), np.min(plan, 0)
    zs = np.broadcast_to(z, len(P))
    m.face([(*p, h) for p, h in zip(P, zs)], (0, 0, 1), [uv(m, paint, *q) for q in (P - low) / np.ptp(plan, 0)], gloss)


def shaft(m, plan, z, storeys, skin, top=None, roof='gravel', rim='steel', smooth=False, open_=()):
    """The storeys of a tower. `top` is the plan it narrows to, `open_` the sides that touch another part and are left out.
    Returns the height of its roof."""
    tile, first, gloss = SKINS[skin]
    top, done, c = top or plan, 0, middle(plan)
    high = z + storeys * FLOOR
    at = lambda k, f: np.array(plan[k % len(plan)]) * (1 - f) + np.array(top[k % len(plan)]) * f
    while done < storeys:
        step = min(CELLS, storeys - done)
        f, g, run = done / storeys, (done + step) / storeys, 0
        for k, a, b, out in sides(plan):
            bays = min(8, max(1, round(math.dist(a, b) / BAY)))
            run = 0 if run + bays > 8 or not smooth else run
            if k not in open_:
                u0, u1, v = (first + run) / CELLS, (first + run + bays) / CELLS, 1 - step / CELLS
                ends = [(*(np.array(p) - c) / np.linalg.norm(np.array(p) - c), 0) for p in (a, b)] if smooth else [(*out, 0.02)] * 2
                low, up = z + done * FLOOR, z + (done + step) * FLOOR
                m.face([(*at(k, f), low), (*at(k + 1, f), low), (*at(k + 1, g), up), (*at(k, g), up)], [ends[0], ends[1], ends[1], ends[0]],
                       [m.sheet.uv(tile, *q) for q in ((u0, 1), (u1, 1), (u1, v), (u0, v))], gloss)
            run += bays
        done += step
    if roof:
        lid(m, top, high, roof)
        if rim and not m.far:
            edge(m, top, high, rim)
    return high


def edge(m, plan, z, paint, tall=0.28, thick=0.16):
    """The low wall round a flat roof."""
    inner = grown(plan, -thick)
    for k, a, b, out in sides(plan):
        i, j = inner[k], inner[(k + 1) % len(plan)]
        u = [uv(m, paint, *q) for q in SQUARE]
        m.face([(*a, z), (*b, z), (*b, z + tall), (*a, z + tall)], (*out, 0), u, 20)
        m.face([(*a, z + tall), (*b, z + tall), (*j, z + tall), (*i, z + tall)], (0, 0, 1), u, 20)
        m.face([(*i, z), (*j, z), (*j, z + tall), (*i, z + tall)], (*-out, 0), u, 20)


def block(m, plan, z0, z1, paint, roof=None, gloss=0, open_=()):
    """Plain or pictured walls, one picture to a side, with a top."""
    for k, a, b, out in sides(plan):
        if k not in open_:
            m.face([(*a, z0), (*b, z0), (*b, z1), (*a, z1)], (*out, 0), [uv(m, paint, *q) for q in SQUARE], gloss)
    if roof:
        lid(m, plan, z1, roof, gloss)


def street(m, plan, paint='lobby', z0=G, tall=1.5, roof=None):
    """The ground floor: glass to a whole number of bays. It needs a `roof` where it stands out past the storeys above.
    Returns its top."""
    span = 16 if paint == 'shops' else 8
    for k, a, b, out in sides(plan):
        part = min(1, max(1, round(math.dist(a, b) / BAY)) / span)
        m.face([(*a, z0), (*b, z0), (*b, z0 + tall), (*a, z0 + tall)], (*out, 0),
               [uv(m, paint, *q) for q in ((0, 1), (part, 1), (part, 0), (0, 0))], 70)
    if roof:
        lid(m, plan, z0 + tall, roof)
    return z0 + tall


def fins(m, plan, z0, z1, paint, count, deep=0.16, wide=0.14, only=range(9)):
    """Upright ribs that stand out from the walls. Near only."""
    if m.far:
        return
    for k, a, b, out in sides(plan):
        if k not in only:
            continue
        a, b = np.array(a), np.array(b)
        way = (b - a) / math.dist(a, b)
        for n in range(count):
            mid = a + (b - a) * (n + 0.5) / count
            p, q = mid - way * wide / 2, mid + way * wide / 2
            block(m, [tuple(p), tuple(q), tuple(q + out * deep), tuple(p + out * deep)], z0, z1, paint, paint, 40, [0])


def balconies(m, x, y, w, deep, z, storeys, rail):
    """A slab with a rail in front of each storey, on the +y side of a wall at `y`, or the -y side when `deep` is below 0."""
    if m.far:
        return
    for n in range(storeys):
        low = z + n * FLOOR + 0.02
        block(m, rect(w, abs(deep), x, y + deep / 2), low - 0.1, low + 0.42, rail, 'concrete', 20, [0 if deep > 0 else 2])


def unit(m, x, y, z, w=0.8, d=0.8, tall=0.5):
    """A cooling machine with its fan. Near only."""
    if not m.far:
        block(m, rect(w, d, x, y), z, z + tall, 'louvre', 'fan', 20)


def penthouse(m, x, y, z, w, d, tall=1.1, paint='louvre', roof='felt'):
    """The machine room on a roof."""
    block(m, rect(w, d, x, y), z, z + tall, paint, roof, 20)
    return z + tall


def pyramid(m, plan, z, tall, paint):
    """A pointed roof."""
    for k, a, b, out in sides(plan):
        reach = abs(out @ (np.array(a) - middle(plan)))
        m.face([(*a, z), (*b, z), (*middle(plan), z + tall)], (*out, reach / tall),
               [uv(m, paint, *q) for q in ((0, 1), (1, 1), (0.5, 0))], 40)


def vault(m, x, y, w, d, z, rise, wall, roof):
    """A curved roof over a hall, with its length along x."""
    n = 3 if m.far else 6
    arc = [(-d / 2 * math.cos(k / n * math.pi), rise * math.sin(k / n * math.pi)) for k in range(n + 1)]
    way = lambda k: (0, arc[k][0] / (d / 2) ** 2, arc[k][1] / rise ** 2 + 1e-6)
    for k in range(n):
        (a, p), (b, q) = arc[k], arc[k + 1]
        m.face([(x - w / 2, y + a, z + p), (x + w / 2, y + a, z + p), (x + w / 2, y + b, z + q), (x - w / 2, y + b, z + q)],
               [way(k), way(k), way(k + 1), way(k + 1)],
               [uv(m, roof, *c) for c in ((0, k / n), (1, k / n), (1, (k + 1) / n), (0, (k + 1) / n))], 50)
    for s in (-1, 1):
        m.face([(x + s * w / 2, y + a, z + p) for a, p in arc], (s, 0, 0), [uv(m, wall, 0.5 + a / d, 1 - p / rise) for a, p in arc], 50)


def mast(m, x, y, z, tall, r=0.12, paint='white'):
    m.lathe(x, y, [(z, r), (z + tall * 0.55, r * 0.7), (z + tall, 0.03)], paint, 40, 4 if m.far else 5)


def tree(m, x, y, r, z=G, n=5):
    """A round crown of leaves, a little out of true."""
    n, tilt = 4 if m.far else n, x * 7 + y * 3
    rings = [(z + r * 0.25, r * 0.6), (z + r * 1.1, r)]
    at = lambda k, q, h: (x + q * math.cos(k / n * math.tau + tilt), y + q * math.sin(k / n * math.tau + tilt), h)
    way = lambda k, up: (math.cos(k / n * math.tau + tilt), math.sin(k / n * math.tau + tilt), up)
    peak = (x + r * 0.12, y, z + r * 2.05)
    for k in range(n):
        u = k * 2 / n
        a, b = (u % 1) * 0.6, (u % 1) * 0.6 + 0.4
        if not m.far:
            m.face([at(k, rings[0][1], rings[0][0]), at(k + 1, rings[0][1], rings[0][0]), at(k + 1, r, rings[1][0]), at(k, r, rings[1][0])],
                   [way(k, -0.3), way(k + 1, -0.3), way(k + 1, 0.35), way(k, 0.35)],
                   [uv(m, 'leaf', *q) for q in ((a, 1), (b, 1), (b, 0.5), (a, 0.5))],
                   light=[84, 84, 112, 112])
        m.face([at(k, r, rings[1][0]), at(k + 1, r, rings[1][0]), peak], [way(k, 0.35), way(k + 1, 0.35), (0, 0, 1)],
               [uv(m, 'leaf', *q) for q in ((a, 0.5), (b, 0.5), ((a + b) / 2, 0))], light=[112, 112, 127])


def patch(m, x, y, w, d, paint, z=G + 0.03, gloss=0):
    """Something flat on the ground: a path, a lawn, a pool."""
    lid(m, rect(w, d, x, y), z, paint, gloss)


def pitched(m, x, y, w, d, z0, z1, rise, wall, roof, hip=0, over=0.16, across=False):
    """A house: pictured walls under a tiled roof. The ridge runs along x, or along y when `across`. `hip` draws the ends of
    the ridge in."""
    plan = rect(w, d, x, y)
    for k, a, b, out in sides(plan):
        front = out[1] > 0.5
        side = min(1, math.dist(a, b) / 4)
        v = min(1, (z1 - z0) / 2)
        u = (0, side) if front else (0.02, 0.02 + side * 0.98)
        m.face([(*a, z0), (*b, z0), (*b, z1), (*a, z1)], (*out, 0),
               [uv(m, f'{wall}-front' if front else f'{wall}-side', *q) for q in ((u[0], 1), (u[1], 1), (u[1], 1 - v), (u[0], 1 - v))])
    turn = (lambda p, q, h: (x + q, y + p, h)) if across else (lambda p, q, h: (x + p, y + q, h))
    along, deep = (d, w) if across else (w, d)
    a, b, low = along / 2 + over, deep / 2 + over, z1 - 0.08
    slope = rise / b
    for s in (-1, 1):
        n = turn(0, s, 0)
        m.face([turn(-a, s * b, low), turn(a, s * b, low), turn(a - hip, 0, z1 + rise), turn(hip - a, 0, z1 + rise)],
               (n[0] - x, n[1] - y, 1 / max(slope, 0.2)), [uv(m, roof, *q) for q in SQUARE])
        n = turn(s, 0, 0)
        if hip:
            m.face([turn(s * a, -b, low), turn(s * a, b, low), turn(s * (a - hip), 0, z1 + rise)], (n[0] - x, n[1] - y, hip / rise),
                   [uv(m, roof, *q) for q in ((0, 1), (0.7, 1), (0.35, 0))])
        else:
            m.face([turn(s * (a - over), -b, low), turn(s * (a - over), b, low), turn(s * (a - over), 0, z1 + rise)],
                   (n[0] - x, n[1] - y, 0),
                   [uv(m, wall, *q) for q in ((0, 1), (1, 1), (0.5, 0))])


def garage(m, x, y, w, d, tall, roof='felt', trim='white', open_=()):
    """A flat garage: its door faces the street."""
    for k, a, b, out in sides(rect(w, d, x, y)):
        if k in open_:
            continue
        paint = 'garage' if out[1] > 0.5 else trim
        m.face([(*a, G), (*b, G), (*b, G + tall), (*a, G + tall)], (*out, 0), [uv(m, paint, *q) for q in SQUARE])
    lid(m, rect(w, d, x, y), G + tall, roof)


def slant(m, plan, z, low, high, skin, roof):
    """A top cut at a slant: `low` at the front, `high` at the back."""
    tile, first, gloss = SKINS[skin]
    tall = [high, high, low, low]
    for k, a, b, out in sides(plan):
        i, j = tall[k], tall[(k + 1) % 4]
        bays = min(8, round(math.dist(a, b) / BAY)) / CELLS
        m.face([(*a, z), (*b, z), (*b, z + j), (*a, z + i)], (*out, 0),
               [m.sheet.uv(tile, first / CELLS + u * bays, 1 - h / FLOOR / CELLS) for u, h in ((0, 0), (1, 0), (1, j), (0, i))], gloss)
    P = np.array(plan)
    deep = np.ptp(P[:, 1])
    m.face([(*p, z + h) for p, h in zip(plan, tall)], (0, high - low, deep),
           [uv(m, roof, *q) for q in ((0, 0), (1, 0), (1, 1), (0, 1))], 70)


def rib(m, a, b, z0, z1, wide, paint='steel'):
    """A square post that leans from `a` on the ground to `b` at its top."""
    for k, p, q, out in sides(rect(wide, wide)):
        m.face([(a[0] + p[0], a[1] + p[1], z0), (a[0] + q[0], a[1] + q[1], z0),
                (b[0] + q[0], b[1] + q[1], z1), (b[0] + p[0], b[1] + p[1], z1)],
               (*out, 0.03), [uv(m, paint, *c) for c in SQUARE], 70)
    lid(m, rect(wide, wide, *b), z1, paint)


# ---- Houses, a quarter of a block each ----

def brick_house(m, dice):
    m.ground(QUARTER, 'lawn')
    pitched(m, -0.55, -0.15, 2.9, 2.6, G, G + 2.1, 0.95, 'brick', 'tiles')
    garage(m, 1.55, 0.05, 1.3, 2.1, 1.1, open_=[0, 3] if m.far else [3])
    if not m.far:
        patch(m, 1.55, 1.42, 1.1, 0.6, 'path')
        patch(m, -0.45, 1.42, 0.45, 0.6, 'path')
        block(m, rect(0.42, 0.42, -1.45, -0.55), G + 2.4, G + 3.25, 'brick', 'dark')
        tree(m, -1.95, 1.3, 0.38, n=4)


def cream_house(m, dice):
    m.ground(QUARTER, 'lawn')
    pitched(m, 0.45, -0.2, 3.3, 2.5, G, G + 2.1, 0.95, 'cream', 'slates', 0.95)
    if m.far:
        return
    patch(m, 0.5, 1.4, 0.45, 0.65, 'path')
    block(m, rect(1.1, 0.5, 0.55, 1.2), G + 1.0, G + 1.12, 'white', 'white')
    patch(m, -1.75, 0.2, 0.75, 1.9, 'path')
    patch(m, -1.75, 0.2, 0.55, 1.6, 'water', G + 0.05, 110)
    tree(m, -1.85, -1.2, 0.42, n=4)


def board_house(m, dice):
    m.ground(QUARTER, 'lawn')
    pitched(m, 0.55, -0.35, 3.1, 2.3, G, G + 2.05, 0.8, 'board', 'shingle')
    if m.far:
        block(m, rect(1.7, 2.8, -1.15, 0), G, G + 1.8, 'board', 'shingle', open_=[0, 1])
        return
    pitched(m, -1.15, 0.0, 1.7, 2.8, G, G + 1.35, 0.85, 'board', 'shingle', across=True)
    patch(m, 0.9, 1.25, 0.45, 0.9, 'path')
    tree(m, 1.8, 1.2, 0.42, n=4)


def long_house(m, dice):
    """A low, wide house of the 1950s with a broad chimney."""
    m.ground(QUARTER, 'lawn')
    pitched(m, 0, -0.1, 4.0, 2.7, G, G + 1.35, 1.25, 'brick', 'slates', 1.1)
    if m.far:
        return
    block(m, rect(0.5, 0.9, 1.25, 0.05), G + 1.4, G + 2.75, 'stone', 'dark')
    patch(m, -1.35, 1.47, 1.1, 0.5, 'path')
    patch(m, 0.45, 1.47, 0.4, 0.5, 'path')
    tree(m, 1.75, 1.35, 0.34, n=4)


def flat_house(m, dice):
    """A new house: two plain white blocks, one across the other, with solar panels."""
    m.ground(QUARTER, 'lawn')
    garage(m, -0.1, -0.3, 3.9, 2.3, 1.2, 'gravel', 'wood', [2] if m.far else [])
    block(m, rect(2.7, 2.7, 0.55, 0), G + 1.2, G + 2.6, 'white', 'felt')
    for side, face in ((1.36, 1), (-1.36, -1))[:1 if m.far else 2]:
        a, b, y = -0.55, 1.65, side
        m.face([(a, y, G + 1.5), (b, y, G + 1.5), (b, y, G + 2.35), (a, y, G + 2.35)], (0, face, 0),
               [uv(m, 'lobby', *q) for q in ((0, 1), (0.375, 1), (0.375, 0), (0, 0))], 90)
    if m.far:
        return
    m.face([(-0.4, -0.9, G + 2.68), (1.5, -0.9, G + 2.68), (1.5, 0.3, G + 3.0), (-0.4, 0.3, G + 3.0)], (0, -0.3, 1),
           [uv(m, 'solar', *q) for q in SQUARE], 80)
    patch(m, -1.3, 1.3, 1.7, 0.6, 'path')
    tree(m, -1.9, -1.35, 0.34, n=4)


def pair_house(m, dice):
    """Two homes under one roof."""
    m.ground(QUARTER, 'lawn')
    pitched(m, 0, -0.25, 4.0, 2.4, G, G + 2.1, 0.9, 'cream', 'tiles')
    if m.far:
        return
    block(m, rect(0.4, 0.6, 0, -0.25), G + 2.6, G + 3.3, 'brick', 'dark')
    for x in (-1.1, 1.1):
        patch(m, x * 0.5, 1.35, 0.4, 0.75, 'path')
    tree(m, 1.95, 1.35, 0.34, n=4)


def gable_house(m, dice):
    """Its gable faces the street, under a metal roof, with a glass porch at the side."""
    m.ground(QUARTER, 'lawn')
    pitched(m, -0.5, -0.05, 2.6, 3.0, G, G + 2.1, 1.05, 'board', 'seams', across=True)
    block(m, rect(1.4, 1.9, 1.45, -0.3), G, G + 1.15, 'lobby', 'felt', 60, open_=[0, 3] if m.far else [3])
    if m.far:
        return
    patch(m, 1.4, 1.2, 1.6, 0.9, 'path')
    tree(m, -2.05, 1.25, 0.32, n=4)


def row_house(m, dice):
    """Three narrow brick homes in a row, each with its own small gable."""
    m.ground(QUARTER, 'lawn')
    pitched(m, 0, -0.3, 4.4, 2.3, G, G + 2.1, 0.8, 'brick', 'shingle', over=0.08)
    if m.far:
        return
    for x in (-1.45, 0, 1.45):
        block(m, rect(0.6, 0.45, x + 0.3, 1.05), G, G + 1.1, 'wood', 'slates', open_=[0])
    patch(m, 0, 1.5, 4.2, 0.35, 'path')
    block(m, rect(0.35, 0.6, 0.72, -0.3), G + 2.5, G + 3.2, 'brick', 'dark')


def orchard(m, dice):
    m.ground(QUARTER, 'lawn')
    for x, y, r in ((-1.6, -0.9, 0.62), (0.1, -1.0, 0.5), (1.6, -0.7, 0.66), (-1.2, 0.95, 0.46))[:2 if m.far else 2]:
        tree(m, x, y, r)
    patch(m, 0.6, 0.7, 2.4, 0.9, 'path')


def allotment(m, dice):
    """Vegetable beds and a shed."""
    m.ground(QUARTER, 'lawn')
    patch(m, -0.5, 0.1, 3.2, 2.5, 'path')
    for k in range(0, 3, 2 if m.far else 1):
        patch(m, -1.5 + k, 0.1, 0.7, 2.2, 'leaf', G + 0.08)
    block(m, rect(0.95, 1.2, 1.75, -0.9), G, G + 1.0, 'wood', 'seams')
    if not m.far:
        tree(m, 1.7, 0.8, 0.55)


def pool_garden(m, dice):
    """A public pool with its changing rooms."""
    m.ground(QUARTER, 'lawn')
    patch(m, -0.3, 0.1, 3.6, 2.7, 'path')
    patch(m, -0.4, 0.3, 2.6, 1.4, 'water', G + 0.05, 110)
    block(m, rect(0.9, 2.4, 1.85, 0), G, G + 0.95, 'white', 'seams')
    if not m.far:
        tree(m, -1.9, -1.2, 0.45, n=4)


# ---- Flats and offices, half a block each ----

def mid_flats(m, dice):
    """Four storeys of brick flats."""
    m.ground(HALF, 'lawn')
    patch(m, 0, 3.0, 1.2, 0.8, 'path')
    plan = rect(3.9, 5.4)
    z = shaft(m, plan, G, 4, 'flats', rim='stone')
    penthouse(m, -0.6, -0.9, z, 1.3, 1.5, 0.8, 'brick')
    block(m, rect(1.3, 0.5, 0, 2.9), G + 1.0, G + 1.15, 'white', 'white')
    unit(m, 1.0, 1.4, z, 0.7, 0.7, 0.4)
    if not m.far:
        for x in (-1.9, 1.9):
            tree(m, x, 3.05, 0.4)


def mid_clinic(m, dice):
    """Offices over shops, with the top floor set back and panels on its roof."""
    m.ground(HALF, 'pave')
    z = street(m, rect(4.0, 6.0), 'shops')
    z = shaft(m, rect(4.1, 6.1), z, 3, 'ribbon', rim='white')
    z = shaft(m, rect(2.9, 4.2, 0, -0.5), z, 1, 'pale', roof='felt', rim=None)
    if not m.far:
        for y in (-1.7, -0.6, 0.5):
            m.face([(-1.1, y - 0.4, z + 0.05), (1.1, y - 0.4, z + 0.05), (1.1, y + 0.4, z + 0.35), (-1.1, y + 0.4, z + 0.35)], (0, -0.4, 1),
                   [uv(m, 'solar', *q) for q in ((0, 0.5), (1, 0.5), (1, 0), (0, 0))], 80)


def mid_terrace(m, dice):
    """Pale flats with deep balconies, in two parts of different height."""
    m.ground(HALF, 'pave')
    z = shaft(m, rect(4.0, 3.2, 0, -1.4), G, 6, 'terrace', roof='felt', rim='white')
    penthouse(m, 0.6, -1.6, z, 1.5, 1.2, 0.9, 'cream')
    low = shaft(m, rect(3.6, 2.6, 0, 1.5), G, 5, 'terrace', open_=[0], rim='white')
    balconies(m, 0, 2.8, 2.2, 0.45, G + FLOOR, 4, 'steel')
    unit(m, -0.9, 1.6, low, 0.8, 0.8, 0.45)


def mid_office(m, dice):
    """Eight storeys of stone and glass over an open ground floor."""
    m.ground(HALF, 'pave')
    z = street(m, rect(3.6, 5.4))
    plan = rect(4.2, 6.0)
    top = shaft(m, plan, z, 6, 'grid', rim='stone')
    fins(m, plan, z, top, 'stone', 3, 0.12, 0.2, (0, 2))
    penthouse(m, 0, -0.7, top, 2.4, 2.4)
    unit(m, -0.8, 1.6, top)
    unit(m, 0.5, 1.6, top)


def mid_hotel(m, dice):
    """A brick hotel over shops, with two glass floors on top."""
    m.ground(HALF, 'pave')
    z = street(m, rect(4.1, 6.1), 'shops')
    z = shaft(m, rect(4.2, 6.2), z, 7, 'flats', rim='stone')
    z = shaft(m, rect(3.2, 4.8, 0, -0.4), z, 2, 'pale', roof='felt')
    penthouse(m, 0.5, -1.4, z, 1.5, 1.6, 0.9)
    unit(m, -0.8, 0.8, z)


def mid_slab(m, dice):
    """A bare concrete slab with its lifts in a tower at one end."""
    m.ground(HALF, 'pave')
    z = street(m, rect(3.0, 4.8, 0, 0.5))
    plan = rect(3.4, 5.2, 0, 0.6)
    top = shaft(m, plan, z, 11, 'raw', roof='felt', rim='concrete')
    block(m, rect(2.3, 1.4, 0, -2.6), G, top + 1.3, 'concrete', 'gravel', open_=[2])
    unit(m, -0.7, 0.2, top)
    unit(m, 0.6, 0.2, top)
    unit(m, 0.0, 1.9, top, 1.6, 0.9)
    if not m.far:
        for n in (0, 5, 10):
            block(m, rect(3.7, 5.5, 0, 0.6), z + n * FLOOR, z + n * FLOOR + 0.1, 'concrete', 'concrete')


def mid_market(m, dice):
    """A market hall under a curved metal roof, with brick offices behind."""
    m.ground(HALF, 'pave')
    hall = rect(4.2, 3.2, 0, 1.4)
    street(m, hall, 'shops', tall=2.2)
    vault(m, 0, 1.4, 4.2, 3.2, G + 2.2, 1.4, 'lobby', 'seams')
    z = shaft(m, rect(4.2, 2.8, 0, -1.7), G, 5, 'flats', roof='felt', rim='stone')
    penthouse(m, -0.8, -1.7, z, 1.4, 1.4, 0.8)


def half_bronze(m, dice):
    """Brown steel and smoked glass with cut corners and a white lantern on its roof."""
    m.ground(HALF, 'pave')
    z = G if m.far else street(m, rect(3.4, 5.2))
    plan = rect(4.2, 6.0) if m.far else rect(4.2, 6.0, cut=0.8)
    top = shaft(m, plan, z, 16, 'smoke', rim='stone')
    penthouse(m, 0, -0.4, top, 2.2, 3.0, 1.4, 'lobby', 'seams')


def half_grown(m, dice):
    """Twelve old stone storeys that carry a newer glass tower."""
    m.ground(HALF, 'pave')
    z = street(m, rect(4.2, 6.2), 'shops')
    a = shaft(m, rect(4.3, 6.3), z, 10, 'grid', rim='stone')
    b = shaft(m, rect(3.2, 4.4, 0.2, -0.5), a, 16, 'blue', roof='felt')
    fins(m, rect(3.2, 4.4, 0.2, -0.5), a, b, 'white', 2, 0.12, 0.12)
    unit(m, -0.6, 2.4, a)
    unit(m, 0.6, 2.4, a)
    penthouse(m, 0.2, -0.7, b, 1.8, 2.0, 1.0)


def half_offset(m, dice):
    """Two dark blue slabs that slip past each other."""
    m.ground(HALF, 'pave')
    z = street(m, rect(3.7, 5.9), roof='gravel')
    a, b = rect(2.0, 5.2, -1.0, -0.5), rect(2.0, 5.2, 1.0, 0.5)
    high, low = shaft(m, a, z, 15, 'navy', roof='felt'), shaft(m, b, z, 12, 'pale')
    fins(m, a, z, high, 'steel', 1, 0.14, 0.3, (0, 2))
    penthouse(m, -1.0, -0.9, high, 1.2, 2.4, 0.9)
    unit(m, 1.0, 0.0, low)
    unit(m, 1.0, 1.4, low)


def half_stone(m, dice):
    """A pale stone shaft with ribs from the street to its crown."""
    m.ground(HALF, 'pave')
    z = street(m, rect(3.8, 5.6))
    plan = rect(3.8, 5.6)
    top = shaft(m, plan, z, 18, 'strips', rim=None)
    fins(m, plan, z, top + 0.9, 'stone', 3, 0.2, 0.3, (0, 2))
    if m.far:
        block(m, grown(plan, 0.1), top, top + 0.9, 'stone', 'gravel')
    else:
        edge(m, plan, top, 'stone', 0.7, 0.2)
        penthouse(m, 0, 0, top, 2.0, 3.0, 0.9)


def half_white(m, dice):
    """White floors with a deep notch up the front and a dark top."""
    m.ground(HALF, 'pave')
    z = G if m.far else street(m, rect(3.8, 5.8))
    back = shaft(m, rect(4.1, 4.4, 0, -0.8), z, 21, 'ribbon', roof='felt', rim='white')
    for s, storeys in ((-1, 19), (1, 15)):
        shaft(m, rect(1.5, 1.7, s * 1.3, 2.2), z, storeys, 'ribbon', open_=[0], rim='white')
    penthouse(m, 0, -0.9, back, 2.6, 2.4, 1.0, 'dark')


def half_taper(m, dice):
    """Blue glass that narrows, with cut corners."""
    m.ground(HALF, 'pave')
    z = street(m, rect(3.9, 5.7, cut=0.7) if not m.far else rect(3.9, 5.7), tall=1.8)
    big, small = (rect(4.2, 6.0, cut=0.75), rect(3.0, 4.4, cut=0.55)) if not m.far else (rect(4.0, 5.8), rect(2.8, 4.2))
    top = shaft(m, big, z, 22, 'blue', small, roof='felt', rim='steel')
    penthouse(m, 0, 0, top, 1.6, 2.4, 1.3, 'steel')
    unit(m, 0, 1.6, top, 0.8, 0.6)


def half_round(m, dice):
    """An oval tower with a pale band at each floor."""
    m.ground(HALF, 'pave')
    if not m.far:
        street(m, oval(m, 3.6, 5.0, 10), tall=1.6)
    plan = oval(m, 4.2, 5.9, 12)
    top = shaft(m, plan, G + 1.6, 27, 'pale', smooth=True, rim=None)
    block(m, oval(m, 3.2, 4.6, 10), top, top + 1.1, 'steel', 'felt', 40)
    unit(m, 0, 0.6, top + 1.1, 1.0, 1.0)


def half_steps(m, dice):
    """Three glass and steel blocks, each taller than the last."""
    m.ground(HALF, 'pave')
    z = G if m.far else street(m, rect(4.1, 6.1))
    a = shaft(m, rect(4.2, 2.0, 0, 2.1), z, 21, 'navy', open_=[0], roof='felt')
    b = shaft(m, rect(4.2, 2.2, 0, 0.0), z, 28, 'blue', open_=[0])
    c = shaft(m, rect(3.6, 1.9, 0, -2.05), z, 32, 'navy', roof='felt')
    unit(m, -0.8, 2.1, a)
    unit(m, 0.7, 0, b)
    if not m.far:
        penthouse(m, 0, -2.1, c, 2.0, 1.0, 0.8, 'steel')
        mast(m, 1.0, -2.1, c, 3.2)


# ---- Towers, a whole block each ----

def tower_court(m, dice):
    """Broad offices round a court that opens to the street."""
    m.ground(FULL, 'pave')
    z = street(m, rect(8.6, 3.0, 0, -1.6))
    top = shaft(m, rect(8.8, 3.1, 0, -1.6), z, 12, 'ribbon', roof='gravel', rim='white')
    for s, storeys, skin in ((-1, 9, 'grid'), (1, 7, 'grid')):
        low = street(m, rect(2.7, 3.2, s * 3.0, 1.5))
        roof = shaft(m, rect(2.8, 3.2, s * 3.0, 1.55), low, storeys, skin, open_=[0], rim='stone')
        unit(m, s * 3.0, 1.2, roof)
        unit(m, s * 3.0, 2.3, roof, 0.7, 0.7)
    penthouse(m, 0.8, -1.7, top, 3.4, 1.7)
    unit(m, -2.4, -1.6, top)
    unit(m, -3.5, -1.6, top)
    patch(m, 0, 1.7, 2.6, 2.6, 'lawn')
    for x, y in ((-0.6, 1.2), (0.7, 2.2), (0.5, 0.9))[:1 if m.far else 3]:
        tree(m, x, y, 0.5)


def tower_slab(m, dice):
    """A thin slab of steel and dark glass that stands on a low hall."""
    m.ground(FULL, 'pave')
    z = street(m, rect(8.6, 6.0))
    z = shaft(m, rect(8.8, 6.2), z, 1, 'raw', roof='gravel', rim='concrete')
    plan = rect(7.4, 3.0, 0.2, -0.9)
    top = shaft(m, plan, z, 18, 'smoke', roof='felt', rim='dark')
    fins(m, plan, z, top, 'dark', 7, 0.14, 0.12, (0, 2))
    block(m, rect(0.9, 2.0, -3.9, -0.9), z, top + 1.2, 'concrete', 'concrete', open_=[1])
    penthouse(m, 0.6, -0.9, top, 4.0, 1.6)
    for x in (-3.0, -1.6):
        unit(m, x, -0.9, top)
    if not m.far:
        for x in (-2.6, 0.0, 2.6):
            tree(m, x, 1.8, 0.42, z)


def tower_round(m, dice):
    """A round tower of blue glass with a stone stair shaft down its back."""
    m.ground(FULL, 'pave')
    patch(m, 3.6, 2.4, 1.6, 1.4, 'lawn')
    patch(m, -3.6, 2.4, 1.6, 1.4, 'lawn')
    street(m, oval(m, 5.4, 5.4, 12), tall=2.0)
    top = shaft(m, oval(m, 6.2, 6.2, 18), G + 2.0, 27, 'blue', smooth=True, rim=None)
    block(m, rect(2.2, 1.3, 0, -2.7), G, top + 1.4, 'stone', 'gravel')
    block(m, oval(m, 4.8, 4.8, 12), top, top + 1.0, 'white', 'gravel', 30)
    unit(m, -0.8, 0.5, top + 1.0)
    unit(m, 0.6, 0.6, top + 1.0)
    if not m.far:
        for x in (-3.8, 3.8):
            for y in (2.0, 2.9):
                tree(m, x, y, 0.42)


def tower_steps(m, dice):
    """Pale glass with white ribs, in three steps up to a dark glass top."""
    m.ground(FULL, 'pave')
    z = street(m, rect(7.8, 6.0), tall=1.8)
    low, mid, high = rect(7.9, 6.1), rect(6.2, 5.2, -0.5, -0.2), rect(4.4, 4.2, -0.9, -0.3)
    a = shaft(m, low, z, 16, 'pale', rim='white')
    b = shaft(m, mid, a, 12, 'pale', rim='white')
    c = shaft(m, high, b, 8, 'navy', roof='felt')
    fins(m, low, z, a + 0.3, 'white', 4, 0.16, 0.2, (0, 2))
    fins(m, mid, a, b + 0.3, 'white', 3, 0.16, 0.2, (0, 2))
    penthouse(m, -0.9, -0.3, c, 2.4, 2.2, 1.2)
    unit(m, 3.0, 0.8, a, 1.0, 1.0)
    unit(m, 3.0, -0.8, a, 1.0, 1.0)


def tower_twins(m, dice):
    """Two pale towers of flats on a shared floor of shops, with a roof garden between them."""
    m.ground(FULL, 'pave')
    z = street(m, rect(8.8, 6.2), 'shops')
    z = shaft(m, rect(9.0, 6.4), z, 1, 'raw', rim='concrete')
    for s, storeys in ((-1, 22), (1, 17)):
        top = shaft(m, rect(3.0, 4.6, s * 2.6, -s * 0.5), z, storeys, 'terrace', roof='felt', rim='white')
        penthouse(m, s * 2.6, -s * 0.5 - 0.6, top, 1.6, 1.8, 0.9, 'cream')
        unit(m, s * 2.6, 1.0 - s * 0.5, top)
        for x in (-1, 1):  # a white stair shaft up both sides
            block(m, rect(0.24, 1.5, s * 2.6 + x * 1.5, -s * 0.5), z, top + 0.7, 'white', 'white')
    lid(m, rect(1.6, 5.2), z + 0.04, 'lawn')
    if not m.far:
        for y in (-1.7, 0, 1.7):
            tree(m, 0, y, 0.45, z)


def tower_white(m, dice):
    """Two white slabs of unequal height that slip past a blue glass core."""
    m.ground(FULL, 'pave')
    z = street(m, rect(8.0, 5.8), tall=1.8, roof='gravel')
    core = shaft(m, rect(1.4, 4.4), z, 39, 'blue', roof='felt', rim=None)
    for s, storeys in ((-1, 41), (1, 34)):
        plan = rect(2.9, 5.2, s * 2.0, s * 0.45)
        top = shaft(m, plan, z, storeys, 'ribbon', roof='felt', rim='white')
        penthouse(m, s * 2.0, s * 0.45 - 0.7, top, 1.7, 2.2, 1.1, 'white')
        unit(m, s * 2.0, s * 0.45 + 1.4, top, 1.0, 1.0)
    if not m.far:
        mast(m, 0, 0, core, 4.6, 0.12)


def tower_cross(m, dice):
    """Warm stone on the plan of a thick plus sign, with a set-back glass top."""
    m.ground(FULL, 'pave')
    z = street(m, rect(7.4, 5.8), 'shops', tall=1.8, roof='gravel')
    wide, deep = rect(7.0, 3.6), rect(4.2, 5.9)
    a = shaft(m, wide, z, 34, 'grid', rim='stone')
    b = shaft(m, deep, z, 38, 'strips', rim='stone')
    c = shaft(m, rect(3.4, 4.0), b, 4, 'pale', roof='felt', rim='white')
    penthouse(m, 0, -0.4, c, 1.8, 2.0, 0.9)
    for x in (-2.8, 2.8):
        unit(m, x, 0, a, 0.8, 1.6)


def tower_wedge(m, dice):
    """Dark blue glass that narrows on two sides under a roof cut at a slant."""
    m.ground(FULL, 'pave')
    z = street(m, rect(7.0, 5.6), tall=2.0)
    big, small = rect(7.2, 5.8), rect(5.0, 4.4)
    top = shaft(m, big, z, 38, 'navy', small, roof=None)
    slant(m, small, top, 0.4, 4.2, 'navy', 'seams')
    fins(m, small, top, top + 0.4, 'steel', 5, 0.1, 0.1, (2,))
    for s in (-1, 1):  # bright steel edges up to the slant
        for q in (-1, 1):
            rib(m, (s * 3.6, q * 2.9), (s * 2.5, q * 2.2), z, top + (0.4 if q > 0 else 4.2), 0.3)
    block(m, rect(8.4, 1.6, 0, 2.4), G, G + 1.3, 'lobby', 'gravel', 60)


# ---- The one landmark of a city, by its size ----

def peak_0(m, dice):
    """A town hall of the 1950s: a stone office wing, a glass hall and a plain tower."""
    m.ground(FULL, 'pave')
    z = shaft(m, rect(6.4, 3.0, 1.0, -1.4), G, 5, 'grid', rim='stone')
    penthouse(m, 1.8, -1.5, z, 2.0, 1.4, 0.7)
    unit(m, -0.2, -1.4, z)
    plan = rect(2.2, 2.2, -3.2, -1.2)
    block(m, plan, G, 8.6, 'stone', 'gravel')
    fins(m, plan, G + 1.6, 8.0, 'dark', 3, 0.05, 0.22)
    block(m, rect(2.7, 2.7, -3.2, -1.2), 8.6, 8.9, 'white', 'seams')
    mast(m, -3.2, -1.2, 8.9, 1.1, 0.09)
    hall = rect(4.4, 2.4, 1.2, 1.3)
    street(m, hall, tall=2.0)
    block(m, rect(4.9, 2.9, 1.2, 1.3), G + 2.0, G + 2.3, 'white', 'seams')
    patch(m, -2.9, 2.0, 2.8, 2.0, 'lawn')
    for x, y in ((-3.8, 1.7), (-2.1, 2.5), (4.2, 2.6))[:1 if m.far else 3]:
        tree(m, x, y, 0.5)


def peak_0b(m, dice):
    """A round white hotel above a wide glass hall."""
    m.ground(FULL, 'pave')
    street(m, rect(7.6, 5.2), tall=1.7)
    block(m, rect(8.0, 5.6), G + 1.7, G + 2.0, 'white', 'gravel')
    z = shaft(m, oval(m, 4.8, 4.8, 16, -0.8, -0.1), G + 2.0, 6, 'ribbon', smooth=True, rim=None)
    block(m, oval(m, 5.2, 5.2, 16, -0.8, -0.1), z, z + 0.25, 'white', 'seams')
    block(m, oval(m, 2.6, 2.6, 10, -0.8, -0.1), z + 0.25, z + 1.1, 'steel', 'felt', 40)
    unit(m, 3.0, -1.2, G + 2.0, 1.0, 1.0)
    unit(m, 3.0, 0.4, G + 2.0, 1.0, 1.0)
    if not m.far:
        for x in (-3.4, -1.7, 1.7, 3.4):
            tree(m, x, 3.05, 0.4)


def peak_0c(m, dice):
    """A brick office slab beside a station hall with a curved roof."""
    m.ground(FULL, 'pave')
    z = shaft(m, rect(2.6, 5.6, -3.1, -0.3), G, 8, 'flats', roof='felt', rim='stone')
    penthouse(m, -3.1, -1.2, z, 1.4, 1.8, 0.9, 'brick')
    unit(m, -3.1, 1.0, z)
    street(m, rect(5.8, 4.6, 1.5, -0.4), tall=1.9)
    vault(m, 1.5, -0.4, 6.0, 5.0, G + 1.9, 2.2, 'lobby', 'seams')
    block(m, rect(5.0, 0.8, 1.5, 2.4), G + 1.15, G + 1.3, 'white', 'white')
    for x in (0.2, 1.5, 2.8)[:0 if m.far else 3]:
        tree(m, x, 3.05, 0.36)


def peak_1(m, dice):
    """Two pale slabs held together by a dark core, over a hall."""
    m.ground(FULL, 'pave')
    z = street(m, rect(8.4, 5.8))
    z = shaft(m, rect(8.6, 6.0), z, 1, 'grid', rim='stone')
    a, b = rect(6.4, 1.9, -0.5, -1.4), rect(6.4, 1.9, 0.5, 0.9)
    high, low = shaft(m, a, z, 15, 'pale', roof='felt'), shaft(m, b, z, 12, 'pale', roof='gravel')
    core = shaft(m, rect(5.0, 0.6, 0, -0.25), z, 16, 'navy', roof='felt', rim=None, open_=[0])
    fins(m, a, z, high, 'white', 6, 0.12, 0.12, (0,))
    fins(m, b, z, low, 'white', 6, 0.12, 0.12, (2,))
    for p, top in ((a, high), (b, low)):
        for x in (p[0][0] + 0.05, p[1][0] - 0.05):
            block(m, rect(0.3, 2.2, x, middle(p)[1]), z, top + 0.6, 'stone', 'stone')
    penthouse(m, -0.8, -1.4, high, 2.8, 1.2, 0.8)
    unit(m, 1.4, -1.4, high)
    unit(m, -0.8, 0.9, low)
    unit(m, 0.6, 0.9, low)
    mast(m, 1.9, -0.25, core, 22 - core, 0.1)


def peak_1b(m, dice):
    """Blue glass under one slanted roof, on a stone base."""
    m.ground(FULL, 'pave')
    z = street(m, rect(8.4, 6.0), 'shops')
    z = shaft(m, rect(8.6, 6.2), z, 3, 'grid', rim='stone')
    plan = rect(6.0, 4.2, -0.6, -0.5)
    top = shaft(m, plan, z, 12, 'blue', roof=None)
    slant(m, plan, top, 0.3, 4.4, 'blue', 'seams')
    fins(m, plan, z, top + 0.3, 'white', 5, 0.14, 0.12, (2,))
    block(m, rect(1.2, 2.4, 3.0, -0.5), z, top - 1.0, 'stone', 'gravel', open_=[3])
    unit(m, 3.3, 2.0, z)
    unit(m, -2.4, 2.3, z, 1.4, 0.7)


def peak_1c(m, dice):
    """A round concrete tower that carries a glass ring at its top."""
    m.ground(FULL, 'pave')
    street(m, rect(8.0, 5.6), tall=1.8)
    block(m, rect(8.4, 6.0), G + 1.8, G + 2.2, 'concrete', 'gravel')
    core = oval(m, 4.6, 4.6, 14)
    z = shaft(m, core, G + 2.2, 13, 'raw', smooth=True, roof=None)
    wide = oval(m, 6.2, 6.2, 16)
    if not m.far:
        block(m, oval(m, 5.4, 5.4, 14), z, z + 0.3, 'white')
    block(m, wide, z + 0.3, z + 0.7, 'white')
    rows = shaft(m, wide, z + 0.7, 1, 'pale', smooth=True, roof=None)
    block(m, wide, rows, rows + 0.35, 'white', 'seams')
    top = penthouse(m, 0, 0, rows + 0.35, 2.2, 2.2, 1.3, 'concrete')
    mast(m, 0, 0, top, 2.6, 0.12)
    unit(m, -3.4, 1.9, G + 2.2, 1.0, 1.0)
    unit(m, 3.4, -1.9, G + 2.2, 1.0, 1.0)


def peak_2(m, dice):
    """Blue glass in three steps that turn round its middle, tied by steel at the corners."""
    m.ground(FULL, 'pave')
    street(m, rect(7.4, 5.8), tall=2.0)
    z, w, d = G + 2.0, 3.6, 2.9
    tops = []
    for (sx, sy), storeys, skin in (((1, 1), 19, 'pale'), ((-1, 1), 24, 'blue'), ((1, -1), 28, 'blue'), ((-1, -1), 32, 'navy')):
        plan = rect(w, d, sx * w / 2, sy * d / 2)
        top = shaft(m, plan, z, storeys, skin, roof='felt' if storeys % 2 else 'gravel')
        tops.append((top, sx * w / 2, sy * d / 2))
        fins(m, plan, z, top, 'steel', 3, 0.12, 0.12, [k for k, _, _, out in sides(plan) if out @ (sx, sy) > 0.5])
    for top, x, y in tops[:3]:
        unit(m, x - 0.7, y, top, 0.9, 0.9)
        unit(m, x + 0.6, y, top, 0.9, 0.9)
    top, x, y = tops[3]
    penthouse(m, x, y, top, 2.2, 1.7, 1.2, 'steel')
    mast(m, x, y, top + 1.2, 40 - top - 1.2, 0.14)
    if not m.far:
        for tx in (-4.2, 4.2):
            for ty in (-2.4, 0, 2.4):
                tree(m, tx, ty, 0.4)


def peak_2b(m, dice):
    """A warm stone tower with set-back shoulders and a pointed metal roof."""
    m.ground(FULL, 'pave')
    z = street(m, rect(8.2, 6.0), 'shops', tall=1.8)
    low, mid, high = rect(8.3, 6.1), rect(6.0, 5.4), rect(4.6, 4.6)
    a = shaft(m, low, z, 7, 'grid', rim='stone')
    b = shaft(m, mid, a, 13, 'strips', rim='stone')
    c = shaft(m, high, b, 7, 'strips', rim=None)
    fins(m, mid, a, b + 0.3, 'stone', 4, 0.16, 0.26)
    block(m, grown(high, 0.14), c, c + 0.5, 'stone', None)
    pyramid(m, grown(high, 0.14), c + 0.5, 5.6, 'seams')
    mast(m, 0, 0, c + 5.7, 2.0, 0.14, 'steel')
    for x in (-3.5, 3.5):
        unit(m, x, 0.8, a, 0.8, 1.2)
        unit(m, x, -1.0, a, 0.8, 1.2)


def peak_2c(m, dice):
    """Two round white towers of unequal height, back to back with a dark stair between them."""
    m.ground(FULL, 'pave')
    street(m, rect(8.6, 5.4), tall=1.8)
    z = shaft(m, rect(8.9, 5.7), G + 1.8, 1, 'grid', rim='stone')
    for x, storeys in ((-2.1, 32), (2.1, 26)):
        plan = oval(m, 4.0, 4.6, 14, x)
        top = shaft(m, plan, z, storeys, 'ribbon', smooth=True, rim=None)
        block(m, oval(m, 3.0, 3.4, 10, x), top, top + 1.0, 'white', 'felt', 40)
        unit(m, x, 0.3, top + 1.0, 1.0, 1.0)
        unit(m, x, -0.9, top + 1.0, 0.8, 0.8)
    block(m, rect(0.9, 2.2), z, z + 27.5 * FLOOR, 'dark', 'felt', 60)


def peak_3(m, dice):
    """The tallest: two leaning blades of glass, one longer than the other, with a dark seam between them, held to half
    their height by a stone-ribbed shaft."""
    m.ground(FULL, 'pave')
    street(m, rect(8.2, 6.0), tall=2.2, roof='gravel')
    z = G + 2.2
    low, high = rect(2.7, 5.4, -2.9, 0.2), rect(2.7, 5.4, 0.1, -0.2)
    low_top, high_top = rect(1.9, 3.6, -2.4, 0.2), rect(1.9, 3.6, -0.4, -0.2)
    a = shaft(m, low, z, 42, 'pale', low_top, roof=None)
    slant(m, low_top, a, 0.3, 3.0, 'pale', 'seams')
    b = shaft(m, high, z, 47, 'blue', high_top, roof=None)
    slant(m, high_top, b, 0.3, 3.6, 'blue', 'seams')
    seam = shaft(m, rect(1.0, 3.0, -1.4, 0), z, 45, 'navy', roof='felt', rim=None)
    held = rect(2.7, 5.2, 2.9, 0)
    c = shaft(m, held, z, 27, 'strips', rim='stone')
    fins(m, held, z, c + 0.3, 'stone', 3, 0.18, 0.26, (0, 1, 2))
    penthouse(m, 2.9, -0.6, c, 1.6, 2.0, 1.2, 'stone')
    unit(m, 2.9, 1.3, c, 1.1, 1.1)
    if not m.far:
        for q in (-1, 1):  # bright steel edges up the longer blade
            rib(m, (1.45, q * 2.7 - 0.2), (0.55, q * 1.8 - 0.2), z, b + (0.4 if q > 0 else 3.6), 0.24)
    mast(m, -1.4, -0.9, seam, 62 - seam, 0.22)


def peak_3b(m, dice):
    """Three round shafts of glass that climb round one another to a needle."""
    m.ground(FULL, 'pave')
    street(m, rect(8.2, 6.2), tall=2.2)
    block(m, rect(8.8, 6.6), G + 2.2, G + 2.6, 'white', 'gravel')
    z = G + 2.6
    for x, y, r, storeys, skin in ((1.9, 0.9, 1.9, 30, 'navy'), (-2.0, 0.7, 2.0, 39, 'pale'), (0.1, -0.9, 2.2, 49, 'blue')):
        top = shaft(m, oval(m, 2 * r, 2 * r, 14, x, y), z, storeys, skin, smooth=True, rim=None)
        cap = oval(m, 2 * r + 0.3, 2 * r + 0.3, 14, x, y)
        block(m, cap, top, top + 0.4, 'white', 'seams', 40)
        if storeys < 49:
            unit(m, x + 0.7 * (1 if x > 0 else -1), y + 0.5, top + 0.4, 0.9, 0.9)
    block(m, oval(m, 2.4, 2.4, 10, 0.1, -0.9), top + 0.4, top + 2.2, 'steel', 'felt', 60)
    mast(m, 0.1, -0.9, top + 2.2, 62 - top - 2.2, 0.26)


def peak_3c(m, dice):
    """Broad stone shoulders on both sides of a dark glass slab, with a lit glass room at the very top."""
    m.ground(FULL, 'pave')
    z = street(m, rect(8.8, 6.2), tall=2.0, roof='gravel')
    heart = rect(4.2, 4.6)
    b = shaft(m, heart, z, 46, 'navy', roof='gravel', rim='stone')
    for s, storeys in ((-1, 35), (1, 29)):
        plan = rect(2.3, 5.4, s * 3.2, 0)
        half = shaft(m, plan, z, storeys - 12, 'strips', rim='stone')
        near = rect(1.7, 4.2, s * 2.9, 0)
        top = shaft(m, near, half, 12, 'strips', rim='stone', open_=[1 if s < 0 else 3])
        fins(m, plan, z, half + 0.3, 'stone', 4, 0.16, 0.28, (1 if s > 0 else 3,))
        unit(m, s * 2.9, 0.9, top, 0.9, 0.9)
        unit(m, s * 2.9, -0.7, top, 0.9, 0.9)
    fins(m, heart, z, b + 0.3, 'white', 3, 0.14, 0.2, (0, 2))
    top = shaft(m, rect(2.8, 3.0), b, 4, 'pale', roof='seams', rim='white')
    for x in (-0.8, 0.8):
        mast(m, x, 0, top, 60.5 - top, 0.14)


# ---- Open ground ----

def park_pond(m, dice):
    m.ground(FULL, 'lawn')
    lid(m, oval(m, 4.6, 2.9, 14, 1.4, 0.4), G + 0.03, 'path')
    lid(m, oval(m, 4.1, 2.4, 14, 1.4, 0.4), G + 0.05, 'water', 110)
    patch(m, -2.0, 0, 0.5, 6.8, 'path')
    patch(m, 0, -2.2, 9.2, 0.45, 'path')
    for x, y, r in ((-3.7, -1.0, 0.85), (-3.4, 1.4, 0.75), (-3.9, 2.7, 0.55), (4.0, -1.1, 0.7), (-0.9, 2.6, 0.7),
                    (3.9, 2.6, 0.65), (0.4, -2.8, 0.45), (2.4, -2.9, 0.45), (-3.0, -2.9, 0.5),
                    (-1.1, -1.2, 0.5))[:4 if m.far else 10]:
        tree(m, x, y, r)


def park_square(m, dice):
    """A paved square with a fountain between lawns and rows of trees."""
    m.ground(FULL, 'path')
    for s in (-1, 1):
        patch(m, s * 3.1, 0, 2.7, 5.8, 'lawn')
        for y in (-2.1, -0.7, 0.7, 2.1)[::2 if m.far else 1]:
            tree(m, s * 3.2, y, 0.62)
    block(m, oval(m, 2.4, 2.4, 12), G, G + 0.3, 'stone', 'stone')
    lid(m, oval(m, 2.0, 2.0, 12), G + 0.32, 'water', 110)
    if not m.far:
        block(m, rect(0.5, 0.5), G + 0.3, G + 1.0, 'stone', 'stone')


def park_sport(m, dice):
    """A running track round a pitch, with a stand."""
    m.ground(FULL, 'lawn')
    lid(m, oval(m, 8.6, 5.0, 16, 0, 0.6), G + 0.03, 'track')
    lid(m, oval(m, 7.0, 3.5, 16, 0, 0.6), G + 0.05, 'lawn')
    for x in (-2.5, 0, 2.5):
        patch(m, x, 0.6, 0.07, 2.4, 'white', G + 0.07)
    block(m, rect(5.0, 1.0, 0, -2.6), G, G + 0.9, 'concrete', 'seams')
    for x in (-4.0, -3.3, 3.3, 4.0)[::3 if m.far else 1]:
        tree(m, x, -2.6, 0.55)


HALVES = dict(flats=mid_flats, clinic=mid_clinic, terrace=mid_terrace, office=mid_office, hotel=mid_hotel, market=mid_market,
              bronze=half_bronze, grown=half_grown, slab=mid_slab,
              offset=half_offset, stone=half_stone, white=half_white, taper=half_taper, round=half_round, steps=half_steps)
TOWERS = {'tower-court': tower_court, 'tower-slab': tower_slab, 'tower-round': tower_round,
          'tower-twins': tower_twins, 'tower-steps': tower_steps, 'tower-wedge': tower_wedge,
          'tower-white': tower_white, 'tower-cross': tower_cross}
PEAKS = {'0': peak_0, '0b': peak_0b, '0c': peak_0c, '1': peak_1, '1b': peak_1b, '1c': peak_1c,
         '2': peak_2, '2b': peak_2b, '2c': peak_2c, '3': peak_3, '3b': peak_3b, '3c': peak_3c}
HOUSES = {'house-brick': brick_house, 'house-cream': cream_house, 'house-board': board_house, 'house-long': long_house,
          'house-flat': flat_house, 'house-gable': gable_house, 'house-row': row_house, 'house-pair': pair_house}
LOTS = [
    *((f'peak-{name}', 'peak', FULL, make) for name, make in PEAKS.items()),
    *((name, 'block', FULL, make) for name, make in TOWERS.items()),
    *((f'half-{name}', 'block', HALF, make) for name, make in HALVES.items()),
    *((name, 'block', QUARTER, make) for name, make in HOUSES.items()),
    ('garden-trees', 'garden', QUARTER, orchard), ('garden-beds', 'garden', QUARTER, allotment),
    ('garden-pool', 'garden', QUARTER, pool_garden),
    ('park-pond', 'park', FULL, park_pond), ('park-square', 'park', FULL, park_square), ('park-sport', 'park', FULL, park_sport)]
