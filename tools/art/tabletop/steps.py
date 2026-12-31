"""Fit two passing steps per hex to the foot soldiers' existing march. Run after the builder and idle.py.

    python3 tools/art/tabletop/steps.py [UNIT ...]   rewrite only new or freshly built packs
    python3 tools/art/tabletop/steps.py --verify    check the soles on every mesh, including the idle blend

A round of the arms still covers two hexes. Each foot now swings twice in that time. The body comes
down by at most one map unit during the march. The renderer blends that shift with the rest of the pose.
"""
from dataclasses import dataclass
import hashlib, json, sys
import numpy as np

from idle import PACKS, UNITS, about, joints
from walk import STONE, frame, smooth

SOLDIERS = sorted(set(UNITS) - {'settler'})  # The Settler has his own walk in walk.py.


@dataclass
class Leg:
    rest: np.ndarray  # Hip, knee and ankle in the standing pose.
    hip: np.ndarray  # Where the pelvis carries the hip in each row.
    length: float
    side: int
    yaw: np.ndarray
    x: float
    z: float
    back: float
    front: float
    phase: np.ndarray  # 0 to 1 in the air, 1 to 2 on the stone.

    def targets(self, drop, stride):
        """Intersect the limits on the step's centre from the rim and the reach of the leg in every row."""
        t = self.phase
        offset = (np.where(t < 1, smooth(t, 0, 1), 2 - t) - .5) * stride
        high = .15 * self.length * np.where(t < 1, np.sin(np.pi * t) ** 2, 0.)
        room = (.998 * self.length) ** 2 - (self.hip[:, 0] - self.x) ** 2 - (self.hip[:, 2] - drop - self.z - high) ** 2
        if room.min() < 0:
            return None
        reach = np.sqrt(room)
        along = self.hip[:, 1]
        lo = max(self.back + stride / 2, (along - reach - offset).max())
        hi = min(self.front - stride / 2, (along + reach - offset).min())
        if hi >= lo:
            return np.stack((np.full(len(t), self.x), offset + np.clip(along.mean(), lo, hi), self.z + high), axis=1)

    def bend(self, hip, ankle):
        """Place the knee at the meeting of the two bones, ahead of the line from hip to ankle."""
        a, b, c = self.rest
        thigh, shin = np.linalg.norm(np.diff(self.rest, axis=0), axis=1)
        d = np.linalg.norm(ankle - hip)
        along = (ankle - hip) / d
        ahead = np.array([.09 * self.side, 1., 0.])
        dist = (thigh ** 2 + d * d - shin ** 2) / (2 * d)
        knee = hip + dist * along + frame(along, ahead)[:, 1] * np.sqrt(thigh ** 2 - dist ** 2)
        pole = frame(c - a, b - a)[:, 1]
        if pole[1] < .5:
            pole = ahead
        # Turn the shin one degree farther out. A pure hinge leaves the position of the knee
        # along its axis indeterminate when the renderer recovers the joints from the poses.
        outward = ahead + [np.tan(np.deg2rad(1)) * self.side, 0, 0]
        return (about(frame(knee - hip, ahead) @ frame(b - a, pole).T, a, hip),
                about(frame(ankle - knee, outward) @ frame(c - b, pole).T, b, knee),
                about(self.yaw, c, ankle))


def leg(rest, walk, side, sole, low, lift):
    """Turn the long axis of the sole toward the road, keeping some of the stance's splay."""
    hip = walk[:, 1] @ np.r_[rest[0], 1]
    length = sum(np.linalg.norm(np.diff(rest, axis=0), axis=1))
    sole = sole - rest[-1]
    axis = np.linalg.svd(sole[:, :2] - sole[:, :2].mean(0), full_matrices=False)[2][0]
    axis *= np.sign(axis[1])
    turn = np.clip(np.arctan2(*axis) - .09 * side, -.355, .355)
    c, s = np.cos(turn), np.sin(turn)
    yaw = np.array([[c, -s, 0], [s, c, 0], [0, 0, 1]])
    flat = sole @ yaw.T
    # Plant the finest mesh on the surface, allowing at most .018 below it across all three.
    z = max(STONE - low, STONE - .018 - (sole[:, 2].min() + rest[-1, 2])) + rest[-1, 2]
    x = side * 2.35 - flat[:, 0].mean()
    rim = np.sqrt(10.49 ** 2 - (flat[:, 0] + x) ** 2)
    phase = ((np.arange(len(walk)) / len(walk) - lift) * 4) % 2
    return Leg(rest, hip, length, side, yaw, x, z, (-rim - flat[:, 1]).max(), (rim - flat[:, 1]).min(), phase)


def solve(unit, listed, poses, vertices, holds):
    points = joints(poses.astype(float))
    march = listed['clips']['march']
    rows = poses[march['first']:][:march['count']]
    walk = rows.astype(float)
    start, count = listed['models'][unit]['levels'][0]['corners']
    near = slice(start, start + count)
    legs, feet = [], []
    rear = 'l' if points['foot_l'][1] < points['foot_r'][1] else 'r'
    for side, sign, bone in [('l', 1, 12), ('r', -1, 18)]:
        rest = np.array([points[f'{key}_{side}'] for key in ('thigh', 'calf', 'foot')])
        lift = .0625 if side == rear else .3125
        feet.append(dict(bones=[bone], lift=lift, swing=.25, twice=True))
        foot = (holds[:, 0] == bone) & (holds[:, 4] > 240)
        sole = vertices[foot & (vertices[:, 2] < listed['base']['high'] + 1.03)]
        low = vertices[near][foot[near], 2].min()
        legs.append(leg(rest, walk, sign, sole, low, lift))

    def fits(drop):
        return all(l.targets(drop, stride) is not None for l in legs)

    stride = .6 * min(l.length for l in legs)
    while stride > 0 and not fits(1):
        stride -= .02
    if stride <= 0:
        raise ValueError(f'{unit} cannot take a step')
    drop = next(d / 100 for d in range(101) if fits(d / 100))
    walk[:, 1:, 2, 3] -= drop
    for limb, bone in zip(legs, (12, 18)):
        for row, ankle in zip(walk, limb.targets(drop, stride)):
            row[bone - 2:bone + 1] = limb.bend(row[1] @ np.r_[limb.rest[0], 1], ankle)
    rows[:] = walk
    listed['gait'] = dict(cycles=.5, passes=True, feet=feet)
    return stride, drop


def read(folder):
    listed = json.loads((folder / 'manifest.json').read_text())
    poses = np.fromfile(folder / 'poses.f32', '<f4').reshape(-1, listed['bones'], 3, 4)
    vertices = np.fromfile(folder / 'mesh.v', np.dtype([('pos', '3<f4'), ('other', '12u1')]))['pos'].astype(float)
    holds = np.fromfile(folder / 'skin.v', 'u1').reshape(-1, 8)
    return listed, poses, vertices, holds


# Existing mesh limits in map units, by pack, level (finest first), foot and measure.
# Keep idle and walking limits separate so that neither can mask a regression in the other.
LIMITS = {
    ('barbarian-archer', 0, 12, 'radius'): (10.758843300, 10.536),
    ('barbarian-archer', 1, 12, 'radius'): (10.795468498, 10.536),
    ('barbarian-archer', 2, 12, 'radius'): (10.795468498, 10.536),
    ('barbarian-archer', 0, 18, 'radius'): (10.572066901, 10.536),
    ('eagle-warrior', 2, 12, 'height'): (.547710255, .547007561),
    ('eagle-warrior', 2, 18, 'height'): (.502475813, .472761392),
    ('gaesatae', 1, 18, 'depth'): (.139523193, .1),
    ('infantry', 2, 12, 'height'): (.326810196, .308810234),
    ('infantry', 1, 18, 'height'): (.310965136, .3),
    ('infantry', 2, 18, 'height'): (.329555824, .311555862),
    ('peltast', 2, 12, 'radius'): (10.611697034, 10.536),
    ('peltast', 2, 12, 'height'): (.336635902, .331605434),
    ('trench-infantry', 2, 12, 'height'): (.352168158, .334168196),
    ('warakaq', 2, 12, 'height'): (.547710255, .547007561),
    ('warakaq', 2, 18, 'height'): (.502475813, .472761392),
}


def verify(unit, listed, poses, vertices, holds):
    def clip(key):
        c = listed['clips'][key]
        return poses[c['first']:][:c['count']]

    walk, idle = clip('march'), clip('idle')
    gait = listed['gait']
    if not (gait['passes'] and gait['cycles'] == .5 and sorted(f['lift'] for f in gait['feet']) == [.0625, .3125]):
        raise ValueError(f'{unit} needs four alternating steps in two hexes')
    for bone, foot in zip((12, 18), gait['feet']):
        if foot['bones'] != [bone] or not foot['twice'] or foot['swing'] != .25:
            raise ValueError(f'{unit} foot {bone} needs two swings')
        phase = ((np.arange(len(walk)) / len(walk) - foot['lift']) * 4) % 2
        support = (phase >= 1) | (phase == 0)
        for level, mesh in enumerate(listed['models'][unit]['levels']):
            i, n = mesh['corners']
            v, w = vertices[i:i + n], holds[i:i + n]
            sole = ((w[:, :4] == bone) & (w[:, 4:] > 0)).any(1) & (v[:, 2] < STONE + 1.03)
            points = np.c_[v[sole], np.ones(sole.sum())]
            # Skin every corner with all its weights. Linear blends stay inside the radius and
            # depth bounds. For height use one fixed low corner across all supporting poses.
            rows = np.concatenate((idle, walk))
            xyz = np.einsum('fnkij,nj,nk->fni', rows[:, w[sole, :4]], points, w[sole, 4:] / 255.)
            bearing = np.r_[np.ones(len(idle), dtype=bool), support]
            high = xyz[bearing, :, 2].max(0).min() - STONE
            if not high <= LIMITS.get((unit, level, bone, 'height'), (.3,))[0] + 1e-6:
                raise ValueError(f'{unit} level {level} foot {bone} in the idle blend: {high} above the stone')
            for state, q in enumerate((xyz[:len(idle)], xyz[len(idle):])):
                down = q if state == 0 else q[support]
                measures = [('radius', np.linalg.norm(q[:, :, :2], axis=2).max(), 10.536),
                            ('depth', STONE - q[:, :, 2].min(), .1),
                            ('height', down[:, :, 2].max(0).min() - STONE, .3)]
                for name, value, limit in measures:
                    key = unit, level, bone, name
                    bound = LIMITS.get(key, (limit, limit))[state]
                    if not value <= bound + 1e-6:
                        raise ValueError(f'{key} in {("idle", "march")[state]}: {value} exceeds {bound}')


if __name__ == '__main__':
    check = sys.argv[1:] == ['--verify']
    for unit in SOLDIERS if check else sys.argv[1:] or SOLDIERS:
        if unit not in SOLDIERS:
            sys.exit(f'{unit} is not a foot soldier')
        folder = PACKS / f'unit-{unit}'
        listed, poses, vertices, holds = read(folder)
        if check or any(f.get('twice') for f in listed.get('gait', {}).get('feet', [])):
            verify(unit, listed, poses, vertices, holds)
            continue
        stride, drop = solve(unit, listed, poses, vertices, holds)
        verify(unit, listed, poses, vertices, holds)
        listed['sha256']['poses.f32'] = hashlib.sha256(poses.tobytes()).hexdigest()
        poses.tofile(folder / 'poses.f32')
        (folder / 'manifest.json').write_text(json.dumps(listed, sort_keys=True) + '\n')
        print(f'{unit}: step {stride:.3f}, hips down {drop:.2f}')
    if check:
        print(f'Checked both soles at every level of {len(SOLDIERS)} packs')
