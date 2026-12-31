"""Builds `assets/tabletop/unit-chariot`, Egypt's Chariot Archer on the 3D map (#3476, #3745).

    blender -b --factory-startup --python-exit-code 1 -P tools/art/tabletop/chariot.py [-- <folder>]

Then run `python3 tools/art/tabletop/rests/beasts.py` on the checked-in packs to set the resting pose, idle,
march carry, start and end of the shot, and start of the fall. Check with `python3 tools/art/tabletop/rests/beasts.py --verify`.

Blender 4.0.2 with its NumPy and Pillow. The horses come from the Horseman pack, the two faces from the Archer, and the stone and the
fall from the first Elephant, all read from Git at the commits in PINNED: this needs a clone whose history reaches them, not a shallow
one. Everything else is made here, and every movement but the fall. Sizes are those of surviving chariots: chariot-parts.json.

A pack is left-handed: x east, y south, z up, and this team faces +y, so its left is +x. Triangles run counter-clockwise from
outside, so their cross product points inward.
"""
import hashlib
import io
import json
import math
import subprocess
import sys
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[3]
PACKS = ROOT / "assets/tabletop"
SIZES = json.loads((Path(__file__).parent / "chariot-parts.json").read_text())
CORNER = np.dtype([("p", "<f4", 3), ("n", "i1", 4), ("uv", "<u2", 2), ("extra", "u1", 4)])
HOLD = np.dtype([("bones", "u1", 4), ("shares", "u1", 4)])
SHEET = 768
QUALITY = 86
STONE = 2.772
# How the SHA-256 of each `mesh.v` and `poses.f32` begins, so that the piece numbers below still mean the same.
WHOLE = ("body", "feet")  # Parts that get a new place on the sheet, in whole pieces.
SOURCES = {"horseman": ("230bd326", "34b57d73"), "archer": ("76999d92", "531db7ba"), "elephant": ("60b1fb9e", "d65b2081")}
# The commit at which each pack is read from Git.
PINNED = {"horseman": "919a5703566c60e90fbb7bdc5d1853ad2b858bf4", "archer": "919a5703566c60e90fbb7bdc5d1853ad2b858bf4",
          "elephant": "6425f1a9e553733203d3432a723179bf9c7c253f"}

# The Horseman's bones 1 to 17 are the horse. Each leg has three: down to the knee or hock, to the fetlock, and the hoof.
HORSE_BONES = ("body neck head tail tail_end fore_l knee_l hoof_l fore_r knee_r hoof_r hind_l hock_l heel_l hind_r hock_r heel_r").split()
SIDES = ("left", "right")
ARCHER_BONES = "hips chest head arm forearm hand draw_arm draw_forearm draw_hand bow bow_top bow_foot string_top string_foot arrow".split()
DRIVER_BONES = "driver_hips driver_chest driver_head left_arm left_forearm left_hand right_arm right_forearm right_hand".split()
BONES = ["stone", "car", "wheel.left", "wheel.right", *(f"{b}.{s}" for s in SIDES for b in (*HORSE_BONES, "plume")), *ARCHER_BONES, *DRIVER_BONES]
B = {name: i for i, name in enumerate(BONES)}

# Map units in a metre. The crew stand 1.70 m, the horses 1.33 m at the withers, as the small horses of the time did.
M = 12.0
CAR = {k: v * M for k, v in SIZES["metres"].items() if k != "spokes"}
SPOKES = SIZES["metres"]["spokes"]
HORSE = 0.72
RADIUS = CAR["wheel diameter"] / 2
AXLE = np.array([0, -14.9, STONE + RADIUS])
FLOOR = AXLE[2] + 0.75
HORSES = {"left": (5.55, 6.7), "right": (-5.55, 6.7)}

# The clips. The page sends the arrow off 0.35 of the way through a shot (CONTACT in app/src/map/unitPoses.ts): a whole row.
SHOT, LOOSES, STEPS, FALLS, STANDS = 41, 14, 16, 14, 16
TAKES, CLEARS, NOCKS = 21, 26, 31  # The hand is at the quiver; the next arrow is out of it, and on the string.


def srgb(*c):
    return np.array(c, float)


COLOURS = {
    "gold": srgb(204, 146, 58), "tan": srgb(186, 130, 66), "oak": srgb(168, 112, 58), "wood": srgb(120, 72, 38), "red": srgb(146, 48, 34),
    "leather": srgb(98, 46, 30), "rein": srgb(112, 44, 30), "linen": srgb(230, 216, 186), "blue": srgb(50, 82, 128),
    "flights": srgb(226, 216, 196), "bow": srgb(82, 44, 26), "string": srgb(92, 62, 42), "bronze": srgb(176, 122, 56), "skin": srgb(168, 98, 60),
}


# ---- sources ----

class Source:
    """The finest copy of a model as it was shipped, welded, with its pieces and its paint."""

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
        self.n = c["n"][t][:, :, :3] / 127.0
        self.bones, self.shares = np.zeros((len(spots), 4), int), np.zeros((len(spots), 4))
        self.bones[weld], self.shares[weld] = h["bones"], h["shares"] / 255.0

    @staticmethod
    def read(name, file):
        place = f"assets/tabletop/unit-{name}/{file}"
        got = subprocess.run(["git", "-C", str(ROOT), "show", f"{PINNED[name]}:{place}"], capture_output=True)
        if got.returncode:
            raise SystemExit(f"{place} can't be read at {PINNED[name]}. A shallow clone lacks it: run git fetch --unshallow\n{got.stderr.decode()}")
        return got.stdout

    def take(self, pieces, colour=None):
        keep = np.isin(self.piece, pieces)
        used, t = np.unique(self.t[keep], return_inverse=True)
        return Part(self.p[used], t.reshape(-1, 3), self.uv[keep], self.paint, colour, self.bones[used], self.shares[used], self.n[keep])

    def posed(self, part, row, change=None):
        """The points of a part of this source in one of its poses."""
        m = self.poses[row].copy() if isinstance(row, int) else row
        w = (m[part.bones] * part.shares[:, :, None, None]).sum(1)
        return np.einsum("nij,nj->ni", w[:, :, :3], part.p) + w[:, :, 3]


class Part:
    """Welded points, triangles, a place on `image` and a normal for each corner, and what holds each point."""

    def __init__(self, p, t, uv, image, colour=None, bones=None, shares=None, n=None):
        self.p, self.t, self.uv = np.asarray(p, float), np.asarray(t, int), np.asarray(uv, float)
        self.image, self.colour, self.bones, self.shares, self.n = image, colour, bones, shares, n

    def tree(self):
        return BVHTree.FromPolygons([Vector(v) for v in self.p.tolist()], self.t.tolist())


# ---- one level of the model ----

class Model:
    """Gathers triangles with a place on the finished sheet, a crease angle, a gloss and holds."""

    def __init__(self, level):
        self.level = level
        self.p, self.t, self.uv, self.crease, self.gloss, self.own, self.holds, self.n = [], [], [], [], [], [], [], []
        self.count = 0

    def sides(self, *by_level):
        return by_level[self.level]

    def add(self, p, t, uv, holds, crease=50, gloss=0, own=0, n=None):
        """`holds` is a bone's name, or a row of shares over all the bones for each point. `n` is a normal for each corner, where
        a finer model knows better than these triangles."""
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
        self.crease.append(np.full(len(t), max(crease, self.sides(80, 95, 110))))
        self.gloss.append(np.full(len(t), gloss))
        self.own.append(np.broadcast_to(own, (len(t), 3)))
        self.n.append(np.full((len(t), 3, 3), np.nan) if n is None else n)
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


def tube(model, sheet, path, radius, colour, sides, holds, closed=False, flat=1.0, crease=60, gloss=0, up=(0, 0, 1),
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


def lathe(model, sheet, middle, along, profile, colour, sides, holds, crease=40, gloss=0):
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

def halves(part):
    """For each triangle of a horse, which half of which limb it is on: outer or inner, cut along the limb's middle."""
    corner = part.p[part.t]
    held = np.zeros((len(part.t), 18))
    for k in range(4):
        for j in range(3):
            np.add.at(held, (np.arange(len(part.t)), part.bones[part.t[:, j], k] % 18), part.shares[part.t[:, j], k])
    limb = np.array([0, 0, 0, 0, 1, 1, 2, 2, 2, 3, 3, 3, 4, 4, 4, 5, 5, 5])[held.argmax(1)]
    middle = corner.mean(1)
    half = np.zeros(len(part.t), int)
    for i in np.unique(limb):
        own = limb == i
        along = middle[own][:, 1 if i == 0 else 2]
        # The middle of the limb at a few heights, or for the trunk and neck at a few lengths.
        cuts = np.linspace(along.min(), along.max(), 9 if i == 0 else 5)
        near = [np.abs(along - c) <= (cuts[1] - cuts[0]) for c in cuts]
        axis = np.interp(along, cuts, [(middle[own][n, 0].min() + middle[own][n, 0].max()) / 2 if n.any() else 0 for n in near])
        half[own] = 2 * i + (middle[own][:, 0] > axis)
    # A triangle or a few on their own go to the half that most of their neighbours are in.
    edges = {}
    for f, tri in enumerate(part.t):
        for k in range(3):
            edges.setdefault(tuple(sorted((tri[k], tri[k - 1]))), []).append(f)
    beside = [[] for _ in part.t]
    for fs in edges.values():
        for f in fs:
            beside[f] += [g for g in fs if g != f]
    for _ in range(40):
        patch = np.full(len(part.t), -1)
        for f in range(len(part.t)):
            if patch[f] < 0:
                todo, patch[f] = [f], f
                while todo:
                    g = todo.pop()
                    for n in beside[g]:
                        if patch[n] < 0 and half[n] == half[g]:
                            patch[n] = f
                            todo.append(n)
        names, sizes = np.unique(patch, return_counts=True)
        small = [n for n in names[np.argsort(sizes, kind="stable")] if (patch == n).sum() < 24]
        for n in small:
            own = np.flatnonzero(patch == n)
            out = [half[g] for f in own for g in beside[f] if patch[g] != n]
            if out:
                half[own] = np.bincount(out).argmax()
                break
        else:
            break
    return half, edges


def unwrapped(part):
    """A new place for each corner of a part of a horse, in whole pieces. The source's own lie in hundreds of scraps, and every edge of
    one costs corners twice. In pixels of the source's picture, so that it keeps its size."""
    half, edges = halves(part)
    mesh = bpy.data.meshes.new("skin")
    mesh.from_pydata(part.p.tolist(), [], part.t.tolist())
    mesh.uv_layers.new(name="sheet")
    for e in mesh.edges:
        fs = edges[tuple(sorted(e.vertices))]
        e.use_seam = len({half[f] for f in fs}) > 1
    thing = bpy.data.objects.new("skin", mesh)
    bpy.context.scene.collection.objects.link(thing)
    bpy.context.view_layer.objects.active = thing
    thing.select_set(True)
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.unwrap(method="ANGLE_BASED", margin=0.01)
    bpy.ops.uv.select_all(action="SELECT")
    bpy.ops.uv.average_islands_scale()
    bpy.ops.object.mode_set(mode="OBJECT")
    out = np.empty(len(mesh.loops) * 2, np.float32)
    mesh.uv_layers["sheet"].data.foreach_get("uv", out)
    bpy.data.objects.remove(thing)
    out = out.reshape(-1, 3, 2).astype(float)

    def area(uv):
        a, b = uv[:, 1] - uv[:, 0], uv[:, 2] - uv[:, 0]
        return np.abs(a[:, 0] * b[:, 1] - a[:, 1] * b[:, 0]).sum()

    return out * math.sqrt(area(part.uv * part.image.shape[1::-1]) / area(out))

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
            uv += ((unwrapped(part) if name in WHOLE else part.uv * (w, h)).reshape(-1, 2) * density).tolist()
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
    gloss, own, known = np.concatenate(model.gloss), np.concatenate(model.own), np.concatenate(model.n)
    e = p[t]
    face = -np.cross(e[:, 1] - e[:, 0], e[:, 2] - e[:, 0])
    size = np.linalg.norm(face, axis=1)
    keep = size > 1e-7
    t, uv, crease, gloss, own, known, e, face, size = (a[keep] for a in (t, uv, crease, gloss, own, known, e, face, size))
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
    n = np.where(np.isnan(known), n, known)
    n /= np.maximum(np.linalg.norm(n, axis=2, keepdims=True), 1e-9)
    # Corners at one point that look almost the same way share one direction, and so one row.
    for around in round_p:
        left = list(around)
        while left:
            alike = [c for c in left if n[left[0]] @ n[c] > 0.94]
            mean = sum(n[c] for c in alike)
            left = [c for c in left if c not in alike]
            for c in alike:
                n[c] = mean / np.linalg.norm(mean)

    tree = BVHTree.FromPolygons([Vector(v) for v in p.tolist()], t.tolist())
    rays, golden = 40, math.pi * (3 - math.sqrt(5))
    z = np.sqrt((np.arange(rays) + 0.5) / rays)
    r = np.sqrt(1 - z * z)
    sky = np.stack([r * np.cos(golden * np.arange(rays)), r * np.sin(golden * np.arange(rays)), z], 1)
    seen, openness = {}, np.empty((len(t), 3))
    # A round body has one openness at each point, evened out with the points beside it: from a corner's own normal a ray can start
    # under the next triangle, and that corner came out black.
    rounded = ~np.isnan(known).any((1, 2))
    whole_n = np.zeros_like(p)
    for k in range(3):
        np.add.at(whole_n, t[rounded, k], unit[rounded] * wedge[rounded, k, None])
    for f, tri in enumerate(t):
        for k in range(3):
            key = (tri[k],) if rounded[f] else (tri[k], *np.round(n[f, k], 1))
            if key not in seen:
                up = Vector(whole_n[tri[k]]).normalized() if rounded[f] else Vector(n[f, k])
                turn = up.to_track_quat("Z", "Y")
                at = Vector(p[tri[k]]) + up * (0.3 if rounded[f] else 0.12)
                seen[key] = sum(tree.ray_cast(at, turn @ Vector(d), 12)[0] is None for d in sky.tolist()) / rays
            openness[f, k] = seen[key]
    one = np.zeros(len(p))
    one[t[rounded]] = openness[rounded]
    for _ in range(3):
        total, count = one.copy(), np.ones(len(p))
        for k in range(3):
            for j in (1, 2):
                np.add.at(total, t[rounded, k], one[t[rounded, k - j]])
                np.add.at(count, t[rounded, k], 1)
        one = total / count
    openness[rounded] = one[t[rounded]]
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


# ---- borrowed pieces, painted blocks ----

def light(c):
    return (c @ np.array([0.3, 0.59, 0.11]))[:, None]


def tack(c, p):
    """Brown leather as red, brass as gold."""
    v = light(c)
    brass = ((v - 88) / 30).clip(0, 1)
    return np.array([152, 46, 34]) * (0.45 + v / 95).clip(0, 1.35) * (1 - brass) + np.array([206, 152, 66]) * (v / 135).clip(0.5, 1.15) * brass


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


def about(axis, angle, pivot):
    """A 3 by 4 matrix: a turn about an axis through `pivot`."""
    x, y, z = np.asarray(axis, float) / np.linalg.norm(axis)
    c, s = math.cos(angle), math.sin(angle)
    k = 1 - c
    m = np.array([[c + x * x * k, x * y * k - z * s, x * z * k + y * s],
                  [y * x * k + z * s, c + y * y * k, y * z * k - x * s],
                  [z * x * k - y * s, z * y * k + x * s, c + z * z * k]])
    return np.c_[m, np.asarray(pivot) - m @ np.asarray(pivot)]


def spread(part, names):
    """A source part's holds as shares of this pack's bones."""
    out = np.zeros((len(part.p), len(BONES)))
    for k in range(4):
        for bone in np.unique(part.bones[:, k]):
            held = (part.bones[:, k] == bone) & (part.shares[:, k] > 0)
            if held.any():
                out[held, B[names[int(bone)]]] += part.shares[held, k]
    return out


def only(part, keep):
    used, t = np.unique(part.t[keep], return_inverse=True)
    got = Part(part.p[used], t.reshape(-1, 3), part.uv[keep], part.image, part.colour, part.bones[used], part.shares[used], part.n[keep])
    got.sheet = part.sheet[keep]
    return got


def corners_of(tri, at_):
    """How much of each corner of a triangle there is at a point in it."""
    a, b, c = tri
    one, two, way = b - a, c - a, at_ - a
    d = np.array([[one @ one, one @ two], [one @ two, two @ two]])
    v, w = np.linalg.solve(d, (one @ way, two @ way)) if abs(np.linalg.det(d)) > 1e-12 else (0, 0)
    out = np.array([1 - v - w, v, w]).clip(0)
    return out / out.sum()


def tucked(q, t, tree, deep):
    """A coarser copy's points drawn in until its triangles lie under the whole piece, `deep` below it. The next coarser copy casts the
    shadow, and where one bridged a hollow it showed as a dark fleck with hard edges."""
    q = q.copy()
    share = np.array([(1, 0, 0), (0, 1, 0), (0, 0, 1), (.5, .5, 0), (0, .5, .5), (.5, 0, .5), (.34, .33, .33), (.7, .15, .15), (.15, .7, .15), (.15, .15, .7)])
    for _ in range(14):
        move, count = np.zeros_like(q), np.zeros(len(q))
        for tri in t:
            for s in share:
                spot = s @ q[tri]
                near, way, _, far = tree.find_nearest(Vector(spot))
                # A pack's triangles run the other way round, so the tree's directions point inward.
                over = -(spot - np.array(near)) @ np.array(way) + deep
                if over > 0.01 and far < 1.6:
                    move[tri] += (s[:, None] > 0.1) * np.array(way) * min(over, 0.6)
                    count[tri] += s > 0.1
        if not count.any():
            break
        q += move / np.maximum(count, 1)[:, None]
    return q


def add_part(model, part, put, holds, ratio):
    """A borrowed piece in its new place, with fewer triangles. It keeps the roundness and the holds of the whole piece: each corner
    takes the normal, and each point the shares, of the spot of the whole one that is nearest."""
    q, t, uv, _ = reduce(part, part.p, ratio)
    tree = part.tree()

    def spot(v):
        where, _, face_, _ = tree.find_nearest(Vector(v))
        return face_, corners_of(part.p[part.t[face_]], np.array(where))

    held = np.array([k @ holds[part.t[f]] for f, k in map(spot, q)])
    middle, n = q[t].mean(1), np.empty((len(t), 3, 3))
    for i, tri in enumerate(t):
        for k in range(3):
            f, share = spot(q[tri[k]] * 0.9 + middle[i] * 0.1)
            n[i, k] = share @ part.n[f]
    turn_ = put[:3, :3] / np.cbrt(abs(np.linalg.det(put[:3, :3])))
    n = n @ turn_.T
    if np.linalg.det(turn_) < 0:
        t, uv, n = t[:, ::-1], uv[:, ::-1], n[:, ::-1]
    if model.level:
        q = tucked(q, t, tree, model.sides(0, 0.10, 0.18))
    model.add(at(put, q), t, uv, held, 80, n=n)


def hit(tree, start, way, far=30):
    got = tree.ray_cast(Vector(start), Vector(way).normalized(), far)[0]
    return None if got is None else np.array(got)


CROWN = np.array([2.35, -0.25, 36.3])


def brow(back):
    """How far down from the crown the head cloth reaches: 0 in front, 1 at the nape."""
    return math.radians(54) + math.radians(82) * back ** 0.7


def uncovered(part):
    """The head without the hair that the cloth hides."""
    way = part.p - CROWN
    way /= np.linalg.norm(way, axis=1, keepdims=True)
    flat = np.maximum(np.hypot(way[:, 0], way[:, 1]), 1e-6)
    under = np.arccos(way[:, 2].clip(-1, 1)) < brow((1 - way[:, 1] / flat) / 2) - math.radians(9)
    return only(part, ~under[part.t].all(1))


def coat(c, p):
    """The Horseman's bay as the painting's dun: the same modelling on a lighter ground. Mane, tail and lower legs are dark, each
    where it grows and nowhere else, so that a shaded muscle never turns to hair."""
    v = light(c)
    dun = np.array([172, 118, 72]) * (0.50 + 0.0105 * v).clip(0, 1.22)
    dark = np.array([50, 38, 33]) * (0.66 + 0.012 * v).clip(0, 1.5)
    x, y, z = p[:, :1], p[:, 1:2], p[:, 2:]
    warm = (c[:, :1] - c[:, 2:]) / np.maximum(c[:, :1], 1)
    hair = ((0.66 - warm) / 0.12).clip(0, 1) * ((110 - v) / 30).clip(0, 1)
    # The mane lies on the crest from the withers to the poll and down to both sides of it; the tail behind the rump.
    crest = np.interp(y, [2.5, 5, 8, 11, 14, 17], [25.0, 27.4, 31.2, 32.0, 33.2, 33.6])
    mane = ((z - crest + 4.2) / 1.6).clip(0, 1) * ((y - 2.8) / 1.5).clip(0, 1) * ((17.2 - y) / 1.2).clip(0, 1)
    ridge = ((z - crest + 2.7) / 0.8).clip(0, 1) * ((y - 3.5) / 1.5).clip(0, 1) * ((15.4 - y) / 0.8).clip(0, 1)
    tail = ((-12.4 - y) / 0.5).clip(0, 1) * ((z - 9) / 1.0).clip(0, 1)
    hair = np.maximum(np.maximum(hair * mane, ridge), tail)
    out = dark * hair + stocking(dun, p, v) * (1 - hair)
    # The girth, below the cloth that covers the rest of it.
    out = np.where((np.abs(y - 0.8) < 0.55) & (z < 17.5) & (np.abs(x) < 6.5) & (z > 12.5), np.array([128, 44, 32]) * (0.5 + v / 120).clip(0, 1.2), out)
    # A dark muzzle, nostrils, and large eyes with a light in them.
    ahead = np.hypot(y - 17.7, (z - 30.5) * 1.35)
    soft = lambda far, wide: ((1 - far / wide) * 3).clip(0, 1)
    out = out * (1 - 0.45 * ((y - z * 0.45 - 7.6) / 2.2).clip(0, 1) * (z < 28.5))
    for spot, wide, colour in ((ahead, 1.35, np.array([92, 58, 36])), (ahead, 0.82, np.array([20, 14, 12])), (np.hypot(y - 17.95, z - 30.85), 0.15, np.array([190, 178, 160])),
                               (np.hypot(y - 20.9, z - 25.9), 0.55, np.array([34, 22, 18]))):
        k = soft(spot, wide) * (np.abs(x - 0.75) > 0.55)
        out = out * (1 - k) + colour * k
    return out


def stocking(c, p, v):
    """The dark points of a dun horse: from the knees and hocks down, without an edge."""
    low = ((13.4 - p[:, 2:]) / 3.4).clip(0, 1)
    low = 0.92 * low * low * (3 - 2 * low)
    return c * (1 - low) + np.array([70, 51, 40]) * (0.74 + v / 260) * low


def pastern(c, p):
    """The Horseman's white socks as dark ones, and the hooves below them as pale horn, so that a hoof shows against the leg."""
    v = light(c)
    # The horn is brown in the source, the sock above it white and the leg above that black.
    brown = ((c[:, :1] - c[:, 2:]) / np.maximum(c[:, :1], 1) - 0.18) / 0.08
    sock = 1 - brown.clip(0, 1) * ((150 - v) / 30).clip(0, 1) * ((v - 48) / 12).clip(0, 1)
    return np.array([70, 51, 40]) * (0.74 + v / 700) * sock + np.array([150, 122, 90]) * (0.52 + 0.0075 * v).clip(0, 1.2) * (1 - sock)


def face(c, p):
    """The Archer's beard cut to clean cheeks, as Egyptian soldiers wore them, with the brows and eyes drawn in kohl."""
    v = light(c)
    jaw = ((36.25 - p[:, 2:]) / 0.2).clip(0, 1) * ((p[:, 1:2] + 0.6) / 0.8).clip(0, 1)
    dark = ((104 - v) / 24).clip(0, 1) * jaw * 0.95
    c = (c * (1 - dark) + np.array([152, 100, 70]) * dark) * np.array([1.16, 1.0, 0.86])
    eye = np.exp(-(((np.abs(p[:, :1] - 2.35) - 0.66) / 0.46) ** 2 + ((p[:, 2:] - 36.55) / 0.15) ** 2)) * (p[:, 1:2] > 0.9)
    return (c * (1 - 0.7 * eye) + 24 * 0.7 * eye).clip(0, 235)


def plane(w, h):
    return np.arange(w)[None].repeat(h, 0) / w, np.arange(h)[:, None].repeat(w, 1) / h


def side_picture(w=300, h=72):
    """The hide of the car's side from one end round the front to the other: red, a blue band and a gilt border with rosettes."""
    x, y = plane(w, h)
    out = np.empty((h, w, 3))
    out[:] = COLOURS["red"]
    out[(y > 0.16) & (y < 0.36)] = COLOURS["blue"]
    dot = np.hypot(((x * 24) % 1 - 0.5) * w / 24, (y - 0.26) * h) < 3.0
    out[dot] = COLOURS["gold"] * 1.05
    out[(np.abs(y - 0.16) < 0.03) | (np.abs(y - 0.36) < 0.03) | (y > 0.90)] = COLOURS["gold"]
    slat = np.abs((x * 12) % 1 - 0.5)
    out[(slat < 0.06) & (y > 0.40) & (y < 0.88)] = COLOURS["gold"] * 0.92
    out *= (1 + 0.24 * (noise(h, w, (7, 7), 8) - 0.5) - 0.14 * y)[..., None]
    return out.clip(0, 255)


def feather_picture(colour, w=56, h=64):
    """One ostrich feather, laid flat: a pale quill up the middle and soft barbs combed up and out from it."""
    x, y = plane(w, h)
    off = np.abs(x - 0.5) * 2
    comb = np.sin(off * 9 - y * 46) * 0.6 + np.sin(off * 21 - y * 21) * 0.4
    shade = 0.80 + 0.12 * comb + 0.22 * y + 0.10 * off
    out = np.array(colour) * shade[..., None]
    quill = ((0.07 - off) / 0.05).clip(0, 1)[..., None]
    return (out * (1 - quill) + np.array([236, 224, 196]) * quill).clip(0, 255)


def scale_picture(w=128, h=112):
    """A corselet of bronze scales in rows, each lapping the one below, with a gilt hem."""
    x, y = plane(w, h)
    row = y * 16
    up = 1 - (row - np.floor(row))
    turn = x * 18 + 0.5 * (np.floor(row) % 2)
    lap = np.abs(turn - np.floor(turn) - 0.5) * 2
    edge = np.clip((up - 0.12 - 0.40 * lap ** 2) / 0.14, 0, 1)
    out = np.array([200, 148, 74]) * (0.70 + 0.34 * edge + 0.10 * (up - 0.5))[..., None]
    out[y > 0.95] = COLOURS["red"]
    return (out * (1 + 0.18 * (noise(h, w, (9, 9), 21) - 0.5))[..., None]).clip(0, 245)


def pleat_picture(sash, w=150, h=64):
    """Pleated linen with a coloured hem, and a sash over the top."""
    x, y = plane(w, h)
    fold = np.abs((x * 17 + 0.10 * np.sin(y * 5)) % 1 - 0.5) * 2
    out = COLOURS["linen"] * (0.74 + 0.36 * fold ** 0.7)[..., None]
    out[(y > 0.86) & (y < 0.93)] = np.array(sash) * 1.1
    out[y < 0.13] = np.array(sash)
    out[(y > 0.115) & (y < 0.15)] = COLOURS["gold"]
    return (out * (1.03 - 0.10 * (1 - y) + 0.08 * (noise(h, w, (12, 12), 31) - 0.5))[..., None]).clip(0, 250)


def tunic_picture(w=110, h=64):
    """A bag tunic of fine linen: slanting folds to the sash, and a bright band about the neck."""
    x, y = plane(w, h)
    fold = 0.5 + 0.5 * np.sin(math.tau * (x * 6 + 0.8 * y * np.sin(x * math.tau)))
    out = COLOURS["linen"] * (0.90 + 0.14 * fold * (0.3 + 0.7 * y))[..., None]
    out[y < 0.10] = COLOURS["blue"]
    out[(y >= 0.10) & (y < 0.14)] = COLOURS["gold"]
    return (out * (1 + 0.10 * (noise(h, w, (16, 9), 41) - 0.5))[..., None]).clip(0, 250)


def limb_picture(w=64, h=96):
    """Sunburnt skin, lighter where a muscle stands out. The top is a shoulder, the bottom a wrist."""
    x, y = plane(w, h)
    round_ = 0.5 + 0.5 * np.cos(math.tau * (x - 0.25))
    muscle = np.exp(-((y - 0.20) / 0.13) ** 2) + 0.8 * np.exp(-((y - 0.64) / 0.12) ** 2) - 0.6 * np.exp(-((y - 0.45) / 0.05) ** 2)
    out = COLOURS["skin"] * (0.93 + 0.10 * round_ + 0.10 * muscle)[..., None]
    return (out * (1 + 0.12 * (noise(h, w, (12, 12), 51) - 0.5))[..., None]).clip(0, 235)


def hand_picture(w=40, h=40):
    """A closed hand: four fingers side by side across the knuckles."""
    x, y = plane(w, h)
    gap = np.abs((x * 8) % 1 - 0.5) * 2
    out = COLOURS["skin"] * (1.04 - 0.34 * (gap > 0.80) * (y > 0.42))[..., None]
    return (out * (1 + 0.10 * (noise(h, w, (9, 9), 61) - 0.5))[..., None]).clip(0, 235)


# ---- places and turns ----

def unit(v):
    return np.asarray(v, float) / np.linalg.norm(v)


def whole(m):
    return np.r_[m, [[0, 0, 0, 1.0]]]


def frame(at, x, y, z):
    """The 4 by 4 matrix of a place and its three directions."""
    m = np.eye(4)
    m[:3, :3], m[:3, 3] = np.stack([x, y, z], 1), at
    return m


def turn(axis, degrees, pivot=(0, 0, 0)):
    return whole(about(axis, math.radians(degrees), pivot))


def shift(*v):
    m = np.eye(4)
    m[:3, 3] = v
    return m


def at(m, p):
    p = np.asarray(p, float)
    return p @ m[:3, :3].T + m[:3, 3]


def onto(a, b):
    """The least turn from one direction to another."""
    a, b = unit(a), unit(b)
    axis = np.cross(a, b)
    size = np.linalg.norm(axis)
    return about(axis / size, math.atan2(size, a @ b), (0, 0, 0))[:, :3] if size > 1e-9 else np.eye(3)


def middle_joint(start, goal, upper, lower, pole):
    """Where the knee or elbow of a limb goes that reaches from `start` to `goal`, on the side of `pole`. Then the place reached."""
    to = np.asarray(goal, float) - start
    far = min(np.linalg.norm(to), (upper + lower) * 0.997)
    along = unit(to)
    x = (upper ** 2 - lower ** 2 + far ** 2) / (2 * far)
    out = np.asarray(pole, float) - along * (along @ pole)
    return start + along * x + unit(out) * math.sqrt(max(upper ** 2 - x ** 2, 0)), start + along * far


def smooth(k):
    k = min(max(k, 0), 1)
    return k * k * (3 - 2 * k)


def through(t, *keys):
    """A smooth way through (time, place) keys, at rest at both ends."""
    times, places = [k[0] for k in keys], [np.asarray(k[1], float) for k in keys]
    if t <= times[0]:
        return places[0]
    for i in range(len(keys) - 1):
        if t <= times[i + 1]:
            wide = times[i + 1] - times[i]
            k = (t - times[i]) / wide
            slope = lambda j: 0 * places[j] if j in (0, len(keys) - 1) else (places[j + 1] - places[j - 1]) / (times[j + 1] - times[j - 1])
            return ((2 * k ** 3 - 3 * k ** 2 + 1) * places[i] + (k ** 3 - 2 * k ** 2 + k) * wide * slope(i)
                    + (3 * k ** 2 - 2 * k ** 3) * places[i + 1] + (k ** 3 - k ** 2) * wide * slope(i + 1))
    return places[-1]


# ---- a man ----

UPPER, LOWER, PALM = 0.295 * M, 0.265 * M, 0.085 * M
SHOULDER = np.array([0.178, 0.0, 0.285]) * M  # From the waist, on his left.
NAPE = np.array([0, 0.012, 0.375]) * M
WAIST = 1.10 * M


def arm_frames(shoulder, hand, grip, along, pole):
    """Upper arm, forearm and hand of an arm whose closed hand is about `grip`, along a rod in the direction `grip` points."""
    hold = np.asarray(hand, float)
    wrist = hold - unit(along) * PALM
    elbow, wrist = middle_joint(shoulder, wrist, UPPER, LOWER, pole)
    hinge = unit(np.cross(pole, wrist - shoulder))
    one, two = unit(elbow - shoulder), unit(wrist - elbow)
    along = unit(along)
    rod = unit(grip - along * (along @ grip))
    return (frame(shoulder, hinge, one, np.cross(hinge, one)), frame(elbow, hinge, two, np.cross(hinge, two)),
            frame(wrist, np.cross(along, rod), along, rod))


def trunk_frames(feet, hips, chest, head, lean=0.0, nod=0.0, sway=(0, 0, 0), tilt=0.0):
    """Hips, chest and head of a man standing at `feet`. Turns are in degrees from ahead toward his right."""
    low = shift(*(np.array([*feet, FLOOR + 0.92 * M]) + sway)) @ turn((0, 0, 1), hips)
    waist = shift(*(np.array([*feet, FLOOR + WAIST]) + np.asarray(sway) * 1.1))
    up = waist @ turn((0, 0, 1), chest) @ turn((1, 0, 0), -lean) @ turn((0, 1, 0), tilt)
    nape = at(up, NAPE)
    return low, up, shift(*nape) @ turn((0, 0, 1), head) @ turn((1, 0, 0), -nod)


# ---- the archer ----

ARCHER_AT, DRIVER_AT = (-3.0, -12.5), (3.35, -11.7)
# Where he aims, in degrees from ahead toward his right: between orders out over the open side, so that the bow stands against the
# ground and not against the crew, and to the front for the shot. He is built between the two, so his waist twists half as far.
WATCHES, BUILT = 90, 45
LEAN = -14  # How far the bow leans, in degrees.
REACH, PULLED, BRACED = 7.55, 8.2, 2.1
RISE = 1.0  # The arrow lies over his closed hand, this far above the middle of the grip, so that it also clears his forearm.
ARROW = 10.8
LIMB = 1.5  # Where a limb begins to bend, from the grip.
# Half the bow at full draw: along it, and toward the target.
STAVE = np.array([(0, 0.0), (1.3, 0.10), (3.2, -0.15), (5.4, -0.95), (7.2, -1.95), (8.6, -2.55), (9.5, -2.45)])
SPRINGS = 15  # Degrees that each limb opens as the string goes home.


def archer(aim, chest=None, hips=None, drawn=1.0, hand=None, low=0.0, flip=0.0, sway=(0, 0, 0), arrow=None, head=None, pull=0.0, elbow=None, near=0.0):
    """The frames of the archer's bones. `aim` is where the bow points. `hand` is the drawing hand's place, if it is off the string, and
    `elbow` which way that elbow then points, in the measures of his chest. `near` is how far he brings the bow in."""
    chest = aim + 68 if chest is None else chest
    hips = BUILT + 60 + (aim - BUILT) * 0.45 if hips is None else hips
    f = dict(zip(("hips", "chest", "head"), trunk_frames(ARCHER_AT, hips, chest, aim + 8 if head is None else head, 0, 2, sway, -3)))
    way = np.array([-math.sin(math.radians(aim)) * math.cos(low), math.cos(math.radians(aim)) * math.cos(low), -math.sin(low)])
    side = unit(np.cross(way, (0, 0, 1)))
    up = np.cross(side, way)
    c, s = math.cos(math.radians(LEAN)), math.sin(math.radians(LEAN))
    side, up = side * c - up * s, up * c + side * s
    left = at(f["chest"], SHOULDER)
    grip = left + way * (REACH - near) + np.array([0, 0, 0.1])
    # The bow turns forward in the hand as the string goes home.
    bow = frame(grip, side, way, up) @ turn((1, 0, 0), -flip)
    f["bow"] = bow
    opens = SPRINGS * (1 - drawn)
    f["bow_top"] = bow @ turn((1, 0, 0), -opens, (0, 0, LIMB))
    f["bow_foot"] = bow @ turn((1, 0, 0), opens, (0, 0, -LIMB))
    ends = [at(f["bow_top"], (0, STAVE[-1, 1], STAVE[-1, 0])), at(f["bow_foot"], (0, STAVE[-1, 1], -STAVE[-1, 0]))]
    home = (ends[0] + ends[1]) / 2
    nock = home * (1 - drawn) + (grip - way * (PULLED + pull)) * drawn + up * RISE
    for name, end in zip(("string_top", "string_foot"), ends):
        f[name] = frame(end, bow[:3, 0], nock - end, np.cross(bow[:3, 0], unit(nock - end)))
    f["arm"], f["forearm"], f["hand"] = arm_frames(left, grip, up, way * 0.96 - up * 0.10, np.array([0, 0, -1.0]) + side * 0.55)
    right = at(f["chest"], SHOULDER * (-1, 1, 1))
    held = nock - way * 0.25 if hand is None else np.asarray(hand, float)
    behind = -way * 1.0 + (0, 0, 0.32)
    if hand is not None:
        behind = -way * 0.8 - f["chest"][:3, 0] * 0.7 + (0, 0, -0.25)
    along = unit(way * 0.9 + unit(held - right) * 0.8) if hand is None else unit(held - right - behind * 1.5)
    # The arm lies along the arrow, so the elbow turns about it: back and up at full draw, and out before him as he reaches for the string.
    round_ = math.radians(-50 + 155 * (1 - drawn))
    bent = (np.array([0, 0, 1.0]) * math.cos(round_) + np.cross((0, 0, 1), way) * math.sin(round_)) if elbow is None else f["chest"][:3, :3] @ elbow
    f["draw_arm"], f["draw_forearm"], f["draw_hand"] = arm_frames(right, held, up, along, bent)
    if arrow is None:
        tail, ahead = nock, unit(grip + side * 0.35 + up * RISE - nock)
    else:
        tail, ahead = arrow
    across = unit(np.cross(ahead, (0.1, 0.2, 1.0)))
    f["arrow"] = frame(tail, across, ahead, np.cross(across, ahead))
    return f


QUIVER, QUIVER_WAY = np.array([-CAR["body width"] / 2 - 0.85, -13.5, FLOOR + 0.2]), unit((-0.04, -0.10, 1.0))
MOUTH = QUIVER + QUIVER_WAY * 0.62 * M


def stance(i):
    """Where he aims in row `i` of the shot, and how his body and bow go with it."""
    aim = WATCHES * (1 - smooth(i / 10)) if i < LOOSES else WATCHES * smooth((i - 28) / (SHOT - 1 - 28))
    open_ = smooth((i - LOOSES) / 7) * (1 - smooth((i - CLEARS) / 9))
    # To reach the string at rest he brings the bow in and his right shoulder forward.
    meets = smooth((i - CLEARS) / (NOCKS - CLEARS)) * (1 - smooth((i - NOCKS - 1) / 7))
    chest = aim + 68 - 2.5 * smooth((i - 9) / 5) * (i <= LOOSES) - 20 * open_ - 34 * meets
    return {"aim": aim, "chest": chest, "near": 2.4 * meets, "low": math.radians(20) * smooth((i - 16) / 6) * (1 - smooth((i - 28) / 9)),
            "flip": 16 * smooth((i - LOOSES) / 3) * (1 - smooth((i - 18) / 7)), "sway": np.array([-0.25, 0, -0.55]) * open_}


def shot(i):
    """The archer in row `i` of the shot: he turns to the front, looses, follows through, draws an arrow up out of the quiver on the
    car, nocks it, and turns back as he pulls."""
    if i <= LOOSES:
        return archer(**stance(i), drawn=1, pull=0.35 * smooth((i - 8) / 6))
    if i >= NOCKS:
        return archer(**stance(i), drawn=smooth((i - NOCKS) / (SHOT - 1 - NOCKS)))
    inside = lambda f, p: at(np.linalg.inv(f["chest"]), p)
    free, first, last = archer(**stance(i), drawn=0), shot(LOOSES), shot(NOCKS)
    shoulder = SHOULDER * (-1, 1, 1)
    # Where his hand is over the mouth of the quiver: with the arrow's point just off the bottom, and with it out in the open.
    low, high = MOUTH + QUIVER_WAY * (ARROW - 6.4), MOUTH + QUIVER_WAY * (ARROW + 0.6)
    held = lambda f: inside(f, at(f["draw_hand"], (0, PALM, 0)))
    if i < TAKES:
        # In the measures of his chest: from his cheek out before his shoulder and down to the quiver.
        start = held(first)
        place = through(i, (LOOSES, start), (LOOSES + 2, start + (0.3, 2.4, 0.6)), (LOOSES + 5, shoulder + (-1.4, 4.6, -1.5)), (TAKES, inside(archer(**stance(TAKES)), low)))
    elif i <= CLEARS:
        place = inside(free, low + (high - low) * smooth((i - TAKES) / (CLEARS - TAKES)))
    else:
        out, end = inside(archer(**stance(CLEARS)), high), held(last)
        place = through(i, (CLEARS, out), ((CLEARS + NOCKS) / 2, (out + end) / 2 + (-0.6, 1.6, 0.4)), (NOCKS, end))
    hand = at(free["chest"], place)

    def bend(f):
        """Which way his elbow is from the line between shoulder and wrist."""
        middle, wrist = (inside(f, f[name][:3, 3]) - shoulder for name in ("draw_forearm", "draw_hand"))
        return unit(middle - unit(wrist) * (middle @ unit(wrist)))

    elbow = through(i, (LOOSES, bend(first)), (LOOSES + 3, unit((-0.8, -0.2, 0.6))), (TAKES, unit((-0.45, -1, 0.1))), (CLEARS, unit((-1, -0.3, -0.2))), (NOCKS, bend(last)))
    k = smooth((i - CLEARS) / (NOCKS - CLEARS))
    ahead = unit(-QUIVER_WAY * (1 - k) + last["arrow"][:3, 1] * k + np.array([-0.5, 0.2, 0]) * k * (1 - k))
    f = archer(**stance(i), drawn=0.35 if i == LOOSES + 1 else 0, hand=hand, arrow=(hand + ahead * 0.3, ahead), elbow=elbow)
    if i < TAKES:
        # The page draws the arrow that flies. His own is gone at the bow in the next row, and comes back in his hand at the quiver.
        spot = at(f["bow"], (0.35, 0.3, RISE)) if i < LOOSES + 4 else MOUTH
        f["arrow"] = frame(spot, *(np.eye(3) * 1e-4))
    return f


# ---- the driver ----

def driver(rein=0.0, look=0.0, sway=(0, 0, 0), lean=9.0, tug=0.0, nod=6.0):
    """The driver's frames. He stands to the front with bent elbows, a pair of reins in each hand."""
    f = dict(zip(("driver_hips", "driver_chest", "driver_head"), trunk_frames(DRIVER_AT, 0, look * 0.25, look, lean, nod, sway)))
    for name, s, more in (("left", 1, 0), ("right", -1, tug)):
        hold = np.array([DRIVER_AT[0] + s * 0.135 * M, DRIVER_AT[1] + 0.40 * M - rein - more, FLOOR + 1.13 * M + 0.35 * (rein + more)]) + np.asarray(sway) * 0.6
        joint = at(f["driver_chest"], SHOULDER * (s, 1, 1))
        f[f"{name}_arm"], f[f"{name}_forearm"], f[f"{name}_hand"] = arm_frames(
            joint, hold, np.array([0.15 * s, 0.25, 1.0]), np.array([-0.18 * s, 1.0, 0.02]), np.array([0.55 * s, -0.35, -1.0]))
    return f


# ---- the horses ----

LEGS = {"fore_l": (6, 7, 8), "fore_r": (9, 10, 11), "hind_l": (12, 13, 14), "hind_r": (15, 16, 17)}
JOINT = {2: (0, 8.87, 21.63), 3: (0.73, 15.82, 31.25), 4: (0, -12.27, 24.46), 5: (0, -14.91, 19.36),
         6: (3.77, 7.93, 18.23), 7: (3.73, 7.74, 10.47), 8: (3.70, 6.99, 5.61), 9: (-3.47, 7.93, 18.23), 10: (-3.47, 12.25, 11.80), 11: (-3.47, 7.85, 9.55),
         12: (3.77, -6.61, 18.61), 13: (3.86, -10.47, 11.17), 14: (3.93, -12.36, 6.02), 15: (-3.77, -6.61, 18.61), 16: (-4.18, -10.62, 11.26), 17: (-4.45, -9.06, 5.96)}
JOINT = {k: np.array(v, float) for k, v in JOINT.items()}
# Where each fetlock is over a planted hoof, and how far that hoof is turned from the way it was built: the Horseman lifts one.
PLANTED = {"fore_l": (JOINT[8], 0), "fore_r": (np.array([-3.55, 8.35, 5.61]), 64), "hind_l": (JOINT[14], 0), "hind_r": (JOINT[17], 0)}


class Horse:
    """One horse in its place. The right one is the left in a mirror, so the two step apart."""

    def __init__(self, side, source):
        self.side, (self.x, self.y) = side, HORSES[side]
        self.flip = 1 if side == "left" else -1
        self.source, self.head, self.body, self.plume = source, f"head.{side}", f"body.{side}", f"plume.{side}"
        self.names = {i + 1: f"{b}.{side}" for i, b in enumerate(HORSE_BONES)} | {31: self.head}
        self.put = np.eye(4)
        self.put[0, 0], self.put[1, 1], self.put[2, 2] = self.flip * HORSE, HORSE, HORSE
        self.put[:3, 3] = self.x, self.y, STONE * (1 - HORSE)

    def place(self, p):
        return at(self.put, p)

    def bit(self, rein):
        q = self.source.take([REINS[rein]]).p
        return self.place(q[q[:, 1] > q[:, 1].max() - 0.8].mean(0))

    def pose(self, body=None, neck=(0, 0), head=(0, 0), tail=(0, 0), lifts=None, plume=(0, 0)):
        """The matrices of its bones. Turns are pairs of degrees: up and down, then to the side. `lifts` is, for each leg, how far
        its fetlock is from where it stands, and how far its hoof is tipped."""
        m = {1: np.eye(4) if body is None else body}

        def hung(bone, on, up, side_, roll=0.0):
            j = JOINT[bone]
            m[bone] = shift(*at(m[on], j)) @ np.block([[m[on][:3, :3], np.zeros((3, 1))], [np.zeros((1, 3)), 1]]) @ turn((1, 0, 0), up) @ turn((0, 0, 1), side_) @ turn((0, 1, 0), roll) @ shift(*-j)

        hung(2, 1, *neck)
        hung(3, 2, *head)
        hung(4, 1, tail[0] * 0.5, 0, tail[1] * 0.5)
        hung(5, 4, tail[0], 0, tail[1])
        for leg, (a, b, c) in LEGS.items():
            (stands, flat), (off, tip) = PLANTED[leg], (lifts or {}).get(leg, ((0, 0, 0), 0))
            start = at(m[1], JOINT[a])
            upper, lower = np.linalg.norm(JOINT[b] - JOINT[a]), np.linalg.norm(JOINT[c] - JOINT[b])
            knee, end = middle_joint(start, stands + np.asarray(off, float), upper, lower, (0, 1.0 if leg.startswith("fore") else -1.0, 0))
            for bone, p, q, joint in ((a, start, knee, b), (b, knee, end, c)):
                r = onto(JOINT[joint] - JOINT[bone], q - p)
                m[bone] = shift(*p) @ np.block([[r, np.zeros((3, 1))], [np.zeros((1, 3)), 1]]) @ shift(*-JOINT[bone])
            m[c] = shift(*end) @ turn((1, 0, 0), flat + tip) @ shift(*-JOINT[c])
        back = np.linalg.inv(self.put)
        out = {self.names[k]: self.put @ v @ back for k, v in m.items()}
        foot = self.crown
        out[self.plume] = shift(*at(out[self.head], foot)) @ np.block([[out[self.head][:3, :3], np.zeros((3, 1))], [np.zeros((1, 3)), 1]]) @ turn((1, 0, 0), plume[0]) @ turn((0, 1, 0), plume[1]) @ shift(*-foot)
        return out


# Diagonal pairs alternate (Clayton and Hobbs, https://doi.org/10.3390/ani9100763).
# The horses are mirror images. Offset the right by half a round so their left hooves move together.
LIFTS = {"fore_l": 0.75, "hind_r": 0.75, "fore_r": 0.25, "hind_l": 0.25}
SWING, APART = 0.5, 0.5


def rise_at(phase):
    # Leave room to straighten the supporting legs at either end of the stride.
    return -1.35 - 0.18 * math.cos(2 * math.tau * phase)


def trot(horse, phase):
    """The fetlock goes back under the body at a steady speed, then the hoof folds and reaches ahead."""
    lifts = {}
    for leg, start in LIFTS.items():
        s = ((phase - start) % 1) / SWING
        fore = leg.startswith("fore")
        # Centre the swing under the shoulder or just behind the hip. The sculpt stands with its hind legs apart.
        center = JOINT[LEGS[leg][0]][1] - (0 if fore else 1.4)
        reach = 4.2 if fore else 5.0
        ahead = center - PLANTED[leg][0][1] + reach * (2 * smooth(s) - 1 if s < 1 else 3 - 2 * s)
        up = math.sin(math.pi * s) ** 1.4 if s < 1 else 0
        lifts[leg] = ((0, ahead, (4.6 if fore else 3.8) * up), -(58 if fore else 36) * up)
    beat = math.tau * 2 * phase
    rise = rise_at(phase)
    body = shift(0, 0, rise) @ turn((1, 0, 0), 0.7 * math.sin(beat - 0.6), (0, 0, 20)) @ turn((0, 1, 0), 0.8 * math.sin(math.tau * phase), (0, 0, 20))
    return horse.pose(body, (2.6 * math.sin(beat - 2.2) - 1.0, 0), (-2.4 * math.sin(beat - 2.8), 0), (-9 + 3 * math.sin(beat), 7 * math.sin(math.tau * phase)), lifts,
                      (7 * math.sin(beat - 3.6) + 5, 3 * math.sin(math.tau * phase)))


def blanket(model, sheet, horse, tree):
    rows, across = model.sides(5, 3, 3), model.sides(8, 6, 6)
    out, reachdown, axis = model.sides(0.66, 0.42, 0.36), 1.98, 19.6
    p, uv = [], []
    for i in range(-1, rows + 1):
        k = min(max(i, 0), rows - 1) / (rows - 1)
        y = -9.8 + 13.6 * k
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
    model.add(p, t, sheet.place("blanket", np.array(uv)[t]), horse.body, 60)


def plume(model, sheet, horse, tree):
    lathe(model, sheet, horse.crown + (0, 0, -0.35), (0, -0.12, 1), [(0, 0.72), (0.5, 0.80), (1.2, 0.42)][:model.sides(3, 3, 2)], "gold",
          model.sides(6, 4, 3), horse.head, gloss=70)
    # Three ostrich feathers in the gilt socket, blue before and behind a white one. Each is a sheet folded along its quill, broadest
    # above its middle, that rises, opens away from the others and curls over at the tip. They are turned apart, so that they show
    # from the front as well as from the side.
    rows = model.sides(6, 4, 3)
    for lean_, high, twist, colour in ((0.95, 4.8, 28, "blue feather"), (0.0, 5.8, -38, "white feather"), (-0.95, 5.0, 28, "blue feather")):
        p, w, share = [], [], []
        c, s = math.cos(math.radians(twist)), math.sin(math.radians(twist))
        for i in range(rows):
            k = i / (rows - 1)
            wide = 1.28 * (0.16 + math.sin(math.pi * (0.10 + 0.80 * k)) ** 0.8) * (0.62 if k == 1 else 1) * (0.45 + 0.75 * k)
            curl = max(k - 0.5, 0) / 0.5
            middle = np.array([0, lean_ * (0.25 + 1.9 * k ** 1.3) + (0.8 * lean_ - 0.3) * curl ** 2, 0.7 + high * (k - 0.14 * curl ** 2)])
            for q, fold, u in ((-1, -0.30, 0), (0, 0.30, 0.5), (1, -0.30, 1)):
                p.append(horse.crown + middle + (wide * (fold * c - q * s), wide * (fold * s + q * c), -0.45 * curl * abs(q)))
                w.append((u, 0.04 + 0.92 * k))
                share.append(smooth(k * 1.6))
        t = grid(rows, 3)
        holds = np.zeros((len(p), len(BONES)))
        holds[:, B[horse.plume]], holds[:, B[horse.head]] = share, 1 - np.array(share)
        model.add(p, t, sheet.place(colour, np.array(w)[t]), holds, 88)


# ---- lofts ----

def shares(*rows):
    """A row of holds from names and shares: ("a", 0.5, "b", 0.5), or one name."""
    out = np.zeros((len(rows), len(BONES)))
    for i, row in enumerate(rows):
        row = (row, 1.0) if isinstance(row, str) else row
        for name, share in zip(row[::2], row[1::2]):
            out[i, B[name]] += share
    return out


def loft(model, sheet, rings, block, holds, spans=(0, 1), crease=80, ends=(True, True), gloss=0, turns=1.0):
    """A skin over closed rings of as many points each. `holds` has a row for each ring. The picture goes once round, and from the
    first ring to the last between `spans`."""
    rings = np.asarray(rings, float)
    n, sides = rings.shape[:2]
    p = rings.reshape(-1, 3)
    far = np.r_[0, np.cumsum(np.linalg.norm(np.diff(rings.mean(1), axis=0), axis=1) + 1e-6)]
    v = spans[0] + (spans[1] - spans[0]) * far / far[-1]
    t, uv = [], []
    for i in range(n - 1):
        for k in range(sides):
            a, b, u, w = i * sides + k, i * sides + (k + 1) % sides, k / sides * turns, (k + 1) / sides * turns
            t += [(a, b, b + sides), (a, b + sides, a + sides)]
            uv += [((u, v[i]), (w, v[i]), (w, v[i + 1])), ((u, v[i]), (w, v[i + 1]), (u, v[i + 1]))]
    for on, i in zip(ends, (0, n - 1)):
        for k in range(1, sides - 1) if on else ():
            q = (i * sides, i * sides + k + 1, i * sides + k)
            t.append(q if i == 0 else q[::-1])
            uv.append([(0.5, v[i])] * 3)
    t, uv = np.array(t), np.array(uv)
    if (outward(p, t) != t).any():
        t, uv = t[:, ::-1], uv[:, ::-1]
    model.add(p, t, sheet.place(block, uv), np.repeat(holds, sides, 0), crease, gloss)


def oval(m, middle, wide, deep, sides, square=1.0, first=0.5):
    """A ring about a place in a frame, in its x and y."""
    a = math.tau * (np.arange(sides) + first) / sides
    c, s = np.cos(a), np.sin(a)
    q = np.stack([np.sign(c) * np.abs(c) ** square * wide, np.sign(s) * np.abs(s) ** square * deep, 0 * a], 1)
    return at(m, q + middle)


def round_limb(m, y, wide, deep, sides, off=(0, 0)):
    """A ring across a limb, whose frame points along it with y."""
    a = math.tau * (np.arange(sides) + 0.5) / sides
    return at(m, np.stack([np.cos(a) * wide + off[0], 0 * a + y, np.sin(a) * deep + off[1]], 1))


def between(m, n, k):
    """A frame part way from one to another, for a ring at a joint."""
    axes = m[:3, :3] * (1 - k) + n[:3, :3] * k
    u, _, v = np.linalg.svd(axes)
    return frame(m[:3, 3] * (1 - k) + n[:3, 3] * k, *(u @ v).T)


def arm(model, sheet, f, names, chest, sleeve=None, guard=False):
    """Shoulder to closed hand. The rings stand close at the elbow and the wrist, so both keep their girth as they bend."""
    upper, fore, hand = (f[n] for n in names)
    sides = model.sides(6, 5, 4)
    a, b, c = names
    elbow, wrist = between(upper, fore, 0.5), between(fore, hand, 0.5)
    elbow[:3, 3], wrist[:3, 3] = fore[:3, 3], hand[:3, 3]
    k = M * 0.01
    full = [  # Which of the three copies has each ring. A sleeve hides the rest.
        (round_limb(upper, 11 * k, 5.2 * k, 5.9 * k, sides, (0, 0.3 * k)), a, (1, 1, 1)),
        (round_limb(upper, 19 * k, 4.7 * k, 5.2 * k, sides), a, (1, 0, 0)),
        (round_limb(upper, 26 * k, 4.0 * k, 4.1 * k, sides), (a, 0.86, b, 0.14), (1, 0, 0)),
        (round_limb(elbow, 0, 4.0 * k, 4.3 * k, sides), (a, 0.5, b, 0.5), (1, 1, 1)),
        (round_limb(fore, 3.8 * k, 4.3 * k, 4.4 * k, sides), (a, 0.14, b, 0.86), (1, 0, 0)),
        (round_limb(fore, 9 * k, 4.4 * k, 4.5 * k, sides), b, (1, 1, 0)),
        (round_limb(fore, 23.5 * k, 2.6 * k, 2.9 * k, sides), (b, 0.8, c, 0.2), (1, 0, 0)),
        (round_limb(wrist, 0.4 * k, 2.5 * k, 2.9 * k, sides), (b, 0.4, c, 0.6), (1, 1, 1))]
    rows = [r for r in full if r[2][model.level]]
    loft(model, sheet, [r[0] for r in rows], "limb", shares(*(r[1] for r in rows)), (0.25, 1), ends=(False, False))
    # The closed hand: a blunt mitten that wraps the rod it holds, and a thumb across it.
    q = model.sides(((0, 2.4, 2.9), (4.0, 3.0, 4.3), (9.5, 3.3, 4.6), (12.4, 2.0, 3.6)), ((0, 2.6, 3.0), (10.5, 3.6, 4.8)), ((0, 2.6, 3.0), (10.5, 3.6, 4.8)))
    loft(model, sheet, [round_limb(hand, y * k, w * k, d * k, sides) for y, w, d in q], "hand", shares(*[c] * len(q)), ends=(False, True))
    if model.level == 0:
        tube(model, sheet, at(hand, np.array([(2.6, 3.5, 2.6), (3.9, 7.0, 3.3), (2.6, 10.6, 2.2)]) * k), [1.2 * k, 1.35 * k, 1.0 * k], "skin", 3, c, cap=False)
    if sleeve:
        s = [(round_limb(upper, -4.5 * k, 5.4 * k, 6.2 * k, sides), (chest, 0.8, a, 0.2)), (round_limb(upper, 3 * k, 7.2 * k, 7.9 * k, sides), (chest, 0.3, a, 0.7)),
             (round_limb(upper, 13.5 * k, 7.0 * k, 7.7 * k, sides), a), (round_limb(upper, 13.0 * k, 5.2 * k, 5.6 * k, sides), a)]
        s = s if model.level == 0 else s[1:3]
        loft(model, sheet, [r[0] for r in s], sleeve, shares(*(r[1] for r in s)), (0.20, 0.52), ends=(False, False), turns=0.5)
    if guard:
        s = [round_limb(fore, y * k, r * k, (r + 0.2) * k, sides) for y, r in ((8.0, 4.2), (8.8, 5.2), (21.0, 3.7))[model.sides(0, 1, 1):]]
        loft(model, sheet, s, "leather", shares(*[b] * len(s)), ends=(False, False))


def person(model, sheet, f, names, feet, dress, ankles):
    """Trunk, neck, skirt and legs. `names` are his hips, chest and head."""
    hips, chest, head = (f[n] for n in names)
    low, up, top = names
    k = M * 0.01
    n = model.sides(9, 7, 6)
    ring = lambda m, z, w, d, y=0.0: oval(m, np.array([0, y, z]) * k, w * k, d * k, n, 0.86)
    middle = between(hips, chest, 0.5)
    middle[:3, 3] = chest[:3, 3] - (0, 0, 7 * k)
    trunk = [(ring(chest, 36.5, 5.6, 5.4, 0.6), up, 0), (ring(chest, 33.0, 10.5, 7.6), up, 0), (ring(chest, 29.0, 17.0, 10.2, 0.2), up, 1), (ring(chest, 22.0, 18.0, 12.2, 1.0), up, 0),
             (ring(chest, 14.0, 17.0, 12.2, 1.0), up, 1), (ring(chest, 5.0, 14.8, 10.6, 0.4), (up, 0.9, low, 0.1), 0), (ring(middle, 0, 14.0, 10.2), (up, 0.5, low, 0.5), 1), (ring(hips, 7.0, 15.4, 11.2), (up, 0.1, low, 0.9), 1)]
    trunk = [r for i, r in enumerate(trunk) if (i != 3 if model.level == 0 else r[2])]
    trunk[0] = (ring(chest, 35.0, 7.5, 6.5, 0.6) if model.level else trunk[0][0], up, 0)
    loft(model, sheet, [r[0] for r in trunk], dress["trunk"], shares(*(r[1] for r in trunk)), (0.02, dress["to"]), ends=(True, False))
    if dress["trunk"] == "scales":
        # The corselet's skirt, to the top of the thigh, over the linen.
        s = [ring(hips, 8.0, 15.6, 11.4), ring(hips, -2.0, 19.0, 15.0), ring(hips, -12.0, 21.0, 17.0)][model.sides(0, 1, 1):]
        loft(model, sheet, s, "scales", shares(*[low] * len(s)), (0.62, 1.0), ends=(False, False))
    s = [ring(hips, 10.5, 14.9, 10.9), ring(hips, 4.0, 17.4, 13.0), ring(hips, -14.0, 20.5, 16.4), ring(hips, dress["hem"], 23.5, 19.5)]
    keep = model.sides([0, 1, 2, 3], [0, 1, 3], [0, 3])
    loft(model, sheet, [s[i] for i in keep], dress["skirt"], shares(*[(low, 1.0), (low, 1.0), (low, 0.85, "car", 0.15), (low, 0.6, "car", 0.4)][-len(keep):]), ends=(False, False))
    # A neck, down into the dress.
    joint = between(chest, head, 0.5)
    joint[:3, 3] = head[:3, 3]
    m = model.sides(6, 4, 4)
    neck = [(oval(chest, np.array([0, 0.5, 31]) * k, 5.6 * k, 5.4 * k, m), up), (oval(joint, np.array([0, 0.3, 1.0]) * k, 4.9 * k, 5.2 * k, m), (up, 0.5, top, 0.5)), (oval(head, np.array([0, 1.0, 8]) * k, 4.8 * k, 5.4 * k, m), top)][::model.sides(1, 2, 2)]
    loft(model, sheet, [r[0] for r in neck],
         "limb", shares(*(r[1] for r in neck)), (0.05, 0.3), ends=(False, False))
    # Legs, from under the skirt to bare feet on the floor. The car hides all but their backs.
    m = model.sides(4, 3, 3)
    for ax, ay, yaw in ankles:
        heel = shift(feet[0] + ax * M, feet[1] + ay * M, FLOOR) @ turn((0, 0, 1), yaw)
        hip = np.array([feet[0] + ax * M * 0.55, feet[1] + ay * M * 0.55, FLOOR + 62 * k])
        knee = (hip + heel[:3, 3] + (0, 0, 8 * k)) / 2 + at(turn((0, 0, 1), yaw), (0, 3.0 * k, 9 * k))
        rows = [(hip, 7.0, 7.4), (knee, 5.0, 5.4), (knee * 0.62 + heel[:3, 3] * 0.38 + at(turn((0, 0, 1), yaw), (0, -1.6 * k, 0)), 4.9, 5.6), (heel[:3, 3] + (0, 0, 8 * k), 3.0, 3.4), (heel[:3, 3] + (0, 0, 0.6 * k), 3.4, 4.2)]
        rows = [rows[i] for i in model.sides((1, 2, 3, 4), (1, 4), (1, 4))]
        about_ = turn((0, 0, 1), yaw)
        loft(model, sheet, [oval(shift(*p) @ about_, np.zeros(3), w * k, d * k, m) for p, w, d in rows], "limb", shares(*["car"] * len(rows)), (0.35, 0.95), ends=(False, False))
        if model.level == 0:
            loft(model, sheet, [at(heel, np.array(q) * k) for q in ([(-3.4, -4.5, 0), (3.4, -4.5, 0), (3.0, -4.0, 7), (-3.0, -4.0, 7)], [(-4.2, 9, 0), (4.2, 9, 0), (3.2, 8, 5), (-3.2, 8, 5)], [(-3.8, 19, 0), (3.8, 19, 0), (3.2, 18.5, 2), (-3.2, 18.5, 2)])],
                 "limb", shares("car", "car", "car"), (0.5, 0.9), crease=50)


FACE = 0.545  # The Archer's head at a man's size here.


def head_place(m):
    return lambda p: at(m, (np.asarray(p, float) - (2.35, -0.05, 32.9)) * FACE)


def head_cloth(model, sheet, name, part, posed, head, fall, tail):
    """Linen wound over the hair to the brow, behind the ears and down to the nape. `posed` places the head's own points."""
    tree = part.tree()
    rows, around = model.sides(4, 3, 2), model.sides(10, 7, 6)
    p, uv = [], []
    for i in range(rows + 1):
        k = min(i / (rows - 1), 1)
        for j in range(around):
            a = math.tau * j / around
            low = brow((1 - math.cos(a)) / 2)
            f = max(k, 0.04) * low
            way = np.array([math.sin(a) * math.sin(f), math.cos(a) * math.sin(f), math.cos(f)])
            got = hit(tree, CROWN + way * 9, -way, 9)
            far = np.linalg.norm(got - CROWN) if got is not None else 2.7
            far = max(far, 2.2) + model.sides(0.30, 0.44, 0.5) + 0.10 * math.sin(k * 9)
            if i == rows:
                far -= 0.95
            p.append(CROWN + way * far)
            if i == rows:
                uv.append(uv[-around])
                continue
            # Bands from ear to ear, one behind the other from the brow to the nape.
            back = math.atan2(way[2] + 0.45, way[1] + 1e-9)
            uv.append((0.5 + 0.5 * way[0], min(max((back - 0.35) / 3.6, 0), 1)))
    t = np.array(grid(rows + 1, around, True).tolist() + [(0, j, j + 1) for j in range(1, around - 1)])
    p = np.array(p)
    t = outward(p, t)
    model.add(posed(p), t, sheet.place(name, np.array(uv)[t]), np.repeat(shares(head), len(p), 0), 65)
    # The loose end behind.
    q, w = [], []
    ends = model.sides(4, 2, 2)
    for i in range(ends):
        k = i / (ends - 1)
        for x, y in ((-1, 0), (1, 0), (0.7, -0.6), (-0.7, -0.6)):
            q.append((2.35 + x * (1.45 - 0.50 * k), -2.45 + y - tail * k ** 1.4, 35.1 - 4.0 * k))
            w.append((0.2 + 0.6 * (x > 0), 0.1 + 0.85 * k))
    q = np.array(q)
    t = outward(q, np.array(grid(ends, 4, True).tolist() + [(4 * ends - 4, 4 * ends - 2, 4 * ends - 3), (4 * ends - 4, 4 * ends - 1, 4 * ends - 2)]))
    model.add(posed(q), t, sheet.place(name, np.array(w)[t]), np.repeat(shares(*((head, 1 - 0.75 * i / (ends - 1), fall, 0.75 * i / (ends - 1)) for i in range(ends))), 4, 0), 50)


def weapon(model, sheet, f):
    """The bow at full draw as he is built, its string in two halves, and the arrow."""
    sides = model.sides(4, 3, 3)
    thick = model.sides(0.26, 0.36, 0.52)
    stave = STAVE if model.level == 0 else STAVE[model.sides(None, [0, 2, 4, 5, 6], [0, 2, 4, 6])]
    half = [(a, v, "bow_top") for a, v in stave[1:]]
    points = [(-a, v, "bow_foot") for a, v, _ in half[::-1]] + [(0, 0, "bow")] + half
    held = []
    for a, _, limb in points:
        k = smooth((abs(a) - 0.7) / 1.8)
        held.append(("bow", 1 - k, limb if limb != "bow" else "bow_top", k))
    girth = [thick * (1.30 if abs(a) < 0.5 else 1.12 if abs(a) < 5 else 0.85 if abs(a) < 8 else 0.62) for a, _, _ in points]
    tube(model, sheet, at(f["bow"], [(0, v, a) for a, v, _ in points]), girth, "bow", sides, shares(*held), crease=80, up=f["bow"][:3, 0])
    if model.level == 0:
        tube(model, sheet, at(f["bow"], [(0, 0.06, -0.75), (0, 0.0, 0), (0, 0.06, 0.75)]), thick * 1.6, "gold", 4, "bow", up=f["bow"][:3, 0], cap=False)
    for name in ("string_top", "string_foot"):
        tube(model, sheet, at(f[name], [(0, 0, 0), (0, 1, 0)]), model.sides(0.07, 0.11, 0.17), "string", 3, name, cap=False)
    shaft = model.sides(0.085, 0.14, 0.22)
    # The feathers and the head overlap the shaft, and hang on the same bone.
    long = ARROW - 1.2
    tube(model, sheet, at(f["arrow"], [(0, 0.0, 0), (0, long, 0)]), shaft, "string", 3, "arrow")
    tube(model, sheet, at(f["arrow"], [(0, long - 0.1, 0), (0, long + 0.25, 0), (0, long + 1.2, 0)]), [shaft, shaft * 2.6, 0.02], "bronze", 3, "arrow", cap=False)
    for q in range(model.sides(3, 2, 0)):
        a = math.tau * q / 3 + 0.4
        out = np.array([math.cos(a), 0, math.sin(a)])
        p = at(f["arrow"], [(0, 0.35, 0), out * 0.42 + (0, 0.35, 0), out * 0.36 + (0, 1.5, 0), (0, 2.0, 0)])
        t = np.array([(0, 1, 2), (0, 2, 3)])
        model.add(p, t, sheet.swatch("flights", p, t), "arrow", 40)


# ---- the car ----

def outline(n, inset=0.0):
    """The D of the floor, from its left rear corner round the front to the right one."""
    wide, rear = CAR["body width"] / 2 - inset, AXLE[1] - 0.35
    deep = CAR["body depth"] - inset
    a = np.linspace(0, math.pi, 400)
    p = np.stack([wide * np.sign(np.cos(a)) * np.abs(np.cos(a)) ** 0.62, rear + deep * np.sin(a) ** 0.72], 1)
    far = np.r_[0, np.cumsum(np.linalg.norm(np.diff(p, axis=0), axis=1))]
    along = np.linspace(0, far[-1], n)
    return np.stack([np.interp(along, far, p[:, 0]), np.interp(along, far, p[:, 1])], 1)


def rail_height(y):
    """The top rail, highest in front, comes down in a curve to the rear corners."""
    k = ((AXLE[1] + 4.2 - y) / 4.5).clip(0, 1)
    return FLOOR + CAR["body height"] * (1 - 0.24 * k * k * (3 - 2 * k))


def car(model, sheet, trees):
    n = model.sides(11, 9, 7)
    sides = model.sides(4, 3, 3)
    out, within = outline(n), outline(n, 0.22)
    rail = rail_height(out[:, 1])
    top = FLOOR + (rail - FLOOR) * 0.70
    low = np.full(n, FLOOR - 0.3)
    # The hide covers the lower part of the light bent-wood frame. Above it the side is open under the rail.
    p = np.concatenate([np.c_[out, low], np.c_[out, top], np.c_[within, top], np.c_[within, low]])
    t = np.concatenate([grid(4, n), [(0, n, 2 * n), (0, 2 * n, 3 * n), (n - 1, 3 * n - 1, 2 * n - 1), (n - 1, 4 * n - 1, 3 * n - 1)]])
    faces = outward(p, t)
    uv = sheet.swatch("leather", p, faces)
    spot = np.zeros((len(p), 2))
    spot[:2 * n, 0] = np.tile(np.linspace(0, 1, n), 2)
    spot[:n, 1] = 1
    painted = (faces < 2 * n).all(1)
    uv[painted] = sheet.place("side", spot[faces[painted]])
    model.add(p, faces, uv, "car", 60)
    # The floor, woven of rawhide in its bent frame.
    p = np.concatenate([np.c_[out, np.full(n, FLOOR)], [(*out[0], FLOOR - 0.5), (*out[-1], FLOOR - 0.5)]])
    t = np.array([(0, k + 1, k) for k in range(1, n - 1)] + [(0, n, n + 1), (0, n + 1, n - 1)])
    model.add(p, t, sheet.swatch("oak", p, t), "car", 40)
    tube(model, sheet, np.c_[out, rail], 0.30, "tan", sides, "car", gloss=30)
    if model.level < 2:
        tube(model, sheet, np.c_[out, low], 0.30, "tan", sides, "car", gloss=30)
    posts = model.sides((0, 3, 5, 7, 10), (0, 2, 4, 6, 8), (0, 3, 6))
    for k in posts:
        tube(model, sheet, [(*out[k], low[k] - 0.1), (*out[k], rail[k] + 0.1)], model.sides(0.24, 0.28, 0.34), "gold", sides, "car", gloss=45, cap=False)
    # The pole: from its socket under the rear bar, along under the floor, up in a double curve, and on to the yoke.
    peg = yoke_peg(trees)
    rear = AXLE[1] - 0.3
    front = rear + CAR["body depth"]
    pole = [(0, rear, FLOOR - 0.85), (0, front - 0.6, FLOOR - 0.85), (0, front + 1.8, FLOOR - 0.35), (0, front + 4.8, FLOOR + 1.9), (0, front + 9.0, FLOOR + 5.0), (0, peg[1] - 4.0, peg[2] - 1.5), (0, peg[1] + 0.9, peg[2] - 0.35)]
    thick = [0.36, 0.44, 0.46, 0.42, 0.38, 0.33, 0.28]
    keep = model.sides(range(7), (0, 2, 3, 4, 6), (0, 2, 4, 6))
    tube(model, sheet, [pole[i] for i in keep], [thick[i] for i in keep], "wood", sides, "car", cap=False)
    tube(model, sheet, [(0, peg[1] + 0.7, peg[2] - 0.4), (0, peg[1] + 1.5, peg[2] - 0.05)], [0.42, 0.30], "gold", sides, "car", gloss=70)
    if model.level == 0:
        # Straps from the rail down to the pole, which share the load, and thongs from the pole to the arms of the yoke.
        for k in (n // 2 - model.sides(3, 2, 2), n // 2 + model.sides(3, 2, 2)):
            tube(model, sheet, [(*out[k], rail[k]), (0, front + 3.6, FLOOR + 1.1)], 0.13, "leather", 3, "car", cap=False)
        for s in (-1, 1):
            tube(model, sheet, [(0, peg[1] - 4.2, peg[2] - 1.5), (s * 3.4, peg[1] - 0.1, peg[2] + 0.25)], 0.11, "leather", 3, "car", cap=False)


def wheel(model, sheet, side):
    middle, own = AXLE + (side * CAR["track"] / 2, 0, 0), "wheel.left" if side > 0 else "wheel.right"
    seg = model.sides(18, 12, 10)
    half, inner = 0.30, RADIUS - model.sides(0.66, 0.85, 1.15)
    # A dark hide tyre round the felloe.
    a = math.tau * np.arange(seg) / seg
    ring = lambda d, r: np.stack([0 * a + middle[0] + d, middle[1] + r * np.sin(a), middle[2] + r * np.cos(a)], 1)
    for rows, colour in (((ring(-half, RADIUS), ring(-half, inner), ring(half, inner), ring(half, RADIUS)), "tan"),
                         ((ring(half, RADIUS), ring(-half, RADIUS)), "leather")):
        p = np.concatenate(rows)
        t = grid(len(rows), seg, True)
        # Face away from the middle of the rim.
        e = p[t]
        core = middle + (e.mean(1) - middle) * (0, 1, 1) * ((RADIUS + inner) / 2 / np.linalg.norm((e.mean(1) - middle)[:, 1:], axis=1))[:, None]
        wrong = np.einsum("ij,ij->i", np.cross(e[:, 1] - e[:, 0], e[:, 2] - e[:, 0]), e.mean(1) - core) > 0
        t[wrong] = t[wrong][:, ::-1]
        model.add(p, t, sheet.swatch(colour, p, t), own, 45, 20 if colour == "tan" else 0)
    sides = model.sides(4, 3, 3)
    for k in range(SPOKES):
        w = math.tau * (k + 0.5) / SPOKES
        d = np.array([0, math.sin(w), math.cos(w)])
        tube(model, sheet, [middle + d * 0.4, middle + d * (inner + 0.1)], [[0.37, 0.25], [0.42, 0.32], [0.55, 0.45]][model.level], "red", sides, own, cap=False)
    # The nave is long, so that the wheel can't wobble.
    long = CAR["nave length"] / 2
    hub = [(-long, 0.42), (-0.5, 0.74), (0.5, 0.74), (long, 0.44)]
    lathe(model, sheet, middle, (side, 0, 0), model.sides(hub, [hub[0], hub[2], hub[3]], [hub[2], hub[3]]), "tan", model.sides(7, 4, 3), own, gloss=60)


YOKE_AT = 6.0  # Where the yoke lies on a horse, in the Horseman's measures: just behind the withers.


def yoke_peg(trees):
    team = {s: at(Horse(s, None).put, hit(trees, (0, YOKE_AT, 40), (0, 0, -1))) for s in SIDES}
    return np.array([0, team["left"][1], team["left"][2] + 0.15])


def harness(model, sheet, team, trees):
    """The yoke, a saddle of wood under each arm of it, the neck strap and girth, and the four reins."""
    sides = model.sides(4, 3, 3)
    peg = yoke_peg(trees)
    x, y, z = HORSES["left"][0], peg[1], peg[2] + 0.95
    bar = [(-x - 3.1, y - 0.9, z - 0.1), (-x - 2.3, y - 0.5, z - 0.75), (-x - 1.0, y - 0.1, z - 0.35), (-x, y, z), (-x + 1.8, y, z - 0.35), (0, y, z - 0.85)]
    bar += [(-a, b, c) for a, b, c in bar[-2::-1]]
    width = [0.20, 0.27, 0.32, 0.36, 0.34, 0.40]
    if model.level == 2:
        bar, width = [bar[i] for i in (0, 3, 5, 7, 10)], [width[i] for i in (0, 3, 5)]
    elif model.level:
        bar, width = [bar[i] for i in (0, 1, 3, 5, 7, 9, 10)], [width[i] for i in (0, 1, 3, 5)]
    tube(model, sheet, bar, [*width, *width[-2::-1]], "tan", sides, "car", gloss=30)
    for side, horse in team.items():
        # The saddle's handle stands up through the yoke, and its two legs lie along the shoulders, padded with red hide.
        lathe(model, sheet, (horse.x, y, z + 0.1), (0, 0, 1), [(-0.5, 0.40), (0.55, 0.62), (1.1, 0.28)][model.sides(0, 1, 1):], "gold", model.sides(5, 3, 3), "car", gloss=70)
        half = model.sides(9, 7, 4)
        for wide, back, far, lift, colour in ((0.85, YOKE_AT, 1.35, 0.42, "red"),):
            p, soft = [], []
            count = half if colour == "red" else half + 3
            for dy, out in ((-wide, lift), (wide, lift)):
                for j in range(count):
                    a = (j / (count - 1) * 2 - 1) * far
                    way = np.array([math.sin(a), 0, math.cos(a)])
                    spot = back + dy * (1 - 0.35 * abs(a) / far) + (2.4 * (abs(a) / far) ** 1.6 if colour == "red" else 0)
                    got = hit(trees, np.array([0, spot, 20.0]) + way * 14, -way, 14)
                    p.append((got if got is not None else np.array([0, spot, 20.0]) + way * 5) + way * (out + model.sides(0.06, 0.02, 0.04)))
                    soft.append(abs(a) / far)
            p = horse.place(p)
            t = outward(p, grid(2, count))
            model.add(p, t, sheet.swatch(colour, p, t), horse.body, 45)
        for rein, s in (("in", -1), ("out", 1)):
            bit = horse.bit(rein)
            outer = np.sign(bit[0] - horse.x)
            ring = np.array([horse.x + outer * 1.5, y - 0.2, z + 0.12])
            hand = "left_hand" if side == "left" else "right_hand"
            grip = at(driver()[hand], (0, PALM, outer * 0.12))
            way = np.array([bit, bit * 0.5 + ring * 0.5 + (outer * 0.55, 0, -0.35), ring, ring * 0.66 + grip * 0.34 + (0, 0, -0.55), ring * 0.33 + grip * 0.67 + (0, 0, -0.55), grip, grip + (0, -0.5, -1.5)])
            rows = [horse.head, (horse.head, 0.45, "car", 0.55), "car", ("car", 0.66, hand, 0.34), ("car", 0.33, hand, 0.67), hand, hand]
            few = model.sides([0, 2, 3, 4, 5, 6], [0, 2, 5], [0, 2, 5])
            tube(model, sheet, way[few], model.sides(0.12, 0.17, 0.22), "rein", 3, shares(*(rows[i] for i in few)), crease=80, cap=False)


def cases(model, sheet):
    """The quiver stands at the archer's hand; a bow case is laid aslant across each side of the car, as the reliefs show them."""
    sides = model.sides(6, 4, 3)
    far = 0.62 * M

    def band(a, d, k, r):
        tube(model, sheet, [a + d * (k - 0.25), a + d * (k + 0.25)], r, "gold", sides, "car", gloss=70, cap=False)

    lathe(model, sheet, QUIVER, QUIVER_WAY, model.sides([(0, 0.62), (far, 0.98), (far - 0.6, 0.7)], [(0, 0.6), (far, 0.98)], [(0, 0.6), (far, 0.98)]), "red", sides, "car")
    for k in model.sides((0.07, 0.94), (0.93,), ()):
        band(QUIVER, QUIVER_WAY, far * k, np.interp(k, (0, 1), (0.72, 1.06)))
    count = model.sides(4, 3, 2)
    for k in range(count):
        w = math.tau * k / count
        foot = MOUTH - QUIVER_WAY * 0.6 + (0.42 * math.cos(w), 0.42 * math.sin(w), 0)
        tip = foot + QUIVER_WAY * (2.3 + 0.35 * (k % 3)) + (0.22 * math.cos(w), 0.22 * math.sin(w), 0)
        tube(model, sheet, [foot, foot * 0.35 + tip * 0.65], 0.08, "wood", 3, "car", cap=False) if model.level == 0 else None
        tube(model, sheet, [foot * model.sides(0.45, 0.8, 0.8) + tip * model.sides(0.55, 0.2, 0.2), foot * 0.2 + tip * 0.8, tip][model.sides(0, 0, 1):], [0.10, 0.30, 0.22][model.sides(0, 0, 1):], "flights", 3, "car", cap=False)
    for s in (-1, 1):
        x = s * (CAR["body width"] / 2 + 0.55)
        a, b = np.array([x, AXLE[1] + 4.6, FLOOR + 0.6]), np.array([x, AXLE[1] - (0.2 if s > 0 else -2.4), FLOOR + 0.62 * M])
        d = unit(b - a)
        far = np.linalg.norm(b - a)
        lathe(model, sheet, a, d, model.sides([(0, 0.35), (far * 0.5, 0.78), (far, 0.62)], [(0, 0.5), (far, 0.7)], [(0, 0.5), (far, 0.7)]), "red", sides, "car")
        for k in model.sides((0.1, 0.94), (0.94,), ()):
            band(a, d, far * k, np.interp(k, (0, 0.1, 0.5, 1), (0.42, 0.52, 0.78, 0.62)) + 0.09)


# ---- all of it ----

BODY, FEET, BREAST, BRIDLE = [347], [304, 451, 2081, 2095], [415], [1167]
REINS = {"in": 948, "out": 1610}
HEAD = [1021]


def stone(model, sheet, source):
    c, h, t = source.levels[min(model.level, len(source.levels) - 1)]
    t = t[(h["bones"][t, 0] == 0).all(1)]
    used, t = np.unique(t, return_inverse=True)
    t = t.reshape(-1, 3)
    c = c[used]
    lo, hi = stone_window(source)
    uv = (c["uv"] / 65535.0 - lo) / (hi - lo)
    q = sheet.at["stone"]
    spot = q[0] + uv[:, :1] * (q[1] - q[0]) + uv[:, 1:] * (q[3] - q[0])
    model.add(c["p"], t, spot[t], "stone", 40, 0, c["extra"][t, 0])


def stone_window(source):
    c, h, _ = source.levels[0]
    uv = c["uv"][h["bones"][:, 0] == 0] / 65535.0
    edge = 3 / np.array([source.paint.shape[1], source.paint.shape[0]])
    return uv.min(0) - edge, uv.max(0) + edge


def paint_sheet(horseman, man, elephant):
    sheet = Sheet()
    lo, hi = stone_window(elephant)
    h, w = elephant.paint.shape[:2]
    sheet.block("stone", elephant.paint[int(lo[1] * h):int(hi[1] * h), int(lo[0] * w):int(hi[0] * w)])
    for name, picture in {"blanket": blanket_picture(), "side": side_picture(), "blue feather": feather_picture((58, 92, 156)), "white feather": feather_picture((240, 232, 212)),
                          "striped": cloth_picture(True), "plain": cloth_picture(False), "scales": scale_picture(), "kilt": pleat_picture((58, 90, 148)),
                          "skirt": pleat_picture((150, 50, 36)), "tunic": tunic_picture(), "limb": limb_picture(), "hand": hand_picture()}.items():
        sheet.block(name, picture)
    for name in COLOURS:
        sheet.block(name, swatch(name, 36))
    parts = {}
    for name, source, pieces, colour, density in (("body", horseman, BODY, coat, 0.80), ("feet", horseman, FEET, pastern, 0.55), ("breast", horseman, BREAST, tack, 0.50),
                                                  ("bridle", horseman, BRIDLE, tack, 0.60), ("face", man, HEAD, face, 0.95)):
        parts[name] = source.take(pieces, colour)
        sheet.part(name, parts[name], density)
    sheet.pack()
    parts["whole face"], parts["face"] = parts["face"], uncovered(parts["face"])
    return sheet, parts


def build(level, sheet, parts, horseman, elephant):
    model = Model(level)
    stone(model, sheet, elephant)
    trees = horseman.take(BODY + BREAST).tree()
    # What the cloth covers is never seen, and thinned it would come out through the cloth.
    body = parts["body"]
    corner = body.p[body.t]
    parts["bare"] = only(body, ~((corner[:, :, 1] > -9.2) & (corner[:, :, 1] < 3.0) & (corner[:, :, 2] > 18.5)).all(1))
    top = body.p[(body.p[:, 2] > 32.4) & (body.p[:, 1] > 9)].mean(0)
    team = {s: Horse(s, horseman) for s in SIDES}
    for horse in team.values():
        horse.crown = horse.place(hit(trees, (top[0], top[1] - 0.2, 40), (0, 0, -1)))
        for name, ratio in (("bare", (0.82, 0.34, 0.145)), ("feet", (0.72, 0.30, 0.10)), ("breast", (0.20, 0.10, 0)), ("bridle", (0.48, 0.24, 0))):
            if ratio[level]:
                add_part(model, parts[name], horse.put, spread(parts[name], horse.names), ratio[level])
        blanket(model, sheet, horse, trees)
        plume(model, sheet, horse, trees)
    harness(model, sheet, team, trees)
    car(model, sheet, trees)
    for side in (-1, 1):
        wheel(model, sheet, side)
    reach = CAR["track"] / 2 + CAR["nave length"] / 2 + 0.25
    tube(model, sheet, [AXLE - (reach, 0, 0), AXLE + (reach, 0, 0)], 0.30, "wood", model.sides(6, 4, 3), "car")
    cases(model, sheet)

    f = archer(BUILT) | driver()
    person(model, sheet, f, ("hips", "chest", "head"), ARCHER_AT, {"trunk": "scales", "to": 0.62, "skirt": "kilt", "hem": -36}, ((-0.02, 0.14, 35), (-0.02, -0.14, 100)))
    person(model, sheet, f, ("driver_hips", "driver_chest", "driver_head"), DRIVER_AT, {"trunk": "tunic", "to": 0.98, "skirt": "skirt", "hem": -46}, ((0.10, 0.08, -6), (-0.10, -0.10, 14)))
    arm(model, sheet, f, ("arm", "forearm", "hand"), "chest", "scales", guard=True)
    arm(model, sheet, f, ("draw_arm", "draw_forearm", "draw_hand"), "chest", "scales")
    for s in SIDES:
        arm(model, sheet, f, (f"{s}_arm", f"{s}_forearm", f"{s}_hand"), "driver_chest", "tunic")
    weapon(model, sheet, f)
    for name, cloth, fall, tail in (("head", "striped", "chest", 0.9), ("driver_head", "plain", "driver_chest", 0.7)):
        put = head_place(f[name])
        part = parts["face"]
        q, t, uv, _ = reduce(part, part.p, (0.55, 0.26, 0.14)[level], (0, 0.16, 0.30)[level])
        model.add(put(q), t, uv, name, 80)
        head_cloth(model, sheet, cloth, parts["whole face"], put, name, fall, tail)
    return model, team


def posed(p, holds, pose):
    m = (pose[holds["bones"]] * (holds["shares"][:, :, None, None] / 255.0)).sum(1)
    return np.einsum("nij,nj->ni", m[:, :, :3], p) + m[:, :, 3]


def between_frames(a, b, k, sink):
    """Part of the way from one rigid frame to another: `k` of the turn, and `sink` of the way down."""
    turn_ = Matrix(a[:3, :3].tolist()).to_quaternion().slerp(Matrix(b[:3, :3].tolist()).to_quaternion(), k)
    out = np.eye(4)
    out[:3, :3] = np.array(turn_.to_matrix())
    out[:3, 3] = a[:3, 3] + (b[:3, 3] - a[:3, 3]) * (k, k, sink)
    return out


# Where the bow and the arrow come to lie when he is hit: on the open side of the stone, which the falling team rolls away from.
BOW_LIES = frame((-15.6, -2.0, STONE + 0.60), (0, 0, 1.0), unit((-1.0, -0.12, 0)), unit((0.12, -1.0, 0)))
ARROW_LIES = frame((-18.7, 4.4, STONE + 0.55), unit((0.99, 0.15, 0)), unit((0.15, -0.99, 0)), (0, 0, -1.0))


def dropped(t, m, inverse):
    """The bow and the arrow, let go in the first row of the fall."""
    k = smooth(t / 0.72)
    sink = min(t / 0.72, 1) ** 2
    held = archer(WATCHES, WATCHES + 68)
    # The string goes home as he lets go of it.
    slack = archer(WATCHES, WATCHES + 68, drawn=1 - smooth(t / 0.16))
    bow = between_frames(held["bow"], BOW_LIES, k, sink)
    for name in ("bow", "bow_top", "bow_foot", "string_top", "string_foot"):
        m[B[name]] = (bow @ np.linalg.inv(slack["bow"]) @ slack[name] @ inverse[name])[:3]
    # The arrow slips forward off the string and rolls off his hand, and so clear of his arm, before it drops.
    ahead = held["arrow"].copy()
    ahead[:3, 3] += held["arrow"][:3, 1] * 7.0 * smooth(t / 0.20) + np.array([0, 1.4, 0]) * smooth(t / 0.12)
    m[B["arrow"]] = (between_frames(ahead, ARROW_LIES, smooth((t - 0.08) / 0.70), min(max(t - 0.04, 0) / 0.72, 1) ** 2) @ inverse["arrow"])[:3]


def pulse(t, start, top, end):
    """Up from nothing and back, smoothly."""
    return smooth((t - start) / (top - start) if t < top else (end - t) / (end - top))


def wave(t, times=1, late=0.0):
    return math.sin(math.tau * (times * t - late))


def movements(elephant, team, points, holds):
    """Standing, then the shot, the trot, the fall and the standing clip, which has to be the last."""
    built = archer(BUILT) | driver()
    inverse = {k: np.linalg.inv(v) for k, v in built.items()}

    def row(crew, horses, car_=np.eye(4)):
        m = np.tile(np.eye(4), (len(BONES), 1, 1))
        m[B["car"]] = car_
        for name, v in crew.items():
            m[B[name]] = car_ @ v @ inverse[name]
        for some in horses:
            for name, v in some.items():
                m[B[name]] = v
        return m[:, :3]

    left, right = team["left"], team["right"]
    rest = row(archer(WATCHES) | driver(), [h.pose() for h in team.values()])
    rows = [rest]
    for i in range(SHOT):
        t = i / (SHOT - 1)
        # The string's crack makes the horses toss their heads, one after the other, and the driver takes up the reins.
        tosses = [(10 * pulse(t, 0.36 + late, 0.46 + late, 0.66 + late) - 4 * pulse(t, 0.58 + late, 0.72 + late, 0.95)) for late in (0.0, 0.05)]
        horses = [h.pose(neck=(0.5 * a, 0), head=(0.55 * a, 0), tail=(0, 10 * wave(t) * pulse(t, 0.3, 0.55, 0.95)), plume=(-1.1 * a, 0)) for h, a in zip((left, right), tosses)]
        # He leans aside as the bow comes round, and looks where the arrow goes.
        aside = smooth(min(t / 0.18, (0.92 - t) / 0.16))
        crew = shot(i) | driver(rein=0.5 * pulse(t, 0.38, 0.5, 0.8), look=0, sway=(0.55 * aside, 0.25 * aside, -0.25 * aside), lean=9 + 3 * aside, tug=0.35 * pulse(t, 0.42, 0.54, 0.8))
        rows.append(row(crew, horses))
    for i in range(STEPS):
        t = i / STEPS
        # The car tips about its axle as the withers under the yoke rise and fall, and the crew ride it with loose knees.
        ride = rise_at(t) * HORSE
        tilt = turn((1, 0, 0), math.degrees(ride / 26), AXLE)
        bounce = np.array([0.18 * wave(t, 1, 0.1), 0.10 * wave(t, 2, 0.3), 0.22 * wave(t, 2, 0.35) - 0.25])
        crew = archer(WATCHES + 2 * wave(t, 1, 0.2), sway=bounce) | driver(rein=0.28 * wave(t, 2, 0.1), sway=bounce * (-1, 1, 1), lean=11 + 1.5 * wave(t, 2, 0.4), nod=6 - 1.5 * wave(t, 2, 0.45))
        rows.append(row(crew, [trot(left, t), trot(right, t + APART)], tilt))
    # Everything goes over together, as the other mounted pieces do, and comes to rest on the stone. On the way down the horses kick,
    # the reins go slack, and the bow drops out of his hand.
    fall = elephant.listed["clips"]["fall"]
    solid = (holds["bones"][:, 0] > 0) & ~np.isin(holds["bones"][:, 0], [B[b] for b in ("bow", "bow_top", "bow_foot", "string_top", "string_foot", "arrow")])
    for i in range(FALLS):
        t = i / (FALLS - 1)
        k = t * (fall["count"] - 1)
        a, b = (elephant.poses[fall["first"] + min(int(k) + d, fall["count"] - 1), 1][:, :3] for d in (0, 1))
        u, _, v = np.linalg.svd(a * (1 - k % 1) + b * (k % 1))
        own = u @ v
        limp, kick = smooth(t / 0.7), pulse(t, 0.05, 0.35, 0.95)
        lifts = {"fore_l": ((0, 1.2 * kick, 2.6 * kick + 0.8 * limp), -40 * kick - 22 * limp), "fore_r": ((0, 0.6 * kick, 1.6 * kick + 1.6 * limp), -30 * kick - 30 * limp),
                 "hind_l": ((0, -1.0 * kick, 1.0 * kick + 0.5 * limp), -20 * kick), "hind_r": ((0, 0.8 * limp, 1.3 * kick + 0.9 * limp), -26 * limp)}
        horses = [h.pose(neck=(9 * kick - 7 * limp, 0), head=(-8 * limp, 0), tail=(-14 * kick, 0), lifts=lifts, plume=(-8 * kick, 0)) for h in (left, right)]
        crew = archer(WATCHES - 12 * limp, WATCHES + 68 - 26 * limp, drawn=1 - 0.75 * limp, low=math.radians(58) * limp, sway=(0, 0, -0.8 * limp)) | driver(rein=-0.5 * limp, sway=(0.3 * limp, 0, -1.0 * limp), lean=9 + 16 * limp, nod=6 + 18 * limp)
        m = row(crew, horses)
        q = posed(points, holds, m)[solid] @ own.T
        turned = math.degrees(math.acos(np.clip((np.trace(own) - 1) / 2, -1, 1))) / 87
        if i:
            over = whole(np.c_[own, (-(q[:, 0].min() + q[:, 0].max()) / 2 * min(turned, 1), 0, STONE - q[:, 2].min())])
            m[1:] = [(over @ whole(k))[:3] for k in m[1:]]
            dropped(t, m, inverse)
        else:
            m = rest
        rows.append(m)
    # At rest: one horse lets its head sink and looks aside, the other lifts its own; both flick their tails, their plumes stir, and the
    # crew breathe and look about. Legs, car and stone stay as they are.
    for i in range(STANDS):
        t = i / STANDS
        flick = lambda late: math.sin(math.tau * 2 * ((t - late) % 1)) * math.exp(-((((t - late) % 1) - 0.25) / 0.17) ** 2)
        horses = [left.pose(neck=(-3 + 3 * wave(t, 1, 0.4), 2.5 * wave(t, 1, 0.1)), head=(2.5 * wave(t, 2, 0.3), 4 * wave(t, 1, 0.15)), tail=(0, 13 * flick(0.1)), plume=(4 * wave(t, 2, 0.2), 4 * wave(t, 2, 0.45))),
                  right.pose(neck=(-2 + 3 * wave(t, 1, 0.85), 2 * wave(t, 1, 0.6)), head=(2.5 * wave(t, 2, 0.75), 3 * wave(t, 1, 0.65)), tail=(0, 13 * flick(0.55)), plume=(4 * wave(t, 2, 0.7), 4 * wave(t, 2, 0.95)))]
        breath = np.array([0.18 * wave(t, 1, 0.1), 0.10 * wave(t, 1, 0.3), 0.11 * wave(t, 2) - 0.11])
        crew = archer(WATCHES + 3.0 * wave(t, 1, 0.1), sway=breath, low=math.radians(1.6) * wave(t, 2, 0.2), pull=0.12 * wave(t, 2)) | driver(rein=0.12 * wave(t, 2, 0.3), look=20 * wave(t, 1, 0.55), sway=breath * (-1, 1, 1), lean=9 + 1.2 * wave(t, 2, 0.1))
        rows.append(row(crew, horses))
    clips, first = {}, 1
    for name, count, more in (("strike", SHOT, {"hit": LOOSES / (SHOT - 1), "seconds": 1.0}), ("march", STEPS, {"loop": True, "seconds": 0.5, "stride": 62.354}),
                              ("fall", FALLS, {"seconds": fall["seconds"]}), ("idle", STANDS, {"loop": True, "seconds": 7.0})):
        clips[name] = {"count": count, "first": first} | more
        first += count
    return np.array(rows), clips


def gait():
    """What the renderer has to know of the feet and the wheels (crates/render/src/board/march.rs)."""
    feet = [{"bones": [B[f"{HORSE_BONES[k - 1]}.{side}"] for k in LEGS[leg]], "lift": round((start - ahead) % 1, 3), "swing": SWING}
            for side, ahead in (("left", 0), ("right", APART)) for leg, start in LIFTS.items()]
    wheels = [{"bone": B[f"wheel.{side}"], "axle": [round(float(v), 3) for v in AXLE + (s * CAR["track"] / 2, 0, 0)], "radius": round(RADIUS, 3)}
              for side, s in (("left", 1), ("right", -1))]
    return {"cycles": 1, "passes": True, "feet": feet, "wheels": wheels}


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
    horseman, man, elephant = (Source(n) for n in ("horseman", "archer", "elephant"))
    sheet, parts = paint_sheet(horseman, man, elephant)
    rows, order, levels, start, begin, counts = [], [], [], 0, 0, []
    for level in range(3):
        model, team = build(level, sheet, parts, horseman, elephant)
        c, i = finish(model)
        assert len(c) < 65536
        counts.append(len(i) // 3)
        print(f"level {level}: {len(c)} corners, {counts[-1]} triangles")
        levels.append({"corners": [start, len(c)], "indices": [begin, len(i)]})
        rows.append(c)
        order.append(i)
        start, begin = start + len(c), begin + len(i)
    rows, order = np.concatenate(rows), np.concatenate(order)
    p = rows["c"]["p"].astype(float)
    n = levels[0]["corners"][1]
    poses, clips = movements(elephant, team, p[:n], rows["h"][:n])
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
        "base": {"high": STONE, "radius": 20.0, "rest": -0.8}, "bones": len(BONES), "clips": clips, "format": 1, "gait": gait(),
        "models": {"chariot": {"high": round(float(stands[:, 2].max()), 3), "levels": levels,
                               "radius": round(float(np.hypot(stands[:, 0], stands[:, 1]).max()), 3)}},
        "paint": {"quality": QUALITY, "size": [SHEET, SHEET]}, "poses": len(poses),
        "sha256": {f: hashlib.sha256((out / f).read_bytes()).hexdigest() for f in files},
    }
    (out / "manifest.json").write_text(json.dumps(listed, sort_keys=True) + "\n")
    size = sum((out / f).stat().st_size for f in (*files, "manifest.json"))
    print("total", size, "bytes, high", stands[:, 2].max(), "low", stands[:, 2].min(), "reach", stands.min(0).round(1), stands.max(0).round(1), "bones", len(BONES))
    # Close up the map draws the finest copy, and the middle one again for its shadow: their sum is what a frame pays for (#3476).
    over = [f"copy {i}: {a} triangles, limit {b}" for i, (a, b) in enumerate(zip(counts, SIZES["limits"]["triangles"])) if a > b]
    over += [f"{counts[0] + counts[1]} triangles in the two finer copies"] * (counts[0] + counts[1] > SIZES["limits"]["triangles in the two finer copies together"])
    over += [f"{size} bytes"] * (size > SIZES["limits"]["bytes"])
    if over:
        raise SystemExit("over the limits in chariot-parts.json: " + "; ".join(over))


if __name__ == "__main__":
    import bpy
    from mathutils import Matrix, Vector
    from mathutils.bvhtree import BVHTree
    from PIL import Image

    main()
