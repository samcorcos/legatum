"""What the close-up copies of a town are built with (`ancient_close.py`): a sheet of painted materials, each at one scale, and a
mesh that takes flat faces, blocks, stubs on a leaning wall, blobs of leaves and turned shapes, and then works out how much sky
each corner sees.

Units and axes are those of `kit.py`. At the closest view a unit is about ten screen pixels, so nothing here is thinner than
0.05, and paint finer than `SCALE` would never show."""
import math

import numpy as np
from PIL import Image

TILE, WIDE = 512, 2048
# Pixels of paint to a map unit.
SCALE = 32
# How far in from the edge of a floor its light is taken again.
RIM = 0.34


def noise(rng, wide, high, x, y):
    """Soft unevenness, blots about x by y pixels, of mean 0 and deviation 1. It runs on over the edges."""
    small = rng.normal(0, 1, (max(2, high // y), max(2, wide // x))).astype('f4')
    small = np.concatenate([small, small[:1]])
    small = np.concatenate([small, small[:, :1]], 1)
    n = np.array(Image.fromarray(small).resize((wide + x, high + y), Image.BICUBIC))[:high, :wide]
    return (n - n.mean()) / n.std()


class Paint:
    """`tiles` are materials of TILE pixels, taken by their place in the world, and `halves` are more of them half as high;
    `patches` are small pictures stretched over a face: cloth, leaves, plain colours. All lie on one sheet."""

    def __init__(self, tiles, halves, patches, leaves=()):
        self.leaves = set(leaves)
        self.image = Image.new('RGB', (WIDE, WIDE))
        self.at, across = {}, WIDE // TILE
        for name, im in tiles.items():
            assert im.size == (TILE, TILE), name
        assert len({*tiles, *halves, *patches}) == len(tiles) + len(halves) + len(patches), 'two paints of one name'
        # Two halves fill the place of one tile.
        places = [(name, im, 2 * k) for k, (name, im) in enumerate(tiles.items())]
        places += [(name, im.crop((0, 0, TILE, TILE // 2)), 2 * len(tiles) + k) for k, (name, im) in enumerate(halves.items())]
        for name, im, k in places:
            x, y = k // 2 % across * TILE, k // 2 // across * TILE + k % 2 * (TILE // 2)
            self.image.paste(im, (x, y))
            self.at[name] = (x, y, *im.size, True)
        first, side = math.ceil((len(tiles) + len(halves) / 2) / across) * TILE, 128
        for k, (name, im) in enumerate(patches.items()):
            x, y = k % (WIDE // side) * side, first + k // (WIDE // side) * side
            self.image.paste(im.resize((side, side), Image.LANCZOS), (x, y))
            self.at[name] = (x, y, side, side, False)
        used = first + math.ceil(len(patches) / (WIDE // side)) * side
        assert used <= WIDE, used
        self.image = self.image.crop((0, 0, WIDE, used))

    def world(self, name):
        return self.at[name][4]

    def size(self, name):
        return np.array(self.at[name][2:4])

    def uv(self, name, u, v):
        """Pixels on a tile, or shares of a patch."""
        x, y, wide, high, world = self.at[name]
        u, v = (u, v) if world else (u * wide, v * high)
        u, v = min(max(u, 3), wide - 3), min(max(v, 3), high - 3)
        return (x + u) / self.image.width, (y + v) / self.image.height


class Mesh:
    def __init__(self, paint, dice):
        self.paint, self.dice = paint, dice
        self.pos, self.normal, self.uv, self.tris, self.shade = [], [], [], [], []
        self.least = []  # Light falls through leaves, so they are never as dark as a wall.

    # ---- faces

    def face(self, points, out, paint, normals=None, uvs=None, shade=1.0):
        """A flat convex face. `out` is about where it looks. `shade` darkens its corners, one number or one each."""
        P = np.array(points, float)
        n = np.cross(P[1] - P[0], P[2] - P[0])
        if np.linalg.norm(n) < 1e-9 and len(P) > 3:
            n = np.cross(P[2] - P[0], P[3] - P[0])
        if np.linalg.norm(n) < 1e-9:
            return
        n = n / np.linalg.norm(n)
        turned = n @ np.array(out, float) < 0
        n = -n if turned else n
        if n[2] < -0.94:
            return  # The view is always from above.
        first = len(self.pos)
        if uvs is None:
            uvs = self.lay(P, n, paint)
            if len(P) == 4 and n[2] > 0.95 and min(np.linalg.norm(P[1] - P[0]), np.linalg.norm(P[2] - P[1])) > 3 * RIM:
                return self.floor(P, n, paint, np.array(uvs), shade)
        N = np.repeat(n[None], len(P), 0) if normals is None else np.array(normals, float)
        self.add(P, N, uvs, paint, shade)
        for b in range(1, len(P) - 1):
            # x east, y south, z up is left-handed, so this is counter-clockwise from outside only when the sum points in.
            self.tris.append((first, first + b, first + b + 1) if turned else (first, first + b + 1, first + b))

    def add(self, P, N, uvs, paint, shade):
        for k in range(len(P)):
            self.pos.append(P[k])
            self.normal.append(N[k] / np.linalg.norm(N[k]))
            self.uv.append(self.paint.uv(paint, *uvs[k]))
            self.shade.append(shade[k] if np.ndim(shade) else shade)
            self.least.append(0.5 if paint in self.paint.leaves else 0.14)

    def sheet(self, rows, normals, uvs, paint, shade=1.0):
        """A curved skin of rows of corners, each shared by the faces round it. Faces without a size are left out."""
        first, wide = len(self.pos), len(rows[0])
        P, N = np.array(rows, float).reshape(-1, 3), np.array(normals, float).reshape(-1, 3)
        self.add(P, N, np.array(uvs, float).reshape(-1, 2), paint, np.array(shade).reshape(-1) if np.ndim(shade) else shade)
        for i in range(len(rows) - 1):
            for k in range(wide - 1):
                a, b, c, d = i * wide + k, i * wide + k + 1, (i + 1) * wide + k + 1, (i + 1) * wide + k
                for x, y, z in ((a, b, c), (a, c, d)):
                    way = np.cross(P[y] - P[x], P[z] - P[x])
                    if np.linalg.norm(way) > 1e-9:
                        # Turned as in `face`.
                        self.tris.append((first + x, first + y, first + z) if way @ (N[x] + N[y] + N[z]) < 0 else (first + x, first + z, first + y))

    def floor(self, P, n, paint, uvs, shade):
        """A wide floor, with a second ring of corners in from its edge: those in the angle of two walls are dark, and alone they
        would darken all of it."""
        middle = P.mean(0)
        share = np.array([1 - RIM * 1.4 / np.linalg.norm(p - middle) for p in P])[:, None]
        Q, V = middle + (P - middle) * share, uvs.mean(0) + (uvs - uvs.mean(0)) * share
        ring = [0, 1, 2, 3, 0]
        shade = np.broadcast_to(shade, 4)
        self.sheet([P[ring], Q[ring]], [n] * 10, [uvs[ring], V[ring]], paint, [shade[ring]] * 2)
        self.face(Q, n, paint, uvs=V, shade=shade)

    def lay(self, P, n, paint):
        """Where a face lies on its paint: as large as in the world and upright, from a place of its own."""
        if abs(n[2]) > 0.95:
            right, up = np.array((1.0, 0, 0)), np.array((0, 1.0, 0))
            edge = P[1] - P[0]
            if np.hypot(*edge[:2]) > 1e-6:
                right = np.array((edge[0], edge[1], 0)) / np.hypot(*edge[:2])
                up = np.array((-right[1], right[0], 0))
        else:
            right = np.array((-n[1], n[0], 0)) / np.hypot(n[0], n[1])
            up = np.cross(n, right)
            up = up if up[2] < 0 else -up
        q = np.stack([P @ right, P @ up], 1)
        q -= q.min(0)
        if not self.paint.world(paint):
            return q / np.maximum(q.max(0), 1e-6)
        q *= SCALE
        size = self.paint.size(paint) - 8
        room = np.maximum(size - q.max(0), 0)
        return q * np.minimum(1, size / np.maximum(q.max(0), 1)) + 4 + self.dice.random(2) * room

    def both(self, points, out, paint, **more):
        """A thin sheet, seen from either side. One face does, as the board draws both sides of each."""
        self.face(points, out, paint, **more)

    # ---- blocks

    @staticmethod
    def turn(x, y, a):
        c, s = math.cos(a), math.sin(a)
        return c * x - s * y, s * x + c * y

    def corners(self, x, y, w, d, a=0.0):
        """North-west, north-east, south-east, south-west."""
        return [(x + p, y + q) for p, q in (self.turn(i * w / 2, j * d / 2, a) for i, j in ((-1, -1), (1, -1), (1, 1), (-1, 1)))]

    def block(self, x, y, w, d, z0, z1, paint, top=None, a=0.0, taper=1.0, sides=(0, 1, 2, 3), under=False):
        """Its sides are counted from the north, clockwise."""
        low, high = self.corners(x, y, w, d, a), self.corners(x, y, w * taper, d * taper, a)
        for k in sides:
            p, q = low[k], low[(k + 1) % 4]
            out = ((p[0] + q[0]) / 2 - x, (p[1] + q[1]) / 2 - y, 0)
            self.face([(*p, z0), (*q, z0), (*high[(k + 1) % 4], z1), (*high[k], z1)], out, paint)
        if top is not False:
            self.face([(*p, z1) for p in high], (0, 0, 1), top or paint)
        if under:
            self.face([(*p, z0) for p in low], (0, 0, -1), paint)

    def beam(self, a, b, r, paint, sides=4):
        """A pole or a rail from one place to another."""
        a, b = np.array(a, float), np.array(b, float)
        way = (b - a) / np.linalg.norm(b - a)
        side = np.cross(way, (0, 0, 1.0) if abs(way[2]) < 0.9 else (1.0, 0, 0))
        side /= np.linalg.norm(side)
        up = np.cross(side, way)
        ring = [side * math.cos(t) + up * math.sin(t) for t in (np.arange(sides) + 0.5) * math.tau / sides]
        for k in range(sides):
            m, n = ring[k], ring[(k + 1) % sides]
            self.face([a + m * r, a + n * r, b + n * r, b + m * r], m + n, paint)
        self.face([b + m * r for m in ring], way, paint)

    def lathe(self, x, y, profile, paint, sides=10, a=0.0, cap=True, wave=0.0, shade=1.0):
        """A turned shape. `profile` is (height, radius) from the ground up."""
        ring = [(math.cos(a + k / sides * math.tau), math.sin(a + k / sides * math.tau)) for k in range(sides)]
        dent = 1 + wave * (self.dice.random(sides) - 0.5)
        at = lambda k, r, z: (x + ring[k % sides][0] * r * dent[k % sides], y + ring[k % sides][1] * r * dent[k % sides], z)
        for (z0, r0), (z1, r1) in zip(profile, profile[1:]):
            rows = [[at(k, r, z) for k in range(sides + 1)] for r, z in ((r0, z0), (r1, z1))]
            way = [(*np.array(ring[k % sides]) * max(abs(z1 - z0), 1e-3), r0 - r1) for k in range(sides + 1)]
            long, high = math.tau * max(r0, r1), math.hypot(z1 - z0, r1 - r0)
            if self.paint.world(paint):
                size = self.paint.size(paint) - 8
                fit = min(SCALE, *(size / (long, high)))
                x0, y0 = 4 + self.dice.random(2) * np.maximum(size - np.array((long, high)) * fit, 0)
                long, high = long * fit, high * fit
            else:
                x0, y0, long, high = 0, 0, 1, 1
            self.sheet(rows, [way, way], [[(x0 + long * k / sides, y0 + high * v) for k in range(sides + 1)] for v in (1, 0)], paint, shade)
        z, r = profile[-1]
        if cap and r > 0.03:
            self.face([at(k, r, z) for k in range(sides)], (0, 0, 1), paint, shade=shade)

    def blob(self, x, y, z, r, paint, high=0.85, rough=0.3, rows=4, sides=7):
        """A tuft of leaves: an uneven ball, darker below."""
        turn = self.dice.random() * math.tau
        rows_, ways, uvs, dim = [], [], [], []
        u, v = self.dice.random(2) * 0.4
        for i in range(rows + 1):
            t = i / rows * math.pi
            row = []
            for k in range(sides):
                a = turn + (k + 0.5 * (i % 2)) / sides * math.tau
                own = r * (1 + rough * (self.dice.random() - 0.5) * (0 < i < rows))
                way = np.array((math.sin(t) * math.cos(a), math.sin(t) * math.sin(a), -math.cos(t)))
                # Leaves lie every way, so no two corners take the light alike.
                row.append(((x, y, z) + way * own * (1, 1, high), way + 0.9 * (self.dice.random(3) - 0.5)))
            row.append(row[0])
            rows_.append([p for p, _ in row])
            ways.append([n for _, n in row])
            uvs.append([(u + 0.6 * k / sides, v + 0.6 * i / rows) for k in range(sides + 1)])
            dim.append([0.5 + 0.5 * min(1, max(0, 0.6 - 0.62 * math.cos(t)))] * (sides + 1))
        self.sheet(rows_, ways, uvs, paint, dim)

    # ---- done

    def level(self, low=0.86):
        """As `pack.py` takes it, with how much of the sky each corner sees past the rest of the piece. The houses round it are not
        known here, so everything near the ground is darker, from `low`."""
        pos, normal = np.array(self.pos), np.array(self.normal)
        sky = seen(pos, normal, np.array(self.tris))
        high = low + (1 - low) * np.clip(pos[:, 2] / 9, 0, 1)
        open_ = np.clip(sky ** 0.66 * high * np.array(self.shade), self.least, 1)
        return dict(pos=pos, normal=normal, open=open_, uv=np.array(self.uv), extra=np.zeros((len(pos), 4), 'u1'), tris=np.array(self.tris))


VOXEL, FAR = 0.11, 2.6


def seen(pos, normal, tris):
    """For each corner the share of the upper sky on its own side that the piece leaves open."""
    # Every face as points closer together than a voxel.
    a, b, c = (pos[tris[:, k]] for k in range(3))
    size = np.maximum(np.linalg.norm(b - a, axis=1), np.linalg.norm(c - a, axis=1))
    size = np.maximum(size, np.linalg.norm(c - b, axis=1))
    low = pos.min(0) - 3 * VOXEL
    shape = np.ceil((pos.max(0) + 3 * VOXEL - low) / VOXEL).astype(int) + 1
    full = np.zeros(shape, bool)
    steps = np.ceil(size / (0.7 * VOXEL)).astype(int) + 1
    for n in np.unique(steps):
        own = steps == n
        u, v = np.meshgrid(np.arange(n + 1) / n, np.arange(n + 1) / n)
        u, v = u[u + v <= 1.0001], v[u + v <= 1.0001]
        points = a[own, None] + (b - a)[own, None] * u[None, :, None] + (c - a)[own, None] * v[None, :, None]
        full[tuple(((points.reshape(-1, 3) - low) / VOXEL).astype(int).T)] = True
    # Ways spread evenly over the upper half of the sky.
    many = 44
    z = (np.arange(many) + 0.5) / many
    turn = np.arange(many) * 2.39996
    ways = np.stack([np.sqrt(1 - z * z) * np.cos(turn), np.sqrt(1 - z * z) * np.sin(turn), z], 1)
    # Corners at one place that look one way see the same.
    key, back = np.unique(np.concatenate([pos.round(2), normal.round(1)], 1), axis=0, return_inverse=True)
    at, look = key[:, :3], key[:, 3:]
    look = look / np.linalg.norm(look, axis=1, keepdims=True)
    share = np.maximum(look @ ways.T, 0)
    free = np.ones_like(share, bool)
    start = at + look * 1.9 * VOXEL
    for far in np.arange(0.6 * VOXEL, FAR, 0.9 * VOXEL):
        points = ((start[:, None] + ways[None] * far - low) / VOXEL).astype(int)
        inside = ((points >= 0) & (points < shape)).all(2)
        points = np.where(inside[..., None], points, 0)
        free &= ~(full[points[..., 0], points[..., 1], points[..., 2]] & inside)
    whole = share.sum(1)
    sky = np.where(whole > 0.5, (share * free).sum(1) / np.maximum(whole, 0.5), 0.6)
    return sky[back.ravel()]
