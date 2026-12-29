#!/usr/bin/env python3
"""Build the 3D map's transport boat, which every land unit becomes on the water: `assets/tabletop/unit-ship/`.

    python3 tools/art/tabletop/units/boat.py           write the pack
    python3 tools/art/tabletop/units/boat.py --check   build it aside twice and compare it with the one checked in

A ship's cutter of about 1838, by the measurements in boat-parts.json, that also fits app/src/assets/units/transport-hull-256.png:
overlapping strakes, ribs, a raked stem, a transom, benches aft, boards and a coiled rope forward. Four row it and one steers
(boat_crew.py); a covered bundle says that it carries things in any century. Every shape and colour is a number here. The stone, its
picture and how the hull gives in a strike and a fall are read from the pack at commit `FROM` in Git. Both commands measure the model
against the real boat (`measured`).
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
sys.path[:0] = [str(HERE), str(HERE.parent), str(HERE.parent / "tank")]
sys.dont_write_bytecode = True
import boat_crew  # noqa: E402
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
ROPE, TRANSOM, CANVAS = (255, 405, 252, 28), (255, 439, 252, 70), (690, 351, 75, 70)
HEADS = ((513, 261, 123, 84), (642, 261, 123, 84))
SHIRTS = ((513, 351, 53, 70), (572, 351, 53, 70), (631, 351, 53, 70))
ARMS = ((513, 427, 78, 38), (597, 427, 78, 38), (681, 427, 84, 38))
LEG, HAT = (513, 471, 123, 38), (642, 471, 123, 38)
PARTS = json.loads((HERE / "boat-parts.json").read_text())
STRAKES = 6
RIBS = np.linspace(.12, .84, 10)
AFT, LONG = -19.35, 39.97  # the after edge of the rudder, and from there to the stem head: `measured` holds them to it
THWARTS = [AFT + LONG * k for k in PARTS["thwarts"]]


def shipped(name):
    return subprocess.check_output(["git", "show", f"{FROM}:{PACK}/{name}"], cwd=ROOT)


# ---------------------------------------------------------------- the lines of the hull: u from stern to bow, s from keel to sheer
def beam(u):
    u = np.asarray(u, float)
    return .35 + 4.93 * np.where(u < .46, 1 - .46 * np.abs((.46 - u) / .46) ** 2.1, 1 - np.abs((u - .46) / .54) ** 2.5)


def sheer(u):
    u = np.asarray(u, float)
    return 7.2 + np.where(u < .42, .85 * np.abs((.42 - u) / .42) ** 1.9, 1.5 * np.abs((u - .42) / .58) ** 2.1)


def keel(u):
    return 3.05 + .7 * np.maximum((np.asarray(u, float) - .8) / .2, 0) ** 2


def skin(u, s, out=0.):
    """A point of one side of the hull, `out` units outside it."""
    u, s = np.broadcast_arrays(np.asarray(u, float), np.asarray(s, float))

    def at(u, s):
        fine = np.clip(np.abs(u - .44) / .56, 0, 1) ** 1.7  # how sharp the section is here
        a = s * math.pi / 2
        x = (.93 * np.sin(a) + .07 * s) * (1 - fine) + s ** 1.12 * fine
        z = (1 - np.cos(a)) * (1 - fine) + s * fine
        bow = 14.0 + 5.9 * np.sin(np.clip(s, 0, 1.2) * math.pi / 2) ** .9
        stern = -16.9 - 1.0 * s
        return np.stack([.35 + (beam(u) - .35) * x, stern + (bow - stern) * u, keel(u) + (sheer(u) - keel(u)) * z], -1)

    p = at(u, s)
    if np.any(out):
        e = 1e-3
        n = np.cross(at(u + e, s) - at(u - e, s), at(u, s + e) - at(u, np.maximum(s - e, 0)))
        n /= np.linalg.norm(n, axis=-1, keepdims=True)
        n *= np.sign(n[..., :1] + 1e-9)
        p = p + n * np.asarray(out)[..., None]
    return p


def inside(u, z, gap=.42):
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
        self.p, self.n, self.uv, self.t, self.gloss, self.bones, self.shares, self.count = [], [], [], [], [], [], [], 0

    def grid(self, p, uv, box, out, wrap=False, gloss=40, hold=1):
        """Rows and columns of points, smooth in itself. `out` is a place inside it, or a direction, that says which side is out.
        `hold` is a bone, or takes the points and gives bones, each with its shares of them."""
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
        parts = hold(p) if callable(hold) else ((hold, np.ones(len(p))),)
        bones, shares = np.zeros((len(p), 4), int), np.zeros((len(p), 4))
        for k, (which, share) in enumerate(parts):
            bones[:, k], shares[:, k] = which, share
        self.bones.append(bones), self.shares.append(shares / shares.sum(1, keepdims=True))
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
        bones = np.r_[np.concatenate(self.bones), np.zeros((len(v), 4), int)]
        weights = np.r_[np.concatenate(self.shares), np.tile([1., 0, 0, 0], (len(v), 1))]
        return {"pos": np.r_[p, v["p"]], "normal": np.r_[n, unit(v["n"][:, :3] / 127.)], "open": np.r_[shut, v["n"][:, 3] / 127.],
                "uv": np.r_[np.concatenate(self.uv), v["uv"] / 65535.], "tris": np.r_[t[:, ::-1], f + k], "bones": bones,
                "weights": weights,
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


def crew():
    """The four at the oars and the one at the helm, each in his place."""
    men = []
    for k, y in enumerate(THWARTS):
        side, at = boat_crew.SIDES[k], y - .37 * boat_crew.K
        men.append(boat_crew.Rower(k, y, [side * (skin(along(at, 1.), 1.)[0] - .05), at, sheer(along(at, 1.)) + .42]))
    return men, boat_crew.Coxswain([-.55, -13.35, BENCH + .10 * boat_crew.K], TILLER)


BENCH, TILLER = 5.95, (1.75, -12.7, 7.75)


def boat(level):
    b = Shape()
    near = level == 0
    n = (13, 10, 7)[level]
    u = np.linspace(0, 1, n + 1) ** .92
    # The strakes: each stands out over the one below it, and draws in to nothing at the stem.
    lap = .27 * np.clip((1 - u) / .16, .25, 1)
    each = STRAKES if level < 2 else STRAKES // 2
    for k in range(each):
        lo, hi = k / each, (k + 1) / each
        rows = [skin(u, lo, lap), skin(u, hi, 0 * u + .03)]
        b.side(rows, [np.c_[u, u * 0 + 1 - lo - .008], np.c_[u, u * 0 + 1 - hi + .008]], HULL, ("way", (1, 0, -.2)))
        if k and near:
            b.side([skin(u, lo, lap * 0 + .0), rows[0]], [np.c_[u, u * 0 + 1 - lo - .001], np.c_[u, u * 0 + 1 - lo - .012]], HULL,
                   ("way", (.1, 0, -1)))
    # Inside: the planks, then the bottom boards.
    z = 3.95
    rows = np.linspace(.2, 1, (3, 3, 2)[level])
    b.side([skin(u, s, -.34) for s in rows], [np.c_[u, u * 0 + 1 - (s - .2) / .8] for s in rows], INNER, ("way", (-1, 0, .2)))
    w = np.linspace(.02, .95, (8, 6, 4)[level])
    half = np.array([inside(k, z, .3) for k in w])
    y = skin(w, .3)[:, 1]
    b.grid([np.c_[half * k, y, y * 0 + z] for k in (-1, 1)], [np.c_[w, .5 + k * half / 12] for k in (-1, 1)], FLOOR, ("way", (0, 0, 1)))
    # The rail along the sheer, over the edge of both.
    rail = skin(u, 1., -.1) + [0, 0, .08]
    b.bar(rail, .82, .46, TIMBER, both=True, scale=.024, ends=False, faces="tblr" if near else "tr" if level == 1 else "t")
    if near:
        for i, r in enumerate(RIBS):
            line = skin(r, np.array([.22, .45, .72, .965]), -.46)
            b.bar(line, .40, .36, TIMBER, lift=(-1, 0, .25), both=True, shift=.1 + .07 * (i % 5), faces="tlr", ends=False)
    # A rowlock for each oar: the raised strake on both sides of a gap.
    men, cox = crew()
    if level < 2:
        for m in men:
            for d in (-.62, .62):
                q = m.lock + np.array([[-.05 * m.side, d - .27, -.13], [-.05 * m.side, d + .27, -.13]])
                b.bar(q, .5, .62, TIMBER, shift=.35, faces="tlr" if near else "tr")
    # The transom, a plank higher in its middle, with the sternpost and the rudder behind it.
    s = np.linspace(0, 1, (7, 5, 3)[level])
    edge = skin(0., s)
    for back, way in ((0, -1), (.5, 1)):
        q = [np.c_[edge[:, 0] * k, edge[:, 1] + back, edge[:, 2]] for k in (-1, 0, 1)]
        q[1][:, 2] += .5 * s ** 4
        b.grid(q, [np.c_[.5 + k * edge[:, 0] / 7, 1 - s] for k in (-1, 0, 1)], TRANSOM, ("way", (0, way, 0)))
    top = edge[-1] * [0, 1, 1]
    cap = np.array([[-edge[-1, 0] - .2, 0, 0], [0, 0, .5], [edge[-1, 0] + .2, 0, 0]]) + top + [0, .25, .1]
    b.bar(cap, .8, .4, TIMBER, shift=.4, faces="tblr" if near else "tl")
    post = np.array([[0, -16.95, 2.72], [0, -17.6, 5.4], [0, -18.2, 8.5]])
    b.bar(post, .55, [.8, .75, .65], TIMBER, lift=(0, -1, 0), shift=.55)
    rudder = post + [[0, -.95, .15], [0, -.98, 0], [0, -.75, .55]]
    b.bar(rudder, .3, [1.5, 1.25, .8], TRANSOM, lift=(0, -1, 0), shift=.2, scale=.09)
    b.bar(np.array([rudder[-1] + [0, .1, -.1], [.5, -16.9, 8.75], np.array(TILLER) + [.25, .6, 0]]), .27, .27, ASH, faces="tblr" if near else "tl")
    # The keel runs on into the stem, whose head stands over the rail.
    a = np.linspace(0, 1, (8, 5, 4)[level])
    stem = skin(1., a) * [0, 1, 1] + [0, .28, 0]
    head = stem[-1] + [[0, .1, .42]]
    line = np.r_[[[0, -17.2, 2.93], [0, 0, 2.90], [0, 11., 2.95]], stem, head]
    b.bar(line, np.r_[np.full(len(line) - 1, .6), .55], np.r_[.42, .42, .5, np.full(len(line) - 4, .8), .7], TIMBER, scale=.02,
          lift=(0, .001, -1), shift=.3)

    def board(y0, y1, z, cut, low=.42):
        ys = np.linspace(y0, y1, cut)
        half = np.array([inside(along(q), z, .3) for q in ys])
        side = [np.c_[half * k, ys, ys * 0 + z] for k in (-1, 1)]
        b.grid(side, [np.c_[.5 + k * half / 12, (ys - ys[0]) / 5.5] for k in (-1, 1)], DECK, ("way", (0, 0, 1)), gloss=50)
        for e, way in ((0, -1), (-1, 1)) if level < 2 else ():
            c = np.stack([np.stack([side[0][e], side[1][e]]), np.stack([side[0][e], side[1][e]]) - [0, 0, low]])
            b.grid(c, [[[0, .30], [.8, .30]], [[0, .36], [.8, .36]]], TIMBER, ("way", (0, way, 0)))

    # A bench across the stern and one along each side of it, a thwart for each oar, and the boards forward.
    board(-17.3, -12.7, BENCH, 3 if level < 2 else 2)
    ys = np.array([-12.7, -8.6, THWARTS[0] - .7])
    outer = np.array([inside(along(q), BENCH, .3) for q in ys])
    if level < 2:
        b.side([np.c_[outer, ys, ys * 0 + BENCH], np.c_[outer - 1.35, ys, ys * 0 + BENCH]],
               [np.c_[(ys + 17.3) / 14, ys * 0 + v] for v in (.02, .22)], DECK, ("way", (0, 0, 1)), gloss=50)
        b.side([np.c_[outer - 1.35, ys, ys * 0 + BENCH], np.c_[outer - 1.35, ys, ys * 0 + BENCH - .42]],
               [np.c_[(ys + 17.3) / 14, ys * 0 + v] for v in (.40, .46)], TIMBER, ("way", (-1, 0, 0)))
    # The helmsman's backboard.
    if level < 2:
        y = AFT + LONG * PARTS["backboard"]
        x = np.array([-1, 0, 1]) * (inside(along(y), 7.2, .3) - .05)
        b.bar(np.c_[x, y - .12 + 0 * x, [7.05, 7.2, 7.05]], .22, [1.5, 1.9, 1.5], TIMBER, shift=.15, faces="tlr" if near else "tr", ends=False)
    wide = PARTS["estimated"]["thwart_width"] * boat_crew.K / 2
    for y in THWARTS:
        board(y - wide, y + wide, boat_crew.SEAT, 2)
    board(14.4, 18.2, 7.35, 3 if level < 2 else 2)
    boat_crew.crew(b, level, men, cox, rolled, dict(head=HEADS, shirt=SHIRTS, arm=ARMS, leg=LEG, hat=HAT, oar=ASH))
    # One covered bundle, corded, on the bottom boards before the helmsman.
    if level < 2:
        x, y, w, l, h, turn = .15, -8.6, 1.75, 1.5, 2.5, .2
        i, j = (8, 14) if near else (5, 8)
        a, c = np.linspace(-.42, math.pi / 2, i), np.linspace(0, 2 * math.pi, j + 1)
        pw = lambda v, e: np.sign(v) * np.abs(v) ** e  # noqa: E731
        r = pw(np.cos(a), .5)[:, None]
        q = np.stack([w * r * pw(np.cos(c), .6), l * r * pw(np.sin(c), .6), z + h * (pw(np.sin(a), .75)[:, None] + .3) / 1.3 + 0 * c], -1)
        uv = np.stack([.5 + .47 * q[..., 0] / w, .5 + .47 * q[..., 1] / l], -1)
        q[..., :2] = q[..., :2] @ np.array([[math.cos(turn), math.sin(turn)], [-math.sin(turn), math.cos(turn)]]) + [x, y]
        b.grid(q, uv, CANVAS, ("from", np.array([x, y, z + 1])), wrap=True, gloss=10)
    # The rope, coiled on the forward boards.
    if level < 2:
        i, j = (12, 6) if near else (8, 4)
        c = np.linspace(0, 2 * math.pi, i + 1)
        prof = np.array([(.55, 0), (.6, .42), (.85, .55), (1.1, .42), (1.4, .4), (1.55, 0)]) if near else np.array([(.55, 0), (.7, .5), (1.3, .42), (1.5, 0)])
        q = np.stack([prof[:, :1] * np.cos(c), 15.9 + prof[:, :1] * np.sin(c), 7.36 + prof[:, 1:] + 0 * c], -1)
        b.grid(q, np.stack(np.broadcast_arrays(c / 2 / math.pi, np.linspace(0, 1, j)[:, None]), -1), ROPE, ("way", (0, 0, 1)), wrap=True, gloss=10)
    return b


def measured(b):
    """The boat without her crew and oars, against the real one's length, breadth and height: within 5% of each."""
    own = np.concatenate([p[(k[:, 0] == 1) & (s[:, 0] == 1)] for p, k, s in zip(b.p, b.bones, b.shares)])
    x, y, z = np.ptp(own, axis=0)
    real, scale = PARTS["metres"], y / PARTS["metres"]["length"]
    out = {"breadth": x / scale / real["breadth"], "height": z / scale / real["height"], "a man's metre": boat_crew.K / scale}
    metre = y / real["length"]
    men, _ = crew()
    ends = own[:, 1].min()
    assert abs(ends - AFT) < .05 and abs(y - LONG) < .05, (ends, y)
    # The boards laid at a thwart's height, but for the benches: where they really are.
    near = lambda a, b: abs(a / b - 1) < .05  # noqa: E731
    laid = sorted({round(float(np.mean(p[:, 1])), 3) for p in b.p if np.ptp(p[:, 2]) < 1e-6 and abs(p[0, 2] - boat_crew.SEAT) < 1e-6 and len(p) == 4})
    assert len(laid) == 4 and all(near((a - ends) / y, k) for a, k in zip(laid, PARTS["thwarts"])), laid
    half = PARTS["estimated"]["thwart_width"] / 2
    for m, at in zip(men, laid):
        assert abs(m.hips[1] - at) < .05
        for name, is_ in (("abaft", (at - m.lock[1]) / metre - half), ("over", (m.lock[2] - boat_crew.SEAT) / metre)):
            low, high = PARTS["rowlock"][name]
            assert low * .95 < is_ < high * 1.05, (name, is_)
    assert near((boat_crew.INBOARD + boat_crew.OUTBOARD) / metre, PARTS["not_to_scale"]["oar"])
    print("thwarts at", [round((a - ends) / y, 3) for a in laid], "of the length")
    print("against the real boat:", {k: f"{v:.3f}" for k, v in out.items()}, f"length {y:.2f}")
    assert all(abs(v - 1) < .05 for v in out.values()), out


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
    # Undyed canvas under crossed cords.
    x, y, w, h = CANVAS
    gy, gx = np.mgrid[:h, :w].astype(float)
    c = np.tile([204, 182, 138.], (h, w, 1))
    c = mix(c, [150, 122, 82], (noise((h, w), 9, rng) - .45) * .8)
    c = mix(c, [232, 216, 178], (noise((h, w), 14, rng) - .5) * .9)
    for d in (gx - w / 2, gy - h * .3, gy - h * .7):
        d = np.abs(d)
        c = mix(c, [96, 68, 40], .7 * np.exp(-((d - 2.4) / 1.3) ** 2))
        c = mix(c, [168, 118, 62], 1. * (d < 1.8))
    put(CANVAS, c)
    clothes(put, rng)
    return sheet


def clothes(put, rng):
    """Loose shirts with rolled sleeves, plain breeches and bare feet: work dress of many centuries. u runs round, from the back."""
    linen, blue, red = np.array([232, 220, 194.]), np.array([86, 108, 132.]), np.array([158, 70, 54.])
    skins, hair = (np.array([206, 146, 108.]), np.array([164, 108, 74.])), (np.array([104, 66, 38.]), np.array([44, 32, 26.]))

    def cloth(box, tone, way=0., size=5.):
        w, h = box[2:]
        gy, gx = np.mgrid[:h, :w].astype(float)
        soft = noise((h, w), 7, rng)
        fold = np.sin((gx + gy * way) * 2 * math.pi / size + 5 * soft)
        c = tone * (.90 + .10 * fold + .14 * (soft - .5))[..., None]
        return c, gx / (w - 1), gy / (h - 1)

    for box, tone in zip(SHIRTS, (linen, blue, linen)):
        c, u, v = cloth(box, tone, .5, 9.)
        front = np.abs(u - .5)
        # Open at the neck, a belt at the waist, breeches below it.
        c = mix(c, skins[0], 1. * ((front < .10 * np.clip((.30 - v) / .22, 0, 1)) | (v < .06)))
        c = mix(c, tone * .6, .7 * (np.abs(front - .11 * np.clip((.30 - v) / .22, 0, 1)) < .012) * (v < .30))
        if box == SHIRTS[2]:
            # The one at the helm wears a red waistcoat.
            c = mix(c, red * (.9 + .15 * (noise(u.shape, 5, rng) - .5))[..., None], 1. * (front > .10) * (v > .14))
        c = mix(c, [112, 92, 70], 1. * (v > .84))
        c = mix(c, [66, 40, 24], 1. * (np.abs(v - .81) < .035))
        put(box, c)
    for box, tone, skin_ in zip(ARMS, (linen, blue, linen), (skins[0], skins[1], skins[0])):
        # An arm's picture lies along it: v from shoulder to fingers.
        c, u, v = cloth(box, tone, 1.2, 8.)
        bare = np.tile(skin_, (*u.shape, 1)) * (.95 + .1 * noise(u.shape, 5, rng))[..., None]
        c = np.where((v > .575)[..., None], bare, c)
        c = mix(c, tone * .62, .8 * (np.abs(v - .575) < .018))
        c = mix(c, skin_ * .55, .55 * (v > .90) * (np.sin(u * 2 * math.pi * 8) > .55))
        put(box, c)
    c, u, v = cloth(LEG, np.array([128, 108, 84.]), .3, 11.)
    c = np.where((v > .70)[..., None], skins[0] * .93, c)
    c = mix(c, [70, 54, 40], .8 * (np.abs(v - .70) < .03))
    put(LEG, c)
    c, u, v = cloth(HAT, np.array([150, 58, 48.]), 0., 3.)
    straw = np.array([222, 188, 112.]) * (.86 + .16 * (np.sin(v * 60) > 0))[..., None]
    c = np.where((v > .5)[..., None], straw, c)
    c = mix(c, [54, 40, 34], 1. * (np.abs(v - .69) < .035))
    put(HAT, c)
    for box, skin_, dark, beard in zip(HEADS, skins, hair, (.0, .85)):
        w, h = box[2:]
        gy, gx = np.mgrid[:h, :w].astype(float)
        # Metres over the chin, and across the face from its middle.
        z, x = (1 - gy / (h - 1)) * .356 - .12, (gx / (w - 1) - .5) * 2 * math.pi * .085
        ax, front = np.abs(x), np.abs(x) < .09
        c = np.tile(skin_, (h, w, 1)) * (.96 + .08 * noise((h, w), 9, rng))[..., None]
        c = mix(c, skin_ * [1.1, .84, .78], .45 * np.exp(-((ax - .045) / .022) ** 2 - ((z - .068) / .02) ** 2))
        strands = dark * (.8 + .5 * noise((h, w), 3, rng))[..., None]
        line = .172 - .05 * np.clip((ax - .055) / .03, 0, 1) - .10 * np.clip((ax - .10) / .03, 0, 1)
        c = np.where((z > line)[..., None], strands, c)
        jaw = np.clip((.062 - z) / .02, 0, 1) * np.clip((z + .03) / .02, 0, 1) * np.clip((.125 - ax) / .02, 0, 1)
        c = mix(c, strands, np.maximum(beard * jaw, .22 * jaw))
        c = mix(c, strands, beard * np.exp(-((z - .050) / .007) ** 2) * (ax < .034))
        c = mix(c, skin_ * [.62, .36, .32], .9 * np.exp(-((z - .036) / .0045) ** 2) * (ax < .026))
        c = mix(c, skin_ * .6, .5 * np.exp(-((z - .058) / .005) ** 2) * (ax < .018))
        ex, ez = ax - .036, z - .108
        c = mix(c, skin_ * .58, .6 * np.exp(-(ex / .024) ** 2 - ((ez - .003) / .014) ** 2) * front)
        c = mix(c, [236, 228, 212], 1. * ((ex / .0165) ** 2 + (ez / .0078) ** 2 < 1) * front)
        c = mix(c, [34, 24, 18], 1. * (np.hypot(ex, ez) < .0078) * front)
        c = mix(c, dark * .7, 1. * (np.abs(ez - .009 + 6 * ex ** 2) < .0032) * (np.abs(ex) < .02) * front)
        c = mix(c, dark, .95 * (np.abs(ez - .026 + 7 * (ex - .004) ** 2) < .0055) * (np.abs(ex) < .026) * front)
        put(box, c)


def build(folder):
    was = json.loads(shipped("manifest.json"))
    kind = np.dtype([("p", "<f4", 3), ("n", "i1", 4), ("uv", "<u2", 2), ("x", "u1", 4)])
    v, i = np.frombuffer(shipped("mesh.v"), kind), np.frombuffer(shipped("mesh.i"), "<u2")
    bone = np.frombuffer(shipped("skin.v"), "u1").reshape(-1, 8)[:, 0]
    levels = []
    for detail in range(3):
        level = was["models"]["ship"]["levels"][min(detail, 1)]
        (c, cs), (f, fs) = level["corners"], level["indices"]
        own = bone[c:c + cs] == 0
        t = i[f:f + fs].reshape(-1, 3).astype(int)
        shape = boat(detail)
        if not detail:
            measured(shape)
        levels.append(shape.level((v[c:c + cs][own], (np.cumsum(own) - 1)[t[own[t].all(1)]])))
    old = np.asarray(Image.open(io.BytesIO(shipped("paint.webp"))).convert("RGB"), float)
    sheet = np.full_like(old, 140.)
    sheet = paint(sheet)
    sheet[:256, 512:] = old[:256, 512:]
    poses = np.frombuffer(shipped("poses.f32"), "<f4").reshape(-1, was["bones"], 3, 4)
    old = {k: poses[c["first"]:c["first"] + c["count"], 1].astype(float) for k, c in was["clips"].items()}
    count = {"march": 32, "strike": 25, "fall": 21, "idle": 16}
    for k, rows in old.items():
        at = np.linspace(0, len(rows) - 1, count[k])
        low = np.minimum(at.astype(int), len(rows) - 2)
        old[k] = rows[low] + (rows[low + 1] - rows[low]) * (at - low)[:, None, None]
    first = dict(zip(count, np.cumsum([1, *count.values()]).tolist()))
    clips = {k: {**was["clips"].get(k, {}), "count": n, "first": first[k]} for k, n in count.items()}
    clips["march"] |= {"loop": True, "stride": 124.7}  # two hexes
    clips["idle"] |= {"loop": True, "seconds": 7.}
    # That fall was made for a broader boat. This one lies on the stone all the way over.
    hull = np.concatenate([skin(u, np.linspace(0, 1, 9), .27) * [x, 1, 1] for u in np.linspace(0, 1, 15) for x in (1, -1)])
    for m in old["fall"]:
        m[2, 3] -= (hull @ m[2, :3]).min() + m[2, 3] - (STONE - .05)
    old["fall"][0] = np.eye(3, 4)
    poses = boat_crew.rows(*crew(), old, count)
    pack(folder, {"ship": levels}, Image.fromarray(np.clip(sheet, 0, 255).round().astype("u1")), 92, poses, base=was["base"], clips=clips)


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
