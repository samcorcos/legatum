#!/usr/bin/env python3
"""Build the 3D map's Biplane, Fighter and Bomber: `assets/tabletop/unit-{biplane,fighter,bomber}/`.

    python3 tools/art/tabletop/units/propellers.py                 write the packs
    python3 tools/art/tabletop/units/propellers.py --out DIR bomber    write one somewhere else

Needs NumPy and Pillow, and Git: the stone, the swept stand and the poses come from the packs at SOURCE. Every shape and
colour of the aircraft is a number in this file. No painting is read. `propellers.json` holds what was measured and the targets.

Map units: x to the aircraft's left, y ahead, z up. The renderer's turning propellers (#3669) count on the hubs, on blades
that are parts of their own, and on blades no thicker than 0.14 either side of the hub.
"""
import argparse
import hashlib
import json
import subprocess
from io import BytesIO
from pathlib import Path

import numpy as np
from PIL import Image

SOURCE = "7450f6e19f3f2c27316f774be2e4493509fe028f"
ROOT = Path(__file__).resolve().parents[4]
CORNER = np.dtype([("p", "<f4", 3), ("n", "i1", 4), ("uv", "<u2", 2), ("extra", "u1", 4)])
SHEET = np.array([768, 512])
STONE = 2.775
PI = np.pi


# ---------------------------------------------------------------- numbers

def mix(a, b, t):
    t = np.asarray(t, float)
    return a * (1 - t) + b * t


def step(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def curve(at, table):
    """A smooth line through the rows of a table, first column first, that never overshoots them."""
    t = np.asarray(sorted(table), float)
    x, y = t[:, 0], t[:, 1:]
    h, d = np.diff(x)[:, None], np.diff(y, axis=0) / np.diff(x)[:, None]
    m = np.zeros_like(y)
    with np.errstate(divide="ignore", invalid="ignore"):
        inner = 2 * d[1:] * d[:-1] / (d[1:] + d[:-1])
    m[1:-1] = np.where(d[1:] * d[:-1] > 0, inner, 0)
    m[0], m[-1] = d[0], d[-1]
    at = np.clip(np.asarray(at, float), x[0], x[-1])
    k = np.clip(np.searchsorted(x, at, "right") - 1, 0, len(x) - 2)
    s = ((at - x[k]) / h[k, 0])[..., None]
    return ((2 * s**3 - 3 * s**2 + 1) * y[k] + (s**3 - 2 * s**2 + s) * h[k] * m[k]
            + (3 * s**2 - 2 * s**3) * y[k + 1] + (s**3 - s**2) * h[k] * m[k + 1])


def noise(a, b, seed, cell):
    """Soft blotches between -1 and 1 over two coordinates in map units."""
    dots = np.random.RandomState(seed).uniform(-1, 1, (64, 64))
    a, b = np.asarray(a) / cell[0] + 700, np.asarray(b) / cell[1] + 700
    i, j = np.floor(a).astype(int), np.floor(b).astype(int)
    s, t = a - i, b - j
    s, t = s * s * (3 - 2 * s), t * t * (3 - 2 * t)
    at = lambda u, v: dots[u % 64, v % 64]
    return mix(mix(at(i, j), at(i, j + 1), t), mix(at(i + 1, j), at(i + 1, j + 1), t), s)


# ---------------------------------------------------------------- paint

OLIVE, OLIVE_PALE = np.array([133, 123, 81.0]), np.array([196, 186, 146.0])
METAL, METAL_PALE = np.array([184, 180, 170.0]), np.array([222, 218, 206.0])
CREAM, CREAM_DARK = np.array([226, 204, 164.0]), np.array([164, 126, 84.0])
WOOD = np.array([188, 102, 46.0])
DARK = np.array([38, 37, 36.0])
RUBBER = np.array([66, 63, 60.0])
LEATHER = np.array([118, 48, 32.0])
YELLOW = np.array([232, 176, 34.0])


def tone(rgb, a, b, seed, strength=0.12):
    """Brush marks and a little drift from warm to cool."""
    g = 0.5 * noise(a, b, seed, (3.1, 2.3)) + 0.3 * noise(a, b, seed + 1, (0.9, 1.3)) + 0.2 * noise(a, b, seed + 2, (0.35, 0.3))
    rgb = np.broadcast_to(rgb, np.shape(a) + (3,))
    return rgb * (1 + strength * 1.6 * g)[..., None] + np.array([5, 1, -5]) * g[..., None]


def over(rgb, top, share):
    return mix(rgb, np.asarray(top, float), np.clip(share, 0, 1)[..., None])


def seam(rgb, away, wide=0.065, dark=0.34, light=0.14):
    """A joint between two plates: a dark line with a worn edge beside it. `away` is the distance from it."""
    away = np.asarray(away)
    rgb = rgb * (1 - dark * np.clip(1.5 - np.abs(away) / wide, 0, 1))[..., None]
    return rgb * (1 + light * np.exp(-(((away - 2.4 * wide) / (1.2 * wide)) ** 2)))[..., None]


def near_to(x, places):
    """The signed distance to the nearest of some lines."""
    d = np.stack([np.asarray(x) - p for p in places])
    return np.take_along_axis(d, np.abs(d).argmin(0)[None], 0)[0]


def rivets(rgb, along, away, gap=0.62, dark=0.2):
    dots = np.exp(-(((along / gap) % 1 - 0.5) * gap / 0.085) ** 2 - (np.asarray(away) / 0.085) ** 2)
    return rgb * (1 - dark * dots)[..., None]


def worn(rgb, away, pale, seed, a, b, reach=0.35, strength=0.7):
    """Paint rubbed off along an edge."""
    ragged = 0.5 + 0.5 * noise(a, b, seed, (0.5, 0.5))
    return over(rgb, pale, strength * np.exp(-(np.maximum(away, 0) / reach) ** 1.4) * (0.35 + 0.65 * ragged))


def glazing(across, down, bars, frame, seed=0, sky=0.25):
    """Panes in a frame: dark inside, with the sky lying along one shoulder. `bars` is the distance to the nearest bar."""
    depth = np.array([40, 62, 80.0]) + np.array([20, 28, 32.0]) * noise(across, down, 50 + seed, (0.9, 0.7))[..., None]
    # Keep the light narrow: a broad one turns the whole canopy white at map size.
    shine = np.exp(-(((across - sky) / 0.09) ** 2)) + np.exp(-(((across + sky) / 0.09) ** 2))
    shine = 0.6 * shine + 0.15 * step(0.5, 0.95, np.abs(across))
    glass = over(depth, [176, 204, 214], shine)
    edge = np.clip(1.5 - np.abs(bars) / 0.11, 0, 1)
    return over(glass * (1 - 0.35 * np.exp(-((np.abs(bars) - 0.2) / 0.12) ** 2))[..., None], frame, edge)


class Sheet:
    """Patches of paint, set in the parts of the sheet the stone doesn't use. Near and far copies share them."""
    BLEED = 3

    def __init__(self):
        self.jobs, self.at = {}, {}

    def ask(self, name, size, color):
        self.jobs.setdefault(name, (int(round(size[0])), int(round(size[1])), color))

    def lay(self):
        # Shelves on the left part, then under the stone's own picture.
        x, y, high, pad = 0, 0, 0, 2 * self.BLEED
        for name, (w, h, _) in sorted(self.jobs.items(), key=lambda j: (-j[1][1], j[0])):
            right = 512 if y < 256 else 768
            if x + w + pad > right:
                x, y, high = 0, y + high, 0
                if y < 256 < y + h + pad:
                    y = 256 if x + w + pad > 512 else y
                right = 512 if y < 256 else 768
            assert x + w + pad <= right and y + h + pad <= 512, f"no room for {name}: {w} by {h} at {y}"
            self.at[name] = (x + self.BLEED, y + self.BLEED, w, h)
            x, high = x + w + pad, max(high, h + pad)
        return y + high

    def uv(self, name, s, t):
        x, y, w, h = self.at[name]
        return np.stack(np.broadcast_arrays(x + np.asarray(s) * w, y + np.asarray(t) * h), -1)

    def paint(self, old):
        out = np.asarray(old.convert("RGB")).astype(float).copy()
        out[:, :512] = out[256:] = [70, 66, 52]
        for name, (x, y, w, h) in self.at.items():
            b = self.BLEED
            t, s = np.mgrid[-b:h + b, -b:w + b] + 0.5
            c = self.jobs[name][2](np.clip(s / w, 0, 1), np.clip(t / h, 0, 1))
            out[y - b:y + h + b, x - b:x + w + b] = c
        return Image.fromarray(np.rint(np.clip(out, 0, 255)).astype("u1"))


# ---------------------------------------------------------------- shapes

class Craft:
    """Triangles, each corner with its place, its place on a patch, and its direction."""

    def __init__(self, sheet, near):
        self.sheet, self.near = sheet, near
        self.p, self.n, self.uv, self.gloss = [], [], [], []

    def add(self, p, f, name, st, middle, crease=50, gloss=45, mirror=False):
        """Faces over shared places. `middle` is a point inside for each place: faces look away from it."""
        p, f, st, middle = np.asarray(p, float), np.asarray(f, int), np.asarray(st, float), np.asarray(middle, float)
        q = p[f]
        flat = np.cross(q[:, 1] - q[:, 0], q[:, 2] - q[:, 0])
        big = np.linalg.norm(flat, axis=1) > 1e-6
        f, q, flat = f[big], q[big], flat[big]
        if ((q.mean(1) - middle[f].mean(1)) * flat).sum() < 0:
            f, q, flat = f[:, ::-1], q[:, ::-1], -flat
        unit = flat / np.linalg.norm(flat, axis=1, keepdims=True)
        _, spot = np.unique(np.round(q.reshape(-1, 3), 4), axis=0, return_inverse=True)
        spot = spot.reshape(-1)
        n = np.zeros((len(spot), 3))
        order = np.argsort(spot, kind="stable")
        for group in np.split(order, np.flatnonzero(np.diff(spot[order])) + 1):
            own = group // 3
            n[group] = (unit[own] @ unit[own].T > np.cos(np.radians(crease))) @ flat[own]
        n = (n / np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-9)).reshape(-1, 3, 3)
        for side in ((1, -1) if mirror else (1,)):
            self.p.append(q * [side, 1, 1])
            self.n.append(n * [side, 1, 1])
            self.uv.append((name, st[f]))
            self.gloss.append(np.full(q.shape[:2], gloss))

    def skin(self, name, place, s, t, size, color, st=None, skip=None, crease=50, gloss=45, mirror=False, move=None):
        """A sheet stretched over place(s, t). `color(p, s, t)` paints it, and `st` says where on its patch a point lies."""
        s, t = np.asarray(s, float), np.asarray(t, float)
        S, T = np.meshgrid(s, t, indexing="ij")
        if move:
            S, T = move(S, T)
        own = st or (lambda a, b: (a, b))
        if color:
            self.sheet.ask(name, size, color)
        p = place(S, T).reshape(-1, 3)
        middle = np.repeat(place(np.repeat(s[:, None], 9, 1), np.linspace(t[0], t[-1], 10)[None, :-1] * np.ones((len(s), 1))).mean(1), len(t), 0)
        cells = [(i, j) for i in range(len(s) - 1) for j in range(len(t) - 1) if not (skip and skip(i, j))]
        faces = []
        for i, j in cells:
            a, b, c, d = i * len(t) + j, i * len(t) + j + 1, (i + 1) * len(t) + j, (i + 1) * len(t) + j + 1
            # The shorter way across, the same on both halves.
            one = np.linalg.norm(p[a] - p[d]) <= np.linalg.norm(p[b] - p[c]) + 1e-6
            faces += [(a, b, d), (a, d, c)] if one else [(a, b, c), (b, d, c)]
        u, v = own(S, T)
        self.add(p, faces, name, np.stack([u, v], -1).reshape(-1, 2), middle, crease, gloss, mirror)

    def turned(self, name, at, axis, profile, sides, spots, crease=40, gloss=45, mirror=False, phase=0.0):
        """Rings round a line: `profile` holds how far along and the radius, `spots` the place on the patch for each
        ring and angle."""
        axis = np.asarray(axis, float)
        side = np.cross(axis, [0, 0, 1.0]) if abs(axis[2]) < 0.9 else np.array([1.0, 0, 0])
        side /= np.linalg.norm(side)
        up = np.cross(side, axis)
        a = np.linspace(0, 2 * PI, sides + 1) + phase
        profile = np.asarray(profile, float)
        ring = np.cos(a)[:, None] * up + np.sin(a)[:, None] * side
        p = np.asarray(at) + profile[:, None, :1] * axis + profile[:, None, 1:] * ring
        st = np.array([[spots(k, x) for x in a] for k in range(len(profile))])
        # The middle runs along the line, moved in from each end, so that end faces look out as well.
        for k in range(len(profile) - 1):
            pair = p[k:k + 2].reshape(-1, 3)
            n = sides + 1
            f = [t for j in range(sides) for t in ((j, j + 1, n + j + 1), (j, n + j + 1, n + j))]
            self.band = getattr(self, "band", [])
            self.band.append((pair, f, st[k:k + 2].reshape(-1, 2)))
        pp = np.concatenate([b[0] for b in self.band])
        ff = np.concatenate([np.asarray(b[1]) + 2 * (sides + 1) * i for i, b in enumerate(self.band)])
        ss = np.concatenate([b[2] for b in self.band])
        self.band = []
        # Outward is to the left of the way the profile goes.
        d = np.diff(profile, axis=0)
        out = np.repeat(d[:, 0:1], 2 * (sides + 1), 0) * np.tile(ring, (2 * len(d), 1)) - np.repeat(d[:, 1:2], 2 * (sides + 1), 0) * axis
        self.add(pp, ff, name, ss, pp - 0.1 * out, crease, gloss, mirror)

    def bar(self, name, a, b, wide, along=(0, 1, 0), sides=4, spot=((0, 0), (1, 1)), crease=30, gloss=45, mirror=False, taper=1.0, cap=False):
        """A strut from a to b. `wide` is half its size along `along` and across it."""
        a, b, along = np.asarray(a, float), np.asarray(b, float), np.asarray(along, float)
        line = (b - a) / np.linalg.norm(b - a)
        u = along - line * (along @ line)
        u /= np.linalg.norm(u)
        v = np.cross(line, u)
        turn = np.linspace(0, 2 * PI, sides + 1) + (PI / sides if sides == 4 else 0)
        grow = np.sqrt(2) if sides == 4 else 1
        ring = grow * (np.cos(turn)[:, None] * u * wide[0] + np.sin(turn)[:, None] * v * wide[1])
        p = np.concatenate([a + ring, b + taper * ring])
        n = sides + 1
        f = [t for j in range(sides) for t in ((j, j + 1, n + j + 1), (j, n + j + 1, n + j))]
        (s0, t0), (s1, t1) = spot
        share = np.abs(np.linspace(-1, 1, n))
        st = np.concatenate([np.stack([mix(s0, s1, share), np.full(n, t)], -1) for t in (t0, t1)])
        mid = np.concatenate([np.repeat(a[None], n, 0), np.repeat(b[None], n, 0)])
        if cap:
            f += [(n, n + j, n + j + 1) for j in range(1, sides - 1)]
            mid = mid - 0.05 * line
        self.add(p, f, name, st, mid, crease, gloss, mirror)

    def wing(self, name, place, reach, edges, thick, stations, colors, dense=8.5, mirror=True, crease=55, gloss=40, chord=None, root=0.0):
        """Half a wing, or a fin: place(a, y, h) puts a point that is `a` along it, `y` ahead and `h` off its middle.
        `edges(a)` gives its trailing and leading edge. `colors` paints its two faces (a, y, c)."""
        a = np.asarray(stations, float)
        far = max(edges(np.linspace(root, reach, 40))[1])
        low = min(edges(np.linspace(root, reach, 40))[0])
        top = chord or ([1, 0.6, 0.26, 0.07, 0] if self.near else [1, 0.45, 0])
        rim = lambda c: 2.2 * np.sqrt(np.maximum(c, 0)) * (1 - c) * (1 - 0.35 * c)
        rows = []
        for sign, color, face in ((1, colors[0], "top"), (-1, colors[1], "under")):
            c = np.array(top)
            A, C = np.meshgrid(a, c, indexing="ij")
            back, front = edges(A)
            y = mix(front, back, C)
            # Most of the thickness lies above, as on a real wing.
            h = rim(C) * thick(A) * (1 if sign > 0 else -0.55) * np.minimum(1, (front - back) / 1.5) ** 0.5
            h[-1] = 0  # closed at the tip
            rows.append((sign, face, color, place(A, y, h), place(A, y, 0 * h), A, y))
        for sign, face, color, p, mid, A, y in rows:
            patch = f"{name}-{face}"
            if color is None:
                patch = f"{name}-top"
            else:
                paint = lambda s, t, color=color: self._wing(color, s, t, root, reach, low, far, edges)
                self.sheet.ask(patch, ((reach - root) * dense, (far - low) * dense), paint)
            m = len(top)
            f = [t for i in range(len(a) - 1) for j in range(m - 1)
                 for t in ((i * m + j, i * m + j + 1, (i + 1) * m + j + 1), (i * m + j, (i + 1) * m + j + 1, (i + 1) * m + j))]
            st = np.stack([(A - root) / (reach - root), (far - y) / (far - low)], -1).reshape(-1, 2)
            inside = mid.reshape(-1, 3) - (p.reshape(-1, 3) - mid.reshape(-1, 3)) - 0.02 * sign * (place(A, y, 1 + 0 * A) - mid).reshape(-1, 3)
            self.add(p.reshape(-1, 3), f, patch, st, inside, crease, gloss, mirror)

    @staticmethod
    def _wing(color, s, t, root, reach, low, far, edges):
        a, y = root + s * (reach - root), far - t * (far - low)
        back, front = edges(a)
        return color(a, y, np.clip((front - y) / np.maximum(front - back, 0.3), 0, 1), np.minimum(front - y, y - back))

    def blades(self, name, hub, reach, count, wide, first, root=0.45):
        """A propeller: parts of their own, thin along y."""
        r = np.array([root, 0.3 * reach, 0.62 * reach, 0.88 * reach, reach] if self.near else [root, 0.5 * reach, reach])
        half = np.interp(r / reach, [0, 0.12, 0.3, 0.62, 0.88, 1], np.array([0.4, 0.45, 0.75, 1, 0.8, 0.28]) * wide)
        for k in range(count):
            b = first + 2 * PI * k / count
            u, v = np.array([np.sin(b), 0, np.cos(b)]), np.array([np.cos(b), 0, -np.sin(b)])
            p, st = [], []
            for ri, hi in zip(r, half):
                for side, y in ((-1, -0.1), (0, 0.13), (1, 0.08), (0, -0.12)):
                    p.append(hub + ri * u + side * hi * v + np.array([0, y, 0]))
                    st.append((0.5 + 0.5 * side, ri / reach))
            n = len(r)
            f = [t for i in range(n - 1) for j in range(4) for t in
                 ((4 * i + j, 4 * i + (j + 1) % 4, 4 * i + 4 + (j + 1) % 4), (4 * i + j, 4 * i + 4 + (j + 1) % 4, 4 * i + 4 + j))]
            f += [(4 * n - 4, 4 * n - 3, 4 * n - 2), (4 * n - 4, 4 * n - 2, 4 * n - 1)]
            mid = np.repeat(hub + r[:, None] * u, 4, 0) - 0.02 * u
            self.add(p, f, name, st, mid, 60, 60)

    def done(self):
        p, n = np.concatenate(self.p), np.concatenate(self.n)
        uv = np.concatenate([self.sheet.uv(name, st[..., 0], st[..., 1]) for name, st in self.uv])
        return p, n, uv, np.concatenate(self.gloss)


def tube(table, power=2.2):
    """A fuselage: rows of how far ahead, half its width, its middle's height, and how far it goes up and down from there.
    `t` runs from -1 to 1 round it with 0 on top."""
    t = np.asarray(sorted(table), float)
    first, last = t[0, 0], t[-1, 0]

    def place(s, a):
        s, a = np.broadcast_arrays(np.asarray(s, float), np.asarray(a, float))
        y = first + s * (last - first)
        w, mid, up, down = np.moveaxis(curve(y, table), -1, 0)
        c, d = np.cos(PI * a), np.sin(PI * a)
        bend = lambda v: np.sign(v) * np.abs(v) ** (2 / power)
        return np.stack([w * bend(d), y, mid + np.where(c > 0, up, down) * bend(c)], -1)

    place.share = lambda y: (np.asarray(y, float) - first) / (last - first)
    return place


def fold(s, t):
    return s, np.abs(t)


def around(k, folded=True):
    """Even steps from the back round to the belly on both sides."""
    return np.linspace(-1, 1, 2 * k + 1)


# ---------------------------------------------------------------- the three aircraft

def cloth(seed, ribs):
    """Cream fabric over ribs, stained along the seams and rubbed at the edges."""
    def color(a, y, c, edge):
        # The cloth sags between ribs: light on one flank, dark in the next.
        d = near_to(a, ribs)
        gap = np.median(np.diff(ribs))
        rgb = tone(CREAM, a, y, seed, 0.09)
        rgb = rgb * (1 + 0.06 * np.sin(2 * PI * d / gap))[..., None]
        rgb = over(rgb, CREAM_DARK, 0.5 * np.clip(1.3 - np.abs(d) / 0.085, 0, 1))
        stain = 0.5 + 0.5 * noise(a, y, seed + 7, (1.6, 1.1))
        rgb = over(rgb, CREAM_DARK, 0.22 * np.exp(-edge / 0.8) + 0.16 * stain**3)
        rgb = over(rgb, CREAM_DARK, 0.45 * (np.clip(1.2 - np.abs(c - 0.12) * 60, 0, 1) + np.clip(1.2 - np.abs(c - 0.72) * 50, 0, 1)) * step(0.3, 0.6, edge))
        return worn(rgb, edge, [244, 226, 188], seed + 9, a, y, 0.25, 0.6)
    return color


def plates(base, pale, seed, across, along, extra=None, strength=0.12):
    """Metal skin of a wing: joints across it at `across`, and along it at these shares of the chord."""
    def color(a, y, c, edge):
        rgb = tone(base, a, y, seed, strength)
        d = near_to(a, across)
        rgb = rivets(seam(rgb, d), y, np.abs(d) - 0.27)
        for share in along:
            e = (c - share) * 5
            rgb = rivets(seam(rgb, e), a, np.abs(e) - 0.27)
        rgb = worn(rgb, edge, pale, seed + 5, a, y, 0.4, 0.8)
        return extra(rgb, a, y, c, edge) if extra else rgb
    return color


def fuselage_paint(place, line, seed, rings, base=OLIVE, sides=None, extra=None, pale=OLIVE_PALE):
    """Olive over bare metal with the change along `line(y)`, joints at `rings`."""
    def color(s, t):
        p = place(s, t)
        x, y, z = np.moveaxis(p, -1, 0)
        run = z * 1.0 + 0.4 * np.abs(x)
        rgb = tone(base, y, run, seed)
        edge = z - line(y) - 0.12 * noise(y, run, seed + 3, (0.8, 0.8))
        if sides is not None:
            rgb = mix(tone(sides, y, run, seed + 20, 0.1), rgb, step(-0.05, 0.05, edge)[..., None])
        d = near_to(y, rings)
        rgb = rivets(seam(rgb, d), run, np.abs(d) - 0.27)
        for q in (0.3, 0.62):
            e = (t - q) * 6
            rgb = seam(rgb, e, 0.08, 0.3, 0.1)
        rgb = over(rgb, pale, 0.3 * np.clip(noise(y, run, seed + 11, (0.45, 0.45)) - 0.55, 0, 1) * 2)
        # Soil gathers under the belly.
        rgb = rgb * (1 - 0.18 * step(0.7, 1, t))[..., None]
        return extra(rgb, p, s, t) if extra else rgb
    return color


def radial(cylinders, lit):
    """The face of a radial engine: cylinders round a crankcase, black between."""
    def color(s, t):
        x, y = 2 * s - 1, 2 * t - 1
        r, a = np.hypot(x, y), np.arctan2(x, -y)
        k = np.abs(((a * cylinders / (2 * PI)) % 1) - 0.5) * 2
        fins = 0.78 + 0.22 * np.sin(r * 60)
        rgb = np.broadcast_to(DARK * 0.55, r.shape + (3,))
        rgb = over(rgb, lit * 1.0, np.clip(3.0 * (0.72 - k), 0, 1) * step(0.28, 0.36, r))
        rgb = rgb * np.where(r > 0.36, fins, 1)[..., None] * (1 - 0.65 * step(0.72, 1.0, r))[..., None]
        return over(rgb, lit * 1.15, step(0.34, 0.28, r))
    return color


def plain(rgb, seed, strength=0.14):
    return lambda s, t: tone(rgb, 9 * s, 9 * t, seed, strength)


def blade_paint(base, tip, seed):
    def color(s, t):
        rgb = tone(base, s * 1.4, t * 7, seed, 0.12) * (1 + 0.3 * (s - 0.35))[..., None]
        if tip is None:
            rgb = rgb * (1 + 0.1 * np.sin(t * 9 + 18 * s))[..., None]
            return over(rgb, base * 1.35, np.exp(-((s - 0.72) / 0.1) ** 2) * 0.5)
        return over(rgb, tip, step(0.86, 0.875, t))
    return color


def disc_spot(radii):
    return lambda k, a: (0.5 + 0.5 * radii[k] * np.sin(a), 0.5 - 0.5 * radii[k] * np.cos(a))


def strip_spot(rows):
    """Round a cowling: one patch for each half, so that the rings share their corners."""
    return lambda k, a: (rows[k], abs(((a / PI) + 1) % 2 - 1))


def biplane(m):
    near, axis, hub = m.near, 22.775, np.array([0, 12.8, 22.775])
    body = tube([(-15.6, 0.28, axis + 0.7, 0.42, 0.42), (-13.4, 0.7, axis + 0.6, 0.9, 0.95), (-10, 1.45, axis + 0.35, 1.6, 1.6),
                 (-6, 2.3, axis + 0.1, 2.35, 2.35), (-2, 2.95, axis, 2.95, 3.0), (3, 3.35, axis, 3.35, 3.4), (7.4, 3.5, axis, 3.5, 3.5)], 2.0)
    mid, long, half = body.share(-3.6), float(body.share(-1.0) - body.share(-3.6)), 0.245
    ribs = np.arange(-1, 24) * 1.72

    def deck(rgb, p, s, t):
        x, y, z = np.moveaxis(p, -1, 0)
        out = np.hypot((s - mid) / long, t / half)
        rgb = rgb * (1 - 0.45 * np.exp(-np.maximum(out - 1.1, 0) / 0.12))[..., None]
        # Shade where the lower wing and the cowling meet the body.
        rgb = rgb * (1 - 0.4 * np.exp(-np.abs(z - 20.9) / 0.5) * step(-2.2, -1, y))[..., None]
        return rgb * (1 - 0.45 * np.exp(-(7.4 - y) / 0.35))[..., None]

    stations = [-15.6, -13.4, -10, -7.4, -6.1, -4.7, -2.5, -1.1, 0.4, 3.6, 7.4] if near else [-15.6, -11.5, -7.4, -4.7, -2.5, 0, 7.4]
    k = 8 if near else 6
    s = body.share(stations)
    t = around(k)
    if near:
        # The cockpit: the net opens along an oval.
        t = np.array([-1, -0.86, -0.7, -0.55, -0.4, -half, -half * 0.55, 0, half * 0.55, half, 0.4, 0.55, 0.7, 0.86, 1])
        i0, i1, j0, j1 = 4, 7, 5, 9

        def oval(S, T):
            S, T = S.copy(), T.copy()
            for i in range(i0, i1 + 1):
                for j in range(j0, j1 + 1):
                    if i in (i0, i1) or j in (j0, j1):
                        u, v = (i - i0) / (i1 - i0) * 2 - 1, (j - j0) / (j1 - j0) * 2 - 1
                        r = max(abs(u), abs(v)) / np.hypot(u, v)
                        S[i, j], T[i, j] = mid + long * u * r, half * v * r
            return S, T
        hole = lambda i, j: i0 <= i < i1 and j0 <= j < j1
    else:
        oval = hole = None
    paint = fuselage_paint(body, lambda y: 0 * y, 11, [-12.2, -8.4, 0.8, 4.2], extra=deck)
    m.skin("body", body, s, t, (23 * 12, 90), paint, fold, hole, 45, 55, move=oval)

    # A leather lip round the cockpit, and the hollow below it with its seat.
    a = np.linspace(0, 2 * PI, (12 if near else 8) + 1)
    rim = lambda grow, lift: body(mid + long * grow * np.cos(a), half * grow * np.sin(a)) + np.array([0, 0, 1.0]) * lift
    m.sheet.ask("lip", (24, 12), plain(np.array([104, 68, 48.0]), 31, 0.2))
    m.sheet.ask("seat", (44, 44), lambda s, t: over(
        tone(LEATHER * 1.05, 4 * s, 4 * t, 33, 0.15) * (0.82 + 0.28 * np.cos(2 * PI * 7 * t))[..., None],
        DARK * 0.55, step(0.46, 0.62, s)))
    rows = [rim(1.1, -0.02), rim(1.07, 0.22), rim(0.96, 0.2), rim(0.9, -0.3)] if near else [rim(1.1, -0.02), rim(1.0, 0.24)]
    n = len(a)
    ring_faces = lambda count: [f for i in range(count - 1) for j in range(n - 1)
                                for f in ((i * n + j, i * n + j + 1, (i + 1) * n + j + 1), (i * n + j, (i + 1) * n + j + 1, (i + 1) * n + j))]
    p = np.concatenate(rows)
    core = np.concatenate([rim(1.02, -0.3)] * len(rows))
    st = np.concatenate([np.stack([np.full(n, i / 3), np.abs(np.linspace(-1, 1, n))], -1) for i in range(len(rows))])
    m.add(p, ring_faces(len(rows)), "lip", st, core, 70, 90)
    floor = body(mid, 0.0) - [0, 0, 1.9 if near else -0.3]
    bowl = np.concatenate([rim(0.9, -0.3) if near else rim(1.0, 0.24), [floor]])
    look = np.stack([0.5 + 0.5 * np.cos(a), 0.5 + 0.5 * np.sin(a)], -1)
    m.add(bowl, [(j, j + 1, n) for j in range(n - 1)], "seat", np.concatenate([look, [[0.55, 0.5]]]), np.repeat([floor - [0, 0, 9]], n + 1, 0), 20, 30)

    # The cowling, and nine cylinders set back in it.
    rows = [(-5.6, 3.5), (-5.45, 3.78), (-3.4, 3.88), (-1.7, 3.72), (-1.0, 3.35), (-0.95, 2.95), (-2.1, 2.8)]
    places = [0, 0.04, 0.42, 0.74, 0.9, 0.97, 1]
    if not near:
        rows, places = [(-5.6, 3.35)] + [rows[i] for i in (1, 3, 4, 5, 6)], [0] + [places[i] for i in (1, 3, 4, 5, 6)]

    def cowl(s, t):
        rgb = tone(OLIVE * 1.05, 6 * s, 11 * t, 41)
        for q in (0.12, 0.46, 0.8):
            e = (s - q) * 6.2
            rgb = rivets(seam(rgb, e), 11 * t, np.abs(e) - 0.27)
        rgb = seam(rgb, near_to(t, (0.24, 0.5, 0.78)) * 11, 0.08)
        rgb = over(rgb, OLIVE_PALE * 1.12, 0.65 * np.exp(-((s - 0.91) / 0.035) ** 2))
        return over(rgb, DARK * 0.5, step(0.955, 0.985, s))

    sides = 20 if near else 12
    m.sheet.ask("cowl", (62, 104), cowl)
    m.turned("cowl", hub, (0, 1, 0), rows, sides, strip_spot(places), 50, 70)
    m.sheet.ask("engine", (72, 72), radial(9, np.array([172, 164, 150.0])))
    m.turned("engine", hub, (0, 1, 0), [(-2.05, 2.85), (-1.9, 0.0)], sides, disc_spot([1, 0]), 40, 60)
    if near:
        for i in range(9):
            b = 2 * PI * (i + 0.5) / 9
            u, v = np.array([-np.sin(b), 0, np.cos(b)]), np.array([np.cos(b), 0, np.sin(b)])
            q = [hub + r * u + side * w * v + [0, y, 0] for r, w in ((0.7, 0.34), (2.72, 0.46))
                 for side, y in ((-1, -2.0), (0, -1.15), (1, -2.0))]
            st = [(0.5 + 0.5 * r * -np.sin(b + side * w), 0.5 - 0.5 * r * np.cos(b + side * w)) for r, w in ((0.36, 0.05), (0.93, 0.12)) for side in (-1, 0, 1)]
            m.add(q, [(0, 1, 4), (0, 4, 3), (1, 2, 5), (1, 5, 4), (3, 4, 5)], "engine", st, np.repeat([hub + 1.5 * u + [0, -3, 0]], 6, 0), 20, 60)
    m.sheet.ask("boss", (20, 20), plain(OLIVE * 1.12, 45))
    m.turned("boss", hub, (0, 1, 0), [(-1.9, 0.95), (0.3, 0.95), (0.85, 0.62), (1.05, 0.0)] if near else [(-2.05, 0.95), (0.4, 0.9), (1.0, 0)],
             10 if near else 7, lambda k, a: (0.5 + 0.4 * np.sin(a), 0.1 + 0.25 * k), 50, 90)
    m.sheet.ask("blade", (18, 78), blade_paint(WOOD, None, 47))
    m.blades("blade", hub, 7.4, 2, 0.78, np.radians(-28), 0.4)

    # Wings of cloth. Both have round tips.
    def edges(root_back, root_front, reach, round_):
        def at(a):
            tip = np.sqrt(np.maximum(1 - np.clip((a - reach + round_) / round_, 0, 1) ** 2.4, 0.0))
            middle, h = (root_back + root_front) / 2 - 0.3, (root_front - root_back) / 2
            return middle - (h - 0.3) * tip, middle + (h + 0.3) * tip
        return at

    tips = lambda reach, r: [reach - r * q for q in ((1, 0.68, 0.42, 0.21, 0.07, 0.005) if near else (1, 0.45, 0.15, 0.01))]
    upper = lambda a, y, h: np.stack([a, y, 26.6 + h], -1)
    lower = lambda a, y, h: np.stack([a, y - 0.6, 20.55 + 0.02 * a + h], -1)
    shade = cloth(63, ribs)

    m.wing("upper", upper, 17.5, edges(-0.8, 6.6, 17.5, 3.7), lambda a: 0.62 + 0 * a, [0, 8] + tips(17.5, 3.7),
           (cloth(61, ribs), None), 11.5, crease=70, gloss=20)
    m.wing("lower", lower, 16.8, edges(-0.9, 6.8, 16.8, 3.6), lambda a: 0.6 + 0 * a, [2.2, 9] + tips(16.8, 3.6),
           (shade, None), 11.5, crease=70, gloss=20, root=2.2)
    tail = lambda a, y, h: np.stack([a, y, 23.5 + h], -1)
    m.wing("tail", tail, 6.4, edges(-15.7, -11.0, 6.4, 2.2), lambda a: 0.36 + 0 * a, [0] + tips(6.4, 2.2),
           (cloth(67, np.arange(-1, 10) * 1.25), None), 11.5, crease=70, gloss=20, chord=[1, 0.5, 0.1, 0] if near else [1, 0.4, 0])

    # A rounded fin with its rudder.
    def fin_edges(a):
        q = np.clip(a / 4.3, 0, 1)
        return -16.1 + 1.5 * q**5, -9.8 - 1.8 * q - 2.6 * q**4

    def fin_paint(a, y, c, edge):
        rgb = tone(OLIVE, y, a, 71)
        rgb = seam(rgb, y + 13.8, 0.1, 0.5, 0.25)
        rgb = rivets(rgb, a, np.abs(y + 13.8) - 0.3)
        return worn(rgb, edge, OLIVE_PALE, 73, y, a, 0.3, 0.7)

    m.wing("fin", lambda a, y, h: np.stack([h * 0.8, y, 23.1 + a], -1), 4.3, fin_edges, lambda a: 0.42 * (1 - 0.5 * a / 4.3),
           [0, 1.4, 2.5, 3.3, 3.9, 4.18, 4.296] if near else [0, 1.9, 3.4, 4.26], (fin_paint, None), 11.5, mirror=False, chord=[1, 0.5, 0.1, 0] if near else [1, 0.4, 0])

    # Struts of orange wood with olive shoes, wires left out.
    def strut(s, t):
        rgb = tone(WOOD * 1.05, 2 * s, 8 * t, 81, 0.14) * (0.8 + 0.35 * s)[..., None]
        return over(rgb, OLIVE * 0.95, np.maximum(step(0.13, 0.11, t), step(0.87, 0.89, t)))

    m.sheet.ask("strut", (12, 64), strut)
    for x in (11.6,):
        for y in (4.6, -0.2):
            m.bar("strut", (x - 0.2, y - 0.3, 20.7), (x + 0.25, y + 0.5, 26.7), (0.46, 0.2), mirror=True, gloss=70)
    for y in (4.9, 0.9):
        m.bar("strut", (2.3, y - 0.2, 24.6), (3.2, y + 0.2, 26.65), (0.42, 0.18), mirror=True, gloss=70)

    # Wheels on a V of struts, with a spreader between them.
    axle = np.array([0, 7.4, 15.7])
    m.sheet.ask("leg", (10, 20), plain(OLIVE * 1.15, 85))
    m.bar("leg", (2.1, 8.9, 20.4), axle + [3.5, 0.1, 0], (0.24, 0.17), mirror=True)
    m.bar("leg", (2.1, 4.0, 20.2), axle + [3.5, -0.1, 0], (0.24, 0.17), mirror=True)
    m.bar("leg", axle - [4.7, 0, 0], axle + [4.7, 0, 0], (0.2, 0.2))

    def wheel(s, t):
        r = np.hypot(2 * s - 1, 2 * t - 1)
        rgb = tone(CREAM * 0.8, 4 * s, 4 * t, 87, 0.16)
        rgb = rgb * (1 - 0.35 * step(0.62, 0.72, r))[..., None]
        rgb = over(rgb, tone(RUBBER, 5 * s, 5 * t, 88), step(0.7, 0.74, r))
        rgb = over(rgb, RUBBER * 1.5, 0.6 * np.exp(-((r - 0.86) / 0.05) ** 2))
        return over(rgb, OLIVE * 1.3, step(0.26, 0.22, r)) * (1 - 0.5 * np.exp(-((r - 0.27) / 0.04) ** 2))[..., None]

    m.sheet.ask("wheel", (52, 52), wheel)
    rows = [(0.72, 0.0), (0.5, 0.6), (0.34, 1.85), (0.38, 2.35), (0, 2.6), (-0.38, 2.35), (-0.34, 1.85), (-0.42, 0)]
    look = [0, 0.24, 0.72, 0.86, 1, 0.86, 0.72, 0]
    if not near:
        rows, look = [rows[i] for i in (0, 3, 5, 7)], [look[i] for i in (0, 3, 5, 7)]
    m.turned("wheel", axle + [4.2, 0, 0], (1, 0, 0), rows[::-1], 14 if near else 9, disc_spot(look[::-1]), 50, 40, mirror=True)
    # The skid.
    m.bar("leg", (0, -14.2, 22.8), (0, -15.3, 21.7), (0.2, 0.2))


def canopy_paint(bars, frame, seed, sky=0.25, inside=None):
    def color(s, t):
        rgb = glazing(2 * t - 1, 6 * s, bars(s, t), frame, seed, sky)
        return inside(rgb, s, t) if inside else rgb
    return color


def fighter(m):
    near, axis, hub = m.near, 22.775, np.array([0, 14.535, 22.775])
    body = tube([(-17.2, 0.22, axis + 0.6, 0.5, 0.45), (-15, 0.6, axis + 0.5, 0.85, 1.0), (-11.4, 1.1, axis + 0.4, 1.25, 1.5),
                 (-7.5, 1.55, axis + 0.25, 1.6, 2.1), (-2.5, 1.95, axis + 0.05, 2.0, 2.45), (3, 2.12, axis, 2.12, 2.5),
                 (8.5, 2.0, axis, 1.95, 2.15), (12, 1.78, axis, 1.72, 1.82), (13.9, 1.52, axis, 1.52, 1.54)], 2.35)
    line = lambda y: axis + np.interp(y, [-17.2, -12, -5, 0, 6, 9, 14], [0.9, 1.15, 1.35, 1.35, 1.4, 1.35, 1.0])

    def flank(rgb, p, s, t):
        x, y, z = np.moveaxis(p, -1, 0)
        rgb = rgb * (1 - 0.3 * np.exp(-np.abs(z - 21.2 - 0.02 * y) / 0.35) * step(-4, -2.5, y) * step(7.4, 6, y))[..., None]
        # Soot trails back from the exhausts.
        soot = step(12.3, 11, y) * step(-1, 7, y) * np.exp(-((z - 23.35) / 0.42) ** 2)
        rgb = over(rgb, [62, 50, 42], 0.62 * soot)
        rgb = over(rgb, OLIVE, step(13.05, 13.15, y))
        return rgb * (1 - 0.45 * np.exp(-(13.9 - y) / 0.25))[..., None]

    paint = fuselage_paint(body, line, 111, [-13.4, -9.8, -6.2, 0.6, 7.2, 13.1], sides=METAL, extra=flank)
    s = [-17.2, -15, -11.4, -7.6, -3, 2.5, 7.5, 11.5, 13.2, 13.9] if near else [-17.2, -11.6, -6, 1, 8, 13.9]
    m.skin("body", body, body.share(s), around(10 if near else 7), (31.1 * 10.5, 72), paint, fold, None, 55, 95)

    # The spinner and four black blades with yellow tips.
    def nose(s, t):
        rgb = tone(OLIVE * 1.12, 4 * s, 8 * t, 121)
        rgb = seam(rgb, (s - 0.12) * 3.4)
        return over(rgb, OLIVE_PALE * 1.15, 0.5 * step(0.8, 1, s))
    m.sheet.ask("nose", (34, 50), nose)
    # The first ring stands a little proud of the body's end, so that the two shells meet.
    rows = [(-0.7, 1.54), (0.1, 1.42), (1.0, 1.1), (1.9, 0.62), (2.45, 0.2), (2.6, 0)] if near else [(-0.7, 1.5), (0.9, 1.15), (2.55, 0)]
    m.turned("nose", hub, (0, 1, 0), rows, 14 if near else 8, strip_spot([0, 0.25, 0.5, 0.76, 0.95, 1] if near else [0, 0.5, 1]), 60, 100)
    m.sheet.ask("blade", (16, 72), blade_paint(np.array([62, 61, 60.0]), YELLOW, 123))
    m.blades("blade", hub, 6.6, 4, 0.62, np.radians(22), 0.9)

    # A clear drop canopy: the seat and its headrest show dark through it, and the sky lies along one shoulder.
    glass = tube([(-4.3, 0.12, 24.35, 0.2, 0.3), (-3.2, 0.72, 24.3, 0.95, 0.3), (-1.4, 1.2, 24.25, 1.72, 0.3), (0.8, 1.42, 24.25, 2.08, 0.3),
                  (2.6, 1.42, 24.25, 1.95, 0.3), (4.2, 1.28, 24.25, 1.25, 0.3), (5.9, 0.98, 24.3, 0.3, 0.3)], 2.0)
    shares = glass.share([2.75, 5.55, -0.9])

    def bars(s, t):
        hoops = near_to(s * 10.2, shares * 10.2)
        sill = (0.5 - np.abs(2 * t - 1) * 0.5) * 5.2 - 0.05
        post = np.where(s > shares[0], np.abs(np.abs(2 * t - 1) - 0.42) * 2.2, 9)
        return np.minimum(np.minimum(np.abs(hoops), np.abs(sill)), post)

    def cabin(rgb, s, t):
        # Seen through the glass: the headrest and the instrument board.
        a, y = 2 * t - 1, -4.3 + 10.2 * s
        shape = np.exp(-((y + 0.3) / 0.6) ** 2 - (a / 0.35) ** 2)
        rgb = over(rgb, [70, 52, 40], 0.75 * shape * (bars(s, t) > 0.2))
        return rgb
    s = [-4.3, -3.2, -1.4, 0.8, 2.75, 4.2, 5.9] if near else [-4.3, -2, 0.8, 3, 5.9]
    m.skin("canopy", glass, glass.share(s), np.linspace(-0.5, 0.5, 9 if near else 5), (104, 60),
           canopy_paint(bars, OLIVE * 1.12, 1, 0.3, cabin), lambda s, t: (s, t + 0.5), None, 70, 230)

    # Wings, low on the body, with a pale fairing at the root.
    def edges(a):
        q = a / 18.5
        tip = np.sqrt(np.maximum(1 - np.clip((a - 16.2) / 2.3, 0, 1) ** 2.4, 0))
        back, front = mix(-3.1, 1.0, q), mix(6.3, 4.5, q)
        mid, h = (back + front) / 2, (front - back) / 2
        return mid - h * tip, mid + h * tip

    def root(rgb, a, y, c, edge):
        # A thin band, as painted: a wide one runs into the pale stand and the wing looks cut off.
        curve_ = 2.6 + 0.6 * (2 * c - 1) ** 2
        rgb = mix(tone(METAL, y, a, 133, 0.1), rgb, step(-0.06, 0.06, a - curve_)[..., None])
        rgb = seam(rgb, a - curve_, 0.08, 0.35)
        # Flaps and ailerons end before the tip, and the gun ports smoke.
        rgb = over(rgb, DARK, 0.55 * np.exp(-((near_to(a, (6.4, 7.1, 7.8)) / 0.16) ** 2)) * step(0.1, 0.02, c))
        return rgb
    top = plates(OLIVE, OLIVE_PALE, 131, (6.0, 9.2, 12.4, 15.8), (0.3, 0.74), root)
    under = plates(METAL, METAL_PALE, 135, (6.0, 9.2, 12.4, 15.8), (0.3, 0.74))
    place = lambda a, y, h: np.stack([a, y, 20.95 + 0.075 * a + h], -1)
    m.wing("wing", place, 18.5, edges, lambda a: mix(0.95, 0.36, a / 18.5), [0.8, 2.6, 9, 16.2, 17.1, 17.75, 18.2, 18.42, 18.495] if near else [0.8, 9, 16.2, 17.55, 18.2, 18.48],
           (top, under), 11.5, gloss=70, root=0.8)

    # Tailplane and fin.
    def tail_edges(a):
        tip = np.sqrt(np.maximum(1 - np.clip((a - 5.7) / 1.3, 0, 1) ** 2.4, 0))
        back, front = -16.8 + 0.06 * a, -12.4 - 0.24 * a
        mid, h = (back + front) / 2, (front - back) / 2
        return mid - h * tip, mid + h * tip
    m.wing("tail", lambda a, y, h: np.stack([a, y, 23.6 + h], -1), 7.0, tail_edges, lambda a: mix(0.42, 0.2, a / 7.0),
           [0, 5.7, 6.3, 6.7, 6.92, 6.995] if near else [0, 5.7, 6.5, 6.95], (plates(OLIVE, OLIVE_PALE, 141, (2.6, 5.2), (0.58,)), None), 11.5, gloss=70,
           chord=[1, 0.5, 0.1, 0] if near else [1, 0.4, 0])

    def fin_edges(a):
        q = np.clip(a / 4.3, 0, 1)
        tip = np.sqrt(np.maximum(1 - np.clip((a - 3.5) / 0.8, 0, 1) ** 2.4, 0))
        front = np.interp(a, [0, 0.6, 1.4, 4.3], [-8.2, -10.8, -12.2, -13.8])
        back = -17.3 + 0.7 * q
        mid = mix(back, front, 0.45)
        return mix(mid, back, tip), mix(mid, front, tip)

    def fin_paint(a, y, c, edge):
        rgb = tone(OLIVE, y, a, 151)
        rgb = mix(tone(METAL, y, a, 153, 0.1), rgb, step(-0.05, 0.05, y + 15.4)[..., None])
        rgb = rivets(seam(rgb, y + 15.4), a, np.abs(y + 15.4) - 0.27)
        rgb = seam(rgb, a - 2.7, 0.08, 0.3)
        return worn(rgb, edge, OLIVE_PALE, 155, y, a, 0.28, 0.6)
    m.wing("fin", lambda a, y, h: np.stack([h * 0.9, y, 23.3 + a], -1), 4.3, fin_edges, lambda a: 0.42 * (1 - 0.5 * a / 4.3),
           [0, 0.6, 1.4, 3.5, 4.0, 4.28] if near else [0, 1.2, 3.5, 4.22], (fin_paint, None), 11.5, mirror=False, gloss=70,
           chord=[1, 0.5, 0.1, 0] if near else [1, 0.4, 0])

    # The scoop under the belly, its mouth dark.
    scoop = tube([(-7.6, 0.5, 20.9, 0.3, 0.12), (-4, 1.15, 20.7, 0.6, 1.05), (0.5, 1.25, 20.6, 0.6, 1.3), (3.2, 1.05, 20.5, 0.6, 1.0)], 2.6)

    def scoop_paint(s, t):
        rgb = tone(METAL, 10 * s, 5 * t, 161, 0.1)
        rgb = seam(rgb, near_to(s, (0.3, 0.72)) * 10.8)
        return over(rgb, METAL_PALE, 0.6 * step(0.95, 1, s))
    t = np.linspace(0.45, 1.55, 7 if near else 4)
    m.skin("scoop", scoop, scoop.share([-7.6, -4, 0.5, 3.2]), t, (70, 26), scoop_paint, lambda s, t: (s, np.abs(t - 1) / 0.56), None, 55, 90)
    lip = scoop(1.0, t)
    m.sheet.ask("dark", (10, 10), plain(DARK * 0.8, 163, 0.05))
    m.add(np.concatenate([lip, [lip.mean(0) - [0, 0.6, 0]]]), [(j, j + 1, len(t)) for j in range(len(t) - 1)], "dark",
          np.full((len(t) + 1, 2), 0.5), np.repeat([lip.mean(0) - [0, 5, 0]], len(t) + 1, 0), 20, 10)

    # Exhaust stubs, six a side, and the guns.
    m.sheet.ask("rust", (16, 16), lambda s, t: over(tone(np.array([108, 80, 66.0]), 4 * s, 4 * t, 165, 0.2), DARK * 0.7, step(0.66, 0.8, t)))
    if near:
        for i in range(6):
            y = 7.6 + 0.82 * i
            x = float(body(body.share(y), 0.4)[0])
            m.bar("rust", (x - 0.35, y + 0.18, 23.42), (x + 0.42, y - 0.2, 23.5), (0.27, 0.22), mirror=True, taper=0.85, cap=True, spot=((0.2, 0.1), (0.8, 0.6)))
        for x in (6.4, 7.1, 7.8):
            y = float(edges(np.array(x))[1])
            m.bar("dark", (x, y - 0.3, 20.95 + 0.075 * x), (x, y + 0.5, 20.95 + 0.075 * x), (0.12, 0.12), (1, 0, 0), sides=3, mirror=True)
    else:
        x = float(body(body.share(9.6), 0.4)[0])
        m.bar("rust", (x - 0.1, 7.3, 23.45), (x - 0.12, 11.9, 23.45), (0.24, 0.24), (1, 0, 0), mirror=True, spot=((0.2, 0.1), (0.8, 0.6)))


def bomber(m):
    near, axis = m.near, 23.0
    body = tube([(-17.0, 0.62, axis + 0.6, 0.8, 0.6), (-15.3, 0.88, axis + 0.55, 1.05, 0.85), (-11, 1.5, axis + 0.35, 1.6, 1.5), (-6, 1.95, axis + 0.1, 2.15, 2.15),
                 (1, 2.12, axis, 2.4, 2.55), (7, 2.12, axis, 2.4, 2.6), (11.6, 1.98, axis - 0.1, 2.1, 2.4), (13, 1.86, axis - 0.18, 1.92, 2.2)], 2.3)
    line = lambda y: axis + np.interp(y, [-17.0, -11, -4, 6, 13], [0.95, 0.95, 0.95, 0.95, 0.75])

    def flank(rgb, p, s, t):
        x, y, z = np.moveaxis(p, -1, 0)
        rgb = rgb * (1 - 0.35 * np.exp(-np.abs(z - 24.0) / 0.35) * step(-5, -4, y) * step(3.4, 2.4, y))[..., None]
        # The waist window, and glass for the tail gunner.
        box = np.maximum(np.abs(y + 8.6) - 0.75, np.abs(z - 23.4) - 0.6)
        rgb = over(rgb, OLIVE * 0.75, step(0.3, 0.2, box))
        rgb = over(rgb, [58, 72, 78], step(0.04, -0.04, box))
        rgb = over(rgb, [150, 168, 172], step(0.0, -0.1, box) * np.exp(-((y + 8.3 + 0.6 * (z - 23.4)) / 0.2) ** 2))
        return over(rgb, glazing(2 * t - 1, y, near_to(y, (-15.6, -16.9)), OLIVE * 1.2, 5), step(-15.45, -15.55, y) * step(23.35, 23.45, z))

    paint = fuselage_paint(body, line, 211, [-13.2, -10.6, -5.2, 3.6, 9.2, 12.0], sides=METAL, extra=flank)
    s = [-17.0, -15.3, -11, -6, 1, 7, 11.6, 13] if near else [-17.0, -11, -5, 6, 13]
    n = 10 if near else 7
    m.skin("body", body, body.share(s), around(n), (30 * 10.7, 80), paint, fold, None, 50, 60)
    end = body(0.0, around(n))
    m.sheet.ask("glass", (12, 12), lambda s, t: over(np.broadcast_to([54, 66, 72.0], s.shape + (3,)), [170, 188, 192], np.exp(-((s - t) / 0.2) ** 2)))
    m.add(np.concatenate([end, [end.mean(0) - [0, 0.5, 0]]]), [(j, j + 1, 2 * n + 1) for j in range(2 * n)], "glass",
          np.concatenate([np.stack([0.5 + 0.4 * np.sin(PI * around(n)), 0.5 - 0.4 * np.cos(PI * around(n))], -1), [[0.5, 0.5]]]),
          np.repeat([end.mean(0) + [0, 3, 0]], 2 * n + 2, 0), 30, 200)

    # The greenhouse nose: a full dome of panes, metal under the bombardier.
    dome = tube([(13, 1.86, axis - 0.18, 1.92, 2.2), (14.6, 1.72, axis - 0.24, 1.72, 2.0), (16.1, 1.3, axis - 0.34, 1.25, 1.5),
                 (17.0, 0.72, axis - 0.42, 0.7, 0.85), (17.35, 0.02, axis - 0.45, 0.02, 0.02)], 2.3)

    def panes(s, t):
        p = dome(s, t)
        hoops = np.abs(near_to(p[..., 1], (13.1, 14.6, 16.05)))
        r = np.maximum(np.hypot(p[..., 0], p[..., 2] - axis + 0.3), 0.05)
        ribs = np.abs(near_to(t, (0.0, 0.2, 0.4, 0.6))) * PI * r
        floor = np.abs(t - 0.6) * PI * r
        rgb = glazing(1.4 * (t - 0.42), p[..., 1], np.minimum(np.minimum(hoops, ribs), floor), OLIVE * 1.15, 3, -0.2)
        metal = tone(METAL, p[..., 1], 6 * t, 221, 0.1)
        metal = seam(metal, near_to(p[..., 1], (14.6,)))
        return mix(rgb, metal, step(0.6, 0.62, t)[..., None])
    s = [13, 14.6, 16.1, 17.0, 17.35] if near else [13, 15.4, 17.35]
    m.skin("dome", dome, dome.share(s), around(n), (4.35 * 19, 84), panes, fold, None, 60, 200)

    # The cockpit steps up out of the deck.
    cabin = tube([(3.6, 0.9, 25.0, 0.25, 0.2), (5.4, 1.35, 24.9, 1.15, 0.2), (7.6, 1.55, 24.8, 1.55, 0.2), (9.3, 1.5, 24.7, 1.3, 0.2), (11.6, 1.2, 24.4, 0.35, 0.2)], 2.6)
    marks = cabin.share([5.4, 7.5, 9.4, 11.2])

    def bars(s, t):
        a = np.abs(2 * t - 1)
        hoops = near_to(s, marks) * 8
        post = np.minimum(np.abs(a - 0.36), np.abs(a - 0.02)) * 3.4
        return np.minimum(np.minimum(np.abs(hoops), post), np.abs(0.86 - a) * 3.4)

    def roof(rgb, s, t):
        solid = np.maximum(step(marks[0], marks[0] - 0.01, s), step(0.86, 0.88, np.abs(2 * t - 1)))
        return mix(rgb, tone(OLIVE, 8 * s, 4 * t, 225), solid[..., None])
    s = [3.6, 5.4, 7.5, 9.4, 11.6] if near else [3.6, 6.4, 9.2, 11.6]
    m.skin("cabin", cabin, cabin.share(s), np.linspace(-0.5, 0.5, 9 if near else 5), (100, 66), canopy_paint(bars, OLIVE * 1.15, 7, 0.24, roof),
           lambda s, t: (s, t + 0.5), None, 45, 200)

    # The turret on the back, with two guns.
    seat = np.array([0, -3.4, 24.9])

    def ball(s, t):
        b = np.abs(near_to(t, (0.0, 0.25, 0.5, 0.75, 1.0))) * 3.5 * (1.05 - s)
        return glazing(1.6 * (t - 0.5), 3 * s, np.minimum(b, np.minimum(np.abs(s - 0.42) * 2.6, np.abs(s - 0.08) * 2.6)), OLIVE * 1.15, 9, 0.18)
    m.sheet.ask("ball", (40, 60), ball)
    rows = [(0, 1.5), (0.6, 1.46), (1.3, 1.02), (1.68, 0)] if near else [(0, 1.5), (0.9, 1.3), (1.68, 0)]
    m.turned("ball", seat, (0, 0, 1), rows, 12 if near else 8, strip_spot([0, 0.36, 0.72, 1] if near else [0, 0.5, 1]), 60, 200)
    m.sheet.ask("dark", (10, 10), plain(DARK * 1.1, 227, 0.05))
    m.bar("dark", seat + [0.38, -0.9, 0.75], seat + [0.38, -3.7, 1.15], (0.13, 0.13), (1, 0, 0), sides=3, mirror=True)
    if near:
        m.bar("dark", (0.3, 16.6, 22.2), (0.3, 18.2, 22.1), (0.1, 0.1), (1, 0, 0), sides=3)

    # Wings, with a gull's bend at the engines.
    def edges(a):
        tip = np.sqrt(np.maximum(1 - np.clip((a - 16.4) / 2.4, 0, 1) ** 2.4, 0))
        back, front = np.interp(a, [0, 5.6, 18.8], [-5.2, -5.2, -2.3]), np.interp(a, [0, 5.6, 18.8], [2.4, 1.95, 0.9])
        mid, h = (back + front) / 2, (front - back) / 2
        return mid - h * tip, mid + h * tip

    def soot(rgb, a, y, c, edge):
        rgb = over(rgb, [54, 46, 38], 0.5 * np.exp(-((np.abs(a - 5.6) - 1.7) / 0.5) ** 2) * step(0.1, 0.9, c))
        rgb = rgb * (1 - 0.3 * np.exp(-np.maximum(np.abs(a - 5.6) - 1.5, 0) / 0.4))[..., None]
        # Flaps and ailerons.
        return seam(rgb, near_to(a, (11.2, 16.6)), 0.1, 0.3)
    place = lambda a, y, h: np.stack([a, y, 23.55 + np.interp(a, [0, 5.6, 18.8], [0, 0.4, 0.45]) + h], -1)
    m.wing("wing", place, 18.8, edges, lambda a: mix(0.95, 0.38, a / 18.8), [1, 5.6, 11, 16.4, 17.3, 18.0, 18.5, 18.72, 18.795] if near else [1, 5.6, 16.4, 17.8, 18.5, 18.78],
           (plates(OLIVE, OLIVE_PALE, 231, (8.6, 11.2, 13.8, 16.4), (0.26, 0.72), soot), plates(METAL, METAL_PALE, 233, (8.6, 11.2, 13.8, 16.4), (0.26, 0.72))), 11.5, gloss=50, root=1.0)

    # Engines: a bright round cowling with a dark mouth, cooling flaps, and an olive nacelle that runs back under the wing.
    hub = np.array([5.59, 6.78, 23.08])
    rows = [(-13.0, 0.12), (-10.2, 0.95), (-6.8, 1.6), (-4.75, 1.86)] if near else [(-13.0, 0.12), (-8.4, 1.35), (-4.75, 1.86)]

    def pod(s, t):
        rgb = tone(OLIVE, 8 * s, 6 * t, 241)
        rgb = rivets(seam(rgb, near_to(s, (0.4, 0.72)) * 8.2), 6 * t, np.abs(near_to(s, (0.4, 0.72)) * 8.2) - 0.27)
        return rgb * (1 - 0.5 * step(0.93, 1, s))[..., None]
    m.sheet.ask("pod", (74, 44), pod)
    m.turned("pod", hub, (0, 1, 0), rows, 12 if near else 8, strip_spot([(r[0] + 13) / 8.25 for r in rows]), 60, 50, mirror=True)

    def cowl(s, t):
        rgb = tone(METAL_PALE, 4 * s, 7 * t, 243, 0.08)
        flaps = near_to(t * 9, np.arange(0, 10))
        rgb = np.where((s < 0.24)[..., None], seam(tone(OLIVE, 4 * s, 7 * t, 245), flaps * 0.8, 0.08), rgb)
        rgb = seam(rgb, (s - 0.24) * 4.4, 0.09, 0.6)
        rgb = rivets(seam(rgb, (s - 0.56) * 4.4, 0.07, 0.35), 7 * t, np.abs(s - 0.56) * 4.4 - 0.25)
        rgb = np.where((s > 0.24)[..., None], seam(rgb, near_to(t, (0.33, 0.68)) * 7, 0.07, 0.35), rgb)
        rgb = over(rgb, [240, 237, 228], 0.7 * np.exp(-((s - 0.86) / 0.05) ** 2))
        return over(rgb, DARK * 0.6, step(0.93, 0.98, s))
    m.sheet.ask("cowl", (46, 70), cowl)
    rows = [(-4.85, 1.7), (-4.7, 2.16), (-3.6, 2.1), (-1.9, 2.08), (-1.05, 1.86), (-0.85, 1.55), (-1.6, 1.42)]
    look = [0, 0.03, 0.26, 0.64, 0.86, 0.93, 1]
    if not near:
        rows, look = [rows[i] for i in (0, 1, 3, 5, 6)], [look[i] for i in (0, 1, 3, 5, 6)]
    sides = 16 if near else 10
    m.turned("cowl", hub, (0, 1, 0), rows, sides, strip_spot(look), 50, 80, mirror=True)
    m.sheet.ask("engine", (52, 52), radial(9, np.array([164, 158, 148.0])))
    m.turned("engine", hub, (0, 1, 0), [(-1.55, 1.46), (-1.3, 0)], sides, disc_spot([1, 0]), 40, 60, mirror=True)
    m.sheet.ask("boss", (16, 16), plain(METAL * 0.85, 247))
    m.turned("boss", hub, (0, 1, 0), [(-1.4, 0.55), (0.25, 0.46), (0.7, 0.26), (0.85, 0)] if near else [(-1.5, 0.55), (0.25, 0.46), (0.8, 0)],
             8 if near else 6, lambda k, a: (0.5 + 0.4 * np.sin(a), 0.1 + 0.25 * k), 50, 110, mirror=True)
    m.sheet.ask("blade", (14, 44), blade_paint(np.array([64, 62, 60.0]), YELLOW, 249))
    for side in (1, -1):
        m.blades("blade", hub * [side, 1, 1], 3.7, 3, 0.46, np.radians(12), 0.3)

    # A straight tailplane between twin fins.
    m.wing("tail", lambda a, y, h: np.stack([a, y, 24.0 + h], -1), 7.0, lambda a: (-16.6 + 0 * a, -12.8 - 0.1 * a), lambda a: 0.4 + 0 * a, [0, 3.6, 7.0] if near else [0, 7.0],
           (plates(OLIVE, OLIVE_PALE, 251, (2.4, 5.0), (0.6,)), None), 11.5, gloss=50, chord=[1, 0.5, 0.1, 0] if near else [1, 0.4, 0])

    def fin_edges(a):
        q = np.clip(np.abs(a - 2.5) / 2.5, 0, 1)
        r = np.sqrt(np.maximum(1 - q**3.2, 0))
        return -14.9 - 2.1 * r, -14.7 + 1.9 * r - 0.25 * a * r / 2

    def fin_paint(a, y, c, edge):
        rgb = tone(OLIVE, y, a, 261)
        rgb = mix(tone(METAL * 0.98, y, a, 263, 0.1), rgb, step(-0.05, 0.05, y + 15.6)[..., None])
        rgb = rivets(seam(rgb, y + 15.6), a, np.abs(y + 15.6) - 0.27)
        rgb = seam(rgb, a - 2.7, 0.08, 0.3)
        return worn(rgb, edge, OLIVE_PALE, 265, y, a, 0.28, 0.7)
    a = [0.004, 0.09, 0.4, 1.1, 3.9, 4.6, 4.91, 4.996] if near else [0.02, 0.4, 1.4, 3.6, 4.6, 4.98]
    m.wing("fin", lambda a, y, h: np.stack([7.0 + h, y, 21.5 + 0.93 * a], -1), 5.0, fin_edges, lambda a: 0.34 + 0 * a, a, (fin_paint, None), 11.5, gloss=50,
           chord=[1, 0.5, 0.1, 0] if near else [1, 0.4, 0])


# ---------------------------------------------------------------- light, and the pack

def openness(p, n, tri, rays, far=9.0):
    """How open each place lies to the sky or the ground: the share of rays round its direction that meet no other face soon."""
    k = np.arange(rays) + 0.5
    high, turn = np.sqrt(1 - k / rays), k * PI * (3 - np.sqrt(5))
    low = np.sqrt(k / rays)
    side = np.cross(n, np.where(np.abs(n[:, 2:]) < 0.9, [[0, 0, 1.0]], [[1.0, 0, 0]]))
    side /= np.linalg.norm(side, axis=1, keepdims=True)
    up = np.cross(n, side)
    low_, high_ = tri.min(1), tri.max(1)
    out = np.ones(len(p))
    for i in range(len(p)):
        # Only faces near enough, and not wholly behind the place, can shut it in.
        gap = np.maximum(np.maximum(low_ - p[i], p[i] - high_), 0)
        some = tri[((gap**2).sum(1) < far**2) & (((tri - p[i]) @ n[i]).max(1) > 0.06)]
        if not len(some):
            continue
        a, e1, e2 = some[:, 0], some[:, 1] - some[:, 0], some[:, 2] - some[:, 0]
        d = high[:, None] * n[i] + (low * np.cos(turn))[:, None] * side[i] + (low * np.sin(turn))[:, None] * up[i]
        o = p[i] + 0.06 * n[i]
        q = np.cross(d[:, None], e2[None])
        det = (q * e1).sum(-1)
        with np.errstate(divide="ignore", invalid="ignore"):
            inv = 1 / det
            s = o - a
            u = (q * s).sum(-1) * inv
            r = np.cross(s, e1)
            v = (d @ r.T) * inv
            t = (e2 * r).sum(-1) * inv
            hit = (np.abs(det) > 1e-9) & (u >= 0) & (v >= 0) & (u + v <= 1) & (t > 0.02) & (t < far)
        soon = np.where(hit, t, far).min(1)
        out[i] = np.mean(np.clip(soon / far, 0, 1) ** 0.6)
    return out


def level(craft, light, rays):
    """Corners, triangles and holds of the aircraft. `light` holds the places that shade it: those of the near copy."""
    p, n, uv, gloss = craft.done()
    v = np.zeros(p.shape[:2], CORNER)
    v["p"], v["uv"] = np.round(p, 4), np.rint(uv / SHEET * 65535)
    v["n"][..., :3], v["extra"][..., 1] = np.rint(127 * n), gloss
    bare, named = np.unique(v.reshape(-1).view("V24"), return_inverse=True)
    v = np.frombuffer(bare.tobytes(), CORNER).copy()
    d = v["n"][:, :3] / 127.0
    d /= np.linalg.norm(d, axis=1, keepdims=True)
    sky = openness(v["p"].astype(float), d, light, rays)
    # A corner buried in another part is black, and would drag its darkness out along the face: it takes its neighbours' light.
    f = named.reshape(-1, 3)
    for _ in range(3):
        seen = sky > 0.16
        total, count = np.zeros(len(v)), np.zeros(len(v))
        for a, b in ((0, 1), (1, 2), (2, 0), (1, 0), (2, 1), (0, 2)):
            np.add.at(total, f[:, a], np.where(seen, sky, 0)[f[:, b]])
            np.add.at(count, f[:, a], seen[f[:, b]])
        sky = np.where(seen | (count == 0), sky, 0.8 * total / np.maximum(count, 1))
    v["n"][:, 3] = np.rint(127 * np.clip(0.2 + 0.86 * sky, 0, 1))
    # The game's triangles run the other way round.
    return v, named.reshape(-1, 3)[:, ::-1]


def build(name, out, rays=48):
    pack = f"assets/tabletop/unit-{name}"

    def source(file, where=pack):
        return subprocess.check_output(["git", "-C", str(ROOT), "show", f"{SOURCE}:{where}/{file}"])

    def base(where):
        """The stone and the swept stand of each copy. The stand's foot stays on the stone and its tip follows the aircraft."""
        listed = json.loads(source("manifest.json", where))
        v, i = np.frombuffer(source("mesh.v", where), CORNER), np.frombuffer(source("mesh.i", where), "<u2")
        skin = np.frombuffer(source("skin.v", where), "u1").reshape(-1, 8)
        for row in next(iter(listed["models"].values()))["levels"]:
            (a, n), (b, c) = row["corners"], row["indices"]
            own, hold, f = v[a:a + n], skin[a:a + n], i[b:b + c].reshape(-1, 3)
            flies = (hold[:, 0] == 1) & (hold[:, 4] == 255)
            keep = np.cumsum(~flies) - 1
            yield own[~flies], keep[f[~flies[f].any(1)]], hold[~flies]

    manifest = json.loads(source("manifest.json"))
    # The Fighter had a straight pin. It takes the Bomber's stand; the stone is the same on all three.
    stands = list(base(pack if name != "fighter" else "assets/tabletop/unit-bomber"))
    sheet = Sheet()
    crafts = [Craft(sheet, near) for near in (True, False)]
    for craft in crafts:
        {"biplane": biplane, "fighter": fighter, "bomber": bomber}[name](craft)
    used = sheet.lay()
    light = np.concatenate(crafts[0].p)
    files, rows = {"mesh.v": bytearray(), "mesh.i": bytearray(), "skin.v": bytearray()}, []
    held = np.array([1, 0, 0, 0, 255, 0, 0, 0], "u1")
    every = []
    for craft, (stone, faces, hold) in zip(crafts, stands):
        v, f = level(craft, light, rays)
        rows.append({"corners": [len(files["mesh.v"]) // 24, len(v) + len(stone)], "indices": [len(files["mesh.i"]) // 2, f.size + faces.size]})
        files["mesh.v"] += v.tobytes() + stone.tobytes()
        files["mesh.i"] += np.concatenate([f.ravel(), faces.ravel() + len(v)]).astype("<u2").tobytes()
        files["skin.v"] += np.tile(held, (len(v), 1)).tobytes() + hold.tobytes()
        every += [v["p"], stone["p"]]
    every = np.concatenate(every).astype(float)
    manifest["models"][name] = {"high": round(float(every[:, 2].max()), 3), "levels": rows,
                                "radius": round(float(np.hypot(every[:, 0], every[:, 1]).max()), 3)}
    picture = BytesIO()
    sheet.paint(Image.open(BytesIO(source("paint.webp")))).save(picture, "WEBP", quality=manifest["paint"]["quality"], method=6)
    files |= {"paint.webp": picture.getvalue(), "poses.f32": source("poses.f32")}
    out = out / f"unit-{name}"
    out.mkdir(parents=True, exist_ok=True)
    for file, data in files.items():
        (out / file).write_bytes(data)
        manifest["sha256"][file] = hashlib.sha256(data).hexdigest()
    (out / "manifest.json").write_text(json.dumps(manifest, sort_keys=True) + "\n")
    size = sum(len(d) for d in files.values())
    print(name, "triangles", [r["indices"][1] // 3 for r in rows], "corners", [r["corners"][1] for r in rows], "bytes", size,
          "radius", manifest["models"][name]["radius"], "high", manifest["models"][name]["high"], "sheet", used, flush=True)


if __name__ == "__main__":
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("names", nargs="*", default=["biplane", "fighter", "bomber"])
    ask.add_argument("--out", type=Path, default=ROOT / "assets/tabletop")
    ask.add_argument("--rough", action="store_true", help="a quick look, with coarse soft shadows")
    ask = ask.parse_args()
    for each in ask.names:
        build(each, ask.out, 8 if ask.rough else 48)
