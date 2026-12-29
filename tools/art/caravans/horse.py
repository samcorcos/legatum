"""The packhorse and the horse-drawn wagon of the caravan set (#3389).

`build(wagon)` adds the model to a cleared scene and returns its objects. Nose toward -X, Z up, ground at z = 0,
1 unit about 1 m. Targets: horse-parts.json. The horse is the Horseman's, read from its pack without rider or tack.
"""
import json
import math
import random
import subprocess
from pathlib import Path

import bpy
import numpy as np
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

# The Horseman's pack is read from Git at this commit, whatever he looks like now: this needs a clone whose history reaches it.
PINNED = "7450f6e19f3f2c27316f774be2e4493509fe028f"


def packed(name):
    """A file of the Horseman's pack as it was when the caravans were built."""
    root, place = Path(__file__).resolve().parents[3], f"assets/tabletop/unit-horseman/{name}"
    got = subprocess.run(["git", "-C", str(root), "show", f"{PINNED}:{place}"], capture_output=True)
    if got.returncode:
        raise SystemExit(f"{place} can't be read at {PINNED}. A shallow clone lacks it: run git fetch --unshallow\n{got.stderr.decode()}")
    return got.stdout


LONG = 2.5
COLOURS = {
    "coat": (0.190, 0.082, 0.036),
    "points": (0.026, 0.020, 0.018),
    "oak": (0.270, 0.160, 0.080),
    "oak dark": (0.130, 0.075, 0.040),
    "flax": (0.620, 0.500, 0.310),
    "flax shade": (0.450, 0.345, 0.200),
    "rope": (0.330, 0.225, 0.110),
    "ochre": (0.640, 0.320, 0.045),
    "madder": (0.330, 0.050, 0.030),
    "leather": (0.075, 0.036, 0.020),
    "iron": (0.070, 0.072, 0.078),
}


def paint(name):
    m = bpy.data.materials.get(name) or bpy.data.materials.new(name)
    m.diffuse_color = (*COLOURS[name], 1)
    m.roughness = 0.75
    return m


def mesh(name, points, faces, colours, smooth=False):
    """One object. `colours` is a colour's name, or a name for each face."""
    data = bpy.data.meshes.new(name)
    data.from_pydata([tuple(p) for p in points], [], [tuple(f) for f in faces])
    names = [colours] * len(faces) if isinstance(colours, str) else list(colours)
    slots = list(dict.fromkeys(names))
    for s in slots:
        data.materials.append(paint(s))
    data.polygons.foreach_set("material_index", [slots.index(n) for n in names])
    data.polygons.foreach_set("use_smooth", [smooth] * len(faces))
    data.update()
    thing = bpy.data.objects.new(name, data)
    bpy.context.scene.collection.objects.link(thing)
    return thing


def thicken(thing, thickness, offset):
    thick = thing.modifiers.new("thick", "SOLIDIFY")
    thick.thickness, thick.offset = thickness, offset
    return thing


def box(name, low, high, colour):
    p = [(x, y, z) for x in (low[0], high[0]) for y in (low[1], high[1]) for z in (low[2], high[2])]
    f = [(0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3)]
    return mesh(name, p, f, colour)


def tube(name, path, radius, colour, sides=6, closed=False):
    """A round bar along a path. `radius` is one number, or one for each point."""
    path = [Vector(p) for p in path]
    n = len(path)
    radii = [radius] * n if isinstance(radius, (int, float)) else radius
    points, faces, side = [], [], None
    for i, p in enumerate(path):
        ahead = path[(i + 1) % n] if closed or i < n - 1 else p
        behind = path[i - 1] if closed or i else p
        along = (ahead - behind).normalized()
        if side is None:
            side = along.cross(Vector((0, 0, 1)) if abs(along.z) < 0.9 else Vector((1, 0, 0)))
        side = (side - along * side.dot(along)).normalized()
        up = along.cross(side)
        for k in range(sides):
            a = math.tau * k / sides
            points.append(p + (side * math.cos(a) + up * math.sin(a)) * radii[i])
    for i in range(n if closed else n - 1):
        j = (i + 1) % n
        for k in range(sides):
            m = (k + 1) % sides
            faces.append((i * sides + k, i * sides + m, j * sides + m, j * sides + k))
    if not closed:
        faces += [tuple(range(sides))[::-1], tuple((n - 1) * sides + k for k in range(sides))]
    return mesh(name, points, faces, colour, True)


def sack(name, at, size, turn, seed, tied=True):
    """A full grain sack lying along its own x: blunt ends, a sagging belly and a tied neck."""
    dice = random.Random(seed)
    rings, sides = 11, 21
    lean = [dice.uniform(-0.05, 0.05) for _ in range(4)]
    points, faces, colours = [], [], []
    for i in range(rings):
        t = -1 + 2 * i / (rings - 1)
        # The neck end (t = -1) gathers in; the sewn end is blunt.
        full = max((1 - abs(t) ** (2.2 if t < 0 else 4.0)) ** (0.62 if t < 0 else 0.45), 0.16)
        for k in range(sides):
            a = math.tau * k / sides
            c, s = math.cos(a), math.sin(a)
            y = math.copysign(abs(c) ** 0.8, c)
            z = math.copysign(abs(s) ** 0.8, s)
            swell = 1 + lean[0] * math.sin(3 * a + 4 * t) + lean[1] * math.sin(2 * a - 3 * t)
            if t < -0.5:
                swell *= 1 + 0.07 * math.cos(7 * a)
            points.append((t * size[0] / 2, y * full * swell * size[1] / 2, z * full * swell * size[2] / 2))
    for i in range(rings - 1):
        for k in range(sides):
            m = (k + 1) % sides
            faces.append((i * sides + k, (i + 1) * sides + k, (i + 1) * sides + m, i * sides + m)[::-1])
            colours.append("flax shade" if i in (0, rings - 2) else "flax")
    faces += [tuple(range(sides)), tuple((rings - 1) * sides + k for k in range(sides))[::-1]]
    colours += ["flax shade"] * 2
    place = Matrix.Translation(at) @ turn.to_4x4()
    things = [mesh(name, [place @ Vector(p) for p in points], faces, colours, True)]
    if tied:
        end = size[0] / 2
        neck = [(-end + 0.02, 0, 0), (-end - 0.025, 0, 0), (-end - 0.09, 0, 0.01)]
        wide = size[2] * 0.11
        things.append(tube(name + " neck", [place @ Vector(p) for p in neck], [wide * 1.1, wide * 0.7, wide * 1.35],
                           "rope", 7))
    return things


def lashing(x, load, radius=0.017):
    """A taut rope round everything in `load`, in the upright plane at `x`."""
    cut = []
    for thing in load:
        at = [v.co for v in thing.data.vertices]
        for a, b in thing.data.edge_keys:
            a, b = at[a], at[b]
            if (a.x < x) != (b.x < x):
                p = a.lerp(b, (x - a.x) / (b.x - a.x))
                cut.append((p.y, p.z))
    cut = sorted(set(cut))

    def half(row):
        out = []
        for p in row:
            while len(out) > 1 and ((out[-1][0] - out[-2][0]) * (p[1] - out[-2][1])
                                    - (out[-1][1] - out[-2][1]) * (p[0] - out[-2][0])) <= 0:
                out.pop()
            out.append(p)
        return out[:-1]

    tube("lashing", [(x, y, z) for y, z in half(cut) + half(cut[::-1])], radius, "rope", 5, True)


class Horse:
    """The Horseman's horse, standing at `x` (its middle), with rays to lay tack on its skin."""

    def __init__(self, x):
        listed = json.loads(packed("manifest.json"))
        level = listed["models"]["horseman"]["levels"][0]
        corner = np.dtype([("p", "<f4", 3), ("rest", "u1", 12)])
        hold = np.dtype([("bones", "u1", 4), ("shares", "u1", 4)])
        first, count = level["corners"]
        corners = np.frombuffer(packed("mesh.v"), corner)[first:first + count]
        holds = np.frombuffer(packed("skin.v"), hold)[first:first + count]
        start, count = level["indices"]
        index = np.frombuffer(packed("mesh.i"), "<u2")[start:start + count].reshape(-1, 3).astype(int)

        spots, weld = np.unique(np.round(corners["p"], 3), axis=0, return_inverse=True)
        weld = weld.ravel()
        tris = weld[index]
        piece = np.arange(len(spots))
        while True:
            low = piece[tris].min(axis=1)
            after = piece.copy()
            for k in range(3):
                np.minimum.at(after, tris[:, k], low)
            if (after == piece).all():
                break
            piece = after
        bone = np.zeros(len(spots), int)
        bone[weld] = holds["bones"][np.arange(len(holds)), holds["shares"].argmax(axis=1)]
        # The body is the piece of skin with the most legs. The hooves and pasterns are pieces of their own.
        body = max(np.unique(piece), key=lambda p: len(set(bone[piece == p]) & set(range(2, 18))))
        own = [p for p in np.unique(piece)
               if p == body or set(bone[piece == p]) <= set(range(6, 18))]
        keep = np.isin(piece[tris[:, 0]], own)
        tris = tris[keep]

        used, tris = np.unique(tris, return_inverse=True)
        # For tabletop.py, which needs the horse's bones: the corners of the pack it came from.
        self.used = np.nonzero(np.isin(weld, used))[0]
        Horse.last = self
        tris = tris.reshape(-1, 3)
        p, bone = spots[used], bone[used]
        nose, tail = p[:, 1].max(), p[:, 1].min()
        scale = LONG / (nose - tail)
        # The pack is left-handed with its nose toward +y; swapping x and y turns it and sets that right.
        p = np.stack([-(p[:, 1] - (nose + tail) / 2), -p[:, 0], p[:, 2] - p[:, 2].min()], axis=1) * scale
        p[:, 0] += x
        self.scale, self.x = scale, x

        middle = p[tris].mean(axis=1)
        limb = bone[tris[:, 0]]
        names = np.full(len(tris), "coat", object)
        names[(limb >= 6) & (middle[:, 2] < 0.62)] = "points"
        names[middle[:, 0] < x - 1.13] = "points"
        names[(limb == 5) | (limb == 4) & (middle[:, 0] > x + 0.98)] = "points"
        self.thing = mesh("horse", p, tris, names, True)
        self.skin = BVHTree.FromPolygons([Vector(v) for v in p.tolist()], tris.tolist())

    def around(self, x, angle, out, lean=0.0, axis=1.02):
        """A point `out` from the skin at `x` along the horse. Angle 0 is the top of the back."""
        way = Vector((lean * math.cos(angle), math.sin(angle), math.cos(angle))).normalized()
        middle = Vector((self.x + x, 0, axis))
        hit = self.skin.ray_cast(middle + way * 1.5, -way, 1.5)[0]
        return (hit if hit else middle + way * 0.3) + way * out

    def cloth(self, name, x0, x1, half, out, colour, edge=None, steps=8, sides=16, lean=0.0, axis=1.02):
        """A cloth or strap laid on the skin between two places, reaching `half` radians down each side."""
        whole = half >= math.pi
        points = [self.around(x0 + (x1 - x0) * i / steps, -half + 2 * half * k / sides, out, lean, axis)
                  for i in range(steps + 1) for k in range(sides + 1)]
        faces, colours = [], []
        for i in range(steps):
            for k in range(sides):
                a = i * (sides + 1) + k
                faces.append((a, a + sides + 1, a + sides + 2, a + 1))
                rim = i in (0, steps - 1) or not whole and k in (0, sides - 1)
                colours.append(edge if edge and rim else colour)
        thing = mesh(name, points, faces, colours, True)
        return thicken(thing, 0.022, -1)

    def lean(self, x, z):
        """The middle of the head or neck across the horse: the head turns a little to one side."""
        sides = [self.skin.ray_cast(Vector((self.x + x, y, z)), Vector((0, -y, 0)), 1)[0] for y in (-1, 1)]
        return sum(p.y for p in sides) / 2 if all(sides) else 0.0

    def eyes(self):
        for y in (-1, 1):
            hit = self.skin.ray_cast(Vector((self.x - 1.055, y, 1.655)), Vector((0, -y, 0)), 1)[0]
            bpy.ops.mesh.primitive_uv_sphere_add(segments=10, ring_count=6, radius=0.025)
            eye = bpy.context.object
            eye.name = "eye"
            eye.data.transform(Matrix.Translation(hit + Vector((0, -y * 0.012, 0))))
            eye.data.materials.append(paint("points"))
            eye.data.polygons.foreach_set("use_smooth", [True] * len(eye.data.polygons))

    def halter(self):
        """Two straps round the head."""
        for name, x, z in (("noseband", -1.03, 1.46), ("headstall", -0.94, 1.66)):
            middle = Vector((self.x + x, self.lean(x, z), z))
            along = Vector((-0.45, 0, -0.89)).normalized()
            up = Vector((-along.z, 0, along.x))
            ring = []
            for k in range(24):
                a = math.tau * k / 24
                d = Vector((0, 1, 0)) * math.cos(a) + up * math.sin(a)
                hit = self.skin.ray_cast(middle, d, 0.4)[0]
                if hit:
                    ring.append(hit + d * 0.008)
            tube(name, ring, 0.017, "leather", 5, True)

    def mane(self):
        """A mane lying over the crest to the near side, with a ragged lower edge."""
        points, faces, steps = [], [], 13
        for i in range(steps):
            x = self.x - 0.93 + 0.45 * i / (steps - 1)
            down = [self.skin.ray_cast(Vector((x, -0.12 + 0.01 * k, 3)), Vector((0, 0, -1)))[0] for k in range(25)]
            crest = max(filter(None, down), key=lambda p: p.z)
            row = [crest + Vector((0, 0.06, -0.01)), crest + Vector((0, 0, 0.04))]
            for drop in (0.03, 0.11, 0.19 + 0.05 * (i % 2)):
                side = Vector((x + drop * 0.25, -1, crest.z - drop))
                hit = self.skin.ray_cast(side, Vector((0, 1, 0)), 1)[0]
                row.append((hit or crest) + Vector((0, -0.024, 0)))
            points += row
        for i in range(steps - 1):
            faces += [(i * 5 + k, i * 5 + k + 1, i * 5 + k + 6, i * 5 + k + 5) for k in range(4)]
        thing = mesh("mane", points, faces, "points")
        thicken(thing, 0.03, 0)


def packhorse():
    horse = Horse(0.0)
    horse.cloth("blanket", -0.22, 0.47, 1.75, 0.04, "ochre", "madder")
    for x in (-0.09, 0.30):
        horse.cloth("girth", x, x + 0.06, math.pi, 0.032, "leather", steps=1, sides=24)
    horse.halter()
    horse.mane()
    horse.eyes()
    top = max(horse.around(x, 0, 0).z for x in (-0.18, 0.05, 0.28))
    # A sawbuck saddle: two crossed pairs of bars on two boards.
    for y in (-1, 1):
        box("saddle board", (-0.25, y * 0.15 - 0.055, top - 0.11), (0.41, y * 0.15 + 0.055, top + 0.05), "oak dark")
        for x in (-0.18, 0.32):
            tube("saddle cross", [(x, y * 0.17, top - 0.01), (x, -y * 0.33, top + 0.27)], 0.030, "oak", 6)
    load = []
    for y in (-1, 1):
        for i, x in enumerate((-0.17, 0.31)):
            tilt = Matrix.Rotation(y * 0.12, 3, "X") @ Matrix.Rotation(math.pi / 2 + 0.06 * (1 - 2 * i), 3, "Y")
            load += sack("side sack", (x, y * 0.47, 1.14), (0.70, 0.32, 0.48), tilt, 11 + i + 2 * y)
    load += sack("top sack", (0.07, 0, top + 0.17), (0.92, 0.56, 0.32), Matrix.Rotation(0.03, 3, "Y"), 5)
    for x in (-0.13, 0.27):
        lashing(x, load)


def wheel(x, y, radius, spokes):
    """One spoked wheel, hub, felloe and iron tyre, standing on the ground."""
    centre, seg = Vector((x, y, radius)), 28

    def ring(name, inner, outer, half, colour):
        points, faces = [], []
        for k in range(seg):
            a = math.tau * k / seg
            for r, w in ((inner, -half), (outer, -half), (outer, half), (inner, half)):
                points.append(centre + Vector((r * math.sin(a), w, r * math.cos(a))))
        for k in range(seg):
            m = (k + 1) % seg
            faces += [(k * 4 + j, k * 4 + (j + 1) % 4, m * 4 + (j + 1) % 4, m * 4 + j)[::-1] for j in range(4)]
        mesh(name, points, faces, colour)

    ring("tyre", radius - 0.028, radius, 0.043, "iron")
    ring("felloe", radius - 0.095, radius - 0.026, 0.036, "madder")
    for k in range(spokes):
        a = math.tau * (k + 0.5) / spokes
        d = Vector((math.sin(a), 0, math.cos(a)))
        tube("spoke", [centre + d * 0.05, centre + d * (radius - 0.07)], [0.028, 0.021], "madder", 5)
    out = 1 if y > 0 else -1
    tube("hub", [centre + Vector((0, out * w, 0)) for w in (-0.10, -0.03, 0.05, 0.13)],
         [0.075, 0.10, 0.09, 0.055], "oak dark", 12)
    tube("hub cap", [centre + Vector((0, out * w, 0)) for w in (0.12, 0.155)], 0.045, "iron", 10)


def freight_wagon():
    horse = Horse(-1.75)
    at = horse.x
    horse.halter()
    horse.mane()
    horse.eyes()
    # Collar, back band, girth and breeching.
    collar = [horse.around(-0.50, math.tau * k / 20, 0.045, 0.55, 1.12) for k in range(20)]
    tube("collar", collar, 0.058, "leather", 8, True)
    hames = [p + (p - Vector((at - 0.5, 0, 1.12))).normalized() * 0.055 for p in collar]
    tube("hames", hames, 0.018, "ochre", 5, True)
    horse.cloth("saddle pad", -0.16, 0.10, 0.95, 0.03, "ochre", "madder", steps=4, sides=10)
    horse.cloth("back band", -0.06, 0.02, math.pi, 0.048, "leather", steps=1, sides=24)
    horse.cloth("hip strap", 0.62, 0.67, 1.5, 0.03, "leather", steps=1, sides=14)

    floor, x0, x1, half = 0.98, 0.18, 2.93, 0.575
    front, rear = 0.62, 2.24
    # Shafts from the front axle to the shoulder, bowed clear of the ribs.
    for y in (-1, 1):
        shaft = [(front - 0.02, y * 0.36, 0.70), (0.10, y * 0.40, 0.80), (at + 0.95, y * 0.47, 0.93),
                 (at + 0.35, y * 0.49, 0.98), (at - 0.20, y * 0.48, 1.00), (at - 0.62, y * 0.42, 1.04)]
        tube("shaft", shaft, [0.045, 0.045, 0.042, 0.038, 0.034, 0.026], "oak", 7)
        band = horse.around(-0.03, y * 1.45, 0.05)
        tube("shaft loop", [band, (at - 0.03, y * 0.49, 1.05), (at - 0.03, y * 0.49, 0.94)], 0.022, "leather", 5)
        hip = horse.around(0.645, y * 1.45, 0.03)
        tube("breeching", [hip, (at + 0.66, y * 0.485, 0.95)], 0.018, "leather", 5)
        shoulder = min(collar, key=lambda p: abs(p.z - 1.0) + (0 if p.y * y > 0 else 9))
        tube("trace", [shoulder, (at - 0.03, y * 0.47, 0.94), (0.10, y * 0.38, 0.74)], 0.015, "leather", 5)
    box("splinter bar", (0.06, -0.46, 0.75), (0.15, 0.46, 0.84), "oak dark")

    # Running gear.
    for x, radius, spokes in ((front, 0.475, 10), (rear, 0.625, 12)):
        box("axle", (x - 0.055, -0.70, radius - 0.055), (x + 0.055, 0.70, radius + 0.055), "oak dark")
        box("bolster", (x - 0.075, -0.50, radius + 0.03), (x + 0.075, 0.50, floor - 0.06), "oak dark")
        for y in (-0.76, 0.76):
            wheel(x, y, radius, spokes)
    tube("reach pole", [(front, 0, 0.50), (rear, 0, 0.64)], 0.045, "oak dark", 6)
    # Bed: sills, floor, two boards a side with the stripe between, stakes and end boards.
    for y in (-0.34, 0.34):
        box("sill", (x0, y - 0.05, floor - 0.09), (x1, y + 0.05, floor), "oak dark")
    box("floor", (x0, -half, floor), (x1, half, floor + 0.045), "oak")
    for y in (-1, 1):
        for z0, z1, out, colour in ((0.04, 0.17, 0.0, "oak"), (0.17, 0.25, 0.006, "ochre"), (0.25, 0.38, 0.0, "oak")):
            a, b = y * (half - 0.04), y * (half + out)
            box("side board", (x0, min(a, b), floor + z0), (x1, max(a, b), floor + z1), colour)
        for x in np.linspace(x0 + 0.08, x1 - 0.08, 5):
            a, b = y * (half - 0.01), y * (half + 0.04)
            box("stake", (x - 0.035, min(a, b), floor - 0.03), (x + 0.035, max(a, b), floor + 0.43), "oak dark")
    for x in (x0 + 0.02, x1 - 0.06):
        box("end board", (x, 0.04 - half, floor + 0.04), (x + 0.04, half - 0.04, floor + 0.40), "oak")
    # The driver's seat is left empty: a board on two brackets.
    box("seat", (x0 - 0.06, -0.50, floor + 0.50), (x0 + 0.27, 0.50, floor + 0.55), "oak")
    for y in (-0.42, 0.42):
        box("seat bracket", (x0 + 0.02, y - 0.025, floor + 0.36), (x0 + 0.16, y + 0.025, floor + 0.51), "iron")

    # Nine sacks: six across the bed in two rows, three lying along the top.
    dice = random.Random(3)
    for i, x in enumerate((0.89, 1.62, 2.35)):
        for y in (-0.27, 0.27):
            turn = Matrix.Rotation((math.pi if i == 2 else 0) + dice.uniform(-0.07, 0.07), 3, "Z")
            sack("sack", (x, y, floor + 0.25), (0.74, 0.54, 0.44), turn, 20 + i + int(y > 0) * 5)
    for i, (x, y, spin) in enumerate(((0.98, 0.03, 1.40), (1.62, -0.03, 1.72), (2.24, 0.02, 1.47))):
        sack("sack", (x, y, floor + 0.585), (0.84, 0.56, 0.40), Matrix.Rotation(spin, 3, "Z"), 40 + i)


def build(wagon: bool):
    """Adds the packhorse, or the horse and wagon, and returns the new objects."""
    before = set(bpy.data.objects)
    (freight_wagon if wagon else packhorse)()
    return [o for o in bpy.data.objects if o not in before]
