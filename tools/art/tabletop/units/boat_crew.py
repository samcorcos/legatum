"""The five who work the transport boat of boat.py: four at an oar each and one at the tiller, and all their movement.

Everything is a number here, in metres until `K` makes map units of them. x across, y to the bow, z up. Whoever rows sits with his face
to the stern, across the boat from his own rowlock, as one does with a single oar. The oars lead and the arms follow: a hand is always
on the loom, and the elbow is worked out from it."""
import math

import numpy as np

K = 6.4  # map units to a metre
SEAT, SIDES = 6.05, (1, -1, 1, -1)  # the height of a thwart, and the side of the boat on which each oar lies, from the stern
UPPER, FORE = .30 * K, .335 * K  # from shoulder to elbow, and on to the middle of the fist
INBOARD, OUTBOARD = 7.2, 13.8
GRIPS = (6.75, 5.1)  # how far in from the rowlock the hands are: the outer end first
ROW = ("torso", "head", "upper.far", "fore.far", "upper.near", "fore.near", "oar")
COX = ("torso", "upper", "fore")
FIRST = 2
BONES = FIRST + 4 * len(ROW) + len(COX)


def bone(man, part):
    return FIRST + man * len(ROW) + (ROW.index(part) if man < 4 else COX.index(part))


def unit(v):
    return v / np.linalg.norm(v, axis=-1, keepdims=True)


def turn(axis, degrees):
    a = math.radians(degrees)
    c, s = math.cos(a), math.sin(a)
    i, j = {"x": (1, 2), "y": (2, 0), "z": (0, 1)}[axis]
    m = np.eye(3)
    m[i, i] = m[j, j] = c
    m[i, j], m[j, i] = -s, s
    return m


def ease(x, a, b):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def about(m, joint, to=None):
    to = joint if to is None else to
    return np.c_[m, to - m @ joint]


def frame(way, pole):
    x = unit(way)
    y = unit(pole - x * (pole @ x))
    return np.stack([x, y, np.cross(x, y)], 1)


def elbow(shoulder, hand, pole):
    """Where the elbow is, and the hand if the arm is long enough."""
    d = hand - shoulder
    far = np.linalg.norm(d)
    most = .995 * (UPPER + FORE)
    if far > most:
        hand, far = shoulder + d * most / far, most
    x = d / np.linalg.norm(d)
    a = (UPPER ** 2 - FORE ** 2 + far ** 2) / 2 / far
    return shoulder + x * a + unit(pole - x * (pole @ x)) * math.sqrt(max(UPPER ** 2 - a * a, 0)), hand


class Rower:
    """`y` is the middle of his thwart, `lock` his rowlock."""

    def __init__(self, k, y, lock):
        self.k, self.side, self.lock = k, SIDES[k], np.asarray(lock, float)
        # His hands are a little either side of his middle.
        self.hips = np.array([self.lock[0] - self.side * sum(GRIPS) / 2 * .97, y, SEAT + .10 * K])
        self.rest = self.pose(0., 8., 8.)

    def shoulders(self, lean, twist=0.):
        """The turn of his trunk, and his far and near shoulder. A positive lean is towards the stern, which is his front."""
        m = turn("z", twist) @ turn("x", lean)
        out = [self.hips + m @ np.array([-self.side * k * .185 * K, 0, .47 * K]) for k in (1, -1)]
        return m, out

    def oar(self, sweep, dip):
        """Its turn about the rowlock: `sweep` takes the blade to the bow, `dip` down."""
        return turn("z", self.side * sweep) @ turn("y", self.side * dip)

    def pose(self, sweep, dip, lean, off=0., look=0., brace=None):
        """Places of all his joints. `off` takes his hands from the oar to where he braces himself."""
        m, tops = self.shoulders(lean, self.side * sweep * .25)
        o = self.oar(sweep, dip)
        hands, elbows = [], []
        for top, grip in zip(tops, GRIPS):
            hand = self.lock + o @ np.array([-self.side * grip, 0, .03 * K])
            if off:
                away = self.hips + np.array([np.sign(top[0] - self.hips[0]) * 1.5, -2.4, .1])
                hand = hand + (away - hand) * off
            out = np.array([np.sign(top[0] - self.hips[0]) * .75, .55, -1.])
            e, hand = elbow(top, hand, out)
            hands.append(hand), elbows.append(e)
        return dict(trunk=m, tops=tops, elbows=elbows, hands=hands, oar=o, look=look)

    def bones(self, new):
        old, out = self.rest, {}
        trunk = new["trunk"] @ old["trunk"].T
        out["torso"] = about(trunk, self.hips)
        neck = self.hips + old["trunk"] @ np.array([0, 0, .53 * K])
        # He keeps his head up as he bends.
        level = turn("z", new["look"]) @ (np.eye(3) * .6 + trunk * .4)
        u, _, v = np.linalg.svd(level)
        out["head"] = about(u @ v, neck, trunk @ (neck - self.hips) + self.hips)
        for i, name in enumerate(("far", "near")):
            for part, a, b in (("upper", "tops", "elbows"), ("fore", "elbows", "hands")):
                was, now = old[b][i] - old[a][i], new[b][i] - new[a][i]
                hinge = [np.cross(p["elbows"][i] - p["tops"][i], p["hands"][i] - p["elbows"][i]) for p in (old, new)]
                out[f"{part}.{name}"] = about(frame(now, hinge[1]) @ frame(was, hinge[0]).T, old[a][i], new[a][i])
        out["oar"] = about(new["oar"] @ old["oar"].T, self.lock)
        return np.stack([out[p] for p in ROW])


class Coxswain:
    """He sits aft and faces the bow. His right hand is on the tiller all the time; the left points the way."""

    def __init__(self, hips, tiller):
        self.hips, self.tiller = np.asarray(hips, float), np.asarray(tiller, float)
        self.top = self.hips + [-.185 * K, 0, .47 * K]
        self.right = self.hips + [.185 * K, 0, .47 * K]
        self.knee = self.hips + [-.9, 2.3, .55]
        self.pole = np.array([-.8, -.6, -.8])
        self.bend = elbow(self.top, self.knee, self.pole)
        self.helm = elbow(self.right, self.tiller, np.array([.9, .1, -.9]))

    def bones(self, lean=0., point=0., twist=0.):
        m = turn("z", twist) @ turn("x", -lean)
        top = self.hips + m @ (self.top - self.hips)
        knee = self.knee + (top + np.array([-.7, 3.75, .5]) - self.knee) * point + np.array([0, 0, 1.2]) * math.sin(point * math.pi)
        e, hand = elbow(top, knee, self.pole)
        was, now = [np.cross(b - a, c - b) for a, b, c in ((self.top, *self.bend), (top, e, hand))]
        upper = about(frame(e - top, now) @ frame(self.bend[0] - self.top, was).T, self.top, top)
        fore = about(frame(hand - e, now) @ frame(self.bend[1] - self.bend[0], was).T, self.bend[0], e)
        return np.stack([about(m, self.hips), upper, fore])


def stroke(t):
    """Sweep, dip and lean at a share of a stroke: the catch at 0, the blade in the water until .42, and the way back."""
    t = t % 1
    if t < .42:
        k = t / .42
        go = ease(k, -.12, 1.08)
    else:
        go = 1 - ease((t - .42) / .58, .04, 1.)
    sweep = 25 - 37 * go
    wet = ease(t, 0., .05) * (1 - ease(t, .38, .45)) + ease(t, .97, 1.)
    dip = 10.5 + 6.5 * min(wet, 1.)
    # The back swings first, then the arms come in.
    lean = 30 - 42 * (ease(t / .42, .0, .9) if t < .42 else 1 - ease((t - .42) / .58, .12, .95))
    return sweep, dip, lean


def rows(men, cox, hull, count):
    """All poses: the rest, the march, the strike, the fall and the standing clip. `hull` gives the boat's own poses in the strike and fall."""
    wave = lambda t, k: math.sin(2 * math.pi * (t + k))  # noqa: E731
    out = []

    def add(boat, crew, helm):
        whole = lambda m: np.concatenate([boat[:, :3] @ m[:, :3], boat[:, :3] @ m[:, 3:] + boat[:, 3:]], 1)  # noqa: E731
        out.append(np.stack([np.eye(3, 4), boat] + [whole(m) for m in (*(b for c in crew for b in c), *helm)]))

    def at_rest(man, **more):
        return man.bones(man.pose(**{**dict(sweep=0., dip=8., lean=8.), **more}))

    still = np.eye(3, 4)
    add(still, [at_rest(m) for m in men], cox.bones())
    n = count["march"]
    for i in range(n):
        # Two strokes to a round, one to each hex. A round begins a little before the catch, where the renderer takes it up.
        t = 2 * i / n
        surge = np.c_[turn("x", .7 * wave(t, .1)), [0, .3 * wave(t, -.3), .06 * wave(t, .2)]]
        crew = []
        for m in men:
            s, d, le = stroke(t - .12 - .012 * m.k)
            crew.append(at_rest(m, sweep=s, dip=d, lean=le))
        add(surge, crew, cox.bones(lean=4 + 5 * wave(t, -.2)))
    n = len(hull["strike"])
    for i in range(n):
        t = i / (n - 1)
        # They hold water with the blades; he points at the mark, and all give with the blow.
        hold = ease(t, 0, .2) * (1 - ease(t, .7, 1))
        blow = ease(t, .33, .42) * (1 - ease(t, .45, .85))
        crew = [at_rest(m, sweep=-4 * hold + 5 * blow, dip=8 + 8 * hold, lean=8 - 9 * hold + 20 * blow, look=m.side * 24 * hold) for m in men]
        add(hull["strike"][i], crew, cox.bones(lean=9 * hold - 15 * blow, point=ease(t, .04, .27) * (1 - ease(t, .62, .95)), twist=8 * hold))
    n = len(hull["fall"])
    for i in range(n):
        t = i / (n - 1)
        go = ease(t, 0, .55)
        crew = []
        for m in men:
            # The boat goes over to x. The oars swing in along her side, and each man is thrown his own way.
            low = 1 if m.side > 0 else -1
            crew.append(at_rest(m, sweep=-78 * go, dip=8 - (10 if low > 0 else 4) * go, lean=8 + (22 + 9 * (m.k % 3)) * go, off=ease(t, .02, .25), look=30 * go * low))
        add(hull["fall"][i], crew, cox.bones(lean=26 * go, point=.8 * ease(t, .05, .4), twist=-18 * go))
    n = count["idle"]
    for i in range(n):
        t = i / n
        crew = []
        for m in men:
            lag = .17 * m.k
            glance = max(wave(t, lag + .4), 0) ** 3 * m.side * -28
            crew.append(at_rest(m, sweep=1.4 * wave(t, lag), dip=8 + .7 * wave(2 * t, lag), lean=8 + 2.2 * wave(2 * t, lag + .2), look=glance))
        add(still, crew, cox.bones(lean=1.8 * wave(2 * t, .3), twist=9 * wave(t, .1)))
    # Row zero to the last bit; the rest in steps that move no corner by 0.02, so that the file packs small.
    steps = np.array([4096, 4096, 4096, 256.])
    poses = np.round(np.stack(out) * steps) / steps + 0.
    poses[0] = np.eye(3, 4)
    return poses


# ---------------------------------------------------------------- their shapes
# Heights from between the hips, half widths, half depths and how far ahead of the hips, in metres.
TRUNK = np.array([(-.10, .150, .115, .0), (-.02, .172, .125, .0), (.10, .152, .108, .005), (.24, .168, .115, .01), (.36, .190, .122, .01),
                  (.45, .185, .105, .0), (.50, .120, .080, -.005), (.535, .062, .060, -.005)])
# From the shoulder: the share of the upper arm (to 1) and of the forearm (to 2), and the half thickness.
ARM = np.array([(-.10, .052), (.05, .072), (.35, .068), (.75, .062), (1.0, .058), (1.18, .060), (1.22, .040), (1.6, .036), (1.88, .029), (1.93, .040), (2.06, .043),
                (2.12, .024)])
# A head from the neck up: height over the chin, half width, how far ahead and behind of the ear.
HEAD = np.array([(-.12, .058, .048, .066), (-.03, .056, .052, .068), (.0, .046, .096, .060), (.036, .062, .106, .076), (.072, .069, .108, .092),
                 (.112, .073, .098, .100), (.142, .076, .106, .104), (.182, .072, .094, .100), (.215, .050, .062, .074), (.236, .004, .004, .004)])


def crew(b, level, men, cox, rolled, box):
    """Add them to a shape of the boat, at one of three levels of detail."""
    trunk = [(0, 1, 2, 3, 4, 5, 6, 7), (0, 2, 4, 5, 7), (0, 4, 6)][level]
    arm = [(0, 1, 2, 3, 4, 5, 6, 8, 9, 10, 11), (1, 3, 5, 6, 9, 11), (1, 4, 10)][level]
    head = [range(len(HEAD)), (0, 2, 4, 6, 9), (0, 2, 6, 9)][level]
    round_, slim, face = [(9, 6, 10), (6, 4, 7), (5, 3, 5)][level]

    def tube(line, wide, deep, sides, pic, v, hold, up, start=0., gloss=12, out=None, shape=None):
        q = rolled(line, np.c_[wide, deep], sides, up=up, start=start)
        if shape is not None:
            q = shape(q)
        uv = np.stack(np.broadcast_arrays(np.linspace(0, 1, sides + 1), np.asarray(v, float)[:, None]), -1)
        b.grid(q, uv, pic, ("from", np.mean(line, 0) if out is None else out), wrap=True, gloss=gloss, hold=hold)

    def skull(man, m, foot, way, look, tone, hat):
        """`way` is the turn that takes ahead, which is y, to where he looks."""
        a = np.linspace(0, 2 * math.pi, face + 1) - math.pi / 2
        rings = HEAD[list(head)] * 1.1 * K
        x, y = rings[:, 1:2] * np.cos(a), np.where(np.sin(a) > 0, rings[:, 2:3], rings[:, 3:4]) * np.sin(a)
        if level < 2:
            nose = np.exp(-((HEAD[list(head), 0] - .066) / .018) ** 2)[:, None] * np.maximum(np.sin(a), 0) ** 24
            y = y + nose * .030 * K
        q = np.stack([x, y, rings[:, :1] + 0 * a], -1) @ way.T @ m.T + foot
        uv = np.stack(np.broadcast_arrays((a + math.pi / 2) / 2 / math.pi, 1 - (HEAD[list(head), 0:1] + .12) / .356), -1)
        b.grid(q, uv, box["head"][tone], ("from", q.mean((0, 1))), wrap=True, gloss=30, hold=look)
        if hat is None:
            return
        rows_ = {"cap": [(.135, .086, .122), (.16, .090, .124), (.205, .078, .105), (.245, .042, .055), (.262, .003, .003)],
                 "straw": [(.142, .175, .205), (.150, .088, .118), (.215, .080, .105), (.235, .070, .092), (.240, .003, .003)]}[hat]
        r = np.array(rows_)[[slice(None), [0, 2, 4] if hat == "cap" else [0, 1, 3, 4], [0, 2, 4] if hat == "cap" else [0, 1, 4]][level]] * 1.1 * K
        q = np.stack([r[:, 1:2] * np.cos(a), r[:, 2:3] * np.sin(a) - .004 * K, r[:, :1] + 0 * a], -1) @ way.T @ m.T + foot
        half = 0. if hat == "cap" else .52
        uv = np.stack(np.broadcast_arrays((a + math.pi / 2) / 2 / math.pi, half + .46 * np.linspace(0, 1, len(r))[:, None]), -1)
        b.grid(q, uv, box["hat"], ("from", q.mean((0, 1)) - [0, 0, .3]), wrap=True, gloss=14, hold=look)

    def body(man, m, hips, ahead, tone, holds):
        """`ahead` is 1 for one who faces the bow."""
        r = TRUNK[list(trunk)] * K
        line = hips + np.c_[0 * r[:, 0], ahead * r[:, 3], r[:, 0]] @ m.T
        low = lambda p: np.clip((p[:, 2] - hips[2] + .06 * K) / (.12 * K), 0, 1)  # noqa: E731
        tube(line, r[:, 1], r[:, 2], round_, box["shirt"][tone], 1 - (TRUNK[list(trunk), 0] + .1) / .64,
             lambda p: mixed((1, 1 - low(p)), (holds["torso"], low(p))), up=(0, ahead, 0), start=-math.pi / 2)

    def reach(man, joints, tone, holds, skip=0):
        """An arm by its three joints."""
        s, e, w = joints
        t = ARM[list(arm)]
        line = np.where(t[:, :1] < 1, s + (e - s) * t[:, :1], e + (w - e) * (t[:, :1] - 1))
        up = np.cross(e - s, w - e)

        def hold(p):
            a, c = unit(e - s), unit(w - e)
            fore = np.clip(((p - e) @ unit(a + c)) / (.10 * K) + .5, 0, 1)
            inner = np.clip(.5 - ((p - s) @ a) / (.10 * K), 0, 1) * (1 - fore) * .8
            return mixed((holds["torso"], inner), (holds["upper"], (1 - inner) * (1 - fore)), (holds["fore"], fore))

        tube(line, t[:, 1] * K, t[:, 1] * K, slim, box["arm"][tone], t[:, 0] / 2.12 * .95 + .04, hold, up=up)

    def legs(hips, ahead, feet):
        t = [range(5), (0, 2, 4), (0, 2, 4)][level]
        for x in (-1, 1):
            hip, knee, ankle = hips + [x * .085 * K, 0, -.02 * K], hips + [x * .13 * K, ahead * .40 * K, .02 * K], np.array([hips[0] + x * .12 * K, hips[1] + ahead * feet, 4.15])
            line = np.array([hip, (hip + knee) / 2, knee, (knee + ankle) / 2, ankle])[list(t)]
            thick = np.array([.085, .078, .062, .056, .042])[list(t)] * K
            tube(line, thick, thick, slim, box["leg"], np.linspace(0, 1, len(t)), 1, up=(1, 0, .01))
            if level < 1:
                toe = np.array([ankle + [0, -ahead * .3, .05], ankle + [0, ahead * .75, 0], ankle + [0, ahead * 1.25, -.05]])
                tube(toe, [.27, .30, .14], [.24, .18, .1], 4, box["leg"], [.9, .95, 1.], 1, up=(0, 0, 1))

    def mixed(*parts):
        return parts

    hats, faces = ("cap", None, None, "cap"), (0, 1, 1, 0)
    for m in men:
        p, own = m.rest, lambda part: bone(m.k, part)  # noqa: B023
        body(m.k, p["trunk"], m.hips, -1, m.k % 2, dict(torso=own("torso")))
        skull(m.k, p["trunk"] * .4 + np.eye(3) * .6, m.hips + p["trunk"] @ np.array([0, .005, .555]) * K, turn("z", 180), own("head"), faces[m.k], hats[m.k])
        for i, name in enumerate(("far", "near")):
            reach(m.k, (p["tops"][i], p["elbows"][i], p["hands"][i]), m.k % 2, dict(torso=own("torso"), upper=own("upper." + name), fore=own("fore." + name)))
        legs(m.hips, -1, .62 * K)
        # His oar: the handle, the loom, and a blade on its edge.
        k = np.array([[0, .03, .19, .205, .34, .60, .74, .80, .97, 1.], [0, .2, .74, .82, 1.], [0, .3, .78, 1.]][level])
        far = -INBOARD - .15 + (INBOARD + OUTBOARD + .15) * k
        line = m.lock + (np.c_[m.side * far, 0 * far, 0 * far + .03 * K]) @ p["oar"].T
        thick = np.interp(k, [0, .19, .205, .34, .60, .74, .80, .97, 1], [.15, .16, .25, .27, .21, .17, .09, .07, .05])
        tall = np.interp(k, [0, .19, .205, .34, .60, .74, .80, .97, 1], [.15, .16, .25, .27, .21, .20, .50, .56, .48])
        q = rolled(line, np.c_[thick, tall], [6, 4, 3][level], up=(0, 0, 1))
        b.grid(q, np.stack(np.broadcast_arrays(k[:, None], np.linspace(0, 1, q.shape[1])), -1), box["oar"], ("from", line[1:-1].mean(0)), wrap=True, hold=own("oar"))
    own = lambda part: bone(4, part)  # noqa: E731
    body(4, np.eye(3), cox.hips, 1, 2, dict(torso=own("torso")))
    skull(4, np.eye(3), cox.hips + np.array([0, -.005, .555]) * K, np.eye(3), own("torso"), 0, "straw")
    reach(4, (cox.top, *cox.bend), 2, dict(torso=own("torso"), upper=own("upper"), fore=own("fore")))
    # The hand on the tiller stays there: that forearm belongs to the boat, the upper arm to both.
    reach(4, (cox.right, *cox.helm), 2, dict(torso=own("torso"), upper=1, fore=1))
    legs(cox.hips, 1, .52 * K)
