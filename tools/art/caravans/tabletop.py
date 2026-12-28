"""Packs the four caravan models for the 3D map into assets/tabletop/caravans, each at three levels of detail.

    blender -b --factory-startup --python-exit-code 1 -P tools/art/caravans/tabletop.py [-- OUT_DIR]

The horses walk: the pack takes the legs, neck and tail of the Horseman's own march (`unit-horseman`), and the load rides
on the horse's body. A wagon, a lorry and a semi hang on bone 0, which never moves. A model's nose points east."""
import json
import math
import sys
from pathlib import Path

import bpy
import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree
from mathutils.kdtree import KDTree
from PIL import Image

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "tabletop")]
import horse
import motor
from pack import pack

OUT = HERE.parents[2] / "assets/tabletop/caravans"
# Map units to a metre. A hex is 72 from corner to corner, and the Horseman's horse 41 long. The smaller a caravan, the
# larger its scale, so that a lone packhorse can still be made out.
SIZE = {"packhorse": 5.6, "wagon": 4.4, "lorry": 4.4, "semi": 3.9}
TRIANGLES = (3200, 1100, 380)
# The skeleton's stone, body, neck, head, tail and legs. The rest is the rider's.
BONES = 18
# What of a horse's outfit moves with the skin under it, and what rides on the body.
SKIN = {"horse", "mane", "eye", "noseband", "headstall"}
BODY = {"collar", "hames", "saddle pad", "back band", "hip strap", "shaft loop", "breeching"}
SWATCH = 16


def rig():
    """The Horseman's mesh in its own pack's measures: corners, their bones, and the poses of its march."""
    listed = json.loads((horse.PACK / "manifest.json").read_text())
    first, count = listed["models"]["horseman"]["levels"][0]["corners"]
    corners = np.fromfile(horse.PACK / "mesh.v", np.dtype([("p", "<f4", 3), ("rest", "u1", 12)]))
    holds = np.fromfile(horse.PACK / "skin.v", np.dtype([("bones", "u1", 4), ("shares", "u1", 4)]))
    poses = np.fromfile(horse.PACK / "poses.f32", "<f4").reshape(listed["poses"], listed["bones"], 3, 4)
    return corners["p"][first:first + count], holds[first:first + count], poses, listed["clips"]["march"]


def join(name, body):
    """One mesh of everything in the scene, with a vertex group for each bone."""
    points, holds, *_ = rig()
    for thing in list(bpy.context.scene.objects):
        thing.data.validate()
        bpy.context.view_layer.objects.active = thing
        for modifier in list(thing.modifiers):
            bpy.ops.object.modifier_apply(modifier=modifier.name)
        thing.data.transform(thing.matrix_world)
        thing.matrix_world.identity()
        kind = thing.name.split(".")[0]
        spots = [v.co for v in thing.data.vertices]
        shares = np.zeros((len(spots), BONES))
        if body and kind in SKIN:
            for k, spot in enumerate(spots):
                # From the caravan's measures back to the pack's.
                p = np.array([-spot.y / body.scale, (body.x - spot.x) / body.scale + body.middle,
                              spot.z / body.scale + body.low])
                near = body.tree.find(p)[1]
                for bone, share in zip(*(holds[near][f] for f in ("bones", "shares"))):
                    if share and bone < BONES:
                        shares[k, bone] += share
            shares[shares.sum(1) == 0, 1] = 1
        else:
            rides = body and (name == "packhorse" or kind in BODY)
            shares[:, 1 if rides else 0] = 1
        shares /= shares.sum(1, keepdims=True)
        for bone in range(BONES):
            group = thing.vertex_groups.new(name=str(bone))
            for k in np.nonzero(shares[:, bone])[0]:
                group.add([int(k)], float(shares[k, bone]), "REPLACE")
        thing.select_set(True)
    bpy.ops.object.join()
    whole = bpy.context.object
    # Triangles first, so that a level's budget is a count of them.
    cut = whole.modifiers.new("cut", "TRIANGULATE")
    bpy.ops.object.modifier_apply(modifier=cut.name)
    return whole


def level(whole, most, k, sheet):
    """The model cut down to so many triangles, on the board: x east, y south, z up."""
    thing = whole.copy()
    thing.data = whole.data.copy()
    bpy.context.scene.collection.objects.link(thing)
    bpy.context.view_layer.objects.active = thing
    count = len(thing.data.polygons)
    if count > most:
        less = thing.modifiers.new("less", "DECIMATE")
        less.ratio, less.use_collapse_triangulate = most / count, True
        bpy.ops.object.modifier_apply(modifier=less.name)
    data = thing.data
    data.use_auto_smooth, data.auto_smooth_angle = True, math.radians(42)
    data.calc_normals_split()
    data.calc_loop_triangles()
    spots = [v.co.copy() for v in data.vertices]
    skin = BVHTree.FromPolygons(spots, [tuple(t.vertices) for t in data.loop_triangles])
    held = np.zeros((len(spots), BONES))
    for v in data.vertices:
        for g in v.groups:
            held[v.index, int(thing.vertex_groups[g.group].name)] = g.weight
    seen, corners, tris = {}, [], []
    for tri in data.loop_triangles:
        colour = data.materials[tri.material_index].name.split(".")[0]
        corner = []
        for loop in tri.loops:
            v, n = data.loops[loop].vertex_index, tuple(round(c, 2) for c in data.loops[loop].normal)
            key = (v, n, colour)
            if key not in seen:
                seen[key] = len(corners)
                corners.append((v, Vector(data.loops[loop].normal).normalized(), colour))
            corner.append(seen[key])
        # The board is left-handed, and so is this mirrored model: a triangle keeps its order.
        tris.append(corner)
    pos = np.array([spots[v] for v, *_ in corners]) * (-k, k, k)
    normal = np.array([n for _, n, _ in corners]) * (-1, 1, 1)
    most_held = np.argsort(-held, axis=1)[:, :4]
    shares = np.take_along_axis(held, most_held, axis=1)
    shares /= shares.sum(1, keepdims=True)
    of = [v for v, *_ in corners]
    out = {
        "pos": pos, "normal": normal, "tris": tris,
        "open": [sky(skin, spots[v], n) for v, n, _ in corners],
        "uv": [sheet.place(c) for *_, c in corners],
        "extra": [(0, 110 if c in SHINES else 0, 0, 0) for *_, c in corners],
        "bones": most_held[of], "weights": shares[of],
    }
    bpy.data.objects.remove(thing)
    return out


# Glass, polished steel and lacquer.
SHINES = {motor.GLASS, motor.STEEL, motor.RED, motor.TEAL, motor.GOLD}
RAYS = [Vector((math.cos(a) * math.sqrt(1 - z * z), math.sin(a) * math.sqrt(1 - z * z), z))
        for z, a in ((1 - (2 * i + 1) / 80, i * 2.39996) for i in range(80))]


def sky(skin, at, normal):
    """How open a place lies: the share of what it faces that nothing within a metre and a half stands in."""
    rays = [r for r in RAYS if r.dot(normal) > 0.05]
    clear = 0
    for ray in rays:
        hit = skin.ray_cast(at + normal * 0.02 + ray * 0.01, ray, 1.5)[0]
        ground = ray.z < 0 and -at.z / ray.z < 1.5
        clear += hit is None and not ground
    return 0.25 + 0.75 * clear / max(1, len(rays))


class Sheet:
    """A flat colour for each paint."""

    def __init__(self):
        self.colours = {}

    def add(self, material):
        name = material.name.split(".")[0]
        self.colours.setdefault(name, tuple(material.diffuse_color)[:3])

    def place(self, name):
        k = list(self.colours).index(name)
        return ((k % 8 + 0.5) / 8, (k // 8 + 0.5) / 8)

    def picture(self):
        out = np.zeros((8 * SWATCH, 8 * SWATCH, 3))
        for k, colour in enumerate(self.colours.values()):
            c = np.array(colour)
            c = np.where(c < 0.0031308, 12.92 * c, 1.055 * c ** (1 / 2.4) - 0.055)
            x, y = k % 8 * SWATCH, k // 8 * SWATCH
            out[y:y + SWATCH, x:x + SWATCH] = c
        return Image.fromarray((out * 255).round().astype("u1"))


class Body:
    """Where the Horseman's horse went in a caravan's measures (`horse.Horse`)."""

    def __init__(self, made, points):
        self.scale, self.x = made.scale, made.x
        # Horse puts the middle of nose and tail at x and its lowest hoof at 0.
        lowest = points[made.used]
        self.middle = (lowest[:, 1].max() + lowest[:, 1].min()) / 2
        self.low = lowest[:, 2].min()
        self.tree = KDTree(len(points))
        for k in made.used:
            self.tree.insert(points[k], int(k))
        self.tree.balance()


def moved(poses, body, k):
    """The rig's poses in a caravan's measures: q = s R p + c, where R turns the pack's south to the board's east."""
    turn = np.array([[0, 1, 0], [-1, 0, 0], [0, 0, 1.0]])
    s = body.scale * k
    c = np.array([-body.x * k - s * body.middle, 0, -s * body.low])
    a = turn @ poses[..., :3] @ turn.T
    t = (poses[..., 3] * s) @ turn.T + c - a @ c
    return np.concatenate([a, t[..., None]], axis=-1)


def main(out):
    points, _, poses, march = rig()
    first, count = march["first"], march["count"]
    legs = poses[first:first + count, :BONES].astype(float)
    models, rows, clips = {}, [np.tile(np.eye(3, 4), (1, BONES, 1, 1))], {}
    sheet = Sheet()
    for name, k in SIZE.items():
        bpy.ops.wm.read_factory_settings(use_empty=True)
        body = None
        if name in ("packhorse", "wagon"):
            horse.build(name == "wagon")
            body = Body(horse.Horse.last, points)
            clips[name] = {"first": sum(map(len, rows)), "count": count, "loop": True,
                           "stride": round(march["stride"] * body.scale * k, 3)}
            rows.append(moved(legs, body, k))
        else:
            getattr(motor, name)()
        whole = join(name, body)
        for material in whole.data.materials:
            sheet.add(material)
        models[name] = [level(whole, most, k, sheet) for most in TRIANGLES]
        print(name, [len(v["tris"]) for v in models[name]], [len(v["pos"]) for v in models[name]])
    pack(out, models, sheet.picture(), poses=np.concatenate(rows), clips=clips)


args = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
main(Path(args[0]).resolve() if args else OUT)
