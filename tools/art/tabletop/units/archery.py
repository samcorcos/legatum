"""The arms, hands, string and arrow of the 3D map's archers, and how they shoot, walk and fall. archers.py uses it.

An archer aims along +y with his chest to -x, so his right side is -x and his left +x. All of it is worked out from a few places:
where he holds the bow (`grip`), where the string is drawn to (`nock`), the bow's two tips, and his joints.

Shooting follows the five points of R. Ascham's Toxophilus (1545): standing, nocking, drawing, holding and loosing."""
import numpy as np
from idle import BONES, about, at, onto, turned

B = {b: i for i, b in enumerate(BONES)}
BOW, TOP, LOW, UPPER, LOWER, ARROW = 19, 20, 21, 22, 23, 24
SPINE = 'spine_01', 'spine_02', 'spine_03'
X, Y, Z = np.eye(3)
GONE = 1e-3


def unit(v):
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-9)


# --- Movement --------------------------------------------------------------------

def smooth(times, values, t):
    """A curve through the keys that never swings past one: it comes to rest wherever a channel turns back."""
    x, y = np.asarray(times, float), np.asarray(values, float).reshape(len(times), -1)
    h, d = np.diff(x), np.diff(y, axis=0) / np.diff(x)[:, None]
    m = np.zeros_like(y)
    w1, w2 = (2 * h[1:] + h[:-1])[:, None], (h[1:] + 2 * h[:-1])[:, None]
    same = d[:-1] * d[1:] > 0
    m[1:-1][same] = ((w1 + w2) / (w1 / np.where(same, d[:-1], 1) + w2 / np.where(same, d[1:], 1)))[same]
    i = int(np.clip(np.searchsorted(x, t, 'right') - 1, 0, len(h) - 1))
    s = np.clip((t - x[i]) / h[i], 0, 1)
    return ((1 + 2 * s) * (1 - s) ** 2 * y[i] + s * (1 - s) ** 2 * h[i] * m[i] + s * s * (3 - 2 * s) * y[i + 1] + s * s * (s - 1) * h[i] * m[i + 1])


# Each channel at rest. Places are counted from where the thing is at rest; turns are in degrees about x, y and z.
REST = dict(hips=(0, 0, 0), lean=(0, 0, 0), waist=(0, 0, 0), head=(0, 0, 0), grip=(0, 0, 0), bow=(0, 0, 0), slip=(0, 0, 0), hand=(0, 0, 0),
            turn=(0, 0, 0), held=1., out=0., foot_l=(0, 0, 0), foot_r=(0, 0, 0), step_l=(0, 0, 0), step_r=(0, 0, 0))


class Archer:
    def __init__(self, J, grip, nock, tips, hinges, along):
        """`along` is where the arrow lies against the bow."""
        self.J, self.grip, self.nock, self.tips, self.hinges, self.along = J, grip, nock, tips, hinges, along
        self.up = unit(tips[0] - tips[1])
        ahead = grip - nock
        self.ahead = unit(ahead - self.up * (ahead @ self.up))
        self.axis = np.cross(self.up, self.ahead)
        self.string = np.array([np.linalg.norm(t - nock) for t in tips])
        self.aim = unit(along - nock)
        # The elbows' own sides, square to the lines from shoulder to wrist.
        self.pole, self.knee = {}, {}
        for s in 'lr':
            a, b, c = (J[f'{n}_{s}'] for n in ('thigh', 'calf', 'foot'))
            self.knee[s] = unit((b - a) - unit(c - a) * ((b - a) @ unit(c - a)))
            a, b, c = (J[f'{n}_{s}'] for n in ('upperarm', 'lowerarm', 'hand'))
            self.pole[s] = unit((b - a) - unit(c - a) * ((b - a) @ unit(c - a)))
        self.slack = self.bent(None)

    # The bow

    def tip(self, bend):
        """Both tips in the bow's own rest, its limbs turned by so much from full draw."""
        return [at(self.limb(k, bend), self.tips[k]) for k in (0, 1)]

    def limb(self, k, bend):
        r = turned((1, -1)[k] * bend * self.axis)
        return about(r, self.hinges[k], self.hinges[k])

    def bent(self, place):
        """How far the limbs turn for a string of its own length that is held at `place`, or that nobody holds."""
        def long(bend):
            t = self.tip(bend)
            return np.linalg.norm(t[0] - t[1]) if place is None else sum(np.linalg.norm(x - place) for x in t)
        lo, hi = -.6, .75
        # Its tips part as the bow straightens.
        for _ in range(50):
            mid = (lo + hi) / 2
            lo, hi = (mid, hi) if long(mid) < self.string.sum() else (lo, mid)
        return (lo + hi) / 2

    def straight(self, bow, shake=0.):
        """The nocking place on a string that nobody holds."""
        t = self.tip(self.slack)
        return at(bow, t[1] + (t[0] - t[1]) * self.string[1] / self.string.sum() + shake * self.ahead)

    def strung(self, m, bow, place):
        """The bow, its limbs and both halves of the string, for a string that is at `place` on the board."""
        inside = np.linalg.solve(bow[:, :3], place - bow[:, 3])
        bend = self.bent(inside)
        m[BOW] = bow
        for k, (limb, half) in enumerate(((TOP, UPPER), (LOW, LOWER))):
            own = self.limb(k, bend)
            m[limb] = np.c_[bow[:, :3] @ own[:, :3], at(bow, own[:, 3])]
            old, new = self.tips[k] - self.nock, at(m[limb], self.tips[k]) - place
            r = onto(unit(old), unit(new))
            long = np.eye(3) + (np.linalg.norm(new) / np.linalg.norm(old) - 1) * np.outer(unit(old), unit(old))
            m[half] = about(r @ long, self.nock, place)

    # The body

    def trunk(self, k):
        J, m = self.J, {}
        lean = turned(np.radians(k['lean']))
        m['pelvis'] = about(lean, J['pelvis'], J['pelvis'] + k['hips'])
        r, last = lean, 'pelvis'
        for b in SPINE:
            r = turned(np.radians(np.asarray(k['waist'])) / 3) @ r
            m[b] = about(r, J[b], at(m[last], J[b]))
            last = b
        face = turned(np.radians(k['head']))
        u, _, v = np.linalg.svd(r + face)
        m['neck_01'] = about(u @ v, J['neck_01'], at(m[last], J['neck_01']))
        m['Head'] = about(face, J['Head'], at(m['neck_01'], J['Head']))
        return m

    def arm(self, m, s, hand, pole, roll=.5):
        """Shoulder to wrist. Both bones turn with the plane of the elbow, as a hinge does, and the forearm rolls part of the
        way with the hand. Gives back the hand, drawn in by what a short arm lacks."""
        J, (a, b, c) = self.J, (f'{n}_{s}' for n in ('upperarm', 'lowerarm', 'hand'))
        chest = m['spine_03']
        start, goal = at(chest, J[a]), at(hand, J[c])
        one, two = np.linalg.norm(J[b] - J[a]), np.linalg.norm(J[c] - J[b])
        far = np.linalg.norm(goal - start)
        most = (one + two) * .998
        if far > most:
            hand = hand + np.c_[np.zeros((3, 3)), (start - goal) / far * (far - most)]
            goal, far = at(hand, J[c]), most
        along = (goal - start) / far
        x = (one ** 2 - two ** 2 + far ** 2) / (2 * far)
        side = unit(pole - along * (along @ pole))
        elbow = start + along * x + side * np.sqrt(max(one ** 2 - x ** 2, 0))
        square = lambda u, v: np.stack([unit(u), unit(np.cross(u, v)), np.cross(unit(u), unit(np.cross(u, v)))], 1)  # noqa: E731
        was, now = (J[b] - J[a], J[c] - J[b]), (elbow - start, goal - elbow)
        upper = square(now[0], now[1]) @ square(*was).T
        lower = square(now[1], -now[0]) @ square(was[1], -was[0]).T
        # What is left between forearm and hand, about the forearm.
        d, axis = hand[:, :3] @ lower.T, unit(now[1])
        twist = 2 * np.arctan2(np.array([d[2, 1] - d[1, 2], d[0, 2] - d[2, 0], d[1, 0] - d[0, 1]]) @ axis / 2, 1 + (np.trace(d) - 1) / 2)
        lower = turned(axis * twist * roll) @ lower
        m[a], m[b], m[c] = about(upper, J[a], start), about(lower, J[b], elbow), hand

    def leg(self, hips, s, foot, side):
        """Hip to ankle, with the knee to the side it is given."""
        J, (a, b, c) = self.J, (f'{n}_{s}' for n in ('thigh', 'calf', 'foot'))
        start, goal = at(hips, J[a]), at(foot, J[c])
        one, two, far = np.linalg.norm(J[b] - J[a]), np.linalg.norm(J[c] - J[b]), np.linalg.norm(goal - start)
        if far > one + two:
            raise ValueError(f'{c} is out of reach')
        along = (goal - start) / far
        x = (one ** 2 - two ** 2 + far ** 2) / (2 * far)
        knee = start + along * x + unit(side - along * (along @ side)) * np.sqrt(max(one ** 2 - x ** 2, 0))
        r = hips[:, :3]
        return {n: about(onto(r @ (J[q] - J[p]), t - f) @ r, J[p], f) for n, p, q, f, t in ((a, a, b, start, knee), (b, b, c, knee, goal))}

    def row(self, k, arrow=None, trunk=None, shake=0., legs=True):
        """One pose. `arrow` is None on the string, a direction in the drawing hand, or False out of sight."""
        J, out = self.J, np.tile(np.eye(3, 4), (25, 1, 1))
        k = REST | k
        m = dict(trunk) if trunk else self.trunk(k)
        if legs:
            ends = {s: about(turned(np.radians(k[f'step_{s}'])), J[f'foot_{s}'], J[f'foot_{s}'] + k[f'foot_{s}']) for s in 'lr'}
            for _ in range(200):  # Hips that shift want longer legs, so he stands lower.
                try:
                    for s in 'lr':
                        m |= self.leg(m['pelvis'], s, ends[s], k.get(f'knee_{s}', self.knee[s]))
                    break
                except ValueError:
                    for b in ('pelvis', *SPINE, 'neck_01', 'Head'):
                        m[b] = m[b] - np.c_[np.zeros((3, 3)), .05 * Z]
            m |= {f'foot_{s}': ends[s] for s in 'lr'}
        left = about(turned(np.radians(k['bow'])), self.grip, self.grip + k['grip'])
        bow = about(turned(np.radians(k['slip'])) @ left[:, :3], self.grip, at(left, self.grip))
        self.arm(m, 'l', left, k.get('pole_l', self.pole['l']))
        if m['hand_l'] is not left:  # The arm was too short.
            bow = bow + np.c_[np.zeros((3, 3)), m['hand_l'][:, 3] - left[:, 3]]
        right = about(turned(np.radians(k['turn'])), self.nock, self.nock + k['hand'])
        self.arm(m, 'r', right, k.get('pole_r', self.pole['r']))
        place = at(m['hand_r'], self.nock)
        loose = self.straight(bow, shake)
        for b, v in m.items():
            out[B[b]] = v
        held = k['held']
        self.strung(out, bow, place * held + loose * (1 - held))
        if arrow is False:
            out[ARROW] = about(np.eye(3) * GONE, self.nock, place)
        else:
            rest = unit(at(bow, self.along) - place)
            to = rest if arrow is None else unit(arrow * (1 - k['out']) + rest * k['out'])
            out[ARROW] = about(onto(self.aim, to), self.nock, place)
        return out

    def track(self, keys, t):
        """The channels at one moment, from [(time, {channel: value})]. A channel that a key leaves out is not held there."""
        out = {}
        for name in {n for _, k in keys for n in k}:
            there = [(x, k[name]) for x, k in keys if name in k]
            if len(there) == 1:
                out[name] = np.asarray(there[0][1], float)
            else:
                v = smooth(*zip(*there), t)
                out[name] = v if np.ndim(there[0][1]) else float(v[0])
        return out


# --- Shape -----------------------------------------------------------------------

def loft(centres, ones, twos, rings, holds, box, sheet, shade=120, ends=(True, True), wrap=1.):
    """A closed skin over cross-sections. `rings` has, for each, its points as shares of the two half axes; `holds` its bones and shares.
    `box` is its place on the sheet: once round is its width, and from end to end its height."""
    centres, ones, twos = (np.asarray(v, float) for v in (centres, ones, twos))
    n, k = len(centres), rings.shape[1]
    rings = np.concatenate([rings, rings[:, :1]], 1)
    p = centres[:, None] + rings[..., :1] * ones[:, None] + rings[..., 1:] * twos[:, None]
    far = np.r_[0, np.linalg.norm(np.diff(centres, axis=0), axis=1).cumsum()]
    x, y, w, h = box
    v = np.stack(np.meshgrid(x + 1.5 + (w - 3) * np.linspace(0, wrap, k + 1), y + 1.5 + (h - 3) * far / far[-1]), -1) / sheet
    q = np.arange(n * (k + 1)).reshape(n, -1)
    f = [np.c_[q[:-1, :-1].ravel(), q[:-1, 1:].ravel(), q[1:, 1:].ravel()], np.c_[q[:-1, :-1].ravel(), q[1:, 1:].ravel(), q[1:, :-1].ravel()]]
    for e, on in zip((0, n - 1), ends):
        if on:
            fan = np.array([[q[e, 0], q[e, j], q[e, j + 1]] for j in range(1, k - 1)])
            f.append(fan if e else fan[:, ::-1])
    f = np.concatenate(f)
    p, v = p.reshape(-1, 3), v.reshape(-1, 2)
    a, b, c = (p[f[:, j]] for j in range(3))
    # The board's axes are left-handed: a face seen from outside goes round the other way.
    if (np.cross(a, b) * c).sum() - (np.cross(b - a, c - a) * p.mean(0)).sum() > 0:
        f = f[:, ::-1]
    h = np.zeros((n, 8), int)
    for i, hold in enumerate(holds):
        for j, (bone, share) in enumerate(hold):
            h[i, j], h[i, 4 + j] = bone, round(255 * share)
        h[i, 4] += 255 - h[i, 4:].sum()
    shade = np.repeat(np.broadcast_to(shade, n), k + 1)
    return p, v, f, np.repeat(h, k + 1, 0), shade


def circle(k, start=0.):
    a = start + np.arange(k) / k * 2 * np.pi
    return np.stack([np.cos(a), np.sin(a)], 1)


def bow_hand(level):
    """The left hand round a bow: palm behind it and to its left, fingers round the front, thumb on the right. In the bow's own frame:
    x to the archer's left, y ahead, z up, from the middle of the hand. Gives (centres, ones, twos, rings, patch)."""
    out = []
    g = .5
    # Knuckles stand out ahead of the bow on the left.
    around = lambda deg, r, z: np.array([np.sin(np.radians(deg)) * r, -np.cos(np.radians(deg)) * r, z])  # noqa: E731
    n = (4, 3, 2)[level]
    k = (6, 4, 4)[level]
    fingers = [(.80, .30, 0), (.25, .32, 8), (-.31, .31, 4), (-.84, .27, -6)] if level == 0 else [(.52, .55, 4), (-.55, .53, 0)] if level == 1 else [(0, 1.05, 0)]
    for z, r, more in fingers:
        a = np.linspace(96, 292 + more, n + 1)
        thick = min(r, .31) * np.linspace(1.04, .82, n + 1)
        far = g + .06 + thick
        c = np.stack([around(d, q, z - .10 * i) for i, (d, q) in enumerate(zip(a, far))])
        ones = np.stack([around(d, t, 0) for d, t in zip(a, thick)])
        out.append((c, ones, np.outer(np.linspace(1, .88, n + 1) * r, Z), np.tile(circle(k, np.pi / 4 if k == 4 else 0), (n + 1, 1, 1)), 'finger'))
    # The back of the hand, from the wrist to the knuckles.
    c = np.array([[.80, -2.35, .02], [.98, -1.55, .02], [1.06, -.75, 0], [.98, .02, -.02]])
    ones = np.array([[.52, .1, 0], [.56, .04, 0], [.50, -.03, 0], [.34, -.12, 0]])
    twos = np.outer([.60, .92, 1.12, 1.10], Z) + np.outer([0, .02, .06, .1], Y)
    k = (10, 6, 5)[level]
    pick = slice(None) if level < 2 else [0, 2, 3]
    out.append((c[pick], ones[pick], twos[pick], np.tile(circle(k), (len(c[pick]), 1, 1)), 'palm'))
    # The thumb crosses behind the bow and lies along its right side.
    c = np.array([[.72, -1.55, .55], [.18, -1.12, .80], [-.48, -.72, .86], [-.86, -.08, .82], [-.84, .40, .78]])
    r = np.array([.40, .38, .33, .29, .20])
    k = (6, 4, 3)[level]
    pick = slice(None) if level == 0 else [0, 2, 4]
    ahead = unit(np.gradient(c, axis=0))
    side = unit(np.cross(ahead, Z))
    out.append((c[pick], (side * r[:, None])[pick], (np.cross(side, ahead) * r[:, None])[pick], np.tile(circle(k), (len(c[pick]), 1, 1)), 'finger'))
    return out


def string_hand(level):
    """The right hand with three fingers hooked round the string, one above the arrow and two below. The same frame, from the nock:
    x to his left, so the back of the hand is at -x."""
    out = []
    k = (6, 4, 4)[level]
    fingers = [(.46, .28, 0.), (-.36, .29, .04), (-.93, .27, 0.)] if level == 0 else [(.46, .30, 0), (-.62, .55, 0)] if level == 1 else [(-.2, .95, 0)]
    for z, r, more in fingers:
        thick = min(r, .29)
        c = np.array([[-.40, -1.75, 0], [-.66, -.95, 0], [-.62, -.18, 0], [-.22, .38 + more, 0], [.30, .26 + more, 0], [.46, -.12, 0]])
        c[:, 2] = z * np.linspace(1.02, .97, 6)
        w = np.array([1.05, 1., 1.04, .96, .90, .62])
        if level:
            c, w = c[[0, 2, 3, 5]], w[[0, 2, 3, 5]]
        ahead = unit(np.gradient(c, axis=0))
        ones = np.cross(Z, ahead) * (thick * w)[:, None]
        out.append((c, ones, np.outer(r * w, Z), np.tile(circle(k, np.pi / 4 if k == 4 else 0), (len(c), 1, 1)), 'finger'))
    if level == 0:  # The little finger lies in the palm.
        c = np.array([[-.34, -1.75, -1.40], [-.52, -1.05, -1.46], [-.20, -.62, -1.46], [.26, -.92, -1.40]])
        w = np.array([.26, .25, .24, .17])
        ahead = unit(np.gradient(c, axis=0))
        out.append((c, np.cross(Z, ahead) * w[:, None], np.outer(w, Z), np.tile(circle(5), (4, 1, 1)), 'finger'))
    c = np.array([[-.12, -3.62, -.16], [-.20, -3.0, -.18], [-.30, -2.3, -.24], [-.36, -1.55, -.26]])
    ones = np.array([[.46, -.05, 0], [.48, -.04, 0], [.46, -.03, 0], [.33, -.02, 0]])
    twos = np.outer([.58, .82, 1.08, 1.16], Z)
    k = (10, 6, 5)[level]
    pick = slice(None) if level < 2 else [0, 2, 3]
    out.append((c[pick], ones[pick], twos[pick], np.tile(circle(k), (len(c[pick]), 1, 1)), 'palm'))
    c = np.array([[.02, -3.0, .34], [.34, -2.35, .52], [.50, -1.65, .36], [.36, -1.05, .10]])
    r = np.array([.40, .36, .30, .20])
    k = (6, 4, 3)[level]
    pick = slice(None) if level == 0 else [0, 1, 3]
    ahead = unit(np.gradient(c, axis=0))
    side = unit(np.cross(ahead, Z))
    out.append((c[pick], (side * r[:, None])[pick], (np.cross(side, ahead) * r[:, None])[pick], np.tile(circle(k), (len(c[pick]), 1, 1)), 'finger'))
    return out


WRIST = {'l': np.array([.80, -2.35, .02]), 'r': np.array([-.12, -3.62, -.16])}


def limb(start, bend, end, one, two, rows, inner=None):
    """Cross-sections down an arm. `rows` lists (which bone, how far along it, half width across the elbow's hinge, half width in the
    bend's plane, holds). A row on the elbow itself is ('e', out, in, half width along the hinge, holds). Gives what `loft` wants but the
    points round each ring, with the outside of the elbow at angle 0."""
    u, f = unit(bend - start), unit(end - bend)
    hinge = unit(np.cross(u, f))
    out = unit(u - f)  # Where the elbow points.
    c, a, b, h = [], [], [], []
    for kind, s, wide, deep, hold in rows:
        if kind == 'e':
            c.append(bend + out * (s - wide) / 2)
            a.append(out * (s + wide) / 2)
            b.append(hinge * deep)
        else:
            d, p, q = (u, start, bend) if kind == 'u' else (f, bend, end)
            side = unit(out - d * (out @ d))
            c.append(p + (q - p) * s)
            a.append(side * deep)
            b.append(hinge * wide)
        h.append(hold)
    return np.array(c), np.array(a), np.array(b), h
