"""The Ancient Ruins: something worth fetching. All face south, over the hex's middle."""
import numpy as np


def column(w, at, high, r=1.35, cap=True):
    w.stone((*at, -1), (3.8, 3.8, 1.9), 'marble')
    w.round((*at, .9), [(0, r), (high - .9, .86 * r)], 'marble', 10, 1.05)
    if cap:
        w.stone((*at, high), (3.6, 3.6, 1.2), 'marble')


def amphora(w, at, high, tint=1., axis=None):
    h, s = high, high / 5.4
    w.round(at, [(0, .45 * s), (.42 * h, 1.45 * s), (.68 * h, 1.3 * s), (.8 * h, .5 * s), (.95 * h, .5 * s), (h, .8 * s)], 'clay', 9, tint, axis)
    if axis is None:
        x, y, z = at
        for k in (-1, 1):
            w.beam((x + k * 1.25 * s, y, z + .66 * h), (x + k * .5 * s, y, z + .95 * h), .3 * s, 'clay', .8 * tint, fine=True)


def tripod(w, at, s=1.):
    """A bronze cauldron on three legs with a gilded rim and rings, heaped with gold."""
    x, y, z = at
    for k in np.arange(3) * 2 * np.pi / 3 + .5:
        a, b = np.cos(k), np.sin(k)
        w.beam((x + 2.1 * s * a, y + 2.1 * s * b, z - .5), (x + 1.7 * s * a, y + 1.7 * s * b, z + 5 * s), .5 * s, 'gold')
        w.round((x + 1.9 * s * a, y + 1.9 * s * b, z + 6.4 * s), [(-.2 * s, .85 * s), (.2 * s, .85 * s)], 'gold', 8, axis=[-b, a, 0])
    w.round((x, y, z + 2.9 * s), [(0, .9 * s), (1., 1.8 * s), (2.1 * s, 2.2 * s)], 'bronze', 12)
    w.round((x, y, z + 5. * s), [(0, 2.45 * s), (.45 * s, 2.45 * s)], 'gold', 12)
    w.round((x, y, z + 5.4 * s), [(0, 1.95 * s), (.7 * s, 1.2 * s), (1.1 * s, .3 * s)], 'gold', 9, 1.1)


def chest(w, at, turn, s=1.):
    x, y, z = at
    c, n = np.cos(turn), np.sin(turn)
    put = lambda a, b, h: (x + s * (c * a - n * b), y + s * (n * a + c * b), z + s * h)
    w.box(put(0, 0, -.3), (5 * s, 3.2 * s, 2.9 * s), 'board', turn, 1.)
    for a in (-1.7, 1.7):
        w.box(put(a, 0, -.3), (.5 * s, 3.45 * s, 3. * s), 'gold', turn, .8)
    # The lid thrown back, and gold up to the brim.
    w.hull([put(a, b, h) for a in (-2.5, 2.5) for b, h in ((-1.6, 2.6), (-2.2, 2.6), (-2.6, 5.4), (-3.4, 5.1))], 'board', [c, n, 0], .9)
    w.heap(put(0, .1, 2.4), 2. * s, 1.7 * s, 'gold', 1.1)


def fallen(w, spots):
    for x, y, size in spots:
        w.stone((x, y, -.5), size, 'marble', w.luck.uniform(-1, 1), w.luck.uniform(.85, 1.05))


def ivy(w, spots):
    for at, size in spots:
        w.rock(at, size, 'ivy', 1.2, 13)


def shrine(w, _):
    """An early Greek shrine, after the little clay models left at Perachora and Argos: thatch, a round back and a porch."""
    y0, y1, half, wall, top = -24.5, -15.6, 5.2, 5.2, 15.5
    w.box((0, -21, -1), (15, 14.4, 1.8), 'marble', tint=.95)
    t = np.linspace(np.pi, 2 * np.pi, 9)
    arc = [(np.cos(k), np.sin(k)) for k in t]
    w.hull([(half * a, y0 + half * b, z) for a, b in arc for z in (0, wall)], 'plaster')
    w.hull([(x, y, z) for x in (-half, half) for y in (y0, y1) for z in (0, wall)] + [(0, y, top - 1.5) for y in (y0, y1)], 'plaster')
    e = half + 1.8
    w.hull([(e * a, y0 + e * b, z) for a, b in arc for z in (wall - 1.3, wall - .3)] + [(0, y0, top)], 'thatch', [0, 0, 1], 1.15)
    w.hull([(x, y, z) for x in (-e, e) for y in (y0, y1 + 2.2) for z in (wall - 1.3, wall - .3)] + [(0, y, top) for y in (y0, y1 + 2.2)], 'thatch', [0, 1, 0], 1.15)
    w.beam((0, y0 - .8, top), (0, y1 + 2.6, top), (1.5, 1.2), 'straw', .9)
    # A gilded sun and horns on the ridge.
    w.round((0, y1 + 2.4, top + 2.5), [(-.3, 1.9), (.3, 1.9)], 'gold', 12, axis=[0, 1, 0])
    for k in (-1, 1):
        w.beam((0, y0, top + .3), (k * 1.7, y0, top + 3.2), .6, 'gold')
    # The lit door between its porch columns.
    w.hull([(x, y, z) for x in (-1.9, 1.9) for y in (y1 - .2, y1 + .25) for z in (.6, 5.6)], 'glow')
    for x in (-3.6, 3.6):
        w.round((x, y1 + 1.6, .6), [(0, .75), (4.2, .65)], 'marble', 9, 1.05)
    column(w, (-14.5, -19), 11)
    column(w, (14.5, -22.5), 8, cap=False)
    column(w, (-20.5, -11.5), 4.5, cap=False)
    w.round((18.5, -9, 1.3), [(0, 1.35), (6., 1.3)], 'marble', 10, 1.05, axis=[.5, .86, 0])
    tripod(w, (-9.6, -12.2, 0), 1.1)
    chest(w, (9.6, -13.2, 0), -.35)
    for x, y, h in ((12.6, -17.6, 5.4), (15.4, -16.2, 4.8), (-13, -14.4, 4.6)):
        amphora(w, (x, y, 0), h)
    fallen(w, ((-23, -5, (4, 2.6, 2)), (22.5, -15, (4, 3, 2.4)), (-10.5, -26, (3.4, 2.4, 1.8)), (23.5, 0, (3, 2.4, 1.6))))
    ivy(w, (((-16, -20.4, 0), (1.6, 1.5, 5)), ((15.4, -24, 0), (1.8, 1.6, 3)), ((-22, -12.4, 0), (1.8, 1.6, 2))))


def treasury(w, _):
    """A small stone treasury, as Greek cities built at Delphi for their gifts, with half its roof gone."""
    x0, y0, y1, wall, top = 6.6, -28.5, -13.6, 8, 12.4
    w.box((0, -21, -1), (17.4, 17.8, 1.9), 'marble', tint=.9)
    w.box((0, -21, .9), (15.6, 16.2, .8), 'marble')
    w.box((-x0, -22.4, 1.7), (1.4, 12.2, wall - 1.7), 'ashlar')
    for y, high in ((-26.6, 6.2), (-23.4, 4.6), (-20, 3.1)):
        w.stone((x0, y, 1.7), (1.4, 3.5, high - 1.7), 'ashlar', np.pi / 2 * 0)
    w.hull([(x, y, z) for x in (-x0 - .7, x0 + .7) for y in (y0, y0 + 1.4) for z in (1.7, wall)] + [(0, y, top) for y in (y0, y0 + 1.4)], 'ashlar')
    for x in (-5.8, 5.8):
        w.round((x, y1 - .4, 1.7), [(0, 1.15), (wall - 2.7, .95)], 'marble', 10, 1.08)
        w.stone((x, y1 - .4, wall - 1.), (2.7, 2.7, 1.), 'marble')
    w.hull([(x, y, z) for x in (-x0 - 1.2, x0 + 1.2) for y in (y1 - 1.5, y1 + .7) for z in (wall, wall + 1.3)], 'marble', [1, 0, 0])
    w.hull([(x, y, z) for x, z in ((-x0 - 1, wall + 1.3), (x0 + 1, wall + 1.3), (0, top + 1.4)) for y in (y1 - 1.1, y1 + .4)], 'marble', [1, 0, 0])
    w.round((0, y1 + .5, wall + 3.1), [(-.2, 1.35), (.2, 1.35)], 'gold', 12, axis=[0, 1, 0])
    # The west slope of its roof still lies.
    w.hull([(x, y, z + d) for x, z in ((-x0 - 1.6, wall - .3), (0, top)) for y in (y0 - .6, y1 - 1.3) for d in (.2, 1.)], 'tile', [0, 1, 0])
    for y in (-25, -21, -17.4):
        w.beam((0, y, top), (x0 + .4, y, wall), .5)
    w.heap((1.6, -22.6, 1.4), 4.4, 3.6, 'gold')
    tripod(w, (1.8, -18, 1.6), .95)
    w.round((0, y1 - .3, top + 2.6), [(-.8, .9), (1.4, .3), (1.8, .8)], 'gold', 8)
    chest(w, (12.2, -14.4, 0), -.4)
    for x, y, h in ((-11.8, -14.2, 5.4), (-14.4, -16.4, 4.8)):
        amphora(w, (x, y, 0), h)
    column(w, (-17.5, -19.5), 9)
    column(w, (18.5, -20), 5, cap=False)
    fallen(w, ((-23, -7, (4, 2.6, 2)), (23, -10, (4, 3, 2.4)), (13, -24, (3.4, 2.4, 1.8)), (22.5, 1, (3, 2.4, 1.6))))
    ivy(w, (((-19, -21, 0), (1.6, 1.5, 5)), ((-8.4, -27, 0), (1.8, 1.8, 6)), ((20, -21.4, 0), (1.8, 1.6, 2.6))))


def hoard(w, _):
    """The old arch, taller, over a great gilded tripod on steps, with the gifts left round it."""
    y, r, z = -21.5, 6.2, 13.2
    for x in (-r, r):
        column(w, (x, y), 12, 1.6)
    t = np.linspace(np.pi, 0, 9)
    for a, b in zip(t, t[1:]):
        w.hull([((r + d) * np.cos(k), y + e, z + (r + d) * np.sin(k)) for k in (a + .015, b - .015) for d in (-1.4, 1.7) for e in (-1.6, 1.6)], 'marble', tint=w.luck.uniform(.88, 1.1))
    w.box((0, y, -1), (10, 9.6, 2), 'marble', tint=.95)
    w.box((0, y, 1), (7.4, 7, 1.1), 'marble')
    tripod(w, (0, y, 2.1), 1.65)
    chest(w, (9.8, -14.6, 0), -.4, 1.1)
    w.heap((-8.8, -14.4, 0), 3.2, 2.4, 'gold')
    for x, y_, h in ((-13, -17, 6.2), (-12.6, -12.4, 5), (14.6, -17.6, 5.6), (-15.6, -14, 5.2)):
        amphora(w, (x, y_, 0), h)
    column(w, (-17.5, -22), 9.5)
    column(w, (18.5, -21), 6, cap=False)
    fallen(w, ((-23, -7, (4, 2.6, 2)), (23, -11, (4, 3, 2.4)), (12, -27, (3.4, 2.4, 1.8)), (22.5, 1, (3, 2.4, 1.6)), (-11, -27, (4, 2.8, 2))))
    ivy(w, (((8, -23, 0), (1.7, 1.6, 9)), ((-19, -23, 0), (1.5, 1.4, 4)), ((20, -22, 0), (1.8, 1.6, 2.6))))


PALE = np.array([1.75, 1.85, 2.05])


def pillar(w, at, high, r=1.6, cap=True):
    """Pale marble, so that it stands off every ground."""
    w.stone((*at, -1), (4.4, 4.4, 2.1), 'marble', tint=PALE * .95)
    w.round((*at, 1.1), [(0, r), (high - 1.1, .86 * r)], 'marble', 10, PALE)
    if cap:
        w.stone((*at, high), (4.2, 4.2, 1.4), 'marble', tint=PALE)


def cauldron(w, at, s):
    """A bronze cauldron on three gilded legs, heaped with gold: the great gift of early Greek shrines."""
    x, y, z = at
    for k in np.arange(3) * 2 * np.pi / 3 + .5:
        a, b = np.cos(k), np.sin(k)
        w.beam((x + 2.3 * s * a, y + 2.3 * s * b, z - .5), (x + 1.8 * s * a, y + 1.8 * s * b, z + 4.9 * s), .5 * s, 'gold')
    w.round((x, y, z + 2.7 * s), [(0, .9 * s), (.9 * s, 1.8 * s), (2.1 * s, 2.2 * s)], 'bronze', 12)
    w.round((x, y, z + 4.8 * s), [(0, 2.5 * s), (.5 * s, 2.5 * s)], 'gold', 12)
    w.round((x, y, z + 5.2 * s), [(0, 2. * s), (.8 * s, 1.3 * s), (1.3 * s, .3 * s)], 'gold', 9, 1.1)


def ruin(w, _):
    """An early Greek shrine among fallen columns, after the little clay models of shrines left as gifts at Perachora and
    Argos: thatch over a round back, a porch on two columns, and the gifts set out round it."""
    y0, y1, half, wall, top = -24.2, -16.4, 5.9, 6., 18.
    w.box((0, -21.6, -1), (17, 16.4, 1.9), 'marble', tint=PALE * .92)
    arc = [(np.cos(k), np.sin(k)) for k in np.linspace(np.pi, 2 * np.pi, 9)]
    w.hull([(half * a, y0 + half * b, z) for a, b in arc for z in (0, wall)], 'plaster', tint=1.25)
    w.hull([(x, y, z) for x in (-half, half) for y in (y0, y1) for z in (0, wall)] + [(0, y, top - 1.7) for y in (y0, y1)], 'plaster', tint=1.25)
    e, straw = half + 2., [.8, .86, 1.05]
    w.hull([(e * a, y0 + e * b, z) for a, b in arc for z in (wall - 1.5, wall - .4)] + [(0, y0, top)], 'thatch', [0, 0, 1], straw)
    # Two slopes over an open gable, so that the door shows from above.
    front, thick = y1 + 2.2, 1.5
    for k in (-1, 1):
        w.hull([(x, y, z) for x, z in ((k * e, wall - 1.5), (k * e, wall - .4), (0, top), (0, top - 1.6 * thick)) for y in (y0, front)], 'thatch', [0, 0, 1], straw)
    w.beam((0, y0 - .8, top), (0, front + .3, top), (1.7, 1.2), 'board', .75)
    # Laths over the thatch hold it down.
    for k in (-1, 1):
        for z in (.36, .7):
            x, up = e * (1 - z), wall - .4 + (top - wall + .4) * z
            w.beam((k * (x + .15), y0, up + .2), (k * (x + .15), front + .1, up + .2), .45, 'board', .6, fine=True)
    # A gilded disc over the porch and gilded horns over the round back: one shows from every side.
    w.round((0, front, top + 3.), [(-.35, 2.5), (.35, 2.5)], 'gold', 14, axis=[0, 1, 0])
    w.beam((0, front, top), (0, front, top + 1.2), .9, 'gold')
    for k in (-1, 1):
        w.beam((0, y0, top), (k * 1.5, y0, top + 1.7), .95, 'gold')
        w.beam((k * 1.5, y0, top + 1.5), (k * 1.9, y0, top + 4.), .75, 'gold')
    # The lit door between its porch columns.
    w.box((0, y1 - .1, .5), (5.6, .9, 8.4), 'board', tint=.6)
    w.box((0, y1 + .15, .6), (4.2, .9, 7.5), 'glow')
    for x in (-4.6, 4.6):
        w.round((x, y1 + 1.6, .6), [(0, .95), (5.4, .8)], 'marble', 9, PALE)
    pillar(w, (-16.6, -20.4), 13)
    pillar(w, (17.4, -20.6), 9, cap=False)
    pillar(w, (-23.6, -9.6), 5, cap=False)
    w.round((20.8, -8.4, 1.5), [(0, 1.6), (7., 1.5)], 'marble', 10, PALE, axis=[.42, .9, 0])
    # The gifts.
    cauldron(w, (-11., -14.2, 0), 1.5)
    chest(w, (11., -14.2, 0), -.4, 1.35)
    for x, y, h in ((15.4, -14.4, 6.2), (16.2, -11., 5.2), (-15.6, -12.4, 5.6)):
        amphora(w, (x, y, 0), h, 1.15)
    for x, y, size in ((-25.4, -3, (4, 2.8, 2.2)), (24, -13.4, (4, 3, 2.6)), (-11.6, -26, (3.6, 2.6, 2)), (25.4, .6, (3.2, 2.6, 1.7)), (12.4, -26, (4, 2.8, 2.2))):
        w.stone((x, y, -.5), size, 'marble', w.luck.uniform(-1, 1), PALE * w.luck.uniform(.88, 1.02))
    for x, y, s in ((-18.5, -21.8, 1.5), (-17.6, -23, 1.1), (19, -22.2, 1.6), (-25.2, -10.8, 1.4), (-24.4, -8.2, .9)):
        w.rock((x, y, 0), (s, s, 1.5 * s), 'ivy', 1.25, 16)


LOOKS = {'shrine': shrine, 'treasury': treasury, 'hoard': hoard, 'final': ruin}
