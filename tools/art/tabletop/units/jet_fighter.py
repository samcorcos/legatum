"""Build the Jet Fighter's pack, a North American F-86F Sabre. From the repository root: python3 tools/art/tabletop/units/jet_fighter.py

jet_fighter-parts.json holds the real aircraft's measures and where they come from; the build stops if the model is off by more
than 5%. Side views are read as (X, Y): thousandths of the length from the nose back, and up from the belly."""
import json
from pathlib import Path
import numpy as np
import jet_kit as kit
from jet_kit import Airframe, Patch, box, far, inside, lines, mix, noise, rgb, smooth
from jets import hollow, worn

PARTS = json.loads((Path(__file__).parent / "jet_fighter-parts.json").read_text())
U, NOSE, BELLY = 34.5, 17.25, 19.1  # The length in map units, and where the nose and the belly are.
K = U / 1000
at = lambda x, X, Y: np.stack(np.broadcast_arrays(np.asarray(x) * K, NOSE - np.asarray(X) * K, BELLY + np.asarray(Y) * K), -1)
BOXES = dict(body=(0, 0, 768, 256), wing=(0, 260, 620, 300), under=(0, 564, 620, 170), stab=(0, 738, 330, 150), fin=(334, 738, 330, 200),
             glass=(624, 260, 400, 220), pit=(624, 484, 60, 40), pipe=(688, 484, 60, 60), fence=(752, 484, 40, 40), fairing=(0, 892, 330, 60))
P = {k: Patch(*v) for k, v in BOXES.items()}

# The body, station by station: X at the top and at the belly, Y of the top and the belly, half width, how round.
BODY = np.array([
    (0, 19, 94, 34, 31, .75), (2, 17, 99, 28, 35, .7), (9, 22, 105, 22, 39, .6), (22, 32, 111, 16, 42, .5), (45, 46, 117, 12, 45.5, .35), (70, 70, 121, 9, 48.5, .22), (100, 100, 127, 6, 52, .1),
    (160, 160, 130, 1, 58, 0), (243, 243, 134, 0, 61.5, 0), (320, 320, 140, 2, 62, 0), (400, 400, 142, 3, 62, .05), (500, 500, 143, 5, 61, .15), (560, 560, 143, 8, 58.5, .3),
    (620, 620, 143, 19, 54, .45), (700, 700, 141, 33, 46.5, .65), (780, 780, 134, 47, 38.5, .85), (850, 850, 127, 60, 32, 1), (905, 905, 121.5, 70, 27, 1), (917, 917, 120, 72.5, 25.5, 1)])


def egg(f, plain):
    """A section at shares of the way round one side, crown to belly: flat sides and belly under a round back, or a circle."""
    a = np.array([(0, 1), (.2, .99), (.4, .955), (.58, .89), (.74, .8), (.86, .68), (.94, .52), (.985, .36), (1, .22), (.985, .12), (.92, .05), (.78, .012), (.6, 0), (0, 0)])
    run = np.r_[0, np.cumsum(np.hypot(*np.diff(a, axis=0).T))]
    box_ = np.stack([np.interp(f, run / run[-1], a[:, k]) for k in (0, 1)], -1)
    t = np.asarray(f) * np.pi
    return box_ * (1 - plain[..., None]) + np.stack([np.sin(t), .5 + .5 * np.cos(t)], -1) * plain[..., None]


def hull(s, f, rows=BODY):
    """The body's skin at a share of the way along its rows and of the way round: x, X and Y."""
    s = np.asarray(s, float) * (len(rows) - 1)
    r = [np.interp(s, np.arange(len(rows)), rows[:, k]) for k in range(6)]
    e = egg(f, r[5])
    return r[4] * e[..., 0], r[1] + (r[0] - r[1]) * e[..., 1], r[3] + (r[2] - r[3]) * e[..., 1]


def buried(p):
    X, Y, x = (NOSE - p[:, 1]) / K, (p[:, 2] - BELLY) / K, np.abs(p[:, 0]) / K
    top, low, wide = (np.interp(X, BODY[:, 0], BODY[:, k]) for k in (2, 3, 4))
    return (X > 40) & (X < 900) & (((x / wide) ** 4 + (np.abs(Y - (top + low) / 2) / ((top - low) / 2)) ** 4) < .9)


# Wing: across, its leading and trailing edges. 35 degrees of sweep at the quarter chord, 3 of dihedral.
SPAN = 494.4
lead, trail = lambda x: 245 + (x - 61) * .781, lambda x: 500 + (x - 61) * .492
SKIN = np.array([(0, 0), (.012, .3), (.05, .6), (.14, .88), (.3, 1), (.5, .86), (.75, .48), (1, .03)])


def wing(x, t, over):
    x, t = np.asarray(x, float), np.asarray(t, float)
    round_ = np.clip((x - 478) / (SPAN - 478), 0, 1)
    a, b = lead(x) + 34 * round_ ** 2.4, trail(x) - 5 * round_ ** 3
    thick = .052 * (b - a) * np.sqrt(np.maximum(1 - round_ ** 2, .0)) * (1.05 - .1 * x / SPAN)
    Y = 14 + (x - 61) * np.tan(np.radians(3)) + thick * np.interp(t, *SKIN.T) * (1 if over else -.75)
    return x, a + (b - a) * t, Y


def stab(x, t, over):
    x, t = np.asarray(x, float), np.asarray(t, float)
    round_ = np.clip((x - 188) / 15.5, 0, 1)
    a, b = 806 + (x - 36) * .80 + 13 * round_ ** 2.4, 919 + (x - 36) * .468 - 2 * round_
    thick = .05 * (b - a) * np.sqrt(np.maximum(1 - round_ ** 2, 0))
    return x, a + (b - a) * t, 131 + (x - 30) * np.tan(np.radians(10)) + thick * np.interp(t, *SKIN.T) * (1 if over else -1)


def fin(h, t):
    """Half its thickness, X and Y at a height and a share of the chord."""
    h, t = np.asarray(h, float), np.asarray(t, float)
    a = np.interp(h, [130, 157, 166, 176, 190, 300, 312, 318, 320.5], [700, 738, 756, 768, 780, 873, 884, 891, 903])
    b = np.interp(h, [130, 176, 312, 320.5], [905, 925, 968, 967])
    thick = np.interp(h, [130, 170, 310, 320.5], [5.5, 6.2, 3.2, .4])
    return thick * np.interp(t, *SKIN.T), a + (b - a) * t, h


# Glass: X, half width, height of the crown and of the sill.
DOME = np.array([(98, 13, 128, 124), (118, 23, 139, 124), (150, 31.5, 156, 125), (175, 36, 170, 126), (186, 37.5, 174, 126.5), (205, 38.5, 177, 127), (230, 39, 178, 128), (258, 38.5, 176.5, 130),
                 (290, 36, 171, 132), (318, 31, 163, 134), (345, 22, 153, 137), (366, 10, 144.5, 140), (374, 2, 141, 140)])


def dome(s, f):
    r = [np.interp(np.asarray(s) * (len(DOME) - 1), np.arange(len(DOME)), DOME[:, k]) for k in range(4)]
    a = (np.asarray(f) - .5) * np.pi
    # The windscreen has a flat pane before the pilot and flat ones beside it. The hood is round.
    n = np.interp(r[0], [98, 178, 190], [.86, .8, .9])
    return r[1] * np.sign(a) * np.abs(np.sin(a)) ** n, r[0], r[3] + (r[2] - r[3]) * np.cos(a) ** n


def jet_fighter(near):
    craft = Airframe(buried)

    def skin(name, patch, fun, s, f, out, sides=(1, -1), new=True, gloss=.42, crease=70):
        """A curved sheet from its own formula; the same shares find its paint."""
        s, f = np.meshgrid(s, f, indexing="ij")
        for side in sides:
            x, X, Y = fun(s, f)
            first = len(craft.p)
            craft.sheet(at(side * x, X, Y), patch.uv(s, f), out(side, s, f) if callable(out) else out, gloss, crease, new=new)
            craft.name(name, first)

    n = len(BODY) - 1
    s = np.arange(n + 1) / n if near else np.array([0, 2, 4, 6, 8, 11, 12, 13, 14, 15, 16, 18]) / n
    f = np.linspace(0, 1, 15) if near else np.array([0, .1, .2, .32, .46, .62, .76, 1])
    way = lambda side, s, f: np.stack([0 * s[:, 0], *at(0, *hull(s[:, 0], 0 * s[:, 0] + .5)[1:])[:, 1:].T], 1)
    for side in (1, -1):
        skin("body", P["body"], hull, s, f, way, (side,), side == 1, .45)
    # The mouth: one open duct under a jutting lip.
    loop = lambda s: np.concatenate([at(*hull(np.full(len(f) - 1, s), f[:-1])), at(*hull(np.full(len(f) - 1, s), f[:0:-1])) * (-1, 1, 1)])
    rim = loop(s[0])
    mid = rim.mean(0)
    lip = mid + (rim - mid) * .9 + (0, -.1, 0)
    ring_ = lambda q: np.vstack([q, q[:1]])
    if near:
        craft.sheet(np.stack([ring_(rim), ring_(lip)]), P["body"].uv(np.full((2, len(rim) + 1), .004), np.full((2, len(rim) + 1), .5)), (0, 1, 0), .4, 70)
        hollow(craft, lip, (0, -1, -.05), 5.5, P["pit"], .72)
    else:
        hollow(craft, rim, (0, -1, 0), 2.5, P["pit"], .78)
    # The pipe, and the cone of the turbine within it.
    end = loop(1.0)
    mid = end.mean(0)
    inner = mid + (end - mid) * .86
    if near:
        craft.sheet(np.stack([ring_(end), ring_(inner)]), P["pipe"].uv(np.full((2, len(end) + 1), .1), np.full((2, len(end) + 1), .5)), (0, -1, 0), .4, 70)
        hollow(craft, inner, (0, 1, .02), 3.2, P["pit"], .9, .1)
        a = np.linspace(0, 2 * np.pi, 9)
        cone = np.stack([np.stack([r * np.cos(a), 0 * a + mid[1] + y, mid[2] + r * np.sin(a)], -1) for r, y in ((.02, 1.0), (.3, 2.0), (.42, 3.3))])
        craft.sheet(cone, P["pipe"].uv(np.full((3, 9), .6), np.full((3, 9), .5)), (0, -1, 0), .3, 70, .5)
    else:
        hollow(craft, end, (0, 1, 0), 1.2, P["pit"], .8)
    # The long fairing under the fin, which runs out over the pipe.
    X = np.array([620, 680, 740, 800, 860, 917, 955, 978, 981] if near else [620, 740, 860, 955, 981])
    w, top, low = (np.interp(X, [620, 700, 760, 860, 917, 955, 978, 981], v) for v in ([8, 24, 28, 26, 21, 16, 11, 3], [143, 146, 149, 150, 147, 143, 140, 137], [120, 118, 116, 116, 122, 131, 134.5, 136]))
    a = np.linspace(0, 2 * np.pi, 13 if near else 7)
    q = at(w[:, None] * np.sin(a), X[:, None] + 0 * a, (top + low)[:, None] / 2 + (top - low)[:, None] / 2 * np.cos(a))
    q[:, -1] = q[:, 0]
    first = len(craft.p)
    craft.sheet(q, P["fairing"].uv((X[:, None] - 620) / 361 + 0 * a, (1 - np.cos(a)) / 2 + 0 * X[:, None]), at(0 * X, X, (top + low) / 2), .42, 70)
    craft.name("fairing", first)

    t = SKIN[:, 0] if near else np.array([0, .14, .5, 1])
    across = np.array([50, 72, 110, 170, 240, 310, 380, 440, 478, 487, 492, SPAN] if near else [50, 110, 240, 380, 478, 489, SPAN]) / SPAN
    for side in (1, -1):
        for over in (True, False):
            skin("wing", P["wing" if over else "under"], lambda s, f, o=over: wing(s * SPAN, f, o), across, t, (0, 0, 1 if over else -1), (side,), over, .42)
    across = np.array([20, 60, 120, 188, 195, 200, 203.5] if near else [20, 192, 203.5]) / 203.5
    t = SKIN[[0, 1, 2, 3, 5, 7], 0] if near else np.array([0, .3, 1])
    for side in (1, -1):
        for over in (True, False):
            skin("stab", P["stab"], lambda s, f, o=over: stab(s * 203.5, f, o), across, t, (0, 0, 1 if over else -1), (side,), over, .42)
    h = (np.array([130, 157, 166, 176, 190, 245, 300, 312, 318, 320.5] if near else [140, 176, 300, 320.5]) - 130) / 190.5
    for side in (1, -1):
        skin("fin", P["fin"], lambda s, f: fin(130 + 190.5 * s, f), h, t, (side, 0, 0), (side,), side == 1, .42)
    s = np.arange(len(DOME)) / (len(DOME) - 1) if near else np.array([0, 2, 4, 6, 8, 10, 12]) / 12
    f = np.linspace(0, 1, 15) if near else np.linspace(0, 1, 7)
    S, F = np.meshgrid(s, f, indexing="ij")
    x, X, Y = dome(S, F)
    pane = (np.abs(F - .5) < .4) * 1.
    pane[[0, -1]] = 0
    first = len(craft.p)
    craft.sheet(at(x, X, Y), P["glass"].uv(S, F), at(0 * X[:, 0], X[:, 0], 0 * X[:, 0] + 120), .4 + .55 * pane, 70)
    craft.name("canopy", first)
    # The small fence of the late "6-3" wing, at seven tenths of its span, wrapped round the leading edge.
    x = .7 * SPAN
    chord = trail(x) - lead(x)
    u = np.array([.07, .0, -.012, 0, .1, .26, .36])
    v = np.array([-7, -6, 0, 9, 15.5, 16, 7]) if near else np.array([-4, -4, 0, 9, 15.5, 16, 7])
    base = wing(x, .0, True)[2]
    for side in (1, -1):
        pts = at(side * np.full(7, x), lead(x) + u * chord, base + v)
        craft.plate(pts, (1, 0, 0), .11, .05, P["fence"], lambda q: (q[..., 1] * 0 + .5, q[..., 2] * 0 + .5))
    return craft


def paint(sheet):
    metal = rgb(168, 177, 185)
    tone = np.random.default_rng(86).random(4096)

    def plates(a, b, cuts, rows, seed, much=.09):
        """Bare metal: every sheet took the light a little differently from its neighbour."""
        k = np.searchsorted(cuts, a) * 37 + np.searchsorted(rows, b) * 11 + seed
        return 1 + much * (2 * tone[k % 4096] - 1)

    def bare(c, a, b, seed):
        c = worn(c, a / 30, b / 30, seed, .07)
        return c * (1 + .035 * (noise(a / 30, b / 30, .12, seed + 5) - .5))[..., None]

    for k, patch in P.items():
        s, f = patch.grid()
        c = np.broadcast_to(metal, (*s.shape, 3)).copy()
        if k == "pit":
            c = mix(rgb(92, 92, 92), rgb(8, 8, 10), smooth(s * 1.25))
        elif k == "pipe":
            c = np.broadcast_to(rgb(92, 86, 82), c.shape) * (1 - .45 * s[..., None])
        elif k == "fairing":
            X = 620 + 361 * s
            c = bare(c * 1.02, X, f * 60, 31)
            c = lines(c, X, f * 60, [[(q, -5), (q, 65)] for q in (700, 800, 880, 955)] + [[(700, 40), (955, 40)]], .6, .9)
            c = mix(c, rgb(120, 116, 114), .6 * smooth((X - 900) / 60) * smooth((f - .45) / .3))
        elif k == "fence":
            c = c * .93
        elif k == "body":
            x, X, Y = hull(s, f)
            c = c * (1.05 - .1 * smooth(f * 1.2))[..., None]
            c = c * plates(X, Y + 0 * X, [47, 100, 160, 243, 385, 552, 625, 720, 810, 880], [30, 62, 100, 119, 136], 3)[..., None]
            c = bare(c, X, f * 260, 3)
            flank, back, belly = (f > .2) & (f < .72), f < .3, f > .66
            c = lines(c, X, f * 260, [[(q, -9), (q, 299)] for q in (100, 160, 385, 552, 625, 720, 810, 880)], .62, .9)
            side_ = [[(47, 102), (155, 105), (243, 118)], [(243, 127), (552, 134)], [(47, 12), (47, 101)], [(240, 133), (268, 22)], [(552, 134), (552, 40)], [(385, 40), (385, 132)],
                     box(484, 91, 515, 112), box(191, 48, 217, 63), box(60, 40, 141, 108), box(268, 30, 385, 72), [(625, 60), (720, 66), (810, 84)]]
            c = np.where(flank[..., None], lines(c, X, Y, side_, .6, .8), c)
            # The air brake's door and its hinge.
            brake = [(628, 66), (642, 66), (642, 76), (716, 76), (716, 34), (645, 34), (645, 58), (628, 58), (628, 66)]
            c = np.where(flank[..., None], lines(c * np.where(inside(X, Y, brake), .93, 1)[..., None], X, Y, [brake], .45, 1.), c)
            # The steel plate round the guns, three ports to a side, each in its trough.
            blast = inside(X, Y, box(62, 42, 140, 106)[:-1]) & flank
            c = np.where(blast[..., None], c * rgb(222, 218, 212)[None, None] * 1.04, c)
            for gx, gy in ((112, 86), (88, 70), (91, 52)):
                oval = np.hypot((X - gx) / 22, (Y - gy) / 4.4)
                c = np.where(flank[..., None], mix(c, rgb(34, 34, 36), smooth((1.12 - oval) / .22)), c)
                hole = np.hypot((X - gx - 13) / 6, (Y - gy) / 3)
                c = np.where(flank[..., None], mix(c, rgb(6, 6, 8), smooth((1.1 - hole) / .3)), c)
                soot = smooth((gx - 8 - X) / 14) * smooth((X - 40) / 30) * smooth((7 - np.abs(Y - gy)) / 6)
                c = np.where(flank[..., None], mix(c, rgb(80, 78, 78), .45 * soot), c)
            # On its back: the filler caps and the hatch behind the hood. Underneath: the doors of the wheels.
            c = np.where(back[..., None], lines(c, X, x, [box(430, -9, 470, 16), box(580, -9, 604, 14), [(385, 34), (625, 30)]], .6, .8), c)
            doors = [box(58, -9, 150, 15), box(150, -9, 178, 15), box(372, 6, 520, 60), [(446, 6), (446, 60)], [(200, 30), (360, 30)], box(560, -9, 610, 22)]
            c = np.where(belly[..., None], lines(c, X, x, doors, .4, 1.1), c)
            rivets = (np.abs(np.modf(X / 5.2)[0] - .5) < .16) & (np.min([np.abs(f * 260 - q) for q in (58, 74, 140, 176)], 0) < .9)
            c = c * (1 - .16 * rivets)[..., None]
            # The radar's dark nose cap and lip, then the hot end: scorched, straw and blue.
            cap = np.maximum(smooth((31 - X) / 2), smooth((44 - X) / 2) * smooth((Y - 88) / 2))
            c = mix(c, worn(np.broadcast_to(rgb(66, 69, 73), c.shape), X / 30, Y / 30, 9, .1), cap)
            c = lines(c, X, Y, [[(44, 89), (44, 140)], [(32, 89), (44, 89)]], .6, .8)
            hot = smooth((X - 838) / 60)
            c = mix(c, worn(np.broadcast_to(rgb(118, 110, 104), c.shape), X / 30, f * 9, 12, .16), .8 * hot * (Y < 118))
            c = mix(c, rgb(112, 118, 136), .4 * smooth(1 - np.abs(X - 893) / 9) * (Y < 118))
            c = mix(c, rgb(70, 66, 64), .85 * smooth((X - 903) / 5) * (Y < 124))
        elif k in ("wing", "under"):
            x, X, Y = wing(s * SPAN, f, True)
            over = k == "wing"
            c = c * plates(s * SPAN, f, [118, 190, 245, 330, 405, 468], [.17, .42, .72] if over else [.2, .6], 200 if over else 400)[..., None] * (1 if over else .94)
            c = bare(c, X, x, 21)
            row = lambda q, a=62, b=478: [(m, lead(m) + (trail(m) - lead(m)) * q) for m in (a, b)]
            col = lambda m, a, b: [(m, lead(m) + (trail(m) - lead(m)) * q) for q in (a, b)]
            runs = [row(.13), row(.42), row(.68, 62, 230), row(.72, 245, 466), col(478, 0, 1), col(245, .66, 1), col(466, .72, 1), col(118, .13, .68), col(330, .13, .72), col(190, .13, .42), col(405, .13, .72)]
            if not over:
                runs = [row(.13), row(.7), col(478, 0, 1), col(245, .7, 1), col(300, .13, .7), box(64, 372, 178, 452), [(120, 372), (120, 452)]]
            c = lines(c, x, X, runs, .55, 1.0)
            # The gap at the flap and the aileron is dark, the leading edge rubbed bright.
            c = lines(c, x, X, [row(.68, 62, 243), row(.72, 247, 466)] if over else [], .55, 1.2)
            c = mix(c, rgb(204, 212, 219), .55 * smooth((.045 - f) / .03))
            c = mix(c, rgb(126, 132, 138), .4 * smooth((95 - x) / 16) * smooth((.8 - f) / .1) * over)  # where boots go
            cap = np.hypot(x - 205, X - lead(205) - 118)
            c = c * (1 - .4 * smooth(1.6 - np.abs(cap - 6)))[..., None]
            rivets = (np.abs(np.modf(x / 6)[0] - .5) < .16) & (np.min([np.abs(f - q) for q in (.115, .27, .435, .6)], 0) < .006)
            c = c * (1 - .15 * rivets)[..., None]
        elif k == "stab":
            x, X, Y = stab(s * 203.5, f, True)
            c = bare(c * plates(x, f, [70, 130, 188], [.2, .68], 77)[..., None], X, x, 33)
            row = lambda q, a=30, b=188: [(m, 806 + (m - 36) * .8 + (113 - (m - 36) * .332) * q) for m in (a, b)]
            c = lines(c, x, X, [row(.2), row(.68), [(188, 800), (188, 1000)], [(110, row(.68)[0][1] + 40), (110, 990)]], .5, 1.)
            c = mix(c, rgb(204, 212, 219), .5 * smooth((.05 - f) / .03))
        elif k == "fin":
            _, X, Y = fin(130 + 190.5 * s, f)
            c = bare(c * plates(Y, f, [180, 235, 303], [.24, .62], 55)[..., None], X, Y, 35)
            row = lambda q: [tuple(fin(h, q)[1:]) for h in (165, 303)]
            c = lines(c, X, Y, [row(.24), row(.64), [(800, 303), (990, 303)], [(790, 232), (905, 232)], [(912, 200), (944, 200), (962, 262), (936, 262), (912, 200)]], .5, 1.)
            c = mix(c, rgb(204, 212, 219), .5 * smooth((.05 - f) / .03))
            c = np.where((Y > 304)[..., None], c * .8, c)
        else:
            x, X, Y = dome(s, f)
            b = np.abs(f - .5) * 2
            # Dark glass, sky in its crown, and what sits under it.
            c = mix(rgb(52, 68, 80), rgb(134, 160, 173), smooth(1.05 - b) ** 1.5)
            pit = smooth((.74 - b) / .1) * smooth((X - 176) / 5) * smooth((300 - X) / 8)
            c = mix(c, rgb(30, 36, 42), .72 * pit)
            c = mix(c, rgb(26, 27, 29), .9 * smooth((.5 - b) / .07) * smooth((X - 150) / 4) * smooth((190 - X) / 4))  # the gun sight and the dials' hood
            seat = smooth((.4 - b) / .06) * smooth((X - 236) / 4) * smooth((268 - X) / 4)
            c = mix(c, rgb(84, 82, 66), .85 * seat)
            head = np.hypot((X - 246) / 17, b / .3)
            c = mix(c, rgb(206, 203, 192), .92 * smooth((1.08 - head) / .16))  # the pilot's helmet
            c = mix(c, rgb(34, 36, 40), .92 * smooth((1 - np.hypot((X - 231) / 4, b / .24)) / .2))  # his visor
            c = mix(c, rgb(52, 56, 58), .8 * smooth((.36 - b) / .06) * smooth((X - 268) / 4) * smooth((312 - X) / 6))
            gleam = np.exp(-(((f - .33 - .0002 * (X - 230)) / .028) ** 2)) * smooth((X - 192) / 14) * smooth((330 - X) / 40)
            c = mix(c, rgb(236, 243, 246), .8 * gleam)
            c = mix(c, rgb(226, 236, 241), .45 * np.exp(-(((b - .34) / .05) ** 2)) * smooth((172 - X) / 5) * smooth((X - 122) / 8) * (f < .5))
            # The frame: the arch between windscreen and hood, two posts beside the flat pane, the sill and the hood's metal tail.
            bar = np.minimum.reduce([np.abs(X - 180) / 1.25, np.where(X < 180, np.abs(b - .47) * 48, 99), np.abs(X - 111) / 1.6])
            c = mix(c, rgb(150, 158, 165), smooth(2.6 - bar / 1.2))
            c = c * (1 - .5 * smooth(1.6 - np.abs(X - 184) / .7))[..., None]
            rim = np.maximum.reduce([smooth((b - np.interp(X, [100, 180, 300, 350], [.86, .84, .8, .5])) / .03), smooth((111 - X) / 2), smooth((X - 334) / 3)])
            c = mix(c, metal * .96, rim)
            c = c * (1 - .45 * smooth(1.5 - np.abs(rim - .5) / .3))[..., None]
        patch.draw(sheet, c)


# Shares of the clip, then across, along and up in map units, and nose up, right wing down and nose right in degrees. It pulls up a
# little, rolls over into its run, fires with level wings, then hauls round in a hard turn and settles.
STRIKE = [(0, 0, 0, 0, 0, 0, 0), (.1, 0, -1.6, .5, 7, -14, 0), (.24, .3, .6, .4, -9, 46, 3), (.35, 0, 3.2, -.2, -17, 3, 0), (.4, 0, 2.5, -.2, -15, 0, 0), (.56, -.5, 1.8, .7, 15, -56, -9),
          (.72, -.2, .4, .3, 8, -34, -5), (.87, 0, -.2, 0, -2, 7, 0), (1, 0, 0, 0, 0, 0, 0)]
FALL = [(0, 0, 0, 0, 0, 0, 0), (.12, -.3, -.8, .6, 9, -13, -3), (.34, .8, 2.4, -.5, -9, 36, 6), (.62, 2.2, 4.2, -9.5, -31, 58, 17), (.8, 2.8, 4.6, -19, -13, 24, 24), (.88, 2.9, 4.7, -17.4, -7, 13, 26), (1, 3, 4.8, -20, -5, 17, 27)]
MARCH = [(0, 0, .9, 0, -4, 0, 0), (.25, .4, .9, .2, -4, 11, 0), (.5, 0, .9, 0, -4, 0, 0), (.75, -.4, .9, .2, -4, -11, 0), (1, 0, .9, 0, -4, 0, 0)]
CLIPS = {"strike": (STRIKE, {"count": 36, "hit": .35, "seconds": 1.0}), "fall": (FALL, {"count": 30, "seconds": .7}), "march": (MARCH, {"count": 24, "loop": True, "seconds": 1.6, "stride": 124.7})}

if __name__ == "__main__":
    kit.main("jet-fighter", jet_fighter, paint, rgb(168, 177, 185), CLIPS, PARTS, U, NOSE)
