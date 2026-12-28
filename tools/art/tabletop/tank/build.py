#!/usr/bin/env python3
"""Build the 3D map's Tank: `assets/tabletop/unit-tank/`.

    python3 tools/art/tabletop/tank/build.py           write the pack
    python3 tools/art/tabletop/tank/build.py --check    rebuild it in memory and compare the hashes
    python3 tools/art/tabletop/tank/build.py --out DIR  write it somewhere else

Needs NumPy and Pillow only. Every surface and colour of the vehicle is a number in this file; no picture is read but the
stone's own. `kept/` holds what the Tank had before and still has: the stone's mesh and picture, and the poses. That is art,
under LICENSE-ART like the pack. `parts.json` is the parts list, and `measure.py` prints its sizes and contrast.

Map units: x to the vehicle's left, y ahead, z up. These axes are left-handed. Faces are written so that the usual cross product
points outward, and `level` turns them round for the game. Heights in this file count from the top of the stone.
"""
import argparse
import hashlib
import json
import math
from io import BytesIO
from pathlib import Path

import numpy as np
from PIL import Image

from measure import camera, raster

HERE = Path(__file__).resolve().parent
KEPT = HERE / "kept"
PACK = HERE.parents[3] / "assets/tabletop/unit-tank"
LIMIT = 610_000
STONE = 2.772
SHEET = (768, 512)
QUALITY = 92
CORNER = np.dtype([("p", "<f4", 3), ("n", "i1", 4), ("uv", "<u2", 2), ("x", "u1", 4)])
HOLD = np.dtype([("b", "u1", 4), ("s", "u1", 4)])

# How finely a part is built. The map draws FAR and NEAR. WHOLE has every bolt and shoe: the shadows painted into the hull and
# turret are taken from it, and it is not in the pack.
FAR, NEAR, WHOLE = 0, 1, 2

# Where each picture lies on the sheet: left, top, width, height. The stone's own part is 512..768 by 0..256.
HULL = (4, 4, 248, 296)
TURRET = (260, 4, 216, 216)
NOSE = (260, 228, 112, 104)
TREAD = (380, 228, 128, 48)
SIDE = (380, 280, 128, 14)
INNER = (380, 298, 128, 14)
WHEEL = (380, 316, 72, 72)
SPROCKET = (260, 336, 80, 80)
IDLER = (380, 392, 72, 72)
RUBBER = (456, 316, 52, 52)
SPRING = (456, 372, 52, 24)
GLASS = (456, 400, 24, 24)
DARK = (484, 400, 24, 24)
PLAIN = (516, 260, 248, 248)
GRIME = (4, 308, 248, 200)
BARREL = (262, 424, 110, 80)


# ---------------------------------------------------------------- shapes

class Solid:
    """Faces, each corner with its place, its place on the sheet and its direction."""

    def __init__(self):
        self.p, self.uv, self.n, self.gloss = [], [], [], []

    def add(self, p, uv, n, gloss=45):
        self.p.append(np.asarray(p, float))
        self.uv.append(np.asarray(uv, float))
        self.n.append(np.asarray(n, float))
        self.gloss.append(np.full(len(p), gloss))

    def mesh(self, v, f, uv, crease=45, gloss=45):
        """Triangles over shared places. Neighbours that turn by less than `crease` degrees shade as one surface."""
        v, f = np.asarray(v, float), np.asarray(f, int)
        p = v[f]
        flat = np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0])
        size = np.linalg.norm(flat, axis=1)
        keep = size > 1e-7
        p, flat, size, f = p[keep], flat[keep], size[keep], f[keep]
        uv = np.asarray(uv, float)
        uv = (uv[f] if uv.ndim == 2 else uv[keep])
        unit = flat / size[:, None]
        _, at = np.unique(np.round(p.reshape(-1, 3), 4), axis=0, return_inverse=True)
        at = at.reshape(-1)
        n = np.zeros((len(at), 3))
        order = np.argsort(at, kind="stable")
        ends = np.flatnonzero(np.diff(at[order])) + 1
        for group in np.split(order, ends):
            own = group // 3
            close = unit[own] @ unit[own].T > math.cos(math.radians(crease))
            n[group] = close @ flat[own]
        n /= np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-9)
        self.add(p, uv, n.reshape(-1, 3, 3), gloss)

    def take(self, other, turn=np.eye(3), at=(0, 0, 0), mirror=False):
        turn = np.asarray(turn, float)
        for p, uv, n, g in zip(other.p, other.uv, other.n, other.gloss):
            p, n = p @ turn.T + at, n @ turn.T
            if mirror:
                p, n = p * [-1, 1, 1], n * [-1, 1, 1]
                p, uv, n = p[:, ::-1], uv[:, ::-1], n[:, ::-1]
            self.add(p, uv, n, g[0])

    def all(self):
        return (np.concatenate(self.p), np.concatenate(self.uv), np.concatenate(self.n), np.concatenate(self.gloss))


def grid(rows, cols, wrap=False):
    """Two triangles for each cell of a grid of places, row by row."""
    out = []
    for r in range(rows - 1):
        for c in range(cols if wrap else cols - 1):
            d = (c + 1) % cols
            a, b, e, g = r * cols + c, r * cols + d, (r + 1) * cols + c, (r + 1) * cols + d
            out += [(a, b, g), (a, g, e)]
    return np.array(out)


def patch(p, box=PLAIN, scale=7.5, shift=0):
    """A place on a plain patch of paint. The three axes slide past each other, so no side is squeezed to a line."""
    x, y, z = np.moveaxis(np.asarray(p, float), -1, 0)
    a, b = x + 0.55 * z, y + 0.65 * z
    a, b = a - a.mean(), b - b.mean()
    reach = max(np.abs(a).max() * 2 / (box[2] - 6), np.abs(b).max() * 2 / (box[3] - 6), 1e-9)
    scale = min(scale, 1 / reach)
    a, b = a * scale, b * scale
    # Each part shows another piece of the patch.
    free = [(box[2] - 6) / 2 - np.abs(a).max(), (box[3] - 6) / 2 - np.abs(b).max()]
    a = a + math.sin(shift * 2.4) * free[0]
    b = b + math.cos(shift * 3.7) * free[1]
    return np.stack([box[0] + box[2] / 2 + a, box[1] + box[3] / 2 + b], -1)


def block(size, bevel=0.15, taper=(1, 1), box=PLAIN, shift=0, gloss=45, fine=WHOLE):
    """A box with worn edges, its middle at 0. `taper` narrows x and y toward its foot, which nobody sees and is left open.
    The copies the map draws have hard edges."""
    s, half = Solid(), np.asarray(size, float) / 2
    bevel = min(bevel, half.min() * 0.8) if fine == WHOLE else 0
    signs = [np.array([a, b, c]) for a in (-1, 1) for b in (-1, 1) for c in (-1, 1)]

    def corner(axis, sign):
        at = sign * (half - bevel)
        at[axis] = sign[axis] * half[axis]
        low = 1 - (at[2] / half[2] + 1) / 2
        return at * [1 + (taper[0] - 1) * low, 1 + (taper[1] - 1) * low, 1]

    faces = []
    for axis in range(3):
        for side in (-1, 1) if axis < 2 else (1,):
            u, w = (axis + 1) % 3, (axis + 2) % 3
            ring = []
            for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
                sign = np.zeros(3)
                sign[axis], sign[u], sign[w] = side, a, b
                ring.append((axis, sign))
            faces.append(ring if side > 0 else ring[::-1])
    for axis in range(3 if fine == WHOLE else 0):
        u, w = (axis + 1) % 3, (axis + 2) % 3
        for a in (-1, 1):
            for b in (-1, 1):
                if -1 in ([a] if u == 2 else [b] if w == 2 else []):
                    continue
                ends = []
                for e in (-1, 1):
                    sign = np.zeros(3)
                    sign[axis], sign[u], sign[w] = e, a, b
                    ends.append(sign)
                faces.append([(u, ends[0]), (w, ends[0]), (w, ends[1]), (u, ends[1])])
    for sign in signs if fine == WHOLE else ():
        if sign[2] < 0:
            continue
        faces.append([(k, sign.astype(float)) for k in range(3)])
    p, n = [], []
    for ring in faces:
        at = [corner(k, sign.copy()) for k, sign in ring]
        out = [np.eye(3)[k] * sign[k] for k, sign in ring]
        for t in range(1, len(ring) - 1):
            q = np.array([at[0], at[t], at[t + 1]])
            m = np.array([out[0], out[t], out[t + 1]])
            if np.cross(q[1] - q[0], q[2] - q[0]) @ m.sum(0) < 0:
                q, m = q[::-1], m[::-1]
            p.append(q)
            n.append(m)
    p = np.array(p)
    s.add(p, patch(p, box, shift=shift), np.array(n), gloss)
    return s


def lathe(rings, sides, uv=None, box=PLAIN, crease=40, shift=0, gloss=45, turn=0.0, start=0.0, sweep=math.tau):
    """Rings of (radius, height) round the z axis, foot first. `uv(p)` places it on the sheet."""
    whole = sweep >= math.tau - 1e-6
    count = sides if whole else sides + 1
    a = turn + start + np.arange(count) * sweep / sides
    v = np.array([[r * math.cos(t), r * math.sin(t), h] for r, h in rings for t in a])
    s = Solid()
    s.mesh(v, grid(len(rings), count, whole), patch(v, box, shift=shift) if uv is None else uv(v), crease, gloss)
    return s


def turned(axis, degrees):
    c, s = math.cos(math.radians(degrees)), math.sin(math.radians(degrees))
    a, b = (axis + 1) % 3, (axis + 2) % 3
    m = np.eye(3)
    m[a, a], m[a, b], m[b, a], m[b, b] = c, -s, s, c
    return m


OUT = np.array([[0, 0, 1], [1, 0, 0], [0, 1, 0]], float)  # a lathe's axis to the vehicle's left
AHEAD = np.array([[0, 1, 0], [0, 0, 1], [1, 0, 0]], float)  # and ahead


# ---------------------------------------------------------------- the vehicle

# The cast hull from tail to nose: y, half its width, its foot, its top, how square its shoulders are.
CAST = np.array([
    (-17.0, 8.0, 9.0, 10.2, 2.8), (-16.7, 8.4, 9.0, 11.2, 3.0), (-16.0, 8.6, 9.0, 12.1, 3.4), (-14.5, 8.75, 9.0, 12.7, 3.8),
    (-10.0, 8.75, 9.0, 13.2, 4.2), (-4.0, 8.75, 9.0, 13.6, 4.3), (4.0, 8.75, 9.0, 13.6, 4.2), (6.5, 8.75, 9.0, 13.3, 3.8),
    (8.5, 8.6, 9.0, 12.6, 3.4), (10.5, 8.0, 8.9, 11.5, 3.0), (12.5, 6.9, 8.2, 10.2, 2.8), (14.2, 5.85, 7.4, 8.95, 2.7),
    (15.2, 5.2, 6.6, 7.9, 2.5)])
IDLER_AT, SPROCKET_AT, WHEELS = (-13.9, 4.85), (13.9, 5.15), (-9.9, -5.94, -1.98, 1.98, 5.94, 9.9)
IDLER_R, SPROCKET_R, WHEEL_R, WHEEL_Z = 2.75, 2.95, 1.96, 2.71
TRACK_X = (5.35, 8.65)
BAND, SHOE = 0.4, 0.34
SHOES = 56
TURRET_Y, TURRET_Z = -0.2, 13.35
DOME = np.array([(0.95, -0.3), (0.99, 0.35), (1.0, 1.2), (0.99, 2.3), (0.96, 3.3), (0.89, 4.25), (0.77, 4.95), (0.58, 5.42),
                 (0.3, 5.68), (0.0, 5.74)])


def cast(y):
    return [np.interp(y, CAST[:, 0], CAST[:, k]) for k in range(1, 5)]


def section(y, across):
    """The hull's outline at `y`: `across` runs from -1, the foot of its right side, over the top to 1."""
    w, foot, top, n = cast(y)
    t = np.linspace(0, math.pi, 241)
    c, s = np.cos(t), np.sin(t)
    x = -w * np.sign(c) * np.abs(c) ** (2 / n)
    z = foot + (top - foot) * np.abs(s) ** (2 / n)
    run = np.concatenate([[0], np.cumsum(np.hypot(np.diff(x), np.diff(z)))])
    at = (np.asarray(across) + 1) / 2 * run[-1]
    return np.stack([np.interp(at, run, x), np.full(np.shape(at), float(y)), np.interp(at, run, z)], -1)


def deck(x, y):
    """The hull's top and which way it faces, for what stands on it."""
    def z(x, y):
        w, foot, top, n = cast(y)
        return foot + (top - foot) * max(1 - (abs(x) / w) ** n, 0) ** (1 / n)
    e = 0.05
    n = np.array([-(z(x + e, y) - z(x - e, y)) / (2 * e), -(z(x, y + e) - z(x, y - e)) / (2 * e), 1.0])
    return z(x, y), n / np.linalg.norm(n)


def dome(angle, k):
    """The turret's outline: `k` counts the rows of DOME, the foot first."""
    r, z = np.interp(k, range(len(DOME)), DOME[:, 0]), np.interp(k, range(len(DOME)), DOME[:, 1])
    c, s = np.cos(angle), np.sin(angle)
    # Longer behind than ahead, a little square in plan.
    long = np.where(s < 0, 7.5, 6.4)
    round_ = (np.abs(c / 6.3) ** 2.35 + np.abs(s / long) ** 2.35) ** (-1 / 2.35)
    # The overhang behind stands clear of the deck.
    lift = np.where(s < 0, 0.7 * (-s) ** 3, 0) * np.clip(1 - z / 2.2, 0, 1)
    return np.stack([round_ * r * c, TURRET_Y + round_ * r * s, TURRET_Z + z + lift], -1)


def up_to(n):
    """A turn that stands a part on ground facing `n`."""
    n = np.asarray(n, float)
    x = np.cross([0, 1, 0], n)
    x /= np.linalg.norm(x)
    return np.stack([x, np.cross(n, x), n], 1)


def disc(box, r, shift=0):
    """Where the face of a wheel lies on its round picture; the tyre takes the picture's outer ring."""
    def at(v):
        far = np.hypot(v[:, 0], v[:, 1])
        k = np.minimum(far / r, 1) * (box[2] / 2 - 1.5) / np.maximum(far, 1e-6)
        c, s = math.cos(shift), math.sin(shift)
        a, b = v[:, 0] * c - v[:, 1] * s, v[:, 0] * s + v[:, 1] * c
        return np.stack([box[0] + box[2] / 2 + a * k, box[1] + box[3] / 2 + b * k], -1)
    return at


def path():
    """The inside of the track, once round from the middle of its foot: places, and the ways ahead and out."""
    a = np.linspace(0, math.tau, 721)[:-1]
    rounds = [(*IDLER_AT, IDLER_R), (*SPROCKET_AT, SPROCKET_R)] + [(y, WHEEL_Z, WHEEL_R) for y in WHEELS]
    # A tight belt touches whatever lies farthest out in each direction.
    way = np.stack([np.sin(a), -np.cos(a)], -1)
    reach = np.array([[w @ [y, z] + r for y, z, r in rounds] for w in way])
    best = reach.argmax(1)
    at = np.array([[rounds[b][0], rounds[b][1]] + w * rounds[b][2] for b, w in zip(best, way)])
    at = np.concatenate([at, at[:1]])
    run = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(at, axis=0), axis=1))])
    keep = np.concatenate([[True], np.diff(run) > 1e-6])
    return at[keep], run[keep]


def belt(parts):
    at, run = path()
    s = np.arange(parts + 1) * run[-1] / parts
    p = np.stack([np.interp(s, run, at[:, k]) for k in (0, 1)], -1)
    ahead = np.stack([np.interp(s + 0.25, run, at[:, k], period=run[-1]) - np.interp(s - 0.25, run, at[:, k], period=run[-1])
                      for k in (0, 1)], -1)
    ahead /= np.linalg.norm(ahead, axis=1, keepdims=True)
    return p, ahead, np.stack([ahead[:, 1], -ahead[:, 0]], -1)


def track(fine):
    """One track, the vehicle's left. The wheel layout above is its only input. It doesn't move."""
    s = Solid()
    parts = SHOES if fine else 28
    p, ahead, out = belt(parts)
    x0, x1 = TRACK_X
    # Far copy: the band alone, as thick as band and shoe.
    thick = np.full(len(p), BAND if fine == WHOLE else BAND + SHOE * 0.8)
    shoes, joints = np.arange(parts), np.arange(parts + 1)
    if fine == NEAR:
        # Shoes round the two ends only, where they make the outline. The band is thin under them and thick between.
        shoes = shoes[np.abs(p[:-1, 0] + p[1:, 0]) / 2 > 13]
        thick = np.interp(np.abs(p[:, 0]), [12, 13], [thick[0], BAND])
        # It needs a joint only where it bends or changes, or where its picture starts again.
        bend = np.einsum("ij,ij->i", ahead, np.roll(ahead[:-1], 1, 0)[np.arange(parts + 1) % parts]) < math.cos(math.radians(3))
        joints = joints[bend | np.roll(bend, -1) | (joints % 8 == 0) | (np.abs(np.abs(p[:, 0]) - 12.5) < 1.2)]

    def strip(xa, da, xb, db, box, n):
        a = np.column_stack([np.full(len(p), xa), p + out * np.reshape(da, (-1, 1))])
        b = np.column_stack([np.full(len(p), xb), p + out * np.reshape(db, (-1, 1))])
        for i, end in zip(joints[:-1], joints[1:]):
            if fine == NEAR and box is TREAD and i in shoes:
                continue  # the shoes meet at their feet and cover it
            per = (end - i) * SHOES // parts
            u0 = (i * SHOES // parts % 8) / 8
            u = [box[0] + (u0 + k * per / 8) * (box[2]) for k in (0, 1)]
            u = [min(max(k, box[0] + 0.6), box[0] + box[2] - 0.6) for k in u]
            w = [box[1] + 1, box[1] + box[3] - 1]
            q = np.array([a[i], b[i], b[end], a[end]])
            t = np.array([[u[0], w[0]], [u[0], w[1]], [u[1], w[1]], [u[1], w[0]]])
            m = [np.array([n[0], *(out[j] * n[1])]) for j in (i, i, end, end)]
            m = np.array(m)
            for tri in ((0, 1, 2), (0, 2, 3)):
                tri = list(tri)
                c = np.cross(q[tri[1]] - q[tri[0]], q[tri[2]] - q[tri[0]])
                if c @ m[tri].sum(0) < 0:
                    tri = tri[::-1]
                s.add([q[tri]], [t[tri]], [m[tri]], 40)

    strip(x0, thick, x1, thick, TREAD, (0, 1))
    strip(x0, 0, x1, 0, INNER, (0, -1))
    strip(x1, 0, x1, thick, SIDE, (1, 0))
    strip(x0, 0, x0, thick, SIDE, (-1, 0))
    if not fine:
        return s
    mid = (p[:-1] + p[1:]) / 2
    long = np.linalg.norm(p[1] - p[0])
    for i in shoes:
        a = p[i + 1] - p[i]
        a /= np.linalg.norm(a)
        o = np.array([a[1], -a[0]])
        u0 = TREAD[0] + (i % 8) * TREAD[2] / 8
        v, m, t = [], [], []
        for rise, half, wide, lean in ((-0.05, 0.53 if fine == NEAR else 0.45, 0.16, 0.85), (SHOE, 0.35, 0.04, 0.12)):
            for sa, sx in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
                stretch = 1 + (BAND + SHOE) * 0.12
                q = mid[i] + o * (BAND + rise) + a * sa * half * long * stretch
                x = (x0 + x1) / 2 + sx * ((x1 - x0) / 2 + wide)
                v.append([x, *q])
                k = np.array([sx * lean, *(a * sa * lean + o * (1 - lean * 0.45))])
                m.append(k / np.linalg.norm(k))
                t.append([u0 + (0.5 + sa * half * 0.92) * TREAD[2] / 8, TREAD[1] + (0.5 + sx * (0.47 if rise < 0 else 0.42)) * TREAD[3]])
        v, m, t = np.array(v), np.array(m), np.array(t)
        for f in [(4, 5, 6), (4, 6, 7)] + [f for k in range(4) for f in
                                          ((k, (k + 1) % 4, 4 + (k + 1) % 4), (k, 4 + (k + 1) % 4, 4 + k))]:
            f = list(f)
            if np.cross(v[f[1]] - v[f[0]], v[f[2]] - v[f[0]]) @ m[f].sum(0) < 0:
                f = f[::-1]
            s.add([v[f]], [t[f]], [m[f]], 40)
        if fine == NEAR:
            continue
        # The horn that keeps the track between its wheels, near its outer edge where it shows.
        if mid[i][1] < 4 or abs(mid[i][0]) < 12:
            tip = mid[i] - o * 0.62
            q = np.array([[x1 - 0.12, *(mid[i] - a * 0.42)], [x1 - 0.12, *(mid[i] + a * 0.42)],
                          [x1 - 0.3, *(tip + a * 0.12)], [x1 - 0.3, *(tip - a * 0.12)]])
            uv = np.array([[RUBBER[0] + 8 + dx, RUBBER[1] + 8 + dy] for dx, dy in ((0, 0), (8, 0), (6, 6), (2, 6))])
            for f in ((0, 1, 2), (0, 2, 3)):
                f = list(f)
                if np.cross(q[f[1]] - q[f[0]], q[f[2]] - q[f[0]])[0] < 0:
                    f = f[::-1]
                s.add([q[f]], [uv[f]], np.tile([0.97, 0, 0.24], (1, 3, 1)), 40)
    return s


def wheel(box, r, sides, rings, fine, back, shift=0.0, closed=False):
    """A dished wheel facing the vehicle's left: `rings` of (share of the radius, how far out)."""
    far = [(r, back)] + [(r * k, h) for k, h in rings]
    if fine == NEAR:
        far = [far[0], far[1], far[3], far[5], far[7]]
    if not fine:
        far = [far[0], far[1], far[3], (0, rings[-1][1])]
    if closed:
        far = [(0, back)] + far
    return lathe(far, sides, uv=disc(box, r, shift), crease=75, turn=math.pi / sides)


def gear(teeth, root, tip, depth, fine):
    """A toothed plate: its face, and the edge that shows between the teeth."""
    s = Solid()
    a, r = [], []
    for t in range(teeth):
        for da, k in ((-0.36, root), (-0.13, tip), (0.13, tip), (0.36, root)):
            a.append((t + da) * math.tau / teeth)
            r.append(k)
    ring = np.stack([np.array(r) * np.cos(a), np.array(r) * np.sin(a)], -1)
    n = len(ring)
    v = np.concatenate([np.column_stack([ring, np.zeros(n)]), np.column_stack([ring, np.full(n, depth)]), [[0, 0, depth]]])
    at = disc(SPROCKET, tip)(v)
    s.mesh(v, [(n + i, n + (i + 1) % n, 2 * n) for i in range(n)], at, 30)
    if fine == WHOLE:
        s.mesh(v, [f for i in range(n) for f in ((i, (i + 1) % n, n + (i + 1) % n), (i, n + (i + 1) % n, n + i))], at, 20)
    return s


def rib(long, wide, proud):
    """A raised rib along z, its back left open: x is out."""
    v = np.array([[0, -wide, -long], [proud, 0, -long + wide], [0, wide, -long], [0, -wide, long], [proud, 0, long - wide], [0, wide, long]])
    s = Solid()
    s.mesh(v, [(0, 1, 4), (0, 4, 3), (1, 2, 5), (1, 5, 4), (3, 4, 5)], patch(v), 30)
    return s


def bogie(fine):
    """A bracket on the hull, its spring, its two arms and its return roller. The painting has three a side."""
    s = Solid()
    s.take(block((3.0, 3.0, 4.3), 0.22, (1, 0.55), shift=3, fine=fine), at=(6.75, 0, 5.65))
    for side in (-1, 1):
        # From the foot of the bracket to a wheel's hub.
        reach, drop = 1.98, 4.15 - WHEEL_Z
        lean = math.degrees(math.atan2(drop, reach))
        s.take(block((0.5, math.hypot(reach, drop) + 0.7, 0.95), 0.14, shift=5 + side, fine=fine),
               turned(0, -side * lean), (8.3, side * reach / 2, (4.15 + WHEEL_Z) / 2))
        if fine == WHOLE:
            s.take(lathe([(0.44, 0), (0.42, 0.22), (0, 0.3)], 8, shift=2, crease=50), OUT, (8.5, side * 1.98, WHEEL_Z))
    s.take(lathe([(0.8, -2.4), (0.8, 0), (0, 0.18)], 11 if fine == WHOLE else 6, uv=disc(WHEEL, 0.8)), OUT, (8.2, -2.2, 7.1))
    if not fine:
        return s

    def coil(v):
        return np.stack([SPRING[0] + 2 + (np.arctan2(v[:, 1], v[:, 0]) / math.tau + 0.5) * (SPRING[2] - 4),
                         SPRING[1] + 1 + (v[:, 2] + 1.2) / 2.4 * (SPRING[3] - 2)], -1)
    s.take(lathe([(0.55, -1.2), (0.55, 1.2)], 7 if fine == WHOLE else 5, uv=coil), at=(7.9, 2.2, 5.7))
    if fine == NEAR:
        return s
    s.take(block((2.5, 2.0, 0.75), 0.14, shift=7), at=(6.9, 1.9, 7.1))
    s.take(block((2.0, 1.5, 0.5), 0.1, shift=8), turned(0, 12), (7.4, -1.5, 6.6))
    for dy in (-1, 0, 1):
        s.take(rib(1.85, 0.2, 0.22), turned(0, -dy * 7), (8.22, dy * 0.72, 5.75))
    return s


def running(fine):
    s = track(fine)
    sides = 16 if fine == WHOLE else 8
    dish = [(1.0, 0.0), (0.93, 0.14), (0.76, 0.12), (0.68, -0.2), (0.34, -0.1), (0.28, 0.2), (0.0, 0.26)]
    for i, y in enumerate(WHEELS):
        s.take(wheel(WHEEL, WHEEL_R, sides, dish, fine, -2.2, i * 1.1), OUT, (8.0, y, WHEEL_Z))
    s.take(wheel(IDLER, IDLER_R, (9, 9, 20)[fine], dish, fine, -2.4, closed=True), OUT, (8.15, *IDLER_AT))
    s.take(lathe([(0, -2.6), (SPROCKET_R - 0.12, -2.6), (SPROCKET_R - 0.12, 0), (0, 0)], sides, uv=disc(RUBBER, 4)), OUT,
           (8.3, *SPROCKET_AT))
    s.take(gear(13, 2.5, 3.22, 0.34, fine), OUT, (8.44, *SPROCKET_AT))
    if fine:
        cap = [(1.3, 0), (1.2, 0.26), (0.62, 0.3), (0.55, 0.5), (0, 0.55)]
        s.take(lathe(cap if fine == WHOLE else [cap[0], cap[3], cap[4]], (0, 8, 14)[fine], uv=disc(SPROCKET, 3.22), crease=70),
               OUT, (8.76, *SPROCKET_AT))
    for y in (-7.92, 0, 7.92):
        s.take(bogie(fine), at=(0, y, 0))
    return s


def hull(fine):
    s = Solid()
    if fine == WHOLE:
        ys = np.array([-17, -16.7, -16.2, -15.3, -13.5, -10, -6, -2, 2, 5, 6.5, 7.7, 8.8, 9.9, 11, 12.2, 13.3, 14.3, 15.2])
        across = np.sign(q := np.linspace(-1, 1, 23)) * np.abs(q) ** 0.9
    else:
        ys = np.array([-17, -16.2, -14, -4, 4, 7, *((9, 11, 13) if fine else (9.5, 12.2)), 15.2])
        across = np.array([-1, -0.8, -0.64, -0.5, -0.25, 0, 0.25, 0.5, 0.64, 0.8, 1])
    v = np.concatenate([section(y, across) for y in ys])
    uv = np.array([hull_uv(a, y) for y in ys for a in across])
    s.mesh(v, grid(len(ys), len(across)), uv, 60)
    # The tail closes flat.
    ring = section(ys[0], across)
    mid = np.array([[0, ys[0], 9.0]])
    tail = np.concatenate([ring, mid])
    s.mesh(tail, [(i + 1, i, len(ring)) for i in range(len(ring) - 1)], patch(tail, PLAIN), 30)
    # The rounded nose over the gears.
    turn = np.linspace(math.radians(115), math.radians(-95), (7, 9, 13)[fine])
    ends = [(-5.25, 0.8), (-5.0, 0.95), (-4.3, 1.0), (4.3, 1.0), (5.0, 0.95), (5.25, 0.8)]
    if fine != WHOLE:
        ends = [(-5.25, 0.85), (-4.4, 1.0), (4.4, 1.0), (5.25, 0.85)]
    v = np.array([[x, 12.3 + 3.95 * k * math.cos(t), 5.35 + 3.95 * k * math.sin(t)] for t in turn for x, k in ends])
    uv = np.array([[NOSE[0] + 3 + (x / 5.25 + 1) / 2 * (NOSE[2] - 6), NOSE[1] + 3 + i / (len(turn) - 1) * (NOSE[3] - 6)]
                   for i in range(len(turn)) for x, k in ends])
    s.mesh(v, grid(len(turn), len(ends)), uv, 50)
    for side in (-1, 1):
        x = side * 5.25
        rim = np.array([[x, 12.3 + 3.95 * 0.85 * math.cos(t), 5.35 + 3.95 * 0.85 * math.sin(t)] for t in turn] + [[x, 11, 5]])
        f = np.array([(i, i + 1, len(turn)) for i in range(len(turn) - 1)])
        s.mesh(rim, f if side > 0 else f[:, ::-1], patch(rim, GRIME), 30)
    # The hull between the tracks, and the shadowed underside of the shoulders over them.
    s.take(block((10.3, 28.6, 7.6), 0.35, box=GRIME, shift=1, gloss=30, fine=fine), at=(0, -2.0, 5.3))
    under = np.array([[side * x, y, 9.02] for side in (-1, 1) for y in (-16.9, 9.5) for x in (4.9, 8.6)])
    s.mesh(under, [(0, 1, 3), (0, 3, 2), (4, 7, 5), (4, 6, 7)], np.tile([[DARK[0] + 12, DARK[1] + 12]], (8, 1)), 30, 20)
    # A thin lip along the foot of the shoulders.
    for side in (-1, 1):
        s.take(block((0.3, 25.0, 0.42), 0.1, shift=4, fine=fine), at=(side * 8.8, -4.2, 9.14))
        s.take(fender(fine), mirror=side < 0)
    s.take(block((9.6, 0.5, 5.4), 0.2, box=GRIME, shift=5, fine=fine), turned(0, -8), (0, -16.3, 6.5))
    return s


def hull_uv(across, y):
    return [HULL[0] + 3 + (across + 1) / 2 * (HULL[2] - 6), HULL[1] + 3 + (y + 17) / 32.2 * (HULL[3] - 6)]


def fender(fine):
    """The curved guard over the front of a track, thick enough to show its edge."""
    s = Solid()
    y = np.array([7.6, 9.5, 11.5, 13.5, 15.2, 16.6, 17.6, 18.2] if fine == WHOLE else [7.6, 11.5, 14.5, 16.6, 18.2])
    z = np.interp(y, [7.6, 11.5, 13.5, 15.2, 16.6, 17.6, 18.2], [9.35, 9.4, 9.32, 9.05, 8.55, 7.95, 7.45])
    x0, x1, thick = 5.0, 8.92, 0.34
    rows = []
    for a, b in zip(y, z):
        rows.append([[x0, a, b + 0.22], [x1 - 0.5, a, b + 0.1], [x1 - 0.06, a, b - 0.08], [x1, a, b - thick], [x0, a, b - thick]])
    v = np.array(rows).reshape(-1, 3)
    s.mesh(v, grid(len(y), 5), patch(v, PLAIN, shift=6), 50)
    end = np.array(rows[-1])
    s.mesh(end, [(0, 1, 2), (0, 2, 3), (0, 3, 4)], patch(end, PLAIN, shift=2), 30)
    return s


def turret(fine):
    s = Solid()
    sides = (14, 16, 30)[fine]
    rows = list(range(len(DOME))) if fine == WHOLE else [0, 2, 4, 5.5, 7, 9]
    a = np.arange(sides) * math.tau / sides
    v = np.concatenate([dome(a, k) for k in rows[:-1]] + [dome(a[:1], rows[-1])])
    uv = np.concatenate([turret_uv(a, k) for k in rows[:-1]] + [turret_uv(a[:1], rows[-1])])
    f = grid(len(rows) - 1, sides, True)
    last, top = (len(rows) - 2) * sides, len(v) - 1
    f = np.concatenate([f, [(last + i, last + (i + 1) % sides, top) for i in range(sides)]])
    s.mesh(v, f, uv, 60)
    # A cast collar, then the gun's rounded shield in its recess.
    for size, at, n, box in (((3.75, 1.3, 2.4), (0, 4.75, 15.95), 5.0, GRIME), ((3.2, 2.6, 2.05), (0, 5.1, 15.95), 3.2, PLAIN)):
        s.take(pillow(size, n, (10, 10, 18)[fine], (3, 3, 6)[fine], box), AHEAD, at)
    r = [(1.4, 0), (1.35, 0.5), (1.05, 0.9), (0.95, 1.4), (0.68, 1.6), (0.55, 11.5), (0.64, 11.6), (0.64, 12.4), (0.34, 12.45)]
    if fine == NEAR:
        r = [(1.4, 0.2), (0.95, 1.4), (0.66, 1.7), (0.55, 11.5), (0.64, 11.6), (0.64, 12.45), (0.34, 12.45)]
    if not fine:
        r = [(1.4, 0.2), (0.95, 1.4), (0.66, 1.7), (0.6, 12.45), (0.3, 12.45)]
    s.take(lathe(r, (6, 8, 14)[fine], uv=barrel_uv), AHEAD, (0, 7.15, 16.0))
    s.take(lathe([(0.36, 0), (0, 0)], (6, 8, 10)[fine], uv=disc(DARK, 1)), AHEAD, (0, 7.15 + 12.44, 16.0))
    # The commander's cupola, on the right, and the loader's hatch.
    at = (-2.45, -2.2, TURRET_Z + 4.75)
    rim = [(2.4, -0.4), (2.35, 0.4), (2.12, 0.55), (2.0, 1.6), (1.8, 1.85), (1.0, 1.95), (0, 1.98)]
    if fine == NEAR:
        rim = [rim[k] for k in (0, 2, 3, 4, 6)]
    s.take(lathe(rim, (9, 10, 18)[fine], shift=5, crease=40 if fine else 50), at=at)
    pane = Solid()
    q = np.array([[0, -0.42, -0.22], [0, 0.42, -0.22], [0, 0.42, 0.22], [0, -0.42, 0.22]])
    pane.mesh(q, [(0, 1, 2), (0, 2, 3)], np.tile([[DARK[0] + 12.0, DARK[1] + 12.0]], (4, 1)))
    for i in range(8):
        turn = turned(2, (i + 0.5) * 45)
        if fine == WHOLE:
            s.take(block((0.32, 1.22, 0.74), 0.1, shift=i), turn, np.add(at, turn @ [2.08, 0, 1.07]))
        s.take(pane, turn, np.add(at, turn @ [2.26 if fine == WHOLE else 2.12, 0, 1.07]))
    s.take(block((2.9, 2.3, 0.4), 0.14, shift=6, fine=fine), turned(1, 11), (2.6, -0.9, TURRET_Z + 5.42))
    if fine:
        s.take(block((1.6, 0.35, 0.3), 0.1, shift=3, fine=fine), turned(2, 25), np.add(at, (0, 0, 2.0)))
    if fine == WHOLE:
        s.take(block((1.1, 0.22, 0.24), 0.08, shift=2), turned(1, 11), (2.6, -0.9, TURRET_Z + 5.72))
        s.take(block((0.9, 0.7, 0.7), 0.14, shift=1), at=(2.1, 2.3, TURRET_Z + 5.45))
        s.take(block((0.9, 0.7, 0.7), 0.14, shift=2), at=(-1.4, 2.6, TURRET_Z + 5.4))
    if fine:
        for x, y, z, spin in ((-5.35, 2.4, 3.75, 25), (5.35, 2.4, 3.75, -25), (-4.6, -5.0, 3.85, -30), (4.6, -5.0, 3.85, 30)):
            s.take(ring(0.5, 0.17, EYE[fine]), turned(2, spin), (x, y, TURRET_Z + z + 0.3))
    return s


def turret_uv(angle, k):
    run = np.concatenate([[0], np.cumsum(np.hypot(np.diff(DOME[:, 0]) * 6.4, np.diff(DOME[:, 1])))])
    r = 1 - np.interp(k, range(len(DOME)), run) / run[-1]
    half = TURRET[2] / 2 - 3
    return np.stack([TURRET[0] + TURRET[2] / 2 + r * half * np.cos(angle), TURRET[1] + TURRET[3] / 2 + r * half * np.sin(angle)], -1)


def barrel_uv(v):
    """The gun's own picture: along it, and from its underside to its top."""
    up = v[:, 0] / np.maximum(np.hypot(v[:, 0], v[:, 1]), 1e-6)
    return np.stack([BARREL[0] + 3 + v[:, 2] / 12.45 * (BARREL[2] - 6), BARREL[1] + BARREL[3] / 2 - up * (BARREL[3] / 2 - 3)], -1)


def pillow(size, n, sides, rows, box):
    """The front half of a rounded block, its face along z."""
    a = np.arange(sides) * math.tau / sides
    c, d = np.cos(a), np.sin(a)
    v = []
    for t in np.linspace(0, math.pi / 2, rows + 1)[:-1]:
        r, h = math.cos(t) ** (2 / n), math.sin(t) ** (2 / n)
        v += [[size[2] * r * np.sign(q) * abs(q) ** (2 / n), size[0] * r * np.sign(p) * abs(p) ** (2 / n), size[1] * h] for p, q in
              zip(c, d)]
    v = np.array(v + [[0, 0, size[1]]])
    f = np.concatenate([grid(rows, sides, True), [((rows - 1) * sides + i, (rows - 1) * sides + (i + 1) % sides, len(v) - 1)
                                                   for i in range(sides)]])
    s = Solid()
    p = v[f]
    out = np.einsum("ij,ij->i", np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0]), p.mean(1))
    f[out < 0] = f[out < 0][:, ::-1]
    s.mesh(v, f, patch(v, box, shift=3), 60)
    return s


EYE = (0, 4, 8)  # the sides of a lifting eye, by how finely it is built


def ring(r, thick, sides):
    """A lifting eye, standing in the x-z plane."""
    v = [[(r + thick * math.cos(b)) * math.cos(a), thick * math.sin(b), (r + thick * math.cos(b)) * math.sin(a)]
         for a in np.arange(sides) * math.tau / sides for b in np.arange(3) * math.tau / 3]
    f = []
    for i in range(sides):
        for k in range(3):
            a, b = i * 3 + k, i * 3 + (k + 1) % 3
            c, d = (i + 1) % sides * 3 + k, (i + 1) % sides * 3 + (k + 1) % 3
            f += [(a, b, d), (a, d, c)]
    s = Solid()
    f = np.array(f)
    v = np.array(v)
    s.mesh(v, f[:, ::-1] if winding(v, f) < 0 else f, patch(v), 130)
    return s


def winding(v, f):
    p = v[f]
    return np.einsum("ij,ij->i", p[:, 0], np.cross(p[:, 1], p[:, 2])).sum()


def gear_on_deck(fine):
    """What the painting shows on the hull: hatches, lamps, eyes, the chest, two fuel cans and a rolled sheet."""
    s = Solid()
    for x in (-3.1, 3.1):
        z, n = deck(x, 8.3)
        s.take(block((2.9, 2.6, 0.9), 0.24, shift=x, fine=fine), up_to(n), (x, 8.3, z + 0.15))
        if fine == WHOLE:
            s.take(block((1.3, 0.5, 0.3), 0.1, shift=x + 1), up_to(n), np.array([x, 8.3, z + 0.15]) + n * 0.55)
    for side in (-1, 1):
        x, y = side * 5.5, 11.9
        z = 10.9
        lamp = [(0.35, -1.1), (0.62, -0.75), (1.0, 0.1), (1.02, 0.45), (0.8, 0.5)]
        s.take(lathe(lamp[::2] if fine == NEAR else lamp, (6, 8, 12)[fine], shift=2, crease=50), AHEAD, (x, y, z))
        s.take(lathe([(0.82, 0), (0, 0.2)], (6, 8, 12)[fine], uv=disc(GLASS, 0.9)), AHEAD, (x, y + 0.44, z))
        s.take(block((0.6, 0.7, 1.6), 0.12, shift=1, fine=fine), at=(x, y - 0.3, z - 1.2))
        if fine:
            s.take(ring(0.6, 0.18, EYE[fine]), turned(2, 90 - side * 20), (side * 6.9, 7.9, 12.55))
            s.take(ring(0.55, 0.18, EYE[fine]), turned(2, 90), (side * 4.6, 14.7, 8.55))
            s.take(ring(0.45, 0.15, EYE[fine]), turned(2, 90), (side * 3.6, 16.1, 4.6))
        if fine == WHOLE:
            s.take(block((0.5, 0.35, 0.5), 0.1, box=RUBBER), at=(side * 6.6, -17.05, 9.9))
    # The chest hangs over the right shoulder, with a lid and two straps.
    x, y, z = -7.3, -10.6, 11.9
    s.take(block((4.0, 7.2, 2.7), 0.18, (0.94, 0.97), shift=2, fine=fine), at=(x, y, z - 0.35))
    s.take(block((4.3, 7.5, 0.75), 0.22, shift=5, fine=fine and WHOLE), at=(x, y, z + 1.3))
    for dy in (-2.3, 2.3) if fine else ():
        s.take(block((4.5, 0.42, 0.86), 0.1, box=GRIME, shift=1, fine=fine), at=(x, y + dy, z + 1.32))
        s.take(block((0.16, 0.42, 1.5), 0.05, box=GRIME, shift=1, fine=fine), at=(x - 2.08, y + dy, z + 0.2))
        if fine == WHOLE:
            s.take(block((0.24, 0.62, 0.5), 0.08, shift=1), at=(x - 2.12, y + dy, z - 0.3))
    if fine == WHOLE:
        s.take(ring(0.5, 0.12, EYE[fine]), turned(2, 90), (x, y, z + 1.7))
    for dy in (0, 1.95):
        at = np.array([-2.0, -13.6 + dy, 14.0])
        s.take(block((1.15, 1.75, 2.7), 0.25, shift=dy, fine=fine), at=at)
        if fine == WHOLE:
            s.take(block((0.3, 1.0, 0.45), 0.1, shift=1), at=at + [0, -0.2, 1.55])
            s.take(block((0.45, 0.4, 0.4), 0.1, shift=2), at=at + [0, 0.62, 1.5])
            for turn in (0, 180):
                for lean in (-1, 1):
                    s.take(rib(1.1, 0.14, 0.12), turned(2, turn) @ turned(0, lean * 32), at + [0.56 if turn == 0 else -0.56, 0, -0.1])
    # A sheet rolled across the deck behind the turret.
    roll = [(0, -3.6), (0.95, -3.55), (1.08, -3.2), (1.0, -1.7), (1.1, -1.2), (1.1, 1.2), (1.0, 1.7), (1.08, 3.2), (0.95, 3.55), (0, 3.6)]
    if fine != WHOLE:
        roll = [(0, -3.6), (1.05, -3.4), (1.05, 3.4), (0, 3.6)]
    s.take(lathe(roll, (6, 6, 10)[fine], box=GRIME, shift=2, gloss=20), OUT, (2.7, -9.0, 13.85))
    for dx in (-1.7, 1.7) if fine else ():
        strap = [(1.0, -0.2), (1.12, -0.16), (1.12, 0.16), (1.0, 0.2)]
        s.take(lathe(strap if fine == WHOLE else strap[1:3], (6, 6, 10)[fine], box=RUBBER, gloss=20), OUT, (2.7 + dx, -9.0, 13.85))
    # The tail: two silencers and a towing eye.
    for side in (-1, 1):
        s.take(lathe([(0, -1.6), (0.62, -1.55), (0.62, 1.55), (0, 1.6)], 9 if fine == WHOLE else 5, box=RUBBER, crease=50), OUT, (side * 2.6, -16.9, 7.6))
    if fine:
        s.take(ring(0.6, 0.18, EYE[fine]), at=(0, -16.9, 4.6))
    return s


def vehicle(fine):
    s = Solid()
    s.take(hull(fine))
    s.take(turret(fine))
    s.take(gear_on_deck(fine))
    side = running(fine)
    s.take(side)
    s.take(side, mirror=True)
    p, uv, n, gloss = s.all()
    if fine == NEAR:
        keep = seen(p)
        p, uv, n, gloss = p[keep], uv[keep], n[keep], gloss[keep]
    return p + [0, 0, STONE], uv, n, gloss


def seen(p):
    """Which faces show in 109 sampled directions, from level with the table up to straight down, all the way round. A face goes
    if it covers at most 2 pixels in each of them, drawn at 10 pixels to a map unit, at rest and with parallel lines.
    That is a sample, not a limit for every view: the 3D map goes to 4.8x, 9.6 device pixels a unit on a sharp screen, and its
    perspective draws what is nearer still larger. The learnings entry on this Tank says what the rule was measured to cost.
    The shadow comes from the far copy, so a face left out does nothing there."""
    out = np.zeros(len(p), int)
    order = np.arange(p.size // 3).reshape(-1, 3)
    for lean in (0, 10, 22, 36, 52, 70, 90):
        for turn in range(0, 360, 20 if lean < 90 else 360):
            right, up, to = camera(turn + lean, lean)
            at = np.stack([p @ right * 10 + 240, 260 - p @ up * 10, p @ to], -1).reshape(-1, 3)
            face = raster(at, order, 480, 480, False)[1]
            out = np.maximum(out, np.bincount(face[face >= 0], minlength=len(p)))
    return out > 2


# ---------------------------------------------------------------- light and paint

def dots(tris, apart):
    """Places all over the faces, no farther than `apart` from the next."""
    long = np.stack([np.linalg.norm(tris[:, (k + 1) % 3] - tris[:, k], axis=1) for k in range(3)], 1)
    # The shortest side goes last, so a sliver takes few.
    first = (long.argmin(1) + 2) % 3
    row = np.arange(len(tris))
    a, b, c = (tris[row, (first + k) % 3] for k in range(3))
    n = np.ceil(np.maximum(np.linalg.norm(b - a, axis=1), np.linalg.norm(c - a, axis=1)) / apart).astype(int) + 1
    m = np.ceil(np.linalg.norm(c - b, axis=1) / apart).astype(int) + 1
    out = []
    for i, j in np.unique(np.stack([n, m], 1), axis=0):
        own = (n == i) & (m == j)
        u, v = (g.ravel() for g in np.meshgrid(np.linspace(0, 1, i + 1), np.linspace(0, 1, j + 1)))
        side, end = (b - a)[own][:, None], (c - b)[own][:, None]
        out.append((a[own][:, None] + u[:, None] * side + (u * v)[:, None] * end).reshape(-1, 3))
    # Small parts are crowded with places: one is enough in each speck of space.
    speck = apart / 2
    at = np.round(np.concatenate(out) / speck).astype(np.int64) + 2048
    at = np.unique(at[:, 0] << 24 | at[:, 1] << 12 | at[:, 2])
    return (np.stack([at >> 24, at >> 12 & 4095, at & 4095], -1) - 2048) * speck


def openness(tris, at, out, ways=64, cell=0.2):
    """How much of the sky over each place is free, seen along `ways` directions: 1 for all of it."""
    solid = dots(tris, cell * 0.8)
    k = np.arange(ways) + 0.5
    z = 1 - k / ways
    a = k * math.pi * (3 - math.sqrt(5))
    r = np.sqrt(1 - z * z)
    here = at + out * 0.22
    free, whole = np.zeros(len(at)), np.zeros(len(at))
    for w in np.stack([r * np.cos(a), r * np.sin(a), z], -1):
        x = np.cross(w, [0.3, 0.8, 0.52])
        x /= np.linalg.norm(x)
        flat = np.stack([x, np.cross(w, x)], -1)
        g = solid @ flat
        low = g.min(0) - 1
        g = ((g - low) / cell).astype(int)
        size = g.max(0) + 2
        top = np.full(size[0] * size[1], -1e9)
        np.maximum.at(top, g[:, 0] * size[1] + g[:, 1], solid @ w)
        c = np.floor((here @ flat - low) / cell).astype(int)
        ok = ((c >= 0) & (c < size)).all(1)
        seen = np.ones(len(at))
        seen[ok] = top[c[ok, 0] * size[1] + c[ok, 1]] < here[ok] @ w + 0.12
        face = np.maximum(out @ w, 0)
        free += face * seen
        whole += face
    # What looks down sees no sky: it takes the light that comes in low.
    return np.where(whole > 1, free / np.maximum(whole, 1e-6), 0.35)


def noise(shape, cell, rng):
    """Soft spots of about `cell` pixels, from 0 to 1."""
    h, w = shape
    g = rng.random((int(h / cell) + 3, int(w / cell) + 3))
    y, x = np.arange(h) / cell, np.arange(w) / cell
    i, j = y.astype(int), x.astype(int)
    fy, fx = (y - i)[:, None], (x - j)[None]
    fy, fx = fy * fy * (3 - 2 * fy), fx * fx * (3 - 2 * fx)
    a = g[i][:, j] * (1 - fx) + g[i][:, j + 1] * fx
    b = g[i + 1][:, j] * (1 - fx) + g[i + 1][:, j + 1] * fx
    return a * (1 - fy) + b * fy


OLIVE = np.array([128, 117, 78.])
PALE = np.array([168, 154, 110.])
SUNLIT = np.array([170, 160, 104.])  # the same olive, worn and dusty where it faces up
DEEP = np.array([68, 60, 40.])
RUST = np.array([132, 88, 52.])
STEEL = np.array([84, 74, 62.])
SOOT = np.array([30, 27, 23.])
MUD = np.array([122, 98, 66.])

DECK, FRONT, CROWN, RIM, GUN, SMALL = 0.7, 0.15, 0.7, 0.3, 0.8, 1.12  # how far each part goes toward SUNLIT; SMALL is a plain factor
SHOULDER, LANE = 0.22, 0.2  # how much brighter the hull's outer shoulders are, and how much darker the lane behind the gun


def mix(c, d, k):
    return c + (np.asarray(d, float) - c) * np.clip(k, 0, 1)[..., None]


def coat(shape, rng, tone=OLIVE, wear=1.0):
    """Brushed olive paint: soft light and dark, fine brush marks, a few chips down to the rust."""
    c = np.tile(np.asarray(tone, float), (*shape, 1))
    c = mix(c, PALE, (noise(shape, 34, rng) - 0.52) * 0.95)
    c = mix(c, DEEP, (0.46 - noise(shape, 23, rng)) * 0.8)
    c *= (0.93 + 0.14 * noise(shape, 5, rng))[..., None]
    c *= (0.96 + 0.08 * noise((shape[0], shape[1]), 1.6, rng))[..., None]
    c = mix(c, RUST, np.clip(noise(shape, 1.7, rng) * noise(shape, 15, rng) - 0.55, 0, 1) * 3 * wear)
    return c


def line(d, half, soft=0.8):
    """1 on a line, 0 off it, for a distance in pixels."""
    return np.clip((half + soft - np.abs(d)) / soft, 0, 1)


def seam(c, d, half=0.5, deep=0.75, lit=0.3):
    """A joint: dark, with a worn edge beside it. Kept faint, as on the painting."""
    c = mix(c, DEEP * 0.55, line(d, half) * deep)
    return mix(c, PALE, line(d - half - 1.3, 0.3) * lit)


def rect(x, y, cx, cy, w, h):
    """How far inside (below 0) or outside a rectangle a pixel lies."""
    return np.maximum(np.abs(x - cx) - w / 2, np.abs(y - cy) - h / 2)


def paint(free):
    """The sheet. `free(p, n)` tells how open a place is, for the shadow painted into the hull and turret."""
    rng = np.random.default_rng(3477)
    sheet = np.full((SHEET[1], SHEET[0], 3), 90.0)
    sheet[:] = OLIVE
    stone = np.asarray(Image.open(KEPT / "stone.png").convert("RGB"), float)
    sheet[0:256, 512:768] = stone

    def put(box, c):
        x, y, w, h = box
        # Two pixels of the edge run on round a picture, or its neighbour would bleed in when it is drawn small.
        c = np.pad(c, ((2, 2), (2, 2), (0, 0)), "edge")
        y0, x0, x1 = max(y - 2, 0), max(x - 2, 0), min(x + w + 2, 512 if x < 512 else 768)
        sheet[y0:y + h + 2, x0:x1] = c[y0 - y + 2:, x0 - x + 2:][:sheet[y0:y + h + 2].shape[0], :x1 - x0]

    def pixels(box):
        return np.meshgrid(np.arange(box[2]) + 0.5, np.arange(box[3]) + 0.5)

    # ---- the cast hull, by its own shape
    X, Y = pixels(HULL)
    y = np.clip((Y - 3) / (HULL[3] - 6) * 32.2 - 17, -17, 15.2)
    across = np.clip((X - 3) / (HULL[2] - 6) * 2 - 1, -1, 1)
    place = np.array([section(q, across[i]) for i, q in enumerate(y[:, 0])])
    way = np.cross(np.gradient(place, axis=1), np.gradient(place, axis=0))
    way /= np.maximum(np.linalg.norm(way, axis=-1, keepdims=True), 1e-9)
    x, z, k = place[..., 0], place[..., 2], HULL[3] / 32.2
    c = coat(X.shape, rng)
    c = mix(c, MUD, np.clip((11.2 - z) / 2.4, 0, 1) * (0.25 + 0.5 * noise(X.shape, 9, rng)) * (np.abs(x) > 5))
    foot = (1 - np.abs(across)) * HULL[2] / 2
    c = mix(c, RUST, np.clip(1 - foot / 3, 0, 1) * noise(X.shape, 4, rng) * 0.7)
    c = seam(c, (y - 13.3) * k)
    for bolt in np.arange(-5.2, 5.3, 0.8):
        c = mix(c, PALE, line(np.hypot((x - bolt), (y - 13.75)) * k, 0.8) * 0.45)
    c = seam(c, (y + 6.9) * k * (np.abs(x) < 7.4) + 9 * (np.abs(x) >= 7.4))
    for a, b, w, h in ((3.6, -11.5, 5.4, 6.8), (-3.0, -12.4, 5.0, 4.8)):
        d = rect(x, y, a, b, w, h) * k
        c = seam(c, d)
        slat = np.clip(0.5 + 0.8 * np.sin(y * math.tau / 0.72), 0, 1)
        c = mix(c, SOOT, slat * (d < -3.5) * 0.72)
    c = mix(c, DEEP * 0.6, line(np.hypot(x, y - TURRET_Y) * k - 6.9 * k, 2.2, 6) * (np.abs(z) > 12.4) * 0.5)
    for a in (-4.9, 0, 4.9):
        c = seam(c, (x - a) * k * ((y > -16.6) & (y < -14.9)) + 9 * ((y <= -16.6) | (y >= -14.9)), 0.4, 0.5, 0.2)
    # Rain has carried the dirt down the sides.
    streak = np.tile(noise((HULL[3], 1), 3, rng), (1, HULL[2]))
    c = mix(c, DEEP, (streak - 0.55) * 1.3 * np.clip((13 - z) / 3, 0, 1) * (np.abs(x) > 7.6))
    c *= (0.45 + 0.55 * free(place, way) ** 0.8)[..., None]
    # Paler where it faces up, less so ahead of the turret, where the gun must stand out from it.
    up = np.clip((way[..., 2] - 0.5) / 0.4, 0, 1)
    c = mix(c, c * SUNLIT / OLIVE, up * np.interp(y, [4, 8], [DECK, FRONT]))
    # The outer shoulders catch more light, and a darker lane stays behind the gun.
    c *= (1 + SHOULDER * np.interp(np.abs(x), [2.6, 5], [0, 1]) * np.clip((way[..., 2] - 0.2) / 0.4, 0, 1))[..., None]
    c *= (1 - LANE * np.interp(np.abs(x), [1.6, 3], [1, 0]) * np.interp(y, [4, 7], [0, 1]))[..., None]
    put(HULL, c)

    # ---- the turret, seen from above and spread flat
    X, Y = pixels(TURRET)
    half = TURRET[2] / 2 - 3
    dx, dy = X - TURRET[2] / 2, Y - TURRET[3] / 2
    r, a = np.hypot(dx, dy) / half, np.arctan2(dy, dx)
    run = np.concatenate([[0], np.cumsum(np.hypot(np.diff(DOME[:, 0]) * 6.4, np.diff(DOME[:, 1])))])
    row = np.interp(np.clip(1 - r, 0, 1) * run[-1], run, range(len(DOME)))
    place = dome(a, row)
    way = np.cross(dome(a + 0.02, row) - dome(a - 0.02, row), dome(a, np.minimum(row + 0.1, 8.95)) - dome(a, np.maximum(row - 0.1, 0)))
    way /= np.maximum(np.linalg.norm(way, axis=-1, keepdims=True), 1e-9)
    c = coat(X.shape, rng)
    low = place[..., 2] - TURRET_Z
    c = mix(c, DEEP, np.clip(1 - low / 1.0, 0, 1) * 0.7)
    c = seam(c, (low - 0.75) * 7, 0.4, 0.45, 0.25)
    c = seam(c, rect(place[..., 0], place[..., 1], 2.6, -0.9, 3.3, 2.7) * 7, 0.5, 0.6)
    c = seam(c, (place[..., 1] - 3.6) * 7 * (low > 4.6) + 9 * (low <= 4.6), 0.4, 0.45, 0.2)
    c *= (0.45 + 0.55 * free(place, way) ** 0.8)[..., None]
    c = mix(c, c * SUNLIT / OLIVE, np.clip((low - 2.8) / 1.8, 0, 1) * CROWN)
    # A worn rim where the side turns into the roof.
    c = mix(c, SUNLIT, line((low - 4.5) * 7, 1.6, 3) * RIM)
    put(TURRET, c)

    # ---- the nose: three castings bolted together
    X, Y = pixels(NOSE)
    c = coat(X.shape, rng)
    v = Y / NOSE[3]
    c = mix(c, MUD, np.clip(v * 1.7 - 0.8, 0, 1) * (0.4 + 0.5 * noise(X.shape, 7, rng)))
    for a in (0.33, 0.67):
        c = seam(c, X - a * NOSE[2], 0.6, 0.6, 0.35)
    c = seam(c, (v - 0.3) * NOSE[3], 0.6)
    bolts = np.hypot((X % 9) - 4.5, (v - 0.255) * NOSE[3])
    c = mix(c, PALE, line(bolts, 1.0) * 0.55)
    c = mix(c, DEEP, line(np.hypot((X % 9) - 4.0, (v - 0.255) * NOSE[3] - 1.6), 0.7) * 0.5)
    put(NOSE, c)

    # ---- the tracks: eight shoes, each with a worn bar and a dark joint
    X, Y = pixels(TREAD)
    c = mix(np.tile(STEEL, (*X.shape, 1)), MUD, 0.15 + 0.75 * noise(X.shape, 6, rng))
    at = (X % 16) / 16
    c = mix(c, SOOT, line((at - 0.5) * 16 - np.sign(at - 0.5) * 8, 1.6, 1.2) * 0.95)
    c = mix(c, PALE * [0.98, 0.9, 0.85], line(np.abs(at - 0.5) * 16 - 4.6, 0.4) * 0.42)
    c = mix(c, SOOT, np.maximum(line(Y - 10, 0.7), line(Y - 38, 0.7)) * 0.55)
    c = mix(c, RUST, np.clip(noise(X.shape, 3, rng) - 0.62, 0, 1) * 1.6)
    put(TREAD, c * (0.9 + 0.2 * noise(X.shape, 2, rng))[..., None])
    X, Y = pixels(SIDE)
    at = (X % 16) / 16
    c = mix(np.tile(STEEL * 0.92, (*X.shape, 1)), MUD, noise(X.shape, 5, rng) * 0.7)
    c = mix(c, SOOT, line(np.abs(at - 0.5) * 16 - 7.6, 1.5, 1.0))
    c = mix(c, PALE * 0.9, line(np.hypot((at - 0.5) * 16, Y - 6), 1.4) * 0.35)
    put(SIDE, c)
    X, Y = pixels(INNER)
    at = (X % 16) / 16
    c = mix(np.tile(SOOT * 1.6, (*X.shape, 1)), MUD, noise(X.shape, 5, rng) * 0.35)
    put(INNER, mix(c, SOOT * 0.6, line(np.abs(at - 0.5) * 16 - 7.6, 1.2)))

    # ---- wheels
    for box, tyre, spokes, bolts in ((WHEEL, 0.79, 6, 6), (IDLER, 0.86, 8, 8), (SPROCKET, 1.1, 0, 9)):
        X, Y = pixels(box)
        dx, dy = (X - box[2] / 2) / (box[2] / 2 - 1.5), (Y - box[3] / 2) / (box[3] / 2 - 1.5)
        r, a = np.hypot(dx, dy), np.arctan2(dy, dx)
        c = coat(X.shape, rng)
        c = mix(c, MUD, noise(X.shape, 8, rng) * 0.5)
        size = box[2] / 2
        c = mix(c, DEEP * 0.5, line((r - 0.68) * size, 1.0, 1.6) * 0.7 * (spokes > 0))
        c = mix(c, DEEP * 0.5, line((r - 0.34) * size, 0.7, 1.6) * 0.7)
        if spokes:
            gap = np.abs(((a * spokes / math.tau) % 1) - 0.5)
            hole = np.clip((np.minimum(0.17 - np.hypot(gap * math.tau * 0.5 / spokes * 1.0, r - 0.51), 0.2)) * 14, 0, 1)
            hole = hole * (r > 0.38) * (r < 0.65)
            c = mix(c, SOOT * 1.2, hole * 0.8)
        else:
            c = mix(c, DEEP * 0.5, line((r - 0.62) * size, 0.6, 1.2) * 0.55)
            c = mix(c, PALE, np.clip((r - 0.82) * 5, 0, 1) * 0.35)
        nuts = np.hypot(((a * bolts / math.tau) % 1 - 0.5) * math.tau / bolts * 0.24, r - 0.24) * size
        c = mix(c, PALE, line(nuts, 0.9) * 0.6)
        rubber = np.tile(STEEL * 0.62, (*X.shape, 1))
        rubber = mix(rubber, MUD, noise(X.shape, 5, rng) * 0.6)
        c = mix(c, rubber, np.clip((r - tyre) * size, 0, 1))
        c = mix(c, PALE, line((r - tyre + 0.05) * size, 0.5) * 0.4 * (tyre < 1))
        put(box, c)

    # ---- plain patches for the small parts
    X, Y = pixels(PLAIN)
    c = coat(X.shape, rng, OLIVE * SMALL)
    put(PLAIN, c)
    X, Y = pixels(BARREL)
    up = 1 - Y / BARREL[3] * 2
    c = coat(X.shape, rng, OLIVE, 0.5)
    c = mix(c * (1 - 0.45 * np.clip(-up * 2, 0, 1))[..., None], SUNLIT, np.clip(up * 1.6 + 0.35, 0, 1) * GUN)
    put(BARREL, c)
    X, Y = pixels(GRIME)
    c = coat(X.shape, rng, OLIVE * 0.74, 0.7)
    put(GRIME, mix(c, MUD * 0.7, noise(X.shape, 13, rng) * 0.55))
    X, Y = pixels(RUBBER)
    put(RUBBER, mix(np.tile(STEEL * 0.72, (*X.shape, 1)), MUD, noise(X.shape, 6, rng) * 0.6))
    X, Y = pixels(SPRING)
    c = np.tile(STEEL * 0.95, (*X.shape, 1))
    put(SPRING, mix(c, SOOT, np.clip(0.5 + np.sin((Y + X * 0.08) * math.tau / 4.6), 0, 1)))
    X, Y = pixels(GLASS)
    r = np.hypot(X - 12, Y - 12) / 12
    c = np.tile(np.array([226, 219, 196.]), (*X.shape, 1))
    put(GLASS, mix(mix(c, [150, 146, 130], r * 0.8), [255, 252, 240], line(np.hypot(X - 9, Y - 9), 1.5, 2)))
    put(DARK, np.tile(SOOT * 0.8, (DARK[3], DARK[2], 1)))
    return Image.fromarray(np.clip(sheet + 0.5, 0, 255).astype("u1"))


# ---------------------------------------------------------------- the pack

def stone(k):
    v = np.frombuffer((KEPT / f"stone{k}.v").read_bytes(), CORNER).copy()
    return v, np.frombuffer((KEPT / f"stone{k}.i").read_bytes(), "<u2").reshape(-1, 3)


def level(k, faces):
    """One copy: the stone, then the vehicle, whatever is alike shared."""
    p, uv, n, gloss = faces
    base, order = stone(k)
    ground = base["p"][order[:, ::-1]].astype(float)
    shade = openness(np.concatenate([p, ground]), p.reshape(-1, 3), n.reshape(-1, 3))
    under = openness(np.concatenate([p, ground]), base["p"].astype(float), base["n"][:, :3] / 127.0)
    base["n"][:, 3] = np.round(np.clip(under, 0, 1) * 127)
    c = np.zeros(p.shape[0] * 3, CORNER)
    c["p"] = np.round(p.reshape(-1, 3), 3)
    c["n"][:, :3] = np.round(n.reshape(-1, 3) * 127)
    c["n"][:, 3] = np.round(np.clip(shade, 0, 1) * 31) * 4
    c["uv"] = np.round(uv.reshape(-1, 2) / SHEET * 65535)
    c["x"][:, 1] = np.repeat(gloss, 3)
    # Corners a hair apart become one.
    raw = np.unique(c.view([("raw", "V24")]).reshape(-1), return_index=True, return_inverse=True)
    first, back = raw[1], raw[2].reshape(-1)
    rank = np.empty(len(first), int)
    order_ = np.argsort(first, kind="stable")
    rank[order_] = np.arange(len(first))
    corners = np.concatenate([base, c[first[order_]]])
    tris = rank[back].reshape(-1, 3)[:, ::-1] + len(base)
    tris = tris[(tris[:, 0] != tris[:, 1]) & (tris[:, 1] != tris[:, 2]) & (tris[:, 0] != tris[:, 2])]
    hold = np.zeros(len(corners), HOLD)
    hold["b"][len(base):, 0] = 1
    hold["s"][:, 0] = 255
    assert len(corners) < 65536
    return corners, np.concatenate([order, tris]).astype("<u2"), hold


def build():
    near, far, shape = vehicle(NEAR), vehicle(FAR), vehicle(WHOLE)[0]

    def free(place, way):
        at = place.reshape(-1, 3) + [0, 0, STONE]
        return openness(shape, at, way.reshape(-1, 3), 40).reshape(place.shape[:2])

    sheet = BytesIO()
    paint(free).save(sheet, "WEBP", quality=QUALITY, method=6)
    corners, order, holds, levels = [], [], [], []
    for k, faces in enumerate((near, far)):
        v, i, h = level(k, faces)
        levels.append({"corners": [sum(map(len, corners)), len(v)], "indices": [sum(a.size for a in order), int(i.size)]})
        corners.append(v)
        order.append(i)
        holds.append(h)
    p = np.concatenate(corners)["p"]
    files = {
        "mesh.i": b"".join(a.tobytes() for a in order),
        "mesh.v": b"".join(a.tobytes() for a in corners),
        "paint.webp": sheet.getvalue(),
        "poses.f32": (KEPT / "poses.f32").read_bytes(),
        "skin.v": b"".join(a.tobytes() for a in holds),
    }
    manifest = {
        "base": {"high": STONE, "radius": 20.0, "rest": -0.8},
        "bones": 2,
        "clips": {"fall": {"count": 30, "first": 37, "seconds": 0.7}, "strike": {"count": 36, "first": 1, "hit": 0.35, "seconds": 1.0}},
        "format": 1,
        "models": {"tank": {"high": round(float(p[:, 2].max()), 3), "levels": levels,
                            "radius": round(float(np.hypot(p[:, 0], p[:, 1]).max()), 3)}},
        "paint": {"quality": QUALITY, "size": list(SHEET)},
        "poses": 67,
        "sha256": {name: hashlib.sha256(b).hexdigest() for name, b in files.items()},
    }
    files["manifest.json"] = json.dumps(manifest, sort_keys=True).encode()
    return files, manifest


def main():
    ask = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ask.add_argument("--check", action="store_true")
    ask.add_argument("--out", type=Path, default=PACK)
    ask = ask.parse_args()
    files, manifest = build()
    size = sum(map(len, files.values()))
    print(json.dumps(manifest["models"]))
    print({name: len(b) for name, b in files.items()}, "total", size)
    assert size <= LIMIT, f"{size} bytes is over the limit of {LIMIT}"
    if ask.check:
        wrong = [name for name, b in files.items() if (PACK / name).read_bytes() != b]
        raise SystemExit(f"These differ from the pack: {', '.join(wrong)}" if wrong else 0)
    ask.out.mkdir(parents=True, exist_ok=True)
    for name, b in files.items():
        (ask.out / name).write_bytes(b)


if __name__ == "__main__":
    main()
