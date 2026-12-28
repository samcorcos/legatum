"""Rebuild the Archer, the Composite Archer and the Barbarian Archer of the 3D map from the packs shipped before.

    python3 tools/art/tabletop/units/archers.py [--out DIR] [UNIT ...]     then, for packs in the repository:
    python3 tools/art/tabletop/roll.py UNIT ... && python3 tools/art/tabletop/idle.py UNIT ...

It reads the old packs from Git at SOURCE, so it gives the same bytes every time (NumPy 1.26, Pillow 10.2). Needs nothing else.
Map units: x east, y south, z up. A figure faces +y; the player looks from -x.
"""
import argparse, copy, hashlib, heapq, io, json, subprocess, sys
from pathlib import Path
import numpy as np
from PIL import Image

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parent), str(HERE.parents[1] / 'keshig')]
from idle import PACKS, PARENT, BONES, about, at, joints, onto, turned  # noqa: E402
from roll import vector  # noqa: E402

SOURCE = '7450f6e19'
CORNER = np.dtype([('p', '<f4', 3), ('n', 'i1', 4), ('uv', '<u2', 2), ('extra', 'u1', 4)])
UNITS = 'archer', 'composite-archer', 'barbarian-archer'
SHEET = np.array([1536, 1024])
FREE = 1280, 512  # The empty part of every sheet: 256 wide, 512 high.
LOOSE = 27  # The row of the strike in which the arrow leaves: the map launches its volley at .35.
ANKLE = 5.2
SPRING = .25
Z = np.array([0, 0, 1.])


# --- Packs ---------------------------------------------------------------------

def load(unit):
    def file(name):
        return subprocess.run(['git', 'show', f'{SOURCE}:assets/tabletop/unit-{unit}/{name}'], cwd=HERE, capture_output=True, check=True).stdout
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

    def add(self, p, uv, f, h):
        n = np.zeros(p.shape)
        # One direction for corners at one place, so that a seam doesn't show. The space is left-handed.
        spot = np.unique(p.round(4), axis=0, return_inverse=True)[1].ravel()
        for t in f:
            a, b, c = p[t]
            n[spot[t]] -= np.cross(b - a, c - a)
        self.f = np.r_[self.f, f + len(self.p)]
        self.p, self.n, self.uv = np.r_[self.p, p], np.r_[self.n, unit(n[spot])], np.r_[self.uv, uv]
        self.open = np.r_[self.open, np.full(len(p), 120, 'i1')]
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

def blend(rows, t, J):
    """A pose between two rows. Hands and weapons go straight there and the arms reach for them."""
    i = min(int(t), len(rows) - 1)
    s = t - i
    if s < 1e-6:
        return rows[i].copy()
    a, b = rows[i], rows[i + 1]
    out = a * (1 - s) + b * s
    u, _, w = np.linalg.svd(out[:19, :, :3])
    out[:19, :, :3] = u @ w  # The bow and its string turn little from row to row, and the string may stretch.
    mid = lambda bone, p: at(a[bone], p) * (1 - s) + at(b[bone], p) * s  # noqa: E731
    for k, name in enumerate(BONES):
        if name == 'base':
            out[k] = a[k]
        elif name in PARENT and not name.startswith(('hand', 'foot')):
            j = J[name]
            out[k] = about(out[k, :, :3], j, at(out[BONES.index(PARENT[name])], j))
        else:
            j = J[name]
            out[k] = about(out[k, :, :3], j, mid(k, j))
    limbs(out, out, J, J)
    return out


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


def retimed(rows, J, held):
    """The strike with the draw held until LOOSE. The arrow then leaves the string, and its next one comes from the quiver.
    The way back has fewer rows than it had, so the ones in which an arm turns fast get more of the time."""
    turns = np.einsum('rbij,rbij->rb', rows[13:72, 1:19, :, :3], rows[12:71, 1:19, :, :3])
    slow = np.r_[0, np.cumsum(1 + np.degrees(np.arccos(np.clip((turns - 1) / 2, -1, 1))).max(1) / 15)]
    after = len(rows) - 1 - LOOSE - 8
    out = []
    for r in range(len(rows)):
        if r <= LOOSE:
            t = 4 * r / LOOSE
        elif r <= LOOSE + 8:
            t = 4 + r - LOOSE
        else:
            t = 12 + np.interp((r - LOOSE - 8) / after * slow[-1], slow, np.arange(60))
        row = blend(rows, t, J)
        if 4 < t < 32:  # Out of sight: at the string as it leaves, then in the hand at the quiver.
            hand = at(rows[4, 24], held) if t < 12 else at(rows[32, 24], held)
            row[24] = np.c_[np.eye(3) * 1e-3, hand]
        out.append(row)
    out[-1] = rows[-1]
    return np.array(out)


def straightened(poses, mesh):
    """The Barbarian's upper limb swung past his hand as he loosed, and the string missed its tip. Turn it by SPRING of
    that, and let the string reach."""
    top = mesh.p[mesh.bone == 22]
    tip, nock = top[top[:, 2].argmax()], top[top[:, 2].argmin()]
    d = poses[1:127, 20] - poses[1:127, 19]
    hinge = np.linalg.lstsq(d[..., :3].reshape(-1, 3), -d[..., 3].ravel(), rcond=1e-3)[0]

    def limb(row, share):
        grip = row[19, :, :3]
        turn = vector(row[20, :, :3] @ grip.T)
        return about(turned(turn * share) @ grip, hinge, at(row[19], hinge))

    for row in poses[1:127]:
        row[20] = limb(row, SPRING)
        start, end = at(row[22], nock), at(row[20], tip)
        old, new = tip - nock, end - start
        long = np.eye(3) + (np.linalg.norm(new) / np.linalg.norm(old) - 1) * np.outer(unit(old), unit(old))
        row[22] = about(onto(row[22, :, :3] @ old, new) @ row[22, :, :3] @ long, nock, start)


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


def bow(mesh, shape, level):
    """A new bow between the old one's tips, so that the string still fits."""
    old = np.isin(mesh.bone, (19, 20, 21))
    top, low = (mesh.p[mesh.bone == b] for b in (22, 23))
    top, low = top[top[:, 2].argmax()], low[low[:, 2].argmin()]
    grip = mesh.p[mesh.bone == 19]
    grip = (grip.min(0) + grip.max(0)) / 2
    mesh.drop(old)
    up = unit(top - low)
    ahead = grip - top
    ahead = unit(ahead - up * (ahead @ up))
    lines, share = [], []
    n = (10, 7, 5)[level]
    for end, sign in ((low, -1), (top, 1)):
        t = np.linspace(0, 1, n + 1)
        rise, back = (end - grip) @ up, (end - grip) @ ahead
        d, r, t = shape(t)
        lines.append(grip + rise * r[:, None] * up + (back * d)[:, None] * ahead)
        share.append(t)
    line = np.r_[lines[0][::-1], lines[1][1:]]
    t = np.r_[-share[0][::-1], share[1][1:]]
    # It hangs on the hand in the middle and bends beyond.
    s = np.clip((np.abs(t) - .2) / .15, 0, 1)
    h = np.zeros((len(t), 8), int)
    h[:, 0], h[:, 1] = 19, np.where(t < 0, 21, 20)
    h[:, 5] = (255 * s).round()
    h[:, 4] = 255 - h[:, 5]
    wide = shape.wide * (1 - (1 - shape.tip) * np.abs(t) ** 1.5)
    side = unit(np.cross(up, ahead))
    mesh.add(*tube(line, wide, side, (6, 4, 3)[level], (*FREE, 32, 512), h, shape.flat))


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


def crest(mesh, level):
    """A plume of combed horsehair in place of the banded one."""
    old = mesh.on(6) & (np.array([mesh.p[mesh.part == i][:, 2].max() for i in mesh.part]) > 42)
    p, helm = mesh.p[old], mesh.p[(mesh.bone == 6) & ~old]
    mesh.drop(old)
    c = helm[helm[:, 2] > 37].mean(0)
    c[2] = 36.4
    flat = p - p.mean(0)
    side = np.linalg.svd(flat[:, :2], full_matrices=False)[2][1]
    side = unit(np.r_[side, 0])
    ahead = np.cross(side, Z)
    ahead *= np.sign(ahead[1])
    n = (15, 9, 6)[level]
    a = np.radians(np.linspace(52, 214, n + 1))
    # Half widths and distances from the middle of the helmet, from the holder up one side, over the top and down the other.
    ring = np.array([[-.3, 3.1], [-.45, 4.2], [-.85, 6.0], [-.4, 6.6], [.4, 6.6], [.85, 6.0], [.45, 4.2], [.3, 3.1]] if level == 0 else
                    [[-.35, 3.1], [-.85, 6.0], [0, 6.6], [.85, 6.0], [.35, 3.1]])
    t = np.linspace(0, 1, n + 1)
    long = .72 + .3 * np.sin(np.pi * t ** .75)  # Shortest over the brow.
    out = 3.2 + (ring[None, :, 1] - 3.2) * long[:, None]
    ray = np.cos(a)[:, None] * ahead + np.sin(a)[:, None] * Z
    q = c + out[..., None] * ray[:, None] + ring[None, :, :1] * side
    x, y = FREE[0] + 40, FREE[1]
    k = len(ring)
    v = np.r_[0, np.linalg.norm(np.diff(ring, axis=0), axis=1).cumsum()]
    uv = np.stack(np.meshgrid(x + 2 + 124 * v / v[-1], y + 2 + 252 * t), -1) / SHEET
    i = np.arange(q.shape[0] * k).reshape(-1, k)
    f = [np.c_[i[:-1, :-1].ravel(), i[:-1, 1:].ravel(), i[1:, 1:].ravel()], np.c_[i[:-1, :-1].ravel(), i[1:, 1:].ravel(), i[1:, :-1].ravel()]]
    for e in (0, n):  # The two ends.
        f.append(np.array([[i[e, 0], i[e, j], i[e, j + 1]] for j in range(1, k - 1)]))
    q = q.reshape(-1, 3)
    middle = np.repeat(c + (3.2 + 2.2 * long)[:, None] * ray, k, 0)
    middle[:k] += (c + 5 * ray[1] - middle[0]) * .3
    middle[-k:] += (c + 5 * ray[-2] - middle[-1]) * .3
    h = np.tile([6, 0, 0, 0, 255, 0, 0, 0], (len(q), 1))
    mesh.add(q, uv.reshape(-1, 2), outward(q, np.concatenate(f), middle), h)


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
    """The new patches: a bow, and for the Archer his plume."""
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
    if name == 'archer':
        px, py = (x - 40) / 128, y / 256
        rng = np.random.RandomState(4)
        hair = np.interp(np.arange(256), np.arange(0, 256, 3), rng.uniform(-1, 1, 86))[np.minimum(y, 255).astype(int)]
        up = 1 - np.abs(px - .5) * 2  # 0 at the holder, 1 along the top.
        # White over the top, blue below and behind, one lock running into the next.
        blue = np.clip((py * 1.15 + .22 * hair + .55 * (.55 - up) - .62) * 7, 0, 1)[..., None]
        tone = np.array([238, 230, 214]) * (1 - blue) + np.array([56, 78, 120]) * blue
        tone = tone * (1 + .17 * hair - .22 * (1 - up) ** 2)[..., None]
        tone = np.where((up < .07)[..., None], [186, 140, 62], tone)
        here = (x >= 40) & (x < 168) & (y < 256)
        out[here] = tone[here]
    return np.clip(out, 0, 255)


# --- The three ----------------------------------------------------------------

def build(name, out):
    m, levels, poses, sheet = load(name)
    clips = {k: dict(c) for k, c in m['clips'].items() if k != 'idle'}  # idle.py makes that one again.
    end = max(c['first'] + c['count'] for c in clips.values())
    poses = poses[:end]
    J = joints(poses[1:127])
    if name == 'barbarian-archer':
        straightened(poses, levels[0])
    s = clips['strike']
    nock = levels[0].p[levels[0].bone == 24]
    nock = nock[nock[:, 1].argmin()]
    poses[s['first']:][:s['count']] = retimed(poses[s['first']:][:s['count']], J, nock)
    s['hit'] = round(LOOSE / (s['count'] - 1), 3)
    LOOKS[name](m, levels, J)
    high = TALLER[name]
    if high:
        hip = (J['thigh_l'][2] + J['thigh_r'][2]) / 2
        for mesh in levels:
            stand_taller(mesh, hip, high)
        poses, J = taller(poses, {k: clips[k] for k in ('march', 'strike')}, J, high)
    sheet[FREE[1]:, FREE[0]:] = strips(name)
    paint = Paint(sheet, levels)
    PAINTS[name](paint)
    if name in FAR:
        levels[2] = far_copy(levels, *FAR[name])
    picture = io.BytesIO()
    paint.finish().save(picture, 'WEBP', quality=m['paint']['quality'], method=6)
    listed, files, a, b = [], [b'', b'', b''], 0, 0
    for mesh in levels:
        listed.append({'corners': [a, len(mesh.p)], 'indices': [b, mesh.f.size]})
        a, b = a + len(mesh.p), b + mesh.f.size
        files = [x + y for x, y in zip(files, mesh.bytes())]
    files = dict(zip(('mesh.v', 'mesh.i', 'skin.v'), files)) | {'poses.f32': poses.astype('<f4').tobytes(), 'paint.webp': picture.getvalue()}
    p = np.concatenate([x.p for x in levels])
    m |= {'clips': clips, 'poses': len(poses), 'sha256': {k: hashlib.sha256(d).hexdigest() for k, d in files.items()}}
    m['models'][name] = {'high': round(float(p[:, 2].max()), 3), 'radius': round(float(np.hypot(p[:, 0], p[:, 1]).max()), 3), 'levels': listed}
    out.mkdir(parents=True, exist_ok=True)
    for k, d in files.items():
        (out / k).write_bytes(d)
    (out / 'manifest.json').write_text(json.dumps(m, sort_keys=True) + '\n')
    print(name, [len(x.f) for x in levels], 'triangles', [len(x.p) for x in levels], 'corners', sum(map(len, files.values())), 'bytes')


TALLER = {'archer': 3., 'composite-archer': 0, 'barbarian-archer': 2.6}


def archer(m, levels, J):
    for l, mesh in enumerate(levels):
        crest(mesh, l)
        slimmer(mesh, J, .88)
        look(mesh, J, 24, 9)
        bow(mesh, Selfbow(.46, .5, 1.75), l)


def composite(m, levels, J):
    for l, mesh in enumerate(levels):
        look(mesh, J, 24, 8)
        bow(mesh, Recurve(.68, .6, 1.7, .8), l)


def barbarian(m, levels, J):
    for l, mesh in enumerate(levels):
        slimmer(mesh, J, .9)
        look(mesh, J, 26, 12)
        bow(mesh, Selfbow(.52, .5, 1.75), l)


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
    # Leather: warmer and lighter than a hole, and worn at its ridges.
    leather = paint.used & (r < 135) & (r > 34) & (r > b * 1.25) & (g < r * .82) & paint.where(lambda m: m.on(1, 2, 3, 4, 7, 8, 10, 16))
    paint.c[leather] = paint.c[leather] * 1.1 + [6, 5, 5]
    cloth(paint, leather, creases((1, 1, 1), 3.2, 2), [156, 112, 82], [48, 30, 24], .8)
    # The key pattern in the blue of his crest.
    skirt = paint.where(lambda m: m.on(1, 10, 16))
    blue = skirt & (b > r * 1.03) & (light(paint.c) < 205)
    paint.c[blue] = toward(paint.c[blue], [54, 78, 128], np.clip((210 - light(paint.c[blue])) / 60, .35, .9))
    # White linen shaded in its pleats.
    linen = paint.used & (light(paint.c) > 140) & (np.ptp(paint.c, axis=-1) < 48) & ~blue & paint.where(lambda m: m.on(1, 10, 16, 4, 7, 8, 13, 14))
    paint.c[linen] = 238 - (238 - paint.c[linen]) * 1.12
    gold = paint.used & (r > 105) & (g > r * .68) & (b < g * .72) & paint.where(lambda m: m.on(6))
    paint.c[gold] = paint.c[gold] * [1.2, 1.14, .95]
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
    gold = paint.used & (r > 130) & (g > r * .55) & (g < r * .85) & (b < g * .72) & ~paint.where(lambda m: m.on(9, 15, 14, 8, 5, 6))
    paint.c[gold] = toward(paint.c[gold], [236, 184, 84], np.full(gold.sum(), .45))
    # Trousers: a paler ground, so that the pattern stands off it.
    legs = paint.where(lambda m: m.on(10, 11, 16, 17)) & (light(paint.c) > 95) & (r < g * 1.45)
    paint.c[legs] = toward(paint.c[legs], [226, 206, 160], np.full(legs.sum(), .4))
    skin(paint, [214, 158, 118], .5)
    lit_from_above(paint, .12)


def paint_barbarian(paint):
    r, g, b = np.moveaxis(paint.c, -1, 0)
    fur = paint.where(lambda m: m.on(1, 4)) & (np.ptp(paint.c, axis=-1) < 40)
    lum = light(paint.c)
    locks = grain(paint.p * [1, 1, .3], 1.5, 9)
    tone = np.array([92, 82, 72]) * (.72 + lum[..., None] / 105) * (1 + .22 * locks[..., None])
    paint.c[fur & (paint.p[..., 2] > 6)] = tone[fur & (paint.p[..., 2] > 6)]
    # Hide trousers, patched and rubbed, over boots bound with thongs.
    legs = paint.where(lambda m: m.on(10, 11, 12) | m.on(16, 17, 18))
    z = paint.p[..., 2]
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


def far(mesh, count, keep=lambda m: m.bone >= 0):
    """A coarser copy: pull corners together, the flattest first. Paint may cross a seam only where the seam goes on; else a corner
    keeps its old place on the sheet. The base and thin gear in `keep` stay as they are."""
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


def far_copy(levels, count):
    """The middle copy made coarser, on the old far copy's own base, bow, string and arrow."""
    gear = copy.deepcopy(levels[2])
    gear.drop((gear.bone > 0) & (gear.bone < 19))
    body = copy.deepcopy(levels[1])
    body.drop((body.bone == 0) | (body.bone >= 19))
    body = far(body, count, lambda m: (m.bone == 6) & (m.p[:, 2] > m.p[m.bone == 6][:, 2].max() - 2.5))  # His hood keeps its ears.
    k = len(gear.p)
    for a in ('p', 'n', 'open', 'uv', 'extra', 'h'):
        setattr(gear, a, np.concatenate([getattr(gear, a), getattr(body, a)]))
    gear.f = np.r_[gear.f, body.f + k]
    gear.name()
    return gear


FAR = {'barbarian-archer': (760,)}
LOOKS = dict(zip(UNITS, (archer, composite, barbarian)))
PAINTS = dict(zip(UNITS, (paint_archer, paint_composite, paint_barbarian)))

if __name__ == '__main__':
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    args.add_argument('units', nargs='*', default=UNITS)
    args.add_argument('--out', type=Path, default=PACKS)
    args = args.parse_args()
    for name in args.units:
        build(name, args.out / f'unit-{name}')
