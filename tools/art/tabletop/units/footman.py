"""A man on foot for the 3D map, made wholly from numbers: his bones, body, hands, head, clips and paint. spears.py dresses him.

He is modelled standing straight ("plain"), and the bones carry him to his own stance, row 0 of the pack. His arms are made in the
stance itself, bent as he holds them, so that elbows and wrists keep their girth where they are mostly seen. Every other row is
a set of keys solved the same way: hands close on what they hold, and elbows and knees follow. Units are map units, about 22.6 to
a metre: x to his left, y ahead, z up. Same bytes with NumPy 1.26 and Pillow 10.2."""
import hashlib, io, json, subprocess, sys
from pathlib import Path
import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / 'tools/art/tabletop'))
import idle  # noqa: E402
from idle import BONES, onto, turned  # noqa: E402

STONE = '7450f6e19f3f2c27316f774be2e4493509fe028f'  # Where the base he stands on is read from.
CORNER = np.dtype([('p', '<f4', 3), ('n', 'i1', 4), ('uv', '<u2', 2), ('extra', 'u1', 4)])
B = {b: i for i, b in enumerate(BONES)}
WEAPON, SHIELD, CLOAK, HEM, MOST = 19, 20, 21, 22, 25
FLOOR = 2.77
SKIN = (205, 142, 100)


def smooth(x, a, b):
    t = np.clip((np.asarray(x, float) - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def unit(v):
    v = np.asarray(v, float)
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-9)


def bump(x, at, wide):
    return np.exp(-((np.asarray(x, float) - at) / wide) ** 2)


def across(v, way):
    """What of a direction lies square to another."""
    return unit(v - way * (np.asarray(v) @ way))


# --- Bones ---------------------------------------------------------------------------


def facing(lean=0., side=0., yaw=0.):
    """A turn in degrees: leaning ahead, tipping to his left, and turning to his left."""
    a, b, c = np.radians([lean, side, yaw])
    return turned(np.array([0, 0, -c])) @ turned(np.array([0, b, 0])) @ turned(np.array([-a, 0, 0]))


def vector(r):
    c = np.clip((np.trace(r) - 1) / 2, -1, 1)
    a, axis = np.arccos(c), np.array([r[2, 1] - r[1, 2], r[0, 2] - r[2, 0], r[1, 0] - r[0, 1]])
    return axis / 2 if a < 1e-5 else axis * a / (2 * np.sin(a))


def between(a, b, t):
    return turned(vector(b @ a.T) * t) @ a


def put(turn, place):
    out = np.eye(4)
    out[:3, :3], out[:3, 3] = turn, place
    return out


def go(m, p):
    return np.asarray(p, float) @ m[:3, :3].T + m[:3, 3]


HIP, THIGH, SHIN, ANKLE = 2.25, 9.3, 8.9, 1.75
WAIST = np.array([[0, .15, 3.0], [0, .15, 2.1], [0, -.1, 2.4], [0, -.45, 5.0], [0, .3, 1.5]])  # Each spine bone from the one below.
SHOULDER, UPPER, FORE, PALM = np.array([4.3, -.25, 4.35]), 6.9, 6.0, 1.95
SLANT = np.radians([30, 40])  # How far a wrist bends sideways before the shaft slants in the hand, and how far it slants at most.
LOWER = ['pelvis', 'spine_01', 'spine_02', 'thigh_l', 'thigh_r', 'calf_l', 'calf_r']
BALL = 2.7  # From under the ankle to the ball of the foot.
CHEST_AT, HEAD_AT = WAIST[:3].sum(0), WAIST.sum(0)  # From the hips, standing straight.

# What a row is made of. Places are on the map; a turn is (ahead, left side, yaw).
PLAIN = dict(hip=(0, 0, FLOOR + ANKLE + SHIN + THIGH - .12), hips=(0, 0, 0), chest=(0, 0, 0), head=(0, 0, 0),
             fl=(HIP, 0, 0), fr=(-HIP, 0, 0), tl=(0, 0), tr=(0, 0),  # Each foot: under its ankle, then its yaw and how far its heel is up.
             grip=(-9, 6, 24), point=(0, 0, 1), er=(-1, -.4, -.5),  # The right hand on the weapon, and its elbow's side.
             left=(8, 5, 23), face=(0, 1, 0), rise=(0, 0, 1), el=(1, -.4, -.5),  # The left hand, and which way the shield looks.
             free=0, lies=(0, 0, 0), lay=(0, 0, 1),  # A weapon that he has let go.
             cloak=(0, 0), hem=(0, 0))  # How far each part of a cloak hangs away from his back, and to his left.


class Man:
    """`holds` is how his left hand is taken: 'strap' for a shield on the forearm, 'boss' for one held by a grip behind its middle,
    and 'both' if that hand is on the weapon too, `reach` along it from the right one, with a shield on the forearm."""

    def __init__(self, stance, holds, reach=0.):
        self.holds, self.reach, self.cloth = holds, reach, None
        self.stance = PLAIN | stance
        self.roll = {}
        self.plain = self.solve(PLAIN)
        self.roll = {}
        self.rest = self.solve(self.stance)
        self.start = dict(self.roll)

    def arm(self, s, root, side, grip, hold, chest):
        """An arm to a hand that is closed on `grip`. `hold` is the way from little finger to thumb. Gives upper arm, forearm and hand."""
        ahead, most, wish = across(grip - (root + unit(side) * 4), hold), (UPPER + FORE) * .998, grip
        held = hold
        for i in range(31):
            wrist = wish - ahead * PALM
            line = wrist - root
            d = min(np.linalg.norm(line), most)
            wrist = root + unit(line) * d
            along = unit(line)
            x = (UPPER ** 2 - FORE ** 2 + d ** 2) / (2 * d)
            out = across(side, along)
            elbow = root + along * x + out * np.sqrt(max(UPPER ** 2 - x ** 2, 0))
            if i < 30:
                # A shaft lies across the palm at a slant when the forearm would otherwise bend the wrist too far.
                fore, flat = unit(wrist - elbow), across(wrist - elbow, held)
                lean = np.arctan2(fore @ held, fore @ flat)
                slant = np.sign(lean) * np.clip(abs(lean) - SLANT[0], 0, SLANT[1])
                ahead = unit(ahead * .5 + (flat * np.cos(slant) + held * np.sin(slant)) * .5)
                hold = across(held, ahead)
        grip = wrist + ahead * PALM
        up, down, hinge = unit(elbow - root), unit(wrist - elbow), unit(np.cross(along, out))
        frame = lambda x, y: np.stack([x, y, np.cross(x, y)], 1)  # noqa: E731
        hand = np.stack([np.cross(ahead, hold), ahead, hold], 1)
        # The forearm rolls half as far as the hand does, so that neither elbow nor wrist is wrung.
        still, led = frame(hinge, down), onto(ahead, down) @ hand
        roll = np.arctan2(down @ np.cross(still[:, 0], led[:, 0]), still[:, 0] @ led[:, 0])
        if s in self.roll:
            roll = self.roll[s] + (roll - self.roll[s] + np.pi) % (2 * np.pi) - np.pi
        self.roll[s] = roll
        return put(frame(hinge, up), root), put(turned(down * roll / 2) @ still, elbow), put(hand, wrist), grip

    def solve(self, k):
        k = {n: np.asarray(v, float) for n, v in k.items()}
        f = {'base': np.eye(4)}
        turn, chest, head = facing(*k['hips']), facing(*k['chest']), facing(*k['head'])
        feet = {}
        for s in 'lr':
            yaw, up = k['t' + s]
            level, tip = facing(0, 0, yaw), facing(up, 0, 0)
            ball = k['f' + s] + [0, 0, FLOOR] + level @ [0, BALL, 0]
            feet[s] = put(level @ tip, ball + level @ tip @ [0, -BALL, ANKLE])
        hip = k['hip'].copy()
        for _ in range(400):  # He stands as much lower as his longer leg needs.
            legs = {s: hip + turn @ [x, 0, 0] for s, x in (('l', HIP), ('r', -HIP))}
            if all(np.linalg.norm(legs[s] - feet[s][:3, 3]) < (THIGH + SHIN) * .9995 for s in 'lr'):
                break
            hip[2] -= .02
        f['pelvis'] = put(turn, hip)
        place, way = hip, turn
        for name, step, t in zip(BONES[2:5], WAIST, (.35, .7, 1.)):
            place = place + way @ step
            way = between(turn, chest, t)
            f[name] = put(way, place)
        place = place + way @ WAIST[3]
        f['neck_01'] = put(between(chest, head, .5), place)
        f['Head'] = put(head, place + f['neck_01'][:3, :3] @ WAIST[4])
        for s in 'lr':
            a, c = legs[s], feet[s][:3, 3]
            d = np.linalg.norm(c - a)
            along = (c - a) / d
            x = (THIGH ** 2 - SHIN ** 2 + d ** 2) / (2 * d)
            out = across(unit(turn[:, 1] + 1.6 * facing(0, 0, k['t' + s][0])[:, 1]) + .001 * turn[:, 2], along)
            knee = a + along * x + out * np.sqrt(max(THIGH ** 2 - x ** 2, 0))
            for name, p, q in (('thigh_', a, knee), ('calf_', knee, c)):
                z = unit(p - q)
                # The shin turns a little with the foot, as a real one does. idle.py needs that too, to find the knee.
                y = across(out + (.6 * feet[s][:3, 1] if p is knee else 0), z)
                f[name + s] = put(np.stack([np.cross(y, z), y, z], 1), p)
            f['foot_' + s] = feet[s]
        root = {s: go(f['spine_03'], SHOULDER * [x, 1, 1]) for s, x in (('l', 1), ('r', -1))}
        # The weapon, and the right hand on it.
        way = unit(k['point'])
        arms = self.arm('r', root['r'], k['er'], k['grip'], way, chest)
        f['upperarm_r'], f['lowerarm_r'], f['hand_r'], grip = arms
        out = across(chest[:, 1] + .01 * chest[:, 2], way)
        weapon = put(np.stack([np.cross(out, way), out, way], 1), grip)
        look = unit(k['face'])
        if self.holds == 'both':
            t = float(k['free'])
            left, hold = (grip + way * self.reach) * (1 - t) + k['left'] * t, way
        elif self.holds == 'boss':
            rise = across(k['rise'], look)
            left, hold = k['left'], -np.cross(look, rise)
        else:
            left, hold = k['left'], unit(k['rise'])
        for _ in range(6 if self.holds == 'strap' else 1):
            old = self.roll.get('l')
            arms = self.arm('l', root['l'], k['el'], left, hold, chest)
            fore = unit(arms[2][:3, 3] - arms[1][:3, 3])
            if self.holds == 'strap':  # The grip runs across the forearm, in the shield's own plane.
                hold = unit(np.cross(across(look, fore), fore)) * -1
                self.roll['l'] = old if old is not None else self.roll['l']
        if self.holds == 'strap':
            arms = self.arm('l', root['l'], k['el'], left, hold, chest)
        f['upperarm_l'], f['lowerarm_l'], f['hand_l'], left = arms
        if self.holds == 'boss':
            f['shield'] = put(np.stack([np.cross(look, rise), look, rise], 1), left)
        else:
            fore = unit(arms[2][:3, 3] - arms[1][:3, 3])
            n = across(look, fore)
            f['shield'] = put(np.stack([np.cross(n, fore), n, fore], 1), arms[1][:3, 3])
        t = float(k['free'])
        if t > 0:
            gone = across(np.array([0, 1., .01]), unit(k['lay']))
            z = unit(k['lay'])
            loose = put(np.stack([np.cross(gone, z), gone, z], 1), k['lies'])
            weapon = put(between(weapon[:3, :3], loose[:3, :3], t), weapon[:3, 3] * (1 - t) + loose[:3, 3] * t)
        f['weapon'] = weapon
        hang = f['spine_03'] @ put(np.eye(3), [0, -2.6, 4.2])
        hang[:3, :3] = between(turn, chest, .5)  # It follows his shoulders and drags on his seat.
        f['cloak'] = hang @ put(facing(k['cloak'][0], k['cloak'][1], 0), [0, 0, 0])
        f['hem'] = f['cloak'] @ put(facing(k['hem'][0], k['hem'][1], 0), [0, 0, -9.])
        return np.stack([f[b] for b in [*BONES, 'weapon', 'shield', 'cloak', 'hem']])

    def wear(self, meshes):
        """Find his cloak among his kit, and what it hangs over: his back below the ribs, his skirt and his legs."""
        p, w = np.concatenate([m.v['p'] for m in meshes]).astype(float), np.concatenate([m.w for m in meshes])
        cloth, body = w[:, [CLOAK, HEM]].sum(1) > .6, w[:, [B[b] for b in LOWER]].sum(1) > .6
        self.cloth = (p[cloth], w[cloth], w[cloth][:, HEM] > .5), (p[body][::2], w[body][::2])

    def row(self, k, bones):
        """A row of the pack: how each bone is carried from the stance."""
        return np.array([m @ np.linalg.inv(r) for m, r in zip(self.solve(k)[:bones], self.rest)])[:, :3]

    def held_off(self, k, bones):
        """How far his cloak and its hem must hang away from his back so that neither goes through him, nor into the stone when he lies on it."""
        (cloth, w, low), (body, bw) = self.cloth
        k, start, laid = dict(k), dict(self.roll), False
        for _ in range(90):
            self.roll = dict(start)
            now = self.solve(k)
            made = np.array([m @ np.linalg.inv(r) for m, r in zip(now[:bones], self.rest)])[:, :3]
            on = now[CLOAK][:3, :3]
            c, b = (np.einsum('nb,bij,nj->ni', q[:, :bones], made, np.c_[p, np.ones(len(p))]) for p, q in ((cloth, w), (body, bw)))
            sunk = [c[low == part][:, 2].min() < FLOOR + .05 for part in (False, True)]
            if laid or any(sunk):  # The stone comes first: what he lies on is flat under him.
                laid = True
                if not any(sunk):
                    break
                k |= {'cloak': k['cloak'] - [1.5 * sunk[0], 0], 'hem': k['hem'] - [1.5 * (sunk[1] and not sunk[0]), 0]}
                continue
            c, b = c @ on, b @ on
            far = np.linalg.norm(c[:, None, [0, 2]] - b[None, :, [0, 2]], axis=2)
            near = far.argmin(0)
            deep = np.where(far.min(0) < 1.1, c[near, 1] - b[:, 1] + .4, -9)
            over, under = (max(deep[low[near] == part].max(initial=-9), 0) for part in (False, True))
            if over <= 0 and under <= 0:
                break
            k |= {'cloak': k['cloak'] + [min(.3 + over, 4) * (over > 0), 0], 'hem': k['hem'] + [min(.3 + under, 4) * (under > 0), 0]}
        return np.array([k['cloak'], k['hem']])

    def clip(self, keys, count, bones, loop=False):
        """`keys` are (time from 0 to 1, what differs from the stance). A curve through them that never overshoots."""
        self.roll = dict(self.start)
        names = sorted({n for _, k in keys for n in k})
        ts = np.array([t for t, _ in keys])
        track = {n: np.array([np.asarray(k.get(n, self.stance[n]), float) for _, k in keys]) for n in names}
        rows = []
        for i in range(count):
            t = i / count if loop else i / (count - 1)
            rows.append(self.stance | {n: curve(ts, track[n], t, loop) for n in names})
        if self.cloth is not None:
            hang = np.array([self.held_off(k, bones) for k in rows])
            for _ in range(3):  # Cloth is slower than he is.
                ends = np.concatenate([hang[-2:], hang, hang[:2]] if loop else [hang[:1], hang[:1], hang, hang[-1:], hang[-1:]])
                hang = sum(w * ends[2 + d:len(ends) - 2 + d] for d, w in ((-2, .1), (-1, .2), (0, .4), (1, .2), (2, .1)))
            for end, (_, k) in ((np.arange(count), keys[0]), (np.arange(count)[::-1], keys[-1])):
                if not k:  # He begins or ends as he stands.
                    hang = hang * smooth(end, 0, 4)[:, None, None]
            for k, (cloak, hem) in zip(rows, hang):
                k |= {'cloak': cloak, 'hem': hem}
            self.roll = dict(self.start)
        return np.array([self.row(k, bones) for k in rows])


def curve(ts, ys, t, loop=False):
    """Between keys, with a slope at each that keeps the curve inside them."""
    ys = ys.reshape(len(ts), -1)
    if loop:
        ts, ys = np.r_[ts[-2] - 1, ts, ts[1] + 1], np.r_[ys[-2:-1], ys, ys[1:2]]
    h = np.diff(ts)
    d = np.diff(ys, axis=0) / h[:, None]
    m = np.zeros_like(ys)
    a, b = d[:-1], d[1:]
    w1, w2 = (2 * h[1:] + h[:-1])[:, None], (h[1:] + 2 * h[:-1])[:, None]
    with np.errstate(divide='ignore', invalid='ignore'):
        m[1:-1] = np.where(a * b > 0, (w1 + w2) / (w1 / a + w2 / b), 0)
    i = int(np.clip(np.searchsorted(ts, t, 'right') - 1, 0, len(h) - 1))
    s = (t - ts[i]) / h[i]
    v = ((1 + 2 * s) * (1 - s) ** 2 * ys[i] + s * (1 - s) ** 2 * h[i] * m[i] + s * s * (3 - 2 * s) * ys[i + 1] + s * s * (s - 1) * h[i] * m[i + 1])
    return v if len(v) > 1 else v[0]


# --- Shapes --------------------------------------------------------------------------


class Mesh:
    """Corners, triangles, and for every corner its share of each bone."""

    def __init__(self, v, f, w):
        self.v, self.f, self.w = v, np.asarray(f, int), w

    def move(self, m):
        self.v['p'] = go(m, self.v['p'])
        self.v['n'][:, :3] = np.rint(127 * unit(self.v['n'][:, :3] @ m[:3, :3].T))
        return self


def share(n, bones):
    """Shares from {bone: number or one for each corner}."""
    w = np.zeros((n, MOST))
    for b, s in bones.items():
        w[:, B.get(b, b) if isinstance(b, str) else b] = np.broadcast_to(np.asarray(s, float).ravel() if np.ndim(s) else s, n)
    return w / w.sum(1, keepdims=True)


def grid(P, box, bones, us=None, vs=None, inside=None, gloss=0, inward=False):
    """A skin over a grid of places, rows by columns, its paint from a patch of the sheet. It faces away from `inside`: one place or
    one for each row. Corners at one place share one direction."""
    P = np.asarray(P, float)
    r, c = P.shape[:2]
    us, vs = np.linspace(0, 1, c) if us is None else us, np.linspace(0, 1, r) if vs is None else vs
    v = np.zeros(r * c, CORNER)
    v['p'] = P.reshape(-1, 3)
    x, y, w, h = box
    u, q = np.meshgrid(us, vs) if np.ndim(us) == 1 and np.ndim(vs) == 1 else (np.broadcast_to(us, (r, c)), np.broadcast_to(np.asarray(vs).reshape(r, -1), (r, c)))
    v['uv'] = np.rint(np.stack([x + 3 + u.ravel() * (w - 6), y + 3 + q.ravel() * (h - 6)], 1) / SHEET * 65535)
    j = np.arange(r * c).reshape(r, c)
    a, b, d, e = j[:-1, :-1].ravel(), j[:-1, 1:].ravel(), j[1:, :-1].ravel(), j[1:, 1:].ravel()
    f = np.stack([a, b, d, b, e, d], 1).reshape(-1, 3)
    p = P.reshape(-1, 3).round(4)
    n = np.cross(p[f[:, 1]] - p[f[:, 0]], p[f[:, 2]] - p[f[:, 0]])
    keep = np.linalg.norm(n, axis=1) > 1e-5
    f, n = f[keep], n[keep]
    g = np.unique(p, axis=0, return_inverse=True)[1].ravel()
    total = np.zeros((g.max() + 1, 3))
    for k in range(3):
        np.add.at(total, g[f[:, k]], n)
    n = unit(total[g])
    mid = p.mean(0) if inside is None else np.asarray(inside, float)
    if mid.ndim == 2:
        mid = np.repeat(mid, c, 0)
    if ((n * (p - mid)).sum() < 0) != inward:
        n = -n
    else:
        f = f[:, ::-1]  # In these axes a triangle's cross product points inward.
    v['n'][:, :3], v['n'][:, 3], v['extra'][:, 1] = np.rint(127 * n), 127, gloss
    w = share(len(v), bones) if isinstance(bones, dict) else np.asarray(bones, float).reshape(len(v), MOST)
    used, f = np.unique(f, return_inverse=True)
    return Mesh(v[used], f.reshape(-1, 3), w[used])


def ring(middle, x, y, rx, ry, n, power=2., start=0.):
    """A closed ring round a place. Column 0 lies at `start` degrees from y, and it goes round by way of x."""
    a = np.radians(start) + np.linspace(0, 2 * np.pi, n + 1)
    a[-1] = a[0]
    c, s = np.cos(a), np.sin(a)
    k = (np.abs(c) ** power + np.abs(s) ** power) ** (-1 / power)
    return middle + np.multiply.outer(np.asarray(rx) * s * k, x) + np.multiply.outer(np.asarray(ry) * c * k, y)


def closed(rings, ends=(True, True)):
    """Rings with their open ends drawn together to a point."""
    rings = list(rings)
    if ends[0]:
        rings.insert(0, np.repeat(rings[0][:-1].mean(0)[None], len(rings[0]), 0))
    if ends[1]:
        rings.append(np.repeat(rings[-1][:-1].mean(0)[None], len(rings[-1]), 0))
    return np.array(rings)


def tube(points, radii, n, box, bones, gloss=0, ends=(True, True), look=None, power=2., start=0.):
    """A rod along a line of places. `radii` is a number, or two: across, and towards `look`."""
    p = np.asarray(points, float)
    r = np.broadcast_to(np.asarray(radii, float), len(p)) if np.ndim(radii) == 0 else np.asarray(radii, float)
    r = r if r.ndim == 2 else np.stack([r, r], 1)
    way = unit(np.gradient(p, axis=0))
    look = np.asarray([.123, .3, 1.] if look is None else look, float)
    if abs(unit(look) @ unit(p[-1] - p[0])) > .95:
        look = np.array([.2, 1., .1])
    rings = []
    for q, t, (a, b) in zip(p, way, r):
        y = across(look, t)
        rings.append(ring(q, np.cross(y, t), y, a, b, n, power, start))
    P = closed(rings, ends)
    mid = np.r_[p[:1], p, p[-1:]][0 if ends[0] else 1:len(p) + 2 if ends[1] else len(p) + 1]
    along = np.r_[0, np.cumsum(np.linalg.norm(np.diff(p, axis=0), axis=1))]
    along = np.r_[along[:1], along, along[-1:]][0 if ends[0] else 1:len(p) + 2 if ends[1] else len(p) + 1]
    if not isinstance(bones, dict):
        bones = np.repeat(np.r_[bones[:1], bones, bones[-1:]][0 if ends[0] else 1:len(p) + 2 if ends[1] else len(p) + 1], n + 1, 0)
    # An end is stretched to where its cap starts, so that the paint of the cap is that of the rim.
    return grid(P, box, bones, vs=along / along[-1], inside=mid, gloss=gloss)


# --- The body, standing straight ------------------------------------------------------


def trunk(h, x=None):
    """Shares of the spine for heights over the hips."""
    h = np.asarray(h, float)
    at = np.array([1.6, 4.0, 6.2, 8.4, 13.4, 14.6])
    names = ['pelvis', 'spine_01', 'spine_02', 'spine_03', 'neck_01', 'Head']
    w = np.zeros((*h.shape, MOST))
    for i, n in enumerate(names):
        up = np.ones_like(h) if i == 0 else smooth(h, at[i - 1], at[i]) if i < 4 else smooth(h, 11.7, 13.) if i == 4 else smooth(h, 13.4, 14.7)
        down = np.zeros_like(h) if i == 5 else smooth(h, at[i], at[i + 1]) if i < 3 else smooth(h, 11.7, 13.) if i == 3 else smooth(h, 13.4, 14.7)
        w[..., B[n]] = np.clip(up - down, 0, 1)
    return w / w.sum(-1, keepdims=True)


def hanging(p, start=1.2, deep=8.5, most=.8):
    """Shares of cloth that hangs from the waist: the lower, the more it goes with the nearer thigh."""
    h, x = p[..., 2] - HIPS[2], p[..., 0]
    leg, left = most * smooth(start - h, 0, deep), smooth(x, -1.5, 1.5)
    w = trunk(h) * (1 - leg)[..., None]
    w[..., B['thigh_l']] += leg * left
    w[..., B['thigh_r']] += leg * (1 - left)
    return w


HIPS = np.array(PLAIN['hip'])


def around(rows, n, power=2.35):
    """Rings round his upright middle from (height over the hips, half width, ahead, behind). Column 0 is his back."""
    a = np.linspace(-np.pi, np.pi, n + 1)
    a[-1] = -np.pi
    c, s = np.cos(a), np.sin(a)
    k = (np.abs(c) ** power + np.abs(s) ** power) ** (-1 / power)
    out = []
    for z, wide, front, back in rows:
        out.append(np.stack([wide * s * k, (front - back) / 2 + (front + back) / 2 * c * k, np.full(n + 1, z)], 1) + HIPS)
    return np.array(out)


def legs(level, box, foot, greaves=None, boots=False):
    """Bare legs from under the skirt, and feet. One patch serves both sides. Under high boots the farther copies end inside them."""
    out, n = [], [12, 8, 5][level]
    for s, x in (('l', 1), ('r', -1)):
        hip = HIPS + [HIP * x, 0, 0]
        #        height, across, ahead, behind, middle ahead
        rows = [(-4.5, 1.9, 1.95, 1.95, .1), (-6.6, 1.65, 1.75, 1.75, .15), (-8.3, 1.38, 1.5, 1.35, .2), (-9.3, 1.3, 1.55, 1.25, .2),
                (-10.3, 1.2, 1.35, 1.3, .1), (-11.8, 1.33, 1.2, 1.75, 0), (-13.3, 1.28, 1.15, 1.65, 0), (-15.2, .92, .98, 1.1, 0),
                (-17, .72, .78, .85, 0), (-18.4, .82, .8, 1.0, 0)]
        rows = rows if level == 0 else [rows[i] for i in ((0, 2, 3, 5, 7, 8, 9) if level == 1 else (0, 3, 5, 8, 9))]
        if boots and level:
            rows = [r for r in rows if r[0] > -12]
        if greaves:  # Only what shows of a leg in greaves.
            rows = [r for r in rows if r[0] > -10.4 or r[0] < -16.5]
        P = []
        for z, wide, front, back, mid in rows:
            q = hip + [0, mid, z]
            r = ring(q, np.array([1., 0, 0]), np.array([0, 1., 0]), wide, 1., n, start=180)
            d = (r - q)[:, 1]
            r[:, 1] = q[1] + np.where(d > 0, d * front, d * back)
            P.append(r)
        P = np.array(P)
        z = P[..., 2] - hip[2]
        calf, sole = smooth(z, -7.9, -10.7), smooth(z, -17.2, -18.6)
        w = share(z.size, {f'thigh_{s}': 1 - calf, f'calf_{s}': calf * (1 - sole), f'foot_{s}': calf * sole + 1e-9})
        vs = (-4.5 - np.array([r[0] for r in rows])) / 13.9
        cut = len([r for r in rows if r[0] > -10.4]) if greaves else 0
        for part in (slice(0, cut), slice(cut, None)) if greaves else (slice(None),):
            if len(rows[part]) > 1:
                out.append(grid(P[part], box, w.reshape(*P.shape[:2], MOST)[part], vs=vs[part], inside=P[part][:, :-1].mean(1)))
        # The foot: slices from heel to toe, flat below.
        at = hip + [0, 0, -18.2 - ANKLE + .15]
        at[2] = FLOOR
        cut = [(-1.35, .5, .9), (-1.15, .82, 1.9), (-.2, .92, 2.15), (.7, .95, 1.75), (1.7, 1.1, 1.25), (2.9, 1.25, .95), (3.8, 1.15, .72), (4.35, .7, .5)]
        cut = cut if level == 0 else [cut[i] for i in ((0, 1, 3, 5, 7) if level == 1 else (1, 5, 7))]
        m = [8, 6, 4][level]
        a = np.radians(np.linspace(-108, 108, m + 1))
        P = np.array([[[at[0] + w * np.sin(q) * (1 + .12 * (np.sin(q) * x < 0) * (y > 2)) + .1 * x * smooth(y, 1, 4) * -1, y,
                        at[2] + max(h * (np.cos(q) + .309) / 1.309, 0)] for q in a] for y, w, h in cut])
        P = np.concatenate([P[:1] * [1, 1, 0] + [0, 0, FLOOR], P, P[-1:] * [1, 1, 0] + [0, 0, FLOOR]])
        ys = np.array([cut[0][0], *(c[0] for c in cut), cut[-1][0]])
        out.append(grid(P, foot, {f'foot_{s}': 1.}, us=np.linspace(0, 1, m + 1) if x > 0 else np.linspace(1, 0, m + 1), vs=(ys + 1.35) / 5.7,
                        inside=np.stack([np.full(len(ys), at[0]), ys, np.full(len(ys), FLOOR + .3)], 1)))
        # Its sole, a little proud all round.
        if level == 0:
            edge = np.array([[-1.5, 0], [-1.3, .8], [0, .98], [1.6, 1.12], [2.9, 1.36], [3.9, 1.22], [4.6, .5], [4.68, 0]])
            line = np.r_[edge, edge[::-1][1:-1] * [1, -1]]
            line = np.r_[line, line[:1]]
            P = np.array([[[at[0] + q * g, y * g + (1 - g) * 1.5, FLOOR + h] for y, q in line] for g, h in ((1, .02), (1, .28), (.8, .3))])
            sole = grid(P, foot, {f'foot_{s}': 1.}, us=np.full(len(line), .5), vs=np.array([.985, .99, 1.]), inside=[at[0], 1.5, FLOOR])
            out.append(sole)
    return out


def head(level, box, beard=0., most=9., spots=None):
    """The face and throat from ear to ear, or as far as `most` where a closed helmet hides the rest, for the plain stance.
    `spots` are the columns to one side and the rows, for a copy that has fewer. Paint by (sideways along the skin, height over the chin's joint)."""
    s = [np.array([0, .16, .34, .56, .82, 1.12, 1.5, 2.1, 2.9, 3.9]), np.array([0, .3, .75, 1.3, 2.3, 3.9]), np.array([0, .9, 3.9])][level]
    z = [np.array([4.9, 4.1, 3.45, 3.08, 2.8, 2.52, 2.26, 1.9, 1.62, 1.36, 1.18, .98, .8, .62, .4, .05, -.35, -.62, -1.4]),
         np.array([4.9, 3.7, 3.08, 2.55, 1.9, 1.45, 1.12, .78, .2, -.45, -1.4]), np.array([4.9, 3.1, 2.4, 1.4, .5, -.4, -1.4])][level]
    s, z = map(np.array, spots or (s, z))
    s = np.r_[-s[:0:-1], s]
    if most < 9:
        s, z = s[np.abs(s) <= most], z[(z < 3.6) & (z > -.4)]
    S, Z = np.meshgrid(s, z)
    P = skull(S, Z, beard)
    h = Z + HEAD_AT[2]
    w = trunk(np.where(Z < -.2, h, 16))
    return grid(P + HIPS + HEAD_AT, box, w, us=.5 + s / 7.8, vs=(4.9 - z) / 6.3, inside=np.stack([0 * z, 0 * z, z], 1) + HIPS + HEAD_AT)


def skull(s, z, beard=0., grow=0.):
    """The surface of the head from (sideways, height), from its own joint."""
    rows = np.array([(-1.6, 1.55, 1.15, 1.5), (-.62, 1.5, 1.45, 1.6), (-.35, 1.5, 2.1, 1.65), (.05, 1.55, 2.36, 1.7), (.7, 1.68, 2.42, 1.85), (1.4, 1.78, 2.42, 2.05),
                     (2.5, 1.9, 2.42, 2.35), (3.1, 1.94, 2.58, 2.45), (4.1, 1.9, 2.42, 2.45), (4.9, 1.6, 1.9, 2.1), (5.4, 1.05, 1.25, 1.45), (5.65, 0, 0, 0)])
    wide, front, back = (np.interp(z, rows[:, 0], rows[:, i]) for i in (1, 2, 3))
    a = s / 2.05
    c, q = np.cos(a), np.sin(a)
    k = (np.abs(c) ** 2.25 + np.abs(q) ** 2.25) ** (-1 / 2.25)
    x, y = wide * q * k, np.where(c > 0, front, back) * c * k
    ax = np.abs(s)
    nose = (.25 + .75 * smooth(z, 2.7, 1.5)) * smooth(z, 3.15, 2.8) * smooth(z, 1.14, 1.42)
    out = .6 * nose * bump(s, 0, .2 + .2 * nose) + .13 * bump(ax, .34, .16) * bump(z, 1.42, .2)
    out += -.34 * bump(ax, .82, .36) * bump(z, 2.55, .27) + .12 * bump(ax, .7, .5) * bump(z, 3.05, .16)
    out += .1 * bump(ax, 1.3, .4) * bump(z, 1.95, .35) - .12 * bump(ax, 1.25, .35) * bump(z, .95, .4)
    out += (.15 * bump(z, .97, .1) + .13 * bump(z, .66, .1) - .05 * bump(z, .81, .05)) * bump(s, 0, .5) + .1 * bump(z, .1, .25) * bump(s, 0, .45)
    out += beard * (.24 * smooth(z, 1.25, .5) * smooth(z, -.75, -.3) * smooth(ax, 3.1, 2.4) * (1 - .6 * bump(s, 0, .4) * bump(z, .8, .2)))
    way = unit(np.stack([x / 1.9 ** 2, y / 2.4 ** 2, 0 * x], -1))
    return np.stack([x, y + .25, z], -1) + way * (out + grow)[..., None]


def face(shade=0., beard=None, tan=SKIN):
    """The paint of a face: brows, eyes, nose, mouth and what beard he has. `shade` darkens what a brim hangs over."""
    def paint(u, v):
        s, z = (u - .5) * 7.8, 4.9 - 6.3 * v
        x, ax = s, np.abs(s)
        n = noise(5, u.shape, (9, 9)) - .5
        light = 1.03 + .1 * n - .25 * smooth(z, .1, -.5) - .16 * smooth(ax, 1.4, 2.6)
        light += .16 * bump(x, 0, .16) * smooth(z, 1.3, 1.6) * smooth(z, 3., 2.6) + .1 * bump(ax, 1.05, .35) * bump(z, 1.95, .3) + .08 * bump(z, 3.7, .5) * smooth(ax, 1.4, .6)
        light -= .3 * bump(ax, .78, .42) * bump(z, 2.62, .22) + .24 * bump(ax, .4, .13) * bump(z, 1.6, .5) + .4 * bump(z, 1.2, .08) * smooth(ax, .5, .3)
        light -= .16 * bump(ax, .72, .12) * bump(z, 1.1, .4) + .15 * bump(z, .42, .08) * smooth(ax, .6, .3)
        out = tone(tan, light)
        out = mix(out, tone((206, 116, 86), light), .4 * bump(ax, 1.1, .4) * bump(z, 1.7, .35) + .35 * bump(x, 0, .3) * bump(z, 1.4, .2))
        ear = bump(ax, 2.95, .4) * bump(z, 2.3, .6)
        out = mix(out, tone(tan, .72), .7 * ear)
        if beard:
            hair = strands(beard, u, v, 6, (13, 84))
            edge = 1.32 - .55 * bump(ax, 1.25, .5) + 1.4 * smooth(ax, 1.9, 2.5) + .1 * n
            jaw = smooth(z, edge + .12, edge - .12) * smooth(z, -.95, -.5) * smooth(ax, 3.3, 2.9) * (1 - smooth(ax, .52, .4) * smooth(z, .5, .62))
            lip = smooth(ax, .72, .6) * bump(z, 1.05, .1) ** .5
            out = mix(out, hair, .96 * np.maximum(jaw, lip))
        else:
            out = mix(out, tone((150, 112, 92), light), .34 * smooth(z, 1.25, .8) * smooth(z, -.5, -.2) * smooth(ax, 2.3, 1.8))
        out = mix(out, (150, 78, 62), .7 * smooth(ax, .52, .4) * np.maximum(bump(z, .93, .07), .85 * bump(z, .68, .09)))
        out = mix(out, (70, 30, 24), .9 * smooth(ax, .56, .44) * bump(z, .81 + .04 * ax, .05))
        # Eyes.
        ex, ez = ax - .8, z - 2.5
        lid = .108 * np.sqrt(np.clip(1 - (ex / .37) ** 2, 0, 1))
        white = smooth(np.abs(ez + .01), lid + .02, lid - .03) * (np.abs(ex) < .37)
        out = mix(out, (182, 164, 144), white)
        d = np.hypot(ex + .02, ez)
        out = mix(out, (62, 40, 26), white * smooth(d, .16, .12))
        out = mix(out, (44, 26, 20), .95 * bump(ez, lid + .03, .06) * smooth(np.abs(ex), .44, .36))
        out = mix(out, tone(tan, .62), .5 * bump(ez, -lid - .03, .04) * smooth(np.abs(ex), .4, .3))
        brow = bump(z, 3.0 + .1 * smooth(ax, .3, .9) - .14 * smooth(ax, 1., 1.5), .095) * smooth(ax, .24, .36) * smooth(ax, 1.5, 1.2)
        out = mix(out, beard or (74, 48, 32), .92 * brow)
        return out * (1 - shade * smooth(z, 2.4, 3.3))[..., None]
    return paint


def strands(colour, u, v, seed, cells):
    """Hair: fine locks over broad ones, never lighter than a warm brown of its own."""
    n = noise(seed, u.shape, cells) * .6 + noise(seed + 1, u.shape, (cells[0] * 2, cells[1] // 3)) * .4
    c = np.asarray(colour, float)
    return mix(c * .5, np.minimum(c * 1.75 + 12, 255), smooth(n, .28, .78))


def neck(level, box):
    """Throat and collar bones, for whoever shows them."""
    n = [14, 9, 6][level]
    rows = [(15.6, 1.5, 1.35, 1.5), (14.0, 1.5, 1.2, 1.6), (13.0, 1.62, 1.35, 1.75), (12.3, 2.3, 1.9, 2.1), (11.6, 3.4, 2.5, 2.6)]
    P = around(rows if level < 2 else rows[::2], n, 2.1)
    return grid(P, box, trunk(P[..., 2] - HIPS[2]), us=np.linspace(0, 1, n + 1), inside=HIPS + [0, 0, 12.8])


# --- Arms and hands, in the stance ------------------------------------------------------


def bent(man, s):
    """Shoulder, elbow, wrist, the hinge between, and which way the elbow opens."""
    a, b, c = (man.rest[B[f'{n}_{s}']] for n in ('upperarm', 'lowerarm', 'hand'))
    S, E, W = a[:3, 3], b[:3, 3], c[:3, 3]
    return S, E, W, a[:3, 0], unit((S + W) / 2 - E)


def arm(man, s, level, box, start=-1., lean=1.):
    """A bare arm with its deltoid, biceps, elbow and wrist. It goes over into the hand's own width at the wrist."""
    S, E, W, hinge, fold = bent(man, s)
    hand = man.rest[B[f'hand_{s}']][:3, :3]
    up, down = unit(E - S), unit(W - E)
    n = [10, 7, 5][level]
    #        along (0 shoulder, 1 elbow, 2 wrist), girth, how flat, how far towards the fold
    rows = [(-.2, .5, 1, 0), (-.08, 1.25, 1, 0), (.1, 1.62, 1, 0), (.28, 1.53, 1, .05), (.48, 1.42, 1, .14), (.66, 1.3, 1, .12), (.84, 1.1, 1, .02), (.95, 1.08, 1, -.06), (1.05, 1.1, 1, -.05),
            (1.16, 1.2, 1, .02), (1.3, 1.25, 1, .06), (1.48, 1.12, .96, .04), (1.7, .84, .88, 0), (1.88, .68, .78, 0), (2., .66, .72, 0), (2.08, .7, .7, 0)]
    rows = rows if level == 0 else [rows[i] for i in ((0, 2, 4, 6, 8, 10, 12, 14) if level == 1 else (0, 2, 7, 10, 14))]
    first = next(i for i, r in enumerate(rows) if r[0] >= start)
    rows = rows[first - (0 < first and rows[first][0] > start + .3):]  # A far copy has few rings: the arm must still begin within the sleeve.
    P, mids, ts = [], [], []
    for t, r, flat, aside in rows:
        r = r * lean
        bend = smooth(t, .86, 1.14)
        way = unit(up * (1 - bend) + down * bend)
        q = S + up * UPPER * min(t, 1) if t <= 1 else E + down * FORE * (t - 1)
        q = q + fold * .32 * max(0, 1 - abs(t - 1) / .22)  # The corner is rounded off.
        y = across(fold, way)
        x = np.cross(y, way)
        q = q + y * aside
        a = np.linspace(0, 2 * np.pi, n + 1)
        a[-1] = 0
        ways = np.multiply.outer(np.sin(a), x) + np.multiply.outer(np.cos(a), y)
        # The flat of the wrist lies as the hand does.
        thin = across(hand[:, 0], way)
        flat = 1 - (1 - flat) * (ways @ thin) ** 2 * 1.4
        P.append(q + ways * (r * flat * (1 + .14 * max(0, 1 - abs(t - 1) / .15) * np.maximum(-np.cos(a), 0) ** 3))[:, None])
        mids.append(q)
        ts.append(t)
    ts = np.array(ts)
    low, wrist = smooth(ts, .84, 1.16), smooth(ts, 1.9, 2.06)
    top = .75 * smooth(ts, .2, -.12)
    w = share(len(ts), {f'upperarm_{s}': (1 - low) * (1 - top), 'spine_03': (1 - low) * top, f'lowerarm_{s}': low * (1 - wrist), f'hand_{s}': low * wrist})
    return grid(np.array(P), box, np.repeat(w, n + 1, 0), vs=np.maximum(ts, 0) / 2.08, inside=np.array(mids))


def arm_paint(u, v):
    """Skin of an arm: u 0 is inside the bend, v runs from the shoulder to the wrist."""
    t, c, q = v * 2.08, np.cos(2 * np.pi * u), np.sin(2 * np.pi * u)
    n = noise(15, u.shape, (12, 6)) - .5
    light = 1. + .12 * n + .1 * c * bump(t, .5, .2) - .2 * bump(np.abs(q), .85, .2) * bump(t, .5, .22) * (c > -.5)
    light += .1 * bump(t, .15, .14) - .16 * bump(t, .33, .05) * smooth(c, .4, -.3)
    light -= .3 * bump(t, 1.0, .05) * smooth(c, .2, .8) + .12 * bump(t, .97, .07) * smooth(c, -.4, -1)
    light += .1 * bump(t, 1.28, .16) - .12 * bump(q, .55, .12) * bump(t, 1.35, .25) - .1 * bump(q, -.5, .1) * bump(t, 1.4, .25) - .12 * bump(t, 1.98, .05)
    return mix(tone(SKIN, light), tone((206, 112, 84), light), .3 * bump(t, 1., .1) * smooth(c, 0, -1))


def leg_paint(u, v):
    """Skin of a leg: u .5 is ahead, v runs from the thigh to the ankle."""
    z, c, q = -4.5 - 13.9 * v, -np.cos(2 * np.pi * u), np.sin(2 * np.pi * u)
    n = noise(16, u.shape, (14, 6)) - .5
    light = .98 + .12 * n - .25 * smooth(z, -6, -4.5)
    light += .2 * smooth(c, .5, .95) * bump(z, -9.1, .6) - .24 * smooth(c, .3, .8) * bump(z, -10.3, .3) - .14 * smooth(c, .4, .8) * bump(z, -7.7, .4)
    light += .13 * bump(c, 1, .12) * smooth(z, -10.6, -11.4) * smooth(z, -17.5, -16) - .2 * bump(np.abs(q), .8, .15) * bump(z, -13.6, 2.2) * (c < .2)
    light -= .25 * bump(z, -9.7, .35) * smooth(c, -.5, -1)
    return mix(tone(SKIN, light), tone((204, 112, 84), light), .28 * smooth(c, .5, 1) * bump(z, -9.1, .8))


def fist(man, s, level, box, rod=.5):
    """A closed hand round a rod of radius `rod`: a palm, four fingers that go round, and a thumb laid over them."""
    x = -1 if s == 'r' else 1  # The back of the hand looks away from him.
    out, bone = [], {f'hand_{s}': 1.}
    P = lambda *q: np.array([q[0] * x, q[1] + PALM, q[2]])  # noqa: E731  In the hand's frame, whose middle is the wrist.
    fr = man.rest[B[f'hand_{s}']]
    X, Z = np.array([1., 0, 0]), np.array([0, 0, 1.])
    deep = rod + .32
    rows = [(-2.0, .1, .5, .72), (-1.45, .22, .5, .86), (-.75, .42, .48, 1.12), (-.1, .62, .42, 1.25), (.38, .66, .36, 1.22)]
    rows = rows if level == 0 else rows[::2]
    n = [8, 6, 4][level]
    rings = [ring(P(q + (rod - .5), y, 0), X, Z, a, b, n, 2.4) for y, q, a, b in rows]
    out.append(grid(closed(rings, (False, True)), box, bone, us=np.linspace(0, .34, n + 1), vs=np.r_[np.linspace(0, .7, len(rows)), .75],
                    inside=np.array([P(q, y, 0) for y, q, _, _ in [*rows, rows[-1]]])))
    turns = np.radians([[152, 108, 62, 16, -30, -52], [150, 80, 10, -45], [140, 40, -40]][level])
    fingers = [(.9, .33, 1.), (.3, .35, 1.03), (-.3, .34, 1.), (-.87, .29, .94)] if level == 0 else [(0, 1.2, 1.)]
    for i, (z, thick, far) in enumerate(fingers):
        way = [P(deep * far * np.cos(a) * 1.04, deep * far * np.sin(a), z) for a in turns]
        mid = P(0, 0, z)
        rr = [ring(q, unit(q - mid), Z, .33 * (1 - .12 * k / len(way)), thick, [6, 5, 4][level], 2.2 if level == 0 else 3.5) for k, q in enumerate(way)]
        P_ = closed(rr, (False, True))
        out.append(grid(P_, box, bone, us=np.linspace(.36 + .1 * i, .455 + .1 * i, P_.shape[1]) if level == 0 else np.linspace(.36, .755, P_.shape[1]),
                        vs=np.linspace(0, 1, len(P_)), inside=np.array([*way, way[-1]])))
    if level < 2:
        way = [P(.05, -1.25, .85), P(-.5 - rod * .4, -.85, 1.2), P(-.62 - rod * .75, -.1, 1.12), P(-.3 - rod * .75, .62, .82), P(.02, .98 + rod * .3, .62)]
        way = way if level == 0 else way[::2]
        r = [.42, .45, .38, .34, .27] if level == 0 else [.45, .4, .3]
        t = tube(way, r, [6, 4][level], box, bone)
        t.v['uv'][:, 0] = np.rint((box[0] + 3 + (.79 + .2 * ((t.v['uv'][:, 0] / 65535 * SHEET[0] - box[0] - 3) / (box[2] - 6))) * (box[2] - 6)) / SHEET[0] * 65535)
        out.append(t)
    return [m.move(fr) for m in out]


def fist_paint(u, v):
    """The back of the hand, then four fingers side by side, then the thumb."""
    n = noise(17, u.shape, (10, 12)) - .5
    light = 1.02 + .12 * n - .2 * smooth(v, .1, 0) * (u < .35)
    finger = (u > .355) & (u < .765)
    t = np.where(finger, (u - .36) / .1 % 1, .5)
    edge = np.minimum(t, 1 - t)
    light = np.where(finger, 1.04 + .1 * n - .42 * smooth(edge, .16, .02) - .22 * bump(v, .33, .035) - .2 * bump(v, .63, .035) + .12 * bump(v, .16, .1), light)
    light = np.where(u > .78, 1.04 + .1 * n - .2 * bump(v, .62, .05) - .2 * smooth(v, .12, 0), light)
    out = tone(SKIN, light)
    out = mix(out, tone((212, 118, 90), light), .3 * bump(v, .12, .1) * finger + .2 * (u > .78) * smooth(v, .6, 1))
    nail = (u > .82) & (u < .95) & (v > .84) & (v < .95)
    return np.where(nail[..., None], tone((226, 176, 146), light), out)


# --- Paint ---------------------------------------------------------------------------


SHEET, FINE = np.array([1536, 1024]), 1.2  # And how many pixels a patch has for each one asked for.


def noise(seed, shape, cells):
    rng = np.random.default_rng(seed)
    small = rng.random((cells[0] + 1, cells[1] + 1))
    small[:, -1] = small[:, 0]
    y, x = (np.linspace(0, c - 1e-6, s) for c, s in zip(cells, shape))
    i, j = y.astype(int), x.astype(int)
    s, t = (y - i)[:, None], (x - j)[None]
    s, t = s * s * (3 - 2 * s), t * t * (3 - 2 * t)
    return ((small[i][:, j] * (1 - t) + small[i][:, j + 1] * t) * (1 - s) +
            (small[i + 1][:, j] * (1 - t) + small[i + 1][:, j + 1] * t) * s)


def tone(colour, light):
    """A paint made lighter towards white and darker towards its own deep shade."""
    c, k = np.asarray(colour, float), np.asarray(light, float)[..., None]
    return np.where(k > 1, c + (255 - c) * (1 - np.exp(-(k - 1) * .9)), c * np.maximum(k, 0) ** np.array([.92, 1.04, 1.1]))


def mix(a, b, t):
    t = np.asarray(t, float)[..., None]
    return a * (1 - t) + np.asarray(b, float) * t


class Sheet:
    """The picture. Each patch is named and painted once, and used by all three copies."""

    def __init__(self):
        self.rgb = np.zeros((SHEET[1], SHEET[0], 3)) + (120, 100, 78)
        self.free, self.boxes = [(0, 0, *SHEET)], {}

    def room(self, w, h):
        fits = [(min(q[2] - w, q[3] - h), k) for k, q in enumerate(self.free) if w <= q[2] and h <= q[3]]
        if not fits:
            raise SystemExit(f'no room for {w} x {h} in {self.free}')
        x, y, wide, high = self.free.pop(min(fits)[1])
        if wide - w > high - h:
            self.free += [(x + w, y, wide - w, high), (x, y + h, w, high - h)]
        else:
            self.free += [(x, y + h, wide, high - h), (x + w, y, wide - w, h)]
        return x, y, w, h

    def patch(self, name, w=0, h=0, paint=None):
        """`paint` takes u and v from 0 to 1, and gives colours."""
        if name not in self.boxes:
            x, y, w, h = self.boxes[name] = self.room(round(w * FINE), round(h * FINE))
            v, u = np.mgrid[0:h, 0:w].astype(float)
            u, v = np.clip((u + .5 - 3) / (w - 6), 0, 1), np.clip((v + .5 - 3) / (h - 6), 0, 1)
            self.rgb[y:y + h, x:x + w] = np.clip(paint(u, v), 0, 255)
        return self.boxes[name]


# --- The pack --------------------------------------------------------------------------


def stone(sheet):
    """The base he stands on, from an old pack: its three copies, and its paint."""
    read = lambda f: subprocess.check_output(['git', 'show', f'{STONE}:assets/tabletop/unit-legionary/{f}'], cwd=ROOT)  # noqa: E731
    m = json.loads(read('manifest.json'))
    v, f, h = np.frombuffer(read('mesh.v'), CORNER), np.frombuffer(read('mesh.i'), '<u2').astype(int), np.frombuffer(read('skin.v'), 'u1').reshape(-1, 8)
    old = np.asarray(Image.open(io.BytesIO(read('paint.webp'))).convert('RGB')).astype(float)
    size, out = np.array(old.shape[1::-1]), []
    for row in m['models']['legionary']['levels']:
        (a, n), (b, k) = row['corners'], row['indices']
        t = f[b:b + k].reshape(-1, 3)
        t = t[(h[a:a + n][t, 0] == 0).all(1) & (h[a:a + n][t, 4] == 255).all(1)]
        used, t = np.unique(t, return_inverse=True)
        out.append(Mesh(v[a:a + n][used].copy(), t.reshape(-1, 3), share(len(used), {'base': 1.})))
    spots = np.concatenate([q.v['uv'] for q in out]) / 65535 * size
    low, high = np.floor(spots.min(0)).astype(int) - 2, np.ceil(spots.max(0)).astype(int) + 2
    x, y, w, hi = sheet.room(*(high - low))
    sheet.rgb[y:y + hi, x:x + w] = old[low[1]:high[1], low[0]:high[0]]
    for q in out:
        q.v['uv'] = np.rint((q.v['uv'] / 65535 * size - low + [x, y]) / SHEET * 65535)
    return out, m['base']


def set_up(man, meshes):
    """Carry what was made standing straight into his stance."""
    m = man.rest @ np.linalg.inv(man.plain)
    m = np.concatenate([m, np.tile(np.eye(4), (MOST - len(m), 1, 1))])
    for q in meshes:
        t = np.einsum('ij,jkl->ikl', q.w, m)
        q.v['p'] = np.einsum('ikl,il->ik', t[:, :3, :3], q.v['p'].astype(float)) + t[:, :3, 3]
        q.v['n'][:, :3] = np.rint(127 * unit(np.einsum('ikl,il->ik', np.linalg.inv(t[:, :3, :3]).transpose(0, 2, 1), q.v['n'][:, :3] / 127.)))
    return meshes


def sky(level, blocks, least=.3):
    """How much of the sky each corner sees, from the nearest copy's own shape: 60 looks at it from all round."""
    s = np.array([(i, j, 5 - i - j) for i in range(6) for j in range(6 - i)]) / 5
    cloud = np.concatenate([(s @ m.v['p'][m.f].astype(float)).reshape(-1, 3) for m in blocks])
    p = np.concatenate([m.v['p'] for m in level]).astype(float)
    n = np.concatenate([m.v['n'][:, :3] for m in level]) / 127.
    k = np.arange(60) + .5
    z, a = 1 - 1.15 * k / 60, k * 2.39996
    ways = np.stack([np.sqrt(1 - z ** 2) * np.cos(a), np.sqrt(1 - z ** 2) * np.sin(a), z], 1)
    seen, total = np.zeros(len(p)), np.zeros(len(p))
    cell = .42
    for d in ways:
        x = across(np.array([.31, .77, .55]), d)
        y = np.cross(d, x)
        q, spot = cloud, p + n * .45
        i = np.floor(np.stack([q @ x, q @ y], 1) / cell).astype(int) + 200
        depth = np.full((400, 400), -1e9)
        np.maximum.at(depth, (i[:, 0], i[:, 1]), q @ d)
        j = np.floor(np.stack([spot @ x, spot @ y], 1) / cell).astype(int) + 200
        w = np.maximum(n @ d, 0) + .05
        seen += w * (depth[j[:, 0], j[:, 1]] < spot @ d + .75)
        total += w
    open_ = np.rint(127 * (least + (1 - least) * np.clip(seen / total * 1.12, 0, 1) ** .9)).astype(int)
    at = np.cumsum([0] + [len(m.v) for m in level])
    for m, a, b in zip(level, at, at[1:]):
        m.v['n'][:, 3] = open_[a:b]


def quantised(w):
    who = np.argsort(-w.round(6), 1, kind='stable')[:, :4]
    s = np.take_along_axis(w, who, 1)
    s = np.floor(255 * s / s.sum(1, keepdims=True) + 1e-6)
    s[:, 0] += 255 - s.sum(1)
    return np.concatenate([np.where(s > 0, who, 0), s], 1).astype('u1')


def write(name, folder, man, sheet, levels, base, clips, turn=0., bones=21, quality=90, gait=None):
    """`levels` are lists of meshes. `clips` are (name, rows, what the list says of it). `gait` says how he walks (`march::Gait`)."""
    files, rows, corners, indices = {k: b'' for k in ('mesh.v', 'mesh.i', 'skin.v')}, [], 0, 0
    for meshes in levels:
        n = sum(len(m.v) for m in meshes)
        at = np.cumsum([0] + [len(m.v) for m in meshes])
        f = np.concatenate([m.f + k for m, k in zip(meshes, at)])
        rows.append({'corners': [corners, n], 'indices': [indices, int(f.size)]})
        corners, indices = corners + n, indices + int(f.size)
        files['mesh.v'] += b''.join(m.v.tobytes() for m in meshes)
        files['skin.v'] += b''.join(quantised(m.w).tobytes() for m in meshes)
        files['mesh.i'] += f.astype('<u2').tobytes()
    poses, listed = [np.tile(np.eye(3, 4), (1, bones, 1, 1))], {}
    for clip, made, more in clips:
        listed[clip] = {'first': sum(map(len, poses)), 'count': len(made)} | more
        poses.append(made)
    poses = np.concatenate(poses)
    picture = io.BytesIO()
    Image.fromarray(np.rint(sheet.rgb).clip(0, 255).astype('u1')).save(picture, 'WEBP', quality=quality, method=6)
    files |= {'poses.f32': poses.astype('<f4').tobytes(), 'paint.webp': picture.getvalue()}
    p = np.frombuffer(files['mesh.v'], CORNER)['p']
    out = {'base': base | {'rest': turn}, 'bones': bones, 'clips': listed, 'format': 1, 'poses': len(poses),
           'models': {name: {'high': round(float(p[:, 2].max()), 3), 'levels': rows, 'radius': round(float(np.hypot(p[:, 0], p[:, 1]).max()), 3)}},
           'paint': {'quality': quality, 'size': SHEET.tolist()}, 'sha256': {k: hashlib.sha256(d).hexdigest() for k, d in files.items()}}
    if gait:
        out['gait'] = gait
    files['manifest.json'] = (json.dumps(out, sort_keys=True) + '\n').encode()
    for k, d in files.items():
        (folder / k).write_bytes(d)
    poses, out = idle.made(folder, name)
    files['poses.f32'], files['manifest.json'] = poses.tobytes(), (json.dumps(out, sort_keys=True) + '\n').encode()
    for k in ('poses.f32', 'manifest.json'):
        (folder / k).write_bytes(files[k])
    print(name, [r['indices'][1] // 3 for r in rows], 'triangles', [r['corners'][1] for r in rows], 'corners', sum(map(len, files.values())), 'bytes')
    return files
