"""What the natural wonders' cliffs and falls are built with: noise, paint, and ribbons of solid ground along a line.

Map units about the hex's middle: x east, y south, z up over open ground. A picture or a height field covers 72 by 72 of
them, north up."""
from pathlib import Path
import hashlib, io, json
import numpy as np
from PIL import Image
from pack import CORNER, corners

ROOT = Path(__file__).resolve().parents[3]
PACK = ROOT / 'assets/tabletop/wonders'
HEX, SPAN = 36., 72.
PAINT, HIGH = 512, 256
SHEET = 1024, 2048
# How the board tells moving water from the rest of a model: `extra.x` in models.wgsl, for what falls and what flows.
FALLS, FLOWS = 255, 128
# Water's place on the sheet is where it is on its own strip instead, in units of this many.
STRIP = 128.
# Rock is drawn this many texels to a unit.
ROCK = 8.


def smooth(a, b, v):
    t = np.clip((np.asarray(v, float) - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def field(n=PAINT):
    """The places of a picture's texels."""
    at = (np.arange(n) + .5) / n * SPAN - SPAN / 2
    return np.meshgrid(at, at)


def noise(shape, size, seed, stretch=(1, 1)):
    """Seamless soft noise about 0, one unit strong, with features `size` texels wide."""
    h, w = shape
    y, x = np.fft.fftfreq(h)[:, None] * stretch[1], np.fft.rfftfreq(w)[None] * stretch[0]
    white = np.fft.rfft2(np.random.default_rng(seed).normal(size=shape))
    out = np.fft.irfft2(white * np.exp(-((x * x + y * y) * (2.2 * size) ** 2)), shape)
    return (out - out.mean()) / out.std()


def edge(x, y):
    """How far out a place lies, 1 at the hex's sides."""
    return np.maximum(abs(x), .5 * abs(x) + .8660254 * abs(y)) / 31.176915


def brim(x, y, big, mid):
    """The same, but rounded at the hex's corners and uneven, for land that runs down to the plain round it."""
    return np.maximum(edge(x, y), np.hypot(x, y) / 34.) + .035 * big + .015 * mid


def foot(x, y, big, mid):
    """The same again, for a high back that must not show the hex: a round and uneven foot, clear of its corners."""
    out = edge(x, y)
    return np.maximum(out, .25 * out + .75 * np.hypot(x, y) / 31.2) + .035 * (big + mid)


# The widest base of a piece (`base.radius` in assets/tabletop/unit-*/manifest.json) is 20 wide. A road round the back lies as
# high as the ground does up to 3.6 along it, so its ground must stay as well.
BASE = 24.


def held(x, y, stand):
    """How much of the ground here a piece needs, which stands at `stand` in crates/render/src/board/wonders.rs: all of it
    under the widest base, none a little way past that. Land::under seats a base on the highest ground below it."""
    return smooth(BASE + 4, BASE, np.hypot(x - stand[0], y - stand[1]))


def coves(x, y, *cuts):
    """How far the foot of a high back draws in from the hex's side: for each cove its bearing from the east by the north and
    its half width, in degrees, then its depth, 1 being the whole way in."""
    a = np.degrees(np.arctan2(-y, x))
    return sum(deep * np.exp(-((((a - at + 180) % 360 - 180) / wide) ** 2)) for at, wide, deep in cuts)


def scree(c, out, small, mid):
    """The paint of a high back, whose foot lies at 1: a skirt of rubble there, and past it the map's own land."""
    out = out + .03 * mid + .02 * small
    rubble = rgb(142, 122, 94) * (1 + .20 * small + .08 * mid)[..., None]
    c = mixed(c, rubble, .8 * smooth(.84, .93, out) * smooth(-1.4, .2, small + .5 * mid))
    return c, smooth(1.03, .95, out)


def ring(x, y):
    """How far a place lies from the road round the back (`ring` in crates/render/src/board/wonders.rs)."""
    a = np.radians(np.linspace(-30, 210, 361))
    c, s = np.cos(a), np.sin(a)
    sides = sum(abs(e) ** 6 for e in (c, .5 * c + .8660254 * s, .5 * c - .8660254 * s))
    far = 28.044 * sides ** (-1 / 6) * (1 - .015 * (1 + (np.sin(5 * a + 1) + np.sin(3 * a + 2)) / 2))
    x, y = np.asarray(x, float), np.asarray(y, float)
    return np.min([np.hypot(px - x, py - y) for px, py in zip(far * c, -far * s)], axis=0)


def line(points, step):
    """A smooth line through these points, a place every `step` units."""
    p = np.array(points, float)
    p = np.r_[[2 * p[0] - p[1]], p, [2 * p[-1] - p[-2]]]
    t = np.linspace(0, 1, 40, endpoint=False)[:, None]
    fine = [.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t * t + (3 * b - a - 3 * c + d) * t ** 3)
            for a, b, c, d in zip(p, p[1:], p[2:], p[3:])]
    fine = np.concatenate([*fine, p[-2:-1]])
    far = np.r_[0, np.hypot(*np.diff(fine, axis=0).T).cumsum()]
    at = np.linspace(0, far[-1], max(int(round(far[-1] / step)), 1) + 1)
    return np.c_[np.interp(at, far, fine[:, 0]), np.interp(at, far, fine[:, 1])], at


def off(path, side):
    """Which way is out from a line at each of its places: to the right going along it for 1, south being right of east."""
    d = np.gradient(path, axis=0)
    d /= np.hypot(*d.T)[:, None]
    return side * np.c_[-d[:, 1], d[:, 0]]


def ribbon(path, out, reach, high, uv, extra=(0, 0, 0, 0), soft=False):
    """Ground along a line. `reach` and `high` (places, steps) say how far out from the line and how high each step of its
    profile lies; `uv` is as large again by 2. Each step has a hard edge unless `soft`."""
    reach, high = (np.broadcast_to(np.asarray(v, float), (len(path), np.shape(v)[-1])) for v in (reach, high))
    pos = np.dstack([path[:, None] + out[:, None] * reach[..., None], high])
    n, m = reach.shape
    along = np.gradient(pos, axis=0)

    def looks(down):
        look = np.cross(along if soft else (along[:, :-1] + along[:, 1:]) / 2, down)
        rise = np.dstack([np.broadcast_to(out[:, None], (*look.shape[:2], 2)), np.full(look.shape[:2], .6)])
        look *= np.sign((look * rise).sum(2) + 1e-12)[..., None]
        return look / np.maximum(np.linalg.norm(look, axis=2), 1e-9)[..., None]

    uv, extra = np.broadcast_to(uv, (n, m, 2)), np.broadcast_to(extra, (n, m, 4))
    parts = []
    if soft:
        parts.append((pos, looks(np.gradient(pos, axis=1)), uv, extra))
    else:
        look = looks(np.diff(pos, axis=1))
        for k in range(m - 1):
            two = slice(k, k + 2)
            parts.append((pos[:, two], np.repeat(look[:, k:k + 1], 2, 1), uv[:, two], extra[:, two]))
    return joined([sheet(*p) for p in parts])


def sheet(pos, normal, uv, extra):
    """A grid of corners as triangles."""
    n, m = pos.shape[:2]
    at = np.arange(n * m).reshape(n, m)
    a, b, c, d = at[:-1, :-1], at[1:, :-1], at[1:, 1:], at[:-1, 1:]
    tris = np.concatenate([np.stack(t, -1).reshape(-1, 3) for t in ((a, b, c), (a, c, d))])
    return wound(dict(pos=pos.reshape(-1, 3), normal=normal.reshape(-1, 3), uv=uv.reshape(-1, 2),
                      extra=extra.reshape(-1, 4), tris=tris))


def wound(m):
    """Its triangles the way round the board wants them, without those that have no width."""
    a, b, c = (m['pos'][m['tris'][:, k]] for k in range(3))
    face = np.cross(b - a, c - a)
    inward = (face * m['normal'][m['tris']].sum(1)).sum(1) > 0
    tris = m['tris'].copy()
    tris[inward] = tris[inward][:, ::-1]
    return {**m, 'tris': tris[np.linalg.norm(face, axis=1) > 1e-6]}


def joined(parts):
    counts = np.cumsum([0, *(len(p['pos']) for p in parts)])
    return {k: np.concatenate([np.asarray(p[k]) + c * (k == 'tris') for p, c in zip(parts, counts)]) for k in parts[0]}


def openness(m, high, ways=16):
    """How much sky each corner sees, over the finished ground and the model's own shape."""
    n, tops = len(high), high.copy()
    at = lambda p: tuple(((p[..., k] + SPAN / 2) / SPAN * n).astype(int).clip(0, n - 1) for k in (1, 0))
    tri = m['pos'][m['tris']]
    for a in np.linspace(0, 1, 7):
        for b in np.linspace(0, 1 - a, max(int(7 * (1 - a)), 1)):
            p = tri[:, 0] * (1 - a - b) + tri[:, 1] * a + tri[:, 2] * b
            np.maximum.at(tops, at(p), p[:, 2])
    from_ = m['pos'] + m['normal'] * .5
    seen = np.zeros(len(from_))
    for k in range(ways):
        way = np.array([np.cos(2 * np.pi * k / ways), np.sin(2 * np.pi * k / ways)])
        rise = np.zeros(len(from_))
        for far in (.6, 1.2, 2, 3, 4.5, 7, 10, 15):
            there = from_[:, :2] + way * far
            inside = (abs(there) < SPAN / 2).all(1)
            rise = np.maximum(rise, np.where(inside, tops[at(there)] - from_[:, 2], 0) / far)
        # The share of the sky this way over what rises there, and how squarely the face looks at it.
        clear = 1 - rise / np.hypot(1, rise)
        seen += clear * np.clip(.5 + .5 * m['normal'][:, 2] + .5 * m['normal'][:, :2] @ way, 0, 1) / ways
    whole = np.clip(.5 + .5 * m['normal'][:, 2], .5, 1)
    return np.clip(.22 + .78 * seen / whole, 0, 1)


def rgb(*c):
    return np.array(c) / 255.


def texture(name):
    """One of the 2D map's ground textures over the hex, without its broad light."""
    im = Image.open(ROOT / f'assets/terrain-sources/ground/{name}.png').convert('RGB').resize((768, 768), Image.LANCZOS)
    a = np.asarray(im).astype(float) / 255
    broad = np.asarray(im.resize((6, 6), Image.BOX).resize((768, 768), Image.BICUBIC)).astype(float) / 255
    return (a / broad.clip(.05))[128:640, 128:640]


def between(a, b, t):
    return a + (b - a) * t


def mixed(a, b, t):
    return between(a, b, np.asarray(t)[..., None])


def shrunk(z, r):
    """The least of a field within r texels."""
    for axis in (0, 1):
        z = np.min([np.roll(z, k, axis) for k in range(-r, r + 1)], axis=0)
    return z


def on_rock(place, along, down, tall):
    """Where a wall's corners lie on its rock's picture: so far along it, and this share of its height down."""
    left, top, wide, high = place
    u = (np.asarray(along) * ROCK) % (wide - 1)
    return np.stack([(left + .5 + u) / SHEET[0], (top + 1 + np.clip(down, 0, 1) * min(tall * ROCK, high - 2)) / SHEET[1]], -1)


def grove(pack, places, high, seed):
    """Trees at these places: x, y, size, and which."""
    luck = np.random.default_rng(seed)
    at = lambda v: int(np.clip((v + 36) / 72 * PAINT, 0, PAINT - 1))
    return [pack.tree(kind, x, y, high[at(y), at(x)] - .25, size, luck.uniform(0, 6.28)) for x, y, size, kind in places]


def finish(model, high):
    """A model with how open each corner lies, once all of it stands."""
    own = openness(model, high)
    return {**model, 'open': np.where(model['extra'][:, 0] > 0, np.maximum(own, .8), np.minimum(own, model['open']))}


def distance(x, y, places):
    """How far each place is from the nearest of these."""
    shape = np.shape(x)
    a = np.c_[np.ravel(x), np.ravel(y)]
    best = np.full(len(a), np.inf)
    for p in places[::2]:
        best = np.minimum(best, np.hypot(a[:, 0] - p[0], a[:, 1] - p[1]))
    return best.reshape(shape)


def side_of(path, to):
    """Which side of a line a place is on, as `off` counts them."""
    out = off(path, 1)
    k = np.hypot(*(path - to).T).argmin()
    return 1 if (np.array(to) - path[k]) @ out[k] > 0 else -1


def sampled(high, path, out, far):
    """The ground's height so far out from a line."""
    p = path + out * far
    i, j = (((p[:, k] + 36) / 72 * PAINT).astype(int).clip(0, PAINT - 1) for k in (1, 0))
    v = high[i, j]
    return np.convolve(np.pad(v, 3, 'edge'), np.ones(7) / 7, 'valid')


def tucked(ground, path, out, far):
    """How high the far side of a cliff's brow ends so far out: just under the ground, so that no gap shows from behind."""
    p = [path + out * (far + d) for d in (-.3, 0, .3)]
    i = [((q[:, ::-1] + 36) / 72 * PAINT).astype(int).clip(0, PAINT - 1) for q in p]
    return np.min([ground[tuple(k.T)] for k in i], axis=0) - .12


class Pack:
    """The published pack, with some of its wonders built anew. Everything else in it stays byte for byte as it was."""

    def __init__(self):
        self.list = json.loads((PACK / 'manifest.json').read_text())
        self.files = {f.name: f.read_bytes() for f in PACK.iterdir() if f.name != 'manifest.json'}
        self.mesh = {}
        for name, m in self.list['models'].items():
            cut = lambda file, wide, at: self.files[file][at[0] * wide:sum(at) * wide]
            self.mesh[name] = [(np.frombuffer(cut('mesh.v', 24, l['corners']), CORNER).copy(), cut('mesh.i', 2, l['indices']))
                               for l in m['levels']]
        old = Image.open(io.BytesIO(self.files['paint.webp'])).convert('RGB')
        self.paint = Image.new('RGB', SHEET)
        self.paint.paste(old)
        if old.height != SHEET[1]:
            # The sheet grew: everything on it keeps its texels.
            for levels in self.mesh.values():
                for v, _ in levels:
                    v['uv'][:, 1] = (v['uv'][:, 1].astype(float) * old.height / SHEET[1]).round()
        self.tree_list = json.loads((PACK.parent / 'trees/manifest.json').read_text())['models']
        self.tree_v = np.frombuffer((PACK.parent / 'trees/mesh.v').read_bytes(), CORNER)
        self.tree_i = np.frombuffer((PACK.parent / 'trees/mesh.i').read_bytes(), '<u2')

    def tree(self, kind, x, y, z, size, turn):
        """One of the map's own trees in its lighter form. Their paint lies at the top of this sheet too."""
        level = self.tree_list[kind]['levels'][-1]
        (v0, vn), (i0, n) = level['corners'], level['indices']
        v, (c, s) = self.tree_v[v0:v0 + vn], (np.cos(turn), np.sin(turn))
        about = np.array([[c, -s, 0], [s, c, 0], [0, 0, 1]])
        normal = v['normal'] / 127.
        normal = normal / np.linalg.norm(normal, axis=1)[:, None] @ about.T
        extra = np.zeros((vn, 4), int)
        return dict(pos=v['pos'] * size @ about.T + [x, y, z], normal=normal, uv=v['uv'] / 65535. * [1, 1024 / SHEET[1]],
                    extra=extra, tris=self.tree_i[i0:i0 + n].reshape(-1, 3).astype(np.int64), open=v['open'] / 127.)

    def ground(self, name, paint, high):
        """A wonder's own paint, with how much of it covers the sea if it lies there, and its heights."""
        held = io.BytesIO()
        Image.fromarray((paint.clip(0, 1) * 255).round().astype(np.uint8)).save(held, 'WEBP', lossless=True, exact=True, method=4)
        self.files[f'{name}.webp'] = held.getvalue()
        if high is not None:
            self.heights(name, high)

    def heights(self, name, high):
        size = HIGH * HIGH * 2
        at = self.list['wonders'].index(name) * size
        rows = ((high / HEX + .5) / 2 * 65535).round().clip(0, 65535).astype('<u2').tobytes()
        assert len(rows) == size
        self.files['high.u16'] = self.files['high.u16'][:at] + rows + self.files['high.u16'][at + size:]

    def model(self, name, *levels):
        self.mesh[name] = []
        for level in levels:
            # Nothing reaches out of the hex.
            at = level['pos'].copy()
            at[:, :2] /= np.maximum(edge(at[:, 0], at[:, 1]) / .998, 1)[:, None]
            level = {**level, 'pos': at}
            v, i, *_ = corners(name, level)
            self.mesh[name].append((np.frombuffer(v, CORNER), i))

    def wooded(self, name, body, trees, high, ground, seed, clear):
        """A wonder with its trees, and the same corners again without those that stand closer to a road round its back."""
        grown = grove(self, trees, high, seed)
        whole = finish(joined([body, *grown]), ground)
        self.model(name, whole)
        kept = [np.full(len(t['tris']), ring(*at[:2]) > clear) for t, at in zip(grown, trees)]
        self.model(f'{name}-road', {**whole, 'tris': whole['tris'][np.concatenate([np.ones(len(body['tris']), bool), *kept])]})

    def save(self):
        v, i, models, starts = bytearray(), bytearray(), {}, {}
        for name in sorted(self.mesh):
            rows, finest = [], self.mesh[name][0][0]['pos']
            for corner, order in self.mesh[name]:
                # The same corners are kept once.
                own = corner.tobytes()
                if own not in starts:
                    starts[own] = len(v) // 24
                    v += own
                rows.append({'corners': [starts[own], len(corner)], 'indices': [len(i) // 2, len(order) // 2]})
                i += order
            models[name] = {'high': round(float(finest[:, 2].max()), 3), 'levels': rows,
                            'radius': round(float(np.hypot(*finest[:, :2].T).max()), 3)}
        held = io.BytesIO()
        self.paint.save(held, 'WEBP', lossless=True, method=4)
        self.files |= {'mesh.v': bytes(v), 'mesh.i': bytes(i), 'paint.webp': held.getvalue()}
        for file, data in self.files.items():
            (PACK / file).write_bytes(data)
        sums = {f: hashlib.sha256(d).hexdigest() for f, d in sorted(self.files.items())}
        self.list |= {'models': models, 'sha256': sums, 'paint': {'quality': None, 'size': list(SHEET)}}
        (PACK / 'manifest.json').write_text(json.dumps(self.list, sort_keys=True) + '\n')
        print({n: [r['indices'][1] // 3 for r in m['levels']] for n, m in models.items()}, len(v) + len(i), 'bytes of mesh')
