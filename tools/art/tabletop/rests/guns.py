"""Rest and take up arms for the pikes, long guns, Infantry and Scout (#4436).

    python3 tools/art/tabletop/rests/guns.py [UNIT ...]
    python3 tools/art/tabletop/rests/guns.py --verify

Start with the unmodified packs, including any new walk. As in idle.py, all joints are inferred
from the animation. The standing pose in the original packs is the identity. Once a pack has
a resting pose, running this again checks it and leaves it alone.

References for the poses are Newcastle University's Pikeman fact sheet, Hardee's Rifle and
Light Infantry Tactics (1861, Position of order arms), and de Gheyn's Wapenhandelinghe
(Rijksmuseum, musketeer with a separate fork). The Musketman here grounds the musket on
the right so he can raise it to his firing shoulder without going through his hat.
"""
import hashlib
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from idle import BONES, PACKS, about, at, corners, joints, onto, turned
from walk import STONE
import idle

UNITS = 'phalangite pikeman musketman rifleman infantry scout'.split()
X, Y, Z = np.eye(3)


def unit(v):
    return v / np.linalg.norm(v)


def ground(folder, bone, turn, xy):
    points = corners(folder, bone) @ turn.T
    low = points[:, 2].min()
    end = points[points[:, 2] < low + .6].mean(0)
    return np.c_[turn, np.r_[xy - end[:2], STONE + .04 - low]]


def rest(folder, name, j, count):
    row = np.tile(np.eye(3, 4), (count, 1, 1))
    # Keep a small stagger, with both soles on the stone and a little give in both knees.
    rise = []
    for i, sign in ((10, 1), (16, -1)):
        a, b, c = j[i:i + 3]
        foot = a * [1, 1, 0] + [sign * 1.1, sign * .85, c[2]]
        if name == 'pikeman':
            foot[:2] = [a[0] + .7 * sign, -.7 + sign * .55]
        row[i + 2] = about(turned(-.65 * Z) if name == 'pikeman' and i == 16 else np.eye(3), c, foot)
        rise.append(c[2] + np.linalg.norm(a - b) + np.linalg.norm(b - c) - a[2] - (.14 if name == 'pikeman' else .36))
    row[1:7, :, 3] = min(rise) * Z
    for i in (10, 16):
        limb(row, j, i, Y)

    def hang(i, goal, fingers):
        row[i] = about(onto(np.array(fingers), np.array([0., .3, -1.])), j[i], goal)

    if name in ('phalangite', 'pikeman'):
        # Newcastle University's Pikeman fact sheet, upright pike at the right side.
        way = unit(np.array([.119, .555, .823]) if name == 'phalangite' else np.array([.06, .598, .799]))
        row[19] = ground(folder, 19, onto(way, Z), [-4.5, 4.5])
        row[9] = row[15] = row[19]
        if name == 'phalangite':
            row[9, :, 3] -= 4 * Z
    elif name in ('rifleman', 'musketman'):
        # Hardee, Rifle and Light Infantry Tactics (1861), Position of order arms.
        # Slide the right hand from the lock to the band. The left takes the fork separately.
        musket = name == 'musketman'
        way = unit(np.array([.40, .57, .72]) if musket else np.array([.60, .44, .67]))
        row[19] = row[20] = ground(folder, 19, onto(way, Z), [-4.8, 2.])
        row[15] = row[19]
        row[15, :, 3] += 17 * Z - .5 * X - .7 * Y
        if musket:
            row[21] = ground(folder, 21, onto(np.array([.076, .154, .985]), Z), [7., 5.5])
            row[9] = about(onto(way, Z), [-.95, 5.5, 29.8], [7.5, 5., 26.])
        else:
            hang(9, [7.8, .8, 21.3], [-.5, 1, 0])
    elif name == 'infantry':
        row[9] = row[19] = ground(folder, 19, np.eye(3), [8., 1.8])
        hang(15, [-8, 2, 22.5], [.05, .25, 1])
        row[20] = row[15]
    else:
        row[15] = row[20] = ground(folder, 20, onto(np.array([-4.65, -8.55, 24.6]), Z), [-8., 4.])
        hang(9, [8, 4, 25], [-1, .18, .12])
        row[19] = row[21] = row[4]
    for i, sign in ((7, 1), (13, -1)):
        limb(row, j, i, np.array([.6 * sign, .9 if name == 'phalangite' and i == 7 else -.7, -1.]))
    if name == 'phalangite':
        row[20] = row[8]
    return row


def rotate(a, b, t):
    turn = b @ a.T
    axis = np.array([turn[2, 1] - turn[1, 2], turn[0, 2] - turn[2, 0], turn[1, 0] - turn[0, 1]])
    angle = np.arctan2(np.linalg.norm(axis), np.trace(turn) - 1)
    return turned(axis * angle / max(1e-10, np.linalg.norm(axis)) * t) @ a


def limb(row, j, first, pole=None):
    """Bend towards the moving elbow or knee. Keep the twist of the sleeve or trouser leg."""
    a, b, c = j[first:first + 3]
    start = at(row[4 if first in (7, 13) else 1], a)
    goal = at(row[first + 2], c)
    upper, lower, far = map(np.linalg.norm, (b - a, c - b, goal - start))
    along = unit(goal - start)
    x = (upper ** 2 - lower ** 2 + far ** 2) / (2 * far)
    side = at(row[first + 1], b) - start if pole is None else pole
    if far > upper + lower + 1e-4:
        raise ValueError(f'Bone {first} needs {far - upper - lower:.3f} more reach')
    mid = start + x * along + np.sqrt(max(0, upper ** 2 - x ** 2)) * unit(side - along * (side @ along))
    for i, p, q in ((first, start, mid), (first + 1, mid, goal)):
        r = row[i, :, :3]
        v = j[i + 1] - j[i]
        turn = onto(r @ v, q - p) @ r
        row[i] = about(turn, j[i], p)


def tip(row, j, hand, bones, angle):
    """Swing the butt out around the palm, clear of the legs."""
    rotation = turned(angle)
    pivot = at(row[hand], j[hand])
    row[bones] = rotation @ row[bones]
    row[bones, :, 3] += pivot - rotation @ pivot


def move(name, j, still, old, t, key):
    """Move the kit about the grip. Follow with elbows and knees."""
    if t == 0:
        return still

    def mix(a, b):
        return (1 - t) * a + t * b

    row = still.copy()

    def blend(i, p):
        return about(rotate(still[i, :, :3], old[i, :, :3], t), p, mix(at(still[i], p), at(old[i], p)))

    for i in range(1, 19):
        row[i] = blend(i, j[i])
        if i in range(2, 7):
            row[i, :, 3] += at(row[i - 1], j[i]) - at(row[i], j[i])
    if name == 'scout':
        row[19] = blend(19, j[5])
        row[21] = blend(21, j[1])
        row[20] = row[15]
    elif name == 'infantry':
        row[19] = row[9]
        row[20] = row[15]
    else:
        row[19] = blend(19, j[15])
        if name in ('musketman', 'rifleman'):
            row[20] = blend(20, j[15])
            # Slide the hand down the barrel in the gun's frame as it comes up.
            slide = still[15, :, 3] - still[19, :, 3]
            delta = (1 - t) * (row[19, :, :3] @ still[19, :, :3].T @ slide - slide)
            row[19:21, :, 3] -= .8 * delta
            row[15, :, 3] += .2 * delta
            if name == 'musketman':
                row[21] = blend(21, j[9])
        else:
            if key == 'strike':
                # Lift the butt before tipping the shaft, and set it down only once upright again.
                row[[9, 15, 19], :, 3] += 5 * t * (1 - t) * Z
            row[9, :, 3] += (row[19, :, :3] - mix(still[19, :, :3], old[19, :, :3])) @ (j[9] - j[15])
    lift = t * (1 - t)
    if name in ('phalangite', 'pikeman'):
        tip(row, j, 15, [9, 15, 19], (.26 if name == 'phalangite' else .96) * lift * Y)
        if key == 'fall':
            row[[9, 15, 19], :, 3] += 7 * lift * Z
    if name == 'musketman':
        tip(row, j, 15, [15, 19, 20], .9 * lift * Y)
        tip(row, j, 9, [9, 21], 1.5 * lift * X)
    if name == 'scout':
        row[[15, 20], :, 3] += 4 * lift * Z
    for i in (7, 10, 13, 16):
        if name == 'scout' and i == 7 and key in ('fall', 'hit'):
            # Lead the elbow back as the free hand comes up, clear of the straight-arm position.
            pole = 12 * X - 52 * Y if key == 'fall' else 16 * X - 20 * Y
            row[8, :, 3] += pole * t * (1 - t)
        limb(row, j, i)
    if name == 'phalangite':
        # The shield hangs from the forearm, independent of the pike's pitch.
        relative = old[20, :, :3] @ old[8, :, :3].T
        row[20] = about(rotate(np.eye(3), relative, t) @ row[8, :, :3], j[9], at(row[9], j[9]))
    return row


def peaks(rows, j):
    """Greatest travel of any joint and greatest turn of any body bone between successive rows."""
    bones = rows[:, 1:19].astype(float)
    points = np.einsum('nbij,bj->nbi', bones, np.c_[j[1:], np.ones(18)])
    turns = bones[..., :3]
    cosine = ((turns[:-1] * turns[1:]).sum((2, 3)) - 1) / 2
    return np.array([np.linalg.norm(np.diff(points, axis=0), axis=2).max(), np.arccos(np.clip(cosine.min(), -1, 1))])


def build(folder, name, listed, poses):
    def clip(key):
        c = listed['clips'][key]
        return poses[c['first']:][:c['count']]

    strike = clip('strike')
    j = joints(np.concatenate([clip('march'), strike]).astype(float))
    j = np.array([np.zeros(3)] + [j[b] for b in BONES[1:]])
    still = rest(folder, name, j, len(poses[0]))
    poses[0] = still
    # Keep the grenade's flight and the reach for the next grenade, and the Scout's separate hit reaction.
    timings = [('strike', .27 if name == 'phalangite' else .25, {'infantry': .7, 'scout': .72, 'rifleman': .58}.get(name, .48)),
               ('fall', {'scout': .39, 'infantry': .36}.get(name, .30), 1), ('hit', .34, .55)]
    for key, up, back in timings:
        if key not in listed['clips']:
            continue
        rows = clip(key)
        limit = peaks(rows, j)
        for i, row in enumerate(rows):
            t = i / (len(rows) - 1)
            w = t / up if t < up else (1 - t) / (1 - back) if t > back else 1
            if w < 1:
                source = row.astype(float)
                if key == 'strike' and name == 'rifleman' and t < up:
                    source[7:10] = rows[round(up * (len(rows) - 1)), 7:10]
                # The free hand can turn more than half a turn relative to its old position.
                # Turn directly towards the hand at the end of the transition to avoid a flip.
                if key == 'strike' and name in ('scout', 'infantry'):
                    hand = 9 if name == 'scout' else 15
                    end = int(np.ceil(up * (len(rows) - 1))) if t < up else int(back * (len(rows) - 1))
                    source[hand] = about(rows[end, hand, :, :3], j[hand], at(source[hand], j[hand]))
                # Ease less on the way up so the long weapons turn under 20 degrees per film frame.
                phase = w * w * (3 - 2 * w)
                if key == 'strike' and t < up and name in ('pikeman', 'musketman', 'rifleman'):
                    phase = .25 * phase + .75 * w
                row[:] = move(name, j, still, source, phase, key)
        if name == 'scout' and key == 'strike':
            # Spread the start of the downswing over the last seven poses before contact.
            for i in range(12, 18):
                turn = rotate(rows[11, 15, :, :3], rows[18, 15, :, :3], (i - 11) / 7)
                rows[i, [15, 20]] = about(turn, j[15], at(rows[i, 15], j[15]))
        assert np.all(peaks(rows, j) <= limit + 1e-4), (name, key, peaks(rows, j), limit)

    # Carry the upright weapons clear of the stone. The Scout already swings his free arm.
    if name != 'infantry':
        for row in clip('march'):
            chest = row[4].astype(float)
            move_by = chest[:, :3] @ still[4, :, :3].T
            carried = [13, 14, 15, 20] if name == 'scout' else [7, 8, 9, 13, 14, 15, *range(19, len(row))]
            row[carried] = move_by @ still[carried]
            row[carried, :, 3] += chest[:, 3] - move_by @ still[4, :, 3]
            row[[i for i in carried if i >= 19], :, 3] += 3 * Z
            for i in ([13] if name == 'scout' else [7, 13]):
                if name == 'rifleman' and i == 7:
                    continue
                row[i + 2, :, 3] += 3 * Z
                if i == 13 and name != 'scout':
                    if name in ('phalangite', 'pikeman'):
                        tip(row, j, 15, [9, 15, 19], .38 * Y)
                        limb(row, j, 7)
                    else:
                        tip(row, j, 15, [15, 19, 20], .32 * Y + .16 * X)
                limb(row, j, i)
            if name == 'phalangite':
                row[20] = row[8]
    return poses


def from_builder(folder, name):
    """Match the two-step packs before applying the six resting poses."""
    import steps
    listed, poses, vertices, holds = steps.read(folder)
    steps.solve(name, listed, poses, vertices, holds)
    poses.tofile(folder / 'poses.f32')
    (folder / 'manifest.json').write_text(json.dumps(listed, sort_keys=True) + '\n')
    write(folder, name)


def write(folder, name):
    listed = json.loads((folder / 'manifest.json').read_text())
    poses = np.fromfile(folder / 'poses.f32', '<f4').reshape(-1, listed['bones'], 3, 4)
    if np.array_equal(poses[0], np.broadcast_to(np.eye(3, 4), poses[0].shape)):
        build(folder, name, listed, poses)
        poses, listed = idle.made(folder, name, poses)
        poses.tofile(folder / 'poses.f32')
        (folder / 'manifest.json').write_text(json.dumps(listed, sort_keys=True) + '\n')
    verify(folder, name)


# The original rows bracketing the hit, inclusive of the nearest frames at 28% and 45%.
HIT = dict(zip(UNITS, ('8bf0d2f0f60e2fa5', '05b4cdb15d604943', 'fbe9ed1eaeef993f',
                       '6619879a787cc9d1', '1f9189281f72308d', 'e66b51576ad173a8')))


def verify(folder, name):
    poses, listed = idle.made(folder, name)
    assert listed['models'] == json.loads((folder / 'manifest.json').read_text())['models'], name
    data = np.fromfile(folder / 'poses.f32', '<f4').reshape(poses.shape)
    np.testing.assert_allclose(data, poses, atol=1e-4)
    clip = listed['clips']['strike']
    strike = data[clip['first']:][:clip['count']]
    last = len(strike) - 1
    hit = strike[round(.28 * last):round(.45 * last) + 1]
    assert hashlib.sha256(hit.tobytes()).hexdigest()[:16] == HIT[name], name
    for row in (strike[0], strike[-1], data[listed['clips']['fall']['first']]):
        np.testing.assert_array_equal(row, data[0])

    def placed(bone):
        m = data[0, bone]
        return corners(folder, bone) @ m[:, :3].T + m[:, 3]

    for foot in (12, 18):
        p = placed(foot)
        assert abs(p[:, 2].min() - STONE) < .1 and np.linalg.norm(p[:, :2], axis=1).max() < 10.4, name
    for hands, bones, _, on in idle.UNITS[name][0]:
        if not bones:
            continue
        p = placed(bones[0])
        if on == 'end':
            assert abs(p[:, 2].min() - STONE) < .1, name
        for hand in hands:
            # The long shafts have few vertices. Intersect their edges with the palm's horizontal plane.
            palm = placed(9 if hand == 'l' else 15).mean(0)
            if on != 'end':
                assert np.linalg.norm(p.mean(0) - palm) < 1, name
                continue
            level = listed['models'][name]['levels'][0]
            a, n = level['corners']
            b, m = level['indices']
            bone = np.fromfile(folder / 'skin.v', 'u1').reshape(-1, 8)[a:a + n, 0]
            triangles = np.fromfile(folder / 'mesh.i', '<u2')[b:b + m].reshape(-1, 3)
            faces = triangles[(bone[triangles] == bones[0]).all(1)]
            v = np.fromfile(folder / 'mesh.v', '<f4').reshape(-1, 6)[a:a + n, :3]
            transform = data[0, bones[0]]
            start = v[faces] @ transform[:, :3].T + transform[:, 3]
            edge = np.roll(start, 1, 1) - start
            dz = edge[..., 2]
            t = (palm[2] - start[..., 2]) / np.where(abs(dz) > 1e-6, dz, np.inf)
            cut = (start + edge * t[..., None])[(t >= 0) & (t <= 1) & (abs(dz) > 1e-6)]
            assert len(cut) and np.linalg.norm(cut.mean(0) - palm) < 1., (name, hand)


if __name__ == '__main__':
    check = sys.argv[1:] == ['--verify']
    for name in UNITS if check else sys.argv[1:] or UNITS:
        (verify if check else write)(PACKS / f'unit-{name}', name)
        print(name, 'checked')
