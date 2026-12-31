"""How the mounted units of the 3D map stand at rest, and how they get from there into their blow and back.

    python3 tools/art/tabletop/rests/riders.py [UNIT ...]
    python3 tools/art/tabletop/rests/riders.py --verify     make all six again from Git and compare them with the packs

It is the last step for the Cavalry, Cuirassier, Keshig, Horseman, Knight and Cataphract, after the script that builds each.

It changes a pack as it finds it, whoever wrote its clips: row 0 becomes the resting pose, and the march, the strike and the falls start
from there. A pack that has been here before (its row 0 is no longer the shape as stored) stays as it is. The standing clip is made again with it (`idle.py`).
From `HELD[0]` to `HELD[1]` of the strike, where the blow lands, every row stays as it was, to the last bit.

Units and axes are those of `units/riding.py`: x to the rider's left, y ahead, z up."""
from pathlib import Path
import hashlib, json, subprocess, sys, tempfile
import numpy as np

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parent), str(HERE.parent / 'units')]
import rider_kit as K  # noqa: E402
import riders_late as late  # noqa: E402
import riding as R  # noqa: E402

PACKS = HERE.parents[3] / 'assets/tabletop'
GRIPS = {'cavalry': (-9.9, -7.9, 40.2), 'cuirassier': (-12.5, -4.4, 38.4), 'horseman': (-9.7, .7, 36.4)}  # Where the fist holds the weapon, in the shape as stored.
HELD = .28, .45
BUILT = 'be8a55bcc92f327f77628f65c573ec951a64a2cd'  # The packs as their builders left them. A pack that is built anew needs its new commit here.
# Built anew since, in the same change as its rest: no commit on master has it without one. So its own script makes it again.
MADE = {'horseman': 'riders-early.py', 'cavalry': 'riders_late.py'}
STONE = 2.79  # The top of the stone, with the hair's breadth that the hooves keep from it.
SIDES = {'fl': 3.8, 'fr': -3.54, 'hl': 3.95, 'hr': -4.3}  # How far out a leg's joints are. Its hinges leave that open.


class Pack:
    def __init__(self, unit, root=None):
        self.unit, self.folder = unit, (root or PACKS) / f'unit-{unit}'
        self.list = json.loads((self.folder / 'manifest.json').read_text())
        self.rows = np.frombuffer((self.folder / 'poses.f32').read_bytes(), '<f4').reshape(-1, self.list['bones'], 3, 4).astype(float)
        self.was = self.rows.copy()
        self.b = R.KNIGHT if unit == 'rider' else R.MOST
        c = self.list['clips']
        # Without a `gait` the legs of the march are written for `march::prepare` to undo, and are no true turns.
        moving = np.concatenate([self.clip(n) for n in ('march' if 'gait' in self.list else 'fall', 'strike')])
        find = lambda a, b, near: R.joint(moving, self.b[a], self.b[b], near)  # noqa: E731
        self.J = {}
        for leg, x in SIDES.items():
            i = self.b[leg]
            for k, n in enumerate(('top', 'knee', 'fetlock')):
                j = R.joint(moving, i + k, i + k - 1 if k else 1, (x * (.6 if self.unit == 'rider' else 1), 0, 0))
                self.J[f'{leg}.{n}'] = j
        out = (0, 0, 0) if unit in ('cavalry', 'cuirassier', 'keshig') else (-5, 0, 34)
        self.J |= {k: find(k, R.PARENT[k], out) for k in ('r.upper', 'r.fore', 'r.hand') if k in self.b}
        self.J |= {k: find(k, R.PARENT[k], -np.array(out) * [1, 0, -1]) for k in ('l.upper', 'l.fore')}
        self.J |= {k: find(k, 'barrel', (0, 0, 0)) for k in self.b if k.startswith('cloth')}
        self.fresh = np.abs(self.rows[0] - np.eye(3, 4)).max() < 1e-6
        self.clips = c

    def clip(self, name):
        c = self.list['clips'][name]
        return self.rows[c['first']:c['first'] + c['count']]

    def write(self):
        strike = self.clips['strike']
        a, b = (strike['first'] + f(s * (strike['count'] - 1)) for f, s in ((lambda v: int(np.floor(v)), HELD[0]), (lambda v: int(np.ceil(v)), HELD[1])))
        self.rows[a:b + 1] = self.was[a:b + 1]
        data = self.rows.astype('<f4').tobytes()
        (self.folder / 'poses.f32').write_bytes(data)
        self.list['sha256']['poses.f32'] = hashlib.sha256(data).hexdigest()
        (self.folder / 'manifest.json').write_text(json.dumps(self.list, sort_keys=True) + '\n')


# --- The horse ----------------------------------------------------------------------


def bend(m, upper, fore, S, E, W, start, goal, pole=None):
    """Bring the end of two bones to a place. The middle joint keeps to its own side, unless a `pole` says where it goes, and
    neither bone turns more than it must. Gives back where the end came to."""
    one, two = np.linalg.norm(E - S), np.linalg.norm(W - E)
    a, b, c = R.at(m[upper], S), R.at(m[upper], E), R.at(m[fore], W)
    far = np.linalg.norm(goal - start)
    if far > .9995 * (one + two):
        goal, far = start + (goal - start) * .9995 * (one + two) / far, .9995 * (one + two)
    was, now = (c - a) / np.linalg.norm(c - a), (goal - start) / far
    side = R.onto(was, now) @ (b - a - was * (was @ (b - a))) if pole is None else pole
    side = side - now * (now @ side)
    x = (one ** 2 - two ** 2 + far ** 2) / (2 * far)
    mid = start + now * x + side / np.linalg.norm(side) * np.sqrt(max(one ** 2 - x ** 2, 0))
    r, q = m[upper][:, :3], m[fore][:, :3]
    m[upper] = R.about(R.onto(r @ (E - S), mid - start) @ r, S, start)
    m[fore] = R.about(R.onto(q @ (W - E), goal - mid) @ q, E, mid)
    return goal


def step(m, pack, leg, place, tip, up=0.):
    """A hoof put somewhere, and tipped so. The top of the leg gives by `up`."""
    i, J = pack.b[leg], [pack.J[f'{leg}.{n}'] for n in ('top', 'knee', 'fetlock')]
    came = bend(m, i, i + 1, *J, R.at(m[i], J[0]) + [0, 0, up], np.asarray(place, float))
    m[i + 2] = R.about(tip, J[2], came)


# When each hoof leaves its place for the blow, and when it is back on it, in shares of the strike.
OFF = {'fl': (.03, .17), 'fr': (.02, .22), 'hl': (.04, .22), 'hr': (.08, .25)}
BACK = {'fl': (.62, .84), 'fr': (.66, .88), 'hl': (.6, .82), 'hr': (.7, .92)}
# How much of a fall it takes to come out of the rest, and how much of that is a soft start and a soft end. The hands of these three come a long
# way, and nothing may start with a jerk (`riderFall.test.ts`).
SINKS = {'cavalry': (.44, .42, .59), 'cuirassier': (.247, .6, .4), 'keshig': (.32, .3, .3)}


# Where the hooves stand at rest: how far ahead of its place in the stored shape each is, and how far its heel is off the stone, in degrees.
HOOVES = {
    'cavalry': {'fl': (.4, 0), 'fr': (-.5, 0), 'hl': (2., 0), 'hr': (.8, 0)},
    'cuirassier': {'fl': (-.4, 0), 'fr': (1.6, 0), 'hl': (2.6, 0), 'hr': (-.9, 0)},
    'keshig': {'fl': (0, 0), 'fr': (.7, 0), 'hl': (3.6, 22), 'hr': (-.8, 0)},  # He rests the near hind.
    'horseman': {'fl': (1., 0), 'fr': (.3, 0), 'hl': (.7, 0), 'hr': (-1.6, 0)},
    'cataphract': {'fl': (.3, 0), 'fr': (.9, 0), 'hl': (1.7, 0), 'hr': (-2.4, 0)},
    'rider': {'fl': (0, 0), 'fr': (.2, 0), 'hl': (.6, 0), 'hr': (-2.4, 0)},
}
# The off fore of the stored shape is lifted: how it turns to lie flat, and how high its fetlock then is over the stone. The Cuirassier's stands.
DOWN = dict.fromkeys(('cavalry', 'keshig', 'horseman', 'cataphract'), (62., 2.85)) | {'rider': (46., 2.3)}
TOE = np.array([0, 2.9, -3.26])  # From a hind fetlock.


def square(pack):
    """The horse of row 0: four hooves on the stone."""
    m = np.tile(np.eye(3, 4), (len(pack.rows[0]), 1, 1))
    for leg, (ahead, heel) in HOOVES[pack.unit].items():
        place, turn = pack.J[f'{leg}.fetlock'].copy(), R.turn(-heel)
        if leg == 'fr' and pack.unit in DOWN:
            flat, high = DOWN[pack.unit]
            place, turn = np.array([place[0], pack.J['fl.fetlock'][1], STONE + high]), R.turn(flat)
        place = place + [0, ahead, 0] + (TOE - turn @ TOE) * (heel > 0)
        top, knee, end = (pack.J[f'{leg}.{n}'] for n in ('top', 'knee', 'fetlock'))
        long = .998 * (np.linalg.norm(knee - top) + np.linalg.norm(end - knee))
        # A standing horse locks its forelegs. Its shoulder comes up by the little that they lack.
        up = place[2] + np.sqrt(long ** 2 - (place - top)[:2] @ (place - top)[:2]) - top[2] if leg[0] == 'f' else 0.
        step(m, pack, leg, place, turn, np.clip(up, 0, .4))
    draped(m, pack)
    return m


def draped(m, pack, share=1.):
    """The cloth of the Knight's horse swings with the leg under it, as in `riding.Row.hoof`."""
    if pack.unit == 'rider':
        for leg in R.LEGS:
            top, knee, i = pack.J[f'{leg}.top'], pack.J[f'{leg}.knee'], pack.b[leg]
            thigh = R.at(m[i], knee) - R.at(m[i], top)
            swing = np.degrees(np.arctan2(thigh[1], -thigh[2]) - np.arctan2((knee - top)[1], -(knee - top)[2]))
            k = pack.b[f'cloth.{leg}']
            hung = R.hung(m[1], np.array([.45 * swing * (.6 if (swing > 0) != (leg[0] == 'f') else 1.), 0, 0]), pack.J[f'cloth.{leg}'])
            m[k] = R.between(m[k], hung, share, pack.J[f'cloth.{leg}'])


def grounded(m, pack, rest, share, lift=0.):
    """Legs of a row part of the way to the resting ones. `share` is one number for each leg, 1 at rest."""
    for leg in R.LEGS:
        w = share[leg] if isinstance(share, dict) else share
        if w <= 0:
            continue
        i, J = pack.b[leg] + 2, pack.J[f'{leg}.fetlock']
        place = R.at(m[i], J) * (1 - w) + R.at(rest[i], J) * w + [0, 0, lift * np.sin(np.pi * w)]
        step(m, pack, leg, place, m[i][:, :3] @ R.part_way(m[i][:, :3].T @ rest[i][:, :3], w), w * (R.at(rest[i - 2], pack.J[f'{leg}.top']) - pack.J[f'{leg}.top'])[2])
        if pack.unit == 'rider':
            k, on = pack.b[f'cloth.{leg}'], pack.J[f'cloth.{leg}']
            m[k] = R.between(m[k], R.about(m[1][:, :3] @ rest[k][:, :3], on, R.at(m[1], on)), w, on)


def riding_out(pack, rest, lift=.5):
    """The horse's legs through the strike: from their rest into the blow, and back."""
    strike = pack.clip('strike')
    for i, m in enumerate(strike):
        s = i / (len(strike) - 1)
        if not HELD[0] <= s <= HELD[1]:
            grounded(m, pack, rest, {leg: 1 - R.smooth(s, *OFF[leg]) + R.smooth(s, *BACK[leg]) for leg in R.LEGS}, lift)
            if pack.unit in ('horseman', 'cataphract', 'rider'):
                reined(m, pack, rest, 1 - R.smooth(s, 0, .08) + R.smooth(s, .9, 1))


def even(t, start=.2, end=.2):
    """From 0 to 1 at one pace, but for a soft start and end: its fastest step is smaller than that of `riding.smooth`."""
    t, top = np.clip(t, 0, 1), 1 / (1 - (start + end) / 2)
    return top * (t * t / (2 * start) if t < start else t - start / 2) if t < 1 - end else 1 - top * (1 - t) ** 2 / (2 * end)


def going_down(pack, rest):
    """The first rows of every fall come out of the rest."""
    for name in [n for n in pack.clips if n.startswith('fall')]:
        rows, was, share, (length, *soft) = pack.clip(name), {}, {}, SINKS.get(pack.unit, (.16,))
        for i, m in reversed(list(enumerate(rows))):
            w = 1 - even(i / (len(rows) - 1) / length, *soft)
            if w > 0:
                share[i] = w
                grounded(m, pack, rest, w)
                if pack.unit != 'keshig':
                    reined(m, pack, rest, w)
                yield m, w, was if pack.unit != 'keshig' else i / (len(rows) - 1)
        if pack.unit in GRIPS:
            let_go(pack, name, share)


def let_go(pack, name, share):
    """Once his hand has opened, the weapon falls as before, and what it was off that way when he let go dies out with the rest of the pose."""
    first, grip, hand, weapon = pack.clips[name]['first'], np.array(GRIPS[pack.unit]), pack.b['r.hand'], pack.b['weapon']
    was, now = pack.was[first:first + pack.clips[name]['count']], pack.clip(name)
    free = [i for i, m in enumerate(was) if np.linalg.norm(R.at(m[hand], grip) - R.at(m[weapon], grip)) > .01]
    if not free or free[0] not in share:
        return
    last = free[0] - 1
    turn, off = was[last][weapon][:, :3].T @ now[last][weapon][:, :3], R.at(now[last][weapon], grip) - R.at(was[last][weapon], grip)
    for i in range(free[0], len(was)):
        left = share.get(i, 0) / share[last]
        now[i][weapon] = R.about(was[i][weapon][:, :3] @ R.part_way(turn, left), grip, R.at(was[i][weapon], grip) + off * left)


# --- The rider's right arm ----------------------------------------------------------


def round_by(a, b, share, was, name):
    """From one turn to another, on the same way round as in the row before (`was`), even where the other way has become the shorter."""
    r = a.T @ b
    angle = np.arccos(np.clip((np.trace(r) - 1) / 2, -1, 1))
    axis = np.array([r[2, 1] - r[1, 2], r[0, 2] - r[2, 0], r[1, 0] - r[0, 1]])
    v = axis / max(np.linalg.norm(axis), 1e-12) * angle
    if angle > 1e-6 and name in was and np.linalg.norm(v - was[name]) > np.linalg.norm(v * (1 - 2 * np.pi / angle) - was[name]):
        v = v * (1 - 2 * np.pi / angle)
    was[name] = v
    return a @ R.turned(v * share)


def eased(m, pack, rest, w, was=None, swung=False):
    """His right arm and what it holds part of the way to how they are at rest, seen from his chest. The fist stays shut on the weapon.
    It goes straight from one place to the other, or is `swung` from the shoulder and the elbow, where straight would be through his shoulder."""
    b, J = pack.b, pack.J
    S, E, W, chest = J['r.upper'], J['r.fore'], J['r.hand'], m[b['chest']]
    local = lambda a, k: np.c_[a[b['chest']][:, :3].T @ a[k][:, :3], a[b['chest']][:, :3].T @ (a[k][:, 3] - a[b['chest']][:, 3])]  # noqa: E731
    hand, was = b['r.hand'], {} if was is None else was
    mix = lambda a, c, on, name: R.about(round_by(c[:, :3], a[:, :3], 1 - w, was, name), on, R.at(a, on) * (1 - w) + R.at(c, on) * w)  # noqa: E731
    held = lambda a: K.after(np.linalg.inv(np.vstack([a[hand], [0, 0, 0, 1]]))[:3], a[b['weapon']])  # noqa: E731
    kept = R.between(held(m), held(rest), w, GRIPS.get(pack.unit, W))
    now = mix(local(m, hand), local(rest, hand), W, 'hand')
    side = lambda a: K.unit(a[b['chest']][:, :3].T @ (R.at(a[b['r.fore']], E) - R.at(a[b['r.upper']], S)))  # noqa: E731
    pole = chest[:, :3] @ (side(m) * (1 - w) + side(rest) * w + np.array([-1.2, 0, -.6]) * np.sin(np.pi * w))  # Round by the outside, never through his ribs.
    # The two halves of the arm roll as they do in either pose.
    for k in ('r.upper', 'r.fore'):
        m[b[k]] = K.after(chest, mix(local(m, b[k]), local(rest, b[k]), S if k == 'r.upper' else E, k))
    m[hand] = K.after(chest, now)
    if swung:
        m[b['r.fore']] = R.about(m[b['r.fore']][:, :3], E, R.at(m[b['r.upper']], E))
        m[hand] = R.about(m[hand][:, :3], W, R.at(m[b['r.fore']], W))
        m[b['weapon']] = K.after(m[hand], kept)
        return
    came = bend(m, b['r.upper'], b['r.fore'], S, E, W, R.at(chest, S), R.at(m[hand], W), pole)
    m[hand][:, 3] += came - R.at(m[hand], W)
    m[b['weapon']] = K.after(m[hand], kept)


def reined(m, pack, rest, w):
    """The same for his left arm, whose clips begin a little off the shape as stored."""
    if w <= 0:
        return
    b, J = pack.b, pack.J
    for k in ('l.upper', 'l.fore'):
        i, on = b[k], b[R.PARENT[k]]
        turn = [a[on][:, :3].T @ a[i][:, :3] for a in (m, rest)]
        was = m[on].copy() if k == 'l.upper' else was_upper
        local = was[:, :3].T @ m[i][:, :3] if k == 'l.fore' else turn[0]
        was_upper = m[i].copy()
        m[i] = R.about(m[on][:, :3] @ local @ R.part_way(local.T @ turn[1], w), J[k], R.at(m[on], J[k]))


# --- The Cavalry ----------------------------------------------------------------------


def cavalry(pack):
    """At the carry, as the cavalry drill books of his century have it (Patten's "Cavalry Drill and Sabre Exercise"): the fist by the hip, on top
    of the thigh, the back of the blade against the hollow of the shoulder. To strike he lifts it over his shoulder and cuts down as before, and
    brings it back up from the low guard to his thigh."""
    rider, rest = late.cavalry_rider(late.joint(pack.rows[1:140], late.HEAD, late.CHEST)), square(pack)
    pack.J |= {'r.upper': rider.S, 'r.fore': rider.E, 'r.hand': rider.W, 'l.upper': rider.SL, 'l.fore': rider.EL}
    low, sabre, elbow = np.array(CARRY[0]), CARRY[1], np.array(CARRY[2])
    rider.pose(rest, rest[1], grip=low, axes=late.blade(*sabre), elbow=elbow)
    riding_out(pack, rest)
    key, strike, march = K.spline, pack.clip('strike'), pack.clip('march')
    for i, m in enumerate(strike):
        s = i / (len(strike) - 1)
        # From the wind-up at .14 to the low guard at .55 these are the keys of `riders_late.cavalry_cut`.
        swing, out, roll = key([(0, sabre), (.08, (-22, 12, 4)), (.14, (-46, 14, 8)), (.18, (-48, 23, 0)), (.28, (80, 8, 17)), (.35, (109, 0, 17)), (.47, (128, 0, 4)),
                                (.56, (128, 0, 4)), (.72, (70, 16, 4)), (.92, sabre), (1, sabre)], s)
        sweep = key([(0, 0), (.18, 0), (.28, 16), (.35, 22), (.41, 22), (.5, 39), (.60, 53), (.72, 40), (.88, 0), (1, 0)], s)
        grip = key([(0, low), (.08, (-10, -1, 38)), (.14, (-6.4, -3.6, 46.2)), (.165, (-6.6, -2.6, 45.8)), (.28, (-10.1, 7.7, 31.5)), (.35, (-10.5, 10.4, 29.5)), (.41, (-10.5, 10.1, 29)),
                    (.49, (-11, 5, 27.9)), (.55, (-11.6, 2.8, 28.5)), (.72, (-11.6, 3, 32)), (.92, low), (1, low)], s)
        hips = key([(0, (0, 0, 0)), (.2, (0, -.4, 1.5)), (.35, (-.4, 1.5, 1.5)), (.46, (-.5, 1.3, .3)), (.7, (0, .2, 0)), (1, (0, 0, 0))], s)
        chest = key([(0, (0, 0, 0)), (.14, (11, 2, 26)), (.18, (6, 0, 17)), (.33, (-34, -13, -28)), (.46, (-26, -14, -15)), (.57, (-20, -12, -9)), (.8, (-2, -2, 6)), (1, (0, 0, 0))], s)
        head = key([(0, (0, 0, 0)), (.14, (-8, 0, -22)), (.18, (-5, 0, -15)), (.33, (21, 7, 26)), (.46, (17, 7, 18)), (.57, (14, 7, 12)), (.8, (2, 1, -4)), (1, (0, 0, 0))], s)
        side = key([(0, elbow), (.08, (-4, -3, -1)), (.2, (-4, -2, 1)), (.35, (-2, -1, 3)), (.45, (-2, -1, 3)), (.55, (-4, 0, 1)), (.75, (-4, -2, 0)), (.95, elbow), (1, elbow)], s)
        if .1 < s < .5:  # From here on his elbow has to be where it was in the blow as it stood.
            then = pack.was[pack.clips['strike']['first'] + i - 1]
            own = K.unit(then[rider.CHEST][:, :3].T @ (R.at(then[rider.R_FORE], rider.E) - R.at(then[rider.CHEST], rider.S)))
            rider.was = K.unit(rider.was + (own - rider.was) * R.smooth(s, .1, .19))
        if i:  # As his arm swings past straight, the elbow stays on the side it was on.
            side = K.unit(side) + 2.5 * rider.was * float(R.smooth(s, 0, .1)) * (1 - float(R.smooth(s, .75, .95)))
        rein = rider.rein + [0, key([(0, 0), (.2, -.8), (.36, 1.2), (.7, 0), (1, 0)], s), 0]
        rider.pose(m, m[1], hips, (0, 0, 0), chest, head, grip, K.turn((0, 0, 1), sweep) @ late.blade(swing, out, roll), side, rein=rein)
    for i, m in enumerate(march):  # His fist rides on his thigh.
        rise, lag = late.rising(i / len(march))
        rider.pose(m, m[1], hips=(0, .9 * rise, 1.9 * rise), chest=(-6 - 7 * rise, 0, 0), head=(4 + 6 * rise, 0, 0), grip=low + [-.3, .5 * rise + .3 * lag, .3 + 1.5 * lag],
                   axes=late.blade(-9 + 6 * lag, 10, 0), elbow=elbow, rein=rider.rein + [0, .3 + .4 * rise, .15])
    for m, w, was in going_down(pack, rest):
        eased(m, pack, rest, w, was, swung=True)
    pack.rows[0] = rest


CARRY = (-8.4, 1.4, 27.2), (-17, 5, 0), (-4, -4, 0)  # Where the grip is, how the blade points (`riders_late.blade`), and where his elbow is.
# --- The Cuirassier ----------------------------------------------------------------------


def cuirassier(pack):
    """The butt on his thigh and the muzzle up, as the cuirassiers of Wallhausen's "Kriegskunst zu Pferdt" (1616) ride. To fire he brings
    the pistol up and levels it over the horse's neck, as before."""
    hold = K.Hold((-12.5, -4.4, 38.4), *late.aimed(*late.LEVELLED)[:, :2].T)
    nape = late.joint(pack.rows[1:140], late.HEAD, late.CHEST)
    rider = K.Rider(waist=(0, -1.74, 32.13), nape=nape, right=((-3.7, -2.5, 36.0), (-8.1, -3.9, 35.7)), left=((3.8, -1.3, 35.9), (5.5, 1.5, 32.4)),
                    hold=hold, rein=(.9, 5.7, 32.), rein_axes=((.35, .1, .95), (-.35, .9, .05)),
                    hips=((1.91, -1.7, 27.1), (-1.9, -1.89, 27.1)), knees=((5.49, .75, 22.44), (-5.45, .58, 22.42)), feet=((8.3, 1.6, 17.), (-8.3, 1.6, 17.)))
    pack.J |= {'r.upper': rider.S, 'r.fore': rider.E, 'r.hand': rider.W, 'l.upper': rider.SL, 'l.fore': rider.EL}
    rest, key, strike, march = square(pack), K.spline, pack.clip('strike'), pack.clip('march')
    low, muzzle, elbow = np.array(PISTOL[0]), PISTOL[1], np.array(PISTOL[2])
    rider.pose(rest, rest[1], grip=low, axes=late.aimed(*muzzle), elbow=elbow)
    riding_out(pack, rest)
    for i, m in enumerate(strike):
        s = i / (len(strike) - 1)
        # From .2 to .6 these are the keys of `riders_late.cuirassier`.
        start = key([(0, 0), (.36, 0), (.44, 1), (.62, .25), (.8, 0), (1, 0)], s)
        round_, up, cant = key([(0, muzzle), (.1, (12, 46, 24)), (.2, (0, 2, 34)), (.355, (0, -1, 36)), (.40, (2, 38, 30)), (.47, (2, 30, 28)), (.6, (6, 14, 24)),
                                (.8, (14, 42, 18)), (.98, muzzle), (1, muzzle)], s)
        grip = key([(0, low), (.1, (-7.2, 6.6, 35.2)), (.2, (-4., 10.3, 38.8)), (.355, (-3.9, 10.7, 38.7)), (.40, (-4.2, 8.4, 40.6)), (.47, (-4.2, 8.9, 40.)), (.6, (-4.6, 9.2, 38.4)),
                    (.8, (-7.4, 5.8, 33.6)), (.98, low), (1, low)], s)
        chest = key([(0, (0, 0, 0)), (.2, (-8, 0, -24)), (.355, (-9, 0, -26)), (.41, (5, 0, -18)), (.5, (1, 0, -20)), (.62, (-4, 0, -18)), (.95, (0, 0, 0)), (1, (0, 0, 0))], s)
        head = key([(0, (0, 0, 0)), (.2, (5, -3, 20)), (.355, (5, -4, 22)), (.41, (-5, 0, 15)), (.62, (2, 0, 14)), (.95, (0, 0, 0)), (1, (0, 0, 0))], s)
        side = key([(0, elbow), (.2, (-3, 0, -3)), (.62, (-3, 0, -3)), (.95, elbow), (1, elbow)], s)
        rider.pose(m, m[1], (0, -.3 * start, 0), (2 * start, 0, 0), chest, head, grip, late.aimed(round_, up, cant), side)
    for i, m in enumerate(march):
        rise, lag = late.rising(i / len(march))
        rider.pose(m, m[1], hips=(0, .7 * rise, 1.4 * rise), chest=(-4 - 5 * rise, 0, 0), head=(3 + 4 * rise, 0, 0), grip=low + [-.2, .4 * rise + .3 * lag, .3 + 1.2 * lag],
                   axes=late.aimed(muzzle[0], muzzle[1] - 3 + 5 * lag, muzzle[2]), elbow=elbow, rein=rider.rein + [0, .3 + .4 * rise, .15])
    for m, w, was in going_down(pack, rest):
        eased(m, pack, rest, w, was)
    pack.rows[0] = rest


PISTOL = (-8.8, 3.8, 29.4), (16, 52, 10), (-4, -4, -1)  # Where the grip is, which way the barrel points (`riders_late.aimed`), and where his elbow is.


# --- The Keshig ----------------------------------------------------------------------


def keshig(pack):
    """The bow hand low by the front of the saddle, the elbow bent, so that the bow stands upright beside the horse's neck and is seen from every
    side. The arrow, its nock at the string, lies down along the lower limb. To shoot he raises the bow, draws and looses, as before. He rides
    with the bow there too, and the reins in his other hand."""
    B, rest = bows(), square(pack)
    seat = np.eye(4)

    def ride(m, seat, pose, low, droop=None):
        """`low`: how far his left elbow is folded and the arrow dropped along the bow. `droop`: how far the elbow of his string hand
        hangs down, which he lifts to draw; as `low` if not given."""
        bones, droop = B.rider(**pose), low if droop is None else droop
        hand = B.at(bones[26], B.N)
        if low > 0:
            chest, arm, bow = bones[19], bones[21], bones[22]
            folded = arm @ B.about(B.SIDE, FOLD * low, ELBOW_L) @ np.linalg.inv(arm) @ bow
            turn = folded @ np.linalg.inv(bow)
            nock = B.at(bones[27], B.N)
            bones[22], bones[27] = folded, turn @ bones[27]
            hand = hand + pose['hold'] * (B.at(bones[27], B.N) - nock)
            # The arrow stays with its nock in his hand.
            bones[30] = turn @ bones[30] @ B.about(B.ALONG, ASIDE * low, B.N) @ B.about(B.SIDE, -DROP * low, B.N)
            bones[30] = B.shift(hand - B.at(bones[30], B.N)) @ bones[30]
        for k, bone in bones.items():
            m[k] = (seat @ bone)[:3]
        if droop > 0:
            upper, fore = pack.b['r.upper'], pack.b['r.fore']
            way = m[19][:, :3] @ (K.unit(B.E_R - B.S_R) * (1 - droop) + K.unit(ELBOW) * droop)
            bend(m, upper, fore, B.S_R, B.E_R, B.N, R.at(m[19], B.S_R), R.at(seat[:3], hand), way)

    ride(rest, seat, LOWERED, 1)
    riding_out(pack, rest)
    strike = pack.clip('strike')
    keys = {t: k for t, k in B.KEYS.items() if .2 <= t <= .6} | {0.: LOWERED, .21: B.FULL, .76: dict(B.KEYS[.76], **MIDWAY), .95: LOWERED, 1.: LOWERED}
    B.KEYS = keys
    for i, m in enumerate(strike):
        s = i / (len(strike) - 1)
        ride(m, np.vstack([m[18], [0, 0, 0, 1]]), B.strike(s), 1 - R.smooth(s, 0, .19) + R.smooth(s, .74, .95))
    for i, m in enumerate(pack.clip('march')):
        bob = np.sin(4 * np.pi * i / 60)
        ride(m, np.vstack([m[18], [0, 0, 0, 1]]), dict(LOWERED, lift=LOWERED['lift'] + 1.6 * bob, lean=4 + 1.5 * bob, hold=0., arrow=0., hand=B.REIN_HAND), 1, 0)
        m[31] = B.drawn_up(np.vstack([m[3], [0, 0, 0, 1]]), R.at(m[pack.b['r.fore']], B.FIST))[:3]
    for m, w, t in going_down(pack, rest):
        gone = R.smooth(t, 0, .2)
        lift, spread, cant = R.curve(B.BOW_ARM, t)
        falls = dict(B.REST, lift=lift, spread=spread, cant=cant, slack=B.SLACK * gone, hold=1 - gone, arrow=1 - gone, hand=B.BACK_HAND + R.curve(B.FREE_HAND, t))
        head, chest = m[20].copy(), np.vstack([m[19], [0, 0, 0, 1]])
        ride(m, chest, {k: v * (1 - w) + LOWERED.get(k, B.BACK_HAND) * w for k, v in falls.items()}, w)
        m[20] = R.between(head, m[20], w, B.NK)
    pack.rows[0] = rest


def bows():
    """`tools/art/keshig/build.py`, which has his joints and his bow."""
    import importlib.util
    spec = importlib.util.spec_from_file_location('keshig_build', HERE.parents[1] / 'keshig/build.py')
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    LOWERED.setdefault('slack', module.SLACK)
    return module


LOWERED = dict(yaw=32, lean=0, lift=-59, spread=-15, cant=24, look=-52, arrow=1., hold=1., let=0.)
FOLD, ELBOW_L = 44, np.array([7.28, 4.56, 37.13])  # The bend of his left elbow, and where it is.
DROP, ASIDE = 62, 30  # How far the arrow hangs down from the aim, and how far out from the bow, past his hand and his thigh.
ELBOW = -5, -3, -7
MIDWAY = dict(yaw=0, lift=-28, spread=-6, cant=28)


# --- The Horseman ----------------------------------------------------------------------


def horseman(pack):
    """The spear upright, his fist on it at his waist. To strike he lifts it beside his ear, point down, and thrusts, as before."""
    rest, b, J = square(pack), pack.b, pack.J
    move, way, pole = (np.array(v, float) for v in SPEAR)
    rest[b['r.hand']] = rest[b['weapon']] = R.about(R.turn(*way), J['r.hand'], J['r.hand'] + move)
    came = bend(rest, b['r.upper'], b['r.fore'], J['r.upper'], J['r.fore'], J['r.hand'], J['r.upper'], J['r.hand'] + move, pole)
    assert np.allclose(came, J['r.hand'] + move), came
    riding_out(pack, rest)
    strike = pack.clip('strike')
    for i, m in enumerate(strike):
        s = i / (len(strike) - 1)
        w = 1 - R.smooth(s, 0, .16) + R.smooth(s, .66, .95)
        if w > 0 and not HELD[0] <= s <= HELD[1]:
            eased(m, pack, rest, w)
    for m in pack.clip('march'):
        eased(m, pack, rest, 1)
    for m, w, was in going_down(pack, rest):
        eased(m, pack, rest, w, was)
    pack.rows[0] = rest


SPEAR = (-.1, 1.6, -5.2), (-3, 2, 0), (-.8, -1, -.5)  # How far the fist comes down, how the shaft leans, and where his elbow is.


def horse_only(pack):
    """The Knight and the Cataphract carry their lances upright, as they should. Only the horse stood with a hoof in the air."""
    rest = square(pack)
    riding_out(pack, rest)
    list(going_down(pack, rest))
    pack.rows[0] = rest


UNITS = {'cavalry': cavalry, 'cuirassier': cuirassier, 'keshig': keshig, 'horseman': horseman, 'rider': horse_only, 'cataphract': horse_only}


def made(pack):
    if pack.fresh:
        UNITS[pack.unit](pack)
        for name in pack.clips:  # The last hundredths, so that every join is exact.
            if name == 'strike' or name.startswith('fall'):
                pack.clip(name)[0] = pack.rows[0]
        pack.clip('strike')[-1] = pack.rows[0]
    return pack


def rested(unit, root):
    """A pack with its rest and the standing clip made from it, or None if it had them."""
    import idle
    p = Pack(unit, root)
    if not p.fresh:
        return None
    made(p).write()
    data, p.list = idle.made(p.folder, unit)
    (p.folder / 'poses.f32').write_bytes(data.tobytes())
    (p.folder / 'manifest.json').write_text(json.dumps(p.list, sort_keys=True) + '\n')
    return p


def verify():
    """Processors differ in the last digits, as `idle.py --verify` allows too."""
    for unit in UNITS:
        with tempfile.TemporaryDirectory() as root:
            folder, now = Path(root) / f'unit-{unit}', PACKS / f'unit-{unit}'
            if unit in MADE:
                subprocess.run([sys.executable, HERE.parent / 'units' / MADE[unit], unit, '--out', root], check=True, stdout=subprocess.DEVNULL)
            else:
                folder.mkdir()
            for file in () if unit in MADE else ('manifest.json', 'poses.f32', 'mesh.v', 'mesh.i', 'skin.v'):
                (folder / file).write_bytes(subprocess.check_output(['git', 'show', f'{BUILT}:assets/tabletop/unit-{unit}/{file}'], cwd=HERE))
            p = rested(unit, Path(root))
            assert p, f'{unit}: the pack it starts from has a rest already'
            told = json.loads((now / 'manifest.json').read_text())
            a, b = (np.frombuffer((d / 'poses.f32').read_bytes(), '<f4') for d in (folder, now))
            assert a.shape == b.shape and np.abs(a - b).max() < 1e-4, f'{unit}: poses.f32 is not what this makes'
            for d, home in ((told, now), (p.list, folder)):
                mine = hashlib.sha256((home / 'poses.f32').read_bytes()).hexdigest()
                assert d['sha256'].pop('poses.f32') == mine, f'{home}: manifest.json has another hash for poses.f32'
            assert told == p.list, f'{unit}: manifest.json is not what this makes'
    print('Every rest is what this makes')


if __name__ == '__main__':
    if sys.argv[1:] == ['--verify']:
        verify()
    else:
        for unit in sys.argv[1:] or UNITS:
            print(unit, 'has its rest' if rested(unit, PACKS) else 'had its rest')
