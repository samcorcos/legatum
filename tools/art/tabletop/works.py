"""The tabletop's solid land works, each laid out round the north of its hex so that a unit fits in the middle.
usage: works.py <pack folder> [name ...]"""
import sys
import numpy as np
import digs
from digs import keyed, spin
import stock
import ruins
import tomb
from PIL import Image
from kit import Work, bake, unit
from pack import pack


def ring(turn, far):
    """A place this many degrees clockwise from north."""
    t = np.radians(turn)
    return np.array([far * np.sin(t), -far * np.cos(t), 0])


def turned(at, axis, angle):
    """A part that goes back and forth about a place, by an angle that `angle` gives."""
    return lambda t: spin(np.array(at, float), axis, angle(t) - angle(0))


def moved(by):
    """A part that goes along without turning, by what `by` gives."""
    return lambda t: np.c_[np.eye(3), np.array(by(t), float) - by(0)]


def afloat(at, turn, rolls, heaves, drift=0.):
    """A boat on a light swell, that rolls and heaves so many times a round and drifts as far as this along its own length."""
    c, s = np.cos(turn), np.sin(turn)

    def move(t):
        sway = lambda n: np.sin(2 * np.pi * n * t)
        roll, pitch = spin(at, np.array([c, s, 0]), .055 * sway(rolls)), spin(at, np.array([-s, c, 0]), .025 * sway(heaves))
        m = roll[:, :3] @ pitch[:, :3]
        return np.c_[m, at - m @ at + [c * drift * sway(1), s * drift * sway(1), .16 * sway(heaves)]]
    return move


def boat(w, at, long, turn, rolls, heaves, drift=0., sail=False):
    with w.moving(afloat(np.array(at, float), turn, rolls, heaves, drift)):
        w.boat(at, long, turn, sail)


def farm(w, irrigated, hay=True):
    if irrigated:
        w.laid = True
        if not w.close:
            with w.placed((-21., 0.), SIZE * 1.35, -.08):
                w.house((0, 0, 0), (6.6, 5, 3.5, 2.8), 'rubble', 'thatch', chimney=True)
        # One lifting wheel and its stone watercourse. Tight sites keep the wheel.
        with w.placed((0., -22.), SIZE * 1.35, -.69):
            hub = np.array([0., 0., 5.2])
            rim = [hub + [4.5 * np.cos(t), 0, 4.5 * np.sin(t)] for t in np.arange(10) * np.pi / 5]
            with w.moving(lambda t: spin(hub, [0, 1, 0], 4 * np.pi * t), over=True):
                for k, on in enumerate(rim):
                    w.beam(on, rim[(k + 1) % 10], (1.55, .95), 'cut', tint=.65)
                    if k < 5:
                        w.beam(on, rim[k + 5], .48, tint=1.15)
            for k in (-2.5, 2.5):
                w.beam((k, -1.2, -1), (0, -1.2, 5.4), .7)
        with w.placed((0., -22.), SIZE * 1.35):
            # The intake widens at the bank. A narrower tail runs down into the field.
            for paint, rim, top in [('ashlar', .45, .52), ('channel', 0., .7)]:
                w.hull([(side * (width + rim), y, z) for side in (-1, 1)
                        for y, width, high in [(-4.4, 2., top), (5.5, .82, -.15)]
                        for z in (-1. if paint == 'ashlar' else high - .14, high)], paint)
    else:
        with w.larger((-7, -21.5)):
            w.house((-7, -21.5, 0), (6.4, 4.9, 3., 3.), 'board', 'thatch', -.3)
        if not hay:
            return
        with w.larger((3.4, -22.4)):
            w.round((3.4, -22.4, 0), [(-1, 1.9), (1.1, 2.), (2.7, 1.3), (4., .3)], 'straw')


def frame(w, at, foot, top, high, paint, girts, thick=.75, tint=.9):
    """Four legs leaning together, with girts round them at (height, half width)."""
    x, y = at
    for a in (-1, 1):
        for b in (-1, 1):
            w.beam((x + foot * a, y + foot * b, -2), (x + top * a, y + top * b, high), thick, paint, tint)
    sides = ((-1, -1, 1, -1), (1, -1, 1, 1), (1, 1, -1, 1), (-1, 1, -1, -1))
    for (z, r), (up, s) in zip(girts, (*girts[1:], (high, top))):
        for a, b, c, d in sides:
            w.beam((x + r * a, y + r * b, z), (x + r * c, y + r * d, z), .6 * thick, paint, tint)
            w.beam((x + r * a, y + r * b, z), (x + s * c, y + s * d, up), .45 * thick, paint, tint, fine=True)


def yard(w, width, depth):
    """The broken ground between the machines and the road. It reaches up to the work even in a narrow gap."""
    w.laid = True
    if w.close:
        width, depth = 14, 15
    # The yard follows the banks of stores, then narrows to ruts towards the road.
    side = [(.32, -1), (.59, -.71), (1., -.48), (.95, .19), (.69, .34), (.43, .22), (.18, .72)]
    edge = np.array(side + [(-x, y) for x, y in reversed(side)])
    # Cut the corners twice to round the edges of the worn patches.
    for _ in range(2):
        along = (np.roll(edge, -1, axis=0) - edge) / 4
        edge = np.stack((edge + along, edge + 3 * along), axis=1).reshape(-1, 2)
    w.floor = edge * [width, depth] - [0, 10]


def lumber_mill(w, _):
    yard(w, 23, 16)
    with w.placed((0, -23.6 if w.close else -22.8), SIZE * 1.5):
        saw(w)
    with w.loose():
        for angle in (-43, 43):
            with w.placed(ring(angle, 21.3)[:2], SIZE * 1.5, np.radians(angle)):
                w.logs((0, 0, 0), 11, 3, 0, 3.2, 'bark', (1.32, 1.43, 1.5), layers=2)


def saw(w):
    w.house((0, 0, 0), (10.8 if w.close else 12, 6.4, 4., 3.2), 'board', 'shingle', open_=True)
    w.box((0, 0, -1), (7.4, 1.4, 2.3), 'board', tint=.8)
    # The log goes slowly through the saw, then back for the next cut, twice a round.
    fed = keyed((0, 0), (8, 4.6), (9, 4.6), (12, 0))
    with w.moving(moved(lambda t: [fed(t % .5), 0, 0])):
        w.logs((.3, .2, 1.25), 9, 1, thick=1.9, paint='bark')
    # The wheel that drives the saw, outside, where the roof hides nothing of it.
    hub = np.array([0 if w.close else 2, 5, 4.5])
    rim = [hub + 3.8 * np.array([np.cos(t), 0, np.sin(t)]) for t in np.arange(8) * np.pi / 4]
    w.beam(hub + [0, .7, 0], hub - [0, 4, 0], .5, 'iron')
    with w.moving(lambda t: spin(hub, [0, 1, 0], 6 * np.pi * t), over=True):
        for k, on in enumerate(rim):
            w.beam(on, rim[(k + 1) % 8], (1.3, .75), 'timber', 1.4)
            w.beam(on - [0, .9, 0], on + [0, .9, 0], .85, 'cut')
            if k < 4:
                w.beam(on, rim[k + 4], .55, 'timber', 1.25, fine=k % 2 == 1)


def vat(w, at, r, high, paint):
    """A tank with a lid, staved or riveted."""
    w.round(at, [(-1, r), (high, .94 * r)], paint, 12, 1.05)
    w.round(at, [(high, r), (high + .5, r), (high + .9, .3)], paint, 12, .85)


def oil(w, deep):
    yard(w, 20, 15)
    with w.placed((0, -23.1), SIZE * 1.5):
        derrick(w, deep)
    with w.loose():
        with w.placed(ring(-52, 22)[:2], SIZE * 1.5):
            vat(w, (0, 0, 0), 3.7, 5.2, 'iron' if deep else 'board')
        with w.placed(ring(51, 22)[:2], SIZE * 1.5, -.68 if deep else .89):
            pump(w, deep)


def derrick(w, deep):
    # Pale steel, or it is lost against its own dark yard.
    paint, tint = ('tin', .85) if deep else ('timber', .95)
    frame(w, (0, 0), 4.6, 1.3, 20, paint, ((.6, 4.4), (5.6, 3.6), (10.4, 2.8), (15, 2.1)), .95, tint)
    w.box((0, 0, 19.8), (4.2, 4.2, .6), paint, tint=tint)
    w.box((0, 0, 20.4), (2, 2, 1.5), paint, tint=.8)
    w.box((0, 0, -1), (10.4, 10.4, 1.4), 'board', tint=.75)
    # The drill goes up and drops, down through the floor.
    beat = lambda t: np.cos(12 * np.pi * t)
    with w.moving(moved(lambda t: [0, 0, .9 - .9 * beat(t)])):
        w.box((0, 0, -1.6), (.8, .8, 18), 'iron', tint=.6)


def pump(w, deep):
    beat = lambda t: np.cos(12 * np.pi * t)
    if deep:
        # A nodding pump.
        at = np.zeros(3)
        w.box((*at[:2], -1), (3.6, 10, 1.7), 'board', .15, .7)
        for x in (-1.5, 1.5):
            for y in (-2.3, 2.3):
                w.beam(at + [x, y, .5], at + [0, 0, 7.8], .65, 'tin', .75)
        with w.moving(turned(at + [0, 0, 8], [1, 0, 0], lambda t: -.21 * beat(t))):
            w.beam(at + [0, -5.4, 9.1], at + [0, 4.9, 6.9], (1., 1.3), 'tin', .85)
            w.hull([at + [e, y, z] for e in (-.6, .6) for y, z in ((-5.2, 10.5), (-6.6, 8.6), (-6.3, 6.4), (-5.2, 7))], 'tin', None, .85)
            w.box(at + [0, 4.7, 4.6], (1.5, 1.7, 3.2), 'iron')
    else:
        # The beam that lifts it, on a post beside the derrick, and the rod that drives the beam.
        out, high = unit([1, 0, 0]), np.array([0, 0, 7.2])
        post = np.zeros(3)
        tip = lambda t: 5.4 * np.sin(.19 * beat(t))
        w.beam(post - [0, 0, 1], post + high, .95, 'timber')
        for k in (-1, 1):
            w.beam(post + 2 * k * out - [0, 0, 1], post + .75 * high, .5, 'timber')
        with w.moving(turned(post + high, [-out[1], out[0], 0], lambda t: -.19 * beat(t))):
            w.beam(post + high - 6.3 * out - [0, 0, 1.2], post + high + 5.4 * out + [0, 0, 1], (1.1, 1.4), 'timber', 1.1)
        end = post + 5 * out
        with w.moving(moved(lambda t: [0, 0, tip(t)])):
            w.beam(end + [0, 0, .8], end + [0, 0, 8], .4, 'iron')
        w.box((*end[:2], -1), (3, 2.2, 2.4), 'board', np.arctan2(out[1], out[0]), .75)


def sweep(w, foot, tub):
    """A long pole on a post, with a bucket at its end that goes down into the tub twice a round, and up again."""
    along = unit(tub - foot)
    far, top = np.linalg.norm(tub - foot), foot + [0, 0, 6.6]
    dip = keyed((0, 0), (1.5, 0), (4.5, .38), (6.5, .38), (10, 0), (12, 0))
    angle = lambda t: .3 - dip(t % .5)
    tip = lambda t: far * np.cos(angle(t)) * along + [0, 0, far * np.sin(angle(t))]
    w.beam(foot - [0, 0, 1], top, .7)
    with w.moving(turned(top, [along[1], -along[0], 0], angle)):
        w.beam(top - .5 * tip(0), top + tip(0), .5, tint=1.1)
        w.beam(top - .52 * tip(0), top - .36 * tip(0), 1.3, 'drystone')
    end = top + tip(0)
    with w.moving(moved(tip)):
        w.beam(end - [0, 0, 4.2], end, .18, 'iron', .6, fine=True)
        w.hull([end + [r * a, r * b, z] for a in (-1, 1) for b in (-1, 1) for r, z in ((.55, -5.4), (.8, -4))], 'board', None, .85)


def well_farm(w, _):
    """The same barn, with a well in the place of its hay. The bucket clears the stone rim on the way down."""
    farm(w, False, hay=False)
    well = np.array([2.5, -20.8, 0.])
    with w.larger(well):
        w.round(well, [(-1., 2.8), (.7, 2.8)], 'drystone', 8)
        w.round(well, [(.7, 2.), (.8, 2.)], 'iron', 8, [.25, .48, .55])
        for angle in np.arange(6) * np.pi / 3:
            at = well + [2.4 * np.cos(angle), 2.4 * np.sin(angle), .6]
            w.box(at, (1.1, 2.45, 1.4), 'ashlar', angle, 1.12)
        sweep(w, np.array([-1.8, -16.8, 0.]), well)


def leach(w, x, salt):
    """The shorter vat holds earth almost to the rim. Liquor lies lower in the other."""
    length = 8.6 if salt else 7.
    level = 1.7 if salt else 2.5
    w.box((x, 0, -1), (length, 7.6, level + 1), 'board')
    w.box((x, 0, level), (length - .9, 6.7, .15), 'oil' if salt else 'soil', tint=[1.6, 1., .6])
    for sign in (-1, 1):
        w.box((x, sign * 3.4, level), (length + .2, 1., 3.1 - level), 'timber', tint=1.6)
        w.box((x + sign * (length / 2 - .4), 0, level), (1., 6., 3.1 - level), 'timber', tint=1.6)


def saltpetre(w, more):
    yard(w, 25, 16)
    with w.placed((0, -23.8 if w.close else -21.9), SIZE * 1.5):
        x = -1 if w.close else -5
        leach(w, x, True)
        if not w.close:
            leach(w, 5, False)
        sweep(w, np.array([3.6 if w.close else 0., 0, 0]), np.array([x, 0, 0]))
        if w.close and more:
            # Compact boiling hearth and stone chimney so upgraded works stay distinct on tight sites.
            w.box((-4.4, -1.6, -1), (2.4, 2.4, 3.2), 'rubble', tint=.92)
            w.box((-4.4, -1.6, 2.0), (1.4, 1.4, 6.8), 'rubble', tint=.95)
            w.box((-4.4, -1.6, 8.6), (1.7, 1.7, .45), 'ashlar', tint=.9)
    with w.loose():
        with w.placed(ring(-45, 21.6)[:2], SIZE * 1.5, -.85):
            w.house((0, 0, 0), (10, 7, 3.8, 2.6), 'board', 'thatch', open_=True, chimney=more)
            w.heap((0, 0, 0), 3., 2.6, 'soil', .6)
    # On a narrow site the salt is raked into a shorter ridge beside the vat.
    at, turn = ((4.7, -23.8), np.pi / 2) if w.close else (ring(45, 21.6)[:2], .85)
    with w.placed(at, SIZE * 1.5, turn):
        length, width = (3.4, 1.35) if w.close else (4.6, 3.1)
        rim = [(length * np.cos(t), width * np.sin(t), -.4) for t in np.arange(9) * 2 * np.pi / 9]
        w.hull([*rim, (-1.6, .3, 1.8), (.9, -.6, 2.2), (2., .4, 1.3)], 'salt', tint=1.2)


def carried(low, high, k):
    """A load on a belt, `k` of its way along at first. It falls off the end, and is too small to see on its way back."""
    ride = high - low

    def at(s):
        fall = max(s - .82, 0) / .1
        size = min((s - .035) / .06, 1 - max(s - .9, 0) / .035, 1)
        return low + min(s, .9) / .82 * ride - [0, 0, 2.6 * min(fall, 1) ** 2], max(size, .01)
    start = at(k)[0]

    def move(t):
        place, size = at((k + 3 * t) % 1)
        return np.c_[size * np.eye(3), place - size * start]
    return move


def crystal(w, x, y, r, high, lean):
    """Six flat faces and a pointed termination on the exposed vein."""
    r, high = .85 * r, .85 * high
    t = np.arange(6) * np.pi / 3 + .2
    rings = [[(x + r * np.cos(a) + lean * z, y + r * np.sin(a), z) for a in t] for z in (-1, .7 * high)]
    w.hull([*rings[0], *rings[1], (x + lean * high, y, high)], 'quartz', tint=[.76, 1., 1.23])


def quartz(w, more):
    yard(w, 22, 15)
    with w.placed((0, -23.8 if w.close else -22.2), SIZE * 1.5):
        screen(w)
    with w.loose():
        with w.placed(ring(44, 21.6)[:2], SIZE * 1.5, .77):
            crystal(w, 0, -1, 3.9, 13, .12)
            crystal(w, -4, 1, 2.6, 8.5, -.33)
            crystal(w, 4, 1, 2.7, 9.5, .37)
        with w.placed(ring(-42, 22)[:2], SIZE * 1.5, -.84):
            w.house((0, 0, 0), (7, 5, 4, 2.3), 'tin', 'tin', door=False)
            if more:
                w.round((-7, -.5, 0), [(-1, 2.7), (8.6, 2.7), (10., .5)], 'tin', 12)


def screen(w):
    x = -3 if w.close else -9
    top = 3 if w.close else 5
    if w.close:
        crystal(w, top, -1, 2.8, 11., .18)
        crystal(w, top - 1, 2, 2, 6, -.25)
    else:
        w.rock((top, 0, 0), (3.8, 3.2, 2.6), 'drystone', .85, 10)
    w.box((x, 0, -1), (5, 5, 7.6), 'tin')
    low, high = np.array([x + 2., 0, 4.4]), np.array([top - 2., 0, 8.])
    turn = np.arctan2(*(high - low)[1::-1])
    w.beam(low, high, (1.9, .8), 'iron', .8)
    # Sand rides up it and falls on the heap, three loads after one another, each three times a round.
    for k in (.2, .2 + 1 / 3, .2 + 2 / 3):
        with w.moving(carried(low + [0, 0, .4], high + [0, 0, .4], k)):
            w.box(low + k / .82 * (high - low) + [0, 0, .4], (2.1, 1.5, 1.), 'quartz', turn)
    if not w.close:
        for y in (-1, 1):
            w.beam((0, y, -1), (0, .6 * y, 6.6), .6, 'iron')


def fishing_boats(w, group):
    # The same safe side of a strait may have to serve several neighbours.
    w.laid = True
    if group == 'pair':
        for x, y, turn in [(-10., -13., -.64), (7.5, -15., .45)]:
            with w.placed((x, y), SIZE * 1.5, turn):
                boat(w, (0, 0, 0), 13., 0., 4 if x < 0 else 6, 5, .8, sail=True)
        return
    alone = group == 'single'
    with w.placed((1., -16.8) if alone else (-5.6, -16.7), SIZE * 1.5, .15 if alone else -.32):
        boat(w, (0, 0, 0), 17, 0., 4, 5, .8, sail=True)
    if not alone:
        with w.placed((10.3, -13.1), SIZE * 1.5, .61):
            boat(w, (0, 0, 0), 11.5, 0., 6, 5, 1.2)
    # A short string of corks rides the swell alongside the sailboat.
    with w.placed((-14.7, -10.5) if alone else (-15.7, -7.2), SIZE * 1.5, 1.03):
        with w.moving(afloat(np.zeros(3), 0., 5, 4)):
            for a in np.linspace(-1., 1., 7):
                w.round((5.5 * a, 2.2 * (1. - a * a), 0), [(-.3, .5), (.3, .62), (.7, .3)], 'board', 6, 1.5)


def pen(w, depth=5.4):
    t = np.arange(13) * 2 * np.pi / 12
    p = np.c_[5.4 * np.cos(t), depth * np.sin(t)]
    w.face([(*at, .12) for at in p[:-1]], 'pool', [0, 0, -1], [2.8, 2.9, 3.3])
    for a, b in zip(p, p[1:]):
        w.beam((*a, .35), (*b, .35), .88, 'cut', 1.1)
        w.beam((*a, 1.9), (*b, 1.9), .36, 'cut', 1.05, fine=True)
        w.beam((*a, 0), (*a, 2.1), .4, 'iron', .7, fine=True)

    # Two silver backs break the water inside the net.
    for u, v, turn in [(-1., -1.5, .38), (1., 1.3, -.25)]:
        c, sn = np.cos(turn), np.sin(turn)

        def point(a, b, z):
            return (u + c * a - sn * b, v * depth / 5.4 + sn * a + c * b, z)

        w.hull([point(-1.6, 0, .2), point(1.65, 0, .2), point(.2, -.7, .2),
                point(.2, .7, .2), point(.2, 0, .84)], 'salt', tint=[.9, 1., 1.12])
        w.hull([point(-1.2, 0, .3), point(-2., -.68, .25), point(-2., .68, .25),
                point(-2., 0, .6)], 'salt')


def fish_farm(w, centres, skiff, turn):
    w.laid = True
    for at in centres:
        with w.placed(at, SIZE * 1.5):
            pen(w)
    with w.placed(skiff, SIZE * 1.5, turn):
        boat(w, (0, 0, 0), 8, 0., 6, 5, 2.6)


def inlet(w, _):
    # In a narrow inlet two long pens follow the strip between the ship and the surf.
    w.laid = True
    for t in (-24, 24):
        with w.placed(ring(t, 14.8)[:2], SIZE * 1.5, np.radians(t)):
            pen(w, 2.25)
    w.beam((-2., -13., .6), (2., -13., .6), (1.3, .5), 'board', 1.2)
    with w.placed((14.5, -2.), SIZE * 1.5, 1.43):
        boat(w, (0, 0, 0), 8, 0., 6, 5, 2.6)


def aquaculture(w, _):
    fish_farm(w, [ring(t, 19.)[:2] for t in (-40, 0, 40)], (18., -4.), 1.36)
    # The curved walk ends at the two outer pens.
    path = [ring(t, 14.3) + [0, 0, .6] for t in (-40, -20, 0, 20, 40)]
    for a, b in zip(path, path[1:]):
        w.beam(a, b, (2., .5), 'board', 1.2)


def jetty(w, _):
    fish_farm(w, [(-15., -16.), (-3., -20.), (9., -20.)], (17., -10.), 1.05)
    w.beam((-10., -14.5, .6), (11., -14.5, .6), (2., .5), 'board', 1.2)
    w.beam((-10., -14.5, .6), (-10., -19., .6), (2., .5), 'board', 1.2)


def loose_nets(w, _):
    fish_farm(w, [(-10., -19.5), (-17., -10.), (14., -13.)], (1., -15.), .12)
    for t in np.linspace(0, 1, 5):
        w.round((-3. + 13. * t, -21. - 2. * np.sin(t * np.pi), 0),
                [(-.2, .8), (.7, .45)], 'board', 4, 1.5)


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


WORKS = {
    'farm': (farm, False), 'irrigated-farm': (farm, True), 'pasture': (stock.pasture, False), 'ranch': (stock.pasture, True),
    'quarry': (digs.quarry, False), 'deep-quarry': (digs.quarry, True), 'mine': (digs.mine, False), 'deep-mine': (digs.mine, True),
    'lumber-mill': (lumber_mill, False), 'oil-well': (oil, False), 'deep-oil-well': (oil, True),
    'saltpetre-works': (saltpetre, False), 'deep-saltpetre-works': (saltpetre, True),
    'quartz-mine': (quartz, False), 'deep-quartz-mine': (quartz, True),
    'fishing-boats': (fishing_boats, 'skiff'), 'fishing-single': (fishing_boats, 'single'),
    'fishing-pair': (fishing_boats, 'pair'), 'aquaculture': (aquaculture, False),
    'fish-jetty': (jetty, False), 'fish-floats': (loose_nets, False), 'fish-inlet': (inlet, False),
    'camp': (camp, False), 'ruin': (ruins.ruin, False),
    **tomb.TOMBS,
    'well-farm': (well_farm, False), 'pasture-fence': (stock.fence, False), 'ranch-shed': (stock.shed, False),
    **{f'cow-{kind}': (stock.cow, kind) for kind in stock.COWS},
}

# All of a land work or a fishing place is this much smaller than it is written above, so that its sheds are of a size with a
# town's houses. It is the same for every one of them, wherever it stands.
SIZE = .62
SITES = ('camp', 'ruin', *tomb.TOMBS)
# How far north the middle of a close layout lies: as far from the road on either side as from the sides of the hex.
CLOSE = 24.9
STEP = 2.
# The jetty and the loose group share the short arc of pens when the coast leaves too little room.
ALONE = ('farm', 'well-farm', 'pasture', 'ranch', 'pasture-fence', 'ranch-shed', *(f'cow-{kind}' for kind in stock.COWS), 'fishing-boats', 'fishing-single', 'fishing-pair', 'aquaculture', 'fish-jetty', 'fish-floats', 'fish-inlet')


def build(name):
    make, more = WORKS[name.removesuffix('-close')]
    w = Work(sum(map(ord, make.__name__)), name.endswith('-close'))
    make(w, more)
    if name in SITES or w.laid:
        return w
    on = np.concatenate([on[:, :2] for on, *_ in w.faces])
    low, high = SIZE * on.min(0), SIZE * on.max(0)
    # What is narrow stands as a close layout does. What is wide lies round the unit in the middle.
    narrow = w.close or np.linalg.norm(high - low) < 2 * 7.8
    # Leave the road verge clear beside the bucket.
    north = 11.55 if name == 'well-farm' else 9.
    w.resize(SIZE, -(low + high) / 2 - [0, CLOSE] if narrow else [-(low + high)[0] / 2, -north])
    return w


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
    for _, levels in work.herd:
        on |= {tuple(np.floor(p[:2] / STEP).astype(int)) for p in levels[0][0]}
    # The loose group can face either way. Reserve both footprints.
    if name == 'fish-floats':
        on |= {(-x - 1, y) for x, y in on}
    return sorted([float((x + .5) * STEP), float((y + .5) * STEP)] for x, y in on)


# The seconds in which every part that moves comes round, and how many poses that has.
ROUND, POSES = 24, 96


def poses(works):
    """A row for each pose, and in it what stands still, then every part, as `bake` numbers them."""
    moves = [lambda t: np.eye(3, 4), *(m for w in works.values() for m in w.moves)]
    return np.array([[move(k / POSES % 1) for move in moves] for k in range(POSES + 1)])


if __name__ == '__main__':
    works = {}
    for n in sys.argv[2:] or [*WORKS, *(f'{n}-close' for n in WORKS if n not in (*SITES, *ALONE))]:
        works[n] = build(n)
    models, sheet = bake(works, 2048, 2048 if len(works) < 8 else 4608)
    # Five texels a unit: the closest view shows 4.8 pixels of one.
    sheet = sheet.resize([v * 5 // 8 for v in sheet.size], Image.LANCZOS)
    pack(sys.argv[1], models, sheet, lossy=92, share_corners=True, poses=poses(works), round_=ROUND,
         feet={'step': STEP, 'covers': {n: feet(n, w) for n, w in works.items()},
               'floors': {n: {k: [[round(float(v), 2) for v in p] for p in on] for k, on in (('outline', w.floor), ('trodden', w.trodden))}
                          for n, w in works.items() if len(w.floor)}})
