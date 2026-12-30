#!/usr/bin/env python3
"""Build the 3D map's Main Battle Tank and Autonomous Armour: `assets/tabletop/unit-{main-battle-tank,autonomous-armour}/`.

    python3 tools/art/tabletop/units/armour_modern.py            write both packs
    python3 tools/art/tabletop/units/armour_modern.py --check    rebuild them in memory and compare every file
    ... [main-battle-tank] [--out DIR] [--draft]                 one of them, elsewhere, or quickly with rough shadows

Needs NumPy and Pillow. Every surface and colour is a number in this file; the paintings were only looked at. The stone and the
shadow sums come from the Tank's builder (`../tank/build.py`).

Each is modelled on one real vehicle, in its own metres: x to its left, y ahead from its tail, z up from the ground. `armour_modern-parts.json`
holds the published sizes with their sources, and every build is held to them.

Large flat plates have a picture each (`Vehicle.plate`): `Sheet` lays them out, and paints each from its own place in space, so its
seams, bolts, dirt, worn edges and soft shadows fit the shape. Small parts share worn pictures by their proportions (`SKINS`).

Bones: stone, hull, turret, gun, two loose parts, then the wheels of the left side, those of the right, and the two belts. The game turns
the wheels and slides the belts' paint by the ground covered (`gait` in the manifest), so no clip does.
"""
import argparse
import hashlib
import json
import math
import sys
from contextlib import contextmanager
from io import BytesIO
from pathlib import Path

import numpy as np
from PIL import Image

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path.insert(0, str(HERE.parent / "tank"))
import build as tank  # noqa: E402
from build import AHEAD, FAR, NEAR, OUT, STONE, WHOLE, Solid, lathe, line, mix, noise, turned  # noqa: E402

SIZE = (1024, 1024)
QUALITY = 88
UP = np.eye(3)
TAG = 2000.0  # a corner's place is its picture's number times this, plus the place on that picture in pixels
STONE_BONE, HULL, TURRET, GUN, LOOSE, OTHER, RUNNING = range(7)


def rgb(*c):
    return np.array(c, float)


# `metre` is map units to a metre, `middle` what lies over the middle of the stone, `scale` pixels to a map unit.
LOOK = {
    # Pale olive drab with a charcoal gun and pale canvas, after its painting; greyer than the Tank.
    "main-battle-tank": dict(metre=4.55, middle=4.06, scale=13.5, tone=rgb(121, 115, 84), pale=rgb(190, 181, 141), deep=rgb(42, 37, 27), sun=1.32,
                             gun=rgb(58, 57, 51), canvas=rgb(150, 131, 94), steel=rgb(74, 68, 60)),
    # Grey-green, brown only where it is dirty, on rubber belts.
    "autonomous-armour": dict(metre=5.5, middle=3.0, scale=13.5, tone=rgb(101, 106, 84), pale=rgb(178, 182, 156), deep=rgb(32, 34, 28), sun=1.32,
                              gun=rgb(50, 52, 47), canvas=rgb(84, 86, 78), steel=rgb(58, 55, 51)),
}
RUST, MUD, SOOT = rgb(124, 84, 54), rgb(116, 97, 70), rgb(24, 23, 21)

# The pictures small parts share: width over height, for faces that look up and for sides.
SHAPES = {"flat": (72, 18), "wide": (46, 28), "even": (32, 32), "tall": (18, 44)}
SKINS = ("hull", "dark", "canvas")


# ---------------------------------------------------------------- the sheet

class Sheet:
    """Every picture of one vehicle: size in pixels and how to paint it. `lay` finds the places."""

    def __init__(self, look):
        self.look, self.names, self.size, self.how, self.box = look, {}, [], [], []

    def add(self, name, w, h, how):
        if name not in self.names:
            self.names[name] = len(self.size)
            self.size.append((int(math.ceil(w)), int(math.ceil(h))))
            self.how.append(how)
        return self.names[name]

    def at(self, name, x, y):
        k = self.names[name]
        w, h = self.size[k]
        return np.stack([np.clip(x, 0.6, w - 0.6) + TAG * (k + 1), np.clip(y, 0.6, h - 0.6)], -1)

    def lay(self):
        """Rows of falling height, first beside the stone's picture and below it, then on the left."""
        self.box = [None] * len(self.size)
        areas = [[0, 0, 768, 1024, 0, 0, 0], [768, 256, 1024, 1024, 768, 256, 0]]  # left, top, right, foot, x, y, height of the row
        for k in sorted(range(len(self.size)), key=lambda k: (-self.size[k][1], -self.size[k][0], k)):
            w, h = self.size[k][0] + 4, self.size[k][1] + 4
            for a in areas:
                x, y, row = a[4:]
                if x + w > a[2]:
                    x, y, row = a[0], y + row, 0
                if x + w <= a[2] and y + h <= a[3]:
                    self.box[k] = (x + 2, y + 2)
                    a[4:] = x + w, y, max(row, h)
                    break
            assert self.box[k], f"no room for picture {k} of {len(self.size)}; lower the scale"

    def place(self, uv):
        k = (uv[..., 0] // TAG).astype(int) - 1
        return np.asarray(self.box, float)[k] + np.stack([uv[..., 0] % TAG, uv[..., 1]], -1)

    def paint(self, free):
        rng = np.random.default_rng(3707)
        out = np.tile(self.look["tone"] * 0.7, (SIZE[1], SIZE[0], 1))
        out[0:256, 768:1024] = np.asarray(Image.open(tank.KEPT / "stone.png").convert("RGB"), float)
        for (w, h), (x, y), how in zip(self.size, self.box, self.how):
            X, Y = np.meshgrid(np.arange(w) + 0.5, np.arange(h) + 0.5)
            out[y - 2:y + h + 2, x - 2:x + w + 2] = np.pad(how(X, Y, rng, free), ((2, 2), (2, 2), (0, 0)), "edge")
        return Image.fromarray(np.clip(out + 0.5, 0, 255).astype("u1"))


def coat(shape, rng, tone, look, wear=1.0):
    """Brushed paint: soft light and dark, fine brush marks, a few chips."""
    c = np.tile(np.asarray(tone, float), (*shape, 1))
    c = mix(c, look["pale"], (noise(shape, 30, rng) - 0.55) * 0.55)
    c = mix(c, look["deep"], (0.45 - noise(shape, 21, rng)) * 0.7)
    c *= (0.92 + 0.12 * noise(shape, 5, rng) + 0.06 * noise(shape, 1.6, rng))[..., None]
    return mix(c, RUST, np.clip(noise(shape, 1.7, rng) * noise(shape, 15, rng) - 0.56, 0, 1) * 2.5 * wear)


def skin(look, name, side):
    """A small part's face: worn along its edges, and on a side darker toward its foot."""
    def how(X, Y, rng, free):
        h, w = X.shape
        c = coat(X.shape, rng, {"hull": look["tone"] * 1.04, "dark": look["gun"], "canvas": look["canvas"]}[name], look, name == "hull")
        rim = np.minimum(np.minimum(X, w - X), Y if side else np.minimum(Y, h - Y))
        if name == "canvas":
            fold = np.sin(X * 0.55 + 3 * noise(X.shape, 9, rng)) * 0.5 + 0.5
            c = mix(c, look["deep"], fold ** 3 * 0.35)
        c = mix(c, look["pale"], line(rim - 0.6, 0.6, 0.9) * (0.15 + 0.7 * noise(X.shape, 4, rng)) * (0.4 if name == "canvas" else 0.75))
        return c * ((1 - 0.42 * Y / h) if side else np.full(X.shape, look["sun"]))[..., None]
    return how


def tube_picture(look, tone):
    """Along the tube, and from its top to its underside."""
    def how(X, Y, rng, free):
        up = 1 - 2 * Y / X.shape[0]
        c = coat(X.shape, rng, tone, look, 0.4)
        c = mix(c, look["pale"], np.clip(up * 1.3 - 0.1, 0, 1) * 0.28)
        return c * (1 - 0.4 * np.clip(-up * 1.6, 0, 1))[..., None]
    return how


def wheel_picture(look, tyre, holes, bolts, patch=True):
    """A wheel from outside. One muddy patch shows that it turns."""
    def how(X, Y, rng, free):
        half = X.shape[0] / 2
        dx, dy = (X - half) / (half - 1), (Y - half) / (half - 1)
        r, a = np.hypot(dx, dy), np.arctan2(dy, dx)
        c = coat(X.shape, rng, look["tone"] * 0.95, look)
        # A lit lip, a dark dish, a lit hub: these make a wheel at any size.
        c = mix(c, look["deep"], np.clip(1 - np.abs(r - 0.52) / 0.2, 0, 1) * 0.8)
        c = mix(c, look["pale"], line((r - tyre + 0.09) * half, 0.9, 1.5) * 0.45)
        c = mix(c, look["pale"], line((r - 0.27) * half, 0.8, 1.4) * 0.35)
        if holes:
            gap = np.abs((a * holes / math.tau) % 1 - 0.5) * math.tau / holes * 0.62
            c = mix(c, SOOT, np.clip((0.11 - np.hypot(gap, (r - 0.62) * 0.8)) * 18, 0, 1) * 0.9)
        nuts = np.hypot(((a * bolts / math.tau) % 1 - 0.5) * math.tau / bolts * 0.36, r - 0.36) * half
        c = mix(c, look["deep"], line(nuts, 1.3) * 0.7)
        c = mix(c, look["pale"], line(nuts, 0.6) * 0.8)
        rubber = mix(np.tile(look["steel"] * 0.6, (*X.shape, 1)), MUD, noise(X.shape, 5, rng) * 0.4)
        c = mix(c, rubber, np.clip((r - tyre) * half, 0, 1))
        if patch:
            c = mix(c, MUD, np.clip(np.cos(a - 0.6) * 1.4 - 0.35, 0, 1) * np.clip(r * 1.5 - 0.2, 0, 1) * (0.45 + 0.5 * noise(X.shape, 5, rng)))
            c = mix(c, look["pale"], np.clip(np.cos(a + 2.4) * 2 - 1.2, 0, 1) * np.clip(1 - np.abs(r - 0.55) * 4, 0, 1) * 0.35)
        else:
            c = mix(c, MUD, 0.22)
        return c
    return how


def tread_picture(look, kind, rubber):
    """A strip of belt, every link the same: from outside with its pads, their bevel, or the edge."""
    def how(X, Y, rng, free):
        h, w = X.shape
        X, Y = X[:, :LINK], Y[:, :LINK]
        at = X / LINK - 0.5
        c = np.tile(look["steel"] * (0.62 if kind == "padside" else 0.92), (*X.shape, 1))
        c = mix(c, MUD, np.clip(0.2 + 0.5 * noise(X.shape, 6, rng), 0, 0.7))
        c = mix(c, SOOT, np.clip((np.abs(at) - 0.36) * 9, 0, 1) * 0.9)
        if kind == "tread":
            c = mix(c, look["pale"], line((np.abs(at) - 0.3) * LINK, 0.7) * 0.5)
            if not rubber:
                c = mix(c, SOOT, np.maximum(line(Y - h / 2, 1.8), line(np.minimum(Y, h - Y) - h * 0.13, 0.9)) * 0.75)
        elif kind == "edge":
            c = mix(c, look["pale"], line(np.hypot(at * LINK, Y - h / 2) - h * 0.2, 0.7) * 0.4)
        return np.tile(c, (1, w // LINK, 1))
    return how


# ---------------------------------------------------------------- shapes

class Vehicle:
    """One copy of one vehicle, at one fineness. Places and sizes come in metres and are kept in map units from the stone's top."""

    def __init__(self, sheet, fine):
        self.sheet, self.look, self.fine = sheet, sheet.look, fine
        self.k = self.look["metre"]
        self.solids, self.names, self.bone, self.name = [], [], HULL, ""
        self.wheels, self.hidden = [], None

    def put(self, solid, bone=None):
        self.solids.append((self.bone if bone is None else bone, self.name, solid))

    @contextmanager
    def on(self, bone=None, name=None):
        was = self.bone, self.name
        self.bone, self.name = self.bone if bone is None else bone, name or self.name
        yield
        self.bone, self.name = was

    def map(self, p):
        return (np.asarray(p, float) - [0, self.look["middle"], 0]) * self.k

    # ---- plates
    def plate(self, name, pts, out, marks=(), pair=False, shade=1.0, exposed=False):
        """A flat plate with a picture of its own. `pts` go round it; `out` is about the way it faces. `pair` adds the other side."""
        assert name not in self.sheet.shared, f"{name} is already a picture that parts share"
        p = self.map(pts)
        n = sum(np.cross(p[i] - p[0], p[i + 1] - p[0]) for i in range(1, len(p) - 1))
        n /= np.linalg.norm(n)
        if n @ np.asarray(out, float) < 0:
            p, n = p[::-1], -n
        # Across the picture runs the vehicle's length on its sides, its width on the rest; down the picture runs downhill.
        u = np.array([0, 1.0, 0]) if abs(n[0]) > 0.6 else np.array([1.0, 0, 0])
        u = u - n * (u @ n)
        u /= np.linalg.norm(u)
        v = np.cross(n, u)
        v = -v if v[2] > 1e-6 else v
        flat = np.stack([p @ u, p @ v], -1)
        low = flat.min(0)
        k = self.look["scale"]
        size = (flat.max(0) - low) * k + 4
        poly = (flat - low) * k + 2
        at = p.mean(0) - n * 0

        def place(X, Y):
            a, b = (X - 2) / k + low[0], (Y - 2) / k + low[1]
            return a[..., None] * u + b[..., None] * v + n * (at @ n)

        def pixel(q):
            q = self.map(q)
            return (np.array([q @ u, q @ v]) - low) * k + 2
        self.sheet.add(name, *size, lambda X, Y, rng, free: self.painted(X, Y, rng, None if exposed else free, place, pixel, poly, n, marks, shade))
        uv = self.sheet.at(name, *poly.T)
        f = [(0, i, i + 1) for i in range(1, len(p) - 1)]
        one = Solid()
        one.mesh(p, f, uv, 25)
        self.put(one)
        if pair:
            two = Solid()
            two.take(one, mirror=True)
            self.put(two)

    def painted(self, X, Y, rng, free, place, pixel, poly, n, marks, shade):
        look, k = self.look, self.look["scale"]
        c = coat(X.shape, rng, look["tone"], look)
        p = place(X, Y)
        # How far inside its outline a pixel lies.
        inside = np.full(X.shape, 1e9)
        for a, b in zip(poly, np.roll(poly, -1, 0)):
            d = b - a
            t = np.clip(((X - a[0]) * d[0] + (Y - a[1]) * d[1]) / max(d @ d, 1e-9), 0, 1)
            inside = np.minimum(inside, np.hypot(X - a[0] - t * d[0], Y - a[1] - t * d[1]))
        c = mix(c, MUD, np.clip((7.5 - p[..., 2]) / 4.5, 0, 1) * (0.25 + 0.6 * noise(X.shape, 9, rng)))
        if n[2] < 0.75:  # rain carries the dirt down
            c = mix(c, look["deep"], (np.tile(noise((1, X.shape[1]), 7, rng), (X.shape[0], 1)) - 0.6) * np.clip(1.6 * noise(X.shape, 20, rng) - 0.4, 0, 1) * 0.9)
        for mark in marks:
            c = mark(c, X, Y, pixel, k, look)
        c = mix(c, look["pale"], line(inside - 0.9, 0.7, 1.1) * np.clip(1.7 * noise(X.shape, 9, rng) - 0.45, 0, 1) * 0.6)
        if free is not None:
            c *= (0.42 + 0.58 * free(p, np.broadcast_to(n, p.shape)) ** 0.8)[..., None]
        return c * (shade * (1 + (look["sun"] - 1) * np.clip((n[2] - 0.3) / 0.6, 0, 1)))

    # ---- small parts
    def hexa(self, p, skin="hull", front=None):
        """A six-sided part from its foot (four corners round) and its top (four over them). The foot stays open. `front` is the
        skin of the side between the first two corners."""
        p = self.map(p)
        s, mid = Solid(), p.mean(0)
        for i, ring in enumerate([(4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)]):
            q = p[list(ring)]
            name = front if front and i == 1 else skin
            n = np.cross(q[2] - q[0], q[3] - q[1])
            if n @ (q.mean(0) - mid) < 0:
                q, n = q[::-1], -n
            n = n / max(np.linalg.norm(n), 1e-9)
            side = n[2] < 0.6
            long = np.linalg.norm(np.roll(q, -1, 0) - q, axis=1)
            # The first edge is the foot of a side, or the longer way over a top.
            first = min(range(4), key=lambda j: (q[j] + q[(j + 1) % 4])[2]) if side else int(long[1] > long[0])
            q = np.roll(q, -first, 0)
            long = np.roll(long, -first)
            way = max(long[0], 1e-6) / max(long[1], 1e-6)
            shape = "flat" if way > 2.7 else "wide" if way > 1.25 else "even" if way > 0.7 else "tall"
            shape = f"{name}-{shape}-{'side' if side else 'top'}"
            if name == "glass":
                shape = "glass"
            w, h = self.sheet.size[self.sheet.names[shape]]
            uv = self.sheet.at(shape, np.array([0.8, w - 0.8, w - 0.8, 0.8]), np.array([h - 0.8, h - 0.8, 0.8, 0.8]))
            s.add(q[[[0, 1, 2], [0, 2, 3]]], uv[[[0, 1, 2], [0, 2, 3]]], np.broadcast_to(n, (2, 3, 3)), 150 if name == "glass" else 45)
        self.put(s)

    def box(self, size, at, turn=UP, skin="hull", top=(1, 1), front=None, pair=False):
        """A box by its middle. `top` narrows its top; its first side looks ahead."""
        x, y, z = np.asarray(size, float) / 2
        ring = np.array([(1, 1), (-1, 1), (-1, -1), (1, -1)])
        p = np.concatenate([np.column_stack([ring * (x, y), np.full(4, -z)]), np.column_stack([ring * (x, y) * top, np.full(4, z)])])
        p = p @ np.asarray(turn).T + at
        self.hexa(p, skin, front)
        if pair:
            self.hexa(p * [-1, 1, 1], skin, front)

    def tube(self, rings, sides, at, turn=AHEAD, picture="gun", crease=40, pair=False):
        """Rings of (radius, how far along), round an axis; AHEAD unless turned."""
        w, h = self.sheet.size[self.sheet.names[picture]]
        rings = [(r * self.k, b * self.k) for r, b in rings]
        far = max(abs(b) for _, b in rings) or 1
        ways = np.asarray(turn)

        def uv(v):
            up = (v[:, :2] @ ways[2, :2]) / np.maximum(np.hypot(v[:, 0], v[:, 1]), 1e-6)
            if abs(ways[2, 2]) > 0.9:  # upright: lit from the side, so only its top is pale
                up = np.where(v[:, 2] > rings[-1][1] - 1e-6, 0.9, 0.1)
            return self.sheet.at(picture, (v[:, 2] / far * 0.5 + 0.5) * w, (1 - up * 0.92) / 2 * h)
        one = Solid()
        one.take(lathe(rings, sides, uv=uv, crease=crease), ways, self.map(at))
        self.put(one)
        if pair:
            two = Solid()
            two.take(one, mirror=True)
            self.put(two)

    def disc(self, picture, r, sides, at, turn=OUT, dish=0.0, pair=False):
        """A round picture, its middle `dish` above its rim."""
        w = self.sheet.size[self.sheet.names[picture]][0]
        r, dish = r * self.k, dish * self.k

        def uv(v):
            return self.sheet.at(picture, w / 2 + v[:, 0] / r * (w / 2 - 1), w / 2 + v[:, 1] / r * (w / 2 - 1))
        for flip in (False, True) if pair else (False,):
            one = Solid()
            one.take(lathe([(r, 0), (0, dish)], sides, uv=uv), turn, self.map(at))
            two = Solid()
            two.take(one, mirror=flip)
            self.put(two)

    # ---- running gear
    def wheel(self, bones, r, y, z, x, wide, picture):
        """One wheel on each side, its outer face at `x`, each on a bone of its own."""
        sides = (9, 14, 20)[self.fine]
        w = self.sheet.size[self.sheet.names[picture]][0]
        k, big = self.k, r * self.k

        def uv(v):
            far = np.minimum(np.hypot(v[:, 0], v[:, 1]) / big, 1) * (w / 2 - 1) / np.maximum(np.hypot(v[:, 0], v[:, 1]), 1e-6)
            return self.sheet.at(picture, w / 2 + v[:, 0] * far, w / 2 + v[:, 1] * far)
        if self.fine == FAR:
            rings = [(1, 0), (0.5, -0.07), (0, 0.03)]
        else:
            rings = [(1, -wide), (1, 0), (0.78, 0), (0.62, -0.09), (0.27, 0.03), (0, 0.045)]
        s = lathe([(a * big, b * k) for a, b in rings], sides, uv=uv, crease=48, turn=0.2)
        for flip, bone in zip((False, True), bones):
            one, two = Solid(), Solid()
            one.take(s, OUT, self.map((x, y, z)))
            two.take(one, mirror=flip)
            self.put(two, bone)

    def running(self, rounds, x0, x1, belt):
        """Wheels as (y, z, radius, kind) and the belt drawn tight round them, from `x0` to `x1`."""
        count = len(rounds)
        with self.on(name="wheels"):
            for n, (y, z, r, kind) in enumerate(rounds):
                # The belt hides the drive wheel's inner half, so all stand a little inside its edge.
                self.wheel((RUNNING + n, RUNNING + count + n), r, y, z, x1 - 0.04, min(x1 - x0 - 0.06, 0.4), kind)
        self.wheels = rounds
        a = np.linspace(0, math.tau, 2881)[:-1]
        way = np.stack([np.sin(a), -np.cos(a)], -1)
        c, r = np.array([q[:2] for q in rounds], float), np.array([q[2] for q in rounds], float)
        best = (way @ c.T + r).argmax(1)
        at = c[best] + way * r[best, None]
        at = np.concatenate([at, at[:1]])
        run = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(at, axis=0), axis=1))])
        keep = np.concatenate([[True], np.diff(run) > 1e-9])
        at, run = at[keep], run[keep]
        shoes = belt["shoes"]
        pitch = run[-1] / shoes
        self.belt = dict(pitch=pitch, x=(x0, x1), **belt)

        # Where each shoe ends: along the ground to the front, up, and back over the top.
        ends = np.stack([np.interp(np.arange(shoes) * pitch, run, at[:, q], period=run[-1]) for q in (0, 1)], -1)
        ahead = np.roll(ends, -1, 0) - ends
        ahead /= np.linalg.norm(ahead, axis=1, keepdims=True)
        mean = ahead + np.roll(ahead, 1, 0)
        out = np.stack([mean[:, 1], -mean[:, 0]], -1) / np.linalg.norm(mean, axis=1, keepdims=True)
        s, k = Solid(), 0
        while k < shoes:
            long = 1 if self.fine else 2
            while long < STRIP and k + long < shoes and ahead[k:k + long + 1] @ ahead[k] @ np.ones(long + 1) > (long + 1) * 0.99999:
                long += 1
            long = min(long, shoes - k)
            a, b = k, (k + long) % shoes
            if not (belt["covered"](*ends[a]) and belt["covered"](*ends[b])):
                self.stretch(s, ends[a], ends[b], out[a], out[b], long, x0, x1, belt["band"], belt["pad"])
            k += long
        with self.on(name="belt"):
            for flip in (False, True):
                two = Solid()
                two.take(s, mirror=flip)
                self.put(two, RUNNING + 2 * count + flip)

    def stretch(self, s, a, b, u, w, long, x0, x1, band, pad):
        """So many links of belt between two places, with the way out at each. Their paint begins at the same place of a link, so the
        joints between stretches don't show, and it has a link to spare after them."""
        top, bevel = band + pad, 0.022

        def quad(name, p, n, v):
            p = self.map(np.array(p, float))
            n = np.array(n, float)
            n /= np.linalg.norm(n, axis=1, keepdims=True)
            wide, high = self.sheet.size[self.sheet.names[name]]
            assert (0.5 + long + 1) * LINK < wide, "no link to spare for the paint that slides"
            uv = self.sheet.at(name, (0.5 + np.array([0, 0, long, long])) * LINK, 0.8 + np.array([v[0], v[1], v[1], v[0]]) * (high - 1.6))
            for t in ([0, 1, 2], [0, 2, 3]):
                if np.cross(p[t[1]] - p[t[0]], p[t[2]] - p[t[0]]) @ n[0] < 0:
                    t = t[::-1]
                s.add([p[t]], [uv[t]], [n[t]], 40)

        def at(x, h):
            return [(x, *(a + u * h)), (x, *(b + w * h))]
        fine, lies = self.fine, max(a[1], b[1]) < 0.105 and max(u[1], w[1]) < -0.99
        x3 = x1 - bevel if fine else x1
        if not lies:
            (p, q), (g, h) = at(x0, top), at(x3, top)
            quad("tread", [p, g, h, q], [(0, *u), (0, *u), (0, *w), (0, *w)], (0, 1))
        if fine:
            (p, q), (g, h) = at(x3, top), at(x1, band)
            quad("padside", [p, g, h, q], [(1, *u), (1, *u), (1, *w), (1, *w)], (0, 1))
        (p, q), (g, h) = at(x1, band if fine else top), at(x1, 0)
        quad("edge", [p, g, h, q], [(1, 0, 0)] * 4, (0, 1))


# ---------------------------------------------------------------- what is painted on a plate

def seam(a, b, half=0.6, deep=0.85):
    """A joint between two places, with a worn edge beside it."""
    def mark(c, X, Y, pixel, k, look):
        p, q = pixel(a), pixel(b)
        d = q - p
        t = np.clip(((X - p[0]) * d[0] + (Y - p[1]) * d[1]) / max(d @ d, 1e-9), 0, 1)
        far = np.hypot(X - p[0] - t * d[0], Y - p[1] - t * d[1])
        return mix(mix(c, look["pale"], line(far - half - 1.1, 0.3) * 0.35), look["deep"] * 0.6, line(far, half) * deep)
    return mark


def bolts(a, b, count):
    def mark(c, X, Y, pixel, k, look):
        p, q = pixel(a), pixel(b)
        for t in np.linspace(0, 1, count):
            x, y = p + (q - p) * t
            c = mix(c, look["deep"], line(np.hypot(X - x - 0.6, Y - y - 0.8), 1.2) * 0.6)
            c = mix(c, look["pale"], line(np.hypot(X - x, Y - y), 0.7) * 0.75)
        return c
    return mark


def panel(corners, slats=0, dark=0.0, across=False):
    """A lid or a grille, its outline given by two opposite corners in space."""
    def mark(c, X, Y, pixel, k, look):
        p, q = pixel(corners[0]), pixel(corners[1])
        mid, size = (p + q) / 2, np.abs(q - p)
        d = np.maximum(np.abs(X - mid[0]) - size[0] / 2, np.abs(Y - mid[1]) - size[1] / 2)
        c = mix(c, look["pale"], line(d - 1.7, 0.4) * 0.45)
        c = mix(c, look["deep"], np.clip(-d, 0, 1) * dark)
        if slats:
            t = (X - mid[0]) / size[0] if across else (Y - mid[1]) / size[1]
            wave = 0.5 + 0.5 * np.sin((t + 0.5) * slats * math.tau)
            c = mix(c, look["pale"], (wave > 0.8) * (d < -1.5) * 0.35)
            c = mix(c, SOOT, np.clip(0.75 - wave, 0, 1) * 1.3 * (d < -1.5))
        return mix(c, look["deep"] * 0.6, line(d, 0.6) * 0.85)
    return mark


def pictures(sheet):
    look = sheet.look
    for name in SKINS:
        for shape, size in SHAPES.items():
            for side in (True, False):
                sheet.add(f"{name}-{shape}-{'side' if side else 'top'}", *size, skin(look, name, side))
    belt = BELTS[sheet.unit]
    sheet.add("wheel", 96, 96, wheel_picture(look, 0.8, 0, 10))
    sheet.add("drive", 96, 96, wheel_picture(look, 1.2, belt["teeth"], belt["teeth"], patch=False))
    for kind, high in (("tread", 48), ("padside", 8), ("edge", 14)):
        sheet.add(kind, (STRIP + 2) * LINK, high, tread_picture(look, kind, belt["rubber"]))
    sheet.add("gun", 128, 40, tube_picture(look, look["gun"]))
    sheet.add("pipe", 80, 34, tube_picture(look, look["tone"] * 1.05))
    sheet.add("roll", 80, 34, tube_picture(look, look["canvas"]))

    def glass(X, Y, rng, free):
        """Dark coated glass in a frame, with the sky across its upper corner; never a flat bright pane."""
        h, w = X.shape
        c = np.tile(rgb(17, 23, 28), (h, w, 1))
        c = mix(c, [92, 116, 128], np.clip(1 - (X / w + Y / h) / 0.75, 0, 1) * 0.9)
        rim = np.minimum(np.minimum(X, w - X), np.minimum(Y, h - Y))
        return mix(c, look["deep"], line(rim, 1.6))
    sheet.add("glass", 24, 18, glass)

    def lens(X, Y, rng, free):
        r = np.hypot(X - 9, Y - 9) / 9
        c = mix(np.tile(rgb(14, 20, 27), (*X.shape, 1)), [70, 100, 122], line((r - 0.45) * 9, 0.8, 1.5) * 0.6)
        c = mix(c, [205, 220, 226], line(np.hypot(X - 6.6, Y - 6.4), 0.8))
        return mix(c, look["deep"], np.clip((r - 0.76) * 9, 0, 1))
    sheet.add("lens", 18, 18, lens)

    def bore(X, Y, rng, free):
        r = np.hypot(X - 8, Y - 8) / 8
        return mix(np.tile(SOOT * 0.6, (*X.shape, 1)), look["pale"] * 0.8, np.clip((r - 0.72) * 6, 0, 1))
    sheet.add("bore", 16, 16, bore)

    def lamp(X, Y, rng, free):
        h, w = X.shape
        c = np.tile(rgb(214, 210, 190), (h, w, 1))
        rim = np.minimum(np.minimum(X, w - X), np.minimum(Y, h - Y))
        return mix(mix(c, [150, 146, 132], line(X - w / 2, 0.7)), look["deep"], line(rim, 1.4))
    sheet.add("lamp", 20, 12, lamp)


def pane(m, picture, size, at, turn):
    """A flat picture `size` wide and high that faces ahead before it is turned."""
    x, z = size[0] / 2, size[1] / 2
    q = np.array([[x, 0, -z], [-x, 0, -z], [-x, 0, z], [x, 0, z]]) @ np.asarray(turn).T
    q = m.map(q + at)
    w, h = m.sheet.size[m.sheet.names[picture]]
    uv = m.sheet.at(picture, np.array([0, w, w, 0.0]), np.array([h, h, 0, 0.0]))
    n = np.asarray(turn) @ [0, 1, 0]
    f = np.array([[0, 1, 2], [0, 2, 3]])
    if np.cross(q[1] - q[0], q[2] - q[0]) @ n < 0:
        f = f[:, ::-1]
    s = Solid()
    s.add(q[f], uv[f], np.broadcast_to(n, (2, 3, 3)), 160)
    m.put(s)


def ringed(m, names, rings, marks, middle):
    """Plates between outlines of a turret, each half given from the middle of its front to the middle of its tail."""
    for row, (low, high) in enumerate(zip(rings[:-1], rings[1:])):
        for i in range(len(low) - 1):
            a, b, c, d = (np.array(q, float) for q in (low[i], low[i + 1], high[i + 1], high[i]))
            mid = (a + b + c + d) / 4
            with m.on(name="shell"):
                m.plate(f"{names}{row}{i}", [a, b, c, d], [mid[0], mid[1] - middle, 0.2 if row else -0.4], marks.get((row, i), ()), pair=True)


def whip(m, at, high, base=0.035):
    """An aerial: a sprung foot and a thin whip."""
    sides = 5 if m.fine else 3
    m.tube([(base, 0), (base * 0.8, 0.26), (0.018, 0.3), (0.014, high), (0, high + 0.004)], sides, at, UP, "gun", crease=50)


def rail(m, a, b, thick=0.03, skin="dark"):
    """A bar from one place to another, square and level or upright."""
    a, b = np.asarray(a, float), np.asarray(b, float)
    d = b - a
    long = np.linalg.norm(d)
    ahead = d / long
    side = np.cross([0, 0, 1.0], ahead) if abs(ahead[2]) < 0.9 else np.array([1.0, 0, 0])
    side /= np.linalg.norm(side)
    m.box((thick, long, thick), (a + b) / 2, np.stack([side, ahead, np.cross(side, ahead)], 1), skin)


# ---------------------------------------------------------------- the Main Battle Tank

# The belts: how many shoes, how many come round together while a road wheel turns once, the drive wheel's teeth, the thickness
# of band and pad and the pad's share of a shoe, and where the skirts hide a shoe (metres ahead of the tail, above the ground).
# How many shoes a belt has, how thick its band and its pads are, and which places the skirts hide.
BELTS = {
    "main-battle-tank": dict(shoes=80, teeth=11, band=0.055, pad=0.045, rubber=False, covered=lambda y, z: z > 0.95 and 1.5 < y < 6.75),
    "autonomous-armour": dict(shoes=77, teeth=12, band=0.035, pad=0.055, rubber=True, covered=lambda y, z: z > 0.8 and 0.6 < y < 4.95),
}
STRIP, LINK = 8, 24  # links that one stretch of a belt has at most, and pixels to a link


def sides(m, low, mid, high):
    return (low, mid, high)[m.fine]


def main_battle_tank(m):
    fine = m.fine
    wheels = [(0.79, 0.93, 0.36, "drive"), (7.17, 0.865, 0.305, "wheel")] + [(y, 0.418, 0.318, "wheel") for y in (1.43, 2.2, 2.96, 3.7, 4.45, 5.2, 6.03)]
    m.running(wheels, 1.105, 1.74, BELTS["main-battle-tank"])
    W, X = 1.75, 1.829
    with m.on(name="hull"):
        m.hexa([(1.07, 0.5, 0.44), (-1.07, 0.5, 0.44), (-1.07, 6.5, 0.44), (1.07, 6.5, 0.44),
                (1.07, 0.2, 1.4), (-1.07, 0.2, 1.4), (-1.07, 7.2, 1.2), (1.07, 7.2, 1.2)], "dark")
        # The long flat front and the deck round the turret, which falls a little to each side.
        for side, name in ((1, "left"), (-1, "right")):
            m.plate("bow" + name, [(0, 5.3, 1.53), (side * 1.1, 5.3, 1.53), (side * 1.1, 7.45, 1.3), (0, 7.45, 1.3)], (0, 0.1, 1), [
                seam((side * 1.08, 5.3, 1.53), (side * 1.08, 7.45, 1.3), 0.9, 0.6), seam((0, 6.95, 1.35), (side * 1.1, 6.95, 1.35), 0.8, 0.5)])
        m.plate("wing", [(1.1, 5.3, 1.53), (W, 5.3, 1.44), (W, 7.25, 1.29), (1.1, 7.45, 1.3)], (0.1, 0.1, 1), [
            seam((1.1, 6.35, 1.42), (W, 6.35, 1.36), 0.8), panel([(1.25, 5.55, 1.5), (1.6, 6.15, 1.4)])], pair=True)
        m.plate("deck", [(-1.1, 2.75, 1.53), (1.1, 2.75, 1.53), (1.1, 5.3, 1.53), (-1.1, 5.3, 1.53)], (0, 0, 1))
        m.plate("shelf", [(1.1, 2.75, 1.53), (W, 2.75, 1.5), (W, 5.3, 1.44), (1.1, 5.3, 1.53)], (0, 0, 1), [
            seam((1.1, 4.3, 1.5), (W, 4.3, 1.5), 0.8)], pair=True)
        # The nose, the plate under it, and the curved guards over the tracks.
        m.plate("lip", [(-1.1, 7.45, 1.3), (1.1, 7.45, 1.3), (1.1, 7.62, 1.17), (-1.1, 7.62, 1.17)], (0, 1, 1))
        m.plate("nose", [(-1.1, 7.62, 1.17), (1.1, 7.62, 1.17), (1.1, 7.2, 0.62), (-1.1, 7.2, 0.62)], (0, 1, -0.4), [
            seam((-1.1, 7.5, 1.0), (1.1, 7.5, 1.0), 0.8, 0.5)])
        m.plate("keel", [(-1.07, 7.2, 0.62), (1.07, 7.2, 0.62), (1.07, 6.5, 0.44), (-1.07, 6.5, 0.44)], (0, 0.4, -1), shade=0.6)
        for i, (a, b) in enumerate((((7.25, 1.29), (7.6, 1.24)), ((7.6, 1.24), (7.82, 1.12)), ((7.82, 1.12), (7.92, 0.9)))):
            m.plate(f"guard{i}", [(1.1, *a), (X, *a), (X, *b), (1.1, *b)], (0, 0.6, 1), pair=True, shade=0.45 if i == 2 else 1)
        # The engine deck stands higher, with its intake grilles, and falls in a long slope to the turret.
        hi = 1.78
        m.plate("engine", [(-W, 0.14, hi), (W, 0.14, hi), (W, 1.95, hi), (-W, 1.95, hi)], (0, 0, 1), [
            panel([(-1.18, 1.35, hi), (-0.72, 1.85, hi)], 9, across=True), panel([(1.18, 1.35, hi), (0.72, 1.85, hi)], 9, across=True),
            seam((-1.2, 0.14, hi), (-1.2, 1.95, hi)), seam((1.2, 0.14, hi), (1.2, 1.95, hi)), seam((-1.2, 1.25, hi), (1.2, 1.25, hi)),
            seam((0, 0.14, hi), (0, 1.25, hi)), bolts((-1.1, 0.25, hi), (1.1, 0.25, hi), 8), panel([(1.3, 0.35, hi), (1.62, 1.0, hi)]),
            panel([(-1.3, 0.35, hi), (-1.62, 1.0, hi)])])
        m.plate("slope", [(-W, 1.95, hi), (W, 1.95, hi), (W, 2.75, 1.5), (-W, 2.75, 1.5)], (0, 0.3, 1), [
            seam((-1.1, 1.95, hi), (-1.1, 2.75, 1.5)), seam((1.1, 1.95, hi), (1.1, 2.75, 1.5))])
        m.plate("wall", [(W, 0.14, 1.3), (W, 0.14, hi), (W, 1.95, hi), (W, 2.75, 1.5), (W, 2.75, 1.3)], (1, 0, 0), [
            panel([(W, 0.5, 1.7), (W, 0.95, 1.54)], 0, 0.3)], pair=True)
        m.plate("walltail", [(W, 0.14, 1.32), (W, 1.5, 1.32), (W, 1.2, 1.1), (W, 0.14, 1.0)], (1, 0, 0), pair=True, shade=0.75)
        # The tail: exhaust grille doors that stand out, lamps at the corners.
        m.plate("tail", [(-W, 0.14, hi), (W, 0.14, hi), (W, 0.14, 1.02), (-W, 0.14, 1.02)], (0, -1, 0), [
            panel([(1.32, 0.14, 1.72), (1.68, 0.14, 1.42)]), panel([(-1.32, 0.14, 1.72), (-1.68, 0.14, 1.42)])])
        m.plate("tailfoot", [(-1.07, 0.14, 1.02), (1.07, 0.14, 1.02), (1.07, 0.5, 0.44), (-1.07, 0.5, 0.44)], (0, -1, -0.4), [
            seam((-1.07, 0.3, 0.8), (1.07, 0.3, 0.8), 0.8, 0.5)])
        g = 1.12
        m.plate("grille", [(-g, 0, 1.68), (g, 0, 1.68), (g, 0, 0.98), (-g, 0, 0.98)], (0, -1, 0), [
            panel([(-1.06, 0, 1.63), (-0.04, 0, 1.03)], 15, 0.3, across=True), panel([(1.06, 0, 1.63), (0.04, 0, 1.03)], 15, 0.3, across=True)])
        m.plate("grilletop", [(-g, 0, 1.68), (g, 0, 1.68), (g, 0.14, 1.74), (-g, 0.14, 1.74)], (0, -0.2, 1))
        m.plate("grilleside", [(g, 0, 1.68), (g, 0.14, 1.74), (g, 0.14, 0.98), (g, 0, 0.98)], (1, 0, 0), pair=True)
        for side in (1, -1):
            m.tube([(0.1, 0), (0.1, 0.12), (0.07, 0.12)], sides(m, 6, 9, 12), (side * 1.5, 0.14, 1.57), turned(2, 180) @ AHEAD, "pipe")
            m.disc("bore", 0.075, sides(m, 5, 8, 12), (side * 1.5, 0.03, 1.57), turned(2, 180) @ AHEAD)
            m.box((0.12, 0.2, 0.16), (side * 0.78, 0.13, 0.86), skin="dark")
        # The driver lies in the middle of the bow: his hatch and three sights.
        tilt = turned(0, -6.1)
        m.hexa([(0.5, 5.7, 1.45), (-0.5, 5.7, 1.45), (-0.36, 6.4, 1.38), (0.36, 6.4, 1.38),
                (0.4, 5.72, 1.62), (-0.4, 5.72, 1.62), (-0.26, 6.22, 1.56), (0.26, 6.22, 1.56)])
        for x, turn in ((0, 0), (0.27, -24), (-0.27, 24)):
            m.box((0.24, 0.09, 0.11), (x, 6.3 - abs(x) * 0.35, 1.52), tilt @ turned(2, turn), front="glass")
        # Lamps, tow lugs, fuel caps, and the mirror-like lids on the wings.
        for side in (1, -1):
            m.box((0.34, 0.2, 0.17), (side * 1.32, 7.2, 1.38), tilt, top=(0.9, 0.7))
            pane(m, "lamp", (0.28, 0.13), (side * 1.32, 7.305, 1.375), tilt)
            m.box((0.1, 0.24, 0.2), (side * 0.72, 7.55, 0.95), skin="dark")
            if fine:
                for a, b in (((1.12, 1.3), (1.12, 1.52)), ((1.52, 1.28), (1.52, 1.52)), ((1.12, 1.52), (1.52, 1.52))):
                    rail(m, (side * a[0], 7.36, a[1]), (side * b[0], 7.36, b[1]), 0.025)
                m.tube([(0.1, 0), (0.1, 0.045), (0, 0.055)], 8, (side * 1.42, 5.25 if side > 0 else 1.2, 1.46 if side > 0 else hi), UP, "pipe")
    # Seven skirts a side, hung from hinges: the last one cut away round the drive wheel, the first drawn up to the guard.
    cuts = [0.98, 1.72, 2.58, 3.34, 4.1, 4.78, 5.67, 7.42]
    with m.on(name="skirts"):
        for i, (a, b) in enumerate(zip(cuts[:-1], cuts[1:])):
            a, b, top = a + 0.012, b - 0.012, 1.45
            ring = [(X, a, 0.71), (X, b, 0.71), (X, b, top), (X, a, top)]
            if i == 0:
                ring = [(X, a, 1.12), (X, b, 0.71), (X, b, top), (X, a, top)]
            if i == 6:
                ring = [(X, a, 0.71), (X, 6.62, 0.71), (X, b, 1.08), (X, b, 1.27), (X, a, top)]
            m.plate(f"skirt{i}", ring, (1, 0, 0), [bolts((X, a + 0.12, top - 0.07), (X, b - 0.12, (top if i < 6 else 1.3) - 0.07), 2 if i < 6 else 3)] + (
                [panel([(X, 6.55, 1.02), (X, 6.72, 0.88)], 0, 0.5)] if i == 6 else []), pair=True)
            m.plate(f"hem{i}", [(X, a, top), (X, b, top if i < 6 else 1.27), (W - 0.01, b, 1.5 if i < 6 else 1.29), (W - 0.01, a, 1.5)], (0.3, 0, 1), pair=True, shade=0.9)
            if fine == WHOLE and i < 6:
                m.box((0.05, 0.16, 0.12), (X, b, top), skin="hull", pair=True)

    with m.on(TURRET, "turret"):
        turret_of_the_tank(m)


def turret_of_the_tank(m):
    fine = m.fine
    # Long flat cheeks swept back from the gun, sides that lean in, a roof that falls to the front, and a bustle that rises behind.
    foot = [(0, 5.55, 1.6), (0.56, 5.55, 1.6), (1.4, 5.0, 1.6), (1.4, 2.65, 1.6), (1.25, 1.62, 1.92), (0, 1.62, 1.92)]
    waist = [(0, 5.86, 1.83), (0.56, 5.86, 1.83), (1.55, 5.2, 1.79), (1.55, 2.6, 1.79), (1.4, 1.42, 2.1), (0, 1.42, 2.1)]
    roof = [(0, 5.6, 2.17), (0.52, 5.6, 2.17), (1.24, 4.95, 2.21), (1.24, 3.0, 2.43), (1.18, 1.62, 2.43), (0, 1.62, 2.43)]
    ringed(m, "turret", [foot, waist, roof], {
        (1, 1): [seam((1.42, 5.3, 1.8), (1.1, 5.08, 2.2), 0.8, 0.6)],
        (1, 2): [seam((1.5, 4.72, 1.8), (1.24, 4.72, 2.23)), seam((1.5, 4.0, 1.8), (1.24, 4.0, 2.33), 0.8, 0.6)],
        (1, 4): [seam((0.45, 1.42, 2.1), (0.45, 1.6, 2.42), 0.8, 0.5)]}, 3.6)
    front = [roof[1], roof[2], (1.24, 4.15, 2.43)]
    m.plate("brow", front + [(-x, y, z) for x, y, z in reversed(front)], (0, 0.15, 1), [
        seam((-0.95, 5.1, 2.27), (0.95, 5.1, 2.27), 0.8, 0.5), panel([(0.25, 4.95, 2.3), (0.85, 4.4, 2.38)]),
        seam((-1.24, 4.17, 2.43), (1.24, 4.17, 2.43), 0.7, 0.5)])
    m.plate("sidebrow", [(1.24, 4.95, 2.21), (1.24, 3.0, 2.43), (1.24, 4.15, 2.43)], (1, 0, 0.4), pair=True)
    top = [(1.24, 4.15, 2.43), (1.24, 3.0, 2.43), (1.18, 1.62, 2.43)]
    m.plate("roof", top + [(-x, y, z) for x, y, z in reversed(top)], (0, 0, 1), [
        seam((-1.18, 1.95, 2.43), (1.18, 1.95, 2.43), 0.8, 0.5), seam((-1.2, 3.02, 2.43), (1.2, 3.02, 2.43), 0.8, 0.6)])
    m.tube([(1.08, 1.48), (1.08, 1.64)], sides(m, 12, 16, 24), (0, 3.85, 0), UP, "gun")
    # The two lids over the ammunition, which blow off to let a fire out.
    for side, name in ((1, "lidleft"), (-1, "lidright")):
        x0, x1 = side * 0.03, side * 0.88
        m.plate("hold", [(x0, 2.0, 2.433), (x1, 2.0, 2.433), (x1, 2.95, 2.433), (x0, 2.95, 2.433)], (0, 0, 1), shade=0.25)
        with m.on(LOOSE if side > 0 else OTHER, "lids"):
            m.plate(name, [(x0, 2.0, 2.515), (x1, 2.0, 2.515), (x1, 2.95, 2.515), (x0, 2.95, 2.515)], (0, 0, 1), [
                bolts((side * 0.09, 2.08, 2.515), (side * 0.82, 2.08, 2.515), 5), bolts((side * 0.09, 2.87, 2.515), (side * 0.82, 2.87, 2.515), 5)])
            for a, b in (((x0, 2.0), (x1, 2.0)), ((x1, 2.0), (x1, 2.95)), ((x0, 2.95), (x1, 2.95)), ((x0, 2.95), (x0, 2.0))):
                m.plate("lidrim", [(*a, 2.42), (*b, 2.42), (*b, 2.515), (*a, 2.515)], (a[0] + b[0] - side * 0.91, a[1] + b[1] - 4.95, 0), shade=0.8)
            # In flight the reverse is exposed steel. Give it its own rivets and the light of open sky.
            m.plate("lidfoot", [(x0, 2.0, 2.42), (x1, 2.0, 2.42), (x1, 2.95, 2.42), (x0, 2.95, 2.42)], (0, 0, -1), [
                panel([(side * 0.14, 2.2, 2.42), (side * 0.77, 2.75, 2.42)], dark=0.28),
                bolts((x0, 2.08, 2.42), (x1, 2.08, 2.42), 5), bolts((x0, 2.87, 2.42), (x1, 2.87, 2.42), 5)], shade=1.28, exposed=True)

    # The gun with its shield: a thick sleeve, the fume chest halfway, the sight collar at the muzzle.
    z = 1.892
    m.hexa([(0.5, 5.72, 1.66), (-0.5, 5.72, 1.66), (-0.36, 6.02, 1.72), (0.36, 6.02, 1.72),
            (0.5, 5.5, 2.24), (-0.5, 5.5, 2.24), (-0.34, 5.86, 2.12), (0.34, 5.86, 2.12)])
    with m.on(GUN, "gun"):
        # The sleeve is an eighth thicker than the real one, so that it does not thin out at play zoom.
        r, chest, tip = 0.125, 0.18, 0.106
        long = [(0.19, 5.85), (0.18, 6.13), (r, 6.16), (r, 6.9), (chest, 6.95), (chest, 7.68), (r, 7.74), (tip, 9.0), (tip, 9.66), (0.135, 9.67), (0.135, 9.81), (0.07, 9.812)]
        if fine == WHOLE:
            long[6:6] = [(chest, 7.0), (chest + 0.014, 7.01), (chest + 0.014, 7.05), (chest, 7.06), (chest, 7.6), (chest + 0.014, 7.61), (chest + 0.014, 7.65), (chest, 7.66)]
            long = sorted(long, key=lambda q: q[1])
        if not fine:
            long = [(0.18, 5.9), (r, 6.5), (chest, 6.95), (chest, 7.68), (r, 7.74), (0.12, 9.81), (0.07, 9.812)]
        m.tube(long, sides(m, 7, 12, 18), (0, 0, z), AHEAD, "gun")
        m.disc("bore", 0.085, sides(m, 5, 9, 14), (0, 9.815, z), AHEAD)
        m.box((0.1, 0.1, 0.08), (0, 9.74, z + 0.17), skin="dark")
        if fine:
            m.tube([(0.05, 5.8), (0.045, 6.4), (0, 6.402)], 6, (-0.3, 0, 1.99), AHEAD, "gun")

    # The gunner's sight in its armoured box on the right, its doors open.
    m.hexa([(-0.36, 4.86, 2.24), (-0.98, 4.86, 2.24), (-0.98, 4.22, 2.38), (-0.36, 4.22, 2.38),
            (-0.4, 4.84, 2.62), (-0.94, 4.84, 2.62), (-0.92, 4.24, 2.6), (-0.42, 4.24, 2.6)])
    pane(m, "glass", (0.42, 0.22), (-0.67, 4.87, 2.5), UP)
    if fine:
        m.box((0.64, 0.12, 0.03), (-0.67, 4.89, 2.64), skin="hull")
    # The commander's cupola on the right, ringed with sights, and his heavy machine gun.
    x, y, top = -0.42, 3.55, 2.42
    m.tube([(0.56, 0), (0.54, 0.05), (0.42, 0.1), (0.4, 0.2), (0.33, 0.24)], sides(m, 9, 14, 22), (x, y, top), UP, "pipe")
    m.tube([(0.34, 0.22), (0.32, 0.28), (0.18, 0.33), (0, 0.34)], sides(m, 7, 10, 16), (x, y, top), UP, "pipe", crease=50)
    for i in range(6 if fine else 3):
        turn = turned(2, (i * 60 if fine else i * 120 - 120) + (30 if fine else 0))
        m.box((0.26, 0.1, 0.13), np.add((x, y, top + 0.17), turn @ [0, 0.4, 0]), turn, front="glass")
    gx, gy, gz = x - 0.02, y + 0.62, top + 0.36
    m.box((0.14, 0.2, 0.34), (gx, gy - 0.14, gz - 0.14), skin="hull")
    m.box((0.13, 0.62, 0.17), (gx, gy, gz), skin="dark")
    m.tube([(0.045, 0.3), (0.05, 0.62), (0.03, 0.64), (0.028, 1.28), (0.04, 1.29), (0.04, 1.38), (0, 1.381)], sides(m, 4, 6, 8), (gx, gy, gz + 0.02), AHEAD, "gun")
    m.box((0.2, 0.34, 0.24), (gx + 0.2, gy - 0.02, gz - 0.02), skin="hull")
    # The loader's hatch on the left, and his lighter gun on its rail.
    x, y = 0.56, 3.62
    m.tube([(0.44, 0), (0.44, 0.06), (0.38, 0.08), (0.36, 0.13), (0, 0.15)], sides(m, 8, 13, 20), (x, y, top), UP, "pipe", crease=50)
    if fine:
        m.box((0.3, 0.07, 0.07), (x, y + 0.2, top + 0.15), skin="dark")
        m.box((0.05, 0.05, 0.2), (x, y + 0.45, top + 0.16), skin="dark")
        m.box((0.09, 0.46, 0.13), (x, y + 0.42, top + 0.31), skin="dark")
        m.tube([(0.028, 0.6), (0.022, 1.1), (0, 1.101)], 5, (x, y, top + 0.33), AHEAD, "gun")
        m.box((0.12, 0.2, 0.14), (x - 0.12, y + 0.42, top + 0.29), skin="hull")

    # On both sides: the smoke launchers behind the cheek, lockers, and rails hung with packs.
    for side in (1, -1):
        out = turned(2, -side * 38)
        at = np.array([side * 1.44, 4.42, 2.02])
        m.box((0.44, 0.22, 0.3), at, out @ turned(0, 22), "dark")
        for row, n in ((0.075, 3), (-0.075, 3)):
            for i in range(n):
                spot = at + out @ turned(0, 22) @ [(i - (n - 1) / 2) * 0.14 + row * 0.4, 0.115, row]
                m.disc("bore", 0.066, sides(m, 5, 7, 12), spot, out @ turned(0, 22) @ AHEAD)
        lean = turned(1, side * 14)
        m.box((0.3, 0.92, 0.36), (side * 1.5, 3.62, 2.1), lean, top=(0.9, 0.97))
        m.box((0.28, 0.72, 0.32), (side * 1.47, 2.72, 2.12), lean, "canvas", (0.8, 0.92))
        m.box((0.26, 0.6, 0.28), (side * 1.42, 2.0, 2.2), lean @ turned(0, 8), "canvas", (0.75, 0.88))
        for h in (1.98, 2.16, 2.34) if fine else (2.0, 2.3):
            rail(m, (side * 1.68, 4.08, h), (side * 1.6, 1.62, h + 0.08), 0.035 if fine else 0.05)
        # The tow cable along the foot of the turret.
        if fine:
            rail(m, (side * 1.57, 5.0, 1.74), (side * 1.57, 3.0, 1.74), 0.04)
        for y in (4.08, 2.8, 1.62) if fine else (4.08, 1.62):
            rail(m, (side * (1.6 + 0.0325 * (y - 1.62)), y, 1.95 + (4.08 - y) * 0.03), (side * (1.6 + 0.0325 * (y - 1.62)), y, 2.38 + (4.08 - y) * 0.03), 0.035 if fine else 0.05)
    # The basket behind the bustle, full of rolls and packs.
    y0, y1 = 1.5, 0.86
    m.box((2.7, y0 - y1, 0.05), (0, (y0 + y1) / 2, 2.0), skin="dark")
    m.tube([(0, -0.62), (0.17, -0.6), (0.17, 0.6), (0, 0.62)], sides(m, 6, 9, 14), (0.62, 1.2, 2.2), OUT, "roll", crease=50)
    m.tube([(0, -0.5), (0.14, -0.48), (0.14, 0.48), (0, 0.5)], sides(m, 6, 9, 14), (0.55, 1.28, 2.46), OUT, "roll", crease=50)
    m.box((0.52, 0.5, 0.42), (-0.36, 1.18, 2.22), turned(2, 4), "canvas", (0.82, 0.78))
    m.box((0.5, 0.48, 0.36), (-0.95, 1.17, 2.2), turned(2, -7), "canvas", (0.8, 0.8))
    for z in (2.2, 2.42) if fine else (2.4,):
        rail(m, (-1.35, y1, z), (1.35, y1, z), 0.035 if fine else 0.05)
        for side in (1, -1):
            rail(m, (side * 1.35, y1, z), (side * 1.35, y0, z), 0.035 if fine else 0.05)
    for x in (-1.35, -0.45, 0.45, 1.35) if fine else (-1.35, 1.35):
        rail(m, (x, y1, 1.98), (x, y1, 2.44), 0.035 if fine else 0.05)
    # Two aerials and the wind mast between them.
    whip(m, (1.0, 1.75, 2.43), 1.75)
    whip(m, (-1.0, 1.75, 2.43), 1.35)
    m.tube([(0.05, 0), (0.05, 0.3), (0.035, 0.32), (0.035, 0.46), (0, 0.461)], sides(m, 4, 6, 9), (0, 1.76, 2.43), UP, "gun")


# ---------------------------------------------------------------- the Autonomous Armour

def autonomous_armour(m):
    fine = m.fine
    wheels = [(0.44, 0.78, 0.28, "drive"), (5.42, 0.83, 0.3, "wheel")] + [(y, 0.36, 0.27, "wheel") for y in np.linspace(1.0, 4.72, 7)]
    m.running(wheels, 0.93, 1.41, BELTS["autonomous-armour"])
    X, hinge, belt, D, top = 1.45, 1.13, 1.33, 1.36, 1.42
    with m.on(name="hull"):
        m.hexa([(0.9, 0.55, 0.44), (-0.9, 0.55, 0.44), (-0.9, 5.0, 0.44), (0.9, 5.0, 0.44),
                (0.9, 0.12, 1.2), (-0.9, 0.12, 1.2), (-0.9, 5.3, 1.0), (0.9, 5.3, 1.0)], "dark")
        # Skirts hung from hinges in one long line, cut off at both ends; over them the belt of the hull and its bevelled edge.
        cuts = [0.12, 1.2, 2.2, 3.1, 4.05, 5.2]
        for i, (a, b) in enumerate(zip(cuts[:-1], cuts[1:])):
            a, b = a + 0.008, b - 0.008
            ring = [(X, a, 0.56), (X, b, 0.56), (X, b, hinge), (X, a, hinge)]
            if i == 0:
                ring = [(X, a, 0.84), (X, 0.62, 0.56), (X, b, 0.56), (X, b, hinge), (X, a, hinge)]
            if i == 4:
                ring = [(X, a, 0.56), (X, 4.8, 0.56), (X, b, 0.84), (X, b, hinge), (X, a, hinge)]
            m.plate(f"skirt{i}", ring, (1, 0, 0), [bolts((X, a + 0.14, 1.06), (X, b - 0.14, 1.06), 3), bolts((X, a + 0.14, 1.0), (X, b - 0.14, 1.0), 3)], pair=True)
            if fine:
                m.box((0.05, 0.2, 0.045), (X + 0.01, (a + b) / 2, hinge), skin="dark", pair=True)
        m.plate("belt", [(X, 0.05, hinge), (X, 5.25, hinge), (X, 5.25, belt), (X, 0.05, belt)], (1, 0, 0), [
            panel([(X, 1.55, 1.3), (X, 1.75, 1.17)], 0, 0.8), seam((X, 3.1, hinge), (X, 3.1, belt), 0.8, 0.5)], pair=True)
        m.plate("bevel", [(X, 0.05, belt), (X, 5.25, belt), (D, 5.25, top), (D, 0.1, top)], (1, 0, 1), pair=True)
        # The ring seat shows when the turret comes off.
        def seat(c, X, Y, pixel, k, look):
            x, y = pixel((0, 3.0, top))
            radius = np.linalg.norm(pixel((0.86, 3.0, top)) - [x, y])
            d = np.hypot(X - x, Y - y) - radius
            c = mix(c, look["deep"] * 0.55, np.clip(-d, 0, 1))
            return mix(c, look["pale"], line(d + 1.8, 0.7) * 0.55)

        # The deck, with the bow sunk between the two arms that carry the lamps.
        m.plate("deck", [(-D, 0.1, top), (D, 0.1, top), (D, 4.35, top), (-D, 4.35, top)], (0, 0, 1), [
            seam((-D, 1.85, top), (D, 1.85, top)), panel([(-0.45, 0.35, top), (0.45, 1.6, top)]), bolts((-1.25, 4.25, top), (1.25, 4.25, top), 10),
            seam((-0.9, 1.85, top), (-0.9, 4.35, top), 0.8, 0.5), seam((0.9, 1.85, top), (0.9, 4.35, top), 0.8, 0.5), seat])
        m.plate("arm", [(0.92, 4.35, top), (D, 4.35, top), (D, 5.25, top), (0.92, 5.25, top)], (0, 0, 1), pair=True)
        m.plate("armside", [(0.92, 4.35, top), (0.92, 5.72, top - 0.04), (0.84, 5.72, 0.98), (0.84, 4.35, 1.36)], (-1, 0, 0.3), pair=True, shade=0.8)
        m.plate("glacis", [(-0.92, 4.35, top), (0.92, 4.35, top), (0.86, 5.55, 1.06), (-0.86, 5.55, 1.06)], (0, 0.3, 1), [
            panel([(-0.42, 4.6, 1.35), (0.42, 5.1, 1.2)]), seam((-0.9, 5.2, 1.17), (0.9, 5.2, 1.17), 0.8, 0.5)])
        m.plate("bow", [(-0.88, 5.55, 1.06), (0.88, 5.55, 1.06), (0.88, 5.86, 0.86), (-0.88, 5.86, 0.86)], (0, 1, 1))
        m.plate("chest", [(-0.88, 5.86, 0.86), (0.88, 5.86, 0.86), (0.58, 5.42, 0.44), (-0.58, 5.42, 0.44)], (0, 1, -0.6), [
            seam((-0.6, 5.86, 0.86), (-0.42, 5.42, 0.44), 0.8, 0.5), seam((0.6, 5.86, 0.86), (0.42, 5.42, 0.44), 0.8, 0.5)])
        m.plate("chinside", [(0.88, 5.86, 0.86), (0.88, 5.3, 1.0), (0.88, 5.0, 0.5), (0.58, 5.42, 0.44)], (1, 0.4, -0.2), pair=True, shade=0.6)
        # The tail and its louvres.
        m.plate("tail", [(-D, 0.1, top), (D, 0.1, top), (X, 0.05, belt), (X, 0.05, 0.98), (-X, 0.05, 0.98), (-X, 0.05, belt)], (0, -1, 0), [
            panel([(-0.8, 0.05, 1.34), (0.8, 0.05, 1.05)], 6), panel([(-1.38, 0.05, 1.28), (-1.1, 0.05, 1.12)]), panel([(1.38, 0.05, 1.28), (1.1, 0.05, 1.12)])])
        m.plate("tailfoot", [(-0.9, 0.05, 0.98), (0.9, 0.05, 0.98), (0.9, 0.55, 0.44), (-0.9, 0.55, 0.44)], (0, -1, -0.5))
        for side in (1, -1):
            # The cooling boxes on both sides of the engine.
            with m.on(HULL if side > 0 else OTHER):
                m.box((0.62, 1.15, 0.17), (side * 0.98, 0.86, top + 0.08), top=(0.9, 0.95))
            with m.on(HULL if side > 0 else OTHER, "louvre"):
                q = [(side * 0.72, 0.4, 1.592), (side * 1.24, 0.4, 1.592), (side * 1.24, 1.32, 1.592), (side * 0.72, 1.32, 1.592)]
                m.plate(f"louvre{side}", q, (0, 0, 1), [panel([(side * 0.76, 0.46, 1.592), (side * 1.2, 1.26, 1.592)], 11)])
            # The lamp clusters and their little domes, and the rubber guards over the belts.
            m.box((0.47, 0.5, 0.21), (side * 1.18, 5.46, 1.27), top=(0.94, 0.92))
            pane(m, "lamp", (0.2, 0.1), (side * 1.06, 5.715, 1.27), UP)
            m.box((0.17, 0.03, 0.13), (side * 1.3, 5.71, 1.27), skin="dark")
            m.tube([(0.075, 0), (0.075, 0.09), (0.05, 0.12), (0, 0.13)], sides(m, 5, 8, 12), (side * 1.3, 5.5, 1.37), UP, "gun")
            m.hexa([(side * 0.93, 5.35, 1.0), (side * 1.45, 5.35, 1.0), (side * 1.45, 6.0, 0.93), (side * 0.93, 6.0, 0.93),
                    (side * 0.93, 5.35, 1.17), (side * 1.45, 5.35, 1.17), (side * 1.45, 5.85, 1.14), (side * 0.93, 5.85, 1.14)], "dark")
            # Bar lamps on the bow and the shackles beside them.
            m.box((0.34, 0.07, 0.09), (side * 0.27, 5.56, 1.13), skin="dark")
            pane(m, "lamp", (0.3, 0.055), (side * 0.27, 5.602, 1.13), UP)
            m.box((0.09, 0.2, 0.13), (side * 0.73, 5.86, 0.86), skin="dark")
            if fine:
                for dx in (-0.075, 0.075):
                    rail(m, (side * 0.73 + dx, 5.95, 0.86), (side * 0.73 + dx, 5.97, 0.66), 0.035, "hull")
                rail(m, (side * 0.73 - 0.09, 5.97, 0.65), (side * 0.73 + 0.09, 5.97, 0.65), 0.04, "hull")
                m.box((0.06, 0.05, 0.06), (side * 1.2, 4.9, 1.45), skin="dark")
                m.box((0.06, 0.05, 0.06), (side * 1.2, 2.0, 1.45), skin="dark")
        whip(m, (1.2, 0.24, top), 0.85)
        whip(m, (-1.2, 0.24, top), 0.85)
    with m.on(TURRET, "turret"):
        turret_without_a_crew(m)


def turret_without_a_crew(m):
    """A broad low turret: a faceted wedge on the left, and on the right a wall that shelters the sights beside the gun."""
    fine = m.fine
    m.tube([(0.86, 1.41), (0.86, 1.47), (0.78, 1.48), (0.78, 1.54)], sides(m, 12, 16, 24), (0, 3.0, 0), UP, "gun")
    foot = [(0.2, 3.95, 1.52), (0.86, 3.75, 1.52), (0.9, 2.15, 1.52), (0.72, 1.86, 1.55), (0, 1.86, 1.55)]
    waist = [(0.2, 4.2, 1.7), (0.92, 3.98, 1.7), (1.06, 3.75, 1.68), (1.06, 2.1, 1.68), (0.8, 1.72, 1.72), (0, 1.72, 1.72)]
    foot = [foot[0], foot[1], (0.92, 3.6, 1.52), *foot[2:]]
    roof = [(0.2, 3.62, 2.1), (0.74, 3.5, 2.1), (0.84, 3.35, 2.12), (0.84, 2.15, 2.12), (0.66, 1.86, 2.08), (0, 1.86, 2.08)]
    foot, waist, roof = ([(x * 1.07 if x > 0.3 else x, y, z) for x, y, z in ring] for ring in (foot, waist, roof))
    ringed(m, "turret", [foot, waist, roof], {
        (1, 0): [bolts((0.28, 4.1, 1.78), (0.86, 3.9, 1.78), 4), bolts((0.28, 3.68, 2.04), (0.7, 3.56, 2.04), 3)],
        (1, 1): [seam((1.0, 3.86, 1.7), (0.8, 3.42, 2.1), 0.7, 0.4)],
        (1, 2): [seam((1.134, 2.95, 1.68), (0.9, 2.95, 2.12)), bolts((1.11, 3.62, 1.74), (1.11, 2.2, 1.74), 7), bolts((0.92, 3.3, 2.07), (0.92, 2.2, 2.07), 6)],
        (1, 4): [panel([(0.12, 1.74, 1.98), (0.62, 1.84, 1.8)], 3, 0.4)]}, 3.0)
    whole = roof[1:-1]
    m.plate("roof", [roof[0]] + whole + [(-x, y, z) for x, y, z in reversed(whole)] + [(-0.2, 3.62, 2.1)], (0, 0, 1), [
        panel([(0.16, 3.3, 2.12), (0.7, 2.6, 2.12)], dark=0.25),
        panel([(-0.74, 3.39, 2.12), (-0.13, 3.04, 2.12)], dark=0.22),
        bolts((-0.77, 3.43, 2.12), (0.77, 3.43, 2.12), 9),
        seam((-0.84, 2.45, 2.12), (0.84, 2.45, 2.12), 0.8, 0.5), bolts((-0.76, 2.24, 2.12), (0.76, 2.24, 2.12), 9)])
    # The cradle between the cheeks, and the gun: a sleeved foot, a slim barrel, a slotted brake.
    z = 1.83
    m.hexa([(0.21, 4.0, 1.56), (-0.21, 4.0, 1.56), (-0.21, 3.4, 1.56), (0.21, 3.4, 1.56),
            (0.21, 3.66, 2.06), (-0.21, 3.66, 2.06), (-0.21, 3.4, 2.09), (0.21, 3.4, 2.09)], "dark")
    with m.on(name="turret"):
        m.hexa([(0.17, 4.42, 1.72), (-0.17, 4.42, 1.72), (-0.19, 3.7, 1.66), (0.19, 3.7, 1.66),
                (0.14, 4.36, 1.95), (-0.14, 4.36, 1.95), (-0.17, 3.7, 2.03), (0.17, 3.7, 2.03)])
    with m.on(GUN, "gun"):
        # The barrel is half as thick again as the real one, or it would vanish at play zoom.
        # The first half metre slides inside the shield.
        long = [(0.115, 3.91), (0.105, 4.83), (0.07, 4.88), (0.062, 6.02), (0.092, 6.04)]
        if fine:
            long += [(0.092, 6.11), (0.065, 6.115), (0.065, 6.16), (0.092, 6.165), (0.092, 6.23),
                     (0.065, 6.235), (0.065, 6.265), (0.092, 6.27)]
        long += [(0.092, 6.32), (0.04, 6.321)]
        m.tube(long, sides(m, 6, 10, 14), (0, 0, z), AHEAD, "gun")
        m.disc("bore", 0.06, sides(m, 4, 8, 12), (0, 6.322, z), AHEAD)
        if fine:
            m.tube([(0.03, 4.3), (0.026, 4.85), (0, 4.851)], 5, (0.15, 0, 1.76), AHEAD, "gun")
    # The sight block, in a recess before the right cheek: two lenses and a window under a brow.
    m.box((0.46, 0.34, 0.4), (-0.56, 4.02, 1.86), turned(2, 6), top=(0.96, 0.86))
    m.box((0.52, 0.42, 0.05), (-0.56, 4.0, 2.085), turned(2, 6), skin="dark")
    m.disc("lens", 0.1, sides(m, 6, 10, 14), np.add((-0.56, 4.02, 1.86), turned(2, 6) @ [0.12, 0.178, 0.07]), turned(2, 6) @ AHEAD)
    m.disc("lens", 0.075, sides(m, 6, 9, 14), np.add((-0.56, 4.02, 1.86), turned(2, 6) @ [0.12, 0.178, -0.11]), turned(2, 6) @ AHEAD)
    pane(m, "glass", (0.16, 0.26), np.add((-0.56, 4.02, 1.86), turned(2, 6) @ [-0.12, 0.178, 0]), turned(2, 6))
    # Smoke tubes, four by four, on both cheeks.
    for side in (1, -1):
        turn = turned(2, -side * 34) @ turned(0, 14)
        at = np.array([side * 1.1, 3.62, 1.92])
        m.box((0.32, 0.12, 0.3), at + turn @ [0, -0.05, 0], turn, "hull")
        for i in range(4):
            spot = at + turn @ [(i % 2 - 0.5) * 0.15, 0, (i // 2 - 0.5) * 0.14]
            if fine:
                m.tube([(0.066, 0), (0.066, 0.17)], sides(m, 5, 8, 12), spot, turn @ AHEAD, "gun")
            m.disc("bore", 0.066, sides(m, 4, 8, 12), spot + turn @ [0, 0.17 if fine else 0.012, 0], turn @ AHEAD)
        if fine:
            m.box((0.05, 0.05, 0.06), (side * 0.7, 3.25, 2.14), skin="dark")
            m.box((0.05, 0.05, 0.06), (side * 0.62, 2.0, 2.12), skin="dark")
    # The sight on the roof turns by itself: a drum with a hooded head.
    x, y = -0.42, 2.72
    with m.on(LOOSE, "head"):
        m.tube([(0.16, 2.11), (0.16, 2.17), (0.1, 2.18), (0.1, 2.2)], sides(m, 6, 10, 14), (x, y, 0), UP, "gun")
        m.box((0.36, 0.3, 0.2), (x, y, 2.3), top=(0.92, 0.88))
        m.box((0.4, 0.1, 0.03), (x, y + 0.14, 2.405), skin="dark")
        m.disc("lens", 0.075, sides(m, 5, 9, 12), (x + 0.08, y + 0.152, 2.3), AHEAD)
        m.disc("lens", 0.055, sides(m, 5, 8, 12), (x - 0.09, y + 0.152, 2.3), AHEAD)
    whip(m, (0.6, 1.96, 2.1), 1.45)
    whip(m, (-0.6, 1.96, 2.1), 1.2)


# ---------------------------------------------------------------- held to the real sizes

VEHICLES = {"main-battle-tank": main_battle_tank, "autonomous-armour": autonomous_armour}


def measured(m):
    """The sizes of the model, in metres, each taken from its corners."""
    box = {}
    for _, name, s in m.solids:
        for p in s.p:
            q = np.asarray(p).reshape(-1, 3) / m.k + [0, m.look["middle"], 0]
            low, high = box.get(name, (q.min(0), q.max(0)))
            box[name] = np.minimum(low, q.min(0)), np.maximum(high, q.max(0))
    road = sorted(w[0] for w in m.wheels[2:])
    tail = min(box["hull"][0][1], box["belt"][0][1])
    body = [box[n] for n in ("hull", "skirts") if n in box]
    return {
        "hull length": max(b[1][1] for b in body) - tail,
        "length with gun": box["gun"][1][1] - tail,
        "width": max(b[1][0] - b[0][0] for b in body),
        "roof height": max(p[:, 2].max() for s in [q for _, n, q in m.solids if n == "turret"] for p in [np.concatenate(s.p).reshape(-1, 3) / m.k] if np.ptp(p[:, 0]) > 1.3),
        "height over the sight": box.get("head", box["turret"])[1][2],
        "gun ahead of the hull": box["gun"][1][1] - max(b[1][1] for b in body),
        "gun height": next(np.concatenate(s.p).reshape(-1, 3)[:, 2].mean() / m.k for _, n, s in reversed(m.solids) if n == "gun" and len(s.p) and np.ptp(np.concatenate(s.p).reshape(-1, 3)[:, 1]) < 0.01),
        "turret front, from the tail": box["shell"][1][1],
        "turret rear, from the tail": box["shell"][0][1],
        "turret length": box["shell"][1][1] - box["shell"][0][1],
        "turret width": box["shell"][1][0] - box["shell"][0][0],
        "turret and its lockers, width": box["turret"][1][0] - box["turret"][0][0],
        "turret's middle, from the tail": (box["shell"][1][1] + box["shell"][0][1]) / 2,
        "barrel": box["gun"][1][1] - box["gun"][0][1],
        "width over the tracks": box["belt"][1][0] - box["belt"][0][0],
        "track width": m.belt["x"][1] - m.belt["x"][0],
        "wheels touching the ground, first to last": road[-1] - road[0],
        "road wheel radius": m.wheels[2][2],
        "road wheels a side": len(road),
        "shoes in a track": m.belt["shoes"],
        "shoe pitch": m.belt["pitch"],
    }


def held(name, m):
    """Every published size in the list, against the model. More than a twentieth off stops the build."""
    listed = json.loads((HERE / "armour_modern-parts.json").read_text())[name]["sizes"]
    has, wrong = measured(m), []
    for part, row in listed.items():
        # A place is off by its share of the hull's length, a size by its share of itself.
        off = (has[part] - row["real"]) / (listed["hull length"]["real"] if "from the tail" in part else row["real"])
        print(f"  {part}: {has[part]:.3f}, real {row['real']} ({off:+.1%})")
        if abs(off) > 0.05:
            wrong.append(part)
    assert not wrong, f"{name} is more than 5% off in: {', '.join(wrong)}"


# ---------------------------------------------------------------- how it moves

STRIKE, FALL, MARCH = 34, 20, 12  # rows


def moved(turn=UP, about=(0, 0, 0), by=(0, 0, 0)):
    """Three rows of four: turned about a place, then moved."""
    about = np.asarray(about, float)
    return np.column_stack([turn, about - turn @ about + by])


def after(outer, inner):
    whole = [np.vstack([q, [0, 0, 0, 1.0]]) for q in (outer, inner)]
    return (whole[0] @ whole[1])[:3]


def smooth(x, a, b):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def poses(name, m):
    """Row zero at rest, the shot, the loss, then a round of the belt. What runs stays on the ground while the hull rocks."""
    k, tank_ = m.k, name == "main-battle-tank"
    lift = np.array([0, 0, STONE])

    def at(p):
        return m.map(p) + lift
    spring = at((0, 3.7 if tank_ else 2.9, 0.75))
    ring = at((0, 3.85 if tank_ else 3.0, 1.55))
    trunnion = at((0, 5.3 if tank_ else 4.33, 1.892 if tank_ else 1.83))
    head, hinge = at((-0.42, 2.72, 2.2)), at((-1.29, 0.86, 1.42))
    still = np.tile(np.eye(3, 4), (RUNNING + 2 * len(m.wheels) + 2, 1, 1))

    def body(hull=UP, by=(0, 0, 0), traverse=0.0, raised=0.0, back=0.0, part=np.eye(3, 4), other=np.eye(3, 4), mount=np.eye(3, 4)):
        row = still.copy()
        row[HULL] = moved(hull, spring, by)
        row[TURRET] = after(row[HULL], after(mount, moved(turned(2, traverse), ring)))
        row[GUN] = after(row[TURRET], moved(turned(0, raised), trunnion, turned(0, raised) @ [0, -back, 0]))
        row[LOOSE] = after(row[TURRET], part)
        row[OTHER] = after(row[TURRET if tank_ else HULL], other)
        return row
    rows = [still]
    # The Type-X aims with the roof sight and gun elevation. Keep the barrel straight ahead.
    kick, sweep, elevation, pitch, travel = (0.36, 14, 4, 3.2, 0.22) if tank_ else (0.27, 0, 15, 2.9, 0.17)
    for i in range(STRIKE):
        aim, back, spring_load = tank.firing(i / (STRIKE - 1))
        sight = np.eye(3, 4) if tank_ else moved(turned(2, 25 * aim), head)
        rows.append(body(turned(0, pitch * spring_load), (0, -travel * k * spring_load, 0),
                         -sweep * aim, elevation * aim, kick * k * back, sight))
    # The loss: it leaps on its springs and comes down on its tail and one side, and the gun drops. The tank's ammunition burns
    # up through the two lids, which fly off; the other's sight is knocked round.
    for i in range(FALL):
        t = i / (FALL - 1)
        jolt = math.sin(math.pi * min(t / 0.28, 1)) * 0.11 * k
        sink = smooth(t, 0.22, 0.5)
        shake = math.sin(math.tau * 3 * t) * math.exp(-t / 0.16) * 1.6
        hull = turned(1, 2.0 * sink + shake * 0.6) @ turned(0, 2.7 * sink + 1.8 * math.sin(math.pi * min(t / 0.3, 1)))
        # The turret tears out of the ring and comes to rest across one track.
        drop = smooth(t, 0.04, 0.43)
        hop = 0.53 * math.sin(math.pi * min(t / 0.42, 1))
        bounce = math.sin(math.pi * min(max((t - 0.42) / 0.21, 0), 1))
        # On the Type-X the gun side stays high so that the muzzle clears the track guard.
        # Its ring protrudes 1 cm below the deck at rest. Lift the pivot another
        # 6 cm as the 86 cm rim rolls through four degrees and catches on the deck.
        seat_height = -0.12 if tank_ else 0.07
        shift = [-0.38 * drop, 0, hop + 0.075 * bounce + seat_height * drop]
        lean = -10 * drop - 4 * bounce if tank_ else 4 * drop + 2 * bounce
        torn = moved(turned(1, lean), ring, np.array(shift) * k)
        row = body(hull, (0, 0, jolt), (43 if tank_ else 73) * drop, -11 * drop, 0,
                   moved(turned(2, -75 * smooth(t, 0.05, 0.5)) @ turned(1, 24 * smooth(t, 0.1, 0.45)), head),
                   moved(turned(1, -34 * smooth(t, 0, 0.12) + 9 * smooth(t, 0.12, 0.3)), hinge), torn)
        if tank_:
            # Throw each lid wide of the displaced turret before it lands beside the belt.
            fly = min(t / 0.86, 1)
            for bone, side in ((LOOSE, 1), (OTHER, -1)):
                about = np.array([side * 0.455, 2.475, 2.42])
                across = 2.28 * (1 - (1 - fly) ** (2.8 if side > 0 else 2.2))
                across += (1.05 if side > 0 else 0.6) * math.sin(math.pi * fly)
                by = np.array([side * across, 0.1 * fly, 10.0 * fly - 12.41 * fly * fly])
                row[bone] = moved(turned(2, side * 24 * fly) @ turned(0, -360 * fly), at(about), by * k)
        rows.append(row)
    # On the road the hull rides a little on its springs, and the gun stays level.
    for i in range(MARCH):
        a = math.tau * i / MARCH
        nod = (0.4 if tank_ else 0.5) * math.sin(a)
        rows.append(body(turned(0, nod), (0, 0, 0.012 * k * math.sin(2 * a)), raised=-nod))
    return np.array(rows).astype("<f4")


# ---------------------------------------------------------------- the pack

def make(name, sheet, fine, draft):
    m = Vehicle(sheet, fine)
    m.belt = {}
    VEHICLES[name](m)
    found = [(bone, s.all()) for bone, _, s in m.solids if s.p]
    bone = np.concatenate([np.full(len(q[0]), b) for b, q in found])
    p, uv, n, gloss = (np.concatenate(q) for q in zip(*(q for _, q in found)))
    if fine != WHOLE and not draft:
        keep = tank.seen(p) | (bone >= LOOSE)
        p, uv, n, gloss, bone = (q[keep] for q in (p, uv, n, gloss, bone))
    m.faces = p + [0, 0, STONE], uv, n, gloss, bone
    return m


def level(sheet, k, faces, ways):
    """One copy: the stone, then the vehicle, whatever is alike shared."""
    p, uv, n, gloss, bone = faces
    base, order = tank.stone(k)
    # The stone's picture lies on this sheet's right upper corner.
    base["uv"] = np.round((base["uv"] / 65535.0 * [768, 512] + [256, 0]) / SIZE * 65535)
    solid = np.concatenate([p, base["p"][order[:, ::-1]].astype(float)])
    base["n"][:, 3] = np.round(np.clip(tank.openness(solid, base["p"].astype(float), base["n"][:, :3] / 127.0, ways), 0, 1) * 127)
    # A plate has its shadows in its paint, so one figure does for all of it: a dark corner would drag the whole plate down.
    # What runs changes its place, so each shoe and wheel is lit as a whole too.
    shade = tank.openness(solid, p.reshape(-1, 3), n.reshape(-1, 3), ways).reshape(-1, 3)
    own = (uv[:, 0, 0] // TAG).astype(int) - 1
    plates = np.array([w not in sheet.shared for w in sheet.names])
    middle = p.mean(1)
    mid = tank.openness(solid, middle, n.mean(1), ways)
    for q in np.unique(own[plates[own]]):
        size = np.linalg.norm(np.cross(p[own == q][:, 1] - p[own == q][:, 0], p[own == q][:, 2] - p[own == q][:, 0]), axis=1)
        shade[own == q] = max((mid[own == q] * size).sum() / size.sum(), 0.45)
    if "lidfoot" in sheet.names:
        shade[own == sheet.names["lidfoot"]] = 0.95
    runs = bone >= RUNNING
    shade[runs] = np.clip(mid[runs], 0.4, 0.8)[:, None]
    c = np.zeros(len(p) * 3, tank.CORNER)
    c["p"] = np.round(p.reshape(-1, 3), 3)
    c["n"][:, :3] = np.round(n.reshape(-1, 3) * 127)
    c["n"][:, 3] = np.round(np.clip(shade.reshape(-1), 0, 1) * 31) * 4
    c["uv"] = np.round(sheet.place(uv).reshape(-1, 2) / SIZE * 65535)
    c["x"][:, 1] = np.repeat(gloss, 3)
    both = np.zeros(len(c), [("c", tank.CORNER), ("b", "u1")])
    both["c"], both["b"] = c, np.repeat(bone, 3)
    _, first, back = np.unique(both.view([("raw", f"V{both.dtype.itemsize}")]).reshape(-1), return_index=True, return_inverse=True)
    order_ = np.argsort(first, kind="stable")
    rank = np.empty(len(first), int)
    rank[order_] = np.arange(len(first))
    corners = np.concatenate([base, c[first[order_]]])
    tris = rank[back.reshape(-1)].reshape(-1, 3)[:, ::-1] + len(base)
    hold = np.zeros(len(corners), tank.HOLD)
    hold["b"][len(base):, 0] = np.repeat(bone, 3)[first[order_]]
    hold["s"][:, 0] = 255
    assert len(corners) < 65536
    return corners, np.concatenate([order, tris]).astype("<u2"), hold


def build(name, draft=False):
    ways = 24 if draft else 64
    sheet = Sheet(LOOK[name])
    sheet.unit = name
    pictures(sheet)
    sheet.shared = set(sheet.names)
    near, far, whole = (make(name, sheet, fine, draft) for fine in (NEAR, FAR, WHOLE))
    held(name, near)
    held(name, far)
    sheet.lay()

    # The gun swings, so it leaves no shadow in the paint of what lies under it.
    fixed = whole.faces[0][whole.faces[4] != GUN]

    views = list(tank.sky_views(fixed, ways * 5 // 8))

    def free(place, way):
        return tank.light(views, place.reshape(-1, 3) + [0, 0, STONE], way.reshape(-1, 3)).reshape(place.shape[:2])
    paint = BytesIO()
    sheet.paint(free).save(paint, "WEBP", quality=QUALITY, method=6)
    corners, order, holds, levels = [], [], [], []
    for k, m in enumerate((near, far)):
        v, i, h = level(sheet, k, m.faces, ways)
        levels.append({"corners": [sum(map(len, corners)), len(v)], "indices": [sum(a.size for a in order), int(i.size)]})
        corners.append(v)
        order.append(i)
        holds.append(h)
    p = np.concatenate(corners)["p"]
    moves = poses(name, near)
    assert (moves[:, RUNNING:] == np.eye(3, 4)).all() and (moves[:, 0] == np.eye(3, 4)).all(), "a clip moves what the game turns, or the stone"
    files = {"mesh.i": b"".join(a.tobytes() for a in order), "mesh.v": b"".join(a.tobytes() for a in corners), "paint.webp": paint.getvalue(),
             "poses.f32": moves.tobytes(), "skin.v": b"".join(a.tobytes() for a in holds)}
    wheels = [{"bone": RUNNING + n + (len(near.wheels) if x < 0 else 0), "axle": np.round(near.map((x, y, z)) + [0, 0, STONE], 3).tolist(), "radius": round(r * near.k, 3)}
              for x in np.array([1, -1]) * near.belt["x"][1] for n, (y, z, r, _) in enumerate(near.wheels)]
    tracks = [{"bone": RUNNING + 2 * len(near.wheels) + n, "x": round(float(x * near.k), 3), "link": round(float(near.belt["pitch"] * near.k), 4), "ahead": [-LINK / SIZE[0], 0]}
              for n, x in enumerate(np.array([1, -1]) * np.mean(near.belt["x"]))]
    list_ = {
        "format": 1, "base": {"high": 2.772, "radius": 20.0, "rest": -0.8}, "bones": moves.shape[1], "poses": len(moves),
        "clips": {"strike": {"first": 1, "count": STRIKE, "hit": 0.35, "seconds": 1.0}, "fall": {"first": 1 + STRIKE, "count": FALL, "seconds": 0.7},
                  "march": {"first": 1 + STRIKE + FALL, "count": MARCH, "loop": True, "stride": 62.354}},
        "gait": {"cycles": 1, "wheels": wheels, "tracks": tracks},
        "models": {name: {"high": round(float(p[:, 2].max()), 3), "levels": levels, "radius": round(float(np.hypot(p[:, 0], p[:, 1]).max()), 3)}},
        "paint": {"quality": QUALITY, "size": list(SIZE)}, "sha256": {f: hashlib.sha256(b).hexdigest() for f, b in files.items()}}
    files["manifest.json"] = json.dumps(list_, sort_keys=True).encode()
    print(name, "triangles", [q["indices"][1] // 3 for q in levels], "corners", [q["corners"][1] for q in levels], "bones", moves.shape[1],
          {f: len(b) for f, b in files.items()}, "total", sum(map(len, files.values())), flush=True)
    return files


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("units", nargs="*", help=" or ".join(VEHICLES))
    ask.add_argument("--check", action="store_true")
    ask.add_argument("--draft", action="store_true")
    ask.add_argument("--out", type=Path, default=ROOT / "assets/tabletop")
    ask = ask.parse_args()
    wrong = []
    for name in ask.units or VEHICLES:
        pack = ask.out / f"unit-{name}"
        for file, b in build(name, ask.draft).items():
            if ask.check:
                wrong += [f"{name}/{file}"] if (pack / file).read_bytes() != b else []
            else:
                pack.mkdir(parents=True, exist_ok=True)
                (pack / file).write_bytes(b)
    raise SystemExit(f"These differ from the packs: {', '.join(wrong)}" if wrong else 0)


if __name__ == "__main__":
    main()
