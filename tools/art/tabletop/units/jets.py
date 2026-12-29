"""What the four jets' builders share: brushes, shapes and soft shade. It writes no pack: jet_fighter.py and stealth_fighter.py
(through jet_kit.py) and jet_bomber.py and stealth_bomber.py (with bomber_kit.py) each build their own with it. NumPy.

The builders read the stone and its part of the sheet from the packs as they were at SOURCE. x runs across the wings, y toward
the nose, z up.
"""
from pathlib import Path
import numpy as np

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

    def light(self, at, n, p):
        return shade(at, n, p)

    def done(self, among=None):
        """Corners and triangles. `among` is what stands in their light, if more than themselves."""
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
        lit = self.light(v["p"].astype(float), v["n"][:, :3] / 127, p if among is None else among)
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


def patches(**boxes):
    return {k: Patch(*v) for k, v in boxes.items()}
