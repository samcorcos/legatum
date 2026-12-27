"""The tabletop's solid land works, each laid out round the north of its hex so that a unit fits in the middle.
usage: works.py <pack folder> [name ...]"""
import sys
import numpy as np
import os
import ruins
import tomb
from PIL import Image
from kit import Work, bake
from pack import pack


def ring(turn, far):
    """A place this many degrees clockwise from north."""
    t = np.radians(turn)
    return np.array([far * np.sin(t), -far * np.cos(t), 0])


def farm(w, irrigated):
    if irrigated:
        w.house((-11.5, -21, 0), (6.6, 5, 3.5, 2.8), 'rubble', 'tile', -.5, chimney=True)
        w.house((-3.8, -24, 0), (5.2, 4, 2.9, 2.3), 'board', 'tile', .1)
        # The lifting wheel over its trough.
        rim = [np.array([9 + 4 * np.cos(t), -23.2, 4 + 4 * np.sin(t)]) for t in np.arange(12) * np.pi / 6]
        for k, on in enumerate(rim):
            w.beam(on, rim[(k + 1) % 12], (1, .6), tint=.8)
            if k < 6:
                w.beam(on, rim[k + 6], .4, tint=.7, fine=k % 2 == 1)
        w.box((9, -21.2, -1), (12, 1.6, 2), 'ashlar', 0, .9)
        w.box((9, -21.2, 1), (11.4, 1, .12), 'iron', tint=[.35, .75, .85])
        for x in (6.5, 11.5):
            w.beam((x, -24.4, -1), (9, -24.4, 4.4), .6)
    else:
        w.house((-10, -21.5, 0), (6.4, 4.9, 3., 3.), 'board', 'thatch', -.4)
        w.round((-1.5, -23, 0), [(-1, 2.), (1.1, 2.1), (2.8, 1.4), (4.2, .3)], 'straw')
        w.round((3.4, -22.4, 0), [(-1, 1.5), (.8, 1.6), (2, 1.), (3., .2)], 'straw')


def pasture(w, ranch):
    if ranch:
        w.house((-6, -21.8, 0), (10.4, 6.8, 4.3, 3.5), 'board', 'tile', -.2, footing='drystone')
        w.house((7.5, -21.8, 0), (7.2, 4.8, 3.4, 2.4), 'board', 'shingle', .3, open_=True)
    else:
        w.house((-4, -21.8, 0), (8, 6, 3.6, 3.6), 'board', 'thatch', -.15)
    w.round((14.5, -17, 0) if ranch else (4.5, -21.5, 0), [(-1, 2.4), (1.2, 2.5), (3.2, 1.7), (4.9, .4)], 'straw')
    w.fence([(-26, -8), (-25, 0), (-20.5, 6.5), (-14.5, 10.5)])
    w.fence([(26, -8), (25, 0), (20.5, 6.5)])
    w.box((-18.5, -9, 0), (4.4, 1.7, 1.5), 'board', 1.1)


def quarry(w, deep):
    # Benches stepping down to the floor, cut back in an arc.
    for tier, (far, high) in enumerate(((28, 9.5), (24.5, 6.4), (21, 3.2))):
        turn = -34
        while turn < 27:
            wide = w.luck.uniform(3.6, 8)
            turn += np.degrees(wide / far) / 2
            up = high * w.luck.uniform(.7, 1.12)
            at = ring(turn, far + w.luck.uniform(-1.1, .9)) + [0, 0, -2]
            w.stone(at, (wide * 1.1, 5.4, up + 2), 'lime', np.radians(turn) + w.luck.uniform(-.1, .1), w.luck.uniform(.8, 1.1))
            turn += np.degrees(wide / far) / 2
    for _ in range(4):
        w.rock(ring(w.luck.uniform(-30, 26), w.luck.uniform(17, 18.4)), w.luck.uniform(.5, 1., 3), 'lime', .95, 8, fine=True)
    x, y = 17.5, -14.5
    for k in (-1, 1):
        for d in (-1, 1):
            w.beam((x + 3.6 * k + 1.7 * d, y + 1.2 * d, -1), (x + 3.6 * k, y, 9), .7)
    w.beam((x - 4.6, y, 9), (x + 4.6, y, 9), .85)
    w.beam((x, y, 4.4), (x, y, 9), .22, 'iron', .6)
    w.stone((x, y, 2.4), (2.6, 2.2, 2), 'lime')
    for k, (a, b, z) in enumerate(((0, 0, 0), (2.2, .2, 0), (1.1, .1, 1.6))):
        w.stone((-18.5 + a, -12.5 + b, z), (2., 1.8, 1.6), 'lime', .1 * k, 1.1)
    if deep:
        for turn, far, up in ((-50, 26, 7), (-46, 22, 3.6), (46, 27.5, 6)):
            w.stone(ring(turn, far) + [0, 0, -2], (6.6, 5, up + 2), 'lime', np.radians(turn))
        for k, (a, b, z) in enumerate(((0, 0, 0), (.3, 2.2, 0), (.2, 1.1, 1.6))):
            w.stone((21.5 + a, -7.5 + b, z), (1.8, 2., 1.6), 'lime', .1 * k, 1.05)


def mine(w, deep):
    for at, size, tint in (((0, -24.6, 0), (7, 5, 9), .8), ((-5.6, -24, 0), (4.6, 4.6, 6.4), .72), ((5.4, -24.8, 0), (5, 4.2, 6.8), .85)):
        w.rock(at, size, 'rock', tint, 14)
    w.box((0, -19.9, -1), (4.5, 2.6, 5.75), 'iron', tint=.12)
    for x in (-2.75, 2.75):
        w.beam((x * .95, -18.4, -1), (x * .8, -18.4, 5.1), 1)
    w.beam((-3.5, -18.4, 5.25), (3.5, -18.4, 5.25), 1.1)
    for y in (-17, -15.4, -13.8):
        w.beam((-1.5, y, .1), (1.5, y, .1), (.5, .3), tint=.7, fine=True)
    for x in (-.85, .85):
        w.beam((x, -18, .4), (x, -13, .4), .25, 'iron', .8, fine=True)
    w.box((0, -15, .6), (2, 2.8, 1.7), 'board')
    w.heap((0, -15, 1.8), 1.1, 1.2, 'spoil', fine=True)
    w.heap((11.5, -18.8, 0), 4.6, 4., 'spoil', .85)
    w.house((-12.5, -18, 0), (6.4, 5, 3.6, 2.7), 'rubble', 'tile', -.6, chimney=True)
    if deep:
        frame(w, (6.5, -20), 2.4, .9, 12, 'board', ((4., 1.9), (8, 1.4)))
        w.box((6.5, -20, 11.8), (3., 3., .6), 'board')
        w.round((6.5, -20.35, 13.7), [(0, 1.7), (.7, 1.7)], 'iron', 12, axis=[0, 1, 0])
        w.heap((17, -14, 0), 3.4, 2.8, 'spoil', .78)


def frame(w, at, foot, top, high, paint, girts, thick=.75):
    """Four legs leaning together, with girts round them at (height, half width)."""
    x, y = at
    for a in (-1, 1):
        for b in (-1, 1):
            w.beam((x + foot * a, y + foot * b, -2), (x + top * a, y + top * b, high), thick, paint)
    sides = ((-1, -1, 1, -1), (1, -1, 1, 1), (1, 1, -1, 1), (-1, 1, -1, -1))
    for (z, r), (up, s) in zip(girts, (*girts[1:], (high, top))):
        for a, b, c, d in sides:
            w.beam((x + r * a, y + r * b, z), (x + r * c, y + r * d, z), .6 * thick, paint)
            w.beam((x + r * a, y + r * b, z), (x + s * c, y + s * d, up), .45 * thick, paint, fine=True)


def lumber_mill(w, _):
    w.house((1, -21.5, 0), (12, 6.4, 4., 3.2), 'board', 'shingle', open_=True)
    w.house((-7.4, -21.2, 0), (5, 6, 3.8, 3), 'board', 'shingle', np.pi / 2)
    w.box((2, -21.5, -1), (7.4, 1.4, 2.3), 'board', tint=.8)
    w.logs((2, -21.5, 1.3), 6.8, 1, thick=1.3)
    w.logs((13.5, -17.5, 0), 6.4, 4, .65, 1.2)
    for k in range(3):
        w.box((-14.5, -15.5, .65 * k), (4.8, 2.5, .5), 'board', -.75 + .03 * k, 1.45)


def barrel(w, at, r, high, paint='board', tint=1.):
    w.round(at, [(-.5, .86 * r), (.5 * high, r), (high, .86 * r)], paint, 9, tint)


def oil(w, deep):
    paint, tint = ('iron', 1.) if deep else ('board', .8)
    frame(w, (0, -21), 3.4, 1.1, 16, paint, ((.6, 3.2), (4.4, 2.7), (8.2, 2.2), (12, 1.7)), .75)
    w.box((0, -21, 15.8), (3.2, 3.2, .6), paint)
    w.box((0, -21, 16.4), (1.9, 1.9, 1.3), paint, tint=.8)
    w.box((0, -21, -1), (8., 8., 1.4), 'board', tint=.75)
    w.box((0, -21, .4), (.6, .6, 13), 'iron', tint=.6)
    w.house((-11, -18.8, 0), (6.2, 4.8, 3.4, 2.3), 'board', 'tin' if deep else 'shingle', -.75)
    if deep:
        for at, r in (((11, -18.6, 0), 3.2), ((17.2, -13.8, 0), 2.7)):
            w.round(at, [(-1, r), (3.6, r)], 'iron', 14, 1.1)
            w.round(at, [(3.6, r * 1.05), (4., r * 1.05), (4.5, .4)], 'iron', 14)
        w.beam((3.4, -19.6, 1.), (10.5, -18.6, 1.), .6, 'iron')
        # A nodding pump.
        w.box((-22, -4, -1), (3, 7, 1.6), 'board', .15, .7)
        for x in (-23, -21):
            w.beam((x, -5.6, .4), (-22, -4, 5.6), .5, 'iron')
            w.beam((x, -2.4, .4), (-22, -4, 5.6), .5, 'iron')
        w.beam((-22, -7.8, 6.6), (-22, -.6, 5), (.7, .9), 'iron')
        w.box((-22, -.4, 3), (.9, 1.2, 2.8), 'iron')
    else:
        for at, r in (((8.6, -20.4, 0), 2.), ((12.8, -18.4, 0), 2.), ((12.2, -22.6, 0), 1.8)):
            barrel(w, at, r, 3.8)


def saltpetre(w, more):
    w.house((-1, -22, 0), (11, 6.4, 3.3, 3.1), 'board', 'thatch', 0, open_=True)
    w.hull([(-1 + x * k, -22 + y * k, z) for x, y in ((-4.9, -2.2), (4.9, -2.2), (4.9, 2.2), (-4.9, 2.2)) for k, z in ((1, -1), (1, .5), (.6, 2))], 'soil')
    w.house((-12.6, -17.6, 0), (6, 4.8, 3.4, 2.6), 'rubble', 'tile', -.65, chimney=True)
    for x, y, r in ((9.6, -19.8, 1.9), (13.8, -17.4, 1.9), (10.2, -15.6, 1.6)):
        barrel(w, (x, y, 0), r, 2.4)
        w.round((x, y, 2.4), [(0, .72 * r), (.12, .72 * r)], 'sand', 9)
    if more:
        w.house((-20.5, -9, 0), (7.4, 4.8, 2.9, 2.4), 'board', 'shingle', 1.95, open_=True)
        w.heap((-20.5, -9, 0), 2.6, 1.5, 'soil')
        for x, y in ((18, -12.6), (20.4, -10.8), (17.4, -9.8)):
            barrel(w, (x, y, 0), 1.3, 3, tint=.85)


def quartz(w, more):
    bright = [1.02, 1.08, 1.2]
    w.heap((2, -22.5, 0), 5.8, 5.6, 'sand', bright)
    w.heap((9.2, -20, 0), 4, 3.4, 'sand', bright)
    # The screening house on its legs, and the belt down to the heap.
    x, y = -9.5, -20
    for a in (-3, 3):
        for b in (-2.2, 2.2):
            w.beam((.8 * a + x, .8 * b + y, -1), (.8 * a + x, .8 * b + y, 4), .6, 'iron')
    w.box((x, y, 3.7), (6.4, 4.8, 2.7), 'tin')
    for k in (-1, 1):
        w.hull([(x + a, y + b, z - d) for a in (-3.8, 3.8) for b, z in ((0, 8.5), (3.1 * k, 6.3)) for d in (0, .4)], 'tin', [1, 0, 0])
    w.beam((x + 2.9, y, 4.5), (1.5, -22, 7.3), (1.4, .6), 'iron', .8)
    w.beam((-1.2, -21.4, 0), (-1.2, -21.4, 6.2), .5, 'iron')
    for a, b, r in ((14.6, -17., 1.4), (16.4, -15., 1.)):
        w.rock((a, b, 0), (r, r, 1.4 * r), 'marble', 1.1, 9)
    if more:
        for a, b in ((-16.5, -16), (-20, -11.4)):
            w.round((a, b, 0), [(-1, 2.2), (7.2, 2.2)], 'tin', 12)
            w.round((a, b, 0), [(7.2, 2.3), (8.5, .5)], 'tin', 12, .9)
        w.house((19.5, -10.5, 0), (6.4, 4.5, 3.5, 1.8), 'tin', 'tin', 1.05)


def fishing_boats(w, _):
    w.boat((-6, -19, 0), 17, .25, sail=True)
    w.boat((12.5, -15.5, 0), 11.5, -.6)
    w.boat((-20.5, -5, 0), 10, 1.3)
    t = np.arange(11) * 2 * np.pi / 11
    for a in t:
        w.round((20.5 + 3.4 * np.cos(a), -3.6 + 3.4 * np.sin(a), 0), [(-.3, .5), (.3, .62), (.7, .3)], 'board', 6, 1.5)


def aquaculture(w, _):
    for turn, far in ((-58, 23), (-18, 22.5), (22, 22.5), (62, 23)):
        x, y, _z = ring(turn, far)
        t = np.arange(13) * 2 * np.pi / 12
        p = np.c_[x + 5.4 * np.cos(t), y + 5.4 * np.sin(t)]
        w.round((x, y, 0), [(-.4, 5.1), (.12, 5.1)], 'pool', 12, [2.8, 2.9, 3.3])
        for a, b in zip(p, p[1:]):
            w.beam((*a, .35), (*b, .35), .8, 'board')
            w.beam((*a, 1.9), (*b, 1.9), .25, 'iron', .7, fine=True)
            w.beam((*a, 0), (*a, 2.1), .4, 'iron', .7)
    turns = np.linspace(-66, 70, 7)
    for a, b in zip(turns, turns[1:]):
        a, b = ring(a, 16.6), ring(b, 16.6)
        w.beam((*a[:2], .6), (*b[:2], .6), (2.2, .5), 'board', 1.2)
    w.boat((25, 2.5, 0), 8, 1.4)


def camp(w, _):
    turns = np.arange(-151, 152, 7.4)
    for a, b in zip(turns, turns[1:]):
        a, b = ring(a, 25.8) + [0, 0, .9], ring(b, 25.8) + [0, 0, .9]
        w.beam(a, b, (.7, 4.6), 'board', .62)
    for turn in turns:
        x, y, _z = ring(turn, 25.4)
        high = w.luck.uniform(3.6, 4.8)
        w.round((x, y, 0), [(-2, 1.05), (high, .95), (high + 1.5, .08)], 'board', 5, w.luck.uniform(.75, 1.15))
    for turn, tint in ((-62, [1., .66, .54]), (-31, 1.5), (0, 1.3), (31, 1.5), (62, [1.05, .8, .66])):
        t, at = np.radians(turn), ring(turn, 19.5)
        out, side = ring(turn, 1.), ring(turn + 90, 1.)
        up = np.array([0, 0, 1.])
        w.hull([at + 3 * a * out + b for a in (-1, 1) for b in (-2.8 * side - up, 2.8 * side - up, 4.6 * up)], 'hide', side, tint)
        w.hull([at - 3.05 * out + b for b in (-1.1 * side - up, 1.1 * side - up, 3 * up, -1.1 * side - up - .1 * out, 1.1 * side - up - .1 * out, 3 * up - .1 * out)], 'iron', tint=.12)
        w.beam(at - 3.4 * out + 4.4 * up, at + 3.4 * out + 4.7 * up, .35)
    w.beam((0, -25.5, 0), (0, -25.5, 14), .7)
    for a, b, c, d in ((0, 13.4, 4.4, 12.8), (4.4, 12.6, 8.4, 11.6)):
        w.hull([(x, -25.5 + .5 * (x > 3) + e, z) for x, z in ((a, b), (c, d), (a, b - 3.4), (c, d - 2.6)) for e in (0, .15)], 'hide', None, [.62, .1, .085])
    for k in np.arange(8) * np.pi / 4:
        w.rock((2.2 * np.cos(k), 22 + 2.2 * np.sin(k), 0), (.8, .8, .8), 'drystone', 1., 8)
    for k in (.3, 1.4, 2.5):
        w.beam((1.5 * np.cos(k), 22 + 1.5 * np.sin(k), .3), (-1.5 * np.cos(k), 22 - 1.5 * np.sin(k), 1), .5, tint=.4)


def column(w, at, high, r=1.35, cap=True):
    w.stone((*at, -1), (3.8, 3.8, 1.9), 'marble')
    w.round((*at, .9), [(0, r), (high - .9, .86 * r)], 'marble', 10, 1.05)
    if cap:
        w.stone((*at, high), (3.6, 3.6, 1.2), 'marble')


def ruin(w, _):
    y, r, z = -21.5, 4.9, 11.2
    for x in (4 - r, 4 + r):
        column(w, (x, y), 10)
    t = np.linspace(np.pi, 0, 8)
    for a, b in zip(t, t[1:]):
        w.hull([(4 + (r + d) * np.cos(k), y + e, z + (r + d) * np.sin(k)) for k in (a + .015, b - .015) for d in (-1.3, 1.5) for e in (-1.4, 1.4)], 'marble', tint=w.luck.uniform(.88, 1.1))
    column(w, (-10, -20.5), 9.5)
    column(w, (-16.5, -15.5), 5.5, cap=False)
    w.round((17, -11, 1.3), [(0, 1.35), (6.5, 1.3)], 'marble', 10, 1.05, axis=[.55, .83, -.03])
    for turn, far, size in ((-72, 23, (5, 3, 2.6)), (-95, 24, (3.4, 2.6, 1.8)), (-32, 25.5, (3.4, 2.4, 1.6)), (44, 24.5, (4.4, 3, 2.4)),
                            (92, 23, (4.4, 2.8, 2.1)), (112, 25, (3, 2.4, 1.5)), (-118, 24.5, (4, 2.8, 1.8))):
        w.stone(ring(turn, far) - [0, 0, .5], size, 'marble', np.radians(turn) + w.luck.uniform(-.5, .5), w.luck.uniform(.85, 1.05))
    for (x, y_, z_), size in (((10.4, -22.3, 0), (1.7, 1.6, 7)), ((9.2, -23, 8), (1.6, .9, 5.2)), ((-11.6, -21.5, 0), (1.5, 1.4, 3.6)),
                              ((-19, -16.6, 0), (2, 1.8, 2.4)), ((14.5, -17.5, 0), (2.2, 2, 2.2)), ((23.5, -2.5, 0), (1.8, 1.6, 1.6))):
        w.rock((x, y_, z_), size, 'ivy', 1.2, 13)


WORKS = {
    'farm': (farm, False), 'irrigated-farm': (farm, True), 'pasture': (pasture, False), 'ranch': (pasture, True),
    'quarry': (quarry, False), 'deep-quarry': (quarry, True), 'mine': (mine, False), 'deep-mine': (mine, True),
    'lumber-mill': (lumber_mill, False), 'oil-well': (oil, False), 'deep-oil-well': (oil, True),
    'saltpetre-works': (saltpetre, False), 'deep-saltpetre-works': (saltpetre, True),
    'quartz-mine': (quartz, False), 'deep-quartz-mine': (quartz, True),
    'fishing-boats': (fishing_boats, False), 'aquaculture': (aquaculture, False), 'camp': (camp, False), 'ruin': (ruins.LOOKS.get(os.environ.get('RUIN'), ruin), False),
    **tomb.TOMBS,
}

STEP = 3.


def feet(name, work):
    """The squares of ground a work covers, by their middles. A tomb covers the same at every stage, so that it never turns."""
    if name in tomb.TOMBS:
        return tomb.feet(STEP)
    on = set()
    for outline, *_ in work.faces:
        if outline[:, 2].min() > 5:
            continue
        for t in np.linspace(0, 1, 9):
            for p, q in zip(outline, np.roll(outline, -1, 0)):
                on.add(tuple(np.floor((p + t * (q - p))[:2] / STEP).astype(int)))
        on.add(tuple(np.floor(outline[:, :2].mean(0) / STEP).astype(int)))
    return sorted([float((x + .5) * STEP), float((y + .5) * STEP)] for x, y in on)


if __name__ == '__main__':
    works = {}
    for n in sys.argv[2:] or WORKS:
        make, more = WORKS[n]
        works[n] = Work(sum(map(ord, make.__name__)))
        make(works[n], more)
    models, sheet = bake(works, 2048, 2048 if len(works) < 8 else 3712)
    # Five texels a unit: the closest view shows 4.8 pixels of one.
    sheet = sheet.resize([v * 5 // 8 for v in sheet.size], Image.LANCZOS)
    pack(sys.argv[1], models, sheet, lossy=92, feet={'step': STEP, 'covers': {n: feet(n, w) for n, w in works.items()}})
