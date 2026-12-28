#!/usr/bin/env python3
"""Build the 3D map's Hunter-Killer and Combat Drone: `assets/tabletop/unit-walker/` and `unit-drones/`.

    python3 tools/art/tabletop/units/robots.py [walker] [drones]           write the packs
    python3 tools/art/tabletop/units/robots.py --check                     rebuild in memory and compare with the packs
    python3 tools/art/tabletop/units/robots.py --out DIR                   write them somewhere else

Needs NumPy and Pillow (the tank's builder says which versions give the same bytes). Every surface and colour of the machines is
a number here. The stone, its picture, the drones' rods, blades and poses come from the first packs, at a pinned commit.

Map units: x to the vehicle's left, y ahead, z up. These axes are left-handed. Faces are written so that the usual cross product
points outward, and `level` turns them round for the game. The Hunter-Killer's heights count from the top of the stone, a
drone's from its propellers.

Each flat plate of a machine has its own place on the sheet, painted at one scale: worn edges, rivets, and the shadow that lies
on it. What turns is a lathe, and takes a plain tone from a small tile.
"""
import argparse
import hashlib
import json
import math
import subprocess
import sys
from io import BytesIO
from pathlib import Path

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tank"))
from build import CORNER, HOLD, SHEET, Solid, grid, line, mix, noise, openness, turned  # noqa: E402

SOURCE = "db42803e11116f4ed74a2ba2ae29102f2fbd2680"
STONE = 2.772
QUALITY = 92
PAD = 5

# Tones: colour, gloss.
TONES = {
    "plate": ((113, 105, 91), 70), "deep": ((82, 76, 67), 60), "steel": ((96, 92, 86), 120), "dark": ((46, 43, 39), 90),
    "black": ((20, 19, 19), 40), "edge": ((172, 152, 122), 95), "brass": ((112, 95, 70), 120), "glass": ((44, 84, 110), 235),
    "violet": ((78, 52, 92), 235), "blade": ((62, 50, 66), 70),
}
TILE = 60
WORN = np.array([186, 165, 132.])
GRIT = np.array([48, 43, 37.])
RUST = np.array([120, 78, 46.])


def tile(tone):
    k = list(TONES).index(tone)
    return np.array([516 + k % 4 * 62 + 0.0, 260 + k // 4 * 62])


def source(unit, file):
    return subprocess.check_output(["git", "show", f"{SOURCE}:assets/tabletop/unit-{unit}/{file}"], cwd=ROOT)


# ---------------------------------------------------------------- shapes

class Sheet:
    """Where each plate is painted. Plates with the same name share one place."""

    def __init__(self, scale):
        self.scale, self.charts, self.names = scale, [], {}

    def chart(self, name, ring, look):
        """`ring`: a plate's corners, in order round it. Gives its number, and how to put a place on it."""
        if name not in self.names:
            ring = np.asarray(ring, float)
            n = sum(np.cross(ring[k] - ring[0], ring[k + 1] - ring[0]) for k in range(1, len(ring) - 1))
            n /= np.linalg.norm(n)
            ends = np.roll(ring, -1, 0) - ring
            u = ends[np.linalg.norm(ends, axis=1).round(3).argmax()]
            u = u - n * (u @ n)
            u /= np.linalg.norm(u)
            w = np.cross(n, u)
            flat = np.stack([(ring - ring[0]) @ u, (ring - ring[0]) @ w], 1)
            low = flat.min(0)
            size = np.ceil(np.ptp(flat, axis=0) * self.scale).astype(int) + 2 * PAD
            self.names[name] = len(self.charts)
            self.charts.append(dict(at=ring[0], u=u, w=w, n=n, low=low, ring=flat - low, size=size, look=look, world=None))
        k = self.names[name]
        c = self.charts[k]
        return k, lambda p: np.stack([(p - c["at"]) @ c["u"] - c["low"][0], (p - c["at"]) @ c["w"] - c["low"][1]], -1) * self.scale + PAD

    def pack(self):
        x = y = tall = 0
        for k in sorted(range(len(self.charts)), key=lambda k: (-self.charts[k]["size"][1], k)):
            w, h = self.charts[k]["size"]
            if x + w > 510:
                x, y, tall = 0, y + tall, 0
            assert y + h <= 512, "the sheet is full"
            self.charts[k]["corner"] = np.array([x, y])
            x, tall = x + w, max(tall, h)
        return y + tall


class Part:
    """Triangles, each with its place on a plate's picture (`chart`) or on the sheet itself (-1)."""

    def __init__(self, sheet):
        self.sheet, self.rows = sheet, []

    def add(self, p, n, uv, chart, gloss, bone=1):
        for a, b, c in zip(p, n, uv):
            self.rows.append((np.array(a, float), np.array(b, float), np.array(c, float), chart, gloss, bone))

    def take(self, other, turn=np.eye(3), at=(0, 0, 0), bone=None):
        turn, at = np.asarray(turn, float), np.asarray(at, float)
        flip = np.linalg.det(turn) < 0
        for p, n, uv, chart, gloss, own in other.rows:
            p, n = p @ turn.T + at, n @ turn.T
            if flip:
                p, n, uv = p[::-1], n[::-1], uv[::-1]
            self.rows.append((p, n, uv, chart, gloss, own if bone is None else bone))
        for k in {r[3] for r in other.rows} - {-1}:
            c = self.sheet.charts[k]
            was = c["world"] or (np.eye(3), np.zeros(3))
            c["next"] = (turn @ was[0], turn @ was[1] + at)
        return self

    def settle(self):
        """What was just put in place is where its paint takes its shadow from, unless a twin stands there already."""
        for c in self.sheet.charts:
            if "next" in c:
                c["world"] = c.pop("next")


def plates(sheet, name, v, faces, look="plate", bevel=0.0, looks=None, gloss=None, open_=()):
    """A closed convex body of flat plates. A bevel is a narrow strip between two plates that carries the light round the edge.
    `look` is a tone; with `name` None the plates take it plain from its tile."""
    s, v = Part(sheet), np.asarray(v, float)
    middle = v.mean(0)
    rings, ways = [], []
    for f in faces:
        n = sum(np.cross(v[f[k]] - v[f[0]], v[f[k + 1]] - v[f[0]]) for k in range(1, len(f) - 1))
        if n @ (v[list(f)].mean(0) - middle) < 0:
            f, n = tuple(f)[::-1], -n
        rings.append(list(f))
        ways.append(n / np.linalg.norm(n))
    shown = [k for k in range(len(rings)) if k not in open_]
    owner = {(f[i], f[(i + 1) % len(f)]): k for k, f in enumerate(rings) for i in range(len(f))}
    inner = {}
    for k in shown:
        f, n = rings[k], ways[k]
        for i, a in enumerate(f):
            before, after = v[f[i - 1]], v[f[(i + 1) % len(f)]]
            e0, e1 = v[a] - before, after - v[a]
            e0, e1 = e0 / np.linalg.norm(e0), e1 / np.linalg.norm(e1)
            # Both edges move in by the bevel, unless the plate beyond is left out.
            b0 = bevel * (owner.get((a, f[i - 1])) not in open_)
            b1 = bevel * (owner.get((f[(i + 1) % len(f)], a)) not in open_)
            turn = np.cross(e0, e1) @ n
            inner[k, a] = v[a] + (e1 * b0 - e0 * b1) / max(turn, 0.2)
    place, charts = {}, {}
    for k in shown:
        tone = (looks or {}).get(k, look)
        shine = TONES[tone.split("+")[0]][1] if gloss is None else gloss
        if name is None:
            o, at = tile(tone), np.stack([inner[k, a] for a in rings[k]])
            u = at[1] - at[0]
            u /= np.linalg.norm(u)
            w = np.cross(ways[k], u)
            scale = min(9, 44 / max(np.ptp(at @ u), np.ptp(at @ w)))
            low = np.array([(at @ u).min(), (at @ w).min()])
            charts[k] = -1, (lambda p, u=u, w=w, low=low, o=o, scale=scale: (np.stack([p @ u, p @ w], -1) - low) * scale + o + 7), shine
        else:
            c, at = sheet.chart((name, k), v[rings[k]], tone)
            charts[k] = c, at, shine
        c, at, shine = charts[k]
        p = np.stack([inner[k, a] for a in rings[k]])
        uv = at(p)
        for t in range(1, len(p) - 1):
            s.add([p[[0, t, t + 1]]], [np.tile(ways[k], (3, 1))], [uv[[0, t, t + 1]]], c, shine)
    if bevel:
        for (a, b), k in owner.items():
            other = owner.get((b, a))
            if k in open_ or other is None or other in open_ or k > other:
                continue
            c, at, shine = charts[k]
            q = np.stack([inner[k, a], inner[k, b], inner[other, b], inner[other, a]])
            m = np.stack([ways[k], ways[k], ways[other], ways[other]])
            t = at(q)
            for f in ((0, 2, 1), (0, 3, 2)):
                s.add([q[list(f)]], [m[list(f)]], [t[list(f)]], c, shine)
        for a in range(len(v)):
            round_ = [k for k in shown if a in rings[k]]
            if len(round_) < 3 or any(a in rings[k] for k in open_):
                continue
            out = sum(ways[k] for k in round_)
            out /= np.linalg.norm(out)
            x = np.cross(out, [0.3, 0.5, 0.81])
            y = np.cross(out, x)
            round_.sort(key=lambda k: math.atan2((inner[k, a] - v[a]) @ y, (inner[k, a] - v[a]) @ x))
            c, at, shine = charts[round_[0]]
            q, m = np.stack([inner[k, a] for k in round_]), np.stack([ways[k] for k in round_])
            for t in range(1, len(q) - 1):
                f = [0, t, t + 1]
                if np.cross(q[t] - q[0], q[t + 1] - q[0]) @ out < 0:
                    f = f[::-1]
                s.add([q[f]], [m[f]], [at(q[f])], c, shine)
    return s


def loft(sheet, name, rings, **more):
    """Rings with as many corners each, joined by plates. Plate numbers: side by side round the first pair of rings, then the
    next pair; then the first ring's own plate, then the last's."""
    n = len(rings[0])
    faces = [(r * n + i, r * n + (i + 1) % n, (r + 1) * n + (i + 1) % n, (r + 1) * n + i) for r in range(len(rings) - 1) for i in range(n)]
    faces += [tuple(range(n)), tuple(range((len(rings) - 1) * n, len(rings) * n))]
    return plates(sheet, name, np.concatenate(rings), faces, **more)


def eight(z, wide, ahead, back, cut):
    """An oblong with its corners cut, lying at height z. Its sides: left, front left, front, front right, right, then the back."""
    a, b = ahead - cut, cut - back
    return np.array([(wide, b, z), (wide, a, z), (wide - cut, ahead, z), (cut - wide, ahead, z), (-wide, a, z), (-wide, b, z),
                     (cut - wide, -back, z), (wide - cut, -back, z)])


def slab(at, across, low, high):
    """A four-cornered ring at `at` along a limb: x along, y across, z out."""
    return np.array([(at, across, low), (at, across, high), (at, -across, high), (at, -across, low)])


def box(sheet, name, size, taper=1.0, **more):
    x, y, z = np.asarray(size, float) / 2
    ring = lambda h, k: np.array([(x * k, -y * k, h), (x * k, y * k, h), (-x * k, y * k, h), (-x * k, -y * k, h)])
    return loft(sheet, name, [ring(-z, 1), ring(z, taper)], **more)


def lathe(sheet, rings, sides, turn=0.5):
    """Rings of (radius, height, tone of the band that follows), foot first, round z."""
    s = Part(sheet)
    a = (np.arange(sides + 1) + turn) * math.tau / sides
    a[-1] = a[0]
    solid = Solid()
    v = np.array([[r * math.cos(t), r * math.sin(t), h] for r, h, _ in rings for t in a])
    faces, uv, shine, chosen = grid(len(rings), sides + 1), [], [], []
    spin = np.linspace(6, TILE - 6, sides + 1)
    for f in faces:
        band = f.min() // (sides + 1)
        o = tile(rings[band][2])
        uv.append([o + [spin[k % (sides + 1)], 22 + 14 * (k // (sides + 1) - band)] for k in f])
    solid.mesh(v, faces, np.array(uv), 42)
    p = v[faces]
    keep = np.linalg.norm(np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0]), axis=1) > 1e-7
    band = faces[keep].min(1) // (sides + 1)
    for k in range(len(rings) - 1):
        own = band == k
        s.add(solid.p[0][own], solid.n[0][own], solid.uv[0][own], -1, TONES[rings[k][2]][1])
    return s


def frame(x, y):
    """A turn that takes x to `x`, and y as near to `y` as it can."""
    x = np.asarray(x, float) / np.linalg.norm(x)
    y = np.asarray(y, float) - x * (x @ np.asarray(y, float))
    y /= np.linalg.norm(y)
    return np.stack([x, y, np.cross(x, y)], 1)


AHEAD = np.array([[1, 0, 0], [0, 0, 1], [0, -1, 0]], float)  # a lathe's axis to y
SIDEWAYS = AHEAD  # and, along a limb, across it


# ---------------------------------------------------------------- the Hunter-Killer

BODY, TURRET, GUN = 1, 2, 3
LEGS = [(1, 1), (-1, 1), (1, -1), (-1, -1)]  # left or right, ahead or behind
WAY = np.array([0.76, 0.65])
WAY = WAY / np.linalg.norm(WAY)
HIP, KNEE, ANKLE = (9.9, 13.3), (15.0, 8.9), (15.7, 3.0)  # how far out, how high
AIM = 22.0  # degrees the turret looks to its left at rest
PIVOT = np.array([0, -0.6, 16.6])
TRUNNION = np.array([0, 3.0, 19.7])


def leg_points(leg):
    side, end = leg
    d = np.array([WAY[0] * side, WAY[1] * end, 0])
    return [d * r + [0, 0, z] for r, z in (HIP, KNEE, ANKLE)], d


def leg(sheet, near, k):
    s = Part(sheet)
    (hip, knee, ankle), d = leg_points(LEGS[k])
    side = np.cross([0, 0, 1], d) * (1 if LEGS[k][0] * LEGS[k][1] > 0 else -1)
    basis = lambda a, b: np.stack([(b - a) / np.linalg.norm(b - a), side, np.cross((b - a) / np.linalg.norm(b - a), side) *
                                   np.sign(np.cross((b - a), side) @ (d + [0, 0, 0.6]))], 1)
    cut = 0.2 if near else 0
    # The thigh: a thick armoured case from over the hip to over the knee.
    t = basis(hip, knee)
    case = loft(sheet, "thigh", [slab(-2.3, 1.55, 0.2, 1.7), slab(-0.4, 2.2, -1.0, 2.5), slab(5.0, 2.45, -1.7, 2.7), slab(8.0, 1.9, -1.1, 1.3)],
                bevel=cut, look="plate+rivets")
    s.take(case, t, hip, 4 + 3 * k)
    drum = [(0.0, -2.95, "steel"), (0.6, -2.75, "dark"), (1.3, -2.75, "edge"), (1.5, -2.6, "steel"),
            (1.72, -1.9, "dark"), (1.72, 1.9, "steel"), (1.5, 2.6, "edge"), (1.3, 2.75, "dark"), (0.6, 2.75, "steel"), (0.0, 2.95, "steel")]
    light = [(0, -2.8, "steel"), (1.2, -2.7, "edge"), (1.6, -2.5, "dark"), (1.6, 2.5, "edge"), (1.2, 2.7, "steel"), (0, 2.8, "steel")]
    s.take(lathe(sheet, drum if near else light, 12 if near else 8), t @ SIDEWAYS, hip, 4 + 3 * k)
    # The arm that carries it, out of the hull.
    arm = lathe(sheet, [(1.75, -3.6, "deep"), (1.75, -2.0, "dark"), (1.35, -1.8, "dark"), (1.35, 0, "dark")], 8 if near else 6)
    s.take(arm, frame(np.cross([0, 0, 1], d), np.cross(d, np.cross([0, 0, 1], d))) , hip, BODY)
    # The knee, the shin with its armour, the ankle.
    knob = [(0, -2.3, "steel"), (1.0, -2.3, "edge"), (1.25, -2.1, "steel"), (1.3, -1.5, "dark"), (1.3, 1.5, "steel"), (1.25, 2.1, "edge"),
            (1.0, 2.3, "steel"), (0, 2.3, "steel")]
    s.take(lathe(sheet, knob if near else knob[::7][:1] + [knob[2], knob[5], knob[7]], 10 if near else 6), t @ SIDEWAYS, knee, 5 + 3 * k)
    q = basis(knee, ankle)
    shin = loft(sheet, "shin", [slab(0.5, 1.2, -1.1, 1.3), slab(1.5, 1.7, -1.5, 1.8), slab(4.3, 1.55, -1.4, 1.75), slab(5.0, 1.3, -1.1, 1.4)],
                bevel=cut, look="plate+rivets")
    s.take(shin, q, knee, 5 + 3 * k)
    if near:
        for y in (-1.05, 1.05):  # two rams behind the shin
            ram = lathe(sheet, [(0.36, 0.4, "steel"), (0.42, 2.3, "dark"), (0.5, 4.9, "dark")], 4)
            s.take(ram, q @ np.array([[0, 0, 1], [1, 0, 0], [0, 1, 0]]), knee + q @ [0, y, -1.75], 5 + 3 * k)
    s.take(lathe(sheet, [(0, -1.75, "steel"), (0.95, -1.7, "dark"), (0.95, 1.7, "steel"), (0, 1.75, "steel")], 10 if near else 6),
           q @ SIDEWAYS, ankle, 6 + 3 * k)
    # The foot: a broad sole, a boot and three toes.
    f = np.stack([side, d, [0, 0, 1.0]], 1)
    under = ankle - [0, 0, ANKLE[1]]
    sole = loft(sheet, "sole", [eight(z, *more) for z, more in ((0, (2.6, 2.5, 2.4, 0.9)), (1.15, (2.6, 2.5, 2.4, 0.9)), (2.1, (1.75, 1.75, 1.7, 0.6)))],
                bevel=cut, look="deep+rivets", open_=(16,))
    s.take(sole, f, under, 6 + 3 * k)
    s.take(loft(sheet, "boot", [slab_up(2.0, 1.45, 1.45), slab_up(3.3, 1.2, 1.15)], look="deep", open_=(4,)), f, under, 6 + 3 * k)
    toe = loft(sheet, "toe", [slab_up(0, 0.85, 0.8), slab_up(0.9, 0.85, 0.75), slab_up(1.45, 0.62, 0.4)], look="plate", open_=(8,))
    for x, y, turn in ((-1.45, 2.35, 0), (1.45, 2.35, 0), (0, -2.3, 180)):
        s.take(toe, f @ turned(2, turn), under + f @ [x, y, 0], 6 + 3 * k)
    return s


def slab_up(z, x, y):
    return np.array([(x, -y, z), (x, y, z), (-x, y, z), (-x, -y, z)])


HULL = [(8.8, (5.8, 8.0, 7.8, 2.0)), (10.6, (7.5, 10.6, 9.8, 2.9)), (13.7, (7.8, 10.2, 10.0, 3.1)), (16.2, (6.2, 5.6, 7.6, 2.3))]


def walker(sheet, near):
    s = Part(sheet)
    cut = 0.24 if near else 0
    hull = loft(sheet, "hull", [eight(z, *more) for z, more in HULL], bevel=cut, look="plate+rivets",
                looks={**{k: "deep" for k in range(8)}, 8: "plate+vents", 12: "plate+vents", 14: "plate+vents", 18: "plate+panel", 25: "plate+deck"}, open_=(24,))
    s.take(hull, bone=BODY)
    slope = lambda a, b, x: (np.array([x, a[0], a[1]]) + [x, b[0], b[1]]) / 2
    # On the glacis a hatch, and two straps down the front.
    n = np.array([0, 2.5, 4.6])
    lie = frame([1, 0, 0], np.cross(n, [1, 0, 0]))
    lie[:, 2] = n / np.linalg.norm(n)
    at = slope((10.2, 13.7), (5.6, 16.2), 0)
    s.take(box(sheet, "hatch", (4.2, 2.5, 0.5), 0.9, look="plate+rivets", open_=(4,)), lie, at + lie[:, 2] * 0.2, BODY)
    for x in (-1, 1):
        s.take(box(sheet, None, (0.55, 2.0, 0.4), look="deep", open_=(4,)), lie, at + [x * 3.4, 0, 0] + lie[:, 2] * 0.15, BODY)
        # Tow shackles on the chin.
        s.take(box(sheet, None, (1.0, 0.5, 1.0), look="steel"), at=(x * 3.0, 10.6, 12.6), bone=BODY)
        if near:
            for dx in (-0.42, 0.42):
                s.take(box(sheet, None, (0.26, 0.32, 1.5), look="edge"), at=(x * 3.0 + dx, 10.95, 11.8), bone=BODY)
            s.take(box(sheet, None, (1.1, 0.32, 0.3), look="edge"), at=(x * 3.0, 10.95, 11.0), bone=BODY)
            # Blocks and lids along the edge of the deck.
            for y, long in ((3.2, 1.2), (-0.6, 1.4), (-4.4, 1.2)):
                s.take(box(sheet, None, (0.7, long, 0.45), look="deep", open_=(4,)), at=(x * 5.6, y, 16.3), bone=BODY)
        # Exhausts at the tail.
        pipe = [(0.62, 0, "dark"), (0.62, 1.7, "edge"), (0.46, 1.75, "black"), (0.4, 1.0, "black"), (0, 1.0, "black")]
        s.take(lathe(sheet, pipe if near else pipe[:2] + [(0, 1.7, "black")], 10 if near else 6), AHEAD @ np.diag([1, 1, -1]), (x * 2.6, -9.3, 13.2), BODY)
    # The turret ring.
    ring = [(4.6, 16.1, "dark"), (4.6, 16.6, "steel"), (4.2, 16.65, "black"), (4.2, 17.2, "black")]
    s.take(lathe(sheet, ring, 14 if near else 12), at=(0, PIVOT[1], 0), bone=BODY)

    # The turret is built looking ahead, then turned to where it looks at rest.
    t = Part(sheet)
    shell = [(17.0, (3.9, 4.4, 5.0, 1.3)), (18.3, (4.7, 4.9, 6.4, 1.6)), (21.3, (3.1, 2.8, 4.8, 1.0))]
    t.take(loft(sheet, "turret", [eight(z, *more) for z, more in shell], bevel=cut, look="plate+rivets",
                looks={**{k: "deep" for k in range(8)}, 14: "plate+vents"}, open_=(16,)), bone=TURRET)
    roof = loft(sheet, "roof", [eight(z, *more) for z, more in ((21.2, (2.5, 1.9, 3.8, 0.7)), (21.8, (2.3, 1.7, 3.6, 0.7)))],
                look="plate+rivets", open_=(8,))
    t.take(roof, bone=TURRET)
    lid = [(1.15, 0, "steel"), (1.15, 0.45, "edge"), (0.95, 0.55, "deep"), (0, 0.6, "deep")]
    t.take(lathe(sheet, lid, 12 if near else 7), at=(-0.8, -1.9, 21.75), bone=TURRET)
    # Slabs of armour hung on its cheeks.
    for x in (-1, 1):
        n = np.array([x * 3.0, 0, 1.6])
        n /= np.linalg.norm(n)
        lie = np.stack([[0, 1.0, 0], np.cross(n, [0, 1.0, 0]), n], 1)
        lie[:, 1] *= -1 if x < 0 else 1
        cheek = box(sheet, "cheek", (5.6, 2.7, 0.7), 0.9, look="plate+rivets", bevel=0.12 if near else 0, open_=(4,))
        t.take(cheek, lie, np.array([x * 3.95, -1.0, 19.7]) + n * 0.25, TURRET)
    # The mantlet and the gun.
    y, z = TRUNNION[1:]
    m = [np.array([(a, y + r, z - b), (a, y + r, z + b), (-a, y + r, z + b), (-a, y + r, z - b)]) for r, a, b in ((-1.0, 1.6, 1.4), (2.2, 1.6, 1.35), (3.4, 1.1, 0.95))]
    t.take(loft(sheet, "mantlet", m, bevel=0.14 if near else 0, look="plate+rivets", open_=(8,)), bone=GUN)
    tube = [(0.95, 0, "dark"), (0.95, 1.0, "edge"), (0.8, 1.1, "steel"), (0.62, 1.9, "steel"), (0.52, 2.0, "steel"), (0.44, 6.0, "edge"), (0.72, 6.1, "dark"),
            (0.72, 6.7, "edge"), (0.5, 6.8, "dark"), (0.5, 7.1, "edge"), (0.72, 7.2, "dark"), (0.72, 7.9, "edge"), (0.4, 7.95, "black"), (0, 7.5, "black")]
    if not near:
        tube = [tube[0], tube[2], tube[4], tube[5], tube[6], tube[11], (0, 7.9, "black")]
    t.take(lathe(sheet, tube, 10 if near else 6), AHEAD, (0, y + 3.3, z), GUN)
    # The eyes, in a box under the gun.
    case = [np.array([(a, y + r, 17.9 - b), (a, y + r, 17.9 + c), (-a, y + r, 17.9 + c), (-a, y + r, 17.9 - b)])
            for r, a, b, c in ((0.5, 1.9, 0.75, 0.75), (3.3, 2.3, 0.95, 0.75), (3.6, 2.15, 0.8, 0.65))]
    t.take(loft(sheet, "eyes", case, bevel=0.1 if near else 0, look="plate", looks={9: "black"}, open_=(8,)), bone=TURRET)
    for x, glass in ((-1.05, "glass"), (1.05, "violet")):
        eye = [(0.82, 0, "steel"), (0.82, 0.3, "edge"), (0.64, 0.34, "black"), (0.56, 0.1, glass), (0.3, 0.24, glass), (0, 0.28, glass)]
        t.take(lathe(sheet, eye if near else [eye[0], eye[1], (0.6, 0.32, glass), (0, 0.36, glass)], 10 if near else 6), AHEAD, (x, y + 3.55, 17.9), TURRET)
    s.take(t, turned(2, -AIM), PIVOT - turned(2, -AIM) @ PIVOT)
    for k in range(4):
        s.take(leg(sheet, near, k))
    s.settle()
    return s


# How it moves: a bone for the hull, the turret, the gun, and three for each leg. Feet stay where they stand unless they step.

def shift(x=0., y=0., z=0.):
    m = np.eye(4)
    m[:3, 3] = x, y, z
    return m


def about(at, axis, degrees):
    m = np.eye(4)
    m[:3, :3] = turned(axis, degrees)
    return shift(*at) @ m @ shift(*-np.asarray(at, float))


def stand(body=np.eye(4), look=0.0, lift=0.0, kick=0.0, feet=None):
    """One row of poses. `look` turns the turret and `lift` raises the gun, in degrees. `kick` is how far the gun has run back."""
    up = shift(0, 0, STONE)
    rows = [np.eye(4)] * 16
    turret = body @ about(PIVOT, 2, look)
    rest = about(PIVOT, 2, -AIM)
    ahead = rest[:3, 1]
    tip = rest @ about(TRUNNION, 0, lift) @ np.linalg.inv(rest)
    rows[BODY], rows[TURRET], rows[GUN] = body, turret, turret @ shift(*(-ahead * kick)) @ tip
    for k, one in enumerate(LEGS):
        (hip, knee, ankle), d = leg_points(one)
        foot = np.eye(4) if feet is None else shift(*feet[k])
        a, c = (body @ [*hip, 1])[:3], ankle + foot[:3, 3]
        l0, l1 = np.linalg.norm(knee - hip), np.linalg.norm(ankle - knee)
        way = c - a
        far = min(np.linalg.norm(way), (l0 + l1) * 0.9995)
        way /= np.linalg.norm(way)
        c = a + way * far
        out = np.array([*d[:2], 0.5]) - way * (way @ [*d[:2], 0.5])
        out /= np.linalg.norm(out)
        along = (l0 * l0 - l1 * l1 + far * far) / (2 * far)
        b = a + way * along + out * math.sqrt(max(l0 * l0 - along * along, 0))
        axis = np.cross(way, out)
        was = np.cross((ankle - hip) / np.linalg.norm(ankle - hip), np.array([*d[:2], 0.5]))
        was /= np.linalg.norm(was)
        for j, (p, q, p1, q1) in enumerate(((hip, knee, a, b), (knee, ankle, b, c))):
            m = np.eye(4)
            m[:3, :3] = frame(q1 - p1, axis) @ frame(q - p, was).T
            m[:3, 3] = p1 - m[:3, :3] @ p
            rows[4 + 3 * k + j] = m
        rows[6 + 3 * k] = foot
    return np.stack([(up @ m @ np.linalg.inv(up))[:3] if i else np.eye(4)[:3] for i, m in enumerate(rows)])


def ease(a, b, x):
    x = np.clip((x - a) / (b - a), 0, 1)
    return x * x * (3 - 2 * x)


def moves():
    rows, clips = [stand()], {}
    middle = np.array([0, 0, 12.5])

    def clip(name, count, pose, **more):
        clips[name] = {"first": len(rows), "count": count, **more}
        rows.extend(pose(k / (count if more.get("loop") else count - 1)) for k in range(count))

    def strike(t):
        aim = AIM * (ease(0, 0.24, t) - ease(0.72, 1, t))
        brace = ease(0.05, 0.3, t) - ease(0.36, 0.42, t)
        blow = (t > 0.35) * np.interp(t, [0.35, 0.39, 0.85], [0, 1, 0]) ** 1.5
        gun = np.interp(t, [0.35, 0.38, 0.62], [0, 1, 0])
        rock = blow * (1 - 0.25 * math.sin(min((t - 0.35) * 14, math.tau)))
        body = shift(0, 0.5 * brace - 1.5 * rock, -0.8 * brace - 0.5 * rock) @ about(middle, 0, -2.0 * brace + 5.0 * rock)
        return stand(body, aim, 0, 1.9 * gun)

    def fall(t):
        down = np.clip(t * 1.35, 0, 1) ** 2
        jolt = 0.5 * math.sin(np.clip((t - 0.74) / 0.26, 0, 1) * math.pi)
        body = shift(0.9 * down, 0.9 * down, -5.6 * down + jolt) @ about(middle, 1, 13 * down) @ about(middle, 0, -8 * down)
        return stand(body, 16 * down, -9 * down)

    def march(t):
        # Twice round in the clip: once for each hex. Two feet across from each other step, then the other two.
        g = 2 * t % 1
        feet = np.zeros((4, 3))
        weight = [0, 0]
        for pair, start in enumerate((0.21, 0.64)):
            x = (g - start) % 1 / 0.39
            if x < 1:
                weight[pair] = math.sin(math.pi * x)
                for k in ((0, 3), (1, 2))[pair]:
                    feet[k] = 0, -1.3 * math.sin(math.tau * x), 2.7 * math.sin(math.pi * x) ** 1.3
        a, b = weight
        body = shift(0.35 * (b - a), 0, 0.35 * (a + b) - 0.2) @ about(middle, 1, 1.4 * (a - b)) @ about(middle, 0, 1.2 * (a + b) - 0.6)
        if not a + b:
            body = shift(0, 0, -0.2) @ about(middle, 0, -0.6)
        return stand(body, 1.5 * (b - a), 0, 0, feet)

    def idle(t):
        # It looks to one side, holds, then to the other.
        look = 9 * (ease(0.04, 0.2, t) - 2 * ease(0.4, 0.62, t) + ease(0.8, 0.98, t))
        return stand(np.eye(4), look, 1.2 * math.sin(math.tau * t))

    clip("strike", 36, strike, hit=0.35, seconds=1.0)
    clip("fall", 30, fall, seconds=0.7)
    # A round of it carries the piece over two hexes: one full walk, all four feet, for each.
    clip("march", 48, march, seconds=1.6, stride=124.708, loop=True)
    clip("idle", 48, idle, seconds=11.0, loop=True)
    return np.stack(rows).astype("<f4"), clips


# ---------------------------------------------------------------- the Combat Drone

DRONES = [np.array(p) for p in ((2.205, 7.11, 26.51), (6.425, -6.95, 28.85), (-6.195, -4.01, 27.57))]
HUB = np.array([3.255, 2.5])


def drone(sheet, near):
    s = Part(sheet)
    shell = [(-2.75, (0.95, 1.7, 2.0, 0.5)), (-1.75, (1.6, 2.7, 2.6, 0.85)), (-0.95, (1.65, 3.0, 2.75, 0.9)), (0.5, (0.95, 1.1, 1.9, 0.45))]
    s.take(loft(sheet, "body", [eight(z, *more) for z, more in shell], bevel=0.09 if near else 0, look="plate+rivets",
                looks={**{k: "deep" for k in range(8)}, 10: "black", 22: "plate+vents"}))
    # A frame round the eyes in its nose.
    for x in (-0.36, 0.36) if near else ():
        s.take(lathe(sheet, [(0.24, 0, "edge"), (0.24, 0.12, "glass"), (0, 0.16, "glass")], 5), AHEAD, (x, 2.86, -1.35))
    for sx in (-1, 1):
        for sy in (-1, 1):
            # A tapered arm out to each motor.
            a, b = np.array([sx * 1.1, sy * 0.95, -1.15]), np.array([sx * HUB[0], sy * HUB[1], -1.0])
            along = frame(b - a, [-sy * sx, 1, 0] if sx > 0 else [sy, 1, 0])
            if along[2, 2] < 0:
                along = along @ np.diag([1, -1, -1])
            long = np.linalg.norm(b - a)
            s.take(loft(sheet, "arm", [slab(0, 0.62, -0.5, 0.42), slab(long - 0.3, 0.36, -0.3, 0.3)],
                        look="plate+rivets", open_=(4, 5)), along, a)
            motor = [(0.3, -1.95, "dark"), (0.72, -1.55, "brass"), (0.72, -0.95, "dark"), (0.55, -0.85, "steel"), (0.58, -0.3, "edge"),
                     (0.34, -0.2, "dark"), (0.34, 0.34, "steel"), (0, 0.4, "steel")]
            if not near:
                motor = [motor[0], motor[1], motor[2], motor[4], (0.35, 0.1, "dark"), (0, 0.12, "dark")]
            s.take(lathe(sheet, motor, 6), at=(sx * HUB[0], sy * HUB[1], 0))
    # The camera hangs in a yoke under the nose, looking a little down.
    look = turned(0, -14) @ AHEAD
    at = np.array([0, 2.0, -3.35])
    ball = [(0.55, -1.0, "dark"), (1.0, -0.55, "plate"), (1.12, 0, "plate"), (1.08, 0.5, "brass"), (0.92, 0.8, "edge"), (0.74, 0.84, "black"), (0.62, 0.6, "violet"),
            (0.3, 0.78, "glass"), (0, 0.82, "glass")]
    if not near:
        ball = [ball[0], ball[2], ball[3], ball[5], (0.62, 0.86, "violet"), (0, 0.95, "glass")]
    s.take(lathe(sheet, ball, 9 if near else 7), look, at)
    for x in (-1, 1):
        s.take(box(sheet, None, (0.34, 0.95, 1.9), look="deep"), at=(x * 1.2, 1.95, -2.95))
        # Landing legs, back and out, with a foot that turns forward.
        leg_ = [np.array([(x * (0.75 + a + 0.3), y - w, z), (x * (0.75 + a + 0.3), y + w, z), (x * (0.75 + a - 0.3), y + w, z), (x * (0.75 + a - 0.3), y - w, z)])
                for a, y, z, w in ((0.1, -1.1, -2.2, 0.55), (0.55, -1.75, -3.5, 0.42), (0.75, -1.65, -4.9, 0.3))]
        s.take(loft(sheet, f"leg{x}", leg_, look="plate", open_=(8,)))
    s.settle()
    return s


# ---------------------------------------------------------------- paint

def coat(shape, rng, tone):
    c = np.tile(np.asarray(tone, float), (*shape, 1))
    c = mix(c, WORN, (noise(shape, 26, rng) - 0.55) * 0.55)
    c = mix(c, GRIT, (0.5 - noise(shape, 17, rng)) * 0.9)
    c *= (0.92 + 0.16 * noise(shape, 4, rng))[..., None]
    return mix(c, RUST, np.clip(noise(shape, 2.2, rng) * noise(shape, 14, rng) - 0.5, 0, 1) * 2)


def paint(sheet, stone, solid, cell, rivet):
    """The whole picture. `solid` throws the painted shadows. `rivet` is how far apart rivets stand, in map units."""
    rng = np.random.default_rng(3707)
    out = np.tile(np.array(TONES["plate"][0], float) * 0.7, (SHEET[1], SHEET[0], 1))
    out[0:256, 512:768] = stone
    for tone, (color, _) in TONES.items():
        x, y = tile(tone).astype(int)
        soft = tone in ("glass", "violet", "black")
        out[y - 1:y + TILE + 1, x - 1:x + TILE + 1] = np.array(color, float) if soft else coat((TILE + 2, TILE + 2), rng, color)
    k = sheet.scale
    places, ways = [], []
    for c in sheet.charts:
        w, h = c["size"]
        X, Y = np.meshgrid((np.arange(w) + 0.5 - PAD) / k + c["low"][0], (np.arange(h) + 0.5 - PAD) / k + c["low"][1])
        turn, at = c["world"]
        places.append((c["at"] + X.reshape(-1, 1) * c["u"] + Y.reshape(-1, 1) * c["w"]) @ turn.T + at)
        ways.append(np.tile(turn @ c["n"], (w * h, 1)))
    free = openness(solid, np.concatenate(places), np.concatenate(ways), 48, cell)
    free = np.split(free, np.cumsum([len(p) for p in places])[:-1])
    for c, way, clear_sky in zip(sheet.charts, (w[0] for w in ways), free):
        w, h = c["size"]
        X, Y = np.meshgrid(np.arange(w) + 0.5 - PAD, np.arange(h) + 0.5 - PAD)
        X, Y = X / k, Y / k
        ring = c["ring"]
        ends = np.roll(ring, -1, 0) - ring
        long = np.linalg.norm(ends, axis=1)
        inside = np.stack([(e[0] * (Y - a[1]) - e[1] * (X - a[0])) / n for a, e, n in zip(ring, ends, long) if n > 1e-6])
        d = inside.min(0) * k  # pixels in from the nearest edge
        tone, _, extra = c["look"].partition("+")
        base = coat(X.shape, rng, TONES[tone][0])
        big = min(np.ptp(ring, axis=0)) * k
        if tone != "black":
            # Plates pale as they turn to the sky, so that the machine stands out from grass at any zoom.
            base *= 0.92 + 0.6 * max(way[2], 0)
            if extra == "vents":
                a, b = np.ptp(ring, axis=0)
                hole = np.minimum(np.minimum(X - a * 0.2, a * 0.8 - X), np.minimum(Y - b * 0.24, b * 0.76 - Y)) * k
                slat = np.clip(0.5 + 1.1 * np.sin(X * math.tau / (rivet * 0.42)), 0, 1)
                base = mix(base, TONES["black"][0], np.clip(hole + 0.5, 0, 1) * (0.35 + 0.6 * slat))
                base = mix(base, WORN, line(hole + 1.2, 0.4) * 0.5)
            if extra in ("rivets", "panel", "deck") and big > 16:
                inset = 0.3 * rivet * k
                base = mix(base, GRIT * 0.7, line(d - inset * 1.75, 0.35) * 0.5)
                for a, e, n in zip(ring, ends, long):
                    count = int((n - 0.6 * rivet) / rivet)
                    for j in range(count + 1):
                        p = a + e / n * (n / 2 + (j - count / 2) * rivet) + np.array([-e[1], e[0]]) / n * 0.3 * rivet
                        r = np.hypot(X - p[0], Y - p[1]) * k
                        clear = d > inset * 0.7
                        base = mix(base, GRIT * 0.6, line(np.hypot(X - p[0], Y - p[1] + 0.8 / k) * k, 1.5) * 0.7 * clear)
                        base = mix(base, WORN, line(r, 0.8) * 0.8 * clear)
            if extra in ("panel", "deck"):
                a = np.ptp(ring, axis=0)
                for share in (0.27, 0.73):
                    seam = (X - a[0] * share) * k
                    base = mix(base, GRIT * 0.6, line(seam, 0.5) * 0.7 * (d > 3))
                    base = mix(base, WORN, line(seam - 1.4, 0.3) * 0.4 * (d > 3))
            # Bare worn metal along every edge, broken by chips.
            chip = noise(X.shape, 5, rng)
            wide = 0.03 * rivet * k + 0.6
            base = mix(base, WORN, np.clip((wide - d) / 1.2, 0, 1) * (0.45 + 0.6 * chip))
            base = mix(base, WORN, np.clip((wide * 2.4 - d) / 2, 0, 1) * np.clip(chip * 2.6 - 1.55, 0, 1) * 0.8)
            base *= (0.42 + 0.58 * np.clip(clear_sky.reshape(X.shape), 0, 1) ** 0.8)[..., None]
        x, y = c["corner"]
        out[y:y + h, x:x + w] = base
    return Image.fromarray(np.clip(out + 0.5, 0, 255).astype("u1"))


# ---------------------------------------------------------------- the packs

def old_level(unit, k):
    m = json.loads(source(unit, "manifest.json"))["models"][unit]["levels"][k]
    (a, n), (b, c) = m["corners"], m["indices"]
    return (np.frombuffer(source(unit, "mesh.v"), CORNER)[a:a + n].copy(), np.frombuffer(source(unit, "mesh.i"), "<u2")[b:b + c].reshape(-1, 3).astype(int))


def base(unit, k):
    """The stone of a level, and a drone pack's rods."""
    v, f = old_level(unit, k)
    own = v["uv"][:, 0] / 65535 * SHEET[0] >= 512
    f = f[own[f].all(1)]
    new = np.cumsum(own) - 1
    return v[own], new[f]


def blades(k):
    """The propellers as they were, in the new paint. Two or four thin leaves round each hub."""
    v, f = old_level("drones", k)
    _, at = np.unique(np.round(v["p"], 4), axis=0, return_inverse=True)
    at = at.reshape(-1)
    of = np.arange(at.max() + 1)
    while True:
        low, new = of[at[f]].min(1), of.copy()
        for j in range(3):
            np.minimum.at(new, at[f][:, j], low)
        if (new == of).all():
            break
        of = new
    of = of[at]
    hubs = [d + [x * HUB[0], y * HUB[1], 0] for d in DRONES for x in (-1, 1) for y in (-1, 1)]
    keep = np.zeros(len(v), bool)
    for one in np.unique(of):
        p = v["p"][of == one]
        keep[of == one] = any((np.abs(p - h).max(0) < [2.4, 2.4, 0.14]).all() for h in hubs)
    f = f[keep[f].all(1)]
    v = v[keep]
    q = v["p"] * 7
    v["uv"] = np.round((tile("blade") + 8 + np.stack([q[:, 0] % 40, q[:, 1] % 40], 1)) / SHEET * 65535)
    v["x"][:, 1] = TONES["blade"][1]
    return v, (np.cumsum(keep) - 1)[f]


def level(sheet, part, stone, extra=None):
    """One copy: the stone, the machine with like corners shared, then the drones' blades."""
    v0, f0 = stone
    p = np.stack([r[0] for r in part.rows])
    n = np.stack([r[1] for r in part.rows]).reshape(-1, 3)
    uv = np.stack([r[2] + (sheet.charts[r[3]]["corner"] if r[3] >= 0 else 0) for r in part.rows]).reshape(-1, 2)
    solid = np.concatenate([p, v0["p"][f0[:, ::-1]].astype(float)])
    c = np.zeros(len(p) * 3, CORNER)
    c["p"] = np.round(p.reshape(-1, 3), 3)
    c["n"][:, :3] = np.round(n * 127)
    c["n"][:, 3] = np.round(np.clip(openness(solid, p.reshape(-1, 3), n), 0, 1) * 31) * 4
    c["uv"] = np.round(np.round(uv * 4) / 4 / SHEET * 65535)
    c["x"][:, 1] = np.repeat([r[4] for r in part.rows], 3)
    # The stone lies in the machine's shadow.
    v0["n"][:, 3] = np.round(np.clip(openness(solid, v0["p"].astype(float), v0["n"][:, :3] / 127.0), 0, 1) * 127)
    bone = np.repeat([r[5] for r in part.rows], 3).astype("u1")
    whole = np.zeros(len(c), [("c", CORNER), ("b", "u1")])
    whole["c"], whole["b"] = c, bone
    _, first, back = np.unique(whole.view([("raw", f"V{whole.itemsize}")]).reshape(-1), return_index=True, return_inverse=True)
    order = np.argsort(first, kind="stable")
    rank = np.empty(len(first), int)
    rank[order] = np.arange(len(first))
    tris = rank[back.reshape(-1)].reshape(-1, 3)[:, ::-1]
    tris = tris[(tris[:, 0] != tris[:, 1]) & (tris[:, 1] != tris[:, 2]) & (tris[:, 0] != tris[:, 2])]
    corners, faces = [v0, c[first[order]]], [f0, tris + len(v0)]
    bones = [np.zeros(len(v0), "u1"), bone[first[order]]]
    if extra:
        corners.append(extra[0])
        faces.append(extra[1] + sum(map(len, corners[:-1])))
        bones.append(np.ones(len(extra[0]), "u1"))
    corners, bones = np.concatenate(corners), np.concatenate(bones)
    hold = np.zeros(len(corners), HOLD)
    hold["b"][:, 0], hold["s"][:, 0] = bones, 255
    assert len(corners) < 65536
    return corners, np.concatenate(faces).astype("<u2"), hold


def sound(unit, poses, clips, corners, holds):
    """What must hold in every row: the feet that carry weight stay where they stand, and each rod ends inside its drone."""
    if unit == "walker":
        still = np.eye(3, 4)
        for name in ("strike", "fall", "idle", "march"):
            rows = poses[clips[name]["first"]:][:clips[name]["count"]]
            down = np.stack([abs(rows[:, 6 + 3 * k] - still).max((1, 2)) < 1e-6 for k in range(4)], 1)
            if name == "march":
                assert (down.sum(1) >= 2).all() and (~down).any(0).all(), "it takes a step it cannot stand on"
            else:
                assert down.all(), f"a foot slides in its {name}"
        # Each limb still meets the next one: hip to hull, knee to thigh, ankle to foot.
        for k, one in enumerate(LEGS):
            points = [np.append(p + [0, 0, STONE], 1) for p in leg_points(one)[0]]
            for p, a, b in zip(points, (BODY, 4 + 3 * k, 5 + 3 * k), (4 + 3 * k, 5 + 3 * k, 6 + 3 * k)):
                assert abs(poses[:, a] @ p - poses[:, b] @ p).max() < 0.02, "a joint comes apart"
        return
    for v, h in zip(corners, holds):
        rods = (v["p"][:, 2] > 20) & (v["uv"][:, 0] / 65535 * SHEET[0] >= 512) & (v["x"][:, 1] == 200)
        assert rods.sum() == 24 and (h["b"][rods, 0] == 1).all(), "a rod lets go of its drone"
        for d in DRONES:
            near = v["p"][rods] - d
            near = near[np.hypot(near[:, 0], near[:, 1]) < 1]
            assert len(near) == 8 and (abs(near[:, :2]) < 0.6).all() and (near[:, 2] < 0).all() and (near[:, 2] > -2.7).all(), "a rod misses its drone"
            for x, y in ((a, b) for a in (-1, 1) for b in (-1, 1)):
                p = v["p"] - (d + [x * HUB[0], y * HUB[1], 0])
                blade = v["uv"] / 65535 * SHEET - tile("blade")
                blade = ((blade > 0) & (blade < TILE)).all(1)
                root = np.hypot(p[:, 0], p[:, 1]) < 0.75
                shaft = p[root & ~blade & (p[:, 2] < 1)]
                assert shaft[:, 2].max() > p[root & blade][:, 2].max() - 0.02, "a propeller floats over its motor"
                # The leaf on either side reaches into the shaft, past its flat sides.
                wide = np.hypot(*shaft[shaft[:, 2] > 0][:, :2].T).max() * math.cos(math.pi / 6) - 0.01
                inner = p[root & blade & (np.hypot(p[:, 0], p[:, 1]) < wide)][:, :2]
                assert len(inner) and (inner @ inner.T).min() < 0, "a propeller misses its shaft"


def build(unit):
    old = json.loads(source(unit, "manifest.json"))
    sheet = Sheet(8.4 if unit == "walker" else 23.0)
    parts, extras = [], [None, None]
    for near in (True, False):
        s = (walker if unit == "walker" else drone)(sheet, near)
        parts.append(s)
    solid = np.stack([r[0] for r in parts[0].rows])
    ground = np.array([[(-20, -20, 0), (20, -20, 0), (20, 20, 0)], [(-20, -20, 0), (20, 20, 0), (-20, 20, 0)]], float)
    print(unit, "sheet used down to", sheet.pack(), "of 512")
    picture = np.asarray(Image.open(BytesIO(source(unit, "paint.webp"))).convert("RGB"), float)[0:256, 512:768]
    if unit == "walker":
        image = paint(sheet, picture, np.concatenate([solid, ground]), 0.2, 1.8)
        poses, clips = moves()
        for s in parts:
            s.rows = [(r[0] + [0, 0, STONE], *r[1:]) for r in s.rows]
    else:
        image = paint(sheet, picture, solid, 0.1, 0.62)
        poses, clips = np.frombuffer(source(unit, "poses.f32"), "<f4").reshape(-1, 2, 3, 4), old["clips"]
        parts = [Part(sheet).take(s, at=DRONES[0]).take(s, at=DRONES[1]).take(s, at=DRONES[2]) for s in parts]
        extras = [blades(0), blades(1)]
    data = BytesIO()
    image.save(data, "WEBP", quality=QUALITY, method=6)
    corners, order, holds, levels = [], [], [], []
    for k, s in enumerate(parts):
        v0, f0 = base(unit, k)
        v, i, h = level(sheet, s, (v0, f0), extras[k])
        if unit == "drones":
            # The rods' tops go with the drones, their feet stay on the stone (#3548).
            rods = np.flatnonzero((v0["p"][:, 2] > 20))
            assert len(rods) == 24
            h["b"][rods, 0] = 1
        levels.append({"corners": [sum(map(len, corners)), len(v)], "indices": [sum(a.size for a in order), int(i.size)]})
        corners.append(v)
        order.append(i)
        holds.append(h)
    sound(unit, poses, clips, corners, holds)
    p = np.concatenate(corners)["p"]
    files = {
        "mesh.i": b"".join(a.tobytes() for a in order), "mesh.v": b"".join(a.tobytes() for a in corners), "paint.webp": data.getvalue(),
        "poses.f32": poses.tobytes(), "skin.v": b"".join(a.tobytes() for a in holds),
    }
    manifest = {**old, "bones": poses.shape[1], "poses": len(poses), "clips": clips}
    if unit == "walker":
        # As its painting shows it: the front turned to the player, with no leg before it.
        manifest["base"] = {**old["base"], "rest": -0.45}
    manifest["models"] = {unit: {"high": round(float(p[:, 2].max()), 3), "levels": levels, "radius": round(float(np.hypot(p[:, 0], p[:, 1]).max()), 3)}}
    manifest["sha256"] = {name: hashlib.sha256(b).hexdigest() for name, b in files.items()}
    files["manifest.json"] = (json.dumps(manifest, sort_keys=True) + "\n").encode()
    print(manifest["models"], "bytes", sum(map(len, files.values())))
    return files


def main():
    ask = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ask.add_argument("units", nargs="*")
    ask.add_argument("--check", action="store_true")
    ask.add_argument("--out", type=Path, default=ROOT / "assets/tabletop")
    ask = ask.parse_args()
    wrong = []
    for unit in ask.units or ("walker", "drones"):
        at = ask.out / f"unit-{unit}"
        for name, b in build(unit).items():
            if ask.check:
                wrong += [f"{unit}/{name}"] if (at / name).read_bytes() != b else []
            else:
                at.mkdir(parents=True, exist_ok=True)
                (at / name).write_bytes(b)
    if wrong:
        raise SystemExit(f"These differ from the pack: {', '.join(wrong)}")


if __name__ == "__main__":
    main()
