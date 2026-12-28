#!/usr/bin/env python3
"""Build the 3D map's guns: `assets/tabletop/unit-{artillery,howitzer,gun}/`. The `gun` is the Field Cannon.

    python3 tools/art/tabletop/units/guns.py [artillery] [howitzer] [gun]    write the packs (all without a name)
    ... --check     rebuild in memory and compare with what is checked in
    ... --out DIR   write to DIR/unit-<name>/ instead

Needs NumPy and Pillow. The Artillery and Howitzer take the stone and the movements from the packs in Git at SOURCE; every other
shape and colour is a number in this file. Shapes, shade and paint marks use the Tank's tools (`../tank/build.py`). The Field Cannon
is the pack in Git with new colours, the crewman's chin lifted and hidden faces left out (`cannon`); it keeps its own bones.

Map units: x to the gun's left, y ahead, z up. Bones: 0 the stone, 1 the carriage, 2 the wheels, 3 the barrel, which slides back
in a strike. Heights count from the ground; the stone's top is at STONE.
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
from PIL import Image, ImageDraw, ImageFilter

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path.insert(0, str(HERE.parent / "tank"))
spec = importlib.util.spec_from_file_location("tank_build", HERE.parent / "tank/build.py")
T = importlib.util.module_from_spec(spec)
spec.loader.exec_module(T)

SOURCE = "7450f6e19"
STONE = 2.772
SHEET = (768, 512)
QUALITY = {"artillery": 92, "howitzer": 92, "gun": 88}
LIMIT = {"artillery": 640_000, "howitzer": 520_000, "gun": 1_800_000}

# Where each picture lies on the sheet: left, top, width, height. The stone's own part is 512..768 by 0..256.
FRONT, BACK = (4, 4, 252, 176), (4, 184, 252, 176)
FACE = (264, 4, 160, 160)
TREAD = (432, 4, 72, 156)
SQUARE, LONG, BAR, IRON = (264, 172, 100, 100), (264, 280, 240, 44), (264, 328, 240, 20), (264, 352, 240, 20)
TUBE, ROD = (372, 172, 132, 100), (264, 376, 240, 28)
SPOKE, TYRE = (4, 364, 250, 24), (4, 392, 250, 24)
DARK, NUT = (264, 408, 24, 24), (292, 408, 24, 24)


# ---------------------------------------------------------------- shapes

def framed(p, box, long=0):
    """A flat side of four corners, laid whole on its picture, so that the picture's worn border runs round it."""
    x, y, w, h = box
    at = np.array([(x + 1, y + h - 1), (x + w - 1, y + h - 1), (x + w - 1, y + 1), (x + 1, y + 1)], float)
    a, b = np.linalg.norm(p[1] - p[0]), np.linalg.norm(p[2] - p[1])
    if b > a:  # the long side of the picture goes along the long side of the face
        at = np.roll(at, 1, 0)
    q = np.roll(p, 0, 0)
    up = q[:, 2]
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
    v = [at + m @ [sx * w / 2, 0, sz * h / 2] for at, w, h in ((a, wide, high), (b, w1, h1))
         for sx, sz in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
    v = np.array(v)
    s, mid = T.Solid(), v.mean(0)
    run = np.linalg.norm(b - a)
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


def ears(q):
    """Triangles that fill a simple counter-clockwise outline."""
    left, out = list(range(len(q))), []

    def turn(a, b, c):
        (ax, ay), (bx, by), (cx, cy) = q[a], q[b], q[c]
        return (bx - ax) * (cy - by) - (by - ay) * (cx - bx)

    while len(left) > 3:
        for k, b in enumerate(left):
            a, c = left[k - 1], left[(k + 1) % len(left)]
            if turn(a, b, c) > 1e-9 and not any(min(turn(a, b, d), turn(b, c, d), turn(c, a, d)) >= 0
                                               for d in left if d not in (a, b, c)):
                out.append((a, b, c))
                left.pop(k)
                break
        else:
            raise ValueError("the outline crosses itself")
    return out + [tuple(left)]


def cut(loop, place, front, back, shut=(), rim=BAR):
    """A plate cut to an outline of (across, up). `place(points, share)` puts it in space, share 0 its front and 1 its back;
    `front` and `back` place it on the sheet. `shut` lists sides that join another plate."""
    q = np.asarray(loop, float)
    if (np.roll(q, -1, 0)[:, 1] * q[:, 0] - np.roll(q, -1, 0)[:, 0] * q[:, 1]).sum() < 0:
        q = q[::-1]
    f, s = np.array(ears(q)), T.Solid()
    a, b = place(q, 0), place(q, 1)
    out = np.cross(a[f[0][1]] - a[f[0][0]], a[f[0][2]] - a[f[0][0]]) @ (a - b).mean(0) > 0
    s.mesh(a, f if out else f[:, ::-1], front(q), 20)
    if back is not None:
        s.mesh(b, f[:, ::-1] if out else f, back(q), 20)
    for i in range(len(q)):
        j = (i + 1) % len(q)
        if any(abs(q[i][0] - x) < 1e-6 and abs(q[j][0] - x) < 1e-6 for x in shut):
            continue
        p = np.array([a[i], b[i], b[j], a[j]] if out else [a[j], b[j], b[i], a[i]])
        s.mesh(p, [(0, 1, 2), (0, 2, 3)], framed(p, rim), 20)
    return s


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


def face(r):
    return T.disc(FACE, r)


class Gun:
    """Parts by the bone they hang on."""

    def __init__(self):
        self.on = {1: T.Solid(), 2: T.Solid(), 3: T.Solid()}

    def add(self, s, bone=1, turn=np.eye(3), at=(0, 0, 0), both=False):
        self.on[bone].take(s, turn, at)
        if both:
            m = T.Solid()
            m.take(s, turn, at)
            self.on[bone].take(m, mirror=True)


def aimed(degrees, trunnion):
    """The way the barrel points: a lathe's turn, and a function from (across, above, along) to a place."""
    c, s = math.cos(math.radians(degrees)), math.sin(math.radians(degrees))
    turn = np.array([[0, 1, 0], [-s, 0, c], [c, 0, s]])
    return turn, lambda x, up, along: np.asarray(trunnion, float) + turn @ [up, x, along]


def bore(g, turn, to, s, r, fine):
    """The mouth of the barrel: a bright lip, and the dark inside it."""
    n = 16 if fine else 10
    g.add(T.lathe([(r, 0), (r * 0.94, -1.1), (0, -1.1)], n, uv=spot(DARK), crease=30, gloss=0), 3, turn, to(0, 0, s))


def wheel_rings(g, rings, sides, x, axle, uv, crease=50, gloss=45, turn=0.0):
    g.add(T.lathe(rings, sides, uv=uv, crease=crease, gloss=gloss, turn=turn), 2, T.OUT, (x, *axle), both=True)


# ---------------------------------------------------------------- the Artillery

def artillery(fine):
    g = Gun()
    r, half, x = 5.5, 1.65, 7.3
    axle = (4.8, STONE + r)
    # ---- tyres: a rounded casing with blocks of tread across both shoulders
    sides = 24
    body = r - 0.28 if fine else r
    prof = [(3.15, half - 0.3), (3.9, half), (4.8, half - 0.05), (body, half - 0.5), (body, 0.5 - half), (4.8, 0.05 - half), (3.9, -half),
            (3.15, 0.3 - half)]
    if not fine:
        prof = [prof[0], prof[2], prof[3], prof[4], prof[5], prof[7]]
    run = np.concatenate([[0], np.cumsum(np.hypot(*np.diff(np.array(prof), axis=0).T))])
    a = np.arange(sides) * math.tau / sides
    # The far copy has no blocks: every other corner of its tread stands lower instead.
    low = [0.34 * (i % 2) * (not fine) for i in range(sides)]
    v = np.array([[(p - k * (p == body)) * math.cos(t), (p - k * (p == body)) * math.sin(t), h] for p, h in prof for t, k in zip(a, low)])
    uv = np.array([[TREAD[0] + 2 + (i % 2) * (TREAD[2] - 4), TREAD[1] + 2 + k / run[-1] * (TREAD[3] - 4)] for k in run for i in range(sides)])
    s = T.Solid()
    s.mesh(v, T.grid(len(prof), sides, True)[:, ::-1], uv, 60, 25)
    if fine:
        lugs = 16
        for k in range(lugs * 2):
            side, mid = 1 if k % 2 else -1, k * math.tau / lugs / 2
            v = []
            for rad, h, w in ((r + 0.08, 0.12, 0.36), (r + 0.02, half - 0.42, 0.36), (4.62, half + 0.1, 0.3)):
                for e in (-1, 1):
                    t = mid + e * w * math.tau / lugs / 2
                    v += [[rad * math.cos(t), rad * math.sin(t), h * side], [(rad - 0.45) * math.cos(t), (rad - 0.45) * math.sin(t), h * side * 0.8]]
            v = np.array(v)
            f = [(0, 2, 6), (0, 6, 4), (4, 6, 10), (4, 10, 8), (0, 4, 5), (0, 5, 1), (4, 8, 5), (2, 7, 6), (2, 3, 7), (6, 7, 10), (0, 1, 3), (0, 3, 2)]
            f = np.array(f)
            c = v.mean(0) - [0.6 * math.cos(mid), 0.6 * math.sin(mid), 0]
            p = v[f]
            wrong = np.einsum("ij,ij->i", np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0]), p.mean(1) - c) < 0
            f[wrong] = f[wrong][:, ::-1]
            worn, foot = [TYRE[0] + 60, TYRE[1] + 6], [TYRE[0] + 60, TYRE[1] + 20]
            s.mesh(v, f, np.array([foot if i % 2 else worn for i in range(12)], float), 30, 25)
    g.add(s, 2, T.OUT, (x, *axle), both=True)
    # ---- the pressed wheel, its hub and its nuts
    n = 18 if fine else 12
    dish = [(3.3, half - 0.35), (3.1, half - 0.2), (2.85, half - 0.3), (2.6, 0.35), (1.55, 0.75), (1.3, 0.8), (1.15, 1.55), (0.7, 1.75), (0, 1.8)]
    if not fine:
        dish = [dish[k] for k in (0, 2, 3, 5, 6, 8)]
    wheel_rings(g, dish, n, x, axle, face(3.3), 45)
    back = T.lathe([(3.2, half - 0.3), (2.7, 0.5), (1.3, 0.6), (1.2, 1.5), (0, 1.55)], n if fine else 8, uv=face(3.3), crease=45)
    g.add(back, 2, T.OUT @ np.diag([1, -1, -1]), (x, *axle), both=True)
    for k in range(8 if fine else 0):
        t = k * math.tau / 8
        g.add(T.lathe([(0.3, 0), (0, 0.4)], 5, uv=spot(NUT), crease=80), 2, T.OUT,
              (x + 0.62, axle[0] + 1.95 * math.cos(t), axle[1] + 1.95 * math.sin(t)), both=True)

    # ---- the barrel and what it slides in
    trunnion = (0, 3.3, STONE + 11.4)
    turn, to = aimed(27, trunnion)
    n = 14 if fine else 10
    rings = [(1.2, -4), (1.14, 6), (1.02, 14.8), (1.28, 15.3), (1.3, 17.0), (1.18, 17.3), (0.78, 17.3)]
    g.add(tube(rings if fine else [rings[k] for k in (0, 2, 3, 4, 6)], n), 3, turn, trunnion)
    bore(g, turn, to, 17.32, 0.8, fine)
    g.add(beam(to(0, 0, -5.8), to(0, 0, -2.8), 2.9, 2.9, up=turn[:, 0]), 3)
    if fine:
        g.add(beam(to(-1.25, 0.4, -5.0), to(-3.0, 0.9, -5.6), 0.4, 0.4, pic=IRON, up=turn[:, 0]), 3)
        g.add(tube([(0.95, 0), (0.95, 0.45), (0, 0.45)], 10, ROD), 3, turn @ np.diag([1, -1, -1]), to(0, 0, -5.75))
    sleeve = [(1.2, -2.6), (1.62, -2.6), (1.62, -1.7), (1.48, -1.6), (1.48, 5.6), (1.66, 5.7), (1.66, 6.6), (1.1, 6.6)]
    g.add(tube(sleeve if fine else [sleeve[k] for k in (1, 6, 7)], n), 1, turn, trunnion)
    # Two recoil cylinders lie on the barrel, one hangs in the trough under it.
    can = [(0, -2.6), (1.2, -2.5), (1.2, -1.6), (1.08, -1.5), (1.08, 5.6), (1.24, 5.7), (1.24, 6.7), (0.6, 7.3), (0.5, 7.9), (0, 7.95)]
    can = can if fine else [can[k] for k in (0, 1, 4, 5, 6, 9)]
    for side in (-1, 1):
        g.add(tube(can, 11 if fine else 8), 1, turn, to(1.3 * side, 2.2, 0))
    g.add(beam(to(0, -1.95, -3.4), to(0, -1.75, 9.6), 2.7, 1.7, (2.3, 1.2), LONG, up=turn[:, 0]))
    if fine:
        g.add(beam(to(0, -1.05, 7.2), to(0, -1.0, 8.6), 2.6, 0.5, up=turn[:, 0]))
        g.add(tube([(0.62, 9.0), (0.62, 10.3), (0.4, 10.5), (0, 10.5)], 10, ROD), 1, turn, to(0, -1.8, 0))
        for along in (-1.9, 6.1):  # straps that tie the two cylinders to the sleeve
            g.add(beam(to(-1.9, 3.3, along), to(1.9, 3.3, along), 0.7, 0.35, pic=IRON, up=turn[:, 0]))

    # ---- the cheeks that carry it
    ty, tz = trunnion[1], trunnion[2]
    cheek = [(ty - 2.6, STONE + 5.6), (ty + 4.2, STONE + 5.6), (ty + 3.6, STONE + 7.4), (ty + 1.35, tz + 0.7), (ty + 0.6, tz + 1.35), (ty - 0.9, tz + 1.3), (ty - 1.6, tz + 0.3)]
    q = np.array(cheek)
    lo, hi = q.min(0), q.max(0)

    def on_square(p):
        return np.stack([SQUARE[0] + 2 + (p[:, 0] - lo[0]) / (hi[0] - lo[0]) * (SQUARE[2] - 4), SQUARE[1] + SQUARE[3] - 2 - (p[:, 1] - lo[1]) / (hi[1] - lo[1]) * (SQUARE[3] - 4)], -1)
    g.add(cut(cheek, lambda p, k: np.column_stack([np.full(len(p), 3.25 - 0.55 * k), p]), on_square, on_square), both=True)
    if fine:
        g.add(tube([(1.0, 0), (1.0, 0.35), (0.55, 0.4), (0.5, 0.75), (0, 0.8)], 10, ROD), 1, T.OUT, (3.2, ty, tz), both=True)
        # Balancing springs in their tubes, from the cheeks up to the trough.
        for side in (-1, 1):
            a, b = np.array([side * 2.0, ty + 4.0, STONE + 6.6]), to(side * 1.35, -1.9, 7.0)
            d = (b - a) / np.linalg.norm(b - a)
            m = basis(d, (1, 0, 0))
            g.add(tube([(0.55, 0), (0.55, np.linalg.norm(b - a))], 7, ROD), 1, np.stack([m[:, 2], m[:, 0], m[:, 1]], 1), a)

    # ---- axle, saddle and lugs
    ay, az = axle
    g.add(beam((-5.9, ay, az), (5.9, ay, az), 1.5, 1.5, skip="ab"))
    g.add(beam((0, ty - 2.8, STONE + 5.0), (0, ty + 4.4, STONE + 5.0), 5.4, 1.7))
    for side in (-1, 1):
        g.add(beam((side * 4.5, ay - 1.5, az), (side * 4.5, ay + 1.9, az), 1.3, 2.5))
        if fine:
            g.add(tube([(0.5, 0), (0.5, 0.3), (0, 0.35)], 7, ROD), 1, T.AHEAD, (side * 4.5, ay + 1.9, az + 0.55))
            g.add(tube([(0.5, 0), (0.5, 0.3), (0, 0.35)], 7, ROD), 1, T.AHEAD, (side * 4.5, ay + 1.9, az - 0.55))
    if fine:
        g.add(beam((-3.9, ay + 1.5, az - 0.3), (3.9, ay + 1.5, az - 0.3), 0.7, 0.9, skip="ab"))

    # ---- the shield: one plate leaning back, its wings folded back over the tyres
    fold = 4.4

    def place(p, k):
        lean = np.array([0, 1, 0.24]) / math.hypot(1, 0.24)
        y = 2.9 - 0.24 * (p[:, 1] - 14) - 0.34 * np.maximum(np.abs(p[:, 0]) - fold, 0)
        return np.column_stack([p[:, 0], y, p[:, 1]]) - 0.42 * k * lean

    plate(g, place, [[(3.55, 9.0), (fold, 9.0), (fold, 21.6), (1.9, 21.6), (1.4, 20.6), (-1.4, 20.6), (-1.9, 21.6), (-fold, 21.6), (-fold, 9.0), (-3.55, 9.0),
                       (-3.55, 16.8), (-2.7, 18.1), (2.7, 18.1), (3.55, 16.8)]],
          [(fold, 9.0), (5.15, 9.0), (5.15, 13.2), (6.0, 14.35), (8.9, 14.35), (9.1, 15.0), (9.1, 19.4), (7.7, 21.6), (fold, 21.6)], fold)
    for side in (-1, 1):
        a = place(np.array([[side * 3.95, 16.4]]), 1)[0]
        g.add(beam(a, (side * 3.4, ay - 5.6, STONE + 5.4), 0.45, 0.45, pic=IRON, skip="ab"))

    # ---- split trails with their spades
    for side in (-1, 1):
        a, b = np.array([side * 2.9, ay - 2.2, STONE + 4.7]), np.array([side * 10.4, -11.6, STONE + 1.75])
        g.add(beam(a, b, 1.75, 2.3, (1.35, 1.45), LONG))
        d = (b - a) / np.linalg.norm(b - a)
        flat = np.array([d[0], d[1], 0]) / math.hypot(d[0], d[1])
        for k in (0.12, 0.5, 0.83) if fine else (0.83,):
            c = a + (b - a) * k
            g.add(beam(c - d * 0.32, c + d * 0.32, 2.1 - 0.4 * k, 2.62 - 0.85 * k, pic=BAR if fine else IRON))
        if fine:
            c = a + (b - a) * 0.66 + [0, 0, 1.15]
            across = np.cross(flat, [0, 0, 1])
            g.add(beam(c - d * 0.9, c + d * 0.9, 0.3, 0.3, pic=IRON))
            for e in (-0.8, 0.8):
                g.add(beam(c + d * e - [0, 0, 0.4], c + d * e, 0.28, 0.28, pic=IRON, up=d, skip="ab"))
            g.add(tube([(0, -1.15), (0.42, -1.15), (0.42, 1.15), (0, 1.15)], 7, ROD), 1, np.stack([[0, 0, 1], np.cross(across, [0, 0, 1]), across], 1), b + [0, 0, 0.2])
        foot = b + flat * 0.9
        g.add(beam([*(foot - flat * 1.7)[:2], STONE + 0.22], [*(foot + flat * 1.5)[:2], STONE + 0.22], 3.5, 0.44, (2.9, 0.44), LONG))
        g.add(beam([*(foot - flat * 0.4)[:2], STONE + 0.4], [*(foot - flat * 0.7)[:2], STONE + 2.9], 2.3, 2.0, (1.7, 0.9), up=flat, skip="a"))
    return g, axle, r, turn[:, 2], 3.4


def plate(g, place, middles, wing, fold):
    """The shield: its middle, then its wings, each the other's mirror."""
    def on(box):
        def at(p):
            return np.stack([box[0] + box[2] / 2 + p[:, 0] * box[2] / 18.6, box[1] + box[3] - (p[:, 1] - 8.4) * box[3] / 17.0], -1)
        return at
    joins = (fold, -fold) if wing else ()
    for m in middles:
        g.add(cut(m, place, on(FRONT), on(BACK), joins))
    if wing:
        for side in (-1, 1):
            g.add(cut([(side * x, z) for x, z in wing], place, on(FRONT), on(BACK), joins))
    g.shield, g.outline = place, (middles, wing)


# ---------------------------------------------------------------- the Howitzer

def howitzer(fine):
    g = Gun()
    r, x = 7.015, 9.15
    axle = (7.181, STONE + r)
    # ---- wheels: an iron tyre on a wooden rim, twelve tapered spokes, a banded hub
    n = 32 if fine else 24
    rim = [(5.75, 0.62), (6.75, 0.66), (7.0, 0.5), (7.0, -0.5), (6.75, -0.66), (5.75, -0.62), (5.75, 0.62)]
    if not fine:
        rim = [(5.75, 0.62), (7.0, 0.62), (7.0, -0.62), (5.75, -0.62), (5.75, 0.62)]
    s = T.Solid()
    a = np.arange(n) * math.tau / n + math.pi / n
    v = np.array([[p * math.cos(t), p * math.sin(t), h] for p, h in rim for t in a])
    f = T.grid(len(rim), n, True)[:, ::-1]
    ring = face(7.0)(v)
    k = f.min(1) // n
    tyre = k == (2 if fine else 1)
    hole = k == len(rim) - 2
    s.mesh(v, f[~tyre & ~hole], ring, 30, 40)
    for which, box in ((tyre, TYRE), (hole, SPOKE)):
        uv = np.array([[box[0] + 2 + (i % 2) * 90, box[1] + 3 + (h > 0) * (box[3] - 6)] for _, h in rim for i in range(n)])
        s.mesh(v, f[which], uv, 50, 60)
    g.add(s, 2, T.OUT, (x, *axle), both=True)
    for i in range(12):
        t = (i + 0.5) * math.tau / 12
        c, d = math.cos(t), math.sin(t)
        g.add(beam((x, axle[0] + 1.0 * c, axle[1] + 1.0 * d), (x, axle[0] + 5.9 * c, axle[1] + 5.9 * d), 0.95, 0.8, (0.66, 0.6), SPOKE, up=(1, 0, 0), skip="ab"),
              2, both=True)
    n = 14 if fine else 9
    hub = [(1.75, 0.35), (1.75, 0.7), (1.25, 0.8), (1.15, 1.35), (1.3, 1.4), (1.3, 1.7), (0.85, 1.75), (0.75, 2.15), (0, 2.2)]
    wheel_rings(g, hub if fine else [hub[k] for k in (0, 1, 5, 8)], n, x, axle, face(7.0), 40, 60)
    inner = T.lathe([(1.75, 0.35), (1.7, 0.7), (1.2, 0.8), (1.2, 1.5)] if fine else [(1.75, 0.35), (1.2, 1.3)], n, uv=face(7.0), crease=40)
    g.add(inner, 2, T.OUT @ np.diag([1, -1, -1]), (x, *axle), both=True)

    # ---- the great barrel
    trunnion = (0, 5.4, STONE + 11.2)
    turn, to = aimed(43, trunnion)
    n = 20 if fine else 14
    rings = [(2.45, -4), (2.45, 18.0), (2.5, 18.4), (2.72, 18.6), (2.75, 19.9), (2.6, 20.2), (1.85, 20.2)]
    g.add(tube(rings if fine else [rings[k] for k in (0, 1, 4, 6)], n), 3, turn, trunnion)
    bore(g, turn, to, 20.22, 1.9, fine)
    breech = [(0, -6.9), (2.0, -6.85), (2.2, -6.4), (3.05, -6.3), (3.05, -4.0), (2.45, -3.9)]
    g.add(tube(breech if fine else [breech[k] for k in (0, 3, 5)], n, ROD), 3, turn, trunnion)
    g.add(beam(to(0, 0, -7.9), to(0, 0, -6.4), 2.2, 2.6, pic=IRON if not fine else None, up=turn[:, 0]), 3)
    jacket = [(2.45, -3.4), (3.1, -3.4), (3.1, -2.4), (2.88, -2.2), (2.88, 7.0), (3.2, 7.2), (3.2, 8.2), (2.98, 8.4), (2.98, 9.0), (3.2, 9.2), (3.2, 10.2), (2.45, 10.4)]
    g.add(tube(jacket if fine else [jacket[k] for k in (1, 4, 5, 10, 11)], n), 1, turn, trunnion)
    # Its cradle, with a recoil cylinder and a rod along each side.
    g.add(beam(to(0, -3.9, -3.5), to(0, -3.7, 11.2), 4.3, 2.9, (3.9, 2.5), LONG, up=turn[:, 0]))
    if fine:
        g.add(beam(to(0, -3.7, 11.0), to(0, -3.7, 11.5), 4.4, 3.0, up=turn[:, 0]))
        for dx in (-1.4, 1.4):
            for dz in (-4.6, -2.8):
                g.add(T.lathe([(0.3, 0), (0.22, 0.22), (0, 0.25)], 5, uv=spot(NUT), crease=50), 1, turn, to(dx, dz, 11.5))
    can = [(0, -1.0), (0.95, -0.9), (1.05, -0.4), (1.05, 6.4), (1.2, 6.5), (1.2, 7.4), (0.9, 8.1), (0.4, 8.5), (0, 8.6)]
    rod = [(0.55, -1.0), (0.55, 0), (0.3, 0.1), (0.3, 8.0), (0.6, 8.1), (0.6, 9.2), (0, 9.3)]
    for side in (-1, 1):
        g.add(tube(can if fine else [can[k] for k in (0, 2, 5, 8)], 11 if fine else 6), 1, turn, to(side * (3.15 if fine else 2.85), -3.1, 1.5))
        if fine:
            g.add(tube(rod, 7, ROD), 1, turn, to(side * 3.35, -0.9, 1.0))

    # ---- cheeks, axle, the two bars across the front
    ty, tz = trunnion[1], trunnion[2]
    ay, az = axle
    cheek = [(ty - 3.6, STONE + 5.2), (ay + 3.0, STONE + 5.2), (ay + 3.0, STONE + 7.6), (ty + 1.5, tz + 0.9), (ty + 0.6, tz + 1.6), (ty - 0.8, tz + 1.5), (ty - 1.7, tz + 0.4), (ty - 3.6, STONE + 7.4)]
    q = np.array(cheek)
    lo, hi = q.min(0), q.max(0)

    def on_square(p):
        return np.stack([SQUARE[0] + 2 + (p[:, 0] - lo[0]) / (hi[0] - lo[0]) * (SQUARE[2] - 4), SQUARE[1] + SQUARE[3] - 2 - (p[:, 1] - lo[1]) / (hi[1] - lo[1]) * (SQUARE[3] - 4)], -1)
    g.add(cut(cheek, lambda p, k: np.column_stack([np.full(len(p), 5.05 - 0.6 * k), p]), on_square, on_square), both=True)
    if fine:
        g.add(tube([(1.15, 0), (1.15, 0.4), (0.65, 0.45), (0.6, 0.8), (0, 0.85)], 10, ROD), 1, T.OUT, (5.0, ty, tz), both=True)
    g.add(beam((-8.0, ay, az), (8.0, ay, az), 1.5, 1.5, skip="ab"))
    for z, wide in ((az - 1.6, 6.3), (az + 0.5, 6.9)):
        g.add(beam((-wide, ay + 3.2, z), (wide, ay + 3.2, z), 0.8, 1.0))
    for side in (-1, 1):
        g.add(beam((side * 6.2, ay - 1.0, az - 0.4), (side * 6.2, ay + 3.0, az - 0.4), 0.9, 2.6))
    if fine:
        # The laying wheel on the gun's right, where the painting has it.
        at = (-5.75, ty + 3.0, tz - 1.4)
        side = T.OUT @ np.diag([1, -1, -1])
        s = T.Solid()
        s.take(T.lathe([(1.25, 0), (1.6, 0.12), (1.6, 0.36), (1.25, 0.42), (1.25, 0)], 12, uv=round_(ROD, (0, 0.4)), crease=60))
        s.take(T.lathe([(0.4, -0.95), (0.4, 0.6), (0, 0.65)], 6, uv=spot(NUT), crease=50))
        for k in range(4):
            t = k * math.tau / 4 + 0.4
            s.take(beam((0, 0, 0.2), (1.35 * math.cos(t), 1.35 * math.sin(t), 0.2), 0.3, 0.24, pic=IRON, skip="ab"))
        g.add(s, 1, side, at)

    # ---- the shield
    def place(p, k):
        lean = np.array([0, 1, 0.3217]) / math.hypot(1, 0.3217)
        return np.column_stack([p[:, 0], 10.2 - 0.3217 * p[:, 1], p[:, 1]]) - 0.5 * k * lean
    wing = [(7.0, 10.2), (7.0, 16.4), (7.6, 18.0), (7.6, 24.8), (6.9, 25.6), (2.5, 25.6), (1.9, 23.6)]
    door = [(2.0, 19.2), (3.5, 17.4), (5.35, 15.6), (5.35, 10.2)]
    plate(g, place, [wing + [(-a, z) for a, z in wing[::-1]] + [(-a, z) for a, z in door[::-1]] + door], None, 0)
    for side in (-1, 1):
        a, b, c = place(np.array([[side * 5.9, 12.0], [side * 5.9, 25.0], [side * 5.9, 18.6]]), 1.35)
        g.add(beam(a, b, 0.6, 0.45, pic=IRON, skip="ab"))
        g.add(beam(c, (side * 3.9, -1.0, STONE + 5.4), 0.55, 0.55, pic=IRON, skip="ab"))
    a, b = place(np.array([[-7.2, 21.3], [7.2, 21.3]]), 1.35)
    g.add(beam(a, b, 0.4, 0.8, pic=IRON, skip="ab"))

    # ---- the trail: two girders that close on one spade
    for side in (-1, 1):
        a, b = np.array([side * 4.75, ay - 0.5, STONE + 6.1]), np.array([side * 1.7, -12.6, STONE + 1.9])
        d = (b - a) / np.linalg.norm(b - a)
        g.add(beam(a, b, 1.3, 2.9, (1.15, 1.8), LONG))
        for k in (0.4, 0.62, 0.86) if fine else (0.86,):
            c = a + (b - a) * k
            g.add(beam(c - d * 0.35, c + d * 0.35, 1.65, 3.2 - 1.1 * k, pic=BAR if fine else IRON))
            if fine and k < 0.8:
                g.add(tube([(0.36, 0), (0.36, 0.5), (0, 0.55)], 6, ROD), 1, T.OUT if side > 0 else T.OUT @ np.diag([1, -1, -1]), c + [side * 0.8, 0, 0])
    a, b = np.array([0, -3.6, STONE + 4.5]), np.array([0, -8.2, STONE + 3.1])
    for c in (a, b) if fine else (b,):
        half = 4.75 - (ay - 0.5 - c[1]) * 3.05 / (ay + 12.1)
        g.add(beam((-half, c[1], c[2]), (half, c[1], c[2]), 1.3, 0.9, skip="ab"))
    g.add(beam((0, -10.9, STONE + 1.9), (0, -13.6, STONE + 1.7), 3.6, 1.9, (3.0, 1.5)))
    g.add(beam((0, -11.4, STONE + 0.25), (0, -15.4, STONE + 0.25), 5.4, 0.5, (4.4, 0.5), LONG))
    g.add(beam((0, -13.2, STONE + 0.4), (0, -13.9, STONE + 2.9), 4.2, 1.7, (2.6, 0.8), up=(0, -1, 0), skip="a"))
    if fine:
        g.add(T.ring(0.75, 0.24, 8), 1, T.turned(2, 90), (0, -14.4, STONE + 2.9))
    return g, axle, r, turn[:, 2], 4.0


# ---------------------------------------------------------------- paint

LOOK = {  # tone, worn edge, deep shade, dirt, dark fittings, tyre
    "artillery": dict(tone=(126, 131, 88), pale=(200, 201, 158), deep=(47, 48, 29), dirt=(120, 98, 62), iron=(98, 95, 72), tyre=(74, 73, 76), rim=(132, 136, 92)),
    "howitzer": dict(tone=(156, 151, 143), pale=(218, 211, 196), deep=(68, 62, 55), dirt=(126, 104, 78), iron=(104, 98, 92), tyre=(96, 91, 88), rim=(152, 143, 130)),
}


def paint(name, stone, g, free):
    look = {k: np.array(v, float) for k, v in LOOK[name].items()}
    tone, pale, deep, dirt, iron = (look[k] for k in ("tone", "pale", "deep", "dirt", "iron"))
    rng = np.random.default_rng({"artillery": 3707, "howitzer": 3708}[name])
    sheet = np.tile(tone, (SHEET[1], SHEET[0], 1))
    sheet[:256, 512:] = stone

    def put(box, c):
        x, y, w, h = box
        c = np.pad(c, ((2, 2), (2, 2), (0, 0)), "edge")
        sheet[y - 2:y + h + 2, x - 2:x + w + 2] = c

    def pixels(box):
        return np.meshgrid(np.arange(box[2]) + 0.5, np.arange(box[3]) + 0.5)

    def coat(shape, base=tone, strong=1.0):
        c = np.tile(np.asarray(base, float), (*shape, 1))
        c = T.mix(c, pale, (T.noise(shape, 30, rng) - 0.5) * 0.5 * strong)
        c = T.mix(c, deep, (0.46 - T.noise(shape, 19, rng)) * 0.55 * strong)
        c *= (0.94 + 0.12 * T.noise(shape, 4, rng))[..., None] * (0.97 + 0.06 * T.noise(shape, 1.5, rng))[..., None]
        chips = np.clip(T.noise(shape, 1.7, rng) * T.noise(shape, 12, rng) - 0.55, 0, 1) * 2.4
        return T.mix(c, dirt, chips)

    def edged(box, base=tone, wear=0.85, shade=0.35):
        """A side with a worn pale border, dirt near its foot and light near its top."""
        X, Y = pixels(box)
        c = coat(X.shape, base)
        c *= (1.12 - 0.24 * Y / box[3])[..., None]
        d = np.minimum(np.minimum(X, box[2] - X), np.minimum(Y, box[3] - Y))
        c = T.mix(c, deep, np.clip(1 - np.abs(d - 4.6) / 2.4, 0, 1) * shade)
        c = T.mix(c, pale, np.clip(1 - (d - 1.0) / 1.7, 0, 1) * wear * (0.55 + 0.6 * T.noise(X.shape, 6, rng)))
        return c

    put(SQUARE, rivets(edged(SQUARE), SQUARE, pale, deep, [(12, 12), (88, 12), (12, 88), (88, 88)], 2.2))
    put(LONG, rivets(edged(LONG), LONG, pale, deep, [(k, y) for k in range(14, 240, 30) for y in (9, 35)], 1.6))
    put(BAR, edged(BAR))
    put(IRON, edged(IRON, iron, 0.6))
    for box, base in ((TUBE, tone * 1.04), (ROD, iron * 1.12)):
        X, Y = pixels(box)
        up = 1 - Y / box[3] * 2
        c = coat(X.shape, base, 0.7)
        c = T.mix(c, deep, np.clip(-up - 0.05, 0, 1) * 0.6)
        c = T.mix(c, pale, np.clip(up * 1.3 - 0.35, 0, 1) * 0.5)
        end = np.minimum(X, box[2] - X)
        c = T.mix(c, pale, np.clip(1 - end / 2.0, 0, 1) * 0.5)
        put(box, c)
    X, Y = pixels(SPOKE)
    c = edged(SPOKE, look["rim"] * 1.06, 0.7, 0.3)
    put(SPOKE, T.mix(c, deep, np.clip(1 - np.minimum(X, 250 - X) / 26, 0, 1) * 0.55))
    c = edged(TYRE, look["tyre"], 0.7, 0.2)
    if name == "artillery":  # the top of a tread block, then its foot
        X, Y = pixels(TYRE)
        c = T.mix(np.tile(look["tyre"] * 1.22, (*X.shape, 1)), look["tyre"] * 0.55, np.clip((Y - 9) / 6, 0, 1))
    put(TYRE, c)
    put(DARK, np.tile([16.0, 14, 12], (24, 24, 1)))
    put(NUT, coat((24, 24), pale * 0.9, 0.3))

    # ---- the wheel's side, and the tyre from its rim over the tread to its back
    X, Y = pixels(FACE)
    size = FACE[2] / 2 - 1.5
    dx, dy = (X - FACE[2] / 2) / size, (Y - FACE[3] / 2) / size
    r, a = np.hypot(dx, dy), np.arctan2(dy, dx)
    c = coat(X.shape, look["rim"])
    if name == "artillery":
        c = T.mix(c, deep, np.clip((r - 0.72) * 8, 0, 1) * np.clip((0.92 - r) * 12, 0, 1) * 0.75)
        c = T.mix(c, pale, T.line((r - 0.94) * size, 2.0, 1.5) * 0.75)
        c = T.mix(c, deep, T.line((r - 0.4) * size, 1.6, 2) * 0.6)
        gap = np.hypot(((a * 8 / math.tau + 0.5) % 1 - 0.5) * math.tau / 8 * 0.59, r - 0.59) * size
        c = T.mix(c, deep * 0.6, T.line(gap - 6.5, 1.2, 1.5) * 0.35)
        c = T.mix(c, pale, T.line((r - 0.33) * size, 1.3, 1.5) * 0.6)
        c *= (1 - 0.18 * dy)[..., None]
    else:
        inner = 5.75 / 7.0
        c = T.mix(c, pale, T.line((r - 0.985) * size, 1.3, 1.2) * 0.9)
        c = T.mix(c, deep, T.line((r - 0.945) * size, 0.7, 1.0) * 0.75)
        c = T.mix(c, pale, T.line((r - inner - 0.01) * size, 1.0, 1.2) * 0.8)
        bolt = np.hypot(((a * 12 / math.tau) % 1 - 0.5) * math.tau / 12 * 0.885, r - 0.885) * size
        c = T.mix(c, deep * 0.8, T.line(bolt, 2.0, 1.0) * 0.8)
        c = T.mix(c, pale, T.line(np.hypot(bolt, 0), 0.9, 0.8) * 0.9)
        joint = ((a * 6 / math.tau) % 1 - 0.5) * math.tau / 6 * r * size
        c = T.mix(c, deep, T.line(joint, 0.5, 0.8) * (r > inner) * 0.7)
        c = T.mix(c, deep, T.line((r - 0.215) * size, 1.0, 1.4) * 0.6)
        c = T.mix(c, pale, T.line((r - 0.17) * size, 1.0, 1.2) * 0.6)
    put(FACE, c)
    if name == "artillery":
        X, Y = pixels(TREAD)
        v = np.abs(Y / TREAD[3] * 2 - 1)  # 0 in the middle of the tread, 1 at the rim
        c = np.tile(look["tyre"], (*X.shape, 1)) * (0.86 + 0.28 * T.noise(X.shape, 5, rng))[..., None]
        c = T.mix(c, dirt, T.noise(X.shape, 14, rng) * np.clip(1 - v * 1.2, 0, 1) * 0.55)
        c = T.mix(c, look["tyre"] * 0.45, T.line((v - 0.63) * 40, 1.2, 2) * 0.6)
        c = T.mix(c, look["tyre"] * 1.5, T.line((v - 0.8) * 40, 0.7, 1) * 0.5)
        half = np.where(Y < TREAD[3] / 2, X, TREAD[2] - X) / TREAD[2]
        c = T.mix(c, look["tyre"] * 0.4, np.clip((half - 0.5) * 6, 0, 1) * (v < 0.6) * 0.75)
        c = T.mix(c, look["tyre"] * 1.5, np.clip((0.45 - half) * 6, 0, 1) * (v < 0.6) * 0.35)
        put(TREAD, c)

    # ---- the shield, its shadows taken from the whole gun
    middles, wing = g.outline
    loops = [np.array(m) for m in middles] + ([np.array(wing), np.array(wing) * [-1, 1]] if wing else [])
    for box, front in ((FRONT, True), (BACK, False)):
        X, Y = pixels(box)
        x, z = (X - box[2] / 2) * 18.6 / box[2], 8.4 + (box[3] - Y) * 17.0 / box[3]
        k = box[2] / 18.6
        c = coat(X.shape, np.minimum(tone * ([1.38, 1.32, 1.22] if front else 0.95), 235))
        far = np.full(X.shape, 1e9)
        for loop in loops:
            for (ax, az), (bx, bz) in zip(loop, np.roll(loop, -1, 0)):
                if wing and abs(abs(ax) - 4.4) < 1e-6 and abs(ax - bx) < 1e-6:
                    continue
                t = np.clip(((x - ax) * (bx - ax) + (z - az) * (bz - az)) / ((bx - ax) ** 2 + (bz - az) ** 2), 0, 1)
                far = np.minimum(far, np.hypot(x - ax - t * (bx - ax), z - az - t * (bz - az)) * k)
        spots = []
        if name == "artillery":
            c = T.seam(c, (np.abs(x) - 4.4) * k, 0.7, 0.8, 0.9)
            c = T.seam(c, (z - 18.0) * k + 99 * (np.abs(x) < 4.6), 0.6, 0.8, 0.5)
            spots = [(s * a, b) for s in (-1, 1) for a, b in
                     ((5.0, 21.0), (6.3, 21.0), (7.4, 21.0), (8.5, 19.3), (8.5, 17.0), (8.5, 15.1), (5.0, 17.3), (6.6, 17.3), (5.0, 18.7), (6.6, 18.7),
                      (6.4, 15.0), (4.8, 12.6), (4.8, 10.2), (3.9, 17.0), (3.9, 14.0), (3.9, 11.0), (3.2, 20.9), (3.9, 19.2))]
        else:
            d = T.rect(np.abs(x), z, 5.6, 17.0, 2.9, 5.6) * k
            c = T.mix(c, pale, np.clip(-d, 0, 1) * 0.12)
            c = T.seam(c, d, 0.7, 0.85, 0.7)
            spots = [(s * a, b) for s in (-1, 1) for a, b in
                     [(7.15, q) for q in np.arange(18.6, 25, 1.25)] + [(q, 25.1) for q in np.arange(2.9, 7, 1.05)] + [(2.55, 24.0), (1.0, 23.1)] +
                     [(q, r) for q in (4.45, 6.7) for r in (14.7, 16.2, 17.8, 19.3)] + [(5.6, 19.4), (6.5, 13.4), (6.5, 11.6), (3.3, 19.0), (3.3, 21.5)]]
        spots = [((a * k + box[2] / 2), box[3] - (b - 8.4) * box[3] / 17.0) for a, b in spots]
        c = rivets(c, box, pale, deep, spots, 1.9)
        c = T.mix(c, deep, np.clip(1 - np.abs(far - 5) / 3, 0, 1) * 0.25)
        c = T.mix(c, pale, np.clip(1 - (far - 0.8) / 1.6, 0, 1) * 0.95)
        c = T.mix(c, dirt, np.clip((13.5 - z) / 5, 0, 1) * T.noise(X.shape, 9, rng) * 0.5)
        at = g.shield(np.column_stack([x.ravel(), z.ravel()]), 0 if front else 1).reshape(*X.shape, 3)
        way = np.cross(np.gradient(at, axis=1), np.gradient(at, axis=0))
        way /= np.linalg.norm(way, axis=-1, keepdims=True)
        way *= np.sign(way[..., 1:2]) * (1 if front else -1)
        c *= (0.62 + 0.38 * np.clip(free(at, way) * 1.8, 0, 1))[..., None]
        put(box, c)
    return Image.fromarray(np.clip(sheet + 0.5, 0, 255).astype("u1"))


def rivets(c, box, pale, deep, spots, r):
    X, Y = np.meshgrid(np.arange(box[2]) + 0.5, np.arange(box[3]) + 0.5)
    for a, b in spots:
        c = T.mix(c, deep * 0.8, T.line(np.hypot(X - a - 0.7, Y - b - 0.9), r, 1.0) * 0.75)
        c = T.mix(c, pale, T.line(np.hypot(X - a, Y - b), r - 0.7, 0.9) * 0.9)
    return c


# ---------------------------------------------------------------- the two towed guns' packs

def source(name, file):
    return subprocess.check_output(["git", "show", f"{SOURCE}:assets/tabletop/unit-{name}/{file}"], cwd=ROOT)


def movements(name, listed, axle, along, back):
    """The old rows, with the wheels turning about their new axle, and a fourth bone: the barrel, thrown back by the shot."""
    old = np.frombuffer(source(name, "poses.f32"), "<f4").reshape(-1, 3, 3, 4)
    out = np.concatenate([old, old[:, 1:2]], 1).astype(float)
    march, strike = listed["clips"]["march"], listed["clips"]["strike"]
    at = np.array([0, *axle])
    for k in range(march["count"]):
        turn = T.turned(0, -360 * k / march["count"])
        out[march["first"] + k, 2] = np.column_stack([turn, at - turn @ at])
    for k in range(strike["count"]):
        t = k / (strike["count"] - 1) - strike["hit"]
        slide = 0 if t <= 0 else min(t / 0.055, 1) if t < 0.1 else max(1 - (t - 0.1) / 0.42, 0)
        slide = slide if t < 0.1 else slide * slide * (3 - 2 * slide)
        m = out[strike["first"] + k, 1]
        out[strike["first"] + k, 3, :, 3] = m[:, 3] - m[:, :3] @ along * slide * back
    return np.round(out, 5).astype("<f4")


def stone(name, listed, k):
    level = listed["models"][name]["levels"][k]
    (a, n), (b, m) = level["corners"], level["indices"]
    v = np.frombuffer(source(name, "mesh.v"), T.CORNER)[a:a + n]
    own = np.frombuffer(source(name, "skin.v"), "u1").reshape(-1, 8)[a:a + n, 0] == 0
    f = np.frombuffer(source(name, "mesh.i"), "<u2")[b:b + m].reshape(-1, 3)
    f = f[own[f].all(1)]
    return v[own].copy(), (np.cumsum(own) - 1)[f]


def level(name, listed, k, g):
    base, order = stone(name, listed, k)
    bone = np.concatenate([np.full(sum(map(len, s.p)), b) for b, s in g.on.items()])
    p, uv, n, gloss = (np.concatenate(a) for a in zip(*(s.all() for s in g.on.values())))
    solid = np.concatenate([p, base["p"][order[:, ::-1]].astype(float)])
    shade = T.openness(solid, p.reshape(-1, 3), n.reshape(-1, 3))
    base["n"][:, 3] = np.round(np.clip(T.openness(solid, base["p"].astype(float), base["n"][:, :3] / 127.0), 0, 1) * 127)
    c = np.zeros(len(p) * 3, T.CORNER)
    c["p"] = np.round(p.reshape(-1, 3), 3)
    c["n"][:, :3] = np.round(n.reshape(-1, 3) * 127)
    c["n"][:, 3] = np.round(np.clip(shade * 0.88 + 0.12, 0, 1) * 31) * 4
    c["uv"] = np.round(uv.reshape(-1, 2) / SHEET * 65535)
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


# ---------------------------------------------------------------- the Field Cannon

NECK, AXLE, RIM = np.array([-7.0, -5.65, 25.6]), (7.569, 11.084), 8.31
LIFT = 12  # degrees his chin comes up


def pieces(p, f):
    """Which corners hang together: each gets the lowest number in its piece."""
    _, at = np.unique(np.round(p, 3), axis=0, return_inverse=True)
    at = at.reshape(-1)
    own, f = np.arange(at.max() + 1), at[f]
    while True:
        new = own.copy()
        for k in range(3):
            np.minimum.at(new, f[:, k], own[f].min(1))
        if (new == own).all():
            return own[at]
        own = new


def chin_up(v, share, f):
    """His head bent back at the neck, so his face shows under the shako. The shako sits higher and its peak is shorter."""
    p, n = v["p"].astype(float), v["n"][:, :3] / 127.0
    head, piece = share > 0.5, pieces(p, f)
    hat = head & (piece == piece[np.where(head, p[:, 2], -1).argmax()])
    ahead = NECK[0] - p[:, 0]  # he faces -x
    peak = hat & (p[:, 2] < 29.4) & (ahead > 2.1)
    p[peak, 0] = NECK[0] - 2.1 - (ahead[peak] - 2.1) * 0.45
    p[hat] += [0.45, 0, 0.5]
    t = np.clip((p[:, 2] - 25.2) / 1.2, 0, 1)
    a = np.radians(LIFT) * share * t * t * (3 - 2 * t)
    c, s = np.cos(a), np.sin(a)
    for q, mid in ((p, NECK), (n, np.zeros(3))):
        x, z = q[:, 0] - mid[0], q[:, 2] - mid[2]
        q[:, 0], q[:, 2] = c * x + s * z + mid[0], c * z - s * x + mid[2]
    moved = a > 0
    v["p"][moved], v["n"][moved, :3] = p[moved], np.round(n[moved] * 127)


def recolour(im, rims):
    """Brighter bronze, a greener carriage, and slate iron, told apart by hue. `rims` is 1 on the wheels' rims."""
    c = np.asarray(im, float)
    w, h = im.size
    # The parts of the sheet that hold the gun, one for each copy. The rest is the crewman and the stone.
    gun = np.zeros((h, w), bool)
    gun[:1024, :1024] = gun[1024:1536, 768:1280] = gun[1024:1280, 1280:1536] = True
    red, green, blue = np.maximum(np.moveaxis(c, -1, 0), 1)

    def ramp(x, a, b):
        return np.clip((x - a) / (b - a), 0, 1)

    warm = ramp(blue / red, 0.82, 0.68)
    bronze = warm * ramp(green / red, 0.86, 0.80)
    olive = warm * (1 - bronze)
    light = c.mean(-1)
    soft = np.asarray(Image.fromarray(np.clip(light, 0, 255).astype("u1")).filter(ImageFilter.GaussianBlur(5)), float)
    crisp = np.clip(1 + (light - soft) / np.maximum(soft, 30) * 0.7, 0.6, 1.5)
    tone = light[..., None] / 255
    slate = np.array([116, 112, 116.]) * (0.30 + 1.5 * tone)
    out = T.mix(T.mix(slate, c * [0.86, 0.98, 0.95], olive), np.array([240, 168, 92.]) * (0.20 + 1.12 * tone), bronze)
    out = T.mix(out, slate * 0.92, rims * (1 - bronze)) * crisp[..., None]
    c = np.where(gun[..., None], out, c)
    return Image.fromarray(np.clip(c + 0.5, 0, 255).astype("u1"))


def cannon():
    listed = json.loads(source("gun", "manifest.json"))
    v = np.frombuffer(source("gun", "mesh.v"), T.CORNER).copy()
    i, hold = np.frombuffer(source("gun", "mesh.i"), "<u2"), np.frombuffer(source("gun", "skin.v"), T.HOLD)
    sheet = Image.open(BytesIO(source("gun", "paint.webp"))).convert("RGB")
    rims = Image.new("L", sheet.size)
    draw = ImageDraw.Draw(rims)
    # Faces of the near copy that no view was found to show; the file says how they were found.
    hidden = json.loads((HERE / "gun-hidden.json").read_text())["faces"]
    parts = []
    for k, was in enumerate(listed["models"]["gun"]["levels"]):
        (a, n), (b, m) = was["corners"], was["indices"]
        c, w, f = v[a:a + n], hold[a:a + n], i[b:b + m].reshape(-1, 3).astype(int)
        far = np.hypot(c["p"][:, 1] - AXLE[0], c["p"][:, 2] - AXLE[1])
        for t in f[((w["b"][f, 0] == 2) & (far[f] > 0.84 * RIM)).all(1)]:
            draw.polygon([tuple(q) for q in c["uv"][t] / 65535 * sheet.size], fill=255, outline=255)
        chin_up(c, ((w["b"] == 8) * (w["s"] / 255.0)).sum(1), f)
        f = np.delete(f, hidden, 0) if k == 0 else f
        used = np.unique(f)
        rank = np.zeros(n, int)
        rank[used] = np.arange(len(used))
        parts.append((c[used], rank[f].astype("<u2"), w[used]))
    out = BytesIO()
    recolour(sheet, np.asarray(rims.filter(ImageFilter.MaxFilter(3)), float) / 255).save(out, "WEBP", quality=QUALITY["gun"], method=6)
    return parts, out.getvalue(), source("gun", "poses.f32"), listed


def build(name):
    parts, sheet, poses, listed = cannon() if name == "gun" else towed(name)
    p = np.concatenate([q[0]["p"] for q in parts])
    levels = [{"corners": [sum(len(q[0]) for q in parts[:k]), len(v)], "indices": [sum(q[1].size for q in parts[:k]), int(i.size)]}
              for k, (v, i, _) in enumerate(parts)]
    files = {"mesh.i": b"".join(q[1].tobytes() for q in parts), "mesh.v": b"".join(q[0].tobytes() for q in parts), "paint.webp": sheet,
             "poses.f32": poses, "skin.v": b"".join(q[2].tobytes() for q in parts)}
    listed["models"][name] = {"high": round(float(p[:, 2].max()), 3), "levels": levels, "radius": round(float(np.hypot(p[:, 0], p[:, 1]).max()), 3)}
    listed["paint"]["quality"] = QUALITY[name]
    listed["sha256"] = {f: hashlib.sha256(b).hexdigest() for f, b in files.items()}
    files["manifest.json"] = (json.dumps(listed, sort_keys=True) + "\n").encode()
    return files, listed


def towed(name):
    listed = json.loads(source(name, "manifest.json"))
    make = {"artillery": artillery, "howitzer": howitzer}[name]
    near, axle, r, along, back = make(1)
    far = make(0)[0]
    whole = np.concatenate([s.all()[0] for s in near.on.values()])

    def free(place, way):
        return T.openness(whole, place.reshape(-1, 3), way.reshape(-1, 3), 40).reshape(place.shape[:2])

    old = Image.open(BytesIO(source(name, "paint.webp"))).convert("RGB")
    sheet = BytesIO()
    paint(name, np.asarray(old, float)[:256, 512:], near, free).save(sheet, "WEBP", quality=QUALITY[name], method=6)
    listed["bones"] = 4
    listed["clips"]["march"]["stride"] = round(math.tau * r, 3)
    parts = [level(name, listed, k, g) for k, g in enumerate((near, far))]
    return parts, sheet.getvalue(), movements(name, listed, axle, along, back).tobytes(), listed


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
        print(name, "triangles", [k["indices"][1] // 3 for k in levels], "corners", [k["corners"][1] for k in levels], "bytes", size)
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
