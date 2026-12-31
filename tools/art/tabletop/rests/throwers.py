"""Let six of the 3D map's foot soldiers stand at ease, and take up their weapon from there: Barbarian Spearman, Gaesatae, Peltast,
Tagmatic Soldier, Eagle Warrior and Warak'aq.

    python3 tools/art/tabletop/rests/throwers.py [UNIT ...]    change assets/tabletop/unit-<unit>/, then make their standing clips
    python3 tools/art/tabletop/rests/throwers.py --verify      make them again and compare with the packs

It changes a pack as it finds it, whatever its walk is, and a second run changes nothing. It needs NumPy and the repository's history:
the ways into and out of the blow are mixed from the rows as they stood at SOURCE. These it writes:
  row 0    the man at ease
  march    his arms and what they hold; trunk and legs stay
  strike   from rest to the drawn-back weapon before 28 % and home again after 45 %. The rows between stay as they are, bit for bit
  fall     the first rows, which now leave from rest
A pose is taken apart into where hips, chest, head, hands and feet are. Two poses are mixed in those numbers and the limbs follow, so
that no limb gets shorter on its way. Units are map units: x to his left, y ahead, z up.
spears.py and peoples.py run this as their last step. After pikes.py and roll.py run it by hand."""
import hashlib, json, subprocess, sys
from pathlib import Path
import numpy as np

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path[:0] = [str(HERE.parent), str(HERE.parent / 'units')]
import idle  # noqa: E402
from idle import BONES, PACKS, about, at, onto, turned  # noqa: E402
from figures import B, Rig, euler, part_way, square, step, unit, vector  # noqa: E402

SOURCE = 'be8a55bcc9'
WEAPON, SHIELD = 19, 20
UP = np.array([0, 0, 1.])
KEPT = .28, .45  # These rows of the blow are never touched: the hit is at .35.
STONE = 2.772
CLEAR = .08  # A shaft that stands on the stone is so far above it that no rounding puts it inside.
ARM, LEG = ('upperarm', 'lowerarm', 'hand'), ('thigh', 'calf', 'foot')


def bend(p, q, r):
    """The way the middle joint of a limb points out."""
    along = unit(r - p)
    return unit((q - p) - along * (along @ (q - p)))


def lean(a, b, t):
    """From one place to another, seen from the shoulder: round it, not through it."""
    m, n = np.linalg.norm(a), np.linalg.norm(b)
    return turned(vector(onto(a / m, b / n)) * t) @ (a / m) * (m + (n - m) * t)


def elbow(a, b, end, t, way=0):
    """The way an elbow points between two poses, each the hand's place from the shoulder and the elbow's way. Both ways are carried to where
    the hand now is and the angle between them is shared, so that the elbow goes round the arm and never through it. That is the short way
    round, or, where neither is short, the one nearest to `way` degrees, the same in every row."""
    along = unit(end)
    p, q = (onto(unit(hand), along) @ unit(pole) for hand, pole in (a[:2], b[:2]))
    turn, way = np.arctan2(along @ np.cross(p, q), p @ q), np.radians(way)
    return turned(along * (way + (turn - way + np.pi) % (2 * np.pi) - np.pi) * t) @ p


def even(a, b, x):
    """From 0 to 1 at one pace, but for a soft start and end."""
    soft = .1
    t = np.clip((x - a) / (b - a), 0, 1)
    first, last = min(t, soft), max(t - (1 - soft), 0)
    return (first ** 2 / (2 * soft) + max(min(t, 1 - soft) - soft, 0) + last - last ** 2 / (2 * soft)) / (1 - soft)


class Man:
    """A pack taken apart. `grips` are where, in the mesh, each hand holds its thing, and `bar` the way the weapon points."""

    def __init__(self, folder, unit_):
        self.folder, self.name = folder, unit_
        self.list = json.loads((folder / 'manifest.json').read_text())
        self.poses = np.frombuffer((folder / 'poses.f32').read_bytes(), '<f4').reshape(-1, self.list['bones'], 3, 4).copy()
        then = lambda f: subprocess.run(['git', '-C', str(ROOT), 'show', f'{SOURCE}:assets/tabletop/unit-{unit_}/{f}'],  # noqa: E731
                                        check=True, capture_output=True).stdout
        old = json.loads(then('manifest.json'))
        rows = np.frombuffer(then('poses.f32'), '<f4').reshape(-1, old['bones'], 3, 4).astype(float)
        clip = lambda n: rows[old['clips'][n]['first']:][:old['clips'][n]['count']]  # noqa: E731
        self.was = {n: clip(n) for n in ('strike', 'fall', 'march')}
        self.J = J = idle.joints(np.concatenate([self.was['march'], self.was['strike']]))
        self.grips = {s: self.middle(B[f'hand_{s}']) for s in 'lr'}
        self.rig = Rig(J, self.list['bones'], self.grips)
        self.rig.toe = {}
        for s in 'lr':
            p = idle.corners(folder, B[f'foot_{s}'])
            p = p[p[:, 2] < 4.5]
            way = np.linalg.svd((p - p.mean(0))[:, :2], full_matrices=False)[2][0]
            self.rig.toe[s] = np.r_[way * np.sign(way[1]), 0]

    def middle(self, bone):
        p = idle.corners(self.folder, bone)
        return (p.min(0) + p.max(0)) / 2

    def rows(self, name):
        c = self.list['clips'][name]
        return slice(c['first'], c['first'] + c['count'])

    # --- A row of poses as numbers, and back -------------------------------------------------------------------------

    def solved(self, names, s, start, knee, end):
        """How the two long bones of a limb turn if they only bend."""
        p, q, r = (self.J[f'{n}_{s}'] for n in names)
        n0, n1 = np.cross(q - p, r - q), np.cross(knee - start, end - knee)
        return square(knee - start, n1) @ square(q - p, n0).T, square(end - knee, n1) @ square(r - q, n0).T

    def read(self, m):
        J = self.J
        out = {'pelvis': at(m[1], J['pelvis']), 'turns': m[1:7, :, :3].copy()}
        for names, k in ((ARM, 'a'), (LEG, 'l')):
            for s in 'lr':
                a, b, c = (f'{n}_{s}' for n in names)
                start, knee, end = at(m[B[a]], J[a]), at(m[B[b]], J[b]), at(m[B[c]], J[c])
                one, two = self.solved(names, s, start, knee, end)
                out[f'{k}_{s}'] = {'end': end - start if k == 'a' else end, 'pole': bend(start, knee, end), 'turn': m[B[c], :, :3].copy(),
                                   'one': vector(m[B[a], :, :3] @ one.T) @ unit(knee - start), 'two': vector(m[B[b], :, :3] @ two.T) @ unit(end - knee)}
        # Things: how each has turned, and which place of it is in the hand.
        for b, s in self.things():
            hand = m[B[f'hand_{s}']]
            whole = np.linalg.det(m[b, :, :3]) > .5  # A thing that is thrown shrinks to nothing, and there is a new one later.
            place = np.linalg.solve(m[b, :, :3], at(hand, self.grips[s]) - m[b, :, 3]) if whole else self.grips[s]
            out[b] = m[b, :, :3].copy(), place, (hand[:, :3].T @ m[b, :, :3], hand[:, :3].T @ (m[b, :, 3] - hand[:, 3]))
        back = np.linalg.inv(np.r_[m[4], [[0, 0, 0, 1]]])
        for b in self.worn():
            out[b] = back[:3, :3] @ m[b, :, :3], back[:3, :3] @ m[b, :, 3] + back[:3, 3]
        return out

    def things(self):
        """The bones in his hands, each with its hand."""
        return [(WEAPON, 'r'), (SHIELD, 'l')] + ([(b, 'r') for b in (21, 22, 23)] if self.name == 'warakaq' else [])

    def worn(self):
        return [] if self.name == 'warakaq' else range(21, self.list['bones'])

    def write(self, q):
        J, m = self.J, np.tile(np.eye(3, 4), (self.list['bones'], 1, 1))
        for b, turn in zip(range(1, 7), q['turns']):
            joint = J[BONES[b]]
            m[b] = about(turn, joint, q['pelvis'] if b == 1 else at(m[b - 1], joint))
        for names, k, root in ((ARM, 'a', 4), (LEG, 'l', 1)):
            for s in 'lr':
                a, b, c = (f'{n}_{s}' for n in names)
                v, start = q[f'{k}_{s}'], at(m[root], J[a])
                end = start + v['end'] if k == 'a' else v['end']
                one, two = np.linalg.norm(J[b] - J[a]), np.linalg.norm(J[c] - J[b])
                far = np.linalg.norm(end - start)
                if far > .9995 * (one + two):
                    end, far = start + (end - start) / far * .9995 * (one + two), .9995 * (one + two)
                along = (end - start) / far
                x = (one ** 2 - two ** 2 + far ** 2) / (2 * far)
                knee = start + along * x + unit(v['pole'] - along * (along @ v['pole'])) * np.sqrt(max(one ** 2 - x ** 2, 0))
                upper, lower = self.solved(names, s, start, knee, end)
                for name, turn, joint, place in ((a, turned(v['one'] * unit(knee - start)) @ upper, J[a], start), (b, turned(v['two'] * unit(end - knee)) @ lower, J[b], knee), (c, v['turn'], J[c], end)):
                    m[B[name]] = about(turn, joint, place)
        for b, s in self.things():
            turn, place, still = q[b]
            hand = m[B[f'hand_{s}']]
            m[b] = np.c_[hand[:, :3] @ still[0], at(hand, still[1])] if still else about(turn, place, at(hand, self.grips[s]))
        for b in self.worn():
            turn, place = q[b]
            m[b] = np.c_[m[4, :, :3] @ turn, at(m[4], place)]
        return m

    def mixed(self, a, b, body, feet, arms, lift=(0, 0), via=None, clear=(0, 0, 0), way=0, weapon=None):
        """Between two poses. Each share is 0 for the first: of the trunk, of the left and the right foot, and of both arms.
        `clear` turns the weapon out of the straight way, in degrees about x, y and z and most in the middle, so that it passes his forearm.
        `weapon` is the share of the turn of his right hand and the weapon in it, if that is not the arm's."""
        out = {'pelvis': a['pelvis'] + (b['pelvis'] - a['pelvis']) * body,
               'turns': np.array([part_way(p, q, body) for p, q in zip(a['turns'], b['turns'])])}
        for k, shares in (('a', arms), ('l', feet)):
            for i, s in enumerate('lr'):
                p, q, t = a[f'{k}_{s}'], b[f'{k}_{s}'], shares[i]
                mid = {n: p[n] + ((q[n] - p[n] + np.pi) % (2 * np.pi) - np.pi) * t for n in ('one', 'two')}  # Twists about the bone itself.
                mid['turn'] = part_way(p['turn'], q['turn'], t if weapon is None or (k, s) != ('a', 'r') else weapon)
                if k == 'l':
                    mid['pole'] = lean(p['pole'], q['pole'], t)
                    mid['end'] = p['end'] + (q['end'] - p['end']) * t + UP * lift[i] * np.sin(np.pi * t) ** 2
                else:
                    mid['end'] = lean(p['end'], q['end'], t)
                    if via is not None and s == 'r':  # Out of the straight way by so much, most in the middle.
                        mid['end'] = mid['end'] + np.asarray(via) * 4 * t * (1 - t)
                    mid['pole'] = elbow((p['end'], p['pole']), (q['end'], q['pole']), mid['end'], t, way if s == 'r' else 0)
                out[f'{k}_{s}'] = mid
        for b_, s in self.things():
            t = arms['lr'.index(s)] if weapon is None or b_ != WEAPON else weapon
            if t in (0, 1):
                out[b_] = (a, b)[int(t)][b_]
                continue
            aside = turned(np.radians(clear) * 4 * t * (1 - t)) if b_ == WEAPON else np.eye(3)
            out[b_] = aside @ part_way(a[b_][0], b[b_][0], t), a[b_][1] + (b[b_][1] - a[b_][1]) * t, None
        for b_ in self.worn():
            out[b_] = part_way(a[b_][0], b[b_][0], body), a[b_][1] + (b[b_][1] - a[b_][1]) * body
        return out

    # --- The man at ease ---------------------------------------------------------------------------------------------

    def ease(self, e):
        """Row 0 from a few numbers (see MEN)."""
        J, rig = self.J, self.rig
        m = rig.rest.copy()
        facing = lambda a, b: np.degrees(np.arctan2(*(J[a] - J[b])[[1, 0]]))  # noqa: E731
        hips, chest = (np.array(e[n], float) for n in ('hips', 'chest'))
        hips[0] += facing('thigh_l', 'thigh_r')
        chest[0] += facing('upperarm_l', 'upperarm_r')
        ends = {}
        for s in 'lr':
            x, y, out = e[f'foot_{s}']
            ends[s] = np.array([x, y, J[f'foot_{s}'][2]]), out - np.degrees(np.arctan2(rig.toe[s][0], rig.toe[s][1]))
        # He stands as high as his straighter leg lets him.
        place = np.r_[e['over'], 0.]
        long = {s: sum(np.linalg.norm(J[f'{b}_{s}'] - J[f'{a}_{s}']) for a, b in (('thigh', 'calf'), ('calf', 'foot'))) for s in 'lr'}
        turn = euler(*hips)
        tops = []
        for s in 'lr':
            hip = turn @ (J[f'thigh_{s}'] - J['pelvis']) + place
            tops.append(ends[s][0][2] + np.sqrt((e['straight'] * long[s]) ** 2 - ((hip - ends[s][0])[:2] ** 2).sum()) - hip[2])
        place[2] = min(tops)
        rig.trunk(m, place - J['pelvis'], hips, chest, e['head'])
        for s, side in (('l', 1), ('r', -1)):
            end, yaw = ends[s]
            to = np.radians(e[f'foot_{s}'][2] * .7 + side * 4)
            rig.limb(m, LEG, s, 1, end, euler(yaw), np.array([np.sin(to), np.cos(to), .1]))
        for s in 'lr':
            self.held(m, s, e[f'hand_{s}'])
        # What hangs on his back hangs straight again.
        for b in self.worn():
            m[b] = m[4]
        return m

    def held(self, m, s, h):
        """A hand at a place, counted from its shoulder in his chest's frame, with its thing. `d` is the way that points, `flip` says that
        the hand holds it the other way round than in the blow, `slide` how far up the shaft, `butt` where on the stone it stands."""
        grip = at(m[4], self.J[f'upperarm_{s}']) + m[4, :, :3] @ np.array(h['at'], float)
        pole = m[4, :, :3] @ np.array(h['pole'], float)
        if s == 'l':
            turn = m[4, :, :3] @ euler(*h['turn'])
            self.rig.hand(m, s, grip, turn, pole, [SHIELD])
            return
        bar, slide = self.bar(), h.get('slide', 0)
        if 'butt' in h:  # It stands on the stone there, and the hand is as far up the shaft as that takes.
            d = grip - [*h['butt'], STONE + CLEAR]
            slide = np.linalg.norm(d) + ((idle.corners(self.folder, WEAPON) - self.grips['r']) @ bar).min()
            d = unit(d)
            self.carried = {'d': d, 'slide': slide}
        else:
            d = unit(h['d'])
        flip = -1 if h.get('flip') else 1
        if 'hang' in h:  # A sling: the hand is easy, and what it holds hangs down.
            turn = self.rig.easy(m, s, grip, pole)
            turn = turn @ euler(*h['hang'])
            self.rig.hand(m, s, grip, turn, pole)
            for b, _ in self.things():
                if b != SHIELD:
                    m[b] = about(onto(-UP, unit(h.get('swing', -UP))), self.grips[s], at(m[B['hand_r']], self.grips[s]))
            return
        turn = self.rig.swung(m, s, grip, bar, d * flip, pole)
        self.rig.hand(m, s, grip, turn, pole)
        t = turn
        if flip < 0:
            side = unit(np.cross(d, UP if abs(d[2]) < .9 else [0, 1., 0]))
            t = turned(side * np.pi) @ turn
        t = turned(d * np.radians(h.get('roll', 0))) @ t
        m[WEAPON] = about(t, self.grips[s] + bar * slide, at(m[B['hand_r']], self.grips[s]))

    # --- His clips ---------------------------------------------------------------------------------------------------

    def strike(self, rest, e):
        """The blow of SOURCE, left from rest and come home to it. The rows about the hit are the pack's own."""
        rows, was = self.poses[self.rows('strike')].copy(), self.was['strike']
        last = len(rows) - 1
        low, high = int(np.floor(KEPT[0] * last)), int(np.ceil(KEPT[1] * last))
        ease = self.read(rest)
        go, home = ({**d, **e.get(n, {})} for d, n in ((GO, 'go'), (HOME, 'home')))
        for i in [*range(low), *range(high + 1, last + 1)]:
            out = i > high
            part = home if out else go
            k = i / last
            share = {n: float(step(*part[n], k)) for n in ('body', 'foot_l', 'foot_r', 'hand_l', 'hand_r')}
            if 'weapon' in part:
                share['weapon'] = even(*part['weapon'], k)
            if out:
                share = {n: 1 - v for n, v in share.items()}
            rows[i] = self.write(self.mixed(ease, self.read(was[i]), share['body'], (share['foot_l'], share['foot_r']),
                                            (share['hand_l'], share['hand_r']), part['lift'], part.get('via'), part.get('clear', (0, 0, 0)), part.get('way', 0), share.get('weapon')))
        rows[0] = rows[last] = rest
        return rows

    def fall(self, rest, e):
        """The fall, left from rest: trunk, legs and shield arm are soon in the old one. Who begins that with his weapon up (`land`) does not lift
        it first: his hand goes from where it was to where it lies in the end, and what it held drops out of it to where that lies."""
        rows, was = self.poses[self.rows('fall')].copy(), self.was['fall']
        ease = self.read(rest)
        part = FALL | e.get('fall', {})
        if 'land' not in part:
            for i in range(part['arms']):
                body, feet, arms = (float(step(0, part[n], i)) for n in ('body', 'feet', 'arms'))
                rows[i] = self.write(self.mixed(ease, self.read(was[i]), body, (feet, feet), (arms, arms), (.6, .6)))
            return rows
        go, land = part['go'], part['land']
        shaft = idle.corners(self.folder, WEAPON)
        low = lambda m: (shaft @ m[2, :3] + m[2, 3]).min()  # noqa: E731
        # The arm as the chest sees it, at rest and at the end.
        seen = lambda m: (m[4, :, :3].T @ self.read(m)['a_r']['end'], m[4, :, :3].T @ self.read(m)['a_r']['pole'], m[4, :, :3].T @ m[B['hand_r'], :, :3])  # noqa: E731
        a, z = seen(rest), seen(was[land])
        twist = [self.read(m)['a_r'] for m in (rest, was[land])]
        for i in range(land):
            body, feet, left = (float(step(0, part[n], i)) for n in ('body', 'feet', 'arms'))
            q = self.mixed(ease, self.read(was[i]), body, (feet, feet), (left, 0), (.6, .6))
            t, chest = float(step(0, land, i)), q['turns'][3]
            end = lean(a[0], z[0], t)
            q['a_r'] = {'end': chest @ end, 'pole': chest @ elbow(a, z, end, t), 'turn': chest @ part_way(a[2], z[2], t),
                        **{n: twist[0][n] + ((twist[1][n] - twist[0][n] + np.pi) % (2 * np.pi) - np.pi) * t for n in ('one', 'two')}}
            rows[i] = self.write(q)
            if 0 < i <= go:  # He sinks: what stood on the stone slides up through his hand.
                rows[i, WEAPON, 2, 3] += max(min(low(rest[WEAPON]), STONE + CLEAR) - low(rows[i, WEAPON]), 0)
        grip = ease[WEAPON][1]
        rows[land:, WEAPON] = was[land:, WEAPON]
        rows[land:, WEAPON, :2, 3] += part.get('nearer', (0, 0))
        start, end = rows[go, WEAPON].astype(float), rows[land, WEAPON].astype(float)
        here, there = at(start, grip), at(end, grip)
        along = (shaft - self.grips['r']) @ self.bar()
        line = self.grips['r'] + np.linspace(along.min(), along.max(), 60)[:, None] * self.bar()
        for i in range(go + 1, land):
            t = (i - go) / (land - go)
            if 'nearer' in part:  # Beside his hand as that goes down.
                hand, last = (at(rows[k, B['hand_r']], self.grips['r']) for k in (i, land))
                place = hand + (there - last) * t
            else:
                place = here + (there - here) * [t, t, t ** 2]
            place = place + [part['aside'] * np.sin(np.pi * t), 0, 0]
            m = about(part_way(start[:, :3], end[:, :3], t), grip, place)
            m[2, 3] += max(min(low(start), STONE) * (1 - t) + low(end) * t - low(m), 0)  # Never under the ground it lands on.
            if 'nearer' in part:  # Nor through the stone while it is over it.
                p = line @ m[:, :3].T + m[:, 3]
                m[2, 3] += np.clip((13.6 - np.hypot(p[:, 0], p[:, 1])) / 1.6 * (STONE + .45 - p[:, 2]), 0, np.maximum(STONE + .45 - p[:, 2], 0)).max()
            rows[i, WEAPON] = m
        return rows

    def march(self, e):
        """The march with what he holds carried as at rest: both hands rise and sink a little with each step and swing with the chest."""
        rows = self.poses[self.rows('march')].astype(float)
        n = len(rows)
        for i, m in enumerate(rows):
            once, twice = np.sin(2 * np.pi * i / n), np.sin(4 * np.pi * i / n)
            for s, way in (('r', 1), ('l', -1)):
                h = {**e[f'hand_{s}'], **e.get(f'march_{s}', {})}
                if 'butt' in h:  # He lifts it off the stone and carries it as it stood, or as `march_r` says.
                    del h['butt']
                    h = self.carried | h
                h['at'] = np.array(h['at'], float) + [0, .6 * way * once, .3 * twice]
                if s == 'l':
                    h['turn'] = np.array(h['turn'], float) + [2 * once, 1.5 * np.sin(4 * np.pi * (i / n - .1)), 0]
                elif 'hang' in h:
                    h['swing'] = .05 * once, .16 * twice, -1
                self.held(m, s, h)
        return rows

    def made(self):
        """All the pack's rows but the standing clip, which idle.py makes."""
        e, out = MEN[self.name], self.poses.copy()
        rest = self.ease(e).astype('<f4').astype(float)
        out[0] = rest
        for name, rows in (('march', self.march(e)), ('strike', self.strike(rest, e)), ('fall', self.fall(rest, e))):
            out[self.rows(name)] = rows
        return out

    def bar(self):
        """The way the weapon points in the mesh, from its butt to its point."""
        p = idle.corners(self.folder, WEAPON)
        axis = np.linalg.svd(p - p.mean(0), full_matrices=False)[2][0]
        far = (p - self.grips['r']) @ axis
        return axis * (1 if far.max() > -far.min() else -1)


# When, as shares of the blow, each part of him leaves rest and is in the old blow, and when it goes home again. `lift` is how high each
# foot steps, left and right, `via` how far his right hand goes out of the straight way, and
# `weapon` when the weapon turns, at one pace, if not with the arm. FALL counts rows.
GO = {'body': (0, .22), 'foot_r': (.01, .12), 'foot_l': (.10, .23), 'hand_l': (0, .2), 'hand_r': (0, .21), 'lift': (1.6, 1.4)}
HOME = {'body': (.55, .98), 'foot_l': (.62, .78), 'foot_r': (.79, .95), 'hand_l': (.6, .97), 'hand_r': (.62, .98), 'lift': (1.6, 1.4)}
FALL = {'body': 9, 'feet': 8, 'arms': 12}

# `fall` is for who would lift his weapon as he falls: in row `go` his hand opens, by row `land` what
# it held lies still, and it drops so far `aside`. `nearer` moves where it lies, to his left and ahead, and has it
# fall beside his hand.
# Where a man at ease has his feet (ankles: aside, ahead, and how many degrees the toes point to his left), his hips over the stone, and how
# his trunk is turned: yaw to his left, pitch forward, roll to his left. `straight` is how much of its length the straighter leg uses.
MEN = {
    'barbarian-spearman': {
        'go': {'weapon': (0, .28)}, 'home': {'weapon': (.55, 1)},  # A long spear: at the arm's pace it whips round.
        'foot_l': (3.8, 1.6, 24), 'foot_r': (-3.2, -1.2, -20), 'over': (-.2, -.3), 'straight': .99,
        'hips': (-3, 0, -2), 'chest': (-2, -7, 1), 'head': (-6, 3, 0),
        'hand_r': {'at': (-7.2, 3.6, -1.5), 'pole': (-1, -.3, -.7), 'butt': (-9.0, 6.0)},
        'march_r': {'at': (-4.0, 5.0, -5.2), 'pole': (-.25, -1, -.6), 'd': (-.04, 0, 1), 'slide': 3.1},  # At his chest, elbow in.
        'hand_l': {'at': (4.4, 1.6, -11.3), 'pole': (.8, -1, 0), 'turn': (-8, 0, 0)}},
    'gaesatae': {
        'fall': {'go': 11, 'land': 27, 'aside': -6, 'nearer': (0, 0)},
        'go': {'clear': (0, 25, 0)}, 'home': {'clear': (0, 25, 0)},
        'foot_l': (4.6, 2.4, 24), 'foot_r': (-3.2, -1.2, -20), 'over': (-1.0, -.4), 'straight': .985,
        'hips': (8, 0, -5), 'chest': (8, 0, 3), 'head': (0, 0, 0),
        'hand_r': {'at': (-6.6, 4.6, -4.6), 'pole': (-.8, -.5, -.8), 'butt': (-6.4, 5.8), 'flip': 1},
        'march_r': {'at': (-6.0, 4.8, -2.4)},
        'hand_l': {'at': (4.2, 3.0, -8.8), 'pole': (.8, -1, 0), 'turn': (16, 0, -6)}},
    'peltast': {
        'fall': {'go': 9, 'land': 27, 'aside': -4},
        'go': {'way': -180},  # His hand goes from before him to behind him: the elbow stays behind the arm.
        'home': {'hand_l': (.78, .99), 'hand_r': (.81, .995)},  # First he takes his next javelin out of his shield hand.
        'foot_l': (3.6, 1.8, 22), 'foot_r': (-3.0, -1.8, -20), 'over': (0, -.4), 'straight': .985,
        'hips': (0, 0, 2), 'chest': (-4, 0, 0), 'head': (4, 0, 0),
        'hand_r': {'at': (-4.4, 5.0, -8.4), 'pole': (-.7, -1, 0), 'd': (.30, .62, -.72)},
        'hand_l': {'at': (4.2, 4.0, -7.6), 'pole': (.6, -1, -.2), 'turn': (-10, 0, 0)}},
    'tagmatic-soldier': {
        'fall': {'go': 9, 'land': 27, 'aside': -7.2, 'nearer': (1.6, 0)},
        'go': {'clear': (0, 30, -60)}, 'home': {'clear': (0, 30, -60)},
        'foot_l': (3.4, .8, 18), 'foot_r': (-2.6, -.6, -18), 'over': (.2, -.3), 'straight': .985,
        'hips': (0, 0, 0), 'chest': (0, -2, 0), 'head': (0, 0, 0),
        'hand_r': {'at': (-5.0, 5.6, -1.6), 'pole': (-1, 0, -.3), 'butt': (-7.0, 6.2), 'flip': 1},
        'march_r': {'at': (-5.0, 5.4, .6)},
        'hand_l': {'at': (1.4, 5.2, -7.2), 'pole': (1, -.6, -.2), 'turn': (0, 0, 0)}},
    'eagle-warrior': {
        'fall': {'go': 9, 'land': 31, 'aside': -10},
        'go': {'clear': (-25, 0, 0)},
        'foot_l': (3.8, 1.6, 24), 'foot_r': (-3.4, -1.4, -26), 'over': (.6, -.4), 'straight': .985,
        'hips': (0, 0, 3), 'chest': (0, -2, -2), 'head': (0, 0, 0),
        'hand_r': {'at': (-6, -1.5, -9.8), 'pole': (-.2, -1, -.2), 'd': (-.1, .72, -.68), 'roll': 45},
        'hand_l': {'at': (3.0, 5.4, -7.0), 'pole': (1, -.6, -.2), 'turn': (0, 0, 0)},
        'march_l': {'at': (4.0, 5.8, -6.6)}},
    'warakaq': {
        'home': {'body': (.7, .99), 'hand_r': (.80, .995)},  # And he his next stone.
        'foot_l': (3.4, 1.4, 20), 'foot_r': (-3.2, -1.2, -24), 'over': (-.5, -.4), 'straight': .985,
        'hips': (0, 0, -3), 'chest': (0, 0, 2), 'head': (0, 0, 0),
        'hand_r': {'at': (-4.2, 2.6, -9.8), 'pole': (-.5, -1, 0), 'd': (0, 0, -1), 'hang': (0, 0, 0)},
        'hand_l': {'at': (3.4, 4.8, -7.4), 'pole': (1, -.6, -.2), 'turn': (-10, 0, 0)},
        'march_l': {'at': (4.4, 5.6, -6.8)}},
}


def written(folder, name):
    """A pack at ease, its standing clip too."""
    man = Man(folder, name)
    rows = man.made()
    man.list['sha256']['poses.f32'] = hashlib.sha256(rows.tobytes()).hexdigest()
    (folder / 'poses.f32').write_bytes(rows.tobytes())
    (folder / 'manifest.json').write_text(json.dumps(man.list, sort_keys=True) + '\n')
    data, listed = idle.made(folder, name)
    (folder / 'poses.f32').write_bytes(data.tobytes())
    (folder / 'manifest.json').write_text(json.dumps(listed, sort_keys=True) + '\n')


if __name__ == '__main__':
    verify = sys.argv[1:] == ['--verify']
    for name in MEN if verify else sys.argv[1:] or MEN:
        folder = PACKS / f'unit-{name}'
        if verify:
            man = Man(folder, name)
            here = slice(man.list['clips']['idle']['first'])  # idle.py checks its own.
            if np.abs(man.made()[here] - man.poses[here]).max() > 1e-4:
                sys.exit(f'unit-{name} does not stand as this makes it')
            continue
        written(folder, name)
        print(name, 'stands at ease')
    if verify:
        print('Every man stands as this makes him')
