#!/usr/bin/env python3
"""Shapes, shade and paint marks that the 3D map's vehicle builders share. It began as the first Tank's builder; that pack's own
is now `../units/tank.py`.

`kept/` holds the stone's mesh and picture. That is art, under LICENSE-ART like the packs. Needs NumPy and Pillow.

Map units: x to the vehicle's left, y ahead, z up. These axes are left-handed. Faces are written so that the usual cross product
points outward, and each builder turns them round for the game. Heights count from the top of the stone.
"""
import math
from pathlib import Path

import numpy as np

from measure import camera, raster

HERE = Path(__file__).resolve().parent
KEPT = HERE / "kept"
STONE = 2.772
SHEET = (768, 512)
CORNER = np.dtype([("p", "<f4", 3), ("n", "i1", 4), ("uv", "<u2", 2), ("x", "u1", 4)])
HOLD = np.dtype([("b", "u1", 4), ("s", "u1", 4)])

# How finely a part is built. The map draws FAR and NEAR.
# WHOLE has every bolt: painted shadows are taken from it, and it is not in a pack.
FAR, NEAR, WHOLE = 0, 1, 2

PLAIN = (516, 260, 248, 248)


# ---------------------------------------------------------------- shapes

class Solid:
    """Faces, each corner with its place, its place on the sheet and its direction."""

    def __init__(self):
        self.p, self.uv, self.n, self.gloss = [], [], [], []

    def add(self, p, uv, n, gloss=45):
        self.p.append(np.asarray(p, float))
        self.uv.append(np.asarray(uv, float))
        self.n.append(np.asarray(n, float))
        self.gloss.append(np.full(len(p), gloss))

    def mesh(self, v, f, uv, crease=45, gloss=45):
        """Triangles over shared places. Neighbours that turn by less than `crease` degrees shade as one surface."""
        v, f = np.asarray(v, float), np.asarray(f, int)
        p = v[f]
        flat = np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0])
        size = np.linalg.norm(flat, axis=1)
        keep = size > 1e-7
        p, flat, size, f = p[keep], flat[keep], size[keep], f[keep]
        uv = np.asarray(uv, float)
        uv = (uv[f] if uv.ndim == 2 else uv[keep])
        unit = flat / size[:, None]
        _, at = np.unique(np.round(p.reshape(-1, 3), 4), axis=0, return_inverse=True)
        at = at.reshape(-1)
        n = np.zeros((len(at), 3))
        order = np.argsort(at, kind="stable")
        ends = np.flatnonzero(np.diff(at[order])) + 1
        for group in np.split(order, ends):
            own = group // 3
            close = unit[own] @ unit[own].T > math.cos(math.radians(crease))
            n[group] = close @ flat[own]
        n /= np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-9)
        self.add(p, uv, n.reshape(-1, 3, 3), gloss)

    def take(self, other, turn=np.eye(3), at=(0, 0, 0), mirror=False):
        turn = np.asarray(turn, float)
        for p, uv, n, g in zip(other.p, other.uv, other.n, other.gloss):
            p, n = p @ turn.T + at, n @ turn.T
            if mirror:
                p, n = p * [-1, 1, 1], n * [-1, 1, 1]
                p, uv, n = p[:, ::-1], uv[:, ::-1], n[:, ::-1]
            self.add(p, uv, n, g[0])

    def all(self):
        return (np.concatenate(self.p), np.concatenate(self.uv), np.concatenate(self.n), np.concatenate(self.gloss))


def grid(rows, cols, wrap=False):
    """Two triangles for each cell of a grid of places, row by row."""
    out = []
    for r in range(rows - 1):
        for c in range(cols if wrap else cols - 1):
            d = (c + 1) % cols
            a, b, e, g = r * cols + c, r * cols + d, (r + 1) * cols + c, (r + 1) * cols + d
            out += [(a, b, g), (a, g, e)]
    return np.array(out)


def patch(p, box=PLAIN, scale=7.5, shift=0):
    """A place on a plain patch of paint. The three axes slide past each other, so no side is squeezed to a line."""
    x, y, z = np.moveaxis(np.asarray(p, float), -1, 0)
    a, b = x + 0.55 * z, y + 0.65 * z
    a, b = a - a.mean(), b - b.mean()
    reach = max(np.abs(a).max() * 2 / (box[2] - 6), np.abs(b).max() * 2 / (box[3] - 6), 1e-9)
    scale = min(scale, 1 / reach)
    a, b = a * scale, b * scale
    # Each part shows another piece of the patch.
    free = [(box[2] - 6) / 2 - np.abs(a).max(), (box[3] - 6) / 2 - np.abs(b).max()]
    a = a + math.sin(shift * 2.4) * free[0]
    b = b + math.cos(shift * 3.7) * free[1]
    return np.stack([box[0] + box[2] / 2 + a, box[1] + box[3] / 2 + b], -1)


def block(size, bevel=0.15, taper=(1, 1), box=PLAIN, shift=0, gloss=45, fine=WHOLE):
    """A box with worn edges, its middle at 0. `taper` narrows x and y toward its foot, which nobody sees and is left open.
    The copies the map draws have hard edges."""
    s, half = Solid(), np.asarray(size, float) / 2
    bevel = min(bevel, half.min() * 0.8) if fine == WHOLE else 0
    signs = [np.array([a, b, c]) for a in (-1, 1) for b in (-1, 1) for c in (-1, 1)]

    def corner(axis, sign):
        at = sign * (half - bevel)
        at[axis] = sign[axis] * half[axis]
        low = 1 - (at[2] / half[2] + 1) / 2
        return at * [1 + (taper[0] - 1) * low, 1 + (taper[1] - 1) * low, 1]

    faces = []
    for axis in range(3):
        for side in (-1, 1) if axis < 2 else (1,):
            u, w = (axis + 1) % 3, (axis + 2) % 3
            ring = []
            for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
                sign = np.zeros(3)
                sign[axis], sign[u], sign[w] = side, a, b
                ring.append((axis, sign))
            faces.append(ring if side > 0 else ring[::-1])
    for axis in range(3 if fine == WHOLE else 0):
        u, w = (axis + 1) % 3, (axis + 2) % 3
        for a in (-1, 1):
            for b in (-1, 1):
                if -1 in ([a] if u == 2 else [b] if w == 2 else []):
                    continue
                ends = []
                for e in (-1, 1):
                    sign = np.zeros(3)
                    sign[axis], sign[u], sign[w] = e, a, b
                    ends.append(sign)
                faces.append([(u, ends[0]), (w, ends[0]), (w, ends[1]), (u, ends[1])])
    for sign in signs if fine == WHOLE else ():
        if sign[2] < 0:
            continue
        faces.append([(k, sign.astype(float)) for k in range(3)])
    p, n = [], []
    for ring in faces:
        at = [corner(k, sign.copy()) for k, sign in ring]
        out = [np.eye(3)[k] * sign[k] for k, sign in ring]
        for t in range(1, len(ring) - 1):
            q = np.array([at[0], at[t], at[t + 1]])
            m = np.array([out[0], out[t], out[t + 1]])
            if np.cross(q[1] - q[0], q[2] - q[0]) @ m.sum(0) < 0:
                q, m = q[::-1], m[::-1]
            p.append(q)
            n.append(m)
    p = np.array(p)
    s.add(p, patch(p, box, shift=shift), np.array(n), gloss)
    return s


def lathe(rings, sides, uv=None, box=PLAIN, crease=40, shift=0, gloss=45, turn=0.0, start=0.0, sweep=math.tau):
    """Rings of (radius, height) round the z axis, foot first. `uv(p)` places it on the sheet."""
    whole = sweep >= math.tau - 1e-6
    count = sides if whole else sides + 1
    a = turn + start + np.arange(count) * sweep / sides
    v = np.array([[r * math.cos(t), r * math.sin(t), h] for r, h in rings for t in a])
    s = Solid()
    s.mesh(v, grid(len(rings), count, whole), patch(v, box, shift=shift) if uv is None else uv(v), crease, gloss)
    return s


def turned(axis, degrees):
    c, s = math.cos(math.radians(degrees)), math.sin(math.radians(degrees))
    a, b = (axis + 1) % 3, (axis + 2) % 3
    m = np.eye(3)
    m[a, a], m[a, b], m[b, a], m[b, b] = c, -s, s, c
    return m


def firing(t):
    """Shares of a vehicle's aiming turn, recoil stroke and suspension travel in a one-second strike."""
    def between(start, end):
        u = min(1, max(0, (t - start) / (end - start)))
        return u * u * (3 - 2 * u)
    aim = between(0, .13) - between(.13, .31)
    # Leave the two samples around .35 on target, even with 32 rows. The barrel
    # stops against the buffer first. The heavier hull follows, then rebounds.
    recoil = between(.366, .412) - between(.47, .96)
    spring = between(.366, .48) - 1.24 * between(.48, .71) + .24 * between(.71, .98)
    return aim, recoil, spring


OUT = np.array([[0, 0, 1], [1, 0, 0], [0, 1, 0]], float)  # a lathe's axis to the vehicle's left
AHEAD = np.array([[0, 1, 0], [0, 0, 1], [1, 0, 0]], float)  # and ahead


# ---------------------------------------------------------------- small shapes, and what is seen of one


def disc(box, r, shift=0):
    """Where the face of a wheel lies on its round picture; the tyre takes the picture's outer ring."""
    def at(v):
        far = np.hypot(v[:, 0], v[:, 1])
        k = np.minimum(far / r, 1) * (box[2] / 2 - 1.5) / np.maximum(far, 1e-6)
        c, s = math.cos(shift), math.sin(shift)
        a, b = v[:, 0] * c - v[:, 1] * s, v[:, 0] * s + v[:, 1] * c
        return np.stack([box[0] + box[2] / 2 + a * k, box[1] + box[3] / 2 + b * k], -1)
    return at


def ring(r, thick, sides):
    """A lifting eye, standing in the x-z plane."""
    v = [[(r + thick * math.cos(b)) * math.cos(a), thick * math.sin(b), (r + thick * math.cos(b)) * math.sin(a)]
         for a in np.arange(sides) * math.tau / sides for b in np.arange(3) * math.tau / 3]
    f = []
    for i in range(sides):
        for k in range(3):
            a, b = i * 3 + k, i * 3 + (k + 1) % 3
            c, d = (i + 1) % sides * 3 + k, (i + 1) % sides * 3 + (k + 1) % 3
            f += [(a, b, d), (a, d, c)]
    s = Solid()
    f = np.array(f)
    v = np.array(v)
    s.mesh(v, f[:, ::-1] if winding(v, f) < 0 else f, patch(v), 130)
    return s


def winding(v, f):
    p = v[f]
    return np.einsum("ij,ij->i", p[:, 0], np.cross(p[:, 1], p[:, 2])).sum()


def seen(p):
    """Which faces show in 109 sampled directions, from level with the table up to straight down, all the way round. A face goes
    if it covers at most 2 pixels in each of them, drawn at 10 pixels to a map unit, at rest and with parallel lines.
    That is a sample, not a limit for every view: the 3D map goes to 4.8x, 9.6 device pixels a unit on a sharp screen, and its
    perspective draws what is nearer still larger. The learnings entry on this Tank says what the rule was measured to cost.
    The shadow comes from the far copy, so a face left out does nothing there."""
    out = np.zeros(len(p), int)
    order = np.arange(p.size // 3).reshape(-1, 3)
    for lean in (0, 10, 22, 36, 52, 70, 90):
        for turn in range(0, 360, 20 if lean < 90 else 360):
            right, up, to = camera(turn + lean, lean)
            at = np.stack([p @ right * 10 + 240, 260 - p @ up * 10, p @ to], -1).reshape(-1, 3)
            face = raster(at, order, 480, 480, False)[1]
            out = np.maximum(out, np.bincount(face[face >= 0], minlength=len(p)))
    return out > 2


# ---------------------------------------------------------------- light and paint

def dots(tris, apart):
    """Places all over the faces, no farther than `apart` from the next."""
    long = np.stack([np.linalg.norm(tris[:, (k + 1) % 3] - tris[:, k], axis=1) for k in range(3)], 1)
    # The shortest side goes last, so a sliver takes few.
    first = (long.argmin(1) + 2) % 3
    row = np.arange(len(tris))
    a, b, c = (tris[row, (first + k) % 3] for k in range(3))
    n = np.ceil(np.maximum(np.linalg.norm(b - a, axis=1), np.linalg.norm(c - a, axis=1)) / apart).astype(int) + 1
    m = np.ceil(np.linalg.norm(c - b, axis=1) / apart).astype(int) + 1
    out = []
    for i, j in np.unique(np.stack([n, m], 1), axis=0):
        own = (n == i) & (m == j)
        u, v = (g.ravel() for g in np.meshgrid(np.linspace(0, 1, i + 1), np.linspace(0, 1, j + 1)))
        side, end = (b - a)[own][:, None], (c - b)[own][:, None]
        out.append((a[own][:, None] + u[:, None] * side + (u * v)[:, None] * end).reshape(-1, 3))
    # Small parts are crowded with places: one is enough in each speck of space.
    speck = apart / 2
    at = np.round(np.concatenate(out) / speck).astype(np.int64) + 2048
    at = np.unique(at[:, 0] << 24 | at[:, 1] << 12 | at[:, 2])
    return (np.stack([at >> 24, at >> 12 & 4095, at & 4095], -1) - 2048) * speck


def sky_views(tris, ways, cell=0.2):
    """Where the model blocks the light from each direction. Every armour plate sees the same model."""
    solid = dots(tris, cell * 0.8)
    k = np.arange(ways) + 0.5
    z = 1 - k / ways
    a = k * math.pi * (3 - math.sqrt(5))
    r = np.sqrt(1 - z * z)
    for w in np.stack([r * np.cos(a), r * np.sin(a), z], -1):
        x = np.cross(w, [0.3, 0.8, 0.52])
        x /= np.linalg.norm(x)
        flat = np.stack([x, np.cross(w, x)], -1)
        g = solid @ flat
        low = g.min(0) - 1
        g = ((g - low) / cell).astype(int)
        size = g.max(0) + 2
        top = np.full(size[0] * size[1], -1e9)
        np.maximum.at(top, g[:, 0] * size[1] + g[:, 1], solid @ w)
        yield w, flat, low, cell, size, top


def openness(tris, at, out, ways=64, cell=0.2):
    """How much of the sky over each place is free, seen along `ways` directions: 1 for all of it."""
    return light(sky_views(tris, ways, cell), at, out)


def light(views, at, out):
    here = at + out * 0.22
    free, whole = np.zeros(len(at)), np.zeros(len(at))
    for w, flat, low, cell, size, top in views:
        c = np.floor((here @ flat - low) / cell).astype(int)
        ok = ((c >= 0) & (c < size)).all(1)
        seen = np.ones(len(at))
        seen[ok] = top[c[ok, 0] * size[1] + c[ok, 1]] < here[ok] @ w + 0.12
        face = np.maximum(out @ w, 0)
        free += face * seen
        whole += face
    # What looks down sees no sky: it takes the light that comes in low.
    return np.where(whole > 1, free / np.maximum(whole, 1e-6), 0.35)


def noise(shape, cell, rng):
    """Soft spots of about `cell` pixels, from 0 to 1."""
    h, w = shape
    g = rng.random((int(h / cell) + 3, int(w / cell) + 3))
    y, x = np.arange(h) / cell, np.arange(w) / cell
    i, j = y.astype(int), x.astype(int)
    fy, fx = (y - i)[:, None], (x - j)[None]
    fy, fx = fy * fy * (3 - 2 * fy), fx * fx * (3 - 2 * fx)
    a = g[i][:, j] * (1 - fx) + g[i][:, j + 1] * fx
    b = g[i + 1][:, j] * (1 - fx) + g[i + 1][:, j + 1] * fx
    return a * (1 - fy) + b * fy


PALE = np.array([168, 154, 110.])
DEEP = np.array([68, 60, 40.])


def mix(c, d, k):
    return c + (np.asarray(d, float) - c) * np.clip(k, 0, 1)[..., None]


def line(d, half, soft=0.8):
    """1 on a line, 0 off it, for a distance in pixels."""
    return np.clip((half + soft - np.abs(d)) / soft, 0, 1)


def seam(c, d, half=0.5, deep=0.75, lit=0.3):
    """A joint: dark, with a worn edge beside it. Kept faint, as on the painting."""
    c = mix(c, DEEP * 0.55, line(d, half) * deep)
    return mix(c, PALE, line(d - half - 1.3, 0.3) * lit)


def rect(x, y, cx, cy, w, h):
    """How far inside (below 0) or outside a rectangle a pixel lies."""
    return np.maximum(np.abs(x - cx) - w / 2, np.abs(y - cy) - h / 2)


# ---------------------------------------------------------------- the stone

def stone(k):
    v = np.frombuffer((KEPT / f"stone{k}.v").read_bytes(), CORNER).copy()
    return v, np.frombuffer((KEPT / f"stone{k}.i").read_bytes(), "<u2").reshape(-1, 3)


if __name__ == "__main__":
    main()
