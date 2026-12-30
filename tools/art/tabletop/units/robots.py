#!/usr/bin/env python3
"""Build the 3D map's Hunter-Killer and Combat Drone: `assets/tabletop/unit-walker/` and `unit-drones/`.

    python3 tools/art/tabletop/units/robots.py [walker] [drones]           write the packs
    python3 tools/art/tabletop/units/robots.py --check                     rebuild in memory and compare with the packs
    python3 tools/art/tabletop/units/robots.py --out DIR                   write them somewhere else

Needs NumPy and Pillow (the tank's builder says which versions give the same bytes). Every surface and colour of the machines is
a number here. `robots-parts.json` holds the real machines they follow, with sources, and `likeness` checks them against it. The
stone, its picture and the drones' rods come from the first packs, at a pinned commit.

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
    "plate": ((122, 110, 88), 70), "deep": ((78, 71, 59), 60), "steel": ((96, 92, 86), 120), "dark": ((46, 43, 39), 90),
    "black": ((20, 19, 19), 40), "edge": ((156, 138, 106), 95), "brass": ((112, 95, 70), 120), "glass": ((44, 84, 110), 235),
    "violet": ((78, 52, 92), 235), "blade": ((62, 50, 66), 70), "chrome": ((176, 172, 162), 210), "amber": ((168, 96, 36), 90), "shell": ((146, 134, 106), 70),
}
TILE = 60
# Tones that only the drones have: matt black carbon for the propellers, and a camera lens of plain dark glass.
SWARM = {"blade": ((25, 25, 24), 20), "violet": ((34, 48, 56), 235)}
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
# Opposite corners lift together. Each handover has a short interval on all four pads.
# Begin and end the move while a pair is still raised. A pad already landing would skim forward as the march blends in.
LIFT = (1 / 3, 5 / 6, 5 / 6, 1 / 3)
SWING = 7 / 16
WAY = np.array([0.76, 0.65])
WAY = WAY / np.linalg.norm(WAY)
HIP, KNEE, ANKLE = (8.8, 13.0), (15.1, 8.3), (16.2, 2.6)  # how far out, how high
AIM = 22.0  # degrees the station looks to its left at rest
STATION = 6.9  # map units to a metre of the weapon station
PIVOT = np.array([0, -0.6, 16.1])
TRUNNION = np.array([0, -0.46, 20.12])


def leg_points(leg):
    side, end = leg
    d = np.array([WAY[0] * side, WAY[1] * end, 0])
    return [d * r + [0, 0, z] for r, z in (HIP, KNEE, ANKLE)], d


def ram(sheet, s, a, b, wide, ends, near):
    """A hydraulic ram from `a` to `b`. Each end hangs on its own bone, and what lies between keeps to the line between the ends."""
    a, b = np.asarray(a, float), np.asarray(b, float)
    long = np.linalg.norm(b - a)
    rod = 0.52 * wide
    rings = [(0, 0, "dark"), (wide, 0.02, "dark"), (wide, 0.56 * long, "edge"), (wide, 0.64 * long, "black"), (rod, 0.645 * long, "chrome"), (rod, long, "chrome")]
    if not near:
        rings = [(wide, 0, "dark"), (wide, 0.62 * long, "chrome"), (rod, 0.63 * long, "chrome"), (rod, long, "chrome")]
    way = (b - a) / long
    turn = frame(np.cross(way, [0.3, 0.2, 1]), np.cross(way, np.cross(way, [0.3, 0.2, 1])))
    turn = turn @ np.diag([1, 1, 1 if turn[:, 2] @ way > 0 else -1])
    for p, n, uv, chart, gloss, _ in Part(sheet).take(lathe(sheet, rings, 7 if near else 4), turn, a).rows:
        share = np.clip((p - a) @ way / long, 0, 1)
        s.rows.append((p, n, uv, chart, gloss, ends[0] + 256 * ends[1] + 65536 * np.round(share * 255).astype(int)))


def leg(sheet, near, k):
    s = Part(sheet)
    (hip, knee, ankle), d = leg_points(LEGS[k])
    hand = 1 if LEGS[k][0] * LEGS[k][1] > 0 else -1
    side = np.cross([0, 0, 1], d) * hand
    basis = lambda a, b: np.stack([(b - a) / np.linalg.norm(b - a), side, np.cross((b - a) / np.linalg.norm(b - a), side) *
                                   np.sign(np.cross((b - a), side) @ (d + [0, 0, 0.6]))], 1)
    cut = 0.18 if near else 0
    thigh, shin, foot = 4 + 3 * k, 5 + 3 * k, 6 + 3 * k
    # The post on which the whole leg swings ahead and back, between two lugs of the hull.
    post = [(0, 9.0, "steel"), (0.95, 9.0, "steel"), (0.95, 9.7, "dark"), (0.7, 9.8, "chrome"), (0.7, 11.0, "dark"), (1.25, 11.1, "deep"), (1.25, 14.7, "edge"), (0.85, 15.0, "steel"),
            (0, 15.05, "steel")]
    s.take(lathe(sheet, post if near else [(0.95, 9.0, "dark"), (1.2, 14.7, "steel"), (0, 15.05, "steel")], 7 if near else 5), at=d * 7.0, bone=BODY)
    # The hip: a drum across the limb, and the thigh, an armoured case open below, where the rams are.
    t = basis(hip, knee)
    drum = [(0.0, -2.35, "steel"), (0.55, -2.35, "dark"), (0.6, -2.2, "dark"), (1.3, -2.15, "edge"), (1.55, -1.95, "dark"), (1.55, 1.95, "edge"), (1.3, 2.15, "dark"),
            (0.6, 2.2, "dark"), (0.55, 2.35, "steel"), (0.0, 2.35, "steel")]
    light = [(0, -2.2, "steel"), (1.5, -2.1, "dark"), (1.5, 2.1, "steel"), (0, 2.2, "steel")]
    s.take(lathe(sheet, drum if near else light, 10 if near else 7), t @ SIDEWAYS, hip, thigh)
    case = loft(sheet, "thigh", [slab(-1.7, 1.25, 0.5, 1.75), slab(-0.2, 1.75, -0.7, 2.3), slab(5.6, 1.85, -1.0, 2.3), slab(8.4, 1.4, -0.7, 1.25)],
                bevel=cut, look="plate+rivets", open_=(12,))
    s.take(case, t, hip, thigh)
    # The knee, and the shin with its armour in front.
    knob = [(0, -2.05, "steel"), (0.85, -2.05, "edge"), (1.1, -1.85, "dark"), (1.1, 1.85, "edge"), (0.85, 2.05, "steel"), (0, 2.05, "steel")]
    s.take(lathe(sheet, knob if near else [knob[0], knob[2], knob[3], knob[5]], 8 if near else 6), t @ SIDEWAYS, knee, shin)
    q = basis(knee, ankle)
    case = loft(sheet, "shin", [slab(-0.2, 1.15, -0.9, 1.35), slab(1.2, 1.5, -1.0, 1.75), slab(3.7, 1.35, -0.9, 1.6), slab(4.9, 0.95, -0.65, 0.95)], bevel=cut, look="plate+rivets", open_=(12,))
    s.take(case, q, knee, shin)
    # Two rams, as on a digger's arm: one lifts the thigh from the foot of the post, one bends the knee from under the thigh.
    lug = d * 7.0 + [0, 0, 9.5]
    under = lambda at, out: hip + t @ [at, 0, out]
    inside = lambda at, out: knee + q @ [at, 0, out]
    for y in (-0.7, 0.7) if near else (0,):
        ram(sheet, s, lug + side * y, under(4.0, -1.0) + side * y, 0.5 if near else 0.75, (BODY, thigh), near)
    ram(sheet, s, under(4.6, -1.35), inside(3.3, -1.2), 0.62, (thigh, shin), near)
    if near:
        for at, turn, bone in ((under(4.3, -1.05), t, thigh), (inside(3.3, -1.0), q, shin)):
            s.take(box(sheet, None, (1.5, 2.3, 0.7), 0.8, look="deep"), turn, at, bone)
    # The ankle turns freely, so that the sole lies flat on any ground.
    s.take(lathe(sheet, [(0, -1.4, "steel"), (0.85, -1.35, "dark"), (0.85, 1.35, "steel"), (0, 1.4, "steel")], 9 if near else 5), q @ SIDEWAYS, ankle, foot)
    f = np.stack([side, d, [0, 0, 1.0]], 1)
    ground = ankle - [0, 0, ANKLE[1]]
    sole = loft(sheet, "sole", [eight(z, *more) for z, more in ((0, (2.3, 2.3, 2.1, 0.8)), (0.95, (2.3, 2.3, 2.1, 0.8)), (1.7, (1.4, 1.4, 1.3, 0.5)))],
                bevel=cut, look="deep+rivets", open_=(16,))
    s.take(sole, f, ground, foot)
    s.take(loft(sheet, "boot", [slab_up(1.6, 1.05, 1.0), slab_up(2.9, 0.95, 0.75)], look="deep", open_=(4,)), f, ground, foot)
    toe = loft(sheet, "toe", [slab_up(0, 0.72, 0.75), slab_up(0.75, 0.72, 0.7), slab_up(1.25, 0.5, 0.35)], look="plate", open_=(8,))
    for x, y, turn in ((-1.25, 2.2, 0), (1.25, 2.2, 0), (0, -2.05, 180)):
        s.take(toe, f @ turned(2, turn), ground + f @ [x, y, 0], foot)
    return s


def slab_up(z, x, y):
    return np.array([(x, -y, z), (x, y, z), (-x, y, z), (-x, -y, z)])


HULL = [(9.3, (4.3, 7.8, 7.4, 1.6)), (11.0, (5.4, 10.5, 9.4, 2.7)), (13.9, (5.6, 10.0, 9.7, 2.9)), (16.0, (4.7, 5.6, 7.8, 2.1))]


def station(sheet, near):
    """The remote weapon station, looking ahead. Its own middle is the turret ring's. In metres from there: x left, y ahead, z over the deck."""
    t = Part(sheet)
    u = STATION
    cut = 0.13 if near else 0
    put = lambda name, rings, bone=TURRET, **more: t.take(loft(sheet, name, [np.asarray(r) * u for r in rings], **{"bevel": cut, "look": "plate+rivets", **more}), bone=bone)
    side = lambda x, ring: np.array([(x, y, z) for y, z in ring])
    # A flat turntable, and two cheeks between which the gun swings.
    put("table", [eight(z, *more) for z, more in ((0.03, (0.40, 0.52, 0.60, 0.14)), (0.20, (0.40, 0.565, 0.655, 0.14)), (0.27, (0.33, 0.44, 0.55, 0.12)))],
        looks={**{k: "deep+rivets" for k in range(8)}}, open_=(16,))
    for x in (1, -1):
        outline = [(-0.46, 0.20), (0.34, 0.20), (0.22, 0.64), (0.02, 0.83), (-0.30, 0.83), (-0.46, 0.62)]
        slim = [(-0.40, 0.22), (0.27, 0.22), (0.16, 0.61), (0.0, 0.77), (-0.27, 0.77), (-0.40, 0.59)]
        put(f"cheek{x}", [side(x * a, o) for a, o in ((0.205, outline), (0.32, outline), (0.395, slim))][::x], look="plate+rivets")
        # The trunnion's cap.
        cap = [(0.15, 0, "edge"), (0.15, 0.05, "steel"), (0.09, 0.07, "dark"), (0, 0.07, "dark")]
        cap = [(r * u, h * u, tone) for r, h, tone in cap]
        t.take(lathe(sheet, cap if near else [cap[0], cap[2]], 10 if near else 6), np.array([[0, 0, x], [x, 0, 0], [0, 1.0, 0]]), np.array([x * 0.385, 0.02, 0.583]) * u, TURRET)
    # The gun: receiver, feed cover, recoil sleeve, long barrel and brake.
    y, z = 0.03, 0.583
    put("receiver", [np.array([(0.14, y - 0.55, z - 0.13), (0.14, y - 0.55, z + 0.11), (-0.14, y - 0.55, z + 0.11), (-0.14, y - 0.55, z - 0.13)]),
                     np.array([(0.165, y - 0.45, z - 0.16), (0.165, y - 0.45, z + 0.17), (-0.165, y - 0.45, z + 0.17), (-0.165, y - 0.45, z - 0.16)]),
                     np.array([(0.165, y + 0.25, z - 0.16), (0.165, y + 0.25, z + 0.17), (-0.165, y + 0.25, z + 0.17), (-0.165, y + 0.25, z - 0.16)]),
                     np.array([(0.10, y + 0.45, z - 0.09), (0.10, y + 0.45, z + 0.09), (-0.10, y + 0.45, z + 0.09), (-0.10, y + 0.45, z - 0.09)])], GUN, look="deep+rivets")
    tube = [(0.105, 0, "dark"), (0.105, 0.20, "edge"), (0.082, 0.21, "steel"), (0.072, 0.42, "steel"), (0.06, 0.43, "steel"), (0.05, 1.08, "edge"), (0.085, 1.09, "dark"), (0.085, 1.15, "edge"),
            (0.058, 1.16, "dark"), (0.058, 1.19, "edge"), (0.085, 1.20, "dark"), (0.085, 1.26, "edge"), (0.045, 1.264, "black"), (0, 1.21, "black")]
    if not near:
        tube = [tube[0], tube[2], tube[5], tube[6], tube[11], (0, 1.26, "black")]
    t.take(lathe(sheet, [(r * u, h * u, tone) for r, h, tone in tube], 9 if near else 6), AHEAD, np.array([0, y + 0.36, z]) * u, GUN)
    # Ammunition on the left, and the belt's armoured chute over to the gun.
    put("ammo", [eight(h, w, a, b, 0.05) + [0.52, -0.06, 0] for h, w, a, b in ((0.20, 0.11, 0.30, 0.34), (0.66, 0.125, 0.32, 0.36), (0.74, 0.09, 0.27, 0.31))], looks={17: "plate+panel"}, open_=(16,))
    chute = [np.array([(x, 0.08, h - 0.05), (x, 0.08, h + 0.04), (x, -0.16, h + 0.04), (x, -0.16, h - 0.05)]) for x, h in ((0.56, 0.72), (0.44, 0.85), (0.20, 0.87), (0.06, 0.74))]
    put("chute", chute, look="deep+rivets", bevel=0)
    # The sight on the right: two eyes in an armoured box, a day camera and a thermal one.
    x = -0.60
    case = [np.array([(x + a, d, h0), (x + a, d, h1), (x - a, d, h1), (x - a, d, h0)]) for d, a, h0, h1 in ((-0.20, 0.17, 0.34, 0.62), (0.34, 0.205, 0.30, 0.67), (0.40, 0.185, 0.32, 0.65))]
    put("sight", case, looks={9: "black"}, look="plate+rivets")
    t.take(box(sheet, None, np.array([0.16, 0.26, 0.16]) * u, look="deep"), at=np.array([-0.40, -0.02, 0.45]) * u, bone=TURRET)
    for dx, glass in ((-0.092, "glass"), (0.092, "violet")):
        eye = [(0.088, 0, "steel"), (0.088, 0.045, "edge"), (0.068, 0.05, "black"), (0.06, 0.015, glass), (0.03, 0.036, glass), (0, 0.042, glass)]
        eye = [(r * u, h * u, tone) for r, h, tone in eye]
        t.take(lathe(sheet, eye if near else [eye[0], (eye[1][0], eye[1][1], glass), (0, 0.055 * u, glass)], 9 if near else 5), AHEAD, np.array([x + dx, 0.39, 0.485]) * u, TURRET)
    if near:
        # Four smoke tubes on the back of the ammunition box, and a hood over the eyes.
        for dx in (0.455, 0.585):
            for h in (0.36, 0.53):
                smoke = [(0.042, 0, "dark"), (0.042, 0.16, "edge"), (0.03, 0.163, "black"), (0, 0.10, "black")]
                t.take(lathe(sheet, [(r * u, g * u, tone) for r, g, tone in smoke], 5), turned(0, 28) @ AHEAD, np.array([dx, 0.23, h]) * u, TURRET)
        t.take(box(sheet, None, np.array([0.43, 0.14, 0.022]) * u, look="edge"), at=np.array([x, 0.42, 0.675]) * u, bone=TURRET)
    return t


def walker(sheet, near):
    s = Part(sheet)
    cut = 0.22 if near else 0
    hull = loft(sheet, "hull", [eight(z, *more) for z, more in HULL], bevel=cut, look="plate+rivets",
                looks={**{k: "deep" for k in range(8)}, 14: "plate+vents", 18: "plate+panel", 25: "plate+deck"}, open_=(24,))
    s.take(hull, bone=BODY)
    n = np.array([0, 2.1, 4.4])
    n /= np.linalg.norm(n)
    lie = np.stack([[1, 0, 0], np.cross(n, [1, 0, 0]), n], 1)
    at = np.array([0, 7.8, 14.95])
    s.take(box(sheet, "hatch", (4.0, 2.7, 0.5), 0.9, look="plate+rivets", open_=(4,)), lie, at + n * 0.2, BODY)
    for x in (-1, 1):
        # A box on each flank between the legs: louvres for the pump's cooler.
        flank = loft(sheet, "flank", [side_ring(5.3, 3.3, 3.2, 10.9, 15.2), side_ring(6.9, 3.0, 2.9, 11.5, 14.9), side_ring(7.5, 2.3, 2.2, 12.1, 14.3)],
                     bevel=cut * 0.8, look="plate+rivets", looks={9: "plate+vents"}, open_=(8,))
        s.take(flank, np.diag([x, 1, 1]), bone=BODY)
        s.take(box(sheet, None, (0.5, 2.2, 0.4), look="deep", open_=(4,)), lie, at + [x * 3.0, 0, 0] + n * 0.15, BODY)
        s.take(box(sheet, None, (1.0, 0.5, 1.0), look="steel"), at=(x * 1.9, 10.35, 12.7), bone=BODY)
        # The leg posts stand between lugs.
        for y in (1, -1):
            for z in ((11.2, 14.5) if near else (12.9,)):
                lug = np.array([x * WAY[0], y * WAY[1], 0])
                s.take(box(sheet, None, (4.4, 2.2, 0.7 if near else 3.6), look="deep"), frame(lug, [-lug[1], lug[0], 0]), lug * 5.6 + [0, 0, z], BODY)
        if near:
            for dx in (-0.4, 0.4):
                s.take(box(sheet, None, (0.26, 0.32, 1.4), look="edge"), at=(x * 1.9 + dx, 10.75, 11.9), bone=BODY)
            s.take(box(sheet, None, (1.06, 0.32, 0.3), look="edge"), at=(x * 1.9, 10.75, 11.15), bone=BODY)
            for y, long in ((-5.6, 1.6), (3.6, 1.2)):
                s.take(box(sheet, None, (0.8, long, 0.5), look="deep", open_=(4,)), at=(x * 3.5, y, 16.15), bone=BODY)
        # Lamps, and exhausts at the tail.
        lamp = [(0.5, 0, "dark"), (0.5, 0.45, "edge"), (0.38, 0.5, "glass"), (0, 0.55, "glass")]
        s.take(lathe(sheet, lamp if near else lamp[1:], 8 if near else 5), AHEAD, (x * 1.9, 10.25, 13.75) if near else (x * 1.9, 9.9, 13.75), BODY)
        pipe = [(0.62, 0, "dark"), (0.62, 1.7, "edge"), (0.46, 1.75, "black"), (0.4, 1.0, "black"), (0, 1.0, "black")]
        s.take(lathe(sheet, pipe if near else pipe[:2] + [(0, 1.7, "black")], 9 if near else 5), AHEAD @ np.diag([1, 1, -1]), (x * 2.0, -9.1, 13.2), BODY)
    ring = [(2.9, 15.9, "dark"), (2.9, 16.45, "steel"), (2.6, 16.5, "black"), (2.6, 16.7, "black")]
    s.take(lathe(sheet, ring if near else ring[:1] + ring[3:], 14 if near else 8), at=(0, PIVOT[1], 0), bone=BODY)
    s.take(station(sheet, near), turned(2, -AIM), PIVOT)
    for k in range(4):
        s.take(leg(sheet, near, k))
    s.settle()
    return s


def side_ring(x, ahead, back, low, high):
    return np.array([(x, -back, low), (x, ahead, low), (x, ahead, high), (x, -back, high)])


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
        foot = np.eye(4) if feet is None else feet[k]
        a, c = (body @ [*hip, 1])[:3], (foot @ [*ankle, 1])[:3]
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


def step_(k, ahead=0.0, high=0.0, pitch=0.0, out=0.0, roll=0.0):
    """A foot off its place: moved, and turned about its ankle."""
    (_, _, ankle), d = leg_points(LEGS[k])
    return shift(*(d[:2] * out + [0, ahead]), high) @ about(ankle, 0, pitch) @ about(ankle, 1, roll)


def moves():
    rows, clips = [stand()], {}
    middle = np.array([0, 0, 12.5])

    def clip(name, count, pose, **more):
        clips[name] = {"first": len(rows), "count": count, **more}
        rows.extend(pose(k / (count if more.get("loop") else count - 1)) for k in range(count))

    def strike(t):
        # It squares up and sinks on its legs, then three rounds: each drives the gun back, and the hull after it down into the hind legs.
        aim = AIM * (ease(0, 0.24, t) - ease(0.76, 1, t))
        brace = ease(0.04, 0.3, t) - ease(0.72, 0.98, t)
        gun = push = 0.0
        for at, hard in ((0.35, 1.0), (0.46, 0.75), (0.57, 0.6)):
            if t >= at - 1e-6:
                gun = max(gun, np.interp(t, [at, at + 0.012, at + 0.10], [0.6, 1, 0]))
                x = t - at
                push += hard * min(x / 0.045, 1) * math.exp(-max(x - 0.045, 0) * 13) * math.cos(max(x - 0.045, 0) * 15)
        body = shift(0, 0.7 * brace - 1.9 * push, -1.3 * brace - 0.9 * abs(push)) @ about(middle, 0, -1.6 * brace + 5.2 * push)
        return stand(body, aim, 0.8 * push, 2.0 * gun)

    def fall(t):
        # The left fore leg gives way first and the hull pitches over it, then the others fold, one after another, until the belly strikes.
        go = [np.clip((t - at) / 0.42, 0, 1) ** 1.8 for at in (0.02, 0.24, 0.16, 0.34)]
        left, right, back, last = go
        hit = np.clip((t - 0.76) / 0.24, 0, 1)
        jolt = 0.9 * math.sin(hit * math.pi) * (1 - hit)
        low = -(2.6 * left + 1.8 * right + 1.5 * back + 0.9 * last) + jolt
        roll = 8 * left - 5.5 * right + 4.5 * back - 3 * last + 1.2 * jolt
        pitch = -8 * left - 3 * right + 4.5 * back + 3 * last
        body = shift(0.7 * left, 1.2 * left, low) @ about(middle, 1, roll) @ about(middle, 0, pitch)
        slide = [ease(0.05, 0.5, t), ease(0.3, 0.75, t), ease(0.2, 0.65, t), ease(0.4, 0.8, t)]
        feet = [step_(k, out=o * x, high=0.0) for k, (o, x) in enumerate(zip((1.3, 0.7, 0.8, 0.4), slide))]
        return stand(body, 20 * ease(0.2, 0.8, t), -11 * ease(0.1, 0.8, t) + 3 * jolt, 0, feet)

    def march(t):
        # The pads stand near the rim. A slightly narrower track gives room for the stroke without
        # drawing both pads of one side together under the hull as the march blends in or out.
        feet = []
        for k, (side, end) in enumerate(LEGS):
            phase = (t - LIFT[k]) % 1
            if phase < SWING:
                x = phase / SWING
                step = x + 0.3 * (ease(0, 1, x) - x)
                high = 4.5 * math.sin(math.pi * x) ** 1.3
                pitch = -14 * math.sin(math.tau * x)
            else:
                step = (1 - phase) / (1 - SWING)
                high = pitch = 0.
            feet.append(shift(-1.5 * side, 0, 0) @ step_(k, 7.8 * (step - 0.5) - 1.8 * end, high, pitch))
        # The hull rides up slightly between handovers. The gun stays trained on the target.
        t -= LIFT[0] - 0.25
        rise = math.cos(math.tau * t) ** 2
        nod = 0.8 * math.sin(2 * math.tau * t)
        body = shift(0, 0, 0.28 * rise) @ about(middle, 0, nod)
        return stand(body, lift=-nod, feet=feet)

    def idle(t):
        # It looks to one side, holds, then to the other, and the gun follows its eyes up and down.
        look = 10.5 * (ease(0.04, 0.2, t) - 2 * ease(0.4, 0.62, t) + ease(0.8, 0.98, t))
        return stand(np.eye(4), look, 2.2 * (ease(0.2, 0.34, t) - ease(0.6, 0.78, t)))

    clip("strike", 36, strike, hit=0.35, seconds=1.0)
    clip("fall", 30, fall, seconds=0.7)
    clip("march", 48, march, seconds=0.5, stride=62.354, loop=True)
    clip("idle", 24, idle, seconds=11.0, loop=True)
    return np.stack(rows).astype("<f4"), clips


# ---------------------------------------------------------------- the Combat Drone

SIZE = 17.5  # map units to a metre
DRONES = [np.array(p) for p in ((0.9, 7.2, 23.7), (7.0, -4.0, 27.9), (-6.9, -3.9, 25.8))]  # the middle of each one's propellers
HUB = 0.3285 * SIZE  # to the side, and ahead: its motors stand in a square
REACH = 0.2 * SIZE  # from a hub to a blade's tip


def drone(sheet, near, warhead):
    """One of them, in metres from the middle of its propellers. `warhead`: the armour-piercing round on its back, or the hood over the other."""
    s = Part(sheet)
    up = SIZE
    cut = 0.07 if near else 0
    big = lambda rings: [np.asarray(r) * up for r in rings]
    spun = lambda rings, sides: lathe(sheet, [(r * up, h * up, tone) for r, h, tone in rings], sides)
    at = lambda *p: np.array(p) * up
    s.take(loft(sheet, "deck", big([eight(-0.068, 0.092, 0.158, 0.168, 0.052), eight(-0.016, 0.100, 0.168, 0.178, 0.052)]), bevel=cut, look="shell+rivets", looks={k: "deep" for k in range(8)}))
    s.take(loft(sheet, "belly", big([eight(-0.088, 0.045, 0.060, 0.110, 0.02), eight(-0.060, 0.060, 0.080, 0.130, 0.02)]), look="dark", open_=(9,)))
    if warhead:
        s.take(loft(sheet, "back", big([eight(-0.020, 0.082, 0.040, 0.175, 0.03), eight(0.034, 0.075, 0.030, 0.170, 0.03), eight(0.074, 0.044, 0.010, 0.145, 0.018)]), bevel=cut, look="shell+rivets", open_=(16,)))
        shell = [(0.040, 0, "steel"), (0.040, 0.075, "black"), (0.052, 0.078, "black"), (0.052, 0.102, "black"), (0.044, 0.105, "deep"), (0.042, 0.125, "deep"), (0.024, 0.205, "amber"), (0.021, 0.216, "black"),
                 (0.018, 0.245, "black"), (0, 0.25, "black")]
        s.take(spun([(1.18 * r, h, tone) for r, h, tone in shell] if near else [(0.047, 0, "black"), (0.060, 0.09, "deep"), (0.030, 0.205, "amber"), (0.024, 0.216, "black"), (0, 0.25, "black")], 12 if near else 6), AHEAD, at(0, 0.02, 0.028))
    else:
        hood = big([eight(-0.020, 0.098, 0.164, 0.040, 0.038), eight(0.055, 0.094, 0.152, 0.042, 0.038), eight(0.106, 0.074, 0.114, 0.030, 0.030), eight(0.130, 0.048, 0.078, 0.010, 0.02)])
        s.take(loft(sheet, "hood", hood, bevel=cut, look="shell+rivets", open_=(24,)))
        s.take(loft(sheet, "tail", big([eight(-0.020, 0.078, -0.02, 0.175, 0.03), eight(0.040, 0.070, -0.02, 0.170, 0.03), eight(0.074, 0.044, -0.02, 0.145, 0.018)]), look="shell+vents", open_=(16,)))
    # Two small eyes under the front of the deck, and the camera on its yoke.
    for x in (-0.017, 0.017) if near else ():
        s.take(spun([(0.014, 0, "dark"), (0.014, 0.022, "glass"), (0, 0.026, "glass")], 7), AHEAD, at(x, 0.145, -0.072))
    look = turned(0, -14) @ AHEAD
    ball = [(0.020, -0.036, "dark"), (0.036, -0.018, "shell"), (0.040, 0.0, "shell"), (0.038, 0.022, "edge"), (0.030, 0.032, "black"), (0.022, 0.030, "violet"), (0.010, 0.036, "glass"), (0, 0.037, "glass")]
    if not near:
        ball = [ball[2], ball[3], (0.026, 0.034, "violet"), (0, 0.038, "glass")]
    # Far off it has no yoke, and sits up against the deck.
    s.take(spun(ball, 10 if near else 6), look, at(0, 0.112, -0.128 if near else -0.102))
    if near:
        s.take(box(sheet, None, at(0.092, 0.050, 0.030), look="dark"), at=at(0, 0.100, -0.078))
    for x in (-1, 1) if near else ():
        s.take(box(sheet, None, at(0.011, 0.034, 0.070), look="deep"), at=at(x * 0.044, 0.108, -0.112))
    for sx in (-1, 1):
        for sy in (-1, 1):
            # An arm: a stub of the deck, the hinge on which it folds, a round tube, and the motor on its end.
            a, b = at(sx * 0.060, sy * 0.095, -0.040), at(sx * HUB / up, sy * HUB / up, -0.040)
            along = frame(b - a, [-sy * sx, 1, 0] if sx > 0 else [sy, 1, 0])
            if along[2, 2] < 0:
                along = along @ np.diag([1, -1, -1])
            long = np.linalg.norm(b - a)
            stub = 0.105
            s.take(loft(sheet, "stub", [slab(0, 0.044 * up, -0.026 * up, 0.026 * up), slab(stub * up, 0.031 * up, -0.022 * up, 0.022 * up)], look="shell+rivets", open_=(4,)), along, a)
            pole = along @ np.array([[0, 0, 1], [1, 0, 0], [0, 1, 0]], float)
            tube = [(0.030, 0.100, "black"), (0.030, 0.150, "edge"), (0.022, 0.153, "shell"), (0.019, long / up, "shell")]
            tube = tube if near else [tube[0], tube[-1]]
            assert tube[0][1] < stub < tube[-1][1], "an arm does not reach into its stub"
            s.take(spun(tube, 8 if near else 4), pole, a)
            motor = [(0.014, -0.070, "dark"), (0.026, -0.065, "amber"), (0.026, -0.038, "steel"), (0.033, -0.034, "black"), (0.033, -0.012, "edge"), (0.028, -0.007, "steel"), (0.013, -0.005, "dark"), (0.013, 0.010, "steel"), (0, 0.012, "steel")]
            if not near:
                motor = [(0.026, -0.066, "amber"), motor[4], (0.013, 0.006, "steel"), (0, 0.010, "steel")]
            s.take(spun(motor, 8 if near else 5), at=at(sx * HUB / up, sy * HUB / up, 0))
            # A thin leg, down and out, with its clamp and foot.
            top, foot = at(sx * 0.074, sy * 0.105, -0.050), at(sx * 0.205, sy * 0.185, -0.277)
            way = (foot - top) / np.linalg.norm(foot - top)
            lean = frame(np.cross([0, 1, 0], way), np.cross(way, np.cross([0, 1, 0], way)))
            high = np.linalg.norm(foot - top) / up
            rod = [(0.020, 0, "dark"), (0.020, 0.040, "shell"), (0.0135, 0.043, "shell"), (0.0115, high - 0.012, "black"), (0.013, high - 0.010, "black"), (0.013, high, "black"), (0, high, "black")]
            s.take(spun(rod if near else [(0.016, 0, "shell"), (0.014, high, "shell")], 6 if near else 3), lean, top)
    s.settle()
    return s


def clearance(p):
    """How far the lowest of these corners is above what lies under it: the stone, or the ground beside it."""
    return (p[:, 2] - np.where(np.hypot(p[:, 0], p[:, 1]) < 20, STONE, 0)).min()


def swarm_moves(shapes):
    """The strike and the fall, a bone for each drone. Standing is the renderer's own (`flight.rs`). `shapes`: every corner of each drone, for what it lands on."""
    rows = [np.tile(np.eye(4), (4, 1, 1))]

    def pose(moves_):
        rows.append(np.stack([np.eye(4)] + [shift(*to) @ shift(*d) @ turn @ shift(*-d) for d, (to, turn) in zip(DRONES, moves_)]))

    def bent(pitch=0.0, roll=0.0, yaw=0.0):
        m = np.eye(4)
        m[:3, :3] = turned(2, yaw) @ turned(1, roll) @ turned(0, pitch)
        return m

    for k in range(36):
        # Each rears back a little, tips its nose down and darts, the leader first; then it checks itself and drops back.
        t, now = k / 35, []
        for n, late in enumerate((0.0, 0.05, 0.03)):
            rear = ease(0.02 + late, 0.16 + late, t) - ease(0.16 + late, 0.26 + late, t)
            dart = ease(0.15 + late, 0.35 + late, t) - ease(0.44 + late, 0.86, t)
            check = ease(0.46 + late, 0.6 + late, t) - ease(0.62 + late, 0.97, t)
            side = (0, 1, -1)[n]
            now.append(((-0.5 * side * dart, 5.2 * dart - 1.4 * rear, 0.9 * rear - 2.4 * dart + 0.5 * check), bent(8 * rear - 23 * dart + 12 * check, 5 * side * dart)))
        pose(now)
    for k in range(30):
        # Shot down one after another: each loses a motor, rolls towards it and spins to the ground.
        t, now = k / 29, []
        for (at, roll, pitch, yaw, side), d, shape in zip(((0.0, 52, -20, 75, 1.6), (0.14, -44, -28, -95, -2.2), (0.07, 38, 30, 60, -1.0)), DRONES, shapes):
            x = np.clip((t - at) / (0.80 - at * 0.6), 0, 1)
            land = np.clip((t - (at + 0.80 - at * 0.6)) / 0.14, 0, 1)
            bounce = 0.8 * math.sin(land * math.pi)

            def above(x):
                turn = bent(pitch * x ** 1.3, roll * ease(0, 0.8, x), yaw * x ** 1.5)
                return turn, clearance((shape - d) @ turn[:3, :3].T + d + [side * x, -0.12 * d[1] * x, 0])

            # It drops until its lowest corner lies on the stone, whichever that is as it turns.
            turn, room = above(x)
            now.append(((side * x, -0.12 * d[1] * x, bounce - min(above(1)[1] * x ** 2, room)), turn))
        pose(now)
    clips = {"strike": {"first": 1, "count": 36, "hit": 0.35, "seconds": 1.0}, "fall": {"first": 37, "count": 30, "seconds": 0.7}}
    return np.stack(rows)[:, :, :3].astype("<f4"), clips


def leaves(near):
    """The two blades of a propeller, across x: slim, as a carbon one is, widest a third of the way out at a
    twelfth of its span, with a narrow tip that droops. Thin on both faces."""
    out = [(0.007, 0.012), (0.035, 0.024), (0.065, 0.033), (0.130, 0.025), (0.188, 0.014), (0.200, 0.006)]
    out = out if near else [out[0], out[2], out[5]]
    rows = np.array([[(x, 0.45 * w + 0.010 * math.sin(x * 14), 0.0052), (x, -0.55 * w + 0.010 * math.sin(x * 14), 0.0014)] for x, w in out]) * SIZE
    p, f = rows.reshape(-1, 3), []
    for k in range(len(out) - 1):
        a, b, c, d = 2 * k, 2 * k + 1, 2 * k + 2, 2 * k + 3
        f += [(a, b, c), (b, d, c)]
    f = np.array(f)
    n = np.cross(p[f[:, 1]] - p[f[:, 0]], p[f[:, 2]] - p[f[:, 0]])
    f[n[:, 2] < 0] = f[n[:, 2] < 0][:, ::-1]
    both = np.concatenate([p, p @ np.diag([-1, -1, 1])])
    return both, np.concatenate([f, f + len(p)])


# ---------------------------------------------------------------- paint

def coat(shape, rng, tone):
    c = np.tile(np.asarray(tone, float), (*shape, 1))
    c = mix(c, WORN, (noise(shape, 26, rng) - 0.55) * 0.55)
    c = mix(c, GRIT, (0.5 - noise(shape, 17, rng)) * 0.9)
    c *= (0.92 + 0.16 * noise(shape, 4, rng))[..., None]
    return mix(c, RUST, np.clip(noise(shape, 2.2, rng) * noise(shape, 14, rng) - 0.5, 0, 1) * 2)


def paint(sheet, stone, solid, cell, rivet, own=()):
    """The whole picture. `own` are tones of this machine alone, plain ones. `solid` throws the painted shadows. `rivet` is how far apart rivets stand, in map units."""
    rng = np.random.default_rng(3707)
    out = np.tile(np.array(TONES["plate"][0], float) * 0.7, (SHEET[1], SHEET[0], 1))
    out[0:256, 512:768] = stone
    for tone, (color, _) in TONES.items():
        x, y = tile(tone).astype(int)
        soft = tone in ("glass", "violet", "black")
        out[y - 1:y + TILE + 1, x - 1:x + TILE + 1] = np.array(color, float) if soft else coat((TILE + 2, TILE + 2), rng, color)
    for tone in own:
        x, y = tile(tone).astype(int)
        out[y - 1:y + TILE + 1, x - 1:x + TILE + 1] = own[tone][0]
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

OLD = np.array([(2.15, 7.1), (6.45, -7.0), (-6.25, -4.0)])  # where the first pack's rods stood
ROD = np.array([0, -0.4, -1.15])  # from the middle of the propellers to where the rod ends, inside the belly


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
    v = v[own]
    if unit == "drones":
        # Each rod goes to its drone's new place.
        rod = v["x"][:, 1] == 200
        whose = np.hypot(*(v["p"][rod][:, None, :2] - OLD).transpose(2, 0, 1)).argmin(1)
        p, high = v["p"][rod], v["p"][rod][:, 2] > 20
        for n, d in enumerate(DRONES):
            for top in (True, False):
                k = (whose == n) & (high == top)
                assert k.sum() == 8
                to = d + ROD if top else np.array([*(0.8 * d[:2]), STONE])
                p[k] += to - (p[k].max(0) + p[k].min(0)) / 2
        v["p"][rod] = np.round(p, 3)
    return v, new[f]


def blades(k):
    """Every drone's propellers, each on its drone's bone."""
    p, f = leaves(k == 0)
    corners, faces, bones = [], [], []
    for n, d in enumerate(DRONES):
        for j, (x, y) in enumerate((a, b) for a in (-1, 1) for b in (-1, 1)):
            v = np.zeros(len(p), CORNER)
            v["p"] = np.round(p @ turned(2, 25 + 70 * j + 40 * n).T + d + [x * HUB, y * HUB, 0], 3)
            v["n"][:, 2:] = 127, 124
            v["uv"] = np.round((tile("blade") + 8 + (p[:, :2] * 9) % 40) / SHEET * 65535)
            v["x"][:, 1] = SWARM["blade"][1]
            faces.append(f[:, ::-1] + sum(map(len, corners)))
            corners.append(v)
            bones.append(np.full(len(p), 1 + n, "i4"))
    return np.concatenate(corners), np.concatenate(faces), np.concatenate(bones)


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
    bone = np.concatenate([np.broadcast_to(r[5], 3) for r in part.rows]).astype("i4")
    whole = np.zeros(len(c), [("c", CORNER), ("b", "i4")])
    whole["c"], whole["b"] = c, bone
    _, first, back = np.unique(whole.view([("raw", f"V{whole.itemsize}")]).reshape(-1), return_index=True, return_inverse=True)
    order = np.argsort(first, kind="stable")
    rank = np.empty(len(first), int)
    rank[order] = np.arange(len(first))
    tris = rank[back.reshape(-1)].reshape(-1, 3)[:, ::-1]
    tris = tris[(tris[:, 0] != tris[:, 1]) & (tris[:, 1] != tris[:, 2]) & (tris[:, 0] != tris[:, 2])]
    corners, faces = [v0, c[first[order]]], [f0, tris + len(v0)]
    bones = [np.zeros(len(v0), "i4"), bone[first[order]]]
    if extra:
        corners.append(extra[0])
        faces.append(extra[1] + sum(map(len, corners[:-1])))
        bones.append(extra[2])
    corners, bones = np.concatenate(corners), np.concatenate(bones)
    hold = np.zeros(len(corners), HOLD)
    # A ram's corner hangs on two bones: the first, 256 times the second, and 65536 times the second's share of 255.
    hold["b"][:, 0], hold["b"][:, 1], hold["s"][:, 1] = bones % 256, bones // 256 % 256, bones // 65536
    hold["s"][:, 0] = 255 - hold["s"][:, 1]
    assert len(corners) < 65536
    return corners, np.concatenate(faces).astype("<u2"), hold


def motors(part, k):
    """The middle of each motor of a drone as built: the tip of its shaft, the highest point out on that arm. Each propeller turns about it."""
    p = np.concatenate([r[0] for r in part.rows])
    p = p[np.hypot(p[:, 0], p[:, 1]) > 0.3 * SIZE]
    ways = [(a, b) for a in (-1, 1) for b in (-1, 1)]
    found = []
    for way in ways:
        own = p[(p[:, :2] * way > 0).all(1)]
        found.append(own[own[:, 2].argmax(), :2])
    v, _, bone = blades(k)
    for n, d in enumerate(DRONES):
        axes = v["p"][bone == n + 1].reshape(4, -1, 3).mean(1) - d
        assert abs(axes[:, :2] - found).max() < 0.01, "a propeller does not turn on its motor"
    return np.array(found)


def likeness(unit, sheet, near):
    """Measure the full model and hold it to the real machines in `robots-parts.json`."""
    names = {k: name for name, k in sheet.names.items()}

    def spread(rows, axis):
        p = np.concatenate([r[0] for r in rows])[:, axis]
        return p.max() - p.min()

    if unit == "walker":
        hip, knee, ankle = (np.array(p) for p in (HIP, KNEE, ANKLE))
        turn = turned(2, -AIM)
        own = [((p - PIVOT) @ turn, names.get(chart, (None,))[0], bone) for p, _, _, chart, _, bone in near.rows if np.isscalar(bone) and bone in (TURRET, GUN)]
        # As its maker does, without gun and ammunition.
        frame_ = [r for r in own if r[1] in ("table", "cheek1", "cheek-1", "sight")]
        found = {
            "shin to thigh": math.hypot(*(knee - [ankle[0], 0])) / math.hypot(*(knee - hip)), "station length": spread(frame_, 1) / STATION,
            "station width": spread(frame_, 0) / STATION, "station height": max(r[0][:, 2].max() for r in frame_) / STATION, "gun length": spread([r for r in own if r[2] == GUN], 1) / STATION,
        }
    else:
        round_, hood = near[1].rows, near[0].rows
        found = {
            "length": spread(round_, 1) / SIZE, "width": spread(round_, 0) / SIZE, "height": spread(hood, 2) / SIZE, "between motors": max(np.ptp(motors(part, 0), axis=0).max() for part in near) / SIZE,
            "propeller": 2 * np.abs(leaves(True)[0][:, 0]).max() / SIZE,
        }
    real = json.loads(Path(__file__).with_name("robots-parts.json").read_text())[{"walker": "hunter-killer", "drones": "combat-drone"}[unit]]["real"]
    assert found.keys() == real.keys()
    for name, value in found.items():
        print(f"  {name}: {value:.3f}, really {real[name]:.3f} ({value / real[name] - 1:+.1%})")
        assert abs(value / real[name] - 1) < 0.05, f"the {name} is not that of the real machine"


def sound(unit, poses, clips, corners, holds):
    """What must hold in every row: the pads that carry weight lie flat, and each rod ends inside its drone."""
    if unit == "walker":
        still = np.eye(3, 4)
        for name in ("strike", "idle", "march"):
            rows = poses[clips[name]["first"]:][:clips[name]["count"]]
            feet = rows[:, 6::3]
            if name != "march":
                assert np.abs(feet - still).max() < 1e-6, f"a foot slides in its {name}"
                continue
            center = rows[:, BODY] @ [0, 0, 12.5 + STONE, 1]
            assert np.abs(center[:, 2] - (12.5 + STONE)).max() < 0.3, "the hull dips or bounces"
            # At every handover one diagonal pair must stay flat across the gap between rows.
            down = np.abs(feet[:, :, 2, 3]) < 1e-6
            assert np.array_equal(down, down[:, ::-1]), "opposite feet must lift together"
            assert ((down & np.roll(down, -1, axis=0)).sum(1) >= 2).all(), "the hull loses support"
            assert np.allclose(feet[down, :, :3], still[:, :3]), "a loaded foot tips"
            for k, start in enumerate(LIFT):
                phase = (np.arange(len(rows)) - round(start * len(rows))) % len(rows)
                assert np.array_equal(down[:, k], (phase == 0) | (phase >= SWING * len(rows))), "a foot misses its beat"
                ankle = leg_points(LEGS[k])[0][-1] + [0, 0, STONE]
                height = (feet[:, k] @ [*ankle, 1])[:, 2] - ankle[2]
                assert height.max() > 4 and height.min() > -1e-5, "a pad drags or sinks"
                y = feet[:, k, 1, 3]
                support = down[:, k] & np.roll(down[:, k], -1)
                back = (y - np.roll(y, -1))[support]
                assert back.sum() > 7 and back.min() > 0, "a supporting pad must sweep back"
        # Each limb still meets the next one: hip to hull, knee to thigh, ankle to foot.
        for k, one in enumerate(LEGS):
            points = [np.append(p + [0, 0, STONE], 1) for p in leg_points(one)[0]]
            for p, a, b in zip(points, (BODY, 4 + 3 * k, 5 + 3 * k), (4 + 3 * k, 5 + 3 * k, 6 + 3 * k)):
                assert abs(poses[:, a] @ p - poses[:, b] @ p).max() < 0.02, "a joint comes apart"
        return
    for v, h in zip(corners, holds):
        rods = (v["p"][:, 2] > 20) & (v["uv"][:, 0] / 65535 * SHEET[0] >= 512) & (v["x"][:, 1] == 200)
        assert rods.sum() == 24 and (h["b"][rods, 0] > 0).all(), "a rod lets go of its drone"
        for row in poses[clips["fall"]["first"]:][:clips["fall"]["count"]]:
            for n in (1, 2, 3):
                assert clearance(v["p"][(h["b"][:, 0] == n) & ~rods] @ row[n, :, :3].T + row[n, :, 3]) > -0.01, "a drone falls into the stone"
        for d in DRONES:
            near = v["p"][rods] - d
            near = near[np.hypot(near[:, 0], near[:, 1]) < 1]
            assert len(near) == 8 and (abs(near[:, :2]) < 0.8).all() and (near[:, 2] < 0).all() and (near[:, 2] > -2.7).all(), "a rod misses its drone"
            for x, y in ((a, b) for a in (-1, 1) for b in (-1, 1)):
                p = v["p"] - (d + [x * HUB, y * HUB, 0])
                blade = v["uv"] / 65535 * SHEET - tile("blade")
                blade = ((blade > 0) & (blade < TILE)).all(1)
                root = np.hypot(p[:, 0], p[:, 1]) < 0.75
                shaft = p[root & ~blade & (p[:, 2] < 1)]
                assert shaft[:, 2].max() > p[root & blade][:, 2].max() - 0.02, "a propeller floats over its motor"
                # The leaf on either side reaches into the shaft, past its flat sides.
                wide = np.hypot(*shaft[shaft[:, 2] > 0][:, :2].T).max() * math.cos(math.pi / 5) - 0.01
                inner = p[root & blade & (np.hypot(p[:, 0], p[:, 1]) < wide)][:, :2]
                assert len(inner) and (inner @ inner.T).min() < 0, "a propeller misses its shaft"


def build(unit):
    old = json.loads(source(unit, "manifest.json"))
    sheet = Sheet(8.4 if unit == "walker" else 23.0)
    parts, extras = [], [None, None]
    for near in (True, False):
        parts.append(walker(sheet, near) if unit == "walker" else [drone(sheet, near, warhead) for warhead in (False, True)])
    solid = np.stack([r[0] for r in (parts[0].rows if unit == "walker" else parts[0][0].rows)])
    ground = np.array([[(-20, -20, 0), (20, -20, 0), (20, 20, 0)], [(-20, -20, 0), (20, 20, 0), (-20, 20, 0)]], float)
    print(unit, "sheet used down to", sheet.pack(), "of 512")
    likeness(unit, sheet, parts[0])
    if unit == "drones":
        for part in parts[1]:
            motors(part, 1)
    picture = np.asarray(Image.open(BytesIO(source(unit, "paint.webp"))).convert("RGB"), float)[0:256, 512:768]
    if unit == "walker":
        image = paint(sheet, picture, np.concatenate([solid, ground]), 0.2, 1.8)
        poses, clips = moves()
        for s in parts:
            s.rows = [(r[0] + [0, 0, STONE], *r[1:]) for r in s.rows]
    else:
        image = paint(sheet, picture, solid, 0.1, 0.62, SWARM)
        parts = [Part(sheet).take(s[1], at=DRONES[0], bone=1).take(s[0], at=DRONES[1], bone=2).take(s[0], at=DRONES[2], bone=3) for s in parts]
        extras = [blades(0), blades(1)]
        whole = [(np.concatenate([r[0] for r in s.rows]), np.repeat([r[5] for r in s.rows], 3)) for s in parts] + [(v["p"], bone) for v, _, bone in extras]
        poses, clips = swarm_moves([np.concatenate([p[bone == n] for p, bone in whole]) for n in (1, 2, 3)])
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
            h["b"][rods, 0] = 1 + np.hypot(*(v0["p"][rods][:, None, :2] - [d[:2] for d in DRONES]).transpose(2, 0, 1)).argmin(1)
        levels.append({"corners": [sum(map(len, corners)), len(v)], "indices": [sum(a.size for a in order), int(i.size)]})
        corners.append(v)
        order.append(i)
        holds.append(h)
    sound(unit, poses, clips, corners, holds)
    near_, far = (one["indices"][1] // 3 for one in levels)
    assert near_ <= 6500 and far <= {"walker": 2400, "drones": 1500}[unit], f"too many triangles: {near_} and {far}"
    p = np.concatenate(corners)["p"]
    files = {
        "mesh.i": b"".join(a.tobytes() for a in order), "mesh.v": b"".join(a.tobytes() for a in corners), "paint.webp": data.getvalue(),
        "poses.f32": poses.tobytes(), "skin.v": b"".join(a.tobytes() for a in holds),
    }
    manifest = {**old, "bones": poses.shape[1], "poses": len(poses), "clips": clips}
    if unit == "walker":
        manifest["gait"] = {"cycles": 1, "passes": True, "feet": [
            {"bones": [4 + 3 * k, 5 + 3 * k, 6 + 3 * k], "lift": start, "swing": SWING} for k, start in enumerate(LIFT)
        ]}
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
