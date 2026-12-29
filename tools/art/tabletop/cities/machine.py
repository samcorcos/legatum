"""The Industrial and the Machine Age, about 1800 to 1914: sooty brick, slate roofs, terraced rows, mills and brick stacks.

The painted sheet has four tiles of facades, two kinds on each; one of `houses`, the fronts and backs of terraced houses; `street`,
ground floors; and `roofs`, slate, glass, setts and small things. The last three are drawn twice as fine as the facades."""
import math

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

from kit import BAY, CELLS, FLOOR, FULL, HALF, QUARTER, TILE

LOW = 92
# The paint is drawn at twice its size and made smaller at the end, for soft edges.
FINE = 2
rng = np.random.default_rng(18)

COLOURS = dict(
    leaves=(84, 96, 58), lawn=(104, 112, 70), copper=(98, 116, 102), coal=(44, 43, 44),
    iron=(82, 82, 84), lead=(122, 122, 122), stone=(158, 146, 126),
    red=(108, 74, 63), dark=(90, 69, 61), stock=(130, 113, 89), timber=(92, 74, 58),
    soot=(34, 31, 30), gravel=(124, 116, 104), rust=(110, 74, 58), slate=(99, 94, 90))




def aired(pixels):
    """The board's light makes dark paint darker still, so all of it is lifted, and greyed a little by the smoke."""
    p = 255 * (np.array(pixels, float) / 255) ** 0.8
    return p * 0.86 + p.mean(-1, keepdims=True) * 0.14


COLOURS = {name: tuple(int(c) for c in aired(colour)) for name, colour in COLOURS.items()}


# ---- Paint -----------------------------------------------------------------------------------------------------------------

def laid(wide, high, colour, course, length, uneven, joint):
    """Brick, ashlar, slate or setts in courses. `joint` is how dark the lines between are."""
    y, x = np.mgrid[:high, :wide]
    row = y // course
    piece = (x + row % 2 * (length // 2)) // length
    shade = 1 + rng.normal(0, uneven, (high // course + 1, wide // length + 2))[row, piece]
    shade[(y % course == course - 1) | ((x + row % 2 * (length // 2)) % length == 0)] *= joint
    tint = 1 + rng.normal(0, uneven / 9, (high // course + 1, wide // length + 2, 3))[row, piece]
    return Image.fromarray((np.array(colour, float) * shade[..., None] * tint).clip(0, 255).astype('u1'))


def field(wide, high, blur_x, blur_y):
    """Soft patches about 0, some `blur_x` by `blur_y` pixels large."""
    small = Image.fromarray(rng.normal(0, 1, (max(2, high // blur_y), max(2, wide // blur_x))).astype('f4'))
    n = np.array(small.resize((wide, high), Image.BICUBIC))
    return n / n.std()


def weathered(im, blotch=0.07, streak=0.06):
    """Soot in patches, and streaks the rain has drawn down the wall."""
    n = 1 + field(*im.size, 70, 60) * blotch + field(*im.size, 7, 150) * streak + rng.normal(0, 0.025, (im.height, im.width))
    return Image.fromarray((np.array(im, float) * n[..., None]).clip(0, 255).astype('u1'))


def shade(colour, by):
    return tuple(int(min(255, max(0, c * by))) for c in colour)


def window(d, x0, y0, x1, y1, bars=(2, 2), frame=(150, 142, 126), arch=False, lintel=None, sill=(140, 130, 114), lamp=0.02):
    """A sash window with its lintel and sill, and soot under the sill."""
    glass = np.array((50, 53, 57), float) * rng.uniform(0.75, 1.3)
    if rng.random() < lamp:
        glass = np.array((164, 134, 92), float) * rng.uniform(0.8, 1)
    glass, r = tuple(int(c) for c in glass), (x1 - x0) / 2
    if lintel:
        d.rectangle((x0 - 4, y0 - 7, x1 + 4, y0 - 1), fill=lintel)
    if arch:
        d.pieslice((x0 - 5, y0 - 5, x1 + 5, y0 + 2 * r + 5), 180, 360, fill=lintel or (108, 82, 70))
        d.pieslice((x0, y0, x1, y0 + 2 * r), 180, 360, fill=glass)
        d.rectangle((x0, y0 + r, x1, y1), fill=glass)
    else:
        d.rectangle((x0 - 2, y0 - 2, x1 + 2, y1), fill=frame)
        d.rectangle((x0, y0, x1, y1), fill=glass)
        d.polygon([(x0, y0), (x1, y0), (x0, y0 + (y1 - y0) * 0.55)], fill=shade(glass, 1.22))
        d.rectangle((x0, y0, x1, y0 + 2), fill=shade(glass, 0.55))
    top = y0 + (r * 0.25 if arch else 0)
    for k in range(1, bars[0]):
        x = x0 + (x1 - x0) * k / bars[0]
        d.line((x, top, x, y1), fill=frame, width=2)
    for k in range(1, bars[1]):
        y = y0 + (y1 - y0) * k / bars[1]
        d.line((x0, y, x1, y), fill=frame, width=2 if bars[1] > 2 else 3)
    if sill:
        d.rectangle((x0 - 4, y1 + 1, x1 + 4, y1 + 4), fill=sill)
        d.rectangle((x0 - 3, y1 + 5, x1 + 3, y1 + 9), fill=(74, 62, 56))


def facade(wall, sash, band=None, pier=None, crown=(142, 132, 114)):
    """Half a tile: eight storeys of sixteen windows, a cornice along the top. `band` is a string course: (colour, height,
    every how many storeys); `pier` an upright strip: (colour, width, every how many windows)."""
    c = TILE // CELLS * FINE
    im = wall(TILE * FINE, TILE * FINE // 2)
    d = ImageDraw.Draw(im)
    for x in range(0, 16, pier[2]) if pier else ():
        d.rectangle((x * c - pier[1] // 2, 0, x * c + pier[1] // 2, im.height), fill=pier[0])
        d.line((x * c + pier[1] // 2 + 1, 0, x * c + pier[1] // 2 + 1, im.height), fill=shade(pier[0], 0.6), width=2)
    for y in range(8):
        if band and y % band[2] == 0:
            d.rectangle((0, (y + 1) * c - band[1], im.width, (y + 1) * c - 1), fill=band[0])
            d.line((0, (y + 1) * c, im.width, (y + 1) * c), fill=shade(band[0], 0.55), width=2)
        for x in range(16):
            sash(d, x * c, y * c, x, y)
    d.rectangle((0, 0, im.width, 6), fill=crown)
    d.rectangle((0, 7, im.width, 10), fill=shade(crown, 0.5))
    return weathered(im)


def two(upper, lower):
    im = Image.new('RGB', (TILE * FINE, TILE * FINE))
    im.paste(upper, (0, 0))
    im.paste(lower, (0, im.height // 2))
    return im.resize((TILE, TILE), Image.LANCZOS)


def brick(colour):
    return lambda w, h: laid(w, h, colour, 5, 13, 0.085, 0.86)


def ashlar(colour):
    return lambda w, h: laid(w, h, colour, 16, 37, 0.035, 0.8)


def bricks():
    lintel = (150, 138, 118)
    red = facade(brick((126, 84, 69)), lambda d, x, y, i, j: window(d, x + 18, y + 18, x + 46, y + 52, lintel=lintel),
                 band=((140, 126, 106), 5, 3))
    stock = facade(brick((146, 127, 99)), lambda d, x, y, i, j: window(d, x + 17, y + 17, x + 45, y + 53, (2, 4), lintel=(126, 82, 66)),
                   band=((120, 80, 66), 6, 2), crown=(118, 104, 86))
    return two(red, stock)


def stones():
    office = facade(ashlar((164, 151, 129)), lambda d, x, y, i, j: window(d, x + 19, y + 16, x + 45, y + 53, frame=(120, 112, 100), lintel=(178, 166, 142)),
                    band=((180, 168, 144), 6, 1), crown=(176, 164, 140))

    def bay(d, x, y, i, j):
        window(d, x + 16, y + 14, x + 50, y + 50, (2, 3), frame=(112, 104, 94), arch=j % 3 == 1)
        d.rectangle((x + 14, y + 55, x + 52, y + 58), fill=(120, 110, 94))
    grand = facade(ashlar((152, 141, 122)), bay, pier=((176, 165, 143), 12, 1), crown=(178, 166, 144))
    return two(office, grand)


def mills():
    mill = facade(brick((112, 80, 68)), lambda d, x, y, i, j: window(d, x + 13, y + 17, x + 51, y + 54, (4, 4), frame=(128, 122, 112), lintel=(92, 66, 58)),
                  band=((130, 98, 80), 4, 1), pier=((100, 71, 61), 12, 2), crown=(108, 80, 68))

    def store(d, x, y, i, j):
        if i % 4 == 1:
            d.rectangle((x + 6, y + 9, x + 58, y + 62), fill=(74, 58, 48))
            for k in (0, 1):
                d.rectangle((x + 9 + 24 * k, y + 13, x + 30 + 24 * k, y + 61), fill=(98, 76, 60))
            d.line((x + 6, y + 62, x + 58, y + 62), fill=(52, 46, 44), width=4)
        else:
            window(d, x + 20, y + 20, x + 44, y + 48, (2, 3), frame=(104, 98, 90), arch=True, lintel=(118, 84, 70))
    warehouse = facade(brick((102, 78, 68)), store, band=((122, 92, 76), 4, 1), crown=(116, 88, 74))
    return two(mill, warehouse)


def shops():
    iron = (98, 98, 92)
    store = facade(ashlar((150, 140, 122)), lambda d, x, y, i, j: window(d, x + 7, y + 10, x + 57, y + 52, (3, 2), frame=iron, sill=None, lamp=0.03),
                   band=((166, 155, 134), 8, 1), pier=((172, 161, 140), 10, 3), crown=(170, 158, 136))

    def striped(w, h):
        im = laid(w, h, (118, 76, 63), 5, 13, 0.08, 0.86)
        d = ImageDraw.Draw(im)
        for y in range(0, h, 32):
            d.rectangle((0, y + 22, w, y + 25), fill=(148, 130, 106))
        return im
    hotel = facade(striped, lambda d, x, y, i, j: window(d, x + 19, y + 15, x + 47, y + 52, arch=j % 2 == 0, lintel=(156, 142, 120)),
                   band=((152, 138, 116), 6, 2), crown=(154, 140, 118))
    return two(store, hotel)


def houses():
    """Four kinds of house, two storeys each. The left half of a row is two fronts, the right half two backs."""
    c = TILE // 8 * FINE
    im = Image.new('RGB', (8 * c, 8 * c))
    kinds = [((128, 85, 70), (154, 142, 122)), ((146, 127, 100), (128, 84, 68)), ((103, 78, 68), (138, 126, 108)), ((164, 153, 130), (142, 130, 110))]
    doors = [(58, 66, 58), (84, 48, 42), (48, 54, 66), (66, 52, 42), (52, 50, 48), (70, 72, 62), (80, 58, 40), (50, 62, 64)]
    for k, (colour, trim) in enumerate(kinds):
        part = laid(8 * c, 2 * c, colour, 9, 24, *((0.02, 0.97) if k == 3 else (0.09, 0.84)))
        d = ImageDraw.Draw(part)
        for house in range(4):
            x, front = house * 2 * c, house < 2
            for i in (0, 1):
                wide = 25 if front else 19
                window(d, x + i * c + 64 - wide, 32, x + i * c + 64 + wide, 100, (2, 4 if front else 2), lintel=trim, sill=trim)
            if front:
                window(d, x + c + 30, c + 24, x + c + 98, c + 98, (4 if k % 2 else 3, 2), lintel=trim, sill=trim, lamp=0.12)
                d.rectangle((x + 34, c + 8, x + 92, 2 * c), fill=trim)
                d.rectangle((x + 41, c + 14, x + 85, c + 28), fill=(70, 72, 72))
                d.rectangle((x + 41, c + 32, x + 85, 2 * c), fill=doors[k * 2 + house])
                for u in (46, 66):
                    for v in (40, 78):
                        d.rectangle((x + u, c + v, x + u + 14, c + v + 28), outline=shade(doors[k * 2 + house], 0.6), width=2)
                d.rectangle((x + 30, 2 * c - 6, x + 96, 2 * c), fill=(142, 134, 118))
            else:
                window(d, x + 34, c + 30, x + 78, c + 90, lintel=trim, sill=trim)
                d.rectangle((x + c + 34, c + 28, x + c + 80, 2 * c), fill=(76, 66, 56))
            d.rectangle((x + 2 * c - 5, 0, x + 2 * c - 2, 2 * c), fill=(64, 60, 58))
        d.rectangle((0, c - 6, 4 * c, c - 1), fill=shade(trim, 0.92))
        d.rectangle((0, 0, 8 * c, 9), fill=shade(colour, 0.55))
        im.paste(weathered(part, 0.08, 0.07), (0, 2 * k * c))
    return im.resize((TILE, TILE), Image.LANCZOS)


FOOT = dict(shop=0, office=1, loading=2, mill=3, market=4, church=5, store=6, portal=7)


def street():
    """Ground floors, a row of eight bays each: see `FOOT`."""
    c = TILE // 8 * FINE
    im = Image.new('RGB', (8 * c, 8 * c))
    row = {}
    for name, colour, stone in (('shop', (110, 80, 68), 0), ('office', (150, 139, 119), 1), ('loading', (104, 79, 69), 0), ('mill', (112, 80, 68), 0),
                                ('market', (156, 143, 121), 1), ('church', (146, 136, 118), 1), ('store', (142, 133, 117), 1), ('portal', (164, 152, 130), 1)):
        row[name] = laid(8 * c, c, colour, *((26, 60, 0.035, 0.72) if stone else (9, 24, 0.09, 0.84)))
    fronts = [(56, 66, 58), (86, 50, 42), (54, 58, 70), (74, 60, 44)]
    for name, part in row.items():
        d = ImageDraw.Draw(part)
        for i in range(8):
            x = i * c
            if name == 'shop':
                paint = fronts[i // 2 % 4]
                d.rectangle((x, 6, x + c, c), fill=paint)
                d.rectangle((x, 10, x + c, 32), fill=shade(paint, 1.35))
                d.line((x, 34, x + c, 34), fill=shade(paint, 0.5), width=4)
                if i % 2:
                    d.rectangle((x + 28, 42, x + 74, c), fill=shade(paint, 0.55))
                    d.rectangle((x + 34, 48, x + 68, 92), fill=(64, 66, 66))
                    window(d, x + 84, 42, x + 120, 100, (1, 1), frame=paint, sill=None, lamp=0.2)
                else:
                    window(d, x + 10, 42, x + 118, 100, (3, 1), frame=shade(paint, 1.3), sill=None, lamp=0.2)
            elif name == 'office':
                if i % 4 == 2:
                    d.rectangle((x + 30, 14, x + 98, c), fill=(176, 164, 142))
                    d.rectangle((x + 40, 24, x + 88, c), fill=(62, 52, 44))
                    d.line((x + 64, 34, x + 64, c), fill=(40, 36, 32), width=3)
                else:
                    window(d, x + 34, 22, x + 94, 102, (2, 3), frame=(112, 104, 94), arch=True, lintel=(178, 166, 142), sill=(176, 164, 142))
            elif name == 'loading':
                if i % 3 == 1:
                    d.rectangle((x + 10, 16, x + 118, c), fill=(130, 98, 80))
                    d.rectangle((x + 18, 26, x + 110, c), fill=(86, 70, 56))
                    for k in range(24, 110, 11):
                        d.line((x + k, 28, x + k, c), fill=(66, 54, 44), width=2)
                    d.line((x + 64, 26, x + 64, c), fill=(40, 34, 30), width=5)
                else:
                    window(d, x + 40, 34, x + 88, 92, (3, 3), frame=(104, 98, 90), arch=True, lintel=(120, 86, 70))
            elif name == 'mill':
                window(d, x + 24, 16, x + 104, 104, (4, 5), frame=(122, 116, 106), arch=True, lintel=(134, 100, 82))
            elif name == 'market':
                window(d, x + 14, 10, x + 114, c, (5, 5), frame=(94, 100, 94), arch=True, lintel=(180, 167, 143), sill=None, lamp=0)
                if i % 3 == 1:
                    d.rectangle((x + 30, 60, x + 98, c), fill=(60, 52, 46))
            elif name == 'church':
                window(d, x + 38, 14, x + 90, 108, (2, 4), frame=(142, 132, 114), arch=True, lintel=(172, 161, 139), lamp=0)
                d.rectangle((x - 9, 12, x + 9, c), fill=(160, 149, 128))
                d.line((x + 11, 12, x + 11, c), fill=(86, 78, 68), width=4)
            elif name == 'store':
                d.rectangle((x, 8, x + c, 26), fill=(66, 62, 56))
                window(d, x + 10, 34, x + 118, 108, (2, 1), frame=(120, 104, 76), sill=None, lamp=0.15)
                d.rectangle((x - 6, 28, x + 6, c), fill=(170, 158, 136))
            else:
                d.rectangle((x + 20, 4, x + 108, c), fill=(78, 70, 62))
                if i % 4 in (1, 2):
                    d.rectangle((x + 34, 28, x + 94, c), fill=(62, 50, 42))
                    d.line((x + 64, 28, x + 64, c), fill=(34, 30, 28), width=4)
                else:
                    window(d, x + 40, 24, x + 88, 100, (2, 3), frame=(120, 112, 100))
        im.paste(weathered(part, 0.05, 0.05), (0, FOOT[name] * c))
    return im.resize((TILE, TILE), Image.LANCZOS)


# Places on the `roofs` tile, in pixels. The setts of the ground are its top left, where `Mesh.ground` looks for them.
AREAS = dict(glass=(184, 42, 344, 108), tin=(348, 42, 508, 108), lights=(184, 112, 344, 180), leads=(348, 112, 508, 180), slate=(4, 184, 508, 284),
             old=(4, 288, 250, 388), tiles=(258, 288, 508, 388), brick=(4, 392, 128, 508), dormer=(134, 392, 198, 452), clock=(204, 392, 268, 452), pots=(274, 392, 338, 452),
             louvre=(344, 392, 404, 452), stack=(410, 392, 508, 508), rose=(134, 456, 198, 508), heap=(204, 456, 268, 508), foliage=(274, 456, 338, 508), plates=(344, 456, 404, 508))


def roofs():
    s = FINE
    im = laid(TILE * s, TILE * s, (132, 124, 112), 8, 11, 0.08, 0.8)

    def put(name, part):
        im.paste(part.resize([(AREAS[name][k + 2] - AREAS[name][k] + 4) * s for k in (0, 1)], Image.LANCZOS), ((AREAS[name][0] - 2) * s, (AREAS[name][1] - 2) * s))

    def blank(name, colour):
        return Image.new('RGB', [(AREAS[name][k + 2] - AREAS[name][k] + 4) * s for k in (0, 1)], colour)
    im = weathered(im, 0.07, 0.0)
    for name, colour in (('slate', (98, 95, 92)), ('old', (117, 107, 96)), ('tiles', (124, 84, 68))):
        w, h = blank(name, 0).size
        part = laid(w, h, colour, 10, 14, 0.1, 0.72)
        d = ImageDraw.Draw(part)
        for _ in range(w // 40):  # slipped and mended slates
            x, y = rng.integers(w // 14) * 14, rng.integers(h // 10) * 10
            d.rectangle((x + 1, y, x + 12, y + 8), fill=shade(colour, rng.choice([0.62, 1.3])))
        d.rectangle((0, 0, w, 9), fill=shade(colour, 1.25))
        d.rectangle((0, 10, w, 12), fill=shade(colour, 0.6))
        d.rectangle((0, h - 8, w, h), fill=(58, 56, 56))
        put(name, weathered(part, 0.06, 0.05))
    part = blank('glass', (92, 104, 106))
    d = ImageDraw.Draw(part)
    for x in range(0, part.width, 16):
        for y in range(0, part.height, 34):
            d.rectangle((x, y, x + 15, y + 33), fill=shade((90, 102, 106), rng.uniform(0.72, 1.25)))
        d.line((x, 0, x, part.height), fill=(66, 66, 66), width=3)
    for y in range(0, part.height, 34):
        d.line((0, y, part.width, y), fill=(66, 66, 66), width=3)
    put('glass', weathered(part, 0.08, 0.1))
    part = blank('tin', (118, 104, 94))
    d = ImageDraw.Draw(part)
    for x in range(0, part.width, 40):
        for y in (0, part.height // 2):
            d.rectangle((x, y, x + 40, y + part.height // 2), fill=shade([(118, 108, 100), (122, 92, 74), (104, 102, 100)][rng.integers(3)], rng.uniform(0.9, 1.08)))
    for x in range(0, part.width, 6):
        d.line((x, 0, x, part.height), fill=(84, 76, 70), width=2)
    d.line((0, part.height // 2, part.width, part.height // 2), fill=(76, 68, 62), width=3)
    put('tin', weathered(part, 0.08, 0.1))
    part = laid(*blank('lights', 0).size, (101, 96, 92), 10, 14, 0.09, 0.74)
    d = ImageDraw.Draw(part)
    for x in range(20, part.width, 64):
        d.rectangle((x, 36, x + 36, 92), fill=(136, 134, 128))
        d.rectangle((x + 4, 40, x + 32, 88), fill=(84, 98, 104))
        d.line((x + 18, 40, x + 18, 88), fill=(136, 134, 128), width=3)
    put('lights', weathered(part))
    part = blank('leads', (108, 104, 99))
    d = ImageDraw.Draw(part)
    for x in range(0, part.width, 27):
        d.line((x, 0, x, part.height), fill=(90, 87, 84), width=2)
        d.line((x + 2, 0, x + 2, part.height), fill=(124, 120, 114), width=1)
    d.rectangle((0, 0, part.width - 1, part.height - 1), outline=(150, 140, 122), width=12)
    d.rectangle((12, 12, part.width - 13, part.height - 13), outline=(62, 60, 58), width=5)
    put('leads', weathered(part, 0.08, 0.04))
    put('brick', weathered(laid(*blank('brick', 0).size, (112, 80, 68), 7, 18, 0.1, 0.84), 0.09, 0.08))
    part = blank('dormer', (150, 140, 122))
    window(ImageDraw.Draw(part), 26, 26, 108, 112, (2, 2), frame=(166, 156, 138), sill=None)
    put('dormer', part)
    part = blank('clock', (150, 139, 119))
    d = ImageDraw.Draw(part)
    d.ellipse((6, 4, 128, 122), fill=(104, 95, 82))
    d.ellipse((14, 12, 120, 114), fill=(208, 200, 178))
    for k in range(12):
        a = k * math.tau / 12
        d.line([(67 + r * math.sin(a), 63 - r * math.cos(a)) for r in (38, 47)], fill=(52, 48, 44), width=5)
    d.line((67, 63, 67, 24), fill=(44, 40, 38), width=6)
    d.line((67, 63, 42, 76), fill=(44, 40, 38), width=8)
    put('clock', part)
    part = blank('pots', (92, 74, 66))
    d = ImageDraw.Draw(part)
    for x in (34, 98):
        for y in (32, 92):
            d.ellipse((x - 25, y - 23, x + 25, y + 23), fill=(158, 108, 82))
            d.ellipse((x - 14, y - 13, x + 14, y + 13), fill=(38, 34, 33))
    put('pots', part)
    part = blank('louvre', (148, 137, 117))
    d = ImageDraw.Draw(part)
    for x in (12, 72):
        d.pieslice((x, 8, x + 44, 52), 180, 360, fill=(58, 52, 48))
        d.rectangle((x, 30, x + 44, 124), fill=(58, 52, 48))
        for y in range(34, 122, 11):
            d.line((x + 2, y, x + 42, y), fill=(98, 88, 76), width=4)
    put('louvre', part)
    part = laid(*blank('stack', 0).size, (116, 86, 74), 7, 18, 0.09, 0.84)
    fall = np.linspace(0, 1, part.height)[:, None, None]
    part = Image.fromarray((np.array(part, float) * (0.52 + 0.52 * np.minimum(1, fall * 1.8))).clip(0, 255).astype('u1'))
    put('stack', weathered(part, 0.05, 0.03))
    part = blank('rose', (146, 136, 118))
    d = ImageDraw.Draw(part)
    d.ellipse((16, 4, 116, 104), fill=(176, 165, 142))
    d.ellipse((24, 12, 108, 96), fill=(52, 54, 60))
    for k in range(8):
        a = k * math.tau / 8
        d.line((66, 54, 66 + 42 * math.cos(a), 54 + 42 * math.sin(a)), fill=(160, 150, 130), width=5)
    d.ellipse((54, 42, 78, 66), fill=(160, 150, 130))
    put('rose', part)
    part = blank('heap', (48, 46, 46))
    d = ImageDraw.Draw(part)
    for _ in range(900):
        x, y, r = rng.integers(part.width), rng.integers(part.height), rng.integers(2, 6)
        d.ellipse((x - r, y - r, x + r, y + r), fill=shade((52, 50, 50), rng.uniform(0.6, 1.5)))
    put('heap', part)
    part = blank('foliage', (66, 76, 46))
    d = ImageDraw.Draw(part)
    for _ in range(700):
        x, y, r = rng.integers(part.width), rng.integers(part.height), rng.integers(3, 8)
        d.ellipse((x - r, y - r, x + r, y + r), fill=shade((84, 95, 58), rng.uniform(0.6, 1.35)))
    put('foliage', part)
    part = blank('plates', (110, 100, 92))
    d = ImageDraw.Draw(part)
    for y in range(0, part.height, 18):
        for x in range(-(y // 18 % 2) * 16, part.width, 32):
            d.rectangle((x, y, x + 31, y + 17), fill=shade((110, 100, 92), rng.uniform(0.88, 1.1)), outline=(84, 76, 70))
    put('plates', weathered(part, 0.06, 0.12))
    return im.resize((TILE, TILE), Image.LANCZOS)


WALLS = dict(bricks=bricks(), stones=stones(), mills=mills(), shops=shops(), houses=houses(), street=street(), roofs=roofs())
WALLS = {name: Image.fromarray(aired(tile).astype('u1')) for name, tile in WALLS.items()}
# Each facade: its tile, and the half of it.
FACES = dict(red=('bricks', 0), stock=('bricks', 1), office=('stones', 0), grand=('stones', 1), mill=('mills', 0), warehouse=('mills', 1),
             store=('shops', 0), hotel=('shops', 1))
# A plain colour beside each facade, for gables and trim.
PLAIN = dict(red='red', stock='stock', office='stone', grand='stone', mill='dark', warehouse='dark', store='stone', hotel='red')


# ---- Parts -----------------------------------------------------------------------------------------------------------------

def spot(m, area, u, v):
    x0, y0, x1, y1 = AREAS[area]
    return m.sheet.uv('roofs', (x0 + u * (x1 - x0) - 2) / (TILE - 4), (y0 + v * (y1 - y0) - 2) / (TILE - 4))


def panel(m, points, out, area, gloss=0):
    """A small picture or a plain colour on a four-cornered face: foot left, foot right, top right, top left."""
    square = ((0, 1), (1, 1), (1, 0), (0, 0))
    m.face(points, out, [spot(m, area, *q) if area in AREAS else m.sheet.uv(area, *q) for q in square], gloss)


def upright(m, a, b, z0, z1, out, area, gloss=0):
    panel(m, [(*a, z0), (*b, z0), (*b, z1), (*a, z1)], out, area, gloss)


def sides(m, x, y, w, d):
    """The four sides of a block, the front first: two places on the ground and the way it looks."""
    w, d = w / 2, d / 2
    return [((x - w, y + d), (x + w, y + d), (0, 1, 0)), ((x + w, y + d), (x + w, y - d), (1, 0, 0)),
            ((x + w, y - d), (x - w, y - d), (0, -1, 0)), ((x - w, y - d), (x - w, y + d), (-1, 0, 0))]


def front(m, a, b, z0, z1, out, face, start=0):
    """A wall painted with a facade from its cornice down."""
    tile, half = FACES[face]
    n = min(16, max(1, round(math.dist(a, b) / BAY)))
    start, first = start % (17 - n), 0
    while z1 - z0 > 1e-3:
        low = max(z0, z1 - (8 - first) * FLOOR)
        v0, v1 = (half * 8 + first) / 16, (half * 8 + first + (z1 - low) / FLOOR) / 16
        uv = [m.sheet.uv(tile, u, v) for u, v in ((start / 16, v1), ((start + n) / 16, v1), ((start + n) / 16, v0), (start / 16, v0))]
        m.face([(*a, low), (*b, low), (*b, z1), (*a, z1)], out, uv)
        z1, first = low, 1


def foot(m, a, b, z0, z1, out, row, start=0):
    """A ground floor from the `street` tile."""
    n = min(8, max(1, round(math.dist(a, b) / BAY)))
    start, v = start % (9 - n), FOOT[row] / 8
    uv = [m.sheet.uv('street', u, w) for u, w in ((start / 8, v + 0.123), ((start + n) / 8, v + 0.123), ((start + n) / 8, v + 0.002), (start / 8, v + 0.002))]
    m.face([(*a, z0), (*b, z0), (*b, z1), (*a, z1)], out, uv)


def shell(m, x, y, w, d, z0, z1, face, ground=None, skip=(), high=1.2):
    """The walls of a block. `ground` is the row of its ground floor, on the near copy only; `skip` the sides that touch another."""
    for k, (a, b, out) in enumerate(sides(m, x, y, w, d)):
        if k in skip:
            continue
        start, low = int(abs(x * 3 + y * 5 + w * 7)) + k * 3, z0
        if ground and not m.far:
            low = z0 + high
            foot(m, a, b, z0, low, out, ground, start)
        front(m, a, b, low, z1, out, face, start)


def block(m, x, y, w, d, z0, z1, paint, top=None, skip=()):
    """A plain box."""
    for k, (a, b, out) in enumerate(sides(m, x, y, w, d)):
        if k not in skip:
            upright(m, a, b, z0, z1, out, paint)
    top = top or paint
    w, d = w / 2, d / 2
    panel(m, [(x - w, y + d, z1), (x + w, y + d, z1), (x + w, y - d, z1), (x - w, y - d, z1)], (0, 0, 1), top)


def cornice(m, x, y, w, d, z, paint='stone', high=0.28, out=0.13, top='leads'):
    """The ledge round the top of a wall, with a flat roof inside its parapet."""
    block(m, x, y, w + 2 * out, d + 2 * out, z, z + high, paint, top)


def slope(m, points, area='slate', gloss=0):
    """One side of a roof. The first two corners are its eaves; the slates run level with them."""
    p = np.array(points, float)
    out = np.cross(p[1] - p[0], p[2] - p[0])
    out = out if out[2] > 0 else -out
    along = p[1] - p[0]
    length = np.linalg.norm(along)
    up = np.cross(out / np.linalg.norm(out), along / length)
    tall = np.abs((p - p[0]) @ up).max()
    x0, _, x1, _ = AREAS[area]
    share = min(1, max(length, 1) * 40 / (x1 - x0))
    begin = abs(p[0] @ (0.37, 0.53, 0.71)) % 1 * (1 - share)
    m.face(p, out, [spot(m, area, begin + share * ((q - p[0]) @ along) / length ** 2, 1 - abs((q - p[0]) @ up) / tall) for q in p], gloss)


def pitched(m, x, y, w, d, z, rise, area='slate', gable='red', across=False, eaves=0.13, ends=(True, True), back=None):
    """A ridged roof. The ridge runs east and west, or north and south if `across`. `back` paints its north or west side."""
    put = (lambda u, v, h: (x - v, y + u, h)) if across else (lambda u, v, h: (x + u, y + v, h))
    w, d = (d / 2, w / 2) if across else (w / 2, d / 2)
    low, over = z - rise * eaves / d, d + eaves
    for side, paint in ((1, area), (-1, back or area)):
        slope(m, [put(-w, side * over, low), put(w, side * over, low), put(w, 0, z + rise), put(-w, 0, z + rise)], paint)
    for side, shown in zip((-1, 1), ends):
        if shown:
            out = np.subtract(put(side, 0, 0), put(0, 0, 0))
            m.face([put(side * w, -d, z), put(side * w, d, z), put(side * w, 0, z + rise)], out, [m.sheet.uv(gable, *q) for q in ((0, 1), (1, 1), (0.5, 0))])


def hipped(m, x, y, w, d, z, rise, area='slate', ridge=None, eaves=0.13):
    """A roof that slopes on all four sides, to a ridge along its longer side or to a point."""
    w, d = w / 2 + eaves, d / 2 + eaves
    r = max(0, max(w, d) - min(w, d)) if ridge is None else ridge / 2
    e = (r, 0) if w >= d else (0, r)
    a, b = (x - e[0], y - e[1], z + rise), (x + e[0], y + e[1], z + rise)
    nw, ne, se, sw = (x - w, y - d, z), (x + w, y - d, z), (x + w, y + d, z), (x - w, y + d, z)
    for points in ([sw, se, b, a], [ne, nw, a, b], [se, ne, b], [nw, sw, a]) if w >= d else ([se, ne, a, b], [nw, sw, b, a], [sw, se, b], [ne, nw, a]):
        slope(m, points if r > 0.01 else [points[0], points[1], a], area)


def mansard(m, x, y, w, d, z, high, lean=0.55, area='slate', top='leads'):
    """Four steep sides and a flat top."""
    w, d = w / 2, d / 2
    low = [(x - w, y + d, z), (x + w, y + d, z), (x + w, y - d, z), (x - w, y - d, z)]
    up = [(x + (p - x) * (1 - lean / w), y + (q - y) * (1 - lean / d), z + high) for p, q, _ in low]
    for k in range(4):
        slope(m, [low[k], low[(k + 1) % 4], up[(k + 1) % 4], up[k]], area)
    panel(m, up, (0, 0, 1), top)


def dormer(m, x, y, z, look, wide=0.62, high=0.7, deep=0.7):
    """A window in a roof. `look` is the way it faces: (0, 1) is south."""
    if m.far:
        return
    (u, v), s = look, wide / 2
    at = lambda p, q, h: (x + v * p + u * q, y - u * p + v * q, h)
    panel(m, [at(-s, 0, z), at(s, 0, z), at(s, 0, z + high), at(-s, 0, z + high)], (u, v, 0), 'dormer')
    panel(m, [at(-s - 0.06, 0.08, z + high), at(s + 0.06, 0.08, z + high), at(s + 0.06, -deep, z + high + 0.1), at(-s - 0.06, -deep, z + high + 0.1)], (0, 0, 1), 'slate')
    for side in (-1, 1):
        m.face([at(side * s, 0, z), at(side * s, 0, z + high), at(side * s, -deep, z + high)], np.subtract(at(side, 0, 0), at(0, 0, 0)),
               [m.sheet.uv('slate', *q) for q in ((0, 1), (0, 0), (1, 0))])


def pots(m, x, y, z0, z1, w=0.62, d=0.36, paint='brick'):
    """A house's chimney with its pots. The far copy keeps the two broad sides."""
    skip = () if not m.far else (1, 3) if w >= d else (0, 2)
    block(m, x, y, w, d, z0, z1, paint, 'pots', skip)


def stack(m, x, y, high, r=0.62, plinth=2.4):
    """A factory chimney: a square foot, a long taper and a flared head, black with soot at the top."""
    n = 6 if m.far else 10
    if not m.far:
        block(m, x, y, r * 2.4, r * 2.4, 0.2, plinth, 'brick', 'stone')
    rings = [(0.2 if m.far else plinth, r, 1), (high - 1.0, r * 0.66, 0.12), (high - 0.7, r * 0.9, 0.08), (high, r * 0.84, 0)]
    rings = rings[:1] + rings[-1:] if m.far else rings
    ring = lambda k, z, q: (x + q * math.cos(k * math.tau / n), y + q * math.sin(k * math.tau / n), z)
    for (z0, r0, v0), (z1, r1, v1) in zip(rings, rings[1:]):
        for k in range(n):
            outs = [(math.cos(j * math.tau / n), math.sin(j * math.tau / n), 0.03) for j in (k, k + 1, k + 1, k)]
            m.face([ring(k, z0, r0), ring(k + 1, z0, r0), ring(k + 1, z1, r1), ring(k, z1, r1)], outs,
                   [spot(m, 'stack', (k % 5 + u) / 5, v) for u, v in ((0, v0), (1, v0), (1, v1), (0, v1))])
    m.face([ring(k, high, r * 0.84) for k in range(n)], (0, 0, 1), [m.sheet.uv('soot', 0.5, 0.5)] * n)


def yard_wall(m, a, b, z=1.0):
    """A low brick wall, seen from both sides."""
    if m.far:
        return
    (x0, y0), (x1, y1) = a, b
    block(m, (x0 + x1) / 2, (y0 + y1) / 2, abs(x1 - x0) + 0.14, abs(y1 - y0) + 0.14, 0.2, z, 'brick', 'stone')


def spire(m, x, y, w, z, high, paint='slate', n=8):
    """A pointed roof on an eight-sided or a square tower, in a plain colour."""
    a = math.pi / n
    r = w / 2 / math.cos(a)
    ring = [(x + r * math.cos(a + k * math.tau / n), y + r * math.sin(a + k * math.tau / n), z) for k in range(n)]
    for k in range(n):
        p, q = ring[k], ring[(k + 1) % n]
        out = ((p[0] + q[0]) / 2 - x, (p[1] + q[1]) / 2 - y, 0.25 * w)
        m.face([p, q, (x, y, z + high)], out, [m.sheet.uv(paint, *c) for c in ((0, 1), (1, 1), (0.5, 0))])


def drum(m, x, y, r, z0, z1, area, n=12, gloss=0):
    """A round wall, with one small picture to each of its sides."""
    n = n // 2 if m.far else n
    at = lambda k, z: (x + r * math.cos(k * math.tau / n), y + r * math.sin(k * math.tau / n), z)
    for k in range(n):
        outs = [(math.cos(j * math.tau / n), math.sin(j * math.tau / n), 0) for j in (k, k + 1, k + 1, k)]
        panel(m, [at(k, z0), at(k + 1, z0), at(k + 1, z1), at(k, z1)], outs, area, gloss)


def vault(m, x, y, w, d, z, rise, area='glass', across=False, gloss=50):
    """A round roof of iron and glass over a long hall. It runs east and west, or north and south if `across`."""
    put = (lambda u, v, h: (x - v, y + u, h)) if across else (lambda u, v, h: (x + u, y + v, h))
    w, d = (d / 2, w / 2) if across else (w / 2, d / 2)
    n = 3 if m.far else 7
    arc = [(math.cos(k * math.pi / n), math.sin(k * math.pi / n)) for k in range(n + 1)]
    for (c0, s0), (c1, s1) in zip(arc, arc[1:]):
        outs = [np.subtract(put(0, c * rise, s * d), put(0, 0, 0)) for c, s in ((c0, s0), (c0, s0), (c1, s1), (c1, s1))]
        panel(m, [put(-w, c0 * d, z + s0 * rise), put(w, c0 * d, z + s0 * rise), put(w, c1 * d, z + s1 * rise), put(-w, c1 * d, z + s1 * rise)], outs, area, gloss)
    for side in (-1, 1):
        m.face([put(side * w, c * d, z + h * rise) for c, h in arc], np.subtract(put(side, 0, 0), put(0, 0, 0)),
               [spot(m, 'glass', 0.5 + c / 2, 1 - h) for c, h in arc], gloss)


def lamps(m, places, y):
    """Street lamps."""
    if not m.far:
        for x in places:
            m.lathe(x, y, [(0.2, 0.07), (1.5, 0.05), (1.52, 0.14), (1.85, 0.08)], 'iron', 0, 5)


def dome(m, x, y, rings, n=10):
    """A copper dome or cap: (height, radius) from its foot up."""
    if m.far:
        rings = [(z, r * 1.2) for z, r in (rings[0], rings[len(rings) // 2], rings[-1])]
    m.lathe(x, y, rings, 'copper', 20, n, a=math.pi / 4)


def tree(m, x, y, r):
    """A town tree, dull with dust. No two rings of its crown are quite round."""
    rings = [(0.75, 0.7), (2.1, 0.62)] if m.far else [(0.55, 0.55), (1.2, 1), (2.0, 0.78), (2.5, 0.3)]
    n = 4 if m.far else 5
    bump = lambda k, j: 1 + 0.13 * math.sin(2.3 * (k % n) + 1.9 * j + 5 * x)
    at = lambda k, j: (x + r * rings[j][1] * bump(k, j) * math.cos((k + j / 2) * math.tau / n),
                       y + r * rings[j][1] * bump(k, j) * math.sin((k + j / 2) * math.tau / n), 0.2 + r * rings[j][0])
    look = lambda p: (p[0] - x, p[1] - y, p[2] - 0.2 - r * 1.3)
    for j in range(len(rings) - 1):
        for k in range(n):
            four = [at(k, j), at(k + 1, j), at(k + 1, j + 1), at(k, j + 1)]
            m.face(four, [look(p) for p in four], [spot(m, 'foliage', (k % 2 + u) / 2, v) for u, v in ((0, 1), (1, 1), (1, 0), (0, 0))])
    top = [at(k, len(rings) - 1) for k in range(n)]
    m.face(top, [look(p) for p in top], [spot(m, 'foliage', 0.5 + 0.4 * math.cos(k * math.tau / n), 0.5 + 0.4 * math.sin(k * math.tau / n)) for k in range(n)])
    if not m.far:
        for a, b, out in sides(m, x, y, 0.16, 0.16)[:2]:
            upright(m, a, b, 0.2, 0.2 + r * 0.8, out, 'timber')


# ---- Houses, on a quarter of a block. Rows run on from plot to plot. ---------------------------------------------------------

# The plain colour of each kind of house on the `houses` tile: red, yellow and dark brick, and stucco.
BRICKS = ['red', 'stock', 'dark', 'stone']


def dwelling(m, x, w, y0, y1, z, kind, first=0):
    """The walls of a house or a pair: front, back and both ends, two storeys up to `z`."""
    x0, x1, n = x - w / 2, x + w / 2, max(2, round(w / 1.2))
    for a, b, out, at, across in (((x0, y1), (x1, y1), (0, 1, 0), first, n), ((x1, y0), (x0, y0), (0, -1, 0), 4 + first, n),
                                  ((x1, y1), (x1, y0), (1, 0, 0), 6, 1.6), ((x0, y0), (x0, y1), (-1, 0, 0), 6, 1.6)):
        uv = [m.sheet.uv('houses', u / 8, v / 8) for u, v in ((at, kind * 2 + 1.98), (at + across, kind * 2 + 1.98), (at + across, kind * 2 + 0.02), (at, kind * 2 + 0.02))]
        m.face([(*a, 0.2), (*b, 0.2), (*b, z), (*a, z)], out, uv)


def terrace(m, dice):
    """Two houses under one roof, with a wash-house behind."""
    m.ground(QUARTER, 'roofs')
    dwelling(m, 0, 4.8, -1.0, 1.5, 2.3, 0)
    pitched(m, 0, 0.25, 4.8, 2.5, 2.3, 0.88)
    for x in (-2.05, 0, 2.05) if not m.far else (0,):
        pots(m, x, 0.25, 2.6, 3.55, 0.4, 0.7)
    if not m.far:
        slope(m, [(-0.9, -1.7, 1.1), (0.9, -1.7, 1.1), (0.9, -1.0, 1.55), (-0.9, -1.0, 1.55)], 'old')
        upright(m, (0.9, -1.7), (-0.9, -1.7), 0.2, 1.1, (0, -1, 0), 'brick')
        for x in (-0.9, 0.9):
            m.face([(x, -1.7, 0.2), (x, -1.0, 0.2), (x, -1.0, 1.55), (x, -1.7, 1.1)], (x, 0, 0), [spot(m, 'brick', *q) for q in ((0, 1), (0.5, 1), (0.5, 0), (0, 0.3))])


def stepped(m, dice):
    """Two houses of the same row built in different years."""
    m.ground(QUARTER, 'roofs')
    if m.far:
        dwelling(m, 0, 4.8, -1.1, 1.5, 2.3, 1)
        pitched(m, 0, 0.2, 4.8, 2.6, 2.3, 0.85, 'old', 'stock')
        pots(m, 0.25, 0.2, 2.5, 3.6, 0.42, 0.7)
        return
    for x, w, y0, z, kind, area in ((-1.2, 2.4, -1.2, 2.2, 1, 'old'), (1.2, 2.4, -1.0, 2.42, 0, 'slate')):
        dwelling(m, x, w, y0, 1.5, z, kind, 0 if x < 0 else 2)
        pitched(m, x, (y0 + 1.5) / 2, w, 1.5 - y0, z, 0.82, area, BRICKS[kind], ends=(True, x > 0))
    for x, z in ((-2.1, 3.35), (0.25, 3.6)):
        pots(m, x, 0.2, 2.5, z, 0.42, 0.7)


def attics(m, dice):
    """A pair with rooms in the roof."""
    m.ground(QUARTER, 'roofs')
    dwelling(m, 0, 4.8, -1.15, 1.5, 2.3, 2)
    pitched(m, 0, 0.175, 4.8, 2.65, 2.3, 0.98, 'old', 'dark')
    for x in (-1.2, 1.2):
        dormer(m, x, 1.22, 2.44, (0, 1), 0.66, 0.6, 0.8)
    for x in (-2.0, 2.0) if not m.far else (0,):
        pots(m, x, 0.175, 2.7, 3.6, 0.44, 0.74)


def gablets(m, dice):
    """Workers' cottages, a small gable over each front."""
    m.ground(QUARTER, 'roofs')
    dwelling(m, 0, 4.8, -1.0, 1.5, 2.2, 3)
    pitched(m, 0, 0.25, 4.8, 2.5, 2.2, 0.9, 'slate', 'stone')
    for x in (-1.2, 1.2) if not m.far else ():
        m.face([(x - 0.75, 1.52, 2.2), (x + 0.75, 1.52, 2.2), (x, 1.52, 3.0)], (0, 1, 0), [m.sheet.uv('stone', *q) for q in ((0, 1), (1, 1), (0.5, 0))])
        for s in (-1, 1):
            slope(m, [(x + s * 0.85, 1.62, 2.12), (x + s * 0.85, 1.36, 2.12), (x, 0.3, 3.04), (x, 1.62, 3.04)], 'old')
    for x in (0, 2.05) if not m.far else (0,):
        pots(m, x, 0.0, 2.6, 3.5, 0.6, 0.42)


def gable_ends(m, dice):
    """Two narrow houses with their gables to the street."""
    m.ground(QUARTER, 'roofs')
    for x, z, kind in ((-1.2, 2.3, 2), (1.2, 2.2, 1)):
        if m.far and x < 0:
            dwelling(m, 0, 4.7, -1.3, 1.55, z, kind)
        elif not m.far:
            dwelling(m, x, 2.3, -1.3, 1.55, z, kind, 0 if x < 0 else 2)
        pitched(m, x, 0.125, 2.3, 2.85, z, 0.95, 'slate' if x < 0 else 'old', BRICKS[kind], True, 0.05)
    for x, y in ((-0.7, -0.7), (1.75, -0.5)) if not m.far else ():
        pots(m, x, y, 2.4, 3.55, 0.36, 0.62)


def corner_shop(m, dice):
    """A shop with rooms above, a hipped roof and a yard behind."""
    m.ground(QUARTER, 'roofs')
    for k, (a, b, out) in enumerate(sides(m, 0, 0.25, 4.6, 2.6)):
        if not m.far:
            foot(m, a, b, 0.2, 1.3, out, 'shop', k * 2)
        front(m, a, b, 0.2 if m.far else 1.3, 2.4, out, 'red', k * 3 + 1)
    hipped(m, 0, 0.25, 4.6, 2.6, 2.4, 0.85, 'old', 2.2, 0.1)
    for x in (-1.3, 1.3) if not m.far else (0,):
        pots(m, x, 0.0, 2.7, 3.55, 0.6, 0.42)


def tiled_row(m, dice):
    """Two old houses of yellow brick under red tiles, one a step back from the other."""
    m.ground(QUARTER, 'roofs')
    if m.far:
        dwelling(m, 0, 4.8, -1.1, 1.45, 2.3, 1)
        pitched(m, 0, 0.175, 4.8, 2.55, 2.3, 0.95, 'tiles', 'stock')
        pots(m, 0, 0.175, 2.7, 3.5, 0.44, 0.7)
        return
    for x, y0, y1, z in ((-1.2, -1.3, 1.3, 2.3), (1.2, -1.0, 1.55, 2.3)):
        dwelling(m, x, 2.4, y0, y1, z, 1, 0 if x < 0 else 2)
        pitched(m, x, (y0 + y1) / 2, 2.4, y1 - y0, z, 0.95, 'tiles', 'stock')
    for x in (-2.0, 0.2):
        pots(m, x, 0.0, 2.8, 3.5, 0.42, 0.66)


def villa(m, dice):
    """The foreman's house: stucco, a hipped roof, a front garden and a tree."""
    m.ground(QUARTER, 'lawn')
    dwelling(m, -0.6, 3.2, -1.3, 1.1, 2.4, 3)
    hipped(m, -0.6, -0.1, 3.2, 2.4, 2.4, 0.85, 'slate', 0.9, 0.18)
    pots(m, -1.1, -0.2, 2.8, 3.6, 0.6, 0.4)
    if not m.far:
        m.lathe(1.75, 0.5, [(0.2, 0.5), (1.0, 0.62), (2.1, 0.04)], 'leaves', 0, 6)


def cottage(m, dice):
    """One wide low house of dark brick from before the mills, tiled, with a lean-to and a yard."""
    m.ground(QUARTER, 'roofs')
    dwelling(m, -0.5, 3.6, -1.0, 1.5, 2.1, 2)
    pitched(m, -0.5, 0.25, 3.6, 2.5, 2.1, 1.1, 'tiles', 'dark')
    for x in (-1.9, 0.9) if not m.far else (-0.5,):
        pots(m, x, 0.25, 2.6, 3.55, 0.44, 0.7)
    if not m.far:
        slope(m, [(2.2, 1.2, 1.2), (2.2, -0.9, 1.2), (1.3, -0.9, 1.8), (1.3, 1.2, 1.8)], 'tin')
        upright(m, (2.15, 1.2), (2.15, -0.9), 0.2, 1.25, (1, 0, 0), 'timber')
        for y, out in ((1.2, 1), (-0.9, -1)):
            panel(m, [(1.3, y, 0.2), (2.15, y, 0.2), (2.15, y, 1.2), (1.3, y, 1.78)], (0, out, 0), 'timber')


def chapel(m, dice):
    """A plain chapel, no larger than a pair of houses."""
    m.ground(QUARTER, 'roofs')
    for k, (a, b, out) in enumerate(sides(m, -0.2, 0, 3.9, 2.7)):
        foot(m, a, b, 0.2, 2.1, out, 'church', k * 2)
    pitched(m, -0.2, 0, 3.9, 2.7, 2.1, 1.3, 'slate', 'stone')
    if not m.far:
        block(m, 2.0, 0.0, 0.7, 1.2, 0.2, 1.4, 'stone', 'slate')
        yard_wall(m, (-2.3, 1.65), (2.3, 1.65), 0.7)
        m.lathe(-1.9, -1.45, [(0.2, 0.25), (1.6, 0.05)], 'leaves', 0, 5)


def back_garden(m, dice):
    """Allotments: beds, a shed and a tree."""
    m.ground(QUARTER, 'gravel')
    for x in (-1.45, 0.1):
        m.flat(m.corners(x, 0.1, 1.2, 2.7), 0.23, 'lawn')
    if not m.far:
        block(m, 1.65, -1.1, 1.1, 0.9, 0.2, 1.3, 'timber', 'tin')
    tree(m, 1.5, 0.7, 0.72)


def coal_yard(m, dice):
    """A coal merchant's yard."""
    m.ground(QUARTER, 'roofs')
    heap(m, -1.2, -0.5, 1.9, 1.7, 0.9)
    if not m.far:
        yard_wall(m, (-2.3, -1.65), (2.3, -1.65))
        yard_wall(m, (2.3, -1.4), (2.3, 1.6))
    block(m, 1.3, -0.9, 1.5, 1.1, 0.2, 1.6, 'timber', 'tin')
    if not m.far:
        block(m, 0.2, 0.95, 1.4, 0.7, 0.5, 1.0, 'rust', 'heap')


def green(m, dice):
    """A worn green with two trees."""
    m.ground(QUARTER, 'lawn')
    tree(m, -1.1, 0.3, 0.85)
    if not m.far:
        m.flat(m.corners(1.0, 0, 0.7, 3.4), 0.23, 'gravel')
        m.lathe(1.9, 0.9, [(0.2, 0.42), (0.7, 0.2)], 'leaves', 0, 4, cap='leaves')


# ---- Half a block: tenements, shops, warehouses and offices -----------------------------------------------------------------

def tenement(m, dice):
    """Three storeys of rooms over shops, the ridge along the street."""
    m.ground(HALF, 'roofs')
    for y, z, face, area in ((-1.75, 3.5, 'stock', 'old'), (1.75, 3.7, 'red', 'slate')):
        shell(m, 0, y, 4.8, 2.7, 0.2, z, face, 'shop')
        pitched(m, 0, y, 4.8, 2.7, z, 0.95, area, PLAIN[face])
        for x in (-1.2, 1.2):
            dormer(m, x, y + (0.95 if y > 0 else -0.95), z + 0.1, (0, 1 if y > 0 else -1), 0.6, 0.62, 0.8)
        for x in (-2.0, 0.0, 2.0) if not m.far else (0,):
            pots(m, x, y, z + 0.5, z + 1.42, 0.42, 0.8)


def school(m, dice):
    """A board school: a tall hall with gabled wings and a small bell turret."""
    m.ground(HALF, 'roofs')
    shell(m, -0.4, 0.2, 2.8, 5.8, 0.2, 3.5, 'hotel')
    pitched(m, -0.4, 0.2, 2.8, 5.8, 3.5, 1.35, 'slate', 'red', True)
    for y in (-1.6, 2.0):
        shell(m, 0.6, y, 3.0, 2.0, 0.2, 3.3, 'hotel', skip=(3,))
        pitched(m, 0.5, y, 3.2, 2.0, 3.3, 1.1, 'slate', 'red', ends=(False, True))
    for a, b, out in sides(m, -0.4, 0.2, 0.8, 0.8):
        upright(m, a, b, 4.5, 5.5, out, 'louvre')
    spire(m, -0.4, 0.2, 1.0, 5.5, 0.9, 'copper', 4)
    if not m.far:
        pots(m, -1.4, -1.9, 3.6, 5.1, 0.4, 0.8)
    yard_wall(m, (2.25, -3.3), (2.25, 3.3))


def warehouse(m, dice):
    """Two gabled warehouses side by side, with loading doors on every floor and a hoist."""
    m.ground(HALF, 'roofs')
    for x, z, area in ((-1.15, 5.6, 'slate'), (1.15, 5.2, 'old')):
        shell(m, x, 0, 2.3, 6.4, 0.2, z, 'warehouse', 'loading', (1,) if x < 0 else (3,))
        pitched(m, x, 0, 2.3, 6.4, z, 1.2, area, 'dark', True, 0.03)
        for y in (3.3, -3.3) if not m.far else ():
            block(m, x, y, 0.16, 0.36, z + 0.45, z + 0.62, 'timber')
    if not m.far:
        for y in (-1.6, 1.2):
            block(m, -1.15, y, 0.8, 1.4, 6.3, 6.95, 'glass', 'glass')
        pots(m, 1.9, -1.0, 5.3, 7.0, 0.4, 0.7)


def tenement_court(m, dice):
    """Five storeys round a narrow court, the worst rooms in the city."""
    m.ground(HALF, 'roofs')
    for y, z in ((-2.35, 6.3), (2.35, 6.3)):
        shell(m, 0, y, 4.5, 1.9, 0.2, z, 'stock', 'shop')
        block(m, 0, y, 4.7, 2.1, z, z + 0.28, 'stock', 'leads', (0, 1, 2, 3) if m.far else ())
    shell(m, -1.2, 0, 2.1, 2.8, 0.2, 5.9, 'stock', skip=(0, 2))
    panel(m, [(-2.25, 1.4, 5.9), (-0.15, 1.4, 5.9), (-0.15, -1.4, 5.9), (-2.25, -1.4, 5.9)], (0, 0, 1), 'leads')
    for x, y in ((-1.6, -2.35), (1.6, -2.35), (-1.6, 2.35), (1.6, 2.35)) if not m.far else ((0, -2.35), (0, 2.35)):
        pots(m, x, y, 6.5, 7.6, 0.44, 0.9)
    if not m.far:
        block(m, -1.2, 0, 1.0, 1.0, 5.9, 7.0, 'dark', 'lead')
        block(m, 0.2, 2.35, 0.8, 0.8, 6.55, 7.0, 'glass', 'glass')


def counting_house(m, dice):
    """A flat-roofed office of dark stone, its roof kept clear in front."""
    m.ground(HALF, 'roofs')
    shell(m, 0, 0, 4.3, 6.2, 0.2, 7.9, 'grand', 'office')
    cornice(m, 0, 0, 4.3, 6.2, 7.9, out=0.2, high=0.35)
    if not m.far:
        block(m, 0, 0, 4.55, 6.45, 1.38, 1.52, 'stone')
    block(m, 0.6, -1.9, 1.8, 1.5, 8.25, 9.05, 'dark', 'lights')
    pots(m, -1.6, -2.4, 8.25, 9.4, 0.44, 0.9)


def store(m, dice):
    """A department store: plate glass, iron piers, a mansard and a dome over the corner."""
    m.ground(HALF, 'roofs')
    shell(m, 0, 0, 4.4, 6.4, 0.2, 6.8, 'store', 'store')
    cornice(m, 0, 0, 4.4, 6.4, 6.8)
    mansard(m, 0, 0, 4.2, 6.2, 7.08, 1.35)
    for y in (-2.1, -0.7, 0.7):
        for s in (-1, 1):
            dormer(m, s * 1.92, y, 7.25, (s, 0), 0.7, 0.75, 0.5)
    x, y = 1.3, 2.35
    if not m.far:
        m.lathe(x, y, [(0.2, 1.02), (8.3, 1.02)], 'stone', 0, 8, a=math.pi / 8)
        for k in range(3):
            b = k * math.pi / 4
            u, v = math.cos(b), math.sin(b)
            for z in (2.7, 4.9):
                at = lambda s, h: (x + 0.96 * u - s * v * 0.3, y + 0.96 * v + s * u * 0.3, h)
                panel(m, [at(-1, z), at(1, z), at(1, z + 1.3), at(-1, z + 1.3)], (u, v, 0), 'dormer')
    dome(m, x, y, [(7.0 if m.far else 8.3, 1.08), (8.9, 1.03), (9.5, 0.74), (9.9, 0.3), (10.6, 0.04)], 8)
    if not m.far:
        block(m, -0.4, -1.4, 1.5, 2.2, 8.43, 8.9, 'glass', 'glass')


def grain_store(m, dice):
    """A tall narrow-windowed warehouse with a hoist tower."""
    m.ground(HALF, 'roofs')
    shell(m, 0, 0.4, 4.3, 5.4, 0.2, 7.8, 'warehouse', 'loading')
    pitched(m, 0, 0.4, 4.3, 5.4, 7.8, 1.6, 'old', 'dark', True)
    shell(m, 0, -2.5, 2.2, 1.6, 0.2, 9.6, 'mill')
    hipped(m, 0, -2.5, 2.2, 1.6, 9.6, 1.0)
    for y in (0.0, 1.8) if not m.far else ():
        for s in (-1, 1):
            dormer(m, s * 1.65, y, 8.1, (s, 0), 0.8, 0.8, 0.9)
    if not m.far:
        block(m, 0, 3.2, 0.18, 0.5, 8.5, 8.7, 'timber')
        pots(m, 1.3, -0.9, 8.0, 10.0, 0.5, 0.7)


def hotel(m, dice):
    """The station hotel: striped brick, a deep mansard, corner pavilions."""
    m.ground(HALF, 'roofs')
    shell(m, 0, 0, 4.0, 6.0, 0.2, 8.9, 'hotel', 'office')
    if not m.far:
        cornice(m, 0, 0, 4.0, 6.0, 8.9, 'stone', top='lead')
    mansard(m, 0, 0, 4.0, 6.0, 9.1, 1.7, 0.7)
    for y in (-1.4, 0, 1.4):
        for s in (-1, 1):
            dormer(m, s * 1.8, y, 9.35, (s, 0), 0.7, 0.8, 0.5)
    for x, y in ((-1.4, 2.4), (1.4, 2.4), (-1.4, -2.4), (1.4, -2.4)):
        if not m.far or x * y > 0:
            hipped(m, x, y, 1.35, 1.35, 9.1, 3.1, 'slate', 0, 0.05)
    for y in (-0.9, 0.9) if not m.far else (0,):
        pots(m, 0, y, 10.7, 12.0, 0.9, 0.42)


def insurance(m, dice):
    """Offices of soot-streaked stone with a domed tower on the corner."""
    m.ground(HALF, 'roofs')
    shell(m, 0, 0, 4.3, 6.2, 0.2, 9.0, 'office', 'portal')
    cornice(m, 0, 0, 4.3, 6.2, 9.0, high=0.32, out=0.2)
    shell(m, 0.95, 1.9, 2.1, 2.1, 9.3, 11.4, 'grand')
    if not m.far:
        cornice(m, 0.95, 1.9, 2.1, 2.1, 11.4, high=0.24, top='lead')
        block(m, 0, 0, 4.55, 6.45, 5.55, 5.72, 'stone')
        block(m, -0.8, -1.7, 1.6, 2.0, 9.32, 9.9, 'glass', 'lights')
        for y in (-2.5, 0.2):
            pots(m, -1.7, y, 9.3, 10.5, 0.44, 0.8)
    dome(m, 0.95, 1.9, [(11.4 if m.far else 11.6, 1.02), (12.3, 0.94), (12.9, 0.62), (13.2, 0.26), (14.2, 0.03)], 8)


def exchange(m, dice):
    """Red brick and stone offices with a stepped roof line, the tallest in the city."""
    m.ground(HALF, 'roofs')
    shell(m, 0, -0.5, 4.2, 5.0, 0.2, 11.08, 'red', 'office')
    if not m.far:
        cornice(m, 0, -0.5, 4.2, 5.0, 11.08)
    shell(m, 0, 2.3, 3.0, 1.2, 0.2, 11.98, 'office', 'portal', (2,))
    pitched(m, 0, 2.0, 3.0, 1.8, 11.98, 1.0, 'slate', 'stone', True, 0.08)
    if m.far:
        mansard(m, 0, -0.5, 4.2, 5.0, 11.08, 1.58, 0.6)
    else:
        mansard(m, 0, -0.9, 3.4, 3.6, 11.36, 1.3, 0.6)
    for s in (-1, 1):
        for y in (-1.8, -0.4):
            dormer(m, s * 1.55, y, 11.53, (s, 0), 0.64, 0.7, 0.5)
        if not m.far or s > 0:
            block(m, s * 1.7, -2.6, 0.5, 0.6, 11.36, 13.68, 'brick', 'pots', (2, 3) if m.far else ())


def print_works(m, dice):
    """A low workshop with a saw-tooth roof, and the owner's house in front."""
    m.ground(HALF, 'roofs')
    shell(m, 0, -0.9, 4.5, 4.8, 0.2, 3.2, 'mill', 'mill')
    sawtooth(m, -2.25, 2.25, -3.3, 1.5, 3.2, 3, 1.1)
    shell(m, 0, 2.3, 4.5, 1.7, 0.2, 4.6, 'red', 'loading')
    pitched(m, 0, 2.3, 4.5, 1.7, 4.6, 0.85, 'old', 'red')
    for x in (-1.7, 1.7) if not m.far else (0,):
        pots(m, x, 2.3, 5.0, 6.1, 0.42, 0.7)


def theatre(m, dice):
    """A theatre: a pale front with a pediment, the tall stage tower behind it."""
    m.ground(HALF, 'roofs')
    shell(m, 0, 1.0, 4.3, 4.4, 0.2, 5.0, 'office', 'portal')
    pitched(m, 0, 1.0, 4.3, 4.4, 5.0, 1.0, 'old', 'stone', True)
    block(m, 0, -2.2, 4.3, 2.1, 0.2, 7.9, 'brick', 'leads')
    if not m.far:
        for x in (-1.5, -0.5, 0.5, 1.5):
            m.lathe(x, 3.33, [(0.2, 0.14), (3.6, 0.11)], 'stone', 0, 5)
        block(m, 0, 3.32, 3.7, 0.34, 3.6, 3.95, 'stone')
        for x in (-1.2, 1.2):
            block(m, x, -2.2, 0.9, 0.9, 7.9, 8.5, 'iron', 'lead')
        for y in (0.0, 1.8):
            block(m, 0, y, 0.7, 0.7, 5.7, 6.5, 'louvre', 'lead')


def bank(m, dice):
    """A small bank like a stone temple, with a glass roof over its hall."""
    m.ground(HALF, 'roofs')
    shell(m, 0, -0.2, 4.2, 5.8, 0.2, 5.2, 'grand', 'office')
    cornice(m, 0, -0.2, 4.2, 5.8, 5.2, high=0.36, out=0.16)
    pitched(m, 0, 2.2, 3.6, 1.6, 5.56, 0.75, 'old', 'stone', True, 0.06)
    if not m.far:
        for x in (-1.5, -0.5, 0.5, 1.5):
            m.lathe(x, 3.02, [(0.2, 0.2), (5.2, 0.16)], 'stone', 0, 6)
        block(m, 0, 3.05, 4.0, 0.6, 0.2, 0.42, 'stone')
    hipped(m, 0, -1.0, 2.2, 2.8, 5.6, 1.4, 'glass', 0.9, 0)


def mansions(m, dice):
    """Flats for clerks: striped brick, a row of gables and round corner turrets, red tiles."""
    m.ground(HALF, 'roofs')
    shell(m, 0, 0, 3.9, 6.0, 0.2, 8.4, 'hotel', 'shop')
    pitched(m, 0, 0, 3.9, 6.0, 8.4, 1.9, 'tiles', 'red', True)
    if not m.far:
        for y in (-1.5, 1.5):
            pitched(m, 0, y, 4.1, 1.7, 8.4, 1.25, 'tiles', 'red', eaves=0.08)
        for y in (-0.2, 0.2):
            pots(m, 0, y * 7, 9.7, 11.3, 0.8, 0.42)
    else:
        pots(m, 0, 0, 9.7, 11.3, 0.9, 0.5)
    for x, y in ((1.65, 2.7), (-1.65, -2.7)):
        if not m.far:
            drum(m, x, y, 0.68, 1.4, 7.7, 'brick', 8)
            drum(m, x, y, 0.68, 7.7, 9.1, 'dormer', 8)
        m.lathe(x, y, [(9.1 if not m.far else 8.4, 0.76), (11.0, 0.03)], 'slate', 0, 8)


def brewery(m, dice):
    """A brewery: a tall brew-house with louvres in its roof, and two malt kilns."""
    m.ground(HALF, 'roofs')
    shell(m, 0, 1.3, 4.2, 3.4, 0.2, 6.6, 'stock', 'mill')
    hipped(m, 0, 1.3, 4.2, 3.4, 6.6, 1.3, 'tiles', 2.0)
    if m.far:
        block(m, 0, 1.3, 2.4, 1.0, 7.0, 8.4, 'timber', 'tin', (0, 1, 3))
    else:
        for a, b, out in sides(m, 0, 1.3, 2.4, 1.1):
            upright(m, a, b, 7.2, 8.4, out, 'louvre')
        pitched(m, 0, 1.3, 2.5, 1.2, 8.4, 0.6, 'old', 'timber')
    for x in (-1.1, 1.1):
        shell(m, x, -2.0, 2.0, 2.2, 0.2, 3.8, 'stock')
        hipped(m, x, -2.0, 2.0, 2.2, 3.8, 2.4, 'tiles', 0, 0.08)
        if not m.far:
            block(m, x, -2.0, 0.42, 0.42, 5.7, 6.7, 'stone')


# ---- Works: factories on a whole block ----------------------------------------------------------------------------------------

def sawtooth(m, x0, x1, y0, y1, z, teeth, rise=1.25):
    """A factory roof: slate slopes to the east, steep glass to the west."""
    step = (x1 - x0) / teeth
    for k in range(teeth):
        a, b = x0 + k * step, x0 + (k + 1) * step
        top = a + step * 0.24
        panel(m, [(a, y0, z), (a, y1, z), (top, y1, z + rise), (top, y0, z + rise)], (-1, 0, 0.35), 'glass', 60)
        slope(m, [(b, y1, z), (b, y0, z), (top, y0, z + rise), (top, y1, z + rise)], 'slate')
        for y, out in ((y0, -1), (y1, 1)):
            m.face([(a, y, z), (b, y, z), (top, y, z + rise)], (0, out, 0), [spot(m, 'brick', *q) for q in ((0, 1), (1, 1), (0.25, 0.3))])


def heap(m, x, y, w, d, high):
    """Coal."""
    hipped(m, x, y, w, d, 0.2, high, 'heap', None, 0)


def foundry(m, dice):
    """Weaving sheds or a foundry: saw-tooth roofs, a boiler house and two stacks."""
    m.ground(FULL, 'roofs')
    shell(m, -0.4, -0.9, 7.6, 4.6, 0.2, 3.1, 'mill', 'mill')
    sawtooth(m, -4.2, 3.4, -3.2, 1.4, 3.1, 5)
    shell(m, -2.3, 2.25, 3.8, 1.7, 0.2, 3.4, 'red', 'loading')
    pitched(m, -2.3, 2.25, 3.8, 1.7, 3.4, 0.9, 'old', 'red')
    pots(m, -3.4, 2.25, 3.8, 5.0, 0.44, 0.7)
    shell(m, 1.5, 2.2, 2.4, 1.5, 0.2, 2.3, 'mill')
    pitched(m, 1.5, 2.2, 2.4, 1.5, 2.3, 0.7, 'tin', 'dark')
    stack(m, 3.85, 2.3, 17.0, 0.56)
    stack(m, 3.95, -2.7, 13.0, 0.48)
    if not m.far:
        for x in (0.2, 2.0):
            block(m, x, -0.9, 0.5, 0.5, 3.4, 4.9, 'iron', 'soot')
        yard_wall(m, (0.0, 3.35), (3.0, 3.35))


def mill(m, dice):
    """A cotton mill of six floors, with its stair tower, engine house and stack."""
    m.ground(FULL, 'roofs')
    shell(m, -0.3, -1.3, 8.4, 3.6, 0.2, 7.0, 'mill', 'mill')
    cornice(m, -0.3, -1.3, 8.4, 3.6, 7.0, 'dark', 0.3, 0.1)
    for x in (-2.4, 0.4) if not m.far else (-1.0,):
        pitched(m, x, -1.3, 2.2 if not m.far else 5.0, 1.7, 7.3, 0.7, 'glass', 'iron')
    shell(m, -3.4, 1.0, 1.9, 1.6, 0.2, 9.2, 'red')
    cornice(m, -3.4, 1.0, 1.9, 1.6, 9.2, 'stone', 0.3, 0.12)
    block(m, -3.4, 1.0, 1.3, 1.1, 9.5, 10.5, 'plates', 'iron')
    shell(m, 0.6, 1.7, 3.8, 2.4, 0.2, 2.9, 'red', 'market')
    hipped(m, 0.6, 1.7, 3.8, 2.4, 2.9, 1.0, 'lights')
    stack(m, 3.7, 2.2, 19.5, 0.64, 3.0)
    if not m.far:
        block(m, 3.0, -1.3, 1.2, 1.5, 7.3, 8.1, 'dark', 'lead')
        heap(m, -2.2, 2.7, 1.8, 1.1, 0.8)


def gasholder(m, x, y, r, high, frame):
    """An iron gas tank that rises in its ring of columns."""
    if not m.far:
        m.lathe(x, y, [(0.2, r * 1.04), (0.75, r * 1.04)], 'dark', 0, 10, cap='soot')
    drum(m, x, y, r * 0.92, 0.2 if m.far else 0.75, high, 'plates', 10, 20)
    m.lathe(x, y, [(high, r * 0.92), (high + 0.4, r * 0.3)], 'rust', 15, 10, cap='rust')
    if m.far:
        return
    for k in range(6):
        px, py = x + r * math.cos((k + 0.5) * math.tau / 6), y + r * math.sin((k + 0.5) * math.tau / 6)
        for a, b, out in sides(m, px, py, 0.17, 0.17):
            upright(m, a, b, 0.2, frame, out, 'iron')
        qx, qy = x + r * math.cos((k + 1.5) * math.tau / 6), y + r * math.sin((k + 1.5) * math.tau / 6)
        out = np.array(((px + qx) / 2 - x, (py + qy) / 2 - y, 0))
        for s in (1, -1):
            upright(m, (px, py), (qx, qy), frame - 0.32, frame - 0.1, s * out, 'iron')


def gasworks(m, dice):
    """Two gasholders and the retort house."""
    m.ground(FULL, 'roofs')
    gasholder(m, -2.75, 1.45, 1.85, 4.2, 6.2)
    gasholder(m, -2.95, -1.95, 1.4, 2.6, 4.8)
    shell(m, 2.2, -0.9, 3.0, 4.8, 0.2, 3.9, 'warehouse', 'loading')
    pitched(m, 2.2, -0.9, 3.0, 4.8, 3.9, 1.2, 'slate', 'dark', True)
    if not m.far:
        pitched(m, 2.2, -0.9, 0.8, 3.6, 5.1, 0.35, 'tin', 'iron', True)
        heap(m, 1.2, 2.5, 1.9, 1.3, 0.9)
    stack(m, 3.8, 2.4, 12.0, 0.46)


def goods_yard(m, dice):
    """The railway's warehouse, with wagons, coal and a crane in the yard."""
    m.ground(FULL, 'roofs')
    shell(m, 0, -2.0, 9.0, 2.7, 0.2, 5.0, 'warehouse', 'loading')
    pitched(m, 0, -2.0, 9.0, 2.7, 5.0, 1.1, 'lights', 'dark')
    m.flat(m.corners(0, 0.9, 9.2, 1.5), 0.23, 'gravel')
    if not m.far:
        for y in (0.6, 1.2):
            m.flat(m.corners(0, y, 9.2, 0.09), 0.27, 'iron')
        slope(m, [(-4.3, 0.1, 2.0), (4.3, 0.1, 2.0), (4.3, -0.65, 2.3), (-4.3, -0.65, 2.3)], 'tin')
        block(m, 1.2, 2.5, 0.8, 0.8, 0.2, 1.4, 'timber', 'tin')
        block(m, 1.2, 2.4, 0.2, 0.2, 1.4, 3.4, 'iron')
        block(m, 1.9, 2.4, 1.9, 0.16, 3.3, 3.5, 'iron')
        yard_wall(m, (-4.6, 3.35), (0.4, 3.35))
    for x, paint, top in ((-3.3, 'rust', 'heap'), (-1.2, 'timber', 'lead'), (0.9, 'timber', 'heap')):
        block(m, x, 0.9, 1.85, 0.85, 0.45, 1.25 if top == 'heap' else 1.55, paint, top)
    heap(m, -2.6, 2.5, 3.0, 1.3, 1.0)
    stack(m, 3.9, 2.4, 9.5, 0.42, 1.8)


def bottle(m, x, y, r, high):
    """A bottle kiln of sooty brick."""
    rings = [(0.2, r), (high * 0.32, r * 1.06), (high * 0.62, r * 0.66), (high * 0.82, r * 0.36), (high, r * 0.33)]
    m.lathe(x, y, rings[::2] if m.far else rings, 'dark', 0, 10, cap='soot')


def pottery(m, dice):
    """Potteries: three bottle kilns among low tiled workshops."""
    m.ground(FULL, 'roofs')
    for x, y, r, high in ((-2.9, 1.3, 1.45, 8.6), (0.5, 1.7, 1.3, 7.4), (3.2, 1.0, 1.4, 9.4)):
        bottle(m, x, y, r, high)
    shell(m, 0, -2.2, 9.0, 2.3, 0.2, 3.5, 'red', 'loading')
    pitched(m, 0, -2.2, 9.0, 2.3, 3.5, 1.0, 'tiles', 'red')
    for x in (-3.2, 0.2, 3.4) if not m.far else (0.2,):
        pots(m, x, -2.2, 4.0, 5.2, 0.44, 0.7)
    if not m.far:
        for x in (-1.2, 2.0):
            block(m, x, -0.4, 1.5, 1.1, 0.2, 1.5, 'brick', 'tin')
        yard_wall(m, (-4.6, 3.35), (4.6, 3.35))


def ironworks(m, dice):
    """Two blast furnaces with their charging bridge, blowing house and casting shed."""
    m.ground(FULL, 'roofs')
    for x in (-3.0, 0.2):
        m.lathe(x, -1.5, [(0.2, 1.5), (4.2, 1.25), (7.6, 0.85), (8.0, 1.15), (8.8, 1.1)][::1 if not m.far else 2], 'rust', 10, 10, cap='coal')
    shell(m, -1.4, 1.75, 6.2, 2.6, 0.2, 3.0, 'mill', 'mill')
    pitched(m, -1.4, 1.75, 6.2, 2.6, 3.0, 1.1, 'tin', 'dark')
    shell(m, 3.4, -1.7, 2.2, 3.2, 0.2, 5.2, 'red', 'market')
    hipped(m, 3.4, -1.7, 2.2, 3.2, 5.2, 1.0)
    stack(m, 3.7, 2.2, 15.0, 0.52)
    if not m.far:
        block(m, -0.6, -1.5, 6.0, 0.8, 8.0, 8.25, 'iron', 'tin')
        for x in (-1.4, 2.0):
            block(m, x, -1.5, 0.22, 0.22, 0.2, 8.0, 'iron')
        block(m, -1.4, -2.7, 0.9, 0.9, 0.2, 9.3, 'iron', 'tin')
        pitched(m, -1.4, 1.75, 5.0, 0.7, 3.95, 0.5, 'tin', 'iron')


# ---- The landmark of each size -------------------------------------------------------------------------------------------------

def tower_top(m, x, y, w, z, area='clock'):
    """Four clock faces, or four belfry openings, round a tower."""
    for a, b, out in sides(m, x, y, w, w):
        upright(m, a, b, z, z + w, out, area)


def market_hall(m, dice):
    """Stone arches round an iron and glass hall, with a clock turret."""
    m.ground(FULL, 'roofs')
    for a, b, out in sides(m, 0, 0, 9.0, 6.4):
        foot(m, a, b, 0.2, 2.6, out, 'market')
    cornice(m, 0, 0, 9.0, 6.4, 2.6, high=0.3, top='lead')
    for y in (-2.05, 2.05):
        pitched(m, 0, y, 8.8, 2.1, 2.9, 0.9, 'old', 'stone')
    for a, b, out in sides(m, 0, 0, 8.6, 2.2):
        upright(m, a, b, 2.9, 4.5, out, 'glass', 50)
    pitched(m, 0, 0, 8.6, 2.2, 4.5, 1.0, 'glass', 'stone', eaves=0.2)
    shell(m, 0, 2.55, 2.5, 1.5, 0.2, 4.4, 'grand', 'portal')
    pitched(m, 0, 2.3, 2.5, 2.0, 4.4, 0.9, 'slate', 'stone', True, 0.08)
    block(m, 0, 0, 1.6, 1.6, 4.9, 6.3, 'stone')
    tower_top(m, 0, 0, 1.3, 6.3)
    block(m, 0, 0, 1.6, 1.6, 7.6, 7.8, 'stone', 'lead')
    dome(m, 0, 0, [(7.8, 0.74), (8.4, 0.66), (8.9, 0.3), (9.2, 0.18), (10.0, 0.03)], 12)
    if not m.far:
        for x in (-4.2, 4.2):
            for y in (-2.9, 2.9):
                block(m, x, y, 0.7, 0.7, 2.6, 3.5, 'stone')
                spire(m, x, y, 0.7, 3.5, 0.7, 'lead', 4)


def aisle_roof(m, x0, x1, y0, y1, z0, z1):
    """The lean-to roof along one side of a church, from its eaves at `y0` up to the nave."""
    slope(m, [(x0, y0, z0), (x1, y0, z0), (x1, y1, z1), (x0, y1, z1)], 'old')
    for x, out in ((x0, -1), (x1, 1)):
        m.face([(x, y0, z0), (x, y1, z0), (x, y1, z1)], (out, 0, 0), [m.sheet.uv('stone', *q) for q in ((0, 1), (1, 1), (1, 0))])


def church(m, dice):
    """A town church black with soot: nave, aisles, and a steeple at the west end."""
    m.ground(FULL, 'lawn')
    m.flat(m.corners(0, 0, 9.0, 1.4), 0.23, 'gravel')
    for a, b, out in sides(m, 0.9, 0, 6.6, 5.0):
        foot(m, a, b, 0.2, 2.4, out, 'church')
    for s in (-1, 1):
        aisle_roof(m, -2.4, 4.2, s * 2.65, s * 1.4, 2.35, 3.1)
    for a, b, out in sides(m, 0.9, 0, 6.6, 2.8):
        foot(m, a, b, 3.0, 4.7, out, 'church')
    pitched(m, 0.9, 0, 6.6, 2.8, 4.7, 1.9, 'slate', 'stone')
    upright(m, (4.23, 0.85), (4.23, -0.85), 3.0, 4.7, (1, 0, 0), 'rose')
    x = -3.3
    for a, b, out in sides(m, x, 0, 2.2, 2.2):
        foot(m, a, b, 0.2, 2.9, out, 'portal' if out[0] < 0 else 'church')
        upright(m, a, b, 2.9, 5.2, out, 'stone')
        upright(m, a, b, 5.2, 7.4, out, 'louvre')
    block(m, x, 0, 2.45, 2.45, 7.4, 7.65, 'stone')
    if not m.far:
        block(m, x, 0, 2.35, 2.35, 2.85, 3.02, 'stone')
        block(m, x, 0, 2.35, 2.35, 5.05, 5.2, 'stone')
        for p in (-1, 1):
            for q in (-1, 1):
                block(m, x + p, q, 0.36, 0.36, 7.65, 8.3, 'stone')
                spire(m, x + p, q, 0.36, 8.3, 0.7, 'stone', 4)
                block(m, x + p * 1.05, q * 1.05, 0.4, 0.4, 0.2, 6.0, 'stone')
    spire(m, x, 0, 1.95, 7.65, 5.35, 'lead')
    for px, py in ((-1.2, 3.1), (4.45, 3.0), (2.0, -3.1), (4.4, -3.0)):
        if not m.far or py > 0:
            m.lathe(px, py, [(0.3, 0.26), (0.9, 0.34), (2.0, 0.04)], 'leaves', 0, 7)
    if not m.far:
        for px, py in ((0.4, 3.0), (1.0, 3.15), (1.7, 3.0), (2.4, 3.15), (3.0, 3.0), (0.2, -3.0), (0.9, -3.15), (3.0, -3.0)):
            block(m, px, py, 0.3, 0.1, 0.2, 0.62, 'stone')


def pavilion(m, x, y, w, z0, z1, rise, face='grand', d=None):
    """A corner of a public building, a little taller than the rest, with a steep roof."""
    d = d or w
    shell(m, x, y, w, d, z0, z1, face, 'office')
    if not m.far:
        cornice(m, x, y, w, d, z1, high=0.24, out=0.1, top='lead')
    hipped(m, x, y, w, d, z1 + 0.2, rise, 'slate', 0, 0.04)


def clock_tower(m, x, y, w, z0, z1, face):
    """The shaft of a tower, its clock, and the open stage for the bells. Gives the height it ends at."""
    shell(m, x, y, w, w, z0, z1, face)
    cornice(m, x, y, w, w, z1, high=0.25, top='lead')
    tower_top(m, x, y, w, z1 + 0.25)
    z = z1 + 0.25 + w
    cornice(m, x, y, w, w, z, high=0.25, top='lead')
    tower_top(m, x, y, w * 0.84, z + 0.25, 'louvre')
    z += 0.25 + w * 0.84
    cornice(m, x, y, w * 0.84, w * 0.84, z, high=0.22, top='lead')
    if not m.far:
        for p in (-1, 1):
            for q in (-1, 1):
                px, py, base = x + p * w * 0.46, y + q * w * 0.46, z1 + 0.5 + w
                block(m, px, py, 0.3, 0.3, base, base + 0.7, 'stone')
                spire(m, px, py, 0.32, base + 0.7, 0.75, 'stone', 4)
    return z + 0.22


def guildhall(m, dice):
    """A town hall of striped brick, its clock tower to one side."""
    m.ground(FULL, 'roofs')
    shell(m, 0.6, -0.4, 7.4, 4.6, 0.2, 5.0, 'hotel', 'office')
    cornice(m, 0.6, -0.4, 7.4, 4.6, 5.0, high=0.24, top='lead')
    hipped(m, 0.6, -0.4, 7.2, 4.4, 5.24, 2.0, 'slate', 4.6, 0)
    for x in (0.7, 3.2):
        shell(m, x, 1.9, 1.9, 1.4, 0.2, 5.4, 'hotel', 'portal' if x < 1 else 'office', (2,))
        pitched(m, x, 1.4, 1.9, 2.4, 5.4, 1.3, 'slate', 'red', True, 0.08)
    for x in (-0.55, 1.95):
        dormer(m, x, 1.35, 5.5, (0, 1), 0.7, 0.75, 0.7)
    for x in (-0.8, 0.6, 2.0, 3.4):
        dormer(m, x, -2.1, 5.5, (0, -1), 0.7, 0.75, 0.7)
    for x in (-1.0, 1.9, 3.7):
        pots(m, x, -0.6 if x < 3 else -1.4, 6.2, 8.3, 0.5, 0.8)
    x, y = -3.0, 1.5
    z = clock_tower(m, x, y, 2.2, 0.2, 9.4, 'hotel')
    hipped(m, x, y, 1.85, 1.85, z, 18.0 - z - 0.7, 'slate', 0, 0.05)
    m.lathe(x, y, [(16.9, 0.16), (17.4, 0.12), (18.0, 0.02)], 'copper', 0, 6)
    if not m.far:
        block(m, 0.7, 2.95, 2.2, 0.7, 0.2, 0.45, 'stone')
    lamps(m, (-3.6, -1.6, 2.4, 4.0), 3.2)


def town_hall(m, dice):
    """The great town hall: a stone palace with four pavilions and a tall clock tower."""
    m.ground(FULL, 'roofs')
    shell(m, 0, -0.2, 8.2, 5.2, 0.2, 5.6, 'grand', 'office')
    cornice(m, 0, -0.2, 8.2, 5.2, 5.6, high=0.3)
    for y, look in ((1.35, 1), (-1.75, -1)):
        pitched(m, 0, y, 6.6, 1.9, 5.9, 1.25, 'slate', 'stone', eaves=0.05)
        for x in (-2.4, -1.6, 1.6, 2.4) if look > 0 else (-2.2, -1.1, 0, 1.1, 2.2):
            dormer(m, x, y + look * 0.72, 6.05, (0, look), 0.6, 0.62, 0.6)
    for x in (-3.7, 3.7):
        for y in (-2.3, 1.9):
            pavilion(m, x, y, 1.9, 0.2, 6.5, 2.2)
    shell(m, 0, 2.3, 3.4, 1.2, 1.3, 6.2, 'grand', None, (2,))
    foot(m, (-1.7, 2.6), (1.7, 2.6), 0.2, 1.4, (0, 1, 0), 'portal')
    pitched(m, 0, 2.0, 3.4, 1.8, 6.2, 1.0, 'slate', 'stone', True, 0.08)
    if not m.far:
        for x in (-1.55, -0.55, 0.55, 1.55):
            m.lathe(x, 3.1, [(0.4, 0.16), (3.4, 0.13)], 'stone', 0, 6)
        block(m, 0, 2.95, 3.6, 0.62, 3.4, 3.8, 'stone', 'lead')
        block(m, 0, 3.05, 4.0, 0.8, 0.2, 0.42, 'stone')
        block(m, 0, -0.2, 8.45, 5.45, 3.5, 3.64, 'stone')
        for x in (-2.0, 2.0):
            pots(m, x, -0.2, 5.9, 8.0, 0.8, 0.46)
    lamps(m, (-4.4, -2.6, 2.6, 4.4), 3.25)
    z = clock_tower(m, 0, 0.6, 2.5, 5.9, 11.9, 'grand')
    dome(m, 0, 0.6, [(z, 1.02), (z + 0.8, 0.98), (z + 1.6, 0.62), (z + 1.9, 0.34), (z + 2.6, 0.32), (z + 2.8, 0.4), (22.0, 0.02)], 12)


def corn_exchange(m, dice):
    """A stone hall with a portico under a lead dome."""
    m.ground(FULL, 'roofs')
    shell(m, 0, -0.3, 7.6, 4.8, 0.2, 4.4, 'grand', 'office')
    cornice(m, 0, -0.3, 7.6, 4.8, 4.4)
    block(m, 0, 2.55, 4.2, 1.0, 0.2, 0.55, 'stone')
    block(m, 0, 2.5, 4.0, 1.0, 3.9, 4.4, 'stone', 'lead')
    pitched(m, 0, 2.2, 4.0, 1.7, 4.4, 1.0, 'old', 'stone', True, 0.05)
    if not m.far:
        for x in (-1.8, -1.1, -0.4, 0.4, 1.1, 1.8):
            m.lathe(x, 2.8, [(0.55, 0.17), (3.9, 0.14)], 'stone', 0, 7)
        for x in (-3.2, 3.2):
            for y in (-2.1, 1.5):
                pots(m, x, y, 4.68, 5.6, 0.5, 0.5, 'stone')
    drum(m, 0, -0.4, 1.95, 4.68, 6.1, 'louvre')
    m.lathe(0, -0.4, [(6.1, 2.15), (6.3, 2.1), (7.3, 1.85), (8.1, 1.3), (8.6, 0.5), (9.4, 0.42), (10.2, 0.03)][::1 if not m.far else 3], 'lead', 20, 12)


def moot_hall(m, dice):
    """The old town hall: red brick on open arches, a steep tiled roof and a wooden clock turret."""
    m.ground(FULL, 'roofs')
    shell(m, 0, 0, 7.4, 4.6, 0.2, 4.3, 'red', 'market', high=1.8)
    pitched(m, 0, 0, 7.4, 4.6, 4.3, 2.3, 'tiles', 'red')
    pitched(m, 0, 1.3, 2.4, 2.4, 4.3, 1.5, 'tiles', 'red', True)
    if not m.far:
        for x in (-2.5, 2.5):
            for look in (-1, 1):
                dormer(m, x, look * 1.7, 4.8, (0, look), 0.8, 0.8, 1.0)
        for x in (-3.3, 3.3):
            pots(m, x, 0, 6.0, 7.6, 0.5, 0.9)
    block(m, 0, 0, 1.6, 1.6, 5.4, 6.8, 'stone')
    tower_top(m, 0, 0, 1.25, 6.8)
    dome(m, 0, 0, [(8.05, 0.85), (8.3, 0.78), (8.8, 0.36), (9.1, 0.24), (10.0, 0.02)], 8)
    lamps(m, (-4.2, -2.6, 2.6, 4.2), 3.1)


def waterworks(m, dice):
    """The town's water tower, an iron tank on eight brick sides, beside its pumping hall."""
    m.ground(FULL, 'lawn')
    m.flat(m.corners(0, 0.4, 9.2, 5.6), 0.23, 'gravel')
    x = -2.6
    drum(m, x, 0, 1.75, 0.2, 4.6, 'louvre', 8)
    drum(m, x, 0, 1.75, 4.6, 7.8, 'brick', 8)
    m.lathe(x, 0, [(7.8, 1.75), (8.3, 2.1), (8.31, 2.1)], 'stone', 0, 8)
    drum(m, x, 0, 2.08, 8.3, 10.6, 'plates', 8, 20)
    m.lathe(x, 0, [(10.6, 2.18), (12.2, 0.55), (12.7, 0.5), (13.4, 0.03)], 'slate', 0, 8)
    shell(m, 2.0, -0.4, 4.8, 3.8, 0.2, 3.9, 'hotel', 'mill')
    pitched(m, 2.0, -0.4, 4.8, 3.8, 3.9, 1.5, 'tiles', 'red')
    stack(m, 4.1, 2.6, 11.0, 0.44, 1.8)
    if not m.far:
        block(m, 2.0, -0.4, 2.6, 0.8, 5.1, 5.9, 'louvre', 'lead')
        shell(m, 1.6, 2.1, 2.0, 1.2, 0.2, 2.8, 'hotel', 'portal', (2,))
        pitched(m, 1.6, 1.9, 2.0, 1.6, 2.8, 0.8, 'tiles', 'red', True)
    for y in (-2.6, 2.6):
        tree(m, -4.0, y, 0.7)


def clock_square(m, dice):
    """A clock tower alone in its market place, an iron shed on each side."""
    m.ground(FULL, 'roofs')
    block(m, 0, 0, 2.6, 2.6, 0.2, 0.6, 'stone')
    for a, b, out in sides(m, 0, 0, 1.9, 1.9):
        foot(m, a, b, 0.6, 2.4, out, 'portal', 1)
        front(m, a, b, 2.4, 6.7, out, 'office')
    cornice(m, 0, 0, 1.9, 1.9, 6.7, high=0.25, top='lead')
    tower_top(m, 0, 0, 1.8, 6.95)
    cornice(m, 0, 0, 1.8, 1.8, 8.75, high=0.25, top='lead')
    tower_top(m, 0, 0, 1.4, 9.0, 'louvre')
    spire(m, 0, 0, 1.6, 10.4, 3.2, 'copper', 4)
    for x in (-3.3, 3.3):
        for a, b, out in sides(m, x, 0, 2.4, 6.0):
            foot(m, a, b, 0.2, 2.0, out, 'market')
        vault(m, x, 0, 2.6, 6.2, 2.0, 1.0, 'tin', True, 10)
    lamps(m, (-1.4, 1.4), 2.9)
    lamps(m, (-1.4, 1.4), -2.9)


def minster(m, dice):
    """A great church of black stone: two western spires, a high nave and a crossing."""
    m.ground(FULL, 'roofs')
    for a, b, out in sides(m, 1.0, 0, 7.2, 4.8):
        foot(m, a, b, 0.2, 2.9, out, 'church')
    for s in (-1, 1):
        aisle_roof(m, -2.6, 4.6, s * 2.55, s * 1.4, 2.85, 3.8)
    for a, b, out in sides(m, 0.9, 0, 7.4, 2.9):
        foot(m, a, b, 3.6, 6.2, out, 'church')
    pitched(m, 0.9, 0, 7.4, 2.9, 6.2, 2.0, 'slate', 'stone')
    for a, b, out in sides(m, 1.9, 0, 2.2, 6.6):
        foot(m, a, b, 0.2, 5.9, out, 'church')
    pitched(m, 1.9, 0, 2.2, 6.6, 5.9, 1.9, 'slate', 'stone', True)
    m.lathe(1.9, 0, [(7.6, 0.4), (10.6, 0.02)], 'lead', 10, 8)
    foot(m, (-3.6, -0.8), (-3.6, 0.8), 0.2, 3.4, (-1, 0, 0), 'portal', 1)
    upright(m, (-3.6, -0.8), (-3.6, 0.8), 3.4, 5.4, (-1, 0, 0), 'rose')
    for y in (-1.75, 1.75):
        for a, b, out in sides(m, -3.5, y, 2.1, 2.1):
            foot(m, a, b, 0.2, 3.6, out, 'church')
            foot(m, a, b, 3.6, 6.8, out, 'church', 2)
            upright(m, a, b, 6.8, 9.6, out, 'louvre')
        block(m, -3.5, y, 2.35, 2.35, 9.6, 9.85, 'stone')
        spire(m, -3.5, y, 1.8, 9.85, 8.4 if y < 0 else 7.7, 'lead')
        if not m.far:
            for z in (3.5, 6.7):
                block(m, -3.5, y, 2.25, 2.25, z, z + 0.16, 'stone')
            for p in (-1, 1):
                for q in (-1, 1):
                    spire(m, -3.5 + p, y + q, 0.4, 9.85, 1.5, 'stone', 4)


def exhibition_hall(m, dice):
    """A great hall of iron and glass between two stone towers."""
    m.ground(FULL, 'roofs')
    for a, b, out in sides(m, 0, -0.4, 9.0, 5.8):
        foot(m, a, b, 0.2, 3.0, out, 'market')
    cornice(m, 0, -0.4, 9.0, 5.8, 3.0, high=0.3, top='lead')
    for a, b, out in sides(m, 0, -0.4, 8.6, 4.6):
        upright(m, a, b, 3.3, 5.2, out, 'glass', 50)
    vault(m, 0, -0.4, 8.6, 4.6, 5.2, 2.7)
    vault(m, 0, 0.0, 3.4, 6.0, 5.2, 3.6, across=True)
    for a, b, out in sides(m, 0, 0, 3.4, 6.0)[::2]:
        upright(m, a, b, 3.3, 5.2, out, 'glass', 50)
    for x in (-3.4, 3.4):
        shell(m, x, 2.2, 2.0, 2.0, 0.2, 9.4, 'office', 'portal')
        cornice(m, x, 2.2, 2.0, 2.0, 9.4, high=0.25, top='lead')
        tower_top(m, x, 2.2, 1.8, 9.65, 'louvre')
        cornice(m, x, 2.2, 1.8, 1.8, 11.45, high=0.25, top='lead')
        hipped(m, x, 2.2, 1.9, 1.9, 11.7, 3.4, 'slate', 0, 0.06)
        m.lathe(x, 2.2, [(14.7, 0.22), (15.4, 0.2), (17.0, 0.02)], 'copper', 10, 6)
    if not m.far:
        block(m, 0, 3.05, 4.4, 0.6, 0.2, 0.45, 'stone')
        block(m, 0, -0.4, 8.2, 0.5, 7.85, 8.15, 'iron', 'tin')


def law_courts(m, dice):
    """The courts: a stone palace under a great copper dome on a ring of columns."""
    m.ground(FULL, 'roofs')
    shell(m, 0, -0.3, 9.0, 5.6, 0.2, 5.8, 'office', 'office')
    cornice(m, 0, -0.3, 9.0, 5.6, 5.8, high=0.35)
    block(m, 0, 2.95, 5.0, 0.8, 0.2, 0.7, 'stone')
    block(m, 0, 2.85, 4.8, 0.9, 5.2, 5.8, 'stone', 'lead')
    pitched(m, 0, 2.4, 4.8, 1.8, 5.8, 1.2, 'old', 'stone', True, 0.05)
    if not m.far:
        for x in (-2.2, -1.32, -0.44, 0.44, 1.32, 2.2):
            m.lathe(x, 3.1, [(0.7, 0.2), (5.2, 0.16)], 'stone', 0, 7)
        for x in (-3.9, 3.9):
            for y in (-2.5, 1.9):
                drum(m, x, y, 0.55, 6.15, 7.2, 'louvre', 6)
                m.lathe(x, y, [(7.2, 0.65), (7.7, 0.5), (8.4, 0.03)], 'copper', 20, 6)
        block(m, 0, -0.3, 9.2, 5.8, 3.45, 3.6, 'stone')
    block(m, 0, -0.4, 5.0, 4.9, 6.1, 7.3, 'stone', 'lead')
    m.lathe(0, -0.4, [(7.3, 2.3), (7.9, 2.3)], 'stone', 0, 14)
    drum(m, 0, -0.4, 2.15, 7.9, 10.6, 'louvre', 14)
    m.lathe(0, -0.4, [(10.6, 2.45), (10.95, 2.45), (10.96, 2.2), (11.8, 2.2)], 'stone', 0, 14)
    m.lathe(0, -0.4, [(11.8, 2.2), (13.4, 2.0), (14.8, 1.5), (15.8, 0.85), (16.1, 0.6)][::1 if not m.far else 2], 'copper', 20, 14, cap='copper')
    drum(m, 0, -0.4, 0.55, 16.0, 17.8, 'louvre', 8)
    m.lathe(0, -0.4, [(17.8, 0.72), (18.5, 0.56), (19.2, 0.18), (21.4, 0.02)], 'copper', 20, 8)


def terminus(m, dice):
    """The great station: a glass train hall behind yellow brick, and a tall square campanile."""
    m.ground(FULL, 'roofs')
    for a, b, out in sides(m, 0, -1.1, 9.2, 4.6):
        foot(m, a, b, 0.2, 3.4, out, 'market')
    vault(m, 0, -1.1, 9.2, 4.6, 3.4, 3.7)
    shell(m, 1.0, 2.0, 7.2, 1.9, 0.2, 5.6, 'stock', 'market', high=1.8)
    cornice(m, 1.0, 2.0, 7.2, 1.9, 5.6, high=0.3)
    for x in (0.1, 3.4):
        shell(m, x, 2.2, 1.9, 2.0, 0.2, 7.2, 'stock', 'portal')
        hipped(m, x, 2.2, 1.9, 2.0, 7.2, 1.4, 'tiles', 0, 0.2)
    x, y, w = -3.2, 1.8, 2.5
    shell(m, x, y, w, w, 0.2, 12.4, 'stock', 'portal')
    cornice(m, x, y, w, w, 12.4, high=0.3, top='lead')
    tower_top(m, x, y, w, 12.7)
    cornice(m, x, y, w, w, 15.2, high=0.3, out=0.2, top='lead')
    tower_top(m, x, y, w * 0.86, 15.5, 'louvre')
    cornice(m, x, y, w * 0.86, w * 0.86, 17.65, 'stone', 0.25, 0.2, 'lead')
    hipped(m, x, y, w, w, 17.9, 2.1, 'tiles', 0, 0.1)
    m.lathe(x, y, [(19.6, 0.4), (20.4, 0.36), (22.2, 0.02)], 'copper', 10, 6)
    if not m.far:
        block(m, 0, -1.1, 8.8, 0.6, 7.0, 7.4, 'iron', 'tin')
        for z in (4.6, 8.4):
            block(m, x, y, w + 0.16, w + 0.16, z, z + 0.18, 'stone')
        for p in (-1, 1):
            for q in (-1, 1):
                block(m, x + p * 1.2, y + q * 1.2, 0.32, 0.32, 15.5, 17.0, 'stone')
    lamps(m, (-1.2, 1.7, 4.5), 3.35)


# ---- Open ground -----------------------------------------------------------------------------------------------------------------

def bandstand(m, dice):
    """A public garden with a bandstand, bought by a mill owner."""
    m.ground(FULL, 'lawn')
    for w, d in ((9.2, 0.8), (0.8, 6.6), (3.6, 3.6)):
        m.flat(m.corners(0, 0, w, d, math.pi / 4 if w == d else 0), 0.23 + 0.01 * (w == d), 'gravel')
    m.lathe(0, 0, [(0.2, 1.1), (0.55, 1.1)], 'stone', 0, 8, cap='timber')
    if not m.far:
        for k in range(8):
            block(m, math.cos(k * math.tau / 8), math.sin(k * math.tau / 8), 0.09, 0.09, 0.55, 2.0, 'iron')
    m.lathe(0, 0, [(2.0, 1.28), (2.45, 0.6), (2.9, 0.16), (3.3, 0.03)], 'copper', 10, 8)
    for x, y, r in ((-3.4, -2.2, 0.85), (-2.6, 2.3, 0.75), (3.3, 2.1, 0.9), (2.5, -2.3, 0.7), (3.9, -0.95, 0.6), (-3.9, 1.0, 0.6)):
        if not m.far or r > 0.7:
            tree(m, x, y, r)


def square(m, dice):
    """A paved square with a statue's column and plane trees along two sides."""
    m.ground(FULL, 'roofs')
    m.flat(m.corners(0, 0, 5.4, 3.6), 0.23, 'lawn')
    m.flat(m.corners(0, 0, 2.2, 3.6), 0.25, 'gravel')
    block(m, 0, 0, 1.2, 1.2, 0.2, 0.8, 'stone')
    m.lathe(0, 0, [(0.8, 0.3), (3.9, 0.23), (4.0, 0.4), (4.2, 0.4)], 'stone', 0, 8, cap='stone')
    m.lathe(0, 0, [(4.2, 0.2), (4.7, 0.23), (4.95, 0.1), (5.2, 0.02)], 'copper', 0, 6)
    for x in (-3.8, -1.9, 1.9, 3.8):
        for y in (-2.6, 2.6):
            if not m.far or abs(x) > 2:
                tree(m, x, y, 0.72)


def cemetery(m, dice):
    """A burial ground with dark yews and rows of stones."""
    m.ground(FULL, 'lawn')
    m.flat(m.corners(0, 0, 9.2, 0.7), 0.23, 'gravel')
    shell(m, 3.2, -1.9, 2.4, 1.7, 0.2, 2.1, 'office', 'church')
    pitched(m, 3.2, -1.9, 2.4, 1.7, 2.1, 1.1, 'slate', 'stone')
    for x, y, high in ((-4.0, -2.6, 2.6), (-4.1, 2.5, 2.9), (0.9, -2.7, 2.4), (4.1, 2.6, 2.8), (1.4, 0.9, 2.2), (-0.4, 2.8, 2.5)):
        if not m.far or high > 2.4:
            m.lathe(x, y, [(0.2, 0.3), (0.9, 0.5), (high, 0.04)][::1 if not m.far else 2], 'leaves', 0, 7)
    if m.far:
        return
    for x in np.arange(-3.4, 4.0, 0.72):
        for y in (-2.0, -1.1, 1.3, 2.1):
            if (y > 0 or x < 1.6) and dice.random() < 0.8:
                high = 0.2 + dice.uniform(0.35, 0.62)
                for a, b, out in sides(m, x, y, 0.1, 0.34)[1::2]:
                    upright(m, a, b, 0.2, high, out, 'stone')
    yard_wall(m, (-4.6, -3.38), (4.6, -3.38), 0.8)
    yard_wall(m, (-4.6, 3.38), (4.6, 3.38), 0.8)


LOTS = [(name, 'peak', FULL, make) for name, make in (
    ('peak-0', market_hall), ('peak-0b', corn_exchange), ('peak-0c', moot_hall), ('peak-1', church), ('peak-1b', waterworks), ('peak-1c', clock_square),
    ('peak-2', guildhall), ('peak-2b', minster), ('peak-2c', exhibition_hall), ('peak-3', town_hall), ('peak-3b', law_courts), ('peak-3c', terminus))]
LOTS += [(name, 'works', FULL, make) for name, make in (
    ('foundry', foundry), ('mill', mill), ('gasworks', gasworks), ('goods-yard', goods_yard), ('pottery', pottery), ('ironworks', ironworks))]
LOTS += [(name, 'block', HALF, make) for name, make in (
    ('tenement', tenement), ('print-works', print_works), ('school', school), ('bank', bank), ('warehouse', warehouse), ('court', tenement_court),
    ('theatre', theatre), ('brewery', brewery), ('counting-house', counting_house), ('store', store), ('grain-store', grain_store),
    ('mansions', mansions), ('hotel', hotel), ('exchange', exchange), ('insurance', insurance))]
LOTS += [(name, 'block', QUARTER, make) for name, make in (
    ('terrace', terrace), ('stepped', stepped), ('attics', attics), ('gablets', gablets), ('gable-ends', gable_ends), ('corner-shop', corner_shop),
    ('tiled-row', tiled_row), ('villa', villa), ('cottage', cottage))]
# The chapel stands with the gardens, which are fewer than the houses: a city needs only a few.
LOTS += [(name, 'garden', QUARTER, make) for name, make in (('allotment', back_garden), ('coal-yard', coal_yard), ('green', green), ('chapel', chapel))]
LOTS += [('bandstand', 'park', FULL, bandstand), ('square', 'park', FULL, square), ('cemetery', 'park', FULL, cemetery)]

# The Industrial city is one of mills, kilns and cottages. The Machine city has gasworks, ironworks and hotels.
EARLY = {'mill', 'pottery', 'tenement', 'brewery', 'grain-store', 'cottage', 'villa', 'tiled-row'}
LATE = {'gasworks', 'ironworks', 'theatre', 'store', 'mansions', 'hotel', 'insurance', 'terrace', 'attics', 'corner-shop'}
