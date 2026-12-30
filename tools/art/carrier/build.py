"""Build the 3D map's Mechanised Infantry: `assets/tabletop/unit-carrier/`. Run from the repository root with Python, NumPy and Pillow.

    python3 tools/art/carrier/build.py             write the pack
    python3 tools/art/carrier/build.py --check     rebuild it in memory and compare it with the pack
    python3 tools/art/carrier/build.py --out DIR   write it somewhere else

The vehicle is a Piranha IIIC 8x8 with a one-man 12.7 mm turret, measured in metres from the ground and drawn SCALE map units to the
metre. `parts.json` has its published sizes with their sources; the build stops if the model is more than 5% away from one. Its shapes
and paint are numbers in this file; `tools/art/tabletop/units/bake.py` says how they become a pack. The two soldiers are the body of
the shipped Infantry, read from Git at a pinned commit and posed here. `hinge.py` measures that the ramp stays on its hinge.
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
import sizes  # noqa: E402
import wheels  # noqa: E402
from bake import AHEAD, CORNER, FAR, NEAR, OUT, STONE, WHOLE, Body, Flat, Patch, Tread, mix, noise3, turned  # noqa: E402
from wheels import Metres, ease, opens, spin, sway  # noqa: E402

SOURCE = "37189485a2d9cd6f55ad677c672ef6ca5e960454"
PACK = bake.ROOT / "assets/tabletop/unit-carrier"
SIZE, QUALITY = (1024, 1024), 84
SCALE = sizes.MEASURE["carrier"][1]
LOW = np.array([0, 0, STONE])

# Metres, y ahead. The middle of the stone lies under the middle of hull and open ramp together.
NOSE, REAR = 4.13, -3.07
R, HALF, TRACK = 0.55, 0.155, 1.11
AXLES = (2.57, 1.3, -0.46, -1.73)
HUB = [(0.6 * R, 0.125), (0.55 * R, 0.07), (0.34 * R, 0.075), (0.31 * R, 0.13), (0.17 * R, 0.14), (0.14 * R, 0.18), (0, 0.185)]
DOOR, SILL, HEAD = 0.72, 0.8, 1.94  # half the opening's width, its foot and its top
LONG, THICK, SLOPE = 1.3, 0.09, 34.5  # the ramp, and how far down it hangs as it stands
TOE = ((LONG, 0.03), (LONG - 0.1, THICK))  # length and depth of each end of the bevel
TURRET = np.array([0.18, -0.28, 2.17])
GUN = np.array([0.0, 0.5, 0.25])  # what the gun turns about, from the turret

# Bones: the stone, then these, then two soldiers, then the eight wheels, then the driver's hatch.
HULL, TOWER, BARREL, RAMP, FLASH, MEN, HATCH = 1, 2, 3, 4, 5, 6, 44
DRIVER = np.array([0.52, 1.36, 2.11])  # the middle of the hatch, at the foot of its lid


# ---------------------------------------------------------------- the vehicle

# Half of the hull's outline, from the foot up: x, z.
SIDE = [(0.55, 0.62), (0.66, 1.08), (1.27, 1.12), (1.33, 1.24), (1.13, 2.03), (1.05, 2.07)]
SHELL = [(REAR, SIDE), (1.85, SIDE),
         (3.34, [(0.55, 0.62), (0.66, 1.02), (1.25, 1.07), (1.31, 1.22), (1.19, 1.57), (1.1, 1.61)]),
         (3.4, [(0.86, 0.6), (1.0, 0.72), (1.22, 1.0), (1.3, 1.21), (1.19, 1.55), (1.1, 1.59)]),
         (4.02, [(0.82, 0.96), (0.95, 1.0), (1.14, 1.1), (1.2, 1.2), (1.14, 1.37), (1.06, 1.4)]),
         (NOSE, [(0.8, 1.08), (0.92, 1.1), (1.08, 1.15), (1.13, 1.21), (1.08, 1.31), (1.02, 1.33)])]


def outline(half):
    return [(x, z) for x, z in half] + [(-x, z) for x, z in half[::-1]]


def bead(b, p, q, r=0.03, mat="paint"):
    """A weld or worn edge along a line. Only the paint is taken from it."""
    p, q = np.asarray(p, float), np.asarray(q, float)
    way = q - p
    long = np.linalg.norm(way)
    y = way / long
    x = np.cross(y, [0.13, 0.2, 1])
    x /= np.linalg.norm(x)
    b.box((r * 2, long, r * 2), (p + q) / 2, WHOLE, mat, r * 0.6, np.stack([x, y, np.cross(x, y)], 1))


LEAN = math.degrees(math.atan2(0.2, 0.79))  # how far the sides lean in


def on(s, y, z):
    """A place on the long slope of the side."""
    return np.array([s * (1.33 - (z - 1.24) * 0.2 / 0.79), y, z])


def hull(b, lid, fine):
    whole = fine == WHOLE
    skin = np.array([[[x, y, z] for x, z in outline(h)] for y, h in SHELL])
    b.loft(skin[::-1], crease=20, wrap=True)
    nose = skin[-1]
    b.mesh(nose, [(0, k + 1, k) for k in range(1, len(nose) - 1)], crease=20)
    for s in (-1, 1):
        # The box between the second and third wheels, which carries the steps.
        x0, x1 = 0.6 * s, 1.3 * s
        o = [(0.09, 1.14), (0.75, 1.14), (0.59, 0.6), (0.25, 0.6)]
        b.slab(o, x0, x1)
    for y in AXLES if fine else ():
        b.box((1.9, 0.13, 0.13), (0, y, R), fine, "dark", chart="green")
    # The rear plate round the opening, and the room behind it with a bench along each side.
    door = [(DOOR, SILL), (DOOR, HEAD)]
    ring = [(-x, z) for x, z in outline(SIDE)] + [(x, z) for x, z in door] + [(-x, z) for x, z in door[::-1]]
    ring = ring[::-1]
    area = sum(a[0] * c[1] - c[0] * a[1] for a, c in zip(ring, ring[1:] + ring[:1]))
    ring = ring if area > 0 else ring[::-1]
    b.mesh(np.array([[x, REAR, z] for x, z in ring]), np.array(bake.ears(np.array(ring))), crease=20, chart="rear")
    room = np.array([[[x, y, z] for x, z in outline(door)] for y in (REAR, REAR + 1.9)])
    b.loft(room[::-1], "paint", 20, True, "inside")
    b.mesh(room[1], [(0, k + 1, k) for k in range(1, 3)], "dark", 20, "inside")
    for s in (-1, 1):
        if fine:
            b.box((0.28, 1.6, 0.08), (s * 0.58, REAR + 0.95, SILL + 0.45), fine, chart="green")
        # A stowage box and a lamp on each side of the door.
        b.box((0.34, 0.38, 0.76), (s * 0.92, REAR - 0.185, 1.57), fine)
        b.box((0.16, 0.04, 0.1), (s * 0.95, REAR - 0.37, 1.3), fine, "red", chart="rear")
    # The raised roof over the men.
    rows = [(REAR + 0.12, 0.97, 2.07), (REAR + 0.16, 0.94, 2.17), (0.72, 0.94, 2.17), (0.95, 0.94, 2.06)]
    b.loft([[[w, y, 2.05], [w - 0.02, y, z], [-w + 0.02, y, z], [-w, y, 2.05]] for y, w, z in rows][::-1], crease=20)
    top(b, lid, fine)
    ahead = Metres()
    front(ahead, fine)
    b.take(ahead, (0, 0.1, 0))
    if whole:
        for s in (-1, 1):
            a = [np.array([s * x, y, z]) for y, h in SHELL for x, z in h]
            for k in range(len(SHELL) - 1):
                for j in (3, 4):
                    bead(b, a[k * 6 + j], a[k * 6 + 6 + j], 0.018 if j == 3 else 0.014)
            tilt = turned(1, -s * LEAN)
            # Plates of added armour, each bolted along its edges.
            for y in (-2.0, -1.05, -0.1, 0.85, 1.75):
                for d in (-0.012, 0.012):
                    bead(b, on(s, y + d, 1.28), on(s, y + d, 2.0), 0.011, "dark" if d < 0 else "paint")
            for y in np.arange(-2.8, 1.75, 0.237):
                for z in (1.3, 1.97):
                    b.box((0.03, 0.045, 0.045), on(s, y, z), fine, "steel", 0.014, tilt)
            # The grab rail, a marker lamp and the shovel.
            b.box((0.05, 0.62, 0.045), on(s, 1.35, 1.52) + [s * 0.03, 0, 0], fine, "paint", 0.012, tilt)
            b.box((0.05, 0.08, 0.12), on(s, 1.02, 1.78), fine, "lamp", 0.015, tilt)
            b.box((0.05, 0.95, 0.045), on(s, -1.55, 1.62), fine, "wood", 0.015, tilt)
            b.box((0.05, 0.24, 0.17), on(s, -2.1, 1.62), fine, "steel", 0.02, tilt)


def top(b, lid, fine):
    whole = fine == WHOLE
    # The men's two long roof hatches, the driver's round one on the left, the engine's grille on the right.
    for x in (-0.46, 0.46):
        b.box((0.78, 1.15, 0.05), (x, REAR + 0.95, 2.18), fine, bevel=0.02)
        if whole:
            for y in (-0.42, 0.42):
                b.box((0.1, 0.16, 0.06), (x * 1.8, REAR + 0.95 + y, 2.2), fine, "steel", 0.015)
            b.box((0.2, 0.05, 0.06), (x * 0.5, REAR + 0.95, 2.22), fine, "steel", 0.015)
    skin, sides = Metres(), 24 if whole else 9 if fine else 6
    skin.round([(0.33, 2.05), (0.33, 2.11), (0.27, 2.15), (0, 2.16)] if fine else [(0.32, 2.05), (0.29, 2.14), (0, 2.15)], sides, (*DRIVER[:2], 0))
    if whole:
        b.take(skin)
    else:
        # The lid lifts off its rim, with a dark hole under it.
        opens(b, lid, skin, 2.1, "green")
        hole = Metres()
        hole.round([(0.32, 2.105), (0, 2.105)] if fine else [(0.285, 2.135), (0, 2.135)], sides, (*DRIVER[:2], 0), mat="dark", chart="gun")
        b.take(hole, ring=bake.LID)
    for a in (-38, 0, 38) if fine else ():
        t = turned(2, a)
        at = np.array([0.52, 1.36, 2.12]) + t @ [0, 0.42, 0]
        b.box((0.2, 0.1, 0.12), at, fine, turn=t)
        b.box((0.15, 0.03, 0.07), at + t @ [0, 0.05, 0.005], fine, "glass", turn=t, chart="pane")
    b.box((0.85, 0.7, 0.05), (-0.5, 1.33, 2.08), fine, "dark" if whole else "paint", chart="top")
    if whole:
        for y in np.arange(1.03, 1.65, 0.085):
            b.box((0.8, 0.05, 0.05), (-0.5, y, 2.105), fine, bevel=0.012, turn=turned(0, 20))
    # The exhaust along the right shoulder, and the aerials.
    b.box((0.2, 0.75, 0.15), (-1.03, 0.55, 2.1), fine, "steel" if whole else "paint", chart="iron")
    for x, y in ((0.86, -2.6), (-0.86, -2.6)):
        b.round([(0.05, 2.1), (0.035, 2.26), (0.014, 2.28), (0.01, 3.1)] if fine else [(0.04, 2.1), (0.012, 3.1)], 5 if fine else 3, (x, y, 0), mat="dark", chart="iron")


def front(b, fine):
    whole = fine == WHOLE
    rise = math.degrees(math.atan2(2.05 - 1.6, 1.49))
    for s in (-1, 1):
        # Headlamps on brackets over the nose, mirrors behind them, towing eyes below.
        b.box((0.17, 0.14, 0.17), (s * 0.96, 3.78, 1.55), fine)
        b.round([(0.07, 0), (0, 0.025)], 12 if whole else 7 if fine else 5, (s * 0.96, 3.855, 1.55), AHEAD, "lamp", chart="front")
        if fine:
            b.box((0.03, 0.03, 0.42), (s * 1.12, 2.85, 1.86), fine, "steel", chart="iron")
            b.box((0.16, 0.05, 0.22), (s * 1.18, 2.85, 2.1), fine)
            b.solid(bake.tank.ring(0.085, 0.028, 9 if whole else 5), "steel", (s * 0.72, 3.74, 0.86), turned(2, 90), "iron")
    # The board that folds up ahead of it for swimming lies on the nose.
    b.box((1.9, 0.62, 0.05), (0, 3.55, 1.53), fine, turn=turned(0, -rise), chart="top" if whole else "")
    if whole:
        for x in (-0.6, 0, 0.6):
            b.box((0.06, 0.6, 0.05), (x, 3.55, 1.56), fine, bevel=0.012, turn=turned(0, -rise))
        # The engine's big cover, and the wire cutter's foot.
        for y, z in ((1.85, 2.05), (3.1, 1.665)):
            bead(b, (-1.0, y, z), (-0.05, y, z), 0.012, "dark")
        for x in (-1.0, -0.05):
            bead(b, (x, 1.85, 2.05), (x, 3.1, 1.665), 0.012, "dark")
        for x in (-0.8, -0.25):
            b.box((0.2, 0.05, 0.05), (x, 2.2, 1.965), fine, "steel", 0.012)


def turret(b, fine):
    """From the middle of its ring."""
    whole = fine == WHOLE
    n = 8
    rings = [(0.62, 0), (0.62, 0.07), (0.6, 0.1), (0.52, 0.36), (0.38, 0.44), (0, 0.45)]
    b.round(rings if fine else [rings[k] for k in (0, 2, 3, 5)], n, crease=20, start=math.pi / 8)
    for k in range(n) if fine else ():
        if k == 2:
            continue
        a = turned(2, k * 45)
        b.box((0.09, 0.27, 0.13), a @ [0.52, 0, 0.27], fine, turn=a)
        b.box((0.03, 0.21, 0.08), a @ [0.565, 0, 0.275], fine, "glass", turn=a, chart="pane")
    b.round([(0.27, 0.42), (0.27, 0.48), (0.2, 0.52), (0, 0.53)] if fine else [(0.26, 0.42), (0, 0.52)], 16 if whole else 8 if fine else 6, (-0.02, -0.08, 0))
    for s in (-1, 1):
        # The cheeks that hold the gun, and three smoke dischargers a side.
        b.box((0.1, 0.26, 0.26), (s * 0.17, 0.52, 0.24), fine)
        for k in range(3) if fine else ():
            t = turned(2, -s * (28 + 13 * k)) @ turned(0, 25) @ AHEAD
            b.round([(0.045, 0), (0.045, 0.2), (0, 0.17)], 10 if whole else 5, turned(2, -s * (50 + 13 * k)) @ [0, 0.56, 0.2], t, "dark", chart="iron")


def gun(b, fine):
    """The heavy machine gun, from its trunnion, along y."""
    whole = fine == WHOLE
    b.box((0.2, 0.3, 0.2), (0, 0.06, 0), fine)
    b.box((0.09, 0.3, 0.12), (0, 0.24, 0), fine, "dark", chart="iron")
    barrel = [(0.05, 0.2), (0.05, 0.72), (0.026, 0.74), (0.026, 1.25), (0.036, 1.26), (0.036, 1.38), (0, 1.38)]
    b.round(barrel if fine else [barrel[k] for k in (0, 5, 6)], 12 if whole else 6 if fine else 4, turn=AHEAD, mat="dark", chart="iron")


def flash(b, long):
    """A muzzle flash along y from 0: a four-sided star. It waits, very small, inside its gun."""
    star = [(0, 0), (0.16, 0.22), (0.07, 0.4), (0, 1)]
    for turn in (0, math.pi / 4):
        b.round([(r * long * (1.6 if turn == 0 else 0.9), h * long * (1 if turn == 0 else 0.6)) for r, h in star], 4, turn=AHEAD, mat="lamp", chart="flash", start=turn)
    b.rows["ring"] = [np.full(len(r), -1) for r in b.rows["ring"]]


def ramp(b, fine):
    """From the middle of its hinge, y along it to its toe, z off its floor."""
    whole, near = fine == WHOLE, fine != FAR
    half = DOOR
    slab = Metres()
    slab.slab([(-0.03, 0), (LONG, 0), *((y, -z) for y, z in TOE), (-0.03, -THICK)][::-1], -half, half)
    slab.rows["ring"] = [np.where(slab.get("n")[..., 2].mean(1) < -0.5, bake.LID, -1)]
    b.take(slab)
    treads = 9 if whole else 7 if near else 4
    for k in range(treads):
        b.box((2 * half - 0.2, 0.07, 0.03), (0, 0.16 + k * (LONG - 0.28) / (treads - 1), 0.015), fine)
    for s in (-1, 1):
        b.box((0.07, LONG - 0.05, 0.06), (s * (half - 0.035), LONG / 2, 0.03), fine)
    if whole:
        # The small door in it.
        for x in (-0.36, 0.36):
            bead(b, (x, 0.1, 0.002), (x, LONG - 0.08, 0.002), 0.012, "dark")


def rod(fine):
    b = Metres()
    b.round([(0, -DOOR), (0.05, -DOOR), (0.05, DOOR), (0, DOOR)], 8 if fine != FAR else 6, (0, REAR - 0.005, SILL - 0.035), OUT, "steel", chart="iron")
    b.rows["ring"] = [np.full(len(r), -1) for r in b.rows["ring"]]
    return b


HINGE = np.array([0, REAR, SILL - 0.035])


def slant(degrees):
    """The ramp's own axes when it hangs `degrees` below level; -90 shuts it."""
    c, s = math.cos(math.radians(degrees)), math.sin(math.radians(degrees))
    return np.stack([[-1, 0, 0], [0, -c, -s], [0, -s, c]], 1)


# ---------------------------------------------------------------- the soldiers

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
    assert far < 1.12 * (one + two), f"limb {chain} is {far / (one + two):.3f} of its reach"
    far = min(far, 0.995 * (one + two))
    gap = unit(gap) * far
    goal = top + gap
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


def oval(z, wide, fore, aft, sides, tilt=0.0):
    """A ring round the body, `tilt` higher at the front."""
    a = np.arange(sides) * (2 * np.pi / sides) + np.pi / sides
    y = np.where(np.sin(a) > 0, fore, aft) * np.sin(a)
    return np.stack([wide * np.cos(a), y - 0.6, z + tilt * np.clip(np.sin(a), 0, 1)], 1)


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


# From the Infantry's own size to map units: 1.8 m, and a little more so that he reads at play zoom.
SIZE_MAN = SCALE * 1.8 * 1.1 / 39.6
SOLE = 2.9
TORSO, HEADS = (1, 2, 3, 4), (5, 6)
ARMS, LEGS = ((7, 8, 9), (13, 14, 15)), ((10, 11, 12), (16, 17, 18))
# The pieces that are body and clothes, by the bones they hang on. The helmet, pack, pouches, rifle and grenade stay behind.
CLOTHES = {TORSO: "cloth", HEADS: "skin", (1, 10, 16): "cloth", (16, 17, 18): "cloth", (10, 11, 12): "cloth",
           (4, 7, 8): "cloth", (4, 13, 14): "cloth", (7, 8): "cloth", (13, 14): "cloth",
           (8, 9): "skin", (14, 15): "skin", (11, 12): "boot", (17, 18): "boot"}
# Which of a soldier's own bones carries each of the Infantry's.
PARTS = ["hips", "chest", "head", "arm_l", "fore_l", "arm_r", "fore_r", "thigh_l", "shin_l", "foot_l", "thigh_r", "shin_r", "foot_r", "rifle", "flash"]
CARRIED = {1: 0, 2: 0, 3: 1, 4: 1, 5: 2, 6: 2, 7: 3, 8: 4, 9: 4, 13: 5, 14: 6, 15: 6, 10: 7, 11: 8, 12: 9, 16: 10, 17: 11, 18: 12}
FORWARD = np.array([0, 1.0, 0])
WAIST, NECK = np.array([0, -0.6, 25.0]), np.array([0.1, -1.3, 33.8])


def turn_about(place, yaw=0, pitch=0, roll=0):
    """Turned to the left by `yaw`, then nose up by `pitch`, about a place."""
    r = turned(2, -yaw) @ turned(0, pitch) @ turned(1, roll)
    return about(r, np.asarray(place, float), np.asarray(place, float))


def joined(a, b):
    """The movement b, then a."""
    return np.hstack([a[:, :3] @ b[:, :3], (a[:, :3] @ b[:, 3] + a[:, 3])[:, None]])


# One stance: where his hips are and how he bends, each ankle over the ground, and his rifle. Degrees and the Infantry's own units;
# he faces +y, x is his left, and z counts from the ground.
STANCE = dict(hips=(0, 0, 17.4), hip_turn=0, lean=0, twist=0, bow=0, tip=0, look=0, nod=0,
              left=(2.6, 0, 2.8), left_turn=(8, 0), right=(-2.6, 0, 2.8), right_turn=(-8, 0),
              grip=(-2.4, 5.0, 24.5), aim=(35, -25), knees=0.12)


def stance(J, s):
    """Every part of him, as a movement of the Infantry's own shape. The arms reach for the rifle, the legs for the ground."""
    m = {}
    up = np.array([0, 0, SOLE])
    middle = (J[10] + J[16]) / 2
    r = turned(2, -s["hip_turn"]) @ turned(0, -s["lean"])
    m["hips"] = about(r, middle, np.asarray(s["hips"], float) + up)
    waist = at(m["hips"], WAIST)
    r = turned(2, -s["hip_turn"] - s["twist"]) @ turned(0, -s["lean"] - s["bow"]) @ turned(1, s["tip"])
    m["chest"] = about(r, WAIST, waist)
    neck = at(m["chest"], NECK)
    m["head"] = about(turned(2, -s["look"]) @ turned(0, -s["nod"]), NECK, neck)
    grip = np.asarray(s["grip"], float) + up
    m["rifle"] = np.hstack([turned(2, -s["aim"][0]) @ turned(0, s["aim"][1]), grip[:, None]])
    m["flash"] = m["rifle"]
    for chain, side, name in ((LEGS[0], 1, "left"), (LEGS[1], -1, "right")):
        yaw, pitch = s[name + "_turn"]
        ankle = np.asarray(s[name], float) + up
        letter = name[0]
        m["foot_" + letter] = about(turned(2, -yaw) @ turned(0, pitch), J[chain[2]], ankle)
        limb = {0: m["hips"]}
        ahead = turned(2, -yaw) @ [side * s["knees"], 1, 0.1]
        reach(limb, J, chain, 0, ankle, ahead, FORWARD)
        m["thigh_" + letter], m["shin_" + letter] = limb[chain[0]], limb[chain[1]]
    gun = m["rifle"]
    # Each palm closes on the rifle; the wrist stops a hand's length short of it.
    for chain, hold, pole, letter in ((ARMS[1], [-0.5, -0.2, -1.3], [-1.0, -0.4, -0.9], "r"), (ARMS[0], [0.6, 6.4, -0.2], [0.9, 0.1, -1.0], "l")):
        a, b, c = (J[k] for k in chain)
        palm = at(gun, np.array(hold))
        shoulder = at(m["chest"], a)
        limb = {0: m["chest"]}
        wrist = palm - 1.6 * unit(palm - shoulder)
        reach(limb, J, chain, 0, wrist, m["chest"][:, :3] @ np.array(pole, float), b - (a + c) / 2)
        m["arm_" + letter], m["fore_" + letter] = limb[chain[0]], limb[chain[1]]
    return np.array([m[k] for k in PARTS])


def between(keys, t):
    """The stance at a time, from keys of (time, stance), easing into each."""
    times = [k for k, _ in keys]
    if t <= times[0]:
        return keys[0][1]
    if t >= times[-1]:
        return keys[-1][1]
    n = next(i for i in range(len(times)) if times[i] > t)
    k = float(ease(t, times[n - 1], times[n]))
    a, b = keys[n - 1][1], keys[n][1]
    return {q: tuple(np.asarray(a[q], float) * (1 - k) + np.asarray(b[q], float) * k) if isinstance(a[q], tuple) else a[q] * (1 - k) + b[q] * k for q in a}


def rifle(b, fine):
    """A 5.56 mm assault rifle, 0.98 m long, from its grip along y."""
    def bar(a, c, high, tall, wide, mat="dark", tip=0):
        b.box((wide, c - a, tall), (0, (a + c) / 2, high), fine, mat, 0.12, turned(0, tip), chart="gun" if mat == "dark" else "iron")
    bar(-7.2, -5.4, 0.1, 2.5, 1.0)
    bar(-5.6, -2.2, 0.6, 1.3, 0.9)
    bar(-2.4, 3.6, 0.8, 1.9, 1.2)
    bar(3.4, 9.2, 1.0, 1.7, 1.4)
    bar(9.2, 14.4, 1.2, 0.7, 0.7, "steel")
    bar(1.4, 2.9, -1.6, 3.4, 0.9, tip=12)
    if fine:
        bar(-0.5, 0.5, -1.2, 2.4, 0.8, tip=-15)
        bar(-1.4, 2.6, 2.5, 0.7, 0.7)
        bar(8.4, 8.9, 2.3, 1.3, 0.5)


def gear(fine):
    """Armour and helmet, on the bone that carries each, where the Infantry's own shape stands."""
    n = 28 if fine == WHOLE else 10 if fine else 7
    vest = Body()
    rows = [(23.2, 5.3, 4.5, 4.3), (24.0, 5.7, 5.0, 4.9), (28.6, 5.8, 5.4, 5.2), (31.8, 4.9, 4.0, 4.5), (33.4, 3.2, 2.3, 3.2)]
    vest.loft([oval(z, w, f, a, n) for z, w, f, a in (rows if fine else rows[1:])], "armour", 50, True, ends=(True, True))
    for x in (-3.3, 0, 3.3) if fine else ():
        vest.box((2.7, 1.7, 3.6), (x, 4.9 - 0.12 * x * x, 25.6), fine, "armour", 0.3)
        if fine == WHOLE:
            vest.box((2.8, 0.5, 0.9), (x, 5.7 - 0.12 * x * x, 26.9), fine, "armour", 0.15)
    if fine:
        vest.box((5.2, 2.2, 6.4), (0, -6.4, 28.6), fine, "armour", 0.4)
    helmet = Body()
    # A brim that dips over the ears and lifts off the brow.
    shell = [(36.6, 3.4, 3.7, 4.0, 2.9), (37.3, 3.25, 3.4, 3.9, 2.6), (40.0, 3.2, 3.4, 3.6, 0.8), (41.9, 2.4, 2.5, 2.6, 0), (42.8, 0.9, 0.9, 1.0, 0)]
    helmet.loft([oval(*r[:4], n, r[4]) for r in (shell if fine else [shell[k] for k in (0, 2, 4)])], "wood", 70, True, ends=(False, True))
    return {"chest": vest, "head": helmet}


# He is painted standing with arms and legs apart, so that nothing hides anything, and wears that paint in every stance.
SPREAD = STANCE | dict(left=(5.2, 0, 3.0), right=(-5.2, 0, 3.0), knees=0.4)


def spread(J):
    m = stance(J, SPREAD)
    for (a, b, c), side, names in ((ARMS[0], 1, ("arm_l", "fore_l")), (ARMS[1], -1, ("arm_r", "fore_r"))):
        limb = {0: m[1]}
        start = at(m[1], J[a])
        reach(limb, J, (a, b, c), 0, start + np.array([side * 8.2, 0.5, -5.8]), np.array([0, -1.0, -0.3]), J[b] - (J[a] + J[c]) / 2)
        m[PARTS.index(names[0])], m[PARTS.index(names[1])] = limb[a], limb[b]
    return m


def soldier(fine, body):
    """His shape as the Infantry's file has it, with what each corner hangs on, and his spread stance for the paint."""
    _, levels, q, _ = body
    J = joints(q)
    out, seen = Body(), set()
    plain = {TORSO, (1, 10, 16), (16, 17, 18), (10, 11, 12)}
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
            hold = s[tris].copy()
            hold[..., :4] = np.vectorize(lambda k: CARRIED.get(k, 0))(hold[..., :4])
            uv = v["uv"][tris] / 65535.0 if fine == WHOLE else None
            out.put(v["p"][tris].astype(float), v["n"][tris][..., :3] / 127.0, CLOTHES[bones], "", 1, uv, hold=hold)
    assert seen == set(CLOTHES), set(CLOTHES) - seen
    for name, kit in gear(fine).items():
        out.take(kit, bone=PARTS.index(name))
    arm = Body()
    rifle(arm, fine)
    out.take(arm, bone=PARTS.index("rifle"))
    star = Body()
    flash(star, 9)
    # A tenth of its size, inside the handguard, until he fires.
    out.take(star, (0, 6, 1), np.eye(3) * TINY, bone=PARTS.index("flash"))
    return out, J


TINY = 0.14


def posed(body, m):
    """A body moved by the bones each corner hangs on."""
    out = Body()
    p, n, hold = body.get("p"), body.get("n"), body.get("hold")
    bend = (m[hold[..., :4]] * (hold[..., 4:, None, None] / 255.0)).sum(2)
    q = np.einsum("fcij,fcj->fci", bend[..., :3], p) + bend[..., 3]
    d = unit(np.einsum("fcij,fcj->fci", bend[..., :3], n) + 1e-9)
    out.put(q, d, body.get("mat"), body.get("chart"), 1, body.get("uv"), body.get("ring"), hold)
    return out


# Where the two stand, on the ground in metres, and which way they face: one on the ramp, one kneeling by the left rear wheel.
FOOT = 0.62  # how far down the ramp the first stands
SPOT = {"ramp": (np.array([-0.1, 0, 0]) + HINGE + slant(SLOPE) @ [0, FOOT, 0.03], 180), "wheel": (np.array([1.95, -2.2, 0]), 6)}


def placed(who, m, shift=(0, 0, 0), turn=0.0, whole=np.eye(4)):
    """His parts on the map, from his stance: his own ground to the stone's top."""
    at_, yaw = SPOT[who]
    r = turned(2, yaw + turn)
    out = np.tile(np.eye(4), (len(PARTS), 1, 1))
    out[:, :3] = m
    own = np.eye(4)
    own[:3, :3] = r * SIZE_MAN
    own[:3, 3] = np.asarray(at_) * SCALE + LOW + np.asarray(shift, float) * SCALE - own[:3, :3] @ [0, 0, SOLE]
    return own @ whole @ out


G = math.tan(math.radians(SLOPE))


def slope(x, y, up=2.8):
    """An ankle over the ramp, for the man who walks down it."""
    return (x, y, up - G * y)


STEP = STANCE | dict(hips=(0.2, 0.6, 15.2), lean=2, bow=8, twist=-6, look=-10, nod=2, left=slope(2.0, -4.4), left_turn=(6, -SLOPE + 8), right=slope(-2.0, 3.6),
                     right_turn=(-6, -SLOPE), grip=(-2.4, 5.6, 21.0), aim=(42, -24), knees=0.1)
READY = STANCE | dict(hips=(0.0, -1.2, 8.8), lean=4, bow=8, twist=-14, look=6, nod=0, left=(2.6, 5.4, 2.8), left_turn=(6, 0), right=(-2.6, -7.6, 3.6),
                      right_turn=(-6, -58), grip=(-2.6, 4.6, 16.2), aim=(20, -18), knees=0.06)
AIMING = READY | dict(lean=6, bow=6, twist=-26, look=-2, nod=8, grip=(-2.3, 6.4, 21.9), aim=(0, 1))
# The man on the ramp drops lower, swings to his right flank and fires past the ramp's edge.
COVER = STEP | dict(hips=(0.2, -0.6, 13.0), lean=4, bow=8, twist=20, look=44, nod=6, grip=(-0.6, 7.0, 25.6), aim=(46, 1))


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
        proud = proud * SIZE_MAN
        is_ = {m: mat == k for k, m in enumerate(bake.MATS)}
        known = np.isfinite(uv[..., 0])
        at = np.where(known[..., None], uv, 0)
        own = picture[np.clip((at[..., 1] * tall).astype(int), 0, tall - 1), np.clip((at[..., 0] * wide).astype(int), 0, wide - 1)]
        fold = np.where(known, np.clip((own @ [0.3, 0.6, 0.1]) / 78, 0.55, 1.5), 1.0)
        k = camouflage(p, 4.2, 40)[..., None]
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


# ---------------------------------------------------------------- movement

ROWS = {"march": (1, 8), "strike": (9, 46), "fall": (55, 26), "idle": (81, 16)}
SHOTS = {"gun": [0.35 + 0.075 * k for k in range(7)], "ramp": [0.4, 0.49, 0.58, 0.7, 0.79], "wheel": [0.37, 0.45, 0.54, 0.66, 0.75]}
SHUT = -88

def fired(t, shots, long=0.03):
    """Whether a shot is going off, and how far its recoil still has the gun back."""
    since = [t - s for s in shots if t >= s - 1e-6]
    return (since[-1] < long, math.exp(-since[-1] / 0.028)) if since else (False, 0.0)


def poses(J):
    """Every bone in every row, in map units from the ground up, and the stances of rest that the mesh is built in."""
    rolls = MEN + 2 * len(PARTS)
    out = np.tile(np.eye(4), (ROWS["idle"][0] + ROWS["idle"][1], rolls + 9, 1, 1))
    ring, trunnion, hinge_ = TURRET * SCALE + LOW, (TURRET + GUN) * SCALE + LOW, HINGE * SCALE + LOW
    muzzle, seat = (TURRET + GUN + [0, 0.45, 0]) * SCALE + LOW, np.array([0, 0.5, 0.9]) * SCALE + LOW
    hatch = (DRIVER - [0, 0.33, 0]) * SCALE + LOW  # its hinge, at the rear
    assert HATCH == rolls + 8
    rest = {"ramp": placed("ramp", stance(J, STEP)), "wheel": placed("wheel", stance(J, READY))}
    back = {k: np.linalg.inv(m) for k, m in rest.items()}

    def vehicle(row, truck=np.eye(4), look=0.0, high=0.0, kick=0.0, shot=False, hang=None, tower=np.eye(4)):
        out[row, HULL] = out[row, HATCH] = truck
        out[row, TOWER] = truck @ tower @ spin(2, look, ring)
        out[row, BARREL] = out[row, TOWER] @ spin(0, high, trunnion, [0, -kick, 0])
        fire = np.eye(4)
        if shot:
            fire[:3, :3] *= 1 / TINY
            fire[:3, 3] = muzzle * (1 - 1 / TINY) + [0, 0.95 * SCALE, 0]
        out[row, FLASH] = out[row, BARREL] @ fire
        if hang is None:
            # Its toe stays on the stone however the hull rocks.
            # Either end of the bevel can touch first as the hinge rises and falls.
            deep = ((truck @ [*hinge_, 1])[2] - STONE) / SCALE
            hang = math.degrees(min(math.asin(deep / math.hypot(y, z)) - math.atan2(z, y) for y, z in TOE))
            # The ramp runs aft. Nose-up pitch already lowers its toe.
            hang -= math.degrees(math.atan2(truck[2, 1], truck[1, 1]))
        swing = np.eye(4)
        swing[:3, :3] = slant(hang) @ slant(SLOPE).T
        swing[:3, 3] = hinge_ - swing[:3, :3] @ hinge_
        out[row, RAMP] = truck @ swing

    def man(row, who, m, shot=False):
        if shot:
            m = m.copy()
            fire = np.eye(4)
            fire[:3, :3] *= 1 / TINY
            fire[:3, 3] = -np.array([0, 6, 1]) / TINY + [0, 14.2, 1.2]
            m[PARTS.index("flash")] = m[PARTS.index("flash")] @ fire
        first = MEN + len(PARTS) * list(rest).index(who)
        out[row, first:first + len(PARTS)] = m @ back[who]

    first, count = ROWS["march"]
    aboard = {}
    for who, x in (("ramp", -0.3), ("wheel", 0.3)):
        # On the road both ride inside, small enough that nothing of them shows.
        small = np.eye(4)
        small[:3, :3] *= 0.4
        small[:3, 3] = np.array([x, -1.7, 1.05]) * SCALE + LOW - 0.4 * (np.asarray(SPOT[who][0]) * SCALE + LOW)
        aboard[who] = small @ rest[who]
    for i in range(count):
        t = math.tau * i / count
        vehicle(first + i, spin(0, 0.5 * math.sin(t + 0.6), seat, [0, 0, 0.12 * math.sin(t)]) @ spin(1, 0.45 * math.sin(t), seat), hang=SHUT)
        for who in rest:
            man(first + i, who, aboard[who])

    first, count = ROWS["strike"]
    keys = {"ramp": [(0, STEP), (0.3, COVER), (0.84, COVER), (1, STEP)], "wheel": [(0, READY), (0.24, AIMING), (0.84, AIMING), (1, READY)]}
    for i in range(count):
        t = i / (count - 1)
        calm = 1 - float(ease(t, 0.9, 1))
        shot, kick = fired(t, SHOTS["gun"])
        aim, recoil, spring = bake.tank.firing(t)
        # One sustained burst. The hull takes the first impulse and stays loaded
        # through the burst. The gun still moves on each flash.
        load = 0.6 * recoil + 0.4 * spring
        truck = spin(0, 1.8 * load, seat, [0, -0.085 * SCALE * load, 0])
        vehicle(first + i, truck, 23 * aim, -4 * aim + 3 * float(ease(t, 0.1, 0.3)) * calm + 1.6 * kick * calm,
                (0.055 * kick * calm + 0.045 * recoil) * SCALE, shot)
        for who, own in keys.items():
            s = between(own, t)
            shot, kick = fired(t, SHOTS[who])
            if i < count - 1:
                x, y, z = s["grip"]
                s = s | dict(grip=(x, y - 0.75 * kick, z + 0.1 * kick), aim=(s["aim"][0], s["aim"][1] + 2.2 * kick), bow=s["bow"] - 1.6 * kick)
            man(first + i, who, placed(who, stance(J, s)), shot)

    first, count = ROWS["fall"]
    low = np.array([0, 0, SOLE])
    for i in range(count):
        t = i / (count - 1)
        # The right suspension collapses. The turret comes off its ring and
        # catches on the edge of the roof, with the gun hanging over the side.
        jump = 1.1 * math.sin(math.pi * min(t / 0.24, 1))
        settle = float(ease(t, 0.1, 0.38))
        truck = spin(0, 2 * float(ease(t, 0, 0.1)) - 3.5 * settle, seat, [0, 0, jump - 0.42 * settle]) @ spin(
            1, 3 * float(ease(t, 0, 0.1)) - 11 * settle + 1.3 * float(sway(np.array(t - 0.38), 3, 7)), seat)
        torn = float(ease(t, 0.03, 0.43))
        hop = 2.4 * math.sin(math.pi * min(t / 0.43, 1))
        tower = spin(1, -22 * torn, ring, [-3.6 * torn, 0, hop + 0.98 * torn])
        vehicle(first + i, truck, 78 * torn, 5 * float(ease(t, 0, 0.12)) - 12 * settle, tower=tower)
        out[first + i, HATCH] = truck @ spin(0, 122 * float(ease(t, 0, 0.18)) - 14 * float(ease(t, 0.18, 0.38)) + 4 * float(sway(np.array(t - 0.38), 3, 7)), hatch)
        down = float(ease(t, 0.04, 0.62)) ** 1.3
        limp = dict(bow=-8, look=25, nod=-10, aim=(65, 10))
        a = between([(0, STEP), (0.6, STEP | limp | dict(hips=(0.2, 0.6, 14.4), left=slope(4.0, -2.0), right=slope(-3.0, 5.6)))], t)
        man(first + i, "ramp", placed("ramp", stance(J, a), whole=spin(0, 50 * down, low, [0, 0, 2.6 * down + 3 * math.sin(math.pi * min(t / 0.6, 1))])))
        b = between([(0, READY), (0.6, READY | limp | dict(hips=(0, -1.0, 10.5), left=(3.6, 9, 3.6), right=(-3.4, 4.6, 4.4), right_turn=(-20, -10)))], t)
        man(first + i, "wheel", placed("wheel", stance(J, b), whole=spin(0, 74 * down, low, [0, 3 * down, -3.4 * down + 3 * math.sin(math.pi * min(t / 0.6, 1))])))
        for k in range(8):
            y, x = AXLES[k // 2], TRACK * (1, -1)[k % 2]
            foot, flat = np.array([x, y, 0]) * SCALE + LOW, float(ease(t, 0.04, 0.32))
            burst = np.eye(4)
            if x < 0:
                burst[0, 0], burst[0, 3] = 1 + 0.15 * flat, -0.15 * flat * foot[0]
            out[first + i, rolls + k] = spin(1, (2, -4, 0, -6, 2, -3, 1, -5)[k] * flat, foot, [0, 0, -(0.1, 0.85)[k % 2] * flat]) @ burst

    first, count = ROWS["idle"]
    for i in range(count):
        t = math.tau * i / count
        vehicle(first + i, spin(1, 0.12 * math.sin(3 * t), seat), 15 * math.sin(t) + 4 * math.sin(2 * t), 1.5 * math.sin(2 * t))
        # They breathe, look about them and shift the rifle a little.
        a = STEP | dict(look=STEP["look"] + 24 * math.sin(t + 0.8), nod=2 + 2 * math.sin(2 * t), bow=STEP["bow"] + 1.1 * math.sin(3 * t), twist=STEP["twist"] + 4 * math.sin(t + 0.4))
        b = READY | dict(look=READY["look"] + 20 * math.sin(t + 3), bow=READY["bow"] + 1.1 * math.sin(3 * t + 2), twist=READY["twist"] + 3 * math.sin(t + 2.6))
        for who, s in (("ramp", a), ("wheel", b)):
            x, y, z = s["grip"]
            man(first + i, who, placed(who, stance(J, s | dict(grip=(x, y, z + 0.3 * math.sin(3 * t + (who == "wheel") * 2))))))
    return out[:, :, :3].astype("<f4"), rest


def clips():
    out = {k: {"first": a, "count": n} for k, (a, n) in ROWS.items()}
    out["march"] |= {"loop": True, "seconds": 0.8, "stride": round(math.tau * R * SCALE, 3)}
    out["strike"] |= {"hit": 0.35, "seconds": 1.0}
    out["fall"] |= {"seconds": 0.7}
    out["idle"] |= {"loop": True, "seconds": 7.0}
    return out


# ---------------------------------------------------------------- the whole

class Glow(Patch):
    """A flash or a flame: white hot at its foot, orange at its tip."""

    def place(self, p):
        q = p.reshape(-1, 3, 3)
        return np.stack([2 + (np.arange(3) * 5.0) + np.zeros((len(q), 1)), 2 + np.clip(q[..., 1] / q[..., 1].max(), 0, 1) * (self.size[1] - 4)], -1)

    def paint(self):
        w, h = (n * bake.FINE for n in self.size)
        k = np.linspace(0, 1, h)[:, None] * np.ones(w)
        return mix(np.tile(np.array([255, 240, 176.]), (h, w, 1)), [240, 118, 28], k ** 0.8), np.ones((h, w), bool)


def charts():
    x, y, z = np.eye(3)
    s = SCALE

    def flat(name, u, v, w, low, high, dots, k=s, **more):
        return Flat(name, u, v, w, np.array(low) * k, np.array(high) * k, dots / k, **more)
    car = [flat("left", y, -z, x, (REAR - 0.42, -2.36), (NOSE + 0.05, -0.5), 92), flat("right", -y, -z, -x, (-NOSE - 0.05, -2.36), (-REAR + 0.42, -0.5), 92),
           flat("top", y, x, z, (REAR - 0.42, -1.36), (NOSE + 0.05, 1.36), 86), flat("front", -x, -z, y, (-1.36, -2.3), (1.36, -0.5), 80),
           flat("rear", x, -z, -y, (-1.36, -2.3), (1.36, -0.5), 80)]
    tower = [flat("tower side", y, -z, x, (-0.7, -0.6), (0.8, 0.05), 90, both=True), flat("tower top", y, x, z, (-0.7, -0.66), (0.8, 0.66), 90),
             flat("tower fore", x, -z, y, (-0.66, -0.6), (0.66, 0.05), 90, both=True)]
    board = [flat("ramp", x, y, z, (-0.76, -0.08), (0.76, LONG + 0.05), 100), flat("ramp foot", -x, y, -z, (-0.76, -0.08), (0.76, LONG + 0.05), 70)]
    men = [flat("man " + way, u, -z, w, (-a, -43.6), (a, -2.6), 5.0, 1) for way, u, w, a in (("fore", -x, y, 15.5), ("back", x, -y, 15.5), ("left", y, x, 8.6), ("right", -y, -x, 8.6))]
    wheel = [flat("disc", y, -z, x, (-R - 0.02, -R - 0.02), (R + 0.02, R + 0.02), 110, both=True), Tread("tread", 7, HALF * s, (84, 40))]
    plain = [Patch("green", "paint", (80, 80)), Patch("inside", "paint", (70, 70)), Patch("iron", "steel", (40, 40)), Patch("gun", "dark", (40, 40)),
             Patch("pane", "glass", (26, 26)), Glow("flash", "lamp", (14, 24))]
    return car, tower, board, men, wheel, plain


def dressed(fine, men, plain, body):
    """The soldier with his places on the sheet, taken in the stance he is painted in."""
    own, J = soldier(fine, body)
    apart = posed(own, spread(J))
    if fine != WHOLE:
        apart.lay(men + plain)
        own.rows = {k: [own.get(k)] for k in own.KEYS}
        own.rows["uv"], own.rows["chart"] = [apart.get("uv")], [apart.get("chart")]
    return own, apart, J


def vehicle(fine, sets, body, rest):
    car, tower, board, men, wheel, plain = sets
    frame, lid, turn_, barrel, tail = Metres(), Metres(), Metres(), Metres(), Metres()
    one = bake.tyre(fine, R * SCALE, HALF * SCALE, [(a * SCALE, c * SCALE) for a, c in (HUB if fine else HUB[:2] + HUB[-1:] * 5)], 16, 12)
    hull(frame, lid, fine)
    frame.take(rod(fine))
    turret(turn_, fine)
    gun(barrel, fine)
    ramp(tail, fine)
    star = Metres()
    flash(star, 0.8)
    for part in (frame, turn_, barrel, tail, star):
        part.grown(SCALE)
    if fine != WHOLE:
        frame.lay(car + plain)
        lid.grown(SCALE).lay(car + plain)
        turn_.lay(tower + plain)
        barrel.lay(tower + plain)
        tail.lay(board + plain)
        one.lay(wheel)
        star.lay(plain)
    b = Body()
    b.take(frame, bone=HULL)
    if fine != WHOLE:
        b.take(lid, bone=HATCH)
    b.take(turn_, TURRET * SCALE, bone=TOWER)
    b.take(barrel, (TURRET + GUN) * SCALE, bone=BARREL)
    b.take(tail, HINGE * SCALE, slant(SLOPE), bone=RAMP)
    if fine != WHOLE:
        b.take(star, (TURRET + GUN + [0, 0.45, 0]) * SCALE, np.eye(3) * TINY, bone=FLASH)
    own, apart, J = dressed(fine, men, plain, body)
    for k, m in enumerate(rest(J).values()):
        man = posed(own, np.asarray(m)[:, :3])
        hold = man.get("hold").copy()
        hold[..., :4] = np.where(hold[..., 4:] > 0, hold[..., :4] + MEN + k * len(PARTS), 0)
        man.rows["hold"] = [hold]
        b.take(man, -LOW)
    rolls = MEN + 2 * len(PARTS)
    for k, y in enumerate(AXLES):
        for s in (0, 1):
            w = Body()
            w.take(one, np.array([TRACK, y, R]) * SCALE, bone=rolls + 2 * k + s, ring=1 + 2 * k + s)
            b.take(w, mirror=bool(s))
    b.rows["n"] = [unit(b.get("n"))]
    return b, frame, turn_, barrel, tail, apart, one


def build():
    sets = charts()
    car, tower, board, men, wheel, plain = sets
    every = sum(sets, [])
    print(f"sheet {bake.stack(every, SIZE, 256):.0%} full")
    body = source("unit-infantry")
    moved, still = poses(joints(body[2]))

    def rest(_):
        return still
    whole, frame, turn_, barrel, tail, man, one = vehicle(WHOLE, sets, body, rest)
    solid, here = whole.get("p"), (np.eye(3), np.zeros(3))
    flat = np.array([[0, 0, -1], [0, 1, 0], [1, 0, 0]], float)
    armed = Body()
    armed.take(turn_)
    armed.take(barrel, GUN * SCALE)

    def wheel_paint(mat, p, n, proud, free, uv):
        return wheels.finish(mat, p, n * [1, 0, 0], proud, free, np.full(mat.shape, 4.6), np.array([112, 108, 74.]), np.array([176, 166, 124.]))

    def inside(mat, p, n, proud, free, uv):
        return green(mat, p, n, proud, free, uv) * 0.6

    jobs = {c.name: (frame, coat, solid, here) for c in car}
    jobs |= {c.name: (armed, lambda mat, p, n, proud, free, uv: coat(mat, p + TURRET * SCALE, n, proud, free, uv), solid, (np.eye(3), TURRET * SCALE)) for c in tower}
    jobs["ramp"] = (tail, green, solid, (slant(SLOPE), HINGE * SCALE))
    # Its other side is the back of the hull when it is shut: in the open, and in the hull's colours.
    jobs["ramp foot"] = (tail, lambda mat, p, n, proud, free, uv: coat(mat, p + HINGE * SCALE, -n * 0.3, proud, free, uv), tail.get("p"), here)
    jobs |= {c.name: (man, dress(body[3]), man.get("p"), here) for c in men}
    jobs |= {c.name: (one, wheel_paint, one.get("p") @ flat.T, (flat, np.zeros(3))) for c in wheel}
    jobs |= {c.name: (None, {"inside": inside}.get(c.name, green), solid, here) for c in plain}
    jobs["flash"] = plain[-1].paint
    stone = np.asarray(bake.Image.open(bake.tank.KEPT / "stone.png").convert("RGB"), float)
    picture = bake.sheet(every, SIZE, stone, jobs)
    bodies = [vehicle(fine, sets, body, rest)[0] for fine in (NEAR, FAR)]
    copies = [bake.level(k, b, every, SIZE, True) for k, b in enumerate(bodies)]
    manifest = {"base": {"high": 2.772, "radius": 20.0, "rest": 2.6}, "bones": moved.shape[1], "poses": len(moved), "format": 1, "clips": clips(),
                "gait": wheels.rolling(AXLES, TRACK, R, SCALE, MEN + 2 * len(PARTS))}
    files = bake.pack("carrier", copies, picture, moved, manifest, SIZE, QUALITY)
    sizes.report("carrier", json.loads((HERE / "parts.json").read_text()), json.loads(files["manifest.json"]), files)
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
