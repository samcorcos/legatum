"""The covered gateways that caravans of the 3D map drive out of and into, packed to assets/tabletop/caravan-gates (#4440).

    python3 tools/art/caravans/gates.py

One for each age of town. The road goes in from +x at x = 0, through an opening 3.1 wide and 3 high, onto a dark face at
x = -0.25: `caravans.rs` cuts a caravan off just behind that. A shut door closes the back, on the town's side."""
from pathlib import Path
import sys
import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / 'tools/art/tabletop'))
from pack import pack  # noqa: E402

HALF, HIGH, DARK = 3.1, 6.1, -0.5  # Every measure below is twice its size on the board.
CELL = 128
rng = np.random.default_rng(4440)


# ---- Paint: a cell for each, 8 units across --------------------------------------------------------------------------------

def rough(x, y):
    small = Image.fromarray(rng.normal(0, 1, (max(2, CELL // y), max(2, CELL // x))).astype('f4'))
    n = np.array(small.resize((CELL, CELL), Image.BICUBIC))
    return n / n.std()


def courses(colour, wide, high, joint=0.76, uneven=0.07, off=0.5):
    y, x = np.mgrid[:CELL, :CELL]
    row = y // high
    x = (x + row * int(wide * off)) % CELL
    tone = 1 + uneven * rng.normal(0, 1, (CELL // high + 1, CELL // wide + 1))[row, x // wide]
    seam = (y % high < 1) | (x % wide < 1)
    return np.array(colour, float) * (np.where(seam, joint, tone) * (1 + 0.04 * rough(20, 20) + 0.02 * rough(2, 2)))[..., None]


def plain(colour, uneven=0.05):
    return np.array(colour, float) * (1 + uneven * rough(26, 18) + 0.02 * rough(2, 2))[..., None]


def planks(colour, wide=10):
    x = np.mgrid[:CELL, :CELL][1]
    tone = 1 + 0.08 * rng.normal(0, 1, CELL // wide + 1)[x // wide] + 0.05 * rough(3, 60)
    return np.array(colour, float) * np.where(x % wide < 1, 0.6, tone)[..., None]


PAINT = dict(
    mud=plain((190, 158, 118)), straw=courses((186, 160, 110), 6, 16, 0.86, 0.09), wood=planks((112, 84, 58)), dark=plain((22, 19, 17), 0),
    stone=courses((166, 156, 136), 17, 9), tile=courses((142, 84, 62), 6, 8, 0.72), brick=courses((146, 92, 72), 8, 4, 0.82), slate=courses((92, 96, 102), 9, 7, 0.78),
    trim=plain((186, 176, 154)), concrete=courses((158, 156, 150), 40, 26, 0.88, 0.02, 0), steel=planks((96, 104, 110), 5), roof=plain((118, 118, 114)))


def sheet():
    cells = [np.pad(c, ((2, 2), (2, 2), (0, 0)), 'edge') for c in PAINT.values()]
    rows = [np.concatenate(cells[k:k + 4], 1) for k in range(0, 12, 4)]
    return Image.fromarray(np.concatenate(rows).clip(0, 255).astype('u1'))


# ---- Shapes ----------------------------------------------------------------------------------------------------------------

class Mesh:
    def __init__(self):
        self.pos, self.normal, self.open, self.uv, self.tris = [], [], [], [], []

    def face(self, points, paint, shut=0.0):
        """A flat face, its corners in order, seen from the side its triangles are drawn on."""
        P = np.array(points, float)
        out = -np.cross(P[1] - P[0], P[2] - P[0])
        out /= np.linalg.norm(out)
        # Upright paint runs along the wall and down it. A roof's courses lie across its slope.
        along = np.array([-out[1], out[0], 0]) if abs(out[2]) < 0.95 else np.array([0, 1., 0])
        along /= np.linalg.norm(along)
        down = np.cross(along, out)
        down *= -1 if down[2] > 0 else 1
        k = list(PAINT).index(paint)
        cell = np.array([k % 4, k // 4]) * (CELL + 4) + 2
        flat = np.stack([P @ along, P @ down], 1)
        flat = (flat - flat.min(0)) / max(8., np.ptp(flat, 0).max()) * CELL
        first = len(self.pos)
        self.pos += list(P)
        self.normal += [out] * len(P)
        self.open += list(np.clip(0.72 + 0.28 * P[:, 2] / 4, 0.72, 1) * (1 - shut))
        self.uv += list((cell + flat) / (np.array([4, 3]) * (CELL + 4)))
        self.tris += [(first, first + n, first + n + 1) for n in range(1, len(P) - 1)]

    def box(self, x, y, z, paint, top=None, lean=0.0):
        """`lean` draws its sides in at the top."""
        (a, b), (c, d), (e, f) = x, y, z
        low = [(a, c, e), (b, c, e), (b, d, e), (a, d, e)]
        high = [(a + lean, c + lean, f), (b - lean, c + lean, f), (b - lean, d - lean, f), (a + lean, d - lean, f)]
        for k in range(4):
            n = (k + 1) % 4
            self.face([low[n], low[k], high[k], high[n]], paint)
        self.face([high[3], high[2], high[1], high[0]], top or paint)

    def level(self):
        return dict(pos=np.array(self.pos) / 2, normal=np.array(self.normal), open=np.array(self.open), uv=np.array(self.uv), tris=np.array(self.tris))


def passage(m, deep, wide, high, wall, door, top):
    """The piers, what lies over the road, the dark inside and the shut door at the back."""
    for side in (-1, 1):
        m.box((-deep, 0), sorted((side * HALF, side * wide)), (-1.2, high), wall, top)
    m.box((-deep, 0), (-HALF, HALF), (HIGH, high), wall, top)
    # At the foot of a bridge the gateway stands as high as the road there.
    m.box((-deep, DARK), (-wide, wide), (-8.4, -1.2), wall)
    # The piers and the lintel have no underside. The road is dark under them.
    m.face([(DARK, HALF, -1.2), (DARK, -HALF, -1.2), (DARK, -HALF, HIGH), (DARK, HALF, HIGH)], 'dark', 0.8)
    m.face([(0, -HALF, HIGH), (0, HALF, HIGH), (DARK, HALF, HIGH), (DARK, -HALF, HIGH)], 'dark', 0.6)
    m.face([(-deep + 0.35, -HALF, -1.2), (-deep + 0.35, HALF, -1.2), (-deep + 0.35, HALF, HIGH), (-deep + 0.35, -HALF, HIGH)], door)


def gable(m, deep, wide, eaves, rise, wall, roof):
    """A pitched roof whose ridge runs across the road, so that its long sides face along it."""
    a, b, y, mid = -deep - 0.4, 0.4, wide + 0.35, -deep / 2
    m.face([(b, y, eaves - 0.15), (b, -y, eaves - 0.15), (mid, -y, eaves + rise), (mid, y, eaves + rise)], roof)
    m.face([(a, -y, eaves - 0.15), (a, y, eaves - 0.15), (mid, y, eaves + rise), (mid, -y, eaves + rise)], roof)
    for side in (-1, 1):
        ends = [(-deep, side * wide, eaves - 0.2), (0, side * wide, eaves - 0.2), (mid, side * wide, eaves + rise - 0.2)]
        m.face(ends if side > 0 else ends[::-1], wall)


def mud(far):
    m = Mesh()
    passage(m, 4.4, 4.2, 6.9, 'mud', 'wood', 'straw')
    if not far:
        # Roof beams stand out over the road, and a low rim runs round the roof.
        for y in np.linspace(-3.4, 3.4, 6):
            m.box((-0.1, 0.45), (y - 0.16, y + 0.16), (6.3, 6.62), 'wood')
        for x, y in (((-4.4, -4.05), (-4.2, 4.2)), ((-0.35, 0), (-4.2, 4.2)), ((-4.05, -0.35), (-4.2, -3.85)), ((-4.05, -0.35), (3.85, 4.2))):
            m.box(x, y, (6.9, 7.35), 'mud')
    for side in (-1, 1):
        m.box((-4.7, 0.3), sorted((side * 3.15, side * 4.6)), (-1.2, 3.4), 'mud', lean=0.28)
    return m.level()


def stone(far):
    m = Mesh()
    passage(m, 4.4, 4.3, 7.0, 'stone', 'wood', 'stone')
    gable(m, 4.4, 4.3, 7.0, 2.1, 'stone', 'tile')
    if not far:
        m.box((0, 0.22), (-HALF - 0.3, HALF + 0.3), (HIGH, HIGH + 0.45), 'wood')
        for side in (-1, 1):
            m.box((0, 0.22), sorted((side * HALF, side * (HALF + 0.32))), (-1.2, HIGH), 'trim')
            m.box((-0.5, 0.75), sorted((side * 3.5, side * 4.5)), (-1.2, 3.8), 'stone', lean=0.2)
    return m.level()


def brick(far):
    m = Mesh()
    passage(m, 4.6, 4.3, 7.1, 'brick', 'wood', 'slate')
    gable(m, 4.6, 4.3, 7.1, 1.5, 'brick', 'slate')
    if not far:
        m.box((0, 0.2), (-HALF - 0.45, HALF + 0.45), (HIGH, HIGH + 0.5), 'trim')
        for side in (-1, 1):
            m.box((0, 0.2), sorted((side * 3.65, side * 4.4)), (-1.2, 6.9), 'brick', 'trim')
    return m.level()


def concrete(far):
    m = Mesh()
    passage(m, 4.6, 4.2, 6.9, 'concrete', 'steel', 'roof')
    m.box((-4.8, 0.5), (-4.5, 4.5), (6.9, 7.4), 'concrete', 'roof')
    if not far:
        m.box((0.5, 0.56), (-1.6, 1.6), (6.98, 7.3), 'steel')
        for side in (-1, 1):
            m.box((0, 1.2), sorted((side * 3.5, side * 4.2)), (-1.2, 1.1), 'concrete')
    return m.level()


if __name__ == '__main__':
    pack(ROOT / 'assets/tabletop/caravan-gates', {f.__name__: [f(False), f(True)] for f in (mud, stone, brick, concrete)}, sheet(), lossy=90)
