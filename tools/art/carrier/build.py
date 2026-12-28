"""Open the Mechanised Infantry carrier's rear. Run from the repository root with Python and NumPy.

The original generator is unavailable. The shipped carrier and the Infantry's body are
read from Git at a pinned commit, so a second run gives the same files. The paint sheet
stays as it was: every new face takes a plain swatch already on it. The close copy leaves
out the faces listed in hidden.json, which hidden.py finds.

--check only tests the committed pack, --no-soldier writes the ramp alone, for comparison.
"""

import hashlib
import json
from pathlib import Path
import subprocess
import sys

import numpy as np

import hinge

SOURCE = "c48ef4dd781d994966224625a1587a833bff102e"
HERE = Path("tools/art/carrier")
PACK = Path("assets/tabletop/unit-carrier")
BODY = Path("assets/tabletop/unit-infantry")
CORNER = np.dtype([("p", "<f4", 3), ("n", "i1", 4), ("uv", "<u2", 2), ("extra", "u1", 4)])
DATA = ("mesh.v", "mesh.i", "skin.v", "poses.f32")

# The vehicle, made smaller and moved forward to leave the ramp room on the stone.
STONE = 2.772
SCALE = 0.88
SHIFT = np.array([0, 2.2, STONE * (1 - SCALE)])
REAR, FLOOR, DOOR = -15.85, 6.68, 4.65  # on the original carrier

# The ramp, in finished units. `down` runs from the hinge to the toe, `up` stands on it.
SLOPE = np.radians(28)
LONG, WIDE, THICK, TOE, TREAD = 7.0, 8.0, 0.5, 0.1, 0.14
down = np.array([0, -np.cos(SLOPE), -np.sin(SLOPE)])
up = np.array([0, -np.sin(SLOPE), np.cos(SLOPE)])
HINGE = np.array([0, REAR, FLOOR]) * SCALE + SHIFT

# Swatches: column and row on the sheet's 64-pixel grid.
NIGHT, IRON, SOOT, MOSS = (0, 0), (2, 0), (4, 0), (6, 0)
STEEL, OLIVE, LEAF = (1, 1), (3, 1), (5, 1)
KHAKI, STRAW, SAND, PALE = (1, 2), (3, 2), (5, 2), (0, 3)
RUBBER, PLATE = (5, 0), (0, 1)


def source(pack):
    def read(name):
        return subprocess.check_output(["git", "show", f"{SOURCE}:{pack}/{name}"])

    m = json.loads(read("manifest.json"))
    v = np.frombuffer(read("mesh.v"), CORNER)
    i = np.frombuffer(read("mesh.i"), "<u2").astype(int)
    s = np.frombuffer(read("skin.v"), "u1").reshape(-1, 8)
    q = np.frombuffer(read("poses.f32"), "<f4").reshape(m["poses"], m["bones"], 3, 4)
    levels = []
    for level in next(iter(m["models"].values()))["levels"]:
        a, n = level["corners"]
        b, k = level["indices"]
        levels.append((v[a : a + n].copy(), i[b : b + k].reshape(-1, 3), s[a : a + n].copy()))
    return m, levels, q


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


def unit(a):
    a = np.asarray(a, float)
    return a / np.linalg.norm(a, axis=-1, keepdims=True)


class Parts:
    """New faces with their own corners. The pack's front faces run clockwise."""

    def __init__(self):
        self.corners, self.count = [], 0

    def face(self, p, colour, light=127, out=None, gloss=45, normal=None):
        p = np.asarray(p, float)
        n = -np.cross(p[1] - p[0], p[2] - p[0])
        if out is not None and n @ np.asarray(out, float) < 0:
            p, n = p[::-1], -n
            light = np.broadcast_to(light, len(p))[::-1]
        c = np.zeros(len(p), CORNER)
        c["p"] = p
        c["n"][:, :3] = np.rint(127 * (unit(n) if normal is None else normal))
        c["n"][:, 3] = light
        # One swatch middle for the face, so a wrapped edge can't sweep across the sheet.
        flat = np.stack([p[:, 0] + 0.6 * p[:, 1], p[:, 2] - 0.6 * p[:, 1]], 1) * 4
        flat -= (flat.max(0) + flat.min(0)) / 2
        flat *= min(1, 24 / max(np.abs(flat).max(), 1e-6))
        c["uv"] = np.rint((np.array(colour) * 64 + 32 + flat) * [65535 / 768, 65535 / 512])
        c["extra"][:, 1] = gloss
        for j in range(1, len(p) - 1):
            self.corners.append(c[[0, j, j + 1]])
            self.count += 1

    def box(self, middle, x, y, z, colour, light=127, gloss=45, skip=()):
        """A box from its middle and three half sides. `skip` leaves hidden sides out."""
        sides = [np.asarray(a, float) for a in (x, y, z)]
        middle = np.asarray(middle, float)
        for j in range(3):
            a, b, c = sides[j], sides[(j + 1) % 3], sides[(j + 2) % 3]
            for sign in (1, -1):
                if (j, sign) not in skip:
                    ring = [middle + sign * a + s * b + t * c for s, t in ((1, 1), (1, -1), (-1, -1), (-1, 1))]
                    self.face(ring, colour, light, sign * a, gloss)

    def rings(self, rings, colour, light=127, gloss=45):
        """Join rings of the same number of points. The last ring may be a point."""
        rings = [np.asarray(r, float) for r in rings]
        middle = np.mean([r.mean(0) for r in rings], axis=0)
        for a, b in zip(rings, rings[1:]):
            for j in range(len(a)):
                k = (j + 1) % len(a)
                p = np.array([a[j], a[k], b[k], b[j]] if len(b) > 1 else [a[j], a[k], b[0]])
                self.face(p, colour, light, p.mean(0) - middle, gloss)

    def mesh(self):
        v = np.concatenate(self.corners)
        return v, np.arange(len(v)).reshape(-1, 3)


def smooth(v, sharp=0.6):
    """Round off the shading between faces that nearly line up."""
    _, at = np.unique(np.round(v["p"], 3), axis=0, return_inverse=True)
    n = v["n"][:, :3] / 127.0
    out = n.copy()
    for g in range(at.max() + 1):
        w = np.flatnonzero(at.ravel() == g)
        near = n[w] @ n[w].T > sharp
        out[w] = unit(near @ n[w])
    v["n"][:, :3] = np.rint(127 * out)


def wheel(x, y, z, r, half, side):
    """A plainer wheel for the distant copy: tread, sloping shoulder, sidewall, hub."""
    a = np.arange(12) * (np.pi / 6)
    out = Parts()

    def ring(across, radius):
        return np.stack([np.full(12, x + side * across), y + radius * np.cos(a), z + radius * np.sin(a)], 1)

    rows = [ring(-half, r), ring(half * 0.72, r), ring(half, r * 0.86), ring(half * 0.86, r * 0.55)]
    colours = [NIGHT, IRON, SOOT]
    for near, far, colour in zip(rows, rows[1:], colours):
        for j in range(12):
            k = (j + 1) % 12
            p = np.array([near[j], near[k], far[k], far[j]])
            radial = p.mean(0) - [p[:, 0].mean(), y, z]
            out.face(p, colour, 105, radial + [side * r * (0 if colour == NIGHT else 1), 0, 0])
    out.face(rows[-1], KHAKI, 120, [side, 0, 0])
    out.face(rows[0], NIGHT, 60, [-side, 0, 0])
    return out.mesh()


# The close copy's wheel, on the original carrier: how far out each ring lies and its radius,
# from the inner face to the middle of the hub. The rings either side of a band shade apart.
RINGS = [(6.47, 3.03), (6.85, 3.71), (8.99, 3.71), (9.48, 3.23), (9.53, 2.14), (9.60, 1.79), (9.25, 1.28), (9.69, 0.83), (9.69, 0)]


def near_wheel(v, f, y, side):
    """The original wheel with its corners shared: the same twelve-sided tyre, shading and
    baked light, a flat inner face, a six-sided hub, and no loose tread plates."""
    p = v["p"].astype(float) - [0, y, 6.482]
    place = np.stack([side * p[:, 0], np.hypot(p[:, 1], p[:, 2])], 1)
    apart = np.linalg.norm(place[:, None] - RINGS, axis=2)
    ring = np.where(apart.min(1) < 0.02, apart.argmin(1), -1)
    turn = np.rint(np.degrees(np.arctan2(p[:, 2], p[:, 1])) / 30 * 2).astype(int) % 24
    odd = turn[f[(ring[f] == 1).any(1)][0]][0] % 2
    out, faces = [], []

    def circle(at, band, colour, step=1):
        """One ring as one band's faces see it: place, shading and light from the original."""
        used = np.unique(f[(np.sort(ring[f], 1)[:, [0, 2]] == band).all(1)])
        start = sum(map(len, out))
        c = np.zeros(12 // step, CORNER)
        for j in range(len(c)):
            own = used[(ring[used] == at) & (turn[used] == 2 * step * j + odd)]
            assert len(own), (at, band, j)
            c[j] = v[own[0]]
            c["n"][j, 3] = np.rint(v["n"][own, 3].mean())
            # One flat picture for the whole ring, so neighbours can share their corners.
            flat = 4 * SCALE * (p[own[0], 1:] + 0.5 * (place[own[0], 0] - 8))
            c["uv"][j] = np.rint((np.array(colour) * 64 + 32 + flat) * [65535 / 768, 65535 / 512])
        out.append(c)
        return start + np.arange(len(c))

    def face(*tri):
        c = np.concatenate(out)[list(tri)]
        n = np.cross(c["p"][1] - c["p"][0], c["p"][2] - c["p"][0])
        faces.append(tri if n @ c["n"][:, :3].astype(float).sum(0) < 0 else tri[::-1])

    def band(k, colour, near=1, far=1):
        a, b = circle(k, (k, k + 1), colour, near), circle(k + 1, (k, k + 1), colour, far)
        for j in range(12):
            here, there = (j // near, (j + 1) // near % len(a)), (j // far, (j + 1) // far % len(b))
            if here[0] != here[1]:
                face(a[here[0]], a[here[1]], b[there[0]])
            if there[0] != there[1]:
                face(a[here[1]], b[there[1]], b[there[0]])

    def lid(k, band, colour, step=1):
        a = circle(k, band, colour, step)
        for j in range(1, len(a) - 1):
            face(a[0], a[j], a[j + 1])

    band(1, PLATE)
    band(2, SOOT)
    band(3, RUBBER)
    band(4, KHAKI)
    band(5, LEAF, 1, 2)
    band(6, KHAKI, 2, 2)
    lid(7, (7, 8), STEEL, 2)
    lid(0, (-1, 0), NIGHT)
    # The inner face takes the tread's edge, half way across the bevel it replaces.
    edge, inner = out[0], out[-1]
    edge["p"][:, 0] = side * (RINGS[0][0] + RINGS[1][0]) / 2
    inner["p"] = edge["p"]
    return np.concatenate(out), np.array(faces)


def rear(hull):
    """The opening in the hull, on the original carrier's measurements. Its outer edge
    takes the hull's own corners, so there is no crack between them."""
    out = Parts()
    edge = [(5.96, FLOOR), (6.1, 10.3), (9.99, 10.47), (9.99, 12.54), (7.26, 17.19)]
    rim = np.unique(hull[np.abs(hull[:, 1] - REAR) < 0.01][:, [0, 2]], axis=0)
    edge = [rim[np.abs(rim - e).sum(1).argmin()] for e in edge]
    assert np.abs(np.array(edge) - [(5.96, FLOOR), (6.1, 10.3), (9.99, 10.47), (9.99, 12.54), (7.26, 17.19)]).max() < 0.01
    door = [(DOOR, FLOOR), (DOOR, 14.7), (3.75, 16.1)]
    deep = REAR + 9
    for s in (1, -1):
        o = [np.array([s * x, REAR, z]) for x, z in edge]
        d = [np.array([s * x, REAR, z]) for x, z in door]
        low = [(o[0], o[1], d[0]), (d[0], o[1], d[1]), (o[1], o[2], o[3]), (o[1], o[3], d[1])]
        high = [(d[1], o[3], o[4]), (d[1], o[4], d[2])]
        for tris, colour in ((low, LEAF), (high, SAND)):
            for tri in tris:
                out.face(tri, colour, 120, [0, -1, 0])
        for a, b in zip(d, d[1:]):
            inner = [a, b, b + [0, 9, 0], a + [0, 9, 0]]
            out.face(inner, OLIVE, [95, 80, 30, 35], [-s, 0, -0.1])
        # A bench along each wall, with a paler seat.
        out.box([s * 3.85, REAR + 5, 8.1], [0.8, 0, 0], [0, 4, 0], [0, 0, 1.4], MOSS, 60, 10, skip=((1, 1), (2, -1), (2, 1), (0, s)))
        out.face([[s * x, y, 9.5] for x, y in ((3.05, REAR + 1), (4.65, REAR + 1), (4.65, REAR + 9), (3.05, REAR + 9))], KHAKI, 75, [0, 0, 1], 10)
    top = [np.array([x, REAR, z]) for x, z in ((3.75, 16.1), (-3.75, 16.1), edge[4] * [-1, 1], edge[4])]
    out.face(top, SAND, 120, [0, -1, 0])
    roof = [[3.75, REAR, 16.1], [-3.75, REAR, 16.1], [-3.75, deep, 16.1], [3.75, deep, 16.1]]
    out.face(roof, MOSS, [80, 80, 25, 25], [0, 0, -1])
    floor = [[DOOR, REAR, FLOOR], [-DOOR, REAR, FLOOR], [-DOOR, deep, FLOOR], [DOOR, deep, FLOOR]]
    out.face(floor, IRON, [100, 100, 40, 40], [0, 0, 1])
    back = [[s * x, deep, z] for s, x, z in ((1, DOOR, FLOOR), (1, DOOR, 14.7), (1, 3.75, 16.1), (-1, 3.75, 16.1), (-1, DOOR, 14.7), (-1, DOOR, FLOOR))]
    out.face(back, NIGHT, 45, [0, -1, 0])
    v, f = out.mesh()
    v["p"] = v["p"] * SCALE + SHIFT
    return v, f


def on_ramp(across, along, lift=0.0):
    return HINGE + [across, 0, 0] + along * down + lift * up


def ramp(near):
    out = Parts()
    x = np.array([1.0, 0, 0])
    half = WIDE / 2
    # The slab starts inside the hinge, so no light shows between them.
    # It thins toward the toe, which lies just above the stone.
    side = [(-0.2, 0), (LONG, 0), (LONG, -TOE), (-0.2, -THICK)]
    left, right = ([on_ramp(e, a, b) for a, b in side] for e in (-half, half))
    for j, way in enumerate((up, down, -up, -down)):
        k = (j + 1) % 4
        out.face([left[j], left[k], right[k], right[j]], MOSS, 122, way)
    out.face(left, MOSS, 122, -x)
    out.face(right, MOSS, 122, x)
    treads = 7 if near else 5
    for j in range(treads):
        at = 0.95 + j * (LONG - 1.5) / (treads - 1)
        skip = ((0, 1), (0, -1), (2, -1)) if near else ((0, 1), (0, -1), (2, -1), (1, -1))
        out.box(on_ramp(0, at, TREAD / 2), (half - 0.55) * x, (0.17 if near else 0.24) * down, TREAD / 2 * up, OLIVE, 127, skip=skip)
    for s in (1, -1):
        out.box(on_ramp(s * (half - 0.2), LONG / 2 + 0.1, 0.16), 0.2 * x, (LONG / 2 - 0.1) * down, 0.16 * up, LEAF, 127, skip=((2, -1),))
        # A strut from the door frame to the ramp's rim.
        a = np.array([s * (half + 0.12), HINGE[1] + 0.15, HINGE[2] + 4.4])
        b = on_ramp(s * (half - 0.02), 4.3, 0.2)
        way = unit(b - a)
        side = unit(np.cross(way, x))
        thick = 0.17 if near else 0.2
        ends = () if near else ((1, 1), (1, -1))
        out.box((a + b) / 2, thick * x, (b - a) / 2, thick * side, IRON, 115, skip=ends)
        if near:
            out.box(a, 0.3 * x, [0, 0.3, 0], [0, 0, 0.42], STEEL, 120)
            out.box(b, 0.26 * x, 0.42 * down, 0.26 * up, STEEL, 120)
    # The hinge: a rod along the sill and, close to, its three knuckles.
    sides = 8 if near else 6
    a = np.arange(sides) * (2 * np.pi / sides)
    rods = [(-half, half, 0.3, IRON)]
    if near:
        rods += [(m - 0.7, m + 0.7, 0.4, STEEL) for m in (-2.7, 0, 2.7)]
    centre = HINGE + [0, -0.05, -0.2]
    for lo, hi, r, colour in rods:
        ends = [centre + np.stack([np.full(sides, e), r * np.cos(a), r * np.sin(a)], 1) for e in (lo, hi)]
        for j in range(sides):
            k = (j + 1) % sides
            p = np.array([ends[0][j], ends[0][k], ends[1][k], ends[1][j]])
            out.face(p, colour, 110, p.mean(0) - centre - [(lo + hi) / 2, 0, 0])
        for e, s in zip(ends, (-1, 1)):
            out.face(e, colour, 110, [s, 0, 0])
    return out.mesh()


# The soldier. Joints are named by the two bones that meet there.
TORSO, HEAD = (1, 2, 3, 4), (5, 6)
LIMBS = {"arm": ((7, 8, 9), (13, 14, 15)), "leg": ((10, 11, 12), (16, 17, 18))}
SIZE = 0.305  # from the Infantry's own size to the ramp's
# The pieces of each copy that are body and clothes, by the bones they hang on. The
# beret, pack, pouches, rifle, grenade and base stay behind.
CLOTHES = {TORSO: PALE, HEAD: SAND, (1, 10, 16): STRAW, (16, 17, 18): PALE, (10, 11, 12): PALE,
           (4, 7, 8): PALE, (4, 13, 14): PALE, (7, 8): PALE, (13, 14): PALE,
           (8, 9): SOOT, (14, 15): SOOT, (11, 12): SOOT, (17, 18): SOOT}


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
        return turn @ (np.asarray(p) - origin) / SIZE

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
    m[6] = about(m[1][:, :3] @ turning([0, 0, 1], -12), J[5], at(m[4], J[5]))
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


def rifle(out, near):
    def bar(a, b, high, half, wide, colour=SOOT, skip=()):
        out.box(GRIP + (a + b) / 2 * AIM + high * RISE, (b - a) / 2 * AIM, half * RISE, wide * FLAT, colour, 127, 30, skip)

    bar(-6.8, -2.4, 0.5, 1.0, 0.55)
    bar(-2.4, 9.0, 1.0, 0.95, 0.7)
    bar(9.0, 14.0, 1.1, 0.4, 0.4, IRON, ((0, -1),))
    out.box(GRIP + 2.6 * AIM - 1.5 * RISE, 0.75 * AIM, 1.7 * RISE + 0.35 * AIM, 0.45 * FLAT, SOOT, 127, 30, ((1, 1),))
    if near:
        out.box(GRIP - 1.0 * RISE, 0.45 * AIM, 1.1 * RISE - 0.2 * AIM, 0.4 * FLAT, SOOT, 127, 30, ((1, 1),))
        bar(-0.6, 2.8, 2.4, 0.55, 0.45, IRON, ((1, -1),))


def oval(z, wide, fore, aft, sides, tilt=0.0):
    """A ring round the body, `tilt` higher at the front."""
    a = np.arange(sides) * (2 * np.pi / sides) + np.pi / sides
    y = np.where(np.sin(a) > 0, fore, aft) * np.sin(a)
    return np.stack([wide * np.cos(a), y - 0.6, z + tilt * np.clip(np.sin(a), 0, 1)], 1)


def kit(near):
    """Armour, helmet and rifle, each on the one bone that carries it."""
    sides = 10 if near else 8
    vest = Parts()
    rows = [oval(23.9, 5.9, 5.2, 5.0, sides), oval(28.6, 6.0, 5.8, 5.2, sides), oval(33.2, 4.4, 3.4, 4.0, sides)]
    if not near:
        rows = [rows[0], rows[1] + [0, 0, 1.2], rows[2]]
    vest.rings(rows, MOSS, 127, 5)
    vest.face(rows[-1], MOSS, 110, [0, 0, 1], 5)
    vest.face(rows[0], MOSS, 60, [0, 0, -1], 5)
    if near:
        for x in (-3.1, 0, 3.1):
            vest.box([x, 5.0 - 0.12 * x * x, 25.4], [1.2, 0, 0], [0, 0.9, 0], [0, 0, 1.5], OLIVE, 125, 5, ((1, -1),))
    helmet = Parts()
    shell = [oval(36.6, 3.5, 3.6, 3.9, sides, 1.9), oval(39.6, 3.45, 3.9, 3.8, sides, 0.3), oval(42.0, 2.2, 2.4, 2.4, sides), np.array([[0, -0.6, 42.8]])]
    helmet.rings(shell, STRAW, 127, 5)
    helmet.face(shell[0], NIGHT, 50, [0, 0, -1], 5)
    gun = Parts()
    rifle(gun, near)
    return {4: vest, 6: helmet, 0: gun}


def soldier(levels, q, near):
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

    def place(p):
        return p @ turn.T * SIZE + origin

    made = []
    seen = set()
    # The plain copy gives the trunk, hips and legs; close to, the rest is the finer one.
    plain = {TORSO, (1, 10, 16), (16, 17, 18), (10, 11, 12)}
    for level in (1, 2):
        v, f, s = levels[level]
        part = pieces(v, f)
        for g in np.unique(part):
            w = part == g
            bones = tuple(int(b) for b in np.unique(s[w, :4][s[w, 4:] > 0]))
            wanted = 2 if not near or bones in plain else 1
            if level != wanted or bones not in CLOTHES or bones in seen:
                continue
            tris = f[w[f[:, 0]]]
            seen.add(bones)
            share = s[:, 4:, None, None] / 255.0
            bend = (np.array([m.get(b, np.zeros((3, 4))) for b in range(21)])[s[:, :4]] * share).sum(1)
            p = np.einsum("nij,nj->ni", bend[:, :, :3], v["p"]) + bend[:, :, 3]
            n = np.einsum("nij,nj->ni", bend[:, :, :3], v["n"][:, :3] / 127.0)
            out = Parts()
            for t in tris:
                out.face(place(p[t]), CLOTHES[bones], 122, None, 5, unit(n[t]) @ turn.T)
            made.append(out.mesh()[0])
    assert seen == set(CLOTHES), set(CLOTHES) - seen
    for bone, part in kit(near).items():
        v, _ = part.mesh()
        smooth(v, 0.5 if bone == 6 else 0.8)
        own = m[bone or 4]
        v["p"] = place(v["p"] @ own[:, :3].T + own[:, 3])
        v["n"][:, :3] = np.rint(unit(v["n"][:, :3] @ own[:, :3].T @ turn.T) * 127)
        made.append(v)
    v = np.concatenate(made)
    if near:
        gather(v)
    return v, np.arange(len(v)).reshape(-1, 3)


def carrier(v, f, s, near):
    """The original without its rear, smaller and further forward."""
    part = pieces(v, f)
    old, whole = v.copy(), f
    drop = np.zeros(len(v), bool)
    for g in np.unique(part):
        w = part == g
        p = v["p"][w]
        # The door, its hinges, grips and slats are stuck on behind the hull.
        door = p[:, 1].max() < -15.7 and np.abs(p[:, 0]).max() < 4.6 and s[w, 0].max() == 1
        tyre = s[w, 0].min() >= 2
        if door or tyre:
            drop |= w
    hull = np.isin(part, part[(s[:, 0] == 1) & (np.ptp(v["p"], axis=0)[1] > 0) & (v["p"][:, 1] < REAR + 0.01) & (np.abs(v["p"][:, 0]) > 9.9)])
    flat = np.cross(v["p"][f[:, 1]] - v["p"][f[:, 0]], v["p"][f[:, 2]] - v["p"][f[:, 0]])
    # The rear face, and the shallow box behind the door.
    recess = v["p"][f][:, :, 1].max(1) < -11.6
    inside = (np.abs(v["p"][f][:, :, 0]) < 4.25).sum(1) >= 1
    gone = hull[f[:, 0]] & recess & (inside | (np.abs(unit(flat)[:, 1]) > 0.99))
    f = f[~gone & ~drop[f[:, 0]]]
    # The axles are blocks as high as the new floor.
    axle = (s[:, 0] == 1) & (v["p"][:, 2] < 7.4) & (np.abs(np.abs(v["p"][:, 0]) - 7.22) < 0.01)
    v["p"][axle, 2] = np.minimum(v["p"][axle, 2], FLOOR - 0.1)
    moved = s[:, 0] > 0
    v["p"][moved] = v["p"][moved] * SCALE + SHIFT
    parts = [(v, f, s)]
    for axle in range(4):
        for side in (1, -1):
            y = -11.72 + 7.95 * axle
            if near:
                own = (s[:, 0] == 2 + axle) & (side * old["p"][:, 0] > 0)
                w, t = near_wheel(old, whole[own[whole[:, 0]]], y, side)
                w["p"] = w["p"] * SCALE + SHIFT
            else:
                w, t = wheel(*(np.array([side * 8.08, y, 6.482]) * SCALE + SHIFT), 3.71 * SCALE, 1.61 * SCALE, side)
            parts.append((w, t, held(w, 2 + axle)))
    return parts


def held(v, bone):
    s = np.zeros((len(v), 8), "u1")
    s[:, 0] = bone
    s[:, 4] = 255
    return s


def weld(parts):
    """Join the parts and store each different corner once, in order of use."""
    v = np.concatenate([p[0] for p in parts])
    s = np.concatenate([p[2] for p in parts])
    start = np.cumsum([0] + [len(p[0]) for p in parts])
    f = np.concatenate([p[1] + a for p, a in zip(parts, start)])
    both = np.concatenate([v.view("u1").reshape(len(v), -1), s], 1)
    order = f.ravel()
    _, first, same = np.unique(both[order], axis=0, return_index=True, return_inverse=True)
    rank = np.argsort(np.argsort(first))
    keep = order[np.sort(first)]
    return v[keep], rank[same.ravel()].reshape(-1, 3), s[keep]


def gather(v):
    """Let the soldier's neighbouring faces use the same corners. Each face has its own spot
    in its swatch, so corners that differ only in that spot are moved together, none by more
    than one texel. Nothing else about them changes."""
    size = np.array([65535 / 768, 65535 / 512])
    at = v["uv"] / size
    same = v.copy()
    same["uv"] = at // 64
    _, group = np.unique(same, return_inverse=True)
    for g in range(group.max() + 1):
        left = np.flatnonzero(group == g)
        while len(left):
            # The spot with the most others within reach takes them all.
            close = (np.abs(at[left, None] - at[left]).max(2) <= 0.99).astype(int)
            near = close[close.sum(1).argmax()] > 0
            v["uv"][left[near]] = np.rint((at[left[near]].max(0) + at[left[near]].min(0)) / 2 * size)
            left = left[~near]


def poses(q):
    """The same motion about the wheels' new middles, on a smaller vehicle."""
    q = q.astype(float).copy()
    turn = q[:, 1:, :, :3]
    q[:, 1:, :, 3] = SCALE * q[:, 1:, :, 3] + SHIFT - turn @ SHIFT
    # Recoil and collapse tip the hull. Raise it by whatever would push the ramp into the stone.
    toe = np.array([on_ramp(s * WIDE / 2, LONG, -TOE) for s in (1, -1)])
    low = (np.einsum("rij,cj->rci", q[:, 1, :, :3], toe) + q[:, 1, None, :, 3])[:, :, 2].min(1)
    lift = np.maximum(0, STONE + 0.02 - low)
    assert lift[0] == 0 and lift[1:25].max() == 0
    q[:, 1, 2, 3] += lift
    return q.astype("<f4")


def copy_of(near, hidden, with_soldier=True):
    """One copy of the model. `hidden` lists the faces to leave out (hidden.py)."""
    v, f, s = source(PACK)[1][0 if near else 1]
    source_hull = v["p"][s[:, 0] == 1].copy()
    parts = carrier(v, f, s, near)
    extra = [rear(source_hull), ramp(near)]
    if with_soldier:
        _, body, walk = source(BODY)
        extra.append(soldier(body, walk, near))
    v, f, s = weld(parts + [(w, t, held(w, 1)) for w, t in extra])
    if hidden:
        assert hidden["of"] == len(f), "the shapes changed: run hidden.py"
        v, f, s = weld([(v, np.delete(f, hidden["faces"], 0), s)])
    return v, f, s


def build(with_soldier=True):
    manifest, _, q = source(PACK)
    out = {name: bytearray() for name in DATA}
    out["poses.f32"] += poses(q).tobytes()
    # The list belongs to the finished model, so the ramp alone keeps every face.
    hidden = json.loads((HERE / "hidden.json").read_text()) if with_soldier else None
    top = reach = 0
    for level in manifest["models"]["carrier"]["levels"]:
        near = level["corners"][0] == 0
        v, f, s = copy_of(near, hidden if near else None, with_soldier)
        top = max(top, float(v["p"][:, 2].max()))
        reach = max(reach, float(np.linalg.norm(v["p"][:, :2], axis=1).max()))
        level["corners"] = [len(out["mesh.v"]) // CORNER.itemsize, len(v)]
        level["indices"] = [len(out["mesh.i"]) // 2, f.size]
        out["mesh.v"] += v.tobytes()
        out["mesh.i"] += f.astype("<u2").tobytes()
        out["skin.v"] += s.tobytes()
    model = manifest["models"]["carrier"]
    model["high"] = round(top, 3)
    model["radius"] = round(reach, 3)
    manifest["clips"]["march"]["stride"] = round(manifest["clips"]["march"]["stride"] * SCALE, 3)
    manifest["base"]["rest"] = 2.6
    for name, data in out.items():
        manifest["sha256"][name] = hashlib.sha256(data).hexdigest()
    return manifest, out


def limits(manifest, out):
    """The design review's limits (issue 3496), on the finished files, over every pose. The fine
    copy may have no more triangles or corners than the closed carrier it replaces."""
    v = np.frombuffer(bytes(out["mesh.v"]), CORNER)
    i = np.frombuffer(bytes(out["mesh.i"]), "<u2").astype(int)
    s = np.frombuffer(bytes(out["skin.v"]), "u1").reshape(-1, 8)
    q = np.frombuffer(bytes(out["poses.f32"]), "<f4").reshape(-1, manifest["bones"], 3, 4)
    size = sum(map(len, out.values())) + (PACK / "paint.webp").stat().st_size
    assert size <= 600_000 and manifest["bones"] <= 7
    print(f"pack {size} bytes")
    for name, (gap, reach) in zip(("fine", "coarse"), hinge.check(manifest, {n: bytes(d) for n, d in out.items()})):
        print(f"{name}: hinge middle {gap:.3f} outside the ramp, hull floor at {reach:.0%} of the rod's radius, worst of every pose")
    toes = on_ramp(0, LONG)
    slope = np.degrees(np.arctan2(HINGE[2] - toes[2], HINGE[1] - toes[1]))
    assert slope <= 30
    for level, most, name in zip(manifest["models"]["carrier"]["levels"], ((3198, 6259), (2870, 6000)), ("fine", "coarse")):
        a, n = level["corners"]
        b, k = level["indices"]
        assert k // 3 <= most[0] and n <= most[1], (name, k // 3, n)
        w, t = v[a : a + n], s[a : a + n]
        assert i[b : b + k].max() < n
        out_at = np.einsum("rij,cj->rci", q[:, 1, :, :3], w["p"][t[:, 0] == 1]) + q[:, 1, None, :, 3]
        behind = w["p"][t[:, 0] == 1][:, 1] < HINGE[1] - 0.6
        far = np.linalg.norm(out_at[:, behind, :2], axis=2).max(1)
        whole = np.linalg.norm(out_at[..., :2], axis=2).max()
        strike = slice(25, 61)
        assert far[0] <= 18.7 and far[strike].max() <= 20 and far.max() <= 20
        # Boots, ramp and stone.
        rest = out_at[0][behind]
        assert rest[:, 2].min() >= STONE and out_at[:, behind, 2].min() >= STONE
        above = (rest[:, 2].min() - STONE, out_at[:, behind, 2].min() - STONE)
        # The soldier alone has a gloss of 5. Each boot rests on the treads and never sinks in.
        man = rest[w["extra"][t[:, 0] == 1][behind][:, 1] == 5]
        boots = []
        for along, across in STEPS.values() if len(man) else ():
            foot = (np.abs((man - HINGE) @ down - along) < 1.3) & (np.abs(man[:, 0] - across) < 0.8)
            boots.append(round(float(((man[foot] - HINGE) @ up).min() - TREAD), 3))
            assert -0.02 <= boots[-1] <= 0.1, boots
        tyres = np.linalg.norm(w["p"][t[:, 0] == 3][:, 1:] - (np.array([0, -11.72 + 7.95, 6.482]) * SCALE + SHIFT)[1:], axis=1).max()
        assert abs(2 * np.pi * tyres - manifest["clips"]["march"]["stride"]) < 0.02
        tall = np.ptp(man[:, 2]) if len(man) else 0
        assert tall <= 12.5, tall
        print(f"{name}: {k // 3} triangles, {n} corners; slope {slope:.1f}; ramp and soldier reach {far[0]:.2f} at rest, "
              f"{far[strike].max():.2f} in the strike, {far.max():.2f} at most; whole vehicle {whole:.2f}; "
              f"toe {above[0]:.2f} above the stone, {above[1]:.2f} at least; soldier {tall:.2f} tall, boots {boots} above the treads; tyre radius {tyres:.3f}")


def main():
    manifest, out = build("--no-soldier" not in sys.argv)
    limits(manifest, out)
    text = json.dumps(manifest, sort_keys=True) + "\n"
    if "--check" in sys.argv:
        assert text == (PACK / "manifest.json").read_text(), "manifest.json differs"
        for name, data in out.items():
            assert data == (PACK / name).read_bytes(), f"{name} differs"
        return
    for name, data in out.items():
        (PACK / name).write_bytes(data)
    (PACK / "manifest.json").write_text(text)


if __name__ == "__main__":
    main()
