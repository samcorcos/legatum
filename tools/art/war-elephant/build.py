"""Build India's War Elephant for the 3D map, offline, from the files in this folder and two shipped packs.

From the repository root:

    blender -b --factory-startup --python-exit-code 1 -P tools/art/war-elephant/build.py [-- another/folder]

It reads the two shipped packs out of git history, at the commit `packs` in parts.json (c48ef4dd7). A full clone has it. In a
shallow clone, first run `git fetch origin c48ef4dd781d994966224625a1587a833bff102e`, or `git fetch --unshallow`. After that it needs no network.

The pack it writes has no standing clip. Then run `python3 tools/art/tabletop/idle.py elephant`, which adds it. `check.py` asks for it.

Made with Blender 4.0.2, NumPy 1.26.4 and Pillow 10.2.0. Pack axes: x east, y south (the way it faces), z up.
"""

import functools
import hashlib
import io
import json
import os
from pathlib import Path
import subprocess
import sys

import bpy
import numpy as np
from PIL import Image

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
sys.dont_write_bytecode = True
from mesh import (  # noqa: E402
    Near, Sheet, bake, box, curve, half, islands, noise, normals, outward, pieces, place, reduce, rim, smooth, sweep, unit, unwrap,
    weld,
)

PARTS = json.loads((HERE / "parts.json").read_text())
BONES = PARTS["bones"]
B = {name: k for k, name in enumerate(BONES)}
PACKS = "assets/tabletop"
CORNER = np.dtype([("p", "<f4", 3), ("n", "i1", 4), ("uv", "<u2", 2), ("extra", "u1", 4)])
FLOOR = 2.772
UP = 1.04
# Fewer for a quick look while working on a shape: RAYS=6 in the environment.
RAYS = int(os.environ.get("RAYS", 32))
MIRROR = np.array([-1.0, 1, 1])


def rgb(*c):
    return np.array(c, float)


# The cloths are the painting's madder rose and old gold.
MADDER, WINE, GOLD, BRASS = rgb(150, 68, 68), rgb(84, 30, 38), rgb(200, 156, 88), rgb(196, 146, 66)
CREAM, TIMBER, LEATHER, IVORY = rgb(232, 218, 188), rgb(158, 114, 72), rgb(98, 64, 42), rgb(236, 222, 190)
HIDE, PINK, STEEL = rgb(122, 109, 102), rgb(214, 156, 138), rgb(150, 152, 156)


@functools.cache
def shipped(name, file):
    """A file of a shipped pack as it was when this was made, so that later work on that pack can't change this one."""
    return subprocess.check_output(["git", "show", f"{PARTS['packs']}:{PACKS}/unit-{name}/{file}"])


def shipped_level(name, level):
    listed = json.loads(shipped(name, "manifest.json"))
    own = listed["models"][name]["levels"][level]
    (a, n), (b, m) = own["corners"], own["indices"]
    v = np.frombuffer(shipped(name, "mesh.v"), CORNER)[a : a + n]
    faces = np.frombuffer(shipped(name, "mesh.i"), "<u2")[b : b + m].reshape(-1, 3).astype(int)
    hold = np.frombuffer(shipped(name, "skin.v"), "u1").reshape(-1, 2, 4)[a : a + n]
    return v, faces, hold


def shipped_paint(name):
    return np.asarray(Image.open(io.BytesIO(shipped(name, "paint.webp"))).convert("RGB"), float)


def sample(paint, uv):
    h, w = paint.shape[:2]
    x, y = np.clip(uv[:, 0] * w - 0.5, 0, w - 1.001), np.clip(uv[:, 1] * h - 0.5, 0, h - 1.001)
    i, j = x.astype(int), y.astype(int)
    s, t = (x - i)[:, None], (y - j)[:, None]
    top = paint[j, i] * (1 - s) + paint[j, i + 1] * s
    return top * (1 - t) + (paint[j + 1, i] * (1 - s) + paint[j + 1, i + 1] * s) * t


def shrink(paint, k):
    h, w = paint.shape[0] // k * k, paint.shape[1] // k * k
    return paint[:h, :w].reshape(h // k, k, w // k, k, -1).mean((1, 3))


def blur(a, r):
    """Three box means each way, which is close to a round one."""
    for axis in (0, 1):
        for _ in range(3):
            pad = [(0, 0)] * a.ndim
            pad[axis] = (r + 1, r)
            c = np.cumsum(np.pad(a, pad, "wrap"), axis)
            n = a.shape[axis]
            a = (np.take(c, range(2 * r + 1, 2 * r + 1 + n), axis) - np.take(c, range(n), axis)) / (2 * r + 1)
    return a


# The elephant

ALONG = np.array(PARTS["body"]["along"])
TRUNK_FROM = curve([(20.4, 21.7), (22, 20.9), (25, 19.6), (28, 19.9), (30.2, 21.3), (31.8, 23.5), (33.1, 25.8), (34.9, 27.4)])
TRUNK_TO = curve(PARTS["body"]["trunk"])


def shape(q, ear):
    """From the source's own places (x aside, y up, z ahead) to the pack's, one side of a standing elephant.
    `ear` is 1 on the ear."""
    x, y, z = q.T.copy()
    # The ear: longer, and laid back towards the shoulder.
    r = np.hypot(x - 4.3, z - 14.3)
    e = ear * smooth(r, 0, 2.5)
    turn = np.arctan2(x - 4.3, 14.3 - z) - np.radians(PARTS["body"]["ear_back"]) * e
    long = r * (1 + 0.24 * e)
    x, z = np.where(ear > 0, 4.3 + long * np.sin(turn), x), np.where(ear > 0, 14.3 - long * np.cos(turn), z)
    y = y + e * np.where(y < 25, (y - 25) * 0.16, 0)
    # An Asian elephant's back is highest in the middle, and its brow has two domes.
    y = y + (1 - ear) * smooth(y, 20, 27) * (0.9 * np.exp(-(((z + 1) / 5) ** 2)) - 0.8 * np.exp(-(((z - 8.5) / 2.6) ** 2)))
    y = y + (1 - ear) * 1.5 * smooth(y, 24, 28.5) * np.exp(-(((z - 16.8) / 2.4) ** 2)) * (0.72 + 0.4 * np.exp(-(((np.abs(x) - 1.5) / 0.9) ** 2)))
    # A deep belly, and a back broad enough for the load.
    trunk_of_body = smooth(np.abs(z), 11, 5) * (1 - ear)
    y = y - 1.9 * trunk_of_body * smooth(y, 17, 11) * smooth(y, 6, 9.6) * smooth(np.abs(z + 0.5), 7.5, 3)
    x = x * (1 + (1 - ear) * smooth(z, 11, 6) * (0.05 + 0.22 * smooth(y, 21, 27)))
    # A larger head.
    hold = np.where(ear > 0, z + (np.maximum(z, 14.3) - z) * smooth(r, 0, 1.5), z)
    big = 1 + 0.12 * smooth(hold, 11, 16)
    y = 22 + (y - 22) * big
    low = smooth(y, 12, 3) * smooth(np.abs(x), 0.5, 1.4) * (z < 12)
    ahead = np.interp(hold, ALONG[:, 0], ALONG[:, 1]) + (z - hold) * 1.05
    # Stouter legs, about the line down the middle of each.
    hind = z < 0
    middle = np.where(hind, np.interp(y, [0, 2, 8, 12], [-10.9, -10.9, -10, -9]), 8.4)
    foot = 1 + low * (0.26 + 0.10 * smooth(y, 2.4, 0.6))
    ahead = ahead + low * (z - middle) * (foot - 1) * 0.9
    aside = np.where(hind, 3.0, 2.95)
    wide = x * 1.06 * big + low * (np.abs(x) - aside) * (foot - 1) * np.sign(x)
    out = np.stack([wide, ahead, y * UP], 1)
    # The trunk, laid along its new line.
    way = smooth(z, 20.6, 23.6) * (1 - ear) * smooth(y, 16.6, 17.6)
    on = np.where(way > 0)[0]
    line, along, far = TRUNK_FROM
    k = ((q[on, None, [2]] - line[None, :, 0]) ** 2 + (q[on, None, [1]] - line[None, :, 1]) ** 2).argmin(1)
    off = (q[on, 1] - line[k, 1]) * along[k, 0] - (q[on, 2] - line[k, 0]) * along[k, 1]
    share = far[k] / far[-1]
    to, forth, reach = TRUNK_TO
    at = np.stack([np.interp(share * reach[-1], reach, c) for c in (*to.T, *forth.T)], 1)
    fat = 1.12 + 0.14 * smooth(share, 0.15, 0.5)
    laid = np.stack([q[on, 0] * fat, at[:, 0] - at[:, 3] * off * fat, (at[:, 1] + at[:, 2] * off * fat) * UP], 1)
    out[on] += (laid - out[on]) * way[on, None]
    out[:, 2] = np.maximum(out[:, 2], 0) + FLOOR
    trunk = np.zeros(len(q))
    trunk[on] = way[on] * np.maximum(share, 1e-3)
    return out, trunk


def step(p):
    """A slow walk's stance, every foot flat on the stone: how far ahead each part of the legs stands."""
    x, y, z = p.T
    leg = smooth(z, FLOOR + 13, FLOOR + 1.5) * smooth(np.abs(x), 0.5, 1.5)
    fore = y > -6
    ahead = np.where(fore, np.where(x > 0, *PARTS["body"]["fore"]), np.where(x > 0, *PARTS["body"]["hind"]))
    out = p.copy()
    out[:, 1] += leg * ahead
    return out


def sculpt():
    """The source's body, one side, in its own places, and what each vertex is part of."""
    data = np.load(HERE / "source.npz")
    p, faces, uv = data["p"] / 800, data["faces"].astype(int), data["uv"] / 65535
    skin = np.asarray(Image.open(io.BytesIO(data["skin"].tobytes())).convert("RGB"), float).mean(2)
    detail = np.clip(skin / blur(skin, 20), 0.35, 1.9)
    first, welded = weld(p, faces)
    q = p[first]
    label = pieces(len(q), welded)
    body = label[welded[:, 0]] == np.bincount(label).argmax()
    eye = ~body & (np.ptp(q[welded].reshape(-1, 9), axis=1) > 0)
    eye &= np.isin(label[welded[:, 0]], [k for k in np.unique(label) if np.ptp(q[label == k][:, 2]) < 1])
    paint = sample(detail[..., None], uv[first])[:, 0]
    # The ear is what the tip reaches without crossing the line where it leaves the head.
    x, y, z = q.T
    may = (x > 4.45) & (z < 14.6) & (np.abs((x - 4.4) - (14.5 - z) * 0.93) < 2.1 + 0.05 * (14.5 - z)) & (y > 17.4)
    use = welded[body & may[welded].all(1)]
    known = pieces(len(q), use)
    ear = (known == known[np.where(may, x, -99).argmax()]).astype(float)
    return q, welded, body, eye, ear, paint, (p, faces, uv, detail)


def hollows(p, faces, n):
    """How deep each vertex lies between its neighbours, over about its own size of triangle."""
    e = np.unique(np.sort(np.vstack([faces[:, [0, 1]], faces[:, [1, 2]], faces[:, [2, 0]]]), 1), axis=0)
    d = p[e[:, 1]] - p[e[:, 0]]
    long = np.linalg.norm(d, axis=1)
    a = (d * n[e[:, 0]]).sum(1) / np.maximum(long, 1e-6)
    b = -(d * n[e[:, 1]]).sum(1) / np.maximum(long, 1e-6)
    total, count = np.zeros(len(p)), np.zeros(len(p))
    for k, v in ((0, a), (1, b)):
        np.add.at(total, e[:, k], v)
        np.add.at(count, e[:, k], 1)
    deep = total / np.maximum(count, 1)
    for _ in range(2):
        near = np.zeros(len(p))
        np.add.at(near, e[:, 0], deep[e[:, 1]])
        np.add.at(near, e[:, 1], deep[e[:, 0]])
        deep = deep / 2 + near / np.maximum(count, 1) / 2
    return deep


def hide(q, p, n, ear, trunk, detail, deep):
    """The colour of the skin."""
    x, y, z = q.T
    c = HIDE * (np.clip(detail, 0.5, 1.6) ** 1.25)[:, None]
    c = c * (1 - 0.75 * np.clip(deep * 3.2, -0.22, 0.62))[:, None]
    patch = noise(p * 0.35) * 0.6 + noise(p * 0.9, 3) * 0.4
    c = c * (0.84 + 0.32 * patch)[:, None]
    # Dust on what faces the sky, and mud on the feet.
    c = c * (1 + 0.16 * smooth(n[:, 2], 0.1, 0.9))[:, None]
    c = c * (1 - 0.18 * smooth(p[:, 2] - FLOOR, 5, 0.3))[:, None] + rgb(12, 6, 0) * smooth(p[:, 2] - FLOOR, 5, 0.3)[:, None]
    # The rims of the ears and the front of the trunk have lost their grey in spots.
    spots = smooth(noise(p * 2.1, 5) * 0.6 + noise(p * 5, 6) * 0.4, 0.42, 0.62)
    edge = ear * smooth(np.hypot(x - 4.3, z - 14.3), 4.6, 7.4) + ear * 0.6 * smooth(y, 21, 18)
    face = 0.55 * smooth(z, 20, 23) * (trunk < 0.6) * smooth(y, 20, 22) * (1 - ear)
    pink = np.clip(edge + face + 0.7 * smooth(trunk, 0.8, 1), 0, 1) * np.maximum(0.25 + 0.75 * spots, 0.8 * edge)
    c = c + (PINK * np.clip(detail, 0.6, 1.3)[:, None] - c) * (0.85 * pink)[:, None]
    # Rings across the trunk.
    c = c * (1 - 0.16 * (trunk > 0.02) * smooth(np.sin(trunk * 120), 0.2, 0.9))[:, None]
    # The tail darkens to its hair.
    c = c * (1 - 0.5 * (np.abs(x) < 1.1) * (z < -12.9) * smooth(y, 11, 8))[:, None]
    # Eyelids are dark, and so is the open end of the trunk.
    lid = np.exp(-(((z - 18.8) ** 2 + (y - 23.8) ** 2) / 0.9)) * smooth(np.abs(x), 2.6, 3.2)
    c = c * (1 - 0.55 * lid)[:, None]
    # Five nails on a forefoot, four behind.
    fore = z > 0
    ahead, aside = z - np.where(fore, 8.2, -11.1), np.abs(x) - 2.95
    turn = np.degrees(np.arctan2(aside, ahead)) / np.where(fore, 32, 36) + np.where(fore, 0, 0.5)
    off = np.abs(turn - np.rint(turn)) * 2
    nail = (np.abs(turn) < 2.45) * (y < 1.7) * smooth(off**2 + ((y - 0.55) / 0.85) ** 2, 0.8, 0.55)
    nail = nail * (np.hypot(ahead, aside) > 1.5) * (y > 0.02)
    return c + (rgb(206, 186, 152) - c) * (0.9 * nail)[:, None]


# What it wears. Each shape: places, triangles, sheet places, and directions a corner.


class Cloth:
    """A sheet of the elephant's own shape, a little outside it."""

    def __init__(self, tree):
        self.tree = tree

    def outline(self, y, hem, off, n, middle=21.5):
        """Half a hoop over the back at `y`: `n` places from the ridge down to the hem."""
        pts = []
        for a in np.radians(np.linspace(0, 125, 60)):
            way = np.array([np.sin(a), 0, np.cos(a)])
            hit = self.tree.ray(np.array([0, y, middle]) + way * 25, -way)
            if hit[0] is not None:
                pts.append(np.array(hit[0][:]) + way * off)
        pts = np.array(pts)
        pts[0, 0] = 0
        # It spans the spine's ridge instead of making a tent of it.
        side = np.interp(5.0, pts[:, 0], pts[:, 2]) if pts[:, 0].max() > 5 else pts[-1, 2]
        pts[:, 2] = np.maximum(pts[:, 2], pts[0, 2] - (pts[0, 2] - side) * (pts[:, 0] / 5) ** 2)
        widest = pts[:, 0].argmax()
        # Cloth hangs straight from where the body is widest.
        pts[widest:, 0] = pts[widest, 0] + 0.02 * (pts[widest, 2] - pts[widest:, 2])
        pts = pts[pts[:, 2] > hem + 0.05]
        pts = np.vstack([pts, [pts[-1, 0], y, hem]])
        far = np.r_[0, np.cumsum(np.linalg.norm(np.diff(pts, axis=0), axis=1))]
        s = np.linspace(0, far[-1], n)
        return np.stack([np.interp(s, far, c) for c in pts.T], 1), far[-1]


def grid(rows):
    """Triangles over rows of places, with shares along and across."""
    rows = np.asarray(rows)
    m, n = rows.shape[:2]
    i, j = np.meshgrid(np.arange(m - 1), np.arange(n - 1), indexing="ij")
    k = (i * n + j).ravel()
    faces = np.vstack([np.stack([k, k + 1, k + n + 1], 1), np.stack([k, k + n + 1, k + n], 1)])
    share = np.stack(np.meshgrid(np.linspace(0, 1, m), np.linspace(0, 1, n), indexing="ij"), -1).reshape(-1, 2)
    return rows.reshape(-1, 3), faces, share[faces]


def facing(p, faces, uv, away):
    """Turn a sheet's triangles so that they face away from a point."""
    q = p[faces]
    n = np.cross(q[:, 1] - q[:, 0], q[:, 2] - q[:, 0])
    flip = (n * (q[:, 0] - away)).sum(1) > 0
    faces, uv = faces.copy(), uv.copy()
    faces[flip], uv[flip] = faces[flip][:, ::-1], uv[flip][:, ::-1]
    return p, faces, uv


def quilt(w, h, front=True):
    """The great cloth, from its front edge back and from the ridge down."""

    def paint(x, y):
        u, v = x * w, y * h
        c = np.repeat(MADDER[None], len(x), 0)
        # Stitched diamonds, puffed in the middle, a dull gold thread along the seams and a small knot where they cross.
        a, b = (u * 0.8 + v) / 2.3, (u * 0.8 - v) / 2.3
        da, db = np.abs(a - np.rint(a)), np.abs(b - np.rint(b))
        c = c * (0.62 + 0.56 * smooth(np.minimum(da, db), 0, 0.32))[:, None]
        c = c + (rgb(150, 92, 66) - c) * (0.6 * smooth(np.minimum(da, db), 0.05, 0.02))[:, None]
        c = np.where((np.hypot(da, db) < 0.1)[:, None], GOLD, c)
        edge = np.minimum(np.minimum(u, w - u), h - 1.1 - v)
        hem = h - 1.1 - v
        # Gold, then a band of teeth in wine and gold, then gold again.
        tooth = np.where(hem < np.minimum(u, w - u), u, v)
        teeth = np.abs((tooth / 0.95) % 1 - 0.5) * 2
        band = np.where((teeth > (edge - 0.45) / 0.85)[:, None], GOLD, WINE)
        c = np.where((edge < 1.75)[:, None], rgb(214, 174, 108), c)
        c = np.where((edge < 1.35)[:, None], band, c)
        c = np.where((edge < 0.42)[:, None], rgb(206, 164, 94), c)
        c = c * (1 - 0.25 * ((edge > 1.75) & (edge < 1.95)))[:, None]
        thread = 0.62 + 0.38 * np.abs(np.sin(u * 9))
        c = np.where((hem < 0)[:, None], np.where((u / 0.62 % 2 < 1)[:, None], MADDER * 0.9, GOLD) * thread[:, None], c)
        return c * (0.9 + 0.2 * noise(np.stack([u * 2, v * 2, 0 * u], 1), 8))[:, None]

    return paint


def headdress(x, y):
    """The brow cloth: `x` from the brow back, `y` from the middle to its edge."""
    c = np.repeat(MADDER[None], len(x), 0)
    ring = np.hypot((x - 0.5) * 2.2, y * 1.5)
    c = np.where((np.abs(ring - 0.62) < 0.1)[:, None], GOLD, c)
    c = np.where((ring < 0.28)[:, None], rgb(226, 188, 104), c)
    edge = np.minimum(np.minimum(x * 1.25, (1 - x) * 1.25), 1 - y)
    dots = np.sin(np.where(1 - y < np.minimum(x, 1 - x) * 1.25, x, y) * 44) > 0
    c = np.where((edge < 0.3)[:, None], np.where(dots[:, None], GOLD, WINE), c)
    c = np.where((edge < 0.11)[:, None], rgb(222, 180, 96), c)
    return c


def grain(tone, planks=1, irons=()):
    """Weathered timber: long grain along `x`, seams between planks across it, iron bands at `irons`."""

    def paint(x, y):
        k = np.floor(np.clip(y, 0, 0.9999) * planks)
        seam = np.abs(y * planks - np.rint(y * planks)) if planks > 1 else 1 + 0 * y
        streak = noise(np.stack([x * 5 + k * 7, y * 40, 0 * x], 1), 11) * 0.6 + noise(np.stack([x * 14, y * 90, k], 1), 12) * 0.4
        c = tone * (0.62 + 0.66 * streak)[:, None] * (0.9 + 0.2 * noise(np.stack([k, 0 * x, 0 * x], 1) * 3.7, 13))[:, None]
        c = np.where((seam < 0.07)[:, None], c * 0.32, c)
        for at in irons:
            c = np.where((np.abs(x - at) < 0.022)[:, None], rgb(150, 112, 62) * (0.7 + 0.5 * streak)[:, None], c)
        return c

    return paint


def plain(tone, rough=0.2, seed=20):
    def paint(x, y):
        return tone * (1 - rough / 2 + rough * noise(np.stack([x * 9, y * 9, 0 * x], 1), seed))[:, None]

    return paint


def banded(*tones):
    """Stripes along `x`."""

    def paint(x, y):
        k = np.minimum((x * len(tones)).astype(int), len(tones) - 1)
        return np.array(tones)[k] * (0.86 + 0.28 * np.abs(np.sin(y * 6 * np.pi)))[:, None]

    return paint


def ivory(x, y):
    c = IVORY * (1 - 0.3 * smooth(x, 0.25, 0))[:, None] * (0.93 + 0.14 * noise(np.stack([x * 6, y * 3, 0 * x], 1), 30))[:, None]
    ring = (x > 0.86) | (np.abs(x - 0.72) < 0.035) | (np.abs(x - 0.52) < 0.03)
    return np.where(ring[:, None], BRASS, c)


def wound(x, y):
    """A turban's folds."""
    fold = np.sin((y * 3 + x * 5) * 2 * np.pi)
    return rgb(244, 234, 210) * (0.74 + 0.26 * smooth(fold, -0.9, 0.2))[:, None]


class Build:
    def __init__(self):
        self.sheet = Sheet(1024)
        self.swatches = {}
        self.levels = [[], [], []]

    def swatch(self, name, w, h, paint):
        """A rectangle of the sheet painted from its own two shares."""
        spot = self.swatches[name] = np.zeros(4)

        def done(x, y):
            spot[:] = x, y, w, h
            # Three by three to a texel, so that no edge in a pattern is jagged.
            s, t = np.meshgrid((np.arange(3 * w) + 0.5) / (3 * w), (np.arange(3 * h) + 0.5) / (3 * h))
            fine = np.clip(paint(s.ravel(), t.ravel()), 0, 255).reshape(3 * h, 3 * w, 3)
            self.sheet.rgb[y : y + h, x : x + w] = shrink(fine, 3)
            self.sheet.full[y : y + h, x : x + w] = True

        self.sheet.ask(w, h, done)

    def on(self, name, uv):
        """Shares of a swatch, as places on the sheet once it is laid."""
        x, y, w, h = self.swatches[name]
        return np.clip(uv, 0, 1) * [w - 1, h - 1] + [x + 0.5, y + 0.5]

    def add(self, level, p, faces, uv, hold, n=None, gloss=20, flat=False, paint=None, hard=False, open=None):
        """One shape of a level. `hold` is a bone's name or its share of each vertex."""
        if isinstance(hold, str):
            name, hold = hold, np.zeros((len(p), len(BONES)))
            hold[:, B[name]] = 1
        if n is None:
            if flat:
                q = p[faces]
                n = np.repeat(unit(-np.cross(q[:, 1] - q[:, 0], q[:, 2] - q[:, 0]))[:, None], 3, 1)
            else:
                n = normals(p, faces)[faces]
        elif n.ndim == 2:
            n = n[faces]
        self.levels[level].append(dict(p=p, f=faces, uv=uv, n=n, hold=hold, gloss=gloss, paint=paint, hard=hard, open=open))


def swept(b, level, name, line, radius, sides, bone, flat=1.0, gloss=20, open=None):
    p, faces, uv = sweep(line, radius, sides, flat=flat)
    b.add(level, p, faces, uv, bone, paint=name, gloss=gloss, open=open)


def make_body(b):
    q, welded, body, eye, ear, detail, raw = sculpt()
    keep = [ear[:, None], detail[:, None], q]
    hq, hf, rows = half(q, welded[body], *keep)
    hear = (rows[:, 0] > 0.5).astype(float)
    hp, trunk = shape(hq, hear)
    hn = normals(hp, hf)
    hn[hq[:, 0] == 0, 0] = 0
    hn = unit(hn)
    deep = hollows(hp, hf, hn)
    x, y, z = hq.T
    # Hold on to the face, the ears' edges, the trunk and the feet.
    care = 0.18 + 0.5 * smooth(z, 14.5, 17) + 0.28 * (trunk > 0) + 0.25 * hear + 0.3 * smooth(y, 3, 1)
    care = np.clip(care + 0.5 * ((z < -13) & (y < 18)), 0, 1)
    fine = Near(hp, hf)
    # The eyeball fills its socket for the paint only.
    whole = Near(np.vstack([hp, shape(q, 0 * ear)[0]]), np.vstack([hf, welded[eye & (q[welded][:, :, 0] > 0).all(1)] + len(hp)]))
    low = reduce(hp, hf, PARTS["triangles"]["body"][0] / 2, keep=care)
    lows = [(low[0], low[1], unwrap(low[0], low[1], 62))]
    for target in PARTS["triangles"]["body"][1:]:
        hold = fine.read(lows[-1][0], care)[0]
        lows.append(reduce(*lows[-1][:2], target / 2, uv=lows[-1][2], keep=hold))
    raw_uv = raw[2]
    spots = place(b.sheet, *lows[0], PARTS["texels"]["body"])

    # The skin's own fine picture is read at the source's triangles, whose corners split where its unwrapping does.
    rp, rf = raw[0], raw[1]
    side = (rp[rf][:, :, 0] > -0.05).all(1)
    rf = rf[side]
    grain_tree = Near(rp, rf)

    def paint():
        lp, lf = lows[0][:2]

        def colour(tri, share):
            at = (lp[lf[tri]] * share[..., None]).sum(1)
            corner, s = whole.at(at)
            eyeball = corner[:, 0] >= len(hp)
            corner = np.where(eyeball[:, None], 0, corner)
            take = lambda v: (v[corner] * s.reshape(s.shape + (1,) * (v.ndim - 1))).sum(1)  # noqa: E731
            source = take(hq)
            tri2, s2 = grain_tree.at(source)
            uv = (raw_uv[tri2] * s2[..., None]).sum(1)
            bits = sample(raw[3][..., None], uv)[:, 0]
            c = hide(source, take(hp), take(hn), take(hear), take(trunk), bits, take(deep))
            return np.clip(np.where(eyeball[:, None], rgb(26, 16, 10), c), 0, 255)

        bake(b.sheet, spots, colour)

    b.bakes.append(paint)
    # The coarser levels read the same picture: move their places the way the finest one's went.
    b.follow.append((lows[0], spots, lows, "body"))
    for level, (p, faces, _) in enumerate(lows):
        p = p.copy()
        edge = rim(faces)
        p[edge, 0] = 0
        n, lear, ltrunk, lq = fine.read(p, hn, hear, trunk, hq)
        n = agreed(p, faces, unit(n))
        n[edge, 0] = 0
        n = unit(n)
        # The soles stay flat on the stone however few triangles are left.
        p[lq[:, 1] < 0.35, 2] = FLOOR
        hold = body_hold(lq, lear, ltrunk)
        m = len(p)
        other = np.arange(m) + m
        other[edge] = edge
        both = np.vstack([p, p * MIRROR])
        ff = np.vstack([faces, other[faces][:, ::-1]])
        swap = hold.copy()
        swap[:, [B["ear.left"], B["ear.right"]]] = hold[:, [B["ear.right"], B["ear.left"]]]
        nn = np.vstack([n[faces], (n * MIRROR)[faces][:, ::-1]])
        b.add(level, step(both), ff, ("body", level), np.vstack([hold, swap]), n=nn, gloss=26)
    skin = fine
    bare = Near(hp, hf[(hear[hf] < 0.5).all(1)])
    both = np.vstack([hp, hp * MIRROR])
    b.shell = (step(both), np.vstack([hf, hf[:, ::-1] + len(hp)]))
    return skin, bare


def agreed(p, faces, n):
    """The fine shape's directions, but for where the nearest of it was the far side of something thin."""
    own = normals(p, faces)
    return np.where(((own * n).sum(1) < 0.3)[:, None], own, n)


def body_hold(q, ear, trunk):
    x, y, z = q.T
    hold = np.zeros((len(q), len(BONES)))
    tail = (np.abs(x) < 1.1) * (z < -12.9) * smooth(y, 19.5, 16.5)
    feet = smooth(y, 11, 1.5) * (1 - tail) * smooth(np.abs(x), 0.4, 1.2)
    head = smooth(z, 9.5, 14.5) * smooth(y, 14, 18)
    head = np.maximum(head, ear)
    flap = ear * smooth(np.hypot(x - 4.3, z - 14.3), 0.2, 2.2)
    a, c, d = smooth(trunk, 0.04, 0.22), smooth(trunk, 0.32, 0.52), smooth(trunk, 0.62, 0.82)
    hold[:, B["tail"]] = tail
    hold[:, B["feet"]] = feet
    hold[:, B["trunk.base"]] = head * (a - c)
    hold[:, B["trunk.middle"]] = head * (c - d)
    hold[:, B["trunk.tip"]] = head * d
    hold[:, B["ear.left"]] = flap
    hold[:, B["head"]] = head * (1 - a) - flap
    hold[:, B["body"]] = 0
    hold = np.clip(hold, 0, 1)
    hold[:, B["body"]] = np.clip(1 - hold.sum(1), 0, 1)
    return hold


def make_clothes(b, skin, bare):
    s = PARTS["cloth"]
    drape = Cloth(bare)
    front, back, hem = s["front"], s["back"], s["hem"]
    wide = 0
    for level, (m, n) in enumerate(((11, 10), (8, 7), (5, 5))):
        rows, across = zip(*(drape.outline(y, hem, 0.42, n) for y in np.linspace(front, back, m)))
        rows = np.array(rows)
        wide = wide or float(np.mean(across))
        p, faces, uv = grid(rows)
        p, faces, uv = facing(p, faces, uv, np.array([0, (front + back) / 2, 21.5]))
        # Turned under at every free edge, so that it has a thickness and no gap shows beneath.
        edge = [rows[0], rows[:, -1], rows[-1][::-1]]
        lip = np.vstack([edge[0], edge[1][1:], edge[2][1:]])
        under = lip + (np.array([0, (front + back) / 2, 21.5]) - lip) * [0.075, 0.03, 0.0]
        lp, lf, luv = grid(np.stack([lip, under], 1))
        lp, lf, luv = facing(lp, lf, luv, lip.mean(0) * [0.45, 1, 1])
        for turn in (1, -1):
            f, u, lf2, lu2 = (faces, uv, lf, luv) if turn > 0 else (faces[:, ::-1], uv[:, ::-1], lf[:, ::-1], luv[:, ::-1])
            b.add(level, p * [turn, 1, 1], f, u, "body", paint="quilt", gloss=30)
            b.add(level, lp * [turn, 1, 1], lf2, lu2, "body", paint="wine")
        # Tassels at the hem.
        count = (7, 5, 0)[level]
        for k in range(count):
            y = front + (back - front) * (k + 0.5) / count
            x = np.interp(-y, -rows[:, -1, 1], rows[:, -1, 0])
            for turn in (1, -1):
                line = [(turn * x, y, hem + 0.25), (turn * x, y, hem - 0.55), (turn * x, y, hem - 1.7)]
                swept(b, level, "tassel", line, [0.16, 0.46, 0.36], (4, 3)[level], "body")
    b.swatch("quilt", int(abs(front - back) * 13), int(wide * 13), quilt(abs(front - back), wide))
    b.swatch("wine", 32, 8, plain(WINE))
    b.swatch("tassel", 24, 12, banded(rgb(150, 108, 48), GOLD, rgb(222, 178, 92)))

    # The brow cloth, on the skin of the head.
    for level, (m, n) in enumerate(((9, 6), (6, 4), (4, 3))):
        rows = []
        for t in np.linspace(0, 1, m):
            y = s["brow"][0] + (s["brow"][1] - s["brow"][0]) * t
            # Pointed at the brow, broad across the domes.
            broad = 3.7 * np.interp(t, [0, 0.12, 0.45, 1], [0.12, 0.5, 1, 0.86])
            row = []
            for w in np.linspace(0, 1, n):
                x = broad * w
                way = unit(np.array([x * 0.16, 0.75 * (1 - t) ** 1.5, 1.0]))
                aim = np.array([x, y, 34 - 7.2 * (1 - t) ** 2.1])
                hit = skin.ray(aim + way * 9, -way)
                assert hit[0] is not None
                row.append(np.array(hit[0][:]) + way * 0.34)
            rows.append(row)
        rows = np.array(rows)
        rows[:, 0, 0] = 0
        p, faces, uv = grid(rows)
        p, faces, uv = facing(p, faces, uv, np.array([0, 8, 24]))
        lip = np.vstack([rows[0][::1], rows[1:, -1], rows[-1][::-1][1:]])
        under = lip + unit(np.array([0, 8, 26]) - lip) * 0.6
        lp, lf, luv = grid(np.stack([lip, under], 1))
        lp, lf, luv = facing(lp, lf, luv, np.array([0, 8.5, 31]))
        for turn in (1, -1):
            f, u, lf2, lu2 = (faces, uv, lf, luv) if turn > 0 else (faces[:, ::-1], uv[:, ::-1], lf[:, ::-1], luv[:, ::-1])
            b.add(level, p * [turn, 1, 1], f, u, "head", paint="brow", gloss=30)
            b.add(level, lp * [turn, 1, 1], lf2, lu2, "head", paint="gilt")
        if level < 2:
            tip = rows[0, 0]
            swept(b, level, "tassel", [tip + [0, 0.1, 0.1], tip + [0, 0.42, -0.6], tip + [0, 0.6, -1.5]], [0.14, 0.4, 0.26], 5, "head")
    b.swatch("brow", 144, 80, headdress)
    b.swatch("gilt", 32, 8, plain(GOLD, 0.35))

    # Girths round the belly, and a breast strap from the cloth's front corners.
    for level, n in enumerate((20, 14, 9)):
        for y in s["girths"]:
            under = []
            for a in np.radians(np.linspace(96, 264, n)):
                way = np.array([np.sin(a), 0, np.cos(a)])
                under.append(on_skin(bare, np.array([0, y, 21.5]), way) + way * 0.24)
            swept_strap(b, level, np.array(under), 0.62, np.array([0, y, 21.5]), "body")
        loop = []
        for a in np.radians(np.linspace(-90, 90, n)):
            # Down across the shoulders and round in front of the chest.
            z = 24.5 - 5.4 * np.cos(a) ** 0.8
            way = np.array([np.sin(a), np.cos(a), 0])
            loop.append(on_skin(bare, np.array([0, front - 0.6, z]), way) + way * 0.28)
        swept_strap(b, level, np.array(loop), 0.55, None, "body")
        # A strap round the haunches, over the tail, and the hair at the tail's end.
        if level < 2:
            loop = []
            for a in np.radians(np.linspace(-84, 84, (12, 8)[level])):
                way = np.array([np.sin(a), -np.cos(a), 0])
                loop.append(on_skin(bare, np.array([0, back + 0.4, 25.0 + 1.6 * np.sin(a) ** 2]), way) + way * 0.26)
            swept_strap(b, level, np.array(loop), 0.5, None, "body")
            line = [(0, -20.55, 13.2), (0, -20.65, 11.9), (0, -20.55, 9.6)]
            swept(b, level, "hair", line, [0.3, 0.85, 0.08], (5, 4)[level], "tail")
    b.swatch("hair", 16, 8, plain(rgb(52, 42, 38), 0.6))
    b.swatch("strap", 96, 12, banded(*([GOLD, rgb(150, 100, 48), GOLD, MADDER * 0.9] * 5)))


def on_skin(bare, start, way):
    """Where a line out from the middle leaves the body, whose one modelled side stands for both."""
    side = np.array([-1.0 if way[0] < 0 else 1.0, 1, 1])
    return np.array(bare.ray(start * side + way * side * 25, -way * side)[0][:]) * side


def swept_strap(b, level, line, half_wide, about, bone):
    """A flat band along a line, its edges turned in to the skin."""
    away = unit(line - about) if about is not None else unit((line - line.mean(0)) * [1, 1, 0])
    if about is not None:
        side = np.broadcast_to([0.0, 1, 0], line.shape)
    else:
        side = unit(np.cross(np.gradient(line, axis=0), away))
    rows = np.stack(
        [line - side * half_wide - away * 0.45, line - side * half_wide, line + side * half_wide, line + side * half_wide - away * 0.45], 1
    )
    p, faces, uv = grid(rows)
    middle = np.repeat((line - away * 3)[:, None], 4, 1).reshape(-1, 3)
    q = p[faces]
    n = np.cross(q[:, 1] - q[:, 0], q[:, 2] - q[:, 0])
    flip = (n * (q[:, 0] - middle[faces[:, 0]])).sum(1) > 0
    faces[flip], uv[flip] = faces[flip][:, ::-1], uv[flip][:, ::-1]
    b.add(level, p, faces, uv, bone, paint="strap", gloss=60)


def make_tusks(b):
    line, _, _ = curve(PARTS["body"]["tusk"], 40)
    thick = np.interp(np.linspace(0, 1, 40), [0, 0.3, 0.75, 1], [0.86, 0.84, 0.66, 0.3])
    for level, (n, sides) in enumerate(((9, 8), (6, 6), (4, 4))):
        k = np.linspace(0, 39, n).astype(int)
        for turn in (1, -1):
            swept(b, level, "ivory", line[k] * [turn, 1, 1], thick[k], sides, "head", gloss=90)
    b.swatch("ivory", 96, 24, ivory)


def make_howdah(b):
    h = PARTS["howdah"]
    x, front, back, low, top = h["half_width"], h["front"], h["back"], h["low"], h["top"]
    middle = (front + back) / 2

    def timber(level, lo, hi, name="timber", both=False):
        for turn in (1, -1) if both else (1,):
            p, faces, uv = box(lo, hi)
            if turn < 0:
                p, faces, uv = p * MIRROR, faces[:, ::-1], uv[:, ::-1]
            size = uv.reshape(-1, 2).max(0) if name == "timber" else None
            uv = uv / size if size is not None else uv / np.maximum(uv.max(1, keepdims=True), 1e-9)
            if name == "timber":
                # Each beam takes its own strip of the grain.
                row = (len(b.levels[level]) * 5 % 8) / 8
                uv = np.stack([uv[..., 0], row + uv[..., 1] / 8.5], -1)
            b.add(level, p, faces, uv, "howdah", paint=name, flat=True, hard=True)

    for level in range(3):
        # Two stuffed rolls along the ribs and a pad between them carry the box.
        rolls = np.linspace(front + 0.9, back - 0.9, (9, 5, 3)[level])
        line = np.stack([0 * rolls + h["rolls"][0], rolls, 0 * rolls + h["rolls"][1]], 1)
        fat = np.full(len(rolls), 1.3)
        fat[[0, -1]] = 0.75
        for turn in (1, -1):
            swept(b, level, "leather", line * [turn, 1, 1], fat, (10, 7, 5)[level], "howdah", gloss=40)
        timber(level, (-h["rolls"][0], back + 0.5, low - 2.2), (h["rolls"][0], front - 0.5, low + 0.1), "leather")
        # Sills, floor and cushion.
        timber(level, (x - 0.75, back - 0.5, low - 0.2), (x + 0.45, front + 0.5, low + 0.75), both=True)
        timber(level, (-x, front - 0.6, low - 0.1), (x, front + 0.3, low + 0.65))
        timber(level, (-x, back - 0.3, low - 0.1), (x, back + 0.6, low + 0.65))
        timber(level, (-x + 0.3, back + 0.3, low + 0.2), (x - 0.3, front - 0.3, h["cushion"]), "cushion")
        # Walls of planks between posts, a heavy rail over them.
        timber(level, (x - 0.38, back, low + 0.7), (x, front, top - 0.5), "side", both=True)
        timber(level, (-x, front - 0.38, low + 0.7), (x, front, top - 0.5), "end")
        timber(level, (-x, back, low + 0.7), (x, back + 0.38, top - 0.5), "end")
        timber(level, (x - 0.5, back - 0.1, top - 0.62), (x + 0.3, front + 0.1, top), both=True)
        for y in (front, back):
            timber(level, (-x, y - 0.4, top - 0.62), (x, y + 0.4, top))
        if level < 2:
            for y in (front, back):
                timber(level, (x - 0.55, y - 0.55, low - 0.1), (x + 0.55, y + 0.55, top + 0.7), both=True)
        if level == 0:
            timber(level, (x - 0.3, middle - 0.42, low + 0.6), (x + 0.36, middle + 0.42, top - 0.4), both=True)
            # Lashings from the box down over the rolls.
            for y in (front - 2.2, middle, back + 2.2):
                timber(level, (x + 0.2, y - 0.4, low - 2.3), (x + 0.62, y + 0.4, low + 0.95), "leather", both=True)
        for y in (front, back) if level < 2 else ():
            for turn in (1, -1):
                knob = [(turn * x, y, top + 0.6), (turn * x, y, top + 0.95), (turn * x, y, top + 1.35), (turn * x, y, top + 1.6)]
                swept(b, level, "gilt", knob, [0.34, 0.62, 0.5, 0.12], (6, 4)[level], "howdah", gloss=110)
        if level < 2:
            # Red bolsters along the back, as in the painting.
            line = [(-x + 0.8, back + 1.2, h["cushion"] + 0.9), (0, back + 1.2, h["cushion"] + 1.0), (x - 0.8, back + 1.2, h["cushion"] + 0.9)]
            swept(b, level, "cushion", line, [0.9, 1.15, 0.9], (8, 5)[level], "howdah")
    b.swatch("timber", 128, 64, grain(TIMBER * 1.12))
    b.swatch("side", 160, 56, grain(TIMBER, 3, (0.25, 0.75)))
    b.swatch("end", 128, 56, grain(TIMBER, 3, (0.2, 0.8)))
    b.swatch("leather", 64, 32, plain(LEATHER, 0.6))
    b.swatch("cushion", 48, 48, plain(MADDER * 0.92, 0.35))


# The crew


def crewman(b, name, choose, to, colour, hold, targets, density, care):
    """A shipped rider, without his horse. `choose` takes each piece's own numbers and says whether it stays."""
    v, faces, held = shipped_level(name, 0)
    bone = held[:, 0][np.arange(len(v)), held[:, 1].argmax(1)]
    first, welded = weld(v["p"], faces)
    label = pieces(len(first), welded)
    own = label[welded]
    stay = np.zeros(len(faces), bool)
    for k in np.unique(label):
        mine = own[:, 0] == k
        if not mine.any():
            continue
        at = v["p"][faces[mine]].reshape(-1, 3)
        stay[mine] = choose(at.min(0), at.max(0), np.bincount(bone[faces[mine]].ravel()).argmax(), mine.sum())
    at = v["p"].astype(float)
    stay &= colour.keep(at[faces].mean(1), bone[faces[:, 0]])
    faces, welded = faces[stay], welded[stay]
    used, welded = np.unique(welded, return_inverse=True)
    welded = welded.reshape(-1, 3)
    source = at[first][used]
    p = to(source, held[first][used])
    # Corners to the sheet, at the scale he is drawn.
    paint = shrink(shipped_paint(name), 2)
    old = v["uv"][faces] / 65535.0
    size = np.array([paint.shape[1], paint.shape[0]])
    spots = place(b.sheet, p, welded, old * size / size.max(), density)

    def painted():
        def fill(tri, share):
            c = sample(paint, (old[tri] * share[..., None]).sum(1))
            return np.clip(colour(c, (source[welded[tri]] * share[..., None]).sum(1)), 0, 255)

        bake(b.sheet, spots, fill)

    b.bakes.append(painted)
    n = normals(p, welded)
    fine = Near(p, welded)
    lows = [(p, welded, old)]
    if len(welded) > targets[0]:
        lows = [reduce(p, welded, targets[0], uv=old, keep=care(source))]
    hold_fine = hold(held[first][used], source)
    for target in targets[1:]:
        lows.append(reduce(*lows[-1][:2], target, uv=lows[-1][2], keep=fine.read(lows[-1][0], care(source))[0]))
    key = f"crew.{name}"
    b.follow.append(((p, welded, old), spots, lows, key))
    for level, (lp, lf, _) in enumerate(lows):
        ln, lh = fine.read(lp, n, hold_fine)
        b.add(level, lp, lf, (key, level), lh, n=agreed(lp, lf, unit(ln)), gloss=30)
    return p


class Mahout:
    """The neck rider: the Horseman's rider with his armour off, one shoulder bare."""

    lean, girth = (-0.6, -1.0, -1.6), (2.6, 2.5, 2.7, 2.9, 1.0)

    scale = PARTS["crew"]["scale"]
    seat = np.array(PARTS["crew"]["mahout"])

    @staticmethod
    def keep(at, bone):
        return np.ones(len(at), bool)

    @staticmethod
    def choose(low, high, bone, count):
        if bone < 18 or bone in (30, 31):
            return False
        if bone == 20:
            # The helmet's crest reaches higher than his head.
            return high[2] < 43.2 and not (count < 60 and low[2] > 38)
        shield = bone == 22 and count > 150 and high[0] > 7
        crest = bone == 19 and count < 60 and high[2] > 40
        sword = low[0] < -6 and high[2] < 31 and count < 40 and low[2] > 24
        return not (shield or crest or sword)

    @classmethod
    def to(cls, p, held):
        p = bent(p, held)
        out = (p - [0, 0, 24.5]) * cls.scale
        # His knees are drawn in behind the ears.
        out[:, 0] *= 1 - 0.14 * smooth(p[:, 2], 26, 18)
        return out + cls.seat

    def __call__(self, c, at):
        light, vivid = c.mean(1), np.ptp(c, axis=1) / np.maximum(c.max(1), 1)
        x, y, z = at.T
        cloth = smooth(light, 105, 135) * smooth(vivid, 0.38, 0.26)
        skin = smooth(vivid, 0.3, 0.42) * (c[:, 0] > c[:, 2] * 1.35)
        bare = cloth * smooth(z - (32.0 + (x + 4.2) * 0.72), 0, 0.5) * (z < 39.5)
        shade = np.clip(light / 175, 0.45, 1.2)[:, None]
        brown = rgb(184, 126, 88)
        c = c + (brown * shade - c) * bare[:, None]
        c = c + (c * [1.12, 1.04, 0.98] - c) * (skin * (1 - bare))[:, None]
        hem = np.abs(z - (31.6 + (x + 4.2) * 0.72)) < 0.55
        c = np.where((hem & (cloth > 0.5) & (bare < 0.5) & (z > 30.6))[:, None], MADDER * 1.1 * shade, c)
        return c


def bent(p, held):
    """His right forearm, which held up a spear, comes down in front of him."""
    share = (held[:, 1] * np.isin(held[:, 0], (26, 27)) * (held[:, 1] > 0)).sum(1) / 255
    upper = (held[:, 1] * (held[:, 0] == 25)).sum(1) / 255
    out = p.copy()
    for part, about, turn in ((share, (-8.7, -2.2, 34.2), 78), (share + upper, (-4.6, -2.2, 36.4), 16)):
        a = np.radians(turn) * np.clip(part, 0, 1)
        y, z = out[:, 1] - about[1], out[:, 2] - about[2]
        out[:, 1] = about[1] + y * np.cos(a) + z * np.sin(a)
        out[:, 2] = about[2] - y * np.sin(a) + z * np.cos(a)
    return out


class Warrior:
    """The man in the howdah: the Cataphract's rider, his helmet, mail and red cloak as they are."""

    lean, girth = (-2.8, -2.4, -1.6), (4.3, 4.2, 3.9, 3.7, 1.4)

    scale = PARTS["crew"]["scale"]
    seat = np.array(PARTS["crew"]["warrior"])

    @staticmethod
    def keep(at, bone):
        # The box hides him from the knees down.
        return at[:, 2] > 22.4

    @staticmethod
    def choose(low, high, bone, count):
        return bone >= 18 and bone not in (30, 31)

    @classmethod
    def to(cls, p, held):
        out = (p - [0, 0, 24.5]) * cls.scale
        out[:, 0] *= 1 - 0.24 * smooth(p[:, 2], 30, 25)
        out[:, 1] *= 1 - 0.12 * smooth(p[:, 2], 30, 25)
        return out + cls.seat

    def __call__(self, c, at):
        light, vivid = c.mean(1), np.ptp(c, axis=1) / np.maximum(c.max(1), 1)
        skin = smooth(vivid, 0.3, 0.42) * (c[:, 0] > c[:, 2] * 1.35) * (c[:, 1] > c[:, 0] * 0.55)
        c = c * 1.12
        # The cloak's turned edges were left the colour of straw.
        x, y, z = at.T
        straw = smooth(y, -2.9, -3.4) * smooth(z, 38.2, 37.6) * (smooth(z, 36.5, 35.8) + smooth(np.abs(x), 2.2, 2.8) > 0.5) * (c[:, 0] < c[:, 1] * 1.7) * (np.abs(x) < 6.4) * (light > 60)
        c = c + (rgb(150, 48, 34) * np.clip(light / 120, 0.5, 1.2)[:, None] - c) * straw[:, None]
        # What the horse hid was left black: the inside of the cloak, and the lap.
        black = smooth(c.mean(1), 62, 34) * np.where(y < -1.6, smooth(z, 38.2, 37.6), smooth(z, 30.5, 29.5))
        c = c + (np.where((y < -1.6)[:, None], rgb(112, 32, 24), rgb(112, 106, 100)) - c) * black[:, None]
        c = c + (c * [1.16, 1.1, 1.06] - c) * skin[:, None]
        # His cloak is the madder of the cloths.
        red = smooth(c[:, 0], c[:, 1] * 1.9, c[:, 1] * 2.6) * (1 - skin)
        return c + (MADDER * np.clip(c[:, 0] / 140, 0.3, 1.3)[:, None] - c) * (0.85 * red)[:, None]


def make_crew(b):
    def head_first(p):
        # A thin arm goes first, and leaves its hand in the air.
        arms = smooth(np.abs(p[:, 0]), 4.2, 5.2) * smooth(p[:, 2], 27, 28.5)
        return np.clip(0.35 + np.maximum(0.5 * smooth(p[:, 2], 36, 39), 0.58 * arms), 0, 1)

    def hold(name):
        def shares(held, at):
            out = np.zeros((len(held), len(BONES)))
            arm = (held[:, 1] * np.isin(held[:, 0], (25, 26, 27))).sum(1) / 255
            out[:, B[name + ".arm"]], out[:, B[name]] = arm, 1 - arm
            return out

        return shares

    goal, texels = PARTS["triangles"], PARTS["texels"]["crew"]
    crewman(b, "horseman", Mahout.choose, Mahout.to, Mahout(), hold("mahout"), goal["mahout"], texels, head_first)
    crewman(b, "cataphract", Warrior.choose, Warrior.to, Warrior(), hold("warrior"), goal["warrior"], texels, head_first)

    # Their packs leave out what a horse, a saddle or a shield hid. Something of the right colour fills them inside, so that
    # no slit in the clothes shows an empty shell.
    for who, name, bone, tall in ((Mahout, "flesh", "mahout", (25.5, 38.4)), (Warrior, "robe", "warrior", (24.0, 38.0))):
        z = np.linspace(*tall, 5)
        core = np.stack([0 * z - 0.2, np.interp(z, [24, 31, 38], who.lean), z], 1)
        core = (core - [0, 0, 24.5]) * who.scale + who.seat
        for level, sides in enumerate((8, 6, 5)):
            wide = np.array(who.girth) * who.scale
            swept(b, level, name, core[:: 1 if level < 2 else 2], wide[:: 1 if level < 2 else 2], sides, bone, flat=0.62, open=0.6)
    b.swatch("flesh", 16, 16, plain(rgb(160, 108, 76)))
    b.swatch("robe", 16, 16, plain(rgb(128, 40, 28)))

    k = Mahout.scale
    head = (np.array([-0.2, -1.35, 0]) - [0, 0, 24.5]) * k + Mahout.seat
    for level, sides in enumerate((10, 7, 5)):
        rings = [(41.0, 1.6), (41.35, 2.42), (42.0, 2.72), (42.75, 2.6), (43.4, 1.95), (43.85, 0.9), (43.95, 0.1)]
        rings = rings if level == 0 else rings[1:-1:2] + rings[-1:] if level == 1 else [rings[1], rings[3], rings[5]]
        line = [head + [0, -0.06 * (z - 41), z * k] for z, _ in rings]
        p, faces, uv = sweep(line, [r * k for _, r in rings], sides, up=(0, 1, 0), flat=1.1)
        b.add(level, p, faces, uv, "mahout", paint="turban")
    b.swatch("turban", 48, 48, wound)

    # The goad: a rod with a spike and a hook.
    grip = Mahout.to(np.array([[-9.7, 0.25, 38.1]]), np.array([[[27, 0, 0, 0], [255, 0, 0, 0]]]))[0]
    way = unit(np.array([0.22, 0.93, 0.34]))
    for level, sides in enumerate((6, 4, 3)):
        swept(b, level, "rod", [grip - way * 2.0, grip + way * 5.0], 0.25, sides, "mahout.arm")
        if level < 2:
            end = grip + way * 5.0
            swept(b, level, "steel", [end - way * 0.4, end + way * 0.6, end + way * 2.2], [0.4, 0.36, 0.03], sides, "mahout.arm", gloss=150)
            hook = [end, end + [0, 0.5, -0.75], end + [0, 0.2, -1.55], end + [0, -0.6, -1.75]]
            swept(b, level, "steel", hook, [0.28, 0.27, 0.22, 0.05], (5, 3)[level], "mahout.arm", gloss=150)
    b.swatch("rod", 48, 12, grain(rgb(112, 66, 38)))
    b.swatch("steel", 32, 16, plain(STEEL * 1.1, 0.3))

    # His spear stands on the howdah's floor and leans out through his hand.
    hand = Warrior.to(np.array([[-9.0, 2.7, 36.4]]), np.zeros((1, 2, 4)))[0]
    foot = np.array(PARTS["crew"]["spear_foot"])
    way = unit(hand - foot)
    top = foot + way * ((PARTS["crew"]["spear_top"] - foot[2]) / way[2])
    neck = top - way * 3.0
    for level, sides in enumerate((6, 4, 3)):
        swept(b, level, "rod", [foot, (foot + neck) / 2, neck], 0.24, sides, "warrior.arm")
        swept(b, level, "gilt", [neck - way * 0.9, neck + way * 0.2], 0.36, sides, "warrior.arm", gloss=110)
        swept(b, level, "steel", [neck, neck + way * 0.9, top], [0.2, 0.72, 0.03], (6, 4, 4)[level], "warrior.arm", flat=0.45, gloss=150)


def make_stone(b):
    """The stone it stands on, as it was."""
    paint = shipped_paint("elephant")
    size = np.array([paint.shape[1], paint.shape[0]])
    spots, parts = [], []
    for level in range(2):
        v, faces, held = shipped_level("elephant", level)
        mine = (held[:, 0, 0] == 0) & (held[:, 1, 0] == 255)
        faces = faces[mine[faces].all(1)]
        used, faces = np.unique(faces, return_inverse=True)
        parts.append((v[used], faces.reshape(-1, 3)))
        spots.append(v[used]["uv"] / 65535.0 * size)
    low = np.floor(np.min([s.min(0) for s in spots], 0)).astype(int) - 2
    high = np.ceil(np.max([s.max(0) for s in spots], 0)).astype(int) + 2
    low, high = np.maximum(low, 0), np.minimum(high, size)
    at = np.zeros(2)

    def done(x, y):
        at[:] = x, y
        w, h = high - low
        b.sheet.rgb[y : y + h, x : x + w] = paint[low[1] : high[1], low[0] : high[0]]
        b.sheet.full[y : y + h, x : x + w] = True

    b.sheet.ask(*(high - low), done)
    b.stone = [(v, faces, spots[k], low, at) for k, (v, faces) in enumerate(parts)]


# Light, motion and the pack


def openness(p, n, tree, rays):
    """How much of the sky each corner sees, from 0 to 1, weighed towards what it faces."""
    k = np.arange(rays) + 0.5
    z, a = 1 - k / rays, k * np.pi * (1 + 5**0.5)
    sky = np.stack([np.cos(a) * np.sqrt(1 - z * z), np.sin(a) * np.sqrt(1 - z * z), z], 1)
    # Corners that differ only in their paint see the same sky.
    _, first, same = np.unique(np.c_[p.round(3), n.round(1)], axis=0, return_index=True, return_inverse=True)
    out = np.zeros(len(first))
    for i, (at, way) in enumerate(zip(p[first], n[first])):
        dirs = np.where(((sky @ way) < 0)[:, None], sky - 2 * (sky @ way)[:, None] * way, sky)
        weight = dirs @ way + 0.05
        free = [w for d, w in zip(dirs, weight) if tree.ray(at + way * 0.12 + d * 0.05, d, 14)[0] is None]
        out[i] = sum(free) / weight.sum()
    return out[same.ravel()]


def turned(axis, degrees, about=(0, 0, 0), shift=(0, 0, 0)):
    """A 4x4 turn about a line through a place. x: nose down for a positive turn; y: over to the west; z: to the west."""
    a = np.radians(degrees)
    c, s = np.cos(a), np.sin(a)
    i, j = {"x": (1, 2), "y": (2, 0), "z": (0, 1)}[axis]
    m = np.eye(4)
    m[i, i] = m[j, j] = c
    m[i, j], m[j, i] = s, -s
    about = np.asarray(about, float)
    m[:3, 3] = about - m[:3, :3] @ about + shift
    return m


def poses():
    joints = {k: np.array(v) for k, v in PARTS["joints"].items()}
    still = np.eye(4)

    def pose(body=still, feet=still, **turns):
        """Every bone from its parent. A turn is (axis, degrees) pairs about its joint."""

        def own(name):
            m = np.eye(4)
            for axis, degrees in turns.get(name.replace(".", "_"), ()):
                m = m @ turned(axis, degrees, joints[name])
            return m

        at = {"stone": still, "feet": feet, "body": body}
        for name, parent in PARTS["parents"].items():
            at[name] = at[parent] @ own(name)
        return np.stack([at[name][:3] for name in BONES])

    def between(t, times, values):
        """Smooth through the values, still at each."""
        k = int(np.clip(np.searchsorted(times, t, "right") - 1, 0, len(times) - 2))
        s = smooth(t, times[k], times[k + 1])
        return values[k] * (1 - s) + values[k + 1] * s

    rows = [pose()]
    strike, fall = PARTS["clips"]["strike"], PARTS["clips"]["fall"]
    # It gathers itself, drives forward with its tusks, and settles. The feet never leave the stone.
    at = [0, 0.2, strike["hit"], 0.55, 1]
    for t in np.linspace(0, 1, strike["count"]):
        ahead = between(t, at, [0, -0.75, 1.5, 0.9, 0])
        down = between(t, at, [0, -0.35, -0.1, -0.05, 0])
        nod = between(t, at, [0, 9, -13, -6, 0])
        flare = between(t, at, [0, -4, 24, 14, 0])
        curl = between(t, at, [0, 10, -13, -5, 0])
        body = turned("x", between(t, at, [0, 1.2, -1.6, -0.6, 0]), (0, -6, 14), (0, ahead, down))
        rows.append(
            pose(
                body,
                head=[("x", nod)],
                ear_left=[("z", -flare)],
                ear_right=[("z", flare)],
                trunk_base=[("x", curl)],
                trunk_middle=[("x", curl)],
                trunk_tip=[("x", curl * 1.3)],
                tail=[("x", between(t, at, [0, 6, -26, -10, 0]))],
                mahout=[("x", between(t, at, [0, -4, 7, 3, 0]))],
                mahout_arm=[("x", between(t, at, [0, -16, 24, 8, 0]))],
                warrior=[("x", between(t, at, [0, -4, 7, 3, 0]))],
                warrior_arm=[("x", between(t, at, [0, -7, 9, 4, 0]))],
            )
        )
    # It rolls over onto its side, all of a piece, as the other packs' figures do.
    for m in np.array(fall["path"]):
        body = turned("y", m[0], shift=(m[1], 0, m[2]))
        rows.append(pose(body, body, head=[("x", 0.12 * m[0])], trunk_base=[("x", 0.1 * m[0])], tail=[("x", -0.1 * m[0])]))
    return np.array(rows)


def shares(hold):
    """Four bones a corner and their shares of 255."""
    order = np.argsort(-hold, 1, kind="stable")[:, :4]
    part = np.take_along_axis(hold, order, 1)
    part = part / part.sum(1, keepdims=True) * 255
    whole = np.floor(part).astype(int)
    left = 255 - whole.sum(1)
    rank = np.argsort(np.argsort(-(part - whole), 1, kind="stable"), 1, kind="stable")
    whole += rank < left[:, None]
    order = np.where(whole > 0, order, 0)
    return np.hstack([order, whole]).astype("u1")


def follow(b):
    """Give the coarser levels of a baked shape their places on the sheet, found by the finest level's unwrapping."""
    spots = {}
    for job in b.follow:
        base, fine, lows, key = job
        # Each corner lies in some fine triangle's old picture; carry it over by that triangle's own turn and scale.
        old, new = base[2], fine
        flat = np.concatenate([old, np.zeros(old.shape[:2] + (1,))], -1).reshape(-1, 3)
        tree = Near(flat, np.arange(len(flat)).reshape(-1, 3))
        for level, (_, faces, uv) in enumerate(lows):
            if uv is base[2]:
                spots[key, level] = fine
                continue
            at = uv.reshape(-1, 3, 2)
            # A whole triangle goes with one island: the one under its middle.
            own = islands(old)
            tri, _ = tree.at(np.c_[at.mean(1), np.zeros(len(at))])
            island = own[tri[:, 0] // 3]
            out = np.zeros_like(at)
            for k in np.unique(island):
                src, dst = old[own == k].reshape(-1, 2), new[own == k].reshape(-1, 2)
                m = np.linalg.lstsq(np.c_[src, np.ones(len(src))], dst, rcond=None)[0]
                lo, hi = dst.min(0), dst.max(0)
                mine = island == k
                out[mine] = np.clip(np.c_[at[mine].reshape(-1, 2), np.ones(mine.sum() * 3)] @ m, lo, hi).reshape(-1, 3, 2)
            spots[key, level] = out
    return spots


def write(b, folder):
    b.sheet.lay()
    b.sheet.jobs.clear()
    for paint in b.bakes:
        paint()
    b.sheet.spread()
    size = np.array([b.sheet.wide, b.sheet.high])
    spots = follow(b)
    out = {name: bytearray() for name in ("mesh.v", "mesh.i", "skin.v")}
    levels, report = [], []
    high = reach = 0
    for level, parts in enumerate(b.levels):
        v, stone_faces, stone_uv, low, at = b.stone[min(level, 1)]
        corners, holds, faces, start = [v.copy()], [np.tile(np.array([0, 0, 0, 0, 255, 0, 0, 0], "u1"), (len(v), 1))], [stone_faces], len(v)
        corners[0]["uv"] = np.rint((stone_uv - low + at) / size * 65535)
        everything = [(v["p"].astype(float), stone_faces)] + [(q["p"], q["f"]) for q in parts]
        offset = np.cumsum([0] + [len(p) for p, _ in everything])
        solid = Near(np.vstack([p for p, _ in everything]), np.vstack([f + o for (_, f), o in zip(everything, offset)]))
        flat = count = 0
        for q in parts:
            uv = spots[q["uv"][0], q["uv"][1]] if isinstance(q["uv"], tuple) else b.on(q["paint"], q["uv"])
            if isinstance(q["uv"], tuple) and len(uv) * 2 == len(q["f"]):
                uv = np.concatenate([uv, uv[:, ::-1]])
            raw = np.zeros(q["f"].size, CORNER)
            raw["p"] = q["p"][q["f"]].reshape(-1, 3)
            raw["n"][:, :3] = np.rint(unit(q["n"].reshape(-1, 3)) * 127)
            raw["uv"] = np.rint(np.clip(uv.reshape(-1, 2) / size, 0, 1) * 65535)
            raw["extra"][:, 1] = q["gloss"]
            hold = shares(q["hold"])[q["f"].ravel()]
            _, first, same = np.unique(np.c_[raw.view("u1").reshape(len(raw), -1), hold], axis=0, return_index=True, return_inverse=True)
            order = np.argsort(first)
            back = np.argsort(order)
            raw, hold = raw[first[order]], hold[first[order]]
            # What fills a man inside is lit as the clothes it stands in for.
            seen = q["open"] or openness(raw["p"].astype(float), unit(raw["n"][:, :3].astype(float)), solid, RAYS)
            if isinstance(q["uv"], tuple) and q["uv"][0].startswith("crew."):
                seen = np.maximum(seen, 0.38)
            raw["n"][:, 3] = np.rint(127 * np.clip(0.2 + 0.95 * seen, 0, 1))
            tris = back[same.ravel()].reshape(-1, 3)
            solid_area = np.linalg.norm(np.cross(*(raw["p"][tris][:, k] - raw["p"][tris][:, 0] for k in (1, 2))), axis=1)
            tris = tris[solid_area > 1e-7]
            corners.append(raw), holds.append(hold), faces.append(tris + start)
            start += len(raw)
            if not q["hard"]:
                count += len(tris)
                flat += (np.ptp(raw["n"][tris][..., :3].astype(int), axis=1).max(1) <= 2).sum()
        corners, holds, faces = np.concatenate(corners), np.vstack(holds), np.vstack(faces)
        assert start < 65536
        levels.append(
            {
                "corners": [len(out["mesh.v"]) // CORNER.itemsize, len(corners)],
                "indices": [len(out["mesh.i"]) // 2, faces.size],
            }
        )
        out["mesh.v"] += corners.tobytes()
        out["mesh.i"] += faces.astype("<u2").tobytes()
        out["skin.v"] += holds.tobytes()
        high = max(high, float(corners["p"][:, 2].max()))
        reach = max(reach, float(np.hypot(*corners["p"][:, :2].T).max()))
        report.append(f"level {level}: {len(faces)} triangles, {len(corners)} corners, {flat / count:.1%} flat")
    bend = poses()
    out["poses.f32"] = bend.astype("<f4").tobytes()
    picture = io.BytesIO()
    Image.fromarray(np.rint(np.clip(b.sheet.rgb, 0, 255)).astype("u1")).save(picture, "WEBP", quality=88, method=6)
    out["paint.webp"] = picture.getvalue()
    strike, fall = PARTS["clips"]["strike"], PARTS["clips"]["fall"]
    manifest = {
        "base": {"high": FLOOR, "radius": 20.0, "rest": -0.8},
        "bones": len(BONES),
        "clips": {
            "fall": {"count": len(fall["path"]), "first": 1 + strike["count"], "seconds": fall["seconds"]},
            "strike": {"count": strike["count"], "first": 1, "hit": strike["hit"], "seconds": strike["seconds"]},
        },
        "format": 1,
        "models": {"elephant": {"high": round(high, 3), "levels": levels, "radius": round(reach, 3)}},
        "paint": {"quality": 88, "size": [b.sheet.wide, b.sheet.high]},
        "poses": len(bend),
        "sha256": {name: hashlib.sha256(data).hexdigest() for name, data in sorted(out.items())},
    }
    folder.mkdir(parents=True, exist_ok=True)
    for name, data in out.items():
        (folder / name).write_bytes(data)
    (folder / "manifest.json").write_text(json.dumps(manifest, sort_keys=True) + "\n")
    print("\n".join(report), f"\nsheet {size}, {sum(map(len, out.values()))} bytes, high {high:.2f}, reach {reach:.2f}")


def main():
    for ob in list(bpy.data.objects):
        bpy.data.objects.remove(ob)
    b = Build()
    b.bakes, b.follow = [], []
    skin, bare = make_body(b)
    make_tusks(b)
    make_clothes(b, skin, bare)
    make_howdah(b)
    make_crew(b)
    make_stone(b)
    after = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    write(b, Path(after[0]) if after else Path(PACKS) / "unit-elephant")


main()
