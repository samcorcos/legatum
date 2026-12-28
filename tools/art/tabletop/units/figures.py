"""What peoples.py builds its figures from: arms and closed hands made to measure, and a skeleton that is posed by hand.

An arm is one skin over rings from the shoulder to the wrist, so the elbow has rings of its own to bend on. A hand is a palm, four
fingers and a thumb closed round what it holds. `Rig` turns a few numbers a row, where the hips are, where the chest and the head look,
where each foot and each hand is, into a row of poses; `track` runs a smooth curve through the key ones.

Units are map units: x to his left, y ahead, z up. Angles are in degrees: yaw to his left, pitch forward, roll to his left."""
import numpy as np

from idle import BONES, about, at, onto, turned

B = {b: i for i, b in enumerate(BONES)}
CORNER = np.dtype([('p', '<f4', 3), ('n', 'i1', 3), ('o', 'i1'), ('uv', '<u2', 2), ('extra', 'u1', 4)])
SHEET = np.array([1536, 1024])


def unit(v):
    v = np.asarray(v, float)
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-9)


def step(a, b, x):
    t = np.clip((np.asarray(x, float) - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def euler(yaw, pitch=0., roll=0.):
    a, b, c = np.radians([yaw, pitch, roll])
    return turned(np.array([0, 0, -a])) @ turned(np.array([-b, 0, 0])) @ turned(np.array([0, c, 0]))


def vector(r):
    """A rotation as its axis times its angle."""
    w = np.array([r[2, 1] - r[1, 2], r[0, 2] - r[2, 0], r[1, 0] - r[0, 1]])
    size = np.linalg.norm(w)
    return w / max(size, 1e-12) * np.arctan2(size, np.trace(r) - 1)


def part_way(a, b, t):
    return turned(vector(b @ a.T) * t) @ a


def square(along, side):
    """A frame with its first axis along one direction and its second as near to another as can be."""
    x = unit(along)
    y = unit(side - x * (x @ side))
    return np.stack([x, y, np.cross(x, y)], 1)


def track(keys, count):
    """A curve through {row: values} for rows 0 to count - 1. It never swings past a key."""
    x = np.array(sorted(keys), float)
    y = np.array([np.atleast_1d(np.asarray(keys[k], float)) for k in sorted(keys)])
    h, d = np.diff(x)[:, None], np.diff(y, axis=0) / np.diff(x)[:, None]
    m = np.zeros_like(y)
    if len(x) > 2:
        w1, w2 = 2 * h[1:] + h[:-1], h[1:] + 2 * h[:-1]
        same = d[1:] * d[:-1] > 0
        safe = np.where(same, d[1:] * d[:-1], 1)
        m[1:-1] = np.where(same, (w1 + w2) * safe / np.where(same, w1 * d[1:] + w2 * d[:-1], 1), 0)
    t = np.clip(np.arange(count, dtype=float), x[0], x[-1])
    i = np.clip(np.searchsorted(x, t, side='right') - 1, 0, len(x) - 2)
    s = ((t - x[i]) / (x[i + 1] - x[i]))[:, None]
    return ((1 + 2 * s) * (1 - s) ** 2 * y[i] + s * (1 - s) ** 2 * h[i] * m[i]
            + s ** 2 * (3 - 2 * s) * y[i + 1] + s ** 2 * (s - 1) * h[i] * m[i + 1])


# --- Skins ------------------------------------------------------------------------------------------------------------


def hold(*shares):
    """Eight bytes of a corner: up to four (bone, share), shares adding to one."""
    shares = sorted(((b, s) for b, s in shares if s > .002), key=lambda q: -q[1])[:4]
    whole = sum(s for _, s in shares)
    out = np.zeros(8, 'u1')
    parts = [int(round(255 * s / whole)) for _, s in shares]
    parts[0] += 255 - sum(parts)
    for k, ((b, _), s) in enumerate(zip(shares, parts)):
        out[k], out[4 + k] = b, s
    return out


class Arm:
    """One arm of a figure at rest: `J` are its joints, `s` its side."""

    def __init__(self, J, s):
        self.s, self.a, self.e, self.w = s, J[f'upperarm_{s}'], J[f'lowerarm_{s}'], J[f'hand_{s}']
        self.bones = B[f'upperarm_{s}'], B[f'lowerarm_{s}'], B[f'hand_{s}']
        self.across = unit(np.cross(self.e - self.a, self.w - self.e))
        self.one, self.two = np.linalg.norm(self.e - self.a), np.linalg.norm(self.w - self.e)

    def spot(self, t):
        """A place on the arm's middle line and the way it runs: 0 at the shoulder, 1 at the elbow, 2 at the wrist. The bend is round."""
        up, low, r = unit(self.e - self.a), unit(self.w - self.e), .17
        line = lambda q: self.a + (self.e - self.a) * q if q <= 1 else self.e + (self.w - self.e) * (q - 1)  # noqa: E731
        if abs(t - 1) >= r:
            return line(t), up if t < 1 else low
        q = (t - 1 + r) / (2 * r)
        p, c, z = line(1 - r), self.e, line(1 + r)
        return (1 - q) ** 2 * p + 2 * q * (1 - q) * c + q ** 2 * z, unit(up * (1 - q) + low * q)

    def share(self, t):
        """What a place on it hangs on."""
        up, low, hand = self.bones
        chest = .8 * (1 - step(-.12, .34, t))
        elbow = float(step(.76, 1.24, t))
        wrist = .55 * float(step(1.72, 2.05, t))
        return hold((4, chest), (up, (1 - chest) * (1 - elbow)), (low, elbow * (1 - wrist)), (hand, elbow * wrist))

    def ring(self, t, wide, deep, inward, sides, turn=0.):
        """`wide` across the plane the arm bends in, `deep` within it; `inward` shifts it to the inside of the elbow."""
        p, w = self.spot(t)
        u = self.across
        v = np.cross(u, w)  # To the inside of the bend.
        a = (np.arange(sides) + turn) / sides * 2 * np.pi
        return p + v * inward + np.cos(a)[:, None] * u * wide + np.sin(a)[:, None] * v * deep


# How far along, half the width, half the depth, and the shift to the inside. A strong man's arm.
MUSCLE = np.array([(-.16, 1.05, 1.1, 0), (.02, 1.4, 1.42, 0), (.2, 1.42, 1.46, 0), (.4, 1.16, 1.34, .04), (.6, 1.1, 1.36, .1),
                   (.8, 1.0, 1.12, .04), (.93, .97, 1.0, -.04), (1.07, 1.0, .98, -.02), (1.2, 1.14, 1.06, .06), (1.36, 1.15, 1.08, .08),
                   (1.56, .98, .92, .04), (1.78, .74, .68, 0), (1.95, .64, .52, 0), (2.08, .6, .47, 0)])


def limb(grid, arm, rings, sides, place, size=1., gloss=0, close=False):
    """A skin over rings of an arm: rows of (along, half width, half depth, shift)."""
    rings = np.asarray(rings, float)
    spots = np.array([arm.ring(t, a * size, b * size, c * size, sides) for t, a, b, c in rings])
    far = (rings[:, 0] - rings[0, 0]) / (rings[-1, 0] - rings[0, 0])
    uv = np.stack(np.broadcast_arrays(far[:, None], np.linspace(0, 1, sides + 1)), -1)
    part = grid(spots, uv, place, 0, gloss)
    part.h = np.array([arm.share(t) for t, *_ in rings])[np.repeat(np.arange(len(rings)), sides + 1)][:len(part.v)]
    return part


def thinned(rows, count):
    """The same profile on fewer rings, which keep to the elbow."""
    rows = np.asarray(rows, float)
    t = {7: [-.16, .15, .55, .88, 1.12, 1.4, 2.06], 5: [-.1, .3, .95, 1.35, 2.05]}[count]
    t = np.clip(t, rows[0, 0], rows[-1, 0])
    return np.stack([t, *(np.interp(t, rows[:, 0], rows[:, k]) for k in (1, 2, 3))], 1)


def fist(grid, rod, arm, grip, thumb, thick, place, level, size=1.):
    """A hand closed round a bar through `grip` whose thumb end is `thumb`. `thick` is the bar's radius."""
    x = unit(thumb)
    y = grip - arm.w
    y = unit(y - x * (x @ y))
    z = np.cross(x, y) * (1 if arm.s == 'r' else -1)  # The back of the hand.
    hand, low = arm.bones[2], arm.bones[1]
    r = max(thick, .3)
    put = lambda a, b, c: grip + (x * a + y * b + z * c) * size  # noqa: E731
    out = []
    # The palm, from the wrist to the knuckles.
    sides = (9, 6, 5)[level]
    turn = np.arange(sides) / sides * 2 * np.pi
    back = r + .32
    wrist = arm.w - unit(arm.w - arm.e) * .15
    rows = [(wrist, .6, .47, unit(arm.w - arm.e)), (put(.02, -.72, back * .72), .84, .44, y), (put(0, -.05, back), 1.04, .4, y),
            (put(-.02, .62, back * .92), 1.06, .34, y)][::1 if level < 2 else 3]
    spots = []
    for middle, wide, deep, way in rows:
        u, _, v = square(way, x).T[[1, 0, 2]]
        spots.append(middle + (np.cos(turn)[:, None] * u * wide + np.sin(turn)[:, None] * v * deep) * size)
    spots.append(np.repeat([spots[-1].mean(0) + y * .12], sides, 0))
    far = np.linspace(0, .45, len(spots))
    palm = grid(np.array(spots), np.stack(np.broadcast_arrays(far[:, None], np.linspace(0, 1, sides + 1)), -1), place, hand)
    palm.h[:sides + 1] = hold((low, .45), (hand, .55))
    out.append(palm)
    # Fingers: over the front of the bar and back under it.
    curl = np.array([(.5, back * .9), (r + .5, .12 * r + .28), (r * .62 + .34, -r * .82 - .2), (-r * .3 - .02, -r - .3), (-r - .3, -r * .45 - .1)])
    if level == 0:
        for k, (a, wide, long) in enumerate(((.8, .29, 1.), (.27, .31, 1.03), (-.27, .3, 1.), (-.79, .26, .93))):
            line = [put(a, b * long, c * (.96 if k == 3 else 1)) for b, c in curl]
            finger = rod(line, np.array([.98, 1.05, .98, .9, .5]) * wide * size, 5, place, hand, 0, x)
            u0 = place[0] / SHEET[0] * 65535
            finger.v['uv'][:, 0] = np.rint(u0 + (finger.v['uv'][:, 0] - u0) * .5 + .5 * place[2] / SHEET[0] * 65535)
            out.append(finger)
    else:
        cut = curl[[0, 1, 2, 4]] if level == 1 else curl[[0, 1, 3]]
        wide = 1.04
        spots = []
        for k, (b, c) in enumerate(cut):
            d = cut[min(k + 1, len(cut) - 1)] - cut[max(k - 1, 0)]
            n = unit(x * 0 + y * d[1] - z * d[0])
            o = put(0, b, c)
            spots.append([o + (x * i * wide + n * j * .27) * size for i, j in ((1, 1), (-1, 1), (-1, -1), (1, -1))])
        uv = np.stack(np.meshgrid(np.linspace(0, 1, 5), np.linspace(.5, .95, len(cut))), -1)[..., ::-1]
        out.append(grid(np.array(spots), uv, place, hand))
    # The thumb, from the heel of the hand across the bar to the first finger.
    if level < 2:
        line = [put(.62, -.85, .1), put(1.08, -.35, -r * .55 - .15), put(1.02, .25, -r - .42), put(.68, .62, -r - .5)]
        out.append(rod(line, np.array([.42, .38, .32, .16]) * size, 5 - level, place * [1, 1, .4, 1], hand, 0, y))
    return out


def knuckles(tone, dark):
    """Paint for a hand and what it wears: skin with darker creases between the fingers."""
    def colour(u, v):
        c = np.broadcast_to(np.asarray(tone, float), (*np.shape(u), 3)).copy()
        shade = .97 + .06 * np.cos(2 * np.pi * v)
        crease = np.exp(-((u[..., None] - np.array([.62, .76, .88])) / .012) ** 2).sum(-1) * .25
        side = np.where(u > .5, .22 * np.abs(np.sin(2 * np.pi * v)) ** 6, 0)
        k = np.clip(crease + side, 0, .6)[..., None]
        return (c * (1 - k) + np.asarray(dark, float) * k) * shade[..., None]
    return colour


def skin(tone, dark, warm=(1.05, .93, .86)):
    """Paint for a bare arm: u from the shoulder to the wrist, v round it from the outside. Muscle in soft light and dark."""
    def colour(u, v):
        t = -.16 + u * 2.24
        a = 2 * np.pi * v  # A quarter round is the inside of the bend.
        inside, outer = np.sin(a), np.cos(a)
        k = np.zeros(np.shape(u))
        soft = lambda x, w: np.exp(-(x / w) ** 2)  # noqa: E731
        k += .30 * soft(t - .33, .06) * (.55 + .45 * np.abs(outer))  # Under the shoulder muscle.
        k += .34 * soft(t - 1.02, .07) * step(.1, .9, inside)  # The crook.
        k += .22 * soft(np.abs(outer) - .93, .10) * step(.38, .5, t) * (1 - step(.78, .92, t))  # Between biceps and triceps.
        k += .16 * soft(inside + .25 - .5 * (t - 1.5), .13) * step(1.18, 1.3, t) * (1 - step(1.65, 1.85, t))  # Along the forearm.
        k += .2 * soft(t - 1.97, .05)
        k -= .13 * soft(t - .6, .14) * step(.5, .95, inside)
        k -= .12 * soft(t - 1.32, .13) * step(.2, .9, -inside)
        k -= .1 * soft(t - .12, .14)
        c = np.asarray(tone, float) * (1 - .06 * np.cos(a))[..., None]
        low = np.clip(k, 0, .6)[..., None]
        elbow = (.35 * soft(t - 1., .1) * step(.3, .9, -inside))[..., None]
        c = c * (1 - low) + np.asarray(dark, float) * low
        c = c * (1 - elbow) + c * np.asarray(warm) * elbow
        return np.clip(c * (1 + np.clip(-k, 0, .3))[..., None], 0, 250)
    return colour


# --- The skeleton -----------------------------------------------------------------------------------------------------


class Rig:
    def __init__(self, J, bones, grips):
        """`grips[s]` is where the hand on side s holds its thing at rest."""
        self.J, self.bones, self.grips = J, bones, grips
        self.rest = np.tile(np.eye(3, 4), (bones, 1, 1))
        side = lambda a, b, c: unit((b - a) - unit(c - a) * (unit(c - a) @ (b - a)))  # noqa: E731
        self.pole = {n: side(*(J[f'{b}_{n[-1]}'] for b in ((('upperarm', 'lowerarm', 'hand') if n[0] == 'a' else ('thigh', 'calf', 'foot')))))
                     for n in ('a_l', 'a_r', 'l_l', 'l_r')}
        self.worst, self.now = {}, -1

    def note(self, what, value):
        self.worst[what] = max(self.worst.get(what, (0, -1)), (value, self.now))

    def trunk(self, m, shift, hips, chest, head):
        J, P, C, H = self.J, euler(*hips), euler(*chest), euler(*head)
        m[1] = about(P, J['pelvis'], J['pelvis'] + shift)
        for b, t in ((2, .34), (3, .67), (4, 1.)):
            m[b] = about(part_way(P, C, t), J[BONES[b]], at(m[b - 1], J[BONES[b]]))
        m[5] = about(part_way(C, H, .45), J['neck_01'], at(m[4], J['neck_01']))
        m[6] = about(H, J['Head'], at(m[5], J['Head']))

    def limb(self, m, names, s, root, end, turn, pole, twist=.5):
        """Two bones from a joint that bone `root` carries to `end`, the middle joint on the side of `pole`. `turn` is the last bone's."""
        a, b, c = (f'{n}_{s}' for n in names)
        p, q, r = self.J[a], self.J[b], self.J[c]
        start = at(m[root], p)
        one, two = np.linalg.norm(q - p), np.linalg.norm(r - q)
        far = np.linalg.norm(end - start)
        self.note(f'{c} short by', max(0, far - .998 * (one + two)))
        if far > .998 * (one + two):
            end = start + (end - start) / far * .998 * (one + two)
            far = .998 * (one + two)
        self.note(f'{c} crowded by', max(0, 1.02 * abs(one - two) - far))
        along = (end - start) / far
        x = (one ** 2 - two ** 2 + far ** 2) / (2 * far)
        knee = start + along * x + unit(pole - along * (along @ pole)) * np.sqrt(max(one ** 2 - x ** 2, 0))
        n0, n1 = np.cross(q - p, r - q), np.cross(knee - start, end - knee)
        upper = square(knee - start, n1) @ square(q - p, n0).T
        lower = square(end - knee, n1) @ square(r - q, n0).T
        way = unit(end - knee)
        off = turn @ lower.T
        roll = np.arctan2(way @ [off[2, 1] - off[1, 2], off[0, 2] - off[2, 0], off[1, 0] - off[0, 1]],
                          np.trace(off) - way @ off @ way) if twist else 0.
        self.note(f'{c} twists', abs(np.degrees(roll)))
        self.note(f'{c} bends', np.degrees(np.arccos(np.clip(way @ turn @ unit(r - q), -1, 1))))
        lower = turned(way * roll * twist) @ lower
        for name, t, joint, place in ((a, upper, p, start), (b, lower, q, knee), (c, turn, r, end)):
            m[B[name]] = about(t, joint, place)
        return end

    def foot(self, m, s, move=(0, 0, 0), yaw=0., heel=0., pole=None):
        """A foot moved from where it stands, turned about its ankle, its heel lifted by so many degrees about the ball."""
        rest = self.J[f'foot_{s}']
        ahead = self.toe[s]
        turn = euler(yaw)
        ball = rest + ahead * 2.1 - [0, 0, rest[2] - 3.1]
        axis = turn @ np.cross([0, 0, 1.], ahead)
        r = turned(axis * np.radians(heel)) @ turn
        place = turn @ (ball - rest) + rest + move + r @ (rest - ball)
        knee = euler(yaw * .6) @ self.pole[f'l_{s}'] if pole is None else np.asarray(pole, float)
        knee = part_way(np.eye(3), m[1][:, :3], .4) @ knee
        self.limb(m, ('thigh', 'calf', 'foot'), s, 1, place, r, knee)

    def hand(self, m, s, grip, turn, pole, on=()):
        """A hand whose thing has turned by `turn` and is held at `grip`. What it holds goes with it."""
        wrist = self.J[f'hand_{s}']
        end = self.limb(m, ('upperarm', 'lowerarm', 'hand'), s, 4, grip + turn @ (wrist - self.grips[s]), turn, pole)
        for b in on:
            m[b] = about(turn, wrist, end)

    def swung(self, m, s, grip, a0, d, pole):
        """How to turn a bar that lay along `a0` so that it lies along `d`: rolled about itself as suits the wrist best."""
        names = [f'{n}_{s}' for n in ('upperarm', 'lowerarm', 'hand')]
        p, q, r = (self.J[n] for n in names)
        start, base = at(m[4], p), onto(unit(a0), unit(d))
        turn = base
        for _ in range(6):
            end = grip + turn @ (r - self.grips[s])
            one, two = np.linalg.norm(q - p), np.linalg.norm(r - q)
            far = min(np.linalg.norm(end - start), .998 * (one + two))
            along = unit(end - start)
            x = (one ** 2 - two ** 2 + far ** 2) / (2 * far)
            knee = start + along * x + unit(pole - along * (along @ pole)) * np.sqrt(max(one ** 2 - x ** 2, 0))
            f, g = unit(start + along * far - knee), base @ unit(r - q)
            f, g = f - d * (d @ f), g - d * (d @ g)
            turn = turned(d * np.arctan2(d @ np.cross(g, f), g @ f)) @ base
        return turn


    def easy(self, m, s, grip, pole):
        """How an empty hand turns: straight on from the forearm."""
        names = [f'{n}_{s}' for n in ('upperarm', 'lowerarm', 'hand')]
        p, q, r = (self.J[n] for n in names)
        turn, kept = m[4][:, :3], dict(self.worst)
        for _ in range(4):
            trial = m.copy()
            self.limb(trial, ('upperarm', 'lowerarm', 'hand'), s, 4, grip + turn @ (r - self.grips[s]), turn, pole, 0)
            turn = trial[B[names[1]]][:, :3]
        self.worst = kept
        return turn


def aim(yaw, up):
    """A direction: so far to his left of straight ahead, and so far up."""
    a, b = np.radians([yaw, up])
    return np.array([np.sin(a) * np.cos(b), np.cos(a) * np.cos(b), np.sin(b)])


def aimed(d):
    d = unit(d)
    return np.degrees([np.arctan2(d[0], d[1]), np.arcsin(d[2])])
