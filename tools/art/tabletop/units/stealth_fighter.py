"""Build the Stealth Fighter's pack, a Lockheed Martin F-22A Raptor. From the repository root: python3 tools/art/tabletop/units/stealth_fighter.py

stealth_fighter-parts.json holds the real aircraft's measures and where they come from; the build stops if the model is off by
more than 5%. Places are read as thousandths of the length: X from the nose back, Y up from the belly, x out from the middle."""
import json
from pathlib import Path
import numpy as np
import jet_kit as kit
from jet_kit import Airframe, Patch, box, far, inside, lines, mix, noise, rgb, smooth
from jets import hollow, worn

PARTS = json.loads((Path(__file__).parent / "stealth_fighter-parts.json").read_text())
U, NOSE, BELLY = 36.4, 18.55, 20.5
K = U / 1000
at = lambda x, X, Y: np.stack(np.broadcast_arrays(np.asarray(x) * K, NOSE - np.asarray(X) * K, BELLY + np.asarray(Y) * K), -1)
back = lambda p: (np.abs(p[..., 0]) / K, (NOSE - p[..., 1]) / K, (p[..., 2] - BELLY) / K)
BOXES = dict(top=(0, 0, 764, 366), under=(0, 370, 764, 366), side=(0, 740, 500, 100), fin=(504, 740, 264, 180), glass=(768, 260, 256, 150),
             pit=(768, 414, 60, 40), lip=(832, 414, 40, 40), nozzle=(768, 460, 200, 120))
P = {k: Patch(*v) for k, v in BOXES.items()}
WIDE = 366.0  # Thousandths across the plan's two windows.
plan = lambda k: lambda p: P[k].uv(back(p)[1] / 1000, back(p)[0] / WIDE)
side_ = lambda p: P["side"].uv(back(p)[1] / 1000, back(p)[2] / 130)

# The upper skin: X, then x and Y of the back's middle, shoulder, slope and chine. The nose's lower skin: its keel and lower edge.
OVER = np.array([
    (0, 0, 39, 0, 39, 0, 39, 0, 39), (30, 0, 51, 3, 50, 7, 45, 9.5, 41), (66, 0, 60, 7, 58, 14, 50, 18, 43), (105, 0, 68, 11, 65, 20, 55, 25, 46), (143, 0, 74, 15, 71, 24, 60, 29.5, 48.5),
    (190, 0, 80, 19, 76, 28, 65, 34, 52), (235, 0, 86, 23, 81, 32, 70, 38.5, 55), (262, 0, 90, 26, 86, 38, 74, 50, 57.5), (302, 0, 97, 30, 91, 57, 74.5, 100, 57.8), (350, 0, 95, 32, 90, 64, 76, 107, 58),
    (400, 0, 93, 34, 88.5, 70, 75, 114, 58.5), (450, 0, 92, 37, 88, 74, 75, 117, 59), (520, 0, 91, 41, 87, 78, 74, 116, 59.5), (600, 0, 90, 46, 85.5, 80, 74, 112, 60), (700, 0, 88, 50, 83, 78, 74, 102, 60.5),
    (765, 0, 82, 52, 78.5, 74, 71, 92, 60.5), (822, 0, 75, 54, 73.5, 68, 69.5, 78, 60)])
UNDER = np.array([(0, 0, 39, 0, 39), (30, 6, 34, 0, 32), (66, 12, 28, 0, 25), (105, 17, 21, 0, 17.5), (143, 21, 14, 0, 11), (190, 25, 8, 0, 6), (235, 27, 5, 0, 3), (302, 26, 2, 0, 1), (420, 24, 1, 0, 0)])
# Behind the mouths: X at the chine, then the lower edge and the inner edge (x, X, Y), and the keel's Y.
DUCT = np.array([(302, 70, 327, 8, 25, 290, 3, 3), (350, 74, 352, 3, 22, 340, 1, 1), (450, 80, 450, 0, 20, 450, 0, 0), (600, 78, 600, 0, 20, 600, 0, 0), (700, 74, 700, 9, 20, 700, 8, 8), (765, 72, 765, 19, 20, 765, 18, 18), (822, 71, 822, 29, 20, 822, 28, 28)])


def buried(p):
    x, X, Y = back(p)
    top, wide, low = np.interp(X, OVER[:, 0], OVER[:, 2]), np.interp(X, OVER[:, 0], OVER[:, 5]), np.interp(X, [0, 235, 600, 822], [39, 3, 0, 28])
    return (X > 330) & (X < 820) & (x < wide - 4) & (Y > low + 3) & (Y < top - 4)


TIP = 358.4
DOME = np.array([(137, 2, 74, 72), (150, 9, 83, 72), (172, 16, 96, 73), (200, 22, 109, 75), (228, 25.5, 117, 78), (248, 26, 119, 80), (268, 24.5, 117, 83), (290, 20, 110, 88), (308, 11, 101, 92), (320, 3, 96, 94)])


def dome(s, f):
    r = [np.interp(np.asarray(s) * (len(DOME) - 1), np.arange(len(DOME)), DOME[:, k]) for k in range(4)]
    a = (np.asarray(f) - .5) * np.pi
    return r[1] * np.sin(a), r[0], r[3] + (r[2] - r[3]) * np.sign(np.cos(a)) * np.abs(np.cos(a)) ** .85


def stealth_fighter(near):
    craft = Airframe(buried)
    ring_ = lambda q: np.vstack([q, q[:1]])

    def add(name, *a, **k):
        first = len(craft.p)
        craft.sheet(*a, **k)
        craft.name(name, first)

    over = OVER if near else OVER[[0, 2, 4, 6, 7, 8, 10, 13, 14, 16]]
    under = UNDER if near else UNDER[[0, 2, 4, 6, 8]]
    duct = DUCT if near else DUCT[[0, 1, 3, 4, 6]]
    for side in (1, -1):
        X, h = over[:, 0], over[:, 1:].reshape(-1, 4, 2)
        q = at(side * h[..., 0], X[:, None], h[..., 1])
        add("body", q, plan("top")(q), at(0 * X, X, h[:, 3, 1] - 12), .34, 24, new=side == 1)
        chine = np.stack([np.interp(under[:, 0], [*OVER[:7, 0], 302, 420], [*OVER[:7, k], *v]) for k, v in ((7, (42, 40)), (8, (56, 56)))], -1)
        h = np.stack([chine, under[:, 1:3], under[:, 3:5]], 1)
        q = at(side * h[..., 0], under[:, :1], h[..., 1])
        add("body", q, plan("under")(q), at(0 * under[:, 0], under[:, 0], h[:, 0, 1]), .3, 24, new=False)
        d = duct
        c = np.stack([np.interp(d[:, 0], OVER[:, 0], OVER[:, k]) for k in (7, 8)], -1)
        q = np.stack([at(side * c[:, 0], d[:, 0], c[:, 1]), at(side * d[:, 1], d[:, 2], d[:, 3]), at(side * d[:, 4], d[:, 5], d[:, 6]), at(0 * d[:, 0], d[:, 5], d[:, 7])], 1)
        add("body", q[:, :2], side_(q[:, :2]), at(0 * d[:, 0], d[:, 0], 0 * d[:, 0] + 50), .32, 24)
        add("body", q[:, 1:], plan("under")(q[:, 1:]), at(0 * d[:, 0], d[:, 0], 0 * d[:, 0] + 50), .3, 24, new=False)
        # The mouth is a slanted diamond, raked both ways, clear of the nose.
        rim = at(side * np.array([43., 100, 70, 25]), [262, 302, 327, 290], [57.5, 57.8, 8, 3])
        inner = rim + (rim.mean(0) - rim) * np.array([.09] * 4)[:, None]
        add("mouth", np.stack([ring_(rim), ring_(inner)]), P["lip"].uv(np.full((2, 5), .5), np.full((2, 5), .5)), (0, 1, 0), .35, 30)
        hollow(craft, inner, (-.05 * side, -1, .03), 6 if near else 2, P["pit"], .8)
        # The gap that keeps the slow air of the nose out of the duct.
        q = at(side * np.array([[43., 25], [24, 22]]), np.array([[262, 290], [360, 360]]), np.array([[57.5, 3], [57, 3]]))
        add("mouth", q, side_(q), (-side, 0, 0), .3, 20)

        # A pipe with flat lids, each cut to a point: they turn the jet up and down.
        top = at(side * np.array([[4., 28, 52, 74], [5, 28, 51, 70]]), np.array([[818, 818, 818, 818], [868, 893, 868, 850]]), np.array([[74.5, 74.5, 73, 68], [58, 53.5, 57, 59]]))
        low = at(side * np.array([[4., 28, 52, 74], [5, 28, 51, 70]]), np.array([[818, 818, 818, 818], [868, 893, 868, 850]]), np.array([[28, 28, 29, 32], [39, 42, 39, 40]]))
        for q, z in ((top, 1), (low, -1)):
            i, j = np.meshgrid([0, 1.], np.linspace(0, 1, 4), indexing="ij")
            add("nozzle", q, P["nozzle"].uv(i * .94 + .03, j), (0, 0, z), .4, 20)
            lid = q + (0, 0, -z * .16)
            craft.sheet(lid, P["pit"].uv(.75 - .5 * i, j), (0, 0, -z), .1, 20, .5)
            craft.sheet(np.stack([q[1], lid[1]]), P["lip"].uv(np.full((2, 4), .5), np.full((2, 4), .5)), (0, -1, 0), .3, 20)
        for k in (0, 3):
            q = np.stack([top[:, k], low[:, k]], 1)
            add("nozzle", q, P["nozzle"].uv(np.array([[.03, .03], [.97, .97]]), np.array([[.2, .8], [.2, .8]])), (side * (1 if k else -1), 0, 0), .4, 20)
        fan = at(side * np.array([[4., 74], [4, 74]]), 822, np.array([[74, 68], [28, 32]]))
        craft.sheet(fan, P["pit"].uv(np.full((2, 2), .8), np.full((2, 2), .5)), (0, -1, 0), 0, 20, .5)

        # Wing: front and rear edges swept 42 and 17 degrees, thin, bent down by 3.
        t = np.array([0, .025, .14, .4, .8, 1]) if near else np.array([0, .14, .8, 1])
        rise = np.interp(t, [0, .025, .14, .4, .8, 1], [0, .3, .8, 1, .35, .02])
        x = np.array([60, 100, 170, 312, TIP] if near else [60, 170, 312, TIP])
        a = 433 + (x - 104.5) * .9004
        b = np.where(x > 312, np.interp(x, [312, TIP], [778, 734]), 848 - (x - 104.5) * .3057 * 1.08)
        thick = np.interp(x, [60, 100, 312, TIP], [15, 13.5, 6, 4.5])
        Y = 60 - (x - 104.5) * np.tan(np.radians(3.25))
        for z, k in ((1, "top"), (-1, "under")):
            q = at(side * x[:, None], a[:, None] + (b - a)[:, None] * t, Y[:, None] + z * thick[:, None] / 2 * rise)
            add("wing", q, plan(k)(q), (0, 0, z), .34, 24, new=z == 1)
        q = np.stack([at(side * TIP, a[-1] + (b - a)[-1] * t, Y[-1] + z * thick[-1] / 2 * rise) for z in (1, -1)])
        add("wing", q, plan("top")(q), (side, 0, 0), .34, 24, new=False)

        # The tail's boom and its all-moving diamond.
        q = at(side * np.array([[60., 96, 60], [62, 88, 62], [66, 72, 66]]), np.array([[760], [860], [962]]), np.array([[68, 60, 50], [64, 59, 53], [59, 58, 57]]))
        add("boom", q, plan("top")(q), at([0, 0, 0], [760, 860, 962], [58, 58, 58]), .34, 24)
        first = len(craft.p)
        pts = at(side * np.array([72., 168, 238, 238, 191, 110, 67]), [800, 838, 908, 964, 1000, 1000, 962], 58.5)
        craft.plate(pts, (0, 0, 1), .3, .5, P["top"], lambda q: (back(q)[1] / 1000, back(q)[0] / WIDE), .34)
        craft.name("stab", first)
        # A fin leaning out by 28 degrees.
        first = len(craft.p)
        out = lambda h: 78 + (h - 66) * np.tan(np.radians(28))
        h = np.array([64, 70, 206, 211.5, 211.5, 200, 70, 62.])
        X = np.array([694, 700, 760, 764, 829, 834, 908, 905.])
        craft.plate(at(side * out(h), X, h), (np.cos(np.radians(28)) * side, 0, -np.sin(np.radians(28))), .34, .5, P["fin"], lambda q: ((back(q)[1] - 680) / 240, (back(q)[2] - 55) / 165), .34)
        craft.name("fin", first)
    # The beam between the pipes.
    q = at(np.array([[-7., 0, 7, 0, -7], [-6, 0, 6, 0, -6], [-2.5, 0, 2.5, 0, -2.5]]), np.array([[815], [885], [942]]), np.array([[52, 76, 52, 28, 52], [51, 62, 51, 38, 51], [51, 54, 51, 48, 51]]))
    add("beam", q, plan("top")(q), at([0, 0, 0], [815, 885, 942], 51), .34, 24)
    s = np.arange(len(DOME)) / (len(DOME) - 1) if near else np.array([0, 2, 3, 5, 7, 9]) / 9
    S, F = np.meshgrid(s, np.linspace(0, 1, 15 if near else 7), indexing="ij")
    x, X, Y = dome(S, F)
    pane = (np.abs(F - .5) < .42) * 1.
    pane[[0, -1]] = 0
    add("canopy", at(x, X, Y), P["glass"].uv(S, F), at(0 * X[:, 0], X[:, 0], 0 * X[:, 0] + 66), .4 + .55 * pane, 60)
    return craft


def paint(sheet):
    base, dark, pale, edge = rgb(113, 119, 128), rgb(91, 97, 106), rgb(131, 138, 147), rgb(146, 153, 162)
    burnt = rgb(98, 99, 104)

    def coat(a, b, seed):
        """Two greys that fade into each other, under a faint metal sheen."""
        n = .7 * noise(a / 170, b / 120, 1, seed) + .3 * noise(a / 60, b / 60, 1, seed + 1)
        c = mix(base, dark, smooth((n - .36) / .28))
        c = c * (1 + .1 * (noise(a / 6, b / 45, 1, seed + 2) - .5) + .05 * (noise(a, b, 1.7, seed + 3) - .5))[..., None]
        return worn(c, a / 27, b / 27, seed + 4, .06)

    def teeth(X, x0, x1, n, deep=7):
        """A saw-toothed joint across the body."""
        return [(X + (deep if i % 2 else 0), x0 + (x1 - x0) * i / n) for i in range(n + 1)]

    wing_ = [(433, 104.5), (661.6, TIP), (734, TIP), (778, 312), (848, 104.5)]
    stab_ = [(800, 72), (838, 168), (908, 238), (964, 238), (1000, 191), (1000, 110), (962, 67)]
    chine = [(0, 0), (30, 9.5), (66, 18), (105, 25), (143, 29.5), (235, 38.5), (262, 50), (302, 100), (400, 114), (433, 117)]
    for k, patch in P.items():
        s, f = patch.grid()
        X, x = s * 1000, f * WIDE
        if k == "pit":
            c = mix(rgb(70, 74, 82), rgb(7, 7, 9), smooth(s * 1.25))
        elif k == "lip":
            c = np.broadcast_to(rgb(132, 138, 147), (*s.shape, 3))
        elif k in ("top", "under"):
            over = k == "top"
            c = coat(X, x, 71 if over else 91) * (1 if over else .92)
            fill = lambda c, pts, colour, t: mix(c, colour, t * inside(X, x, pts))
            # The coat on every edge is a shade paler, in a broad band that keeps to the edge's own line.
            rim = np.minimum.reduce([np.minimum(far(X, x, wing_[:3]) / 13, far(X, x, wing_[2:]) / 9) + 9 * (x < 114), far(X, x, stab_, True) / 9, far(X, x, chine) / 7])
            c = mix(c, pale, .8 * smooth((1 - rim) / .12))
            c = mix(c, edge, .7 * smooth((.17 - rim) / .1))
            runs = [[(q[0] + 13 * dx, q[1] + 13 * dy) for q in wing_[:2]] for dx, dy in ((.75, -.67),)]
            flap, ail = [(768, 128), (842, 122), (800, 232), (756, 232), (768, 128)], [(752, 240), (796, 240), (777, 306), (738, 306), (752, 240)]
            runs += [flap, ail, [(520, 150), (790, 150)], [(600, 240), (752, 240)], [(700, 322), (742, 322)], [(858, 80), (925, 158)]]
            if over:
                nose = [(66, 0), (70, 6), (66, 12), (70, 18)]
                runs += [nose, teeth(332, 0, 98, 8), teeth(470, 0, 74, 8), teeth(600, 0, 78, 8), teeth(724, 0, 72, 6), [(332, 40), (470, 44), (600, 52), (724, 58)], [(470, 78), (724, 84)],
                         [(812, 0), (806, 14), (812, 28), (806, 42), (812, 56), (806, 70)], [(150, 27), (235, 33), (300, 40)], box(520, 6, 580, 34), box(640, 8, 700, 40)]
                c = fill(c, [(352, 3), (362, 9), (352, 15), (362, 21), (352, 27), (392, 27), (402, 21), (392, 15), (402, 9), (392, 3)], pale, .5)
                c = fill(c, [(505, 0), (548, 0), (560, 12), (548, 24), (505, 24), (493, 12)], pale, .5)
                c = fill(c, [(420, 56), (452, 50), (476, 62), (470, 88), (440, 98), (414, 80)], pale, .42)
                c = fill(c, [(560, 170), (596, 150), (632, 160), (636, 204), (600, 222), (566, 206)], pale, .38)
                runs += [[(420, 56), (452, 50), (476, 62), (470, 88), (440, 98), (414, 80), (420, 56)], [(560, 170), (596, 150), (632, 160), (636, 204), (600, 222), (566, 206), (560, 170)]]
                # Vents: the bleed doors behind the seat, their dark louvres, and the small lozenge ports by the mouth.
                for x0, x1 in ((13, 34),):
                    vent = [(354, x0), (360, x0 + 5), (354, x0 + 10), (360, x0 + 15), (354, x1), (390, x1), (396, x0 + 15), (390, x0 + 10), (396, x0 + 5), (390, x0)]
                    louvre = .5 + .5 * np.sign(np.sin(X * 1.1))
                    c = np.where(inside(X, x, vent)[..., None], mix(rgb(30, 32, 37), rgb(60, 64, 71), louvre), c)
                    runs += [vent + vent[:1]]
                for pts in ([(292, 48), (306, 44), (320, 50), (306, 54)], [(308, 66), (322, 74), (328, 86), (314, 78)]):
                    c = np.where(inside(X, x, pts)[..., None], rgb(28, 30, 35), c)
                    c = mix(c, edge, .6 * smooth(1.5 - far(X, x, pts, True) / .8))
                c = mix(c, burnt, .5 * smooth((X - 790) / 30) * smooth((78 - x) / 6))
            else:
                # Doors: the long bay under the belly, the bays in its sides, and the wheels', all with saw-toothed ends.
                bay = [(395, 3), (388, 12), (395, 21), (388, 30), (395, 39), (620, 39), (627, 30), (620, 21), (627, 12), (620, 3)]
                gear = [(610, 48), (604, 58), (610, 70), (700, 70), (712, 58), (700, 46)]
                fore = [(250, 0), (258, 6), (250, 13), (330, 13), (338, 6), (330, 0)]
                runs += [bay + bay[:1], [(392, 20), (622, 20)], gear + gear[:1], fore + fore[:1], teeth(150, 0, 22, 4), teeth(790, 0, 70, 6), [(640, 3), (780, 3)]]
                c = fill(c, bay, pale, .22)
            c = lines(c, X, x, runs, .5, .85)
        elif k == "side":
            Y = f * 130
            c = coat(X, Y, 81) * .97
            c = mix(c, pale, .8 * smooth((1 - far(X, Y, [(302, 58), (327, 8)]) / 9) / .12))
            bay = [(400, 52), (394, 40), (400, 28), (394, 16), (570, 16), (576, 28), (570, 40), (576, 52)]
            c = lines(c, X, Y, [bay + bay[:1], [(394, 34), (572, 34)], [(640, 8), (634, 24), (640, 40), (634, 56)]], .5, .85)
        elif k == "fin":
            X, Y = 680 + 240 * s, 55 + 165 * f
            c = coat(X, Y, 77) * .97
            shape = [(694, 64), (764, 211.5), (829, 211.5), (908, 70)]
            rim = far(X, Y, shape) / 9
            c = mix(c, pale, .8 * smooth((1 - rim) / .12))
            c = mix(c, edge, .7 * smooth((.2 - rim) / .1))
            rudder = [(846, 72), (838, 84), (795, 196), (832, 196)]
            c = lines(mix(c, dark, .25 * inside(X, Y, [*rudder, (905, 72)])), X, Y, [rudder, [(750, 160), (815, 160)]], .5, .85)
        elif k == "nozzle":
            c = np.broadcast_to(burnt, (*s.shape, 3)) * (1.12 - .35 * s)[..., None]
            c = worn(c, s * 6, f * 5, 61, .16)
            c = mix(c, base, smooth((.1 - s) / .05))
            c = lines(c, s * 60, f * 60, [[(6, -5), (6, 65)], [(26, -5), (26, 65)]] + [[(6, q), (70, q)] for q in (10, 20, 30, 40, 50)], .55, .9)
        else:
            x, X, Y = dome(s, f)
            b = np.abs(f - .5) * 2
            # One pane with a film of gold, darker toward the sill, over a seat and a pilot.
            c = mix(rgb(74, 60, 26), rgb(186, 148, 66), smooth(1.12 - b) ** 1.2)
            c = mix(c, rgb(46, 40, 26), .66 * smooth((.62 - b) / .12) * smooth((X - 176) / 8) * smooth((292 - X) / 10))
            c = mix(c, rgb(34, 32, 28), .85 * smooth((.46 - b) / .08) * smooth((X - 172) / 5) * smooth((200 - X) / 5))
            c = mix(c, rgb(98, 88, 62), .8 * smooth((.36 - b) / .06) * smooth((X - 246) / 4) * smooth((282 - X) / 4))
            c = mix(c, rgb(150, 142, 118), .92 * smooth((1.08 - np.hypot((X - 238) / 14, b / .32)) / .16))
            c = mix(c, rgb(30, 30, 30), .92 * smooth((1 - np.hypot((X - 226) / 3.5, b / .24)) / .2))
            c = mix(c, rgb(255, 238, 186), .75 * np.exp(-(((f - .31) / .026) ** 2)) * smooth((X - 160) / 20) * smooth((302 - X) / 26))
            sill = np.interp(X, [137, 160, 290, 320], [.6, .86, .86, .6])
            rim = np.maximum.reduce([smooth((b - sill) / .03), smooth((147 - X) / 2), smooth((X - 309) / 2)])
            c = mix(c, base, rim)
            c = mix(c, edge, .6 * smooth(1.4 - np.abs(b - sill - .05) / .025))
            c = c * (1 - .5 * smooth(1.5 - np.abs(rim - .5) / .3))[..., None]
        patch.draw(sheet, c)


# As in jet_fighter.py. This one snaps onto its side, dives through, and stands on its tail in the pull-out: its jets are vectored.
STRIKE = [(0, 0, 0, 0, 0, 0, 0), (.09, 0, -1.2, .4, 5, 12, 0), (.22, -.4, .4, .5, -6, -62, -4), (.35, 0, 3.4, -.3, -19, -4, 0), (.4, 0, 2.8, -.3, -17, 0, 0), (.55, .5, 1.2, 1.1, 24, 44, 8),
          (.7, .3, .2, .6, 13, 40, 6), (.86, 0, -.2, 0, -2, -6, 0), (1, 0, 0, 0, 0, 0, 0)]
FALL = [(0, 0, 0, 0, 0, 0, 0), (.12, .3, -.8, .6, 9, 13, 3), (.34, -.8, 2.4, -.5, -9, -36, -6), (.62, -2.2, 4.2, -9.5, -31, -58, -17), (.8, -2.8, 4.6, -19, -13, -24, -24), (.88, -2.9, 4.7, -17.4, -7, -13, -26), (1, -3, 4.8, -20, -5, -17, -27)]
MARCH = [(0, 0, .9, 0, -4, 0, 0), (.25, .4, .9, .2, -4, 11, 0), (.5, 0, .9, 0, -4, 0, 0), (.75, -.4, .9, .2, -4, -11, 0), (1, 0, .9, 0, -4, 0, 0)]
CLIPS = {"strike": (STRIKE, {"count": 36, "hit": .35, "seconds": 1.0}), "fall": (FALL, {"count": 30, "seconds": .7}), "march": (MARCH, {"count": 24, "loop": True, "seconds": 1.6, "stride": 124.7})}

if __name__ == "__main__":
    kit.main("stealth-fighter", stealth_fighter, paint, rgb(104, 110, 119), CLIPS, PARTS, U, NOSE)
