#!/usr/bin/env python3
"""Build the 3D map's Main Battle Tank and Autonomous Armour: `assets/tabletop/unit-{main-battle-tank,autonomous-armour}/`.

    python3 tools/art/tabletop/units/armour_modern.py            write both packs
    python3 tools/art/tabletop/units/armour_modern.py --check    rebuild them in memory and compare every file
    ... [main-battle-tank] [--out DIR] [--draft]                 one of them, elsewhere, or quickly with rough shadows

Needs NumPy and Pillow. Every surface and colour is a number in this file; the paintings were only looked at. The shapes, stone and
shadow sums come from the Tank's builder (`../tank/build.py`), and the hull's movements from each first pack in Git at `FIRST`.

Large flat plates have a picture each (`Vehicle.plate`): `Sheet` lays them out, and paints each from its own place in space, so its
seams, bolts, dirt, worn edges and soft shadows fit the shape. Small parts share worn pictures by their proportions (`SKINS`).
Map units: x to the vehicle's left, y ahead, z up from the top of the stone. Bones: stone, vehicle, gun.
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

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path.insert(0, str(HERE.parent / "tank"))
import build as tank  # noqa: E402
from build import AHEAD, FAR, NEAR, OUT, STONE, WHOLE, Solid, lathe, line, mix, noise, turned  # noqa: E402

FIRST = "7450f6e19"
SIZE = (768, 512)
QUALITY = 90
UP = np.eye(3)
TAG = 1000.0  # a corner's place is its picture's number times this, plus the place on that picture in pixels


def rgb(*c):
    return np.array(c, float)


LOOK = {
    # Pale olive drab with a charcoal gun and pale canvas, after its painting; greyer than the Tank.
    "main-battle-tank": dict(scale=8.2, tone=rgb(121, 115, 84), pale=rgb(190, 181, 141), deep=rgb(42, 37, 27), sun=1.32,
                             gun=rgb(47, 47, 44), canvas=rgb(150, 131, 94), steel=rgb(74, 68, 60)),
    # Bare grey-green steel, brown only where it is dirty.
    "autonomous-armour": dict(scale=8.2, tone=rgb(108, 109, 101), pale=rgb(184, 184, 172), deep=rgb(34, 33, 31), sun=1.3,
                              gun=rgb(50, 51, 49), canvas=rgb(88, 90, 84), steel=rgb(76, 70, 64)),
}
RUST, MUD, SOOT = rgb(124, 84, 54), rgb(116, 97, 70), rgb(24, 23, 21)

# The pictures small parts share: width over height, for faces that look up and for sides.
SHAPES = {"flat": (56, 14), "wide": (36, 22), "even": (26, 26), "tall": (14, 34)}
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
        areas = [[0, 0, 512, 512, 0, 0, 0], [512, 256, 768, 512, 512, 256, 0]]  # left, top, right, foot, x, y, height of the row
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
        out[0:256, 512:768] = np.asarray(Image.open(tank.KEPT / "stone.png").convert("RGB"), float)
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


def wheel_picture(look, tyre, holes, bolts):
    def how(X, Y, rng, free):
        half = X.shape[0] / 2
        dx, dy = (X - half) / (half - 1), (Y - half) / (half - 1)
        r, a = np.hypot(dx, dy), np.arctan2(dy, dx)
        c = coat(X.shape, rng, look["tone"] * 0.9, look)
        c = mix(c, MUD * 0.85, noise(X.shape, 8, rng) * 0.6)
        # A lit lip, a dark dish, a lit hub: these make a wheel at any size.
        c = mix(c, look["deep"], np.clip(1 - np.abs(r - 0.52) / 0.2, 0, 1) * 0.85)
        c = mix(c, look["pale"], line((r - tyre + 0.09) * half, 0.7, 1.3) * 0.4)
        c = mix(c, look["pale"], line((r - 0.27) * half, 0.6, 1.2) * 0.3)
        if holes:
            gap = np.abs((a * holes / math.tau) % 1 - 0.5) * math.tau / holes * 0.53
            c = mix(c, SOOT, np.clip((0.12 - np.hypot(gap, r - 0.53)) * 16, 0, 1) * 0.9)
        nuts = np.hypot(((a * bolts / math.tau) % 1 - 0.5) * math.tau / bolts * 0.2, r - 0.2) * half
        c = mix(c, look["deep"], line(nuts, 0.7) * 0.7)
        rubber = mix(np.tile(look["steel"] * 0.55, (*X.shape, 1)), MUD, noise(X.shape, 5, rng) * 0.45)
        return mix(c, rubber, np.clip((r - tyre) * half, 0, 1))
    return how


def tread_picture(look, kind):
    """Eight shoes: their outside with two pads each, their edge, or their inside."""
    def how(X, Y, rng, free):
        h, w = X.shape
        at = (X % (w / 8)) / (w / 8) - 0.5
        c = mix(np.tile(look["steel"] * (0.45 if kind == "inner" else 1), (*X.shape, 1)), MUD, noise(X.shape, 6, rng) * 0.65)
        c = mix(c, SOOT, np.clip((np.abs(at) - 0.33) * 9, 0, 1) * 0.95)
        if kind == "tread":
            c = mix(c, look["pale"], line((np.abs(at) - 0.27) * w / 8, 0.4) * 0.45)
            c = mix(c, SOOT, np.maximum(line(Y - h / 2, 1.2), line(np.minimum(Y, h - Y) - 5, 0.6)) * 0.7)
        elif kind == "edge":
            c = mix(c, look["pale"], line(np.hypot(at * w / 8, Y - h / 2), 1.3) * 0.4)
        return c
    return how


# ---------------------------------------------------------------- shapes

class Vehicle:
    """One copy of one vehicle, at one fineness."""

    def __init__(self, sheet, fine):
        self.sheet, self.look, self.fine, self.s, self.gun = sheet, sheet.look, fine, Solid(), Solid()

    # ---- plates
    def plate(self, name, pts, out, marks=(), pair=False, shade=1.0, into=None):
        """A flat plate with a picture of its own. `pts` go round it; `out` is about the way it faces. `pair` adds the other side."""
        p = np.asarray(pts, float)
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
            q = np.asarray(q, float)
            return (np.array([q @ u, q @ v]) - low) * k + 2
        self.sheet.add(name, *size, lambda X, Y, rng, free: self.painted(X, Y, rng, free, place, pixel, poly, n, marks, shade))
        uv = self.sheet.at(name, *poly.T)
        f = [(0, i, i + 1) for i in range(1, len(p) - 1)]
        one = Solid()
        one.mesh(p, f, uv, 25)
        into = into or self.s
        into.take(one)
        if pair:
            into.take(one, mirror=True)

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
            c = mix(c, look["deep"], (np.tile(noise((1, X.shape[1]), 3, rng), (X.shape[0], 1)) - 0.55) * 0.9)
        for mark in marks:
            c = mark(c, X, Y, pixel, k, look)
        c = mix(c, look["pale"], line(inside - 0.9, 0.7, 1.1) * np.clip(1.7 * noise(X.shape, 7, rng) - 0.35, 0, 1) * 0.7)
        c *= (0.42 + 0.58 * free(p, np.broadcast_to(n, p.shape)) ** 0.8)[..., None]
        return c * (shade * (1 + (look["sun"] - 1) * np.clip((n[2] - 0.3) / 0.6, 0, 1)))

    # ---- small parts
    def hexa(self, p, skin="hull", into=None, front=None):
        """A six-sided part from its foot (four corners round) and its top (four over them). The foot stays open. `front` is the
        skin of the side between the first two corners."""
        p = np.asarray(p, float)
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
        (into or self.s).take(s)

    def box(self, size, at, turn=UP, skin="hull", top=(1, 1), into=None, front=None, pair=False):
        """A box by its middle. `top` narrows its top; its first side looks ahead."""
        x, y, z = np.asarray(size, float) / 2
        ring = np.array([(1, 1), (-1, 1), (-1, -1), (1, -1)])
        p = np.concatenate([np.column_stack([ring * (x, y), np.full(4, -z)]), np.column_stack([ring * (x, y) * top, np.full(4, z)])])
        p = p @ np.asarray(turn).T + at
        self.hexa(p, skin, into, front)
        if pair:
            self.hexa(p * [-1, 1, 1], skin, into, front)

    def tube(self, rings, sides, at, turn=AHEAD, picture="gun", into=None, crease=40):
        """Rings of (radius, how far along), round an axis; AHEAD unless turned."""
        w, h = self.sheet.size[self.sheet.names[picture]]
        far = max(abs(b) for _, b in rings) or 1
        ways = np.asarray(turn)

        def uv(v):
            up = (v[:, :2] @ ways[2, :2]) / np.maximum(np.hypot(v[:, 0], v[:, 1]), 1e-6)
            if abs(ways[2, 2]) > 0.9:  # upright: lit from the side, so only its top is pale
                up = np.where(v[:, 2] > rings[-1][1] - 1e-6, 0.9, 0.1)
            return self.sheet.at(picture, (v[:, 2] / far * 0.5 + 0.5) * w, (1 - up * 0.92) / 2 * h)
        (into or self.s).take(lathe(rings, sides, uv=uv, crease=crease), ways, at)

    def disc(self, picture, r, sides, at, turn=OUT, dish=0.0, into=None, pair=False):
        """A round picture, its middle `dish` above its rim."""
        w = self.sheet.size[self.sheet.names[picture]][0]

        def uv(v):
            return self.sheet.at(picture, w / 2 + v[:, 0] / r * (w / 2 - 1), w / 2 + v[:, 1] / r * (w / 2 - 1))
        s = lathe([(r, 0), (0, dish)], sides, uv=uv)
        (into or self.s).take(s, turn, at)
        if pair:
            one = Solid()
            one.take(s, turn, at)
            (into or self.s).take(one, mirror=True)

    # ---- running gear
    def wheel(self, r, y, z, x, wide, picture="wheel", sides=None):
        sides = sides or (10, 11, 16)[self.fine]
        w = self.sheet.size[self.sheet.names[picture]][0]

        def uv(v):
            far = np.minimum(np.hypot(v[:, 0], v[:, 1]) / r, 1) * (w / 2 - 1) / np.maximum(np.hypot(v[:, 0], v[:, 1]), 1e-6)
            return self.sheet.at(picture, w / 2 + v[:, 0] * far, w / 2 + v[:, 1] * far)
        rings = [(r, -wide), (r, 0), (r * 0.76, 0.04), (r * 0.56, -0.42), (r * 0.27, 0.12), (0, 0.22)]
        if self.fine == FAR:
            rings = [(r, -wide), (r, 0), (r * 0.56, -0.3), (0, 0.15)]
        self.side.take(lathe(rings, sides, uv=uv, crease=62, turn=0.2), OUT, (x, y, z))

    def running(self, rounds, x0, x1, shoes, teeth):
        """One side: wheels as (y, z, radius, kind) and the belt drawn tight round them, then the same mirrored."""
        self.side = Solid()
        band, shoe = 0.36, 0.34
        for y, z, r, kind in rounds:
            self.wheel(r, y, z, x1 - 0.15, 1.5, kind)
        for y, z, r, kind in rounds:
            if kind == "drive" and self.fine:  # teeth between the shoes
                a = np.arange(teeth * 2) * math.pi / teeth
                k = np.where(np.arange(teeth * 2) % 2, r * 0.93, r + 0.34)
                v = np.column_stack([k * np.cos(a), k * np.sin(a), np.zeros(teeth * 2)])
                v = np.concatenate([v, [[0, 0, 0]]])
                n = teeth * 2
                w = self.sheet.size[self.sheet.names["drive"]][0]
                uv = self.sheet.at("drive", w / 2 + v[:, 0] / (r + 0.34) * w * 0.49, w / 2 + v[:, 1] / (r + 0.34) * w * 0.49)
                g = Solid()
                g.mesh(v, [(i, (i + 1) % n, n) for i in range(n)], uv, 30)
                self.side.take(g, OUT, (x1 + 0.03, y, z))
        # The belt touches whatever lies farthest out in each direction.
        a = np.linspace(0, math.tau, 1441)[:-1]
        way = np.stack([np.sin(a), -np.cos(a)], -1)
        c = np.array([q[:2] for q in rounds], float)
        r = np.array([q[2] for q in rounds], float)
        best = (way @ c.T + r).argmax(1)
        at = c[best] + way * r[best, None]
        at = np.concatenate([at, at[:1]])
        run = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(at, axis=0), axis=1))])
        keep = np.concatenate([[True], np.diff(run) > 1e-9])
        at, run = at[keep], run[keep]
        s = np.arange(shoes + 1) * run[-1] / shoes
        p = np.stack([np.interp(s, run, at[:, k]) for k in (0, 1)], -1)
        d = np.stack([np.interp(s + 0.2, run, at[:, k], period=run[-1]) - np.interp(s - 0.2, run, at[:, k], period=run[-1]) for k in (0, 1)], -1)
        d /= np.linalg.norm(d, axis=1, keepdims=True)
        out = np.stack([d[:, 1], -d[:, 0]], -1)
        low, high = min(q[0] for q in rounds), max(q[0] for q in rounds)
        mid = (p[:-1] + p[1:]) / 2
        ends = (mid[:, 0] > high - 0.6) | (mid[:, 0] < low + 0.6)
        proud = np.arange(shoes)[ends] if self.fine else []
        if self.fine == WHOLE:
            proud = np.arange(shoes)
        # A joint where the belt bends, where modelled shoes begin, and every eighth shoe, where its picture starts again.
        turn = np.einsum("ij,ij->i", d, np.roll(d[:-1], 1, 0)[np.arange(shoes + 1) % shoes]) < math.cos(math.radians(3 if self.fine else 9))
        step = 1 if self.fine else 2
        joints = [i for i in range(shoes + 1) if i % 8 == 0 or i == shoes or (i % step == 0 and (turn[i] or turn[max(i - 1, 0)]))
                  or (self.fine and (i in proud or i - 1 in proud))]

        def quad(q, uv, n):
            for t in ([0, 1, 2], [0, 2, 3]):
                m = np.asarray(n, float)[t]
                if np.cross(q[t[1]] - q[t[0]], q[t[2]] - q[t[0]]) @ m.sum(0) < 0:
                    t, m = t[::-1], m[::-1]
                self.side.add([q[t]], [uv[t]], [m], 40)

        def across(i, x, h):
            return np.array([x, *(p[i] + out[i] * h)])
        for i, j in zip(joints[:-1], joints[1:]):
            own = i in proud
            thick = band if own else band + shoe
            faces = [("edge", x1, 0, x1, thick, (1, 0)), ("inner", x0, 0, x1, 0, (0, -1))]
            if self.fine:
                faces.append(("edge", x0, 0, x0, thick, (-1, 0)))
            if not own:
                faces.append(("tread", x0, thick, x1, thick, (0, 1)))
            for name, xa, ha, xb, hb, (nx, no) in faces:
                w, h = self.sheet.size[self.sheet.names[name]]
                u0, u1 = (i % 8) * w / 8, (i % 8 + j - i) * w / 8
                q = np.array([across(i, xa, ha), across(i, xb, hb), across(j, xb, hb), across(j, xa, ha)])
                n = [[nx, *(out[k] * no)] for k in (i, i, j, j)]
                quad(q, self.sheet.at(name, np.array([u0, u0, u1, u1]), np.array([0.8, h - 0.8, h - 0.8, 0.8])), n)
        w, h = self.sheet.size[self.sheet.names["tread"]]
        long = run[-1] / shoes
        for i in proud:
            a = (p[i + 1] - p[i]) / np.linalg.norm(p[i + 1] - p[i])
            o = np.array([a[1], -a[0]])
            v, m, t = [], [], []
            for rise, half, wide, lean in ((-0.04, 0.54, 0.12, 0.85), (shoe, 0.33, 0.0, 0.12)):
                for sa, sx in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
                    v.append([(x0 + x1) / 2 + sx * ((x1 - x0) / 2 + wide), *(mid[i] + o * (band + rise) + a * sa * half * long * 1.08)])
                    k = np.array([sx * lean, *(a * sa * lean + o * (1 - lean * 0.45))])
                    m.append(k / np.linalg.norm(k))
                    t.append([(i % 8 + 0.5 + sa * half * 0.9) * w / 8, h * (0.5 + sx * (0.48 if rise < 0 else 0.42))])
            v, m, t = np.array(v), np.array(m), np.array(t)
            t = self.sheet.at("tread", *t.T)
            for f in ((4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)):
                f = list(f)
                quad(v[f], t[f], m[f])
        self.s.take(self.side)
        self.s.take(self.side, mirror=True)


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
    sheet.add("wheel", 60, 60, wheel_picture(look, 0.77, 0, 8))
    sheet.add("drive", 60, 60, wheel_picture(look, 1.2, 7, 9))
    sheet.add("tread", 112, 32, tread_picture(look, "tread"))
    sheet.add("edge", 112, 9, tread_picture(look, "edge"))
    sheet.add("inner", 112, 9, tread_picture(look, "inner"))
    sheet.add("gun", 96, 30, tube_picture(look, look["gun"]))
    sheet.add("pipe", 60, 26, tube_picture(look, look["tone"] * 1.05))
    sheet.add("roll", 60, 26, tube_picture(look, look["canvas"]))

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


def pane(m, picture, size, at, turn, into=None):
    """A flat picture `size` wide and high that faces ahead before it is turned."""
    x, z = size[0] / 2, size[1] / 2
    q = np.array([[x, 0, -z], [-x, 0, -z], [-x, 0, z], [x, 0, z]]) @ np.asarray(turn).T + at
    w, h = m.sheet.size[m.sheet.names[picture]]
    uv = m.sheet.at(picture, np.array([0, w, w, 0.0]), np.array([h, h, 0, 0.0]))
    n = np.asarray(turn) @ [0, 1, 0]
    f = np.array([[0, 1, 2], [0, 2, 3]])
    if np.cross(q[1] - q[0], q[2] - q[0]) @ n < 0:
        f = f[:, ::-1]
    s = Solid()
    s.add(q[f], uv[f], np.broadcast_to(n, (2, 3, 3)), 160)
    (into or m.s).take(s)


def ringed(m, names, rings, marks, shades=()):
    """Plates between outlines of a turret, each half given from the middle of its front to the middle of its tail."""
    for row, (low, high) in enumerate(zip(rings[:-1], rings[1:])):
        for i in range(len(low) - 1):
            a, b, c, d = (np.array(q, float) for q in (low[i], low[i + 1], high[i + 1], high[i]))
            mid = (a + b + c + d) / 4
            m.plate(f"{names}{row}{i}", [a, b, c, d], [mid[0], mid[1] - low[len(low) // 2][1] * 0.3, 0.2 if row else -0.4],
                    marks.get((row, i), ()), pair=True)


def whip(m, at, high, base):
    """An aerial: a sprung foot and a thin whip."""
    sides = 5 if m.fine else 3
    m.tube([(base, 0), (base * 0.8, 1.3), (0.13, 1.5), (0.1, high), (0, high + 0.02)], sides, at, UP, "gun", crease=50)


# ---------------------------------------------------------------- the Main Battle Tank

def main_battle_tank(m):
    fine = m.fine
    m.running([(-13.9, 4.25, 2.15, "drive"), (13.9, 4.2, 1.85, "wheel")] + [(y, 2.12, 1.78, "wheel") for y in np.linspace(-10.9, 10.7, 7)],
              6.5, 9.9, 72, 11)
    m.box((12.8, 29.0, 4.6), (0, -0.6, 4.4), skin="dark")
    # The long, flat front, its lip over the tracks, and the nose.
    W = 10.0
    m.plate("glacis", [(-W, 6.2, 9.1), (W, 6.2, 9.1), (W, 15.4, 7.45), (-W, 15.4, 7.45)], (0, 0.2, 1), [
        seam((-6.2, 6.2, 9.1), (-6.2, 15.4, 7.45)), seam((6.2, 6.2, 9.1), (6.2, 15.4, 7.45)),
        seam((-6.2, 13.1, 7.85), (6.2, 13.1, 7.85)), bolts((-5.4, 14.1, 7.7), (5.4, 14.1, 7.7), 9),
        panel([(-8.9, 7.4, 8.9), (-7.1, 11.2, 8.2)]), panel([(8.9, 7.4, 8.9), (7.1, 11.2, 8.2)])])
    m.plate("lip", [(6.1, 15.4, 7.45), (W, 15.4, 7.45), (W, 17.2, 6.35), (6.1, 17.2, 6.35)], (0, 0.5, 1), pair=True)
    m.plate("nose", [(-6.1, 15.4, 7.45), (6.1, 15.4, 7.45), (6.1, 16.4, 6.5), (-6.1, 16.4, 6.5)], (0, 1, 1))
    m.plate("chin", [(-6.1, 16.4, 6.5), (6.1, 16.4, 6.5), (6.1, 14.0, 2.4), (-6.1, 14.0, 2.4)], (0, 1, -0.3), [
        seam((-6.1, 15.6, 5.1), (6.1, 15.6, 5.1)), bolts((-5.2, 16.0, 5.8), (5.2, 16.0, 5.8), 8)])
    m.plate("deck", [(-W, -6.8, 9.1), (W, -6.8, 9.1), (W, 6.2, 9.1), (-W, 6.2, 9.1)], (0, 0, 1))
    # The engine deck stands a little higher and carries the louvres.
    e, hi = 8.7, 9.75
    m.plate("engine", [(-e, -15.9, hi), (e, -15.9, hi), (e, -6.8, hi), (-e, -6.8, hi)], (0, 0, 1), [
        panel([(-8.0, -15.0, hi), (-3.4, -10.6, hi)], 7), panel([(8.0, -15.0, hi), (3.4, -10.6, hi)], 7),
        panel([(-2.7, -15.0, hi), (2.7, -11.0, hi)]), seam((-e, -10.0, hi), (e, -10.0, hi)),
        bolts((-2.2, -14.5, hi), (2.2, -14.5, hi), 4), bolts((-2.2, -11.5, hi), (2.2, -11.5, hi), 4)])
    m.plate("brim", [(e, -15.9, hi), (e, -6.8, hi), (W, -6.4, 9.1), (W, -16.1, 9.1)], (1, 0, 1), pair=True)
    m.plate("ledge", [(-e, -6.8, hi), (e, -6.8, hi), (W, -6.4, 9.1), (-W, -6.4, 9.1)], (0, 1, 1))
    m.plate("back", [(-W, -16.1, 9.1), (W, -16.1, 9.1), (W, -16.1, 5.7), (-W, -16.1, 5.7)], (0, -1, 0), [
        panel([(-5.6, -16.1, 8.7), (5.6, -16.1, 6.2)], 7), panel([(-9.4, -16.1, 8.6), (-7.0, -16.1, 7.2)]),
        panel([(9.4, -16.1, 8.6), (7.0, -16.1, 7.2)])])
    m.plate("backtop", [(-e, -15.9, hi), (e, -15.9, hi), (W, -16.1, 9.1), (-W, -16.1, 9.1)], (0, -1, 1))
    m.plate("tail", [(-6.2, -16.1, 5.7), (6.2, -16.1, 5.7), (6.2, -15.1, 2.4), (-6.2, -15.1, 2.4)], (0, -1, -0.2), [
        bolts((-5.4, -15.9, 5.0), (5.4, -15.9, 5.0), 7)])
    # Side skirts: six slabs with a bevelled top. The wheels show under them and the tail one leaves the drive wheel free.
    cuts = [-15.9, -11.3, -6.2, -1.0, 4.2, 9.4, 14.7]
    x0, x1 = 10.05, 10.75
    for i, (a, b) in enumerate(zip(cuts[:-1], cuts[1:])):
        a, b = a + 0.1, b - 0.1
        foot = [(a, 5.6), (b, 4.35)] if i == 0 else [(a, 3.95), (b, 5.1)] if i == 5 else [(a, 3.95), (b, 3.95)]
        ring = [(x1, *foot[0]), (x1, *foot[1]), (x1, b, 8.0), (x1, a, 8.0)]
        m.plate(f"skirt{i}", ring, (1, 0, 0), [
            bolts((x1, a + 0.7, 7.5), (x1, b - 0.7, 7.5), 4), seam((x1, a, 5.4), (x1, b, 5.4), 0.4, 0.4)], pair=True)
        m.plate(f"slope{i}", [(x1, a, 8.0), (x1, b, 8.0), (x0, b, 8.85), (x0, a, 8.85)], (1, 0, 1), pair=True)
        if fine:
            for y, z in ((a, foot[0][1]), (b, foot[1][1])):
                m.plate("skirtend", [(x0 - 0.1, y, z), (x1, y, z), (x1, y, 8.0), (x0, y, 8.85)], (0, y - (a + b) / 2, 0), pair=True, shade=0.6)

    # The turret: long flat cheeks swept back from the gun, undercut below, a flat roof with a worn rim.
    foot = [(0, 6.9, 9.5), (2.5, 6.9, 9.5), (6.7, 2.6, 9.4), (6.9, -6.0, 9.6), (6.2, -9.4, 10.6), (0, -9.4, 10.6)]
    waist = [(0, 8.5, 10.6), (2.5, 8.5, 10.6), (7.8, 3.6, 10.5), (8.0, -6.0, 10.6), (7.0, -10.2, 11.2), (0, -10.2, 11.2)]
    roof = [(0, 6.6, 13.5), (2.2, 6.6, 13.5), (6.5, 2.5, 14.1), (6.8, -5.8, 14.2), (6.0, -9.9, 14.0), (0, -9.9, 14.0)]
    ringed(m, "turret", [foot, waist, roof], {
        (1, 1): [seam((3.6, 7.5, 10.6), (3.4, 5.5, 13.6), 0.4, 0.5), bolts((3.0, 7.6, 11.2), (7.0, 3.8, 11.2), 6)],
        (1, 2): [seam((8, 0.4, 10.5), (6.7, 0.4, 14.1)), seam((8, -3.0, 10.5), (6.7, -3.0, 14.1), 0.4, 0.5)],
        (1, 4): [panel([(1, -10.1, 13.4), (5, -10.1, 11.7)])]})
    whole = roof[1:-1] + [(-x, y, z) for x, y, z in reversed(roof[1:-1])]
    m.plate("roof", whole, (0, 0, 1), [
        seam((-6.7, -5.6, 14.2), (6.7, -5.6, 14.2)), seam((0, -5.6, 14.2), (0, -9.8, 14)), panel([(-5.4, -9.3, 14), (-0.8, -6.2, 14)]),
        panel([(5.4, -9.3, 14), (0.8, -6.2, 14)]), seam((-6.4, 2.4, 14.1), (6.4, 2.4, 14.1), 0.4, 0.5),
        bolts((-6.0, -4.9, 14.2), (6.0, -4.9, 14.2), 9)])
    m.tube([(6.6, 0), (6.6, 0.8)], (10, 14, 20)[fine], (0, -1.4, 8.95), UP, "gun")

    # The gun: a wedge of a shield, a thick sleeve in lengths, the fume chest halfway, the sight at the muzzle.
    g, z = m.gun, 11.95
    m.hexa([(1.35, 10.2, 11.2), (-1.35, 10.2, 11.2), (-2.3, 7.2, 10.7), (2.3, 7.2, 10.7),
            (1.2, 9.8, 12.75), (-1.2, 9.8, 12.75), (-2.1, 6.6, 13.55), (2.1, 6.6, 13.55)], into=g)
    a, b, c = 0.8, 0.7, 0.92
    long = [(1.1, 9.6), (1.05, 10.6), (a, 10.8), (a, 14.3), (c, 14.6), (c, 17.2), (a, 17.5), (b, 21.0), (b, 24.6), (0.86, 24.7), (0.86, 25.6), (0.45, 25.62)]
    if fine == WHOLE:
        long[3:3] = [(a, 12.4), (a + 0.1, 12.45), (a + 0.1, 12.75), (a, 12.8)]
        long[-5:-5] = [(b + 0.12, 21.05), (b + 0.12, 21.35), (b, 21.4)]
    if not fine:
        long = [(1.0, 9.8), (a, 14.3), (c, 14.6), (c, 17.2), (b, 17.5), (0.78, 25.6), (0.4, 25.62)]
    m.tube(long, (6, 9, 12)[fine], (0, 0, z), AHEAD, "gun", g)
    m.disc("bore", 0.5, (5, 7, 10)[fine], (0, 25.63, z), AHEAD, into=g)
    if fine:
        m.box((0.5, 0.5, 0.35), (0, 25.1, z + 0.95), skin="dark", into=g)
        m.disc("bore", 0.3, 6, (-1.0, 10.15, 12.2), AHEAD, into=g)

    # The commander's hatch, right, ringed with sights, and his machine gun; the loader's, left.
    x, y, top = -3.2, -1.6, 14.15
    m.tube([(2.25, 0), (2.15, 0.75), (1.8, 0.95), (1.55, 0.95)], (9, 12, 18)[fine], (x, y, top), UP, "pipe")
    m.tube([(1.6, 0.9), (1.45, 1.3), (0.8, 1.55), (0, 1.6)], (8, 10, 14)[fine], (x, y, top), UP, "pipe", crease=50)
    for i in range(6):
        turn = turned(2, i * 60 + 30)
        m.box((1.1, 0.5, 0.62), np.add((x, y, top + 0.75), turn @ [0, 2.0, 0]), turn, front="glass")
    gx, gy, gz = x + 0.3, y + 2.6, top + 2.1
    m.box((0.62, 2.7, 0.85), (gx, gy - 0.5, gz), skin="dark")
    m.box((0.5, 0.5, 1.7), (gx, gy, gz - 1.0), skin="dark")
    m.tube([(0.24, 0), (0.17, 0.2), (0.15, 3.3), (0.24, 3.35), (0.24, 3.9), (0, 3.92)], 5 if fine else 3, (gx, gy + 0.8, gz + 0.1), AHEAD, "gun")
    m.box((0.9, 1.2, 0.95), (gx - 0.75, gy - 0.4, gz - 0.1))
    x, y = 3.1, -2.2
    m.tube([(1.85, 0), (1.8, 0.4), (1.5, 0.5), (0, 0.62)], (8, 11, 16)[fine], (x, y, top), UP, "pipe", crease=50)
    if fine:
        m.box((0.9, 0.3, 0.3), (x, y - 1.75, top + 0.45), skin="dark")
        m.box((1.1, 0.35, 0.22), (x, y + 0.5, top + 0.66), skin="dark")
        m.box((0.42, 2.2, 0.55), (x + 0.2, y + 2.2, top + 1.2), skin="dark")
        m.tube([(0.16, 0), (0.13, 2.4), (0, 2.42)], 4, (x + 0.2, y + 3.2, top + 1.25), AHEAD, "gun")
        m.box((0.3, 0.3, 1.1), (x + 0.2, y + 2.0, top + 0.5), skin="dark")
    # The gunner's sight in its armoured box, and the commander's in a drum.
    m.box((2.3, 2.5, 1.5), (-4.2, 3.0, 14.65), skin="hull", top=(0.86, 0.8))
    pane(m, "glass", (1.5, 0.85), (-4.2, 4.24, 14.72), turned(0, 11))
    m.tube([(1.0, 0), (1.0, 1.5), (0.8, 1.75), (0, 1.8)], (7, 9, 12)[fine], (3.2, 2.5, 14.05), UP, "pipe")
    pane(m, "glass", (1.1, 0.75), (3.2, 3.54, 14.95), UP)

    # Smoke launchers on both cheeks: two rows of three, fanned out.
    for side in (1, -1):
        for i in range(3):
            for row in range(2):
                way = turned(2, -side * (28 + 17 * i)) @ turned(0, 24)
                at = np.array([side * (6.75 + 0.42 * i), 4.55 - 0.72 * i, 11.75 + row * 0.9])
                m.tube([(0.44, 0), (0.44, 1.25)], (4, 6, 9)[fine], at, way @ AHEAD, "gun")
                m.disc("bore", 0.44, (4, 6, 9)[fine], at + way @ [0, 1.24, 0], way @ AHEAD)
        turn = turned(2, -side * 48)
        m.box((2.5, 0.9, 2.0), (side * 7.15, 3.35, 12.2), turn, "dark")
        # A long bin on each side, and the rail over it.
        m.box((1.35, 6.3, 2.0), (side * 8.35, -3.9, 11.9), top=(0.85, 0.97))
        if fine:
            for y in (-6.0, -3.9, -1.8):
                m.box((0.16, 0.42, 0.62), (side * 9.0, y, 12.3), skin="dark")
            m.box((0.14, 6.6, 0.14), (side * 8.5, -3.9, 13.35), skin="dark")
            for y in (-7.0, -0.9):
                m.box((0.14, 0.14, 0.6), (side * 8.5, y, 13.1), skin="dark")

    # The basket behind, full of rolls and packs.
    y0, y1 = -10.2, -13.6
    m.box((12.6, 3.4, 0.3), (0, (y0 + y1) / 2, 11.0), skin="dark")
    m.tube([(0, -3.2), (0.95, -3.1), (0.95, 3.1), (0, 3.2)], (6, 8, 12)[fine], (2.7, -12.4, 12.1), OUT, "roll", crease=50)
    m.tube([(0, -2.4), (0.85, -2.3), (0.85, 2.3), (0, 2.4)], (6, 8, 12)[fine], (2.9, -11.2, 13.3), OUT, "roll", crease=50)
    m.box((2.5, 2.4, 2.5), (-2.0, -11.9, 12.4), skin="canvas", top=(0.8, 0.75))
    m.box((2.3, 2.3, 2.0), (-4.7, -11.8, 12.1), turned(2, 8), "canvas", (0.8, 0.8))
    for x in (1.0, 4.4) if fine else ():
        m.tube([(1.03, -0.16), (1.03, 0.16)], 8, (x, -12.4, 12.1), OUT, "gun")
    for z in (12.0, 13.0):
        m.box((12.8, 0.16, 0.18), (0, y1, z), skin="dark")
        m.box((0.16, 3.4, 0.18), (6.3, (y0 + y1) / 2, z), skin="dark", pair=True)
    for x in (6.3, 3.2, 0):
        m.box((0.18, 0.18, 2.1), (x, y1, 12.0), skin="dark", pair=x > 0)
    whip(m, (5.6, -9.0, 14.0), 7.0, 0.32)
    whip(m, (-5.6, -9.0, 14.0), 4.6, 0.32)

    # On the hull: the driver's hatch with three sights, lamps in guards, hooks, a tow cable, tail lamps.
    turn = turned(0, -10.2)
    m.box((3.4, 2.6, 0.5), (0, 9.3, 8.75), turn, top=(0.86, 0.86))
    for x in (-1.15, 0, 1.15):
        m.box((0.95, 0.5, 0.55), (x, 10.8, 8.6), turn, front="glass")
    for side in (1, -1):
        m.box((2.3, 1.1, 1.15), (side * 7.9, 14.0, 8.15), top=(0.92, 0.7))
        pane(m, "lamp", (1.8, 0.7), (side * 7.9, 14.5, 8.12), turned(0, 14))
        if fine:
            m.box((0.55, 0.9, 1.0), (side * 4.3, 16.4, 5.6), skin="dark")
            m.box((1.1, 0.3, 0.55), (side * 8.2, -16.2, 8.0), skin="dark")
            m.box((0.55, 0.8, 0.9), (side * 4.6, -16.2, 4.6), skin="dark")


# ---------------------------------------------------------------- the Autonomous Armour

def autonomous_armour(m):
    fine = m.fine
    wheels = [(y, 2.72, 2.35, "wheel") for y in np.linspace(-9.7, 9.5, 5)]
    m.running([(-14.0, 4.5, 2.1, "wheel"), (13.9, 4.65, 2.45, "drive")] + wheels, 6.5, 10.1, 64, 11)
    m.box((12.8, 28.0, 5.6), (0, -0.8, 4.9), skin="dark")
    # A tall hull of folded plates: side, shoulder, deck; ahead they draw in to a chiselled prow between the tracks.
    X, D, H = 10.5, 8.0, 12.1
    side = [(X, -15.2, 7.2), (X, -12.4, 5.6), (X, 5.0, 5.6), (X, 5.0, 9.5), (X, -15.2, 9.5)]
    m.plate("side", side, (1, 0, 0), [
        seam((X, -8.6, 5.4), (X, -8.6, 9.5)), seam((X, -2.0, 5.4), (X, -2.0, 9.5)), bolts((X, -14.6, 9.0), (X, 4.4, 9.0), 16),
        bolts((X, -11.8, 6.1), (X, 4.4, 6.1), 13), panel([(X, 0.0, 8.5), (X, 3.8, 6.8)], 5, 0.4), panel([(X, -7.6, 8.4), (X, -3.0, 6.7)])],
        pair=True)
    m.plate("sidefront", [(X, 5.0, 5.6), (X, 5.0, 9.5), (X, 14.4, 8.25), (X, 13.6, 7.3), (X, 10.8, 5.6)], (1, 0, 0), [
        bolts((X, 5.8, 8.8), (X, 13.4, 7.9), 6), seam((X, 9.2, 5.4), (X, 9.2, 9.2))], pair=True)
    m.plate("shoulder", [(X, -15.2, 9.5), (X, 5.0, 9.5), (D, 5.0, H), (D, -14.6, H)], (1, 0, 1), [
        seam((X, -8.6, 9.5), (D, -8.6, H)), seam((X, -2.0, 9.5), (D, -2.0, H)), bolts((D + 0.3, -14, 11.8), (D + 0.3, 4.4, 11.8), 14)], pair=True)
    m.plate("cheek", [(X, 5.0, 9.5), (X, 14.4, 8.25), (6.3, 14.9, 8.6), (D, 5.0, H)], (1, 0.5, 1), [
        seam((X, 9.6, 8.9), (7.2, 9.9, 10.4)), bolts((X - 0.4, 5.6, 9.7), (X - 0.4, 13.8, 8.5), 7)], pair=True)
    m.plate("lip", [(X, 14.4, 8.25), (6.3, 14.9, 8.6), (6.3, 15.0, 7.2), (X, 14.5, 6.9)], (0, 1, 0), pair=True)
    m.plate("deck", [(-D, -14.6, H), (D, -14.6, H), (D, 5.0, H), (-D, 5.0, H)], (0, 0, 1), [
        panel([(-6.9, -13.9, H), (-1.6, -8.9, H)], 8), panel([(6.9, -13.9, H), (1.6, -8.9, H)], 8), seam((-D, -7.9, H), (D, -7.9, H)),
        seam((0, -14.6, H), (0, -7.9, H)), bolts((-7.4, -8.4, H), (7.4, -8.4, H), 12)])
    m.plate("glacis", [(-D, 5.0, H), (D, 5.0, H), (6.3, 14.9, 8.6), (-6.3, 14.9, 8.6)], (0, 0.3, 1), [
        seam((-7.3, 9.0, 10.6), (7.3, 9.0, 10.6)), seam((-3.3, 9.0, 10.7), (-2.7, 14.9, 8.6)), seam((3.3, 9.0, 10.7), (2.7, 14.9, 8.6)),
        bolts((-6.6, 9.7, 10.4), (6.6, 9.7, 10.4), 12), bolts((-5.8, 14.2, 8.8), (5.8, 14.2, 8.8), 10),
        panel([(-2.4, 6.0, 11.7), (2.4, 8.2, 10.9)])])
    m.plate("prow", [(-6.3, 14.9, 8.6), (6.3, 14.9, 8.6), (5.9, 16.3, 6.4), (-5.9, 16.3, 6.4)], (0, 1, 0.3), [
        seam((-2.2, 14.9, 8.6), (-2.0, 16.3, 6.4)), seam((2.2, 14.9, 8.6), (2.0, 16.3, 6.4)), bolts((-5.5, 15.3, 8.0), (5.5, 15.3, 8.0), 10)])
    m.plate("chin", [(-5.9, 16.3, 6.4), (5.9, 16.3, 6.4), (5.6, 13.4, 2.6), (-5.6, 13.4, 2.6)], (0, 1, -0.4), [
        bolts((-5, 15.6, 5.5), (5, 15.6, 5.5), 8)])
    m.plate("prowside", [(6.3, 14.9, 8.6), (5.9, 16.3, 6.4), (5.6, 13.4, 2.6), (6.3, 12.6, 5.4)], (1, 0, 0), pair=True, shade=0.7)
    m.plate("back", [(-D, -14.6, H), (D, -14.6, H), (X, -15.2, 9.5), (X, -15.2, 7.2), (6.4, -15.2, 5.8), (-6.4, -15.2, 5.8), (-X, -15.2, 7.2), (-X, -15.2, 9.5)],
            (0, -1, 0.1), [panel([(-4.4, -15.1, 11.2), (4.4, -15.1, 6.6)]), panel([(-3.4, -15.1, 10.4), (3.4, -15.1, 8.6)], 5),
                           panel([(-9.4, -15.1, 9.0), (-6.0, -15.1, 7.7)], 4), panel([(9.4, -15.1, 9.0), (6.0, -15.1, 7.7)], 4)])
    m.plate("tail", [(-6.4, -15.2, 5.8), (6.4, -15.2, 5.8), (6.0, -14.0, 2.6), (-6.0, -14.0, 2.6)], (0, -1, -0.3))
    # Boxes of armour bolted along the shoulders, vents, lamps in hoods, tow hooks.
    lean = math.degrees(math.atan2(H - 9.5, X - D))
    for side in (1, -1):
        turn = turned(1, side * lean)
        for y, w in ((-12.0, 4.6), (-5.4, 5.0), (1.6, 4.4)):
            m.box((2.3, w, 0.56), (side * 9.3, y, 10.92), turn, top=(0.84, 0.92))
        for y in (-6.4, 3.3):
            m.box((1.5, 1.9, 0.6), (side * 6.6, y, H + 0.3), top=(0.85, 0.85))
        m.box((2.9, 1.9, 1.25), (side * 8.45, 13.3, 8.95), turned(0, -7), top=(0.88, 0.72))
        pane(m, "lamp", (2.1, 0.62), (side * 8.45, 14.22, 8.8), turned(0, 9))
        if fine:
            for y in (15.75, 16.0):
                m.box((0.3, 1.0, 1.1), (side * 4.1 + (y - 15.9) * 3.4, 16.0, 6.9), skin="dark")
            m.box((1.1, 0.4, 0.4), (side * 4.1, 16.5, 6.7), skin="dark")
            m.box((1.4, 0.35, 0.6), (side * 9.2, -15.3, 10.0), skin="dark")
            m.box((0.5, 0.9, 0.9), (side * 4.6, -15.4, 5.0), skin="dark")
    m.box((3.0, 1.5, 0.45), (0, 7.2, 11.45), turned(0, -19), top=(0.8, 0.7))
    if fine:
        m.tube([(0.75, 0), (0.75, 1.0), (0.55, 1.2), (0, 1.22)], 8, (0, -11.5, H), UP, "pipe")

    # The unmanned turret: small, faceted, on a dark ring.
    y = -1.6
    m.tube([(5.5, 0), (5.5, 0.35), (4.7, 0.4), (4.7, 1.0)], (10, 14, 20)[fine], (0, y, H), UP, "gun")
    foot = [(0, 4.6 + y, 12.9), (1.9, 4.6 + y, 12.9), (4.3, 2.4 + y, 12.9), (4.5, -4.4 + y, 12.9), (3.4, -6.4 + y, 12.9), (0, -6.4 + y, 12.9)]
    waist = [(0, 6.2 + y, 14.2), (1.8, 6.2 + y, 14.2), (5.4, 2.9 + y, 14.1), (5.6, -5.0 + y, 14.1), (4.1, -7.6 + y, 14.1), (0, -7.6 + y, 14.1)]
    roof = [(0, 4.2 + y, 16.4), (1.5, 4.2 + y, 16.4), (3.9, 1.8 + y, 16.9), (4.1, -4.4 + y, 16.9), (3.2, -6.8 + y, 16.6), (0, -6.8 + y, 16.6)]
    ringed(m, "turret", [foot, waist, roof], {
        (1, 1): [bolts((2.4, 5.4 + y, 14.5), (5.0, 3.0 + y, 14.5), 4), bolts((1.9, 4.2 + y, 16.1), (3.8, 2.2 + y, 16.4), 3)],
        (1, 2): [seam((5.5, -1.6 + y, 14.1), (4.0, -1.6 + y, 16.9)), bolts((5.4, -4.4 + y, 14.6), (5.4, 2.2 + y, 14.6), 6),
                 panel([(5.0, -4.2 + y, 16.2), (5.0, -2.2 + y, 14.9)], 3, 0.3)]})
    whole = roof[1:-1] + [(-x, q, z) for x, q, z in reversed(roof[1:-1])]
    m.plate("roof", whole, (0, 0, 1), [seam((-4, -3.9 + y, 16.9), (4, -3.9 + y, 16.9)), panel([(-3.2, -3.2 + y, 16.9), (-0.9, 0.4 + y, 16.9)]),
                                       bolts((-3.6, -4.6 + y, 16.9), (3.6, -4.6 + y, 16.9), 7)])
    # Rocket boxes on its cheeks, two by two.
    for side in (1, -1):
        turn = turned(2, -side * 12)
        at = np.array([side * 5.3, 0.5, 15.3])
        m.box((1.7, 2.9, 2.2), at, turn, top=(0.95, 0.95))
        for i in range(4):
            m.disc("bore", 0.5, 7 if fine else 4, at + turn @ [(i % 2 - 0.5) * 0.92, 1.48, (i // 2 - 0.5) * 1.0], turn @ AHEAD)
    # The cannon: short, sleeved, with a heavy slotted brake.
    g, z = m.gun, 14.75
    m.hexa([(1.15, 6.6, 13.8), (-1.15, 6.6, 13.8), (-1.7, 3.6, 13.4), (1.7, 3.6, 13.4),
            (1.0, 6.3, 15.6), (-1.0, 6.3, 15.6), (-1.45, 2.6, 16.3), (1.45, 2.6, 16.3)], into=g)
    long = [(1.12, 6.2), (1.12, 7.3), (0.86, 7.5), (0.8, 11.2), (0.56, 11.4), (0.52, 14.7), (0.98, 14.8), (0.98, 15.6), (0.6, 15.65), (0.6, 16.2),
            (0.98, 16.25), (0.98, 17.0), (0.6, 17.05), (0.6, 17.5), (0.9, 17.55), (0.9, 18.2), (0.4, 18.22)]
    if not fine:
        long = [(1.1, 6.3), (0.8, 11.2), (0.56, 11.4), (0.54, 14.7), (1.0, 14.8), (1.0, 18.2), (0.4, 18.22)]
    m.tube(long, (6, 9, 12)[fine], (0, 0, z), AHEAD, "gun", g)
    m.disc("bore", 0.55, (5, 7, 10)[fine], (0, 18.23, z), AHEAD, into=g)
    # The mast: a turning head with two eyes, high over everything, and a second eye beside the gun.
    sx, sy = 0.9, -2.6
    m.tube([(1.35, 0), (1.35, 0.45), (0.75, 0.6), (0.7, 1.7)], (6, 9, 12)[fine], (sx, sy, 16.85), UP, "gun")
    m.box((3.6, 2.5, 2.1), (sx, sy, 19.5), top=(0.92, 0.86))
    m.box((3.9, 0.9, 0.25), (sx, sy + 1.15, 20.6), skin="dark")
    for dx, r in ((0.82, 0.74), (-0.88, 0.62)):
        m.disc("lens", r, 9 if fine else 6, (sx + dx, sy + 1.24, 19.45), turned(0, 5) @ AHEAD)
    m.box((2.3, 2.2, 1.5), (-2.4, 0.2, 17.4), top=(0.9, 0.85))
    m.disc("lens", 0.56, 8 if fine else 5, (-2.4, 1.25, 17.4), turned(0, 7) @ AHEAD)
    if fine:
        m.box((1.0, 1.7, 0.8), (3.0, -5.6, 17.2), skin="dark")
    whip(m, (3.2, -7.4, 16.6), 6.6, 0.36)
    whip(m, (-3.2, -7.4, 16.6), 5.4, 0.36)


# ---------------------------------------------------------------- the pack

VEHICLES = {"main-battle-tank": main_battle_tank, "autonomous-armour": autonomous_armour}


def make(name, sheet, fine, draft):
    m = Vehicle(sheet, fine)
    VEHICLES[name](m)
    whole = m.s.all()
    gun = m.gun.all()
    bone = np.r_[np.ones(len(whole[0]), int), np.full(len(gun[0]), 2)]
    p, uv, n, gloss = (np.concatenate(q) for q in zip(whole, gun))
    if fine == NEAR and not draft:
        keep = tank.seen(p)
        p, uv, n, gloss, bone = (q[keep] for q in (p, uv, n, gloss, bone))
    return p + [0, 0, STONE], uv, n, gloss, bone


def level(sheet, k, faces, ways):
    """One copy: the stone, then the vehicle, whatever is alike shared."""
    p, uv, n, gloss, bone = faces
    base, order = tank.stone(k)
    solid = np.concatenate([p, base["p"][order[:, ::-1]].astype(float)])
    base["n"][:, 3] = np.round(np.clip(tank.openness(solid, base["p"].astype(float), base["n"][:, :3] / 127.0, ways), 0, 1) * 127)
    # A plate has its shadows in its paint, so one figure does for all of it: a dark corner would drag the whole plate down.
    shade = tank.openness(solid, p.reshape(-1, 3), n.reshape(-1, 3), ways).reshape(-1, 3)
    own = (uv[:, 0, 0] // TAG).astype(int) - 1
    plates = np.array([w not in sheet.shared for w in sheet.names])
    middle = p.mean(1)
    mid = tank.openness(solid, middle, n.mean(1), ways)
    for q in np.unique(own[plates[own]]):
        size = np.linalg.norm(np.cross(p[own == q][:, 1] - p[own == q][:, 0], p[own == q][:, 2] - p[own == q][:, 0]), axis=1)
        shade[own == q] = max((mid[own == q] * size).sum() / size.sum(), 0.45)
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


def poses(name, first, kick):
    """The first pack's movements, and a third bone: the gun slides back in its shield as it fires, then runs out again."""
    old = np.frombuffer(first("poses.f32"), "<f4").reshape(67, 2, 3, 4)
    new = np.concatenate([old, old[:, 1:2]], 1).copy()
    slide = np.interp(np.arange(36), [12, 13.5, 15, 28], [0, 1, 0.94, 0])
    slide[16:29] = 0.94 * (1 - np.linspace(0, 1, 15)[2:] ** 1.6)
    new[1:37, 2, :, 3] -= new[1:37, 2, :, 1] * slide[:, None] * kick
    return new.astype("<f4").tobytes()


def build(name, draft=False):
    def first(file):
        return subprocess.check_output(["git", "show", f"{FIRST}:assets/tabletop/unit-{name}/{file}"], cwd=ROOT)
    ways = 24 if draft else 64
    sheet = Sheet(LOOK[name])
    pictures(sheet)
    sheet.shared = set(sheet.names)
    near, far, whole = (make(name, sheet, fine, draft) for fine in (NEAR, FAR, WHOLE))
    sheet.lay()

    def free(place, way):
        return tank.openness(whole[0], place.reshape(-1, 3) + [0, 0, STONE], way.reshape(-1, 3), ways * 5 // 8).reshape(place.shape[:2])
    paint = BytesIO()
    sheet.paint(free).save(paint, "WEBP", quality=QUALITY, method=6)
    corners, order, holds, levels = [], [], [], []
    for k, faces in enumerate((near, far)):
        v, i, h = level(sheet, k, faces, ways)
        levels.append({"corners": [sum(map(len, corners)), len(v)], "indices": [sum(a.size for a in order), int(i.size)]})
        corners.append(v)
        order.append(i)
        holds.append(h)
    p = np.concatenate(corners)["p"]
    files = {"mesh.i": b"".join(a.tobytes() for a in order), "mesh.v": b"".join(a.tobytes() for a in corners), "paint.webp": paint.getvalue(),
             "poses.f32": poses(name, first, 2.2 if name == "main-battle-tank" else 1.5), "skin.v": b"".join(a.tobytes() for a in holds)}
    m = json.loads(first("manifest.json"))
    m["bones"] = 3
    m["models"] = {name: {"high": round(float(p[:, 2].max()), 3), "levels": levels, "radius": round(float(np.hypot(p[:, 0], p[:, 1]).max()), 3)}}
    m["paint"] = {"quality": QUALITY, "size": list(SIZE)}
    m["sha256"] = {f: hashlib.sha256(b).hexdigest() for f, b in files.items()}
    files["manifest.json"] = json.dumps(m, sort_keys=True).encode()
    print(name, "triangles", [q["indices"][1] // 3 for q in levels], "corners", [q["corners"][1] for q in levels],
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
