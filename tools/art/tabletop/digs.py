"""The Quarry of the 3D map: a grassy rise with a bite taken out of it, cut back in benches to a floor of bare stone. After the
2D map's own pieces (app/public/terrain/library/quarry: `cut-04` for the benches, `work-02` for the hoist, `block-01` for the stack).

Turns are degrees clockwise from north, `far` is from the hex's middle, which stays free for a unit."""
from contextlib import nullcontext
import numpy as np
from kit import unit


def keyed(*keys):
    """A value over the round's 24 seconds, eased from each (second, value) to the next."""
    def at(share):
        t = 24 * share
        t += 24 * (t < keys[0][0])
        for (a, v), (b, u) in zip(keys, (*keys[1:], (keys[0][0] + 24, keys[0][1]))):
            if t <= b:
                return v + (u - v) * ease(a, b, t)
    return at


def spin(at, axis, angle):
    """A turn about an axis through a place."""
    (x, y, z), c, s = axis, np.cos(angle), np.sin(angle)
    m = c * np.eye(3) + s * np.array([[0, -z, y], [z, 0, -x], [-y, x, 0]]) + (1 - c) * np.outer(axis, axis)
    return np.c_[m, np.array(at) - m @ at]


def lifted(m, z):
    """The same, after going up by `z`."""
    return np.c_[m[:, :3], m[:, 3] + z * m[:, 2]]


def ring(turn, far, z=0.):
    t = np.radians(turn)
    return np.array([far * np.sin(t), -far * np.cos(t), z])


def ease(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def weathered(w):
    """All its timber in the paler wood."""
    w.faces = [(on, n, 'timber' if paint == 'board' else paint, *rest) for on, n, paint, *rest in w.faces]


class Rise:
    """The rise the works are dug into: from `low` to `high` turns, `up` at its crest, and open to the south between `cut`."""

    def __init__(self, w, low, high, up, cut, crest=25.6, foot=31., falls=34):
        self.low, self.high, self.up, self.cut, self.crest, self.foot = low, high, up, cut, crest, foot
        # Over how many turns it comes down at either end: far, and a view from the side looks in over it.
        self.falls = falls
        self.waves = w.luck.uniform(0, 6.3, 4)

    def top(self, t):
        """Its height at the crest."""
        a, b, c, _ = self.waves
        ragged = 1 + .07 * np.sin(t / 7 + a) + .06 * np.sin(t / 3.1 + b) + .03 * np.sin(t / 1.7 + c)
        return self.up * ragged * ease(self.low, self.low + self.falls, t) * ease(-self.high, -self.high + self.falls, -t)

    def at(self, t, far):
        """The height of its turf."""
        out = ease(-self.foot, -self.crest, -far)
        inner = ease(15.5, self.crest - 1.5, far)
        return self.top(t) * np.minimum(out, inner) - .5 * (1 - np.minimum(out, inner))

    def turf(self, w, paint, tint, bare=.35):
        """Its skin of grass, with the rock showing near the crest."""
        turns = np.linspace(self.low, self.high, int((self.high - self.low) / 8) + 1)

        def corner(t, far):
            p = ring(t, far, self.at(t, far))
            e = .4
            dx = self.at(t, far + e) - self.at(t, far - e)
            dt = self.at(t + 1, far) - self.at(t - 1, far)
            n = ring(t, 1) * -dx / (2 * e) + ring(t + 90, 1) * -dt / (2 * np.radians(far)) + [0, 0, 1]
            return p, unit(n)

        for t0, t1 in zip(turns, turns[1:]):
            fars = [self.crest, *(f for f in (27.2, 29) if f < self.foot), self.foot]
            if not self.cut[0] - 1 < (t0 + t1) / 2 < self.cut[1] + 1:
                fars = [15.5, 18, 21, *fars]
            for f0, f1 in zip(fars, fars[1:]):
                four = [corner(t, f) for t, f in ((t0, f0), (t1, f0), (t1, f1), (t0, f1))]
                p, n = np.array([c[0] for c in four]), np.array([c[1] for c in four])
                grown = 1 - (1 - bare) * ease(.45, 1, p[:, 2] / self.up)
                for q in ((0, 1, 2), (0, 2, 3)):
                    q = list(q)
                    if np.linalg.norm(np.cross(p[q[1]] - p[q[0]], p[q[2]] - p[q[0]])) > 1e-3:
                        w.face(p[q], paint, [0, 0, -60], tint, grown[q], n[q])


    def ends(self, w, paint, tint):
        """The two sides of the cut, from the turf down."""
        for t, away in ((self.cut[0], -1), (self.cut[1], 1)):
            fars = [15.5, 18, 21, 23.5, self.crest, *(f for f in (27.2, 29) if f < self.foot), self.foot]
            for a, b in zip(fars, fars[1:]):
                top = [ring(t, f, self.at(t, f)) for f in (b, a)]
                w.face([ring(t, a, -1.2), ring(t, b, -1.2), *top], paint, ring(t + 20 * away, a), tint)


def block(w, four, low, high, tilt=0., tint=1., wall='cut'):
    """A piece of a bench over four corners of ground, its front first: its cut front, its two ends and its trodden top."""
    a, b, c, d = (np.array(p, float) for p in four)
    up = lambda p, z: p + [0, 0, z]
    mid = (a + b + c + d) / 4 + [0, 0, (low + high) / 2]
    # The front leans back a little.
    out = unit((c + d) / 2 - (a + b) / 2) * .07 * max(high - low, 0)
    e, f = up(a + out, high - tilt), up(b + out, high + tilt)
    g, h = up(c, high + tilt), up(d, high - tilt)
    w.face([up(a, low), up(b, low), f, e], wall, mid, tint)
    w.face([up(a, low), up(d, low), h, e], wall, mid, tint * .97)
    w.face([up(b, low), up(c, low), g, f], wall, mid, tint * .97)
    for three in ((e, f, g), (e, g, h)):
        w.face(three, 'bench', mid, tint)


def between(line, t):
    """The place on a broken line of (turn, far) at a turn: its stretches are straight on the ground."""
    k = min(max(sum(turn <= t for turn, _ in line) - 1, 0), len(line) - 2)
    p, q = (ring(*c) for c in line[k:k + 2])
    ray, along = ring(t, 1), q - p
    # Where the ray from the middle meets the stretch.
    s = (p[1] * ray[0] - p[0] * ray[1]) / (along[0] * ray[1] - along[1] * ray[0])
    return p + s * along


def hoist(w, at, turn, high=9., wait=0):
    """Two pairs of legs, a beam across them, and a block on the rope, which the drum winds up and lets down. `wait` is how many
    seconds it is behind another."""
    lift = keyed(*sorted(((t + wait) % 24, z) for t, z in ((1, 4.6), (5, 4.6), (10, .1), (15, .1), (22, 4.6))))
    # The block swings a little on its rope.
    swing = lambda t: .035 * np.sin(10 * np.pi * t)
    c, s = np.cos(turn), np.sin(turn)
    put = lambda x, y, z: (at[0] + c * x - s * y, at[1] + s * x + c * y, z)
    for k in (-1, 1):
        for d in (-1, 1):
            w.beam(put(3.5 * k, 2. * d, -1), put(3.1 * k, .15 * d, high), .68)
        w.beam(put(3.35 * k, -1.2, high * .36), put(3.35 * k, 1.2, high * .36), .45, fine=True)
    w.beam(put(-4.3, 0, high), put(4.3, 0, high), .85)
    hub, along = np.array(put(-3.4, 0, 2.4)), np.array([-s, c, 0])
    with w.moving(lambda t: spin(hub, along, (lift(t) - lift(0)) / .6), over=True):
        w.round(hub - 1.3 * along, [(0, .6), (2.6, .6)], 'board', 7, .8, axis=along, fine=True)
        for k in (-1, 1):
            for a in (0, np.pi / 2):
                arm = 1.5 * (np.cos(a) * np.array([c, s, 0]) + np.sin(a) * np.array([0, 0, 1]))
                w.beam(hub + 1.45 * k * along - arm, hub + 1.45 * k * along + arm, .3, tint=1.1, fine=True)
    w.beam(put(-3.2, 0, 2.9), put(-.3, 0, high - .3), .16, 'iron', .6, fine=True)
    low, top = lift(0), np.array(put(0, 0, high))
    with w.moving(lambda t: np.c_[(m := spin(top, along, swing(t)))[:, :3], m[:, 3] + [0, 0, lift(t) - low]], lambda p: p[2] < low + 3):
        w.beam(put(0, 0, low + 2), put(0, 0, high), .2, 'iron', .6)
        w.stone(put(0, 0, low), (2.7, 2.1, 2), 'bench', turn)


def ladder(w, foot, head, wide=1.1):
    foot, head = np.array(foot, float), np.array(head, float)
    side = unit(np.cross(head - foot, [0, 0, 1])) * wide / 2
    for k in (-1, 1):
        w.beam(foot + k * side, head + k * side, .3, tint=1.1)
    for t in np.linspace(.12, .9, 7):
        p = foot + t * (head - foot)
        w.beam(p - side, p + side, .24, tint=1.1, fine=True)


def stack(w, at, turn, rows):
    """Dressed blocks on two runners, rows of them from the ground up."""
    c, s = np.cos(turn), np.sin(turn)
    for z, (count, deep) in enumerate(rows):
        for i in range(count):
            for j in range(deep):
                x, y = (i - (count - 1) / 2) * 2.35, (j - (deep - 1) / 2) * 1.95
                w.stone((at[0] + c * x - s * y, at[1] + s * x + c * y, .3 + 1.6 * z), (2.2, 1.8, 1.55), 'bench', turn + w.luck.uniform(-.05, .05),
                        w.luck.uniform(.88, 1.06))


def quarry(w, deep):
    # The foot of the lowest face, as a broken line. Every bench above follows it, further out.
    if w.close:
        # One narrow bite, as high as the others.
        foot = ((-14, 18.4), (1, 17.2), (14, 18.6))
        benches, up = (((0, 3.9), (3.4, 7.8), (6.6, 11.4)), 11.8) if deep else (((0, 4.3), (4.2, 8.7)), 9.2)
        rise = Rise(w, -21, 21, up, (-14, 14), 25.6, 29, falls=8)
    elif deep:
        foot = ((-56, 18.6), (-36, 16.2), (-17, 18.4), (9, 16.3), (30, 18.2), (54, 17.2))
        benches, up = ((0, 3.9), (3.4, 7.8), (6.6, 11.4)), 11.8
        rise = Rise(w, -80, 78, up, (-56, 54), 26.6, falls=62)
    else:
        foot = ((-41, 18.8), (-20, 16.9), (6, 19), (24, 17.2), (38, 18.6))
        benches, up = ((0, 4.3), (4.2, 8.7)), 9.2
        rise = Rise(w, -68, 65, up, (-41, 38), 26, falls=54)
    rise.turf(w, 'lime', .8)
    rise.ends(w, 'cut', .9)
    cut = foot[0][0], foot[-1][0]
    warm = lambda: w.luck.uniform(.82, 1.1) * np.array([1, w.luck.uniform(.96, 1.01), w.luck.uniform(.88, 1.02)])
    lines = [[(t, f + out * w.luck.uniform(.82, 1.12)) for t, f in foot] for out, _ in benches]
    for k, (_, high) in enumerate(benches):
        low = benches[k - 1][1] - 1.6 if k else -1.
        stops = [cut[0]]
        for t in [t for t, _ in foot[1:]]:
            wide = np.radians(t - stops[-1]) * lines[k][0][1]
            parts = max(1, round(wide / w.luck.uniform(4.8, 8.2)))
            shares = np.cumsum(w.luck.uniform(.6, 1.4, parts))
            stops += list(stops[-1] + (t - stops[-1]) * shares / shares[-1])
        for t0, t1 in zip(stops, stops[1:]):
            share = min(1., rise.top((t0 + t1) / 2) / up / .86)
            # Where a block was taken out the face stands back or lies lower.
            taken = w.luck.random()
            back = 1.7 if taken < .17 else w.luck.uniform(-.55, .45)
            top = high * share + w.luck.uniform(-.5, .35) - (1.5 if taken > .88 else 0)
            near = [between(lines[k], t) * (1 + back / 20) for t in (t0 + .05, t1 - .05)]
            far = [between(lines[k + 1], t) * 1.09 if k + 1 < len(lines) else ring(t, rise.crest + .3) for t in (t1, t0)]
            block(w, near + far, low, max(low + .8, top), w.luck.uniform(-.22, .22), warm())
    # The floor: raw stone at uneven depths, with a ragged edge towards the middle.
    t = cut[0] + 2
    while t < cut[1] - 4:
        wide = min(w.luck.uniform(13, 25), cut[1] - 2 - t)
        split = w.luck.uniform(16, 17)
        for near, far in ((w.luck.uniform(14.5, 15.2), split), (split, 20)):
            a, b = t + w.luck.uniform(-2, 2), t + wide + w.luck.uniform(-2, 2)
            four = ring(a, near), ring(b, near + w.luck.uniform(-.2, .6)), ring(t + wide, far), ring(t, far)
            block(w, four, -.8, w.luck.uniform(.08, .42), w.luck.uniform(-.1, .1), warm() * .95, 'bench')
        t += wide
    # What broke off lies where it fell.
    spill = cut[1] - 7 if not deep else cut[0] + 9
    for k in range(7 if deep else 6):
        near = k < 4
        t = spill + w.luck.normal() * 5 if near else w.luck.uniform(cut[0] + 5, cut[1] - 5)
        r = w.luck.uniform(.9, 1.9) if near else w.luck.uniform(.7, 1.1)
        foot_ = np.linalg.norm(between(lines[0], np.clip(t, *cut)))
        w.rock(ring(t, max(15.4, foot_ - abs(w.luck.normal()) * 1.5 - .3), .2), (r, r * .85, .8 * r), 'bench', warm() * .9, 8, fine=r < .6)
    face = lambda t, k: np.linalg.norm(between(lines[k], t))
    ladder(w, ring(-9, face(-9, 0) - 3.2, .2), ring(-9, face(-9, 0) + .3, benches[0][1] + 1.9))
    if w.close:
        with w.larger(ring(-20, 13.6)):
            stack(w, ring(-20, 13.6), -.1, ((2, 1), (1, 1)))
        with w.larger(ring(18, 14.6), 1.25):
            hoist(w, ring(18, 14.6), .15)
        return weathered(w)
    with w.larger(ring(47, 20.6)):
        hoist(w, ring(47, 20.6), .6)
    with w.larger(ring(-50, 19.6)):
        stack(w, ring(-50, 19.6), -.75, ((3, 1), (2, 1), (1, 1)))
    if deep:
        ladder(w, ring(20, face(20, 1) - 2, benches[0][1] - .3), ring(20, face(20, 1) + .6, benches[1][1] + 1.9))
        with w.larger(ring(74, 22.4)):
            stack(w, ring(74, 22.4), 1.2, ((2, 1), (1, 1)))
    weathered(w)


def crag(w, at, size, lean, paint='rock', tint=1., n=9):
    """A broken slab of bedrock: long flat faces with sharp edges between them, all of them leaning one way like the beds."""
    x, y, z = size
    t = np.sort(w.luck.uniform(0, 2 * np.pi, n))
    r = w.luck.uniform(.8, 1.05, n)
    foot = np.c_[x * r * np.cos(t), y * r * np.sin(t), np.full(n, -1.2)]
    # The top is one broad face, tilted with the beds, with a corner or two knocked off.
    high = z * (.88 + .12 * np.cos(t - lean) - .22 * (w.luck.random(n) < .3))
    keep = w.luck.uniform(.6, .86, n)
    head = np.c_[foot[:, :2] * keep[:, None], high]
    w.hull(np.array(at) + np.concatenate([foot, head]), paint, tint=tint)


def mine(w, deep):
    # The hillside the level is driven into: grass behind, sharp broken rock over and round the mouth. The rock is pale, so
    # that from far off the mouth is a dark hole in it.
    up = 10.5
    rise = Rise(w, -23, 21, up, (-18, 16), 24.6, 28, falls=7) if w.close else Rise(w, -60, 52, up, (-26, 22), 24.6)
    rise.turf(w, 'rock', .8, .2)
    rise.ends(w, 'cut', .62)
    rust = lambda: w.luck.uniform(.8, 1.15) * np.array([w.luck.uniform(1, 1.12), 1, w.luck.uniform(.86, 1.02)])
    pale = lambda: rust() * (.67, .65, .62)
    for t, far, size, lean in ((-22, 23, (4.8, 3.2, 7.2), 4.4), (-11.5, 24, (5., 3.2, 10), 5.), (1, 24.4, (5.6, 2.8, 10.6), 4.4), (12, 23.8, (4.8, 3.2, 9.4), 4.9),
                               (21, 22.8, (4.2, 3.2, 6.4), 4.5)):
        with w.loose() if abs(t) > 15 else nullcontext():
            crag(w, ring(t, far), size, lean, 'cut', pale())
    sides = () if w.close else ((-21.5, 20.6, (2.6, 2.2, 6.4)), (21, 20.6, (2.5, 2.2, 6.8)))
    for t, far, size in (*sides, (-1, 22.8, (6.4, 2., 11.8))):
        with w.loose() if abs(t) > 15 else nullcontext():
            crag(w, ring(t, far), size, w.luck.uniform(4, 5.4), 'cut', pale())
    # The mouth: a black hole, and timber round it that stands well out from the rock. It is what tells a mine from a quarry.
    y = -18.8
    mouth(w, y, 4.9 if w.close else 6.2, 9.4)
    with w.larger((0, y)):
        level(w, y)
    if w.close:
        if deep:
            with w.larger((-6.2, -16), 1.3):
                winding(w, (-6.2, -16), 1)
        else:
            w.heap((6.6, -13.2, 0), 2.4, 2.6, 'spoil', .7)
        return weathered(w)
    # Beside the headframe, not before it.
    w.heap(*(((21.4, -9.6, 0), 4.5, 4.6) if deep else ((16.4, -12.6, 0), 6.4, 6.4)), 'spoil', .7)
    with w.larger((-16, -13.6)):
        w.house((-16, -13.6, 0), (6., 4.6, 3.2, 2.5), 'rubble', 'shingle', -.7, chimney=True)
    if deep:
        with w.larger((15, -21), 1.3):
            winding(w, (15, -21))
    weathered(w)


def mouth(w, y, half, high):
    """The dark way into the hill, so large that it is the first thing to see from afar, and the pale timber that holds it open."""
    w.face([(-half, y, -.5), (half, y, -.5), (.9 * half, y, high), (-.9 * half, y, high)], 'iron', [0, -40, 2], .03)
    # What the way in leaves in its own shade.
    w.face([(-half, y, .12), (half, y, .12), (.8 * half, y + 3.4, .12), (-.8 * half, y + 3.4, .12)], 'spoil', [0, 0, -40], .22)
    front = y + 1.5
    for s in (-1, 1):
        w.beam((s * (half + .7), front, -1), (s * (.9 * half + .6), front, high + .3), 1.5, tint=1.45)
    w.beam((-half - 1.6, front, high + .9), (half + 1.6, front, high + .9), (1.6, 1.7), tint=1.45)


def level(w, y):
    """The rails out of the hill and the cart on them."""
    # The rails run out to the tip, round `bend`. The cart comes out of the dark, tips its load and goes back in for more.
    bend, wide = np.array([4.9, y - .2, 0]), 4.9
    on = lambda a: bend + [-wide * np.cos(a), wide * np.sin(a), .35]
    rail = [on(a) for a in np.radians((0, 18, 36, 54, 72, 90))]
    for a, b in zip(rail, rail[1:]):
        side = unit(np.cross(b - a, [0, 0, 1]))
        for s in (-.8, .8):
            w.beam(a + s * side, b + s * side, .24, 'iron', 1.3)
        p = (a + b) / 2 - [0, 0, .2]
        w.beam(p - 1.35 * side, p + 1.35 * side, (.5, .26), tint=.75, fine=True)
    way = keyed((3, 1.28), (8, 1.28), (15, -.6), (20, -.6))
    load = keyed((4.5, 0), (6.5, -1.), (16, -1.), (18, 0))
    out = lambda t: spin(bend, [0, 0, 1], way(0) - way(t))
    cart(w, on(way(0)) + [0, 0, .15], np.pi / 2 - way(0), out, lambda t: lifted(out(t), load(t)))


def cart(w, at, turn, goes, load):
    c, s = np.cos(turn), np.sin(turn)
    put = lambda x, y, z: np.array(at) + [c * x - s * y, s * x + c * y, z]
    with w.moving(goes):
        w.hull([put(x * k, y * k, z) for x in (-1.5, 1.5) for y in (-.95, .95) for z, k in ((.55, .78), (2., 1.))], 'board', [c, s, 0], .85)
        # Dark inside, once it is empty.
        w.face([put(x, y, 2.03) for x, y in ((-1.25, -.72), (1.25, -.72), (1.25, .72), (-1.25, .72))], 'spoil', put(0, 0, 0), .3)
        for x in (-.8, .8):
            for y in (-1, .75):
                w.round(put(x, y, .5), [(0, .5), (.25, .5)], 'iron', 8, .8, axis=[-s, c, 0], fine=True)
    with w.moving(load):
        w.hull([put(x * k, y * k, z) for x in (-1.4, 1.4) for y in (-.85, .85) for z, k in ((2., 1.), (2.7, .4))], 'spoil', None, 1.1)


def winding(w, at, stays=7, high=13.5):
    """The headframe over a shaft: legs, a wheel at the top, back stays, and the winding house beside it."""
    x, y = at
    for a in (-1, 1):
        for b in (-1, 1):
            w.beam((x + 2.5 * a, y + 2.2 * b, -1), (x + .9 * a, y + .8 * b, high), .75)
        w.beam((x + .9 * a, y + .6, high - .6), (x + 1.6 * a, y + stays, -1), .7)
        for z, r in ((3.6, 2.1), (7.4, 1.6)):
            w.beam((x + r * a, y - r * .88, z), (x + r * a, y + r * .88, z), .45, fine=True)
    for z, r in ((3.6, 2.1), (7.4, 1.6), (11, 1.2)):
        for b in (-1, 1):
            w.beam((x - r, y + b * r * .88, z), (x + r, y + b * r * .88, z), .45)
    w.box((x, y, high - .2), (3., 2.8, .5), 'board')
    rim = [np.array([x + 2. * np.cos(t), y + .3, high + 2. + 2. * np.sin(t)]) for t in np.arange(10) * np.pi / 5]
    # It winds a load up the shaft, then lets the rope down.
    wound = keyed((1, 0), (10, 9), (13, 9), (22, 0))
    with w.moving(lambda t: spin([x, y + .3, high + 2.], [0, 1, 0], wound(t) - wound(0)), over=True):
        for k, on in enumerate(rim):
            w.beam(on, rim[(k + 1) % 10], (.5, .42), 'iron', .9)
            if k < 5:
                w.beam(on, rim[k + 5], .2, 'iron', .9, fine=k % 2 == 1)
    w.box((x, y, -1), (3.4, 3., 2.2), 'rubble')
