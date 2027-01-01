"""The Ancient town from close by: `assets/tabletop/town-ancient-close`.

Each lot of `ancient.py` has a model here with the same outline, so that the board can change one for the other as the view
nears (`crates/render/src/board/close.rs`). What stands out past that outline is a dressing of its own (`lot+a`, `lot+b`), and
`FILL` has what stands between the houses. Both grow into view. The Walls are here too, laid along a round line as in `rings/`.

A door is 1.05 high and a person would be about 0.9. Depth goes down to `DEEP`, because a house stands level on a slope."""
import math
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

from ancient import DUN, MUD, PALE, ROOFS as LIGHT_ROOFS, WARM
from close_kit import SCALE, TILE, Mesh, Paint, noise

rng = np.random.default_rng(47)
DEEP = -3.0
# How far a roof's floor lies below its rim. Deeper, and from above every roof is a dark pit.
SINK = 0.18


# ---- Paint -----------------------------------------------------------------------------------------------------------------

def tone(colour, n):
    return (np.array(colour, float) * n[..., None]).clip(0, 255)


def picture(a):
    return Image.fromarray(np.asarray(a).clip(0, 255).astype('u1'))


def plaster(colour, bare, streak=0.05):
    """Mud laid on by hand: blots, long stains from the rain, thin cracks, and patches where the bricks show."""
    n = 1 + 0.055 * noise(rng, TILE, TILE, 64, 48) + 0.04 * noise(rng, TILE, TILE, 14, 12) + 0.02 * noise(rng, TILE, TILE, 3, 3)
    n += streak * np.minimum(0, noise(rng, TILE, TILE, 7, 110)) * 0.8
    out = tone(colour, n)
    y, x = np.mgrid[:TILE, :TILE]
    row = y // 7
    joint = (y % 7 < 1) | ((x + row % 2 * 8) % 16 < 1)
    brick = tone(np.array(colour) * 0.83, np.where(joint, 0.7, 1 + 0.08 * noise(rng, TILE, TILE, 16, 7)))
    gone = noise(rng, TILE, TILE, 40, 26) > 2.2 - 1.5 * bare
    return picture(np.where(gone[..., None], brick, out))


def bricks(colour, high, wide, joint=0.68, rough=0.09):
    y, x = np.mgrid[:TILE, :TILE]
    row = y // high
    gap = (y % high < 1) | ((x + row % 2 * (wide // 2)) % wide < 1)
    each = np.random.default_rng(3).normal(1, rough, (TILE // high + 2, TILE // wide + 3))
    n = each[row, (x + row % 2 * (wide // 2)) // wide]
    n = np.where(gap, joint, n) + 0.05 * noise(rng, TILE, TILE, 60, 50) + 0.03 * noise(rng, TILE, TILE, 5, 5)
    return picture(tone(colour, n))


def thatch():
    """Straw in courses, running down the roof."""
    y, _ = np.mgrid[:TILE, :TILE]
    course = ((y + 3 * noise(rng, TILE, TILE, 18, 40)) % 21) / 21
    n = 0.84 + 0.2 * course + 0.13 * noise(rng, TILE, TILE, 2, 26) + 0.06 * noise(rng, TILE, TILE, 40, 40)
    grey = (noise(rng, TILE, TILE, 50, 60) > 0.7)[..., None] * np.array((-16, -12, 2.0))
    return picture(tone(NEW_STRAW, n) + grey)


def trodden(colour, rough=0.07):
    n = 1 + rough * noise(rng, TILE, TILE, 40, 40) + 0.05 * noise(rng, TILE, TILE, 9, 9) + 0.03 * noise(rng, TILE, TILE, 2, 2)
    return picture(tone(colour, n))


def flags(colour):
    """Uneven paving."""
    at = np.random.default_rng(8)
    y, x = np.mgrid[:TILE, :TILE] / 18.0
    near, second, own = np.full((TILE, TILE), 9.0), np.full((TILE, TILE), 9.0), np.ones((TILE, TILE))
    for j in range(-1, 31):
        for i in range(-1, 31):
            px, py, n = i + at.random(), j + at.random(), at.normal(1, 0.09)
            far = np.hypot(x - px, y - py)
            closer = far < near
            second = np.where(closer, near, np.minimum(second, far))
            own, near = np.where(closer, n, own), np.minimum(near, far)
    return picture(tone(colour, np.where(second - near < 0.09, 0.72, own) + 0.04 * noise(rng, TILE, TILE, 4, 4)))


def wood():
    n = 1 + 0.14 * noise(rng, TILE, TILE, 60, 2) + 0.07 * noise(rng, TILE, TILE, 40, 20)
    return picture(tone((118, 88, 60), n))


def cloth(ground, stripes=(), across=True):
    """A woven sheet of 128 pixels. `stripes` are (from, to, colour), in shares of its width."""
    a = np.ones((128, 128, 3)) * np.array(ground, float)
    for p, q, c in stripes:
        a[:, int(p * 128):int(q * 128)] = c
    a *= (1 + 0.05 * noise(rng, 128, 128, 3, 3) + 0.05 * noise(rng, 128, 128, 30, 30))[..., None]
    im = picture(a)
    return im if across else im.rotate(90)


def leaves(*colours):
    a = np.zeros((128, 128, 3)) + np.array(colours[0], float) * 0.62
    im = picture(a)
    d = ImageDraw.Draw(im)
    for _ in range(420):
        x, y, r = *(rng.random(2) * 128), 3 + 4 * rng.random()
        c = np.array(colours[int(rng.random() * len(colours))]) * (0.78 + 0.42 * rng.random())
        t = rng.random() * math.tau
        d.line((x, y, x + r * math.cos(t) * 1.6, y + r * math.sin(t) * 1.6), fill=tuple(int(min(255, v)) for v in c), width=4)
    return im


def plain(colour):
    return picture(tone(colour, 1 + 0.05 * noise(rng, 128, 128, 20, 20) + 0.03 * noise(rng, 128, 128, 3, 3)))


def frieze(ground, ink, second, kind):
    """A painted band: teeth, or cones pressed into the plaster in lozenges."""
    im = Image.new('RGB', (128, 128), ground)
    d = ImageDraw.Draw(im)
    if kind == 'teeth':
        for k in range(8):
            d.polygon([(k * 16, 100), (k * 16 + 8, 28), (k * 16 + 16, 100)], fill=ink)
        d.rectangle((0, 104, 128, 118), fill=second)
        d.rectangle((0, 10, 128, 20), fill=second)
    else:
        for k in range(-1, 5):
            for r, c in ((22, ink), (13, ground), (6, second)):
                d.polygon([(k * 32 + 16 - r, 64), (k * 32 + 16, 64 - 2 * r), (k * 32 + 16 + r, 64), (k * 32 + 16, 64 + 2 * r)], fill=c)
    return picture(np.array(im.filter(ImageFilter.GaussianBlur(0.7)), float) * (1 + 0.06 * noise(rng, 128, 128, 9, 9))[..., None])


def recast(im, old, new):
    """The same paint in another colour."""
    return picture(np.asarray(im, float) * (np.array(new, float) / old))


def of_the_ring():
    """The colours of the lighter town's Walls, each the average over all such faces: their sides, the walk for the watch, and
    whatever lies higher. The finer Walls take them from there."""
    here = Path(__file__).resolve().parent / 'rings'
    kept, im = np.load(here / 'ancient.npz'), np.asarray(Image.open(here / 'ancient.webp').convert('RGB'), float)
    pos, uv, tris = (kept[f'wall0-{k}'] for k in ('pos', 'uv', 'tris'))
    a, b, c = (pos[tris[:, k]] for k in range(3))
    way = np.cross(b - a, c - a)
    size = np.linalg.norm(way, axis=1)
    top, high = abs(way[:, 2]) > 0.7 * size, pos[tris].mean(1)[:, 2] > 1.9
    shares = np.array([(i + 1 / 3, j + 1 / 3) for i in range(8) for j in range(8 - i)]) / 8
    at = np.einsum('sk,tkx->tsx', np.c_[1 - shares.sum(1), shares], uv[tris]) * (im.shape[1], im.shape[0])
    x, y = np.clip(at.astype(int), 0, (im.shape[1] - 1, im.shape[0] - 1)).transpose(2, 0, 1)
    return [np.average(im[y, x].mean(1), axis=0, weights=size * own) for own in (~top, top & ~high, top & high)]


def planks(colour, bars=5):
    a = np.array(plain(colour), float)
    for k in range(bars):
        a[:, k * 128 // bars:k * 128 // bars + 5] *= 0.6
    a[22:32] *= 0.72
    a[96:106] *= 0.72
    return picture(a)


MADDER, INDIGO, OCHRE, CREAM = (144, 72, 56), (74, 90, 112), (196, 152, 82), (222, 208, 176)
LIME, STONE, DARK = (238, 223, 189), (196, 180, 148), (44, 35, 30)
NEW_STRAW, OLD_STRAW = (234, 199, 132), (178, 150, 108)
RING, WATCH, CROWN = of_the_ring()
# The walk lies between more and deeper walls here than in the lighter town, so it takes less light and needs paler paint.
WATCH = WATCH * 1.12
ROOF, _, RED_ROOF, ASH_ROOF = LIGHT_ROOFS
# Each of these has the colour that the same thing has in the lighter town, or all of it would change as the view nears.
TILES = dict(mud=plaster(MUD, 0.25), pale=plaster(PALE, 0.0), warm=plaster(WARM, 0.55), lime=plaster(LIME, 0.0, 0.035),
             roof=plaster(ROOF, 0.0, 0.0))
STRAW = thatch()
HALVES = dict(brick=bricks((180, 142, 102), 8, 16), stone=bricks(STONE, 13, 22, 0.66, 0.1), thatch=STRAW, old=recast(STRAW, NEW_STRAW, OLD_STRAW),
              earth=trodden((170, 144, 108)), paving=flags((216, 188, 146)), wood=wood(), soil=trodden((122, 92, 64), 0.1),
              dun=recast(TILES['mud'], MUD, DUN), ring=recast(TILES['mud'], MUD, RING), watch=recast(TILES['roof'], ROOF, WATCH), crown=recast(TILES['lime'], LIME, CROWN),
              redroof=recast(TILES['roof'], ROOF, RED_ROOF), ash=recast(TILES['roof'], ROOF, ASH_ROOF))
PAINT = Paint(
    TILES, HALVES,
    dict(red=cloth(MADDER, ((0.1, 0.16, CREAM), (0.84, 0.9, CREAM))), stripe=cloth(CREAM, tuple((k / 4, k / 4 + 0.125, MADDER) for k in range(4))),
         blue=cloth(INDIGO, ((0.08, 0.13, OCHRE), (0.87, 0.92, OCHRE))), bars=cloth(CREAM, tuple((k / 4, k / 4 + 0.125, INDIGO) for k in range(4))),
         gold=cloth(OCHRE, ((0.1, 0.18, MADDER), (0.82, 0.9, MADDER))), cream=cloth(CREAM, ((0.45, 0.55, (176, 120, 84)),)),
         reed=cloth((186, 160, 108), tuple((k / 10, k / 10 + 0.03, (128, 104, 68)) for k in range(10))), rust=cloth((182, 128, 92)),
         olive=leaves((118, 128, 84), (138, 146, 100), (92, 106, 66)), green=leaves((102, 130, 68), (124, 148, 78), (84, 112, 60)),
         bloom=leaves((142, 88, 76), (136, 126, 82), (118, 120, 74), (108, 118, 70)), palm=leaves((146, 160, 88), (166, 176, 102), (124, 142, 76)),
         crop=leaves((132, 146, 76), (112, 132, 66), (152, 156, 86)), grain=plain((208, 172, 96)), dates=plain((150, 82, 44)), dark=plain(DARK),
         clay=plain((172, 104, 70)), pot=plain((196, 142, 100)), door=planks((134, 98, 64)), reddoor=planks((142, 68, 50)), water=plain((82, 116, 122)),
         teeth=frieze(LIME, MADDER, INDIGO, 'teeth'), cones=frieze((206, 180, 138), INDIGO, MADDER, 'cones'), glaze=frieze((74, 106, 130), CREAM, OCHRE, 'cones'),
         bronze=plain((168, 122, 62)), dry=leaves((150, 142, 94), (134, 130, 82), (164, 152, 106), (122, 122, 76))),
    ('olive', 'green', 'bloom', 'palm', 'crop', 'dry'))
COATS = ('mud', 'pale', 'warm', 'dun')
# What each coat's roof is laid with, flat or of straw, as `ROOFS` and `OLD` in ancient.py have it.
ROOFS, STRAWS = ('roof', 'lime', 'redroof', 'ash'), ('thatch', 'thatch', 'old', 'old')
# Strong dyes are for the temple, the palace and the market. On every house they are specks all over the town, and it looks like noise.
CLOTHS = ('rust', 'stripe', 'reed', 'bars', 'gold', 'cream', 'rust')


# ---- Parts -----------------------------------------------------------------------------------------------------------------

DOOR, SIDE, WINDOWS, BLANK = range(4)


class Wall:
    """One leaning wall, on which things are hung by how far they are from its middle and how high."""

    def __init__(self, m, p, q, top_p, top_q, z0, z1):
        self.m, self.z = m, (z0, z1)
        p, q, tp, tq = (np.array(v, float) for v in (p, q, top_p, top_q))
        self.long = np.hypot(*(q - p))
        self.way = (q - p) / self.long
        self.out = np.array((self.way[1], -self.way[0]))
        self.low, self.high = (p + q) / 2, (tp + tq) / 2

    def on(self, c, z, o=0.0):
        t = (z - self.z[0]) / (self.z[1] - self.z[0])
        x, y = self.low + (self.high - self.low) * t + self.way * c + self.out * o
        return x, y, z

    def quad(self, c, z, w, h, paint, o=0.015, shade=1.0):
        w /= 2
        self.m.face([self.on(c - w, z, o), self.on(c + w, z, o), self.on(c + w, z + h, o), self.on(c - w, z + h, o)], (*self.out, 0), paint, shade=shade,
                    uvs=None if self.m.paint.world(paint) else [(0, 1), (1, 1), (1, 0), (0, 0)])

    def stub(self, c, z, w, h, o, paint, below=True):
        """A block that stands out of the wall by `o`."""
        a, b = c - w / 2, c + w / 2
        at = lambda c, z, o: self.on(c, z, o)
        self.m.face([at(a, z, o), at(b, z, o), at(b, z + h, o), at(a, z + h, o)], (*self.out, 0), paint)
        self.m.face([at(a, z + h, -0.03), at(b, z + h, -0.03), at(b, z + h, o), at(a, z + h, o)], (0, 0, 1), paint)
        if below:
            self.m.face([at(a, z, -0.03), at(b, z, -0.03), at(b, z, o), at(a, z, o)], (0, 0, -1), paint)
        for c, s in ((a, -1), (b, 1)):
            self.m.face([at(c, z, -0.03), at(c, z, o), at(c, z + h, o), at(c, z + h, -0.03)], (*(self.way * s), 0), paint)

    def door(self, c, z=0.0, kind='door', wide=0.62, tall=1.08):
        self.quad(c, z, wide, tall, 'dark', 0.012, 0.6)
        if kind != 'dark':
            self.quad(c + 0.05, z, wide * 0.86, tall * 0.94, kind, 0.03, 0.85)
        for s in (-1, 1):
            self.stub(c + s * (wide / 2 + 0.05), z, 0.12, tall, 0.09, 'lime' if kind == 'reddoor' else 'wood', False)
        self.stub(c, z + tall, wide + 0.44, 0.13, 0.17, 'wood')
        self.stub(c, z - 0.1, wide + 0.3, 0.16, 0.3, 'stone', False)

    def window(self, c, z, wide=0.34, tall=0.36):
        self.quad(c, z, wide, tall, 'dark', 0.012, 0.6)
        self.stub(c, z + tall, wide + 0.2, 0.09, 0.11, 'wood')
        self.stub(c, z - 0.08, wide + 0.14, 0.08, 0.1, 'lime', False)

    def beams(self, z, less=0.3, step=0.56):
        """The ends of the roof beams, which throw a row of small shadows."""
        many = int((self.long * 0.95 - 2 * less) / step)
        for k in range(many + 1):
            c = (k - many / 2) * step + 0.06 * (self.m.dice.random() - 0.5)
            self.stub(c, z, 0.13, 0.13, 0.24, 'wood')

    def band(self, z, h, paint, less=0.0, o=0.025):
        """A painted band, its picture as often as it fits."""
        long = self.long * 0.95 - 2 * less
        many = max(1, round(long / (h * 1.1)))
        for k in range(many):
            self.quad(((k + 0.5) / many - 0.5) * long, z, long / many, h, paint, o)


def shell(m, x, y, w, d, z0, z1, coat, taper=0.95, a=0.0):
    """Four leaning walls from north clockwise, a little darker where the damp rises. Gives each as a `Wall`."""
    low, top = m.corners(x, y, w, d, a), m.corners(x, y, w * taper, d * taper, a)
    out = []
    for k in range(4):
        p, q, r, s = low[k], low[(k + 1) % 4], top[(k + 1) % 4], top[k]
        out.append(Wall(m, p, q, s, r, z0, z1))
    return out


def clad(m, walls, coat, z0, z1, damp=True):
    for wall in walls:
        half = wall.long / 2
        shrink = np.hypot(*(wall.high - wall.low)) / wall.long
        edge = lambda z: half * (1 - 2 * shrink * (z - z0) / (z1 - z0) * 1.0)
        # The corners of a tapered wall draw in as it rises.
        stops = [z0, *([0.32] if damp and z0 < 0.3 < z1 - 0.6 else []), *([z1 - 0.6] if z1 - z0 > 1.3 else []), z1]
        for a, b in zip(stops, stops[1:]):
            c = [wall.on(-edge(a), a), wall.on(edge(a), a), wall.on(edge(b), b), wall.on(-edge(b), b)]
            dark = np.array((0.72, 0.72, 0.95, 0.95) if damp and b <= 0.33 else (1.0,) * 4)
            m.face(c, (*wall.out, 0), coat, shade=dark)


def flat_roof(m, x, y, w, d, z, rim=0.17, sink=SINK, coat='roof', cap=None, horns=False, a=0.0):
    """A trodden roof behind a rim. Gives how high its floor is."""
    outer, inner = m.corners(x, y, w, d, a), m.corners(x, y, w - 2 * rim, d - 2 * rim, a)
    floor = z - sink
    for k in range(4):
        p, q, r, s = outer[k], outer[(k + 1) % 4], inner[(k + 1) % 4], inner[k]
        m.face([(*p, z), (*q, z), (*r, z), (*s, z)], (0, 0, 1), cap or coat)
        m.face([(*s, z), (*r, z), (*r, floor), (*s, floor)], (x - (s[0] + r[0]) / 2, y - (s[1] + r[1]) / 2, 0), coat)
    m.face([(*p, floor) for p in inner], (0, 0, 1), coat)
    if horns:
        for px, py in m.corners(x, y, w - rim, d - rim, a):
            m.block(px, py, rim * 1.5, rim * 1.5, z - 0.05, z + 0.2, cap or coat, a=a, taper=0.7)
    return floor


def room(m, x, y, w, d, high, coat=0, door=DOOR, z=0.0, foot=None, roof='flat', rest=(WINDOWS, BLANK, SIDE), leaf=None, beams=True, horns=False):
    """As `room` in ancient.py, with everything that stands on its walls. Gives the floor of its roof."""
    over = ROOFS[coat] if isinstance(coat, int) else 'roof'
    coat = COATS[coat] if isinstance(coat, int) else coat
    z0, z1 = (z + DEEP if foot is None else z - foot), z + high
    walls = shell(m, x, y, w, d, z0, z1, coat)
    # Its top stays as wide as the lighter copy's, which leans from its own foot.
    clad(m, walls, coat, z0, z1, z == 0)
    leaf = leaf or {'pale': 'reddoor', 'lime': 'reddoor', 'warm': 'dark'}.get(coat, 'door')
    for wall, face in zip(walls, (rest[0], rest[1], door, rest[2])):
        sill = z + min(1.12, high * 0.52)
        if beams:
            wall.beams(z1 - (0.62 if roof == 'flat' else 0.5))
        if face == DOOR:
            wall.door(0.0, z, leaf)
            for c in (-0.95, 0.95):
                if abs(c) + 0.3 < wall.long / 2:
                    wall.window(c, sill)
        elif face == SIDE:
            wall.door(-0.3 * wall.long + 0.2, z, leaf)
            wall.window(0.18 * wall.long, sill)
        elif face == WINDOWS:
            for c in (-0.24, 0.22):
                wall.window(c * wall.long, sill)
        elif high > 1.9 and m.dice.random() < 0.6:
            wall.window((m.dice.random() - 0.5) * 0.4 * wall.long, sill + 0.1, 0.24, 0.28)
    if roof == 'flat':
        cap = 'lime' if coat in ('pale', 'lime') else None
        return flat_roof(m, x, y, w * 0.95, d * 0.95, z1, coat=over, cap=cap, horns=horns)
    return z1


def straw_roof(m, x, y, w, d, high, rise, hip=0.0, over=0.28, courses=4, straw='thatch'):
    """A thatch laid in courses, each lying on the one below, with a roll along the ridge held down by crossed sticks."""
    W, D = w / 2 + over, d / 2 + over
    ridge, eave, thick = W - hip, high - 0.12, 0.2
    slope = np.hypot(D, rise)
    lift = np.array((0, D / slope, rise / slope))  # Out from the slope: (across, up) as y, z.
    for side in (-1, 1):
        for k in range(courses):
            f, g = k / courses, min(1, (k + 1.12) / courses)
            up = thick * (0.55 if k else 0.4)
            row = []
            for t, off in ((f, up), (g, 0.02)):
                half = W + (ridge - W) * t
                yy = D * (1 - t) + off * lift[2]
                zz = eave + rise * t + off * lift[1] + 0.02
                row.append(((x - half, y + side * yy, zz), (x + half, y + side * yy, zz)))
            (a, b), (c, e) = row
            m.face([a, b, e, c], (0, side * lift[2], lift[1]), straw)
            drop = 0.17 if k else 0.24
            low = lambda p: (p[0], p[1] - side * 0.03, p[2] - drop)
            m.face([a, b, low(b), low(a)], (0, side, -0.2), straw, shade=0.72)
    for side in (-1, 1):
        # The ends: a hip, or a gable of wattle set back under the straw.
        if hip > 0.05:
            for k in range(courses):
                f, g = k / courses, min(1, (k + 1.12) / courses)
                row = [[(x + side * (W - hip * t + o), y + s * D * (1 - t), eave + rise * t + o * 0.5) for s in (-1, 1)] for t, o in ((f, 0.12), (g, 0.0))]
                (a, b), (c, e) = row
                m.face([a, b, e, c] if g < 1 else [a, b, c], (side * rise, 0, hip), straw)
                m.face([a, b, (b[0], b[1], b[2] - 0.17), (a[0], a[1], a[2] - 0.17)], (side, 0, -0.2), straw, shade=0.72)
        else:
            m.face([(x + side * (W - 0.24), y - D, eave), (x + side * (W - 0.24), y + D, eave), (x + side * (W - 0.24), y, eave + rise)], (side, 0, 0), 'mud', shade=0.8)
            for s in (-1, 1):
                m.beam((x + side * (W + 0.02), y + s * (D + 0.05), eave - 0.02), (x + side * (W + 0.02), y - s * 0.14, eave + rise + 0.22), 0.055, 'wood')
    m.beam((x - ridge - 0.06, y, eave + rise + 0.08), (x + ridge + 0.06, y, eave + rise + 0.08), 0.16, straw, 6)
    for k in range(max(2, int(ridge * 2 / 0.75))):
        c = -ridge + 0.35 + k * 0.75
        if c < ridge - 0.1:
            for s in (-1, 1):
                m.beam((x + c - 0.1 * s, y + s * 0.36, eave + rise - 0.12), (x + c + 0.1 * s, y - s * 0.12, eave + rise + 0.36), 0.035, 'wood', 3)


def thatched(m, x, y, w, d, high, rise, coat=0, door=DOOR, hip=0.0, over=0.28):
    room(m, x, y, w, d, high, coat, door, roof=None, beams=False)
    straw_roof(m, x, y, w, d, high, rise, hip, over, straw=STRAWS[coat] if isinstance(coat, int) else 'thatch')
    if rise > 1.3 and over > 0.25:
        for s in (-1, 1):
            m.beam((x + s * (w / 2 + 0.1), y + d / 2 + 0.16, DEEP), (x + s * (w / 2 + 0.1), y + d / 2 + 0.16, high), 0.07, 'wood')


def hut(m, x, y, r, high, rise, old=False):
    """A ring of clay under a cone of straw in courses, its smoke hole tied off on top."""
    m.lathe(x, y, [(DEEP, r), (high, r * 0.98)], 'warm', 16, cap=False)
    out, courses, straw = r + 0.34, 4, 'old' if old else 'thatch'
    for k in range(courses):
        f, g = k / courses, min(1, (k + 1.15) / courses)
        r0, r1 = out * (1 - f) + (0.05 if k else 0), max(0.02, out * (1 - g))
        z0, z1 = high - 0.16 + rise * f, high - 0.16 + rise * g
        m.lathe(x, y, [(z0 - 0.13, r0 - 0.03), (z0 + 0.06, r0)], straw, 16, cap=False, wave=0.05)
        m.lathe(x, y, [(z0 + 0.06, r0), (z1, r1)], straw, 16, cap=False)
    m.lathe(x, y, [(high + rise - 0.34, 0.15), (high + rise - 0.1, 0.07), (high + rise + 0.16, 0.12)], straw, 7)
    tall = min(1.0, high * 0.78)
    at = lambda c, z, o=0.05: (x + c, y + math.sqrt(max(0, r * r - c * c)) + o, z)
    m.face([at(-0.32, 0), at(0.32, 0), at(0.28, tall), at(-0.28, tall)], (0, 1, 0), 'dark', shade=0.6)
    for s in (-1, 1):
        m.beam(at(s * 0.36, -0.2), at(s * 0.32, tall + 0.05), 0.06, 'wood')
    m.beam(at(-0.44, tall + 0.05, 0.08), at(0.44, tall + 0.05, 0.08), 0.07, 'wood')


def low_wall(m, points, high=0.8, thick=0.2, coat='mud', cap='roof'):
    """A yard's wall with its coping."""
    for a, b in zip(points, points[1:]):
        x, y = (a[0] + b[0]) / 2, (a[1] + b[1]) / 2
        long, turn = math.dist(a, b), math.atan2(b[1] - a[1], b[0] - a[0])
        m.block(x, y, long + thick, thick, DEEP, high, coat, top=False, a=turn)
        m.block(x, y, long + thick + 0.08, thick + 0.1, high, high + 0.09, cap, a=turn, under=True)


def hurdle(m, points, high=0.55):
    for a, b in zip(points, points[1:]):
        many = max(2, round(math.dist(a, b) / 0.6))
        at = lambda t, z: (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, z)
        for k in range(many + 1):
            m.beam(at(k / many, -0.6), at(k / many, high + 0.1 * m.dice.random()), 0.045, 'wood')
        for z in (0.2, 0.42):
            m.beam(at(0, z), at(1, z), 0.035, 'wood', 3)


def jar(m, x, y, r=0.17, z=0.0, paint=None):
    paint = paint or ('clay', 'pot')[m.dice.random() < 0.5]
    m.lathe(x, y, [(z - 0.02, r * 0.45), (z + r * 1.3, r), (z + r * 2.2, r * 0.6), (z + r * 2.5, r * 0.5), (z + r * 2.7, r * 0.66)], paint, 7, cap=False)
    m.lathe(x, y, [(z + r * 2.6, r * 0.6)] * 1 + [(z + r * 2.61, r * 0.55)], 'dark', 7)


def basket(m, x, y, r, what, z=0.0):
    m.lathe(x, y, [(z, r * 0.8), (z + 0.2, r)], 'reed', 8, cap=False)
    m.lathe(x, y, [(z + 0.15, r * 0.95), (z + 0.28, r * 0.4)], what, 8)


def ladder(m, a, b, w=0.34):
    a, b = np.array(a, float), np.array(b, float)
    side = np.array((-(b - a)[1], (b - a)[0], 0))
    side = side / np.linalg.norm(side) * w / 2
    for s in (-1, 1):
        m.beam(a + side * s, b + side * s, 0.045, 'wood', 3)
    for k in range(1, 7):
        p = a + (b - a) * k / 7
        m.beam(p - side, p + side, 0.035, 'wood', 3)


def stairs(m, x, y, d, high, w=0.5, z=0.0):
    """A stair up a wall, from north to south, in steps."""
    many = max(4, round(high / 0.34))
    run = d / many
    for k in range(many):
        top = z + high * (many - k) / many
        m.block(x, y - d / 2 + run * (k + 0.5), w, run, DEEP if z == 0 else z, top, 'brick', 'roof', sides=(1, 2, 3))


def canopy(m, x, y, w, d, z, paint, fall=0.18, poles=True, a=0.0, sag=0.12, foot=0.0):
    """A cloth on four poles, hanging a little in the middle, with a hem."""
    c = m.corners(x, y, w, d, a)
    tops = [z, z, z - fall, z - fall]
    P = [np.array((*p, h)) for p, h in zip(c, tops)]
    middle = sum(P) / 4 - (0, 0, sag)
    uv = [(0, 0), (1, 0), (1, 1), (0, 1)]
    for k in range(4):
        i, j = k, (k + 1) % 4
        u = [uv[i], uv[j], (0.5, 0.5)]
        m.both([P[i], P[j], middle], (0, 0, 1), paint, uvs=u)
        hem = lambda p: p - (0, 0, 0.13)
        out = (P[i] + P[j]) / 2 - middle
        m.both([P[i], P[j], hem(P[j]), hem(P[i])], (out[0], out[1], 0), paint, uvs=[(0, 0), (0, 1), (0.12, 1), (0.12, 0)], shade=0.9)
    if poles:
        for p, h in zip(c, tops):
            m.beam((*p, foot - 0.3), (*p, h + 0.08), 0.05, 'wood', 4)


def mat(m, x, y, w, d, z, paint, a=0.0):
    m.face([(*p, z + 0.03) for p in m.corners(x, y, w, d, a)], (0, 0, 1), paint, uvs=[(0, 0), (1, 0), (1, 1), (0, 1)])


def line(m, a, b, z, *cloths):
    """Washing between two poles."""
    for p in (a, b):
        m.beam((*p, z - 0.2), (*p, z + 1.05), 0.045, 'wood', 4)
    m.beam((*a, z + 1.0), (*b, z + 1.0), 0.02, 'wood', 3)
    way = np.array(b, float) - a
    n = (-way[1], way[0], 0)
    for k, cloth in enumerate(cloths):
        f, g = (k + 0.14) / len(cloths), (k + 0.86) / len(cloths)
        p, q = np.array(a) + way * f, np.array(a) + way * g
        low = z + 0.25 + 0.2 * m.dice.random()
        m.both([(*p, z + 1.0), (*q, z + 1.0), (*q, low), (*p, low)], n, cloth, uvs=[(0, 0), (1, 0), (1, 1), (0, 1)])


def bush(m, x, y, r, paint='olive', z=0.0, many=3):
    for k in range(many):
        t = m.dice.random() * math.tau
        o = 0 if k == 0 else r * 0.55
        m.blob(x + o * math.cos(t), y + o * math.sin(t), z + r * (0.75 + 0.45 * m.dice.random() * (k > 0)), r * (0.85 if k == 0 else 0.6), paint)


def tree(m, x, y, r, paint='olive', tall=0.5, z=0.0):
    lean = 0.12 * r
    m.beam((x, y, z - 0.3), (x + lean, y, z + tall + 0.4 * r), 0.09 + 0.05 * r, 'wood', 5)
    top = z + tall + r * 0.8
    m.blob(x, y, top + 0.25 * r, r * 0.72, paint, 0.8)
    many = 4
    turn = m.dice.random() * math.tau
    for k in range(many):
        t = turn + k / many * math.tau + 0.5 * m.dice.random()
        m.blob(x + 0.5 * r * math.cos(t), y + 0.5 * r * math.sin(t), top - 0.12 * r + 0.3 * r * m.dice.random(), r * 0.5, paint, 0.8, rows=3, sides=6)


def palm(m, x, y, tall=2.8, fronds=11, reach=1.12):
    """A date palm: a ringed trunk, arched leaves and the fruit under them."""
    lean = 0.16 * (m.dice.random(2) - 0.5) * tall
    at = lambda t: (x + lean[0] * t * t, y + lean[1] * t * t, -0.4 + (tall + 0.4) * t)
    for k in range(5):
        m.beam(at(k / 5), at((k + 1) / 5), 0.13 - 0.012 * k, 'wood', 6)
    cx, cy, cz = at(1)
    turn = m.dice.random() * math.tau
    for k in range(fronds):
        t = turn + k * 2.39996
        rise = 0.75 - 0.95 * k / fronds
        c, s = math.cos(t), math.sin(t)
        spine = [(o * reach, rise * o * 1.5 - 1.5 * o * o * (0.75 + 0.2 * k / fronds)) for o in (0.05, 0.38, 0.72, 1.0)]
        width = (0.05, 0.2, 0.17, 0.02)
        for (o0, z0), (o1, z1), w0, w1 in zip(spine, spine[1:], width, width[1:]):
            for side in (-1, 1):
                p = lambda o, zz, w: (cx + c * o - s * w * side, cy + s * o + c * w * side, cz + zz - 0.55 * w)
                m.both([p(o0, z0, 0), p(o1, z1, 0), p(o1, z1, w1), p(o0, z0, w0)], (-s * side * 0.35, c * side * 0.35, 1), 'palm', uvs=[(0.1, 0.1), (0.6, 0.1), (0.6, 0.6), (0.1, 0.6)])
    for k in range(3):
        t = turn + k * 2.1
        m.blob(cx + 0.2 * math.cos(t), cy + 0.2 * math.sin(t), cz - 0.22, 0.13, 'dates', 1.3, rows=3, sides=5)


def oven(m, x, y, r=0.42):
    m.lathe(x, y, [(-0.3, r), (r * 0.7, r * 0.95), (r * 1.25, r * 0.62), (r * 1.45, r * 0.25)], 'warm', 9)
    m.face([(x - 0.15, y + r * 0.98, 0.05), (x + 0.15, y + r * 0.98, 0.05), (x + 0.12, y + r * 0.96, 0.32), (x - 0.12, y + r * 0.96, 0.32)], (0, 1, 0.1), 'dark', shade=0.5)


def beehive(m, x, y, r, high, z=0.0):
    m.lathe(x, y, [(z - 0.3, r), (z + high * 0.5, r * 0.96), (z + high * 0.75, r * 0.72), (z + high * 0.93, r * 0.36), (z + high, r * 0.12)], 'mud', 12)
    m.block(x, y, 0.16, 0.16, z + high - 0.04, z + high + 0.12, 'wood')
    m.face([(x - 0.17, y + r + 0.02, z + 0.35), (x + 0.17, y + r + 0.02, z + 0.35), (x + 0.17, y + r * 0.98 + 0.02, z + 0.72), (x - 0.17, y + r * 0.98 + 0.02, z + 0.72)], (0, 1, 0), 'door')


def pennant(m, x, y, z, high, cloth):
    m.beam((x, y, z), (x, y, z + high), 0.045, 'wood', 4)
    m.beam((x - 0.28, y, z + high - 0.06), (x + 0.28, y, z + high - 0.06), 0.03, 'wood', 3)
    m.both([(x - 0.25, y, z + high - 0.08), (x + 0.25, y, z + high - 0.08), (x + 0.25, y, z + high * 0.3), (x - 0.25, y, z + high * 0.3)], (0, 1, 0), cloth, uvs=[(0, 0), (1, 0), (1, 1), (0, 1)])


# ---- What stands on a flat roof ----------------------------------------------------------------------------------------------

def on_roof(x, y, w, d, z):
    """Four ways to live on a roof of this size, whose floor is at `z`."""
    w, d = w * 0.95 - 0.5, d * 0.95 - 0.5
    pick = lambda m, k=0: CLOTHS[(int(m.dice.random() * 7) + k) % 7]

    def shade(m):
        canopy(m, x - w * 0.16, y - d * 0.12, w * 0.62, d * 0.7, z + 1.12, pick(m), foot=z)
        mat(m, x - w * 0.16, y - d * 0.08, w * 0.42, d * 0.42, z, pick(m, 1), 0.1)
        jar(m, x + w * 0.38, y - d * 0.32, 0.15, z)
        jar(m, x + w * 0.38, y - d * 0.05, 0.12, z)

    def drying(m):
        for k, what in enumerate(('grain', 'dates', 'rust')):
            mat(m, x + w * (-0.3 + 0.3 * k), y + d * 0.12, w * 0.24, d * 0.55, z, 'reed')
            mat(m, x + w * (-0.3 + 0.3 * k), y + d * 0.12, w * 0.19, d * 0.46, z + 0.02, what, 0.06)
        for k in range(3):
            jar(m, x + w * (-0.36 + 0.17 * k), y - d * 0.36, 0.13 + 0.03 * m.dice.random(), z)
        ladder(m, (x + w * 0.4, y - d * 0.05, z), (x + w * 0.4, y - d * 0.3, z + 0.9), 0.3)

    def washing(m):
        line(m, (x - w * 0.38, y - d * 0.2), (x + w * 0.38, y - d * 0.05), z, pick(m), pick(m, 2), pick(m, 4))
        mat(m, x + w * 0.2, y + d * 0.28, w * 0.4, d * 0.26, z, pick(m, 3))
        basket(m, x - w * 0.28, y + d * 0.28, 0.2, 'grain', z)

    def green(m):
        for k in range(3):
            px = x + w * (-0.34 + 0.2 * k)
            m.lathe(px, y - d * 0.32, [(z, 0.14), (z + 0.24, 0.19)], 'pot', 7)
            bush(m, px, y - d * 0.32, 0.23, ('green', 'bloom', 'olive')[k], z + 0.2, 1)
        canopy(m, x + w * 0.18, y + d * 0.1, w * 0.5, d * 0.52, z + 0.95, 'reed', 0.1, foot=z)
        basket(m, x + w * 0.2, y + d * 0.08, 0.2, 'dates', z)

    return [shade, drying, washing, green]


# ---- Lots ------------------------------------------------------------------------------------------------------------------

def flat(w, d, high, coat, door=DOOR, front=None):
    def body(m):
        room(m, 0, 0, w, d, high, coat, door, horns=coat == 1)
    more = on_roof(0, 0, w, d, high - SINK)
    if front:
        # Its lot has room for a shade before the door.
        def outside(m, roof=more[1]):
            roof(m)
            canopy(m, 0, d / 2 + 0.36, w * 0.78, 0.86, 1.5, front, 0.3)
            basket(m, -0.95, d / 2 + 0.42, 0.2, 'dates')
            basket(m, 0.95, d / 2 + 0.4, 0.18, 'grain')
        more = [outside, *more[:1], more[2]]
    return body, more


def ell(coat, back):
    def body(m):
        room(m, -0.75, -0.45, 2.1, 2.3, back, coat, SIDE)
        room(m, 1.0, -0.75, 1.55, 1.7, 1.7, coat, BLANK, horns=True)
        m.block(1.05, 0.75, 1.5, 1.4, DEEP, 0.05, 'earth')
        low_wall(m, [(0.4, 1.4), (1.7, 1.4), (1.7, 0.15)], 0.72, 0.18, COATS[coat])
        jar(m, 1.42, 0.45, 0.19)
        jar(m, 1.08, 0.36, 0.14)
        oven(m, 0.72, 0.95, 0.26)
    main = on_roof(-0.75, -0.45, 2.1, 2.3, back - SINK)
    side = on_roof(1.0, -0.75, 1.55, 1.7, 1.7 - SINK)
    return body, [lambda m: (main[0](m), side[1](m)), lambda m: (main[2](m), side[3](m)), lambda m: (main[3](m), side[0](m))]


def upper(coat):
    def body(m):
        room(m, 0, 0, 3.1, 2.7, 1.8, coat)
        room(m, -0.55, -0.35, 1.75, 1.75, 1.5, coat, WINDOWS, z=1.6, foot=0.2, rest=(BLANK, SIDE, WINDOWS), horns=True)
        stairs(m, 1.76, 0.1, 2.0, 1.8, 0.4)
        jar(m, 0.95, 0.75, 0.16, 1.8 - SINK)

    def terrace(cloth, other):
        def make(m):
            canopy(m, 0.93, -0.35, 0.95, 1.6, 2.85, cloth, 0.1, foot=1.8 - SINK)
            mat(m, 0.9, -0.3, 0.6, 1.0, 1.8 - SINK, other)
            line(m, (-1.25, 0.95), (0.55, 0.95), 1.8 - SINK, other, 'cream', cloth)
        return make
    top = on_roof(-0.55, -0.35, 1.75, 1.75, 3.1 - SINK)
    return body, [terrace('reed', 'gold'), lambda m: (terrace('rust', 'bars')(m), top[1](m)), lambda m: (terrace('cream', 'rust')(m), top[3](m))]


def yard(w, d, coat, house, plant):
    """A house at the back of its own walled yard."""
    def body(m):
        x, y = w / 2 - 0.1, d / 2 - 0.1
        m.block(0, 0, w - 0.2, d - 0.2, DEEP, 0.04, 'earth')
        low_wall(m, [(-0.5, y), (-x, y), (-x, -y), (x, -y), (x, y), (0.5, y)], 0.74, 0.2, 'brick', 'brick')
        for s in (-1, 1):
            m.block(s * 0.56, y, 0.3, 0.32, DEEP, 1.02, 'brick')
        house(m, coat)
        jar(m, -x + 0.35, y - 0.4, 0.2)
        jar(m, -x + 0.75, y - 0.32, 0.15)
        jar(m, -x + 0.42, y - 0.8, 0.14)

    def more(kind, cloth, r):
        def make(m):
            x, y = w / 2, d / 2
            tree(m, x - 0.85, y - 0.85, r, kind, 0.6)
            m.block(0, y - 0.1, 1.5, 0.3, 1.02, 1.16, 'wood', under=True)
            canopy(m, -x + 1.0, y - 0.82, 1.15, 0.95, 1.25, cloth, 0.12)
            oven(m, 0.15, 0.62, 0.27)
        return make
    return body, [more(plant, 'reed', 0.62), more('bloom', 'rust', 0.56), more('green', 'bars', 0.6)]


def straw(w, d, high, rise, coat, hip=0.0):
    def body(m):
        thatched(m, 0, 0, w, d, high, rise, coat, hip=hip)

    def wood_pile(m):
        for k in range(5):
            m.beam((-w / 2 - 0.12, -0.6 + 0.2 * (k % 3) + 0.1 * (k // 3), 0.1 + 0.17 * (k // 3)), (-w / 2 - 0.12, 0.35 + 0.2 * (k % 3), 0.1 + 0.17 * (k // 3)), 0.09, 'wood', 5)
        jar(m, w / 2 + 0.06, 0.4, 0.15)

    def hung(m):
        m.both([(-w * 0.36, d / 2 + 0.24, 1.15), (-w * 0.2, d / 2 + 0.24, 1.15), (-w * 0.2, d / 2 + 0.24, 0.35), (-w * 0.36, d / 2 + 0.24, 0.35)], (0, 1, 0), 'red', uvs=[(0, 0), (1, 0), (1, 1), (0, 1)])
        basket(m, w * 0.36, d / 2 + 0.2, 0.17, 'grain')
    return body, [wood_pile, hung]


def huts(*all_):
    def body(m):
        for x, y, r in all_:
            hut(m, x, y, r, 1.0 + 0.25 * r, 0.75 + 0.75 * r, r < 0.9)
        if len(all_) > 1:
            jar(m, 0.2, 0.95, 0.15)
    return body, []


def granaries():
    def body(m):
        m.block(0, 0, 3.3, 1.9, DEEP, 0.2, 'stone', 'earth')
        for x, r in ((-1.0, 0.62), (0.05, 0.55), (1.05, 0.6)):
            beehive(m, x, 0, r, 1.8, 0.2)
        basket(m, -0.45, 0.72, 0.17, 'grain', 0.2)
        basket(m, 0.52, 0.74, 0.17, 'grain', 0.2)
    return body, [lambda m: ladder(m, (0.62, 0.9, 0.2), (0.4, 0.3, 1.75), 0.3)]


def hall():
    """The chief's hall, with a porch on posts, shields along its front and a hearth yard."""
    def body(m):
        straw_roof(m, 0, -0.5, 6.4, 3.5, 2.1, 2.4, 0.7, courses=6)
        room(m, 0, -0.5, 6.4, 3.5, 2.1, 0, BLANK, roof=None, beams=False)
        wall = shell(m, 0, -0.5, 6.4, 3.5, DEEP, 2.1, 0)[2]
        wall.band(1.62, 0.3, 'cones', 0.2)
        for c in (-2.5, -1.9, 1.9, 2.5):
            x, y, z = wall.on(c, 1.15, 0.05)
            n = 9
            ring = [(x + 0.24 * math.cos(k / n * math.tau), y + 0.04, z + 0.24 * math.sin(k / n * math.tau)) for k in range(n)]
            m.face(ring, (0, 1, 0), ('red', 'gold', 'blue', 'red')[int(c * 2) % 4])
        thatched(m, 0, 1.75, 2.5, 1.7, 1.75, 1.1, 0, over=0.2)
        for x in (-2.4, -1.75, 1.75, 2.4):
            m.beam((x, 1.55, DEEP), (x, 1.55, 1.98), 0.1, 'wood', 6)
        m.block(0, 1.3, 6.2, 1.5, DEEP, 0.08, 'earth')
        for x, y, r in ((-2.9, 1.8, 0.2), (-2.45, 2.05, 0.17), (2.95, 1.9, 0.2)):
            jar(m, x, y, r)

    def more(m):
        for s in (-1, 1):
            pennant(m, s * 1.55, 2.62, -0.2, 2.6, ('red', 'gold')[s > 0])
        bush(m, 2.6, 2.3, 0.35, 'green')
    return body, [more]


def palace():
    """Rooms round a court with a pool and a colonnade, and a tower over the gate."""
    def body(m):
        room(m, 0, -2.4, 7.0, 1.9, 2.5, 1, WINDOWS, horns=True)
        room(m, -2.7, 0.35, 1.7, 3.6, 2.1, 1, WINDOWS)
        room(m, 2.7, 0.35, 1.7, 3.6, 2.1, 1, WINDOWS)
        room(m, 0, 2.5, 7.0, 1.4, 1.9, 1, BLANK)
        room(m, 0, 2.5, 2.0, 1.7, 2.9, 'lime', DOOR, horns=True)
        room(m, -2.3, -2.4, 1.7, 1.6, 1.4, 1, WINDOWS, z=2.3, foot=0.2, horns=True)
        front = shell(m, 0, 2.5, 7.0, 1.4, DEEP, 1.9, 1)[2]
        for c in (-2.3, 2.3):
            front.stub(c, 0, 0.22, 1.5, 0.12, 'lime')
            front.window(c + 0.55, 0.95)
            front.window(c - 0.55, 0.95)
        tower = shell(m, 0, 2.5, 2.0, 1.7, DEEP, 2.9, 1)
        for k in (0, 1, 2, 3):
            tower[k].band(1.72, 0.34, 'glaze')
        m.block(0, 0.2, 3.9, 3.4, DEEP, 0.08, 'paving')
        # The pool, and a shade on posts along two sides of the court.
        m.block(0, 0.15, 1.5, 1.1, 0.0, 0.2, 'stone')
        m.face([(*p, 0.21) for p in m.corners(0, 0.15, 1.16, 0.78)], (0, 0, 1), 'water')
        for s in (-1, 1):
            m.block(s * 1.55, 0.2, 0.62, 3.2, 1.45, 1.58, 'reed', under=True)
            for y in (-1.2, -0.3, 0.6, 1.5):
                m.beam((s * 1.27, y, 0), (s * 1.27, y, 1.46), 0.075, ('red', 'red')[s > 0], 6)
        jar(m, -0.95, -1.05, 0.17)
        jar(m, 0.95, -1.05, 0.17)

    def more(m):
        for x, y in ((-1.0, 1.05), (1.0, 1.05)):
            m.lathe(x, y, [(0.05, 0.17), (0.34, 0.22)], 'pot', 7)
            tree(m, x, y, 0.42, 'bloom', 0.3, 0.3)
        canopy(m, 1.5, -2.4, 2.3, 1.2, 3.45, 'red', 0.12, foot=2.5 - SINK)
        mat(m, 1.5, -2.35, 1.6, 0.7, 2.5 - SINK, 'gold')
        on_roof(2.7, 0.5, 1.7, 2.8, 2.1 - SINK)[3](m)
        on_roof(-2.7, 0.7, 1.7, 2.6, 2.1 - SINK)[2](m)
        for s in (-1, 1):
            m.beam((s * 1.15, 3.36, -0.2), (s * 1.15, 3.36, 3.3), 0.05, 'wood')
            m.both([(s * 1.15 + 0.03, 3.36, 3.25), (s * 1.15 + s * 0.42, 3.36, 3.25), (s * 1.15 + s * 0.42, 3.36, 1.7), (s * 1.15 + 0.03, 3.36, 1.7)], (0, 1, 0), 'red', uvs=[(0, 0), (1, 0), (1, 1), (0, 1)])
    return body, [more]


def stage(m, w, d, z0, z1, coat, band=None, niches=0.62, lip=True):
    """One stage of a temple: leaning walls with buttresses close together, a band, a coping, and a paved top."""
    walls = shell(m, 0, 0, w, d, z0, z1, coat, 1 - 0.5 / w)
    low, top = m.corners(0, 0, w, d), m.corners(0, 0, w - 0.5, d - 0.5)
    base = max(z0, 0)
    for k, wall in enumerate(walls):
        p, q, r, s = low[k], low[(k + 1) % 4], top[(k + 1) % 4], top[k]
        # In two heights, so that the shade under the coping has an edge.
        mid = z1 - 0.4
        f = (mid - z0) / (z1 - z0)
        at = lambda a, b: (a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f)
        for ring in ([(*p, z0), (*q, z0), (*at(q, r), mid), (*at(p, s), mid)], [(*at(p, s), mid), (*at(q, r), mid), (*r, z1), (*s, z1)]):
            m.face(ring, (*wall.out, 0), coat)
        long = wall.long - 0.7
        many = round(long / niches)
        for i in range(many + 1):
            c = (i / many - 0.5) * long
            if k == 2 and abs(c) < 1.5:
                continue
            wall.stub(c, base - 0.4 if z0 < 0 else z0, niches * 0.42, z1 - base - (0.35 if z0 >= 0 else -0.05), 0.15, coat, False)
        if band:
            wall.band(z1 - 0.36, 0.3, band, 0.1, 0.17)
    if lip:
        flat_roof(m, 0, 0, w - 0.34, d - 0.34, z1 + 0.14, 0.24, 0.14, 'paving', 'roof')
        for k in range(4):
            p, q = m.corners(0, 0, w - 0.34, d - 0.34)[k], m.corners(0, 0, w - 0.34, d - 0.34)[(k + 1) % 4]
            m.face([(*p, z1 - 0.05), (*q, z1 - 0.05), (*q, z1 + 0.14), (*p, z1 + 0.14)], (*walls[k].out, 0), 'roof')
    else:
        m.face([(*p, z1) for p in top], (0, 0, 1), 'paving')
    return walls


def flight(m, x, y0, y1, z0, z1, w, many):
    """A great stair up the front, from `y0` in to `y1`, between two walls. Its steps are large, and their fronts take some of the
    light of their tops: small steep ones run together into a grid from further off."""
    run, rise = (y1 - y0) / many, (z1 - z0) / many
    for k in range(many):
        y, z = y0 + run * k, z0 + rise * (k + 1)
        m.face([(x - w / 2, y, z - rise), (x + w / 2, y, z - rise), (x + w / 2, y, z), (x - w / 2, y, z)], (0, 0.5, 0.85), 'roof', shade=0.72)
        m.face([(x - w / 2, y, z), (x + w / 2, y, z), (x + w / 2, y + run, z), (x - w / 2, y + run, z)], (0, 0, 1), 'roof', shade=0.86)
    for s in (-1, 1):
        a, b = x + s * w / 2, x + s * (w / 2 + 0.3)
        up = 0.32
        m.face([(a, y0 + 0.1, z0 + up), (b, y0 + 0.1, z0 + up), (b, y1, z1 + up), (a, y1, z1 + up)], (0, z1 - z0, y0 - y1), 'roof')
        for c, side in ((a, -s), (b, s)):
            m.face([(c, y0 + 0.1, DEEP), (c, y1, DEEP), (c, y1, z1 + up), (c, y0 + 0.1, z0 + up)], (side, 0, 0), 'mud')
        m.face([(a, y0 + 0.1, DEEP), (b, y0 + 0.1, DEEP), (b, y0 + 0.1, z0 + up), (a, y0 + 0.1, z0 + up)], (0, 1, 0), 'mud')


def temple():
    """The stepped temple: three stages of buttressed brick under painted bands, a great stair, and a white shrine on top."""
    def body(m):
        z, (w, d) = DEEP, (12.6, 10.8)
        for (high, inset), coat, band in zip([(2.0, 3.6), (3.9, 3.3), (5.3, 0)], ('brick', 'warm', 'mud'), (None, 'cones', 'teeth')):
            stage(m, w, d, z, high, coat, band)
            z, w, d = high, w - inset, d - inset
        flight(m, 0, 6.3, 1.85, 0, 5.42, 1.7, 13)
        # The gate through which the stair passes, at the second stage.
        for s in (-1, 1):
            m.block(s * 1.35, 3.6, 0.6, 0.9, 1.9, 4.5, 'pale', taper=0.94)
        m.block(0, 3.6, 3.5, 0.8, 4.4, 4.75, 'glaze', 'lime', under=True)
        floor = room(m, 0, -0.3, 3.5, 2.7, 1.9, 'lime', DOOR, z=5.3, foot=0.1, beams=False, horns=True)
        shrine = shell(m, 0, -0.3, 3.5, 2.7, 5.2, 7.2, 1)
        for k, wall in enumerate(shrine):
            wall.band(6.72, 0.36, 'glaze')
            for c in np.linspace(-0.43, 0.43, 6):
                if k != 2 or abs(c) > 0.2:
                    wall.stub(c * wall.long, 5.4, 0.2, 1.3, 0.1, 'lime', False)
        mat(m, 0, -0.3, 1.4, 1.2, floor, 'red')
        for s in (-1, 1):
            # Fire bowls at the foot of the stair.
            m.lathe(s * 1.7, 6.0, [(-0.4, 0.26), (0.9, 0.2)], 'stone', 8)
            m.lathe(s * 1.7, 6.0, [(0.9, 0.12), (1.12, 0.33)], 'bronze', 9)

    def more(m):
        for x, y, z, r, kind in ((-4.6, 3.9, 2.0, 0.62, 'green'), (4.6, 3.9, 2.0, 0.62, 'green'), (-4.65, -3.7, 2.0, 0.7, 'olive'), (4.65, -3.7, 2.0, 0.66, 'olive'),
                                 (-3.0, 2.35, 3.9, 0.45, 'dry'), (3.0, 2.35, 3.9, 0.45, 'dry'), (-5.0, 0.4, 2.0, 0.5, 'bloom'), (5.0, 0.4, 2.0, 0.5, 'dry')):
            m.block(x, y, r * 1.5, r * 1.5, z, z + 0.32, 'brick', 'soil')
            tree(m, x, y, r, kind, 0.35, z + 0.25)
        for x in (-2.6, 2.6):
            pennant(m, x, 4.55, 2.0, 2.3, 'red')
            pennant(m, x * 1.45, 4.55, 2.0, 2.1, 'blue')
            pennant(m, x * 0.68, 1.35, 5.4, 1.9, 'red')
        for x, y in ((-3.2, 4.4), (3.2, 4.4)):
            jar(m, x, y, 0.24, 2.0, 'clay')
        canopy(m, 0, 1.55, 1.5, 0.8, 6.95, 'red', 0.12, foot=5.4)
    return body, [more]


def shrine():
    """A small town's shrine on one platform, with an altar before it."""
    def body(m):
        stage(m, 5.2, 4.8, DEEP, 0.9, 'brick', None, 0.55)
        floor = room(m, 0, -0.45, 3.3, 2.6, 2.2, 'lime', DOOR, z=0.9, foot=0.1, beams=False, horns=True)
        for k, wall in enumerate(shell(m, 0, -0.45, 3.3, 2.6, 0.8, 3.1, 1)):
            wall.band(2.58, 0.36, 'teeth')
            for c in np.linspace(-0.42, 0.42, 6):
                if k != 2 or abs(c) > 0.2:
                    wall.stub(c * wall.long, 1.0, 0.2, 1.5, 0.1, 'lime', False)
        flight(m, 0, 2.62, 2.0, 0, 1.0, 1.2, 4)
        m.block(1.55, 1.7, 0.62, 0.5, 0.9, 1.4, 'stone')
        m.lathe(1.55, 1.7, [(1.4, 0.1), (1.56, 0.25)], 'bronze', 8)
        mat(m, 0, -0.45, 1.3, 1.0, floor, 'blue')

    def more(m):
        for s in (-1, 1):
            pennant(m, s * 1.05, 1.45, 0.9, 2.0, 'red')
        m.lathe(-1.7, 1.65, [(0.9, 0.2), (1.2, 0.26)], 'pot', 8)
        tree(m, -1.7, 1.65, 0.45, 'bloom', 0.3, 1.1)
    return body, [more]


def manor(base, coat, wing):
    """A large house on its own terrace, in the outline of the shrine: a big town has many houses of that size."""
    top, floor = 0.9 - 0.02, 3.1 - SINK

    def body(m):
        stage(m, 5.2, 4.8, DEEP, 0.9, base, None, 1.1, False)
        room(m, 0, -0.45, 3.3, 2.6, 2.2, coat, DOOR, z=0.9, foot=0.1, horns=coat == 1)
        low_wall(m, [(-0.75, 2.12), (-2.3, 2.12), (-2.3, -2.1), (2.3, -2.1), (2.3, 2.12), (0.75, 2.12)], 1.32, 0.16, COATS[coat], 'roof')
        flight(m, 0, 2.62, 2.0, 0, 1.0, 1.1, 4)
        if wing:
            room(m, wing * 1.72, 1.35, 1.1, 1.3, 1.35, coat, DOOR, z=0.9, foot=0.1, rest=(BLANK, WINDOWS, BLANK))
        jar(m, -wing * 2.0, 1.75, 0.17, top)
        jar(m, -wing * 1.66, 1.86, 0.13, top)

    roofs = on_roof(0, -0.45, 3.3, 2.6, floor)

    def lived(k, plant, cloth):
        def make(m):
            roofs[k](m)
            side = -wing or 1
            canopy(m, side * 1.55, 1.3, 1.25, 1.2, 2.2, cloth, 0.14, foot=top)
            mat(m, side * 1.55, 1.3, 0.8, 0.7, top, CLOTHS[k])
            tree(m, side * 1.98, -1.75, 0.5, plant, 0.5, top)
            tree(m, -side * 1.98, -0.3, 0.42, 'bloom', 0.35, top)
        return make
    return body, [lived(0, 'olive', 'rust'), lived(2, 'green', 'bars'), lived(3, 'olive', 'gold')]


def pen():
    def body(m):
        m.block(0, 0, 3.3, 2.3, DEEP, 0.03, 'earth')
        hurdle(m, [(0.4, 1.12), (1.62, 1.12), (1.62, -1.12), (-1.62, -1.12), (-1.62, 1.12), (-0.5, 1.12)])
        room(m, -0.8, -0.55, 1.2, 0.9, 0.75, 2, BLANK, roof=None, beams=False, rest=(BLANK,) * 3)
        straw_roof(m, -0.8, -0.55, 1.2, 0.9, 0.75, 0.5, over=0.12, courses=3)
        m.block(0.95, -0.72, 1.0, 0.36, 0, 0.24, 'wood', 'water')
        for x, y, a in ((0.4, 0.35, 0.3), (1.05, 0.15, 2.0), (-0.25, 0.65, 1.2)):
            # Sheep.
            dx, dy = math.cos(a), math.sin(a)
            m.blob(x, y, 0.36, 0.23, 'cream', 0.8, 0.12)
            m.blob(x + 0.24 * dx, y + 0.24 * dy, 0.44, 0.1, 'dark', 1, 0, 3, 5)
            for s in (-1, 1):
                m.beam((x + 0.1 * s * dx, y + 0.1 * s * dy, 0), (x + 0.1 * s * dx, y + 0.1 * s * dy, 0.25), 0.05, 'dark', 3)
    return body, []


def plot(rows=('crop', 'crop', 'green')):
    def body(m):
        m.block(0, 0, 3.0, 2.2, DEEP, 0.06, 'soil')
        for y, paint in zip((-0.72, 0.0, 0.72), rows):
            for k in range(7):
                m.blob(-1.26 + 0.42 * k, y + 0.05 * (m.dice.random() - 0.5), 0.17, 0.23, paint, 0.75, 0.4, 3, 5)
        hurdle(m, [(-1.47, 1.07), (1.47, 1.07)], 0.32)
    return body, []


def well():
    def body(m):
        m.lathe(0, 0, [(DEEP, 0.62), (0.5, 0.58)], 'stone', 14, cap=False)
        m.lathe(0, 0, [(0.5, 0.6), (0.5, 0.42), (0.1, 0.4)], 'lime', 14, cap=False)
        m.lathe(0, 0, [(0.19, 0.42), (0.2, 0.41)], 'water', 14)
        for x in (-0.6, 0.6):
            m.beam((x, 0, -0.3), (x, 0, 1.36), 0.07, 'wood', 5)
        m.beam((-0.72, 0, 1.3), (0.72, 0, 1.3), 0.075, 'wood', 6)
        m.beam((0.1, 0, 0.72), (0.1, 0, 1.3), 0.02, 'reed', 3)
        m.lathe(0.1, 0, [(0.52, 0.09), (0.72, 0.13)], 'clay', 7)
    return body, []


one = lambda make: (make, [])
OLIVES, DATE = [one(lambda m, r=r: tree(m, 0, 0, r, 'olive', 0.3 + 0.2 * r)) for r in (0.72, 0.58)], one(lambda m: palm(m, 0, 0))
LOTS = {
    'temple': temple(), 'palace': palace(), 'hall': hall(), 'shrine': shrine(),
    'yard-a': yard(4.2, 4.0, 0, lambda m, c: room(m, -0.45, -0.7, 2.9, 2.3, 2.1, c), 'olive'),
    'yard-b': yard(4.2, 4.0, 2, lambda m, c: thatched(m, 0, -0.75, 3.2, 1.8, 1.4, 1.2, c, over=0.2), 'olive'),
    'yard-c': yard(4.0, 4.2, 1, lambda m, c: (room(m, -0.7, -0.8, 2.4, 2.4, 2.4, c, horns=True), room(m, 1.05, -1.1, 1.4, 1.7, 1.6, c, BLANK)), 'green'),
    'yard-d': yard(4.0, 3.8, 3, lambda m, c: hut(m, -0.4, -0.35, 1.15, 1.3, 1.5), 'olive'),
    'flat-a': flat(3.0, 2.5, 2.1, 0, front='stripe'), 'flat-b': flat(2.8, 2.6, 2.2, 1), 'flat-c': flat(3.3, 2.3, 1.9, 2, SIDE), 'flat-d': flat(2.5, 2.5, 2.5, 3),
    'ell-a': ell(0, 2.3), 'ell-b': ell(2, 2.0), 'upper-a': upper(1), 'upper-b': upper(3),
    'thatch-a': straw(3.2, 2.4, 1.4, 1.5, 0), 'thatch-b': straw(2.8, 2.3, 1.3, 1.6, 2, 0.5), 'thatch-c': straw(2.4, 2.2, 1.4, 1.4, 0),
    'hut-a': huts((0, 0, 1.35)), 'hut-b': huts((-0.85, 0, 1.0), (1.1, 0.2, 0.75)), 'granaries': granaries(),
    'shrine~b': manor('mud', 1, 1), 'shrine~c': manor('warm', 0, -1), 'shrine~d': manor('mud', 3, 0), 'shrine~e': manor('warm', 2, -1),
    'flat-a~b': flat(3.0, 2.5, 2.1, 1, front='blue'), 'flat-a~c': flat(3.0, 2.5, 2.1, 2, SIDE, 'gold'), 'flat-a~d': flat(3.0, 2.5, 2.1, 3, front='rust'),
    'pen': pen(), 'plot-a': plot(), 'plot-b': plot(('green', 'crop', 'bloom')),
    **{f'olive-{k}': OLIVES[k % 2] for k in range(5)}, **{f'date-{k}': DATE for k in range(4)}, 'well': well(),
}


# ---- Between the houses ------------------------------------------------------------------------------------------------------

def shed(w, d, high, coat, door, more):
    """A low room beside a house, lived in on top."""
    def make(m):
        room(m, 0, 0, w, d, high, coat, door, horns=m.dice.random() < 0.5)
        on_roof(0, 0, w, d, high - SINK)[more](m)
    return make


def court(coat, cloth, plant):
    def make(m):
        m.block(0, 0, 2.6, 2.2, DEEP, 0.04, 'paving')
        low_wall(m, [(-0.4, 1.05), (-1.25, 1.05), (-1.25, -1.05), (1.25, -1.05), (1.25, 1.05), (0.4, 1.05)], 0.62, 0.18, coat, 'lime' if coat != 'warm' else 'roof')
        canopy(m, -0.55, -0.35, 1.2, 1.15, 1.3, cloth)
        mat(m, -0.55, -0.35, 0.8, 0.7, 0.04, 'gold')
        tree(m, 0.75, -0.5, 0.5, plant, 0.55)
        jar(m, 0.95, 0.65, 0.16)
        jar(m, 0.62, 0.78, 0.13)
    return make


def stall(cloth, goods):
    def make(m):
        canopy(m, 0, 0, 1.75, 1.35, 1.4, cloth, 0.28)
        m.block(0, 0.32, 1.35, 0.42, -0.4, 0.42, 'wood', 'cream')
        for k, what in enumerate(goods):
            basket(m, -0.45 + 0.45 * k, 0.32, 0.17, what, 0.42)
        basket(m, -0.6, -0.35, 0.2, goods[0])
        jar(m, 0.55, -0.3, 0.18)
    return make


def garden(m):
    m.block(0, 0, 2.2, 1.5, DEEP, 0.07, 'soil')
    low_wall(m, [(-1.05, 0.7), (-1.05, -0.7), (1.05, -0.7), (1.05, 0.7)], 0.34, 0.14, 'mud')
    for y, paint in ((-0.35, 'green'), (0.05, 'crop'), (0.45, 'bloom')):
        for k in range(5):
            m.blob(-0.78 + 0.39 * k, y, 0.18, 0.21, paint, 0.8, 0.4, 3, 5)


def jars(m):
    for x, y, r in ((-0.25, 0.1, 0.2), (0.15, -0.15, 0.23), (0.32, 0.25, 0.16), (-0.1, 0.4, 0.13)):
        jar(m, x, y, r)


def shaded_oven(m):
    oven(m, 0.05, 0, 0.42)
    for k in range(3):
        m.beam((-0.62, -0.3 + 0.18 * k, 0.08), (-0.62 + 0.05, 0.3 + 0.12 * k, 0.08), 0.08, 'wood', 5)


def rack(m):
    line(m, (-0.75, 0), (0.75, 0.1), 0.0, 'rust', 'cream', 'bars')


def heap(m):
    m.lathe(0, 0, [(-0.2, 0.62), (0.45, 0.55), (0.95, 0.12)], 'thatch', 9)


# What may share a wall with a house.
JOINS = ('shed-a', 'shed-b', 'shed-c', 'shed-d')
FILL = [
    ('shed-a', (0.98, 0.93), 1.5, shed(1.7, 1.55, 1.55, 0, DOOR, 1)), ('shed-b', (1.1, 0.98), 1.4, shed(1.95, 1.65, 1.8, 1, SIDE, 3)),
    ('shed-c', (0.95, 0.9), 1.3, shed(1.6, 1.5, 1.4, 2, DOOR, 2)), ('shed-d', (1.25, 0.95), 1.3, shed(2.25, 1.6, 1.65, 3, DOOR, 0)),
    ('court-a', (1.36, 1.16), 1.6, court('mud', 'rust', 'dry')), ('court-b', (1.36, 1.16), 1.4, court('pale', 'bars', 'green')),
    ('stall-a', (0.94, 0.74), 0.75, stall('stripe', ('dates', 'grain', 'rust'))), ('stall-b', (0.94, 0.74), 0.7, stall('blue', ('grain', 'crop', 'dates'))),
    ('bed', (1.13, 0.78), 0.6, garden),
    ('palm-a', (0.42, 0.42), 0.5, lambda m: palm(m, 0, 0, 3.1)), ('palm-b', (0.42, 0.42), 0.4, lambda m: palm(m, 0, 0, 2.4, 9, 0.95)),
    ('bush', (0.45, 0.45), 0.5, lambda m: bush(m, 0, 0, 0.42, 'dry')), ('fig', (0.45, 0.45), 0.9, lambda m: tree(m, 0, 0, 0.62, 'green', 0.5)),
    ('jars', (0.5, 0.52), 0.9, jars), ('oven', (0.7, 0.5), 0.5, shaded_oven), ('rack', (0.82, 0.2), 0.7, rack), ('heap', (0.62, 0.62), 0.35, heap),
    ('shrub', (0.32, 0.32), 0.7, lambda m: bush(m, 0, 0, 0.32, 'olive')),
]


def cart(m):
    """Two solid wheels, a bed with rails, and its load of straw and jars."""
    m.block(-0.15, 0, 1.3, 0.74, 0.44, 0.53, 'wood', under=True)
    for s in (-1, 1):
        m.beam((-0.15, s * 0.43, 0.36), (-0.15, s * 0.52, 0.36), 0.36, 'wood', 10)
        m.beam((-0.15, s * 0.52, 0.36), (-0.15, s * 0.58, 0.36), 0.09, 'bronze', 6)
        m.beam((0.5, s * 0.3, 0.48), (1.18, s * 0.2, 0.14), 0.035, 'wood', 4)
        m.block(-0.15, s * 0.35, 1.3, 0.05, 0.53, 0.78, 'door')
    m.block(-0.78, 0, 0.05, 0.68, 0.53, 0.78, 'door')
    m.lathe(-0.42, 0.02, [(0.5, 0.34), (0.86, 0.3), (1.04, 0.1)], 'thatch', 8)
    jar(m, 0.2, 0.14, 0.14, 0.53)
    jar(m, 0.24, -0.16, 0.13, 0.53, 'clay')


FILL.append(('cart', (1.0, 0.6), 0.0, cart))
# What stands on open ground: beside the road, on a square, inside the Walls where no house is near.
STREET = [('cart', (1.0, 0.6), 1.0), ('well', (0.75, 0.75), 0.5), ('palm-a', (0.9, 0.9), 0.9), ('palm-b', (0.8, 0.8), 0.6), ('fig', (0.6, 0.6), 1.0),
          ('olive-0', (0.7, 0.7), 1.0), ('jars', (0.5, 0.52), 0.6), ('heap', (0.62, 0.62), 0.4), ('stall-a', (0.94, 0.74), 0.4), ('bush', (0.5, 0.5), 0.8)]


# ---- The Walls -------------------------------------------------------------------------------------------------------------

ROUND, SIXTH = 20.5, math.pi / 6
END = ROUND * SIXTH


class Ring(Mesh):
    """A side of the Walls as it runs: x along it, y in from it, z up. Its corners are then laid round the line that
    `Walls::bend` (walls.rs) takes the packs' sides from. What is made while `post` is set is the tower at the side's first corner,
    which turns as one: it may reach no further along than 0.95, and the wall's own first joint comes after that."""

    post = False

    def __init__(self, paint, dice):
        super().__init__(paint, dice)
        self.turned = []

    def face(self, points, *args, **more):
        super().face(points, *args, **more)
        self.turned += [self.post] * (len(self.pos) - len(self.turned))

    def level(self, low=0.8):
        out = super().level(low)
        post = np.array(self.turned)
        (s, y, z), (nx, ny, nz) = out['pos'].T, out['normal'].T
        a = np.where(post, -SIXTH, s / ROUND)
        along, far = np.where(post, s + END, 0), ROUND - y
        c, k = np.cos(a), np.sin(a)
        out['pos'] = np.stack([far * c - along * k, far * k + along * c, z], 1)
        out['normal'] = np.stack([-ny * c - nx * k, -ny * k + nx * c, nz], 1)
        return out


FOOT, WALK, TOP = -0.25, 1.5, 1.98


def merlons(m, s0, s1, y, z, step=0.62, thick=0.22):
    """Rounded teeth along a parapet, each with its pale coping."""
    many = max(1, round((s1 - s0) / step))
    for k in range(many):
        x = s0 + (k + 0.5) / many * (s1 - s0)
        m.block(x, y, step * 0.6, thick, z, z + 0.2, 'ring', top=False)
        m.block(x, y, step * 0.6 + 0.04, thick + 0.04, z + 0.2, z + 0.28, 'crown', taper=0.8)


def stretch(m, s0, s1, stairs_at=None):
    """The wall from one place to another: a stone foot, plastered brick with buttresses, the ends of its beams, a parapet, and
    behind it the walk for the watch."""
    joints = np.linspace(s0, s1, max(2, round((s1 - s0) / 1.55) + 1))
    if s0 < -END + 0.1:
        joints = np.concatenate([[s0, -END + 1.12], np.linspace(-END + 1.12, s1, round((s1 - s0 - 1.12) / 1.55) + 1)[1:]])
    for a, b in zip(joints, joints[1:]):
        for z0, z1, y0, y1, paint, dark in ((FOOT, 0.42, -0.24, -0.22, 'stone', 0.85), (0.42, TOP, -0.17, -0.1, 'ring', 1)):
            m.face([(a, y0, z0), (b, y0, z0), (b, y1, z1), (a, y1, z1)], (0, -1, 0), paint, shade=dark)
        m.face([(a, -0.22, 0.42), (b, -0.22, 0.42), (b, -0.16, 0.44), (a, -0.16, 0.44)], (0, -0.2, 1), 'crown')
        m.face([(a, -0.1, TOP), (b, -0.1, TOP), (b, 0.1, TOP), (a, 0.1, TOP)], (0, 0, 1), 'crown')
        m.face([(a, 0.1, WALK), (b, 0.1, WALK), (b, 0.1, TOP), (a, 0.1, TOP)], (0, 1, 0), 'ring')
        m.face([(a, 0.1, WALK), (b, 0.1, WALK), (b, 0.62, WALK), (a, 0.62, WALK)], (0, 0, 1), 'watch')
        m.face([(a, 0.62, FOOT), (b, 0.62, FOOT), (b, 0.62, WALK), (a, 0.62, WALK)], (0, 1, 0), 'ring')
        # Nothing small may stand where the tower turns.
        if a > -END + 0.5:
            x = (a + b) / 2
            m.block(a, -0.2, 0.42, 0.26, FOOT, 1.62, 'ring', 'crown', taper=0.9, sides=(0, 1, 3))
            for c in (-0.25, 0, 0.25):
                m.block(x + c * (b - a), -0.2, 0.12, 0.24, 1.36, 1.48, 'wood', sides=(0, 1, 3), under=True)
                m.block(x + c * (b - a), 0.68, 0.12, 0.2, 1.3, 1.42, 'wood', sides=(1, 2, 3), under=True)
    first = max(s0, -END + 1.15)
    merlons(m, first, s1, 0, TOP)
    if stairs_at is not None:
        for k in range(7):
            m.block(stairs_at + 0.24 * k, 0.84, 0.24, 0.42, FOOT, WALK - 0.2 * k - 0.05, 'brick', 'watch', sides=(1, 2, 3))


def corner(m):
    """The tower at the side's first corner."""
    m.post = True
    x, y, w, d = -END, 0.14, 1.72, 1.9
    m.block(x, y, w + 0.14, d + 0.14, FOOT, 0.5, 'stone', 'crown', taper=0.98)
    walls = shell(m, x, y, w, d, 0.3, 2.42, 'ring', 0.95)
    clad(m, walls, 'ring', 0.3, 2.42, False)
    for k, wall in enumerate(walls):
        wall.beams(1.92, 0.12, 0.4)
        wall.quad(0, 1.12, 0.17, 0.5, 'dark', 0.012, 0.6)
        for c in (-0.72, 0.72):
            wall.stub(c, 0.5, 0.2, 1.35, 0.07, 'ring')
    m.block(x, y, w * 0.95 + 0.16, d * 0.95 + 0.16, 2.3, 2.42, 'crown', top=False, under=True)
    flat_roof(m, x, y, w * 0.95 + 0.16, d * 0.95 + 0.16, 2.66, 0.17, 0.3, 'crown')
    m.block(x, y, w * 0.95 + 0.16, d * 0.95 + 0.16, 2.42, 2.66, 'ring', top=False)
    for px in (-1, 0, 1):
        for py in (-1, 0, 1):
            if px or py:
                m.block(x + px * 0.8, y + py * 0.9, 0.34 if px else 0.42, 0.34 if py else 0.42, 2.66, 2.94, 'ring', 'crown', taper=0.82)
    m.lathe(x + 0.05, y - 0.05, [(2.36, 0.1), (2.62, 0.08), (2.7, 0.26)], 'bronze', 8)
    m.post = False


def wall(m):
    corner(m)
    stretch(m, -END, END, 4.4)


def gate(m):
    """Two towers with a passage under a painted band, its doors open."""
    corner(m)
    stretch(m, -END, -2.4, -7.2)
    stretch(m, 2.4, END)
    for s in (-1, 1):
        x, y, w, d = s * 1.88, 0.0, 1.3, 1.02
        m.block(x, y, w + 0.12, d + 0.12, FOOT, 0.46, 'stone', 'lime', taper=0.97)
        walls = shell(m, x, y, w, d, 0.3, 2.3, 'lime', 0.96)
        clad(m, walls, 'lime', 0.3, 2.3, False)
        walls[0].band(1.7, 0.3, 'glaze', 0.05)
        walls[2].band(1.7, 0.3, 'teeth', 0.05)
        for c in (-0.36, 0.0, 0.36):
            walls[0].stub(c, 0.5, 0.15, 1.12, 0.06, 'pale')
        walls[2].quad(0, 0.9, 0.2, 0.42, 'dark', 0.012, 0.6)
        flat_roof(m, x, y, w + 0.1, d + 0.1, 2.44, 0.17, 0.26, 'crown')
        m.block(x, y, w + 0.1, d + 0.1, 2.26, 2.44, 'lime', top=False, under=True)
        for px in (-1, 0, 1):
            for py in (-1, 1):
                m.block(x + px * 0.5, y + py * 0.44, 0.28, 0.24, 2.44, 2.64, 'lime', taper=0.8)
        # A door leaf, swung in, and its standard.
        turn = -s * 0.42
        along = lambda t, o=0.0: np.add((s * 1.12, 0.4), m.turn(o, t, turn))
        for k, high in enumerate((1.26, 1.33, 1.36, 1.32)):
            m.block(*along(0.13 + 0.245 * k), 0.1, 0.225, FOOT, high, 'wood', a=turn)
        for z in (0.3, 0.98):
            m.block(*along(0.5), 0.16, 0.98, z, z + 0.09, 'bronze', a=turn)
        m.beam((*along(-0.04), FOOT), (*along(-0.04), 1.5), 0.08, 'wood', 6)
        m.block(s * 1.21, 0.0, 0.1, 1.06, FOOT, 1.5, 'stone')
        m.beam((x, -0.62, FOOT), (x, -0.62, 2.75), 0.045, 'wood')
        m.both([(x - 0.22, -0.64, 2.7), (x + 0.22, -0.64, 2.7), (x + 0.22, -0.64, 1.55), (x - 0.22, -0.64, 1.55)], (0, -1, 0), 'red',
               uvs=[(0, 0), (1, 0), (1, 1), (0, 1)])
    m.block(0, 0, 2.52, 0.66, 1.46, 2.06, 'lime', 'crown', under=True)
    for y, out in ((-0.345, -1), (0.345, 1)):
        for k in range(4):
            a = -1.2 + 0.6 * k
            m.face([(a, y, 1.56), (a + 0.6, y, 1.56), (a + 0.6, y, 1.96), (a, y, 1.96)], (0, out, 0), 'glaze', uvs=[(0, 1), (1, 1), (1, 0), (0, 0)])
    m.block(0, 0, 2.56, 0.74, 1.4, 1.5, 'wood', under=True)
    merlons(m, -1.2, 1.2, -0.22, 2.06, 0.48, 0.18)
    merlons(m, -1.2, 1.2, 0.22, 2.06, 0.48, 0.18)


MODELS = {name: body for name, (body, _) in LOTS.items()}
MODELS |= {f'{name}+{"abcd"[k]}': make for name, (_, more) in LOTS.items() for k, make in enumerate(more)}
MODELS |= {name: make for name, _, _, make in FILL}
MODELS |= {'wall': wall, 'gate': gate}
