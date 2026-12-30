#!/usr/bin/env python3
"""Build the 3D map's guns: `assets/tabletop/unit-{artillery,howitzer,gun}/`. The `gun` is the Field Cannon, with its gunner.

    python3 tools/art/tabletop/units/guns.py [artillery] [howitzer] [gun]    write the packs (all without a name)
    ... --check     rebuild in memory and compare with what is checked in
    ... --out DIR   write to DIR/unit-<name>/ instead

Needs NumPy and Pillow. Each gun is one real type. Its published sizes and where they come from are in `guns-parts.json`, and the build
stops if the finest model strays from them (`measure`). The stone comes from the packs in Git at SOURCE, and so does the gunner,
who has a script of his own (`gunner.py`); every other shape, colour and movement is a number in this file. Shapes, shade and paint
marks use the Tank's tools (`../tank/build.py`).

A gun is made in metres: x to its left, y ahead of the axle, z up from the ground. What lies on the barrel is placed by `to(x, up,
along)`, counted from the trunnions. `Gun.whole` turns that into map units on the stone, whose top is at STONE.
Bones of the two towed guns: 0 the stone, 1 the carriage, 2 the cradle, 3 what slides in it at the shot, 4 the left wheel, 5 the right.
The Artillery adds the right and left trails and the drawbar on the right trail.
"""
import argparse
import hashlib
import importlib.util
import json
import math
from io import BytesIO
from pathlib import Path
import subprocess
import sys

import numpy as np
from PIL import Image

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path.insert(0, str(HERE.parent / "tank"))
spec = importlib.util.spec_from_file_location("tank_build", HERE.parent / "tank/build.py")
T = importlib.util.module_from_spec(spec)
spec.loader.exec_module(T)

SOURCE = "7450f6e19"
STONE = 2.772
SHEET = (1024, 640)
QUALITY = {"artillery": 90, "howitzer": 90, "gun": 88}
LIMIT = {"artillery": 700_000, "howitzer": 700_000, "gun": 1_700_000}
PARTS = json.loads((HERE / "guns-parts.json").read_text())
# Map units a metre, then how far ahead of the stone's middle the axle stands: as large as the feet of each piece fit on it.
PLACED = {"howitzer": (9.1, 14.6), "artillery": (8.9, 13.7), "gun": (10.5, 9.8)}
CARRIAGE, CRADLE, BARREL, LEFT, RIGHT = 1, 2, 3, 4, 5
LEFT_WHEEL, TUBE_BONE, RIGHT_WHEEL = 2, 22, 23  # The Field Cannon's; its gunner has 3 to 21.

# Where each picture lies on the sheet: left, top, width, height. The stone's own part is 768..1024 by 0..256.
FRONT, BACK = (4, 4, 360, 300), (4, 312, 360, 300)
FACE = (372, 4, 240, 240)
TREAD = (620, 4, 140, 240)
SQUARE, TUBE = (372, 252, 150, 150), (530, 252, 230, 150)
LONG, BAR, IRON, ROD = (372, 410, 380, 70), (372, 488, 380, 30), (372, 526, 380, 30), (372, 564, 380, 44)
SPOKE, TYRE = (772, 264, 248, 36), (772, 308, 248, 36)
DARK, NUT, GLASS, BRASS = (772, 352, 30, 30), (810, 352, 30, 30), (848, 352, 30, 30), (886, 352, 30, 30)
PLATE, RIVETS = (772, 390, 248, 110), (772, 508, 248, 100)
BRONZE = (924, 352, 96, 30)  # the Field Cannon's


# ---------------------------------------------------------------- shapes

def framed(p, box):
    """A flat side of four corners, laid whole on its picture, so that the picture's worn border runs round it."""
    x, y, w, h = box
    at = np.array([(x + 1, y + h - 1), (x + w - 1, y + h - 1), (x + w - 1, y + 1), (x + 1, y + 1)], float)
    a, b = np.linalg.norm(p[1] - p[0]), np.linalg.norm(p[2] - p[1])
    if b > a:  # the long side of the picture goes along the long side of the face
        at = np.roll(at, 1, 0)
    up = p[:, 2]
    flip = up[np.argsort(at[:, 1])[:2]].mean() < up[np.argsort(at[:, 1])[2:]].mean() - 1e-6
    return np.roll(at, 2, 0) if flip else at


def basis(d, up=(0, 0, 1)):
    d = np.asarray(d, float) / np.linalg.norm(d)
    side = np.cross(d, up)
    side /= np.linalg.norm(side)
    return np.stack([side, d, np.cross(side, d)], 1)


def beam(a, b, wide, high, end=None, pic=None, up=(0, 0, 1), skip="", gloss=45):
    """A squared bar from `a` to `b`. `end` is its width and height at `b`. `skip` names sides nobody sees: a, b, and u for under."""
    a, b = np.asarray(a, float), np.asarray(b, float)
    m, (w1, h1) = basis(b - a, up), end or (wide, high)
    v = np.array([at + m @ [sx * w / 2, 0, sz * h / 2] for at, w, h in ((a, wide, high), (b, w1, h1))
                  for sx, sz in ((-1, -1), (1, -1), (1, 1), (-1, 1))])
    s, mid = T.Solid(), v.mean(0)
    for ring, name in (((0, 1, 5, 4), "u"), ((1, 2, 6, 5), "r"), ((2, 3, 7, 6), "t"), ((3, 0, 4, 7), "l"), ((0, 1, 2, 3), "a"), ((4, 5, 6, 7), "b")):
        if name in skip:
            continue
        p = v[list(ring)]
        if np.cross(p[1] - p[0], p[2] - p[0]) @ (p.mean(0) - mid) < 0:
            p = p[::-1]
        size = sorted((np.linalg.norm(p[1] - p[0]), np.linalg.norm(p[2] - p[1])))
        box = pic or (SQUARE if size[1] < 2.6 * size[0] else LONG if size[1] < 8 * size[0] else BAR)
        s.mesh(p, [(0, 1, 2), (0, 2, 3)], framed(p, box), 20, gloss)
    return s


def rod(a, b, r, sides, box=None, end=None, caps=True):
    """A round bar from `a` to `b`."""
    a, b = np.asarray(a, float), np.asarray(b, float)
    long = np.linalg.norm(b - a)
    m = basis(b - a, (1, 0, 0) if abs(b[0] - a[0]) < 0.7 * long else (0, 0, 1))
    rings = [(r, 0), (r if end is None else end, long)]
    s = T.Solid()
    s.take(tube([(0, 0), *rings, (0, long)] if caps else rings, sides, box or ROD), np.stack([m[:, 2], m[:, 0], m[:, 1]], 1), a)
    return s


def ears(q):
    """Triangles that fill a simple counter-clockwise outline."""
    left, out = list(range(len(q))), []

    def turn(a, b, c):
        (ax, ay), (bx, by), (cx, cy) = q[a], q[b], q[c]
        return (bx - ax) * (cy - by) - (by - ay) * (cx - bx)

    while len(left) > 3:
        best = None
        for k, b in enumerate(left):
            a, c = left[k - 1], left[(k + 1) % len(left)]
            if turn(a, b, c) > 1e-9 and not any(min(turn(a, b, d), turn(b, c, d), turn(c, a, d)) >= -1e-12
                                               for d in left if d not in (a, b, c)):
                size = math.dist(q[a], q[c])
                if best is None or size < best[0] - 1e-9:
                    best = size, k, (a, b, c)
        if best is None:
            raise ValueError("the outline crosses itself")
        out.append(best[2])
        left.pop(best[1])
    return out + [tuple(left)]


def cut(loop, place, front, back, shut=(), rim=BAR, bare=()):
    """A plate cut to an outline of (across, up). `place(points, share)` puts it in space, share 0 its front and 1 its back;
    `front` and `back` place it on the sheet, or are None where nobody sees that side. `shut` lists sides that join another plate,
    and `bare` the numbers of sides nobody sees."""
    q = np.asarray(loop, float)
    order = np.arange(len(q))
    if (np.roll(q, -1, 0)[:, 1] * q[:, 0] - np.roll(q, -1, 0)[:, 0] * q[:, 1]).sum() < 0:
        q, order = q[::-1], order[::-1]
    f, s = np.array(ears(q)), T.Solid()
    a, b = place(q, 0), place(q, 1)
    out = np.cross(a[f[0][1]] - a[f[0][0]], a[f[0][2]] - a[f[0][0]]) @ (a - b).mean(0) > 0
    if front is not None:
        s.mesh(a, f if out else f[:, ::-1], front(q), 20)
    if back is not None:
        s.mesh(b, f[:, ::-1] if out else f, back(q), 20)
    for i in range(len(q)):
        j = (i + 1) % len(q)
        side = min(order[i], order[j]) if abs(order[i] - order[j]) == 1 else len(q) - 1
        if side in bare or any(abs(q[i][0] - x) < 1e-6 and abs(q[j][0] - x) < 1e-6 for x in shut):
            continue
        p = np.array([a[i], b[i], b[j], a[j]] if out else [a[j], b[j], b[i], a[i]])
        s.mesh(p, [(0, 1, 2), (0, 2, 3)], framed(p, rim), 20)
    return s


def over(loop, box):
    """The whole of an outline laid on the whole of a picture."""
    q = np.asarray(loop, float)
    lo, hi = q.min(0), q.max(0)
    return lambda p: np.stack([box[0] + 2 + (p[:, 0] - lo[0]) / (hi[0] - lo[0]) * (box[2] - 4),
                               box[1] + box[3] - 2 - (p[:, 1] - lo[1]) / (hi[1] - lo[1]) * (box[3] - 4)], -1)


def upright(loop, x0, x1, box=PLATE, thick=None, **more):
    """A plate that stands along the gun, cut to an outline of (y, z), its outer side at x0. `x1` is where x0 has got to at the
    outline's low end."""
    q = np.asarray(loop, float)
    lo, hi = q[:, 0].min(), q[:, 0].max()
    at = (lambda y: x0 + (x1 - x0) * (hi - y) / (hi - lo))
    return cut(loop, lambda p, k: np.column_stack([at(p[:, 0]) - math.copysign(thick, x0) * k, p]), over(loop, box), over(loop, box), **more)


def round_(box, reach):
    """Paint for something turned: along its length, and from its top (local x) to its underside."""
    lo, hi = reach

    def at(v):
        up = v[:, 0] / np.maximum(np.hypot(v[:, 0], v[:, 1]), 1e-6)
        return np.stack([box[0] + 2 + np.clip((v[:, 2] - lo) / (hi - lo), 0, 1) * (box[2] - 4),
                         box[1] + box[3] / 2 - up * (box[3] / 2 - 2)], -1)
    return at


def tube(rings, sides, box=TUBE, crease=40, gloss=60):
    h = [z for _, z in rings]
    return T.lathe(rings, sides, uv=round_(box, (min(h), max(h))), crease=crease, gloss=gloss)


def spot(box):
    """All of it one colour."""
    return lambda v: np.tile([box[0] + box[2] / 2.0, box[1] + box[3] / 2.0], (len(v), 1))


def some(rings, keep, fine):
    """All of a list for a near copy, and only the numbers in `keep` for a far one."""
    return rings if fine else [rings[k] for k in keep]


INWARD = T.OUT @ np.diag([1, -1, -1])


class Gun:
    """Parts by the bone they hang on, in metres."""

    def __init__(self, name, trunnion, bones=(CARRIAGE, CRADLE, BARREL, LEFT, RIGHT), wheels=(LEFT, RIGHT)):
        self.name, self.trunnion, self.wheels = name, np.array(trunnion, float), wheels
        self.on = {b: T.Solid() for b in bones}
        a = math.radians(PARTS[name]["elevation"])
        c, s = math.cos(a), math.sin(a)
        # A lathe's turn along the barrel: its x is up, its y across, its z towards the muzzle.
        self.turn = np.array([[0, 1, 0], [-s, 0, c], [c, 0, s]])
        self.up = self.turn[:, 0]
        self.sizes = {"trunnions": self.trunnion[None]}

    def to(self, x, up, along):
        return self.trunnion + self.turn @ [up, x, along]

    def add(self, s, bone=CARRIAGE, turn=np.eye(3), at=(0, 0, 0), both=False, name=None):
        one = T.Solid()
        one.take(s, turn, at)
        self.on[bone].take(one)
        if both:
            self.on[bone].take(one, mirror=True)
        if name:
            p = np.concatenate(one.p).reshape(-1, 3)
            old = self.sizes.get(name, np.zeros((0, 3)))
            self.sizes[name] = np.concatenate([old, p] + ([p * [-1, 1, 1]] if both else []))

    def lay(self, s, bone, x=0.0, up=0.0, name=None, both=False):
        """Something turned, on the barrel or beside it."""
        self.add(s, bone, self.turn, self.to(x, up, 0), both, name)

    def wheel(self, s, at, turn=T.OUT, name=None):
        """The same on both wheels."""
        self.add(s, self.wheels[0], turn, at, name=name)
        one = T.Solid()
        one.take(s, turn, at)
        self.on[self.wheels[1]].take(one, mirror=True)
        if name:
            self.sizes[name] = np.concatenate([self.sizes[name], self.sizes[name] * [-1, 1, 1]])

    def extent(self, name, axis):
        p = self.sizes[name]
        if axis == "long":
            q = p - p.mean(0)
            v = q @ np.linalg.svd(q, full_matrices=False)[2][0]
        elif axis == "thick":
            v = p[p[:, 0] > 0][:, 0] - np.interp(p[p[:, 0] > 0][:, 1], *self.lean)
        elif axis == "track":
            left = p[p[:, 0] > 0][:, 0]
            v = np.array([-1, 1]) * (left.min() + left.max()) / 2
        elif axis in ("along", "up"):
            v = (p - self.trunnion) @ self.turn[:, 2 if axis == "along" else 0]
        else:
            v = p[:, "xyz".index(axis)]
        return v.min(), v.max()

    def measure(self):
        """Hold the model against the published sizes."""
        listed, far = PARTS[self.name], []
        for name, axis, want, _ in listed["sizes"]:
            if name == "piece":
                got = self.extent("tube", "along")[1] + self.trunnion[1] - self.extent("trail", "y")[0]
            else:
                got = np.ptp(self.extent(name, axis))
            far.append((f"{name} {axis}", got, want, abs(got / want - 1) / 0.05))
        for name, axis, which, want, _ in listed["places"]:
            lo, hi = self.extent(name, axis)
            got = dict(zip(("from", "to", "middle"), (lo, hi, (lo + hi) / 2)))[which]
            far.append((f"{name} {axis} {which}", got, want, abs(got - want) / 0.02 / listed["length"]))
        print(f"  {listed['reference']}: " + ", ".join(f"{n} {g:.3f} ({w:g})" for n, g, w, _ in far))
        wrong = [f"{n} is {g:.3f} m and should be {w:g}" for n, g, w, k in far if k > 1]
        if wrong:
            raise SystemExit(f"{self.name}: " + "; ".join(wrong))

    def whole(self):
        """All faces in map units on the stone, and the bone of each."""
        k, ahead = PLACED[self.name]
        bone = np.concatenate([np.full(sum(map(len, s.p)), b) for b, s in self.on.items()])
        p, uv, n, gloss = (np.concatenate(a) for a in zip(*(s.all() for s in self.on.values())))
        return p * k + [0, ahead, STONE], uv, n, gloss, bone

    def placed(self, p):
        k, ahead = PLACED[self.name]
        return np.asarray(p, float) * k + [0, ahead, STONE]


def handwheel(g, at, r, out, fine, bone=CARRIAGE):
    """A laying wheel with four spokes, its axle across the gun."""
    s = T.Solid()
    s.take(T.lathe([(r * 0.84, 0), (r, 0.0), (r, 0.032), (r * 0.84, 0.032), (r * 0.84, 0)], 12 if fine else 8, uv=round_(ROD, (0, 0.032)), crease=60))
    s.take(T.lathe([(0.03, -0.09), (0.03, 0.05), (0, 0.055)], 6, uv=spot(NUT), crease=50))
    for k in range(4 if fine else 2):
        t = k * math.tau / 4 + 0.4
        s.take(beam((0, 0, 0.016), (r * 0.9 * math.cos(t), r * 0.9 * math.sin(t), 0.016), 0.03, 0.022, pic=IRON, skip="ab"))
    if fine:
        s.take(tube([(0.018, 0.03), (0.018, 0.11), (0, 0.112)], 5, ROD), at=(r * 0.92 * math.cos(1.9), r * 0.92 * math.sin(1.9), 0))
    g.add(s, bone, T.OUT if out > 0 else INWARD, at)


def shield(g, place, loops, region, boxes, bone=CARRIAGE):
    """A shield of flat pieces. `region` is the part of (across, up) that its two pictures show."""
    x0, x1, z0, z1 = region

    def on(box):
        return lambda p: np.stack([box[0] + 1 + (p[:, 0] - x0) / (x1 - x0) * (box[2] - 2), box[1] + box[3] - 1 - (p[:, 1] - z0) / (z1 - z0) * (box[3] - 2)], -1)
    seams = {tuple(sorted((tuple(np.round(a, 4)), tuple(np.round(b, 4))))) for a, b in shared(loops)}
    for loop in loops:
        n = len(loop)
        bare = [k for k in range(n) if tuple(sorted((tuple(np.round(loop[k], 4)), tuple(np.round(loop[(k + 1) % n], 4))))) in seams]
        g.add(cut(loop, place, on(boxes[0]), on(boxes[1]), bare=bare), bone, name="shield")
    g.shield = place, loops, region, boxes, seams


def shared(loops):
    """Sides that two outlines have in common."""
    seen, out = set(), []
    for loop in loops:
        for a, b in zip(loop, [*loop[1:], loop[0]]):
            key = tuple(sorted((tuple(np.round(a, 4)), tuple(np.round(b, 4)))))
            if key in seen:
                out.append((a, b))
            seen.add(key)
    return out


# ---------------------------------------------------------------- the Artillery: a split-trail light howitzer of the 1940s

TRAIL_PIN = np.array([0.30, -0.18, 0.50])
RIGHT_TRAIL, LEFT_TRAIL, DRAWBAR = 6, 7, 8


def artillery(fine):
    g = Gun("artillery", (0, -0.05, 1.2), (CARRIAGE, CRADLE, BARREL, LEFT, RIGHT, RIGHT_TRAIL, LEFT_TRAIL, DRAWBAR))
    to, up = g.to, g.up
    r, half, x = 0.508, 0.122, 0.89
    axle = (0, r)
    # ---- tyres: a rounded casing with bars of tread across both shoulders
    sides = 24 if fine else 20
    body = r - 0.022 if fine else r
    k = body / r
    prof = [(0.27, half - 0.025), (0.33, half), (0.43, half - 0.004), (body, half - 0.045), (body, 0.045 - half), (0.43, 0.004 - half), (0.33, -half), (0.27, 0.025 - half)]
    prof = some(prof, (0, 2, 3, 4, 5, 7), fine)
    run = np.concatenate([[0], np.cumsum(np.hypot(*np.diff(np.array(prof), axis=0).T))])
    a = np.arange(sides) * math.tau / sides
    # The far copy has no bars: every other corner of its tread stands lower instead.
    low = [0.026 * (i % 2) * (not fine) for i in range(sides)]
    v = np.array([[(p - k * (p == body)) * math.cos(t), (p - k * (p == body)) * math.sin(t), h] for p, h in prof for t, k in zip(a, low)])
    uv = np.array([[TREAD[0] + 2 + (i % 2) * (TREAD[2] - 4), TREAD[1] + 2 + k / run[-1] * (TREAD[3] - 4)] for k in run for i in range(sides)])
    s = T.Solid()
    s.mesh(v, T.grid(len(prof), sides, True)[:, ::-1], uv, 60, 25)
    if fine:
        lugs = 18
        for k in range(lugs * 2):
            side, mid = 1 if k % 2 else -1, k * math.tau / lugs / 2
            v = []
            for rad, h, w in ((r, 0.008, 0.34), (r - 0.003, half - 0.038, 0.40), (0.43, half + 0.008, 0.34)):
                for e in (-1, 1):
                    t = mid + e * w * math.tau / lugs / 2
                    v += [[rad * math.cos(t), rad * math.sin(t), h * side], [(rad - 0.04) * math.cos(t), (rad - 0.04) * math.sin(t), h * side * 0.8]]
            v = np.array(v)
            f = np.array([(0, 2, 6), (0, 6, 4), (4, 6, 10), (4, 10, 8), (0, 4, 5), (0, 5, 1), (4, 8, 5), (2, 7, 6), (2, 3, 7), (6, 7, 10)])
            c = v.mean(0) - [0.055 * math.cos(mid), 0.055 * math.sin(mid), 0]
            p = v[f]
            wrong = np.einsum("ij,ij->i", np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0]), p.mean(1) - c) < 0
            f[wrong] = f[wrong][:, ::-1]
            worn, foot = [TYRE[0] + 60, TYRE[1] + 9], [TYRE[0] + 60, TYRE[1] + 30]
            s.mesh(v, f, np.array([foot if i % 2 else worn for i in range(12)], float), 30, 25)
    g.wheel(s, (x, *axle), name="wheel")
    # ---- the pressed disc, its hub, six nuts
    n = 20 if fine else 12
    dish = [(0.285, half - 0.03), (0.268, half - 0.012), (0.25, half - 0.03), (0.23, 0.015), (0.14, 0.062), (0.12, 0.066), (0.085, 0.12), (0.08, 0.165), (0.05, 0.183), (0, 0.186)]
    g.wheel(T.lathe(some(dish, (0, 2, 3, 5, 7, 9), fine), n, uv=T.disc(FACE, 0.285), crease=45, gloss=45), (x, *axle), name="hubs")
    back = [(0.28, half - 0.03), (0.23, 0.02), (0.15, 0.03), (0.15, 0.12), (0, 0.125)]
    g.wheel(T.lathe(some(back, (0, 2, 4), fine), n if fine else 8, uv=T.disc(FACE, 0.285), crease=45), (x, *axle), INWARD)
    for k in range(6 if fine else 0):
        t = k * math.tau / 6 + 0.3
        g.wheel(T.lathe([(0.022, 0), (0.016, 0.034), (0, 0.036)], 6, uv=spot(NUT), crease=50), (x + 0.056, axle[0] + 0.112 * math.cos(t), axle[1] + 0.112 * math.sin(t)))

    # ---- what recoils: tube, breech ring, the sleigh with the recoil cylinder, and the recuperator on top
    n = 16 if fine else 10
    rings = [(0.115, -0.60), (0.115, -0.05), (0.107, 0.0), (0.107, 0.93), (0.088, 0.98), (0.077, 1.55), (0.081, 1.57), (0.081, 1.69), (0.06, 1.69)]
    g.lay(tube(some(rings, (0, 3, 4, 7, 8), fine), n), BARREL, name="tube")
    bore(g, 1.692, 0.056, fine)
    g.add(beam(to(0, -0.01, -0.884), to(0, -0.01, -0.58), 0.30, 0.31, pic=SQUARE, up=up), BARREL, name="tube")
    if fine:
        g.add(beam(to(0.0, 0.0, -0.80), to(0.0, 0.0, -0.66), 0.36, 0.17, pic=IRON, up=up), BARREL)  # the sliding block, seen at both sides
        g.add(beam(to(-0.16, 0.06, -0.72), to(-0.30, 0.13, -0.78), 0.035, 0.035, pic=IRON, up=up), BARREL)
        g.lay(tube([(0.055, -0.886), (0.055, -0.90), (0, -0.90)], 10, IRON), BARREL)
    can = [(0, -0.29), (0.062, -0.285), (0.062, -0.20), (0.055, -0.19), (0.055, 0.40), (0.066, 0.41), (0.066, 0.50), (0.055, 0.51), (0.055, 0.93), (0.07, 0.94), (0.07, 1.055), (0, 1.06)]
    g.lay(tube(some(can, (0, 1, 8, 9, 10, 11), fine), 12 if fine else 7), BARREL, up=0.185, name="recuperator")
    if fine:
        g.lay(T.lathe([(0.03, 1.06), (0.03, 1.085), (0, 1.087)], 6, uv=spot(NUT), crease=40), BARREL, up=0.185)
    # The yoke in front that ties the two together, and another at the shield.
    for along, long in ((0.90, 0.14), (0.30, 0.10)) if fine else ((0.90, 0.14),):
        loop = [(-0.135, -0.13), (0.135, -0.13), (0.135, 0.03), (0.082, 0.13), (0.082, 0.22), (0.045, 0.262), (-0.045, 0.262), (-0.082, 0.22), (-0.082, 0.13), (-0.135, 0.03)]
        g.add(cut(loop, lambda p, k: np.array([to(a, b, along - long * k) for a, b in p]), over(loop, SQUARE), over(loop, SQUARE), rim=IRON), BARREL)
    g.add(beam(to(0, -0.135, -0.62), to(0, -0.135, 1.05), 0.22, 0.06, pic=LONG, up=up), BARREL)

    # ---- the cradle: a trough under the sleigh, deeper round the trunnions, its end closed by a square face
    for side in (-1, 1):
        g.add(beam(to(side * 0.115, -0.195, -1.34), to(side * 0.115, -0.195, 1.11), 0.035, 0.15, pic=RIVETS, up=up, skip="" if fine else "u"), CRADLE, name="cradle")
    g.add(beam(to(0, -0.262, -1.34), to(0, -0.262, 1.11), 0.2, 0.022, pic=LONG, up=up, skip="ab"), CRADLE)
    g.add(beam(to(0, -0.195, 1.04), to(0, -0.195, 1.13), 0.27, 0.19, pic=SQUARE, up=up), CRADLE)
    if fine:
        g.lay(T.lathe([(0.045, 1.13), (0.045, 1.15), (0.022, 1.155), (0.02, 1.18), (0, 1.182)], 10, uv=round_(ROD, (1.13, 1.18)), crease=40), CRADLE, up=-0.195)
        g.add(beam(to(0, -0.195, -1.36), to(0, -0.195, -1.32), 0.26, 0.17, pic=SQUARE, up=up), CRADLE)
    # The quadrant plate with its round holes at each side, which the trunnions stand on.
    arc = [(-0.20, -0.36), (0.02, -0.40), (0.20, -0.33), (0.23, -0.20), (0.16, 0.03), (0.05, 0.12), (-0.07, 0.12), (-0.17, 0.02)]
    for side in (-1, 1):
        g.add(cut(arc, lambda p, k: np.array([to(side * (0.175 - 0.035 * k), b, a) for a, b in p]), over(arc, PLATE), None if not fine else over(arc, PLATE), rim=IRON), CRADLE)

    # ---- the top carriage: cheeks, trunnion caps, the spring in its tube, the pintle
    cheek = [(-0.30, 0.60), (0.12, 0.60), (0.12, 0.78), (0.045, 1.23), (0.0, 1.29), (-0.10, 1.29), (-0.145, 1.23), (-0.30, 0.86)]
    for side in (-1, 1):
        g.add(upright(cheek, side * 0.24, side * 0.24, PLATE, 0.04))
    if fine:
        g.add(T.lathe([(0.085, 0), (0.085, 0.03), (0.05, 0.035), (0.045, 0.06), (0, 0.062)], 12, uv=round_(ROD, (0, 0.06)), crease=40), 1, T.OUT, (0.24, *g.trunnion[1:]), both=True)
        g.add(rod((0, -0.12, 0.62), to(0, -0.30, 0.22), 0.07, 8))
        g.add(rod((0.10, 0.12, 0.58), (0.10, 0.10, 0.86), 0.022, 5), both=True)
    g.add(beam((0, -0.32, 0.61), (0, 0.16, 0.61), 0.50, 0.14, pic=PLATE))

    # ---- axle, its equalizing support, brakes
    ay, az = axle
    g.add(beam((-0.74, ay, az - 0.02), (0.74, ay, az - 0.02), 0.10, 0.12, skip="ab"))
    if fine:
        for z in (az + 0.045, az - 0.085):
            g.add(beam((-0.70, ay, z), (0.70, ay, z), 0.15, 0.022, pic=IRON, skip="ab"))
        g.add(T.lathe([(0.07, 0), (0.07, 0.05), (0.03, 0.06), (0, 0.065)], 10, uv=round_(ROD, (0, 0.06)), crease=40), 1, T.AHEAD, (0, 0.10, az - 0.01))
        for side in (-1, 1):
            g.add(beam((side * 0.05, 0.10, az + 0.02), (side * 0.19, 0.12, az + 0.22), 0.07, 0.03, pic=RIVETS, up=(0, 1, 0)))
            g.add(beam((side * 0.70, 0.07, az - 0.12), (side * 0.70, 0.02, az + 0.34), 0.03, 0.035, pic=IRON, up=(0, 1, 0)))
    # The brake drums.
    g.add(T.lathe([(0.17, 0), (0.17, 0.09), (0, 0.09)], n if fine else 8, uv=round_(ROD, (0, 0.09)), crease=40), 1, INWARD, (0.80, *axle), both=True)

    # ---- the shield: a plate each side between the wheels, a wing over each tyre, a hinged flap along the top, an apron below
    def place(p, k):
        z = p[:, 1]
        y = 0.17 - 0.10 * np.maximum(z - 0.92, 0) + 0.35 * np.minimum(z - 0.92, 0) - 0.35 * np.maximum(z - 1.29, 0)
        return np.column_stack([p[:, 0], y - 0.028 * k, z])
    loops = []
    for side in (-1, 1):
        loops += [[(side * a, b) for a, b in q] for q in (
            [(0.20, 0.92), (0.60, 0.92), (0.60, 1.03), (0.60, 1.29), (0.20, 1.29)],
            [(0.30, 0.68), (0.60, 0.68), (0.60, 0.92), (0.20, 0.92), (0.20, 0.80)],
            [(0.60, 1.03), (0.645, 1.12), (0.72, 1.16), (0.86, 1.16), (0.89, 1.19), (0.89, 1.29), (0.60, 1.29)],
            [(0.20, 1.29), (0.60, 1.29), (0.89, 1.29), (0.885, 1.49), (0.85, 1.524), (0.215, 1.524), (0.20, 1.49)])]
    shield(g, place, loops, (-0.9, 0.9, 0.66, 1.54), ((4, 4, 360, 176), (4, 188, 360, 176)))
    if fine:
        for side in (-1, 1):
            for a in (0.30, 0.76):
                c = place(np.array([[side * a, 1.22], [side * a, 1.36]]), -0.4)
                g.add(beam(c[0], c[1], 0.055, 0.02, pic=IRON, up=(0, 1, 0), skip="ab"))
            c = place(np.array([[side * 0.48, 1.10]]), 1)[0]
            g.add(rod(c, (side * 0.30, -0.42, 0.62), 0.016, 5, caps=False))

    # ---- laying gear: elevation on the right, traverse and the panoramic sight on the left, the range quadrant's box
    if fine:
        handwheel(g, (-0.33, -0.30, 0.93), 0.13, -1, fine)
        handwheel(g, (0.33, -0.36, 0.86), 0.12, 1, fine)
        g.add(rod((0.24, -0.36, 0.86), (0.30, -0.36, 0.86), 0.025, 6))
        g.add(beam((-0.33, -0.34, 1.20), (-0.33, -0.14, 1.20), 0.07, 0.19, pic=SQUARE))
        g.add(beam((0.33, -0.30, 1.16), (0.33, -0.16, 1.16), 0.09, 0.12, pic=SQUARE))
        g.add(rod((0.33, -0.23, 1.20), (0.33, -0.23, 1.42), 0.024, 6))
        g.add(beam((0.33, -0.28, 1.45), (0.33, -0.17, 1.45), 0.055, 0.06, pic=IRON))
        g.add(T.lathe([(0.02, 0), (0, 0.004)], 6, uv=spot(GLASS)), 1, T.AHEAD, (0.33, -0.168, 1.45))

    # ---- split trails with their spades, spread 30 degrees each way
    spread = math.radians(30)
    way = np.array([math.sin(spread), -math.cos(spread), 0])
    across = np.array([way[1], -way[0], 0])
    for side in (-1, 1):
        m = np.array([side, 1, 1])

        def trail(part, name=None):
            g.add(part, LEFT_TRAIL if side > 0 else RIGHT_TRAIL, name=name)

        a, b = TRAIL_PIN, TRAIL_PIN + way * 3.24 - [0, 0, 0.18]
        d = (b - a) / np.linalg.norm(b - a)
        trail(beam(a * m, b * m, 0.115, 0.21, (0.10, 0.17), RIVETS, skip="" if fine else "ab"), name="trail" if side > 0 else None)
        for k in (0.03, 0.42, 0.70) if fine else ():
            c = a + (b - a) * k
            trail(beam((c - d * 0.035) * m, (c + d * 0.035) * m, 0.145, 0.245 - 0.035 * k, pic=IRON))
        # The nose of the trail and the spade: a raked blade with a web behind it.
        c = b + d * 0.12
        trail(beam((b - d * 0.02) * m, c * m, 0.15, 0.17, (0.17, 0.10), skip="" if fine else "a"))
        trail(beam((b + [0, 0, 0.0] - d * 0.10) * m, (b * [1, 1, 0] + d * [1, 1, 0] * 0.14 + [0, 0, 0.01]) * m, 0.33, 0.035, (0.30, 0.03), PLATE, up=d * m, skip="" if fine else "ab"))
        trail(beam((b * [1, 1, 0] + way * 0.02 + [0, 0, 0.02]) * m, (b * [1, 1, 0] + way * 0.30 + [0, 0, 0.02]) * m, 0.38, 0.04, (0.30, 0.04), PLATE))
        if fine:
            for e in (-1, 1):
                trail(beam((b + across * 0.10 * e - [0, 0, 0.06]) * m, (b * [1, 1, 0] + way * 0.20 + across * 0.11 * e + [0, 0, 0.03]) * m, 0.03, 0.03, pic=IRON, skip="ab"))
            # Lifting handles, and the staffs strapped along the left trail.
            c = a + (b - a) * 0.80 + [0, 0, 0.13]
            trail(beam((c - d * 0.09) * m, (c + d * 0.09) * m, 0.03, 0.03, pic=IRON))
            for e in (-0.08, 0.08):
                trail(beam((c + d * e - [0, 0, 0.05]) * m, (c + d * e) * m, 0.028, 0.028, pic=IRON, up=d, skip="ab"))
            if side > 0:
                for z in (0.05, -0.02):
                    p, q = (a + (b - a) * k + across * -0.085 + [0, 0, z] for k in (0.30, 0.78))
                    trail(rod(p, q, 0.02, 5))
        if side < 0:  # The drawbar folds over the right trail.
            e = b + d * 0.02 + [0, 0, 0.10]
            f = e - d * 0.62 + [0, 0, 0.16]
            g.drawbar = e * m
            g.add(beam(g.drawbar, f * m, 0.065, 0.065, pic=IRON, skip="a"), DRAWBAR)
            if fine:
                g.add(T.ring(0.055, 0.02, 8), DRAWBAR, np.eye(3), (f - d * 0.07) * m)
    return g


# ---------------------------------------------------------------- the Howitzer: a heavy howitzer of 1918

def howitzer(fine):
    g = Gun("howitzer", (0, 0, 1.4))
    to, up = g.to, g.up
    r, x = 0.675, 0.762
    axle = (0, r)
    # ---- wheels: a solid rubber tyre on a wooden rim, fourteen spokes in iron shoes, a banded hub
    n = 36 if fine else 24
    rim = [(0.555, 0.045), (0.63, 0.048), (0.637, 0.06), (0.665, 0.058), (0.675, 0.045), (0.675, -0.045), (0.665, -0.058), (0.637, -0.06), (0.63, -0.048), (0.555, -0.045), (0.555, 0.045)]
    rim = some(rim, (0, 3, 6, 9, 10), fine)
    s = T.Solid()
    a = np.arange(n) * math.tau / n + math.pi / n
    rad = np.array([p if fine or p < 0.6 else r for p, _ in rim])
    v = np.array([[p * math.cos(t), p * math.sin(t), h] for p, (_, h) in zip(rad, rim) for t in a])
    f = T.grid(len(rim), n, True)[:, ::-1]
    ring = f.min(1) // n
    tyre = (ring == 4) if fine else (ring == 1)
    hole = ring == len(rim) - 2
    s.mesh(v, f[~tyre & ~hole], T.disc(FACE, r)(v), 30, 30)
    for which, box in ((tyre, TYRE), (hole, SPOKE)):
        uv = np.array([[box[0] + 2 + (i % 2) * 90, box[1] + 3 + (h > 0) * (box[3] - 6)] for _, h in rim for i in range(n)])
        s.mesh(v, f[which], uv, 50, 30)
    g.wheel(s, (x, *axle), name="wheel")
    g.sizes["wheels"] = g.sizes["wheel"]
    for i in range(14):
        t = (i + 0.5) * math.tau / 14
        c, d = math.cos(t), math.sin(t)
        s = beam((x, axle[0] + 0.10 * c, axle[1] + 0.10 * d), (x, axle[0] + 0.56 * c, axle[1] + 0.56 * d), 0.078, 0.066, (0.056, 0.05), SPOKE, up=(1, 0, 0), skip="ab" if fine else "abu")
        g.wheel(s, (0, 0, 0), np.eye(3))
        if fine:
            e = beam((x, axle[0] + 0.535 * c, axle[1] + 0.535 * d), (x, axle[0] + 0.557 * c, axle[1] + 0.557 * d), 0.085, 0.07, (0.13, 0.08), IRON, up=(1, 0, 0), skip="ab")
            g.wheel(e, (0, 0, 0), np.eye(3))
    n = 14 if fine else 8
    hub = [(0.15, 0.03), (0.15, 0.055), (0.112, 0.06), (0.10, 0.12), (0.113, 0.125), (0.113, 0.15), (0.08, 0.155), (0.075, 0.20), (0.045, 0.21), (0, 0.212)]
    g.wheel(T.lathe(some(hub, (0, 1, 5, 7, 9), fine), n, uv=T.disc(FACE, r), crease=40, gloss=60), (x, *axle))
    inner = [(0.15, 0.03), (0.15, 0.055), (0.11, 0.06), (0.11, 0.15)]
    g.wheel(T.lathe(some(inner, (0, 3), fine), n, uv=T.disc(FACE, r), crease=40), (x, *axle), INWARD)

    # ---- what recoils: the howitzer with its counterweight and breech, lying on the sleigh with its two cylinders
    n = 20 if fine else 12
    ax = 0.045  # the bore lies this far over the trunnions
    rings = [(0.186, -0.57), (0.186, 0.02), (0.166, 0.56), (0.166, 0.60), (0.134, 0.62), (0.098, 1.64), (0.104, 1.68), (0.128, 1.70), (0.128, 1.755), (0.122, 1.761), (0.085, 1.761)]
    g.lay(tube(some(rings, (0, 1, 3, 4, 5, 7, 9, 10), fine), n), BARREL, up=ax, name="tube")
    bore(g, 1.762, 0.0775, fine, ax)
    g.lay(tube(some([(0.15, 0.545), (0.182, 0.55), (0.182, 0.61), (0.15, 0.615)], (1, 2), fine), n), BARREL, up=ax)  # the holding-down band
    block = [(-0.20, 0.0), (0.20, 0.0), (0.20, 0.22), (0.15, 0.34), (0.08, 0.375), (-0.08, 0.375), (-0.15, 0.34), (-0.20, 0.22)]
    g.add(cut(block, lambda p, k: np.array([to(a, b, -0.36 - 0.21 * k) for a, b in p]), over(block, SQUARE), over(block, SQUARE), rim=BAR, bare=(0,)), BARREL)
    g.lay(tube(some([(0, -0.635), (0.09, -0.63), (0.105, -0.60), (0.14, -0.595), (0.145, -0.57)], (0, 1, 4), fine), 14 if fine else 8, ROD), BARREL, up=ax)
    if fine:
        g.add(rod(to(-0.13, ax + 0.02, -0.60), to(-0.13, ax - 0.20, -0.66), 0.018, 5), BARREL)
        g.lay(T.lathe([(0.03, -0.66), (0.03, -0.63), (0, -0.668)][::-1][1:] + [(0.03, -0.63)], 6, uv=spot(BRASS)), BARREL, up=ax)
    g.add(beam(to(0, -0.175, -0.60), to(0, -0.175, 1.531), 0.27, 0.13, pic=LONG, up=up, skip="" if fine else "u"), BARREL, name="sleigh")
    g.add(beam(to(0, -0.20, 1.40), to(0, -0.20, 1.535), 0.36, 0.20, pic=SQUARE, up=up), BARREL)
    if fine:
        for dx in (-0.085, 0.085):  # the ends of the two cylinders in it
            g.lay(T.lathe([(0.062, 1.535), (0.062, 1.56), (0.034, 1.565), (0.034, 1.60), (0, 1.602)], 6, uv=round_(ROD, (1.535, 1.60)), crease=30), BARREL, dx, -0.20)
        g.add(beam(to(0, -0.10, 0.36), to(0, -0.10, 0.62), 0.30, 0.05, pic=IRON, up=up), BARREL)

    # ---- the cradle: a deep trough with rounded corners. Behind the breech it is open, and the sleigh slides back along it
    w = 0.185
    section = [(-w, -0.13), (-w, -0.30), (-0.13, -0.371), (0.13, -0.371), (w, -0.30), (w, -0.13)]
    for (a, b), (c, d) in zip(section[:-1], section[1:]):
        p = np.array([to(a, b, -1.83), to(c, d, -1.83), to(c, d, 1.405), to(a, b, 1.405)])
        tall = abs(b - d) > 0.1
        out = np.cross(p[1] - p[0], p[2] - p[0]) @ (p.mean(0) - to(0, -0.2, -0.2)) > 0
        s = T.Solid()
        q = p if out else p[::-1]
        s.mesh(q, [(0, 1, 2), (0, 2, 3)], framed(q, RIVETS if tall else BAR), 20, 45)
        if fine or tall:  # and its inside, where it is empty
            inner = np.array([to(a * 0.88, b + 0.02, -1.83), to(c * 0.88, d + 0.02, -1.83), to(c * 0.88, d + 0.02, -0.55), to(a * 0.88, b + 0.02, -0.55)])
            q = inner[::-1] if out else inner
            s.mesh(q, [(0, 1, 2), (0, 2, 3)], framed(q, BAR), 20, 45)
        g.add(s, CRADLE, name="cradle")
    face = [(a, b) for a, b in section]
    g.add(cut(face, lambda p, k: np.array([to(a, b, 1.405 - 0.02 * k) for a, b in p]), over(face, SQUARE), None, bare=range(6)), CRADLE)
    if fine:
        for along in (-1.80, -0.72, 0.20, 1.36):  # straps round the trough
            for side in (-1, 1):
                g.add(beam(to(side * 0.192, -0.12, along), to(side * 0.192, -0.31, along), 0.07, 0.022, pic=IRON, up=(1, 0, 0), skip="u"), CRADLE)
        for side in (-1, 1):  # rails along its top, and the elevating arc behind the trunnions
            g.add(beam(to(side * 0.185, -0.125, -1.83), to(side * 0.185, -0.125, 1.405), 0.05, 0.022, pic=IRON, up=up), CRADLE)
            arc = [(0.10, -0.36), (0.02, -0.52), (-0.16, -0.70), (-0.40, -0.79), (-0.40, -0.72), (-0.22, -0.62), (-0.10, -0.50), (-0.10, -0.36)]
            g.add(cut(arc, lambda p, k: np.array([to(side * (0.12 - 0.05 * k), b, a) for a, b in p]), over(arc, IRON), over(arc, IRON), rim=IRON), CRADLE)

    # ---- the trail: two pressed cheeks that bend down behind the axle and close on one spade
    ay, az = axle
    bend = -1.90
    cheek = [(0.16, 0.46), (0.29, 0.60), (0.32, 0.86), (0.27, 1.06), (0.09, 1.44), (0.03, 1.48), (-0.05, 1.48), (-0.11, 1.42), (-0.19, 1.02), (-0.30, 0.82), (-0.50, 0.69), (-0.90, 0.59),
             (bend, 0.415), (bend, 0.145), (-0.90, 0.30), (-0.35, 0.36)]
    if not fine:
        cheek = [cheek[k] for k in (0, 1, 3, 5, 7, 8, 10, 12, 13, 15)]
    rear = [(bend, 0.415), (-3.50, 0.26), (-3.66, 0.18), (-3.62, 0.06), (-3.30, 0.05), (bend, 0.145)]
    half, tip = 0.30, 0.13
    for side in (-1, 1):
        g.add(upright(cheek, side * half, side * half, PLATE, 0.045, shut=(bend,)), name="trail")
        g.add(upright(rear, side * half, side * tip, RIVETS, 0.045, shut=(bend,)), name="trail")
        if fine:  # the flange pressed along its top edge
            for p, q in zip(cheek[8:12], cheek[9:13]):
                g.add(beam((side * (half + 0.02), *p), (side * (half + 0.02), *q), 0.05, 0.03, pic=IRON, skip="ab"))
            g.add(beam((side * (half + 0.02), *rear[0]), (side * (tip + 0.02), *rear[1]), 0.05, 0.03, pic=IRON, skip="a"))
            g.add(T.lathe([(0.10, 0), (0.10, 0.03), (0.055, 0.035), (0.05, 0.07), (0, 0.072)], 12, uv=round_(ROD, (0, 0.07)), crease=40), 1, T.OUT if side > 0 else INWARD, (side * half, *g.trunnion[1:]))
    # The box's lid, its floor between the cheeks, the front plate.
    lid = [(-half + 0.02, bend), (half - 0.02, bend), (tip, -3.50), (-tip, -3.50)]
    g.add(cut(lid, lambda p, k: np.column_stack([p[:, 0], p[:, 1], np.interp(p[:, 1], [-3.5, bend], [0.25, 0.405]) - 0.02 * k]), over(lid, PLATE), None, bare=range(4)))
    floor = [(-half + 0.02, bend), (half - 0.02, bend), (half - 0.02, -0.35), (-half + 0.02, -0.35)]
    g.add(cut(floor, lambda p, k: np.column_stack([p[:, 0], p[:, 1], np.interp(p[:, 1], [bend, -0.9, -0.35], [0.17, 0.32, 0.38]) + 0.02 * (1 - k)]), over(floor, PLATE), None, bare=range(4)))
    g.add(beam((0, 0.20, 0.52), (0, 0.29, 0.86), half * 2 - 0.05, 0.03, pic=PLATE, up=(0, -1, 0), skip="ab"))
    g.add(beam((-half, bend + 0.02, 0.40), (half, bend + 0.02, 0.40), 0.07, 0.05, pic=IRON, skip="abu"))
    g.add(beam((-0.96, ay, az), (0.96, ay, az), 0.10, 0.11, pic=BAR, skip="ab"))
    if fine:
        for side in (-1, 1):
            g.add(beam((side * 0.34, ay - 0.10, az), (side * 0.34, ay + 0.10, az), 0.08, 0.20, pic=SQUARE))
        # On the trail: the loading tray's pole, its rests, the box.
        g.add(rod((0.09, -1.62, 0.56), (0.07, -3.55, 0.36), 0.034, 7))
        for y, z in ((-1.95, 0.45), (-2.70, 0.38), (-3.40, 0.30)):
            g.add(beam((0.08, y, z - 0.03), (0.08, y - 0.05, z - 0.03), 0.12, 0.11, pic=IRON, skip="u"))
        g.add(beam((-0.06, -2.05, 0.43), (-0.06, -2.42, 0.39), 0.17, 0.11, pic=SQUARE, skip="u"))
        for side in (-1, 1):
            for y in (-2.45, -3.05):
                t = (y - bend) / (-3.62 - bend)
                e = half + (tip - half) * t + 0.035
                g.add(beam((side * e, y - 0.10, 0.27), (side * e, y + 0.10, 0.27), 0.03, 0.03, pic=IRON))
    # The float and the spade under the tail, then the towing eye.
    for side in (-1, 1):
        wing = [(0.06, -3.02), (0.36, -3.10), (0.42, -3.22), (0.42, -3.52), (0.10, -3.62)]
        g.add(cut(wing, lambda p, k: np.column_stack([side * p[:, 0], p[:, 1], np.full(len(p), 0.075 - 0.06 * k)]), over(wing, PLATE), None, bare=(4,)))
        if fine:
            g.add(beam((side * 0.14, -3.18, 0.22), (side * 0.36, -3.30, 0.08), 0.05, 0.04, pic=IRON, skip="b"))
    g.add(beam((0, -3.50, 0.11), (0, -3.60, -0.0), 0.62, 0.05, pic=PLATE, up=(0, -1, 0), skip="b"))
    g.add(beam((0, -3.55, 0.17), (0, -3.86, 0.155), 0.16, 0.12, (0.10, 0.07)))
    s = T.ring(0.062, 0.027, 10 if fine else 6)
    g.add(s, 1, np.eye(3), (0, -3.94, 0.155), name="trail")

    # ---- the shield: one sloping plate with an arch for the howitzer, and the hood behind it
    def place(p, k):
        lean = np.array([0, 1, 0.404]) / math.hypot(1, 0.404)
        return np.column_stack([p[:, 0], 0.917 - 0.404 * (p[:, 1] - 0.394), p[:, 1]]) - 0.03 * k * lean
    arch = [(0, 1.835), (0.11, 1.805), (0.19, 1.73), (0.235, 1.61), (0.235, 0.96), (0.20, 0.86), (0.12, 0.79), (0, 0.77)]
    if not fine:
        arch = [arch[k] for k in (0, 2, 3, 4, 6, 7)]
    loops = [[(side * a, b) for a, b in [(0, 0.394), (0.72, 0.394), (0.75, 0.43), (0.75, 1.16), (0.72, 1.26), (0.72, 1.86), (0.69, 1.889), (0, 1.889), *arch]] for side in (-1, 1)]
    shield(g, place, loops, (-0.77, 0.77, 0.38, 1.90), ((4, 4, 304, 300), (4, 312, 304, 300)))
    if fine:
        s = T.lathe([(0.235, 0), (0.235, 0.26)], 10, uv=round_(TUBE, (0, 0.26)), start=-math.pi / 2, sweep=math.pi)
        c = place(np.array([[0, 1.61]]), 0.5)[0]
        g.add(s, 1, np.array([[0, 1, 0], [0, 0, -1], [1, 0, 0]], float), c)
        for side in (-1, 1):
            a, b = place(np.array([[side * 0.62, 0.50], [side * 0.62, 1.80]]), 1.7)
            g.add(beam(a, b, 0.05, 0.03, pic=IRON, up=(0, 1, 0), skip="ab"))
            c = place(np.array([[side * 0.45, 1.15]]), 1)[0]
            g.add(rod(c, (side * 0.31, -0.02, 0.92), 0.022, 6, caps=False))
            g.add(rod(place(np.array([[side * 0.50, 0.62]]), 1)[0], (side * 0.36, 0.10, 0.72), 0.022, 6, caps=False))
            # The brake shoes ahead of the tyres.
            g.add(beam((side * 0.762, 0.655, 0.86), (side * 0.762, 0.70, 0.66), 0.13, 0.05, pic=IRON, up=(0, 1, 0)))
            g.add(beam((side * 0.73, 0.70, 0.72), (side * 0.45, 0.72, 0.72), 0.045, 0.045, pic=IRON, skip="ab"))
        # Laying wheels at both sides, and the panoramic sight on the left trunnion.
        handwheel(g, (0.40, -0.22, 1.02), 0.165, 1, fine)
        handwheel(g, (0.38, 0.10, 0.80), 0.12, 1, fine)
        handwheel(g, (-0.38, 0.0, 0.88), 0.14, -1, fine)
        g.add(rod((0.30, -0.22, 1.02), (0.38, -0.22, 1.02), 0.03, 6))
        g.add(beam((0.37, -0.12, 1.44), (0.37, 0.04, 1.44), 0.10, 0.13, pic=SQUARE))
        g.add(rod((0.37, -0.06, 1.48), (0.37, -0.06, 1.68), 0.026, 6))
        g.add(beam((0.37, -0.11, 1.71), (0.37, 0.01, 1.71), 0.06, 0.065, pic=IRON))
        g.add(T.lathe([(0.022, 0), (0, 0.004)], 6, uv=spot(GLASS)), 1, T.AHEAD, (0.37, 0.012, 1.71))
    return g


# ---------------------------------------------------------------- the Field Cannon: a bronze gun on a wooden carriage, 1765 to 1815

def cannon(fine):
    """`fine` is 2 for the nearest copy, 1 for the one at play distance and 0 for the far one."""
    g = Gun("gun", (0, 0.13, 1.08), (CARRIAGE, TUBE_BONE, LEFT_WHEEL, RIGHT_WHEEL), (LEFT_WHEEL, RIGHT_WHEEL))
    to, r, x = g.to, 0.73, 0.76
    pick = (lambda a, b, c: (c, b, a)[fine])

    # ---- wheels: six felloes under an iron tyre, twelve spokes, a long banded nave
    n = pick(30, 18, 12)
    rim = pick([(0.60, 0.036), (0.612, 0.044), (0.70, 0.044), (0.73, 0.038), (0.73, -0.038), (0.70, -0.044), (0.60, -0.040), (0.60, 0.036)],
               [(0.60, 0.040), (0.73, 0.040), (0.73, -0.040), (0.60, -0.040), (0.60, 0.040)], [(0.60, 0.040), (0.73, 0.040), (0.73, -0.040), (0.60, -0.040)])
    s = T.Solid()
    a = np.arange(n) * math.tau / n + math.pi / n
    v = np.array([[p * math.cos(t), p * math.sin(t), h] for p, h in rim for t in a])
    f = T.grid(len(rim), n, True)[:, ::-1]
    ring = f.min(1) // n
    tyre, hole = ring == pick(3, 1, 1), (ring == len(rim) - 2) & (fine > 0)
    s.mesh(v, f[~tyre & ~hole], T.disc(FACE, r)(v), 30, 30)
    for which, box in ((tyre, TYRE), (hole, SPOKE)):
        if which.any():
            s.mesh(v, f[which], np.array([[box[0] + 2 + (i % 2) * 90, box[1] + 3 + (h > 0) * (box[3] - 6)] for _, h in rim for i in range(n)]), 50, 30)
    g.wheel(s, (x, 0, r), name="wheel")
    for i in range(12):
        t = (i + 0.5) * math.tau / 12
        c, d = math.cos(t), math.sin(t)
        g.wheel(beam((x, 0.11 * c, r + 0.11 * d), (x, 0.61 * c, r + 0.61 * d), 0.078, 0.066, (0.052, 0.052), SPOKE, up=(1, 0, 0), skip=pick("ab", "abu", "abu")),
                (0, 0, 0), np.eye(3))
    n = pick(12, 7, 5)
    nave = [(0.148, 0.0), (0.148, 0.045), (0.128, 0.055), (0.118, 0.115), (0.126, 0.12), (0.126, 0.15), (0.110, 0.155), (0.092, 0.235), (0.060, 0.24)]
    g.wheel(T.lathe(some(nave, (0, 1, 4, 7, 8), fine > 1), n, uv=T.disc(FACE, r), crease=40, gloss=40), (x, 0, r))
    inner = [(0.148, 0.0), (0.148, 0.045), (0.125, 0.06), (0.105, 0.24), (0.05, 0.245)]
    g.wheel(T.lathe(some(inner, (0, 1, 3), fine > 1), n, uv=T.disc(FACE, r), crease=40), (x, 0, r), INWARD)
    g.add(rod((-1.045, 0, r), (1.045, 0, r), 0.038, pick(8, 6, 4)), name="axle")
    if fine > 1:  # the linchpins
        for side in (-1, 1):
            g.add(beam((side * 1.022, 0, r - 0.065), (side * 1.022, 0, r + 0.065), 0.02, 0.026, pic=IRON, up=(1, 0, 0), skip="ab"))
    g.add(beam((-0.51, 0, r - 0.02), (0.51, 0, r - 0.02), 0.13, 0.17, pic=LONG, skip="" if fine else "ab"))

    # ---- the barrel: base ring, two reinforces, chase and swell, with a moulding where each ends
    base = -0.92
    outline = [(0, -0.180), (0.040, -0.176), (0.058, -0.145), (0.050, -0.112), (0.034, -0.098), (0.045, -0.075), (0.120, -0.050), (0.160, -0.022),
               (0.172, -0.015), (0.172, 0.020), (0.158, 0.028), (0.151, 0.590), (0.161, 0.600), (0.161, 0.625), (0.146, 0.635), (0.139, 0.960),
               (0.149, 0.970), (0.149, 0.995), (0.132, 1.005), (0.103, 1.880), (0.114, 1.890), (0.114, 1.910), (0.104, 1.920), (0.112, 1.980),
               (0.138, 2.050), (0.138, 2.070), (0.124, 2.095), (0.122, 2.110), (0.064, 2.110)]
    keep = (0, 2, 4, 8, 11, 13, 14, 18, 19, 22, 24, 27, 28) if fine else (0, 2, 4, 8, 11, 18, 19, 24, 27, 28)
    tubes = [(a, b + base) for a, b in some(outline, keep, fine > 1)]
    g.lay(tube(tubes, pick(18, 9, 6), gloss=95), TUBE_BONE, name="tube")
    g.sizes["barrel"] = np.array([to(0, 0, base), to(0, 0, base + 2.11)])
    bore(g, base + 2.111, 0.0606, fine > 0, bone=TUBE_BONE)
    if fine:
        g.add(rod(to(-0.27, 0, 0), to(0.27, 0, 0), 0.060, pick(12, 6, 6), BRONZE), TUBE_BONE)
    if fine:  # the two handles over the trunnions
        arch = [(-0.135, 0.125), (-0.105, 0.195), (-0.04, 0.215), (0.04, 0.215), (0.105, 0.190), (0.135, 0.120)]
        arch = some(arch, (0, 1, 4, 5), fine > 1)
        for side in (-1, 1):
            for (a, b), (c, d) in zip(arch[:-1], arch[1:]):
                g.add(rod(to(side * 0.062, b, a + 0.02), to(side * 0.062, d, c + 0.02), 0.019, pick(6, 3, 3), BRONZE, caps=False), TUBE_BONE)
    if fine > 1:
        g.add(beam(to(0, 0.155, base + 0.10), to(0, 0.155, base + 0.19), 0.055, 0.02, pic=BRONZE, up=g.up), TUBE_BONE)  # the vent's patch

    # ---- the carriage: two long cheeks that part towards the tail, joined by four transoms
    top = [(0.42, 1.10), (0.24, 1.12), (0.20, 1.07), (0.06, 1.07), (0.02, 1.12), (-0.60, 1.00), (-0.68, 0.965), (-1.35, 0.72), (-1.95, 0.42), (-2.50, 0.36), (-2.61, 0.25)]
    under = [(-2.61, 0.14), (-2.52, 0.04), (-2.36, 0), (-2.00, 0.04), (-1.70, 0.17), (-1.20, 0.42), (-0.50, 0.63), (-0.15, 0.66), (0.34, 0.70), (0.42, 0.78)]
    if fine == 1:
        top, under = [top[k] for k in (0, 1, 4, 6, 7, 8, 9, 10)], [under[k] for k in (1, 2, 4, 5, 7, 9)]
    if not fine:
        top, under = [top[k] for k in (0, 6, 8, 10)], [under[k] for k in (2, 5, 9)]
    front, tail = 0.263, 0.298
    lo, hi = min(q[0] for q in top + under), 0.42
    g.lean = [lo, hi], [tail, front]
    edge = (lambda y: np.interp(y, *g.lean))
    for side in (-1, 1):
        g.add(upright(top + under, side * front, side * tail, PLATE, 0.108), name="cheek")
    for y, z, wide, high in ((0.32, 0.90, 0.11, 0.26), (-0.52, 0.80, 0.11, 0.24), (-1.42, 0.55, 0.14, 0.17), (-2.30, 0.20, 0.42, 0.13)):
        w = edge(y) - 0.10
        g.add(beam((-w, y, z), (w, y, z), wide, high, pic=SQUARE if wide > 0.3 else LONG, skip="ab"))
    # The elevating screw stands on a sole between the cheeks and bears the breech.
    if fine:
        foot = to(0, -0.17, -0.70)
        g.add(rod((0, foot[1], 0.72), (0, foot[1], foot[2] + 0.01), 0.030, pick(8, 5, 4), BRONZE))
        g.add(beam((-0.18, foot[1], 0.71), (0.18, foot[1], 0.71), 0.16, 0.07, pic=LONG, skip="abu"))
        for t in range(2 if fine > 1 else 0):
            c, d = 0.10 * math.cos(t * math.pi / 2 + 0.5), 0.10 * math.sin(t * math.pi / 2 + 0.5)
            g.add(beam((-c, foot[1] - d, 0.83), (c, foot[1] + d, 0.83), 0.022, 0.022, pic=IRON))
    for side in (-1, 1):
        if fine:  # cap squares over the trunnions, and the ends of the trunnions under them
            cap = [(-0.095, 1.10), (-0.07, 1.145), (0.07, 1.155), (0.14, 1.135), (0.17, 1.10)]
            cap = [(a + g.trunnion[1] - 0.02, b) for a, b in some(cap, (0, 2, 4), fine > 1)]
            for (a, b), (c, d) in zip(cap[:-1], cap[1:]):
                g.add(beam((side * 0.211, a, b), (side * 0.211, c, d), 0.095, 0.028, pic=IRON, skip="abu"))
        if fine > 1:
            g.add(T.lathe([(0.058, 0), (0.058, 0.012), (0, 0.014)], 12, uv=spot(BRASS), crease=40), CARRIAGE, T.OUT if side > 0 else INWARD, (side * 0.268, *g.trunnion[1:]))
            for y, z0, z1, wide in ((0.33, 0.78, 1.10, 0.05), (-0.16, 0.67, 1.075, 0.06), (-0.60, 0.61, 0.99, 0.05), (-1.42, 0.33, 0.68, 0.05), (-2.02, 0.05, 0.40, 0.05)):
                g.add(beam((side * (edge(y) + 0.006), y, z0), (side * (edge(y) + 0.006), y, z1), wide, 0.014, pic=IRON, up=(1, 0, 0), skip="u"))
            for (a, b), (c, d) in (((-2.56, 0.05), (-2.30, 0.0)), ((-2.30, 0.0), (-1.98, 0.045))):  # iron under the tail
                g.add(beam((side * (edge(a) - 0.054), a, b), (side * (edge(c) - 0.054), c, d), 0.115, 0.02, pic=IRON, skip="abt"))
            for y, z in ((-0.95, 0.70), (-1.75, 0.35)):  # hooks for the drag ropes
                g.add(beam((side * edge(y), y, z), (side * (edge(y) + 0.06), y, z), 0.035, 0.035, pic=IRON, skip="a"))
    if fine:
        # A handspike hangs on the left cheek, and the sponger's bucket under the axle.
        a, b = (0.335, 0.05, 0.90), (0.375, -1.75, 0.45)
        g.add(rod(a, b, 0.024, pick(6, 3, 3), SPOKE, end=0.034, caps=fine > 1))
        g.add(T.lathe([(0, -0.24), (0.105, -0.24), (0.125, 0), (0.112, 0), (0.09, -0.05), (0, -0.05)][:pick(6, 4, 4)], pick(12, 6, 6), uv=round_(ROD, (-0.24, 0)), crease=40), CARRIAGE, np.eye(3), (0.42, 0.02, 0.53))
    if fine > 1:  # its strap, and the pin of the ring on the tail that turns the piece
        g.add(rod((0.42, 0.02, 0.50), (0.42, 0.02, 0.66), 0.010, 4, caps=False))
        g.add(rod((0, -2.36, 0.26), (0, -2.36, 0.34), 0.022, 5))
    g.add(T.ring(0.085, 0.017, pick(12, 6, 4)), CARRIAGE, np.eye(3), (0, -2.36, 0.33))
    return g


def bore(g, along, r, fine, up=0.0, bone=BARREL):
    """The mouth of the barrel: a bright lip, and the dark inside it."""
    n = 16 if fine else 9
    g.lay(T.lathe([(r, along), (r * 0.94, along - 0.10), (0, along - 0.10)], n, uv=spot(DARK), crease=30, gloss=0), bone, up=up)


# ---------------------------------------------------------------- paint

LOOK = {  # tone, worn edge, deep shade, dirt, dark fittings, tyre, the wheel's face
    "artillery": dict(tone=(122, 129, 84), pale=(196, 199, 152), deep=(43, 45, 26), dirt=(122, 99, 62), iron=(84, 84, 62), tyre=(70, 69, 71), rim=(124, 130, 86)),
    "howitzer": dict(tone=(146, 146, 136), pale=(214, 210, 194), deep=(58, 56, 50), dirt=(126, 103, 74), iron=(88, 86, 82), tyre=(66, 63, 62), rim=(150, 143, 126)),
    "gun": dict(tone=(112, 118, 74), pale=(182, 184, 132), deep=(36, 38, 22), dirt=(112, 88, 56), iron=(92, 90, 96), tyre=(82, 79, 84), rim=(114, 119, 76),
                bronze=(160, 110, 56), shine=(236, 196, 126), brown=(54, 32, 16)),
}


def paint(name, stone, g, free):
    look = {k: np.array(v, float) for k, v in LOOK[name].items()}
    tone, pale, deep, dirt, iron = (look[k] for k in ("tone", "pale", "deep", "dirt", "iron"))
    rng = np.random.default_rng({"artillery": 3745, "howitzer": 3746, "gun": 3747}[name])
    sheet = np.tile(tone, (SHEET[1], SHEET[0], 1))
    sheet[:256, 768:] = stone

    def put(box, c):
        x, y, w, h = box
        c = np.pad(c, ((3, 3), (3, 3), (0, 0)), "edge")
        sheet[y - 3:y + h + 3, x - 3:x + w + 3] = c

    def pixels(box):
        return np.meshgrid(np.arange(box[2]) + 0.5, np.arange(box[3]) + 0.5)

    def coat(shape, base=tone, strong=1.0):
        c = np.tile(np.asarray(base, float), (*shape, 1))
        c = T.mix(c, pale, (T.noise(shape, 40, rng) - 0.5) * 0.5 * strong)
        c = T.mix(c, deep, (0.46 - T.noise(shape, 24, rng)) * 0.55 * strong)
        c *= (0.95 + 0.10 * T.noise(shape, 5, rng))[..., None] * (0.97 + 0.06 * T.noise(shape, 1.5, rng))[..., None]
        chips = np.clip(T.noise(shape, 2, rng) * T.noise(shape, 14, rng) - 0.55, 0, 1) * 2.2
        return T.mix(c, dirt, chips)

    def edged(box, base=tone, wear=0.85, shade=0.35, wide=1.0):
        """A side with a worn pale border, dirt near its foot and light near its top."""
        X, Y = pixels(box)
        c = coat(X.shape, base)
        c *= (1.12 - 0.24 * Y / box[3])[..., None]
        d = np.minimum(np.minimum(X, box[2] - X), np.minimum(Y, box[3] - Y)) / wide
        c = T.mix(c, deep, np.clip(1 - np.abs(d - 5.2) / 2.8, 0, 1) * shade)
        c = T.mix(c, pale, np.clip(1 - (d - 1.2) / 2.0, 0, 1) * wear * (0.55 + 0.6 * T.noise(X.shape, 7, rng)))
        return c

    put(SQUARE, rivets(edged(SQUARE), SQUARE, pale, deep, [(18, 18), (132, 18), (18, 132), (132, 132)], 3.2))
    put(PLATE, rivets(edged(PLATE, wide=0.8), PLATE, pale, deep, [(k, y) for k in range(20, 248, 52) for y in (15, 95)], 2.4))
    put(LONG, rivets(edged(LONG), LONG, pale, deep, [(k, y) for k in range(22, 380, 42) for y in (14, 56)], 2.3))
    put(RIVETS, rivets(edged(RIVETS, wide=0.8), RIVETS, pale, deep, [(k, y) for k in range(12, 248, 14) for y in (13, 87)], 2.3))
    put(BAR, edged(BAR, wide=0.8))
    put(IRON, edged(IRON, iron, 0.6, wide=0.8))
    for box, base in ((TUBE, look.get("bronze", tone * 1.05)), (ROD, iron * 1.2)):
        X, Y = pixels(box)
        up = 1 - Y / box[3] * 2
        bronze = name == "gun" and box == TUBE
        low, high = (look["brown"], look["shine"]) if bronze else (deep, pale)
        c = coat(X.shape, base, 0.25 if bronze else 0.7)
        c = T.mix(c, low, np.clip(-up - 0.05, 0, 1) * (0.9 if bronze else 0.6))
        c = T.mix(c, high, np.clip(up * 1.3 - 0.35, 0, 1) * 0.5)
        if bronze:  # stains, and rubbed bright where hands and sponges pass
            c = T.mix(c, low, np.clip(T.noise(X.shape, 18, rng) - 0.5, 0, 1) * 0.7)
        end = np.minimum(X, box[2] - X)
        put(box, T.mix(c, high, np.clip(1 - end / 2.5, 0, 1) * 0.5))
    X, Y = pixels(SPOKE)
    c = edged(SPOKE, look["rim"] * 1.06, 0.7, 0.3)
    put(SPOKE, T.mix(c, deep, np.clip(1 - np.minimum(X, SPOKE[2] - X) / 26, 0, 1) * 0.55))
    c = edged(TYRE, look["tyre"], 0.35, 0.2)
    if name == "artillery":  # the top of a tread bar, then its foot
        X, Y = pixels(TYRE)
        c = T.mix(np.tile(look["tyre"] * 1.22, (*X.shape, 1)), look["tyre"] * 0.55, np.clip((Y - 14) / 8, 0, 1))
    put(TYRE, c)
    put(DARK, np.tile([14.0, 12, 11], (30, 30, 1)))
    put(NUT, coat((30, 30), pale * 0.9, 0.3))
    put(GLASS, np.tile([96.0, 128, 140], (30, 30, 1)))
    put(BRASS, coat((30, 30), np.array([190, 150, 84.0]), 0.3))
    if name == "gun":
        Y = pixels(BRONZE)[1]
        put(BRONZE, T.mix(T.mix(np.tile(look["bronze"], (*Y.shape, 1)), look["shine"], np.clip(1 - Y / 14, 0, 1) * 0.6), look["brown"], np.clip(Y / 14 - 1.2, 0, 1) * 0.6))
        put(BRASS, np.tile(look["bronze"], (30, 30, 1)))
    put(FACE, wheel_face(name, FACE, look, coat, pixels))
    if name == "artillery":
        X, Y = pixels(TREAD)
        v = np.abs(Y / TREAD[3] * 2 - 1)  # 0 in the middle of the tread, 1 at the rim
        c = np.tile(look["tyre"], (*X.shape, 1)) * (0.86 + 0.28 * T.noise(X.shape, 7, rng))[..., None]
        c = T.mix(c, dirt, T.noise(X.shape, 20, rng) * np.clip(1 - v * 1.2, 0, 1) * 0.55)
        c = T.mix(c, look["tyre"] * 0.45, T.line((v - 0.63) * 60, 1.6, 2) * 0.6)
        c = T.mix(c, look["tyre"] * 1.5, T.line((v - 0.8) * 60, 1.0, 1.2) * 0.5)
        half = np.where(Y < TREAD[3] / 2, X, TREAD[2] - X) / TREAD[2]
        c = T.mix(c, look["tyre"] * 0.4, np.clip((half - 0.5) * 6, 0, 1) * (v < 0.6) * 0.75)
        put(TREAD, T.mix(c, look["tyre"] * 1.5, np.clip((0.45 - half) * 6, 0, 1) * (v < 0.6) * 0.35))
    if getattr(g, "shield", None):
        for front in (True, False):
            shield_paint(name, g, front, look, coat, pixels, put, rng, free)
    return np.clip(sheet, 0, 255)


def wheel_face(name, box, look, coat, pixels):
    """The side of a wheel, all round its middle."""
    pale, deep, rim = look["pale"], look["deep"], look["rim"]
    X, Y = pixels(box)
    size = box[2] / 2 - 1.5
    dx, dy = (X - box[2] / 2) / size, (Y - box[3] / 2) / size
    r, a = np.hypot(dx, dy), np.arctan2(dy, dx)
    c = coat(X.shape, rim)
    if name == "artillery":
        c = T.mix(c, deep, np.clip((r - 0.76) * 8, 0, 1) * np.clip((0.92 - r) * 12, 0, 1) * 0.75)
        c = T.mix(c, pale, T.line((r - 0.95) * size, 2.6, 2) * 0.75)
        c = T.mix(c, deep, T.line((r - 0.50) * size, 1.8, 2) * 0.5)
        # Six oval holes in the disc, and a ring of small bolts at its rim.
        away = ((a * 6 / math.tau + 0.2) % 1 - 0.5) * math.tau / 6 * 0.66
        hole = np.hypot(away / 1.7, r - 0.66) * size
        c = T.mix(c, pale, T.line(hole - 7.6, 1.0, 1.2) * 0.6)
        c = T.mix(c, np.array([26.0, 25, 20]), np.clip(7.2 - hole, 0, 1))
        bolt = np.hypot(((a * 16 / math.tau) % 1 - 0.5) * math.tau / 16 * 0.86, r - 0.86) * size
        c = T.mix(c, pale, T.line(bolt, 1.8, 0.9) * 0.7)
        c = T.mix(c, pale, T.line((r - 0.30) * size, 1.6, 1.5) * 0.6)
        return c * (1 - 0.14 * dy)[..., None]
    if name == "howitzer":
        wood, rubber = 0.555 / 0.675, 0.637 / 0.675
        c = T.mix(c, look["tyre"] * (0.9 + 0.2 * (r > 0.965))[..., None], np.clip((r - rubber) * size, 0, 1))
        c = T.mix(c, pale, T.line((r - rubber + 0.012) * size, 1.4, 1.2) * 0.7)
        c = T.mix(c, pale, T.line((r - wood - 0.012) * size, 1.0, 1.2) * 0.6)
        shoe = np.hypot(((a * 14 / math.tau) % 1 - 0.5) * math.tau / 14 * 0.875, (r - 0.875) * 1.3) * size
        c = T.mix(c, look["iron"], np.clip(9 - shoe, 0, 1) * (r < rubber) * 0.9)
        c = T.mix(c, pale, T.line(shoe, 1.6, 0.9) * 0.9)
        inner = 0.15 / 0.675
    else:
        inner = 0.19 / 0.73
        wood = 0.60 / 0.73
        c = T.mix(c, look["tyre"], np.clip((r - 0.958) * size, 0, 1))
        c = T.mix(c, look["tyre"] * 1.6, T.line((r - 0.985) * size, 1.1, 1.2) * 0.7)
        c = T.mix(c, deep, T.line((r - 0.95) * size, 0.8, 1.2) * 0.6)
        c = T.mix(c, pale, T.line((r - wood - 0.012) * size, 1.1, 1.3) * 0.5)
        joint = ((a * 6 / math.tau) % 1 - 0.5) * math.tau / 6 * r * size  # six felloes, each on two spokes
        c = T.mix(c, deep * 0.7, T.line(joint, 0.9, 1.0) * (r > wood) * 0.85)
        bolt = np.hypot(((a * 12 / math.tau) % 1 - 0.5) * math.tau / 12 * 0.89, r - 0.89) * size
        c = T.mix(c, look["iron"], T.line(bolt, 3.0, 1.0) * 0.9)
        c = T.mix(c, look["iron"] * 1.5, T.line(bolt, 1.2, 0.9) * 0.8)
        c = T.mix(c, look["iron"], np.clip((inner * 0.92 - r) * size, 0, 1) * 0.0)
    c = T.mix(c, deep, T.line((r - inner) * size, 1.4, 1.6) * 0.6)
    return T.mix(c, pale, T.line((r - inner * 0.8) * size, 1.3, 1.4) * 0.5)


def shield_paint(name, g, front, look, coat, pixels, put, rng, free):
    """One side of a shield, its shadows taken from the whole gun."""
    tone, pale, deep, dirt = (look[k] for k in ("tone", "pale", "deep", "dirt"))
    place, loops, (x0, x1, z0, z1), boxes, seams = g.shield
    box = boxes[0 if front else 1]
    X, Y = pixels(box)
    x, z = x0 + (X - 1) / (box[2] - 2) * (x1 - x0), z0 + (box[3] - 1 - Y) / (box[3] - 2) * (z1 - z0)
    k = box[2] / (x1 - x0)
    # The front faces away from the sun in the usual view, so it is painted lighter.
    c = coat(X.shape, np.minimum(tone * ([1.36, 1.31, 1.22] if front else 0.95), 235))
    far, fold = np.full(X.shape, 1e9), np.full(X.shape, 1e9)
    for loop in loops:
        for (ax, az), (bx, bz) in zip(loop, np.roll(loop, -1, 0)):
            key = tuple(sorted(((round(ax, 4), round(az, 4)), (round(bx, 4), round(bz, 4)))))
            t = np.clip(((x - ax) * (bx - ax) + (z - az) * (bz - az)) / ((bx - ax) ** 2 + (bz - az) ** 2), 0, 1)
            d = np.hypot(x - ax - t * (bx - ax), z - az - t * (bz - az)) * k
            if key not in seams:
                far = np.minimum(far, d)
            elif name == "artillery" and az == bz:  # the hinges, where the plate bends
                fold = np.minimum(fold, d)
    c = T.mix(c, deep, T.line(fold - 1, 1.0, 1.2) * 0.8)
    c = T.mix(c, pale, T.line(fold - 3.2, 0.8, 1.2) * 0.45)
    if name == "artillery":
        spots = [(a, b) for a in (0.24, 0.34, 0.44, 0.54, 0.64, 0.74, 0.84) for b in (1.25, 1.33)] + [(a, 1.49) for a in (0.3, 0.55, 0.8)]
        spots += [(0.56, q) for q in (0.74, 0.84, 0.97, 1.07, 1.17)] + [(0.24, q) for q in (0.88, 0.98, 1.08, 1.18)] + [(a, 0.955) for a in (0.33, 0.45)]
    else:
        spots = [(0.68, q) for q in np.arange(0.46, 1.86, 0.10)] + [(q, 1.85) for q in np.arange(0.08, 0.68, 0.10)] + [(q, 0.44) for q in np.arange(0.06, 0.66, 0.10)]
        spots += [(0.29, q) for q in np.arange(0.86, 1.72, 0.10)] + [(0.48, q) for q in (0.62, 0.78, 1.10, 1.22, 1.56, 1.70)]
        d = T.rect(np.abs(x), z, 0.48, 1.42, 0.10, 0.07) * k  # the sight's port, and its flap
        c = T.seam(c, d, 0.9, 0.9, 0.7)
        c = T.mix(c, np.array([28.0, 27, 24]), np.clip(-T.rect(x, z, 0.48, 1.42, 0.05, 0.035) * k, 0, 1))
        c = T.seam(c, (z - 1.0) * k + 99 * (np.abs(x) < 0.25), 0.8, 0.75, 0.5)
    spots = [(1 + (s * a - x0) / (x1 - x0) * (box[2] - 2), box[3] - 1 - (b - z0) / (z1 - z0) * (box[3] - 2)) for s in (-1, 1) for a, b in spots]
    c = rivets(c, box, pale, deep, spots, 2.3)
    c = T.mix(c, deep, np.clip(1 - np.abs(far - 6) / 3.5, 0, 1) * 0.25)
    c = T.mix(c, pale, np.clip(1 - (far - 1.0) / 2.0, 0, 1) * 0.9 * (0.6 + 0.5 * T.noise(X.shape, 8, rng)))
    c = T.mix(c, dirt, np.clip((z0 + (z1 - z0) * 0.35 - z) / (z1 - z0) * 2.4, 0, 1) * T.noise(X.shape, 12, rng) * 0.55)
    at = g.placed(place(np.column_stack([x.ravel(), z.ravel()]), 0 if front else 1)).reshape(*X.shape, 3)
    # The sheet is finer than the shade needs to be.
    rows, cols = (np.unique(np.r_[np.arange(0, n, 3), n - 1]) for n in X.shape)
    small = at[np.ix_(rows, cols)]
    way = np.cross(np.gradient(small, axis=1), np.gradient(small, axis=0))
    way /= np.linalg.norm(way, axis=-1, keepdims=True)
    way *= np.sign(way[..., 1:2]) * (1 if front else -1)
    shade = free(small, way)
    shade = np.stack([np.interp(np.arange(X.shape[1]), cols, row) for row in shade])
    shade = np.stack([np.interp(np.arange(X.shape[0]), rows, col) for col in shade.T], 1)
    put(box, c * (0.60 + 0.40 * np.clip(shade * 1.8, 0, 1))[..., None])


def rivets(c, box, pale, deep, spots, r):
    X, Y = np.meshgrid(np.arange(box[2]) + 0.5, np.arange(box[3]) + 0.5)
    for a, b in spots:
        c = T.mix(c, deep * 0.8, T.line(np.hypot(X - a - 0.8, Y - b - 1.1), r, 1.1) * 0.75)
        c = T.mix(c, pale, T.line(np.hypot(X - a, Y - b), r - 0.8, 1.0) * 0.9)
    return c


# ---------------------------------------------------------------- how the towed guns move

def about_x(degrees, at):
    """A turn about a line across the gun: a positive one lifts what is ahead of it."""
    turn = T.turned(0, degrees)
    at = np.asarray(at, float)
    return np.column_stack([turn, at - turn @ at])


def shift(v):
    return np.column_stack([np.eye(3), np.asarray(v, float)])


def after(a, b):
    """First `b`, then `a`."""
    return np.column_stack([a[:, :3] @ b[:, :3], a[:, :3] @ b[:, 3] + a[:, 3]])


ease = (lambda t: (lambda t: t * t * (3 - 2 * t))(min(max(t, 0.0), 1.0)))
MARCH, STRIKE, FALL = 24, 60, 45  # rows of each clip
HIT = 0.35
# How far the barrel runs back, in metres (both tables give it), then how far the piece jumps at its wheels, in degrees about its spades:
# only a trace, because the renderer rocks whatever fires.
KICK = {"howitzer": (1.30, 0.2), "artillery": (1.07, 0.25)}


def recoil(t):
    """How far back the barrel is, from 0 to 1, `t` counted from the shot as a share of the clip. It is thrown back in a tenth of
    a second, checked at the end by the oil, and pushed home five times slower."""
    if t <= 0:
        return 0.0
    if t < 0.10:
        return 1 - (1 - t / 0.10) ** 2.4
    return 1 - ease((t - 0.13) / 0.50) ** 0.9


def travelling(g, axle, trunnion, t):
    """The spades ride clear of the ground, the locked tube nearly level. The board blends this into battery at either end."""
    angle = 8 if g.name == "artillery" else 9
    bump = 0.9 * math.sin(2 * t) + 0.45 * math.sin(3 * t)
    body = about_x(-angle + bump, axle)
    cradle = after(body, about_x(angle + 1 - PARTS[g.name]["elevation"], trunnion))
    barrel = cradle
    if g.name == "howitzer":
        # The Schneider travels with the sleigh drawn back on the cradle.
        barrel = after(cradle, shift(-g.turn[:, 2] * 1.18 * PLACED[g.name][0]))
    return body, cradle, barrel


def packed(g, body, road):
    """The M2A1's trails turn at their pins, bringing the two spades side by side. The drawbar swings out from the right trail."""
    if g.name != "artillery":
        return []
    if not road:
        return [body, body, body]
    trails = []
    for side in (-1, 1):
        turn = T.turned(2, -side * 31.7)
        pin = g.placed(TRAIL_PIN * [side, 1, 1])
        trails.append(after(body, np.column_stack([turn, pin - turn @ pin])))
    # The drawbar hinge runs across the folded trail.
    turn = T.turned(2, 30)
    lift = turn.T @ T.turned(0, 159) @ turn
    pin = g.placed(g.drawbar)
    return [*trails, after(trails[0], np.column_stack([lift, pin - lift @ pin]))]


def movements(name, g):
    """Every row: the stone, the carriage, the cradle, the barrel, the two wheels."""
    k, (back, jump) = PLACED[name][0], KICK[name]
    trunnion, along = g.placed(g.trunnion), g.turn[:, 2]
    axle = g.placed((0, 0, g.sizes["wheel"][:, 2].max() / 2))
    r, spade = axle[2] - STONE, g.placed((0, g.extent("trail", "y")[0] * 0.92, 0))
    still = np.eye(3, 4)
    rows = [np.tile(still, (1 + len(g.on), 1, 1))]
    for i in range(MARCH):
        body, cradle, barrel = travelling(g, axle, trunnion, math.tau * i / MARCH)
        rows.append(np.stack([still, body, cradle, barrel, still, still, *packed(g, body, True)]))
    for i in range(STRIKE):
        t = i / (STRIKE - 1) - HIT
        # Before the shot the layer lifts the barrel a little and brings it back on the mark.
        lay = 1.6 * ease((t + 0.33) / 0.12) * (1 - ease((t + 0.17) / 0.10))
        # The shot stirs the wheels, and the piece settles once more on its spades.
        hop = jump * (math.sin(math.pi * min(t / 0.13, 1)) + 0.28 * math.sin(math.pi * min(max((t - 0.13) / 0.10, 0), 1))) if t > 0 else 0
        body = about_x(hop, spade)
        cradle = after(body, about_x(lay - 0.5 * hop, trunnion))
        rows.append(np.stack([still, body, cradle, after(cradle, shift(-along * recoil(t) * back * k)), body, body, *packed(g, body, False)]))
    if name == "artillery":
        # The uphill trail swings down at its pin until the lower edge of the spade bears on the stone.
        pin = g.placed(TRAIL_PIN)
        trail = np.concatenate(g.on[LEFT_TRAIL].p).reshape(-1, 3)
        blade = g.placed(trail[trail[:, 2] < 0.01])
    for row in buckled(name, k, axle, r, spade, trunnion):
        body = row[CARRIAGE]
        trails = packed(g, body, False)
        if trails:
            pivot = body[:, :3] @ pin + body[:, 3]
            ends = blade @ body[:, :3].T + body[:, 3] - pivot
            reach = np.hypot(ends[:, 1], ends[:, 2])
            angle = np.arcsin(ends[:, 2] / reach) + np.arcsin((pivot[2] - STONE) / reach)
            trails[1] = after(about_x(math.degrees(angle.min()), pivot), body)
        rows.append(np.stack([*row, *trails]))
    return np.round(np.stack(rows), 5).astype("<f4")


# How far right of its middle a lost gun's tail bears, in metres.
BEARS = {"howitzer": 0.30, "artillery": 2.08, "gun": 0.30}


def tipped(axis, degrees):
    """A turn about any line."""
    x, y, z = axis
    m = np.array([[0, -z, y], [z, 0, -x], [-y, x, 0]])
    a = math.radians(degrees)
    return np.eye(3) + math.sin(a) * m + (1 - math.cos(a)) * m @ m


def buckled(name, k, axle, r, spade, trunnion):
    """The right wheel buckles at its hub. The carriage follows it down, bearing on the opposite tyre and the tail."""
    still, out = np.eye(3, 4), []
    track = (0.89 if name == "artillery" else 0.762) * k
    hub = axle - [track, 0, 0]
    foot = np.array([track, axle[1], STONE])
    tail = np.array([-BEARS[name] * k, spade[1], STONE])
    line = (foot - tail) / np.linalg.norm(foot - tail)
    # Distance from the bent axle end to the line about which the carriage rolls.
    arm = 2 * track * line[1]
    drop = PARTS[name]["elevation"] + 5
    for i in range(FALL):
        t = i / (FALL - 1)
        up = 3.2 * math.sin(math.pi * min(t / 0.30, 1))
        down = ease((t - 0.08) / 0.36) - 0.07 * math.sin(math.pi * min(max((t - 0.44) / 0.16, 0), 1))
        lean = math.radians(65 * down)
        # Allow for the width of the tyre when the wheel is on its side.
        height = r * math.cos(lean) + k * (0.10 if name == "artillery" else 0.078) * math.sin(lean)
        angle = math.asin(max(0, r - height) / arm)
        roll = tipped(line, -math.degrees(angle))
        # The blast drives the axle back from the edge. Allow for the width of the supporting wheel as the axle tips.
        back = [0, -0.21 * k * ease(t / 0.28), 0]
        body = after(np.column_stack([roll, foot - roll @ foot + back]), about_x(up + 0.36 * down, spade))
        bend = T.turned(1, -math.degrees(lean - angle * line[1]))
        wheel = after(body, np.column_stack([bend, hub - bend @ hub]))
        fall = ease((t - 0.12) / 0.36) - 0.06 * math.sin(math.pi * min(max((t - 0.48) / 0.16, 0), 1))
        cradle = after(body, about_x(-drop * fall, trunnion))
        out.append(np.stack([still, body, cradle, cradle, body, wheel]))
    return out


def lost(name, g, k, axle, r, spade, trunnion, along):
    """The end of a gun: it is thrown up at the front, its right wheel comes off and rolls away to fall flat, the axle drops on the
    stone at that side, and the barrel sinks to its stop."""
    still, out = np.eye(3, 4), []
    x = g.sizes["wheel"][:, 0].max() * k
    hub = np.array([-(g.sizes["wheel"][:, 0].max() - 0.06) * k, axle[1], axle[2]])
    # The axle's end comes down to a hand's breadth over the stone. The carriage tips about a line from its left wheel's foot to where
    # its tail still bears (`BEARS`), so that the tail doesn't sink.
    foot = np.array([x * 0.93, axle[1], STONE])
    line = np.array([-BEARS[name] * k, spade[1], STONE]) - foot
    line /= np.linalg.norm(line)
    end = np.array([-x * 0.93, axle[1], STONE]) - foot
    tilt = math.degrees(math.asin((r - 0.13 * k) / np.linalg.norm(end - line * (end @ line))))
    if np.cross(line, end)[2] > 0:
        line = -line
    sink = g.extent("tube", "along")[1]
    drop = PARTS[name]["elevation"] + {"howitzer": 7, "artillery": 9, "gun": 6}[name]
    for i in range(FALL):
        t = i / (FALL - 1)
        up = 3.2 * math.sin(math.pi * min(t / 0.34, 1)) if t < 0.34 else 0
        down = ease((t - 0.16) / 0.30) + 0.10 * math.sin(math.pi * min(max((t - 0.46) / 0.16, 0), 1)) * -1
        roll = tipped(line, tilt * down)
        body = after(np.column_stack([roll, foot - roll @ foot]), about_x(up, spade))
        fall = ease((t - 0.20) / 0.36) ** 1.3 - 0.07 * math.sin(math.pi * min(max((t - 0.56) / 0.18, 0), 1))
        cradle = after(body, about_x(-drop * fall, trunnion))
        slide = 0.30 * k * ease((t - 0.10) / 0.4)
        # The wheel rolls off the stone, leaning more and more, and lies down flat on the grass.
        go = 1 - (1 - min(max((t - 0.08) / 0.72, 0), 1)) ** 2
        lean = 90 * ease((t - 0.30) / 0.55) ** 1.4
        away = np.array([-0.45 * k * go, 0.98 * k * go, -(STONE - 0.25) * ease((t - 0.16) / 0.26) ** 1.5])
        spin = about_x(-math.degrees(0.98 * k * go / r), axle)
        half = 0.06 * k
        tip = T.turned(1, -lean)
        edge = np.array([hub[0], axle[1], STONE])
        lying = np.column_stack([tip, edge - tip @ edge])
        lifted = np.array([0, 0, half * math.sin(math.radians(lean))])
        wheel = after(shift(away + lifted), after(lying, spin))
        out.append(np.stack([still, body, cradle, after(cradle, shift(-along * slide)), body, wheel]))
    return out


# ---------------------------------------------------------------- the packs

def source(name, file):
    return subprocess.check_output(["git", "show", f"{SOURCE}:assets/tabletop/unit-{name}/{file}"], cwd=ROOT)


def stone(listed, name, k):
    """The stone of a level of the old pack, its paint moved to where this sheet has it."""
    level = listed["models"][name]["levels"][k]
    (a, n), (b, m) = level["corners"], level["indices"]
    v = np.frombuffer(source(name, "mesh.v"), T.CORNER)[a:a + n]
    own = np.frombuffer(source(name, "skin.v"), "u1").reshape(-1, 8)[a:a + n, 0] == 0
    f = np.frombuffer(source(name, "mesh.i"), "<u2")[b:b + m].reshape(-1, 3)
    f = f[own[f].all(1)]
    return v[own].copy(), (np.cumsum(own) - 1)[f]


def level(base, order, g, size=SHEET, at=(0, 0)):
    """The corners, faces and bones of one copy. `size` is the whole sheet's, and `at` where the gun's part of it starts."""
    p, uv, n, gloss, bone = g.whole()
    solid = np.concatenate([p, base["p"][order[:, ::-1]].astype(float)])
    shade = T.openness(solid, p.reshape(-1, 3), n.reshape(-1, 3))
    base["n"][:, 3] = np.round(np.clip(T.openness(solid, base["p"].astype(float), base["n"][:, :3] / 127.0), 0, 1) * 127)
    c = np.zeros(len(p) * 3, T.CORNER)
    c["p"] = np.round(p.reshape(-1, 3), 3)
    c["n"][:, :3] = np.round(n.reshape(-1, 3) * 127)
    c["n"][:, 3] = np.round(np.clip(shade * 0.88 + 0.12, 0, 1) * 31) * 4
    c["uv"] = np.round((uv.reshape(-1, 2) + at) / size * 65535)
    c["x"][:, 1] = np.repeat(gloss, 3)
    raw = np.empty(len(c), [("c", "V24"), ("b", "u1")])
    raw["c"], raw["b"] = c.view("V24").reshape(-1), np.repeat(bone, 3)
    _, first, back = np.unique(raw.view("V25").reshape(-1), return_index=True, return_inverse=True)
    back = back.reshape(-1)
    rank = np.empty(len(first), int)
    rank[np.argsort(first, kind="stable")] = np.arange(len(first))
    first = np.sort(first)
    tris = rank[back].reshape(-1, 3)[:, ::-1]
    tris = tris[(tris[:, 0] != tris[:, 1]) & (tris[:, 1] != tris[:, 2]) & (tris[:, 0] != tris[:, 2])] + len(base)
    hold = np.zeros(len(base) + len(first), T.HOLD)
    hold["b"][len(base):, 0] = raw["b"][first]
    hold["s"][:, 0] = 255
    return np.concatenate([base, c[first]]), np.concatenate([order, tris]).astype("<u2"), hold


def check_road(name, parts, poses):
    """Measure the rolling pieces in both finished meshes. Leave out only the stone."""
    k, ahead = PLACED[name]
    for v, _, hold in parts:
        bone = hold["b"][:, 0]
        on = bone != 0
        p = v["p"][on].astype(float)
        for row in poses[1:MARCH + 1]:
            m = row[bone[on]]
            q = (np.einsum("ijk,ik->ij", m[:, :, :3], p) + m[:, :, 3] - [0, ahead, STONE]) / k
            # A trail dragging on the ground, or a tube still laid for a shot, is not a travelling position.
            trail = np.isin(bone[on], [RIGHT_TRAIL, LEFT_TRAIL]) if name == "artillery" else bone[on] == CARRIAGE
            assert q[trail, 2].min() > 0.15
            if name == "artillery":
                size = np.array([np.ptp(q[:, 1]), np.ptp(q[:, 0]), q[:, 2].max()])
                assert np.all(np.abs(size / PARTS[name]["travel"] - 1) <= 0.05), size
            else:
                assert q[bone[on] == BARREL, 1].max() < 0.9


def towed(name):
    listed = json.loads(source(name, "manifest.json"))
    make = {"artillery": artillery, "howitzer": howitzer}[name]
    near, far = make(1), make(0)
    near.measure()
    whole = near.whole()[0]

    def free(place, way):
        return T.openness(whole, place.reshape(-1, 3), way.reshape(-1, 3), 40).reshape(place.shape[:2])

    old = Image.open(BytesIO(source(name, "paint.webp"))).convert("RGB")
    sheet = BytesIO()
    picture = paint(name, np.asarray(old, float)[:256, 512:], near, free)
    Image.fromarray((picture + 0.5).astype("u1")).save(sheet, "WEBP", quality=QUALITY[name], method=6)
    parts = []
    for k, g in enumerate((near, far)):
        base, order = stone(listed, name, k)
        base["uv"] = np.round((base["uv"] / 65535 * (768, 512) + (256, 0)) / SHEET * 65535)
        parts.append(level(base, order, g))
    listed["bones"] = 1 + len(near.on)
    listed["paint"]["size"] = list(SHEET)
    x = near.sizes["hubs" if name == "artillery" else "wheels"][:, 0].max() * PLACED[name][0] * 0.9
    y, z = near.placed((0, 0, near.sizes["wheel"][:, 2].max() / 2))[1:]
    r = z - STONE
    listed["gait"] = {"cycles": 1, "wheels": [{"bone": b, "axle": np.round([s * x, y, z], 3).tolist(), "radius": round(r, 3)}
                                              for b, s in ((LEFT, 1), (RIGHT, -1))]}
    listed["clips"] = {
        "march": {"count": MARCH, "first": 1, "loop": True, "seconds": 0.8, "stride": round(math.tau * r, 3)},
        "strike": {"count": STRIKE, "first": 1 + MARCH, "hit": HIT, "seconds": 1.0},
        "fall": {"count": FALL, "first": 1 + MARCH + STRIKE, "seconds": 0.7}}
    poses = movements(name, near)
    check_road(name, parts, poses)
    return parts, sheet.getvalue(), poses, listed


def build(name):
    parts, sheet, poses, listed = __import__("gunner").cannon() if name == "gun" else towed(name)
    p = np.concatenate([q[0]["p"] for q in parts])
    levels = [{"corners": [sum(len(q[0]) for q in parts[:k]), len(v)], "indices": [sum(q[1].size for q in parts[:k]), int(i.size)]}
              for k, (v, i, _) in enumerate(parts)]
    files = {"mesh.i": b"".join(q[1].tobytes() for q in parts), "mesh.v": b"".join(q[0].tobytes() for q in parts), "paint.webp": sheet,
             "poses.f32": poses.tobytes(), "skin.v": b"".join(q[2].tobytes() for q in parts)}
    listed["poses"] = len(poses)
    listed["models"][name] = {"high": round(float(p[:, 2].max()), 3), "levels": levels, "radius": round(float(np.hypot(p[:, 0], p[:, 1]).max()), 3)}
    listed["paint"]["quality"] = QUALITY[name]
    listed["sha256"] = {f: hashlib.sha256(b).hexdigest() for f, b in files.items()}
    files["manifest.json"] = (json.dumps(listed, sort_keys=True) + "\n").encode()
    return files, listed


def main():
    ask = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ask.add_argument("names", nargs="*", default=[], help="artillery, howitzer, gun")
    ask.add_argument("--check", action="store_true")
    ask.add_argument("--out", type=Path, default=ROOT / "assets/tabletop")
    ask = ask.parse_args()
    wrong = []
    for name in ask.names or ["artillery", "howitzer", "gun"]:
        files, listed = build(name)
        size = sum(map(len, files.values()))
        levels = listed["models"][name]["levels"]
        print(name, "triangles", [k["indices"][1] // 3 for k in levels], "corners", [k["corners"][1] for k in levels], "bytes", size,
              "high", listed["models"][name]["high"], "radius", listed["models"][name]["radius"])
        assert size <= LIMIT[name], f"{size} bytes is over the limit of {LIMIT[name]}"
        for file, b in files.items():
            at = ask.out / f"unit-{name}" / file
            if ask.check:
                wrong += [str(at)] if at.read_bytes() != b else []
            else:
                at.parent.mkdir(parents=True, exist_ok=True)
                at.write_bytes(b)
    if wrong:
        raise SystemExit("These differ from the packs: " + ", ".join(wrong))


if __name__ == "__main__":
    main()
