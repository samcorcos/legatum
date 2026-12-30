"""Give a person's pack the legs of a real walk, on his own stance. His builder draws the rest of his march.

    python3 tools/art/tabletop/walk.py UNIT ...             write the legs into assets/tabletop/unit-<unit>/, then run idle.py
    python3 tools/art/tabletop/walk.py --verify             make them again and compare with the packs

The walk is `Walk_Loop` of the Universal Animation Library (Quaternius, CC0) in ual.npz. Each foot passes back under him while it bears
weight, and the other swings past it (`passes` in crates/render/src/board/march.rs). It rolls from heel to toe and goes as far as the stone has room. The foot that stands behind goes first, so a round
begins and ends near his stance. A hex is one round, two steps. The builder draws his trunk so that the left foot swings from .0625 to .5625 of
the round if it stands behind, and otherwise the right one. Doing it twice changes nothing."""
from pathlib import Path
import hashlib, json, sys
import numpy as np

from idle import BONES, HERE, PACKS, about, at, joints, turned

STONE = 2.772  # The top of the stone.
FLAT = 3.  # A heel or a toe that is up by so few degrees lies on the stone, or between two rows he would rock from one onto the other above it.
RIM = 10.4  # How far from the middle of the stone a sole may reach while it bears weight. The Scout stands as far out as that.
CYCLES = 1.  # Rounds to a hex. Half a round is one step, and would end a move of one hex on the wrong foot.
PUSH = 1.5  # How much more he pushes off than the clip does. With his heel up, his foot has room to go farther back.
HOLD = 21.  # How many degrees a heel may be up while the foot bears weight or has just left the stone, for the same reason.
ROOM = .9985  # How much of its length a leg may use.
# For each: how far each ankle walks from the line under his hips; how high the lowest point of a swinging sole goes; and how many degrees its heel comes up.
UNITS = {'foot': (1.85, 3.2, 52.), 'scout': (1.85, 2.5, 44.), 'settler': (1.85, 3., 45.)}
SPLAY = .7  # How much of his own way of pointing his toes out he keeps. Feet that turn far from where they stand shrink as he sets off or stops.
OUT = 5.  # How many degrees his knees point out, whatever his toes do. From the front a knee that goes aside looks like a squat.


def smooth(x, a, b):
    k = np.clip((x - a) / (b - a), 0, 1)
    return k * k * (3 - 2 * k)


def walked(count):
    """`Walk_Loop` on the board's axes, in `count` rows from where the left heel lands. Of each foot, how far ahead and how high it is, in legs, and how far its
    heel is up; of the hips, their way from the middle in legs, and their tip and yaw."""
    data, rest = np.load(HERE / 'ual.npz'), json.loads((HERE / 'ual.json').read_text())
    (first, many, _), rest = rest['clips']['walk'], rest['rest']
    names, flip, leg = list(data['names']), np.diag([1., -1, 1]), rest['thigh_l'][2] - rest['foot_l'][2]

    def place(bone, p):
        k = names.index(bone)
        return (data['R'][first:first + many, k] @ np.array(p) + data['T'][first:first + many, k]) @ flip / leg

    def turns(bone):
        r = flip @ data['R'][first:first + many, names.index(bone)] @ flip
        return np.degrees(np.stack([-np.arcsin(r[:, 2, 1]), np.arcsin(-r[:, 2, 0]), np.arctan2(-r[:, 0, 1], r[:, 1, 1])], 1))

    def even(v):
        spot = np.arange(count) / count * (many - 1)
        return np.stack([np.interp(spot, np.arange(many), c) for c in v.T], 1)

    def foot(s):
        y, z, up = even(np.c_[place(f'foot_{s}', rest[f'foot_{s}'])[:, 1:], turns(f'foot_{s}')[:, 0]]).T
        return np.stack([y, z, sum(w * np.roll(up, d) for d, w in ((-2, .1), (-1, .25), (0, .3), (1, .25), (2, .1)))], 1)  # It comes down flat within one row, too fast to be mixed.

    hips = place('pelvis', (np.array(rest['thigh_l']) + rest['thigh_r']) / 2)
    return {s: foot(s) for s in 'lr'}, even(np.c_[hips - hips.mean(0), turns('pelvis')[:, 1:]])


def frame(along, pole):
    z = along / np.linalg.norm(along)
    y = pole - z * (pole @ z)
    y /= np.linalg.norm(y)
    return np.stack([np.cross(y, z), y, z], 1)


def bent(J, s, hips, end, ahead):
    """Thigh and shin between his hips and a foot. The knee always bends the way he goes, also where the leg is nearly straight."""
    a, b, c = (J[f'{n}_{s}'] for n in ('thigh', 'calf', 'foot'))
    start, goal = at(hips, a), at(end, c)
    upper, lower, far = np.linalg.norm(b - a), np.linalg.norm(c - b), np.linalg.norm(goal - start)
    along, pole = (goal - start) / far, ahead
    x = (upper ** 2 - lower ** 2 + far ** 2) / (2 * far)
    side = pole - along * (pole @ along)
    knee = start + along * x + side / np.linalg.norm(side) * np.sqrt(max(upper ** 2 - x ** 2, 0))
    return {f'thigh_{s}': about(frame(knee - start, pole) @ frame(b - a, ahead).T, a, start), f'calf_{s}': about(frame(goal - knee, pole) @ frame(c - b, ahead).T, b, knee)}


def legs(folder, models, J, body, wide, lift, heel):
    """The march's rows with new legs under them, and what the pack says of its gait."""
    count, rows = len(body), body.copy()
    assert count % 16 == 0, 'the renderer lifts a foot at 1/16 and 9/16 of a round'
    corner = np.dtype([('p', '<f4', 3), ('rest', 'u1', 12)])
    near = slice(next(iter(models.values()))['levels'][0]['corners'][1])
    p = np.frombuffer((folder / 'mesh.v').read_bytes(), corner)['p'][near].astype(float)
    held = np.frombuffer((folder / 'skin.v').read_bytes(), 'u1').reshape(-1, 8)[near]
    behind = 'l' if J['foot_l'][1] < J['foot_r'][1] else 'r'
    off = {s: .0625 if s == behind else .5625 for s in 'lr'}
    # One foot of the clip serves for both, so that his steps are alike.
    (step, _), half = walked(count), count // 2
    step = np.roll(step['l'], -half, 0)  # From where the foot leaves the stone.
    long = sum(np.linalg.norm(J[a] - J[b]) for a, b in (('thigh_l', 'calf_l'), ('calf_l', 'foot_l')))
    middle, ahead, ends = (J['thigh_l'][0] + J['thigh_r'][0]) / 2, {}, {}
    for s, side in (('l', 1), ('r', -1)):
        ankle, bone = J[f'foot_{s}'], BONES.index(f'foot_{s}')
        sole = p[(held[:, 0] == bone) & (held[:, 4] > 240) & (p[:, 2] < STONE + 1.03)]
        way = np.linalg.svd((sole - sole.mean(0))[:, :2], full_matrices=False)[2][0]
        way *= np.sign(way[1])
        to = np.array([side * np.sin(np.radians(OUT)), np.cos(np.radians(OUT)), 0])
        own = np.arctan2(to[1], to[0]) - np.arctan2(way[1], way[0])
        ahead[s] = to
        yaw = turned(np.array([0, 0, own * (1 - SPLAY)]))
        to = yaw @ np.r_[way, 0]
        flat, across = (sole - ankle) @ yaw.T, np.array([-to[1], to[0], 0])
        turns, spots = [], []
        for i in range(count):
            q, up = i / half, step[i, 2]
            up = np.sign(up) * max(abs(up) - FLAT, 0)
            if up > 0:
                most = HOLD + (heel - HOLD) * smooth(q, .12, .42) if q < 1 else HOLD
                push = 1 + (PUSH - 1) * (1 - smooth(q, .3, .6)) if q < 1 else PUSH
                up = most * np.tanh(push * up / most)
            r = turned(np.radians(up) * across)
            under = flat @ r.T
            # He rolls over the edge of his foot that is on the stone: that edge moves back as evenly as the stone goes ahead.
            low = under[:, 2] < under[:, 2].min() + .02
            shift = (flat[low] - under[low]).mean(0)
            high = lift * max(step[i, 1] - .125, 0) / .294 * np.sin(np.pi * q) ** .7 if q < 1 else 0  # The library's ankle is .125 up when it stands, and .294 more at most.
            aside = (flat - under)[:, 0].mean()  # A foot that points outward would swing sideways as it rolls.
            turns.append(r @ yaw)
            spots.append((shift[1], aside, under + [aside, 0, 0], STONE - under[:, 2].min() + high))
        x = middle + side * wide
        far = lambda i, y: np.hypot(spots[i][2][:, 0] + x, spots[i][2][:, 1] + spots[i][0] + y).max()  # noqa: E731,B023
        front = max(y for y in np.arange(0, 12, .01) if max(far(i, y - k / half * 12) for k, i in enumerate(range(half, half + half // 4))) < RIM)
        back = min(y for y in np.arange(-14, 0, .01) if far(0, y) < RIM)
        gone, come = (step[i, 0] - spots[i][0] / long for i in (0, half))
        ends[s] = []
        for i in range(count):
            shift, aside, _, z = spots[i]
            # The clip's foot first goes a little farther back, where the stone has no room, and comes late, which from above looks like kneeling.
            way = .55 * max((step[i, 0] - shift / long - gone) / (come - gone), 0) + .45 * smooth(i / half, 0, 1)
            y = back + (front - back) * way if i < half else front + (back - front) * (i - half) / half
            ends[s].append(about(turns[i], ankle, np.array([x + aside, y + shift, z])))
        ends[s] = [ends[s][(i - round(off[s] * count)) % count] for i in range(count)]
    # He stands as much lower as his longer leg needs.
    down = 0.
    while any(np.linalg.norm(at(rows[i, 1], J[f'thigh_{s}']) - [0, 0, down] - at(ends[s][i], J[f'foot_{s}'])) > ROOM * long for i in range(count) for s in 'lr'):
        down += .02
        assert down < 3, 'he cannot reach that far'
    rows[:, 1:, 2, 3] -= down
    for i in range(count):
        for s in 'lr':
            rows[i, BONES.index(f'foot_{s}')] = ends[s][i]
            for b, m in bent(J, s, rows[i, 1], ends[s][i], ahead[s]).items():
                rows[i, BONES.index(b)] = m
    return rows, {'cycles': CYCLES, 'passes': True, 'feet': [{'bones': [BONES.index(f'foot_{s}')], 'lift': off[s], 'swing': .5} for s in 'lr']}


def made(folder, unit):
    """A pack's list and poses with those legs in its march."""
    listed = json.loads((folder / 'manifest.json').read_text())
    poses = np.frombuffer((folder / 'poses.f32').read_bytes(), '<f4').reshape(-1, listed['bones'], 3, 4).copy()
    clips = listed['clips']
    march = slice(clips['march']['first'], clips['march']['first'] + clips['march']['count'])
    J = joints(poses[clips['strike']['first']:][:clips['strike']['count']].astype(float))
    poses[march], listed['gait'] = legs(folder, listed['models'], J, poses[march].astype(float), *UNITS[unit])
    listed['sha256']['poses.f32'] = hashlib.sha256(poses.tobytes()).hexdigest()
    return poses, listed


def write(folder, unit):
    poses, listed = made(folder, unit)
    (folder / 'poses.f32').write_bytes(poses.tobytes())
    (folder / 'manifest.json').write_text(json.dumps(listed, sort_keys=True) + '\n')


if __name__ == '__main__':
    verify = sys.argv[1:] == ['--verify']
    for unit in UNITS if verify else sys.argv[1:] or UNITS:
        folder = PACKS / f'unit-{unit}'
        if verify:
            had = np.frombuffer((folder / 'poses.f32').read_bytes(), '<f4')
            poses, listed = made(folder, unit)
            if np.abs(had - poses.ravel()).max() > 1e-4 or json.loads((folder / 'manifest.json').read_text())['gait'] != listed['gait']:
                sys.exit(f'unit-{unit} does not walk as this makes it')
            continue
        write(folder, unit)
        print(unit, 'walks')
