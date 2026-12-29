"""Build the Stealth Bomber's pack. Run from the repository root: python3 tools/art/tabletop/units/stealth_bomber.py [--out DIR]
(NumPy, Pillow).

One real aircraft, by its published size and two line drawings: see stealth_bomber.json, which every build is checked against.
Everything is drawn here from numbers, in feet: x across, y = 38 less the feet behind the nose, z over the leading edge's plane."""
import json, sys
from pathlib import Path
import numpy as np
import jets
from jets import far, hollow, inside, mix, noise, patches, pit_paint, rgb, seam, smooth, worn
import bomber_kit as kit

SIZE = 1024, 704
jets.W, jets.H = SIZE
TABLE = json.loads(Path(__file__).with_suffix(".json").read_text())
Y = lambda s: TABLE["origin"] - np.asarray(s, float)
P = patches(top=(0, 284, 1024, 420, (-86.6, 86.6), (-1, 70)), cowl=(0, 0, 250, 270, (17, 60), (-6, 6)), under=(254, 0, 254, 200, (0, 87), (-1, 70)),
            lid=(772, 0, 252, 120, (56, 75), (52, 69)), pit=(772, 124, 60, 40, (0, 1), (0, 1)), lip=(836, 124, 40, 40, (0, 1), (0, 1)),
            bomb=(880, 124, 120, 60, (0, 1), (0, 1)), door=(772, 188, 200, 60, (17, 43), (0, 7)))
SWEEP = 59.4 / 86
# The trailing edge, from the tail's middle point out to the end of the wing: every edge lies along one of two directions.
SAW = np.array([(0, 66.9), (13.1, 57.5), (23.2, 64.3), (44.3, 49.0), (73.1, 69.0), (86, 59.4)])
lead, trail = lambda x: SWEEP * x, lambda x: np.interp(x, *SAW.T)
BOMBS = [(side * 5, Y(s), -0.9) for s in (34, 25) for side in (1, -1)]
DOOR = 7.2, -3.75


def hill(x, s):
    """The crew's and the bays' hump: how high it stands over the wing. It is steep in front, where the windows are."""
    high = np.interp(s, [2, 4.2, 6, 8, 10, 12.5, 16, 24, 34, 42, 50, 57, 62, 67], [0, 1.0, 2.35, 3.6, 4.5, 5.05, 5.2, 5.2, 4.9, 4.1, 2.8, 1.45, 0.6, 0])
    wide = np.interp(s, [2, 5, 8, 11, 14, 20, 36, 50, 60, 67], [1.6, 2.7, 4.2, 5.2, 5.8, 6.7, 7.6, 7.6, 5.4, 2.5])
    return high / (1 + (np.abs(x) / wide) ** 5)


def skin(x, s, over):
    a, b = lead(x), trail(x)
    t = np.where(b - a > 1e-6, (s - a) / np.maximum(b - a, 1e-6), 0)
    rise = np.interp(t, [0, 0.03, 0.09, 0.18, 0.3, 0.42, 0.56, 0.72, 0.87, 1], [0, 0.26, 0.52, 0.78, 0.96, 1, 0.9, 0.62, 0.3, 0])
    if over:
        return rise * np.interp(x, [0, 10, 20, 32, 46, 73, 86], [0.45, 1.3, 1.75, 1.35, 1.0, 0.6, 0.02]) + hill(x, s)
    keel = np.interp(s, [0, 3, 7, 12, 40, 50, 60, 67], [0, 0.35, 0.8, 1, 1, 0.62, 0.22, 0])
    return -np.interp(x, [0, 4, 9, 14, 20, 30, 46, 73, 86], [4.6, 4.5, 4.0, 3.2, 2.2, 1.15, 0.75, 0.42, 0.02]) * (rise ** 0.7 * smooth(x / 24) + keel * (1 - smooth(x / 24)))


def make(near):
    frame = kit.Airframe(0.2085, (0, 0, 22.66))
    bend = (18, 46), (44, 74)
    body = frame.part("fuselage", kit.wings(*bend))
    x = np.array([0, 1.7, 3.3, 4.9, 6.5, 8.4, 10.7, 13.1, 16.5, 20, 23.2, 28, 34, 39.5, 44.3, 51, 58, 66, 73.1, 79.5, 84, 86] if near else [0, 3.3, 6.5, 13.1, 23.2, 44.3, 73.1, 86])
    t = np.array([0, 0.018, 0.045, 0.075, 0.105, 0.14, 0.18, 0.23, 0.3, 0.4, 0.51, 0.62, 0.74, 0.87, 1] if near else [0, 0.06, 0.13, 0.24, 0.5, 0.78, 1])
    u = np.array([1, 0.87, 0.6, 0.35, 0.16, 0.06, 0] if near else [1, 0.6, 0.18, 0])
    for side in (1, -1):
        for over, share in ((True, t), (False, u)):
            X, T = np.meshgrid(x, share, indexing="ij")
            S = lead(X) + (trail(X) - lead(X)) * T
            S[0, S[0] < 0.01] = 0
            q = np.stack([side * X, Y(S), skin(X, S, over)], -1)
            if near:  # The published length runs to the tips of the outer edge.
                assert abs(S.max() - 69) < 0.01
            patch = P["top" if over else "under"]
            body.sheet(q, patch.uv(side * X if over else X, S), (0, 0, 1 if over else -1), 0.3, 50, new=side == 1 and over)

    for side in (1, -1):
        engine = frame.part("intake" if side > 0 else "intake, left", kit.on(1))
        rows = np.array([(20.2, 4.7, 2.75), (22, 4.8, 2.8), (27, 4.8, 2.65), (34, 4.6, 2.1), (41, 4.2, 1.35), (47.5, 3.7, 0.45), (49, 3.6, -0.3)] if near else [(20.2, 4.7, 2.75), (28, 4.8, 2.6), (40, 4.3, 1.4), (49, 3.6, -0.3)])
        v = np.linspace(-1, 1, 13 if near else 5)
        round_ = np.clip(1 - np.abs(v) ** 3.4, 0, 1) ** 0.6
        s, w, h = rows.T[..., None]
        S = s + 0 * v
        # The mouth is cut in a W: two teeth forward, over each half of the duct, as the drawings show.
        teeth = 1.6 * (1 - np.abs(np.abs(v) - 0.5) * 2)
        S[0] -= teeth
        S[1] -= teeth * 0.3
        X = side * 13 + w * v
        base = skin(np.abs(X), S, True)
        Z = np.maximum(base - 0.25, base * 0.35 + 0.55) * (1 - round_) + (np.where(S > 46, base, 1.25) + h) * round_
        Z = np.where(np.abs(v) == 1, base - 0.3, Z)
        q = np.stack([X, Y(S), Z], -1)
        across = v * 5 + 0 * S
        engine.sheet(q, P["cowl"].uv(S, across), (0, 0, 1), 0.3, 50)
        mouth = q[0]
        # Its lip, then the duct going down and dark.
        inner = mouth - np.stack([0.32 * np.sign(v) * (np.abs(v) > 0.8), 0 * v, 0.42 * round_], -1)
        engine.sheet(np.stack([mouth, inner]), P["lip"].uv(np.full((2, len(v)), 0.5), np.full((2, len(v)), 0.5)), (0, 1, 0), 0.35, 40)
        floor = np.stack([X[0], Y(S[0]), base[0] + 0.05], -1)
        ring_ = np.concatenate([inner[1:-1], floor[::-1][1:-1]])
        hollow(engine, ring_, (0, -1, -0.12), 5.5 if near else 1.2, P["pit"], 0.8)

    for side in (1, -1):  # The split drag rudders, whose upper halves open a little as it rides.
        lid = frame.part("drag rudder" if side > 0 else "drag rudder, left", kit.on(12 if side > 0 else 13), own=True)
        far_ = np.array([57.5, 65.0, 72.5])
        q = np.array([[(side * a, Y(trail(a) - d), skin(np.array([a]), np.array([trail(a) - d]), True)[0] + 0.09) for a in far_] for d in (7.0, 3.5, 0.35)])
        uv = P["lid"].uv(np.abs(q[..., 0]), Y(q[..., 1]))
        for way in (1, -1):
            lid.sheet(q - [0, 0, 0.02 * (way < 0)], uv, (0, 0, way), 0.3, 30, dark=1.0 if way > 0 else 0.6)

    doors = frame.part("bay doors", lambda p: kit.on(6)(p) + (p[:, :1] > 0) * np.eye(8, dtype="u1")[0], own=True)
    line = np.array([0.05, 3.6, DOOR[0]])
    for side in (1, -1):
        q = np.array([[(side * a, Y(s), skin(np.array([a]), np.array([s]), False)[0] - 0.1) for a in line] for s in (18.5, 42)])
        for way in (1, -1):
            doors.sheet(q - [0, 0, 0.04 * way], P["door"].uv(*np.broadcast_arrays(np.array([[18.5], [42]]), line[None])), (0, 0, -way), 0.25, 30)
    q = np.array([[(a, Y(s), skin(np.array([abs(a)]), np.array([s]), False)[0] - 0.04) for a in (-6.6, -3.3, 0, 3.3, 6.6)] for s in (19, 41.5)])
    body.sheet(q, P["pit"].uv(np.full((2, 5), 0.95), np.full((2, 5), 0.5)), (0, 0, -1), 0, 60, 0.5)
    for n, at in enumerate(BOMBS):
        kit.bomb(frame.part("bombs", kit.on(8 + n), own=True), P["bomb"], at, 10.5, 2.2, 10 if near else 4, near)
    return frame


# ---- paint ----
BASE, DARK, PALE = rgb(102, 101, 103), rgb(78, 77, 80), rgb(160, 156, 152)


def paint(sheet):
    for k, patch in P.items():
        a, b = patch.grid()
        if k == "pit":
            pit_paint(sheet, patch, rgb(54, 55, 60))
            continue
        c = np.broadcast_to(BASE, (*a.shape, 3)).copy()
        if k == "top":
            x, s = np.abs(a), b
            fill = lambda c, pts, colour, t: mix(c, colour, t * inside(x, s, pts))
            along = lambda x0, x1, d: [(x0, lead(x0) + d), (x1, lead(x1) + d)]
            saw = [tuple(q) for q in SAW]
            # The moving surfaces along the trailing edge, a shade darker, and the band of the leading edge.
            back = [(13.1, 51.2), (23.2, 57.8), (44.3, 42.3), (69, 59.4)]
            c = fill(c, saw[1:] + back[::-1], DARK, 0.62)
            c = fill(c, [(0, 60.6), (8.7, 60.4), (0, 66.9)], DARK, 0.5)
            c = fill(c, along(0, 86, -1) + along(0, 86, 3.4)[::-1], DARK, 0.5)
            panel = [(30, 28.5), (44.3, 38.4), (30, 48.9), (22, 43.2), (22, 34)]
            c = fill(c, panel, PALE, 0.13)
            c = worn(c, a, s * 1.2, 51, 0.065)
            c = c * (1 + 0.12 * (noise(a * 0.55, s, 11, 60) - 0.5))[..., None]
            lines = [along(0, 84.5, 3.4), back, [(69, 59.4), (77, 66.1)], [(57.5, trail(57.5) - 0.2), (57.5, 51.4)], [(34, 50.0), (34, 56.4)], [(44.3, 42.3), (44.3, 49)], [(50.8, 46.9), (50.8, 53.5)],
                     [(8.7, 15), (8.7, 60.4)], [(8.7, 60.4), (0, 60.6)], [(18.2, 24), (18.2, 54)], [(8.7, 60.4), (13.1, 57.5)], panel + panel[:1],
                     [(18.2, 26), (24.5, 30.4), (24.5, 44.2), (18.2, 48.6)], [(30, 28.5), (30, 24)], [(52, 39.5), (66, 49.2), (66, 53.4), (52, 43.7), (52, 39.5)],
                     [(0, 17), (6.8, 17)], [(0, 27.5), (7.8, 27.5)], [(0, 39), (8.6, 39)], [(0, 50), (8.6, 50)], [(3.2, 17), (3.2, 60.4)]]
            lines += [[(q, lead(q)), (q + 1.5, lead(q) + 3.4)] for q in (9, 18, 27.5, 37, 46.5, 56, 65.5, 75)]
            c = seam(c, x, s, lines, 0.5, 0.105, 0.2)
            # Worn pale tape along the edges.
            rim = np.minimum(far(x, s, [(0, 0), (86, 59.4)]) * 0.9, far(x, s, saw))
            c = mix(c, PALE, (0.45 + 0.5 * noise(a, s, 3, 8)) * smooth(1.7 - rim / 0.24))
            # Behind each engine the skin is a sunken, scorched trough that opens in a V.
            c = mix(c, rgb(42, 40, 41), 0.92 * smooth(1.4 - far(x, s, [(13, 51), (13, 56)]) / 2.2) * inside(x, s, [(8.9, 47), (17.1, 47), (17.1, 58), (13.1, 57.0), (8.9, 58)]))
            c = seam(c, x, s, [[(9.2, 46.8), (13.1, 50.2), (17, 46.8), (16.4, 57.2)], [(9.2, 46.8), (9.8, 57.2)]], 0.4, 0.13, 0.3)
            for q in (20, 24.5, 31, 35, 44):
                c = seam(c, x, s, [[(0, q - 0.75), (0.8, q), (0, q + 0.75)]], 0.6, 0.07)
            # Four large panes wrapped round the front of the hump.
            for pts in ([(0.16, 3.9), (0.16, 7.2), (2.0, 8.0), (3.1, 5.7), (1.7, 4.4)], [(3.4, 6.1), (2.35, 8.4), (3.5, 10.6), (4.35, 13.9), (5.7, 13.9), (4.9, 9.2)]):
                c = mix(c, rgb(156, 154, 152), 0.9 * smooth(1.8 - far(x, s, pts, True) / 0.2))
                light = smooth((8.6 - s) / 5) * 0.6 + 0.35 * np.exp(-(((a + 1.4 + 0.25 * (s - 6)) / 0.5) ** 2))
                c = np.where(inside(x, s, pts)[..., None], mix(rgb(17, 21, 26), rgb(118, 142, 158), light), c)
        elif k == "cowl":
            c = seam(worn(c, a, b * 1.5, 55, 0.07), a, np.abs(b), [[(24.5, 0), (24.5, 6)], [(31, 0), (31, 6)], [(40, 0), (40, 6)], [(24.5, 2.5), (47, 2.0)]], 0.52, 0.09, 0.2)
            for q in (28, 35):
                c = seam(c, a, np.abs(b), [[(q - 0.8, 2.2), (q, 1.4), (q + 0.8, 2.2), (q, 3.0), (q - 0.8, 2.2)]], 0.6, 0.06)
            c = mix(c, rgb(48, 46, 47), 0.75 * smooth((a - 45) / 3))
        elif k == "under":
            c = worn(c * 0.82, a, b, 57, 0.12)
            c = seam(c, a, b, [[(0, 3.4), (84, lead(84) + 3.4)], [(8.7, 14), (8.7, 46)], [(18, 20), (18, 46)], [(18, 46), (0, 46)]], 0.55, 0.2)
        elif k == "lid":
            c = seam(worn(c * 0.94, a, b, 59, 0.07), a, b, [[(65, 40), (65, 80)]], 0.5, 0.09)
            c = mix(c, PALE, 0.6 * smooth(1.6 - far(a, b, [(44.3, 49.0), (73.1, 69.0)]) / 0.3))
        elif k == "door":
            c = seam(worn(c * 0.72, a, b, 61, 0.12), a, b, [[(25, 0), (25, 8)], [(35, 0), (35, 8)]], 0.5, 0.1)
        elif k == "bomb":
            c = worn(np.broadcast_to(rgb(98, 102, 82), (*a.shape, 3)), a * 8, b * 6, 63, 0.12)
            c = mix(c, rgb(206, 168, 58), smooth((0.02 - np.abs(a - 0.17)) / 0.01))
        else:
            c = c * 0 + rgb(158, 158, 162)
        patch.draw(sheet, c)


class Movement(kit.Movement):
    """Two bones more than the others: the upper halves of the drag rudders at the wing tips, hinged on their front edge."""

    def __init__(self, frame):
        super().__init__(frame, ((20, 0), (52, 0)), DOOR, BOMBS)
        self.lids = None  # How far the left and the right one stand open at a time.

    def row(self, t, body, flex=(0, 0), door=0.0, bombs=None):
        out, (left, right) = super().row(t, body, flex, door, bombs), self.lids(t)
        lids = []
        for side, bone, turn in ((1, 5, right), (-1, 3, left)):
            ends = [self.map((side * a, Y(trail(a) - 7.0), 0.6)) for a in (57.5, 72.5)]
            axis = (ends[1] - ends[0]) / np.linalg.norm(ends[1] - ends[0])
            cross = np.array([[0, -axis[2], axis[1]], [axis[2], 0, -axis[0]], [-axis[1], axis[0], 0]])
            t = -np.radians(turn) * side  # Its free edge goes up.
            lids.append(kit.after(out[bone], kit.about(np.eye(3) + np.sin(t) * cross + (1 - np.cos(t)) * cross @ cross, ends[0])))
        return np.array([*out, *lids])


def movement(frame):
    m = Movement(frame)
    # A tailless wing steers with these: they open against the way it is to turn, and both together to slow it.
    pulse = lambda t, at: 40 * np.exp(-(((t - at) / 0.09) ** 2)) * smooth(t / 0.06) * smooth((1 - t) / 0.06)
    m.lids = lambda t: (pulse(t, 0.8), pulse(t, 0.13))
    #                 time, bank, down, yaw, aside, up, wings
    strike = m.strike([(0, 0, 0, 0, 0, 0, 0), (0.14, 12, 2, -3, 0.8, -0.2, 2), (0.28, 2, 2.5, -1, 0.7, -0.4, 0.5), (0.36, 0, 0.5, 0, 0.4, -0.3, 0), (0.46, 0, -1.2, 0, 0.2, 0.4, 2.5),
                       (0.6, 0, -1.5, 0, 0.1, 0.8, 0.5), (0.78, -10, -2, 3, -0.7, 0.5, 2), (0.91, -3, -0.5, 1, -0.2, 0.1, 0.5), (1, 0, 0, 0, 0, 0, 0)], 88, 0.055, ahead=4.5)
    m.lids = lambda t: (30 * smooth(t / 0.5), 55 * smooth(t / 0.3))
    #             time, bank, down, yaw, aside, up, left wing, right wing
    fall = m.fall([(0, 0, 0, 0, 0, 0, 0, 0), (0.1, -6, -5, 3, -0.3, 0.4, 1, 4), (0.28, 6, 1, 6, 0, -0.3, 3, 2), (0.55, 19, 12, 16, 0.8, -3.4, 4, 4), (0.8, 30, 20, 25, 1.2, -9.0, 4, 5),
                   (0.9, 26, 16, 27, 1.2, -8.8, -3, 9), (1, 27.5, 17, 27, 1.2, -9.2, 0.5, 7)])
    m.lids = lambda t: (9 + 8 * np.sin(2 * np.pi * (t + 0.1)), 9 - 8 * np.sin(2 * np.pi * (t + 0.1)))
    return strike, fall, m.idle(4.2, 0.28, 1.2)


if __name__ == "__main__":
    frame = make(True)
    out = Path(sys.argv[sys.argv.index("--out") + 1]) if "--out" in sys.argv else jets.PACKS
    kit.build("stealth-bomber", make, TABLE, paint, BASE, SIZE, movement(frame), stand="jet-bomber", out=out)
