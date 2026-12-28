"""Build the Jet Bomber's pack. Run from the repository root: python3 tools/art/tabletop/units/jet_bomber.py [--out DIR] (NumPy, Pillow).

One real aircraft, by its published three-view: see jet_bomber.json, which every build is checked against. Everything is drawn here
from numbers, in feet: x across, y = 80 less the feet behind the nose, z over the ground line. Its wings are bent as in flight."""
import json, sys
from pathlib import Path
import numpy as np
import jets
from jets import far, hollow, inside, mix, noise, patches, pit_paint, rgb, ring, seam, smooth, worn
import bomber_kit as kit

SIZE = 1024, 1024
jets.W, jets.H = SIZE
TABLE = json.loads(Path(__file__).with_suffix(".json").read_text())
Y = lambda s: TABLE["origin"] - np.asarray(s, float)
P = patches(nose=(0, 0, 300, 232, (0, 16), (-np.pi, np.pi)), fin=(304, 0, 204, 200, (118, 153), (16, 49.5)),
            stab=(768, 0, 256, 152, (-27, 27), (118, 151)), pod=(768, 156, 200, 88, (0, 15.4), (0, np.pi)),
            pit=(972, 156, 48, 40, (0, 1), (0, 1)), hub=(972, 200, 24, 24, (0, 1), (0, 1)), pylon=(768, 248, 200, 72, (0, 25), (0, 9)),
            under=(512, 260, 250, 66, (0, 94), (30, 114)), door=(0, 236, 200, 90, (47, 77), (0, 3.2)), bomb=(204, 236, 100, 88, (0, 1), (0, 1)),
            metal=(308, 204, 96, 60, (0, 1), (0, 1)), body=(0, 330, 1024, 240, (15.5, 156.6), (-np.pi, np.pi)),
            wing=(0, 574, 1024, 450, (-94, 94), (30, 114)))
# Feet behind the nose, then the height of its back and of its belly, and half its width.
HULL = np.array([(0, 11.1, 11.08, 0.02), (0.35, 12.1, 10.2, 0.8), (1, 12.75, 9.6, 1.35), (2, 13.4, 8.8, 1.95), (3.2, 14.05, 8.1, 2.62), (4.2, 14.6, 7.55, 3.1),
                 (5.3, 15.65, 7.1, 3.55), (6.4, 16.5, 6.7, 3.9), (7.6, 17.05, 6.35, 4.2), (9.1, 17.32, 6.0, 4.48), (11.2, 17.42, 5.6, 4.72), (15.5, 17.48, 5.1, 4.9),
                 (24, 17.48, 4.6, 4.915), (40, 17.48, 4.35, 4.915), (60, 17.48, 4.33, 4.915), (80, 17.48, 4.33, 4.915), (99, 17.48, 4.4, 4.9), (108, 17.48, 5.6, 4.82), (116, 17.48, 6.9, 4.55),
                 (126, 17.48, 8.2, 4.05), (136, 17.48, 9.5, 3.3), (146, 17.45, 10.6, 2.45), (152, 17.3, 11.1, 1.75), (153.9, 16.4, 11.3, 1.5), (154.1, 15.0, 11.5, 1.35), (155.3, 14.3, 11.8, 1.1), (155.8, 13.2, 12.6, 0.3)])
FAR = [0, 2, 4, 6, 8, 11, 15, 16, 19, 21, 23, 26]
SQUARE = 2.4  # Flat sides, round corners.
LEAD, TRAIL = np.tan(np.radians(36.9)), np.tan(np.radians(28.83))
lead, trail = lambda x: 30.75 + LEAD * x, lambda x: 61.67 + TRAIL * x
lift = lambda x: 15.3 + 5.5 * (np.asarray(x) / 92.5) ** 2  # The leading edge's height: 5.5 feet up at the tips in flight.
PODS = dict(inner=(34.17, 39.6), outer=(60.0, 59.4))
BOMBS = [(side * 1.25, Y(s), 8.6) for s in (71, 65, 59, 53) for side in (1, -1)]
DOOR = 3.0, 5.15


def curve(a):
    f = lambda v: np.sign(v) * np.abs(v) ** (2 / SQUARE)
    return f(np.sin(a)), f(np.cos(a))


def hull(craft, rows, sides, patch, new=True):
    s, top, foot, w = np.asarray(rows, float).T[..., None]
    a = ring(sides, -np.pi)
    x, z = curve(a)
    q = np.stack(np.broadcast_arrays(w * x, Y(s), (top + foot) / 2 + (top - foot) / 2 * z), -1)
    q[:, -1] = q[:, 0]
    craft.sheet(q, patch.uv(*np.broadcast_arrays(s, a[None])), np.concatenate([0 * s, Y(s), (top + foot) / 2], 1), 0.32, 55, new=new)


def blade(craft, rows, upper, lower, side, near, gloss=0.3):
    """A wing from sections (x, leading edge, trailing edge, height in front, height behind, thickness)."""
    t = np.array([0, 0.012, 0.05, 0.13, 0.28, 0.45, 0.68, 1] if near else [0, 0.05, 0.35, 1])
    fat = np.interp(t, [0, 0.012, 0.05, 0.13, 0.28, 0.45, 0.68, 1], [0, 0.2, 0.42, 0.7, 0.95, 0.98, 0.62, 0])
    x, a, b, z0, z1, thick = np.asarray(rows, float).T[..., None]
    for way, patch, pick in ((1, upper, slice(None)), (-1, lower, slice(None, None, 2 if near else 1))):
        k = np.unique(np.r_[np.arange(len(t))[pick], len(t) - 1])
        s, z = a + (b - a) * t[k], z0 + (z1 - z0) * t[k] + way * thick * fat[k] * (0.56 if way > 0 else 0.44)
        q = np.stack(np.broadcast_arrays(side * x, Y(s), z), -1)
        u = side * x if patch is upper else x
        craft.sheet(q, patch.uv(*np.broadcast_arrays(u, s)), (0, 0, way), gloss, 70, new=way == 1)


def make(near):
    frame = kit.Airframe(0.1905, (0, 0, 20.78))
    frame.buried = dict(wing=lambda p: np.abs(p[:, 0]) < 5, tailplane=lambda p: np.abs(p[:, 0]) < 3, fin=lambda p: p[:, 2] < 17.7)
    body = frame.part("fuselage", kit.on(1))
    rows = HULL if near else HULL[FAR]
    cut = int(np.flatnonzero(rows[:, 0] == 15.5)[0]) if near else int(np.flatnonzero(rows[:, 0] == HULL[11, 0])[0])
    n = 20 if near else 8
    hull(body, rows[: cut + 1], n, P["nose"])
    hull(body, rows[cut:], n, P["body"], new=False)
    if near:  # Four guns in the tail turret, and the tracker's dome above them.
        for x, z in ((-0.5, 12.55), (0.5, 12.55), (-0.5, 13.4), (0.5, 13.4)):
            jets.tube(body, [(Y(154.8), 0.13, 0.13, 0.13, z), (Y(156.58), 0.13, 0.13, 0.13, z)], 4, P["pit"], x0=x)
        jets.tube(body, [(Y(152.6), 0.7, 0.7, 0.7, 16.4), (Y(154.6), 0.66, 0.66, 0.66, 16.3), (Y(155.2), 0.03, 0.03, 0.03, 16.25)], 8, P["metal"], 0.4)
        for x, s in ((0, 20), (0, 112)):  # Two small fairings along the back.
            jets.bubble(body, [(Y(s), 0.1, 0.05, 17.4), (Y(s + 0.8), 0.55, 0.5, 17.4), (Y(s + 3.2), 0.5, 0.45, 17.4), (Y(s + 4.4), 0.1, 0.05, 17.4)], 6, P["metal"], 0.3)
    else:
        jets.tube(body, [(Y(155.6), 0.8, 0.7, 0.7, 13), (Y(156.58), 0.3, 0.4, 0.4, 13)], 4, P["metal"])
    pit = np.array([[(x, Y(s), z) for x, z in ((-2.8, 5.0), (0, 4.24), (2.8, 5.0))] for s in (48.6, 75.4)])
    body.sheet(pit, P["pit"].uv(np.full((2, 3), 0.95), np.full((2, 3), 0.5)), (0, 0, -1), 0, 60, 0.5)

    tail, up = frame.part("tailplane", kit.on(1)), frame.part("fin", kit.on(1))
    across = np.array([0.6, 4, 12, 20, 24.8, 25.8, 26] if near else [0.6, 25, 26])
    for side in (1, -1):
        s0, s1 = 119.6 + 0.9 * across, 147.3 + 0.1 * across
        s0[-1], s1[-1] = s0[-1] + 1.2, s1[-1] - 1
        blade(tail, np.stack([across, s0, s1, 13.0 + 0 * across, 12.9 + 0 * across, np.interp(across, [0, 25, 26], [2.7, 0.9, 0.12])], 1), P["stab"], P["stab"], side, near)
    z = np.array([16.8, 17.8, 25, 34, 42, 47.4, 48.1, 48.3] if near else [16.8, 47.6, 48.3])
    s0, s1 = 120 + 0.8656 * (z - 17.8), 145.15 + 0.2043 * (z - 17.8)
    s0[-1] += 1
    t = np.array([0, 0.015, 0.07, 0.25, 0.5, 1] if near else [0, 0.2, 1])
    fat = np.interp(t, [0, 0.015, 0.07, 0.25, 0.5, 1], [0, 0.22, 0.6, 1, 0.8, 0.04])
    for side in (1, -1):
        s = s0[:, None] + (s1 - s0)[:, None] * t
        q = np.stack(np.broadcast_arrays(side * np.interp(z, [17, 47.4, 48.3], [1.35, 0.4, 0.05])[:, None] * fat, Y(s), z[:, None]), -1)
        up.sheet(q, P["fin"].uv(s, np.broadcast_to(z[:, None], s.shape)), (side, 0, 0), 0.3, 60, new=side == 1)

    bend = (12, 44), (42, 74)
    wing = frame.part("wing", kit.wings(*bend))
    x = np.array([3.4, 8, 15, 24, 34, 44, 54, 64, 74, 83, 90, 91.8, 92.5] if near else [3.4, 22, 48, 72, 91, 92.5])
    a, b = lead(x), trail(x)
    a[-1], b[-1] = a[-1] + 2.2, b[-1] - 1.2
    thick = np.interp(x, [0, 30, 91, 92.5], [4.7, 2.9, 1.15, 0.12])
    for side in (1, -1):
        blade(wing, np.stack([x, a, b, lift(x), lift(x) - 0.095 * (b - a), thick], 1), P["wing"], P["under"], side, near, 0.28)

    for key, (out, mouth) in PODS.items():
        for side in (1, -1):
            pod = frame.part(f"{key} pods" + ("" if side > 0 else ", left"), kit.wings(*bend, side * out))
            base = lift(out) - 5.4
            for off in (1.83, -1.83):
                rows = [(0.12, 1.3), (0, 1.5), (0.45, 1.72), (2, 1.9), (5.5, 1.92), (9, 1.86), (12, 1.6), (14.3, 1.22), (15.18, 0.98)]
                rows = np.array(rows if near else [rows[i] for i in (1, 4, 8)])
                m = 12 if near else 5
                a = ring(m)
                down = base - 0.061 * (rows[:, :1] - 7)  # The engines point a little up.
                q = np.stack(np.broadcast_arrays(side * out + off + rows[:, 1:] * np.sin(a), Y(mouth + rows[:, :1]), down + rows[:, 1:] * np.cos(a)), -1)
                q[:, -1] = q[:, 0]
                axis = np.stack([np.full(len(rows), side * out + off), Y(mouth + rows[:, 0]), down[:, 0]], 1)
                pod.sheet(q, P["pod"].uv(*np.broadcast_arrays(rows[:, :1], np.minimum(a, 2 * np.pi - a)[None])), axis, 0.42, 65)
                hollow(pod, q[0, :-1], (0, -1, 0), 1.6 if near else 0.4, P["pit"], 0.95)
                hollow(pod, q[-1, :-1], (0, 1, 0), 0.9 if near else 0.3, P["pit"], 0.85)
                if near:  # The compressor's nose.
                    r, back = np.array([[0.04, 0.42, 0.6]]).T, mouth + np.array([[0.35, 0.8, 1.6]]).T
                    b = ring(6)
                    q = np.stack(np.broadcast_arrays(side * out + off + r * np.sin(b), Y(back), base + 0.42 + r * np.cos(b)), -1)
                    pod.sheet(q, P["hub"].uv(np.full((3, 7), 0.5), np.full((3, 7), 0.5)), (0, 1, 0), 0.5, 70)
            # The web between the two engines, and the blade that rises from it over the wing's edge and runs back beneath.
            edge, high = lead(out), lift(out)
            side_on = lambda q: (TABLE["origin"] - q[..., 1] - mouth, q[..., 2] - base + 1.5)
            shape = [(mouth + 1.6, base + 1.0), (mouth + 7.2, base + 2.0), (edge - 1.0, high - 0.1), (edge + 0.5, high + 0.75), (edge + 7, high - 1.2), (mouth + 15.6, base + 0.35), (mouth + 14, base - 0.9), (mouth + 3, base - 0.9)]
            web = frame.part(f"{key} pylons", kit.wings(*bend, side * out))
            web.plate([(side * out, Y(s), h) for s, h in shape], (1, 0, 0), 1.05, 0.55, P["pylon"], side_on)

    doors = frame.part("bay doors", lambda p: kit.on(6)(p) + (p[:, :1] > 0) * np.eye(8, dtype="u1")[0], own=True)
    for side in (1, -1):
        skin = np.array([[(side * x, Y(s), z) for x, z in ((0.03, 4.16), (1.6, 4.38), (DOOR[0], DOOR[1]))] for s in (48, 76)])
        uv = P["door"].uv(*np.broadcast_arrays(np.array([[48], [76.0]]), np.array([[0, 1.6, 3.1]])))
        for way in (1, -1):
            doors.sheet(skin - [0, 0, 0.04 * way], uv, (0, 0, -way), 0.25, 30, new=True)
    for n, at in enumerate(BOMBS):
        kit.bomb(frame.part("bombs", kit.on(8 + n), own=True), P["bomb"], at, 10.0, 2.5, 8 if near else 4, near)
    return frame


# ---- paint ----
TAN, GREEN, DARK, BLACK = rgb(181, 151, 110), rgb(98, 102, 66), rgb(64, 68, 50), rgb(52, 51, 50)


def camo(x, s, seed=152):
    """Three broad coats, the same over body, wings and tail, each with a soft sprayed edge."""
    wob = 1.6 * (noise(x, s, 3.2, seed + 5) - 0.5) + 0.7 * (noise(x, s, 1.3, seed + 6) - 0.5)
    one, two = (noise(x * 0.8 + wob, s * 1.15 - wob, 13, seed + k) for k in (0, 1))
    c = mix(DARK, GREEN, smooth((one - 0.5) / 0.022))
    return mix(c, TAN, smooth((two - 0.56) / 0.022))


def pane(c, a, b, pts, lit, frame=0.13):
    """A window with a pale frame."""
    d = far(a, b, pts, True)
    c = mix(c, rgb(186, 184, 158), smooth(1.7 - d / frame) * 0.9)
    return np.where(inside(a, b, pts)[..., None], mix(rgb(20, 28, 34), rgb(112, 142, 152), lit), c)


def skin(k, patch):
    s, a = patch.grid()
    f, g = curve(a)
    top, foot, w = (np.interp(s, HULL[:, 0], HULL[:, i]) for i in (1, 2, 3))
    x, z = w * f, (top + foot) / 2 + (top - foot) / 2 * g
    c = camo(x + np.sign(x) * (17.4 - z) * 0.9, s)
    round_ = np.abs(a) * 5.4  # Roughly feet round the hull from its back.
    c = worn(c, s, round_ + 60 * (a > 0), 11, 0.1)
    # Black below a long wave along its sides.
    wave = 9.3 + 0.9 * np.sin(s / 9) + 0.6 * np.sin(s / 4.3 + 1) + 1.2 * smooth((s - 112) / 25)
    c = mix(c, worn(np.broadcast_to(BLACK, c.shape), s, round_, 13, 0.14), smooth((wave - z) / 0.25))
    hoops = [[(y, -1), (y, 20)] for y in (20.5, 30.5, 47.5, 62, 76.5, 88, 99, 112, 124, 138, 150)]
    runs = [[(16, h), (152, h)] for h in (2.9, 8.3)] + [[(30, 5.4), (118, 5.4)]]
    if k == "body":
        c = seam(c, s, round_, hoops + runs, 0.62, 0.075)
        # The wing's box shows through the back, with a walkway line each side.
        c = seam(c, s, np.abs(x), [[(34, 0), (34, 3.4), (64, 3.4), (64, 0)]], 0.6, 0.075)
        for y in (26, 82, 94, 105):
            c = seam(c, s, np.abs(x), [[(y, 0.5), (y + 2.4, 0.5), (y + 2.4, 1.7), (y, 1.7), (y, 0.5)]], 0.55, 0.06)
        c = mix(c, rgb(168, 170, 170), smooth((s - 153.95) / 0.1))
        c = mix(c, rgb(60, 60, 60), smooth((s - 155.35) / 0.1))
    else:
        c = seam(c, s, round_, [[(13.4, -1), (13.4, 20)], [(9.6, 8), (9.6, 20)], [(9.6, 2.9), (16, 2.9)], [(9.6, 8.3), (16, 8.3)]], 0.62, 0.04)
        # The black radar cover under the nose, and a bright worn cap.
        c = mix(c, rgb(44, 43, 43), smooth((10.0 - z) / 0.1) * smooth((9.2 - s) / 0.08))
        c = mix(c, rgb(50, 49, 48), smooth((2.5 - s) / 0.1))
        c = seam(c, s, z, [[(0.8, 10.0), (9.2, 10.0), (9.2, 4)], [(2.5, 9), (2.5, 14)]], 0.4, 0.04)
        across, front = np.abs(x), z > 13.6
        sheen = smooth((z - 14) / 3.4)
        flat = pane(c, across, s, [(-0.72, 3.25), (0.72, 3.25), (0.72, 5.5), (-0.72, 5.5)], 0.4 + 0.5 * sheen)
        flat = pane(flat, across, s, [(1.12, 3.4), (1.12, 5.6), (2.35, 6.45), (3.1, 4.95)], 0.25 + 0.6 * sheen)
        flat = pane(flat, across, s, [(0.15, 6.3), (0.15, 7.0), (0.8, 7.0), (0.8, 6.3)], 0.6 + 0 * s, 0.09)
        flat = pane(flat, across, s, [(1.2, 6.5), (1.2, 7.1), (1.95, 7.2), (1.95, 6.9)], 0.6 + 0 * s, 0.09)
        beside = c
        for pts in ([(5.3, 13.9), (7.35, 13.9), (7.35, 15.9), (6.7, 15.9)], [(7.9, 13.9), (9.5, 13.9), (9.5, 15.9), (7.9, 15.9)], [(10.05, 13.9), (10.8, 14.2), (11.1, 14.9), (10.8, 15.6), (10.05, 15.9)]):
            beside = pane(beside, s, z, pts, 0.15 + 0.7 * smooth((z - 14.2) / 1.7) * smooth((s - 5) / 3))
        c = np.where((front & (across < 3.15) & (s < 7.6))[..., None], flat, np.where((z > 13) [..., None], beside, c))
    return c


def paint(sheet):
    for k, patch in P.items():
        a, b = patch.grid()
        if k in ("nose", "body"):
            c = skin(k, patch)
        elif k == "pit":
            pit_paint(sheet, patch)
            continue
        elif k == "wing":
            x = np.abs(a)
            c = worn(camo(a, b), a, b, 17, 0.1)
            at = lambda x, f: (x, lead(x) + (trail(x) - lead(x)) * f)
            line = lambda f, x0=5, x1=91: [at(x0, f), at(x1, f)]
            flaps = [[at(7, 1), at(7, 0.8), at(33.5, 0.74), at(33.5, 1)], [at(40, 1), at(40, 0.72), at(61, 0.62), at(61, 1)], [at(34.2, 1), at(34.2, 0.7), at(39.4, 0.69), at(39.4, 1)]]
            spoil = [[at(43, 0.6), at(43, 0.71), at(64, 0.6), at(64, 0.47), at(43, 0.6)]] + [[at(y, 0.6 - (y - 43) * 0.0062), at(y, 0.71 - (y - 43) * 0.0052)] for y in (46.5, 50, 53.5, 57, 60.5)]
            c = seam(c, x, b, [line(0.14), line(0.42), line(0.6, 5, 42), line(0.68, 62, 91)] + [[at(y, 0.02), at(y, 0.98 if y > 62 else 0.7)] for y in (9, 17, 25.5, 41, 48, 55, 67, 76, 84.5, 90)], 0.66, 0.085)
            c = seam(c, x, b, flaps + spoil, 0.42, 0.1)
            # Bare metal shows along the worn front edge, and soot lies behind the engines.
            c = mix(c, rgb(196, 190, 170), 0.55 * smooth(1.4 - far(x, b, line(0, 5, 92)) / 0.42) * (0.5 + 0.7 * noise(a, b, 2, 5)))
            for out, _ in PODS.values():
                c = c * (1 - 0.2 * np.exp(-(((x - out) / 2.4) ** 2)) * smooth((b - lead(out) - 2) / 8))[..., None]
        elif k == "stab":
            x = np.abs(a)
            c = worn(camo(a + 30, b), a, b, 19, 0.1)
            s0, s1 = lambda x: 119.6 + 0.9 * x, lambda x: 147.3 + 0.1 * x
            c = seam(c, x, b, [[(4, 143.2), (25, 146.6)], [(4, 131), (25, 145.4)], [(12, s0(12)), (12, 150)], [(19, s0(19)), (19, 150)], [(24.8, 140), (24.8, 151)], [(5, 124), (5, 143)]], 0.55, 0.085)
            c = mix(c, rgb(196, 190, 170), 0.45 * smooth(1.4 - far(x, b, [(2, s0(2)), (26, s0(26))]) / 0.35))
        elif k == "fin":
            c = worn(camo(b * 1.2 + 11, a, 47), a, b, 23, 0.1)
            back, front = lambda z: 145.15 + 0.2043 * (z - 17.8), lambda z: 120 + 0.8656 * (z - 17.8)
            c = seam(c, a, b, [[(142, 17), (back(46.2) - 1.1, 46.2), (back(46.2) + 1, 46.2)], [(back(20.5) - 1.3, 20.5), (back(29.5) - 1.2, 29.5)], [(back(20.5) - 1.3, 20.5), (148, 20.5)], [(back(29.5) - 1.2, 29.5), (150, 29.5)]]
                     + [[(front(z), z), (back(z) - 2.4, z)] for z in (22.5, 28, 34, 40)] + [[(front(18) + 5, 18), (front(45) + 1.7, 45)], [(front(18) + 14, 18), (front(43) + 4, 43)]], 0.56, 0.08)
            c = mix(c, rgb(196, 190, 170), 0.5 * smooth(1.4 - far(a, b, [(front(18), 18), (front(48), 48)]) / 0.35))
            c = mix(c, rgb(70, 72, 60), smooth((b - 46.4) / 0.1))
        elif k == "pod":
            c = worn(np.broadcast_to(rgb(98, 100, 76), (*a.shape, 3)), a, b * 2, 7, 0.12)
            c = mix(c, worn(np.broadcast_to(BLACK, c.shape), a, b * 2, 8, 0.12), smooth((b - 1.95 - 0.12 * np.sin(a)) / 0.1))
            c = mix(c, rgb(188, 188, 184), smooth((0.62 - a) / 0.05))
            c = mix(c, rgb(112, 106, 100), smooth((a - 12.6) / 0.08))
            c = mix(c, rgb(66, 62, 60), smooth((a - 14.2) / 0.08))
            c = seam(c, a, b * 1.9, [[(y, -1), (y, 7)] for y in (0.62, 3.6, 8.4, 12.6)] + [[(3.6, 2.6), (12.6, 2.6)]], 0.45, 0.06)
        elif k == "pylon":
            c = worn(np.broadcast_to(rgb(96, 98, 70), (*a.shape, 3)), a, b, 9, 0.12)
            c = seam(c, a, b, [[(9, 3), (17, 7)], [(12, 2.4), (22, 4.5)]], 0.55, 0.06)
        elif k == "under":
            c = worn(np.broadcast_to(BLACK * 1.12, (*a.shape, 3)), a, b, 27, 0.16)
            c = seam(c, a, b, [[(5, lead(5) + 5), (91, lead(91) + 2)], [(5, trail(5) - 6), (91, trail(91) - 3)]], 0.6, 0.2)
        elif k == "door":
            c = seam(worn(np.broadcast_to(BLACK * 1.1, (*a.shape, 3)), a, b, 31, 0.16), a, b, [[(y, -1), (y, 4)] for y in (55, 62, 69)], 0.5, 0.08)
        elif k == "bomb":
            c = worn(np.broadcast_to(rgb(88, 94, 62), (*a.shape, 3)), a * 8, b * 6, 33, 0.14)
            c = mix(c, rgb(206, 168, 58), smooth((0.022 - np.abs(a - 0.17)) / 0.01))
        elif k == "metal":
            c = worn(np.broadcast_to(rgb(150, 150, 146), (*a.shape, 3)), a * 6, b * 6, 35, 0.12)
        else:
            c = np.broadcast_to(rgb(128, 128, 126), (*a.shape, 3))
        patch.draw(sheet, c)


def movement(frame):
    m = kit.Movement(frame, ((12, 14.6), (50, 16.4)), DOOR, BOMBS)
    #                 time, bank, down, yaw, aside, up, wings
    strike = m.strike([(0, 0, 0, 0, 0, 0, 0), (0.13, 9, 2.5, -2, 0.7, -0.2, 5), (0.28, 1.5, 3, -1, 0.6, -0.5, 1), (0.36, 0, 0.5, 0, 0.4, -0.4, 0), (0.46, 0, -1, 0, 0.2, 0.3, 6),
                       (0.6, 0, -1.5, 0, 0.1, 0.8, 1.5), (0.78, -8, -2, 2, -0.6, 0.5, 5), (0.91, -2.5, -0.5, 0.6, -0.2, 0.1, 1), (1, 0, 0, 0, 0, 0, 0)], 88, 0.032)
    #               time, bank, down, yaw, aside, up, left wing, right wing
    fall = m.fall([(0, 0, 0, 0, 0, 0, 0, 0), (0.1, -5, -3, 2, -0.3, 0.3, 2, 9), (0.28, 6, 3, 0, 0, -0.3, 5, 4), (0.55, 21, 14, -5, 0.8, -3.0, 8, 9), (0.8, 31, 21, -9, 1.2, -7.6, 9, 12),
                   (0.9, 28, 18, -10, 1.2, -7.5, -5, 22), (1, 29.5, 19, -10, 1.2, -7.9, 1, 17)])
    return strike, fall, m.idle(3.6, 0.28, 3.2)


if __name__ == "__main__":
    frame = make(True)
    out = Path(sys.argv[sys.argv.index("--out") + 1]) if "--out" in sys.argv else jets.PACKS
    kit.build("jet-bomber", make, TABLE, paint, rgb(110, 104, 72), SIZE, movement(frame), out=out)
