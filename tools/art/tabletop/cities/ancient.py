"""The Ancient Age: flat houses of mud brick, thatched huts and halls, granaries, and in a large city a stepped temple.

The painted sheet has a tile of `walls`, sixteen plastered fronts with their doors and windows, one of `thatch`, its straw
running down, and one of `mud`, for flat roofs and the temple's bricks. The planner lays the houses along lanes (`plan.rs`)."""
import math

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

from kit import TILE

FINE = 2
rng = np.random.default_rng(31)
COLOURS = dict(olive=(112, 118, 78), palm=(98, 112, 62), trunk=(112, 86, 60), beam=(104, 78, 54), reed=(178, 154, 104), earth=(166, 140, 104),
               clay=(168, 106, 74), dark=(58, 46, 38), stone=(172, 160, 138), crop=(132, 134, 78), water=(92, 112, 112))
# The walls are darker than the roofs above them, or a house is a pale spot from further off.
MUD, PALE, WARM, DUN = (172, 140, 102), (208, 190, 158), (152, 104, 74), (140, 120, 96)
# No two pits give the same clay, so each coat has a roof of its own: straw, lime, red earth and ash. They are told apart from far off.
ROOFS = (212, 182, 138), (232, 216, 182), (186, 134, 94), (170, 150, 122)


# ---- Paint -----------------------------------------------------------------------------------------------------------------

def field(wide, high, x, y):
    small = Image.fromarray(rng.normal(0, 1, (max(2, high // y), max(2, wide // x))).astype('f4'))
    n = np.array(small.resize((wide, high), Image.BICUBIC))
    return n / n.std()


def plaster(wide, high, colour, bare=0.0):
    """Mud plaster laid on by hand. Some of it is gone (`bare`) and shows the bricks."""
    y, x = np.mgrid[:high, :wide]
    n = 1 + 0.05 * field(wide, high, 40, 34) + 0.035 * field(wide, high, 9, 60) + rng.normal(0, 0.02, (high, wide))
    out = np.array(colour, float) * n[..., None]
    row = y // 12
    joint = (y % 12 < 2) | ((x + row % 2 * 13) % 26 < 2)
    brick = np.array(colour, float) * 0.84 * np.where(joint, 0.72, 1 + 0.05 * field(wide, high, 26, 12))[..., None]
    gone = field(wide, high, 46, 30) > 2.4 - 2 * bare
    return Image.fromarray(np.where(gone[..., None], brick, out).clip(0, 255).astype('u1'))


def front(k):
    """One wall, 256 pixels each way: its beams along the top, then a door, windows, both or nothing."""
    colour = [MUD, PALE, WARM, DUN][k // 4]
    im = plaster(256, 256, colour, [0.15, 0, 0.45, 0.3][k // 4])
    d = ImageDraw.Draw(im)
    dark, wood = (44, 34, 28), (110, 80, 52)
    d.rectangle((0, 0, 256, 9), fill=tuple(int(c * 1.07) for c in colour))
    for x in range(14, 256, 34):
        d.ellipse((x, 26, x + 13, 39), fill=wood)
        d.line((x + 2, 42, x + 2, 66), fill=tuple(int(c * 0.78) for c in colour), width=7)
    if k % 4 in (0, 1):
        x = 98 if k % 4 == 0 else 46
        d.rectangle((x - 8, 108, x + 66, 118), fill=wood)
        d.rectangle((x, 119, x + 58, 256), fill=dark)
        if k // 4 != 2:
            d.rectangle((x + 4, 126, x + 54, 256), fill=(104, 54, 40) if k // 4 == 1 else (96, 74, 50))
            for y in range(140, 256, 22):
                d.line((x + 4, y, x + 54, y), fill=(66, 44, 34), width=4)
    for x in {0: (24, 200), 1: (156, 206), 2: (60, 168), 3: ()}[k % 4]:
        d.rectangle((x - 5, 90, x + 33, 97), fill=wood)
        d.rectangle((x, 98, x + 28, 134), fill=dark)
    # Splashed by the rain along the foot.
    a = np.array(im, float)
    a[196:] *= np.linspace(1, 0.76, 60)[:, None, None]
    return Image.fromarray(a.clip(0, 255).astype('u1'))


def walls():
    im = Image.new('RGB', (1024, 1024))
    for k in range(16):
        im.paste(front(k), (k % 4 * 256, k // 4 * 256))
    return im.resize((TILE, TILE), Image.LANCZOS)


def thatch():
    """Bundles of straw in courses, greyed by the weather, darker under each course. The upper half is new, the lower one old."""
    n = TILE * FINE
    y, x = np.mgrid[:n, :n]
    wave = y + 7 * field(n, n, 40, 60)
    course = wave % 86 / 86
    shade = 0.86 + 0.22 * course + 0.12 * field(n, n, 3, 60) + 0.06 * field(n, n, 60, 50)
    grey = (field(n, n, 90, 80)[..., None] > 0.6) * np.array((-14, -10, 2.))
    straw = np.where(y[..., None] < n // 2, (230, 194, 126.), (178, 150, 108.))
    return Image.fromarray(((straw + grey) * shade[..., None]).clip(0, 255).astype('u1')).resize((TILE, TILE), Image.LANCZOS)


def mud():
    """The left half is flat roofs, trodden and patched, one above the other for each coat; the right one bare brick in courses."""
    n = TILE * FINE
    roofs = [np.array(plaster(n // 2, n // 4, colour), float) for colour in ROOFS]
    roof = np.concatenate(roofs) * (1 + 0.05 * field(n // 2, n, 26, 26))[..., None]
    y, x = np.mgrid[:n, :n // 2]
    joint = (y % 20 < 3) | ((x + y // 20 % 2 * 20) % 40 < 3)
    brick = np.array((178, 140, 100.)) * (np.where(joint, 0.76, 1) * (1 + 0.06 * field(n // 2, n, 40, 20) + 0.05 * field(n // 2, n, 90, 120)))[..., None]
    return Image.fromarray(np.concatenate([roof, brick], 1).clip(0, 255).astype('u1')).resize((TILE, TILE), Image.LANCZOS)


WALLS = dict(walls=walls(), thatch=thatch(), mud=mud())


# ---- Parts -----------------------------------------------------------------------------------------------------------------

DOOR, SIDE, WINDOWS, BLANK = range(4)


def patch(m, k):
    x, y = k % 4 / 4, k // 4 / 4
    return lambda u, v: m.sheet.uv('walls', x + 0.006 + u * 0.238, y + 0.006 + v * 0.238)


def piece(m, tile, x0, y0, x1, y1):
    return lambda u, v: m.sheet.uv(tile, x0 + u * (x1 - x0), y0 + v * (y1 - y0))


def room(m, x, y, w, d, high, coat=0, door=DOOR, z=0, foot=0.6, roof='flat', rest=(WINDOWS, BLANK, SIDE)):
    """Four walls that lean in a little, and a flat roof behind a low rim. `coat` is the plaster, 0 to 3."""
    low, top = m.corners(x, y, w, d), m.corners(x, y, w * 0.95, d * 0.95)
    # North, east, south, west: the front looks south.
    for k, face in enumerate((rest[0], rest[1], door, rest[2])):
        uv = patch(m, 4 * coat + face)
        p, q, r, s = low[k], low[(k + 1) % 4], top[(k + 1) % 4], top[k]
        out = ((0, -1), (1, 0), (0, 1), (-1, 0))[k]
        wide = min(1, math.dist(p, q) / 2.4)
        a, b = (0.5 - wide / 2, 0.5 + wide / 2) if face != SIDE else (0, wide)
        m.face([(*q, z - foot), (*p, z - foot), (*s, z + high), (*r, z + high)], (*out, 0), [uv(a, 1), uv(b, 1), uv(b, 0), uv(a, 0)])
    if roof != 'flat':
        return
    u0 = 0.02 + 0.2 * ((w * 7 + d) % 1)
    v0 = 0.25 * coat + 0.01
    uv = piece(m, 'mud', u0, v0, u0 + min(0.25, w / 14), v0 + min(0.23, d / 14))
    ends = ((0, 0), (1, 0), (1, 1), (0, 1))
    if m.far:
        m.face([(*p, z + high) for p in top], (0, 0, 1), [uv(*e) for e in ends])
        return
    inner = m.corners(x, y, w * 0.95 - 0.36, d * 0.95 - 0.36)
    sink = z + high - 0.2
    for k in range(4):
        p, q, r, s = top[k], top[(k + 1) % 4], inner[(k + 1) % 4], inner[k]
        out = ((0, 1), (-1, 0), (0, -1), (1, 0))[k]
        m.face([(*p, z + high), (*q, z + high), (*r, z + high), (*s, z + high)], (0, 0, 1), [uv(*e) for e in ends])
        m.face([(*s, z + high), (*r, z + high), (*r, sink), (*s, sink)], (*out, 0.1), [uv(*e) for e in ends], light=[100, 100, 70, 70])
    m.face([(*p, sink) for p in inner], (0, 0, 1), [uv(*e) for e in ends], light=[112] * 4)


# The coats of the houses whose straw has weathered.
OLD = (2, 3)


def thatched(m, x, y, w, d, high, rise, coat=0, door=DOOR, hip=0.0, over=0.28):
    """Four walls under a thatch with its ridge from east to west. `hip` is how far its ends slope in."""
    room(m, x, y, w, d, high, coat, door, roof=None)
    e, thick = m.corners(x, y, w + 2 * over, d + 2 * over), 0.22
    ridge = [(x - w / 2 - over + hip, y, high + rise), (x + w / 2 + over - hip, y, high + rise)]
    eave = high - 0.12
    u = min(0.9, (w + 2 * over) / 9)
    old = 0.5 * (coat in OLD)
    uv = piece(m, 'thatch', 0.04, 0.03 + old, 0.04 + u, 0.03 + old + min(0.45, math.hypot(d / 2 + over, rise) / 8))
    for (i, j), side in (((0, 1), -1), ((3, 2), 1)):
        m.face([(*e[i], eave), (*e[j], eave), ridge[1], ridge[0]], (0, side * rise, d / 2 + over),
               [uv(0, 1), uv(1, 1), uv(1 - hip / (w + 1), 0), uv(hip / (w + 1), 0)])
    for (i, j), top, side in (((0, 3), ridge[0], -1), ((1, 2), ridge[1], 1)):
        m.face([(*e[i], eave), (*e[j], eave), top], (side * rise, 0, max(hip, 0.02)), [uv(0, 1), uv(0.6, 1), uv(0.3, 0)])
    if not m.far:
        # The thick edge of the straw.
        for k in range(4):
            p, q = e[k], e[(k + 1) % 4]
            out = ((0, -1), (1, 0), (0, 1), (-1, 0))[k]
            m.face([(*p, eave - thick), (*q, eave - thick), (*q, eave), (*p, eave)], (*out, 0), [uv(0, 0.99), uv(1, 0.99), uv(1, 0.9), uv(0, 0.9)], light=[80, 80, 104, 104])


def hut(m, x, y, r, high, rise, dark=True, old=False):
    """A round hut: a ring of wattle and clay under a cone of straw."""
    sides = 6 if m.far else 10
    uv = piece(m, 'mud', 0.03, 0.52, 0.22, 0.72)
    at = lambda k, r, z: (x + r * math.cos(k / sides * math.tau + math.pi / 2), y + r * math.sin(k / sides * math.tau + math.pi / 2), z)
    way = lambda k, up: (math.cos(k / sides * math.tau + math.pi / 2), math.sin(k / sides * math.tau + math.pi / 2), up)
    straw = piece(m, 'thatch', 0.1, 0.04 + 0.5 * old, 0.9, 0.42 + 0.5 * old)
    out = r + 0.34
    for k in range(sides):
        m.face([at(k, r, -0.6), at(k + 1, r, -0.6), at(k + 1, r, high), at(k, r, high)], [way(k, 0), way(k + 1, 0), way(k + 1, 0), way(k, 0)], [uv(0, 1), uv(1, 1), uv(1, 0), uv(0, 0)])
        a, b, c = k / sides, (k + 1) / sides, (k + 0.5) / sides
        m.face([at(k, out, high - 0.16), at(k + 1, out, high - 0.16), (x, y, high + rise)], [way(k, out / rise), way(k + 1, out / rise), way(k + 0.5, out / rise)], [straw(a, 1), straw(b, 1), straw(c, 0)])
    if dark and not m.far:
        w = 0.36
        m.face([(x - w, y + r + 0.02, 0), (x + w, y + r + 0.02, 0), (x + w, y + r + 0.02, high * 0.8), (x - w, y + r + 0.02, high * 0.8)], (0, 1, 0), [m.sheet.uv('dark', 0.5, 0.5)] * 4)


def fence(m, points, high=0.5, paint='beam'):
    """A low wall or hurdle along some points, seen from both sides."""
    for a, b in zip(points, points[1:]):
        n = (b[1] - a[1], a[0] - b[0], 0)
        for s in (1, -1):
            m.face([(*a, -0.3), (*b, -0.3), (*b, high), (*a, high)], [s * v for v in n], [m.sheet.uv(paint, u, v) for u, v in ((0, 1), (1, 1), (1, 0), (0, 0))])


def jar(m, x, y, r=0.17, z=0):
    if not m.far:
        m.lathe(x, y, [(z, r * 0.5), (z + r * 1.5, r), (z + r * 2.6, r * 0.5)], 'clay', 20, 5)


def stairs(m, x, y, d, high, w=0.5):
    """A brick stair up a wall, from north to south."""
    uv = piece(m, 'mud', 0.55, 0.1, 0.7, 0.3)
    a, b = y + d / 2, y - d / 2
    if m.far:
        return
    m.face([(x - w / 2, a, 0), (x + w / 2, a, 0), (x + w / 2, b, high), (x - w / 2, b, high)], (0, high, d), [uv(0, 1), uv(1, 1), uv(1, 0), uv(0, 0)])
    for s in (-1, 1):
        m.face([(x + s * w / 2, a, -0.3), (x + s * w / 2, b, -0.3), (x + s * w / 2, b, high)], (s, 0, 0), [uv(0, 1), uv(1, 1), uv(1, 0)])


# ---- Lots ------------------------------------------------------------------------------------------------------------------

def flat(w, d, high, coat, door=DOOR, more=None):
    def make(m, dice):
        room(m, 0, 0, w, d, high, coat, door)
        if more:
            more(m)
    return make


def ell(coat, back):
    """Two rooms about a yard, whose wall closes the front."""
    def make(m, dice):
        room(m, -0.75, -0.45, 2.1, 2.3, back, coat, SIDE)
        room(m, 1.0, -0.75, 1.55, 1.7, 1.7, coat, BLANK)
        fence(m, [(0.35, 1.45), (1.75, 1.45), (1.75, 0.1)], 0.75, 'earth')
        jar(m, 1.3, 0.5)
        jar(m, 0.95, 0.4, 0.14)
    return make


def upper(coat):
    """A house with a room on its roof."""
    def make(m, dice):
        room(m, 0, 0, 3.1, 2.7, 1.8, coat)
        room(m, -0.55, -0.35, 1.75, 1.75, 1.5, coat, WINDOWS, z=1.6, foot=0)
        stairs(m, 1.76, 0.1, 2.0, 1.8, 0.4)
        jar(m, 0.95, 0.75, 0.15, 1.6)
    return make


def yard(w, d, coat, house):
    """A house at the back of its own walled yard, with a gap to come in by. `house` builds it about (x, y)."""
    def make(m, dice):
        x, y = w / 2, d / 2
        uv = piece(m, 'mud', 0.55, 0.6, 0.95, 0.66)
        for a, b in (((-x, -y), (x, -y)), ((x, -y), (x, y)), ((x, y), (0.5, y)), ((-0.5, y), (-x, y)), ((-x, y), (-x, -y))):
            n = (b[1] - a[1], a[0] - b[0], 0)
            for s in (1, -1):
                m.face([(*a, -0.4), (*b, -0.4), (*b, 0.8), (*a, 0.8)], [s * v for v in n], [uv(0, 1), uv(1, 1), uv(1, 0), uv(0, 0)])
        house(m, coat)
        if not m.far:
            m.tree(x - 0.75, y - 0.8, 0.5, 'olive', 0.35)
        jar(m, -x + 0.4, y - 0.45)
        jar(m, -x + 0.75, y - 0.35, 0.13)
    return make


def awning(m):
    """A mat on two poles before the door."""
    if m.far:
        return
    for z, n in ((1.35, 1), (1.33, -1)):
        m.face([(-1.0, 1.1, z + 0.25), (1.0, 1.1, z + 0.25), (1.0, 1.95, z), (-1.0, 1.95, z)], (0, 0.25 * n, n), [m.sheet.uv('reed', u, v) for u, v in ((0, 0), (1, 0), (1, 1), (0, 1))])
    for x in (-0.95, 0.95):
        m.box(x, 1.9, 0.09, 0.09, 0, 1.34, 'beam', None)


def straw(w, d, high, rise, coat, hip=0.0, more=None):
    def make(m, dice):
        thatched(m, 0, 0, w, d, high, rise, coat, hip=hip)
        if more:
            more(m)
    return make


def huts(*all_):
    def make(m, dice):
        for x, y, r in all_:
            hut(m, x, y, r, 1.0 + 0.25 * r, 0.75 + 0.75 * r, old=r < 0.9)
    return make


def granaries(m, dice):
    """Beehives of clay on a low floor."""
    m.box(0, 0, 3.3, 1.9, -0.5, 0.2, 'earth', 'earth')
    for x, r in ((-1.0, 0.62), (0.05, 0.55), (1.05, 0.6)):
        m.lathe(x, 0, [(0.2, r), (1.1, r * 0.92), (1.7, r * 0.55), (2.0, 0.12)], 'earth', 0, 8)


def hall(m, dice):
    """The chief's hall: long, thatched, with a porch on two posts, and a store beside it."""
    thatched(m, 0, -0.5, 6.4, 3.5, 2.1, 2.4, 0, hip=0.7)
    thatched(m, 0, 1.75, 2.5, 1.7, 1.75, 1.1, 0, over=0.2)
    if not m.far:
        for x in (-2.4, 2.4):
            m.box(x, 1.5, 0.16, 0.16, 0, 1.9, 'beam', None)
    jar(m, -2.9, 1.8)
    jar(m, -2.5, 2.0)


def palace(m, dice):
    """Rooms round a court, with a taller one over the gate."""
    room(m, 0, -2.4, 7.0, 1.9, 2.5, 1, WINDOWS)
    room(m, -2.7, 0.35, 1.7, 3.6, 2.1, 1, WINDOWS)
    room(m, 2.7, 0.35, 1.7, 3.6, 2.1, 1, WINDOWS)
    room(m, 0, 2.5, 7.0, 1.4, 1.9, 1, BLANK)
    room(m, 0, 2.5, 2.0, 1.7, 2.9, 1, DOOR)
    room(m, -2.3, -2.4, 1.7, 1.6, 1.4, 1, WINDOWS, z=2.3, foot=0)
    m.flat(m.corners(0, 0.2, 3.7, 3.3), 0.08, 'earth')
    if not m.far:
        m.tree(0.7, -0.2, 0.55, 'olive', 0.4)


def steps(m, base, stages, coat='mud'):
    """Bricks heaped in stages, each smaller than the last. Gives its top."""
    z, (w, d) = -0.8, base
    for high, inset in stages:
        low, top = m.corners(0, 0, w, d), m.corners(0, 0, w - 0.5, d - 0.5)
        for k in range(4):
            p, q, r, s = low[k], low[(k + 1) % 4], top[(k + 1) % 4], top[k]
            out = ((0, -1), (1, 0), (0, 1), (-1, 0))[k]
            uv = piece(m, 'mud', 0.52, 0.03, 0.52 + min(0.45, w / 26), 0.03 + min(0.3, (high - z) / 13))
            m.face([(*p, z), (*q, z), (*r, high), (*s, high)], (*out, 0.2), [uv(0, 1), uv(1, 1), uv(1, 0), uv(0, 0)])
            if not m.far and w > 4:
                # Buttresses, as every such temple had.
                many = 5
                for i in range(1, many):
                    f = i / many
                    x, y = (p[0] + (q[0] - p[0]) * f, p[1] + (q[1] - p[1]) * f)
                    m.box(x * 0.985, y * 0.985, 0.55, 0.55, z, high - 0.18, 'earth', 'earth', taper=0.7)
        uv = piece(m, 'mud', 0.03, 0.01, 0.45, 0.24)
        m.face([(*p, high) for p in top], (0, 0, 1), [uv(*e) for e in ((0, 0), (1, 0), (1, 1), (0, 1))])
        z, w, d = high, w - inset, d - inset
    return z


def temple(m, dice):
    """The stepped temple of a large city: three stages, a stair up the front and a white shrine on top."""
    top = steps(m, (12.6, 10.8), [(2.0, 3.6), (3.9, 3.3), (5.3, 0)])
    room(m, 0, -0.3, 3.5, 2.7, 1.9, 1, DOOR, z=top, foot=0.1)
    uv = piece(m, 'mud', 0.55, 0.5, 0.65, 0.95)
    for x0, x1, y0, y1, z0, z1 in ((-0.9, 0.9, 6.3, 1.85, 0, 5.3),):
        m.face([(x0, y0, z0), (x1, y0, z0), (x1, y1, z1), (x0, y1, z1)], (0, z1 - z0, y0 - y1), [uv(0, 1), uv(1, 1), uv(1, 0), uv(0, 0)])
        for x, s in ((x0, -1), (x1, 1)):
            m.face([(x, y0, -0.8), (x, y1, -0.8), (x, y1, z1), (x, y0, z0)], (s, 0, 0), [uv(0, 1), uv(1, 1), uv(1, 0), uv(0, 0.8)])


def shrine(m, dice):
    """A small town's shrine on one low platform."""
    top = steps(m, (5.2, 4.8), [(0.9, 0)])
    room(m, 0, -0.45, 3.3, 2.6, 2.2, 1, DOOR, z=top, foot=0.1)
    if not m.far:
        m.box(0, 1.75, 0.6, 0.5, top, top + 0.45, 'stone', 'stone')


def pen(m, dice):
    fence(m, [(-1.7, -1.2), (1.7, -1.2), (1.7, 1.2), (0.4, 1.2)], 0.5)
    fence(m, [(-0.5, 1.2), (-1.7, 1.2), (-1.7, -1.2)], 0.5)
    thatched(m, -0.8, -0.55, 1.2, 0.9, 0.75, 0.5, 2, BLANK, over=0.12)


def plot(m, dice):
    """Rows of something green behind a hurdle."""
    m.flat(m.corners(0, 0, 3.0, 2.2), 0.06, 'earth')
    for y in (-0.7, -0.05, 0.6):
        m.box(0, y, 2.6, 0.3, 0, 0.26, 'crop', 'crop', taper=0.9)


def tree(r, paint, tall=0.5):
    def make(m, dice):
        m.box(0, 0, 0.16, 0.16, -0.3, tall + 0.2, 'trunk', None)
        m.tree(0, 0, r, paint, tall)
    return make


def date(m, dice):
    """A date palm."""
    m.lathe(0, 0, [(-0.3, 0.11), (2.7, 0.07)], 'trunk', 0, 4)
    for k in range(4 if m.far else 7):
        a = k / (4 if m.far else 7) * math.tau
        c, s = math.cos(a), math.sin(a)
        at = lambda out, off, z: (c * out - s * off, s * out + c * off, z)
        for n in (1, -1):
            m.face([at(0, 0, 2.7), at(0.55, 0.17, 3.0), at(1.15, 0, 2.45), at(0.55, -0.17, 3.0)], (0.2 * c * n, 0.2 * s * n, n), [m.sheet.uv('palm', u, v) for u, v in ((0, 0.5), (0.5, 0), (1, 0.5), (0.5, 1))])


def well(m, dice):
    m.lathe(0, 0, [(-0.3, 0.62), (0.5, 0.58)], 'stone', 0, 8, cap='water')
    if not m.far:
        for x in (-0.6, 0.6):
            m.box(x, 0, 0.1, 0.1, 0, 1.3, 'beam', None)
        m.box(0, 0, 1.4, 0.1, 1.25, 1.36, 'beam', 'beam')


LOTS = [
    ('temple', 'house', (6.55, 6.35), temple), ('palace', 'house', (3.6, 3.4), palace), ('hall', 'house', (3.55, 2.85), hall),
    ('shrine', 'house', (2.9, 2.7), shrine),
    ('yard-a', 'house', (2.15, 2.05), yard(4.2, 4.0, 0, lambda m, c: room(m, -0.45, -0.7, 2.9, 2.3, 2.1, c))),
    ('yard-b', 'house', (2.15, 2.05), yard(4.2, 4.0, 2, lambda m, c: thatched(m, 0, -0.75, 3.2, 1.8, 1.4, 1.2, c, over=0.2))),
    ('yard-c', 'house', (2.05, 2.15), yard(4.0, 4.2, 1, lambda m, c: (room(m, -0.7, -0.8, 2.4, 2.4, 2.4, c), room(m, 1.05, -1.1, 1.4, 1.7, 1.6, c, BLANK)))),
    ('yard-d', 'house', (2.05, 1.95), yard(4.0, 3.8, 3, lambda m, c: hut(m, -0.4, -0.35, 1.15, 1.3, 1.5))),
    ('flat-a', 'house', (1.55, 2.0), flat(3.0, 2.5, 2.1, 0, more=awning)), ('flat-b', 'house', (1.45, 1.35), flat(2.8, 2.6, 2.2, 1)),
    ('flat-c', 'house', (1.7, 1.2), flat(3.3, 2.3, 1.9, 2, SIDE)), ('flat-d', 'house', (1.3, 1.3), flat(2.5, 2.5, 2.5, 3)),
    ('ell-a', 'house', (1.85, 1.65), ell(0, 2.3)), ('ell-b', 'house', (1.85, 1.65), ell(2, 2.0)),
    ('upper-a', 'house', (2.0, 1.4), upper(1)), ('upper-b', 'house', (2.0, 1.4), upper(3)),
    ('thatch-a', 'house', (1.95, 1.55), straw(3.2, 2.4, 1.4, 1.5, 0)), ('thatch-b', 'house', (1.75, 1.5), straw(2.8, 2.3, 1.3, 1.6, 2, 0.5)),
    ('thatch-c', 'house', (1.55, 1.45), straw(2.4, 2.2, 1.4, 1.4, 0)),
    ('hut-a', 'house', (1.65, 1.75), huts((0, 0, 1.35))), ('hut-b', 'house', (2.2, 1.4), huts((-0.85, 0, 1.0), (1.1, 0.2, 0.75))),
    ('granaries', 'house', (1.7, 1.0), granaries),
    ('pen', 'green', (1.75, 1.25), pen), ('plot-a', 'green', (1.55, 1.15), plot), ('plot-b', 'green', (1.55, 1.15), plot),
    *((f'olive-{k}', 'green', (0.8, 0.8), tree(r, 'olive', 0.3 + 0.2 * r)) for k, r in enumerate((0.75, 0.6, 0.7, 0.5, 0.66))),
    *((f'date-{k}', 'green', (1.2, 1.2), date) for k in range(4)), ('well', 'green', (0.75, 0.65), well),
]
SQUARE = 'well'
# A village has huts, pens and plots; a town has more than one floor.
LESS = ('hut-a', 'hut-b', 'yard-d', 'pen', 'plot-b')
MORE = ('upper-a', 'upper-b', 'yard-c')
