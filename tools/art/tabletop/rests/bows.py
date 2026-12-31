"""Lower the three foot archers' bows. Run with python3 tools/art/tabletop/rests/bows.py [--verify].

Like units/archers.py this uses the original packs from Git to recover the archer's joints.
Run it last, after roll.py and any changes to the walk. It also makes the idle.

The standing Persian archer in https://hoyuk.gov.tr/eng/full-text/3/eng carries a bow in one hand.
For the lift with the arrow nocked and fingers hooked, see
https://ensocenter.org/set-up-fundamentals-series-6/
"""

import argparse
import json
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parents[1]
sys.path[:0] = [str(HERE), str(HERE / 'units')]
import idle
import archers
import roll
import steps
from idle import at, turned


def rig(name):
    """Recover the same joints and bow pivots as the original pack builder."""
    _, levels, poses, _ = archers.load(name)
    joints = idle.joints(poses[1:127])
    mesh = levels[0]
    high = archers.TALLER[name]
    if high:
        hip = joints['pelvis'][2]
        archers.stand_taller(mesh, hip, high)
        joints = {n: archers.grown(p, hip, high) for n, p in joints.items()}
    move, *shape = archers.DRAWN[name]
    places = archers.bow(mesh, archers.BOWS[name], 0, *archers.held(mesh, move), *shape)
    return archers.stance(name, joints, places)


# The rear boot was modelled on its toe. Rotate the broad sole faces
# (normal about -.19, .825, .53) level and bring the ankle down to match.
BOOT = (56.47, 13, 0)
ANKLE_DROP = 2.2445

# Palm relative to the shoulder. Bow roll, pitch and yaw. Hips, shoulders and stance.
LOW = {
    'archer': ((-5.5, 7.5, -10), (-36, 34, -15), (0, 0.4, 1.1), -22, (-0.3, -1.2, 0), (0, 3.5, 0)),
    'barbarian-archer': ((-7, 11, -11.8), (-5, 14, -25), (0, 0.6, 1.95), -27, (0, -2.5, 0), (0, 4.8, 0)),
    'composite-archer': ((-7.8, 8.7, -9.5), (-45, 32, -6), (0, 1, 7.6), -24, (0, -3.2, -0.08), (0, 5.4, -ANKLE_DROP)),
}


def low(man, name):
    offset, bow, hips, waist, left, right = LOW[name]
    k = dict(
        hips=hips,
        waist=(0, 0, waist),
        foot_l=left,
        foot_r=right,
        # Keep each boot within 25 degrees of the march so it keeps its shape in the blend.
        step_l=(0, 0, 4),
        step_r=(0, 0, -14 if name == 'archer' else 0),
        bow=bow,
        turn=(-78, 0, 12),
        held=0.0,
        pole_l=(1, -0.6, -0.2),
        pole_r=(0.5, -1, -0.6),
    )
    if name == 'composite-archer':
        k.update(step_r=BOOT, knee_r=(-1, 0.2, -0.4))
    m = man.trunk(archers.archery.REST | k)

    def shoulder(s):
        return at(m['spine_03'], man.J['upperarm_' + s])

    k['grip'] = shoulder('l') + offset + turned(np.radians(bow)) @ (man.grip - man.palm) - man.grip
    k['hand'] = shoulder('r') + (-3.9, -0.6, -12.7) - man.nock
    return k


def ease(t):
    x = np.clip(t, 0, 1)
    return x * x * (3 - 2 * x)


def mix(a, b, t):
    return {key: (1 - t) * np.asarray(a[key]) + t * np.asarray(b[key]) for key in a}


def full(man, k):
    return archers.archery.REST | dict(pole_l=man.pole['l'], pole_r=man.pole['r'], knee_l=man.knee['l'], knee_r=man.knee['r']) | k


def step(rest, k, target, t):
    """The rear foot steps back and the front foot turns out as the bow comes up."""
    for side, start, end in [('r', 0, 0.55), ('l', 0.55, 1)]:
        u = ease((t - start) / (end - start))
        for field in ('foot_', 'step_'):
            key = field + side
            k[key] = (1 - u) * np.array(rest[key]) + u * np.array(target[key])
        k['foot_' + side][2] += 1.3 * np.sin(np.pi * u)
    for key in ('hips', 'lean', 'knee_l', 'knee_r'):
        k[key] = (1 - ease(t)) * np.array(rest[key]) + ease(t) * np.array(target[key])


def strike(man, name, rows, weapons):
    keys, turns, poles = archers.shot(man, name)
    rest = full(man, low(man, name))

    def shot(t):
        return full(man, man.track(keys, t) | dict(pole_r=archers.pole(man, poles, t)))

    # Use the old reload on the way up. The Barbarian Archer needs longer
    # to reach across his chest to the quiver on the other hip.
    lip = 0.625
    reach = shot(lip)
    reach.update(held=0.0)
    ready = shot(0.765)
    aim = shot(19 / 77)
    wolf = name == 'barbarian-archer'
    start = 6 if wolf else 4
    for i in range(19):
        arrow = False
        if i < start:
            k = mix(rest, reach, ease(i / start))
        elif i < 12:
            # Give the elbow time to turn as the shaft clears the mouth.
            t = np.interp(i, [start, 8, 10, 11, 12], [lip, 0.695 if wolf else 0.709, 0.737, 0.7488, 0.765])
            k = shot(t)
            k['held'] = 0.0
            arrow = archers.unit(archers.smooth(*zip(*turns), t))
            k['out'] = float(np.clip((t - 0.735) / 0.03, 0, 1))
        else:
            k = mix(ready, aim, ease((i - 12) / 7))
            arrow = None
        step(rest, k, reach if i < start else k, i / 11)
        if i < 12:
            k['hand'] = k['hand'] + ease(i / start) * k['hips']
        # Swing clear of the leading thigh and reach around the wolf pelt.
        if name == 'composite-archer' and i < 10:
            k['grip'][0] -= 4 * np.sin(np.pi * i / 10)
        if wolf and 8 < i < 16:
            # Turn the wrist clear of the shaft while nocking over the bracer.
            k['bow'][0] += 8 * np.sin(np.pi * (i - 8) / 8) ** 2
        if wolf and i < start:
            k['hand'][0] -= 5 * np.sin(np.pi * i / start)
        rows[i] = man.row(k, arrow)
    archers.drawn_out(man, name, rows[:12], start)
    # Rows 19 through 37, including the release at 27, stay byte for byte.
    # After the follow-through he lowers both arms and steps back to rest.
    follow = shot(37 / 77)
    follow['held'] = 0.0
    for i in range(38, 70):
        k = mix(follow, rest, ease((i - 37) / 33))
        step(rest, k, follow, (70 - i) / 22)
        if name == 'composite-archer' and i < 57:
            k['grip'][0] -= 2 * np.sin(np.pi * (i - 37) / 20) ** 2
        rows[i] = man.row(k, False)
    rows[70:] = rows[0]
    # Keep the original shoulder-to-wrist reach, but spread fast elbow rolls over the approach.
    rows[:20] = roll.smooth(rows[:20], (13, 14, 15), man.J['upperarm_r'], [0, 19], weapons)


def collapse(man, name, rows):
    """Meet the original fall as the knees give way. He has no arrow to drop."""
    rest = full(man, low(man, name))
    # His hand has farther to travel from standing than it did from the kneel.
    end = 18 if name == 'composite-archer' else 13
    row = rows[end].astype(float)

    def shift(b, p):
        return at(row[b], p) - p

    def turn(b, parent=0):
        return np.degrees(roll.vector(row[b, :, :3] @ row[parent, :, :3].T))

    target = full(
        man,
        dict(
            hips=shift(1, man.J['pelvis']),
            lean=turn(1),
            waist=turn(2, 1) * 3,
            head=turn(6),
            grip=shift(19, man.grip),
            bow=turn(19),
            hand=shift(15, man.nock),
            turn=turn(15),
            held=0.0,
        ),
    )
    for side, arm, leg in [('l', 7, 10), ('r', 13, 16)]:
        target['step_' + side] = turn(leg + 2)
        target['foot_' + side] = shift(leg + 2, man.J['foot_' + side])
        for key, start, chain in [('pole_', arm, ('upperarm', 'lowerarm', 'hand')), ('knee_', leg, ('thigh', 'calf', 'foot'))]:
            a, b, c = [at(row[start + i], man.J[n + '_' + side]) for i, n in enumerate(chain)]
            axis = archers.unit(c - a)
            target[key + side] = archers.unit(b - a - axis * (axis @ (b - a)))
    for i in range(end):
        k = mix(rest, target, ease(i / end))
        step(rest, k, target, i / end)
        rows[i] = man.row(k, False)


def rear_boot(man, rows, lift):
    """Refit only the right leg to the lower ankle. Keep the two steps and the original hip path."""
    rest = np.array([man.J[k + '_r'] for k in ('thigh', 'calf', 'foot')])
    hip = rows[:, 1] @ np.r_[rest[0], 1]
    length = np.linalg.norm(np.diff(rest, axis=0), axis=1).sum()
    phase = ((np.arange(len(rows)) / len(rows) - lift) * 4) % 2
    leg = steps.Leg(rest, hip, length, -1, turned(np.radians(BOOT)), -1.85, rest[2, 2] - ANKLE_DROP, -8, 5, phase)
    # His lower ankle leaves room for 7.5 units of travel between the rim and full extension.
    targets = leg.targets(0, 7.5)
    if targets is None:
        raise ValueError('Composite Archer cannot reach the stone')
    for row, start, end in zip(rows, hip, targets):
        row[16:19] = leg.bend(start, end)


def march(man, name, rows):
    """The bow swings opposite the free hand. Change only the bow arm and its load."""
    reach = np.array([at(row[15], man.nock)[1] for row in rows])
    phase = np.angle(np.fft.rfft(reach)[1])
    offset, tilt = {
        'archer': ((2.5, 4.8, -11.8), (-31, 24, 42)),
        'barbarian-archer': ((4.8, 6, -10.4), (-10, 15, 58)),
        'composite-archer': ((5.3, 5.2, -11.3), (-40, 15, 44)),
    }[name]
    for i, row in enumerate(rows):
        t = 2 * np.pi * i / len(rows) + phase
        swing = -np.cos(t)
        palm = at(row[4], man.J['upperarm_l']) + offset + np.array([0, 1.8 * swing, 0.6 * swing])
        turn = turned(np.radians(tilt + np.array([3 * np.cos(t - 0.4), 0, 0])))
        left = idle.about(turn, man.palm, palm)
        arm = {'spine_03': row[4]}
        man.arm(arm, 'l', left, np.array([0.7, -1, -0.3]))
        for bone in ('upperarm_l', 'lowerarm_l', 'hand_l'):
            row[archers.B[bone]] = arm[bone]
        man.strung(row, row[9], man.straight(row[9]))


def build(name, verify=False):
    folder = idle.PACKS / f'unit-{name}'
    manifest = json.loads((folder / 'manifest.json').read_text())
    poses = np.fromfile(folder / 'poses.f32', '<f4').reshape(-1, manifest['bones'], 3, 4)

    def clip(which):
        c = manifest['clips'][which]
        return poses[c['first'] :][: c['count']]

    man = rig(name)
    strike(man, name, clip('strike'), roll.Weapons(folder, manifest))
    collapse(man, name, clip('fall'))
    march(man, name, clip('march'))
    if name == 'composite-archer':
        rear_boot(man, clip('march'), manifest['gait']['feet'][1]['lift'])
    poses[0] = clip('strike')[0]
    data, listed = idle.made(folder, name, poses)
    if verify:
        if data.tobytes() != (folder / 'poses.f32').read_bytes() or listed != manifest:
            raise SystemExit(f'{name}: run rests/bows.py after rebuilding the archer')
        return
    data.tofile(folder / 'poses.f32')
    (folder / 'manifest.json').write_text(json.dumps(listed, sort_keys=True) + '\n')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--verify', action='store_true', help='check the shipped poses without writing')
    args = parser.parse_args()
    for name in archers.UNITS:
        build(name, args.verify)
