"""Convex parts, painted with swatches from the 2D map's own land paintings, for the tabletop's solid land works.

Map units: x east, y south, z up. A work leaves the hex's middle free for a unit."""
import os
from contextlib import contextmanager
from multiprocessing import Pool
from pathlib import Path
import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parents[3] / 'app'
# The mark on what is gone once a work is pillaged. The part that moves which it belongs to is added to that.
HERD = 128
TEXELS = 8  # to a map unit, near what the paintings themselves have
# A patch of a painting, drawn 320 wide: its corner, then the ends of its two sides, the first along the grain.
SWATCHES = {
    'thatch': ('public/terrain/library/pasture/shelter-01', (62, 45), (205, 60), (25, 110)),
    'tile': ('public/terrain/library/pasture/shelter-03', (88, 42), (234, 20), (138, 108)),
    'shingle': ('public/terrain/library/mill/sawmill-01', (80, 32), (224, 16), (114, 74)),
    'rubble': ('public/terrain/library/mine/works-03', (142, 130), (204, 112), (142, 250)),
    'drystone': ('public/terrain/library/pasture/pen-04', (125, 128), (240, 120), (125, 178)),
    'ashlar': ('public/terrain/library/quarry/work-01', (170, 132), (232, 114), (170, 212)),
    'lime': ('public/terrain/library/quarry/cut-03', (28, 112), (125, 112), (28, 182)),
    'rock': ('public/terrain/library/mine/works-01', (38, 112), (92, 112), (38, 225)),
    'board': ('public/terrain/library/pasture/shelter-01', (32, 160), (150, 190), (32, 192)),
    'timber': ('public/terrain/library/pasture/shelter-01', (32, 160), (150, 190), (32, 192)),
    'iron': ('public/terrain/library/oil/tank-01', (60, 105), (230, 105), (60, 235)),
    'tin': ('public/terrain/library/quartz/shed-01', (82, 18), (190, 56), (30, 58)),
    'straw': ('public/terrain/library/pasture/detail-01', (70, 95), (255, 95), (70, 235)),
    'spoil': ('public/terrain/library/mine/heap-01', (80, 100), (240, 100), (80, 165)),
    'sand': ('public/terrain/library/quartz/heap-02', (120, 140), (205, 140), (120, 190)),
    'soil': ('public/terrain/library/saltpetre/bed-01', (135, 150), (235, 140), (135, 185)),
    'pool': ('src/assets/improvements/aquaculture', (56, 178), (106, 178), (56, 204)),
    'hide': ('src/assets/map-features/b-camp-512', (124, 102), (160, 102), (124, 126)),
    'marble': ('src/assets/map-features/b-ruin-512', (32, 200), (66, 194), (32, 214)),
    'ivy': ('src/assets/map-features/b-ruin-512', (272, 92), (290, 92), (272, 160)),
}
# Drawn from numbers alone: a middle colour (linear), and how far its marks go from it.
DRAWN = {'cut': ((.62, .52, .37), .10), 'bench': ((.66, .55, .39), .09), 'gold': ((.80, .47, .085), .16), 'bronze': ((.30, .155, .05), .22), 'clay': ((.50, .17, .07), .12), 'plaster': ((.60, .50, .36), .10), 'glow': ((.95, .50, .13), .08), 'bark': ((.20, .135, .08), .2), 'quartz': ((.80, .73, .59), .08), 'salt': ((.80, .77, .68), .09), 'oil': ((.014, .012, .012), .3)}
# The grassland river in ground.wgsl, between the bank and the deep channel.
DRAWN['channel'] = (tuple((v / 255.) ** 2.2 for v in (102, 144, 145)), .12)
# How much a paint shines, of 255. The rest is dull.
GLOSS = {'gold': 235, 'bronze': 150, 'glow': 255, 'oil': 170, 'channel': 105}
# How much of their own marking the busier ones keep, seen this small.
CALM = {'marble': .4, 'lime': .55, 'hide': .55, 'rock': .8, 'spoil': .8}
# Weathered wood: the painting's boards, paler and greyer, so that they show against earth from far off.
PALE = {'timber': (1.75, 1.95, 2.4)}
# These have courses to keep. The rest are laid as they fall.
LAID = {'timber', 'tile', 'shingle', 'rubble', 'drystone', 'ashlar', 'board', 'iron', 'tin'}


def drawn(name, side=192):
    """A seamless square of soft brush marks."""
    luck, (color, far) = np.random.default_rng(len(name)), DRAWN[name]
    k = np.fft.fftfreq(side) * side
    far_off = np.hypot(k[:, None] * .6, k[None])
    marks = np.fft.ifft2(np.fft.fft2(luck.normal(size=(side, side))) * np.exp(-(far_off / 22) ** 2)).real
    out = np.array(color) * (1 + far * (marks / marks.std()).clip(-2, 2))[..., None]
    if name == 'cut':
        out = out * beds(side)[..., None]
    return out.clip(0, 1)


def beds(side):
    """The marks on a cut face: beds of uneven depth, a few joints and slanting cracks, and streaks where water runs down."""
    luck, out = np.random.default_rng(11), np.ones((side, side))
    rows, y = [0], 0
    while y < side - 14:
        y += int(luck.integers(12, 40))
        rows.append(min(y, side))
    rows[-1] = side
    for a, b in zip(rows, rows[1:]):
        bed = out[a:b]
        bed *= luck.uniform(.86, 1.12)
        wave = (1.6 * np.sin(np.arange(side) * 2 * np.pi / side * luck.integers(1, 4) + luck.uniform(0, 6))).round().astype(int)
        for x in np.arange(side)[np.convolve(luck.random(side), np.ones(9) / 9, 'same') > .43]:
            at = min(max(len(bed) - 2 + wave[x], 0), len(bed) - 1)
            bed[at, x] *= .6
            bed[max(at - 1, 0), x] *= .86
        x = int(luck.integers(0, 60))
        while x < side - 6:
            lean = luck.uniform(-.35, .35)
            at = (x + lean * np.arange(len(bed))).round().astype(int) % side
            bed[np.arange(len(bed)), at] *= .62
            bed[np.arange(len(bed)), (at + 1) % side] *= 1.1
            x += int(luck.integers(34, 90))
    streak = np.fft.ifft(np.fft.fft(luck.normal(size=side)) * np.exp(-(np.fft.fftfreq(side) * side / 26) ** 2)).real
    return out * (1 + .07 * streak / streak.std())[None]


def swatch(name):
    """The patch laid square, without the broad light of its painting, linear."""
    if name in DRAWN:
        return drawn(name)
    piece, a, b, c = SWATCHES[name]
    im = Image.open(ROOT / f'{piece}.png').convert('RGBA')
    s = im.width / 320
    a, b, c = (np.array(p) * s for p in (a, b, c))
    w, h = (int(round(np.hypot(*(p - a)))) for p in (b, c))
    u, v = (b - a) / w, (c - a) / h
    im = im.transform((w, h), Image.AFFINE, (u[0], v[0], a[0], u[1], v[1], a[1]), Image.BICUBIC)
    p = np.asarray(im).astype(float)
    solid = p[..., 3] > 200
    p = np.where(solid[..., None], p[..., :3], p[solid][:, :3].mean(0)) / 255
    broad = np.asarray(Image.fromarray((p * 255).astype(np.uint8)).resize((3, 3), Image.BOX).resize((w, h), Image.BICUBIC)) / 255
    p = p * (p.mean((0, 1)) / broad.clip(.05)) ** .7
    p = p.clip(0, 1) ** 2.2
    if name not in LAID:
        # Holes in the painting's own cut-out show as specks.
        gray = p.mean(2)
        speck = gray > gray.mean() + 1.8 * gray.std()
        p[speck] = p[~speck].mean(0)
        p = scattered(p)
        keep = CALM.get(name, 1)
        return p * keep + p.mean((0, 1)) * (1 - keep)
    # Mirrored, so that it repeats without a seam.
    p = (p * PALE.get(name, 1)).clip(0, 1)
    p = np.concatenate([p, p[::-1]], 0)
    return np.concatenate([p, p[:, ::-1]], 1)


def scattered(p, side=192):
    """One seamless square of soft-edged pieces of a patch, laid over one another."""
    luck = np.random.default_rng(3)
    h, w = min(48, p.shape[0]), min(48, p.shape[1])
    y, x = (np.minimum(np.arange(n), np.arange(n)[::-1]) for n in (h, w))
    soft = np.minimum(y[:, None] / (h * .3), x[None] / (w * .3)).clip(0, 1)[..., None]
    out = np.broadcast_to(p.mean((0, 1)), (side, side, 3)).copy()
    for _ in range(10 * side * side // (h * w)):
        i, j = luck.integers(0, p.shape[0] - h + 1), luck.integers(0, p.shape[1] - w + 1)
        bit = p[i:i + h, j:j + w]
        bit = bit[:, ::-1] if luck.random() < .5 else bit
        at = np.ix_((np.arange(h) + luck.integers(side)) % side, (np.arange(w) + luck.integers(side)) % side)
        out[at] = out[at] * (1 - soft) + bit * soft
    return out


def unit(v):
    v = np.asarray(v, float)
    return v / np.linalg.norm(v, axis=-1, keepdims=True)


class Work:
    """The faces of one model: (outline, normals, paint, grain, tint, fine)."""

    def __init__(self, seed, close=False):
        self.faces, self.luck = [], np.random.default_rng(seed)
        # Built for a narrow place: what is `loose` is left out.
        self.close = close
        # The share of the land's own colour at the corners of a face, by its number.
        self.turf = {}
        # Living things made from a source model. They are gone once the work is pillaged.
        self.herd = []
        # The ground that is the work's own, as an outline, and the places round which the earth is trodden if that is not all of it.
        self.floor, self.trodden = [], []
        # Laid out at its true size and place. The rest is made smaller and set down by `works.build`.
        self.laid = False
        # How each part moves, and which part the corners of a face go with, by its number. 0 stands still.
        self.moves, self.part, self.over = [], {}, set()

    @contextmanager
    def loose(self):
        """What is built in here a work can do without, where roads and rivers leave it little room."""
        faces, herd, moves = len(self.faces), len(self.herd), len(self.moves)
        yield
        if self.close:
            del self.faces[faces:], self.herd[herd:], self.moves[moves:]
            for kept in (self.part, self.turf):
                for k in [k for k in kept if k >= faces]:
                    del kept[k]
            self.over = {k for k in self.over if k < faces}

    def resize(self, size, to):
        """All of it at another size about the hex's middle, then set down farther on."""
        to = np.array([*to, 0.])
        self.faces = [(on * size + to, *rest) for on, *rest in self.faces]
        self.herd = [(coat, [(p * size + to, *rest) for p, *rest in levels]) for coat, levels in self.herd]
        self.floor = [np.array(p) * size + to[:2] for p in self.floor]

        def resized(move):
            def there(t):
                m = move(t)
                return np.c_[m[:, :3], size * m[:, 3] + to - m[:, :3] @ to]
            return there
        self.moves = [resized(m) for m in self.moves]

    @contextmanager
    def larger(self, at, by=1.5):
        """What is built in here is so many times as large, about a place on the ground, and moves on the same scale."""
        faces, herd, moves = len(self.faces), len(self.herd), len(self.moves)
        yield
        to = np.array([(1 - by) * at[0], (1 - by) * at[1], 0.])
        self.faces[faces:] = [(on * by + to, *rest) for on, *rest in self.faces[faces:]]
        self.herd[herd:] = [(coat, [(p * by + to, *rest) for p, *rest in levels]) for coat, levels in self.herd[herd:]]

        def scaled(move):
            def there(t):
                m = move(t)
                return np.c_[m[:, :3], by * m[:, 3] + to - m[:, :3] @ to]
            return there
        self.moves[moves:] = [scaled(m) for m in self.moves[moves:]]

    @contextmanager
    def placed(self, at, by, turn=0.):
        """What is built in here round the origin stands at a place, so many times as large and turned, and moves on that scale."""
        faces, herd, moves = len(self.faces), len(self.herd), len(self.moves)
        yield
        c, s = np.cos(turn), np.sin(turn)
        spin = np.array([[c, s, 0], [-s, c, 0], [0, 0, 1]])
        to = np.array([*at, 0.])
        turned = lambda v: np.asarray(v, float) @ spin if np.ndim(v) else v
        self.faces[faces:] = [(on * by @ spin + to, n @ spin, paint, turned(grain), *rest) for on, n, paint, grain, *rest in self.faces[faces:]]
        self.herd[herd:] = [(coat, [(p * by @ spin + to, n @ spin, *rest) for p, n, *rest in levels]) for coat, levels in self.herd[herd:]]

        def there(move):
            def moved(t):
                m = move(t)
                turn = spin.T @ m[:, :3] @ spin
                return np.c_[turn, by * spin.T @ m[:, 3] + to - turn @ to]
            return moved
        self.moves[moves:] = [there(m) for m in self.moves[moves:]]

    @contextmanager
    def moving(self, move, where=lambda p: True, over=False):
        """What is built in here goes as one part. `move` gives its 3 by 4 at a share of the round, and at 0 leaves it where
        it is built. Corners not `where` it asks stay, so that a rope can hang from a beam that does not move. `over` is
        for what turns right over: it keeps its under sides, which nobody sees on the rest."""
        first = len(self.faces)
        yield
        self.moves.append(move)
        for k in range(first, len(self.faces)):
            self.over |= {k} if over else set()
            self.part[k] = [len(self.moves) * bool(where(p)) for p in self.faces[k][0]]

    def face(self, outline, paint, away, tint=1., turf=None, normals=None, fine=False, grain=None):
        """One flat side that looks away from a place. `turf` is how far each corner is grown over by the land round it."""
        on = np.array(outline, float)
        n = unit(np.cross(on[1] - on[0], on[-1] - on[0]))
        n = n if n @ (on.mean(0) - away) > 0 else -n
        if turf is not None:
            self.turf[len(self.faces)] = turf
        self.faces.append((on, np.repeat(n[None], len(on), 0) if normals is None else unit(normals), paint, grain, tint, fine))

    def beast(self, levels, coat, at, turn, moves=(), parts=None):
        """One that stands at a place, its head to the east unless turned. Each level is places, directions, places on its
        coat from 0 to 1, and triangles. `moves` are its parts that move, on its own ground,
        and `parts` tells for each level which of them a corner goes with, from 1, or 0 for none."""
        c, s = np.cos(turn), np.sin(turn)
        spin = np.array([[c, s, 0], [-s, c, 0], [0, 0, 1]])
        there, back = (np.r_[m, [[0, 0, 0, 1]]] for m in (np.c_[spin.T, [*at, 0]], np.c_[spin, -spin @ [*at, 0]]))
        first = len(self.moves)
        self.moves += [lambda t, move=move: (there @ np.r_[move(t), [[0, 0, 0, 1]]] @ back)[:3] for move in moves]
        parts = [[p and p + first for p in level] for level in parts] if moves else [[0] * len(p) for p, *_ in levels]
        self.herd.append((coat, [(p @ spin + [*at, 0], n @ spin, uv, tris, part) for (p, n, uv, tris), part in zip(levels, parts)]))

    def hull(self, points, paint, grain=None, tint=1., smooth=False, fine=False):
        """The convex solid round these points. `fine` parts are left out of the light level."""
        p = np.unique(np.round(np.asarray(points, float), 4), axis=0)
        i, j, k = (np.array(t) for t in zip(*[(a, b, c) for a in range(len(p)) for b in range(a) for c in range(b)]))
        n = np.cross(p[j] - p[i], p[k] - p[i])
        big = np.linalg.norm(n, axis=1) > 1e-6
        i, n = i[big], unit(n[big])
        off = (p[None] * n[:, None]).sum(2) - (p[i] * n).sum(1)[:, None]
        n = np.where((off.max(1) > 1e-3)[:, None], -n, n)
        ok = np.abs(off).min(1) < 1e-3
        ok &= (off.max(1) < 1e-3) | (off.min(1) > -1e-3)
        n, i = n[ok], i[ok]
        planes, first = np.unique(np.round(np.c_[n, (p[i] * n).sum(1)], 2), axis=0, return_index=True)
        tint = np.asarray(tint, float) * self.luck.uniform(.92, 1.08)
        outlines, sides = [], set()
        for q in first:
            flat = np.abs(((p - p[i[q]]) * n[q]).sum(1)) < 2e-3
            if flat.tobytes() in sides:
                continue  # the same side again, its plane rounded the other way
            sides.add(flat.tobytes())
            on = p[flat]
            mid = on.mean(0)
            a = unit(np.cross(n[q], [0, 0, 1]) if abs(n[q][2]) < .9 else np.cross(n[q], [0, 1, 0]))
            b = np.cross(n[q], a)
            on = on[np.argsort(np.arctan2((on - mid) @ b, (on - mid) @ a))]
            outlines.append((on, n[q]))
        for on, m in outlines:
            if m[2] < -.5 and on[:, 2].max() < .3:
                continue  # lies on the ground
            normals = np.repeat(m[None], len(on), 0)
            if smooth:
                normals = unit(np.array([
                    sum(o for q, o in outlines if o @ m > .6 and np.abs(q - c).sum(1).min() < 1e-3) for c in on]))
            self.faces.append((on, normals, paint, grain, tint, fine))

    def box(self, at, size, paint, turn=0., tint=1., fine=False, grain=None):
        """Its middle over the ground, foot height, and size along its own axes."""
        x, y, z = at
        c, s = np.cos(turn), np.sin(turn)
        q = np.array([(a, b, h) for a in (-.5, .5) for b in (-.5, .5) for h in (0, 1)]) * size
        self.hull(np.c_[x + c * q[:, 0] - s * q[:, 1], y + s * q[:, 0] + c * q[:, 1], z + q[:, 2]], paint, grain, tint, fine=fine)

    def beam(self, a, b, thick, paint='board', tint=.9, fine=False):
        a, b = np.array(a, float), np.array(b, float)
        d = unit(b - a)
        side = unit(np.cross(d, [0, 0, 1]) if abs(d[2]) < .95 else np.cross(d, [0, 1, 0]))
        up = np.cross(d, side)
        w, h = np.broadcast_to(thick, 2) / 2
        self.hull([e + i * w * side + j * h * up for e in (a, b) for i in (-1, 1) for j in (-1, 1)], paint, d, tint, fine=fine)

    def round(self, at, rings, paint, sides=10, tint=1., axis=None, fine=False):
        """Rings of (height, radius) round an axis, up unless given."""
        up = unit(axis if axis is not None else [0, 0, 1])
        a = unit(np.cross(up, [0, 1, 0]) if abs(up[1]) < .9 else np.cross(up, [1, 0, 0]))
        b = np.cross(up, a)
        t = np.arange(sides) * 2 * np.pi / sides + self.luck.uniform(0, 6)
        for low, high in zip(rings, rings[1:]):
            self.hull([np.array(at) + h * up + r * (np.cos(k) * a + np.sin(k) * b) for h, r in (low, high) for k in t],
                      paint, up if axis is not None else None, tint, smooth=True, fine=fine)

    def rock(self, at, size, paint, tint=1., n=11, fine=False):
        """A boulder, or a crag, with its foot in the ground."""
        t = self.luck.normal(size=(n, 3))
        t = unit(t) * self.luck.uniform(.82, 1.05, (n, 1))
        t[:, 2] = np.abs(t[:, 2]) * 1.1 - .12
        self.hull(np.array(at) + t * np.array(size), paint, tint=tint, fine=fine)

    def heap(self, at, reach, high, paint, tint=1., fine=False):
        """A tipped heap: a peak off its middle, and a ragged foot."""
        t = np.arange(12) * np.pi / 6 + self.luck.uniform(0, .3, 12)
        r = reach * self.luck.uniform(.92, 1.06, 12)
        rings = [np.c_[k * r * np.cos(t) + .1 * reach * (1 - k), k * r * np.sin(t), np.full(12, z)]
                 for k, z in ((1, -1.), (.62, .46 * high), (.3, .82 * high), (.1, high))]
        self.hull(np.array(at) + np.concatenate(rings), paint, tint=tint, smooth=True, fine=fine)

    def house(self, at, size, walls, roof, turn=0., open_=False, footing=None, chimney=False, door=True):
        """Long side along its own x. `size` is length, width, height of the walls and of the ridge above them."""
        long, wide, tall, rise = size
        c, s = np.cos(turn), np.sin(turn)
        put = lambda q: np.array(at) + np.asarray(q, float) @ np.array([[c, s, 0], [-s, c, 0], [0, 0, 1]])
        l, w = long / 2, wide / 2
        along, down = np.array([c, s, 0]), None
        if open_:
            for x in np.linspace(-l + .4, l - .4, max(2, int(long / 4.5) + 1)):
                for y in (-w + .4, w - .4):
                    self.beam(put([x, y, -2]), put([x, y, tall]), .75, tint=.8)
            for y in (-w + .4, w - .4):
                self.beam(put([-l, y, tall - .3]), put([l, y, tall - .3]), .7, tint=.85)
        else:
            base = 0. if footing is None else tall * .36
            if footing:
                self.hull([put([x, y, z]) for x in (-l - .15, l + .15) for y in (-w - .15, w + .15) for z in (-2, base)], footing, along)
            self.hull([put([x, y, z]) for x in (-l, l) for y in (-w, w) for z in (base - 2 * (footing is None), tall)]
                      + [put([x, 0, tall + rise]) for x in (-l, l)], walls, along)
            if door:
                self.hull([put([x, y, z]) for x in (.1 * l - .95, .1 * l + .95) for y in (w - .2, w + .22) for z in (-1, 3.1)], 'board', [0, 0, 1], .5)
                self.hull([put([x, y, z]) for x in (-.62 * l - .55, -.62 * l + .55) for y in (w - .2, w + .2) for z in (tall * .5, tall * .82)], 'iron', None, .25, fine=True)
                self.hull([put([x, y, z]) for x in (l - .2, l + .2) for y in (-.55, .55) for z in (tall * .95, tall * 1.25)], 'iron', None, .25, fine=True)
        over, thick, e = .9, .55, rise / w
        for k in (-1, 1):
            ridge, eave = [0, tall + rise + thick], [k * (w + over), tall - over * e + thick]
            self.hull([put([x, y, z - d]) for x in (-l - over, l + over) for y, z in (ridge, eave) for d in (0, thick * 1.3)], roof, along)
        if chimney:
            self.box(put([l * .55, -w * .35, tall + rise * .4]), (1.7, 1.7, rise * .6 + 2.4), 'rubble', turn, .9)

    def fence(self, points, high=2.6, paint='board', tint=.9):
        points = [np.array(p, float) for p in points]
        for a, b in zip(points, points[1:]):
            for z in (.38, .82):
                self.beam([*a, high * z], [*b, high * z], (.28, .5), paint, tint)
        # A closed fence ends at the post it began with.
        for p in points[:-1] if np.allclose(points[0], points[-1]) else points:
            self.beam([*p, -1.5], [*p, high * 1.12], .62, paint, tint - .1)

    def logs(self, at, long, rows, turn=0., thick=1.3, paint='board', tint=1., layers=None):
        c, s = np.cos(turn), np.sin(turn)
        for k in range(rows if layers is None else layers):
            for i in range(rows - k):
                y = (i - (rows - k - 1) / 2) * thick
                z = thick * (.5 + .84 * k)
                l = long * self.luck.uniform(.9, 1.05) / 2
                foot = np.array([at[0] - s * y - c * l, at[1] + c * y - s * l, z])
                inner = layers is None and 0 < i < rows - k - 1
                self.round(foot, [(0, thick / 2), (2 * l, thick / 2)], paint, 7, tint, axis=[c, s, 0], fine=inner)
                if paint == 'bark':  # fresh cut at both ends
                    for end in (-.02, 2 * l + .02):
                        t = np.arange(7) * 2 * np.pi / 7
                        disc = foot + end * np.array([c, s, 0]) + .44 * thick * np.c_[-s * np.cos(t), c * np.cos(t), np.sin(t)]
                        self.face(disc, 'salt', foot + l * np.array([c, s, 0]), (1.35, 1.04, .63))

    def stone(self, at, size, paint, turn=0., tint=1., fine=False):
        """A squared block, knocked about at its corners."""
        c, s = np.cos(turn), np.sin(turn)
        q = np.array([(a, b, h) for a in (-.5, .5) for b in (-.5, .5) for h in (0., 1.)]) + self.luck.uniform(-.06, .06, (8, 3))
        q *= size
        self.hull(np.array(at) + np.c_[c * q[:, 0] - s * q[:, 1], s * q[:, 0] + c * q[:, 1], q[:, 2]], paint, [c, s, 0], tint, fine=fine)

    def boat(self, at, long, turn, sail=False):
        """Afloat, with its foot under the water."""
        c, s = np.cos(turn), np.sin(turn)
        put = lambda x, y, z: np.array(at) + [c * x - s * y, s * x + c * y, z]
        l, w = long / 2, long * .16
        rim = [(-l, .25), (-.7 * l, .78), (-.1 * l, 1), (.5 * l, .8), (l, .05)]
        self.hull([put(x, k * y * w, 1.9) for x, y in rim for k in (-1, 1)]
                  + [put(.86 * x, k * .55 * y * w, -1) for x, y in rim for k in (-1, 1)], 'board', [c, s, 0], .8)
        self.hull([put(.9 * x, k * .8 * y * w, z) for x, y in rim for k in (-1, 1) for z in (1.8, 1.96)], 'board', [c, s, 0], .28)
        for k in (-1, 1):
            for (a, b), (x, y) in zip(rim, rim[1:]):
                self.beam(put(a, k * b * w, 2.1), put(x, k * y * w, 2.1), (.35, .5), tint=1.1, fine=True)
        self.beam(put(l, 0, 1), put(l * 1.12, 0, 3.6), .5)
        for x in (-.5, 0, .42):
            self.beam(put(x * l, -.8 * w, 2.05), put(x * l, .8 * w, 2.05), (.8, .2), tint=1.05, fine=True)
        if sail:
            self.beam(put(.1 * l, 0, 1), put(.1 * l, 0, 12.5), .5)
            a, b, d = put(.95 * l, 0, 6), put(-.6 * l, .8, 13.5), put(-.75 * l, 1.6, 4.4)
            self.beam(a, b, .4)
            belly = put(-.1 * l, 1.9, 7)
            for q in ((a, b, belly), (b, d, belly), (d, a, belly)):
                self.hull([p + [0, 0, h] for p in q for h in (0, .12)], 'plaster', None, [1.18, 1.2, 1.24])


def sky(rays):
    k = np.arange(rays) + .5
    up, turn = 1 - k / rays, k * np.pi * (3 - 5 ** .5)
    flat = np.sqrt(1 - up * up)
    return np.c_[flat * np.cos(turn), flat * np.sin(turn), up]


def openness(at, normal, tris, rays):
    """The share of the sky each point sees past the triangles (n, 3, 3)."""
    at, normal, tris = (np.asarray(v, np.float32) for v in (at, normal, tris))
    a, e, f = tris[:, 0], tris[:, 1] - tris[:, 0], tris[:, 2] - tris[:, 0]
    seen, whole = np.zeros(len(at)), np.zeros(len(at))
    for d in sky(rays).astype(np.float32):
        weight = (normal @ d).clip(0)
        if not weight.any():
            continue
        whole += weight
        p = np.cross(d, f)
        det = (e * p).sum(1)
        det = np.where(abs(det) < 1e-9, 1e-9, det)
        for low in range(0, len(at), 4000):
            q = slice(low, low + 4000)
            s = (at[q] + normal[q] * .06)[:, None] - a[None]
            u = (s * p).sum(2) / det
            t = np.cross(s, e[None])
            v, t = t @ d / det, (t * f).sum(2) / det
            hit = ((u >= 0) & (v >= 0) & (u + v <= 1) & (t > .02)).any(1)
            seen[q] += weight[q] * ~hit
    # A side that faces the ground sees only what the ground throws back.
    return np.where(whole > 0, seen / np.maximum(whole, 1e-9), .35)


def lay(flat, low, w, h, turn, pad=2):
    """Where each texel of a face's own piece of the sheet lies on it."""
    gx, gy = np.meshgrid(np.arange(-pad, w + pad), np.arange(-pad, h + pad))
    a, b = (gy, gx) if turn else (gx, gy)
    return low + np.stack([a, b], 2) / TEXELS


def daylight(face):
    """The light on a face, at every fifth texel and at its corners."""
    on, m, u, v, flat, low, (w, h), turn, normals, solid = face
    place = lay(flat, low, w, h, turn)[::5, ::5]
    near = place.reshape(-1, 2)
    world = near[:, :1] * u + near[:, 1:] * v + m * (on[0] @ m)
    # Only what stands close by.
    close = solid[((solid.min(1) < on.max(0) + 7) & (solid.max(1) > on.min(0) - 7)).all(1)]
    # Nor can what lies behind the face shut out any sky.
    front = close[((close - on[0]) @ m > 0).any(1)]
    return openness(world, np.repeat(m[None], len(world), 0), front, 16).reshape(place.shape[:2]), openness(on, normals, close, 32)


def seen_whole(pos, normal, solid):
    """The light at the corners of something round, past what stands close by."""
    close = solid[((solid.min(1) < pos.max(0) + 7) & (solid.max(1) > pos.min(0) - 7)).all(1)]
    return .3 + .7 * openness(pos, normal, close, 32)


def bake(works, width, height):
    """Paint every face into one sheet. Returns the models for `pack` and the picture. The parts that move are numbered from 1
    through all the works, in their order."""
    paints = {n: swatch(n) for n in (*SWATCHES, *DRAWN)}
    pad, charts = 2, []
    for name, work in works.items():
        for k, (on, normals, paint, grain, tint, fine) in enumerate(work.faces):
            m = unit(normals.mean(0))
            m = unit(np.cross(on[1] - on[0], on[2] - on[0])) if len(on) > 2 else m
            m = m if m @ normals.mean(0) > 0 else -m
            u = np.array(grain, float) if grain is not None else np.cross(m, [0, 0, 1])
            u = u - m * (u @ m)
            if np.linalg.norm(u) < .2:
                u = np.cross(m, [0, 1, 0] if abs(m[1]) < .9 else [1, 0, 0])
            u = unit(u)
            v = np.cross(m, u)
            v = -v if v[2] > 0 else v  # down the picture is down the wall
            flat = np.c_[on @ u, on @ v]
            low = flat.min(0)
            size = np.ceil((flat.max(0) - low) * TEXELS).astype(int) + 1
            turn = size[1] > size[0]
            charts.append((name, k, on, m, u, v, flat, low, size[::-1] if turn else size, turn))
    sheet = np.zeros((height, width, 3))
    used = np.zeros((height, width), bool)
    order = sorted(range(len(charts)), key=lambda i: -charts[i][8][1])
    x = y = row = 0
    models = {n: [] for n in works}
    sides = lambda faces: np.concatenate([np.zeros((0, 3, 3)), *[[(on[0], on[i], on[i + 1]) for i in range(1, len(on) - 1)] for on, *_ in faces]])
    solids = {n: sides(w.faces) for n, w in works.items()}
    # What moves throws no lasting shade on what stands still.
    fixed = {n: sides([f for k, f in enumerate(w.faces) if k not in w.part]) for n, w in works.items()}
    before = dict(zip(works, np.cumsum([0] + [len(w.moves) for w in works.values()])))
    # A herd shuts no light out of what is built, or its shade would stay when it is gone.
    # The light takes nearly all of the time. It is the same however many processes (`JOBS`) share it.
    faces = [(*charts[i][2:], works[charts[i][0]].faces[charts[i][1]][1],
              (solids if charts[i][1] in works[charts[i][0]].part else fixed)[charts[i][0]]) for i in order]
    with Pool(int(os.environ.get('JOBS', 1))) as pool:
        lights = pool.map(daylight, faces, 16)
    for i, (seen, corner) in zip(order, lights):
        name, k, on, m, u, v, flat, low, (w, h), turn = charts[i]
        if x + w + 2 * pad > width:
            x, y, row = 0, y + row, 0
        row = max(row, h + 2 * pad)
        if y + row > height:
            raise ValueError(f'the sheet is full: {i} of {len(charts)}')
        _, normals, paint, grain, tint, fine = works[name].faces[k]
        place = lay(flat, low, w, h, turn, pad)
        # Inward from each side of the outline.
        area = np.roll(flat, -1, 0)
        spin = np.sign((flat[:, 0] * area[:, 1] - flat[:, 1] * area[:, 0]).sum())
        side = unit(area - flat)
        inward = np.stack([-side[:, 1], side[:, 0]], 1) * spin
        rim = np.min([(place - p) @ q for p, q in zip(flat, inward)], 0)
        rim = rim.clip(0, None)
        cloth = paints[paint]
        shift = works[name].luck.integers(0, 4000, 2)
        c = cloth[((place[..., 1] * TEXELS).astype(int) + shift[0]) % cloth.shape[0], ((place[..., 0] * TEXELS).astype(int) + shift[1]) % cloth.shape[1]]
        # Shade settles in the corners, and worn edges catch a dry brush.
        seen = np.asarray(Image.fromarray(seen.astype(np.float32)).resize((place.shape[1], place.shape[0]), Image.BILINEAR))
        corners = (normals @ m).min() > .999  # not the faces of one round surface
        worn = 1 + .38 * corners * np.clip(1 - rim / .28, 0, 1) * works[name].luck.uniform(.5, 1.2, rim.shape)
        grime = .72 + .28 * np.clip((place[..., 0] * u[2] + place[..., 1] * v[2] + m[2] * (on[0] @ m)) / 2.2, 0, 1)
        c = c * tint * (worn * grime * (.5 + .5 * seen))[..., None]
        sheet[y:y + h + 2 * pad, x:x + w + 2 * pad] = c
        used[y:y + h + 2 * pad, x:x + w + 2 * pad] = True
        q = (flat - low) * TEXELS
        q = q[:, ::-1] if turn else q
        uv = (q + [x + pad + .5, y + pad + .5]) / [width, height]
        # The view never leans lower than 20 degrees, so nobody sees a side that faces the ground, nor one that sees no sky.
        if k in works[name].over or m[2] > -.94 and max(seen.max(), corner.max()) > 0:
            models[name].append((k, uv, .3 + .7 * corner))
        x += w + 2 * pad
    # The coats lie in a row under the faces, each with its edge carried out over the gap.
    x, y, coats = 0, y + row, {}
    for coat in {id(c): c for w in works.values() for c, _ in w.herd}.values():
        h, w = coat.shape[:2]
        if y + h + 8 > height or x + w + 8 > width:
            raise ValueError('no room for the coats')
        sheet[y:y + h + 8, x:x + w + 8] = np.pad(coat, ((4, 4), (4, 4), (0, 0)), 'edge')
        used[y:y + h + 8, x:x + w + 8] = True
        coats[id(coat)] = np.array([x + 4, y + 4]), np.array([w, h])
        x += w + 8
    sheet[~used] = sheet[used].mean(0)
    print(f'{len(charts)} faces and {len(coats)} coats fill {np.flatnonzero(used.any(1)).max() + 1} of {height} rows')
    out = {}
    for name, faces in models.items():
        levels = []
        for light in (False, True):
            pos, normal, uvs, opens, tris, extra = [], [], [], [], [], []
            for k, uv, open_ in sorted(faces, key=lambda f: f[0]):
                on, normals, paint, _, _, fine = works[name].faces[k]
                if light and fine:
                    continue
                n = sum(map(len, pos))
                fan = [(n, n + i, n + i + 1) for i in range(1, len(on) - 1)]
                # Outward triangles have an inward cross product in this left-handed space.
                if np.cross(on[1] - on[0], on[2] - on[0]) @ normals[0] > 0:
                    fan = [(a, c, b) for a, b, c in fan]
                turf = works[name].turf.get(k, [0] * len(on))
                part = works[name].part.get(k, [0] * len(on))
                extra += [(0, GLOSS.get(paint, 0), round(255 * t), p and p + before[name]) for t, p in zip(turf, part)]
                pos.append(on), normal.append(normals), uvs.append(uv), opens.append(open_), tris.extend(fan)
            herd = works[name].herd
            for k, (coat, shapes) in enumerate(herd):
                at, facing, uv, sides, part = shapes[light]
                others = [s[-1][0][s[-1][3]] for j, (_, s) in enumerate(herd) if j != k]
                corner, size = coats[id(coat)]
                tris.extend((sides + sum(map(len, pos))).tolist())
                pos.append(at), normal.append(facing), uvs.append((corner + uv * size) / [width, height])
                opens.append(seen_whole(at, facing, np.concatenate([solids[name], at[sides], *others])))
                extra += [(0, 0, 0, HERD + (p and p + before[name])) for p in part]
            pos, normal = np.concatenate(pos), np.concatenate(normal)
            levels.append(dict(pos=pos, normal=normal, open=np.concatenate(opens), uv=np.concatenate(uvs).clip(0, 1), tris=np.array(tris)))
            if np.any(extra):
                levels[-1]['extra'] = np.array(extra)
        # A light level is worth its room only where it leaves out a quarter of the triangles. A close layout is light as it is.
        light = len(levels[1]['tris']) < .75 * len(levels[0]['tris']) and not works[name].close
        out[name] = levels if light else levels[:1]
    return out, Image.fromarray((sheet.clip(0, 1) ** (1 / 2.2) * 255).round().astype(np.uint8))
