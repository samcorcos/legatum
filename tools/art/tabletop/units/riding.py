"""Movement for a rider and a horse on the 3D map, from the joints of a finished pack.

`Rig` reads both orders of bones (the Knight's, `unit-rider`, and everyone else's). A row is set part by part: the horse's trunk,
neck, head, tail and hooves, then the rider's hips, chest and head, then his weapon and hands. Legs and arms are worked out from
where hooves and hands are, so hooves stay where they are put and hands stay on what they hold.

Units are map units: x to the rider's left, y ahead, z up. A turn about x lifts what is in front, about y sinks the left side,
about z turns to the rider's right.
"""
import sys
from pathlib import Path
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from idle import about, at, hung, onto, turned  # noqa: E402

X, Y, Z = np.eye(3)
LEGS = 'fl', 'fr', 'hl', 'hr'  # Fore and hind, left and right.
COMMON = {'barrel': 1, 'neck': 2, 'poll': 3, 'tail': 4}
MOST = COMMON | {'tail2': 5, 'fl': 6, 'fr': 9, 'hl': 12, 'hr': 15, 'hips': 18, 'chest': 19, 'head': 20, 'l.upper': 21, 'l.fore': 22,
                 'l.thigh': 23, 'l.calf': 24, 'r.upper': 25, 'r.fore': 26, 'r.hand': 27, 'r.thigh': 28, 'r.calf': 29, 'weapon': 30, 'reins': 31}
KNIGHT = COMMON | {'fl': 5, 'fr': 8, 'hl': 11, 'hr': 14, 'hips': 17, 'chest': 18, 'head': 19, 'l.upper': 20, 'l.fore': 21, 'l.thigh': 22,
                   'r.upper': 23, 'r.fore': 24, 'r.thigh': 25, 'weapon': 26, 'cloth.fl': 27, 'cloth.fr': 28, 'cloth.hl': 29, 'cloth.hr': 30, 'cloak': 31}
PARENT = {'neck': 'barrel', 'poll': 'neck', 'tail': 'barrel', 'tail2': 'tail', 'hips': 'barrel', 'chest': 'hips', 'head': 'chest',
          'l.upper': 'chest', 'l.fore': 'l.upper', 'r.upper': 'chest', 'r.fore': 'r.upper', 'r.hand': 'r.fore', 'l.thigh': 'hips',
          'l.calf': 'l.thigh', 'r.thigh': 'hips', 'r.calf': 'r.thigh', 'cloak': 'chest'} | {f'cloth.{k}': 'barrel' for k in LEGS}
LIFTS = dict(zip(LEGS, (.68, 0., .47, .64)))  # When march.rs lets each leg leave its standing pose, for half of the clip.


def smooth(x, a=0., b=1.):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def curve(keys, t):
    """A smooth line through keys (time, value or values) that never swings past them. It rests at both ends."""
    x, v = np.array([k[0] for k in keys], float), np.array([k[1] for k in keys], float)
    if t <= x[0] or t >= x[-1]:
        return v[0] if t <= x[0] else v[-1]
    h = np.diff(x).reshape(-1, *[1] * (v.ndim - 1))
    d = np.diff(v, axis=0) / h
    m = np.zeros_like(v)
    same = d[1:] * d[:-1] > 0
    a, b = 2 * h[1:] + h[:-1], h[1:] + 2 * h[:-1]
    with np.errstate(divide='ignore', invalid='ignore'):
        m[1:-1] = np.where(same, (a + b) / (a / d[:-1] + b / d[1:]), 0)
    i = np.searchsorted(x, t, 'right') - 1
    s, w = (t - x[i]) / (x[i + 1] - x[i]), x[i + 1] - x[i]
    return ((1 + 2 * s) * (1 - s) ** 2 * v[i] + s * (1 - s) ** 2 * w * m[i] + s * s * (3 - 2 * s) * v[i + 1] - s * s * (1 - s) * w * m[i + 1])


def turn(x=0., y=0., z=0.):
    return turned(np.radians(np.array([x, y, z], float)))


def part_way(r, share):
    """A share of a turn."""
    angle = np.arccos(np.clip((np.trace(r) - 1) / 2, -1, 1))
    if angle < 1e-6 or share == 0:
        return np.eye(3)
    axis = np.array([r[2, 1] - r[1, 2], r[0, 2] - r[2, 0], r[1, 0] - r[0, 1]]) / (2 * np.sin(angle))
    return turned(axis * angle * share)


def between(a, b, t, place):
    """A bone part of the way from one pose to another, by way of where each has a place on it."""
    return about(a[:, :3] @ part_way(a[:, :3].T @ b[:, :3], t), place, at(a, place) * (1 - t) + at(b, place) * t)


def joint(poses, a, b, near=(0, 0, 0)):
    """The one place that two bones carry alike in every pose, and the nearest to `near` (the rider's middle) where they leave it open."""
    d, near = (poses[:, a] - poses[:, b]).astype(float), np.asarray(near, float)
    return near + np.linalg.lstsq(d[..., :3].reshape(-1, 3), -(d[..., :3] @ near + d[..., 3]).ravel(), rcond=1e-3)[0]


class Rig:
    """`arms` gives the joints that the build has moved: 'l.upper', 'l.fore', 'l.grip', 'r.upper', 'r.fore', 'r.hand', and the
    weapon's 'grip' and 'axis' in the standing pose, with 'l.axis', the line through the left fist."""

    def __init__(self, poses, knight, arms):
        self.b = KNIGHT if knight else MOST
        moving = poses[1:180]
        self.J = {k: joint(moving, self.b[k], self.b[p]) for k, p in PARENT.items() if k in self.b and 'cloak' != k}
        self.J['cloak'] = np.array([0, -.4, 36.4])
        for leg in LEGS:
            i = self.b[leg]
            self.J |= {f'{leg}.{n}': joint(moving, i + k, i + k - 1 if k else 1) for k, n in enumerate(('top', 'knee', 'fetlock'))}
        self.J |= {k: np.asarray(v, float) for k, v in arms.items()}
        self.knight = knight
        self.glass = False  # Whether this is how a mirror shows him: `in_the_glass` in rider_fall.py.
        self.low = False  # Whether his horse comes down low whichever side it falls to: `fall_low` in rider_fall.py.
        self.across = False  # Whether he lies straight out from his horse: `fall_across` in rider_fall.py.
        self.kneels = False  # Whether his horse goes down on its knees first: `kneel` in rider_fall.py.
        self.arms = None  # What sets arms and weapon as he falls, for a rider whose own are unlike the others'.
        # The off fore stands lifted: what brings its hoof down flat on the stone beside the other's.
        self.flat, near, off = 46. if knight else 58., self.J['fl.fetlock'], self.J['fr.fetlock']
        self.reach = np.array([0, .4 * (near[1] - off[1]), near[2] - off[2]])

    def row(self):
        return Row(self)


class Row:
    def __init__(self, rig):
        self.rig, self.J, self.b = rig, rig.J, rig.b
        self.m = np.tile(np.eye(3, 4), (32, 1, 1))

    def __getitem__(self, name):
        return self.m[self.b[name]]

    def __setitem__(self, name, m):
        if name in self.b:
            self.m[self.b[name]] = m

    def hang(self, name, degrees=(0, 0, 0)):
        if name in self.b:
            self[name] = hung(self[PARENT[name]], np.asarray(degrees, float), self.J[name])

    # --- The horse

    def horse(self, move=(0, 0, 0), tilt=(0, 0, 0), neck=(0, 0, 0), poll=(0, 0, 0), tail=(0, 0, 0), middle=(0, -1.5, 20)):
        """`tilt` turns the trunk about its middle, and the neck and the head turn on it."""
        middle = np.asarray(middle, float)
        self['barrel'] = about(turn(*tilt), middle, middle + move)
        self.hang('neck', neck)
        self.hang('poll', poll)
        self.hang('tail', tail)
        self.hang('tail2', np.asarray(tail) * 1.2)
        for leg in LEGS:
            self.hang(f'cloth.{leg}')

    def hoof(self, leg, move=(0, 0, 0), bend=0., held=1., free=0.):
        """Put a hoof somewhere from where it stands, tipped back by `bend` degrees. `held` is how far the top of the leg goes with the trunk,
        and `free` how far the hoof does."""
        top, knee, fetlock = (self.J[f'{leg}.{n}'] for n in ('top', 'knee', 'fetlock'))
        i = self.b[leg]
        trunk = self['barrel']
        start = top + held * (at(trunk, top) - top)
        goal = fetlock * (1 - free) + at(trunk, fetlock) * free + np.asarray(move, float)
        side = trunk[:, :3] @ (Y if leg[0] == 'f' else -Y)
        one, two = np.linalg.norm(knee - top), np.linalg.norm(fetlock - knee)
        far = np.linalg.norm(goal - start)
        along = (goal - start) / far
        if far > (one + two) * .9995:  # The trunk is above its reach: the shoulder gives.
            start = goal - along * (one + two) * .9995
            far = (one + two) * .9995
        if far < abs(one - two) * 1.02:
            goal = start + along * abs(one - two) * 1.02
            far = abs(one - two) * 1.02
        x = (one ** 2 - two ** 2 + far ** 2) / (2 * far)
        side = side - along * (along @ side)
        mid = start + along * x + side / np.linalg.norm(side) * np.sqrt(max(one ** 2 - x ** 2, 0))
        base = part_way(trunk[:, :3], free)
        self.m[i] = about(onto(base @ (knee - top), mid - start) @ base, top, start)
        self.m[i + 1] = about(onto(base @ (fetlock - knee), goal - mid) @ base, knee, mid)
        self.m[i + 2] = about(base @ turn(-bend), fetlock, goal)
        if self.rig.knight:  # The cloth swings with the leg under it.
            swing = np.degrees(np.arctan2(mid[1] - knee[1] - (start - top)[1], one))
            self[f'cloth.{leg}'] = hung(trunk, np.array([.45 * swing * (.6 if (swing > 0) != (leg[0] == 'f') else 1.), 0, 0]), self.J[f'cloth.{leg}'])

    # --- The rider

    def body(self, rise=0., slide=0., hips=(0, 0, 0), chest=(0, 0, 0), head=(0, 0, 0), upright=0.):
        """He sits on the trunk. `upright` is how much of its tilt his back takes out."""
        trunk = self['barrel']
        seat = self.J['hips']
        angle = np.degrees(np.arctan2(trunk[2, 1], trunk[1, 1]))
        self['hips'] = hung(trunk, np.asarray(hips) + [-.35 * upright * angle, 0, 0], seat)
        self['hips'][:, 3] += trunk[:, :3] @ [0, slide, rise]
        self.hang('chest', np.asarray(chest) + [-.65 * upright * angle, 0, 0])
        self.hang('head', head)
        self.hang('cloak')

    def legs(self, left=(0, 0, 0), right=(0, 0, 0), calves=(0, 0, 0), right_calf=None):
        """His thighs stay on the horse's sides."""
        trunk = self['barrel'][:, :3]
        for s, v in (('l', left), ('r', right)):
            self[f'{s}.thigh'] = about(trunk @ turn(*v), self.J[f'{s}.thigh'], at(self['hips'], self.J[f'{s}.thigh']))
        self.hang('l.calf', calves)
        self.hang('r.calf', calves if right_calf is None else right_calf)

    def weapon(self, move=(0, 0, 0), way=(0, 0, 0), on='chest', share=0.):
        """The weapon turned by `way` (degrees about x, y, z) round the grip, which has moved. With a share of what the chest does."""
        g = self.J['grip']
        c = self[on]
        carried = g + share * (at(c, g) - g)
        self['weapon'] = about(turn(*way), g, carried + move)

    def arm(self, s, pole, out=0.):
        """The arm from the shoulder to the hand where it is, with the elbow towards `pole`."""
        upper, fore, end = self.J[f'{s}.upper'], self.J[f'{s}.fore'], self.J['r.hand' if s == 'r' else 'l.grip']
        carrier = self['weapon'] if s == 'r' else self._left
        start, goal = at(self['chest'], upper), at(carrier, end)
        one, two = np.linalg.norm(fore - upper), np.linalg.norm(end - fore)
        far = np.linalg.norm(goal - start)
        along = (goal - start) / far
        short = far - (one + two) * .998
        if short > 0:  # The shoulder comes forward for what the arm lacks.
            start, far = start + along * short, (one + two) * .998
        x = (one ** 2 - two ** 2 + far ** 2) / (2 * far)
        side = np.asarray(pole, float) - along * (along @ np.asarray(pole, float))
        mid = start + along * x + side / np.linalg.norm(side) * np.sqrt(max(one ** 2 - x ** 2, 0))
        c = self['chest'][:, :3]
        self[f'{s}.upper'] = about(onto(c @ (fore - upper), mid - start) @ c, upper, start)
        r = onto(c @ (end - fore), goal - mid) @ c
        self[f'{s}.fore'] = about(r, fore, mid)
        return max(short, 0)

    def right(self, pole):
        self['r.hand'] = self['weapon'].copy()
        return self.arm('r', pole)

    def left(self, goal, pole, axis=None, roll=1.):
        """The left fist at a place. `axis` is the line of what it holds there, and the forearm rolls to meet it."""
        end = self.J['l.grip']
        self._left = np.c_[np.eye(3), np.asarray(goal, float) - end]
        short = self.arm('l', pole)
        if axis is not None:
            m = self['l.fore']
            way = m[:, :3] @ (end - self.J['l.fore'])
            way /= np.linalg.norm(way)
            flat = lambda v: v - way * (way @ v)  # noqa: E731
            a, b = flat(m[:, :3] @ self.J['l.axis']), flat(np.asarray(axis, float))
            angle = np.arctan2(way @ np.cross(a, b), a @ b)
            self['l.fore'] = about(turned(way * angle * roll) @ m[:, :3], end, at(m, end))
        return short

    def reins(self, drop=0.):
        """They run from the horse's mouth to the left hand, or lie on its neck."""
        if self.rig.knight:
            return
        g = self.J['l.grip']
        hand, neck = at(self['l.fore'], g), at(self['neck'], g + [-.6, 1.2, -2.2])
        r = self['neck'][:, :3]
        self['reins'] = about(r, g, hand * (1 - drop) + neck * drop)


def stepped(row, share):
    """Rows of a march as march.rs will undo them: it takes each leg from its standing pose by a share that changes with time."""
    for leg, start in LIFTS.items():
        amount = .85 * max(np.sin(2 * np.pi * (share - start)), 0.) ** 2
        i = row.b[leg]
        for k in range(i, i + 3):
            row.m[k] = np.eye(3, 4) + (row.m[k] - np.eye(3, 4)) / max(amount, .03) if amount > 1e-6 else np.eye(3, 4)


def canter(row, t, rise=1., lean=0., stretch=1.):
    """The horse's part of a canter on the spot at a share of the round: near hind, off hind with near fore, off fore, then all four in
    the air. A hoof comes down where it stood. The off fore stands lifted in the resting pose, so it is the one that reaches down."""
    a = 2 * np.pi * (t - .95)
    pitch = 6.2 * np.cos(a) + 1.0 * np.cos(2 * a)
    lift = .8 * np.cos(2 * np.pi * (t - .80)) * rise
    nod = -5.5 * np.cos(a - .55)
    row.horse((0, .35 * np.sin(a), lift), (pitch, 1.1 * np.sin(a), 0), (nod - 2, 0, .8 * np.sin(a)), (-.45 * nod + 2, 0, 0),
              (-17 - 8 * np.cos(a - 1.3), 0, 5 * np.sin(a)))
    for leg, start in LIFTS.items():
        s = ((t - start) % 1) * 2  # 0 to 1 through its half of the round.
        if s >= 1:
            row.hoof(leg, held=0)
            continue
        held = smooth(s, 0, .3) * smooth(1 - s, 0, .3)
        if leg == 'fr':  # From its lifted pose down to the stone and up again.
            down = smooth(s, .1, .5) * smooth(1 - s, .04, .3)
            row.hoof(leg, row.rig.reach * down, -row.rig.flat * down, held)
            continue
        up = np.sin(np.pi * smooth(s, .04, .98)) ** 1.2
        reach = np.sin(2 * np.pi * smooth(s, 0, 1))
        if leg == 'fl':
            row.hoof(leg, np.array([0, -2.3 * reach * stretch + 1.0 * up, 4.6 * up]), 62 * up * (1 - .7 * smooth(s, .5, .95)), held)
        else:
            row.hoof(leg, np.array([0, -1.6 * reach * stretch + 2.6 * up, 3.6 * up]), 50 * up * (1 - .6 * smooth(s, .5, .95)), held)
    return pitch, lift, a

