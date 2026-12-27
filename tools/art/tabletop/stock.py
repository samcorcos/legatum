"""The Pasture and the Ranch: a long byre, and a closed pen beside it with fodder set out in it."""
import numpy as np


def pen(w, corners, high=2.7):
    """A closed fence of pale rails, with a post at every corner and between."""
    points = []
    for a, b in zip(corners, [*corners[1:], corners[0]]):
        a, b = np.array(a, float), np.array(b, float)
        n = max(1, round(np.linalg.norm(b - a) / 6.5))
        points += [a + (b - a) * k / n for k in range(n)]
    w.fence([*points, points[0]], high, 'timber', 1.6)


def rack(w, at, turn, long=6.):
    """A hayrack: two leaning sides of pale rails on legs, heaped with hay."""
    c, n = np.cos(turn), np.sin(turn)
    put = lambda a, b, z: np.array([at[0] + c * a - n * b, at[1] + n * a + c * b, z])
    l = long / 2
    w.hull([put(a * l * .9, b, z) for a in (-1, 1) for b, z in ((-.3, 1.2), (.3, 1.2), (-1.35, 3.1), (1.35, 3.1), (0, 4.3))], 'straw', [c, n, 0], 1.1)
    for b in (-1, 1):
        w.beam(put(-l, 1.65 * b, 3.2), put(l, 1.65 * b, 3.2), .45, 'timber', 1.6)
        for a in (-l, -l / 3, l / 3, l):
            w.beam(put(a, .3 * b, 1.), put(a, 1.65 * b, 3.3), .36, 'timber', 1.5, fine=abs(a) < l)
        for a in (-l, l):
            w.beam(put(a, 1.2 * b, -1), put(a, .1 * b, 2.2), .5, 'timber', 1.4)


def rick(w, at, r=2.6):
    w.round(at, [(-1, .95 * r), (.5 * r, r), (1.3 * r, .72 * r), (1.95 * r, .12 * r)], 'straw')


PEN = [(3.5, -29), (15, -23.5), (27.5, -15), (28.5, -2), (25.5, 9.5), (16, 11.5), (15.8, 2), (13.4, -10.2), (4.6, -15.6)]


def pasture(w, ranch):
    if ranch:
        w.house((-12.5, -21.8, 0), (16, 7.6, 4.6, 5), 'board', 'tile', -.5, footing='drystone')
        w.house((-24.5, -3, 0), (10, 6, 3.6, 3.2), 'board', 'tile', 1.45, footing='drystone')
        rick(w, (-24.5, 8, 0), 2.7)
        rick(w, (-19.5, 11.5, 0), 2.2)
    else:
        w.house((-12.5, -21.5, 0), (14, 6.4, 3.4, 4.4), 'timber', 'thatch', -.5)
        rick(w, (-25.5, -9.5, 0), 2.7)
    pen(w, PEN)
    w.box((24, -14.2, 0), (4.6, 1.6, 1.4), 'timber', .62)
    for at, turn in (((19.5, -7.6), 1.1), ((21.6, 4.6), 1.75))[:2 if ranch else 1]:
        rack(w, at, turn)
    # What fell from them, and what was strewn by hand.
    for x, y, r in ((17.2, -11.4, 1.5), (23.2, -4.4, 1.7), (10.6, -19.4, 1.8), (19.4, .6, 1.4), (22.6, 8.2, 1.3))[:5 if ranch else 4]:
        w.heap((x, y, -.1), r, .5, 'straw', 1.05)
