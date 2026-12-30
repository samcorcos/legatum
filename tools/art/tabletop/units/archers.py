"""Rebuild the Archer, the Composite Archer and the Barbarian Archer of the 3D map from the packs shipped before.

    python3 tools/art/tabletop/units/archers.py [--out DIR] [UNIT ...]     then, for packs in the repository:
    python3 tools/art/tabletop/roll.py UNIT ... && python3 tools/art/tabletop/idle.py UNIT ...

The arms, hands, string, arrows, sleeves and every pose but `idle` are new and drawn here, with archery.py. The Archer's body and tunic are
the plain Spearman's (LEVY), and his quiver is new: a man called up with his own bow, and no soldier's kit. The rest is
the old figure. Bodies are thinned to pay for the new parts (LIMIT).

Dress and kit, checked against: for the Composite Archer the plate signed by Epiktetos in the British Museum, 1837,0609.59, about 520-510 BC (a
patterned suit, a cap in the Persian fashion, a quiver); for the Barbarian Archer Polybius 6.22 (a wolf's skin worn over a plain helmet) and
for him and the Archer the Iceman's kit in Bolzano (a yew bow of one stave, a quiver of arrows).

It reads the old packs from Git at SOURCE, so it gives the same bytes every time (NumPy 1.26, Pillow 10.2). Needs nothing else.
Map units: x east, y south, z up. A figure faces +y; the player looks from -x.
"""
import argparse, copy, hashlib, heapq, io, json, subprocess, sys
from pathlib import Path
import numpy as np
from PIL import Image

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
from idle import PACKS, PARENT, BONES, about, at, joints, onto, turned  # noqa: E402
sys.path.insert(0, str(HERE))
from roll import vector  # noqa: E402
import archery  # noqa: E402
from archery import ARROW, B, circle, limb, loft, smooth  # noqa: E402

SOURCE = '7450f6e19'
LEVY = '01fca49ef'  # The plain Spearman, whose body and clothes the Archer wears.
CORNER = np.dtype([('p', '<f4', 3), ('n', 'i1', 4), ('uv', '<u2', 2), ('extra', 'u1', 4)])
UNITS = 'archer', 'composite-archer', 'barbarian-archer'
SHEET = np.array([1536, 1024])
FREE = 1280, 512  # The empty part of every sheet: 256 wide, 512 high.
LOOSE = 27  # The row of the strike in which the arrow leaves: the map launches its volley at .35.
ANKLE = 5.2
POINT = 1.75, .36  # An arrowhead's length and half its width.
INSIDE, GROWS = 1.2, 2.2  # How far an arrow's tip stays in its case, and how much longer it gets in a row once out of it.
STONE = 2.8
X, Y, Z = np.eye(3)


# --- Packs ---------------------------------------------------------------------

def load(unit, source=SOURCE):
    def file(name):
        return subprocess.run(['git', 'show', f'{source}:assets/tabletop/unit-{unit}/{name}'], cwd=HERE, capture_output=True, check=True).stdout
    m = json.loads(file('manifest.json'))
    v, f = np.frombuffer(file('mesh.v'), CORNER), np.frombuffer(file('mesh.i'), '<u2')
    h = np.frombuffer(file('skin.v'), 'u1').reshape(-1, 8)
    levels = []
    for l in m['models'][unit]['levels']:
        (a, n), (b, c) = l['corners'], l['indices']
        levels.append(Mesh(v[a:a + n], f[b:b + c].reshape(-1, 3), h[a:a + n]))
    poses = np.frombuffer(file('poses.f32'), '<f4').reshape(-1, m['bones'], 3, 4).astype(float)
    return m, levels, poses, np.asarray(Image.open(io.BytesIO(file('paint.webp'))).convert('RGB'), float)


class Mesh:
    def __init__(self, v, f, h):
        self.p, self.n = v['p'].astype(float), unit(v['n'][:, :3].astype(float))
        self.open, self.uv, self.extra = v['n'][:, 3].copy(), v['uv'] / 65535, v['extra'].copy()
        self.f, self.h = f.astype(np.int64), h.copy()
        self.name()

    def name(self):
        """The main bone of each corner, and the joined part it belongs to with that part's bones."""
        self.bone = self.h[np.arange(len(self.h)), self.h[:, 4:].argmax(1)]
        spot = np.unique(self.p.round(3), axis=0, return_inverse=True)[1].ravel()
        label, f = np.arange(spot.max() + 1), spot[self.f]
        while True:
            low = label.copy()
            np.minimum.at(low, f, label[f].min(1, keepdims=True).repeat(3, 1))
            low = low[low]
            if (low == label).all():
                break
            label = low
        self.part = label[spot]
        self.bones = {i: frozenset(self.bone[self.part == i].tolist()) for i in np.unique(self.part)}

    def on(self, *bones, only=True):
        """The corners of parts that hang on nothing but these bones, or on any of them."""
        want = set(bones)
        good = [i for i, b in self.bones.items() if (b <= want if only else b & want)]
        return np.isin(self.part, good)

    def share(self, *bones):
        return (self.h[:, 4:] * np.isin(self.h[:, :4], bones)).sum(1) / 255

    def drop(self, gone):
        keep = ~gone[self.f].any(1)
        used = np.unique(self.f[keep])
        to = np.full(len(self.p), -1)
        to[used] = np.arange(len(used))
        self.f = to[self.f[keep]]
        for k in ('p', 'n', 'open', 'uv', 'extra', 'h', 'bone', 'part'):
            setattr(self, k, getattr(self, k)[used])

    def add(self, p, uv, f, h, shade=120):
        n = np.zeros(p.shape)
        # One direction for corners at one place, so that a seam doesn't show. The space is left-handed.
        spot = np.unique(p.round(4), axis=0, return_inverse=True)[1].ravel()
        for t in f:
            a, b, c = p[t]
            n[spot[t]] -= np.cross(b - a, c - a)
        self.f = np.r_[self.f, f + len(self.p)]
        self.p, self.n, self.uv = np.r_[self.p, p], np.r_[self.n, unit(n[spot])], np.r_[self.uv, uv]
        self.open = np.r_[self.open, np.broadcast_to(np.asarray(shade, 'i1'), len(p))]
        self.extra = np.r_[self.extra, np.tile(np.array([0, 20, 0, 0], 'u1'), (len(p), 1))]
        self.h = np.r_[self.h, h.astype('u1')]
        self.name()

    def bytes(self):
        v = np.zeros(len(self.p), CORNER)
        v['p'], v['uv'], v['extra'] = self.p, (self.uv * 65535).round(), self.extra
        v['n'] = np.c_[(self.n * 127).round(), self.open]
        return v.tobytes(), self.f.astype('<u2').tobytes(), self.h.tobytes()


def unit(v):
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-9)


# --- Movement ------------------------------------------------------------------

def limbs(out, like, J, old):
    """Arms and legs that reach from the trunk to the hands and feet, each bone turned as little as can be from `like`."""
    for top, low, end in (('upperarm', 'lowerarm', 'hand'), ('thigh', 'calf', 'foot')):
        for s in 'lr':
            a, b, c = (f'{n}_{s}' for n in (top, low, end))
            ia, ib, ic = map(BONES.index, (a, b, c))
            start, goal = at(out[BONES.index(PARENT[a])], J[a]), at(out[ic], J[c])
            upper, lower, far = np.linalg.norm(J[b] - J[a]), np.linalg.norm(J[c] - J[b]), np.linalg.norm(goal - start)
            if far > (upper + lower) * 1.0005:
                raise ValueError(f'{c} is out of reach by {far - upper - lower:.3f}')
            far = min(far, upper + lower)
            along = unit(goal - start)
            x = (upper ** 2 - lower ** 2 + far ** 2) / (2 * far)
            was = [at(like[i], old[n]) for i, n in ((ia, a), (ib, b), (ic, c))]
            side = was[1] - was[0]
            side -= along * (along @ side)
            knee = start + along * x + unit(side) * np.sqrt(max(upper ** 2 - x ** 2, 0))
            for i, n, m, p, q in ((ia, a, b, start, knee), (ib, b, c, knee, goal)):
                r = like[i, :, :3]
                out[i] = about(onto(r @ (J[m] - J[n]), q - p) @ r, J[n], p)


def taller(poses, clips, J, high):
    """The same movement on legs that are `high` longer: the feet stay where they were, and the body rides higher."""
    hip = (J['thigh_l'][2] + J['thigh_r'][2]) / 2
    longer = {n: grown(p, hip, high) for n, p in J.items()}
    legs = [BONES.index(f'{b}_{s}') for b in ('thigh', 'calf', 'foot') for s in 'lr']
    body = [k for k in range(1, poses.shape[1]) if k not in legs]
    reach = {s: sum(np.linalg.norm(longer[f'{b}_{s}'] - longer[f'{a}_{s}']) for a, b in (('thigh', 'calf'), ('calf', 'foot'))) for s in 'lr'}
    out = poses.copy()
    for clip in clips:
        rows = range(clips[clip]['first'], clips[clip]['first'] + clips[clip]['count'])
        lift = []
        for r in rows:
            most = high
            for s in 'lr':
                d = at(poses[r, 1], J[f'thigh_{s}']) - at(poses[r, BONES.index(f'foot_{s}')], longer[f'foot_{s}'])
                most = min(most, np.sqrt((reach[s] * .997) ** 2 - d[0] ** 2 - d[1] ** 2) - d[2])
            lift.append(most)
        lift, n = np.array(lift), len(lift)
        near = lambda k: np.array([lift[[(i + j) % n if clips[clip].get('loop') else np.clip(i + j, 0, n - 1) for j in range(-k, k + 1)]] for i in range(n)])  # noqa: E731
        lift = near(3).min(1)
        lift = near(3).mean(1)
        for r, l in zip(rows, lift):
            out[r, body, :, 3] += l * Z - poses[r, body][:, :, 2] * high
            limbs(out[r], poses[r], longer, J)
    return out, longer


def grown(p, hip, high):
    """Where a point goes on longer legs."""
    p = np.array(p, float)
    p[..., 2] += np.clip((p[..., 2] - ANKLE) / (hip - ANKLE), 0, 1) * high
    return p


# --- Shape ---------------------------------------------------------------------

def stand_taller(mesh, hip, high):
    body = (mesh.bone > 0) & (mesh.bone < 19)
    mesh.p[body] = grown(mesh.p[body], hip, high)
    mesh.p[mesh.bone >= 19] += high * Z


def slimmer(mesh, J, across):
    """Draw in the trunk and what is worn on it, not the arms."""
    axis = J['spine_02'][:2]
    s = mesh.share(1, 2, 3, 4)[:, None] * (1 - across)
    # The shoulders keep their width.
    s = s * np.clip((J['upperarm_l'][2] - mesh.p[:, 2:]) / 6, 0, 1)
    mesh.p[:, :2] -= (mesh.p[:, :2] - axis) * s


def look(mesh, J, aside, up):
    """Turn the head to the player and lift the chin, in degrees."""
    r = turned(np.radians(aside) * Z) @ turned(np.radians(up) * np.array([1., 0, 0]))
    share = (mesh.share(6) + .45 * mesh.share(5))[:, None]
    p = (mesh.p - J['neck_01']) @ r.T + J['neck_01']
    mesh.p += (p - mesh.p) * share
    mesh.n = unit(mesh.n + (mesh.n @ r.T - mesh.n) * share)


def tube(line, wide, side, sides, box, bones, flat=1.):
    """A closed tube along a line. `wide` is its half width and `flat` its depth to that; `box` its place on the sheet."""
    n = len(line)
    ahead = unit(np.gradient(line, axis=0))
    across = unit(side - ahead * (ahead @ side)[:, None])
    third = np.cross(ahead, across)
    a = np.linspace(0, 2 * np.pi, sides + 1)
    p = (line[:, None] + wide[:, None, None] * (np.cos(a)[None, :, None] * across[:, None] + flat * np.sin(a)[None, :, None] * third[:, None])).reshape(-1, 3)
    x, y, w, h = box
    far = np.r_[0, np.linalg.norm(np.diff(line, axis=0), axis=1).cumsum()]
    uv = np.stack(np.meshgrid(x + 2 + (w - 4) * a / a[-1], y + 2 + (h - 4) * far / far[-1]), -1).reshape(-1, 2) / SHEET
    q = np.arange(n * (sides + 1)).reshape(n, -1)
    f = np.r_[np.c_[q[:-1, :-1].ravel(), q[:-1, 1:].ravel(), q[1:, 1:].ravel()], np.c_[q[:-1, :-1].ravel(), q[1:, 1:].ravel(), q[1:, :-1].ravel()]]
    h = np.repeat(bones, sides + 1, 0)
    return p, uv, outward(p, f, np.repeat(line, sides + 1, 0)), h


def outward(p, f, middle):
    """Wind each triangle so that it is seen from outside, in this left-handed space."""
    a, b, c = (p[f[:, k]] for k in range(3))
    wrong = (np.cross(b - a, c - a) * (p[f] - middle[f]).sum(1)).sum(1) > 0
    f = f.copy()
    f[wrong] = f[wrong][:, [0, 2, 1]]
    return f


def bow(mesh, shape, level, grip, up, high, back):
    """A new bow in the place of the old one. Gives the middle of its grip, its tips and where its limbs bend."""
    mesh.drop(np.isin(mesh.bone, (19, 20, 21)))
    up, ahead = up
    # The tips as far back at full draw as a braced bow of this length needs, so that its string stands clear of the hand.
    top, low = (grip + s * high * up - back * ahead for s in (1, -1))
    lines, share = [], []
    n = (10, 7, 5)[level]
    for end in (low, top):
        t = np.linspace(0, 1, n + 1)
        rise, back = (end - grip) @ up, (end - grip) @ ahead
        d, r, t = shape(t)
        lines.append(grip + rise * r[:, None] * up + (back * d)[:, None] * ahead)
        share.append(t)
    line = np.r_[lines[0][::-1], lines[1][1:]]
    t = np.r_[-share[0][::-1], share[1][1:]]
    # It hangs on the hand in the middle and bends beyond, over half of each limb.
    s = np.clip((np.abs(t) - .14) / .42, 0, 1)
    s = s * s * (3 - 2 * s)
    h = np.zeros((len(t), 8), int)
    h[:, 0], h[:, 1] = 19, np.where(t < 0, 21, 20)
    h[:, 5] = (255 * s).round()
    h[:, 4] = 255 - h[:, 5]
    wide = shape.wide * (1, 1, .84)[level] * (1 - (1 - shape.tip) * np.abs(t) ** 1.5)  # Three sides look wider than four.
    side = unit(np.cross(up, ahead))
    mesh.add(*tube(line, wide, side, (6, 4, 3)[level], (*FREE, 32, 512), h, shape.flat))
    hinge = [np.array([np.interp(v, t, line[:, i]) for i in range(3)]) for v in (.3, -.3)]
    return grip, (top, low), hinge


def held(mesh, move):
    """Where the old bow's grip goes, and which way is up along the string and ahead. The near copy's serve all three."""
    top, low = (mesh.p[mesh.bone == b] for b in (22, 23))
    top, low = top[top[:, 2].argmax()], low[low[:, 2].argmin()]
    grip = mesh.p[mesh.bone == 19]
    grip = (grip.min(0) + grip.max(0)) / 2
    up = unit(top - low)
    ahead = grip - top
    return grip + move, (up, unit(ahead - up * (ahead @ up)))


class Selfbow:
    """A simple curve, bent most near the tips."""
    def __init__(self, wide, tip, bend, flat=1.):
        self.wide, self.tip, self.bend, self.flat = wide, tip, bend, flat

    def __call__(self, t):
        return t ** self.bend, t, t


class Recurve(Selfbow):
    """Limbs that swell forward out of the grip, sweep back, and end in ears that turn forward again."""
    def __call__(self, t):
        x = np.array([0, .12, .28, .45, .62, .78, .9, 1., 1.09])
        d = np.array([0, -.06, -.05, .12, .44, .80, .98, 1., .84])
        r = np.array([0, .16, .36, .55, .71, .84, .92, 1., 1.12])
        t = t * x[-1]
        k = np.linspace(0, x[-1], 200)
        soft = lambda v: np.convolve(np.pad(np.interp(k, x, v), 12, mode='reflect', reflect_type='odd'), np.ones(25) / 25, 'valid')  # noqa: E731
        return np.interp(t, k, soft(d)), np.interp(t, k, soft(r)), t / x[-1]


# --- Paint ---------------------------------------------------------------------

class Paint:
    """The sheet, and for each of its points the place, direction and part it lies on."""
    def __init__(self, sheet, levels):
        self.c, self.size = sheet.copy(), sheet.shape[:2]
        self.level, self.p, self.n = np.full(self.size, -1), np.zeros((*self.size, 3)), np.zeros((*self.size, 3))
        self.tri = np.zeros(self.size, int)
        self.meshes = levels
        for l, m in enumerate(levels):
            uv = m.uv * SHEET - .5
            for t, (a, b, c) in enumerate(uv[m.f]):
                if m.bone[m.f[t, 0]] == 0:
                    continue
                lo, hi = np.floor(np.minimum(np.minimum(a, b), c)).astype(int), np.ceil(np.maximum(np.maximum(a, b), c)).astype(int)
                area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
                if abs(area) < 1e-6:
                    continue
                y, x = np.mgrid[lo[1]:hi[1] + 1, lo[0]:hi[0] + 1]
                u = ((x - a[0]) * (c[1] - a[1]) - (y - a[1]) * (c[0] - a[0])) / area
                w = ((b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0])) / area
                ok = (u > -.02) & (w > -.02) & (u + w < 1.02) & (x >= 0) & (y >= 0) & (x < SHEET[0]) & (y < SHEET[1])
                y, x, u, w = y[ok], x[ok], u[ok][:, None], w[ok][:, None]
                i, j, k = m.f[t]
                self.level[y, x], self.tri[y, x] = l, t
                self.p[y, x] = m.p[i] * (1 - u - w) + m.p[j] * u + m.p[k] * w
                self.n[y, x] = m.n[i] * (1 - u - w) + m.n[j] * u + m.n[k] * w
        self.used = self.level >= 0
        self.first = self.c.copy()

    def where(self, choose):
        """The points on the corners that `choose(mesh)` picks."""
        out = np.zeros(self.size, bool)
        for l, m in enumerate(self.meshes):
            here = self.level == l
            out[here] = choose(m)[m.f[self.tri[here], 0]]
        return out

    def finish(self):
        """Carry the new colours a few points past the edge of each patch, over the old ones, as the old ones were."""
        change, known = self.c - self.first, self.used.copy()
        for _ in range(4):
            total, count = np.zeros(change.shape), np.zeros(known.shape)
            for dy, dx in ((0, 1), (0, -1), (1, 0), (-1, 0)):
                k = np.roll(known, (dy, dx), (0, 1))
                total += np.roll(change, (dy, dx), (0, 1)) * k[..., None]
                count += k
            new = ~known & (count > 0)
            change[new] = total[new] / count[new][:, None]
            known |= new
        self.c = np.where(self.used[..., None], self.c, self.first + change * known[..., None])
        return Image.fromarray(np.clip(self.c.round(), 0, 255).astype('u1'))


def grain(p, scale, seed=0):
    """Smooth noise about 0 in space, from a few waves."""
    rng = np.random.RandomState(seed)
    k = unit(rng.normal(size=(9, 3))) * rng.uniform(.6, 1.7, (9, 1)) / scale
    return np.sin(p @ k.T * 2 * np.pi + rng.uniform(0, 6.28, 9)).sum(-1) / 4


def light(rgb):
    return rgb @ np.array([.3, .59, .11])


def strips(name):
    """The bow's patch."""
    w, h = 256, 512
    y, x = np.mgrid[:h, :w].astype(float)
    t = np.abs(y / h - .5) * 2
    out = np.zeros((h, w, 3)) + [128, 118, 100]
    streak = np.sin(y * .9 + 5 * np.sin(x * .4)) * .04 + np.sin(y * .23 + x) * .05
    if name == 'composite-archer':
        # Horn on one face and sinew on the other, bound in red at the joints.
        c = np.where((np.sin(x / 32 * 2 * np.pi + .6) > .1)[..., None], [228, 178, 84], [84, 46, 30])
        c = np.where((t > .84)[..., None], [70, 38, 28], c)
        for m, w2 in ((.2, .035), (.55, .02), (.84, .025)):
            c = np.where((np.abs(t - m) < w2)[..., None], [186, 40, 28], c)
        c = np.where((t < .165)[..., None], [104, 54, 34], c)
        c = np.where((t > .965)[..., None], [240, 222, 180], c)
    else:
        wood, bind = ([112, 56, 30], [226, 204, 160]) if name == 'archer' else ([104, 62, 34], [206, 178, 132])
        c = np.where((t < .15)[..., None], np.array(bind) * (.86 + .14 * np.sign(np.sin(y * 1.1)))[..., None], wood)
        c = np.where((np.abs(t - .19) < .02)[..., None], [58, 32, 20], c)
        if name == 'barbarian-archer':
            c = np.where((np.abs(t - .62) < .03)[..., None], bind, c)
        c = np.where((t > .965)[..., None], [236, 220, 184], c)
    out[:, :32] = (c * (1 + streak)[..., None])[:, :32]
    return np.clip(out, 0, 255)


# --- Arms, hands and shot --------------------------------------------------------

PATCH = {  # Places on the sheet that all three copies share, beside the bow's: once round an arm across, shoulder to hand down.
    'arm': (1448, 512, 88, 176), 'finger': (1448, 690, 42, 72), 'palm': (1492, 690, 44, 72), 'sleeve': (1312, 770, 134, 130),
    'guard': (1312, 902, 100, 60), 'trim': (1414, 902, 32, 60), 'feather': (1448, 764, 42, 60), 'shaft': (1492, 764, 44, 60),
    'wrap': (1448, 826, 88, 60), 'point': (1312, 964, 60, 58), 'brass': (1374, 964, 60, 28), 'dark': (1374, 994, 60, 28)}
U, F, CHEST = B['upperarm_l'], B['lowerarm_l'], B['spine_03']  # The right arm's are 6 more.


def put(mesh, centres, ones, twos, rings, holds, patch, **more):
    p, uv, f, h, shade = loft(centres, ones, twos, rings, holds, PATCH[patch], SHEET, **more)
    mesh.add(p, uv, f, h, shade)


def follow(rows, side):
    """The rows of an arm for its own side: u, f, c and w stand for the upper arm, the forearm, the chest and the hand."""
    own = {'u': U, 'f': F, 'c': CHEST, 'w': B['hand_l']}
    bone = lambda c: own[c] + (6 if side == 'r' and c != 'c' else 0)  # noqa: E731
    out = []
    for kind, s, wide, deep, hold in rows:
        out.append((kind, s, wide, deep, [(bone(hold[i]), int(hold[i + 1:i + 4]) / 100) for i in range(0, len(hold), 4)]))
    return out


ARM = [('u', .06, 1.22, 1.30, 'u100'), ('u', .36, 1.24, 1.36, 'u100'), ('u', .62, 1.08, 1.22, 'u100'), ('u', .85, .94, 1.0, 'u090f010'),
       ('e', .98, .62, .98, 'u050f050'), ('f', .13, 1.02, 1.0, 'f090u010'), ('f', .30, 1.12, 1.08, 'f100'), ('f', .52, 1.0, .96, 'f100'),
       ('f', .74, .78, .74, 'f100'), ('f', .92, .62, .56, 'f080w020'), ('f', 1.03, .60, .50, 'w100')]


def arm(mesh, J, side, level, rows=ARM, patch='arm', sides=(10, 7, 5), pick=((), (1, 5), (1, 3, 5, 7, 9)), ripple=None, shade=118, ends=(True, True)):
    stay = [i for i in range(len(rows)) if i not in pick[level]]
    rows, shade = [rows[i] for i in stay], np.broadcast_to(shade, len(rows))[stay]
    c, a, b, h = limb(*(J[f'{n}_{side}'] for n in ('upperarm', 'lowerarm', 'hand')), None, None, follow(rows, side))
    k = sides[level]
    ring = np.tile(circle(k), (len(c), 1, 1))
    if ripple is not None:
        ring *= ripple(np.arange(len(c)) / (len(c) - 1), np.arange(k) / k)[..., None]
    put(mesh, c, a, b, ring, h, patch, shade=shade, ends=ends)


def hands(mesh, man, level):
    for side, make, place in (('l', archery.bow_hand, man.palm), ('r', archery.string_hand, man.nock)):
        frame = np.stack([-man.axis * np.sign(-man.axis @ X), man.ahead, man.up])
        bone = B[f'hand_{side}']
        for c, a, b, rings, patch in make(level):
            put(mesh, place + c @ frame, a @ frame, b @ frame, rings, [[(bone, 1.)]] * len(c), patch, shade=104)


def gear(mesh, man, level, head=POINT):
    """The string in two halves, and the arrow: a shaft, three feathers and a leaf-shaped head."""
    k = (4, 3, 3)[level]
    for bone, tip in ((archery.UPPER, man.tips[0]), (archery.LOWER, man.tips[1])):
        way = unit(tip - man.nock)
        side = unit(np.cross(way, man.ahead))
        r = .085
        put(mesh, [man.nock, tip], [side * r] * 2, [np.cross(side, way) * r] * 2, np.tile(circle(k), (2, 1, 1)), [[(bone, 1.)]] * 2, 'trim', ends=(False, False))
    d = man.aim
    side = unit(np.cross(d, Z))
    top = np.cross(side, d) * -1
    long = np.linalg.norm(man.along - man.nock) + 1.6
    start = man.nock - d * .25
    hold = [[(ARROW, 1.)]]
    put(mesh, [start, start + d * long], [side * .12] * 2, [top * .12] * 2, np.tile(circle((5, 4, 3)[level]), (2, 1, 1)), hold * 2, 'shaft', ends=(True, False))
    long_head, wide = head
    c = start + d * np.array([[long - .1], [long + long_head * .32], [long + long_head]])
    w = np.array([.13, wide, .02])[:, None]
    put(mesh, c, side * w * .45, top * w, np.tile(circle(4), (3, 1, 1)), hold * 3, 'point', ends=(False, False))
    x, y, w, h = PATCH['feather']
    for a in np.radians((90, 210, 330)) if level < 2 else np.radians((90, 270)):
        out = np.cos(a) * side + np.sin(a) * top
        q = np.array([start + d * .45 + out * .1, start + d * .55 + out * .56, start + d * 2.3 + out * .50, start + d * 3.1 + out * .1])
        uv = np.array([[x + 2, y + h - 2], [x + w - 2, y + h - 4], [x + w - 3, y + 14], [x + 2, y + 2]]) / SHEET
        for flip in (1, -1):
            f = np.array([[0, 1, 2], [0, 2, 3]])[:, ::flip]
            mesh.add(q + flip * .015 * np.cross(d, out), uv, f, np.tile([ARROW, 0, 0, 0, 255, 0, 0, 0], (4, 1)), 112)


def bundle(mesh, name, level):
    """Arrows in the quiver, each with its own feathers, in place of the grey tangle. They go after its rim."""
    mouth, down, rim, wide, bone = SHEATH[name]
    up = -unit(np.array(down, float))
    mouth = np.array(mouth, float)
    far = (mesh.p - mouth) @ up
    off = np.linalg.norm(mesh.p - mouth - far[:, None] * up, axis=1)
    mesh.drop((mesh.bone == bone) & (far > rim) & (off < 2.6) & mesh.on(bone))
    mesh.name()
    side = unit(np.cross(up, X if abs(up[0]) < .5 else Y))
    other = np.cross(up, side)
    hold = [[(bone, 1.)]] * 2
    c = np.array([mouth + up * (rim - .5), mouth + up * (rim - .45)])
    put(mesh, c, [side * wide] * 2, [other * wide] * 2, np.tile(circle((8, 6, 5)[level]), (2, 1, 1)), hold, 'dark', shade=30, ends=(False, True))
    x, y, w, h = PATCH['feather']
    for i in range((6, 4, 3)[level]):
        a = 2.4 * i
        at_ = c[0] + (np.cos(a) * side + np.sin(a) * other) * wide * (.62 if i else .1)
        way = unit(up + .10 * (np.cos(a) * side + np.sin(a) * other))
        tall = 2.5 + .35 * np.sin(5. * i)
        put(mesh, [at_, at_ + way * tall], [side * .1] * 2, [other * .1] * 2, np.tile(circle(3), (2, 1, 1)), hold, 'shaft', ends=(False, True))
        for b in ((0, 2.1, 4.2), (0, 1.6), (0,))[level]:
            out = np.cos(a + b) * side + np.sin(a + b) * other
            q = np.array([at_ + way * (tall - 2.0), at_ + way * (tall - 1.8) + out * .5, at_ + way * (tall - .35) + out * .52, at_ + way * (tall - .2)])
            uv = np.array([[x + 2, y + 2], [x + w - 3, y + 14], [x + w - 2, y + h - 4], [x + 2, y + h - 2]]) / SHEET
            for flip in (1, -1):
                mesh.add(q + flip * .012 * np.cross(way, out), uv, np.array([[0, 1, 2], [0, 2, 3]])[:, ::flip], np.tile([bone, 0, 0, 0, 255, 0, 0, 0], (4, 1)), 100)


def slung(mesh):
    """Turn the Barbarian Archer's quiver to the front of his hip, where his right hand can reach it."""
    foot, old, new = np.array([2.92, 5.24, 16.69]), np.array([4.94, 4.86, 27.36]), np.array([1.6, 5.9, 27.0])
    up = unit(old - foot)
    far = (mesh.p - foot) @ up
    on = mesh.on(1) & (np.linalg.norm(mesh.p - foot - far[:, None] * up, axis=1) < 2.9) & (far > -1.5)
    # Whole pieces only.
    on = np.isin(mesh.part, [i for i in np.unique(mesh.part[on]) if on[mesh.part == i].all()])
    r = onto(up, unit(new - foot))
    mesh.p[on] = (mesh.p[on] - foot) @ r.T + foot
    mesh.n[on] = mesh.n[on] @ r.T


def drawn_in(mesh, less, on):
    """The corners `on` moved so far inward. Corners in one place stay together."""
    spot = np.unique(mesh.p.round(3), axis=0, return_inverse=True)[1].ravel()
    n = np.zeros((spot.max() + 1, 3))
    np.add.at(n, spot, mesh.n)
    mesh.p[on] -= less * unit(n[spot])[on]


def levy(old, man, looks):
    """The plain Spearman's body in the Archer's stance: each of his bones is laid along the Archer's, and his clothes follow. `old` is
    the Archer's own mesh, for the way his feet point. Gives three copies and their sheet."""
    _, levels, poses, sheet = load('foot', LEVY)
    a, b = joints(poses[1:110]), man.J
    level = lambda v: unit(v * [1, 1, 0])  # noqa: E731
    yaw = lambda u, v: np.arctan2(*(np.array([u[0] * v[1] - u[1] * v[0], u @ v])))  # noqa: E731
    hips, chest = (yaw(level(a[f'{n}_l'] - a[f'{n}_r']), level(b[f'{n}_l'] - b[f'{n}_r'])) for n in ('thigh', 'upperarm'))
    about_z = lambda t: turned(t * Z)  # noqa: E731
    m = {n: about(about_z(hips + (chest - hips) * t), a[n], b[n]) for n, t in (('pelvis', 0), ('spine_01', 1 / 3), ('spine_02', 2 / 3), ('spine_03', 1))}
    aside, up = np.radians(looks)
    head = about_z(aside) @ turned(up * X)
    m['Head'] = about(head, a['Head'], b['Head'])
    u, _, v = np.linalg.svd(m['spine_03'][:, :3] + head)
    m['neck_01'] = about(u @ v, a['neck_01'], b['neck_01'])
    square = lambda u, v: np.stack([unit(u), unit(np.cross(u, v)), np.cross(unit(u), unit(np.cross(u, v)))], 1)  # noqa: E731
    toes = lambda mesh, s, j: level(mesh.p[(mesh.bone == B[f'foot_{s}']) & (mesh.p[:, 2] < 4.5)].mean(0) - j[f'foot_{s}'])  # noqa: E731
    for s in 'lr':
        x, y, z = (f'{n}_{s}' for n in ('thigh', 'calf', 'foot'))
        for n, p, q, k, l in ((x, x, y, y, z), (y, y, z, x, y)):
            was, now = a[q] - a[p], b[q] - b[p]
            turn = square(now, b[l] - b[k]) @ square(was, a[l] - a[k]).T
            long = np.linalg.norm(now) / np.linalg.norm(was) - 1
            m[n] = about(turn @ (np.eye(3) + long * np.outer(unit(was), unit(was))), a[p], b[p])
        sole = np.diag([1, 1, (b[z][2] - STONE) / (a[z][2] - STONE)])
        m[z] = about(about_z(yaw(toes(levels[0], s, a), toes(old, s, b))) @ sole, a[z], b[z])
        x, y = f'upperarm_{s}', f'lowerarm_{s}'
        flat = m['spine_03'][:, :3]
        m[x] = about(onto(flat @ unit(a[y] - a[x]), unit(b[y] - b[x])) @ flat, a[x], b[x])
        m[y] = m[f'hand_{s}'] = m[x]
    pose = np.tile(np.eye(3, 4), (25, 1, 1))
    for n, v in m.items():
        pose[B[n]] = v
    for mesh in levels:
        mesh.drop(np.isin(mesh.part, [i for i, k in mesh.bones.items() if k & {7, 8, 9, 13, 14, 15, 19, 20} and 1 not in k]))  # Arms, spear and shield.
        mesh.name()
        t = np.einsum('nk,nkij->nij', mesh.h[:, 4:] / 255, pose[mesh.h[:, :4]])
        mesh.p = np.einsum('nij,nj->ni', t[:, :, :3], mesh.p) + t[:, :, 3]
        mesh.n = unit(np.einsum('nij,nj->ni', t[:, :, :3], mesh.n))
    for mesh, less in zip(levels[1:], (.24, .4)):  # The map casts a copy's shadow with the next one, which must not stand out through it.
        drawn_in(mesh, less, np.isin(mesh.part, [i for i, k in mesh.bones.items() if 1 in k]))  # His tunic.
    return levels, sheet


def quiver(mesh, level):
    """The Archer's plain leather quiver, on his right hip."""
    mouth, down, rim, wide, bone = SHEATH['archer']
    mouth, down = np.array(mouth, float), unit(np.array(down, float))
    side = unit(np.cross(down, X))
    other = np.cross(down, side)
    c = np.array([mouth + down * t for t in (0, .5, .9, 5., 9.2, 9.9)])
    w = np.array([1.42, 1.44, 1.32, 1.22, 1.0, .6])[:, None]
    pick = slice(None) if level < 2 else [0, 3, 5]
    k = (10, 7, 5)[level]
    c, w = c[pick], w[pick]
    put(mesh, c, side * w, other * w * .86, np.tile(circle(k), (len(c), 1, 1)), [[(bone, 1.)]] * len(c), 'sleeve', ends=(False, True))


# Where each quiver's mouth is, which way its arrows point, how far along its rim is from there, half its width, and its bone.
SHEATH = {'archer': ((1.2, -6.9, 25.4), (.22, .10, -.97), 0, 1.3, 1), 'composite-archer': ((-1.4, -9.2, 17.9), (-.29, .33, -.9), -1.6, .8, 1),
          'barbarian-archer': ((1.6, 5.9, 27.0), (.12, -.06, -.99), -1.8, 1.05, 1)}


def bare(mesh, level):
    """Take off the old arms with their sleeves, the string and the arrow."""
    arms = {B[f'{n}_{s}'] for n in ('upperarm', 'lowerarm', 'hand') for s in 'lr'}
    old = [i for i, b in mesh.bones.items() if b & arms and b <= arms | {CHEST} or b & {archery.UPPER, archery.LOWER, ARROW}]
    mesh.drop(np.isin(mesh.part, old))
    mesh.name()


def stance(name, J, places):
    """Where he holds the bow and draws the string to, and joints that suit new arms: a bow arm nearly straight behind the bow, and a
    drawing arm whose elbow lies behind the arrow."""
    grip, tips, hinges = places
    nock, high = STANCE[name]
    up = unit(tips[0] - tips[1])
    ahead = unit((grip - nock) - up * ((grip - nock) @ up))
    left = np.cross(up, ahead)
    left *= np.sign(left[0])
    palm = grip + up * (high - 1.26)
    along = grip + up * high + left * .64
    J = dict(J)
    frame = np.stack([left, ahead, up])
    J['hand_l'], J['hand_r'] = palm + archery.WRIST['l'] @ frame, nock + archery.WRIST['r'] @ frame
    for s, pole in (('l', (.55, 0, -.8)), ('r', (-.35, -1., .32))):
        a, c = J[f'upperarm_{s}'], J[f'hand_{s}']
        far = np.linalg.norm(c - a)
        one, two = 5.45, 4.95
        if far > (one + two) * .992:
            one, two = (v * far / (one + two) / .992 for v in (one, two))
        x = (one ** 2 - two ** 2 + far ** 2) / (2 * far)
        along_ = unit(c - a)
        side = np.array(pole) - along_ * (along_ @ pole)
        J[f'lowerarm_{s}'] = a + along_ * x + unit(side) * np.sqrt(one ** 2 - x ** 2)
    man = archery.Archer(J, grip, nock, tips, hinges, along)
    man.palm = palm
    return man


STANCE = {  # The nock at full draw, and how far over the middle of the grip the arrow passes.
    'archer': (np.array([-1.15, .75, 35.5]), .55), 'composite-archer': (np.array([-1.48, .55, 25.3]), .75), 'barbarian-archer': (np.array([-1.73, .05, 34.0]), .95)}


def shot(man, name):
    """The keys of a shot by share of the strike, with where the arrow points once it leaves the quiver."""
    mouth, down = QUIVER[name]
    down = unit(np.array(down, float))
    at_mouth = np.array(mouth) - man.nock
    a = man.aim
    kneel = name == 'composite-archer'
    hip = 0 if kneel else 1
    keys = [
        (0, dict(hips=(0, 0, 0), lean=(0, 0, 0), waist=(0, 0, 0), head=(0, 0, 0), grip=(0, 0, 0), bow=(0, 0, 0), slip=(0, 0, 0), hand=(0, 0, 0), turn=(0, 0, 0))),
        # He opens his chest: the string comes back by the shoulders, not by the hand.
        (.22, dict(hips=(0, -.35 * hip, -.12 * hip), lean=(1.5, 0, 0), waist=(2., 0, 7), head=(0, 0, 0), grip=(0, .1, .12), bow=(1, 0, 0), slip=(0, 0, 0), hand=(-.28, -.95, .10), turn=(1, 0, 0))),
        (.351, dict(hips=(0, -.40 * hip, -.12 * hip), lean=(1.5, 0, 0), waist=(2.4, 0, 9), head=(0, 0, 0), grip=(0, .12, .12), bow=(1, 0, 0), slip=(0, 0, 0), hand=(-.36, -1.1, .12), turn=(1, 0, 0))),
        # Loosed. The hand flies back along the jaw, and the bow tips forward in an easy grip.
        (.41, dict(hips=(0, -.1 * hip, 0), lean=(.6, 0, 0), waist=(1.5, 0, 15), head=(0, 0, 0), grip=(.05, .30, -.15), bow=(-3, 0, 0), slip=(-9, 0, 0), hand=(-1.0, -4.3, .7), turn=(12, 0, 24))),
        (.48, dict(hips=(0, .15 * hip, 0), lean=(0, 0, 0), waist=(1, 0, 14), head=(0, 0, 0), grip=(.1, .05, -.9), bow=(-7, 3, 0), slip=(-16, 0, 0), hand=(-1.5, -4.6, 1.0), turn=(20, 0, 32))),
    ]
    if name != 'barbarian-archer':  # From the case at his right hip.
        keys += [
            (.575, dict(hips=(0, 0, 0), lean=(0, 0, 0), waist=(3, -4, 12), head=(8, -6, 0), grip=(.2, -2.4, -3.0), bow=(-14, 14, 0), slip=(-4, 0, 0), hand=at_mouth + (-.7, -.5, 2.0), turn=(60, 0, 20))),
            (.62, dict(waist=(3, -5, 12), head=(9, -7, 0), hand=at_mouth - down * .2, turn=(-68, 0, 10))),
            (.69, dict(waist=(1, 0, 0), hand=at_mouth - down * 5.8 + (-3.6, 1.6, -.6), turn=(-14, 0, 4))),
            (.728, dict(hand=np.array([-6., -2., 24.4 if kneel else 31.5]) - man.nock))]
        turns, poles = [(.60, down), (.655, down), (.70, unit(down + (-.3, .9, .3))), (.755, unit(a + (-.1, 0, -.15)))], [(.36, None), (.44, (0, -.9, .6)), (.52, (-.15, -.2, 1)), (.57, (-.35, 0, 1)), (.65, (-.5, -.1, .9)), (.71, (-.5, -.6, .5)), (.78, (-.9, -.6, -.3)), (.9, None)]
        keys[-4][1]['turn'] = (-40, 0, 20)
    else:  # From the quiver at his left hip, across his body.
        keys += [
            (.54, dict(hand=np.array([-7.4, -1.2, 31.5]) - man.nock)),  # Clear of his fur.
            (.60, dict(hips=(0, .8, -.5), lean=(-7, 0, -8), waist=(-6, 0, -46), head=(4, -10, -4), grip=(2.6, -1.4, -4.0), bow=(-12, 4, 0), slip=(-4, 0, 0), hand=at_mouth + (.2, 1.4, .8), turn=(-62, 0, -24))),
            (.63, dict(waist=(-7, 0, -46), head=(4, -12, -4), hand=at_mouth - down * .1 + (.8, 1.6, 0), turn=(-70, 0, -24))),
            (.70, dict(waist=(-3, 0, -30), hand=at_mouth - down * 5.6 + (-4.6, 1.5, -.6), turn=(-38, 0, -8)))]
        turns, poles = [(.60, down), (.655, down), (.70, unit(down + (-.5, .6, .7))), (.755, unit(a + (-.1, 0, -.1)))], [(.41, None), (.56, (-1, -.1, -.1)), (.66, (-1, -.1, .1)), (.75, (-1, -.15, -.1)), (.83, (-1, -.2, -.1)), (.93, None)]
    # He turns his right shoulder in as he nocks, so that the upper arm passes in front of his chest and not through it.
    far = 0 if kneel else 1
    ready = dict(hips=(0, -.1 * hip, -.1 * hip), lean=(0, 0, 0), waist=(-1, 0, -13 - 25 * far), head=(2, 0, -3), grip=(-.2 - 1.8 * far, -2.6 - 1.6 * far, -2.4), bow=(-6, 9, 0), slip=(0, 0, 0))
    keys += [(.765, ready | dict(hand='string', turn=(-4, 6, 0))), (.80, ready | dict(waist=(-1, 0, -12 - 24 * far), hand='string', turn=(-4, 6, 0))),
             # The bow rises and he draws in one long pull, shoulders last.
             (.88, dict(hips=(0, 0, 0), waist=(0, 0, -7 - 9 * far), grip=(-.05 - .4 * far, -.7 - .3 * far, -.5), bow=(-1, 3, 0), turn=(0, 2, 0))),
             (1, dict(hips=(0, 0, 0), lean=(0, 0, 0), waist=(0, 0, 0), head=(0, 0, 0), grip=(0, 0, 0), bow=(0, 0, 0), slip=(0, 0, 0), hand=(0, 0, 0), turn=(0, 0, 0)))]
    for t, k in keys:
        if isinstance(k.get('hand'), str):
            left = about(turned(np.radians(k['bow'])), man.grip, man.grip + np.array(k['grip']))
            k['hand'] = man.straight(left) - man.nock
    return keys, turns, poles


QUIVER = {'archer': ((1.2, -6.9, 26.4), (.22, .10, -.97)), 'composite-archer': ((-1.1, -9.3, 18.4), (-.29, .33, -.9)), 'barbarian-archer': ((1.6, 5.9, 27.6), (.12, -.06, -.99))}


def pole(man, keys, t, side='r'):
    v = smooth([k for k, _ in keys], [man.pole[side] if p is None else unit(np.array(p, float)) for _, p in keys], t)
    return unit(v)


def strike(man, name, count):
    keys, turns, poles = shot(man, name)
    out = []
    for r in range(count):
        t = r / (count - 1)
        k = man.track(keys, t)
        k['pole_r'] = pole(man, poles, t)
        since, shake, arrow = r - LOOSE, 0., None
        nocked = .765
        k['held'] = 1.
        if 0 < since and t < nocked:
            k['held'] = max(0., 1 - since / 2.) ** 2
            shake = 1.1 * np.exp(-since / 4) * np.sin(since * 2.1) if since > 1 else 0.
            arrow = False if t < .60 else unit(smooth([x for x, _ in turns], [v for _, v in turns], t))
            k['out'] = float(np.clip((t - .735) / (nocked - .735), 0, 1))
        out.append(man.row(k, arrow, shake=shake))
    return drawn_out(man, name, np.array(out), next(r for r in range(count) if r > LOOSE + 1 and r / (count - 1) >= .60))


def drawn_out(man, name, rows, first):
    """An arrow longer than its case would come through the bottom. Until it has left the case only what shows is drawn, with its tip
    just inside the mouth; it has its full length again as it swings to the bow."""
    mouth, down = SHEATH[name][:2]
    mouth, down = np.array(mouth, float), unit(np.array(down, float))
    whole = np.linalg.norm(man.along - man.nock) + 1.35 + POINT[0]  # From the nock to the tip, as gear() makes it.
    for r in range(first, len(rows)):
        m, hips = rows[r][ARROW], rows[r][1]
        lip, way = at(hips, mouth), unit(hips[:, :3] @ down)
        nock, to = at(m, man.nock), unit(m[:, :3] @ man.aim)
        deep, along = (lip - nock) @ way, max(to @ way, 1e-6)
        aside = np.linalg.norm(nock + to * deep / along - lip)
        long = min(whole, deep / along + INSIDE) if r == first or (aside < 2.6 and long < whole) else min(whole, long + GROWS)
        m[:] = about(m[:, :3] @ (np.eye(3) + (long / whole - 1) * np.outer(man.aim, man.aim)), man.nock, nock)
    return rows


# How he carries the bow on the march, in degrees and map units: the grip's turn about z, how far the bow tips ahead and how much more it does
# with each swing of the arm, its lean to his left, and how late in the step the wrist follows; the palm from his left shoulder (out, ahead, up),
# its swing ahead, its lift at both ends and how much higher it is in front, as the elbow bends; and the elbow's side.
HANGS = (-6, -48, 5, -10, 0), (1.9, 2.3, -9.0), (1.7, .25, 0), (.5, -1, -.1)
# The Archer's stands in his fist ahead of him, turned out so the string clears his forearm. A bow that hangs at 45 degrees points down the player's line of sight, and shrinks to a stub.
CARRY = {
    'archer': ((-45, -5, 1.9, -11, 1.1), (.7, 11.2, -5.6), (.9, .7, .6), (.8, -1, .1)),
    # His quiver hangs on the bow side. Hold the grip farther forward to clear it.
    'barbarian-archer': ((-48, 1, 2, 7, 1), (-1, 11.6, -3.6), (.9, .6, .5), (.8, -1, .1)),
}


def walk(man, name, rows, J):
    """The legs and hips he had. His chest turns against his hips, the bow is in his left hand and his right arm swings."""
    out, n = [], len(rows)
    (yaw, pitch, more, cant, wrist), (aside, ahead, up), (swing, lift, bend), side = CARRY.get(name, HANGS)
    lead = np.array([at(r[B['foot_l']], J['foot_l'])[1] - at(r[B['foot_r']], J['foot_r'])[1] for r in rows])
    first = np.fft.rfft(lead)[1]
    for i, row in enumerate(rows):
        left_leg = np.cos(2 * np.pi * i / n + np.angle(first))  # 1 with his left foot ahead.
        late = np.cos(2 * np.pi * i / n + np.angle(first) - .35)
        m = {b: row[k].copy() for b, k in B.items() if k and k < 19}
        last = 'pelvis'
        for j, b in enumerate(archery.SPINE):
            m[b] = about(turned(np.radians(-7 * left_leg * (j + 1) / 3) * Z) @ row[B[b], :, :3], J[b], at(m[last], J[b]))
            last = b
        m['neck_01'] = about(turned(np.radians(-3 * left_leg) * Z) @ row[5, :, :3], J['neck_01'], at(m['spine_03'], J['neck_01']))
        m['Head'] = about(row[6, :, :3], J['Head'], at(m['neck_01'], J['Head']))
        chest = m['spine_03']
        way = chest[:, :3] @ turned(np.radians(90) * Z)  # Ahead of his chest is y, and his left is x.
        bow = turned(np.radians(yaw) * Z) @ turned(np.radians(pitch - more * np.cos(2 * np.pi * i / n + np.angle(first) - .35 - wrist)) * X) @ turned(np.radians(cant) * Y)
        hand = turned(np.radians(-6) * Z) @ turned(np.radians(-58 + 16 * late) * X) @ turned(np.radians(8) * Y)
        left, right = at(chest, J['upperarm_l']), at(chest, J['upperarm_r'])
        # From each shoulder to the palm: out, ahead and up.
        ours = np.eye(3) if name in CARRY else way  # A bow that stands keeps to the way he goes. With his chest it would swing into his thigh.
        palm = left + ours @ (aside, ahead - swing * late, up + lift * late ** 2 - bend * late) - man.palm
        grip = man.palm + palm + bow @ (man.grip - man.palm) - man.grip
        nock = right + way @ (-1.6, 3.3 + 2.8 * late, -10.6 + .9 * late ** 2) - man.nock
        k = dict(grip=grip, bow=np.degrees(vector(bow)), hand=nock, turn=np.degrees(vector(hand)), held=0., pole_l=ours @ side, pole_r=way @ (-.5, -1, -.1))
        out.append(man.row(k, False, trunk=m, legs=False))
    return np.array(out)


def fall(man, name, count):
    """Struck from in front: his chest is thrown back, his knees give way, and he goes down on his back and side, the bow beside him."""
    kneel = name == 'composite-archer'
    low = man.J['pelvis'][2] - 5.6
    zero = {k: v for k, v in archery.REST.items() if k not in ('held', 'out')}
    keys = [
        (0, dict(zero)),
        (.16, dict(hips=(.2, -1.2, -.4), lean=(5, 0, 2), waist=(16, 0, 12), head=(-12, 0, 6), grip=(.4, -1.5, .8), bow=(8, 10, -6), hand=(-1.2, -3.4, -1.0), turn=(10, 0, 20), foot_l=(0, 0, 0), step_l=(0, 0, 0))),
        (.40, dict(hips=(.8, -3.6, -low * .42), lean=(26, 0, 6), waist=(22, -6, 14), head=(20, 0, 8), grip=(4.2, -4.6, -1.0), bow=(28, 28, -28), hand=(-4.2, -5.0, -4.5), turn=(-10, 0, 40),
                   foot_l=(.2, .3, .5), step_l=(12, 0, 0), foot_r=(0, 0, .3), step_r=(-14, 0, 0))),
        (.72, dict(hips=(1.6, -5.2, -low), lean=(66, 0, 8), waist=(16, -10, 10), head=(78, 0, 12), grip=(9.6, -11.0, -23.5), bow=(70, 50, -66), hand=(-7.5, -14.5, -25), turn=(60, 0, 50),
                   foot_l=(.4, 1.2, 2.2), step_l=(38, 0, 0), foot_r=(-.6, 3.4, .2), step_r=(6, 0, -10))),
        (.84, dict(hips=(1.6, -5.4, -low + .35), lean=(71, 0, 8), waist=(12, -10, 8), head=(84, 0, 14), grip=(10.4, -11.2, -26.), bow=(78, 53, -76), hand=(-7.9, -15.0, -27.2), turn=(66, 0, 52),
                   foot_l=(.6, 1.6, 1.5), step_l=(42, 0, 4), foot_r=(-.8, 4.2, .1), step_r=(8, 0, -16))),
        (1, dict(hips=(1.6, -5.4, -low - .1), lean=(74, 0, 8), waist=(11, -10, 8), head=(88, 0, 16), grip=(10.8, -11.2, -27.), bow=(80, 54, -80), hand=(-8.0, -15.2, -28.0), turn=(70, 0, 54),
                 foot_l=(.7, 1.8, 1.0), step_l=(44, 0, 6), foot_r=(-.9, 4.5, 0), step_r=(8, 0, -20)))]
    if kneel:
        for _, k in keys:
            k['grip'] = np.array(k['grip'], float) * (1, 1, .55)
            k['hand'] = np.array(k['hand'], float) * (1, 1, .55)
            for f in ('foot_l', 'foot_r', 'step_l', 'step_r'):
                if f in k:
                    k[f] = np.array(k[f], float) * .5
    out = []
    for r in range(count):
        t = r / (count - 1)
        k = man.track(keys, t)
        k['held'] = float(np.clip(1 - r / 3, 0, 1)) ** 2
        k['pole_l'] = smooth((0, .4, 1), [man.pole['l'], (1, -.2, -.4), (1, .4, .2)], t)
        k['pole_r'] = smooth((0, .4, 1), [man.pole['r'], (-1, -.4, -.3), (-1, .2, .3)], t)
        for s, way in (('l', (-.35, .1, 1)), ('r', (-.6, .1, .8))):
            k[f'knee_{s}'] = smooth((0, .3, .7, 1), [man.knee[s], unit(man.knee[s] + unit(np.array(way))), way, way], t)
        out.append(man.row(k, None if r < 2 else False, shake=.8 * np.exp(-r / 5) * np.sin(r * 2.) if r > 3 else 0.))
    return np.array(out)


# --- The three ----------------------------------------------------------------

def build(name, out):
    m, levels, poses, sheet = load(name)
    clips = {k: dict(c) for k, c in m['clips'].items() if k != 'idle'}  # idle.py makes that one again.
    end = max(c['first'] + c['count'] for c in clips.values())
    poses = poses[:end]
    J = joints(poses[1:127])
    LOOKS[name](m, levels, J)
    high = TALLER[name]
    if high:
        hip = (J['thigh_l'][2] + J['thigh_r'][2]) / 2
        for mesh in levels:
            stand_taller(mesh, hip, high)
        poses, J = taller(poses, {k: clips[k] for k in ('march',)}, J, high)
    if name == 'barbarian-archer':
        for mesh in levels:
            slung(mesh)
    move, *shape = DRAWN[name]
    grip = held(levels[0], move)
    places = [bow(mesh, BOWS[name], l, *grip, *shape) for l, mesh in enumerate(levels)][0]
    man = stance(name, J, places)
    if name == 'archer':
        bows = levels
        levels, sheet = levy(levels[0], man, (24, 9))
        for mesh, new in zip(levels, bows):
            new.drop((new.bone < 19) | (new.bone > 21))
            mesh.add(new.p, new.uv, new.f, new.h, new.open)
    for l, mesh in enumerate(levels):
        bare(mesh, l)
    sheet[FREE[1]:, FREE[0]:] = strips(name)
    paint = Paint(sheet, levels)
    PAINTS[name](paint)
    near, middle = (copy.deepcopy(levels[k]) for k in (0, 1))
    for l, body in enumerate(levels):
        keep = FAR if l == 2 else len(body.f)
        while True:  # The new parts come first. The body is thinned by what is then over.
            mesh = copy.deepcopy(body)
            if l == 2:
                mesh = far_copy(body, middle, keep)
            elif keep < len(body.f):
                mesh = far(mesh, keep, lambda m: (m.bone == 0) | (m.bone >= 19) | (m.bone == 6), weight(mesh))
            gear(mesh, man, l)
            hands(mesh, man, l)
            SLEEVES[name](mesh, man.J, l)
            if name == 'archer':
                quiver(mesh, l)
            bundle(mesh, name, l)
            if name == 'barbarian-archer' and l:
                wolf_ears(mesh, near)
            if len(mesh.f) <= LIMIT[l]:
                break
            keep -= len(mesh.f) - LIMIT[l]
        levels[l] = mesh
    picture = np.asarray(paint.finish()).copy()
    for key, colours in patches(name).items():
        x, y, w, h = PATCH[key]
        picture[y:y + h, x:x + w] = np.clip(colours, 0, 255).round()
    for clip, make in (('strike', strike), ('fall', fall)):
        c = clips[clip]
        poses[c['first']:][:c['count']] = make(man, name, c['count'])
    c = clips['march']
    poses[c['first']:][:c['count']] = walk(man, name, poses[c['first']:][:c['count']], J)
    clips['strike']['hit'] = round(LOOSE / (clips['strike']['count'] - 1), 3)
    buffer = io.BytesIO()
    Image.fromarray(picture).save(buffer, 'WEBP', quality=m['paint']['quality'], method=6)
    listed, files, a, b = [], [b'', b'', b''], 0, 0
    for mesh in levels:
        listed.append({'corners': [a, len(mesh.p)], 'indices': [b, mesh.f.size]})
        a, b = a + len(mesh.p), b + mesh.f.size
        files = [x + y for x, y in zip(files, mesh.bytes())]
    files = dict(zip(('mesh.v', 'mesh.i', 'skin.v'), files)) | {'poses.f32': poses.astype('<f4').tobytes(), 'paint.webp': buffer.getvalue()}
    p = np.concatenate([x.p for x in levels])
    m |= {'clips': clips, 'poses': len(poses), 'sha256': {k: hashlib.sha256(d).hexdigest() for k, d in files.items()}}
    m['models'][name] = {'high': round(float(p[:, 2].max()), 3), 'radius': round(float(np.hypot(p[:, 0], p[:, 1]).max()), 3), 'levels': listed}
    out.mkdir(parents=True, exist_ok=True)
    for k, d in files.items():
        (out / k).write_bytes(d)
    (out / 'manifest.json').write_text(json.dumps(m, sort_keys=True) + '\n')
    print(name, [len(x.f) for x in levels], 'triangles', [len(x.p) for x in levels], 'corners', sum(map(len, files.values())), 'bytes')


LIMIT = 6900, 2400, 900
TALLER = {'archer': 3., 'composite-archer': 0, 'barbarian-archer': 2.6}
BOWS = {'archer': Selfbow(.46, .5, 1.28), 'composite-archer': Recurve(.68, .6, 1.7, .8), 'barbarian-archer': Selfbow(.52, .5, 1.28)}
# How far from its old place he holds the bow, clear of his chest so that the string is, and how far its tips are over and behind the grip at full draw.
DRAWN = {'archer': ((-1.25, .5, 0), 12.6, 8.2), 'composite-archer': ((-.5, 0, 0), 10.6, 8.1), 'barbarian-archer': ((-1.75, .3, 0), 12.2, 8.3)}


def archer(m, levels, J):
    pass  # He wears another's body: see levy().


def composite(m, levels, J):
    for l, mesh in enumerate(levels):
        look(mesh, J, 24, 8)


EARS = np.array([[4.7, -2.0, 42.7], [1.6, -4.45, 42.6]])  # The tips of the wolf's.


def wolf_ears(mesh, near):
    """The ears of the near copy as two small spires, for the copies too coarse to keep them. Each face is one colour of the near ear."""
    ahead = unit(np.array([-.56, 1.24, 0]) - EARS.mean(0) * [1, 1, 0])
    aside = np.cross(Z, ahead)
    t = near.p[near.f]
    n = near.n[near.f].mean(1) @ ahead
    for tip in EARS:
        close = np.linalg.norm(t - tip, axis=2).max(1) < 2.2
        foot = tip - 2.1 * Z + .35 * (EARS.mean(0) - tip) * [1, 1, 0]
        ring = np.array([foot + ahead * .75 + aside * .15, foot + aside * 1.05, foot - ahead * .75, foot - aside * 1.05])
        for i in range(4):
            q = np.array([ring[i], ring[(i + 1) % 4], tip + .15 * Z])
            out = q.mean(0) - foot
            f = np.array([[0, 1, 2]]) if np.cross(q[1] - q[0], q[2] - q[0]) @ out < 0 else np.array([[0, 2, 1]])
            like = np.where(close, n * np.sign(out @ ahead), -9).argmax()
            mesh.add(q, np.tile(near.uv[near.f[like]].mean(0), (3, 1)), f, np.tile([6, 0, 0, 0, 255, 0, 0, 0], (3, 1)), 110)


def barbarian(m, levels, J):
    for l, mesh in enumerate(levels):
        slimmer(mesh, J, .9)
        look(mesh, J, 26, 12)
        # One direction at each place of the wolf's head, so that no seam of the sheet shows as an edge.
        on = mesh.on(5, 6) & (np.array([mesh.p[mesh.part == i][:, 2].max() for i in mesh.part]) > 38)
        _, spot = np.unique(mesh.p[on].round(3), axis=0, return_inverse=True)
        total = np.zeros((spot.max() + 1, 3))
        np.add.at(total, spot.ravel(), mesh.n[on])
        mesh.n[on] = unit(total[spot.ravel()])


def folds(deep, count, seed):
    """How the edge of a sleeve waves, more toward its hem."""
    rng = np.random.RandomState(seed)
    late = rng.uniform(0, 6.28, 3)
    return lambda s, a: 1 + deep * s[:, None] * (np.sin(a[None] * 2 * np.pi * count + late[0] + s[:, None]) + .5 * np.sin(a[None] * 2 * np.pi * (count + 1) + late[1]))


def archer_arms(mesh, J, level):
    for s in 'lr':
        arm(mesh, J, s, level, pick=((), (1, 5), (0, 3, 5, 7, 9)))
        guard(mesh, J, s, level)


def guard(mesh, J, side, level):
    rows = [('f', .30, 1.0, 1.0, 'f100'), ('f', .29, 1.26, 1.22, 'f100'), ('f', .56, 1.14, 1.10, 'f100'), ('f', .86, .82, .77, 'f100'), ('f', .87, .6, .5, 'f100')]
    arm(mesh, J, side, level, rows, 'guard', (10, 7, 5), ((), (), (0, 2, 4)), None, 116, (False, False))


def composite_arms(mesh, J, level):
    for s in 'lr':
        arm(mesh, J, s, level, ARM[6:], pick=((), (1,), (1, 3)))
        rows = [('u', -.18, 1.2, 1.2, 'c100'), ('u', .02, 1.62, 1.62, 'c055u045'), ('u', .30, 1.62, 1.72, 'u100'), ('u', .60, 1.46, 1.58, 'u100'), ('u', .84, 1.36, 1.44, 'u090f010'),
                ('e', 1.18, .95, 1.36, 'u050f050'), ('f', .14, 1.40, 1.42, 'f090u010'), ('f', .36, 1.42, 1.46, 'f100'), ('f', .60, 1.36, 1.42, 'f100'), ('f', .59, 1.1, 1.1, 'f100'), ('f', .42, .9, .9, 'f100')]
        arm(mesh, J, s, level, rows, 'sleeve', (12, 8, 5), ((), (2, 6, 10), (2, 4, 6, 7, 9, 10)), folds(.06, 3, 9 + ord(s)), [80] + [120] * 8 + [50, 20], (False, False))
    guard(mesh, J, 'l', level)


def barbarian_arms(mesh, J, level):
    for s in 'lr':
        arm(mesh, J, s, level, ARM[1:], pick=((), (0, 4), (2, 4, 6, 8)))
        rows = [('u', -.16, 1.15, 1.15, 'c100'), ('u', .02, 1.5, 1.5, 'c055u045'), ('u', .20, 1.56, 1.58, 'u100'), ('u', .38, 1.62, 1.66, 'u100'), ('u', .54, 1.74, 1.74, 'u100'), ('u', .50, 1.42, 1.42, 'u100')]
        rag = lambda s_, a: 1 + .16 * s_[:, None] * np.sin(a[None] * 2 * np.pi * 5 + 1)  # noqa: E731
        arm(mesh, J, s, level, rows, 'sleeve', (12, 8, 5), ((), (2,), (2, 3, 5)), rag, [80, 120, 122, 122, 122, 50], (False, False))
    guard(mesh, J, 'l', level)
    rows = [('f', .66, .7, .7, 'f100'), ('f', .67, 1.02, .98, 'f100'), ('f', .78, 1.0, .96, 'f100'), ('f', .92, .86, .80, 'f090w010'), ('f', .93, .55, .5, 'f090w010')]
    arm(mesh, J, 'r', level, rows, 'wrap', (8, 6, 5), ((), (), (0, 2, 4)), None, 116, (False, False))


def patches(name):
    """The paint of the new parts."""
    tone = np.array(SKIN[name], float)
    out = {}

    def grid(key):
        _, _, w, h = PATCH[key]
        v, u = np.mgrid[:h, :w].astype(float)
        return (u + .5) / w, (v + .5) / h, np.random.RandomState(sum(map(ord, key + name)))

    def soft(rng, u, v, a, b):
        k = rng.uniform(-1, 1, (7, 2)) * (a, b)
        late = rng.uniform(0, 6.28, 7)
        k[:, 0] = k[:, 0].round()  # So that it closes round the arm.
        return sum(np.sin(2 * np.pi * (k[i, 0] * u + k[i, 1] * v) + late[i]) for i in range(7)) / 3.5

    def bump(x, at_, wide):
        return np.exp(-((x - at_) / wide) ** 2)

    shade = lambda c, s: np.asarray(c, float) * (1 + np.asarray(s)[..., None])  # noqa: E731
    u, v, rng = grid('arm')
    ring = np.cos(2 * np.pi * u)  # 1 on the outside of the elbow, -1 in its crook.
    e = .50  # The elbow's place from shoulder to wrist.
    s = .05 * ring + .035 * soft(rng, u, v, 3, 3) + .07 * bump(v, .26, .10) * (ring < 0) * -ring - .10 * bump(v, .36, .04) * np.maximum(np.sin(2 * np.pi * u), 0) ** 2
    s += -.20 * bump(v, e, .018) * np.maximum(-ring, 0) ** 2 - .10 * bump(v, e, .03) * np.maximum(ring, 0) ** 6 + .08 * bump(v, .62, .07) * np.abs(np.sin(2 * np.pi * u))
    s += -.06 * bump(np.abs(np.sin(2 * np.pi * u)), .55, .10) * bump(v, .62, .14)
    c = shade(tone, s)
    red = bump(v, e, .05) * np.maximum(ring, 0) ** 2
    out['arm'] = c * (1 - .25 * red[..., None]) + np.array([200, 118, 92]) * .25 * red[..., None]
    u, v, rng = grid('finger')
    s = -.34 * (1 - np.abs(np.sin(np.pi * u))) ** 1.5 * 0 + .06 * np.cos(2 * np.pi * u) - .42 * np.maximum(np.abs(np.sin(2 * np.pi * u)), 0) ** 6
    for j in (.30, .62, .84):
        s += -.16 * bump(v, j, .022) - .05 * bump(v, j, .06)
    c = shade(tone * (1.02, .97, .95), s)
    out['finger'] = c * (1 - .15 * v[..., None]) + np.array([214, 130, 108]) * .15 * v[..., None]
    u, v, rng = grid('palm')
    knuckle = np.abs(np.sin(2 * np.pi * u * 2))
    s = .05 * soft(rng, u, v, 2, 2) - .20 * (1 - knuckle) * np.clip(v * 2 - .9, 0, 1) - .12 * bump(v, 1, .10) + .08 * bump(v, .80, .08) * knuckle
    out['palm'] = shade(tone * (1.02, .98, .96), s)
    u, v, rng = grid('sleeve')
    out['sleeve'] = SLEEVE_PAINT[name](u, v, lambda a, b: soft(rng, u, v, a, b), bump, shade)
    u, v, rng = grid('guard')
    leather = np.array([112, 72, 48.]) if name != 'composite-archer' else np.array([96, 56, 38.])
    c = shade(leather, .10 * soft(rng, u, v, 4, 3) + .10 * np.cos(2 * np.pi * u))
    lace = (bump(np.abs(u - .5), .09 * np.abs(((v * 5) % 1) * 2 - 1), .018) * (v > .14) * (v < .86))[..., None]
    c = c * (1 - lace) + np.array([188, 150, 104]) * lace
    edge = ((v < .10) | (v > .91))[..., None]
    c = np.where(edge, c * .66, c)
    if name == 'composite-archer':
        stud = ((np.hypot(((u * 8) % 1 - .5), ((v * 4) % 1 - .5) * 1.5) < .24) & (np.abs(u - .5) > .16) & ~edge[..., 0])[..., None]
        c = np.where(stud, [214, 168, 84], c)
    out['guard'] = c
    u, v, rng = grid('trim')
    out['trim'] = shade((222, 206, 170), .06 * np.sin(v * 160))
    u, v, rng = grid('feather')
    s = .12 * np.sin((v * 26 + u * 9) * 2) - .15 * (1 - u)
    c = shade((232, 224, 206), s)
    out['feather'] = np.where((v < .42)[..., None], c, shade(FLETCH[name], s))
    u, v, rng = grid('shaft')
    c = shade((176, 124, 76), .06 * np.sin(u * 40) + .05 * np.cos(2 * np.pi * u))
    out['shaft'] = np.where(((v < .035) | (np.abs(v - .24) < .012))[..., None], [120, 34, 28], c)
    u, v, rng = grid('wrap')
    out['wrap'] = shade((158, 38, 34), .18 * np.sin((v * 5 + .5 * np.sin(2 * np.pi * u)) * 2 * np.pi) + .08 * soft(rng, u, v, 3, 3))
    u, v, rng = grid('point')
    out['point'] = shade((150, 154, 160) if name == 'barbarian-archer' else (168, 126, 74), .30 * np.cos(4 * np.pi * u) + .1 * (v > .3))
    u, v, rng = grid('brass')
    out['brass'] = shade((206, 156, 72), .22 * np.cos(4 * np.pi * u) - .25 * (np.abs(v * 5 % 1 - .5) > .44))
    u, v, rng = grid('dark')
    out['dark'] = shade((40, 28, 22), 0 * u)
    return out


def worn_leather(u, v, soft, bump, shade):
    """The Archer's quiver: one hide, stitched down the side, with a turned rim."""
    c = shade((124, 84, 56), .12 * soft(3, 2) + .10 * np.cos(2 * np.pi * u) - .25 * bump(v, .10, .02))
    seam = (np.abs(u - .5) < .012) & (np.sin(v * 150) > -.2)
    return np.where(seam[..., None], [70, 44, 30], c)


def coat_sleeve(u, v, soft, bump, shade):
    ridge = np.sin(2 * np.pi * (v * 6 + .35 * np.sin(2 * np.pi * u) + .3 * soft(1, 2)))
    near = bump(v, .46, .16) + .35
    c = shade((158, 42, 32), .16 * ridge * near + .06 * soft(3, 4) + .05 * np.cos(2 * np.pi * u))
    trim = (v > .745) & (v < .815)
    wave = np.abs((v - .78) / .035 - .45 * np.sin(2 * np.pi * u * 9)) < .30
    c = np.where(trim[..., None], [214, 160, 72], c)
    c = np.where((trim & wave)[..., None], [126, 30, 26], c)
    ram = (np.abs(v - .27) < .018)
    c = np.where(ram[..., None], [214, 160, 72], c)
    return np.where((v > .83)[..., None], [70, 22, 20], c)


def rough_sleeve(u, v, soft, bump, shade):
    ridge = np.sin(2 * np.pi * (u * 5 + .15 * np.sin(6 * v)) + 2 * soft(1, 1))
    weave = .03 * np.sin(u * 420) * np.sin(v * 330)
    return shade((170, 150, 118), .11 * ridge * np.clip(v * 2, .3, 1) + .07 * soft(4, 4) + weave - .22 * bump(v, .80, .05))


SKIN = {'archer': (208, 150, 114), 'composite-archer': (212, 156, 118), 'barbarian-archer': (202, 144, 106)}
FLETCH = {'archer': (150, 134, 112), 'composite-archer': (176, 52, 40), 'barbarian-archer': (96, 78, 62)}
SLEEVES = dict(zip(UNITS, (archer_arms, composite_arms, barbarian_arms)))
SLEEVE_PAINT = dict(zip(UNITS, (worn_leather, coat_sleeve, rough_sleeve)))


def toward(c, colour, share):
    return c + (np.array(colour, float) - c) * np.asarray(share)[..., None]


def lit_from_above(paint, amount):
    paint.c[paint.used] *= (1 + amount * paint.n[paint.used][:, 2:])


def skin(paint, tone, share=.45):
    """Less orange, a little lighter, on bare arms, legs and faces."""
    r, g, b = np.moveaxis(paint.c, -1, 0)
    bare = paint.where(lambda m: m.on(5, 6, 7, 8, 9, 13, 14, 15, 10, 11, 12, 16, 17, 18, 4))
    bare &= (r > 120) & (r > g * 1.22) & (g > b * 1.08) & (r < g * 1.9)
    c = paint.c[bare]
    paint.c[bare] = toward(c, tone, np.full(len(c), 1.)) * (light(c) / light(np.array(tone, float)))[:, None] * share + c * (1 - share)
    paint.c[bare] *= 1.1


def cloth(paint, on, folds, bright, dark, amount=1.):
    """Paint folds over cloth: `folds` gives -1 in a crease and 1 on a ridge for each place."""
    g = np.clip(folds(paint.p[on]) * amount, -1, 1)
    c = paint.c[on]
    paint.c[on] = np.where((g > 0)[:, None], toward(c, bright, np.maximum(g, 0) * .55), toward(c, dark, np.maximum(-g, 0) * .6))


def creases(stretch, scale, seed):
    def f(p):
        g = grain(p * np.array(stretch), scale, seed)
        return np.where(g < 0, -np.abs(g) ** .7, g * .9)
    return f


def paint_archer(paint):
    r, g, b = np.moveaxis(paint.c, -1, 0)
    tunic = paint.where(lambda m: m.on(1, 2, 3, 4, 7, 10, 13, 16)) & (light(paint.c) > 105) & (np.ptp(paint.c, axis=-1) < 75)
    # Coarse undyed wool: greyer and browner than bleached linen, uneven, with creases and a weave.
    paint.c[tunic] *= np.array([.92, .88, .82])
    paint.c[tunic] *= (1 + .05 * grain(paint.p, 4.5, 12) + .025 * np.sin(paint.p[..., 2] * 9) * np.sin((paint.p[..., 0] + paint.p[..., 1]) * 8))[tunic][:, None]
    cloth(paint, tunic, creases((1, 1, .4), 3.2, 11), [214, 196, 164], [112, 92, 68], .8)
    # A strap over his right shoulder to his left hip, before and behind, as in his painting.
    x, y, z = np.moveaxis(paint.p, -1, 0)
    strap = tunic & (np.abs((z - 25.2) * .62 + (y - 4.4) * .78) < .52) & (z > 24.6)
    paint.c[strap] = np.array([106., 70., 46.]) * (1 + .08 * np.sin(z * 6))[strap][:, None]
    hair = paint.where(lambda m: m.on(5, 6)) & (light(paint.c) < 92)
    paint.c[hair] = paint.c[hair] * [.80, .72, .64]
    beard = hair & (z < 39.6) & (y > -.7)  # Stubble: his skin shows through.
    paint.c[beard] = paint.c[beard] * .42 + np.array([150., 106., 80.]) * .58
    skin(paint, [206, 150, 114])
    lit_from_above(paint, .10)


def paint_composite(paint):
    r, g, b = np.moveaxis(paint.c, -1, 0)
    red = paint.used & (r > g * 2.0) & (r > 55) & (g < 85)
    paint.c[red] = paint.c[red] * [1.0, 1.0, 1.0] + [4, 12, 10]
    body = paint.where(lambda m: m.on(1, 2, 3, 4))
    skirt = paint.where(lambda m: m.on(1, 10, 16))
    arms = paint.where(lambda m: m.on(4, 7, 8, 13, 14))
    head = paint.where(lambda m: m.on(4, 6))
    bright, dark = [222, 92, 62], [74, 10, 14]
    cloth(paint, red & body & ~head, creases((1, 1, .45), 3.4, 11), bright, dark, 1.1)
    cloth(paint, red & skirt & ~body, creases((1.1, 1.1, .18), 3.0, 5), bright, dark, 1.2)
    cloth(paint, red & arms & ~body, creases((.8, 1.5, .8), 3.6, 7), bright, dark, 1.2)
    cloth(paint, red & head, creases((1, 1, .8), 4.5, 3), bright, dark, .6)
    # The coat's crossed front: his left side over his right, edged in gold, with the strap of his arrow case over both.
    z, y = paint.p[..., 2], paint.p[..., 1]
    trunk = paint.where(lambda m: m.on(1, 2, 3, 4) & ~m.on(1) & (np.array([np.ptp(m.p[m.part == i][:, 2]) for i in m.part]) > 6))
    front = trunk & (paint.p[..., 0] < 2.2) & (paint.n[..., 0] < .45) & (z > 17.0)
    fold = creases((1, 1, .45), 3.4, 11)(paint.p)
    coat = np.array([150., 38., 30.]) * (1 + .20 * np.clip(fold, -1, 1))[..., None]
    def band(c, a, b, half, tone, edge):
        """A strap between two places on the chest, given as (y, z)."""
        a, b = np.array(a), np.array(b)
        t = unit(b - a)
        off = np.abs((y - a[0]) * t[1] - (z - a[1]) * t[0])
        along = (y - a[0]) * t[0] + (z - a[1]) * t[1]
        on = (along > -.2) & (along < np.linalg.norm(b - a) + .2)
        c = np.where(((off < half + .16) & on)[..., None], np.array(edge, float), c)
        return np.where(((off < half) & on)[..., None], np.array(tone, float) * (1 + .10 * np.sin(along * 7))[..., None], c)
    coat = band(coat, (-4.7, 25.8), (-2.55, 21.0), .42, [196, 142, 66], [92, 22, 20])
    coat = band(coat, (-.2, 25.8), (-3.6, 17.0), .42, [196, 142, 66], [92, 22, 20])
    coat = band(coat, (3.4, 26.6), (-6.6, 17.2), .40, [104, 64, 42], [52, 28, 22])
    paint.c[front] = coat[front]
    boots(paint, [118, 74, 46], 2.6, 9.3)
    gold = paint.used & (r > 130) & (g > r * .55) & (g < r * .85) & (b < g * .72) & ~paint.where(lambda m: m.on(9, 15, 14, 8, 5, 6, 11, 12, 17, 18))
    paint.c[gold] = toward(paint.c[gold], [236, 184, 84], np.full(gold.sum(), .45))
    # Trousers: a paler ground, so that the pattern stands off it.
    legs = paint.where(lambda m: m.on(10, 11, 16, 17)) & (light(paint.c) > 95) & (r < g * 1.45)
    paint.c[legs] = toward(paint.c[legs], [226, 206, 160], np.full(legs.sum(), .4))
    skin(paint, [214, 158, 118], .5)
    lit_from_above(paint, .12)


def hair(p, run, scale, seed):
    """Locks of fur, long the way they hang and thin across it: about -1 to 1."""
    run = unit(np.array(run, float))
    q = p - .80 * (p @ run)[..., None] * run
    return np.clip(.65 * grain(q, scale, seed) + .5 * grain(q, scale * .42, seed + 1), -1, 1)


def boots(paint, tone, low, high):
    """Plain leather in place of the blotches, darker in its creases, with a sole."""
    z = paint.p[..., 2]
    on = paint.where(lambda m: m.on(11, 12) | m.on(17, 18)) & (z < high) & (z > low)
    c = np.array(tone, float) * (1 + .14 * grain(paint.p * [1, 1, 2.2], 2.6, 6) + .10 * paint.n[..., 2])[..., None]
    paint.c[on] = c[on]
    return on


def pelt(m, *bones):
    """The big pieces of his wolf's skin: those that hang on all of these bones."""
    return np.isin(m.part, [i for i, k in m.bones.items() if set(bones) <= k and not k & {5, 6, 10, 16} and not {1, 2} <= k])


def paint_barbarian(paint):
    r, g, b = np.moveaxis(paint.c, -1, 0)
    grey = np.ptp(paint.c, axis=-1) < 46
    z = paint.p[..., 2]
    mantle = paint.where(lambda m: m.on(2, 3, 4, 7, 13)) & (paint.where(lambda m: m.on(1, 4)) | (z > 25)) & (grey | (paint.p[..., 0] > 4.2)) | paint.where(lambda m: pelt(m, 2, 7, 13))
    cloak = paint.where(lambda m: pelt(m, 1, 4))
    cuffs = paint.where(lambda m: m.on(10, 11, 12) | m.on(16, 17, 18)) & grey & (z > 9.5) & (z < 14.5)
    # A grey wolf: dark guard hairs along the back, buff below them, paler at the edges.
    back = np.clip((paint.p[..., 0] - 2.) / 4, 0, 1) * np.exp(-((paint.p[..., 1] + 1.4) / 3.4) ** 2)
    fur = mantle | cloak | cuffs
    lock = hair(paint.p, (.12, 0, 1), 1.25, 9)
    base = toward(np.tile([122., 109., 92.], (*fur.shape, 1)), [72, 66, 60], .75 * back + .10)
    base = toward(base, [184, 170, 144], np.clip(.9 - (z - 8.5) / 3, 0, 1) * .4 * cloak)
    paint.c[fur] = (base * (1 + .40 * lock[..., None]))[fur]
    # The head on his hood: muzzle to the front, ears behind. `s` runs from between the ears to the nose, `a` aside and `h` up.
    ears, nose = EARS, np.array([-.56, 1.24, 41.14])
    crown = ears.mean(0) - [.3, -.3, 1.5]
    across = unit((ears[0] - ears[1]) * [1, 1, 0])
    way = unit(nose - crown)
    rise = np.cross(across, way)
    rise *= np.sign(rise[2])
    d = paint.p - crown
    s, a, h = d @ way / np.linalg.norm(nose - crown), np.abs(d @ across), d @ rise
    head = paint.where(lambda m: m.on(5, 6) & (np.array([m.p[m.part == i][:, 2].max() for i in m.part]) > 42))
    lock = hair(paint.p, way + .3 * Z, 1.0, 17)
    c = np.tile([128., 114., 96.], (*head.shape, 1))
    c = toward(c, [70, 63, 57], np.clip(1.15 - a / 1.5, 0, 1) * np.clip(1.25 - s, .15, .85))  # A dark stripe down the bridge.
    c = toward(c, [208, 192, 164], np.clip((s - .50) / .2, 0, 1) * np.clip((a - .30) / .4, 0, 1) * .65)  # Pale cheeks.
    c = toward(c, [84, 75, 66], np.clip(-s / .5, 0, 1) * .7)
    c *= (1 + .17 * lock)[..., None]
    eye = np.hypot((s - .47) * 11 - (a - 1.) * 1.3, (a - 1.) * 2.6)
    c = toward(c, [186, 170, 142], np.exp(-((eye - 1.5) / .5) ** 2) * (s < .42) * .45)
    c = toward(c, [26, 20, 17], np.clip(2.4 - eye * 2.4, 0, 1))
    c = toward(c, [26, 22, 21], np.clip((s - .93) * 25, 0, 1))
    ear = np.minimum(*(np.linalg.norm(paint.p - e, axis=-1) for e in ears)) < 1.75
    inner = np.clip(paint.n @ way * 2.2 - .2, 0, 1)
    c = np.where(ear[..., None], toward(toward(np.tile([74., 66., 60.], (*head.shape, 1)), [178, 146, 122], inner), [40, 35, 33], np.clip((z - 41.9) * 1.2, 0, .8)), c)
    paint.c[head] = c[head]
    # His tunic: the same folds, less black.
    tunic = paint.where(lambda m: m.on(1, 2, 3, 4, 10, 16)) & ~fur & (z > 13)
    lum = light(paint.c)
    tunic &= (lum > 88) | (z < 21)
    wool = np.array([166., 144., 110.]) * (.55 + .45 * np.clip(lum, 60, 210) / 140)[..., None] * (1 + .10 * creases((1, 1, .4), 3.0, 8)(paint.p))[..., None]
    paint.c[tunic] = paint.c[tunic] * .30 + wool[tunic] * .70
    # Hide trousers, patched and rubbed, over boots bound with thongs.
    legs = paint.where(lambda m: m.on(10, 11, 12) | m.on(16, 17, 18))
    hide = legs & (z > 12.5) & (light(paint.c) < 190)
    paint.c[hide] = toward(paint.c[hide], [156, 136, 104], np.full(hide.sum(), .55))
    cloth(paint, hide, creases((1, 1, .45), 2.6, 21), [196, 176, 138], [66, 52, 40], 1.2)
    patch = grain(paint.p, 5.5, 33)
    paint.c[hide & (patch > .62)] = paint.c[hide & (patch > .62)] * [.84, .74, .64]
    seam = hide & (np.abs(patch - .62) < .07) & (np.sin((paint.p @ [3., 2., 5.]) * 2) > -.3)
    paint.c[seam] = [44, 32, 24]
    boot = legs & (z < 11.4) & (z > 4.3) & (r > b * 1.35)
    band = np.sin(z * 4.2 + 1.2 * np.arctan2(paint.p[..., 0], paint.p[..., 1]))
    paint.c[boot] = toward(paint.c[boot] * 1.08, [66, 40, 26], np.clip(band[boot] * 3 - 1.4, 0, 1) * .75)
    skin(paint, [204, 148, 108], .5)
    lit_from_above(paint, .10)


def far(mesh, count, keep=lambda m: m.bone >= 0, worth=None):
    """A coarser copy: pull corners together, the flattest first. Paint may cross a seam only where the seam goes on; else a corner
    keeps its old place on the sheet. The base and thin gear in `keep` stay as they are, and `worth` says how much each corner counts."""
    p, spot = np.unique(mesh.p.round(4), axis=0, return_inverse=True)
    spot = spot.ravel()
    fixed = np.zeros(len(p), bool)
    fixed[spot[keep(mesh)]] = True
    g = spot[mesh.f]
    good = (g[:, 0] != g[:, 1]) & (g[:, 1] != g[:, 2]) & (g[:, 0] != g[:, 2])
    faces = {i: (tuple(a), tuple(b)) for i, (a, b) in enumerate(zip(g[good].tolist(), mesh.f[good].tolist()))}
    around = [set() for _ in p]
    q = np.zeros((len(p), 4, 4))
    edges = {}
    for i, (t, _) in faces.items():
        a, b, c = p[list(t)]
        n = np.cross(b - a, c - a)
        size = np.linalg.norm(n)
        n = n / max(size, 1e-12)
        plane = np.r_[n, -n @ a]
        for k in t:
            around[k].add(i)
            q[k] += np.outer(plane, plane) * size
        for k in range(3):
            edges.setdefault(tuple(sorted((t[k], t[k - 1]))), []).append(n)
    for (a, b), n in edges.items():  # An open edge, such as a hem, holds its line.
        if len(n) == 1:
            d = unit(np.cross(p[b] - p[a], n[0]))
            plane = np.r_[d, -d @ p[a]]
            w = ((p[b] - p[a]) ** 2).sum() * 2
            q[a] += np.outer(plane, plane) * w
            q[b] += np.outer(plane, plane) * w
    if worth is not None:
        most = np.zeros(len(p))
        np.maximum.at(most, spot, worth)
        q *= most[:, None, None]
    stamp, heap = [0] * len(p), []

    def offer(a):
        if not fixed[a]:
            for b in sorted({c for i in around[a] for c in faces[i][0]} - {a}):
                to = np.append(p[b], 1)
                heapq.heappush(heap, (float(to @ (q[a] + q[b]) @ to) + 2e-3 * ((p[a] - p[b]) ** 2).sum(), a, b, stamp[a], stamp[b]))

    def normal(t):
        a, b, c = p[list(t)]
        return unit(np.cross(b - a, c - a))

    for a in range(len(p)):
        offer(a)
    while len(faces) > count and heap:
        _, a, b, sa, sb = heapq.heappop(heap)
        if stamp[a] != sa or stamp[b] != sb or not around[a]:
            continue
        gone = around[a] & around[b]
        stay = around[a] - gone
        after = {i: tuple(b if k == a else k for k in faces[i][0]) for i in stay}
        if any(normal(faces[i][0]) @ normal(t) < .2 for i, t in after.items()):
            continue
        to = {}
        for i in gone:
            t, w = faces[i]
            to[w[t.index(a)]] = w[t.index(b)]
        ring = {k for i in around[a] for k in faces[i][0]} - {a}
        for i in gone:
            for k in faces[i][0]:
                around[k].discard(i)
            del faces[i]
        for i, t in after.items():
            faces[i] = t, tuple(to.get(k, k) for k in faces[i][1])
            around[b].add(i)
        around[a] = set()
        q[b] += q[a]
        for c in ring:
            stamp[c] += 1
        for c in sorted(ring):
            offer(c)
    where = np.array([t for t, _ in faces.values()])
    whose = np.array([w for _, w in faces.values()])
    # A corner is a place, a point of the sheet and a direction. The place brings its own hold on the bones.
    first = np.full(len(p), -1)
    first[spot[::-1]] = np.arange(len(spot))[::-1]
    key, back = np.unique(np.c_[where.ravel(), whose.ravel()], axis=0, return_inverse=True)
    out = copy.deepcopy(mesh)
    at_, look_ = key.T
    out.f = back.reshape(-1, 3)
    out.p, out.uv, out.open, out.extra, out.h = p[at_], mesh.uv[look_], mesh.open[look_], mesh.extra[look_], mesh.h[first[at_]]
    # Directions: those of the paint's corner, unless its triangles now face elsewhere.
    n = np.zeros((len(key), 3))
    for t in out.f:
        a, b, c = out.p[t]
        n[t] -= np.cross(b - a, c - a)
    n, old = unit(n), mesh.n[look_]
    out.n = np.where(((n * old).sum(1) < .5)[:, None], n, unit(n + old))
    base = out.h[np.arange(len(out.h)), out.h[:, 4:].argmax(1)] == 0
    out.n[base] = old[base]
    out.name()
    return out


def weight(mesh):
    """How much a corner counts when a copy is thinned: most at the hems, which make the outline."""
    z, trunk = mesh.p[:, 2], mesh.bone < 5
    out = np.where(np.isin(mesh.bone, (1, 10, 11, 12, 16, 17, 18)) | trunk & (z < 25), 5., np.where(mesh.bone == 6, 4., 1.))
    out[trunk & (z < 15)] = 14.
    return out


def far_copy(old, middle, count):
    """The middle copy made coarser, on the old far copy's own base, bow, string and arrow. Skirt, cloak, boots
    and head count for more than their size: without them the outline changes."""
    gear = copy.deepcopy(old)
    gear.drop((gear.bone > 0) & (gear.bone < 19))
    body = copy.deepcopy(middle)
    body.drop((body.bone == 0) | (body.bone >= 19))
    body = far(body, count, lambda m: m.bone < 0, weight(body))
    k = len(gear.p)
    for a in ('p', 'n', 'open', 'uv', 'extra', 'h'):
        setattr(gear, a, np.concatenate([getattr(gear, a), getattr(body, a)]))
    gear.f = np.r_[gear.f, body.f + k]
    gear.name()
    return gear


FAR = 560  # Triangles to begin with for the far body, without base, bow, arms and gear.
LOOKS = dict(zip(UNITS, (archer, composite, barbarian)))
PAINTS = dict(zip(UNITS, (paint_archer, paint_composite, paint_barbarian)))

if __name__ == '__main__':
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    args.add_argument('units', nargs='*', default=UNITS)
    args.add_argument('--out', type=Path, default=PACKS)
    args = args.parse_args()
    for name in args.units:
        build(name, args.out / f'unit-{name}')
