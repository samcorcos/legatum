"""Egypt's Royal Tomb, for the pack `works`, after its paintings (`goal-royaltomb`): a walled precinct with a great mastaba, a
pyramid, a chapel and two lesser tombs. Stage 1 is set out on the ground, 2 is half built, 3 lacks its casing, and 4 is finished.

Laid out round the north of its hex like every other work, in map units: x east, y south, z up."""
import kit
import numpy as np

# Its own stone and earth, from the paintings of its building.
STAGE = 'src/assets/construction/goal-royaltomb-stage'
kit.SWATCHES |= {
    'casing': (STAGE + '3', (147, 124), (180, 125), (147, 135)),
    'core': (STAGE + '3', (126, 143), (166, 147), (125, 152)),
    'dust': (STAGE + '1', (90, 157), (150, 161), (90, 178)),
}
kit.LAID |= {'casing', 'core'}

EDGE = [(-19.5, -8), (19.5, -8), (19.5, -20.5), (6.5, -28), (-6.5, -28), (-19.5, -20.5)]    # its wall, from the front left
GATE = 3.2, 1.7                                     # where the way in is, and half how wide
BACK = 3.                                           # how far north all of it then moves, so that a unit has room in the middle
PALE, WARM, CORE, RED = np.array([1.04, .95, .81]), np.array([.88, .79, .65]), np.array([.92, .9, .87]), np.array([.86, .58, .41])


def feet(step):
    """The squares of ground inside its wall, by their middles."""
    corners = np.array(EDGE) - (0, BACK)
    sides = np.roll(corners, -1, 0) - corners

    def inside(at):
        x, y = (at - corners).T
        return (sides[:, 0] * y - sides[:, 1] * x < 0).all()
    across = (np.arange(-12, 12) + .5) * step
    # From close behind the front wall, so that no slope buries it.
    deep = corners[0, 1] - 1.2 - np.arange(9) * step
    return [[float(x), float(y)] for x in across for y in deep if inside((x, y))]


def solid(w, at, foot, top, high, paint, tint=1., fine=False):
    """Four sloping sides. `foot` and `top` are its length and width there."""
    q = np.array([(a * l, b * d, h) for (l, d), h in ((foot, 0), (top, high)) for a in (-.5, .5) for b in (-.5, .5)])
    w.hull(q + at, paint, tint=tint, fine=fine)


def wall(w, a, b, high, paint, tint, thick=1.2, cap=True):
    a, b = np.array(a, float), np.array(b, float)
    m, d = (a + b) / 2, b - a
    long_, turn = np.hypot(*d), np.arctan2(d[1], d[0])
    w.box((*m, -1), (long_ + thick * .9, thick, high + 1), paint, turn, tint)
    if cap:
        w.box((*m, high), (long_ + thick, thick + .4, .35), 'casing', turn, PALE)


def plot(w, x, y, long_, wide):
    """A building's place, marked with a course of stone, pegs and a line."""
    for a, b, turn, l in ((0, -1, 0, long_), (0, 1, 0, long_), (-1, 0, np.pi / 2, wide), (1, 0, np.pi / 2, wide)):
        w.box((x + a * long_ / 2, y + b * wide / 2, 0), (l + .5, .55, 1.), 'casing', turn, PALE)
    pegs = [(x + a * long_ / 2, y + b * wide / 2) for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
    for p, q in zip(pegs, pegs[1:] + pegs[:1]):
        w.beam((*p, 0), (*p, 2.6), .42)
        w.beam((*p, 2.1), (*q, 2.1), .16, tint=1.4, fine=True)


def stack(w, x, y, turn=0., rows=(3, 2), size=1.25):
    c, s = np.cos(turn), np.sin(turn)
    for z, n in enumerate(rows):
        for k in range(n):
            e = (k - (n - 1) / 2) * size * 1.3
            w.stone((x + c * e, y + s * e, .5 + z * size * .8), (size * 1.2, size * 1.5, size * .8), 'casing', turn, PALE, fine=z > 0 and k > 0)


def sledge(w, x, y, turn):
    c, s = np.cos(turn), np.sin(turn)
    for e in (-.7, .7):
        w.beam((x - 2.4 * c - e * s, y - 2.4 * s + e * c, .8), (x + 2.4 * c - e * s, y + 2.4 * s + e * c, .8), .5)
    w.stone((x, y, 1.), (2.6, 1.7, 1.5), 'casing', turn, PALE)


def staging(w, x0, x1, y, decks, posts=4):
    """Poles and planks along a wall that faces south."""
    top = decks[-1] + 1.6
    at = np.linspace(x0, x1, posts)
    for k, x in enumerate(at):
        w.beam((x, y, -1), (x, y, top), .42)
        w.beam((x, y + 1.6, -1), (x, y + 1.6, top), .42, fine=k % 2 == 1)
    for z in decks:
        w.box(((x0 + x1) / 2, y + .8, z), (x1 - x0 + 1.2, 2., .28), 'board', tint=1.1)
    for a, b in zip(at[::2], at[1::2]):
        w.beam((a, y + 1.7, .5), (b, y + 1.7, decks[-1]), .3, fine=True)


def bushes(w, spots):
    for x, y, r in spots:
        w.rock((x, y, .3), (r, r * .9, r * .85), 'ivy', [1.15, 1.2, 1.2], 14)


def tomb(w, stage):
    w.hull([(x * k, (y + 17) * k - 17, z) for x, y in EDGE for k, z in ((1.05, -1), (1., .5))], 'dust', tint=1.9)

    # its wall
    gx, half = GATE
    sides = [((gx + half, -8), EDGE[1]), *zip(EDGE[1:], EDGE[2:]), (EDGE[-1], EDGE[0]), (EDGE[0], (gx - half, -8))]
    for k, (a, b) in enumerate(sides):
        a, b = np.array(a, float), np.array(b, float)
        if stage == 1:
            wall(w, a, b, 1.15, 'casing', PALE, 1.1, False)
        elif stage == 2:                            # some lengths are further on than others
            cuts = [0, *np.sort(w.luck.uniform(.25, .75, 2)), 1]
            for s, t, z in zip(cuts, cuts[1:], w.luck.permutation([1.2, 1.9, 2.6])):
                wall(w, a + (b - a) * s, a + (b - a) * t, z, 'core', CORE, 1.2, False)
        else:
            rough = stage == 3 and k in (0, 3)
            wall(w, a, b, 2.5 if rough else 2.9, 'core' if rough else 'casing', CORE if rough else WARM, cap=not rough)
    if stage > 2:
        for a, b in (sides[0], sides[-1]):          # panels along the front, and a post at each corner
            for x in np.arange(min(a[0], b[0]) + 1.4, max(a[0], b[0]) - .8, 2.6):
                w.box((x, -7.35, 0), (1.5, .4, 2.6), 'casing', tint=PALE, fine=stage == 3)
        for x, y in EDGE:
            w.box((x, y, -1), (1.9, 1.9, 4.4), 'casing', tint=PALE)
    if stage > 1:                                   # the gate
        z = {2: 2.8, 3: 4., 4: 4.4}[stage]
        for e in (-1, 1):
            solid(w, (gx + e * (half + .3), -8, -1), (1.7, 2.6), (1.4, 2.2), z + 1, 'casing', PALE)
        if stage > 2:
            w.box((gx, -8, z - .9), (2 * half + 2.6, 2.5, 1.1), 'casing', tint=PALE)
            w.box((gx, -8, 0), (2 * half - .9, .5, z - .9), 'board', tint=.42)
    w.box((gx, -5.4, -.6), (2.6, 3.4, .8), 'casing', tint=WARM * .92)

    # the great mastaba
    x, y, l, d, high = -7.2, -15.2, 17., 8.6, 6.4

    def slope(z):
        return l - .46 * z, d - .42 * z
    if stage == 1:
        plot(w, x, y, l, d)
    elif stage == 2:
        solid(w, (x, y, 0), slope(0), slope(2.), 2., 'core', CORE)
        solid(w, (x - .4, y - .2, 2.), slope(2.6), slope(4.2), 1.7, 'core', CORE)
        for e in (-5, -1.6, 3.4):
            w.rock((x + e, y - .8 + w.luck.uniform(-1, 1), 3.6), (1.1, .9, .8), 'casing', fine=True)
        # an earth ramp up its end
        w.hull([(x + l / 2 + e, y + f, z) for e, top, back in ((6.5, .7, 0), (-1.2, 3.8, -2.4)) for f in (4. + back, 7. + back) for z in (-.5, top)], 'dust', tint=1.8)
        staging(w, x - 5.5, x + 3, y + d / 2 + .1, (2.6, 4.8))
    else:
        cased = high if stage == 4 else 2.9
        solid(w, (x, y, 0), slope(0), slope(cased), cased, 'casing', PALE)
        if stage == 3:
            solid(w, (x, y, cased), slope(cased + 1.4), slope(high), high - cased - .3, 'core', CORE)
            staging(w, x - 6.8, x + 5.2, y + d / 2 - .2, (4.1,), 5)
        else:
            w.box((x, y, high), (l - 3.4, d - 3.1, .3), 'casing', tint=WARM)
        f = y + d / 2                               # its door, deep in a frame
        for wide, deep, z, paint, tint in ((1.9, -.35, 4.4, 'casing', WARM * .9), (1.05, -.6, 3.5, 'board', .36)):
            w.hull([(x + 1 + e, f - q, h) for e in (-wide, wide) for q, h in ((deep, 0), (1.6, 0), (deep + 1., z), (1.6, z))], paint, tint=tint)
        for e in (-3.6, 5.6):
            w.box((x + e, f + 1.3, .4), (1.2, .6, 2.), 'casing', tint=PALE)
        w.box((x + 1, f + 1.8, .5), (2.8, 1.2, .8), 'casing', tint=WARM)

    # the pyramid behind it
    x, y, wide, deep, high = 1.2, -23.6, 8.6, 7.4, 8.8

    def at(z):
        return max(.3, wide * (1 - z / high)), max(.3, deep * (1 - z / high))
    if stage == 1:
        plot(w, x, y, wide - .6, 6.4)
    else:
        w.box((x, y, 0), (wide + 1, 8., .7), 'casing', tint=WARM)
        cased = {2: 0., 3: 3., 4: high - .1}[stage]
        if cased:
            solid(w, (x, y, .6), at(0), at(cased), cased, 'casing', PALE * 1.04)
        if stage < 4:                               # its steps, still bare
            for z in np.arange(cased, 7.6 if stage == 3 else 3.6, 1.2):
                w.box((x, y, .6 + z), (*at(z + .35), 1.2), 'core', tint=CORE * w.luck.uniform(.94, 1.06))
        if stage == 2:
            w.hull([(x + a, y + b, z) for a in (-2.9, -1.2) for b, z in ((3.2, .3), (6., .3), (3.2, 3.1), (1.5, 3.4), (1.5, .3))], 'dust', tint=1.8)

    # two lesser tombs
    for x, y in ((14.2, -19.6), (14.2, -15.2)):
        if stage == 1:
            plot(w, x, y, 5.6, 2.7)
            continue
        z, paint, tint = {2: (1.1, 'core', CORE), 3: (2.8, 'core', CORE), 4: (2.9, 'casing', PALE)}[stage]
        solid(w, (x, y, 0), (6.6, 3.7), (6.6 - .5 * z, 3.7 - .45 * z), z, paint, tint)
        if stage > 2:
            w.box((x, y + 1.35, 0), (1.3, .9, 1.9), 'board', tint=.36)

    # the chapel
    x, y = 13.4, -11.1
    if stage == 1:
        plot(w, x, y, 7.4, 3.)
    else:
        w.box((x, y, -.5), (8.6, 4.4, 1.3), 'casing', tint=WARM)
        if stage == 2:
            for a, b, l, d in ((0, -1.7, 7.6, .7), (-3.5, 0, .7, 3.4), (3.5, 0, .7, 3.4)):
                w.box((x + a, y + b, .6), (l, d, 1.1), 'core', tint=CORE)
        else:
            w.box((x, y - .9, .6), (7.6, 2.4, 3.2), 'casing', tint=RED)
            w.box((x, y + .4, .7), (1.4, .2, 2.4), 'board', tint=.36, fine=True)
            w.box((x, y + 1.55, 3.7), (7.8, 1.1, .7), 'casing', tint=RED)
        for e in (-3.2, -1.7, 1.7, 3.2):
            w.round((x + e, y + 1.55, .8), [(0, .46), (3. if stage > 2 else .9, .4)], 'casing', 6, RED * 1.08)
        if stage == 4:
            w.box((x, y, 4.2), (8.4, 4.4, .6), 'casing', tint=RED * 1.12)
        if stage == 3:
            for e in np.linspace(-3.4, 3.4, 5):
                w.beam((x + e, y - 1.9, 4.), (x + e, y + 1.9, 4.6), .45)

    # what lies about, and what grows there
    if stage == 1:
        stack(w, -15.5, -20.4, .3)
        stack(w, 9.5, -14.8, 1.2, (3, 2, 1))
        sledge(w, -3.5, -9.7, .1)
        w.logs((13, -23), 4.5, 2, .55)
    if stage == 2:
        stack(w, -16.6, -9.8, .1)
        sledge(w, -8.5, -9.4, -.1)
        stack(w, 8.6, -20.6, .5, (2, 1))
        w.logs((7.4, -10.4), 4.5, 2, .2, 1.)
    if stage == 3:
        stack(w, -15.8, -9.5, 0, (2, 1))
        sledge(w, -2.4, -9.4, .05)
    if stage > 1:
        some = [(-17.4, -19.6, 1.5), (-14., -22.2, 1.7), (-8.4, -24.8, 1.6), (8.6, -23.4, 1.5), (17.8, -17.3, 1.1)]
        bushes(w, some[::2] if stage == 2 else some)
    if stage == 4:
        bushes(w, [(-17.6, -10.2, 1.2), (8.2, -17., 1.6), (9.2, -19.4, 1.3), (-5.6, -21.8, 1.2)])
    for outline, *_ in w.faces:
        outline[:, 1] -= BACK


TOMBS = {'tomb-1': (tomb, 1), 'tomb-2': (tomb, 2), 'tomb-3': (tomb, 3), 'tomb': (tomb, 4)}
