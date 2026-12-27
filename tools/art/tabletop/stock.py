"""The Pasture and the Ranch: a long byre, and cattle in a closed pen beside it."""
import numpy as np

# Their coats: a paint and a tint.
COATS = (('pied', 1.), ('plaster', (.62, .36, .2)), ('pied', 1.), ('plaster', (1.35, 1.32, 1.25)), ('plaster', (.4, .24, .15)))


def cow(w, at, turn, coat, grazes=True, size=1.25):
    """A beast standing at a place, with its head to the east unless turned."""
    paint, tint = COATS[coat % len(COATS)]
    c, s = np.cos(turn), np.sin(turn)

    def put(points):
        p = np.array(points, float) * size
        return np.c_[at[0] + c * p[:, 0] - s * p[:, 1], at[1] + s * p[:, 0] + c * p[:, 1], p[:, 2]]

    def ring(x, z, wide, high, n=6):
        t = np.arange(n) * 2 * np.pi / n + np.pi / 6
        return [(x, wide * np.cos(a), z + high * np.sin(a)) for a in t]
    w.hull(put(ring(-1.9, 2.25, .6, .62) + ring(-1.2, 2.2, .98, .95) + ring(.7, 2.15, 1., 1.) + ring(1.6, 2.4, .6, .75)), paint, tint=tint, smooth=True)
    head = 1.05 if grazes else 3.2
    w.hull(put(ring(1.2, 2.5, .5, .62, 4) + ring(2.5, head + .3, .34, .36, 4)), paint, tint=tint, smooth=True)
    dark = np.multiply(tint, .8)
    w.hull(put([(x, y, z) for x, y0, za, zb in ((2.1, .42, head - .15, head + .65), (3.25, .24, head - .45, head + .1)) for y in (-y0, y0) for z in (za, zb)]), paint, tint=dark)
    w.hull(put([(2.2, y, head + .62 + abs(y) * .28) for y in (-.95, .95)] + [(2.42, y, head + .5) for y in (-.3, .3)] + [(2.2, 0, head + .72)]), 'plaster', tint=1.3, fine=True)
    for x in (-1.45, 1.15):
        for y in (-.55, .55):
            w.hull(put([(x + a, y + b, z) for a in (-.2, .2) for b in (-.2, .2) for z in (-.4, 1.7)]), paint, tint=dark, fine=True)


def pen(w, corners, high=2.7):
    """A closed fence of pale rails, with a post at every corner and between."""
    points = []
    for a, b in zip(corners, [*corners[1:], corners[0]]):
        a, b = np.array(a, float), np.array(b, float)
        n = max(1, round(np.linalg.norm(b - a) / 6.5))
        points += [a + (b - a) * k / n for k in range(n)]
    w.fence([*points, points[0]], high, 'timber', 1.6)


def rick(w, at, r=2.6):
    w.round(at, [(-1, .95 * r), (.5 * r, r), (1.3 * r, .72 * r), (1.95 * r, .12 * r)], 'straw')


PEN = [(3.5, -29), (15, -23.5), (27.5, -15), (28.5, -2), (25.5, 9.5), (16, 11.5), (15.8, 2), (13.4, -10.2), (4.6, -15.6)]
HERD = [((9, -21), 2.7, True), ((17.5, -17.5), .5, True), ((16.5, -9.5), -2.2, False), ((23.5, -9), 1.9, True), ((20.5, -.5), 3.4, True), ((20.5, 7), -.5, True), ((11, -14.5), -.3, True), ((25, 2.5), -1.8, False)]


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
    for k, (at, turn, grazes) in enumerate(HERD[:8 if ranch else 5]):
        first = len(w.faces)
        cow(w, at, turn, k, grazes)
        w.gone |= set(range(first, len(w.faces)))  # driven off
