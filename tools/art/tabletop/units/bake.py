"""Shapes, painted sheets and pack files for the wheeled units, on top of the Tank's kit (`tank/build.py`).

A vehicle is made three times: WHOLE has every bolt and bar and is only painted from; NEAR and FAR go into the pack. Each part of a
vehicle has a few flat charts, one for each side it is seen from. WHOLE is drawn into them, and every pixel takes the colour, shade,
relief and wear of the place it shows. NEAR and FAR lay the same charts over fewer faces.

Axes are the Tank's: x to the vehicle's left, y ahead, z up, 0 on top of the stone.
"""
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
sys.path.insert(0, str(ROOT / "tools/art/tabletop/tank"))
import build as tank  # noqa: E402
from build import AHEAD, CORNER, FAR, HOLD, NEAR, OUT, STONE, WHOLE, grid, turned  # noqa: E402,F401
from measure import camera  # noqa: E402

CELL, WAYS = 0.25, 32  # how finely, and along how many ways, a place's view of the sky is measured
FINE = 2  # each way, how many times finer the sheet is painted than stored
MATS = ("paint", "dark", "glass", "rubber", "steel", "lamp", "red", "hub", "tube", "wood", "cloth", "armour", "skin", "boot")
GLOSS = dict(glass=150, lamp=120, rubber=12, dark=5, steel=70, cloth=5, armour=5, skin=20, boot=25)


def git(commit, path):
    return subprocess.check_output(["git", "show", f"{commit}:{path}"], cwd=ROOT)


def raster(at, faces, w, h):
    """The nearest face in each pixel, and where in it: the Tank's `raster`, many faces of like size at a time."""
    p = at[faces]
    b, c = p[:, 1] - p[:, 0], p[:, 2] - p[:, 0]
    area = b[:, 0] * c[:, 1] - c[:, 0] * b[:, 1]
    low = np.maximum((p[:, :, :2].min(1) - 0.5).astype(int), 0)
    high = np.minimum((p[:, :, :2].max(1) + 1.5).astype(int), (w, h))
    span = (high - low).max(1)
    ok = (np.abs(area) > 1e-9) & (high > low).all(1)
    found = []
    least = 0
    for most in (4, 8, 16, 32, 64, 128, 256, 512, 1024, 2048):
        own = np.flatnonzero(ok & (span > least) & (span <= most))
        least = most
        for own in np.array_split(own, len(own) * most * most // 4_000_000 + 1) if len(own) else ():
            step = np.arange(most)
            x = low[own, 0][:, None, None] + step[None, None]
            y = low[own, 1][:, None, None] + step[None, :, None]
            dx, dy = x + 0.5 - p[own, 0, 0][:, None, None], y + 0.5 - p[own, 0, 1][:, None, None]
            bx, by, bz, cx, cy, cz = (q[own, k][:, None, None] for q in (b, c) for k in range(3))
            s, t = (dx * cy - cx * dy) / area[own][:, None, None], (bx * dy - dx * by) / area[own][:, None, None]
            hit = (s >= 0) & (t >= 0) & (s + t <= 1) & (x < high[own, 0][:, None, None]) & (y < high[own, 1][:, None, None])
            k, i, j = np.nonzero(hit)
            s, t = s[hit], t[hit]
            found.append(((y[k, i, 0] * w + x[k, 0, j]), p[own[k], 0, 2] + s * b[own[k], 2] + t * c[own[k], 2], own[k], s, t))
    deep, face, part = np.full(h * w, -1e9), np.full(h * w, -1), np.zeros((h * w, 2))
    if found:
        spot, z, own, s, t = (np.concatenate(a) for a in zip(*found))
        np.maximum.at(deep, spot, z)
        top = np.flatnonzero(z == deep[spot])
        face[spot[top]], part[spot[top]] = own[top], np.stack([s, t], -1)[top]
    return deep.reshape(h, w), face.reshape(h, w), part.reshape(h, w, 2)


class Body:
    """Faces with their place, direction, material, chart and bone. `uv` is NaN until `lay` finds a chart for the face. The faces of
    a wheel share a number in `ring`; -1 marks a face that must stay even if it hardly shows. `hold` is what each corner hangs on, four
    bones and their shares of 255; without one it hangs on the face's `bone` alone."""
    KEYS = ("p", "n", "mat", "chart", "bone", "uv", "ring", "hold")

    def __init__(self):
        self.rows = {k: [] for k in self.KEYS}

    def put(self, p, n, mat, chart="", bone=1, uv=None, ring=0, hold=None):
        c = len(p)
        bone = np.broadcast_to(bone, c)
        if hold is None:
            hold = np.zeros((c, 3, 8), "u1")
            hold[..., 0], hold[..., 4] = bone[:, None], 255
        full = dict(p=p, n=n, mat=np.broadcast_to(MATS.index(mat) if isinstance(mat, str) else mat, c),
                    chart=np.broadcast_to(np.asarray(chart, "U12"), c), bone=bone, hold=hold,
                    uv=np.full((c, 3, 2), np.nan) if uv is None else uv, ring=np.broadcast_to(ring, c))
        for k, v in full.items():
            self.rows[k].append(np.asarray(v))

    def get(self, k):
        return np.concatenate(self.rows[k])

    def solid(self, s, mat="paint", at=(0, 0, 0), turn=np.eye(3), chart=""):
        """A shape from the Tank's kit."""
        for p, n in zip(s.p, s.n):
            self.put(p @ np.asarray(turn).T + at, n @ np.asarray(turn).T, mat, chart)

    def mesh(self, v, f, mat="paint", crease=40, chart="", at=(0, 0, 0), turn=np.eye(3)):
        s = tank.Solid()
        s.mesh(v, f, np.zeros((len(v), 2)), crease)
        self.solid(s, mat, at, turn, chart)

    def box(self, size, at, fine, mat="paint", bevel=0.12, turn=np.eye(3), taper=(1, 1), chart=""):
        self.solid(tank.block(size, bevel, taper, fine=fine), mat, at, turn, chart)

    def round(self, rings, sides, at=(0, 0, 0), turn=np.eye(3), mat="paint", crease=40, chart="", start=0.0):
        """Rings of (radius, height) round an axis. An axis along x is `OUT`, one along y is `AHEAD`."""
        self.solid(tank.lathe(rings, sides, crease=crease, turn=start), mat, at, turn, chart)

    def loft(self, rows, mat="paint", crease=40, wrap=False, chart="", ends=(False, False)):
        """A skin over rows of places. `ends` closes the first and last row."""
        rows = np.asarray(rows, float)
        n = rows.shape[1]
        f, v = list(grid(len(rows), n, wrap)), list(rows.reshape(-1, 3))
        for end, row in zip(ends, (0, len(rows) - 1)):
            if end:
                a = [row * n + k for k in range(n)]
                f += [(a[0], a[k + 1], a[k]) if row == 0 else (a[0], a[k], a[k + 1]) for k in range(1, n - 1)]
        f, v = np.array(f), np.array(v)
        self.mesh(v, f, mat, crease, chart)

    def slab(self, outline, x0, x1, mat="paint", crease=30, chart="", caps=True):
        """An outline in (y, z), run from x0 to x1. It goes round so that its faces look outward either way."""
        o = np.asarray(outline, float)
        turn = np.sum(o[:, 0] * np.roll(o[:, 1], -1) - np.roll(o[:, 0], -1) * o[:, 1])
        o = o if turn > 0 else o[::-1]
        a, b = (np.column_stack([np.full(len(o), x), o]) for x in (min(x0, x1), max(x0, x1)))
        self.loft([a, b], mat, crease, True, chart)
        if caps:
            f = np.array(ears(o))
            self.mesh(b, f, mat, crease, chart)
            self.mesh(a, f[:, ::-1], mat, crease, chart)

    def take(self, other, at=(0, 0, 0), turn=np.eye(3), mirror=False, bone=None, ring=0):
        turn = np.asarray(turn, float)
        r = {k: other.get(k) for k in self.KEYS}
        p, n, uv, hold = r["p"] @ turn.T, r["n"] @ turn.T, r["uv"], r["hold"]
        if mirror:
            p, n, uv = (p * [-1, 1, 1])[:, ::-1], (n * [-1, 1, 1])[:, ::-1], uv[:, ::-1]
            hold = hold[:, ::-1]
        self.put(p + at, n, r["mat"], r["chart"], r["bone"] if bone is None else bone, uv, ring or r["ring"], hold if bone is None else None)

    def lay(self, charts):
        """Give each face without one the chart that looks at it most squarely, or the one it names."""
        p, n = self.get("p"), self.get("n")
        own, uv = self.get("chart").copy(), self.get("uv").copy()
        free = np.isnan(uv[:, 0, 0])
        flat = np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0])
        flat /= np.maximum(np.linalg.norm(flat, axis=1, keepdims=True), 1e-9)
        auto = [c for c in charts if c.auto]
        if auto:
            best = np.argmax([c.faces(flat) for c in auto], 0)
            names = np.array([c.name for c in auto], "U12")
            own[free & (own == "")] = names[best[free & (own == "")]]
        for c in charts:
            w = free & (own == c.name)
            if w.any():
                uv[w] = c.place(p[w])
        self.rows = {k: [self.get(k)] for k in self.KEYS}
        self.rows["chart"], self.rows["uv"] = [own], [uv]
        return self


def ears(o):
    """Triangles inside an outline that runs anticlockwise."""
    left, out = list(range(len(o))), []

    def area(a, b, c):
        return (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
    while len(left) > 3:
        for k in range(len(left)):
            a, b, c = left[k - 1], left[k], left[(k + 1) % len(left)]
            if area(o[a], o[b], o[c]) > 1e-9 and not any(
                    min(area(o[a], o[b], o[d]), area(o[b], o[c], o[d]), area(o[c], o[a], o[d])) > -1e-9 for d in left if d not in (a, b, c)):
                break
        out.append((left[k - 1], left[k], left[(k + 1) % len(left)]))
        left.pop(k)
    return out + [tuple(left)]


# ---------------------------------------------------------------- charts

class Flat:
    """A picture of one side: `u` runs right, `v` down, `w` toward the eye, `low` and `high` are its reach along u and v."""

    def __init__(self, name, u, v, w, low, high, scale, both=False, auto=True):
        self.name, self.auto, self.both, self.scale = name, auto, both, scale
        self.u, self.v, self.w = (np.asarray(a, float) for a in (u, v, w))
        self.low = np.asarray(low, float)
        self.size = tuple(np.ceil((np.asarray(high) - low) * scale).astype(int))

    def place(self, p):
        return np.stack([(p @ self.u - self.low[0]) * self.scale, (p @ self.v - self.low[1]) * self.scale], -1)

    def faces(self, n):
        d = n @ self.w
        return np.abs(d) if self.both else d

    def drawn(self, p, n):
        """The places on the picture, in stored pixels, of the faces that can show in it, and how near they are."""
        w = self.faces(n) > 0.03 if not self.both else n @ self.w > 0.03
        return np.flatnonzero(w), np.concatenate([self.place(p[w]), (p[w] @ self.w)[..., None]], -1)


class Tread:
    """One of `parts` like stretches of a tyre's tread, unrolled: round the wheel to the right, across it down."""
    auto = False

    def __init__(self, name, parts, half, size):
        self.name, self.parts, self.half, self.size = name, parts, half, size

    def place(self, p):
        a = np.arctan2(p[..., 2], p[..., 1]) / math.tau * self.parts
        first = a.mean(1, keepdims=True)
        a = a + np.round((a[:, :1] - a) / self.parts) * self.parts
        first = np.floor(a.mean(1, keepdims=True))
        return np.stack([np.clip(a - first, 0, 1) * self.size[0], (p[..., 0] / self.half + 1) / 2 * self.size[1]], -1)

    def drawn(self, p, n):
        a = np.arctan2(p[..., 2], p[..., 1]) / math.tau * self.parts
        a = a + np.round((a[:, :1] - a) / self.parts) * self.parts
        at = np.stack([a * self.size[0], (p[..., 0] / self.half + 1) / 2 * self.size[1], np.hypot(p[..., 1], p[..., 2])], -1)
        w = np.flatnonzero((at[..., 0].max(1) > 0) & (at[..., 0].min(1) < self.size[0]))
        return w, at[w]


class Patch:
    """Plain paint for small parts, laid on by the Tank's slanted projection."""
    auto = False

    def __init__(self, name, mat, size):
        self.name, self.mat, self.size = name, mat, size

    def place(self, p):
        q = p.reshape(-1, 3, 3)
        x, y, z = np.moveaxis(q, -1, 0)
        at = np.stack([x + 0.55 * z, y + 0.65 * z], -1) * 7
        mid = (at.max(1) + at.min(1)) / 2
        room = (np.array(self.size) - 4) / 2
        reach = (at.max(1) - at.min(1)) / 2
        at = (at - mid[:, None]) * np.minimum(1, room / np.maximum(reach, 1e-6)).min(1)[:, None, None]
        free = np.maximum(room - reach, 0)
        # Neighbouring faces keep close to one another, so that they can share their corners.
        return at + room + 2 + (np.sin(mid / 60) * free)[:, None]


def stack(charts, size, stone):
    """Find each chart a place on the sheet, tallest first, clear of the stone's corner. 3 pixels of bleed run round each."""
    taken = np.zeros((size[1], size[0]), bool)
    taken[:stone + 2, size[0] - stone - 2:] = True
    for c in sorted(charts, key=lambda c: (-c.size[1], -c.size[0], c.name)):
        w, h = c.size[0] + 6, c.size[1] + 6
        total = np.pad(np.cumsum(np.cumsum(taken, 0), 1), ((1, 0), (1, 0)))
        full = total[h:, w:] - total[:-h, w:] - total[h:, :-w] + total[:-h, :-w]
        spots = np.argwhere(full == 0)
        assert len(spots), f"no room for {c.name} {c.size}"
        y, x = spots[0]
        c.at = (x + 3, y + 3)
        taken[y:y + h, x:x + w] = True
    return taken.mean()


# ---------------------------------------------------------------- paint

def noise3(p, cell, seed=0):
    """Soft spots in space about `cell` units wide, from 0 to 1. The same place gives the same paint on every chart."""
    q = np.asarray(p, float) / cell + 100.0
    i = np.floor(q).astype(np.int64)
    f = q - i
    f = f * f * (3 - 2 * f)
    out = 0
    for k in range(8):
        d = np.array([k & 1, k >> 1 & 1, k >> 2])
        h = (i + d) @ np.array([73856093, 19349663, 83492791]) + seed * 2654435761
        h = (h ^ (h >> 13)) * 1274126177 & 0xFFFFFFFF
        h = ((h ^ (h >> 16)) & 0xFFFF) / 65535
        out = out + h * np.prod(np.where(d, f, 1 - f), -1)
    return out


def mix(c, d, k):
    return c + (np.asarray(d, float) - c) * np.clip(k, 0, 1)[..., None]


def soft(a, r):
    """The mean within `r` pixels, for the last two axes swapped first."""
    for axis in (0, 1):
        s = np.cumsum(np.pad(a, [(r + 1, r) if k == axis else (0, 0) for k in range(a.ndim)]), axis)
        n = a.shape[axis]
        a = np.take(s, np.arange(n) + 2 * r + 1, axis) - np.take(s, np.arange(n), axis)
    return a


KEPT = {}


def free(solid, at, way):
    """The Tank's `openness`, with the shape's own places worked out only once."""
    key = id(solid)
    if key not in KEPT:
        KEPT[key] = solid, tank.dots(solid, CELL * 0.8)
    real, tank.dots = tank.dots, lambda *_: KEPT[key][1]
    try:
        return tank.openness(solid, at, way, WAYS, CELL)
    finally:
        tank.dots = real


def draw(chart, body, colour, solid, base):
    """Paint one chart from the detailed shape. `body` is the part it belongs to, `solid` all that shades it."""
    w, h = chart.size[0] * FINE, chart.size[1] * FINE
    if isinstance(chart, Patch):
        X, Y = np.meshgrid(np.arange(w) / FINE / 7, np.arange(h) / FINE / 7)
        p = np.stack([X, Y, np.full(X.shape, 8.0)], -1)
        n = np.zeros(p.shape) + [0, 0, 1]
        return colour(np.full(X.shape, MATS.index(chart.mat)), p, n, np.zeros(X.shape), np.ones(X.shape), None), np.ones(X.shape, bool)
    p, n = body.get("p"), body.get("n")
    named = np.isin(body.get("chart"), ("", chart.name))
    flat = np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0])
    flat /= np.maximum(np.linalg.norm(flat, axis=1, keepdims=True), 1e-9)
    own, at = chart.drawn(p[named], flat[named])
    own = np.flatnonzero(named)[own]
    at = at * [FINE, FINE, 1]
    deep, face, part = raster(at.reshape(-1, 3), np.arange(len(at) * 3).reshape(-1, 3), w, h)
    hit = face >= 0
    s, t = part[hit].T
    k = own[face[hit]]
    share = np.stack([1 - s - t, s, t], -1)[..., None]
    place, way = (p[k] * share).sum(1), (n[k] * share).sum(1)
    way /= np.linalg.norm(way, axis=1, keepdims=True)
    # Wear on what stands proud, dirt in what lies deep.
    near = max(round(0.45 * getattr(chart, "scale", 9) * FINE), 2)
    level = np.where(hit, deep, 0)
    level = deep - soft(level, near) / np.maximum(soft(hit.astype(float), near), 1e-6)
    proud = np.clip(level[hit], -0.5, 0.5)
    turn, move = base
    light = free(solid, place @ turn.T + move, way @ turn.T)
    paint = np.zeros((h, w, 3))
    paint[hit] = colour(body.get("mat")[k], place, way, proud, light, (body.get("uv")[k] * share).sum(1))
    return paint, hit


def sheet(charts, size, stone, jobs):
    """`jobs` maps a chart's name to what `draw` needs."""
    out = np.full((size[1], size[0], 3), 90.0)
    out[: stone.shape[0], size[0] - stone.shape[1]:] = stone
    for c in charts:
        paint, hit = jobs[c.name]() if callable(jobs[c.name]) else draw(c, *jobs[c.name])
        paint, hit = np.pad(paint, ((3 * FINE,) * 2, (3 * FINE,) * 2, (0, 0))), np.pad(hit, 3 * FINE).astype(float)
        if isinstance(c, Tread):  # it runs on into itself
            paint[:, :3 * FINE], paint[:, -3 * FINE:] = paint[:, -6 * FINE:-3 * FINE], paint[:, 3 * FINE:6 * FINE]
            hit[:, :3 * FINE], hit[:, -3 * FINE:] = hit[:, -6 * FINE:-3 * FINE], hit[:, 3 * FINE:6 * FINE]
        shape = (paint.shape[0] // FINE, FINE, paint.shape[1] // FINE, FINE)
        full = hit.reshape(shape).sum((1, 3))
        small = paint.reshape(*shape, 3).sum((1, 3)) / np.maximum(full, 1)[..., None]
        known = full > 0
        # What no face covers takes its neighbour's colour, so that nothing bleeds in when the sheet is drawn small.
        assert known.any(), f"nothing shows in {c.name}"
        for _ in range(8):
            near = soft(known.astype(float), 1)
            fill = soft(small * known[..., None], 1) / np.maximum(near, 1e-6)[..., None]
            grow = ~known & (near > 0.5)
            small[grow] = fill[grow]
            known |= grow
        small[~known] = small[known].mean(0)
        x, y = c.at
        out[y - 3:y - 3 + small.shape[0], x - 3:x - 3 + small.shape[1]] = small
    return Image.fromarray(np.clip(out + 0.5, 0, 255).astype("u1"))


# ---------------------------------------------------------------- the pack

LID = -2  # the `ring` of such a face; any below 0 is kept though nothing shows of it at rest


def hidden(p, most=0.02):
    """Which faces show no more than `most` square units in any of 109 directions, from level with the table up to straight down.
    It is a sample: a face may show a little more from a direction in between. Each face is tried at ten places."""
    solid = tank.dots(p, 0.16)
    share = np.array([(a, b, 3 - a - b) for a in range(4) for b in range(4 - a)]) * 0.27 + 0.0633
    spots = np.einsum("kc,fcx->fkx", share, p).reshape(-1, 3)
    flat = np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0]) / 2
    out = np.zeros(len(p))
    for lean in (0, 10, 22, 36, 52, 70, 90):
        for turn in range(0, 360, 20 if lean < 90 else 360):
            right, up, to = camera(turn + lean, lean)
            view = np.stack([right, up], -1)
            g, h = (np.floor((q @ view + 40) / 0.2).astype(int) for q in (solid, spots))
            top = np.full(400 * 400, -1e9)
            np.maximum.at(top, g[:, 0] * 400 + g[:, 1], solid @ to)
            free = top[h[:, 0] * 400 + h[:, 1]] < spots @ to + 0.15
            out = np.maximum(out, np.abs(flat @ to) * free.reshape(len(p), -1).mean(1))
    # A sliver that shows most of itself stays, however small: without it a roof has slits.
    return out <= np.minimum(most, np.linalg.norm(flat, axis=1) * 0.2)


def level(k, body, charts, size, trim):
    """One copy: the stone, then the vehicle, whatever is alike shared."""
    p, n, uv, held, mat, ring = (body.get(q) for q in ("p", "n", "uv", "hold", "mat", "ring"))
    at = {c.name: c.at for c in charts}
    uv = uv + np.array([at[c] for c in body.get("chart")])[:, None]
    p = p + [0, 0, STONE]
    base, order = tank.stone(k)
    ground = base["p"][order[:, ::-1]].astype(float)
    solid = np.concatenate([p, ground])
    shade = tank.openness(solid, p.reshape(-1, 3), n.reshape(-1, 3)).reshape(-1, 3)
    # What moves away on the road, such as a ramp, leaves no shadow of its own painted on the stone.
    under = tank.openness(np.concatenate([p[ring >= 0], ground]), base["p"].astype(float), base["n"][:, :3] / 127.0)
    # What rolls takes one shade all the way round, or it would carry the mudguard's shadow along.
    turns = np.repeat(ring, 3)
    flat = shade.reshape(-1).copy()
    for g in np.unique(turns[turns > 0]):
        w = np.flatnonzero(turns == g)
        q = p.reshape(-1, 3)[w]
        mid = (q[:, 1:].min(0) + q[:, 1:].max(0)) / 2
        key = np.round(np.column_stack([q[:, 0], np.hypot(*(q[:, 1:] - mid).T)]) * 3)
        _, same = np.unique(key, axis=0, return_inverse=True)
        same = same.reshape(-1)
        flat[w] = (np.bincount(same, flat[w]) / np.bincount(same))[same] * 0.6 + 0.4 * 0.75
    shade = flat.reshape(-1, 3)
    # What faces the ground only while the piece stands keeps the light it has when it is shut.
    shade[ring == LID] = 0.85
    # A face keeps some light under its brim.
    shade[mat == MATS.index("skin")] = np.maximum(shade[mat == MATS.index("skin")], 0.75)
    if trim:
        keep = ~hidden(p) | (ring != 0)
        p, n, uv, held, mat, shade = p[keep], n[keep], uv[keep], held[keep], mat[keep], shade[keep]
    base["n"][:, 3] = np.round(np.clip(under, 0, 1) * 127)
    base["uv"] = np.round((base["uv"] / 65535 * tank.SHEET + [size[0] - 768, 0]) / size * 65535)
    c = np.zeros(len(p) * 3, CORNER)
    c["p"] = np.round(p.reshape(-1, 3), 3)
    c["n"][:, :3] = np.round(n.reshape(-1, 3) * 31) * 4
    c["n"][:, 3] = np.round(np.clip(shade.reshape(-1), 0.3, 1) * 21) * 6
    c["uv"] = np.round(np.round(uv.reshape(-1, 2) * 4) / 4 / size * 65535)
    c["x"][:, 1] = np.repeat(np.array([GLOSS.get(m, 45) for m in MATS])[mat], 3)
    hold = np.zeros(len(c), HOLD)
    hold["b"], hold["s"] = held.reshape(-1, 8)[:, :4], held.reshape(-1, 8)[:, 4:]
    raw = np.concatenate([c.view("u1").reshape(-1, 24), hold.view("u1").reshape(-1, 8)], 1)
    _, first, back = np.unique(raw, axis=0, return_index=True, return_inverse=True)
    rank = np.argsort(np.argsort(first, kind="stable"), kind="stable")
    first = np.sort(first)
    tris = rank[back.reshape(-1)].reshape(-1, 3)[:, ::-1]
    tris = tris[(tris[:, 0] != tris[:, 1]) & (tris[:, 1] != tris[:, 2]) & (tris[:, 0] != tris[:, 2])] + len(base)
    ground = np.zeros(len(base), HOLD)
    ground["s"][:, 0] = 255
    corners = np.concatenate([base, c[first]])
    assert len(corners) < 65536
    return corners, np.concatenate([order, tris]).astype("<u2"), np.concatenate([ground, hold[first]])


def pack(name, copies, picture, poses, manifest, size, quality):
    """The files of a pack, from its copies as `level` gives them. `manifest` is the old one, whose clips and base it keeps."""
    corners, order, holds, levels = [], [], [], []
    for v, i, h in copies:
        levels.append({"corners": [sum(map(len, corners)), len(v)], "indices": [sum(a.size for a in order), int(i.size)]})
        corners.append(v)
        order.append(i)
        holds.append(h)
    p = np.concatenate(corners)["p"]
    paint = BytesIO()
    picture.save(paint, "WEBP", quality=quality, method=6)
    files = {"mesh.i": b"".join(a.tobytes() for a in order), "mesh.v": b"".join(a.tobytes() for a in corners),
             "paint.webp": paint.getvalue(), "poses.f32": poses.astype("<f4").tobytes(), "skin.v": b"".join(a.tobytes() for a in holds)}
    manifest = {**manifest, "paint": {"quality": quality, "size": list(size)},
                "models": {name: {"high": round(float(p[:, 2].max()), 3), "levels": levels, "radius": round(float(np.hypot(p[:, 0], p[:, 1]).max()), 3)}},
                "sha256": {k: hashlib.sha256(b).hexdigest() for k, b in files.items()}}
    files["manifest.json"] = (json.dumps(manifest, sort_keys=True) + "\n").encode()
    print(name, "triangles", [a["indices"][1] // 3 for a in levels], "corners", [a["corners"][1] for a in levels],
          "bytes", sum(map(len, files.values())), {k: len(b) for k, b in files.items()})
    return files


def write(files, home, check):
    if check:
        wrong = [k for k, b in files.items() if (home / k).read_bytes() != b]
        raise SystemExit(f"These differ from the pack: {', '.join(wrong)}" if wrong else 0)
    home.mkdir(parents=True, exist_ok=True)
    for k, b in files.items():
        (home / k).write_bytes(b)


# ---------------------------------------------------------------- a wheel

def tyre(fine, r, half, hub, lugs=16, far=16):
    """A wheel round x, its outer face toward +x. `hub` lists (radius, how far out) from the rim's edge to the middle. The far copy
    has `far` sides, its hub half as many."""
    b = Body()
    turn = OUT
    if fine == WHOLE:
        n = 96
        side = [(0.8 * r, -half * 0.9), (0.93 * r, -half), (0.955 * r, -half * 0.9), (0.955 * r, half * 0.9), (0.93 * r, half),
                (0.8 * r, half * 1.05), (0.74 * r, half * 1.06), (0.72 * r, half * 1.0), (0.62 * r, half * 0.98), (0.585 * r, half * 0.9)]
        b.round(side, n, turn=turn, mat="rubber")
        for k in range(lugs):
            for s in (-1, 1):
                a = (k + (0.25 if s > 0 else 0.75)) * math.tau / lugs
                # A slanted bar from the middle of the tread, over the shoulder and a little way down the wall.
                rows = []
                for x, high, wide, lead in ((0.04, 1.0, 0.16, 0.12), (0.55, 1.0, 0.19, 0.03), (0.92, 0.985, 0.2, -0.05), (1.07, 0.93, 0.19, -0.06),
                                            (1.09, 0.83, 0.12, -0.06)):
                    w, t = wide * math.tau / lugs * 1.25, a + lead * math.tau / lugs * 2
                    low = 0.9 if x < 1 else high - 0.02
                    rows.append([[s * half * (x if h > low else x - 0.1 * (x > 1)), r * h * math.cos(q), r * h * math.sin(q)]
                                 for h, q in ((low, t - w), (high, t - w * 0.8), (high, t + w * 0.8), (low, t + w))])
                rows = np.array(rows)
                b.loft(rows if s < 0 else rows[:, ::-1], "rubber", 30, ends=(True, True))
        b.round([(0.62 * r, half * 0.93)] + hub, 48, turn=turn, mat="hub", crease=35)
    else:
        # The tread's two edges step in and out in turn, which draws its bars without a face of their own.
        n = 2 * lugs if fine else far
        a = np.arange(n) * math.tau / n
        near = np.where(np.arange(n) % 2, 0.905, 1.0) if fine else np.full(n, 0.985)
        rows = [(np.roll(near, 1), -half * 0.95), (near, half * 0.93), (np.full(n, 0.8), half * 1.05)]
        ring = [np.column_stack([np.full(n, x), r * k * np.cos(a), r * k * np.sin(a)]) for k, x in rows]
        b.loft([ring[1], ring[0]], "rubber", 50, True, "tread")
        b.loft([ring[2], ring[1]], "rubber", 80, True, "disc")
        back = ring[0][::2]
        b.mesh(back, [(0, k + 1, k) for k in range(1, len(back) - 1)], "dark", 30, "disc")
        m = 8 if fine else far // 2
        # From the wall to the rim the ring has half as many corners.
        rim, step = ring[2], n // m
        c = np.arange(m) * math.tau / m
        inner = np.column_stack([np.full(m, half * 0.98), 0.6 * r * np.cos(c), 0.6 * r * np.sin(c)])
        f = []
        for k in range(m):
            f += [(k * step + j, k * step + j + 1 if k * step + j + 1 < n else 0, n + k) for j in range(step)]
            f.append((((k + 1) * step) % n, n + (k + 1) % m, n + k))
        b.mesh(np.concatenate([rim, inner]), np.array(f), "rubber", 60, "disc")
        rings = [(0.6 * r, half * 0.98)] + ([hub[k] for k in (1, 2, 3, 5, 6)] if fine else [hub[1], hub[3], hub[-1]])
        b.round(rings, m, turn=turn, mat="hub", crease=50 if fine else 80, chart="disc")
    return b
