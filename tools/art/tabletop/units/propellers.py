#!/usr/bin/env python3
"""What the 3D map's propeller aircraft share: numbers, brushes, the paint sheet, shapes and soft light. It writes no pack:
biplane.py and fighter.py (through prop_fighters.py) and bomber.py each build their own with it.

Needs NumPy and Pillow. SOURCE is the commit from which prop_fighters.py reads the stone and the poses of the earlier packs.

Map units: x to the aircraft's left, y ahead, z up. The renderer's turning propellers (#3669) count on the hubs, on blades
that are parts of their own, and on blades no thicker than 0.14 either side of the hub.
"""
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


# ---------------------------------------------------------------- the aircraft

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


def canopy_paint(bars, frame, seed, sky=0.25, inside=None):
    def color(s, t):
        rgb = glazing(2 * t - 1, 6 * s, bars(s, t), frame, seed, sky)
        return inside(rgb, s, t) if inside else rgb
    return color


# ---------------------------------------------------------------- light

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
