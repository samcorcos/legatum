"""Give the 3D map's people and animals their standing clip. People take a real idle, carried over in small to each unit's own stance.

    python3 tools/art/tabletop/idle.py [UNIT ...]           write the clip into assets/tabletop/unit-<unit>/
    python3 tools/art/tabletop/idle.py --verify             make every clip again and compare with the packs

It needs numpy and nothing outside this repository. The movement is the idle of the Universal Animation Library (Quaternius, CC0),
in ual.npz. The joints are not in a pack, but its march and its strike turn every bone about them, which says where they are.
The clip goes in the last rows of poses.f32: the renderer looks for it there. Bounds include row zero. The only other change is a spear that
its other clips hold half a turn about its shaft from the standing one (`unspun`). Run this again after building a pack.
The War Elephant's movement (`elephant`) and the horses' (`mounted`) are our own."""
from pathlib import Path
import hashlib, json, sys
import numpy as np

from pack import include_rest

HERE = Path(__file__).parent
PACKS = HERE / '../../../assets/tabletop'
ROWS, SECONDS = 24, 7.  # Two slow breaths and one shift of the weight.
# Their horses also throw up their heads once a round: when, and by how many degrees. Each sinks, goes up twice, the second time less, and
# settles, no faster than the rows can follow.
EARLY = np.arange(11, 23) / ROWS, (0, -3, -5, 1, 7, 3, -2, 1, 3, 1, -.5, 0)
LATE = (.31, .42, .55, .66, .77, .86, .94), (0, -7, 11, -4, 5, -1, 0)
TOSS = dict.fromkeys(('horseman', 'cataphract', 'rider'), EARLY) | dict.fromkeys(('cavalry', 'cuirassier', 'keshig'), LATE)
BEAST = 16  # Rows for the War Elephant, whose 38 bones make each one dear.
BONES = ['base', 'pelvis', 'spine_01', 'spine_02', 'spine_03', 'neck_01', 'Head',
         'upperarm_l', 'lowerarm_l', 'hand_l', 'thigh_l', 'calf_l', 'foot_l',
         'upperarm_r', 'lowerarm_r', 'hand_r', 'thigh_r', 'calf_r', 'foot_r']
TRUNK = BONES[1:7]
PARENT = dict(zip(TRUNK[1:], TRUNK)) | {f'{b}_{s}': a if a in BONES else f'{a}_{s}' for s in 'lr' for a, b in (
    ('spine_03', 'upperarm'), ('upperarm', 'lowerarm'), ('lowerarm', 'hand'), ('pelvis', 'thigh'), ('thigh', 'calf'), ('calf', 'foot'))}
TURN, SHIFT = 3., np.array([9., 3., 1.5])  # How much of the library's own turns and of its hips' shift to take.
EASE = {1: .04, 2: .15}  # How much elbows give so that a held thing strays less. Two hands on it cannot both have their way.
SEATED = 1.5  # The same turns for a rider, who takes all of the spine's at the waist.

# What each unit holds: the hands on it, its bones after the body's, how much of the chest's movement it follows, and what it stands
# on. Then it gives way until the arms are as long as at rest. One that stands on the ground leans about its foot: below the hand, or its own
# lowest end. An empty hand goes with the chest, or with the head it touches. Then the bones that hang on the chest, and on the pelvis,
# and what swings below a hand.
SHIELD, THROWN, BOW = ('l', [20], .8, ''), ('r', [19], .8, ''), ('l', [19, 20, 21, 22, 23], .8, '')
FREE = 'r', [24], 1, 'spine_03'  # The arrow is hidden at the free hand until he reaches for it.
EMPTY = 'l', [], 1, 'spine_03'
UNITS = {
    'foot': ([('r', [19], .8, 'hand'), ('l', [20], 1., '')], []),
    'archer': ([BOW, FREE], []),
    'rifleman': ([('r', [19, 20], .8, 'end'), EMPTY], []),
    'legionary': ([('r', [19], .8, 'end'), SHIELD], []),
    'spartan-hoplite': ([('r', [19], .8, 'end'), SHIELD], [21, 22]),  # And his cloak.
    'phalangite': ([('lr', [19, 20], .8, 'end')], []),  # His shield hangs on the arm that holds the pike, and keeps clear of it.
    'pikeman': ([('lr', [19], .8, 'end')], []),
    'reislaufer': ([('lr', [19], .8, 'end')], []),
    'tagmatic-soldier': ([('r', [19], .8, 'end'), SHIELD], []),
    'peltast': ([THROWN, SHIELD], [21]),  # The loose part of his cloak.
    'gaesatae': ([('r', [19], .8, 'end'), SHIELD], []),
    'eagle-warrior': ([THROWN, SHIELD], []),
    'warakaq': ([('r', [19, 21], .8, ''), SHIELD], [], (), ([22, 23], 'r', 5)),  # Both ends of his sling are in his fist. Its cradle and the stone swing below.
    'composite-archer': ([BOW, FREE], []),
    'barbarian-spearman': ([('r', [19], .8, 'end'), SHIELD], [21, 22]),  # And the pelt on his back.
    'barbarian-archer': ([BOW, FREE], []),
    'crossbowman': ([('r', [19, 20], .8, 'end'), ('l', [22], .8, 'end')], [], [21]),  # His next bolt is in the case at his belt.
    'arquebusier': ([('r', [19, 20], .8, 'end'), ('l', [], 1, 'spine_01')], []),  # His left hand is on his hip.
    'musketman': ([('r', [19, 20], .8, 'end'), ('l', [21], .8, 'end')], []),  # Gun and fork stand separately.
    'infantry': ([('l', [19], .8, 'end'), ('r', [20], .8, '')], []),
    'trench-infantry': ([('r', [19, 20], .8, 'end'), EMPTY], []),
    'scout': ([('r', [20], .8, 'end'), EMPTY], [19, 21]),
    'settler': ([('r', [20], .8, 'end'), EMPTY], [19]),
}
ASIDE = {'musketman': np.array([0, 1.5, 0])}  # His gun would lean into his coat.

# The bones of a horse's tail. Then its rider's hips, chest and head, what goes with the chest, and a hand with its weapon.
MOUNTED = dict.fromkeys(('horseman', 'cataphract', 'cavalry', 'cuirassier'), ([4, 5], 18, 19, 20, [21, 22, 25, 26], [27, 30]))
MOUNTED['rider'] = [4], 17, 18, 19, [20, 21, 23, 24, 31], [26]
MOUNTED['keshig'] = [4, 5], 18, 19, 20, [21, 22, 25, 26, 27, 30], []  # Bow, arrow and both hands stay as one.
ALL = [*UNITS, 'elephant', *MOUNTED]


def turned(v):
    """The rotation about v by its length."""
    a = np.linalg.norm(v)
    x, y, z = v / max(a, 1e-12)
    k = np.array([[0, -z, y], [z, 0, -x], [-y, x, 0]])
    return np.eye(3) + np.sin(a) * k + (1 - np.cos(a)) * k @ k


def onto(a, b):
    """The shortest rotation from one direction to another."""
    axis = np.cross(a, b)
    size = np.linalg.norm(axis)
    return turned(axis / max(size, 1e-12) * np.arctan2(size, a @ b))


def about(turn, joint, place):
    """A bone turned about its joint, which has moved to `place`."""
    return np.c_[turn, place - turn @ joint]


def at(bone, p):
    return bone[:, :3] @ p + bone[:, 3]


def library():
    """The idle on the board's axes: each trunk bone's turn away from its mean, and the hips' shift as a share of a leg. A few
    waves of each, so that the loop closes."""
    data, rest = np.load(HERE / 'ual.npz'), json.loads((HERE / 'ual.json').read_text())['rest']
    names, flip = list(data['names']), np.array([1., -1, 1])
    turns, moves = data['R'][:75].astype(float), data['T'][:75].astype(float)

    def waves(v):
        f = np.fft.rfft(v - v.mean(0), axis=0) / len(v)
        t = np.arange(ROWS) / ROWS
        return sum(2 * np.real(f[k] * np.exp(2j * np.pi * k * t)[:, None]) for k in range(1, 5))

    out = {}
    for b in TRUNK:
        r = turns[:, names.index(b)]
        u, _, v = np.linalg.svd(r.mean(0))
        d = r @ (u @ v).T
        axis = np.stack([d[:, 2, 1] - d[:, 1, 2], d[:, 0, 2] - d[:, 2, 0], d[:, 1, 0] - d[:, 0, 1]], 1) / 2
        out[b] = waves(-axis * flip)  # A mirrored axis turns the other way.
    middle, k = np.array(rest['thigh_l']) * [0, 1, 1], names.index('pelvis')
    leg = rest['thigh_l'][2] - rest['foot_l'][2]
    return out, waves((turns[:, k] @ middle + moves[:, k]) * flip / leg)


def joints(poses):
    """Where each bone hangs on its parent in the mesh: the one place that both carry alike in every other pose."""
    out = {}
    for b, a in PARENT.items():
        d = poses[:, BONES.index(b)] - poses[:, BONES.index(a)]
        out[b], left, rank, _ = np.linalg.lstsq(d[..., :3].reshape(-1, 3), -d[..., 3].ravel(), rcond=1e-3)
        if rank < 3 or np.abs(np.einsum('nij,j->ni', d[..., :3], out[b]) + d[..., 3]).max() > 1e-3:
            raise ValueError(f'{b} has no joint')
    out['pelvis'] = (out['thigh_l'] + out['thigh_r']) / 2
    return out


def reach(J, bones, s, root, end):
    """Two bones from a joint that `root` carries to one that `end` carries. The middle joint keeps to its own side."""
    a, b, c = (f'{n}_{s}' for n in bones)
    start, goal, knee = at(root, J[a]), at(end, J[c]), at(root, J[b])
    upper, lower, far = np.linalg.norm(J[b] - J[a]), np.linalg.norm(J[c] - J[b]), np.linalg.norm(goal - start)
    if far > upper + lower:
        raise ValueError(f'{c} is out of reach')
    along = (goal - start) / far
    x = (upper ** 2 - lower ** 2 + far ** 2) / (2 * far)
    if a.startswith('upperarm'):  # A nearly straight arm would swivel about itself, so its elbow turns with it and no further.
        was = at(root, J[c]) - start
        knee = start + onto(was / np.linalg.norm(was), along) @ (knee - start)
    side = knee - start - along * (along @ (knee - start))
    knee = start + along * x + side / np.linalg.norm(side) * np.sqrt(max(upper ** 2 - x ** 2, 0))
    r = root[:, :3]
    one, two = (onto(r @ (J[q] - J[p]), t - f) @ r for p, q, f, t in ((a, b, start, knee), (b, c, knee, goal)))
    return {a: about(one, J[a], start), b: about(two, J[b], knee)}


def stretched(J, s, chest, hand):
    """Which way an arm pulls, and how much longer it is than at rest. It never quite straightens."""
    a, b, c = (J[f'{n}_{s}'] for n in ('upperarm', 'lowerarm', 'hand'))
    pull = at(chest, a) - at(hand, c)
    size = np.linalg.norm(pull)
    return pull / size, size - min(np.linalg.norm(a - c), .985 * (np.linalg.norm(b - a) + np.linalg.norm(c - b)))


def yaw(J, a, b):
    """Which way he faces there, from the line between two joints, his left first."""
    x, y = (J[a] - J[b])[:2]
    c, s = np.array([x, y]) / np.hypot(x, y)
    return np.array([[c, -s, 0], [s, c, 0], [0, 0, 1]])


def standing(poses, feet, sway, held, worn, belted=(), swung=(), *, rest, aside=0):
    """The clip's rows for a pack's bones. `feet` is where each thing held stands, and `sway` how far the hips shift. The
    first thing held keeps `aside`."""
    J, (turns, shifts) = joints(poses), library()
    J = {b: at(rest[BONES.index(b)], point) for b, point in J.items()}
    hips, chest = yaw(J, 'thigh_l', 'thigh_r'), yaw(J, 'upperarm_l', 'upperarm_r')
    legs = {s: [np.linalg.norm(J[f'{b}_{s}'] - J[f'{a}_{s}']) for a, b in (('thigh', 'calf'), ('calf', 'foot'))] for s in 'lr'}
    out = np.tile(np.eye(3, 4), (ROWS, poses.shape[1], 1, 1))

    def trunk(i, low):
        m = {}
        for b in TRUNK:
            v = turns[b][i] * TURN @ (hips if b == 'pelvis' else chest).T
            shift = shifts[i] * sway * sum(legs['l']) @ hips.T - [0, 0, low]
            m[b] = about(turned(v), J[b], J[b] + shift if b == 'pelvis' else at(m[PARENT[b]], J[b]))
        return m

    # The feet never move. Hips that sway want longer legs, so he stands as much lower as the farthest sway needs.
    low = 0
    while any(np.linalg.norm(at(trunk(i, low)['pelvis'], J[f'thigh_{s}']) - J[f'foot_{s}']) > .9985 * sum(legs[s])
              for i in range(ROWS) for s in 'lr'):
        low += .01
    for i in range(ROWS):
        m = trunk(i, low)
        still = out[i, 0]
        for s in 'lr':
            m |= reach(J, ('thigh', 'calf', 'foot'), s, m['pelvis'], still)
        # The hands never move on a weapon. It goes where the arms keep their length, or elbows open and close at every breath.
        for n, ((hands, bones, share, on), foot) in enumerate(zip(held, feet)):
            grip = np.mean([J[f'hand_{s}'] for s in hands], 0)
            v = turns['spine_03'][i] * TURN @ chest.T
            moved, ways = grip + share * (at(m['spine_03'], grip) - grip), np.eye(3)
            wanted = moved = moved + (0 if n else aside)
            foot = grip * [1, 1, 0] if on == 'hand' else foot
            for _ in range(20):
                if on in ('hand', 'end'):  # It leans about its foot, and turns about itself with the chest.
                    shaft, lean = (grip - foot) / np.linalg.norm(grip - foot), (moved - foot) / np.linalg.norm(moved - foot)
                    weapon = about(onto(shaft, lean) @ turned(shaft * (shaft @ v)), foot, foot)
                    moved, ways = at(weapon, grip), np.eye(3) - np.outer(lean, lean)
                elif on:
                    weapon = m[on]
                    break
                else:
                    weapon = about(turned(v * share), grip, moved)
                pull, long = map(np.array, zip(*(stretched(J, s, m['spine_03'], weapon) for s in hands)))
                pull = pull @ ways
                moved = wanted + pull.T @ np.linalg.solve(pull @ pull.T + EASE[len(hands)] * np.eye(len(hands)), long + pull @ (moved - wanted))
            for s in hands:
                m[f'hand_{s}'] = weapon
                m |= reach(J, ('upperarm', 'lowerarm', 'hand'), s, m['spine_03'], weapon)
            out[i, bones] = weapon
        out[i, worn], out[i, list(belted)] = m['spine_03'], m['pelvis']
        for b, row in m.items():
            out[i, BONES.index(b)] = row
        if swung:  # It hangs from a hand and swings ahead and back, so many degrees each way.
            bones, s, far = swung
            t = i / ROWS
            out[i, bones] = about(turned(np.radians([far * wave(t, 2), .4 * far * wave(t, 1, .1), 0])), J[f'hand_{s}'], at(m[f'hand_{s}'], J[f'hand_{s}']))
    return out


def wave(t, times=1, late=0.):
    return np.sin(2 * np.pi * (times * t - late))


def beats(t):
    """Two beats in the first two thirds of the clip, then rest."""
    t = t % 1 * 1.5
    return np.sin(2 * np.pi * t) ** 2 if t < 1 else 0.


def hung(m, turn, joint):
    """What hangs at a joint of a bone that has moved, and turns about it by so many degrees."""
    return about(m[:, :3] @ turned(np.radians(turn)), joint, at(m, joint))


def elephant(rest):
    """The War Elephant and its two men at rest: all of it is in `war-elephant/moves.py`, with their other movements."""
    sys.path.insert(0, str(HERE / '../war-elephant'))
    from moves import idle
    return idle(BEAST, rest)


def mounted(poses, grip, chin, tail, hips, chest, head, upper, held, throws=None, *, rest):
    """A horse and its rider at rest. The horse lets its head sink and looks aside, then lifts it, and flicks its tail twice. The rider's
    upper body takes the library's idle about his waist in one piece, so his far hand keeps the reins and his shield. A long weapon
    leans half as far, about his grip on it. Legs, barrel and stone stay as they are. One that `throws` tosses its
    head once a round."""
    x, y, z = np.eye(3)
    turns, _ = library()
    out = np.tile(np.eye(3, 4), (ROWS, poses.shape[1], 1, 1))

    def joint(bone, on, near=None):
        """`near` settles what the poses leave open: the Keshig's head only ever turns about his neck, at no height."""
        # Fit in mesh coordinates, then carry that pivot into the resting pose.
        m = rest[bone]
        near = np.zeros(3) if near is None else np.linalg.solve(m[:, :3], near - m[:, 3])
        d = poses[:, bone] - poses[:, on]
        point = near + np.linalg.lstsq(d[..., :3].reshape(-1, 3), -(d[..., 3] + d[..., :3] @ near).ravel(), rcond=1e-3)[0]
        return at(rest[bone], point)

    neck, poll, waist, nape = joint(2, 1), joint(3, 2), joint(chest, hips), joint(head, chest, chin)
    if throws and held:  # These have a wrist that both bones know.
        grip = joint(held[0], upper[3])
    dock = [joint(b, a) for a, b in zip((1, *tail), tail)]
    for i, t in enumerate(np.arange(ROWS) / ROWS):
        m = out[i]
        up = np.interp(t, *throws) if throws else 0.
        m[2] = hung(m[1], (-3 + 3 * wave(t, 1, .4) + .8 * up) * x + 2.5 * wave(t, 1, .1) * z, neck)
        m[3] = hung(m[2], (2.5 * wave(t, 2, .3) + 1.3 * up) * x + (4 * wave(t, 1, .15) + .45 * (np.interp(t - .02, *throws) if throws else 0.)) * z, poll)
        for k, b in enumerate(tail):
            m[b] = hung(m[(1, *tail)[k]], (8 + 4 * k) * (beats(t - .05 * k) - beats(t - .12 - .05 * k)) * y, dock[k])
        lean = sum(turns[b][i] for b in ('spine_01', 'spine_02', 'spine_03')) * SEATED
        m[upper] = m[chest] = hung(m[hips], np.degrees(lean), waist)
        m[head] = hung(m[chest], np.degrees((turns['neck_01'][i] + turns['Head'][i]) * SEATED), nape)
        if held:
            m[held] = hung(m[chest], np.degrees(lean) * -.6, grip)
    return out


def unspun(folder, listed, poses, bone):
    """A shaft that march and strike hold half a turn about itself from how it stands. Halfway between two such poses it has no
    width, and the renderer goes through there whenever one gives way to the other. Both its sides look the same, so turn it
    back. A pack that has been here before stays as it is."""
    clips = listed['clips']
    first = poses[clips['strike']['first'], bone, :, :3]
    if np.trace(first @ poses[0, bone, :, :3].T) > 0:
        return poses
    points = corners(folder, bone)
    # Across the shaft its middle is halfway between its sides, however its corners lie.
    axis = np.linalg.svd(points - points.mean(0), full_matrices=False)[2]
    middle = (points @ axis.T).min(0) / 2 + (points @ axis.T).max(0) / 2
    half = about(turned(np.pi * axis[0]), middle @ axis, middle @ axis)
    poses = poses.copy()
    for name in ('march', 'strike'):
        rows = poses[clips[name]['first']:][:clips[name]['count'], bone]
        rows[:, :, 3] += rows[:, :, :3] @ half[:, 3]
        rows[:, :, :3] = rows[:, :, :3] @ half[:, :3]
    return poses


def corners(folder, bone):
    """The corners that hang on one bone alone."""
    corner = np.dtype([('pos', '<f4', 3), ('rest', 'u1', 12)])
    held = np.frombuffer((folder / 'skin.v').read_bytes(), 'u1').reshape(-1, 8)
    return np.frombuffer((folder / 'mesh.v').read_bytes(), corner)['pos'][(held[:, 0] == bone) & (held[:, 4] == 255)].astype(float)


def palm(folder, hand):
    """The middle of a closed hand."""
    points = corners(folder, hand)
    return (points.min(0) + points.max(0)) / 2


def lowest(folder, bones, rest):
    """The middle of the low end of a thing that stands on the ground."""
    points = np.concatenate([corners(folder, b) @ rest[b, :, :3].T + rest[b, :, 3] for b in bones])
    return points[points[:, 2] < points[:, 2].min() + .6].mean(0)


def made(folder, unit, poses=None):
    """A pack's list and poses with the clip in them, whether or not they had it."""
    listed = json.loads((folder / 'manifest.json').read_text())
    if poses is None:
        poses = np.frombuffer((folder / 'poses.f32').read_bytes(), '<f4').reshape(-1, listed['bones'], 3, 4)
    clips = listed['clips']
    if old := clips.pop('idle', None):
        poses = poses[:old['first']]
    if len(poses) != max(c['first'] + c['count'] for c in clips.values()):
        raise ValueError(f'{unit}: rows of no clip')
    for _, bones, _, on in UNITS.get(unit, [[]])[0]:
        if on == 'hand':
            poses = unspun(folder, listed, poses, bones[0])
    moving = np.concatenate([poses[c['first']:][:c['count']] for n, c in clips.items() if not n.startswith('fall')]).astype(float)
    rest = poses[0].astype(float)
    if unit == 'elephant':
        rows = elephant(rest)
    elif unit in MOUNTED:
        hand = MOUNTED[unit][-1]
        grip = at(rest[hand[0]], palm(folder, hand[0])) if hand and unit not in TOSS else None
        rows = mounted(moving, grip,
                       lowest(folder, [MOUNTED[unit][3]], rest), *MOUNTED[unit], throws=TOSS.get(unit), rest=rest)
    else:
        feet = [lowest(folder, bones, rest) if on == 'end' else None for _, bones, _, on in UNITS[unit][0]]
        rows = standing(moving, feet, SHIFT, *UNITS[unit], rest=rest, aside=ASIDE.get(unit, 0))
    # The clip moves the resting figure. The renderer takes every row directly from the mesh.
    if np.any(rest != np.eye(3, 4)):
        include_rest(listed['models'], (folder / 'mesh.v').read_bytes(), (folder / 'skin.v').read_bytes(), rest)
        rows[..., 3] += (rows[..., :3] @ rest[..., 3:])[..., 0]
        rows[..., :3] = rows[..., :3] @ rest[..., :3]
    clips['idle'] = {'first': len(poses), 'count': len(rows), 'loop': True, 'seconds': SECONDS}
    data = np.concatenate([poses, rows.astype('<f4')])
    listed['poses'] = len(data)
    listed['sha256']['poses.f32'] = hashlib.sha256(data.tobytes()).hexdigest()
    return data, listed


if __name__ == '__main__':
    verify = sys.argv[1:] == ['--verify']
    for unit in ALL if verify else sys.argv[1:] or ALL:
        folder = PACKS / f'unit-{unit}'
        data, listed = made(folder, unit)
        if verify:
            had = np.frombuffer((folder / 'poses.f32').read_bytes(), '<f4')
            # The last bits of a sine differ from one processor to the next.
            original = json.loads((folder / 'manifest.json').read_text())
            if had.size != data.size or np.abs(had - data.ravel()).max() > 1e-4 or any(
                    original[key] != listed[key] for key in ('clips', 'models')):
                sys.exit(f'unit-{unit} is not what the library makes')
            continue
        (folder / 'poses.f32').write_bytes(data.tobytes())
        (folder / 'manifest.json').write_text(json.dumps(listed, sort_keys=True) + '\n')
        print(unit, len(data), 'rows')
    if verify:
        print('Every clip is what the library makes')
