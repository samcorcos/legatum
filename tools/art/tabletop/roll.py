"""Take the snaps out of the arms in a pack's strike.

    python3 tools/art/tabletop/roll.py [unit ...]

The builders choose how far a forearm and a hand are rolled for each row alone. Two rolls half a turn apart serve them equally well,
so from one row to the next an arm can turn over. This spreads such a turn over the rows round it. Shoulders, elbows and wrists
stay where they are, except an elbow that itself changes side, which goes round on its circle. The weapon, the row of the hit, the
first row and the last are not touched. It needs numpy and nothing outside this repository. Run idle.py --verify after it.
"""
import hashlib
import json
import sys

import numpy as np

from idle import PACKS, about, at, onto, turned

LIMIT = 45.  # Degrees between two rows, a sixtieth of a second. A good fast blow turns an arm by about 40.
EASY = 24.  # What a spread turn aims for.


def arms(name, bones):
    """Upper arm, forearm and hand of each arm, and the bone the arms hang on."""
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


def ease(n):
    return np.arange(1, n) / n


def smooth(rows, arm, shoulder, fences):
    """The arm's rows with every turn that is too fast spread out."""
    rows = rows.astype(float)
    upper, lower, hand = arm
    elbow, wrist = joint(rows, upper, lower), joint(rows, lower, hand)
    # An elbow that changes side goes round the line from the shoulder to the wrist.
    for a, b in spans(steps(rows, upper), fences):
        first, last = rows[a, upper, :, :3].copy(), rows[b, upper, :, :3].copy()
        v = vector(last @ first.T)
        for i, t in zip(range(a + 1, b), ease(b - a)):
            goal, old = at(rows[i, lower], wrist), rows[i, upper].copy()
            root = at(old, shoulder)
            want = turned(v * t) @ first
            along = (goal - root) / np.linalg.norm(goal - root)
            was = at(old, elbow) - root
            side = want @ (elbow - shoulder)
            side -= along * (along @ side)
            across = was - along * (along @ was)
            place = root + along * (along @ was) + side / np.linalg.norm(side) * np.linalg.norm(across)
            now = onto(want @ (elbow - shoulder), place - root) @ want
            rows[i, upper] = about(now, shoulder, root)
            low = onto(goal - at(old, elbow), goal - place) @ rows[i, lower, :, :3]
            rows[i, lower] = about(low, wrist, goal)
    for bone, pivot in ((hand, wrist), (lower, wrist)):
        for a, b in spans(steps(rows, bone), fences):
            first, last = rows[a, bone, :, :3].copy(), rows[b, bone, :, :3].copy()
            v = vector(last @ first.T)
            size = np.linalg.norm(v)
            ways = [v] + ([v * (1 - 2 * np.pi / size)] if size > 2 else [])
            best = None
            for way in ways:
                made = []
                for i, t in zip(range(a + 1, b), ease(b - a)):
                    r, place = turned(way * t) @ first, at(rows[i, bone], pivot)
                    if bone == lower:  # It still reaches from the elbow to the wrist, and only rolls.
                        r = onto(r @ (wrist - elbow), place - at(rows[i, upper], elbow)) @ r
                    made.append(about(r, pivot, place))
                other = lower if bone == hand else hand
                # Of the two ways round, take the one that wrings the wrist less.
                wrung = max((angle(m[:, :3], rows[i, other, :, :3]) for i, m in zip(range(a + 1, b), made)), default=0)
                cost = wrung + np.linalg.norm(way) * 20
                if best is None or cost < best[0]:
                    best = cost, made
            for i, m in zip(range(a + 1, b), best[1]):
                rows[i, bone] = m
    return rows


def load(folder):
    listed = json.loads((folder / 'manifest.json').read_text())
    return listed, np.fromfile(folder / 'poses.f32', '<f4').reshape(-1, listed['bones'], 3, 4)


def worst(listed, poses, name):
    clip = listed['clips']['strike']
    rows = poses[clip['first']:][:clip['count']]
    return max(((steps(rows, b).max(), b, int(steps(rows, b).argmax())) for arm in arms(name, listed['bones']) for b in arm), default=None)


if __name__ == '__main__':
    names = sys.argv[1:]
    for folder in sorted(PACKS.glob('unit-*')):
        if names and folder.name[5:] not in names:
            continue
        listed, poses = load(folder)
        found = arms(folder.name, listed['bones'])
        if not found:
            continue
        before = worst(listed, poses, folder.name)
        if before[0] <= LIMIT:
            continue
        clip = listed['clips']['strike']
        first, n = clip['first'], clip['count']
        poses = poses.copy()
        moving = np.concatenate([poses[c['first']:][:c['count']] for k, c in listed['clips'].items() if k in ('march', 'strike')])
        for arm in found:
            shoulder = joint(moving, 19 if listed['bones'] == 32 else 4, arm[0])
            poses[first:first + n] = smooth(poses[first:first + n], arm, shoulder, [0, round(clip['hit'] * (n - 1)), n - 1])
        after = worst(listed, poses, folder.name)
        print(f'{folder.name}: {before[0]:.0f} -> {after[0]:.0f} (bone {after[1]} row {after[2]})')
        (folder / 'poses.f32').write_bytes(poses.astype('<f4').tobytes())
        listed['sha256']['poses.f32'] = hashlib.sha256(poses.astype('<f4').tobytes()).hexdigest()
        (folder / 'manifest.json').write_text(json.dumps(listed, sort_keys=True) + '\n')
