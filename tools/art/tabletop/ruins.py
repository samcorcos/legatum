"""The Ancient Ruins: something worth fetching. All face south, over the hex's middle."""
import numpy as np


def amphora(w, at, high, tint=1., axis=None):
    h, s = high, high / 5.4
    w.round(at, [(0, .45 * s), (.42 * h, 1.45 * s), (.68 * h, 1.3 * s), (.8 * h, .5 * s), (.95 * h, .5 * s), (h, .8 * s)], 'clay', 9, tint, axis)
    if axis is None:
        x, y, z = at
        for k in (-1, 1):
            w.beam((x + k * 1.25 * s, y, z + .66 * h), (x + k * .5 * s, y, z + .95 * h), .3 * s, 'clay', .8 * tint, fine=True)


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
