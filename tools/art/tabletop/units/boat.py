#!/usr/bin/env python3
"""Build the 3D map's transport boat, which every land unit becomes on the water: `assets/tabletop/unit-ship/`.

    python3 tools/art/tabletop/units/boat.py           write the pack
    python3 tools/art/tabletop/units/boat.py --check   build it aside twice and compare it with the one checked in

A clinker boat after app/src/assets/units/transport-hull-256.png: overlapping strakes, ribs, stem and sternpost, a bench aft, boards
and a coiled rope forward, two shipped oars, and covered bundles, which say that it carries things in any century. Every shape and
colour is a number in this file. The stone, its picture, the bones and the poses are read from the pack at commit `FROM` in Git.
Needs NumPy 1.26 and Pillow 10.2. x across, y to the bow, z up: left-handed, so `Shape.level` turns the faces round at the end.
"""
import io
import json
import math
import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np
from PIL import Image

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parent), str(HERE.parent / "tank")]
sys.dont_write_bytecode = True
from build import noise, openness  # noqa: E402
from pack import pack  # noqa: E402

ROOT = HERE.parents[3]
PACK = "assets/tabletop/unit-ship"
FROM = "7450f6e19"
STONE = 2.772
SIZE = (768, 512)
# Pictures on the sheet: left, top, width, height. The stone's is 512..768 by 0..256.
HULL, INNER = (3, 3, 504, 150), (3, 159, 504, 92)
FLOOR, DECK = (3, 257, 246, 100), (255, 257, 252, 100)
TIMBER, ASH = (3, 363, 246, 146), (255, 363, 252, 36)
ROPE, TRANSOM, CANVAS = (255, 405, 252, 28), (255, 439, 252, 70), (513, 261, 252, 248)
STRAKES = 6
RIBS = np.linspace(.13, .8, 10)


def shipped(name):
    return subprocess.check_output(["git", "show", f"{FROM}:{PACK}/{name}"], cwd=ROOT)


# ---------------------------------------------------------------- the lines of the hull: u from stern to bow, s from keel to sheer
def beam(u):
    u = np.asarray(u, float)
    return .42 + 8.45 * np.where(u < .46, 1 - .46 * np.abs((.46 - u) / .46) ** 2.1, 1 - np.abs((u - .46) / .54) ** 2.5)


def sheer(u):
    u = np.asarray(u, float)
    return 9.2 + np.where(u < .42, 3.4 * np.abs((.42 - u) / .42) ** 1.9, 5.8 * np.abs((u - .42) / .58) ** 2.1)


def keel(u):
    return 3.15 + 1.5 * np.maximum((np.asarray(u, float) - .8) / .2, 0) ** 2


def skin(u, s, out=0.):
    """A point of one side of the hull, `out` units outside it."""
    u, s = np.broadcast_arrays(np.asarray(u, float), np.asarray(s, float))

    def at(u, s):
        fine = np.clip(np.abs(u - .44) / .56, 0, 1) ** 1.7  # how sharp the section is here
        a = s * math.pi / 2
        x = (.93 * np.sin(a) + .07 * s) * (1 - fine) + s ** 1.12 * fine
        z = (1 - np.cos(a)) * (1 - fine) + s * fine
        bow = 14.6 + 6.3 * np.sin(np.clip(s, 0, 1.2) * math.pi / 2) ** .9
        stern = -16.4 - 1.9 * s
        return np.stack([.42 + (beam(u) - .42) * x, stern + (bow - stern) * u, keel(u) + (sheer(u) - keel(u)) * z], -1)

    p = at(u, s)
    if np.any(out):
        e = 1e-3
        n = np.cross(at(u + e, s) - at(u - e, s), at(u, s + e) - at(u, np.maximum(s - e, 0)))
        n /= np.linalg.norm(n, axis=-1, keepdims=True)
        n *= np.sign(n[..., :1] + 1e-9)
        p = p + n * np.asarray(out)[..., None]
    return p


def inside(u, z, gap=.75):
    """Half the room between the planks at a height."""
    s = np.linspace(0, 1, 60)
    p = skin(u, s, -gap)
    return max(float(np.interp(z, p[:, 2], p[:, 0])), .15)


def along(y, s=.8):
    u = np.linspace(0, 1, 200)
    return float(np.interp(y, skin(u, s)[:, 1], u))


# ---------------------------------------------------------------- shapes
class Shape:
    def __init__(self):
        self.p, self.n, self.uv, self.t, self.gloss, self.count = [], [], [], [], [], 0

    def grid(self, p, uv, box, out, wrap=False, gloss=40):
        """Rows and columns of points, smooth in itself. `out` is a place inside it, or a direction, that says which side is out."""
        p, uv = np.asarray(p, float), np.asarray(uv, float)
        r, c = p.shape[:2]
        a = np.arange(r * c).reshape(r, c)
        q = np.stack([a[:-1, :-1], a[:-1, 1:], a[1:, 1:], a[1:, :-1]], -1).reshape(-1, 4)
        t = np.concatenate([q[:, [0, 1, 2]], q[:, [0, 2, 3]]])
        p, uv = p.reshape(-1, 3), uv.reshape(-1, 2)
        n = np.cross(p[t[:, 1]] - p[t[:, 0]], p[t[:, 2]] - p[t[:, 0]])
        t, n = t[np.linalg.norm(n, axis=1) > 1e-5], n[np.linalg.norm(n, axis=1) > 1e-5]
        kind, v = out
        way = p[t].mean(1) - v if kind == "from" else np.asarray(v, float)
        if (n * way).sum() < 0:
            t, n = t[:, ::-1], -n
        each = np.zeros_like(p)
        for k in range(3):
            np.add.at(each, t[:, k], n)
        if wrap:
            e = each.reshape(r, c, 3)
            e[:, 0] = e[:, -1] = e[:, 0] + e[:, -1]
        for row in (0, r - 1):  # a pole
            m = a[row]
            if np.ptp(p[m], axis=0).max() < 1e-6:
                each[m] = each[m].sum(0)
        each /= np.maximum(np.linalg.norm(each, axis=1, keepdims=True), 1e-9)
        x, y, w, h = box
        self.p.append(p), self.n.append(each)
        self.uv.append((np.array([x, y]) + .5 + np.clip(uv, 0, 1) * [w - 1, h - 1]) / SIZE)
        self.t.append(t + self.count), self.gloss.append(np.full(len(p), gloss))
        self.count += len(p)

    def side(self, p, uv, box, out, **more):
        """The same on both sides of the boat."""
        for x in (1, -1):
            self.grid(np.asarray(p) * [x, 1, 1], uv, box, (out[0], np.asarray(out[1], float) * [x, 1, 1]), **more)

    def bar(self, line, across, high, box, lift=(0, 0, 1), scale=.05, shift=0., faces="tblr", both=False, ends=True):
        """A squared timber along a line, `across` wide and `high` thick, its grain along it. Sizes may differ along it."""
        line = np.asarray(line, float)
        way = np.gradient(line, axis=0)
        way /= np.linalg.norm(way, axis=1, keepdims=True)
        side = np.cross(way, lift)
        side /= np.linalg.norm(side, axis=1, keepdims=True)
        up = np.cross(side, way)
        a = side * np.broadcast_to(across, len(line))[:, None] / 2
        b = up * np.broadcast_to(high, len(line))[:, None] / 2
        far = np.r_[0, np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))] * scale
        corner = {"t": (-a + b, a + b, up), "b": (-a - b, a - b, -up), "l": (-a - b, -a + b, -side), "r": (a - b, a + b, side)}
        put = self.side if both else self.grid
        for k, f in enumerate(faces):
            u, v, out = corner[f]
            t = shift + .23 * k
            put(np.stack([line + u, line + v], 1), np.stack([np.c_[far, far * 0 + t % .85], np.c_[far, far * 0 + t % .85 + .13]], 1),
                box, ("way", out.mean(0)))
        for k, s in ((0, -1), (-1, 1)) if ends else ():
            c = line[k] + np.array([[-a[k] - b[k], a[k] - b[k]], [-a[k] + b[k], a[k] + b[k]]])
            put(c, [[[.02, .9], [.05, .9]], [[.02, .97], [.05, .97]]], box, ("way", way[k] * s))

    def level(self, stone):
        p, n, t = np.concatenate(self.p), np.concatenate(self.n), np.concatenate(self.t)
        ground = np.array([[-20., -20, STONE], [20, -20, STONE], [20, 20, STONE], [-20, 20, STONE]])
        # A corner is often sunk in the next part, so its light is read a little way in on each of its faces.
        size = np.linalg.norm(np.cross(p[t[:, 1]] - p[t[:, 0]], p[t[:, 2]] - p[t[:, 0]]), axis=1).repeat(3)
        spots = (.7 * p[t] + .3 * p[t].mean(1, keepdims=True)).reshape(-1, 3)
        free = openness(np.concatenate([p[t], ground[[[0, 1, 2], [0, 2, 3]]]]), spots, n[t].reshape(-1, 3))
        shut = np.bincount(t.ravel(), free * size, len(p)) / np.maximum(np.bincount(t.ravel(), size, len(p)), 1e-9)
        shut = .2 + .8 * np.clip(shut, 0, 1)
        v, f = stone
        k = len(p)
        gloss = np.concatenate(self.gloss)
        bones = np.zeros((k + len(v), 4), int)
        bones[:k, 0] = 1
        return {"pos": np.r_[p, v["p"]], "normal": np.r_[n, unit(v["n"][:, :3] / 127.)], "open": np.r_[shut, v["n"][:, 3] / 127.],
                "uv": np.r_[np.concatenate(self.uv), v["uv"] / 65535.], "tris": np.r_[t[:, ::-1], f + k], "bones": bones,
                "weights": np.tile([1., 0, 0, 0], (len(bones), 1)),
                "extra": np.r_[np.c_[gloss * 0, gloss, gloss * 0, gloss * 0], v["x"]].astype("u1")}


def unit(v):
    return v / np.linalg.norm(v, axis=-1, keepdims=True)


def rolled(line, radius, sides, up=(0, 0, 1), start=0.):
    """Rings round a line, for a round or flattened bar: points and the share of the way round."""
    line, radius = np.asarray(line, float), np.broadcast_to(np.asarray(radius, float).reshape(-1, 1) if np.ndim(radius) == 1
                                                            else radius, (len(line), 2))
    way = unit(np.gradient(line, axis=0))
    side = unit(np.cross(way, up))
    top = np.cross(side, way)
    a = start + np.linspace(0, 2 * math.pi, sides + 1)
    return line[:, None] + side[:, None] * (np.cos(a)[None, :, None] * radius[:, None, :1]) \
        + top[:, None] * (np.sin(a)[None, :, None] * radius[:, None, 1:])


def boat(near):
    b = Shape()
    n = 14 if near else 9
    u = np.linspace(0, 1, n + 1) ** .92
    # The strakes: each stands out over the one below it, and draws in to nothing at the stem.
    lap = .42 * np.clip((1 - u) / .16, .25, 1)
    for k in range(STRAKES):
        lo, hi = k / STRAKES, (k + 1) / STRAKES
        rows = [skin(u, lo, lap), skin(u, hi, 0 * u + .04)]
        v = [(1 - lo), (1 - hi)]
        b.side(rows, [np.c_[u, u * 0 + v[0] - .008], np.c_[u, u * 0 + v[1] + .008]], HULL, ("way", (1, 0, -.2)))
        if k and near:
            b.side([skin(u, lo, lap * 0 + .0), rows[0]], [np.c_[u, u * 0 + v[0] - .001], np.c_[u, u * 0 + v[0] - .012]], HULL,
                   ("way", (.1, 0, -1)))
    # Inside: the planks, then the floor.
    z = 5.05
    rows = np.linspace(.32, 1, 4 if near else 3)
    b.side([skin(u, s, -.62) for s in rows], [np.c_[u, u * 0 + 1 - (s - .32) / .68] for s in rows], INNER, ("way", (-1, 0, .2)))
    w = np.linspace(.02, .95, 8 if near else 6)
    half = np.array([inside(k, z, .5) for k in w])
    y = skin(w, .4)[:, 1]
    b.grid([np.c_[half * k, y, y * 0 + z] for k in (-1, 1)], [np.c_[w, .5 + k * half / 17] for k in (-1, 1)], FLOOR, ("way", (0, 0, 1)))
    # The rail along the sheer, over the edge of both.
    rail = skin(u, 1., -.18) + [0, 0, .12]
    b.bar(rail, 1.35, .72, TIMBER, both=True, scale=.024, ends=False, faces="tblr" if near else "tr")
    if near:
        for i, r in enumerate(RIBS):
            line = skin(r, np.array([.36, .55, .78, .965]), -.86)
            b.bar(line, .62, .62, TIMBER, lift=(-1, 0, .25), both=True, shift=.1 + .07 * (i % 5), faces="tlr", ends=False)
    # The transom, a plank higher in its middle, with the sternpost behind it.
    s = np.linspace(0, 1, 7 if near else 4)
    edge = skin(0., s)
    for back, way in ((0, -1), (.8, 1)):
        q = [np.c_[edge[:, 0] * k, edge[:, 1] + back, edge[:, 2]] for k in (-1, 0, 1)]
        q[1][:, 2] += .9 * s ** 4
        b.grid(q, [np.c_[.5 + k * edge[:, 0] / 11, 1 - s] for k in (-1, 0, 1)], TRANSOM, ("way", (0, way, 0)))
    top = edge[-1] * [0, 1, 1]
    cap = np.array([[-edge[-1, 0] - .3, 0, 0], [0, 0, .9], [edge[-1, 0] + .3, 0, 0]]) + top + [0, .4, .16]
    b.bar(cap, 1.3, .6, TIMBER, shift=.4, faces="tblr" if near else "tl")
    post = np.array([[0, -16.35, 2.8], [0, -17.5, 7.4], [0, -18.75, 12.4], [0, -19.1, 15.0]])
    b.bar(post, .95, [1.5, 1.4, 1.25, 1.1], TIMBER, lift=(0, -1, 0), shift=.55)
    # The keel runs on into the stem, whose head stands over the rail.
    a = np.linspace(0, 1, 9 if near else 6)
    stem = skin(1., a) * [0, 1, 1] + [0, .42, 0]
    head = stem[-1] + [[0, .15, .8], [0, -.15, 1.75]]
    line = np.r_[[[0, -16.6, 2.98], [0, 0, 2.95], [0, 11., 3.0]], stem, head]
    b.bar(line, np.r_[np.full(len(line) - 2, .95), 1.0, .85], np.r_[.5, .5, .6, np.full(len(line) - 4, 1.15), .95], TIMBER, scale=.02,
          lift=(0, .001, -1), shift=.3)
    # The bench aft, the middle thwart, and the boards forward.
    for y0, y1, z, cut in ((-17.2, -12.4, 9.6, 3), (.2, 2.9, 8.3, 2), (11.6, 18.0, 10.4, 4)):
        ys = np.linspace(y0, y1, cut)
        half = np.array([inside(along(q), z, .55) for q in ys])
        side = [np.c_[half * k, ys, ys * 0 + z] for k in (-1, 1)]
        b.grid(side, [np.c_[.5 + k * half / 17, (ys - ys[0]) / 6.6] for k in (-1, 1)], DECK, ("way", (0, 0, 1)), gloss=50)
        for e, way in ((0, -1), (-1, 1)):
            c = np.stack([np.stack([side[0][e], side[1][e]]), np.stack([side[0][e], side[1][e]]) - [0, 0, .7]])
            b.grid(c, [[[0, .30], [.8, .30]], [[0, .36], [.8, .36]]], TIMBER, ("way", (0, way, 0)))
    # The oars lie over the benches, blades aft.
    for x, tilt in ((1, .0), (-1, .5)):
        k = np.array([0, .05, .2, .28, .3, 1.]) if near else np.array([0, .05, .2, .28, 1.])
        y = -16.6 + 29.6 * k + tilt
        line = np.c_[x * np.interp(y, [-17, -10, 2, 13], [2.9, 5.2, 6.1, 4.7]), y, 10.0 + 1. * k]
        r = np.interp(k, [0, .05, .2, .28, 1], [.8, .98, .8, .3, .27])
        flat = np.interp(k, [0, .2, .28, 1], [.13, .16, .3, .27])
        q = rolled(line, np.c_[r, flat], 6 if near else 4)
        b.grid(q, np.stack(np.broadcast_arrays(k[:, None], np.linspace(0, 1, q.shape[1])), -1), ASH, ("from", line[1:-1].mean(0)), wrap=True)
    # Covered bundles, corded.
    for x, y, w, l, h, turn, spot in ((-1.7, -5.7, 2.9, 4.2, 5.5, .07, 0), (2.75, -4.9, 1.9, 3.3, 4.3, -.1, .5), (.5, 7.0, 2.8, 2.4, 3.6, .12, .5)):
        i, j = (11, 16) if near else (6, 10)
        a, c = np.linspace(-.42, math.pi / 2, i), np.linspace(0, 2 * math.pi, j + 1)
        pw = lambda v, e: np.sign(v) * np.abs(v) ** e  # noqa: E731
        r = pw(np.cos(a), .5)[:, None]
        q = np.stack([w * r * pw(np.cos(c), .6), l * r * pw(np.sin(c), .6), 5.05 + h * (pw(np.sin(a), .75)[:, None] + .3) / 1.3 + 0 * c], -1)
        # The cords draw it in, and it sags between them.
        cord = np.exp(-((np.abs(q[..., 1]) - .5 * l) / .32) ** 2) + np.exp(-(q[..., 0] / .32) ** 2)
        if near:
            q[..., 2] -= .22 * np.minimum(cord, 1) * (np.sin(a) > .3)[:, None]
        uv = np.stack([.25 + spot + .235 * q[..., 0] / w * .97, .5 + .47 * q[..., 1] / l], -1)
        low = np.sin(a)[:, None] < .75
        # Sides take the picture's edges, a little drawn out.
        uv = np.where(low[..., None], uv + (uv - [.25 + spot, .5]) * .03, uv)
        q[..., :2] = q[..., :2] @ np.array([[math.cos(turn), math.sin(turn)], [-math.sin(turn), math.cos(turn)]]) + [x, y]
        b.grid(q, uv, CANVAS, ("from", np.array([x, y, 6.])), wrap=True, gloss=10)
    # The rope, coiled on the forward boards.
    i, j = (18, 9) if near else (9, 5)
    c = np.linspace(0, 2 * math.pi, i + 1)
    prof = np.array([(1.15, 0), (1.05, .55), (1.3, .95), (1.62, .72), (1.85, .95), (2.15, .62), (2.5, .68), (2.75, .3), (2.7, 0)]) if near \
        else np.array([(1.1, 0), (1.25, .9), (1.9, .9), (2.6, .6), (2.7, 0)])
    q = np.stack([prof[:, :1] * np.cos(c), 14.3 + prof[:, :1] * np.sin(c), 10.42 + prof[:, 1:] + 0 * c], -1)
    b.grid(q, np.stack(np.broadcast_arrays(c / 2 / math.pi, np.linspace(0, 1, j)[:, None]), -1), ROPE, ("way", (0, 0, 1)), wrap=True, gloss=10)
    return b


# ---------------------------------------------------------------- paint
HONEY, DEEP, PALE = np.array([186, 124, 68.]), np.array([104, 58, 28.]), np.array([246, 198, 134.])
OCHRE, BRASS = np.array([222, 176, 92.]), np.array([250, 224, 150.])


def mix(c, d, k):
    return c + (np.asarray(d, float) - c) * np.clip(k, 0, 1)[..., None]


def wood(w, h, rng, tone=HONEY, planks=1, joint=.55, deep=.75):
    """Boards that run across the picture, with their grain, a light upper edge and a dark joint."""
    y, x = np.mgrid[:h, :w].astype(float)
    row = np.minimum((y / h * planks).astype(int), planks - 1)
    c = np.tile(tone, (h, w, 1))
    c *= (1 + (rng.random(planks) - .5) * .16)[row][..., None]
    grain = noise((h * 2, max(w // 10, 4)), 2.2, rng)
    grain = np.stack([np.interp(np.arange(w), np.linspace(0, w, grain.shape[1]), g) for g in grain[:h]])
    c = mix(c, DEEP, (grain - .55) * .85)
    c = mix(c, PALE, (.42 - grain) * .9)
    c = mix(c, PALE, (noise((h, w), 26, rng) - .5) * .5)
    at = (y + .5) / h * planks - row
    px = planks / h
    if planks > 1:
        c = mix(c, PALE, .45 * np.exp(-((at - 2.6 * px) / (1.1 * px)) ** 2))
        c = mix(c, DEEP * .7, deep * np.exp(-(np.minimum(at, 1 - at) / (joint * 1.6 * px)) ** 2))
    return c


def paint(sheet):
    rng = np.random.default_rng(3707)

    def put(box, c):
        x, y, w, h = box
        # Three pixels of bleed round each.
        sheet[y - 3:y + h + 3, x - 3:x + w + 3] = np.pad(c, ((3, 3), (3, 3), (0, 0)), mode="edge")[:sheet.shape[0] - y + 3, :sheet.shape[1] - x + 3]

    # The strakes, the sheer strake first. A lap's shadow falls on the plank under it.
    x, y, w, h = HULL
    c = wood(w, h, rng, planks=1)
    gy, gx = np.mgrid[:h, :w].astype(float)
    row = np.minimum((gy / h * STRAKES).astype(int), STRAKES - 1)
    at = (gy + .5) / h * STRAKES - row
    c *= (np.array([1.04, 1.0, 1.03, .97, .93, .86]))[row][..., None]
    c = mix(c, DEEP * .75, .95 * np.exp(-(at / .22) ** 2) * (row > 0))
    c = mix(c, PALE, .55 * np.exp(-((at - .86) / .1) ** 2))
    c = mix(c, DEEP * .8, .5 * (at > .965))
    for k in range(STRAKES):  # butts and clench nails
        for q in rng.uniform(40, w - 40, 2):
            c = mix(c, DEEP * .7, .6 * (np.abs(gx - q) < .8) * (row == k))
        spots = (gx % 21 - 10.5) ** 2 + ((at - .72) * h / STRAKES) ** 2 < 1.7
        c = mix(c, DEEP * .6, .5 * spots * (row == k) * (k > 0))
    band = (row == 0) & (at > .34) & (at < .72)
    c = mix(c, OCHRE, .8 * band)
    c = mix(c, DEEP, .55 * (row == 0) * (np.exp(-((at - .33) / .05) ** 2) + np.exp(-((at - .73) / .05) ** 2)))
    c = mix(c, BRASS, .9 * ((row == 0) & ((gx % 26 - 13) ** 2 + ((at - .53) * h / STRAKES) ** 2 < 6)))
    put(HULL, c)

    x, y, w, h = INNER
    c = wood(w, h, rng, HONEY * .9, planks=4, deep=.55)
    gx = np.mgrid[:h, :w][1] / (w - 1)
    for r in RIBS:
        d = np.abs(gx - r) * 40
        c = mix(c, DEEP * .8, .75 * np.exp(-((d - .5) / .22) ** 2))
        c = mix(c, PALE, .7 * (d < .33))
    put(INNER, c)
    put(FLOOR, wood(*FLOOR[2:], rng, np.array([232, 186, 126.]), planks=9, deep=.6))
    put(DECK, wood(*DECK[2:], rng, np.array([232, 172, 104.]), planks=5))
    put(TIMBER, wood(*TIMBER[2:], rng, np.array([214, 156, 94.])))
    c = wood(*ASH[2:], rng, np.array([240, 206, 150.]))
    c[:, 48:52] = c[:, 48:52] * .6
    put(ASH, c)
    c = np.tile(np.array([222, 190, 134.]), (ROPE[3], ROPE[2], 1))
    gy, gx = np.mgrid[:ROPE[3], :ROPE[2]].astype(float)
    c = mix(c, [120, 84, 46], .75 * np.maximum(np.sin((gx + gy * 1.6) * 2 * math.pi / 9), 0) ** 2)
    put(ROPE, mix(c, [84, 56, 30], .7 * (np.cos(gy / ROPE[3] * 2 * math.pi * 3.2) * .5 + .5) ** 3))
    put(TRANSOM, wood(*TRANSOM[2:], rng, HONEY * .97, planks=5))
    # Undyed canvas, two bundles side by side: a warm one and a greyer one.
    x, y, w, h = CANVAS
    gy, gx = np.mgrid[:h, :w].astype(float)
    first = gx < w / 2
    c = np.where(first[..., None], [208, 188, 146.], [184, 160, 116.])
    c = mix(c, [150, 122, 82], (noise((h, w), 17, rng) - .45) * .8)
    c = mix(c, [232, 216, 178], (noise((h, w), 30, rng) - .5) * .9)
    c = mix(c, [140, 112, 74], .25 * (noise((h, w), 3, rng) - .4))
    px, py = np.abs((gx / w * 2) % 1 - .5) * 2, np.abs(gy / h - .5) * 2
    for d in (px * w / 4, (py - .47) * h / 2):
        d = np.abs(d)
        c = mix(c, [96, 68, 40], .75 * np.exp(-((d - 4.6) / 2.4) ** 2))
        c = mix(c, [168, 118, 62], 1. * (d < 3.4))
        c = mix(c, [92, 58, 28], .5 * (d < 3.4) * (np.sin((gx + gy) * 1.05) > .2))
    put(CANVAS, c)
    return sheet


def build(folder):
    was = json.loads(shipped("manifest.json"))
    kind = np.dtype([("p", "<f4", 3), ("n", "i1", 4), ("uv", "<u2", 2), ("x", "u1", 4)])
    v, i = np.frombuffer(shipped("mesh.v"), kind), np.frombuffer(shipped("mesh.i"), "<u2")
    bone = np.frombuffer(shipped("skin.v"), "u1").reshape(-1, 8)[:, 0]
    levels = []
    for near, level in zip((True, False), was["models"]["ship"]["levels"]):
        (c, cs), (f, fs) = level["corners"], level["indices"]
        own = bone[c:c + cs] == 0
        t = i[f:f + fs].reshape(-1, 3).astype(int)
        levels.append(boat(near).level((v[c:c + cs][own], (np.cumsum(own) - 1)[t[own[t].all(1)]])))
    old = np.asarray(Image.open(io.BytesIO(shipped("paint.webp"))).convert("RGB"), float)
    sheet = np.full_like(old, 140.)
    sheet = paint(sheet)
    sheet[:256, 512:] = old[:256, 512:]
    poses = np.frombuffer(shipped("poses.f32"), "<f4").reshape(-1, was["bones"], 3, 4)
    pack(folder, {"ship": levels}, Image.fromarray(np.clip(sheet, 0, 255).round().astype("u1")), 92, poses, base=was["base"], clips=was["clips"])


def main():
    if sys.argv[1:] != ["--check"]:
        return build(sys.argv[1] if len(sys.argv) > 1 else ROOT / PACK)
    with tempfile.TemporaryDirectory() as a, tempfile.TemporaryDirectory() as b:
        build(a), build(b)
        for f in sorted((ROOT / PACK).iterdir()):
            assert (Path(a) / f.name).read_bytes() == (Path(b) / f.name).read_bytes() == f.read_bytes(), f"{f.name} differs"
    print("the same bytes, twice")


if __name__ == "__main__":
    main()
