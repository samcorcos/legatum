"""Build the 3D map's Mechanised Infantry: `assets/tabletop/unit-carrier/`. Run from the repository root with Python, NumPy and Pillow.

    python3 tools/art/carrier/build.py             write the pack
    python3 tools/art/carrier/build.py --check     rebuild it in memory and compare it with the pack
    python3 tools/art/carrier/build.py --out DIR   write it somewhere else

The vehicle's shapes and paint are numbers in this file; `tools/art/tabletop/units/bake.py` says how they become a pack. The soldier
is the body of the shipped Infantry, posed again on the ramp. That pack, and this one's own motion, are read from Git at a pinned
commit, so a second run gives the same files. `hinge.py` measures that the ramp stays on its hinge.
"""
import argparse
from io import BytesIO
import json
import math
from pathlib import Path
import sys

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "tabletop/units")]
import bake  # noqa: E402
import hinge  # noqa: E402
import wheels  # noqa: E402
from bake import AHEAD, CORNER, FAR, NEAR, OUT, STONE, WHOLE, Body, Flat, Patch, Tread, mix, noise3, turned  # noqa: E402

SOURCE = wheels.SOURCE
PACK = bake.ROOT / "assets/tabletop/unit-carrier"
SIZE, QUALITY = (1024, 640), 90

# Heights count from the top of the stone, as in bake.py.
R, HALF, TRACK = 3.265, 1.42, 7.1
AXLES = (-8.1136, -1.1176, 5.8784, 12.8744)
HUB = [(0.56 * R, 1.2), (0.5 * R, 0.8), (0.31 * R, 0.85), (0.28 * R, 1.25), (0.15 * R, 1.35), (0.12 * R, 1.55), (0, 1.6)]
REAR, SILL, DOOR = -11.748, 6.2110 - STONE, 4.092

# The ramp. `down` runs from the hinge to the toe, `up` stands on it.
SLOPE = np.radians(28)
LONG, WIDE, THICK, TOE, TREAD = 7.0, 8.0, 0.5, 0.1, 0.14
down = np.array([0, -np.cos(SLOPE), -np.sin(SLOPE)])
up = np.array([0, -np.sin(SLOPE), np.cos(SLOPE)])
HINGE = np.array([0, REAR, SILL])
SLANT = np.stack([[1, 0, 0], down, up], 1)  # across, along and off the ramp


# ---------------------------------------------------------------- the vehicle

SIDE = [(5.0, 3.35), (7.7, 5.9), (8.6, 7.15), (6.0, 12.75), (5.5, 13.1)]  # half of the hull's outline: x, z


def outline(half):
    return [(x, z) for x, z in half] + [(-x, z) for x, z in half[::-1]]


def bead(b, p, q, r=0.16, mat="paint"):
    """A weld or worn edge along a line. Only the paint is taken from it."""
    p, q = np.asarray(p, float), np.asarray(q, float)
    way = q - p
    long = np.linalg.norm(way)
    y = way / long
    x = np.cross(y, [0.13, 0.2, 1])
    x /= np.linalg.norm(x)
    b.box((r * 2, long, r * 2), (p + q) / 2, WHOLE, mat, r * 0.6, np.stack([x, y, np.cross(x, y)], 1))


def hull(b, fine):
    whole = fine == WHOLE
    rows = [(REAR, SIDE), (11.5, SIDE), (15.3, [(4.9, 3.5), (7.4, 5.9), (8.2, 7.1), (6.3, 10.6), (5.7, 10.85)]),
            (17.7, [(4.4, 5.6), (5.6, 6.2), (6.1, 7.0), (5.8, 7.7), (5.4, 7.8)])]
    skin = np.array([[[x, y, z] for x, z in outline(h)] for y, h in rows])
    b.loft(skin[::-1], crease=20, wrap=True)
    nose = skin[-1]
    b.mesh(nose, [(0, k + 1, k) for k in range(1, len(nose) - 1)], crease=20)
    # The skirt's teeth between the wheels.
    ends = [REAR + 0.05] + [(a + c) / 2 for a, c in zip(AXLES, AXLES[1:])] + [16.2]
    for k, y in enumerate(ends):
        for s in (-1, 1):
            wide = 1.55 if 0 < k < 4 else 1.0
            v = np.array([[s * 7.75, y - wide, 6.0], [s * 7.75, y + wide, 6.0], [s * 7.35, y + 0.45, 4.6], [s * 7.35, y - 0.45, 4.6]])
            f = np.array([(0, 1, 2), (0, 2, 3)])
            b.mesh(v, f if s > 0 else f[:, ::-1], crease=20)
    for y in AXLES:
        b.box((12.0, 1.0, 1.0), (0, y, R), fine, "dark", chart="green")
    # The rear plate round the opening, and the room behind it.
    door = [(DOOR, SILL), (DOOR, 10.4), (3.3, 11.6)]
    ring = [(-x, z) for x, z in outline(SIDE)] + [(x, z) for x, z in door] + [(-x, z) for x, z in door[::-1]]
    ring = ring[::-1]
    area = sum(a[0] * c[1] - c[0] * a[1] for a, c in zip(ring, ring[1:] + ring[:1]))
    ring = ring if area > 0 else ring[::-1]
    f = np.array(bake.ears(np.array(ring)))
    b.mesh(np.array([[x, REAR, z] for x, z in ring]), f, crease=20, chart="rear")
    deep = REAR + 8
    room = np.array([[[x, y, z] for x, z in outline(door)] for y in (REAR, deep)])
    inner = Body()
    inner.loft(room[::-1], "paint", 20, True, "inside")
    inner.mesh(room[1], [(0, k + 1, k) for k in range(1, 5)][:4], "dark", 20, "inside")
    b.take(inner)
    for s in (-1, 1):
        b.box((1.5, 7.0, 0.4), (s * 3.3, REAR + 4.2, SILL + 2.3), fine, chart="green")
        # The frame stands proud of the plate, with a lamp on each wing.
        b.box((0.6, 0.55, 7.0), (s * (DOOR + 0.42), REAR - 0.1, SILL + 3.55), fine)
        b.box((1.7, 0.4, 1.0), (s * 6.3, REAR - 0.15, 8.2), fine, "dark", chart="rear")
        b.box((1.3, 0.3, 0.65), (s * 6.3, REAR - 0.32, 8.2), fine, "red", chart="rear")
    b.box((7.2, 0.6, 0.6), (0, REAR - 0.1, 11.9), fine)
    top(b, fine)
    front(b, fine)
    if whole:
        for s in (-1, 1):
            a = [np.array([s * x, y, z]) for y, h in rows for x, z in h]
            for k in range(3):
                for j in (1, 2, 3):
                    bead(b, a[k * 5 + j], a[k * 5 + 5 + j], 0.13 if j == 2 else 0.09)
            for j in range(1, 3):
                bead(b, a[5 + j], a[6 + j], 0.1)
                bead(b, a[10 + j], a[11 + j], 0.1)

            def on(y, z):
                """A place on the long slope of the side."""
                return np.array([s * (8.6 - (z - 7.15) * 2.6 / 5.6), y, z])
            tilt = turned(1, -s * math.degrees(math.atan2(2.6, 5.6)))
            for y in (-6.3, -0.4, 6.0):
                for d in (-0.06, 0.06):
                    bead(b, on(y + d, 7.4), on(y + d, 12.5), 0.05, "dark" if d < 0 else "paint")
            for y in np.arange(-11, 11.4, 1.18):
                b.box((0.2, 0.26, 0.26), on(y, 7.6), fine, "steel", 0.08, tilt)
            # A door in the side, its grips, a shovel and a jerrycan rack.
            b.box((0.3, 4.4, 4.0), on(2.7, 10.0), fine, bevel=0.12, turn=tilt)
            b.box((0.6, 1.0, 0.25), on(3.9, 10.2), fine, "steel", 0.08, tilt)
            for z in (8.9, 11.2):
                b.box((0.5, 0.7, 0.4), on(0.6, z), fine, "steel", 0.1, tilt)
            b.box((0.34, 5.0, 0.26), on(-3.4, 9.0), fine, "wood", 0.1, tilt)
            b.box((0.34, 1.3, 0.9), on(-6.0 + 0.2, 9.0), fine, "steel", 0.15, tilt)
    for s in (-1, 1) if fine else ():
        # Grab rails and vision blocks along the slope.
        tilt = turned(1, -s * math.degrees(math.atan2(2.6, 5.6)))
        for y in (-9.0, -3.4, 8.6):
            x = 8.6 - (11.3 - 7.15) * 2.6 / 5.6
            b.box((0.5, 1.5, 0.75), (s * (x + 0.1), y, 11.3), fine, turn=tilt)
            b.box((0.2, 1.1, 0.42), (s * (x + 0.36), y, 11.35), fine, "glass", turn=tilt, chart="pane")


def top(b, fine):
    whole = fine == WHOLE
    for x, y, w, long in ((-2.7, -8.2, 4.2, 4.4), (2.7, -8.2, 4.2, 4.4), (-2.7, -2.9, 4.2, 4.6), (2.7, -2.9, 4.2, 4.6), (-3.3, 9.2, 2.6, 2.8)):
        b.box((w, long, 0.5), (x, y, 13.2), fine, bevel=0.14)
        if fine:
            b.box((1.3, 0.3, 0.4), (x, y - long * 0.22, 13.55), fine, "steel", 0.08)
        if whole:
            for d in (-0.3, 0.3):
                b.box((0.7, 0.45, 0.4), (x + d * w, y + long / 2, 13.35), fine, "steel", 0.1)
    # The louvres over the engine.
    b.box((3.6, 3.6, 0.35), (2.9, 9.3, 13.15), fine, "dark" if whole else "paint", chart="top")
    if whole:
        for y in np.arange(7.8, 11, 0.55):
            b.box((3.3, 0.26, 0.3), (2.9, y, 13.35), fine, bevel=0.06, turn=turned(0, 20))
    # The turret: eight-sided, with a pane in most sides, a hatch and a short gun.
    at, n = np.array([0, 3.4, 0]), 8
    rings = [(3.55, 12.9), (3.55, 13.5), (3.3, 13.75), (3.05, 14.9), (2.5, 15.75), (0, 15.9)]
    b.round(rings if fine else [rings[k] for k in (0, 2, 3, 4, 5)], n, at, crease=20, start=math.pi / 8)
    for k in range(n) if fine else ():
        a = turned(2, k * 45 + 0.0)
        if k != 2:
            b.box((0.4, 1.7, 0.85), at + a @ [3.05, 0, 14.35], fine, turn=a)
            b.box((0.2, 1.3, 0.5), at + a @ [3.23, 0, 14.4], fine, "glass", turn=a, chart="pane")
    b.round([(1.45, 15.7), (1.45, 16.25), (1.1, 16.5), (0, 16.55)] if fine else [(1.4, 15.7), (1.3, 16.4), (0, 16.5)],
            16 if whole else 8 if fine else 6, at + [-0.3, -0.3, 0])
    b.box((1.7, 1.8, 1.25), at + [0, 3.6, 14.4], fine)
    barrel = [(0.5, 0), (0.5, 1.6), (0.32, 1.8), (0.32, 6.4), (0.48, 6.45), (0.48, 7.4), (0, 7.4)]
    b.round(barrel if fine else [barrel[k] for k in (0, 5, 6)], 12 if whole else 6 if fine else 4, at + [0, 4.3, 14.6], turned(0, 9) @ AHEAD, "dark", chart="iron")
    if fine:
        # The aerial's foot, and a stowed roll behind the turret.
        b.round([(0.4, 0), (0.25, 0.8), (0.1, 0.9), (0.05, 5.0)], 5, (4.9, 5.4, 12.9), mat="dark", chart="iron")
        b.round([(0, -2.3), (0.75, -2.2), (0.75, 2.2), (0, 2.3)], 12 if whole else 7, (0, -0.6, 13.75), OUT, "cloth", chart="canvas")


def front(b, fine):
    whole = fine == WHOLE
    way = math.degrees(math.atan2(10.85 - 7.8, 17.7 - 15.3))
    for s in (-1, 1):
        b.box((1.5, 0.9, 1.2), (s * 5.1, 17.0, 8.9), fine)
        b.round([(0.48, 0), (0, 0.15)], 12 if whole else 7 if fine else 5, (s * 5.1, 17.46, 8.9), AHEAD, "lamp", chart="front")
        if fine:
            b.solid(bake.tank.ring(0.5, 0.17, 9 if whole else 5), "steel", (s * 3.0, 17.8, 6.3), turned(2, 90), "iron")
    # The driver's blocks across the glacis.
    for x in (-2.6, 0, 2.6) if fine else ():
        b.box((2.1, 0.9, 0.8), (x, 13.6, 12.1), fine, turn=turned(0, -30))
        b.box((1.7, 0.2, 0.45), (x, 14.02, 12.0), fine, "glass", turn=turned(0, -30), chart="pane")
    if whole:
        b.box((9.4, 0.3, 2.2), (0, 16.4, 9.55), fine, bevel=0.1, turn=turned(0, 90 - way))
        for x in (-3.6, 0, 3.6):
            b.box((0.5, 0.4, 2.0), (x, 16.5, 9.7), fine, "steel", 0.1, turned(0, 90 - way))


def ramp(b, fine):
    whole, near = fine == WHOLE, fine != FAR
    flat = Body()
    half = WIDE / 2
    side = [(-0.2, 0), (LONG, 0), (LONG, -TOE), (-0.2, -THICK)]
    slab = Body()
    slab.slab(side, -half, half)
    slab.rows["ring"] = [np.full(len(r), -1) for r in slab.rows["ring"]]
    flat.take(slab)
    treads = 9 if whole else 7 if near else 5
    for k in range(treads):
        flat.box((WIDE - 1.2, 0.42 if near else 0.5, TREAD), (0, 0.9 + k * (LONG - 1.5) / (treads - 1), TREAD / 2), fine)
    for s in (-1, 1):
        flat.box((0.42, LONG - 0.2, 0.34), (s * (half - 0.21), LONG / 2 + 0.1, 0.17), fine)
        if whole:
            for y in np.arange(0.8, LONG, 1.1):
                flat.box((0.2, 0.2, 0.1), (s * (half - 0.21), y, 0.36), fine, "steel", 0.05)
    b.take(flat, HINGE, SLANT)
    for s in (-1, 1):
        # A strut from the door frame to the rim.
        a = np.array([s * (half + 0.12), REAR - 0.2, SILL + 4.4])
        c = HINGE + SLANT @ [s * (half - 0.02), 4.3, 0.3]
        way = (c - a) / np.linalg.norm(c - a)
        frame = np.stack([np.cross(way, [1, 0, 0]), way, [1, 0, 0]], 1)
        b.box((0.34, np.linalg.norm(c - a), 0.34), (a + c) / 2, fine, "steel", turn=frame, chart="iron")
        if fine:
            b.box((0.5, 0.55, 0.6), a, fine, "steel", chart="iron")
            b.box((0.5, 0.7, 0.5), c, fine, "steel", chart="iron")
    rod = Body()
    n = 8 if near else 6
    rod.round([(0, -half), (0.3, -half), (0.3, half), (0, half)], n, HINGE + [0, -0.05, -0.2], OUT, "steel", chart="iron")
    rod.rows["ring"] = [np.full(len(r), -1) for r in rod.rows["ring"]]
    b.take(rod)


# ---------------------------------------------------------------- the soldier

SIZE_MAN = 0.305  # from the Infantry's own size to the ramp's
TORSO, HEAD = (1, 2, 3, 4), (5, 6)
LIMBS = {"arm": ((7, 8, 9), (13, 14, 15)), "leg": ((10, 11, 12), (16, 17, 18))}
# The pieces that are body and clothes, by the bones they hang on. The helmet, pack, pouches, rifle and grenade stay behind.
CLOTHES = {TORSO: "cloth", HEAD: "skin", (1, 10, 16): "cloth", (16, 17, 18): "cloth", (10, 11, 12): "cloth",
           (4, 7, 8): "cloth", (4, 13, 14): "cloth", (7, 8): "cloth", (13, 14): "cloth",
           (8, 9): "skin", (14, 15): "skin", (11, 12): "boot", (17, 18): "boot"}


def on_ramp(across, along, lift=0.0):
    return HINGE + [across, 0, 0] + along * down + lift * up


def unit(a):
    a = np.asarray(a, float)
    return a / np.linalg.norm(a, axis=-1, keepdims=True)


def joints(q):
    """Two bones agree on where their joint is in every pose, which finds the joint."""
    out = {}
    for a, b in ((4, 5), (4, 7), (7, 8), (8, 9), (1, 10), (10, 11), (11, 12), (4, 13), (13, 14), (14, 15), (1, 16), (16, 17), (17, 18)):
        d = (q[:, a] - q[:, b]).astype(float)
        out[b] = np.linalg.lstsq(d[:, :, :3].reshape(-1, 3), -d[:, :, 3].ravel(), rcond=None)[0]
        assert np.abs(d[:, :, :3] @ out[b] + d[:, :, 3]).max() < 1e-4
    return out


def frame(way, ref):
    a = unit(way)
    b = unit(ref - (ref @ a) * a)
    return np.stack([a, b, np.cross(a, b)], 1)


def about(turn, here, there):
    return np.hstack([turn, (there - turn @ here)[:, None]])


def at(m, p):
    return m[:, :3] @ p + m[:, 3]


def reach(m, J, chain, body, goal, pole, rest):
    """Bend one limb so its far joint meets `goal`, its middle joint toward `pole`."""
    a, b, c = (J[k] for k in chain)
    top = at(m[body], a)
    one, two = np.linalg.norm(b - a), np.linalg.norm(c - b)
    gap = goal - top
    far = np.linalg.norm(gap)
    assert far < 0.999 * (one + two), f"limb {chain} is {far / (one + two):.3f} of its reach"
    along = (one**2 - two**2 + far**2) / (2 * far)
    aside = unit(pole - (pole @ gap) * gap / far**2)
    knee = top + along * gap / far + np.sqrt(one**2 - along**2) * aside
    m[chain[0]] = about(frame(knee - top, aside) @ frame(b - a, rest).T, a, top)
    m[chain[1]] = about(frame(goal - knee, aside) @ frame(c - b, rest).T, b, knee)


def turning(axis, degrees):
    x, y, z = unit(axis)
    t = np.radians(degrees)
    k = np.array([[0, -z, y], [z, 0, -x], [-y, x, 0]])
    return np.eye(3) + np.sin(t) * k + (1 - np.cos(t)) * k @ k


SOLE = 2.9
FORWARD = np.array([0, 1.0, 0])
# How far down the ramp each ankle is, and how far across from its middle.
STEPS = {18: (4.3, 0.75), 12: (1.75, -0.75)}


def stance(J, march):
    """Every bone of the soldier, in his own measurements, facing +y down the ramp."""
    turn = np.diag([-1.0, -1.0, 1.0])
    origin = on_ramp(0, 0, TREAD)

    def home(p):
        return turn @ (np.asarray(p) - origin) / SIZE_MAN

    m = {}
    ankles = {}
    for foot, (along, across) in STEPS.items():
        high = J[foot][2] - SOLE
        ankles[foot] = home(on_ramp(across, along, TREAD)) + turn @ up * high
        level = np.stack([[1, 0, 0], turn @ down, turn @ up], 1)
        m[foot] = about(level, J[foot], ankles[foot])
    # The trunk comes from one row of his walk, set over the step.
    lead, back = ankles[18], ankles[12]
    lean = turning([1, 0, 0], -7)
    hips = (J[10] + J[16]) / 2
    spot = 0.5 * lead + 0.5 * back
    # As high as the lower leg allows with its knee just off straight.
    legs = np.linalg.norm(J[17] - J[16]) + np.linalg.norm(J[18] - J[17])
    low, high = 0.0, 40.0
    for _ in range(40):
        middle = (low + high) / 2
        m[1] = about(lean, hips, np.array([spot[0], spot[1], lead[2] + middle]))
        far = np.linalg.norm(at(m[1], J[16]) - lead)
        low, high = (middle, high) if far < 0.965 * legs else (low, middle)
    first = march[1, :, :3].astype(float)
    for bone in (2, 3, 4, 5, 6):
        own = march[bone].astype(float)
        m[bone] = np.hstack([m[1][:, :3] @ first.T @ own[:, :3], np.zeros((3, 1))])
        m[bone][:, 3] = at(m[1], first.T @ (own[:, 3] - march[1, :, 3]))
    # He looks out ahead, not at his feet.
    m[6] = about(m[1][:, :3] @ turning([0, 0, 1], -12) @ turning([1, 0, 0], 19), J[5], at(m[4], J[5]))
    m[5] = m[6]
    for chain in LIMBS["leg"]:
        ankle = ankles[chain[2]]
        side = 0.15 if chain[0] == 10 else -0.15
        reach(m, J, chain, 1, ankle, np.array([side, 1, 0.1]), FORWARD)
    return m


# The rifle across the chest, on the soldier's own chest: grip, then the way it points.
GRIP = np.array([-2.6, 5.9, 28.0])
AIM = unit([0.78, 0.2, -0.56])
RISE = unit(np.array([0, 0.25, 1]) - (np.array([0, 0.25, 1]) @ AIM) * AIM)
FLAT = np.cross(AIM, RISE)


def rifle(fine):
    b = Body()
    axes = np.stack([FLAT, AIM, RISE], 1)

    def bar(a, c, high, tall, wide, mat="dark", tip=0):
        b.box((wide, c - a, tall), GRIP + (a + c) / 2 * AIM + high * RISE, fine, mat, 0.12, axes @ turned(0, tip), chart="gun" if mat == "dark" else "iron")

    bar(-7.2, -5.4, 0.1, 2.5, 1.1)
    bar(-5.6, -2.2, 0.6, 1.3, 1.0)
    bar(-2.4, 3.6, 0.8, 1.9, 1.3)
    bar(3.4, 9.2, 1.0, 1.7, 1.5)
    bar(9.2, 14.4, 1.2, 0.7, 0.7, "steel")
    bar(1.4, 2.9, -1.6, 3.4, 0.9, tip=12)
    if fine:
        bar(-0.5, 0.5, -1.2, 2.4, 0.8, tip=-15)
        bar(-1.4, 2.6, 2.5, 0.7, 0.7)
        bar(8.4, 8.9, 2.3, 1.3, 0.5)
    return b


def oval(z, wide, fore, aft, sides, tilt=0.0):
    """A ring round the body, `tilt` higher at the front."""
    a = np.arange(sides) * (2 * np.pi / sides) + np.pi / sides
    y = np.where(np.sin(a) > 0, fore, aft) * np.sin(a)
    return np.stack([wide * np.cos(a), y - 0.6, z + tilt * np.clip(np.sin(a), 0, 1)], 1)


def kit(fine):
    """Armour, helmet and rifle, each on the one bone that carries it."""
    n = 28 if fine == WHOLE else 10 if fine else 8
    vest = Body()
    rows = [(23.2, 5.3, 4.5, 4.3), (24.0, 5.7, 5.0, 4.9), (28.6, 5.8, 5.4, 5.2), (31.8, 4.9, 4.0, 4.5), (33.4, 3.2, 2.3, 3.2)]
    vest.loft([oval(z, w, f, a, n) for z, w, f, a in (rows if fine else rows[1:])], "armour", 50, True, ends=(True, True))
    for x in (-3.3, 0, 3.3) if fine else ():
        vest.box((2.7, 1.7, 3.6), (x, 4.9 - 0.12 * x * x, 25.6), fine, "armour", 0.3)
        if fine == WHOLE:
            vest.box((2.8, 0.5, 0.9), (x, 5.7 - 0.12 * x * x, 26.9), fine, "armour", 0.15)
    if fine:
        vest.box((4.6, 1.8, 5.6), (0, -6.6, 28.6), fine, "armour", 0.4)
    helmet = Body()
    # A brim that dips over the ears and lifts off the brow.
    shell = [(36.6, 3.4, 3.7, 4.0, 2.9), (37.3, 3.25, 3.4, 3.9, 2.6), (40.0, 3.2, 3.4, 3.6, 0.8), (41.9, 2.4, 2.5, 2.6, 0), (42.8, 0.9, 0.9, 1.0, 0)]
    helmet.loft([oval(*r[:4], n, r[4]) for r in (shell if fine else [shell[k] for k in (0, 2, 4)])], "wood", 70, True, ends=(False, True))
    return {4: vest, 6: helmet, 0: rifle(fine)}


def source(pack):
    def read(name):
        return bake.git(SOURCE, f"assets/tabletop/{pack}/{name}")

    m = json.loads(read("manifest.json"))
    v, i = np.frombuffer(read("mesh.v"), CORNER), np.frombuffer(read("mesh.i"), "<u2").astype(int)
    s = np.frombuffer(read("skin.v"), "u1").reshape(-1, 8)
    q = np.frombuffer(read("poses.f32"), "<f4").reshape(m["poses"], m["bones"], 3, 4)
    levels = []
    for one in next(iter(m["models"].values()))["levels"]:
        (a, n), (b, k) = one["corners"], one["indices"]
        levels.append((v[a:a + n], i[b:b + k].reshape(-1, 3), s[a:a + n]))
    return m, levels, q, np.asarray(bake.Image.open(BytesIO(read("paint.webp"))).convert("RGB"), float)


def pieces(v, f):
    """Which joined-up piece each corner belongs to, by its lowest place."""
    _, at = np.unique(np.round(v["p"], 3), axis=0, return_inverse=True)
    at = at.ravel()
    label = np.arange(at.max() + 1)
    while True:
        low = label.copy()
        np.minimum.at(low, at[f].ravel(), np.repeat(label[at[f]].min(1), 3))
        if (low == label).all():
            return label[at]
        label = low


def soldier(fine, body):
    """His limbs, helmet and rifle have charts of their own, or the chest and brow behind them would take their paint."""
    _, levels, q, _ = body
    J = joints(q)
    m = stance(J, q[1])
    chest = m[4]
    # Each palm meets the rifle; the wrist stops a hand's length short of it.
    for chain, hold, pole in ((LIMBS["arm"][1], GRIP - 0.5 * RISE, [-1, -0.5, -0.9]), (LIMBS["arm"][0], GRIP + 6.6 * AIM + 0.2 * RISE, [1, -0.2, -1.0])):
        a, b, c = (J[k] for k in chain)
        palm = at(chest, hold)
        wrist = palm - 1.5 * unit(palm - at(chest, a))
        reach(m, J, chain, 4, wrist, chest[:, :3] @ np.array(pole, float), b - (a + c) / 2)
        m[chain[2]] = m[chain[1]]
    turn = np.diag([-1.0, -1.0, 1.0])
    origin = on_ramp(0, 0, TREAD)
    out, seen = {"man": Body(), "arm": Body()}, set()
    plain = {TORSO, (1, 10, 16), (16, 17, 18)}
    for number in (0, 1, 2):
        v, f, s = levels[number]
        part = pieces(v, f)
        for g in np.unique(part):
            w = part == g
            bones = tuple(int(b) for b in np.unique(s[w, :4][s[w, 4:] > 0]))
            if number != (0 if fine == WHOLE else 1 if fine and bones not in plain else 2) or bones not in CLOTHES or bones in seen:
                continue
            seen.add(bones)
            tris = f[w[f[:, 0]]][:, ::-1]
            share = s[:, 4:, None, None] / 255.0
            bend = (np.array([m.get(b, np.zeros((3, 4))) for b in range(21)])[s[:, :4]] * share).sum(1)
            p = np.einsum("nij,nj->ni", bend[:, :, :3], v["p"]) + bend[:, :, 3]
            n = unit(np.einsum("nij,nj->ni", bend[:, :, :3], v["n"][:, :3] / 127.0) + 1e-9)
            limb = "arm" if bones[-1] in (8, 9, 14, 15) else "man"
            uv = v["uv"][tris] / 65535.0 if fine == WHOLE else None
            out[limb].put(p[tris] @ turn.T * SIZE_MAN + origin, n[tris] @ turn.T, CLOTHES[bones], "", 1, uv)
    assert seen == set(CLOTHES), set(CLOTHES) - seen
    for bone, part in kit(fine).items():
        own = m[bone or 4]
        out["man" if bone == 4 else "arm"].take(part, origin + turn @ own[:, 3] * SIZE_MAN, turn @ own[:, :3] * SIZE_MAN)
    for b in out.values():
        b.rows["n"] = [unit(b.get("n"))]
    return out


# ---------------------------------------------------------------- colour

SAND, PALE_SAND = np.array([184, 148, 98.]), np.array([222, 190, 140.])
LEAF, PALE_LEAF = np.array([88, 88, 56.]), np.array([134, 130, 88.])
FIELD = np.array([104, 106, 66.])


def camouflage(p, cell=5.2, seed=130):
    """How green a place is: slanting patches with a brushed edge."""
    q = np.stack([p[..., 0] * 0.9, p[..., 1] + 0.55 * p[..., 2], p[..., 2] * 0.75 - 0.25 * p[..., 1]], -1)
    f = noise3(q, cell, seed) + 0.3 * (noise3(q, cell * 0.36, seed + 1) - 0.5) + 0.06 * (noise3(p, 0.35, seed + 2) - 0.5)
    return np.clip((f - 0.555) / 0.07 + 0.5, 0, 1)


def coat(mat, p, n, proud, free, uv):
    k = camouflage(p)[..., None]
    c = wheels.finish(mat, p, n, proud, free, p[..., 2], SAND + (LEAF - SAND) * k, PALE_SAND + (PALE_LEAF - PALE_SAND) * k)
    return np.where((mat == bake.MATS.index("wood"))[..., None], np.array([134, 96, 56.]) * (0.6 + 0.4 * free[..., None]), c)


def green(mat, p, n, proud, free, uv):
    return wheels.finish(mat, p, n, proud, free, np.full(mat.shape, 9.0), FIELD, PALE_LEAF * 1.05)


def dress(picture):
    """The soldier's colours. His face and the folds of his clothes come from the Infantry's own paint."""
    tall, wide = picture.shape[:2]

    def colour(mat, p, n, proud, free, uv):
        is_ = {m: mat == k for k, m in enumerate(bake.MATS)}
        known = np.isfinite(uv[..., 0])
        at = np.where(known[..., None], uv, 0)
        own = picture[np.clip((at[..., 1] * tall).astype(int), 0, tall - 1), np.clip((at[..., 0] * wide).astype(int), 0, wide - 1)]
        fold = np.where(known, np.clip((own @ [0.3, 0.6, 0.1]) / 78, 0.55, 1.5), 1.0)
        k = camouflage(p, 1.15, 40)[..., None]
        c = np.array([180, 148, 102.]) * (1 - k) + np.array([112, 104, 66.]) * k
        c = c * (0.45 + 0.55 * fold)[..., None]
        c[is_["wood"]] = (np.array([154, 134, 94.]) * (1 - k) + np.array([106, 104, 68.]) * k)[is_["wood"]]
        c[is_["armour"]] = np.array([84, 86, 56.])
        skin = np.clip(own * [1.0, 0.98, 1.06] + [14, 8, 10], 0, 226)
        c[is_["skin"]] = skin[is_["skin"]]
        c[is_["boot"]] = np.array([66, 52, 38.])
        c[is_["dark"]] = np.array([44, 44, 42.])
        c[is_["steel"]] = np.array([70, 70, 68.])
        floor = np.where(is_["skin"], 0.88, 0.5)
        c = c * (floor + (1 - floor) * np.clip(free, 0, 1) ** 0.8)[..., None]
        soft = ~is_["skin"]
        c = np.where(soft[..., None], mix(c, c * 1.35 + 12, np.clip((proud - 0.02) / 0.12, 0, 1) * 0.6), c)
        return np.where(soft[..., None], mix(c, c * 0.5, np.clip((-proud - 0.02) / 0.15, 0, 1) * 0.55), c)
    return colour


# ---------------------------------------------------------------- the whole

def charts():
    x, y, z = np.eye(3)
    car = [Flat("left", y, -z, x, (-12.3, -14.2), (18.2, -2.6), 10.5), Flat("right", -y, -z, -x, (-18.2, -14.2), (12.3, -2.6), 10.5),
           Flat("top", y, x, z, (-12.3, -8.8), (18.2, 8.8), 10.5), Flat("front", -x, -z, y, (-8.8, -16.7), (8.8, -2.6), 8),
           Flat("rear", x, -z, -y, (-8.8, -16.7), (8.8, -2.6), 9.5)]
    board = [Flat("ramp", [1, 0, 0], down, up, (-4.3, 11.2), (4.3, 18.9), 13)]
    board[0].low = np.array([-4.3, HINGE @ down - 0.4])
    foot = on_ramp(0, 2.8)
    low, high = foot[2] - 1.6, foot[2] + 13
    men = {who: [Flat(who + " " + way, u, -z, w, (a, -high), (c, -low), 15) for way, u, w, a, c in (
        ("fore", x, -y, -3.2, 3.2), ("back", -x, y, -3.2, 3.2), ("left", y, x, REAR - 6.6, REAR + 1.6), ("right", -y, -x, -REAR - 1.6, -REAR + 6.6))]
        for who in ("man", "arm")}
    wheel = [Flat("disc", y, -z, x, (-R - 0.1, -R - 0.1), (R + 0.1, R + 0.1), 15, both=True), Tread("tread", 7, HALF, (72, 36))]
    plain = [Patch("green", "paint", (70, 70)), Patch("inside", "paint", (70, 70)), Patch("iron", "steel", (40, 40)), Patch("gun", "dark", (40, 40)),
             Patch("pane", "glass", (26, 26)), Patch("canvas", "cloth", (50, 40))]
    return car, board, men, wheel, plain


def vehicle(fine, sets, body):
    car, board, men, wheel, plain = sets
    b, frame, tail, one = Body(), Body(), Body(), bake.tyre(fine, R, HALF, HUB, 14)
    hull(frame, fine)
    ramp(tail, fine)
    man = soldier(fine, body)
    if fine != WHOLE:
        frame.lay(car + plain)
        tail.lay(board + plain)
        one.lay(wheel)
        for who, part in man.items():
            part.lay(men[who] + plain)
    for part in (frame, tail, *man.values()):
        b.take(part)
    for k, y in enumerate(AXLES):
        for s in (0, 1):
            w = Body()
            w.take(one, (TRACK, y, R), bone=2 + k, ring=1 + 2 * k + s)
            b.take(w, mirror=bool(s))
    return b, frame, tail, man, one


def build():
    sets = charts()
    car, board, men, wheel, plain = sets
    every = car + board + men["man"] + men["arm"] + wheel + plain
    print(f"sheet {bake.stack(every, SIZE, 256):.0%} full")
    body = source("unit-infantry")
    whole, frame, tail, man, one = vehicle(WHOLE, sets, body)
    solid, here = whole.get("p"), (np.eye(3), np.zeros(3))
    flat = np.array([[0, 0, -1], [0, 1, 0], [1, 0, 0]], float)

    def wheel_paint(mat, p, n, proud, free, uv):
        return wheels.finish(mat, p, n * [1, 0, 0], proud, free, np.full(mat.shape, 4.6), np.array([120, 110, 74.]), np.array([182, 168, 124.]))

    def canvas(mat, p, n, proud, free, uv):
        return np.array([128, 116, 78.]) * (0.75 + 0.5 * noise3(p, 0.8, 50))[..., None]

    def inside(mat, p, n, proud, free, uv):
        return green(mat, p, n, proud, free, uv) * 0.6

    jobs = {c.name: (frame, coat, solid, here) for c in car}
    jobs |= {c.name: (tail, green, solid, here) for c in board}
    jobs |= {c.name: (man[who], dress(body[3]), man[who].get("p"), here) for who in men for c in men[who]}
    jobs |= {c.name: (one, wheel_paint, one.get("p") @ flat.T, (flat, np.zeros(3))) for c in wheel}
    jobs |= {c.name: (None, {"canvas": canvas, "inside": inside}.get(c.name, green), solid, here) for c in plain}
    stone = np.asarray(bake.Image.open(bake.tank.KEPT / "stone.png").convert("RGB"), float)
    picture = bake.sheet(every, SIZE, stone, jobs)
    old, _, poses, _ = source("unit-carrier")
    copies = [bake.level(k, vehicle(fine, sets, body)[0], every, SIZE, fine == NEAR) for k, fine in enumerate((NEAR, FAR))]
    files = bake.pack("carrier", copies, picture, poses, old, SIZE, QUALITY)
    for name, (gap, reach_) in zip(("near", "far"), hinge.check(json.loads(files["manifest.json"]), files)):
        print(f"{name}: hinge middle {gap:.3f} outside the ramp, hull floor at {reach_:.0%} of the rod's radius, worst of every pose")
    return files


def main():
    ask = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ask.add_argument("--check", action="store_true")
    ask.add_argument("--out", type=Path, default=PACK)
    ask = ask.parse_args()
    bake.write(build(), ask.out, ask.check)


if __name__ == "__main__":
    main()
