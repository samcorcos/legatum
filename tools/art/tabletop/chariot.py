"""Builds `assets/tabletop/unit-chariot`, Egypt's Chariot Archer on the 3D map (#3476).

    blender -b --factory-startup --python-exit-code 1 -P tools/art/tabletop/chariot.py [-- <folder>]

Blender 4.0.2 with its NumPy and Pillow. The horses come from the shipped Horseman pack, the crew from the shipped
Archer; everything else is made here, except the stone and the fall. Those come from the first Elephant, which has since been
rebuilt (#3499), so its six files are read from Git at the commit in PINNED: this needs a clone whose history reaches it, not a
shallow one. What the piece has to look like: chariot-parts.json.

A pack is left-handed: x east, y south, z up, and this team faces +y. Triangles run counter-clockwise from outside, so
their cross product points inward.
"""
import hashlib
import io
import json
import math
import subprocess
import sys
from pathlib import Path

import bpy
import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree
from PIL import Image

ROOT = Path(__file__).resolve().parents[3]
PACKS = ROOT / "assets/tabletop"
CORNER = np.dtype([("p", "<f4", 3), ("n", "i1", 4), ("uv", "<u2", 2), ("extra", "u1", 4)])
HOLD = np.dtype([("bones", "u1", 4), ("shares", "u1", 4)])
SHEET = 768
QUALITY = 86
STONE = 2.772
# How the SHA-256 of each `mesh.v` and `poses.f32` begins, so that the piece numbers and the rows below still mean the same.
SOURCES = {"horseman": ("230bd326", "34b57d73"), "archer": ("76999d92", "531db7ba"), "elephant": ("60b1fb9e", "d65b2081")}
# The packs read from Git as they were at a commit, not from the folder.
PINNED = {"elephant": "6425f1a9e553733203d3432a723179bf9c7c253f"}

# The bones, fewer than 20: the renderer reads 20 to 25 as a person on foot and 32 as a rider.
BONES = ("stone team chest head arm forearm hand draw_arm draw_forearm draw_hand bow bow_top bow_foot string_top "
         "string_foot arrow driver head_left head_right").split()
B = {name: i for i, name in enumerate(BONES)}
# The Archer's own bones, as shares of these.
ARCHER = {1: "team", 2: ("team", 0.6, "chest", 0.4), 3: ("team", 0.25, "chest", 0.75), 4: "chest", 5: ("chest", 0.5, "head", 0.5),
          6: "head", 7: "arm", 8: "forearm", 9: "hand", 13: "draw_arm", 14: "draw_forearm", 15: "draw_hand", 19: "bow",
          20: "bow_top", 21: "bow_foot", 22: "string_top", 23: "string_foot", 24: "arrow"}

HORSE, CREW = 0.58, 0.49
# Everything on the stone is built at one size and then made this much bigger. The stone keeps its own.
# The map hangs a chariot's flag just over 27 units (`pieceHeight` in app/src/map/tableMarks.ts): heads stay under it, the bow beside it.
BIGGER = 1.10
# The bow is drawn longer and thicker than life, or it can't be seen at the size the map is played at.
LONGER, THICKER = 1.5, (0.20, 0.42, 0.62)
# Between orders the Archer stands turned out over the open side of the car, so that the bow is seen against the ground and not
# against the crew. For the shot he turns to the front, where the bow leans in toward the driver to clear the horses' plumes.
# Degrees: his feet and hips, which stay; his upper body; how far the bow leans.
FEET_AT, WATCHES, SHOOTS = 50, (100, -20), (0, 38)
# The game sends the arrow off 0.35 of the way through a shot (CONTACT in app/src/map/unitPoses.ts): a whole row of the clip.
# He starts to turn back at the last row, when the bow has risen clear of the wheel.
ROWS, LOOSES, BACK = 61, 21, 46
# The pose of the Archer's own shot in which the next arrow is on the string.
NOCKED = 56
# Every second pose of the Archer's shot is played. Where his draw arm would turn more than 70 degrees from one to the next, as he
# has loosed and as he takes the next arrow, the arm and what it holds lag a pose or two of his behind the rest.
LAGS = {6: 5, 8: 6, 38: 37}
HORSES = {"left": (-4.9, 6.2), "right": (4.9, 6.2)}
FLOOR = 8.2
RADIUS = 4.9
AXLE = np.array([0, -12.3, STONE + RADIUS])
WHEEL = 6.9


def srgb(*c):
    return np.array(c, float)


COLOURS = {
    "gold": srgb(204, 146, 58), "tan": srgb(186, 130, 66), "oak": srgb(168, 112, 58), "wood": srgb(120, 72, 38), "red": srgb(146, 48, 34),
    "leather": srgb(98, 46, 30), "rein": srgb(112, 44, 30), "linen": srgb(230, 216, 186), "blue": srgb(50, 82, 128),
    "bronze": srgb(176, 122, 56), "flights": srgb(226, 216, 196), "dark": srgb(52, 32, 22),
}


# ---- sources ----

class Source:
    """The finest copy of a shipped model, welded, with its pieces and its paint."""

    def __init__(self, name):
        files = {file: self.read(name, file) for file in ("manifest.json", "mesh.v", "mesh.i", "skin.v", "poses.f32", "paint.webp")}
        for file, known in zip(("mesh.v", "poses.f32"), SOURCES[name]):
            if not hashlib.sha256(files[file]).hexdigest().startswith(known):
                raise SystemExit(f"{file} of unit-{name} has changed: check the piece numbers and the rows in this script")
        self.listed = json.loads(files["manifest.json"])
        corners, holds = np.frombuffer(files["mesh.v"], CORNER), np.frombuffer(files["skin.v"], HOLD)
        index = np.frombuffer(files["mesh.i"], "<u2")
        self.paint = np.asarray(Image.open(io.BytesIO(files["paint.webp"])).convert("RGB")).astype(np.float32)
        self.poses = np.frombuffer(files["poses.f32"], "<f4").reshape(-1, self.listed["bones"], 3, 4).astype(float)
        self.levels = []
        for level in next(iter(self.listed["models"].values()))["levels"]:
            (a, n), (i, k) = level["corners"], level["indices"]
            self.levels.append((corners[a:a + n], holds[a:a + n], index[i:i + k].reshape(-1, 3).astype(int)))
        c, h, t = self.levels[0]
        spots, one, weld = np.unique(np.round(c["p"], 3), axis=0, return_index=True, return_inverse=True)
        weld = weld.ravel()
        # Two things that only touch stay apart: the arrow's nock sits on the string, and leaves it.
        other = h["bones"][:, 0] != h["bones"][one[weld], 0]
        if other.any():
            touching, own = np.unique(np.c_[weld[other], h["bones"][other, 0]], axis=0, return_inverse=True)
            weld[other] = len(spots) + own.ravel()
            spots = np.concatenate([spots, spots[touching[:, 0]]])
        tris = weld[t]
        piece = np.arange(len(spots))
        while True:
            low, after = piece[tris].min(1), piece.copy()
            for k in range(3):
                np.minimum.at(after, tris[:, k], low)
            if (after == piece).all():
                break
            piece = after
        self.p, self.t, self.piece = spots.astype(float), tris, piece[tris[:, 0]]
        self.uv = c["uv"][t] / 65535.0
        self.bones, self.shares = np.zeros((len(spots), 4), int), np.zeros((len(spots), 4))
        self.bones[weld], self.shares[weld] = h["bones"], h["shares"] / 255.0

    @staticmethod
    def read(name, file):
        place = f"assets/tabletop/unit-{name}/{file}"
        if name not in PINNED:
            return (ROOT / place).read_bytes()
        got = subprocess.run(["git", "-C", str(ROOT), "show", f"{PINNED[name]}:{place}"], capture_output=True)
        if got.returncode:
            raise SystemExit(f"{place} can't be read at {PINNED[name]}. A shallow clone lacks it: run git fetch --unshallow\n{got.stderr.decode()}")
        return got.stdout

    def take(self, pieces, colour=None):
        keep = np.isin(self.piece, pieces)
        used, t = np.unique(self.t[keep], return_inverse=True)
        return Part(self.p[used], t.reshape(-1, 3), self.uv[keep], self.paint, colour, self.bones[used], self.shares[used])

    def posed(self, part, row, change=None):
        """The points of a part of this source in one of its poses."""
        m = self.poses[row].copy() if isinstance(row, int) else row
        w = (m[part.bones] * part.shares[:, :, None, None]).sum(1)
        return np.einsum("nij,nj->ni", w[:, :, :3], part.p) + w[:, :, 3]


class Part:
    """Welded points, triangles, a place on `image` for each corner, and what holds each point."""

    def __init__(self, p, t, uv, image, colour=None, bones=None, shares=None):
        self.p, self.t, self.uv = np.asarray(p, float), np.asarray(t, int), np.asarray(uv, float)
        self.image, self.colour, self.bones, self.shares = image, colour, bones, shares

    def tree(self):
        return BVHTree.FromPolygons([Vector(v) for v in self.p.tolist()], self.t.tolist())


# ---- one level of the model ----

class Model:
    """Gathers triangles with a place on the finished sheet, a crease angle, a gloss and holds."""

    def __init__(self, level):
        self.level = level
        self.p, self.t, self.uv, self.crease, self.gloss, self.own, self.holds = [], [], [], [], [], [], []
        self.count = 0

    def sides(self, *by_level):
        return by_level[self.level]

    def add(self, p, t, uv, holds, crease=50, gloss=0, own=0):
        """`holds` is a bone's name, or a row of shares over all the bones for each point."""
        p, t = np.asarray(p, float), np.asarray(t, int).reshape(-1, 3)
        if isinstance(holds, str):
            row = np.zeros(len(BONES))
            row[B[holds]] = 1
            holds = np.tile(row, (len(p), 1))
        self.p.append(p)
        self.t.append(t + self.count)
        self.uv.append(np.asarray(uv, float).reshape(-1, 3, 2))
        self.holds.append(np.asarray(holds, float))
        # The smaller copies bend smoothly over more, which also shares more corners.
        self.crease.append(np.full(len(t), max(crease, self.sides(62, 80, 110))))
        self.gloss.append(np.full(len(t), gloss))
        self.own.append(np.broadcast_to(own, (len(t), 3)))
        self.count += len(p)


def grid(rows, across, closed=False):
    """Two triangles for each square between `rows` rows of `across` points, facing away from the inside when each row runs
    clockwise seen from the far end."""
    t = []
    for i in range(rows - 1):
        for k in range(across if closed else across - 1):
            a, b = i * across + k, i * across + (k + 1) % across
            t += [(a, b, b + across), (a, b + across, a + across)]
    return np.array(t)


def outward(p, t):
    """Turns a closed shell the way a pack wants it."""
    p = np.asarray(p, float)
    q = p - p.mean(0)
    size = np.einsum("ij,ij->i", q[t[:, 0]], np.cross(q[t[:, 1]], q[t[:, 2]])).sum()
    return t[:, ::-1] if size > 0 else t


def tube(model, sheet, path, radius, colour, sides, holds="team", closed=False, flat=1.0, crease=60, gloss=0, up=(0, 0, 1),
         cap=True):
    """A round bar along a path. `radius` is one number or one a point; `flat` squeezes it along `up`."""
    path = np.asarray(path, float)
    n = len(path)
    radii = np.broadcast_to(radius, n)
    p, side = [], None
    for i in range(n):
        ahead = path[(i + 1) % n] if closed or i < n - 1 else path[i]
        behind = path[i - 1] if closed or i else path[i]
        along = (ahead - behind) / np.linalg.norm(ahead - behind)
        rise = np.asarray(up, float)
        if abs(along @ rise) > 0.95:
            rise = np.array([0, 1.0, 0]) if abs(along[1]) < 0.9 else np.array([1.0, 0, 0])
        side = np.cross(along, rise)
        side /= np.linalg.norm(side)
        rise = np.cross(side, along)
        for k in range(sides):
            a = math.tau * (k + 0.5) / sides
            p.append(path[i] + (side * math.cos(a) + rise * math.sin(a) * flat) * radii[i])
    t = grid(n, sides, True).tolist()
    if closed:
        for k in range(sides):
            a, b = (n - 1) * sides + k, (n - 1) * sides + (k + 1) % sides
            t += [(a, b, (k + 1) % sides), (a, (k + 1) % sides, k)]
    elif cap:
        for k in range(1, sides - 1):
            t += [(0, k + 1, k), ((n - 1) * sides, (n - 1) * sides + k, (n - 1) * sides + k + 1)]
    t = np.array(t)
    t = outward(p, t)
    if not isinstance(holds, str):
        holds = np.repeat(np.asarray(holds, float), sides, axis=0)
    model.add(p, t, sheet.swatch(colour, p, t), holds, max(crease, 360 / sides + 8), gloss)
    return np.array(p)


def lathe(model, sheet, middle, along, profile, colour, sides, holds="team", crease=40, gloss=0):
    """Turns `profile`, pairs of (distance along, radius), about an axis."""
    along = np.asarray(along, float) / np.linalg.norm(along)
    side = np.cross(along, (0, 0, 1.0) if abs(along[2]) < 0.9 else (0, 1.0, 0))
    side /= np.linalg.norm(side)
    rise = np.cross(side, along)
    p = [middle + along * d + (side * math.cos(a) + rise * math.sin(a)) * r
         for d, r in profile for a in (math.tau * (k + 0.5) / sides for k in range(sides))]
    n = len(profile)
    t = grid(n, sides, True).tolist()
    for k in range(1, sides - 1):
        t += [(0, k + 1, k), ((n - 1) * sides, (n - 1) * sides + k, (n - 1) * sides + k + 1)]
    t = outward(p, np.array(t))
    model.add(p, t, sheet.swatch(colour, p, t), holds, max(crease, 360 / sides + 8), gloss)


# ---- the sheet ----

def noise(h, w, cell, seed):
    """Soft spots about `cell` pixels wide, from 0 to 1."""
    dice = np.random.default_rng(seed)
    gh, gw = max(2, int(h / cell[0]) + 2), max(2, int(w / cell[1]) + 2)
    g = dice.random((gh, gw))
    y, x = np.linspace(0, gh - 1.001, h), np.linspace(0, gw - 1.001, w)
    i, j = y.astype(int), x.astype(int)
    f, e = (y - i)[:, None], (x - j)[None]
    f, e = f * f * (3 - 2 * f), e * e * (3 - 2 * e)
    return (g[i][:, j] * (1 - e) + g[i][:, j + 1] * e) * (1 - f) + (g[i + 1][:, j] * (1 - e) + g[i + 1][:, j + 1] * e) * f


def swatch(name, size=48):
    """Brush marks in one colour."""
    seed = sum(map(ord, name))
    long = {"oak": (3, 30), "wood": (3, 30), "linen": (12, 5), "rein": (8, 8)}.get(name, (9, 9))
    v = 0.6 * noise(size, size, long, seed) + 0.4 * noise(size, size, (3, 4), seed + 1) - 0.5
    return np.clip(COLOURS[name] * (1 + 0.42 * v[..., None]), 0, 255)


class Sheet:
    """Every picture the model uses, packed on one sheet once. All levels and both horses share it."""

    def __init__(self):
        self.blocks, self.parts, self.at = {}, {}, {}

    def block(self, name, image):
        self.blocks[name] = np.asarray(image, np.float32)

    def part(self, name, part, density):
        self.parts[name] = (part, density)

    def pack(self):
        """Lay the pieces of the sources and the painted blocks out with Blender's packer, then copy the paint across."""
        p, faces, uv, spans, count = [], [], [], {}, 0
        for name, image in self.blocks.items():
            h, w = image.shape[:2]
            x = count * 10.0
            p += [(x, 0, 0), (x + 1, 0, 0), (x + 1, 1, 0), (x, 1, 0)]
            spans[name] = (len(faces), len(faces) + 1)
            faces.append(tuple(range(count, count + 4)))
            uv += [(0, 0), (w, 0), (w, h), (0, h)]
            count += 4
        for name, (part, density) in self.parts.items():
            h, w = part.image.shape[:2]
            spans[name] = (len(faces), len(faces) + len(part.t))
            p += part.p.tolist()
            faces += (part.t + count).tolist()
            uv += (part.uv.reshape(-1, 2) * (w, h) * density).tolist()
            count += len(part.p)
        mesh = bpy.data.meshes.new("sheet")
        mesh.from_pydata(p, [], faces)
        layer = mesh.uv_layers.new(name="sheet")
        layer.data.foreach_set("uv", (np.array(uv) / SHEET).astype(np.float32).ravel())
        thing = bpy.data.objects.new("sheet", mesh)
        bpy.context.scene.collection.objects.link(thing)
        bpy.context.view_layer.objects.active = thing
        thing.select_set(True)
        bpy.ops.object.mode_set(mode="EDIT")
        bpy.ops.mesh.select_all(action="SELECT")
        bpy.ops.uv.select_all(action="SELECT")
        bpy.ops.uv.pack_islands(rotate=True, rotate_method="CARDINAL", scale=True, margin_method="FRACTION", margin=0.0035,
                                shape_method="AABB", merge_overlap=False)
        bpy.ops.object.mode_set(mode="OBJECT")
        out = np.empty(len(mesh.loops) * 2, np.float32)
        mesh.uv_layers["sheet"].data.foreach_get("uv", out)
        out = out.reshape(-1, 2).astype(float)
        starts = np.array([q.loop_start for q in mesh.polygons])
        bpy.data.objects.remove(thing)
        # How large a source pixel came out: 1 keeps every pixel of the blocks.
        n = len(self.blocks)
        a, b = out[starts[0]] * SHEET, out[starts[0] + 1] * SHEET
        first = next(iter(self.blocks.values()))
        print(f"sheet: blocks at {np.linalg.norm(b - a) / first.shape[1]:.2f} of their size")
        self.canvas, self.done = np.zeros((SHEET, SHEET, 3)), np.zeros((SHEET, SHEET), bool)
        for name, image in self.blocks.items():
            i = starts[spans[name][0]]
            q = out[i:i + 4]
            self.at[name] = q
            h, w = image.shape[:2]
            own = np.array([(0, 0), (1, 0), (1, 1), (0, 1)], float)
            for tri in ((0, 1, 2), (0, 2, 3)):
                self.copy(q[list(tri)], own[list(tri)], image, None, None)
        for name, (part, _) in self.parts.items():
            a, b = spans[name]
            part.sheet = out[(starts[a:b, None] + np.arange(3))]
            for k in range(b - a):
                self.copy(part.sheet[k], part.uv[k], part.image, part.colour, part.p[part.t[k]])
        self.bleed()

    def copy(self, to, source, image, colour, p):
        """One triangle, from `image` to the sheet, by reading the source under the middle of each pixel."""
        q = to * SHEET - 0.5
        lo, hi = np.floor(q.min(0) - 1).astype(int).clip(0), np.ceil(q.max(0) + 1).astype(int).clip(0, SHEET - 1)
        x, y = np.meshgrid(np.arange(lo[0], hi[0] + 1), np.arange(lo[1], hi[1] + 1))
        a, b, c = q
        area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
        if abs(area) < 1e-9:
            return
        v = ((x - a[0]) * (c[1] - a[1]) - (y - a[1]) * (c[0] - a[0])) / area
        w = ((b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0])) / area
        u = 1 - v - w
        slack = 0.75 * np.abs(q - np.roll(q, 1, 0)).max() / max(abs(area), 1)
        near = np.minimum(np.minimum(u, v), w) > -min(slack, 0.5)
        inside = np.minimum(np.minimum(u, v), w) >= 0
        near &= inside | ~self.done[y, x]
        if not near.any():
            return
        s = np.stack([u, v, w], -1)[near]
        at = s @ source
        h, wide = image.shape[:2]
        fx, fy = (at[:, 0] * wide - 0.5).clip(0, wide - 1.001), (at[:, 1] * h - 0.5).clip(0, h - 1.001)
        i, j = fy.astype(int), fx.astype(int)
        e, f = (fx - j)[:, None], (fy - i)[:, None]
        j2, i2 = (j + 1).clip(0, wide - 1), (i + 1).clip(0, h - 1)
        got = (image[i, j] * (1 - e) + image[i, j2] * e) * (1 - f) + (image[i2, j] * (1 - e) + image[i2, j2] * e) * f
        if colour:
            got = colour(got, s @ p)
        self.canvas[y[near], x[near]] = got.clip(0, 255)
        self.done[y[near], x[near]] |= inside[near]
        self.painted = getattr(self, "painted", np.zeros((SHEET, SHEET), bool))
        self.painted[y[near], x[near]] = True

    def bleed(self):
        """Fill the gaps from their edges, so the smaller copies of the sheet take no dark seams."""
        size, stack = SHEET, []
        c, w = self.canvas * self.painted[..., None], self.painted.astype(float)
        while size % 2 == 0:
            stack.append((c, w))
            c = c.reshape(size // 2, 2, size // 2, 2, 3).sum((1, 3))
            w = w.reshape(size // 2, 2, size // 2, 2).sum((1, 3))
            size //= 2
        full = c / np.maximum(w, 1e-9)[..., None]
        for c, w in reversed(stack):
            up = full.repeat(2, 0).repeat(2, 1)
            full = np.where(w[..., None] > 0, c / np.maximum(w, 1e-9)[..., None], up)
        self.canvas = full

    def place(self, name, uv):
        """Where a point of a block, from 0 to 1 each way, lies on the sheet."""
        q, uv = self.at[name], np.asarray(uv, float)
        inset = 0.02
        uv = inset + uv * (1 - 2 * inset)
        return q[0] + uv[..., :1] * (q[1] - q[0]) + uv[..., 1:] * (q[3] - q[0])

    def swatch(self, colour, p, t):
        """Lay triangles on a plain colour, each corner by its place in space, so the brush marks differ from part to part."""
        p = np.asarray(p, float)
        q = np.stack([(p[:, 0] * 0.11 + p[:, 1] * 0.07), (p[:, 2] * 0.11 + p[:, 1] * 0.05)], 1)
        q = np.abs((q % 2) - 1)
        return self.place(colour, q[t])


# ---- reducing and writing ----

def reduce(part, p, ratio, weld=0.0):
    """Fewer triangles by Blender's own collapse, which carries the places on the sheet along. `weld` first joins points
    that close together, for pieces made of many small overlapping flaps, which the collapse alone leaves standing."""
    source, tris, sheet = p, part.t, part.sheet
    if weld:
        _, group = np.unique(np.floor(p / weld).astype(int), axis=0, return_inverse=True)
        group = group.ravel()
        p = np.stack([np.bincount(group, p[:, k]) / np.bincount(group) for k in range(3)], 1)
        tris = group[tris]
        a, b, c = tris.T
        keep = (a != b) & (b != c) & (a != c)
        _, once = np.unique(np.sort(tris, 1), axis=0, return_index=True)
        first = np.zeros(len(tris), bool)
        first[once] = True
        ratio = min(1, ratio * len(part.t) / (keep & first).sum())
        tris, sheet = tris[keep & first], sheet[keep & first]
    mesh = bpy.data.meshes.new("part")
    mesh.from_pydata(p.tolist(), [], tris.tolist())
    if ratio < 1:
        layer = mesh.uv_layers.new(name="sheet")
        layer.data.foreach_set("uv", sheet.astype(np.float32).ravel())
        thing = bpy.data.objects.new("part", mesh)
        bpy.context.scene.collection.objects.link(thing)
        less = thing.modifiers.new("less", "DECIMATE")
        less.ratio, less.use_collapse_triangulate = ratio, True
        got = thing.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh()
        q = np.array([v.co for v in got.vertices])
        t = np.array([list(f.vertices) for f in got.polygons])
        uv = np.empty(len(got.loops) * 2, np.float32)
        got.uv_layers["sheet"].data.foreach_get("uv", uv)
        uv = uv.reshape(-1, 3, 2).astype(float)
        bpy.data.objects.remove(thing)
    else:
        q, t, uv = p, tris, sheet
    near = np.array([((source - v) ** 2).sum(1).argmin() for v in q])
    return q, t, uv, near


def finish(model):
    """Normals, how open each corner lies to the sky, and one row for each different corner."""
    p, t, uv = np.concatenate(model.p), np.concatenate(model.t), np.concatenate(model.uv)
    holds, crease = np.concatenate(model.holds), np.concatenate(model.crease)
    gloss, own = np.concatenate(model.gloss), np.concatenate(model.own)
    e = p[t]
    face = -np.cross(e[:, 1] - e[:, 0], e[:, 2] - e[:, 0])
    size = np.linalg.norm(face, axis=1)
    keep = size > 1e-7
    t, uv, crease, gloss, own, e, face, size = (a[keep] for a in (t, uv, crease, gloss, own, e, face, size))
    unit = face / size[:, None]
    wedge = np.empty((len(t), 3))
    for k in range(3):
        a, b = e[:, (k + 1) % 3] - e[:, k], e[:, (k + 2) % 3] - e[:, k]
        wedge[:, k] = np.arccos((np.einsum("ij,ij->i", a, b) / np.maximum(np.linalg.norm(a, axis=1) * np.linalg.norm(b, axis=1), 1e-9)).clip(-1, 1))
    round_p = [[] for _ in p]
    for f, tri in enumerate(t):
        for k in range(3):
            round_p[tri[k]].append((f, k))
    n = np.empty((len(t), 3, 3))
    for f, tri in enumerate(t):
        for k in range(3):
            around = round_p[tri[k]]
            fs = np.array([a for a, _ in around])
            soft = unit[fs] @ unit[f] > math.cos(math.radians(crease[f]))
            soft |= fs == f
            w = np.array([wedge[a, b] for a, b in around])
            n[f, k] = (unit[fs] * (w * soft)[:, None]).sum(0)
    n /= np.maximum(np.linalg.norm(n, axis=2, keepdims=True), 1e-9)

    tree = BVHTree.FromPolygons([Vector(v) for v in p.tolist()], t.tolist())
    rays, golden = 28, math.pi * (3 - math.sqrt(5))
    z = np.sqrt((np.arange(rays) + 0.5) / rays)
    r = np.sqrt(1 - z * z)
    sky = np.stack([r * np.cos(golden * np.arange(rays)), r * np.sin(golden * np.arange(rays)), z], 1)
    seen, openness = {}, np.empty((len(t), 3))
    for f, tri in enumerate(t):
        for k in range(3):
            key = (tri[k], *np.round(n[f, k], 1))
            if key not in seen:
                up = Vector(n[f, k])
                turn = up.to_track_quat("Z", "Y")
                at = Vector(p[tri[k]]) + up * 0.12
                seen[key] = sum(tree.ray_cast(at, turn @ Vector(d), 12)[0] is None for d in sky.tolist()) / rays
            openness[f, k] = seen[key]
    openness = (0.34 + 0.8 * openness).clip(0, 1)

    # Four holds a corner at most, and their shares make exactly 255.
    order = np.argsort(-holds, axis=1, kind="stable")[:, :4]
    share = np.take_along_axis(holds, order, 1)
    share = np.floor(share / share.sum(1, keepdims=True) * 255 + 1e-6).astype(int)
    share[:, 0] += 255 - share.sum(1)
    order = np.where(share > 0, order, 0)

    rows = np.zeros(len(t) * 3, np.dtype([("c", CORNER), ("h", HOLD)]))
    flat = t.ravel()
    rows["c"]["p"] = p[flat]
    rows["c"]["n"][:, :3] = np.round(n.reshape(-1, 3) * 127)
    rows["c"]["n"][:, 3] = np.round(openness.ravel() * 127)
    rows["c"]["uv"] = np.round(uv.reshape(-1, 2).clip(0, 1) * 65535)
    rows["c"]["extra"][:, 0] = own.ravel()
    rows["c"]["extra"][:, 1] = np.repeat(gloss, 3)
    rows["h"]["bones"], rows["h"]["shares"] = order[flat], share[flat]
    raw = rows.view(np.dtype((np.void, rows.dtype.itemsize)))
    _, first, index = np.unique(raw, return_index=True, return_inverse=True)
    # Keep the order the triangles use them in.
    rank = np.empty(len(first), int)
    rank[np.argsort(first)] = np.arange(len(first))
    return rows[np.sort(first)], rank[index.ravel()]


# ---- colours for the borrowed pieces ----

def light(c):
    return (c @ np.array([0.3, 0.59, 0.11]))[:, None]


def coat(c, p):
    """The Horseman's bay as the painting's dun: the same modelling on a lighter ground, with the dark mane and tail kept."""
    v = light(c)
    warm = (c[:, :1] - c[:, 2:]) / np.maximum(c[:, :1], 1)
    dun = np.array([166, 112, 68]) * (0.42 + 0.0115 * v).clip(0, 1.25)
    dark = c * 1.15 + 6
    # Hair is grey-black in the source; skin, however deep in shade, is brown.
    hair = ((0.56 - warm) / 0.10).clip(0, 1) * ((74 - v) / 22).clip(0, 1)
    return dun * (1 - hair) + dark * hair


def pastern(c, p):
    """White socks go; the hoof stays dark."""
    v = light(c)
    hoof = ((4.6 - p[:, 2:]) / 0.5).clip(0, 1)
    return np.array([160, 108, 66]) * (0.52 + 0.0028 * v) * (1 - hoof) + (c * 0.35 + np.array([52, 40, 32])) * hoof


def tack(c, p):
    """Brown leather as red, brass as gold."""
    v = light(c)
    brass = ((v - 88) / 30).clip(0, 1)
    return np.array([152, 46, 34]) * (0.45 + v / 95).clip(0, 1.35) * (1 - brass) + np.array([206, 152, 66]) * (v / 135).clip(0.5, 1.15) * brass


def skin(c, p):
    return (c * np.array([1.14, 1.0, 0.88])).clip(0, 235)


def scales(c, p):
    """The leather vest as a corselet of bronze scales in rows, each row lapping the one below."""
    v = light(c)
    row = p[:, 2] / 0.82
    up = row - np.floor(row)
    turn = np.arctan2(p[:, 1] + 1, p[:, 0] - 2.2) * 5.2 + 0.5 * (np.floor(row) % 2)
    lap = np.abs(turn - np.floor(turn) - 0.5) * 2
    edge = np.clip((up - 0.16 - 0.30 * lap ** 2) / 0.12, 0, 1)
    body = np.array([196, 146, 74]) * (0.66 + v / 150).clip(0, 1.25)
    return (body * (0.62 + 0.44 * edge)[:, None]).clip(0, 240)


def linen(c, p):
    return (c * np.array([1.18, 1.15, 1.08])).clip(0, 246)


def dark_bow(c, p):
    """Dark wood: from the map's own side the bow is seen against the driver's linen and the grass."""
    return np.array([74, 40, 24]) * (0.75 + light(c) / 300).clip(0.75, 1.3)


def dark_string(c, p):
    return np.array([88, 56, 38]) * np.ones_like(light(c))


# ---- painted blocks ----

def blanket_picture(w=300, h=132):
    """One side of the cloth, from the spine down: stripes round the body, a gold border and a fringe. Mirrored on the other."""
    x = np.arange(w)[None].repeat(h, 0) / w
    y = np.arange(h)[:, None].repeat(w, 1) / h
    out = np.empty((h, w, 3))
    out[:] = COLOURS["linen"] * 1.07
    # Each repeat: a broad red band, then a narrow blue one in the middle of the white. Few and broad, to be seen from afar.
    stripe = (x * 4 + 0.09) % 1
    out[np.abs(stripe - 0.34) < 0.185] = COLOURS["red"]
    out[np.abs(stripe - 0.80) < 0.055] = COLOURS["blue"]
    border = (x < 0.045) | (x > 0.955) | ((y > 0.74) & (y < 0.83))
    out[border] = COLOURS["gold"]
    out[(np.abs(y - 0.785) < 0.018) & (((x * w / 7) % 1) < 0.5)] = COLOURS["red"]
    fringe = y >= 0.83
    strand = np.abs(((x * w / 6.5) % 1) - 0.5) * 2
    out[fringe] = (COLOURS["gold"] * (1.12 - 0.62 * strand[..., None] ** 2))[fringe]
    out *= (1 + 0.16 * (noise(h, w, (5, 5), 5) - 0.5) + 0.20 * (noise(h, w, (90, 14), 6) - 0.5))[..., None]
    return out.clip(0, 255)


def side_picture(w=330, h=84):
    """The outside of the car's side from one end round the front to the other: red hide between gilt slats, a blue band."""
    x = np.arange(w)[None].repeat(h, 0) / w
    y = np.arange(h)[:, None].repeat(w, 1) / h
    out = np.empty((h, w, 3))
    out[:] = COLOURS["red"]
    out[(y > 0.20) & (y < 0.36)] = COLOURS["blue"]
    out[(np.abs(y - 0.20) < 0.026) | (np.abs(y - 0.36) < 0.026)] = COLOURS["gold"]
    out[(y < 0.07) | (y > 0.90)] = COLOURS["gold"]
    slat = np.abs((x * 15) % 1 - 0.5)
    out[(slat < 0.13) & (y > 0.40) & (y < 0.88)] = COLOURS["gold"] * 0.95
    out[(slat > 0.13) & (slat < 0.19) & (y > 0.40) & (y < 0.88)] *= 0.62
    out *= (1 + 0.24 * (noise(h, w, (7, 7), 8) - 0.5) - 0.16 * y)[..., None]
    return out.clip(0, 255)


def feather_picture(colour, w=40, h=48):
    """Barbs combed up and out from the quill."""
    x = np.abs((np.arange(w)[None].repeat(h, 0) + 0.5) / w * 4 % 2 - 1)
    y = np.arange(h)[:, None].repeat(w, 1) / h
    comb = np.sin(x * 8 + y * 34) * 0.6 + np.sin(x * 19 + y * 13) * 0.4
    return (np.array(colour) * (0.94 + 0.13 * comb + 0.14 * y)[..., None]).clip(0, 255)


def cloth_picture(striped, w=110, h=64):
    """A head cloth, round the head from one ear by the back to the other, and down."""
    x = np.arange(w)[None].repeat(h, 0) / w
    y = np.arange(h)[:, None].repeat(w, 1) / h
    out = np.empty((h, w, 3))
    out[:] = COLOURS["linen"] * 1.02
    if striped:
        out[((y * 4 + 0.1) % 1) < 0.40] = np.array([58, 90, 148])
    out *= (1 + 0.20 * (noise(h, w, (30, 7), 12) - 0.5))[..., None]
    return out.clip(0, 255)


# ---- the figures ----

BODY, FEET, BREAST, BRIDLE = [347], [304, 451, 2081, 2095], [415], [1167]
REINS = {"in": 948, "out": 1610}
HEAD, VEST, SHIRT, KILT = [1021], [167, 367, 538], [662], [96]
ARMS, BRACERS, LEGS = [151, 1116, 362, 727], [1036, 1833, 220], [121, 127, 1067, 1199]
# The arrow's shaft, and then its feathers and head.
QUIVER, BOW, STRINGS, SHAFT, ARROW = [2987], [796], [869], [992], [780, 1241]


def turned(p, angle, middle=(0, 0)):
    """Turned about the upright."""
    c, s = math.cos(angle), math.sin(angle)
    x, y = p[..., 0] - middle[0], p[..., 1] - middle[1]
    return np.stack([c * x - s * y + middle[0], s * x + c * y + middle[1], p[..., 2]], -1)


def about(axis, angle, pivot):
    """A 3 by 4 matrix: a turn about an axis through `pivot`."""
    x, y, z = np.asarray(axis, float) / np.linalg.norm(axis)
    c, s = math.cos(angle), math.sin(angle)
    k = 1 - c
    m = np.array([[c + x * x * k, x * y * k - z * s, x * z * k + y * s],
                  [y * x * k + z * s, c + y * y * k, y * z * k - x * s],
                  [z * x * k - y * s, z * y * k + x * s, c + z * z * k]])
    return np.c_[m, np.asarray(pivot) - m @ np.asarray(pivot)]


def after(a, b):
    """First `b`, then `a`."""
    return np.c_[a[:, :3] @ b[:, :3], a[:, :3] @ b[:, 3] + a[:, 3]]


def reach(shoulder, elbow, hand, target):
    """The turns of an upper arm and a forearm that bring the hand to a place, by the least movement."""
    s, e, h, to = (np.asarray(v, float) for v in (shoulder, elbow, hand, target))
    a, b = np.linalg.norm(e - s), np.linalg.norm(h - e)
    far = min(np.linalg.norm(to - s), (a + b) * 0.985)
    now = math.acos(np.clip((s - e) @ (h - e) / (a * b), -1, 1))
    want = math.acos(np.clip((a * a + b * b - far * far) / (2 * a * b), -1, 1))
    bend = about(np.cross(s - e, h - e), want - now, e)
    h = bend[:, :3] @ h + bend[:, 3]
    u, v = (h - s) / np.linalg.norm(h - s), (to - s) / np.linalg.norm(to - s)
    swing = about(np.cross(u, v), math.acos(np.clip(u @ v, -1, 1)), s)
    return swing, after(swing, bend)


def spread(part, names):
    """A source part's holds as shares of this pack's bones."""
    out = np.zeros((len(part.p), len(BONES)))
    for k in range(4):
        for bone in np.unique(part.bones[:, k]):
            own = names.get(int(bone), "team")
            own = (own, 1.0) if isinstance(own, str) else own
            at = part.bones[:, k] == bone
            for name, share in zip(own[::2], own[1::2]):
                out[at, B[name]] += part.shares[at, k] * share
    return out


def seen(part, others):
    """The part without the layers that lie wholly inside the figure."""
    tree = Part(np.concatenate([o.p for o in others]),
                np.concatenate([o.t + n for o, n in zip(others, np.cumsum([0] + [len(o.p) for o in others]))]), [], None).tree()
    e = part.p[part.t]
    n = -np.cross(e[:, 1] - e[:, 0], e[:, 2] - e[:, 0])
    n /= np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-9)
    k = np.arange(28)
    z = 1 - (k + 0.5) / 28
    way = np.stack([np.sqrt(1 - z * z) * np.cos(2.399963 * k), np.sqrt(1 - z * z) * np.sin(2.399963 * k), z], 1)
    keep = np.zeros(len(part.t), bool)
    for f, (middle, up) in enumerate(zip(e.mean(1), n)):
        at, turn = Vector(middle + up * 0.03), Vector(up).to_track_quat("Z", "Y")
        keep[f] = any(tree.ray_cast(at, turn @ Vector(d), 25)[0] is None for d in way.tolist())
    return only(part, keep)


def only(part, keep):
    used, t = np.unique(part.t[keep], return_inverse=True)
    got = Part(part.p[used], t.reshape(-1, 3), part.uv[keep], part.image, part.colour, part.bones[used], part.shares[used])
    got.sheet = part.sheet[keep]
    return got


class Horse:
    """One horse in its place. The right one is the left in a mirror, so the two step apart."""

    def __init__(self, side, source):
        self.side, (self.x, self.y) = side, HORSES[side]
        self.flip = 1 if side == "left" else -1
        self.source, self.head = source, f"head_{side}"
        self.names = {2: ("team", 0.5, self.head, 0.5), 3: self.head, 31: self.head}

    def place(self, p):
        p = np.asarray(p, float)
        return np.stack([self.x + self.flip * HORSE * p[..., 0], self.y + HORSE * p[..., 1],
                         STONE + (p[..., 2] - STONE) * HORSE], -1)

    def bit(self, rein):
        q = self.source.take([REINS[rein]]).p
        return self.place(q[q[:, 1] > q[:, 1].max() - 0.8].mean(0))


def add_part(model, part, p, holds, ratio, crease=70, flip=False, weld=0.0):
    """A borrowed piece in its new place, with fewer triangles."""
    q, t, uv, near = reduce(part, p, ratio, weld)
    if flip:
        t, uv = t[:, ::-1], uv[:, ::-1]
    model.add(q, t, uv, holds[near], crease)


def hit(tree, start, way, far=30):
    got = tree.ray_cast(Vector(start), Vector(way).normalized(), far)[0]
    return None if got is None else np.array(got)


def blanket(model, sheet, horse, tree):
    rows, across = model.sides(8, 5, 4), model.sides(12, 8, 7)
    out, reachdown, axis = model.sides(0.5, 0.62, 1.05), 1.98, 19.6
    p, uv = [], []
    for i in range(-1, rows + 1):
        k = min(max(i, 0), rows - 1) / (rows - 1)
        y = -9.6 + 14.2 * k
        for j in range(-1, across + 1):
            a = min(max(j, 0), across - 1) / (across - 1) * 2 - 1
            way = np.array([math.sin(a * reachdown), 0, math.cos(a * reachdown)])
            got = hit(tree, np.array([0, y, axis]) + way * 14, -way, 14)
            if got is None:
                got = np.array([0, y, axis]) + way * 5.5
            rim = i in (-1, rows) or j in (-1, across)
            p.append(got + way * (-0.45 if rim else out))
            uv.append((k, abs(a)))
    t = grid(rows + 2, across + 2)
    p = horse.place(np.array(p))
    t = outward(p, t)
    model.add(p, t, sheet.place("blanket", np.array(uv)[t]), "team", 60)


def plume(model, sheet, horse, tree):
    top = horse.source.take(BODY).p
    ears = top[(top[:, 2] > 32.4) & (top[:, 1] > 9)]
    middle = ears.mean(0)
    crown = hit(tree, (middle[0], middle[1] - 0.2, 40), (0, 0, -1))
    foot = horse.place(crown)
    lathe(model, sheet, foot + (0, 0, -0.35), (0, -0.12, 1), [(0, 0.85), (0.35, 0.95), (0.7, 0.55), (1.25, 0.5)], "gold",
          model.sides(8, 6, 4), horse.head, gloss=70)
    # Three ostrich feathers, blue before and behind a white one, each opening upward and curling over at the tip.
    rows, sides = model.sides(6, 5, 4), model.sides(6, 4, 3)
    for lean_, high, colour in ((0.62, 4.6, "blue feather"), (-0.12, 5.6, "white feather"), (-0.86, 4.9, "blue feather")):
        p, w = [], []
        for i in range(rows):
            k = i / (rows - 1)
            wide = (0.30 + 0.92 * math.sin(math.pi * min(k * 0.62 + 0.06, 1))) * (1 if k < 0.9 else 0.62)
            middle = np.array([0, lean_ * (0.35 + 2.0 * k) - 1.1 * k ** 3, 0.8 + high * (k - 0.16 * k ** 3)])
            for j in range(sides):
                a = math.tau * (j + 0.5) / sides
                p.append(foot + middle + (0.62 * wide * math.sin(a), wide * math.cos(a), -0.45 * k * abs(math.cos(a))))
                w.append((j / sides, k))
        t = grid(rows, sides, True).tolist() + [((rows - 1) * sides, (rows - 1) * sides + j, (rows - 1) * sides + j + 1) for j in range(1, sides - 1)]
        t = outward(p, np.array(t))
        model.add(p, t, sheet.place(colour, np.array(w)[t]), horse.head, 75)


CROWN = np.array([2.35, -0.25, 36.3])


def brow(back):
    """How far down from the crown the head cloth reaches: 0 in front, 1 at the nape."""
    return math.radians(54) + math.radians(82) * back ** 0.7


def lowest_sheet(part):
    """The triangles joined edge to edge with the lowest one: the quiver's tube, without the feathers standing in it."""
    edges = {}
    for f, t in enumerate(part.t):
        for k in range(3):
            edges.setdefault(frozenset((t[k], t[k - 1])), []).append(f)
    own = np.zeros(len(part.t), bool)
    own[part.p[part.t][:, :, 2].min(1).argmin()] = True
    count = 0
    while own.sum() > count:
        count = own.sum()
        for fs in edges.values():
            if own[fs].any():
                own[fs] = True
    return own


def without_lining(part):
    """The kilt without the faces turned to its own middle: a dark lining just inside the cloth."""
    e = part.p[part.t]
    n = -np.cross(e[:, 1] - e[:, 0], e[:, 2] - e[:, 0])
    n /= np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-9)
    out = (e.mean(1) - (part.p.min(0) + part.p.max(0)) / 2)[:, :2]
    out /= np.linalg.norm(out, axis=1, keepdims=True)
    return only(part, (n[:, :2] * out).sum(1) > -0.3)


def uncovered(part):
    """The head without the hair that the cloth hides."""
    way = part.p - CROWN
    way /= np.linalg.norm(way, axis=1, keepdims=True)
    flat = np.maximum(np.hypot(way[:, 0], way[:, 1]), 1e-6)
    under = np.arccos(way[:, 2].clip(-1, 1)) < brow((1 - way[:, 1] / flat) / 2) - math.radians(9)
    return only(part, ~under[part.t].all(1))


def head_cloth(model, sheet, name, part, posed, holds, tail):
    """Linen wound over the hair to the brow, behind the ears and down to the nape. `posed` places the head's own points."""
    tree = part.tree()
    middle = CROWN
    rows, around = model.sides(6, 4, 3), model.sides(14, 9, 7)
    p, uv = [], []
    for i in range(rows + 1):
        k = min(i / (rows - 1), 1)
        for j in range(around):
            a = math.tau * j / around
            back = (1 - math.cos(a)) / 2
            low = brow(back)
            f = max(k, 0.04) * low
            way = np.array([math.sin(a) * math.sin(f), math.cos(a) * math.sin(f), math.cos(f)])
            got = hit(tree, middle + way * 9, -way, 9)
            far = np.linalg.norm(got - middle) if got is not None else 2.7
            far = max(far, 2.2) + model.sides(0.24, 0.34, 0.5) + 0.10 * math.sin(k * 9)
            if i == rows:
                far -= 0.95
            p.append(middle + way * far)
            if i == rows:
                uv.append(uv[-around])
                continue
            # Bands from ear to ear, one behind the other from the brow to the nape.
            turn = math.atan2(way[2] + 0.45, way[1] + 1e-9)
            uv.append((0.5 + 0.5 * way[0], min(max((turn - 0.35) / 3.6, 0), 1)))
    t = grid(rows + 1, around, True).tolist() + [(0, j, j + 1) for j in range(1, around - 1)]
    p = np.array(p)
    t = outward(p, np.array(t))
    model.add(posed(p), t, sheet.place(name, np.array(uv)[t]), holds["head"], 65)
    # The loose end behind.
    q, w = [], []
    for i in range(4):
        k = i / 3
        for x, y in ((-1, 0), (1, 0), (0.7, -0.6), (-0.7, -0.6)):
            q.append((2.35 + x * (1.35 - 0.55 * k), -2.55 + y - tail * k ** 1.4, 35.1 - 4.4 * k))
            w.append((0.2 + 0.6 * (x > 0), 0.1 + 0.85 * k))
    q = np.array(q)
    t = grid(4, 4, True).tolist() + [(0, 1, 2), (0, 2, 3), (12, 14, 13), (12, 15, 14)]
    t = outward(q, np.array(t))
    model.add(posed(q), t, sheet.place(name, np.array(w)[t]), np.repeat(holds["fall"], 4, 0), 50)


def crew_place(x, y, stride=True):
    def place(p):
        p = np.asarray(p, float)
        if not stride:
            return np.array([x, y, FLOOR]) + (p - (2.4, 0, STONE)) * CREW
        # The Archer's long stride is drawn in to stand on the floor of the car.
        k = ((17 - p[..., 2]) / 12).clip(0, 1)
        q = np.stack([2.4 + (p[..., 0] - 2.4) * (1 - 0.42 * k), p[..., 1] * (1 - 0.55 * k), p[..., 2]], -1)
        return np.array([x, y, FLOOR]) + (q - (2.4, 0, STONE)) * CREW
    return place


ARCHER_AT, DRIVER_AT = (-2.77, -11.91), (2.59, -9.14)


def outward_turn(degrees):
    return about((0, 0, 1), math.radians(degrees), (*ARCHER_AT, 0))


def archer_place(stride=True):
    """He is built turned as far as his feet are. His waist then twists half as far either way, to watch and to shoot."""
    put, m = crew_place(*ARCHER_AT, stride), outward_turn(FEET_AT)
    return lambda p: put(p) @ m[:, :3].T + m[:, 3]


def long_bow(archer):
    """Stretches space along the bow and turns it about the arrow, from the arrow's place on the string: a 3x4 matrix in the
    Archer's measures. Also that place, the arrow's way, and the string's ends, the top one first."""
    p, tips = archer.take(STRINGS).p, archer.take(BOW).p
    ends = np.linalg.eigh(np.cov((tips - tips.mean(0)).T))[1][:, 2]
    along = p @ ends
    a, b = p[along.argmin()], p[along.argmax()]
    axis = (b - a) / np.linalg.norm(b - a)
    off = np.linalg.norm((p - a) - np.outer((p - a) @ axis, axis), axis=1)
    middle = p[off.argmax()]
    stretch = np.eye(3) + (LONGER - 1) * np.outer(axis, axis)
    shaft = archer.take(ARROW).p
    way = np.linalg.eigh(np.cov((shaft - shaft.mean(0)).T))[1][:, 2]
    way = way * np.sign(way[1])
    stretch = about(way, math.radians(SHOOTS[1]), (0, 0, 0))[:, :3] @ stretch
    return np.c_[stretch, middle - stretch @ middle], middle, way, sorted((a, b), key=lambda q: -q[2])


def thicker(part, by):
    """The points of a closed piece moved outward."""
    a, b, c = (part.p[part.t[:, k]] for k in range(3))
    way, n = np.cross(b - a, c - a), np.zeros_like(part.p)
    for k in range(3):
        np.add.at(n, part.t[:, k], way)
    n /= np.linalg.norm(n, axis=1, keepdims=True).clip(1e-9)
    size = np.einsum("ij,ij->i", a - part.p.mean(0), way).sum()
    return part.p + n * by * (1 if size > 0 else -1)


def hands():
    """Where the driver holds the reins, in the Archer's own measures and then on the board."""
    return {"left": np.array([3.9, 8.6, 23.6]), "right": np.array([0.7, 8.2, 23.4])}


TURN, STAND = math.radians(-52), (2.4, -0.3)


def driver_pose():
    """The Archer's skeleton with both arms brought forward to the reins and the face to the road."""
    back = {k: turned(v, -TURN, STAND) for k, v in hands().items()}
    pose = np.tile(np.eye(3, 4), (25, 1, 1))
    pose[7], pose[8] = reach((3.4, 3.2, 31), (3.0, 9.3, 30.3), (1.0, 14.8, 32.6), back["left"])
    pose[9] = pose[8]
    pose[13], pose[14] = reach((2.6, -5.0, 31), (-1.9, -6.3, 33.5), (-0.2, -0.3, 32.6), back["right"])
    pose[15] = pose[14]
    pose[6] = about((0, 0, 1), -TURN * 0.92, (2.35, -0.3, 0))
    pose[5] = about((0, 0, 1), -TURN * 0.45, (2.35, -0.3, 0))
    return pose


def lean(p):
    q = turned(np.asarray(p, float), TURN, STAND)
    q[..., 1] += (q[..., 2] - 17).clip(0) * 0.10
    return q


def tunic(model, sheet, vest, put):
    """The driver's plain linen, drawn close over the Archer's vest from the hips to the neck."""
    tree, low, high = vest.tree(), vest.p[:, 2].min(), vest.p[:, 2].max()
    rows, around = model.sides(8, 6, 5), model.sides(16, 11, 9)
    mid = (vest.p.min(0) + vest.p.max(0)) / 2
    far = np.empty((rows, around))
    angles = math.tau * np.arange(around) / around
    levels = np.linspace(low + 0.3, high - 1.6, rows)
    for i, z in enumerate(levels):
        for j, a in enumerate(angles):
            way = np.array([math.cos(a), math.sin(a), 0])
            got = hit(tree, (mid[0], mid[1], z) + way * 14, -way, 13)
            far[i, j] = np.nan if got is None else (got - mid) @ way
    # Flaps and gaps smoothed away: each point takes the middle value of those about it.
    whole = np.where(np.isnan(far), np.nanmedian(far), far)
    ring = np.stack([np.roll(whole, k, 1) for k in (-1, 0, 1)])
    near = np.concatenate([ring[:, [0, *range(rows - 1)]], ring, ring[:, [*range(1, rows), rows - 1]]])
    whole = np.median(near, 0) + model.sides(0.35, 0.45, 0.55)
    p = [(mid[0] + d * math.cos(a), mid[1] + d * math.sin(a), z) for z, row in zip(levels, whole) for d, a in zip(row, angles)]
    # Over the shoulders to the neck.
    for up, share in ((high - 0.4, 0.80), (high + 0.3, 0.36)):
        p += [(2.35 + (mid[0] - 2.35 + d * math.cos(a)) * share, (mid[1] + d * math.sin(a)) * share, up) for d, a in zip(whole[-1], angles)]
    p = np.array(p)
    t = grid(rows + 2, around, True)
    t = outward(p, t)
    holds = np.zeros((len(p), len(BONES)))
    sway = ((p[:, 2] - low) / 6).clip(0.3, 1)
    holds[:, B["driver"]], holds[:, B["team"]] = sway, 1 - sway
    p = put(p)
    model.add(p, t, sheet.swatch("linen", p, t), holds, 70)


# ---- the car ----

def outline(n, inset=0.0):
    """The car's floor from its left rear corner round the front to the right one: straight sides, a round front."""
    wide, rear, bend, front = 4.75 - inset, -14.2, -9.4, -5.75 - inset
    a = np.linspace(0, math.pi, 200)
    p = np.concatenate([[(-wide, rear)], np.stack([-wide * np.cos(a), bend + (front - bend) * np.sin(a) ** 0.85], 1), [(wide, rear)]])
    far = np.r_[0, np.cumsum(np.linalg.norm(np.diff(p, axis=0), axis=1))]
    at = np.linspace(0, far[-1], n)
    return np.stack([np.interp(at, far, p[:, 0]), np.interp(at, far, p[:, 1])], 1)


def rail_height(y):
    k = ((-10.2 - y) / 4.0).clip(0, 1)
    return 14.5 - 2.1 * k * k * (3 - 2 * k)


def car(model, sheet):
    n = model.sides(15, 10, 7)
    out, within = outline(n), outline(n, 0.28)
    top = rail_height(out[:, 1])
    low = np.full(n, FLOOR - 0.35)
    # The side: outside, top edge, inside and foot, closed at both ends.
    p = np.concatenate([np.c_[out, low], np.c_[out, top], np.c_[within, top], np.c_[within, low]])
    t = np.concatenate([grid(4, n), [(k, k + 1, 3 * n + k + 1) for k in range(n - 1)], [(k, 3 * n + k + 1, 3 * n + k) for k in range(n - 1)],
                        [(0, n, 2 * n), (0, 2 * n, 3 * n), (n - 1, 3 * n - 1, 2 * n - 1), (n - 1, 4 * n - 1, 3 * n - 1)]])
    faces = outward(p, t)
    uv = sheet.swatch("leather", p, faces)
    face = np.zeros((len(p), 2))
    face[:2 * n, 0] = np.tile(np.linspace(0, 1, n), 2)
    face[:n, 1] = 1
    painted = (faces < 2 * n).all(1)
    uv[painted] = sheet.place("side", face[faces[painted]])
    model.add(p, faces, uv, "team", 45)
    # The floor.
    p = np.concatenate([np.c_[out, np.full(n, FLOOR)], np.c_[out, np.full(n, FLOOR - 0.55)]])
    t = [(0, k, k + 1) for k in range(1, n - 1)] + [(n, n + k + 1, n + k) for k in range(1, n - 1)]
    t += [q for k in range(n) for q in ((k, n + k, n + (k + 1) % n), (k, n + (k + 1) % n, (k + 1) % n))]
    t = outward(p, np.array(t))
    model.add(p, t, sheet.swatch("oak", p, t), "team", 40)
    sides = model.sides(5, 4, 3)
    tube(model, sheet, np.c_[out, top + 0.05], 0.36, "tan", sides, gloss=30)
    tube(model, sheet, np.c_[out, low], 0.34, "tan", sides, gloss=45)
    for k in (0, -1):
        tube(model, sheet, [(*out[k], low[k] - 0.1), (*out[k], top[k] + 0.35)], 0.40, "gold", sides, gloss=45)
    # The pole under the floor, up between the horses to the yoke.
    pole = [(0, -13.6, 7.45), (0, -6.6, 7.35), (0, -3.6, 8.2), (0, 0.6, 11.4), (0, 5.2, 14.6), (0, 9.9, 16.75)]
    tube(model, sheet, pole, [0.42, 0.5, 0.5, 0.45, 0.4, 0.34], "wood", sides)
    lathe(model, sheet, np.array((0, 9.5, 16.6)), (0, 1, 0.42), [(0, 0.3), (0.2, 0.55), (1.0, 0.5), (1.3, 0.2)], "gold", sides, gloss=70)


def wheel(model, sheet, side):
    middle = AXLE + (side * WHEEL, 0, 0)
    seg = model.sides(24, 16, 10)
    half, inner = 0.42, RADIUS - 0.85
    profile = [(-half, inner), (-half, RADIUS), (half, RADIUS), (half, inner)]
    n = len(profile)
    p = [middle + (d, r * math.sin(a), r * math.cos(a)) for d, r in profile for a in (math.tau * k / seg for k in range(seg))]
    t = np.concatenate([grid(n, seg, True), [q for k in range(seg) for q in (
        ((n - 1) * seg + k, (n - 1) * seg + (k + 1) % seg, (k + 1) % seg), ((n - 1) * seg + k, (k + 1) % seg, k))]])
    t = outward(p, t)
    model.add(p, t, sheet.swatch("tan", p, t), "team", 50, 30)
    # Six spokes, bound with gold at the rim.
    sides = model.sides(4, 4, 3)
    for k in range(6):
        a = math.tau * (k + 0.5) / 6
        d = np.array([0, math.sin(a), math.cos(a)])
        tube(model, sheet, [middle + d * 0.5, middle + d * 2.4, middle + d * (inner + 0.15)], [0.42, 0.31, 0.38], "red", sides, cap=False)
        if model.level == 0:
            tube(model, sheet, [middle + d * (inner - 0.85), middle + d * (inner + 0.1)], [0.47, 0.53], "gold", sides, gloss=45)
    hub = [(-0.95, 0.62), (-0.35, 1.05), (0.35, 1.05), (0.95, 0.68), (1.4, 0.4)]
    lathe(model, sheet, middle, (side, 0, 0), model.sides(hub, hub[1:], hub[2:]), "gold", model.sides(10, 7, 5), gloss=70)


def harness(model, sheet, team, trees):
    """The yoke over both horses, its pads, and the four reins from the bits to the driver's hands."""
    sides = model.sides(6, 5, 4)
    y = 6.1
    tops = {s: horse.place(hit(trees, (0, y, 40), (0, 0, -1))) for s, horse in team.items()}
    peak = tops["left"][2] + 0.75
    at = tops["left"][1]
    bar = [(-8.0, at - 0.5, peak - 1.0), (-7.0, at - 0.2, peak - 0.35), (-4.9, at, peak), (-2.6, at + 0.1, peak - 0.35),
           (0, at + 0.2, peak - 0.95), (2.6, at + 0.1, peak - 0.35), (4.9, at, peak), (7.0, at - 0.2, peak - 0.35), (8.0, at - 0.5, peak - 1.0)]
    tube(model, sheet, bar, [0.30, 0.38, 0.45, 0.42, 0.5, 0.42, 0.45, 0.38, 0.30], "tan", sides, gloss=30)
    for s in (-1, 1):
        lathe(model, sheet, np.array((s * 8.0, at - 0.5, peak - 1.0)), (s, -0.2, -0.3), [(-0.2, 0.3), (0, 0.6), (0.5, 0.6), (0.8, 0.25)], "gold", sides, gloss=70)
    for side, horse in team.items():
        # The yoke's pad: a red band over the withers and down both shoulders.
        half = model.sides(9, 7, 5)
        p, n = [], 0
        for i, (dy, out) in enumerate(((-0.95, -0.3), (-0.95, 0.55), (0.95, 0.55), (0.95, -0.3))):
            for j in range(half):
                a = (j / (half - 1) * 2 - 1) * 1.45
                way = np.array([math.sin(a), 0, math.cos(a)])
                got = hit(trees, np.array([0, y + dy, 20.5]) + way * 14, -way, 14)
                p.append((got if got is not None else np.array([0, y + dy, 20.5]) + way * 5) + way * (out + 0.12 * model.level))
        p = horse.place(p)
        t = grid(4, half)
        t = outward(p, t)
        model.add(p, t, sheet.swatch("red", p, t), "team", 45)
        for rein, dx in (("in", -1), ("out", 1)):
            bit = horse.bit(rein)
            sideways = np.sign(bit[0] - horse.place((0.9, 0, 0))[0])
            ring = np.array([horse.x + sideways * 1.75, at + 0.1, peak + 0.42])
            hand = "left" if side == "right" else "right"
            grip = crew_place(*DRIVER_AT)(lean_hand(hand)) + (sideways * 0.10, 0, 0)
            way = np.array([bit, bit * 0.72 + ring * 0.28 + (sideways * 0.55, 0, -0.1), bit * 0.3 + ring * 0.7 + (sideways * 0.35, 0, 0), ring,
                            ring * 0.66 + grip * 0.34 + (0, 0, -0.45), ring * 0.33 + grip * 0.67 + (0, 0, -0.4), grip, grip + (0, -0.35, -1.3)])
            holds = np.zeros((len(way), len(BONES)))
            for k, (h, tm, dr) in enumerate(((1, 0, 0), (0.7, 0.3, 0), (0.25, 0.75, 0), (0, 1, 0), (0, 0.66, 0.34), (0, 0.33, 0.67), (0, 0, 1), (0, 0, 1))):
                holds[k, [B[horse.head], B["team"], B["driver"]]] = h, tm, dr
            few = model.sides([0, 1, 2, 3, 4, 5, 6, 7], [0, 1, 3, 4, 6, 7], [0, 2, 3, 6])
            way, holds = way[few], holds[few]
            tube(model, sheet, way, model.sides(0.17, 0.19, 0.24), "rein", model.sides(4, 3, 3), holds)
            if model.level == 0:
                lathe(model, sheet, ring + (0, -0.12, -0.05), (0, 1, 0), [(0, 0.36), (0.25, 0.36)], "gold", 5, gloss=70)
                lathe(model, sheet, bit, (sideways, 0, 0), [(-0.1, 0.4), (0.25, 0.38)], "gold", 5, horse.head, gloss=70)


def lean_hand(hand):
    p = hands()[hand].copy()
    p[1] += (p[2] - 17) * 0.10
    return p


def cases(model, sheet):
    """On each side of the car a red bow case laid aslant, and a quiver of arrows at the rear corner."""
    sides = model.sides(7, 5, 4)
    for s in (-1, 1):
        a, b = np.array([s * 5.35, -8.3, 8.4]), np.array([s * 5.35, -11.6, 15.9])
        d = (b - a) / np.linalg.norm(b - a)
        far = np.linalg.norm(b - a)
        lathe(model, sheet, a, d, model.sides([(0, 0.2), (0.5, 0.5), (far * 0.5, 0.68), (far, 0.55)], [(0, 0.4), (far * 0.5, 0.68), (far, 0.55)],
                                              [(0, 0.5), (far, 0.62)]), "red", sides)
        for k in model.sides((0.12, 0.92), (0.12, 0.92), (0.92,)):
            r = np.interp(k, (0, 0.07, 0.5, 0.9, 1), (0.3, 0.5, 0.68, 0.62, 0.5)) + 0.09
            lathe(model, sheet, a + d * far * k, d, [(-0.28, r), (0.28, r)], "gold", sides, gloss=70)
    a, d = np.array([4.1, -13.6, FLOOR]), np.array([0.05, -0.10, 1.0])
    lathe(model, sheet, a, d, [(0, 0.62), (5.6, 0.85), (6.0, 0.85), (6.0, 0.7), (5.7, 0.6)], "leather", sides)
    lathe(model, sheet, a + d * 5.5, d, [(-0.3, 0.95), (0.3, 0.95)], "gold", sides, gloss=70)
    for k in range(model.sides(6, 4, 3)):
        w = math.tau * k / model.sides(6, 4, 3)
        foot = a + d * 5.4 + (0.42 * math.cos(w), 0.42 * math.sin(w), 0)
        tip = foot + d * (2.5 + 0.35 * (k % 3)) + (0.18 * math.cos(w), 0.18 * math.sin(w), 0)
        tube(model, sheet, [foot, foot * 0.4 + tip * 0.6], 0.10, "wood", 3, cap=False)
        tube(model, sheet, [foot * 0.42 + tip * 0.58, tip], [0.16, 0.30], "flights", 4)


# ---- all of it ----

def stone(model, sheet, source):
    c, h, t = source.levels[min(model.level, len(source.levels) - 1)]
    t = t[(h["bones"][t, 0] == 0).all(1)]
    used, t = np.unique(t, return_inverse=True)
    t = t.reshape(-1, 3)
    c = c[used]
    lo, hi = stone_window(source)
    uv = (c["uv"] / 65535.0 - lo) / (hi - lo)
    at = sheet.at["stone"]
    spot = at[0] + uv[:, :1] * (at[1] - at[0]) + uv[:, 1:] * (at[3] - at[0])
    model.add(c["p"], t, spot[t], "stone", 40, 0, c["extra"][t, 0])


def stone_window(source):
    c, h, _ = source.levels[0]
    uv = c["uv"][h["bones"][:, 0] == 0] / 65535.0
    edge = 3 / np.array([source.paint.shape[1], source.paint.shape[0]])
    return uv.min(0) - edge, uv.max(0) + edge


def paint_sheet(horseman, archer, elephant):
    sheet = Sheet()
    lo, hi = stone_window(elephant)
    h, w = elephant.paint.shape[:2]
    sheet.block("stone", elephant.paint[int(lo[1] * h):int(hi[1] * h), int(lo[0] * w):int(hi[0] * w)])
    sheet.block("blanket", blanket_picture())
    sheet.block("side", side_picture())
    sheet.block("blue feather", feather_picture((54, 88, 150)))
    sheet.block("white feather", feather_picture((236, 228, 206)))
    sheet.block("striped", cloth_picture(True))
    sheet.block("plain", cloth_picture(False))
    for name in COLOURS:
        sheet.block(name, swatch(name))
    parts = {}
    for name, source, pieces, colour, density in (
            ("body", horseman, BODY, coat, 0.60), ("feet", horseman, FEET, pastern, 0.50), ("breast", horseman, BREAST, tack, 0.55),
            ("bridle", horseman, BRIDLE, tack, 0.60),
            ("face", archer, HEAD, face, 0.70), ("vest", archer, VEST, scales, 0.50), ("shirt", archer, SHIRT, linen, 0.45),
            ("kilt", archer, KILT, linen, 0.50), ("arms", archer, ARMS, skin, 0.50), ("bracers", archer, BRACERS, skin, 0.45),
            ("legs", archer, LEGS, skin, 0.35), ("quiver", archer, QUIVER, tack, 0.45), ("bow", archer, BOW, dark_bow, 0.50),
            ("strings", archer, STRINGS, dark_string, 0.35),
            ("shaft", archer, SHAFT, dark_string, 0.35), ("arrow", archer, ARROW, None, 0.45)):
        parts[name] = source.take(pieces, colour)
        sheet.part(name, parts[name], density)
    sheet.pack()
    trunk = [parts[k] for k in ("vest", "shirt", "kilt", "face", "legs")]
    for name in ("vest", "shirt", "kilt", "face", "legs"):
        whole = parts[name]
        parts["whole " + name] = whole
        parts[name] = seen(whole, trunk)
    parts["face"] = uncovered(parts["face"])
    # The map draws both sides of a face. Thinned, bits of the lining came out through the cloth.
    parts["kilt"] = without_lining(parts["kilt"])
    # Thinned as one, the small feathers stop at 68 triangles and the tube is thinned away to pay for them.
    tube_only = lowest_sheet(parts["quiver"])
    parts["quiver"], parts["quiver feathers"] = only(parts["quiver"], tube_only), only(parts["quiver"], ~tube_only)
    return sheet, parts


def face(c, p):
    """The Archer's beard cut to a shadow. Brows, eyes and what little hair shows under the cloth stay dark."""
    v = light(c)
    jaw = ((36.0 - p[:, 2:]) / 0.7).clip(0, 1) * ((p[:, 1:2] + 0.6) / 0.8).clip(0, 1)
    dark = ((82 - v) / 30).clip(0, 1) * jaw * 0.72
    return skin(c * (1 - dark) + np.array([150, 102, 74]) * dark, p)


def build(level, sheet, parts, horseman, archer, elephant):
    model = Model(level)
    stone(model, sheet, elephant)
    team = {s: Horse(s, horseman) for s in HORSES}
    # What the cloth covers is never seen.
    body = parts["body"]
    corner = body.p[body.t]
    hidden = ((corner[:, :, 1] > -8.2) & (corner[:, :, 1] < 3.2) & (corner[:, :, 2] > 20.6)).all(1)
    parts["bare"] = only(body, ~hidden)
    skinned = horseman.take(BODY + BREAST).tree()
    for side, horse in team.items():
        for name, ratio in (("bare", (0.40, 0.23, 0.18)), ("feet", (0.26, 0.16, 0.16)), ("breast", (0.30, 0.16, 0)),
                            ("bridle", (0.60, 0.32, 0.22))):
            if ratio[level]:
                add_part(model, parts[name], horse.place(parts[name].p), spread(parts[name], horse.names), ratio[level], 75, horse.flip < 0)
        blanket(model, sheet, horse, skinned)
        plume(model, sheet, horse, skinned)
    harness(model, sheet, team, skinned)
    car(model, sheet)
    for side in (-1, 1):
        wheel(model, sheet, side)
    tube(model, sheet, [AXLE - (WHEEL + 0.6, 0, 0), AXLE + (WHEEL + 0.6, 0, 0)], 0.42, "wood", model.sides(7, 5, 4))
    cases(model, sheet)

    ratios = {"face": (0.45, 0.24, 0.12), "vest": (0.16, 0.08, 0.035), "shirt": (0.42, 0.16, 0.10), "kilt": (0.30, 0.20, 0.14),
              "arms": (0.32, 0.18, 0.18), "bracers": (0.24, 0.13, 0.10), "legs": (0.07, 0.035, 0.01), "quiver": (0.45, 0.30, 0.20),
              "quiver feathers": (0.50, 0.50, 0.30),
              "bow": (0.75, 0.45, 0.3), "strings": (1, 1, 0.6), "shaft": (1, 1, 0.6), "arrow": (1, 0.7, 0.6)}
    welds = {"vest": (0.24, 0.42, 0.62), "face": (0, 0.16, 0.36), "quiver feathers": (0, 0.80, 0.80)}
    place, drawn = archer_place(), long_bow(archer)[0]
    for name, ratio in ratios.items():
        if name in ("bow", "strings", "shaft"):
            p = thicker(parts[name], THICKER[level] if name == "bow" else THICKER[level] * 0.45)
            p = archer_place(stride=False)(p if name == "shaft" else p @ drawn[:, :3].T + drawn[:, 3])
        else:
            p = place(parts[name].p)
        add_part(model, parts[name], p, spread(parts[name], ARCHER), ratio[level], 65, weld=welds.get(name, (0, 0, 0))[level])
    one = np.eye(len(BONES))
    head_cloth(model, sheet, "striped", parts["whole face"], place,
               {"head": np.tile(one[B["head"]], (model.sides(7, 5, 4) * model.sides(14, 9, 7), 1)),
                "fall": np.array([one[B["head"]] * (1 - k / 3) + one[B["chest"]] * k / 3 for k in range(4)])}, 0.9)
    place, pose = crew_place(*DRIVER_AT), driver_pose()
    whole = {**{k: "driver" for k in ARCHER if k > 4}, 1: "team", 2: ("team", 0.6, "driver", 0.4), 3: ("team", 0.25, "driver", 0.75), 4: "driver"}
    tunic(model, sheet, parts["whole vest"], lambda p: place(lean(p)))
    for name in ("face", "shirt", "kilt", "arms", "bracers", "legs"):
        part = parts[name]
        add_part(model, part, place(lean(archer.posed(part, pose))), spread(part, whole), ratios[name][level], 65,
                 weld=welds.get(name, (0, 0, 0))[level])
    top = pose[6]
    head_cloth(model, sheet, "plain", parts["whole face"], lambda p: place(lean(p @ top[:, :3].T + top[:, 3])),
               {"head": np.tile(one[B["driver"]], (model.sides(7, 5, 4) * model.sides(14, 9, 7), 1)),
                "fall": np.tile(one[B["driver"]], (4, 1))}, 0.7)
    return model


def pulse(t, start, top, end):
    """Up from nothing and back, smoothly."""
    k = (t - start) / (top - start) if t < top else (end - t) / (end - top)
    k = min(max(k, 0), 1)
    return k * k * (3 - 2 * k)


def posed(p, holds, pose):
    m = (pose[holds["bones"]] * (holds["shares"][:, :, None, None] / 255.0)).sum(1)
    return np.einsum("nij,nj->ni", m[:, :, :3], p) + m[:, :, 3]


def smooth(k):
    k = min(max(k, 0), 1)
    return k * k * (3 - 2 * k)


def movements(archer, elephant, points, holds):
    """Standing, then the shot, then the fall."""
    still = np.tile(np.eye(3, 4), (len(BONES), 1, 1))
    shot = archer.listed["clips"]["strike"]
    # The Archer's own shot, carried over to where this one stands. Points move by M; here space is scaled and shifted by S.
    shift = np.array([*ARCHER_AT, FLOOR]) - np.array([2.4, 0, STONE]) * CREW
    source = {"chest": 4, "head": 6, "arm": 7, "forearm": 8, "hand": 9, "draw_arm": 13, "draw_forearm": 14, "draw_hand": 15, "bow": 19,
              "bow_top": 20, "bow_foot": 21, "string_top": 22, "string_foot": 23, "arrow": 24}
    necks = {s: np.array([HORSES[s][0], HORSES[s][1] + HORSE * 8.0, STONE + (26.0 - STONE) * HORSE]) for s in HORSES}
    # The longer bow bends and turns in the hand as the Archer's does, so its pull is taken relative to the hand.
    space = lambda m: np.r_[m, [[0, 0, 0, 1.0]]]
    put = space(np.c_[np.eye(3) * CREW, shift])
    drawn, nock, way, ends = long_bow(archer)
    ends = [(q @ drawn[:, :3].T + drawn[:, 3]) * CREW + shift for q in ends]
    drawn, nock = put @ space(drawn) @ np.linalg.inv(put), nock * CREW + shift
    built = np.linalg.inv(space(outward_turn(FEET_AT)))

    def pose(own, share):
        """The Archer in pose `own` of his shot, turned from the front (0) to the open side (1)."""
        m = still.copy()
        for name, bone in source.items():
            k = archer.poses[shot["first"] + own, bone]
            if own in LAGS and (name.startswith("draw_") or name == "arrow" and own >= 2 * taken):
                # Carried over on his chest, so that the shoulder stays whole.
                chest, was = (space(archer.poses[shot["first"] + row, source["chest"]]) for row in (own, LAGS[own]))
                k = (chest @ np.linalg.inv(was) @ space(archer.poses[shot["first"] + LAGS[own], bone]))[:3]
            m[B[name]] = np.c_[k[:, :3], k[:, 3] * CREW + shift - k[:, :3] @ shift]
        hand = space(m[B["hand"]])
        leans = space(about(way, math.radians((WATCHES[1] - SHOOTS[1]) * share), nock))
        for name in ("bow", "bow_top", "bow_foot", "string_top", "string_foot"):
            m[B[name]] = (hand @ leans @ drawn @ np.linalg.inv(hand) @ space(m[B[name]]) @ np.linalg.inv(drawn))[:3]
        if own >= NOCKED:
            # The longer bow carries its string a little past the next arrow. Each half is slid along itself back onto the nock.
            held = m[B["arrow"]] @ (*nock, 1)
            for name, end in zip(("string_top", "string_foot"), ends):
                k, off = (nock - end) / ((nock - end) @ (nock - end)), held - m[B[name]] @ (*nock, 1)
                m[B[name]] = m[B[name]] + np.outer(off, (*k, -k @ end))
        turn = space(outward_turn(SHOOTS[0] + (WATCHES[0] - SHOOTS[0]) * share))
        for name in source:
            m[B[name]] = (turn @ space(m[B[name]]) @ built)[:3]
        return m

    # The game draws the arrows that fly. His own goes with them for two rows, shrinks away, and grows again in the hand that takes
    # the next one: the source sends it back under the stone, and between two rows it would sweep back through the horses.
    gone, taken = 5, 16
    shaft = archer_place(stride=False)(archer.take(ARROW).p).mean(0)

    rest = pose(0, 1)
    rows = [rest]
    for i in range(ROWS):
        # He turns to the front, looses, takes the next arrow a pose of his shot to a row (every second one of the source: the
        # renderer moves smoothly between two), and turns back as he draws.
        own = min(max(i - LOOSES + 2, 0), shot["count"] // 2 - 1)
        share = 1 - smooth(i / (LOOSES - 4)) if i < LOOSES else smooth((i - BACK) / (ROWS - 1 - BACK))
        m = pose(2 * own, share)
        if gone <= own < taken:
            there = pose(2 * (gone if own < (gone + taken) // 2 else taken), share)[B["arrow"]]
            m[B["arrow"]] = np.c_[np.zeros((3, 3)), there[:, :3] @ shaft + there[:, 3]]
        t = own / (shot["count"] // 2 - 1)
        # The string's crack makes the team toss their heads, one after the other, and the driver takes up the reins.
        for side, late in (("left", 0.0), ("right", 0.07)):
            m[B[f"head_{side}"]] = about((1, 0, 0), math.radians(6.5) * (pulse(t, 0.12 + late, 0.24 + late, 0.46 + late)
                                         - 0.45 * pulse(t, 0.40 + late, 0.55 + late, 0.8 + late)), necks[side])
        # He also leans aside while the Archer's quiver swings past his shoulder.
        hips = (*DRIVER_AT, FLOOR + 14 * CREW)
        m[B["driver"]] = after(about((0, 1, 0), math.radians(7) * smooth(min(share / 0.35, (1 - share) / 0.12)), hips),
                               about((1, 0, 0), math.radians(2.6) * pulse(t, 0.14, 0.30, 0.62), hips))
        rows.append(m)
    # Everything goes over together, as the other mounted pieces do, and comes to rest on the stone.
    fall = elephant.listed["clips"]["fall"]
    body = posed(points, holds, rest)
    body = body[body[:, 2] > STONE + 1e-3]
    for i in range(fall["count"]):
        own = elephant.poses[fall["first"] + i, 1][:, :3]
        q = body @ own.T
        k = math.degrees(math.acos(np.clip((np.trace(own) - 1) / 2, -1, 1))) / 87
        middle = -(q[:, 0].min() + q[:, 0].max()) / 2 * min(k, 1)
        m = rest.copy()
        if i:
            m[1:] = [after(np.c_[own, (middle, 0, STONE - q[:, 2].min())], k) for k in rest[1:]]
        rows.append(m)
    clips = {"strike": {"count": ROWS, "first": 1, "hit": LOOSES / (ROWS - 1), "seconds": 1.0},
             "fall": {"count": fall["count"], "first": 1 + ROWS, "seconds": fall["seconds"]}}
    return np.array(rows), clips


def whole_arrow(holds, order, levels):
    """Nothing else may be joined to the arrow: it is shot away, and would draw the rest out after it."""
    for level in levels:
        (a, n), (i, k) = level["corners"], level["indices"]
        h = holds[a:a + n][order[i:i + k].reshape(-1, 3)]
        share = (h["shares"] * (h["bones"] == B["arrow"])).sum(2)
        assert share.any() and not ((share > 0).any(1) & (share < 255).any(1)).any(), "a triangle is held by the arrow and by something else"


def main():
    args = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    out = Path(args[0]) if args else PACKS / "unit-chariot"
    for thing in list(bpy.data.objects):
        bpy.data.objects.remove(thing)
    horseman, archer, elephant = (Source(n) for n in ("horseman", "archer", "elephant"))
    sheet, parts = paint_sheet(horseman, archer, elephant)
    rows, order, levels, at, start = [], [], [], 0, 0
    for level in range(3):
        model = build(level, sheet, parts, horseman, archer, elephant)
        c, i = finish(model)
        assert len(c) < 65536
        print(f"level {level}: {len(c)} corners, {len(i) // 3} triangles")
        levels.append({"corners": [at, len(c)], "indices": [start, len(i)]})
        rows.append(c)
        order.append(i)
        at, start = at + len(c), start + len(i)
    rows, order = np.concatenate(rows), np.concatenate(order)
    p = rows["c"]["p"].astype(float)
    first = p[:levels[0]["corners"][1]]
    fine = rows["h"][:len(first)]
    poses, clips = movements(archer, elephant, first[fine["bones"][:, 0] > 0], fine[fine["bones"][:, 0] > 0])
    # The team and its movements made bigger together, about the middle of the stone's top.
    middle = np.array([0, 0, STONE])
    team = rows["h"]["bones"][:, 0] > 0
    p[team] = middle + (p[team] - middle) * BIGGER
    rows["c"]["p"] = p
    turns = poses[:, 1:, :, :3] @ middle
    poses[:, 1:, :, 3] = middle - turns + BIGGER * (turns + poses[:, 1:, :, 3] - middle)
    stands = posed(p, rows["h"], poses[0])
    whole_arrow(rows["h"], order, levels)
    out.mkdir(parents=True, exist_ok=True)
    (out / "mesh.v").write_bytes(rows["c"].tobytes())
    (out / "skin.v").write_bytes(rows["h"].tobytes())
    (out / "mesh.i").write_bytes(order.astype("<u2").tobytes())
    (out / "poses.f32").write_bytes(poses.astype("<f4").tobytes())
    Image.fromarray(np.round(sheet.canvas.clip(0, 255)).astype(np.uint8)).save(out / "paint.webp", quality=QUALITY, method=6)
    files = ("mesh.i", "mesh.v", "paint.webp", "poses.f32", "skin.v")
    listed = {
        "base": {"high": STONE, "radius": 20.0, "rest": -0.8}, "bones": len(BONES), "clips": clips, "format": 1,
        "models": {"chariot": {"high": round(float(stands[:, 2].max()), 3), "levels": levels,
                               "radius": round(float(np.hypot(stands[:, 0], stands[:, 1]).max()), 3)}},
        "paint": {"quality": QUALITY, "size": [SHEET, SHEET]}, "poses": len(poses),
        "sha256": {f: hashlib.sha256((out / f).read_bytes()).hexdigest() for f in files},
    }
    (out / "manifest.json").write_text(json.dumps(listed, sort_keys=True) + "\n")
    size = sum((out / f).stat().st_size for f in (*files, "manifest.json"))
    assert size <= 1_000_000, f"{size} bytes: the limit is 1.0 MB (#3476)"
    print("total", size, "bytes, high", stands[:, 2].max(), "low", stands[:, 2].min(),
          "reach", stands.min(0).round(1), stands.max(0).round(1))


main()
