"""Build the four jet packs. Run from the repository root: python3 tools/art/tabletop/units/jets.py (NumPy, Pillow).

The airframes and their paint are drawn here from numbers. The stone, its stand, the clips and the shared corner of the
sheet come from the packs as they were at SOURCE. x runs across the wings, y toward the nose, z up.
"""
import hashlib, io, json, subprocess, sys
from pathlib import Path
import numpy as np
from PIL import Image

SOURCE = "37189485a2d9cd6f55ad677c672ef6ca5e960454"
PACKS = Path("assets/tabletop")
CORNER = np.dtype([("p", "<f4", 3), ("n", "i1", 4), ("uv", "<u2", 2), ("extra", "u1", 4)])
W, H, SS = 768, 512, 3
rgb = lambda *c: np.array(c) / 255
smooth = lambda x: np.clip(x, 0, 1) ** 2 * (3 - 2 * np.clip(x, 0, 1))
mix = lambda a, b, t: a + (b - a) * np.asarray(t)[..., None]


# ---- paint: every patch is a window on plain units, drawn at three times its size ----
class Patch:
    def __init__(self, x, y, w, h, a, b):
        self.box, self.a, self.b = (x, y, w, h), a, b

    def uv(self, a, b):
        x, y, w, h = self.box
        u, v = (x + w * (a - self.a[0]) / (self.a[1] - self.a[0]), y + h * (b - self.b[0]) / (self.b[1] - self.b[0]))
        return np.stack([np.clip(u, x + 1, x + w - 1) / W, np.clip(v, y + 1, y + h - 1) / H], -1)

    def grid(self):
        _, _, w, h = self.box
        f = lambda r, n: r[0] + (np.arange(n * SS) + 0.5) / (n * SS) * (r[1] - r[0])
        return np.meshgrid(f(self.a, w), f(self.b, h))

    def draw(self, sheet, c):
        x, y, w, h = self.box
        sheet[y : y + h, x : x + w] = np.clip(c, 0, 1).reshape(h, SS, w, SS, 3).mean((1, 3))


def noise(a, b, size, seed):
    """Smooth random hills, 0 to 1."""
    t = np.random.default_rng(seed).random((64, 64))
    a, b = a / size + 32, b / size + 32
    i, j = np.floor(a).astype(int), np.floor(b).astype(int)
    f, g = smooth(a - i), smooth(b - j)
    at = lambda di, dj: t[(j + dj) % 64, (i + di) % 64]
    return (at(0, 0) * (1 - f) + at(1, 0) * f) * (1 - g) + (at(0, 1) * (1 - f) + at(1, 1) * f) * g


def far(a, b, pts, closed=False):
    """How far each texel lies from a line of points."""
    d = np.full(a.shape, 1e9)
    for (x0, y0), (x1, y1) in zip(pts, [*pts[1:], pts[0]] if closed else pts[1:]):
        dx, dy = x1 - x0, y1 - y0
        t = np.clip(((a - x0) * dx + (b - y0) * dy) / max(dx * dx + dy * dy, 1e-9), 0, 1)
        d = np.minimum(d, np.hypot(a - x0 - t * dx, b - y0 - t * dy))
    return d


def inside(a, b, pts):
    odd = np.zeros(a.shape, bool)
    for (x0, y0), (x1, y1) in zip(pts, [*pts[1:], pts[0]]):
        if y0 != y1:
            odd ^= ((b < y0) != (b < y1)) & (a < x0 + (b - y0) * (x1 - x0) / (y1 - y0))
    return odd


def seam(c, a, b, lines, dark=0.5, wide=0.05, light=0.12):
    """Panel lines: a dark groove with a worn, paler edge beside it."""
    for pts in lines:
        d = far(a, b, pts)
        c = c * (1 + light * smooth(1 - np.abs(d - 2.4 * wide) / (1.6 * wide)))[..., None]
        c = c * (1 - (1 - dark) * smooth(1.6 - d / wide))[..., None]
    return c


def worn(c, a, b, seed, much=0.1):
    """Broad brush marks and a fine grain."""
    n = 0.6 * noise(a, b, 2.6, seed) + 0.3 * noise(a, b * 2.5, 0.9, seed + 1) + 0.1 * noise(a, b, 0.22, seed + 2)
    return c * (1 + much * (2 * n - 1) * 1.6)[..., None]


# ---- shape: parts as sheets of points; corners are shared, and creases kept, when all is done ----
class Craft:
    def __init__(self):
        self.p, self.uv, self.gloss, self.part, self.crease, self.dark = [], [], [], [], [], []
        self.parts = 0

    def tris(self, p, uv, gloss, crease, dark, new=True):
        area = np.linalg.norm(np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0]), axis=1)
        ok = area > 1e-6
        self.parts += new
        for k, v in dict(p=p, uv=uv, gloss=gloss).items():
            getattr(self, k).append(v[ok])
        for k, v in dict(part=self.parts, crease=np.cos(np.radians(crease)), dark=dark).items():
            getattr(self, k).append(np.full(ok.sum(), v, float))

    def sheet(self, P, uv, out, gloss=0.3, crease=40, dark=1.0, new=True, inward=False):
        """Quads over a grid of points (rows, columns, 3). `out` is a point inside it for each row, or a direction."""
        P = np.asarray(P, float)
        g = np.broadcast_to(np.asarray(gloss, float), P.shape[:2])
        n, m = P.shape[:2]
        i = np.arange(n * m).reshape(n, m)
        a, b, c, d = i[:-1, :-1], i[:-1, 1:], i[1:, 1:], i[1:, :-1]
        # Cut each quad across its shorter side.
        flat = P.reshape(-1, 3)
        short = np.linalg.norm(flat[a] - flat[c], axis=-1) <= np.linalg.norm(flat[b] - flat[d], axis=-1) + 1e-6
        one = np.where(short[..., None], np.stack([a, b, c], -1), np.stack([a, b, d], -1))
        two = np.where(short[..., None], np.stack([a, c, d], -1), np.stack([b, c, d], -1))
        t = np.concatenate([one.reshape(-1, 3), two.reshape(-1, 3)])
        p = flat[t]
        out = np.asarray(out, float)
        if out.ndim == 2:
            way = p.mean(1) - out[np.minimum(t.min(1) // m, n - 1)]
        else:
            way = out
        way = -way if inward else way
        # The board is left-handed: an outward triangle's cross product points inward.
        if (np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0]) * way).sum() > 0:
            t = t[:, ::-1]
        self.tris(flat[t], uv.reshape(-1, 2)[t], g.reshape(-1)[t], crease, dark, new)

    def plate(self, pts, n, thick, bevel, patch, at, gloss=0.3):
        """A flat many-sided blade, thinner toward its edge. `n` is one of its two faces."""
        pts, n = np.asarray(pts, float), np.asarray(n, float) / np.linalg.norm(n)
        mid = pts.mean(0)
        inner = pts + (mid - pts) * np.minimum(bevel / np.linalg.norm(pts - mid, axis=1), 0.5)[:, None]
        for s in (1, -1):
            top = inner + n * s * thick / 2
            ring = np.stack([np.vstack([q, q[:1]]) for q in (pts, top)])
            self.sheet(ring, patch.uv(*at(ring)), n * s, gloss, 8, new=s == 1)
            fan = np.stack([np.repeat(top[:1], len(top) - 2, 0), top[1:-1], top[2:]], 1)
            if (np.cross(fan[:, 1] - fan[:, 0], fan[:, 2] - fan[:, 0]) @ n * s).sum() > 0:
                fan = fan[:, ::-1]
            self.tris(fan, patch.uv(*at(fan)), np.full(fan.shape[:2], gloss), 8, 1.0, False)

    def done(self):
        p, uv, gloss = map(np.concatenate, (self.p, self.uv, self.gloss))
        part, crease, dark = map(np.concatenate, (self.part, self.crease, self.dark))
        m = len(p)
        face = -np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0])
        unit = face / np.linalg.norm(face, axis=1, keepdims=True)
        key = np.concatenate([np.repeat(part, 3)[:, None], np.rint(p.reshape(-1, 3) * 1e3)], 1)
        _, at = np.unique(key, axis=0, return_inverse=True)
        at = at.ravel()
        # Faces that meet at a point share its light, unless a crease parts them.
        up = np.arange(3 * m)

        def root(k):
            while up[k] != k:
                k = up[k]
            return k

        order = np.argsort(at, kind="stable")
        for group in np.split(order, np.flatnonzero(np.diff(at[order])) + 1):
            f = group // 3
            near = unit[f] @ unit[f].T > crease[f][:, None]
            for i, j in zip(*np.nonzero(np.triu(near, 1))):
                up[root(group[j])] = root(group[i])
        tied = np.array([root(k) for k in range(3 * m)])
        q = p.reshape(-1, 3)
        side = lambda k: p[:, (k + 1) % 3] - p[:, k]
        turn = np.stack([np.arccos(np.clip(-(side(k) * side((k + 2) % 3)).sum(1) / np.maximum(
            np.linalg.norm(side(k), axis=1) * np.linalg.norm(side((k + 2) % 3), axis=1), 1e-9), -1, 1)) for k in range(3)], 1)
        n = np.zeros((3 * m, 3))
        np.add.at(n, tied, (face[:, None] * turn[..., None]).reshape(-1, 3))
        n = n[tied]
        n /= np.linalg.norm(n, axis=1, keepdims=True)
        v = np.zeros(3 * m, CORNER)
        v["p"], v["uv"] = np.round(q, 4), np.rint(uv.reshape(-1, 2) * 65535)
        v["n"][:, :3], v["extra"][:, 1] = np.rint(127 * n), np.rint(255 * gloss.ravel())
        v["n"][:, 3] = np.rint(127 * np.repeat(dark, 3))
        _, first, again = np.unique(v.view(("V", v.itemsize)), return_index=True, return_inverse=True)
        v, tri = v[first], again.reshape(-1, 3)
        lit = shade(v["p"].astype(float), v["n"][:, :3] / 127, p)
        v["n"][:, 3] = np.rint(np.minimum(v["n"][:, 3], 127) * lit)
        return v, tri


def shade(at, n, p, rays=160, reach=9.0):
    """How much of its own half of the sky each corner sees past the rest of the aircraft."""
    k = np.arange(rays) + 0.5
    z, a = 1 - 2 * k / rays, k * 2.39996
    d = np.stack([np.sqrt(1 - z * z) * np.cos(a), np.sqrt(1 - z * z) * np.sin(a), z], 1)
    share = np.maximum(n @ d.T - 0.05, 0)
    e1, e2, start = p[:, 1] - p[:, 0], p[:, 2] - p[:, 0], at + 0.12 * n
    face = np.cross(e1, e2)
    aim = lambda m: start @ m.T - (p[:, 0] * m).sum(1)
    level, seen = aim(face), np.zeros(len(at))
    for w, some in zip(d, share.T):
        det = -(face @ w)
        det = np.where(np.abs(det) < 1e-9, 1e-9, det)
        u, v, t = aim(np.cross(w, e2)) / det, aim(np.cross(e1, w)) / det, level / det
        seen += some * ~((u >= 0) & (v >= 0) & (u + v <= 1) & (t > 0) & (t < reach)).any(1)
    return np.maximum(0.5, np.round(seen / share.sum(1), 2))


def ring(sides, start=0.0, whole=2 * np.pi):
    """Angles from the top, round by the right."""
    return start + np.arange(sides + 1) / sides * whole


def tube(craft, rows, sides, patch, gloss=0.35, crease=40, power=2.0, x0=0.0, bright=1.0, new=True):
    """Rings (y, half width, height above and below the middle, middle z). The patch runs along y, then from top to
    belly, the same on both sides unless it starts below zero."""
    a = ring(sides)
    s, c = np.sin(a), np.cos(a)
    s, c = np.sign(s) * np.abs(s) ** (2 / power), np.sign(c) * np.abs(c) ** (2 / power)
    rows = np.asarray(rows, float)
    y, w, hi, lo, z = rows.T[..., None]
    P = np.stack(np.broadcast_arrays(x0 + w * s, y, z + np.where(c > 0, hi, lo) * c), -1)
    P[:, -1] = P[:, 0]
    b = np.minimum(a, 2 * np.pi - a) if patch.b[0] >= 0 else np.where(a > np.pi, a - 2 * np.pi, a)
    if patch.b[0] < 0:  # part the two sides at the belly
        half = sides // 2
        P = np.concatenate([P[:, half:], P[:, 1 : half + 1]], 1)
        b = np.concatenate([a[half:] - 2 * np.pi, a[1 : half + 1]])
    axis = np.concatenate([np.full_like(y, x0), y, z], 1)
    along = np.broadcast_to(y, P.shape[:2])
    craft.sheet(P, patch.uv(along, np.broadcast_to(b, P.shape[:2])), axis, gloss, crease, bright, new)


def hollow(craft, rim, way, deep, pit, keep=0.85, floor=0.02):
    """The inside of a duct from its rim: walls that go dark, then a floor."""
    rim = np.asarray(rim, float)
    mid = rim.mean(0)
    back = mid + (rim - mid) * keep + np.asarray(way, float) * deep
    ring_ = lambda q: np.vstack([q, q[:1]])
    uv = lambda *d: pit.uv(*np.broadcast_arrays(np.array(d)[:, None], np.full((2, len(rim) + 1), 0.5)))
    axis = np.stack([mid, mid + np.asarray(way, float) * deep])
    craft.sheet(np.stack([ring_(rim), ring_(back)]), uv(0.05, 0.9), axis, 0, 60, 0.45, inward=True)
    end = np.stack([ring_(back), np.broadcast_to(back.mean(0), (len(rim) + 1, 3))])
    craft.sheet(end, uv(0.9, 0.95), -np.asarray(way, float), 0, 60, floor)


def bubble(craft, dome, sides, patch, glass=0.95, crease=70, sill=1.25):
    """Half rings (y, half width, height, foot z) with a metal sill, on one sheet so that nothing gapes."""
    y, w, h, z = np.array(dome).T[..., None]
    t = np.linspace(-np.pi / 2, np.pi / 2, sides + 1)
    P = np.stack(np.broadcast_arrays(w * np.sin(t), y, z + h * np.cos(t)), -1)
    pane = (np.abs(t) < sill) * np.ones((len(dome), 1))
    pane[[0, -1]] = 0
    craft.sheet(P, patch.uv(*np.broadcast_arrays(y, t[None])), np.concatenate([0 * y, y, z], 1), 0.35 + (glass - 0.35) * pane, crease)


def pit_paint(sheet, pit, top=rgb(74, 74, 76)):
    a, _ = pit.grid()
    pit.draw(sheet, mix(top, rgb(9, 9, 11), smooth(a * 1.15)))


ROUND = [(1, 0), (0.62, 0.62), (0.3, 1), (0.08, 0.72), (0, 0), (0.08, -0.6), (0.5, -0.8), (1, 0)]
THIN = [(1, 0), (0.4, 1), (0.05, 0.6), (0, 0), (0.05, -0.6), (0.4, -1), (1, 0)]


def wing(craft, rows, patch, at, shape=ROUND, n=(0, 0, 1), side=1, gloss=0.3, crease=80):
    """Sections (x, front y, back y, z, thickness) from root to tip."""
    t, h = np.array(shape).T
    x, y0, y1, z, thick = np.asarray(rows, float).T[..., None]
    n = np.asarray(n, float)
    P = np.stack(np.broadcast_arrays(x, y0 + (y1 - y0) * t, z), -1) + (thick / 2 * h)[..., None] * n
    P[..., 0] *= side
    axis = np.concatenate([x * side, (y0 + y1) / 2, z], 1)
    craft.sheet(P, patch.uv(*at(P)), axis, gloss, crease)


def patches(**boxes):
    return {k: Patch(*v) for k, v in boxes.items()}


# ---- the Jet Fighter: a fat bare-metal tube, a hollow nose, swept wings with fences, a bubble canopy ----
def jet_fighter(near):
    craft, n = Craft(), 20 if near else 10
    P = patches(body=(0, 0, 512, 140, (-16.8, 16.8), (0, np.pi)), wing=(0, 144, 260, 236, (0.6, 17.9), (-8, 8.4)),
                fin=(264, 144, 230, 96, (-17, -2.5), (24, 30)), stab=(264, 244, 136, 104, (0, 8.4), (-17, -10.4)),
                glass=(0, 384, 300, 124, (0.6, 12), (-np.pi / 2, np.pi / 2)), pit=(404, 244, 60, 40, (0, 1), (0, 1)))
    # y, half width, height above and below the middle, middle z
    body = [(-15.2, 1.32, 1.32, 1.32, 23.75), (-14.6, 1.5, 1.5, 1.5, 23.7), (-13.2, 1.7, 1.75, 1.7, 23.65),
            (-10, 2.15, 2.2, 2.2, 23.45), (-6, 2.62, 2.65, 2.6, 23.3), (-2, 2.92, 2.95, 2.85, 23.2), (3, 3.02, 3.05, 2.95, 23.2),
            (7.5, 2.92, 2.95, 2.9, 23.2), (11, 2.62, 2.65, 2.65, 23.2), (13.6, 2.25, 2.25, 2.25, 23.2),
            (15.3, 1.92, 1.92, 1.92, 23.2), (15.95, 1.76, 1.76, 1.76, 23.2), (16.12, 1.6, 1.6, 1.6, 23.2), (15.95, 1.44, 1.44, 1.44, 23.2)]
    if not near:
        body = [body[i] for i in (0, 2, 4, 6, 8, 10, 12)]
    tube(craft, body, n, P["body"], crease=70)
    a = ring(n)[:-1]
    disc = lambda y, r, z: np.stack([r * np.sin(a), np.full(n, y), z + r * np.cos(a)], -1)
    hollow(craft, disc(body[-1][0], body[-1][1], 23.2), (0, -1, 0), 2.6, P["pit"], 0.8)
    if near:  # the splitter that stands in a round nose, and the pipe within the tail
        s = np.array([[[0, 14.9, 21.95], [0, 14.9, 24.45]], [[0, 13.4, 21.95], [0, 13.4, 24.45]]])
        craft.sheet(s, P["pit"].uv(np.array([[0.1, 0.1], [0.5, 0.5]]), np.full((2, 2), 0.5)), (1, 0, 0), 0, 40, 0.5)
        lip = [(-15.2, 1.32, 1.32, 1.32, 23.75), (-15.75, 1.16, 1.16, 1.16, 23.75), (-15.75, 1.0, 1.0, 1.0, 23.75)]
        tube(craft, lip, 14, P["body"], crease=50)
        a, n = ring(14)[:-1], 14
        hollow(craft, disc(-15.75, 1.0, 23.75), (0, 1, 0), 1.6, P["pit"], 0.9)
    else:
        hollow(craft, disc(-15.2, 1.32, 23.75), (0, 1, 0), 0.8, P["pit"], 0.7)

    dome = [(11.9, 0.25, 0.1, 25.6), (11, 1.05, 0.85, 25.55), (9.7, 1.55, 2.0, 25.5), (8.4, 1.75, 2.8, 25.5), (6.8, 1.75, 3.05, 25.5),
            (5, 1.55, 2.65, 25.55), (3, 1.1, 1.7, 25.6), (0.9, 0.3, 0.45, 25.6)]
    bubble(craft, dome if near else [dome[i] for i in (0, 2, 4, 6, 7)], 14 if near else 6, P["glass"])

    flat = lambda q: (np.abs(q[..., 0]), q[..., 1])
    for side in (1, -1):
        rows = [(1.6, 9.2, -5.2, 22.6, 1.0), (2.9, 7.6, -3.6, 22.55, 1.3), (4.2, 6.1, -2.8, 22.5, 1.12), (10, 1.75, -4.4, 22.35, 0.75),
                (15.3, -2.35, -6.0, 22.2, 0.45), (16.8, -3.75, -6.5, 22.15, 0.32), (17.5, -5.0, -6.55, 22.15, 0.1)]
        wing(craft, rows if near else [rows[i] for i in (1, 3, 5, 6)], P["wing"], flat, ROUND if near else THIN, side=side)
        rows = [(0.1, -10.4, -14.6, 26.3, 0.5), (6.7, -14.3, -16.3, 26.3, 0.26), (7.6, -15.3, -16.4, 26.3, 0.08)]
        wing(craft, rows if near else rows[::2], P["stab"], flat, THIN, side=side)
        for x in (6.6, 11.4) if near else ():
            front, back = 7.6 - (x - 2.9) * 0.8, -3.6 - (x - 2.9) * 0.2
            top = 22.4 + 0.42
            pts = [(x, front + 0.35, top - 0.45), (x, front + 0.2, top + 0.42), (x, front - 2.4, top + 0.5), (x, back + 1.8, top + 0.1), (x, back + 1.6, top - 0.4)]
            craft.plate(np.array(pts) * (side, 1, 1), (1, 0, 0), 0.1, 0.05, P["fin"], lambda q: (q[..., 1] * 0 - 12, q[..., 2] * 0 + 27))
    fin = np.array([(0.12, -2.8, -13.6, 25.4, 0.35), (0, -6.6, -14.2, 26, 0.6), (0, -8.4, -14.6, 26.8, 0.55), (0, -12.6, -16, 29, 0.32), (0, -13.9, -16.2, 29.5, 0.1)])
    upright(craft, fin if near else fin[[1, 3, 4]], P["fin"])

    def paint(sheet):
        metal, burnt, dark = rgb(165, 175, 184), rgb(96, 94, 94), rgb(66, 68, 72)
        for k, patch in P.items():
            if k == "pit":
                pit_paint(sheet, patch, rgb(110, 110, 112))
                continue
            a, b = patch.grid()
            c = np.broadcast_to(metal, (*a.shape, 3)).copy()
            if k == "body":
                c = worn(c * (1.07 - 0.13 * smooth(b / 2.8))[..., None], a, b * 2.8, 3, 0.09)
                hoops = [[(y, -1), (y, 4)] for y in (-9.2, -4.2, 2.2, 7.6, 11.4)]
                runs = [[(-9.2, 0.62), (2.2, 0.62)], [(7.6, 1.05), (13.9, 1.05)], [(-13.4, 1.32), (7.6, 1.32)], [(-9.2, 2.1), (11.4, 2.1)]]
                bits = [[(-1.4, 0.62), (-1.4, 1.32)], [(5, 1.32), (5, 2.1)], [(-11.4, 0.8), (-11.4, 1.32)], [(9.6, 1.05), (9.6, 2.1)]]
                b2 = b * 1.0
                # A patch as tall as it is long in texels, so that a line is as thick either way.
                c = seam(c, a, b2 * 2.9, [[(x, y * 2.9) for x, y in q] for q in hoops + runs + bits], 0.62, 0.05)
                c = np.where((a > 13.9)[..., None], worn(np.broadcast_to(dark, c.shape), a, b * 2.8, 9, 0.12), c)
                c = np.where((a > 15.75)[..., None], rgb(150, 154, 158), c)
                c = seam(c, a, b, [[(13.9, -1), (13.9, 4)]], 0.35, 0.07)
                c = np.where((a < -13.4)[..., None], worn(np.broadcast_to(burnt, c.shape), a, b * 2.8, 12, 0.14), c)
                c = seam(c, a, b, [[(-13.4, -1), (-13.4, 4)], [(-14.6, -1), (-14.6, 4)]], 0.4, 0.07)
            elif k == "wing":
                c = worn(c, a, b, 21, 0.09)
                le = lambda x, d=0: (x, 7.6 - (x - 2.9) * 0.813 - d)
                te = lambda x, d=0: (x, -3.0 - (x - 2.9) * 0.245 + d)
                c = mix(c, rgb(196, 206, 214), 0.6 * smooth(1.6 - far(a, b, [le(0), le(17)]) / 0.3))
                c = seam(c, a, b, [[le(3, 0.9), le(17, 0.6)], [te(3.5, 2.1), te(15.6, 1.0), te(15.6, -1)], [te(9.6, 1.5), te(9.6, -1)],
                                   [le(3, 4), le(15.6, 1.9)]] + [[le(x, 0.8), te(x, 1.4)] for x in (4.6, 9.6, 13.2, 15.6)], 0.62, 0.05)
            elif k in ("fin", "stab"):
                c = worn(c, a, b, 33, 0.09)
                if k == "fin":
                    c = seam(c, a, b, [[(-13.2, 24), (-13.2, 26.2), (-15.2, 29.1)], [(-7, 26.4), (-16, 26.4)], [(-10, 27.9), (-16, 27.9)], [(-9.8, 26.2), (-13.6, 29.2)]], 0.62, 0.05)
                    c = mix(c, rgb(196, 206, 214), 0.6 * smooth(1.6 - far(a, b, [(-6.6, 26), (-8.4, 26.8), (-13, 29.2)]) / 0.22))
                else:
                    c = seam(c, a, b, [[(0.5, -13.4), (6.8, -15.6)], [(3.4, -12.6), (3.4, -16)], [(5.4, -13.8), (5.4, -16)]], 0.62, 0.05)
            else:
                # Sky in the crown, a seat and headrest behind the glass, a strip light down the sunny side.
                s = np.abs(b)
                c = mix(rgb(64, 82, 95), rgb(166, 188, 199), smooth(1.25 - s) ** 1.3)
                seat = smooth((0.62 - s) / 0.12) * smooth((a - 4.3) / 0.25) * smooth((6.3 - a) / 0.25)
                c = mix(c, rgb(38, 38, 40), 0.85 * seat)
                panel = smooth((0.75 - s) / 0.12) * smooth((a - 7.5) / 0.25) * smooth((8.5 - a) / 0.25)
                c = mix(c, rgb(46, 50, 54), 0.7 * panel)
                gleam = np.exp(-(((b + 0.52 + 0.03 * (a - 6)) / 0.13) ** 2)) * smooth((a - 2.6) / 1.2) * smooth((10.6 - a) / 0.8)
                c = mix(c, rgb(238, 244, 246), 0.85 * gleam)
                bar = np.minimum.reduce([np.abs(a - 8.95 + 0.25 * s), np.abs(a - 3.6), np.where(a > 8.9, np.abs(s - 0.42) * 1.5, 9)])
                c = mix(c, rgb(176, 184, 190), smooth(2 - bar / 0.13))
                rim = smooth((s - 1.2) / 0.06) + smooth((1.6 - a) / 0.2) + smooth((a - 11.1) / 0.15)
                c = mix(c, rgb(140, 150, 158), np.minimum(rim, 1))
                c = c * (1 - 0.55 * smooth(1.8 - np.abs(s - 1.19) / 0.025))[..., None]
            patch.draw(sheet, c)

    return craft, paint, rgb(165, 175, 184)


# ---- the Jet Bomber: a long tube in tan, green and brown, a glazed nose, eight engines in pairs ----
def jet_bomber(near):
    craft, n = Craft(), 16 if near else 8
    P = patches(body=(0, 0, 512, 156, (-16.9, 16.9), (-np.pi, np.pi)), wing=(0, 160, 512, 196, (-18.6, 18.6), (-6.2, 8)),
                stab=(0, 360, 224, 104, (-7.4, 7.4), (-16.6, -9.8)), fin=(228, 360, 134, 104, (-17, -7.6), (24, 30.2)),
                glass=(366, 360, 146, 104, (9.6, 14.9), (-np.pi / 2, np.pi / 2)), pod=(516, 260, 120, 64, (0, 5.4), (0, np.pi)),
                pit=(640, 260, 60, 40, (0, 1), (0, 1)), hub=(704, 260, 32, 32, (0, 1), (0, 1)), pylon=(516, 328, 120, 60, (0, 1), (0, 1)))
    body = [(16.5, 0.02, 0.02, 0.02, 23.0), (16.3, 0.32, 0.32, 0.3, 23.0), (15.7, 0.75, 0.76, 0.7, 23.02), (14.7, 1.15, 1.2, 1.12, 23.08),
            (13.2, 1.5, 1.6, 1.5, 23.2), (11, 1.7, 1.8, 1.72, 23.3), (7, 1.76, 1.88, 1.78, 23.3), (0, 1.76, 1.88, 1.78, 23.3), (-5, 1.68, 1.8, 1.65, 23.35),
            (-9, 1.42, 1.56, 1.35, 23.5), (-12.6, 1.05, 1.2, 0.95, 23.75), (-15.4, 0.66, 0.8, 0.6, 23.98), (-16.4, 0.42, 0.5, 0.42, 24.05), (-16.6, 0.02, 0.02, 0.02, 24.05)]
    tube(craft, body if near else [body[i] for i in (0, 2, 4, 6, 8, 10, 12, 13)], n, P["body"], crease=70)
    dome = [(14.75, 0.35, 0.15, 24.0), (14.0, 0.95, 0.95, 23.95), (13.2, 1.25, 1.5, 24.0), (12.2, 1.4, 1.78, 24.05), (11.2, 1.35, 1.6, 24.1), (9.8, 0.7, 0.9, 24.15)]
    bubble(craft, dome if near else dome[::2] + dome[-1:], 12 if near else 6, P["glass"], 0.9, 40)

    flat = lambda q: (q[..., 0], q[..., 1])
    pods = [(6.9, 6.6, 1.0), (12.0, 3.6, 0.92)]  # across, the mouths, the size
    for side in (1, -1):
        rows = [(0.4, 8.0, -2.4, 24.35, 0.9), (1.9, 6.7, -1.0, 24.4, 1.15), (3.4, 5.5, -0.7, 24.4, 1.0), (7, 3.2, -1.4, 24.3, 0.8),
                (12, 0.05, -2.95, 24.12, 0.55), (17.2, -3.25, -4.95, 23.9, 0.3), (18.2, -4.3, -5.2, 23.86, 0.1)]
        wing(craft, rows if near else [rows[i] for i in (1, 4, 6)], P["wing"], flat, ROUND if near else THIN, side=side)
        rows = [(0.1, -10.2, -15, 24.4, 0.55), (6.3, -13.7, -15.8, 24.5, 0.28), (7.0, -14.7, -15.95, 24.5, 0.08)]
        wing(craft, rows if near else rows[::2], P["stab"], flat, THIN, side=side)
        for x, mouth, k in pods:
            for off in (0.76, -0.76):
                across, z = side * x + off * k, 22.25 + 0.03 * (12 - x)
                rows = [(0, 0.55, 0), (0.05, 0.68, 0), (0.7, 0.8, 0), (2.2, 0.82, 0), (3.7, 0.66, 0), (4.5, 0.45, 0)]
                rows = rows if near else [rows[i] for i in (1, 3, 5)]
                m = 10 if near else 5
                pod = np.array([(mouth - t * k, r * k, r * k, r * k, z) for t, r, _ in rows])
                a = ring(m)
                q = np.stack([across + pod[:, 1:2] * np.sin(a), np.broadcast_to(pod[:, :1], (len(pod), m + 1)), z + pod[:, 1:2] * np.cos(a)], -1)
                q[:, -1] = q[:, 0]
                deep = np.array([t for t, _, _ in rows])[:, None]
                axis = np.stack([np.full(len(pod), across), pod[:, 0], np.full(len(pod), z)], 1)
                craft.sheet(q, P["pod"].uv(*np.broadcast_arrays(deep, np.minimum(a, 2 * np.pi - a)[None])), axis, 0.45, 70)
                hollow(craft, q[0, :-1], (0, -1, 0), 0.55 * k, P["pit"], 0.9)
                hollow(craft, q[-1, :-1], (0, 1, 0), 0.3 * k, P["pit"], 0.8)
                if near:  # the fan's pale nose
                    r = np.array([[0.02, 0.16, 0.2]]).T * k
                    y = mouth - np.array([[0.12, 0.42, 0.56]]).T * k
                    b = ring(6)
                    q = np.stack([across + r * np.sin(b), np.broadcast_to(y, (3, 7)), z + r * np.cos(b)], -1)
                    craft.sheet(q, P["hub"].uv(np.full((3, 7), 0.5), np.full((3, 7), 0.5)), (0, 1, 0), 0.5, 70)
            # The pylon: a thin raked blade from between the pair up into the wing.
            front = [(mouth - 0.5, 22.35), (mouth - 1.9, 24.1)]
            back = [(mouth - 4.0, 22.35), (mouth - 4.9, 24.1)]
            q = np.array([[(side * x + w, y0 + (y1 - y0) * t, z) for t, w in ((0, 0), (0.25, 0.2), (0.7, 0.18), (1, 0), (0.7, -0.18), (0.25, -0.2), (0, 0))]
                          for (y0, z), (y1, _) in zip(front, back)])
            uv = np.broadcast_arrays(np.array([0.1, 0.3, 0.7, 0.9, 0.7, 0.3, 0.1])[None], np.array([[0.9], [0.1]]))
            craft.sheet(q, P["pylon"].uv(*uv), q[:, [0, 3]].mean(1), 0.3, 60)
    fin = np.array([(0, -7.8, -15.2, 24.8, 0.3), (0, -9.6, -15.5, 25.5, 0.62), (0, -13.6, -16.5, 29.3, 0.32), (0, -14.5, -16.6, 29.8, 0.1)])
    upright(craft, fin if near else fin[1:], P["fin"])

    def paint(sheet):
        tan, green, brown = rgb(178, 148, 108), rgb(70, 80, 54), rgb(73, 66, 58)

        def camo(a, b, seed):
            """Two broad, ragged coats over brown, each with a darker brushed edge."""
            wob = 0.7 * noise(a, b, 0.7, seed + 5) + 0.3 * noise(a, b, 0.3, seed + 6) - 0.5
            one = noise(a + wob, b * 1.15 - wob, 3.9, seed) + 0.16 * wob
            two = noise(a - wob, b * 1.15 + wob, 3.7, seed + 1) + 0.16 * wob
            c = mix(brown, green, smooth((one - 0.36) / 0.035))
            c = mix(c, tan, smooth((two - 0.52) / 0.035))
            c = c * (1 - 0.22 * smooth(1 - np.abs(two - 0.52) / 0.03))[..., None]
            return worn(c, a, b, seed + 7, 0.1)

        for k, patch in P.items():
            a, b = patch.grid()
            if k == "pit":
                pit_paint(sheet, patch)
                continue
            if k == "body":
                b = b * 1.78
                c = camo(a, b, 41)
                c = seam(c, a, b, [[(y, -6), (y, 6)] for y in (-12.4, -8, -3.4, 7.4, 11)] + [[(-12.4, s * h), (14, s * h)] for s in (1, -1) for h in (1.5, 3.3)], 0.62, 0.05)
                # The dark cone at the very front, and the pale chin panes under the cockpit.
                c = mix(c, worn(np.broadcast_to(rgb(58, 56, 56), c.shape), a, b, 5), smooth((a - 15.0) / 0.08))
                chin = (np.abs(np.abs(b) - 2.35) < 0.36) & (a > 13.1) & (a < 14.7)
                c = np.where(chin[..., None], rgb(124, 146, 140), c)
                c = seam(c, a, b, [[(13.9, s * 2), (13.9, s * 2.7)] for s in (1, -1)] + [[(13.1, s * h), (14.7, s * h)] for s in (1, -1) for h in (1.99, 2.71)], 0.3, 0.05)
            elif k == "wing":
                c = camo(a, b, 61)
                s = np.abs(a)
                le, te = lambda x, d=0: (x, 6.7 - (x - 1.9) * 0.65 - d), lambda x, d=0: (x, -0.7 - max(x - 3.4, 0) * 0.31 + d)
                c = mix(c, c * 0.6 + 0.4 * rgb(214, 196, 160), 0.8 * smooth(1.6 - far(s, b, [le(0), le(17.2)]) / 0.22))
                c = seam(c, s, b, [[le(2, 1.0), le(17, 0.45)], [te(3.6, 1.8), te(16.4, 0.7)], [te(9.6, 1.3), te(9.6, -1)], [te(5.6, 1.6), te(5.6, -1)], [te(15, 0.7), te(15, -1)]]
                         + [[le(x, 0.9), te(x, 1.2)] for x in (4.6, 9.2, 14.2)], 0.6, 0.05)
            elif k in ("stab", "fin"):
                c = camo(a, b, 90 if k == "fin" else 80)
                lines = [[(-14.1, 25), (-15.6, 29.6)], [(-10, 26.6), (-17, 26.6)]] if k == "fin" else [[(s * 0.5, -13.6), (s * 6.4, -15)] for s in (1, -1)] + [[(s * 3.4, -12), (s * 3.4, -16)] for s in (1, -1)]
                c = seam(c, a, b, lines, 0.6, 0.05)
            elif k == "glass":
                s = np.abs(b)
                c = np.broadcast_to(camo(a, b * 1.6, 41), (*a.shape, 3)).copy()
                c = mix(c, green * 0.95, 0.75)
                pane = smooth((a - 11.55) / 0.05) * smooth((14.45 - a) / 0.05) * smooth((1.22 - s) / 0.04)
                glass = mix(rgb(38, 54, 58), rgb(112, 140, 138), smooth(1.3 - s) * smooth((a - 11.4) / 2.6))
                gleam = np.exp(-(((b + 0.6) / 0.13) ** 2))
                glass = mix(glass, rgb(232, 242, 238), 0.8 * gleam)
                c = mix(c, glass, pane)
                bars = np.minimum.reduce([np.abs(a - y) for y in (11.55, 12.6, 13.5, 14.45)] + [np.abs(s - t) * 1.35 for t in (0.0, 0.62, 1.22)])
                c = mix(c, rgb(206, 204, 184), smooth(1.9 - bars / 0.065) * (a > 11.48) * (a < 14.52) * (s < 1.27))
            elif k == "pod":
                c = worn(np.broadcast_to(rgb(98, 102, 80), (*a.shape, 3)), a, b, 7, 0.1) * (1.08 - 0.12 * b[..., None])
                c = mix(c, rgb(190, 188, 180), smooth((0.4 - a) / 0.05))
                c = mix(c, rgb(84, 80, 76), smooth((a - 3.75) / 0.05))
                c = seam(c, a, b, [[(0.4, -1), (0.4, 4)], [(2.1, -1), (2.1, 4)], [(3.75, -1), (3.75, 4)]], 0.45, 0.05)
            else:
                c = np.broadcast_to(rgb(120, 120, 120) if k == "hub" else rgb(96, 102, 70), (*a.shape, 3))
            patch.draw(sheet, c)

    return craft, paint, rgb(110, 104, 72)


def upright(craft, fin, patch):
    """A fin from sections (x, front y, back y, z, thickness), its foot first."""
    t, h = np.array(THIN).T
    q = np.stack([fin[:, 4:] / 2 * h, fin[:, 1:2] + (fin[:, 2:3] - fin[:, 1:2]) * t, np.broadcast_to(fin[:, 3:4], (len(fin), len(t)))], -1)
    craft.sheet(q, patch.uv(q[..., 1], q[..., 2]), np.stack([0 * fin[:, 0], fin[:, 1:3].mean(1), fin[:, 3]], 1), 0.3, 80)


# ---- the Stealth Fighter: hard planes that each catch their own light, two greys, an amber canopy ----
def stealth_fighter(near):
    craft = Craft()
    P = patches(top=(0, 0, 512, 404, (-18.4, 18.4), (-14.5, 14.5)), fin=(516, 260, 180, 140, (-15.6, -6.8), (23.6, 30)),
                glass=(0, 408, 200, 100, (5.4, 13.2), (-np.pi / 2, np.pi / 2)), side=(204, 408, 300, 100, (-18, 8), (20, 26)),
                pit=(700, 260, 60, 40, (0, 1), (0, 1)), lip=(700, 304, 40, 40, (0, 1), (0, 1)))
    top, side_ = lambda q: (q[..., 1], q[..., 0]), lambda q: (q[..., 1], q[..., 2])
    # y, then x and z of: middle of the back, shoulder, chine, lower side, middle of the belly
    body = [(18.2, 0, 22.95, 0, 22.95, 0, 22.95, 0, 22.95, 0, 22.95), (13.4, 0, 24.1, 0.55, 23.95, 1.5, 23.05, 0.85, 22.15, 0, 22.0),
            (10.2, 0, 24.8, 0.95, 24.6, 2.45, 23.15, 1.5, 21.7, 0, 21.5), (7.0, 0, 25.2, 1.35, 25.0, 3.3, 23.3, 2.3, 21.4, 0, 21.2),
            (3.6, 0, 25.45, 1.8, 25.25, 5.2, 23.45, 4.3, 21.3, 0, 21.0), (-1, 0, 25.45, 2.2, 25.2, 5.6, 23.5, 4.5, 21.3, 0, 21.0),
            (-7, 0, 25.15, 2.4, 24.95, 5.6, 23.5, 4.2, 21.6, 0, 21.4), (-11.5, 0, 24.75, 2.4, 24.6, 4.7, 23.45, 3.2, 22.0, 0, 21.9),
            (-14.2, 0, 24.3, 2.2, 24.2, 3.0, 23.45, 2.3, 22.4, 0, 22.4)]
    half = np.array(body)
    if not near:
        half = half[[0, 2, 4, 6, 8]]
    y, h = half[:, 0], half[:, 1:].reshape(len(half), 5, 2)
    full = np.concatenate([h, h[:, -2::-1] * (-1, 1)], 1)
    q = np.stack([full[..., 0], np.broadcast_to(y[:, None], full.shape[:2]), full[..., 1]], -1)
    axis = np.stack([0 * y, y, h[..., 1].mean(1)], 1)
    craft.sheet(q, P["top"].uv(*top(q)), axis, 0.35, 16)
    craft.sheet(np.stack([q[-1], np.broadcast_to(q[-1].mean(0), q[-1].shape)]), P["pit"].uv(np.full((2, 9), 0.4), np.full((2, 9), 0.5)), (0, -1, 0), 0, 16, 0.6)

    dome = [(13.0, 0.2, 0.05, 24.05), (11.9, 0.95, 0.95, 24.05), (10.3, 1.38, 1.85, 24.15), (8.8, 1.45, 2.05, 24.35), (7.0, 1.2, 1.5, 24.55), (5.5, 0.5, 0.75, 24.7)]
    bubble(craft, dome if near else dome[::2] + dome[-1:], 10 if near else 4, P["glass"], 0.95, 50, 1.3)

    def box(front, back, deep, way, gloss=0.35):
        """A duct with flat sides: outer walls, a pale lip and a dark hollow."""
        front, back = np.array(front, float), np.array(back, float)
        ring_ = lambda q: np.vstack([q, q[:1]])
        mid = np.stack([front.mean(0), back.mean(0)])
        s = np.stack([ring_(front), ring_(back)])
        craft.sheet(s, P["side"].uv(*side_(s)), mid, gloss, 16)
        inner = front + (front.mean(0) - front) * (0.17 / np.linalg.norm(front.mean(0) - front, axis=1))[:, None]
        s = np.stack([ring_(front), ring_(inner)])
        craft.sheet(s, P["lip"].uv(np.full(s.shape[:2], 0.5), np.full(s.shape[:2], 0.5)), -np.array(way, float), 0.35, 40)
        hollow(craft, inner, way, deep if near else 0.3, P["pit"], 0.8)

    for side in (1, -1):
        at = lambda *p: np.array([(side * x, y, z) for x, y, z in p])
        box(at((2.35, 6.4, 24.25), (4.95, 5.7, 23.75), (4.35, 6.9, 21.25), (2.1, 7.5, 21.2)), at((2.3, 1, 24.0), (5.4, 1, 23.5), (4.4, 0, 21.3), (2, 0, 21.1)), 2.2, (0, -1, 0))
        box(at((0.14, -17.0, 24.15), (2.05, -17.0, 24.1), (1.9, -17.5, 22.75), (0.14, -17.5, 22.7)), at((0.14, -13, 24.35), (2.3, -13, 24.2), (2.2, -13, 22.3), (0.14, -13, 22.3)), 1.8, (0, 1, 0))
        rows = [(4.6, 3.0, -12.2, 23.45, 0.75), (14.0, -5.3, -8.6, 23.2, 0.3), (14.25, -5.9, -8.4, 23.2, 0.12)]
        hard = [(1, 0), (0.86, 0.75), (0.1, 1), (0, 0), (0.12, -1), (1, 0)]
        wing(craft, rows if near else rows[:2], P["top"], top, hard, side=side, gloss=0.35, crease=9)
        craft.plate(at((2.6, -13.2, 23.4), (6.2, -12.2, 23.4), (8.3, -14.6, 23.35), (7.3, -17.7, 23.35), (4.4, -18.0, 23.4), (2.6, -15.8, 23.4)), (0, 0, 1), 0.34, 0.5, P["top"], top, 0.35)
        foot, tip = np.array([side * 2.7, 0, 24.3]), np.array([side * 5.5, 0, 29.4])
        up = tip - foot
        fin = [foot + up * t + (0, y, 0) for t, y in ((-0.1, -6.8), (0.0, -7.2), (0.93, -11.6), (1, -12.2), (1, -14.4), (0.12, -14.7), (-0.1, -13.6))]
        craft.plate(fin, np.cross((0, 1, 0), up), 0.36, 0.45, P["fin"], side_, 0.35)

    def paint(sheet):
        base, dark, pale, edge = rgb(103, 109, 118), rgb(74, 79, 88), rgb(136, 143, 152), rgb(172, 179, 188)
        for k, patch in P.items():
            a, b = patch.grid()
            s = np.abs(b)
            if k == "pit":
                pit_paint(sheet, patch, rgb(70, 74, 82))
                continue
            c = np.broadcast_to(base, (*a.shape, 3)).copy()
            if k == "top":
                fill = lambda c, pts, colour, t=1.0: mix(c, colour, t * inside(a, s, pts))
                # Broad planes: a dark spine, pale shoulders, and wings dark behind a pale leading edge.
                spine = [(13.4, 0), (13.4, 0.55), (7, 1.35), (3.6, 1.8), (-1, 2.2), (-7, 2.4), (-14.2, 2.2), (-14.2, 0)]
                chine = [(18.2, 0), (13.4, 1.5), (10.2, 2.45), (7, 3.3), (3.6, 5.2), (-1, 5.6), (-7, 5.6), (-11.5, 4.7), (-14.2, 3)]
                c = fill(c, spine, dark, 0.8)
                c = fill(c, [(18.4, -1), (18.4, 2), (14.4, 2), (14.0, 1.1), (14.4, 0.5), (14.0, -1)], dark, 0.9)
                c = fill(c, [(3, 5.6), (-5.4, 14.3), (-8.6, 14.3), (-11.8, 5.6)], dark, 0.6)
                c = fill(c, [(3.4, 5.3), (-5.2, 14.2), (-6.0, 14.2), (1.8, 5.5)], pale, 0.75)
                c = fill(c, [(-9.6, 5.9), (-8.1, 12.6), (-9.4, 12.9), (-11.5, 5.9)], base, 1)
                for pts in ([(1.2, 2.5), (0.4, 4.6), (-2.6, 5.0), (-3.4, 4.0), (-2.6, 2.6)], [(-3.6, 7.2), (-5, 9.6), (-7.4, 9.0), (-7.2, 7.0), (-5.4, 6.2)],
                            [(5.6, 0.1), (5.2, 0.9), (1.2, 1.1), (0.6, 0.1)], [(-6.4, 0.6), (-6.9, 1.7), (-11, 1.8), (-11.4, 0.6)], [(-6.6, 3.0), (-7.4, 4.8), (-10.4, 4.2), (-10.2, 2.9)]):
                    c = fill(c, pts, pale, 0.62)
                stab = [(-13.2, 2.6), (-12.2, 6.2), (-14.6, 8.3), (-17.7, 7.3), (-18, 4.4), (-15.8, 2.6)]
                c = worn(c, a, b, 71, 0.09)
                c = seam(c, a, s, [spine[:-1], [(1.2, 2.5), (0.4, 4.6), (-2.6, 5.0), (-3.4, 4.0), (-2.6, 2.6), (1.2, 2.5)], [(-3.6, 7.2), (-5, 9.6), (-7.4, 9.0), (-7.2, 7.0), (-5.4, 6.2), (-3.6, 7.2)],
                                   [(1.8, 5.5), (-6.0, 14.2)], [(-9.6, 5.9), (-8.1, 12.6), (-9.4, 12.9)], [(-9.0, 9.0), (-10.8, 9.0)], [(-1.2, 7.6), (-9.2, 7.6)], [(-13.6, 4.4), (-17.2, 5.6)],
                                   [(3.6, 0), (4.4, 0.6), (3.6, 1.2), (4.2, 1.8)], [(-3, 0), (-3.7, 0.7), (-3, 1.4), (-3.7, 2.3)], [(14.0, 0), (14.4, 0.5), (14.0, 1.1)], [(-6.4, 0.6), (-6.9, 1.7), (-11, 1.8), (-11.4, 0.6), (-6.4, 0.6)]], 0.5, 0.055)
                # The two small doors on the shoulders.
                door = [(2.9, 2.6), (1.7, 3.5), (1.7, 2.6)]
                c = mix(c, rgb(26, 28, 32), inside(a, s, door))
                rim = np.minimum.reduce([far(a, s, chine), far(a, s, [(3, 4.6), (-5.3, 14.0), (-8.5, 14.1), (-12.1, 4.6)]) * 0.9, far(a, s, stab, True), far(a, s, door, True) * 1.6])
                c = mix(c, edge, 0.75 * smooth(1.9 - rim / 0.09))
            elif k == "fin":
                shape = [(-7.2, 24.3), (-11.6, 29.05), (-12.2, 29.4), (-14.4, 29.4), (-14.7, 24.9)]
                c = mix(base, dark, 0.5 * inside(a, b, shape))
                c = mix(c, pale, 0.7 * inside(a, b, [(-7.2, 24.3), (-11.6, 29.05), (-12.4, 29.05), (-8.4, 24.3)]))
                c = seam(worn(c, a, b, 77, 0.09), a, b, [[(-8.4, 24.3), (-12.4, 29.05)], [(-13, 24.3), (-13.2, 27.6), (-14.6, 27.6)]], 0.5, 0.05)
                c = mix(c, edge, 0.75 * smooth(1.9 - far(a, b, shape) / 0.09))
            elif k == "side":
                c = worn(c, a, b, 79, 0.09)
                c = mix(c, rgb(92, 90, 92), smooth((-14.4 - a) / 0.1))
                c = seam(c, a, b, [[(-14.4, 19), (-14.4, 27)], [(-15.8, 19), (-15.8, 27)], [(3.4, 19), (3.4, 27)]], 0.5, 0.06)
            elif k == "lip":
                c = c * 0 + rgb(178, 186, 196)
            else:
                c = mix(rgb(84, 70, 30), rgb(190, 154, 74), smooth(1.35 - s) * smooth((a - 4) / 5))
                c = mix(c, rgb(255, 240, 190), 0.85 * np.exp(-(((b + 0.55) / 0.13) ** 2)) * smooth((12.4 - a) / 0.8) * smooth((a - 6.4) / 0.8))
                bow = np.minimum(np.abs(a - 9.9 + 0.35 * s), 9)
                c = mix(c, dark, smooth(2 - bow / 0.12))
                c = mix(c, base, smooth((s - 1.22) / 0.05) + smooth((6.7 - 0.6 * s - a) / 0.12) * (1 - smooth((s - 1.22) / 0.05)))
                c = c * (1 - 0.5 * smooth(1.8 - np.abs(s - 1.21) / 0.03))[..., None]
            patch.draw(sheet, c)

    return craft, paint, rgb(103, 109, 118)


# ---- the Stealth Bomber: one smooth skin swelling into a hump, saw-toothed behind, with two cowled engines ----
def stealth_bomber(near):
    craft = Craft()
    P = patches(top=(0, 0, 512, 338, (-16.1, 16.1), (-10.63, 10.63)), cowl=(0, 342, 260, 110, (-6, 4.2), (-np.pi / 2, np.pi / 2)),
                pit=(516, 260, 60, 40, (0, 1), (0, 1)), lip=(580, 260, 40, 40, (0, 1), (0, 1)))
    top = lambda q: (q[..., 0], q[..., 1])
    tail = np.array([(0, -6.4), (2.7, -3.7), (5.5, -6.5), (8.5, -3.6), (9.9, -6.9), (15.6, -10.45), (15.95, -9.6)])
    front = lambda x: 10.3 - 1.165 * x
    back = lambda x: np.interp(x, *tail.T)
    x = np.array([0, 0.7, 1.4, 2.1, 2.7, 3.4, 4.4, 5.5, 7, 8.5, 9.9, 12.6, 15.2, 15.95] if near else [0, 1.4, 2.7, 5.5, 8.5, 9.9, 15.95])
    t = np.array([0, 0.03, 0.09, 0.18, 0.28, 0.4, 0.55, 0.72, 0.87, 1] if near else [0, 0.1, 0.25, 0.45, 0.72, 1])
    u = np.array([0.88, 0.5, 0.16, 0.05] if near else [0.5, 0.12])

    def skin(x, y, t, over):
        chord = front(x) - back(x)
        thick = np.interp(x, [0, 3, 6, 9.9, 15.95], [1.5, 1.35, 1.0, 0.6, 0.12])
        rise = np.interp(t, [0, 0.03, 0.09, 0.18, 0.28, 0.4, 0.55, 0.72, 0.87, 1], [0, 0.24, 0.5, 0.76, 0.93, 1, 0.92, 0.66, 0.32, 0])
        z = 23.0 + 0.012 * x
        if not over:
            return z - 0.75 * thick * rise * np.interp(x, [0, 5, 16], [1.15, 1, 0.8])
        # The hump: a long teardrop from behind the nose to the tail's middle point.
        wide = np.interp(y, [-6.4, -4, 0, 4, 7, 9, 10.3], [0.7, 1.5, 2.3, 2.45, 2.0, 1.2, 0.5])
        high = np.interp(y, [-6.4, -4, -1, 2, 4.5, 6.4, 8, 9.3, 10.3], [0, 0.35, 1.0, 1.5, 1.62, 1.3, 0.68, 0.2, 0])
        return z + 0.72 * thick * rise + high * smooth(1.15 - np.abs(x) / wide / 1.5)

    for side in (1, -1):
        for over, share in ((True, t), (False, np.r_[1, u, 0])):
            X, T = np.meshgrid(x, share, indexing="ij")
            Y = front(X) + (back(X) - front(X)) * T
            q = np.stack([side * X, Y, skin(X, Y, T, over)], -1)
            # One smooth skin across the middle: both halves are one part.
            craft.sheet(q, P["top"].uv(*top(q)), (0, 0, 1 if over else -1), 0.32, 60, new=side == 1 and over)

    sides = 8 if near else 4
    a = np.linspace(-np.pi / 2, np.pi / 2, sides + 1)
    for side in (1, -1):
        rows = np.array([(3.3, 1.4, 1.3, 23.6), (2.0, 1.55, 1.34, 23.6), (0, 1.55, 1.15, 23.6), (-2.6, 1.25, 0.72, 23.4), (-5.2, 0.6, 0.2, 23.1)] if near else [(3.3, 1.4, 1.3, 23.6), (0, 1.55, 1.15, 23.6), (-5.2, 0.6, 0.2, 23.1)])
        y, w, h, z = rows.T[..., None]
        flat = np.sign(np.sin(a)) * np.abs(np.sin(a)) ** 0.75
        q = np.stack(np.broadcast_arrays(side * 4.6 + w * flat, y + 0 * a, z + h * np.cos(a) ** 0.75), -1)
        q[0, :, 1] -= 0.55 * np.cos(a) + side * 0.5 * np.sin(a)  # the mouth is raked back over the wing
        middle = np.concatenate([0 * y + side * 4.6, y, z - 0.3], 1)
        craft.sheet(q, P["cowl"].uv(*np.broadcast_arrays(q[..., 1], a[None])), middle, 0.32, 60)
        mouth = q[0]
        centre = np.array([side * 4.6, mouth[:, 1].mean(), 23.75])
        inner = centre + (mouth - centre) * 0.84
        s = np.stack([mouth, inner])
        craft.sheet(s, P["lip"].uv(np.full(s.shape[:2], 0.5), np.full(s.shape[:2], 0.5)), (0, 1, 0), 0.35, 40)
        hollow(craft, inner, (0, -1, 0), 1.5 if near else 0.3, P["pit"], 0.85)

    def paint(sheet):
        base, dark, pale = rgb(110, 112, 118), rgb(86, 88, 94), rgb(146, 149, 156)
        for k, patch in P.items():
            a, b = patch.grid()
            s = np.abs(a)
            if k == "pit":
                pit_paint(sheet, patch, rgb(56, 58, 64))
                continue
            if k == "lip":
                patch.draw(sheet, np.broadcast_to(rgb(158, 164, 174), (*a.shape, 3)))
                continue
            c = np.broadcast_to(base, (*a.shape, 3)).copy()
            if k == "cowl":
                c = seam(worn(c, a, b, 55, 0.09), a, b, [[(1.8, -2), (1.8, 2)], [(-2.2, -2), (-2.2, 2)]], 0.55, 0.05)
                c = mix(c, dark * 0.7, smooth((-3.6 - a) / 1.2))
                patch.draw(sheet, c)
                continue
            line = lambda x, d: (x, 10.3 - 1.165 * x - d)
            saw = [tuple(p) for p in tail[:6]]
            step = [(x, y + 1.5) for x, y in saw[:5]] + [(14.6, -8.3)]
            c = mix(c, dark, 0.75 * inside(s, b, saw + step[::-1]))
            c = mix(c, dark, 0.45 * inside(s, b, [(6.6, 1.2), (9.4, -2.0), (8.4, -2.4), (5.8, -0.6)]))
            c = mix(c, pale, 0.2 * inside(s, b, [(2.9, 5.2), (6.2, 1.6), (6.2, 0.2), (2.9, 3.8)]))
            c = worn(c, a, b, 51, 0.1)
            hump = [(0.9, 8.6), (2.2, 6.2), (2.75, 3.4), (2.55, 0), (1.7, -3.2), (0.8, -5.4)]
            c = seam(c, s, b, [step, hump, [line(0, 1.5), line(14.4, 1.0)], [(6.6, 1.2), (9.4, -2.0), (8.4, -2.4), (5.8, -0.6), (6.6, 1.2)], [(9.9, -5.4), line(9.9, 1.2)], [(12.6, -7.2), line(12.6, 1.0)],
                               [(8.5, -2.1), (7.0, 0.9)], [(0, 3.2), (2.7, 3.2)], [(0, -1.2), (2.2, -1.2)], [(2.7, -2.2), (3.0, 0.4)], [(5.5, -5), (6.2, -1.2)]], 0.52, 0.055)
            # Scorched troughs behind the engines.
            c = mix(c, rgb(44, 42, 44), 0.8 * smooth(1.5 - far(s, b, [(4.6, -4.6), (4.9, -5.6)]) / 0.4))
            rim = np.minimum(far(s, b, [line(0, 0), line(15.6, 0)]) * 0.75, far(s, b, saw + [(15.95, -9.6)]))
            c = mix(c, pale, 0.8 * smooth(1.9 - rim / 0.1))
            # The trough that leads into each engine, with a saw-toothed lip.
            trough = [(3.3, 2.6), (3.2, 4.0), (4.1, 4.6), (4.9, 3.7), (5.9, 3.0), (6.0, 1.6)]
            c = np.where(inside(s, b, trough)[..., None], rgb(30, 31, 35), c)
            c = mix(c, pale, 0.9 * smooth(1.9 - far(s, b, trough[1:5]) / 0.09))
            # Four panes round the front of the hump.
            for pts in ([(0.1, 8.75), (0.1, 7.45), (0.98, 7.2), (0.82, 8.42)], [(1.0, 8.2), (1.14, 7.1), (1.75, 6.1), (1.72, 7.05)]):
                c = mix(c, rgb(176, 182, 190), smooth(1.9 - far(s, b, pts, True) / 0.075))
                glass = mix(rgb(30, 40, 50), rgb(120, 148, 166), smooth((b - 6.6) / 2.4) * smooth(0.9 - 0.4 * (a + 1)))
                c = np.where(inside(s, b, pts)[..., None], glass, c)
            patch.draw(sheet, c)

    return craft, paint, rgb(110, 112, 118)


CRAFTS = {"jet-fighter": jet_fighter, "jet-bomber": jet_bomber, "stealth-fighter": stealth_fighter, "stealth-bomber": stealth_bomber}


def build(name, out):
    was = lambda file: subprocess.check_output(["git", "show", f"{SOURCE}:{PACKS}/unit-{name}/{file}"])
    manifest = json.loads(was("manifest.json"))
    corners, indices = np.frombuffer(was("mesh.v"), CORNER), np.frombuffer(was("mesh.i"), "<u2")
    skins = np.frombuffer(was("skin.v"), "u1").reshape(-1, 8)
    files = {"mesh.v": bytearray(), "mesh.i": bytearray(), "skin.v": bytearray()}
    model = manifest["models"][name]
    every = []
    for level, near in zip(model["levels"], (True, False), strict=True):
        craft, paint, ground = CRAFTS[name](near)
        v, tri = craft.done()
        # All that stands on the stone or holds it up is kept: the aircraft's own corners hang on bone 1 alone.
        (a, n), (b, m) = level["corners"], level["indices"]
        skin, tris = skins[a : a + n], indices[b : b + m].reshape(-1, 3)
        kept = skin[:, 0] == 0
        tris = (np.cumsum(kept) - 1)[tris[kept[tris].all(1)]] + len(v)
        hold = np.zeros((len(v), 8), "u1")
        hold[:, [0, 4]] = 1, 255
        v, tri = np.concatenate([v, corners[a : a + n][kept]]), np.vstack([tri, tris])
        level["corners"], level["indices"] = [len(files["mesh.v"]) // 24, len(v)], [len(files["mesh.i"]) // 2, tri.size]
        files["mesh.v"] += v.tobytes()
        files["mesh.i"] += tri.astype("<u2").tobytes()
        files["skin.v"] += np.vstack([hold, skin[kept]]).tobytes()
        every.append(v["p"])
    every = np.concatenate(every)
    model["radius"] = round(float(np.hypot(*every[:, :2].T).max()), 3)
    model["high"] = round(float(every[:, 2].max()), 3)
    old = np.asarray(Image.open(io.BytesIO(was("paint.webp"))).convert("RGB")) / 255
    sheet = np.broadcast_to(ground, (H, W, 3)).copy()
    sheet[:256, 512:] = old[:256, 512:]
    paint(sheet)
    picture = io.BytesIO()
    Image.fromarray(np.rint(sheet * 255).astype("u1")).save(picture, "WEBP", quality=manifest["paint"]["quality"], method=6)
    files |= {"paint.webp": picture.getvalue(), "poses.f32": was("poses.f32")}
    pack = out / f"unit-{name}"
    pack.mkdir(parents=True, exist_ok=True)
    for file, data in files.items():
        (pack / file).write_bytes(data)
        manifest["sha256"][file] = hashlib.sha256(data).hexdigest()
    (pack / "manifest.json").write_text(json.dumps(manifest, sort_keys=True) + "\n")
    print(name, [r["indices"][1] // 3 for r in model["levels"]], [r["corners"][1] for r in model["levels"]], sum(map(len, files.values())), len(files["paint.webp"]))


if __name__ == "__main__":
    # python3 jets.py [names ...] [--out DIR]
    names = sys.argv[1:]
    out = PACKS
    if "--out" in names:
        out = Path(names.pop(names.index("--out") + 1))
        names.remove("--out")
    for name in names or CRAFTS:
        build(name, out)
