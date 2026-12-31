"""Take the snaps out of the arms in a pack's strike.

    python3 tools/art/tabletop/roll.py [unit ...]

The builders choose how far a forearm and a hand are rolled for each row alone. Two rolls half a turn apart serve them equally well,
so from one row to the next an arm can turn over. In this order:

1. A hand that turns over takes a few rows for it. It turns on the weapon it holds, so the palm stays there and the arm follows.
2. An elbow that changes side goes round on its circle.
3. A forearm that is half a turn off for some rows is turned back, and what is left of a jump is spread over a few rows.

Weapons, the first row and the last never change. A pack in which a palm would leave its weapon is refused. It needs numpy and
nothing outside this repository. Run it before idle.py, and idle.py --verify after it.
"""
import hashlib
import json
import sys

import numpy as np

from idle import PACKS, about, at, onto, turned

LIMIT = 45.  # Degrees between two rows, a sixtieth of a second. A good fast blow turns an arm by about 40.
EASY = 36.  # What a spread turn aims for.
GRIP = 2.  # A palm this near to a weapon holds it, in map units. The Rifleman aims with his at 1.6.
SLACK = .5  # How much farther from its weapon a palm may get than it was two rows before or after.
CORNER = np.dtype([('pos', '<f4', 3), ('rest', 'u1', 12)])


def arms(name, bones):
    """Upper arm, forearm and hand of each arm."""
    if name in ('unit-gun', 'unit-rider') or bones < 20:
        return []
    return [(25, 26, 27)] if bones == 32 else [(7, 8, 9), (13, 14, 15)]


def angle(a, b):
    return np.degrees(np.arccos(np.clip((np.einsum('...ij,...ij', a, b) - 1) / 2, -1, 1)))


def steps(rows, bone):
    return angle(rows[1:, bone, :, :3], rows[:-1, bone, :, :3])


def joint(rows, a, b):
    """The one place that two bones carry alike in every row."""
    d = (rows[:, b] - rows[:, a]).astype(float)
    out, _, rank, _ = np.linalg.lstsq(d[..., :3].reshape(-1, 3), -d[..., 3].ravel(), rcond=1e-3)
    if rank < 3 or np.abs(d[..., :3] @ out + d[..., 3]).max() > 2e-3:
        raise ValueError(f'bones {a} and {b} have no joint')
    return out


def vector(r):
    """The rotation as an axis times its angle, also near half a turn."""
    a = np.radians(angle(r, np.eye(3)))
    if a < 1e-6:
        return np.zeros(3)
    if a < 3:
        return np.array([r[2, 1] - r[1, 2], r[0, 2] - r[2, 0], r[1, 0] - r[0, 1]]) * a / (2 * np.sin(a))
    axis = np.linalg.svd(r - np.eye(3))[2][2]
    return min((axis * a, -axis * a), key=lambda v: np.abs(turned(v) - r).sum())


def spans(step, fences):
    """Where a turn is too fast, and the rows round it over which to spread it. A fence keeps its row."""
    out = []
    for k in np.flatnonzero(step > LIMIT):
        lo, hi = max(f for f in fences if f <= k), min(f for f in fences if f > k)
        a, b = k, k + 1
        while step[a:b].sum() / (b - a) > EASY and (a > lo or b < hi):
            a, b = max(a - 1, lo), min(b + 1, hi)
        if out and a < out[-1][1]:
            a, b = out.pop()[0], max(b, a)
        out.append((a, b))
    return out


class Weapons:
    """How far a palm is from each thing that is not the body, in any row."""

    def __init__(self, folder, listed):
        level = next(iter(listed['models'].values()))['levels'][0]
        spots = np.fromfile(folder / 'mesh.v', CORNER)['pos'][:level['corners'][1]].astype(float)
        held = np.fromfile(folder / 'skin.v', 'u1').reshape(-1, 2, 4)[:len(spots)]
        self.owner = held[np.arange(len(spots)), 0, held[:, 1].argmax(1)]
        self.spots = spots
        sides = np.fromfile(folder / 'mesh.i', '<u2')[:level['indices'][1]].reshape(-1, 3)
        first = 28 if listed['bones'] == 32 else 19
        self.points = {}
        for bone in range(first, listed['bones']):
            mine = spots[sides[self.owner[sides[:, 0]] == bone]]
            if len(mine):  # Along every edge, for a shaft has corners only at its ends.
                ends = np.concatenate([mine, np.roll(mine, 1, 1)], 2).reshape(-1, 2, 3)
                share = np.linspace(0, 1, 13)[:, None, None]
                self.points[bone] = (ends[:, 0] * share + ends[:, 1] * (1 - share)).reshape(-1, 3)

    def palm(self, hand):
        return self.spots[self.owner == hand].mean(0)

    def gaps(self, row, hand):
        spot = at(row[hand], self.palm(hand))
        return {b: np.linalg.norm(p - (spot - row[b, :, 3]) @ row[b, :, :3], axis=1).min() for b, p in self.points.items()}


def between(first, last, t):
    return turned(vector(last @ first.T) * t) @ first


def about_axis(axis, r):
    """How far a rotation turns about an axis."""
    return np.arctan2(axis @ [r[2, 1] - r[1, 2], r[0, 2] - r[2, 0], r[1, 0] - r[0, 1]], np.trace(r) - 1)


def wrap(v):
    return (v + np.pi) % (2 * np.pi) - np.pi


def smooth(rows, arm, shoulder, fences, weapons):
    rows = rows.astype(float)
    upper, lower, hand = arm
    elbow, wrist = joint(rows, upper, lower), joint(rows, lower, hand)
    one, two = np.linalg.norm(elbow - shoulder), np.linalg.norm(wrist - elbow)
    palm = weapons.palm(hand)

    def line(row):
        """From the shoulder to the wrist, and the elbow's side of it."""
        root, goal = at(row[upper], shoulder), at(row[hand], wrist)
        along = (goal - root) / np.linalg.norm(goal - root)
        side = at(row[upper], elbow) - root
        side = side - along * (along @ side)
        return root, goal, along, side / np.linalg.norm(side)

    def reach(row, side, turn):
        """The upper arm, turned about like `turn`, and the forearm reach to the wrist with the elbow on `side`."""
        root, goal, along, _ = line(row)
        side = side - along * (along @ side)
        far = np.linalg.norm(goal - root)
        x = (one ** 2 - two ** 2 + far ** 2) / (2 * far)
        place = root + along * x + side / np.linalg.norm(side) * np.sqrt(max(one ** 2 - x ** 2, 0))
        fore = row[lower, :, :3]
        row[upper] = about(onto(turn @ (elbow - shoulder), place - root) @ turn, shoulder, root)
        row[lower] = about(onto(fore @ (wrist - elbow), goal - place) @ fore, wrist, goal)

    def held(a, b):
        """The hand's rows from a to b on the weapon that it holds in both, or None."""
        near = [weapons.gaps(rows[i], hand) for i in (a, b)]
        thing = min(weapons.points, key=lambda w: near[0][w] + near[1][w], default=None)
        if thing is None or max(near[0][thing], near[1][thing]) > GRIP:
            return None
        ends = [(at(rows[i, hand], palm) - rows[i, thing, :, 3]) @ rows[i, thing, :, :3] for i in (a, b)]
        out = []
        for i in range(a + 1, b):
            t = (i - a) / (b - a)
            spot, root = at(rows[i, thing], ends[0] * (1 - t) + ends[1] * t), at(rows[i, upper], shoulder)
            now = between(rows[a, hand, :, :3], rows[b, hand, :, :3], t)
            # An arm that is nearly straight can't follow all of the turn. The wrist leans to the shoulder, and only what is still
            # missing then takes the palm along.
            lean = vector(onto(now @ (wrist - palm), root - spot))
            near = out[-1][:, :3] if out else rows[a, hand, :, :3]
            for part in np.linspace(0, 1, 101):
                leant = turned(lean * part) @ now
                if np.linalg.norm(spot + leant @ (wrist - palm) - root) <= (one + two) * .9995 or angle(leant, near) > LIMIT:
                    break
            now = leant
            goal = spot + now @ (wrist - palm) - root
            spot = spot - goal * max(0, 1 - (one + two) * .9995 / np.linalg.norm(goal))
            out.append(about(now, palm, spot))
        return out

    for a, b in spans(steps(rows, hand), fences):
        made = held(a, b)
        for i in range(a + 1, b):
            if made is None:
                now = between(rows[a, hand, :, :3], rows[b, hand, :, :3], (i - a) / (b - a))
                made_here = about(now, wrist, at(rows[i, hand], wrist))
            else:
                made_here = made[i - a - 1]
            side = line(rows[i])[3]
            rows[i, hand] = made_here
            reach(rows[i], side, rows[i, upper, :, :3])

    for a, b in spans(steps(rows, upper), fences):
        lines = [line(r) for r in rows[a:b + 1]]
        carried = [lines[0][3]]  # The first row's side, carried along with the line.
        for p, q in zip(lines, lines[1:]):
            carried.append(onto(p[2], q[2]) @ carried[-1])
        along, side = lines[-1][2:]
        whole = np.arctan2(along @ np.cross(carried[-1], side), carried[-1] @ side)
        first, last = rows[a, upper, :, :3].copy(), rows[b, upper, :, :3].copy()
        for i in range(a + 1, b):
            t = (i - a) / (b - a)
            reach(rows[i], turned(lines[i - a][2] * whole * t) @ carried[i - a], between(first, last, t))

    # Every row's roll, from a frame that is carried along the forearm without rolling.
    n = len(rows)
    axes = np.array([at(r[hand], wrist) - at(r[upper], elbow) for r in rows]) / two
    still = [rows[0, lower, :, :3]]
    for p, q in zip(axes, axes[1:]):
        still.append(onto(p, q) @ still[-1])

    def rolls(bone):
        """How far each row's forearm is rolled when it only follows a bone."""
        r = [onto(row[bone, :, :3] @ (wrist - elbow), ax) @ row[bone, :, :3] for row, ax in zip(rows, axes)]
        return np.array([about_axis(ax, m @ s.T) for ax, m, s in zip(axes, r, still)])

    now, ends = rolls(lower), (rolls(upper), rolls(hand))
    # Two rolls half a turn apart look alike. Take the choice of rows that turns, and wrings the arm, the least.
    halves, cost, back = np.array([0, np.pi]), np.array([0, np.inf]), []
    for i in range(1, n):
        wrung = sum(wrap(now[i] + halves - e[i]) ** 2 for e in ends) * .1
        ways = np.array([[cost[p] + wrap(now[i] + h - now[i - 1] - halves[p]) ** 2 for p in (0, 1)] for h in halves])
        back.append(ways.argmin(1))
        cost = ways.min(1) + wrung
    pick = [0]
    for b in back[::-1]:
        pick.append(int(b[pick[-1]]))
    want = np.unwrap(now + halves[pick[::-1]])

    def rolled(i, v):
        rows[i, lower] = about(turned(axes[i] * v) @ still[i], wrist, at(rows[i, hand], wrist))

    for i in range(1, n - 1):
        if pick[::-1][i]:
            rolled(i, want[i])
    for a, b in spans(steps(rows, lower), [0, n - 1]):
        for i in range(a + 1, b):
            rolled(i, want[a] + (want[b] - want[a]) * (i - a) / (b - a))
    return rows


def loosened(was, now):
    """The first row in which a palm has left the very thing that it held, however near it is to another: the row, the thing, how
    far from it the palm may be there, and how far it is. Both lists hold the palm's distance from each thing, row by row."""
    for i, gaps in enumerate(was):
        thing = min(gaps, key=gaps.get)
        if gaps[thing] < GRIP:
            most = max(g[thing] for g in was[max(i - 2, 0):i + 3] if g[thing] < 2 * GRIP) + SLACK
            if now[i][thing] > most:
                return i, thing, most, now[i][thing]
    return None


def repair(folder):
    listed = json.loads((folder / 'manifest.json').read_text())
    poses = np.fromfile(folder / 'poses.f32', '<f4').reshape(-1, listed['bones'], 3, 4)
    clips = listed['clips']
    clip, n = clips['strike'], clips['strike']['count']
    old = poses[clip['first']:][:n]
    fast = lambda rows, arm: max(steps(rows, b).max() for b in arm)  # noqa: E731
    found = [arm for arm in arms(folder.name, listed['bones']) if fast(old, arm) > LIMIT]
    if not found:
        return
    moving = np.concatenate([poses[clips[k]['first']:][:clips[k]['count']] for k in ('march', 'strike')])
    weapons, rows = Weapons(folder, listed), old
    for arm in found:
        shoulder = joint(moving, 19 if listed['bones'] == 32 else 4, arm[0])
        rows = smooth(rows, arm, shoulder, [0, round(clip['hit'] * (n - 1)), n - 1], weapons)
        was, now = ([weapons.gaps(r[i], arm[2]) for i in range(n)] for r in (old, rows))
        if lost := loosened(was, now):
            raise ValueError(f'{folder.name}: bone {arm[2]} leaves bone {lost[1]} in row {lost[0]} ({lost[2]:.1f} to {lost[3]:.1f})')
    print(f'{folder.name}: {max(fast(old, a) for a in found):.0f} -> {max(fast(rows, a) for a in found):.0f} degrees')
    data = poses.copy()
    data[clip['first']:][:n] = rows
    data = data.astype('<f4').tobytes()
    (folder / 'poses.f32').write_bytes(data)
    listed['sha256']['poses.f32'] = hashlib.sha256(data).hexdigest()
    (folder / 'manifest.json').write_text(json.dumps(listed, sort_keys=True) + '\n')


if __name__ == '__main__':
    for path in sorted(PACKS.glob('unit-*')):
        if not path.name.endswith('-close') and (path.name[5:] in sys.argv[1:] or not sys.argv[1:]):
            repair(path)
