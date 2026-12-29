"""What the late cities of the 3D map are built with (`build.py`): a sheet of painted walls and plain colours, and a mesh that
grows by walls, boxes, roofs, turned shapes and trees.

Everything is in map units, x east, y south, z up, and stands about its plot's middle with its front to the south. A house is
about 2.6 units each way, a storey `FLOOR` high and a window `BAY` wide, in every age."""
import math
import numpy as np
from PIL import Image, ImageFilter

FLOOR, BAY = 1.08, 0.97
# Half the width and depth of a plot: a whole block, half of one, a quarter. The planner lays these on its streets (plan.rs).
FULL, HALF, QUARTER = (4.8, 3.5), (2.4, 3.5), (2.4, 1.75)
TILE = 512
# A facade tile shows this many storeys and windows each way.
CELLS = 16


class Sheet:
    """The paint of one age: `walls` are facade tiles by name, `colours` plain ones, 16 at the most, on a tile of their own.
    `extra` is one more picture under them, the paint of the city's Walls."""

    def __init__(self, walls, colours, extra):
        assert len(colours) <= 16
        self.colours = list(colours)
        swatch = Image.new('RGB', (TILE, TILE))
        for k, c in enumerate(colours.values()):
            swatch.paste(tuple(c), (k % 4 * 128, k // 4 * 128, k % 4 * 128 + 128, k // 4 * 128 + 128))
        tiles = [*walls.values(), grain(swatch, 2)]
        self.walls = {name: k for k, name in enumerate(walls)}
        rows = math.ceil(len(tiles) / 2)
        self.size = (2 * TILE, rows * TILE + extra.height)
        self.image = Image.new('RGB', self.size)
        for k, t in enumerate(tiles):
            self.image.paste(t, (k % 2 * TILE, k // 2 * TILE))
        self.swatch, self.extra_at = len(tiles) - 1, rows * TILE
        self.image.paste(extra, (0, self.extra_at))

    def uv(self, name, u, v):
        """A place on a facade or colour, 0 to 1 each way from its top left."""
        u, v = min(max(u, 0), 1), min(max(v, 0), 1)
        if name in self.walls:
            k, x, y, side = self.walls[name], 2 + u * (TILE - 4), 2 + v * (TILE - 4), 0
        else:
            c, k = self.colours.index(name), self.swatch
            x, y = c % 4 * 128 + 12 + u * 104, c // 4 * 128 + 12 + v * 104
        return (k % 2 * TILE + x) / self.size[0], (k // 2 * TILE + y) / self.size[1]


def grain(im, amount, blur=0, seed=4):
    """Uneven paint."""
    n = np.random.default_rng(seed).normal(0, 1, (im.height, im.width))
    if blur:
        n = np.array(Image.fromarray((n * 40 + 128).clip(0, 255).astype('u1')).filter(ImageFilter.GaussianBlur(blur)), float) - 128
        n /= n.std()
    return Image.fromarray((np.array(im, float) + n[..., None] * amount).clip(0, 255).astype('u1'))


def turned(x, y, a):
    c, s = math.cos(a), math.sin(a)
    return c * x - s * y, s * x + c * y


class Mesh:
    """One building. `far` builds the light copy: leave small things out and use fewer sides."""

    def __init__(self, sheet, far, low=90):
        self.sheet, self.far, self.low = sheet, far, low
        self.pos, self.normal, self.open, self.uv, self.extra, self.tris = [], [], [], [], [], []

    def face(self, points, normal, uvs, gloss=0, light=None):
        """A flat convex face, its corners in order. `normal` is one for all or one each."""
        P, N = np.array(points, float), np.array(normal, float)
        N = N if N.ndim == 2 else np.repeat(N[None], len(P), 0)
        first = len(self.pos)
        for k, p in enumerate(P):
            self.pos.append(p)
            self.normal.append(N[k] / np.linalg.norm(N[k]))
            self.open.append((light[k] if light else self.light(p[2])) / 127)
            self.uv.append(uvs[k])
            self.extra.append((0, gloss, 0, 0))
        for b in range(1, len(P) - 1):
            out = np.cross(P[b] - P[0], P[b + 1] - P[0])
            if np.linalg.norm(out) > 1e-7:
                inward = out @ (N[0] + N[b] + N[b + 1]) > 0
                self.tris.append((first, first + b + 1, first + b) if inward else (first, first + b, first + b + 1))

    def light(self, z):
        """Darker near the street."""
        return int(self.low + (127 - self.low) * min(1, max(0, z) / 12))

    def corners(self, x, y, w, d, a=0):
        """The corners of a rectangle about a place."""
        return [(x + dx, y + dy) for dx, dy in (turned(p * w / 2, q * d / 2, a) for p, q in ((-1, -1), (1, -1), (1, 1), (-1, 1)))]

    def wall(self, a, b, z0, z1, paint, out, gloss=0, top=None):
        """An upright wall between two places on the ground, painted in whole storeys and windows. `top` is where a leaning
        wall ends."""
        ta, tb = top or (a, b)
        across = min(1, max(1, round(math.dist(a, b) / BAY)) / CELLS)
        z, tall = z0, FLOOR * CELLS
        at = lambda p, q, f, h: (p[0] + (q[0] - p[0]) * f, p[1] + (q[1] - p[1]) * f, h)
        while z < z1 - 1e-4:
            up = min(z1, z + tall)
            f, g, v = (z - z0) / (z1 - z0), (up - z0) / (z1 - z0), (up - z) / tall
            uv = lambda u, w: self.sheet.uv(paint, u, w)
            self.face([at(a, ta, f, z), at(b, tb, f, z), at(b, tb, g, up), at(a, ta, g, up)], out,
                      [uv(0, v), uv(across, v), uv(across, 0), uv(0, 0)], gloss)
            z = up

    def flat(self, points, z, paint, gloss=0, light=None):
        """A level face, four corners."""
        near = 0.35 if paint in self.sheet.walls else 1
        self.face([(x, y, z) for x, y in points], (0, 0, 1),
                  [self.sheet.uv(paint, u * near, v * near) for u, v in ((0, 0), (1, 0), (1, 1), (0, 1))], gloss, light and [light] * 4)

    def box(self, x, y, w, d, z0, z1, paint, roof, gloss=0, a=0, taper=1):
        low, high = self.corners(x, y, w, d, a), self.corners(x, y, w * taper, d * taper, a)
        for k in range(4):
            p, q = low[k], low[(k + 1) % 4]
            out = ((p[0] + q[0]) / 2 - x, (p[1] + q[1]) / 2 - y)
            far = math.hypot(*out)
            self.wall(p, q, z0, z1, paint, (out[0] / far, out[1] / far, 0 if taper == 1 else 0.06), gloss, (high[k], high[(k + 1) % 4]))
        if roof:
            self.flat(high, z1, roof)

    def gable(self, x, y, w, d, z0, z1, rise, paint, roof, a=0):
        """A house with a pitched roof. Its ridge runs east and west."""
        self.box(x, y, w, d, z0, z1, paint, None, 0, a)
        eaves = [(*p, z1 - 0.05) for p in self.corners(x, y, w + 0.3, d + 0.3, a)]
        ends = [(x + e[0], y + e[1], z1 + rise) for e in (turned(s * (w + 0.3) / 2, 0, a) for s in (-1, 1))]
        uv = lambda u, v: self.sheet.uv(roof, u, v)
        for (i, j), side in (((0, 1), -1), ((3, 2), 1)):
            n = turned(0, side, a)
            self.face([eaves[i], eaves[j], ends[1], ends[0]], (*n, 0.9), [uv(0, 1), uv(1, 1), uv(1, 0), uv(0, 0)])
        for (i, j), end, side in (((0, 3), ends[0], -1), ((1, 2), ends[1], 1)):
            n = turned(side, 0, a)
            self.face([eaves[i], eaves[j], end], (*n, 0), [self.sheet.uv(paint, u, v) for u, v in ((0, 0.01), (0.02, 0.01), (0.01, 0))])

    def lathe(self, x, y, profile, paint, gloss=0, sides=16, squash=1, a=0, twist=0, cap=None):
        """A turned shape. `profile` is (height, radius[, paint]) from the ground up; `cap` paints its flat top."""
        sides = max(4, sides // 2) if self.far else sides
        tall, top = FLOOR * CELLS, profile[-1][0] or 1
        for (z0, r0, *own), (z1, r1, *_) in zip(profile, profile[1:]):
            coat, steps = own[0] if own else paint, max(1, math.ceil(abs(z1 - z0) / tall))
            for s in range(steps):
                za, zb = (z0 + (z1 - z0) * (s + k) / steps for k in (0, 1))
                ra, rb = (r0 + (r1 - r0) * (s + k) / steps for k in (0, 1))
                rise, wide = zb - za, rb - ra
                bays = max(1, round(math.tau * max(ra, rb) / BAY / sides))
                for i in range(sides):
                    P, N = [], []
                    for z, r, k in ((za, ra, i), (za, ra, i + 1), (zb, rb, i + 1), (zb, rb, i)):
                        b, turn = k / sides * math.tau, a + twist * z / top
                        px, py = turned(r * math.cos(b), r * math.sin(b) * squash, turn)
                        nx, ny = turned(math.cos(b) * squash * max(abs(rise), 1e-3), math.sin(b) * max(abs(rise), 1e-3), turn)
                        P.append((x + px, y + py, z))
                        N.append((nx, ny, (-wide if rise >= 0 else wide) * squash) if abs(rise) > 1e-3 else (0, 0, 1 if wide < 0 else -1))
                    k, v = i * bays % CELLS, min(1, abs(rise) / tall)
                    k = k if k + bays <= CELLS else 0
                    if coat in self.sheet.walls:
                        uv = [self.sheet.uv(coat, (k + u * bays) / CELLS, w * v) for u, w in ((0, 1), (1, 1), (1, 0), (0, 0))]
                    else:
                        uv = [self.sheet.uv(coat, u, w) for u, w in ((0, 1), (1, 1), (1, 0), (0, 0))]
                    self.face(P, N, uv, gloss)
        z, r = profile[-1][:2]
        if r > 0.05:
            ring = [turned(r * math.cos(k / sides * math.tau), r * math.sin(k / sides * math.tau) * squash, a + twist) for k in range(sides)]
            near = 0.18 if (cap or paint) in self.sheet.walls else 0.4
            self.face([(x + p, y + q, z) for p, q in ring], (0, 0, 1),
                      [self.sheet.uv(cap or paint, 0.5 + near * math.cos(k / sides * math.tau), 0.5 + near * math.sin(k / sides * math.tau)) for k in range(sides)])

    def spire(self, x, y, z, high, r, paint):
        self.lathe(x, y, [(z, r), (z + high, 0.03)], paint, 100, 6)

    def tree(self, x, y, r, paint='leaves', z=0):
        self.lathe(x, y, [(z, r * 0.7), (z + r * 0.9, r), (z + r * 2, r * 0.35)], paint, 0, 7, cap=paint)

    def ground(self, half, paint, high=0.2, edge=0.0):
        """The plot itself: a slab with a skirt that goes down into uneven land."""
        w, d = 2 * (half[0] - edge), 2 * (half[1] - edge)
        self.box(0, 0, w, d, -0.9, high, paint, None)
        self.flat(self.corners(0, 0, w, d), high, paint)

    def level(self):
        """As `pack.py` takes it."""
        return dict(pos=np.array(self.pos), normal=np.array(self.normal), open=np.array(self.open), uv=np.array(self.uv),
                    extra=np.array(self.extra, 'u1'), tris=np.array(self.tris))
