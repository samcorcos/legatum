"""Smooth shapes with their own paint, for figures that are built and not carved: muskets.py makes its three men with it.

A `Part` is a surface p(u, v): u goes round it, v goes along it, both from 0 to 1. The near, middle and far copy of a figure take fewer
places on the same surface, and lie on the same chart of the sheet, so all three agree and the paint is laid only once. Paint is worked
out in every texel from its place on the body. Light that folds, seams and hollows would catch is baked in; the game adds the sun.

Axes are the board's: x to the figure's left, y ahead of him, z up, 0 on the ground. It is a left-handed space."""
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from bake import raster  # noqa: E402

X, Y, Z = np.eye(3)
GUTTER = 3


def soft(x, lo, hi):
    """0 at lo and below, 1 at hi and above."""
    t = np.clip((np.asarray(x, float) - lo) / (hi - lo), 0, 1)
    return t * t * (3 - 2 * t)


def band(x, lo, hi, edge=.1):
    return soft(x, lo - edge / 2, lo + edge / 2) * (1 - soft(x, hi - edge / 2, hi + edge / 2))


def curve(xs, ys):
    """A smooth line through places that never swings past them (Fritsch and Carlson)."""
    xs, ys = np.asarray(xs, float), np.asarray(ys, float)
    flat = ys.ndim == 1
    ys = ys.reshape(len(xs), -1)
    h, d = np.diff(xs)[:, None], np.diff(ys, axis=0) / np.diff(xs)[:, None]
    m = np.zeros_like(ys)
    m[0], m[-1] = d[0], d[-1]
    a, b = d[:-1], d[1:]
    w, x = 2 * h[1:] + h[:-1], h[1:] + 2 * h[:-1]
    same = a * b > 0
    m[1:-1] = np.where(same, (w + x) / (w / np.where(same, a, 1) + x / np.where(same, b, 1)), 0)

    def at(x):
        x = np.clip(np.asarray(x, float), xs[0], xs[-1])
        i = np.clip(np.searchsorted(xs, x, 'right') - 1, 0, len(xs) - 2)
        k, t = h[i, 0][..., None], ((x - xs[i]) / h[i, 0])[..., None]
        out = ((1 + 2 * t) * (1 - t) ** 2 * ys[i] + t * (1 - t) ** 2 * k * m[i] + t * t * (3 - 2 * t) * ys[i + 1] - t * t * (1 - t) * k * m[i + 1])
        return out[..., 0] if flat else out
    return at


def noise(p, size, seed=1):
    """Smooth unevenness from -1 to 1. `size` is how far apart its bumps are, one number or one for each axis."""
    grid = np.random.RandomState(seed).rand(32, 32, 32) * 2 - 1
    q = np.asarray(p, float) / size + 7.3 * seed
    i = np.floor(q).astype(int)
    f = q - i
    f = f * f * (3 - 2 * f)
    out = 0
    for k in range(8):
        c = [(k >> j) & 1 for j in range(3)]
        out = out + grid[tuple((i[..., j] + c[j]) % 32 for j in range(3))] * np.prod([f[..., j] if c[j] else 1 - f[..., j] for j in range(3)], 0)
    return out


def ridges(p, size, seed=1):
    """Narrow folds with broad hollows between them, 0 to 1."""
    return (1 - np.abs(noise(p, size, seed)) * 1.6).clip(0) ** 2


def unit(v):
    v = np.asarray(v, float)
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-9)


def dot(a, b):
    return (np.asarray(a) * b).sum(-1)


# --- Surfaces -------------------------------------------------------------------

def tube(path, across, along, start=X, fine=240):
    """A pipe on a smooth line through places. `across(u, v)` gives how far out it goes, along the first and the second direction across
    the line, which `start` sets and the line carries along without twisting. `along(v)` is the share of the line."""
    path = np.asarray(path, float)
    far = np.r_[0, np.cumsum(np.linalg.norm(np.diff(path, axis=0), axis=1))]
    line = curve(far / far[-1], path) if len(path) > 2 else (lambda t: path[0] + (path[1] - path[0]) * np.asarray(t, float)[..., None])
    t = np.linspace(0, 1, fine)
    p = line(t)
    d = unit(np.gradient(p, axis=0))
    a = [unit(np.asarray(start, float) - d[0] * (d[0] @ start))]
    for k in d[1:]:
        a.append(unit(a[-1] - k * (k @ a[-1])))
    a = np.array(a)
    b = np.cross(d, a)

    def surf(u, v):
        s = np.clip(along(v), 0, 1) * (fine - 1)
        i = np.minimum(s.astype(int), fine - 2)
        w = (s - i)[..., None]
        q, one, two = (k[i] * (1 - w) + k[i + 1] * w for k in (p, a, b))
        x, y = across(u, v)
        return q + one * np.asarray(x)[..., None] + two * np.asarray(y)[..., None]
    surf.length = far[-1]
    return surf


def ring(u, a, b=None, square=2.):
    """Across a pipe: an ellipse, or with a larger `square` one with corners."""
    b = a if b is None else b
    c, s = np.cos(2 * np.pi * u), np.sin(2 * np.pi * u)
    k = (np.abs(c) ** square + np.abs(s) ** square) ** (-1 / square)
    return a * c * k, b * s * k


def bent(a, b, c, soft_=1.7, out=.25, n=9):
    """The line of a limb from joint a over b to c, round at b, and the share of it at which b lies."""
    one, two = unit(b - a), unit(c - b)
    k = b + unit(one - two) * out if np.linalg.norm(one - two) > 1e-3 else b
    p, q = b - one * soft_, b + two * soft_
    t = np.linspace(0, 1, n)[:, None]
    arc = p * (1 - t) ** 2 + 2 * k * t * (1 - t) + q * t * t
    line = np.concatenate([[a], [(a + p) / 2], arc, [(c + q) / 2], [c]])
    far = np.r_[0, np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))]
    return line, far[2 + n // 2] / far[-1]


def around(points, centre, normal, thick=.05, bins=72, near=.35, front=Y):
    """The line in which a band round a body lies: the outermost of its places in a plane, seen from a centre in it."""
    normal = unit(normal)
    one = unit(front - normal * (normal @ front))
    two = np.cross(normal, one)
    d = points - centre
    d = d[np.abs(d @ normal) < near]
    angle, far = np.arctan2(d @ two, d @ one), np.hypot(d @ one, d @ two)
    k = ((angle / (2 * np.pi)) % 1 * bins).astype(int) % bins
    r = np.zeros(bins)
    np.maximum.at(r, k, far)
    ok = r > 0
    where = np.flatnonzero(ok)
    r = np.interp(np.arange(bins), np.r_[where - bins, where, where + bins], np.tile(r[where], 3))
    for _ in range(1):  # A strap bridges hollows.
        r = np.maximum(r, (np.roll(r, 1) + np.roll(r, -1)) / 2)
    r = (np.roll(r, 1) + 2 * r + np.roll(r, -1)) / 4 + thick
    a = 2 * np.pi * (np.arange(bins) + .5) / bins

    def at(t):
        """Place and outward direction at a share of the way round, from the front."""
        t = np.asarray(t, float) % 1
        s = np.interp(t * bins, np.arange(-1, bins + 2) + .5, r[np.arange(-1, bins + 2) % bins])
        w = 2 * np.pi * t
        o = one * np.cos(w)[..., None] + two * np.sin(w)[..., None]
        return centre + o * s[..., None], o
    at.normal, at.angles = normal, a
    return at


def strap(line, wide, thick=.13, first=0., last=1.):
    """A flat band along a line from `around`: u goes round its section, and v along it."""
    def surf(u, v):
        p, o = line(first + (last - first) * v)
        x, y = ring(u, wide / 2, thick, 4.)
        return p + line.normal * np.asarray(x)[..., None] + o * np.asarray(y)[..., None]
    return surf


# --- Parts ----------------------------------------------------------------------

class Part:
    """`cuts` gives for each copy the number of places round and the shares along: a count, or the shares themselves, or None where
    this copy goes without it. Parts of one `group` take light from each other, `deep` says how much. `size` is the chart, in texels across (u) and down (v). `hold(p, u, v)` gives {bone: share}."""

    def __init__(self, name, surf, cuts, size, hold, paint, wrap=True, relief=None, gloss=8, group='body', flip=False, deep=1.):
        self.name, self.surf, self.size, self.hold, self.paint = name, surf, size, hold, paint
        self.cuts = [c and (c[0], np.linspace(0, 1, c[1]) if np.isscalar(c[1]) else np.asarray(c[1], float)) for c in cuts]
        self.wrap, self.relief, self.gloss, self.group, self.flip, self.deep = wrap, relief, gloss, group, flip, deep

    def normal(self, u, v):
        """Out of the surface: from its slopes, a little off its ends."""
        e = 2e-3
        w = np.clip(v, 4 * e, 1 - 4 * e)
        a = self.surf(u + e, w) - self.surf(u - e, w) if self.wrap else self.surf(np.minimum(u + e, 1), w) - self.surf(np.maximum(u - e, 0), w)
        b = self.surf(u, w + e) - self.surf(u, w - e)
        n = unit(np.cross(a, b))
        return n * self.side()

    def side(self):
        if not hasattr(self, '_side'):
            u, v = np.meshgrid((np.arange(24) + .5) / 24, (np.arange(24) + .5) / 24)
            p, e = self.surf(u, v), 2e-3
            n = np.cross(self.surf(u + e, v) - self.surf(u - e, v), self.surf(u, v + e) - self.surf(u, v - e))
            s = np.sign((n * (p - p.mean(1, keepdims=True))).sum()) or 1
            self._side = -s if self.flip else s
        return self._side

    def grid(self, level):
        """Corners and faces of one copy."""
        n, vs = self.cuts[level]
        if np.isscalar(n):
            us = np.linspace(0, 1, n + 1)
        else:
            us = np.asarray(n, float)
        u, v = np.meshgrid(us, vs)
        p, normal = self.surf(u, v), self.normal(u, v)
        if self.wrap and np.isscalar(n):  # A pipe with few sides is as thick as a round one.
            middle = p[:, :-1].mean(1, keepdims=True)
            p = middle + (p - middle) * np.sqrt(2 * np.pi / n / np.sin(2 * np.pi / n)) ** .8 if n > 4 else p
        w = len(us)
        a = (np.arange(len(vs) - 1)[:, None] * w + np.arange(w - 1)[None]).ravel()
        f = np.concatenate([np.stack([a, a + 1, a + w], 1), np.stack([a + 1, a + w + 1, a + w], 1)])
        p, normal, u, v = p.reshape(-1, 3), normal.reshape(-1, 3), u.ravel(), v.ravel()
        face = np.cross(p[f[:, 1]] - p[f[:, 0]], p[f[:, 2]] - p[f[:, 0]])
        keep = np.linalg.norm(face, axis=1) > 1e-6
        f = f[keep]
        if self.side() > 0:  # Outward faces go the other way round in a left-handed space.
            f = f[:, ::-1]
        return p, normal, u, v, f

    def lay(self, box, sheet):
        """Where a place on the surface lies on the sheet."""
        x, y = box
        w, h = self.size
        return lambda u, v: np.stack([(x + GUTTER + u * w) / sheet[0], (y + GUTTER + v * h) / sheet[1]], -1)


def shelves(parts, sheet):
    """A place on the sheet for each chart, tallest first."""
    x = y = tall = 0
    out = {}
    for p in sorted(parts, key=lambda p: (-p.size[1], -p.size[0], p.name)):
        w, h = p.size[0] + 2 * GUTTER, p.size[1] + 2 * GUTTER
        if x + w > sheet[0]:
            x, y, tall = 0, y + tall, 0
        if y + h > sheet[1]:
            raise ValueError(f'{p.name}: the sheet is full')
        out[p.name] = (x, y)
        x, tall = x + w, max(tall, h)
    return out, y + tall


# --- Light ----------------------------------------------------------------------

class Sky:
    """How much of the sky every place sees, past a set of faces."""

    def __init__(self, p, f, ways=48, cell=.22):
        k = np.arange(ways) + .5
        z, a = 1 - 1.5 * k / ways, np.pi * (1 + 5 ** .5) * k  # Down to half below level: the ground gives light too.
        r = np.sqrt(np.maximum(1 - z * z, 0))
        self.to = np.stack([r * np.cos(a), r * np.sin(a), z], 1)
        self.maps, self.cell = [], cell
        for d in self.to:
            one = unit(np.cross(d, X if abs(d[0]) < .8 else Y))
            two = np.cross(d, one)
            q = np.stack([p @ one, p @ two, p @ d], 1)
            lo = q[:, :2].min(0) - 1
            w, h = np.ceil((q[:, :2].max(0) + 1 - lo) / cell).astype(int)
            deep = raster(np.c_[(q[:, :2] - lo) / cell, q[:, 2]], f, w, h)[0]
            self.maps.append((one, two, lo, deep))

    def seen(self, p, n, off=.25):
        q = p + n * off
        total = light = 0
        for d, (one, two, lo, deep) in zip(self.to, self.maps):
            w = np.maximum(n @ d, 0) * (1 if d[2] > 0 else .45)
            x = np.clip(((q @ one - lo[0]) / self.cell).astype(int), 0, deep.shape[1] - 1)
            y = np.clip(((q @ two - lo[1]) / self.cell).astype(int), 0, deep.shape[0] - 1)
            light = light + w * np.clip(1 - (deep[y, x] - q @ d - .1) / .25, 0, 1)
            total = total + w
        return light / np.maximum(total, 1e-6)


class Texels:
    """What a part's paint rule works with: u, v, place p and direction n of every texel, how high its folds stand (d), and colour c."""

    def __init__(self, part):
        w, h = part.size
        g = GUTTER
        u, v = np.meshgrid((np.arange(-g, w + g) + .5) / w, (np.arange(-g, h + g) + .5) / h)
        u = u if part.wrap else np.clip(u, 0, 1)
        self.part, self.u, self.v = part, u % 1 if part.wrap else u, np.clip(v, 0, 1)
        self.p, self.n = part.surf(self.u, self.v), part.normal(self.u, self.v)
        self.d = np.zeros(u.shape) if part.relief is None else part.relief(self.u, self.v, self.p)
        self.c = np.zeros((*u.shape, 3))
        self.wear = np.zeros(u.shape)

    def put(self, share, colour):
        s = np.broadcast_to(np.clip(share, 0, 1), self.u.shape)[..., None]
        self.c = self.c * (1 - s) + np.asarray(colour, float) * s

    def shade(self, share, by):
        self.c = self.c * (1 + (np.asarray(by, float) - 1) * np.broadcast_to(share, self.u.shape))[..., None]

    def finish(self, sky):
        """Lay the light of folds over the colours: bright where they turn to the sky, dark where they lie deep."""
        p = self.p + self.n * self.d[..., None]
        a, b = np.gradient(p, axis=1), np.gradient(p, axis=0)
        bump = unit(np.cross(a, b)) * self.part.side()
        flat = unit(np.cross(np.gradient(self.p, axis=1), np.gradient(self.p, axis=0))) * self.part.side()
        light = unit(np.array([-.25, .35, .9]))
        change = np.clip((bump - flat) @ light, -.6, .6) * soft(dot(flat, self.n), .2, .7)
        near = self.d
        for _ in range(4):
            near = (np.roll(near, 2, 0) + np.roll(near, -2, 0) + np.roll(near, 2, 1) + np.roll(near, -2, 1) + near) / 5
        hollow = np.clip((self.d - near) * 2.2, -.35, .25)
        shut = np.ones(self.u.shape) if sky is None else sky.seen(self.p.reshape(-1, 3), self.n.reshape(-1, 3)).reshape(self.u.shape)
        lit = (1 + .75 * change) * (1 + hollow) * (1 - .38 * self.part.deep * (1 - soft(shut, .05, .85))) * (1 + .10 * self.n[..., 2])
        lit = lit * (1 + .045 * noise(self.p, 1.1, 5) + .03 * noise(self.p, .35, 6))
        return np.clip(self.c * lit[..., None], 0, 255)


def assemble(parts, sheet, bones):
    """The three copies and the painted sheet of a figure."""
    where, used = shelves(parts, sheet)
    fine = {}
    for group in {p.group for p in parts}:
        ps, fs, n = [], [], 0
        for part in parts:
            if part.group == group and part.cuts[0]:
                p, _, _, _, f = part.grid(0)
                ps.append(p), fs.append(f + n)
                n += len(p)
        fine[group] = Sky(np.concatenate(ps), np.concatenate(fs))
    paint = np.full((sheet[1], sheet[0], 3), 60.)
    for part in parts:
        t = Texels(part)
        part.paint(t)
        x, y = where[part.name]
        done = t.finish(fine[part.group])
        paint[y:y + done.shape[0], x:x + done.shape[1]] = done
    levels = []
    for level in range(3):
        rows, n, faces = {k: [] for k in ('pos', 'normal', 'open', 'uv', 'extra', 'bones', 'weights')}, 0, []
        for part in parts:
            if not part.cuts[level]:
                continue
            p, normal, u, v, f = part.grid(level)
            used_, back = np.unique(f, return_inverse=True)
            p, normal, u, v, f = p[used_], normal[used_], u[used_], v[used_], back.reshape(-1, 3)
            shares = part.hold(p, u, v)
            table = np.zeros((len(p), bones))
            for bone, s in shares.items():
                table[:, bone] += s
            order = np.argsort(-table, axis=1, kind='stable')[:, :4]
            w = np.take_along_axis(table, order, 1)
            w[w < .02] = 0
            rows['bones'].append(np.where(w > 0, order, 0)), rows['weights'].append(w / w.sum(1, keepdims=True))
            rows['pos'].append(p), rows['normal'].append(normal)
            rows['open'].append(1 - part.deep * (1 - np.clip(fine[part.group].seen(p, normal) * 1.08, .12, 1)))
            rows['uv'].append(np.clip(part.lay(where[part.name], sheet)(u, v), 0, 1))
            rows['extra'].append(np.tile(np.array([[0, part.gloss, 0, 0]], 'u1'), (len(p), 1)))
            faces.append(f + n)
            n += len(p)
        levels.append({k: np.concatenate(v) for k, v in rows.items()} | {'tris': np.concatenate(faces)})
    return levels, paint, used
