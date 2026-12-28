"""Shapes, sheets and joints for the War Elephant's build. Runs inside Blender."""

import bmesh
import bpy
import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree


def smooth(x, a, b):
    t = np.clip((np.asarray(x, float) - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def unit(v):
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-9)


def curve(points, n=160):
    """A smooth line through the points, evenly spaced: places, directions and lengths from the start."""
    p = np.asarray(points, float)
    ends = np.vstack([2 * p[0] - p[1], p, 2 * p[-1] - p[-2]])
    t = np.linspace(0, 1, 40, endpoint=False)[:, None]
    legs = [
        0.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t**2 + (3 * b - a - 3 * c + d) * t**3)
        for a, b, c, d in zip(ends, ends[1:], ends[2:], ends[3:])
    ]
    line = np.vstack([*legs, p[-1:]])
    far = np.r_[0, np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))]
    s = np.linspace(0, far[-1], n)
    line = np.stack([np.interp(s, far, c) for c in line.T], 1)
    return line, unit(np.gradient(line, axis=0)), s


def weld(p, faces):
    """One vertex a place."""
    _, first, same = np.unique(np.round(p, 4), axis=0, return_index=True, return_inverse=True)
    return first, same.ravel()[faces]


def pieces(count, faces):
    """A number for each vertex, the same throughout one connected piece."""
    label = np.arange(count)
    while True:
        low = label[faces].min(1)
        new = label.copy()
        for k in range(3):
            np.minimum.at(new, faces[:, k], low)
        new = new[new]
        if (new == label).all():
            return label
        label = new


def normals(p, faces):
    """Smooth directions, outward: a pack's triangles turn so that their cross product points in."""
    q = p[faces]
    flat = -np.cross(q[:, 1] - q[:, 0], q[:, 2] - q[:, 0])
    out = np.zeros_like(p)
    for k in range(3):
        a, b = q[:, (k + 1) % 3] - q[:, k], q[:, (k + 2) % 3] - q[:, k]
        turn = np.arccos(np.clip((unit(a) * unit(b)).sum(1), -1, 1))
        np.add.at(out, faces[:, k], unit(flat) * turn[:, None])
    return unit(out)


def to_blender(p, faces, uv=None):
    me = bpy.data.meshes.new("m")
    me.from_pydata(p.tolist(), [], faces.tolist())
    if uv is not None:
        me.uv_layers.new(name="uv").data.foreach_set("uv", uv.astype("f4").ravel())
    ob = bpy.data.objects.new("m", me)
    bpy.context.scene.collection.objects.link(ob)
    bpy.context.view_layer.objects.active = ob
    return ob


def from_blender(me):
    me.calc_loop_triangles()
    assert all(len(f.vertices) == 3 for f in me.polygons)
    p, faces = np.empty(len(me.vertices) * 3), np.empty(len(me.polygons) * 3, int)
    me.vertices.foreach_get("co", p)
    me.polygons.foreach_get("vertices", faces)
    uv = None
    if me.uv_layers:
        uv = np.empty(len(me.loops) * 2, "f4")
        me.uv_layers[0].data.foreach_get("uv", uv)
        uv = uv.reshape(-1, 3, 2).astype(float)
    return p.reshape(-1, 3), faces.reshape(-1, 3), uv


def reduce(p, faces, target, uv=None, keep=None):
    """Fewer triangles. `keep`, from 0 to 1 a vertex, holds detail where it is higher."""
    ob = to_blender(p, faces, uv)
    thin = ob.modifiers.new("d", "DECIMATE")
    thin.ratio = target / len(faces)
    thin.use_collapse_triangulate = True
    if keep is not None:
        group = ob.vertex_groups.new(name="keep")
        for i, w in enumerate(keep.tolist()):
            group.add([i], 1 - w, "REPLACE")
        thin.vertex_group = "keep"
        thin.vertex_group_factor = 1
    me = ob.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh()
    out = from_blender(me)
    bpy.data.objects.remove(ob)
    return out


def half(p, faces, *more):
    """What lies at x > 0, cut clean at 0. `more` are per-vertex numbers, carried along."""
    bm = bmesh.new()
    layers = [bm.verts.layers.float.new(str(k)) for k in range(sum(m.shape[1] for m in more))]
    rows = np.hstack(more) if more else np.zeros((len(p), 0))
    verts = []
    for at, row in zip(p.tolist(), rows.tolist()):
        v = bm.verts.new(at)
        for layer, x in zip(layers, row):
            v[layer] = x
        verts.append(v)
    for f in faces.tolist():
        bm.faces.new([verts[i] for i in f])
    everything = bm.verts[:] + bm.edges[:] + bm.faces[:]
    bmesh.ops.bisect_plane(bm, geom=everything, dist=1e-4, plane_co=(0, 0, 0), plane_no=(1, 0, 0), clear_inner=True)
    bmesh.ops.triangulate(bm, faces=bm.faces[:])
    bm.verts.index_update()
    p = np.array([v.co[:] for v in bm.verts])
    rows = np.array([[v[k] for k in layers] for v in bm.verts])
    faces = np.array([[v.index for v in f.verts] for f in bm.faces])
    bm.free()
    p[np.abs(p[:, 0]) < 2e-3, 0] = 0
    return p, faces, rows


def rim(faces):
    """The vertices on an open edge."""
    e = np.sort(np.vstack([faces[:, [0, 1]], faces[:, [1, 2]], faces[:, [2, 0]]]), axis=1)
    e, n = np.unique(e, axis=0, return_counts=True)
    return np.unique(e[n == 1])


def unwrap(p, faces, angle):
    ob = to_blender(p, faces)
    ob.select_set(True)
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.smart_project(angle_limit=np.radians(angle), island_margin=0.002)
    bpy.ops.object.mode_set(mode="OBJECT")
    uv = from_blender(ob.data)[2]
    bpy.data.objects.remove(ob)
    return uv


class Near:
    """Reads a fine mesh's own numbers at the points nearest to others."""

    def __init__(self, p, faces):
        self.p, self.faces = p, faces
        self.tree = BVHTree.FromPolygons(p.tolist(), faces.tolist())

    def at(self, points):
        hit = [self.tree.find_nearest(Vector(q)) for q in points.tolist()]
        tri = self.faces[[h[2] for h in hit]]
        return tri, inside(np.array([h[0][:] for h in hit]), self.p[tri])

    def read(self, points, *values):
        tri, share = self.at(points)
        return [(v[tri] * share.reshape(share.shape + (1,) * (v.ndim - 1))).sum(1) for v in values]

    def ray(self, start, way, far=1e3):
        return self.tree.ray_cast(Vector(start), Vector(way), far)


def inside(q, tri):
    """The shares of a triangle's corners at a point in it."""
    a, b, c = tri[:, 0], tri[:, 1], tri[:, 2]
    n = np.cross(b - a, c - a)
    area = np.maximum((n * n).sum(1), 1e-18)
    u = (np.cross(c - b, q - b) * n).sum(1) / area
    v = (np.cross(a - c, q - c) * n).sum(1) / area
    s = np.clip(np.stack([u, v, 1 - u - v], 1), 0, 1)
    return s / s.sum(1, keepdims=True)


class Sheet:
    """The paint. Rectangles are laid in rows, tallest first."""

    def __init__(self, wide):
        self.wide, self.jobs = wide, []

    def ask(self, w, h, done):
        self.jobs.append((int(np.ceil(w)), int(np.ceil(h)), done))

    def lay(self, gap=2):
        x = y = tall = 0
        spots = []
        for w, h, done in sorted(self.jobs, key=lambda j: (-j[1], -j[0])):
            if x + w + 2 * gap > self.wide:
                x, y, tall = 0, y + tall, 0
            spots.append((done, x + gap, y + gap))
            x, tall = x + w + 2 * gap, max(tall, h + 2 * gap)
        self.high = (y + tall + 63) // 64 * 64
        self.rgb = np.zeros((self.high, self.wide, 3))
        self.full = np.zeros((self.high, self.wide), bool)
        for done, x, y in spots:
            done(x, y)

    def spread(self):
        """Carry the edges' colour out over what nothing uses, so that no far view mixes it in."""
        rgb, full = self.rgb * self.full[..., None], self.full.astype(float)
        steps = []
        while max(full.shape) > 1:
            steps.append((rgb, full))
            pad = [(0, n % 2) for n in full.shape]
            m, n = ((n + 1) // 2 for n in full.shape)
            rgb = np.pad(rgb, pad + [(0, 0)]).reshape(m, 2, n, 2, 3).sum((1, 3))
            full = np.pad(full, pad).reshape(m, 2, n, 2).sum((1, 3))
            rgb, full = rgb / np.maximum(full, 1)[..., None], np.minimum(full, 1)
        for fine, had in reversed(steps):
            wide = rgb.repeat(2, 0).repeat(2, 1)[: had.shape[0], : had.shape[1]]
            rgb = fine + wide * (1 - had)[..., None]
        self.rgb = rgb


def islands(uv):
    """Which island of the unwrapping each triangle is on. Islands meet at the corners they share."""
    flat = uv.reshape(-1, 2)
    first, faces = weld(np.c_[flat * 8, np.zeros(len(flat))], np.arange(len(flat)).reshape(-1, 3))
    return pieces(len(first), faces)[faces[:, 0]]


def place(sheet, p, faces, uv, density):
    """Ask the sheet for a place for every island, at so many texels a unit. Fills `out` with places on the sheet."""
    out, own = np.zeros_like(uv), islands(uv)
    for k in np.unique(own):
        mine = own == k
        q, t = p[faces[mine]], uv[mine]
        solid = np.linalg.norm(np.cross(q[:, 1] - q[:, 0], q[:, 2] - q[:, 0]), axis=1).sum()
        a, b = t[:, 1] - t[:, 0], t[:, 2] - t[:, 0]
        t = t * density * np.sqrt(solid / max(np.abs(a[:, 0] * b[:, 1] - a[:, 1] * b[:, 0]).sum(), 1e-12))
        low = t.reshape(-1, 2).min(0)
        size = t.reshape(-1, 2).max(0) - low

        def done(x, y, mine=mine, t=t, low=low):
            out[mine] = t - low + [x, y]

        sheet.ask(size[0] + 1, size[1] + 1, done)
    return out


def bake(sheet, uv, colour):
    """Paint every texel of the triangles. `colour` is told each texel's triangle and shares."""
    rows, cols, tris, shares = [], [], [], []
    for k, t in enumerate(uv):
        lo = np.maximum(np.floor(t.min(0) - 1.5).astype(int), 0)
        hi = np.minimum(np.ceil(t.max(0) + 1.5).astype(int), [sheet.wide - 1, sheet.high - 1])
        x, y = np.meshgrid(np.arange(lo[0], hi[0] + 1), np.arange(lo[1], hi[1] + 1))
        q = np.stack([x, y], -1).reshape(-1, 2) + 0.5
        d = np.array([t[1] - t[0], t[2] - t[0]])
        area = d[0, 0] * d[1, 1] - d[0, 1] * d[1, 0]
        if abs(area) < 1e-9:
            continue
        r = q - t[0]
        b = (r[:, 0] * d[1, 1] - r[:, 1] * d[1, 0]) / area
        c = (d[0, 0] * r[:, 1] - d[0, 1] * r[:, 0]) / area
        s = np.stack([1 - b - c, b, c], 1)
        # A texel's width past the edge, or half the picture along an edge would be mixed with nothing.
        slack = 1.0 * np.linalg.norm([t[2] - t[1], t[0] - t[2], t[1] - t[0]], axis=1) / abs(area)
        ok = (s > -slack).all(1)
        far = np.maximum(-s[ok].min(1), 0)
        s = np.clip(s[ok], 0, 1)
        rows.append(y.ravel()[ok]), cols.append(x.ravel()[ok])
        tris.append(np.full(ok.sum(), k)), shares.append(np.c_[s / s.sum(1, keepdims=True), far])
    rows, cols, tris, shares = (np.concatenate(v) for v in (rows, cols, tris, shares))
    # Where two triangles claim a texel, the one it lies in has it.
    order = np.argsort(-shares[:, 3], kind="stable")
    rows, cols, tris, shares = rows[order], cols[order], tris[order], shares[order, :3]
    spot = rows * sheet.wide + cols
    last = len(spot) - 1 - np.unique(spot[::-1], return_index=True)[1]
    rows, cols = rows[last], cols[last]
    sheet.rgb[rows, cols] = colour(tris[last], shares[last])
    sheet.full[rows, cols] = True


def noise(q, seed=0):
    """Soft random numbers from 0 to 1 over space."""
    q = np.asarray(q, float) + 1000
    i = np.floor(q).astype("i8")
    f = q - i
    f = f * f * (3 - 2 * f)
    out = 0
    for k in range(8):
        d = np.array([k & 1, k >> 1 & 1, k >> 2])
        h = ((i + d) * [73856093, 19349663, 83492791]).sum(-1) + seed * 9176
        h = (h ^ (h >> 13)) * 1274126177 & 0x7FFFFFFF
        out = out + np.prod(np.where(d, f, 1 - f), -1) * ((h ^ (h >> 16)) % 65536 / 65535)
    return out


def sweep(line, radius, sides, up=(0, 0, 1), flat=1.0, ends=True):
    """A round rod along a line. Returns places, triangles, and for each corner how far along and around it is."""
    line, radius = np.asarray(line, float), np.broadcast_to(radius, len(line))
    way = unit(np.gradient(line, axis=0))
    side = unit(np.cross(way, np.broadcast_to(up, way.shape)))
    top = np.cross(side, way)
    a = np.arange(sides) * 2 * np.pi / sides
    ring = side[:, None] * np.cos(a)[None, :, None] + top[:, None] * (flat * np.sin(a))[None, :, None]
    p = (line[:, None] + ring * radius[:, None, None]).reshape(-1, 3)
    n = len(line)
    faces, uv = [], []
    for i in range(n - 1):
        for j in range(sides):
            k = (j + 1) % sides
            quad = [i * sides + j, i * sides + k, (i + 1) * sides + k, (i + 1) * sides + j]
            t = [(i, j), (i, j + 1), (i + 1, j + 1), (i + 1, j)]
            for c in ((0, 1, 2), (0, 2, 3)):
                faces.append([quad[x] for x in c])
                uv.append([(t[x][0] / (n - 1), t[x][1] / sides) for x in c])
    if ends:
        for i, turn in ((0, -1), (n - 1, 1)):
            for j in range(1, sides - 1):
                faces.append([i * sides, i * sides + j, i * sides + j + 1][::turn])
                uv.append([(i / (n - 1), 0.5)] * 3)
    return outward(p, np.array(faces), np.array(uv, float))


def outward(p, faces, uv):
    """Turn a closed shape's triangles the pack's way: cross products inward."""
    q = p[faces] - p.mean(0)
    if np.einsum("ij,ij->i", q[:, 0], np.cross(q[:, 1], q[:, 2])).sum() > 0:
        faces, uv = faces[:, ::-1], uv[:, ::-1]
    return p, faces, uv


def box(low, high):
    """A box: places, triangles, and on each face the long way along `u`."""
    low, high = np.asarray(low, float), np.asarray(high, float)
    size = high - low
    p, faces, uv = [], [], []
    for axis in range(3):
        a, b = sorted((k for k in range(3) if k != axis), key=lambda k: -size[k])
        for end in (0, 1):
            first = len(p)
            for s, t in ((0, 0), (1, 0), (1, 1), (0, 1)):
                q = low.copy()
                q[axis] = (low, high)[end][axis]
                q[a] += s * size[a]
                q[b] += t * size[b]
                p.append(q)
            for c in ((0, 1, 2), (0, 2, 3)):
                q = np.array(p)[[first + x for x in c]]
                inwards = np.cross(q[1] - q[0], q[2] - q[0]) @ (q[0] - (low + high) / 2) < 0
                c = c if inwards else c[::-1]
                faces.append([first + x for x in c])
                uv.append([((0, size[a], size[a], 0)[x], (0, 0, size[b], size[b])[x]) for x in c])
    return np.array(p), np.array(faces), np.array(uv, float)
